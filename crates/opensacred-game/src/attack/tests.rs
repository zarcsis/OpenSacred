use bevy::ecs::system::RunSystemOnce;
use opensacred_data::world::{Cell, SIDE, Sector};

use super::*;

#[test]
fn the_heros_first_attack_clip_plays_four_times_in_five_by_the_clients_rolls() {
    // docs/re/motions.md, "The heroes' own cases": a roll of `rand()/32767`, the first clip
    // above 0.2, one of the others by a second roll at or below it.
    let mut dice = opensacred_rules::spawning::Rng::of(3, 5, 7);
    let rolls: Vec<f32> = (0..50_000).map(|_| dice.unit()).collect();
    assert!(rolls.iter().all(|roll| (0.0..=1.0).contains(roll)));
    assert!(rolls.iter().any(|&roll| roll < 0.001));
    assert!(rolls.iter().any(|&roll| roll > 0.999));
    let firsts = (0..10_000)
        .filter(|_| {
            let first = dice.unit();
            minds::hero_attack(5, first, || dice.unit()) == 0
        })
        .count();
    assert!((7_800..8_200).contains(&firsts), "{firsts}");
}

#[test]
fn a_ctrl_click_on_the_ground_alone_strikes_the_air_with_no_tick_of_a_decision() {
    // docs/re/fight.md, "The hero's attack": the click's first tick takes the attack action.
    let attack = |target: Option<Entity>, at_once| Attack {
        target,
        point: Vec3::ZERO,
        at_once,
        ends: false,
        held: true,
        asked: true,
        spoke: false,
        phase: Phase::Ordered,
        special: None,
        goes_on: false,
    };
    assert!(attack(None, true).in_the_air());
    // A Ctrl click on a creature, and a click with no Ctrl, decide first.
    assert!(!attack(Some(Entity::from_raw_u32(7).unwrap()), true).in_the_air());
    assert!(!attack(None, false).in_the_air());
}

/// Sector (0, 0) walked on, but for the column of cells 3.
fn walled() -> crate::terrain::Heights {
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
    heights
}

/// The centre of the cell `(x, y)` on the ground.
fn at_cell(x: f32, y: f32) -> Vec3 {
    crate::iso::ground(x + 0.5, y + 0.5)
}

/// The strike of the hero's gun's shot from the cell (5, 5) at `target` standing at `at`, its
/// model's muzzle a bone of it where `muzzle`, the terrain [`walled`] where `terrain`.
fn gun_struck(
    muzzle: bool,
    terrain: bool,
    (target, at): (bool, Option<Vec3>),
) -> Option<(fight::Hit, Entity, Entity)> {
    let mut world = World::new();
    if terrain {
        world.insert_resource(walled());
    }
    let hero = world.spawn(GlobalTransform::default()).id();
    let arm = world.spawn(ChildOf(hero)).id();
    if muzzle {
        world.spawn((
            Name::new("Canon_fx01"),
            GlobalTransform::from_translation(Vec3::Y * 100.0),
            ChildOf(arm),
        ));
    }
    let foe = world.spawn_empty().id();
    let shot = world
        .run_system_once(move |sight: GunSight| {
            gun_strike(
                hero,
                (at_cell(5.0, 5.0), None),
                (target.then_some(foe), at, None),
                1.0,
                &sight,
            )
        })
        .ok()??;
    Some((shot, hero, foe))
}

#[test]
fn a_guns_shot_strikes_its_target_in_its_line_of_sight_where_its_model_has_the_muzzle() {
    // docs/re/fight.md, "The archers", "A gun's shot": the attack action's plain hit at its
    // target, at range, where the gun's model has its muzzle and a line of sight or flight
    // leads to the target; nothing flies.
    let (hit, hero, foe) =
        gun_struck(true, true, (true, Some(at_cell(9.0, 5.0)))).expect("it strikes");
    assert_eq!(
        hit,
        fight::Hit {
            attacker: hero,
            target: foe,
            share: 1.0,
            ranged: true,
            art: None,
            fixed: None,
            kind: fight::Kind::Plain,
            word: fight::Word::None,
            ward: false,
            object: false,
            weapon: None,
        }
    );
    // A target beyond the wall, a model without the muzzle's bone, or a shot at no creature,
    // a Ctrl click on the ground's: no strike.
    assert!(gun_struck(true, true, (true, Some(at_cell(1.0, 5.0)))).is_none());
    assert!(gun_struck(false, true, (true, Some(at_cell(9.0, 5.0)))).is_none());
    assert!(gun_struck(true, true, (false, Some(at_cell(9.0, 5.0)))).is_none());
    assert!(gun_struck(true, true, (true, None)).is_none());
    // No terrain read, no line to ask: none either.
    assert!(gun_struck(true, false, (true, Some(at_cell(9.0, 5.0)))).is_none());
}

/// A shot's strike of the node 5 whose action is over where `over`.
fn shot(over: bool) -> Striking {
    Striking {
        node: AnimationNodeIndex::new(5),
        length: 1.0,
        factor: 1.0,
        fractions: [0.5, 0.0],
        release: None,
        struck: 1,
        loosed: true,
        bolt: None,
        rate: 1.0,
        resume: false,
        after: Some(2),
        over,
    }
}

#[test]
fn a_shot_whose_action_is_over_goes_with_its_clips_end_once_its_attack_has_ended() {
    // docs/re/fight.md, "The archers", "2, the end": the shot ends at the second tick after
    // its arrow, whatever is left of its clip, which plays out.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_systems(Update, play_out);
    let world = app.world_mut();
    let player = world
        .spawn((AnimationPlayer::default(), AnimationTransitions::new()))
        .id();
    let foe = world.spawn_empty().id();
    let ended = world.spawn(shot(true)).id();
    let shooting = world.spawn(shot(false)).id();
    let attacking = world.spawn((shot(true), Attack::ordered(foe))).id();
    // No player: its clip is over.
    app.update();
    let striking = |app: &App, hero| app.world().get::<Striking>(hero).is_some();
    assert!(!striking(&app, ended));
    assert!(striking(&app, shooting));
    assert!(striking(&app, attacking));
    // Its clip still playing, it stays.
    let world = app.world_mut();
    world.insert_resource(crate::hero::Clips::played_by(player));
    world
        .get_mut::<AnimationPlayer>(player)
        .unwrap()
        .start(AnimationNodeIndex::new(5));
    let playing = world.spawn(shot(true)).id();
    app.update();
    assert!(striking(&app, playing));
}

/// The hero standing with its attack ordered at a hostile creature `distance` away, its chain
/// raised to 1.5, its one attack clip of the fraction 0.5 at the node 5: the app, the hero, the
/// creature and the model's player.
fn ordered_at(distance: f32) -> (App, Entity, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<WorldTick>()
        .insert_resource(Dice(Rng::of(1, 2, 3)))
        .insert_resource(GameSpeed(1.25))
        .init_resource::<Assets<AnimationClip>>()
        .init_resource::<crate::motions::Factors>()
        .init_resource::<crate::motions::Releases>()
        .init_resource::<crate::under_cursor::UnderCursor>()
        .init_resource::<crate::crowd::Nearest>()
        .add_message::<fight::Hit>()
        .add_message::<crate::arrows::Loose>()
        .add_message::<crate::bolts::Fire>()
        .add_message::<crate::ai::Push>()
        .add_message::<crate::voices::Speak>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<crate::sfx::Gunfire>()
        .add_systems(Update, engage);
    let world = app.world_mut();
    let player = world
        .spawn((AnimationPlayer::default(), AnimationTransitions::new()))
        .id();
    let mut clips = Clips::played_by(player);
    clips.attacks = vec![(AnimationNodeIndex::new(5), Handle::default(), [0.5, 0.0])];
    world.insert_resource(clips);
    let mut mind = Mind::new(Vec3::ZERO, 1, (false, false), None, [70.0, 180.0], (76, 2));
    mind.side = 2;
    assert!(mind.hostile());
    let foe = world
        .spawn((
            GlobalTransform::from_translation(Vec3::X * distance),
            Health {
                current: 100,
                most: 100,
                level: 1,
            },
            mind,
        ))
        .id();
    let hero = world
        .spawn((
            Transform::default(),
            Body::standing(),
            Attack::ordered(foe),
            ShotChain(1.5),
        ))
        .id();
    (app, hero, foe, player)
}

/// The reach of the hero and the creature of [`ordered_at`].
fn reach() -> f32 {
    let mind = Mind::new(Vec3::ZERO, 1, (false, false), None, [70.0, 180.0], (76, 2));
    minds::reach_f32(minds::SIZE, mind.size())
}

/// One frame of `app`, a tick of the world's in it where `ticked`, and the messages of `M` that
/// it wrote.
fn frame<M: Message>(app: &mut App, ticked: bool) -> Vec<M> {
    app.world_mut().resource_mut::<WorldTick>().seconds = ticked.then_some(0.1);
    app.update();
    app.world_mut()
        .resource_mut::<Messages<M>>()
        .drain()
        .collect()
}

