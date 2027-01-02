//! The homing fires (docs/re/arts.md, "The creatures' own spells"): the big demons' fire
//! ([`demon_fire`]) and Anducar's guard's ([`guards_fire`]), each charging at its caster's hand,
//! then homing on its target ([`HomingFire`], [`home`]).

use super::*;

/// A homing fire of a creature (the big demons' `FX_DAEMONFIRE`, 910, of the spell 50, and
/// Anducar's guard's, of 70; docs/re/arts.md, "The creatures' own spells"): held at its caster
/// for its charge, then flying at [`casts::HOMING_SPEED`] toward its target's neck in the effects'
/// frame, turning by at most [`casts::HOMING_TURN`] radians a second, for [`casts::HOMING_FLIGHT`] seconds; at its first
/// contact with any caster foe, on its level and within its size and the target's, it bursts and
/// strikes it once with its damages. The big demons' flies too
/// (docs/decisions/arts.md, "Big demons' fire flies to its target").
#[derive(Component, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[require(crate::sectors::EndsIdle)]
pub struct HomingFire {
    /// Its caster, at whose hand it charges.
    #[serde(with = "crate::names::required")]
    pub(super) caster: Entity,
    /// The creature it homes on.
    #[serde(with = "crate::names::required")]
    pub(super) target: Entity,
    /// Its charge's seconds left.
    pub(super) charge: f32,
    /// Its flight's seconds left.
    pub(super) left: f32,
    /// Its heading's part along the ground, a unit.
    pub(super) direction: Vec2,
    /// Its heading's rise, the world heading's upward part, which its flight keeps from one move
    /// to the next as the original's keeps its heading in three dimensions (`0x5A7DBF` to
    /// `0x5A853E`; docs/re/effects.md, "The homing fires"); 0 in a save made before it was kept.
    #[serde(default)]
    pub(super) rise: f32,
    /// Its size, within which and the target's it strikes.
    pub(super) size: f32,
    pub(super) damages: [f32; 4],
    pub(super) level: Level,
}

impl HomingFire {
    /// Its heading in the world, a unit: its part along the ground and its rise.
    pub(super) fn heading(&self) -> Vec3 {
        let rise = self.rise.clamp(-1.0, 1.0);
        let along = self.direction.normalize_or(Vec2::X) * (1.0 - rise * rise).sqrt();
        Vec3::new(along.x, rise, along.y)
    }

    /// Keeps the heading `heading` of the world for its next move: its part along the ground,
    /// the one before where it points straight up or down, and its rise.
    pub(super) fn keep(&mut self, heading: Vec3) {
        let heading = heading.normalize_or(self.heading());
        self.direction = heading.xz().normalize_or(self.direction);
        self.rise = heading.y;
    }
}

/// Anducar's guard's homing fire as its cast acts ([`HomingFire`]).
pub(super) fn guards_fire(acts: &mut Acts, caster: &Caster, spelled: &Spelled) {
    let Acts {
        commands,
        heights,
        sounds,
        data,
        ..
    } = acts;
    let Caster {
        entity, cast, way, ..
    } = *caster;
    let Spelled {
        damages,
        here,
        direction,
        ..
    } = *spelled;
    let size = crate::tables::fx_size(data.as_deref(), casts::GUARDS_FIRE_ITEM, GUARDS_FIRE_SIZE);
    // The guard's fire charging at its hand, then homing (`0x528E97`), and its sound
    // as it starts (`SOUND_FX_TORCH_HIT01`).
    let layered = crate::buildings::layer_at(heights, here, way.level);
    let mut fire = commands.spawn((
        HomingFire {
            caster: entity,
            target: cast.target,
            charge: GUARDS_FIRE_CHARGE,
            left: casts::HOMING_FLIGHT,
            direction,
            rise: 0.0,
            size,
            damages,
            level: way.level,
        },
        Transform::from_translation(here + Vec3::Y * crate::bolts::HEIGHT),
        Visibility::Inherited,
        crate::buildings::OnLayer { of: None, layered },
        DespawnOnExit(AppState::InGame),
    ));
    fire.insert(crate::homing_fires::Flames(
        opensacred_rules::particles::HomingKind::Guard,
    ));
    sounds.write(crate::sfx::Play {
        sound: crate::sfx::Of::Id(GUARDS_FIRE_SOUND),
        at: Some(entity),
        rate: (0.4, crate::sfx::Roll::Share(0.2)),
    });
}

