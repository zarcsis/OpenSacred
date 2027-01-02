use super::*;

#[test]
fn an_art_acts_only_once_its_first_clip_has_blended_in() {
    let mut world = World::new();
    let target = world.spawn_empty().id();
    // The Dwarf's 1080 bare-handed: its hit point at 0.015 of a clip of 3.98 s, its blend
    // 0.2 s (docs/re/arts.md, "The wait for the clip's blend").
    let mut playing = Playing {
        style: Style::Attacke,
        node: AnimationNodeIndex::new(7),
        length: 3.98,
        seconds: 3.98,
        point: Vec3::ZERO,
        points: vec![0.015],
        struck: 0,
        fired: 0,
        gathered: Vec::new(),
        regenerated: false,
        target,
        last: None,
        level: 1,
        factor: 1.0,
        resume: false,
        clip: None,
        graph: AssetId::default(),
        played: 0.0,
        figures: Vec::new(),
        acted: None,
        stance: None,
        lost: false,
        blend: 0.2,
        held_target: true,
    };
    // Past its point at 0.1 s, but blending: it waits.
    assert!(!playing.blended(0.1 / 3.98));
    assert!(!playing.blended(0.199 / 3.98));
    // The blend has run just after 0.2 s, and from then on it waits no more, a later
    // clip's start included.
    assert!(playing.blended(0.201 / 3.98));
    assert!(playing.blended(0.0));
    // A loaded save's art, with no blend, never waits.
    playing.blend = 0.0;
    assert!(playing.blended(0.0));
    // A spell's cast waits for its clip's blend (`0x51D472`; docs/re/arts.md, "The spells' cast").
    let cast = 120.0;
    let expected = arts::clip_blend(0.2, arts::cast_rate(cast));
    let mut cast_art = order::cast_playing(
        155,
        (
            AnimationNodeIndex::new(7),
            Handle::default(),
            AssetId::default(),
        ),
        (1.0, 1.0),
        (Vec3::ZERO, 1.0),
        (target, 1),
        (0.2, cast),
    );
    assert!((cast_art.blend - expected).abs() < 1e-6);
    assert!(!cast_art.blended(expected * 0.5));
    assert!(cast_art.blended(expected + 0.01));
}

#[test]
fn an_arts_case_runs_at_a_tick_once_its_first_clip_has_blended_in() {
    // docs/re/arts.md, "The wait for the clip's blend" (#5360): the roar 1014, a `Rundum` and an
    // `Attacke` of no hit point go on to their case where `Act::ready` holds, a point of the clip
    // where it is past too (`Act::due`).
    let mut world = World::new();
    let target = world.spawn_empty().id();
    let hero = world
        .spawn(Playing {
            length: 3.98,
            seconds: 3.98,
            blend: 0.2,
            ..Playing::stand_in(target)
        })
        .id();
    // The first tick at 0.1 s, in the blend; a frame between the ticks past it; the next tick.
    for (seconds, at_tick, ready) in [(0.1, true, false), (0.25, false, false), (0.3, true, true)] {
        let done = seconds / 3.98;
        let mut entity = world.entity_mut(hero);
        let Some(mut playing) = entity.get_mut::<Playing>() else {
            panic!("the hero plays no art");
        };
        let blended = playing.blended(done);
        let act = Act {
            playing,
            done,
            finished: false,
            blended,
            at_tick,
            standing: AnimationNodeIndex::new(0),
            gun_held: false,
        };
        assert_eq!(act.ready(), ready, "at {seconds} s");
        // The Dwarf's 1080's hit point, 0.015 of its clip, comes with it; a later one waits.
        assert_eq!(act.due()(0.015, done), ready, "at {seconds} s");
        assert!(!act.due()(0.5, done));
    }
}

#[test]
fn the_hurled_blades_strike_nothing_before_their_clip_has_blended_in() {
    // docs/re/arts.md, "The wait for the clip's blend" (#5360): 1054's blades.
    #[derive(Resource, Default)]
    struct Struck(Vec<Entity>);
    fn struck(mut hits: MessageReader<fight::Hit>, mut struck: ResMut<Struck>) {
        struck.0.extend(hits.read().map(|hit| hit.target));
    }
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<WorldTick>()
        .init_resource::<Struck>()
        .add_message::<fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<Spark>()
        .add_systems(Update, (blades, struck).chain());
    app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
    let target = app.world_mut().spawn_empty().id();
    let hero = app
        .world_mut()
        .spawn((
            Playing {
                style: Style::Blades,
                blend: 0.2,
                ..Playing::stand_in(target)
            },
            Blade {
                right: true,
                size: 50.0,
            },
        ))
        .id();
    app.world_mut().spawn((
        Name::new("Bone_weapon_01"),
        GlobalTransform::IDENTITY,
        ChildOf(hero),
    ));
    let mind = Mind::new(Vec3::ZERO, 0, (true, false), None, [70.0, 180.0], (76, 8));
    assert!(mind.hostile());
    let health = Health {
        current: 40,
        most: 100,
        level: 1,
    };
    let goblin = app
        .world_mut()
        .spawn((GlobalTransform::IDENTITY, mind, health))
        .id();
    // At the blade's point, but in the blend: no strike.
    app.update();
    assert!(app.world().resource::<Struck>().0.is_empty());
    // The blend run (`Playing::blended` clears it): struck.
    if let Some(mut playing) = app.world_mut().get_mut::<Playing>(hero) {
        playing.blend = 0.0;
    }
    app.update();
    assert_eq!(app.world().resource::<Struck>().0, [goblin]);
}

#[test]
fn the_hurled_blades_strike_only_creatures_on_her_floor() {
    // docs/re/arts.md, "The Seraphim's" (`0x600340`): 1054 counts only creatures on her own layer.
    #[derive(Resource, Default)]
    struct Struck(Vec<Entity>);
    fn struck(mut hits: MessageReader<fight::Hit>, mut struck: ResMut<Struck>) {
        struck.0.extend(hits.read().map(|hit| hit.target));
    }
    let upstairs = Some((1, 2, 1));
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<WorldTick>()
        .init_resource::<Struck>()
        .add_message::<fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<Spark>()
        .add_systems(Update, (blades, struck).chain());
    app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
    let target = app.world_mut().spawn_empty().id();
    let hero = app
        .world_mut()
        .spawn((
            Body::standing_on(upstairs),
            Playing {
                style: Style::Blades,
                blend: 0.0,
                ..Playing::stand_in(target)
            },
            Blade {
                right: true,
                size: 50.0,
            },
        ))
        .id();
    app.world_mut().spawn((
        Name::new("Bone_weapon_01"),
        GlobalTransform::IDENTITY,
        ChildOf(hero),
    ));
    let spawn_goblin = |world: &mut World, x: f32, level| {
        let mind = Mind::new(Vec3::ZERO, 0, (true, false), None, [70.0, 180.0], (76, 8));
        let health = Health {
            current: 40,
            most: 100,
            level: 1,
        };
        world
            .spawn((
                GlobalTransform::from_translation(Vec3::new(x, 0.0, 0.0)),
                mind,
                health,
                crate::crowd::InTheWay::of(0, 0, level),
            ))
            .id()
    };
    // Closer at the socket point, but downstairs: skipped.
    let _downstairs = spawn_goblin(app.world_mut(), 0.0, None);
    // Slightly farther, on her floor: struck.
    let same_floor = spawn_goblin(app.world_mut(), 10.0, upstairs);
    app.update();
    assert_eq!(app.world().resource::<Struck>().0, [same_floor]);
    // With no hostile on her floor, another floor's creature still takes no strike.
    app.world_mut().despawn(same_floor);
    app.world_mut().resource_mut::<Struck>().0.clear();
    app.update();
    assert!(app.world().resource::<Struck>().0.is_empty());
}

#[test]
fn an_art_playing_plays_its_clip_again_after_a_load_its_hits_counted_on() {
    use crate::doings::{Moment, Saves};
    let mut world = World::new();
    let (target, gone) = (world.spawn_empty().id(), Entity::PLACEHOLDER);
    let playing = Playing {
        style: Style::Hardhit,
        node: AnimationNodeIndex::new(7),
        length: 1.2,
        seconds: 0.8,
        point: Vec3::ZERO,
        points: vec![0.4],
        struck: 1,
        fired: 0,
        gathered: vec![target, gone],
        regenerated: true,
        target,
        last: Some(gone),
        level: 3,
        factor: 1.0,
        resume: false,
        clip: None,
        graph: AssetId::default(),
        played: 0.0,
        figures: Vec::new(),
        acted: Some(1),
        stance: Some(1),
        lost: true,
        blend: 0.0,
        held_target: true,
    };
    let saved = playing.saved(&Moment::default()).unwrap();
    let text = crate::saves::text_of(&saved).unwrap();
    let back = Playing::again(ron::from_str(&text).unwrap(), &Moment::default()).unwrap();
    assert!(back.resume);
    // Its clip plays again from its start: no act, stance nor lost target counted from before
    // the save.
    assert_eq!((back.acted, back.stance, back.lost), (None, None, false));
    assert_eq!(
        (back.node, back.struck, back.regenerated),
        (playing.node, 1, true)
    );
    assert_eq!((back.gathered.clone(), back.last), (vec![target], None));
    assert!((back.length / back.seconds - 1.5).abs() < 1e-6);
}

#[test]
fn a_knock_above_10_plays_the_hit_clip_and_a_weaker_none() {
    let mut world = World::new();
    let strong = world.spawn_empty().id();
    let weak = world.spawn_empty().id();
    let mut queue = bevy::ecs::world::CommandQueue::default();
    {
        let mut commands = Commands::new(&mut queue, &world);
        hit_clip(&mut commands, strong, 1_000.0);
        hit_clip(&mut commands, weak, 10.0);
    }
    queue.apply(&mut world);
    // Laid over the clip in play from 0.25 whatever the creature (#3637).
    assert_eq!(
        world.get::<crate::hit_clips::HitClipAsked>(strong),
        Some(&crate::hit_clips::HitClipAsked {
            weight: 0.25,
            layers: 1
        })
    );
    assert!(world.get::<crate::hit_clips::HitClipAsked>(weak).is_none());
}

#[test]
fn the_dominations_target_is_stopped_unheld_under_the_effect_13_of_her_level() {
    // docs/re/arts.md, "The Vampiress's", 1024: it is stopped, held by nothing, and takes the
    // effect 13 for the art's seconds, of the whole value her level.
    let mut world = World::new();
    let mut mind = Mind::new(
        Vec3::ZERO,
        0x1,
        (false, false),
        Some(7),
        [70.0, 180.0],
        (76, 14),
    );
    assert!(mind.hears_alarm(7, false) && mind.fighting());
    let goblin = world.spawn(mind).id();
    let mut queue = bevy::ecs::world::CommandQueue::default();
    {
        let mut commands = Commands::new(&mut queue, &world);
        vampiress::dominated(&mut commands, goblin, 20.0, 4);
    }
    queue.apply(&mut world);
    let Some(mind) = world.get::<Mind>(goblin) else {
        panic!("the goblin has no mind");
    };
    assert!(!mind.held() && !mind.fighting());
    let mut effects = crate::effects::Effects::default();
    effects.add(
        opensacred_rules::fight::Effect {
            whole: 4,
            ..opensacred_rules::fight::Effect::new(opensacred_rules::arts::DOMINATED, 0.0)
        },
        20.0,
    );
    assert_eq!(world.get::<crate::effects::Effects>(goblin), Some(&effects));
}

/// Sector (0, 0) walked on, but for the column of cells 3, open at the row `gap` if any.
fn column_walled(gap: Option<usize>) -> crate::terrain::Heights {
    use opensacred_data::world::{Cell, SIDE, Sector};
    let cell = |ground| Cell {
        tile: 0,
        overlays: Vec::new(),
        heights: [0; 4],
        light: [255; 4],
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground,
    };
    let cells = (0..SIDE * SIDE)
        .map(|k| {
            let wall = k % SIDE == 3 && Some(k / SIDE) != gap;
            cell(if wall { 0x41 } else { 0x40 })
        })
        .collect();
    let mut heights = crate::terrain::Heights::default();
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
    heights
}

#[test]
fn an_art_on_an_enemy_wants_a_line_of_sight_or_a_way() {
    let at = |x: f32, y: f32| crate::iso::ground(x + 0.5, y + 0.5);
    let walled = column_walled(None);
    // On the same side, the line.
    assert!(enemy_reached(
        (at(5.0, 5.0), None),
        at(9.0, 5.0),
        &walled,
        false
    ));
    // Beyond the wall, neither a line nor a way (#3361).
    assert!(!enemy_reached(
        (at(1.0, 5.0), None),
        at(6.0, 5.0),
        &walled,
        false
    ));
    // A gap down the wall: no line, but a way.
    let gapped = column_walled(Some(20));
    assert!(enemy_reached(
        (at(1.0, 5.0), None),
        at(6.0, 5.0),
        &gapped,
        false
    ));
}

#[test]
fn an_arts_first_run_wants_a_walks_line_that_no_creature_but_its_target_stops() {
    // docs/re/arts.md, "The maker's turn" (#5363): 1059 at a goblin within reach behind a wall
    // that a way goes round, which the click's test admits, is refused at its first run.
    let at = |x: f32, y: f32| crate::iso::ground(x + 0.5, y + 0.5);
    let gapped = column_walled(Some(20));
    let (here, there) = (at(2.0, 5.0), at(4.0, 5.0));
    assert!(enemy_reached((here, None), there, &gapped, false));
    let none = |cell, at| gapped.walkable_on(cell, at);
    assert!(!first_run_way(
        (here, None),
        there,
        false,
        (&gapped, false),
        none
    ));
    // On the same side, the line; one creature on it the line goes round, three across it
    // stop it.
    let (near, beyond) = (at(5.0, 5.0), at(7.0, 5.0));
    assert!(first_run_way(
        (near, None),
        beyond,
        false,
        (&gapped, false),
        none
    ));
    let between = crate::paths::cell_of(at(6.0, 5.0).x, at(6.0, 5.0).z);
    let one = |cell, at| gapped.walkable_on(cell, at) && cell != between;
    assert!(first_run_way(
        (near, None),
        beyond,
        false,
        (&gapped, false),
        one
    ));
    let stands = |cell: crate::paths::Cell, at| {
        gapped.walkable_on(cell, at) && !(cell.0 == between.0 && (cell.1 - between.1).abs() <= 1)
    };
    assert!(!first_run_way(
        (near, None),
        beyond,
        false,
        (&gapped, false),
        stands
    ));
    // With a gun the line of sight, which the wall stops too.
    assert!(!first_run_way(
        (here, None),
        there,
        true,
        (&gapped, false),
        none
    ));
    assert!(first_run_way(
        (near, None),
        beyond,
        true,
        (&gapped, false),
        stands
    ));
}

#[test]
fn the_dwarfs_gun_rundum_gathers_the_hostiles_in_his_sight() {
    let at = |x: f32, y: f32| crate::iso::ground(x + 0.5, y + 0.5);
    let walled = column_walled(None);
    let mut world = World::new();
    let [target, behind, dead, far, near, nearer, next] =
        std::array::from_fn(|_| world.spawn_empty().id());
    let here = at(5.0, 5.0);
    // Nearest first: its target, one behind the wall, one dead, one 1,000 off or more, and
    // three in his sight, of which the first two fill the slots left.
    let listed = [
        (target, at(6.0, 5.0), 60, true),
        (behind, at(1.0, 5.0), 60, true),
        (dead, at(7.0, 5.0), 60, false),
        (near, at(8.0, 5.0), 60, true),
        (nearer, at(9.0, 5.0), 60, true),
        (next, at(10.0, 5.0), 60, true),
        (far, here + Vec3::X * 1_000.0, 60, true),
    ];
    assert_eq!(
        gathers((here, None, target), listed, (&walled, false)),
        [near, nearer, next]
    );
    // The wall gapped, the one behind it is in sight.
    let gapped = column_walled(Some(5));
    assert_eq!(
        gathers((here, None, target), listed, (&gapped, false)),
        [behind, near, nearer]
    );
    // Only the target listed: none.
    assert!(
        gathers(
            (here, None, target),
            listed.into_iter().take(1),
            (&walled, false)
        )
        .is_empty()
    );
}

#[test]
fn a_walk_in_the_claw_jumps_flight_takes_the_action_and_ends_the_flight() {
    // docs/re/arts.md, "A walk while an art plays", "The Vampiress's" (#5446): 1032 sets no bit,
    // so that a walk in its flight takes the action at the next tick, the flight ending there.
    let mut world = World::new();
    let target = world.spawn_empty().id();
    let flying = |style| Playing {
        style,
        struck: 1,
        ..Playing::stand_in(target)
    };
    let takes = |ends_flight| styles::WalkOrdered::Takes { ends_flight };
    assert_eq!(
        styles::walk_ordered(&flying(Style::Jump), 1032, true),
        takes(true)
    );
    // Between the world's ticks it waits.
    assert_eq!(
        styles::walk_ordered(&flying(Style::Jump), 1032, false),
        styles::WalkOrdered::Waits
    );
    // The Gladiator's and the Seraphim's jumps hold the bit to their landing, the Daemon's charge
    // to its end: the walk is lost.
    for art in [1003, 1017] {
        assert_eq!(
            styles::walk_ordered(&flying(Style::Jump), art, true),
            styles::WalkOrdered::Lost
        );
    }
    assert_eq!(
        styles::walk_ordered(&flying(Style::Charge), 1091, true),
        styles::WalkOrdered::Lost
    );
    // Landed, the Gladiator's takes it.
    let landed = Playing {
        struck: 2,
        ..flying(Style::Jump)
    };
    assert_eq!(styles::walk_ordered(&landed, 1003, true), takes(true));
    // The Dark Elf's leap flies on, the hero walking on from its landing.
    assert_eq!(
        styles::walk_ordered(&flying(Style::Panther), 1043, true),
        takes(false)
    );
}

#[test]
fn the_dwarfs_gun_rundum_marks_its_act_at_its_last_shot_and_plays_on_to_its_stance() {
    // docs/re/arts.md, "Which arts end at their act" (#5443): its run past its last hit point sets
    // the ending flag alone, so that it ends at the second tick after its stance.
    let mut world = World::new();
    let target = world.spawn_empty().id();
    let mut playing = Playing {
        style: Style::Rundum,
        points: vec![0.2, 0.35, 0.5, 0.6, 0.65],
        ..Playing::stand_in(target)
    };
    // Its fourth shot fired: no act yet.
    playing.fired = 4;
    assert!(!strikes::gun_rundum_ends(&mut playing, true, false));
    assert_eq!(playing.acted, None);
    // Its fifth, at a tick: its act marked, and it plays on.
    playing.fired = 5;
    assert!(!strikes::gun_rundum_ends(&mut playing, true, false));
    assert_eq!(playing.acted, Some(0));
    // An attack ordered meanwhile is taken at the second tick after the act.
    playing.acted = Some(2);
    assert!(playing.lets_go());
    assert!(!strikes::gun_rundum_ends(&mut playing, true, false));
    assert_eq!(playing.acted, Some(2));
    // The second tick after its stance started ends it.
    let finished = arts::ends_after_stance(Some(2));
    assert!(strikes::gun_rundum_ends(&mut playing, true, finished));
    // A frame between the ticks, or one in its clip's blend, marks nothing.
    let mut between = Playing {
        fired: 5,
        ..playing.clone()
    };
    between.acted = None;
    assert!(!strikes::gun_rundum_ends(&mut between, false, false));
    assert_eq!(between.acted, None);
    // A clip of no hit point marks it at its first run past the blend, with no shot.
    let mut none = Playing {
        style: Style::Rundum,
        ..Playing::stand_in(target)
    };
    assert!(!strikes::gun_rundum_ends(&mut none, true, false));
    assert_eq!(none.acted, Some(0));
}

#[test]
fn a_flight_that_a_wall_stops_sparks_at_its_flier() {
    use opensacred_data::world::{Cell, SIDE, Sector};
    use std::time::Duration;
    #[derive(Resource, Default)]
    struct Seen(Vec<crate::hit_sparks::Spark>);
    fn seen(mut sparks: MessageReader<crate::hit_sparks::Spark>, mut seen: ResMut<Seen>) {
        seen.0.extend(sparks.read().copied());
    }
    // The ground of sector (0, 0) walked on, but for the column of cells 3.
    let cell = |ground| Cell {
        tile: 0,
        overlays: Vec::new(),
        heights: [0; 4],
        light: [255; 4],
        heights2: [0; 4],
        offsets: [0; 2],
        flags: 0,
        ground,
    };
    let cells = (0..SIDE * SIDE)
        .map(|k| cell(if k % SIDE == 3 { 0x41 } else { 0x40 }))
        .collect();
    let mut heights = crate::terrain::Heights::default();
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
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(50),
        ))
        .insert_resource(heights)
        .init_resource::<Seen>()
        .add_message::<crate::hit_sparks::Spark>()
        .add_systems(Update, (leap, seen).chain());
    let at = |cells: f32| Vec3::new(cells * crate::iso::CELL, 0.0, 30.0);
    // A hero's flight from the column 1 to the 5, over the wall, stops there with the sparks;
    // one within the open ground lands with none.
    for (to, sparked) in [(5.5, true), (2.5, false)] {
        app.world_mut().resource_mut::<Seen>().0.clear();
        let flier = app
            .world_mut()
            .spawn((
                Transform::from_translation(at(1.5)),
                Leap {
                    from: at(1.5),
                    to: at(to),
                    time: 0.5,
                    flown: 0.0,
                    peak: 0.0,
                    stops: true,
                },
            ))
            .id();
        for _ in 0..15 {
            app.update();
        }
        let expected = if sparked {
            vec![crate::hit_sparks::Spark {
                art: FLIGHT_STOP_SPARKS,
                by: flier,
                on: flier,
            }]
        } else {
            Vec::new()
        };
        assert_eq!(app.world().resource::<Seen>().0, expected);
        // Stopped short of the wall, or landed on its point.
        let x = app.world().get::<Transform>(flier).map(|t| t.translation.x);
        let landed = |x: f32| (x - to * crate::iso::CELL).abs() < 1.0;
        assert!(x.is_some_and(|x| x < 3.0 * crate::iso::CELL && landed(x) != sparked));
    }
}