#[test]
fn a_click_on_a_foe_in_the_band_strikes_at_the_second_tick_after_the_order_and_speaks() {
    // docs/re/fight.md, "The hero's attack": with the target in the band, the AI's state 4 at
    // the click's tick, its sub-state 2 at the next, the strike at the one after; the attack's
    // first strike speaks; the melee's decision sets the chain back to 1.0 before the strike
    // ("The shots' chain", "What resets it").
    let (mut app, hero, _, _) = ordered_at(reach());
    let striking = |app: &App| app.world().get::<Striking>(hero).is_some();
    assert!(frame::<crate::voices::Speak>(&mut app, true).is_empty());
    assert!(!striking(&app));
    // Between the ticks the attack waits, with the shot chain not reset until melee decides.
    assert!(frame::<crate::voices::Speak>(&mut app, false).is_empty());
    assert!((app.world().get::<ShotChain>(hero).unwrap().0 - 1.5).abs() < 1e-6);
    assert!(frame::<crate::voices::Speak>(&mut app, true).is_empty());
    assert!(!striking(&app));
    // Melee decision (`0x4E1443`) resets `ShotChain` to 1.0 before `ComesOn` or striking.
    assert!((app.world().get::<ShotChain>(hero).unwrap().0 - 1.0).abs() < 1e-6);
    let spoken = frame::<crate::voices::Speak>(&mut app, true);
    assert!(striking(&app));
    assert_eq!(spoken.len(), 1);
    assert_eq!(spoken[0].speaker, hero);
    assert_eq!(spoken[0].group, crate::voices::ATTACK);
    assert!((app.world().get::<ShotChain>(hero).unwrap().0 - 1.0).abs() < 1e-6);
}

/// Seeks the hero's strike's clip of the node 5 to `share` of its length 1.0.
fn seek(app: &mut App, player: Entity, share: f32) {
    app.world_mut()
        .get_mut::<AnimationPlayer>(player)
        .unwrap()
        .animation_mut(AnimationNodeIndex::new(5))
        .unwrap()
        .seek_to(share);
}

/// The hero of [`ordered_at`] striking, its button held where `held`, at a creature
/// `distance` away, three ticks after its order.
fn striking_at(distance: f32, held: bool) -> (App, Entity, Entity, Entity) {
    let (mut app, hero, foe, player) = ordered_at(distance);
    for _ in 0..3 {
        frame::<crate::voices::Speak>(&mut app, true);
    }
    assert!(app.world().get::<Striking>(hero).is_some());
    app.world_mut().get_mut::<Attack>(hero).unwrap().held = held;
    (app, hero, foe, player)
}

#[test]
fn a_strike_hits_once_at_the_first_tick_past_its_fraction_within_1_5_times_its_band() {
    // docs/re/fight.md, "Melee: the AI's state 4" and "The hero's attack": its hit at the
    // action's step past the clip's fraction, landing on the target within 1.5 times its band's
    // upper bound, the reach and 45, the attack action's plain hit of its share.
    let (mut app, hero, foe, player) = striking_at(reach(), false);
    seek(&mut app, player, 0.4);
    assert!(frame::<fight::Hit>(&mut app, true).is_empty());
    seek(&mut app, player, 0.6);
    // Past the fraction, between the ticks: not yet.
    assert!(frame::<fight::Hit>(&mut app, false).is_empty());
    let hits = frame::<fight::Hit>(&mut app, true);
    assert_eq!(
        hits,
        [fight::Hit {
            attacker: hero,
            target: foe,
            share: 1.0,
            ranged: false,
            art: None,
            fixed: None,
            kind: fight::Kind::Plain,
            word: fight::Word::None,
            ward: false,
            object: false,
            weapon: None,
        }]
    );
    // One hit a swing of one weapon.
    seek(&mut app, player, 0.7);
    assert!(frame::<fight::Hit>(&mut app, true).is_empty());
    // A target beyond 1.5 times the band's upper bound at the hit's step: nothing lands.
    let (mut app, _, foe, player) = striking_at(reach(), false);
    app.world_mut()
        .entity_mut(foe)
        .insert(GlobalTransform::from_translation(
            Vec3::X * (minds::HERO_HITS_WITHIN * (reach() + 45.0) + 1.0),
        ));
    seek(&mut app, player, 0.6);
    assert!(frame::<fight::Hit>(&mut app, true).is_empty());
}

#[test]
fn a_guns_shot_within_the_reach_strikes_no_melee_hit_at_its_fraction() {
    // docs/re/fight.md, "A gun's shot": the shot strikes once, as its clip begins, near and far
    // (#5806); its clip's fraction takes no swing's hit, whatever the distance.
    let (mut app, hero, _, player) = ordered_at(reach());
    app.world_mut()
        .entity_mut(hero)
        .insert(crate::fight::Holding(opensacred_rules::fight::Holds {
            weapon: true,
            ranged: true,
            gun: true,
            ..Default::default()
        }));
    for _ in 0..3 {
        frame::<crate::voices::Speak>(&mut app, true);
    }
    assert!(app.world().get::<Striking>(hero).is_some());
    frame::<crate::sfx::Blow>(&mut app, false);
    seek(&mut app, player, 0.6);
    let world = app.world_mut();
    world.resource_mut::<WorldTick>().seconds = Some(0.1);
    app.update();
    let world = app.world_mut();
    let hits: Vec<fight::Hit> = world
        .resource_mut::<Messages<fight::Hit>>()
        .drain()
        .collect();
    let blows: Vec<crate::sfx::Blow> = world
        .resource_mut::<Messages<crate::sfx::Blow>>()
        .drain()
        .collect();
    assert!(hits.is_empty(), "{hits:?}");
    assert!(blows.is_empty(), "{blows:?}");
    // Its strikes counted on, by which a held shot goes on at its clip's end.
    assert_eq!(app.world().get::<Striking>(hero).map(|s| s.struck), Some(1));
}

#[test]
fn a_held_button_chains_the_next_strike_as_the_clip_has_its_turn_left_with_no_line() {
    // docs/re/fight.md, "The hero's attack": held, the next strike starts as the current one's
    // hits are struck and its clip has the turn to the next left, at any frame; the strikes it
    // chains do not speak.
    let (mut app, hero, _, player) = striking_at(reach(), true);
    seek(&mut app, player, 0.6);
    assert_eq!(frame::<fight::Hit>(&mut app, true).len(), 1);
    // More than the turn left: it plays on.
    seek(&mut app, player, 0.6);
    frame::<crate::voices::Speak>(&mut app, false);
    let struck = |app: &App| app.world().get::<Striking>(hero).map(|s| s.struck);
    assert_eq!(struck(&app), Some(1));
    // Its turn left, between the ticks: the next strike, its hits to come, and no line.
    seek(&mut app, player, 0.99);
    assert!(frame::<crate::voices::Speak>(&mut app, false).is_empty());
    assert_eq!(struck(&app), Some(0));
    let played = app.world().get::<AnimationPlayer>(player).unwrap();
    assert!(
        played
            .animation(AnimationNodeIndex::new(5))
            .is_some_and(|active| active.seek_time() < 0.01)
    );
}

/// The app of [`aim`]: a camera over the ground, the cursor at the screen's middle, a creature
/// under it, hostile where `hostile`, and the hero standing: the app, the hero and the creature.
fn aiming(hostile: bool) -> (App, Entity, Entity) {
    use bevy::camera::CameraProjection;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<Aim>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(crate::hud::Pointer(Some(Vec2::new(400.0, 300.0))))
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
            Transform::from_xyz(0.0, 1_000.0, 0.0).looking_at(Vec3::ZERO, Vec3::Z),
        ),
    ));
    let mut mind = Mind::new(Vec3::ZERO, 1, (false, false), None, [70.0, 180.0], (76, 2));
    mind.side = if hostile { 2 } else { minds::HEROES };
    let creature = world
        .spawn((
            mind,
            Health {
                current: 100,
                most: 100,
                level: 1,
            },
        ))
        .id();
    world.insert_resource(crate::under_cursor::UnderCursor(Some(creature)));
    let hero = world.spawn((Transform::default(), Body::standing())).id();
    (app, hero, creature)
}

/// A frame of `app` with the left button pressed in it where `press`, released where `release`.
fn click(app: &mut App, press: bool, release: bool) {
    let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    buttons.clear();
    if press {
        buttons.press(MouseButton::Left);
    }
    if release {
        buttons.release(MouseButton::Left);
    }
    app.update();
}

#[test]
fn a_left_click_on_a_hostile_creature_sends_the_hero_at_it_while_the_button_is_held() {
    // docs/re/fight.md, "The hero's attack": a left click on a creature alive and hostile to the
    // hero takes the state 4 at it; one click strikes once, a held button strikes on.
    let (mut app, hero, foe) = aiming(true);
    click(&mut app, true, false);
    let attack = |app: &App| {
        let attack = app.world().get::<Attack>(hero)?;
        Some((attack.target, attack.held, attack.at_once, attack.ends))
    };
    assert_eq!(attack(&app), Some((Some(foe), true, false, false)));
    assert!(app.world().resource::<Aim>().0);
    assert_eq!(
        app.world().get::<Attack>(hero).unwrap().phase,
        Phase::Ordered
    );
    // Held, then released: it goes on, its button no longer held.
    click(&mut app, false, false);
    assert_eq!(attack(&app), Some((Some(foe), true, false, false)));
    click(&mut app, false, true);
    assert_eq!(attack(&app), Some((Some(foe), false, false, false)));
    assert!(!app.world().resource::<Aim>().0);
    // A click on the same target goes on with its attack, which spoke at its first strike.
    app.world_mut().get_mut::<Attack>(hero).unwrap().spoke = true;
    click(&mut app, true, true);
    assert!(app.world().get::<Attack>(hero).unwrap().spoke);
    // A click on no creature ends it once its strike ends.
    app.world_mut()
        .insert_resource(crate::under_cursor::UnderCursor(None));
    click(&mut app, true, true);
    assert_eq!(attack(&app), Some((Some(foe), false, false, true)));
    // A creature that is no foe takes no attack.
    let (mut app, hero, _) = aiming(false);
    click(&mut app, true, false);
    assert!(app.world().get::<Attack>(hero).is_none());
    assert!(!app.world().resource::<Aim>().0);
}