/// A big demon's homing fire as its cast acts ([`HomingFire`]).
pub(super) fn demon_fire(acts: &mut Acts, caster: &Caster, spelled: &Spelled) {
    let Acts {
        commands,
        heights,
        weather,
        sounds,
        small_fires,
        data,
        ..
    } = acts;
    let Caster {
        entity, cast, way, ..
    } = *caster;
    let Spelled {
        damages,
        here,
        target,
        direction,
        ..
    } = *spelled;
    if target.is_none() {
        return;
    }
    let size = crate::tables::fx_size(
        data.as_deref(),
        casts::DEMON_FIRE_ITEM,
        casts::DEMON_FIRE_SIZE,
    );
    // A small fire at its feet that strikes nothing (`0x527669`, #2898).
    small_fires.write(crate::fx::SmallFire {
        caster: None,
        at: here,
        object: None,
        level: way.level,
        breath: false,
    });
    // Its fire charging at its hand, a jolt of the screen and its sound (`0x5274ED`).
    let layered = crate::buildings::layer_at(heights, here, way.level);
    let mut fire = commands.spawn((
        HomingFire {
            caster: entity,
            target: cast.target,
            charge: casts::DEMON_FIRE_CHARGE,
            left: casts::HOMING_FLIGHT,
            direction,
            rise: 0.0,
            size,
            damages,
            level: way.level,
        },
        Transform::from_translation(here + Vec3::Y * crate::bolts::HEIGHT),
        Visibility::Inherited,
        crate::buildings::OnLayer { of: None, layered },
        DespawnOnExit(AppState::InGame),
    ));
    fire.insert(crate::homing_fires::Flames(
        opensacred_rules::particles::HomingKind::Demon,
    ));
    if let Some(weather) = weather.as_mut() {
        weather.set(opensacred_rules::weather::Event::Jolt(DEMON_FIRE_JOLT));
    }
    sounds.write(crate::sfx::Play {
        sound: crate::sfx::Of::Id(DEMON_FIRE_SOUND),
        at: Some(entity),
        rate: (0.49, crate::sfx::Roll::Share(0.02)),
    });
}

/// Anducar's guard's fire's charge, size and sound as it starts (`0x7BFA90`).
pub(super) const GUARDS_FIRE_CHARGE: f32 = 0.9;
pub(super) const GUARDS_FIRE_SIZE: f32 = 50.0;
pub(super) const GUARDS_FIRE_SOUND: u32 = 708;

/// The sounds of Anducar's guard's fire in its run (`0x7BF720`), at the fire: as its charge ends
/// and it leaves (`SPELL_FIRESTRIKE`) and as it bursts (`MAGE_FEUERBALL_HIT`; docs/re/effects.md,
/// "The homing fires").
pub(super) const GUARDS_FIRE_LEAVES: u32 = 2091;
pub(super) const GUARDS_FIRE_BURSTS: u32 = 2001;

/// The jolt of the screen as a big demon's fire leaves (`0x527716`) and its sound
/// (`SOUND_FX_VAMP_SPRUNG_HIT`).
pub(super) const DEMON_FIRE_JOLT: u32 = 18;
pub(super) const DEMON_FIRE_SOUND: u32 = 2084;

