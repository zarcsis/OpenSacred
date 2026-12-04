//! The fight's rules as far as the game follows them (docs/re/fight.md): the creatures' levels
//! and the bosses' and champions' ranks, their health, their attack, defence, damage and
//! resistances by their skills, their items, their sets and their effects, a strike's hit, its
//! damage, its poison and its rare effects, the terror, the items' values and their maker, the
//! regeneration, the hero's experience and levels, the skills' effects as the statistics window
//! lists them, and the health rings. `opensacred-game` (`fight`) keeps the components, the
//! resources and the systems that call them; this module is the rules alone.

use std::collections::HashMap;

use opensacred_data::tables::{Balance, Creature, Weapon, WeaponModifier};

use crate::arts;
use crate::drops::Difficulty;
use crate::set_bonuses::Special;
use crate::spawning::{Dice, SpawnValues};

/// The hero's first level, at which a new hero starts (`Experience::default`) and by which the
/// start script's creatures are made.
pub const HERO_LEVEL: u32 = 1;
/// The share of the cap of a creature's damage to a player by the difficulty, bronze's first
/// (the floats `0x890670`, `0x8912B0`, `0x89090C`, `0x8912B4`, and none on niobium), and the
/// cap's factor (`0x8912B8`; [`Rules::player_cap`]).
const CAPS: [f32; 5] = [0.5, 0.625, 0.75, 0.875, 1.0];
const CAP_FACTOR: f32 = 0.32258;

/// The kinds of damage: physical, fire, magic and poison.
pub const KINDS: usize = 4;

/// The rows of the table of `A` and `D` at `0x956C80`, all alike: the per cent of the attributes
/// `a0` and `a2` that the attack takes, and of an item's `A`, and the same of the defence
/// (docs/re/fight.md, "An NPC's attack, defence and damage").
const ATTACK: [f32; 3] = [50.0, 50.0, 100.0];
const DEFENCE: [f32; 3] = [20.0, 80.0, 100.0];

/// The hero's experience, which its kills earn (`0x57D860`), its level by it (`0x57F8D0`), the
/// attribute and skill points its levels gave (`0x57E160`), which [`Base::raise_attribute`] and
/// [`Base::raise_skill`] spend, and the skills it may still learn ([`Base::learn`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Experience {
    pub points: u64,
    pub level: u32,
    pub attribute_points: u32,
    pub skill_points: u32,
    to_learn: u32,
    /// The skills learnt, whose slots count in the skill points as they did open.
    learnt: u32,
}

impl Default for Experience {
    fn default() -> Self {
        Self {
            points: 0,
            level: HERO_LEVEL,
            attribute_points: 0,
            skill_points: 0,
            to_learn: 0,
            learnt: 0,
        }
    }
}

/// The skill slots a hero holds at the start (**hypothesis**, docs/re/fight.md).
const HELD_SKILLS: u32 = 2;
/// The highest level (`0x57F8D0`).
const TOP_LEVEL: u32 = 216;

impl Experience {
    /// The experience of a hero carried from its file (`0x585260`; docs/02 §9, "The creature";
    /// #2362): its `points` at its `level`, the attribute and skill points and the skills to learn
    /// that the file leaves it, and the skills it learnt, those of its `held` slots past the two it
    /// started with.
    pub fn carried(
        (points, level): (u64, u32),
        (attribute_points, skill_points, to_learn): (u32, u32, u32),
        held: u32,
    ) -> Self {
        Self {
            points,
            level,
            attribute_points,
            skill_points,
            to_learn,
            learnt: held.saturating_sub(HELD_SKILLS),
        }
    }

    /// The experience of a creature that is no hero, `points` at its level `level`, with no
    /// points to spend nor skills to learn (the game counts none of those that `addExperience`
    /// gives it, which it never spends; docs/re/character.md, #1546).
    pub fn of_creature(points: u64, level: u32) -> Self {
        Self {
            points,
            level,
            ..Self::default()
        }
    }

    /// The skills it may still learn (`+0x44`).
    pub fn to_learn(&self) -> u32 {
        self.to_learn
    }

    /// Adds `earned` (`0x57E160`), the experience held below the top level's end, and gives the
    /// levels it reaches: for each, an attribute point, and for each level `p` reached, half,
    /// rounded up, of the skill slots held and open (two held, one more open from each of the
    /// balance's `skilllearn` levels up to `p`); returns whether the level grew.
    pub fn add(&mut self, earned: u64, rules: &Rules) -> bool {
        self.points = (self.points + earned).min(level_end(TOP_LEVEL) - 1);
        let reached = level_of(self.points, self.level);
        if reached <= self.level {
            return false;
        }
        let from = self.level;
        for p in from + 1..=reached {
            let opened = rules
                .skill_levels
                .iter()
                .filter(|&&t| from < t && t <= p)
                .count();
            let n = HELD_SKILLS + self.learnt + self.to_learn + u32::try_from(opened).unwrap_or(0);
            self.skill_points += n.div_ceil(2);
        }
        self.attribute_points += reached - from;
        let opened = rules
            .skill_levels
            .iter()
            .filter(|&&t| from < t && t <= reached)
            .count();
        self.to_learn += u32::try_from(opened).unwrap_or(0);
        self.level = reached;
        true
    }
}

/// The experience at which level `level` ends (`0x57F6E0`):
/// `⌊(L⁴ + 40L³ + 150L² + 200L − 90)/100⌋·100`.
pub fn level_end(level: u32) -> u64 {
    let l = u64::from(level);
    (l.pow(4) + 40 * l.pow(3) + 150 * l.pow(2) + 200 * l).saturating_sub(90) / 100 * 100
}

/// The level of `points` of experience (`0x57F8D0`): the one whose span holds them, at most 216,
/// the level `current` while they are below the first level's end.
pub fn level_of(points: u64, current: u32) -> u32 {
    if points < level_end(1) {
        return current;
    }
    (1..TOP_LEVEL)
        .take_while(|&level| level_end(level) <= points)
        .last()
        .map_or(current, |level| level + 1)
}

/// The experience that the level's setter gives a creature at its level `level` (`0x564D60`):
/// the end of the level before, 0 below level 2.
pub fn level_start(level: u32) -> u64 {
    if level < 2 { 0 } else { level_end(level - 1) }
}

/// Adds a kill's `earned` experience to the `points` of a creature that is no hero, at its level
/// `level` (`addExperience`, `0x57E160`, #690), held below the top level's end; the level of its
/// new points where that is above `level`, which the level's setter then gives it, held
/// ([`Rank::held`]). The attribute and skill points that the original counts at each such level
/// an NPC never spends.
pub fn creature_earns(points: &mut u64, level: u32, earned: u64) -> Option<u32> {
    *points = (*points + earned).min(level_end(TOP_LEVEL) - 1);
    let reached = level_of(*points, level);
    (reached > level).then_some(reached)
}

/// The factor of the most health of a boss or a champion of class 10, the dragons and the flyers,
/// by the difficulty (`0x5658F0` at `0x565AF1`, the doubles `0x891288`, `0x891280` and
/// `0x8907B0`): 1.8 on bronze, 2.8 on silver, 4 from gold up ([`Rank::health`]).
const FLYERS_HEALTH: [f32; 3] = [1.8, 2.8, 4.0];

/// A creature's rank (docs/re/fight.md, "Bosses and champions"): a boss (`+0x1F4` bit
/// `0x80000`), a champion (`+0x2B8` bit `0x40`, with a champion's levelling, `+0xB0` bit
/// `0x400`), a champion's levelling alone, or neither.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Rank {
    #[default]
    Common,
    Boss,
    Champion,
    /// A champion's levelling without the champion's mark (#621): a fill's 343 or 212, made at
    /// the marker level 1 and levelled at its first fight as a champion is, with the champions'
    /// drops' bonus and none of the factors of the levels (#615); the factors of its health, its
    /// attack and defence and the drop's chance, which the mark gates, are a common creature's.
    Levelled,
}

impl Rank {
    /// The rank of a fill's creature of type `creature` (`FillSector`, `0x47E6B7`): the types
    /// 203, 342 and 349 champions; 343 and 212 a champion's levelling alone (`0x47E6F3`, after a
    /// roll of 5 for 343 that changes nothing); 37, 48, 55 and 84 a boss or a champion by a coin,
    /// 127 and 49 so in one case of two; else, `hostile` to the hero, a champion when a roll of 0
    /// to 1,000 is below `HarteSau`.
    pub fn of_fill<D: Dice>(creature: u32, hostile: bool, rng: &mut D, rules: &Rules) -> Self {
        let coin = |rng: &mut D| {
            if rng.below(2) == 1 {
                Self::Boss
            } else {
                Self::Champion
            }
        };
        match creature {
            203 | 342 | 349 => Self::Champion,
            343 | 212 => Self::Levelled,
            37 | 48 | 55 | 84 => coin(rng),
            127 | 49 if rng.below(2) == 0 => coin(rng),
            _ if hostile && to_f32(rng.below(1001)) < rules.ranks.champions => Self::Champion,
            _ => Self::Common,
        }
    }

    /// The rank of a `CreateNPC`'s creature of the level tag `0x1F`, `tag` (`0x4843C9`): a boss
    /// for [`BOSS_TAG`], else common (the bosses of the tag `0x72`, which only the dynamic quests'
    /// records carry, are not followed).
    pub fn of_tag(tag: u32) -> Self {
        if tag == BOSS_TAG {
            Self::Boss
        } else {
            Self::Common
        }
    }

    /// Its level, made at the hero's level `hero` after the survival counter `played` (`0x550E50`):
    /// the hero's plus `LevelUpBoss` or `LevelUpChamp` (a champion's levelling alone too, which
    /// the strike levels as it does a champion, `0x56B682`), at least `OffLevel` plus the
    /// sector's lowest, and unless its type is big at most `LevelKap` plus the sector's highest
    /// plus the same; then through the difficulty's scaling of the levels with the survival counter
    /// (`0x5510C5`–`0x55122C`, [`played_level`]), which the original takes where its opponent is a
    /// player; a common creature's `level`.
    pub fn level(
        self,
        level: u32,
        (hero, played): (u32, Played),
        values: &SpawnValues,
        big: bool,
        rules: &Rules,
    ) -> u32 {
        let up = match self {
            Self::Common => return level,
            Self::Boss => rules.ranks.level_up[0],
            Self::Champion | Self::Levelled => rules.ranks.level_up[1],
        };
        let mut target = hero + up;
        let top = rules.ranks.cap + values.highest + up;
        if !big && target > top {
            target = top;
        }
        played_level(
            target.max(rules.ranks.off + values.lowest).max(1),
            played,
            rules,
        )
    }

    /// The level that the level's setter gives a creature of this rank and of type `creature`,
    /// which is no horse, asked for `level` without the difficulty's raise (`0x564D60` with `a` 1
    /// and `b` 0, as `addExperience` calls it, #690), in a sector of `values`: a common creature's
    /// held as [`held_level`] holds it; a boss's or a champion's, marked, at `LevelUpBoss` or
    /// `LevelUpChamp` more, and not at all for a big type.
    pub fn held(
        self,
        level: u32,
        values: Option<&SpawnValues>,
        creature: u32,
        big: bool,
        rules: &Rules,
    ) -> u32 {
        let up = match self {
            Self::Common | Self::Levelled => {
                return held_level(level, values, creature, false, rules);
            }
            Self::Boss => rules.ranks.level_up[0],
            Self::Champion => rules.ranks.level_up[1],
        };
        if big {
            return level;
        }
        level.min(most_level(values, creature, rules) + up)
    }

    /// The factor of its most health (`0x5658F0`): `HPFakBoss` or `HPFakChamp`, three times for
    /// the types 701, 137 and 53, and for a creature of class 10 times its difficulty's factor
    /// ([`FLYERS_HEALTH`]).
    pub fn health(self, creature: u32, class: u8, rules: &Rules) -> f32 {
        let factor = match self {
            Self::Common | Self::Levelled => return 1.0,
            Self::Boss => rules.ranks.health[0],
            Self::Champion => rules.ranks.health[1],
        };
        match (creature, class) {
            (701 | 137 | 53, _) => 3.0 * factor,
            (_, 10) => FLYERS_HEALTH[rules.of.index().min(2)] * factor,
            _ => factor,
        }
    }

    /// Its attack's and its defence's factors (`0x56B9AC`): `AWFak…` and `VWFak…`.
    pub fn fight(self, rules: &Rules) -> [f32; 2] {
        match self {
            Self::Common | Self::Levelled => [1.0, 1.0],
            Self::Boss => rules.ranks.fight[0],
            Self::Champion => rules.ranks.fight[1],
        }
    }

    /// Its kill's factor of the experience (`0x57D860`): twice for a boss, 1.5 times for a
    /// champion; a champion's levelling alone a common creature's (**hypothesis**: which bit
    /// gives the factor is not read, #621).
    pub fn experience(self) -> f32 {
        match self {
            Self::Common | Self::Levelled => 1.0,
            Self::Boss => 2.0,
            Self::Champion => 1.5,
        }
    }

    /// Its kill's experience of `earned`, what its level and worth earn ([`experience_of`]):
    /// times its factor, whole (**hypothesis**: the order of the factors makes no difference but
    /// at the least of 1).
    pub fn earned(self, earned: u32) -> u32 {
        whole(to_f32(earned) * self.experience())
    }
}

/// The balance's values of the bosses and the champions: the chance in 1,001 of a champion
/// (`HarteSau`), the levels above the hero's (`LevelUpBoss`, `LevelUpChamp`), the difficulty's
/// `OffLevel` and `LevelKap` by its column, and the factors of the health (`HPFak…`) and of the
/// attack and the defence (`AWFak…`, `VWFak…`), the boss's first.
#[derive(Clone, Debug, PartialEq)]
struct Ranks {
    champions: f32,
    level_up: [u32; 2],
    off: u32,
    cap: u32,
    health: [f32; 2],
    fight: [[f32; 2]; 2],
}

impl Default for Ranks {
    /// The original's values.
    fn default() -> Self {
        Self {
            champions: 20.0,
            level_up: [2, 2],
            off: 0,
            cap: 0,
            health: [2.5, 2.0],
            fight: [[1.5, 2.0], [1.3, 1.5]],
        }
    }
}

impl Ranks {
    fn of(b: &Balance, column: usize) -> Self {
        let default = Self::default();
        let f = |name: &str, or: f32| b.f32(name).unwrap_or(or);
        let u = |name: &str, or: u32| {
            b.i32(name)
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(or)
        };
        let row = |name: &str, or: u32| {
            b.row_i32(name, column)
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(or)
        };
        Self {
            champions: f("HarteSau", default.champions),
            level_up: [u("LevelUpBoss", 2), u("LevelUpChamp", 2)],
            off: row("OffLevel", default.off),
            cap: row("LevelKap", default.cap),
            health: [f("HPFakBoss", 2.5), f("HPFakChamp", 2.0)],
            fight: [
                [f("AWFakBoss", 1.5), f("VWFakBoss", 2.0)],
                [f("AWFakChamp", 1.3), f("VWFakChamp", 1.5)],
            ],
        }
    }
}

/// How many values a row of the bands of the levels holds (`0x56A890`).
const BANDS: usize = 5;

/// The balance's rows of the factor of a creature's strike at the hero by its level
/// (`0x56A890`): the factors (`WaffenAll`, five floats) and the levels that start the bands
/// (`AllOverLv`, five integers).
#[derive(Clone, Debug, PartialEq)]
struct Bands {
    factors: [f32; BANDS],
    levels: [i32; BANDS],
}

impl Default for Bands {
    /// The original's values.
    fn default() -> Self {
        Self {
            factors: [0.6, 0.65, 0.75, 0.85, 0.95],
            levels: [0, 4, 10, 20, 35],
        }
    }
}

impl Bands {
    /// The factors of the creatures' spells' damage (`MagieAll`), on the same levels (`0x56A800`).
    fn magic() -> Self {
        Self {
            factors: [0.58, 0.63, 0.68, 0.76, 0.85],
            ..Self::default()
        }
    }

    /// The rows of `b`, the factors of its row `factors`, each value `default`'s where the
    /// balance lacks it.
    fn of(b: &Balance, factors: &str, default: &Self) -> Self {
        Self {
            factors: std::array::from_fn(|i| b.row_f32(factors, i).unwrap_or(default.factors[i])),
            levels: std::array::from_fn(|i| b.row_i32("AllOverLv", i).unwrap_or(default.levels[i])),
        }
    }

    /// The factor at the level `level` (`0x56A890`): the band `i` is the first of the first three
    /// whose levels hold it, `levels[i] ≤ L ≤ levels[i + 1]`, else the fourth whatever the level
    /// (the loop ends on its last band without its test); the factor
    /// `factors[i] + (factors[i + 1] − factors[i])/(L − levels[i])` on the x87 unit at the
    /// world's 53 bits, the step divided by the level's distance from the band's start rather
    /// than interpolated (a quirk): 0.65 at level 1, 0.6125 at 4, 0.75 at 5, 0.667 at 10, 0.85
    /// at 11, 0.76 at 20, 0.95 at 21 and toward 0.85 above. A factor not above 0 is 1; at a
    /// level at its band's start (the level 0 alone, on file) the step is divided by zero, as the
    /// original's x87 unit divides it with its exceptions masked: infinite where the step rises,
    /// which the player's cap then holds (#2870), and 1 where it is 0.
    fn factor(&self, level: u32) -> f64 {
        let l = i32::from(u16::try_from(level).unwrap_or(u16::MAX));
        let i = (0..BANDS - 2)
            .find(|&i| self.levels[i] <= l && l <= self.levels[i + 1])
            .unwrap_or(BANDS - 2);
        let over = l.wrapping_sub(self.levels[i]);
        let (from, to) = (f64::from(self.factors[i]), f64::from(self.factors[i + 1]));
        let factor = (to - from) / f64::from(over) + from;
        // Not above 0, a NaN among them, as the unit's comparison finds it unordered.
        if factor > 0.0 { factor } else { 1.0 }
    }
}

/// The experience that a hero of level `hero` earns for a creature of level `level` worth
/// `[a, b]` (`0x57D860`): `a + E·b`, `E` the level on bronze's scale, the game's, times the
/// difficulty's `ProzExp`, times the factor of the levels (`0x551530`): with
/// `r = (E + 9)/(H + 9)` against the threshold `t` of the test of the levels (`takes_on`), 0.04
/// up to `t`, then `(r − t)/(UnterExpVoll − t)`, 1 from `UnterExpVoll` to `ObereEXPVoll`,
/// `ObereEXPVoll/r` above, at least 0.04, and 1 for none; above `LevelKap`, read by the
/// difficulty itself and none above gold, the hero's level `H` takes it down by `(LevelKap/H)²`,
/// from level 100 the decay of a high hero (`0x57E050`), and above the difficulty's levels the
/// fade of a difficulty outgrown ([`fade`]); at least 1, whole. No bonuses of the killer
/// ([`experience_with`]), bosses or champions.
pub fn experience_of(worth: [u16; 2], level: u32, hero: u32, rules: &Rules) -> u32 {
    experience_with(worth, level, hero, rules, (0.0, 0.0))
}

/// [`experience_of`] with the killer's `bonus`, the shares of the kill's base experience that it
/// earns more, added to the base after `LevelKap`'s cut (`0x57D860` at `0x57DD83`): its items'
/// effect 843 ([`items_experience`]) and the values of its blue potions' effects (the effect 33
/// of the whole value 5, at `0x57DC62`; `potions::mentored`); and its sets' share `sets`, by
/// which the experience grows after the levels' weighing (`0x57DDE3`,
/// `set_bonuses::Stats::experience`, #1727). The others (the stats' `+0x4F0` bit `0x800000`'s, a
/// network game's team's) are not followed.
pub fn experience_with(
    [a, b]: [u16; 2],
    level: u32,
    hero: u32,
    rules: &Rules,
    (bonus, sets): (f32, f32),
) -> u32 {
    let [share, anteil, voll, upper] = rules.experience;
    let level = rules.on_bronze(level);
    let (e, h) = (to_f32(level), to_f32(hero));
    let mut x = (f32::from(a) + e * f32::from(b)) * share;
    let cap = rules.level_cap;
    if cap > 0.0 && h > cap {
        x *= cap * cap / (h * h);
    }
    x = stored(f64::from(x) * f64::from(bonus) + f64::from(x));
    x *= weighing(level, hero, (anteil, voll, upper));
    if sets > 0.0 {
        x *= 1.0 + sets;
    }
    if x <= 0.0 {
        x = 1.0;
    }
    x *= decay(hero) * fade(h, rules.start_levels);
    whole(x.max(1.0))
}

impl Rules {
    /// The levels' weighing's terms of the balance: `UnterExpAnteil`, `UnterExpVoll` and
    /// `ObereEXPVoll` ([`weighing`]).
    pub fn weighing_terms(&self) -> (f32, f32, f32) {
        let [_, anteil, voll, upper] = self.experience;
        (anteil, voll, upper)
    }
}

/// The factor of the levels (`0x551530`, docs/re/fight.md, "The hero's levels"), which the kill's
/// experience and the drops take, of a creature of level `level` on bronze's scale against a hero
/// of level `hero`: with `r = (E + 9)/(H + 9)` against the threshold `t` (`(H + 6)/(H + 9)` up to
/// level 10, `(H − 6)/(H + 9)` from 92, else `anteil`), 0.04 up to `t`, then
/// `(r − t)/(voll − t)`, 1 from `voll` to `upper`, `upper/r` above; at least 0.04.
pub fn weighing(level: u32, hero: u32, (anteil, voll, upper): (f32, f32, f32)) -> f32 {
    let (e, h) = (to_f32(level), to_f32(hero));
    let r = (e + 9.0) / (h + 9.0);
    let t = match hero {
        0..=10 => (h + 6.0) / (h + 9.0),
        92.. => (h - 6.0) / (h + 9.0),
        _ => anteil,
    };
    let factor = if r <= t {
        0.04
    } else if r > upper {
        upper / r
    } else if r >= voll {
        1.0
    } else {
        (r - t) / (voll - t)
    };
    factor.max(0.04)
}

/// How long a health ring shows, in seconds of the world's ticks (the creature's `+0x20C`, run
/// down at each tick and held at 0, `0x537ECD`–`0x537F01`; #2486): the hero's while it fights, 4
/// (an attack's target, a strike, an art); while a hostile creature is near, 1, though it held more;
/// a creature's that the hero strikes, hit or missed, 7 (`0x56B610`); a creature's under the
/// cursor or, with Alt held, any hostile one's in view, at least 1 (`0x61258A`, `0x599ACC`).
pub const RING_FIGHTS: f32 = 4.0;
pub const RING_NEAR: f32 = 1.0;
pub const RING_STRUCK: f32 = 7.0;
/// How near a hostile creature shows the hero's ring (`0x547070`, its look every 0.3 s): 350, or
/// 1,000 with a bow, a crossbow or a gun in a hand.
pub const RING_NEAR_WITHIN: f32 = 350.0;
pub const RING_NEAR_RANGED: f32 = 1000.0;

/// A health ring's alpha of 255 at `timer` seconds left (`0x599D42`): whole from half a second,
/// `⌊512·t⌋` below it.
pub fn ring_alpha(timer: f32) -> u8 {
    if timer >= 0.5 {
        255
    } else {
        u8::try_from(whole_part(512.0 * timer).min(255)).unwrap_or(255)
    }
}

/// A health ring's half side, in world units, of a creature of the size `size` (`items.pak +0x14`,
/// 50 for 0, `0x428CE0`), `hero` the hero's (`0x599D08`–`0x599DA3`): half its size, whole; where
/// that is exactly 50, a third of its reach against itself ([`crate::minds::reach`]); the hero's
/// times 3/2, whole.
pub fn ring_half_side(size: u32, hero: bool) -> u32 {
    let half = size / 2;
    let half = if half == 50 {
        crate::minds::reach(size, size) / 3
    } else {
        half
    };
    if hero { half * 3 / 2 } else { half }
}

/// The colour of a hostile creature's health ring, of its level `level` on bronze's scale against
/// the hero's `hero` (`0x599B71`–`0x599E3C`): with `r = (E + 9)/(H + 9)`, the threshold `t` of the
/// factor of the levels ([`weighing`]) and `q = (r − t)/(UnterExpVoll − t)`: grey where `r` is not
/// above `t` or `q` not above 0.04, as the creatures that fight none (`takes_on`); from green to
/// yellow below `UnterExpVoll`; from yellow to red up to `ObereEXPVoll`, `s` the share of the way;
/// red above it; each part truncated.
pub fn ring_colour(level: u32, hero: u32, rules: &Rules) -> [u8; 3] {
    let [_, anteil, voll, upper] = rules.experience;
    let (e, h) = (to_f32(level), to_f32(hero));
    let r = (e + 9.0) / (h + 9.0);
    let t = match hero {
        0..=10 => (h + 6.0) / (h + 9.0),
        92.. => (h - 6.0) / (h + 9.0),
        _ => anteil,
    };
    let byte = |value: f32| u8::try_from(whole_part(value).min(255)).unwrap_or(255);
    let q = (r - t) / (voll - t);
    if r <= t || q <= 0.04 {
        [128, 128, 128]
    } else if r < voll {
        [
            byte(43.0 + 177.0 * q),
            byte(221.0 + 19.0 * q),
            byte(15.0 + 23.0 * (1.0 - q)),
        ]
    } else if r <= upper {
        let s = (r - voll) / (upper - voll);
        [
            byte(220.0 + 35.0 * s),
            byte(240.0 * (1.0 - s)),
            byte(15.0 * (1.0 - s)),
        ]
    } else {
        [255, 0, 0]
    }
}

/// How far a champion's or a boss's symbol under it has turned about the upright at `ms`
/// milliseconds of the real clock, in radians (`0x4087E0`: the timer's counter in milliseconds,
/// its low 16 bits, times 2π/16,384): once round in 16.384 s, its turn starting again every
/// 65.536 s.
pub fn symbol_turn(ms: u64) -> f32 {
    let ms = u16::try_from(ms & 0xFFFF).unwrap_or(0);
    f32::from(ms) * std::f32::consts::TAU / 16_384.0
}

/// A champion's or a boss's symbol's half side, in world units, of a creature of the size `size`
/// (`items.pak +0x14`, 50 for 0; `0x59A025`–`0x59A033`, `0x4087E0`): twice half its size, whole.
pub fn symbol_half_side(size: u32) -> u32 {
    size / 2 * 2
}

/// The fan of a health ring's fill at the share `health` of its most, `r` its half side
/// (`0x4080C0`): its centre, then the square's edge from `(0, r)` toward `(r, r)` and round, up to
/// where the ray at `2π·health` from `+y` toward `+x` meets it; none for no health.
pub fn ring_pie(health: f32, r: f32) -> Vec<[f32; 2]> {
    let health = health.clamp(0.0, 1.0);
    let edge: [[f32; 2]; 9] = [
        [0.0, r],
        [r, r],
        [r, 0.0],
        [r, -r],
        [0.0, -r],
        [-r, -r],
        [-r, 0.0],
        [-r, r],
        [0.0, r],
    ];
    // The vertex `2 + ⌊8h⌋`, at most the ninth, takes the ray's point; the fan draws up to it.
    let last = usize::try_from(whole_part(8.0 * health))
        .unwrap_or(0)
        .min(7)
        + 1;
    let angle = std::f32::consts::TAU * health;
    let (x, y) = angle.sin_cos();
    let reach = x.abs().max(y.abs()).max(f32::EPSILON);
    let mut fan = vec![[0.0, 0.0]];
    fan.extend_from_slice(&edge[..last]);
    fan.push([x * r / reach, y * r / reach]);
    fan
}

/// The decay of the experience of a hero of level `hero` (`0x57E050`): 1 up to level 99,
/// `0.985^(H − 99)` to 124, `0.98^(H − 99)` to 149, `0.975^(H − 109)` from 150.
pub fn decay(hero: u32) -> f32 {
    let power = |base: f32, from: u32| base.powf(to_f32(hero.saturating_sub(from)));
    match hero {
        0..=99 => 1.0,
        100..=124 => power(0.985, 99),
        125..=149 => power(0.98, 99),
        _ => power(0.975, 109),
    }
}

/// The fade of a difficulty outgrown (`0x57D860`, its cases at `0x57DEB2`): 1 up to `S1 + 10`,
/// then `(S2 + 1 − H)/(S2 − S1 − 9)`, at least 0, of the difficulty's `S1` and `S2`
/// ([`Rules::start_levels`]), and 1 where it has none.
fn fade(h: f32, start_levels: Option<[f32; 2]>) -> f32 {
    let Some([s1, s2]) = start_levels else {
        return 1.0;
    };
    if h <= s1 + 10.0 {
        return 1.0;
    }
    ((s2 + 1.0 - h) / (s2 - s1 - 9.0)).max(0.0)
}

/// The row `StartLevMulti` on file, which the fade reads where the balance lacks it.
const START_LEVELS: [f32; 5] = [20.0, 60.0, 100.0, 140.0, 180.0];
/// The fade's `S2` on platinum, a constant of the code where the other difficulties read the row
/// (`0x57DF94`: the float 207 at `0x8912DC` over `197 − S1`).
const PLATINUM_FADE_END: f32 = 206.0;

/// The fade's `S1` and `S2` on `difficulty` ([`fade`], `0x57DEB2`'s cases), of the row
/// `StartLevMulti` whose values `row` reads by their indices: the values `d + 1` and `d + 2` up
/// to gold, the fifth and [`PLATINUM_FADE_END`] on platinum, none on niobium.
fn start_levels(difficulty: Difficulty, row: impl Fn(usize) -> f32) -> Option<[f32; 2]> {
    match difficulty.index() {
        d @ 0..=2 => Some([row(d + 1), row(d + 2)]),
        3 => Some([row(4), PLATINUM_FADE_END]),
        _ => None,
    }
}

/// A creature's regeneration (`0x562730`): its value (`+0x138`) and what it has gathered toward
/// its next health (`+0x13C`, a whole number).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Regenerates {
    pub value: f32,
    kept: u32,
}

impl Regenerates {
    pub fn new(value: f32) -> Self {
        Self { value, kept: 0 }
    }

    /// Gathers `value · rate · seconds`, the seconds of the world's tick, and gives the health it
    /// makes (`0x562730`): the sum with what was kept taken whole at each tick, each 4,096 of it
    /// one health, the remainder kept the low ten bits of what was gathered when it gives any
    /// (the original's mask `0x3FF`, not `0xFFF`), so that a tick's step above 1,024 loses its
    /// overshoot's 1,024s (#616). A creature at its most health, `full`, or at 0 gathers
    /// nothing and keeps nothing.
    pub fn gather(&mut self, rate: f32, seconds: f32, full: bool) -> u32 {
        if full {
            self.kept = 0;
            return 0;
        }
        let gathered = whole_f64(
            f64::from(self.value) * f64::from(rate) * f64::from(seconds) + f64::from(self.kept),
        );
        if gathered < 4096 {
            self.kept = gathered;
            return 0;
        }
        self.kept = gathered & 0x3FF;
        gathered >> 12
    }
}

/// The regeneration value of a creature of `base` at level `level` (`0x5796A0`): `2·a3`, its
/// attribute 3 raised by its level (`1.5·a3` and `a3` of a hostile creature on platinum and
/// niobium, [`Hardened`]), times 1 plus its skill 10's per cent (`0x566070`), taken whole (`+0x138`
/// is a whole number, which the skill's case stores with `_ftol`).
pub fn regeneration(base: &Base, level: u32, skills: &[(u8, u32)], rules: &Rules) -> f32 {
    regeneration_with(base, level, skills, &[], rules)
}

/// [`regeneration`] with the creature's effects `effects` (#651): before the skill, the effect 12
/// takes the value times 1 plus its own, truncated (`0x5796A0`).
pub fn regeneration_with(
    base: &Base,
    level: u32,
    skills: &[(u8, u32)],
    effects: &[Effect],
    rules: &Rules,
) -> f32 {
    let b3 = base.hardened.attribute(u32::from(base.attributes[3]));
    let mut value = to_f32(
        base.hardened
            .regeneration(grown_by(b3, level) + u32::from(base.extras[3])),
    );
    for effect in effects.iter().filter(|e| e.id == effects::REGENERATION) {
        value = quickened(value, f64::from(effect.value) + 1.0);
    }
    let skill: f32 = skills
        .iter()
        .filter(|&&(skill, _)| skill == 10)
        .map(|&(_, at)| curve(rules.curves.regeneration, at) / 100.0)
        .sum();
    to_f32(whole(value * (1.0 + skill)))
}

/// How near its nearest hostile puts the hero in the fight, in world units, but where it holds a
/// ranged weapon ([`in_fight_within`]).
pub const IN_FIGHT_WITHIN: f32 = 350.0;

/// How near its nearest hostile puts the hero in the fight, in world units: the client's `+0x200`
/// bit `0x8000`, which the hero's look sets and clears (`0x547070`), in which the hero stands in
/// its fight stance and regenerates at `RegInFight`: within [`IN_FIGHT_WITHIN`], within 1,000
/// where it holds a `ranged` weapon (the kinds 7, 12, 13 and 14, `0x427A40`, `0x427ED0`; #2914).
pub fn in_fight_within(ranged: bool) -> f32 {
    if ranged { ENEMY_NEAR } else { IN_FIGHT_WITHIN }
}
/// How near a hostile makes the hero regenerate at `RegEnemyNear` (`0x562730`).
const ENEMY_NEAR: f32 = 1000.0;

impl Rules {
    /// The level at which a creature that is no player's and lacks a spell makes it, as every
    /// creature's spells do (`0x580A10`, docs/re/ai.md, "The creatures' spells"): `⌊level / 5⌋ +
    /// 1`, times `SpellFakBoss` for a boss and `SpellFakChamp` for a champion, truncated.
    pub fn creature_spell_level(&self, level: u32, rank: Rank) -> u32 {
        let factor = match rank {
            Rank::Boss => self.spell_ranks[0],
            Rank::Champion => self.spell_ranks[1],
            Rank::Common | Rank::Levelled => 1.0,
        };
        whole_f64(f64::from(level / 5 + 1) * f64::from(factor))
    }

    /// The factor of the damage of a creature's spell of the level `level` (`0x56A800`):
    /// `MagieAll` at `5L − 2` by the bands of `AllOverLv`, with the quirk of the weapons' factor
    /// (`0x56A890`): 0.597 at the level 1, 0.79 at 5, toward 0.76 above.
    pub fn creature_spell_damage(&self, level: u32) -> f64 {
        self.magic.factor((5 * level).saturating_sub(2))
    }

    /// The rate of a creature's regeneration (`0x562730`): an NPC's `RegInFight`; the hero's
    /// `RegInFight` in the fight, the nearest hostile of its look (`hostile`, its distance, if one
    /// is found) within [`in_fight_within`] of whether it holds a `ranged` weapon, `RegEnemyNear`
    /// within 1,000, else `RegNoEnemy`.
    pub fn regeneration_rate(&self, hero: bool, hostile: Option<f32>, ranged: bool) -> f32 {
        let [fighting, near, alone] = self.regeneration;
        match hostile {
            _ if !hero => fighting,
            Some(distance) if distance < in_fight_within(ranged) => fighting,
            Some(distance) if distance <= ENEMY_NEAR => near,
            _ => alone,
        }
    }
}

/// The balance's values that a creature's fight takes: the points of the level's factor of the
/// health of a creature not a hero (`HP_s1`…`HP_w5`) and the difficulty's `ProzHP`; the offset
/// of the level's factor of the attributes (`BalStatOff`), the divisors of each kind's damage
/// and resistance multipliers (`BalChar*D`, `BalChar*R`) and of the resistances
/// (`BalanceRes*`), and the factors of all damages and resistances (`BalanceDmg`, `BalanceRes`);
/// the experience's factor of the difficulty (`ProzExp`) and the levels' (`UnterExpAnteil`,
/// `UnterExpVoll`, `ObereEXPVoll`); the difficulty's factors of the strikes between the hero and
/// the creatures (`ProzAW`, `ProzDmg`, `ProzRes`) and its scaling of the creatures' levels
/// (`BaseOffLevel`, `OffLevelProz`), each the balance's row's value of its column; the hero's rates
/// of regeneration fighting, with a
/// hostile near and without (`RegInFight`, `RegEnemyNear`, `RegNoEnemy`); the distances and the
/// share of the range's factor of an attack (`FernAWMin`, `FernAWMax`, `FernAWProz`); the
/// bands of the factor of a creature's strike at the hero by its level (`WaffenAll`,
/// `AllOverLv`); the factor of each arrow of a multi-shot, to the power of their number
/// (`Multipfeil`, `0x56D173`); the divisor of the attribute `a0`'s part of the Gladiator's
/// 1016's effect (`BalanceGeschick`, [`Rules::glance_factor`]); and the span of the items'
/// values that their levels spread over (`SpawnWeaponMin`, `SpawnWeaponMax`, [`item_level`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    points: Vec<(f32, f32)>,
    factor: f32,
    stat_offset: f32,
    damage_divisors: [f32; KINDS],
    resistance_divisors: [f32; KINDS],
    resistances: [f32; KINDS],
    balance: [f32; 2],
    experience: [f32; 4],
    difficulty: [f32; 3],
    scale: [f32; 2],
    cap: f32,
    regeneration: [f32; 3],
    /// How the difficulty hardens a creature hostile to the hero.
    hardened: Hardened,
    /// The difficulty they are of, on which the item maker makes the items (#2266).
    of: Difficulty,
    curves: Curves,
    effects: EffectCurves,
    level_cap: f32,
    /// The fade's `S1` and `S2` of the difficulty ([`fade`]): the row `StartLevMulti`'s values
    /// `d + 1` and `d + 2` up to gold, its fifth and [`PLATINUM_FADE_END`] on platinum, none on
    /// niobium (`0x57DEB2`'s cases).
    start_levels: Option<[f32; 2]>,
    skill_levels: [u32; 6],
    ranks: Ranks,
    range: [f32; 3],
    bands: Bands,
    /// The factors of the creatures' spells' damage by their levels (`MagieAll`, `0x56A800`).
    magic: Bands,
    /// The factors of the level of a spell that a boss and a champion lacking it make
    /// (`SpellFakBoss`, `SpellFakChamp`, `0x580A10`).
    spell_ranks: [f32; 2],
    multi_shot: f32,
    geschick: f32,
    /// The hundredths that a level of the Daemon's form raises a kind's second damage multiplier
    /// by (`DaemonDamageBonus`, `0x57B57F`).
    daemon_damage: f32,
    /// The terror's base (`SchreckenBase`, `0x5903F0`).
    terror_base: i32,
    /// The dragons' fires on the ground's damages of the four kinds a level (`dragonfire_dmg_ph`,
    /// `_fi`, `_ma` and `_po`, `0x5AF7C5`).
    dragon_fire: [f32; 4],
    /// The dryad ghosts' damages of the four kinds (`dryadghost_dmg_ph`, `_fi`, `_ma` and `_po`,
    /// the balance's `0x1104` to `0x1110`).
    dryad_ghost: [f32; 4],
    /// The spit's damages of the four kinds a level (`spiderpuke_dmg_ph`, `_fi`, `_ma` and `_po`,
    /// the balance's `0x12CC` to `0x12D8`).
    spit: [f32; 4],
    /// The last fight's slaves' strike's damages of the four kinds (`shaddar_slave_dmg_ph`, `_fi`,
    /// `_ma` and `_po`, the balance's `0x968` to `0x974`) and their wandering speed
    /// (`shaddar_slave_speed`, `0x978`; #2919).
    shaddar_slave: [f32; 4],
    shaddar_slave_speed: f32,
    spawn_weapon: [f32; 2],
    /// The rare effects' parameters `(a, b, c)` of the balance's tail's fifth table, by their
    /// effects (`0x5F23A0`), and the factor of the wounds' damage (`TollwutFactor`).
    rare: Vec<(u32, [f32; 3])>,
    tollwut: f32,
    /// The share of the effect 842's raise that the strike keeps (`Painkiller`, the balance's
    /// `0x12B8`), and the life leech's factor of the distance (`Leechfactor`, `0x12BC`) and
    /// whether the distance counts (`LeechWithDist`, `0x12C8`).
    painkiller: f32,
    leech_factor: f32,
    leech_with_distance: bool,
    /// The combat master's exchange's prices of two, three and four runes (`lotto2` to `lotto4`,
    /// the words from `0xAD4B34`; [`Rules::exchange_price`]).
    exchange: [u32; 3],
    /// The riding skill's curve of a rider's `A` multiplier, per cent (`ReitenSkOff`,
    /// `ReitenSKLev`, `ReitenSKMW`, `0xAD578C` to `0xAD5794`; [`combat_with`]).
    riding: [f32; 3],
    /// The chance in 1,000 at a tick that a creature stands off from a player's hero held by a
    /// knock-back (`SleepIdleSetIdleChance`, `0xAD577C`; [`Rules::stands_off`]).
    stands_off: u32,
}

impl Default for Rules {
    /// Without the balance, no factor of the health, and the original's values of the rest.
    fn default() -> Self {
        Self {
            points: Vec::new(),
            factor: 1.0,
            stat_offset: 20.0,
            damage_divisors: [220.0, 440.0, 220.0, 440.0],
            resistance_divisors: [280.0, 280.0, 320.0, 260.0],
            resistances: [22.0, 17.0, 17.0, 25.0],
            balance: [1.0, 1.0],
            experience: [1.0, 0.85, 1.0, 1.1],
            difficulty: [0.65, 0.9, 1.0],
            scale: [0.0, 0.0],
            cap: CAPS[0],
            regeneration: [36.0, 48.0, 128.0],
            curves: Curves::default(),
            effects: EffectCurves::default(),
            level_cap: 50.0,
            start_levels: Some([START_LEVELS[1], START_LEVELS[2]]),
            skill_levels: [3, 6, 12, 20, 30, 50],
            ranks: Ranks::default(),
            range: [250.0, 1000.0, 0.25],
            bands: Bands::default(),
            magic: Bands::magic(),
            spell_ranks: [1.4, 1.2],
            multi_shot: 0.83,
            geschick: 200.0,
            daemon_damage: 2.0,
            terror_base: 25,
            dragon_fire: [2.0, 2.5, 0.0, 0.0],
            dryad_ghost: [2.0, 2.5, 0.0, 0.0],
            spit: [1.0, 0.0, 0.0, 5.0],
            shaddar_slave: [100.0; 4],
            shaddar_slave_speed: 85.0,
            spawn_weapon: [25.0, 275.0],
            rare: Vec::new(),
            tollwut: 1.0,
            painkiller: 100.0,
            leech_factor: 1_300.0,
            leech_with_distance: true,
            exchange: [100, 500, 2_000],
            riding: [67.0, 30.0, 100.0],
            stands_off: 20,
            hardened: Hardened::No,
            of: Difficulty::Bronze,
        }
    }
}

/// How the difficulty hardens a creature hostile to the hero as its stats are recomputed
/// (`0x5796A0`, at `0x579B27`; docs/re/fight.md, "The difficulty"; #1125): on platinum and on
/// niobium its attribute 3 is 1.5 and 2 times its type's, its attack speed and its pace start from
/// 170 and 160, and 200 and 190, and its regeneration value is 1.5 and 1 times its attribute 3,
/// in place of twice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Hardened {
    #[default]
    No,
    Platinum,
    Niobium,
}

impl Hardened {
    /// How `difficulty` hardens a hostile creature.
    pub fn on(difficulty: Difficulty) -> Self {
        match difficulty {
            Difficulty::Platinum => Self::Platinum,
            Difficulty::Niobium => Self::Niobium,
            _ => Self::No,
        }
    }

    /// The attribute 3 of the type's `b3`: 1.5 times it on platinum, truncated, twice on niobium.
    fn attribute(self, b3: u32) -> u32 {
        match self {
            Self::No => b3,
            Self::Platinum => whole_f64(f64::from(b3) * 1.5),
            Self::Niobium => 2 * b3,
        }
    }

    /// The attack speed and the pace that the recomputation starts from, where it sets them.
    fn speeds(self) -> Option<(f32, f32)> {
        match self {
            Self::No => None,
            Self::Platinum => Some((170.0, 160.0)),
            Self::Niobium => Some((200.0, 190.0)),
        }
    }

    /// The regeneration value of the grown attribute 3 `a3`: twice it, 1.5 times on platinum,
    /// truncated, once on niobium.
    fn regeneration(self, a3: u32) -> u32 {
        match self {
            Self::No => 2 * a3,
            Self::Platinum => 3 * a3 / 2,
            Self::Niobium => a3,
        }
    }
}

impl Rules {
    /// The rules of the balance `balance` on bronze, the original's values where it lacks them
    /// (the health's factors 1).
    pub fn of(balance: Option<&Balance>) -> Self {
        Self::at(balance, Difficulty::Bronze)
    }

    /// A sector's levels `values` raised by the difficulty's additions, as `CreateNPC` and
    /// `FillSector` take them (`0x48440E`, `0x47CEEF`, docs/re/spawning.md): the lowest by
    /// `OffLevel` and the highest by `LevelKap` of its column, both 0 on bronze; a bound of 0, which
    /// a sector without levels has, stays.
    pub fn raised(&self, values: &SpawnValues) -> SpawnValues {
        let raise = |bound: u32, by: u32| {
            if bound > 0 {
                bound.saturating_add(by)
            } else {
                0
            }
        };
        SpawnValues {
            lowest: raise(values.lowest, self.ranks.off),
            highest: raise(values.highest, self.ranks.cap),
            ..*values
        }
    }

    /// The level that a script's `CreateObj` makes an item at for a hero of level `hero` in a
    /// sector of the levels `values` (`0x487B8A`…`0x487CA6`, docs/re/netscript.md, "The items'
    /// levels"): the hero's level held at most at the sector's highest and then at least at its
    /// lowest, each raised by the difficulty's addition (`OffLevel` to the lowest, `LevelKap` to
    /// the highest, 0 on bronze) and then by its per cent `OffLevelProz`, truncated, so that the
    /// lowest prevails; the hero's level itself in a sector without levels or of a highest of 0.
    pub fn script_level(&self, hero: u32, values: Option<&SpawnValues>) -> u32 {
        let Some(values) = values.filter(|values| values.highest > 0) else {
            return hero;
        };
        let (lowest, highest) = self.item_bounds(values);
        let level = if hero == 0 {
            highest
        } else {
            hero.min(highest)
        };
        level.max(lowest)
    }

    /// A sector's levels `values` as the items that the scripts and the containers make take them
    /// (`0x487B8A`, `0x5D58A7`): the lowest raised by `OffLevel` and the highest by `LevelKap` of
    /// the difficulty's column (0 on bronze), each then by its per cent `OffLevelProz`, truncated.
    fn item_bounds(&self, values: &SpawnValues) -> (u32, u32) {
        let per_cent = whole(self.scale[1]);
        let scaled = |bound: u32| {
            bound.saturating_add(
                u32::try_from(u64::from(bound) * u64::from(per_cent) / 100).unwrap_or(u32::MAX),
            )
        };
        (
            scaled(values.lowest.saturating_add(self.ranks.off)),
            scaled(values.highest.saturating_add(self.ranks.cap)),
        )
    }

    /// The level that the item maker of a container's contents makes an item at for the hero of
    /// level `hero`, the container standing in a sector of the levels `values` (`0x5D57C0`,
    /// docs/re/containers.md, "The contents"): a roll `R(H, ⌊1.05·H⌋)`, the factor the float a
    /// little below 1.05, held at most at a bound. In a sector of levels the bound is the greater
    /// of its lowest and of the least of 1 and its highest, both raised as [`Self::item_bounds`]
    /// raises them, so that the lowest bounds the level (**confirmed** in the running original,
    /// #2858: a hero of level 30 made a chest's items at 1 in the sector 50,39 of the levels 1 to
    /// 4 and at 18 in the sector 97,10 of 18 to 31); in a sector without levels, or of a highest of
    /// 0, the bound is a roll of its own as the first, drawn before it.
    pub fn contained_level(
        &self,
        hero: u32,
        values: Option<&SpawnValues>,
        dice: &mut impl Dice,
    ) -> u32 {
        let roll = |dice: &mut _| {
            let most = truncated(f64::from(NEAR_HERO) * f64::from(hero));
            let level = crate::drops::between(i64::from(hero), most, dice);
            u32::try_from(level).unwrap_or(hero)
        };
        let bound = match values.filter(|values| values.highest > 0) {
            Some(values) => {
                let (lowest, highest) = self.item_bounds(values);
                highest.min(1).max(lowest)
            }
            None => roll(dice),
        };
        roll(dice).min(bound)
    }

    /// The level that a quest's reward (`Gewinn`) makes its item at for the hero of level `hero`
    /// standing in a sector of the levels `values` (`0x4AC940` at `0x4AD8CB`…`0x4ADA15`): the
    /// bound 1, or in a sector of levels the greater of its lowest and of the least of 1 and its
    /// highest, both raised as [`Self::item_bounds`] raises them, as a container's
    /// ([`Self::contained_level`]); the bound scaled by the difficulty with a survival counter of 0
    /// (`0x552230(b, 0)`); then the roll `R(H, ⌊1.05·H⌋)` held at most at it. So on bronze the item
    /// is at most at the sector's lowest, and at 1 in a sector without levels (#2872).
    pub fn reward_level(
        &self,
        hero: u32,
        values: Option<&SpawnValues>,
        dice: &mut impl Dice,
    ) -> u32 {
        let bound = values
            .filter(|values| values.highest > 0)
            .map_or(1, |values| {
                let (lowest, highest) = self.item_bounds(values);
                highest.min(1).max(lowest)
            });
        let bound = played_level(bound, Played::default(), self);
        let most = truncated(f64::from(NEAR_HERO) * f64::from(hero));
        let roll = crate::drops::between(i64::from(hero), most, dice);
        u32::try_from(roll).unwrap_or(hero).min(bound)
    }

    /// The level that a container's gold is made for, of the hero of level `hero` standing in a
    /// sector of the levels `values` (`0x4A0CE5`): the hero's level held at most at the sector's
    /// highest raised by `LevelKap` (not by `OffLevelProz`), the hero's own in a sector without
    /// levels or of a highest of 0.
    pub fn gold_level(&self, hero: u32, values: Option<&SpawnValues>) -> u32 {
        values
            .filter(|values| values.highest > 0)
            .map_or(hero, |values| {
                hero.min(values.highest.saturating_add(self.ranks.cap))
            })
    }

    /// The level of a horse that a trader's stock makes again (`0x537270`), for a hero of level
    /// `hero` in a sector of the levels `values`: the hero's level held at least at the sector's
    /// lowest raised by `OffLevel` and at most at its highest raised by `LevelKap`, else the
    /// hero's plus the roll `roll` (`rand() & 1`, 0 or 1); the hero's level itself in a sector
    /// of no lowest or no highest.
    pub fn restock_level(&self, hero: u32, values: Option<&SpawnValues>, roll: u32) -> u32 {
        let Some(values) = values.filter(|values| values.lowest > 0 && values.highest > 0) else {
            return hero;
        };
        let lowest = values.lowest.saturating_add(self.ranks.off);
        let highest = values.highest.saturating_add(self.ranks.cap);
        if hero < lowest {
            lowest
        } else if hero > highest {
            highest
        } else {
            hero + roll
        }
    }

    /// The difficulty's factor of a creature's attack and defence (`ProzAW`) as the getters of a
    /// creature not a hero give them (`0x56AA10`, `0x56AA90`), 0.65 on bronze.
    pub fn creatures_aw(&self) -> f32 {
        self.difficulty[0]
    }

    /// The most damage that a creature of level `level` deals a player in a strike (`0x56B130`
    /// at `0x56DA04`…`0x56DA9F`): `(6·(E + 9))^1.5 · 0.32258 · m`, `E` its level on bronze's scale
    /// ([`Rules::on_bronze`]) and `m` the difficulty's share ([`CAPS`]), on the x87 unit.
    pub fn player_cap(&self, level: u32) -> f64 {
        let e = f64::from(self.on_bronze(level));
        (6.0 * (e + 9.0)).powf(1.5) * f64::from(CAP_FACTOR) * f64::from(self.cap)
    }

    /// The level `E` of a creature of level `level` on bronze's scale, the inverse of the
    /// difficulty's scaling of the levels (`0x5522D0`, docs/re/fight.md, "Who fights"): 1 up to
    /// the difficulty's `BaseOffLevel`, else `(L − BaseOffLevel)/(1 + OffLevelProz/100)`, rounded,
    /// at least 1; `L` itself on bronze.
    pub fn on_bronze(&self, level: u32) -> u32 {
        let [offset, per_cent] = self.scale.map(f64::from);
        let level = f64::from(level);
        if level <= offset {
            return 1;
        }
        whole_f64(
            ((level - offset) / (per_cent / 100.0 + 1.0) + 0.5)
                .trunc()
                .max(1.0),
        )
    }

    /// The rules of the balance `balance` on `difficulty`: the values of its rows of six by the
    /// difficulty's column (`0x94E7C8`, docs/re/fight.md), the cap of the experience by the
    /// difficulty itself; the original's bronze values where the balance lacks them, but for the
    /// fade's start levels, which the difficulty picks out of the row on file.
    pub fn at(balance: Option<&Balance>, difficulty: Difficulty) -> Self {
        let default = Self::default();
        let Some(b) = balance else {
            return Self {
                hardened: Hardened::on(difficulty),
                of: difficulty,
                start_levels: start_levels(difficulty, |i| START_LEVELS[i]),
                ..default
            };
        };
        let column = difficulty.column();
        let hardened = Hardened::on(difficulty);
        let points = (1..=5)
            .map(|i| Some((b.f32(&format!("HP_s{i}"))?, b.f32(&format!("HP_w{i}"))?)))
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default();
        let named = |names: [&str; KINDS], or: [f32; KINDS]| {
            let mut values = or;
            for (value, name) in values.iter_mut().zip(names) {
                *value = b.f32(name).unwrap_or(*value);
            }
            values
        };
        Self {
            points,
            factor: b.row_f32("ProzHP", column).unwrap_or(1.0),
            stat_offset: b.f32("BalStatOff").unwrap_or(default.stat_offset),
            damage_divisors: named(
                ["BalCharPD", "BalCharFD", "BalCharMD", "BalCharGD"],
                default.damage_divisors,
            ),
            resistance_divisors: named(
                ["BalCharPR", "BalCharFR", "BalCharMR", "BalCharGR"],
                default.resistance_divisors,
            ),
            resistances: named(
                [
                    "BalanceResPh",
                    "BalanceResFe",
                    "BalanceResMa",
                    "BalanceResGi",
                ],
                default.resistances,
            ),
            balance: [
                b.f32("BalanceDmg").unwrap_or(1.0),
                b.f32("BalanceRes").unwrap_or(1.0),
            ],
            experience: [
                b.row_f32("ProzExp", column).unwrap_or(1.0),
                b.f32("UnterExpAnteil").unwrap_or(0.85),
                b.f32("UnterExpVoll").unwrap_or(1.0),
                b.f32("ObereEXPVoll").unwrap_or(1.1),
            ],
            difficulty: [
                b.row_f32("ProzAW", column).unwrap_or(0.65),
                b.row_f32("ProzDmg", column).unwrap_or(0.9),
                b.row_f32("ProzRes", column).unwrap_or(1.0),
            ],
            cap: CAPS[difficulty.index()],
            scale: ["BaseOffLevel", "OffLevelProz"].map(|name| {
                b.row_i32(name, column)
                    .and_then(|v| i16::try_from(v).ok())
                    .map_or(0.0, f32::from)
            }),
            regeneration: {
                let mut rates = default.regeneration;
                for (rate, name) in
                    rates
                        .iter_mut()
                        .zip(["RegInFight", "RegEnemyNear", "RegNoEnemy"])
                {
                    if let Some(value) = b.i32(name).and_then(|v| i16::try_from(v).ok()) {
                        *rate = f32::from(value);
                    }
                }
                rates
            },
            curves: Curves::of(b),
            effects: EffectCurves::of(b),
            // The cap by the difficulty itself, bronze's first, none above gold's (0).
            level_cap: match difficulty.index() {
                index @ 0..=2 => b
                    .row_i32("LevelKap", index)
                    .and_then(|v| i16::try_from(v).ok())
                    .map_or(default.level_cap, f32::from),
                _ => 0.0,
            },
            start_levels: start_levels(difficulty, |i| {
                b.row_i32("StartLevMulti", i)
                    .and_then(|v| i16::try_from(v).ok())
                    .map_or(START_LEVELS[i], f32::from)
            }),
            skill_levels: {
                let mut levels = default.skill_levels;
                for (i, level) in levels.iter_mut().enumerate() {
                    if let Some(value) = b
                        .i32(&format!("skilllearn{}", i + 1))
                        .and_then(|v| u32::try_from(v).ok())
                    {
                        *level = value;
                    }
                }
                levels
            },
            ranks: Ranks::of(b, column),
            range: {
                let [least, most, share] = default.range;
                let distance = |name, or| {
                    b.i32(name)
                        .and_then(|v| i16::try_from(v).ok())
                        .map_or(or, f32::from)
                };
                [
                    distance("FernAWMin", least),
                    distance("FernAWMax", most),
                    b.f32("FernAWProz").unwrap_or(share),
                ]
            },
            bands: Bands::of(b, "WaffenAll", &default.bands),
            magic: Bands::of(b, "MagieAll", &default.magic),
            spell_ranks: [
                b.f32("SpellFakBoss").unwrap_or(default.spell_ranks[0]),
                b.f32("SpellFakChamp").unwrap_or(default.spell_ranks[1]),
            ],
            multi_shot: b.f32("Multipfeil").unwrap_or(default.multi_shot),
            geschick: b.f32("BalanceGeschick").unwrap_or(default.geschick),
            daemon_damage: b.f32("DaemonDamageBonus").unwrap_or(default.daemon_damage),
            terror_base: b.i32("SchreckenBase").unwrap_or(default.terror_base),
            dragon_fire: {
                let kinds = ["ph", "fi", "ma", "po"];
                std::array::from_fn(|k| {
                    b.f32(&format!("dragonfire_dmg_{}", kinds[k]))
                        .unwrap_or(default.dragon_fire[k])
                })
            },
            dryad_ghost: {
                let kinds = ["ph", "fi", "ma", "po"];
                std::array::from_fn(|k| {
                    b.f32(&format!("dryadghost_dmg_{}", kinds[k]))
                        .unwrap_or(default.dryad_ghost[k])
                })
            },
            spit: {
                let kinds = ["ph", "fi", "ma", "po"];
                std::array::from_fn(|k| {
                    b.f32(&format!("spiderpuke_dmg_{}", kinds[k]))
                        .unwrap_or(default.spit[k])
                })
            },
            shaddar_slave: {
                let kinds = ["ph", "fi", "ma", "po"];
                std::array::from_fn(|k| {
                    b.f32(&format!("shaddar_slave_dmg_{}", kinds[k]))
                        .unwrap_or(default.shaddar_slave[k])
                })
            },
            shaddar_slave_speed: b
                .f32("shaddar_slave_speed")
                .unwrap_or(default.shaddar_slave_speed),
            spawn_weapon: [
                b.f32("SpawnWeaponMin").unwrap_or(default.spawn_weapon[0]),
                b.f32("SpawnWeaponMax").unwrap_or(default.spawn_weapon[1]),
            ],
            rare: b
                .effect_chances
                .iter()
                .map(|chance| (chance.effect, [chance.a, chance.b, chance.most]))
                .collect(),
            tollwut: b.f32("TollwutFactor").unwrap_or(default.tollwut),
            painkiller: b.f32("Painkiller").unwrap_or(default.painkiller),
            leech_factor: b.f32("Leechfactor").unwrap_or(default.leech_factor),
            leech_with_distance: b
                .i32("LeechWithDist")
                .map_or(default.leech_with_distance, |on| on != 0),
            exchange: {
                let mut prices = default.exchange;
                for (k, price) in prices.iter_mut().enumerate() {
                    if let Some(value) = b
                        .i32(&format!("lotto{}", k + 2))
                        .and_then(|v| u32::try_from(v).ok())
                    {
                        *price = value;
                    }
                }
                prices
            },
            riding: {
                let mut values = default.riding;
                for (value, name) in
                    values
                        .iter_mut()
                        .zip(["ReitenSkOff", "ReitenSKLev", "ReitenSKMW"])
                {
                    if let Some(read) = b.i32(name).and_then(|v| i16::try_from(v).ok()) {
                        *value = f32::from(read);
                    }
                }
                values
            },
            stands_off: b
                .i32("SleepIdleSetIdleChance")
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(default.stands_off),
            hardened,
            of: difficulty,
        }
    }

    /// The chance in 1,000 at a tick that a creature of another type than the dash's stands off
    /// from its target, a player's hero held by a knock-back (`SleepIdleSetIdleChance`, 20 in
    /// GOG 2.28's balance; `0x4E066C`–`0x4E069B`, docs/re/ai.md, "A held creature", #4147).
    pub fn stands_off(&self) -> u32 {
        self.stands_off
    }

    /// The combat master's exchange's price of `runes` runes (`0xAD4B2C`'s word by the count): 0
    /// below two, which the button does not light for, the balance's `lotto2` to `lotto4` for two
    /// to four.
    pub fn exchange_price(&self, runes: usize) -> u32 {
        runes
            .checked_sub(2)
            .and_then(|k| self.exchange.get(k))
            .copied()
            .unwrap_or(0)
    }

    /// The parameters `(a, b, c)` of the rare effect `effect` (`0x5F23A0`): the balance's, else
    /// `(100, 100, 90)`, which the client appends for an effect its table lacks.
    pub fn rare(&self, effect: u32) -> [f32; 3] {
        self.rare
            .iter()
            .find(|&&(listed, _)| listed == effect)
            .map_or(RARE, |&(_, parameters)| parameters)
    }

    /// The difficulty the rules are of.
    pub fn difficulty(&self) -> Difficulty {
        self.of
    }

    /// How the difficulty hardens a creature, `hostile` to the hero or not: none that is not.
    pub fn hardened(&self, hostile: bool) -> Hardened {
        if hostile { self.hardened } else { Hardened::No }
    }

    /// The factor of the Dark Elf's traps' strikes, the bomb's, the pentagram's and the poison's
    /// (`0x5ABD80` at `0x5AC6E9` to `0x5AC7A3`), and of their tooltip (`0x589737`), of a creature
    /// of the skills `skills`, its third attribute `a2` and the points spent on it `spent`, which
    /// the attribute holds already and which the original adds again (`0x5A03B0`, the stats'
    /// byte `+0x1E`): the curves of its skills 2 and 26 summed times the float 0.01, stored as a
    /// float, plus `(spent + a2)` over `BalanceGeschick`, plus 1, stored as a float.
    pub fn trap_factor(&self, skills: &[(u8, u32)], (a2, spent): (f32, u8)) -> f32 {
        let level = |skill: u8| {
            skills
                .iter()
                .find(|&&(id, _)| id == skill)
                .map_or(0, |&(_, at)| at)
        };
        let curves = stored(
            (f64::from(curve(self.curves.damage, level(2)))
                + f64::from(curve(self.curves.traps, level(26))))
                * HUNDREDTH,
        );
        stored(
            (f64::from(spent) + f64::from(a2)) / f64::from(self.geschick) + f64::from(curves) + 1.0,
        )
    }

    /// The factor of the whole value of the Gladiator's 1016's effect, of a creature of the
    /// skills `skills` and the attribute `a0` `strength` (`0x4FF0B0` at `0x500203`): one plus a
    /// hundredth of the damage multipliers' curve at the level of its skill 2 plus `strength`
    /// over `BalanceGeschick`, at 53 bits (`opensacred_rules::arts::glance`).
    pub fn glance_factor(&self, skills: &[(u8, u32)], strength: f32) -> f64 {
        let level = skills
            .iter()
            .find(|&&(skill, _)| skill == 2)
            .map_or(0, |&(_, at)| at);
        f64::from(curve(self.curves.damage, level)) * HUNDREDTH
            + f64::from(strength) / f64::from(self.geschick)
            + 1.0
    }

    /// The element that a weapon of each kind's most damage `most` shows in hand
    /// (`crate::arrows::weapon_element`), by the balance's `SpawnWeaponMin` and `SpawnWeaponMax`.
    pub fn weapon_element(&self, most: [f32; 4]) -> Option<(crate::arrows::Element, f32)> {
        crate::arrows::weapon_element(most, self.spawn_weapon)
    }

    /// The damages that a skeleton warrior of the level `level` gives the head it throws off
    /// (`crate::undead::head_damage`), by the balance's `SpawnWeaponMin` and `SpawnWeaponMax`.
    pub fn head_damage(
        &self,
        level: u32,
        dice: &mut impl crate::spawning::Dice,
    ) -> [[f32; 2]; KINDS] {
        crate::undead::head_damage(level, self.spawn_weapon, dice)
    }

    /// The damages of the four kinds of a dragon's fire on the ground (923, `0x5AF75D`): each
    /// kind's `dragonfire_dmg_*` times one plus a hundredth of the damage multipliers' curve at the
    /// level `skill_2` of the dragon's skill 2, times its level `level` plus 9, truncated and held
    /// to 65,534, at 53 bits.
    pub fn ground_fire_damages(&self, level: u32, skill_2: u32) -> [f32; 4] {
        self.object_damages(self.dragon_fire, level, skill_2)
    }

    /// The damages of the four kinds of a dryad ghost's strike (1162, `0x5B17AB`): as a dragon's
    /// fire on the ground's ([`Self::ground_fire_damages`]) of `dryadghost_dmg_*`, at the level
    /// of its object's first word, 0 for a fill's ghost, and the skill 2 of its dummy 1249: 18
    /// physical and 22 fire at a skill of 0.
    pub fn dryad_ghost_damages(&self, skill_2: u32) -> [f32; 4] {
        self.object_damages(self.dryad_ghost, 0, skill_2)
    }

    /// The damages of the four kinds of a hunting slave's strike of the last fight (921,
    /// `0x5AF5C0`; #2919): each kind's `shaddar_slave_dmg_*` rounded down, 100 each.
    pub fn slave_damages(&self) -> [f32; 4] {
        self.shaddar_slave.map(f32::floor)
    }

    /// A slave's wandering speed in the flight's units a second (`shaddar_slave_speed` rounded
    /// down, `0x7AA6F0`), 85.
    pub fn slave_speed(&self) -> f32 {
        self.shaddar_slave_speed.floor()
    }

    /// The damages of the four kinds of a creature's spit (880, `0x4E5C7A`; #2099): each kind's
    /// `spiderpuke_dmg_*` times the spitter's level `level`, times one plus its dexterity
    /// `dexterity` over `BalanceGeschick`, times one plus a hundredth of the damage multipliers'
    /// curve at the level `skill_2` of its skill 2; the eiterblume's (186) times 0.8 and its
    /// spinneling's (333) times 0.5; truncated and held to 65,534 as the object's strike takes them
    /// (`0x5AE93E`).
    pub fn spit_damages(
        &self,
        creature: u32,
        level: u32,
        (dexterity, skill_2): (f32, u32),
    ) -> [f32; 4] {
        let lore = f64::from(curve(self.curves.damage, skill_2)) * HUNDREDTH + 1.0;
        let skill = f64::from(dexterity) / f64::from(self.geschick) + 1.0;
        let kind = match creature {
            186 => f64::from(0.8_f32),
            333 => 0.5,
            _ => 1.0,
        };
        self.spit.map(|base| {
            let value = f64::from(base) * f64::from(level) * skill * lore * kind;
            stored(value.trunc().clamp(0.0, 65_534.0))
        })
    }

    /// Each kind's `per_level` times one plus a hundredth of the damage multipliers' curve at the
    /// level `skill_2`, times `level` plus 9, truncated and held to 65,534, at 53 bits.
    fn object_damages(&self, per_level: [f32; 4], level: u32, skill_2: u32) -> [f32; 4] {
        let factor = f64::from(curve(self.curves.damage, skill_2)) * HUNDREDTH + 1.0;
        let reach = f64::from(level) + 9.0;
        per_level.map(|per_level| {
            let value = factor * reach * f64::from(per_level);
            stored(value.trunc().clamp(0.0, 65_534.0))
        })
    }

    /// The curve of the skill `skill` at `level` that the arts' tooltip reads (`0x5893B0`): the
    /// weapon lore's (2), the damage multipliers', and the magic lore's (14); none of another.
    pub fn lore_curve(&self, skill: u8, level: u32) -> Option<f32> {
        match skill {
            2 => Some(curve(self.curves.damage, level)),
            14 => Some(curve(self.curves.magic, level)),
            26 => Some(curve(self.curves.traps, level)),
            _ => None,
        }
    }

    /// The balance's `BalanceGeschick`, over which the attributes add to some arts' factors.
    pub fn geschick(&self) -> f32 {
        self.geschick
    }

    /// The terror's per cent that every hero's look has before its items' 852, as the list of
    /// the bonuses tells it (`0x55E5E0` at `0x55F1B6`, #3100): `SchreckenBase/D`, rounded, `D`
    /// the difficulty's factor of the sets ([`Self::terror_threshold`]).
    pub fn terror_base(&self) -> u32 {
        let factor = f64::from(crate::set_bonuses::factor(self.of));
        whole_f64(
            (f64::from(self.terror_base) / factor + 0.5)
                .trunc()
                .max(0.0),
        )
    }

    /// The level on bronze's scale at or below which the look of a hero of level `level`, its
    /// items' effect 852 of `value` ([`TERROR`]), kills a hostile creature at once ([`terrifies`],
    /// `0x5903F0`, read 2026-11-08 for #1125): none without the effect; else the per cent
    /// `⌊v + SchreckenBase/D + 0.5⌋` of its level, rounded, at most 100, `D` the difficulty's
    /// factor of the sets (`set_bonuses::factor`).
    pub fn terror_threshold(&self, value: f32, level: u32) -> u32 {
        if value == 0.0 {
            return 0;
        }
        let factor = f64::from(crate::set_bonuses::factor(self.of));
        let per_cent = (f64::from(self.terror_base) / factor + f64::from(value) + 0.5).trunc();
        let threshold = (per_cent * f64::from(0.01_f32) * f64::from(level) + 0.5).trunc();
        whole_f64(threshold.clamp(0.0, 100.0))
    }

    /// The factor of each arrow's damage of a shot of `arrows` arrows, the multi-shot's
    /// (`0x56D173`): `Multipfeil` to the power of the number, 1 for a single arrow.
    pub fn multi_shot(&self, arrows: u32) -> f32 {
        if arrows <= 1 {
            1.0
        } else {
            self.multi_shot
                .powi(i32::try_from(arrows).unwrap_or(i32::MAX))
        }
    }

    /// The factor of a creature's level `level` (`0x5658F0`): the first pair of points whose
    /// levels hold it, else the last pair, which the original takes without its test, so that
    /// the factor goes on along the last segment's line above the last point (#418); the pair's
    /// first weight plus the level times its slope, the level taken whole rather than from the
    /// first point (the original's own). 1 without two points. As the client's FPU computes it
    /// (`0x565BF9` to `0x565C2E`): the slope first, then the level and the first weight, in
    /// double precision, the factor stored as a float; in floats throughout, 2.4400005 at level
    /// 216 took a most health of 109,259 to 266,592, where the original's 2.4400003 takes it to
    /// 266,591 (#1449).
    fn level_factor(&self, level: f32) -> f32 {
        let pairs = self.points.windows(2);
        let last = pairs.clone().last();
        pairs
            .take(self.points.len().saturating_sub(2))
            .find(|pair| pair[0].0 <= level && level <= pair[1].0)
            .or(last)
            .map_or(1.0, |pair| {
                let ((s0, w0), (s1, w1)) = (pair[0], pair[1]);
                let [s0, w0, s1, w1, level] = [s0, w0, s1, w1, level].map(f64::from);
                stored(w0 + level * ((w1 - w0) / (s1 - s0)))
            })
    }
}

/// Whether a creature of level `level` takes on a hero of level `hero` (`0x542B20`, docs/re/fight.md,
/// "Who fights"): its level on bronze's scale, `E` ([`Rules::on_bronze`]), against the hero's,
/// `r = (E + 9)/(H + 9)` above the threshold `t` (`(H + 6)/(H + 9)` up to level 10, `(H − 6)/(H + 9)`
/// from 92, else `anteil`), by more than 0.04 of `voll − t`: when the hero would earn more than the
/// least experience from it.
pub fn takes_on(level: u32, hero: u32, (anteil, voll): (f32, f32)) -> bool {
    let (e, h) = (to_f32(level), to_f32(hero));
    let r = (e + 9.0) / (h + 9.0);
    let t = match hero {
        0..=10 => (h + 6.0) / (h + 9.0),
        92.. => (h - 6.0) / (h + 9.0),
        _ => anteil,
    };
    r > t && (r - t) / (voll - t) > 0.04
}

/// A level, or another whole number, as a float.
pub(crate) fn to_f32(level: u32) -> f32 {
    f32::from(u16::try_from(level).unwrap_or(u16::MAX))
}

/// The whole part of a float, 0 below 0.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a damage, whole and positive, far below the integers' range"
)]
fn whole(value: f32) -> u32 {
    value.max(0.0).floor() as u32
}

/// The base attributes that the stats' maker `0x586C00` gives a type without a `Creature.pak`
/// record (docs/re/spawning.md, "A type without a record").
pub const RECORDLESS_BASE: [u8; 6] = [25, 15, 20, 20, 10, 5];
/// The walk and run speeds that `0x4F73C0` gives a type that its list of types leaves out, which
/// `0x4F75F0` takes where the type's record gives none.
pub const DEFAULT_SPEEDS: [u16; 2] = [100, 200];

/// The record that a type of `id` without one in `Creature.pak` is made as, the waters' crab 163
/// (`0x43AD80` gives it none; docs/re/spawning.md, "A type without a record"): of class 0, the
/// stats' maker's base attributes ([`RECORDLESS_BASE`]) with no skill, bonus or damping, the flags
/// 0 of the table's first record, which the shadow's test reads, and the default speeds
/// ([`DEFAULT_SPEEDS`], the crab's); no experience, its kill's not read.
pub fn recordless(id: u32) -> Creature {
    Creature {
        id,
        class: 0,
        flags: 0,
        experience: [0, 0],
        base: RECORDLESS_BASE,
        skills: [0; 2],
        skills_extra: [0; 16],
        speed: DEFAULT_SPEEDS,
        bonus: [[0; 2]; 6],
        bonus_value: [0; 6],
        bonus_class: [0; 6],
        damping: [[0; 5]; KINDS],
    }
}

/// A creature type's values of `Creature.pak` that its fight takes: its six base attributes
/// (`+0x0C`), its six bonuses (`+0x2A`: a kind and a target; their values `+0x36` and the
/// opponents' classes `+0x3C`), the per cent of each kind's damage that it takes off on each
/// difficulty (`+0x42`), and its experience (`+0x08`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Base {
    /// Its type, the record's id.
    pub id: u32,
    pub attributes: [u8; 6],
    pub bonus: [[u8; 2]; 6],
    pub bonus_value: [u8; 6],
    pub bonus_class: [u8; 6],
    pub damping: [[u8; 5]; KINDS],
    pub experience: [u16; 2],
    /// Its eight skill slots (`0x586C00`): `+0x14`, `+0x15` and, for a type not of class 1, the
    /// first six of `+0x16`; 0 for none. A hero learns into its empty slots ([`Base::learn`]).
    pub skills: [u8; 8],
    /// The hero's attribute points spent on each attribute (`e_i`, the stats' `+0x1C`…,
    /// `0x580E90`), which its attributes and its multipliers take; 0 for an NPC.
    pub extras: [u8; 6],
    /// The hero's skills' base levels by slot (the stats' `+0x2C`…, `0x5824A0`), 0 for a slot
    /// at its first level (1).
    pub levels: [u8; 8],
    /// The class's skills to learn, in their order (`Creature.pak +0x16`, `0x581070`).
    pub learnable: [u8; 16],
    /// Whether its creature is in the Vampiress's night form (`+0x14` bit `0x2000`), which takes
    /// [`NIGHT_SLOWS`] off its three speeds.
    pub night: bool,
    /// How the difficulty hardens its creature, hostile to the hero ([`Rules::hardened`]).
    pub hardened: Hardened,
}

/// The casts' speed `+0x3E` that a creature starts with but the Wood Elf ([`cast_speed`]; seen
/// 120 for the Mage and the Vampiress by day, #672, #792).
pub const CAST_SPEED: f32 = 120.0;

/// What the Vampiress's night form takes off the attack speed, `+0x3E` and the pace, after the
/// skills and before their limits (`0x5796A0` at `0x57CA23`, the creature's `+0x14` bit
/// `0x2000`; seen: 154, 120 and 130 by day, 139, 105 and 115 by night).
pub const NIGHT_SLOWS: f32 = 15.0;

impl Base {
    pub fn of(creature: &Creature) -> Self {
        Self {
            id: creature.id,
            attributes: creature.base,
            bonus: creature.bonus,
            bonus_value: creature.bonus_value,
            bonus_class: creature.bonus_class,
            damping: creature.damping,
            experience: creature.experience,
            skills: {
                let mut skills = [0; 8];
                skills[..2].copy_from_slice(&creature.skills);
                if creature.class != 1 {
                    skills[2..].copy_from_slice(&creature.skills_extra[..6]);
                }
                skills
            },
            extras: [0; 6],
            levels: [0; 8],
            learnable: creature.skills_extra,
            night: false,
            hardened: Hardened::No,
        }
    }

    /// The skills that the hero may learn now (`0x581070`): its class's list, less the skills
    /// it holds, the first eight in order.
    pub fn learnable_now(&self) -> Vec<u8> {
        let mut held: Vec<u8> = self.skills.iter().copied().filter(|&s| s != 0).collect();
        self.learnable
            .iter()
            .copied()
            .filter(|&skill| {
                if skill == 0 {
                    return false;
                }
                // Each held skill takes out its first copy alone.
                match held.iter().position(|&h| h == skill) {
                    Some(at) => {
                        held.remove(at);
                        false
                    }
                    None => true,
                }
            })
            .take(8)
            .collect()
    }

    /// Spends an attribute point on the attribute `k` (`0x580E90`): whether it did.
    pub fn raise_attribute(&mut self, k: usize, experience: &mut Experience) -> bool {
        if experience.attribute_points == 0 || k >= 6 {
            return false;
        }
        experience.attribute_points -= 1;
        self.extras[k] = self.extras[k].saturating_add(1);
        true
    }

    /// Spends a skill point on the skill of the slot `slot` (`0x5824A0`) where its base level is
    /// below the hero's level `level`: whether it did.
    pub fn raise_skill(&mut self, slot: usize, level: u32, experience: &mut Experience) -> bool {
        let (Some(&skill), Some(&base)) = (self.skills.get(slot), self.levels.get(slot)) else {
            return false;
        };
        let base = base.max(1);
        if skill == 0 || experience.skill_points == 0 || u32::from(base) >= level {
            return false;
        }
        experience.skill_points -= 1;
        self.levels[slot] = base.saturating_add(1);
        true
    }

    /// Learns `skill` into the first empty slot at its first level (`0x581120`): whether it did.
    pub fn learn(&mut self, skill: u8, experience: &mut Experience) -> bool {
        if experience.to_learn == 0 || skill == 0 {
            return false;
        }
        let Some(slot) = self.skills.iter().position(|&s| s == 0) else {
            return false;
        };
        experience.to_learn -= 1;
        experience.learnt += 1;
        self.skills[slot] = skill;
        self.levels[slot] = 1;
        true
    }

    /// Gives the hero `skill` at the base level `base` whatever its points and level, as the
    /// original's driver gives it (#1925: `0x581120` and `0x5824A0` with the points they take
    /// added first): learnt into the first empty slot unless it holds it, then its base raised
    /// to `base`; whether it holds the skill now.
    pub fn give_skill(&mut self, skill: u8, base: u8, experience: &mut Experience) -> bool {
        if skill == 0 {
            return false;
        }
        let slot = match self.skills.iter().position(|&s| s == skill) {
            Some(slot) => slot,
            None => {
                let Some(slot) = self.skills.iter().position(|&s| s == 0) else {
                    return false;
                };
                experience.learnt += 1;
                self.skills[slot] = skill;
                slot
            }
        };
        self.levels[slot] = self.levels[slot].max(base).max(1);
        true
    }
}

/// What a creature holds, as its values take it: a weapon (`0x546F80`), a shield (`0x54A660`),
/// a ranged weapon (the kinds 7, 12, 13 and 14, `0x54A2A0`) and among them a gun (the kinds 13
/// and 14, `0x54A340`, by which the cursor shows a pistol over a foe), the values of the items it
/// holds and wears that have them (an NPC's in its hands, a hero's of its template too), and the
/// skill of what it holds ([`weapon_skill`]), and what the sets of its pieces give it
/// ([`crate::set_bonuses::stats`], a hero's alone, #1727); the class of what it holds and whether
/// it strikes with two weapons, by which its strikes hit ([`Holds::share`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Holds {
    pub weapon: bool,
    pub shield: bool,
    pub ranged: bool,
    pub gun: bool,
    pub items: Vec<ItemValues>,
    pub skill: u8,
    pub sets: crate::set_bonuses::Stats,
    /// Whether it sits on a mount (`0x552660`), which its riding skill's curve weighs its `A`
    /// multiplier by ([`combat_with`]).
    pub mounted: bool,
    /// The class of what it holds (`0x546F80`), [`TWO_WEAPONS_CLASS`] for a weapon in each hand,
    /// by which a strike of a clip of one hit point hits twice ([`crate::minds::hit_due`]).
    pub class: u8,
    /// Whether it strikes with two weapons, its class [`TWO_WEAPONS_CLASS`] or an item in each
    /// hand, the left no shield, which halves its hits' share ([`Holds::share`]).
    pub two: bool,
    /// The levels of its items by their places in [`Self::items`] as its game knows them, the
    /// levels their tooltips tell, each at least its sockets' items' highest (`0x5D3AB0`,
    /// `0x5C0810`), by which they lower its speeds ([`combat_with`], #3080); an item past its
    /// end, or of 0, takes the level its values work out ([`item_level`]).
    pub levels: Vec<u32>,
}

/// The class of what a creature holds with a weapon in each hand, the left no shield
/// (`0x546F80`).
pub const TWO_WEAPONS_CLASS: u8 = 8;

impl Holds {
    /// Its hits' share of a strike (the event 5's factor `+0x1C`, `0x4EA3F0`): a half with two
    /// weapons, so that the two hits of a strike deal the damage of both once, else whole.
    pub fn share(&self) -> f32 {
        if self.two { 0.5 } else { 1.0 }
    }
}

/// An item's values (its record, docs/re/items.md): each kind's least and most damage, its
/// resistances, its `A` and `D`.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ItemValues {
    pub damage: [[f32; 2]; KINDS],
    pub resistance: [f32; KINDS],
    pub attack: f32,
    pub defence: f32,
    /// Its bonus slots, where its record gives them (a fixed item's, a hero template's).
    pub bonuses: [Bonus; BONUSES],
    /// Its type's category (`items.pak +0x2E`, `0x426220`), by which its level lowers its
    /// holder's attack speed (5 and 27) or pace (6, 13, 17 to 19 and 21 to 25).
    pub class: u8,
    /// The scale of its template (`0x42CA70`, its word 6), 0 without one ([`item_level`]).
    pub scale: u32,
    /// Its record's family (`Weapon.pak +0x85`, the byte `+0x05` of its flags word), by which a
    /// weapon asks its skill ([`weapon_skill`]).
    pub family: u8,
    /// Its sockets' kinds (`+0x0C…+0x13`: 0 none, 1 bronze, 2 silver, 3 gold), which the item
    /// maker's quality pass rolls ([`crate::drops::Sockets`]).
    pub sockets: [u8; SOCKETS],
    /// Its class bits and the bit `0x40` (`+0x04`): its record's, or for a made item those that
    /// [`crate::drops::Catalogue::made_classes`] works out from its triples' (`0x5D5080`); 0
    /// for a value of an old save, which takes its type's record's.
    #[serde(default)]
    pub classes: u32,
    /// A skill that wearing it needs and that skill's level (`+0x1A`, `+0x1B`), its record's or
    /// what its maker's triples wrote; 0 for none.
    #[serde(default)]
    pub skill: [u8; 2],
    /// Its quality (`+0x04` bits 16–19): its record's, or what the item maker's quality pass
    /// gave it (`crate::drops::quality`, #2267), 15 a unique's.
    #[serde(default)]
    pub quality: u8,
    /// The difficulty that its maker made it on, plus one (`+0x04` bits 24–27, the top byte
    /// `0x11` to `0x15` that `0x5D5080` writes, #2807), by which its worth and its tooltip's icon
    /// go; 0 for an item of its type's record, which keeps the record's.
    #[serde(default)]
    pub difficulty: u8,
}

/// How many bonus slots an item's record has.
pub const BONUSES: usize = 8;

/// The balance's `LongivityCombatFactor`: the share of the survival bonus that the fight takes
/// (`0xAD56B0`; docs/re/character.md).
pub const LONGEVITY: f64 = 0.5;

/// The factor of the hero's level up to which a container's item maker rolls an item's level
/// (`0x890CA4`, [`Rules::contained_level`]), the float a little below 1.05.
const NEAR_HERO: f32 = 1.05;

/// The survival bonus of `minutes` played (`0x6AA062`, `0x565D70(0, m, 120, 50)`):
/// `100·(1 − 1/(1 + (m − 1)/120))`, 0 below a minute.
pub fn survival(minutes: u32) -> f64 {
    if minutes < 1 {
        return 0.0;
    }
    100.0 * (1.0 - 1.0 / (1.0 + (f64::from(minutes) - 1.0) / 120.0))
}

/// The factor by which the local hero's four damages, and its strikes' fixed ones, rise after
/// `minutes` played (the attack record `0x56A50F`–`0x56A63D`, the strike's resolution
/// `0x56C156`–`0x56C303`): `1 + (0.5·c + s)/100`, `c` the [`survival`] curve and `s` the sets'
/// part (`set_bonuses::Stats::survival`, set 28's `10·D`).
pub fn survival_raise(minutes: u32, set: f32) -> f64 {
    1.0 + (LONGEVITY * survival(minutes) + f64::from(set)) / 100.0
}

/// Whether an item's bonus of the effect `effect` marks its wearer by the stats' `+0x2B7` bit
/// `0x40` (the recomputation's switch, `0x57A5AC`), without which the getter of these effects
/// (`0x570ED0`) answers nothing: 840 to 843, 846, 852 to 859, 861 to 863, 865 to 867 and 869
/// (docs/re/items.md, "The bonus effects that the code reads"; 868, which the getter reads, is not
/// among them).
pub fn marks(effect: u32) -> bool {
    matches!(
        effect,
        840..=843 | 846 | 852..=859 | 861..=863 | 865..=867 | 869
    )
}

/// The items' bonus that makes their bearer and the animals foes (`0x360`, docs/re/fight.md,
/// "The animals' foe", #3395).
pub const ANIMALS_FOE: u32 = 864;

/// Whether the items `items` make their bearer a foe of the animals: one of their bonus slots of
/// no class of opponents carries [`ANIMALS_FOE`], whatever its value (the stats' recomputation,
/// `0x57A9AD`).
pub fn foes_of_animals(items: &[ItemValues]) -> bool {
    items.iter().flat_map(|item| item.bonuses).any(|bonus| {
        let [class, _] = bonus.condition.to_le_bytes();
        bonus.effect & 0xFFFF == ANIMALS_FOE && (class == 0 || class == 13)
    })
}

/// The items' effects that slow the clock (docs/re/daynight.md, "The clock", #3496): 850 its
/// night's rate, 851 its day's.
pub const NIGHT_SLOWER: u32 = 850;
pub const DAY_SLOWER: u32 = 851;

/// A clock's rate as its setters set it (`0x417640`, `0x417680`): `rate` itself from 0.2 to 5.0,
/// else 1.0.
pub fn clock_rate(rate: f32) -> f32 {
    if (0.2..=5.0).contains(&rate) {
        rate
    } else {
        1.0
    }
}

/// The clock's rates of the day and of the night that the local hero's items `items` of the
/// stored attributes `attributes` give (the stats' recomputation `0x5796A0`): each 1.0
/// (`0x579C58`–`0x579C6D`), then each of their bonus slots of no class of opponents of
/// [`DAY_SLOWER`] takes a tenth of its value off the day's and of [`NIGHT_SLOWER`] off the
/// night's, each through its setter ([`clock_rate`]; `0x57ABC4`, `0x57AB65`).
pub fn clock_rates(items: &[ItemValues], attributes: [f32; 6]) -> [f32; 2] {
    let a = attributes.map(whole);
    let rate = |effect: u32| {
        items
            .iter()
            .flat_map(|item| item.bonuses)
            .filter(|bonus| {
                let [class, _] = bonus.condition.to_le_bytes();
                bonus.effect & 0xFFFF == effect && (class == 0 || class == 13)
            })
            .fold(1.0, |rate, bonus| clock_rate(rate - 0.1 * bonus.value(a)))
    };
    [rate(DAY_SLOWER), rate(NIGHT_SLOWER)]
}

/// The items' effect of the luck (`0x348`), added to a killer's 100 ([`items_luck`]).
pub const LUCK: u32 = 840;
/// The items' effect of the experience (`0x34B`), its value per cent of a kill's base that the
/// killer earns more ([`items_experience`]).
pub const EXPERIENCE: u32 = 843;

/// The luck of the wearer of the items `items` of the stored attributes `attributes` before its
/// sets raise it (`0x564A60`): 100 (the float at `0x890998`) plus their effect 840 of no
/// opponent, truncated toward zero.
pub fn items_luck(items: &[ItemValues], attributes: [f32; 6]) -> f32 {
    (100.0 + item_effect(items, LUCK, attributes, None)).trunc()
}

/// The share of a kill's base experience that the wearer of the items `items` of the stored
/// attributes `attributes` earns more: their effect 843 of no opponent times 0.01
/// (`0x57DBCE`–`0x57DBF3`, the float at `0x890CB0`), which [`experience_with`] takes among its
/// `bonus`.
pub fn items_experience(items: &[ItemValues], attributes: [f32; 6]) -> f32 {
    item_effect(items, EXPERIENCE, attributes, None) * 0.01
}

/// The rare effects of the strike: the critical hit and the wounds' damage (#1779).
pub const CRITICAL: u32 = 859;
pub const WOUNDS: u32 = 867;

/// The parameters of a rare effect that the balance's table lacks (`0x5F23A0`).
const RARE: [f32; 3] = [100.0, 100.0, 90.0];

/// The value of the effect `effect` of the items `items` of a holder of the stored attributes
/// `attributes` (`0x570ED0`; docs/re/items.md, "The bonus effects that the code reads", #3484):
/// its bonus slots' values summed, each by the attribute that its effect's byte 2 names
/// (`0x568C40`), a slot whose condition names a class of opponents counted only against an
/// opponent of that class (`against`: its side, `0x80` for one ranged or of the mark 8, `0x81`
/// for one mounted, the attack record's test with no test of the holder's type), every slot
/// without an opponent. The getter answers only while the holder is marked ([`marks`]), which an
/// item of one of the rare effects always makes it.
pub fn item_effect(
    items: &[ItemValues],
    effect: u32,
    attributes: [f32; 6],
    against: Option<HurledAt>,
) -> f32 {
    let a = attributes.map(whole);
    items
        .iter()
        .flat_map(|item| item.bonuses)
        .filter(|bonus| bonus.effect & 0xFFFF == effect)
        .filter(|bonus| {
            let [class, _] = bonus.condition.to_le_bytes();
            class == 0 || class == 13 || against.is_none_or(|at| at.is_of(class))
        })
        .map(|bonus| bonus.value(a))
        .sum()
}

/// The chance in per cent of a rare effect of the value `value` and the parameters
/// `[a, b, c]` (`0x56EE3A`…): `(1 − a/(b + v))·100 + 0.5` on the x87 unit, 0 where the value is
/// not above `2⁻²³`, held at most at `c` and at least at 0.
pub fn rare_chance(value: f32, [a, b, c]: [f32; 3]) -> f64 {
    let p = if value > 2f32.powi(-23) {
        (1.0 - f64::from(a) / (f64::from(b) + f64::from(value))) * 100.0 + 0.5
    } else {
        0.0
    };
    p.min(f64::from(c)).max(0.0)
}

/// A strike's critical hit (the effect 859, `0x56E8CC`–`0x56F011`, #1779): of the value `value`
/// (none and no roll at 0), a roll of `R(0, 100)` below its chance ([`rare_chance`]) makes the
/// whole damage `damage` `⌊m·d/10⌋`, `m` of `R(15, 25)`, of `R(15, 30)` where `wider` (a
/// defender both a boss and of a champion's mark); none where the roll fails.
pub fn critical(
    damage: u32,
    value: f32,
    (parameters, wider): ([f32; 3], bool),
    dice: &mut impl Dice,
) -> Option<u32> {
    if value == 0.0 {
        return None;
    }
    let roll = dice.below(CRITICAL_FACES);
    if f64::from(roll) >= rare_chance(value, parameters) {
        return None;
    }
    let m = if wider {
        dice.below(16) + 15
    } else {
        dice.below(11) + 15
    };
    u32::try_from(u64::from(m) * u64::from(damage) / 10).ok()
}

/// How long a knocked-down hero lies (its timer held 5 s from firing, `+0x208` at `+0x204 − 5`,
/// `0x56E74A`), how far it is thrown back from its attacker (`+0x24D` 150 with `+0x200` bit
/// `0x20000`, `0x56E6C6`), and the slot it falls by, at the rate 1.0 (228, its `*_DYING_C`).
pub const KNOCKED_DOWN_SECONDS: f32 = 5.0;
pub const KNOCKED_BACK: f32 = 150.0;
pub const KNOCKED_DOWN_SLOT: u16 = 228;
/// How many knock-downs a hero takes until its marks are cleared (the stats' `+0x2B7` bits `0x80`
/// and `0x100`, the first and the second; with both set none knocks it down).
pub const KNOCK_DOWNS: u8 = 2;

/// Whether a blow knocks a player's hero down (`0x56B130` at `0x56E366`–`0x56E3FB`, #2311): its
/// attacker's level `attacker` above the struck one's `struck` by more than 4 and the roll `roll`
/// (`rand() & 1`, 0 or 1), its damage `damage` at least the struck one's health `health`, and the
/// struck one knocked down fewer than [`KNOCK_DOWNS`] times since its marks were cleared (`marks`).
pub fn knocks_down(
    (attacker, struck): (u32, u32),
    roll: u32,
    (damage, health): (u32, u32),
    marks: u8,
) -> bool {
    marks < KNOCK_DOWNS
        && i64::from(attacker) - i64::from(roll) - 4 > i64::from(struck)
        && health <= damage
}

/// The damage of a blow that knocks the hero down (`0x56E6F3`–`0x56E74A`): its health `health`
/// less a ninth of it, one less where that is all of it, at least 1; so that it keeps a ninth, and
/// a hero of 1 to 8 health keeps 1 but of 1 itself.
pub fn knocked_damage(health: u32) -> u32 {
    let damage = health - health / 9;
    let damage = if health <= damage {
        damage.saturating_sub(1)
    } else {
        damage
    };
    damage.max(1)
}

/// A strike's damage raised by its attacker's wounds (the effect 867, `0x56E15D`–`0x56E362`,
/// #1779): of the value `p`, a per cent, and the attacker's health `(current, most)`, the whole
/// damage `damage` becomes `⌊d·(1 + w·p·0.01·TollwutFactor)⌋`, `w` the share of its health lost;
/// as it was where `p` or `w` is 0.
pub fn wounded(damage: u32, p: f32, (current, most): (u32, u32), rules: &Rules) -> u32 {
    if p <= 0.0 || most == 0 {
        return damage;
    }
    let lost = to_f32(most.saturating_sub(current));
    let w = lost / to_f32(most);
    let x = w * p * 0.01;
    if x <= 0.0 {
        return damage;
    }
    let raised = f64::from(damage) * (1.0 + f64::from(x) * f64::from(rules.tollwut));
    whole_u32(raised)
}

/// The effect that raises its wearer's strikes by its own health (842, the text 1127).
pub const PAINKILLER: u32 = 842;
/// The life leech (841, the text 1125).
pub const LEECH: u32 = 841;

/// What the effect 842 of the value `v` adds to a strike's whole damage `damage`, which its
/// attacker pays of its own health (`0x5706F8`–`0x5707F1`, #1366):
/// `⌊⌊d·v·0.01⌋·Painkiller·0.01⌋`, each product on the x87 unit truncated; 0 where `v` is not
/// above 0.
pub fn painkiller(damage: u32, v: f32, rules: &Rules) -> u32 {
    if v <= 0.0 {
        return 0;
    }
    let first = whole_u32(f64::from(damage) * f64::from(v) * f64::from(0.01_f32));
    whole_u32(f64::from(first) * f64::from(rules.painkiller) * f64::from(0.01_f32))
}

/// The attacker's own health after it pays `cost` for its effect 842: at least 1
/// (`0x5707CA`–`0x5707F1`).
pub fn painkiller_paid(current: u32, cost: u32) -> u32 {
    current.saturating_sub(cost).max(1)
}

/// The life that the leech of the value `v` takes back from a strike of the whole damage `damage`
/// against a defender of the health `health` before it, `share` the difficulty's factor of its
/// value (1 on bronze, `crate::drops::Difficulty::leech`) and `distance` the two creatures' ground
/// distance (`0x5708D3`–`0x570A80`, #1366): `min(d, H)·v·share·0.01`, times
/// `Leechfactor/(distance + 1300)` where the distance counts (`LeechWithDist`), else
/// `Leechfactor/1300`, a factor below 0.01 making it 0 (the balance's `0x12C0` and `0x12C4`,
/// which its file does not name, 1300 and 0.01 by its constructor, `0x5E2093`, `0x5E21C8`); 0
/// where `v` is 0.
pub fn leech(
    (damage, health): (u32, u32),
    (v, share): (f32, f32),
    distance: f32,
    rules: &Rules,
) -> f32 {
    if v == 0.0 {
        return 0.0;
    }
    let taken = to_f32(damage.min(health)) * (v * share) * 0.01;
    let distance = if rules.leech_with_distance {
        distance
    } else {
        0.0
    };
    let factor = rules.leech_factor / (distance + LEECH_DISTANCE);
    if factor < LEECH_LEAST {
        return 0.0;
    }
    factor * taken
}

/// The life leech's distance at which its factor halves, and the least factor that takes
/// anything (the balance's `0x12C0` and `0x12C4`).
const LEECH_DISTANCE: f32 = 1_300.0;
const LEECH_LEAST: f32 = 0.01;

/// The attacker's health after its leech takes back `life`: raised by it, at most to its most,
/// truncated (`0x570A0A`–`0x570A80`).
pub fn leeched((current, most): (u32, u32), life: f32) -> u32 {
    let room = to_f32(most.saturating_sub(current));
    let life = if to_f32(current) + life > to_f32(most) {
        room
    } else {
        life
    };
    whole_u32(f64::from(to_f32(current) + life))
}

/// `x` truncated toward zero, held within a `u32`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a strike's damage, not negative, held within a u32"
)]
fn whole_u32(x: f64) -> u32 {
    x.clamp(0.0, f64::from(u32::MAX)) as u32
}

/// The modifier of the hero's sight on the maps' lens (the text 1130).
const FAR_SIGHT: u32 = 853;

/// The world units by which the sight on the maps' lens of a hero holding `holds` grows
/// (`0x6CE9B0`, `0x6CEA26`; docs/re/maps.md): 8 for each point of its items' modifier 853 over
/// its slots, and its sets' (`set_bonuses::Stats::sight`, #1727).
pub fn sight_bonus(holds: &Holds) -> f32 {
    let far: f32 = holds
        .items
        .iter()
        .flat_map(|item| item.bonuses)
        .filter(|bonus| bonus.effect & 0xFFFF == FAR_SIGHT)
        .map(|bonus| f32::from(bonus.value))
        .sum();
    8.0 * far + holds.sets.sight()
}

/// How many sockets an item's record has.
pub const SOCKETS: usize = 8;

/// An entry of the hero's list of bonuses, which the column's "+" shows (#1698): a condition, an
/// effect word and the values of the items' slots of them summed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listed {
    pub condition: u16,
    pub effect: u32,
    pub value: f32,
}

/// The hero's list of bonuses of the items `items` (`0x5796A0` at `0x57A42D`, sorted by
/// `0x55E5E0`): each bonus slot's value added to the entry of its condition and effect word, else
/// a new entry, the conditions of the effects 801 to 804 without their bits 13 and 14; the entries
/// of the effect 0 left out, the rest by their effects, 800 to 999 first, then those from 1000,
/// 600 to 799 and those below 200 (the effect's key 1800 more below 600, then 800 more below 800).
pub fn listed_bonuses(items: &[ItemValues]) -> Vec<Listed> {
    let mut list: Vec<Listed> = Vec::new();
    for bonus in items.iter().flat_map(|item| item.bonuses) {
        let condition = if (801..=804).contains(&(bonus.effect & 0xFFFF)) {
            bonus.condition & !0x6000
        } else {
            bonus.condition
        };
        let value = f32::from(bonus.value);
        match list
            .iter_mut()
            .find(|listed| listed.condition == condition && listed.effect == bonus.effect)
        {
            Some(listed) => listed.value += value,
            None => list.push(Listed {
                condition,
                effect: bonus.effect,
                value,
            }),
        }
    }
    list.retain(|listed| listed.effect & 0xFFFF != 0);
    list.sort_by_key(|listed| {
        let mut key = listed.effect & 0xFFFF;
        if key < 600 {
            key += 1800;
        }
        if key < 800 {
            key += 800;
        }
        key
    });
    list
}

/// Whether the items `items` of a holder of the type `holder` mark an undead that it fights
/// (`+0x2B7` bit `0x80`; `0x568D70` at `0x569095`, `0x56ACD0` at `0x56AE38`; docs/re/fight.md,
/// "The undead that rise again", #3385): one of their bonus slots against the undead's class, its
/// condition's low byte [`crate::undead::CLASS`], whose bits 8 to 11 admit the holder, whatever
/// its effect.
pub fn marks_undead(items: &[ItemValues], holder: u32) -> bool {
    items.iter().flat_map(|item| item.bonuses).any(|bonus| {
        bonus.condition.to_le_bytes()[0] == crate::undead::CLASS && bonus.admits(holder)
    })
}

/// A bonus slot of an item's record (docs/re/items.md): its condition word (`+0x3A`), its effect
/// (`+0x4A`, the effect in the low 16 bits, the attribute that scales it in byte 2) and its value
/// (`+0x6A`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Bonus {
    pub condition: u16,
    pub effect: u32,
    pub value: i16,
}

impl Bonus {
    /// Whether it counts in the values of a creature of type `holder` (`0x5796A0`): its
    /// condition's low byte 0 or 13, of no opponent's class, and its bits 8 to 11 0 or 7, or
    /// the holder's type (6 the Vampiress's both, 6 and 7; `0x568B30`).
    fn holds(self, holder: u32) -> bool {
        let [class, _] = self.condition.to_le_bytes();
        (class == 0 || class == 13) && self.admits(holder)
    }

    /// Whether its condition's bits 8 to 11 admit a holder of the type `holder` (`0x568B30`): 0
    /// or 7, else the holder's type, 6 the Vampiress's both, 6 and 7; the Dwarf's 8 and the
    /// Daemon's 9 their own type alone, where the original admits every holder for 8 to 15
    /// (docs/decisions/items.md, "A class's bonus for its own type alone").
    fn admits(self, holder: u32) -> bool {
        let [_, kind] = self.condition.to_le_bytes();
        let kind = u32::from(kind & 0xF);
        kind == 0 || kind == 7 || kind == holder || (kind == 6 && holder == 7)
    }

    /// Its value, times one of the attributes `a` over 100 by the effect's byte 2 (`0x568C40`:
    /// 1 `a0`, 2 `a2`, 3 `a1`, 4 `a3`, 5 `a4`, 6 `a5`), the product whole before the hundredth.
    fn value(self, a: [u32; 6]) -> f32 {
        let scale = match (self.effect >> 16) & 0xFF {
            1 => a[0],
            2 => a[2],
            3 => a[1],
            4 => a[3],
            5 => a[4],
            6 => a[5],
            _ => return f32::from(self.value),
        };
        let product = i64::from(self.value) * i64::from(scale);
        #[expect(
            clippy::cast_precision_loss,
            reason = "the client's product of a value and an attribute, a few thousand at most"
        )]
        let product = product as f32;
        product * 0.01
    }
}

/// The class of opponents `0x80` of a bonus slot's condition: a creature with a ranged weapon in a
/// hand (`0x54A2A0`) or of the type's mark 8 (docs/re/arts.md, "The art lines by id").
const AGAINST_RANGED: u8 = 0x80;
/// The class of opponents `0x81`: a creature with another at its `+0x1EC`, its mount or its rider.
const AGAINST_MOUNTED: u8 = 0x81;

/// The creature that a hurled item strikes, as the hurl's resolution weighs the item's bonus
/// slots against it (`0x56ACD0` with an attacker, docs/re/arts.md, "The art lines by id", the
/// damages of a hurled item): the thrower's type, whose bits `0x568B30` tests, and of the struck
/// one its side (`+0x1F0`), whether it holds a ranged weapon or is of the type's mark 8, and
/// whether it rides or is ridden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HurledAt {
    pub thrower: u32,
    pub side: u8,
    pub ranged: bool,
    pub mounted: bool,
}

impl HurledAt {
    /// Whether a slot against a class of opponents counts against it: its condition's low byte
    /// its side, `0x80` for one ranged, `0x81` for one mounted, where its bits 8 to 11 admit the
    /// thrower.
    fn counts(self, bonus: Bonus) -> bool {
        let [class, _] = bonus.condition.to_le_bytes();
        bonus.admits(self.thrower) && self.is_of(class)
    }

    /// Whether a slot's class of opponents `class` names it: its side, `0x80` for one ranged,
    /// `0x81` for one mounted.
    fn is_of(self, class: u8) -> bool {
        class == self.side
            || (class == AGAINST_RANGED && self.ranged)
            || (class == AGAINST_MOUNTED && self.mounted)
    }
}

/// What the bonus slots of a creature's items against a class of opponents add in a strike's
/// attack record (`0x568D70` with an opponent; docs/re/items.md, "The slots against a class of
/// opponents (`0x568D70`)", #3417): to each kind's ends (801 to 804) and resistance (with the
/// condition's bit 15), to its damage multipliers (805 to 808 of no bit or of the bit 14) and its
/// resistance's factor (of the bit 15), and to `A`'s (809) and `D`'s (810) multipliers; those of
/// the bit 13, the spells', count in no strike.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AgainstClass {
    pub ends: [f32; KINDS],
    pub resistance: [f32; KINDS],
    pub multipliers: [f32; KINDS],
    pub resistance_factors: [f32; KINDS],
    pub attack_factor: f32,
    pub defence_factor: f32,
    /// What an undead's damage multipliers and resistances' factors are multiplied by against a
    /// bearer of the purple potion ([`Self::with_potions`]), none otherwise.
    pub lowered: Option<f32>,
}

impl AgainstClass {
    /// These slots with the purple potions' part in the record (`0x569A29`–`0x569D72`;
    /// docs/re/items.md, "The slots against a class of opponents (`0x568D70`)", #3483): a holder
    /// that bears the potions of the values `own` against an undead, `opponent_undead`, takes
    /// their sum more on each damage multiplier and resistance's factor; an undead holder,
    /// `holder_undead`, against a bearer of the potions of the values `opponent` takes its
    /// multipliers and factors times their product, where the original divides them by each, a
    /// repair (docs/decisions/fight.md, "The purple potion lowers the undead").
    #[must_use]
    pub fn with_potions(
        mut self,
        own: &[f32],
        opponent_undead: bool,
        opponent: &[f32],
        holder_undead: bool,
    ) -> Self {
        if opponent_undead {
            let more: f32 = own.iter().sum();
            for kind in 0..KINDS {
                self.multipliers[kind] += more;
                self.resistance_factors[kind] += more;
            }
        }
        if holder_undead && !opponent.is_empty() {
            self.lowered = Some(opponent.iter().product());
        }
        self
    }
}

/// Whether a bonus slot of the condition `condition` and the effect word `effect` counts anywhere
/// (docs/re/items.md, "The slots against a class of opponents (`0x568D70`)", #3485): one of no
/// class of opponents, its condition's low byte 0 or 13, wherever its effect is read; one against
/// a class only in a strike's attack record, 801 to 810 but 805 to 808 of the spells' bit 13 alone
/// ([`against_class`]), and in the rare effects' getter, 840 to 869 ([`item_effect`]).
pub fn counts_against_class(condition: u16, effect: u32) -> bool {
    let [class, _] = condition.to_le_bytes();
    match effect & 0xFFFF {
        _ if class == 0 || class == 13 => true,
        801..=804 | 809 | 810 | 840..=869 => true,
        805..=808 => condition & 0x8000 != 0 || condition & 0x6000 != 0x2000,
        _ => false,
    }
}

/// What the slots against a class of the items `items` add against the opponent `at`
/// ([`AgainstClass`]): each slot whose condition's low byte is not 0 or 13 and that counts
/// against `at` ([`HurledAt`], its `thrower` the holder's type), its value by the holder's
/// stored attributes `attributes` (`0x568C40`), in the order of the items and their slots.
pub fn against_class(items: &[ItemValues], attributes: [f32; 6], at: HurledAt) -> AgainstClass {
    let a = attributes.map(whole);
    let mut add = AgainstClass::default();
    for bonus in items.iter().flat_map(|item| item.bonuses) {
        let [class, _] = bonus.condition.to_le_bytes();
        if class == 0 || class == 13 || !at.counts(bonus) {
            continue;
        }
        let value = bonus.value(a);
        let effect = bonus.effect & 0xFFFF;
        let kind = |first: u32| {
            effect
                .checked_sub(first)
                .and_then(|kind| usize::try_from(kind).ok())
        };
        match effect {
            801..=804 => {
                if let Some(kind) = kind(801) {
                    if bonus.condition & 0x8000 != 0 {
                        add.resistance[kind] += value;
                    } else {
                        add.ends[kind] += value;
                    }
                }
            }
            805..=808 => {
                if let Some(kind) = kind(805) {
                    // The first of the bits 15, 14 and 13 that it holds: the resistance's factor,
                    // the multipliers (as of no bit), or the spells' alone, which count in no strike.
                    let share = value * 0.01;
                    let condition = bonus.condition;
                    if condition & 0x8000 != 0 {
                        add.resistance_factors[kind] += share;
                    } else if condition & 0x6000 != 0x2000 {
                        add.multipliers[kind] += share;
                    }
                }
            }
            809 => add.attack_factor += value * 0.01,
            810 => add.defence_factor += value * 0.01,
            _ => {}
        }
    }
    add
}

impl ItemValues {
    /// Each kind's least and most damage of the item as a hurl deals it (`0x56ACD0`, #3372): its
    /// record's own, then its bonus slots in their order that count, their condition's low byte 0
    /// or 13 with no test of the thrower's type, and with the struck creature `at` those against
    /// its class that admit the thrower ([`HurledAt`], #3383; none without it, the tooltip's
    /// case): 801 to 804 without the condition's bit 15 add their value to both ends of their
    /// kind, 805 to 808 with its bit 14 multiply both by `(value + 100)·0.01`, each value by the
    /// thrower's attribute that its effect's byte 2 names, `attributes` the stats' words
    /// `+0x10`… ([`Combat::attributes`]).
    pub fn hurled_damage(&self, attributes: [f32; 6], at: Option<HurledAt>) -> [[f32; 2]; KINDS] {
        let a = attributes.map(whole);
        let mut damage = self.damage;
        for bonus in self.bonuses {
            let [class, _] = bonus.condition.to_le_bytes();
            if class != 0 && class != 13 && !at.is_some_and(|at| at.counts(bonus)) {
                continue;
            }
            let effect = bonus.effect & 0xFFFF;
            let Some(kind) = (match effect {
                801..=804 if bonus.condition & 0x8000 == 0 => effect.checked_sub(801),
                805..=808 if bonus.condition & 0x4000 != 0 => effect.checked_sub(805),
                _ => None,
            })
            .and_then(|kind| usize::try_from(kind).ok()) else {
                continue;
            };
            let value = bonus.value(a);
            let Some(ends) = damage.get_mut(kind) else {
                continue;
            };
            if effect <= 804 {
                ends[0] += value;
                ends[1] += value;
            } else {
                let times = (value + 100.0) * 0.01;
                ends[0] *= times;
                ends[1] *= times;
            }
        }
        damage
    }

    /// The values of an item's record, given as its `u16` words from its `+4`, as `Weapon.pak
    /// +0x84` holds a fixed item's and a hero template its items' (docs/re/items.md): each kind's
    /// least damage at `+0x1C`, its most at `+0x24`, `A` at `+0x2C`, `D` at `+0x2E` and the
    /// resistances at `+0x32`, its bonus slots ([`Bonus`]), its family (`+0x05`), its sockets
    /// (`+0x0C`), its classes, its skill, its quality and its difficulty (`+0x04` bits 24–27); a
    /// word past the end is 0. Its class and its template's scale are its type's,
    /// not its record's: none here.
    pub fn of_record(words: &[u16]) -> Self {
        let word = |offset: usize| words.get((offset - 4) / 2).copied().unwrap_or(0);
        let at = |offset: usize| f32::from(word(offset));
        let mut sockets = [0; SOCKETS];
        for (pair, offset) in sockets
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip((0x0C..).step_by(2))
        {
            *pair = word(offset).to_le_bytes();
        }
        Self {
            damage: std::array::from_fn(|kind| [at(0x1C + 2 * kind), at(0x24 + 2 * kind)]),
            resistance: std::array::from_fn(|kind| at(0x32 + 2 * kind)),
            attack: at(0x2C),
            defence: at(0x2E),
            bonuses: std::array::from_fn(|slot| Bonus {
                condition: word(0x3A + 2 * slot),
                effect: u32::from(word(0x4A + 4 * slot)) | (u32::from(word(0x4C + 4 * slot)) << 16),
                value: i16::from_le_bytes(word(0x6A + 2 * slot).to_le_bytes()),
            }),
            class: 0,
            scale: 0,
            family: u8::try_from(word(0x04) >> 8).unwrap_or(0),
            sockets,
            classes: (u32::from(word(0x04)) | (u32::from(word(0x06)) << 16))
                & (crate::equipment::CLASSES | crate::equipment::NO_CLASS),
            skill: word(0x1A).to_le_bytes(),
            quality: u8::try_from(word(0x06) & 0xF).unwrap_or(0),
            difficulty: u8::try_from((word(0x06) >> 8) & 0xF).unwrap_or(0),
        }
    }
}

/// The words of a template of the items' values (`wpmod.bin`, docs/re/items.md).
type TemplateWords = [u32; 53];

/// The templates of the items' values by the item types they serve, the first in the file's
/// order for a type (`0x42CA70`), and the types' parents (`Weapon.pak +0x24`).
#[derive(Clone, Debug, Default)]
pub struct Templates {
    by_type: HashMap<u32, TemplateWords>,
    /// The entries of the magic bonus of each type's template (`magic::bonus`).
    entries: HashMap<u32, Vec<[u32; 6]>>,
    parents: HashMap<u32, u32>,
    /// The types' families (`Weapon.pak +0x85`).
    families: HashMap<u32, u8>,
    /// The effects' records of the balance's image (`crate::drops::norms`), which hold a magic
    /// bonus's value; none without the balance.
    norms: Vec<[f32; 6]>,
    /// The level's factor's ends (`SpawnWeaponMin`, `SpawnWeaponMax`), which an item's own level
    /// takes ([`own_level`]).
    spawn: [f32; 2],
}

/// The constant 0.01 of the item maker and of the skills (`0x890CB0`), a single-precision float a
/// little below it.
pub(crate) const HUNDREDTH: f64 = 0.009_999_999_776_482_582;

/// A value stored as a single-precision float.
fn single(value: f64) -> f64 {
    f64::from(stored(value))
}

/// A double stored as a float, as the x87 unit stores a result: the nearest float.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the original stores the value as a float"
)]
pub(crate) fn stored(value: f64) -> f32 {
    value as f32
}

/// A per cent `value` added to a multiplier `times` as the world's x87 unit adds it, at 53 bits
/// (#589), and stored as a float (`0x566070`, `0x5796A0`): `value` times the float 0.01
/// (`0x890CB0`) plus `times` (#593).
fn raised(times: f32, value: f32) -> f32 {
    stored(f64::from(value) * HUNDREDTH + f64::from(times))
}

/// The whole part of a double, 0 below 0.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an item's value, whole and positive, far below the integers' range"
)]
fn whole_f64(value: f64) -> u32 {
    value.max(0.0).floor() as u32
}

/// A word of a template read as signed.
fn signed(word: u32) -> i64 {
    i64::from(i32::from_ne_bytes(word.to_ne_bytes()))
}

/// The game's roll of a whole number between `least` and `most` (`0x443B20`): a negative least
/// counts as 0, a negative most as 1, the two swapped when reversed.
fn roll_between(least: i64, most: i64, rng: &mut impl Dice) -> f64 {
    let (a, b) = (least.max(0), if most < 0 { 1 } else { most });
    let (low, high) = (a.min(b), a.max(b));
    let span = u32::try_from(high - low + 1).unwrap_or(1);
    let rolled = low + i64::from(rng.below(span));
    f64::from(u32::try_from(rolled).unwrap_or(0))
}

impl Templates {
    /// The templates of `modifiers` and the parents of `weapons`.
    pub fn new(modifiers: &[WeaponModifier], weapons: &[Weapon]) -> Self {
        let mut by_type = HashMap::new();
        let mut entries = HashMap::new();
        for modifier in modifiers {
            let Ok(words) = TemplateWords::try_from(modifier.words.as_slice()) else {
                continue;
            };
            let count = usize::try_from(words[5]).unwrap_or(0).min(5);
            for &item in &words[..count] {
                by_type.entry(item).or_insert(words);
                entries
                    .entry(item)
                    .or_insert_with(|| modifier.entries.clone());
            }
        }
        let parents = weapons
            .iter()
            .filter(|w| w.parent != 0)
            .map(|w| (w.id, w.parent))
            .collect();
        let families = weapons
            .iter()
            .filter_map(|w| Some((w.id, u8::try_from(w.words_84.first()? >> 8).ok()?)))
            .collect();
        Self {
            by_type,
            entries,
            parents,
            families,
            norms: Vec::new(),
            spawn: [25.0, 275.0],
        }
    }

    /// The templates with the effects' records of `balance`, which the magic bonus holds its
    /// values by (#2265).
    #[must_use]
    pub fn with_balance(mut self, balance: Option<&Balance>) -> Self {
        self.norms = balance.map_or_else(Vec::new, |b| crate::drops::norms(&b.image));
        if let Some(b) = balance {
            self.spawn = [
                b.f32("SpawnWeaponMin").unwrap_or(self.spawn[0]),
                b.f32("SpawnWeaponMax").unwrap_or(self.spawn[1]),
            ];
        }
        self
    }

    /// The values of a unique's or a set piece's record `values` of the type `item` and its own
    /// level `own` raised to `level` on `difficulty` (`0x5C2210`, docs/re/items.md, "A pass:
    /// making the item"; #2268), with its new own level; none where the type itself has no
    /// template (no parent taken), which leaves the record as it stands.
    /// The level is held at its own at least; its damage, resistances, `A` and `D` are each
    /// rescaled by `r = (S·f·0.01)/V₀`, the template's budget at the level (its scale `S`,
    /// `f = 25 + 2.5·level`) over the record's own sum `V₀` (half the damage's ends and the
    /// resistances; 1 where it is 0), `⌊v·r + 0.5⌋`; what the new sum falls short of the budget by
    /// goes, rounded, to the first kind's most that has any, else to the first resistance; its
    /// own level is then worked out anew ([`own_level`]). A bonus of no effect, of an attribute's
    /// scaling or of a record's third float below `10⁻⁵` takes `⌊v·d + 0.5⌋` by the difficulty's
    /// `d` (1.0, 1.33, 1.66, 2.0, 2.33); another, by its record's third and fifth floats `f₃`
    /// and `f₅`, `min((ℓ₁ + 9)·f₃, (ℓ₁ + 9)·k·f₅)·d` of its steps `k = ⌊v/((ℓ₀ + 9)·f₅) + 0.5⌋`,
    /// at least 1, truncated, where that is more.
    pub fn raise(
        &self,
        item: u32,
        values: &ItemValues,
        (own, level, difficulty): (u32, u32, Difficulty),
    ) -> Option<(ItemValues, u32)> {
        let words = self.by_type.get(&item)?;
        let mut values = *values;
        let level = level.max(own);
        let scale = f64::from(words[6]);
        let sum = |values: &ItemValues| {
            let ends: f64 = values
                .damage
                .iter()
                .map(|[least, most]| f64::from(*least) + f64::from(*most))
                .sum();
            let resistances: f64 = values.resistance.iter().copied().map(f64::from).sum();
            (0.5 * ends, resistances)
        };
        let (half, resistances) = sum(&values);
        let before = half + resistances;
        let f = single(25.0 + 250.0 * f64::from(level) * HUNDREDTH);
        let budget = scale * f * HUNDREDTH;
        let r = if before > f64::from(2f32.powi(-23)) {
            budget / before
        } else {
            1.0
        };
        let rescaled = |v: f32| to_f32(whole_f64((f64::from(v) * r + 0.5).max(0.0)));
        for ends in &mut values.damage {
            *ends = ends.map(rescaled);
        }
        values.resistance = values.resistance.map(rescaled);
        values.attack = rescaled(values.attack);
        values.defence = rescaled(values.defence);
        let target = single(budget);
        let (half, resistances) = sum(&values);
        if half + resistances + 0.5 < target {
            let rest = to_f32(whole_f64(target - (half + resistances) + 0.5));
            if half != 0.0 {
                if let Some(ends) = values.damage.iter_mut().find(|ends| ends[1] != 0.0) {
                    ends[1] += rest;
                }
            } else if let Some(resistance) = values.resistance.iter_mut().find(|r| **r != 0.0) {
                *resistance += rest;
            }
        }
        values.scale = words[6];
        let raised = own_level(&values, self.spawn).max(1);
        let d = f64::from(match difficulty {
            Difficulty::Bronze => 1.0_f32,
            Difficulty::Silver => 1.33,
            Difficulty::Gold => 1.66,
            Difficulty::Platinum => 2.0,
            Difficulty::Niobium => 2.33,
        });
        let inverse = single(1.0 / d);
        for bonus in &mut values.bonuses {
            let v = f64::from(bonus.value);
            let record = crate::drops::norm(&self.norms, bonus.effect & 0xFFFF);
            let (f3, f5) = record.map_or((0.0, 0.0), |record| (record[2], record[4]));
            if bonus.effect & 0xFFFF == 0 || bonus.effect & 0xFF_0000 != 0 || f3 < 1e-5 {
                bonus.value = short((v * d + 0.5).trunc());
            } else {
                let steps = (v / ((f64::from(own) + 9.0) * f64::from(f5)) + 0.5).trunc();
                let span = f64::from(raised) + 9.0;
                let by_cap = single(span) * f64::from(f3);
                let by_steps = single(span * steps) * f64::from(f5);
                let x = by_cap.min(by_steps) / inverse;
                let new = whole_f64(x.max(1.0));
                let old = u32::from(u16::from_le_bytes(bonus.value.to_le_bytes()));
                if new > old {
                    bonus.value = short(f64::from(new));
                }
            }
        }
        Some((values, raised))
    }

    /// The effects' records of the balance's image, which the quality pass weighs the bonuses by.
    pub(crate) fn norms(&self) -> &[[f32; 6]] {
        &self.norms
    }

    /// The words 38 to 40 of the template of an item of type `item`, read as signed
    /// (docs/re/items.md, "The template"): a byte of the item's flags, 29 for "make nothing" and
    /// −1 for a type that the drops never make; the item's least level; and the least quality a
    /// drop takes the type at. The template is the maker's, by the chain of parents, which on
    /// file finds the same as the drops' own lookup `0x42CA70` (one parent) for every type they
    /// choose from (#414).
    pub fn limits(&self, item: u32) -> Option<[i64; 3]> {
        self.of(item)
            .map(|words| [38, 39, 40].map(|i| signed(words[i])))
    }

    /// The type that the item maker's namer takes for an item of type `item` (`0x5C3130`): its
    /// parent's while the type lies within 2000–2999 or 6500–7999, at most six times; `None`
    /// where a type of the chain has no parent.
    pub fn root(&self, item: u32) -> Option<u32> {
        let mut item = item;
        for _ in 0..6 {
            if !matches!(item, 2000..=2999 | 6500..=7999) {
                break;
            }
            item = *self.parents.get(&item)?;
        }
        Some(item)
    }

    /// The word 38 of the template of type `item` itself (`0x42CA70`), read as signed: the byte
    /// of the made item's flags, which names its family, and its class for the namer.
    pub fn word_38(&self, item: u32) -> Option<i64> {
        self.by_type.get(&item).map(|words| signed(words[38]))
    }

    /// The word 40 of the template of type `item` itself (`0x42CA70`), read as signed: the
    /// quality of its family's items, 15 a unique's.
    pub fn word_40(&self, item: u32) -> Option<i64> {
        self.by_type.get(&item).map(|words| signed(words[40]))
    }

    /// The low byte of the word 38 of the template that the item maker takes for an item of type
    /// `item` (through its parents, as [`Self::make`]), the key of its family's list of sockets
    /// (`0x440470`); none without a template.
    pub fn made_family(&self, item: u32) -> Option<u8> {
        self.of(item).map(|words| words[38].to_le_bytes()[0])
    }

    /// The words 38 to 40 of the template that the drops' lookup `0x42CA70` finds for an item of
    /// type `item` (#596): its parent's, once, for a type within 2001–2998 or 6501–7998, none
    /// where that parent lies within 2000–2999 or 6500–7999 itself, else its own.
    pub fn looked_up(&self, item: u32) -> Option<[i64; 3]> {
        let item = if matches!(item, 2001..=2998 | 6501..=7998) {
            match self.parents.get(&item) {
                Some(2000..=2999 | 6500..=7999) => return None,
                Some(&parent) => parent,
                None => item,
            }
        } else {
            item
        };
        self.by_type
            .get(&item)
            .map(|words| [38, 39, 40].map(|i| signed(words[i])))
    }

    /// The scale of the template of an item of type `item` (its word 6), 0 without one: the
    /// level's estimate takes it ([`item_level`], `0x5D3AB0`).
    pub fn scale(&self, item: u32) -> u32 {
        self.of(item).map_or(0, |words| words[6])
    }

    /// The template of an item of type `item`, its parent's while the type lies within 2000–2999
    /// or 6500–7999, at most six times (`0x5D5080`).
    fn of(&self, item: u32) -> Option<&TemplateWords> {
        self.by_type.get(&self.resolved(item))
    }

    /// The type whose template an item of type `item` takes ([`Self::of`]).
    fn resolved(&self, item: u32) -> u32 {
        let mut item = item;
        for _ in 0..6 {
            if !matches!(item, 2000..=2999 | 6500..=7999) {
                break;
            }
            match self.parents.get(&item) {
                Some(&parent) => item = parent,
                None => break,
            }
        }
        item
    }

    /// The values of an item of type `item` made at `level` on `difficulty` (`0x5D5080`,
    /// docs/re/items.md), none without a template or for its word 38 of 29: the level's factor
    /// `f = 25 + 2.5·level`; the damage's budget `p = max(S·f/100 + 0.5, 1)` by the scale `S`,
    /// its kinds rolled by their chances, the elements' shares moved by the difficulty's term
    /// ([`Difficulty::term`]), normalised to `p` and split by the spread `w` into a least and a
    /// most; the resistances likewise, unsplit and without the term; `A` and `D` by their
    /// chances times `f`; then its three triples ([`triples`], #2266) and its magic bonus in its
    /// first slot (`magic::bonus`, #2265), its class byte for an item of every class: its
    /// record's class bits that the maker keeps, `kept` (0 for a weapon, a shield or a ring,
    /// [`crate::drops::Catalogue::kept_classes`]), with the triples'; and the difficulty plus one
    /// ([`ItemValues::difficulty`]).
    pub fn make<D: Dice>(
        &self,
        item: u32,
        level: u32,
        (difficulty, kept): (Difficulty, u32),
        rng: &mut D,
    ) -> Option<ItemValues> {
        let words = self.of(item)?;
        if words[38] == 29 {
            return None;
        }
        let w = |i: usize| signed(words[i]);
        let whole_level = level.min(270);
        let level = f64::from(whole_level);
        let f = single(25.0 + 250.0 * level * HUNDREDTH);
        let p = single((f64::from(words[6]) * f * HUNDREDTH + 0.5).max(1.0));
        let chance = |i: usize, rng: &mut D| i64::from(rng.below(100)) < w(i);
        // A triple's least and most, the most above the least.
        let rolled = |i: usize, rng: &mut D| {
            let (least, most) = (w(i + 1), w(i + 2));
            roll_between(least, most.max(least + 1), rng)
        };
        let mut values = ItemValues {
            scale: words[6],
            family: self.families.get(&item).copied().unwrap_or(0),
            difficulty: u8::try_from(difficulty.index() + 1).unwrap_or(0),
            ..ItemValues::default()
        };
        // The damage: fire, then magic and poison (unless both others) moved by the difficulty's
        // term `d`, each element adding `⌊a·d⌋` to a sum `s`, then physical less `s`.
        let d = f64::from(difficulty.term());
        if [8, 11, 14, 17].iter().any(|&i| w(i) > 0) {
            let mut a = [0_u32; KINDS];
            let mut s = 0_u32;
            for (kind, i) in [(1, 11), (2, 14), (3, 17)] {
                if kind == 3 && a[1] > 0 && a[2] > 0 {
                    continue;
                }
                if chance(i, rng) {
                    let moved = if kind == 1 { 1.0 } else { 1.0 + d };
                    a[kind] = whole_f64((moved * rolled(i, rng) * p * HUNDREDTH).max(1.0));
                    s += whole_f64(f64::from(a[kind]) * d);
                }
            }
            if chance(8, rng) {
                a[0] = if a[1..].iter().all(|&v| v == 0) {
                    whole_f64(p)
                } else {
                    whole_f64((rolled(8, rng) * p * HUNDREDTH - f64::from(s)).max(0.0))
                };
            }
            let n = normalised(a, p);
            let q = (f64::from(words[7]) * HUNDREDTH).min(100.0);
            for (ends, &n) in values.damage.iter_mut().zip(&n) {
                if n > 0 {
                    let n = f64::from(n);
                    *ends = [
                        to_f32(whole_f64((n - n * q).max(1.0))),
                        to_f32(whole_f64((q + 1.0) * n)),
                    ];
                }
            }
        }
        // The resistances: 1, 2, 3 (unless both others), then 0.
        if [20, 23, 26, 29].iter().any(|&i| w(i) > 0) {
            let mut a = [0_u32; KINDS];
            for (kind, i) in [(1, 23), (2, 26), (3, 29)] {
                if kind == 3 && a[1] > 0 && a[2] > 0 {
                    continue;
                }
                if chance(i, rng) {
                    a[kind] = whole_f64((rolled(i, rng) * p * HUNDREDTH).max(1.0));
                }
            }
            if chance(20, rng) {
                a[0] = if a[1..].iter().all(|&v| v == 0) {
                    whole_f64(p)
                } else {
                    whole_f64(rolled(20, rng) * p * HUNDREDTH)
                };
            }
            values.resistance = normalised(a, p).map(to_f32);
        }
        for (value, i) in [(&mut values.attack, 32), (&mut values.defence, 35)] {
            if chance(i, rng) {
                let (least, most) = (w(i + 1), w(i + 2));
                *value = to_f32(whole_f64(roll_between(least, most, rng) * f * HUNDREDTH));
            }
        }
        (values.classes, values.skill) = triples(words, whole_level, rng);
        let every =
            (kept | values.classes) & crate::equipment::CLASSES == crate::equipment::CLASSES;
        if let Some(entries) = self.entries.get(&self.resolved(item)) {
            values.bonuses[0] =
                magic::bonus(entries, &self.norms, (whole_level, difficulty, every), rng)
                    .unwrap_or_default();
        }
        Some(values)
    }
}

/// The class bits of the triples' ids 10 to 17 (`0x5D5500`'s cases): the Gladiator's, the
/// Seraphim's, the Wood Elf's, the Dark Elf's, the Mage's, the Vampiress's, the Dwarf's and the
/// Daemon's.
const TRIPLE_CLASSES: [u32; 8] = [0x2, 0x1, 0x10, 0x8, 0x4, 0x20, 0x40_0000, 0x80_0000];

/// The three triples of a template's words 41 to 52 at `level` (`0x5D5080`, #2266): each of a
/// chance below 101 (its words `41 + 3i`) and an id not 0 (`50 + i`) holds by a roll
/// `rand() % 100` below its chance, drawn only then, its value the level over its divisor
/// (`42 + 3i`, 5 where 0), truncated; an id of 10 to 17 gives the item a class's bit
/// ([`TRIPLE_CLASSES`]), one above 100 the skill `id − 100` that wearing it needs at that value
/// (`+0x1A`, `+0x1B`). The class bits and the skill.
fn triples<D: Dice>(words: &TemplateWords, level: u32, rng: &mut D) -> (u32, [u8; 2]) {
    let mut classes = 0;
    let mut skill = [0; 2];
    for i in 0..3 {
        let (chance, divisor, id) = (words[41 + 3 * i], words[42 + 3 * i], words[50 + i]);
        if chance >= 101 || id == 0 || rng.below(100) >= chance {
            continue;
        }
        let value = u8::try_from(level / if divisor == 0 { 5 } else { divisor }).unwrap_or(u8::MAX);
        match id {
            10..=17 => {
                classes |= usize::try_from(id - 10)
                    .ok()
                    .and_then(|k| TRIPLE_CLASSES.get(k))
                    .copied()
                    .unwrap_or(0);
            }
            101.. => skill = [u8::try_from(id - 100).unwrap_or(u8::MAX), value],
            _ => {}
        }
    }
    (classes, skill)
}

/// The raw values `a` normalised to the budget `p` (`0x5D0280`): each `⌊a·p/T⌋` of their total
/// `T`, the physical `⌊p⌋` when the total is 0, the remainder `⌊p − Σ + 0.5⌋` to the first that
/// has any.
fn normalised(mut a: [u32; KINDS], p: f64) -> [u32; KINDS] {
    if a.iter().all(|&v| v == 0) {
        a[0] = whole_f64(p);
    }
    let total = f64::from(a.iter().sum::<u32>());
    if total <= 0.0 {
        return a;
    }
    let mut n = a.map(|v| whole_f64(f64::from(v) * p / total));
    let rest = whole_f64(p - f64::from(n.iter().sum::<u32>()) + 0.5);
    if let Some(first) = n.iter_mut().find(|v| **v > 0) {
        *first += rest;
    }
    n
}

/// The skills a creature of `base` counts at level `level`, and their levels: an NPC the first
/// of its slots, none below level 3, one up to 6, two up to 20, three up to 35, else all eight,
/// each at a third of its level (`0x564D60`); a hero its first two slots and those it learnt,
/// each at its base level ([`Base::levels`], at least 1; the stats' `+0x2C`…, #1522).
pub fn skills(base: &Base, level: u32, hero: bool) -> Vec<(u8, u32)> {
    if hero {
        return hero_slots(base);
    }
    let at = level / 3;
    base.skills
        .iter()
        .take(npc_slots(level))
        .filter(|&&skill| skill != 0)
        .map(|&skill| (skill, at))
        .collect()
}

/// How many of an NPC's first slots the level's setter raises at level `level` (`0x564D60`).
fn npc_slots(level: u32) -> usize {
    match level {
        0..3 => 0,
        3..=6 => 1,
        7..=20 => 2,
        21..=35 => 3,
        _ => 8,
    }
}

/// A hero's skills: its first two slots and those it learnt, each at its base level.
fn hero_slots(base: &Base) -> Vec<(u8, u32)> {
    base.skills
        .iter()
        .zip(base.levels)
        .enumerate()
        .filter(|&(slot, (&skill, at))| skill != 0 && (slot < 2 || at > 0))
        .map(|(_, (&skill, at))| (skill, u32::from(at).max(1)))
        .collect()
}

/// The skills that the statistics window lists of a creature that is no hero at level `level`
/// (`0x6A9790` over the stats that `0x586C00` and `0x564D60` made): every slot that holds a
/// skill, in order, those that the level's setter raises at a third of the level and the others
/// at 0 (docs/re/character.md, #1546).
pub fn listed_skills(base: &Base, level: u32) -> Vec<(u8, u32)> {
    let raised = npc_slots(level);
    base.skills
        .iter()
        .enumerate()
        .filter(|&(_, &skill)| skill != 0)
        .map(|(slot, &skill)| (skill, if slot < raised { level / 3 } else { 0 }))
        .collect()
}

/// An attribute of base `b` grown by the level `level`, `b + (L − 1)·b/10` (`0x564D60`), the
/// division truncated toward 0 as the original's integers divide it: at the level 0 that a sector
/// without levels holds a creature at, `b` less a tenth of it, truncated (#2870).
pub fn grown_by(b: u32, level: u32) -> u32 {
    let b = i64::from(b);
    u32::try_from(b + b * (i64::from(level) - 1) / 10).unwrap_or(0)
}

/// The bonuses of the items and the sets of `holds` to the skills of `base`'s slots at level
/// `level` (the stats' `+0x34 + i`, cleared as the recomputation starts, `0x5796A0` at
/// `0x57AC6E`): each bonus that holds for the creature, its value grown by its attribute and
/// truncated, an effect `e` of 600 to 798 to the first slot that holds the skill `e − 599`
/// (`0x5824A0(slot, v, 0)`), the effect 849 to every slot; each set's skill to the first slot that
/// holds it (`0x571710`); each held within 0 and 255.
pub fn skill_bonuses(base: &Base, level: u32, holds: &Holds) -> [u8; 8] {
    let items = &holds.items;
    let attributes = base.attributes.map(u32::from);
    let grown: [u32; 6] =
        std::array::from_fn(|i| grown_by(attributes[i], level) + u32::from(base.extras[i]));
    let mut sums = [0_i64; 8];
    for bonus in items
        .iter()
        .flat_map(|item| item.bonuses)
        .filter(|bonus| bonus.holds(base.id))
    {
        let value = i64::from(whole_signed(bonus.value(grown)));
        match bonus.effect & 0xFFFF {
            effect @ 600..=798 => {
                let skill = u8::try_from(effect - 599).unwrap_or(0);
                if let Some(slot) = base.skills.iter().position(|&held| held == skill) {
                    sums[slot] += value;
                }
            }
            849 => {
                for sum in &mut sums {
                    *sum += value;
                }
            }
            _ => {}
        }
    }
    for &(skill, value) in &holds.sets.skills {
        if let Some(slot) = base.skills.iter().position(|&held| held == skill) {
            sums[slot] += i64::from(value);
        }
    }
    sums.map(|sum| u8::try_from(sum.clamp(0, 255)).unwrap_or(0))
}

/// The bonuses of the items of `holds` to the combat arts of a creature of `base` at level
/// `level` (`0x5796A0` at `0x57AC6E`): each bonus that holds for it of an effect below 200 or
/// above 999 (an art's id), its value grown by its attribute and truncated, as a word; a value
/// below 0, which `0x581F80` would refuse as a word past 255, is left out; then the sets' arts'
/// (`0x571710`). Their entries take them by [`crate::arts::Arts::set_bonuses`], with the sets'
/// bonus of every art held.
pub fn art_bonuses(base: &Base, level: u32, holds: &Holds) -> Vec<(u16, u16)> {
    let attributes = base.attributes.map(u32::from);
    let grown: [u32; 6] =
        std::array::from_fn(|i| grown_by(attributes[i], level) + u32::from(base.extras[i]));
    holds
        .items
        .iter()
        .flat_map(|item| item.bonuses)
        .filter(|bonus| bonus.holds(base.id))
        .filter_map(|bonus| {
            let effect = u16::try_from(bonus.effect & 0xFFFF).ok()?;
            if effect == 0 || (200..=999).contains(&effect) {
                return None;
            }
            let value = u16::try_from(whole_signed(bonus.value(grown))).ok()?;
            Some((effect, value))
        })
        .chain(
            holds
                .sets
                .arts
                .iter()
                .filter_map(|&(art, value)| Some((art, u16::try_from(value).ok()?))),
        )
        .collect()
}

/// The item effect `845_Konzentration`, which raises every weapon art's bonus.
pub const CONCENTRATION: u32 = 845;
/// The item effect `848_Agilitat`, which raises `A`'s and `D`'s multipliers.
pub const AGILITY: u32 = 848;

/// The bonus of the items of `holds` to every weapon art of a creature of `base` at level `level`
/// (`0x5796A0` at `0x57A9E3`): each slot of the effect [`CONCENTRATION`] that holds for it, its
/// value grown by its attribute and truncated, summed, at least 0;
/// [`crate::arts::Arts::set_bonuses`] gives it to each weapon art but 1019.
pub fn concentration(base: &Base, level: u32, holds: &Holds) -> u16 {
    let attributes = base.attributes.map(u32::from);
    let grown: [u32; 6] =
        std::array::from_fn(|i| grown_by(attributes[i], level) + u32::from(base.extras[i]));
    let sum: i32 = holds
        .items
        .iter()
        .flat_map(|item| item.bonuses)
        .filter(|bonus| bonus.holds(base.id) && bonus.effect & 0xFFFF == CONCENTRATION)
        .map(|bonus| whole_signed(bonus.value(grown)))
        .sum();
    u16::try_from(sum.max(0)).unwrap_or(u16::MAX)
}

/// A value truncated toward zero into an `i32`, as the client's `__ftol` stores a bonus.
fn whole_signed(value: f32) -> i32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a bonus's value, far within the integers' range"
    )]
    let whole = value.trunc() as i32;
    whole
}

/// [`skills`] of a hero who holds and wears what `holds` holds, each skill at its base level and
/// its items' and sets' bonus ([`skill_bonuses`]), as the skills' parts of the recomputation and
/// the statistics window take them (`0x566070`, `0x582450`), at most 255.
pub fn hero_skills(base: &Base, level: u32, holds: &Holds) -> Vec<(u8, u32)> {
    skills_held(base, level, true, holds)
}

/// [`skills`] of a creature of `base` at level `level`, a hero or not (`hero`), that holds and
/// wears what `holds` holds: each skill at its level and its items' and sets' bonus
/// ([`skill_bonuses`]), at most 255, as `0x582450` reads a creature's level in a skill, its
/// slot's base and its bonus (a follower's test of an item and of its second weapon, its fight;
/// #2948).
pub fn skills_held(base: &Base, level: u32, hero: bool, holds: &Holds) -> Vec<(u8, u32)> {
    let bonuses = skill_bonuses(base, level, holds);
    skills(base, level, hero)
        .into_iter()
        .map(|(skill, at)| {
            let bonus = base
                .skills
                .iter()
                .position(|&held| held == skill)
                .map_or(0, |slot| u32::from(bonuses[slot]));
            (skill, (at + bonus).min(255))
        })
        .collect()
}

/// The riding skill (`Reiten`), which weighs a rider's `A` multiplier ([`combat_with`]).
pub const RIDING: u8 = 22;

/// A skill's per cent at level `level` (`0x566070`), of the balance's triple `[off, S, w]`:
/// `off` at level 1, `w` at level `S + 1`, `off + 2(w − off)(1 − 1/(1 + (level − 1)/S))`; none
/// below level 1. The world's x87 unit computes it at 53 bits and stores it as a float (#589,
/// #593): the float nearest the doubles' result, which single precision can miss by a bit.
pub(crate) fn curve(triple: [f32; 3], level: u32) -> f32 {
    stored(per_cent(triple, level))
}

/// Set 46's bonus at the wearer's level `level` (`0x565D70`): the Resistance skill's curves at a
/// quarter of the level, at least 1, each kind's over 100 to its resistance's factor, and its
/// pace's curve, which the pace takes added and truncated.
pub fn resistance_curves(rules: &Rules, level: u32) -> ([f32; KINDS], f32) {
    let at = (level / 4).max(1);
    (
        rules
            .curves
            .resistances
            .map(|triple| curve(triple, at) / 100.0),
        curve(rules.curves.pace, at),
    )
}

/// Set 48's bonus at the wearer's level `level` with a ranged weapon in hand: the Ranged Combat
/// skill's curves at a third of the level, at least 1, over 100 to `A`'s multiplier, and its
/// speed's, truncated, to the attack speed.
pub fn ranged_curves(rules: &Rules, level: u32) -> (f32, f32) {
    let at = (level / 3).max(1);
    (
        curve(rules.curves.ranged, at) / 100.0,
        curve(rules.curves.ranged_speed, at).trunc(),
    )
}

/// A skill's per cent at level `level` as the world's x87 unit computes it at 53 bits, before
/// it is stored ([`curve`]): the most health's raise keeps it on the unit (`0x5658F0`, #598).
fn per_cent([off, steps, most]: [f32; 3], level: u32) -> f64 {
    if level < 1 || steps <= 0.0 {
        return 0.0;
    }
    let [off, steps, most] = [off, steps, most].map(f64::from);
    let x = (most - off) * (1.0 - 1.0 / (f64::from(level - 1) / steps + 1.0));
    x + x + off
}

/// The caster's magic lore's per cent (the skill 14, `MK…`) at its level among `skills`, which
/// raises the healing (`0x565D70`) and every kind of its spells' multipliers.
pub fn magic_lore(skills: &[(u8, u32)], rules: &Rules) -> f32 {
    skills
        .iter()
        .filter(|&&(skill, _)| skill == 14)
        .map(|&(_, at)| curve(rules.curves.magic, at))
        .sum()
}

/// The balance's triples of the skills' curves (`0x566070`): the damages' (2, `WK…`), the
/// attack's and the defence's (8, `W…AW`, `W…VW`), the regeneration's and the most health's (10,
/// `HR…AW`, `HP…VW`), the
/// defence's again (9, `P…`, with a shield `P…S`), each resistance's and the pace's (11, `R…Ph`,
/// `R…Fe`, `R…Ma`, `R…Gi`, `R…SP`), the fist fight's attack and attack speed (24, `FK…AW`,
/// `FK…SP`), and the magic lore's (14, `MK…`).
#[derive(Clone, Debug, PartialEq)]
struct Curves {
    damage: [f32; 3],
    magic: [f32; 3],
    attack: [f32; 3],
    defence: [f32; 3],
    regeneration: [f32; 3],
    health: [f32; 3],
    parry: [f32; 3],
    parry_shield: [f32; 3],
    resistances: [[f32; 3]; KINDS],
    pace: [f32; 3],
    fist: [f32; 3],
    fist_speed: [f32; 3],
    /// The ranged combat's (7, `FEK…AW`, `FEK…SP`), which set 48 takes (#1727).
    ranged: [f32; 3],
    ranged_speed: [f32; 3],
    /// The skill 26's (`BA…`, at `0xAD45D8` to `0xAD45E0`), which the Dark Elf's traps take
    /// (#3135; **hypothesis**: the traps' lore).
    traps: [f32; 3],
}

impl Default for Curves {
    /// The original's values.
    fn default() -> Self {
        Self {
            damage: [12.0, 50.0, 200.0],
            magic: [12.0, 50.0, 200.0],
            attack: [7.0, 50.0, 125.0],
            defence: [13.0, 50.0, 225.0],
            regeneration: [6.0, 50.0, 150.0],
            health: [4.0, 50.0, 130.0],
            parry: [15.0, 50.0, 250.0],
            parry_shield: [25.0, 50.0, 375.0],
            resistances: [
                [12.0, 50.0, 250.0],
                [12.0, 50.0, 200.0],
                [12.0, 50.0, 200.0],
                [12.0, 50.0, 200.0],
            ],
            pace: [1.0, 50.0, 10.0],
            fist: [12.0, 50.0, 200.0],
            fist_speed: [6.0, 50.0, 100.0],
            ranged: [9.0, 50.0, 150.0],
            ranged_speed: [6.0, 50.0, 100.0],
            traps: [6.0, 50.0, 100.0],
        }
    }
}

impl Curves {
    /// The triples of `balance`, the original's where it lacks them.
    fn of(balance: &Balance) -> Self {
        let default = Self::default();
        let triple = |names: [&str; 3], or: [f32; 3]| {
            let mut values = or;
            for (value, name) in values.iter_mut().zip(names) {
                *value = balance.f32(name).unwrap_or(*value);
            }
            values
        };
        let resistance = |kind: usize, suffix: &str| {
            triple(
                [
                    &format!("Roff{suffix}"),
                    &format!("R__s{suffix}"),
                    &format!("R__w{suffix}"),
                ],
                default.resistances[kind],
            )
        };
        Self {
            damage: triple(["WKoff", "WK_s", "WK_w"], default.damage),
            magic: triple(["MKoff", "MK_s", "MK_w"], default.magic),
            attack: triple(["WoffAW", "W__sAW", "W__wAW"], default.attack),
            defence: triple(["WoffVW", "W__sVW", "W__wVW"], default.defence),
            regeneration: triple(["HRoffAW", "HR__sAW", "HR__wAW"], default.regeneration),
            health: triple(["HPoffVW", "HP__sVW", "HP__wVW"], default.health),
            parry: triple(["Poff", "P__s", "P__w"], default.parry),
            parry_shield: triple(["PoffS", "P__sS", "P__wS"], default.parry_shield),
            resistances: [
                resistance(0, "Ph"),
                resistance(1, "Fe"),
                resistance(2, "Ma"),
                resistance(3, "Gi"),
            ],
            pace: triple(["RoffSP", "R_s_SP", "R_w_SP"], default.pace),
            fist: triple(["FKoffAW", "FK_s_AW", "FK_w_AW"], default.fist),
            fist_speed: triple(["FKoffSP", "FK_s_SP", "FK_w_SP"], default.fist_speed),
            ranged: triple(["FEKoffAW", "FEK_s_AW", "FEK_w_AW"], default.ranged),
            ranged_speed: triple(["FEKoffSP", "FEK_s_SP", "FEK_w_SP"], default.ranged_speed),
            traps: triple(["BAoff", "BA__s", "BA__w"], default.traps),
        }
    }
}

/// The balance's triples of the skills' curves that the statistics window lists (`0x566070`'s
/// text mode, docs/re/character.md, "The skills' effects"), each by its three keys, with the
/// original's values where the balance lacks them.
const EFFECT_TRIPLES: [([&str; 3], [f32; 3]); 39] = [
    (["WKoff", "WK_s", "WK_w"], [12.0, 50.0, 200.0]),
    (["MKoff", "MK_s", "MK_w"], [12.0, 50.0, 200.0]),
    (["STKoffAW", "STK_s_AW", "STK_w_AW"], [9.0, 50.0, 150.0]),
    (["STKoffSP", "STK_s_SP", "STK_w_SP"], [6.0, 50.0, 100.0]),
    (["SKoffAW", "SK_s_AW", "SK_w_AW"], [9.0, 50.0, 150.0]),
    (["SKoffSP", "SK_s_SP", "SK_w_SP"], [6.0, 50.0, 100.0]),
    (["FKoffAW", "FK_s_AW", "FK_w_AW"], [12.0, 50.0, 200.0]),
    (["FKoffSP", "FK_s_SP", "FK_w_SP"], [6.0, 50.0, 100.0]),
    (["AKoffAW", "AK_s_AW", "AK_w_AW"], [9.0, 50.0, 150.0]),
    (["AKoffSP", "AK_s_SP", "AK_w_SP"], [6.0, 50.0, 100.0]),
    (["BKoffAW", "BK_s_AW", "BK_w_AW"], [12.0, 50.0, 200.0]),
    (["BKoffSP", "BK_s_SP", "BK_w_SP"], [6.0, 50.0, 100.0]),
    (["FEKoffAW", "FEK_s_AW", "FEK_w_AW"], [9.0, 50.0, 150.0]),
    (["FEKoffSP", "FEK_s_SP", "FEK_w_SP"], [6.0, 50.0, 100.0]),
    (["KKoffAW", "KK_s_AW", "KK_w_AW"], [9.0, 50.0, 150.0]),
    (["KKoffSP", "KK_s_SP", "KK_w_SP"], [6.0, 50.0, 100.0]),
    (["WoffAW", "W__sAW", "W__wAW"], [7.0, 50.0, 125.0]),
    (["WoffVW", "W__sVW", "W__wVW"], [13.0, 50.0, 225.0]),
    (["Poff", "P__s", "P__w"], [15.0, 50.0, 250.0]),
    (["PoffS", "P__sS", "P__wS"], [25.0, 50.0, 375.0]),
    (["HRoffAW", "HR__sAW", "HR__wAW"], [6.0, 50.0, 150.0]),
    (["HPoffVW", "HP__sVW", "HP__wVW"], [4.0, 50.0, 130.0]),
    (["RoffPh", "R__sPh", "R__wPh"], [12.0, 50.0, 250.0]),
    (["RoffFe", "R__sFe", "R__wFe"], [12.0, 50.0, 200.0]),
    (["RoffMa", "R__sMa", "R__wMa"], [12.0, 50.0, 200.0]),
    (["RoffGi", "R__sGi", "R__wGi"], [12.0, 50.0, 200.0]),
    (["RoffSP", "R_s_SP", "R_w_SP"], [1.0, 50.0, 10.0]),
    (["Medoff", "Med__s", "Med__w"], [12.0, 50.0, 300.0]),
    (["HMoff", "HM__s", "HM__w"], [6.0, 50.0, 100.0]),
    (["FMoff", "FM__s", "FM__w"], [6.0, 50.0, 100.0]),
    (["WMoff", "WM__s", "WM__w"], [6.0, 50.0, 100.0]),
    (["EMoff", "EM__s", "EM__w"], [6.0, 50.0, 100.0]),
    (["LMoff", "LM__s", "LM__w"], [6.0, 50.0, 100.0]),
    (["MMoff", "MM__s", "MM__w"], [6.0, 50.0, 100.0]),
    (["KOoff", "KO__s", "KO__w"], [12.0, 50.0, 300.0]),
    (["BAoff", "BA__s", "BA__w"], [6.0, 50.0, 100.0]),
    (["BLoff", "BL__s", "BL__w"], [6.0, 50.0, 100.0]),
    (["WToff", "WT__s", "WT__w"], [6.0, 50.0, 100.0]),
    (["HOMoff", "HOM__s", "HOM__w"], [6.0, 50.0, 100.0]),
];

/// The values of the skills' effects' lines: each of [`EFFECT_TRIPLES`] in its order, the riding's
/// integer triple (`ReitenSkOff`, `ReitenSKLev`, `ReitenSKMW`) and the horse's time
/// (`HorseOverrideTime`).
#[derive(Clone, Debug, PartialEq)]
struct EffectCurves {
    triples: Vec<[f32; 3]>,
    riding: [f32; 3],
    horse_time: f32,
}

impl Default for EffectCurves {
    /// The original's values.
    fn default() -> Self {
        Self {
            triples: EFFECT_TRIPLES.iter().map(|&(_, values)| values).collect(),
            riding: [67.0, 30.0, 100.0],
            horse_time: 10.0,
        }
    }
}

impl EffectCurves {
    /// The values of `balance`, the original's where it lacks them.
    fn of(balance: &Balance) -> Self {
        let default = Self::default();
        let int = |name: &str, or: f32| {
            balance
                .i32(name)
                .and_then(|value| i16::try_from(value).ok())
                .map_or(or, f32::from)
        };
        Self {
            triples: EFFECT_TRIPLES
                .iter()
                .map(|&(names, or)| {
                    let mut values = or;
                    for (value, name) in values.iter_mut().zip(names) {
                        *value = balance.f32(name).unwrap_or(*value);
                    }
                    values
                })
                .collect(),
            riding: [
                int("ReitenSkOff", default.riding[0]),
                int("ReitenSKLev", default.riding[1]),
                int("ReitenSKMW", default.riding[2]),
            ],
            horse_time: balance
                .f32("HorseOverrideTime")
                .unwrap_or(default.horse_time),
        }
    }

    /// The triple whose first key is `first`.
    fn triple(&self, first: &str) -> [f32; 3] {
        EFFECT_TRIPLES
            .iter()
            .position(|(names, _)| names[0] == first)
            .and_then(|at| self.triples.get(at))
            .copied()
            .unwrap_or_default()
    }
}

/// A line of a skill's effects in the statistics window (`0x566070`'s text mode): its texts by
/// their names, the game's text of a number or a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectLine {
    /// A text alone.
    Text(String),
    /// Texts joined by spaces and a value after a space: `%s %+d%%`, `%s %s %+d%%`, `%s %d%%`.
    Value(Vec<String>, String),
    /// A text, a colon, a space and a value: `%s: %d`, `%s: %.1fs`, `%s: %d%%`.
    Colon(String, String),
}

/// The lines of the skill `skill`'s effects at level `level` of a hero of level `hero_level`, a
/// shield in its hands where `shield` (`0x566070`'s text mode, docs/re/character.md, "The skills'
/// effects"): each value a curve of the balance at the level, truncated; none at level 0 nor of
/// the skill 30.
pub fn skill_effects(
    skill: u8,
    level: u32,
    hero_level: u32,
    shield: bool,
    rules: &Rules,
) -> Vec<EffectLine> {
    if level == 0 {
        return Vec::new();
    }
    let effects = &rules.effects;
    let at = |first: &str| ftol(curve(effects.triple(first), level));
    let text = |name: &str| name.to_owned();
    let signed = |names: &[&str], value: i64| {
        EffectLine::Value(
            names.iter().map(|&n| text(n)).collect(),
            format!("{value:+}%"),
        )
    };
    let pair = |attack: &str, speed: &str| {
        vec![signed(&["1074"], at(attack)), signed(&["1100"], at(speed))]
    };
    let kinds = |first: &str, value: i64| {
        ["1078", "1080", "1079", "1081"]
            .iter()
            .map(|&kind| signed(&[first, kind], value))
            .collect::<Vec<_>>()
    };
    let weapon = |key: &str, attack: &str, speed: &str| {
        let mut lines = vec![EffectLine::Text(text(key))];
        lines.extend(pair(attack, speed));
        lines
    };
    // The arts' skills (`0x565DC0`): the per cent their arts' times shorten by, and with the flag
    // 1 the bow's speed's curve (`FEK…SP`) after it.
    let arts = |first: &str, name: String, speed: bool| {
        let mut lines = vec![EffectLine::Value(
            vec![text("1107"), name],
            format!("{:+}%", at(first)),
        )];
        if speed {
            lines.push(signed(&["1100"], at("FEKoffSP")));
        }
        lines
    };
    let own_name = (9399 + u32::from(skill)).to_string();
    let l = to_f32(level);
    let h = to_f32(hero_level);
    match skill {
        1 => arts("HMoff", own_name, true),
        2 => kinds("1174", at("WKoff")),
        3 => pair("STKoffAW", "STKoffSP"),
        4 => pair("SKoffAW", "SKoffSP"),
        5 => weapon("EWT_AXT", "AKoffAW", "AKoffSP"),
        6 => weapon("EWT_2Waffen", "BKoffAW", "BKoffSP"),
        7 => weapon("EWT_FERNKAMPF", "FEKoffAW", "FEKoffSP"),
        8 => vec![
            signed(&["1074"], at("WoffAW")),
            signed(&["1075"], at("WoffVW")),
        ],
        9 => {
            let first = if shield { "PoffS" } else { "Poff" };
            vec![EffectLine::Value(
                vec![text("1075")],
                format!("{}%", at(first)),
            )]
        }
        10 => vec![
            signed(&["1073"], at("HPoffVW")),
            signed(&["1093"], at("HRoffAW")),
        ],
        11 => vec![
            signed(&["INVENTAR_RES_PHYSICAL"], at("RoffPh")),
            signed(&["INVENTAR_RES_FIRE"], at("RoffFe")),
            signed(&["INVENTAR_RES_MAGIC"], at("RoffMa")),
            signed(&["INVENTAR_RES_POISON"], at("RoffGi")),
            signed(&["1098"], at("RoffSP")),
        ],
        12 => vec![signed(&["1094"], at("Medoff"))],
        13 => weapon("EWT_KLINGENWAFFE", "KKoffAW", "KKoffSP"),
        // The magic lore's per cent goes through a hundredth of a hundred times it.
        14 => {
            let v = curve(effects.triple("MKoff"), level);
            kinds("1080", ftol(v * 100.0 * 0.01))
        }
        15 => arts("FMoff", own_name, true),
        16 => arts("WMoff", own_name, true),
        17 => arts("EMoff", own_name, true),
        18 => arts("LMoff", own_name, true),
        19 => arts("MMoff", own_name, true),
        20 | 27 | 31 => arts("KOoff", own_name, false),
        21 => vec![EffectLine::Text(text("UI_SKILL_MERCHANT"))],
        22 => {
            // The riding (`0x552790`, `0x552EF0`): its curve of 1, 100 and 50 at its level.
            let r = curve([1.0, 100.0, 50.0], level);
            let cap = 1.25 * h + 0.5;
            let effective = if l + h > cap {
                ftol(cap)
            } else {
                i64::from(level) + i64::from(hero_level)
            };
            let damage = ftol(100.0 * (1.0 + 0.01 * r).powf(1.5) + 0.5);
            let time = (1.0 + 0.01 * r) * effects.horse_time;
            let share = ftol(curve(effects.riding, level) + 0.5);
            vec![
                EffectLine::Colon(text("UI_EFFECTIVE_UEBERREITEN"), effective.to_string()),
                EffectLine::Colon(text("UI_SCHADEN_UEBERREITEN"), format!("{damage:+}%")),
                EffectLine::Colon(text("UI_DAUER_UEBERREITEN"), format!("{time:.1}s")),
                EffectLine::Colon(text("1166"), format!("{share}%")),
            ]
        }
        23 => {
            let share = |of: f32| to_f32_i64(ftol(100.0 * 1.1 * l / of)) * 0.01;
            let (low, high) = (share(h + 1.0), share(h / 3.0 + 1.0));
            vec![EffectLine::Colon(
                text("UI_TT_ENTWAFFNEN"),
                format!("{low:.2}% - {high:.2}%"),
            )]
        }
        24 => pair("FKoffAW", "FKoffSP"),
        25 => arts("KOoff", "1147".to_owned(), false),
        26 => arts("BAoff", own_name, true),
        28 => arts("BLoff", own_name, true),
        29 => arts("WToff", own_name, true),
        32 => arts("HOMoff", own_name, false),
        33 => {
            let y = (0.025 * l + 1.5).min(5.0);
            vec![
                EffectLine::Text(text("UI_TOOLTIP_SCHMIEDEN")),
                EffectLine::Colon(
                    text("UI_TOOLTIP_SCHMIEDEN_ITEM"),
                    ftol(0.25 * l + h).to_string(),
                ),
                EffectLine::Colon(
                    text("UI_TOOLTIP_SCHMIEDEN_NEXT"),
                    (40 * ftol(y) - 20).to_string(),
                ),
                // The share of the smith's price that the Dwarf asks, from the price's own
                // factor, where the original prints that factor as a per cent, 1.27 % for 127 %
                // (docs/decisions/interface.md, "Smithing's cost as a share of the price").
                EffectLine::Colon(
                    text("UI_TOOLTIP_SCHMIEDEN_COST"),
                    format!("{:5.2}%", 100.0 * crate::smith::dwarf_price_factor(level)),
                ),
            ]
        }
        _ => Vec::new(),
    }
}

/// A float truncated toward zero, as the client's `__ftol` stores a skill's per cent.
fn ftol(value: f32) -> i64 {
    truncated(f64::from(value))
}

/// A small whole number as a float.
fn to_f32_i64(value: i64) -> f32 {
    i16::try_from(value).map_or(0.0, f32::from)
}

/// A creature's attack `A`, defence `D`, each kind's least and most damage and resistance, with
/// the balance's factors, the per cent of each kind's damage that it takes off, and its attack
/// speed in per cent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Combat {
    pub attack: f32,
    pub defence: f32,
    pub damage: [[f32; 2]; KINDS],
    pub resistance: [f32; KINDS],
    pub damping: [u8; KINDS],
    pub speed: f32,
    /// Its pace, the stats' word `+0x40` ([`pace`]), whose hundredth scales its walk and run
    /// speeds and the rate of their clips ([`Self::pace_factor`]).
    pub pace: f32,
    /// Each kind's damage multiplier (the stats' floats `+0x96`), by which the recomputation
    /// scales its damage's ends and an art or an object of it scales the damages of its record
    /// (`0x4D2310`; docs/re/arts.md, "The Seraphim's bolts"), with the second multipliers
    /// (`+0xA6`: the attributes' part, the weapon lore's and the items' bonuses of the
    /// condition's bit 14, #1712); those of the bit 13 are the spells' alone ([`Self::spells`]).
    pub multipliers: [f32; KINDS],
    /// Each kind's factor of its resistance (the stats' floats `+0xD6`), by which the
    /// recomputation scales the resistance's own value (`+0x66`): 1, the items' bonuses 805 to
    /// 808 of the condition's bit 15 (#1712), the resistance skill's curves over 100 and the
    /// attributes' part; the statistics window's bonus of the resistances (`0x564250`) compares
    /// them.
    pub resistance_factors: [f32; KINDS],
    /// Each kind's multiplier of its spells' damages, the stats' `+0x96` plus `+0xB6` (docs/re/
    /// fight.md, "An NPC's attack, defence and damage"): 1, the items' bonuses of no condition's
    /// bit and of the bit 13 and the effects, the attributes' magic part and the magic lore's
    /// (skill 14) curve over 100 for every kind, and the sets' bonuses to the two arrays (#1727);
    /// not the weapon lore's.
    pub spells: [f32; KINDS],
    /// Its casts' speed in per cent, the stats' word `+0x3E`, which times 0.01 is the rate of
    /// its spells' clips (`0x51E110`): [`CAST_SPEED`], quickened by the effect 28 and slowed by
    /// the effect 30 and the Vampiress's night form as the attack speed is.
    pub cast: f32,
    /// Its attributes `a0` to `a5` with its items' bonuses (the stats' words `+0x10`…), by which
    /// some arts' values grow ([`Rules::glance_factor`]).
    pub attributes: [f32; 6],
    /// `A`'s multiplier and `D`'s (the stats' floats `+0xE6`, `+0xEA`), by which [`Self::attack`]
    /// and [`Self::defence`] were multiplied, which a strike's slots against a class raise
    /// ([`AgainstClass`], #3417).
    pub attack_factor: f32,
    pub defence_factor: f32,
}

impl Combat {
    /// These values as the attacker's record against its struck one takes the slots `add` of its
    /// items against that one's class ([`against_class`], `0x56B965`, #3417) and the purple
    /// potions' part ([`AgainstClass::with_potions`], #3483): each kind's ends raised before its
    /// damage multipliers and by its raised multipliers, `A` by its raised multiplier, truncated
    /// as the record truncates it; none raised below 0.
    pub fn striking_with(mut self, add: &AgainstClass) -> Self {
        if *add == AgainstClass::default() {
            return self;
        }
        let lowered = add.lowered.unwrap_or(1.0);
        for kind in 0..KINDS {
            let times = self.multipliers[kind];
            let raised = (times + add.multipliers[kind]).max(0.0) * lowered;
            for end in &mut self.damage[kind] {
                let own = if times > 0.0 { *end / times } else { 0.0 };
                *end = ((own + add.ends[kind]).max(0.0)) * raised;
            }
        }
        if self.attack_factor > 0.0 {
            let own = f64::from(self.attack) / f64::from(self.attack_factor);
            let times = f64::from((self.attack_factor + add.attack_factor).max(0.0));
            self.attack = to_f32(whole_f64(own * times));
        }
        self
    }

    /// These values as the struck one's record against its attacker takes the slots `add` of its
    /// items against that one's class ([`against_class`], `0x56B6CC`, #3417) and the purple
    /// potions' part ([`AgainstClass::with_potions`], #3483): each kind's resistance raised
    /// before its factor and by its raised factor, `D` by its raised multiplier, truncated; none
    /// raised below 0.
    pub fn struck_with(mut self, add: &AgainstClass) -> Self {
        if *add == AgainstClass::default() {
            return self;
        }
        let lowered = add.lowered.unwrap_or(1.0);
        for kind in 0..KINDS {
            let factor = self.resistance_factors[kind];
            let own = if factor > 0.0 {
                self.resistance[kind] / factor
            } else {
                0.0
            };
            self.resistance[kind] = (own + add.resistance[kind]).max(0.0)
                * (factor + add.resistance_factors[kind]).max(0.0)
                * lowered;
        }
        if self.defence_factor > 0.0 {
            let own = f64::from(self.defence) / f64::from(self.defence_factor);
            let times = f64::from((self.defence_factor + add.defence_factor).max(0.0));
            self.defence = to_f32(whole_f64(own * times));
        }
        self
    }

    /// The speed of its attack's clip (`0x4E4CF0`): its attack speed over 100, which the caller
    /// takes times the chain of an archer's shots (`+0x210`, 1 for any other strike).
    pub fn clip_speed(&self) -> f32 {
        self.speed / 100.0
    }

    /// The factor of its walk and run speeds and of their clips' rate (`0x585070` read by
    /// `0x4F75F0`): its pace over 100 times its float `+0x2C9`, 1.0 (docs/re/movement.md, "The
    /// speed"; #599).
    pub fn pace_factor(&self) -> f32 {
        self.pace / 100.0
    }
}

/// The effect whose value is an NPC's time's factor (`0x537160`, its float `+0x2C9`), which the
/// remover sets back to 1.0 (`0x586D80`).
pub const TIME: u32 = 15;

/// An NPC's time's factor by its effects `effects` (`0x537160`): the value of the last effect 15
/// that holds, 0 made 1e-4 so that 0 all but freezes it, else 1.0; its walk and run and their
/// clips go at its pace times it (`Combat::pace_factor`).
pub fn time_factor(effects: &[Effect]) -> f32 {
    effects
        .iter()
        .rev()
        .find(|effect| effect.id == TIME)
        .map_or(1.0, |effect| effect.value.max(1e-4))
}

/// The attack speed of a creature of type `id` before its items, skills and effects, which the
/// recomputation of its stats starts from (`0x5796A0`, `0x584FE0`): 140 for every type but the
/// 5th's (the Wood Elf's), 100.
pub fn attack_speed(id: u32) -> f32 {
    if id == 5 { 100.0 } else { 140.0 }
}

/// The casts' speed `+0x3E` of a creature of type `id` before its items, skills and effects, which
/// the recomputation of its stats starts from beside its attack speed and pace (`0x5796A0`, at
/// `0x579A61`): [`CAST_SPEED`], 120, for every type but the 5th's (the Wood Elf's), 100 (seen
/// 2026-12-03 for #4092).
pub fn cast_speed(id: u32) -> f32 {
    if id == 5 { 100.0 } else { CAST_SPEED }
}

/// Whether an item of the category `category` (`items.pak +0x2E`) above its holder's level and
/// armour lore lowers its pace (`0x579F7B`, its table `0x57D560`): the armour and the shields,
/// not the Dwarf's cannons (33), which the switch leaves to its default (#2520).
pub fn slows(category: u8) -> bool {
    matches!(category, 6 | 13 | 17..=19 | 21..=25)
}

/// The pace of a creature of type `id` before its items and skills, the word `+0x40` that the
/// recomputation of its stats starts from (`0x5796A0`, at `0x579A61`): 130 for every type but the
/// 5th's (the Wood Elf's), 120. A horse's comes from a table by its saddle (`0x4462B0`), not
/// from here: [`crate::horses::Row::pace`] is the pace of its class's row of the horse data; and
/// the hostile creatures' on the difficulties 3 and 4 are 160 and 190 ([`Hardened`]).
pub fn pace(id: u32) -> f32 {
    if id == 5 { 120.0 } else { 130.0 }
}

/// An effect on a creature (docs/re/arts.md, "The effects"): an entry of its stats' list from
/// `+0x11A` to `+0x11E`, 32 bytes, that `0x582D50` adds: the effect's id (`+0x00`), a whole value
/// (`+0x04`), a value as a float (`+0x14`), the art that keys it (`+0x1C`), and the level its
/// adder's eighth argument puts first in the entry's list at `+0x08` (the arrowproof's, which
/// the deflection reads, `0x561090`; 0 for none).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Effect {
    pub id: u32,
    pub whole: i32,
    pub value: f32,
    pub art: u32,
    pub level: u16,
}

impl Effect {
    /// An effect of `id` and `value`, of no whole value and no art.
    pub fn new(id: u32, value: f32) -> Self {
        Self {
            id,
            whole: 0,
            value,
            art: 0,
            level: 0,
        }
    }
}

/// The part of a kind's damage that the effect 53 `turns` turns into another's (`0x57CA45`):
/// `1 − value^whole`, the value held between 0 and 1, stored as a float.
pub fn turned(turns: &Effect) -> f32 {
    let value = f64::from(turns.value.clamp(0.0, 1.0));
    stored(1.0 - value.powi(turns.whole))
}

/// Turns a part of one kind's least and most damage into another's by the effect 53 `turns`
/// (`0x5796A0` at `0x57CA45`): each part `part · end + 0.5` truncated, `part` [`turned`], taken
/// from the one kind and added to the other.
fn turn_damage(damage: &mut [[f32; 2]; KINDS], turns: &Effect) {
    let from = usize::from(turns.level & 0xF);
    let to = usize::from((turns.level >> 8) & 0xF);
    if from >= KINDS || to >= KINDS {
        return;
    }
    let part = f64::from(turned(turns));
    let moved = damage[from].map(|end| to_f32(whole_f64(part * f64::from(end) + 0.5)));
    for (end, moved) in moved.into_iter().enumerate() {
        damage[from][end] -= moved;
        damage[to][end] += moved;
    }
}

/// The kind whose weapon's second damage multiplier (`+0xA6` to `+0xB2`) a form of the Daemon
/// raises while it holds, and by how much, where `effect` is its effect 53 (`0x5796A0`, from
/// `0x57B57F` to `0x57B684`, before the effects' loop): `DaemonDamageBonus` times the float 0.01
/// times the form's level `L`, its whole value, that is `0.02·L`; the fire's for the fire form
/// 1098, the poison's for the poison form 1099 and the magic's for the energy form 1100, the kind
/// that each turns his damage into (docs/re/arts.md, "The Daemon's", "The forms' rise"), where the
/// original's fire form raises the poison's (`0x57B5C8`; docs/decisions/arts.md, "Daemon's fire
/// form raises the fire multiplier").
pub fn form_rise(effect: &Effect, rules: &Rules) -> Option<(usize, f64)> {
    if effect.id != effects::TURNS {
        return None;
    }
    let kind = match effect.art {
        1098 => 1,
        1099 => 3,
        1100 => 2,
        _ => return None,
    };
    Some((
        kind,
        f64::from(rules.daemon_damage) * f64::from(0.01_f32) * f64::from(effect.whole),
    ))
}

pub(crate) mod magic;

/// The effects' ids that the recomputation follows (`0x5796A0`, its loop over the list after the
/// items and the record's bonuses, before the skills).
pub mod effects {
    /// `A`'s multiplier (`+0xE6`) and `D`'s (`+0xEA`), plus the value.
    pub const ATTACK: u32 = 1;
    pub const DEFENCE: u32 = 2;
    /// The four kinds' damage multipliers (`+0x96` to `+0xA2`), plus the value, from the
    /// physical; or the kind of the whole value, 0 to 3.
    pub const DAMAGE: u32 = 3;
    pub const DAMAGE_OF: u32 = 33;
    /// The value that the adder gives an effect [`DAMAGE_OF`] added of none, the statues'
    /// power-ups (`0x5842D5`), which also heals its bearer whole and readies its arts.
    pub const DAMAGE_OF_GIVEN: f32 = 0.5;
    /// The four kinds' resistances (`+0x66` to `+0x72`), plus the value, from the physical.
    pub const RESISTANCE: u32 = 7;
    /// Both regeneration speeds of the arts, the spells' (`+0xEE`) and the weapon arts' (`+0xF2`).
    pub const ARTS_SPEED: u32 = 11;
    /// The regeneration value (`+0x138`), times 1 plus the value, truncated.
    pub const REGENERATION: u32 = 12;
    /// The attack speed (`+0x3C`) and the pace (`+0x40`) times the value, truncated, and `+0x3E`
    /// too for 28.
    pub const SPEEDS: u32 = 28;
    pub const QUICKENS: u32 = 52;
    /// The whole value taken from the attack speed, the pace and `+0x3E`.
    pub const SLOWS: u32 = 30;
    /// `D`'s multiplier times 100 over the value, a value above `f32::EPSILON`.
    pub const SHIELDS: u32 = 42;
    /// The fire damage's most and least (`+0x7A`, `+0x8A`), plus the whole value.
    pub const FIRE: u32 = 59;
    /// A part of one kind's damage turned into another's, the first of them alone (`0x5796A0` at
    /// `0x57CA45`, after the loop): the kinds the low nibble of its level and that of its second
    /// byte (`0x582D50`'s eighth argument), the part `1 − value^whole`, its value held from 0 to 1
    /// as it is added (`0x582D50`); the Daemon's forms' auras (docs/re/arts.md, "The Daemon's").
    pub const TURNS: u32 = 53;
    /// The butterflies' effect (`+0x2B8` bit `0x20`), which a `SetNPCState`'s `0x8C`, the potions
    /// 6081 and 6094 and their kin give for 10 s, its art a number that their object 874 lasts
    /// 150 ms for each unit of (`0x582D50` at `0x58437C`; docs/re/arts.md, "The effects"). It
    /// changes none of the fight's values here.
    pub const KNOCKOUT: u32 = 31;
    /// How long the effect [`KNOCKOUT`] holds as a `SetNPCState`'s `0x8C` and the potions give it.
    pub const KNOCKOUT_SECONDS: f32 = 10.0;
}

/// The least multiplier of `D` that the effect 2 leaves (the float `0x3C23D70A`).
const LEAST_DEFENCE_TIMES: f32 = 0.01;

/// A whole number of the stats (the speeds `+0x3C`, `+0x40`, the regeneration value `+0x138`)
/// times `by`, as the x87 unit multiplies them, truncated as `_ftol` does (`0x5796A0`, the effects
/// 12, 28 and 52).
#[expect(
    clippy::cast_possible_truncation,
    reason = "a speed or a regeneration value, far below the integers' range"
)]
fn quickened(whole: f32, by: f64) -> f32 {
    (f64::from(whole) * by).trunc() as f32
}

/// The attack, defence, damage and resistances of a creature of `base` and level `level` that
/// holds `holds`, armed when it holds a weapon (the recomputation `0x5796A0` and the attack
/// record `0x568D70`; docs/re/fight.md, "An NPC's attack, defence and damage"):
/// - the attributes `a_i = b_i + b_i(L − 1)/10`, truncated toward 0 ([`grown_by`]), and the level's factor
///   `F = (156 − BalStatOff)·L/156 + BalStatOff + 9`;
/// - `A = (a0 + a2)/2`, `D = 0.2·a0 + 0.8·a2`;
/// - unarmed, the bonuses of the kinds 1 to 7 (`x` per cent of an attribute or of the level) to a
///   kind's most (`x`) and least (`x/2 + 1`); armed or not, the bonuses to a kind's resistance;
///   a physical most of 0 takes the most `0.15(2a0 + a2) + L/2` and the least
///   `0.175(a0 + a2) + L/2`;
/// - each kind's damage times `1 +` its part of the base attributes times `F` over `BalChar*D`;
/// - the resistances of the attributes over `BalanceRes*`, times `1 + F·b1/10` over `BalChar*R`.
///
/// - the skills `skills` (`0x566070`): 2 raises every damage multiplier, 8 the attack's and the
///   defence's, 9 the defence's (more with a shield), 11 each resistance's, by its curve's per
///   cent, and 24, the fist fight, unarmed, the attack's by its curve's per cent and the attack
///   speed by its other curve, taken whole (#588); an attack or a defence whose multiplier is not
///   1 is truncated.
/// - `A` and `D`, their multipliers and their products as the world's x87 unit computes them, at
///   53 bits (#589, #593): each part of `A` and `D` times the float 0.01, the items' first, and
///   each per cent of a multiplier (the items' bonuses, then the skills in their slots' order)
///   times it, added and stored as a float in turn; the product of `A` or `D` and its multiplier
///   truncated as it is, not stored as a float first.
///
/// The items of `holds` add their own damage, resistances, `A` and `D` and their bonus slots
/// (#490), and its sets their bonuses (#1727); no combat arts, and no bonuses of other kinds. An
/// armed creature whose items give no physical damage takes the default one above. Without
/// effects ([`combat_with`]).
pub fn combat(
    base: &Base,
    level: u32,
    holds: Holds,
    skills: &[(u8, u32)],
    rules: &Rules,
) -> Combat {
    combat_with(base, level, holds, skills, &[], rules)
}

/// [`combat`] with the creature's effects `effects` (#651), which the recomputation adds after
/// the items and before the skills, each in its turn by its id ([`effects`]): to `A`'s and `D`'s
/// multipliers, `D`'s held at 0.01 at least, and `D`'s times 100 over a value; to the kinds'
/// damage multipliers and to their resistances; the attack speed and the pace times a value or
/// less a whole one, truncated; the fire damage's ends. The effect 40, by the art 1015's level,
/// is left out.
pub fn combat_with(
    base: &Base,
    level: u32,
    holds: Holds,
    skills: &[(u8, u32)],
    effects: &[Effect],
    rules: &Rules,
) -> Combat {
    let armed = holds.weapon;
    let mut attributes = base.attributes.map(u32::from);
    attributes[3] = base.hardened.attribute(attributes[3]);
    let b = attributes.map(to_f32);
    // The hero's spent points add to its attributes and its multipliers (`e_i`, #1522).
    let e = base.extras.map(|e| to_f32(u32::from(e)));
    let grown: [u32; 6] =
        std::array::from_fn(|i| grown_by(attributes[i], level) + u32::from(base.extras[i]));
    let a = grown.map(to_f32);
    let l = to_f32(level);
    let off = rules.stat_offset;
    let f = (156.0 - off) * l / 156.0 + off + 9.0;
    let mut damage = [[0.0_f32; 2]; KINDS];
    let mut resistance = [0.0_f32; KINDS];
    for i in 0..6 {
        let [kind, target] = base.bonus[i];
        // A bonus of a class holds only against an opponent of that class; none has one.
        if base.bonus_class[i] != 0 {
            continue;
        }
        let source = match kind {
            1 => a[0],
            2 => a[1],
            3 => a[3],
            4 => a[4],
            5 => a[2],
            6 => a[5],
            7 => l,
            _ => continue,
        };
        let x = f32::from(base.bonus_value[i]) * source / 100.0;
        match usize::from(target) {
            t @ 1..=4 if !armed => {
                damage[t - 1][1] += x;
                damage[t - 1][0] += x / 2.0 + 1.0;
            }
            t @ 5..=8 => resistance[t - 5] += x,
            _ => {}
        }
    }
    // The items' own damage, resistances, `A` and `D`, and their bonus slots (`0x5796A0`, #490):
    // 801 to 804 a kind's damage (with the condition's bit 15, its resistance), 805 to 808 a
    // hundredth to one of its multipliers or its resistance's factor, 809 and 810 to those of `A`
    // and `D`, 848 to both, 811 the attack speed, 812 the pace, 815 to 820 the attributes, by the
    // attributes before them; the loop passes the other effects by.
    // `A` and `D` and their multipliers as the recomputation stores them (`+0x5A`, `+0x5E`, `+0xE6`,
    // `+0xEA`): each item's `A` and `D` times the row's 100 per cent, then its bonuses.
    let (mut attack, mut defence) = (0.0_f32, 0.0_f32);
    let (mut attack_times, mut defence_times) = (1.0_f32, 1.0_f32);
    let mut item_multipliers = [0.0_f32; KINDS];
    // The bonuses that only the spells' damages take, of the condition's bit 13 (`+0xB6`,
    // `0x57A6E0`), after those of the bits 15 and 14; those of the bit 14, which the weapon's
    // second multipliers take (`+0xA6`, `0x57A6BD`); and those of the bit 15, which the
    // resistances' factors take (`+0xD6`, `0x57A69A`).
    let mut spell_items = [0.0_f32; KINDS];
    let mut weapon_items = [0.0_f32; KINDS];
    let mut resistance_items = [0.0_f32; KINDS];
    let mut speed_bonus = 0.0;
    let (start_speed, mut pace) = base
        .hardened
        .speeds()
        .unwrap_or((attack_speed(base.id), pace(base.id)));
    let mut attribute_bonuses = [0.0_f32; 6];
    for item in &holds.items {
        for (ends, item) in damage.iter_mut().zip(item.damage) {
            ends[0] += item[0];
            ends[1] += item[1];
        }
        for (value, item) in resistance.iter_mut().zip(item.resistance) {
            *value += item;
        }
        attack = raised(attack, item.attack * ATTACK[2]);
        defence = raised(defence, item.defence * DEFENCE[2]);
        for bonus in item.bonuses.iter().filter(|bonus| bonus.holds(base.id)) {
            let value = bonus.value(grown);
            let kind = |first: u32| usize::try_from((bonus.effect & 0xFFFF) - first).ok();
            match bonus.effect & 0xFFFF {
                801..=804 if bonus.condition & 0x8000 != 0 => {
                    if let Some(kind) = kind(801) {
                        resistance[kind] += value;
                    }
                }
                801..=804 => {
                    if let Some(kind) = kind(801) {
                        damage[kind][0] += value;
                        damage[kind][1] += value;
                    }
                }
                // A hundredth to the array of the first of the condition's bits 15, 14 and 13
                // that it holds, else to the first multipliers (`0x57A683`).
                805..=808 => {
                    let to = match bonus.condition {
                        c if c & 0x8000 != 0 => &mut resistance_items,
                        c if c & 0x4000 != 0 => &mut weapon_items,
                        c if c & 0x2000 != 0 => &mut spell_items,
                        _ => &mut item_multipliers,
                    };
                    if let Some(times) = kind(805).and_then(|kind| to.get_mut(kind)) {
                        *times += value / 100.0;
                    }
                }
                809 => attack_times = raised(attack_times, value),
                810 => defence_times = raised(defence_times, value),
                // Both multipliers, a hundredth of the value each (`0x57AB3C`).
                AGILITY => {
                    attack_times = raised(attack_times, value);
                    defence_times = raised(defence_times, value);
                }
                811 => speed_bonus += value,
                // The pace, added and truncated (`0x57A8C6`).
                812 => pace = (pace + value).trunc(),
                effect if let Some(attribute) = attribute_of(effect) => {
                    attribute_bonuses[attribute] += value.trunc();
                }
                _ => {}
            }
        }
    }
    // The dominance bonus of a player's items (`0x5711F0`, #2931), then the sets' bonuses
    // (`0x571710`, after the items' loop, #1727): their attributes, the three arrays of
    // multipliers, the resistances and their factors, the attack speed, `A`'s and `D`'s
    // multipliers and the pace's factor.
    let sets = &holds.sets;
    for (bonus, set) in attribute_bonuses.iter_mut().zip(sets.attributes) {
        *bonus += set;
    }
    for k in 0..KINDS {
        item_multipliers[k] += sets.damage[k];
        weapon_items[k] += sets.weapon[k];
        spell_items[k] += sets.spells[k];
        if sets.dominance[k] {
            resistance_items[k] += crate::set_bonuses::DOMINANCE;
        }
        resistance_items[k] += sets.resistance_factors[k];
        resistance[k] += sets.resistances[k];
    }
    speed_bonus += sets.attack_speed;
    attack_times += sets.attack_times;
    defence_times += sets.defence_times;
    if let Some(times) = sets.pace_times {
        pace = (pace * times).trunc();
    }
    // The items' attributes, held at 0 and above, and the attributes' resistances by them.
    let a: [f32; 6] = std::array::from_fn(|i| (a[i] + attribute_bonuses[i]).max(0.0));
    // The sets' specials, of the wearer's values (`0x575CA3`, `0x575F32`, `0x565D70`): the sets 33
    // to 38's damages and resistances of `a0` and `a1` in place of the items', set 24's part of
    // `a0` to the physical damage, set 46's resistance curves at a quarter of the level and set
    // 48's ranged curves at a third of it, with a ranged weapon in hand.
    for special in &sets.specials {
        match *special {
            Special::Festive => {
                for kind in 0..KINDS {
                    damage[kind] = [(a[0] / 2.0).trunc(), a[0]];
                    resistance[kind] = a[1];
                }
            }
            Special::StrengthPart(per_cent) => {
                let part = (a[0] * per_cent / 100.0).trunc();
                damage[0][0] += part;
                damage[0][1] += part;
            }
            Special::ResistanceCurves => {
                let (factors, raised) = resistance_curves(rules, level);
                for (factor, share) in resistance_items.iter_mut().zip(factors) {
                    *factor += share;
                }
                pace = (pace + raised).trunc();
            }
            Special::RangedCurves if holds.ranged => {
                let (share, speed) = ranged_curves(rules, level);
                attack_times += share;
                speed_bonus += speed;
            }
            Special::RangedCurves => {}
        }
    }
    for (value, of) in resistance.iter_mut().zip([
        (a[3] + a[1]) / rules.resistances[0],
        a[2] / rules.resistances[1],
        a[4] / rules.resistances[2],
        (a[5] + a[1]) / rules.resistances[3],
    ]) {
        *value += of;
    }
    // Unarmed, or with a weapon whose values are not made, the default.
    let made = holds.items.iter().any(|item| item.damage[0][1] > 0.0);
    if damage[0][1] == 0.0 && (!armed || !made) {
        damage[0][1] += 0.15 * (2.0 * a[0] + a[2]) + l / 2.0;
        damage[0][0] += 0.175 * (a[0] + a[2]) + l / 2.0;
    }
    // The Daemon's forms' rise of a second multiplier, before the effects' loop.
    for effect in effects {
        if let Some((kind, rise)) = form_rise(effect, rules) {
            weapon_items[kind] = stored(f64::from(weapon_items[kind]) + rise);
        }
    }
    // The effects (`0x5796A0`, #651), after the items, before the skills. The attack speed is a
    // whole number of the stats by then (`+0x3C`).
    let mut speed = start_speed + speed_bonus;
    let mut cast = cast_speed(base.id);
    let mut speeds_changed = false;
    for effect in effects {
        let kind = |first: u32| usize::try_from(effect.id.checked_sub(first)?).ok();
        match effect.id {
            effects::ATTACK => attack_times += effect.value,
            effects::DEFENCE => {
                defence_times += effect.value;
                if defence_times < LEAST_DEFENCE_TIMES {
                    defence_times = LEAST_DEFENCE_TIMES;
                }
            }
            3..=6 => {
                if let Some(kind) = kind(effects::DAMAGE) {
                    item_multipliers[kind] += effect.value;
                }
            }
            effects::DAMAGE_OF => {
                if let Some(times) = usize::try_from(effect.whole)
                    .ok()
                    .and_then(|kind| item_multipliers.get_mut(kind))
                {
                    *times += effect.value;
                }
            }
            7..=10 => {
                if let Some(kind) = kind(effects::RESISTANCE) {
                    resistance[kind] += effect.value;
                }
            }
            effects::SPEEDS | effects::QUICKENS => {
                speed = quickened(speed.trunc(), f64::from(effect.value));
                pace = quickened(pace, f64::from(effect.value));
                if effect.id == effects::SPEEDS {
                    cast = quickened(cast, f64::from(effect.value));
                }
                speeds_changed = true;
            }
            effects::SLOWS => {
                let whole = effect.whole as f32;
                speed = speed.trunc() - whole;
                pace -= whole;
                cast -= whole;
                speeds_changed = true;
            }
            effects::SHIELDS if effect.value > f32::EPSILON => {
                defence_times = stored(100.0 / f64::from(effect.value) * f64::from(defence_times));
            }
            effects::FIRE => {
                let whole = effect.whole as f32;
                damage[1][0] += whole;
                damage[1][1] += whole;
            }
            _ => {}
        }
    }
    if !speeds_changed {
        speed = start_speed + speed_bonus;
    }
    // On a mount, `A`'s multiplier times the riding skill's curve at its level and one, plus a
    // half, in hundredths (`0x57C549` to `0x57C634`): 0.675 without the skill, 1.005 at 30.
    if holds.mounted {
        let riding = skills
            .iter()
            .find(|&&(skill, _)| skill == RIDING)
            .map_or(0, |&(_, at)| at.min(255));
        attack_times = stored(
            (per_cent(rules.riding, riding + 1) + 0.5) * f64::from(attack_times) * HUNDREDTH,
        );
    }
    if let Some(turns) = effects.iter().find(|effect| effect.id == effects::TURNS) {
        turn_damage(&mut damage, turns);
    }
    // The skills' parts of the multipliers.
    let curves = &rules.curves;
    let mut damage_skill = 0.0;
    let mut magic_lore = 0.0;
    let mut resistance_skill = [0.0; KINDS];
    let mut fist_speed = 0.0;
    for &(skill, at) in skills {
        match skill {
            2 => damage_skill += curve(curves.damage, at) / 100.0,
            // To every kind of the spells' multipliers (`0x566070` at `0x566479`).
            14 => magic_lore += curve(curves.magic, at) / 100.0,
            8 => {
                attack_times = raised(attack_times, curve(curves.attack, at));
                defence_times = raised(defence_times, curve(curves.defence, at));
            }
            9 => {
                let parry = if holds.shield {
                    curves.parry_shield
                } else {
                    curves.parry
                };
                defence_times = raised(defence_times, curve(parry, at));
            }
            11 => {
                for (value, triple) in resistance_skill.iter_mut().zip(curves.resistances) {
                    *value += curve(triple, at) / 100.0;
                }
                // And the pace by a fifth curve, truncated (`0x5681E1`).
                pace = (pace + curve(curves.pace, at)).trunc();
            }
            // Holding nothing (`0x546F80` of class 0).
            24 if !armed => {
                attack_times = raised(attack_times, curve(curves.fist, at));
                fist_speed += curve(curves.fist_speed, at);
            }
            _ => {}
        }
    }
    // The physical part by `b2` rather than `b0` with a ranged weapon (#492).
    let physical = if holds.ranged { b[2] } else { b[0] };
    let damage_parts = [physical, b[0] + b[2], b[4], b[1] + b[5]];
    // The spent points' parts, and with them the items' and the sets' attributes once each
    // (`g`): the carried Dwarf's multipliers lacked exactly his items' 2, 6, 8, 0, 0 and 2 over
    // the divisors, the physical damage's `g2` with his gun, the fire's `g0 + g2`, the magic's
    // `g4`, the poison's `g1 + g5` and every resistance's `g1` (**seen** 2026-11-09 beside the
    // original's `stats`, #2370; **hypothesis** for the way, which `0x57B2BF` to `0x57B3E8`,
    // reading the spent points and the base, do not take).
    let g = attribute_bonuses;
    let (spent, gained) = if holds.ranged {
        (e[2], g[2])
    } else {
        (e[0], g[0])
    };
    let spent_parts = [
        spent + gained,
        2.0 * (e[0] + e[2]) + g[0] + g[2],
        e[4] + g[4],
        2.0 * (e[1] + e[5]) + g[1] + g[5],
    ];
    let [dmg, res] = rules.balance;
    let multipliers: [f32; KINDS] = std::array::from_fn(|kind| {
        (1.0 + damage_skill
            + item_multipliers[kind]
            + weapon_items[kind]
            + (f * damage_parts[kind] / 10.0 + spent_parts[kind]) / rules.damage_divisors[kind])
            .max(0.0)
    });
    for (ends, factor) in damage.iter_mut().zip(multipliers) {
        *ends = ends.map(|end| end.max(0.0) * factor * dmg);
    }
    // The spells' `+0xB6`: their items' bonuses, then the attributes' magic part for every kind
    // (`0x57B3FE`), then the magic lore's; with `+0x96`, 1 and the other items' bonuses.
    let magic_part = (f * damage_parts[2] / 10.0 + spent_parts[2]) / rules.damage_divisors[2];
    let spells: [f32; KINDS] = std::array::from_fn(|kind| {
        ((1.0 + item_multipliers[kind]) + (spell_items[kind] + magic_part + magic_lore)).max(0.0)
    });
    let resistance_factors: [f32; KINDS] = std::array::from_fn(|kind| {
        (1.0 + resistance_items[kind]
            + resistance_skill[kind]
            + (f * b[1] / 10.0 + e[1] + g[1]) / rules.resistance_divisors[kind])
            .max(0.0)
    });
    for (value, factor) in resistance.iter_mut().zip(resistance_factors) {
        *value = value.max(0.0) * factor * res;
    }
    // The attributes' parts after the items' (`0x5796A0`), each held at 0 and above.
    let part =
        |[t0, t1]: [f32; 2]| f64::from(a[0]) * f64::from(t0) + f64::from(a[2]) * f64::from(t1);
    let attack = raised(attack, stored(part([ATTACK[0], ATTACK[1]]))).max(0.0);
    let defence = raised(defence, stored(part([DEFENCE[0], DEFENCE[1]]))).max(0.0);
    // The attack record (`0x568D70`) truncates the product of the two floats, exact at 53 bits.
    let multiplied = |value: f32, times: f32| {
        let times = times.max(0.0);
        if times == 1.0 {
            value
        } else {
            to_f32(whole_f64(f64::from(value) * f64::from(times)))
        }
    };
    // An item above its holder's level and skill lowers its speeds (`0x57C6BB`, `0x579FBF`,
    // `0x57CA0A`; #844): the highest level of its weapons the attack speed, the armour's least
    // factor its pace, each item's level its game's where it knows it (#3080).
    let level_of = |index: usize, item: &ItemValues| match holds.levels.get(index) {
        Some(&known) if known > 0 => known,
        _ => item_level(item, rules),
    };
    let skill_level = |id: u8| {
        skills
            .iter()
            .find(|&&(skill, _)| skill == id)
            .map_or(0, |&(_, at)| at)
    };
    let v = level;
    let mut speed = (speed + fist_speed).trunc();
    let weapons = holds
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item.class, 5 | 27))
        .map(|(index, item)| level_of(index, item))
        .max()
        .unwrap_or(0);
    if let Some(factor) = shortfall(weapons, v, skill_level(holds.skill)) {
        speed = to_f32(whole_f64(f64::from(speed) * factor));
    }
    let armour = holds
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| slows(item.class))
        .filter(|(_, item)| (1..1000).contains(&item.scale))
        .filter_map(|(index, item)| {
            let q = shortfall(level_of(index, item), v, skill_level(11))?;
            Some(stored(
                1.0 - (1.0 - q) * f64::from(item.scale) * PACE_PER_CENT,
            ))
        })
        .fold(1.0_f32, f32::min);
    if armour < 1.0 {
        pace = (pace * armour).trunc();
    }
    // The night form's speeds, after the skills (`0x57CA23`).
    let slows = if base.night { NIGHT_SLOWS } else { 0.0 };
    // The Dwarf burrowed stands: his pace 0 at every update (`0x56377E`).
    if effects
        .iter()
        .any(|effect| effect.id == crate::spells::BURROWED)
    {
        pace = slows;
    }
    Combat {
        attack: multiplied(attack, attack_times),
        defence: multiplied(defence, defence_times),
        damage,
        resistance,
        // The defender's damping of the difficulty itself (`0x56C7DE` to `0x56C8E5`).
        damping: base
            .damping
            .map(|by_difficulty| by_difficulty[rules.of.index()]),
        speed: (speed - slows).clamp(100.0, 220.0),
        pace: pace - slows,
        multipliers,
        resistance_factors,
        spells,
        cast: cast - slows,
        attributes: a,
        attack_factor: attack_times,
        defence_factor: defence_times,
    }
}

/// The double 0.01 by which the pace's factor takes an armour's template's scale (`0x890F58`).
const PACE_PER_CENT: f64 = 0.01;

/// The factor of an item's level `required` short of its holder's level `level` and its skill's
/// level `skill` (`0x57C6BB`, `0x579FBF`): `((s + v + 9)/(R + 9))²` on the x87 unit, none where
/// `R` is 0 or within `v + s`.
fn shortfall(required: u32, level: u32, skill: u32) -> Option<f64> {
    let has = level + skill;
    (required != 0 && required > has).then(|| {
        let ratio = (f64::from(has) + 9.0) / (f64::from(required) + 9.0);
        ratio.powf(2.0)
    })
}

/// The own level of an item of the values `values`, the byte `+0x19` that the client works out
/// for every record as it loads the items and for every item it makes (the level it asks of its
/// holder is `+0x14`, worked out from it; #1303)
/// (`0x5D3AB0`; #844): its damage's worth `D`, the mean of the four kinds' least and most summed,
/// or their most where every least is 0; `T`, `D` and its resistances, at least 1, times 100
/// over its template's scale where it has one; then `(T − SpawnWeaponMin)`, at least 1, times 100
/// over `SpawnWeaponMax − SpawnWeaponMin`, rounded, held from 1 to 255. The original raises it to
/// its sockets' items' highest (`0x5C0810`), which `opensacred-game` does of the item's own values
/// and passes to the speeds as [`Holds::levels`] (#3080).
pub fn item_level(values: &ItemValues, rules: &Rules) -> u32 {
    own_level(values, rules.spawn_weapon)
}

/// A whole `x` as a bonus's short, held within it.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a bonus's value, whole and held within a short"
)]
fn short(x: f64) -> i16 {
    x.clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
}

/// An item's own level ([`item_level`]) by the level's factor's ends `spawn` (`SpawnWeaponMin`,
/// `SpawnWeaponMax`).
pub fn own_level(values: &ItemValues, spawn: [f32; 2]) -> u32 {
    let least: f64 = values.damage.iter().map(|ends| f64::from(ends[0])).sum();
    let most: f64 = values.damage.iter().map(|ends| f64::from(ends[1])).sum();
    let worth = if values.damage.iter().all(|ends| ends[0] == 0.0) {
        most
    } else {
        (least + most) / 2.0
    };
    let resistances: f64 = values.resistance.iter().copied().map(f64::from).sum();
    let mut total = (worth + resistances).max(1.0);
    if values.scale > 0 {
        total = 100.0 * total / f64::from(values.scale);
    }
    let [least_worth, most_worth] = spawn.map(f64::from);
    let x = (total - least_worth).max(1.0) * 100.0 / (most_worth - least_worth);
    whole_f64(x + 0.5).clamp(1, 255)
}

/// The skill whose level lessens the shortfall of a creature's weapon's level (`0x578ED0(0)`;
/// #844), by the class of what it holds `class` (`0x546F80`), its right hand's family `right`
/// and its weapons' families and kinds `weapons`, left hand first (`Weapon.pak +0x85`, `+0x1E`):
/// 6 for two weapons (the class 8), 13 for the class 10 or a right hand's family 10, 24
/// unarmed (the class 0), 4 for a weapon of a family below 5 or 10, 5 for one of the families 5,
/// 6 and 22, 3 for one of 21, 23 and 24, 7 for a ranged one (the kinds 7, 12, 13 and 14), else
/// none (0).
pub fn weapon_skill(class: u8, right: Option<u8>, weapons: &[(u8, u8)]) -> u8 {
    let family = |test: fn(u8) -> bool| weapons.iter().any(|&(family, _)| test(family));
    match class {
        8 => 6,
        10 => 13,
        _ if right == Some(10) => 13,
        0 => 24,
        _ if family(|f| f < 5 || f == 10) => 4,
        _ if family(|f| matches!(f, 5 | 6 | 22)) => 5,
        _ if family(|f| matches!(f, 21 | 23 | 24)) => 3,
        _ if weapons
            .iter()
            .any(|&(_, kind)| matches!(kind, 7 | 12 | 13 | 14)) =>
        {
            7
        }
        _ => 0,
    }
}

/// The attribute that an item's bonus of `effect` (the low 16 bits of its effect) raises
/// (`0x5796A0`): 815 to 820 the attributes `a0`, `a2`, `a1`, `a3`, `a4`, `a5` in turn.
fn attribute_of(effect: u32) -> Option<usize> {
    let at = usize::try_from((effect & 0xFFFF).checked_sub(815)?).ok()?;
    [0, 2, 1, 3, 4, 5].get(at).copied()
}

/// The speeds that the arts of a creature of `base` at level `level` regenerate at, holding
/// `holds` (`0x5796A0`, [`arts::Speeds::of`]): its items' bonuses 813 and 814 (`0x32D`,
/// `0x32E`) and its attributes `MagicRegen` (4) and `PhysicalRegen` (3), grown by its level and
/// raised by its items' (as [`combat`]'s, held at 0 and above); without the effect `0xB`
/// ([`arts_speeds_with`]).
pub fn arts_speeds(base: &Base, level: u32, holds: &Holds) -> arts::Speeds {
    arts_speeds_with(base, level, holds, &[])
}

/// [`arts_speeds`] with the creature's effects `effects` (#651): each effect 11 adds its value to
/// both speeds before the attributes' factors.
pub fn arts_speeds_with(
    base: &Base,
    level: u32,
    holds: &Holds,
    effects: &[Effect],
) -> arts::Speeds {
    let (bonuses, a) = regeneration_values(base, level, holds);
    let effect = effects
        .iter()
        .filter(|e| e.id == effects::ARTS_SPEED)
        .map(|e| e.value)
        .sum();
    arts::Speeds::of(bonuses, effect, a[4], a[3], base.id)
}

/// The attributes `MagicRegen` (4) and `PhysicalRegen` (3) of a creature of `base` at level
/// `level` holding `holds`, as [`arts_speeds`] takes them: what a combo's speed is made of
/// (`combos::Combo::speed_of`).
pub fn regenerations(base: &Base, level: u32, holds: &Holds) -> (f32, f32) {
    let (_, a) = regeneration_values(base, level, holds);
    (a[4], a[3])
}

/// The items' bonuses 813 and 814, each a hundredth of its value, and the six attributes grown
/// by the level and raised by the items', held at 0 and above.
fn regeneration_values(base: &Base, level: u32, holds: &Holds) -> ([f32; 2], [f32; 6]) {
    let grown: [u32; 6] = std::array::from_fn(|i| {
        grown_by(u32::from(base.attributes[i]), level) + u32::from(base.extras[i])
    });
    // The sets' spells' regeneration speed, added with the items' 813 (`0x571710`).
    let mut bonuses = [holds.sets.arts_speed, 0.0_f32];
    let mut attribute_bonuses = holds.sets.attributes;
    for item in &holds.items {
        for bonus in item.bonuses.iter().filter(|bonus| bonus.holds(base.id)) {
            let value = bonus.value(grown);
            match bonus.effect & 0xFFFF {
                813 => bonuses[0] += value * 0.01,
                814 => bonuses[1] += value * 0.01,
                effect if let Some(attribute) = attribute_of(effect) => {
                    attribute_bonuses[attribute] += value.trunc();
                }
                _ => {}
            }
        }
    }
    let a = std::array::from_fn(|i| (to_f32(grown[i]) + attribute_bonuses[i]).max(0.0));
    (bonuses, a)
}

/// What a strike's resolution (`0x56B130`) takes besides its two sides' values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    /// The strike's factor (the event's `+0x1C`, [`scaled`]): its share of a series, an art's.
    pub share: f32,
    /// The exponent of its damage against the resistances ([`exponent`]).
    pub k: f32,
    /// The factor of each kind's rolled damage: the difficulty's `ProzDmg` for a creature
    /// striking the hero, else 1 ([`weighed`], #620).
    pub rolled: f32,
    /// The factor of the sum by the attacker's level ([`weapons_factor`]).
    pub weapons: f64,
    /// The most that the strike takes off a player's health: a creature's strike at the hero
    /// ([`Rules::player_cap`]), none else.
    pub cap: Option<f64>,
    /// The factor of each kind's damage let through its resistance: the hero's sets against the
    /// kind of the creature struck (`0x56CA85`…, `set_bonuses::Stats::against`, #1727), else 1.
    pub kinds: [f32; KINDS],
    /// The defender's effect 866 and its gold, which may pay the strike's damage
    /// ([`gold_for_health`], #1779), none where it has neither.
    pub gold: Option<(f32, u32)>,
    /// The attacker's stun's value and the balance's parameters of 862, which roll whether the
    /// strike stuns ([`stuns`], M18): none where the strike rolls none, not a weapon's or an art's
    /// shot.
    pub stun: Option<(f32, [f32; 3])>,
}

impl Default for Blow {
    /// A plain strike: every factor 1.
    fn default() -> Self {
        Self {
            share: 1.0,
            k: 1.0,
            rolled: 1.0,
            weapons: 1.0,
            cap: None,
            kinds: [1.0; KINDS],
            gold: None,
            stun: None,
        }
    }
}

/// The factor of the defence of a creature in its defending clip, the slots 53 to 65, a parry's
/// or a script's (`0x56B96A`–`0x56B9A5`, #2487): its `D` doubles against a strike.
pub const PARRY_DEFENCE: f32 = 2.0;

/// The further factor of a hero's defence in its defending clip, its own under Shift
/// (`0x56B96A`–`0x56B9A5`, the float 4.0 at `0x89098C`; #3392): its `D` times [`PARRY_DEFENCE`]
/// times this, eight times; and the factor of each of its four resistances (`0x56C6B4`–
/// `0x56C70F`), twice.
pub const HERO_DEFENCE: f32 = 4.0;
pub const HERO_RESISTANCE: f32 = 2.0;

/// The factor by which a strike weighs its defender's defence and resistances by the levels
/// `(attacker, defender)` (`0x56B787`–`0x56B935`, #2495): where the defender is a creature below
/// its attacker's level and the attacker above level 6, the factor of the levels ([`weighing`]) of
/// the defender's level against the attacker's, by the balance's `UnterExpAnteil`,
/// `UnterExpVoll` and `ObereEXPVoll`, at least 0.04; none else. Its branch above `ObereEXPVoll`,
/// which takes the attacker's level over the defender's, no lower defender reaches.
pub fn levels_weighing((attacker, defender): (u32, u32), rules: &Rules) -> Option<f32> {
    if attacker <= 6 || defender >= attacker {
        return None;
    }
    let [_, anteil, voll, upper] = rules.experience;
    Some(weighing(defender, attacker, (anteil, voll, upper)))
}

/// The values of a strike between `attacker` and `defender` (`0x56B130`): a creature
/// striking the hero has its attack times `ProzAW` and its rolled damage times `ProzDmg` (each
/// kind's, as the attack record rolls it, [`roll_damage`], #620), and the exponent of the damage
/// `k = −log₂(1 − p)`, `p` half of 1 plus a hundredth of each level it has above the hero's; the
/// hero striking a creature meets its defence times `ProzAW` and its resistances times
/// `ProzRes`; between creatures (#630), as they are, with the exponent of the attacker's levels
/// above its defender's, as the resolution takes it for any attacker that is no player's (an id
/// above 16), and a creature's damage to the hero held at [`Rules::player_cap`] of its level.
/// `hero` tells which side is the hero's: the attacker's, the defender's or neither. The blow's
/// share and factor of the levels are 1, which the strike sets. First a creature struck by an
/// attacker above its level and above level 6 has its defence times the factor of the levels
/// ([`levels_weighing`]) and its resistances times twice it where it is below 1, else times it.
pub fn weighed(
    mut attacker: Combat,
    mut defender: Combat,
    hero: Option<Side>,
    levels: (u32, u32),
    rules: &Rules,
) -> (Combat, Combat, Blow) {
    if hero != Some(Side::Defender)
        && let Some(factor) = levels_weighing(levels, rules)
    {
        defender.defence *= factor;
        let resistances = if factor < 1.0 { 2.0 * factor } else { factor };
        for value in &mut defender.resistance {
            *value *= resistances;
        }
    }
    let [aw, dmg, res] = rules.difficulty;
    let mut blow = Blow::default();
    match hero {
        Some(Side::Defender) => {
            attacker.attack *= aw;
            blow.rolled = dmg;
            blow.k = exponent(levels.0.saturating_sub(levels.1));
            blow.cap = Some(rules.player_cap(levels.0));
        }
        Some(Side::Attacker) => {
            defender.defence *= aw;
            for value in &mut defender.resistance {
                *value *= res;
            }
        }
        None => blow.k = exponent(levels.0.saturating_sub(levels.1)),
    }
    (attacker, defender, blow)
}

/// The exponent `k` of a strike's damage against the resistances (`0x56B130`) of an attacker
/// `above` levels above its defender: `−log₂(1 − p)`, `p` half of 1 plus a hundredth of each
/// level, which the weight `0x43EEE0` holds at 0.99 only from 1 up: 1 for none above, about 7.64
/// for 99 above, where `p` stays 0.995, and 6.64 for 98 and for 100 and more.
pub fn exponent(above: u32) -> f32 {
    let p = 0.5 * (1.0 + to_f32(above) * 0.01);
    let p = if p >= 1.0 { 0.99 } else { p.max(0.0) };
    -(1.0 - p).log2()
}

/// The ratio `x/y` of the weight `0x43EEE0`, 10,000 for a divisor `y` within ±0.001, the bounds
/// included: the double 0.001, so that the float 0.001, a little above it, divides.
fn ratio(x: f32, y: f32) -> f32 {
    if f64::from(y).abs() <= 0.001 {
        10_000.0
    } else {
        x / y
    }
}

/// A strike's hit chance, an attack `attack` against a defence `defence` (`0x43EEE0` with the
/// exponent 1): `1 − 1/(1 + A/D)`, that is `A/(A + D)`; against a defence within ±0.001, 0.9999
/// whatever the attack, so that the roll of 1,000 misses.
pub fn hit_chance(attack: f32, defence: f32) -> f32 {
    1.0 - 1.0 / (1.0 + ratio(attack, defence))
}

/// The part of a kind's damage `damage` that its resistance `resistance` lets through with the
/// exponent `k` (`0x43EEE0`): `d·(1 − 1/(1 + d/r)^k)`, `d²/(d + r)` for the exponent 1; against a
/// resistance within ±0.001, `d·(1 − 10,001^−k)`, 0.9999 of it for `k` 1; none of none. In double
/// precision as the client's FPU computes it, stored as a float: in floats, `1 + d/r` of a small
/// ratio kept too little of it, and a high exponent carried that past 10⁻⁵ of the result (#1448).
pub fn dealt(damage: f32, resistance: f32, k: f32) -> f32 {
    if damage <= 0.0 {
        return 0.0;
    }
    let ratio = if f64::from(resistance).abs() <= 0.001 {
        10_000.0
    } else {
        f64::from(damage) / f64::from(resistance)
    };
    stored(f64::from(damage) * (1.0 - 1.0 / (1.0 + ratio).powf(f64::from(k))))
}

/// The factor of the attack of a strike with a ranged weapon (the kinds 7, 12, 13 and 14,
/// `0x427ED0`) at `distance` between the attacker and its target (`0x56B449`): 1 up to
/// `FernAWMin` (250), falling linearly toward `1 − FernAWProz` (0.75) at `FernAWMax` (1,000), and
/// `FernAWProz` (0.25) from there, a jump.
pub fn range_factor(distance: f32, rules: &Rules) -> f32 {
    let [least, most, share] = rules.range;
    if distance <= least {
        1.0
    } else if distance >= most {
        share
    } else {
        1.0 - (distance - least) * share / (most - least)
    }
}

/// The divisor of a shot's range factor from a horse ([`range_factor`]; `0x56B48E`–`0x56B562`,
/// #2259): where the shooter has the bit 2 of its `+0x14` and a creature at its `+0x1EC` (a rider's
/// horse, **hypothesis**), the factor is divided by 3, 2, 1.6 or 1 as `x = ⌊s₇/2⌋ + s₂₂` is below
/// 2, below 5, below 8 or not, `s₇` and `s₂₂` the levels of the skills 7 and 22 (22 the riding,
/// **hypothesis**), each its base and its items' bonus held at 255 (`0x582400`), 0 where the
/// creature lacks the skill. The code reads them off the struck one's stats (`[esp + 0x34]`, whose
/// health the resolution takes down), not the shooter's (**confirmed** by code; a quirk).
pub fn mounted_range_divisor(s7: u8, s22: u8) -> f32 {
    let x = f32::from(u16::from(s7 >> 1) + u16::from(s22));
    if x < 2.0 {
        3.0
    } else if x < 5.0 {
        2.0
    } else if x < 8.0 {
        1.6
    } else {
        1.0
    }
}

/// The factor of the sum of a strike's damage by its attacker's level, `level`
/// (`0x56A890(attacker, defender)`, which the strike's resolution `0x56B130` calls at
/// `0x56D05C`; docs/re/fight.md, "A strike's resolution"): for a creature striking the hero
/// (`hero` the defender's side; in the original an attacker of an id above 16 and a defender of
/// 16 or below) that is neither a boss (`+0x1F4` bit `0x80000`) nor a champion (`+0xB0` bit
/// `0x400`, a champion's levelling), `WaffenAll`'s factor of its band of `AllOverLv`'s levels
/// ([`Bands::factor`]); else 1. Its twin `0x56A800` takes `MagieAll` for two spells
/// (`0x5ABD80`, `0x5B2600`): the creatures' casts take it by [`Rules::creature_spell_damage`].
pub fn weapons_factor(hero: Option<Side>, level: u32, rank: Rank, rules: &Rules) -> f64 {
    match (hero, rank) {
        (Some(Side::Defender), Rank::Common) => rules.bands.factor(level),
        _ => 1.0,
    }
}

/// A side of a strike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Attacker,
    Defender,
}

/// The shares of an item's kinds of damage `damage` that the bar's icons take (`0x5C8D70`):
/// each kind's least and most, whole, over all the kinds', times 255 and truncated; none of a
/// damage of nothing (all of it below the float epsilon). The physical, the fire, the magic and
/// the poison (#2925).
pub fn damage_shares(damage: &[[f32; 2]; KINDS]) -> [u8; KINDS] {
    let sums = damage.map(|[least, most]| f64::from(least).trunc() + f64::from(most).trunc());
    let total: f64 = sums.iter().sum();
    if total <= f64::from(f32::EPSILON) {
        return [0; KINDS];
    }
    sums.map(|sum| u8::try_from(truncated(sum / total * 255.0).clamp(0, 255)).unwrap_or(0))
}

/// The alphas of a weapon set's damage icons on the bar, of its two halves' shares `left` and
/// `right` ([`damage_shares`]): their sums as bytes, which wrap past 255 (`0x6E338A`, #2925).
pub fn set_shares(left: [u8; KINDS], right: [u8; KINDS]) -> [u8; KINDS] {
    std::array::from_fn(|kind| left[kind].wrapping_add(right[kind]))
}

/// Each kind's damage of a strike (`0x568D70`, as the attack record rolls it; #620): while the
/// physical most is below 100 the ends times 100 on the x87 unit, truncated toward 0, a whole
/// number `n` between them (a least below 0 taken as 0, a most below 0 as 1) and the damage `n`
/// times the float 0.01 stored as a float; below 1,000 likewise in tenths, `n` times the float
/// 0.1; below 10,000 in units; from 10,000 the least plus a roll of 0 to 100 hundredths of the
/// span, `(most − least)·r·0.01 + least`. 15 physical when every kind's is below 1; then each
/// times `factor` (`ProzDmg` for a creature striking the hero, `0x56B130`, after the record) at
/// 53 bits, stored as a float.
fn roll_damage(damage: &[[f32; 2]; KINDS], factor: f32, rng: &mut impl Dice) -> [f32; KINDS] {
    let step = match damage[0][1] {
        most if most < 100.0 => Some((100.0, HUNDREDTH)),
        most if most < 1000.0 => Some((10.0, f64::from(0.1_f32))),
        most if most < 10_000.0 => Some((1.0, 1.0)),
        _ => None,
    };
    let mut rolled = damage.map(|[least, most]| {
        let (least, most) = (f64::from(least), f64::from(most));
        let Some((step, unit)) = step else {
            let r = f64::from(rng.below(101));
            return stored((most - least) * r * HUNDREDTH + least);
        };
        let low = truncated(least * step).max(0);
        let high = truncated(most * step);
        let high = if high < 0 { 1 } else { high };
        let (low, high) = (low.min(high), low.max(high));
        let n = if low == high {
            low
        } else {
            let span = u32::try_from(high - low + 1).unwrap_or(u32::MAX);
            low + i64::from(rng.below(span))
        };
        stored(f64::from(i32::try_from(n).unwrap_or(i32::MAX)) * unit)
    });
    if rolled.iter().all(|&d| d < 1.0) {
        rolled[0] = 15.0;
    }
    if factor != 1.0 {
        rolled = rolled.map(|d| stored(f64::from(d) * f64::from(factor)));
    }
    rolled
}

/// A double truncated toward 0, as `__ftol` takes it, held within the integers of 32 bits.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the original truncates the end of a damage to an integer of 32 bits"
)]
pub(crate) fn truncated(value: f64) -> i64 {
    value
        .trunc()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i64
}

/// The damage that a strike of `attacker` deals `defender`, the strike's factor `share`, or
/// none when it misses (`0x56B130`): the chance `A/(A + D)` (`0x43EEE0`) against a roll of 0 to
/// 1,000 over 1,000; each kind's damage `d` rolled, then `d·(1 − 1/(1 + d/r)^k)` against the
/// kind's resistance `r`, `d²/(d + r)` for the exponent `k` of 1, less the defender's damping
/// of bronze; the sum, a float, times the factor of the attacker's level and the strike's factor
/// ([`taken`]), at least 1, held at a player's cap, whole. `blow` holds those factors, `k`, the
/// rolled damage's and the cap.
pub fn strike(
    attacker: &Combat,
    defender: &Combat,
    blow: Blow,
    rng: &mut impl Dice,
) -> Option<u32> {
    strike_landed(attacker, defender, blow, rng).map(|landed| landed.damage)
}

/// [`strike`], with what landed ([`Landed`]).
pub fn strike_landed(
    attacker: &Combat,
    defender: &Combat,
    blow: Blow,
    rng: &mut impl Dice,
) -> Option<Landed> {
    let chance = hit_chance(attacker.attack, defender.defence);
    if chance < to_f32(rng.below(1001)) / 1000.0 {
        return None;
    }
    Some(damage(attacker, defender, blow, rng))
}

/// A strike that lands without the hit chance's roll, as the event 5 of four damages that the
/// Gladiator's 1016's effect sends (`0x562730` at `0x563310`) and the Seraphim's bolts send
/// (`0x5ABD80`; seen: the resolution `0x56B130` takes no chance from `0x43EEE0` for them, #854):
/// its damage as a plain strike's ([`strike`]).
pub fn sure_strike(attacker: &Combat, defender: &Combat, blow: Blow, rng: &mut impl Dice) -> u32 {
    sure_landed(attacker, defender, blow, rng).damage
}

/// [`sure_strike`], with what landed ([`Landed`]).
pub fn sure_landed(
    attacker: &Combat,
    defender: &Combat,
    blow: Blow,
    rng: &mut impl Dice,
) -> Landed {
    damage(attacker, defender, blow, rng)
}

/// A strike of a combat art of the second table at its level in play `level` (`0x56B130`: a
/// hit's kind other than 0 by a creature in its action of the arts, or its action 5), the blow's
/// share its factor (`arts::factor`): its chance by the art's attack ([`art_attack`]) against a
/// roll of 0 to 1,000 over 1,000, its damage as a plain strike's ([`strike`]).
pub fn art_strike(
    attacker: &Combat,
    defender: &Combat,
    blow: Blow,
    level: u32,
    rng: &mut impl Dice,
) -> Option<u32> {
    art_landed(attacker, defender, blow, level, rng).map(|landed| landed.damage)
}

/// [`art_strike`], with what landed ([`Landed`]).
pub fn art_landed(
    attacker: &Combat,
    defender: &Combat,
    blow: Blow,
    level: u32,
    rng: &mut impl Dice,
) -> Option<Landed> {
    let chance = hit_chance(art_attack(attacker.attack, level), defender.defence);
    if chance < to_f32(rng.below(1001)) / 1000.0 {
        return None;
    }
    Some(damage(attacker, defender, blow, rng))
}

/// The attack that a strike of a combat art of the second table takes into its hit's chance
/// (`0x56B130`): `A` times [`art_attack_factor`], at 53 bits and stored as a float.
pub fn art_attack(attack: f32, level: u32) -> f32 {
    stored(art_attack_factor(level) * f64::from(attack))
}

/// The factor of the attack of a strike of a combat art of the second table (`0x56B130`):
/// `1.3 + 0.125·L`, `L` the art's level in play (the entry's level and bonus, `0x580A10`); the
/// art's tooltip tells it.
pub fn art_attack_factor(level: u32) -> f64 {
    f64::from(level) * 0.125 + 1.3
}

/// What a strike that landed did (`0x56B130`): what it took off the defender's health, and what
/// its poison may give it ([`poisons`]): the poison's damage as rolled (`[esp + 0xE0]`), the
/// defender's poison resistance (`[esp + 0x160]`), and what of the poison the resistance and the
/// damping let through (`[esp + 0x28]`), before the sum's factors; and each kind's damage as
/// rolled (`[esp + 0xD4]`…), the defender's resistance of it (`[esp + 0x154]`…) and what of it
/// came through (the hint's words), which the hero's comments weigh ([`armour_comment`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Landed {
    pub damage: u32,
    /// The defender's gold that paid the damage, 0 where none did ([`gold_for_health`]).
    pub paid: u32,
    /// Whether it stunned its defender ([`stuns`]).
    pub stunned: bool,
    pub poison: [f32; 3],
    pub rolled: [f32; KINDS],
    pub resistance: [f32; KINDS],
    pub through: [f32; KINDS],
}

/// The kind of damage, 1 normal, 2 fire, 3 magic or 4 poison, that the hero's comment on a strike
/// names (`0x56B130` at `0x56DCE0` and `0x56DE47`), the first whose test holds: the physical
/// where it came through and the strike's whole damage `total` less it stays below half of it,
/// the fire where twice it passes the physical, the magic and the poison where they came through
/// and three times their own share passes the physical, each where its damage as rolled stands
/// against its resistance as `beats` asks. The original's code weighs the fire's share for the
/// magic and the poison too, so that its comment may name a kind that hardly hurt
/// (docs/decisions/sound.md, "Armour and weapon remarks weigh their own kind").
fn comment_kind(landed: &Landed, total: u32, beats: [fn(f32, f32) -> bool; 2]) -> Option<u8> {
    let [physical, fire, magic, poison] = landed.through;
    let total = to_f32(total);
    let against = |k: usize| {
        let test = if k == 0 { beats[0] } else { beats[1] };
        test(landed.rolled[k], landed.resistance[k])
    };
    if physical != 0.0 && total - physical < physical * 0.5 && against(0) {
        Some(1)
    } else if fire != 0.0 && fire * 2.0 > physical && against(1) {
        Some(2)
    } else if magic != 0.0 && magic * 3.0 > physical && against(2) {
        Some(3)
    } else if poison != 0.0 && poison * 3.0 > physical && against(3) {
        Some(4)
    } else {
        None
    }
}

/// The kind of the hero's `NOARMOR` comment on a strike that it took of the whole damage `total`
/// (the event (9, `0xCA`), `0x56DE0C`): none of a strike of no damage; else as
/// [`comment_kind`] where a kind's damage as rolled reaches its resistance.
pub fn armour_comment(landed: &Landed, total: u32) -> Option<u8> {
    if total == 0 {
        return None;
    }
    comment_kind(landed, total, [|d, r| d >= r, |d, r| d >= r])
}

/// The kind of the hero's `NOWEAPON` comment on its strike of the whole damage `total` at a
/// defender of the most health `most` (the event (9, `0xCB`), `0x56DF73`): only where the damage
/// stays below an eighth of that health; then as [`comment_kind`] where the physical damage as
/// rolled stays below its resistance, another kind's at most at its resistance.
pub fn weapon_comment(landed: &Landed, total: u32, most: u32) -> Option<u8> {
    if total >= most / 8 {
        return None;
    }
    comment_kind(landed, total, [|d, r| d < r, |d, r| d <= r])
}

/// The kind of the poison's damage, the last of [`KINDS`].
const POISON: usize = 3;
/// The fire's place among the kinds of damage.
const FIRE_KIND: usize = 1;

/// A strike's damage once it lands: each kind's rolled and let through by its resistance, less
/// the damping, summed, and what the sum takes off the health ([`taken`]).
fn damage(attacker: &Combat, defender: &Combat, blow: Blow, rng: &mut impl Dice) -> Landed {
    let rolled = roll_damage(&attacker.damage, blow.rolled, rng);
    let through: Vec<f32> = rolled
        .iter()
        .zip(defender.resistance)
        .zip(defender.damping)
        .zip(blow.kinds)
        .map(|(((&d, r), damping), times)| {
            dealt(d, r, blow.k) * times * f32::from(100_u8.saturating_sub(damping)) / 100.0
        })
        .collect();
    let total: f32 = through.iter().sum();
    let (damage, paid, stunned) = taken(total, blow, rng);
    Landed {
        damage,
        paid,
        stunned,
        poison: [rolled[POISON], defender.resistance[POISON], through[POISON]],
        rolled: std::array::from_fn(|k| rolled.get(k).copied().unwrap_or(0.0)),
        resistance: defender.resistance,
        through: std::array::from_fn(|k| through.get(k).copied().unwrap_or(0.0)),
    }
}

/// The poison that a strike which landed gives its defender, the effect 30 ([`effects::SLOWS`];
/// `0x56B130` at `0x56DFC8`, #1354): where the poison's damage as rolled `p` passes the
/// defender's poison resistance `q` by more than 99, or by more than a roll of 1 to 100
/// (`rand() % 100 + 1`, drawn only then), its whole value `⌊5·p/q⌋`, its value a tenth of the
/// poison let through, `p/q` seconds, and `⌊p/q⌋` gathered toward its first strike (the adder's
/// key, `+0x1C`, `0x582D50`'s sixth argument, 0xEFFF from 0x10000), each taken as the x87 unit
/// takes them. None where `p` is not above `q`, nor against a resistance of 0, where the share is
/// infinite and its integers indefinite (docs/decisions/fight.md, "No poison against no
/// resistance"). The poison's own strikes, the hits of the kinds 17 and 18, give none: the
/// caller leaves them out.
pub fn poisons(landed: &Landed, rng: &mut impl Dice) -> Option<Poison> {
    let [p, q, through] = landed.poison;
    if p <= q || q <= 0.0 {
        return None;
    }
    let over = p - q;
    if over <= 99.0 && over <= to_f32(rng.below(100) + 1) {
        return None;
    }
    let share = p / q;
    let key = whole_f64(f64::from(share));
    Some(Poison {
        whole: i32::try_from(whole_f64(f64::from(share) * 5.0)).unwrap_or(i32::MAX),
        value: stored(f64::from(through) * f64::from(0.1_f32)),
        seconds: share,
        gathered: if key < 0x1_0000 { key } else { 0xEFFF },
    })
}

/// The effect that a strike of a wearer of sets 27 or 31 gives its defender, and that the
/// Daemon's breath's fires spare (`0x26`, `0x5539D0`; docs/re/arts.md, "The Daemon's", #3438).
pub const SPARED_BY_FIRE: u32 = 38;
/// The most seconds of the effect 38 (`0x56E0B1`–`0x56E158`).
const SPARED_MOST: f32 = 20.0;

/// The seconds of the effect 38 that a strike which landed gives its defender from an attacker
/// that marks for the fires (`crate::set_bonuses::Stats::marks_for_fire`; `0x56E0A4`, the hits
/// of the kinds 17 and 18 the caller's to leave out): where the fire's damage as rolled `f` passes
/// the defender's fire resistance `r`, `f/r` seconds, at most 20 (**estimate**: the seen effects
/// lasted 3.7 to 4.3 s of a fire of 26 to 31 against 7.09, and 1.84 s of a burn's 13; the code's
/// share not read further), 20 against a resistance of 0; none where `f` does not pass `r`.
pub fn spared_by_fire(landed: &Landed) -> Option<f32> {
    let (fire, resistance) = (landed.rolled[FIRE_KIND], landed.resistance[FIRE_KIND]);
    if fire <= resistance {
        return None;
    }
    // A resistance of 0 or below makes the share infinite, held at the most.
    Some((fire / resistance.max(0.0)).min(SPARED_MOST))
}

/// A poison as a strike gives it ([`poisons`]): the effect 30's whole value, by which it slows
/// its bearer, its value, by which it strikes it over time ([`poison_tick`]), its seconds, and
/// what it has gathered toward its next strike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Poison {
    pub whole: i32,
    pub value: f32,
    pub seconds: f32,
    pub gathered: u32,
}

/// An effect 30 of the value `value` held for `seconds` as another creature's poison of the
/// value `added` for `more` seconds joins it (`0x582D50` at `0x583E40`): the two doses, value
/// times seconds, spread over the longer of the times; the value and the seconds after. The
/// first's whole value stays; a poison of the creature that gave the first adds nothing, which the
/// caller tells.
pub fn poison_added((value, seconds): (f32, f32), (added, more): (f32, f32)) -> (f32, f32) {
    let (mut value, mut seconds) = (value, seconds);
    if seconds < more {
        value = seconds * value / more;
        seconds = more;
    }
    (more * added / seconds + value, seconds)
}

/// Whether a poison of the value `added` for `more` seconds takes the place of the source of an
/// effect 30 of `value` for `seconds` (`0x582D50` at `0x583E70`): where its dose is the larger.
pub fn poison_outweighs((value, seconds): (f32, f32), (added, more): (f32, f32)) -> bool {
    seconds * value < more * added
}

/// A step of `dt` seconds of a poison of the value `value` that has gathered `gathered`
/// (`0x560340` at `0x5605D3`, `dt` held at 0.3 s by its caller): the gathered `⌊100·v·dt +
/// gathered⌋`, and once that is 100 or more and above `99·v` a strike of the poison's damage of
/// `⌊gathered/100⌋`, keeping the rest of 100; the new gathered and the strike.
pub fn poison_tick(gathered: u32, value: f32, dt: f32) -> (u32, Option<u32>) {
    let grown = whole_f64(f64::from(dt) * f64::from(value) * 100.0 + f64::from(gathered));
    if grown >= 100 && 99.0 * f64::from(value) < f64::from(grown) {
        (grown % 100, Some((grown / 100).max(1)))
    } else {
        (grown, None)
    }
}

/// What the sum `sum` of a strike's kinds of damage takes off its defender's health (`0x56B130`):
/// times the factor of the attacker's level, the blow's `weapons` ([`weapons_factor`], at
/// `0x56D05C`), the product on the x87 unit stored as a float, times the strike's factor, its
/// `share` ([`scaled`]), at least 1; the stun's roll where the blow has one ([`stuns`],
/// `0x56D685`); paid from the defender's gold where its effect 866 holds ([`gold_for_health`]);
/// held at the blow's `cap` where that is below it (`0x56DA8E`); rounded to the nearest whole, a
/// half up, as the resolution adds a half before it truncates (`0x56DAA1`; nothing between the
/// sum and there takes a half off, #1134; the skills' specials between are not read). The
/// damage, the gold that paid it, and whether the strike stunned.
fn taken(sum: f32, blow: Blow, rng: &mut impl Dice) -> (u32, u32, bool) {
    let sum = stored(blow.weapons * f64::from(sum));
    let mut damage = scaled(sum, blow.share).max(1.0);
    let stunned = blow
        .stun
        .is_some_and(|(value, params)| stuns(value, params, rng.below(STUN_FACES)));
    let mut paid = 0;
    if let Some((value, gold)) = blow.gold {
        (damage, paid) = gold_for_health(damage, (value, gold), rng);
    }
    let damage = match blow.cap {
        Some(cap) if cap < f64::from(damage) => stored(cap),
        _ => damage,
    };
    (whole_f64(f64::from(damage) + 0.5), paid, stunned)
}

/// The effect 866 of a defender of the gold `gold` against a strike's float damage `damage`
/// (`0x56D805`–`0x56DA00`, #1779): of the value `value` above 0, a roll of `R(0, 100)` below it
/// pays the whole damage from the gold, the damage 0 and the gold its truncation less where the
/// gold holds it, else the gold all gone and the damage less it; the damage and the gold paid.
pub fn gold_for_health(damage: f32, (value, gold): (f32, u32), rng: &mut impl Dice) -> (f32, u32) {
    if value <= 0.0 {
        return (damage, 0);
    }
    let roll = rng.below(101);
    if f64::from(roll) >= f64::from(value) || gold == 0 {
        return (damage, 0);
    }
    if f64::from(gold) >= f64::from(damage) {
        (0.0, whole_u32(f64::from(damage)))
    } else {
        (stored(f64::from(damage) - f64::from(gold)), gold)
    }
}

/// The items' effect that sets down a flyer swooping at its bearer and may cage it (`0x357`,
/// `0x4E2616`; docs/re/ai.md, "The flyers", `crate::minds::pass_terror`, #3597).
pub const CAGING: u32 = 855;

/// The chance, a share of 1, that a swooping flyer's pass at a bearer of the effect 855 of the
/// value `value` cages it: the faces of `R(0, 100)` below the value (`0x4E26F1`).
pub fn caging_chance(value: f32) -> f32 {
    let faces = (0..CRITICAL_FACES)
        .filter(|&roll| f64::from(roll) < f64::from(value))
        .count();
    to_f32(u32::try_from(faces).unwrap_or(CRITICAL_FACES)) / to_f32(CRITICAL_FACES)
}

/// The items' effect of the terror (`SCHRECKEN_NEU`, `0x354`), by which the hero's look kills
/// the weak hostile creatures at once ([`Rules::terror_threshold`], [`terrifies`]).
pub const TERROR: u32 = 852;
/// Whether the hero of level `hero` disarms a creature of level `level` that its terror fells
/// ([`disarmed`], `0x547613`): `roll`, `R(0, 100)` drawn whatever the levels, below their
/// difference.
pub fn terror_disarms(hero: u32, level: u32, roll: u32) -> bool {
    i64::from(roll) < i64::from(hero) - i64::from(level)
}

/// What a creature disarmed keeps of its values (`0x4E9900`, read 2026-11-08 for #2298): its
/// attack a fifth (the stats' `+0x5A`), its defence a third (`+0x5E`), its physical resistance
/// a fifth (`+0x66`), its attributes `a0` and `a3` halved, whole (`+0x10`, `+0x16`), until its
/// values are made again.
pub fn disarmed(combat: Combat) -> Combat {
    let mut attributes = combat.attributes;
    for index in [0, 3] {
        attributes[index] = (attributes[index] / 2.0).floor();
    }
    let mut resistance = combat.resistance;
    resistance[0] *= 0.2;
    Combat {
        attack: combat.attack * 0.2,
        defence: combat.defence * 0.333_333_34,
        resistance,
        attributes,
        ..combat
    }
}

/// How near the hero its look's terror reaches, and while the hero walks (`0x5474BB`,
/// `0x5474DE`).
pub const TERRIFIES_WITHIN: f32 = 800.0;
pub const TERRIFIES_WALKING: f32 = 400.0;

/// Whether the look of a hero kills a hostile creature at once by its terror (`0x547070` at
/// `0x5474A7`–`0x54763B`, read 2026-11-08 for #1125): none while the hero is `downed`, its
/// `+0x200` holding the bit `0x40000` of a knock-down or a stun (`0x5474A7`–`0x5474E4`, #3079);
/// `distance` from the hero below 800, and no farther than 400 while the hero `walks`; its level
/// on bronze's scale `bronze` ([`Rules::on_bronze`]) at or below the hero's `threshold`
/// ([`Rules::terror_threshold`]); and it is no big type, no boss nor champion, and no script
/// holds it (`0x4A71F0`). The look otherwise wakes it.
pub fn terrifies(
    threshold: u32,
    bronze: u32,
    (distance, walks, downed): (f32, bool, bool),
    (big, ranked, held): (bool, bool, bool),
) -> bool {
    !downed
        && distance < TERRIFIES_WITHIN
        && !(walks && distance > TERRIFIES_WALKING)
        && bronze <= threshold
        && !(big || ranked || held)
}

/// The effects of the gold for the health and of the gold pile from a hit (#1779).
pub const GOLD_FOR_HEALTH: u32 = 866;
pub const GOLD_PILE: u32 = 856;

/// The gold pile that a hit makes its defender drop by the attacker's effect 856
/// (`0x56F679`–`0x56F843`, #1779): of the value `value` above 0, a roll of `R(0, 100)` below it
/// makes a pile of the type of coins' flips (5132 in one of two, else 5133 in one of two, else
/// 5134 in one of two, else 5135), its amount held at most at the whole damage `damage` and at
/// the defender's health before the hit `health`; the type and that most.
pub fn gold_pile(value: f32, damage: u32, health: u32, dice: &mut impl Dice) -> Option<(u32, u32)> {
    if value <= 0.0 {
        return None;
    }
    let roll = dice.below(101);
    if f64::from(roll) >= f64::from(value) {
        return None;
    }
    let pile = if dice.below(2) != 0 {
        5132
    } else if dice.below(2) != 0 {
        5133
    } else if dice.below(2) != 0 {
        5134
    } else {
        5135
    };
    Some((pile, damage.min(health)))
}

/// The items' effect of the stun (`0x35E`).
pub const STUN: u32 = 862;
/// The faces of the stun's roll, `rand() % 100` (`0x56D685`, [`stuns`]).
pub const STUN_FACES: u32 = 100;
/// The faces of the critical hit's roll, `rand() % 101` ([`critical`]).
pub const CRITICAL_FACES: u32 = 101;
/// A float's whole part, truncated toward 0 as `__ftol` takes it, at least 0.
pub(crate) fn whole_part(x: f32) -> u32 {
    whole_f64(f64::from(x).trunc().max(0.0))
}

/// How often a fire smoke or a bursting geyser strikes, in seconds: its object's cooldown
/// (`+0x11C`) set to 1 at a strike and run down by the frames to 0 (`0x5ABD80`'s cases `0x32D`,
/// `0x36C` and `0x36F`, `0x5A9A10`; #2518), one for all it strikes.
pub const SCALD_PERIOD: f32 = 1.0;

/// The physical and the fire damage of a strike of the smoke class's variant `variant` (#2518):
/// 813's (5) 10 and 10, 876's (6) 20 and 20, the geyser 879's (7) 100 and 100 while it bursts;
/// none for the others, whose systems strike nothing (the flag `0x400`: `0x76F208`, `0x76F4F0`,
/// `0x76E4AD`).
pub fn scald(variant: u8) -> Option<[f32; KINDS]> {
    let damage = match variant {
        5 => 10.0,
        6 => 20.0,
        7 => 100.0,
        _ => return None,
    };
    Some([damage, damage, 0.0, 0.0])
}

/// A strike from nobody, an attacker's id of 0 (`0x56B130`): a fire smoke's or a geyser's
/// ([`scald`], #2518), a ghost's or a fence's of the scripts' traps (#2916), of the fixed damages
/// `damages`, sure, against `defender`: a creature's defence and resistances weighed as against
/// the hero's strike, the id 0 taken for a player's (`0x56BBA8`–`0x56BC1C`), the hero's (`hero`)
/// not, of the exponent 1, no factor of the levels and no cap; its damage, and its poison's part,
/// which may poison as any strike's ([`poisons`]).
pub fn nobodys_strike(
    defender: Combat,
    damages: [f32; KINDS],
    hero: bool,
    rules: &Rules,
    rng: &mut impl Dice,
) -> Landed {
    let attacker = Combat {
        damage: damages.map(|damage| [damage; 2]),
        ..defender
    };
    let side = (!hero).then_some(Side::Attacker);
    let (attacker, defender, blow) = weighed(attacker, defender, side, (0, 0), rules);
    sure_landed(&attacker, &defender, blow, rng)
}

/// How far the steps' small fire reaches beyond a creature's size, and how often it strikes, in
/// seconds (`0x5AB490`, `0x5AE436`; #1808).
pub const SMALL_FIRE_REACH: f32 = 30.0;
pub const SMALL_FIRE_PERIOD: f32 = 1.0;

/// The physical and the fire damage of a strike of the steps' small fire of a caster creature of
/// the strength `strength` and the dexterity `dexterity` and of the first physical and fire
/// damage multipliers `[physical, fire]` (`0x5AE44D`–`0x5AE540`): `⌊min(0.2·S·m, 1000)⌋` and
/// `⌊0.2·min(D·m, 1000)⌋`, each held as the original holds it; the magic and the poison none.
pub fn small_fire_damages(strength: f32, dexterity: f32, [physical, fire]: [f32; 2]) -> [f32; 4] {
    let held = |x: f64| x.min(1000.0);
    let physical = held(f64::from(strength) * f64::from(physical) * f64::from(0.2_f32));
    let fire = held(f64::from(dexterity) * f64::from(fire)) * f64::from(0.2_f32);
    [stored(physical.trunc()), stored(fire.trunc()), 0.0, 0.0]
}

/// The items' effect of the magic defence (`0x35A`), which its bearer's own items give.
pub const MAGIC_DEFENCE: u32 = 858;
/// The faces of the magic defence's roll, `rand() % 100` (`0x561B86`, [`warded`]).
pub const MAGIC_DEFENCE_FACES: u32 = 100;

/// The share of a spell object's hits that a target of the magic defence's value `value` (its
/// items' 858 and its sets', `set_bonuses::Stats::magic_defence`) turns aside from a caster
/// creature of the level `level` whose magic lore gives the per cent `lore` ([`magic_lore`])
/// (`0x561860`, #1727's M17): `v/(v + X)`, `X = (0.01·c + 1)·L` stored as a float, through the
/// weight `0x43EEE0` of the exponent 1 ([`hit_chance`]: 0.9999 for `X` within ±0.001); none at a
/// value not above `2⁻²³`, where no roll is drawn.
pub fn magic_ward(value: f32, level: u32, lore: f32) -> Option<f32> {
    if value <= 2f32.powi(-23) {
        return None;
    }
    let x = stored((f64::from(lore) * f64::from(0.01_f32) + 1.0) * f64::from(level));
    Some(hit_chance(value, x))
}

/// Whether a spell object's hit is turned aside by the ward `share` ([`magic_ward`]):
/// `rand() % 100`, `roll`, below `100·w` (`0x561B86`), so `⌈100·w⌉` per cent; before the
/// effect 26's own test, and nothing of the hit reaches the target.
pub fn warded(share: f32, roll: u32) -> bool {
    f64::from(roll) < 100.0 * f64::from(share)
}

/// The items' effect of the alchemy (`0x364`), by which a killer's victim drops a healing potion.
pub const ALCHEMY: u32 = 868;
/// The faces of the alchemy's roll, `R(0, 99)` (the effect 868's healing potion at a death,
/// `0x5346F8`; `drops::drops`).
pub const ALCHEMY_FACES: u32 = 100;

/// The items' effect of the light (`0x361`, the text 1133), by which its wearer's light on the
/// night reaches farther.
pub const LIGHT: u32 = 865;

/// The radius of a light on the night of the radius `radius` whose wearer's items have the effect
/// of the light `value` ([`LIGHT`], [`item_effect`]; `0x54A9C3`): grown by `value` per cent,
/// `r + r·v·0.01` truncated (`_ftol`), the radius as it was at a value of 0; a ridden mount's
/// light is its rider's, grown by the rider's value.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a whole number of world units, exact in a float"
)]
pub fn lit_radius(radius: f32, value: f32) -> f32 {
    if value == 0.0 {
        return radius;
    }
    // At the render thread's 53 bits (#589), as the draw lists' lights are taken there.
    let radius = f64::from(radius);
    (radius * f64::from(value) * f64::from(0.01_f32) + radius)
        .trunc()
        .max(0.0) as f32
}

/// The per cent of a rare effect's rolls of `faces` faces, `R(0, faces − 1)`, that fall below its
/// chance of the value `value` and the parameters `params` ([`rare_chance`]): the share of the
/// strikes or the deaths on which it holds, `⌈p⌉` of `faces` for a chance `p` not whole, which the
/// hero's list of bonuses tells (#1796).
pub fn rare_odds(value: f32, params: [f32; 3], faces: u32) -> f64 {
    let p = rare_chance(value, params);
    let holding = (0..faces).filter(|&roll| f64::from(roll) < p).count();
    f64::from(u32::try_from(holding).unwrap_or(faces)) * 100.0 / f64::from(faces.max(1))
}

/// Whether a strike stuns its defender (M18, `0x56D47C`–`0x56D805`, the first rare effect of the
/// strike, before the gold for the health's): `R(0, 99)`, `roll`, drawn for every strike by a
/// weapon that is not an art's shot, whatever the value, below the chance of the attacker's
/// stun's value `value` ([`rare_chance`], the balance's parameters `params` for 862,
/// `(300, 301, 75)`).
pub fn stuns(value: f32, params: [f32; 3], roll: u32) -> bool {
    f64::from(roll) < rare_chance(value, params)
}

/// The items' effect of the open wounds (`0x359`), which wounds the struck one that wears it.
pub const OPEN_WOUNDS: u32 = 857;
/// The seconds of a wound by the items' effect 857.
const ITEMS_WOUND_SECONDS: f32 = 10.0;

/// The bound of a set's roll of the open wounds of the factor `c` on the difficulty's factor `d`
/// (`0x5351D1`): `⌊c·d⌋`, the product on the x87 unit truncated.
fn wound_bound(c: f32, d: f32) -> u32 {
    whole_u32(f64::from(c) * f64::from(d))
}

/// The chance, a share of 1, that a set's roll of the factor `c` wounds on the difficulty's
/// factor `d`: `R(0, 100)` at most `⌊c·d⌋`.
pub fn wound_chance(c: f32, d: f32) -> f32 {
    to_f32(wound_bound(c, d) + 1) / 101.0
}

/// What a strike's rolls of the open wounds give the creature it struck ([`open_wound`]): the
/// seconds of its wound where one is given, and how many blood fountains of the part 100 they
/// call (`0x4E87E0(100, 1)`; docs/re/effects.md, "The blood fountain").
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wounding {
    pub seconds: Option<f32>,
    pub fountains: u8,
}

/// The open wound that a strike gives the creature it struck, which lives on
/// (`0x534FB8`–`0x535261`, the struck one's handler of the strike; docs/re/sets.md, M15; #1727),
/// and the blood fountains its rolls call. In turn, each roll drawn whatever came before:
///
/// - by the hero (`by_hero`) with the struck one's own items' effect 857 summed (`items`) above
///   0, `R(0, 100)` below the sum wounds it for 10 s, with a fountain, where it bleeds not yet;
/// - for each block of the attacker's sets reached (`sets`, [`set_bonuses::Stats::open_wounds`]),
///   `R(0, 100)` at most `⌊c·d⌋` calls a fountain whether it bleeds or not, and wounds it for
///   `10·d` s where it bleeds not yet;
///
/// "Bleeds" where it did before (`wounded`) or an earlier roll wounded it. The wound is the
/// effect 23 of the value `⌊x/10⌋`, `x` the strike's whole damage, 0 for a miss
/// ([`wound_value`]).
///
/// [`set_bonuses::Stats::open_wounds`]: crate::set_bonuses::Stats::open_wounds
pub fn open_wound(
    (items, by_hero): (f32, bool),
    (sets, d): ([Option<f32>; 2], f32),
    wounded: bool,
    dice: &mut impl Dice,
) -> Wounding {
    let mut given = Wounding::default();
    let mut bleeds = wounded;
    if by_hero && items > 0.0 {
        let roll = dice.below(101);
        if f64::from(roll) < f64::from(items) && !bleeds {
            given.seconds = Some(ITEMS_WOUND_SECONDS);
            given.fountains += 1;
            bleeds = true;
        }
    }
    for c in sets.into_iter().flatten() {
        let roll = dice.below(101);
        if roll <= wound_bound(c, d) {
            given.fountains += 1;
            if !bleeds {
                given.seconds = Some(stored(f64::from(d) * 10.0));
                bleeds = true;
            }
        }
    }
    given
}

/// The value of the wound that a strike of the whole damage `damage` gives (`0x53511B`):
/// `⌊damage/10⌋`.
pub fn wound_value(damage: u32) -> f32 {
    to_f32(damage / 10)
}

/// The most of the effect 866's value by the difficulty, 40 to 80 (`0x890974`…).
pub fn gold_for_health_cap(difficulty: Difficulty) -> f32 {
    [40.0, 50.0, 60.0, 70.0, 80.0][difficulty.index()]
}

/// A strike's damage `total` times its factor `factor` (the event's `+0x1C`, `0x56B130`) where the
/// factor lies between 0 and 500 and is not 1, else as it is: a factor of 0 scales nothing.
pub fn scaled(total: f32, factor: f32) -> f32 {
    if factor > 0.0 && factor < 500.0 && factor != 1.0 {
        total * factor
    } else {
        total
    }
}

/// The survival counter as the creatures' levels take it (the per cent `x` that `0x47D2C3`,
/// `0x48468C` and `0x5510C5` give `0x552230`): its whole minutes, and the part of the local
/// hero's sets (`set_bonuses::Stats::played_part`, M12).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Played {
    pub minutes: u32,
    pub sets: u32,
}

impl Played {
    /// The per cent by which it raises a level: the tenth of the [`survival`] curve of its
    /// minutes, truncated, 0 to 9 (the float 0.1 at `0x890D9C`), and the sets' part.
    pub fn per_cent(self) -> u32 {
        whole_f64((survival(self.minutes) * f64::from(0.1_f32)).trunc()) + self.sets
    }
}

/// The highest level that a fill's run gives its creatures before the level's setter holds them
/// (`0x47D34B`).
const FILLS_MOST: u32 = 300;

/// The level of a fill's run, which all the creatures that it makes share (`FillSector`,
/// `0x47C610`, from `0x47D187`; docs/re/spawning.md, "`FillSector`"; #582): the hero's, `hero`,
/// raised to the lowest of its sector's levels, `values`, when below it (to their highest where
/// the lowest is not below it), but not held at the highest; moved once by its band, `r % 2` below
/// 6, then two rolls averaged, `(r % 4 + r % 4)/2 − 1` below 30, `(r % 6 + r % 6)/2 − 2` below 90
/// and `(r % 10 + r % 10)/2 − 3` below 250, none from 250; then raised by the survival counter,
/// `played`, through the difficulty's scaling of the levels (`0x552230`, as `CreateNPC`'s), at
/// most 300. Each creature takes it through [`filled_level`].
pub fn fill_level(
    values: &SpawnValues,
    hero: u32,
    played: Played,
    rules: &Rules,
    dice: &mut impl Dice,
) -> u32 {
    let values = &rules.raised(values);
    let level = if hero >= values.lowest {
        hero
    } else {
        values.lowest.min(values.highest)
    };
    let moved = match level {
        0..6 => level + dice.below(2),
        6..30 => (level + averaged(4, dice)).saturating_sub(1),
        30..90 => (level + averaged(6, dice)).saturating_sub(2),
        90..250 => (level + averaged(10, dice)).saturating_sub(3),
        _ => level,
    };
    played_level(moved, played, rules).min(FILLS_MOST)
}

/// Two rolls below `n` averaged, whole (`(rand() % n + rand() % n)/2`).
fn averaged(n: u32, dice: &mut impl Dice) -> u32 {
    let first = dice.below(n);
    (first + dice.below(n)) / 2
}

/// The level that a fill's creature of type `creature`, a horse or not, takes from its run's,
/// `level` ([`fill_level`]; `0x47E7C0`): one or two more on a dungeon's sector, `dungeon`, by a
/// roll of its own (`rand() % 2`, #570), then as the level's setter holds it as the creature
/// maker sets it ([`held_level`]), at most the highest of its sector's levels, `values`. A boss's
/// or a champion's is its rank's instead ([`Rank::level`]), which rolls nothing here.
pub fn filled_level(
    level: u32,
    dungeon: bool,
    values: &SpawnValues,
    (creature, horse): (u32, bool),
    rules: &Rules,
    dice: &mut impl Dice,
) -> u32 {
    let level = if dungeon {
        level + 1 + dice.below(2)
    } else {
        level
    };
    held_level(level, Some(values), creature, horse, rules)
}

/// What raises the level of a creature that `CreateNPC` makes once its sector's levels hold it
/// (`0x482510`, at `0x484714`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raise {
    /// A horse (`Creature.pak` class 4, `0x4266F0`): by an eighth of the level of the hero's
    /// skill 22 (`0x582450`; **hypothesis**: riding).
    Horse { riding: u32 },
    /// Any other creature: by the survival counter, through the difficulty's scaling of the levels
    /// (`0x552230`).
    Played(Played),
}

/// The level that `CreateNPC` gives a creature of type `creature` of a record without a level of
/// its own (`0x482510`, from `0x48459F`; docs/re/spawning.md, "`CreateNPC`'s level"): the hero's,
/// `hero`, held within the levels of the creature's sector, `values`, where it has both: their
/// lowest below them, their highest above, else the hero's or one more by a roll (`rand() % 2`);
/// then raised by `raise`, and held by the level's setter ([`held_level`], at `0x48475B`): a
/// horse's at most 250, any other's at most its sector's highest.
pub fn scripted_level(
    values: Option<&SpawnValues>,
    hero: u32,
    raise: Raise,
    creature: u32,
    rules: &Rules,
    dice: &mut impl Dice,
) -> u32 {
    let raised = values.map(|values| rules.raised(values));
    let level = match raised
        .as_ref()
        .filter(|values| values.lowest > 0 && values.highest > 0)
    {
        Some(values) if hero < values.lowest => values.lowest,
        Some(values) if hero > values.highest => values.highest,
        Some(_) => hero + dice.below(2),
        None => hero,
    };
    match raise {
        Raise::Horse { riding } => held_level(level + riding / 8, values, creature, true, rules),
        Raise::Played(played) => held_level(
            played_level(level, played, rules),
            values,
            creature,
            false,
            rules,
        ),
    }
}

/// The level tag `0x1F` of a `CreateNPC` record that makes its creature a boss of the marker
/// level 1 (`0x4843C9`).
pub const BOSS_TAG: u32 = 1000;

/// The type whose level the level's setter holds at 300 wherever it stands (`0x565473`).
const AT_MOST_300: u32 = 701;

/// The highest level the level's setter leaves a horse (`0x56550C`).
const HORSES_MOST: u32 = 250;

/// The level that the level's setter (`0x564D60`, docs/re/spawning.md, "The level's setter")
/// leaves a creature of type `creature`, a horse or not, set to `level` without its scaling, as
/// `CreateNPC` and the creature maker set it (`0x48475B`, `0x549500`), and with it on bronze,
/// where the scaling keeps it: a horse's at most 250 (`0x4266F0`); any other's at most the
/// highest level of its sector, `values`, plus the difficulty's `LevelKap` (0 on bronze), or
/// that addition alone where the sector has no highest, 300 for the type 701: 0 on bronze in a
/// sector without levels, as the original leaves it (#2870). A boss's or a champion's hold, raised
/// by `LevelUpBoss` or `LevelUpChamp` and
/// none for a big type, is [`Rank::level`]'s: the setter holds a creature before it is ranked.
pub fn held_level(
    level: u32,
    values: Option<&SpawnValues>,
    creature: u32,
    horse: bool,
    rules: &Rules,
) -> u32 {
    if horse {
        return level.min(HORSES_MOST);
    }
    level.min(most_level(values, creature, rules))
}

/// The highest level that the level's setter leaves a creature of type `creature` that is no
/// horse, of a sector of `values`, before its rank's raise ([`held_level`]).
fn most_level(values: Option<&SpawnValues>, creature: u32, rules: &Rules) -> u32 {
    if creature == AT_MOST_300 {
        300
    } else {
        values.map_or(0, |values| values.highest) + rules.ranks.cap
    }
}

/// The level that `CreateNPC` gives a creature of type `creature` of a record with the level tag
/// `0x1F`, `tag` (`0x482510`, from `0x4843C2`; docs/re/spawning.md, "`CreateNPC`'s level"), or none
/// for 0, a record without one, whose creature takes [`scripted_level`]'s. For [`BOSS_TAG`], a
/// boss's marker level 1 ([`Rank::of_tag`]), which [`Rank::level`] then levels as a fill's boss.
/// For any other, that level as the level's setter takes it, without the hero's, the sector's
/// lowest or the survival counter: raised by the difficulty's `OffLevel`, through its scaling of
/// the levels with a survival counter of 0, both of which keep it on bronze, then held
/// ([`held_level`], `0x564D60`).
pub fn tagged_level(
    tag: u32,
    values: Option<&SpawnValues>,
    creature: u32,
    horse: bool,
    rules: &Rules,
) -> Option<u32> {
    match tag {
        0 => None,
        BOSS_TAG => Some(1),
        level => Some(held_level(
            played_level(level + rules.ranks.off, Played::default(), rules),
            values,
            creature,
            horse,
            rules,
        )),
    }
}

/// The level that the hero of level `hero` gives a follower of its hire, of rank `rank` and type
/// `creature`, big or not, standing in a sector of `values` (`sdk_HIRE`'s second setting,
/// `0x54D14C`), and that the hero's own setting of its level gives each follower it keeps whose
/// level is below the hero's scaled (the level's setter `0x564D60` at its end; read 2026-11-18 for
/// #2896): the hero's level scaled by the difficulty with a survival counter of 0 (`0x552230(L,
/// 0)`), held as the setter holds the follower ([`Rank::held`]) by its own sector's highest and the
/// difficulty's `LevelKap`. **Seen**: a Seraphim of level 15 hired a creature of level 2 at her
/// start on bronze, which then stood at its sector's 4.
pub fn follower_level(
    hero: u32,
    (rank, creature, big): (Rank, u32, bool),
    values: Option<&SpawnValues>,
    rules: &Rules,
) -> u32 {
    rank.held(follower_scale(hero, rules), values, creature, big, rules)
}

/// The hero's level `hero` scaled by the difficulty with a survival counter of 0 (`0x552230(L,
/// 0)`), which a follower kept below it rises toward ([`follower_level`]).
pub fn follower_scale(hero: u32, rules: &Rules) -> u32 {
    played_level(hero, Played::default(), rules)
}

/// A level `level` scaled by the difficulty and raised by the survival counter (`0x552230`,
/// docs/re/ spawning.md): `⌊L·(1 + (P + x)/100) + B + 0.5⌋`, at least 1, with `P` and `B` the
/// difficulty's `OffLevelProz` and `BaseOffLevel` (0 and 0 on bronze) and `x` the per cent of
/// `played` ([`Played::per_cent`]): one more per cent of the level from 15 minutes on, five from
/// 121 minutes, and the difficulty's factor truncated more where the hero wears six pieces of set
/// 28.
fn played_level(level: u32, played: Played, rules: &Rules) -> u32 {
    let [offset, per_cent] = rules.scale.map(f64::from);
    let x = f64::from(played.per_cent());
    let scaled = f64::from(level) * (1.0 + (per_cent + x) * f64::from(0.01_f32)) + offset + 0.5;
    whole_f64(scaled.max(1.0))
}

/// The most health of a creature of `Creature.pak`'s base bytes `base` and level `level`
/// (`0x5658F0`): with `a` and `b` the bytes 0 and 3, `S = a + b + (L − 1)a/10 + (L − 1)b/10` truncated
/// and `g = 1.5 + G · max(0, 60 − a − b)`, `⌊S^g · (a0 + a3)/S · 10/31⌋`, 100 for 0, times the
/// level's factor of a creature not a hero and the difficulty's (`rules`); the attributes `a0`
/// and `a3` are `S`'s two terms, without extra points or items' bonuses, so that the most is
/// `⌊S^g · 10/31⌋` (#408); the 100 for 0 comes before the factors, so a most that they take
/// below 1 is 0 (#417), which no creature of `Creature.pak` reaches, the least of its attributes
/// 0 and 3 together being 7 (type 135); raised by its skill 10 before the factors (`skills`,
/// [`hero_health`], #498); a boss's or a champion's by its rank's factor `rank` ([`Rank::health`])
/// after the skill and before the 100 for 0 and the level's factor, each taken whole (#579).
/// Without items ([`most_health_held`], #1365).
pub fn most_health(
    base: [u8; 6],
    level: u32,
    skills: &[(u8, u32)],
    rank: f32,
    rules: &Rules,
) -> u32 {
    let level_f32 = f32::from(u16::try_from(level).unwrap_or(u16::MAX));
    health_of(
        base,
        level,
        health_raise(skills, rules),
        rank,
        f64::from(rules.level_factor(level_f32)) * f64::from(rules.factor),
    )
}

/// The most health of a hero of `Creature.pak`'s base bytes `base` and level `level`
/// (`0x5658F0`): as a creature's, without the factors of a creature not a hero, raised by its
/// skill 10's per cent of the curve `HP…VW` (`skills`, `0x566070`) and taken whole (#492).
pub fn hero_health(base: [u8; 6], level: u32, skills: &[(u8, u32)], rules: &Rules) -> u32 {
    health_of(base, level, health_raise(skills, rules), 1.0, 1.0)
}

/// [`hero_health`] of a hero of `base` holding `holds`: its `a0` and `a3` raised by its spent
/// points (`e_i`, #1522) and by its items' and sets' bonuses to them ([`health_points`],
/// #1365), the base's sum `S` not.
pub fn hero_health_held(
    base: &Base,
    level: u32,
    holds: &Holds,
    skills: &[(u8, u32)],
    rules: &Rules,
) -> u32 {
    let points = health_points(base, level, holds);
    health_spent(
        base.attributes,
        points,
        level,
        health_raise(skills, rules),
        1.0,
        1.0,
    )
}

/// [`most_health`] of a creature of `base` holding `holds`: its `a0` and `a3` raised by its
/// items' bonuses to them ([`health_points`], #1365), the base's sum `S` not.
pub fn most_health_held(
    base: &Base,
    level: u32,
    holds: &Holds,
    skills: &[(u8, u32)],
    rank: f32,
    rules: &Rules,
) -> u32 {
    let level_f32 = f32::from(u16::try_from(level).unwrap_or(u16::MAX));
    health_spent(
        base.attributes,
        health_points(base, level, holds),
        level,
        health_raise(skills, rules),
        rank,
        f64::from(rules.level_factor(level_f32)) * f64::from(rules.factor),
    )
}

/// The points by which a creature of `base` at level `level` holding `holds` has its attributes
/// `a0` and `a3` above its base's grown by the level, which its most health takes over the
/// base's sum `S` (`0x5658F0` reads the stats' `+0x10` and `+0x16`): its spent points and its
/// items' and sets' bonuses to them (815 and 818), as the recomputation `0x5796A0` raises the
/// attributes before it computes the most health, each held at 0 and above (#1365).
fn health_points(base: &Base, level: u32, holds: &Holds) -> f64 {
    let (_, a) = regeneration_values(base, level, holds);
    let grown = |i: usize| grown_by(u32::from(base.attributes[i]), level);
    f64::from(a[0]) + f64::from(a[3]) - f64::from(grown(0) + grown(3))
}

/// The skill 10's per cent of the curve `HP…VW` for a most health (`0x5658F0`): of its first
/// slot, at its level, as the x87 unit computes it at 53 bits and keeps it, not stored as a
/// float ([`per_cent`], #598); none without the skill.
fn health_raise(skills: &[(u8, u32)], rules: &Rules) -> Option<f64> {
    skills
        .iter()
        .find(|&&(skill, _)| skill == 10)
        .map(|&(_, at)| per_cent(rules.curves.health, at))
}

/// The factor of the health's exponent by the base (the float at `0x891298`, a little under 0.004).
const HEALTH_EXPONENT: f32 = 0.003_996_323_3;

/// The most health of `base` at `level`, times `rank` and then `factor` (`0x5658F0`), in double
/// precision as the client's FPU computes it: the exponent's factor a float, the rest doubles.
fn health_of(base: [u8; 6], level: u32, raise: Option<f64>, rank: f32, factor: f64) -> u32 {
    health_spent(base, 0.0, level, raise, rank, factor)
}

/// [`health_of`] with `spent` points added to `a0 + a3`.
fn health_spent(
    base: [u8; 6],
    spent: f64,
    level: u32,
    raise: Option<f64>,
    rank: f32,
    factor: f64,
) -> u32 {
    let (a, b) = (f64::from(base[0]), f64::from(base[3]));
    // `(L − 1)·a/10` as the original's integers divide it, truncated toward 0 (#2870).
    let l = f64::from(level) - 1.0;
    let (a0, a3) = (a + (l * a / 10.0).trunc(), b + (l * b / 10.0).trunc());
    let s = a0 + a3;
    let g = 1.5 + f64::from(HEALTH_EXPONENT) * (60.0 - a - b).max(0.0);
    // A base without the attributes 0 and 3 gives nothing, and so 100.
    let most = if s > 0.0 {
        (s.powf(g) * ((a0 + a3 + spent) / s) * (10.0 / 31.0)).trunc()
    } else {
        0.0
    };
    // The skill 10's raise `m·v·0.01 + m`, 0.01 the float a little below it, at 53 bits and taken
    // whole, before the 100 for 0 and the factors (#598).
    let most = match raise {
        Some(per_cent) => (most * per_cent * HUNDREDTH + most).trunc(),
        None => most,
    };
    // A boss's or a champion's factor, taken whole, before the 100 for 0 and the level's factor.
    let most = if rank == 1.0 {
        most
    } else {
        (most * f64::from(rank)).trunc()
    };
    let most = if most <= 0.0 { 100.0 } else { most };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a health, whole and not negative, far below the integers' range"
    )]
    let most = (most * factor).floor() as u32;
    most
}

#[cfg(test)]
mod tests {
    use opensacred_data::tables::{BalanceValue, BalanceVariable};

    use super::*;
    use crate::spawning::Rng;

    #[test]
    fn a_traps_factor_takes_the_skills_2_and_26_and_the_third_attribute_with_its_points() {
        let rules = Rules::default();
        // The skill 26's curve, `BA…`: 6 at its first level, on toward 2·100 − 6.
        assert_eq!(rules.lore_curve(26, 1), Some(6.0));
        assert!(
            rules
                .lore_curve(26, 50)
                .is_some_and(|at| at > 6.0 && at < 194.0)
        );
        assert_eq!(rules.lore_curve(27, 1), None);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        // No skill: `1 + (e2 + a2)/200`, the spent points added again.
        assert!(near(rules.trap_factor(&[], (30.0, 0)), 1.15));
        assert!(near(rules.trap_factor(&[], (30.0, 5)), 1.175));
        // The skills 2 and 26 at their first levels: `(12 + 6)·0.01`.
        assert!(near(
            rules.trap_factor(&[(2, 1), (26, 1)], (30.0, 5)),
            1.355
        ));
        assert!(near(rules.trap_factor(&[(26, 1)], (0.0, 0)), 1.06));
        assert!(near(rules.trap_factor(&[(2, 1)], (0.0, 0)), 1.12));
        // The balance's `BAoff`, read in place of the original's 6.
        let balance = Balance {
            variables: vec![BalanceVariable {
                name: "BAoff".to_owned(),
                offset: 0,
                value: BalanceValue::F32(9.0),
            }],
            ..Balance::default()
        };
        let read = Rules::at(Some(&balance), Difficulty::Bronze);
        assert_eq!(read.lore_curve(26, 1), Some(9.0));
    }

    #[test]
    fn two_weapons_strike_each_hit_at_half_the_share() {
        // Two hits of a half, the damage of both weapons once a strike (`0x4EA3F0`, #2748).
        let two = Holds {
            class: TWO_WEAPONS_CLASS,
            two: true,
            ..Holds::default()
        };
        assert!((two.share() - 0.5).abs() < f32::EPSILON);
        assert!((Holds::default().share() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_disarmed_creature_keeps_a_fifth_of_its_attack_and_its_terror_rolls_by_the_levels() {
        let combat = Combat {
            attack: 100.0,
            defence: 90.0,
            damage: [[0.0; 2]; 4],
            resistance: [50.0, 10.0, 10.0, 10.0],
            damping: [0; 4],
            speed: 140.0,
            pace: 130.0,
            multipliers: [1.0; 4],
            resistance_factors: [1.0; 4],
            spells: [1.0; 4],
            cast: CAST_SPEED,
            attributes: [41.0, 20.0, 30.0, 33.0, 10.0, 10.0],
            attack_factor: 1.0,
            defence_factor: 1.0,
        };
        let kept = disarmed(combat);
        assert!((kept.attack - 20.0).abs() < 1e-4 && (kept.defence - 30.0).abs() < 1e-4);
        assert!((kept.resistance[0] - 10.0).abs() < 1e-4 && kept.resistance[1] == 10.0);
        assert_eq!(kept.attributes, [20.0, 20.0, 30.0, 16.0, 10.0, 10.0]);
        // A hero of level 20 disarms one of level 15 where the roll falls below 5.
        assert!(terror_disarms(20, 15, 4) && !terror_disarms(20, 15, 5));
        assert!(!terror_disarms(10, 15, 0));
    }

    #[test]
    fn the_terror_kills_by_a_share_of_the_heros_level_on_bronzes_scale() {
        let bronze = Rules::at(None, Difficulty::Bronze);
        let niobium = Rules::at(None, Difficulty::Niobium);
        // Without the effect, none; of 10 on bronze at level 20, ⌊25 + 10 + 0.5⌋ = 35 per cent of
        // 20, rounded, the float 0.01 just below a hundredth: 7.
        assert_eq!(bronze.terror_threshold(0.0, 200), 0);
        assert_eq!(bronze.terror_threshold(10.0, 20), 7);
        assert_eq!(bronze.terror_threshold(10.0, 200), 70);
        assert_eq!(bronze.terror_threshold(10.0, 400), 100);
        // On niobium ⌊25/2.34 + 10.5⌋ = 21 per cent.
        assert_eq!(niobium.terror_threshold(10.0, 20), 4);
        // The base that the list of the bonuses tells (#3100): 25 on bronze, 25/2.34 rounded,
        // 11, on niobium.
        assert_eq!(bronze.terror_base(), 25);
        assert_eq!(niobium.terror_base(), 11);
        // Within 800, within 400 walking; the bronze level at most the threshold; none of the big,
        // the bosses and champions, or those a script holds.
        assert!(terrifies(
            7,
            7,
            (799.0, false, false),
            (false, false, false)
        ));
        assert!(!terrifies(
            7,
            8,
            (100.0, false, false),
            (false, false, false)
        ));
        assert!(!terrifies(
            7,
            1,
            (800.0, false, false),
            (false, false, false)
        ));
        assert!(!terrifies(
            7,
            1,
            (401.0, true, false),
            (false, false, false)
        ));
        assert!(terrifies(7, 1, (400.0, true, false), (false, false, false)));
        assert!(!terrifies(
            7,
            1,
            (100.0, false, false),
            (true, false, false)
        ));
        assert!(!terrifies(
            7,
            1,
            (100.0, false, false),
            (false, true, false)
        ));
        assert!(!terrifies(
            7,
            1,
            (100.0, false, false),
            (false, false, true)
        ));
        assert!(!terrifies(
            0,
            1,
            (100.0, false, false),
            (false, false, false)
        ));
        // None while the hero lies knocked down (#3079).
        assert!(!terrifies(
            7,
            1,
            (100.0, false, true),
            (false, false, false)
        ));
    }

    #[test]
    fn a_dragons_fire_on_the_ground_burns_by_its_level_and_its_skill_2() {
        let rules = Rules::default();
        // The level 10 without the skill 2: 2 and 2.5 times 19, truncated.
        assert_eq!(rules.ground_fire_damages(10, 0), [38.0, 47.0, 0.0, 0.0]);
        let skilled = rules.ground_fire_damages(10, 5);
        assert!(skilled[0] > 38.0 && skilled[1] > 47.0, "{skilled:?}");
    }

    #[test]
    fn a_spit_strikes_by_its_spitters_level_dexterity_and_skill_2() {
        let rules = Rules::default();
        // A giant spider of level 20, its dexterity 100 and no skill 2: 1·20·1.5 physical and
        // 5·20·1.5 poison.
        assert_eq!(
            rules.spit_damages(55, 20, (100.0, 0)),
            [30.0, 0.0, 0.0, 150.0]
        );
        // The eiterblume's times 0.8, its spinneling's times 0.5, truncated.
        assert_eq!(rules.spit_damages(186, 7, (0.0, 0)), [5.0, 0.0, 0.0, 28.0]);
        assert_eq!(rules.spit_damages(333, 7, (0.0, 0)), [3.0, 0.0, 0.0, 17.0]);
        // The weapon lore raises it by its curve, 12 % at its level 1, the float 0.01 making the
        // poison's 56 fall just short.
        assert_eq!(rules.spit_damages(55, 10, (0.0, 1)), [11.0, 0.0, 0.0, 55.0]);
    }

    #[test]
    fn a_dryad_ghost_strikes_by_its_dummys_skill_2_at_the_level_0() {
        let rules = Rules::default();
        // 2 and 2.5 times 9, truncated.
        assert_eq!(rules.dryad_ghost_damages(0), [18.0, 22.0, 0.0, 0.0]);
        let skilled = rules.dryad_ghost_damages(5);
        assert!(skilled[0] > 18.0 && skilled[1] > 22.0, "{skilled:?}");
    }

    #[test]
    fn the_exchange_costs_nothing_below_two_runes_and_the_balances_price_above() {
        // `lotto2` to `lotto4` of GOG 2.28's balance (seen: 100 and 2,000 taken).
        let rules = Rules::default();
        assert_eq!(
            [0, 1, 2, 3, 4, 5].map(|n| rules.exchange_price(n)),
            [0, 0, 100, 500, 2_000, 0]
        );
    }

    #[test]
    fn a_held_heros_foe_stands_off_by_the_balances_chance() {
        // 20 in 1,000 of GOG 2.28's balance, read from its `SleepIdleSetIdleChance`.
        assert_eq!(Rules::default().stands_off(), 20);
        let balance = Balance {
            variables: vec![BalanceVariable {
                name: "SleepIdleSetIdleChance".to_owned(),
                offset: 0,
                value: BalanceValue::I32(35),
            }],
            ..Balance::default()
        };
        let read = Rules::at(Some(&balance), Difficulty::Bronze);
        assert_eq!(read.stands_off(), 35);
    }

    #[test]
    fn a_type_without_a_record_is_made_as_the_originals_crab() {
        let crab = recordless(163);
        assert_eq!((crab.class, crab.flags, crab.speed), (0, 0, [100, 200]));
        let base = Base::of(&crab);
        assert_eq!(base.attributes, [25, 15, 20, 20, 10, 5]);
        assert_eq!(base.skills, [0; 8]);
        // Seen in the original (#603): at level 1, without a skill, `A` 22.5 and `D` 21 times 1,
        // its attack speed 140, its physical damage 8.375 to 11 and its resistances 1.59, 1.18,
        // 0.59 and 0.8 before their multipliers, 1.3395, 1.1600, 1.1600, 1.1400 and 1.1723.
        let values = combat(&base, 1, Holds::default(), &[], &Rules::default());
        assert_eq!(
            (values.attack, values.defence, values.speed),
            (22.5, 21.0, 140.0)
        );
        let near = |a: f32, b: f32| (a - b).abs() < 0.001;
        assert!(near(values.damage[0][0], 8.375 * 1.339_452_2), "{values:?}");
        assert!(near(values.damage[0][1], 11.0 * 1.339_452_2), "{values:?}");
        assert!(
            near(values.resistance[0], 1.590_909_1 * 1.160_027_5),
            "{values:?}"
        );
        assert!(near(values.resistance[3], 0.8 * 1.172_337_3), "{values:?}");
    }

    #[test]
    fn the_most_health_grows_with_the_level_by_the_originals_formula() {
        let rules = Rules::default();
        // b0 20, b3 15: S = 35, g = 1.5 + G · 25, about 1.6; ⌊35^g · 10/31⌋.
        let base = [20, 0, 10, 15, 0, 0];
        let g = 1.5 + f64::from(HEALTH_EXPONENT) * 25.0;
        let expected = (35.0_f64.powf(g) * 10.0 / 31.0).floor();
        assert_eq!(f64::from(most_health(base, 1, &[], 1.0, &rules)), expected);
        assert!(most_health(base, 10, &[], 1.0, &rules) > most_health(base, 1, &[], 1.0, &rules));
        // The wolf's base, as a hero's type, at the levels 1, 10 and 100, as the original's
        // `0x5658F0` gives them (the oracle's vectors, #363, #408).
        let wolf = [8, 10, 18, 13, 0, 1];
        assert_eq!(hero_health(wolf, 1, &[], &Rules::default()), 49);
        assert_eq!(hero_health(wolf, 10, &[], &Rules::default()), 139);
        assert_eq!(hero_health(wolf, 100, &[], &Rules::default()), 2588);
        // A base that gives nothing gives 100.
        assert_eq!(most_health([0; 6], 1, &[], 1.0, &rules), 100);
        // A most of 1 that a level's factor of 0.75 takes below 1 is 0, as the original's (#417).
        let weak = Rules {
            points: vec![(1.0, 0.75), (4.0, 0.8)],
            ..Rules::default()
        };
        assert_eq!(hero_health([1; 6], 1, &[], &Rules::default()), 1);
        // The skill 10 at level 1 raises it by `HPoffVW`, 4 %, taken whole: the Dwarf's 133 to
        // the original's 138 (#492).
        let dwarf = [26, 18, 25, 24, 0, 8];
        let rules = Rules::default();
        assert_eq!(hero_health(dwarf, 1, &[], &rules), 133);
        assert_eq!(hero_health(dwarf, 1, &[(10, 1), (3, 1)], &rules), 138);
        // An NPC's too, before the factors of a creature not a hero (#498): a horse's skill 10 of
        // level 3 at level 9 raises its most by 13.7 %.
        let horse = [30, 0, 20, 30, 0, 0];
        let (with, without) = (
            most_health(horse, 9, &[(10, 3)], 1.0, &rules),
            most_health(horse, 9, &[], 1.0, &rules),
        );
        let raise = 1.0 + f64::from(curve(rules.curves.health, 3)) / 100.0;
        assert!(near(curve(rules.curves.health, 3), 13.692));
        assert!(f64::from(with) > f64::from(without) * (raise - 0.01));
        assert!(f64::from(with) < f64::from(without) * (raise + 0.01));
        assert_eq!(most_health([1; 6], 1, &[], 1.0, &weak), 0);
    }

    #[test]
    fn the_skill_10_raises_the_most_health_at_53_bits_by_the_float_hundredth() {
        // The type 557 (base 10 and 20) at level 82: the most 2,850, its skill 10 of level 27 a
        // per cent of 90.2105…, which raises it to exactly 5,421 in real numbers; the original
        // keeps the per cent on the x87 unit and multiplies by the float 0.01, a little below a
        // hundredth, so 5,420.99994 and 5,420, where a float's sum 1 + v/100 gave 5,421 (#598).
        let rules = Rules::default();
        let base = [10, 20, 15, 20, 0, 10];
        assert_eq!(hero_health(base, 82, &[], &rules), 2850);
        assert_eq!(hero_health(base, 82, &[(10, 27)], &rules), 5420);
        // Of its first slot of the skill 10 alone.
        assert_eq!(hero_health(base, 82, &[(10, 27), (10, 3)], &rules), 5420);
    }

    #[test]
    fn a_bosss_factor_comes_before_the_levels_each_taken_whole() {
        // The boss 577 of 55,39 at level 3 (base 19 and 10): the curve gives 98, the boss's 2.5
        // makes 245 and the level's 0.8 on bronze 196, the original's; the level's factor first
        // would give 78 and then 195 (#579).
        let rules = Rules {
            points: vec![
                (1.0, 0.75),
                (4.0, 0.8),
                (10.0, 0.9),
                (20.0, 1.0),
                (35.0, 1.1),
            ],
            ..Rules::default()
        };
        let boss = [19, 20, 20, 10, 0, 15];
        assert_eq!(most_health(boss, 3, &[], 1.0, &rules), 78);
        assert_eq!(most_health(boss, 3, &[], 2.5, &rules), 196);
        // A factor that takes the most to 0 gives 100 before the level's factor, as 0 does.
        assert_eq!(most_health([0; 6], 3, &[], 2.5, &rules), 80);
    }

    #[test]
    fn an_attack_at_range_weakens_with_the_distance() {
        let rules = Rules::default();
        assert_eq!(range_factor(0.0, &rules), 1.0);
        assert_eq!(range_factor(250.0, &rules), 1.0);
        assert!((range_factor(625.0, &rules) - 0.875).abs() < 1e-6);
        assert!((range_factor(999.0, &rules) - 0.750_333).abs() < 1e-5);
        // From 1,000 a quarter, a jump from three quarters.
        assert_eq!(range_factor(1000.0, &rules), 0.25);
        assert_eq!(range_factor(1500.0, &rules), 0.25);
        // From a horse it is divided by the skills 7 and 22: ⌊3/2⌋ + 0 = 1 by 3, 1 + 3 = 4 by 2,
        // 2 + 5 = 7 by 1.6, 0 + 8 by 1.
        assert_eq!(mounted_range_divisor(3, 0), 3.0);
        assert_eq!(mounted_range_divisor(3, 3), 2.0);
        assert_eq!(mounted_range_divisor(4, 5), 1.6);
        assert_eq!(mounted_range_divisor(0, 8), 1.0);
    }

    #[test]
    fn the_level_factor_takes_the_level_whole_between_its_points() {
        let rules = Rules {
            points: vec![
                (1.0, 0.75),
                (4.0, 0.8),
                (10.0, 0.9),
                (20.0, 1.0),
                (35.0, 1.1),
            ],
            ..Rules::default()
        };
        // Between 1 and 4: 0.75 + L · 0.05/3, the level whole.
        assert!((rules.level_factor(1.0) - (0.75 + 0.05 / 3.0)).abs() < 1e-6);
        assert!((rules.level_factor(20.0) - (0.9 + 20.0 * 0.1 / 10.0)).abs() < 1e-6);
        // Above the last point, the last segment's line goes on: 1.0 + L · 0.1/15, as the
        // original's (the oracle's vectors, #363, #418): 1.4 at level 60, 2.44 at 216.
        assert!((rules.level_factor(40.0) - (1.0 + 40.0 * 0.1 / 15.0)).abs() < 1e-6);
        assert!((rules.level_factor(60.0) - 1.4).abs() < 1e-6);
        assert!((rules.level_factor(216.0) - 2.44).abs() < 1e-5);
        // Without two points, 1.
        assert_eq!(Rules::default().level_factor(60.0), 1.0);
    }

    #[test]
    fn the_items_attributes_count_once_in_the_multipliers_attributes_parts() {
        let rules = Rules::default();
        let wolf = a_wolf();
        let with = |bonus: Option<(u32, i16)>| {
            let mut item = ItemValues::default();
            if let Some((effect, value)) = bonus {
                item.bonuses[0] = Bonus {
                    condition: 0,
                    effect,
                    value,
                };
            }
            let holds = Holds {
                items: vec![item],
                ..Holds::default()
            };
            combat_with(&wolf, 10, holds, &[], &[], &rules)
        };
        let plain = with(None);
        // An item's endurance of 6 (817): every resistance's factor by 6 over its divisor, and the
        // poison's damage by 6 over its own.
        let enduring = with(Some((817, 6)));
        for kind in 0..KINDS {
            let raised = enduring.resistance_factors[kind] - plain.resistance_factors[kind];
            assert!((raised - 6.0 / rules.resistance_divisors[kind]).abs() < 1e-5);
        }
        let poison = enduring.multipliers[3] - plain.multipliers[3];
        assert!((poison - 6.0 / rules.damage_divisors[3]).abs() < 1e-5);
        assert!((enduring.multipliers[0] - plain.multipliers[0]).abs() < 1e-6);
    }

    #[test]
    fn a_mount_weighs_the_attack_by_the_riding_skill() {
        let rules = Rules::default();
        let wolf = a_wolf();
        let with = |mounted: bool, skills: &[(u8, u32)]| {
            let holds = Holds {
                mounted,
                ..Holds::default()
            };
            combat_with(&wolf, 10, holds, skills, &[], &rules)
        };
        let plain = with(false, &[]);
        let whole = |value: f64| to_f32(whole_f64(value));
        // Without the skill 67.5 hundredths, at 30 a hundred and a half.
        let factor = |riding: u32| stored((per_cent(rules.riding, riding + 1) + 0.5) * HUNDREDTH);
        assert!((factor(0) - 0.675).abs() < 1e-6 && (factor(30) - 1.005).abs() < 1e-6);
        assert_eq!(
            with(true, &[]).attack,
            whole(f64::from(plain.attack) * f64::from(factor(0)))
        );
        assert_eq!(
            with(true, &[(RIDING, 30)]).attack,
            whole(f64::from(plain.attack) * f64::from(factor(30)))
        );
        // On foot the skill weighs nothing; the defence never.
        assert_eq!(with(false, &[(RIDING, 30)]).attack, plain.attack);
        assert_eq!(with(true, &[]).defence, plain.defence);
    }

    /// A wolf (512) and a goblin warrior (76) of `Creature.pak`, as far as their fight goes.
    #[test]
    fn the_effects_change_the_stats_after_the_items_and_before_the_skills() {
        let rules = Rules::default();
        let wolf = a_wolf();
        let with = |effects: &[Effect], skills: &[(u8, u32)]| {
            combat_with(&wolf, 10, Holds::default(), skills, effects, &rules)
        };
        let plain = with(&[], &[]);
        let whole = |value: f64| to_f32(whole_f64(value));
        // `A`'s multiplier plus 0.25, then the skill 8's per cent on it.
        let raised_attack = with(&[Effect::new(effects::ATTACK, 0.25)], &[]);
        assert_eq!(raised_attack.attack, whole(f64::from(plain.attack) * 1.25));
        let trained = with(&[Effect::new(effects::ATTACK, 0.25)], &[(8, 1)]);
        let times = raised(1.25, curve(rules.curves.attack, 1));
        assert_eq!(
            trained.attack,
            whole(f64::from(plain.attack) * f64::from(times))
        );
        // `D`'s multiplier held at 0.01, and times 100 over a value.
        let low = with(&[Effect::new(effects::DEFENCE, -5.0)], &[]);
        assert_eq!(
            low.defence,
            whole(f64::from(plain.defence) * f64::from(0.01_f32))
        );
        let shielded = with(&[Effect::new(effects::SHIELDS, 50.0)], &[]);
        assert_eq!(shielded.defence, whole(f64::from(plain.defence) * 2.0));
        assert_eq!(with(&[Effect::new(effects::SHIELDS, 0.0)], &[]), plain);
        // A kind's damage multiplier, by its id or by the whole value of 33; the others' stay.
        let fiercer = with(&[Effect::new(4, 0.5)], &[]);
        let by_whole = with(
            &[Effect {
                whole: 1,
                ..Effect::new(effects::DAMAGE_OF, 0.5)
            }],
            &[],
        );
        assert_eq!(fiercer, by_whole);
        assert_eq!(fiercer.damage[0], plain.damage[0]);
        assert!(fiercer.damage[1][1] >= plain.damage[1][1]);
        // A resistance plus its value before its multiplier.
        let resisting = with(&[Effect::new(effects::RESISTANCE, 10.0)], &[]);
        assert!(resisting.resistance[0] > plain.resistance[0] + 10.0);
        assert_eq!(resisting.resistance[1..], plain.resistance[1..]);
        // The fire damage's ends plus the whole value: a wolf's 0 to some.
        let burning = with(
            &[Effect {
                whole: 5,
                ..Effect::new(effects::FIRE, 0.0)
            }],
            &[],
        );
        assert_eq!(plain.damage[1], [0.0, 0.0]);
        assert!(burning.damage[1][0] > 5.0 && burning.damage[1][0] == burning.damage[1][1]);
        // The attack speed and the pace times a value, truncated, held at 220; less a whole value.
        assert_eq!((plain.speed, plain.pace), (140.0, 130.0));
        let quick = with(&[Effect::new(effects::QUICKENS, 1.5)], &[]);
        assert_eq!((quick.speed, quick.pace), (210.0, 195.0));
        let quicker = with(
            &[
                Effect::new(effects::SPEEDS, 1.5),
                Effect::new(effects::QUICKENS, 1.5),
            ],
            &[],
        );
        assert_eq!((quicker.speed, quicker.pace), (220.0, 292.0));
        let slow = with(
            &[Effect {
                whole: 20,
                ..Effect::new(effects::SLOWS, 0.0)
            }],
            &[],
        );
        assert_eq!((slow.speed, slow.pace), (120.0, 110.0));
        // The items' attack speed (811) is in the speed that the effects change.
        let mut bonuses = [Bonus::default(); BONUSES];
        bonuses[0] = Bonus {
            condition: 0,
            effect: 811,
            value: 10,
        };
        let quick_blade = Holds {
            items: vec![ItemValues {
                bonuses,
                ..ItemValues::default()
            }],
            ..Holds::default()
        };
        let slowed = |effects: &[Effect]| {
            combat_with(&wolf, 10, quick_blade.clone(), &[], effects, &rules).speed
        };
        assert_eq!(slowed(&[]), 150.0);
        assert_eq!(
            slowed(&[Effect {
                whole: 20,
                ..Effect::new(effects::SLOWS, 0.0)
            }]),
            130.0
        );
        // The ids the recomputation does not follow change nothing.
        assert_eq!(
            with(&[Effect::new(34, 9.0), Effect::new(40, 1.0)], &[]),
            plain
        );
    }

    #[test]
    fn the_effects_raise_the_regeneration_and_the_arts_speeds() {
        let rules = Rules::default();
        let base = Base {
            attributes: [0, 0, 0, 22, 0, 0],
            ..Base::default()
        };
        // 44 times 1.5, then the skill 10's per cent on it.
        let effect = [Effect::new(effects::REGENERATION, 0.5)];
        assert_eq!(regeneration_with(&base, 1, &[], &effect, &rules), 66.0);
        let skill = curve(rules.curves.regeneration, 1) / 100.0;
        assert_eq!(
            regeneration_with(&base, 1, &[(10, 1)], &effect, &rules),
            to_f32(whole(66.0 * (1.0 + skill)))
        );
        // Both arts' speeds plus 0.2 before the attributes' factors.
        let plain = arts_speeds(&base, 1, &Holds::default());
        let faster = arts_speeds_with(
            &base,
            1,
            &Holds::default(),
            &[Effect::new(effects::ARTS_SPEED, 0.2)],
        );
        assert!(
            (faster.spells - plain.spells * 1.2).abs() < 1e-5,
            "{faster:?}"
        );
        assert!((faster.weapon_arts - plain.weapon_arts * 1.2).abs() < 1e-5);
    }

    #[test]
    fn the_night_form_takes_fifteen_off_the_speeds() {
        let rules = Rules::of(None);
        let day = Base {
            skills: [0; 8],
            ..a_wolf()
        };
        let night = Base { night: true, ..day };
        let [by_day, by_night] =
            [day, night].map(|base| combat(&base, 1, Holds::default(), &[], &rules));
        assert_eq!(by_night.speed, by_day.speed - NIGHT_SLOWS);
        assert_eq!(by_night.pace, by_day.pace - NIGHT_SLOWS);
        // Before the limits: 100 at least.
        let quick = combat_with(
            &night,
            1,
            Holds::default(),
            &[],
            &[Effect {
                whole: 40,
                ..Effect::new(effects::SLOWS, 0.0)
            }],
            &rules,
        );
        assert_eq!(quick.speed, 100.0);
    }

    fn a_wolf() -> Base {
        Base {
            id: 512,
            attributes: [8, 10, 18, 13, 0, 1],
            bonus: [[1, 1], [2, 5], [0, 0], [0, 0], [0, 0], [0, 0]],
            bonus_value: [50, 30, 0, 0, 0, 0],
            skills: [2, 11, 0, 0, 0, 0, 0, 0],
            ..Base::default()
        }
    }

    fn a_goblin() -> Base {
        Base {
            id: 76,
            attributes: [15, 20, 22, 12, 0, 4],
            bonus: [[1, 1], [2, 5], [2, 6], [0, 0], [0, 0], [0, 0]],
            bonus_value: [120, 20, 20, 0, 0, 0],
            ..Base::default()
        }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn an_npcs_attack_defence_damage_and_resistance_follow_the_originals_examples() {
        let rules = Rules::default();
        // docs/re/fight.md, "An NPC's attack, defence and damage": level 1, unarmed.
        let wolf = combat(&a_wolf(), 1, Holds::default(), &[], &rules);
        assert!(near(wolf.attack, 13.0) && near(wolf.defence, 16.0));
        assert!(near(wolf.damage[0][0], 3.33) && near(wolf.damage[0][1], 4.43));
        assert_eq!(wolf.damage[1..], [[0.0; 2]; 3]);
        assert!(near(wolf.resistance[0], 4.48));
        let goblin = combat(&a_goblin(), 1, Holds::default(), &[], &rules);
        assert!(near(goblin.attack, 18.5) && near(goblin.defence, 20.6));
        assert!(near(goblin.damage[0][0], 12.04) && near(goblin.damage[0][1], 21.67));
        assert!(near(goblin.resistance[0], 6.62));
        // Armed, the damage bonus does not hold: the default's, the most `0.15(2a0 + a2) + L/2`
        // and the least `0.175(a0 + a2) + L/2`, times the same multiplier.
        let armed = combat(
            &a_goblin(),
            1,
            Holds {
                weapon: true,
                ..Holds::default()
            },
            &[],
            &rules,
        );
        let factor = goblin.damage[0][1] / 18.0;
        assert!(near(armed.damage[0][1], (0.15 * 52.0 + 0.5) * factor));
        assert!(near(armed.damage[0][0], (0.175 * 37.0 + 0.5) * factor));
        assert!(near(armed.resistance[0], goblin.resistance[0]));
        // The level raises the attributes by a tenth each: a level-10 wolf's are 15, 19, 34, 24.
        let older = combat(&a_wolf(), 10, Holds::default(), &[], &rules);
        assert!(near(older.attack, 24.5) && near(older.defence, 30.2));
    }

    #[test]
    fn a_fire_passing_its_resistance_marks_for_the_fires_by_its_share() {
        let landed = |fire, resistance| Landed {
            rolled: [0.0, fire, 0.0, 0.0],
            resistance: [0.0, resistance, 0.0, 0.0],
            ..Landed::default()
        };
        // As seen: 26 and 31 against 7.09, some 3.7 and 4.4 s; a burn's 13, 1.83 s.
        let seconds = |fire, resistance| spared_by_fire(&landed(fire, resistance));
        assert!(seconds(26.0, 7.09).is_some_and(|s| (s - 3.667).abs() < 0.01));
        assert!(seconds(13.0, 7.09).is_some_and(|s| (s - 1.834).abs() < 0.01));
        // At most 20, and 20 against no resistance; none where the fire does not pass it.
        assert_eq!(seconds(500.0, 7.0), Some(20.0));
        assert_eq!(seconds(5.0, 0.0), Some(20.0));
        assert_eq!(seconds(7.0, 7.0), None);
        assert_eq!(seconds(3.0, 7.0), None);
    }

    #[test]
    fn a_poison_passing_its_resistance_by_more_than_99_poisons_at_once() {
        let landed = |p, q, through| Landed {
            damage: 1,
            paid: 0,
            poison: [p, q, through],
            ..Landed::default()
        };
        let mut rng = Rng::of(50, 39, 0);
        // 150 against 40: by 110, no roll; the share 3.75, slowing by 18 for 3.75 s, its value a
        // tenth of the 81.8 let through, 3 gathered at the start.
        let poison = poisons(&landed(150.0, 40.0, 81.8), &mut rng).expect("poisons");
        assert_eq!(poison.whole, 18);
        assert!((poison.value - 8.18).abs() < 1e-5);
        assert!((poison.seconds - 3.75).abs() < 1e-6);
        assert_eq!(poison.gathered, 3);
        // None at or below the resistance, nor against none.
        assert_eq!(poisons(&landed(40.0, 40.0, 20.0), &mut rng), None);
        assert_eq!(poisons(&landed(10.0, 40.0, 2.0), &mut rng), None);
        assert_eq!(poisons(&landed(10.0, 0.0, 10.0), &mut rng), None);
    }

    #[test]
    fn the_heros_comments_name_the_kind_its_armour_or_its_weapon_failed() {
        let landed = |rolled: [f32; 4], resistance: [f32; 4], through: [f32; 4]| Landed {
            rolled,
            resistance,
            through,
            ..Landed::default()
        };
        // A physical strike through a resistance it beats: the armour's normal comment.
        let physical = landed([30.0, 0.0, 0.0, 0.0], [5.0; 4], [25.0, 0.0, 0.0, 0.0]);
        assert_eq!(armour_comment(&physical, 20), Some(1));
        assert_eq!(armour_comment(&physical, 0), None);
        // Mostly fire: the physical's share too small, the fire's twice above it.
        let fire = landed([10.0, 40.0, 0.0, 0.0], [5.0; 4], [6.0, 30.0, 0.0, 0.0]);
        assert_eq!(armour_comment(&fire, 30), Some(2));
        // The magic's and the poison's tests weigh their own shares (#1739), where the
        // original's weighs the fire's: a strike of magic or of poison alone names its kind, and
        // a little magic beside the fire is not named.
        let magic = landed([0.0, 0.0, 50.0, 0.0], [5.0; 4], [0.0, 0.0, 40.0, 0.0]);
        assert_eq!(armour_comment(&magic, 30), Some(3));
        let poison = landed([0.0, 0.0, 0.0, 50.0], [5.0; 4], [0.0, 0.0, 0.0, 40.0]);
        assert_eq!(armour_comment(&poison, 30), Some(4));
        let little = landed([4.0, 20.0, 6.0, 0.0], [5.0; 4], [10.0, 4.0, 1.0, 0.0]);
        assert_eq!(armour_comment(&little, 15), None);
        // The weapon's: a weak strike, below an eighth of the most health, rolled below the
        // resistance; the other kinds at it count too.
        let weak = landed([4.0, 0.0, 0.0, 0.0], [10.0; 4], [2.0, 0.0, 0.0, 0.0]);
        assert_eq!(weapon_comment(&weak, 2, 100), Some(1));
        assert_eq!(weapon_comment(&weak, 20, 100), None);
        let equal = landed([0.0, 10.0, 0.0, 0.0], [10.0; 4], [0.0, 5.0, 0.0, 0.0]);
        assert_eq!(weapon_comment(&equal, 3, 100), Some(2));
        assert_eq!(armour_comment(&equal, 3), Some(2));
    }

    #[test]
    fn a_poison_passing_its_resistance_a_little_poisons_by_a_roll() {
        let landed = Landed {
            damage: 1,
            paid: 0,
            poison: [60.0, 10.0, 51.0],
            ..Landed::default()
        };
        // By 50: poisoned where a roll of 1 to 100 falls below 50, about half the strikes.
        let mut rng = Rng::of(50, 39, 0);
        let poisoned = (0..2000)
            .filter(|_| poisons(&landed, &mut rng).is_some())
            .count();
        assert!((900..1060).contains(&poisoned), "{poisoned}");
    }

    #[test]
    fn a_second_poison_spreads_both_doses_over_the_longer_time() {
        // 2 for 3 s and 4 for 6 s: 6 + 24 over 6 s, 5.
        assert_eq!(poison_added((2.0, 3.0), (4.0, 6.0)), (5.0, 6.0));
        // 4 for 6 s and 2 for 3 s: 24 over 6 s plus 6 over 6 s.
        assert_eq!(poison_added((4.0, 6.0), (2.0, 3.0)), (5.0, 6.0));
        assert!(poison_outweighs((2.0, 3.0), (4.0, 6.0)));
        assert!(!poison_outweighs((4.0, 6.0), (2.0, 3.0)));
    }

    #[test]
    fn a_poison_strikes_once_it_has_gathered_a_hundred() {
        // The value 8 gathers 240 in 0.3 s, not above 99·8; at 960 it strikes for 9, 60 kept:
        // about once a second, for about its value.
        assert_eq!(poison_tick(0, 8.0, 0.3), (240, None));
        assert_eq!(poison_tick(720, 8.0, 0.3), (60, Some(9)));
        // The value 2 gathers 60 a step: none at 60, 120 and 180, which are not above 99·2;
        // then 240, a strike of 2, 40 kept.
        assert_eq!(poison_tick(0, 2.0, 0.3), (60, None));
        assert_eq!(poison_tick(60, 2.0, 0.3), (120, None));
        assert_eq!(poison_tick(180, 2.0, 0.3), (40, Some(2)));
        // A value of 2 that has gathered 150 at once from its key: above 99·2? No, 198 is not.
        assert_eq!(poison_tick(150, 2.0, 0.0), (150, None));
    }

    #[test]
    fn a_strike_that_lands_tells_its_poison() {
        let rules = Rules::default();
        let mut attacker = combat(&a_wolf(), 1, Holds::default(), &[], &rules);
        attacker.damage = [[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [30.0, 30.0]];
        attacker.attack = 1000.0;
        let mut defender = combat(&a_goblin(), 1, Holds::default(), &[], &rules);
        defender.resistance = [0.0, 0.0, 0.0, 10.0];
        defender.damping = [0; KINDS];
        let mut rng = Rng::of(50, 39, 0);
        let landed = sure_landed(&attacker, &defender, Blow::default(), &mut rng);
        // 30 rolled against 10: 30²/40 = 22.5 let through.
        assert_eq!(landed.poison, [30.0, 10.0, 22.5]);
        assert_eq!(landed.damage, 23);
    }

    #[test]
    fn a_strike_hits_by_the_chance_of_attack_against_defence() {
        let rules = Rules::default();
        let (wolf, goblin) = (
            combat(&a_wolf(), 1, Holds::default(), &[], &rules),
            combat(&a_goblin(), 1, Holds::default(), &[], &rules),
        );
        let mut rng = Rng::of(50, 39, 0);
        let hits = (0..10_000)
            .filter(|_| strike(&goblin, &wolf, Blow::default(), &mut rng).is_some())
            .count();
        // A/(A + D) = 18.5/34.5 = 0.536.
        assert!((5_100..5_650).contains(&hits), "{hits}");
        // Against no defence the chance is 0.9999: the roll of 1,000 of the 1,001 misses.
        let open = Combat {
            defence: 0.0,
            ..wolf
        };
        let misses = (0..10_010)
            .filter(|_| strike(&wolf, &open, Blow::default(), &mut rng).is_none())
            .count();
        assert!((1..40).contains(&misses), "{misses}");
    }

    #[test]
    fn the_weight_takes_ten_thousand_for_a_divisor_of_nearly_nothing() {
        // The values of `0x43EEE0` that `opensacred-oracle` recorded (#363, #406).
        let close = |a: f32, b: f64| (f64::from(a) - b).abs() <= 1e-6 * b.abs().max(1.0);
        assert!(close(hit_chance(0.0, 0.0), 0.9999));
        assert!(close(hit_chance(0.0, 0.0005), 0.9999));
        assert!(close(hit_chance(5000.0, 0.0005), 0.9999));
        // The float 0.001 lies above the double bound: it divides.
        assert!(close(hit_chance(0.5, 0.001), 0.998_004));
        assert!(close(hit_chance(0.0, 0.001), 0.0));
        assert!(close(hit_chance(13.0, 16.0), 13.0 / 29.0));
        assert!(close(dealt(15.0, 0.0, 1.0), 14.998_500_149_985));
        assert!(close(dealt(15.0, 0.0005, 1.0), 14.998_500_149_985));
        assert!(close(dealt(15.0, 0.001, 1.0), 14.999_000_066_597));
        assert!(close(dealt(15.0, 1.0, 1.0), 14.0625));
        assert!(close(dealt(4.43, 0.0, 1.0), 4.429_556_872_651));
        // A larger exponent takes the difference away: 15 at 50 levels above.
        assert!(close(dealt(15.0, 0.0, exponent(50)), 15.0));
        assert!(close(dealt(0.0, 0.0, 1.0), 0.0));
    }

    #[test]
    fn a_hits_damage_is_less_by_the_resistance_and_the_damping() {
        let mut rng = Rng::of(50, 39, 0);
        let attacker = Combat {
            attack: 10.0,
            defence: 0.0,
            damage: [[10.0, 10.0], [0.0; 2], [0.0; 2], [0.0; 2]],
            resistance: [0.0; 4],
            damping: [0; 4],
            speed: 140.0,
            pace: 130.0,
            multipliers: [1.0; KINDS],
            resistance_factors: [1.0; KINDS],
            spells: [1.0; KINDS],
            cast: CAST_SPEED,
            attributes: [0.0; 6],
            attack_factor: 1.0,
            defence_factor: 1.0,
        };
        let defender = Combat {
            resistance: [10.0, 0.0, 0.0, 0.0],
            ..attacker
        };
        // 10²/(10 + 10) = 5; with a damping of 40 per cent, 3; half a strike, 2.5, rounded up to
        // 3 (#1134).
        assert_eq!(
            strike(&attacker, &defender, Blow::default(), &mut rng),
            Some(5)
        );
        let damped = Combat {
            damping: [40, 0, 0, 0],
            ..defender
        };
        assert_eq!(
            strike(&attacker, &damped, Blow::default(), &mut rng),
            Some(3)
        );
        assert_eq!(
            strike(
                &attacker,
                &defender,
                Blow {
                    share: 0.5,
                    ..Blow::default()
                },
                &mut rng
            ),
            Some(3)
        );
        // Every kind below 1: 15 physical, of which a resistance of 0 lets 0.9999 through, 14.9985
        // rounded to 15.
        let weak = Combat {
            damage: [[0.5, 0.9], [0.0; 2], [0.0; 2], [0.0; 2]],
            ..attacker
        };
        assert_eq!(
            strike(&weak, &attacker, Blow::default(), &mut rng),
            Some(15)
        );
        assert_eq!(strike(&weak, &defender, Blow::default(), &mut rng), Some(9));
    }

    /// A combat art's strike (#508): the attack `A · (1.3 + 0.125·L)` in its chance, as the
    /// original's Seraphim's 1071 took `28.5` into 40.61 at level 1 and 47.74 at level 3, and its
    /// damage times its factor; any landed strike deals 1 at least.
    #[test]
    fn an_arts_strike_takes_its_attack_and_its_factor() {
        assert_eq!(art_attack(28.5, 1), 40.6125);
        assert_eq!(art_attack(28.5, 3), 47.7375);
        assert_eq!(art_attack(10.0, 0), 13.0);
        // The factor scales between 0 and 500 but at 1; 0 scales nothing.
        assert_eq!(
            [0.0, 0.8, 1.0, 499.0, 500.0].map(|factor| scaled(10.0, factor)),
            [10.0, 8.0, 10.0, 4990.0, 10.0]
        );
        let attacker = Combat {
            attack: 10.0,
            defence: 0.0,
            damage: [[10.0, 10.0], [0.0; 2], [0.0; 2], [0.0; 2]],
            resistance: [0.0; 4],
            damping: [0; 4],
            speed: 140.0,
            pace: 130.0,
            multipliers: [1.0; KINDS],
            resistance_factors: [1.0; KINDS],
            spells: [1.0; KINDS],
            cast: CAST_SPEED,
            attributes: [0.0; 6],
            attack_factor: 1.0,
            defence_factor: 1.0,
        };
        let defender = Combat {
            defence: 20.0,
            resistance: [10.0, 0.0, 0.0, 0.0],
            ..attacker
        };
        // 10²/(10 + 10) = 5, times 0.8 = 4; at level 1 the art's chance is 14.25/34.25.
        let landed = |art: bool, rng: &mut Rng| {
            (0..1000)
                .filter_map(|_| {
                    if art {
                        art_strike(
                            &attacker,
                            &defender,
                            Blow {
                                share: 0.8,
                                ..Blow::default()
                            },
                            1,
                            rng,
                        )
                    } else {
                        strike(&attacker, &defender, Blow::default(), rng)
                    }
                })
                .collect::<Vec<_>>()
        };
        let mut rng = Rng::of(50, 39, 0);
        let plain = landed(false, &mut rng);
        let art = landed(true, &mut rng);
        assert!(plain.iter().all(|&d| d == 5) && art.iter().all(|&d| d == 4));
        // About 333 and 416 strikes of the thousand land.
        assert!((300..370).contains(&plain.len()), "{}", plain.len());
        assert!((380..450).contains(&art.len()), "{}", art.len());
        // A strike that lets less than 1 through deals 1.
        let armoured = Combat {
            resistance: [100_000.0, 0.0, 0.0, 0.0],
            defence: 0.0,
            ..defender
        };
        assert_eq!(
            strike(&attacker, &armoured, Blow::default(), &mut rng),
            Some(1)
        );
    }

    #[test]
    fn a_damage_is_rolled_between_its_ends_in_steps_by_its_size() {
        let mut rng = Rng::of(50, 39, 0);
        let damage = [[3.33, 4.43], [0.0; 2], [0.0; 2], [0.0; 2]];
        let rolls: Vec<f32> = (0..1000)
            .map(|_| roll_damage(&damage, 1.0, &mut rng)[0])
            .collect();
        // The float 3.33 is 3.3299999…, whose hundredths truncate to 332 (#620).
        assert!(rolls.iter().all(|&d| (3.32..=4.43).contains(&d)));
        // Hundredths below 100.
        assert!(rolls.iter().any(|&d| (d * 10.0).fract() > 0.01));
        // Tenths from 100.
        let large = [[150.0, 160.0], [0.0; 2], [0.0; 2], [0.0; 2]];
        assert!((0..100).all(|_| {
            let d = roll_damage(&large, 1.0, &mut rng)[0] * 10.0;
            (d - d.round()).abs() < 1e-3
        }));
    }

    #[test]
    fn a_creatures_rolled_damage_takes_proz_dmg_after_the_record_at_53_bits() {
        let mut rng = Rng::of(50, 39, 0);
        let one = |d: f32| [[d, d], [0.0; 2], [0.0; 2], [0.0; 2]];
        // The goblin warrior's strikes at the Seraphim that the original's trace read (#620): the
        // rolls 2163, 1930 and 1962 hundredths, each times the float 0.01 stored as a float, then
        // times 0.9 at 53 bits and stored.
        for (end, expected) in [
            (21.635, 19.467_f32),
            (19.305, 17.369_999),
            (19.625, 17.657_999),
        ] {
            assert_eq!(roll_damage(&one(end), 0.9, &mut rng)[0], expected, "{end}");
        }
        // The rule of 15 takes the rolled damage before the factor: 1.05 stays itself, about
        // 0.94 after it, where the ends scaled first made every kind below 1 and so 15.
        let kept = roll_damage(&one(1.055), 0.9, &mut rng)[0];
        assert!((0.94..0.95).contains(&kept), "{kept}");
        assert_eq!(roll_damage(&one(0.95), 0.9, &mut rng)[0], 13.5);
        // The step goes by the most before the factor: 105 rolls in tenths.
        let tenths = roll_damage(
            &[[100.0, 109.9], [0.0; 2], [0.0; 2], [0.0; 2]],
            1.0,
            &mut rng,
        );
        assert!(((tenths[0] * 10.0) - (tenths[0] * 10.0).round()).abs() < 1e-3);
        // From 10,000 the least plus whole hundredths of the span.
        let huge = [[10_000.0, 20_000.0], [0.0; 2], [0.0; 2], [0.0; 2]];
        assert!((0..100).all(|_| {
            let d = roll_damage(&huge, 1.0, &mut rng)[0];
            (10_000.0..=20_000.0).contains(&d) && (d % 100.0).abs() < 1e-3
        }));
        // A least below 0 is 0, a most below 0 is 1: a roll of 0 to 1 hundredth.
        let negative = roll_damage(&[[-5.0, -1.0], [0.0; 2], [0.0; 2], [0.0; 2]], 1.0, &mut rng);
        assert_eq!(negative[0], 15.0);
    }

    #[test]
    fn an_npc_counts_its_first_skills_by_its_level_at_a_third_of_it() {
        let wolf = a_wolf();
        assert!(skills(&wolf, 1, false).is_empty());
        assert_eq!(skills(&wolf, 4, false), [(2, 1)]);
        assert_eq!(skills(&wolf, 10, false), [(2, 3), (11, 3)]);
        // A hero its two slots at level 1.
        assert_eq!(skills(&wolf, 10, true), [(2, 1), (11, 1)]);
        // The statistics window lists every slot that holds a skill, those not raised at 0.
        assert_eq!(listed_skills(&wolf, 4), [(2, 1), (11, 0)]);
        assert_eq!(listed_skills(&wolf, 1), [(2, 0), (11, 0)]);
        let experience = Experience::of_creature(level_start(10), 10);
        assert_eq!((experience.attribute_points, experience.to_learn()), (0, 0));
    }

    #[test]
    fn a_skills_curve_runs_from_its_offset_to_its_value_at_s_plus_one() {
        let triple = [12.0, 50.0, 200.0];
        assert!((curve(triple, 1) - 12.0).abs() < 1e-4);
        assert!((curve(triple, 51) - 200.0).abs() < 1e-3);
        assert!((curve(triple, 3) - (12.0 + 376.0 * (1.0 - 1.0 / 1.04))).abs() < 1e-3);
        assert!(curve(triple, 0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_skills_raise_a_level_ten_wolfs_damage_and_resistance_as_the_originals() {
        let rules = Rules::default();
        let wolf = a_wolf();
        // docs/re/fight.md: the skills 2 and 11 at level 3.
        let older = combat(
            &wolf,
            10,
            Holds::default(),
            &skills(&wolf, 10, false),
            &rules,
        );
        assert!(near(older.damage[0][0], 6.66) && near(older.damage[0][1], 10.51));
        assert!((older.resistance[0] - 11.0).abs() < 0.02);
        assert!(near(older.attack, 24.5) && near(older.defence, 30.2));
        // The skill 8 raises the attack and the defence, truncated: 24.5 · 1.07 and 30.2 · 1.13.
        let trained = combat(&wolf, 10, Holds::default(), &[(8, 1)], &rules);
        assert!(near(trained.attack, 26.0) && near(trained.defence, 34.0));
        // The skill 10 the regeneration: 44 · 1.06, 46.64 taken whole (#616).
        let base = Base {
            attributes: [0, 0, 0, 22, 0, 0],
            ..Base::default()
        };
        assert!((regeneration(&base, 1, &[(10, 1)], &rules) - 46.0).abs() < 1e-3);
    }

    #[test]
    fn a_sure_strike_lands_where_the_chance_would_miss() {
        let mut rng = Rng::of(50, 39, 0);
        let weak = Combat {
            attack: 0.0,
            defence: 0.0,
            damage: [[0.0; 2], [0.0; 2], [12.0; 2], [0.0; 2]],
            resistance: [0.0; 4],
            damping: [0; 4],
            speed: 140.0,
            pace: 130.0,
            multipliers: [1.0; KINDS],
            resistance_factors: [1.0; KINDS],
            spells: [1.0; KINDS],
            cast: CAST_SPEED,
            attributes: [0.0; 6],
            attack_factor: 1.0,
            defence_factor: 1.0,
        };
        let armoured = Combat {
            defence: 1000.0,
            ..weak
        };
        // No attack against a defence of 1,000: a plain strike lands only on the roll of 0, a
        // sure one always, 12²/(12 + 0) just under 12, rounded.
        let landed = (0..100)
            .filter(|_| strike(&weak, &armoured, Blow::default(), &mut rng).is_some())
            .count();
        assert!(landed < 3, "{landed}");
        let dealt: Vec<u32> = (0..100)
            .map(|_| sure_strike(&weak, &armoured, Blow::default(), &mut rng))
            .collect();
        assert!(dealt.iter().all(|&d| d == 12), "{dealt:?}");
    }

    #[test]
    fn an_item_asks_a_level_by_its_values_and_its_templates_scale() {
        let rules = Rules::default();
        // The Seraphim's 3809 of 1018: 35 to 42 physical and 8 to 15 magic, its template's scale
        // 113: 50 · 100/113 = 44.25, less 25, times 100/250, 7.7, rounded to 8 (seen).
        let staff = ItemValues {
            damage: [[35.0, 42.0], [0.0; 2], [8.0, 15.0], [0.0; 2]],
            class: 5,
            scale: 113,
            ..ItemValues::default()
        };
        assert_eq!(item_level(&staff, &rules), 8);
        // Without a template, the worth itself; without values, 1; at most 255.
        assert_eq!(item_level(&ItemValues { scale: 0, ..staff }, &rules), 10);
        assert_eq!(item_level(&ItemValues::default(), &rules), 1);
        let huge = ItemValues {
            damage: [[0.0, 9000.0], [0.0; 2], [0.0; 2], [0.0; 2]],
            ..ItemValues::default()
        };
        assert_eq!(item_level(&huge, &rules), 255);
        // Its family 21 asks the skill 3 of the class 5's holder.
        assert_eq!(weapon_skill(5, Some(21), &[(21, 0)]), 3);
        assert_eq!(weapon_skill(8, None, &[(1, 0), (1, 0)]), 6);
        assert_eq!(weapon_skill(0, None, &[]), 24);
        assert_eq!(weapon_skill(2, Some(10), &[(10, 0)]), 13);
        assert_eq!(weapon_skill(2, Some(2), &[(2, 0)]), 4);
        assert_eq!(weapon_skill(3, Some(6), &[(6, 0)]), 5);
        assert_eq!(weapon_skill(7, None, &[(15, 7)]), 7);
        assert_eq!(weapon_skill(4, Some(30), &[(30, 0)]), 0);
    }

    #[test]
    fn an_item_above_its_holders_level_lowers_its_speeds() {
        let rules = Rules::default();
        let staff = ItemValues {
            damage: [[35.0, 42.0], [0.0; 2], [8.0, 15.0], [0.0; 2]],
            class: 5,
            scale: 113,
            ..ItemValues::default()
        };
        let holding = |items: Vec<ItemValues>| Holds {
            weapon: true,
            items,
            skill: 3,
            ..Holds::default()
        };
        // At level 1 without the skill 3: 140 · (10/17)² = 48, held at 100 (seen).
        let seraphim = Base {
            id: 1,
            attributes: [18, 15, 21, 15, 10, 15],
            ..Base::default()
        };
        let low = combat(&seraphim, 1, holding(vec![staff]), &[], &rules);
        assert_eq!(low.speed, 100.0);
        // At level 8 it asks nothing; at level 5 with the skill 3 at 2, 140 · (16/17)², 124.
        let high = combat(&seraphim, 8, holding(vec![staff]), &[], &rules);
        assert_eq!(high.speed, 140.0);
        let trained = combat(&seraphim, 5, holding(vec![staff]), &[(3, 2)], &rules);
        assert_eq!(trained.speed, 124.0);
        // An armour of resistance 25 by the scale 50, of level 10, at level 1: its factor
        // 1 − (1 − (10/19)²)·50/100, 0.6385, the pace 130 to 83.
        let armour = ItemValues {
            resistance: [25.0, 0.0, 0.0, 0.0],
            class: 6,
            scale: 50,
            ..ItemValues::default()
        };
        assert_eq!(item_level(&armour, &rules), 10);
        let worn = combat(&seraphim, 1, holding(vec![armour]), &[], &rules);
        assert_eq!(worn.pace, 83.0);
        // The skill 11 at 9 makes up the shortfall.
        let skilled = combat(&seraphim, 1, holding(vec![armour]), &[(11, 9)], &rules);
        assert!(skilled.pace > 129.0, "{}", skilled.pace);
        // The level the game knows, the tooltip's of a socket's item's 20, in place of the one
        // the values work out (#3080): the staff at level 8 asks it, 140 · (16/21)², 81 held at
        // 100; a level of 0 and one past the items' end work it out, as before.
        let known = |levels: Vec<u32>| Holds {
            levels,
            ..holding(vec![staff, armour])
        };
        assert_eq!(
            combat(&seraphim, 8, known(vec![20, 0]), &[], &rules).speed,
            100.0
        );
        assert_eq!(
            combat(&seraphim, 8, known(vec![0, 0]), &[], &rules).speed,
            140.0
        );
        assert_eq!(
            combat(&seraphim, 8, known(Vec::new()), &[], &rules).speed,
            140.0
        );
        // The armour's pace at level 1 by its known level 1, which asks nothing, and by its own.
        assert_eq!(
            combat(&seraphim, 1, known(vec![0, 1]), &[], &rules).pace,
            130.0
        );
        assert_eq!(
            combat(&seraphim, 1, known(vec![0, 0]), &[], &rules).pace,
            83.0
        );
    }

    #[test]
    fn the_mages_spells_take_his_magic_part_his_lore_and_his_staffs_fire() {
        // The Mage of a new game, as the original's driver read him (#672): `+0x96` 1 and
        // `+0xB6` 0.5273427, 0.92734265, 0.5273427 and 0.5273427, his attributes' magic part
        // 0.40734267 and his magic lore at level 1 0.12 for every kind, and his staff's bonus 806
        // of 40 with the condition's bit 13 for the fire; his casts' speed 120.
        let mage = Base {
            id: 3,
            attributes: [16, 15, 20, 14, 30, 10],
            skills: [14, 12, 0, 0, 0, 0, 0, 0],
            ..Base::default()
        };
        let mut staff = ItemValues {
            damage: [[0.0; 2], [0.0; 2], [14.0, 16.0], [0.0; 2]],
            ..ItemValues::default()
        };
        staff.bonuses[0] = Bonus {
            condition: 0x2000,
            effect: 806,
            value: 40,
        };
        let holds = Holds {
            weapon: true,
            items: vec![staff],
            ..Holds::default()
        };
        let rules = Rules::default();
        let values = combat(&mage, 1, holds, &skills(&mage, 1, true), &rules);
        let close = |a: f32, b: f32| (a - b).abs() < 1e-5;
        let spells = [1.527_342_7, 1.927_342_7, 1.527_342_7, 1.527_342_7];
        assert!(
            values.spells.iter().zip(spells).all(|(&a, b)| close(a, b)),
            "{:?}",
            values.spells
        );
        // The weapon's multipliers take neither the lore nor the bonus of the bit 13.
        assert!(
            close(values.multipliers[1], 1.244_405_6),
            "{:?}",
            values.multipliers
        );
        assert_eq!(values.cast, CAST_SPEED);
        // The fireball's 30 fire and 15 magic at level 1 are the 57 and 22 that the original's
        // goblin took before its resistances.
        assert_eq!(
            (
                (30.0 * values.spells[1]).trunc(),
                (15.0 * values.spells[2]).trunc()
            ),
            (57.0, 22.0)
        );
    }

    #[test]
    fn a_kinds_dominance_adds_to_its_resistance_factor_not_times_the_difficulty() {
        let seraphim = Base {
            id: 1,
            attributes: [20, 15, 15, 15, 15, 20],
            ..Base::default()
        };
        let rules = Rules::default();
        let plain = combat(&seraphim, 10, Holds::default(), &[], &rules);
        let mut holds = Holds::default();
        holds.sets.dominance = [true, false, false, true];
        let dominant = combat(&seraphim, 10, holds, &[], &rules);
        let gained: Vec<f32> = (0..KINDS)
            .map(|k| dominant.resistance_factors[k] - plain.resistance_factors[k])
            .collect();
        for (k, expected) in [0.15, 0.0, 0.0, 0.15].into_iter().enumerate() {
            assert!((gained[k] - expected).abs() < 1e-6, "{gained:?}");
        }
    }

    #[test]
    fn the_multiplier_bonuses_of_the_bits_14_and_15_go_to_the_weapon_and_the_resistances() {
        // The bonuses 805 to 808 by the first of the condition's bits 15, 14 and 13 that they
        // hold (`0x57A683`): the resistance's factor, the weapon's multiplier, the spells'.
        let mage = Base {
            id: 3,
            attributes: [16, 15, 20, 14, 30, 10],
            ..Base::default()
        };
        let staff = |bonuses: &[(u16, u32, i16)]| {
            let mut staff = ItemValues {
                damage: [[0.0; 2], [0.0; 2], [14.0, 16.0], [0.0; 2]],
                ..ItemValues::default()
            };
            for (slot, &(condition, effect, value)) in staff.bonuses.iter_mut().zip(bonuses) {
                *slot = Bonus {
                    condition,
                    effect,
                    value,
                };
            }
            Holds {
                weapon: true,
                items: vec![staff],
                ..Holds::default()
            }
        };
        let rules = Rules::default();
        let plain = combat(&mage, 1, staff(&[]), &[], &rules);
        let held = combat(
            &mage,
            1,
            staff(&[(0x4000, 805, 20), (0x8000, 807, 30), (0xC000, 808, 10)]),
            &[],
            &rules,
        );
        let close = |a: f32, b: f32| (a - b).abs() < 1e-5;
        assert!(close(held.multipliers[0], plain.multipliers[0] + 0.2));
        assert!(close(
            held.resistance_factors[2],
            plain.resistance_factors[2] + 0.3
        ));
        // The bit 15 before the bit 14.
        assert!(close(
            held.resistance_factors[3],
            plain.resistance_factors[3] + 0.1
        ));
        assert!(close(held.multipliers[3], plain.multipliers[3]));
        // The spells take none of them.
        assert_eq!(held.spells, plain.spells);
    }

    #[test]
    fn a_creature_keeps_the_multipliers_that_scale_its_damage() {
        // A wolf of level 1 armed: `F` 29.87, each kind's 1 plus `F` times its base attributes'
        // tenth over its divisor, `b0` 8, `b0 + b2` 26, `b4` 0 and `b1 + b5` 11.
        let sword = ItemValues {
            damage: [[10.0; 2], [0.0; 2], [4.0; 2], [0.0; 2]],
            ..ItemValues::default()
        };
        let holds = Holds {
            weapon: true,
            items: vec![sword],
            ..Holds::default()
        };
        let armed = combat(&a_wolf(), 1, holds, &[], &Rules::default());
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        let multipliers = [1.108_63, 1.176_53, 1.0, 1.074_68];
        assert!(
            armed
                .multipliers
                .iter()
                .zip(multipliers)
                .all(|(&a, b)| close(a, b)),
            "{:?}",
            armed.multipliers
        );
        assert!(close(armed.damage[0][1], 10.0 * armed.multipliers[0]));
        assert!(close(armed.damage[2][0], 4.0));
    }

    #[test]
    fn a_and_d_take_their_multipliers_as_the_originals_world_at_53_bits() {
        let rules = Rules::default();
        let curves = &rules.curves;
        // The multipliers as the original's driver read them exactly (#589): the skill 8 at
        // level 10 gives 1.43 (1.4299999475) and 1.7767797, where single precision gives
        // 1.4300001 and 1.7767799; at level 8 1.3598245 and 1.6507018; the skills 9, then 8, at
        // level 26 `D`'s 4.2599998, single precision 4.26.
        let times = |triples: &[[f32; 3]], at: u32| {
            triples
                .iter()
                .fold(1.0, |times, &triple| raised(times, curve(triple, at)))
        };
        for (triples, at, expected) in [
            (&[curves.attack][..], 10, 1.43_f32),
            (&[curves.defence][..], 10, 1.776_779_7),
            (&[curves.attack][..], 8, 1.359_824_5),
            (&[curves.defence][..], 8, 1.650_701_8),
            (&[curves.attack][..], 26, 1.856_666_6),
            (&[curves.parry, curves.defence][..], 26, 4.259_999_8),
        ] {
            assert_eq!(times(triples, at).to_bits(), expected.to_bits(), "{at}");
        }
        // And so `A` and `D`, the products truncated as they are (#593): the type 200 at level
        // 31 (its skills 2, 11 and 8 at level 10) `A` 100 times 1.43, 142, not 143, and `D` 177;
        // the type 51 at level 78 (11, 2, 9 and 8 at 26) `A` 239 times 1.8566666, 443, and `D`
        // 200 times 4.2599998, 851, not 852; the goblin 76 at level 25 84 and 114.
        let base = |id: u32, attributes: [u8; 6], skills: [u8; 4]| Base {
            id,
            attributes,
            skills: [skills[0], skills[1], skills[2], skills[3], 0, 0, 0, 0],
            ..Base::default()
        };
        for (base, level, attack, defence) in [
            (
                base(200, [25, 20, 25, 16, 10, 15], [2, 11, 8, 24]),
                31,
                142.0,
                177.0,
            ),
            (
                base(51, [35, 25, 20, 43, 10, 12], [11, 2, 9, 8]),
                78,
                443.0,
                851.0,
            ),
            (
                base(76, [15, 20, 22, 12, 0, 4], [8, 2, 0, 0]),
                25,
                84.0,
                114.0,
            ),
        ] {
            let values = combat(
                &base,
                level,
                Holds::default(),
                &skills(&base, level, false),
                &rules,
            );
            assert_eq!(
                (values.attack, values.defence),
                (attack, defence),
                "{}",
                base.id
            );
        }
    }

    #[test]
    fn the_fist_fight_raises_an_unarmed_creatures_attack_and_attack_speed() {
        let rules = Rules::default();
        // The skeleton warrior (type 32) of the skills 2 and 24, as the original's at the levels
        // 10 and 40 (#588): `A` 47 and 180, the attack speed 153 and 182.
        let skeleton = Base {
            id: 32,
            attributes: [25, 35, 15, 15, 0, 50],
            skills: [2, 24, 11, 4, 0, 0, 0, 0],
            ..Base::default()
        };
        for (level, attack, speed) in [(10, 47.0, 153.0), (40, 180.0, 182.0)] {
            let unarmed = combat(
                &skeleton,
                level,
                Holds::default(),
                &skills(&skeleton, level, false),
                &rules,
            );
            assert!(near(unarmed.attack, attack), "{level}: {}", unarmed.attack);
            assert!(near(unarmed.speed, speed), "{level}: {}", unarmed.speed);
        }
        // Armed, the skill does nothing.
        let armed = Holds {
            weapon: true,
            ..Holds::default()
        };
        let with = combat(&skeleton, 10, armed, &[(24, 3)], &rules);
        assert!(near(with.attack, 37.5) && near(with.speed, 140.0));
    }

    #[test]
    fn the_hero_and_the_creatures_strike_each_other_by_bronzes_factors() {
        let rules = Rules::default();
        let (wolf, goblin) = (
            combat(&a_wolf(), 1, Holds::default(), &[], &rules),
            combat(&a_goblin(), 1, Holds::default(), &[], &rules),
        );
        // A creature striking the hero: its attack times 0.65, its rolled damage times 0.9, its
        // damage's ends as they are (#620).
        let (a, d, blow) = weighed(wolf, goblin, Some(Side::Defender), (1, 1), &rules);
        assert!(near(a.attack, 13.0 * 0.65) && a.damage == wolf.damage);
        assert_eq!(d, goblin);
        assert!((blow.k - 1.0).abs() < 1e-6 && near(blow.rolled, 0.9));
        // Ten levels above the hero's: `p` 0.55, `k = −log₂ 0.45`.
        let (.., blow) = weighed(wolf, goblin, Some(Side::Defender), (11, 1), &rules);
        assert!((blow.k - -(0.45_f32).log2()).abs() < 1e-5);
        // The hero striking a creature: its defence times 0.65.
        let (a, d, blow) = weighed(goblin, wolf, Some(Side::Attacker), (1, 11), &rules);
        assert_eq!(a, goblin);
        assert!(near(d.defence, 16.0 * 0.65) && near(d.resistance[0], 4.48));
        assert_eq!(blow, Blow::default());
        // Between creatures, the exponent of the attacker's levels above its defender's (#630):
        // `p` 0.54 for 8 above, none for one below; the defender of level 1 weighed by the levels
        // against the attacker of 9, 0.04 (#2495).
        let (a, d, blow) = weighed(wolf, goblin, None, (9, 1), &rules);
        assert_eq!(a, wolf);
        assert!(near(d.defence, goblin.defence * 0.04));
        assert!(near(d.resistance[0], goblin.resistance[0] * 0.08));
        assert!((blow.k - -(0.46_f32).log2()).abs() < 1e-5 && near(blow.rolled, 1.0));
        assert_eq!(
            weighed(wolf, goblin, None, (1, 2), &rules),
            (wolf, goblin, Blow::default())
        );
    }

    #[test]
    fn a_weaker_creature_struck_by_one_above_level_6_is_weighed_by_the_levels() {
        let rules = Rules::default();
        // Levels 20 against 18: `r` 27/29 above `UnterExpAnteil`'s 0.85, `(r − 0.85)/(1 − 0.85)`.
        let f = levels_weighing((20, 18), &rules).expect("weighed");
        assert!((f - (27.0 / 29.0 - 0.85) / 0.15).abs() < 1e-5, "{f}");
        // 20 against 15: `r` 24/29 not above 0.85, 0.04; up to level 10 the threshold
        // `(H + 6)/(H + 9)`: 9 against 8, 17/18 above 15/18.
        assert_eq!(levels_weighing((20, 15), &rules), Some(0.04));
        let f = levels_weighing((9, 8), &rules).expect("weighed");
        assert!((f - (17.0 / 18.0 - 15.0 / 18.0) / (1.0 - 15.0 / 18.0)).abs() < 1e-5);
        // None at level 6 or below, nor for a defender not below its attacker.
        assert_eq!(levels_weighing((6, 1), &rules), None);
        assert_eq!(levels_weighing((20, 20), &rules), None);
        assert_eq!(levels_weighing((20, 25), &rules), None);
        // The hero struck is never weighed; a creature that the hero strikes is: its defence times
        // `f`, its resistances times `2f` below 1.
        let goblin = combat(&a_goblin(), 1, Holds::default(), &[], &rules);
        assert_eq!(
            weighed(goblin, goblin, Some(Side::Defender), (20, 18), &rules).1,
            goblin
        );
        let f = levels_weighing((20, 18), &rules).expect("weighed");
        let (_, d, _) = weighed(goblin, goblin, Some(Side::Attacker), (20, 18), &rules);
        let [aw, _, res] = rules.difficulty;
        assert!((d.defence - goblin.defence * f * aw).abs() < 1e-3);
        assert!((d.resistance[0] - goblin.resistance[0] * 2.0 * f * res).abs() < 1e-3);
    }

    #[test]
    fn the_spent_points_add_to_the_attribute_that_a_bonus_grows_by() {
        // The hero's spent points `e_i` (#1522) on its attribute grown by the level: `a0` 20 + 2
        // at level 2, and 30 spent, 52; a tenth of it, 5, to the skills, the arts and the weapon
        // arts' concentration alike.
        let mut base = Base::of(&recordless(1));
        base.skills = [14, 2, 0, 0, 0, 0, 0, 0];
        base.attributes = [20, 20, 20, 20, 20, 20];
        base.extras = [30, 0, 0, 0, 0, 0];
        let by_a0 = |effect: u32| {
            let mut item = ItemValues::default();
            item.bonuses[0] = Bonus {
                condition: 0,
                effect: effect | 1 << 16,
                value: 10,
            };
            Holds {
                items: vec![item],
                ..Holds::default()
            }
        };
        assert_eq!(skill_bonuses(&base, 2, &by_a0(601))[1], 5);
        assert_eq!(art_bonuses(&base, 2, &by_a0(1001)), vec![(1001, 5)]);
        assert_eq!(concentration(&base, 2, &by_a0(CONCENTRATION)), 5);
        // The regeneration of `a3` with 10 spent on it is that of 10 more.
        let rules = Rules::default();
        let spent = Base {
            attributes: [0, 0, 0, 22, 0, 0],
            extras: [0, 0, 0, 10, 0, 0],
            ..Base::default()
        };
        let more = Base {
            attributes: [0, 0, 0, 32, 0, 0],
            ..Base::default()
        };
        assert_eq!(
            regeneration_with(&spent, 1, &[], &[], &rules),
            regeneration_with(&more, 1, &[], &[], &rules)
        );
    }

    #[test]
    fn a_creature_at_level_0_has_its_attributes_and_health_a_tenth_less_truncated() {
        // Seen in the original (#2870): the bandits of 83,54 at level 0, their attributes
        // `b + (L − 1)·b/10` truncated toward 0, and their most health of them.
        assert_eq!(
            [15, 20, 21, 10, 0, 8].map(|b| grown_by(b, 0)),
            [14, 18, 19, 9, 0, 8]
        );
        assert_eq!(
            [28, 35, 19, 25, 5, 14].map(|b| grown_by(b, 0)),
            [26, 32, 18, 23, 5, 13]
        );
        assert_eq!(grown_by(20, 3), 24);
        assert_eq!(grown_by(21, 1), 21);
        assert_eq!(health_of([15, 20, 21, 10, 0, 8], 0, None, 1.0, 1.0), 55);
        assert_eq!(health_of([16, 20, 22, 10, 0, 8], 0, None, 1.0, 1.0), 58);
        assert_eq!(health_of([28, 35, 19, 25, 5, 14], 0, None, 1.0, 1.0), 123);
        assert_eq!(health_of([15, 20, 21, 10, 0, 8], 1, None, 1.0, 1.0), 63);
    }

    #[test]
    fn the_bars_damage_icons_take_each_kinds_share_of_255() {
        // Least and most, whole: 6 physical and 2 fire of 8, so 191 and 63, truncated.
        let damage = [[2.0, 4.9], [1.0, 1.0], [0.0, 0.0], [0.0, 0.0]];
        assert_eq!(damage_shares(&damage), [191, 63, 0, 0]);
        assert_eq!(damage_shares(&[[0.0; 2]; KINDS]), [0; KINDS]);
        assert_eq!(damage_shares(&[[0.0, 3.0]; KINDS]), [63; KINDS]);
        // Two halves' shares summed as bytes, wrapping past 255.
        assert_eq!(
            set_shares([200, 0, 9, 0], [100, 0, 1, 255]),
            [44, 0, 10, 255]
        );
    }

    #[test]
    fn a_creatures_strike_at_the_hero_is_times_the_factor_of_its_band_of_levels() {
        let rules = Rules::default();
        let at = |level| weapons_factor(Some(Side::Defender), level, Rank::Common, &rules);
        // The step over the level's distance from its band's start, not interpolated.
        let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
        for (level, factor) in [
            (1, 0.65),
            (2, 0.625),
            (4, 0.6125),
            (5, 0.75),
            (6, 0.7),
            (10, 0.65 + 0.1 / 6.0),
            (11, 0.85),
            (20, 0.76),
            (21, 0.95),
            (35, 0.85 + 0.1 / 15.0),
            (40, 0.855),
            (216, 0.85 + 0.1 / 196.0),
        ] {
            assert!(close(at(level), factor), "level {level}: {}", at(level));
        }
        // A step of 0 divided by zero is no number, which the unit's test finds not above 0.
        let flat = Bands {
            levels: [0, 4, 10, 20, 35],
            factors: [0.6, 0.6, 0.75, 0.85, 0.95],
        };
        assert_eq!(flat.factor(0), 1.0);
        // A factor of 0 exactly is not above 0, and so 1.
        let none = Bands {
            levels: [0, 4, 10, 20, 35],
            factors: [0.0, 0.0, 0.75, 0.85, 0.95],
        };
        assert_eq!(none.factor(2), 1.0);
        // On the x87 unit at 53 bits: at level 1 the float 0.65 exactly.
        assert_eq!(at(1), f64::from(0.65_f32));
        // The level 0 divides the rising step by zero: infinite, as the original's unit makes
        // it, which the player's cap then holds (#2870).
        assert_eq!(at(0), f64::INFINITY);
        // Not a boss's nor a champion's, not the hero's, not between creatures.
        for rank in [Rank::Boss, Rank::Champion] {
            assert_eq!(weapons_factor(Some(Side::Defender), 1, rank, &rules), 1.0);
        }
        assert_eq!(
            weapons_factor(Some(Side::Attacker), 1, Rank::Common, &rules),
            1.0
        );
        assert_eq!(weapons_factor(None, 1, Rank::Common, &rules), 1.0);
    }

    #[test]
    fn the_difficulty_takes_its_column_of_the_rows_and_scales_the_levels() {
        let row = |name: &str, offset: u16| BalanceVariable {
            name: name.to_owned(),
            offset,
            value: BalanceValue::F32(0.0),
        };
        let mut image = vec![0_u32; 40];
        // `ProzAW` for silver to niobium, then bronze, as the original orders a row of six.
        for (i, value) in [0.8_f32, 0.9, 1.0, 1.1, 0.0, 0.65].into_iter().enumerate() {
            image[i] = value.to_bits();
        }
        let ints = |image: &mut Vec<u32>, at: usize, values: [i32; 6]| {
            for (i, value) in values.into_iter().enumerate() {
                image[at + i] = u32::from_ne_bytes(value.to_ne_bytes());
            }
        };
        ints(&mut image, 6, [10, 20, 30, 40, 0, 0]);
        ints(&mut image, 12, [25, 50, 75, 100, 0, 0]);
        ints(&mut image, 18, [50, 120, 190, 0, 0, 0]);
        ints(&mut image, 24, [0, 35, 70, 128, 0, 0]);
        let balance = Balance {
            variables: vec![
                row("ProzAW", 0),
                row("BaseOffLevel", 24),
                row("OffLevelProz", 48),
                row("LevelKap", 72),
                row("OffLevel", 96),
            ],
            image,
            ..Balance::default()
        };
        let bronze = Rules::at(Some(&balance), Difficulty::Bronze);
        let gold = Rules::at(Some(&balance), Difficulty::Gold);
        assert_eq!(bronze.difficulty[0], 0.65);
        assert_eq!(gold.difficulty[0], 0.9);
        // The cap of the experience by the difficulty itself, none above gold.
        assert_eq!(bronze.level_cap, 50.0);
        assert_eq!(gold.level_cap, 190.0);
        assert_eq!(
            Rules::at(Some(&balance), Difficulty::Platinum).level_cap,
            0.0
        );
        // Gold makes a level 10 creature of `⌊10·1.5 + 20 + 0.5⌋` 35, and brings it back to 10.
        assert_eq!(played_level(10, Played::default(), &bronze), 10);
        assert_eq!(played_level(10, Played::default(), &gold), 35);
        assert_eq!(gold.on_bronze(35), 10);
        assert_eq!(gold.on_bronze(20), 1);
        assert_eq!(bronze.on_bronze(35), 35);
        // A sector's levels raised by gold's `OffLevel` and `LevelKap`, a bound of 0 kept.
        let values = SpawnValues {
            density: 50,
            lowest: 2,
            highest: 6,
        };
        assert_eq!(bronze.raised(&values), values);
        let raised = gold.raised(&values);
        assert_eq!((raised.lowest, raised.highest), (37, 126));
        let none = SpawnValues {
            lowest: 0,
            highest: 0,
            ..values
        };
        assert_eq!(gold.raised(&none), none);
        // A script's item at the hero's level within the sector's levels: on gold, the lowest
        // `37 + ⌊37·50/100⌋` 55 and the highest `126 + ⌊126·50/100⌋` 189.
        assert_eq!(gold.script_level(10, Some(&values)), 55);
        assert_eq!(gold.script_level(100, Some(&values)), 100);
        assert_eq!(gold.script_level(200, Some(&values)), 189);
        assert_eq!(bronze.script_level(1, Some(&values)), 2);
        assert_eq!(bronze.script_level(4, Some(&values)), 4);
        assert_eq!(bronze.script_level(30, Some(&values)), 6);
        // No levels, or a highest of 0, hold nothing.
        assert_eq!(gold.script_level(10, None), 10);
        assert_eq!(gold.script_level(10, Some(&none)), 10);
        // A container's item: a roll of `H` to `⌊1.05·H⌋` held at most at the raised lowest, the
        // greater of it and the least of 1 and the raised highest.
        struct Rolls(Vec<u32>);
        impl Dice for Rolls {
            fn below(&mut self, n: u32) -> u32 {
                let roll = self.0.remove(0);
                assert!(roll < n, "{roll} below {n}");
                roll
            }
        }
        let contained = |rules: &Rules, hero, values, rolls: Vec<u32>| -> u32 {
            let mut dice = Rolls(rolls);
            let level = rules.contained_level(hero, values, &mut dice);
            assert!(dice.0.is_empty(), "{:?} left", dice.0);
            level
        };
        // A hero of level 30 in the sector of 2 to 6: `R(30, 31)`, held at 2 on bronze; 1 to 4,
        // as the start's chest, at 1; on gold the lowest 55.
        assert_eq!(contained(&bronze, 30, Some(&values), vec![1]), 2);
        let start = SpawnValues {
            density: 50,
            lowest: 1,
            highest: 4,
        };
        assert_eq!(contained(&bronze, 30, Some(&start), vec![0]), 1);
        assert_eq!(contained(&gold, 30, Some(&values), vec![1]), 31);
        assert_eq!(contained(&gold, 60, Some(&values), vec![2]), 55);
        // A lowest of 0 the bound 1; a hero below the bound keeps its roll, the float a little
        // below 1.05 giving 20 at 20 (no roll), 41 at 40.
        let low = SpawnValues {
            lowest: 0,
            ..values
        };
        assert_eq!(contained(&bronze, 30, Some(&low), vec![0]), 1);
        assert_eq!(contained(&bronze, 20, Some(&none), vec![]), 20);
        assert_eq!(contained(&bronze, 1, Some(&values), vec![]), 1);
        // No levels: the bound a roll of its own, drawn first.
        assert_eq!(contained(&bronze, 40, None, vec![0, 1]), 40);
        assert_eq!(contained(&bronze, 40, None, vec![1, 1]), 41);
        // A reward's item: the container's bound, or 1 without levels, scaled by the difficulty
        // with a survival counter of 0, over the roll of `H` to `⌊1.05·H⌋` (#2872).
        let reward = |rules: &Rules, hero, values, rolls: Vec<u32>| -> u32 {
            let mut dice = Rolls(rolls);
            let level = rules.reward_level(hero, values, &mut dice);
            assert!(dice.0.is_empty(), "{:?} left", dice.0);
            level
        };
        assert_eq!(reward(&bronze, 30, Some(&values), vec![1]), 2);
        assert_eq!(reward(&bronze, 30, Some(&start), vec![0]), 1);
        assert_eq!(reward(&bronze, 40, None, vec![1]), 1);
        assert_eq!(reward(&bronze, 1, None, vec![]), 1);
        // On gold the lowest 55 scaled to `⌊55·1.5 + 20 + 0.5⌋`, 102 by the float 0.01 a little
        // below a hundredth, and 1 to 21 so.
        assert_eq!(reward(&gold, 60, Some(&values), vec![2]), 62);
        assert_eq!(reward(&gold, 200, Some(&values), vec![0]), 102);
        assert_eq!(reward(&gold, 30, None, vec![0]), 21);
        assert_eq!(reward(&gold, 30, Some(&none), vec![0]), 21);
        // A container's gold: the hero's level held at the highest plus `LevelKap`, unscaled.
        assert_eq!(bronze.gold_level(30, Some(&values)), 6);
        assert_eq!(bronze.gold_level(3, Some(&values)), 3);
        assert_eq!(gold.gold_level(200, Some(&values)), 126);
        assert_eq!(gold.gold_level(200, Some(&none)), 200);
        assert_eq!(gold.gold_level(200, None), 200);
    }

    #[test]
    fn the_bands_of_the_levels_are_the_balances_rows() {
        let row = |name: &str, offset: u16| BalanceVariable {
            name: name.to_owned(),
            offset,
            value: BalanceValue::F32(0.0),
        };
        let mut image = vec![0_u32; 40];
        for (i, value) in [0.5_f32, 0.7, 0.8, 0.9, 1.0].into_iter().enumerate() {
            image[i] = value.to_bits();
        }
        for (i, value) in [0_i32, 2, 10, 20, 35].into_iter().enumerate() {
            image[20 + i] = u32::from_ne_bytes(value.to_ne_bytes());
        }
        let balance = Balance {
            variables: vec![row("WaffenAll", 0), row("AllOverLv", 80)],
            image,
            ..Balance::default()
        };
        let rules = Rules::of(Some(&balance));
        let at = |level| weapons_factor(Some(Side::Defender), level, Rank::Common, &rules);
        assert!((at(1) - f64::from(0.7_f32)).abs() < 1e-9);
        // The second band, from the level 2: a step of 0.1 over one level.
        assert!((at(3) - 0.8).abs() < 1e-6);
        // A factor of 0 or below is 1.
        let mut negative = rules.clone();
        negative.bands.factors = [-1.0, -0.5, 0.75, 0.85, 0.95];
        assert_eq!(negative.bands.factor(1), 1.0);
    }

    /// [`taken`] of a blow of the factor `factor`, the level's factor `weapons` and the cap
    /// `cap`, of no gold.
    fn plain(sum: f32, factor: f32, weapons: f64, cap: Option<f64>) -> u32 {
        struct NoRoll;
        impl Dice for NoRoll {
            fn below(&mut self, _: u32) -> u32 {
                unreachable!("a blow of no gold rolls nothing")
            }
        }
        let blow = Blow {
            share: factor,
            weapons,
            cap,
            ..Blow::default()
        };
        taken(sum, blow, &mut NoRoll).0
    }

    #[test]
    fn a_goblins_strikes_at_the_seraphim_take_what_the_originals_took() {
        // The original's strikes of a goblin warrior (76) of level 1 at the Seraphim of level 1
        // (#615): its rolled physical damages after `ProzDmg` and her physical resistance, as
        // `0x43EEE0` took them, and the health she lost, 11, 10 and 10.
        let rules = Rules::default();
        let factor = weapons_factor(Some(Side::Defender), 1, Rank::Common, &rules);
        let resistance = 2.241_398;
        let lost = [
            (19.467, 17.457_025, 11),
            (17.369_999, 15.384_771, 10),
            (17.657_999, 15.669_065, 10),
        ];
        for (rolled, through, health) in lost {
            let sum = dealt(rolled, resistance, 1.0);
            assert!((sum - through).abs() < 1e-4, "{rolled}: {sum}");
            assert_eq!(plain(sum, 1.0, factor, None), health, "{rolled}");
            // Without the factor, the 17, 15 and 15 the game took before.
            assert!(plain(sum, 1.0, 1.0, None) >= 15);
        }
        // Half a strike, and at least 1.
        assert_eq!(plain(15.384_771, 0.5, factor, None), 5);
        assert_eq!(plain(0.4, 1.0, factor, None), 1);
    }

    #[test]
    fn a_creatures_damage_to_the_hero_is_held_by_its_level_and_the_difficulty() {
        let bronze = Rules::default();
        // Level 1 on bronze: (6·10)^1.5 · 0.32258 · 0.5, about 74.96.
        let cap = bronze.player_cap(1);
        assert!((cap - 74.957).abs() < 1e-2, "{cap}");
        // Twice that on niobium, the share 1.
        let niobium = Rules {
            cap: CAPS[4],
            ..Rules::default()
        };
        assert!((niobium.player_cap(1) - 2.0 * cap).abs() < 1e-6);
        // A strike above the cap takes the cap, rounded, one below it is kept, and none is held
        // without it.
        assert_eq!(plain(500.0, 1.0, 1.0, Some(cap)), 75);
        assert_eq!(plain(60.0, 1.0, 1.0, Some(cap)), 60);
        assert_eq!(plain(500.0, 1.0, 1.0, None), 500);
        // The hero struck by a creature carries the cap; a creature struck by the hero none.
        let combat = combat(&a_wolf(), 1, Holds::default(), &[], &bronze);
        let (_, _, blow) = weighed(combat, combat, Some(Side::Defender), (1, 1), &bronze);
        assert_eq!(blow.cap, Some(cap));
        let (_, _, blow) = weighed(combat, combat, Some(Side::Attacker), (1, 1), &bronze);
        assert_eq!(blow.cap, None);
    }

    #[test]
    fn the_share_of_the_exponent_is_held_at_099_only_from_1_up() {
        let close = |a: f32, b: f64| (f64::from(a) - b).abs() <= 1e-5 * b.abs().max(1.0);
        assert!(close(exponent(0), 1.0));
        assert!(close(exponent(98), -(0.01_f64).log2()));
        // 99 levels above, the share 0.995 stays (#407).
        assert!(close(exponent(99), -(0.005_f64).log2()));
        assert!(close(exponent(100), -(0.01_f64).log2()));
        assert!(close(exponent(150), -(0.01_f64).log2()));
        // The values of `0x43EEE0` that `opensacred-oracle` recorded 99 levels above (#363).
        assert!(close(
            dealt(1.0, 1000.0, exponent(99)),
            0.007_610_927_548_607
        ));
        assert!(close(dealt(15.0, 30.0, exponent(99)), 14.323_800_614_878));
        assert!(close(dealt(4.43, 4.48, exponent(99)), 4.406_881_828_101));
    }

    #[test]
    fn a_larger_exponent_takes_more_of_the_damage_through_the_resistance() {
        let mut rng = Rng::of(50, 39, 0);
        let attacker = Combat {
            attack: 10.0,
            defence: 0.0,
            damage: [[10.0, 10.0], [0.0; 2], [0.0; 2], [0.0; 2]],
            resistance: [0.0; 4],
            damping: [0; 4],
            speed: 140.0,
            pace: 130.0,
            multipliers: [1.0; KINDS],
            resistance_factors: [1.0; KINDS],
            spells: [1.0; KINDS],
            cast: CAST_SPEED,
            attributes: [0.0; 6],
            attack_factor: 1.0,
            defence_factor: 1.0,
        };
        let defender = Combat {
            resistance: [10.0, 0.0, 0.0, 0.0],
            ..attacker
        };
        // `10·(1 − 1/2²)` = 7.5 for `k` 2, rounded up to 8.
        assert_eq!(
            strike(
                &attacker,
                &defender,
                Blow {
                    k: 2.0,
                    ..Blow::default()
                },
                &mut rng
            ),
            Some(8)
        );
    }

    #[test]
    fn the_heros_health_has_no_factor_of_a_creature() {
        let rules = Rules {
            factor: 2.0,
            ..Rules::default()
        };
        let base = [22, 19, 25, 22, 22, 17];
        assert_eq!(
            most_health(base, 1, &[], 1.0, &rules),
            2 * hero_health(base, 1, &[], &Rules::default())
        );
        assert_eq!(
            hero_health(base, 1, &[], &Rules::default()),
            health_of(base, 1, None, 1.0, 1.0)
        );
    }

    #[test]
    fn a_hostile_creature_is_hardened_on_platinum_and_niobium() {
        let wolf = a_wolf();
        // Only a hostile creature, on platinum and niobium alone.
        assert_eq!(
            Rules::at(None, Difficulty::Platinum).hardened(true),
            Hardened::Platinum
        );
        assert_eq!(
            Rules::at(None, Difficulty::Platinum).hardened(false),
            Hardened::No
        );
        assert_eq!(
            Rules::at(None, Difficulty::Gold).hardened(true),
            Hardened::No
        );
        let rules = Rules::default();
        let grown = |b: u32| b + b * 9 / 10;
        let b3 = u32::from(wolf.attributes[3]);
        for (hardened, speed, pace, regeneration) in [
            (Hardened::No, 140.0, 130.0, 2 * grown(b3)),
            (Hardened::Platinum, 170.0, 160.0, 3 * grown(b3 * 3 / 2) / 2),
            (Hardened::Niobium, 200.0, 190.0, grown(2 * b3)),
        ] {
            let base = Base { hardened, ..wolf };
            let values = combat(&base, 10, Holds::default(), &[], &rules);
            assert_eq!((values.speed, values.pace), (speed, pace), "{hardened:?}");
            assert_eq!(
                fight_regeneration(&base, &rules),
                to_f32(regeneration),
                "{hardened:?}"
            );
        }
    }

    /// A creature of `base`'s regeneration value at level 10, with no skills.
    fn fight_regeneration(base: &Base, rules: &Rules) -> f32 {
        regeneration(base, 10, &[], rules)
    }

    #[test]
    fn regeneration_gives_one_health_for_each_4096_gathered() {
        // `2·a3`: a base of 22 at level 1, 44; at level 11, 2·(22 + 22) = 88.
        let base = Base {
            attributes: [0, 0, 0, 22, 0, 0],
            ..Base::default()
        };
        assert!((regeneration(&base, 1, &[], &Rules::default()) - 44.0).abs() < 1e-6);
        assert!((regeneration(&base, 11, &[], &Rules::default()) - 88.0).abs() < 1e-6);
        let mut regenerates = Regenerates::new(44.0);
        // 44 · 128 a second: 5,632 after one, a health and 5,632 − 4,096 = 1,536 kept as its
        // low ten bits, 512.
        assert_eq!(regenerates.gather(128.0, 0.5, false), 0);
        assert_eq!(regenerates.gather(128.0, 0.5, false), 1);
        assert_eq!(regenerates.kept, 512);
        // At its most it keeps nothing.
        assert_eq!(regenerates.gather(128.0, 0.5, true), 0);
        assert_eq!(regenerates.kept, 0);
    }

    #[test]
    fn the_ticks_mask_takes_the_overshoot_of_a_fast_regeneration() {
        // The Seraphim of level 30 alone (#616): 170 · 128 = 21,760 a second, on ticks of 6 and 7
        // frames, 0.1 and 0.1167 s. Each tick adds 2,176 or 2,538 and each 4,096 crossed keeps
        // only its overshoot's low ten bits: about 4.6 a second where 5.31 would be gathered, as
        // the original's 4.55 measured.
        let mut regenerates = Regenerates::new(170.0);
        let (mut seconds, mut gained) = (0.0, 0);
        for tick in 0..200 {
            let step = if tick % 2 == 0 { 0.1 } else { 0.116_666_67 };
            seconds += step;
            gained += regenerates.gather(128.0, step, false);
        }
        let rate = f64::from(gained) / f64::from(seconds);
        assert!((4.4..4.8).contains(&rate), "{rate}");
        // The Seraphim of level 1 (44) adds below 1,024 a tick and loses only the fractions.
        let mut regenerates = Regenerates::new(44.0);
        let gained: u32 = (0..200)
            .map(|tick| {
                regenerates.gather(128.0, if tick % 2 == 0 { 0.1 } else { 0.116_666_67 }, false)
            })
            .sum();
        assert_eq!(gained, 29);
    }

    #[test]
    fn the_hero_regenerates_by_its_fight_and_the_hostiles_near() {
        let rules = Rules::default();
        let rate = |hero, hostile| rules.regeneration_rate(hero, hostile, false);
        // An NPC at `RegInFight` always, the hero in the fight, a hostile within 350 (#474).
        assert!((rate(false, None) - 36.0).abs() < f32::EPSILON);
        assert!((rate(true, Some(349.0)) - 36.0).abs() < f32::EPSILON);
        // Else `RegEnemyNear` with a hostile within 1,000, `RegNoEnemy` without.
        assert!((rate(true, Some(350.0)) - 48.0).abs() < f32::EPSILON);
        assert!((rate(true, Some(1_000.0)) - 48.0).abs() < f32::EPSILON);
        assert!((rate(true, Some(1_001.0)) - 128.0).abs() < f32::EPSILON);
        assert!((rate(true, None) - 128.0).abs() < f32::EPSILON);
        // With a bow or a crossbow, in the fight within 1,000 (#2914).
        let shooting = |hostile| rules.regeneration_rate(true, hostile, true);
        assert!((shooting(Some(600.0)) - 36.0).abs() < f32::EPSILON);
        assert!((shooting(Some(999.0)) - 36.0).abs() < f32::EPSILON);
        assert!((shooting(Some(1_000.0)) - 48.0).abs() < f32::EPSILON);
        assert!((in_fight_within(false) - 350.0).abs() < f32::EPSILON);
        assert!((in_fight_within(true) - 1_000.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_kill_earns_the_creatures_experience_by_the_levels() {
        let rules = Rules::default();
        let worth = [20, 5];
        // Of the hero's level, or one above, the whole `a + E·b`.
        assert_eq!(experience_of(worth, 1, 1, &rules), 25);
        assert_eq!(experience_of(worth, 2, 1, &rules), 30);
        // Above `ObereEXPVoll`, less by `ObereEXPVoll/r`: 35 · 1.1/1.2.
        assert_eq!(experience_of(worth, 3, 1, &rules), 32);
        // Below the hero's: at the threshold 0.04, above it `(r − t)/(1 − t)`.
        assert_eq!(experience_of(worth, 2, 5, &rules), 1);
        assert_eq!(experience_of(worth, 3, 5, &rules), 11);
        // Bronze's `ProzExp` and the balance's values.
        let more = Rules {
            experience: [2.0, 0.85, 1.0, 1.1],
            ..Rules::default()
        };
        assert_eq!(experience_of(worth, 1, 1, &more), 50);
        // A blue potion's 0.5 adds half the base before the weighing: 25 · 1.5, then 35 · 1.5
        // times 1.1/1.2.
        assert_eq!(experience_with(worth, 1, 1, &rules, (0.5, 0.0)), 37);
        assert_eq!(experience_with(worth, 3, 1, &rules, (0.5, 0.0)), 48);
        assert_eq!(experience_with(worth, 3, 1, &rules, (0.0, 0.0)), 32);
    }

    #[test]
    fn a_hero_from_level_92_weighs_by_a_threshold_of_its_own() {
        // The original's factors (`opensacred-oracle`'s vectors of `0x551530`, #1454): from level
        // 92 the threshold is `(H − 6)/(H + 9)`, 86/101 at 92, so that a creature of level 80
        // weighs `(89 − 86)/(101 − 86)`, not by `UnterExpAnteil`'s 0.85.
        let levels = (0.85, 1.0, 1.1);
        let near = |level, hero, original: f32| {
            let ours = weighing(level, hero, levels);
            assert!(
                (ours - original).abs() < 1e-6,
                "{level} against {hero}: {ours}, the original's {original}"
            );
        };
        near(80, 92, 0.2);
        near(91, 92, 0.933_333_35);
        near(92, 93, 0.933_333_1);
        near(50, 92, 0.04);
        // Above `ObereEXPVoll`, `ObereEXPVoll/r`.
        near(150, 92, 0.698_742_15);
    }

    #[test]
    fn every_creature_strikes_at_140_per_cent_but_the_wood_elf() {
        assert!((attack_speed(76) - 140.0).abs() < f32::EPSILON);
        assert!((attack_speed(5) - 100.0).abs() < f32::EPSILON);
        let goblin = combat(&a_goblin(), 1, Holds::default(), &[], &Rules::default());
        assert!((goblin.clip_speed() - 1.4).abs() < 1e-6);
    }

    #[test]
    fn every_creature_casts_at_120_per_cent_but_the_wood_elf_at_100() {
        assert!((cast_speed(76) - 120.0).abs() < f32::EPSILON);
        assert!((cast_speed(5) - 100.0).abs() < f32::EPSILON);
        let goblin = combat(&a_goblin(), 1, Holds::default(), &[], &Rules::default());
        assert!((goblin.cast - 120.0).abs() < f32::EPSILON);
        let elf = Base {
            id: 5,
            ..a_goblin()
        };
        let elf = combat(&elf, 1, Holds::default(), &[], &Rules::default());
        assert!((elf.cast - 100.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_levels_end_at_the_originals_experience() {
        assert_eq!(
            [1, 2, 3, 4, 5, 9, 10].map(level_end),
            [300, 1_200, 3_000, 5_900, 10_200, 49_500, 66_900]
        );
        // The top level's end, one above the original's cap of the experience.
        assert_eq!(level_end(TOP_LEVEL), 2_586_931_600);
        assert_eq!(level_of(299, 1), 1);
        assert_eq!(level_of(300, 1), 2);
        assert_eq!(level_of(1_199, 1), 2);
        assert_eq!(level_of(1_200, 2), 3);
        assert_eq!(level_of(49_500, 3), 10);
        assert_eq!(level_of(u64::MAX, 1), TOP_LEVEL);
    }

    #[test]
    fn a_level_gives_an_attribute_point_and_skill_points_by_the_slots() {
        let rules = Rules::default();
        let mut experience = Experience::default();
        assert!(!experience.add(299, &rules));
        // Level 2: one attribute point, one skill point.
        assert!(experience.add(1, &rules));
        assert_eq!(
            (
                experience.level,
                experience.attribute_points,
                experience.skill_points
            ),
            (2, 1, 1)
        );
        // Level 3: another attribute point, two skill points, a third skill to learn.
        assert!(experience.add(900, &rules));
        assert_eq!(
            (
                experience.level,
                experience.attribute_points,
                experience.skill_points
            ),
            (3, 2, 3)
        );
        assert_eq!(experience.to_learn, 1);
    }

    #[test]
    fn an_attribute_point_spent_raises_the_attribute_and_its_parts() {
        let rules = Rules::default();
        let mut experience = Experience {
            attribute_points: 2,
            ..Experience::default()
        };
        let mut base = Base::of(&recordless(163));
        let before = combat(&base, 1, Holds::default(), &[], &rules);
        assert!(base.raise_attribute(0, &mut experience));
        assert!(base.raise_attribute(0, &mut experience));
        assert!(!base.raise_attribute(0, &mut experience));
        assert_eq!(
            (base.extras, experience.attribute_points),
            ([2, 0, 0, 0, 0, 0], 0)
        );
        // `a0` 27: `A = (a0 + a2)/2` by 1 more, `D = 0.2·a0 + 0.8·a2` by 0.4.
        let after = combat(&base, 1, Holds::default(), &[], &rules);
        assert!(
            (after.attack - before.attack - 1.0).abs() < 1e-4,
            "{after:?}"
        );
        assert!(
            (after.defence - before.defence - 0.4).abs() < 1e-4,
            "{after:?}"
        );
        // The physical multiplier by `e0/BalCharPD`, the most health by `a0 + a3` over `S`: the
        // Dwarf's 133 at level 1 becomes ⌊S^g·52/50·10/31⌋, 138, with a point on each of `a0`
        // and `a3`.
        assert!(after.damage[0][1] > before.damage[0][1]);
        let dwarf = Base {
            attributes: [26, 18, 25, 24, 0, 8],
            ..Base::default()
        };
        let held = Holds::default();
        assert_eq!(hero_health_held(&dwarf, 1, &held, &[], &rules), 133);
        let spent = Base {
            extras: [1, 0, 0, 1, 0, 0],
            ..dwarf
        };
        assert_eq!(hero_health_held(&spent, 1, &held, &[], &rules), 138);
    }

    #[test]
    fn the_items_bonuses_to_the_attributes_raise_the_most_health() {
        let rules = Rules::default();
        // The Dwarf at level 1, `S` 50: an item of 2 to `a0` (815) and 1 to `a3` (818), the
        // most `⌊S^g·53/50·10/31⌋` where the bare base's is 133; one to `a1` (817) changes
        // nothing, and a set's 1 to `a3` adds as an item's does.
        let dwarf = Base {
            attributes: [26, 18, 25, 24, 0, 8],
            ..Base::default()
        };
        let bonus = |effect: u32, value: i16| Bonus {
            condition: 0,
            effect,
            value,
        };
        let mut item = ItemValues::default();
        item.bonuses[0] = bonus(815, 2);
        item.bonuses[1] = bonus(818, 1);
        item.bonuses[2] = bonus(817, 5);
        let held = Holds {
            items: vec![item],
            ..Holds::default()
        };
        let bare = hero_health_held(&dwarf, 1, &Holds::default(), &[], &rules);
        let with = hero_health_held(&dwarf, 1, &held, &[], &rules);
        let s: f64 = 50.0;
        let g = 1.5 + f64::from(HEALTH_EXPONENT) * 10.0;
        assert_eq!(bare, 133);
        assert_eq!(
            f64::from(with),
            (s.powf(g) * 53.0 / 50.0 * 10.0 / 31.0).trunc()
        );
        let mut sets = held.clone();
        sets.sets.attributes[3] = 1.0;
        assert!(hero_health_held(&dwarf, 1, &sets, &[], &rules) > with);
        // A bonus taking an attribute below 0 holds it at 0.
        let mut drain = ItemValues::default();
        drain.bonuses[0] = bonus(815, -100);
        let drained = Holds {
            items: vec![drain],
            ..Holds::default()
        };
        let low = hero_health_held(&dwarf, 1, &drained, &[], &rules);
        assert_eq!(
            f64::from(low),
            (s.powf(g) * 24.0 / 50.0 * 10.0 / 31.0).trunc()
        );
        // A creature's most health takes them as well.
        assert!(
            most_health_held(&dwarf, 1, &held, &[], 1.0, &rules)
                > most_health_held(&dwarf, 1, &Holds::default(), &[], 1.0, &rules)
        );
    }

    #[test]
    fn agility_raises_both_multipliers_and_concentration_every_weapon_art() {
        let rules = Rules::default();
        let dwarf = Base {
            id: 8,
            attributes: [26, 18, 25, 24, 0, 8],
            ..Base::default()
        };
        let bonus = |effect: u32, value: i16| Bonus {
            condition: 0,
            effect,
            value,
        };
        let holding = |bonuses: &[(u32, i16)]| {
            let mut item = ItemValues::default();
            for (slot, &(effect, value)) in bonuses.iter().enumerate() {
                item.bonuses[slot] = bonus(effect, value);
            }
            Holds {
                items: vec![item],
                ..Holds::default()
            }
        };
        // The Dwarf's ring of 848 at 6 (#2370): a hundredth of it to `A`'s and `D`'s
        // multipliers each, as 809 and 810 at 6 together give it.
        let agile = holding(&[(AGILITY, 6)]);
        let pair = holding(&[(809, 6), (810, 6)]);
        let values = |holds: &Holds| {
            let skills = hero_skills(&dwarf, 29, holds);
            let c = combat(&dwarf, 29, holds.clone(), &skills, &rules);
            (c.attack, c.defence)
        };
        assert_eq!(values(&agile), values(&pair));
        assert!(values(&agile).0 > values(&Holds::default()).0);
        // His helmet's 845 at 1: every weapon art's bonus, which no other effect gives.
        let focused = holding(&[(CONCENTRATION, 1), (AGILITY, 6)]);
        assert_eq!(concentration(&dwarf, 29, &focused), 1);
        assert_eq!(concentration(&dwarf, 29, &agile), 0);
    }

    #[test]
    fn a_skill_point_raises_a_held_skill_below_the_heros_level() {
        let mut experience = Experience {
            skill_points: 3,
            ..Experience::default()
        };
        let mut base = Base::of(&recordless(163));
        base.skills = [12, 25, 0, 0, 0, 0, 0, 0];
        assert_eq!(skills(&base, 1, true), [(12, 1), (25, 1)]);
        // At level 1 the base is at the hero's level; an empty slot has no skill.
        assert!(!base.raise_skill(0, 1, &mut experience));
        assert!(!base.raise_skill(2, 5, &mut experience));
        assert!(base.raise_skill(0, 3, &mut experience));
        assert!(base.raise_skill(0, 3, &mut experience));
        assert!(!base.raise_skill(0, 3, &mut experience));
        assert_eq!(experience.skill_points, 1);
        assert_eq!(skills(&base, 3, true), [(12, 3), (25, 1)]);
    }

    #[test]
    fn a_skills_effects_list_its_curves_at_its_level() {
        let rules = Rules::default();
        let value = |names: &[&str], value: &str| {
            EffectLine::Value(
                names.iter().map(|&n| n.to_owned()).collect(),
                value.to_owned(),
            )
        };
        // The Seraphim's Magic Lore at 5 and at 6, as the original's window shows them (seen).
        assert_eq!(
            skill_effects(14, 5, 14, false, &rules),
            [
                value(&["1080", "1078"], "+39%"),
                value(&["1080", "1080"], "+39%"),
                value(&["1080", "1079"], "+39%"),
                value(&["1080", "1081"], "+39%"),
            ]
        );
        assert_eq!(
            skill_effects(14, 6, 14, false, &rules)[0],
            value(&["1080", "1078"], "+46%")
        );
        // The parry's by the shield, unsigned; an art's skill and the bow's speed after it.
        assert_eq!(
            skill_effects(9, 1, 1, true, &rules),
            [value(&["1075"], "25%")]
        );
        assert_eq!(
            skill_effects(15, 1, 1, false, &rules),
            [value(&["1107", "9414"], "+6%"), value(&["1100"], "+6%")]
        );
        assert_eq!(
            skill_effects(25, 1, 1, false, &rules),
            [value(&["1107", "1147"], "+12%")]
        );
        // None at level 0 nor of the skill 30.
        assert!(skill_effects(14, 0, 14, false, &rules).is_empty());
        assert!(skill_effects(30, 5, 14, false, &rules).is_empty());
        // The smithing's lines: its item's level, the next's and the cost, 125 % of the smith's
        // price at the level 1, as the price takes it (#1740), where the original prints 1.25 %.
        assert_eq!(
            skill_effects(33, 1, 10, false, &rules)[1..],
            [
                EffectLine::Colon("UI_TOOLTIP_SCHMIEDEN_ITEM".into(), "10".into()),
                EffectLine::Colon("UI_TOOLTIP_SCHMIEDEN_NEXT".into(), "20".into()),
                EffectLine::Colon("UI_TOOLTIP_SCHMIEDEN_COST".into(), "125.00%".into()),
            ]
        );
    }

    #[test]
    fn a_skill_learnt_takes_the_first_empty_slot_and_keeps_the_points_count() {
        let rules = Rules::default();
        let mut experience = Experience::default();
        let mut base = Base::of(&recordless(163));
        base.skills = [12, 25, 0, 0, 0, 0, 0, 0];
        base.learnable = [12, 25, 1, 3, 4, 10, 9, 22, 7, 8, 0, 0, 0, 0, 0, 0];
        // The list less the skills held, the first eight.
        assert_eq!(base.learnable_now(), [1, 3, 4, 10, 9, 22, 7, 8]);
        assert!(!base.learn(1, &mut experience));
        // Level 3 opens a slot.
        assert!(experience.add(1200, &rules));
        assert_eq!(
            (
                experience.level,
                experience.to_learn(),
                experience.skill_points
            ),
            (3, 1, 3)
        );
        let mut unlearnt = experience;
        assert!(base.learn(4, &mut experience));
        assert!(!base.learn(3, &mut experience));
        assert_eq!(base.skills, [12, 25, 4, 0, 0, 0, 0, 0]);
        assert_eq!(skills(&base, 3, true), [(12, 1), (25, 1), (4, 1)]);
        assert_eq!(base.learnable_now(), [1, 3, 10, 9, 22, 7, 8]);
        // Level 4 counts the learnt slot as it did the open one: ⌈3/2⌉ more either way.
        assert!(experience.add(level_end(3) - experience.points, &rules));
        assert!(unlearnt.add(level_end(3) - unlearnt.points, &rules));
        assert_eq!((experience.skill_points, unlearnt.skill_points), (5, 5));
    }

    #[test]
    fn a_skill_given_takes_no_points_and_counts_as_learnt() {
        let rules = Rules::default();
        let mut experience = Experience::default();
        let mut base = Base::of(&recordless(163));
        base.skills = [2, 10, 0, 0, 0, 0, 0, 0];
        // The Dwarf's smithing at 5, Constitution raised to 3, at level 1 with no points.
        assert!(base.give_skill(33, 5, &mut experience));
        assert!(base.give_skill(10, 3, &mut experience));
        assert!(!base.give_skill(0, 1, &mut experience));
        assert_eq!(base.skills, [2, 10, 33, 0, 0, 0, 0, 0]);
        assert_eq!(skills(&base, 1, true), [(2, 1), (10, 3), (33, 5)]);
        assert_eq!((experience.skill_points, experience.to_learn()), (0, 0));
        // A base asked below the slot's keeps it.
        assert!(base.give_skill(33, 2, &mut experience));
        assert_eq!(skills(&base, 1, true)[2], (33, 5));
        // The given slot counts in the points as a learnt one: ⌈3/2⌉ at level 2.
        assert!(experience.add(level_end(1), &rules));
        assert_eq!(experience.skill_points, 2);
        base.skills = [2, 10, 33, 1, 3, 4, 5, 6];
        assert!(!base.give_skill(7, 1, &mut experience));
    }

    #[test]
    fn the_items_bonuses_raise_the_skills_they_name_and_849_every_one() {
        // The Seraphim's Magic Lore (14) and Weapon Lore (2).
        let mut base = Base::of(&recordless(1));
        base.skills = [14, 2, 0, 0, 0, 0, 0, 0];
        base.attributes = [20, 20, 20, 20, 20, 20];
        let item = |bonuses: &[(u16, u32, i16)]| {
            let mut values = ItemValues::default();
            for (slot, &(condition, effect, value)) in values.bonuses.iter_mut().zip(bonuses) {
                *slot = Bonus {
                    condition,
                    effect,
                    value,
                };
            }
            values
        };
        let items = [
            // Magic Lore +2, a skill not held, and every skill +1.
            item(&[(0, 613, 2), (0, 620, 5), (0, 849, 1)]),
            // Weapon Lore +3 for another class does not hold.
            item(&[(0x0200, 601, 3)]),
            // Weapon Lore by 10 % of the attribute 1 (`a0` grown to 20 + 2 at level 2): 2.
            item(&[(0, 601 | 1 << 16, 10)]),
        ];
        let holding = |items: &[ItemValues]| Holds {
            items: items.to_vec(),
            ..Holds::default()
        };
        assert_eq!(
            skill_bonuses(&base, 2, &holding(&items)),
            [3, 3, 1, 1, 1, 1, 1, 1]
        );
        assert_eq!(hero_skills(&base, 2, &holding(&items)), [(14, 4), (2, 4)]);
        // A loss is held at 0.
        let cursed = [item(&[(0, 613, -5)])];
        assert_eq!(hero_skills(&base, 2, &holding(&cursed)), [(14, 1), (2, 1)]);
        // A set's skill goes to the slot that holds it, as the items' do (#1727).
        let set = Holds {
            sets: crate::set_bonuses::Stats {
                skills: vec![(2, 3), (20, 5)],
                ..crate::set_bonuses::Stats::default()
            },
            ..holding(&items)
        };
        assert_eq!(hero_skills(&base, 2, &set), [(14, 4), (2, 7)]);
    }

    #[test]
    fn each_difficulty_fades_its_own_outgrown_heros_kills() {
        let row = |i: usize| START_LEVELS[i];
        assert_eq!(start_levels(Difficulty::Bronze, row), Some([60.0, 100.0]));
        assert_eq!(start_levels(Difficulty::Silver, row), Some([100.0, 140.0]));
        assert_eq!(start_levels(Difficulty::Gold, row), Some([140.0, 180.0]));
        assert_eq!(
            start_levels(Difficulty::Platinum, row),
            Some([180.0, 206.0])
        );
        assert_eq!(start_levels(Difficulty::Niobium, row), None);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        // Silver: whole up to 110, then (141 − H)/31.
        let silver = Rules::at(None, Difficulty::Silver).start_levels;
        assert!(near(fade(110.0, silver), 1.0));
        assert!(near(fade(120.0, silver), 21.0 / 31.0));
        // Gold: (181 − H)/31 above 150.
        let gold = Rules::at(None, Difficulty::Gold).start_levels;
        assert!(near(fade(150.0, gold), 1.0));
        assert!(near(fade(160.0, gold), 21.0 / 31.0));
        // Platinum: (207 − H)/17 above 190, nothing from 207.
        let platinum = Rules::at(None, Difficulty::Platinum).start_levels;
        assert!(near(fade(190.0, platinum), 1.0));
        assert!(near(fade(200.0, platinum), 7.0 / 17.0));
        assert!(near(fade(210.0, platinum), 0.0));
        // Niobium: no fade.
        assert!(near(
            fade(216.0, Rules::at(None, Difficulty::Niobium).start_levels),
            1.0
        ));
        // A silver hero of 80 earns its whole, where a bronze one's fades.
        let worth = [52, 48];
        assert!(
            experience_of(worth, 80, 80, &Rules::at(None, Difficulty::Silver))
                > experience_of(worth, 80, 80, &Rules::default())
        );
    }

    #[test]
    fn a_flying_bosss_health_and_the_dampings_go_by_the_difficulty() {
        for (difficulty, flyer, damping) in [
            (Difficulty::Bronze, 1.8, 15),
            (Difficulty::Silver, 2.8, 30),
            (Difficulty::Gold, 4.0, 45),
            (Difficulty::Platinum, 4.0, 60),
            (Difficulty::Niobium, 4.0, 75),
        ] {
            let rules = Rules::at(None, difficulty);
            let boss = Rank::Boss.health(54, 10, &rules);
            assert!((boss - 2.5 * flyer).abs() < 1e-5, "{difficulty:?}: {boss}");
            // The types 701, 137 and 53 thrice, whatever the difficulty; another class alone.
            assert!((Rank::Champion.health(53, 9, &rules) - 6.0).abs() < 1e-5);
            assert!((Rank::Boss.health(76, 4, &rules) - 2.5).abs() < 1e-5);
            assert!((Rank::Common.health(54, 10, &rules) - 1.0).abs() < 1e-5);
            let base = Base {
                damping: [[0; 5], [15, 30, 45, 60, 75], [0; 5], [10, 20, 30, 40, 50]],
                ..Base::default()
            };
            let combat = combat(&base, 1, Holds::default(), &[], &rules);
            assert_eq!(
                combat.damping,
                [0, damping, 0, damping * 2 / 3],
                "{difficulty:?}"
            );
        }
    }

    #[test]
    fn a_follower_takes_the_heros_level_held_by_its_own_sector() {
        let rules = Rules::default();
        let start = SpawnValues {
            density: 0,
            lowest: 1,
            highest: 4,
        };
        let deep = SpawnValues {
            highest: 40,
            ..start
        };
        let common = (Rank::Common, 679, false);
        // A hero of level 15 hires at the start: its sector's 4, as seen; deeper the hero's.
        assert_eq!(follower_level(15, common, Some(&start), &rules), 4);
        assert_eq!(follower_level(15, common, Some(&deep), &rules), 15);
        // The type 701 at most 300; a boss two above its sector's highest.
        assert_eq!(
            follower_level(90, (Rank::Common, 701, false), Some(&start), &rules),
            90
        );
        assert_eq!(
            follower_level(15, (Rank::Boss, 679, false), Some(&start), &rules),
            6
        );
        // On bronze the scale keeps the hero's level.
        assert_eq!(follower_scale(15, &rules), 15);
        assert_eq!(follower_scale(0, &rules), 1);
    }

    #[test]
    fn a_high_heros_kills_earn_less_by_the_cap_the_decay_and_the_fade() {
        let rules = Rules::default();
        let worth = [52, 48];
        // Up to level 50 the whole; at 60 by (50/60)².
        assert_eq!(experience_of(worth, 1, 1, &rules), 100);
        let at_60 = experience_of(worth, 60, 60, &rules);
        assert!(
            (to_f32(at_60) - 2_932.0 * 2_500.0 / 3_600.0).abs() <= 1.0,
            "{at_60}"
        );
        // At 80 also by the fade of bronze, (101 − 80)/31.
        let at_80 = experience_of(worth, 80, 80, &rules);
        let expected = 3_892.0 * 2_500.0 / 6_400.0 * 21.0 / 31.0;
        assert!((to_f32(at_80) - expected).abs() <= 1.0, "{at_80}");
        // From 101 on bronze, 1 a kill.
        assert_eq!(experience_of(worth, 101, 101, &rules), 1);
        assert!((decay(110) - 0.985_f32.powi(11)).abs() < 1e-5);
        assert!((decay(99) - 1.0).abs() < f32::EPSILON);
    }

    /// The template 29 of `wpmod.bin`, of the daggers 1712 and others (docs/re/items.md).
    fn dagger_template() -> WeaponModifier {
        let mut words = vec![
            1764, 1728, 1774, 1712, 0, 4, 50, 10, 100, 64, 77, 8, 23, 36, 8, 23, 36, 0, 23, 36, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 100, 20, 80, 0, 15, 25, 1, 0,
        ];
        words.resize(53, 0);
        WeaponModifier {
            words,
            entries: Vec::new(),
        }
    }

    #[test]
    fn a_goblins_dagger_of_level_1_does_12_to_15_by_its_template() {
        let templates = Templates::new(&[dagger_template()], &[]);
        let mut rng = Rng::of(51, 39, 0);
        let made: Vec<ItemValues> = (0..400)
            .filter_map(|_| templates.make(1712, 1, (Difficulty::Bronze, 0), &mut rng))
            .collect();
        assert_eq!(made.len(), 400);
        // Physical alone in most: 12 to 15; with an element, its most and the physical's sum
        // to 14 or 15.
        let alone = made
            .iter()
            .filter(|v| v.damage[1..].iter().all(|ends| ends[1] == 0.0))
            .count();
        assert!((300..380).contains(&alone), "{alone}");
        for values in &made {
            let most: f32 = values.damage.iter().map(|ends| ends[1]).sum();
            if values.damage[1..].iter().all(|ends| ends[1] == 0.0) {
                assert_eq!(values.damage[0], [12.0, 15.0]);
            } else {
                assert!((13.0..=16.0).contains(&most), "{values:?}");
            }
            assert!((5.0..=21.0).contains(&values.attack) && values.defence == 0.0);
        }
        // At level 5, 17 to 20.
        let level_5 = (0..50)
            .filter_map(|_| templates.make(1712, 5, (Difficulty::Bronze, 0), &mut rng))
            .find(|v| v.damage[1..].iter().all(|ends| ends[1] == 0.0));
        assert_eq!(level_5.map(|v| v.damage[0]), Some([17.0, 20.0]));
        // No template, no values.
        assert_eq!(
            templates.make(9999, 1, (Difficulty::Bronze, 0), &mut rng),
            None
        );
    }

    #[test]
    fn the_difficulty_moves_a_made_items_damage_toward_magic_and_its_triples_class_it() {
        // Magic always at 50 % of the budget, physical always, and two triples: the Mage's class
        // (14) and the skill 11 at the level over 5.
        let mut template = dagger_template();
        template.words[8] = 100;
        template.words[11] = 0;
        template.words[14..17].copy_from_slice(&[100, 50, 50]);
        template.words[17] = 0;
        template.words[41..44].copy_from_slice(&[100, 0, 0]);
        template.words[44..47].copy_from_slice(&[100, 5, 5]);
        template.words[50..52].copy_from_slice(&[14, 111]);
        let templates = Templates::new(&[template], &[]);
        let mut rng = Rng::of(51, 39, 0);
        let share = |difficulty| {
            let values = templates
                .make(1712, 20, (difficulty, 0), &mut Rng::of(51, 39, 0))
                .unwrap();
            let sum: f32 = values.damage.iter().map(|ends| ends[1]).sum();
            values.damage[2][1] / sum
        };
        // Niobium's term 1.34 lifts the magic's share and takes its part from the physical.
        assert!(share(Difficulty::Niobium) > share(Difficulty::Bronze) + 0.1);
        let values = templates
            .make(1712, 20, (Difficulty::Bronze, 0), &mut rng)
            .unwrap();
        assert_eq!((values.classes, values.skill), (0x4, [11, 4]));
        // The difficulty it was made on, plus one, as the maker's flags' top byte (#2807).
        assert_eq!(values.difficulty, 1);
        let gold = templates
            .make(1712, 20, (Difficulty::Gold, 0), &mut rng)
            .unwrap();
        assert_eq!(gold.difficulty, 3);
    }

    /// The words from `+4` of the Seraphim's weapon of her template, the record 7901 (docs/02 §9):
    /// physical damage 21 to 23 (`+0x1C`, `+0x24`), `A` 5 and `D` 2 (`+0x2C`, `+0x2E`), the
    /// effects 811 and 812 of the values 14 and 2 in its first two bonus slots (`+0x4A`, `+0x6A`);
    /// a poison resistance of 12 too.
    fn blade() -> Vec<u16> {
        let mut words = vec![0; 63];
        for (offset, value) in [
            // A bronze socket and a gold one.
            (0x0C, 0x0301),
            (0x1C, 21),
            (0x24, 23),
            (0x2C, 5),
            (0x2E, 2),
            (0x38, 12),
            (0x4A, 811),
            (0x4E, 812),
            (0x6A, 14),
            (0x6C, 2),
        ] {
            words[(offset - 4) / 2] = value;
        }
        words
    }

    /// The arts' speeds by the attributes `MagicRegen` (4) and `PhysicalRegen` (3), grown by the
    /// level and raised by the items, and the items' bonuses 813 and 814.
    #[test]
    fn the_arts_speeds_follow_the_regeneration_attributes_and_the_items() {
        let base = Base {
            id: 1,
            attributes: [10, 10, 10, 50, 20, 10],
            ..Base::default()
        };
        assert_eq!(
            arts_speeds(&base, 1, &Holds::default()),
            arts::Speeds {
                spells: 1.2,
                weapon_arts: 1.5
            }
        );
        // At level 11 the attributes grow by their tenth each level: 40 and 100.
        assert_eq!(
            arts_speeds(&base, 11, &Holds::default()),
            arts::Speeds {
                spells: 1.4,
                weapon_arts: 2.0
            }
        );
        let mut bonuses = [Bonus::default(); BONUSES];
        for (slot, effect, value) in [(0, 813, 10), (1, 818, 10)] {
            bonuses[slot] = Bonus {
                condition: 0,
                effect,
                value,
            };
        }
        let holds = Holds {
            items: vec![ItemValues {
                bonuses,
                ..ItemValues::default()
            }],
            ..Holds::default()
        };
        // The spells' 1.1 · 1.2, the weapon arts' by `PhysicalRegen` 50 + 10.
        assert_eq!(
            arts_speeds(&base, 1, &holds),
            arts::Speeds {
                spells: 1.32,
                weapon_arts: 1.6
            }
        );
    }

    #[test]
    fn a_records_words_give_the_items_values() {
        let mut bonuses = [Bonus::default(); BONUSES];
        bonuses[0] = Bonus {
            condition: 0,
            effect: 811,
            value: 14,
        };
        bonuses[1] = Bonus {
            condition: 0,
            effect: 812,
            value: 2,
        };
        assert_eq!(
            ItemValues::of_record(&blade()),
            ItemValues {
                damage: [[21.0, 23.0], [0.0; 2], [0.0; 2], [0.0; 2]],
                resistance: [0.0, 0.0, 0.0, 12.0],
                attack: 5.0,
                defence: 2.0,
                bonuses,
                class: 0,
                scale: 0,
                family: 0,
                sockets: [1, 3, 0, 0, 0, 0, 0, 0],
                classes: 0,
                skill: [0; 2],
                quality: 0,
                difficulty: 0,
            }
        );
        assert_eq!(ItemValues::of_record(&[]), ItemValues::default());
        // A record's quality and difficulty, the flags' bits 16 to 19 and 24 to 27.
        let mut made = blade();
        made[1] = 0x1302;
        let values = ItemValues::of_record(&made);
        assert_eq!((values.quality, values.difficulty), (2, 3));
    }

    #[test]
    fn the_heros_bonuses_are_summed_by_condition_and_effect_and_sorted() {
        let bonus = |condition, effect, value| Bonus {
            condition,
            effect,
            value,
        };
        let mut sword = ItemValues::default();
        sword.bonuses[0] = bonus(0, 1071, 1);
        sword.bonuses[1] = bonus(0x2000, 801, 10);
        sword.bonuses[2] = bonus(0, 816, 3);
        let mut ring = ItemValues::default();
        ring.bonuses[0] = bonus(0, 816, 2);
        ring.bonuses[1] = bonus(0, 801, 5);
        ring.bonuses[2] = bonus(0, 650, 4);
        let listed: Vec<(u16, u32, f32)> = listed_bonuses(&[sword, ring])
            .iter()
            .map(|l| (l.condition, l.effect, l.value))
            .collect();
        // The 801s alike without the bit 13, the 816s summed; 800 to 999, then the arts, then
        // 600 to 799.
        assert_eq!(
            listed,
            [(0, 801, 15.0), (0, 816, 5.0), (0, 1071, 1.0), (0, 650, 4.0)]
        );
    }

    #[test]
    fn the_sets_bonuses_count_in_the_values() {
        let rules = Rules::default();
        let seraphim = Base {
            id: 1,
            ..a_goblin()
        };
        let plain = combat(&seraphim, 1, Holds::default(), &[], &rules);
        // Set 22 at 5 and set 7 at 3 on bronze (#1727): the fire resistance +30 and its factor
        // +1, the attack speed +20, and set 51's pace times 1.15 at 4.
        let worn = crate::set_bonuses::Worn::of(
            (0..5)
                .map(|i| (7000 + i, 22))
                .chain((0..3).map(|i| (7100 + i, 7)))
                .chain((0..4).map(|i| (7200 + i, 51))),
        );
        let held = Holds {
            sets: crate::set_bonuses::stats(&worn, Difficulty::Bronze, false),
            ..Holds::default()
        };
        let wearing = combat(&seraphim, 1, held, &[], &rules);
        assert!((wearing.resistance_factors[1] - plain.resistance_factors[1] - 1.0).abs() < 1e-5);
        assert!(wearing.resistance[1] > plain.resistance[1] + 30.0);
        assert_eq!(wearing.speed, plain.speed + 20.0);
        assert_eq!(wearing.pace, (plain.pace * 1.15).trunc());
    }

    #[test]
    fn a_creatures_pace_is_130_raised_by_its_items_and_its_skill_11() {
        let rules = Rules::default();
        let held = |items| Holds {
            weapon: true,
            shield: false,
            ranged: false,
            gun: false,
            items,
            skill: 0,
            ..Holds::default()
        };
        let nothing = Holds::default;
        // A townsperson 655 at 130: its walk of 60 at `GameSpeed` 1.25 times 1.3, 97.5 units a
        // second (the original's about 102, #599).
        let townsperson = Base {
            id: 655,
            skills: [0; 8],
            ..a_wolf()
        };
        let walker = combat(&townsperson, 1, nothing(), &[], &rules);
        assert_eq!(walker.pace, 130.0);
        assert!((60.0 * 1.25 * walker.pace_factor() - 97.5).abs() < 1e-3);
        // The Seraphim's blade's +2 (and +14 to its attack speed): 132, her run of 180 at 297
        // units a second (the original's 294, and the driver's 154 and 132).
        let seraphim = Base {
            id: 1,
            ..a_goblin()
        };
        let runner = combat(
            &seraphim,
            1,
            held(vec![ItemValues::of_record(&blade())]),
            &[],
            &rules,
        );
        assert_eq!((runner.pace, runner.speed), (132.0, 154.0));
        assert!((180.0 * 1.25 * runner.pace_factor() - 297.0).abs() < 1e-3);
        // The Wood Elf's 120.
        let wood_elf = Base {
            id: 5,
            ..a_goblin()
        };
        assert_eq!(combat(&wood_elf, 1, nothing(), &[], &rules).pace, 120.0);
        // The skill 11 by its curve `RoffSP`, `R_s_SP`, `R_w_SP`: 1 at level 1, 2 at level 4.
        assert_eq!(
            combat(&townsperson, 3, nothing(), &[(11, 1)], &rules).pace,
            131.0
        );
        assert_eq!(
            combat(&townsperson, 12, nothing(), &[(11, 4)], &rules).pace,
            132.0
        );
    }

    #[test]
    fn the_items_bonus_slots_count_in_the_values() {
        let rules = Rules::default();
        let held = |items: Vec<ItemValues>| Holds {
            weapon: true,
            shield: false,
            ranged: false,
            gun: false,
            items,
            skill: 0,
            ..Holds::default()
        };
        let plain = ItemValues {
            bonuses: [Bonus::default(); BONUSES],
            ..ItemValues::of_record(&blade())
        };
        let (with, without) = (
            combat(
                &a_goblin(),
                1,
                held(vec![ItemValues::of_record(&blade())]),
                &[],
                &rules,
            ),
            combat(&a_goblin(), 1, held(vec![plain]), &[], &rules),
        );
        // 811 raises the attack speed by its value, as the Seraphim's 154 in the original (#490).
        assert!(near(with.speed, without.speed + 14.0));
        assert_eq!(with.attack, without.attack);
        // 801 scaled by `a0` (byte 2 of 1) adds 11 times `a0` over 100 to the physical ends; 809
        // and 810 a hundredth of theirs to the multipliers of `A` and `D`; 816 raises `a2`,
        // and with it `A` by half and `D` by 0.8.
        let mut slots = [Bonus::default(); BONUSES];
        slots[0] = Bonus {
            condition: 0,
            effect: 0x1_0321,
            value: 11,
        };
        slots[1] = Bonus {
            condition: 0,
            effect: 816,
            value: 5,
        };
        let sword = ItemValues {
            bonuses: slots,
            ..plain
        };
        let goblin = combat(&a_goblin(), 1, held(vec![sword]), &[], &rules);
        let a0 = f32::from(a_goblin().attributes[0]);
        let factor = without.damage[0][0] / 21.0;
        assert!(near(
            goblin.damage[0][0],
            (21.0 + (11.0 * a0).trunc() * 0.01) * factor
        ));
        assert!(near(goblin.attack, without.attack + 2.5));
        assert!(near(goblin.defence, without.defence + 4.0));
        // A bonus against an opponent's class or for another hero's type does not count.
        let mut slots = [Bonus::default(); BONUSES];
        slots[0] = Bonus {
            condition: 0x0205,
            effect: 811,
            value: 14,
        };
        let other = ItemValues {
            bonuses: slots,
            ..plain
        };
        assert_eq!(
            combat(&a_goblin(), 1, held(vec![other]), &[], &rules).speed,
            without.speed
        );
    }

    #[test]
    fn a_hurled_items_damages_take_its_own_slots_by_the_throwers_attributes() {
        let slot = |condition, effect, value| Bonus {
            condition,
            effect,
            value,
        };
        // The 7900 seen in the original (#3372): 22 to 28 physical, its slot 0 an 801 of the bit
        // 14 scaled by `a0`, 11; at `a0` 56 it adds 6.16 to both ends.
        let mut bonuses = [Bonus::default(); BONUSES];
        bonuses[0] = slot(0x4000, 0x1_0321, 11);
        let sword = ItemValues {
            damage: [[22.0, 28.0], [0.0; 2], [0.0; 2], [0.0; 2]],
            bonuses,
            ..ItemValues::default()
        };
        let attributes = [56.0, 30.0, 20.0, 40.0, 10.0, 5.0];
        let [physical, fire, ..] = sword.hurled_damage(attributes, None);
        assert!(near(physical[0], 28.16) && near(physical[1], 34.16));
        assert_eq!(fire, [0.0, 0.0]);
        // A fire 802 of a class 13 adds its plain value; an 806 of the bit 14 then raises the
        // fire by its 50 per cent, scaled by `a2` (byte 2 of 2) to 10.
        bonuses[1] = slot(0x000D, 802, 4);
        bonuses[2] = slot(0x4000, 0x2_0326, 50);
        let fiery = ItemValues {
            damage: [[22.0, 28.0], [2.0, 6.0], [0.0; 2], [0.0; 2]],
            bonuses,
            ..sword
        };
        let [_, fire, magic, poison] = fiery.hurled_damage(attributes, None);
        assert!(near(fire[0], 6.6) && near(fire[1], 11.0));
        assert_eq!((magic, poison), ([0.0, 0.0], [0.0, 0.0]));
        // Without a struck creature none counts against an opponent's class, nor an 801 of the
        // bit 15 (a resistance), nor an 805 without the bit 14, nor another effect.
        for skipped in [
            slot(0x0005, 801, 9),
            slot(0x8000, 804, 9),
            slot(0x2000, 805, 90),
            slot(0x0000, 808, 90),
            slot(0x4000, 809, 90),
            slot(0x0000, 800, 9),
        ] {
            let mut bonuses = [Bonus::default(); BONUSES];
            bonuses[0] = skipped;
            let item = ItemValues {
                damage: [[1.0, 2.0]; KINDS],
                bonuses,
                ..ItemValues::default()
            };
            assert_eq!(
                item.hurled_damage(attributes, None),
                [[1.0, 2.0]; KINDS],
                "{skipped:?}"
            );
        }
        // 804 adds to the poison and 808 multiplies it, the slots in order.
        let mut bonuses = [Bonus::default(); BONUSES];
        bonuses[0] = slot(0, 804, 2);
        bonuses[1] = slot(0x4000, 808, 100);
        let item = ItemValues {
            damage: [[1.0, 2.0]; KINDS],
            bonuses,
            ..ItemValues::default()
        };
        assert_eq!(item.hurled_damage(attributes, None)[3], [6.0, 8.0]);
    }

    #[test]
    fn the_slots_against_a_class_raise_the_strikes_records() {
        let slot = |condition, effect, value| Bonus {
            condition,
            effect,
            value,
        };
        let mut bonuses = [Bonus::default(); BONUSES];
        // Against the side 9: 801 to the ends, 802 of the bit 15 to the fire's resistance, 806 of
        // no bit and 807 of the bit 14 to the multipliers, 808 of the bit 15 to the poison's
        // factor, 805 of the bit 13 to none, 809 and 810 to A's and D's.
        bonuses[0] = slot(0x0009, 801, 5);
        bonuses[1] = slot(0x8009, 802, 6);
        bonuses[2] = slot(0x0009, 806, 50);
        bonuses[3] = slot(0x4009, 807, 20);
        bonuses[4] = slot(0x8009, 808, 10);
        bonuses[5] = slot(0x2009, 805, 90);
        bonuses[6] = slot(0x0009, 809, 25);
        bonuses[7] = slot(0x0009, 810, 40);
        let item = ItemValues {
            bonuses,
            ..ItemValues::default()
        };
        let demon = HurledAt {
            thrower: 2,
            side: 9,
            ranged: false,
            mounted: false,
        };
        let add = against_class(std::slice::from_ref(&item), [0.0; 6], demon);
        assert_eq!(add.ends, [5.0, 0.0, 0.0, 0.0]);
        assert_eq!(add.resistance, [0.0, 6.0, 0.0, 0.0]);
        assert!(near(add.multipliers[1], 0.5) && near(add.multipliers[2], 0.2));
        assert!(near(add.resistance_factors[3], 0.1) && near(add.multipliers[0], 0.0));
        assert!(near(add.attack_factor, 0.25) && near(add.defence_factor, 0.4));
        // Another side, or a slot of no class, adds nothing.
        let other = HurledAt { side: 5, ..demon };
        assert_eq!(
            against_class(std::slice::from_ref(&item), [0.0; 6], other),
            AgainstClass::default()
        );
        let mut plain = [Bonus::default(); BONUSES];
        plain[0] = slot(0x0000, 801, 5);
        plain[1] = slot(0x000D, 809, 5);
        let plain = ItemValues {
            bonuses: plain,
            ..ItemValues::default()
        };
        assert_eq!(
            against_class(&[plain], [0.0; 6], demon),
            AgainstClass::default()
        );
        // A slot of the class 0 or 13 is the recomputation's, whatever the opponent's side.
        for class in [0x0000, 0x000D] {
            let mut own = [Bonus::default(); BONUSES];
            own[0] = slot(class, 801, 5);
            let own = ItemValues {
                bonuses: own,
                ..ItemValues::default()
            };
            let side = HurledAt {
                side: u8::try_from(class).unwrap_or(0),
                ..demon
            };
            assert_eq!(
                against_class(&[own], [0.0; 6], side),
                AgainstClass::default()
            );
        }
        // The records: the physical's ends 10 and 20 at a multiplier of 2 (its own 5 and 10), the
        // fire's 4 and 6 at 1, the magic's of a multiplier of 0, A of 100 at 1.25, D of 50 at 1.25.
        let combat = Combat {
            attack: 100.0,
            defence: 50.0,
            damage: [[10.0, 20.0], [4.0, 6.0], [0.0; 2], [0.0; 2]],
            resistance: [0.0, 30.0, 0.0, 10.0],
            damping: [0; KINDS],
            speed: 100.0,
            pace: 100.0,
            multipliers: [2.0, 1.0, 0.0, 1.0],
            resistance_factors: [1.0, 1.5, 0.0, 1.0],
            spells: [1.0; KINDS],
            cast: CAST_SPEED,
            attributes: [0.0; 6],
            attack_factor: 1.25,
            defence_factor: 1.25,
        };
        let add = AgainstClass {
            ends: [5.0, 0.0, 3.0, 0.0],
            resistance: [0.0, 6.0, 2.0, 0.0],
            multipliers: [0.0, 0.5, 0.5, 0.0],
            resistance_factors: [0.0, 0.0, 0.5, 0.5],
            attack_factor: 0.25,
            defence_factor: 0.5,
            lowered: None,
        };
        let striking = combat.striking_with(&add);
        // (5 + 5)·2 and (10 + 5)·2; the fire's 4·1.5 and 6·1.5; the magic's, of no multiplier, 0
        // of its own and 3 more by 0.5; A 80·1.5.
        assert!(near(striking.damage[0][0], 20.0) && near(striking.damage[0][1], 30.0));
        assert!(near(striking.damage[1][0], 6.0) && near(striking.damage[1][1], 9.0));
        assert_eq!(striking.damage[2], [1.5, 1.5]);
        assert!(near(striking.attack, 120.0));
        assert_eq!(striking.resistance, combat.resistance);
        let struck = combat.struck_with(&add);
        // The fire's resistance (30/1.5 + 6)·1.5, the magic's of no factor 0 of its own and 2 more
        // by 0.5, the poison's 10·1.5; D 40·1.75.
        assert!(near(struck.resistance[1], 39.0) && near(struck.resistance[3], 15.0));
        assert_eq!(struck.resistance[2], 1.0);
        assert!(near(struck.defence, 70.0));
        assert_eq!(struck.damage, combat.damage);
        // A and D of no multiplier stay as they are.
        let unmultiplied = Combat {
            attack_factor: 0.0,
            defence_factor: 0.0,
            ..combat
        };
        assert_eq!(unmultiplied.striking_with(&add).attack, 100.0);
        assert_eq!(unmultiplied.struck_with(&add).defence, 50.0);
        // Nothing to add leaves them as they are.
        assert_eq!(combat.striking_with(&AgainstClass::default()), combat);
        assert_eq!(combat.struck_with(&AgainstClass::default()), combat);
        // The purple potion of 0.8 against an undead: each multiplier and factor 0.8 more, so
        // the physical's 5·2.8 and 10·2.8, the fire's 4·1.8 and 6·1.8, the fire's resistance
        // 30/1.5·2.3.
        let bearer = AgainstClass::default().with_potions(&[0.8], true, &[], false);
        assert_eq!(bearer.multipliers, [0.8; KINDS]);
        assert_eq!(bearer.resistance_factors, [0.8; KINDS]);
        assert_eq!(bearer.lowered, None);
        let striking = combat.striking_with(&bearer);
        assert!(near(striking.damage[0][0], 14.0) && near(striking.damage[0][1], 28.0));
        assert!(near(striking.damage[1][0], 7.2) && near(striking.damage[1][1], 10.8));
        assert!(near(combat.struck_with(&bearer).resistance[1], 46.0));
        // None against no undead, or bearing none.
        let none = AgainstClass::default();
        assert_eq!(none.with_potions(&[0.8], false, &[], false), none);
        assert_eq!(none.with_potions(&[], true, &[], false), none);
        // An undead against a bearer of two potions: its multipliers and factors times 0.8·0.5,
        // the physical's 10·0.4 and 20·0.4, the fire's resistance 30·0.4, the poison's 10·0.4.
        let undead = none.with_potions(&[], false, &[0.8, 0.5], true);
        assert_eq!(undead.lowered, Some(0.4));
        let striking = combat.striking_with(&undead);
        assert!(near(striking.damage[0][0], 4.0) && near(striking.damage[0][1], 8.0));
        let struck = combat.struck_with(&undead);
        assert!(near(struck.resistance[1], 12.0) && near(struck.resistance[3], 4.0));
        assert_eq!((striking.attack, struck.defence), (100.0, 50.0));
        // None for a holder that is no undead, or against one that bears none.
        assert_eq!(none.with_potions(&[], false, &[0.8], false), none);
        assert_eq!(none.with_potions(&[], false, &[], true), none);
    }

    #[test]
    fn a_hurled_items_slots_against_a_class_count_against_a_struck_creature_of_it() {
        let slot = |condition, value| Bonus {
            condition,
            effect: 801,
            value,
        };
        let item = |bonus| {
            let mut bonuses = [Bonus::default(); BONUSES];
            bonuses[0] = bonus;
            ItemValues {
                damage: [[10.0, 20.0], [0.0; 2], [0.0; 2], [0.0; 2]],
                bonuses,
                ..ItemValues::default()
            }
        };
        let attributes = [0.0; 6];
        let physical = |bonus, at| item(bonus).hurled_damage(attributes, at)[0];
        // The Gladiator (2) strikes a demon of the side 9, which holds a bow and rides.
        let demon = HurledAt {
            thrower: 2,
            side: 9,
            ranged: true,
            mounted: true,
        };
        // A slot against its side counts, one against another side not.
        assert_eq!(physical(slot(0x0009, 5), Some(demon)), [15.0, 25.0]);
        assert_eq!(physical(slot(0x0005, 5), Some(demon)), [10.0, 20.0]);
        // Nor without a struck creature, the tooltip's case.
        assert_eq!(physical(slot(0x0009, 5), None), [10.0, 20.0]);
        // The classes 0x80 and 0x81, one ranged and one mounted.
        assert_eq!(physical(slot(0x0080, 3), Some(demon)), [13.0, 23.0]);
        assert_eq!(physical(slot(0x0081, 4), Some(demon)), [14.0, 24.0]);
        let afoot = HurledAt {
            ranged: false,
            mounted: false,
            ..demon
        };
        assert_eq!(physical(slot(0x0080, 3), Some(afoot)), [10.0, 20.0]);
        assert_eq!(physical(slot(0x0081, 4), Some(afoot)), [10.0, 20.0]);
        // Its bits 8 to 11 admit the Gladiator, 0 or 7, or not another hero's type.
        assert_eq!(physical(slot(0x0209, 5), Some(demon)), [15.0, 25.0]);
        assert_eq!(physical(slot(0x0709, 5), Some(demon)), [15.0, 25.0]);
        assert_eq!(physical(slot(0x0309, 5), Some(demon)), [10.0, 20.0]);
        // A slot of no class or of the class 13 counts whatever the type's bits.
        assert_eq!(physical(slot(0x0300, 5), Some(demon)), [15.0, 25.0]);
        assert_eq!(physical(slot(0x030D, 5), None), [15.0, 25.0]);
    }

    #[test]
    fn a_slot_holds_of_no_opponents_class_or_of_the_class_13_for_the_holders_it_admits() {
        let slot = |condition| Bonus {
            condition,
            effect: 811,
            value: 1,
        };
        // Of any holder: no class or the class 13 counts, an opponent's class not.
        assert!(slot(0x0000).holds(588) && slot(0x000D).holds(588));
        assert!(slot(0x0700).holds(588) && slot(0x070D).holds(588));
        assert!(!slot(0x0005).holds(588) && !slot(0x000C).holds(588));
        // Of a hero's type alone.
        assert!(slot(0x0300).holds(3) && !slot(0x0300).holds(2));
    }

    #[test]
    fn a_bonus_against_the_undead_marks_them_for_any_holder_it_admits() {
        let item = |condition| {
            let mut bonuses = [Bonus::default(); BONUSES];
            bonuses[3] = Bonus {
                condition,
                effect: 801,
                value: 4,
            };
            ItemValues {
                bonuses,
                ..ItemValues::default()
            }
        };
        let plain = ItemValues::default();
        // A slot against the class 5 of any holder (#3385), whatever its effect.
        assert!(marks_undead(&[plain, item(0x0005)], 2));
        assert!(marks_undead(&[item(0x0705)], 588));
        // Of a hero's type: the Gladiator's (2) alone, and the Vampiress's both 6 and 7.
        assert!(marks_undead(&[item(0x0205)], 2));
        assert!(!marks_undead(&[item(0x0205)], 3));
        assert!(marks_undead(&[item(0x0605)], 7));
        assert!(!marks_undead(&[item(0x0305)], 7));
        // Against another class, or none.
        assert!(!marks_undead(&[item(0x0004)], 2));
        assert!(!marks_undead(&[item(0x0000), plain], 2));
        assert!(!marks_undead(&[], 2));
    }

    #[test]
    fn an_armed_creature_takes_its_weapons_damage_for_its_bonuses() {
        let rules = Rules::default();
        let dagger = ItemValues {
            damage: [[12.0, 15.0], [0.0; 2], [0.0; 2], [0.0; 2]],
            attack: 10.0,
            ..ItemValues::default()
        };
        let held = Holds {
            weapon: true,
            shield: false,
            ranged: false,
            gun: false,
            items: vec![dagger],
            skill: 0,
            ..Holds::default()
        };
        let goblin = combat(&a_goblin(), 1, held.clone(), &[], &rules);
        // With a ranged weapon the physical multiplier takes `b2` for `b0` (#492): the goblin's
        // `b2` of 22 for its `b0` of 15.
        let archer = combat(
            &a_goblin(),
            1,
            Holds {
                ranged: true,
                ..held.clone()
            },
            &[],
            &rules,
        );
        let part = |b: f32| {
            let f = (156.0 - rules.stat_offset) / 156.0 + rules.stat_offset + 9.0;
            f * b / 10.0 / rules.damage_divisors[0]
        };
        let [b0, _, b2, ..] = a_goblin().attributes.map(f32::from);
        assert!(near(
            archer.damage[0][1] / goblin.damage[0][1],
            (1.0 + part(b2)) / (1.0 + part(b0))
        ));
        // 12 to 15 times the goblin's multiplier, 1.204; its attack 18.5 + 10.
        assert!(
            near(goblin.damage[0][0], 12.0 * 1.2037) && near(goblin.damage[0][1], 15.0 * 1.2037)
        );
        assert!(near(goblin.attack, 28.5));
    }

    #[test]
    fn the_fills_make_bosses_and_champions_by_type_and_by_chance() {
        let rules = Rules::default();
        let mut rng = Rng::of(50, 39, 0);
        assert_eq!(Rank::of_fill(203, false, &mut rng, &rules), Rank::Champion);
        let coins: Vec<Rank> = (0..100)
            .map(|_| Rank::of_fill(48, false, &mut rng, &rules))
            .collect();
        assert!(coins.contains(&Rank::Boss) && coins.contains(&Rank::Champion));
        assert!(!coins.contains(&Rank::Common));
        // About 2 % of the hostile creatures, none of the peaceful.
        let champions = (0..10_000)
            .filter(|_| Rank::of_fill(76, true, &mut rng, &rules) == Rank::Champion)
            .count();
        assert!((120..290).contains(&champions), "{champions}");
        assert!((0..1000).all(|_| Rank::of_fill(76, false, &mut rng, &rules) == Rank::Common));
    }

    #[test]
    fn a_fills_343_and_212_take_a_champions_levelling_alone() {
        // `FillSector` makes them at the marker level 1 with `+0xB0` bit `0x400` and no mark,
        // hostile or not (#621).
        let rules = Rules::default();
        let mut rng = Rng::of(50, 39, 0);
        for (creature, hostile) in [(343, true), (343, false), (212, true), (212, false)] {
            assert_eq!(
                Rank::of_fill(creature, hostile, &mut rng, &rules),
                Rank::Levelled
            );
        }
        // The strike levels it as a champion; the mark's factors stay a common creature's.
        let values = SpawnValues {
            density: 50,
            lowest: 4,
            highest: 7,
        };
        assert_eq!(
            Rank::Levelled.level(1, (5, Played::default()), &values, false, &rules),
            Rank::Champion.level(1, (5, Played::default()), &values, false, &rules)
        );
        assert_eq!(Rank::Levelled.health(343, 2, &rules), 1.0);
        assert_eq!(Rank::Levelled.fight(&rules), [1.0, 1.0]);
        assert_eq!(Rank::Levelled.experience(), 1.0);
        // Its strikes at the hero skip the factor of its level, as a champion's do (#615).
        assert_eq!(
            weapons_factor(Some(Side::Defender), 1, Rank::Levelled, &rules),
            1.0
        );
        assert!(weapons_factor(Some(Side::Defender), 1, Rank::Common, &rules) < 1.0);
    }

    #[test]
    fn a_boss_or_champion_takes_the_heros_level_plus_two_within_its_sectors() {
        let rules = Rules::default();
        let values = SpawnValues {
            density: 50,
            lowest: 4,
            highest: 7,
        };
        assert_eq!(
            Rank::Boss.level(5, (1, Played::default()), &values, false, &rules),
            4
        );
        assert_eq!(
            Rank::Champion.level(5, (6, Played::default()), &values, false, &rules),
            8
        );
        // At most the sector's highest plus two, but for a big type.
        assert_eq!(
            Rank::Boss.level(5, (20, Played::default()), &values, false, &rules),
            9
        );
        assert_eq!(
            Rank::Boss.level(5, (20, Played::default()), &values, true, &rules),
            22
        );
        // Then by the survival counter (`0x5510C5`): 121 minutes give 5 %, six pieces of set 28 on
        // niobium 2 more; 42 to 44 and 45.
        let played = |minutes, sets| Played { minutes, sets };
        assert_eq!(played(14, 0).per_cent(), 0);
        assert_eq!(played(15, 0).per_cent(), 1);
        assert_eq!(
            Rank::Boss.level(5, (40, played(121, 0)), &values, true, &rules),
            44
        );
        assert_eq!(
            Rank::Boss.level(5, (40, played(121, 2)), &values, true, &rules),
            45
        );
        assert_eq!(
            Rank::Common.level(5, (20, Played::default()), &values, false, &rules),
            5
        );
        // Its factors.
        assert!((Rank::Boss.health(76, 8, &rules) - 2.5).abs() < 1e-6);
        assert!((Rank::Champion.health(137, 8, &rules) - 6.0).abs() < 1e-6);
        assert_eq!(Rank::Boss.fight(&rules), [1.5, 2.0]);
        assert!((Rank::Champion.experience() - 1.5).abs() < 1e-6);
        assert_eq!(Rank::Champion.earned(25), 37);
        assert_eq!(Rank::Boss.earned(25), 50);
        assert_eq!(Rank::Common.earned(25), 25);
    }

    #[test]
    fn a_creature_takes_on_a_hero_from_whom_it_is_worth_experience() {
        let balance = (0.85, 1.0);
        // A hero of level 1 is taken on by every creature; of level 5, by those of 3 and up; of
        // level 20, by those of 16 and up.
        assert!((1..50).all(|level| takes_on(level, 1, balance)));
        assert!(!takes_on(2, 5, balance) && takes_on(3, 5, balance));
        assert!(!takes_on(15, 20, balance) && takes_on(16, 20, balance));
    }

    #[test]
    fn the_rare_effects_raise_a_strikes_damage_as_the_originals() {
        struct Rolls(Vec<u32>);
        impl Dice for Rolls {
            fn below(&mut self, n: u32) -> u32 {
                let roll = self.0.remove(0);
                assert!(roll < n, "{roll} below {n}");
                roll
            }
        }
        // 859's chance at a value of 10 of (100, 100, 98): 100·10/110 + 0.5, the rolls 0 to 9.
        let parameters = [100.0, 100.0, 98.0];
        assert!((rare_chance(10.0, parameters) - 9.590_909).abs() < 1e-5);
        assert!((rare_chance(1e6, parameters) - 98.0).abs() < 1e-9);
        assert!(rare_chance(0.0, parameters).abs() < f64::EPSILON);
        // A roll of 9 holds, then `m` 15 + 7: 40 becomes ⌊22·40/10⌋ = 88; a roll of 10 fails.
        let mut dice = Rolls(vec![9, 7]);
        assert_eq!(critical(40, 10.0, (parameters, false), &mut dice), Some(88));
        let mut dice = Rolls(vec![10]);
        assert_eq!(critical(40, 10.0, (parameters, false), &mut dice), None);
        // No value, no roll.
        assert_eq!(
            critical(40, 0.0, (parameters, false), &mut Rolls(Vec::new())),
            None
        );
        // 867: half the health lost and 50 % make 100 into 125 (the float `x` 0.25); 20 % make
        // it 109, `x` the float below 0.1; unhurt, as it was.
        let rules = Rules::default();
        assert_eq!(wounded(100, 50.0, (50, 100), &rules), 125);
        assert_eq!(wounded(100, 20.0, (50, 100), &rules), 109);
        assert_eq!(wounded(100, 20.0, (100, 100), &rules), 100);
        // 842 of 15 adds ⌊⌊57·15·0.01⌋·100·0.01⌋ to a strike of 57: 8, then 7, the float 0.01 a
        // little below a hundredth (800 of it is 7.9999998), so that the second truncation
        // takes 1 off a whole raise; its attacker keeps at least 1; none of no value.
        assert_eq!(painkiller(57, 15.0, &rules), 7);
        assert_eq!(painkiller(57, 2.0, &rules), 0);
        assert_eq!(painkiller(57, 0.0, &rules), 0);
        assert_eq!(painkiller_paid(30, 8), 22);
        assert_eq!(painkiller_paid(5, 8), 1);
        // 841 of 10 on bronze takes back 10 % of a strike of 80 against a health of 200, times
        // 1300/(50 + 1300) at a distance of 50: 7.7; against a health of 40, of 40 alone; at
        // the share 0.5 of niobium, half.
        let near = 1_300.0 / 1_350.0;
        assert!((leech((80, 200), (10.0, 1.0), 50.0, &rules) - 8.0 * near).abs() < 1e-4);
        assert!((leech((80, 40), (10.0, 1.0), 50.0, &rules) - 4.0 * near).abs() < 1e-4);
        assert!((leech((80, 200), (10.0, 0.5), 50.0, &rules) - 4.0 * near).abs() < 1e-4);
        // At 130,000 away its factor 0.00990 falls below 0.01: nothing; nothing of no value.
        assert_eq!(leech((80, 200), (10.0, 1.0), 130_000.0, &rules), 0.0);
        assert_eq!(leech((80, 200), (0.0, 1.0), 50.0, &rules), 0.0);
        // The leech raises the health, at most to its most, truncated.
        assert_eq!(leeched((50, 100), 7.7), 57);
        assert_eq!(leeched((98, 100), 7.7), 100);
        // The items' 859 against an opponent: a slot of no class counts, one of another side not.
        let mut bonuses = [Bonus::default(); BONUSES];
        bonuses[0] = Bonus {
            condition: 0,
            effect: CRITICAL,
            value: 12,
        };
        bonuses[1] = Bonus {
            condition: 7,
            effect: CRITICAL,
            value: 30,
        };
        let items = [ItemValues {
            bonuses,
            ..ItemValues::default()
        }];
        let side = |side| {
            Some(HurledAt {
                side,
                ..HurledAt::default()
            })
        };
        let none = [0.0; 6];
        assert!((item_effect(&items, CRITICAL, none, side(3)) - 12.0).abs() < f32::EPSILON);
        assert!((item_effect(&items, CRITICAL, none, side(7)) - 42.0).abs() < f32::EPSILON);
        assert!((item_effect(&items, CRITICAL, none, None) - 42.0).abs() < f32::EPSILON);
        // Against a class of `0x80`, one ranged; of `0x81`, one mounted; no holder's type tested.
        bonuses[1].condition = 0x0380;
        bonuses[2] = Bonus {
            condition: 0x0281,
            effect: CRITICAL,
            value: 5,
        };
        let items = [ItemValues {
            bonuses,
            ..ItemValues::default()
        }];
        let at = |ranged, mounted| {
            Some(HurledAt {
                thrower: 1,
                side: 2,
                ranged,
                mounted,
            })
        };
        let effect = |at| item_effect(&items, CRITICAL, none, at);
        assert!((effect(at(false, false)) - 12.0).abs() < f32::EPSILON);
        assert!((effect(at(true, false)) - 42.0).abs() < f32::EPSILON);
        assert!((effect(at(false, true)) - 17.0).abs() < f32::EPSILON);
        assert!((effect(at(true, true)) - 47.0).abs() < f32::EPSILON);
        // Each value by the attribute its effect's byte 2 names: 840 by `a0`, 853 by `a3`.
        let mut bonuses = [Bonus::default(); BONUSES];
        bonuses[0] = Bonus {
            condition: 0,
            effect: LUCK | 1 << 16,
            value: 20,
        };
        bonuses[1] = Bonus {
            condition: 0,
            effect: 853 | 4 << 16,
            value: 10,
        };
        let items = [ItemValues {
            bonuses,
            ..ItemValues::default()
        }];
        let attributes = [50.0, 0.0, 0.0, 120.0, 0.0, 0.0];
        assert!((item_effect(&items, LUCK, attributes, None) - 10.0).abs() < f32::EPSILON);
        assert!((item_effect(&items, 853, attributes, None) - 12.0).abs() < f32::EPSILON);
        assert!((items_luck(&items, attributes) - 110.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_slot_against_a_class_counts_where_the_record_or_the_getter_reads_it() {
        // Of no class, every effect.
        for condition in [0, 13, 0x0300, 0x030D] {
            assert!(counts_against_class(condition, 811));
            assert!(counts_against_class(condition, 4));
        }
        // Against a class: the record's and the getter's, not the spells' 805 to 808 alone.
        for effect in [801, 804, 809, 810, 840, 869, 805 | 1 << 16] {
            assert!(counts_against_class(5, effect), "{effect}");
        }
        for effect in [800, 811, 812, 816, 839, 870, 4, 1002] {
            assert!(!counts_against_class(5, effect), "{effect}");
        }
        assert!(counts_against_class(0x0005, 806));
        assert!(counts_against_class(0x4005, 806));
        assert!(counts_against_class(0x8005, 806));
        assert!(counts_against_class(0xA005, 806));
        assert!(!counts_against_class(0x2005, 806));
        assert!(counts_against_class(0x6005, 806));
        assert!(!counts_against_class(0x2080, 808));
    }

    #[test]
    fn an_item_of_the_bonus_864_makes_its_bearer_a_foe_of_the_animals() {
        let item = |condition: u16, effect: u32| {
            let mut bonuses = [Bonus::default(); BONUSES];
            bonuses[2] = Bonus {
                condition,
                effect,
                value: 3,
            };
            ItemValues {
                bonuses,
                ..ItemValues::default()
            }
        };
        assert!(!foes_of_animals(&[]));
        assert!(foes_of_animals(&[item(0, LUCK), item(0, ANIMALS_FOE)]));
        assert!(foes_of_animals(&[item(13, ANIMALS_FOE | 1 << 16)]));
        // A slot against a class of opponents counts in no recomputation.
        assert!(!foes_of_animals(&[item(6, ANIMALS_FOE)]));
        assert!(!foes_of_animals(&[item(0, ANIMALS_FOE + 1)]));
    }

    #[test]
    fn the_items_luck_and_experience_are_their_effects_840_and_843() {
        // An item of the effect in two slots, the second against an opponent's side.
        let item = |effect, values: [i16; 2]| {
            let mut bonuses = [Bonus::default(); BONUSES];
            for (slot, value) in values.into_iter().enumerate() {
                bonuses[slot] = Bonus {
                    condition: if slot == 1 { 7 } else { 0 },
                    effect,
                    value,
                };
            }
            ItemValues {
                bonuses,
                ..ItemValues::default()
            }
        };
        // 100 plus every slot's 840, an opponent's too.
        assert_eq!(items_luck(&[], [0.0; 6]), 100.0);
        assert_eq!(items_luck(&[item(LUCK, [12, 5])], [0.0; 6]), 117.0);
        assert_eq!(
            items_luck(&[item(LUCK, [-3, 0]), item(EXPERIENCE, [9, 0])], [0.0; 6]),
            97.0
        );
        // A hundredth of the 843s.
        assert_eq!(items_experience(&[], [0.0; 6]), 0.0);
        let share = items_experience(&[item(EXPERIENCE, [12, 5]), item(LUCK, [40, 0])], [0.0; 6]);
        assert!((share - 0.17).abs() < 1e-6, "{share}");
    }

    #[test]
    fn the_items_effects_850_and_851_slow_the_clocks_night_and_day() {
        let item = |slots: &[(u32, u16, i16)]| {
            let mut bonuses = [Bonus::default(); BONUSES];
            for (slot, &(effect, condition, value)) in slots.iter().enumerate() {
                bonuses[slot] = Bonus {
                    condition,
                    effect,
                    value,
                };
            }
            ItemValues {
                bonuses,
                ..ItemValues::default()
            }
        };
        assert_eq!(clock_rates(&[], [0.0; 6]), [1.0, 1.0]);
        // A tenth of 851's 3 off the day's, of 850's 5 off the night's.
        let rates = clock_rates(
            &[item(&[(DAY_SLOWER, 0, 3)]), item(&[(NIGHT_SLOWER, 13, 5)])],
            [0.0; 6],
        );
        assert!(
            (rates[0] - 0.7).abs() < 1e-6 && (rates[1] - 0.5).abs() < 1e-6,
            "{rates:?}"
        );
        // A slot against a class of opponents counts not; another effect none.
        assert_eq!(
            clock_rates(&[item(&[(DAY_SLOWER, 7, 3), (LUCK, 0, 9)])], [0.0; 6]),
            [1.0, 1.0]
        );
        // Each slot through the setter: 9 makes 0.1, which it makes 1.0, and the next 3 then 0.7;
        // a negative value speeds it, up to 5.0.
        let rates = clock_rates(&[item(&[(DAY_SLOWER, 0, 9), (DAY_SLOWER, 0, 3)])], [0.0; 6]);
        assert!((rates[0] - 0.7).abs() < 1e-6, "{rates:?}");
        let rates = clock_rates(&[item(&[(NIGHT_SLOWER, 0, -20)])], [0.0; 6]);
        assert!((rates[1] - 3.0).abs() < 1e-6, "{rates:?}");
        assert_eq!(
            clock_rates(&[item(&[(NIGHT_SLOWER, 0, -41)])], [0.0; 6]),
            [1.0, 1.0]
        );
        // The setter's bounds.
        assert_eq!(clock_rate(0.2), 0.2);
        assert_eq!(clock_rate(5.0), 5.0);
        assert_eq!(clock_rate(0.19), 1.0);
        assert_eq!(clock_rate(5.01), 1.0);
    }

    #[test]
    fn a_health_rings_colour_size_alpha_and_fill() {
        let rules = Rules::default();
        // Of the hero's level 1: its own level 1 yellow, 3 red, a hero of level 20 against 15
        // grey, against 19 green to yellow (`q` (28/29 − 0.85)/0.15).
        assert_eq!(ring_colour(1, 1, &rules), [220, 240, 15]);
        assert_eq!(ring_colour(3, 1, &rules), [255, 0, 0]);
        assert_eq!(ring_colour(15, 20, &rules), [128, 128, 128]);
        let q = (28.0_f32 / 29.0 - 0.85) / 0.15;
        let byte = |v: f32| u8::try_from(whole_part(v)).unwrap_or(0);
        assert_eq!(
            ring_colour(19, 20, &rules),
            [
                byte(43.0 + 177.0 * q),
                byte(221.0 + 19.0 * q),
                byte(15.0 + 23.0 * (1.0 - q))
            ]
        );
        // Half the size, a third of the reach where that is 50, the hero's times 3/2.
        assert_eq!(ring_half_side(50, false), 25);
        assert_eq!(ring_half_side(24, false), 12);
        assert_eq!(ring_half_side(100, false), 33);
        assert_eq!(ring_half_side(50, true), 37);
        // Whole from half a second, `⌊512·t⌋` below it.
        assert_eq!([1.0, 0.5, 0.25, 0.0].map(ring_alpha), [255, 255, 128, 0]);
        // The fill: none of no health, a quarter to `(r, 0)`, the whole square at full health.
        let r = 10.0;
        assert_eq!(ring_pie(0.0, r), [[0.0, 0.0], [0.0, r], [0.0, r]]);
        let quarter = ring_pie(0.25, r);
        assert_eq!(quarter.len(), 5);
        let [x, y] = quarter[4];
        assert!((x - r).abs() < 1e-4 && y.abs() < 1e-4, "{x} {y}");
        let whole = ring_pie(1.0, r);
        assert_eq!(whole.len(), 10);
        let [x, y] = whole[9];
        assert!(x.abs() < 1e-3 && (y - r).abs() < 1e-3, "{x} {y}");
    }

    #[test]
    fn a_rank_symbol_turns_once_in_16_s_and_spans_its_creatures_size() {
        assert_eq!(symbol_turn(0), 0.0);
        assert!((symbol_turn(4096) - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!((symbol_turn(16_384) - std::f32::consts::TAU).abs() < 1e-4);
        // The counter's low 16 bits: at 65.536 s it starts again.
        assert_eq!(symbol_turn(65_536 + 4096), symbol_turn(4096));
        assert_eq!([50, 75, 130].map(symbol_half_side), [50, 74, 130]);
    }

    #[test]
    fn a_fire_smoke_burns_any_creature_through_its_resistances() {
        // The variants 5 and 6, the fire smokes 813 and 876, and the geyser's 7; the others none.
        assert_eq!(scald(5), Some([10.0, 10.0, 0.0, 0.0]));
        assert_eq!(scald(6), Some([20.0, 20.0, 0.0, 0.0]));
        assert_eq!(scald(7), Some([100.0, 100.0, 0.0, 0.0]));
        assert_eq!(scald(4), None);
        assert_eq!(scald(12), None);
        // Seen 2026-11-10: the Daemon of level 1, her physical resistance 2.170 and her fire's
        // 1.584, took 17 a second from 813 (16.85), unweighed by the difficulty.
        let daemon = Combat {
            attack: 30.0,
            defence: 25.0,
            damage: [[0.0; 2]; 4],
            resistance: [2.170, 1.584, 3.0, 3.0],
            damping: [0; 4],
            speed: 140.0,
            pace: 130.0,
            multipliers: [1.0; 4],
            resistance_factors: [1.0; 4],
            spells: [1.0; 4],
            cast: CAST_SPEED,
            attributes: [20.0; 6],
            attack_factor: 1.0,
            defence_factor: 1.0,
        };
        let rules = Rules::default();
        let mut rng = Rng::of(1, 2, 2518);
        let smoke = scald(5).expect("813 strikes");
        assert_eq!(
            nobodys_strike(daemon, smoke, true, &rules, &mut rng).damage,
            17
        );
        // A creature's resistances are weighed by the difficulty's `ProzRes`, 1 on bronze.
        let landed = nobodys_strike(daemon, smoke, false, &rules, &mut rng);
        assert_eq!(landed.damage, 17);
        assert!(poisons(&landed, &mut rng).is_none());
        // A ghost's 200 of each kind poisons: its poison passes the resistance by more than 99.
        let landed = nobodys_strike(
            daemon,
            crate::script_traps::GHOST_DAMAGES,
            true,
            &rules,
            &mut rng,
        );
        assert!(landed.damage > 17);
        assert!(poisons(&landed, &mut rng).is_some());
    }

    #[test]
    fn the_steps_small_fire_burns_by_the_casters_strength_and_dexterity() {
        // Strength 100, dexterity 80, the multipliers 1: 20 physical, 16 fire, no more than 1000
        // and 200.
        assert_eq!(
            small_fire_damages(100.0, 80.0, [1.0, 1.0]),
            [20.0, 16.0, 0.0, 0.0]
        );
        assert_eq!(
            small_fire_damages(9000.0, 9000.0, [1.0, 1.0]),
            [1000.0, 200.0, 0.0, 0.0]
        );
        // Its burnt ground: the frames 4 to 0 over 0.3 s, 0 to 8 s, 0 to 15 over the ninth.
        use crate::particles::ground_frame;
        assert_eq!(
            [0.0, 0.1, 0.3, 4.0, 8.0].map(ground_frame),
            [Some(4), Some(3), Some(0), Some(0), Some(0)]
        );
        assert_eq!(
            [8.01, 8.5, 8.99, 9.5].map(ground_frame),
            [Some(0), Some(8), Some(15), None]
        );
    }

    #[test]
    fn the_magic_defence_turns_aside_by_the_casters_level() {
        // Set 41's 15 at bronze: 60 % against a caster of level 10 without the magic lore, 43 %
        // of level 20, 31 % of level 20 with a lore of 50 % (`X` 30); none at 0, and no roll.
        let ward = |level, lore| magic_ward(15.0, level, lore).expect("a ward");
        assert!((ward(10, 0.0) - 0.6).abs() < 1e-6);
        assert!((ward(20, 0.0) - 15.0 / 35.0).abs() < 1e-6);
        assert!((ward(20, 50.0) - 15.0 / 45.0).abs() < 1e-6);
        assert_eq!(magic_ward(0.0, 10, 0.0), None);
        assert!(warded(0.5, 49) && !warded(0.5, 50));
        // The float 0.6 is a little above it, as the original's stored share: 61 rolls hold.
        assert!(warded(0.6, 60) && !warded(0.6, 61));
        // A share not whole holds on `⌈100·w⌉` rolls: 43 of 100 for 0.4286.
        let share = ward(20, 0.0);
        assert_eq!(
            (0..MAGIC_DEFENCE_FACES)
                .filter(|&roll| warded(share, roll))
                .count(),
            43
        );
    }

    #[test]
    fn the_items_light_grows_the_light_by_its_per_cent() {
        // 1000 at 15 %: 1149.99… on the float 0.01, truncated to 1149; 700 at 7 %: 748.99…, 748.
        assert_eq!(lit_radius(1000.0, 15.0), 1149.0);
        assert_eq!(lit_radius(700.0, 7.0), 748.0);
        assert_eq!(lit_radius(200.0, 0.0), 200.0);
        // A value taken below −100 % puts the light out.
        assert_eq!(lit_radius(300.0, -150.0), 0.0);
    }

    #[test]
    fn a_strike_stuns_below_its_chance() {
        // A value of 10 of (300, 301, 75): (1 − 300/311)·100 + 0.5 = 4.04, the rolls 0 to 4.
        let params = [300.0, 301.0, 75.0];
        assert!(stuns(10.0, params, 4) && !stuns(10.0, params, 5));
        assert!(!stuns(0.0, params, 0));
        assert!(stuns(1e6, params, 74) && !stuns(1e6, params, 75));
        // The odds that the list tells: 5 of 100 for 4.04; 10 of 101 for 859's 9.59.
        assert!((rare_odds(10.0, params, STUN_FACES) - 5.0).abs() < 1e-9);
        assert!(
            (rare_odds(10.0, [100.0, 100.0, 90.0], CRITICAL_FACES) - 1000.0 / 101.0).abs() < 1e-9
        );
        assert!(rare_odds(0.0, params, STUN_FACES).abs() < f64::EPSILON);
        assert!((rare_odds(1e6, params, STUN_FACES) - 75.0).abs() < 1e-9);
        // The roll comes before the gold for the health's, drawn at a value of 0 too.
        struct Rolls(Vec<u32>);
        impl Dice for Rolls {
            fn below(&mut self, n: u32) -> u32 {
                let roll = self.0.remove(0);
                assert!(roll < n, "{roll} below {n}");
                roll
            }
        }
        let blow = |value| Blow {
            stun: Some((value, params)),
            gold: Some((20.0, 100)),
            ..Blow::default()
        };
        assert_eq!(
            taken(30.0, blow(10.0), &mut Rolls(vec![4, 50])),
            (30, 0, true)
        );
        assert_eq!(
            taken(30.0, blow(0.0), &mut Rolls(vec![0, 0])),
            (0, 30, false)
        );
        assert_eq!(
            taken(30.0, Blow::default(), &mut Rolls(Vec::new())),
            (30, 0, false)
        );
    }

    #[test]
    fn a_strike_wounds_by_the_struck_ones_items_and_by_the_attackers_sets() {
        struct Rolls(Vec<u32>);
        impl Dice for Rolls {
            fn below(&mut self, n: u32) -> u32 {
                let roll = self.0.remove(0);
                assert!(roll < n, "{roll} below {n}");
                roll
            }
        }
        // The items' 857 of 20: a roll of 19 wounds for 10 s, of 20 not.
        assert_eq!(
            open_wound((20.0, true), ([None; 2], 1.0), false, &mut Rolls(vec![19])),
            Wounding {
                seconds: Some(10.0),
                fountains: 1
            }
        );
        assert_eq!(
            open_wound((20.0, true), ([None; 2], 1.0), false, &mut Rolls(vec![20])),
            Wounding::default()
        );
        // Not the hero's strike: no roll of the items.
        assert_eq!(
            open_wound(
                (20.0, false),
                ([None; 2], 1.0),
                false,
                &mut Rolls(Vec::new())
            ),
            Wounding::default()
        );
        // Set 31's block on silver: ⌊13.4⌋ = 13, a roll of 13 wounds for 13.4 s with a fountain;
        // then set 40's block rolls as well, ⌊8.04⌋ = 8, and 0 calls a second fountain but
        // wounds no more.
        let mut dice = Rolls(vec![13, 0]);
        let wound = open_wound(
            (0.0, true),
            ([Some(10.0), Some(6.0)], 1.34),
            false,
            &mut dice,
        );
        assert!(
            wound
                .seconds
                .is_some_and(|seconds| (seconds - 13.4).abs() < 1e-4)
        );
        assert_eq!(wound.fountains, 2);
        assert!(dice.0.is_empty());
        // A set's roll of 14 above 13 holds not: no fountain.
        assert_eq!(
            open_wound(
                (0.0, true),
                ([Some(10.0), None], 1.34),
                false,
                &mut Rolls(vec![14])
            ),
            Wounding::default()
        );
        // Bleeding already: the rolls drawn, no wound; the items' roll calls no fountain, the
        // set's calls one.
        assert_eq!(
            open_wound(
                (20.0, true),
                ([Some(10.0), None], 1.0),
                true,
                &mut Rolls(vec![0, 0])
            ),
            Wounding {
                seconds: None,
                fountains: 1
            }
        );
        assert!((wound_chance(10.0, 1.0) - 11.0 / 101.0).abs() < 1e-6);
        assert!((wound_chance(6.0, 2.34) - 15.0 / 101.0).abs() < 1e-6);
        assert!((wound_value(47) - 4.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_gold_pays_a_strike_and_a_hit_drops_a_pile_as_the_originals() {
        struct Rolls(Vec<u32>);
        impl Dice for Rolls {
            fn below(&mut self, n: u32) -> u32 {
                let roll = self.0.remove(0);
                assert!(roll < n, "{roll} below {n}");
                roll
            }
        }
        // 866 at 20: the rolls 0 to 19 of 101 hold. The gold that holds the damage pays its
        // truncation and the damage is 0; less gold pays all of it and the rest is taken.
        assert_eq!(
            gold_for_health(37.8, (20.0, 100), &mut Rolls(vec![19])),
            (0.0, 37)
        );
        assert_eq!(
            gold_for_health(37.8, (20.0, 10), &mut Rolls(vec![0])),
            (stored(27.8), 10)
        );
        assert_eq!(
            gold_for_health(37.8, (20.0, 100), &mut Rolls(vec![20])),
            (37.8, 0)
        );
        // The roll is drawn with no gold too; at no value, none.
        let mut dice = Rolls(vec![3]);
        assert_eq!(gold_for_health(37.8, (20.0, 0), &mut dice), (37.8, 0));
        assert!(dice.0.is_empty());
        assert_eq!(
            gold_for_health(37.8, (0.0, 100), &mut Rolls(Vec::new())),
            (37.8, 0)
        );
        assert!((gold_for_health_cap(Difficulty::Bronze) - 40.0).abs() < f32::EPSILON);
        assert!((gold_for_health_cap(Difficulty::Niobium) - 80.0).abs() < f32::EPSILON);
        // 856 at 10: a roll of 9 holds; the coins 0, 1 make 5133; the pile at most the damage
        // and the health before the hit.
        assert_eq!(
            gold_pile(10.0, 50, 30, &mut Rolls(vec![9, 0, 1])),
            Some((5133, 30))
        );
        assert_eq!(
            gold_pile(10.0, 50, 300, &mut Rolls(vec![0, 1])),
            Some((5132, 50))
        );
        assert_eq!(
            gold_pile(10.0, 50, 300, &mut Rolls(vec![0, 0, 0, 0])),
            Some((5135, 50))
        );
        assert_eq!(gold_pile(10.0, 50, 300, &mut Rolls(vec![10])), None);
        assert_eq!(gold_pile(0.0, 50, 300, &mut Rolls(Vec::new())), None);
    }

    #[test]
    fn a_fills_run_takes_one_level_the_heros_raised_to_its_sectors_lowest_and_jittered() {
        /// Rolls that give the values they hold, in order.
        struct Rolls(Vec<u32>);
        impl Dice for Rolls {
            fn below(&mut self, n: u32) -> u32 {
                let roll = self.0.remove(0);
                assert!(roll < n, "{roll} below {n}");
                roll
            }
        }
        fn fill(values: &SpawnValues, hero: u32, minutes: u32, rolls: &[u32]) -> u32 {
            let mut dice = Rolls(rolls.to_vec());
            let played = Played { minutes, sets: 0 };
            let level = fill_level(values, hero, played, &Rules::default(), &mut dice);
            assert!(dice.0.is_empty(), "rolls left: {:?}", dice.0);
            level
        }
        let values = |lowest, highest| SpawnValues {
            density: 50,
            lowest,
            highest,
        };
        // A hero of level 1 in 48,39 (25 to 38): from 25, by `(r % 4 + r % 4)/2 − 1`, 25 in 7
        // cases of 16, as the original's fills come out (#582).
        let west = values(25, 38);
        assert_eq!(fill(&west, 1, 0, &[0, 1]), 24);
        assert_eq!(fill(&west, 1, 0, &[1, 2]), 25);
        assert_eq!(fill(&west, 1, 0, &[3, 2]), 26);
        assert_eq!(fill(&west, 1, 0, &[3, 3]), 27);
        let at_25 = (0..4)
            .flat_map(|a| (0..4).map(move |b| [a, b]))
            .filter(|rolls| fill(&west, 1, 0, rolls) == 25)
            .count();
        assert_eq!(at_25, 7);
        // The start (1 to 4): 1 or 2 by one roll.
        assert_eq!(fill(&values(1, 4), 1, 0, &[0]), 1);
        assert_eq!(fill(&values(1, 4), 1, 0, &[1]), 2);
        // A hero above the highest keeps its level and its band here: 40 by −2 to 3.
        assert_eq!(fill(&west, 40, 0, &[0, 0]), 38);
        assert_eq!(fill(&west, 40, 0, &[5, 5]), 43);
        // A lowest not below the highest gives the highest.
        assert_eq!(fill(&values(10, 8), 1, 0, &[1, 1]), 8);
        // From 90 by −3 to 6, none from 250; the survival counter as `CreateNPC`'s, at most 300.
        assert_eq!(fill(&values(1, 300), 100, 0, &[9, 9]), 106);
        assert_eq!(fill(&values(1, 300), 290, 0, &[]), 290);
        assert_eq!(fill(&values(1, 300), 290, 121, &[]), 300);
        assert_eq!(fill(&values(1, 100), 50, 121, &[2, 3]), 52);
    }

    #[test]
    fn a_fills_creature_takes_its_runs_level_one_or_two_more_in_a_dungeon_held_at_the_highest() {
        let rules = Rules::default();
        let west = SpawnValues {
            density: 50,
            lowest: 25,
            highest: 38,
        };
        let mut rng = Rng::of(48, 39, 0);
        let wolf = (568, false);
        assert_eq!(filled_level(25, false, &west, wolf, &rules, &mut rng), 25);
        // Held at the highest by the level's setter (#562), but a horse.
        assert_eq!(filled_level(43, false, &west, wolf, &rules, &mut rng), 38);
        assert_eq!(
            filled_level(43, false, &west, (554, true), &rules, &mut rng),
            43
        );
        // In a dungeon one or two more, a roll each (#570), held there too.
        let dungeon: Vec<u32> = (0..100)
            .map(|_| filled_level(25, true, &west, wolf, &rules, &mut rng))
            .collect();
        assert!(dungeon.contains(&26) && dungeon.contains(&27));
        assert!(dungeon.iter().all(|level| (26..=27).contains(level)));
        assert_eq!(filled_level(38, true, &west, wolf, &rules, &mut rng), 38);
    }

    #[test]
    fn a_scripts_creature_takes_the_heros_level_within_its_sectors_at_most_their_highest() {
        /// A roll below 2 that always gives the value it holds.
        struct Roll(u32);
        impl Dice for Roll {
            fn below(&mut self, n: u32) -> u32 {
                assert_eq!(n, 2);
                self.0
            }
        }
        let values = |lowest, highest| SpawnValues {
            density: 50,
            lowest,
            highest,
        };
        // The blacksmith 688, a creature that is no horse.
        fn npc(values: Option<&SpawnValues>, hero: u32, raise: Raise, roll: u32) -> u32 {
            scripted_level(values, hero, raise, 688, &Rules::default(), &mut Roll(roll))
        }
        let start = Raise::Played(Played::default());
        // The blacksmith's plateau of 50,44 (4 to 7) and the trader of 64,41 (29 to 45) for a hero
        // of level 1, read in the original (#530); the start (1 to 4), within its levels.
        let smith = values(4, 7);
        assert_eq!(npc(Some(&smith), 1, start, 1), 4);
        assert_eq!(npc(Some(&values(29, 45)), 1, start, 1), 29);
        assert_eq!(npc(Some(&values(1, 4)), 1, start, 0), 1);
        assert_eq!(npc(Some(&values(1, 4)), 1, start, 1), 2);
        // Above its highest the highest; at it, one more held back at the highest by the
        // level's setter (#562).
        assert_eq!(npc(Some(&smith), 9, start, 1), 7);
        assert_eq!(npc(Some(&smith), 7, start, 1), 7);
        // A sector without its levels holds none and rolls none, and the setter holds its
        // creature at bronze's `LevelKap`, 0 (#2870); one with a lowest of 0 rolls none.
        assert_eq!(npc(None, 3, start, 1), 0);
        assert_eq!(npc(Some(&values(0, 7)), 1, start, 1), 1);
        assert_eq!(npc(Some(&values(0, 7)), 9, start, 1), 7);
        // A horse by an eighth of the hero's riding, without the survival counter, and not held at
        // the sector's highest.
        let horse = |riding| Raise::Horse { riding };
        assert_eq!(npc(Some(&smith), 1, horse(7), 1), 4);
        assert_eq!(npc(Some(&smith), 1, horse(17), 1), 6);
        assert_eq!(npc(Some(&smith), 7, horse(17), 1), 10);
        // The survival counter: no more below 15 minutes, a per cent from 15, five from 121
        // minutes, up to the sector's highest.
        let played = |minutes| Raise::Played(Played { minutes, sets: 0 });
        let high = values(40, 250);
        assert_eq!(npc(Some(&high), 100, played(14), 0), 100);
        assert_eq!(npc(Some(&high), 100, played(15), 0), 101);
        assert_eq!(npc(Some(&high), 50, played(120), 0), 52);
        // 50 × 1.05 + 0.5 by the original's 0.01 of a float lies just below 53.
        assert_eq!(npc(Some(&high), 50, played(121), 0), 52);
        assert_eq!(npc(Some(&high), 60, played(121), 0), 63);
        assert_eq!(npc(Some(&smith), 4, played(100_000), 0), 4);
        assert_eq!(npc(Some(&values(40, 100)), 100, played(121), 0), 100);
    }

    #[test]
    fn the_level_setter_holds_a_creature_at_its_sectors_highest_but_a_horse() {
        let rules = Rules::default();
        let start = SpawnValues {
            density: 50,
            lowest: 1,
            highest: 4,
        };
        assert_eq!(held_level(3, Some(&start), 295, false, &rules), 3);
        assert_eq!(held_level(5, Some(&start), 295, false, &rules), 4);
        // Without a highest, at bronze's `LevelKap` alone, 0, as the original leaves it (#2870).
        assert_eq!(held_level(5, None, 295, false, &rules), 0);
        // The type 701 at 300 wherever it stands; a horse at 250.
        assert_eq!(held_level(280, Some(&start), 701, false, &rules), 280);
        assert_eq!(held_level(400, Some(&start), 701, false, &rules), 300);
        assert_eq!(held_level(30, Some(&start), 554, true, &rules), 30);
        assert_eq!(held_level(300, None, 554, true, &rules), 250);
    }

    #[test]
    fn a_creatures_kills_raise_its_level_past_its_levels_end_as_the_setter_holds_it() {
        // The setter starts a creature at its level's start, so that one of level 13 needs 30,600
        // more for its level 14 (docs/re/fight.md, "A strike's resolution").
        assert_eq!(level_start(1), 0);
        assert_eq!(level_start(2), 300);
        assert_eq!(level_start(13), 113_700);
        assert_eq!(level_end(13) - level_start(13), 30_600);
        let mut points = level_start(13);
        assert_eq!(creature_earns(&mut points, 13, 116), None);
        assert_eq!(points, 113_816);
        assert_eq!(creature_earns(&mut points, 13, 30_484), Some(14));
        // Two levels at once; the top level's end holds the points.
        let mut points = level_start(2);
        assert_eq!(creature_earns(&mut points, 2, 5_600), Some(5));
        let mut points = level_start(216);
        assert_eq!(creature_earns(&mut points, 216, u64::from(u32::MAX)), None);
        assert_eq!(points, level_end(216) - 1);
        // The setter holds the level reached at the sector's highest, a boss's and a champion's
        // `LevelUpBoss` and `LevelUpChamp` above it, a big one's not at all.
        let rules = Rules::default();
        let start = SpawnValues {
            density: 50,
            lowest: 1,
            highest: 4,
        };
        let [boss, champion] = rules.ranks.level_up;
        assert_eq!(Rank::Common.held(5, Some(&start), 295, false, &rules), 4);
        assert_eq!(Rank::Levelled.held(5, Some(&start), 343, false, &rules), 4);
        assert_eq!(Rank::Common.held(400, None, 701, false, &rules), 300);
        assert_eq!(
            Rank::Boss.held(14, Some(&start), 689, false, &rules),
            4 + boss
        );
        assert_eq!(
            Rank::Champion.held(14, Some(&start), 76, false, &rules),
            4 + champion
        );
        assert_eq!(Rank::Boss.held(14, Some(&start), 689, true, &rules), 14);
        assert_eq!(Rank::Boss.held(3, Some(&start), 689, false, &rules), 3);
    }

    #[test]
    fn a_scripts_level_tag_gives_a_boss_or_its_level_within_its_sectors_highest() {
        let rules = Rules::default();
        let values = |lowest, highest| SpawnValues {
            density: 50,
            lowest,
            highest,
        };
        let start = values(1, 4);
        // 1000: a boss of the marker level 1, which then takes the hero's level plus two within
        // its sector's, as a fill's boss.
        assert_eq!(Rank::of_tag(BOSS_TAG), Rank::Boss);
        assert_eq!(
            tagged_level(BOSS_TAG, Some(&start), 577, false, &rules),
            Some(1)
        );
        assert_eq!(
            Rank::Boss.level(1, (1, Played::default()), &start, false, &rules),
            3
        );
        // Any other: that level, with no hero's level, lowest or survival counter in it, at most
        // its sector's highest: the goodie 692 of 60,75 (6 to 10) at 6, the guards of the start
        // script's garrison in 52,39 (1 to 4) of the tag 5 at 4.
        assert_eq!(Rank::of_tag(6), Rank::Common);
        assert_eq!(
            tagged_level(6, Some(&values(6, 10)), 692, false, &rules),
            Some(6)
        );
        assert_eq!(
            tagged_level(1, Some(&values(6, 10)), 692, false, &rules),
            Some(1)
        );
        assert_eq!(tagged_level(5, Some(&start), 295, false, &rules), Some(4));
        // A horse at most 250, wherever it stands; the type 701 at most 300.
        assert_eq!(
            tagged_level(128, Some(&start), 554, true, &rules),
            Some(128)
        );
        assert_eq!(
            tagged_level(300, Some(&start), 554, true, &rules),
            Some(250)
        );
        assert_eq!(
            tagged_level(400, Some(&start), 701, false, &rules),
            Some(300)
        );
        // A sector without levels holds it at bronze's `LevelKap`, 0 (#2870).
        assert_eq!(tagged_level(5, None, 295, false, &rules), Some(0));
        // 0 or none: the rule of the records without one.
        assert_eq!(Rank::of_tag(0), Rank::Common);
        assert_eq!(tagged_level(0, Some(&start), 295, false, &rules), None);
    }

    #[test]
    fn the_effect_53_turns_a_part_of_the_physical_damage_into_fire() {
        // The Daemon's 1098 as the original's driver showed it: 16.84 to 20.84 physical became
        // 14.84 to 17.84 and a fire damage of 2 to 3.
        let mut damage = [[16.84, 20.84], [0.0, 0.0], [0.0, 0.0], [0.0, 0.0]];
        let turns = Effect {
            whole: 1,
            level: 0x100,
            ..Effect::new(effects::TURNS, 0.871)
        };
        turn_damage(&mut damage, &turns);
        assert!((damage[0][0] - 14.84).abs() < 1e-4 && (damage[0][1] - 17.84).abs() < 1e-4);
        assert_eq!(damage[1], [2.0, 3.0]);
        // A kind beyond the four changes nothing.
        let mut same = [[10.0, 20.0]; KINDS];
        turn_damage(
            &mut same,
            &Effect {
                level: 0x500,
                ..turns
            },
        );
        assert_eq!(same, [[10.0, 20.0]; KINDS]);
    }

    #[test]
    fn the_effect_53_of_the_forms_level_10_turns_three_quarters() {
        // The original's fire form at the level 10: 30.7 to 34.7 physical became 7.7 to 8.7 and
        // 23 to 26 fire (#4096).
        let mut damage = [[30.7, 34.7], [0.0, 0.0], [0.0, 0.0], [0.0, 0.0]];
        let turns = Effect {
            whole: 10,
            level: 0x100,
            ..Effect::new(effects::TURNS, 0.871)
        };
        assert!((turned(&turns) - 0.7487).abs() < 1e-4);
        turn_damage(&mut damage, &turns);
        assert_eq!(damage[1], [23.0, 26.0]);
        assert!((damage[0][0] - 7.7).abs() < 1e-4 && (damage[0][1] - 8.7).abs() < 1e-4);
        // The value is held between 0 and 1.
        assert_eq!(
            turned(&Effect {
                value: 1.5,
                ..turns
            }),
            0.0
        );
        assert_eq!(
            turned(&Effect {
                value: -0.5,
                ..turns
            }),
            1.0
        );
    }

    #[test]
    fn the_daemons_forms_raise_a_second_multiplier_by_their_level() {
        let rules = Rules::default();
        let form = |art, whole| Effect {
            whole,
            art,
            level: 0x100,
            ..Effect::new(effects::TURNS, 0.871)
        };
        // The fire form raises the fire's, the poison form the poison's, the energy form the
        // magic's, by `DaemonDamageBonus` (2) times 0.01 times the level.
        let rise = |art, whole| form_rise(&form(art, whole), &rules);
        assert_eq!(rise(1098, 10).map(|(kind, _)| kind), Some(1));
        assert_eq!(rise(1099, 10).map(|(kind, _)| kind), Some(3));
        assert_eq!(rise(1100, 10).map(|(kind, _)| kind), Some(2));
        let by = |art, whole| rise(art, whole).map_or(0.0, |(_, by)| by);
        assert!((by(1100, 10) - 0.2).abs() < 1e-6);
        assert!((by(1098, 1) - 0.02).abs() < 1e-6);
        // Another art's effect 53, or another effect of the form, raises none.
        assert_eq!(rise(1097, 10), None);
        assert_eq!(rise(1101, 10), None);
        let resistance = Effect {
            art: 1100,
            ..Effect::new(9, 210.0)
        };
        assert_eq!(form_rise(&resistance, &rules), None);
        // In the recompute the energy form of the level 10 raises the magic's multiplier by 0.2,
        // as #4096's measures in the original, and no other.
        let wolf = a_wolf();
        let with =
            |effects: &[Effect]| combat_with(&wolf, 10, Holds::default(), &[], effects, &rules);
        let plain = with(&[resistance]);
        let energy = with(&[
            Effect {
                level: 0x200,
                ..form(1100, 10)
            },
            resistance,
        ]);
        assert!((energy.multipliers[2] - plain.multipliers[2] - 0.2).abs() < 1e-5);
        assert!((energy.multipliers[3] - plain.multipliers[3]).abs() < 1e-6);
        assert!((energy.multipliers[1] - plain.multipliers[1]).abs() < 1e-6);
        // The fire form raises the fire's, where the original's raises the poison's.
        let fire = with(&[form(1098, 10), resistance]);
        assert!((fire.multipliers[1] - plain.multipliers[1] - 0.2).abs() < 1e-5);
        assert!((fire.multipliers[3] - plain.multipliers[3]).abs() < 1e-6);
    }

    #[test]
    fn a_much_stronger_attacker_knocks_the_hero_down_twice_at_most() {
        // Above by more than 4 and the roll: 10 against 5 with the roll 0, not with 1.
        assert!(knocks_down((10, 5), 0, (100, 100), 0));
        assert!(!knocks_down((10, 5), 1, (100, 100), 0));
        assert!(knocks_down((11, 5), 1, (100, 100), 1));
        // A blow below the health, or a third knock-down, does not.
        assert!(!knocks_down((30, 5), 0, (99, 100), 0));
        assert!(!knocks_down((30, 5), 0, (100, 100), 2));
    }

    #[test]
    fn a_restocked_horse_takes_the_heros_level_within_the_sectors() {
        let rules = Rules::default();
        let values = SpawnValues {
            lowest: 4,
            highest: 8,
            ..SpawnValues::default()
        };
        // Bronze adds nothing: below the lowest, above the highest, within with the roll.
        assert_eq!(rules.restock_level(1, Some(&values), 1), 4);
        assert_eq!(rules.restock_level(30, Some(&values), 1), 8);
        assert_eq!(rules.restock_level(6, Some(&values), 1), 7);
        assert_eq!(rules.restock_level(6, Some(&values), 0), 6);
        // A sector of no levels: the hero's.
        assert_eq!(rules.restock_level(6, None, 1), 6);
    }

    #[test]
    fn a_knocked_down_hero_keeps_a_ninth_of_its_health() {
        assert_eq!(knocked_damage(900), 800);
        assert_eq!(knocked_damage(100), 89);
        // Below 9 it keeps 1, and of 1 it keeps none.
        assert_eq!(knocked_damage(8), 7);
        assert_eq!(knocked_damage(1), 1);
    }

    #[test]
    fn a_carried_hero_counts_its_learnt_skills_in_its_next_levels_points() {
        // The installation's Dwarf: level 29, five skills held, one to learn, nine points.
        let mut dwarf = Experience::carried((1_800_000, 29), (0, 9, 1), 5);
        assert_eq!(
            (dwarf.level, dwarf.skill_points, dwarf.to_learn()),
            (29, 9, 1)
        );
        // Level 30 counts his five slots, the one to learn and the one it opens: four points.
        assert!(dwarf.add(level_end(29) - 1_800_000, &Rules::default()));
        assert_eq!(
            (
                dwarf.level,
                dwarf.attribute_points,
                dwarf.skill_points,
                dwarf.to_learn()
            ),
            (30, 1, 13, 2)
        );
    }
}