#[test]
fn a_hero_holding_the_bit_0x10_loses_its_click_on_a_foe() {
    // docs/re/ai.md, "The bit `0x10` of `+0x200`": the event 7 is dropped, not kept.
    let (mut app, hero, foe) = aiming(true);
    app.world_mut().entity_mut(hero).insert(crate::hero::Deaf);
    click(&mut app, true, true);
    assert!(app.world().get::<Attack>(hero).is_none());
    // The press went to no walk either.
    assert!(app.world().resource::<Aim>().0);
    // An attack under way keeps on, its target the same: a press on the ground ends it no more.
    app.world_mut()
        .entity_mut(hero)
        .remove::<crate::hero::Deaf>();
    click(&mut app, true, true);
    app.world_mut().entity_mut(hero).insert(crate::hero::Deaf);
    app.world_mut()
        .insert_resource(crate::under_cursor::UnderCursor(None));
    click(&mut app, true, true);
    let attack = app.world().get::<Attack>(hero).expect("its attack");
    assert_eq!((attack.target, attack.ends), (Some(foe), false));
}

#[test]
fn the_heros_melee_comes_on_at_a_foe_on_another_level_and_strikes_on_its_level() {
    // docs/re/fight.md, "Across a building's levels": the melee strikes on its target's layer and
    // floor alone, else it comes on, its walk onto the target's level, through the door (#4379).
    let floor = Some((0, 0, 1));
    let (mut app, hero, foe, _) = ordered_at(reach());
    app.world_mut()
        .entity_mut(foe)
        .insert(crate::crowd::InTheWay::of(0, 0, floor));
    let striking = |app: &App| app.world().get::<Striking>(hero).is_some();
    // The hero on the ground, its foe on the floor 1 above within its band in the plane: at its
    // decision it comes on onto the foe's floor, and strikes not.
    for _ in 0..3 {
        frame::<crate::voices::Speak>(&mut app, true);
        assert!(!striking(&app));
    }
    assert!(app.world().get::<Body>(hero).unwrap().ordered());
    assert_eq!(
        app.world().get::<Attack>(hero).unwrap().phase,
        Phase::ComesOn
    );
    // Between the ticks its way does not stop at the band.
    frame::<crate::voices::Speak>(&mut app, false);
    assert!(app.world().get::<Body>(hero).unwrap().ordered());
    // Once it stands on that floor, already in sub-state 2 (`Phase::ComesOn`), it strikes at the
    // very next tick (`0x4E4536`–`0x4E46C0`, `0x4E4953`).
    app.world_mut()
        .entity_mut(hero)
        .insert(Body::standing_on(floor));
    let ticks = (1..=3)
        .find(|_| {
            frame::<crate::voices::Speak>(&mut app, true);
            striking(&app)
        })
        .unwrap();
    assert_eq!(ticks, 1);
}

#[test]
fn melee_come_on_keeps_running_through_outer_band_between_ticks_and_strikes_at_once_on_tick() {
    // docs/re/fight.md, "Where a creature that comes on stops" (`0x4E207D`, `0x5987E8`,
    // `0x4E4536`–`0x4E46C0`): coming on keeps running between ticks inside `R..=R+45` (stopping
    // only strictly nearer than `R` while keeping its gait clip), and strikes at once on the
    // first world tick within `R + 45` with no extra `InBand` wait tick.
    let r = reach();
    let (mut app, hero, foe, _) = ordered_at(r + 60.0);
    app.world_mut().get_mut::<Attack>(hero).unwrap().phase = Phase::ComesOn;
    let mut body = Body::moving_with(hero::Gait::Run);
    body.send(Vec3::X * (r + 60.0));
    app.world_mut().entity_mut(hero).insert(body);
    app.world_mut().run_system_once(hero::take_orders).unwrap();
    assert!(app.world().get::<Body>(hero).unwrap().target().is_some());

    // Between ticks at `R + 40` (just inside `R + 45`, still `>= R`): walk does NOT stop.
    *app.world_mut().get_mut::<GlobalTransform>(foe).unwrap() =
        GlobalTransform::from_translation(Vec3::X * (r + 40.0));
    frame::<crate::voices::Speak>(&mut app, false);
    assert!(app.world().get::<Body>(hero).unwrap().target().is_some());
    assert!(!app.world().get::<Body>(hero).unwrap().is_stopping());
    assert!(app.world().get::<Striking>(hero).is_none());

    // Even at exact `R` between ticks: strict `< R` does not stop it yet.
    *app.world_mut().get_mut::<GlobalTransform>(foe).unwrap() =
        GlobalTransform::from_translation(Vec3::X * r);
    frame::<crate::voices::Speak>(&mut app, false);
    assert!(app.world().get::<Body>(hero).unwrap().target().is_some());
    assert!(!app.world().get::<Body>(hero).unwrap().is_stopping());

    // At the world tick, even if the retreating archer moved back out to `R + 44` (`<= R + 45`),
    // the hero strikes immediately in that tick without waiting in `Phase::InBand`.
    *app.world_mut().get_mut::<GlobalTransform>(foe).unwrap() =
        GlobalTransform::from_translation(Vec3::X * (r + 44.0));
    let spoken = frame::<crate::voices::Speak>(&mut app, true);
    assert!(app.world().get::<Striking>(hero).is_some());
    assert_eq!(spoken.len(), 1);
}

#[test]
fn melee_come_on_stopping_nearer_than_reach_keeps_gait_clip_and_pushes_on_tick() {
    // `0x5987E8`–`0x5989C1`: arriving strictly nearer than `R` between ticks stops advancing
    // (`target = None`) while keeping the gait clip (`stopping = Some`), so `body.moving()`
    // stays `Some` for `hero_pushes` and the next tick strikes at once.
    let r = reach();
    let (mut app, hero, foe, _) = ordered_at(r - 20.0);
    app.world_mut().get_mut::<Attack>(hero).unwrap().phase = Phase::ComesOn;
    let mut body = Body::moving_with(hero::Gait::Run);
    body.send(Vec3::X * (r - 20.0));
    app.world_mut().entity_mut(hero).insert(body);
    app.world_mut().run_system_once(hero::take_orders).unwrap();

    // Non-tick frame at `R - 20 < R`: clears `target`, sets `stopping`, keeps `moving`.
    frame::<crate::ai::Push>(&mut app, false);
    let body = app.world().get::<Body>(hero).unwrap();
    assert!(body.target().is_none());
    assert!(body.is_stopping());
    assert!(body.moving().is_some());
    assert!(app.world().get::<Striking>(hero).is_none());

    // Next world tick: pushes foe back to `R - 15` and strikes immediately.
    let pushes = frame::<crate::ai::Push>(&mut app, true);
    assert_eq!(pushes.len(), 1);
    assert_eq!(pushes[0].creature, foe);
    assert!(app.world().get::<Striking>(hero).is_some());
}

#[test]
fn clicking_a_foe_while_chasing_preserves_comes_on_phase() {
    // `0x52FD8F`–`0x52FDE3`: re-clicking a hostile target while already in AI state 4 updates
    // the target without resetting sub-state back to `Phase::Ordered`.
    let (mut app, hero, foe) = aiming(true);
    click(&mut app, true, true);
    app.world_mut().get_mut::<Attack>(hero).unwrap().phase = Phase::ComesOn;
    click(&mut app, true, true);
    let attack = app.world().get::<Attack>(hero).unwrap();
    assert_eq!(attack.target, Some(foe));
    assert_eq!(attack.phase, Phase::ComesOn);
}

/// The hero of [`ordered_at`] at a creature `distance` away, holding the Seraphim's effects
/// `effects`, its shots' clips the railgun's at the node 6 and the BFG's at the node 7, each of
/// the fractions 0.3 and 0.6, shooting three ticks after its order; and the node its clip plays.
fn shooting_at(distance: f32, effects: &[u32]) -> (App, Entity, Entity, AnimationNodeIndex) {
    let (mut app, hero, _, player) = ordered_at(distance);
    let node = AnimationNodeIndex::new;
    app.world_mut().resource_mut::<Clips>().bolts = [
        Some((node(6), Handle::default(), [0.3, 0.6])),
        Some((node(7), Handle::default(), [0.3, 0.6])),
    ];
    let mut held = crate::effects::Effects::default();
    for &effect in effects {
        held.add(opensacred_rules::fight::Effect::new(effect, 1.0), 30.0);
    }
    app.world_mut().entity_mut(hero).insert(held);
    for _ in 0..3 {
        frame::<crate::voices::Speak>(&mut app, true);
    }
    let main = app
        .world()
        .get::<AnimationTransitions>(player)
        .and_then(AnimationTransitions::get_main_animation)
        .unwrap_or(node(0));
    (app, hero, player, main)
}

#[test]
fn with_both_bolts_effects_her_shot_plays_the_staffs_clip_and_looses_the_railguns_two_bolts() {
    // docs/re/arts.md, "Her shots with 1018's and 1019's effects" (#5373): the clip the effect
    // 16's, the bolts the effect 17's, at any distance.
    for distance in [100.0, 300.0] {
        let (mut app, hero, player, main) = shooting_at(distance, &[BFG, RAILGUN]);
        let striking = app
            .world()
            .get::<Striking>(hero)
            .map(|striking| striking.bolt);
        assert_eq!(striking, Some(Some(Bolt::Bfg)), "{distance}");
        assert_eq!(main, AnimationNodeIndex::new(7), "{distance}");
        app.world_mut()
            .get_mut::<AnimationPlayer>(player)
            .unwrap()
            .animation_mut(main)
            .unwrap()
            .seek_to(0.35);
        let fired = frame::<crate::bolts::Fire>(&mut app, true);
        assert_eq!(
            fired
                .iter()
                .map(|fire| (fire.bolt, fire.only))
                .collect::<Vec<_>>(),
            [(Bolt::Railgun, Some(0))],
            "{distance}"
        );
    }
    // With the effect 16 alone and no staff in her hand, beyond 200 her shot looses nothing.
    let (mut app, hero, player, main) = shooting_at(300.0, &[BFG]);
    assert_eq!(
        app.world()
            .get::<Striking>(hero)
            .map(|striking| striking.bolt),
        Some(Some(Bolt::Bfg))
    );
    app.world_mut()
        .get_mut::<AnimationPlayer>(player)
        .unwrap()
        .animation_mut(main)
        .unwrap()
        .seek_to(0.35);
    assert!(frame::<crate::bolts::Fire>(&mut app, true).is_empty());
}

