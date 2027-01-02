//! Tests of AI combat, groups, targeting, and special actions.

use super::*;

#[test]
fn a_creatures_script_playanim_clip_loses_an_alarms_wake() {
    // docs/re/ai.md, "Dormant and awake" (#5505): a wake reaching a creature in any standing-action
    // sub-state >= 100 (`ScriptClip`, including a script's `PlayAnim`, `0x542CAE`, `0x5445DF`) is
    // lost, whereas a bare `ScriptQueue` (script walk, sub-state < 100) keeps it.
    let run = |clip: bool| {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<crate::voices::Speak>()
            .add_message::<Push>()
            .add_message::<crate::fight::Hit>()
            .add_message::<crate::sfx::Blow>()
            .add_message::<SwoopPassed>()
            .add_message::<crate::fight::DecidesAtRange>()
            .init_resource::<Minds>()
            .init_resource::<Crowd>()
            .init_resource::<Nearest>()
            .init_resource::<FightRules>()
            .init_resource::<crate::fight::Experience>()
            .init_resource::<crate::frame::WorldTick>()
            .insert_resource(open_field())
            .add_systems(Update, think);
        app.world_mut()
            .resource_mut::<crate::frame::WorldTick>()
            .seconds = Some(0.1);
        app.world_mut().spawn((
            Transform::from_translation(at_cell(5.5, 5.5)),
            Body::standing(),
        ));
        let mut mind = Mind::new(
            at_cell(50.5, 50.5),
            0x0,
            (false, false),
            Some(4),
            [70.0, 180.0],
            (76, 2),
        );
        // Woken by an alarm while dormant.
        assert!(mind.wakes(4, false));
        assert!(mind.awake());
        let mut entity = app.world_mut().spawn((
            mind,
            Transform::from_translation(at_cell(50.5, 50.5)),
            InTheWay::of(0, 0, None),
            crate::buildings::Layered {
                building: None,
                layer: 0,
                open: false,
            },
        ));
        if clip {
            entity.insert(crate::npcs::ScriptClip::played(10, 1));
        } else {
            entity.insert(crate::npcs::ScriptQueue::default());
        }
        let id = entity.id();
        app.update();
        app.world().get::<Mind>(id).unwrap().awake()
    };
    assert!(!run(true));
    assert!(run(false));
}

#[test]
fn a_member_moved_to_another_group_still_answers_its_old_groups_alarm() {
    // docs/re/ai.md, "Groups", "The group's list" (#5511): `SetNPCState` moves `mind.group` to the
    // new group while leaving the creature in its old group's list (`0x4629EF`), so the old
    // group's alarm (`0x46AE70`) still reaches it.
    let mut app = App::new();
    app.add_plugins(crate::groups::GroupsPlugin)
        .init_resource::<crate::frame::WorldTick>()
        .add_message::<crate::fight::Hit>()
        .add_systems(Update, alarm_at_once);
    let hero = app.world_mut().spawn(Body::standing()).id();
    let member = |group| {
        let mut mind = Mind::new(
            Vec3::ZERO,
            0x1,
            (false, true),
            Some(group),
            [70.0, 180.0],
            (76, 2),
        );
        mind.side = 2;
        (mind, crate::groups::Listed::default())
    };
    let (mut raiser_mind, raiser_listed) = member(1);
    assert!(raiser_mind.hears_alarm(1, false));
    let raiser = app.world_mut().spawn((raiser_mind, raiser_listed)).id();
    let moved = app.world_mut().spawn(member(1)).id();
    let outsider = app.world_mut().spawn(member(3)).id();
    // `SetNPCState` changes `mind.group` to 2 and joins list 2 without leaving list 1.
    app.world_mut().get_mut::<Mind>(moved).unwrap().group = Some(2);
    app.world_mut().trigger(crate::groups::Joins(moved));
    // Group 1's alarm reaches `moved`, while `outsider` in group 3 stays idle.
    app.world_mut().write_message(crate::fight::Hit {
        attacker: hero,
        target: raiser,
        fixed: None,
        kind: crate::fight::Kind::Plain,
        word: crate::fight::Word::None,
        ward: false,
        object: false,
        weapon: None,
        share: 1.0,
        ranged: false,
        art: None,
    });
    app.update();
    assert!(app.world().get::<Mind>(moved).unwrap().fighting());
    assert!(!app.world().get::<Mind>(outsider).unwrap().fighting());
}

#[test]
fn a_townsperson_field_roll_does_not_stop() {
    // docs/re/ai.md, "The roll" (`0x4F22F0`, #5509): a flag-8 townsperson taking the field branch
    // (`Decision::Again`) returns without setting `activity::NONE` or walking off a door's point.
    let here = at_cell(10.5, 10.5);
    let farmer_mind = || {
        let mut mind = Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
        mind.active = true;
        mind.activity = minds::activity::WALKS;
        mind
    };
    let find_seed = |want_again: bool| {
        (1usize..500)
            .find(|&seed| {
                let mut rng = crate::seed::dice(seed);
                let decision =
                    minds::townsperson::<Entity>(&farmer_mind().thinks, None, None, None, &mut rng);
                if want_again {
                    decision == minds::Decision::Again
                } else {
                    decision == minds::Decision::Stop
                }
            })
            .expect("seed for townsperson decision")
    };
    let run_with = |seed: usize| {
        let mut nearest = Nearest::default();
        nearest.looked = true;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Minds {
                rng: crate::seed::dice(seed),
                specials_origin: None,
            })
            .init_resource::<Crowd>()
            .insert_resource(nearest)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Clock>()
            .init_resource::<Daemon>()
            .insert_resource(open_field())
            .add_systems(Update, behave);
        app.world_mut()
            .spawn((Transform::from_translation(here), Body::standing()));
        let farmer = app
            .world_mut()
            .spawn((
                farmer_mind(),
                Transform::from_translation(here),
                InTheWay::of(0, 0, None),
            ))
            .id();
        app.update();
        let activity = app.world().get::<Mind>(farmer).unwrap().activity;
        let walks = app.world().get::<Walk>(farmer).is_some();
        (activity, walks)
    };
    assert_eq!(run_with(find_seed(true)), (minds::activity::WALKS, false));
    assert_eq!(run_with(find_seed(false)), (minds::activity::NONE, false));
}

#[test]
fn second_striker_follows_the_groups_list_order() {
    // docs/re/ai.md, "The group's list" (`0x4EB8E0`, #5547): the second other striker is taken in
    // `groups::Lists` joining order, not ECS query order.
    let mut world = World::new();
    world.init_resource::<crate::groups::Lists>();
    world.init_resource::<crate::groups::Sights>();
    let mut app = App::new();
    app.add_plugins(crate::groups::GroupsPlugin)
        .init_resource::<crate::frame::WorldTick>();
    let mut spawn = |creature| {
        let mut mind = Mind::new(
            Vec3::ZERO,
            0x1,
            (false, true),
            Some(7),
            [70.0, 180.0],
            (creature, 2),
        );
        mind.side = 2;
        app.world_mut().spawn(mind).id()
    };
    let a = spawn(76);
    let b = spawn(76);
    let c = spawn(76);
    let watcher = spawn(76);
    let lists = app.world().resource::<crate::groups::Lists>();
    assert_eq!(lists.members(7), &[a, b, c, watcher]);
    let mut strikers = std::collections::HashMap::new();
    strikers.insert(c, (7, 30, Spot::new(300.0, 0.0), true));
    strikers.insert(a, (7, 10, Spot::new(100.0, 0.0), true));
    strikers.insert(b, (7, 20, Spot::new(200.0, 0.0), true));
    // Index 1 among [a, b, c] is always `b`, regardless of HashMap insertion order.
    assert_eq!(
        second_striker(watcher, 7, Some(lists), &strikers, true),
        Some((Spot::new(200.0, 0.0), 20))
    );
    assert_eq!(
        second_striker(watcher, 7, Some(lists), &strikers, false),
        Some((Spot::new(200.0, 0.0), 20))
    );
    // When `b` only makes an art (`strikes = false`), `strikes_only = false` still takes `b`
    // while `strikes_only = true` skips `b` and takes `c`.
    strikers.insert(b, (7, 20, Spot::new(200.0, 0.0), false));
    assert_eq!(
        second_striker(watcher, 7, Some(lists), &strikers, false),
        Some((Spot::new(200.0, 0.0), 20))
    );
    assert_eq!(
        second_striker(watcher, 7, Some(lists), &strikers, true),
        Some((Spot::new(300.0, 0.0), 30))
    );
    let _ = world;
}

#[test]
fn the_larvas_hiding_line_spares_itself_and_hero_but_stops_at_other_creatures() {
    // #6175 (`0x4D9950`, `0x4D9995`, `0x4F823D`): the hiding line runs from the candidate point
    // to the hero, sparing both the larva itself and the hero while stopping at any other
    // creature.
    use opensacred_data::world::{Cell, SIDE, Sector};
    let walkable = Cell {
        tile: 0,
        overlays: Vec::new(),
        heights: [0; 4],
        light: [255; 4],
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let wall = Cell {
        ground: 0x01,
        ..walkable.clone()
    };
    let mut cells = vec![walkable; SIDE * SIDE];
    // Narrow 1-cell doorway across hero's cell (29, 20), larva's cell (30, 20), and (31, 20).
    for x in 29..=31 {
        cells[19 * SIDE + x] = wall.clone();
        cells[21 * SIDE + x] = wall.clone();
    }
    let mut heights = Heights::default();
    heights.add(&Sector {
        x: 0,
        y: 0,
        id: 0,
        liquids: [0; 2],
        cells,
        statics: Vec::new(),
        layers: Vec::new(),
        buildings: Vec::new(),
    });
    let mut world = World::new();
    let hero = world.spawn_empty().id();
    let larva = world.spawn_empty().id();
    let bystander = world.spawn_empty().id();
    let hero_at = at_cell(29.0, 20.0);
    let larva_at = at_cell(30.0, 20.0);
    let first = opensacred_rules::minds::hiding_points(spot(larva_at), 0)
        .next()
        .unwrap();
    let is_first = |found: Option<Vec3>| {
        found.is_some_and(|at| (at.xz() - Vec2::new(first.x, first.y)).length() < 1.0)
    };
    // With only the hero and the larva itself in `Crowd`, both are spared so the line from the
    // point at angle 0 to the hero passes cleanly through (30, 20): angle 0 is not taken.
    let mut crowd = Crowd::default();
    crowd.add((29, 20), hero, InTheWay::of(0, 1, None));
    crowd.add((30, 20), larva, InTheWay::of(0, 1, None));
    assert!(!is_first(hiding_place(
        (larva, larva_at, None),
        (hero, hero_at),
        0,
        (&heights, &crowd),
    )));
    // Placing a third creature in the doorway at (31, 20) blocks the line between the point and
    // the hero, so the point at angle 0 is taken.
    crowd.add((31, 20), bystander, InTheWay::of(0, 1, None));
    assert!(is_first(hiding_place(
        (larva, larva_at, None),
        (hero, hero_at),
        0,
        (&heights, &crowd),
    )));
}

#[test]
fn hornet_flanks_on_targets_floor_and_princes_guard_walks_on_first_members_floor() {
    // docs/re/ai.md, "The hornets and the larvae" (`0x4D89F2`) and "The group's list" (`0x4DA8AB`,
    // #5548): hornet 190 flanks on its target's floor, and a prince's guard walks to its place on
    // its group's first member's floor.
    let upper = Some((0, 0, 1));
    let walk_levels = |app: &App, entity: Entity| {
        app.world()
            .get::<Walk>(entity)
            .map(|walk| (walk.level(), walk.onto_level()))
    };

    // 1. Hornet 190 on ground flanking the hero on `upper`.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<crate::voices::Speak>()
        .add_message::<Push>()
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<SwoopPassed>()
        .add_message::<crate::fight::DecidesAtRange>()
        .init_resource::<Minds>()
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .insert_resource(open_field())
        .add_systems(Update, pursue);
    let at = at_cell(10.0, 5.0);
    let hero = app
        .world_mut()
        .spawn((Transform::from_translation(at), Body::standing_on(upper)))
        .id();
    let mut hornet_mind = Mind::new(
        at,
        0x1,
        (false, true),
        None,
        [70.0, 180.0],
        (opensacred_rules::casts::HORNET, 2),
    );
    hornet_mind.side = 2;
    assert!(hornet_mind.send_at_hero());
    let hornet = app
        .world_mut()
        .spawn((
            hornet_mind,
            Transform::from_translation(at + Vec3::new(150.0, 0.0, 0.0)),
            InTheWay::of(0, 0, None),
            crate::buildings::Layered {
                building: None,
                layer: 0,
                open: false,
            },
            crate::fight::Health {
                current: 50,
                most: 50,
                level: 1,
            },
        ))
        .id();
    let mut ally_mind = Mind::new(
        at,
        0x1,
        (false, true),
        None,
        [70.0, 180.0],
        (opensacred_rules::casts::HORNET, 2),
    );
    ally_mind.side = 2;
    let ally = app
        .world_mut()
        .spawn((
            ally_mind,
            Transform::from_translation(at + Vec3::new(80.0, 0.0, 0.0)),
            InTheWay::of(0, 0, None),
            crate::buildings::Layered {
                building: None,
                layer: 0,
                open: false,
            },
            crate::fight::Health {
                current: 50,
                most: 50,
                level: 1,
            },
            Strikes::at(hero, 0),
        ))
        .id();
    app.world_mut().resource_mut::<Nearest>().hostiles = vec![ally, hornet];
    let flanked = (0..10).find_map(|_| {
        app.update();
        walk_levels(&app, hornet)
    });
    assert_eq!(flanked, Some((None, Some(upper))));

    // 2. Prince's guard 205 on ground walking to its place beside its group's first member on
    // `upper`.
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, crate::groups::GroupsPlugin))
        .add_message::<crate::voices::Speak>()
        .add_message::<Push>()
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<SwoopPassed>()
        .add_message::<crate::fight::DecidesAtRange>()
        .init_resource::<crate::frame::WorldTick>()
        .init_resource::<Minds>()
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .insert_resource(open_field())
        .add_systems(Update, pursue.in_set(Thinks).in_set(Step::Crowd));
    app.world_mut()
        .resource_mut::<crate::frame::WorldTick>()
        .seconds = Some(0.1);
    let mut first_mind = Mind::new(at, 0x1, (false, true), Some(4), [70.0, 180.0], (205, 2));
    first_mind.side = 2;
    let mut guard_mind = Mind::new(at, 0x1, (false, true), Some(4), [70.0, 180.0], (205, 2));
    guard_mind.side = 2;
    assert!(guard_mind.send_at_hero());
    let reach = minds::reach_f32(guard_mind.thinks.size(), minds::SIZE);
    app.world_mut().spawn((
        Transform::from_translation(at + Vec3::new(3.0 * reach, 0.0, 0.0)),
        Body::standing(),
    ));
    app.world_mut().spawn((
        first_mind,
        Transform::from_translation(at),
        InTheWay::of(0, 0, upper),
        crate::buildings::Layered {
            building: None,
            layer: 1,
            open: false,
        },
        crate::fight::Health {
            current: 50,
            most: 50,
            level: 1,
        },
    ));
    let guard = app
        .world_mut()
        .spawn((
            guard_mind,
            Transform::from_translation(at + Vec3::new(0.0, 0.0, 60.0)),
            InTheWay::of(0, 0, None),
            crate::buildings::Layered {
                building: None,
                layer: 0,
                open: false,
            },
            crate::fight::Health {
                current: 20,
                most: 50,
                level: 1,
            },
        ))
        .id();
    let placed = (0..10).find_map(|_| {
        app.update();
        walk_levels(&app, guard)
    });
    assert_eq!(placed, Some((None, Some(upper))));
}

#[test]
fn a_child_running_after_the_hero_joins_a_playmate_and_a_standing_one_keeps_the_hero() {
    // docs/re/ai.md, "Children and jugglers" (`0x4EE820`, #5573, #5569): a child running after
    // the hero within 599 rounded of a playing child switches its partner to the player, while one
    // standing beside the hero keeps the hero, and one at 599.6 is too far.
    let here = at_cell(10.0, 10.0);
    let leader_at = here + Vec3::new(300.0, 0.0, 0.0);
    let child_mind = |flags| {
        let mut mind = Mind::new(
            leader_at,
            flags,
            (true, true),
            None,
            [70.0, 180.0],
            (702, 3),
        );
        mind.active = true;
        mind
    };
    let mut nearest = Nearest::default();
    nearest.looked = true;
    nearest.hostiles.push(Entity::PLACEHOLDER);
    nearest.distance = 100.0;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: crate::seed::dice(1),
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .insert_resource(nearest)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .insert_resource(open_field())
        .add_systems(Update, behave);
    // Open field has no settlement bit on the hero's cell, so the leader always plays (`Child::Plays`).
    let hero = app
        .world_mut()
        .spawn((Transform::from_translation(here), Body::standing()))
        .id();
    let leader = app
        .world_mut()
        .spawn((
            child_mind(0x8),
            Transform::from_translation(leader_at),
            InTheWay::of(0, 0, None),
        ))
        .id();
    // Running after the hero within 500 of `leader`: switches partner to `leader`.
    let mut running_mind = child_mind(0x8);
    running_mind.partner = Some(hero);
    let running = app
        .world_mut()
        .spawn((
            running_mind,
            Transform::from_translation(leader_at + Vec3::new(500.0, 0.0, 0.0)),
            InTheWay::of(0, 0, None),
            Walk::run(here, None, 180.0),
        ))
        .id();
    // Standing in danger > 500 from the hero (within 250 of `leader`): keeps `hero`.
    let mut standing_mind = child_mind(0x2000);
    standing_mind.partner = Some(hero);
    let standing = app
        .world_mut()
        .spawn((
            standing_mind,
            Transform::from_translation(here + Vec3::new(550.0, 0.0, 0.0)),
            InTheWay::of(0, 0, None),
        ))
        .id();
    // Idle child at 599.4 from `leader` joins `leader`, idle child at 599.6 does not (rounded <= 599).
    let mut near_mind = child_mind(0x8);
    near_mind.active = false;
    let near = app
        .world_mut()
        .spawn((
            near_mind,
            Transform::from_translation(leader_at + Vec3::new(599.4, 0.0, 0.0)),
            InTheWay::of(0, 0, None),
        ))
        .id();
    let mut far_mind = child_mind(0x8);
    far_mind.active = false;
    let far = app
        .world_mut()
        .spawn((
            far_mind,
            Transform::from_translation(leader_at + Vec3::new(599.6, 0.0, 0.0)),
            InTheWay::of(0, 0, None),
        ))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<Mind>(running).unwrap().partner,
        Some(leader)
    );
    assert_eq!(
        app.world().get::<Mind>(standing).unwrap().partner,
        Some(hero)
    );
    assert_eq!(app.world().get::<Mind>(near).unwrap().partner, Some(leader));
    assert_eq!(app.world().get::<Mind>(far).unwrap().partner, None);
}

#[test]
fn a_peaceful_horse_trader_with_a_stabled_horse_stays_when_struck() {
    // docs/re/ai.md, "Foes among the creatures" (#5574): a peaceful creature on foot that owns a
    // stabled horse has a horse link (`+0x570`) and does not run off when struck, while one
    // without a horse does.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<crate::fight::Hit>()
        .init_resource::<Minds>()
        .add_systems(Update, run_off);
    let world = app.world_mut();
    let foe = world
        .spawn((
            Transform::from_xyz(100.0, 0.0, 0.0),
            crate::fight::Health {
                current: 50,
                most: 100,
                level: 1,
            },
        ))
        .id();
    let fighter = |world: &mut World, name: Option<&str>| {
        let mut mind = Mind::new(
            Vec3::ZERO,
            0x4000,
            (false, true),
            None,
            [70.0, 180.0],
            (640, 3),
        );
        mind.side = 7;
        assert!(!mind.hostile() && mind.send_at(foe));
        let mut entity = world.spawn((mind, Transform::default(), InTheWay::of(0, 0, None)));
        if let Some(name) = name {
            entity.insert(crate::npcs::ScriptName(name.into()));
        }
        entity.id()
    };
    let trader = fighter(world, Some("StableMaster"));
    let plain = fighter(world, Some("OtherNpc"));
    world.spawn(crate::stables::Stabled {
        trader: "stablemaster".into(),
    });
    for target in [trader, plain] {
        world.write_message(crate::fight::Hit {
            attacker: foe,
            target,
            share: 1.0,
            ranged: false,
            art: None,
            fixed: None,
            kind: crate::fight::Kind::Plain,
            word: crate::fight::Word::None,
            ward: false,
            object: false,
            weapon: None,
        });
    }
    app.update();
    assert!(app.world().get::<Walk>(trader).is_none());
    assert!(app.world().get::<Walk>(plain).is_some());
}

#[test]
fn a_walking_creatures_next_point_comes_from_its_ways_point_1() {
    // docs/re/ai.md (`0x4DAB44`, #5581): `Walk::next_point` returns point 1 of a planned multi-cell
    // way, not the walk's end, and falls back to the leg/target for a straight course.
    let start = at_cell(10.0, 10.0);
    let end = at_cell(16.0, 10.0);
    let way = vec![
        ((10, 10), (None, 0, false)),
        ((12, 10), (None, 0, false)),
        ((16, 10), (None, 0, false)),
    ];
    let planned = paths::Planned::new(end, end, paths::Course::Way(way, None), start);
    let walk = Walk::run(end, None, 180.0).with_course(planned);
    let point_1 = at_cell(12.0, 10.0);
    assert!((walk.next_point() - point_1).xz().length() < 0.01);
    assert!((walk.target() - end).xz().length() < 0.01);
    let straight = paths::Planned::new(end, end, paths::Course::Straight(start.xz()), start);
    let walk = Walk::run(end, None, 180.0).with_course(straight);
    assert!((walk.next_point() - end).xz().length() < 0.01);
}