#[test]
fn a_wearers_bone_is_its_own_not_its_worn_items() {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    let at = |y: f32| GlobalTransform::from_translation(Vec3::Y * y);
    let wearer = world.spawn(GlobalTransform::IDENTITY).id();
    world.spawn((Name::new(HAND_BONE), at(60.0), ChildOf(wearer)));
    // The worn item's node of the same name, at its rest pose, its last child, met first.
    let piece = world
        .spawn((
            crate::npcs::WornBy(wearer),
            GlobalTransform::IDENTITY,
            ChildOf(wearer),
        ))
        .id();
    world.spawn((Name::new(HAND_BONE), at(-36.0), ChildOf(piece)));
    let found = world
        .run_system_once(
            move |children: Query<&Children>,
                  bones: Query<(&Name, &GlobalTransform)>,
                  worn: Worn| {
                bone(wearer, &[HAND_BONE], &children, (&bones, &worn))
            },
        )
        .ok()
        .flatten();
    assert_eq!(found, Some(Vec3::Y * 60.0));
}

#[test]
fn the_dwarfs_guns_play_at_his_casts_rate() {
    // docs/re/arts.md, "The Dwarf's": the slots 147, 145 and 146 at the stats' `+0x3E` times
    // 0.01, so 1.5 at the casts' speed 150, whatever his attack speed.
    let slots = Slots::of([(147, "FLAMER"), (145, "MORTAR"), (146, "CANNON")]);
    let guns = super::clips(8, 13, false, Some(&slots), &HashMap::new());
    let node = |name: &ArtClipName| hero::ArtNode {
        style: name.style,
        node: None,
        clip: None,
        points: Vec::new(),
        rate: name.rate,
        fixed: name.fixed,
        cast: name.cast,
        halved: name.halved,
        blend: name.blend,
        stand_in: name.stand_in,
    };
    for style in [Style::Flamer, Style::Mortar, Style::Cannon] {
        let gun = node(guns.iter().find(|clip| clip.style == style).unwrap());
        let rate = art_rate(&gun, gun.rate, None, (1.4, arts::cast_rate(150.0)));
        assert!((rate - 1.5).abs() < 1e-6, "{style:?}: {rate}");
    }
    // A kick at its rate itself, another art times the attack's clip speed, and from the saddle
    // by its saddle's rate.
    let mut art = node(guns.first().unwrap());
    art.cast = false;
    assert_eq!(art_rate(&art, 1.0, None, (1.4, 1.5)), 1.0);
    art.fixed = false;
    assert_eq!(art_rate(&art, 0.5, None, (1.4, 1.5)), 0.7);
    assert_eq!(
        art_rate(&art, 0.5, Some(SaddleRate::Attack), (1.4, 1.5)),
        1.4
    );
    assert_eq!(art_rate(&art, 0.5, Some(SaddleRate::One), (1.4, 1.5)), 1.0);
}

#[test]
fn the_heroes_arts_play_their_models_clips_with_their_hit_points() {
    let slots = Slots::of([
        (211, "SERA_SPECIAL_MULTI_1H"),
        (153, "SERA_ATTACK_SPECIAL10"),
    ]);
    let points = HashMap::from([(
        "SERA_SPECIAL_MULTI_1H".to_owned(),
        vec![0.137, 0.228, 0.316, 0.454, 0.577, 0.726, 0.747, 0.0],
    )]);
    let clips = clips(1, 1, false, Some(&slots), &points);
    let attacke = clips.iter().find(|c| c.style == Style::Attacke).unwrap();
    assert_eq!(attacke.clip.as_deref(), Some("SERA_SPECIAL_MULTI_1H"));
    assert_eq!((attacke.points.len(), attacke.rate), (7, 0.73));
    let rundum = clips.iter().find(|c| c.style == Style::Rundum).unwrap();
    assert!(rundum.points.is_empty());
    // Her `Hardhit` plays one of the attack's clips.
    let hardhit = clips.iter().find(|c| c.style == Style::Hardhit).unwrap();
    assert_eq!(hardhit.clip, None);
    // The Mage's executor has the generic `Attacke` and `Hardhit` alone of those (#4601); his
    // spells play the clip of their slot whatever he holds, at their own rate (#872).
    let generic: Vec<_> = super::clips(3, 1, false, Some(&slots), &points)
        .iter()
        .map(|clip| (clip.style, clip.fixed))
        .collect();
    assert_eq!(generic, [(Style::Attacke, true), (Style::Hardhit, true)]);
    let mage = Slots::of([(155, "MAGE_CAST_MAGIC02"), (161, "MAGE_CAST_MAGIC08")]);
    let casts = super::clips(3, 4, false, Some(&mage), &points);
    let fireball = arts::style(spells::FIREBALL).unwrap();
    let cast = casts.iter().find(|c| c.style == fireball).unwrap();
    assert_eq!(cast.clip.as_deref(), Some("MAGE_CAST_MAGIC02"));
    assert!(cast.fixed && cast.rate == 1.0);
    // With his model's slots, his casts and the `Hardhit`'s attack's clip.
    assert_eq!(
        casts.iter().map(|c| c.style).collect::<Vec<_>>(),
        [Style::Hardhit, Style::Cast(155), Style::Cast(161)]
    );
}

#[test]
fn the_mortar_wants_its_point_on_the_makers_floor_and_a_straight_way_in_a_dungeon() {
    let cell = crate::iso::CELL;
    let here = Vec3::new(0.5, 0.0, 0.5) * cell;
    let point = Vec3::new(6.5, 0.0, 0.5) * cell;
    // A wall across the line at the cell 3.
    let walkable = |(x, _): crate::paths::Cell| x != 3;
    let floor = Some((1, 2, 0));
    // Outside a dungeon the shell flies over the wall.
    assert!(mortar_reaches((here, None), (point, None), false, walkable));
    // In one it wants a straight way.
    assert!(!mortar_reaches((here, None), (point, None), true, walkable));
    assert!(mortar_reaches((here, None), (point, None), true, |_| true));
    // Its point on another floor than the maker's, never.
    assert!(!mortar_reaches((here, None), (point, floor), false, |_| {
        true
    }));
    assert!(!mortar_reaches((here, floor), (point, None), true, |_| {
        true
    }));
    assert!(mortar_reaches((here, floor), (point, floor), true, |_| {
        true
    }));
}

#[test]
fn a_point_wants_a_straight_way_a_place_to_stand_and_the_makers_floor() {
    let cell = crate::iso::CELL;
    let here = Vec3::new(0.5, 0.0, 0.5) * cell;
    let point = Vec3::new(6.5, 0.0, 0.5) * cell;
    let floor = Some((1, 2, 0));
    let open = |_| true;
    assert!(point_reached((here, None), (point, None), (open, open)));
    // A wall across the line at the cell 3, wherever.
    assert!(!point_reached(
        (here, None),
        (point, None),
        (|(x, _)| x != 3, open)
    ));
    // The water there, which the line flies over and nothing stands on (#3358).
    assert!(point_reached(
        (here, None),
        (point, None),
        (open, |(x, _)| x != 3)
    ));
    // The point's own cell not to be stood on.
    assert!(!point_reached(
        (here, None),
        (point, None),
        (open, |(x, _)| x != 6)
    ));
    // Another floor than the maker's.
    assert!(!point_reached((here, None), (point, floor), (open, open)));
    assert!(point_reached((here, floor), (point, floor), (open, open)));
}

#[test]
fn a_boss_by_its_rank_is_knocked_back_at_a_lower_chance() {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    let boss = world.spawn(fight::Ranked(fight::Rank::Boss)).id();
    let champion = world.spawn(fight::Ranked(fight::Rank::Champion)).id();
    let common = world.spawn_empty().id();
    let bosses = world
        .run_system_once(move |ranks: Query<&fight::Ranked>| {
            [boss, champion, common].map(|entity| is_boss(&ranks, entity))
        })
        .unwrap();
    assert_eq!(bosses, [true, false, false]);
    // A kick of the level 1 at a goblin of level 10: 50 % at a common creature, 50/1.3 at a boss.
    let mut mind = Mind::new(Vec3::ZERO, 0, (true, false), None, [70.0, 180.0], (76, 8));
    mind.thinks.level = 10;
    let knocks = |boss| {
        let mut dice = Rng::of(50, 39, 10);
        (0..10_000)
            .filter(|_| knocks_back(&mut dice, 1, &mind, boss))
            .count()
    };
    assert!((4_700..5_300).contains(&knocks(false)));
    assert!((3_600..4_200).contains(&knocks(true)));
    assert!(may_knock(1, &mind, true));
}

#[test]
fn an_orders_walk_goes_on_to_its_creatures_body_and_makes_the_art_at_once_once_it_is_gone() {
    // docs/re/arts.md, "The order's distance" (`0x4FD0F0`, #5621): no later run ends the order;
    // on its walk a creature struck down, dying or lying dead is walked on to where its body
    // lies, and one gone from the world is made at once; at the first run the launch test
    // takes only a creature alive and hostile, or a friend for the launch type 2.
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    let health = |current| Health {
        current,
        most: 100,
        level: 1,
    };
    let at = |x| GlobalTransform::from_translation(Vec3::new(x, 0.0, 0.0));
    let mind = Mind::new(Vec3::ZERO, 0, (true, false), None, [70.0, 180.0], (76, 8));
    let mut peaceful = mind.clone();
    peaceful.turned = true;
    let stashed = crate::npcs::Stashed {
        mind: mind.clone(),
        way: crate::crowd::InTheWay::of(0, 0, None),
        lain: 1.0,
    };
    let targets = [
        world.spawn((at(1.0), mind.clone(), health(40))).id(),
        world.spawn((at(2.0), mind.clone(), health(0))).id(),
        world
            .spawn((at(3.0), mind, health(0), Dies::default()))
            .id(),
        world.spawn((at(4.0), stashed, Dies::default())).id(),
        world.spawn((at(5.0), Dies::default())).id(),
        world.spawn((at(6.0), peaceful, health(40))).id(),
        world.spawn_empty().id(),
    ];
    world.despawn(targets[6]);
    let aims = world
        .run_system_once(move |creatures: Living, dying: Lying| {
            targets.map(|target| {
                let aim = |walking, friendly, follower| {
                    order::order_target(
                        (target, walking, friendly, follower),
                        (&creatures, &dying),
                        |_: &Mind| 60,
                    )
                };
                [
                    aim(false, false, false),
                    aim(true, false, false),
                    aim(false, true, false),
                    aim(false, true, true),
                ]
            })
        })
        .unwrap();
    let on = |x| order::Aim::At(Vec3::new(x, 0.0, 0.0), 60);
    let (refused, gone) = (order::Aim::Refused, order::Aim::Gone);
    assert_eq!(
        aims,
        [
            // Alive and hostile: launch type 2 refuses even with `follower == true`.
            [on(1.0), on(1.0), refused, refused],
            // Struck down this frame, dying, lying dead: walked on to.
            [refused, on(2.0), refused, refused],
            [refused, on(3.0), refused, refused],
            [refused, on(4.0), refused, refused],
            // A body that goes with its death, a creature gone from the world.
            [refused, gone, refused, refused],
            // Turned peaceful: refused at the first run for launch type 1 and for launch type 2
            // without `Follower`, accepted for launch type 2 only when `follower == true`
            // (`0x5490B0`, `0x4FD0F0`; docs/re/arts.md, "The order's distance").
            [refused, on(6.0), refused, on(6.0)],
            [refused, gone, refused, refused],
        ]
    );
}

#[test]
fn a_kick_sparks_at_its_target_living_or_dead_and_strikes_only_the_living() {
    // docs/re/arts.md, "The kicks": the sparks come whether the target lives or not, the strike
    // dropped at a body, and none where no creature is its target.
    let health = |current| Health {
        current,
        most: 100,
        level: 1,
    };
    assert_eq!(kicks::kicked(Some(&health(40)), false), (true, true));
    // Struck down this frame, or dying, or lying dead.
    assert_eq!(kicks::kicked(Some(&health(0)), false), (true, false));
    assert_eq!(kicks::kicked(None, true), (true, false));
    // No creature.
    assert_eq!(kicks::kicked(None, false), (false, false));
}

#[test]
fn a_slide_goes_from_its_kickers_place_and_ends_where_its_kicker_is_gone_or_itself() {
    use std::time::Duration;
    // docs/re/arts.md, "The slide" (#4707).
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(50),
        ))
        .insert_resource(column_walled(None))
        .add_message::<fight::Hit>()
        .add_systems(Update, knock);
    let at = |x: f32| crate::iso::ground(x + 0.5, 10.5);
    let kicker = app
        .world_mut()
        .spawn(GlobalTransform::from_translation(at(5.0)))
        .id();
    let knocked = |app: &mut App, by: Option<Entity>| {
        let world = app.world_mut();
        let entity = world
            .spawn((
                Transform::from_translation(at(6.0)),
                crate::crowd::InTheWay::object(None),
            ))
            .id();
        world.entity_mut(entity).insert(Knocked {
            by: by.unwrap_or(entity),
            origin: None,
            left: 1_000.0,
            held: 0.0,
            throw: None,
            unheld: false,
        });
        entity
    };
    let sliding = knocked(&mut app, Some(kicker));
    let alone = knocked(&mut app, None);
    let gone = app.world_mut().spawn_empty().id();
    let orphan = knocked(&mut app, Some(gone));
    app.world_mut().despawn(gone);
    for _ in 0..3 {
        app.update();
    }
    let x = |app: &App, entity| {
        app.world()
            .get::<Transform>(entity)
            .map(|t| t.translation.x)
    };
    // Away from its kicker, sliding on.
    assert!(x(&app, sliding).is_some_and(|x| x > at(6.0).x + 1.0));
    assert!(app.world().get::<Knocked>(sliding).is_some());
    // Knocked by itself or by one gone, it stands, its slide over.
    for entity in [alone, orphan] {
        assert_eq!(x(&app, entity), Some(at(6.0).x));
        assert!(app.world().get::<Knocked>(entity).is_none());
    }
}

#[test]
fn a_thrown_creature_knocks_another_within_the_sum_of_their_sizes_on_the_same_floor() {
    use std::time::Duration;
    // docs/re/arts.md, "The Dwarf's", 1083 (#5387): bowling uses the sum of the flyer's and the
    // met creature's sizes on the flyer's floor.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(50),
        ))
        .insert_resource(column_walled(None))
        .add_message::<fight::Hit>()
        .add_systems(Update, knock);
    let start = crate::iso::ground(5.5, 5.5);
    let thrower = app.world_mut().spawn_empty().id();
    let flyer = app
        .world_mut()
        .spawn((
            Transform::from_translation(start),
            crate::crowd::InTheWay::of(0, 0, None),
            crate::arrows::Size(30.0),
            Knocked {
                by: thrower,
                origin: None,
                left: 0.0,
                held: 2.0,
                throw: Some(arts::Flight::new([10.0, 0.0], arts::THROW_RISE)),
                unheld: false,
            },
        ))
        .id();
    let other_at = |world: &mut World, dx: f32, level: crate::terrain::Level, size: f32| {
        world
            .spawn((
                Transform::from_translation(start + Vec3::X * dx),
                Mind::new(Vec3::ZERO, 0, (true, false), None, [70.0, 180.0], (76, 8)),
                Health {
                    current: 40,
                    most: 100,
                    level: 1,
                },
                crate::crowd::InTheWay::of(0, 0, level),
                crate::arrows::Size(size),
            ))
            .id()
    };
    let world = app.world_mut();
    // Same position but on another floor: not knocked.
    let other_floor = other_at(world, 10.0, Some((1, 2, 0)), 60.0);
    // Smaller size (30 + 10 = 40 < 50): not knocked even though < 30 + default 50; placed on the
    // opposite side from `met` so `met`'s own bowled flight does not collide with it.
    let small_out = other_at(world, -50.0, None, 10.0);
    // Larger size (30 + 60 = 90 > 85): knocked even though > 30 + default 50.
    let met = other_at(world, 85.0, None, 60.0);
    app.update();
    app.update();
    let world = app.world();
    assert!(world.get::<Knocked>(flyer).is_some());
    assert!(world.get::<Knocked>(other_floor).is_none());
    assert!(world.get::<Knocked>(small_out).is_none());
    assert!(world.get::<Knocked>(met).is_some());
}

#[test]
fn the_clip_in_play_lasts_its_seconds_at_its_speed() {
    let mut animations = Assets::<AnimationClip>::default();
    let mut clip = AnimationClip::default();
    clip.set_duration(3.0);
    let clip = animations.add(clip);
    let (graph, node) = AnimationGraph::from_clip(clip);
    let mut player = AnimationPlayer::default();
    let mut transitions = AnimationTransitions::new();
    transitions
        .play(&mut player, node, Duration::ZERO)
        .set_speed(1.5);
    let seconds = in_play((&player, &transitions), Some(&graph), &animations);
    assert_eq!(seconds, Some(2.0));
    // Two loops last twice as long; one for ever lasts past any end, its streak 1 s.
    if let Some(playing) = player.animation_mut(node) {
        playing.set_repeat(bevy::animation::RepeatAnimation::Count(2));
    }
    assert_eq!(
        in_play((&player, &transitions), Some(&graph), &animations),
        Some(4.0)
    );
    if let Some(playing) = player.animation_mut(node) {
        playing.repeat();
    }
    let looping = in_play((&player, &transitions), Some(&graph), &animations);
    assert_eq!(looping, Some(f32::INFINITY));
    assert_eq!(
        looping.map(opensacred_rules::particles::streak_seconds),
        Some(1.0)
    );
    // A stop's stance (#5218) ends so far on that its streak lasts 0 ms.
    if let Some(playing) = player.animation_mut(node) {
        playing.set_repeat(bevy::animation::RepeatAnimation::Count(
            crate::hero::STOP_LOOPS,
        ));
    }
    let stopped = in_play((&player, &transitions), Some(&graph), &animations);
    assert_eq!(stopped, Some(0.0));
    assert_eq!(
        stopped.map(opensacred_rules::particles::streak_seconds),
        Some(0.0)
    );
    // No graph, or nothing playing: none.
    assert_eq!(in_play((&player, &transitions), None, &animations), None);
    let idle = AnimationTransitions::new();
    assert_eq!(in_play((&player, &idle), Some(&graph), &animations), None);
}

#[test]
fn a_spell_holds_the_bit_0x10_until_its_act_and_an_art_by_its_own_runs() {
    // docs/re/arts.md, "A click during the cast" and "A walk while an art plays".
    let target = Entity::PLACEHOLDER;
    let mut cast = Playing {
        style: Style::Cast(154),
        ..Playing::stand_in(target)
    };
    assert!(cast.holds_bit(2));
    cast.struck = 1;
    assert!(!cast.holds_bit(2));
    let mut bite = Playing::stand_in(target);
    assert!(!bite.holds_bit(1030) && bite.holds_bit(1010));
    // The bite holds it from its act, the backbreaker loses it at its let-go.
    bite.struck = 1;
    assert!(bite.holds_bit(1030) && !bite.holds_bit(1010));
}

#[test]
fn an_attack_ordered_after_a_spells_act_is_taken_at_the_first_tick_after_it() {
    // docs/re/arts.md, "A click during the cast" (#5393, #7525): `0x53AAAA` waits on weapon arts
    // 8–15 alone, so a click after a spell's act is taken at the next tick (`acted` starts at 1).
    let mut cast = Playing {
        style: Style::Cast(154),
        ..Playing::stand_in(Entity::PLACEHOLDER)
    };
    assert!(!cast.lets_go());
    cast.spell_acts();
    assert!(cast.struck == 1 && !cast.holds_bit(2));
    // The ticks of the world after it, as `styles::advance` counts them.
    let mut taken = Vec::new();
    for _ in 0..3 {
        taken.push(cast.lets_go());
        cast.acted = cast.acted.map(|ticks| ticks + 1);
    }
    assert_eq!(taken, [false, true, true]);
}

#[test]
fn the_daemons_attacke_with_a_bow_is_the_attackes_shot() {
    // Her `Attacke` 1092 with a bow or a crossbow is 1063's shot, as every class's own (#5042);
    // with a gun, bare-handed or for her other arts, no shot.
    assert_eq!(bow_shot(1092, true, false), Some(arts::BOW_ATTACKE));
    assert_eq!(bow_shot(1080, true, false), Some(arts::BOW_ATTACKE));
    assert_eq!(bow_shot(1092, true, true), None);
    assert_eq!(bow_shot(1092, false, false), None);
    for art in [1090, 1091, 1097] {
        assert_eq!(bow_shot(art, true, false), None, "{art}");
    }
    assert_eq!(bow_shot(1070, true, false), Some(arts::BOW_HARDHIT));
    assert_eq!(bow_shot(1069, true, false), Some(arts::BOW_RUNDUM));
}