#[test]
fn a_combat_arts_shot_ends_with_the_combos_runners_call_and_an_attack_without() {
    // docs/re/arts.md, "A step's ends" (#5622): the order's sub-state 1 calls the runner at the
    // shot's end (`0x4FDAC8`).
    let mut world = World::new();
    let special = crate::arrows::Special {
        art: 1061,
        level: 1,
        factor: 1.0,
        seconds: None,
        count: 3,
    };
    let [shooter, striker] =
        std::array::from_fn(|_| world.spawn(Attack::ordered(Entity::PLACEHOLDER)).id());
    world
        .run_system_once(move |mut commands: Commands| {
            ended(
                &mut commands,
                shooter,
                &Attack::shot(Entity::PLACEHOLDER, special),
            );
            ended(
                &mut commands,
                striker,
                &Attack::ordered(Entity::PLACEHOLDER),
            );
        })
        .unwrap();
    let called = |hero| world.get::<crate::making::Called>(hero).is_some();
    assert!(called(shooter) && !called(striker));
    assert!(world.get::<Attack>(shooter).is_none() && world.get::<Attack>(striker).is_none());
}

#[test]
fn bow_speaks_attack_on_every_arrow_release_while_guns_and_bolts_speak_none() {
    // Bow: no ATTACK voice at shot clip start; speaks on every arrow release, including chained.
    let (mut app, hero, _, player) = ordered_at(reach());
    app.world_mut()
        .entity_mut(hero)
        .insert(crate::fight::Holding(opensacred_rules::fight::Holds {
            weapon: true,
            ranged: true,
            gun: false,
            ..Default::default()
        }));
    app.world_mut().get_mut::<Attack>(hero).unwrap().held = true;
    let mut start_speaks = Vec::new();
    for _ in 0..3 {
        start_speaks.extend(frame::<crate::voices::Speak>(&mut app, true));
    }
    assert!(app.world().get::<Striking>(hero).is_some());
    assert!(start_speaks.is_empty(), "{start_speaks:?}");

    // First arrow release emits ATTACK and Blow::Shot.
    seek(&mut app, player, 0.6);
    let speaks = frame::<crate::voices::Speak>(&mut app, true);
    assert_eq!(
        speaks,
        [crate::voices::Speak {
            speaker: hero,
            group: crate::voices::ATTACK,
        }]
    );
    // Advance past shot end ticks to chain second held bow shot.
    seek(&mut app, player, 0.99);
    for _ in 0..3 {
        assert!(frame::<crate::voices::Speak>(&mut app, true).is_empty());
    }
    // Second chained bow release speaks ATTACK again.
    seek(&mut app, player, 0.6);
    let chained = frame::<crate::voices::Speak>(&mut app, true);
    assert_eq!(
        chained,
        [crate::voices::Speak {
            speaker: hero,
            group: crate::voices::ATTACK,
        }]
    );

    // Gun: never speaks ATTACK at start or across clip fraction.
    let (mut app, hero, _, player) = ordered_at(reach());
    app.world_mut()
        .entity_mut(hero)
        .insert(crate::fight::Holding(opensacred_rules::fight::Holds {
            weapon: true,
            ranged: true,
            gun: true,
            ..Default::default()
        }));
    for _ in 0..3 {
        assert!(frame::<crate::voices::Speak>(&mut app, true).is_empty());
    }
    seek(&mut app, player, 0.6);
    assert!(frame::<crate::voices::Speak>(&mut app, true).is_empty());

    // Bolts: never speaks ATTACK at start or bolt launch.
    let (mut app, _, player, main) = shooting_at(300.0, &[RAILGUN]);
    assert!(frame::<crate::voices::Speak>(&mut app, false).is_empty());
    app.world_mut()
        .get_mut::<AnimationPlayer>(player)
        .unwrap()
        .animation_mut(main)
        .unwrap()
        .seek_to(0.35);
    assert!(frame::<crate::voices::Speak>(&mut app, true).is_empty());
}

#[test]
fn melee_swing_and_hit_suppressed_when_target_changes_floor_mid_swing() {
    let (mut app, _, foe, player) = striking_at(reach(), false);
    // Target moves to another floor mid-swing before the hit fraction.
    app.world_mut()
        .entity_mut(foe)
        .insert(crate::crowd::InTheWay::of(0, 0, Some((0, 0, 1))));
    seek(&mut app, player, 0.6);
    let world = app.world_mut();
    world.resource_mut::<WorldTick>().seconds = Some(0.1);
    app.update();
    let world = app.world_mut();
    let blows: Vec<crate::sfx::Blow> = world
        .resource_mut::<Messages<crate::sfx::Blow>>()
        .drain()
        .collect();
    let hits: Vec<fight::Hit> = world
        .resource_mut::<Messages<fight::Hit>>()
        .drain()
        .collect();
    assert!(blows.is_empty(), "{blows:?}");
    assert!(hits.is_empty(), "{hits:?}");
}

#[test]
fn mounted_melee_and_ranged_strikes_turn_mount_on_each_tick() {
    for ranged in [false, true] {
        let (mut app, hero, foe, _) = striking_at(reach(), false);
        if ranged {
            app.world_mut()
                .entity_mut(hero)
                .insert(crate::fight::Holding(opensacred_rules::fight::Holds {
                    weapon: true,
                    ranged: true,
                    ..Default::default()
                }));
        }
        let horse = app
            .world_mut()
            .spawn((
                GlobalTransform::default(),
                Health {
                    current: 100,
                    most: 100,
                    level: 1,
                },
                Mind::new(
                    Vec3::ZERO,
                    0,
                    (false, false),
                    None,
                    [100.0, 200.0],
                    (550, 4),
                ),
            ))
            .id();
        app.world_mut()
            .entity_mut(hero)
            .insert(crate::riding::Seat::Riding {
                horse,
                speeds: [100.0, 200.0],
                offset: Vec3::ZERO,
            });
        // Move target across ticks while `Striking` plays (`0x4E65D5`, `0x4DD7CC`).
        for moved in [Vec3::new(0.0, 0.0, 80.0), Vec3::new(-80.0, 0.0, 40.0)] {
            *app.world_mut().get_mut::<GlobalTransform>(foe).unwrap() =
                GlobalTransform::from_translation(moved);
            app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
            app.update();
            let turn = if ranged {
                opensacred_rules::horses::MountTurn::Shot
            } else {
                opensacred_rules::horses::MountTurn::Strike
            };
            let expected = crate::riding::mount_facing(moved, turn, (0, 550)).unwrap();
            let actual = app.world().get::<Transform>(hero).unwrap().rotation;
            assert!(
                actual.dot(expected).abs() > 0.999,
                "ranged={ranged} moved={moved:?} actual={actual:?} expected={expected:?}"
            );
        }
    }
}

#[test]
fn mounted_hero_melee_reach_uses_hero_size_not_horse_size() {
    // docs/re/horses.md, "Fighting from horseback" (`0x4DBC60`): melee reach from horseback uses
    // the rider's own size (`hero::Size`), never `horses::SIZE` (`130`).
    let (mut app, hero, foe, _) = ordered_at(145.0);
    // Mounted Wood Elf (`size = 70`) against a foe of size `100` (goblin 76 -> 100): real strike
    // band upper bound is `(70 + 100) / 2 + 45 = 130`, whereas horse size 130 would wrongly reach
    // `(130 + 100) / 2 + 45 = 160`.
    let horse = app.world_mut().spawn_empty().id();
    app.world_mut().entity_mut(hero).insert((
        crate::hero::Size(70),
        crate::riding::Seat::Riding {
            horse,
            speeds: [100.0, 200.0],
            offset: Vec3::ZERO,
        },
    ));
    app.world_mut().get_mut::<Attack>(hero).unwrap().phase = Phase::Deciding;
    app.world_mut().get_mut::<Mind>(foe).unwrap().creature = 1;
    assert_eq!(app.world().get::<Mind>(foe).unwrap().size(), 100);
    frame::<crate::voices::Speak>(&mut app, true);
    assert_eq!(
        app.world().get::<Attack>(hero).unwrap().phase,
        Phase::ComesOn
    );
    assert!(app.world().get::<Striking>(hero).is_none());
}

#[test]
fn dwarf_opening_class_2_strike_uses_active_speed_for_chain_timing() {
    // Dwarf (creature 8) holding class 2 plays his opening strike at `strike_clip_share = 0.65`
    // (`0x4E5229`). With `GameSpeed(1.25)` and `rate = 1.0`, `active.speed() = 0.8125`.
    // At `length = 1.18` and `seek_time = 1.18 - 0.25 * 0.8125 = 0.976875`, true remaining time is
    // `0.25 s` (> `0.2 s` blend), whereas dividing by `speed.0 * rate * factor = 1.25` wrongly
    // gave `0.1625 s` (< `0.2 s`) and chained early (#6756).
    let (mut app, hero, foe, player) = ordered_at(reach() - 10.0);
    app.world_mut().entity_mut(hero).insert((
        crate::fight::Holding(opensacred_rules::fight::Holds {
            class: 2,
            weapon: true,
            ..Default::default()
        }),
        Attack {
            target: Some(foe),
            point: Vec3::ZERO,
            at_once: false,
            ends: false,
            held: true,
            asked: true,
            spoke: false,
            phase: Phase::InBand,
            special: None,
            goes_on: false,
        },
        Striking {
            node: AnimationNodeIndex::new(5),
            length: 1.18,
            factor: 1.0,
            fractions: [0.5, 0.0],
            release: None,
            struck: 1,
            loosed: false,
            bolt: None,
            rate: 0.8125,
            resume: false,
            after: None,
            over: false,
        },
    ));
    let mut anim = app.world_mut().get_mut::<AnimationPlayer>(player).unwrap();
    let active = anim.start(AnimationNodeIndex::new(5));
    active.set_speed(0.8125);
    active.seek_to(1.18 - 0.25 * 0.8125);
    frame::<fight::Hit>(&mut app, true);
    // True `left = 0.25 s > 0.2 s`: must NOT chain early (stays on same `Striking`, `struck == 1`).
    assert_eq!(app.world().get::<Striking>(hero).unwrap().struck, 1);

    // Once true remaining time drops to `0.15 s <= 0.2 s`, the next strike chains cleanly (`struck == 0`).
    app.world_mut()
        .get_mut::<AnimationPlayer>(player)
        .unwrap()
        .animation_mut(AnimationNodeIndex::new(5))
        .unwrap()
        .seek_to(1.18 - 0.15 * 0.8125);
    frame::<fight::Hit>(&mut app, true);
    assert_eq!(app.world().get::<Striking>(hero).unwrap().struck, 0);
}

