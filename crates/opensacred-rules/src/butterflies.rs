//! The butterflies' swarms (docs/re/effects.md, "The butterflies"; `cParticleSystem_butterfly`,
//! `0x79B020`): a swarm rolled as it is made ([`Swarm::new`]), its butterflies' rolls and their
//! flutter about the point above it ([`Fly`]), in the effects' frame and the models' units. A
//! swarm wanders as [`crate::particles::wandered`] and [`crate::particles::bounced`] turn it.

use crate::particles::{rolled_colour, unit};
use crate::spawning::Dice;

/// The swarms an entry of the butterflies makes (the event of kind 10).
pub const SWARMS: u32 = 10;
/// One swarm in this many glows (the event's `+0x38` of 1).
pub const GLOWS_ONE_IN: u32 = 31;
/// A butterfly's flutter's speed and pull toward the point above the swarm, that point's height,
/// and its life's fall a second; in the models' units.
pub const FLUTTER: f32 = 13.0;
pub const PULL: f32 = 8.0;
pub const ABOVE: f32 = 50.0;
pub const LIFE_FALL: f32 = 100.0;
/// A butterfly's whole life, from which it falls and to which it loops.
pub const LIFE: f32 = 255.0;
/// The block's colour and its spread, a colour of its own for each butterfly (`0xFF808080` ±
/// `0x7F7F7F`, `0x79B7F5`, `0x79B7FF`).
pub const COLOUR: [f32; 3] = [128.0 / 255.0; 3];
pub const SPREAD: [f32; 3] = [127.0 / 255.0; 3];

/// A swarm as it is made: the way it goes in the effects' frame, how fast it turns, in radians a
/// second, and goes, in the frame's units a second, whether it glows, and its butterflies.
#[derive(Clone, Debug, PartialEq)]
pub struct Swarm {
    pub way: [f32; 2],
    pub turn: f32,
    pub speed: f32,
    pub glow: bool,
    pub flies: Vec<Fly>,
}

impl Swarm {
    /// A swarm rolled by `dice`: one in [`GLOWS_ONE_IN`] glows, its way any, its turn up to 0.3,
    /// its speed 20 to 40, whole, and 3 to 6 butterflies ([`Fly::new`]).
    pub fn new(dice: &mut impl Dice) -> Self {
        let glow = dice.below(GLOWS_ONE_IN) == 0;
        let way = normalized([signed(dice), signed(dice)]);
        let way = if way == [0.0; 2] { [1.0, 0.0] } else { way };
        let turn = unit(dice) * 0.3;
        let speed = (20.0 * (1.0 + unit(dice))).floor();
        let count = 3 + dice.below(4);
        Self {
            way,
            turn,
            speed,
            glow,
            flies: (0..count).map(|_| Fly::new(dice)).collect(),
        }
    }
}

/// A butterfly: its offset from its swarm and its velocity a second, in the models' units, the
/// seconds to its next turn, its life and its colour, of 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Fly {
    pub offset: [f32; 3],
    pub velocity: [f32; 3],
    pub timer: f32,
    pub life: f32,
    pub colour: [f32; 3],
}

impl Fly {
    /// A butterfly rolled by `dice`: 5 about its swarm along the ground and 8 to 32 over it,
    /// still, its turn at once, its whole life, and its colour ([`COLOUR`], [`SPREAD`]).
    pub fn new(dice: &mut impl Dice) -> Self {
        let offset = [
            5.0 * signed(dice),
            5.0 * signed(dice),
            20.0 + 12.0 * signed(dice),
        ];
        Self {
            offset,
            velocity: [0.0; 3],
            timer: 0.0,
            life: LIFE,
            colour: rolled_colour(COLOUR, SPREAD, dice),
        }
    }

    /// Runs the butterfly `dt` seconds on: its life falls, looping; at its turn, every 0.5 to
    /// 1.2 s, a velocity of [`FLUTTER`] any way and [`PULL`] toward the point [`ABOVE`] its
    /// swarm; and it moves along its velocity.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        self.life -= LIFE_FALL * dt;
        if self.life < 0.0 {
            self.life += LIFE;
        }
        self.timer -= dt;
        if self.timer <= 0.0 {
            self.timer = 0.5 + 0.7 * unit(dice);
            let wander = normalized([signed(dice), signed(dice), signed(dice)]);
            let [x, y, z] = self.offset;
            let pull = normalized([-x, -y, ABOVE - z]);
            self.velocity = std::array::from_fn(|k| wander[k] * FLUTTER + pull[k] * PULL);
        }
        for (offset, velocity) in self.offset.iter_mut().zip(self.velocity) {
            *offset += velocity * dt;
        }
    }
}

/// A number of `[−1, 1]` by `dice`.
fn signed(dice: &mut impl Dice) -> f32 {
    unit(dice) * 2.0 - 1.0
}

/// `v` of unit length, 0 where it has none.
fn normalized<const N: usize>(v: [f32; N]) -> [f32; N] {
    let recip = 1.0 / v.iter().map(|c| c * c).sum::<f32>().sqrt();
    if recip.is_finite() && recip > 0.0 {
        v.map(|c| c * recip)
    } else {
        [0.0; N]
    }
}

#[cfg(test)]
mod tests;