#[test]
fn an_attacke_takes_the_nearest_of_the_heros_list_once_its_target_dies_or_leaves() {
    let [target, far, near, friend] = [1, 2, 3, 4].map(Entity::from_raw_u32).map(Option::unwrap);
    let creature = |distance, hostile| Candidate {
        id: 0,
        distance,
        reach: 130,
        hostile,
        alive: true,
    };
    // The hero's list, nearest first: a creature he may not strike, then two goblins.
    let listed = [
        (friend, creature(20, false)),
        (near, creature(60, true)),
        (far, creature(120, true)),
    ];
    // Its target alive within the reach and 45, whether listed or not, its hostility not asked.
    let kept = creature(100, false);
    assert_eq!(
        strikes::attacke_next(target, Some(kept), &listed),
        Some(target)
    );
    // Dead, a body, or beyond the reach and 45: the nearest of the list it may strike.
    let dead = Candidate {
        alive: false,
        ..kept
    };
    assert_eq!(
        strikes::attacke_next(target, Some(dead), &listed),
        Some(near)
    );
    assert_eq!(strikes::attacke_next(target, None, &listed), Some(near));
    let beyond = creature(176, true);
    assert_eq!(
        strikes::attacke_next(target, Some(beyond), &listed),
        Some(near)
    );
    // A listed target beyond them is not taken again; none left ends the art.
    let listed = [(near, beyond), (far, creature(120, true))];
    assert_eq!(strikes::attacke_next(near, None, &listed), Some(far));
    assert_eq!(strikes::attacke_next(near, None, &listed[..1]), None);
}

#[test]
fn an_attacke_that_lost_its_target_gives_a_running_combo_no_next_step() {
    let target = Entity::from_raw_u32(1).unwrap();
    assert!(Playing::acted_at(target).next_step_due(1059, None));
    assert!(!Playing::lost_at(target).next_step_due(1059, None));
}

#[test]
fn a_boon_on_a_friend_is_his_but_the_daemons_forms_change_their_maker_on_any_creature() {
    // docs/re/arts.md, "The special weapon arts" and "The Daemon's" (#3124, #5365).
    let [hero, target] = [1, 2].map(Entity::from_raw_u32).map(Option::unwrap);
    assert_eq!(boons::bearer(Some(2), 1015, (hero, target), true), target);
    assert_eq!(boons::bearer(Some(2), 1015, (hero, target), false), hero);
    assert_eq!(boons::bearer(Some(0), 1015, (hero, target), true), hero);
    for form in [arts::FORM, 1097, 1100] {
        assert_eq!(boons::bearer(Some(2), form, (hero, target), true), hero);
    }
}

#[test]
fn a_hold_that_stops_ends_its_creatures_cast_and_walk_and_holds_it() {
    // docs/re/ai.md, "The holds that stop" (#5594): the jump's stun, the backbreaker's take-up and
    // the claw's and the viper's holds stop their creature first (`0x54E6D0`), its cast and its
    // cast's clip ended, before what they give it after.
    use crate::creature_casts::Casting;
    use crate::npcs::{ClipActs, ScriptClip, Walk};
    let mut world = World::new();
    let mind = crate::ai::Mind::new(Vec3::ZERO, 0x1, (false, true), None, [70.0, 180.0], (48, 5));
    assert!(!mind.held());
    let caster = world
        .spawn((
            Health {
                current: 50,
                most: 50,
                level: 1,
            },
            mind,
            Casting::new(1, 0, Entity::PLACEHOLDER, Vec3::ZERO),
            ScriptClip::casting(10, 0.5, 1.0),
            ClipActs,
            Walk::to(Vec3::X, None, 1.0),
        ))
        .id();
    stun(&mut world.commands(), caster, 3.0).insert(ScriptClip::fall(arts::HIT_CLIP));
    world.flush();
    let held = world.entity(caster);
    assert!(!held.contains::<Casting>() && !held.contains::<ClipActs>());
    assert!(!held.contains::<Walk>());
    assert!(held.get::<crate::ai::Mind>().unwrap().held());
    // What the hold gives after its stop stays.
    assert_eq!(
        held.get::<ScriptClip>().map(ScriptClip::slot),
        Some(arts::HIT_CLIP)
    );
}

#[test]
fn a_knocks_stop_ends_a_creatures_cast_and_walk_but_spares_an_idle_one_and_one_near_death() {
    // docs/re/arts.md, "The kicks" (#5370): the event 3's stop `0x54E6D0(0, 1)`.
    use crate::creature_casts::Casting;
    use crate::npcs::{ClipActs, ScriptClip, Walk};
    let mut world = World::new();
    let health = |current| Health {
        current,
        most: 50,
        level: 1,
    };
    let cast = || Casting::new(1, 0, Entity::PLACEHOLDER, Vec3::ZERO);
    let caster = world
        .spawn((
            health(50),
            cast(),
            ScriptClip::casting(10, 0.5, 1.0),
            ClipActs,
            Walk::to(Vec3::X, None, 1.0),
        ))
        .id();
    stop(world.entity_mut(caster));
    let caster = world.entity(caster);
    assert!(!caster.contains::<Casting>() && !caster.contains::<ScriptClip>());
    assert!(!caster.contains::<ClipActs>() && !caster.contains::<Walk>());
    // An idle one keeps its fidget; one of a health of 1 its cast.
    let idle = world.spawn((health(50), ScriptClip::fidget(1))).id();
    stop(world.entity_mut(idle));
    assert!(world.entity(idle).contains::<ScriptClip>());
    let dying = world
        .spawn((health(1), cast(), ScriptClip::casting(10, 0.5, 1.0)))
        .id();
    stop(world.entity_mut(dying));
    assert!(world.entity(dying).contains::<Casting>());
    assert!(world.entity(dying).contains::<ScriptClip>());
    // A knocker's own clip, given after the stop, plays.
    let thrown = world
        .spawn((health(50), cast(), ScriptClip::casting(10, 0.5, 1.0)))
        .id();
    world
        .commands()
        .entity(thrown)
        .queue(stop)
        .insert(ScriptClip::fall(arts::HIT_CLIP));
    world.flush();
    assert!(!world.entity(thrown).contains::<Casting>());
    assert_eq!(
        world.get::<ScriptClip>(thrown).map(ScriptClip::slot),
        Some(arts::HIT_CLIP)
    );
}

#[test]
fn the_flamers_flames_burn_and_end_at_its_runs_alone() {
    // docs/re/arts.md, "The Dwarf's", 1085: at every run while what is left of its clip lies
    // below 0.65 its line burns, and below 0.2 it ends; its runs come at the world's ticks alone
    // ("At the world's ticks"), so that a frame between them does neither.
    use super::guns::Flames;
    for (left, runs, flames) in [
        (0.7, true, Flames::Wait),
        (0.5, true, Flames::Burn),
        (0.5, false, Flames::Wait),
        (0.1, true, Flames::End),
        (0.1, false, Flames::Wait),
    ] {
        assert_eq!(Flames::at(left, runs), flames, "{left} left, runs {runs}");
    }
}

#[test]
fn the_cannons_shot_passes_a_cell_that_arrows_fly_over_and_stops_at_a_wall() {
    // docs/re/arts.md, "The Dwarf's": the shot steps to the first cell that `0x636A60` refuses,
    // passing those of the ground byte's low nibble 2 (fences, low walls, water); a wall's (1)
    // stops it.
    use opensacred_rules::arts::{CANNON_STEP, CANNON_STEPS};
    let from = crate::iso::ground(0.5, 0.5).xz();
    let mut grounds = [0x40; 11];
    grounds[5] = 0x42;
    let open = crate::terrain::Heights::row(&grounds);
    let all = CANNON_STEP * f32::from(u8::try_from(CANNON_STEPS).unwrap());
    let reach = |heights: &crate::terrain::Heights| {
        opensacred_rules::arts::cannon_reach(
            opensacred_rules::minds::Spot::new(from.x, from.y),
            opensacred_rules::minds::Spot::new(1.0, 0.0),
            |at| heights.passes(crate::paths::cell_of(at.x, at.y), None),
        )
    };
    assert_eq!(reach(&open), all);
    // Its 13th step of 40 from the cell's middle is the first on the wall's cell 10.
    grounds[10] = 0x41;
    let walled = crate::terrain::Heights::row(&grounds);
    assert_eq!(reach(&walled), 12.0 * CANNON_STEP);
}

#[test]
fn a_landing_of_1091_takes_off_a_forms_turn_and_fierceness_but_leaves_its_resistance() {
    // docs/re/arts.md, "The Daemon's": 1091's landing takes off every effect keyed by 1094 and by
    // `0x4321` (`0x5888F0`), the forms' 53, 1097's 3 and 1, and their 60 among them; each
    // form's resistance is keyed by the form, and stays.
    let record = |id| opensacred_data::tables::WeaponArt {
        id,
        name: 0,
        description: 0,
        short_description: 0,
        icon: String::new(),
        sprites: [0; 3],
        value_3c: 0,
        regeneration: [4.0, 0.5],
        distance: 0,
        launch: 2,
        factor: [44.0, 1.0],
        value_58: [10.0, 20.0],
        value_60: [15, 5],
        value_68: [15, 871],
        classes: 0x80_0000,
        flags: 0,
    };
    for (form, resistance) in [(1097, 7), (1098, 8), (1099, 10), (1100, 9)] {
        let boon = arts::form(&record(form), 3).unwrap();
        let mut effects = crate::effects::Effects::default();
        for (effect, seconds) in boon.effects {
            effects.add(effect, seconds);
        }
        effects.take_off(&[1094, arts::DAEMON_FORM]);
        let left: Vec<(u32, u32)> = effects
            .timed()
            .iter()
            .filter(|timed| timed.left > 0.0)
            .map(|timed| (timed.effect.id, timed.effect.art))
            .collect();
        assert_eq!(left, [(resistance, u32::from(form))], "{form}");
    }
}

#[test]
fn a_spells_lock_reads_its_targets_effects_but_of_the_launch_types_0_and_5() {
    // docs/re/arts.md, "The spells' lock and their objects' tables": the test refuses a spell
    // while its target holds an effect keyed by it, its caster for the launch types 0 and 5 or
    // without a creature for its target (`0x51DA76`); a weapon art's lock is its maker's.
    let keyed = |art| {
        let mut effects = crate::effects::Effects::default();
        effects.add(
            opensacred_rules::fight::Effect {
                art,
                ..opensacred_rules::fight::Effect::new(0x22, 1.0)
            },
            10.0,
        );
        effects
    };
    let (locked, free, art_locked) = (keyed(25), crate::effects::Effects::default(), keyed(1044));
    let refused = |art: u16, launch, own, target| {
        lock_holder((art, Some(launch)), Some(own), target)
            .is_some_and(|effects| effects.holds_any(arts::refused_while(art)))
    };
    assert!(refused(25, 1, &free, Some(Some(&locked))));
    assert!(!refused(25, 1, &locked, Some(Some(&free))));
    assert!(!refused(25, 2, &locked, Some(None)));
    assert!(refused(25, 5, &locked, Some(Some(&free))));
    assert!(refused(25, 0, &locked, Some(Some(&free))));
    assert!(refused(25, 1, &locked, None));
    assert!(refused(1044, 1, &art_locked, Some(Some(&free))));
}

#[test]
fn under_a_combo_the_dwarfs_sweep_and_a_short_cast_play_on_to_the_runners_test() {
    // docs/re/arts.md, "A hero's combos", "The spells' cast" (#5468).
    let target = Entity::PLACEHOLDER;
    let acted = Playing {
        struck: 1,
        ..Playing::stand_in(target)
    };
    // The Dwarf's 1084 at its act under a combo plays on, its own clip in play: the runner gives
    // no step with half its clip left, and one below 0.3 left.
    let mut sweep = Playing {
        style: Style::Sweep,
        ..acted.clone()
    };
    strikes::sweep_ends(&mut sweep, arts::SWEEP, true);
    assert_eq!(sweep.stance, None);
    let due = |left: f32, playing: &Playing| {
        opensacred_rules::combos::next_step_due(
            true,
            left,
            arts::SWEEP,
            playing.stance.is_some(),
            None,
        )
    };
    assert!(!due(0.5, &sweep));
    assert!(due(0.29, &sweep));
    // Once the combo has gone, and without one at its act, it ends at the next tick.
    strikes::sweep_ends(&mut sweep, arts::SWEEP, false);
    assert_eq!(sweep.stance, Some(1));
    let mut alone = Playing {
        style: Style::Sweep,
        ..acted.clone()
    };
    strikes::sweep_ends(&mut alone, arts::SWEEP, false);
    assert_eq!(alone.stance, Some(1));
    // A stance that its clip's end started is kept, and before its act it ends not.
    let mut late = Playing {
        stance: Some(0),
        ..acted.clone()
    };
    strikes::sweep_ends(&mut late, arts::SWEEP, false);
    assert_eq!(late.stance, Some(0));
    let mut early = Playing::stand_in(target);
    strikes::sweep_ends(&mut early, arts::SWEEP, false);
    assert_eq!(early.stance, None);

    // A cast of a clip of 0.8 s that acted, with 0.29 s of it left: alone it ends; under a combo
    // it plays on, the runner giving no step until less than 0.3 of its clip is left, 0.24 s.
    let cast = Playing {
        style: Style::Cast(154),
        seconds: 0.8,
        ..acted
    };
    assert!(magic::cast_ends(&cast, 0.29, false, false));
    assert!(!magic::cast_ends(&cast, 0.29, false, true));
    let step = |left: f32| {
        opensacred_rules::combos::next_step_due(true, left / 0.8, 154, false, Some(left))
    };
    assert!(!step(0.29));
    assert!(step(0.23));
    // Its clip done, it ends under a combo too; before its act it ends not.
    assert!(magic::cast_ends(&cast, 0.0, true, true));
    let unacted = Playing { struck: 0, ..cast };
    assert!(!magic::cast_ends(&unacted, 0.1, false, false));
}

#[test]
fn ctrl_makes_the_wood_elfs_bow_rundum_on_bare_ground_and_without_it_nothing() {
    // docs/re/arts.md, "An art in a strike": Ctrl skips the launch test of a class's bow art
    // with a bow in hand, so that it is made at the point clicked.
    use bevy::camera::CameraProjection;
    let rundum = WeaponArt {
        id: 1061,
        name: 0,
        description: 0,
        short_description: 0,
        icon: String::new(),
        sprites: [0; 3],
        value_3c: 0,
        regeneration: [15.0, 1.0],
        distance: 130,
        launch: 1,
        factor: [1.0, 0.0],
        value_58: [0.0, 0.0],
        value_60: [0, 0],
        value_68: [0, 0],
        classes: 0,
        flags: 0,
    };
    let entry = opensacred_data::heroes::HeroArt {
        table: 2,
        id: 1061,
        level: 1,
        bonus: 0,
        flags: 0,
        time: 15.0,
        factor: 1.0,
        remaining: 0.0,
    };
    let mut arts = HeroArts::new_game(
        &crate::tables::Tables::new(std::path::Path::new("no assets")),
        5,
        &[entry],
        Vec::new(),
        None,
    );
    arts.tables = std::sync::Arc::new(opensacred_data::tables::Arts {
        spells: Vec::new(),
        weapon_arts: vec![rundum],
    });
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(crate::hud::Pointer(Some(Vec2::new(400.0, 300.0))))
        .insert_resource(crate::under_cursor::UnderCursor(None))
        .insert_resource(Selected(Some(1061)))
        .insert_resource(arts)
        .add_message::<crate::trample::Start>()
        .add_systems(Update, aim);
    let world = app.world_mut();
    let mut projection = OrthographicProjection {
        far: 5_000.0,
        ..OrthographicProjection::default_3d()
    };
    projection.update(800.0, 600.0);
    let mut camera = Camera::default();
    camera.computed.clip_from_view = projection.get_clip_from_view();
    camera.computed.target_info = Some(bevy::camera::RenderTargetInfo {
        physical_size: UVec2::new(800, 600),
        scale_factor: 1.0,
    });
    // The cursor over the ground at 100,0,0.
    world.spawn((
        camera,
        GlobalTransform::from(
            Transform::from_xyz(100.0, 1_000.0, 0.0)
                .looking_at(Vec3::new(100.0, 0.0, 0.0), Vec3::Z),
        ),
    ));
    let bow = crate::fight::Holding(opensacred_rules::fight::Holds {
        ranged: true,
        class: 7,
        ..default()
    });
    let hero = world
        .spawn((
            Transform::default(),
            GlobalTransform::default(),
            Body::standing(),
            bow,
        ))
        .id();
    let press = |app: &mut App, ctrl: bool| {
        let world = app.world_mut();
        world.entity_mut(hero).remove::<Making>();
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        if ctrl {
            keys.press(KeyCode::ControlLeft);
        }
        let mut buttons = world.resource_mut::<ButtonInput<MouseButton>>();
        buttons.reset_all();
        buttons.press(MouseButton::Right);
        app.update();
        app.world()
            .get::<Making>(hero)
            .map(|making| (making.art, making.target, making.point))
    };
    // Without Ctrl, no creature under the cursor: nothing.
    assert_eq!(press(&mut app, false), None);
    // With Ctrl: made on the hero at the ground's point.
    let (art, target, point) = press(&mut app, true).unwrap();
    assert_eq!((art, target), (1061, hero));
    assert!(point.is_some_and(|point| point.distance(Vec3::new(100.0, 0.0, 0.0)) < 1.0));
    // A sword in hand: Ctrl skips nothing.
    app.world_mut()
        .entity_mut(hero)
        .insert(crate::fight::Holding(opensacred_rules::fight::Holds {
            weapon: true,
            class: 1,
            ..default()
        }));
    assert_eq!(press(&mut app, true), None);
}

/// A weapon art's record `id` of the factor `factor` and the values `value_58`, `value_60` and
/// `value_68`, for the styles' tests.
fn weapon_art(
    id: u16,
    factor: [f32; 2],
    value_58: [f32; 2],
    (value_60, value_68): ([i32; 2], [i32; 2]),
) -> WeaponArt {
    WeaponArt {
        id,
        name: 0,
        description: 0,
        short_description: 0,
        icon: String::new(),
        sprites: [0; 3],
        value_3c: 0,
        regeneration: [15.0, 1.0],
        distance: 0,
        launch: 1,
        factor,
        value_58,
        value_60,
        value_68,
        classes: 0,
        flags: 0,
    }
}

/// The node at which the hero of a [`Stage`] plays its art's clip.
const STAGE_NODE: usize = 5;

/// The hero standing at the origin of a world of no ground, its art of a record in its list and
/// ready, its model's player playing the node [`STAGE_NODE`]: [`make`] carries out the art it is
/// given ([`Stage::play`]) frame by frame ([`Stage::run`]), as `styles::make` does in the game.
struct Stage {
    app: App,
    hero: Entity,
    player: Entity,
}

impl Stage {
    /// The hero of the creature type `kind`, its art of `record`.
    fn new(kind: u32, record: WeaponArt) -> Self {
        let entry = opensacred_data::heroes::HeroArt {
            table: 2,
            id: record.id,
            level: 1,
            bonus: 0,
            flags: 0,
            time: 15.0,
            factor: 1.0,
            remaining: 0.0,
        };
        let mut arts = HeroArts::new_game(
            &crate::tables::Tables::new(std::path::Path::new("no assets")),
            kind,
            &[entry],
            Vec::new(),
            None,
        );
        arts.tables = std::sync::Arc::new(opensacred_data::tables::Arts {
            spells: Vec::new(),
            weapon_arts: vec![record],
        });
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<WorldTick>()
            .insert_resource(GameSpeed(1.0))
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<fight::Rules>()
            .init_resource::<Experience>()
            .insert_resource(Dice(Rng::of(1, 2, 3)))
            .init_resource::<Assets<AnimationClip>>()
            .init_resource::<Assets<AnimationGraph>>()
            .init_resource::<crate::motions::Factors>()
            .init_resource::<crate::crowd::Nearest>()
            .init_resource::<crate::crowd::Crowd>()
            .init_resource::<crate::terrain::Heights>()
            .insert_resource(arts)
            .add_message::<fight::Hit>()
            .add_message::<crate::sfx::Blow>()
            .add_message::<crate::voices::BattleCry>()
            .add_message::<crate::events::Made>()
            .add_message::<crate::bolts::Launch>()
            .add_message::<crate::spells::Acts>()
            .add_message::<crate::sfx::PlayAt>()
            .add_message::<crate::sfx::Gunfire>()
            .add_message::<Spark>()
            .add_message::<crate::poison_rings::Made>()
            .add_message::<crate::gun_fires::Impact>()
            .add_systems(Update, (make, leaps::jump_stuns).chain());
        let world = app.world_mut();
        let mut player = AnimationPlayer::default();
        let mut transitions = AnimationTransitions::new();
        transitions.play(
            &mut player,
            AnimationNodeIndex::new(STAGE_NODE),
            Duration::ZERO,
        );
        let player = world.spawn((player, transitions)).id();
        world.insert_resource(Clips::played_by(player));
        let hero = world.spawn((Transform::default(), Body::standing())).id();
        Self { app, hero, player }
    }