#[test]
fn a_townsperson_within_350_of_a_closed_door_leaves_it_out_at_its_next_decision() {
    // docs/re/ai.md, "Houses and doors", "The door left out" (`0x4F1056`, `0x4F10B1`, #5652):
    // a townsperson within 350 of a door that stays closed after its open request keeps that door
    // in `+0x124` (`Mind::door`) and leaves it out at its next decision, choosing another door.
    use opensacred_data::world::{Building, Cell, Layer, LayerCell, SIDE, Sector};
    let cell = Cell {
        tile: 0,
        overlays: Vec::new(),
        heights: [0; 4],
        light: [255; 4],
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let layer_cell = LayerCell {
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let mut heights = Heights::default();
    heights.add(&Sector {
        x: 0,
        y: 0,
        id: 0,
        liquids: [0; 2],
        cells: vec![cell; SIDE * SIDE],
        statics: Vec::new(),
        layers: vec![Layer {
            x: 10,
            y: 10,
            width: 31,
            height: 31,
            cells: vec![layer_cell; 31 * 31],
        }],
        buildings: vec![Building {
            cell: 20 * 64 + 20,
            floors: vec![1],
            heights: vec![0],
            open: false,
        }],
    });
    let here = at_cell(20.0, 20.0);
    let mut nearest = Nearest::default();
    nearest.looked = true;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: crate::seed::dice(1),
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .insert_resource(nearest)
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(Clock::at(22, 0))
        .init_resource::<Daemon>()
        .insert_resource(heights)
        .add_systems(Update, behave);
    app.world_mut()
        .spawn((Transform::from_translation(here), Body::standing()));
    let latched = app
        .world_mut()
        .spawn((
            Object {
                at: here + Vec3::new(100.0, 0.0, 0.0),
                level: None,
            },
            Door::for_test(false),
        ))
        .id();
    let second = app
        .world_mut()
        .spawn((
            Object {
                at: here + Vec3::new(250.0, 0.0, 0.0),
                level: None,
            },
            Door::for_test(true),
        ))
        .id();
    let mut mind = Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
    mind.active = true;
    let folk = app
        .world_mut()
        .spawn((
            mind,
            Transform::from_translation(here),
            InTheWay::of(0, 0, None),
        ))
        .id();
    // Run until the evening's way rolls to go in: tries the nearest door (`latched`), writes
    // `+0x124`, requests `Swing::to(true)`, and does not walk through the closed door.
    for _ in 0..30 {
        app.update();
        if app.world().get::<Mind>(folk).unwrap().door == Some(latched) {
            break;
        }
        app.world_mut().entity_mut(folk).remove::<Walk>();
    }
    assert_eq!(app.world().get::<Mind>(folk).unwrap().door, Some(latched));
    assert!(
        app.world()
            .get::<Swing>(latched)
            .is_some_and(|swing| swing.open)
    );
    assert!(app.world().get::<Walk>(folk).is_none());
    // `latched` stays closed (`open == false`): next evening go-in leaves `latched` out and picks
    // `second`.
    app.world_mut().entity_mut(latched).remove::<Swing>();
    for _ in 0..30 {
        app.update();
        if app.world().get::<Mind>(folk).unwrap().door == Some(second) {
            break;
        }
        app.world_mut().entity_mut(folk).remove::<Walk>();
    }
    assert_eq!(app.world().get::<Mind>(folk).unwrap().door, Some(second));
    assert!(app.world().get::<Walk>(folk).is_some());
}

#[test]
fn a_child_in_danger_runs_off_and_a_creature_partner_follower_stands() {
    // docs/re/ai.md, "Partners"; docs/decisions/ai.md, "A follower of a creature partner in
    // danger stands" (#5657).
    let here = at_cell(20.0, 20.0);
    let mut nearest = Nearest::default();
    nearest.hostiles.push(Entity::PLACEHOLDER);
    nearest.distance = 100.0;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: crate::seed::dice(1),
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .insert_resource(nearest)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .insert_resource(open_field())
        .add_systems(Update, behave);
    let hero = app
        .world_mut()
        .spawn((Transform::from_translation(here), Body::standing()))
        .id();
    let partner = app
        .world_mut()
        .spawn((
            Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3)),
            Transform::from_translation(here + Vec3::new(0.0, 0.0, 400.0)),
            InTheWay::of(0, 0, None),
        ))
        .id();
    // Child following hero (flags without 0x8 so open_field's non-settlement ground keeps partner)
    // at 220 from hero in danger -> runs 700 beyond itself.
    let mut child_mind = Mind::new(here, 0x2000, (true, true), None, [70.0, 180.0], (702, 3));
    child_mind.partner = Some(hero);
    let child_at = here + Vec3::new(220.0, 0.0, 0.0);
    let child = app
        .world_mut()
        .spawn((
            child_mind,
            Transform::from_translation(child_at),
            InTheWay::of(0, 0, None),
        ))
        .id();
    // Follower of a creature partner at 220 in danger -> stands, partner kept.
    let mut folk_mind = Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
    folk_mind.partner = Some(partner);
    let folk = app
        .world_mut()
        .spawn((
            folk_mind,
            Transform::from_translation(here + Vec3::new(220.0, 0.0, 400.0)),
            InTheWay::of(0, 0, None),
        ))
        .id();
    app.update();
    let child_walk = app
        .world()
        .get::<Walk>(child)
        .expect("child runs off from hero in danger");
    assert!(child_walk.runs());
    assert!(
        (child_walk.target() - (child_at + Vec3::new(700.0, 0.0, 0.0)))
            .xz()
            .length()
            < 1.0
    );
    assert_eq!(app.world().get::<Mind>(child).unwrap().partner, Some(hero));
    assert!(app.world().get::<Walk>(folk).is_none());
    assert_eq!(
        app.world().get::<Mind>(folk).unwrap().partner,
        Some(partner)
    );
}

#[test]
fn a_fidgeting_follower_orders_no_walk_and_a_meeting_stops_a_fighting_partner() {
    // docs/re/ai.md, "Partners" (`0x4EF4BD`, `0x54E6D0`, #5659).
    let here = at_cell(20.0, 20.0);
    let rng = (0..)
        .map(|seed| Rng::of(3, 4, seed))
        .find(|rng| rng.clone().below(2) == 0)
        .unwrap();
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng,
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .insert_resource(open_field())
        .add_systems(Update, behave);
    app.world_mut()
        .spawn((Transform::from_translation(here), Body::standing()));
    let partner = app
        .world_mut()
        .spawn((
            Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3)),
            Transform::from_translation(here),
            InTheWay::of(0, 0, None),
        ))
        .id();
    // Fidgeting follower 300 off -> orders no walk, forgets partner.
    let mut fidget_mind = Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
    fidget_mind.partner = Some(partner);
    let fidgeter = app
        .world_mut()
        .spawn((
            fidget_mind,
            Transform::from_translation(here + Vec3::new(300.0, 0.0, 0.0)),
            InTheWay::of(0, 0, None),
            crate::npcs::ScriptClip::fidget(8),
        ))
        .id();
    // Fighting partner at 170 from a meeting follower -> meeting stops it out of its fight.
    let mut fighter_mind = Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
    assert!(fighter_mind.send_at_hero());
    let fighter = app
        .world_mut()
        .spawn((
            fighter_mind,
            Transform::from_translation(here + Vec3::new(0.0, 0.0, 200.0)),
            InTheWay::of(0, 0, None),
            Walk::run(here, None, 180.0),
            crate::fight::Health {
                current: 50,
                most: 50,
                level: 1,
            },
        ))
        .id();
    let mut meeter_mind = Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
    meeter_mind.partner = Some(fighter);
    let meeter = app
        .world_mut()
        .spawn((
            meeter_mind,
            Transform::from_translation(here + Vec3::new(170.0, 0.0, 200.0)),
            InTheWay::of(0, 0, None),
        ))
        .id();
    app.update();
    assert!(app.world().get::<Walk>(fidgeter).is_none());
    assert_eq!(app.world().get::<Mind>(fidgeter).unwrap().partner, None);
    assert!(app.world().get::<Talks>(meeter).is_some());
    assert!(!app.world().get::<Mind>(fighter).unwrap().fighting());
    assert!(app.world().get::<Walk>(fighter).is_none());
}

#[test]
fn a_follower_walks_onto_its_partners_floor_and_steps_off_to_a_rolled_floor() {
    // docs/re/ai.md, "Partners", "The walk", "The step-off" (`0x4EF6E4`, `0x4EF63C`, #5661).
    use opensacred_data::world::{Building, Cell, Layer, LayerCell, SIDE, Sector};
    let cell = Cell {
        tile: 0,
        overlays: Vec::new(),
        heights: [0; 4],
        light: [255; 4],
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let layer_cell = LayerCell {
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let layer = || Layer {
        x: 5,
        y: 5,
        width: 40,
        height: 40,
        cells: vec![layer_cell; 40 * 40],
    };
    let mut heights = Heights::default();
    heights.add(&Sector {
        x: 0,
        y: 0,
        id: 0,
        liquids: [0; 2],
        cells: vec![cell; SIDE * SIDE],
        statics: Vec::new(),
        layers: vec![layer(), layer()],
        buildings: vec![Building {
            cell: 20 * 64 + 20,
            floors: vec![1, 2],
            heights: vec![0, 100],
            open: false,
        }],
    });
    let floor1 = heights.floor_level((20, 20), 1);
    let floor2 = heights.floor_level((20, 20), 2);
    assert!(floor1.is_some() && floor2.is_some());
    let here = at_cell(20.0, 20.0);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: crate::seed::dice(1),
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .insert_resource(heights)
        .add_systems(Update, behave);
    app.world_mut()
        .spawn((Transform::from_translation(here), Body::standing()));
    let partner = app
        .world_mut()
        .spawn((
            Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3)),
            Transform::from_translation(here),
            InTheWay::of(0, 0, floor1),
        ))
        .id();
    let mut walker_mind = Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
    walker_mind.partner = Some(partner);
    let walker = app
        .world_mut()
        .spawn((
            walker_mind,
            Transform::from_translation(here + Vec3::new(300.0, 0.0, 0.0)),
            InTheWay::of(0, 0, None),
        ))
        .id();
    let mut stepper_mind = Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
    stepper_mind.partner = Some(partner);
    let stepper = app
        .world_mut()
        .spawn((
            stepper_mind,
            Transform::from_translation(here + Vec3::new(40.0, 0.0, 0.0)),
            InTheWay::of(0, 0, floor2),
        ))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<Walk>(walker).unwrap().onto_level(),
        Some(floor1)
    );
    let mut seen_floors = std::collections::HashSet::new();
    for seed in 1..40 {
        app.world_mut().entity_mut(stepper).remove::<Walk>();
        app.world_mut().resource_mut::<Minds>().rng = crate::seed::dice(seed);
        app.update();
        let onto = app
            .world()
            .get::<Walk>(stepper)
            .expect("steps off on floor 2")
            .onto_level()
            .expect("onto set");
        seen_floors.insert(onto);
    }
    assert!(seen_floors.contains(&None));
    assert!(seen_floors.contains(&floor1));
    assert!(seen_floors.contains(&floor2));
}

#[test]
fn a_follower_within_150_with_no_step_off_point_stands_without_meeting() {
    // docs/re/ai.md, "Partners", "The step-off" (`0x4EF565`, `0x4F00B4`, #5662).
    let here = at_cell(20.0, 20.0);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: crate::seed::dice(1),
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .insert_resource(Heights::default())
        .add_systems(Update, behave);
    app.world_mut()
        .spawn((Transform::from_translation(here), Body::standing()));
    let partner = app
        .world_mut()
        .spawn((
            Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3)),
            Transform::from_translation(here),
            InTheWay::of(0, 0, None),
        ))
        .id();
    let mut mind = Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
    mind.partner = Some(partner);
    let folk = app
        .world_mut()
        .spawn((
            mind,
            Transform::from_translation(here + Vec3::new(120.0, 0.0, 0.0)),
            InTheWay::of(0, 0, None),
        ))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<Mind>(folk).unwrap().partner,
        Some(partner)
    );
    assert!(app.world().get::<Talks>(folk).is_none());
    assert!(app.world().get::<Walk>(folk).is_none());
}

#[test]
fn a_partner_acting_in_strike_cast_or_art_puts_its_follower_in_danger_and_gone_is_forgotten() {
    // docs/re/ai.md, "Partners", "The danger" (`0x4EF373`–`0x4EF455`, #5664);
    // docs/decisions/ai.md, "A townsperson forgets a gone, dead or off-timer partner" (#5665).
    let here = at_cell(20.0, 20.0);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: crate::seed::dice(1),
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .insert_resource(open_field())
        .add_systems(Update, behave);
    let hero = app
        .world_mut()
        .spawn((
            Transform::from_translation(here),
            Body::standing(),
            crate::attack::Striking::stand_in(),
        ))
        .id();
    // Creature partner casting a spell (AI state 6) with `mind.fighting() == false`.
    let caster = app
        .world_mut()
        .spawn((
            Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3)),
            Transform::from_translation(here),
            InTheWay::of(0, 0, None),
            crate::creature_casts::Casting::new(7, 0, hero, here),
        ))
        .id();
    let mut folk_mind = Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
    folk_mind.partner = Some(caster);
    let folk = app
        .world_mut()
        .spawn((
            folk_mind,
            Transform::from_translation(here + Vec3::new(600.0, 0.0, 0.0)),
            InTheWay::of(0, 0, None),
        ))
        .id();
    // Child following a striking hero 600 off -> stands in danger too.
    let mut child_mind = Mind::new(here, 0x2000, (true, true), None, [70.0, 180.0], (702, 3));
    child_mind.partner = Some(hero);
    let child = app
        .world_mut()
        .spawn((
            child_mind,
            Transform::from_translation(here + Vec3::new(0.0, 0.0, 600.0)),
            InTheWay::of(0, 0, None),
        ))
        .id();
    app.update();
    assert!(app.world().get::<Walk>(folk).is_none());
    assert_eq!(app.world().get::<Mind>(folk).unwrap().partner, Some(caster));
    assert!(app.world().get::<Walk>(child).is_none());
    assert_eq!(app.world().get::<Mind>(child).unwrap().partner, Some(hero));
    // Once `caster` is despawned, `folk` forgets it at once (#5665).
    app.world_mut().despawn(caster);
    app.update();
    assert_eq!(app.world().get::<Mind>(folk).unwrap().partner, None);
}

#[test]
fn a_child_following_the_hero_takes_her_last_steps_gait_and_dialogue_follower_checks_icon() {
    // docs/re/ai.md, "Partners", "The gait" (#5695) and "The meeting" (`0x4FC588`, #5658).
    let here = at_cell(20.0, 20.0);
    let rng = (0..)
        .map(|seed| Rng::of(3, 4, seed))
        .find(|rng| rng.clone().below(2) == 0)
        .unwrap();
    let run_case = |body: Body, shift_held: bool| -> bool {
        let mut keys = ButtonInput::<KeyCode>::default();
        if shift_held {
            keys.press(KeyCode::ShiftLeft);
        }
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Minds {
                rng: rng.clone(),
                specials_origin: None,
            })
            .init_resource::<Crowd>()
            .init_resource::<Nearest>()
            .insert_resource(keys)
            .init_resource::<Clock>()
            .init_resource::<Daemon>()
            .insert_resource(open_field())
            .add_systems(Update, behave);
        let hero = app
            .world_mut()
            .spawn((Transform::from_translation(here), body))
            .id();
        let mut child_mind = Mind::new(here, 0x2000, (true, true), None, [70.0, 180.0], (702, 3));
        child_mind.partner = Some(hero);
        let child = app
            .world_mut()
            .spawn((
                child_mind,
                Transform::from_translation(here + Vec3::new(300.0, 0.0, 0.0)),
                InTheWay::of(0, 0, None),
            ))
            .id();
        app.update();
        app.world()
            .get::<Walk>(child)
            .expect("child follows")
            .runs()
    };
    // Standing after a run with Shift held now -> runs; no step taken yet -> walks (#5695).
    assert!(run_case(Body::stood_after(crate::hero::Gait::Run), true));
    assert!(!run_case(Body::standing(), false));

    // Dialogue follower meeting a partner with icon 13 (blocked) vs 126 (allowed) (#5658).
    let meets_icon = |talk_name: &str| -> bool {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Minds {
                rng: rng.clone(),
                specials_origin: None,
            })
            .init_resource::<Crowd>()
            .init_resource::<Nearest>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Clock>()
            .init_resource::<Daemon>()
            .insert_resource(open_field())
            .insert_resource(Npcs::with_icons(&[("low", 13), ("open_quest", 126)]))
            .add_systems(Update, behave);
        app.world_mut()
            .spawn((Transform::from_translation(here), Body::standing()));
        let partner = app
            .world_mut()
            .spawn((
                Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3)),
                Transform::from_translation(here),
                InTheWay::of(0, 0, None),
                crate::npcs::Talk(talk_name.into()),
            ))
            .id();
        let mut folk_mind = Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
        folk_mind.dialogue = true;
        folk_mind.partner = Some(partner);
        let folk = app
            .world_mut()
            .spawn((
                folk_mind,
                Transform::from_translation(here + Vec3::new(170.0, 0.0, 0.0)),
                InTheWay::of(0, 0, None),
            ))
            .id();
        app.update();
        app.world().get::<Talks>(folk).is_some()
    };
    assert!(!meets_icon("low"));
    assert!(meets_icon("open_quest"));
}

#[test]
fn a_strolling_guard_walks_past_90_until_woken_into_state_2() {
    // docs/re/ai.md, "The guards' mode on a hostile creature" (`0x4EFCFA`, `0x4EFC5D`,
    // `0x544401`–`0x54440F`): a guard's stroll leaves it in the AI's state 0 (`active = false`),
    // so it walks past 90 from its post until woken back into state 2, then turns back.
    let mut app = App::new();
    let mut nearest = Nearest::default();
    nearest.hero_idle = true;
    let mut tick = crate::frame::WorldTick::default();
    tick.seconds = Some(0.1);
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: crate::seed::dice(1),
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .insert_resource(nearest)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .init_resource::<Heights>()
        .insert_resource(tick)
        .insert_resource(FightRules::default())
        .insert_resource(crate::fight::Experience::default())
        .add_systems(Update, (think, behave).chain());
    let post = Vec3::new(1_000.0, 0.0, 1_000.0);
    app.world_mut().spawn((
        Transform::from_translation(post + Vec3::new(200.0, 0.0, 0.0)),
        Body::standing(),
    ));
    let mut mind = Mind::new(post, 0x4000, (false, false), None, [70.0, 180.0], (76, 7));
    mind.active = false;
    let far_target = post + Vec3::new(180.0, 0.0, 0.0);
    let guard = app
        .world_mut()
        .spawn((
            mind,
            Transform::from_translation(post + Vec3::new(100.0, 0.0, 0.0)),
            InTheWay::of(0, 0, None),
            Layered::of(&Heights::default(), None, 0),
            Walk::to(far_target, None, 70.0),
        ))
        .id();
    // Without a wake (`looked = false`), the strolling guard stays in state 0 and walks past 90.
    app.update();
    assert!(!app.world().get::<Mind>(guard).unwrap().active);
    assert_eq!(app.world().get::<Walk>(guard).unwrap().target(), far_target);
    // Once the hero's look wakes it, `think` restores state 2 (`active = true`), `behave` turns
    // it back to its post, and that walk leaves it in state 0 (`active = false`) again.
    app.world_mut().resource_mut::<Nearest>().looked = true;
    app.update();
    assert_eq!(app.world().get::<Walk>(guard).unwrap().target(), post);
    assert!(!app.world().get::<Mind>(guard).unwrap().active);
}