#[test]
fn clicking_a_mounted_foes_horse_redirects_attack_to_its_rider_and_ignores_hero_mount() {
    use bevy::camera::CameraProjection as _;

    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<crate::hud::Pointer>()
        .init_resource::<crate::under_cursor::UnderCursor>()
        .init_resource::<Aim>()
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
            Transform::from_xyz(0.0, 1_000.0, 0.0).looking_at(Vec3::ZERO, Vec3::Z),
        ),
    ));
    let hero = world.spawn((Transform::default(), Body::standing())).id();
    let mut hostile = Mind::new(Vec3::ZERO, 0, (true, false), None, [70.0, 180.0], (279, 0));
    hostile.provoked = true;
    let rider = world
        .spawn((
            hostile,
            Health {
                current: 100,
                most: 100,
                level: 1,
            },
        ))
        .id();
    let foe_horse = world
        .spawn((
            Mind::new(Vec3::ZERO, 0, (false, true), None, [70.0, 180.0], (56, 4)),
            Health {
                current: 100,
                most: 100,
                level: 1,
            },
            crate::riding::Ridden::by(rider, None),
        ))
        .id();
    let hero_horse = world
        .spawn((
            Mind::new(Vec3::ZERO, 0, (false, true), None, [70.0, 180.0], (56, 4)),
            Health {
                current: 100,
                most: 100,
                level: 1,
            },
            crate::riding::Ridden::by(hero, None),
        ))
        .id();

    world.resource_mut::<crate::hud::Pointer>().0 = Some(Vec2::new(400.0, 300.0));
    world.resource_mut::<crate::under_cursor::UnderCursor>().0 = Some(foe_horse);
    world
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    assert_eq!(
        app.world().get::<Attack>(hero).and_then(|a| a.target),
        Some(rider)
    );

    // Clicking the hero's own ridden horse does not target the hero.
    app.world_mut().entity_mut(hero).remove::<Attack>();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset_all();
    app.world_mut()
        .resource_mut::<crate::under_cursor::UnderCursor>()
        .0 = Some(hero_horse);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    assert!(app.world().get::<Attack>(hero).is_none());
}

#[test]
fn dual_pistol_opening_gun_strike_uses_holding_share_half() {
    // #7287: opening `gun_strike` must pass `holding.0.share()` (`0.5` for dual pistols), not
    // the shadowed `strike_clip_share` (`1.0`).
    let (mut app, hero, foe, _) = ordered_at(200.0);
    app.world_mut().insert_resource(walled());
    *app.world_mut().get_mut::<Transform>(hero).unwrap() =
        Transform::from_translation(at_cell(5.0, 5.0));
    *app.world_mut().get_mut::<GlobalTransform>(foe).unwrap() =
        GlobalTransform::from_translation(at_cell(9.0, 5.0));
    app.world_mut()
        .entity_mut(hero)
        .insert(crate::fight::Holding(opensacred_rules::fight::Holds {
            weapon: true,
            ranged: true,
            gun: true,
            two: true,
            class: opensacred_rules::fight::TWO_WEAPONS_CLASS,
            ..Default::default()
        }));
    let arm = app.world_mut().spawn(ChildOf(hero)).id();
    app.world_mut().spawn((
        Name::new("Canon_fx01"),
        GlobalTransform::from_translation(Vec3::Y * 100.0),
        ChildOf(arm),
    ));
    // Tick 1: Ordered -> Deciding; Tick 2: Deciding -> InBand; Tick 3: fires opening gun strike.
    assert!(frame::<fight::Hit>(&mut app, true).is_empty());
    assert!(frame::<fight::Hit>(&mut app, true).is_empty());
    let hits = frame::<fight::Hit>(&mut app, true);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].share, 0.5);
    assert!(hits[0].ranged);
}

#[test]
fn attack_edge_cases_ctrl_click_bow_art_retarget_chain_reset_and_spoke() {
    // #7288(b): click during active bow art (`special.is_some()`) preserves `special`, and ground
    // Ctrl-click during playing melee swing does not overwrite `attack.target`.
    let (mut app, hero, foe) = aiming(true);
    let special = crate::arrows::Special {
        art: 1061,
        level: 1,
        factor: 1.0,
        seconds: None,
        count: 3,
    };
    app.world_mut()
        .entity_mut(hero)
        .insert(Attack::shot(foe, special));
    click(&mut app, true, true);
    assert_eq!(
        app.world().get::<Attack>(hero).unwrap().special,
        Some(special)
    );

    // Ground Ctrl-click while melee swing is playing preserves `attack.target`.
    app.world_mut().entity_mut(hero).insert((
        Attack::ordered(foe),
        Striking {
            node: AnimationNodeIndex::new(5),
            length: 1.0,
            factor: 1.0,
            fractions: [0.5, 0.0],
            release: None,
            struck: 0,
            loosed: false,
            bolt: None,
            rate: 1.0,
            resume: false,
            after: None,
            over: false,
        },
    ));
    app.world_mut()
        .resource_mut::<crate::under_cursor::UnderCursor>()
        .0 = None;
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ControlLeft);
    click(&mut app, true, true);
    assert_eq!(app.world().get::<Attack>(hero).unwrap().target, Some(foe));

    // #7288(d): melee `Phase::Deciding -> Phase::ComesOn` resets `ShotChain` to `1.0`.
    let (mut app, hero, _, _) = ordered_at(reach() + 200.0);
    frame::<fight::Hit>(&mut app, true);
    assert!((app.world().get::<ShotChain>(hero).unwrap().0 - 1.5).abs() < 1e-6);
    frame::<fight::Hit>(&mut app, true);
    assert_eq!(
        app.world().get::<Attack>(hero).unwrap().phase,
        Phase::ComesOn
    );
    assert!((app.world().get::<ShotChain>(hero).unwrap().0 - 1.0).abs() < 1e-6);

    // #7288(a): mid-shot Ctrl-click on a living hostile fires the queued shot instead of ending.
    let (mut app, hero, foe, player) = ordered_at(200.0);
    app.world_mut()
        .entity_mut(hero)
        .insert(crate::fight::Holding(opensacred_rules::fight::Holds {
            weapon: true,
            ranged: true,
            ..Default::default()
        }));
    for _ in 0..3 {
        frame::<crate::arrows::Loose>(&mut app, true);
    }
    seek(&mut app, player, 0.6);
    assert_eq!(frame::<crate::arrows::Loose>(&mut app, true).len(), 1);
    {
        let mut attack = app.world_mut().get_mut::<Attack>(hero).unwrap();
        attack.at_once = true;
        attack.asked = true;
        attack.held = false;
        attack.target = Some(foe);
    }
    // Tick 1 after arrow (`after == 1`): still playing.
    frame::<crate::arrows::Loose>(&mut app, true);
    assert!(!app.world().get::<Striking>(hero).unwrap().over);
    // Tick 2 after arrow (`after == 2`): shot ends (`over = true`) yet keeps `Attack` alive at
    // `Phase::Ordered` for the queued Ctrl-click instead of dropping it via `attack_ends(true, ...)`.
    frame::<crate::arrows::Loose>(&mut app, true);
    assert!(app.world().get::<Striking>(hero).unwrap().over);
    assert_eq!(
        app.world().get::<Attack>(hero).map(|a| (a.phase, a.asked)),
        Some((Phase::Ordered, true))
    );
    // Subsequent ticks consume the queued Ctrl-click and start the new shot (`asked = false`).
    for _ in 0..3 {
        frame::<crate::arrows::Loose>(&mut app, true);
    }
    assert!(app.world().get::<Attack>(hero).is_some());
    assert!(app.world().get::<Striking>(hero).is_some());
    assert!(!app.world().get::<Attack>(hero).unwrap().asked);

    // #7288(c): held shot cursor retargeting when old target dies sets `foe = true` and rotates on foot.
    let (mut app, hero, old_foe, player) = ordered_at(200.0);
    app.world_mut()
        .entity_mut(hero)
        .insert(crate::fight::Holding(opensacred_rules::fight::Holds {
            weapon: true,
            ranged: true,
            ..Default::default()
        }));
    for _ in 0..3 {
        frame::<crate::arrows::Loose>(&mut app, true);
    }
    seek(&mut app, player, 0.6);
    frame::<crate::arrows::Loose>(&mut app, true);
    let mut mind = Mind::new(Vec3::ZERO, 1, (false, false), None, [70.0, 180.0], (76, 2));
    mind.side = 2;
    let new_foe = app
        .world_mut()
        .spawn((
            GlobalTransform::from_translation(Vec3::Z * 200.0),
            Health {
                current: 100,
                most: 100,
                level: 1,
            },
            mind,
        ))
        .id();
    app.world_mut().get_mut::<Health>(old_foe).unwrap().current = 0;
    app.world_mut()
        .resource_mut::<crate::under_cursor::UnderCursor>()
        .0 = Some(new_foe);
    app.world_mut().get_mut::<Attack>(hero).unwrap().held = true;
    // Near end of clip (`left < 0.1 s`): retargets `new_foe`, turns toward +Z, and continues shooting.
    seek(&mut app, player, 0.96);
    frame::<crate::arrows::Loose>(&mut app, true);
    let attack = app.world().get::<Attack>(hero).expect("shot keeps going");
    assert_eq!(attack.target, Some(new_foe));
    let facing = app.world().get::<Transform>(hero).unwrap().rotation * Vec3::X;
    assert!(
        facing.z > 0.9,
        "hero should face new target along +Z, got {facing:?}"
    );

    // #7288(e): ground Ctrl-click during a bolt shot raises `ShotChain` (effect 16 fires beyond 200).
    let (mut app, hero, _, _) = shooting_at(300.0, &[BFG]);
    assert_eq!(
        app.world().get::<Striking>(hero).and_then(|s| s.bolt),
        Some(Bolt::Bfg)
    );
    {
        let mut attack = app.world_mut().get_mut::<Attack>(hero).unwrap();
        attack.phase = Phase::Ordered;
        attack.at_once = true;
        attack.target = None;
    }
    frame::<crate::bolts::Fire>(&mut app, true);
    assert!(app.world().get::<ShotChain>(hero).unwrap().0 > 1.55);

    // #7288(f): subsequent unchained strike resets `spoke = false` at `active.is_finished()` and
    // speaks `ATTACK` again.
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        bevy::animation::AnimationPlugin,
    ))
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_millis(150),
    ))
    .init_resource::<WorldTick>()
    .insert_resource(Dice(Rng::of(1, 2, 3)))
    .insert_resource(GameSpeed(1.25))
    .init_resource::<crate::motions::Factors>()
    .init_resource::<crate::motions::Releases>()
    .init_resource::<crate::under_cursor::UnderCursor>()
    .init_resource::<crate::crowd::Nearest>()
    .add_message::<fight::Hit>()
    .add_message::<crate::arrows::Loose>()
    .add_message::<crate::bolts::Fire>()
    .add_message::<crate::ai::Push>()
    .add_message::<crate::voices::Speak>()
    .add_message::<crate::sfx::Blow>()
    .add_message::<crate::sfx::Gunfire>()
    .add_systems(Update, engage);
    let mut clip = AnimationClip::default();
    clip.set_duration(0.2);
    let clip_handle = app
        .world_mut()
        .resource_mut::<Assets<AnimationClip>>()
        .add(clip);
    let mut graph = AnimationGraph::new();
    let root = graph.root;
    let node = graph.add_clip(clip_handle.clone(), 1.0, root);
    let graph_handle = app
        .world_mut()
        .resource_mut::<Assets<AnimationGraph>>()
        .add(graph);
    let mut anim_player = AnimationPlayer::default();
    anim_player.start(node);
    let player = app
        .world_mut()
        .spawn((
            anim_player,
            AnimationTransitions::new(),
            AnimationGraphHandle(graph_handle),
        ))
        .id();
    let mut clips = Clips::played_by(player);
    clips.attacks = vec![(node, clip_handle, [0.5, 0.0])];
    app.world_mut().insert_resource(clips);
    let mut mind = Mind::new(Vec3::ZERO, 1, (false, false), None, [70.0, 180.0], (76, 2));
    mind.side = 2;
    let foe = app
        .world_mut()
        .spawn((
            GlobalTransform::from_translation(Vec3::X * reach()),
            Health {
                current: 100,
                most: 100,
                level: 1,
            },
            mind,
        ))
        .id();
    let mut attack = Attack::ordered(foe);
    attack.spoke = true;
    attack.held = false;
    attack.asked = true;
    attack.phase = Phase::Deciding;
    let hero = app
        .world_mut()
        .spawn((
            Transform::default(),
            Body::standing(),
            attack,
            Striking {
                node,
                length: 1.0,
                factor: 1.0,
                fractions: [0.5, 0.0],
                release: None,
                struck: 1,
                loosed: false,
                bolt: None,
                rate: 1.0,
                resume: false,
                after: None,
                over: false,
            },
        ))
        .id();
    // Advance non-tick updates so `AnimationPlugin` completes the 0.2 s clip (`is_finished()`).
    for _ in 0..3 {
        frame::<crate::voices::Speak>(&mut app, false);
    }
    assert!(
        app.world()
            .get::<AnimationPlayer>(player)
            .unwrap()
            .animation(node)
            .unwrap()
            .is_finished()
    );
    let spoken = frame::<crate::voices::Speak>(&mut app, true);
    assert_eq!(
        spoken.len(),
        1,
        "subsequent unchained strike must speak again"
    );
    assert!(app.world().get::<Attack>(hero).unwrap().spoke);
}