    /// A creature of the type 76 and the level 1 at `at`, its health `health`, hostile to the
    /// hero or turned peaceful.
    fn creature(&mut self, at: Vec3, hostile: bool, health: u32) -> Entity {
        let mut mind = Mind::new(Vec3::ZERO, 0, (true, false), None, [70.0, 180.0], (76, 8));
        mind.thinks.level = 1;
        mind.turned = !hostile;
        assert_eq!(mind.hostile(), hostile);
        let health = Health {
            current: health,
            most: 100,
            level: 1,
        };
        self.app
            .world_mut()
            .spawn((GlobalTransform::from_translation(at), mind, health))
            .id()
    }

    /// The hero makes its art as `playing` on its target, `playing`'s clip at the node
    /// [`STAGE_NODE`], the order's point `playing`'s point.
    fn play(&mut self, playing: Playing) {
        let art = self.app.world().resource::<HeroArts>().tables.weapon_arts[0].id;
        let making = Making {
            art,
            target: playing.target,
            point: Some(playing.point),
            level: None,
        };
        let playing = Playing {
            node: AnimationNodeIndex::new(STAGE_NODE),
            graph: self.app.world().resource::<Clips>().graph_id(),
            ..playing
        };
        self.app
            .world_mut()
            .entity_mut(self.hero)
            .insert((making, playing));
    }

    /// One frame with `done` of the art's clip played, at a tick of the world where `ticked`.
    fn run(&mut self, done: f32, ticked: bool) {
        let world = self.app.world_mut();
        let length = world.get::<Playing>(self.hero).map_or(1.0, |p| p.length);
        if let Some(mut player) = world.get_mut::<AnimationPlayer>(self.player)
            && let Some(active) = player.animation_mut(AnimationNodeIndex::new(STAGE_NODE))
        {
            active.seek_to(done * length);
        }
        world.resource_mut::<WorldTick>().seconds = ticked.then_some(0.1);
        self.app.update();
    }

    /// The messages of `M` written since the last call.
    fn drain<M: Message>(&mut self) -> Vec<M> {
        self.app
            .world_mut()
            .resource_mut::<Messages<M>>()
            .drain()
            .collect()
    }

    /// The targets of the strikes written since the last call.
    fn struck(&mut self) -> Vec<Entity> {
        self.drain::<fight::Hit>()
            .into_iter()
            .map(|hit| hit.target)
            .collect()
    }

    /// The art in play.
    fn playing(&self) -> Option<&Playing> {
        self.app.world().get::<Playing>(self.hero)
    }

    /// Whether its art's regeneration has started.
    fn regenerating(&self) -> bool {
        let arts = self.app.world().resource::<HeroArts>();
        !arts.arts.ready(arts.tables.weapon_arts[0].id)
    }
}

#[test]
fn the_roar_knocks_back_the_hostiles_about_its_friend_at_its_first_tick_past_its_clips_blend() {
    // docs/re/arts.md, "The Gladiator's", 1014, and "The wait for the clip's blend": at its first
    // run past its clip's blend each hostile creature nearer its centre than its radius, its
    // target where that is a friend, is knocked back and held; then its regeneration starts and
    // its clip plays on.
    let record = weapon_art(1014, [150.0, 10.0], [3.0, 0.35], ([52, 3], [0, 0]));
    let level = 5;
    let radius = to_f32(arts::roar_radius(&record, level));
    let mut stage = Stage::new(2, record.clone());
    let centre = Vec3::new(1_000.0, 0.0, 0.0);
    let friend = stage.creature(centre, false, 40);
    let hero = stage.hero;
    stage
        .app
        .world_mut()
        .entity_mut(friend)
        .insert(crate::followers::Follower::of(hero));
    let near = stage.creature(centre + Vec3::X * (radius - 10.0), true, 40);
    let beyond = stage.creature(centre + Vec3::X * (radius + 10.0), true, 40);
    let dead = stage.creature(centre + Vec3::Z * 10.0, true, 0);
    let peaceful = stage.creature(centre - Vec3::X * 10.0, false, 40);
    // Beside the hero, far from his friend.
    let by_him = stage.creature(Vec3::X * 10.0, true, 40);
    stage.play(Playing {
        style: Style::Roar,
        level,
        blend: 0.2,
        ..Playing::stand_in(friend)
    });
    // Its first tick in the blend, and a frame between the ticks past it: nothing.
    stage.run(0.1, true);
    stage.run(0.25, false);
    assert!(stage.drain::<Spark>().is_empty());
    assert!(!stage.regenerating());
    // The tick after it.
    stage.run(0.3, true);
    let sparked: Vec<Entity> = stage.drain::<Spark>().iter().map(|s| s.on).collect();
    assert_eq!(sparked, [near]);
    let world = stage.app.world();
    assert_eq!(
        world.get::<Knocked>(near),
        Some(&Knocked {
            by: stage.hero,
            origin: None,
            left: to_f32(arts::roar_knockback(&record, level)),
            held: arts::roar_hold(&record, level),
            throw: None,
            unheld: false,
        })
    );
    for other in [friend, beyond, dead, peaceful, by_him] {
        assert!(world.get::<Knocked>(other).is_none());
    }
    assert!(stage.regenerating());
    // Its act, its clip playing on; no later run roars again.
    assert_eq!(
        stage.playing().map(|p| (p.struck, p.acted)),
        Some((1, Some(0)))
    );
    stage.run(0.5, true);
    assert!(stage.drain::<Spark>().is_empty());
    assert!(stage.playing().is_some());
}

#[test]
fn an_attacke_whose_targets_id_names_nothing_ends_at_the_next_tick_by_its_makers_kind() {
    // docs/re/arts.md, "Which arts end at their act": the Gladiator's 1059 ends at the next tick
    // without calling the combos' runner (`lost == true`, `Cut`); the Daemon's 1092 ends at the
    // next tick outside a combo (`lost == false`, reaching the runner under a combo); the
    // Seraphim's 1071 strikes no more and plays on to its stance.
    for (kind, art, ends, cuts) in [
        (2, 1059, true, true),
        (9, 1092, true, false),
        (1, 1071, false, false),
    ] {
        let mut stage = Stage::new(
            kind,
            weapon_art(art, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2])),
        );
        let other = stage.creature(Vec3::X * 50.0, true, 40);
        stage
            .app
            .world_mut()
            .resource_mut::<crate::crowd::Nearest>()
            .hostiles = vec![other];
        let gone = stage.app.world_mut().spawn_empty().id();
        stage.play(Playing {
            points: vec![0.2, 0.6],
            ..Playing::stand_in(gone)
        });
        stage.app.world_mut().despawn(gone);
        stage.run(0.3, true);
        assert!(stage.struck().is_empty(), "{art}");
        let lost = stage.playing().map(|playing| playing.lost);
        assert_eq!(lost, Some(cuts), "{art}");
        stage.run(0.35, true);
        let world = stage.app.world();
        assert_eq!(world.get::<Playing>(stage.hero).is_none(), ends, "{art}");
        assert_eq!(world.get::<Cut>(stage.hero).is_some(), cuts, "{art}");
        // The others strike nothing at their later points either.
        stage.run(0.7, true);
        assert!(stage.struck().is_empty(), "{art}");
    }
}

#[test]
fn an_attacke_whose_target_lies_dead_strikes_the_nearest_of_the_heros_list() {
    // docs/re/arts.md, "Which arts end at their act": a target killed by an earlier strike still
    // names an object while its body lies, so that it is replaced by the first hostile of the
    // hero's list within its reach, as one alive beyond the reach is.
    let record = weapon_art(1059, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
    let mut stage = Stage::new(2, record);
    let body = stage.creature(Vec3::X * 40.0, true, 0);
    stage
        .app
        .world_mut()
        .entity_mut(body)
        .insert(Dies::default());
    let other = stage.creature(Vec3::X * 50.0, true, 40);
    stage
        .app
        .world_mut()
        .resource_mut::<crate::crowd::Nearest>()
        .hostiles = vec![other];
    stage.play(Playing {
        points: vec![0.2, 0.6],
        ..Playing::stand_in(body)
    });
    stage.run(0.3, true);
    assert_eq!(stage.struck(), [other]);
    assert_eq!(stage.playing().map(|playing| playing.lost), Some(false));
}

#[test]
fn every_attacke_turns_toward_its_replacement_target_and_1080_turns_at_each_hit_point() {
    // docs/re/arts.md, "An art in a strike" (#5920): all eight `Attacke` executors turn the maker
    // toward a replacement target, and the Dwarf's 1080 turns to its target (or order point) at
    // every hit point.
    let record = weapon_art(1059, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
    let mut stage = Stage::new(2, record);
    let body = stage.creature(Vec3::X * 40.0, true, 0);
    stage
        .app
        .world_mut()
        .entity_mut(body)
        .insert(Dies::default());
    let behind = stage.creature(Vec3::NEG_Z * 50.0, true, 40);
    stage
        .app
        .world_mut()
        .resource_mut::<crate::crowd::Nearest>()
        .hostiles = vec![behind];
    stage.play(Playing {
        points: vec![0.2, 0.6],
        ..Playing::stand_in(body)
    });
    stage.run(0.3, true);
    assert_eq!(stage.struck(), [behind]);
    let facing = stage
        .app
        .world()
        .get::<Transform>(stage.hero)
        .unwrap()
        .rotation;
    assert!(
        (facing * Vec3::X - hero::facing(Vec3::NEG_Z) * Vec3::X).length() < 1e-4,
        "{facing:?} vs {:?}",
        hero::facing(Vec3::NEG_Z)
    );

    // Dwarf 1080 melee: turns toward its existing target at each hit point.
    let dwarf_record = weapon_art(1080, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
    let mut dwarf = Stage::new(8, dwarf_record);
    let target = dwarf.creature(Vec3::NEG_X * 40.0, true, 40);
    dwarf.play(Playing {
        points: vec![0.2, 0.6],
        ..Playing::stand_in(target)
    });
    dwarf.run(0.3, true);
    assert_eq!(dwarf.struck(), [target]);
    let facing = dwarf
        .app
        .world()
        .get::<Transform>(dwarf.hero)
        .unwrap()
        .rotation;
    assert!(
        (facing * Vec3::X - hero::facing(Vec3::NEG_X) * Vec3::X).length() < 1e-4,
        "{facing:?} vs {:?}",
        hero::facing(Vec3::NEG_X)
    );

    // Dwarf 1080 with a gun: turns toward its target at each hit point, or toward the order's
    // point when the target is gone.
    let gun_record = weapon_art(1080, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
    let mut gunner = Stage::new(8, gun_record);
    let holding = opensacred_rules::fight::Holds {
        gun: true,
        ..Default::default()
    };
    gunner
        .app
        .world_mut()
        .entity_mut(gunner.hero)
        .insert(crate::fight::Holding(holding));
    let gone = Entity::PLACEHOLDER;
    gunner.play(Playing {
        point: Vec3::Z * 100.0,
        points: vec![0.2],
        ..Playing::stand_in(gone)
    });
    gunner.run(0.3, true);
    let facing = gunner
        .app
        .world()
        .get::<Transform>(gunner.hero)
        .unwrap()
        .rotation;
    assert!(
        (facing * Vec3::X - hero::facing(Vec3::Z) * Vec3::X).length() < 1e-4,
        "{facing:?} vs {:?}",
        hero::facing(Vec3::Z)
    );
}

#[test]
fn an_attacke_tests_its_target_at_every_post_blend_tick_before_its_last_strike() {
    // docs/re/arts.md, "An art in a strike" (#5480): in all eight executors the target check runs
    // on every post-blend tick while `+0x16C == 0`, before the next hit point is due, and stops as
    // soon as the last strike sets `+0x16C = 1`; the Dwarf's 1080 with a gun bypasses the search
    // (`0x514B8D`–`0x514BA7`).
    let mut stage = Stage::new(2, weapon_art(1059, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2])));
    let first = stage.creature(Vec3::X * 40.0, true, 0);
    stage
        .app
        .world_mut()
        .entity_mut(first)
        .insert(Dies::default());
    let second = stage.creature(Vec3::NEG_Z * 50.0, true, 40);
    stage
        .app
        .world_mut()
        .resource_mut::<crate::crowd::Nearest>()
        .hostiles = vec![second];
    stage.play(Playing {
        points: vec![0.2, 0.7],
        ..Playing::stand_in(first)
    });
    // Before hit point 0 (0.1 < 0.2): target is dead, so it switches and turns immediately without
    // striking or starting regeneration.
    stage.run(0.1, true);
    assert!(stage.struck().is_empty());
    assert!(!stage.regenerating());
    assert_eq!(stage.playing().map(|p| p.target), Some(second));
    let facing = stage
        .app
        .world()
        .get::<Transform>(stage.hero)
        .unwrap()
        .rotation;
    assert!(
        (facing * Vec3::X - hero::facing(Vec3::NEG_Z) * Vec3::X).length() < 1e-4,
        "{facing:?}"
    );
    // Kill the replacement before hit point 0 with no other hostile: ends with standing clip on
    // this tick (0.15 < 0.2), with no strike and no regeneration started.
    stage
        .app
        .world_mut()
        .get_mut::<Health>(second)
        .unwrap()
        .current = 0;
    stage.run(0.15, true);
    assert!(stage.struck().is_empty());
    assert!(!stage.regenerating());
    assert!(
        stage
            .playing()
            .is_some_and(|p| p.stance.is_some() && p.acted.is_some())
    );

    // Target gone between hit points 0 and 1 ends the Gladiator's 1059 before hit point 1.
    let mut between = Stage::new(2, weapon_art(1059, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2])));
    let target = between.creature(Vec3::X * 40.0, true, 40);
    between.play(Playing {
        points: vec![0.2, 0.7],
        ..Playing::stand_in(target)
    });
    between.run(0.25, true);
    assert_eq!(between.struck(), [target]);
    between.app.world_mut().despawn(target);
    between.run(0.45, true);
    assert!(between.struck().is_empty());
    assert_eq!(
        between.playing().map(|p| (p.lost, p.stance)),
        Some((true, Some(1)))
    );

    // After the last strike sets `+0x16C`, losing the target does not cut or replace it.
    let mut after = Stage::new(2, weapon_art(1059, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2])));
    let target = after.creature(Vec3::X * 40.0, true, 40);
    after.play(Playing {
        points: vec![0.2],
        ..Playing::stand_in(target)
    });
    after.run(0.25, true);
    assert_eq!(after.struck(), [target]);
    after.app.world_mut().despawn(target);
    after.run(0.5, true);
    assert_eq!(
        after.playing().map(|p| (p.lost, p.stance)),
        Some((false, None))
    );

    // Dwarf 1080 with a gun skips the replacement search and standing-slot end before hit point 0.
    let mut gunner = Stage::new(8, weapon_art(1080, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2])));
    gunner
        .app
        .world_mut()
        .entity_mut(gunner.hero)
        .insert(crate::fight::Holding(opensacred_rules::fight::Holds {
            gun: true,
            ..Default::default()
        }));
    let dead = gunner.creature(Vec3::X * 40.0, true, 0);
    gunner
        .app
        .world_mut()
        .entity_mut(dead)
        .insert(Dies::default());
    gunner.play(Playing {
        points: vec![0.2],
        ..Playing::stand_in(dead)
    });
    gunner.run(0.1, true);
    assert_eq!(
        gunner.playing().map(|p| (p.stance, p.acted)),
        Some((None, None))
    );
    gunner.run(0.25, true);
    assert!(gunner.regenerating());
}

#[test]
fn a_rundum_strikes_about_its_bone_from_its_first_tick_past_its_clips_blend() {
    // docs/re/arts.md, "The wait for the clip's blend": the Seraphim's `Rundum` 1069, which tests
    // no part of its clip, strikes by its bones from its first run past the blend, at the world's
    // ticks ("A `Rundum`'s run").
    let mut stage = Stage::new(
        1,
        weapon_art(1069, [1.0, 0.0], [0.0; 2], ([100, 0], [0; 2])),
    );
    let hero = stage.hero;
    stage.app.world_mut().spawn((
        Name::new(HAND_BONE),
        GlobalTransform::IDENTITY,
        ChildOf(hero),
    ));
    let goblin = stage.creature(Vec3::X * 20.0, true, 40);
    stage.play(Playing {
        style: Style::Rundum,
        blend: 0.2,
        ..Playing::stand_in(goblin)
    });
    stage.run(0.1, true);
    stage.run(0.25, false);
    assert!(stage.struck().is_empty());
    assert!(!stage.regenerating());
    stage.run(0.3, true);
    assert_eq!(stage.struck(), [goblin]);
    assert!(stage.regenerating());

    // Both the Seraphim's whirl 1020 and her `Rundum` 1069 share `0x504F37`–`0x504F61`: neither
    // starts regeneration at `order` (first frame), and both start it on their first sub-state-1
    // tick past the blend even with no target struck (#5372).
    for (art, style) in [(1069, Style::Rundum), (1020, Style::Whirl)] {
        let mut stage = Stage::new(1, weapon_art(art, [1.0, 0.0], [0.0; 2], ([100, 0], [0; 2])));
        let world = stage.app.world_mut();
        let mut clip = AnimationClip::default();
        clip.set_duration(1.0);
        let clip = world.resource_mut::<Assets<AnimationClip>>().add(clip);
        world.resource_mut::<Clips>().arts.push(hero::ArtNode {
            style,
            node: Some(AnimationNodeIndex::new(STAGE_NODE)),
            clip: Some(clip),
            points: Vec::new(),
            rate: 1.0,
            fixed: true,
            cast: false,
            halved: false,
            blend: 0.2,
            stand_in: false,
        });
        let target = stage.creature(Vec3::X * 500.0, true, 40);
        stage.app.world_mut().entity_mut(stage.hero).insert(Making {
            art,
            target,
            point: None,
            level: None,
        });
        stage.run(0.0, true);
        assert!(
            stage.app.world().get::<Playing>(stage.hero).is_some(),
            "{art} ({style:?}) should start playing"
        );
        assert!(
            !stage.regenerating(),
            "{art} must not start regeneration on its first frame"
        );
        // Still blending on the next tick: still not regenerating.
        stage.run(0.1, true);
        assert!(
            !stage.regenerating(),
            "{art} must not start regeneration while blending"
        );
        // Past the clip's blend on the next world tick: regeneration starts.
        stage.run(0.3, true);
        assert!(
            stage.regenerating(),
            "{art} must start regeneration on its first sub-state-1 tick past the blend"
        );
    }
}

#[test]
fn the_dark_elfs_rundum_truncates_its_left_blades_radius() {
    // docs/re/arts.md, "A `Rundum`'s run" (#5362): the Dark Elf's 1065 truncates both passes'
    // radii (`0x5072A4`, `0x507757`), so a creature at `trunc(reach * percent)` from the left
    // blade is outside its radius while one a unit closer is struck.
    let record = weapon_art(1065, [1.0, 0.0], [0.0; 2], ([173, 0], [0; 2]));
    let reach = minds::reach(minds::SIZE, minds::SIZE);
    let exact = rundum_radius(&record, 1, reach);
    assert!(exact.fract() > 0.1, "expected fractional radius: {exact}");
    let truncated = exact.trunc();
    let run = |offset: f32| {
        let mut stage = Stage::new(4, record.clone());
        let hero = stage.hero;
        let holding = opensacred_rules::fight::Holds {
            class: 1,
            ..Default::default()
        };
        stage
            .app
            .world_mut()
            .entity_mut(hero)
            .insert(crate::fight::Holding(holding));
        // Put the right-hand blade far away so only the left-hand pass can reach the target.
        let right_item = stage
            .app
            .world_mut()
            .spawn((
                crate::npcs::Wielded::right(),
                crate::models::OrderedWith(hero),
            ))
            .id();
        stage.app.world_mut().spawn((
            Name::new(WEAPON_BONES[0]),
            GlobalTransform::from_translation(Vec3::X * 2_000.0),
            ChildOf(right_item),
        ));
        let left_item = stage
            .app
            .world_mut()
            .spawn((
                crate::npcs::Wielded::left(),
                crate::models::OrderedWith(hero),
            ))
            .id();
        stage.app.world_mut().spawn((
            Name::new(WEAPON_BONES[0]),
            GlobalTransform::IDENTITY,
            ChildOf(left_item),
        ));
        let goblin = stage.creature(Vec3::X * offset, true, 40);
        stage.play(Playing {
            style: Style::Rundum,
            blend: 0.0,
            ..Playing::stand_in(goblin)
        });
        stage.run(0.3, true);
        stage.struck().contains(&goblin)
    };
    assert!(!run(truncated));
    assert!(run(truncated - 1.0));
}