/// Flies each homing fire a frame on (the object update's flag `0x10000`, `0x5A7DBF`): held at its
/// caster while it charges, then toward its target's neck while its target lives, else toward the
/// nearest foe of its caster within the hunters' reach (`0x600570`,
/// `opensacred_rules::shaddar::nearest`), else toward its caster's jittered, turning by at most
/// its turn a second, its speed and its turn the effects' frame's in three dimensions
/// (`spells::homing`, #4234), ending at its time, at a cell it may not pass, as it bursts on its
/// caster's foes within its size and theirs (`0x5B1A3D`), or at once with no burst where its target
/// is taken out of the world; Anducar's guard's sounds as it leaves and as it bursts.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
pub(crate) fn home(
    mut commands: Commands,
    (time, heights, entities): (Res<Time>, Res<Heights>, &bevy::ecs::entity::Entities),
    mut fires: Query<(
        Entity,
        &mut HomingFire,
        &mut Transform,
        Option<&crate::homing_fires::Flames>,
        Option<&mut crate::buildings::OnLayer>,
    )>,
    places: Query<&GlobalTransform, Without<HomingFire>>,
    (children, bones, worn): (
        Query<&Children>,
        Query<(&Name, &GlobalTransform)>,
        crate::making::Worn,
    ),
    (heroes, minds, stashed, creatures, dying, mut dice): (
        Query<(Entity, &GlobalTransform, &Body, &crate::fight::Health), Without<Dies>>,
        Query<&Mind>,
        Query<&crate::npcs::Stashed>,
        Foes,
        Query<(), With<Dies>>,
        ResMut<crate::spells::Dice>,
    ),
    (mut hits, mut bursts, (mut sounds, mut points)): (
        MessageWriter<crate::fight::Hit>,
        MessageWriter<crate::homing_fires::Bursts>,
        (
            MessageWriter<crate::sfx::Play>,
            MessageWriter<crate::sfx::PlayAt>,
        ),
    ),
) {
    let dt = time.delta_secs();
    for (entity, mut fire, mut transform, flames, mut on_layer) in &mut fires {
        let guards =
            flames.is_some_and(|flames| flames.0 == opensacred_rules::particles::HomingKind::Guard);
        // Its rate's factor 0.4 and up to 0.2 more, as its start's.
        let rate = (0.4, crate::sfx::Roll::Share(0.2));
        let mut burst = |at: Vec3| {
            bursts.write(crate::homing_fires::Bursts { fire: entity, at });
            if guards {
                points.write(crate::sfx::PlayAt {
                    sound: crate::sfx::Of::Id(GUARDS_FIRE_BURSTS),
                    point: at,
                    rate,
                    factor: 1.0,
                });
            }
        };
        if fire.charge > 0.0 {
            fire.charge -= dt;
            if fire.charge <= 0.0 && guards {
                sounds.write(crate::sfx::Play {
                    sound: crate::sfx::Of::Id(GUARDS_FIRE_LEAVES),
                    at: Some(entity),
                    rate,
                });
            }
            // In its caster's right hand (the bone 14, `0x5A3840`'s cases `0x7A` and `0xA8`).
            let hand = crate::making::bone(fire.caster, &FIRE_HAND, &children, (&bones, &worn))
                .or_else(|| {
                    places
                        .get(fire.caster)
                        .ok()
                        .map(|at| at.translation() + Vec3::Y * crate::bolts::HEIGHT)
                });
            if let Some(hand) = hand {
                transform.translation = hand;
                if let Some(layer) = on_layer.as_deref_mut() {
                    layer.layered = crate::buildings::layer_at(&heights, hand, fire.level);
                }
            }
            continue;
        }
        let caster_mind = minds
            .get(fire.caster)
            .ok()
            .or_else(|| stashed.get(fire.caster).ok().map(|s| &s.mind));
        // Its target's object destroyed (`0x5A7E16`–`0x5A7E29`) or its caster gone from the world
        // (`0x5AB4ED`–`0x5AB508`, `fight::caster_here`): it ends at once, bursting not, where one
        // whose target or caster merely dies (keeping `Stashed`) flies on.
        if !entities.contains(fire.target)
            || !crate::fight::caster_here((
                heroes.contains(fire.caster),
                caster_mind.map(|mind| &mind.thinks),
            ))
        {
            debug!(
                "creature_casts: the fire of {} ends, its caster or target {} gone",
                fire.caster, fire.target
            );
            commands.entity(entity).despawn();
            continue;
        }
        fire.left -= dt;
        let here = transform.translation;
        let caster = (fire.caster, heroes.contains(fire.caster), caster_mind);
        let foes = |on| {
            foes_of(
                caster,
                heroes
                    .iter()
                    .map(|(hero, place, body, health)| (hero, place.translation(), body, health)),
                &creatures,
                on,
            )
        };
        // Its target dead, the nearest foe of its caster within the hunters' reach of it becomes
        // its target (`0x600570`).
        if dying.contains(fire.target)
            && let Some(next) = opensacred_rules::shaddar::nearest(
                foes(fire.level)
                    .into_iter()
                    .map(|(foe, place, _)| (foe, (place - here.xz()).length_squared())),
            )
        {
            debug!(
                "creature_casts: the fire of {} turns from {} to {next}",
                fire.caster, fire.target
            );
            fire.target = next;
        }
        // Toward its target's neck, else its root, in three dimensions of the effects' frame
        // (`0x44CBB0` of the kind 3 with no jitter; #4229), its heading's rise kept from one move
        // to the next (`HomingFire::heading`); its target dead, toward its caster's, jittered by
        // `100·U − 50` along the frame's two axes on the ground, its height kept.
        let (seeks, jitter) = if dying.contains(fire.target) {
            let [x, y] = [0; 2].map(|_| 100.0 * dice.0.unit() - 50.0);
            (fire.caster, crate::iso::flight_3d([x, y, 0.0]))
        } else {
            (fire.target, Vec3::ZERO)
        };
        let aim = crate::making::bone(
            seeks,
            &[crate::making::NECK, "__Root"],
            &children,
            (&bones, &worn),
        )
        .or_else(|| places.get(seeks).ok().map(GlobalTransform::translation))
        .map(|aim| aim + jitter);
        let heading = fire.heading();
        let (turned, step) = match aim {
            Some(aim) => crate::spells::homing(
                heading,
                aim - here,
                |angle| angle.min(casts::HOMING_TURN * dt),
                casts::HOMING_SPEED * dt,
            ),
            None => (
                heading,
                crate::iso::flight_3d(
                    (Vec3::from(crate::iso::in_flight_3d(heading)).normalize_or(Vec3::X)
                        * casts::HOMING_SPEED
                        * dt)
                        .into(),
                ),
            ),
        };
        fire.keep(turned);
        let next = here + step;
        let ground = next.xz();
        let cell = crate::paths::cell_of(ground.x, ground.y);
        // Never under the ground.
        let height = heights
            .standing(ground.x, ground.y, fire.level)
            .map_or(next.y, |floor| next.y.max(floor));
        transform.translation = Vec3::new(ground.x, height, ground.y);
        if let Some(layer) = on_layer.as_deref_mut() {
            layer.layered = crate::buildings::moved(&heights, layer.layered, ground.x, ground.y);
        }
        let struck: Vec<Entity> = foes(fire.level)
            .into_iter()
            .filter(|&(_, place, size)| (place - ground).length() < fire.size + size)
            .map(|(foe, ..)| foe)
            .collect();
        if struck.is_empty() {
            if fire.left <= 0.0 || !heights.passes(cell, fire.level) {
                // A cell that stops it bursts it at `next` (its word `+0x74`'s bit `0x2`); its
                // flight's end does not.
                if fire.left > 0.0 {
                    burst(transform.translation);
                }
                commands.entity(entity).despawn();
            }
            continue;
        }
        for target in struck {
            debug!(
                "creature_casts: the fire of {} bursts on {target}",
                fire.caster
            );
            hits.write(crate::fight::Hit {
                attacker: fire.caster,
                target,
                share: 1.0,
                ranged: false,
                art: None,
                fixed: Some(fire.damages),
                kind: crate::fight::Kind::Plain,
                word: crate::fight::Word::None,
                ward: false,
                object: true,
                weapon: None,
            });
        }
        burst(transform.translation);
        commands.entity(entity).despawn();
    }
}

