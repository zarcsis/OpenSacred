//! The Dwarf's spells (docs/re/arts.md, "The Dwarf's"): his war cry's signs to his
//! followers and nearby heroes ([`war_cry_shared`], [`war_cry_shared_hero`], [`war_cry_signed`],
//! [`war_cry_renewal_share`], [`WAR_CRY_MAX_FOLLOWERS`]), the greed's, the burrowing's and the
//! steel's effects ([`GREEDY`], [`treasure`]), the mines ([`MINES_APART`]) and his own effects
//! ([`dwarfs`]).

use super::*;

/// How far from the Dwarf a follower or another player's hero takes his war cry's sign too
/// (`0x5165E4`).
pub const WAR_CRY_SIGN_WITHIN: f32 = 500.0;

/// Exclusive follower-count cap for sharing the Dwarf's war cry (`0x5163BC`: `< 100`; at `100`
/// or more, no follower receives the cry; docs/re/arts.md, "The Dwarf's").
pub const WAR_CRY_MAX_FOLLOWERS: usize = 100;

/// The part of the war cry's value that a follower or nearby hero takes (the float `0x890670`).
const WAR_CRY_SHARED: f32 = 0.5;

/// Floor below which `0x5904E0` substitutes [`WAR_CRY_TINY_FALLBACK`] for the war cry's seconds
/// (the float `0x890C9C`; docs/re/arts.md, "The Dwarf's").
const WAR_CRY_TINY_SECONDS: f32 = 1.2e-7;

/// Denominator used by `0x5904E0` when the war cry's seconds are below [`WAR_CRY_TINY_SECONDS`].
const WAR_CRY_TINY_FALLBACK: f32 = 0.5;

/// The Dwarf's war cry's `effects` as a follower takes them anew: each at half the second's
/// value, for as long and keyed alike (`0x5163BC` to `0x5165E4`, the values `0x516582`–
/// `0x5165C7`; docs/re/arts.md, "The Dwarf's", #3431).
pub fn war_cry_shared(effects: &[(Effect, f32)]) -> Vec<(Effect, f32)> {
    let half = effects
        .get(1)
        .map_or(0.0, |(second, _)| second.value * WAR_CRY_SHARED);
    effects
        .iter()
        .map(|&(effect, seconds)| {
            (
                Effect {
                    value: half,
                    ..effect
                },
                seconds,
            )
        })
        .collect()
}

/// The Dwarf's war cry's `effects` as another player's hero within [`WAR_CRY_SIGN_WITHIN`] takes
/// them anew (`0x5166DD`–`0x516726`; docs/re/arts.md, "The Dwarf's"): half of each effect's own
/// value, for as long and keyed alike.
pub fn war_cry_shared_hero(effects: &[(Effect, f32)]) -> Vec<(Effect, f32)> {
    effects
        .iter()
        .map(|&(effect, seconds)| {
            (
                Effect {
                    value: effect.value * WAR_CRY_SHARED,
                    ..effect
                },
                seconds,
            )
        })
        .collect()
}

/// Regeneration share returned by `0x5904E0` and clamped by `0x51682D`–`0x51688A`
/// (docs/re/arts.md, "The Dwarf's"): `0.0` when no held effect's value was raised, else
/// `left / denom` clamped to `0.0..=1.0`, where `left` is the remaining seconds of the last
/// raised effect and `denom` is [`WAR_CRY_TINY_FALLBACK`] when `seconds < WAR_CRY_TINY_SECONDS`,
/// else `seconds`.
pub fn war_cry_renewal_share(raised_left: Option<f32>, seconds: f32) -> f32 {
    let Some(left) = raised_left else {
        return 0.0;
    };
    let denom = if seconds < WAR_CRY_TINY_SECONDS {
        WAR_CRY_TINY_FALLBACK
    } else {
        seconds
    };
    (left / denom).clamp(0.0, 1.0)
}

/// Whether a follower `distance` from the Dwarf on the ground takes his war cry's sign as well
/// as its effects: within [`WAR_CRY_SIGN_WITHIN`] (`0x5165E4`).
pub fn war_cry_signed(distance: f32) -> bool {
    distance < WAR_CRY_SIGN_WITHIN
}

/// The greed's effect (`crate::fight::effects::SHIELDS`): `D`'s multiplier times 100 over its
/// value, and its whole value the level at which the record's value 1 is the drops' `s`
/// (`0x53464E`; docs/re/items.md).
pub const GREEDY: u32 = 42;
/// The burrowing's effect, under which the Dwarf's pace is 0 (`0x56377E`).
pub const BURROWED: u32 = 58;
/// The steel's effect, which divides the physical resistance of what he strikes by its value
/// over 100 (`0x56C723`).
pub const PIERCES: u32 = 56;

/// The Dwarf's mines (`0x7BA8D0`, `0x7BB0B0`, `0x5B0719`, `0x5B094A`): how near another mine keeps
/// the sign from laying one, how near a hostile creature sets one off (its size and the
/// creature's), how far from it he stands for that, and how long it lies before it goes off by
/// itself; its explosion is the bomb trap's (the object 794, [`crate::arts::EXPLOSION_REACH`]).
pub const MINE_ITEM: u32 = 1153;
pub const MINES_APART: f32 = 50.0;
pub const MINE_REACH: f32 = 90.0;
pub const MINE_SAFE: f32 = 100.0;
pub const MINE_LIFE: f32 = 30.0;

/// The Dwarf's own effects of `spell` at the level `level`, keyed by the spell, for its value 0
/// at its level (`0x7BB8D0`, `0x7B9C80`, `0x7BA240`): the greed's [`GREEDY`] of the whole value
/// `L` and the value of its defence's pair, 100 + 10·L; the burrowing's [`BURROWED`]; the steel's
/// [`PIERCES`] of its physical resistance's pair, 100 + 15·L, the effect 1 of its attack's pair
/// over 100 and the effect 2 of 0; none for another spell.
pub fn dwarfs(spell: &Spell, level: u32) -> Vec<(Effect, f32)> {
    let pair = |at: usize| {
        let [base, step] = spell.effects[at].map(u32::from);
        to_f32(base + step * level)
    };
    let effect = |id: u32, whole: u32, value: f32| Effect {
        id,
        whole: i32::try_from(whole).unwrap_or(i32::MAX),
        value,
        art: u32::from(spell.id),
        level: 0,
    };
    let effects = match spell.id {
        GREED => vec![effect(GREEDY, level, pair(5))],
        BURROWING => vec![effect(BURROWED, 0, 0.0)],
        STEEL => vec![
            effect(PIERCES, 0, pair(6)),
            effect(1, 0, pair(4) / 100.0),
            effect(2, 0, 0.0),
        ],
        _ => Vec::new(),
    };
    let seconds = to_f32(value(spell, 0, level));
    effects.into_iter().map(|e| (e, seconds)).collect()
}

/// The drops' `s` of a killer that holds the greed's effect of the whole value `level`: the record
/// 55's value 1 at that level, 15 + 5·L (`0x53464E`).
pub fn treasure(greed: &Spell, level: u32) -> u32 {
    value(greed, 1, level)
}
