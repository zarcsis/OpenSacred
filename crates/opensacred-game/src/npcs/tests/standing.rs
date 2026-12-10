//! Tests of how an NPC stands again (`stance`).

use bevy::animation::transition::advance_transitions;
use bevy::ecs::system::RunSystemOnce;

use super::*;

/// The weight of the idle 0.1 s after an NPC walking stands, its walk stopped by a far shot
/// ([`Halted`]) or not, and whether it is still marked so.
fn idle_after_a_tenth(halted: bool) -> (Option<f32>, bool) {
    let node = AnimationNodeIndex::new;
    let (idle, walk) = (node(0), node(1));
    let mut world = bevy::ecs::world::World::new();
    world.insert_resource(Time::<()>::default());
    world.insert_resource(crowd::Nearest::default());
    world.insert_resource(hero::GameSpeed::default());
    let mut player = AnimationPlayer::default();
    let mut transitions = AnimationTransitions::new();
    transitions.play(&mut player, walk, Duration::ZERO).repeat();
    let player = world.spawn((player, transitions)).id();
    let clips = Clips {
        graph: Handle::default(),
        idle,
        walk: Some(walk),
        run: None,
        fly: None,
        stance: None,
        idle_again: node(2),
        stance_again: None,
        talk: None,
        fun: [None; 4],
        attacks: Vec::new(),
        dying: Vec::new(),
        scripted: HashMap::new(),
        layered: None,
    };
    let npc = world
        .spawn(Npc {
            gltf: Handle::default(),
            model: String::new(),
            names: ClipNames::default(),
            graph: Some(clips),
            player: Some(player),
            hands_empty: true,
            instrument: None,
            hits: Hits {
                class: 0,
                share: 1.0,
            },
            pace: 1.0,
            stilled: None,
        })
        .id();
    if halted {
        world.entity_mut(npc).insert(Halted);
    }
    world.run_system_once(stance).ok();
    world
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(100));
    world.run_system_once(advance_transitions).ok();
    let weight = world
        .get::<AnimationPlayer>(player)
        .and_then(|player| player.animation(idle))
        .map(ActiveAnimation::weight);
    (weight, world.get::<Halted>(npc).is_some())
}

#[test]
fn a_walk_a_far_shot_stopped_blends_into_standing_over_the_stops_blend() {
    let near = |weight: Option<f32>, expected: f32| {
        weight.is_some_and(|weight| (weight - expected).abs() < 1e-4)
    };
    // Over 0.15 s as any stand, over 0.2 s where a far shot stopped the walk.
    let (weight, _) = idle_after_a_tenth(false);
    assert!(near(weight, 0.1 / 0.15), "{weight:?}");
    let (weight, kept) = idle_after_a_tenth(true);
    assert!(near(weight, 0.1 / 0.2), "{weight:?}");
    assert!(!kept);
}