#[test]
fn ranged_bolt_zero_fraction_railgun_two_bolts_and_gun_post_shot_end_ticks() {
    // #7289(a): bolt 1 with `fractions[0] = 0.0` looses immediately at `done = 0.0` (`looses`, not `0.5`).
    let (mut app, hero, _, player) = ordered_at(200.0);
    let node = AnimationNodeIndex::new;
    app.world_mut().resource_mut::<Clips>().bolts = [
        Some((node(6), Handle::default(), [0.0, 0.6])),
        Some((node(7), Handle::default(), [0.0, 0.6])),
    ];
    let mut held = crate::effects::Effects::default();
    held.add(opensacred_rules::fight::Effect::new(RAILGUN, 1.0), 30.0);
    app.world_mut().entity_mut(hero).insert(held);
    for _ in 0..3 {
        frame::<crate::bolts::Fire>(&mut app, true);
    }
    // Seek to 0.0: bolt 0 fires immediately (`0.0 >= 0.0`).
    app.world_mut()
        .get_mut::<AnimationPlayer>(player)
        .unwrap()
        .animation_mut(node(6))
        .unwrap()
        .seek_to(0.0);
    let fired = frame::<crate::bolts::Fire>(&mut app, true);
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].only, Some(0));

    // #7289(b): held Railgun with `struck == 1` (< 2) does NOT chain early before bolt 2.
    // `second_bolt_due(done, second)` fires when `1.0 - done <= second`; with `second = 0.02`,
    // `done = 0.95` has `left < 0.1 s` yet `1.0 - 0.95 = 0.05 > 0.02`, so bolt 2 is not due yet.
    app.world_mut().get_mut::<Attack>(hero).unwrap().held = true;
    app.world_mut().get_mut::<Striking>(hero).unwrap().fractions = [0.0, 0.02];
    app.world_mut()
        .get_mut::<AnimationPlayer>(player)
        .unwrap()
        .animation_mut(node(6))
        .unwrap()
        .seek_to(0.95);
    let _ = frame::<crate::bolts::Fire>(&mut app, true);
    assert_eq!(
        app.world().get::<Striking>(hero).unwrap().struck,
        1,
        "held Railgun must wait for 2nd bolt before chaining"
    );

    // #7289(c): unheld Railgun ends at tick 1 after 2nd bolt (`Bolt::Railgun.ends_after() == 1`).
    app.world_mut().get_mut::<Attack>(hero).unwrap().held = false;
    app.world_mut()
        .get_mut::<AnimationPlayer>(player)
        .unwrap()
        .animation_mut(node(6))
        .unwrap()
        .seek_to(0.99);
    let fired2 = frame::<crate::bolts::Fire>(&mut app, true);
    assert_eq!(fired2.len(), 1);
    assert_eq!(fired2[0].only, Some(1));
    assert!(app.world().get::<Attack>(hero).is_some());
    // Next tick (`after == 1`): ends unheld Railgun shot.
    frame::<crate::bolts::Fire>(&mut app, true);
    assert!(app.world().get::<Attack>(hero).is_none());
    assert!(app.world().get::<Striking>(hero).unwrap().over);

    // #7289(c): unheld gun ends at tick 2 after its clip passes fraction `a` (`0x4DE6BB`, `SHOT_ENDS_AFTER == 2`).
    let (mut app, hero, foe, player) = ordered_at(200.0);
    app.world_mut().insert_resource(walled());
    *app.world_mut().get_mut::<Transform>(hero).unwrap() =
        Transform::from_translation(at_cell(5.0, 5.0));
    *app.world_mut().get_mut::<GlobalTransform>(foe).unwrap() =
        GlobalTransform::from_translation(at_cell(9.0, 5.0));
    app.world_mut()
        .entity_mut(hero)
        .insert(crate::fight::Holding(opensacred_rules::fight::Holds {
            weapon: true,
            ranged: true,
            gun: true,
            ..Default::default()
        }));
    for _ in 0..3 {
        frame::<fight::Hit>(&mut app, true);
    }
    app.world_mut().get_mut::<Attack>(hero).unwrap().held = false;
    // Clip passes fraction 0.5 -> `due` sets `after = Some(0)`.
    seek(&mut app, player, 0.6);
    frame::<fight::Hit>(&mut app, true);
    assert!(app.world().get::<Attack>(hero).is_some());
    // Tick 1 after loose (`after = 1`): still alive.
    frame::<fight::Hit>(&mut app, true);
    assert!(app.world().get::<Attack>(hero).is_some());
    // Tick 2 after loose (`after = 2`): ends unheld gun shot.
    frame::<fight::Hit>(&mut app, true);
    assert!(app.world().get::<Attack>(hero).is_none());
    assert!(app.world().get::<Striking>(hero).unwrap().over);
}

