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

#[test]
fn effect_26_keyed_by_spell_22_uses_k_1_deflection_chance() {
    // #7544 (`0x561860`): effect 26 always uses `k = 1` even when keyed by spell 22 (`0x16`),
    // giving 14/33 ≈ 42.4% (not `k = 2` -> 28/47 ≈ 59.6%) for level 1 against a level-10 caster.
    let mut dice = Dice(crate::seed::dice(0));
    let mut held = crate::effects::Effects::default();
    held.add(
        opensacred_rules::fight::Effect {
            art: u32::from(opensacred_rules::spells::HOLY_SHIELD),
            level: 1,
            ..opensacred_rules::fight::Effect::new(opensacred_rules::spells::TURNS_SPELLS, 1.0)
        },
        30.0,
    );
    let (target, caster) = (Entity::from_raw_u32(1).expect("id"), Entity::PLACEHOLDER);
    let turned = (0..2_000)
        .filter(|_| {
            turned_aside(&mut dice, (0.0, 10, 0.0), Some(&held), (target, caster)).is_some()
        })
        .count();
    let rate = f32::from(u16::try_from(turned).unwrap()) / 2_000.0;
    assert!(
        (rate - 14.0 / 33.0).abs() < 0.04,
        "expected ~42.4% (k=1), got {:.1}% ({turned}/2000)",
        rate * 100.0
    );
}

#[test]
fn dead_npc_caster_with_stashed_mind_keeps_its_level_and_side_in_wards_and_resolve() {
    // #7545: when an NPC dies and its `Mind` moves to `Stashed`, both `Wards::turned_aside` and
    // `fight::resolve` must still read its `Stashed::mind` instead of falling back to hero level
    // or sourceless hostility.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_message::<Hit>()
        .add_message::<Kill>()
        .add_message::<Struck>()
        .add_message::<SetBlow>()
        .add_message::<crate::voices::Speak>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<crate::remarks::Remark>()
        .add_message::<crate::drops::PileFromHit>()
        .add_message::<crate::sfx::Play>()
        .add_message::<Gift>()
        .add_message::<crate::hit_sparks::Guarded>()
        .insert_resource(Dice(crate::seed::dice(0)))
        .init_resource::<Experience>()
        .init_resource::<Rules>()
        .add_systems(Update, (resolve, gifts).chain());

    let world = app.world_mut();
    let flat = Combat(opensacred_rules::fight::Combat {
        attack: 100.0,
        defence: 10.0,
        damage: [[0.0; 2]; 4],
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
        attack_base: 100.0,
        defence_base: 10.0,
        damage_base: [[0.0; 2]; 4],
        resistance_base: [0.0; 4],
    });
    // Dead hostile goblin mage (side 2, level 25) whose `Mind` moved to `Stashed`.
    let mut dead_mind = crate::ai::Mind::new(
        Vec3::ZERO,
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (127, 25),
    );
    dead_mind.side = 2;
    let dead_caster = world
        .spawn((
            flat,
            GlobalTransform::IDENTITY,
            Dies::default(),
            crate::npcs::Stashed {
                mind: dead_mind,
                way: crate::crowd::InTheWay::of(0, 0, None),
                lain: 0.0,
            },
        ))
        .id();
    // Living fellow goblin (side 2) and living hero: a hit from the dead goblin mage must still
    // treat its fellow goblin as an ally (blocked by `enters`) and the hero as a foe!
    let mut ally_mind =
        crate::ai::Mind::new(Vec3::ZERO, 0x1, (true, false), None, [70.0, 180.0], (76, 5));
    ally_mind.side = 2;
    let ally = world
        .spawn((
            flat,
            GlobalTransform::IDENTITY,
            ally_mind,
            Health {
                current: 100,
                most: 100,
                level: 5,
            },
        ))
        .id();
    let hero = world
        .spawn((
            flat,
            GlobalTransform::IDENTITY,
            Body::standing(),
            Health {
                current: 100,
                most: 100,
                level: 1,
            },
        ))
        .id();

    for target in [ally, hero] {
        world.write_message(Hit {
            attacker: dead_caster,
            target,
            share: 1.0,
            ranged: false,
            art: None,
            fixed: Some([20.0, 0.0, 0.0, 0.0]),
            kind: Kind::Plain,
            word: Word::None,
            ward: false,
            object: true,
            weapon: None,
        });
    }
    app.update();
    assert_eq!(
        app.world().get::<Health>(ally).unwrap().current,
        100,
        "dead caster's stashed mind must spare its own ally"
    );
    assert!(
        app.world().get::<Health>(hero).unwrap().current < 100,
        "dead caster's stashed mind must still damage the hero"
    );
}

