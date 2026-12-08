//! The split's new creature, made where the hero's items' bonus 846 split a creature that it
//! struck (`fight::resolve`, `opensacred_rules::fight::split`): [`make`] spawns one of its type
//! at its level, of its side and with its items, of the halved health, and marks both split
//! with their white sparks (docs/re/fight.md, "The rare effects").

use bevy::prelude::*;

use crate::ai::Mind;
use crate::npcs::{Arms, Rearms, Spawn};

/// A split as the resolution finds it: the struck creature, the point where its new one stands
/// on the hero's level, and the health that each takes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Split {
    /// The struck creature.
    pub struck: Entity,
    /// Where its new one stands.
    pub at: Vec3,
    /// The level it stands on, the hero's.
    pub level: crate::terrain::Level,
    /// The health of each of the two, the struck one's already set.
    pub health: u32,
}

/// Makes `split`'s new creature (`0x56F185`–`0x56F5E1`): one of the struck one's type in the
/// cell of its point, at its level, of its side, split and fled, so that it neither splits nor
/// flees nor is levelled at its first fight, with the struck one's items in their hands and
/// worn with their values ([`Rearms::copying`]); the struck one marked split too; and the white
/// sparks of both ([`opensacred_rules::particles::SPLIT_FLASH`]). Nothing where the struck one
/// is gone or no creature is made.
pub(crate) fn make(world: &mut World, split: Split) {
    let Some((creature, level, side, hostile, arms)) =
        world.get_entity(split.struck).ok().and_then(|struck| {
            let mind = struck.get::<Mind>()?;
            Some((
                mind.creature,
                mind.level,
                mind.side,
                mind.hostile(),
                struck.get::<Arms>().cloned(),
            ))
        })
    else {
        return;
    };
    let floor = world
        .get_resource::<crate::terrain::Heights>()
        .and_then(|heights| heights.floor(split.level))
        .map_or(0, |(_, floor)| i32::from(floor));
    let (x, y) = crate::paths::cell_of(split.at.x, split.at.z);
    let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
        return;
    };
    let request = Spawn {
        creature,
        cells: vec![(x, y)],
        floor,
        level: Some(level),
        rank: crate::fight::Rank::Common,
        hostile: Some(hostile),
        immortal: false,
        roams: false,
    };
    let made = match world.run_system_cached_with(crate::npcs::spawn_creatures, request) {
        Ok(Ok(made)) => made,
        Ok(Err(e)) => {
            warn!("splits: no {creature} is made: {e}");
            return;
        }
        Err(e) => {
            warn!("splits: no {creature} is made: {e}");
            return;
        }
    };
    let Some(&twin) = made.first() else {
        return;
    };
    info!(
        "splits: {} splits into {twin}, a {creature} of level {level}",
        split.struck
    );
    if let Ok(mut new) = world.get_entity_mut(twin) {
        if let Some(mut mind) = new.get_mut::<Mind>() {
            mind.side = side;
            mind.split_off();
        }
        if let Some(mut health) = new.get_mut::<crate::fight::Health>() {
            health.current = split.health.min(health.most);
        }
        if let Some(arms) = &arms {
            new.insert(Rearms::copying(arms));
        }
    }
    if let Some(mut mind) = world.get_mut::<Mind>(split.struck) {
        mind.split_off();
    }
    for one in [split.struck, twin] {
        crate::group_looks::flash(world, one, opensacred_rules::particles::SPLIT_FLASH);
    }
}
