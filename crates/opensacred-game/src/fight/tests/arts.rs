//! Tests of combat-art hit resolution, same-frame state, and calm decay.

use super::*;

#[test]
fn same_frame_hits_drain_guarding_bats_sequentially_and_stack_first_frame_bloodlust() {
    // #7539 (c) (`0x54E350`, `0x56DB08`): same-frame hits drain guarding bats sequentially and
    // stack first-frame `Bloodlust`.
    let mut app = resolving();
    app.add_message::<crate::hit_sparks::Guarded>()
        .insert_resource(crate::arts::HeroArts::new_game(
            &crate::tables::Tables::new(std::path::Path::new("no assets")),
            opensacred_rules::arts::VAMPIRESS_BY_NIGHT,
            &[],
            Vec::new(),
            None,
        ));
    let world = app.world_mut();
    let her = hero_in(world);
    world.entity_mut(her).insert((
        plain_combat(),
        Health {
            current: 100,
            most: 100,
            level: 10,
        },
        GlobalTransform::default(),
    ));
    let foe = creatures_of(world, 5, 1)[0];
    world.entity_mut(foe).insert((
        plain_combat(),
        Health {
            current: 1_000,
            most: 1_000,
            level: 1,
        },
        GlobalTransform::default(),
    ));
    let mut bat_mind = crate::ai::Mind::new(
        Vec3::ZERO,
        opensacred_rules::minds::FOLLOWS,
        (false, false),
        None,
        [10.0, 20.0],
        (596, 0),
    );
    bat_mind.bat_marked(opensacred_rules::arts::bat_mark(596));
    let bat = world
        .spawn((
            plain_combat(),
            Health {
                current: 30,
                most: 30,
                level: 1,
            },
            GlobalTransform::default(),
            bat_mind,
            crate::followers::Follower::of(her),
        ))
        .id();
    let dmg = Some([30.0, 0.0, 0.0, 0.0]);
    for _ in 0..2 {
        world.write_message(hit_of(foe, her, dmg));
        world.write_message(hit_of(her, foe, dmg));
    }
    app.update();
    let (bat_hp, her_hp) = (
        app.world().get::<Health>(bat).unwrap().current,
        app.world().get::<Health>(her).unwrap().current,
    );
    assert!(her_hp < 100, "bat={bat_hp}, hero={her_hp}");
    let expected =
        opensacred_rules::arts::bloodlust_rises(opensacred_rules::arts::bloodlust_rises(0.0));
    let actual = app.world().get::<Bloodlust>(her).expect("bloodlust").0;
    assert!((actual - expected).abs() < 1e-4, "{actual} vs {expected}");
}

#[test]
fn calm_counts_making_and_playing_as_fighting_and_clamps_dt_to_0_3() {
    // #7540 (`0x537DEC`, `0x537E57`): `Making`/`Playing` count as fighting and `dt` clamps to 0.3.
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    world.init_resource::<Time>();
    let mut frenzy_fx = crate::effects::Effects::default();
    frenzy_fx.add(
        opensacred_rules::fight::Effect::new(opensacred_rules::arts::FRENZY, 5.0),
        30.0,
    );
    let making = crate::making::Making {
        art: 1030,
        target: Entity::PLACEHOLDER,
        point: None,
        level: None,
    };
    let vamp_making = world.spawn((Bloodlust(20.0), making)).id();
    let dwarf_playing = world
        .spawn((
            Frenzy(20.0),
            frenzy_fx.clone(),
            crate::making::Playing::stand_in(Entity::PLACEHOLDER),
        ))
        .id();
    let idle_vamp = world.spawn(Bloodlust(20.0)).id();
    let idle_dwarf = world.spawn((Frenzy(20.0), frenzy_fx)).id();
    world
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs(1));
    world.run_system_once(calm).unwrap();
    assert!((world.get::<Bloodlust>(vamp_making).unwrap().0 - 19.7).abs() < 1e-4);
    assert!((world.get::<Frenzy>(dwarf_playing).unwrap().0 - 19.7).abs() < 1e-4);
    assert!((world.get::<Bloodlust>(idle_vamp).unwrap().0 - 18.5).abs() < 1e-4);
    assert!((world.get::<Frenzy>(idle_dwarf).unwrap().0 - 18.5).abs() < 1e-4);
}