#[test]
fn sudden_death_holds_stabled_and_traders_rejects_gone_killer_and_despawns_with_on_death() {
    let streamer = crate::sectors::Streamer::empty(std::sync::Arc::new(crate::sectors::Shared {
        assets: std::path::PathBuf::new(),
        world: opensacred_data::world::World {
            sectors: Vec::new(),
            sheets: Vec::new(),
            atlases: Vec::new(),
            assembled_from: Vec::new(),
        },
        sprites: opensacred_data::world::Sprites {
            sprites: Vec::new(),
        },
        tables: crate::tables::Tables::new(&std::path::PathBuf::new()),
        shadows: None,
    }));
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(streamer)
        .add_message::<SuddenDeath>()
        .add_message::<Kill>()
        .insert_resource(Dice(Rng::of(0, 0, 0)))
        .init_resource::<Experience>()
        .init_resource::<Rules>()
        .add_systems(
            Update,
            (die_suddenly, vanish, crate::undead::destroy).chain(),
        );

    let health = Health {
        current: 100,
        most: 100,
        level: 5,
    };
    let hero = app.world_mut().spawn(Body::standing()).id();
    let npc_killer = app
        .world_mut()
        .spawn(crate::ai::Mind::new(
            Vec3::ZERO,
            0x1,
            (true, false),
            None,
            [70.0, 180.0],
            (76, 2),
        ))
        .id();
    let gone_killer = app.world_mut().spawn_empty().id();
    app.world_mut().despawn(gone_killer);

    // (a) Stablemaster and trader enter dying clip instead of vanishing.
    let stablemaster = app
        .world_mut()
        .spawn((
            health,
            Worth([100, 0]),
            crate::stables::Stabled {
                trader: String::new(),
            },
        ))
        .id();
    let trader = app
        .world_mut()
        .spawn((
            health,
            Worth([100, 0]),
            crate::npcs::Trades(opensacred_rules::quests::TRADER),
        ))
        .id();
    // (b) Despawned killer yields `killed: false` and no `Kill` message; live NPC killer credits.
    let by_gone = app.world_mut().spawn((health, Worth([100, 0]))).id();
    let by_npc = app.world_mut().spawn((health, Worth([100, 0]))).id();
    // (c) Non-dialogue target with `OnDeath` vanishes and despawns through `undead::destroy`.
    let mut deaths = opensacred_rules::quests::DeathFunctions::default();
    deaths.add("on_kill");
    let with_on_death = app
        .world_mut()
        .spawn((health, Worth([100, 0]), crate::npcs::OnDeath(deaths)))
        .id();

    for (killer, target) in [
        (Some(hero), stablemaster),
        (Some(hero), trader),
        (Some(gone_killer), by_gone),
        (Some(npc_killer), by_npc),
        (Some(hero), with_on_death),
    ] {
        app.world_mut()
            .write_message(SuddenDeath { killer, target });
    }
    app.update();

    for held in [stablemaster, trader] {
        let dies = app.world().get::<Dies>(held).unwrap();
        assert!(dies.sudden && !dies.vanishes);
        assert!(app.world().get::<Visibility>(held).is_none());
        assert!(app.world().get::<Vanishes>(held).is_none());
    }
    assert!(!app.world().get::<Dies>(by_gone).unwrap().killed);
    assert!(app.world().get::<Dies>(by_npc).unwrap().killed);
    let kills: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<Kill>>()
        .drain()
        .collect();
    assert_eq!(kills.len(), 1);
    assert_eq!((kills[0].killer, kills[0].victim), (npc_killer, by_npc));

    // Advance `VANISHES_AFTER` frames: `with_on_death` must despawn even while `OnDeath` holds.
    for _ in 0..=VANISHES_AFTER {
        app.update();
    }
    assert!(app.world().get_entity(with_on_death).is_err());
    assert!(app.world().get_entity(stablemaster).is_ok());
    assert!(app.world().get_entity(trader).is_ok());
}

