//! The burns of the effect 62 (#760; docs/re/arts.md, "The Daemon's"), which the Daemon's 1101 and
//! the like give: their caster keeps them, one a target, each striking its target about once a
//! second, at once the first time, with its damage in its kind for its seconds
//! (`opensacred_rules::arts::Burn`), the fight's hit of fixed damages, which always lands; a burn
//! ends with its seconds or with its target gone or dead. A burn in fire sets its target ablaze as
//! it is added, about a third of its bones burning (`burning_bones`, #4098).

use bevy::prelude::*;
use opensacred_rules::arts::Burn;

use crate::fight::{self, Health};
use crate::frame::{Playing, Step};
use crate::npcs::Dies;

/// The damage kind of a burn that sets its target ablaze (`0x584E17`).
const FIRE: usize = 1;

/// A caster's burns: each its target and its burn, and the targets of those in fire added since
/// the last run with their seconds, to set ablaze.
#[derive(Component, Clone, Debug, Default)]
pub struct Burns {
    burns: Vec<(Entity, Burn)>,
    ablaze: Vec<(Entity, f32)>,
}

impl Burns {
    /// Adds `burn` on `target`, refused where a burn of the caster's holds on that target
    /// already (the adder `0x584DDB`): whether it was added.
    pub fn add(&mut self, target: Entity, burn: Burn) -> bool {
        if self.burns.iter().any(|&(on, _)| on == target) {
            return false;
        }
        if burn.kind == FIRE {
            self.ablaze.push((target, burn.left));
        }
        self.burns.push((target, burn));
        true
    }
}

/// Sets each target of a burn in fire just added ablaze, where it is a creature
/// (`0x584E17`, #4098), then steps each caster's burns and strikes as they come due (`0x562730` at
/// `0x563786`).
fn burn(
    mut commands: Commands,
    time: Res<Time>,
    mut casters: Query<(Entity, &mut Burns)>,
    targets: Query<&Health, Without<Dies>>,
    mut hits: MessageWriter<fight::Hit>,
) {
    let dt = time.delta_secs();
    for (caster, mut burns) in &mut casters {
        for (target, seconds) in std::mem::take(&mut burns.ablaze) {
            if targets.contains(target) {
                crate::burning_bones::blaze(&mut commands, target, seconds);
            }
        }
        burns.burns.retain_mut(|(target, burn)| {
            let Ok(health) = targets.get(*target) else {
                return false;
            };
            if health.current == 0 {
                return false;
            }
            if burn.step(dt) {
                debug!("burns: {caster} burns {target} for {:?}", burn.damages());
                hits.write(fight::Hit {
                    attacker: caster,
                    target: *target,
                    share: 1.0,
                    ranged: false,
                    art: None,
                    fixed: Some(burn.damages()),
                    sure: true,
                    poison: false,
                    ward: false,
                    hurled: false,
                    object: false,
                    mount: false,
                    marks: false,
                });
            }
            !burn.over()
        });
    }
}

/// The burns.
pub struct BurnsPlugin;

impl Plugin for BurnsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, burn.after(Step::Npcs).in_set(Playing));
    }
}