/// The bone in whose hand a homing fire charges (`Bip01 R Finger31`, the bone 14 of `0x44CBB0`'s
/// table).
pub(super) const FIRE_HAND: [&str; 1] = ["Bip01 R Finger31"];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::Health;
    use crate::homing_fires::Bursts;
    use crate::spells::Dice;

    #[test]
    fn homing_fire_falls_back_to_root_bone_when_neck_is_absent() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .insert_resource(crate::terrain::Heights::row(&[0x40; 8]))
            .insert_resource(Dice(crate::seed::dice(1)))
            .add_message::<crate::fight::Hit>()
            .add_message::<crate::sfx::Play>()
            .add_message::<crate::sfx::PlayAt>()
            .add_message::<Bursts>()
            .add_systems(Update, home);
        let caster_at = crate::iso::ground(0.5, 0.5);
        let fire_at = crate::iso::ground(1.5, 0.5);
        let target_at = crate::iso::ground(5.5, 0.5);
        let caster = app
            .world_mut()
            .spawn((
                Transform::from_translation(caster_at),
                GlobalTransform::from_translation(caster_at),
                Mind::new(caster_at, 0, (false, false), None, [70.0, 180.0], (76, 8)),
                InTheWay::of(0, 0, None),
                Health {
                    current: 100,
                    most: 100,
                    level: 1,
                },
            ))
            .id();
        let target = app
            .world_mut()
            .spawn((
                Transform::from_translation(target_at),
                GlobalTransform::from_translation(target_at),
                Body::standing(),
                Health {
                    current: 100,
                    most: 100,
                    level: 1,
                },
            ))
            .id();
        app.world_mut().spawn((
            Name::new("__Root"),
            GlobalTransform::from_translation(target_at + Vec3::Y * 20.0),
            ChildOf(target),
        ));
        let dir = (target_at - fire_at).xz().normalize();
        let fire = app
            .world_mut()
            .spawn((
                HomingFire {
                    caster,
                    target,
                    charge: 0.0,
                    left: 5.0,
                    direction: dir,
                    rise: 0.0,
                    size: 10.0,
                    damages: [0.0; 4],
                    level: None,
                },
                Transform::from_translation(fire_at),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(0.05));
        app.update();
        let pos = app.world().get::<Transform>(fire).unwrap().translation;
        assert!(
            pos.y > fire_at.y,
            "expected homing fire to climb toward __Root at y = {}, got {pos}",
            target_at.y + 20.0
        );
    }

    #[test]
    fn homing_fire_strikes_on_timeout_and_wall_frames_and_bursts_at_next() {
        // #7365: `homing::home` updates position and strikes before despawning on timeout/wall,
        // and wall bursts occur at `next` rather than pre-step position.
        let mut app = App::new();
        // Cell (3, 0) blocked (`0x41`), rest walkable (`0x40`).
        app.init_resource::<Time>()
            .insert_resource(crate::terrain::Heights::row(&[
                0x40, 0x40, 0x40, 0x41, 0x40, 0x40,
            ]))
            .insert_resource(Dice(crate::seed::dice(1)))
            .add_message::<crate::fight::Hit>()
            .add_message::<crate::sfx::Play>()
            .add_message::<crate::sfx::PlayAt>()
            .add_message::<Bursts>()
            .add_systems(Update, home);
        let caster_at = crate::iso::ground(0.5, 0.5);
        let caster = app
            .world_mut()
            .spawn((
                Transform::from_translation(caster_at),
                GlobalTransform::from_translation(caster_at),
                Mind::new(caster_at, 0, (false, false), None, [70.0, 180.0], (76, 8)),
                InTheWay::of(0, 0, None),
                Health {
                    current: 100,
                    most: 100,
                    level: 1,
                },
            ))
            .id();
        // Case 1: timeout frame (`left = 0.05`, `dt = 0.05`) stepping onto the hero.
        let hero_at = crate::iso::ground(1.5, 0.5);
        let hero = app
            .world_mut()
            .spawn((
                Transform::from_translation(hero_at),
                GlobalTransform::from_translation(hero_at),
                Body::standing(),
                Health {
                    current: 100,
                    most: 100,
                    level: 1,
                },
            ))
            .id();
        let timeout_start = hero_at - Vec3::X * 12.0;
        let timeout_fire = app
            .world_mut()
            .spawn((
                HomingFire {
                    caster,
                    target: hero,
                    charge: 0.0,
                    left: 0.05,
                    direction: Vec2::X,
                    rise: 0.0,
                    size: 10.0,
                    damages: [12.0, 0.0, 0.0, 0.0],
                    level: None,
                },
                Transform::from_translation(timeout_start),
            ))
            .id();
        // Case 2: wall-hit frame (`left = 5.0`) stepping from cell 2 into blocked cell 3 with no target.
        let wall_aim = app
            .world_mut()
            .spawn((
                Transform::from_translation(crate::iso::ground(4.5, 0.5)),
                GlobalTransform::from_translation(crate::iso::ground(4.5, 0.5)),
            ))
            .id();
        let wall_start = crate::iso::ground(2.95, 0.5);
        let wall_fire = app
            .world_mut()
            .spawn((
                HomingFire {
                    caster,
                    target: wall_aim,
                    charge: 0.0,
                    left: 5.0,
                    direction: Vec2::X,
                    rise: 0.0,
                    size: 10.0,
                    damages: [12.0, 0.0, 0.0, 0.0],
                    level: None,
                },
                Transform::from_translation(wall_start),
            ))
            .id();

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(0.05));
        app.update();

        assert!(app.world().get_entity(timeout_fire).is_err());
        assert!(app.world().get_entity(wall_fire).is_err());
        let hits: Vec<Entity> = app
            .world_mut()
            .resource_mut::<Messages<crate::fight::Hit>>()
            .drain()
            .map(|h| h.target)
            .collect();
        assert_eq!(hits, vec![hero], "timeout frame must still strike hero");
        let bursts: Vec<Vec3> = app
            .world_mut()
            .resource_mut::<Messages<Bursts>>()
            .drain()
            .map(|b| b.at)
            .collect();
        assert_eq!(bursts.len(), 2);
        assert!(
            bursts.iter().any(|&at| at.x > wall_start.x + 1.0),
            "wall burst must occur at `next` (> {}), got {bursts:?}",
            wall_start.x
        );
    }
}