#[test]
fn magic_skeleton_takes_risen_bit_at_death_roll_for_script_lift() {
    // `0x53302E`: a magic skeleton whose rise roll succeeds gets `RISEN` (`+0x1F4` bit `0x200`)
    // immediately in `fight::death` (before `npcs::dying::die` stashes `Mind`), so even a script
    // `SetHP` lift before `undead::stand` preserves it.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Dice(Rng::of(0, 0, 0)))
        .init_resource::<Experience>()
        .init_resource::<Rules>()
        .add_message::<Hit>()
        .add_message::<Kill>()
        .add_message::<Struck>()
        .add_message::<SetBlow>()
        .add_message::<crate::sfx::Blow>()
        .add_message::<crate::sfx::Play>()
        .add_message::<crate::remarks::Remark>()
        .add_message::<crate::voices::Speak>()
        .add_message::<crate::drops::PileFromHit>()
        .add_systems(Update, resolve);

    let flat = Combat(opensacred_rules::fight::Combat {
        attack: 100.0,
        defence: 10.0,
        damage: [[10.0, 10.0], [0.0; 2], [0.0; 2], [0.0; 2]],
        resistance: [0.0; 4],
        damping: [0; 4],
        speed: 100.0,
        pace: 100.0,
        multipliers: [1.0; 4],
        base_multipliers: [1.0; 4],
        resistance_factors: [1.0; 4],
        spells: [1.0; 4],
        cast: opensacred_rules::fight::CAST_SPEED,
        attributes: [0.0; 6],
        attribute_blue: 0,
        attack_factor: 1.0,
        defence_factor: 1.0,
        attack_base: 100.0,
        defence_base: 10.0,
        damage_base: [[10.0, 10.0], [0.0; 2], [0.0; 2], [0.0; 2]],
        resistance_base: [0.0; 4],
    });
    let hero = app
        .world_mut()
        .spawn((
            flat,
            GlobalTransform::IDENTITY,
            Body::standing(),
            Health {
                current: 100,
                most: 100,
                level: 5,
            },
        ))
        .id();
    let mut skel_mind = crate::ai::Mind::new(
        Vec3::ZERO,
        0x1,
        (true, false),
        None,
        [70.0, 180.0],
        (48, opensacred_rules::undead::CLASS),
    );
    skel_mind.side = 2;
    let skeleton = app
        .world_mut()
        .spawn((
            flat,
            GlobalTransform::IDENTITY,
            skel_mind,
            Health {
                current: 1,
                most: 100,
                level: 1,
            },
        ))
        .id();

    app.world_mut().write_message(Hit {
        attacker: hero,
        target: skeleton,
        share: 1.0,
        ranged: false,
        art: None,
        fixed: Some([20.0, 0.0, 0.0, 0.0]),
        kind: Kind::Plain,
        word: Word::None,
        ward: false,
        object: false,
        weapon: None,
    });
    app.update();

    let dies = app.world().get::<Dies>(skeleton).expect("skeleton dies");
    assert!(dies.rises, "plain kill of magic skeleton rolls to rise");
    let mind = app.world().get::<crate::ai::Mind>(skeleton).unwrap();
    assert_ne!(
        mind.flags & opensacred_rules::undead::RISEN,
        0,
        "magic skeleton must take +0x1F4 bit 0x200 immediately at death roll"
    );
    assert!(mind.fled());
}

#[test]
fn hurled_sub_one_damage_sets_fixed_and_is_not_floored_to_15() {
    let mut app = resolving();
    let world = app.world_mut();
    let mut zero_combat = plain_combat();
    zero_combat.0.attack = 100_000.0;
    zero_combat.0.defence = 0.0;
    zero_combat.0.damage = [[0.0; 2]; 4];
    zero_combat.0.resistance = [0.0; 4];
    zero_combat.0.damping = [0; 4];

    let hero = hero_in(world);
    world.entity_mut(hero).insert((
        zero_combat,
        Health {
            current: 100,
            most: 100,
            level: 1,
        },
        GlobalTransform::default(),
    ));
    let target = creatures_of(world, 2, 1)[0];
    world.entity_mut(target).insert((
        zero_combat,
        Health {
            current: 100,
            most: 100,
            level: 1,
        },
        GlobalTransform::from_xyz(40.0, 0.0, 0.0),
    ));
    world.write_message(Hit {
        attacker: hero,
        target,
        share: 1.0,
        ranged: false,
        art: None,
        fixed: None,
        kind: Kind::Hurled([0.5, 0.0, 0.0, 0.0]),
        word: Word::None,
        ward: false,
        object: false,
        weapon: None,
    });
    app.update();
    // Bypassing `roll_damage` keeps 0.5 (held to 1 by `0x56D1BB`), not floored to 15.
    assert_eq!(app.world().get::<Health>(target).unwrap().current, 99);
}

