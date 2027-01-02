//! The terror sprinter mage's aura (docs/re/arts.md, "The creatures' own spells"): its key on the
//! mage and the aura ([`aura`], [`SprintersAura`]), which spreads to the sprinters about it
//! ([`spread`]).

use super::*;

/// The terror sprinter mage's aura as its cast acts ([`SprintersAura`]).
pub(super) fn aura(acts: &mut Acts, caster: &Caster, spelled: &Spelled) {
    let Acts { commands, .. } = acts;
    let Caster { entity, cast, .. } = *caster;
    let Spelled {
        record,
        level,
        here,
        ..
    } = *spelled;
    // The mage's own key for the aura's life, and the aura that spreads to the
    // sprinters about it (`0x7C1390`).
    let effect = opensacred_rules::fight::Effect {
        id: SPRINTERS_AURA_KEY,
        whole: 0,
        value: 0.0,
        art: u32::from(cast.spell),
        level: 0,
    };
    commands
        .entity(entity)
        .entry::<crate::effects::Effects>()
        .or_default()
        .and_modify(move |mut effects| {
            effects.add(effect, casts::SPRINTERS_AURA_LIFE);
        });
    let mut given = spells::effects(record, level);
    let seconds = given.first().map_or(
        f32::from(u16::try_from(spells::value(record, 0, level)).unwrap_or(0)),
        |&(_, seconds)| seconds,
    );
    given.push((
        opensacred_rules::fight::Effect {
            id: SPRINTERS_DAMAGE,
            whole: 0,
            value: SPRINTERS_DAMAGE_VALUE,
            art: u32::from(cast.spell),
            level: 0,
        },
        seconds,
    ));
    commands.spawn((
        SprintersAura {
            mage: entity,
            left: casts::SPRINTERS_AURA_LIFE + casts::SPRINTERS_AURA_FADE,
            cooldown: 0.0,
            given,
        },
        Transform::from_translation(here),
        DespawnOnExit(AppState::InGame),
    ));
    crate::terror_sprinters::show(
        commands,
        crate::terror_sprinters::Aura {
            bearer: entity,
            copy: false,
            seconds: casts::SPRINTERS_AURA_LIFE,
        },
    );
}

/// The terror sprinter mage's aura (`FX_TERRORSPRINTER`, 1167, of the spell 72): it follows the
/// mage for its life, and once a second gives each terror sprinter within its reach that holds
/// no effect keyed by 72 the aura's copy: the record's effects and the physical damage's effect,
/// keyed by 72, for the record's value 0 in seconds (`0x5B1C20`).
#[derive(Component, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SprintersAura {
    #[serde(with = "crate::names::required")]
    pub(super) mage: Entity,
    pub(super) left: f32,
    pub(super) cooldown: f32,
    pub(super) given: Vec<(opensacred_rules::fight::Effect, f32)>,
}

/// The effect the aura gives the mage, its key for the aura's life, and the physical damage's
/// effect of its copy.
pub(super) const SPRINTERS_AURA_KEY: u32 = 35;
pub(super) const SPRINTERS_DAMAGE: u32 = 3;
pub(super) const SPRINTERS_DAMAGE_VALUE: f32 = 4.0;

/// Whether a creature at `at` on the ground of the size `size` stands in a sprinters' aura of
/// reach `reach` (`items.pak +0x14` of 1167) at `here`: within the aura's size and its own
/// (`0x5B1C20`).
pub(super) fn in_aura(here: Vec2, at: Vec2, reach: f32, size: f32) -> bool {
    (at - here).length() < reach + size
}