#[test]
fn townsperson_far_dormancy_remeasures_distance_after_put_in_house() {
    // docs/re/ai.md, "A behaviour's far dormancy" (`0x4F0ADC`, `0x4F0BA0`): a townsperson put
    // into a house at dusk sets its far-dormancy timer from the house's distance to the hero.
    use opensacred_data::world::{Building, Cell, Layer, LayerCell, SIDE, Sector};
    let cell = Cell {
        tile: 0,
        overlays: Vec::new(),
        heights: [0; 4],
        light: [255; 4],
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let layer_cell = LayerCell {
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let mut heights = Heights::default();
    heights.add(&Sector {
        x: 0,
        y: 0,
        id: 0,
        liquids: [0; 2],
        cells: vec![cell; SIDE * SIDE],
        statics: Vec::new(),
        layers: vec![Layer {
            x: 0,
            y: 0,
            width: u32::try_from(SIDE).unwrap(),
            height: u32::try_from(SIDE).unwrap(),
            cells: vec![layer_cell; SIDE * SIDE],
        }],
        buildings: vec![Building {
            cell: 5 * 64 + 47,
            floors: vec![1],
            heights: vec![0],
            open: false,
        }],
    });
    let hero_at = at_cell(5.0, 5.0);
    let folk_at = at_cell(20.0, 5.0); // ~805 from hero (> 600 at zoom 1.0)
    let door_at = at_cell(47.0, 5.0); // ~1,449 from folk (<= 1,500), ~2,254 from hero
    let mut nearest = Nearest::default();
    nearest.looked = true;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: crate::seed::dice(1),
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .insert_resource(nearest)
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(Clock::at(22, 0))
        .init_resource::<Daemon>()
        .insert_resource(heights)
        .add_systems(Update, behave);
    app.world_mut()
        .spawn((Transform::from_translation(hero_at), Body::standing()));
    app.world_mut().spawn((
        Object {
            at: door_at,
            level: None,
        },
        Door::for_test(true),
    ));
    let mut mind = Mind::new(folk_at, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
    mind.active = true;
    let folk = app
        .world_mut()
        .spawn((
            mind,
            Transform::from_translation(folk_at),
            InTheWay::of(0, 0, None),
        ))
        .id();
    app.update();
    let mut mind = app.world().get::<Mind>(folk).unwrap().clone();
    let put = app.world().get::<PutAt>(folk).expect("put into house");
    assert!(!mind.active && !mind.awake());
    let house_d = (put.at - hero_at).xz().length().round();
    let old_d = (folk_at - hero_at).xz().length().round();
    let whole_house = (house_d / 250.0).floor();
    let whole_old = (old_d / 250.0).floor();
    assert!(
        whole_house >= whole_old + 4.0,
        "{whole_house} vs {whole_old}"
    );
    // Timer fires once `whole_house − r/3` seconds are counted (`r` in 1..=10).
    let mut rng = crate::seed::dice(9);
    let mut counted = 0.0;
    while !mind.awake() && counted < 20.0 {
        mind.run_timer(0.05, (false, false), &mut rng);
        counted += 0.05;
    }
    let low = whole_house - 10.0 * 0.333_333_34;
    let high = whole_house - 0.333_333_34;
    assert!(
        counted >= low - 0.1 && counted <= high + 0.1,
        "fired after {counted:.2} s, expected in [{low:.2}, {high:.2}] (old would be ~{whole_old})"
    );
}

#[test]
fn crab_163_class_0_does_not_run_townsfolk_behaviour_or_teleport_at_dusk() {
    use opensacred_data::world::{Building, Cell, Layer, LayerCell, Sector};
    const SIDE: usize = 64;
    let cell = Cell {
        tile: 0,
        overlays: Vec::new(),
        heights: [0; 4],
        light: [255; 4],
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let layer_cell = LayerCell {
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let mut heights = Heights::default();
    heights.add(&Sector {
        x: 0,
        y: 0,
        id: 0,
        liquids: [0; 2],
        cells: vec![cell; SIDE * SIDE],
        statics: Vec::new(),
        layers: vec![Layer {
            x: 0,
            y: 0,
            width: u32::try_from(SIDE).unwrap(),
            height: u32::try_from(SIDE).unwrap(),
            cells: vec![layer_cell; SIDE * SIDE],
        }],
        buildings: vec![Building {
            cell: 5 * 64 + 47,
            floors: vec![1],
            heights: vec![0],
            open: false,
        }],
    });
    let hero_at = at_cell(5.0, 5.0);
    let crab_at = at_cell(20.0, 5.0); // beyond `is_far` (> 600 at zoom 1.0)
    let door_at = at_cell(47.0, 5.0);
    let mut nearest = Nearest::default();
    nearest.looked = true;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: crate::seed::dice(1),
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .insert_resource(nearest)
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(Clock::at(22, 0))
        .init_resource::<Daemon>()
        .insert_resource(heights)
        .add_systems(Update, behave);
    app.world_mut()
        .spawn((Transform::from_translation(hero_at), Body::standing()));
    app.world_mut().spawn((
        Object {
            at: door_at,
            level: None,
        },
        Door::for_test(true),
    ));
    let mut mind = Mind::new(crab_at, 0, (true, false), None, [70.0, 180.0], (163, 0));
    mind.still = true;
    assert!(mind.is_townsperson());
    mind.active = true;
    let crab = app
        .world_mut()
        .spawn((
            mind,
            Transform::from_translation(crab_at),
            InTheWay::of(0, 0, None),
        ))
        .id();
    app.update();
    assert!(app.world().get::<PutAt>(crab).is_none());
    assert!(app.world().get::<Walk>(crab).is_none());
    assert!(app.world().get::<Plays>(crab).is_none());
    assert_eq!(app.world().get::<Mind>(crab).unwrap().activity, 0);
}

#[test]
fn specials_clock_counts_from_the_runs_first_decision() {
    // docs/re/ai.md, "The casters' deadline" (`0x4D4EC0`–`0x4D4EF1`): the clock starts at 0 at the
    // first specials decision of a run, not from program start.
    let mut minds = Minds::default();
    assert_eq!(minds.specials_elapsed(100.0), 0.0);
    assert_eq!(minds.specials_clock(100.0), 0.0);
    assert_eq!(minds.specials_clock(112.5), 12.5);
    assert_eq!(minds.specials_elapsed(112.5), 12.5);
}

#[test]
fn a_guard_woken_in_mid_strike_switches_foe_or_cuts_its_strike_when_returning_to_post() {
    // docs/re/ai.md, "The guards' mode on a hostile creature" (`0x4EF150`, #5909): a guard woken
    // mid-strike switches to a hostile within 500 and keeps its strike running, or cuts its strike
    // and leaves its fight when strolling / walking home with no hostile within 500.
    let mut app = App::new();
    let mut nearest = Nearest::default();
    nearest.hero_idle = true;
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: crate::seed::dice(1),
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .insert_resource(nearest)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .insert_resource(open_field())
        .add_systems(Update, behave);
    let post = at_cell(10.0, 10.0);
    app.world_mut().spawn((
        Transform::from_translation(post + Vec3::X * 200.0),
        Body::standing(),
    ));
    let old_foe = app.world_mut().spawn_empty().id();
    let new_foe_mind = Mind::new(post, 0x1, (false, true), None, [70.0, 180.0], (76, 2));
    let new_foe = app
        .world_mut()
        .spawn((
            new_foe_mind,
            Transform::from_translation(post + Vec3::X * 200.0),
            InTheWay::of(0, 0, None),
        ))
        .id();
    // Case 1: guard woken mid-strike with a hostile within 500 switches its foe and keeps striking.
    let mut guard_with_foe = Mind::new(post, 0x4000, (false, false), None, [70.0, 180.0], (76, 7));
    assert!(guard_with_foe.send_at(old_foe));
    guard_with_foe.active = true;
    let switching = app
        .world_mut()
        .spawn((
            guard_with_foe,
            Transform::from_translation(post),
            InTheWay::of(0, 0, None),
            Strikes::at(old_foe, 0),
        ))
        .id();
    // Case 2: guard woken mid-strike far from its post with no hostile within 500 walks home,
    // cutting its strike and leaving its fight.
    let far_post = at_cell(24.0, 10.0);
    let mut guard_alone = Mind::new(
        far_post,
        0x4000,
        (false, false),
        None,
        [70.0, 180.0],
        (76, 7),
    );
    assert!(guard_alone.send_at(old_foe));
    guard_alone.active = true;
    let returning = app
        .world_mut()
        .spawn((
            guard_alone,
            Transform::from_translation(far_post + Vec3::X * 200.0),
            InTheWay::of(0, 0, None),
            Strikes::at(old_foe, 0),
        ))
        .id();
    app.update();
    let switched_mind = app.world().get::<Mind>(switching).unwrap();
    assert_eq!(switched_mind.foe(), Some(new_foe));
    assert!(switched_mind.fighting());
    assert!(app.world().get::<Strikes>(switching).is_some());

    let returned_mind = app.world().get::<Mind>(returning).unwrap();
    assert!(!returned_mind.fighting() && returned_mind.foe().is_none());
    assert!(app.world().get::<Strikes>(returning).is_none());
    assert!(app.world().get::<Walk>(returning).is_some());
}

#[test]
fn face_skips_queued_talkers() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).add_systems(Update, face);
    app.world_mut().spawn((
        Body::standing(),
        Transform::from_translation(Vec3::new(0.0, 0.0, 100.0)),
    ));
    let mind = || Mind::new(Vec3::ZERO, 0x1, (false, true), None, [70.0, 180.0], (76, 3));
    let queued = app
        .world_mut()
        .spawn((
            Transform::default(),
            mind(),
            crate::npcs::Talk("dlg".into()),
            crate::npcs::ScriptQueue::default(),
        ))
        .id();
    let free = app
        .world_mut()
        .spawn((
            Transform::default(),
            mind(),
            crate::npcs::Talk("dlg".into()),
        ))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<Transform>(queued).unwrap().rotation,
        Quat::IDENTITY
    );
    assert_ne!(
        app.world().get::<Transform>(free).unwrap().rotation,
        Quat::IDENTITY
    );
}

#[test]
fn mirrored_step_back_preserves_mode_15_while_step_off_keeps_no_distance_stop() {
    // #6136: `Pursues::StepsBack` preserves the prior walk's mode 15 tracked target and `R` when
    // mirroring a moving creature (`0x4E4677`, `0x598915`), while a standing `step_off` keeps no
    // distance stop (`tracks == None`, default `within == ARRIVED`).
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, crate::groups::GroupsPlugin))
        .add_message::<crate::voices::Speak>()
        .add_message::<Push>()
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<SwoopPassed>()
        .add_message::<crate::fight::DecidesAtRange>()
        .init_resource::<crate::frame::WorldTick>()
        .init_resource::<Minds>()
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .insert_resource(open_field())
        .add_systems(Update, pursue.in_set(Thinks).in_set(Step::Crowd));
    app.world_mut()
        .resource_mut::<crate::frame::WorldTick>()
        .seconds = Some(0.1);
    let origin = at_cell(10.0, 10.0);
    let hero = app
        .world_mut()
        .spawn((Transform::from_translation(origin), Body::standing()))
        .id();
    let layered = crate::buildings::Layered {
        building: None,
        layer: 0,
        open: false,
    };
    let make_mind = || {
        let mut m = Mind::new(origin, 0x1, (false, true), None, [70.0, 180.0], (76, 2));
        m.side = 2;
        assert!(m.send_at_hero());
        m
    };
    let reach = minds::reach_f32(make_mind().thinks.size(), minds::SIZE);
    let near = origin + Vec3::X * (reach * 0.3);

    // 1. Standing creature `< lo` -> `step_off`: backwards walk with no tracked target.
    let standing = app
        .world_mut()
        .spawn((
            make_mind(),
            Transform::from_translation(near),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    // 2. Second creature starts standing `< lo`; tick 1 sets `stepped = true` via `step_off`,
    // then inserting a mode 15 `ComesOn` walk (`tracks = Some(hero)`, `within = reach`) and
    // ticking again invokes `mirrored`, which must preserve `tracks = Some(hero)` and
    // `within = reach`.
    let mirrored = app
        .world_mut()
        .spawn((
            make_mind(),
            Transform::from_translation(near),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    app.update();
    let step_off_walk = app.world().get::<Walk>(standing).expect("step_off walk");
    assert!(step_off_walk.is_backwards());
    assert_eq!(step_off_walk.tracks(), None);
    assert!((step_off_walk.within_distance() - crate::hero::ARRIVED).abs() < 1e-3);

    app.world_mut().entity_mut(mirrored).insert(
        Walk::run(origin, None, 180.0)
            .within(reach)
            .coming_on()
            .tracking(hero),
    );
    app.update();
    let mirrored_walk = app.world().get::<Walk>(mirrored).expect("mirrored walk");
    assert!(mirrored_walk.is_backwards());
    assert!(
        mirrored_walk.runs(),
        "mirrored running walk must keep run gait"
    );
    assert_eq!(mirrored_walk.tracks(), Some(hero));
    assert!((mirrored_walk.within_distance() - reach).abs() < 1e-3);

    // #7297 (a)+(b): moving non-hero `comes_on` nearer than `lo` mirrors directly on tick 1 and
    // preserves its prior slow walk gait (`!runs()`) across many entities without re-rolling
    // `steps_back_runs` (which would upgrade to run in 29/33 cases).
    let walkers: Vec<Entity> = (0..16)
        .map(|_| {
            app.world_mut()
                .spawn((
                    make_mind(),
                    Transform::from_translation(near),
                    InTheWay::of(0, 0, None),
                    layered,
                    Walk::to(origin, None, 70.0)
                        .within(reach)
                        .coming_on()
                        .tracking(hero),
                ))
                .id()
        })
        .collect();
    app.update();
    for walker in walkers {
        let walk = app.world().get::<Walk>(walker).expect("mirrored walk");
        assert!(walk.is_backwards(), "non-hero come-on < lo must mirror");
        assert!(
            !walk.runs(),
            "mirrored walk must preserve prior walk gait without re-rolling steps_back_runs"
        );
        assert_eq!(walk.tracks(), Some(hero));
    }
}

#[test]
fn way_onto_uses_target_floor_for_long_leg_and_respects_wide_radius() {
    // #6129: (1) `ai::way_onto` tests `ways::nearer` on `heights.on_floor(cell, floor)` so a
    // >25-cell path from floor 1 of `Heights::built_house()` to outside ground `onto = Some(None)`
    // succeeds instead of collapsing to `k = 2` inside floor 1; (2) `way_onto_wide` with
    // `radius > 0` rejects a 1-cell gap in a wall outside the 5×5 marks.
    let house = Heights::built_house();
    let floor1 = Some((0, 0, 1));
    assert!(way_onto(
        at_cell(5.0, 5.0),
        floor1,
        (spot(at_cell(5.0, 35.0)), Some(None)),
        &house,
    ));

    let mut heights = walled();
    heights.free((10, 10), None);
    let from = at_cell(10.0, 4.0);
    let across = spot(at_cell(10.0, 15.0));
    assert!(way_onto_wide(from, None, (across, None), 0, &heights));
    assert!(!way_onto_wide(from, None, (across, None), 1, &heights));
}

#[test]
fn way_onto_succeeds_for_closed_target_with_open_neighbour_and_adjacent() {
    // #6155 (`0x4F8560`): `ai::way_onto` / `way_to` asks `paths::goal`, so a closed cell with a
    // reachable open neighbour (or already adjacent on the same floor) returns `true`, while a
    // closed cell sealed off from every neighbour returns `false`.
    let mut heights = open_field();
    heights.occupy((6, 5), None);
    assert!(way_to(
        at_cell(2.0, 5.0),
        None,
        spot(at_cell(6.0, 5.0)),
        &heights
    ));
    assert!(way_to(
        at_cell(5.0, 5.0),
        None,
        spot(at_cell(6.0, 5.0)),
        &heights
    ));
    let walled = walled();
    assert!(!way_to(
        at_cell(10.0, 4.0),
        None,
        spot(at_cell(10.0, 15.0)),
        &walled
    ));
}

#[test]
fn strike_chain_requires_straight_way_to_target_or_targets_group() {
    // #6156 (`0x4DB8A0`): melee strike chaining tests a straight way (`0x4FCC80`, own id, flag 0)
    // to the target (`0x4DB946`) or else to a living member of the target's group (`0x4DBA7C`).
    use opensacred_data::world::{Cell, SIDE, Sector};
    let walkable = Cell {
        tile: 0,
        overlays: Vec::new(),
        heights: [0; 4],
        light: [255; 4],
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let wall = Cell {
        ground: 0x01,
        ..walkable.clone()
    };
    let mut cells = vec![walkable; SIDE * SIDE];
    for y in 16..=24 {
        cells[y * SIDE + 12] = wall.clone();
    }
    let make_heights = || {
        let mut heights = Heights::default();
        heights.add(&Sector {
            x: 0,
            y: 0,
            id: 0,
            liquids: [0; 2],
            cells: cells.clone(),
            statics: Vec::new(),
            layers: Vec::new(),
            buildings: Vec::new(),
        });
        heights
    };
    let seed = (0_u32..1000)
        .find(|&s| Rng::of(s, 0, 0).below(4) == 0)
        .expect("seed rolling 0 mod 4");
    let run_case = |with_group_mate: bool| {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::groups::GroupsPlugin))
            .add_message::<crate::voices::Speak>()
            .add_message::<Push>()
            .add_message::<crate::fight::Hit>()
            .add_message::<crate::sfx::Blow>()
            .add_message::<SwoopPassed>()
            .add_message::<crate::fight::DecidesAtRange>()
            .init_resource::<crate::frame::WorldTick>()
            .insert_resource(Minds {
                rng: Rng::of(seed, 0, 0),
                ..Default::default()
            })
            .init_resource::<Crowd>()
            .init_resource::<Nearest>()
            .insert_resource(make_heights())
            .add_systems(Update, pursue.in_set(Thinks).in_set(Step::Crowd));
        app.world_mut()
            .resource_mut::<crate::frame::WorldTick>()
            .seconds = Some(0.1);
        let hero_at = at_cell(14.0, 20.0);
        app.world_mut()
            .spawn((Transform::from_translation(hero_at), Body::standing()));
        let layered = crate::buildings::Layered {
            building: None,
            layer: 0,
            open: false,
        };
        let striker_at = crate::iso::ground(11.7, 20.5);
        let mut foe_mind = Mind::new(striker_at, 0x1, (false, true), None, [70.0, 180.0], (76, 2));
        foe_mind.side = 1;
        foe_mind.group = Some(7);
        let mut striker_mind =
            Mind::new(striker_at, 0x1, (false, true), None, [70.0, 180.0], (76, 2));
        striker_mind.side = 2;
        assert!(striker_mind.send_at_hero());
        let reach = minds::reach_f32(striker_mind.size(), foe_mind.size());
        let foe_at = striker_at + Vec3::X * reach;
        assert_eq!(paths::cell_of(striker_at.x, striker_at.z), (11, 20));
        assert!(paths::cell_of(foe_at.x, foe_at.z).0 > 12);
        let foe = app
            .world_mut()
            .spawn((
                foe_mind,
                crate::groups::Listed::default(),
                Transform::from_translation(foe_at),
                InTheWay::of(0, 0, None),
                layered,
            ))
            .id();
        if with_group_mate {
            let mate_at = crate::iso::ground(10.5, 20.5);
            let mut mate_mind =
                Mind::new(mate_at, 0x1, (false, true), None, [70.0, 180.0], (76, 2));
            mate_mind.side = 1;
            mate_mind.group = Some(7);
            app.world_mut().spawn((
                mate_mind,
                crate::groups::Listed::default(),
                Transform::from_translation(mate_at),
                InTheWay::of(0, 0, None),
                layered,
            ));
        }
        striker_mind.foe = Some(foe);
        let striker = app
            .world_mut()
            .spawn((
                striker_mind,
                Transform::from_translation(striker_at),
                InTheWay::of(0, 0, None),
                layered,
                crate::npcs::StrikeEnded,
            ))
            .id();
        app.update();
        app.world().get::<Strikes>(striker).is_some()
    };
    assert!(!run_case(false));
    assert!(run_case(true));
}

#[test]
fn type_56_dasher_straight_way_is_not_blocked_by_intervening_creatures() {
    // #6174 (`0x4D5B20`): type 56 dash straight-way test uses own id (`clear()`), so intervening
    // creatures in a 1-cell corridor do not prevent the dash when `below(11) == 0`.
    use opensacred_data::world::{Cell, SIDE, Sector};
    let walkable = Cell {
        tile: 0,
        overlays: Vec::new(),
        heights: [0; 4],
        light: [255; 4],
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let wall = Cell {
        ground: 0x01,
        ..walkable.clone()
    };
    let mut cells = vec![walkable; SIDE * SIDE];
    for x in 8..=18 {
        cells[19 * SIDE + x] = wall.clone();
        cells[21 * SIDE + x] = wall.clone();
    }
    let mut heights = Heights::default();
    heights.add(&Sector {
        x: 0,
        y: 0,
        id: 0,
        liquids: [0; 2],
        cells,
        statics: Vec::new(),
        layers: Vec::new(),
        buildings: Vec::new(),
    });
    let seed = (0_u32..1000)
        .find(|&s| Rng::of(s, 0, 0).below(11) == 0)
        .expect("seed rolling 0 mod 11");
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, crate::groups::GroupsPlugin))
        .add_message::<crate::voices::Speak>()
        .add_message::<Push>()
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<SwoopPassed>()
        .add_message::<crate::fight::DecidesAtRange>()
        .init_resource::<crate::frame::WorldTick>()
        .insert_resource(Minds {
            rng: Rng::of(seed, 0, 0),
            ..Default::default()
        })
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .insert_resource(heights)
        .add_systems(Update, pursue.in_set(Thinks).in_set(Step::Crowd));
    app.world_mut()
        .resource_mut::<crate::frame::WorldTick>()
        .seconds = Some(0.1);
    let hero_at = at_cell(10.0, 20.0);
    let dasher_at = at_cell(15.0, 20.0);
    app.world_mut()
        .spawn((Transform::from_translation(hero_at), Body::standing()));
    let bystander_a = app.world_mut().spawn_empty().id();
    let bystander_b = app.world_mut().spawn_empty().id();
    {
        let mut crowd = app.world_mut().resource_mut::<Crowd>();
        crowd.add((12, 20), bystander_a, InTheWay::of(0, 0, None));
        crowd.add((13, 20), bystander_b, InTheWay::of(0, 0, None));
    }
    let mut mind = Mind::new(
        dasher_at,
        0x1,
        (false, true),
        None,
        [70.0, 180.0],
        (minds::DASHER, 2),
    );
    mind.side = 2;
    assert!(mind.send_at_hero());
    let dasher = app
        .world_mut()
        .spawn((
            mind,
            Transform::from_translation(dasher_at),
            InTheWay::of(0, 0, None),
            crate::buildings::Layered {
                building: None,
                layer: 0,
                open: false,
            },
        ))
        .id();
    app.update();
    let after = app.world().get::<Transform>(dasher).unwrap().translation;
    assert!(
        after.x < dasher_at.x - 50.0,
        "expected type 56 dasher to dash past corridor bystanders, got {after:?} from {dasher_at:?}"
    );
}

#[test]
fn way_onto_rejects_out_of_world_target_before_leg() {
    let heights = open_field();
    let inside = at_cell(10.0, 10.0);
    // Far out-of-world negative target (>25 cells away so `nearer` would otherwise pull it onto
    // an in-world leg): rejected by `0x4FABE0`'s `0..6400` bounds check.
    let far_negative = Spot::new(-2000.0, 10.0 * crate::iso::CELL);
    assert!(!way_onto(inside, None, (far_negative, None), &heights));
    let far_past_max = Spot::new(6500.0 * crate::iso::CELL, 10.0 * crate::iso::CELL);
    assert!(!way_onto(inside, None, (far_past_max, None), &heights));
    let near_inside = Spot::new(15.0 * crate::iso::CELL, 10.0 * crate::iso::CELL);
    assert!(way_onto(inside, None, (near_inside, None), &heights));
}

#[test]
fn riding_partner_is_stopped_unless_spared_and_non_riding_stop_skips_door_substates() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<Nearest>()
        .add_systems(Update, reaim);
    let at = at_cell(10.0, 10.0);
    let target = at + Vec3::X * 50.0;
    let horse = app.world_mut().spawn_empty().id();
    let seat = crate::riding::Seat::Riding {
        horse,
        speeds: [70.0, 180.0],
        offset: Vec3::ZERO,
    };

    // Case 1: riding hero partner without state 1/4/8/12 is stopped when follower ends within
    // `within`.
    let mut body = Body::standing();
    body.send_onto(at + Vec3::X * 300.0, None);
    let hero = app
        .world_mut()
        .spawn((Transform::from_translation(at), body, seat))
        .id();
    let mut follower_mind = Mind::new(at, 0x400, (false, false), None, [70.0, 180.0], (200, 3));
    follower_mind.partner = Some(hero);
    let follower = app
        .world_mut()
        .spawn((
            Transform::from_translation(at),
            follower_mind,
            Walk::to(target, None, 70.0).within(100.0),
        ))
        .id();
    app.update();
    assert!(app.world().get::<Walk>(follower).is_none());
    assert!(!app.world().get::<Body>(hero).unwrap().ordered());

    // Case 2: riding hero in AI state 12 (`Collects`) is spared while follower's walk still ends.
    app.world_mut()
        .get_mut::<Body>(hero)
        .unwrap()
        .send_onto(at + Vec3::X * 300.0, None);
    app.world_mut()
        .entity_mut(hero)
        .insert(crate::pickup::Collects::seeking());
    app.world_mut()
        .entity_mut(follower)
        .insert(Walk::to(target, None, 70.0).within(100.0));
    app.update();
    assert!(app.world().get::<Walk>(follower).is_none());
    assert!(app.world().get::<Body>(hero).unwrap().ordered());

    // Case 3: non-riding NPC partner stop is skipped when the follower is in door sub-state 2/3
    // (`mind.door.is_some() && mind.entering.is_none()`), and stops once clear of it.
    let partner_npc = app
        .world_mut()
        .spawn((
            Transform::from_translation(at + Vec3::X * 40.0),
            InTheWay::of(0, 0, None),
            Mind::new(at, 0x400, (false, false), None, [70.0, 180.0], (200, 3)),
        ))
        .id();
    let door = app.world_mut().spawn_empty().id();
    let mut door_mind = Mind::new(at, 0x400, (false, false), None, [70.0, 180.0], (200, 3));
    door_mind.partner = Some(partner_npc);
    door_mind.door = Some(door);
    let door_walker = app
        .world_mut()
        .spawn((
            Transform::from_translation(at),
            door_mind,
            Walk::to(at + Vec3::X * 300.0, None, 70.0).within(100.0),
        ))
        .id();
    app.update();
    assert!(
        app.world().get::<Walk>(door_walker).is_some(),
        "non-riding partner stop must be skipped in AI sub-state 2/3"
    );
    app.world_mut().get_mut::<Mind>(door_walker).unwrap().door = None;
    app.update();
    assert!(app.world().get::<Walk>(door_walker).is_none());
}

#[test]
fn own_id_reaches_skips_creatures_but_stops_at_category_4_objects_and_way_onto_gated_enforces_gates()
 {
    let heights = open_field();
    let here = at_cell(30.0, 20.0);
    let target = spot(at_cell(36.0, 20.0));
    let mut world = World::new();
    let guard = world.spawn_empty().id();
    let mut crowd = Crowd::default();
    crowd.add((33, 20), guard, InTheWay::of(0, 0, None));
    assert!(reaches(here, None, target, &heights, Some(&crowd)));

    // Place a 3-cell vertical wall of category-4 objects so the straight-way single-cell detour
    // cannot step around them (`0x4FCC80` + `0x4F7E10`).
    for dy in -1..=1 {
        let obj = world.spawn_empty().id();
        crowd.add((33, 20 + dy), obj, InTheWay::object(None));
    }
    assert!(!reaches(here, None, target, &heights, Some(&crowd)));

    // `way_onto_gated` (`0x4F7710`) enforces unwalkable-start and 1,300-unit townsperson gates.
    let unowned_gate = WayGate {
        exempt_start: false,
        hero_follower: false,
        flags: 0x8,
    };
    let follower_gate = WayGate {
        exempt_start: true,
        hero_follower: true,
        flags: 0x8,
    };
    let far_spot = spot(at_cell(60.0, 20.0)); // > 1,300 units from (30, 20)
    assert!(!way_onto_gated(
        here,
        None,
        (far_spot, None),
        0,
        unowned_gate,
        &heights,
        None,
    ));
    assert!(way_onto_gated(
        here,
        None,
        (far_spot, None),
        0,
        follower_gate,
        &heights,
        None,
    ));
    // Unwalkable start cell (outside open_field at cell (-5, -5) vs inside closed cell):
    let closed_house = Heights::house();
    let wall_pos = at_cell(4.0, 4.0); // wall cell on ground in Heights::house()
    let open_goal = spot(at_cell(5.0, 9.0));
    assert!(!closed_house.walkable_on((4, 4), None));
    assert!(!way_onto_gated(
        wall_pos,
        None,
        (open_goal, None),
        0,
        unowned_gate,
        &closed_house,
        None,
    ));
    assert!(way_onto_gated(
        wall_pos,
        None,
        (open_goal, None),
        0,
        follower_gate,
        &closed_house,
        None,
    ));
}

#[test]
fn wide_way_onto_bypasses_corner_check_on_goal_and_crowd_goal_neighbours() {
    // #7155 (`0x4F8560`, `0x4F9410`): a wide walker (`radius = 1`) reaches a target cell adjacent
    // to water/boulders (`Goal::Cell` marks `to`), and with `crowd` occupying the target cell in a
    // tight corner (`+0x259 = 0`) `Goal::Around` marks the target's walkable eight neighbours so
    // `way_onto_gated` succeeds too.
    use opensacred_data::world::{Cell, SIDE, Sector};
    let mut sector = Sector {
        x: 0,
        y: 0,
        id: 0,
        liquids: [0; 2],
        cells: vec![
            Cell {
                tile: 0,
                overlays: Vec::new(),
                heights: [0; 4],
                light: [255; 4],
                heights2: [0; 4],
                offsets: [0; 2],
                flags: 0,
                ground: 0x40,
            };
            SIDE * SIDE
        ],
        statics: Vec::new(),
        layers: Vec::new(),
        buildings: Vec::new(),
    };
    // River/boulder wall at y = 11..=13 with a 3-cell-wide ford at x = 8..=10, plus a 1-cell nook
    // behind the wall at (15, 10) flanked by walls at (14, 10) and (16, 10), so its approach
    // (15, 9) fails `wide_passes(radius=1)` while (15, 8) behind it is wide-passable.
    for y in 11..=13 {
        for x in 0..SIDE {
            if !(8..=10).contains(&x) {
                sector.cells[y * SIDE + x].ground = 0x92;
            }
        }
    }
    sector.cells[10 * SIDE + 14].ground = 0x92;
    sector.cells[10 * SIDE + 16].ground = 0x92;

    let mut heights = Heights::default();
    heights.add(&sector);

    // Target at (12, 10) directly behind the riverbank (11..13, 11): `wide_passes((12, 10), 1)` is
    // false, while (12, 9) behind it is wide-passable.
    let from = at_cell(12.0, 18.0);
    let behind_bank = spot(at_cell(12.0, 10.0));
    assert!(way_onto_wide(from, None, (behind_bank, None), 1, &heights));

    // Target tucked in the 1-cell nook at (15, 10): without `crowd`, `Goal::Cell` marks only
    // (15, 10) so narrow approach (15, 9) rejects a wide walker; with `crowd` occupying (15, 10)
    // (`+0x259 = 0`), `Goal::Around` marks (15, 9) passable so `way_onto_gated` succeeds.
    let nook = spot(at_cell(15.0, 10.0));
    assert!(!way_onto_wide(from, None, (nook, None), 1, &heights));
    let mut world = World::new();
    let (giant, hero) = (world.spawn_empty().id(), world.spawn_empty().id());
    let mut crowd = Crowd::default();
    crowd.add((15, 10), hero, InTheWay::of(0, 0, None));
    let gate = WayGate {
        exempt_start: true,
        hero_follower: false,
        flags: 0x1,
    };
    assert!(way_onto_gated(
        from,
        None,
        (nook, None),
        1,
        gate,
        &heights,
        Some((&crowd, giant)),
    ));
}

#[test]
fn idle_action_stroll_requires_clear_straight_way_before_ordering() {
    // `0x54EA30` tests `0x4FCC80` at `0x54F261` (own id, flag 0) before ordering an idle stroll:
    // on open ground a strolling creature gets a `Walk`, while surrounded by closed cells it does
    // not.
    let run_stroll = |heights: Heights| -> bool {
        let mut app = App::new();
        let mut tick = crate::frame::WorldTick::default();
        tick.seconds = Some(0.5);
        let mut nearest = Nearest::default();
        nearest.looked = true;
        app.add_plugins(MinimalPlugins)
            .insert_resource(Minds {
                rng: crate::seed::dice(42),
                specials_origin: None,
            })
            .init_resource::<Crowd>()
            .insert_resource(nearest)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Clock>()
            .init_resource::<Daemon>()
            .insert_resource(heights)
            .insert_resource(tick)
            .insert_resource(FightRules::default())
            .insert_resource(crate::fight::Experience::default())
            .add_systems(Update, think);
        let at = at_cell(30.0, 20.0);
        // Place hero within `minds::RANGE` and past `WAKES` with `looked = true`, so the hostile
        // creature runs `idle_action` (`0x54EA30`) each tick.
        app.world_mut().spawn((
            Transform::from_translation(at_cell(45.0, 20.0)),
            Body::standing(),
        ));
        let mind = Mind::new(at, 0x1, (false, false), None, [70.0, 180.0], (76, 2));
        let creature = app
            .world_mut()
            .spawn((
                mind,
                Transform::from_translation(at),
                InTheWay::of(0, 0, None),
                Layered::of(&Heights::default(), None, 0),
            ))
            .id();
        for _ in 0..40 {
            app.update();
            if app.world().get::<Walk>(creature).is_some() {
                return true;
            }
        }
        false
    };
    assert!(
        run_stroll(open_field()),
        "open ground should allow idle-action strolls"
    );
    assert!(
        !run_stroll(Heights::default()),
        "unloaded/closed terrain should suppress idle-action strolls via 0x54F261"
    );
}

#[test]
fn pass_terror_checks_effect_855_on_npc_arms() {
    use opensacred_rules::fight::{Bonus, CAGING, ItemValues};
    let mut item = ItemValues::default();
    item.bonuses[0] = Bonus {
        condition: 0,
        effect: CAGING,
        value: 100,
    };
    let mut app = App::new();
    app.init_resource::<Minds>()
        .add_message::<SwoopPassed>()
        .add_systems(Update, pass_terror);
    let target = app
        .world_mut()
        .spawn(crate::npcs::Arms::wearing_values(item))
        .id();
    let flyer = app
        .world_mut()
        .spawn((
            Mind::new(Vec3::ZERO, 0x1, (false, true), None, [70.0, 180.0], (76, 2)),
            Walk::run(Vec3::X, None, 180.0),
        ))
        .id();
    app.world_mut().write_message(SwoopPassed { flyer, target });
    app.update();
    assert!(
        app.world().get::<Walk>(flyer).is_none(),
        "NPC wearing effect 855 should set the swooping flyer down"
    );
    let spawned = app
        .world_mut()
        .query::<&DespawnOnExit<crate::game::AppState>>()
        .iter(app.world())
        .count();
    assert_eq!(
        spawned,
        usize::try_from(minds::PASS_CAGES).unwrap(),
        "effect 855 with value 100 should cage the swooping flyer with PASS_CAGES cages"
    );
}

#[test]
fn mounted_black_rider_turns_mount_by_mount_facing_on_strikes_refused_and_shots() {
    // docs/re/horses.md, "Fighting from horseback" and "The black riders" (`0x4E50CC`,
    // `0x4DCF82`): attacking mounted riders turn their mount by `mount_facing`.
    use opensacred_rules::horses::MountTurn;

    let run = |ranged: bool, offset: Vec3, off_floor: bool, expect_strikes: bool| -> Quat {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<crate::voices::Speak>()
            .add_message::<Push>()
            .add_message::<crate::fight::Hit>()
            .add_message::<crate::sfx::Blow>()
            .add_message::<SwoopPassed>()
            .add_message::<crate::fight::DecidesAtRange>()
            .init_resource::<Minds>()
            .init_resource::<Crowd>()
            .init_resource::<Nearest>()
            .insert_resource(open_field())
            .add_systems(Update, pursue);
        let hero_at = at_cell(10.0, 10.0);
        let rider_at = hero_at + offset;
        let hero = app
            .world_mut()
            .spawn((Transform::from_translation(hero_at), Body::standing()))
            .id();
        let layered = crate::buildings::Layered {
            building: None,
            layer: 0,
            open: false,
        };
        let horse = app
            .world_mut()
            .spawn((
                Transform::from_translation(rider_at),
                InTheWay::of(0, 0, None),
                layered,
                Mind::new(
                    rider_at,
                    0,
                    (false, false),
                    None,
                    [100.0, 200.0],
                    (minds::BLACK_HORSE, 4),
                ),
            ))
            .id();
        let mut mind = Mind::new(
            rider_at,
            0x1,
            (false, true),
            None,
            [100.0, 200.0],
            (minds::BLACK_RIDER, 2),
        );
        mind.ranged = ranged;
        mind.side = 5;
        mind.thinks.rides = true;
        assert!(mind.send_at_hero());
        let rider = app
            .world_mut()
            .spawn((
                mind,
                Transform::from_translation(rider_at),
                InTheWay::of(0, 0, None),
                layered,
                crate::riding::Seat::Riding {
                    horse,
                    speeds: [100.0, 200.0],
                    offset: Vec3::ZERO,
                },
            ))
            .id();
        if expect_strikes {
            let struck = (0..10).any(|_| {
                app.update();
                app.world().get::<Strikes>(rider).is_some()
            });
            assert!(struck, "ranged={ranged} rider never entered Strikes");
        } else {
            // Stand nearer than the band's lower bound on the same floor first so `pursue`
            // steps back and sets `stepped = true`, then move the hero to another floor and
            // clear `Walk` at `rider_at` so the next tick enters `Pursues::Refused`.
            app.world_mut()
                .get_mut::<Transform>(rider)
                .unwrap()
                .translation = hero_at + Vec3::new(20.0, 0.0, 0.0);
            let stepped = (0..10).any(|_| {
                app.update();
                app.world().get::<Walk>(rider).is_some()
            });
            assert!(stepped, "rider never stepped back before Refused");
            if off_floor {
                app.world_mut()
                    .entity_mut(hero)
                    .insert(Body::standing_on(Some((0, 0, 1))));
            }
            {
                let mut transform = app.world_mut().get_mut::<Transform>(rider).unwrap();
                transform.translation = rider_at;
                transform.rotation = Quat::IDENTITY;
            }
            app.world_mut().entity_mut(rider).remove::<Walk>();
            app.update();
            assert!(app.world().get::<Strikes>(rider).is_none());
        }
        app.world().get::<Transform>(rider).unwrap().rotation
    };

    let sample = Mind::new(
        Vec3::ZERO,
        0x1,
        (false, false),
        None,
        [100.0, 200.0],
        (minds::BLACK_RIDER, 2),
    );
    let reach = minds::reach_f32(sample.thinks.size(), minds::SIZE);
    let melee_offset = Vec3::new(3.0, 0.0, 1.0).normalize() * (reach - 1.0);
    let expected_strike = crate::riding::mount_facing(
        -melee_offset,
        MountTurn::Strike,
        (minds::BLACK_RIDER, minds::BLACK_HORSE),
    )
    .unwrap();
    // 1. Melee `Pursues::Strikes` -> `MountTurn::Strike` (`-0.79` rad).
    let strike_rot = run(false, melee_offset, false, true);
    assert!(
        strike_rot.dot(expected_strike).abs() > 0.999,
        "Strikes: actual={strike_rot:?} expected={expected_strike:?}"
    );
    // 2. Melee `Pursues::Refused` (hero on another floor) -> `MountTurn::Strike` (`-0.79` rad).
    let refused_rot = run(false, melee_offset, true, false);
    assert!(
        refused_rot.dot(expected_strike).abs() > 0.999,
        "Refused: actual={refused_rot:?} expected={expected_strike:?}"
    );
    // 3. Standing bow `Pursues::Shoots` (within 250..650) -> `MountTurn::Shot` (`+1.479` rad).
    let shot_offset = Vec3::new(400.0, 0.0, 120.0);
    let expected_shot = crate::riding::mount_facing(
        -shot_offset,
        MountTurn::Shot,
        (minds::BLACK_RIDER, minds::BLACK_HORSE),
    )
    .unwrap();
    let shot_rot = run(true, shot_offset, false, true);
    assert!(
        shot_rot.dot(expected_shot).abs() > 0.999,
        "Shoots: actual={shot_rot:?} expected={expected_shot:?}"
    );
}

#[test]
fn a_follower_leaves_combat_when_its_foe_turns_peaceful_and_joins_the_party() {
    // #7124 / #7076 (`0x4E0A06`, `0x4DC3D3`, `0x4DB8ED`, `0x4E7B50`, `0x4E8505`): a fighting
    // follower (Wilbur, type 83, unmarked) attacking a hostile quest NPC (quest 603's groom,
    // type 671) chains while the target stays hostile, and stops combat at once—clearing walk,
    // strikes, strike-end, and post-shot wait—once the target turns peaceful and joins the party.
    let chain_seed = (0_u32..1000)
        .find(|&s| Rng::of(s, 0, 0).below(5) != 0)
        .expect("seed rolling non-zero mod 5 for unmarked chain");
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<crate::voices::Speak>()
        .add_message::<Push>()
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<SwoopPassed>()
        .add_message::<crate::fight::DecidesAtRange>()
        .init_resource::<crate::frame::WorldTick>()
        .insert_resource(Minds {
            rng: Rng::of(chain_seed, 0, 0),
            ..Default::default()
        })
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .insert_resource(open_field())
        .add_systems(Update, pursue.in_set(Thinks).in_set(Step::Crowd));
    app.world_mut()
        .resource_mut::<crate::frame::WorldTick>()
        .seconds = Some(0.1);
    let layered = crate::buildings::Layered {
        building: None,
        layer: 0,
        open: false,
    };
    let hero_at = at_cell(10.5, 10.5);
    let hero = app
        .world_mut()
        .spawn((Transform::from_translation(hero_at), Body::standing()))
        .id();
    let wilbur_at = at_cell(12.5, 10.5);
    let mut wilbur_mind = Mind::new(
        wilbur_at,
        minds::FOLLOWS,
        (false, true),
        None,
        [70.0, 180.0],
        (83, 3),
    );
    wilbur_mind.side = crate::followers::HIRED_SIDE;
    let mut groom_mind = Mind::new(
        wilbur_at,
        0x1,
        (false, true),
        None,
        [70.0, 180.0],
        (671, 14),
    );
    groom_mind.side = 2;
    let reach = minds::reach_f32(wilbur_mind.size(), groom_mind.size());
    let groom_at = wilbur_at + Vec3::X * reach;
    let groom = app
        .world_mut()
        .spawn((
            groom_mind,
            Transform::from_translation(groom_at),
            InTheWay::of(0, 0, None),
            layered,
            crate::fight::Health {
                current: 100,
                most: 100,
                level: 5,
            },
        ))
        .id();
    assert!(wilbur_mind.send_at(groom));
    let wilbur = app
        .world_mut()
        .spawn((
            wilbur_mind,
            crate::followers::Follower::of(hero),
            Transform::from_translation(wilbur_at),
            InTheWay::of(0, 0, None),
            layered,
            crate::npcs::StrikeEnded,
        ))
        .id();
    // While the groom is hostile, unmarked Wilbur stays in combat and chains his next strike.
    app.update();
    assert!(app.world().get::<Mind>(wilbur).unwrap().fighting());
    assert_eq!(app.world().get::<Mind>(wilbur).unwrap().foe(), Some(groom));
    assert!(app.world().get::<Strikes>(wilbur).is_some());

    // Groom surrenders (`_0E` -> side 3) and joins the party as an escort (`_37`).
    app.world_mut().get_mut::<Mind>(groom).unwrap().side = crate::followers::HIRED_SIDE;
    app.world_mut()
        .entity_mut(groom)
        .insert(crate::followers::Follower::of(hero));
    app.world_mut().resource_mut::<Minds>().rng = Rng::of(chain_seed, 0, 0);
    app.world_mut()
        .entity_mut(wilbur)
        .insert((Walk::run(groom_at, None, 180.0), crate::npcs::StrikeEnded));
    // Also check a ranged follower waiting in `ShotEnded` against the now-allied groom.
    let mut archer_mind = Mind::new(
        at_cell(16.5, 10.5),
        minds::FOLLOWS,
        (false, true),
        None,
        [70.0, 180.0],
        (307, 3),
    );
    archer_mind.side = crate::followers::HIRED_SIDE;
    archer_mind.ranged = true;
    assert!(archer_mind.send_at(groom));
    let archer = app
        .world_mut()
        .spawn((
            archer_mind,
            crate::followers::Follower::of(hero),
            Transform::from_translation(at_cell(16.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
            crate::npcs::ShotEnded::default(),
        ))
        .id();
    app.update();
    let world = app.world();
    let wilbur_after = world.get::<Mind>(wilbur).unwrap();
    assert!(!wilbur_after.fighting());
    assert!(wilbur_after.foe().is_none());
    assert!(world.get::<Walk>(wilbur).is_none());
    assert!(world.get::<Strikes>(wilbur).is_none());
    assert!(world.get::<crate::npcs::StrikeEnded>(wilbur).is_none());
    let archer_after = world.get::<Mind>(archer).unwrap();
    assert!(!archer_after.fighting());
    assert!(archer_after.foe().is_none());
    assert!(world.get::<crate::npcs::ShotEnded>(archer).is_none());
}

#[test]
fn a_creature_fighting_the_hero_leaves_combat_when_it_turns_peaceful() {
    // `0x4E0A06`, `0x4DC3D3`, `0x4E8505`, `0x4E0515`: melee and ranged creatures fighting the
    // hero leave combat when they turn peaceful or when any creature fighting the hero is turned
    // by effect 14 (including a turned peaceful creature).
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<crate::voices::Speak>()
        .add_message::<Push>()
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<SwoopPassed>()
        .add_message::<crate::fight::DecidesAtRange>()
        .init_resource::<crate::frame::WorldTick>()
        .init_resource::<Minds>()
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .insert_resource(open_field())
        .add_systems(Update, pursue.in_set(Thinks).in_set(Step::Crowd));
    app.world_mut()
        .resource_mut::<crate::frame::WorldTick>()
        .seconds = Some(0.1);
    let layered = crate::buildings::Layered {
        building: None,
        layer: 0,
        open: false,
    };
    let hero_at = at_cell(10.5, 10.5);
    let hero = app
        .world_mut()
        .spawn((Transform::from_translation(hero_at), Body::standing()))
        .id();
    let mut melee_mind = Mind::new(
        at_cell(12.5, 10.5),
        0x1,
        (false, true),
        None,
        [70.0, 180.0],
        (671, 14),
    );
    melee_mind.side = 2;
    assert!(melee_mind.send_at_hero());
    melee_mind.side = 3;
    let melee = app
        .world_mut()
        .spawn((
            melee_mind,
            Transform::from_translation(at_cell(12.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
            Walk::run(hero_at, None, 180.0),
            Strikes::for_test(hero),
            crate::npcs::StrikeEnded,
        ))
        .id();
    let mut ranged_mind = Mind::new(
        at_cell(16.5, 10.5),
        0x1,
        (false, true),
        None,
        [70.0, 180.0],
        (307, 2),
    );
    ranged_mind.ranged = true;
    ranged_mind.side = 2;
    assert!(ranged_mind.send_at_hero());
    ranged_mind.side = 3;
    let ranged = app
        .world_mut()
        .spawn((
            ranged_mind,
            Transform::from_translation(at_cell(16.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
            crate::npcs::ShotEnded::default(),
        ))
        .id();
    let mut turned_hostile_mind = Mind::new(
        at_cell(13.5, 10.5),
        0x1,
        (false, true),
        None,
        [70.0, 180.0],
        (76, 2),
    );
    turned_hostile_mind.side = 2;
    assert!(turned_hostile_mind.send_at_hero());
    turned_hostile_mind.turned = true;
    let turned_hostile = app
        .world_mut()
        .spawn((
            turned_hostile_mind,
            Transform::from_translation(at_cell(13.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    let mut turned_peaceful_mind = Mind::new(
        at_cell(14.5, 10.5),
        0x1,
        (false, true),
        None,
        [70.0, 180.0],
        (671, 14),
    );
    turned_peaceful_mind.side = 3;
    turned_peaceful_mind.turned = true;
    assert!(turned_peaceful_mind.send_at_hero());
    let turned_peaceful = app
        .world_mut()
        .spawn((
            turned_peaceful_mind,
            Transform::from_translation(at_cell(14.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    app.update();
    let world = app.world();
    assert!(!world.get::<Mind>(melee).unwrap().fighting());
    assert!(world.get::<Walk>(melee).is_none());
    assert!(world.get::<Strikes>(melee).is_none());
    assert!(world.get::<crate::npcs::StrikeEnded>(melee).is_none());
    assert!(!world.get::<Mind>(ranged).unwrap().fighting());
    assert!(world.get::<crate::npcs::ShotEnded>(ranged).is_none());
    assert!(!world.get::<Mind>(turned_hostile).unwrap().fighting());
    assert!(!world.get::<Mind>(turned_peaceful).unwrap().fighting());
}

#[test]
fn a_strike_chain_group_fallback_skips_non_hostile_group_members() {
    // `0x4DB8A0` (`0x4DB8ED`, `0x4DBA7C`): group-member fallback for strike chaining requires the
    // group member to be hostile to the attacker, not merely alive with a clear straight way.
    use opensacred_data::world::{Cell, SIDE, Sector};
    let walkable = Cell {
        tile: 0,
        overlays: Vec::new(),
        heights: [0; 4],
        light: [255; 4],
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let wall = Cell {
        ground: 0x01,
        ..walkable.clone()
    };
    let mut cells = vec![walkable; SIDE * SIDE];
    for y in 18..=22 {
        cells[y * SIDE + 12] = wall.clone();
    }
    let mut heights = Heights::default();
    heights.add(&Sector {
        x: 0,
        y: 0,
        id: 0,
        liquids: [0; 2],
        cells,
        statics: Vec::new(),
        layers: Vec::new(),
        buildings: Vec::new(),
    });
    let seed = (0_u32..1000)
        .find(|&s| Rng::of(s, 0, 0).below(4) == 0)
        .expect("seed rolling 0 mod 4");
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, crate::groups::GroupsPlugin))
        .add_message::<crate::voices::Speak>()
        .add_message::<Push>()
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<SwoopPassed>()
        .add_message::<crate::fight::DecidesAtRange>()
        .init_resource::<crate::frame::WorldTick>()
        .insert_resource(Minds {
            rng: Rng::of(seed, 0, 0),
            ..Default::default()
        })
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .insert_resource(heights)
        .add_systems(Update, pursue.in_set(Thinks).in_set(Step::Crowd));
    app.world_mut()
        .resource_mut::<crate::frame::WorldTick>()
        .seconds = Some(0.1);
    app.world_mut().spawn((
        Transform::from_translation(at_cell(14.0, 20.0)),
        Body::standing(),
    ));
    let layered = crate::buildings::Layered {
        building: None,
        layer: 0,
        open: false,
    };
    let striker_at = crate::iso::ground(11.7, 20.5);
    let mut foe_mind = Mind::new(striker_at, 0x1, (false, true), None, [70.0, 180.0], (76, 2));
    foe_mind.side = 1;
    foe_mind.group = Some(7);
    let mut striker_mind = Mind::new(striker_at, 0x1, (false, true), None, [70.0, 180.0], (76, 2));
    striker_mind.side = 2;
    let reach = minds::reach_f32(striker_mind.size(), foe_mind.size());
    let foe_at = striker_at + Vec3::X * reach;
    let foe = app
        .world_mut()
        .spawn((
            foe_mind,
            crate::groups::Listed::default(),
            Transform::from_translation(foe_at),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    // Group mate has an open straight way, but shares side 2 with striker (non-hostile).
    let mate_at = crate::iso::ground(10.5, 20.5);
    let mut mate_mind = Mind::new(mate_at, 0x1, (false, true), None, [70.0, 180.0], (76, 2));
    mate_mind.side = 2;
    mate_mind.group = Some(7);
    app.world_mut().spawn((
        mate_mind,
        crate::groups::Listed::default(),
        Transform::from_translation(mate_at),
        InTheWay::of(0, 0, None),
        layered,
    ));
    assert!(striker_mind.send_at(foe));
    let striker = app
        .world_mut()
        .spawn((
            striker_mind,
            Transform::from_translation(striker_at),
            InTheWay::of(0, 0, None),
            layered,
            crate::npcs::StrikeEnded,
        ))
        .id();
    app.update();
    assert!(app.world().get::<Strikes>(striker).is_none());
}

#[test]
fn a_creature_leaves_combat_on_zero_hp_foe_or_dismounted_hero_horse() {
    // `0x4E06A2` (`0x549080`) stops pursuit against a 0-HP foe before `Dies` removes its `Mind`,
    // and `0x42381F`–`0x423846` keeps a hostile attacker on a hero-ridden horse only while ridden.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<crate::voices::Speak>()
        .add_message::<Push>()
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<SwoopPassed>()
        .add_message::<crate::fight::DecidesAtRange>()
        .init_resource::<crate::frame::WorldTick>()
        .init_resource::<Minds>()
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .insert_resource(open_field())
        .add_systems(Update, pursue.in_set(Thinks).in_set(Step::Crowd));
    app.world_mut()
        .resource_mut::<crate::frame::WorldTick>()
        .seconds = Some(0.1);
    let layered = crate::buildings::Layered {
        building: None,
        layer: 0,
        open: false,
    };
    let horse_at = at_cell(12.5, 10.5);
    let mut horse_mind = Mind::new(horse_at, 0, (false, false), None, [100.0, 200.0], (518, 4));
    horse_mind.side = 4;
    let horse = app
        .world_mut()
        .spawn((
            horse_mind,
            Transform::from_translation(horse_at),
            InTheWay::of(0, 0, None),
            layered,
            crate::fight::Health {
                current: 100,
                most: 100,
                level: 1,
            },
        ))
        .id();
    let hero = app
        .world_mut()
        .spawn((
            Transform::from_translation(horse_at),
            Body::standing(),
            crate::riding::Seat::Riding {
                horse,
                speeds: [100.0, 200.0],
                offset: Vec3::ZERO,
            },
        ))
        .id();
    let mut vs_horse_mind = Mind::new(
        at_cell(14.5, 10.5),
        0x1,
        (false, true),
        None,
        [70.0, 180.0],
        (76, 2),
    );
    vs_horse_mind.side = 2;
    assert!(vs_horse_mind.send_at(horse));
    let vs_horse = app
        .world_mut()
        .spawn((
            vs_horse_mind,
            Transform::from_translation(at_cell(14.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    let mut dying_foe_mind = Mind::new(
        at_cell(18.5, 10.5),
        0x1,
        (false, true),
        None,
        [70.0, 180.0],
        (76, 2),
    );
    dying_foe_mind.side = 2;
    let dying_foe = app
        .world_mut()
        .spawn((
            dying_foe_mind,
            Transform::from_translation(at_cell(18.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
            crate::fight::Health {
                current: 0,
                most: 100,
                level: 1,
            },
        ))
        .id();
    let mut follower_mind = Mind::new(
        at_cell(16.5, 10.5),
        minds::FOLLOWS,
        (false, true),
        None,
        [70.0, 180.0],
        (83, 3),
    );
    follower_mind.side = crate::followers::HIRED_SIDE;
    assert!(follower_mind.send_at(dying_foe));
    let follower = app
        .world_mut()
        .spawn((
            follower_mind,
            Transform::from_translation(at_cell(16.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
            Walk::run(at_cell(18.5, 10.5), None, 180.0),
            Strikes::for_test(dying_foe),
        ))
        .id();
    // Tick 1: hero rides horse -> goblin stays fighting horse; 0-HP foe -> follower leaves fight.
    app.update();
    assert!(app.world().get::<Mind>(vs_horse).unwrap().fighting());
    assert!(!app.world().get::<Mind>(follower).unwrap().fighting());
    assert!(app.world().get::<Walk>(follower).is_none());
    assert!(app.world().get::<Strikes>(follower).is_none());

    // Tick 2: hero dismounts -> unridden side-4 horse is friendly to side-2 goblin, who stops.
    app.world_mut()
        .entity_mut(hero)
        .remove::<crate::riding::Seat>();
    app.update();
    assert!(!app.world().get::<Mind>(vs_horse).unwrap().fighting());
    assert!(app.world().get::<Mind>(vs_horse).unwrap().foe().is_none());
}

#[test]
fn cross_floor_come_on_leash_before_cast_home_floor_and_moving_blocked_skip() {
    // #7296 (`0x4E2066`, `0x4E4023`, `0x4E4509`, `0x4E1F6A`):
    // 1. Cross-floor NPC `come_on` sets `.onto(target_level)`.
    // 2. `mind.leash` runs before `mind.cast` (does not mutate caster state) and `GoesBack` sets
    //    `.onto(home_level)`.
    // 3. Standing `Blocked::GivesUp` leaves fight; moving re-steers skip `mind.blocked`.
    use opensacred_data::world::{Cell, SIDE, Sector};
    let walkable = Cell {
        tile: 0,
        overlays: Vec::new(),
        heights: [0; 4],
        light: [255; 4],
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground: 0x40,
    };
    let wall = Cell {
        ground: 0x01,
        ..walkable.clone()
    };
    let mut cells = vec![walkable; SIDE * SIDE];
    // Complete wall along column 15 so ground-floor straight line and path to (20, 10) fail.
    for y in 0..SIDE {
        cells[y * SIDE + 15] = wall.clone();
    }
    let mut heights = Heights::default();
    heights.add(&Sector {
        x: 0,
        y: 0,
        id: 0,
        liquids: [0; 2],
        cells,
        statics: Vec::new(),
        layers: Vec::new(),
        buildings: Vec::new(),
    });
    let layered = crate::buildings::Layered {
        building: None,
        layer: 0,
        open: false,
    };
    let target_floor: Level = Some((0, 0, 1));
    let home_floor: Level = Some((1, 0, 2));

    let make_app = |heights: Heights| {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<crate::voices::Speak>()
            .add_message::<Push>()
            .add_message::<crate::fight::Hit>()
            .add_message::<crate::sfx::Blow>()
            .add_message::<SwoopPassed>()
            .add_message::<crate::fight::DecidesAtRange>()
            .init_resource::<crate::frame::WorldTick>()
            .init_resource::<Minds>()
            .init_resource::<Crowd>()
            .init_resource::<Nearest>()
            .insert_resource(heights)
            .add_systems(Update, pursue);
        app
    };

    // Case 1: cross-floor come_on carries `.onto(target_floor)` on open ground.
    let mut app = make_app(open_field());
    let hero_at = at_cell(12.5, 10.5);
    app.world_mut().spawn((
        Transform::from_translation(hero_at),
        Body::standing_on(target_floor),
    ));
    let mut comer_mind = Mind::new(
        at_cell(11.5, 10.5),
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (76, 2),
    );
    assert!(comer_mind.send_at_hero());
    let comer = app
        .world_mut()
        .spawn((
            comer_mind,
            Transform::from_translation(at_cell(11.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    app.update();
    let walk = app
        .world()
        .get::<Walk>(comer)
        .expect("cross-floor creature should come on");
    assert_eq!(walk.onto_level(), Some(target_floor));

    // Case 2: caster far from home in another sector leashes BEFORE `mind.cast`, keeping its
    // `home_level` on `GoesBack` without mutating `phase` (`mind.mark()` stays unchanged).
    let mut app = make_app(open_field());
    let far_hero = Vec3::new(6_000.0, 0.0, 0.0);
    app.world_mut()
        .spawn((Transform::from_translation(far_hero), Body::standing()));
    let mut caster_mind = Mind::new(
        Vec3::ZERO,
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (137, 2),
    );
    caster_mind.home_level = Some(home_floor);
    caster_mind.level = 10;
    assert!(caster_mind.send_at_hero());
    let mark_before = caster_mind.mark();
    let caster = app
        .world_mut()
        .spawn((
            caster_mind,
            Transform::from_translation(Vec3::new(5_400.0, 0.0, 0.0)),
            InTheWay::of(0, 0, None),
            layered,
            crate::fight::Ranked(crate::fight::Rank::Boss),
            crate::fight::Health {
                current: 100,
                most: 100,
                level: 10,
            },
        ))
        .id();
    app.update();
    let caster_after = app.world().get::<Mind>(caster).unwrap();
    assert!(
        !caster_after.fighting(),
        "leashed caster should leave fight"
    );
    assert_eq!(
        caster_after.mark(),
        mark_before,
        "mind.leash must run before mind.cast so boss 137 mark is not mutated"
    );
    let back = app
        .world()
        .get::<Walk>(caster)
        .expect("leashed caster should walk home");
    assert_eq!(back.onto_level(), Some(home_floor));

    // Case 3: standing blocked gives up, while moving come-on re-steer skips `mind.blocked`.
    let mut app = make_app(heights);
    let behind_wall = at_cell(20.5, 10.5);
    app.world_mut()
        .spawn((Transform::from_translation(behind_wall), Body::standing()));
    let mut standing_mind = Mind::new(
        at_cell(10.5, 10.5),
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (76, 2),
    );
    assert!(standing_mind.send_at_hero());
    let standing = app
        .world_mut()
        .spawn((
            standing_mind,
            Transform::from_translation(at_cell(10.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    let mut moving_mind = Mind::new(
        at_cell(10.5, 12.5),
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (76, 2),
    );
    assert!(moving_mind.send_at_hero());
    let moving = app
        .world_mut()
        .spawn((
            moving_mind,
            Transform::from_translation(at_cell(10.5, 12.5)),
            InTheWay::of(0, 0, None),
            layered,
            Walk::run(at_cell(12.5, 12.5), None, 180.0).coming_on(),
        ))
        .id();
    app.update();
    assert!(
        !app.world().get::<Mind>(standing).unwrap().fighting(),
        "standing blocked melee gives up"
    );
    assert!(app.world().get::<Walk>(standing).is_none());
    assert!(
        app.world().get::<Mind>(moving).unwrap().fighting(),
        "moving come-on re-steer skips mind.blocked"
    );
    assert!(app.world().get::<Walk>(moving).is_some());
}

#[test]
fn unseen_dominated_stop_combat_and_dead_hero_keeps_npc_combat_and_boss_levelling_running() {
    // #7299 (`0x4E0A18`, `0x4E4C69`, `0x4DC48F`, `0x4DC4AC`):
    // 1. Unseen hero or `DOMINATED` effect calls `mind.stop()` and removes `(Walk, Strikes, ShotEnded)`.
    // 2. While the hero has `Dies`, NPC-vs-NPC combat and state-8 boss levelling proceed, while
    //    creatures fighting the dead hero stop cleanly.
    let layered = crate::buildings::Layered {
        building: None,
        layer: 0,
        open: false,
    };
    let make_app = || {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<crate::voices::Speak>()
            .add_message::<Push>()
            .add_message::<crate::fight::Hit>()
            .add_message::<crate::sfx::Blow>()
            .add_message::<SwoopPassed>()
            .add_message::<crate::fight::DecidesAtRange>()
            .init_resource::<crate::frame::WorldTick>()
            .init_resource::<Minds>()
            .init_resource::<Crowd>()
            .init_resource::<Nearest>()
            .insert_resource(open_field())
            .add_systems(Update, pursue);
        app
    };

    // Case 1: unseen hero + dominated creature both stop and strip Walk/Strikes/ShotEnded.
    let mut app = make_app();
    let hero_at = at_cell(10.5, 10.5);
    let hero = app
        .world_mut()
        .spawn((
            Transform::from_translation(hero_at),
            Body::standing(),
            crate::spells::Unseen {
                left: 5.0,
                after: 0.0,
            },
        ))
        .id();
    let mut chaser_mind = Mind::new(
        at_cell(14.5, 10.5),
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (76, 2),
    );
    assert!(chaser_mind.send_at_hero());
    let chaser = app
        .world_mut()
        .spawn((
            chaser_mind,
            Transform::from_translation(at_cell(14.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
            Walk::run(hero_at, None, 180.0),
            Strikes::for_test(hero),
            crate::npcs::ShotEnded::default(),
        ))
        .id();
    let mut dom_foe_mind = Mind::new(
        at_cell(18.5, 10.5),
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (689, 7),
    );
    dom_foe_mind.side = 7;
    let dom_foe = app
        .world_mut()
        .spawn((
            dom_foe_mind,
            Transform::from_translation(at_cell(18.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    let mut dominated_mind = Mind::new(
        at_cell(16.5, 10.5),
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (76, 2),
    );
    assert!(dominated_mind.send_at(dom_foe));
    let mut dom_effects = crate::effects::Effects::default();
    dom_effects.add(
        opensacred_rules::fight::Effect::new(opensacred_rules::arts::DOMINATED, 0.0),
        10.0,
    );
    let dominated = app
        .world_mut()
        .spawn((
            dominated_mind,
            dom_effects,
            Transform::from_translation(at_cell(16.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
            Walk::run(at_cell(18.5, 10.5), None, 180.0),
            Strikes::for_test(dom_foe),
            crate::npcs::ShotEnded::default(),
        ))
        .id();
    app.update();
    for entity in [chaser, dominated] {
        assert!(!app.world().get::<Mind>(entity).unwrap().fighting());
        assert!(app.world().get::<Walk>(entity).is_none());
        assert!(app.world().get::<Strikes>(entity).is_none());
        assert!(app.world().get::<crate::npcs::ShotEnded>(entity).is_none());
    }

    // Case 2: dead hero (`Dies`) does not freeze NPC-vs-NPC combat or state-8 boss levelling.
    let mut app = make_app();
    let dead_hero = app
        .world_mut()
        .spawn((
            Transform::from_translation(hero_at),
            Body::standing(),
            crate::npcs::Dies::default(),
        ))
        .id();
    let mut hero_attacker_mind = Mind::new(
        at_cell(12.5, 10.5),
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (76, 2),
    );
    assert!(hero_attacker_mind.send_at_hero());
    let hero_attacker = app
        .world_mut()
        .spawn((
            hero_attacker_mind,
            Transform::from_translation(at_cell(12.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
            Walk::run(hero_at, None, 180.0),
            Strikes::for_test(dead_hero),
        ))
        .id();
    let mut guard_mind = Mind::new(
        at_cell(20.5, 10.5),
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (689, 7),
    );
    guard_mind.side = 7;
    let guard = app
        .world_mut()
        .spawn((
            guard_mind,
            Transform::from_translation(at_cell(20.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    let mut boss_archer_mind = Mind::new(
        at_cell(14.5, 10.5),
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (307, 2),
    );
    boss_archer_mind.ranged = true;
    assert!(boss_archer_mind.send_at(guard));
    let boss_archer = app
        .world_mut()
        .spawn((
            boss_archer_mind,
            Transform::from_translation(at_cell(14.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
            crate::fight::Ranked(crate::fight::Rank::Boss),
        ))
        .id();
    app.update();
    assert!(!app.world().get::<Mind>(hero_attacker).unwrap().fighting());
    assert!(app.world().get::<Walk>(hero_attacker).is_none());
    assert!(app.world().get::<Strikes>(hero_attacker).is_none());
    assert!(
        app.world().get::<Strikes>(boss_archer).is_some(),
        "boss archer should shoot NPC foe while hero is dead"
    );
    let decisions: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<crate::fight::DecidesAtRange>>()
        .drain()
        .collect();
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0].creature, boss_archer);
    assert_eq!(decisions[0].hero, dead_hero);
}

#[test]
fn bit_0x80_mid_shot_strike_hired_bow_follower_mid_shot_alarms_and_ranged_guard() {
    // #7301 (`0x535AC6`–`0x535C45`, `0x4DC51A`–`0x4DC577`, `0x46B17F`, `0x535DA6`–`0x535DD3`):
    use bevy::ecs::system::RunSystemOnce;
    let layered = crate::buildings::Layered {
        building: None,
        layer: 0,
        open: false,
    };

    // 1. Bit-0x80 mid-shot strike retargets shot, raises chain, and preserves `after_shot()` so
    //    `ShotEnded` still wakes cleanly once the shot ends.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<crate::fight::Hit>()
        .init_resource::<Minds>()
        .add_systems(Update, turn_on_attackers);
    let hero = app
        .world_mut()
        .spawn((Transform::from_translation(Vec3::ZERO), Body::standing()))
        .id();
    let mut bat_mind = Mind::new(
        at_cell(12.5, 10.5),
        minds::FOLLOWS,
        (false, false),
        None,
        [70.0, 180.0],
        (595, 3),
    );
    bat_mind.side = crate::followers::HIRED_SIDE;
    bat_mind.distracts();
    let bat = app.world_mut().spawn(bat_mind).id();
    let mut rng = Rng::of(50, 39, 10);
    let archer_mind = shot_archer(None, &mut rng);
    assert!(archer_mind.after_shot());
    let archer = app
        .world_mut()
        .spawn((archer_mind, Strikes::shot(hero, 0, 1.0)))
        .id();
    app.world_mut().write_message(crate::fight::Hit {
        attacker: bat,
        target: archer,
        share: 1.0,
        ranged: false,
        art: None,
        fixed: None,
        kind: crate::fight::Kind::Plain,
        word: crate::fight::Word::None,
        ward: false,
        object: false,
        weapon: None,
    });
    app.update();
    let archer_after = app.world().get::<Mind>(archer).unwrap();
    assert_eq!(archer_after.foe(), Some(bat));
    assert!(
        archer_after.after_shot(),
        "bit-0x80 mid-shot strike must keep after_shot() so ShotEnded does not soft-lock"
    );
    assert!((archer_after.chain() - 1.1).abs() < 1e-6);
    assert_eq!(app.world().get::<Strikes>(archer).unwrap().target(), bat);

    // 2. Hired bow follower with `ShotEnded` shoots immediately while hero is fighting (`!hero_idle`).
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<crate::voices::Speak>()
        .add_message::<Push>()
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<SwoopPassed>()
        .add_message::<crate::fight::DecidesAtRange>()
        .init_resource::<crate::frame::WorldTick>()
        .init_resource::<Minds>()
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .insert_resource(open_field())
        .add_systems(Update, pursue);
    let foe_mind = Mind::new(
        at_cell(18.5, 10.5),
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (76, 2),
    );
    let foe = app
        .world_mut()
        .spawn((
            foe_mind,
            Transform::from_translation(at_cell(18.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    let hero = app
        .world_mut()
        .spawn((
            Transform::from_translation(at_cell(10.5, 10.5)),
            Body::standing(),
            crate::attack::Striking::stand_in(),
        ))
        .id();
    let mut hired_mind = Mind::new(
        at_cell(12.5, 10.5),
        minds::FOLLOWS,
        (false, true),
        None,
        [70.0, 180.0],
        (307, 3),
    );
    hired_mind.side = crate::followers::HIRED_SIDE;
    hired_mind.ranged = true;
    assert!(hired_mind.send_at(foe));
    let hired = app
        .world_mut()
        .spawn((
            hired_mind,
            crate::followers::Follower::of(hero),
            Transform::from_translation(at_cell(12.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
            crate::npcs::ShotEnded::default(),
        ))
        .id();
    app.update();
    assert!(app.world().get::<crate::npcs::ShotEnded>(hired).is_none());
    assert!(
        app.world().get::<Strikes>(hired).is_some(),
        "hired bow follower should shoot without stalling in ShotEnded while hero fights"
    );

    // 3. Mid-shot deaf/non-hostile archers ignore hero alarms; dormant `ShotEnded` raiser on
    //    `TAIL_ALARM` wakes dormant group mate instead of sending it at `mind.foe()`.
    let mut world = World::new();
    let hero = world.spawn(Body::standing()).id();
    let mut deaf_mind = shot_archer(Some(9), &mut rng);
    deaf_mind.emerges();
    let deaf = world.spawn((deaf_mind, Strikes::shot(hero, 0, 1.0))).id();
    let mut peaceful_mind = shot_archer(Some(9), &mut rng);
    peaceful_mind.side = 7;
    let peaceful = world
        .spawn((peaceful_mind, Strikes::shot(hero, 0, 1.0)))
        .id();
    let raiser = world.spawn_empty().id();
    world
        .run_system_once(move |mut members: Members| {
            members.raise(Alarm {
                struck: raiser,
                group: 9,
                fights: Some(None),
                entry: Entry::Sent,
            });
        })
        .unwrap();
    assert_eq!(world.get::<Mind>(deaf).unwrap().chain(), 1.0);
    assert_eq!(world.get::<Mind>(peaceful).unwrap().chain(), 1.0);

    // Dormant `ShotEnded` raiser hit on `TAIL_ALARM` wakes dormant group mate (`roused = true`).
    let tail_seed = (0_u32..500)
        .find(|&s| Rng::of(s, 0, 0).below(TAIL_ALARM.0) == TAIL_ALARM.1)
        .expect("seed hitting TAIL_ALARM");
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::fight::Burn>()
        .add_message::<crate::fight::Struck>()
        .insert_resource(Minds {
            rng: Rng::of(tail_seed, 0, 0),
            ..Default::default()
        })
        .init_resource::<Alarmings>()
        .add_systems(Update, (note_hits, raise_alarms).chain());
    let hero = app.world_mut().spawn(Body::standing()).id();
    let dormant_raiser = app
        .world_mut()
        .spawn((
            shot_archer(Some(12), &mut rng),
            crate::npcs::ShotEnded::default(),
        ))
        .id();
    let dormant_mate = app
        .world_mut()
        .spawn((
            shot_archer(Some(12), &mut rng),
            crate::npcs::ShotEnded::default(),
        ))
        .id();
    app.world_mut().write_message(crate::fight::Hit {
        attacker: hero,
        target: dormant_raiser,
        share: 1.0,
        ranged: false,
        art: None,
        fixed: None,
        kind: crate::fight::Kind::Plain,
        word: crate::fight::Word::None,
        ward: false,
        object: false,
        weapon: None,
    });
    app.world_mut().write_message(crate::fight::Struck {
        attacker: Some(hero),
        target: dormant_raiser,
        damage: 10,
        health: 50,
        most: 100,
        shooter: None,
        through: None,
        between: false,
    });
    app.update();
    let mate_wait = app
        .world()
        .get::<crate::npcs::ShotEnded>(dormant_mate)
        .unwrap();
    assert!(
        mate_wait.roused && mate_wait.dormant(),
        "dormant ShotEnded raiser must send wake-only alarm on TAIL_ALARM"
    );

    // 4. Ranged guard woken mid-shot (`behave`) raises chain and retargets `Strikes` without
    //    setting melee `mid_strike_4`.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<crate::voices::Speak>()
        .init_resource::<Minds>()
        .init_resource::<Nearest>()
        .init_resource::<Crowd>()
        .insert_resource(open_field())
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_systems(Update, behave);
    let hero = app
        .world_mut()
        .spawn((
            Transform::from_translation(at_cell(10.5, 10.5)),
            Body::standing(),
        ))
        .id();
    let mut foe_mind = Mind::new(
        at_cell(12.5, 10.5),
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (76, 2),
    );
    foe_mind.side = 2;
    let foe = app
        .world_mut()
        .spawn((
            foe_mind,
            Transform::from_translation(at_cell(12.5, 10.5)),
            InTheWay::of(0, 0, None),
        ))
        .id();
    let mut guard_mind = Mind::new(
        at_cell(11.5, 10.5),
        0x4000,
        (false, true),
        None,
        [70.0, 180.0],
        (689, 14),
    );
    guard_mind.side = 7;
    guard_mind.ranged = true;
    guard_mind.active = true;
    let guard = app
        .world_mut()
        .spawn((
            guard_mind,
            Transform::from_translation(at_cell(11.5, 10.5)),
            InTheWay::of(0, 0, None),
            Strikes::shot(hero, 0, 1.0),
        ))
        .id();
    app.update();
    let guard_after = app.world().get::<Mind>(guard).unwrap();
    assert!((guard_after.chain() - 1.1).abs() < 1e-6);
    assert_eq!(app.world().get::<Strikes>(guard).unwrap().target(), foe);
    assert!(guard_after.after_shot());
}

#[test]
fn lethal_hit_and_burn_raise_group_death_alarms_before_die_strips_mind() {
    // #7420 (`0x5337CE`, `0x535DA6`–`0x535DD3`): `note_hits` runs before `fight::resolve` /
    // `fight::burn` and `raise_alarms` runs after them before `npcs::dying::die` strips `Mind`,
    // and both `Hit` and `Burn` (`attacker: None`) raise death and tail alarms.
    let tail_seed = (0_u32..500)
        .find(|&s| Rng::of(s, 0, 0).below(TAIL_ALARM.0) == TAIL_ALARM.1)
        .expect("seed hitting TAIL_ALARM");
    let strip_dead = |mut commands: Commands, dead: Query<Entity, With<crate::npcs::Dies>>| {
        for entity in &dead {
            commands.entity(entity).remove::<(Mind, Strikes)>();
        }
    };
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::fight::Burn>()
        .add_message::<crate::fight::Kill>()
        .add_message::<crate::fight::Struck>()
        .add_message::<crate::fight::SetBlow>()
        .add_message::<crate::voices::Speak>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<crate::remarks::Remark>()
        .add_message::<crate::drops::PileFromHit>()
        .add_message::<crate::sfx::Play>()
        .insert_resource(crate::fight::Dice::fixed())
        .init_resource::<crate::fight::Experience>()
        .init_resource::<crate::fight::Rules>()
        .insert_resource(Minds {
            rng: Rng::of(tail_seed, 0, 0),
            ..Default::default()
        })
        .init_resource::<Alarmings>()
        .add_systems(
            Update,
            (
                note_hits,
                crate::fight::resolve,
                crate::fight::burn,
                turn_on_attackers,
                swoop_falls,
                raise_alarms,
                run_off,
                strip_dead,
            )
                .chain(),
        );

    let combat = crate::fight::Combat(opensacred_rules::fight::Combat {
        attack: 200.0,
        defence: 0.0,
        damage: [[100.0, 100.0], [0.0; 2], [0.0; 2], [0.0; 2]],
        resistance: [0.0; 4],
        damping: [0; 4],
        speed: 140.0,
        pace: 130.0,
        multipliers: [1.0; 4],
        base_multipliers: [1.0; 4],
        resistance_factors: [1.0; 4],
        spells: [1.0; 4],
        cast: opensacred_rules::fight::CAST_SPEED,
        attributes: [0.0; 6],
        attribute_blue: 0,
        attack_factor: 1.0,
        defence_factor: 1.0,
        attack_base: 200.0,
        defence_base: 0.0,
        damage_base: [[100.0, 100.0], [0.0; 2], [0.0; 2], [0.0; 2]],
        resistance_base: [0.0; 4],
    });
    let hostile = |group| {
        let mut mind = Mind::new(
            Vec3::ZERO,
            0x1,
            (false, false),
            Some(group),
            [70.0, 180.0],
            (567, 2),
        );
        mind.side = 2;
        mind
    };
    let health = |hp| crate::fight::Health {
        current: hp,
        most: hp,
        level: 1,
    };
    let world = app.world_mut();
    let hero = world
        .spawn((combat, GlobalTransform::default(), Body::standing()))
        .id();
    // Group 20: lethal Hit kills victim_hit; mate_hit must be alarmed against hero.
    let victim_hit = world
        .spawn((combat, health(10), GlobalTransform::default(), hostile(20)))
        .id();
    let mate_hit = world.spawn(hostile(20)).id();
    // Group 21: lethal Burn kills victim_burn; mate_burn must be alarmed against local hero.
    let victim_burn = world
        .spawn((combat, health(10), GlobalTransform::default(), hostile(21)))
        .id();
    let mate_burn = world.spawn(hostile(21)).id();
    // Group 22: non-lethal Burn on living idle member wakes living groupmate on TAIL_ALARM.
    let survivor_burn = world
        .spawn((combat, health(500), GlobalTransform::default(), hostile(22)))
        .id();
    let mate_tail = world.spawn(hostile(22)).id();

    world.write_message(crate::fight::Hit {
        attacker: hero,
        target: victim_hit,
        share: 1.0,
        ranged: false,
        art: None,
        fixed: Some([100.0, 0.0, 0.0, 0.0]),
        kind: crate::fight::Kind::Plain,
        word: crate::fight::Word::None,
        ward: false,
        object: false,
        weapon: None,
    });
    world.write_message(crate::fight::Burn {
        target: victim_burn,
        damages: [100.0, 0.0, 0.0, 0.0],
    });
    world.write_message(crate::fight::Burn {
        target: survivor_burn,
        damages: [10.0, 0.0, 0.0, 0.0],
    });

    app.update();

    // Both dead victims had Mind stripped by `strip_dead` (`npcs::dying::die`), yet their group
    // death alarms already fired against the local hero.
    assert!(app.world().get::<Mind>(victim_hit).is_none());
    assert!(app.world().get::<Mind>(victim_burn).is_none());
    let hit_mate = app.world().get::<Mind>(mate_hit).unwrap();
    assert!(hit_mate.fighting() && hit_mate.foe().is_none());
    let burn_mate = app.world().get::<Mind>(mate_burn).unwrap();
    assert!(burn_mate.fighting() && burn_mate.foe().is_none());
    assert!(app.world().get::<Mind>(mate_tail).unwrap().awake());
}

#[test]
fn woken_by_alarm_skips_held_and_sight_guards_held_on_guard_acting_queue_and_after_shot() {
    // #7421 (`0x59F580`, `0x59F59C`, `0x5477EF`–`0x5478FF`): `woken_by_alarm` skips held minds
    // (including dormant `ShotEnded`), and `ai::sight` emits no `See:` while held, `on_guard()`,
    // queued (`ScriptQueue`), or acting (`Strikes`/`Casting`/`Ordered`/`Makes`), while properly
    // recognizing dormant `after_shot()` as AI state 0 (not fighting).
    use bevy::ecs::system::RunSystemOnce;
    let mut rng = Rng::of(50, 39, 12);
    let mut world = World::new();
    let mut held_idle = Mind::new(
        Vec3::ZERO,
        0x1,
        (false, false),
        Some(10),
        [70.0, 180.0],
        (567, 2),
    );
    held_idle.thinks.held_at_least(3.0);
    let held_idle = world.spawn(held_idle).id();
    let mut held_archer = shot_archer(Some(10), &mut rng);
    held_archer.thinks.held_at_least(3.0);
    let held_archer = world
        .spawn((held_archer, crate::npcs::ShotEnded::default()))
        .id();
    let heard = world
        .run_system_once(
            |mut commands: Commands,
             mut minds: Query<(Entity, &mut Mind)>,
             mut waits: Query<&mut crate::npcs::ShotEnded>| {
                let mut count = 0;
                for (entity, mut mind) in &mut minds {
                    let wait = waits.get_mut(entity).ok();
                    if woken_by_alarm(&mut commands, entity, &mut mind, wait, (Some(10), false)) {
                        count += 1;
                    }
                }
                count
            },
        )
        .unwrap();
    assert_eq!(heard, 0);
    {
        let mut held_mind = world.get_mut::<Mind>(held_idle).unwrap();
        assert!(!held_mind.awake());
        // Timer must NOT have been overwritten to `period`: one 0.1 s tick keeps the 3 s hold.
        held_mind.thinks.run_timer(0.1, (false, false), &mut rng);
        assert!(held_mind.held());
    }
    assert!(world.get::<Woken>(held_idle).is_none());
    assert!(
        !world
            .get::<crate::npcs::ShotEnded>(held_archer)
            .unwrap()
            .roused
    );

    // Test `ai::sight` across all gating states on an open field with hero 200 units ahead along +X.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<Nearest>()
        .insert_resource(open_field())
        .insert_resource(Npcs::bare(&[]))
        .add_systems(Update, sight);
    app.world_mut().resource_mut::<Nearest>().looked = true;
    app.world_mut().resource_mut::<Nearest>().hero_idle = true;
    let hero_pos = at_cell(14.5, 10.5);
    let npc_pos = at_cell(10.5, 10.5);
    app.world_mut()
        .spawn((Transform::from_translation(hero_pos), Body::standing()));

    let base_sight = |flags| {
        let mut mind = Mind::new(
            npc_pos,
            flags | minds::SIGHT,
            (false, false),
            None,
            [70.0, 180.0],
            (76, 2),
        );
        mind.side = 2;
        mind
    };
    let spawn = |app: &mut App, mind: Mind| {
        app.world_mut()
            .spawn((
                mind,
                Transform::from_translation(npc_pos),
                InTheWay::of(0, 0, None),
            ))
            .id()
    };

    // 1. Held creature (both look and Woken): SIGHT stays set.
    let mut held_m = base_sight(0x1);
    held_m.thinks.held_at_least(3.0);
    let held_e = spawn(&mut app, held_m);
    app.world_mut().entity_mut(held_e).insert(Woken);

    // 2. Hostile guard on guard (`mind.active == true`, both look and Woken): SIGHT stays set.
    let mut guard_m = base_sight(0x4001);
    assert!(guard_m.guards_instead());
    assert!(guard_m.on_guard());
    let guard_e = spawn(&mut app, guard_m);
    app.world_mut().entity_mut(guard_e).insert(Woken);

    // 3. Non-empty ScriptQueue on hero look: SIGHT stays set.
    let queued_e = spawn(&mut app, base_sight(0x1));
    app.world_mut()
        .entity_mut(queued_e)
        .insert(crate::npcs::ScriptQueue::non_empty());

    // 4. Casting, Ordered, Makes, and mid-strike Strikes: SIGHT stays set.
    let casting_e = spawn(&mut app, base_sight(0x1));
    app.world_mut().entity_mut(casting_e).insert((
        crate::creature_casts::Casting::new(1, 0, Entity::PLACEHOLDER, Vec3::ZERO),
        Woken,
    ));
    let ordered_e = spawn(&mut app, base_sight(0x1));
    app.world_mut().entity_mut(ordered_e).insert((
        crate::creature_arts::Ordered {
            art: 1058,
            target: Entity::PLACEHOLDER,
        },
        Woken,
    ));
    let makes_e = spawn(&mut app, base_sight(0x1));
    app.world_mut().entity_mut(makes_e).insert((
        crate::creature_arts::Makes::for_test(1058, Entity::PLACEHOLDER, false),
        Woken,
    ));
    let striking_e = spawn(&mut app, base_sight(0x1));
    app.world_mut()
        .entity_mut(striking_e)
        .insert((Strikes::for_test(Entity::PLACEHOLDER), Woken));

    // 5. Dormant `after_shot()` archer (AI state 0, no `Strikes`, `ShotEnded::default()`): SIGHT
    //    clears on look!
    let mut after_shot_m = shot_archer(None, &mut rng);
    after_shot_m.flags |= minds::SIGHT;
    let after_shot_e = spawn(&mut app, after_shot_m);
    app.world_mut()
        .entity_mut(after_shot_e)
        .insert(crate::npcs::ShotEnded::default());

    // 6. Taken-up `ShotEnded { woken: Some(0), roused: false }`: fighting again -> SIGHT stays.
    let mut taken_up_m = shot_archer(None, &mut rng);
    taken_up_m.flags |= minds::SIGHT;
    let taken_up_e = spawn(&mut app, taken_up_m);
    app.world_mut()
        .entity_mut(taken_up_e)
        .insert(crate::npcs::ShotEnded {
            woken: Some(0),
            roused: false,
        });

    // 7. Plain idle hostile of bit 0: SIGHT clears on look!
    let plain_e = spawn(&mut app, base_sight(0x1));

    app.update();

    let has_sight = |e| app.world().get::<Mind>(e).unwrap().flags & minds::SIGHT != 0;
    for blocked in [
        held_e, guard_e, queued_e, casting_e, ordered_e, makes_e, striking_e, taken_up_e,
    ] {
        assert!(has_sight(blocked), "{blocked} must keep SIGHT pending");
    }
    assert!(
        !has_sight(after_shot_e),
        "dormant after_shot() archer must run sight on hero look"
    );
    assert!(!has_sight(plain_e), "plain idle hostile must run sight");
}

#[test]
fn turned_sight_and_dormant_standing_activity_follow_original() {
    // #7427 (a), (d): `ai::sight` routes turned hostiles into the hostile look branch (`0x5472FB`),
    // and `behaviours::behave` writes `activity::STANDS` only when `mind.active` (`0x4F46C9`).
    let mut nearest = Nearest::default();
    nearest.looked = true;
    nearest.hero_idle = true;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(nearest)
        .insert_resource(open_field())
        .insert_resource(Npcs::bare(&[]))
        .add_systems(Update, sight);
    let hero_at = at_cell(10.5, 10.5);
    app.world_mut()
        .spawn((Transform::from_translation(hero_at), Body::standing()));

    let spawn = |app: &mut App, side: u8, flags: u32, turned: bool| {
        let mut mind = Mind::new(
            at_cell(12.5, 10.5),
            flags | minds::SIGHT,
            (false, false),
            None,
            [70.0, 180.0],
            (76, side),
        );
        mind.side = side;
        mind.turned = turned;
        app.world_mut()
            .spawn((
                mind,
                Transform::from_translation(at_cell(12.5, 10.5))
                    .with_rotation(crate::hero::facing(Vec3::NEG_X)),
                InTheWay::of(0, 0, None),
            ))
            .id()
    };
    // Turned hostile without bit 0: hostile look branch skips it despite `hero_idle: true`.
    let turned_no_bit0 = spawn(&mut app, 2, 0, true);
    // Unturned peaceful without bit 0: peaceful look branch wakes it and clears `SIGHT`.
    let peaceful = spawn(&mut app, 3, 0, false);
    // Turned hostile with bit 0 within 800: hostile look branch wakes it and clears `SIGHT`.
    let turned_bit0 = spawn(&mut app, 2, 0x1, true);
    app.update();
    let has_sight = |e| app.world().get::<Mind>(e).unwrap().flags & minds::SIGHT != 0;
    assert!(has_sight(turned_no_bit0));
    assert!(!has_sight(peaceful));
    assert!(!has_sight(turned_bit0));

    // Dormant standing creature (`0x800`, `!mind.active`) must not write `activity::STANDS`;
    // awake standing creature (`mind.active`) writes `activity::STANDS`.
    let mut behave_app = App::new();
    behave_app
        .add_plugins(MinimalPlugins)
        .add_message::<crate::voices::Speak>()
        .init_resource::<Minds>()
        .init_resource::<Nearest>()
        .init_resource::<Crowd>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .insert_resource(open_field())
        .add_systems(Update, behave);
    behave_app
        .world_mut()
        .spawn((Transform::from_translation(hero_at), Body::standing()));
    let layered = crate::buildings::Layered {
        building: None,
        layer: 0,
        open: false,
    };
    let dormant = behave_app
        .world_mut()
        .spawn((
            Mind::new(
                at_cell(12.5, 10.5),
                0x800,
                (false, false),
                None,
                [70.0, 180.0],
                (32, 3),
            ),
            Transform::from_translation(at_cell(12.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    let mut awake_mind = Mind::new(
        at_cell(13.5, 10.5),
        0x800,
        (false, false),
        None,
        [70.0, 180.0],
        (32, 3),
    );
    awake_mind.active = true;
    let awake = behave_app
        .world_mut()
        .spawn((
            awake_mind,
            Transform::from_translation(at_cell(13.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    behave_app.update();
    assert_eq!(
        behave_app.world().get::<Mind>(dormant).unwrap().activity,
        activity::NONE
    );
    assert_eq!(
        behave_app.world().get::<Mind>(awake).unwrap().activity,
        activity::STANDS
    );
}

#[test]
fn group_alarms_and_lists_follow_original() {
    // #7432 (a)-(e): ridden-horse forwarding in `think` & `Members::raise` (skipping deaf horses
    // and peaceful riders on hero alarms), mid-strike melee take-up skipping `TakeUp::Decides`,
    // `in_group` honoring `Lists` without `mind.group` fallback, `GroupIsDead`-pruned moved
    // members receiving remaining-group alarms, `fighters`/`looked` counting `Casting`/`Makes` and
    // excluding dormant `ShotEnded`, and `note_hits`/`raise_alarms` reading action target `+0x158`.
    let mut world = World::new();
    let hero = world.spawn(Body::standing()).id();
    let foe = world.spawn_empty().id();
    let raiser = world.spawn_empty().id();

    let mk = |side: u8, group: Option<u32>| {
        let mut mind = Mind::new(
            Vec3::ZERO,
            0x1,
            (false, false),
            group,
            [70.0, 180.0],
            (76, side),
        );
        mind.side = side;
        mind
    };

    // 1. `Members::raise`: deaf horse does not forward; peaceful rider ignores hero alarm but
    //    joins creature alarm; hostile rider answers hero alarm.
    let hostile_rider = world.spawn(mk(2, None)).id();
    let peaceful_rider = world.spawn(mk(7, None)).id();
    let deaf_rider = world.spawn(mk(2, None)).id();
    world.spawn((
        mk(2, Some(20)),
        crate::riding::Ridden::by(hostile_rider, None),
    ));
    world.spawn((
        mk(2, Some(20)),
        crate::riding::Ridden::by(peaceful_rider, None),
    ));
    let mut deaf_horse_mind = mk(2, Some(20));
    deaf_horse_mind.emerges();
    world.spawn((deaf_horse_mind, crate::riding::Ridden::by(deaf_rider, None)));
    bevy::ecs::system::RunSystemOnce::run_system_once(&mut world, move |mut members: Members| {
        members.raise(Alarm {
            struck: raiser,
            group: 20,
            fights: Some(None),
            entry: Entry::Sent,
        });
    })
    .unwrap();
    assert!(world.get::<Mind>(hostile_rider).unwrap().fighting());
    assert!(!world.get::<Mind>(peaceful_rider).unwrap().fighting());
    assert!(!world.get::<Mind>(deaf_rider).unwrap().fighting());

    // Creature-target alarm reaches peaceful rider via non-deaf horse, still skipped by deaf horse.
    bevy::ecs::system::RunSystemOnce::run_system_once(&mut world, move |mut members: Members| {
        members.raise(Alarm {
            struck: raiser,
            group: 20,
            fights: Some(Some(foe)),
            entry: Entry::Sent,
        });
    })
    .unwrap();
    assert_eq!(world.get::<Mind>(peaceful_rider).unwrap().foe(), Some(foe));
    assert!(!world.get::<Mind>(deaf_rider).unwrap().fighting());

    // 2. `in_group` with `Lists` present does not fall back to `mind.group`, and a moved member
    //    whose `mind.group` was cleared to `None` by `GroupIsDead` still answers its old group's
    //    alarm.
    let mut list_app = App::new();
    list_app
        .add_plugins((MinimalPlugins, crate::groups::GroupsPlugin))
        .init_resource::<crate::frame::WorldTick>();
    let group_a = crate::npcs::SCRIPT_GROUP | 71;
    let group_b = crate::npcs::SCRIPT_GROUP | 72;
    let moved = list_app
        .world_mut()
        .spawn((mk(2, Some(group_a)), crate::groups::Listed::default()))
        .id();
    // Move `moved` to `group_b`, then mark it raised and prune `group_b` via `GroupAsked`.
    {
        let mut mind = list_app.world_mut().get_mut::<Mind>(moved).unwrap();
        mind.group = Some(group_b);
        mind.flags |= crate::followers::RAISED;
    }
    list_app.world_mut().trigger(crate::groups::Joins(moved));
    list_app
        .world_mut()
        .write_message(crate::compass::GroupAsked {
            group: group_b,
            dead: false,
        });
    list_app.update();
    assert_eq!(list_app.world().get::<Mind>(moved).unwrap().group, None);
    assert!(
        list_app
            .world()
            .resource::<crate::groups::Lists>()
            .holds(group_a, moved)
    );
    assert!(
        !list_app
            .world()
            .resource::<crate::groups::Lists>()
            .holds(group_b, moved)
    );
    let list_raiser = list_app.world_mut().spawn_empty().id();
    // Member with `mind.group == Some(group_b)` NOT in `Lists[group_b]` is skipped when `Lists`
    // is `Some`.
    let orphan = list_app.world_mut().spawn(mk(2, Some(group_b))).id();
    list_app
        .world_mut()
        .resource_mut::<crate::groups::Lists>()
        .clear(group_b);
    bevy::ecs::system::RunSystemOnce::run_system_once(
        list_app.world_mut(),
        move |mut members: Members| {
            members.raise(Alarm {
                struck: list_raiser,
                group: group_b,
                fights: Some(None),
                entry: Entry::Sent,
            });
            members.raise(Alarm {
                struck: list_raiser,
                group: group_a,
                fights: Some(None),
                entry: Entry::Sent,
            });
        },
    )
    .unwrap();
    assert!(!list_app.world().get::<Mind>(orphan).unwrap().fighting());
    assert!(list_app.world().get::<Mind>(moved).unwrap().fighting());

    // 3. `ai::think` take-up alarm: forwards ridden horse to hostile rider, and lets a mid-strike
    //    melee member reach `TakeUp::Acts` immediately on tick 0 (`mid_strike_4`).
    let alarm_seed = (0_u32..200)
        .find(|&s| {
            let mut rng = Rng::of(s, 0, 0);
            let mut m = Mind::new(
                Vec3::ZERO,
                0x1,
                (false, true),
                Some(30),
                [70.0, 180.0],
                (76, 2),
            );
            let s = Senses {
                dt: 0.1,
                seen: true,
                here: Spot::default(),
                hero: Spot::new(200.0, 0.0),
                hero_moves: false,
                hero_held: false,
                looked_held: false,
                hero_idle: true,
                takes_on: true,
                walking: false,
                striking: false,
                hero_down: false,
                sliding: false,
                flight: false,
                hero_size: 20,
                foes: &[],
                listed: &[],
                own: 0.0,
                ranked: false,
                fellow_fights: false,
                followed: false,
                settled: Settled::default(),
            };
            m.think(&s, |_| true, || true, |_| true, &mut rng).alarm
        })
        .expect("seed raising take-up alarm");
    let mut think_nearest = Nearest::default();
    think_nearest.looked = true;
    think_nearest.hero_idle = true;
    let mut think_app = App::new();
    think_app
        .add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: Rng::of(alarm_seed, 0, 0),
            ..Default::default()
        })
        .insert_resource(think_nearest)
        .insert_resource(FightRules::default())
        .insert_resource(crate::fight::Experience::default())
        .insert_resource(open_field())
        .init_resource::<crate::frame::WorldTick>()
        .add_systems(Update, think);
    think_app
        .world_mut()
        .resource_mut::<crate::frame::WorldTick>()
        .seconds = Some(0.1);
    let layered = crate::buildings::Layered {
        building: None,
        layer: 0,
        open: false,
    };
    let hero_at = at_cell(10.5, 10.5);
    let think_hero = think_app
        .world_mut()
        .spawn((Transform::from_translation(hero_at), Body::standing()))
        .id();
    let mut caller_mind = Mind::new(
        at_cell(12.5, 10.5),
        0x1,
        (false, true),
        Some(30),
        [70.0, 180.0],
        (76, 2),
    );
    caller_mind.side = 2;
    think_app.world_mut().spawn((
        caller_mind,
        Transform::from_translation(at_cell(12.5, 10.5)),
        InTheWay::of(0, 0, None),
        layered,
    ));
    let mounted_rider = think_app
        .world_mut()
        .spawn((
            mk(2, None),
            Transform::from_translation(at_cell(15.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    think_app.world_mut().spawn((
        mk(2, Some(30)),
        crate::riding::Ridden::by(mounted_rider, None),
        Transform::from_translation(at_cell(15.5, 10.5)),
        InTheWay::of(0, 0, None),
        layered,
    ));
    let mut mid_strike_mind = mk(2, Some(30));
    mid_strike_mind.flags = 0;
    let mid_strike = think_app
        .world_mut()
        .spawn((
            mid_strike_mind,
            Strikes::for_test(think_hero),
            Transform::from_translation(at_cell(14.5, 10.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    // 4. `fighters` includes `Casting`/`Makes` (waking a standing fellow via idle action alarm).
    let mut caster_mind = mk(2, Some(40));
    caster_mind.flags = 0;
    think_app.world_mut().spawn((
        caster_mind,
        crate::creature_casts::Casting::new(1, 0, think_hero, hero_at),
        Transform::from_translation(at_cell(12.5, 12.5)),
        InTheWay::of(0, 0, None),
        layered,
    ));
    let mut waiter_mind = mk(2, Some(40));
    waiter_mind.flags = 0;
    think_app.world_mut().spawn((
        waiter_mind,
        Transform::from_translation(at_cell(12.5, 13.5)),
        InTheWay::of(0, 0, None),
        layered,
    ));
    let sleeper = think_app
        .world_mut()
        .spawn((
            mk(2, Some(40)),
            Transform::from_translation(at_cell(28.5, 13.5)),
            InTheWay::of(0, 0, None),
            layered,
        ))
        .id();
    think_app.update();
    assert!(
        think_app
            .world()
            .get::<Mind>(mounted_rider)
            .unwrap()
            .fighting()
    );
    let mut mid_after = think_app.world_mut().get_mut::<Mind>(mid_strike).unwrap();
    assert!(mid_after.fighting());
    assert_eq!(mid_after.takes_up(), TakeUp::Acts);
    assert!(
        think_app.world().get::<Mind>(sleeper).unwrap().awake(),
        "Casting fellow must count in `fighters` and wake dormant group mate"
    );

    // 5. `note_hits` / `raise_alarms`: action target `+0x158` (`Strikes` on death, `Makes` on live
    //    tail) takes precedence over `+0x104`.
    let tail_seed = (0_u32..500)
        .find(|&s| Rng::of(s, 0, 0).below(TAIL_ALARM.0) == TAIL_ALARM.1)
        .expect("seed hitting TAIL_ALARM");
    let mut alarm_app = App::new();
    alarm_app
        .add_plugins(MinimalPlugins)
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::fight::Burn>()
        .add_message::<crate::fight::Struck>()
        .insert_resource(Minds {
            rng: Rng::of(tail_seed, 0, 0),
            ..Default::default()
        })
        .init_resource::<Alarmings>()
        .add_systems(Update, (note_hits, raise_alarms).chain());
    let alarm_hero = alarm_app.world_mut().spawn(Body::standing()).id();
    let other_foe = alarm_app.world_mut().spawn_empty().id();
    // Killed while striking `other_foe` (`+0x158`), with `mind.foe() == None` (`!fighting`).
    let dying_striker = alarm_app
        .world_mut()
        .spawn((mk(2, Some(50)), Strikes::for_test(other_foe)))
        .id();
    let mate_dead = alarm_app.world_mut().spawn(mk(2, Some(50))).id();
    // Living creature making an art (`Makes`, non-walk-barring) targeting `other_foe` (`+0x158`).
    let living_maker = alarm_app
        .world_mut()
        .spawn((
            mk(2, Some(51)),
            crate::creature_arts::Makes::for_test(1058, other_foe, false),
        ))
        .id();
    let mate_live = alarm_app.world_mut().spawn(mk(2, Some(51))).id();
    for target in [dying_striker, living_maker] {
        alarm_app.world_mut().write_message(crate::fight::Hit {
            attacker: alarm_hero,
            target,
            share: 1.0,
            ranged: false,
            art: None,
            fixed: None,
            kind: crate::fight::Kind::Plain,
            word: crate::fight::Word::None,
            ward: false,
            object: false,
            weapon: None,
        });
    }
    alarm_app.world_mut().write_message(crate::fight::Struck {
        attacker: Some(alarm_hero),
        target: dying_striker,
        damage: 100,
        health: 0,
        most: 100,
        shooter: None,
        through: None,
        between: false,
    });
    alarm_app.world_mut().write_message(crate::fight::Struck {
        attacker: Some(alarm_hero),
        target: living_maker,
        damage: 10,
        health: 90,
        most: 100,
        shooter: None,
        through: None,
        between: false,
    });
    alarm_app.update();
    assert_eq!(
        alarm_app.world().get::<Mind>(mate_dead).unwrap().foe(),
        Some(other_foe)
    );
    assert_eq!(
        alarm_app.world().get::<Mind>(mate_live).unwrap().foe(),
        Some(other_foe)
    );
    let _ = hero;
}

#[test]
fn guard_ignores_dead_hero_and_uses_provoked_and_foe_of_bearer() {
    let run = |hero_fallen: bool, side: u8, provoked: bool, foe_of_bearer: bool| -> bool {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Minds>()
            .init_resource::<Crowd>()
            .init_resource::<Nearest>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Clock>()
            .init_resource::<Daemon>()
            .insert_resource(open_field())
            .add_systems(Update, behave);
        let hero_at = at_cell(10.5, 10.5);
        let mut hero = app
            .world_mut()
            .spawn((Transform::from_translation(hero_at), Body::standing()));
        if hero_fallen {
            hero.insert(crate::hero::Fallen::now());
        }
        let guard_at = at_cell(12.5, 10.5);
        let mut mind = Mind::new(
            guard_at,
            0x4000,
            (false, true),
            None,
            [70.0, 180.0],
            (297, 3),
        );
        mind.side = side;
        mind.active = true;
        mind.provoked = provoked;
        mind.foe_of_bearer = foe_of_bearer;
        let guard = app
            .world_mut()
            .spawn((
                Transform::from_translation(guard_at),
                InTheWay::of(12, 10, None),
                mind,
            ))
            .id();
        app.update();
        app.world().get::<Mind>(guard).unwrap().fighting()
    };
    // Hostile guard attacks living hero, ignores dead hero (`Fallen`).
    assert!(run(false, 2, false, false));
    assert!(!run(true, 2, false, false));
    // Friendly soldier (`side = 7`) attacks living hero when `provoked`, not when unprovoked.
    assert!(!run(false, 7, false, false));
    assert!(run(false, 7, true, false));
    // Friendly guard attacks living hero when `foe_of_bearer` is set.
    assert!(run(false, 6, false, true));
}

#[test]
fn behave_dispatches_partner_townsfolk_and_animal_before_guard_and_guard_before_citizen() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<Minds>()
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .insert_resource(open_field())
        .add_systems(Update, behave);
    let hero_at = at_cell(10.5, 10.5);
    let hero = app
        .world_mut()
        .spawn((Transform::from_translation(hero_at), Body::standing()))
        .id();
    let here = at_cell(12.5, 10.5);
    let spawn_hostile = |app: &mut App, flags: u32, partner: Option<Entity>| {
        let mut mind = Mind::new(here, flags, (false, true), None, [70.0, 180.0], (76, 2));
        mind.side = 2;
        mind.active = true;
        mind.partner = partner;
        app.world_mut()
            .spawn((
                Transform::from_translation(here),
                InTheWay::of(12, 10, None),
                mind,
            ))
            .id()
    };
    // `0x4000` with partner, `0x8` townsfolk, or `0x10` animal runs those before guard (`0x4EE030`)
    // and therefore does NOT attack via guard behaviour.
    let with_partner = spawn_hostile(&mut app, 0x4000, Some(hero));
    let with_folk = spawn_hostile(&mut app, 0x4000 | 0x8, None);
    let with_animal = spawn_hostile(&mut app, 0x4000 | 0x10, None);
    // `0x4000 | 0x400` runs guard BEFORE citizen `0x400`, so it attacks the nearby hero.
    let with_citizen = spawn_hostile(&mut app, 0x4000 | 0x400, None);
    app.update();
    let fights = |e| app.world().get::<Mind>(e).unwrap().fighting();
    assert!(!fights(with_partner));
    assert!(!fights(with_folk));
    assert!(!fights(with_animal));
    assert!(fights(with_citizen));
}

#[test]
fn animal_stroll_and_guard_walking_home_clear_active() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: crate::seed::dice(1),
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .insert_resource(open_field())
        .add_systems(Update, behave);
    // Hero far enough not to be feared by pig (> 200), within 1,500.
    app.world_mut().spawn((
        Transform::from_translation(at_cell(20.5, 10.5)),
        Body::standing(),
    ));
    // Crowded awake pig strolls at once and clears `mind.active` (`0x4F099D`).
    let pig_at = at_cell(10.5, 10.5);
    let mut pig_mind = Mind::new(pig_at, 0x10, (false, false), None, [70.0, 180.0], (520, 6));
    pig_mind.active = true;
    let pig_way = InTheWay::of(10, 10, None);
    let pig = app
        .world_mut()
        .spawn((pig_mind, Transform::from_translation(pig_at), pig_way))
        .id();
    let other_way = InTheWay::of(10, 10, None);
    let other = app
        .world_mut()
        .spawn((
            Mind::new(pig_at, 0, (false, false), None, [70.0, 180.0], (520, 6)),
            Transform::from_translation(pig_at),
            other_way,
        ))
        .id();
    app.world_mut()
        .resource_mut::<Crowd>()
        .add(paths::cell_of(pig_at.x, pig_at.z), pig, pig_way);
    app.world_mut().resource_mut::<Crowd>().add(
        paths::cell_of(pig_at.x, pig_at.z),
        other,
        other_way,
    );
    // Awake guard > 90 from post, already walking home: clears `mind.active` (`0x4EFCFA`).
    let post = at_cell(15.5, 10.5);
    let far_from_post = post + Vec3::new(150.0, 0.0, 0.0);
    let mut guard_mind = Mind::new(post, 0x4000, (false, true), None, [70.0, 180.0], (297, 3));
    guard_mind.side = 7;
    guard_mind.active = true;
    let guard = app
        .world_mut()
        .spawn((
            guard_mind,
            Transform::from_translation(far_from_post),
            InTheWay::of(17, 10, None),
            Walk::to(post, None, 70.0),
        ))
        .id();
    app.update();
    assert!(app.world().get::<Walk>(pig).is_some());
    assert!(
        !app.world().get::<Mind>(pig).unwrap().active,
        "animal stroll must clear mind.active"
    );
    assert!(
        !app.world().get::<Mind>(guard).unwrap().active,
        "guard walking home > 90 from post must clear mind.active"
    );
}

#[test]
fn animal_feared_includes_acting_attackers_and_skips_dormant_after_shot() {
    let run = |mode: u8| -> bool {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Minds {
                rng: crate::seed::dice(42),
                specials_origin: None,
            })
            .init_resource::<Crowd>()
            .init_resource::<Nearest>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Clock>()
            .init_resource::<Daemon>()
            .insert_resource(open_field())
            .add_systems(Update, behave);
        // Hero 1,000 off: keeps rabbit awake, outside rabbit's 300 fear range.
        app.world_mut().spawn((
            Transform::from_translation(at_cell(25.5, 10.5)),
            Body::standing(),
        ));
        let rabbit_at = at_cell(10.5, 10.5);
        let mut rabbit_mind = Mind::new(
            rabbit_at,
            0x40,
            (false, false),
            None,
            [70.0, 180.0],
            (516, 6),
        );
        rabbit_mind.active = true;
        let rabbit = app
            .world_mut()
            .spawn((
                rabbit_mind,
                Transform::from_translation(rabbit_at),
                InTheWay::of(10, 10, None),
            ))
            .id();
        // Other creature 500 units away in the same sector: feared ONLY if attacking (< 800, > 300).
        let other_at = rabbit_at + Vec3::new(500.0, 0.0, 0.0);
        let mut other_mind = Mind::new(other_at, 0x1, (false, true), None, [70.0, 180.0], (76, 2));
        if mode == 2 {
            // Dormant post-shot archer: `fighting() == true` and `after_shot() == true` with
            // dormant `ShotEnded`, so NOT attacking in `0x4EB890`.
            other_mind.ranged = true;
            assert!(other_mind.thinks.sent_at());
            let mut rng = crate::seed::dice(1);
            let _ = other_mind.thinks.pursue(
                &minds::Pursuit {
                    here: Spot::new(other_at.x, other_at.z),
                    hero: Spot::new(other_at.x + 400.0, other_at.z),
                    walk: None,
                    striking: false,
                    health: None,
                    target_makes: false,
                    listed: None,
                    targeted: false,
                    hero_size: minds::SIZE,
                    outdoors: true,
                    fly_slot: false,
                    ghost: false,
                    ground: true,
                    strikes_down: false,
                    levels_meet: true,
                    way: true,
                    held: None,
                    hired: false,
                    boss: false,
                    target_level: 1,
                    time: 1.0,
                    heading: Spot::new(1.0, 0.0),
                    intruder: false,
                },
                || true,
                &mut rng,
            );
            assert!(other_mind.after_shot());
        }
        let mut other = app.world_mut().spawn((
            other_mind,
            Transform::from_translation(other_at),
            InTheWay::of(18, 10, None),
        ));
        match mode {
            0 => {
                other.insert(crate::creature_casts::Casting::new(
                    1,
                    0,
                    Entity::PLACEHOLDER,
                    Vec3::ZERO,
                ));
            }
            1 => {
                other.insert(Strikes::for_test(Entity::PLACEHOLDER));
            }
            2 => {
                other.insert(crate::npcs::ShotEnded::default());
            }
            _ => {}
        }
        app.update();
        app.world().get::<Mind>(rabbit).unwrap().activity == minds::activity::FLEES
    };
    assert!(run(0), "Casting creature at 500 must be feared");
    assert!(run(1), "Striking creature at 500 must be feared");
    assert!(
        !run(2),
        "Dormant post-shot archer at 500 must not be feared"
    );
}

#[test]
fn parting_skips_stabled_script_held_thrown_talks_plays_and_allows_idle_followers() {
    let run = |setup: fn(&mut EntityWorldMut, Entity)| -> bool {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Minds {
                rng: crate::seed::dice(1),
                specials_origin: None,
            })
            .init_resource::<Crowd>()
            .init_resource::<Nearest>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Clock>()
            .init_resource::<Daemon>()
            .insert_resource(open_field())
            .add_systems(Update, behave);
        let hero = app
            .world_mut()
            .spawn((
                Transform::from_translation(at_cell(20.5, 10.5)),
                Body::standing(),
            ))
            .id();
        let here = at_cell(10.5, 10.5);
        let way = InTheWay::of(10, 10, None);
        let mut entity = app.world_mut().spawn((
            Mind::new(here, 0x1, (false, false), None, [70.0, 180.0], (76, 2)),
            Transform::from_translation(here),
            way,
        ));
        setup(&mut entity, hero);
        let subject = entity.id();
        let neighbor = app
            .world_mut()
            .spawn((
                Mind::new(here, 0, (false, false), None, [70.0, 180.0], (76, 2)),
                Transform::from_translation(here),
                way,
            ))
            .id();
        app.world_mut()
            .resource_mut::<Crowd>()
            .add(paths::cell_of(here.x, here.z), subject, way);
        app.world_mut()
            .resource_mut::<Crowd>()
            .add(paths::cell_of(here.x, here.z), neighbor, way);
        (0..60).any(|_| {
            app.update();
            app.world().get::<Walk>(subject).is_some()
        })
    };
    assert!(run(|_, _| {}), "baseline idle creature parts");
    assert!(
        run(|e, hero| {
            e.insert(crate::followers::Follower::of(hero));
        }),
        "idle follower must be allowed to part"
    );
    assert!(
        !run(|e, _| {
            e.insert(crate::stables::Stabled {
                trader: "res:trader".into(),
            });
        }),
        "stabled horse must not part"
    );
    assert!(
        !run(|e, _| {
            let mut deaths = opensacred_rules::quests::DeathFunctions::default();
            deaths.set("on_death_fn");
            e.insert(crate::npcs::OnDeath(deaths));
        }),
        "script-held NPC (`OnDeath::holds`) must not part"
    );
    assert!(
        !run(|e, _| {
            e.insert(crate::backbreaker::Flung::new(
                opensacred_rules::arts::Flight::new([1.0, 1.0], 50.0),
            ));
        }),
        "thrown NPC must not part"
    );
    assert!(
        !run(|e, _| {
            e.insert(Talks);
        }),
        "talking NPC must not part"
    );
    assert!(
        !run(|e, _| {
            e.insert(crate::npcs::Plays {
                instrument: 0,
                on: true,
            });
        }),
        "juggler playing instrument must not part"
    );
}

#[test]
fn face_skips_held_mounted_script_clip_plays_thrown_and_crowded_wake() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).add_systems(Update, face);
    app.world_mut().spawn((
        Body::standing(),
        Transform::from_translation(Vec3::new(0.0, 0.0, 100.0)),
    ));
    let make_mind = || {
        Mind::new(
            Vec3::ZERO,
            0x4000,
            (false, true),
            None,
            [70.0, 180.0],
            (76, 3),
        )
    };
    let free = app
        .world_mut()
        .spawn((
            Transform::default(),
            make_mind(),
            crate::npcs::Talk("dlg".into()),
        ))
        .id();
    let mut held_mind = make_mind();
    held_mind.thinks.held_at_least(2.0);
    let held = app
        .world_mut()
        .spawn((
            Transform::default(),
            held_mind,
            crate::npcs::Talk("dlg".into()),
        ))
        .id();
    let mut mounted_mind = make_mind();
    mounted_mind.rides = true;
    let mounted = app
        .world_mut()
        .spawn((
            Transform::default(),
            mounted_mind,
            crate::npcs::Talk("dlg".into()),
        ))
        .id();
    let seated = app
        .world_mut()
        .spawn((
            Transform::default(),
            make_mind(),
            crate::npcs::Talk("dlg".into()),
            crate::riding::Seat::Mounting {
                horse: Entity::PLACEHOLDER,
                left: 1.0,
            },
        ))
        .id();
    let clip = app
        .world_mut()
        .spawn((
            Transform::default(),
            make_mind(),
            crate::npcs::Talk("dlg".into()),
            crate::npcs::ScriptClip::fidget(180),
        ))
        .id();
    let plays = app
        .world_mut()
        .spawn((
            Transform::default(),
            make_mind(),
            crate::npcs::Talk("dlg".into()),
            crate::npcs::Plays {
                instrument: 0,
                on: true,
            },
        ))
        .id();
    let flung = app
        .world_mut()
        .spawn((
            Transform::default(),
            make_mind(),
            crate::npcs::Talk("dlg".into()),
            crate::backbreaker::Flung::new(opensacred_rules::arts::Flight::new([1.0, 1.0], 50.0)),
        ))
        .id();
    let mut woke_mind = make_mind();
    woke_mind.wakes_crowded();
    let woke = app
        .world_mut()
        .spawn((
            Transform::default(),
            woke_mind,
            crate::npcs::Talk("dlg".into()),
        ))
        .id();
    app.update();
    assert_ne!(
        app.world().get::<Transform>(free).unwrap().rotation,
        Quat::IDENTITY
    );
    for skipped in [held, mounted, seated, clip, plays, flung, woke] {
        assert_eq!(
            app.world().get::<Transform>(skipped).unwrap().rotation,
            Quat::IDENTITY,
            "{skipped} must not turn in face"
        );
    }
}

#[test]
fn pass_terror_stops_flyer_out_of_fight_and_clears_shot_ended() {
    use opensacred_rules::fight::{Bonus, CAGING, ItemValues};
    let mut item = ItemValues::default();
    item.bonuses[0] = Bonus {
        condition: 0,
        effect: CAGING,
        value: 100,
    };
    let mut app = App::new();
    app.init_resource::<Minds>()
        .add_message::<SwoopPassed>()
        .add_systems(Update, pass_terror);
    let target = app
        .world_mut()
        .spawn(crate::npcs::Arms::wearing_values(item))
        .id();
    let mut mind = Mind::new(Vec3::ZERO, 0x1, (false, true), None, [70.0, 180.0], (61, 0));
    assert!(mind.send_at(target));
    mind.thinks.flying = true;
    let flyer = app
        .world_mut()
        .spawn((
            mind,
            Walk::fly(Vec3::X, None, 200.0),
            Strikes::for_test(target),
            crate::npcs::ShotEnded::default(),
        ))
        .id();
    app.world_mut().write_message(SwoopPassed { flyer, target });
    app.update();
    let mind = app.world().get::<Mind>(flyer).unwrap();
    assert!(!mind.fighting() && mind.foe().is_none() && !mind.flying);
    assert!(app.world().get::<Walk>(flyer).is_none());
    assert!(app.world().get::<Strikes>(flyer).is_none());
    assert!(app.world().get::<crate::npcs::ShotEnded>(flyer).is_none());
}

#[test]
fn swoop_walk_sets_onto_target_level() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, crate::groups::GroupsPlugin))
        .add_message::<crate::voices::Speak>()
        .add_message::<Push>()
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<SwoopPassed>()
        .add_message::<crate::fight::DecidesAtRange>()
        .init_resource::<crate::frame::WorldTick>()
        .init_resource::<Minds>()
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .insert_resource(open_field())
        .add_systems(Update, pursue);
    app.world_mut()
        .resource_mut::<crate::frame::WorldTick>()
        .seconds = Some(0.1);
    let target_level: crate::terrain::Level = Some((0, 0, 1));
    let hero_at = at_cell(10.5, 10.5);
    app.world_mut().spawn((
        Transform::from_translation(hero_at),
        Body::standing_on(target_level),
    ));
    let bat_at = at_cell(15.5, 10.5);
    let mut mind = Mind::new(bat_at, 0x1, (false, false), None, [70.0, 180.0], (595, 6));
    mind.side = 2;
    mind.thinks.distracts();
    mind.thinks.fly = minds::FLIES_AT;
    assert!(mind.send_at_hero());
    let bat = app
        .world_mut()
        .spawn((
            Transform::from_translation(bat_at),
            InTheWay::of(15, 10, None),
            crate::buildings::Layered {
                building: None,
                layer: 0,
                open: false,
            },
            mind,
        ))
        .id();
    app.update();
    let walk = app.world().get::<Walk>(bat).expect("bat enters swoop walk");
    assert!(walk.flies());
    assert_eq!(walk.onto_level(), Some(target_level));
}

#[test]
fn townsperson_walking_mid_strike_via_behave_cuts_strikes_and_leaves_fight() {
    // #7442 (c) (`0x4F0A6A`; docs/re/ai.md, "A fighter woken in mid-strike"): a townsperson woken
    // in mid-strike that walks away in danger via `behave` cuts `Strikes` and clears `fighting`,
    // `foe`, and `active`.
    let here = Vec3::new(100.0, 0.0, 100.0);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Minds {
            rng: crate::seed::dice(1),
            specials_origin: None,
        })
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Clock>()
        .init_resource::<Daemon>()
        .insert_resource(open_field())
        .add_systems(Update, behave);
    app.world_mut()
        .spawn((Transform::from_translation(here), Body::standing()));
    let goblin = app
        .world_mut()
        .spawn((
            Mind::new(here, 0x1, (false, false), None, [70.0, 180.0], (76, 2)),
            Transform::from_translation(here + Vec3::X * 200.0),
            InTheWay::of(0, 0, None),
        ))
        .id();
    app.world_mut()
        .resource_mut::<Nearest>()
        .hostiles
        .push(goblin);
    let mut townie_mind = Mind::new(here, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
    townie_mind.side = 7;
    assert!(townie_mind.send_at(goblin));
    townie_mind.active = true;
    let townie = app
        .world_mut()
        .spawn((
            townie_mind,
            Transform::from_translation(here + Vec3::X * 50.0),
            InTheWay::of(0, 0, None),
            Strikes::for_test(goblin),
        ))
        .id();
    app.update();
    assert!(app.world().get::<Walk>(townie).is_some());
    assert!(app.world().get::<Strikes>(townie).is_none());
    let after = app.world().get::<Mind>(townie).unwrap();
    assert!(!after.fighting());
    assert_eq!(after.foe(), None);
    assert!(!after.active);
}

#[test]
fn behave_appends_child_and_onlooker_lines_without_wiping_active_says() {
    // #7453 (b): `behaviours::behave` must append via `Says::add` rather than wiping existing
    // floating lines with `.insert(Says::new(...))`.
    let at = at_cell(10.5, 10.5);
    let mut found_onlooker = false;
    let mut found_child = false;
    for seed in 1..40_usize {
        if found_onlooker && found_child {
            break;
        }
        let mut nearest = Nearest::default();
        nearest.looked = true;
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Minds {
                rng: crate::seed::dice(seed),
                specials_origin: None,
            })
            .init_resource::<Crowd>()
            .insert_resource(nearest)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Clock>()
            .insert_resource(Daemon(true))
            .insert_resource(open_field())
            .add_systems(Update, behave);
        app.world_mut()
            .spawn((Transform::from_translation(at), Body::standing()));
        // Townsperson before the Daemon (`onlooks` speaks on roll 0 of 3).
        let mut townie_mind = Mind::new(at, 0x8, (true, true), None, [70.0, 180.0], (640, 3));
        townie_mind.side = 7;
        townie_mind.active = true;
        let townie = app
            .world_mut()
            .spawn((
                townie_mind,
                Transform::from_translation(at + Vec3::X * 150.0),
                InTheWay::of(0, 0, None),
                Says::own("keep_townie", Color::WHITE),
            ))
            .id();
        app.update();
        let shown = app.world().get::<Says>(townie).unwrap().shown();
        assert_eq!(shown[0].0, "keep_townie");
        if shown.len() > 1 {
            found_onlooker = true;
        }

        // Child speaking to a non-Daemon hero on settlement ground (`Child::Speaks`).
        let mut nearest = Nearest::default();
        nearest.looked = true;
        let mut child_app = App::new();
        let cell = opensacred_data::world::Cell {
            tile: 0,
            overlays: Vec::new(),
            heights: [0; 4],
            light: [255; 4],
            heights2: [0; 4],
            offsets: [0; 2],
            flags: 0x2,
            ground: 0x40,
        };
        let mut settled_heights = Heights::default();
        settled_heights.add(&opensacred_data::world::Sector {
            x: 0,
            y: 0,
            id: 0,
            liquids: [0; 2],
            cells: vec![cell; opensacred_data::world::SIDE * opensacred_data::world::SIDE],
            statics: Vec::new(),
            layers: Vec::new(),
            buildings: Vec::new(),
        });
        child_app
            .add_plugins(MinimalPlugins)
            .insert_resource(Minds {
                rng: crate::seed::dice(seed),
                specials_origin: None,
            })
            .init_resource::<Crowd>()
            .insert_resource(nearest)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Clock>()
            .insert_resource(Daemon(false))
            .insert_resource(settled_heights)
            .add_systems(Update, behave);
        child_app
            .world_mut()
            .spawn((Transform::from_translation(at), Body::standing()));
        let mut child_mind = Mind::new(at, 0x8, (true, true), None, [70.0, 180.0], (702, 3));
        child_mind.side = 7;
        child_mind.active = true;
        let kid = child_app
            .world_mut()
            .spawn((
                child_mind,
                Transform::from_translation(at + Vec3::X * 120.0),
                InTheWay::of(0, 0, None),
                Says::own("keep_child", Color::WHITE),
            ))
            .id();
        child_app.update();
        let shown = child_app.world().get::<Says>(kid).unwrap().shown();
        assert_eq!(shown[0].0, "keep_child");
        if shown.len() > 1 {
            found_child = true;
        }
    }
    assert!(found_onlooker, "expected onlooker to append a line");
    assert!(found_child, "expected child to append a line");
}

#[test]
fn sector_look_follows_sector_list_order_instead_of_weighing_hero_last() {
    // #7480 (`0x542B20`, `0x5FEAF0`, `0x5FCB70`, `0x602D10`): `think` scans the sector's living
    // objects in FIFO-append / swap-remove sector-list order rather than forcing the hero last.
    let sector_size = crate::iso::CELL * 64.0;
    let in_s0 = Vec3::new(1_000.0, 0.0, 1_000.0);
    let in_s1 = Vec3::new(sector_size + 1_000.0, 0.0, 1_000.0);

    let make_app = |seed: usize| {
        let mut app = App::new();
        let mut nearest = Nearest::default();
        nearest.looked = true;
        nearest.hero_idle = true;
        app.add_plugins(MinimalPlugins)
            .init_resource::<crate::frame::WorldTick>()
            .insert_resource(Minds {
                rng: crate::seed::dice(seed),
                specials_origin: None,
            })
            .init_resource::<SectorLists>()
            .insert_resource(nearest)
            .insert_resource(open_field())
            .init_resource::<FightRules>()
            .init_resource::<crate::fight::Experience>()
            .add_systems(Update, think);
        app.world_mut()
            .resource_mut::<crate::frame::WorldTick>()
            .seconds = Some(0.1);
        app
    };

    // Part A: verify SectorLists FIFO-append, swap-remove, and fresh-load hero-first order.
    let mut app = make_app(1);
    let hero = app
        .world_mut()
        .spawn((Transform::from_translation(in_s0), Body::standing()))
        .id();
    let spawn_npc = |world: &mut World, pos: Vec3, side: u8| {
        let mut m = Mind::new(pos, 0x1, (false, false), None, [70.0, 180.0], (76, 2));
        m.side = side;
        world
            .spawn((
                m,
                Transform::from_translation(pos),
                InTheWay::of(0, 0, None),
                Layered {
                    building: None,
                    layer: 0,
                    open: false,
                },
            ))
            .id()
    };
    let npc_a = spawn_npc(app.world_mut(), in_s0 + Vec3::X * 50.0, 2);
    let npc_b = spawn_npc(app.world_mut(), in_s1, 13);
    app.update();
    assert_eq!(
        app.world().resource::<SectorLists>().entries((0, 0)),
        &[hero, npc_a],
        "fresh sector load puts hero first (`0x602D10`)"
    );
    // `npc_b` crosses into sector (0, 0): appended at tail (`0x5FCB70`).
    app.world_mut()
        .get_mut::<Transform>(npc_b)
        .unwrap()
        .translation = in_s0 + Vec3::X * 80.0;
    app.update();
    assert_eq!(
        app.world().resource::<SectorLists>().entries((0, 0)),
        &[hero, npc_a, npc_b]
    );
    // Hero leaves (0, 0): swap-remove moves tail `npc_b` into index 0 (`[npc_b, npc_a]`).
    app.world_mut()
        .get_mut::<Transform>(hero)
        .unwrap()
        .translation = in_s1;
    app.update();
    assert_eq!(
        app.world().resource::<SectorLists>().entries((0, 0)),
        &[npc_b, npc_a]
    );
    // Hero re-enters (0, 0): appended at tail (`[npc_b, npc_a, hero]`).
    app.world_mut()
        .get_mut::<Transform>(hero)
        .unwrap()
        .translation = in_s0;
    app.update();
    assert_eq!(
        app.world().resource::<SectorLists>().entries((0, 0)),
        &[npc_b, npc_a, hero]
    );

    // Part B: with the same RNG seed where look succeeds and both candidates pass `rand() % 3 != 0`,
    // `think` picks the later entry in the sector list: `fighter` when `[hero, looker, fighter]`,
    // and the hero (`None`) when `[fighter, looker, hero]`.
    let run_order = |seed: usize, hero_enters_last: bool| -> Option<Option<Entity>> {
        let mut app = make_app(seed);
        let hero_start = if hero_enters_last { in_s1 } else { in_s0 };
        let fighter_start = if hero_enters_last {
            in_s0 + Vec3::X * 60.0
        } else {
            in_s1
        };
        let hero = app
            .world_mut()
            .spawn((
                Transform::from_translation(hero_start),
                Body::standing(),
                crate::attack::Attack::ordered(Entity::PLACEHOLDER),
            ))
            .id();
        // Dormant looker (flags 0x1, side 2) starts in (0, 0) while `looked = false`.
        let mut looker_mind = Mind::new(in_s0, 0x1, (false, false), None, [70.0, 180.0], (76, 2));
        looker_mind.side = 2;
        looker_mind.level = 10;
        let looker = app
            .world_mut()
            .spawn((
                looker_mind,
                Transform::from_translation(in_s0),
                InTheWay::of(0, 0, None),
                Layered {
                    building: None,
                    layer: 0,
                    open: false,
                },
            ))
            .id();
        // Fighting rival (side 13, hostile to side 2), closer than the hero (`60 <= 120`).
        let mut fighter_mind = Mind::new(
            fighter_start,
            0x1,
            (false, false),
            None,
            [70.0, 180.0],
            (76, 13),
        );
        fighter_mind.side = 13;
        fighter_mind.level = 1;
        assert!(fighter_mind.send_at_hero());
        let fighter = app
            .world_mut()
            .spawn((
                fighter_mind,
                Transform::from_translation(fighter_start),
                InTheWay::of(0, 0, None),
                Layered {
                    building: None,
                    layer: 0,
                    open: false,
                },
            ))
            .id();
        // Tick 1 (unseen): populates sector lists with the earlier occupant.
        app.world_mut().resource_mut::<Nearest>().looked = false;
        app.update();
        // Tick 2: the later occupant moves into (0, 0), and looker wakes with hero at 120.
        app.world_mut()
            .get_mut::<Transform>(hero)
            .unwrap()
            .translation = in_s0 + Vec3::X * 120.0;
        app.world_mut()
            .get_mut::<Transform>(fighter)
            .unwrap()
            .translation = in_s0 + Vec3::X * 60.0;
        app.world_mut().resource_mut::<Nearest>().looked = true;
        app.world_mut().resource_mut::<Minds>().rng = crate::seed::dice(seed);
        app.update();
        let mind = app.world().get::<Mind>(looker).unwrap();
        mind.fighting().then(|| mind.foe())
    };

    let flipped = (0_usize..128).any(|seed| {
        let fighter_last = run_order(seed, false);
        let hero_last = run_order(seed, true);
        matches!((fighter_last, hero_last), (Some(Some(_)), Some(None)))
    });
    assert!(
        flipped,
        "expected a seed where both candidates pass their roll so the sector-list tail wins: \
         fighter when [hero, looker, fighter] and hero when [fighter, looker, hero]"
    );
}

#[test]
fn ranged_intruder_exits_awake_at_full_health_and_shoots_when_damaged() {
    let mut cells = vec![
        opensacred_data::world::Cell {
            tile: 0,
            overlays: Vec::new(),
            heights: [0; 4],
            light: [255; 4],
            heights2: [0; 4],
            offsets: [0; 2],
            flags: 0x0,
            ground: 0x40,
        };
        64 * 64
    ];
    // Mark cells x >= 10 as settlement ground (`flags & 0x2 != 0`), leaving home at (1, 1) outside.
    for z in 0..64 {
        for x in 10..64 {
            cells[z * 64 + x].flags = 0x2;
        }
    }
    let mut heights = Heights::default();
    heights.add(&opensacred_data::world::Sector {
        x: 0,
        y: 0,
        id: 0,
        liquids: [0; 2],
        cells,
        statics: Vec::new(),
        layers: Vec::new(),
        buildings: Vec::new(),
    });
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, crate::groups::GroupsPlugin))
        .add_message::<crate::voices::Speak>()
        .add_message::<Push>()
        .add_message::<crate::fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<SwoopPassed>()
        .add_message::<crate::fight::DecidesAtRange>()
        .init_resource::<crate::frame::WorldTick>()
        .init_resource::<Minds>()
        .init_resource::<Crowd>()
        .init_resource::<Nearest>()
        .insert_resource(heights)
        .add_systems(Update, pursue);
    app.world_mut()
        .resource_mut::<crate::frame::WorldTick>()
        .seconds = Some(0.1);
    let hero_at = at_cell(12.5, 10.5);
    app.world_mut()
        .spawn((Transform::from_translation(hero_at), Body::standing()));
    let archer_at = at_cell(18.5, 10.5);
    let home_wild = at_cell(1.5, 1.5);
    let make_archer = |home: Vec3| {
        let mut mind = Mind::new(home, 0x1, (false, false), None, [70.0, 180.0], (76, 2));
        mind.side = 2;
        mind.ranged = true;
        assert!(mind.send_at_hero());
        mind
    };
    let spawn_archer = |app: &mut App, home: Vec3, current: u32| {
        app.world_mut()
            .spawn((
                Transform::from_translation(archer_at),
                InTheWay::of(18, 10, None),
                crate::buildings::Layered {
                    building: None,
                    layer: 0,
                    open: false,
                },
                crate::fight::Health {
                    current,
                    most: 100,
                    level: 1,
                },
                make_archer(home),
            ))
            .id()
    };
    let intruder_full = spawn_archer(&mut app, home_wild, 100);
    let intruder_damaged = spawn_archer(&mut app, home_wild, 90);
    let native_full = spawn_archer(&mut app, archer_at, 100);
    for _ in 0..3 {
        app.update();
    }
    let full_mind = app.world().get::<Mind>(intruder_full).unwrap();
    assert!(!full_mind.fighting() && full_mind.awake());
    assert!(app.world().get::<Strikes>(intruder_full).is_none());

    let damaged_mind = app.world().get::<Mind>(intruder_damaged).unwrap();
    assert!(damaged_mind.fighting());
    assert!(app.world().get::<Strikes>(intruder_damaged).is_some());

    let native_mind = app.world().get::<Mind>(native_full).unwrap();
    assert!(native_mind.fighting());
    assert!(app.world().get::<Strikes>(native_full).is_some());
}

#[test]
fn animal_with_foe_of_bearer_targets_nearer_hero_and_post_act_caster_turns_on_attacker() {
    // #7292: an animal (`side 6`) hostile to the hero via bonus 864 (`foe_of_bearer`) must add
    // the hero to `foes` in `ai::think`. Putting a tagged NPC foe before the hero in the sector
    // list and running identical RNG streams with and without `Striking` (`hero_fights`) proves
    // the hero is in `foes`: when `hero_fights`, `picks_foe` admits the hero and overrides the
    // NPC foe back to `None` (`foe == None`), yielding strictly fewer NPC-foe picks.
    let count_npc_picks = |hero_striking: bool| {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(open_field())
            .init_resource::<Minds>()
            .init_resource::<FightRules>()
            .init_resource::<crate::fight::Experience>()
            .init_resource::<crate::fight::Rules>()
            .init_resource::<crate::crowd::Nearest>()
            .init_resource::<crate::frame::WorldTick>()
            .init_resource::<SectorLists>()
            .add_message::<crate::sfx::Play>()
            .add_message::<crate::voices::Speak>()
            .add_systems(Update, think);
        app.world_mut()
            .resource_mut::<crate::frame::WorldTick>()
            .seconds = Some(0.1);
        app.world_mut()
            .resource_mut::<crate::crowd::Nearest>()
            .looked = true;

        let layered = || crate::buildings::Layered {
            building: None,
            layer: 0,
            open: false,
        };
        let hero_at = at_cell(10.5, 10.5);
        let rabbit_at = at_cell(12.5, 10.5);
        let npc_foe_at = at_cell(14.5, 10.5);
        // Spawn hero in sector (1, 0) on tick 1 so `hostile_npc` enters sector (0, 0) first.
        let mut hero_cmd = app.world_mut().spawn((
            Transform::from_translation(at_cell(70.5, 10.5)),
            Body::standing(),
        ));
        if hero_striking {
            hero_cmd.insert(crate::attack::Striking::stand_in());
        }
        let hero = hero_cmd.id();
        let mut hostile_npc = Mind::new(
            npc_foe_at,
            0x1 | opensacred_rules::minds::TAGGED,
            (false, false),
            None,
            [70.0, 180.0],
            (76, 13),
        );
        hostile_npc.side = 13;
        let npc_foe = app
            .world_mut()
            .spawn((
                Transform::from_translation(npc_foe_at),
                InTheWay::of(0, 0, None),
                layered(),
                hostile_npc,
            ))
            .id();
        let mut rabbit_mind = Mind::new(
            rabbit_at,
            0x1,
            (false, false),
            None,
            [70.0, 180.0],
            (516, 6),
        );
        rabbit_mind.side = 6;
        rabbit_mind.foe_of_bearer = true;
        let rabbit = app
            .world_mut()
            .spawn((
                Transform::from_translation(rabbit_at),
                InTheWay::of(0, 0, None),
                layered(),
                rabbit_mind,
            ))
            .id();
        app.update();
        // Move hero into sector (0, 0) so sector list order is [hostile_npc, rabbit, hero].
        app.world_mut()
            .get_mut::<Transform>(hero)
            .unwrap()
            .translation = hero_at;

        let mut npc_picks = 0_u32;
        let mut hero_picks = 0_u32;
        for _ in 0..30 {
            {
                let mut mind = app.world_mut().get_mut::<Mind>(rabbit).unwrap();
                mind.stop();
                mind.wake();
            }
            app.update();
            let mind = app.world().get::<Mind>(rabbit).unwrap();
            assert!(
                mind.fighting(),
                "woken animal with foe_of_bearer must fight"
            );
            if mind.foe() == Some(npc_foe) {
                npc_picks += 1;
            } else if mind.foe().is_none() {
                hero_picks += 1;
            }
        }
        assert!(hero_picks > 0, "animal must engage the hero");
        npc_picks
    };
    let idle_hero_npc_picks = count_npc_picks(false);
    let fighting_hero_npc_picks = count_npc_picks(true);
    assert!(
        fighting_hero_npc_picks < idle_hero_npc_picks,
        "when hero is in `foes` (`mind.hostile()`), fighting hero overrides tagged NPC foe: \
         fighting={fighting_hero_npc_picks} vs idle={idle_hero_npc_picks}"
    );

    // #7273 (a): `turn_on_attackers` spares pre-act `Casting` and turns post-act `Casting`.
    let run_turn = |acted: bool| {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Minds>()
            .add_message::<crate::fight::Hit>()
            .add_systems(Update, turn_on_attackers);
        let hero = app.world_mut().spawn(Body::standing()).id();
        let mut caster_mind = Mind::new(
            Vec3::ZERO,
            0x1,
            (false, false),
            None,
            [70.0, 180.0],
            (266, 2),
        );
        caster_mind.side = 2;
        let mut cast = crate::creature_casts::Casting::new(5, 0, hero, Vec3::ZERO);
        if acted {
            cast.mark_acted();
        }
        let caster = app.world_mut().spawn((caster_mind, cast)).id();
        app.world_mut().write_message(crate::fight::Hit {
            attacker: hero,
            target: caster,
            share: 1.0,
            ranged: false,
            art: None,
            fixed: None,
            kind: crate::fight::Kind::Plain,
            word: crate::fight::Word::None,
            ward: false,
            object: false,
            weapon: None,
        });
        app.update();
        app.world().get::<Mind>(caster).unwrap().fighting()
    };
    assert!(
        !run_turn(false),
        "pre-act Casting must spare turn_on_attackers"
    );
    assert!(run_turn(true), "post-act Casting must turn on attacker");
}
