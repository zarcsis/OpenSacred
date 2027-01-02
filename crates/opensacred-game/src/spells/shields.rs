//! The spells' effects that wait for their clocks and the shields that a creature casts on its
//! friends: [`Shielding`] (holding each queued [`PendingShield`]), its clocks run by [`shield`],
//! [`queue_shield`], [`give`] and [`skin()`] (docs/re/arts.md, "The Mage's other spells";
//! docs/re/effects.md, "The holy shield, the shield wall, the mana's spring and the
//! regeneration").

use super::*;

/// One spell's delayed effects waiting for its object's clock, the stone skin's, the quickening's,
/// the shield wall's or the crusader's strength's: what is left of it in the world's seconds, and
/// the skin its action 6 asks with them, if any, for its seconds (`skins`;
/// docs/decisions/spawning.md, "Following effects go with their bearers").
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "Shielding")]
pub(crate) struct PendingShield {
    /// Remaining seconds until these effects and skin apply.
    pub(super) left: f32,
    /// Effects granted when [`Self::left`] reaches zero, each with its duration in seconds.
    pub(super) effects: Vec<(Effect, f32)>,
    /// Optional skin overlay applied alongside [`Self::effects`].
    #[serde(with = "crate::skins::kept")]
    pub(super) skin: Option<(crate::skins::Overlay, f32)>,
}

/// All delayed buff shields currently waiting on a creature (`STONE_SKIN`, `QUICKENING`,
/// `SHIELD_WALL`, `CRUSADERS_STRENGTH`), each ticking independently so overlapping casts within
/// `SHIELD_TIME` / `WALL_TIME` / `STRENGTH_TIME` do not overwrite each other.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub(crate) struct Shielding(pub(super) Vec<PendingShield>);

impl bevy::ecs::entity::MapEntities for PendingShield {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, _: &mut E) {}
}

/// Queues `pending` onto `target`'s [`Shielding`] component without overwriting earlier pending
/// shields.
pub(crate) fn queue_shield(commands: &mut Commands, target: Entity, pending: PendingShield) {
    commands
        .entity(target)
        .entry::<Shielding>()
        .or_default()
        .and_modify(move |mut shielding| shielding.0.push(pending));
}

/// Returns `entity`'s queued pending shields for a save (`doings`).
pub(crate) fn saved_shieldings(world: &World, entity: Entity) -> Vec<PendingShield> {
    world
        .get::<Shielding>(entity)
        .map(|shielding| shielding.0.clone())
        .unwrap_or_default()
}

/// Restores queued pending shields (and any pre-v176 single `legacy` shield) onto `creature`.
pub(crate) fn restore_shieldings(
    creature: &mut EntityWorldMut<'_>,
    legacy: Option<PendingShield>,
    mut pending: Vec<PendingShield>,
) {
    if let Some(one) = legacy {
        pending.insert(0, one);
    }
    if pending.is_empty() {
        creature.remove::<Shielding>();
    } else {
        creature.insert(Shielding(pending));
    }
}

/// A creature's shield on its friend `bearer` (#1854), at the spell's level `level`: the stone
/// skin's effects once its shield's time runs at the caster's cast rate `rate`, or the fire skin
/// about the friend for the record's value 0 in seconds, striking what is hostile to the caster
/// (the hero), with the record's effects and its turning aside at once.
pub(crate) fn skin(
    commands: &mut Commands,
    data: Option<&crate::game::Data>,
    (record, level): (&opensacred_data::tables::Spell, u32),
    (caster, bearer, on): (Entity, Entity, Level),
    rate: f32,
    damages: [f32; 4],
) {
    if record.id == STONE_SKIN {
        give(commands, bearer, vec![spells::lasting(record, level)]);
        queue_shield(
            commands,
            bearer,
            PendingShield {
                left: SHIELD_TIME / rate.max(f32::EPSILON),
                effects: spells::effects(record, level),
                skin: Some((
                    crate::skins::Overlay::Glow,
                    fight_seconds(spells::value(record, 0, level)),
                )),
            },
        );
        crate::light_strikes::strike(commands, StrikeKind::StoneSkin, (bearer, bearer), rate);
        return;
    }
    let Some(area) = spells::area(FIRE_SKIN) else {
        return;
    };
    let reach = crate::tables::fx_size(data, area.item, area.reach);
    let mut made = commands.spawn((
        Aura {
            caster,
            follows: Some(bearer),
            reach,
            classes: area.classes,
            damages: Some(damages),
            gives: Vec::new(),
            key: FIRE_SKIN,
            level: on,
            left: fight_seconds(spells::value(record, 0, level)),
            cooldown: 0.0,
            strikes: Strikes::About,
        },
        Transform::default(),
        Visibility::Inherited,
        DespawnOnExit(AppState::InGame),
    ));
    // A creature's fire skin looks as its system's, in blue (`fire_skins`), its bearer in a skin
    // of lava for its seconds (`skins`).
    made.insert(crate::fire_skins::Look::Skin {
        hero: false,
        bearer: Some(bearer),
    });
    commands.entity(bearer).insert(crate::skins::Asked(
        crate::skins::Overlay::Lava,
        fight_seconds(spells::value(record, 0, level)),
    ));
    let mut given = vec![spells::lasting(record, level)];
    given.extend(spells::turning(record, level));
    given.extend(spells::effects(record, level));
    give(commands, bearer, given);
}

/// Gives `bearer` the effects `given`, each for its seconds.
pub(crate) fn give(commands: &mut Commands, bearer: Entity, given: Vec<(Effect, f32)>) {
    if given.is_empty() {
        return;
    }
    debug!("spells: {bearer} takes {given:?}");
    commands
        .entity(bearer)
        .entry::<Effects>()
        .or_default()
        .and_modify(move |mut effects| {
            for (effect, seconds) in given {
                effects.add(effect, seconds);
            }
        });
}

/// Runs each waiting spell's clock ([`Shielding`]) and gives its effects as it passes (its
/// system's update and the action 6; docs/decisions/spawning.md, "Following effects go with their
/// bearers").
pub(super) fn shield(
    time: Res<Time>,
    mut commands: Commands,
    mut shields: Query<(Entity, &mut Shielding)>,
) {
    let dt = time.delta_secs();
    for (bearer, mut shielding) in &mut shields {
        let mut ready = Vec::new();
        let mut kept = Vec::new();
        for mut pending in shielding.0.drain(..) {
            pending.left -= dt;
            if pending.left <= 0.0 {
                ready.push(pending);
            } else {
                kept.push(pending);
            }
        }
        shielding.0 = kept;
        if shielding.0.is_empty() {
            commands.entity(bearer).remove::<Shielding>();
        }
        for pending in ready {
            give(&mut commands, bearer, pending.effects);
            // Its overlay with its effects (the event `0x109`).
            if let Some((overlay, seconds)) = pending.skin {
                commands
                    .entity(bearer)
                    .insert(crate::skins::Asked(overlay, seconds));
            }
        }
    }
}