#[test]
fn pre_act_casting_and_busy_seat_spared_set_blows_and_ridden_horse_hostility() {
    // #7273 (b): `fight::spared` spares pre-act `Casting` and `Seat::busy` from set 61/64 blows,
    // while post-act `Casting` (`0x5293E4`) takes them.
    let run_set_blow = |setup: fn(&mut World, Entity, Entity)| {
        let mut app = resolving();
        let world = app.world_mut();
        let hero = hero_in(world);
        let mut held = Holding::default();
        held.0.sets.flags = opensacred_rules::set_bonuses::FIREBALLS;
        world.entity_mut(hero).insert((
            plain_combat(),
            held,
            Health {
                current: 100,
                most: 100,
                level: 10,
            },
            GlobalTransform::default(),
        ));
        let goblin = creatures_of(world, 2, 1)[0];
        world.entity_mut(goblin).insert((
            plain_combat(),
            Health {
                current: 500,
                most: 500,
                level: 1,
            },
            GlobalTransform::from_xyz(40.0, 0.0, 0.0),
        ));
        setup(world, hero, goblin);
        world.write_message(Hit {
            attacker: hero,
            target: goblin,
            share: 1.0,
            ranged: false,
            art: None,
            fixed: Some([10.0, 0.0, 0.0, 0.0]),
            kind: Kind::Plain,
            word: Word::None,
            ward: false,
            object: false,
            weapon: None,
        });
        app.update();
        app.world()
            .resource::<Messages<SetBlow>>()
            .iter_current_update_messages()
            .count()
    };
    assert_eq!(
        run_set_blow(|world, hero, goblin| {
            world
                .entity_mut(goblin)
                .insert(crate::creature_casts::Casting::new(5, 0, hero, Vec3::ZERO));
        }),
        0,
        "pre-act Casting must spare target from set blows"
    );
    assert_eq!(
        run_set_blow(|world, hero, goblin| {
            let mut cast = crate::creature_casts::Casting::new(5, 0, hero, Vec3::ZERO);
            cast.mark_acted();
            world.entity_mut(goblin).insert(cast);
        }),
        1,
        "post-act Casting must take set blows"
    );
    // Mounting/dismounting hero (`Seat::busy`) spared open wounds / set blows when struck.
    let run_hero_busy = |busy: bool| {
        let mut app = resolving();
        let world = app.world_mut();
        let hero = hero_in(world);
        world.entity_mut(hero).insert((
            plain_combat(),
            Health {
                current: 500,
                most: 500,
                level: 10,
            },
            GlobalTransform::default(),
        ));
        if busy {
            world
                .entity_mut(hero)
                .insert(crate::riding::Seat::Mounting {
                    horse: Entity::PLACEHOLDER,
                    left: 0.5,
                });
        }
        let mut held = Holding::default();
        held.0.sets.flags = opensacred_rules::set_bonuses::FIREBALLS;
        let attacker = creatures_of(world, 2, 1)[0];
        world.entity_mut(attacker).insert((
            plain_combat(),
            held,
            Health {
                current: 100,
                most: 100,
                level: 1,
            },
            GlobalTransform::from_xyz(40.0, 0.0, 0.0),
        ));
        world.write_message(Hit {
            attacker,
            target: hero,
            share: 1.0,
            ranged: false,
            art: None,
            fixed: Some([10.0, 0.0, 0.0, 0.0]),
            kind: Kind::Plain,
            word: Word::None,
            ward: false,
            object: false,
            weapon: None,
        });
        app.update();
        app.world()
            .resource::<Messages<SetBlow>>()
            .iter_current_update_messages()
            .count()
    };
    assert_eq!(run_hero_busy(true), 0, "Seat::busy must spare hero");
    assert_eq!(run_hero_busy(false), 1, "idle hero takes set blow");

    // #7292: `fight::enters` ridden-horse hostility (`0x42381F`–`0x4238C6`).
    let enters_case =
        |horse_turned: bool, attacker_side: u8, foe_of_bearer: bool, horse_strikes: bool| {
            let mut app = resolving();
            let world = app.world_mut();
            let hero = hero_in(world);
            let mut horse_mind =
                crate::ai::Mind::new(Vec3::ZERO, 0, (false, false), None, [70.0, 180.0], (500, 4));
            horse_mind.side = 4;
            horse_mind.turned = horse_turned;
            let horse = world
                .spawn((
                    horse_mind,
                    crate::riding::Ridden::by(hero, None),
                    plain_combat(),
                    Health {
                        current: 500,
                        most: 500,
                        level: 1,
                    },
                    GlobalTransform::default(),
                ))
                .id();
            let mut other_mind = crate::ai::Mind::new(
                Vec3::ZERO,
                0,
                (false, false),
                None,
                [70.0, 180.0],
                (516, attacker_side),
            );
            other_mind.side = attacker_side;
            other_mind.foe_of_bearer = foe_of_bearer;
            let other = world
                .spawn((
                    other_mind,
                    plain_combat(),
                    Health {
                        current: 500,
                        most: 500,
                        level: 1,
                    },
                    GlobalTransform::from_xyz(40.0, 0.0, 0.0),
                ))
                .id();
            let (attacker, target) = if horse_strikes {
                (horse, other)
            } else {
                (other, horse)
            };
            world.write_message(Hit {
                attacker,
                target,
                share: 1.0,
                ranged: false,
                art: None,
                fixed: Some([20.0, 0.0, 0.0, 0.0]),
                kind: Kind::Plain,
                word: Word::None,
                ward: false,
                object: false,
                weapon: None,
            });
            app.update();
            app.world().get::<Health>(target).unwrap().current < 500
        };
    assert!(
        enters_case(false, 2, false, false),
        "goblin strikes unturned hero-ridden horse"
    );
    assert!(
        !enters_case(true, 2, false, false),
        "goblin respects horse.turned on hero-ridden horse"
    );
    assert!(
        !enters_case(false, 6, true, false),
        "0x42381F replaces bonus-864 foe_of_bearer against hero-ridden horse"
    );
    assert!(
        enters_case(false, 2, false, true),
        "unturned ridden horse (side 4) strikes goblin (side 2)"
    );
    assert!(
        !enters_case(true, 2, false, true),
        "turned ridden horse (side 4, turned) does not strike goblin (side 2)"
    );
}