#[test]
fn a_walk_ordered_while_an_art_plays_takes_it_at_the_next_tick_and_is_lost_under_the_makers_bit() {
    // docs/re/arts.md, "A walk while an art plays": at the world's next tick the walk takes the
    // action from the art, before its act or after it, and ends it as a walk does (a running
    // combo ending with it); while the maker's `+0x200` bit `0x10` holds, the walk is dropped and
    // the art plays on.
    let mut stage = Stage::new(2, weapon_art(1059, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2])));
    let goblin = stage.creature(Vec3::X * 50.0, true, 40);
    stage.play(Playing {
        points: vec![0.9],
        ..Playing::stand_in(goblin)
    });
    let send = |stage: &mut Stage| {
        let mut body = stage.app.world_mut().get_mut::<Body>(stage.hero).unwrap();
        body.send(Vec3::new(300.0, 0.0, 300.0));
    };
    send(&mut stage);
    stage.run(0.1, false);
    assert!(stage.playing().is_some());
    stage.run(0.15, true);
    let world = stage.app.world();
    assert!(world.get::<Playing>(stage.hero).is_none());
    assert!(world.get::<Making>(stage.hero).is_none());
    assert!(world.get::<Cut>(stage.hero).is_some());
    assert!(world.get::<Body>(stage.hero).unwrap().ordered());

    // The backbreaker 1010 before its let-go holds the bit: the walk is lost.
    let mut stage = Stage::new(2, weapon_art(1010, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2])));
    let goblin = stage.creature(Vec3::X * 50.0, true, 40);
    stage.play(Playing {
        style: Style::Backbreaker,
        ..Playing::stand_in(goblin)
    });
    send(&mut stage);
    stage.run(0.1, true);
    let world = stage.app.world();
    assert!(world.get::<Playing>(stage.hero).is_some());
    assert!(!world.get::<Body>(stage.hero).unwrap().ordered());
}

#[test]
fn backbreaker_skips_stun_and_hold_without_neck_and_throws_a_dead_held_target() {
    // docs/re/arts.md, "The Gladiator's", 1010 (#5376): the hold (`0x502DF5`–`0x50317E`) is tried
    // before stunning (`0x5030E4`), so a target lacking `Bip01 Neck` is neither stunned nor taken
    // up while the clip plays alone; and at let-go (`0x5013F5`–`0x501769`) a held target that died
    // meanwhile (0 health or already `Dies` with `Stashed`) is still thrown.
    let record = || weapon_art(1010, [70.0, 6.0], [0.0, 1.0], ([0; 2], [0; 2]));
    let with_clip = |stage: &mut Stage| {
        let world = stage.app.world_mut();
        let mut clip = AnimationClip::default();
        clip.set_duration(1.0);
        let clip = world.resource_mut::<Assets<AnimationClip>>().add(clip);
        world.resource_mut::<Clips>().arts.push(hero::ArtNode {
            style: Style::Backbreaker,
            node: Some(AnimationNodeIndex::new(STAGE_NODE)),
            clip: Some(clip),
            points: Vec::new(),
            rate: 1.0,
            fixed: true,
            cast: false,
            halved: false,
            blend: 0.2,
            stand_in: false,
        });
    };

    // Without `Bip01 Neck` on the target: clip plays, neither stunned nor taken up.
    let mut stage = Stage::new(2, record());
    with_clip(&mut stage);
    let hero = stage.hero;
    let goblin = stage.creature(Vec3::X * 50.0, true, 40);
    stage.app.world_mut().spawn((
        Name::new("Bip01 R Hand"),
        GlobalTransform::IDENTITY,
        ChildOf(hero),
    ));
    stage.app.world_mut().entity_mut(hero).insert(Making {
        art: 1010,
        target: goblin,
        point: None,
        level: None,
    });
    stage.run(0.0, true);
    let world = stage.app.world();
    assert!(world.get::<Playing>(hero).is_some());
    assert!(!world.get::<Mind>(goblin).unwrap().held());
    assert!(world.get::<crate::backbreaker::TakenUp>(goblin).is_none());

    // With `Bip01 Neck` on the target and `Bip01 R Hand` on the hero: stunned and taken up, and
    // thrown at let-go even if it dies (`Dies` + `Stashed`, `InTheWay` removed) while held.
    let mut stage = Stage::new(2, record());
    with_clip(&mut stage);
    let hero = stage.hero;
    let goblin = stage.creature(Vec3::X * 50.0, true, 40);
    stage.app.world_mut().spawn((
        Name::new("Bip01 R Hand"),
        GlobalTransform::IDENTITY,
        ChildOf(hero),
    ));
    stage
        .app
        .world_mut()
        .spawn((Name::new(NECK), GlobalTransform::IDENTITY, ChildOf(goblin)));
    stage.app.world_mut().entity_mut(hero).insert(Making {
        art: 1010,
        target: goblin,
        point: None,
        level: None,
    });
    stage.run(0.0, true);
    let world = stage.app.world();
    assert!(world.get::<Mind>(goblin).unwrap().held());
    assert!(world.get::<crate::backbreaker::TakenUp>(goblin).is_some());

    // Target dies while held: `Mind` and `InTheWay` move into `Stashed`, `Dies` added.
    let world = stage.app.world_mut();
    let mind = world.entity_mut(goblin).take::<Mind>().unwrap();
    world.entity_mut(goblin).remove::<crate::crowd::InTheWay>();
    world.entity_mut(goblin).insert((
        Dies::default(),
        crate::npcs::Stashed {
            mind,
            way: crate::crowd::InTheWay::of(0, 0, None),
            lain: 0.0,
        },
    ));
    stage.run(0.55, true);
    let world = stage.app.world();
    assert!(world.get::<crate::backbreaker::TakenUp>(goblin).is_none());
    assert!(world.get::<crate::backbreaker::Flung>(goblin).is_some());
    assert_eq!(stage.struck(), [goblin]);
}

#[test]
fn the_seraphims_jump_flies_short_of_its_target_and_strikes_it_as_it_lands() {
    // docs/re/arts.md, "The Seraphim's", 1017: once `left` is below the first of her points she
    // flies to her target's place brought nearer by half the two's reach, a twelfth of the way
    // high, her regeneration starting; below the second she lands and strikes her target where
    // it lives and is hostile.
    let mut stage = Stage::new(1, weapon_art(1017, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2])));
    let at = Vec3::X * 300.0;
    let goblin = stage.creature(at, true, 40);
    stage.play(Playing {
        style: Style::Jump,
        ..Playing::stand_in(goblin)
    });
    let [flies, lands] = arts::jump_points(1);
    stage.run(0.95 - flies, true);
    assert!(stage.app.world().get::<Leap>(stage.hero).is_none());
    stage.run(1.05 - flies, true);
    let mind = stage.app.world().get::<Mind>(goblin).unwrap().clone();
    let reach = minds::reach(minds::SIZE, mind.size());
    let [x, z] = arts::jump_landing([0.0, 0.0], [at.x, at.z], Some(reach));
    assert_eq!(
        stage.app.world().get::<Leap>(stage.hero),
        Some(&Leap {
            from: Vec3::ZERO,
            to: Vec3::new(x, 0.0, z),
            time: arts::JUMP_FLIGHT,
            flown: 0.0,
            peak: arts::jump_height(at.x, 0.5),
            stops: arts::flight_stops(1),
        })
    );
    assert!(stage.regenerating());
    assert!(stage.struck().is_empty());
    stage.run(0.95 - lands, true);
    assert!(stage.struck().is_empty());
    stage.run(1.05 - lands, true);
    assert_eq!(stage.struck(), [goblin]);
    // Its clip plays on to its end, the landing its act.
    assert_eq!(
        stage.playing().map(|p| (p.struck, p.acted)),
        Some((2, Some(0)))
    );
}

#[test]
fn the_gladiators_jump_strikes_the_hostiles_of_his_list_within_its_radius_as_he_lands() {
    // docs/re/arts.md, "The Gladiator's", 1003: landing below 0.6 of his clip left, each creature
    // of the hero's list within `L·[+0x54] + [+0x50]` that he may strike is struck once
    // (docs/decisions/arts.md, "Gladiator's jump strikes each creature in reach once"), and
    // stunned by the kicks' roll for its level and 3 seconds.
    let record = weapon_art(1003, [190.0, 10.0], [1.8, 0.2], ([0; 2], [0; 2]));
    let level = 5;
    let (radius, _) = arts::jump_quake(&record, level);
    let mut stage = Stage::new(2, record);
    let target = stage.creature(Vec3::X * 300.0, true, 40);
    let near = stage.creature(Vec3::Z * (radius - 10.0), true, 40);
    let beyond = stage.creature(Vec3::Z * (radius + 10.0), true, 40);
    let peaceful = stage.creature(Vec3::X * 10.0, false, 40);
    let dead = stage.creature(Vec3::X * 20.0, true, 0);
    let unlisted = stage.creature(Vec3::X * 30.0, true, 40);
    stage
        .app
        .world_mut()
        .resource_mut::<crate::crowd::Nearest>()
        .hostiles = vec![peaceful, dead, near, beyond, target];
    stage.play(Playing {
        style: Style::Jump,
        level,
        ..Playing::stand_in(target)
    });
    let [flies, lands] = arts::jump_points(2);
    stage.run(1.05 - flies, true);
    assert!(stage.app.world().get::<Leap>(stage.hero).is_some());
    assert!(stage.struck().is_empty());
    assert!(!stage.regenerating());
    stage.run(1.05 - lands, true);
    assert_eq!(stage.struck(), [near]);
    assert!(stage.regenerating());
    let world = stage.app.world();
    let held = |creature| world.get::<Mind>(creature).is_some_and(|mind| mind.held());
    assert!(held(near));
    for other in [target, beyond, peaceful, dead, unlisted] {
        assert!(!held(other));
    }
}

#[test]
fn the_daemons_charge_flies_once_its_clip_has_blended_in_and_landed_strikes_and_blasts() {
    // docs/re/arts.md, "The Daemon's", 1091: at her first run once the blend has run she flies
    // to her target's place brought nearer by half the two's reach; landed, every effect keyed by
    // 1094 and by `0x4321` is taken off her, her regeneration starts, she strikes her target
    // within the two's reach and makes her blast about her.
    let record = weapon_art(1091, [1.35, 0.15], [150.0, 2.0], ([400, 20], [0; 2]));
    let mut stage = Stage::new(9, record);
    let at = Vec3::X * 300.0;
    let goblin = stage.creature(at, true, 40);
    let mut effects = crate::effects::Effects::default();
    for art in [1094, arts::DAEMON_FORM, 1015] {
        effects.add(
            opensacred_rules::fight::Effect {
                art,
                ..opensacred_rules::fight::Effect::new(1, 0.5)
            },
            30.0,
        );
    }
    stage.app.world_mut().entity_mut(stage.hero).insert(effects);
    stage.play(Playing {
        style: Style::Charge,
        blend: 0.2,
        ..Playing::stand_in(goblin)
    });
    // In the blend, and past it between the ticks: no flight.
    stage.run(0.1, true);
    stage.run(0.25, false);
    assert!(stage.app.world().get::<Leap>(stage.hero).is_none());
    stage.run(0.3, true);
    let mind = stage.app.world().get::<Mind>(goblin).unwrap().clone();
    let reach = minds::reach(minds::SIZE, mind.size());
    let [x, z] = arts::jump_landing([0.0, 0.0], [at.x, at.z], Some(reach));
    let (time, peak) = arts::charge_flight(at.x);
    let to = Vec3::new(x, 0.0, z);
    assert_eq!(
        stage.app.world().get::<Leap>(stage.hero),
        Some(&Leap {
            from: Vec3::ZERO,
            to,
            time,
            flown: 0.0,
            peak,
            stops: arts::flight_stops(9),
        })
    );
    // In her flight nothing more; landed where it brought her, the next tick.
    stage.run(0.35, true);
    assert!(stage.struck().is_empty() && !stage.regenerating());
    let world = stage.app.world_mut();
    world.entity_mut(stage.hero).remove::<Leap>();
    world.get_mut::<Transform>(stage.hero).unwrap().translation = to;
    stage.run(0.4, true);
    assert_eq!(stage.struck(), [goblin]);
    assert!(stage.regenerating());
    let world = stage.app.world_mut();
    let keys: Vec<u32> = world
        .get::<crate::effects::Effects>(stage.hero)
        .unwrap()
        .timed()
        .iter()
        .map(|timed| timed.effect.art)
        .collect();
    assert_eq!(keys, [1015]);
    let mut blasts = world.query::<&crate::blast::Blasting>();
    assert_eq!(blasts.iter(world).count(), 1);
}

#[test]
fn the_daemons_charge_lands_into_her_fight_stance_once_away_from_a_fight() {
    // docs/re/arts.md, "Which arts end at their act" (#5361): landed with no hostile near, 1091
    // still plays her fight stance (slot 14) once at blend 0.5 rather than looping idle.
    let record = weapon_art(1091, [1.35, 0.15], [150.0, 2.0], ([400, 20], [0; 2]));
    let mut stage = Stage::new(9, record);
    let mut clip = AnimationClip::default();
    clip.set_duration(1.2);
    let stance_clip = stage
        .app
        .world_mut()
        .resource_mut::<Assets<AnimationClip>>()
        .add(clip);
    let stance_node = AnimationNodeIndex::new(14);
    let player = stage.player;
    stage
        .app
        .world_mut()
        .insert_resource(Clips::played_by(player).with_stance(stance_node, stance_clip));
    // No hostiles near: `Nearest` is empty.
    stage.play(Playing {
        style: Style::Charge,
        point: Vec3::X * 200.0,
        struck: 1,
        blend: 0.0,
        ..Playing::stand_in(Entity::PLACEHOLDER)
    });
    stage.run(0.4, true);
    let playing = stage
        .playing()
        .expect("1091 plays through her fight stance");
    assert_eq!(playing.node, stance_node);
    assert_eq!(playing.struck, 2);
    assert_eq!(playing.acted, Some(0));
    assert!((playing.length - 1.2).abs() < 1e-4);
    let player_ref = stage
        .app
        .world()
        .get::<AnimationPlayer>(stage.player)
        .unwrap();
    let active = player_ref
        .animation(stance_node)
        .expect("fight stance playing");
    assert_eq!(
        active.repeat_mode(),
        bevy::animation::RepeatAnimation::Never
    );
    let transitions = stage
        .app
        .world()
        .get::<AnimationTransitions>(stage.player)
        .unwrap();
    assert_eq!(transitions.get_main_animation(), Some(stance_node));
}

#[test]
fn the_daemons_ring_of_poison_burns_the_hostiles_within_its_reach_once_at_her_acts_part() {
    // docs/re/arts.md, "The Daemon's", 1101: once `left` is below her act's part
    // ([`arts::DAEMON_ACTS`]), each hostile creature alive within item 1008's `items.pak +0x14`
    // reach and its size takes her burn of the ring's poison for its seconds; once.
    let ring_data = |size_word: u32| {
        crate::game::Data(std::sync::Arc::new(crate::sectors::Shared {
            assets: std::path::PathBuf::from("no assets"),
            world: opensacred_data::world::World {
                sectors: Vec::new(),
                sheets: Vec::new(),
                atlases: Vec::new(),
                assembled_from: Vec::new(),
            },
            sprites: opensacred_data::world::Sprites {
                sprites: Vec::new(),
            },
            tables: crate::tables::Tables::with_items(vec![opensacred_data::tables::Item {
                slot: arts::RING_ITEM,
                kind: 2,
                class: 0,
                subclass: 0,
                name: "FX_RINGOFPOISON".into(),
                texture: 0,
                sprite: 0,
                byte_03: 0,
                words_08: [0; 2],
                words_14: [size_word, 0, 0, 0, 0, 0, 0, 0],
                bytes_34: [0; 3],
                byte_57: 0,
                words_58: [0; 10],
            }]),
            shadows: None,
        }))
    };
    let record = weapon_art(1101, [10.0, 10.0], [0.0; 2], ([3, 0], [1, 0]));
    let level = 2;
    let cell_centre = crate::paths::centre(crate::paths::cell_of(0.0, 0.0));
    let centre = Vec3::new(cell_centre.x, 0.0, cell_centre.y);
    let mut stage = Stage::new(9, record.clone());
    stage
        .app
        .add_systems(Update, crate::burns::ring_burns.after(make));
    stage.app.insert_resource(ring_data(350));
    let reach = 350.0 + crate::arrows::size(0);
    let near = stage.creature(centre + Vec3::X * (reach - 10.0), true, 40);
    // Beyond its reach, peaceful, dead, or on another floor: none burns (#5391).
    stage.creature(centre + Vec3::Z * (reach + 10.0), true, 40);
    stage.creature(centre + Vec3::X * 100.0, false, 40);
    stage.creature(centre + Vec3::Z * 100.0, true, 0);
    let other_floor = stage.creature(centre + Vec3::X * 100.0, true, 40);
    stage
        .app
        .world_mut()
        .entity_mut(other_floor)
        .insert(crate::crowd::InTheWay::of(0, 0, Some((0, 0, 1))));
    stage.play(Playing {
        style: Style::Ring,
        level,
        ..Playing::stand_in(near)
    });
    let burns = |stage: &Stage| {
        stage
            .app
            .world()
            .get::<crate::burns::Burns>(stage.hero)
            .map(|burns| {
                burns
                    .burning()
                    .iter()
                    .map(|(on, burn)| (*on, burn.damage, burn.kind, burn.left))
                    .collect::<Vec<_>>()
            })
    };
    stage.run(0.95 - arts::DAEMON_ACTS, true);
    assert_eq!(burns(&stage), None);
    stage.run(1.05 - arts::DAEMON_ACTS, true);
    let seconds = to_f32(arts::daemon_ratio(&record, level));
    let poison = arts::ring_poison(&record, level, 1.0);
    assert_eq!(burns(&stage), Some(vec![(near, poison, 3, seconds)]));
    let rings = stage.drain::<crate::poison_rings::Made>();
    assert_eq!(rings.len(), 1);
    assert_eq!(rings[0].at, centre, "1008 spawns at cast cell's centre");
    assert!(stage.regenerating());
    // Once.
    stage.run(0.9, true);
    assert!(stage.drain::<crate::poison_rings::Made>().is_empty());

    // Custom item 1008 size (420) in `tables/items.ron` expands the ring's reach (#6769).
    let mut modded = Stage::new(9, record.clone());
    modded
        .app
        .add_systems(Update, crate::burns::ring_burns.after(make));
    modded.app.insert_resource(ring_data(420));
    let modded_reach = 420.0 + crate::arrows::size(0);
    let reached = modded.creature(centre + Vec3::X * (modded_reach - 10.0), true, 40);
    modded.creature(centre + Vec3::Z * (modded_reach + 10.0), true, 40);
    modded.play(Playing {
        style: Style::Ring,
        level,
        ..Playing::stand_in(reached)
    });
    modded.run(1.05 - arts::DAEMON_ACTS, true);
    assert_eq!(burns(&modded), Some(vec![(reached, poison, 3, seconds)]));

    // Absent item 1008 falls back to `arrows::size(0)` (50.0) rather than hardcoded 350.0.
    let mut fallback = Stage::new(9, record);
    fallback
        .app
        .add_systems(Update, crate::burns::ring_burns.after(make));
    let beyond_fallback = fallback.creature(centre + Vec3::X * 200.0, true, 40);
    fallback.play(Playing {
        style: Style::Ring,
        level,
        ..Playing::stand_in(beyond_fallback)
    });
    fallback.run(1.05 - arts::DAEMON_ACTS, true);
    assert_eq!(burns(&fallback), None);
}