/// Spreads each sprinters' aura ([`SprintersAura`]): none while its mage stands off the timer
/// (`sectors::OffTimer`), its time and cooldown running on, as the original's aura stands with its
/// mage's idle sector (docs/decisions/spawning.md, "Following effects go with their bearers").
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
pub(super) fn spread(
    mut commands: Commands,
    (time, data): (Res<Time>, Option<Res<crate::game::Data>>),
    mut auras: Query<(Entity, &mut SprintersAura, &mut Transform)>,
    mages: Query<
        (
            &GlobalTransform,
            Option<&InTheWay>,
            Has<crate::sectors::OffTimer>,
        ),
        Without<SprintersAura>,
    >,
    creatures: Query<
        (
            Entity,
            &GlobalTransform,
            &Mind,
            Option<&InTheWay>,
            Option<&crate::effects::Effects>,
            Option<&crate::arrows::Size>,
        ),
        Without<Dies>,
    >,
) {
    let dt = time.delta_secs();
    for (entity, mut aura, mut transform) in &mut auras {
        aura.left -= dt;
        let Ok((mage, mage_way, idle)) = mages.get(aura.mage) else {
            commands.entity(entity).despawn();
            continue;
        };
        if aura.left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        transform.translation = mage.translation();
        aura.cooldown = (aura.cooldown - dt).max(0.0);
        if aura.cooldown > 0.0 || idle {
            continue;
        }
        let here = transform.translation.xz();
        let mage_level = mage_way.and_then(|way| way.level);
        let reach = crate::tables::fx_size(
            data.as_deref(),
            casts::SPRINTERS_AURA_ITEM,
            casts::SPRINTERS_AURA_REACH,
        );
        let mut gathered = false;
        for (sprinter, at, mind, way, effects, size) in &creatures {
            let size = size.map_or(opensacred_rules::arrows::size(0), |size| size.0);
            if way.is_some_and(|way| !way.creature)
                || way.and_then(|way| way.level) != mage_level
                || !casts::sprinter(mind.creature)
                || !in_aura(here, at.translation().xz(), reach, size)
            {
                continue;
            }
            gathered = true;
            if !effects.is_some_and(|effects| effects.holds_any(&[casts::SPRINTERS_AURA])) {
                debug!(
                    "creature_casts: the aura of {} reaches {sprinter}",
                    aura.mage
                );
                let given = aura.given.clone();
                crate::terror_sprinters::show(
                    &mut commands,
                    crate::terror_sprinters::Aura {
                        bearer: sprinter,
                        copy: true,
                        seconds: given.first().map_or(0.0, |&(_, seconds)| seconds),
                    },
                );
                commands
                    .entity(sprinter)
                    .entry::<crate::effects::Effects>()
                    .or_default()
                    .and_modify(move |mut effects| {
                        for (effect, seconds) in given {
                            effects.add(effect, seconds);
                        }
                    });
            }
        }
        if gathered {
            aura.cooldown = 1.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprinters_aura_lives_through_phase_two_and_spreads_from_dead_non_destroyed_mage() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_systems(Update, spread);
        let mage = app
            .world_mut()
            .spawn((
                GlobalTransform::from_xyz(0.0, 0.0, 0.0),
                InTheWay {
                    stands: opensacred_rules::ways::InTheWay {
                        stops: true,
                        hostile: true,
                        creature: true,
                    },
                    level: None,
                },
                Dies::unkilled(),
            ))
            .id();
        let sprinter = app
            .world_mut()
            .spawn((
                GlobalTransform::from_xyz(50.0, 0.0, 0.0),
                Mind::new(
                    Vec3::new(50.0, 0.0, 0.0),
                    1,
                    (false, false),
                    None,
                    [70.0, 180.0],
                    (211, 2),
                ),
                InTheWay {
                    stands: opensacred_rules::ways::InTheWay {
                        stops: true,
                        hostile: true,
                        creature: true,
                    },
                    level: None,
                },
            ))
            .id();
        let aura = app
            .world_mut()
            .spawn((
                SprintersAura {
                    mage,
                    left: casts::SPRINTERS_AURA_LIFE + casts::SPRINTERS_AURA_FADE,
                    cooldown: 8.2,
                    given: vec![(
                        opensacred_rules::fight::Effect {
                            id: SPRINTERS_DAMAGE,
                            whole: 0,
                            value: SPRINTERS_DAMAGE_VALUE,
                            art: u32::from(casts::SPRINTERS_AURA),
                            level: 0,
                        },
                        5.0,
                    )],
                },
                Transform::from_xyz(0.0, 0.0, 0.0),
            ))
            .id();
        // Advance 8.2 s (past 8.0 s active time, into 0.5 s phase-2 fade) with a dead mage:
        // aura stays alive and spreads to the nearby sprinter!
        crate::fx::tests::tick(app.world_mut(), 8.2);
        app.world_mut().run_system_cached(spread).unwrap();
        assert!(app.world().get_entity(aura).is_ok());
        assert!(
            app.world()
                .get::<crate::effects::Effects>(sprinter)
                .is_some_and(|e| e.holds_any(&[casts::SPRINTERS_AURA]))
        );
        // Advance 0.4 s more (past 8.5 s total): aura ends.
        crate::fx::tests::tick(app.world_mut(), 0.4);
        app.world_mut().run_system_cached(spread).unwrap();
        assert!(app.world().get_entity(aura).is_err());
    }
}