#[test]
fn terror_kill_zeroes_health_fires_quest_kill_and_grants_no_xp_drops_tally_records_or_voice() {
    // #7416 (`0x5475E7`–`0x54766E`): terror zeroes current and most health, counts only the
    // quest kill (`dies.killed && !dies.rises`), and awards zero XP, zero drops (`by_creature`),
    // zero kill tally/records, and suppresses death voice (`silent`).
    let combat = fighter(10.0, 10.0, 10.0);
    let holding = Holding(opensacred_rules::fight::Holds {
        items: vec![item_of((0, opensacred_rules::fight::TERROR, 10))],
        ..Default::default()
    });
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(Dice(Rng::of(0, 0, 0)))
        .init_resource::<Experience>()
        .init_resource::<Rules>()
        .init_resource::<crate::crowd::Nearest>()
        .init_resource::<crate::statistics::Tally>()
        .init_resource::<crate::statistics::Kills>()
        .add_message::<crate::voices::Speak>()
        .add_systems(Update, (terrify, crate::voices::dies).chain());
    app.world_mut().resource_mut::<Experience>().level = 20;
    let world = app.world_mut();
    world.spawn((
        Transform::default(),
        crate::hero::Body::standing(),
        combat,
        holding,
    ));
    let mind = crate::ai::Mind::new(
        Vec3::ZERO,
        opensacred_rules::ways::HOSTILE,
        (false, false),
        None,
        [70.0, 180.0],
        (76, 1),
    );
    let goblin = world
        .spawn((
            Transform::from_xyz(300.0, 0.0, 0.0),
            Health {
                current: 50,
                most: 50,
                level: 5,
            },
            Worth([500, 0]),
            mind,
            combat,
        ))
        .id();
    let mut nearest = world.resource_mut::<crate::crowd::Nearest>();
    nearest.looked = true;
    nearest.hostiles = vec![goblin];

    app.update();

    let health = app.world().get::<Health>(goblin).unwrap();
    assert_eq!((health.current, health.most), (0, 0));
    let dies = app.world().get::<Dies>(goblin).expect("goblin terrified");
    assert!(dies.killed && !dies.rises && dies.by_creature && !dies.by_follower && dies.silent);
    assert_eq!(app.world().resource::<Experience>().points, 0);
    assert_eq!(app.world().resource::<crate::statistics::Tally>().kills, 0);
    assert!(
        app.world()
            .resource::<crate::statistics::Kills>()
            .last_foe()
            .is_none()
    );
    assert!(
        app.world()
            .resource::<Messages<crate::voices::Speak>>()
            .is_empty(),
        "terror kill must suppress death voice"
    );
}