/// The right button's world ([`aim`]): the Gladiator at `here` with his `Attacke` 1059, of the
/// launch type 1, selected and in his list, the cursor at the middle of an 800 × 600 window over
/// the ground at `over`, of the ground `heights`: the app and the hero.
fn right_button(here: Vec3, over: Vec3, heights: crate::terrain::Heights) -> (App, Entity) {
    use bevy::camera::CameraProjection;
    let record = weapon_art(1059, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
    let entry = opensacred_data::heroes::HeroArt {
        table: 2,
        id: 1059,
        level: 1,
        bonus: 0,
        flags: 0,
        time: 15.0,
        factor: 1.0,
        remaining: 0.0,
    };
    let mut arts = HeroArts::new_game(
        &crate::tables::Tables::new(std::path::Path::new("no assets")),
        2,
        &[entry],
        Vec::new(),
        None,
    );
    arts.tables = std::sync::Arc::new(opensacred_data::tables::Arts {
        spells: Vec::new(),
        weapon_arts: vec![record],
    });
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(crate::hud::Pointer(Some(Vec2::new(400.0, 300.0))))
        .insert_resource(crate::under_cursor::UnderCursor(None))
        .insert_resource(Selected(Some(1059)))
        .insert_resource(arts)
        .insert_resource(heights)
        .add_message::<crate::trample::Start>()
        .add_systems(Update, aim);
    let world = app.world_mut();
    let mut projection = OrthographicProjection {
        far: 5_000.0,
        ..OrthographicProjection::default_3d()
    };
    projection.update(800.0, 600.0);
    let mut camera = Camera::default();
    camera.computed.clip_from_view = projection.get_clip_from_view();
    camera.computed.target_info = Some(bevy::camera::RenderTargetInfo {
        physical_size: UVec2::new(800, 600),
        scale_factor: 1.0,
    });
    world.spawn((
        camera,
        GlobalTransform::from(
            Transform::from_translation(over + Vec3::Y * 1_000.0).looking_at(over, Vec3::Z),
        ),
    ));
    let hero = world
        .spawn((
            Transform::from_translation(here),
            GlobalTransform::from_translation(here),
            Body::standing(),
        ))
        .id();
    (app, hero)
}

/// A hostile goblin of the level 1 at `at`, alive, on the level `level`, the creature under the
/// cursor of the world of [`right_button`].
fn goblin_under_cursor(app: &mut App, at: Vec3, level: crate::terrain::Level) -> Entity {
    let mut mind = Mind::new(Vec3::ZERO, 0, (true, false), None, [70.0, 180.0], (76, 8));
    mind.thinks.level = 1;
    let health = Health {
        current: 40,
        most: 100,
        level: 1,
    };
    let world = app.world_mut();
    let goblin = world
        .spawn((
            GlobalTransform::from_translation(at),
            mind,
            health,
            crate::crowd::InTheWay::of(0, 0, level),
        ))
        .id();
    world.resource_mut::<crate::under_cursor::UnderCursor>().0 = Some(goblin);
    goblin
}

/// What a press of the right button left the hero of [`right_button`]: his order to make an art,
/// whether he still attacks, where his order still to take sends him and whether he was stopped.
type Pressed = (Option<Making>, bool, (Option<Vec3>, bool));

/// A press of the right button in the world of [`right_button`], the hero's art ready where
/// `ready`, Ctrl held where `ctrl`, the hero attacking the creature of `before` and walking to its
/// place before it, else standing: what it left him ([`Pressed`]).
fn press_right(
    app: &mut App,
    hero: Entity,
    (ready, ctrl): (bool, bool),
    before: Option<(Entity, Vec3)>,
) -> Pressed {
    let world = app.world_mut();
    world.resource_mut::<HeroArts>().arts.entries[0].remaining = if ready { 0.0 } else { 5.0 };
    let mut body = Body::standing();
    let mut hero_now = world.entity_mut(hero);
    hero_now.remove::<(Making, crate::attack::Attack)>();
    if let Some((attacked, away)) = before {
        body.send(away);
        hero_now.insert(crate::attack::Attack::ordered(attacked));
    }
    hero_now.insert(body);
    let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    if ctrl {
        keys.press(KeyCode::ControlLeft);
    }
    let mut buttons = world.resource_mut::<ButtonInput<MouseButton>>();
    buttons.reset_all();
    buttons.press(MouseButton::Right);
    app.update();
    let hero = app.world().entity(hero);
    (
        hero.get::<Making>().copied(),
        hero.contains::<crate::attack::Attack>(),
        hero.get::<Body>()
            .map_or((None, false), Body::order_and_halt),
    )
}

/// Whether the art 1059 of the hero of [`right_button`] is ready.
fn attacke_ready(app: &App) -> bool {
    app.world().resource::<HeroArts>().arts.ready(1059)
}

/// The hero's facing after `seconds` of [`spin`]'s turns in eight frames, as it makes `art`.
fn spun(art: u16, seconds: f32) -> Vec3 {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    world.init_resource::<Time>();
    let target = world.spawn_empty().id();
    let making = Making {
        art,
        target,
        point: None,
        level: None,
    };
    let hero = world
        .spawn((
            Transform::default(),
            making,
            Playing::stand_in(target),
            Body::standing(),
        ))
        .id();
    for _ in 0..8 {
        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(seconds / 8.0));
        world.run_system_once(spin).expect("spin runs");
    }
    world.get::<Transform>(hero).expect("the hero").rotation * Vec3::X
}

/// Where the hero of [`art_in_play`] stands, on the open ground of its sector.
const HERE: Vec3 = Vec3::new(300.0, 0.0, 300.0);

/// A hostile goblin of the level 1 at `at`, whom the hero's arts take.
fn goblin_at(world: &mut World, at: Vec3) -> Entity {
    let mut mind = Mind::new(Vec3::ZERO, 1, (false, false), None, [70.0, 180.0], (76, 2));
    mind.side = 2;
    mind.level = 1;
    world
        .spawn((
            Transform::from_translation(at),
            GlobalTransform::from_translation(at),
            mind,
            Health {
                current: 50,
                most: 50,
                level: 1,
            },
        ))
        .id()
}

/// A weapon art's record of `id`: its factor `10 + 20·L`, its values from `+0x58` `12 + 3·L`.
fn plain_weapon_art(id: u16) -> WeaponArt {
    WeaponArt {
        id,
        name: 0,
        description: 0,
        short_description: 0,
        icon: String::new(),
        sprites: [0; 3],
        value_3c: 0,
        regeneration: [10.0, 1.0],
        distance: 100,
        launch: 1,
        factor: [10.0, 20.0],
        value_58: [12.0, 3.0],
        value_60: [0; 2],
        value_68: [0; 2],
        classes: 0,
        flags: 0,
    }
}

/// An app that runs the art `art` of the style `style` in play at `target`, its point 100 east
/// of [`HERE`], made by the hero of the kind `kind` by day at [`HERE`], of the level 10 and 100
/// of 200 health, the records `records` its tables', its clip of 1 s at the node 5 of the player
/// of [`Clips::played_by`]: the app, the hero and the player.
fn art_in_play(
    (art, style, kind): (u16, Style, u32),
    records: Vec<WeaponArt>,
    target: impl FnOnce(&mut World) -> Entity,
) -> (App, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<WorldTick>()
        .insert_resource(GameSpeed(1.0))
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<fight::Rules>()
        .init_resource::<Experience>()
        .insert_resource(Dice(Rng::of(1, 2, 3)))
        .init_resource::<Assets<AnimationClip>>()
        .init_resource::<Assets<AnimationGraph>>()
        .init_resource::<crate::motions::Factors>()
        .init_resource::<crate::crowd::Nearest>()
        .init_resource::<crate::crowd::Crowd>()
        .insert_resource(crate::terrain::Heights::row(&[]))
        .add_message::<fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<crate::voices::BattleCry>()
        .add_message::<crate::events::Made>()
        .add_message::<crate::bolts::Launch>()
        .add_message::<crate::spells::Acts>()
        .add_message::<crate::sfx::PlayAt>()
        .add_message::<crate::sfx::Gunfire>()
        .add_message::<Spark>()
        .add_message::<crate::poison_rings::Made>()
        .add_message::<crate::gun_fires::Impact>()
        .add_systems(Update, make);
    let world = app.world_mut();
    world.resource_mut::<Experience>().level = 10;
    world.insert_resource(HeroArts {
        kind,
        tables: std::sync::Arc::new(opensacred_data::tables::Arts {
            spells: Vec::new(),
            weapon_arts: records,
        }),
        ..default()
    });
    let node = AnimationNodeIndex::new(5);
    let mut animations = AnimationPlayer::default();
    animations.start(node);
    let player = world.spawn((animations, AnimationTransitions::new())).id();
    world.insert_resource(Clips::played_by(player));
    let target = target(world);
    let point = HERE + Vec3::X * 100.0;
    let hero = world
        .spawn((
            Transform::from_translation(HERE),
            Body::standing(),
            Making {
                art,
                target,
                point: Some(point),
                level: None,
            },
            Playing {
                style,
                node,
                point,
                ..Playing::stand_in(target)
            },
            Health {
                current: 100,
                most: 200,
                level: 10,
            },
        ))
        .id();
    (app, hero, player)
}

/// One frame of `app`, `share` of the clip of `player` played, a tick of the world's in it where
/// `ticked`.
fn played_at(app: &mut App, player: Entity, share: f32, ticked: bool) {
    let world = app.world_mut();
    world.resource_mut::<WorldTick>().seconds = ticked.then_some(0.1);
    if let Some(mut animations) = world.get_mut::<AnimationPlayer>(player)
        && let Some(clip) = animations.animation_mut(AnimationNodeIndex::new(5))
    {
        clip.seek_to(share);
    }
    app.update();
}