#[test]
fn held_melee_retargets_living_hostile_under_cursor_chaining_near_and_pursuing_far() {
    // #7320 (`0x4E6D97`): when held melee's target dies, a living hostile under cursor chains
    // immediately if on same floor within `R + 30`, and switches to `Phase::Deciding` if farther.
    let make_foe = |world: &mut World, x: f32| {
        let mut mind = Mind::new(Vec3::ZERO, 1, (false, false), None, [70.0, 180.0], (76, 2));
        mind.side = 2;
        world
            .spawn((
                GlobalTransform::from_translation(Vec3::X * x),
                Health {
                    current: 100,
                    most: 100,
                    level: 1,
                },
                mind,
            ))
            .id()
    };

    // Near (`R + 20 < R + 30`): chains directly into next strike (`struck == 0`).
    let (mut app, hero, old_foe, player) = striking_at(reach(), true);
    seek(&mut app, player, 0.6);
    frame::<fight::Hit>(&mut app, true);
    let near_foe = make_foe(app.world_mut(), reach() + 20.0);
    app.world_mut().get_mut::<Health>(old_foe).unwrap().current = 0;
    app.world_mut()
        .resource_mut::<crate::under_cursor::UnderCursor>()
        .0 = Some(near_foe);
    seek(&mut app, player, 0.95);
    frame::<fight::Hit>(&mut app, false);
    assert_eq!(
        app.world().get::<Attack>(hero).unwrap().target,
        Some(near_foe)
    );
    assert_eq!(app.world().get::<Striking>(hero).unwrap().struck, 0);

    // Far (`R + 40 >= R + 30`): retargets `far_foe` and drops `Striking` into `Phase::Deciding`.
    let (mut app, hero, old_foe, player) = striking_at(reach(), true);
    seek(&mut app, player, 0.6);
    frame::<fight::Hit>(&mut app, true);
    let far_foe = make_foe(app.world_mut(), reach() + 40.0);
    app.world_mut().get_mut::<Health>(old_foe).unwrap().current = 0;
    app.world_mut()
        .resource_mut::<crate::under_cursor::UnderCursor>()
        .0 = Some(far_foe);
    seek(&mut app, player, 0.95);
    frame::<fight::Hit>(&mut app, false);
    let attack = app.world().get::<Attack>(hero).expect("pursuing far foe");
    assert_eq!(attack.target, Some(far_foe));
    assert_eq!(attack.phase, Phase::Deciding);
    assert!(app.world().get::<Striking>(hero).is_none());
}

#[test]
fn gun_strike_drops_hits_across_building_floors() {
    // #7290 (`0x4EA48A`): `gun_strike` returns `None` when shooter and target stand on different
    // building floors.
    let mut world = World::new();
    world.insert_resource(walled());
    let hero = world.spawn(GlobalTransform::default()).id();
    let arm = world.spawn(ChildOf(hero)).id();
    world.spawn((
        Name::new("Canon_fx01"),
        GlobalTransform::from_translation(Vec3::Y * 100.0),
        ChildOf(arm),
    ));
    let foe = world.spawn_empty().id();
    let same = world
        .run_system_once(move |sight: GunSight| {
            gun_strike(
                hero,
                (at_cell(5.0, 5.0), None),
                (Some(foe), Some(at_cell(9.0, 5.0)), None),
                1.0,
                &sight,
            )
        })
        .unwrap();
    let cross = world
        .run_system_once(move |sight: GunSight| {
            gun_strike(
                hero,
                (at_cell(5.0, 5.0), None),
                (Some(foe), Some(at_cell(9.0, 5.0)), Some((0, 0, 1))),
                1.0,
                &sight,
            )
        })
        .unwrap();
    assert!(same.is_some());
    assert!(cross.is_none());
}

#[test]
fn ranged_hero_shoots_where_standing_beyond_800_and_takes_one_tick_in_250_to_650_band() {
    // #7291 / #7600 (`0x4DC5FC`–`0x4DC627`, `0x4DC98D`–`0x4DC99D`): ranged hero never walks in
    // beyond 800; distances `250..=650` shoot on the decision tick (`0x4DC9A3`), nearer or farther
    // shoot on the next tick (`0x4DCB31` -> `0x4DC98D`) without walking.
    let make = |distance: f32| {
        let (mut app, hero, _foe, _player) = ordered_at(distance);
        app.world_mut()
            .entity_mut(hero)
            .insert(crate::fight::Holding(opensacred_rules::fight::Holds {
                weapon: true,
                ranged: true,
                ..Default::default()
            }));
        (app, hero)
    };

    // Beyond 800 (950): never walks (`ComesOn`), transitions `Ordered -> Deciding -> InBand -> shoots`.
    let (mut app, hero) = make(950.0);
    frame::<crate::arrows::Loose>(&mut app, true);
    assert_eq!(
        app.world().get::<Attack>(hero).unwrap().phase,
        Phase::Deciding
    );
    assert!(app.world().get::<Body>(hero).unwrap().target().is_none());
    frame::<crate::arrows::Loose>(&mut app, true);
    assert_eq!(
        app.world().get::<Attack>(hero).unwrap().phase,
        Phase::InBand
    );
    assert!(app.world().get::<Body>(hero).unwrap().target().is_none());
    assert!(app.world().get::<Striking>(hero).is_none());
    frame::<crate::arrows::Loose>(&mut app, true);
    assert!(app.world().get::<Striking>(hero).is_some());
    assert!(app.world().get::<Body>(hero).unwrap().target().is_none());

    // Inside `250..=650` (400): shoots immediately on the decision tick (`Ordered -> Deciding -> shoots`).
    let (mut app, hero) = make(400.0);
    frame::<crate::arrows::Loose>(&mut app, true);
    assert_eq!(
        app.world().get::<Attack>(hero).unwrap().phase,
        Phase::Deciding
    );
    frame::<crate::arrows::Loose>(&mut app, true);
    assert!(app.world().get::<Striking>(hero).is_some());
    assert!(app.world().get::<Body>(hero).unwrap().target().is_none());

    // Below 250 (100): `Ordered -> Deciding -> InBand -> shoots`, without walking.
    let (mut app, hero) = make(100.0);
    frame::<crate::arrows::Loose>(&mut app, true);
    frame::<crate::arrows::Loose>(&mut app, true);
    assert_eq!(
        app.world().get::<Attack>(hero).unwrap().phase,
        Phase::InBand
    );
    assert!(app.world().get::<Striking>(hero).is_none());
    frame::<crate::arrows::Loose>(&mut app, true);
    assert!(app.world().get::<Striking>(hero).is_some());
}

#[test]
fn ended_skips_called_when_art_shot_ends_early() {
    // #7524 (`0x4FDAC8`): `attack::ended` inserts `Called` only when an art shot finishes
    // normally (`!attack.ends`), never when `attack.ends` was set (e.g. held/cut).
    let special = crate::arrows::Special {
        art: 1061,
        level: 1,
        factor: 1.0,
        seconds: None,
        count: 1,
    };
    let mut world = World::new();
    let foe = world.spawn_empty().id();
    let normal_hero = world.spawn(Attack::shot(foe, special)).id();
    let mut ending = Attack::shot(foe, special);
    ending.ends_with_strike();
    let cut_hero = world.spawn(Attack::shot(foe, special)).id();
    let mut commands = world.commands();
    ended(&mut commands, normal_hero, &Attack::shot(foe, special));
    ended(&mut commands, cut_hero, &ending);
    world.flush();
    assert!(world.get::<crate::making::Called>(normal_hero).is_some());
    assert!(world.get::<crate::making::Called>(cut_hero).is_none());
}

#[test]
fn post_act_spell_click_cuts_cast_at_next_tick_including_in_combo() {
    // #7525 (a) (`0x53AAAA`, docs/re/arts.md, "A click during the cast"): `waits_for_art` never
    // holds a post-act `Style::Cast` under `combo_runs`, and a post-act left click cuts the cast
    // at the next tick both standalone and in a combo.
    let cast = crate::making::Playing::cast_letting_go_at(Entity::PLACEHOLDER);
    assert!(!waits_for_art(Some(&cast), false));
    assert!(!waits_for_art(Some(&cast), true));
    let weapon = crate::making::Playing::letting_go_at(Entity::PLACEHOLDER);
    assert!(!waits_for_art(Some(&weapon), false));
    assert!(waits_for_art(Some(&weapon), true));

    for in_combo in [false, true] {
        let (mut app, hero, foe, _player) = ordered_at(reach());
        if in_combo {
            app.insert_resource(crate::combos::ComboRun::running_for_test(Some(foe)));
        }
        app.world_mut().entity_mut(hero).insert((
            crate::making::Making {
                art: 5,
                target: foe,
                point: None,
                level: None,
            },
            crate::making::Playing::cast_letting_go_at(foe),
        ));
        frame::<crate::voices::Speak>(&mut app, true);
        let world = app.world();
        assert!(
            world.get::<crate::making::Making>(hero).is_none(),
            "combo={in_combo}"
        );
        assert!(
            world.get::<crate::making::Playing>(hero).is_none(),
            "combo={in_combo}"
        );
        assert!(
            world.get::<crate::making::Cut>(hero).is_some(),
            "combo={in_combo}"
        );
        assert_eq!(world.get::<Attack>(hero).unwrap().phase, Phase::Deciding);
    }
}

#[test]
fn left_click_on_far_foe_after_art_act_cuts_art_on_comes_on_and_plays_run_clip() {
    // #7525 (b) (seen for 1024): walking in (`comes_on`) after an art's act calls `cut_art` so
    // `hero::run` plays the run clip instead of gliding in the art's clip.
    let (mut app, hero, foe, player) = ordered_at(500.0);
    app.insert_resource(walled())
        .insert_resource(hero::Hero::new(
            String::new(),
            [String::new(), String::new(), String::new()],
            at_cell(5.0, 5.0),
        ))
        .init_resource::<crate::buildings::Buildings>()
        .init_resource::<crate::crowd::Crowd>()
        .init_resource::<crate::doors::ClosedDoors>()
        .init_resource::<Assets<AnimationGraph>>()
        .add_systems(Update, (hero::take_orders, hero::run).chain().after(engage));
    // `Clips::played_by` places the run clip at node 2 (`moving[1]`).
    let run_node = AnimationNodeIndex::new(2);
    app.world_mut().entity_mut(hero).insert((
        Transform::from_translation(at_cell(5.0, 5.0)),
        crate::making::Making {
            art: 1024,
            target: foe,
            point: None,
            level: None,
        },
        crate::making::Playing::letting_go_at(foe),
    ));
    app.world_mut()
        .entity_mut(foe)
        .insert(GlobalTransform::from_translation(at_cell(12.0, 5.0)));

    // Tick 1: `Ordered -> Deciding`.
    frame::<crate::voices::Speak>(&mut app, true);
    assert_eq!(
        app.world().get::<Attack>(hero).unwrap().phase,
        Phase::Deciding
    );
    // Tick 2: `Deciding -> ComesOn`, cuts the art, orders the walk, and `hero::run` plays run clip.
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(100));
    frame::<crate::voices::Speak>(&mut app, true);
    let world = app.world();
    assert_eq!(world.get::<Attack>(hero).unwrap().phase, Phase::ComesOn);
    assert!(world.get::<crate::making::Making>(hero).is_none());
    assert!(world.get::<crate::making::Playing>(hero).is_none());
    assert!(world.get::<crate::making::Cut>(hero).is_some());
    assert!(world.get::<Body>(hero).unwrap().target().is_some());
    let main_clip = world
        .get::<AnimationTransitions>(player)
        .and_then(AnimationTransitions::get_main_animation);
    assert_eq!(main_clip, Some(run_node));
}

#[test]
fn attack_aim_and_hero_steer_see_same_frame_deaf_state_on_1022_and_1030() {
    // #7525 (c) (`0x52FB88`, `0x52EE6B`): `hero::deafen` ordered before `attack::aim` and
    // `hero::steer` applies deferred `Deaf` changes on the same frame for both start and clear.
    use bevy::camera::CameraProjection;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<Aim>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(crate::hud::Pointer(Some(Vec2::new(400.0, 300.0))))
        .insert_resource(walled())
        .init_resource::<crate::buildings::Buildings>()
        .add_systems(Update, (hero::deafen, hero::steer).chain())
        .add_systems(Update, aim.after(hero::deafen).before(hero::steer));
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
            Transform::from_xyz(0.0, 1_000.0, 0.0).looking_at(Vec3::ZERO, Vec3::Z),
        ),
    ));
    let mut mind = Mind::new(Vec3::ZERO, 1, (false, false), None, [70.0, 180.0], (76, 2));
    mind.side = 2;
    let foe = world
        .spawn((
            mind,
            Health {
                current: 100,
                most: 100,
                level: 1,
            },
        ))
        .id();
    let hero = world.spawn((Transform::default(), Body::standing())).id();

    let click_foe = |app: &mut App| {
        app.world_mut()
            .insert_resource(crate::under_cursor::UnderCursor(Some(foe)));
        app.world_mut().entity_mut(hero).remove::<Attack>();
        click(app, true, true);
        app.world().get::<Attack>(hero).is_some()
    };
    let click_ground = |app: &mut App| {
        app.world_mut()
            .insert_resource(crate::under_cursor::UnderCursor(None));
        app.world_mut().get_mut::<Body>(hero).unwrap().stop();
        click(app, true, true);
        app.world().get::<Body>(hero).unwrap().ordered()
    };

    // 1022 start frame (no `Deaf` component yet): same-frame `deafen` inserts `Deaf`, dropping
    // both attack and ground clicks on that very frame.
    let making_1022 = crate::making::Making {
        art: 1022,
        target: hero,
        point: None,
        level: None,
    };
    app.world_mut()
        .entity_mut(hero)
        .insert((making_1022, crate::making::Playing::stand_in(hero)));
    assert!(!click_foe(&mut app));
    app.world_mut()
        .entity_mut(hero)
        .remove::<crate::hero::Deaf>();
    assert!(!click_ground(&mut app));

    // 1022 clear frame (`struck = 1`, `Deaf` still present): same-frame `deafen` removes `Deaf`,
    // accepting both attack and ground clicks on that very frame.
    app.world_mut()
        .entity_mut(hero)
        .insert((crate::making::Playing::struck_at(hero), crate::hero::Deaf));
    assert!(click_foe(&mut app));
    app.world_mut().entity_mut(hero).insert(crate::hero::Deaf);
    assert!(click_ground(&mut app));

    // 1030 act start frame (`struck = 1`, no `Deaf` component yet): drops both clicks same frame.
    app.world_mut()
        .entity_mut(hero)
        .remove::<crate::hero::Deaf>()
        .insert((
            crate::making::Making {
                art: 1030,
                target: foe,
                point: None,
                level: None,
            },
            crate::making::Playing::struck_at(foe),
        ));
    assert!(!click_foe(&mut app));
    app.world_mut()
        .entity_mut(hero)
        .remove::<crate::hero::Deaf>();
    assert!(!click_ground(&mut app));

    // 1030 clear frame (`Playing` removed, `Deaf` still present): accepts both clicks same frame.
    app.world_mut()
        .entity_mut(hero)
        .remove::<crate::making::Playing>()
        .insert(crate::hero::Deaf);
    assert!(click_foe(&mut app));
    app.world_mut().entity_mut(hero).insert(crate::hero::Deaf);
    assert!(click_ground(&mut app));
}

#[test]
fn bolt_shot_cuts_short_immediately_when_effects_16_and_17_both_end() {
    // #7562 (`0x4DF24B`): when a hero is mid bolt shot (`145`/`164`), losing both effects 16 and
    // 17 cuts `Striking` and `Attack` short immediately without firing further bolts, and
    // `play_out` likewise removes an `over` bolt `Striking`.
    let (mut app, hero, player, _) = shooting_at(300.0, &[RAILGUN]);
    assert!(app.world().get::<Striking>(hero).is_some());
    assert!(app.world().get::<Attack>(hero).is_some());

    // Remove effect 17 before bolt release -> shot cuts short immediately, zero bolts fired.
    *app.world_mut()
        .get_mut::<crate::effects::Effects>(hero)
        .unwrap() = crate::effects::Effects::default();
    app.world_mut()
        .get_mut::<AnimationPlayer>(player)
        .unwrap()
        .animation_mut(AnimationNodeIndex::new(6))
        .unwrap()
        .seek_to(0.6);
    let fired = frame::<crate::bolts::Fire>(&mut app, true);
    assert!(fired.is_empty(), "expired bolt shot must not fire bolts");
    assert!(
        app.world().get::<Striking>(hero).is_none(),
        "expired bolt shot must remove Striking immediately"
    );
    assert!(
        app.world().get::<Attack>(hero).is_none(),
        "expired bolt shot must end Attack immediately"
    );

    // `play_out` also clears an `over` bolt `Striking` immediately once effects 16 & 17 are gone.
    let (mut app, hero, _, _) = shooting_at(300.0, &[BFG]);
    app.add_systems(Update, play_out);
    app.world_mut().get_mut::<Striking>(hero).unwrap().over = true;
    app.world_mut().entity_mut(hero).remove::<Attack>();
    *app.world_mut()
        .get_mut::<crate::effects::Effects>(hero)
        .unwrap() = crate::effects::Effects::default();
    frame::<crate::bolts::Fire>(&mut app, false);
    assert!(
        app.world().get::<Striking>(hero).is_none(),
        "play_out must immediately clear over bolt Striking without effects 16/17"
    );
}

#[test]
fn hero_unchained_melee_strike_checks_0x4fcc80_and_aborts_when_blocked() {
    // #7318 (`0x4E4EC2` -> `0x4E64DD`): hero unchained melee strike start checks `0x4FCC80` and
    // aborts without inserting `Striking` or speaking when a wall blocks the straight line.
    let run = |blocked: bool, held: bool| {
        let (mut app, hero, foe, _) = ordered_at(100.0);
        // Place hero at cell (2, 5) and foe at cell (4, 5) across `walled()`'s column 3 (`~107`
        // units, inside the hero's melee band), or both at (4, 5) / (6, 5) on open ground.
        let (hero_at, foe_at) = if blocked {
            (at_cell(2.0, 5.0), at_cell(4.0, 5.0))
        } else {
            (at_cell(4.0, 5.0), at_cell(6.0, 5.0))
        };
        app.insert_resource(walled());
        app.world_mut()
            .get_mut::<Transform>(hero)
            .unwrap()
            .translation = hero_at;
        *app.world_mut().get_mut::<GlobalTransform>(foe).unwrap() =
            GlobalTransform::from_translation(foe_at);
        let mut attack = app.world_mut().get_mut::<Attack>(hero).unwrap();
        attack.held = held;
        attack.asked = false;
        attack.phase = Phase::InBand;

        app.world_mut().resource_mut::<WorldTick>().seconds = Some(0.1);
        app.update();

        let world = app.world();
        let striking = world.get::<Striking>(hero).is_some();
        let phase = world.get::<Attack>(hero).map(|a| a.phase);
        let spoke = !world
            .resource::<Messages<crate::voices::Speak>>()
            .is_empty();
        (striking, phase, spoke)
    };
    assert_eq!(
        run(true, false),
        (false, None, false),
        "blocked unchained unheld click must abort and end Attack with no Striking or Speak"
    );
    assert_eq!(
        run(true, true),
        (false, Some(Phase::Deciding), false),
        "blocked unchained held attack must abort to Phase::Deciding with no Striking or Speak"
    );
    assert_eq!(
        run(false, false),
        (true, Some(Phase::Deciding), true),
        "clear terrain must start Striking and Speak normally"
    );
}