/// The timed effects of `bearer` in `app`: their ids, whole values, keys and seconds left.
fn timed_on(app: &App, bearer: Entity) -> Vec<(u32, i32, u32, f32)> {
    app.world()
        .get::<crate::effects::Effects>(bearer)
        .map(|effects| {
            effects
                .timed()
                .iter()
                .map(|timed| {
                    let effect = timed.effect;
                    (effect.id, effect.whole, effect.art, timed.left)
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn launch_type_2_and_4_clicks_walk_when_unready_stop_when_ready_and_refuse_cross_floor_friend() {
    // #7290 (`0x51D840`, `making/aiming.rs`):
    // - Launch type 4 (`WantsDead`, spell 49) & launch type 2 (`WantsFriend`, art 1015) go
    //   through `arts::click` instead of early-returning: unready + no Ctrl walks to cursor/target,
    //   unready + Ctrl does nothing, ready stops via `stand_refused` (clears existing `Attack`).
    // - Launch type 2 follower on another building floor is recognised as a friend and refused by
    //   `launch_refused` (stopping when ready, walking when unready).
    let setup = |art: u16, launch: u8| {
        let mut heights = crate::terrain::Heights::row(&[0x40; 32]);
        let _ = &mut heights;
        let here = crate::iso::ground(5.5, 5.5);
        let over = crate::iso::ground(8.5, 5.5);
        let (mut app, hero) = right_button(here, over, heights);
        let mut arts = app.world_mut().resource_mut::<HeroArts>();
        arts.arts.entries[0].art = art;
        if art < 1000 {
            arts.tables = std::sync::Arc::new(opensacred_data::tables::Arts {
                spells: vec![opensacred_data::tables::Spell {
                    id: art,
                    name: 0,
                    description: 0,
                    short_description: 0,
                    icon: String::new(),
                    sprites: [0; 3],
                    launch: u16::from(launch),
                    regeneration: [0; 2],
                    effects: [[0; 2]; 13],
                    values: [[0; 2]; 3],
                    caps: [0; 3],
                    element: 0,
                    classes: 0,
                    flags: 0,
                }],
                weapon_arts: Vec::new(),
            });
        } else {
            let mut rec = weapon_art(art, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
            rec.launch = launch;
            arts.tables = std::sync::Arc::new(opensacred_data::tables::Arts {
                spells: Vec::new(),
                weapon_arts: vec![rec],
            });
        }
        app.world_mut().resource_mut::<Selected>().0 = Some(art);
        (app, hero, over)
    };

    // 1. Launch type 4 (`WantsDead`) clicked on empty ground:
    let (mut app, hero, over) = setup(49, 4);
    let dummy_foe = app.world_mut().spawn_empty().id();
    // Unready without Ctrl: walks toward cursor ground point, cancels existing attack.
    let (made, attacking, (walk_order, _)) = press_right(
        &mut app,
        hero,
        (false, false),
        Some((dummy_foe, Vec3::ZERO)),
    );
    assert!(made.is_none() && !attacking && walk_order.is_some());
    assert!((walk_order.unwrap().xz() - over.xz()).length() < 1.0);
    // Unready with Ctrl: does nothing (keeps existing attack).
    let (made, attacking, _) =
        press_right(&mut app, hero, (false, true), Some((dummy_foe, Vec3::ZERO)));
    assert!(made.is_none() && attacking);
    // Ready: refused -> stops hero (clears existing attack and walk order; spells stop cleanly
    // without weapon-art halt).
    let (made, attacking, (walk_order, _)) =
        press_right(&mut app, hero, (true, false), Some((dummy_foe, Vec3::ZERO)));
    assert!(made.is_none() && !attacking && walk_order.is_none());

    // 2. Launch type 2 (`WantsFriend`) clicked on a hostile goblin (not a friend):
    let (mut app, hero, over) = setup(1015, 2);
    let foe = goblin_under_cursor(&mut app, over, None);
    // Unready without Ctrl: walks to the clicked creature.
    let (made, attacking, (walk_order, _)) =
        press_right(&mut app, hero, (false, false), Some((foe, Vec3::ZERO)));
    assert!(made.is_none() && !attacking && walk_order.is_some());
    // Ready: refused -> stops hero.
    let (made, attacking, (walk_order, halted)) =
        press_right(&mut app, hero, (true, false), Some((foe, Vec3::ZERO)));
    assert!(made.is_none() && !attacking && walk_order.is_none() && halted);

    // 3. Launch type 2 clicked on a follower standing on another floor (`Some((0, 0, 1))`):
    let (mut app, hero, over) = setup(1015, 2);
    let follower = app
        .world_mut()
        .spawn((
            GlobalTransform::from_translation(over),
            Mind::new(Vec3::ZERO, 0, (false, false), None, [70.0, 180.0], (76, 1)),
            Health {
                current: 40,
                most: 100,
                level: 1,
            },
            crate::followers::Follower::of(hero),
            crate::crowd::InTheWay::of(0, 0, Some((0, 0, 1))),
        ))
        .id();
    app.world_mut()
        .resource_mut::<crate::under_cursor::UnderCursor>()
        .0 = Some(follower);
    // Ready: refused across floor -> stops hero (no `Making`).
    let (made, attacking, (_, halted)) =
        press_right(&mut app, hero, (true, false), Some((follower, Vec3::ZERO)));
    assert!(made.is_none() && !attacking && halted);
    // Unready without Ctrl: walks toward the follower's place.
    let (made, attacking, (walk_order, _)) =
        press_right(&mut app, hero, (false, false), Some((follower, Vec3::ZERO)));
    assert!(made.is_none() && !attacking && walk_order.is_some());
}

#[test]
fn right_click_art_order_is_accepted_while_hero_is_pushed() {
    // #7424 (`0x531AF7`): right-click art orders are accepted during a knock-back slide
    // (`fight::Pushed`), never dropped by `making::aiming::aim`.
    let here = crate::iso::ground(5.5, 5.5);
    let over = crate::iso::ground(6.5, 5.5);
    let (mut app, hero) = right_button(here, over, crate::terrain::Heights::row(&[0x40; 32]));
    let foe = goblin_under_cursor(&mut app, over, None);
    app.world_mut().entity_mut(hero).insert(fight::Pushed {
        by: foe,
        left: 60.0,
    });
    let (made, attacking, _) = press_right(&mut app, hero, (true, false), None);
    assert!(!attacking);
    let making = made.expect("art order must be accepted while Pushed");
    assert_eq!((making.art, making.target), (1059, foe));
}

#[test]
fn ranged_weapon_bypasses_first_run_way_for_wood_elf_daemon_and_gladiator_1057_1059() {
    // #7499 (`0x54A2A0`, `0x502348`, `0x50BF36`, `0x51B38A`; docs/re/effects.md, "The arts'
    // streaks"): launch-1 `distance > 0` arts with a ranged weapon (`holding.0.ranged`) bypass
    // the blocked straight-way check for Wood Elf (5), Daemon (9), and Gladiator (2) arts
    // `1057..=1059`, while melee weapons and all other classes/arts still cancel when blocked.
    let run = |kind: u32, art: u16, distance: i32, ranged: bool, walled: bool| -> bool {
        let mut record = weapon_art(art, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
        record.launch = 1;
        record.distance = distance;
        let mut stage = Stage::new(kind, record);
        // Wall across column `x == 3` (`column_walled(None)`); hero at `(2, 5)`, target at
        // `(4, 5)` (`d = 2 * 53.67 ≈ 107.3`, within reach `115 ± 10` for melee `distance = 130`).
        let heights = column_walled(if walled { None } else { Some(5) });
        let here = crate::iso::ground(2.5, 5.5);
        let there = crate::iso::ground(4.5, 5.5);
        assert_eq!(
            first_run_way((here, None), there, false, (&heights, false), |cell, at| {
                heights.walkable_on(cell, at)
            }),
            !walled
        );
        stage.app.insert_resource(heights);
        stage
            .app
            .world_mut()
            .get_mut::<Transform>(stage.hero)
            .unwrap()
            .translation = here;
        let target = stage.creature(there, true, 100);
        let holds = opensacred_rules::fight::Holds {
            weapon: true,
            ranged,
            class: if ranged { 7 } else { 1 },
            ..Default::default()
        };
        stage.app.world_mut().entity_mut(stage.hero).insert((
            crate::fight::Holding(holds),
            Making {
                art,
                target,
                point: Some(there),
                level: None,
            },
        ));
        stage.app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
        stage.app.update();
        let world = stage.app.world();
        world.get::<crate::attack::Attack>(stage.hero).is_some()
            || world.get::<Playing>(stage.hero).is_some()
    };

    // Wood Elf, Daemon, and Gladiator 1057–1059 with a ranged weapon bypass the blocking wall.
    assert!(run(5, 1061, 130, true, true), "Wood Elf 1061 with bow");
    assert!(run(5, 1063, 130, true, true), "Wood Elf 1063 with bow");
    assert!(run(9, 1092, 130, true, true), "Daemon 1092 with bow");
    assert!(run(2, 1057, 130, true, true), "Gladiator 1057 with bow");
    assert!(run(2, 1058, 130, true, true), "Gladiator 1058 with bow");
    assert!(run(2, 1059, 130, true, true), "Gladiator 1059 with bow");

    // Non-bypassing classes succeed with a clear line (`walled = false`) and cancel when blocked.
    assert!(run(1, 1071, 130, true, false), "Seraphim 1071 clear");
    assert!(!run(1, 1071, 130, true, true), "Seraphim 1071 blocked");
    assert!(!run(4, 1067, 130, true, true), "Dark Elf 1067 blocked");
    assert!(!run(6, 1075, 130, true, true), "Vampiress 1075 blocked");
    assert!(!run(8, 1080, 130, true, true), "Dwarf 1080 non-gun blocked");

    // Melee weapons (`ranged = false`) cancel when blocked.
    assert!(!run(2, 1059, 130, false, true), "Gladiator 1059 melee");
    assert!(!run(5, 1063, 130, false, true), "Wood Elf 1063 melee");
    assert!(!run(9, 1092, 130, false, true), "Daemon 1092 melee");
}

#[test]
fn non_zero_distance_art_walks_instead_of_making_across_building_floors() {
    // #7515 (`0x4FD420`): `order` requires matching floor before `at_order` for `D > 0` arts,
    // even when horizontal distance lies within `at ± within`.
    let run = |target_level: crate::terrain::Level| -> (bool, bool) {
        let mut record = weapon_art(1059, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
        record.launch = 1;
        record.distance = 80;
        let mut stage = Stage::new(2, record);
        stage.app.insert_resource(column_walled(Some(5)));
        let clip = {
            let world = stage.app.world_mut();
            let mut clip = AnimationClip::default();
            clip.set_duration(1.0);
            world.resource_mut::<Assets<AnimationClip>>().add(clip)
        };
        stage
            .app
            .world_mut()
            .resource_mut::<Clips>()
            .arts
            .push(hero::ArtNode {
                style: Style::Attacke,
                node: Some(AnimationNodeIndex::new(STAGE_NODE)),
                clip: Some(clip),
                points: Vec::new(),
                rate: 1.0,
                fixed: true,
                cast: false,
                halved: false,
                blend: 0.2,
                stand_in: false,
            });
        let here = crate::iso::ground(2.5, 5.5);
        // 1.5 cells ≈ 80.5 world units along row 5, within `80 ± 10`.
        let there = crate::iso::ground(4.0, 5.5);
        stage
            .app
            .world_mut()
            .get_mut::<Transform>(stage.hero)
            .unwrap()
            .translation = here;
        let target = stage.creature(there, true, 100);
        stage
            .app
            .world_mut()
            .entity_mut(target)
            .insert(crate::crowd::InTheWay::of(0, 0, target_level));
        stage.app.world_mut().entity_mut(stage.hero).insert(Making {
            art: 1059,
            target,
            point: Some(there),
            level: None,
        });
        stage.app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
        stage.app.update();
        let world = stage.app.world();
        (
            world.get::<Playing>(stage.hero).is_some(),
            world.get::<OnTheWay>(stage.hero).is_some(),
        )
    };
    assert_eq!(run(None), (true, false));
    assert_eq!(run(Some((0, 0, 1))), (false, true));
}

#[test]
fn dual_kind_zero_clips_and_backbreaker_1010_halve_under_dual_wield() {
    // #7516 (a) & (b): `choosing::clips` carries `two_weapons_of` (`halved`) even when `class == 0`,
    // and `making::order` halves Backbreaker 1010's factor when `action.halved` is true.
    let slots = crate::motions::Slots::of([(210, "GLAD_MULTI"), (202, "GLAD_BB")]);
    let points = std::collections::HashMap::new();
    let dual_kind_zero = choosing::clips(2, 0, true, Some(&slots), &points);
    let single_kind_zero = choosing::clips(2, 0, false, Some(&slots), &points);
    assert!(
        dual_kind_zero
            .iter()
            .find(|c| c.style == Style::Attacke)
            .is_some_and(|c| c.halved)
    );
    assert!(
        single_kind_zero
            .iter()
            .find(|c| c.style == Style::Attacke)
            .is_some_and(|c| !c.halved)
    );

    let run_backbreaker = |halved: bool| -> f32 {
        let record = weapon_art(1010, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
        let mut stage = Stage::new(2, record);
        let clip = {
            let world = stage.app.world_mut();
            let mut clip = AnimationClip::default();
            clip.set_duration(1.0);
            world.resource_mut::<Assets<AnimationClip>>().add(clip)
        };
        stage
            .app
            .world_mut()
            .resource_mut::<Clips>()
            .arts
            .push(hero::ArtNode {
                style: Style::Backbreaker,
                node: Some(AnimationNodeIndex::new(STAGE_NODE)),
                clip: Some(clip),
                points: Vec::new(),
                rate: 1.0,
                fixed: true,
                cast: false,
                halved,
                blend: 0.2,
                stand_in: false,
            });
        let target = stage.creature(Vec3::X * 50.0, true, 100);
        stage.app.world_mut().entity_mut(stage.hero).insert(Making {
            art: 1010,
            target,
            point: None,
            level: None,
        });
        stage.app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
        stage.app.update();
        stage
            .app
            .world()
            .get::<Playing>(stage.hero)
            .expect("backbreaker starts playing")
            .factor
    };
    let single = run_backbreaker(false);
    let dual = run_backbreaker(true);
    let expected = arts::backbreaker_factor(1);
    assert!((single - expected).abs() < 1e-6, "{single} vs {expected}");
    assert!((dual - expected * 0.5).abs() < 1e-6, "{dual} vs {expected}");
}

#[test]
fn mortar_1086_refuses_off_floor_point_level() {
    // #7522: `making::order` uses `PointLevel` for mortar 1086 when aimed at a ground point,
    // refusing points on another building floor (`0x51D840`).
    let mut record = weapon_art(1086, [10.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
    record.launch = 0;
    let mut stage = Stage::new(8, record);
    let here = crate::iso::ground(2.5, 5.5);
    let there = crate::iso::ground(4.5, 5.5);
    stage
        .app
        .world_mut()
        .get_mut::<Transform>(stage.hero)
        .unwrap()
        .translation = here;
    let hero = stage.hero;
    stage.app.world_mut().entity_mut(hero).insert((
        Making {
            art: 1086,
            target: hero,
            point: Some(there),
            level: None,
        },
        PointLevel(Some((0, 0, 1))),
    ));
    stage.app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
    stage.app.update();
    assert!(stage.app.world().get::<Refused>(hero).is_some());
    assert!(stage.app.world().get::<Playing>(hero).is_none());
}

#[test]
fn roar_1014_and_boons_1015_1016_fall_back_to_hero_when_target_turns_hostile_or_changes_floor() {
    // #7523: `roar` (`0x4FFB75`) and `boon` (`0x500030`, `0x5002B5`) re-verify `0x5490B0`
    // (living, non-hostile, `Follower`, same building floor) at act time, falling back to `hero`.
    // 1. Roar 1014: follower moved to floor 1 falls back to hero's own position.
    let record = weapon_art(1014, [150.0, 10.0], [3.0, 0.35], ([52, 3], [0, 0]));
    let mut stage = Stage::new(2, record);
    let centre = Vec3::new(1_000.0, 0.0, 0.0);
    let hero = stage.hero;
    let friend = stage.creature(centre, false, 40);
    stage.app.world_mut().entity_mut(friend).insert((
        crate::followers::Follower::of(hero),
        crate::crowd::InTheWay::of(0, 0, Some((0, 0, 1))),
    ));
    let by_friend = stage.creature(centre + Vec3::X * 20.0, true, 40);
    let by_hero = stage.creature(Vec3::X * 20.0, true, 40);
    stage.play(Playing {
        style: Style::Roar,
        level: 1,
        ..Playing::stand_in(friend)
    });
    stage.run(0.3, true);
    let sparked: Vec<Entity> = stage.drain::<Spark>().iter().map(|s| s.on).collect();
    assert_eq!(sparked, [by_hero]);
    assert!(!sparked.contains(&by_friend));

    // 2. Boon 1015 & 1016: target that turned hostile or changed floor falls back to `hero`.
    for (art, style, hostile, floor) in [
        (1015, Style::Boon, true, None),
        (1016, Style::Glance, false, Some((0, 0, 1))),
    ] {
        let mut record = weapon_art(art, [0.5, 0.2], [39.5, 0.5], ([0; 2], [0; 2]));
        record.launch = 2;
        let mut stage = Stage::new(2, record);
        let hero = stage.hero;
        let target = stage.creature(Vec3::X * 30.0, hostile, 40);
        stage.app.world_mut().entity_mut(target).insert((
            crate::followers::Follower::of(hero),
            crate::crowd::InTheWay::of(0, 0, floor),
        ));
        stage.play(Playing {
            style,
            points: vec![0.3],
            ..Playing::stand_in(target)
        });
        stage.run(0.8, true);
        assert!(
            stage
                .app
                .world()
                .get::<crate::effects::Effects>(target)
                .is_none(),
            "{art} must not apply to invalid target"
        );
        assert!(
            stage
                .app
                .world()
                .get::<crate::effects::Effects>(hero)
                .is_some(),
            "{art} must fall back to hero"
        );
    }
}

#[test]
fn arts_1079_1083_1094_and_1092_wait_for_runner_under_combo_and_unacted_cast_cuts() {
    // #7524: under a combo, `1079`, `1083`, `1094`, and target-gone `1092` leave `playing.stance`
    // unset so the runner waits for `< 0.3` / blend (`0x4FEEDB`–`0x4FEF0D`, `0x5199E4`), while an
    // unacted spell clip ending (`0x65`) inserts `Cut`.
    let active_combo = || {
        crate::combos::ComboRun {
        running: Some(
            ron::from_str("(index: 0, step: 1, target: None, ground: (0.0, 0.0, 0.0), given: true, seen: true)")
                .unwrap(),
        ),
        mark: false,
    }
    };

    // 1079 (Dwarf Hardhit) and 1083 (Dwarf Hurl): under a combo, acting at `done = 0.5` (`left = 0.5 >= 0.3`)
    // leaves `playing.stance == None` so `next_step_due` waits.
    for (art, style) in [(1079, Style::Hardhit), (1083, Style::Hurl)] {
        let mut stage = Stage::new(8, weapon_art(art, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2])));
        stage.app.insert_resource(active_combo());
        let foe = stage.creature(Vec3::X * 40.0, true, 100);
        stage.play(Playing {
            style,
            points: vec![0.4],
            ..Playing::stand_in(foe)
        });
        stage.run(0.5, true);
        let playing = stage.playing().expect("art plays on under combo");
        assert_eq!((playing.struck, playing.stance), (1, None), "{art}");
        let player = stage.app.world().get::<AnimationPlayer>(stage.player);
        assert!(
            !playing.next_step_due(art, player),
            "{art} must wait until < 0.3 left or blend end"
        );
    }

    // 1094 (Daemon Form): under a combo, acting at `done = 0.4` leaves `playing.stance == None`.
    let mut form = Stage::new(9, weapon_art(1094, [10.0, 1.0], [0.0; 2], ([0; 2], [0; 2])));
    form.app.insert_resource(active_combo());
    let hero = form.hero;
    form.play(Playing {
        style: Style::Form,
        points: vec![0.3],
        ..Playing::stand_in(hero)
    });
    form.run(0.4, true);
    let playing = form.playing().expect("1094 plays on under combo");
    assert_eq!((playing.struck, playing.stance), (1, None));
    let player = form.app.world().get::<AnimationPlayer>(form.player);
    assert!(!playing.next_step_due(1094, player));

    // 1092 (Daemon Attacke) with target gone under a combo: reaches runner (`lost == false`,
    // `acted.is_some()`, `stance == None` so it waits for `< 0.3` left).
    let mut daemon = Stage::new(9, weapon_art(1092, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2])));
    daemon.app.insert_resource(active_combo());
    let gone = daemon.app.world_mut().spawn_empty().id();
    daemon.play(Playing {
        style: Style::Attacke,
        points: vec![0.2, 0.6],
        ..Playing::stand_in(gone)
    });
    daemon.app.world_mut().despawn(gone);
    daemon.run(0.3, true);
    let playing = daemon.playing().expect("1092 plays on under combo");
    assert!(!playing.lost && playing.acted.is_some() && playing.stance.is_none());

    // Unacted spell clip ending (`finished == true`, `struck == 0`): inserts `Cut` so combos stop.
    let mut cast = Stage::new(3, weapon_art(7, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2])));
    cast.app.insert_resource(active_combo());
    let foe = cast.creature(Vec3::X * 50.0, true, 100);
    cast.play(Playing {
        style: Style::Cast(155),
        points: vec![0.95],
        stance: Some(1),
        ..Playing::stand_in(foe)
    });
    cast.run(0.1, true);
    assert!(cast.app.world().get::<Playing>(cast.hero).is_none());
    assert!(cast.app.world().get::<Cut>(cast.hero).is_some());
}

#[test]
fn late_acting_spell_cast_does_not_queue_stance_before_acting() {
    // #7530 (a) (`0x51D150`, `0x51D68E`): `styles::advance` must not queue `stance_blend`
    // (`0.1/a`) on `Style::Cast(_)`, so late-acting spells like spell 62 (share `0.1`,
    // `point = 0.9`) act without cutting to standing first.
    let record = weapon_art(62, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
    let mut stage = Stage::new(9, record);
    let target = stage.creature(Vec3::X * 50.0, true, 100);
    let mut playing = Playing::stand_in(target);
    playing.style = Style::Cast(154);
    playing.length = 1.0;
    playing.seconds = 1.0;
    playing.points = vec![0.9];
    playing.blend = 0.0;
    stage.play(playing);
    // `left = 0.09 <= 0.1/a`, yet `done = 0.91 > 0.9`: must not play standing clip before acting.
    let mut acted_spells = Vec::new();
    stage.run(0.91, true);
    let mut acts = stage
        .app
        .world_mut()
        .resource_mut::<Messages<crate::spells::Acts>>();
    acted_spells.extend(acts.drain().map(|event| event.spell));
    assert_eq!(acted_spells, [62]);
    // Because `left = 0.09 < 0.3` and `!combo`, `magic::cast` ends the cast after acting without
    // having started the queued stance transition in `styles::advance`.
    assert!(stage.app.world().get::<Playing>(stage.hero).is_none());
    let main_clip = stage
        .app
        .world()
        .get::<AnimationTransitions>(stage.player)
        .and_then(AnimationTransitions::get_main_animation);
    assert_eq!(main_clip, Some(AnimationNodeIndex::new(STAGE_NODE)));

    // Under a combo (`cast_ends` stays false at `left = 0.09`), `playing.stance` stays `None`.
    let mut combo_stage = Stage::new(9, weapon_art(62, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2])));
    combo_stage
        .app
        .insert_resource(crate::combos::ComboRun::running_for_test(None));
    let target = combo_stage.creature(Vec3::X * 50.0, true, 100);
    let mut playing = Playing::stand_in(target);
    playing.style = Style::Cast(154);
    playing.length = 1.0;
    playing.seconds = 1.0;
    playing.points = vec![0.9];
    playing.blend = 0.0;
    combo_stage.play(playing);
    combo_stage.run(0.91, true);
    let playing = combo_stage
        .app
        .world()
        .get::<Playing>(combo_stage.hero)
        .expect("cast stays active under combo");
    assert_eq!(playing.struck, 1);
    assert_eq!(playing.stance, None);
}

#[test]
fn rundum_and_blades_do_not_strike_once_stance_starts() {
    // #7530 (b) (`0x503B20`, `0x50E8D7`–`0x50E905`): `Act::ready` and `blade_strikes::blades`
    // must stop running once `playing.stance.is_some()` (tick 1 after stance starts).
    let record = weapon_art(1057, [1.0, 0.0], [0.0; 2], ([120, 0], [0; 2]));
    let mut stage = Stage::new(2, record);
    stage.app.world_mut().spawn((
        Name::new("Bip01 R Hand"),
        GlobalTransform::IDENTITY,
        ChildOf(stage.hero),
    ));
    let goblin = stage.creature(Vec3::ZERO, true, 100);
    let mut playing = Playing::stand_in(goblin);
    playing.style = Style::Rundum;
    playing.length = 1.0;
    playing.seconds = 1.0;
    playing.blend = 0.0;
    playing.stance = Some(0);
    stage.play(playing);
    // Tick 1 after stance starts (`stance` increments 0 -> 1, `finished == false`): no strike.
    stage.run(0.5, true);
    let hits: Vec<_> = stage
        .app
        .world_mut()
        .resource_mut::<Messages<fight::Hit>>()
        .drain()
        .collect();
    assert!(hits.is_empty());

    // Without stance started (`stance == None`), `Rundum` strikes the goblin.
    stage
        .app
        .world_mut()
        .get_mut::<Playing>(stage.hero)
        .unwrap()
        .stance = None;
    stage.run(0.5, true);
    let hits: Vec<_> = stage
        .app
        .world_mut()
        .resource_mut::<Messages<fight::Hit>>()
        .drain()
        .collect();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].target, goblin);

    // Same for `blade_strikes::blades` when `playing.stance == Some(1)`.
    #[derive(Resource, Default)]
    struct Struck(Vec<Entity>);
    fn struck(mut hits: MessageReader<fight::Hit>, mut struck: ResMut<Struck>) {
        struck.0.extend(hits.read().map(|hit| hit.target));
    }
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<WorldTick>()
        .init_resource::<Struck>()
        .add_message::<fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<Spark>()
        .add_systems(Update, (blades, struck).chain());
    app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
    let target = app.world_mut().spawn_empty().id();
    let hero = app
        .world_mut()
        .spawn((
            Playing {
                style: Style::Blades,
                blend: 0.0,
                stance: Some(1),
                ..Playing::stand_in(target)
            },
            Blade {
                right: true,
                size: 50.0,
            },
        ))
        .id();
    app.world_mut().spawn((
        Name::new("Bone_weapon_01"),
        GlobalTransform::IDENTITY,
        ChildOf(hero),
    ));
    let mind = Mind::new(Vec3::ZERO, 0, (true, false), None, [70.0, 180.0], (76, 8));
    let foe = app
        .world_mut()
        .spawn((
            GlobalTransform::IDENTITY,
            mind,
            Health {
                current: 40,
                most: 100,
                level: 1,
            },
        ))
        .id();
    app.update();
    assert!(app.world().resource::<Struck>().0.is_empty());
    app.world_mut().get_mut::<Playing>(hero).unwrap().stance = None;
    app.update();
    assert_eq!(app.world().resource::<Struck>().0, [foe]);
}

#[test]
fn empty_points_attacke_still_ends_on_target_gone_or_no_hostile_in_reach() {
    // #7530 (c) (`0x4FF471`–`0x4FF7AB`, `0x4FF827`): an `Attacke` clip with empty `points` must
    // still run target-gone and `attacke_next` standing-clip end checks before marking its act.
    // Case 1: despawned target on Gladiator 1059 (`TargetGone::Ends`).
    let record = weapon_art(1059, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
    let mut gone = Stage::new(2, record.clone());
    let missing = gone.creature(Vec3::X * 50.0, true, 100);
    gone.app.world_mut().despawn(missing);
    let mut playing = Playing::stand_in(missing);
    playing.style = Style::Attacke;
    playing.points = Vec::new();
    playing.blend = 0.0;
    gone.play(playing);
    gone.run(0.5, true);
    let p = gone
        .app
        .world()
        .get::<Playing>(gone.hero)
        .expect("waits one tick to end");
    assert!(p.lost && p.stance == Some(1) && p.acted.is_some());

    // Case 2: living target far out of reach with no hostile in `Nearest` (`attacke_next == None`).
    let mut out_of_reach = Stage::new(2, record);
    let far = out_of_reach.creature(Vec3::X * 500.0, true, 100);
    let mut playing = Playing::stand_in(far);
    playing.style = Style::Attacke;
    playing.points = Vec::new();
    playing.blend = 0.0;
    out_of_reach.play(playing);
    out_of_reach.run(0.5, true);
    let p = out_of_reach
        .app
        .world()
        .get::<Playing>(out_of_reach.hero)
        .expect("plays standing clip and waits to end");
    assert!(p.stance.is_some() && p.acted.is_some());
    let main_clip = out_of_reach
        .app
        .world()
        .get::<AnimationTransitions>(out_of_reach.player)
        .and_then(AnimationTransitions::get_main_animation);
    assert_ne!(main_clip, Some(AnimationNodeIndex::new(STAGE_NODE)));
}

#[test]
fn aiming_keeps_follower_target_halts_on_may_make_walks_on_unready_nothing_and_turns_daemon() {
    // #7528 (`0x51D840`, `0x51BC5E`, `0x51BE8D`–`0x51C586`, `0x4FE81A`):
    // 1. Launch-2 `1015`/`1016` on a living follower keeps `Making.target == follower`.
    let here = crate::iso::ground(5.5, 5.5);
    let over = crate::iso::ground(7.5, 5.5);
    for art in [1015, 1016] {
        let (mut app, hero) = right_button(here, over, crate::terrain::Heights::row(&[0x40; 32]));
        let mut arts = app.world_mut().resource_mut::<HeroArts>();
        arts.kind = 2;
        arts.arts.entries[0].art = art;
        let mut rec = weapon_art(art, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
        rec.launch = 2;
        arts.tables = std::sync::Arc::new(opensacred_data::tables::Arts {
            spells: Vec::new(),
            weapon_arts: vec![rec],
        });
        app.world_mut().resource_mut::<Selected>().0 = Some(art);
        let follower = app
            .world_mut()
            .spawn((
                GlobalTransform::from_translation(over),
                Mind::new(Vec3::ZERO, 0, (false, false), None, [70.0, 180.0], (76, 1)),
                Health {
                    current: 50,
                    most: 100,
                    level: 1,
                },
                crate::followers::Follower::of(hero),
            ))
            .id();
        app.world_mut()
            .resource_mut::<crate::under_cursor::UnderCursor>()
            .0 = Some(follower);
        let (made, ..) = press_right(&mut app, hero, (true, false), None);
        assert_eq!(made.expect("follower boon made").target, follower, "{art}");
    }

    // 2. Walking hero right-clicking refused `1083` (no 2H weapon), `1085` (no cannon), or `1094`
    //    (building footprint) halts via `stand_refused`.
    for (kind, art, launch, in_building) in
        [(8, 1083, 1, false), (8, 1085, 0, false), (9, 1094, 5, true)]
    {
        let (heights, at_here, at_over) = if in_building {
            let p = crate::paths::centre((5, 5));
            let q = crate::paths::centre((6, 5));
            (
                crate::terrain::Heights::built_house(),
                Vec3::new(p.x, 0.0, p.y),
                Vec3::new(q.x, 0.0, q.y),
            )
        } else {
            (crate::terrain::Heights::row(&[0x40; 32]), here, over)
        };
        let (mut app, hero) = right_button(at_here, at_over, heights);
        app.init_resource::<crate::pickup::Pack>();
        let mut arts = app.world_mut().resource_mut::<HeroArts>();
        arts.kind = kind;
        arts.arts.entries[0].art = art;
        let mut rec = weapon_art(art, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
        rec.launch = launch;
        if art == 1083 {
            rec.flags = 4;
        }
        arts.tables = std::sync::Arc::new(opensacred_data::tables::Arts {
            spells: Vec::new(),
            weapon_arts: vec![rec],
        });
        app.world_mut().resource_mut::<Selected>().0 = Some(art);
        let foe = goblin_under_cursor(&mut app, at_over, None);
        let (made, attacking, (walk_order, halted)) =
            press_right(&mut app, hero, (true, false), Some((foe, at_over)));
        assert!(
            made.is_none() && !attacking && walk_order.is_none() && halted,
            "art {art} must halt walking hero on may_make refusal"
        );
    }

    // 3. Unready launch-1 ground click (`Aim::Nothing`) walks to cursor without Ctrl, does nothing
    //    with Ctrl, and stops when ready.
    let (mut app, hero) = right_button(here, over, crate::terrain::Heights::row(&[0x40; 32]));
    let dummy = app.world_mut().spawn_empty().id();
    let (made, attacking, (walk_order, _)) =
        press_right(&mut app, hero, (false, false), Some((dummy, Vec3::ZERO)));
    assert!(made.is_none() && !attacking && walk_order.is_some());
    assert!((walk_order.unwrap().xz() - over.xz()).length() < 1.0);
    let (made, attacking, _) =
        press_right(&mut app, hero, (false, true), Some((dummy, Vec3::ZERO)));
    assert!(made.is_none() && attacking);
    let (made, attacking, (walk_order, halted)) =
        press_right(&mut app, hero, (true, false), Some((dummy, Vec3::ZERO)));
    assert!(made.is_none() && !attacking && walk_order.is_none() && halted);

    // 4. Daemon `1094` (over creature -> `Aim::Itself`) and `1097` (over creature -> `Aim::At`)
    //    preserve `Some(ground)` and turn on foot toward cursor point rather than creature target.
    for (art, launch) in [(1094, 5), (1097, 2)] {
        let cursor = crate::iso::ground(5.5, 9.5);
        let foe_at = crate::iso::ground(9.5, 5.5);
        let (mut app, hero) = right_button(here, cursor, crate::terrain::Heights::row(&[0x40; 32]));
        let mut arts = app.world_mut().resource_mut::<HeroArts>();
        arts.kind = 9;
        arts.arts.entries[0].art = art;
        let mut rec = weapon_art(art, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
        rec.launch = launch;
        arts.tables = std::sync::Arc::new(opensacred_data::tables::Arts {
            spells: Vec::new(),
            weapon_arts: vec![rec.clone()],
        });
        app.world_mut().resource_mut::<Selected>().0 = Some(art);
        let foe = goblin_under_cursor(&mut app, foe_at, None);
        let (made, ..) = press_right(&mut app, hero, (true, false), None);
        let making = made.expect("daemon art ordered");
        assert!(making.point.is_some(), "art {art} must keep cursor point");

        // Now execute `order` on foot and verify she turns toward `cursor` (not `foe_at`).
        let mut stage = Stage::new(9, rec);
        let clip = {
            let world = stage.app.world_mut();
            let mut clip = AnimationClip::default();
            clip.set_duration(1.0);
            world.resource_mut::<Assets<AnimationClip>>().add(clip)
        };
        stage
            .app
            .world_mut()
            .resource_mut::<Clips>()
            .arts
            .push(hero::ArtNode {
                style: Style::Form,
                node: Some(AnimationNodeIndex::new(STAGE_NODE)),
                clip: Some(clip),
                points: Vec::new(),
                rate: 1.0,
                fixed: true,
                cast: false,
                halved: false,
                blend: 0.2,
                stand_in: false,
            });
        stage
            .app
            .world_mut()
            .get_mut::<Transform>(stage.hero)
            .unwrap()
            .translation = here;
        let target = if art == 1094 {
            stage.hero
        } else {
            stage.creature(foe_at, true, 100)
        };
        let _ = foe;
        stage.app.world_mut().entity_mut(stage.hero).insert(Making {
            art,
            target,
            point: Some(cursor),
            level: None,
        });
        stage.app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
        stage.app.update();
        let facing = stage
            .app
            .world()
            .get::<Transform>(stage.hero)
            .unwrap()
            .rotation;
        let expected = hero::facing((cursor - here).with_y(0.0));
        assert!(
            (facing * Vec3::X - expected * Vec3::X).length() < 1e-4,
            "art {art} must turn to cursor point"
        );
    }
}

#[test]
fn aiming_and_order_handle_corpses_hero_mount_raise_1034_and_mortar_1086_floors() {
    // #7529 (`0x51D840`, `0x61762A`, `0x51DF69`, `0x5168E8`):
    let here = crate::iso::ground(5.5, 5.5);
    let over = crate::iso::ground(7.5, 5.5);

    // 1. Launch-2 (1015) over a corpse refuses (`stand_refused`), and over hero's own ridden horse
    //    targets `hero`.
    let (mut app, hero) = right_button(here, over, crate::terrain::Heights::row(&[0x40; 32]));
    {
        let mut arts = app.world_mut().resource_mut::<HeroArts>();
        arts.kind = 2;
        arts.arts.entries[0].art = 1015;
        let mut rec = weapon_art(1015, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
        rec.launch = 2;
        arts.tables = std::sync::Arc::new(opensacred_data::tables::Arts {
            spells: Vec::new(),
            weapon_arts: vec![rec],
        });
    }
    app.world_mut().resource_mut::<Selected>().0 = Some(1015);
    let corpse = app
        .world_mut()
        .spawn((
            GlobalTransform::from_translation(over),
            Dies::default(),
            crate::npcs::Corpse {
                creature: 76,
                class: 8,
                dialogue: false,
                level: None,
                hostile: true,
                flags: 0,
                spell: 0,
                side: None,
            },
        ))
        .id();
    app.world_mut()
        .resource_mut::<crate::under_cursor::UnderCursor>()
        .0 = Some(corpse);
    let (made, _, (_, halted)) = press_right(&mut app, hero, (true, false), None);
    assert!(made.is_none() && halted);

    let own_horse = app
        .world_mut()
        .spawn((
            GlobalTransform::from_translation(over),
            Mind::new(over, 0, (false, true), None, [70.0, 180.0], (56, 4)),
            Health {
                current: 100,
                most: 100,
                level: 1,
            },
            crate::riding::Ridden::by(hero, None),
        ))
        .id();
    app.world_mut()
        .resource_mut::<crate::under_cursor::UnderCursor>()
        .0 = Some(own_horse);
    let (made, ..) = press_right(&mut app, hero, (true, false), None);
    assert_eq!(made.expect("hero mount targets hero").target, hero);

    // 2. 1034 (Style::Raise) refuses dead follower and off-floor corpse in `order`.
    let mut rec = weapon_art(1034, [1.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
    rec.launch = 4;
    for (flags, level, with_follower) in [
        (opensacred_rules::minds::FOLLOWS, None, true),
        (0, Some((0, 0, 1)), false),
    ] {
        let mut stage = Stage::new(7, rec.clone());
        let mut night = crate::effects::Effects::default();
        night.add(opensacred_rules::fight::Effect::new(22, 0.0), 30.0);
        stage.app.world_mut().entity_mut(stage.hero).insert(night);
        let dead = stage
            .app
            .world_mut()
            .spawn((
                GlobalTransform::from_translation(here),
                Dies::default(),
                crate::npcs::Corpse {
                    creature: 76,
                    class: 8,
                    dialogue: false,
                    level,
                    hostile: false,
                    flags,
                    spell: 0,
                    side: None,
                },
            ))
            .id();
        if with_follower {
            stage
                .app
                .world_mut()
                .entity_mut(dead)
                .insert(crate::followers::Follower::of(stage.hero));
        }
        stage.app.world_mut().entity_mut(stage.hero).insert(Making {
            art: 1034,
            target: dead,
            point: None,
            level: None,
        });
        stage.app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
        stage.app.update();
        assert!(stage.app.world().get::<Playing>(stage.hero).is_none());
        assert!(stage.app.world().get::<Refused>(stage.hero).is_some());
    }

    // 3. Mortar 1086 refuses an off-floor corpse in `order`.
    let mut mortar = weapon_art(1086, [10.0, 0.0], [0.0; 2], ([0; 2], [0; 2]));
    mortar.launch = 0;
    let mut stage = Stage::new(8, mortar);
    let off_corpse = stage
        .app
        .world_mut()
        .spawn((
            GlobalTransform::from_translation(over),
            Dies::default(),
            crate::npcs::Corpse {
                creature: 76,
                class: 8,
                dialogue: false,
                level: Some((0, 0, 1)),
                hostile: true,
                flags: 0,
                spell: 0,
                side: None,
            },
        ))
        .id();
    stage.app.world_mut().entity_mut(stage.hero).insert(Making {
        art: 1086,
        target: off_corpse,
        point: Some(over),
        level: None,
    });
    stage.app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
    stage.app.update();
    assert!(stage.app.world().get::<Playing>(stage.hero).is_none());
    assert!(stage.app.world().get::<Refused>(stage.hero).is_some());
}

#[test]
fn smite_indexes_filtered_hostiles_attacke_210_holds_once_jump_1003_skips_killed_and_backbreaker_fixes()
 {
    // #7534 (a) (`0x4FF9EF`): `smite` assigns post-filter `Candidate.id` indices so dead/missing
    // entries in `nearest.hostiles` neither shift targets nor drop trailing living hostiles.
    let record_1012 = weapon_art(1012, [3.6, 0.4], [0.0; 2], ([0; 2], [0; 2]));
    let mut smite_stage = Stage::new(2, record_1012);
    let gone = smite_stage.app.world_mut().spawn_empty().id();
    smite_stage.app.world_mut().despawn(gone);
    let target = smite_stage.creature(Vec3::X * 20.0, true, 50);
    let near_a = smite_stage.creature(Vec3::X * 30.0, true, 50);
    let near_b = smite_stage.creature(Vec3::X * 35.0, true, 50);
    smite_stage
        .app
        .world_mut()
        .resource_mut::<crate::crowd::Nearest>()
        .hostiles = vec![gone, target, near_a, near_b];
    smite_stage.play(Playing {
        style: Style::Smite,
        points: vec![1.0 - arts::SMITE_LEFT],
        ..Playing::stand_in(target)
    });
    smite_stage.run(0.7, true);
    let mut struck = smite_stage.struck();
    struck.sort();
    let mut expected = vec![target, near_a, near_b];
    expected.sort();
    assert_eq!(
        struck, expected,
        "smite must hit exact living hostiles after filtered entries"
    );

    // #7534 (b) (`0x502711`–`0x502772`): bare-handed Gladiator `Attacke` `1059` (`210`) holds
    // its target once on clip start (`order`), NOT on every hit point (`strikes::attacke`).
    let record_1059 = weapon_art(1059, [0.75, 0.05], [0.0; 2], ([0; 2], [0; 2]));
    let mut atk_stage = Stage::new(2, record_1059);
    let clip_id = {
        let mut clip = AnimationClip::default();
        clip.set_duration(1.0);
        atk_stage
            .app
            .world_mut()
            .resource_mut::<Assets<AnimationClip>>()
            .add(clip)
    };
    atk_stage
        .app
        .world_mut()
        .resource_mut::<Clips>()
        .arts
        .push(hero::ArtNode {
            style: Style::Attacke,
            node: Some(AnimationNodeIndex::new(STAGE_NODE)),
            clip: Some(clip_id),
            points: vec![0.3, 0.7],
            rate: 1.0,
            fixed: false,
            cast: false,
            halved: false,
            blend: 0.0,
            stand_in: false,
        });
    let foe = atk_stage.creature(Vec3::X * 20.0, true, 100);
    atk_stage
        .app
        .world_mut()
        .entity_mut(atk_stage.hero)
        .insert(Making {
            art: 1059,
            target: foe,
            point: None,
            level: None,
        });
    // Clip start (`order`): target is held once.
    atk_stage.run(0.0, true);
    assert!(
        atk_stage.app.world().get::<Mind>(foe).unwrap().held(),
        "bare-handed 1059 must hold target on clip start"
    );
    // Simulate hold expiring before hit points: subsequent hit points must NOT re-hold target.
    let mut rng = crate::spawning::Rng::of(1, 2, 3);
    {
        let mut mind = atk_stage.app.world_mut().get_mut::<Mind>(foe).unwrap();
        for _ in 0..30 {
            mind.run_timer(0.3, (false, false), &mut rng);
        }
    }
    assert!(!atk_stage.app.world().get::<Mind>(foe).unwrap().held());
    atk_stage.run(0.35, true);
    atk_stage.run(0.75, true);
    assert_eq!(atk_stage.struck(), [foe, foe]);
    assert!(
        !atk_stage.app.world().get::<Mind>(foe).unwrap().held(),
        "bare-handed 1059 hit points must not re-hold target"
    );

    // #7534 (c) (`0x5008BF`–`0x500978`): lethal Gladiator `1003` jump landing neither stuns nor
    // spawns light `816` (`holding_sights::unmade`) on killed foes, while survivors still get
    // stunned and burned.
    let mut lethal_app = App::new();
    let entry_1003 = opensacred_data::heroes::HeroArt {
        table: 2,
        id: 1003,
        level: 5,
        bonus: 0,
        flags: 0,
        time: 15.0,
        factor: 1.0,
        remaining: 0.0,
    };
    let mut jump_arts = HeroArts::new_game(
        &crate::tables::Tables::new(std::path::Path::new("no assets")),
        2,
        &[entry_1003],
        Vec::new(),
        None,
    );
    jump_arts.tables = std::sync::Arc::new(opensacred_data::tables::Arts {
        spells: Vec::new(),
        weapon_arts: vec![weapon_art(
            1003,
            [190.0, 10.0],
            [1.8, 0.2],
            ([0; 2], [0; 2]),
        )],
    });
    lethal_app
        .add_plugins(MinimalPlugins)
        .init_resource::<WorldTick>()
        .insert_resource(GameSpeed(1.0))
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<fight::Rules>()
        .init_resource::<Experience>()
        .insert_resource(Dice(Rng::of(1, 2, 3)))
        .init_resource::<Assets<AnimationClip>>()
        .init_resource::<Assets<AnimationGraph>>()
        .init_resource::<crate::motions::Factors>()
        .init_resource::<crate::crowd::Nearest>()
        .init_resource::<crate::crowd::Crowd>()
        .init_resource::<crate::terrain::Heights>()
        .insert_resource(jump_arts)
        .add_message::<fight::Hit>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<crate::voices::BattleCry>()
        .add_message::<crate::events::Made>()
        .add_message::<crate::bolts::Launch>()
        .add_message::<crate::spells::Acts>()
        .add_message::<crate::sfx::PlayAt>()
        .add_message::<crate::sfx::Gunfire>()
        .add_message::<Spark>()
        .add_message::<crate::poison_rings::Made>()
        .add_message::<crate::gun_fires::Impact>()
        .add_systems(
            Update,
            (
                make,
                // Simulate `fight::resolve` killing low-HP targets on hit before `jump_stuns`.
                |mut hits: MessageReader<fight::Hit>, mut q: Query<&mut Health>| {
                    for hit in hits.read() {
                        if let Ok(mut h) = q.get_mut(hit.target) {
                            h.current = h.current.saturating_sub(50);
                        }
                    }
                },
                leaps::jump_stuns,
            )
                .chain(),
        );
    let mut player = AnimationPlayer::default();
    let mut transitions = AnimationTransitions::new();
    transitions.play(
        &mut player,
        AnimationNodeIndex::new(STAGE_NODE),
        Duration::ZERO,
    );
    let player_ent = lethal_app.world_mut().spawn((player, transitions)).id();
    lethal_app.insert_resource(Clips::played_by(player_ent));
    let hero = lethal_app
        .world_mut()
        .spawn((Transform::default(), Body::standing()))
        .id();
    let spawn_goblin = |app: &mut App, at: Vec3, hp: u32| {
        let mut mind = Mind::new(Vec3::ZERO, 0, (true, false), None, [70.0, 180.0], (76, 8));
        mind.thinks.level = 1;
        app.world_mut()
            .spawn((
                GlobalTransform::from_translation(at),
                mind,
                Health {
                    current: hp,
                    most: 100,
                    level: 1,
                },
            ))
            .id()
    };
    let alive_foe = spawn_goblin(&mut lethal_app, Vec3::X * 50.0, 100);
    let dead_foe = spawn_goblin(&mut lethal_app, Vec3::Z * 50.0, 10);
    lethal_app
        .world_mut()
        .resource_mut::<crate::crowd::Nearest>()
        .hostiles = vec![alive_foe, dead_foe];
    let graph_id = lethal_app.world().resource::<Clips>().graph_id();
    lethal_app.world_mut().entity_mut(hero).insert((
        Making {
            art: 1003,
            target: alive_foe,
            point: Some(Vec3::ZERO),
            level: None,
        },
        Playing {
            style: Style::Jump,
            node: AnimationNodeIndex::new(STAGE_NODE),
            graph: graph_id,
            struck: 1,
            level: 5,
            ..Playing::stand_in(alive_foe)
        },
    ));
    let [_, lands] = arts::jump_points(2);
    lethal_app
        .world_mut()
        .get_mut::<AnimationPlayer>(player_ent)
        .unwrap()
        .animation_mut(AnimationNodeIndex::new(STAGE_NODE))
        .unwrap()
        .seek_to(1.05 - lands);
    lethal_app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
    lethal_app.update();
    assert!(lethal_app.world().get::<Mind>(alive_foe).unwrap().held());
    assert!(
        !lethal_app.world().get::<Mind>(dead_foe).unwrap().held(),
        "killed foe must not be stunned by 1003 landing"
    );
    let burned: Vec<Entity> = crate::holding_sights::unmade(lethal_app.world_mut())
        .into_iter()
        .filter(|(burning, _, _)| *burning)
        .map(|(_, target, _)| target)
        .collect();
    assert_eq!(
        burned,
        [alive_foe],
        "light 816 must spawn only on surviving stunned foes, not corpses"
    );

    // #7534 (d) (`0x5030AF`, `0x50317E`, `0x50182A`, `0x5016E1`):
    // 1. Failed `1010` `can_hold` (neckless target) sets neither `holds_bit(1010)` nor target hold
    //    (even after let-go runs).
    let record_1010 = || weapon_art(1010, [70.0, 6.0], [0.0, 1.0], ([0; 2], [0; 2]));
    let add_bb_clip = |stage: &mut Stage| {
        let world = stage.app.world_mut();
        let mut clip = AnimationClip::default();
        clip.set_duration(1.0);
        let clip = world.resource_mut::<Assets<AnimationClip>>().add(clip);
        world.resource_mut::<Clips>().arts.push(hero::ArtNode {
            style: Style::Backbreaker,
            node: Some(AnimationNodeIndex::new(STAGE_NODE)),
            clip: Some(clip),
            points: Vec::new(),
            rate: 1.0,
            fixed: true,
            cast: false,
            halved: false,
            blend: 0.0,
            stand_in: false,
        });
    };
    let mut neckless = Stage::new(2, record_1010());
    add_bb_clip(&mut neckless);
    let target = neckless.creature(Vec3::X * 50.0, true, 40);
    neckless.app.world_mut().spawn((
        Name::new("Bip01 R Hand"),
        GlobalTransform::IDENTITY,
        ChildOf(neckless.hero),
    ));
    neckless
        .app
        .world_mut()
        .entity_mut(neckless.hero)
        .insert(Making {
            art: 1010,
            target,
            point: None,
            level: None,
        });
    neckless.run(0.0, true);
    let playing = neckless.app.world().get::<Playing>(neckless.hero).unwrap();
    assert!(
        !playing.holds_bit(1010),
        "failed 1010 can_hold must not set bit 0x10"
    );
    assert!(!neckless.app.world().get::<Mind>(target).unwrap().held());
    // Let-go on unheld target still leaves `!held`.
    neckless.run(0.55, true);
    assert!(
        !neckless.app.world().get::<Mind>(target).unwrap().held(),
        "let-go after failed 1010 can_hold must leave target unheld"
    );

    // 2. Successful `1010` let-go sets target's floor to `body.level()`.
    let mut floored = Stage::new(2, record_1010());
    add_bb_clip(&mut floored);
    let upstairs = Some((1, 2, 1));
    floored
        .app
        .world_mut()
        .entity_mut(floored.hero)
        .insert(Body::standing_on(upstairs));
    let target = floored.creature(Vec3::X * 50.0, true, 40);
    floored
        .app
        .world_mut()
        .entity_mut(target)
        .insert(crate::crowd::InTheWay::of(0, 0, None));
    floored.app.world_mut().spawn((
        Name::new("Bip01 R Hand"),
        GlobalTransform::IDENTITY,
        ChildOf(floored.hero),
    ));
    floored
        .app
        .world_mut()
        .spawn((Name::new(NECK), GlobalTransform::IDENTITY, ChildOf(target)));
    floored
        .app
        .world_mut()
        .entity_mut(floored.hero)
        .insert(Making {
            art: 1010,
            target,
            point: None,
            level: None,
        });
    floored.run(0.0, true);
    assert!(
        floored
            .app
            .world()
            .get::<Playing>(floored.hero)
            .unwrap()
            .holds_bit(1010),
        "successful 1010 can_hold must set bit 0x10 until let-go"
    );
    floored.run(0.55, true);
    assert!(
        !floored
            .app
            .world()
            .get::<Playing>(floored.hero)
            .unwrap()
            .holds_bit(1010),
        "1010 let-go must clear bit 0x10"
    );
    assert_eq!(
        floored
            .app
            .world()
            .get::<crate::crowd::InTheWay>(target)
            .unwrap()
            .level,
        upstairs,
        "1010 let-go must put target down on hero's body.level()"
    );
}

#[test]
fn hurled_1013_and_kicks_1060_1072_use_group_zero_and_short_kick_clears_knocked() {
    // #7535 (d) (`0x4FFB5A`, `0x501CE9`, `0x50438A`, `0x507C49`, `0x5126F1`):
    // 1. `1013` (Gladiator throw), `1060` (Gladiator kick), and `1072` (Seraphim kick) start
    //    regeneration with group `None` (`0`), putting a `GROUPS` art (`1030`) on cooldown too.
    for (kind, art, style, point) in [
        (2, 1013, Style::Throw, 0.45),
        (2, 1060, Style::Kick, 0.65),
        (1, 1072, Style::Kick, 0.45),
    ] {
        let record = weapon_art(art, [1.0, 0.1], [0.0; 2], ([200, 0], [0; 2]));
        let mut stage = Stage::new(kind, record.clone());
        let grouped = opensacred_data::heroes::HeroArt {
            table: 2,
            id: 1030,
            level: 1,
            bonus: 0,
            flags: 0,
            time: 15.0,
            factor: 1.0,
            remaining: 0.0,
        };
        let own = opensacred_data::heroes::HeroArt {
            table: 2,
            id: art,
            level: 1,
            bonus: 0,
            flags: 0,
            time: 15.0,
            factor: 1.0,
            remaining: 0.0,
        };
        let mut arts = HeroArts::new_game(
            &crate::tables::Tables::new(std::path::Path::new("no assets")),
            kind,
            &[own, grouped],
            Vec::new(),
            None,
        );
        arts.tables = std::sync::Arc::new(opensacred_data::tables::Arts {
            spells: Vec::new(),
            weapon_arts: vec![record],
        });
        stage.app.insert_resource(arts);
        let foe = stage.creature(Vec3::X * 20.0, true, 50);
        stage.play(Playing {
            style,
            points: vec![point - 0.05],
            ..Playing::stand_in(foe)
        });
        stage.run(point, true);
        let grouped_left = stage
            .app
            .world()
            .resource::<HeroArts>()
            .arts
            .get(1030)
            .unwrap()
            .remaining;
        assert!(
            grouped_left > 0.0,
            "art {art} must start regen group None (0), putting grouped art 1030 on cooldown"
        );
    }

    // 2. Hero kick passing knockback roll at distance `<= 10` (`knockback(...) == None`) removes
    //    an active `Knocked` slide from the target (`0x507C49`, `0x594D59`).
    let short_kick = weapon_art(1060, [0.88, 0.12], [0.0; 2], ([10, 0], [0; 2]));
    let mut stage = Stage::new(2, short_kick);
    let foe = stage.creature(Vec3::X * 20.0, true, 100);
    stage.app.world_mut().get_mut::<Mind>(foe).unwrap().level = 1;
    stage.app.world_mut().entity_mut(foe).insert(Knocked {
        by: stage.hero,
        origin: None,
        left: 80.0,
        held: 0.0,
        throw: None,
        unheld: false,
    });
    stage.play(Playing {
        style: Style::Kick,
        points: vec![0.6],
        level: 1,
        ..Playing::stand_in(foe)
    });
    stage.run(0.65, true);
    assert!(
        stage.app.world().get::<Knocked>(foe).is_none(),
        "kick passing roll with distance <= 10 must clear active Knocked slide"
    );
}

mod effects;
