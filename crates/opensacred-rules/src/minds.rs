//! The creatures' decisions (docs/re/ai.md, docs/re/fight.md): what a creature does next by its
//! state, its surroundings and the time step. Each is dormant until its own timer or the hero's
//! look wakes it (`0x5375C0`, `0x547070`), and dormant again farther than 1,500 from the hero
//! (`0x542B20`); a hostile creature steps about by the idle action (`0x54EA30`), a group's members
//! together, or comes at the hero and keeps the band of its reach, takes its place about the hero
//! beside the hero's nearest hostile, flees wounded and goes home from too far (`0x4E0300`), or
//! with a ranged weapon keeps 300 to 800 from the hero and shoots (`0x4DBFC0`), going to melee
//! when the hero attacks it from near and taking a bow again beyond its reach (`0x4D4B70`,
//! `0x4D4A80`); without a straight line or a way to the hero it goes for a door that a hero
//! turned and opens it (`0x4D4800`, `0x53A170`); a peaceful animal flees, steps away and strolls
//! about home, a guard keeps its post, and a townsperson and a child roll what they do at each of
//! the hero's looks, by their behaviours (`0x4EF150`); a creature that shares its cell with
//! another parts from it (`0x544890`), and one that walks into the hero's way steps aside
//! (`0x547070`). The hero's
//! attack chooses where it stands and when it strikes (`0x6172C0`).
//! Here too: the sides by which two creatures are hostile and the side that a maker or a script
//! gives a creature ([`hostile`], [`made_side`], [`created_side`]; docs/re/fight.md, "Sides"); a
//! hostile creature taking another that fights for its foe (`0x54338B`) and a group's alarm
//! (`0x46AE70`); the followers keeping by their masters and fighting for them ([`keeps`],
//! [`defends`]; docs/re/ai.md, "Followers"); the casters' decisions by their marks and the
//! bosses' keep-back ([`Mind::cast`], with [`crate::casts`]); the riders' circling and charge;
//! the flyers' take-off, height and landing ([`take_off`], [`climbs`], [`lands`]); a creature's
//! sight of the hero ([`sees`]); the holds of a knockback and a stun ([`Mind::knocked`]); and
//! the townsfolk's doings and their icons ([`activity`]).
//! `opensacred-game` (`ai`, `attack`) keeps the creatures' minds as components, the systems that
//! read the world and carry the decisions out, and the world's points; this module is the rules
//! alone, over points of the ground ([`Spot`]).

use std::ops::{Add, Mul, RangeInclusive, Sub};

use crate::casts;
use crate::drops::Difficulty;
use crate::spawning::Dice;

/// A point of the ground in the world's units, the original's (a cell's side is 53.66563,
/// `CreateNPC` `0x482E9D`; docs/02 §5.1), in which the creatures' distances are measured: `x`
/// and `y` along the grid, which the game's world takes as its x and z.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
}

impl Spot {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Its distance from the origin.
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    /// Its direction, of length 1, or the origin for a point too near it.
    fn unit(self) -> Self {
        let recip = self.length().recip();
        if recip.is_finite() && recip > 0.0 {
            self * recip
        } else {
            Self::default()
        }
    }

    /// Its distances from the origin along each axis.
    fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs())
    }

    /// It turned about the origin by `degrees`, as the game's world turns a point about its
    /// vertical: clockwise on the ground's `x` and `y`, so that `turned(−a)` is the original's
    /// turn by `a` (`x·cos a − y·sin a`, `x·sin a + y·cos a`).
    fn turned(self, degrees: f32) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Self::new(self.x * cos + self.y * sin, self.y * cos - self.x * sin)
    }
}

impl Add for Spot {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Spot {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f32> for Spot {
    type Output = Self;

    fn mul(self, factor: f32) -> Self {
        Self::new(self.x * factor, self.y * factor)
    }
}

/// How often the hero looks about, in seconds (`0x547070`), and how far, in world units.
const LOOK_EVERY: f32 = 0.3;
pub const RANGE: f32 = 1_875.0;
/// How near the hero wakes a hostile creature of bit 0, standing and while it moves.
const WAKES: f32 = 800.0;
const WAKES_MOVING: f32 = 400.0;
/// How far from the hero, along the grid's x and y, an awake creature goes dormant again
/// (`0x542B20`).
const FAR_X: f32 = 1_500.0;
const FAR_Y: f32 = 1_000.0;
/// How far from home along an axis sends a hostile creature home, in one case of six.
const AWAY: f32 = 200.0;
/// A step of the idle action: within 150 along each axis (`rand() % 301 − 150`).
const STEP: i32 = 150;
/// How far a group's member's step strays from its fellow's (`±50`).
const FELLOW: i32 = 50;
/// The periods of the creatures' timers, and the jitter of each firing (`0x5375C0`).
const PERIOD: f32 = 5.0;
/// The least count of a creature's timer that its update keeps, a count set back further put to
/// 0 (`0x8911C8`), and the most period, a longer one put to [`PERIOD`] (`0x891024`): its bounds
/// (`0x537F45`–`0x537F71`, docs/re/ai.md, "Its timer's count").
const COUNT_LEAST: f32 = -150.0;
const PERIOD_MOST: f32 = 150.0;
const PERIOD_HOSTILE: f32 = 2.5;
const JITTER: f32 = 1.5;
/// The flags whose creatures' own timers wake them: the hostile ones and the townsfolk.
const TIMED: u32 = 0x3 | 0x408;
/// How long a knocked-back creature is held, its timer set to fire then (`0x531AF7`: `+0x208`
/// set to `+0x204` less the float 3.0 at `0x890768`; [`Mind::knocked`]).
const HELD: f32 = 3.0;
/// The least time a stunned creature is held (`0x4FF0B0` at `0x5009B1`, the float 2.0 at
/// `0x890750`; [`Mind::stunned`]).
const STUNNED: f32 = 2.0;
/// How long a creature that a strike's stun takes is held (`0x56D74B`; [`Mind::shocked`]).
const SHOCKED: f32 = 0.5;

/// The heroes' side (`+0x1F0`), their types' `Creature.pak` class (`0x43ADC0`).
pub const HEROES: u8 = 1;
/// The soldiers' side: the guards, the soldiers and the knights (the types 274 to 303, 184, 197,
/// 199, 213, 249, 257 and 339 to 341), whose friendship with the heroes a horse's theft breaks
/// for its while ([`Mind::provoked`]).
pub const SOLDIERS: u8 = 7;

/// Which sides are friends (`0x890A30`, the client's table of 16 × 16 bytes that `0x423580`
/// reads by two creatures' sides `+0x1F0`, docs/re/fight.md, "Sides"): bit `b` of row `a` set
/// when side `a` is a friend of side `b`, clear when hostile to it. The heroes (1) are friends of
/// the sides 0, 1, 3, 4, 6 and 7 and hostile to the others; side 13 is hostile to all.
const FRIENDS: [u16; 16] = [
    0xDFFF, 0x00DB, 0xDF75, 0x00DB, 0x00DB, 0xCE75, 0xDFFF, 0x00DB, 0xDF55, 0x5F75, 0xDF75, 0xDF75,
    0xDF55, 0x0000, 0xDF75, 0xDC55,
];

/// The type that is hostile to every creature but those of its own type and of the types 99 and
/// 109, whatever their sides (`0x4236F3`).
const AGAINST_ALL: u32 = 75;

/// The animals' side, which the creature maker and `CreateNPC` make hostile even where it is
/// (`0x481002`, `0x48366B`).
const ANIMALS: u8 = 6;

/// Whether a creature of side `side` and type `creature` is hostile to the heroes (`0x548F60`,
/// `0x423580`): its side's row of [`FRIENDS`] without the heroes' bit, or its type
/// [`AGAINST_ALL`]. The flags word's bit `0x40000`, which turns the answer over, is the field
/// `Mind::turned`'s. An animal that a bearer of the items' bonus 864 makes its foe is the field
/// `Mind::foe_of_bearer`'s (#3395). A ridden horse keeps the horses' side, where the original's
/// takes its rider's: it stands aside under its rider, every hit that reaches it striking the
/// rider once (docs/decisions/fight.md, "A ridden horse's hit strikes its rider once").
pub fn hostile_to_heroes(side: u8, creature: u32) -> bool {
    hostile(side, creature, HEROES, 0)
}

/// The types that the type [`AGAINST_ALL`] is a friend of, and they of it.
const SPIDERS_FRIENDS: [u32; 3] = [AGAINST_ALL, 99, 109];

/// The Underworld's two pairs of types each hostile to the other's whatever their sides
/// (`0x423699` to `0x4236DB`, #2905), and the reach of the first's look for the second among the
/// hero's hostiles ([`underworld_foe`]).
pub const UNDERWORLD_HUNTERS: [u32; 2] = [189, 334];
pub const UNDERWORLD_HUNTED: [u32; 2] = [188, 245];
pub const HUNTERS_LOOK: f32 = 500.0;

/// The classes of `Creature.pak` of which each takes one of the other for its foe in one case of
/// two among the hero's hostiles ([`underworld_foe`]): the dryads' and the guards'; and the reach
/// of the first's look.
pub const DRYADS_CLASS: u8 = 15;
pub const GUARDS_CLASS: u8 = 9;
pub const DRYADS_LOOK: f32 = 700.0;

/// Whether a creature of side `side` and type `creature` is hostile to one of side `other_side`
/// and type `other` (`0x423580`, through `0x548F60` and `0x549000`): its side's row of
/// [`FRIENDS`] without the other's side's bit, either of them of the type [`AGAINST_ALL`] and
/// the other not of its friends' types, 75, 99 and 109 (`0x4236D9` to `0x423707`), or either of
/// [`UNDERWORLD_HUNTERS`] and the other of [`UNDERWORLD_HUNTED`]. The client's other cases are
/// not followed ([`hostile_to_heroes`]).
pub fn hostile(side: u8, creature: u32, other_side: u8, other: u32) -> bool {
    let friends = FRIENDS.get(usize::from(side)).is_some_and(|row| {
        u32::from(*row) & 1_u32.checked_shl(u32::from(other_side)).unwrap_or(0) != 0
    });
    let spider = |a: u32, b: u32| a == AGAINST_ALL && !SPIDERS_FRIENDS.contains(&b);
    let hunts = |a: u32, b: u32| UNDERWORLD_HUNTERS.contains(&a) && UNDERWORLD_HUNTED.contains(&b);
    !friends
        || spider(creature, other)
        || spider(other, creature)
        || hunts(creature, other)
        || hunts(other, creature)
}

/// How near a creature turned over takes its foe of the hero's hostiles ([`turned_foe`]).
pub const TURNED_TAKES_WITHIN: f32 = 1_000.0;

/// The foe that a creature turned over by the effect 14 takes by its behaviour of `0x40000`
/// (`0x4EF150` at `0x4EFE3F`, sending itself the event `0x100`; docs/re/ai.md, "Foes among the
/// creatures", #3976): the nearest of the hero's hostiles `listed` but itself, nearer it than
/// [`TURNED_TAKES_WITHIN`], whether it fights or not, its index in `listed`; none without one.
pub fn turned_foe(listed: &[(Foe, Listed)]) -> Option<usize> {
    listed
        .iter()
        .enumerate()
        .filter(|(_, (_, seen))| seen.distance < TURNED_TAKES_WITHIN)
        .min_by(|a, b| a.1.1.distance.total_cmp(&b.1.1.distance))
        .map(|(index, _)| index)
}

/// A creature of the hero's list of hostiles (`0xAD3CE0`) as an idle hostile's look sees it
/// ([`underworld_foe`]): its type, its class, whether the two are hostile one way or the other
/// by their sides and types ([`hostile`]), its distance from the looker, and the looker's own
/// distance from the hero where it is in the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listed {
    pub creature: u32,
    pub class: u8,
    pub hostile: bool,
    pub distance: f32,
}

/// The foe that an idle hostile of the type `creature` and the class `class` takes among the
/// hero's hostiles `listed` after its look among the fighting creatures (`0x543631` to
/// `0x543B9E`, #2905), its index in `listed`, `own` its own distance from the hero where it is in
/// the list (else the first's), `roll` a `rand() % 2`, rolled only where one is found:
/// - one of [`UNDERWORLD_HUNTERS`] the nearest of [`UNDERWORLD_HUNTED`] within [`HUNTERS_LOOK`];
/// - else one of [`DRYADS_CLASS`] the nearest of [`GUARDS_CLASS`] within [`DRYADS_LOOK`] hostile
///   to it one way or the other, by a roll not 0;
/// - else one of [`GUARDS_CLASS`] the nearest of [`DRYADS_CLASS`] nearer it than its own
///   distance from the hero, by a roll not 0;
///
/// none otherwise, the foe it had kept.
pub fn underworld_foe(
    (creature, class): (u32, u8),
    listed: &[Listed],
    own: f32,
    roll: impl FnOnce() -> u32,
) -> Option<usize> {
    let nearest = |within: f32, takes: &dyn Fn(&Listed) -> bool| {
        listed
            .iter()
            .enumerate()
            .filter(|(_, other)| other.distance < within && takes(other))
            .min_by(|a, b| a.1.distance.total_cmp(&b.1.distance))
            .map(|(index, _)| index)
    };
    if UNDERWORLD_HUNTERS.contains(&creature) {
        return nearest(HUNTERS_LOOK, &|other| {
            UNDERWORLD_HUNTED.contains(&other.creature)
        });
    }
    let found = match class {
        DRYADS_CLASS => nearest(DRYADS_LOOK, &|other| {
            other.class == GUARDS_CLASS && other.hostile
        }),
        GUARDS_CLASS => nearest(own, &|other| other.class == DRYADS_CLASS),
        _ => None,
    }?;
    (!roll().is_multiple_of(2)).then_some(found)
}

/// The side hostile to and from every side, which a script's `Attack` gives one of a pair that
/// is hostile neither way (`0x4A2B40`; [`FRIENDS`]' row 13 is 0 and no row has its bit).
pub const AGAINST_EVERY_SIDE: u8 = 13;

/// Which of a script's `Attack`'s attacker and target takes the side [`AGAINST_EVERY_SIDE`]
/// (`0x4A2B40`, `0x548FB0`; #1830), each a side and a type, the hero for none as the target: none
/// where either is hostile to the other; else the attacker where it is hostile to the heroes;
/// else the target, where it is hostile to the heroes, or always where a group attacks a group,
/// `groups`. A pair that stays friendly fights not.
pub fn attack_sides(attacker: (u8, u32), target: Option<(u8, u32)>, groups: bool) -> Sided {
    let (side, creature) = attacker;
    let either = match target {
        Some((other_side, other)) => {
            hostile(side, creature, other_side, other) || hostile(other_side, other, side, creature)
        }
        None => hostile_to_heroes(side, creature),
    };
    if either {
        Sided::Neither
    } else if hostile_to_heroes(side, creature) {
        Sided::Attacker
    } else {
        match target {
            Some((other_side, other)) if groups || hostile_to_heroes(other_side, other) => {
                Sided::Target
            }
            _ => Sided::Neither,
        }
    }
}

/// Which of an `Attack`'s pair turns against every side ([`attack_sides`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sided {
    Neither,
    Attacker,
    Target,
}

/// The side that the creature maker gives a creature of `Creature.pak` class `class` and type
/// `creature` that it makes hostile or peaceful, `hostile` (`0x480D40`, from `0x480F24`, as a
/// fill's entries ask): its class (`0x43ADC0`, as the constructor gives it); 2 when it is made
/// hostile and its class is not hostile to the heroes, or is the animals'; 3 when it is made
/// peaceful and its class is hostile, but the animals'.
pub fn made_side(class: u8, creature: u32, hostile: bool) -> u8 {
    let against = hostile_to_heroes(class, creature);
    match hostile {
        true if !against || class == ANIMALS => 2,
        false if against && class != ANIMALS => 3,
        _ => class,
    }
}

/// Whether `CreateNPC`'s operand-less tags `tags`, in order, make its creature hostile or
/// peaceful (`0x482510`, the record's hostility at `[ESP+0x34]`, −1 for neither): `0x08`
/// hostile; `0x0E` and the modes `0x2B`, `0x2E`, `0x30`, `0x32` and `0x42` peaceful; the last of
/// them counts, and `0x8D`, handled after the tags, makes it peaceful whatever comes before
/// (`0x4833C6`).
pub fn created_hostility(tags: impl IntoIterator<Item = u8>) -> Option<bool> {
    let (mut hostility, mut seated) = (None, false);
    for tag in tags {
        match tag {
            0x08 => hostility = Some(true),
            0x0E | 0x2B | 0x2E | 0x30 | 0x32 | 0x42 => hostility = Some(false),
            0x8D => seated = true,
            _ => {}
        }
    }
    if seated { Some(false) } else { hostility }
}

/// The side that `CreateNPC` gives its creature of `Creature.pak` class `class` and type
/// `creature`, with the flags word `flags` that its tags make ([`crate::ways::flags_word`]) and
/// their hostility `hostility` ([`created_hostility`]) (`0x483438` to `0x4836B2`): its class, as
/// the constructor gives it (`0x43ADC0`), or 2 with the tag `0x85` (`+0x1F4` bit `0x2000000`);
/// then, one of the mode `0x4000` or `0x8000` without a hostility being peaceful, a hostile one 2
/// unless it is hostile to the heroes already and no animal, 14 instead where its mode is
/// `0x4000` or its side 7; a peaceful one 3 when it is hostile to the heroes, 7 instead where its
/// mode is `0x4000` or its side 7; any other keeps its side.
pub fn created_side(class: u8, creature: u32, flags: u32, hostility: Option<bool>) -> u8 {
    let side = if flags & 0x200_0000 != 0 { 2 } else { class };
    let hostility = hostility.or((flags & 0xC000 != 0).then_some(false));
    let against = hostile_to_heroes(side, creature);
    let guarding = flags & 0x4000 != 0 || side == 7;
    match hostility {
        Some(true) if !against || side == ANIMALS => {
            if guarding {
                14
            } else {
                2
            }
        }
        Some(false) if against => {
            if guarding {
                7
            } else {
                3
            }
        }
        _ => side,
    }
}
/// The side that a `SetNPCState` with a hostility tag gives a creature of side `side` and type
/// `creature` (`0x461540`, after its flags word; docs/re/netscript.md, "`SetNPCState`"): `0x08`
/// (`hostile`) puts one that is not hostile to the hero already, or an animal, on the side 2, or
/// 14 where the record's word `word` ([`crate::ways::state_word`]) has the guards' mode `0x4000`
/// or its side is 7; `0x0E` puts one that is hostile to the hero on the side 3, or 7 so; any other
/// keeps its side.
pub fn stated_side(side: u8, creature: u32, word: u32, hostile: bool) -> u8 {
    let against = hostile_to_heroes(side, creature);
    let guarding = word & 0x4000 != 0 || side == 7;
    match (hostile, guarding) {
        (true, _) if against && side != ANIMALS => side,
        (true, true) => 14,
        (true, false) => 2,
        (false, _) if !against => side,
        (false, true) => 7,
        (false, false) => 3,
    }
}

/// The side that a `SetGroupState` with a hostility tag gives a member of side `side` and type
/// `creature` (`0x49E760`, #1021): as [`stated_side`], but for the animals' case, which it does
/// not have: `0x08` puts a member not hostile to the hero on the side 2, or 14 where the record's
/// word `word` has the guards' mode `0x4000` or its side is 7; `0x0E` puts a hostile one on the
/// side 3, or 7 so.
pub fn grouped_side(side: u8, creature: u32, word: u32, hostile: bool) -> u8 {
    let against = hostile_to_heroes(side, creature);
    let guarding = word & 0x4000 != 0 || side == 7;
    match (hostile, guarding) {
        (true, _) if against => side,
        (true, true) => 14,
        (true, false) => 2,
        (false, _) if !against => side,
        (false, true) => 7,
        (false, false) => 3,
    }
}

/// The colour of the flash that a `SetGroupState`'s hostility `hostile` gives a member of side
/// `side` and type `creature` ([`grouped_side`]): only where it changes the member's side, the
/// generic sparks at its figure (`0x49F172`, `0x49F276`), red as it turns hostile
/// ([`crate::particles::TURNED_HOSTILE`]) and near white as it turns peaceful
/// ([`crate::particles::TURNED_PEACEFUL`]).
pub fn grouped_flash(side: u8, creature: u32, hostile: bool) -> Option<u32> {
    (hostile_to_heroes(side, creature) != hostile).then_some(if hostile {
        crate::particles::TURNED_HOSTILE
    } else {
        crate::particles::TURNED_PEACEFUL
    })
}

/// The behaviours' flags: the wild animals, the farm animals, the guards, the townsfolk
/// (`0x4EF150`); those that the game follows.
const WILD: u32 = 0x40;
const WILD_TOO: u32 = 0x80;
const FARM: u32 = 0x10;
const FARM_LOOSE: u32 = 0x20;
const GUARD: u32 = 0x4000;
const TOWNSFOLK: u32 = 0x8;
const CITIZEN: u32 = 0x400;
/// `CreateNPC`'s tag `0x4C`, which the behaviours take as 8 (`0x4EE030`).
const TOWNSFOLK_TOO: u32 = 0x8000;
const TOWNSFOLKS: u32 = TOWNSFOLK | CITIZEN | TOWNSFOLK_TOO | JUGGLER;
const BEHAVIOURS: u32 = WILD | WILD_TOO | FARM | FARM_LOOSE | GUARD | TOWNSFOLKS;
/// The wild animals' flags, [`WILD`] and [`WILD_TOO`], and the farm animals', [`FARM`] and
/// [`FARM_LOOSE`].
const WILDS: u32 = 0xC0;
const FARMS: u32 = 0x30;
/// How far from the hero, times the camera's zoom, a townsperson goes dormant again
/// (`0x4F0A87`, the float at `0x891028`; the zoom `0x611400`).
const TOWNSFOLK_RANGE: f32 = 600.0;
/// The children's types (`0x43F670`), which always roll 20.
const CHILDREN: [u32; 7] = [229, 230, 231, 702, 703, 704, 705];
/// The torch that a guard or a townsperson takes into its left hand by night, `TORCH_SMALL_ON`
/// (`0x1600`, made by `sdk_OBJ_CREATE_NPOS` and put into the slot 12).
pub const TORCH: u32 = 0x1600;

/// What a guard or a townsperson does with its left hand by night and by day
/// ([`Mind::guard_torch`], [`Mind::townsperson_torch`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Torch {
    /// It takes a torch ([`TORCH`]) into its empty left hand (`sdk_EQUIP` of the slot 12).
    Takes,
    /// It puts away what its left hand holds, which is gone (`0x556A30` of the slot 12 and
    /// `sdk_DESTROY`).
    PutsAway,
}
/// How far a townsperson follows its partner, how near they meet, farther than which it walks
/// up to it, and how near it steps off to 220 from it (`0x4EF150` with the flag 4,
/// `0x4FC490`).
const FOLLOWS_WITHIN: f32 = 900.0;
const MEETS: (f32, f32) = (80.0, 200.0);
const CATCHES_UP: f32 = 240.0;
const STEPS_OFF: f32 = 220.0;
const STEP_OFF_TRIES: usize = 10;
/// How near a townsperson the second nearest trader is taken rather than the nearest
/// (`0x4EE660`).
const TRADER_WITHIN: f32 = 800.0;
/// The children's play (`0x4F2AD7`): within 800 of home about itself, farther than 1,000 800
/// toward home, else about home, within 400 along each axis; one farther than 349 from the hero
/// on a settlement's ground follows it, one within 200 of it turns to it, and one now and then
/// runs to 150 from it.
const PLAYS_ABOUT: i32 = 400;
const PLAYS_NEAR: f32 = 800.0;
const PLAYS_FAR: f32 = 1_000.0;
const GATHERS: f32 = 349.0;
const LOOKS_UP: f32 = 200.0;
const RUNS_UP: f32 = 150.0;
/// How near the hero shoos a child, and how far about itself the child runs off
/// (`0x4F2AD7`, #1364).
const SHOOED_WITHIN: f32 = 500.0;
const SHOOED_ABOUT: i32 = 400;
/// How far a townsperson in danger runs from its threat without a door to go in by, within 100
/// more along each axis (`0x4F0BDA`, `0x4F0F5E`).
const RUNS_FROM: f32 = 700.0;
const RUNS_ASTRAY: i32 = 100;
/// How far from a door a townsperson walks toward it by stages, how far a stage goes, within
/// 150 more along each axis, and how far it wanders without a door at dusk (`0x4F0F5E`).
const DOOR_FAR: f32 = 1_000.0;
const DOOR_STAGE: f32 = 700.0;
const DOOR_STAGE_ASTRAY: i32 = 150;
const WANDERS: i32 = 400;
/// How near the Daemon puts the townsfolk in danger, while the hero has solved fewer than 25
/// quests (`0x4F0BDA`, the hero's `+0x2CF`; **hypothesis**: the quests solved, none yet).
const DAEMON_NEAR: f32 = 500.0;
/// How far a child runs from the Daemon (`0x539F60`).
const FLEES_DAEMON: f32 = 700.0;
/// The children's lines, of which one near the hero says one at random (`0x4F2AD7`).
const CHILD_LINES: [&str; 35] = [
    "KIND_0_0",
    "KIND_1_2",
    "KIND_2_0",
    "KIND_2_3",
    "KIND_3_1",
    "KIND_3_6",
    "KINDGENERVT_2",
    "KINDGENERVT_4",
    "KINDGENERVT_5",
    "KID01",
    "KID02",
    "KID03",
    "KID04",
    "KID05",
    "KID06",
    "KID07",
    "KID08",
    "KID09",
    "KID10",
    "KID11",
    "KID12",
    "KID13",
    "KID14",
    "KID15",
    "KID16",
    "KID17",
    "KID18",
    "KID19",
    "KID20",
    "KID21",
    "KID22",
    "KID23",
    "KID24",
    "KID25",
    "KID26",
];
/// How near the hero a hostile creature comes at it from, and how far it follows it before it
/// gives up (`0x542B20`, `0x4E1B5F`).
const ATTACKS_WITHIN: f32 = 800.0;
const GIVES_UP: f32 = 2_000.0;
/// In how many ticks of one an idle hostile creature looks among the creatures of its sector for
/// one that fights, and of how many cases it takes each it finds in all but one (`0x54338B`).
const LOOKS_FOR_FOES: u32 = 3;
const TAKES_FOE: u32 = 3;
/// How near a guard attacks the nearest creature hostile to it (`0x4EF150`, `0x4EEE40`).
const GUARD_ATTACKS: f32 = 500.0;
/// The size of a creature of a type without one of its own, of which the reach of two creatures
/// is the mean ([`size`], [`reach`], `0x4DBC60`), the band about the reach a creature keeps
/// (`0x4E0300`), and in how many cases of 11 it comes on at a run.
pub const SIZE: u32 = 130;
const BAND: f32 = 15.0;
const RUNS_IN: u32 = 7;
/// How near the hero a wounded creature flees, how far, and in how many ticks of one it does
/// (`0x4E0300`); the leash's distances from home, the nearer for a creature more than
/// [`LEASH_LEVELS`] above the hero, and how far the hero stands for it to hold
/// (`0x4E4023`–`0x4E419C`, [`Mind::leash`]).
const FLEES_WITHIN: f32 = 199.0;
const FLEES_FOR: f32 = 700.0;
const FLEES_ONE_IN: u32 = 8;
/// The flight's order to a struck creature (`0x539F60(0)`, [`runs_off`]): how far beyond its
/// place it runs along the line from its target, the distances from its target between which it
/// runs so, and how far about itself along each axis it runs otherwise.
const RUNS_OFF_FOR: f32 = 700.0;
const RUNS_OFF_ALONG: (f32, f32) = (10.0, 1_000.0);
const RUNS_OFF_ABOUT: i32 = 400;
const LEASH: f32 = 2_500.0;
const LEASH_FAR: f32 = 5_000.0;
const LEASH_LEVELS: u32 = 3;
const LEASH_BEYOND: f32 = 533.0;
/// How near its target a caster walking to its band runs whatever its roll (`0x4E1C80`).
const BAND_RUNS_WITHIN: f32 = 240.0;
/// The places about the hero of the second, third and fourth of its list of hostiles
/// (`0x4E224E`): the directions from the hero along the world's `+x`, `−y` and `+y`, at `R − 15`
/// from it, and how near its place a creature's walk there stops (`+0x176` 40).
const PLACES: [Spot; 3] = [
    Spot::new(1.0, 0.0),
    Spot::new(0.0, -1.0),
    Spot::new(0.0, 1.0),
];
const PLACE_WITHIN: f32 = 40.0;
/// How far along each axis the move's second search moves its point (`0x4F5652`).
const SEARCHES_ASTRAY: i32 = 50;
/// How near a door a creature that went for it opens it, standing (`0x53A170`), and how near the
/// door's point its walk there stops (`+0x176` 20).
const OPENS_WITHIN: f32 = 300.0;
pub const AT_THE_DOOR: f32 = 20.0;
/// How an archer of the class `class` backs off by its roll `roll` of 0 or 1 (`0x4DBFC0`): at a
/// run on 0, at a walk for class 5; at a walk backwards on 1 (`+0x200` bit `0x800`, #3948).
/// Whether it runs, and whether backwards.
fn backs_off_how(roll: u32, class: u8) -> (bool, bool) {
    let backwards = roll != 0;
    (!backwards && class != 5, backwards)
}

/// The archers' band (`0x4DBFC0`): nearer than 300 an archer backs off, up to ten times between
/// its shots, and farther than 800 it comes on, stopping within 450; between, without a straight
/// line to the hero, it goes round to its place turned about the hero by up to 30° either way,
/// stopping within 25; deciding, it shoots from 250 to 650, and moving, anywhere in the band.
const KEEPS: (f32, f32) = (300.0, 800.0);
const BACKS_OFF: u8 = 10;
const COMES_WITHIN: f32 = 450.0;
const GOES_ROUND: u32 = 30;
const GOES_ROUND_WITHIN: f32 = 25.0;
const SHOOTS: (f32, f32) = (250.0, 650.0);
/// The archers' switch to melee (`0x4D4B70`, docs/re/fight.md, "The archers"): an archer whose
/// target attacks it from within 1.5 times the reach between them (`0x4DBC60`) goes to melee in
/// one case of two; before its sub-states, one of class 5 within 150 of its target goes in one
/// case of four, its bow put away, unless its mark (`+0x25F`) is the black rider's 10
/// (`0x4DBFC0`); and a creature that went to melee from its bow takes one again for a target
/// beyond its reach + 100 (`0x4D4A80`).
const SWITCHES_WITHIN: f32 = 1.5;
const DROPS_BOW_WITHIN: f32 = 150.0;
const KEEPS_BOW_MARK: u16 = 0xA;
/// How near a rider shoots at once in the sub-state 1 of its fight at range, whatever its walk
/// and its line (`0x4DC693`–`0x4DC698`; docs/re/fight.md, "A rider at range", #4310).
const RIDER_SHOOTS: f32 = 800.0;
/// The charge (the melee's sub-states 11 and 12, `0x4E2E93`–`0x4E345F`; #2288): one decision
/// in eleven of a riding black rider (`rand() % 11` above 9, `0x4D5A98`), its run at its target
/// until within the reach less 15 or for 20 updates, its legs away of 400 turned ±30°, at most
/// 10, ridden on within 300 of the target, and from 300 its charge again in one case of three
/// with the effect 24 for 10 s.
const CHARGES_ONE_IN: u32 = 11;
/// The hornet hunter's charge, in one decision of three (`0x4DB7B6`: `R(0, 2)` of 2).
const HUNTER_CHARGES_ONE_IN: u32 = 3;
const CHARGE_SHORT: f32 = 15.0;
const CHARGE_UPDATES: u8 = 20;
const CHARGE_AWAY: f32 = 400.0;
const CHARGE_TURN: f32 = 30.0;
const CHARGE_LEGS: u8 = 10;
const CHARGE_LEAVES: f32 = 300.0;
pub const CHARGE_EFFECT_SECONDS: f32 = 10.0;

/// A riding black rider's charge's step, or the hornet hunter's (#2562).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Charge {
    #[default]
    None,
    /// Its run at its target, of the updates run.
    Run(u8),
    /// Its ride away, of the legs ridden.
    Away(u8),
}
/// The marks of a creature that swoops at its target in melee (`0x4D74F9`–`0x4D765B`;
/// docs/re/ai.md, "The flyers", "Swooping"), each the whole mark, its `0xF000` bits with it, as the
/// specials' dispatch compares it (`0x4D51B1`, #3972): `0x80`, which the Vampiress's distracting
/// bat 595 takes as her art 1036 makes it ([`Mind::distracts`]), and `0x100`, which none takes;
/// the dark elves' `0x1FF` and 701's `0x1FE`, which hold both bits, have cases of their own.
const SWOOPS: [u16; 2] = [0x80, 0x100];
/// The mark of the flyers that take their swoop at a melee decision on the ground by a roll
/// `rand() % 4` of [`SWOOP_ROLL`], the gargoyles, the harpies and the flight lizards (the table
/// `0x4DB7E0` → `0x4D74F9`; docs/re/ai.md, "The flyers", #3707), and how near its target a pass
/// must be at least to strike (`0x4E24E7`: on its target's own point it strikes nothing).
const SWOOPS_BY_ROLL: u16 = 0x2;
const SWOOP_ROLL: u32 = 3;
const SWOOP_NEAREST: f32 = 1.0;
/// A swooping flyer's band of its target, the two creatures' reach less this (`0x4DBC60` less
/// 15), within which its pass strikes, and how far beyond its target the pass takes it
/// (`0x4E24CC`–`0x4E2B7B`).
const SWOOP_BAND: f32 = 15.0;
pub const SWOOP_BEYOND: f32 = 350.0;
/// Its turn (`0x4E2B80`–`0x4E2E8E`): nearer than 300 to its target and farther than 450 from its
/// home (the original's beyond 32,000 along an axis is farther too) it flies off to 350 from the
/// target on its own side;
/// farther than 750 it flies at the target; moving with its heading's cosine to the target below
/// 0.8, it flies to a point 300 off along its heading turned by 0.05 rad (**hypothesis** as to
/// the turn), else it passes again.
const TURN_NEAR: f32 = 300.0;
const TURN_HOME: f32 = 450.0;
const TURN_OFF: f32 = 350.0;
const TURN_FAR: f32 = 750.0;
const TURN_COSINE: f32 = 0.8;
const TURN_STEP: f32 = 0.05;
const TURN_AHEAD: f32 = 300.0;

/// A swooping flyer's step in melee (`+0x2A0`'s sub-states 7 and 8): its pass through its
/// target, and its turn back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Swoop {
    #[default]
    Pass,
    Turn,
}

/// What a swooping flyer's pass does to it after its strike ([`pass_terror`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassTerror {
    /// It flies on.
    Flies,
    /// It is set down ([`Mind::set_down`]).
    SetDown,
    /// It is set down, and [`PASS_CAGES`] plant cages hold it.
    Caged,
}

/// How many plant cages a swooping flyer's pass's terror makes about it (`0x4E26F1`).
pub const PASS_CAGES: u32 = 10;

/// The type of the mark 9 (`TYPE_NPC_TATZELANNOY`, `0x43C540`), whose special is its dash at its
/// target (docs/re/ai.md, "The other marks", #4133).
pub const DASHER: u32 = 56;
/// Its dash's decision: one tick in [`DASH_ONE_IN`] (`rand() % 11` of 0, `0x4D5B77`), its target
/// farther than [`DASH_FROM`] and nearer than [`DASH_TO`] (`0x5370B0`), with a straight way to it
/// that the creatures on it block ([`Pursuit::way`]).
const DASH_ONE_IN: u32 = 11;
pub const DASH_FROM: f32 = 150.0;
pub const DASH_TO: f32 = 700.0;
/// A tick of its dash ([`dash_line`]): of the line of cells to its target at most [`DASH_LINE`]
/// steps, and a figure at its first step and at every [`DASH_EVERY`]th after it.
const DASH_LINE: u32 = 110;
const DASH_EVERY: u32 = 19;
/// Its dash's strike's knock-back, the event 3 of the strength 60 (`0x4E1641`).
pub const DASH_KNOCKBACK: f32 = 60.0;

/// The places of one tick of the type 56's dash from `from` at its target `to` (`0x4E18CF`,
/// `0x4E1A0F`, `0x4E1A29`; docs/re/ai.md, "The other marks", the mark 9, #4133): along the line
/// of cells to its target, its steps the longer of the two distances in whole units, at most
/// [`DASH_LINE`] of them taken, the point after its first step and after every [`DASH_EVERY`]th
/// after it, each a figure of it in sparks; it stands on the last after the tick. A point lies its
/// steps along the longer axis, the other axis following the line's slope to the nearest whole
/// unit (seen: 89 across after 96 along a line of (−376, +407)), so that a tick takes it 96 on.
pub fn dash_line(from: Spot, to: Spot) -> Vec<Spot> {
    let delta = Spot::new((to.x - from.x).trunc(), (to.y - from.y).trunc());
    let steps = delta.x.abs().max(delta.y.abs());
    let taken = steps.min(units(DASH_LINE));
    (0_u32..)
        .map(|k| k * DASH_EVERY)
        .take_while(|&count| units(count) < taken)
        .map(|count| {
            let along = units(count + 1) / steps;
            Spot::new(
                from.x + (delta.x * along).round(),
                from.y + (delta.y * along).round(),
            )
        })
        .collect()
}

/// How near two places lie, in whole units, where a creature stepping off its target takes its
/// direction by a roll (`0x4E1E9F`).
const STEP_OFF_ROLLS_WITHIN: f32 = 2.0;
/// The original's pi in the roll's degrees (the double at `0x890F10`).
#[expect(
    clippy::approx_constant,
    reason = "the original's own 3.14, not pi, which moves a step of 100 by a unit at some angles"
)]
const STEP_OFF_PI: f64 = 3.14;

/// The point to which a creature nearer than its band to its target steps back as it decides
/// (`0x4E1E22`–`0x4E1F57`; docs/re/fight.md, "Stepping off its target", #4134): `reach` from its
/// own place `here`, the middle of its band, along the line from its target `target` through
/// it, their distance a whole number rounded to the nearest and each axis's share cut toward 0
/// as the integer division cuts it; where the two places lie within 2 units, at an angle of a
/// roll of whole degrees, pi taken as 3.14, each axis's share cut toward 0. So a creature 75
/// from its target steps `reach` away from it, and one on its target's place steps off it.
pub fn step_off(here: Spot, target: Spot, reach: f32, rng: &mut impl Dice) -> Spot {
    let (dx, dy) = ((here.x - target.x).trunc(), (here.y - target.y).trunc());
    let d = (dx * dx + dy * dy).sqrt().round();
    if d <= STEP_OFF_ROLLS_WITHIN {
        let angle = f64::from(rng.below(360)) * STEP_OFF_PI / 180.0;
        let reach = f64::from(reach);
        return Spot::new(
            here.x + narrow((reach * angle.cos()).trunc()),
            here.y + narrow((reach * angle.sin()).trunc()),
        );
    }
    Spot::new(
        here.x + (reach * dx / d).trunc(),
        here.y + (reach * dy / d).trunc(),
    )
}

/// The point to which a creature of the heroes' class that moves nearer than its band to its
/// target pushes it as it strikes at once (`0x4E4589`–`0x4E4672`; docs/re/fight.md, "Stepping
/// off its target", #4156): the band's lower bound, `reach` less 15, from its own place `here`
/// along the line from it through its target at `target`, their distance a whole number
/// rounded to the nearest and each axis's share cut toward 0 as the integer division cuts it;
/// its own place where the two stand on one, the line's vector 0. So the creature it walks
/// into is put back to the band's lower bound.
pub fn push_off(here: Spot, target: Spot, reach: f32) -> Spot {
    let (dx, dy) = ((target.x - here.x).trunc(), (target.y - here.y).trunc());
    let d = (dx * dx + dy * dy).sqrt().round();
    if d == 0.0 {
        return here;
    }
    let lo = reach - BAND;
    Spot::new(
        here.x + (lo * dx / d).trunc(),
        here.y + (lo * dy / d).trunc(),
    )
}

/// How far from a creature that does not move, along each axis, the point of an order to walk
/// only turns it to face the point (the event 4, `0x52F07A`–`0x52F0E9`; docs/re/ai.md, "An order
/// to walk: the event 4").
pub const ORDER_TURNS_WITHIN: f32 = 30.0;

/// Whether a creature at `here` walks to the point `to` of an order to walk (the event 4,
/// `0x52F07A`–`0x52F177`; docs/re/ai.md, "An order to walk: the event 4", #4156): moving
/// (`moving`, the action 1), whatever the point; standing or striking, to a point farther than
/// [`ORDER_TURNS_WITHIN`] along an axis, a nearer one only turning it to face the point.
pub fn walks_to_order(moving: bool, here: Spot, to: Spot) -> bool {
    moving
        || (to.x - here.x).abs() > ORDER_TURNS_WITHIN
        || (to.y - here.y).abs() > ORDER_TURNS_WITHIN
}

/// A whole number of units of the original's doubles as a float.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a whole step of a few hundred units, which an f32 holds exactly"
)]
fn narrow(value: f64) -> f32 {
    value as f32
}

/// The terror of a swooping flyer's pass on its target, after its strike (`0x4E25E0`–`0x4E28A4`;
/// docs/re/ai.md, "The flyers", #3597): the target's items giving the effect 855 of the value
/// `caging` (`0x4E2616`) and its set 41 the faces `faces` of 101 (M16, `⌊20·D⌋`,
/// `set_bonuses::Stats::terror_faces`), by two rolls of `R(0, 100)`: the flyer is set down where
/// 855 is above 0, or else where `terror` falls below `faces` (`0x4E263D`); and caged where 855
/// holds and `cage` falls below its value (`0x4E26F1`), set 41 alone rolling against 0.
pub fn pass_terror(caging: f32, faces: u32, [terror, cage]: [u32; 2]) -> PassTerror {
    let bears = caging > 0.0;
    if !bears && terror >= faces {
        PassTerror::Flies
    } else if bears && f64::from(cage) < f64::from(caging) {
        PassTerror::Caged
    } else {
        PassTerror::SetDown
    }
}

/// The chance in 101 that a blow of `damage` fells a swooping flyer left at `health` by it, the
/// struck one taking its attacker (`0x535CDD`–`0x535CF6`): `⌊100·d/(h + d)⌋`, 0 for a blow of no
/// damage (docs/re/ai.md, "Foes among the creatures"; seen, #3499).
pub fn swoop_fall_chance(damage: u32, health: u32) -> u32 {
    let whole = u64::from(damage) + u64::from(health);
    if whole == 0 {
        return 0;
    }
    u32::try_from(100 * u64::from(damage) / whole).unwrap_or(0)
}

/// Whether a roll of 0 to 100 (`rand() % 101`, `0x443B20(0, 100)`) below `chance` fells the
/// flyer ([`swoop_fall_chance`]).
pub fn swoop_falls(roll: u32, chance: u32) -> bool {
    roll < chance
}

/// How long a felled swooping flyer's AI stands, its knock-back's hold (`+0x200` bit `0x40000`,
/// its timer set 3 s on, the float at `0x890768`).
pub const SWOOP_FALL_HOLD: f32 = 3.0;

/// How far beyond its reach its target stands for a creature that went to melee from its bow to
/// take one again (`0x4D4A80`, the archers' switch above).
const TAKES_BOW_BEYOND: f32 = 100.0;
/// The weapons of the switch, `items.pak` types made at the creature's level (`0x5D5080`): the
/// four of melee, held in the right hand, and the two bows, held in the left.
pub const SWORD: u32 = 1753;
pub const DAGGER: u32 = 1712;
pub const SWORD_BASTARD: u32 = 1724;
pub const STREITKOLBEN: u32 = 1719;
pub const BOW_SHORT: u32 = 1732;
pub const BOW_LONG: u32 = 1733;
pub const SWITCHED: [u32; 6] = [
    SWORD,
    DAGGER,
    SWORD_BASTARD,
    STREITKOLBEN,
    BOW_SHORT,
    BOW_LONG,
];
/// The black rider, the creature of class 5 that takes the bow-taking's bit back, and the goblin
/// warrior, which takes it back only in one case of three (`0x4D4B70`).
const BLACK_RIDER: u32 = 256;
const GOBLIN_WARRIOR: u32 = 76;
/// The black horse, which takes no idle action, as no creature riding takes one (`0x54EA61`).
const BLACK_HORSE: u32 = 261;
/// How far from the hero a creature of a behaviour goes dormant again (`0x5370B0`, the distance).
pub const BEHAVES_WITHIN: f32 = 1_500.0;
/// One that an animal may fear ([`Mind::fears`]): where it stands, whether it is an animal (the
/// types that `0x426A30` and `0x4266F0` test, of the classes 4 and 6), its flags word (`+0x1F4`),
/// whether it attacks (`0x4EB890`: it has a target in the AI's state 4 or 8, or its action's in
/// the action 3 or 5 or the state 6 or `0xB`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fearsome {
    pub at: Spot,
    pub animal: bool,
    pub flags: u32,
    pub attacks: bool,
}

/// How far a woman's partner stands for her slap at their meeting: farther than 100 and nearer
/// than 140 (`0x4FC490`).
const SLAPS_FROM: f32 = 100.0;
const SLAPS_TO: f32 = 140.0;

/// The jugglers' types, and the flag they take at their first update, with which a juggler is a
/// townsperson that always rolls 9 and plays its instrument ([`roll`]).
const JUGGLERS: [u32; 4] = [78, 79, 82, 104];
const JUGGLER: u32 = 0x1000_0000;
/// How near a creature other than an animal makes a wild animal flee and a farm animal step away,
/// and how near one that attacks makes either (`0x4EF150`, #1364).
const FLEE: f32 = 300.0;
const SHY: f32 = 200.0;
const FLEE_ATTACKER: f32 = 800.0;
/// How far from home along an axis brings a wild animal back, within 50 of it.
const ROAMS: f32 = 380.0;
const BACK: i32 = 50;
/// How far about home the animals stroll: the wild within 100, the farm within 150.
const STROLL_WILD: i32 = 100;
const STROLL_FARM: i32 = 150;
/// How far about itself a townsperson whose roll stops by a door's point walks off (`0x4F332F`).
const WALKS_OFF: i32 = 250;
/// How far from its post along an axis sends a guard back to it, and how far about it a guard
/// strolls.
const POST: f32 = 90.0;
const STROLL_GUARD: i32 = 200;
/// The chance of a stroll, a tick's 1 in 101 (`0x4EF150`, `rand() % 101`), about one in 11 s at
/// the world's tick of 108 ms on average (#608, #617).
const STROLLS: u32 = 101;
/// How near the one it fears a flyer on the ground takes off rather than walking away: a wild
/// animal from its flight below 200 (`0x4F03A1`), a farm animal from its step away below 231
/// (`0x4F0953`).
const TAKES_OFF_WILD: f32 = 200.0;
const TAKES_OFF_FARM: f32 = 231.0;
/// How far a wild flyer's take-off carries it (`0x4F03CA`–`0x4F0451`, read 2026-11-08, #2250):
/// along each axis away from the one it fears five times the run's draw, and 400 times that
/// axis's distance over the whole, its sign not taken.
const TAKE_OFF_RUNS: f32 = 5.0;
const TAKE_OFF_LINE: f32 = 400.0;
/// A flyer's speed aloft, before its pace, at the run's gait whatever its type's speeds
/// (`0x4F75F0`).
pub const FLIES_AT: f32 = 200.0;
/// How high over the ground a flyer flies, and how fast it climbs there and comes down
/// (`0x5941A0`: `0x596600`, `0x596AB7`, `0x598EAF`).
pub const FLIES_HIGH: f32 = 120.0;
pub const CLIMBS: f32 = 110.0;
/// The types that keep flying where their flight comes down to the ground (`0x598FDD`): the
/// Daemon's type 9, the hornets 190, 335 and 336 and the bats 514, 515 and 594 to 596; the bats,
/// whose clips fly, climb to none, and the Daemon's type 9 to 60 (`0x596600`).
const KEEP_FLYING: [u32; 9] = [9, 190, 335, 336, 514, 515, 594, 595, 596];
const BATS: [u32; 5] = [514, 515, 594, 595, 596];
const DAEMONS_TYPE: u32 = 9;
const DAEMONS_TYPE_HIGH: f32 = 60.0;
/// The chance that an idle creature sharing its cell parts, a tick's 1 in 6 (`0x544890`), and how
/// far about home or itself it goes.
const PARTS: u32 = 6;
const PART: i32 = 100;
/// The flag that keeps a creature from parting (`CreateNPC`'s tag `0x74`).
const STAYS: u32 = 0x800_0000;
/// How near the hero a creature not hostile that walks steps aside, how far about itself it
/// looks for a point it reaches, and in how many tries (`0x547070`).
const ASIDE_WITHIN: f32 = 91.0;
const ASIDE: i32 = 200;
const ASIDE_TRIES: usize = 10;
/// The ticks from the one that puts a creature's melee to its decision to the decision's first
/// walk or strike, that one's own among them: the decision comes at its next update and acts at
/// the one after (the sub-states 0 and 6, `0x4E09D7`; docs/re/fight.md, "The decision's tick",
/// #466, #4308).
const DECIDES_IN: u8 = 2;
/// The types whose mark (`+0x25F`, which the creature's maker gives by the type, `0x43C540`) lets
/// their next strike chain in one case of four only (`0x4E4CF0`, #466): the goblins (76 and 118)
/// among them.
const MARKED: &[RangeInclusive<u32>] = &[
    34..=35,
    41..=48,
    52..=53,
    55..=68,
    70..=76,
    80..=81,
    88..=88,
    94..=94,
    96..=98,
    100..=103,
    105..=105,
    118..=118,
    125..=127,
    130..=130,
    133..=133,
    140..=141,
    143..=146,
    182..=187,
    190..=192,
    195..=195,
    202..=208,
    212..=212,
    216..=216,
    218..=219,
    247..=256,
    258..=258,
    262..=271,
    304..=306,
    311..=312,
    319..=321,
    326..=326,
    329..=333,
    335..=336,
    342..=344,
    348..=348,
    350..=354,
    363..=363,
    512..=512,
    567..=571,
    573..=583,
    693..=693,
    697..=697,
    700..=701,
];

/// Whether a creature of type `creature` is marked ([`MARKED`]): its next strike chains in one
/// case of four only.
pub fn marked(creature: u32) -> bool {
    MARKED.iter().any(|types| types.contains(&creature))
}

/// A creature's mind while no foe is near, and in its fight, with the hero or a creature, which
/// a save keeps whole (the original's creature's AI's state and order, `+0xFC` to `+0x14F`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mind {
    /// Where it was made, the point it goes home to.
    pub home: Spot,
    /// Its flags word (`+0x1F4`, `ways::flags_word`).
    pub flags: u32,
    /// Made by a sector's `Enter` function (`+0x14` bit `0x80000000`): its steps turn about the
    /// hero and move its home.
    pub enter: bool,
    /// Its group, if it is in one (`+0x249`).
    pub group: Option<u32>,
    /// Its walk speed in world units a second, before the game's speed, and its run speed.
    pub speed: f32,
    pub run: f32,
    /// Its type, and its `Creature.pak` class: the animals (4 and 6) flee from the others.
    pub creature: u32,
    pub class: u8,
    /// Its mark as the specials changed it, a Fetzer's phase (#2568), none where it is its
    /// type's ([`Mind::mark`]).
    pub phase: Option<u16>,
    /// Its side (`+0x1F0`), by which it is hostile to the hero or not ([`hostile_to_heroes`]):
    /// as the creature maker leaves it for the flags' bit 0, which it sets on a creature that it
    /// makes hostile ([`made_side`]), unless its maker gives it another ([`created_side`]).
    pub side: u8,
    /// Whether it has a dialogue (`+0x245`, `sdk_STAMP_IDX` `0x5498F0`), which holds it: a
    /// townsperson keeps still, a guard does not stroll, a crowded creature does not part.
    pub dialogue: bool,
    /// Whether `CreateNPC`'s tags `0x1A` or `0x70` to `0x72` keep it (`+0x200` bit `0x200`, with
    /// `0x100` for `0x1A`, `0x482510`), which the lens takes for talkable (`0x54FBC0`, #3107).
    pub kept: bool,
    /// Whether it is a trader: a smith, a merchant or a wizard (`+0x200` bits `0x1000`, `0x2000`,
    /// `0x4000`, `0x4000000`, `CreateNPC`'s tags `0x23`, `0x24`, `0x25`, `0x64`), which the
    /// townsfolk visit, which does not part and which a meeting does not stop.
    pub trader: bool,
    /// Its level (`+0x3FE`, `fight::level`).
    pub level: u32,
    /// A peaceful creature awake, which takes its behaviour at every tick while it stands.
    pub active: bool,
    /// Whether it holds a ranged weapon in a hand (item category 5, weapon kinds 7, 12, 13 and 14,
    /// `0x427ED0`), with which it fights at range (the AI's state 8, `0x4DBFC0`).
    pub ranged: bool,
    /// Whether it holds something of a class other than 0 (`0x546F80(0)`), which its size takes
    /// for some types ([`size`]).
    pub armed: bool,
    /// Whether its type is big (`Creature.pak` flags bit `0x02`, `0x426CB0`), which a kick knocks
    /// back less often (`arts::knockback_chance`).
    pub big: bool,
    /// Whether its type flies (`Creature.pak` flags bit `0x01`, `0x426CF0`, [`crate::ways::FLIES`]),
    /// whether it flies now (`+0x1F4` bit `0x200000`), and its speed aloft, by its pace
    /// ([`FLIES_AT`]).
    pub flies: bool,
    pub flying: bool,
    pub fly: f32,
    /// Whether it comes down from aloft, its flying taken in melee ([`Mind::pursue`]), rather
    /// than set on the ground at once as its death sets it (#2577).
    pub descends: bool,
    /// Whether its sides are turned over (`+0x1F4` bit `0x40000`, which the effect 14 sets, the
    /// Seraphim's conversion's): every answer of hostility between it and another, the hero
    /// among them, is the other way about (`0x423580` at `0x4238C6`).
    pub turned: bool,
    /// Whether the friendship of its side with the heroes' is broken: a soldier's ([`SOLDIERS`])
    /// while a hero bears a horse's theft's effect 19 (`0x582D50` at `0x584616` sets the
    /// relation of the sides 7 and 1 to 0, keeping the one before, which its end `0x586D80`
    /// puts back; #2320).
    pub provoked: bool,
    /// Whether it is an animal (the class 6) that the hero's items' bonus 864 makes its foe
    /// (`+0x200` bit `0x10000000`, `0x423580` at `0x42370C` and `0x423794`; docs/re/fight.md,
    /// "The animals' foe", #3395): none of the hero's followers nor one of a master.
    pub foe_of_bearer: bool,
    /// What a townsperson does (`+0x261`, [`activity`]), whose icon its draw shows while Alt is
    /// held ([`activity_icon`]); written as it takes up a doing, kept until the next.
    pub activity: u16,
    /// The fidgets' slots its model has (`+0xF8`): bit `i` the slot `180 + i`, `*_FUN_IDLE_*`
    /// ([`FUN_SLOTS`]), which the idle action's fidget tries.
    pub fun: u16,
    /// Whether its type is a woman's: its `items.pak` name holds `_FEM` as written
    /// (`0x43CED0`, `strstr`), which a meeting's slap takes ([`Self::slaps`]).
    pub woman: bool,
    /// Whether it fights (the AI's state 4, `0x4E0300`, or 8), the hero or a creature, and whether
    /// it has fled in this fight (`+0x1F4` bit `0x200`).
    fighting: bool,
    fled: bool,
    /// Whether it waits in its queue on a `Wait` of the conditions `0x58` to `0x5C` (`+0x200` bit
    /// `0x10`, #3253): it takes no event `0x100` and does not part ([`Self::waits`]).
    deaf: bool,
    /// A caster's (`crate::casts`, #1852): the second of the real clock from which it may cast
    /// again (`+0x24D`), the decisions it stands facing its target (`+0x129`), its decisions on
    /// its casting path (`+0x12A`), whether it was ordered a cast in this fight (`+0x12B` 2) and
    /// whether it walks into its band (the melee's sub-state 1 in the special mode).
    cast_deadline: f64,
    stands: u8,
    band_moves: u8,
    cast_ordered: bool,
    banding: bool,
    /// In melee: whether it walks to its place about the hero for this tick (the sub-state 5),
    /// and then at a run.
    placing: Option<bool>,
    /// In melee: whether it stepped back from the hero, the sub-state 2 that a step back leaves
    /// it in (`0x4E210A`): steered by the hero alone while it moves, and striking where it stands
    /// once it stops.
    stepped: bool,
    /// Whether it goes for a door in its way (the AI's state 1 with the door its target,
    /// `0x4D4800`).
    to_door: bool,
    /// At range: whether it decides (the sub-state 0) rather than moves to its band (1), whether
    /// that decision follows a shot, which ends in the AI's state 0 (`0x4DBFC0`), and how many
    /// times it has backed off since it last decided (`+0x12B`).
    deciding: bool,
    shot: bool,
    backs: u8,
    /// Riding a horse (out of the world with a mount, `+0x14` bit 2 and `+0x1EC`), and
    /// whether its id is odd, by which the original's horse bends its rider's come-on about the
    /// hero within 600 one way or the other (`0x4F4A85`), a bend that the game's rider, shooting
    /// nearer than 800 from its horse's place, never reaches (docs/re/fight.md, "A rider at
    /// range", #2288, #4310); none on foot.
    pub rides: Option<bool>,
    /// Its charge's step, a riding black rider's (#2288) or the hornet hunter's (#2562).
    charge: Charge,
    /// A swooping flyer's step in melee ([`Swoop`], #3589).
    swoop: Swoop,
    /// The type 56's dash at its target, the melee's sub-state 13 (#4133), which a save keeps
    /// not: a load takes its fight up anew.
    #[serde(skip)]
    dashing: bool,
    /// Whether it stands off from its target, a player's hero held by a knock-back, until the hold
    /// ends (#4147), which a save keeps not.
    #[serde(skip)]
    stands_off: bool,
    /// At range: whether it moves at a run (`+0x1F8`), the chain of its shots (`+0x210`), and
    /// whether a call to fight reached it in mid-shot since its last update.
    runs_at_range: bool,
    shots: Chain,
    called: bool,
    /// Whether it went to melee from its bow and takes one again (`+0x2B8` bit `0x10`, which only
    /// the switch to melee sets, `0x4D4D85`, and the bow-taking clears, `0x4D4A80`).
    takes_bow: bool,
    /// Whether its flags are its first update's ([`Self::new`]), which [`Self::hold`] takes
    /// back.
    first: bool,
    awake: bool,
    clock: f32,
    period: f32,
    /// Knocked back and held (`+0x200` bit `0x40000`): it thinks nothing until its timer fires
    /// with its slide over ([`Self::knocked`]).
    held: bool,
    /// The ticks it still stands before its fight's decision acts, after it went into its fight
    /// ([`Self::enters`]), after a strike that does not chain ([`Self::ends_strike`]) and after
    /// it put its bow away ([`Self::goes_to_melee`]), which [`Self::takes_up`] counts and a save
    /// keeps not.
    #[serde(skip)]
    taking_up: u8,
    /// Its sides turned over, it found none of the hero's hostiles at its last thought, and so
    /// waits for one in the AI's state 2, whose behaviour sends it at one in the tick it finds
    /// it (`0x544303`, `0x4EFE3F`), which a save keeps not.
    #[serde(skip)]
    waits_turned: bool,
}

impl Mind {
    /// Its clock of the real time moved by `by` seconds: a caster's deadline (`+0x24D`), kept by
    /// a save as the seconds from the save's time and put on the load's, where the original's
    /// load takes it back raw, so that it has passed after a load (docs/re/saves.md, "What a
    /// load gives back of the doings").
    pub fn rebase(&mut self, by: f64) {
        self.cast_deadline += by;
    }

    /// Its size, of which and another's the reach of two creatures is the mean ([`size`]).
    pub fn size(&self) -> u32 {
        size(self.creature, self.armed)
    }

    /// The mind of a creature made at `home` with the flags word `flags`, by an `Enter` function
    /// or not, by `CreateNPC` (`created`) or a fill: `CreateNPC` wakes its creatures of the flags'
    /// bit 0 as it makes them (`sdk_WAKE`) and gives them a timer of 2.5 s.
    pub fn new(
        home: Spot,
        flags: u32,
        (enter, created): (bool, bool),
        group: Option<u32>,
        [speed, run]: [f32; 2],
        (creature, class): (u32, u8),
    ) -> Self {
        // `CreateNPC` wakes the creatures of its flags' bit 0 and gives them the shorter period
        // (`0x483A03`, `0x48396E`).
        let woken = flags & 0x1 != 0 && created;
        let side = if flags & 0x1 != 0 {
            made_side(class, creature, true)
        } else {
            class
        };
        // A creature of an `Enter` function still without flags takes them at its first update
        // (`0x5375C0`, `0x542B20`): the animals of class 6 the loose farm animals', the jugglers
        // theirs, the others the townsfolk's, unless `CreateNPC` holds it ([`Self::hold`]). A
        // fill's critter is never without: its constructor's bit.
        let first = enter && flags == 0;
        let flags = match (enter, flags, class) {
            (true, 0, 6) => FARM_LOOSE,
            (true, 0, _) if JUGGLERS.contains(&creature) => JUGGLER,
            (true, 0, _) => TOWNSFOLK,
            _ => flags,
        };
        Self {
            home,
            flags,
            enter,
            group,
            speed,
            run,
            creature,
            class,
            phase: None,
            side,
            dialogue: false,
            kept: false,
            trader: false,
            level: 1,
            active: false,
            ranged: false,
            armed: false,
            big: false,
            flies: false,
            // The hornets fly from their making (`0x52E2DC`, [`crate::ways::constructed`]).
            flying: flags & crate::ways::FLYING != 0,
            fly: 0.0,
            descends: false,
            turned: false,
            provoked: false,
            foe_of_bearer: false,
            activity: activity::NONE,
            fun: 0,
            woman: false,
            fighting: false,
            deaf: false,
            fled: false,
            cast_deadline: 0.0,
            stands: 0,
            band_moves: 0,
            cast_ordered: false,
            banding: false,
            placing: None,
            stepped: false,
            to_door: false,
            deciding: true,
            shot: false,
            backs: 0,
            rides: None,
            charge: Charge::None,
            swoop: Swoop::Pass,
            dashing: false,
            stands_off: false,
            runs_at_range: false,
            shots: Chain::default(),
            called: false,
            takes_bow: false,
            first,
            awake: woken,
            clock: 0.0,
            period: if woken { PERIOD_HOSTILE } else { PERIOD },
            held: false,
            taking_up: 0,
            waits_turned: false,
        }
    }

    /// Gives it its dialogue and whether it is a trader, and whether `CreateNPC`'s tags `0x1A`,
    /// `0x70`, `0x71` or `0x72` keep it (`+0x200` bit `0x200`, `0x482510`): the first update
    /// passes over a creature with a dialogue (`+0x245`) or with any of the `+0x200` bits
    /// `0x40077C0`, the traders' and that bit among them (`0x542B20`), so that it keeps no flags
    /// and stands (#482).
    pub fn hold(&mut self, dialogue: bool, trader: bool, kept: bool) {
        self.dialogue = dialogue;
        self.trader = trader;
        self.kept = kept;
        if self.first && (dialogue || trader || kept) {
            self.flags = 0;
            self.first = false;
        }
    }

    /// Whether it is hostile to the hero, by its side and its type (`0x548F60`,
    /// [`hostile_to_heroes`]) or while its side's friendship is broken ([`Self::provoked`]) or
    /// the hero's items make it a foe ([`Self::foe_of_bearer`]), not
    /// by its flags, the other way about while its sides are turned over ([`Self::turned`]).
    pub fn hostile(&self) -> bool {
        (hostile_to_heroes(self.side, self.creature) || self.provoked || self.foe_of_bearer)
            != self.turned
    }

    /// Makes it the animal of a creature of the side `side` that the Wood Elf's changeling
    /// changed (the effect 20's adder, `0x5848A8`; docs/re/arts.md, "The changed creature"): its
    /// flags word the loose farm animals' [`FARM_LOOSE`], whatever it held, and its side the
    /// creature's, all else kept. So it stays hostile by its side, and the hero's look and its
    /// timer wake it to no fight without the flags' bit 0: an idle one stands or strolls.
    pub fn changed(&mut self, side: u8) {
        self.flags = FARM_LOOSE;
        self.side = side;
    }

    /// Whether it is awake (`sdk_WAKE`): a dormant creature does not look for the hero.
    pub fn awake(&self) -> bool {
        self.awake
    }

    /// Whether it fights (the AI's state 4 or 8), the hero or a creature.
    pub fn fighting(&self) -> bool {
        self.fighting
    }

    /// Whether it is hostile to `other` by their sides and types (`0x549000`, [`hostile`]).
    pub fn hostile_to(&self, other: &Self) -> bool {
        hostile(self.side, self.creature, other.side, other.creature)
    }

    /// It waits in its queue on a `Wait` of the conditions `0x58` to `0x5C`, `deaf`, or no more
    /// (`0x59CAA5`, docs/re/netscript.md, "`Wait`"): under `+0x200` bit `0x10` a creature takes no
    /// event `0x100` (`0x52FA63`), the guards' and the alarms' call to fight, and does not part,
    /// and the wait stops it at each tick it is not idle (`0x54E6D0(1, 0)`), so that it leaves a
    /// fight it was in (#3253).
    pub fn waits(&mut self, deaf: bool) {
        self.deaf = deaf;
        if deaf && self.fighting {
            self.leaves_fight();
        }
    }

    /// Whether it waits deaf to its foes ([`Self::waits`]).
    pub fn deaf(&self) -> bool {
        self.deaf
    }

    /// Whether a guard awake attacks the nearest creature hostile to it, standing at `foe`
    /// (`0x4EF150`, `0x4EEE40`): within 500 of it, it sends itself the event `0x100` with the
    /// creature, which takes the AI's state 4 with it for its target (`0x52FA63`), unless it fights
    /// already; the state 8 with a ranged weapon, in which it fights at range ([`Self::at_range`],
    /// #670). Its behaviour waits while it fights.
    pub fn guards(&mut self, here: Spot, foe: Spot) -> bool {
        if !self.active
            || !self.is_guard()
            || self.fighting
            || self.deaf
            || (foe - here).length() >= GUARD_ATTACKS
        {
            return false;
        }
        self.fighting = true;
        self.deciding = true;
        self.active = false;
        true
    }

    /// Whether, struck, it runs off from its target ([`runs_off`]) rather than turning on its
    /// attacker (the event 5's tail, `0x535A72`–`0x535AAD` and `0x535DDA`–`0x535DE8`): neither
    /// hostile to the local hero nor her follower (`follows_hero`), with no horse of its own
    /// ([`Self::rides`], the link `+0x570`), at every blow, a hit or a miss, whatever it does; and
    /// fighting a living target (`fights_living`), for the melee state stops at once, before it
    /// takes a step, a horse (`horse`), a creature of the animals' side ([`ANIMALS`],
    /// `0x4E043D`) and one with no living target (`0x4E0300` at `0x4E4C6D`), so that those stand
    /// (docs/re/ai.md, "Foes among the creatures", "What the order comes to", #3591).
    pub fn runs_off_struck(&self, follows_hero: bool, horse: bool, fights_living: bool) -> bool {
        !self.hostile()
            && !follows_hero
            && self.rides.is_none()
            && !horse
            && self.side != ANIMALS
            && self.fighting
            && fights_living
    }

    /// Ordered off from its target, struck ([`Self::runs_off_struck`]): its fight's flight, the
    /// AI's state 4 in its sub-state 3, its target kept and its place about it and its step back
    /// forgotten, so that its run goes on until it ends and its fight then takes it back to its
    /// target ([`Self::pursue`]). So is one pushed by a creature of the heroes' class (#4156),
    /// whose order to walk (the AI's state 2) its idle state follows by taking its target again.
    pub fn ordered_off(&mut self) {
        self.placing = None;
        self.stepped = false;
    }

    /// Struck by an attacker hostile to it, a creature hostile to the local hero or that hero's
    /// follower turns on it (the event 5's handler's tail, `0x535A72`–`0x535C45`; docs/re/ai.md,
    /// "Foes among the creatures", #3470): it takes the flags' bit 0, and, neither held
    /// (`0x535B5C`) nor in a throw's flight (`flying`, `+0x14` bit `0x100000`, `0x535B4F`;
    /// docs/re/ai.md, "A held creature", #3622), neither `busy` (a script's order queued, a cast,
    /// its weapon arts' action, a door's way) nor playing its own strike or shot (`striking`,
    /// which only an attacker of a mark of the bit `0x80` breaks), it takes the AI's state 4, or 8
    /// with a ranged weapon, deciding, its attacker its target, as it does in that state already;
    /// the hit leaves its hold as it is. Whether it takes its attacker.
    pub fn turns_on(&mut self, busy: bool, striking: bool, flying: bool) -> bool {
        self.flags |= 0x1;
        if self.held || flying || busy || striking {
            return false;
        }
        self.fighting = true;
        self.deciding = true;
        self.active = false;
        true
    }

    /// A follower sent at a foe by the event `0x100` (`0x52FA63`): it takes the AI's state 4, or 8
    /// with a ranged weapon, as any creature does, unless it fights already; whether it does.
    pub fn sent_at(&mut self) -> bool {
        if self.fighting || self.deaf {
            return false;
        }
        self.fighting = true;
        self.deciding = true;
        self.active = false;
        true
    }

    /// Whether it follows a master ([`FOLLOWS`]).
    pub fn follows(&self) -> bool {
        self.flags & FOLLOWS != 0
    }

    /// The foe a follower standing at its master's side takes while the master at `master` fights
    /// `target` (`0x4F4044` to `0x4F4248`): the second nearest of the hero's hostiles, `second`,
    /// where it stands within 350 of the master, else the master's target; none while the master
    /// fights none, nor for a follower of the heroes' class 1 (`0x426650`).
    pub fn helps<T: Copy>(
        &self,
        master: Spot,
        target: Option<T>,
        second: Option<(T, Spot)>,
    ) -> Option<T> {
        if self.class == HEROES {
            return None;
        }
        target?;
        match second {
            Some((foe, at)) if (at - master).length() < HELPS_WITHIN => Some(foe),
            _ => target,
        }
    }

    /// Its foe, a creature, is dead or gone: it leaves the fight, and decides again once its timer
    /// or the hero's look wakes it (**hypothesis**: as it gives up, the AI's state 0).
    pub fn loses_foe(&mut self) {
        self.leaves_fight();
    }

    /// The foe an idle hostile creature at `here` takes instead of the hero at `hero`
    /// (`0x54338B`): in one tick of three it looks among the creatures of its sector that fight,
    /// of another side and hostile to it, alive (`foes`, which the caller finds), and takes each
    /// within 800 of it and no farther than the hero in two cases of three, the last it takes
    /// counting; one with a ranged weapon too, which fights it at range (#670). Its index in
    /// `foes`, or `None` for the hero.
    fn picks_foe(
        &self,
        here: Spot,
        hero: Spot,
        foes: &[Foe],
        rng: &mut impl Dice,
    ) -> Option<usize> {
        if foes.is_empty() || rng.below(LOOKS_FOR_FOES) != 2 {
            return None;
        }
        let to_hero = (hero - here).length();
        let mut picked = None;
        for (index, foe) in foes.iter().enumerate() {
            let d = (foe.at - here).length();
            if d < ATTACKS_WITHIN && d <= to_hero && rng.below(TAKES_FOE) != 0 {
                picked = Some(index);
            }
        }
        picked
    }

    /// As its strike in melee ends, whether the next one chains (`0x4E4CF0`, the attack action's
    /// sub-state 2, #466): one of class 1 never chains (`0x426650`), one of a marked type
    /// ([`marked`]) chains on a `roll` of 0 of `0..4`, any other always. One that does not chain
    /// and fights takes the sub-state 6 in that tick, decides at its next and strikes, comes on or
    /// steps back at the one after (`0x4E81EB`–`0x4E81FA`, `0x4E09D7`; docs/re/fight.md, "The
    /// decision's tick", #4308): it stands through [`Self::takes_up`] for the two ticks, the
    /// strike's end coming before this tick's. Whether it chains.
    pub fn ends_strike(&mut self, roll: u32) -> bool {
        self.shots.reset();
        let chains = self.class != 1 && (!marked(self.creature) || roll == 0);
        if !chains && self.fighting {
            self.taking_up = DECIDES_IN;
        }
        chains
    }

    /// At its update: it hears a call to fight again ([`Self::called_mid_shot`]).
    pub fn begins_update(&mut self) {
        self.called = false;
    }

    /// A call to fight of its group `group` that carries a foe (the event `0x100` of its group's
    /// alarm, `0x46AE70`, `0x52FA63`) reaching it while its shot plays, which sends it to the AI's
    /// state 8's decision (`0x4DC503`–`0x4DC577`; docs/re/fight.md, "The shots' chain"): its
    /// shots' chain 0.1 faster while below 1.7, at most once until its next update; whether it
    /// took the call, whose foe its playing shot then aims at.
    pub fn called_mid_shot(&mut self, group: u32) -> bool {
        if self.group != Some(group) || self.called {
            return false;
        }
        self.called = true;
        self.shots.raise();
        true
    }

    /// Its shots' chain (`+0x210`).
    pub fn chain(&self) -> f32 {
        self.shots.factor
    }

    /// Whether it is a guard by its behaviour (`0x4000`).
    pub fn is_guard(&self) -> bool {
        self.flags & GUARD != 0
    }

    /// Whether it is a farm or a wild animal by its behaviour.
    pub fn is_animal(&self) -> bool {
        self.flags & (WILD | WILD_TOO | FARM | FARM_LOOSE) != 0
    }

    /// Whether it is a townsperson by its behaviour.
    pub fn is_townsperson(&self) -> bool {
        self.flags & TOWNSFOLKS != 0
    }

    /// Whether it is a child, by its type.
    pub fn is_child(&self) -> bool {
        CHILDREN.contains(&self.creature)
    }

    /// Whether its type may take a torch by night (`0x4EFA50`, `0x4F0FA8`): none of the type 71,
    /// of the types 512 to 600 or of the class 6 (`0x426A30`), nor of the category `0x20`, the
    /// waters' crab and fish 163 to 166 (`0x434070`, which spares the weapons' types too).
    fn takes_torches(&self) -> bool {
        self.creature != 71
            && !(512..=600).contains(&self.creature)
            && !(163..=166).contains(&self.creature)
            && self.class != 6
    }

    /// What a guard does with its left hand at a tick of its behaviour, awake within 1,500 of the
    /// hero (`0x4EF150` at `0x4EFA50`), `odd` whether its id is odd, by `night` or not (22:20 to
    /// 03:20, `0x41BAB0`), its left hand holding the type `left` (slot 12): one of an even id
    /// never; by night one whose left hand is empty takes a torch ([`TORCH`]), and otherwise,
    /// the dusk and the dawn among it, one that holds a torch there puts it away.
    pub fn guard_torch(&self, odd: bool, night: bool, left: Option<u32>) -> Option<Torch> {
        match left {
            _ if !odd => None,
            None if night && self.takes_torches() => Some(Torch::Takes),
            Some(TORCH) if !night => Some(Torch::PutsAway),
            _ => None,
        }
    }

    /// What a townsperson does with its left hand as it decides, `outdoors` or not, by `night`
    /// or not, its left hand holding the type `left`: on the evening's way outdoors
    /// (`evening_outdoors`) by night it takes a torch into its empty left hand ([`TORCH`],
    /// `0x4F0FA8`); on the evening's way indoors and on the day's way it puts away whatever its
    /// left hand holds, unless it stands outdoors by night (`0x4F1898`, `0x4F1ACF`).
    pub fn townsperson_torch(
        &self,
        evening_outdoors: bool,
        (outdoors, night): (bool, bool),
        left: Option<u32>,
    ) -> Option<Torch> {
        match left {
            None if evening_outdoors && night && self.takes_torches() => Some(Torch::Takes),
            Some(_) if !evening_outdoors && !(outdoors && night) => Some(Torch::PutsAway),
            _ => None,
        }
    }

    /// How far from the hero it goes dormant again while it stands awake by its behaviour: a
    /// townsperson farther than 600 times the camera's `zoom`, any other farther than 1,500.
    pub fn range(&self, zoom: f32) -> f32 {
        if self.is_townsperson() {
            TOWNSFOLK_RANGE * zoom
        } else {
            BEHAVES_WITHIN
        }
    }

    /// Runs its timer `dt` seconds on (the creatures' update, `0x53947B`–`0x53954A`): a creature
    /// of the timed flags or held counts it, and its firing wakes it, the jitter taken off what
    /// the timer kept (`0x5375C0`, #617), and lets a held creature go where it slides no more.
    /// Before it counts, a count set back below [`COUNT_LEAST`] is put to 0 and a period above
    /// [`PERIOD_MOST`] to [`PERIOD`], so that no hold lasts longer than [`PERIOD_MOST`] and a
    /// period; and it counts no time while the creature is in a throw's `flight`, though it tests
    /// its firing (`0x537F3D`–`0x537F8E`, #4115). The update runs it whatever its AI does:
    /// [`Self::think`] runs it first, and a creature that thinks not, a script's clip or queue
    /// running, still runs it (#3628).
    pub fn run_timer(&mut self, dt: f32, (sliding, flight): (bool, bool), rng: &mut impl Dice) {
        if self.flags & TIMED != 0 || self.held {
            if !flight {
                if self.clock < COUNT_LEAST {
                    self.clock = 0.0;
                }
                if self.period > PERIOD_MOST {
                    self.period = PERIOD;
                }
                self.clock += dt;
            }
            if fires(&mut self.clock, self.period) {
                let jitter = f32::from(u16::try_from(rng.below(31)).unwrap_or(15)) * 0.1;
                self.clock -= jitter - JITTER;
                self.awake = true;
                if !sliding {
                    self.held = false;
                }
            }
        }
    }

    /// Its own timer, the hero's look and its thought this tick, by what it `senses`
    /// (`0x5375C0`, `0x542B20`): the timer of a hostile creature or a townsperson wakes it
    /// every 5 s (2.5 s for one that `CreateNPC` woke), jittered by ±1.5 s; the hero's look
    /// wakes a creature not hostile within 1,875 and a hostile one of bit 0 within 800 (400
    /// while the hero moves), and gives the idle action to the other hostile ones in range.
    /// Awake, it goes dormant again farther than 1,500 or 1,000 from the hero along the grid's
    /// axes; a hostile creature not fighting walks home in one case of six from farther than
    /// 200, else takes for its target the hero or, in one tick of three, a creature that fights
    /// near it ([`Self::picks_foe`], `Senses::foes`, [`Thought::foe`]), and comes at it from
    /// within 800 when it takes it on or has it within its reach and a straight line of walkable
    /// cells leads to it (`clear`, asked with the target's point), raising its group's alarm in
    /// one case of two (`0x46AE70`); without that line one that goes for doors
    /// ([`Self::seeks_doors`]) goes for the door in its way that `door` finds (`0x5442E8`,
    /// `0x4D4800`), and otherwise in one case of three it takes the idle action; a peaceful
    /// creature of a behaviour takes it while it stands. While it goes for a door it thinks
    /// nothing.
    pub fn think(
        &mut self,
        senses: &Senses,
        clear: impl FnOnce(Spot) -> bool,
        door: impl FnOnce() -> bool,
        rng: &mut impl Dice,
    ) -> Thought {
        if self.to_door {
            return Thought::default();
        }
        let Senses {
            dt,
            seen,
            here,
            hero,
            hero_moves,
            takes_on,
            walking,
            sliding,
            flight,
            foes,
            hero_size,
            listed,
            own,
        } = *senses;
        let mut thought = Thought::default();
        self.run_timer(dt, (sliding, flight), rng);
        if !self.turned {
            self.waits_turned = false;
        }
        // Held, it thinks nothing (`0x542B20`); nor a hostile one on guard (the AI's state 2,
        // which the look, the idle action and its group's alarm, all of the state 0, do not
        // reach; #3073).
        if self.held || self.on_guard() {
            return thought;
        }
        let distance = (here - hero).length();
        let wakes = if hero_moves { WAKES_MOVING } else { WAKES };
        let mut idle = false;
        if seen && distance < RANGE {
            if !self.hostile() || (self.flags & 0x1 != 0 && distance < wakes) {
                self.awake = true;
            } else {
                idle = true;
            }
        }
        if self.awake {
            self.awake = false;
            let away = (here - hero).abs();
            if away.x > FAR_X || away.y > FAR_Y {
                self.clock = -JITTER;
            } else if self.hostile()
                && !self.fighting
                && (self.flags & 0x1 != 0 || self.flags & BEHAVIOURS == 0)
            {
                let from_home = (here - self.home).abs();
                if rng.below(6) == 0 && (from_home.x > AWAY || from_home.y > AWAY) {
                    if !walking {
                        thought.home = Some(self.home);
                    }
                } else {
                    // Its target: the hero, or a creature that fights near it (`0x54338B`); else
                    // the Underworld's foe of its pair among the hero's hostiles (`0x543631`,
                    // #2905), its index after the fighters'.
                    let foe = self.picks_foe(here, hero, foes, rng);
                    let pairs: Vec<Listed> = listed.iter().map(|&(_, seen)| seen).collect();
                    let foe =
                        underworld_foe((self.creature, self.class), &pairs, own, || rng.below(2))
                            .map(|index| foes.len() + index)
                            .or(foe);
                    let picked = foe.and_then(|index| {
                        foes.get(index).or_else(|| {
                            let index = index.checked_sub(foes.len())?;
                            listed.get(index).map(|(foe, _)| foe)
                        })
                    });
                    let (target, takes_on, size) = match picked {
                        Some(foe) => (foe.at, foe.takes_on, foe.size),
                        None => (hero, takes_on, hero_size),
                    };
                    // Its target worth experience to it, or within its reach, within 800, a
                    // straight line of walkable cells to it: it comes at it (`0x542B20`).
                    let distance = (here - target).length();
                    let takes_on = takes_on || distance <= reach_f32(self.size(), size);
                    if takes_on && distance < ATTACKS_WITHIN && clear(target) {
                        self.fighting = true;
                        self.deciding = true;
                        self.enters(Entry::Own, true);
                        thought.attacks = true;
                        thought.foe = foe;
                        // In a group, in one case of two, it raises the alarm (`0x46AE70`).
                        thought.alarm = self.group.is_some() && rng.below(2) == 0;
                    } else if takes_on && distance < ATTACKS_WITHIN && self.seeks_doors() && door()
                    {
                        // No straight line: the door in its way (`0x5442E8`).
                        self.to_door = true;
                        thought.door = true;
                    } else if rng.below(3) == 0 {
                        // Dormant again, by chance stepping about.
                        idle = true;
                    }
                }
            } else if self.turned && !self.fighting {
                // Its sides turned over (the effect 14), the hero no foe of its: its behaviour of
                // `0x40000` takes the nearest of the hero's hostiles within 1,000 and fights it,
                // its index after the fighters' (`0x4EF150` at `0x4EFE3F`, #3976).
                // Its idle state gives it the AI's state 2 (`0x544303`), whose behaviour sends it at
                // its foe at the next tick, or at the tick it finds one where it waited for one.
                if let Some(index) = turned_foe(listed) {
                    self.fighting = true;
                    self.deciding = true;
                    let entry = if self.waits_turned {
                        Entry::Own
                    } else {
                        Entry::Turned
                    };
                    self.waits_turned = false;
                    self.enters(entry, true);
                    thought.attacks = true;
                    thought.foe = Some(foes.len() + index);
                } else {
                    self.waits_turned = true;
                }
            } else if self.flags & BEHAVIOURS != 0 && !self.fighting {
                // A guard that fights takes its behaviour again once its fight is over.
                self.active = true;
            }
        }
        if idle && !walking && !self.fighting && !self.to_door {
            match idle_action(self, here, hero, rng) {
                // A hostile one of the guards' mode takes its behaviour instead, its home moved
                // to the step (#3073).
                Some(Idle::Step(step)) if self.guards_instead() => self.home = step,
                Some(Idle::Step(step)) => {
                    thought.step = Some(step);
                    if self.enter {
                        self.home = step;
                    }
                }
                Some(Idle::Fidget(fidget)) => thought.fidget = Some(fidget),
                None => {}
            }
        }
        thought
    }

    /// Gone into its fight by `entry`: it stands through [`Self::takes_up`] for the ticks before
    /// its fight's first walk, strike or shot ([`entry_ticks`]), counted from this tick's
    /// [`Self::takes_up`] where it is still to come (`before`), else from the next tick's.
    pub fn enters(&mut self, entry: Entry, before: bool) {
        let ticks = entry_ticks(entry, self.ranged);
        self.taking_up = if before {
            ticks
        } else {
            ticks.saturating_sub(1)
        };
    }

    /// What it does at this tick after it went into its fight ([`Self::enters`]), which it
    /// counts: a way into a fight sets the fight's state, its sub-state 0 and its target alone and
    /// orders nothing, so that the melee decides at its next update and walks or strikes at the one
    /// after (`0x4E0300`), its decision stopping a walk that went on meanwhile, and the fight at
    /// range shoots at its next (`0x4DBFC0`; docs/re/ai.md, "The two steps after its end", "The
    /// ticks before a fight acts", #4289, #4300). So after a strike in melee that does not chain
    /// ([`Self::ends_strike`]) and after a switch from its bow ([`Self::goes_to_melee`]), whose
    /// melee decides at its next update too (#4308).
    pub fn takes_up(&mut self) -> TakeUp {
        let Some(left) = self.taking_up.checked_sub(1) else {
            return TakeUp::Acts;
        };
        self.taking_up = left;
        if left == 0 && !self.ranged {
            TakeUp::Decides
        } else {
            TakeUp::Waits
        }
    }

    /// The step of a group's member, the stepper among them, whose fellow of an `Enter` function
    /// stepped by `step` (`0x54F2AE` to `0x54F725`): the same step from `here`, within 50 more
    /// along each axis, and its home within 50 more of that, a walking member sent anew.
    pub fn fellow_steps(&mut self, here: Spot, step: Spot, rng: &mut impl Dice) -> Spot {
        let target = about(here + step, FELLOW, rng);
        self.home = about(target, FELLOW, rng);
        target
    }

    /// The alarm of the group `group` (`0x46AE70`): it sends the group's hostile members at the
    /// hero; whether it sends this one, which leaves any other as it is.
    pub fn hears_alarm(&mut self, group: u32) -> bool {
        if self.group == Some(group)
            && self.hostile()
            && !self.fighting
            && !self.to_door
            && !self.deaf
        {
            self.fighting = true;
            self.deciding = true;
            true
        } else {
            false
        }
    }

    /// Whether a hostile creature of the guards' mode `0x4000` (a fill's run that a `ReplaceSpawn`
    /// of `0x46` changed, `0x4001`) takes its guards' behaviour in place of the walk of an idle
    /// step, its own or its group fellow's, which takes it: an order to walk sets its AI's state 2
    /// (`0x52F142`), whose behaviour runs for the mode whatever its bit 0 (`0x4EE030` at
    /// `0x4EE1A4`; docs/re/ai.md, "The guards' mode on a hostile creature", #3073).
    pub fn guards_instead(&mut self) -> bool {
        if self.hostile() && self.is_guard() && !self.fighting {
            self.active = true;
            true
        } else {
            false
        }
    }

    /// Whether it is a hostile creature on guard, its guards' behaviour running in the AI's state
    /// 2 ([`Self::guards_instead`]) until a walk of its behaviour, back to its post or a stroll,
    /// takes it back to the state 0, a foe within 500 takes it into its fight, or the hero beyond
    /// 1,500 leaves it dormant.
    pub fn on_guard(&self) -> bool {
        self.active && self.hostile()
    }

    /// Whether it is idle for its group's alarm: in the AI's state 0, neither fighting, going for
    /// a door nor taking its behaviour (`0x46AE70` takes the members of the AI's state 0).
    pub fn idle(&self) -> bool {
        !self.fighting && !self.to_door && !self.active
    }

    /// The alarm of its group `group` raised by a member that was struck and fights a creature
    /// (`0x46AE70`, the event `0x100` with the member's target, `0x52FA63`): an idle member takes
    /// that creature for its foe, whatever its side; whether it does. One with a ranged weapon
    /// fights it at range (#670).
    pub fn joins(&mut self, group: u32) -> bool {
        if self.group != Some(group) || !self.idle() || self.deaf {
            return false;
        }
        self.fighting = true;
        self.deciding = true;
        true
    }

    /// The alarm of its group `group` raised by a member that was struck and fights no one, alive
    /// (`0x46AE70`, `sdk_WAKE`): an idle member wakes, and decides at its next tick; whether it
    /// does.
    pub fn wakes(&mut self, group: u32) -> bool {
        if self.group != Some(group) || !self.idle() {
            return false;
        }
        self.awake = true;
        true
    }

    /// Whether it goes for a door in its way (`0x4D4800`): not of the classes 2, 5 and 6
    /// (`Creature.pak +0x04`; by their models the beasts, the undead and the animals), but one of
    /// class 5 whose mark (`+0x25F`) is set ([`marked`], the mark its maker gives by its type,
    /// `0x43C540`): the magic skeletons, the mummies, the zombie 34, the undead goblins' magician
    /// and the black rider (#1369).
    pub fn seeks_doors(&self) -> bool {
        match self.class {
            2 | 6 => false,
            5 => marked(self.creature),
            _ => true,
        }
    }

    /// Whether it goes for a door in its way (the AI's state 1).
    pub fn to_door(&self) -> bool {
        self.to_door
    }

    /// Standing by the door it went for, which it opened or could not, it takes the AI's state 0
    /// again (`0x53A170`), whose choice looks for the hero anew (`0x542B20`), at once
    /// (**hypothesis**: the sub-state that the state 0 takes then is not read).
    pub fn left_door(&mut self) {
        self.to_door = false;
        self.awake = true;
    }

    /// Knocked back by a kick or the whirling blow (`0x531AF7`, the event of kind 3 in the
    /// creature's events' handler): it leaves its fight and stands (`0x54E6D0`: the AI's state 0,
    /// the action 0), and is held (`+0x200` bit `0x40000`), its timer set to fire in [`HELD`]
    /// seconds, or in `held` where that is longer (the roar's, `0x4FF0B0` at `0x4FFDCA`); held,
    /// it thinks nothing (`0x542B20`), and the first firing of its timer that finds its slide
    /// over lets it go and wakes it (`0x5375C0`).
    pub fn knocked(&mut self, held: f32) {
        self.held_for(HELD.max(held));
    }

    /// Knocked back by the Dwarf's cannon 1087, which clears the event's hold at once (`+0x200`
    /// bit `0x40000`, `+0x204` 0, `0x51798E`; docs/re/arts.md, "The Dwarf's", #3430): it leaves
    /// its fight and stands as a knocked creature does, but is not held, and thinks again as its
    /// slide ends.
    pub fn knocked_unheld(&mut self) {
        self.leaves_fight();
        self.to_door = false;
    }

    /// Held by the Gladiator's bare-handed `Attacke` (the slot 210, `0x502711`–`0x502772`;
    /// docs/re/arts.md, "The arts' clips", #3429): the knock-back's hold (`+0x200` bit
    /// `0x40000`), its timer set to fire no sooner than `seconds` on, without ending what it
    /// does; so held, a creature that fights decides and strikes a foe within its band, but takes
    /// no step until its timer fires (docs/re/ai.md, "A held creature", #3622).
    pub fn held_at_least(&mut self, seconds: f32) {
        self.held = true;
        self.clock = self.clock.min(self.period - seconds);
    }

    /// Let go by the Gladiator's backbreaker 1010 where the roll keeps it held no more
    /// (`0x4FF0B0`; docs/re/arts.md, "The Gladiator's", #3621): held still, its timer comes back
    /// to fire within `seconds`, a hold due sooner kept, with no least time of a stun.
    pub fn let_go(&mut self, seconds: f32) {
        self.held = true;
        self.clock = self.clock.max(self.period - seconds);
    }

    /// Stunned where it stands by the Gladiator's jump (`0x4FF0B0` at `0x500973`): it leaves its
    /// fight and stands (`0x54E6D0`), and is held as a knocked creature is ([`Self::knocked`])
    /// for `seconds`, at least [`STUNNED`].
    pub fn stunned(&mut self, seconds: f32) {
        self.held_for(seconds.max(STUNNED));
    }

    /// The keep-back of a boss or a champion of a mark of [`casts::KEEPS_BACK`] that misses less
    /// than a twelfth of its most health, before any mark's special (`0x4D4EF6`–`0x4D51AC`,
    /// #2563): none where it does not keep back; the melee's decision (`Some(None)`) where it is
    /// the first of the hero's list, the list holds fewer than two or the hero attacks it, and
    /// else as it comes on, from beyond [`casts::KEEP_FAR`] or from within [`casts::KEEP_NEAR`]
    /// once ordered, for [`casts::KEEP_MOVES`] moves; else standing, in one case of three it walks
    /// to [`casts::KEEP_BACK`] from the hero at a random angle and stands; else in one case of six
    /// the melee decides; else it turns to the hero where the list holds more than three, and
    /// otherwise by a roll of 2 of 6, the melee deciding at the others. Each keep-back stands
    /// [`casts::KEEP_PAUSE`] decisions after.
    fn keeps_back(
        &mut self,
        sight: &Pursuit,
        cast: &CastSight,
        rng: &mut impl Dice,
    ) -> Option<Option<Pursues>> {
        let (current, most) = sight.health?;
        if !cast.elite
            || most.saturating_sub(current) >= most / casts::KEEP_SHARE
            || !casts::KEEPS_BACK.contains(&self.mark())
        {
            return None;
        }
        if cast.listed < 2 || cast.nearest || sight.targeted {
            return Some(None);
        }
        self.stands = casts::KEEP_PAUSE;
        self.band_moves = self.band_moves.saturating_add(1);
        let d = (sight.hero - sight.here).length();
        let comes_on = (d < casts::KEEP_NEAR && self.cast_ordered) || d > casts::KEEP_FAR;
        if comes_on && self.band_moves < casts::KEEP_MOVES {
            return Some(None);
        }
        if sight.walk.is_none() && rng.below(3) == 2 {
            self.stands = casts::KEEP_STANDS;
            let degrees = f32::from(u16::try_from(rng.below(360)).unwrap_or(0));
            let (sin, cos) = degrees.to_radians().sin_cos();
            let to = sight.hero + Spot::new(cos, sin) * casts::KEEP_BACK;
            return Some(Some(Pursues::Strolls(to, false)));
        }
        if rng.below(6) == 4 {
            return Some(None);
        }
        if cast.listed > 3 || rng.below(6) >= 4 {
            return Some(Some(Pursues::Faces));
        }
        Some(None)
    }

    /// The order of the art `art` at its target, after which it stands [`casts::ART_STANDS`]
    /// decisions (`+0x12B` 2, `+0x129` 10).
    fn ordered_art(&mut self, art: u16) -> Pursues {
        self.stands = casts::ART_STANDS;
        self.cast_ordered = true;
        Pursues::MakesArt { art }
    }

    /// Its mark (`+0x25F`): the one the specials gave it ([`Mind::phase`]), else its type's
    /// ([`casts::mark`]).
    pub fn mark(&self) -> u16 {
        self.phase.unwrap_or_else(|| casts::mark(self.creature))
    }

    /// Raised by the Vampiress's awakening 1034, its mark is cleared to its `0xF000` bits
    /// (`0x511088`), so that it makes none of its type's specials (`0x4D4E50`, docs/re/ai.md,
    /// "The creatures' spells"; docs/re/arts.md, "The Vampiress's", #3140).
    pub fn raised(&mut self) {
        self.phase = Some(self.mark() & 0xF000);
    }

    /// The Vampiress's distracting bat takes the mark `0x80` as her art 1036 makes it, the other
    /// bits but `0xF000` cleared (`(mark & 0xF080) | 0x80`, `0x5116A0`), so that it swoops
    /// ([`Self::swoops`], #3589).
    pub fn distracts(&mut self) {
        self.bat_marked(crate::arts::BAT_DISTRACTS);
    }

    /// The Vampiress's bat takes its art's mark's bit `bit` as her art makes it, the other bits but
    /// `0xF000` cleared: the original's `(mark & (0xF000 | bit)) | bit`, which is `(mark & 0xF000) |
    /// bit` (`0x511FB4`, `0x5116A0`, `0x51092F`; `crate::arts::bat_mark`, #4103).
    pub fn bat_marked(&mut self, bit: u16) {
        self.phase = Some((self.mark() & 0xF000) | bit);
    }

    /// Whether it swoops at its target in melee: its mark one of [`SWOOPS`] (`0x4D74F9`), or the
    /// mark [`SWOOPS_BY_ROLL`] while it is aloft in its swoop (#3707).
    pub fn swoops(&self) -> bool {
        SWOOPS.contains(&self.mark()) || (self.flying && self.swoops_by_roll())
    }

    /// Whether it is of the mark that takes its swoop by a roll at its melee decisions, the mark
    /// [`SWOOPS_BY_ROLL`] alone, the whole mark as the dispatch compares it (`0x4D51B1`, #3972).
    fn swoops_by_roll(&self) -> bool {
        self.mark() == SWOOPS_BY_ROLL
    }

    /// Whether it is aloft in its swoop, which a blow may fell ([`swoop_fall_chance`]): fighting,
    /// flying, of a swooping mark.
    pub fn swooping(&self) -> bool {
        self.fighting && self.flying && self.swoops()
    }

    /// A swooping flyer felled: its swoop starts again from its pass as it decides next.
    pub fn falls_from_swoop(&mut self) {
        self.swoop = Swoop::Pass;
    }

    /// A swooping flyer set down by its pass's terror ([`pass_terror`], `0x54E6D0(1, 0)`,
    /// `0x44D520(1, 0)`): its flying over and its model on the ground at once, its swoop starting
    /// again from its pass.
    pub fn set_down(&mut self) {
        self.flying = false;
        self.descends = false;
        self.swoop = Swoop::Pass;
    }

    /// A swooping flyer's decision at `here` against its target at `target`, its walk `walk` and
    /// the reach of the two `reach` (the sub-states 7 and 8, `0x4E24CC`–`0x4E2E8E`): its pass
    /// within its band strikes the target and flies on [`SWOOP_BEYOND`] beyond it along its line,
    /// taking its turn, and farther flies at the target; its turn as the constants of [`TURN_NEAR`]
    /// tell, else it passes again at its next decision. A hold's clips' factor, at which the
    /// original's pass strikes nothing, is not asked: a held creature decides nothing here.
    fn swoop(
        &mut self,
        (here, target): (Spot, Spot),
        walk: Option<Walking>,
        reach: f32,
    ) -> Option<Pursues> {
        let d = (target - here).length();
        match self.swoop {
            Swoop::Pass if (SWOOP_NEAREST..=reach - SWOOP_BAND).contains(&d) => {
                self.swoop = Swoop::Turn;
                // Its pass's strike moves its home to its place (`0x4E2B10`).
                self.home = here;
                let to = target + (target - here).unit() * SWOOP_BEYOND;
                Some(Pursues::Swoops { to, strikes: true })
            }
            Swoop::Pass => Some(Pursues::Swoops {
                to: target,
                strikes: false,
            }),
            Swoop::Turn => {
                let far_from_home = (here - self.home).length() > TURN_HOME;
                if d < TURN_NEAR && far_from_home {
                    return walk.is_none().then(|| Pursues::Swoops {
                        to: target + (here - target).unit() * TURN_OFF,
                        strikes: false,
                    });
                }
                if d > TURN_FAR {
                    return Some(Pursues::Swoops {
                        to: target,
                        strikes: false,
                    });
                }
                if let Some(walk) = walk {
                    let heading = (walk.target - here).unit();
                    let toward = (target - here).unit();
                    let cosine = heading.x * toward.x + heading.y * toward.y;
                    if cosine < TURN_COSINE {
                        let turned = heading.turned(-TURN_STEP.to_degrees());
                        return Some(Pursues::Swoops {
                            to: here + turned * TURN_AHEAD,
                            strikes: false,
                        });
                    }
                }
                self.swoop = Swoop::Pass;
                None
            }
        }
    }

    /// A Fetzer struck while it chooses takes its phase (`0x535C78`, #2568): `0x21B` by `roll` of
    /// 0 of 3, else `0x217`.
    pub fn fetzer_struck(&mut self, roll: u32) {
        if self.mark() == casts::FETZER_CHOOSES {
            self.phase = Some(if roll == 0 {
                casts::FETZER_FAST
            } else {
                casts::FETZER_PHASE
            });
        }
    }

    /// A larva that found no point to hide at decides again at once ([`Pursues::Hides`]).
    pub fn hides_nowhere(&mut self) {
        self.stands = 0;
    }

    /// Stunned by a strike's effect 862 (M18, `0x56D74B`): it leaves its fight and stands, and is
    /// held for [`SHOCKED`] seconds, which cuts any longer hold short.
    pub fn shocked(&mut self) {
        self.held_for(SHOCKED);
    }

    /// It leaves its fight and is held, its timer set to fire in `seconds`.
    fn held_for(&mut self, seconds: f32) {
        self.leaves_fight();
        self.to_door = false;
        self.held = true;
        self.clock = self.period - seconds;
    }

    /// Whether it is held after a knockback ([`Self::knocked`]).
    pub fn held(&self) -> bool {
        self.held
    }

    /// A script's queued entry done with more of them waiting sets its AI's state to 0
    /// (`0x59F368`; #1874): it leaves its fight, which an entry that waits for no fight (a sound,
    /// a call, a teleport) may end. A caster's (the states 6 and 11) the caller leaves alone.
    pub fn queue_goes_on(&mut self) {
        self.leaves_fight();
    }

    /// It rises from its death (`0x53E460`, #2459): its action and its state back to 0, out of
    /// its fight.
    pub fn rises(&mut self) {
        self.leaves_fight();
    }

    /// It leaves its fight, with the hero or a creature.
    fn leaves_fight(&mut self) {
        self.fighting = false;
        self.taking_up = 0;
        self.fled = false;
        self.swoop = Swoop::Pass;
        self.dashing = false;
        self.stands_off = false;
        self.placing = None;
        self.stepped = false;
        self.shot = false;
        self.cast_ends();
    }

    /// A caster takes its melee up again from its start after its cast (the sub-state 0, which
    /// clears `+0x128` to `+0x12B`; #1852).
    pub fn cast_ends(&mut self) {
        self.stands = 0;
        self.band_moves = 0;
        self.cast_ordered = false;
        self.banding = false;
    }

    /// What a caster of the mark 1 does at a decision of its melee (`0x4D51ED`; #1852,
    /// [`crate::casts`]), before it fights hand to hand ([`Self::pursue`]): none for a type of no
    /// cast, out of the fight, at range, striking or coming on to its target (the melee's
    /// sub-state 1, which runs no specials); it decides standing or on a run of its own. Walking
    /// into its band, it decides nothing until it stands. It stands facing its target for
    /// [`casts::STANDS`] decisions after each; it casts the stone at the hero from 400 to 1,500
    /// ([`casts::holds`]); else, on its casting path ([`casts::casting`]), it keeps its band
    /// ([`casts::leaves_band`]), casts its type's spell by a roll with a straight way (`clear`)
    /// once its deadline has passed ([`casts::casts`], the deadline renewed), or else, in one case
    /// of three with the deadline passed and standing, runs to a point 280 about its target at a
    /// whole degree, else stands facing it. Off its path, none: it fights hand to hand.
    /// A dragon (`0x4D5B95`, #1853) casts its meteors farther than its reach and 500 from its
    /// target in one decision of two ([`casts::dragon_casts`]), and stands facing it after. A big
    /// demon casts its eye lasers or its fire as it comes on ([`casts::big_demon_approaches`]) or
    /// standing ([`casts::big_demon_casts`]), and without a straight way walks about its target and
    /// stands facing it after ([`casts::big_demon_runs`]); none of the three keeps a deadline.
    /// A magician of the mark 8 (`0x4D5F33`, #1854) decides at every tick: the plant cage at the
    /// hero from 400 to 1,500 ([`casts::cages`]); its band ([`casts::mage_leaves_band`],
    /// [`casts::band_walks`]); its cast by a roll with a way and its deadline passed, or where its
    /// target fights it ([`casts::mage_casts`]), the spell its type's ([`casts::mage_spell`]); else
    /// it stays facing its target ([`casts::mage_stays`]) or, standing, runs about it.
    /// A caster of a mark of its own decides by its mark ([`casts::own_mark`], #1855). The spiders
    /// 75 and 55 and the crab queen make their own as they come on, and a dragon breathes its fire
    /// so ([`casts::coming_on`], [`casts::approaches`]). Before any standing decision a boss or a
    /// champion of a mark of [`casts::KEEPS_BACK`], of a type of no cast too, may keep back
    /// (#2563).
    pub fn cast(
        &mut self,
        sight: &Pursuit,
        cast: &CastSight,
        mut clear: impl FnMut() -> bool,
        rng: &mut impl Dice,
    ) -> Option<Pursues> {
        let mark_1 = casts::mark_1(self.creature);
        let dragon = casts::dragon(self.creature);
        let demon = casts::big_demon(self.creature);
        let mage = casts::mark_8(self.creature);
        let own = casts::own_mark(self.creature);
        let shot = casts::coming_on(self.creature);
        let caster = mark_1.is_some() || dragon || demon || mage || own.is_some() || shot.is_some();
        // A boss or a champion that casts nothing may keep back ([`Self::keeps_back`], #2563).
        if !caster && !cast.elite {
            return None;
        }
        // The ranged state calls the specials of the marks that cast nothing, a dryad's
        // (`0x4DC465`, #2566).
        let ranged = self.ranged && own != Some(casts::OwnMark::Dryad);
        if !self.fighting || ranged || sight.striking {
            return None;
        }
        let d = (sight.hero - sight.here).length();
        // A big demon casts as it comes on too (`0x4E1F73`), the spider shoots so alone, and a
        // dragon breathes its fire so.
        let comes_on = sight.walk.is_some_and(|walk| walk.comes_on);
        if demon && comes_on {
            let roll = rng.below(101);
            let spell = casts::big_demon_approaches(d, roll, rng.below(5))?;
            return Some(Pursues::Casts { spell, variant: 0 });
        }
        if let Some(spell) = shot {
            if comes_on && casts::approaches(d, rng.below(101)) {
                return Some(Pursues::Casts { spell, variant: 0 });
            }
            // The medium spider shoots at each decision of its melee where it has no group, else
            // in one of three, and strikes hand to hand at the others (`0x4D4E50`'s mark 4, its
            // branch `0x4D5BD9`; docs/re/ai.md, "Its melee is its shot", #3697).
            if !comes_on
                && self.creature == crate::undead::MEDIUM_SPIDER
                && (self.group.is_none() || rng.below(3) == casts::SPIDER_SHOOTS_ON)
            {
                return Some(Pursues::Casts { spell, variant: 0 });
            }
            // The giant spider and the crab queen spit at each decision of their melee by a roll
            // `rand() % 3` of 2 whatever the distance, else within their special's band as a dragon
            // breathes, and fight hand to hand otherwise (`0x4D5BB6`, `0x4D5C23`; docs/re/ai.md,
            // "The giant spider's and the crab queen's spit at their decisions", #3706).
            if !comes_on && casts::spits_at_decisions(self.creature) {
                if rng.below(3) == casts::SPIT_ON {
                    return Some(Pursues::Casts { spell, variant: 0 });
                }
                let reach = reach_f32(self.size(), sight.hero_size);
                let special = casts::in_special_band(d, reach)
                    && casts::mark_4_special(rng.below(3), cast.ranged_target);
                return special.then_some(Pursues::Casts { spell, variant: 0 });
            }
            if !dragon && self.creature != casts::FIRE_GHOUL {
                return None;
            }
        }
        // Its band's walk (the sub-state 1) it ends before it decides again.
        self.banding &= sight.walk.is_some();
        if self.banding {
            return Some(Pursues::Faces);
        }
        if sight.walk.is_some_and(|walk| walk.comes_on) {
            return None;
        }
        if self.stands > 0 {
            self.stands -= 1;
            return Some(Pursues::Faces);
        }
        if let Some(decided) = self.keeps_back(sight, cast, rng) {
            return decided;
        }
        if !caster {
            return None;
        }
        let (here, target) = (sight.here, sight.hero);
        if mage {
            return Some(self.mage_casts(sight, cast, clear, rng));
        }
        if let Some(own) = own {
            return self.own_casts(own, sight, cast, clear, rng);
        }
        if demon {
            let roll = rng.below(3);
            let way = clear();
            // Its gait about its target a walk, the gait 1 (`0x4D5E99`–`0x4D5F2D`, #2497).
            if casts::big_demon_runs(roll, way) {
                self.stands = casts::DEMON_STANDS;
                let to = Self::about_target(target, casts::STROLL, rng);
                return Some(Pursues::Strolls(to, false));
            }
            let spell = casts::big_demon_casts(roll, way, rng.below(3))?;
            return Some(Pursues::Casts { spell, variant: 0 });
        }
        // A dragon's and the fire ghoul's special standing off its target, its breath or its
        // fireball (`0x4D5C8F`…`0x4D5CC7`, #3263).
        if let Some(spell) = shot.filter(|_| dragon || self.creature == casts::FIRE_GHOUL) {
            let reach = reach_f32(self.size(), sight.hero_size);
            if casts::in_special_band(d, reach) {
                let special = casts::mark_4_special(rng.below(3), cast.ranged_target);
                return special.then_some(Pursues::Casts { spell, variant: 0 });
            }
        }
        if dragon {
            let reach = reach_f32(self.size(), sight.hero_size);
            if !casts::dragon_casts(d, reach, rng.below(2)) {
                return None;
            }
            self.stands = casts::STANDS;
            return Some(Pursues::Casts {
                spell: casts::METEORS,
                variant: 0,
            });
        }
        let (spell, variant) = mark_1?;
        let passed = cast.now >= self.cast_deadline;
        let renew = |mind: &mut Self, rng: &mut dyn FnMut(u32) -> u32| {
            let roll = rng(3);
            mind.cast_deadline = cast.now.floor()
                + f64::from(casts::deadline(mind.level, cast.elite, cast.hostiles, roll));
        };
        // The stone at the hero, the only target it holds.
        if cast.at_hero {
            let roll = rng.below(4 + cast.hostiles);
            if casts::holds(
                d,
                (roll, cast.hostiles),
                (self.level, cast.hero_level),
                (cast.held, clear()),
            ) {
                self.stands = casts::STANDS;
                renew(self, &mut |n| rng.below(n));
                return Some(hold(casts::STONE, cast.uncaged, rng));
            }
        }
        if !casts::casting(cast.crowded, cast.nearest, rng.below(3)) {
            return None;
        }
        self.stands = casts::STANDS;
        self.band_moves = self.band_moves.saturating_add(1);
        if casts::leaves_band(d, self.cast_ordered, self.band_moves) {
            self.banding = true;
            let to = target + (here - target).unit() * casts::BAND_POINT;
            return Some(Pursues::KeepsBand(to));
        }
        if casts::casts(rng.below(3), clear(), passed) {
            self.cast_ordered = true;
            renew(self, &mut |n| rng.below(n));
            return Some(Pursues::Casts { spell, variant });
        }
        if rng.below(3) == 2 && sight.walk.is_none() && passed {
            renew(self, &mut |n| rng.below(n));
            return Some(self.runs_about(target, rng));
        }
        Some(Pursues::Faces)
    }

    /// A caster's run to a point [`casts::STROLL`] about its target at `target`, at a whole degree
    /// of a roll.
    fn runs_about(&self, target: Spot, rng: &mut impl Dice) -> Pursues {
        Self::runs(target, casts::STROLL, rng)
    }

    /// A run to a point `radius` about `target` at a whole degree of a roll.
    fn runs(target: Spot, radius: f32, rng: &mut impl Dice) -> Pursues {
        Pursues::Strolls(Self::about_target(target, radius, rng), true)
    }

    /// A point `radius` about `target` at a whole degree of a roll.
    fn about_target(target: Spot, radius: f32, rng: &mut impl Dice) -> Spot {
        let degrees = f32::from(u16::try_from(rng.below(360)).unwrap_or(0));
        let angle = degrees.to_radians();
        target + Spot::new(angle.cos(), angle.sin()) * radius
    }

    /// A decision of a caster of a mark of its own (`0x4D4E50`, #1855; [`Self::cast`]): none
    /// where it fights hand to hand.
    fn own_casts(
        &mut self,
        own: casts::OwnMark,
        sight: &Pursuit,
        cast: &CastSight,
        mut clear: impl FnMut() -> bool,
        rng: &mut impl Dice,
    ) -> Option<Pursues> {
        use casts::OwnMark;
        let (here, target) = (sight.here, sight.hero);
        let d = (target - here).length();
        let reach = reach_f32(self.size(), sight.hero_size);
        match own {
            // While another hornet of its mark is in the hero's list, it flanks the hero, at once
            // where one strikes, else by a roll of three for each (`0x4D89F2`).
            OwnMark::Hornet => {
                let (others, strikes) = cast.hornets;
                if !(strikes || (0..others).any(|_| rng.below(3) == 0)) {
                    return None;
                }
                return Some(Pursues::Strolls(flank(here, target, cast.id), true));
            }
            // It keeps its walk 100 or more from its point; else, while another hornet lives in
            // the hero's list, it circles the hero (`0x4DAB44`).
            OwnMark::Queen => {
                if sight
                    .walk
                    .is_some_and(|walk| (walk.target - here).length() >= casts::QUEEN_KEEPS)
                {
                    self.stands = casts::QUEEN_STANDS;
                    return Some(Pursues::Faces);
                }
                if !cast.hornet_lives {
                    return None;
                }
                self.stands = casts::QUEEN_STANDS;
                return Some(Pursues::Strolls(circle(here, target, cast.id), true));
            }
            // Within its reach and 30, in one decision of three, the Dark Elf's `Attacke` or
            // `Hardhit` by a coin (`0x4D8133`).
            OwnMark::IceChampion => {
                if d > reach + casts::ICE_CHAMPION_REACH || rng.below(3) != 0 {
                    return None;
                }
                let art = if rng.below(2) == 0 {
                    casts::DARK_ELFS_ATTACKE
                } else {
                    casts::DARK_ELFS_HARDHIT
                };
                return Some(self.ordered_art(art));
            }
            // By their rolls: the hell golems the Gladiator's `Attacke` (`0x4DAA8A`), the
            // queens the Dark Elf's (`0x4DA90D`).
            OwnMark::HellGolem | OwnMark::ArtQueen => {
                let (b, art) = if own == OwnMark::HellGolem {
                    (casts::GOLEMS_B, casts::GLADIATORS_ATTACKE)
                } else {
                    (casts::QUEENS_B, casts::DARK_ELFS_ATTACKE)
                };
                if !casts::special_passes(b, cast.difficulty, rng.below(100) + 1) {
                    return None;
                }
                return Some(self.ordered_art(art));
            }
            // A Fetzer chooses its phase once (`0x4D9A62`): `0x217` where no other Fetzer
            // fights the hero; where one does that the hero attacks, `0x21B` in one case of three,
            // else `0x217`; else it waits; it stands a decision whichever. Then the Dark Elf's
            // `Attacke` by its phase's roll (`0x4DA90D`, `0x4DA9EC`).
            OwnMark::Fetzer => {
                let b = match self.mark() {
                    casts::FETZER_CHOOSES => {
                        self.stands = casts::FETZER_STANDS;
                        match cast.fetzer {
                            None => self.phase = Some(casts::FETZER_PHASE),
                            Some(true) => self.fetzer_struck(rng.below(3)),
                            Some(false) => {}
                        }
                        return Some(Pursues::Faces);
                    }
                    casts::FETZER_FAST => casts::FETZERS_FAST_B,
                    _ if self.creature == 344 => casts::FETZER_344_B,
                    _ => casts::QUEENS_B,
                };
                if !casts::special_passes(b, cast.difficulty, rng.below(100) + 1) {
                    return None;
                }
                return Some(self.ordered_art(casts::DARK_ELFS_ATTACKE));
            }
            // By its roll, its deadline neither too far ahead nor running, with a straight line
            // to the hero, it stares by its strength; too weak, by a coin it fails, its deadline
            // renewed and standing, or fights in melee (`0x4D9C2F`).
            OwnMark::BrainFooter => {
                if !casts::special_passes(casts::STARE_B, cast.difficulty, rng.below(100) + 1)
                    || self.cast_deadline > cast.now + casts::STARE_AHEAD
                    || !clear()
                    || cast.now < self.cast_deadline
                {
                    return None;
                }
                let next = match cast.stare {
                    Some(strength) => Pursues::Stares { strength },
                    None if rng.below(2) == 0 => Pursues::Faces,
                    None => return None,
                };
                // Its deadline renewed as the casters' (`0x4D4670(1)`).
                let roll = rng.below(3);
                self.cast_deadline = cast.now.floor()
                    + f64::from(casts::deadline(self.level, cast.elite, cast.hostiles, roll));
                self.stands = casts::STARE_STANDS;
                return Some(next);
            }
            // A minimummy walks on; a boss or Tuktuk blinks from near, by a coin once its
            // deadline passes (Tuktuk whatever it) takes a dagger into its empty hand or throws
            // the one it holds, else runs about the hero; a plain one runs round the hero once two
            // of its group strike, else makes the Gladiator's `Attacke` by its roll
            // (`0x4D8C4F`, `0x4D93C1`).
            OwnMark::Minimummy => {
                if sight.walk.is_some() {
                    return Some(Pursues::Faces);
                }
                let about = |rng: &mut dyn FnMut() -> u32, distance: f32| {
                    let degrees = f32::from(u16::try_from(rng()).unwrap_or(0)).to_radians();
                    target + Spot::new(degrees.cos(), degrees.sin()) * distance
                };
                if cast.elite || self.creature == casts::TUKTUK {
                    if d < (casts::MUMMY_NEAR * reach).floor() {
                        self.cast_deadline = cast.now + casts::MUMMY_DEADLINE;
                        let to = about(&mut || rng.below(361), casts::MUMMY_FAR * reach);
                        return Some(Pursues::BlinksTo(to));
                    }
                    if (self.cast_deadline < cast.now || self.creature == casts::TUKTUK)
                        && rng.below(2) == 0
                    {
                        self.cast_deadline = cast.now + casts::MUMMY_DEADLINE;
                        if !cast.armed {
                            return Some(Pursues::TakesDagger);
                        }
                        // The art's order, its volley's count (`+0x2B3`).
                        self.ordered_art(casts::HURLED_BLADES);
                        return Some(Pursues::ThrowsDaggers {
                            more: casts::daggers_more(rng),
                        });
                    }
                    self.stands = casts::MUMMY_STANDS;
                    let to = about(&mut || rng.below(361), casts::MUMMY_FAR * reach);
                    return Some(Pursues::Strolls(to, true));
                }
                if let Some(size) = cast.group_strike {
                    let round = (casts::MUMMY_NEAR * reach_f32(self.size(), size)).floor();
                    self.stands = casts::MUMMY_STANDS;
                    let to = about(&mut || rng.below(361), round);
                    return Some(Pursues::Strolls(to, true));
                }
                if !casts::special_passes(casts::MUMMIES_B, cast.difficulty, rng.below(100) + 1) {
                    return None;
                }
                self.cast_deadline = cast.now + casts::MUMMY_DEADLINE;
                return Some(self.ordered_art(casts::GLADIATORS_ATTACKE));
            }
            // A dryad of `0x20E` near its target, in one decision of three, leaps to the point
            // that its search found; far, in one of six, orders an art, which a dryad with a bow
            // shoots over (the state 8's own shot, `0x4DC465`). Of `0x210` far, it takes its bow
            // where it has no ranged weapon; near, it is of `0x20E` again (`0x4D8657`,
            // `0x4D8980`).
            OwnMark::Dryad => {
                let reaches = d.floor() < 2.0 * reach.floor();
                if self.mark() == casts::DRYAD_LANDED {
                    if !reaches {
                        return (!self.ranged).then(|| self.takes_dryads_bow(rng));
                    }
                    self.phase = None;
                    return None;
                }
                if reaches {
                    if rng.below(casts::DRYADS_LEAP_ONE_IN) != 0 {
                        return None;
                    }
                    let to = cast.leap?;
                    self.stands = casts::DRYAD_STANDS;
                    self.cast_ordered = true;
                    return Some(Pursues::Leaps(to));
                }
                if rng.below(casts::DRYADS_ART_ONE_IN) != 1 || self.ranged {
                    return None;
                }
                let art = if rng.below(3) == 0 {
                    casts::DRYADS_ARTS[0]
                } else {
                    casts::DRYADS_ARTS[1 + usize::from(rng.below(2) != 0)]
                };
                return Some(self.ordered_art(art));
            }
            // A lich or an animated conjurer, by a roll of three of 1 and its deadline below the
            // clock, throws its trap at the hero's place wherever it stands, its deadline renewed
            // as the casters' (`0x4D4670(1)`), and stands after as an art's order has it; else it
            // fights in melee (`0x4DB689`…`0x4DB7B1`, #2731). The trap a pseudo-spell of its casts.
            OwnMark::Trapper => {
                if rng.below(3) != 1 || self.cast_deadline >= cast.now {
                    return None;
                }
                let roll = rng.below(3);
                self.cast_deadline = cast.now.floor()
                    + f64::from(casts::deadline(self.level, cast.elite, cast.hostiles, roll));
                self.stands = casts::ART_STANDS;
                self.cast_ordered = true;
                return Some(Pursues::Casts {
                    spell: casts::trap_of(self.creature),
                    variant: 0,
                });
            }
            // It walks on or stands in one decision of three, stands where it has no straight
            // line to the hero, and within twice its reach hides by a coin or while the hero
            // attacks it (`0x4D9789`).
            OwnMark::Larva => {
                if sight.walk.is_some() || rng.below(3) == 0 || !clear() {
                    self.stands = casts::LARVA_STANDS;
                    return Some(Pursues::Faces);
                }
                if d >= 2.0 * reach {
                    return None;
                }
                if rng.below(2) == 1 || sight.targeted {
                    self.stands = casts::LARVA_STANDS;
                    return Some(Pursues::Hides {
                        from: rng.below(360),
                    });
                }
                return None;
            }
            _ => {}
        }
        let passed = cast.now >= self.cast_deadline;
        let casts = |spell: u16| Some(Pursues::Casts { spell, variant: 0 });
        let renew = |mind: &mut Self, roll: u32| {
            mind.cast_deadline = cast.now.floor()
                + f64::from(casts::deadline(mind.level, cast.elite, cast.hostiles, roll));
        };
        // The plant cage of the mark 8, or the guard's fire on the same path.
        if matches!(
            own,
            OwnMark::IceDruid | OwnMark::PrincesGuard | OwnMark::AnducarsGuard
        ) && cast.at_hero
        {
            let roll = rng.below(4 + cast.hostiles);
            if casts::cages(
                self.creature,
                d,
                (roll, cast.hostiles),
                (self.level, cast.hero_level),
                (cast.held, clear()),
            ) {
                renew(self, rng.below(3));
                if own == OwnMark::AnducarsGuard {
                    return casts(casts::GUARDS_FIRE);
                }
                return Some(hold(casts::CAGE, cast.uncaged, rng));
            }
        }
        match own {
            // Decided above.
            OwnMark::Hornet
            | OwnMark::Queen
            | OwnMark::Larva
            | OwnMark::IceChampion
            | OwnMark::HellGolem
            | OwnMark::ArtQueen
            | OwnMark::Fetzer
            | OwnMark::BrainFooter
            | OwnMark::Minimummy
            | OwnMark::Dryad
            | OwnMark::Trapper => None,
            // A flower spits, leaps or stands beyond its melee, and fights in it (#2226).
            OwnMark::Flower => {
                if casts::flower_melee(d, reach) {
                    return None;
                }
                match casts::flower(d, rng.below(7)) {
                    casts::Flower::Spits => casts(casts::SPIT),
                    casts::Flower::Leaps => casts(casts::FLOWER_LEAP),
                    casts::Flower::Melee | casts::Flower::Stands => Some(Pursues::Faces),
                }
            }
            OwnMark::Blinker => {
                self.band_moves = self.band_moves.saturating_add(1);
                if d > casts::BLINKER_FAR && self.band_moves < casts::BAND_MOVES {
                    if sight.walk.is_some() {
                        return Some(Pursues::Faces);
                    }
                    if casts::band_walks(d, self.creature) {
                        self.banding = true;
                        return Some(Pursues::KeepsBand(
                            target + (here - target).unit() * casts::BAND_POINT,
                        ));
                    }
                }
                if d < casts::BLINKER_NEAR {
                    return Some(Pursues::Blinks);
                }
                if rng.below(2) == 0 {
                    return casts(casts::SPLINTERS);
                }
                Some(Pursues::Faces)
            }
            OwnMark::IceElf => {
                let roll = rng.below(3);
                let spell = casts::ice_elf_casts(d, reach, (roll, rng.below(9)), passed)?;
                renew(self, rng.below(3));
                casts(spell)
            }
            // Its band as a magician's; then nearer than five times its reach, by a roll of 1 in
            // 3, its order of itself, the blades of light about itself or the Seraphim's art at
            // the hero, after which it stands; else a stroll about its target, after whose start
            // it stands 3 decisions (`0x4D7C31`–`0x4D7E55`, #2899). The stroll sets no gait,
            // so that it goes at the one it has, a run in a fight (**hypothesis**).
            OwnMark::IceDruid => {
                if let Some(band) = self.keeps_mages_band(sight) {
                    return Some(band);
                }
                if !casts::ice_druid_orders(d, reach, || rng.below(3)) {
                    self.stands = casts::ICE_DRUID_STROLL_STANDS;
                    return Some(Self::runs(target, casts::STROLL, rng));
                }
                let blades = rng.below(3);
                match casts::ice_druid_order(blades, || rng.below(6)) {
                    casts::DruidOrder::Blades => {
                        self.stands = casts::ART_STANDS;
                        self.cast_ordered = true;
                        casts(casts::BLADES)
                    }
                    casts::DruidOrder::Art(art) => Some(self.ordered_art(art)),
                }
            }
            OwnMark::GodsChild => {
                let roll = rng.below(3);
                casts::gods_child_casts(d, reach, (roll, rng.below(4))).and_then(casts)
            }
            OwnMark::Prince => {
                casts::prince_casts(d, reach, rng.below(2)).then_some(Pursues::Casts {
                    spell: casts::FAN_OF_FLAMES,
                    variant: 0,
                })
            }
            OwnMark::AnducarsGuard => {
                if casts::mage_casts(rng.below(3), clear(), passed, sight.targeted) {
                    renew(self, rng.below(3));
                    return casts(casts::GUARDS_FIRE);
                }
                None
            }
            OwnMark::PrincesGuard => None,
        }
    }

    /// A magician's band (the mark 8's at `0x4D6203`, the ice druid's alike at `0x4D7C3C`), this
    /// decision counted: nearer than [`casts::MAGE_NEAR`] after a cast or farther than
    /// [`casts::MAGE_FAR`] while its decisions stay below [`casts::MAGE_MOVES`], it faces its
    /// target as it walks, else walks into its band where [`casts::band_walks`]; none where it
    /// decides on.
    fn keeps_mages_band(&mut self, sight: &Pursuit) -> Option<Pursues> {
        let (here, target) = (sight.here, sight.hero);
        let d = (target - here).length();
        self.band_moves = self.band_moves.saturating_add(1);
        if !casts::mage_leaves_band(d, self.cast_ordered, self.band_moves) {
            return None;
        }
        if sight.walk.is_some() {
            return Some(Pursues::Faces);
        }
        casts::band_walks(d, self.creature).then(|| {
            self.banding = true;
            Pursues::KeepsBand(target + (here - target).unit() * casts::BAND_POINT)
        })
    }

    /// A magician's decision of the mark 8 (`0x4D5F33`; [`Self::cast`]), standing or on its own
    /// walk, its stands counted down before.
    fn mage_casts(
        &mut self,
        sight: &Pursuit,
        cast: &CastSight,
        mut clear: impl FnMut() -> bool,
        rng: &mut impl Dice,
    ) -> Pursues {
        let (here, target) = (sight.here, sight.hero);
        let d = (target - here).length();
        let creature = self.creature;
        let passed = casts::mage_has_no_deadline(creature) || cast.now >= self.cast_deadline;
        let renew = |mind: &mut Self, roll: u32| {
            mind.cast_deadline = cast.now.floor()
                + f64::from(casts::deadline(mind.level, cast.elite, cast.hostiles, roll));
        };
        // The plant cage at the hero, the only target it holds.
        if cast.at_hero {
            let roll = rng.below(4 + cast.hostiles);
            if casts::cages(
                creature,
                d,
                (roll, cast.hostiles),
                (self.level, cast.hero_level),
                (cast.held, clear()),
            ) {
                renew(self, rng.below(3));
                return hold(casts::CAGE, cast.uncaged, rng);
            }
        }
        if let Some(band) = self.keeps_mages_band(sight) {
            return band;
        }
        // The dryad druid blinks about its target where it fights it, and sets thorns there
        // (`0x4D6350`): it decides again 2 s after.
        if creature == casts::DRYAD_DRUID
            && casts::druid_blinks(rng.below(6), clear(), sight.targeted)
        {
            let reach = reach_f32(self.size(), sight.hero_size);
            let (x, y) = casts::druid_blink(rng.below(361), reach);
            self.cast_deadline = cast.now.floor() + casts::DRUID_DEADLINE;
            return Pursues::DruidBlinks {
                to: target + Spot::new(x, y),
                level: self.level,
            };
        }
        if casts::mage_casts(rng.below(3), clear(), passed, sight.targeted) {
            self.cast_ordered = true;
            renew(self, rng.below(3));
            let spell = casts::mage_spell(
                creature,
                cast.scripted,
                (cast.hero_low, cast.followers),
                rng,
            );
            // Its friend's heal or shield by its chance (#1854).
            let aid = casts::aid_chance(creature).and_then(|chance| {
                let roll = rng.below(101);
                casts::aid(roll, chance, cast.friends, rng.below(3))
            });
            // On a friend, it needs one of its kind; none, it stops. Sharifa's heal of the hero
            // goes to her friend of the least share of health, herself where none is below her,
            // so that it always has one (#1883).
            let spell = aid.or(spell).filter(|&spell| {
                !casts::on_a_friend(spell)
                    || if spell == casts::HEAL {
                        cast.friends.0 || (creature == casts::SHARIFA && cast.hero_low)
                    } else {
                        cast.friends.1
                    }
            });
            return spell.map_or(Pursues::Faces, |spell| Pursues::Casts { spell, variant: 0 });
        }
        let bound = casts::mage_stays_bound(passed);
        if casts::mage_stays(rng.below(bound), d, clear()) {
            return Pursues::Faces;
        }
        // Anducar's demon beyond 400 stays in two cases of three.
        if creature == 183 && d > 400.0 && rng.below(3) < 2 {
            return Pursues::Faces;
        }
        if sight.walk.is_some() {
            return Pursues::Faces;
        }
        self.stands = casts::MAGE_RUN_STANDS;
        Self::runs(target, casts::mage_run(creature), rng)
    }

    /// What a creature that fights the hero does next, by what it sees (`0x4E0300`): farther
    /// than 2,000 it gives up; wounded to a third, near the hero, it flees 700 from it at a run,
    /// once a fight (`flees`); farther than the band of its reach it comes on, at a run by its
    /// rolls ([`Self::comes_on_runs`]), after the hero as it moves; nearer, it steps back as far
    /// again, steered by the hero as it goes, striking at once in the band, and strikes where it
    /// stops, the hero still nearer (the sub-state 2, [`Self::stepped`]); else it stands
    /// in the band, turned to the hero, where it strikes (#280), and decides again when the
    /// strike ends (`0x4E2147`): at once when the strike chains, else once it has waited
    /// ([`Self::ends_strike`]). Deciding, the second, third or fourth of the hero's list of
    /// hostiles that stands nearer than `R − 15` to the first takes its place about the hero
    /// instead ([`place`], the sub-state 5): farther than the band from it, it walks there at a
    /// run in one case of two (never one of class 5), stopping within 40, for a tick, and is
    /// then steered by the hero alone, striking in the band, coming on beyond it and stepping
    /// back nearer. One that went to melee from its bow ([`Self::at_range`]) takes a bow again,
    /// deciding, coming on or in the band, for the hero beyond its reach + 100 (`0x4D4A80`, at
    /// `0x4E0C63`, `0x4E1B78` and `0x4E43C5`). One with a ranged weapon fights at range instead
    /// ([`Self::at_range`]), where a straight line of walkable cells to the hero (`clear`)
    /// counts. `None` while it does not fight, or walks on. The leash, by which it goes home from
    /// too far and leaves the fight, is the caller's to ask before ([`Self::leash`]).
    pub fn pursue(
        &mut self,
        sight: &Pursuit,
        clear: impl FnMut() -> bool,
        rng: &mut impl Dice,
    ) -> Option<Pursues> {
        if !self.fighting {
            return None;
        }
        if self.ranged {
            return self.at_range(sight, clear, rng);
        }
        // Every decision in melee sets its shots' chain back (`0x4E1443`, `0x4E0E45`).
        self.shots.reset();
        // In melee a flyer is no flyer at each decision, but in its flight from the fight (its
        // sub-state 3: a fled one walking) and its swoop (the sub-states 7 and 8), and the
        // hornets take it again at once (`0x4E05DE`–`0x4E062F`, #2577); it comes down from where
        // it is.
        if self.flying
            && !casts::HORNETS.contains(&self.creature)
            && !(self.fled && sight.walk.is_some())
            && !self.swoops()
        {
            self.flying = false;
            self.descends = true;
        }
        let Pursuit {
            here,
            hero,
            walk,
            striking,
            health,
            target_makes,
            listed,
            hero_size,
            outdoors,
            strikes_down,
            levels_meet,
            way,
            held,
            ..
        } = *sight;
        let reach = reach_f32(self.size(), hero_size);
        let (lo, hi) = (reach - BAND, reach + BAND);
        // The original's come-on walks to the hero's place, its stop by distance untested in the
        // AI's state 4 (the mode 15), and the band's test at each tick ends it (docs/re/fight.md,
        // "Where a creature that comes on stops", #4138); its walk here stops at the band's near
        // edge, where a tick's step longer than the band would carry it through.
        let within = lo;
        let d = (hero - here).length();
        if d > GIVES_UP {
            self.leaves_fight();
            return Some(Pursues::GivesUp);
        }
        // From a player's hero held by a knock-back it stands off, the type 56 always and another
        // by the balance's roll in 1,000 at a tick, until the hold ends (`0x4E066C`–`0x4E069B`,
        // `0x54E6D0(1, 0)` at `0x4E4C69`; docs/re/ai.md, "A held creature", #4147).
        match held {
            Some(chance)
                if self.stands_off || self.creature == DASHER || rng.below(1000) < chance =>
            {
                self.stands_off = true;
                self.dashing = false;
                return Some(Pursues::StandsOff);
            }
            Some(_) => {}
            None => self.stands_off = false,
        }
        // The type 56's dash, a tick at a time until its target lies within its reach, where it
        // strikes it (the sub-state 13, `0x4E1522`–`0x4E1ADE`, #4133).
        if self.dashing {
            if d.round() <= reach {
                self.dashing = false;
                return Some(Pursues::DashStrikes);
            }
            return Some(Pursues::Dashes);
        }
        if self.creature == DASHER
            && !striking
            && d.round() > DASH_FROM
            && d.round() < DASH_TO
            && rng.below(DASH_ONE_IN) == 0
            && way
        {
            self.dashing = true;
            return Some(Pursues::Dashes);
        }
        // A flyer of the mark 2 on the ground takes its swoop by its roll (`0x4DB7E0`, #3707).
        if !self.flying && self.swoops_by_roll() && rng.below(4) == SWOOP_ROLL {
            self.flying = true;
            self.swoop = Swoop::Pass;
        }
        // A creature of a swooping mark flies at its target and swoops (`0x4D74F9`–`0x4D765B`,
        // the sub-states 7 and 8; #3589).
        if self.swoops() {
            self.flying = true;
            self.descends = false;
            return self.swoop((here, hero), walk, reach);
        }
        if self.takes_bow && !striking && d > reach + TAKES_BOW_BEYOND {
            return Some(self.takes_a_bow(rng));
        }
        // A riding black rider, or the hornet hunter by its special's roll (`0x4DB7B6`, #2562).
        if (self.rides.is_some() && self.creature == BLACK_RIDER || self.creature == casts::HUNTER)
            && !striking
        {
            let charging = self.charge != Charge::None;
            if let Some(next) = self.charges((here, hero), walk.is_some(), reach, rng) {
                return Some(next);
            }
            if charging && walk.is_some() {
                return None;
            }
        }
        // Moving nearer than the band, it is steered to its own place mirrored about the hero's,
        // as far again (`0x4E4677`–`0x4E46BB`: twice its place less the target's); deciding, it
        // steps off ([`step_off`]); either leaves it in the sub-state 2 (`0x4E210A`). The heroes'
        // class never steps back: it strikes where it stands (`0x4E1E33`).
        let steps_back = || Pursues::StepsBack(here + (here - hero));
        let heroes = self.class == HEROES_CLASS;
        let stepped = std::mem::take(&mut self.stepped);
        // Its place held for a tick, it is steered by the hero alone, as the sub-state 2 steers
        // a creature that moves (`0x4E23A4`).
        if let Some(runs) = self.placing.take() {
            return Some(if d > hi {
                Pursues::ComesOn { runs, within }
            } else if d < lo && !heroes {
                self.stepped = true;
                steps_back()
            } else {
                Pursues::Strikes((!striking).then(|| rng.below(5)))
            });
        }
        // Stopped after its step back, still in the sub-state 2 (`0x4E43C5`), it decides nothing
        // anew: the hero not beyond its band, it strikes where it stands; a creature made at the
        // hero's own point steps back to where it stands and strikes (#2513).
        if stepped && walk.is_none() && d <= hi {
            return Some(Pursues::Strikes((!striking).then(|| rng.below(5))));
        }
        let roll = rng.below(FLEES_ONE_IN);
        if let Some(health) = health
            && !striking
            && flees(health, d, self, target_makes, roll)
        {
            // The hero of set 58 strikes it down instead, and it has not fled (`0x4E1052`).
            if strikes_down {
                return Some(Pursues::StruckDown);
            }
            self.fled = true;
            // A crow on the ground outside a dungeon takes off as it flees (`0x4E1336`, #2291),
            // its type no ghost (`Creature.pak` flags `0x20`).
            if outdoors && FLY_LOOP.contains(&self.creature) {
                self.flying = true;
            }
            return Some(Pursues::Flees(here + (here - hero).unit() * FLEES_FOR));
        }
        // Deciding, near the hero's nearest hostile, it takes its place (`0x4E1404`, `0x4E224E`).
        if walk.is_none()
            && !striking
            && let Some(to) = listed.and_then(|listed| place(here, hero, listed, reach))
        {
            let runs = self.class != 5 && rng.below(2) == 0;
            if (to - here).length() > hi {
                self.placing = Some(runs);
                return Some(Pursues::TakesPlace {
                    to,
                    runs,
                    within: PLACE_WITHIN,
                });
            }
        }
        match walk {
            // Coming on, at a tick that finds it in the band, its distance a whole number rounded
            // to the nearest, the hero on its level, it strikes at once where it stands (the
            // sub-state 2 of a creature that moves, `0x4E4540`–`0x4E4552`, `0x4B2350`, #4138).
            // The heroes' class, coming on nearer than the band, strikes at once and pushes its
            // target back to the band's lower bound (`0x4E4589`–`0x4E4672`, #4156).
            Some(walk) if walk.comes_on && levels_meet && heroes && d.round() < lo => {
                Some(Pursues::Pushes {
                    to: push_off(here, hero, reach),
                    choice: (!striking).then(|| rng.below(5)),
                })
            }
            Some(walk) if walk.comes_on && levels_meet && (lo..=hi).contains(&d.round()) => {
                Some(Pursues::Strikes((!striking).then(|| rng.below(5))))
            }
            // Coming on, it follows the hero as it moves; any other walk it ends first (#387).
            Some(walk) if walk.comes_on && (walk.target - hero).length() > BAND => {
                Some(Pursues::ComesOn {
                    runs: walk.runs,
                    within,
                })
            }
            // Stepping back, it is steered by the hero alone (the sub-state 2 of a creature that
            // moves, `0x4E23A4`): in the band it strikes at once, beyond it it comes on.
            Some(walk) if stepped && d > hi => Some(Pursues::ComesOn {
                runs: walk.runs,
                within,
            }),
            Some(_) if stepped && d >= lo => {
                Some(Pursues::Strikes((!striking).then(|| rng.below(5))))
            }
            Some(_) => {
                self.stepped = stepped;
                None
            }
            // Its target on another level it does not strike, in its band or not: it comes on,
            // its way taking the door (`0x4E1DE8`–`0x4E1E12`, #3852).
            None if d > hi || !levels_meet => Some(Pursues::ComesOn {
                runs: self.comes_on_runs(rng),
                within,
            }),
            None if d < lo && !heroes => {
                self.stepped = true;
                Some(Pursues::StepsBack(step_off(here, hero, reach, rng)))
            }
            None => Some(Pursues::Strikes((!striking).then(|| rng.below(5)))),
        }
    }

    /// Whether it comes on at a run (#2489): in [`RUNS_IN`] cases of 11 as it decides
    /// (`0x4E13C4`–`0x4E13E3`), and a type not of class 5 in two cases of three more as it sets out
    /// (`0x4E2102`–`0x4E215B`), a walk in some 4 of 33.
    pub fn comes_on_runs(&self, rng: &mut impl Dice) -> bool {
        rng.below(11) < RUNS_IN || (self.class != 5 && rng.below(3) != 0)
    }

    /// Whether a caster walks to its band at a run, its target `d` from it (`0x4E1C80`–`0x4E1CB3`,
    /// #2489): nearer than 240 a type not of class 5 always, farther as it comes on
    /// ([`Self::comes_on_runs`]).
    pub fn keeps_band_runs(&self, d: f32, rng: &mut impl Dice) -> bool {
        if d < BAND_RUNS_WITHIN {
            self.class != 5
        } else {
            self.comes_on_runs(rng)
        }
    }

    /// Whether it steps back from too near at a run (`0x4E20DC`–`0x4E2102`, #2489): a type not of
    /// class 5 in two cases of three.
    pub fn steps_back_runs(&self, rng: &mut impl Dice) -> bool {
        self.class != 5 && rng.below(3) != 0
    }

    /// The leash (`0x4E4023`–`0x4E419C`, read whole for #2489): fighting the hero `d` from it, of
    /// the level `hero_level`, at its full health `health`, of no master and not of class 1, with
    /// the hero farther than 533 and its home in another sector than its own (`home_elsewhere`),
    /// it leaves the fight and walks home where it stands more than 3 levels above the hero and
    /// farther than 2,500 from home, or farther than 5,000 from home; whether it does. So the
    /// start's outlaws, of the hero's level, never go home in melee.
    pub fn leash(
        &mut self,
        here: Spot,
        (d, hero_level): (f32, u32),
        home_elsewhere: bool,
        health: Option<(u32, u32)>,
    ) -> bool {
        let from_home = (here - self.home).length();
        let goes = self.fighting
            && health.is_some_and(|(current, most)| current >= most)
            && self.flags & FOLLOWS == 0
            && self.class != 1
            && d > LEASH_BEYOND
            && home_elsewhere
            && ((self.level > hero_level + LEASH_LEVELS && from_home > LEASH)
                || from_home > LEASH_FAR);
        if goes {
            self.leaves_fight();
        }
        goes
    }

    /// A riding black rider's charge's next step from `here` at the hero at `hero`, moving or not,
    /// of the reach `reach` (the melee's sub-states 11 and 12, #2288): deciding, standing, it
    /// charges in one case of eleven; running at the hero while farther than the reach less 15,
    /// for 20 updates at most; then it strikes in passing and rides 400 beyond along its heading
    /// turned ±30° by a coin; within 300 of the hero it rides on while it moves and takes another
    /// leg as it stops, 10 at most; from 300 it charges again in one case of three, with the
    /// effect 24, else decides. The hornet hunter charges so by its special, in one decision of
    /// three whatever it does, and without the effect (`0x4DB7B6`, #2562). None where it decides
    /// as any other.
    fn charges(
        &mut self,
        (here, hero): (Spot, Spot),
        moving: bool,
        reach: f32,
        rng: &mut impl Dice,
    ) -> Option<Pursues> {
        let d = (hero - here).length();
        let turn = |rng: &mut dyn FnMut() -> u32| {
            if rng() == 0 {
                CHARGE_TURN
            } else {
                -CHARGE_TURN
            }
        };
        match self.charge {
            // In its decision, as a strike would start; the hornet hunter by its special, in one
            // decision of three whatever it does (`0x4DB7B6`).
            Charge::None => {
                let enters = if self.creature == casts::HUNTER {
                    rng.below(HUNTER_CHARGES_ONE_IN) == HUNTER_CHARGES_ONE_IN - 1
                } else {
                    !moving && rng.below(CHARGES_ONE_IN) == CHARGES_ONE_IN - 1
                };
                if !enters {
                    return None;
                }
                self.charge = Charge::Run(0);
                Some(Pursues::Charges {
                    to: hero,
                    again: false,
                })
            }
            Charge::Run(updates) if d > reach - CHARGE_SHORT && updates < CHARGE_UPDATES => {
                self.charge = Charge::Run(updates + 1);
                Some(Pursues::Charges {
                    to: hero,
                    again: false,
                })
            }
            Charge::Run(_) => {
                self.charge = Charge::Away(1);
                let heading = (hero - here).unit();
                let turned = turn(&mut || rng.below(2));
                Some(Pursues::Passes {
                    to: hero + (heading * CHARGE_AWAY).turned(turned),
                })
            }
            Charge::Away(_) if moving && d < CHARGE_LEAVES => None,
            Charge::Away(legs) if d < CHARGE_LEAVES => {
                if legs >= CHARGE_LEGS {
                    self.charge = Charge::None;
                    return None;
                }
                self.charge = Charge::Away(legs + 1);
                let heading = (here - hero).unit();
                let turned = turn(&mut || rng.below(2));
                Some(Pursues::RidesAway {
                    to: here + (heading * CHARGE_AWAY).turned(turned),
                })
            }
            Charge::Away(_) => {
                if rng.below(3) == 2 {
                    self.charge = Charge::Run(0);
                    // The effect 24 the mark 10's alone, a riding black rider's (`0x4E33B5`).
                    return Some(Pursues::Charges {
                        to: hero,
                        again: self.rides.is_some(),
                    });
                }
                self.charge = Charge::None;
                None
            }
        }
    }

    /// What a creature fighting in melee does that comes on at the hero at `hero` with no
    /// straight line to it: as the band's sub-state finds no way to the hero (`0x4E4931`) and the
    /// move finds none to its point twice, the second time to the point moved by up to 50 along
    /// each axis (`0x4F4770` at `0x4F5652`), it comes on while a way leads to either (`reaches`);
    /// else one that goes for doors ([`Self::seeks_doors`]) goes for the door in its way that
    /// `door` finds (`0x4D4800`), leaving the fight; else it gives the fight up.
    pub fn blocked(
        &mut self,
        hero: Spot,
        mut reaches: impl FnMut(Spot) -> bool,
        door: impl FnOnce() -> bool,
        rng: &mut impl Dice,
    ) -> Blocked {
        if reaches(hero) || reaches(about(hero, SEARCHES_ASTRAY, rng)) {
            return Blocked::ComesOn;
        }
        self.leaves_fight();
        if self.seeks_doors() && door() {
            self.to_door = true;
            Blocked::Door
        } else {
            Blocked::GivesUp
        }
    }

    /// What a creature with a ranged weapon that fights the hero does next, by what it sees and
    /// whether a straight line leads to the hero (`clear`), as `0x4DBFC0` keeps it 300 to 800
    /// from the hero: while its shot plays it waits; deciding, it shoots from 250 to 650, else it
    /// orders nothing in that tick, a walk going on, and moves to its band from the next (docs/re/
    /// fight.md, "The tick between the decision and the move", #4306); moving, it gives up farther
    /// than 2,000; nearer than 300, up to ten times
    /// since it last decided and not fled, it backs off once it stands, as far again from the
    /// hero, at a walk backwards in one case of two, else at a run (a walk for one of class 5); farther than
    /// 800 it comes on, after the hero as it moves, stopping within 450; between, without a
    /// straight line, it goes round once it stands to its place turned about the hero by −30° to
    /// +30°, stopping within 25; else it shoots, whether it walks or not. A shot is one of its
    /// attack's clips (one of five), each 0.1 faster than the last up to 1.7 times (`+0x210`,
    /// which no other action of the game's archers breaks), and it decides again after it: a shot
    /// ends in the AI's state 0, from which the idle handler takes the creature into the state 8
    /// again only for a target within 800 along a straight line of walkable cells (`0x542B20`),
    /// so that it leaves the fight for one gone farther or out of its line, and takes its idle
    /// action again (#972). A follower, whose idle handler is its master's, keeps fighting. A rider
    /// decides as any archer; moving, it gives up farther than 2,000, shoots nearer than 800
    /// whatever its walk and its line, and comes on at a run beyond, its horse standing between
    /// its shots (docs/re/fight.md, "A rider at range", #4310).
    ///
    /// It goes to melee (`0x4D4B70`, [`melee_switch`]) when the hero attacks it (`targeted`) from
    /// within 1.5 times the reach, in one case of two, as it decides not to shoot and as it would
    /// back off standing, unless it is a player's follower (`hired`, #4309): its bow put away, a sword, a dagger, a bastard sword or a mace in its
    /// right hand, and, by its type, the bit by which it takes a bow again
    /// ([`Self::pursue`]). Before all that, one of class 5 within 150 of the hero goes to melee in
    /// one case of four with its bow put away and no other weapon, unless its mark (`+0x25F`,
    /// [`Self::mark`]) is 10, the black rider's, who keeps his bow on foot too.
    fn at_range(
        &mut self,
        sight: &Pursuit,
        mut clear: impl FnMut() -> bool,
        rng: &mut impl Dice,
    ) -> Option<Pursues> {
        let Pursuit {
            here,
            hero,
            walk,
            striking,
            targeted,
            hero_size,
            hired,
            ..
        } = *sight;
        let within = SWITCHES_WITHIN * reach_f32(self.size(), hero_size);
        // A player's follower goes to no melee from its bow (`0x4D4BFC`–`0x4D4C06`, #4309).
        let targeted = targeted && !hired;
        // The shot's action plays while its AI is idle (the AI's state 0, `0x4DC9A3`).
        if striking {
            return None;
        }
        let d = (hero - here).length();
        if d < DROPS_BOW_WITHIN
            && self.class == 5
            && self.mark() != KEEPS_BOW_MARK
            && rng.below(4) == 0
        {
            return Some(self.goes_to_melee(None));
        }
        if self.deciding {
            self.backs = 0;
            if std::mem::take(&mut self.shot) && !hired && !(d < ATTACKS_WITHIN && clear()) {
                self.leaves_fight();
                return Some(Pursues::GivesUp);
            }
            if (SHOOTS.0..=SHOOTS.1).contains(&d) {
                return Some(self.shoot(rng));
            }
            if let Some(switch) = self.switches(d, targeted, within, rng) {
                return Some(switch);
            }
            // Else it takes the sub-state 1 and orders nothing in that update: its move, or its
            // shot beyond 650, comes at its next, a walk going on meanwhile (`0x4DCB31`, #4306).
            self.deciding = false;
            return None;
        }
        if d > GIVES_UP {
            self.leaves_fight();
            return Some(Pursues::GivesUp);
        }
        // A rider shoots nearer than 800 at once, its shot cutting a walk, whatever its line: it
        // never backs off nor goes round (`0x4DC693`–`0x4DC698`, #4310).
        if self.rides.is_some() && d < RIDER_SHOOTS {
            return Some(self.shoot(rng));
        }
        if d < KEEPS.0 && !self.fled && self.backs < BACKS_OFF {
            if walk.is_some() {
                return None;
            }
            if let Some(switch) = self.switches(d, targeted, within, rng) {
                return Some(switch);
            }
            self.backs += 1;
            let (runs, backwards) = backs_off_how(rng.below(2), self.class);
            self.runs_at_range = runs;
            return Some(Pursues::BacksOff {
                to: here + (here - hero),
                runs: self.runs_at_range,
                backwards,
            });
        }
        if d > KEEPS.1 {
            return match walk {
                Some(walk) if walk.comes_on && (walk.target - hero).length() <= BAND => None,
                // A rider's horse runs (`0x4F4C4D`).
                _ => Some(Pursues::ComesOn {
                    runs: self.runs_at_range || self.rides.is_some(),
                    within: COMES_WITHIN,
                }),
            };
        }
        if d >= KEEPS.0 && !clear() {
            if walk.is_some() {
                return None;
            }
            let turn = f32::from(u16::try_from(rng.below(2 * GOES_ROUND + 1)).ok()?)
                - f32::from(u16::try_from(GOES_ROUND).ok()?);
            return Some(Pursues::GoesRound {
                to: hero + (here - hero).turned(turn),
                runs: self.runs_at_range,
                within: GOES_ROUND_WITHIN,
            });
        }
        Some(self.shoot(rng))
    }

    /// A shot (the action 5, `0x4DCB80`): the choice of its attack's clip and the factor of its
    /// speed by its chain; it decides again after it.
    fn shoot(&mut self, rng: &mut impl Dice) -> Pursues {
        self.deciding = true;
        self.shot = true;
        self.backs = 0;
        Pursues::Shoots {
            choice: rng.below(5),
            chain: self.shots.factor,
        }
    }

    /// Whether an archer `d` from the hero goes to melee (`0x4D4B70`): the hero attacking it
    /// (`targeted`) from within 1.5 times the reach (`within`), by [`melee_switch`]. The
    /// original's other conditions, its id above 16 and its `+0x1F0` not 12, hold for every
    /// creature of the game; a player's follower it refuses, for which [`Self::at_range`] gives
    /// no `targeted` (#4309).
    fn switches(
        &mut self,
        d: f32,
        targeted: bool,
        within: f32,
        rng: &mut impl Dice,
    ) -> Option<Pursues> {
        if !targeted || d > within {
            return None;
        }
        let (weapon, takes_bow) = melee_switch(self.creature, self.class, &mut |n| rng.below(n))?;
        self.takes_bow = takes_bow;
        Some(self.goes_to_melee(Some(weapon)))
    }

    /// It puts its bow away and fights in melee (the AI's state 4, deciding), with `weapon` in its
    /// right hand if it takes one: its melee decides at its next update and walks or strikes at
    /// the one after (`0x4D4B70`; docs/re/fight.md, "The decision's tick", #4308), through
    /// [`Self::takes_up`] from the next tick's, the switch coming in this tick's [`Self::pursue`].
    fn goes_to_melee(&mut self, weapon: Option<u32>) -> Pursues {
        self.ranged = false;
        self.taking_up = DECIDES_IN - 1;
        self.armed = weapon.is_some();
        self.deciding = true;
        self.backs = 0;
        self.placing = None;
        self.stepped = false;
        Pursues::ToMelee(weapon)
    }

    /// A dryad's bow taken (`0x4D4A80`): its state the ranged one, a bow of [`casts::DRYADS_BOWS`]
    /// by a coin into its left hand (#2566).
    fn takes_dryads_bow(&mut self, rng: &mut impl Dice) -> Pursues {
        let bow = casts::DRYADS_BOWS[usize::from(rng.below(2) != 0)];
        match self.takes_a_bow(rng) {
            Pursues::TakesBow(_) => Pursues::TakesBow(bow),
            other => other,
        }
    }

    /// It takes a bow again (`0x4D4A80`): `BOW_LONG` or `BOW_SHORT` by a coin ([`bow`]) in its
    /// left hand, its right hand emptied, the bit cleared, and it fights at range (the AI's state
    /// 8, deciding).
    fn takes_a_bow(&mut self, rng: &mut impl Dice) -> Pursues {
        self.takes_bow = false;
        self.ranged = true;
        self.armed = true;
        self.deciding = true;
        self.backs = 0;
        self.placing = None;
        self.stepped = false;
        Pursues::TakesBow(bow(&mut |n| rng.below(n)))
    }

    /// Whether it went to melee from its bow and takes one again ([`Self::pursue`]).
    pub fn takes_bow(&self) -> bool {
        self.takes_bow
    }

    /// Where it parts to at this tick of the world, standing at `here`, `crowded` by another in its
    /// cell (`0x544890`): unless it stays (`CreateNPC`'s tag `0x74`), has a dialogue, is a trader
    /// or fights, in one tick of 6, to a point by [`parting`]. A type that flies takes its flight
    /// to part where it stands `on_ground`, on no building's floor (`0x545D36`, #2569).
    pub fn parts(
        &mut self,
        here: Spot,
        (crowded, on_ground): (bool, bool),
        rng: &mut impl Dice,
    ) -> Option<Spot> {
        let to = (crowded
            && self.flags & STAYS == 0
            && !self.dialogue
            && !self.trader
            && !self.fighting
            && !self.deaf
            && rng.below(PARTS) == 0)
            .then(|| parting(self.home, here, rng));
        if to.is_some() && self.flies && on_ground {
            self.flying = true;
        }
        to
    }

    /// How near `other` makes it flee or step away, if at all (`0x4EF150`, #1364): a wild animal
    /// flees one within 300 and a farm animal steps away from one within 200, either from one
    /// that attacks within 800; one that attacks nothing is feared by neither where it is an
    /// animal itself, nor by a farm animal where it is a townsperson (its flag 8).
    pub fn fears(&self, other: &Fearsome) -> Option<f32> {
        let wild = self.flags & (WILD | WILD_TOO) != 0;
        let farm = !wild && self.flags & (FARM | FARM_LOOSE) != 0;
        if !(wild || farm) {
            return None;
        }
        if !other.attacks && (other.animal || (farm && other.flags & TOWNSFOLK != 0)) {
            return None;
        }
        Some(match (other.attacks, wild) {
            (true, _) => FLEE_ATTACKER,
            (false, true) => FLEE,
            (false, false) => SHY,
        })
    }

    /// The nearest that it fears at `here` among `others`, each within its distance
    /// ([`Self::fears`]), as the behaviour walks its sector's creatures (`0x4EF150`): where it
    /// stands.
    pub fn nearest_feared(
        &self,
        here: Spot,
        others: impl IntoIterator<Item = Fearsome>,
    ) -> Option<Spot> {
        others
            .into_iter()
            .filter_map(|other| {
                let distance = (other.at - here).length();
                let within = self.fears(&other)?;
                (distance < within).then_some((distance, other))
            })
            .min_by(|(a, _), (b, _)| a.total_cmp(b))
            .map(|(_, other)| other.at)
    }

    /// What it does at this tick of the world by its behaviour, awake at `here`, `crowded` or
    /// not, walking to `walking` or standing, the nearest it fears at `fear` (`behaviour`): an
    /// animal strolls in one tick of 101 ([`STROLLS`]), or at once where another shares its cell,
    /// and a guard at the same chance; a wild animal flees whatever its fearer wears, the
    /// effect 855's and set 41's terror being a swooping flyer's (docs/re/ai.md, "The flyers",
    /// #3596). An animal of a type that flies ([`Self::flies`]), on the ground outside a
    /// dungeon (`outdoors`: `+0x24` 0, not a sector of `0x63D180`), takes off ([`Self::flying`])
    /// on a stroll and on its way home, a wild one on its flight from one nearer than 200, which
    /// then carries it farther ([`take_off`]), a farm one on its step away from one nearer than
    /// 231 (`0x4EF150`, read 2026-11-08, #2250); fleeing from one farther, it walks
    /// ([`Self::gait`]).
    pub fn behaves(
        &mut self,
        here: Spot,
        fear: Option<Spot>,
        (crowded, walking, outdoors): (bool, Option<Spot>, bool),
        rng: &mut impl Dice,
    ) -> Option<(Spot, Why)> {
        // One that stays where it is made takes no behaviour (`0x4EE030`).
        if still(self.creature) {
            return None;
        }
        let strolls = rng.below(STROLLS) == 0 || (crowded && self.is_animal());
        let mut chosen = behaviour(self, here, fear, (strolls, walking), rng);
        // The animals' doings as they decide standing (`0x4F092A`, `0x4F0A5C`, `0x4F0457`,
        // `0x4F054C`, `0x4F058F`; #3424): a farm animal's step away and stroll, a wild one's
        // flight, its walk back or its stroll, and the wild one's 0 where it does none.
        if walking.is_none() {
            let why = chosen.map(|(_, why)| why);
            if self.flags & WILDS != 0 {
                self.activity = match why {
                    Some(Why::Flees) => activity::FLEES,
                    Some(Why::GoesBack | Why::Strolls) => activity::WILD_WALKS,
                    _ => activity::NONE,
                };
            } else if self.flags & FARMS != 0 {
                match why {
                    Some(Why::StepsAway) => self.activity = activity::STEPS_AWAY,
                    Some(Why::Strolls) => self.activity = activity::FARM_STROLLS,
                    _ => {}
                }
            }
        }
        if self.flies
            && outdoors
            && self.is_animal()
            && let Some((to, why)) = chosen.as_mut()
        {
            let near = |within| fear.filter(|&at| (here - at).length() < within);
            match *why {
                Why::Flees => {
                    if let Some(fear) = near(TAKES_OFF_WILD) {
                        *to = take_off(here, fear, rng);
                        self.flying = true;
                    }
                }
                Why::StepsAway => self.flying |= near(TAKES_OFF_FARM).is_some(),
                Why::Strolls | Why::GoesBack => self.flying = true,
                _ => {}
            }
        }
        chosen
    }

    /// The gait of the walk it takes for `why` by its behaviour, `outdoors` as for
    /// [`Self::behaves`]: aloft, it flies, at [`FLIES_AT`] by its pace (`0x4F75F0`); else a
    /// flight from what it fears goes at a run, but a flyer's on the ground outside a dungeon at a
    /// walk (`0x4F039B`), and the rest at a walk (`0x4EF150`).
    pub fn gait(&self, why: Why, outdoors: bool) -> Gait {
        if self.flying {
            Gait::Flies
        } else if why == Why::Flees && !(self.flies && outdoors) {
            Gait::Runs
        } else {
            Gait::Walks
        }
    }

    /// Where it steps aside to, walking at `here` under an order of its own (its AI's state and
    /// its action other than 0, which the caller tells), at the hero's look from `hero`, the
    /// hero's AI in its state 0 (`0x547070`): not hostile and within 91 of the hero, to the first
    /// of 10 points within 200 of itself that it `reaches`, where the original's look finds the
    /// point and stops the creature (docs/decisions/ai.md, "Creature walking by the standing hero
    /// steps aside").
    pub fn steps_aside(
        &self,
        here: Spot,
        hero: Spot,
        rng: &mut impl Dice,
        mut reaches: impl FnMut(Spot) -> bool,
    ) -> Option<Spot> {
        if self.hostile() || (here - hero).length() >= ASIDE_WITHIN {
            return None;
        }
        (0..ASIDE_TRIES)
            .map(|_| about(here, ASIDE, rng))
            .find(|&to| reaches(to))
    }

    /// Whether it stands where it was made (the flags `0x800` and `0x1000`, `CreateNPC`'s tags
    /// `0x43` and `0x44`), whose doing is its standing ([`activity::STANDS`], `0x4F46C9`).
    pub fn stands_by_flags(&self) -> bool {
        self.flags & STANDING != 0
    }

    /// What a townsperson that talks at a meeting shows (`0x4FC618`, `0x4FC646`): its talk, or in
    /// one case of two a topic of seven by `rand() % 7`.
    pub fn talks_of(&self, rng: &mut impl Dice) -> u16 {
        if rng.below(2) == 0 {
            activity::TOPICS + u16::try_from(rng.below(7)).unwrap_or(0)
        } else {
            activity::TALKS
        }
    }

    /// Whether it turns to the partner it meets and talks: an adult, in one case of two.
    pub fn talks_at_meeting(&self, rng: &mut impl Dice) -> bool {
        !self.is_child() && rng.below(2) == 0
    }

    /// Whether, talking at a meeting, it plays its attack's clip in place of its talk
    /// (`0x4FC490`, #2251; **hypothesis** for its sense: a slap): a woman ([`Self::woman`]), in
    /// one case of 11, its partner farther than 100 and nearer than 140 (`distance`).
    pub fn slaps(&self, distance: f32, rng: &mut impl Dice) -> bool {
        self.woman && rng.below(11) == 0 && distance > SLAPS_FROM && distance < SLAPS_TO
    }

    /// A juggler's instrument, if its hands are empty, at random (`0x4F29E2`), and whether it
    /// plays on and on: one of the flag `0x10000000`.
    pub fn juggles(&self, rng: &mut impl Dice) -> (usize, bool) {
        let instrument = usize::try_from(rng.below(4)).unwrap_or(0);
        (instrument, self.flags & JUGGLER != 0)
    }
}

/// The types whose category the items' loader sets to `0x20` as it reads `items.pak`, which holds
/// 3 for them (`0x42998D` to `0x4299A5`): the waters' crab and the three fish, `fisc_03.grn`'s
/// 166 among them, which the waters never make (`crate::spawning::CRAB`, `crate::spawning::FISH`).
const STILL: std::ops::RangeInclusive<u32> = 163..=166;

/// Whether a creature of the type `creature` stays where it is made (#967): one of the category
/// `0x20` ([`STILL`]) takes no behaviour, its AI's state 2 putting it back to idle (`0x4EE030`),
/// and its moving action stops as it starts, whoever orders the walk (`0x4F4770` at `0x4F47DA`).
/// Seen in the original: a fish stood on its cell for two minutes with the hero beside it.
pub fn still(creature: u32) -> bool {
    STILL.contains(&creature)
}

/// The flags the creature maker (`0x480D40`) gives a peaceful creature of type `creature` made
/// without flags, as a sector's fill makes them: the wild animals' to the wolves, the crows, the
/// bats, the first rabbit, the deer, the bears, the bulls and the wild boars; the farm animals'
/// to the pigs, the cows, the sheep, the horses and the chickens; none to the others, the two
/// other rabbits among them, which keep their constructor's critter bit alone
/// ([`crate::ways::constructed`]) and so take no behaviour. `CreateNPC` writes its own flags over
/// them (`0x4839F6`).
pub fn of_type(creature: u32) -> u32 {
    const WILD_TYPES: [u32; 25] = [
        512, 513, 514, 515, 516, 530, 531, 532, 533, 536, 537, 538, 540, 541, 543, 545, 567, 568,
        569, 570, 589, 590, 594, 595, 596,
    ];
    const FARM_TYPES: [u32; 25] = [
        520, 521, 522, 523, 524, 525, 526, 527, 528, 544, 550, 551, 552, 553, 554, 555, 556, 557,
        558, 560, 561, 562, 563, 565, 566,
    ];
    if WILD_TYPES.contains(&creature) {
        WILD
    } else if FARM_TYPES.contains(&creature) {
        FARM
    } else {
        0
    }
}

/// Runs a creature's timer (`+0x208` against its period `+0x204`, `0x5375C0`) on a tick: once
/// `clock` is above `period` the timer fires, taking periods off it while it stays above, so that
/// it keeps the remainder (none when that is above ten periods). Whether it fired.
fn fires(clock: &mut f32, period: f32) -> bool {
    if *clock <= period {
        return false;
    }
    while *clock > period {
        *clock -= period;
        if *clock > period * 10.0 {
            *clock = 0.0;
        }
    }
    true
}

/// The hero's look about, every 0.3 s (`0x547070`), its timer's: the time gathered toward the
/// next look.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look(f32);

impl Look {
    /// Whether the hero looks in a tick of `dt` seconds: at the first tick that takes its timer
    /// above 0.3 s, which keeps what is above, so that the looks come 2 or 3 ticks apart (#617).
    pub fn looks(&mut self, dt: f32) -> bool {
        self.0 += dt;
        fires(&mut self.0, LOOK_EVERY)
    }
}

/// What a creature senses as it thinks ([`Mind::think`]): the time step in seconds; whether the
/// hero looked in this tick with the creature in the 3 × 3 sectors about it; where the creature
/// and the hero stand; whether the hero moves; whether the creature takes on the hero by the test
/// of the levels (`fight::takes_on`); whether it walks; and the creatures of its sector that it
/// may take for its foe instead of the hero, those that fight, of another side than its own,
/// alive and hostile to it (`0x54338B`); and the hero's list of hostiles but itself, each as a
/// foe and as the Underworld's pairs see it, with its own distance from the hero where it is in
/// the list, else the first's ([`underworld_foe`], #2905).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Senses<'a> {
    pub dt: f32,
    pub seen: bool,
    pub here: Spot,
    pub hero: Spot,
    pub hero_moves: bool,
    pub takes_on: bool,
    pub walking: bool,
    /// Whether it slides from a knockback (`+0x200` bit `0x20000`), which holds it on
    /// ([`Mind::knocked`]).
    pub sliding: bool,
    /// Whether it is in a throw's flight (`+0x14` bit `0x100000`), through which its timer counts
    /// no time ([`Mind::run_timer`]).
    pub flight: bool,
    /// The hero's size ([`size`]), of which and the creature's the reach is the mean.
    pub hero_size: u32,
    pub foes: &'a [Foe],
    pub listed: &'a [(Foe, Listed)],
    pub own: f32,
}

/// A creature that an idle hostile creature may take for its foe ([`Senses::foes`]): where it
/// stands, whether the creature takes it on by the test of the levels, its own level against the
/// foe's (`fight::takes_on`, `0x542B20`), and its size ([`size`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foe {
    pub at: Spot,
    pub takes_on: bool,
    pub size: u32,
}

/// What a creature's thought makes it do this tick ([`Mind::think`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thought {
    /// It walks home, to this point.
    pub home: Option<Spot>,
    /// It comes at its target (the AI's state 4), and raises its group's alarm.
    pub attacks: bool,
    pub alarm: bool,
    /// Its target, the index of a creature of [`Senses::foes`], or `None` for the hero.
    pub foe: Option<usize>,
    /// The idle action's step: the point it walks to, its home for one of an `Enter` function.
    pub step: Option<Spot>,
    /// The idle action's fidget: the clip it plays once where it stands.
    pub fidget: Option<Fidget>,
    /// It goes for the door in its way that its thought found (the AI's state 1).
    pub door: bool,
}

/// The clip of an idle creature's fidget (`0x54EA30`): one of its model's `*_FUN_IDLE_*`, the
/// slot given, or its attack's, its action 4's first slot (`0x5467A0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fidget {
    Fun(u16),
    Attack,
}

/// The first of the fidgets' slots, `*_FUN_IDLE_*`, and how many they are (180 to 192).
pub const FUN_SLOTS: u16 = 180;
pub const FUN_COUNT: u16 = 13;

/// What the idle action makes a creature do ([`idle_action`]): a step to a point, or a fidget.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Idle {
    Step(Spot),
    Fidget(Fidget),
}

/// What the idle action makes a creature at `here` do (`0x54EA30`): nothing, before its rolls,
/// for a creature riding ([`Mind::rides`], its mount `+0x1EC`, `0x54EA53`) and for a black horse
/// (`0x54EA61`, #4319); else in one case of ten it fidgets ([`fidget`]), else in one case of four
/// it steps: within 150 along each axis, or home in one case of four, for a creature of an `Init`
/// function or the start script; its place turned about the hero by −30° to +30°, for one of an
/// `Enter` function; `None` otherwise.
fn idle_action(mind: &Mind, here: Spot, hero: Spot, rng: &mut impl Dice) -> Option<Idle> {
    if mind.rides.is_some() || mind.creature == BLACK_HORSE {
        return None;
    }
    if rng.below(10) == 0 {
        return Some(Idle::Fidget(fidget(mind.fun, rng)));
    }
    if rng.below(4) != 0 {
        return None;
    }
    if mind.enter {
        let degrees = f32::from(u16::try_from(rng.below(61)).ok()?) - 30.0;
        return Some(Idle::Step(hero + (here - hero).turned(degrees)));
    }
    if rng.below(4) == 0 {
        return Some(Idle::Step(mind.home));
    }
    Some(Idle::Step(about(here, STEP, rng)))
}

/// The clip of a fidget (`0x54EA30`, read 2026-11-07 for #1364): in one case of two the model's
/// `*_FUN_IDLE_*` slots that it has (`fun`, bit `i` the slot `180 + i`, `+0xF8`) are tried in
/// turn, each taken in one case of two, the first taken played; else, or where none is taken,
/// its attack's clip.
fn fidget(fun: u16, rng: &mut impl Dice) -> Fidget {
    if rng.below(2) == 0 {
        for i in 0..FUN_COUNT {
            if fun & (1 << i) != 0 && rng.below(2) != 0 {
                return Fidget::Fun(FUN_SLOTS + i);
            }
        }
    }
    Fidget::Attack
}

/// What a creature fighting the hero sees ([`Mind::pursue`]): where it and the hero stand, its
/// walk if it walks, whether it strikes, its health and its most if it has one, and where it
/// stands in the hero's list of hostiles if it is in it (`0xAD3CE0`,
/// nearest first, docs/re/motions.md, "The fight stance"): its index, 0 the nearest, and where
/// the nearest stands; and whether the hero attacks it, the creature the hero's attack's target
/// (`0x4D4B70`: the target's AI's state 4 or 8 with it as its target, or the target's strike or
/// shot at it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pursuit {
    pub here: Spot,
    pub hero: Spot,
    pub walk: Option<Walking>,
    pub striking: bool,
    pub health: Option<(u32, u32)>,
    /// Whether its target makes an art or a spell, which refuses its flight ([`flees`]).
    pub target_makes: bool,
    pub listed: Option<(usize, Spot)>,
    pub targeted: bool,
    /// The hero's size ([`size`]), of which and the creature's the reach is the mean.
    pub hero_size: u32,
    /// Whether it stands on the ground outside a dungeon (`+0x24` 0, not a sector of
    /// `0x63D180`), where a crow fleeing wounded takes off.
    pub outdoors: bool,
    /// Whether its target strikes it down as it would flee wounded: the hero of set 58's six
    /// pieces ([`crate::set_bonuses::STRIKES_FLEEING`]) by the levels ([`struck_down`]).
    pub strikes_down: bool,
    /// Whether its target stands on its own level, the layer and the floor (`0x4E1DE8`–`0x4E1E12`):
    /// the melee's decision strikes it only so, and else comes on, its way through the door
    /// (docs/re/fight.md, "Across a building's levels", #3852).
    pub levels_meet: bool,
    /// Whether a straight way leads to its target that the creatures on it block but the target
    /// (`0x4FCC80`, its flag 0), which the dash's type alone asks ([`DASHER`], #4133).
    pub way: bool,
    /// Where its target is a player's hero held by a knock-back (`+0x200` bit `0x40000`), the
    /// chance in 1,000 at a tick that it stands off from it (`SleepIdleSetIdleChance`,
    /// [`crate::fight::Rules::stands_off`], #4147).
    pub held: Option<u32>,
    /// Whether it is a player's follower, its master the hero (`+0x251` from 1 to 16), the flag
    /// 4's followers, the summoned and the raised among them: its bow sends it to no melee
    /// (`0x4D4BFC`–`0x4D4C06`), and its shot ends no fight (docs/re/fight.md, "A player's
    /// follower at range", #4309).
    pub hired: bool,
}

/// The types whose models have the slot 179 (`*_FLY_LOOP`), of the flying types the crows alone
/// (docs/re/ai.md, "The flyers"), which take off as they flee wounded (`0x4E1336`).
const FLY_LOOP: [u32; 3] = [513, 589, 590];

/// The order of a hold at the hero, the stone or the plant cage: turned where its set 52 turns
/// it ([`casts::turned_hold`], #3437), else cast at the hero.
fn hold(spell: u16, uncaged: bool, rng: &mut impl Dice) -> Pursues {
    match casts::turned_hold(uncaged, rng) {
        Some(onto) => Pursues::HoldsTurned { spell, onto },
        None => Pursues::Casts { spell, variant: 0 },
    }
}

/// What a caster sees beyond its [`Pursuit`] ([`Mind::cast`], #1852).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CastSight {
    /// The real clock's seconds, which a caster's deadline counts (`0x6413E0`).
    pub now: f64,
    /// Whether its target is the hero, the hero's level and whether the hero is held already.
    pub at_hero: bool,
    pub hero_level: u32,
    pub held: bool,
    /// Whether its target answers the query `0x4F` (set 52's six pieces), by which a hold at it
    /// may be turned ([`casts::turned_hold`], #3437).
    pub uncaged: bool,
    /// Whether it is a boss or a champion.
    pub elite: bool,
    /// The hero's hostiles of the marks 8 and `0x200` fighting hand to hand (`0x4D4670`).
    pub hostiles: u32,
    /// Whether the hero has more than one hostile, and whether it is the nearest of them.
    pub crowded: bool,
    pub nearest: bool,
    /// A magician's: its script's spell (`+0x2B6`, the tag `0x67`; 0 for none), and whether the
    /// hero's health is under a third of its most.
    pub scripted: u16,
    pub hero_low: bool,
    /// The living creatures that its summons made (its list `+0x39C`; **hypothesis**: those that
    /// a creature's summon makes, which it does not hire), by which a summon becomes another.
    pub followers: u32,
    /// A magician's friends within [`casts::FRIENDS_WITHIN`]: whether one is wounded
    /// ([`casts::wounded`]), and whether one fights.
    pub friends: (bool, bool),
    /// Its id, of which a hornet's flank and the queen's circle take its parity and its low bits
    /// (the original's object manager's; the game's stand-in its home cell's coordinates' sum,
    /// docs/decisions/ai.md, "The guards' torches").
    pub id: u32,
    /// The other hornets of the mark `0x20F` in the hero's list of hostiles: how many, and whether
    /// one strikes (its action 3, 5 or 10, `0x4D8A4A`); and whether another hornet of the three
    /// lives there ([`casts::HORNETS`], `0x4DABB0`).
    pub hornets: (u32, bool),
    pub hornet_lives: bool,
    /// Whether its target holds a ranged weapon in a hand (`0x54A2A0`) or is the Mage (the type 3),
    /// by which a creature of the mark 4 takes its special in the third decision too
    /// ([`casts::mark_4_special`], #3263).
    pub ranged_target: bool,
    /// How many the hero's list of hostiles holds (`0xAD3BC8`), which a boss's keep-back weighs
    /// ([`Mind::keeps_back`]).
    pub listed: u32,
    /// The game's difficulty, which the specials' rolls take ([`casts::special_passes`]).
    pub difficulty: Difficulty,
    /// Another Fetzer (202, 344) of the hero's list that fights the hero, and whether the hero
    /// attacks it, which a Fetzer's choice of its phase weighs (`0x4D9A62`, #2568).
    pub fetzer: Option<bool>,
    /// A brain-footer's strength against the hero by the levels ([`casts::stare_strength`]),
    /// none where it is too weak to stare (#2567).
    pub stare: Option<f32>,
    /// The size of the second of the other members of its group that strike (their action 3 or
    /// their art's), none where fewer strike (`0x4D8E3F`, #2565).
    pub group_strike: Option<u32>,
    /// Whether its right hand holds an item (slot 13, `0x4EB870(13)`), which a minimummy throws
    /// (#2575).
    pub armed: bool,
    /// A dryad's point to leap to near its target, of the search a decision makes
    /// ([`casts::leap_point`], #2566), none where none fits or it is no dryad of `0x20E` near.
    pub leap: Option<Spot>,
}

/// A hornet's flank (`0x4D89F2`, #2562): the point `50·((id & 3) + 8)` from the hero at `hero`
/// along the line from the hero to the hornet at `here`, turned 45° one way for an odd `id` and
/// the other way for an even one.
fn flank(here: Spot, hero: Spot, id: u32) -> Spot {
    let steps = u8::try_from(id % 4 + casts::FLANK_STEPS).unwrap_or(u8::MAX);
    let r = casts::FLANK_STEP * f32::from(steps);
    let turn = if id % 2 == 1 {
        casts::FLANK_TURN
    } else {
        -casts::FLANK_TURN
    };
    hero + ((here - hero).unit() * r).turned(turn)
}

/// The queen's circle (`0x4DAB44`, #2562): the point [`casts::QUEEN_CIRCLE`] from the hero at
/// `hero` at the queen's own angle from it turned by [`casts::QUEEN_TURN`] rad, one way for an odd
/// `id` and the other way for an even one.
fn circle(here: Spot, hero: Spot, id: u32) -> Spot {
    let turn = casts::QUEEN_TURN.to_degrees();
    let turn = if id % 2 == 1 { turn } else { -turn };
    hero + ((here - hero).unit() * casts::QUEEN_CIRCLE).turned(turn)
}

/// The points a larva at `here` tries to hide at, from the angle `from` in degrees
/// ([`Pursues::Hides`]): [`casts::HIDE_TRIES`] points [`casts::HIDES_AT`] from it,
/// [`casts::HIDE_STEP`] degrees apart.
pub fn hiding_points(here: Spot, from: u32) -> impl Iterator<Item = Spot> {
    (0..casts::HIDE_TRIES).map(move |k| {
        let k = f32::from(u16::try_from(k).unwrap_or(0));
        let from = f32::from(u16::try_from(from).unwrap_or(0));
        let degrees = (from + casts::HIDE_STEP * k).to_radians();
        here + Spot::new(degrees.cos(), degrees.sin()) * casts::HIDES_AT
    })
}

/// The place about the hero at `hero` of a creature at `here` that is the `index`-th of the
/// hero's list of hostiles, from 0, whose first stands at `first` (`0x4E1404`, `0x4E224E`): for
/// the second, third and fourth, nearer than `R − 15` to the first, the point `R − 15` from the
/// hero along the world's `+x`, `−y` and `+y`, the grid's axes, `R` the reach `reach`; `None`
/// for any other.
pub fn place(here: Spot, hero: Spot, (index, first): (usize, Spot), reach: f32) -> Option<Spot> {
    let along = *PLACES.get(index.checked_sub(1)?)?;
    ((here - first).length() < reach - BAND).then(|| hero + along * (reach - BAND))
}

/// The size of a creature of type `creature` (`0x4DBC60`, docs/re/fight.md, #642), `armed`
/// whether it holds something of a class other than 0 (`0x546F80(0)`): 70 for the Wood Elf, the
/// Vampiress by day and 333; 80, or 110 armed, for the Dark Elf and the types 274 to 303; 100 for
/// the Seraphim and others; 120 for the Gladiator and others; up to 480 for the great beasts;
/// [`SIZE`] for the Mage, the Vampiress by night, the Dwarf, the Daemon and every type without
/// one of its own.
pub fn size(creature: u32, armed: bool) -> u32 {
    match creature {
        5 | 6 | 333 => 70,
        4 | 274..=303 if armed => 110,
        4 | 274..=303 => 80,
        1 | 32..=34 | 38 | 45 | 48..=51 | 192 | 316 | 699 => 100,
        259 => 110,
        2 | 37 | 44 | 182 | 188 | 194 | 260 | 307 | 308 | 315 | 322 | 670 | 671 | 689 | 690 => 120,
        190 | 193 | 348 => 170,
        187 | 202..=208 | 253..=255 | 344 | 350..=352 | 359 => 200,
        183 => 300,
        55 => 420,
        52 | 74 | 88 | 100..=103 => 480,
        _ => SIZE,
    }
}

/// The share of its rate at which a strike's clip plays, of a creature of the type `creature`
/// holding what is of the class `class`, where `opens` the strike begins its attack (the attack
/// action's sub-state 0) rather than chaining onto one: the Dwarf's with a weapon of the class 2
/// at 0.65, every other at its whole rate (`0x4E5229`–`0x4E5252`, the float `0x890F50`;
/// docs/re/fight.md, "Melee: the AI's state 4", #3353).
pub fn strike_clip_share(creature: u32, class: u8, opens: bool) -> f32 {
    if opens && creature == crate::horses::DWARF && class == 2 {
        0.65
    } else {
        1.0
    }
}

/// The reach of two creatures of the sizes `size` and `other` ([`size`]): their mean, in whole
/// units (`0x4DBC60`).
pub fn reach(size: u32, other: u32) -> u32 {
    (size + other) / 2
}

/// The reach of two creatures of the sizes `size` and `other` ([`reach`]) as a distance.
pub fn reach_f32(size: u32, other: u32) -> f32 {
    units(reach(size, other))
}

/// A whole number of world units, a reach, as a distance.
fn units(value: u32) -> f32 {
    f32::from(u16::try_from(value).unwrap_or(u16::MAX))
}

/// A creature's walk: its target, whether it comes on at the hero (a walk of
/// [`Pursues::ComesOn`], which follows the hero as it moves) rather than fleeing, stepping back
/// or going about, and whether it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walking {
    pub target: Spot,
    pub comes_on: bool,
    pub runs: bool,
}

/// What a creature fighting the hero does next ([`Mind::pursue`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pursues {
    /// Too far from the hero, it leaves the fight.
    GivesUp,
    /// Wounded, it runs to the point.
    Flees(Spot),
    /// Wounded, it would flee, but its target, the hero of set 58, strikes it down: it stops
    /// what it does and takes the hero's sure strike of [`STRUCK_DOWN`] (`0x4E1095`–`0x4E115A`).
    StruckDown,
    /// It comes on at the hero, at a run or not, and stops within `within` of it.
    ComesOn { runs: bool, within: f32 },
    /// A riding black rider, or the hornet hunter, charges the hero at a run, the rider again
    /// with the effect 24 (#2288, #2562).
    Charges { to: Spot, again: bool },
    /// It strikes the hero in passing and rides on to the point (#2288).
    Passes { to: Spot },
    /// A swooping flyer flies to the point, striking its target first where `strikes`: its
    /// pass's strike as it flies on beyond it, or its turn back ([`Swoop`], #3589).
    Swoops { to: Spot, strikes: bool },
    /// It rides another leg of its charge away to the point (#2288).
    RidesAway { to: Spot },
    /// Too near the hero, it steps back to the point, walking backwards (`+0x200` bit `0x800`,
    /// `0x4E20DC`–`0x4E2102`; docs/re/movement.md, "The walk backwards").
    StepsBack(Spot),
    /// Of the heroes' class, moving nearer than its band to its target, it strikes at once by
    /// the choice of its attack's clip, as [`Pursues::Strikes`] does, and sends its target an
    /// order to walk to the point ([`push_off`], `0x4E4589`–`0x4E4672`, #4156).
    Pushes { to: Spot, choice: Option<u32> },
    /// Too far from home, it walks home and leaves the fight ([`Mind::leash`], which the caller
    /// asks).
    GoesBack,
    /// In the band, turned to the hero, it strikes by the choice of its attack's clip (one of
    /// five), unless it strikes already.
    Strikes(Option<u32>),
    /// A caster casts its spell of the variant at its target (#1852, [`Mind::cast`]).
    Casts { spell: u16, variant: u8 },
    /// A caster's hold at the hero, the stone or the plant cage, that the hero's set 52 turns
    /// onto another ([`casts::turned_hold`], #3437): cast toward the hero still, it holds `onto`.
    HoldsTurned { spell: u16, onto: casts::Turned },
    /// A caster stands facing its target, or walks on.
    Faces,
    /// A caster walks to the point of its band.
    KeepsBand(Spot),
    /// A caster goes to the point about its target, at a run or not.
    Strolls(Spot, bool),
    /// A caster blinks away from its target (the black magician 10's, #1855): to the first of
    /// [`casts::BLINK_TRIES`] points about it ([`casts::blink_try`]) that a straight way reaches.
    Blinks,
    /// The type 56 dashes a tick on at its target ([`dash_line`], #4133).
    Dashes,
    /// The type 56's dash reaches its target: a plain strike with no clip, the knock-back of
    /// [`DASH_KNOCKBACK`] and the green sparks at its target (`0x4E166B`–`0x4E1716`, #4133).
    DashStrikes,
    /// It stands off from its target, a player's hero held by a knock-back (#4147).
    StandsOff,
    /// It makes the weapon art `art` at its target, as a special orders it (the AI's state 11,
    /// #2564).
    MakesArt { art: u16 },
    /// A brain-footer stares at its target of the strength `strength` and stops (#2567).
    Stares { strength: f32 },
    /// A minimummy blinks to the point, a battle fog where it leaves and where it lands (#2565).
    BlinksTo(Spot),
    /// A minimummy takes a dagger ([`casts::DAGGER`]) into its empty right hand (#2575).
    TakesDagger,
    /// A minimummy throws the dagger in its hand at its target by the Gladiator's hurled blades,
    /// and `more` after it, each taken anew (#2575).
    ThrowsDaggers { more: u8 },
    /// A dryad leaps to the point by the art 1003 (#2566).
    Leaps(Spot),
    /// A larva hides from its target (#2562): it runs to the first of [`casts::HIDE_TRIES`] points
    /// [`casts::HIDES_AT`] from it, from the angle `from` in degrees by [`casts::HIDE_STEP`], that
    /// it may stand on, with no straight line from its target and a path to it; with none it
    /// decides again ([`Mind::hides_nowhere`]).
    Hides { from: u32 },
    /// The dryad druid blinks to the point about its target and sets thorns about the target
    /// ([`casts::druid_thorns`] of its level), where it may stand there (#1883).
    DruidBlinks { to: Spot, level: u32 },
    /// At range, too near the hero, it backs off to the point, at a run or not, at a walk
    /// backwards in one case of two (docs/re/movement.md, "The walk backwards").
    BacksOff {
        to: Spot,
        runs: bool,
        backwards: bool,
    },
    /// At range, without a straight line to the hero, it goes round to the point, at a run or
    /// not, stopping within `within` of it.
    GoesRound { to: Spot, runs: bool, within: f32 },
    /// At range, it stops, turns to the hero and shoots by the choice of its attack's clip (one
    /// of five), at its attack speed times `chain`.
    Shoots { choice: u32, chain: f32 },
    /// In melee, it walks to its place about the hero for a tick, at a run or not, stopping
    /// within `within` of it.
    TakesPlace { to: Spot, runs: bool, within: f32 },
    /// At range, it puts away the bow of its left hand and fights in melee, with this weapon in
    /// its right hand (`0x4D4B70`), or with none, one of class 5 near the hero (`0x4DBFC0`).
    ToMelee(Option<u32>),
    /// In melee, it puts away what its right hand holds, takes this bow in its left hand and
    /// fights at range (`0x4D4A80`).
    TakesBow(u32),
}

/// What a creature fighting in melee does that comes on at the hero without a straight line to
/// it ([`Mind::blocked`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// A way leads to the hero: it comes on.
    ComesOn,
    /// It leaves the fight for the door in its way.
    Door,
    /// No way, no door: it leaves the fight.
    GivesUp,
}

/// A door as a creature in its way sees it (`0x4D4800`): the door, where it stands, its layer (0
/// the ground, else a building's floor), whether it is open (its trigger's bit 0), barred (bit
/// 15, which keeps it from opening) and marked by a hero (its flags' bit `0x2000`, which the
/// door's handler sets at a hero's turn, `0x44BCD0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DoorSeen<T> {
    pub door: T,
    pub at: Spot,
    pub layer: i32,
    pub open: bool,
    pub barred: bool,
    pub marked: bool,
}

/// Whether a creature's layer and a door's meet (`0x4D4800`, `0x53A170`): the same, or the ground
/// and the first floor either way.
pub fn meets(creature: i32, door: i32) -> bool {
    creature == door || matches!((creature, door), (0 | 1, 0 | 1))
}

/// The door in the way of a creature at `here` on `layer`, of its sector's `doors` (`0x4D4800`):
/// the nearest, straight from it, that is closed, not barred and marked by a hero, on its layer
/// or on the ground and the first floor either way; so a creature goes only for a closed door
/// that a hero has opened or closed before.
pub fn door_in_the_way<T>(
    here: Spot,
    layer: i32,
    doors: impl IntoIterator<Item = DoorSeen<T>>,
) -> Option<T> {
    doors
        .into_iter()
        .filter(|door| !door.open && !door.barred && door.marked && meets(layer, door.layer))
        .map(|door| ((door.at - here).length(), door.door))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, door)| door)
}

/// Whether a rider goes for a door of the type `door` in its way (`0x53A170`, a creature of
/// `+0x200` bit 4, a rider in the saddle; #2293): the 19 gates, palisades, fences and cages
/// among the door types, 5674, 5676 to 5679, 5740 to 5750 and 5756 to 5758; before another door
/// it takes its mount (`+0x1EC`) for its target instead, which gets it off its horse.
pub fn rides_through(door: u32) -> bool {
    matches!(door, 5674 | 5676..=5679 | 5740..=5750 | 5756..=5758)
}

/// Whether a creature that went for a door, standing at `here` on `layer`, opens it, at `door`
/// on `door_layer` (`0x53A170`): within 300 of it, on its layer or the ground and the first floor
/// either way.
pub fn opens(here: Spot, layer: i32, door: Spot, door_layer: i32) -> bool {
    (door - here).length() <= OPENS_WITHIN && meets(layer, door_layer)
}

/// The switch to melee of an archer of type `creature` and class `class` whose target attacks it
/// from near (`0x4D4B70`), by the rolls of `roll`, each a number below its argument as the
/// original's `rand() % n`, in the original's order: in one case of two it goes, else `None`;
/// its weapon `SWORD` in one case of four, else `DAGGER` in one of three, else `STREITKOLBEN` or
/// `SWORD_BASTARD` by a coin; and whether it takes the bit back by which it takes a bow again, in
/// three cases of four, never for one of class 5 but the black rider, and for the goblin warrior
/// only in one case of three of those.
fn melee_switch(
    creature: u32,
    class: u8,
    roll: &mut impl FnMut(u32) -> u32,
) -> Option<(u32, bool)> {
    if roll(2) == 0 {
        return None;
    }
    let weapon = if roll(4) == 0 {
        SWORD
    } else if roll(3) == 0 {
        DAGGER
    } else if roll(2) != 0 {
        STREITKOLBEN
    } else {
        SWORD_BASTARD
    };
    let takes_bow = (class != 5 || creature == BLACK_RIDER)
        && (creature != GOBLIN_WARRIOR || roll(3) == 1)
        && roll(4) != 0;
    Some((weapon, takes_bow))
}

/// The bow a creature takes again (`0x4D4A80`), by the roll of `roll` as [`melee_switch`]'s:
/// `BOW_LONG` or `BOW_SHORT` by a coin.
fn bow(roll: &mut impl FnMut(u32) -> u32) -> u32 {
    if roll(2) != 0 { BOW_LONG } else { BOW_SHORT }
}

/// The fixed damages of the four kinds of the sure strike by which the hero of set 58 strikes
/// down a creature that would flee it (`0x4E10A1`–`0x4E10DE`: the record's first word 255, its
/// hit's kind and word `0xFF`, which the strike's resolution takes for an attack of 100,000,
/// `0x56D0A5`).
pub const STRUCK_DOWN: [f32; 4] = [255.0, 0.0, 0.0, 0.0];

/// Whether the hero of set 58's six pieces, of level `hero_level`, strikes down a creature of
/// `level` on bronze's scale (`level_on_bronze`, `fight::Rules::on_bronze`, `0x5522D0`) that would
/// flee it wounded (`0x4E1061`–`0x4E108F`): the hero's level and twice the difficulty's index,
/// and 2, at least the creature's.
pub fn struck_down(hero_level: u32, difficulty: Difficulty, level_on_bronze: u32) -> bool {
    let d = u32::try_from(difficulty.index()).unwrap_or(0);
    hero_level + 2 * d + 2 >= level_on_bronze
}

/// How far beyond the hero a target of its attack stands for set 60's cages (`0x4E073F`, the
/// distance above 200), how many cages hold it, and the plant cage's level they hold by
/// (`0x4E07F4`–`0x4E09D1`: ten objects 849 by the event `0x49` of the spell 40's record at the
/// level 2).
pub const BINDS_BEYOND: f32 = 200.0;
pub const BIND_CAGES: u32 = 10;
pub const BIND_LEVEL: u32 = 2;

/// The marks of the casters among a target that set 60 cages (`0x4E07DD`: the mark's bits
/// `0x25`).
const BINDS_MARKS: u16 = 0x25;

/// Whether set 60's cages take a target: a ranged fighter, with a bow or a crossbow in a hand
/// (`ranged`, `0x54A2A0`), a creature of type `creature` whose mark has a bit of
/// [`BINDS_MARKS`] ([`casts::mark`]), or a magician of a script's spell (`spell`, `+0x2B6`).
pub fn bindable(ranged: bool, creature: u32, spell: u8) -> bool {
    ranged || casts::mark(creature) & BINDS_MARKS != 0 || spell != 0
}

/// The per cent of the attacks of the hero of set 60's flag ([`crate::set_bonuses::BINDS`]) that
/// cage their target: `⌊30·D⌋`, 30 on bronze to 70 on niobium (`0x4E074A`–`0x4E07A5`, the float
/// 30 at `0x890F18`).
pub fn bind_chance(difficulty: Difficulty) -> u32 {
    crate::fight::whole_part(30.0 * crate::set_bonuses::factor(difficulty))
}

/// Whether the hero of set 60's flag cages the target of an attack it starts in melee (the AI's
/// state 4, its sub-state 0, `0x4E06FD`): the target farther than [`BINDS_BEYOND`] and
/// [`bindable`], and `roll` (`rand() % 100`) below [`bind_chance`].
pub fn binds(distance: f32, bindable: bool, roll: u32, difficulty: Difficulty) -> bool {
    distance > BINDS_BEYOND && bindable && roll < bind_chance(difficulty)
}

/// Whether a creature fighting the hero flees (`0x4E0300`): at a third of its `health`'s most or
/// less, within 199 of the hero, not of the classes 1 and 5, not fled yet in this fight, while
/// its target makes no art nor spell (`makes`: its AI's state 11 or 6, or its action 4 or 8 to
/// 15, `0x4E0FB0`–`0x4E1020`; a plain strike, the action 3, refuses none, #2497), in one case of
/// eight a tick (`roll` of 0 to 7, `rand() & 7` at `0x4E0F67`).
fn flees((current, most): (u32, u32), distance: f32, mind: &Mind, makes: bool, roll: u32) -> bool {
    current * 3 <= most
        && distance <= FLEES_WITHIN
        && !matches!(mind.class, 1 | 5)
        && !mind.fled
        && !makes
        && roll == 0
}

/// Where a struck creature at `here` runs off to from its target at `from` (the flight's order
/// `0x539F60(0)`, [`Mind::runs_off_struck`]; docs/re/ai.md, "Foes among the creatures"): 700
/// beyond its place along the line from its target where it stands 10 to 1,000 off, else a point
/// within 400 of itself along each axis (`rand() % 801 − 400`).
pub fn runs_off(here: Spot, from: Spot, rng: &mut impl Dice) -> Spot {
    let away = here - from;
    if (RUNS_OFF_ALONG.0..=RUNS_OFF_ALONG.1).contains(&away.length()) {
        here + away.unit() * RUNS_OFF_FOR
    } else {
        about(here, RUNS_OFF_ABOUT, rng)
    }
}

/// A point within `within` of `at` along each axis, at random.
fn about(at: Spot, within: i32, rng: &mut impl Dice) -> Spot {
    let mut offset = || {
        let span = u32::try_from(2 * within + 1).unwrap_or(1);
        let d = i32::try_from(rng.below(span)).unwrap_or(within) - within;
        f32::from(i16::try_from(d).unwrap_or(0))
    };
    at + Spot::new(offset(), offset())
}

/// Why a creature walks by itself: it flees at a run, steps away, goes back home or to its post,
/// strolls, parts from another in its cell, or steps out of the hero's way; a townsperson visits
/// an animal, goes home, takes a partner, follows it, steps off from it or meets it, trades,
/// plays, gathers about another at play, goes in or out by a door, wanders, is put into a house
/// or juggles; a hostile creature attacks the hero or gives up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Flees,
    StepsAway,
    GoesBack,
    Strolls,
    Parts,
    StepsAside,
    Visits,
    GoesHome,
    TakesPartner,
    Follows,
    StepsOff,
    Meets,
    Trades,
    Plays,
    Gathers,
    GoesIn,
    GoesOut,
    Wanders,
    PutIn,
    Juggles,
    Attacks,
    GivesUp,
}

/// A townsperson's roll of 26 (`0x4F22F0`): a child always rolls 20, a juggler of `0x10000000`
/// always 9, one of the jugglers' types 9 in one case of six, and anyone else's 9 counts as 10.
pub fn roll(mind: &Mind, rng: &mut impl Dice) -> u32 {
    if mind.is_child() {
        return 20;
    }
    let roll = rng.below(26);
    if mind.flags & JUGGLER != 0 || (JUGGLERS.contains(&mind.creature) && rng.below(6) == 0) {
        9
    } else if roll == 9 {
        10
    } else {
        roll
    }
}

/// What a townsperson decides by day, by its roll (`0x4F22F0`), about the creatures `T` near it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision<T> {
    /// It walks to the animal, which it does not go to next.
    Visits(T),
    /// It walks home.
    GoesHome,
    /// It takes the human for its partner, and walks home if `true`.
    Partner(T, bool),
    /// It walks to the trader and talks there.
    Trade(T),
    /// A child's play ([`child`]).
    Child,
    /// It goes into the nearest house.
    House,
    /// A juggler plays its instrument.
    Juggle,
    Stop,
}

/// A townsperson's doings (`+0x261`; docs/re/interface.md, "The labels on Alt"), written by the
/// townsfolk's behaviour (`0x4EF150`) and the meetings (`0x4FC490`) as they take one up; the
/// animals' (22 to 25) and the fields' (28, 29) are not followed, a visit's barbecue (19) and the
/// doors' retries (20, 21, 27) neither.
pub mod activity {
    /// None: its roll stopped (`0x4F31E5`), or a meeting starts (`0x4FC4DA`).
    pub const NONE: u16 = 0;
    /// It follows its partner (`0x4EF188`).
    pub const FOLLOWS: u16 = 1;
    /// It talks at a meeting, or listens (`0x4FC618`, `0x4FC650`).
    pub const TALKS: u16 = 2;
    pub const LISTENS: u16 = 3;
    /// A guard with a foe within 500, and one on its post (`0x4EFB31`, `0x4EFB03`).
    pub const FIGHTS: u16 = 4;
    pub const GUARDS: u16 = 5;
    /// A creature that stands (the flags `0x800` and `0x1000`, `0x4F46C9`).
    pub const STANDS: u16 = 6;
    /// The evening's way taken, 1 more before the Daemon (`0x4F0F72`).
    pub const SLEEPS: u16 = 7;
    /// Outdoors, on its way to a door, 1 more before the Daemon (`0x4F1037`).
    pub const TO_DOOR: u16 = 9;
    /// A walk about: within 400 of itself, and 1 more away from a danger (`0x4F2FEB`,
    /// `0x4F1875`).
    pub const WALKS: u16 = 11;
    /// Indoors by the evening's way (`0x4F1AAB`).
    pub const NERVOUS: u16 = 13;
    /// It leaves the house by day (`0x4F1B49`).
    pub const GOES_OUT: u16 = 14;
    /// It takes a partner (`0x4F237A`), walks to an animal (`0x4F2439`), walks home
    /// (`0x4F25EC`), goes into a house (`0x4F2603`) or visits a trader (`0x4F29D4`).
    pub const ROMANCE: u16 = 15;
    pub const ANIMAL: u16 = 16;
    pub const GOES_HOME: u16 = 18;
    /// A farm animal steps away from a creature, and strolls about home (`0x4F092A`,
    /// `0x4F0A5C`; #3424).
    pub const STEPS_AWAY: u16 = 22;
    pub const FARM_STROLLS: u16 = 23;
    /// A wild animal flees, and walks back home or strolls about it (`0x4F0457`, `0x4F054C`).
    pub const FLEES: u16 = 24;
    pub const WILD_WALKS: u16 = 25;
    pub const GOES_IN: u16 = 26;
    /// A townsperson whose roll stops by a door's point walks off (`0x4F332F`, #3424).
    pub const WALKS_OFF: u16 = 27;
    pub const TRADER: u16 = 37;
    /// The first of the meetings' seven topics (`0x4FC646`).
    pub const TOPICS: u16 = 30;
    /// A slap at a meeting, and its partner's (`0x4FC75E`, #2251).
    pub const SLAPS: u16 = 35;
    pub const SLAPPED: u16 = 30;
}

/// The icon of each doing ([`activity`], the table at `0x959830`), its index past the table's
/// 38 none.
const ACTIVITY_ICONS: [u8; 38] = [
    0, 0x5A, 0x40, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F, 0x50, 0x50, 0x51, 0x50, 0x52,
    0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x50, 0x50, 0x50, 0x50, 0x54, 0x50, 0x59, 0x59, 0x41, 0x42,
    0x43, 0x44, 0x45, 0x46, 0x47, 0x21,
];

/// The flags of the creatures that show their doings' icons (`0x1006DCF8` of `+0x1F4`): the
/// townsfolk, the jugglers, the guards and those that stand.
const SHOWS_DOINGS: u32 = 0x1006_DCF8;
/// The flags of the creatures that stand (`CreateNPC`'s tags `0x43` and `0x44`).
const STANDING: u32 = 0x800 | 0x1000;
/// The animals' `Creature.pak` class, which shows none (`0x426A30`).
const ANIMAL_CLASS: u8 = 6;
/// The icon over a creature of `mind` while Alt is held (`cCreature_render`, `0x599F4D`): its
/// doing's of [`ACTIVITY_ICONS`], where its flags are of [`SHOWS_DOINGS`], it is no animal and
/// the icon lies from 1 to `0x5A`; none else, and none where it shows a dialogue's or a trade's.
pub fn activity_icon(mind: &Mind) -> Option<i32> {
    if mind.flags & SHOWS_DOINGS == 0 || mind.class == ANIMAL_CLASS {
        return None;
    }
    let icon = *ACTIVITY_ICONS.get(usize::from(mind.activity))?;
    (1..=0x5A).contains(&icon).then_some(i32::from(icon))
}

/// Where a townsperson at `here` whose roll stopped by a door's point walks off to (`0x4F332F`,
/// docs/re/ai.md, "The roll", #3424): within 250 of itself along each axis.
pub fn walks_off(here: Spot, rng: &mut impl Dice) -> Spot {
    about(here, WALKS_OFF, rng)
}

/// What a townsperson standing does when it decides by day, by its roll (`0x4F22F0`): 0 takes
/// the nearest human, `human`, for its partner, 2 too and walks home, 1 walks to the nearest
/// animal, `animal`, 3 walks home, 5 and 8 visit the trader `trader`, one of the flag 8 in one
/// case of three only (in the other two its field's branch finds no field, `0x4F2643`); 4, 6 and
/// 7 go into a house (#248), 9 plays an instrument (#253) and a child's 20 its play (#252); the
/// rest stop.
pub fn townsperson<T>(
    mind: &Mind,
    human: Option<T>,
    animal: Option<T>,
    trader: Option<T>,
    rng: &mut impl Dice,
) -> Decision<T> {
    match (roll(mind, rng), human, animal) {
        (0, Some(human), _) => Decision::Partner(human, false),
        (2, Some(human), _) => Decision::Partner(human, true),
        (1, _, Some(animal)) => Decision::Visits(animal),
        (2 | 3, ..) => Decision::GoesHome,
        (4 | 6 | 7, ..) => Decision::House,
        (9, ..) => Decision::Juggle,
        // An adult's 20 stops (`0x4F231D`).
        (20, ..) if mind.is_child() => Decision::Child,
        (5 | 8, ..) => {
            let eight = mind.flags & (TOWNSFOLK | TOWNSFOLK_TOO) != 0;
            match trader {
                Some(trader) if !eight || rng.below(3) == 0 => Decision::Trade(trader),
                _ => Decision::Stop,
            }
        }
        _ => Decision::Stop,
    }
}

/// The trader a townsperson at `here` visits among `traders`, each at its point (`0x4EE660`): the
/// second nearest when it is within 800, else the nearest.
pub fn trader_for<T: Copy>(here: Spot, mut traders: Vec<(T, Spot)>) -> Option<T> {
    let d = |at: Spot| (at - here).length();
    traders.sort_by(|a, b| d(a.1).total_cmp(&d(b.1)));
    match traders.as_slice() {
        [_, (second, at), ..] if d(*at) <= TRADER_WITHIN => Some(*second),
        [(nearest, _), ..] => Some(*nearest),
        [] => None,
    }
}

/// What a townsperson standing at `here` does about its partner at `partner`, the hero or not
/// (`0x4EF150` with the flag 4, `0x4FC490`): farther than 900 it forgets it, but never the hero,
/// a player, which it follows; between 80 and 200 it meets it and forgets it; farther than 240 it
/// walks up to it; within 80 it steps off to 220 from it ([`steps_off`]); else it forgets it.
/// The original steps off within 150 (`0x4EF565`), and then has a creature of the townsfolk's
/// flags (`0x8408`; a child alone where its partner is a player) meet its partner from 80 to 200
/// (`0x4EF72B`–`0x4EF774`), which stops the step-off it ordered (`0x4FC490`), so that only within
/// 80 a townsperson steps off; every partner here is a townsperson's (#3234).
pub fn follow(here: Spot, partner: Spot, hero: bool) -> Why {
    let d = (partner - here).length();
    if d > FOLLOWS_WITHIN {
        if hero { Why::Follows } else { Why::GoesBack }
    } else if d > MEETS.0 && d < MEETS.1 {
        Why::Meets
    } else if d > CATCHES_UP {
        Why::Follows
    } else if d <= MEETS.0 {
        Why::StepsOff
    } else {
        Why::GoesBack
    }
}

/// Where a creature steps off to from its partner at `partner`: the first of 10 points 220 from
/// it at random that it may stand on (`free`).
pub fn steps_off(
    partner: Spot,
    rng: &mut impl Dice,
    mut free: impl FnMut(Spot) -> bool,
) -> Option<Spot> {
    (0..STEP_OFF_TRIES)
        .map(|_| {
            let degrees = f32::from(u16::try_from(rng.below(360)).unwrap_or(0));
            partner + Spot::new(STEPS_OFF, 0.0).turned(degrees)
        })
        .find(|&to| free(to))
}

/// The flags word's bit of a sight pending (`+0x1F4` bit `0x400000`): a `CreateNPC`'s,
/// `SetNPCState`'s or `SetGroupState`'s `0x60` sets it with its `See:` entry, and the creature's
/// first sight of the hero runs that function and clears it ([`sees`], `sdk_WAKE` `0x59F580`,
/// `0x59F78F`; #2475).
pub const SIGHT: u32 = 0x40_0000;
/// How near the hero must stand along the grid's x and y for a creature's sight, strictly
/// (`0x59F5D5`…).
const SIGHT_X: f32 = 600.0;
const SIGHT_Y: f32 = 400.0;
/// The widest angle between a creature's heading and the hero for its sight, in radians,
/// strictly, on the screen's plane (`0x59F810`, 1.0 at `0x89066C`).
const SIGHT_ANGLE: f32 = 1.0;

/// Whether the hero's look wakes a creature `distance` from it, whose sight it then tests
/// (`0x547070` at `0x547B3F` and `0x547839`, #2475): a hostile one of the flags word `flags`'s
/// bit 0 within 800 (400 while the hero moves) that does not fight, or one not hostile within the
/// look's range.
pub fn look_wakes(hostile: bool, flags: u32, fighting: bool, distance: f32, moves: bool) -> bool {
    if hostile {
        let wakes = if moves { WAKES_MOVING } else { WAKES };
        flags & 0x1 != 0 && !fighting && distance < wakes
    } else {
        distance < RANGE
    }
}

/// Whether a creature at `here` that heads along `heading` (a direction on the grid) sees the
/// hero at `hero` (`sdk_WAKE` `0x59F580`, #2475): the hero within 600 along x and 400 along y,
/// and within 1 rad of its heading, both directions measured on the screen's plane, the grid's
/// `(x, y)` showing as `(x − y, (x + y) / 2)` (`0x450650`, `0x622620`); its straight way to the
/// hero (`0x4FCC80`) is the caller's test.
pub fn sees(here: Spot, heading: Spot, hero: Spot) -> bool {
    let away = hero - here;
    if away.x.abs() >= SIGHT_X || away.y.abs() >= SIGHT_Y {
        return false;
    }
    let screen = |v: Spot| ((v.x + v.y) * 0.5).atan2(v.x - v.y);
    let mut angle = (screen(away) - screen(heading)).abs() % std::f32::consts::TAU;
    if angle > std::f32::consts::PI {
        angle = std::f32::consts::TAU - angle;
    }
    angle < SIGHT_ANGLE
}

/// The behaviour of a follower (`+0x1F4` bit `0x100`, `0x4EF150` at `0x4F3E65`; docs/re/ai.md,
/// "Followers"), which a hiring gives a creature with its master (`+0x251`): it keeps near the
/// master and fights for it ([`keeps`], [`Mind::helps`], [`defends`]).
pub const FOLLOWS: u32 = 0x100;

/// The bits of a creature's flags word that its hire keeps (`sdk_HIRE` at `0x54D088` to
/// `0x54D094`): the kept body's `0x2000` (`undead::LIES_ON`), the confusion's and the effect
/// 14's, the flyer's, a sight pending ([`SIGHT`]), the raised dead's (`undead::RAISED_DEAD`), the
/// parting's hold and the rest of the high bits; its townsfolk's, guards' and animals' modes, the
/// boss's `0x80000` and the juggler's `0x10000000` go (docs/re/ai.md, "The kept body's bit").
const KEPT_BY_HIRE: u32 = 0xEFF6_2000;

/// A hired creature's flags word: its bits that the hire keeps, and the follower's [`FOLLOWS`]
/// (`(F & 0xEFF62000) | 0x100`, `0x54D094`; #4279).
pub fn hired_flags(flags: u32) -> u32 {
    (flags & KEPT_BY_HIRE) | FOLLOWS
}
/// How far from its master a follower standing is put near it (`0x5370B0`), walks to it and
/// stands, how near it a follower's walk to it stops (`+0x176`), and how far a follower steps off
/// to.
const PUT_NEAR: f32 = 1_500.0;
/// How far from its master a follower is put near it, fighting or not (`0x545E0E`).
const PULLED: f32 = 2_000.0;
const WALKS_TO: f32 = 240.0;
pub const FOLLOWER_STOPS: f32 = 200.0;
const STANDS_FROM: f32 = 150.0;
const STEPS_TO: f32 = 195.0;
/// The turns of a follower's points to step off to from its master's heading: the other way and
/// either side (`0x4F3E65`).
#[expect(
    clippy::approx_constant,
    reason = "the original's own constant, 3.1415, not π"
)]
const OTHER_WAY: f32 = 3.1415;
const ASIDE_TURN: f32 = 1.51;
/// On its way to its master: how far from it a follower heads for its place again, and how near
/// it stops (`0x4F4770`).
const HEADS_AGAIN: f32 = 270.0;
const ARRIVES: f32 = 170.0;
/// How near its master a creature that comes at the master sends a follower at it, at range
/// farther (`0x4E0010`), and how near the master the second of the hero's hostiles takes a
/// follower's help (`0x4F4044`).
const DEFENDS: f32 = 350.0;
const DEFENDS_AT_RANGE: f32 = 600.0;
const HELPS_WITHIN: f32 = 350.0;
/// How near a struck master the second of the hero's hostiles takes the followers that the
/// strike sends (`0x535E8F`).
const ANSWERS_WITHIN: f32 = 300.0;
/// The radius about its master, at the camera's zoom 1, at which a follower far from it is put,
/// by 0.1 radians from behind the master, in 63 tries (`0x4EBF20`, `0x611400`).
const PUT_AT: f32 = 1_024.0;
const PUT_STEP: f32 = 0.1;
const PUT_TRIES: u16 = 63;

/// What a follower standing does about its master ([`keeps`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeps {
    /// Farther than 1,500, it is put near the master ([`put_near`]).
    PutNear,
    /// Farther than 240, it walks or runs to the master as the master goes, stopping within
    /// [`FOLLOWER_STOPS`].
    Walks,
    /// From 150 to 240, it stands.
    Stands,
    /// Nearer than 150, it steps off to 195 from the master ([`stepping_off`]).
    StepsOff,
}

/// What a follower standing at `here` does about its master at `master`, the distance rounded up
/// (`0x4F3E65`).
pub fn keeps(here: Spot, master: Spot) -> Keeps {
    let d = (master - here).length().ceil();
    if d > PUT_NEAR {
        Keeps::PutNear
    } else if d > WALKS_TO {
        Keeps::Walks
    } else if d >= STANDS_FROM {
        Keeps::Stands
    } else {
        Keeps::StepsOff
    }
}

/// The points a follower on floor `floor` (0 the ground, 1 a building's ground floor) near its
/// master at `master`, of the heading `heading` (radians from the grid's x toward its y), steps
/// off to, each with its floor, in the order it tries them, the first with a way to it taken,
/// else the last (`0x4F3E65`, `0x4F7710`): 195 from the master along its heading, the other way,
/// then to either side, each axis turned by a roll of its own, `(U[0, 100] − 50)/60` radians, the
/// y's first (`0x4F431D` to `0x4F4380`: the sine of the first, the cosine of the second), so that
/// a point lies within 195 of the master along each axis rather than on its circle. Each point's
/// floor is rolled before it: the ground for a follower on the ground, else one from the ground
/// to its own floor (`rand() % (f + 1)`, at `0x4F42E1` and before each later point).
pub fn stepping_off(
    master: Spot,
    heading: f32,
    floor: u8,
    dice: &mut impl crate::spawning::Dice,
) -> [(Spot, u8); 4] {
    [0.0, OTHER_WAY, ASIDE_TURN, -ASIDE_TURN].map(|turn| {
        let on = match floor {
            0 => 0,
            f => u8::try_from(dice.below(u32::from(f) + 1)).unwrap_or(f),
        };
        let mut jitter = || (f32::from(u16::try_from(dice.below(101)).unwrap_or(50)) - 50.0) / 60.0;
        let along_y = heading + turn + jitter();
        let along_x = heading + turn + jitter();
        (
            master + Spot::new(along_x.cos(), along_y.sin()) * STEPS_TO,
            on,
        )
    })
}

/// How many points a follower of the flag 4 tries as it steps off from its master, how far from
/// it, and how near the hero's nearest hostile puts the hero in danger and how far from it its
/// master leaves such a follower standing then (`0x4EF150` with the flag 4; #1061).
const ESCORT_STEP_TRIES: usize = 10;
const ESCORT_STEPS_TO: f32 = 220.0;
const ESCORT_DANGER: f32 = 300.0;
const ESCORT_STANDS_BEYOND: f32 = 500.0;

/// The points that a follower of the flag 4 (the scripts' `0x37` and `0x71`) nearer than 150 to
/// its master at `master` steps off to, each with its floor, in the order it tries them, the
/// first with a way to it taken, none standing (`0x4EF150`, `0x4FCC80`): 220 from the master at
/// an angle of `rand() % 361` taken as radians, its floor rolled as [`stepping_off`]'s.
pub fn escort_stepping_off(
    master: Spot,
    floor: u8,
    dice: &mut impl crate::spawning::Dice,
) -> [(Spot, u8); ESCORT_STEP_TRIES] {
    std::array::from_fn(|_| {
        let on = match floor {
            0 => 0,
            f => u8::try_from(dice.below(u32::from(f) + 1)).unwrap_or(f),
        };
        let angle = f32::from(u16::try_from(dice.below(361)).unwrap_or(0));
        (
            master + Spot::new(angle.cos(), angle.sin()) * ESCORT_STEPS_TO,
            on,
        )
    })
}

/// How near its master a healer heals it (`0x4EF47E`, `0x4F3EEC`: 350).
pub const HEALS_WITHIN: f32 = 350.0;

/// Whether a follower at `here` whose script's spell is `spell` (`+0x2B6`, its `CreateNPC`'s
/// `0x67`) casts the heal at its master at `master` of health `current` of `most`, as it stands
/// (`0x4EF486`, `0x4F3E73`; #2895): the heal [`casts::HEAL`], its master nearer than 350 and at
/// two thirds of its most health or less (`current ≤ ⌊2·most/3⌋`). Its behaviour runs only out of
/// its band about its master (150 to 240), where it stands doing nothing (`0x5445E6`). A heal
/// that leaves its master as wounded is cast again as its clip ends, with no wait of its own.
pub fn heals_master(spell: u8, here: Spot, master: Spot, (current, most): (u32, u32)) -> bool {
    u16::from(spell) == casts::HEAL
        && (master - here).length() < HEALS_WITHIN
        && keeps(here, master) != Keeps::Stands
        && current <= most.saturating_mul(2) / 3
}

/// Whether a follower of the flag 4 at `here` stands rather than keeps by its master at
/// `master` (`0x4EF150`, `0x4F363D`): while the hero is in danger, its nearest hostile at
/// `nearest` nearer than 300 or its master fighting, and the master farther than 500 from it.
pub fn escort_stands(here: Spot, master: Spot, nearest: Option<f32>, fighting: bool) -> bool {
    let danger = fighting || nearest.is_some_and(|d| d < ESCORT_DANGER);
    danger && (master - here).length() > ESCORT_STANDS_BEYOND
}

/// What a follower walking at `here` does on its way about its master at `master` (`0x4F4770`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnTheWay {
    /// Farther than 1,500 from it, it is put near it ([`put_near`], `0x4F5EE7`).
    PutNear,
    /// Farther than 270 from it, one walking to it heads for its place again.
    HeadsAgain,
    /// Within 170 of it, one walking to it stops.
    Stops,
}

/// What a follower walking at `here` does about its master at `master`, unless it steps off
/// from it (the walk's mode 3, `0x4F4770`).
pub fn on_the_way(here: Spot, master: Spot, stepping_off: bool) -> Option<OnTheWay> {
    let d = (master - here).length();
    if d > PUT_NEAR {
        Some(OnTheWay::PutNear)
    } else if stepping_off {
        None
    } else if d < ARRIVES {
        Some(OnTheWay::Stops)
    } else if d > HEADS_AGAIN {
        Some(OnTheWay::HeadsAgain)
    } else {
        None
    }
}

/// The points about its master at `master`, of the heading `heading`, that a follower far from
/// it is put at, in the order tried, the first it may stand on with a way to the master taken
/// (`0x4EBF20`): `1024/zoom` from the master, from behind it round by 0.1 radians, 63 of them.
pub fn put_near(master: Spot, heading: f32, zoom: f32) -> impl Iterator<Item = Spot> {
    let radius = PUT_AT / zoom.max(f32::EPSILON);
    (0..PUT_TRIES).map(move |i| {
        let angle = heading + std::f32::consts::PI + PUT_STEP * f32::from(i);
        master + Spot::new(angle.cos(), angle.sin()) * radius
    })
}

/// Whether a follower at `here` is put near its master at `master` whatever it does, fighting
/// or not: farther than 2,000, as its master stands (`0x545E0E` to `0x546007`, for a master of
/// `+0x200` bit `0x40`; **hypothesis**: the heroes').
pub fn pulled(here: Spot, master: Spot) -> bool {
    (master - here).length() > PULLED
}

/// Whether a creature at `foe` that comes at a follower's master at `master` sends the follower
/// at it (`0x4E0010`): within 350 of the master, 600 for one at range.
pub fn defends(master: Spot, foe: Spot, ranged: bool) -> bool {
    let within = if ranged { DEFENDS_AT_RANGE } else { DEFENDS };
    (foe - master).length() < within
}

/// The foe that a strike by `attacker` at a follower's master at `master` sends each of its
/// followers not fighting at (the event 5's handler's tail, `0x535E8F`; docs/re/ai.md, "Its
/// foes", #4131): the second nearest of the hero's hostiles, `second`, where it stands within 300
/// of the master, else the attacker.
pub fn answers_strike<T>(master: Spot, attacker: T, second: Option<(T, Spot)>) -> T {
    match second {
        Some((foe, at)) if (at - master).length() < ANSWERS_WITHIN => foe,
        _ => attacker,
    }
}

/// What a child does by its roll of 20 (`0x4F2AD7`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Child {
    /// It runs to the point, and its playmates follow it.
    Plays(Spot),
    /// It follows the hero at a run.
    FollowsHero,
    /// It turns to the hero and stands.
    LooksUp,
    /// It runs to the point by the hero.
    RunsUp(Spot),
    /// It runs from the Daemon to the point.
    Flees(Spot),
    /// It turns to the hero and says the line.
    Speaks(&'static str),
    /// The hero shoos it: it runs off to the point.
    Shooed(Spot),
    /// The hero holds it off from afar: it stays.
    Stays,
}

/// What a child at `here` does by its roll, the hero at `hero` the Daemon or not, and on a
/// settlement's ground (`in_settlement`) or not (`0x4F2AD7`): before the Daemon it runs 700 away
/// from it, within 400 more (`0x539F60`); in one case of 13, or with the hero off a settlement's
/// ground, it plays: within 800 of home a point within 400 of itself, farther than 1,000 a point
/// 800 toward home, else one within 400 of home; else, the hero standing with Shift held
/// (`shoos`), within 500 it runs off to a point within 400 of itself, and farther it stays (#1364);
/// else it follows the hero from farther than 349, and nearer, within 200 in one case of nine,
/// turns to it and says one of its 35 lines at random, else turns to it, but in one case of 15
/// runs to a point 150 from it at random.
pub fn child(
    mind: &Mind,
    here: Spot,
    (hero, daemon, shoos): (Spot, bool, bool),
    in_settlement: bool,
    rng: &mut impl Dice,
) -> Child {
    if daemon {
        let away = (here - hero).unit();
        return Child::Flees(about(here + away * FLEES_DAEMON, WANDERS, rng));
    }
    if rng.below(13) == 0 || !in_settlement {
        let from_home = (mind.home - here).length();
        let to = if from_home <= PLAYS_NEAR {
            about(here, PLAYS_ABOUT, rng)
        } else if from_home > PLAYS_FAR {
            here + (mind.home - here).unit() * PLAYS_NEAR
        } else {
            about(mind.home, PLAYS_ABOUT, rng)
        };
        return Child::Plays(to);
    }
    let d = (hero - here).length();
    // The hero standing (its action not 1, `0x547060`) with Shift held (`GetAsyncKeyState`).
    if shoos && d < SHOOED_WITHIN {
        return Child::Shooed(about(here, SHOOED_ABOUT, rng));
    }
    if d > GATHERS {
        if shoos {
            Child::Stays
        } else {
            Child::FollowsHero
        }
    } else if rng.below(9) == 0 && d < LOOKS_UP {
        let index = usize::try_from(rng.below(35)).unwrap_or(0);
        Child::Speaks(CHILD_LINES[index % CHILD_LINES.len()])
    } else if rng.below(15) != 0 {
        Child::LooksUp
    } else {
        let degrees = f32::from(u16::try_from(rng.below(360)).unwrap_or(0));
        Child::RunsUp(hero + Spot::new(RUNS_UP, 0.0).turned(degrees))
    }
}

/// Where a townsperson at `here` in danger runs from its threat at `threat` (`0x4F0BDA`):
/// without a door to go in by, 700 away from it along the line, within 100 more along each axis
/// (`0x4F0F5E`).
pub fn runs_from(here: Spot, threat: Spot, rng: &mut impl Dice) -> Spot {
    let away = (here - threat).unit();
    about(here + away * RUNS_FROM, RUNS_ASTRAY, rng)
}

/// Whether the hero at `hero`, the Daemon or not, puts a townsperson at `here` in danger: within
/// 500 of it (`0x4F0BDA`).
pub fn daemon_near(daemon: bool, here: Spot, hero: Spot) -> bool {
    daemon && (hero - here).length() < DAEMON_NEAR
}

/// The line of a townsperson's fear before the Daemon, in one case of three of its looks: one of
/// `DaeAh1` to `6` (`0x4F0DAC`).
pub fn daemon_fear(rng: &mut impl Dice) -> Option<String> {
    (rng.below(3) == 0).then(|| format!("DaeAh{}", 1 + rng.below(6)))
}

/// The evening's way of a townsperson on a free cell ([`evening_way`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Evening {
    /// Indoors, it walks among the building's cells.
    Indoors,
    /// It goes into the house of its door.
    GoesIn,
    /// It walks toward its door, to the point.
    Toward(Spot),
    /// Without a door, it wanders to the point.
    Wanders(Spot),
}

/// The evening's way of a townsperson at `here`, `inside` a building or not, the nearest door
/// at `door` (`0x4F0F5E`), which it takes at dusk and by night, or with the Daemon near:
/// indoors it walks among the building's cells; outdoors it goes into the house of the door, by
/// stages of 700 toward it, within 150 more, from farther than 1,000, and without a door it
/// wanders within 400 of itself.
pub fn evening_way(here: Spot, inside: bool, door: Option<Spot>, rng: &mut impl Dice) -> Evening {
    match door {
        _ if inside => Evening::Indoors,
        Some(door) if (door - here).length() > DOOR_FAR => {
            let toward = (door - here).unit();
            Evening::Toward(about(here + toward * DOOR_STAGE, DOOR_STAGE_ASTRAY, rng))
        }
        Some(_) => Evening::GoesIn,
        None => Evening::Wanders(about(here, WANDERS, rng)),
    }
}

/// Where a creature at `here` that shares its cell parts to (`0x544890`): within 100 of its home
/// when the original's measure of its distance from home lies between 30 and 400, else within
/// 100 of itself. The measure takes, of each point, its y from its x (`0x545B30`), not the home
/// from the creature, and gives up past ±32,000, so that a creature parts about itself but near
/// the world's diagonal.
pub fn parting(home: Spot, here: Spot, rng: &mut impl Dice) -> Spot {
    let (a, b) = (here.x - here.y, home.x - home.y);
    let measure = (a * a + b * b).sqrt();
    let measured = a.abs() <= 32_000.0 && b.abs() <= 32_000.0;
    if measured && measure > 30.0 && measure < 400.0 {
        about(home, PART, rng)
    } else {
        about(here, PART, rng)
    }
}

/// A number between `low` and `high`, at random.
fn between(low: f32, high: f32, rng: &mut impl Dice) -> f32 {
    let part = f32::from(u16::try_from(rng.below(10_001)).unwrap_or(0)) / 10_000.0;
    low + (high - low) * part
}

/// Where a wild animal at `here` runs from `fear` (`0x4EF150`): along each axis of the grid away
/// from it by half to twice its distance along that axis, and across by up to half its distance
/// along the other either way.
fn flight<D: Dice>(here: Spot, fear: Spot, rng: &mut D) -> Spot {
    let d = here - fear;
    let (x, y) = (d.x.abs(), d.y.abs());
    let along = |offset: f32, rng: &mut D| {
        let away = between(offset.abs() / 2.0, offset.abs() * 2.0, rng);
        if offset < 0.0 { -away } else { away }
    };
    let dx = along(d.x, rng) + between(-y / 2.0, y / 2.0, rng);
    let dy = along(d.y, rng) + between(-x / 2.0, x / 2.0, rng);
    here + Spot::new(dx, dy)
}

/// Where a wild flyer at `here` takes off to from `fear` nearer than 200 (`0x4F03CA`–`0x4F0451`):
/// along each axis away from it by five times a number at random between half and twice its
/// distance along that axis, and 400 times that distance over the whole (at least 1), whatever
/// the side it lies on; the run's draw across is not made.
pub fn take_off<D: Dice>(here: Spot, fear: Spot, rng: &mut D) -> Spot {
    let d = here - fear;
    let whole = d.length().max(1.0);
    let mut along = |offset: f32| {
        let away = between(offset.abs() / 2.0, offset.abs() * 2.0, rng) * TAKE_OFF_RUNS;
        let away = if offset < 0.0 { -away } else { away };
        away + TAKE_OFF_LINE * offset.abs() / whole
    };
    let dx = along(d.x);
    let dy = along(d.y);
    here + Spot::new(dx, dy)
}

/// A walk's gait ([`Mind::gait`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    Walks,
    Runs,
    Flies,
}

/// A flyer's height over the ground after `seconds` from `height` (`0x5941A0`), `flying`
/// ([`Mind::flying`]) and `moving` or not, `high` its height aloft ([`flies_up_to`]): flying and
/// moving, below `high` it climbs at [`CLIMBS`] a second, else it is at `high`, down to it at
/// once from above (`0x59670E`); flying and standing it comes down at [`CLIMBS`], and once that
/// step reaches the ground it is there (`0x598FD2`): `None`, where a flyer that [`lands`] lands,
/// its flying over and its idle clip played; not flying, it is on the ground at once, as its
/// death sets it down (`0x44D520`).
pub fn climbs(
    height: f32,
    (flying, moving): (bool, bool),
    (seconds, high): (f32, f32),
) -> Option<f32> {
    let step = CLIMBS * seconds;
    match (flying, moving) {
        (true, true) if height < high => Some(height + step),
        (true, true) => Some(high),
        (true, false) if height > step => Some(height - step),
        _ => None,
    }
}

/// A creature's height over the ground after `seconds` from `height` as it comes down with its
/// flying taken (`0x596B3D`: at [`CLIMBS`] a second, a hornet's at 220), `None` once that step
/// reaches the ground (#2577).
pub fn descends(height: f32, creature: u32, seconds: f32) -> Option<f32> {
    let rate = if casts::HORNETS.contains(&creature) {
        HORNETS_DESCEND
    } else {
        CLIMBS
    };
    let step = rate * seconds;
    (height > step).then_some(height - step)
}

/// How fast a hornet whose flying is taken comes down (`0x596C63`).
const HORNETS_DESCEND: f32 = 220.0;

/// How high a flyer of type `creature` flies over the ground as it moves (`0x596600`):
/// [`FLIES_HIGH`], 60 for the Daemon's type 9, at most half the whole distance to its target
/// while it fights it in melee (its AI's state 4 with a target `+0x104`, `0x5370B0`), `aims`;
/// none for the bats, whose clips fly.
pub fn flies_up_to(creature: u32, aims: Option<f32>) -> f32 {
    if BATS.contains(&creature) {
        return 0.0;
    }
    let high = if creature == DAEMONS_TYPE {
        DAEMONS_TYPE_HIGH
    } else {
        FLIES_HIGH
    };
    // The whole distance halved, its fraction dropped (`SHR 1`).
    aims.map_or(high, |distance| high.min((distance.max(0.0) / 2.0).floor()))
}

/// Whether a flyer of type `creature` lands where its flight comes down to the ground, its
/// flying over (`0x598FDD`): every type but the Daemon's type 9, the hornets and the bats, which
/// keep flying on the ground ([`KEEP_FLYING`], #2569).
pub fn lands(creature: u32) -> bool {
    !KEEP_FLYING.contains(&creature)
}

/// What a peaceful creature awake does now by its behaviour, standing at `here` (`0x4EF150`): a
/// wild animal (flags `0x40`, `0x80`) runs from the nearest it fears, `fear`, the hero among them
/// ([`Mind::nearest_feared`], [`flight`]), walks back within 50 of home from farther than 380
/// along an axis, and strolls within 100 of home by chance; a farm animal (`0x10`, `0x20`) steps
/// away from the nearest it fears, to the point beyond itself, and strolls within 150 of home; a
/// guard (`0x4000`) strolls within 200 of its post by chance, else walks
/// back to it from farther than 90 along an axis. The animals decide only standing, a guard
/// walking to `walking` too, at every tick whatever its action (`0x4EE030` tests the action
/// `+0x150` for the animals alone; #608): so a guard on a stroll farther than 90 turns back to
/// its post and strays hardly a tick's walk beyond it. The walk's target and why it walks.
fn behaviour(
    mind: &Mind,
    here: Spot,
    fear: Option<Spot>,
    (strolls, walking): (bool, Option<Spot>),
    rng: &mut impl Dice,
) -> Option<(Spot, Why)> {
    if walking.is_some() && mind.flags & GUARD == 0 {
        return None;
    }
    if mind.flags & (WILD | WILD_TOO) != 0 {
        if let Some(fear) = fear {
            return Some((flight(here, fear, rng), Why::Flees));
        }
        let from_home = (here - mind.home).abs();
        if from_home.x > ROAMS || from_home.y > ROAMS {
            return Some((about(mind.home, BACK, rng), Why::GoesBack));
        }
        return strolls.then(|| (about(mind.home, STROLL_WILD, rng), Why::Strolls));
    }
    if mind.flags & (FARM | FARM_LOOSE) != 0 {
        if let Some(fear) = fear {
            return Some((here + (here - fear), Why::StepsAway));
        }
        return strolls.then(|| (about(mind.home, STROLL_FARM, rng), Why::Strolls));
    }
    if mind.flags & GUARD != 0 {
        if strolls && !mind.dialogue {
            return Some((about(mind.home, STROLL_GUARD, rng), Why::Strolls));
        }
        let from_post = (here - mind.home).abs();
        let back = from_post.x > POST || from_post.y > POST;
        return (back && walking != Some(mind.home)).then_some((mind.home, Why::GoesBack));
    }
    None
}

/// The hero's band, in which it strikes, `R + 45` (`0x4E0300` for a hero), and how far a hit
/// lands, 1.5 times the reach for a player's (`0x4EA1F0`; **hypothesis** that the base is `R`),
/// `R` the reach of the hero and its target ([`reach`]).
const HERO_BAND: f32 = 45.0;
const HITS_WITHIN: f32 = 1.5;
/// How much a call to fight in mid-shot raises the speed of the shots, and below what
/// (`0x4DC51A`, the floats `0x890ED8` and `0x8907DC`).
const CHAIN_STEP: f32 = 0.1;
const CHAIN_MOST: f32 = 1.7;

/// Whether the hero, its attack aimed at a point `distance` away on the ground, comes on toward
/// it (`0x6172C0`, the AI's state 4 for a hero): farther than its band about the reach `reach`,
/// unless it strikes at once, where it stands; else it stops, turns to it and strikes.
pub fn hero_comes_on(at_once: bool, distance: f32, reach: u32) -> bool {
    !at_once && distance > units(reach) + HERO_BAND
}

/// Where the hero at `here`, moving (`moving`) as a tick finds it in its melee, coming on to
/// its target at `target` of the reach `reach` ([`reach`]), pushes that target as it strikes at
/// once: nearer than its band's lower bound, `R − 15`, their distance a whole number rounded to
/// the nearest, to the point [`push_off`] gives (the heroes' class moving in the sub-state 2,
/// `0x4E4589`–`0x4E4672`; docs/re/fight.md, "Stepping off its target", #4156); none where it
/// stands or is not so near.
pub fn hero_pushes(moving: bool, here: Spot, target: Spot, reach: u32) -> Option<Spot> {
    let reach = units(reach);
    (moving && (target - here).length().round() < reach - BAND)
        .then(|| push_off(here, target, reach))
}

/// How far the hero with a ranged weapon shoots from where it stands, and how near it comes on to
/// its target from farther (the AI's state 8 for a hero, **hypothesis**: the archers' band's far
/// edge and their stop, `0x4DBFC0`; the original's Wood Elf shot at once from 107 and from 537,
/// #784).
pub const HERO_SHOOTS_WITHIN: f32 = 800.0;
pub const HERO_COMES_ON_TO: f32 = 450.0;

/// Whether the hero with a ranged weapon, its target `distance` away, comes on toward it rather
/// than shooting: farther than [`HERO_SHOOTS_WITHIN`] where it stands, or, coming on already
/// (`coming`), until it is within [`HERO_COMES_ON_TO`]; a shot at once is where it stands.
pub fn hero_comes_on_to_shoot(at_once: bool, distance: f32, coming: bool) -> bool {
    let within = if coming {
        HERO_COMES_ON_TO
    } else {
        HERO_SHOOTS_WITHIN
    };
    !at_once && distance > within
}

/// The creatures' class of the heroes' types (`0x426650`, the class record's `+4`): the only
/// creatures that take a strike's second hit ([`hit_due`]).
pub const HEROES_CLASS: u8 = 1;

/// Whether a strike's next hit is due (`0x4EA1F0`, of the hero's attack action 3, `0x4E4CF0`,
/// and a creature's), `done` of its clip played and `struck` hits sent, by the clip's
/// `fractions` and the class of what the striker holds `class`: the first at its first fraction,
/// 0.5 for one of 0; a second where it hits twice ([`hits_twice`]), at its second fraction, or at
/// the next step after the first where the clip has none, for a striker of the heroes' class
/// alone, `heroes` ([`HEROES_CLASS`]): any other leaves the step as soon as its first is marked
/// (`0x4E6744`, `0x4E726C`; docs/re/fight.md, "The second hit is the heroes' class's alone").
pub fn hit_due([first, second]: [f32; 2], struck: u8, done: f32, class: u8, heroes: bool) -> bool {
    match struck {
        0 => done >= first_hit_at(first),
        1 => heroes && hits_twice(second, class) && done >= second,
        _ => false,
    }
}

/// The share of a strike's clip at which its first hit is due ([`hit_due`]): its first fraction
/// `first`, 0.5 for one of 0 or below (`0x4EA1F0`).
pub fn first_hit_at(first: f32) -> f32 {
    if first > 0.0 { first } else { 0.5 }
}

/// Whether a strike hits twice (`0x4EA1F0`): where its clip has a second fraction `second`, or
/// its striker holds two weapons, the class [`crate::fight::TWO_WEAPONS_CLASS`].
pub fn hits_twice(second: f32, class: u8) -> bool {
    second > 0.0 || class == crate::fight::TWO_WEAPONS_CLASS
}

/// The most to which the hero's shot that goes on raises its chain `+0x210`, the factor of its
/// shots' rate (`0x4DFC8D`, docs/re/fight.md, "The archers").
pub const HELD_SHOT_CHAIN: f32 = 1.5;

/// How much of its clip, in seconds, is left at most as the hero's shot goes on (`0x4DFC8D`,
/// docs/re/fight.md, "The archers").
pub const HELD_SHOT_LEFT: f32 = 0.1;

/// Whether the hero's shot, its button held or asked again, goes on at a tick with `left` seconds
/// of its clip left: less than [`HELD_SHOT_LEFT`] (`0x4DFC8D`; seen with the button held, #3563),
/// so every `7/8·L − 0.1` s of a clip `L` long or at the first tick after.
pub fn held_shot_goes_on(left: f32) -> bool {
    left < HELD_SHOT_LEFT
}

/// The chain after the hero's shot that goes on raises `chain`: 0.1 more while it is below
/// [`HELD_SHOT_CHAIN`], in single precision, so five raises from 1.0, the last to 1.5000001, which
/// is not below it (`0x4DFC8D`; seen 77 goings on in two holds, #3563); the going on's own rate
/// takes the chain before the raise (`0x4DF17D`–`0x4DF199`).
pub fn held_shot_chain(chain: f32) -> f32 {
    if chain < HELD_SHOT_CHAIN {
        chain + 0.1
    } else {
        chain
    }
}

/// The most to which a Ctrl click on the ground in mid-shot raises the hero's chain: the state
/// 8's decision, finding the shot playing, raises it by 0.1 while it is below this (`0x4DC51A`;
/// docs/re/fight.md, "The shots' chain"; seen, #3568, #3577).
pub const GROUND_SHOT_CHAIN: f32 = 1.7;

/// The chain after a Ctrl click on the ground in mid-shot raises `chain`: 0.1 more while it is
/// below [`GROUND_SHOT_CHAIN`], in single precision, so that 1.6000001 rises to 1.7000001, which
/// is not below it (`0x4DC51A`; seen, #3568).
pub fn ground_shot_chain(chain: f32) -> f32 {
    if chain < GROUND_SHOT_CHAIN {
        chain + 0.1
    } else {
        chain
    }
}

/// Where in its clip of `length` seconds the hero's shot that goes on plays again: an eighth in,
/// its end seven eighths of its length on, so that its arrow leaves `(a − 1/8)·L` after; from its
/// start for a shot of the effect 17 or of a gun, `whole` (`0x4DFC8D`, docs/re/fight.md, "The
/// archers").
pub fn held_shot_restart(length: f32, whole: bool) -> f32 {
    if whole { 0.0 } else { length / 8.0 }
}

/// The turn from a strike to the next that the held button asks for, in seconds at an attack
/// speed's factor of 1: the hit's tick queues the next strike's clip with 0.2 (`0x5491F0`, called
/// by the attack action 3's sub-state 1, `0x4E4CF0`), which it keeps over the attack speed's factor
/// and the creature's `+0x2C9`, 1.0 (`+0x221`), and the next clip starts as the strike's has that
/// much left (observed, #707).
pub const STRIKE_TURN: f32 = 0.2;

/// Whether the hero's strike gives way to the next that the held button asks for, `struck` hits
/// sent of the clip's `fractions` and `left` seconds left of its clip at the attack speed's factor
/// `speed`, the hero holding the class `class`: once its hits are struck, the first and a second
/// where it hits twice ([`hits_twice`]), and what is left is at most [`STRIKE_TURN`] over
/// `speed`, so that the Seraphim's one-handed strikes, 1.9 s at 1.54 times the game's speed of
/// 1.25, come 0.86 s apart rather than 0.99 (#707).
pub fn strike_gives_way(
    [_, second]: [f32; 2],
    struck: u8,
    (left, speed): (f32, f32),
    class: u8,
) -> bool {
    let hits = if hits_twice(second, class) { 2 } else { 1 };
    struck >= hits && left <= STRIKE_TURN / speed
}

/// Which of a hero's `count` attack clips a strike plays (`0x5467A0`'s heroes' case of the action
/// 4, docs/re/motions.md, "The heroes' own cases"; #3893): with more than one, a roll `first` of
/// `rand()/32767` at most 0.2 takes one of the others at even odds by a second such roll `second`,
/// `1 + ⌊second · (count − 1)⌋`, held to the last where the original's one roll in 32,768 runs past
/// it; any other roll the first, so that the first plays four times in five. `second` is asked
/// only where `first` takes the others.
pub fn hero_attack(count: usize, first: f32, second: impl FnOnce() -> f32) -> usize {
    if count < 2 || first > 0.2 {
        return 0;
    }
    let others = u16::try_from(count - 1).unwrap_or(u16::MAX);
    let at = (second() * f32::from(others)).floor();
    // Truncated toward zero, the roll at most 1: at most `others` (`_ftol`).
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share of the others' count, from 0 to it"
    )]
    let at = at.clamp(0.0, f32::from(others) - 1.0) as usize;
    1 + at
}

/// The attack slots that the clips' chooser fixes for some types ([`fixed_attack_slot`]).
pub const FIXED_ATTACK_SLOTS: [u16; 3] = [79, 80, 84];

/// The attack slot that the clips' chooser fixes for a creature of the type `kind` holding what
/// is of `class`, whether its model has the slot or not (`0x5467A0` at `0x546BCE`–`0x546C47`;
/// docs/re/motions.md, "The other cases"; #3894): the barbarian 315 and the warriors 689 and 690
/// holding the class 4 or nothing the slot 84; the dragons 52, 74, 88 and 100 to 103 the slot 80;
/// the fire ghoul 73 the slot 79. None for any other, which strikes by its class's slots.
pub fn fixed_attack_slot(kind: u32, class: u8) -> Option<u16> {
    match kind {
        315 | 689 | 690 if matches!(class, 0 | 4) => Some(84),
        52 | 74 | 88 | 100..=103 => Some(80),
        73 => Some(79),
        _ => None,
    }
}

/// The slots whose clips stand in for the slot `slot` where a model lacks it, the first of them
/// that the model has (the models' clip getter `0x4118B0`, docs/re/motions.md, "Where the model
/// lacks the slot"): the slot 89, else 84, else 79 for a slot of 79 to 153; none outside them,
/// where nothing plays and the clip in play goes on.
pub fn stand_ins(slot: u16) -> &'static [u16] {
    if (79..=153).contains(&slot) {
        &[89, 84, 79]
    } else {
        &[]
    }
}

/// The factor that a motion's own `factor` (`MotionDesc +0x9C`, `floats_62[0]` of
/// `tables/motions.ron`) gives its clip's speed: the factor itself where it is not 1, at least
/// 0.8 and below 5.0, else 1 (`0x413610`, docs/re/movement.md, "The motions' own factors"), so
/// that the Mage's bow shoots at 1.4 times its rate and the riding crossbows at 0.8, and the
/// record 0's 0.6, which a slot that the model lacks reads, applies nothing.
pub fn motion_factor(factor: f32) -> f32 {
    if (0.8..5.0).contains(&factor) {
        factor
    } else {
        1.0
    }
}

/// Where in the world's tick a creature goes into its fight, which none orders an action: its
/// first walk, strike or shot waits for its own updates after it (docs/re/ai.md, "The ticks
/// before a fight acts", #4300).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// In its own update, its AI's switch run already: its idle state's take-up (`0x542B20`), a
    /// guard's attack and a follower's taking its master's target (the event `0x100` sent to
    /// itself, `0x4EF150`, `0x4F4044`), and a turned creature's where it waited for a foe.
    Own,
    /// By the behaviour of a turned creature (`0x4EFE3F`), whose idle state gave it the AI's state
    /// 2 at the tick before (`0x544303`): a tick more than [`Entry::Own`].
    Turned,
    /// In the update of the creature that sends it, its own coming after that one's: a group's
    /// alarm (`0x46AE70`), a strike's tail (`0x535C32`), a follower's alert (`0x4E0010`) and a
    /// struck master's call (`0x535E8F`), so that it decides in that tick.
    Sent,
    /// Between two ticks, in no creature's update: the hit of an arrow, a bolt, a hurled item or
    /// an effect's object.
    Between,
}

/// How many of the world's ticks after the tick of its entry `entry` a creature makes its fight's
/// first walk or strike, or with a `ranged` weapon in hand its first shot (`0x4E0300`,
/// `0x4DBFC0`): the melee decides at its first update after the entry and acts at the second,
/// the fight at range shoots at the first (docs/re/ai.md, "The ticks before a fight acts", #4289,
/// #4300).
pub fn entry_ticks(entry: Entry, ranged: bool) -> u8 {
    let melee = match entry {
        Entry::Own | Entry::Between => 2,
        Entry::Turned => 3,
        Entry::Sent => 1,
    };
    melee - u8::from(ranged)
}

/// What a creature gone into its fight, or whose melee is to decide again, does at a tick before
/// its decision acts ([`Mind::takes_up`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeUp {
    /// Its fight acts.
    Acts,
    /// It waits for its fight, a walk it began before going on.
    Waits,
    /// Its melee decides: it stands, a walk it began before stopped (seen, #4300).
    Decides,
}

/// How many ticks after the hero's look wakes a creature whose shot ended it shoots again, its
/// idle handler taking its target up in the look's own tick (`0x542B20`, `0x4E0300`, `0x4DBFC0`;
/// seen, #3312, #3572; docs/re/fight.md, "At range: the AI's state 8"): one with a `ranged`
/// weapon in hand, which takes the AI's state 8 at once, two without, which goes through the
/// melee state 4 first.
pub fn shot_wake(ranged: bool) -> u8 {
    if ranged { 1 } else { 2 }
}

/// The blend over which a creature's shot's end starts its standing clip anew at the rate 1.0
/// (`0x4DCB80`'s sub-state 2 through `0x593320`; seen 0.2 s, #3303), in seconds.
pub const SHOT_END_BLEND: f32 = 0.2;

/// Whether a creature whose shot ended searches a way to its target `woken` world's ticks after
/// the hero's look woke it: its idle handler's search as it takes its target up, in the look's
/// own tick, for one with no `ranged` weapon in hand (`0x4F7710` at `0x544217`; seen, #3572;
/// docs/re/motions.md, "Where the model lacks the slot", #3562), which sets the clip in play to
/// its pace's rate (`0x4F75F0`).
pub fn searches_after_shot(woken: u8, ranged: bool) -> bool {
    !ranged && woken == 0
}

/// Whether a search of a way `elapsed` seconds after a shot's end started the standing clip anew
/// finds that clip in play, its blend over, and sets it to the pace's rate; before, the clip
/// blending out takes the rate, and the standing clip plays on at 1.0 (`0x4F75F0` leaves a clip
/// coming in, `+0x235`; seen 2026-11-23, #3473: 284 of the ice druid's 651 stances).
pub fn search_paces(elapsed: f32) -> bool {
    elapsed >= SHOT_END_BLEND
}

/// Whether a shot's arrow leaves, `done` of its clip played, `a` the clip's first fraction
/// (`MotionDesc +0xA0`, `0x4DD90E`): once what is left of the clip is at most `1 − a` of it, at
/// once for an `a` of 0, at the half for one of 1 or more ([`loose_at`]).
pub fn looses(a: f32, done: f32) -> bool {
    done >= loose_at(a)
}

/// The share of a shot's clip at which its arrow leaves, `a` the clip's first fraction
/// (`MotionDesc +0xA0`, `0x4DD90E`): `a`, 0 for an `a` below 0, the half for one of 1 or more.
pub fn loose_at(a: f32) -> f32 {
    if a >= 1.0 { 0.5 } else { a.max(0.0) }
}

/// How many ticks after its arrow or its bolts a shot that plays a clip ends (`0x4DCB80`'s
/// sub-state 2, `0x4DFD47`; seen, #3312).
pub const SHOT_ENDS_AFTER: u8 = 2;

/// Whether a creature's strike or shot takes its step at this frame (`0x4EA1F0`, `0x4DD8DF`): at
/// a tick of the world (`tick`), or for a strike, not a `shot`, as its clip ends between two
/// (`finished`), which the next tick's thought then sees; a shot at a tick alone (#4315).
pub fn strike_steps(shot: bool, tick: bool, finished: bool) -> bool {
    tick || (!shot && finished)
}

/// Whether a creature's strike or shot ends at this frame: a strike with its clip (`finished`), a
/// `shot` at the [`SHOT_ENDS_AFTER`]th tick after its arrow or its bolts (`after`) alone, whatever
/// is left of its clip, a clip played out before then holding its last pose (`0x4DFD47`; seen,
/// #3312, #4315).
pub fn strike_ends(shot: bool, after: u8, finished: bool) -> bool {
    if shot {
        after >= SHOT_ENDS_AFTER
    } else {
        finished
    }
}

/// Whether the hero's hit lands on a target `distance` away on the ground: within 1.5 times the
/// reach `reach`.
pub fn hero_hits(distance: f32, reach: u32) -> bool {
    distance <= HITS_WITHIN * units(reach)
}

/// Whether the hero's attack ends with the strike that ends: a strike at once or in the air is
/// one, a click elsewhere ends it, and so does its target's death (not `alive`); else it strikes
/// again while the player asks for it (`asked`: the button that sent it still held, or a click
/// since the strike began), as the original's attack action keeps its first half while the button
/// is held, starting the next strike at the hit ([`strike_gives_way`]), and starts it anew at a
/// click during its second (#705).
pub fn attack_ends(at_once: bool, ends: bool, alive: bool, asked: bool) -> bool {
    at_once || ends || !alive || !asked
}

/// The chain of an archer's shots (`+0x210`; docs/re/fight.md, "The shots' chain"): the factor
/// of a shot's speed as the shot starts (`0x4DCCFD`), 1 as the creature is made (`0x52DFB6`),
/// raised by a call to fight that reaches it in mid-shot and set back by its melee, never by a
/// shot itself (#3313). The hero's strikes keep its attack speed: its `+0x210` stays 1 in the
/// original, its button held or clicked (#704).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Chain {
    factor: f32,
}

impl Default for Chain {
    fn default() -> Self {
        Self { factor: 1.0 }
    }
}

impl Chain {
    /// A call to fight in mid-shot (`0x4DC51A`–`0x4DC577`): 0.1 more while below 1.7.
    fn raise(&mut self) {
        if self.factor < CHAIN_MOST {
            self.factor += CHAIN_STEP;
        }
    }

    /// Its melee: back to 1 (`0x4E1443`, `0x4E14EF`, `0x4E0E45`, `0x4E12B3`, `0x4E728D`,
    /// `0x4E8203`).
    fn reset(&mut self) {
        self.factor = 1.0;
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn a_heros_attack_is_its_first_four_times_in_five() {
        // One clip or none, no roll.
        for count in [0, 1] {
            assert_eq!(hero_attack(count, 0.0, || panic!("no second roll")), 0);
        }
        // Above 0.2 the first, without the second roll.
        assert_eq!(hero_attack(5, 0.21, || panic!("no second roll")), 0);
        assert_eq!(hero_attack(5, 1.0, || panic!("no second roll")), 0);
        // At most 0.2 one of the others by the second roll, the last held at its end.
        assert_eq!(hero_attack(5, 0.2, || 0.0), 1);
        assert_eq!(hero_attack(5, 0.0, || 0.249), 1);
        assert_eq!(hero_attack(5, 0.1, || 0.25), 2);
        assert_eq!(hero_attack(5, 0.1, || 0.999), 4);
        assert_eq!(hero_attack(5, 0.1, || 1.0), 4);
        assert_eq!(hero_attack(2, 0.1, || 0.999), 1);
        assert_eq!(hero_attack(3, 0.1, || 0.5), 2);
    }

    #[test]
    fn some_types_strike_by_a_fixed_slot() {
        for kind in [315, 689, 690] {
            assert_eq!(fixed_attack_slot(kind, 0), Some(84));
            assert_eq!(fixed_attack_slot(kind, 4), Some(84));
            assert_eq!(fixed_attack_slot(kind, 1), None);
            assert_eq!(fixed_attack_slot(kind, 3), None);
        }
        for kind in [52, 74, 88, 100, 103] {
            assert_eq!(fixed_attack_slot(kind, 2), Some(80));
        }
        assert_eq!(fixed_attack_slot(73, 1), Some(79));
        for kind in [51, 53, 72, 99, 104, 314, 316, 688, 691] {
            assert_eq!(fixed_attack_slot(kind, 0), None, "{kind}");
        }
        for slot in [84, 80, 79] {
            assert!(FIXED_ATTACK_SLOTS.contains(&slot));
        }
    }

    #[test]
    fn a_minds_deadline_moves_with_the_real_clock_and_a_save_keeps_it() {
        let mut mind = Mind::new(
            Spot::new(10.0, 20.0),
            0x1,
            (false, true),
            None,
            [70.0, 180.0],
            (76, 2),
        );
        mind.cast_deadline = 130.5;
        // A save keeps it from the save's time, 100 s, and a load at 7 s puts it 30.5 s ahead.
        mind.rebase(-100.0);
        assert!((mind.cast_deadline - 30.5).abs() < 1e-9);
        let bytes = serde_json::to_vec(&mind).unwrap();
        let mut back: Mind = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(back, mind);
        back.rebase(7.0);
        assert!((back.cast_deadline - 37.5).abs() < 1e-9);
    }

    #[test]
    fn the_dwarfs_sword_strike_opens_at_its_share_of_the_rate() {
        assert!((strike_clip_share(8, 2, true) - 0.65).abs() < f32::EPSILON);
        // Chained, of another class or another type, at the whole rate.
        assert!((strike_clip_share(8, 2, false) - 1.0).abs() < f32::EPSILON);
        assert!((strike_clip_share(8, 1, true) - 1.0).abs() < f32::EPSILON);
        assert!((strike_clip_share(2, 2, true) - 1.0).abs() < f32::EPSILON);
    }
    use crate::spawning::Rng;
    use crate::ways::{CRITTER, HOSTILE, constructed};

    #[test]
    fn a_creature_sees_the_hero_near_it_and_before_it_on_the_screen() {
        // The original's orc champion of quest 43, probed as its sight ran (#2475): about 19.5°
        // between its heading and the hero on the screen's plane.
        let here = Spot::new(154_154.0, 170_807.0);
        let heading = Spot::new(0.0, -124.0);
        assert!(sees(here, heading, Spot::new(154_261.0, 170_629.0)));
        // Behind it, and beyond the box along x or y.
        assert!(!sees(here, heading, Spot::new(154_154.0, 171_000.0)));
        assert!(!sees(
            here,
            heading,
            Spot::new(154_154.0 + 600.0, 170_807.0)
        ));
        assert!(!sees(
            here,
            heading,
            Spot::new(154_154.0, 170_807.0 - 400.0)
        ));
        // Just within the angle, either way round.
        let east = Spot::new(1.0, -1.0);
        assert!(sees(Spot::default(), east, Spot::new(100.0, -100.0)));
        assert!(!sees(Spot::default(), east, Spot::new(-100.0, 100.0)));
        assert!(sees(Spot::default(), east, Spot::new(100.0, 40.0)));
        assert!(!sees(Spot::default(), east, Spot::new(100.0, 70.0)));
    }

    #[test]
    fn the_heros_look_wakes_for_its_sight_the_hostile_of_bit_0_near_and_the_peaceful() {
        // A hostile creature of the bit 0 within 800, 400 while the hero moves, not fighting.
        assert!(look_wakes(true, 0x1, false, 799.0, false));
        assert!(!look_wakes(true, 0x1, false, 800.0, false));
        assert!(look_wakes(true, 0x1, false, 399.0, true));
        assert!(!look_wakes(true, 0x1, false, 400.0, true));
        assert!(!look_wakes(true, 0x4000, false, 100.0, false));
        assert!(!look_wakes(true, 0x1, true, 100.0, false));
        // One not hostile within the look's range.
        assert!(look_wakes(false, 0, false, RANGE - 1.0, true));
        assert!(!look_wakes(false, 0, false, RANGE, false));
    }

    const SPEEDS: [f32; 2] = [70.0, 140.0];

    #[test]
    fn a_riding_black_rider_charges_through_the_hero_and_rides_away() {
        let mut mind = Mind::new(
            Spot::default(),
            1,
            (false, false),
            None,
            SPEEDS,
            (BLACK_RIDER, 5),
        );
        mind.rides = Some(true);
        let mut dice = Rng::of(1, 2, 2288);
        let (hero, far, near) = (
            Spot::new(0.0, 0.0),
            Spot::new(500.0, 0.0),
            Spot::new(100.0, 0.0),
        );
        // Standing, it charges in one case of eleven, sooner or later; moving, never.
        assert_eq!(mind.charges((far, hero), true, 130.0, &mut dice), None);
        let started = (0..200)
            .find_map(|_| mind.charges((far, hero), false, 130.0, &mut dice))
            .expect("a charge");
        assert_eq!(
            started,
            Pursues::Charges {
                to: hero,
                again: false
            }
        );
        // Far, it runs on at the hero; within the reach less 15, it strikes in passing and rides
        // 400 beyond the hero.
        assert!(matches!(
            mind.charges((far, hero), true, 130.0, &mut dice),
            Some(Pursues::Charges { .. })
        ));
        let Some(Pursues::Passes { to }) = mind.charges((near, hero), true, 130.0, &mut dice)
        else {
            panic!("a strike in passing");
        };
        assert!((to.length() - 400.0).abs() < 0.1 && to.x < 0.0, "{to:?}");
        // Riding away within 300 it rides on; stopped there, another leg.
        assert_eq!(mind.charges((near, hero), true, 130.0, &mut dice), None);
        assert!(matches!(
            mind.charges((near, hero), false, 130.0, &mut dice),
            Some(Pursues::RidesAway { .. })
        ));
    }

    #[test]
    fn a_creature_goes_home_only_far_from_it_and_from_the_hero_in_another_sector() {
        let thief = |level| {
            let mut mind = Mind::new(at(0.0, 0.0), 0x1, (true, true), None, SPEEDS, (313, 14));
            assert!(mind.sent_at());
            mind.level = level;
            mind
        };
        let full = Some((42, 42));
        // Of the hero's level, 3,000 from home: never; 6,000: it goes, the hero 600 off.
        assert!(!thief(1).leash(at(3_000.0, 0.0), (600.0, 1), true, full));
        assert!(thief(1).leash(at(6_000.0, 0.0), (600.0, 1), true, full));
        // Not in melee, nor in its home's sector, nor wounded.
        assert!(!thief(1).leash(at(6_000.0, 0.0), (200.0, 1), true, full));
        assert!(!thief(1).leash(at(6_000.0, 0.0), (600.0, 1), false, full));
        assert!(!thief(1).leash(at(6_000.0, 0.0), (600.0, 1), true, Some((30, 42))));
        // More than 3 levels above the hero, 3,000 from home: it goes; 3 above, not.
        assert!(thief(5).leash(at(3_000.0, 0.0), (600.0, 1), true, full));
        assert!(!thief(4).leash(at(3_000.0, 0.0), (600.0, 1), true, full));
        // Gone, it fights no more.
        let mut gone = thief(1);
        assert!(gone.leash(at(6_000.0, 0.0), (600.0, 1), true, full));
        assert!(!gone.fighting());
    }

    #[test]
    fn a_creature_comes_on_at_a_run_in_29_cases_of_33_one_of_class_5_in_7_of_11() {
        let mut rng = Rng::of(1, 2, 2489);
        let share = |mind: &Mind, rng: &mut Rng| {
            let runs = (0..20_000).filter(|_| mind.comes_on_runs(rng)).count();
            runs as f64 / 20_000.0
        };
        let thief = Mind::new(at(0.0, 0.0), 0x1, (true, true), None, SPEEDS, (313, 14));
        let undead = Mind::new(at(0.0, 0.0), 0x1, (true, true), None, SPEEDS, (32, 5));
        assert!((share(&thief, &mut rng) - 29.0 / 33.0).abs() < 0.015);
        assert!((share(&undead, &mut rng) - 7.0 / 11.0).abs() < 0.015);
        // Its band near the target at a run but for class 5; its step back in 2 of 3.
        assert!(thief.keeps_band_runs(200.0, &mut rng));
        assert!(!undead.keeps_band_runs(200.0, &mut rng));
        assert!(!undead.steps_back_runs(&mut rng));
    }

    #[test]
    fn a_riding_archer_decides_as_any_and_shoots_nearer_than_800_whatever_its_walk_and_line() {
        let mut rng = Rng::of(48, 22, 1);
        let riding = || {
            let mut rider = archer();
            rider.creature = BLACK_RIDER;
            rider.rides = Some(true);
            rider
        };
        // Deciding from 250 to 650 it shoots at once; elsewhere it orders nothing in that tick.
        for d in [250.0, 593.0, 650.0] {
            let mut rider = riding();
            assert!(matches!(
                rider.pursue(&at_range(d, None), || false, &mut rng),
                Some(Pursues::Shoots { .. })
            ));
        }
        let mut rider = riding();
        assert_eq!(
            rider.pursue(&at_range(705.0, None), || false, &mut rng),
            None
        );
        // At the next tick nearer than 800 it shoots, walking or not, with no line, and never
        // backs off nor goes round.
        let walking = Some(Walking {
            target: at(-900.0, 0.0),
            comes_on: true,
            runs: true,
        });
        for (d, walk) in [
            (705.0, None),
            (705.0, walking),
            (120.0, None),
            (799.0, None),
        ] {
            let mut rider = riding();
            rider.deciding = false;
            let next = rider.pursue(&at_range(d, walk), || false, &mut rng);
            assert!(
                matches!(next, Some(Pursues::Shoots { .. })),
                "{d}: {next:?}"
            );
        }
        // At 800 it takes any archer's moves: without a line, the going round.
        let mut rider = riding();
        rider.deciding = false;
        assert!(matches!(
            rider.pursue(&at_range(800.0, None), || false, &mut rng),
            Some(Pursues::GoesRound { .. })
        ));
        // Beyond 800 it comes on at a run; beyond 2,000 it gives up.
        let mut rider = riding();
        rider.deciding = false;
        assert_eq!(
            rider.pursue(&at_range(1080.0, None), || true, &mut rng),
            Some(Pursues::ComesOn {
                runs: true,
                within: COMES_WITHIN
            })
        );
        let mut rider = riding();
        rider.deciding = false;
        assert_eq!(
            rider.pursue(&at_range(2001.0, None), || true, &mut rng),
            Some(Pursues::GivesUp)
        );
        // After a shot it decides again, as any archer: no ride round the hero.
        let mut rider = riding();
        rider.pursue(&at_range(593.0, None), || true, &mut rng);
        assert!(matches!(
            rider.pursue(&at_range(593.0, None), || true, &mut rng),
            Some(Pursues::Shoots { .. })
        ));
        // Attacked from near it goes to melee as any archer, in one case of two as it decides.
        let switched = (0..200)
            .filter(|_| {
                let mut rider = riding();
                matches!(
                    rider.pursue(&attacked(190.0), || true, &mut rng),
                    Some(Pursues::ToMelee(Some(_)))
                )
            })
            .count();
        assert!((60..140).contains(&switched), "{switched}");
    }

    #[test]
    fn the_animals_flags_are_their_two_bits() {
        assert_eq!(WILDS, WILD | WILD_TOO);
        assert_eq!(FARMS, FARM | FARM_LOOSE);
    }

    #[test]
    fn the_animals_write_their_doings_as_they_decide_standing() {
        use crate::spawning::Script;
        let fear = Some(at(50.0, 0.0));
        // A farm animal (class 5): its step away 22, its stroll 23, nothing else changes it.
        let mut cow = Mind::new(at(0.0, 0.0), FARM, (true, true), None, SPEEDS, (524, 5));
        cow.behaves(
            at(0.0, 0.0),
            fear,
            (false, None, true),
            &mut Script::new(vec![1]),
        );
        assert_eq!(cow.activity, activity::STEPS_AWAY);
        assert_eq!(activity_icon(&cow), Some(0x50));
        cow.behaves(
            at(0.0, 0.0),
            None,
            (false, None, true),
            &mut Script::new(vec![0]),
        );
        assert_eq!(cow.activity, activity::FARM_STROLLS);
        cow.behaves(
            at(0.0, 0.0),
            None,
            (false, None, true),
            &mut Script::new(vec![1]),
        );
        assert_eq!(cow.activity, activity::FARM_STROLLS);
        // Walking, it decides nothing and keeps its doing.
        cow.behaves(
            at(0.0, 0.0),
            fear,
            (false, Some(at(9.0, 9.0)), true),
            &mut Script::new(vec![1]),
        );
        assert_eq!(cow.activity, activity::FARM_STROLLS);
        // A wild animal: its flight 24, its stroll 25, and 0 where it does none.
        let mut deer = Mind::new(at(0.0, 0.0), WILD, (true, true), None, SPEEDS, (500, 5));
        deer.behaves(
            at(0.0, 0.0),
            fear,
            (false, None, true),
            &mut Script::new(vec![1]),
        );
        assert_eq!(deer.activity, activity::FLEES);
        deer.behaves(
            at(0.0, 0.0),
            None,
            (false, None, true),
            &mut Script::new(vec![0]),
        );
        assert_eq!(deer.activity, activity::WILD_WALKS);
        deer.behaves(
            at(0.0, 0.0),
            None,
            (false, None, true),
            &mut Script::new(vec![1]),
        );
        assert_eq!(deer.activity, activity::NONE);
        // Far from home it walks back, 25 too.
        deer.behaves(
            at(900.0, 0.0),
            None,
            (false, None, true),
            &mut Script::new(vec![1]),
        );
        assert_eq!(deer.activity, activity::WILD_WALKS);
        // A guard's stroll writes no animal's doing.
        let mut guard = Mind::new(at(0.0, 0.0), GUARD, (true, true), None, SPEEDS, (300, 1));
        guard.activity = activity::GUARDS;
        let stroll = guard.behaves(
            at(0.0, 0.0),
            None,
            (false, None, true),
            &mut Script::new(vec![0]),
        );
        assert!(matches!(stroll, Some((_, Why::Strolls))));
        assert_eq!(guard.activity, activity::GUARDS);
    }

    #[test]
    fn a_townsperson_walks_off_within_250_of_itself() {
        use crate::spawning::Script;
        let to = walks_off(at(100.0, 100.0), &mut Script::new(vec![0, 500]));
        assert_eq!(to, at(-150.0, 350.0));
    }

    #[test]
    fn a_townsperson_shows_its_doing_while_alt_is_held() {
        let mut folk = Mind::new(at(0.0, 0.0), TOWNSFOLK, (true, true), None, SPEEDS, (1, 0));
        assert_eq!(activity_icon(&folk), None);
        folk.activity = activity::GOES_HOME;
        assert_eq!(activity_icon(&folk), Some(0x55));
        folk.activity = activity::TRADER;
        assert_eq!(activity_icon(&folk), Some(0x21));
        folk.activity = activity::TOPICS + 6;
        assert_eq!(activity_icon(&folk), Some(0x47));
        // Past the table, none.
        folk.activity = 40;
        assert_eq!(activity_icon(&folk), None);
        // An animal, and a creature of none of the flags, show none.
        let mut cow = Mind::new(at(0.0, 0.0), TOWNSFOLK, (true, true), None, SPEEDS, (1, 6));
        cow.activity = activity::GOES_HOME;
        assert_eq!(activity_icon(&cow), None);
        let mut foe = Mind::new(at(0.0, 0.0), 0x1, (true, true), None, SPEEDS, (76, 2));
        foe.activity = activity::GOES_HOME;
        assert_eq!(activity_icon(&foe), None);
        // A talker's doing: its talk or a topic.
        let mut dice = Rng::of(1, 2, 3);
        assert!((0..20).all(|_| {
            let doing = folk.talks_of(&mut dice);
            doing == activity::TALKS || (activity::TOPICS..activity::TOPICS + 7).contains(&doing)
        }));
    }

    #[test]
    fn a_magic_skeleton_casts_its_fireball_in_its_band_and_then_stands() {
        use crate::spawning::Script;
        let mut skeleton = Mind::new(at(0.0, 0.0), 0x1, (true, false), None, SPEEDS, (48, 5));
        skeleton.level = 10;
        assert!(skeleton.sent_at());
        let sight = |distance: f32| Pursuit {
            here: at(0.0, 0.0),
            hero: at(distance, 0.0),
            walk: None,
            striking: false,
            health: None,
            target_makes: false,
            listed: None,
            targeted: false,
            hero_size: SIZE,
            outdoors: true,
            strikes_down: false,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
        };
        let cast = CastSight {
            ranged_target: false,
            now: 100.4,
            at_hero: true,
            hero_level: 3,
            held: false,
            uncaged: false,
            elite: false,
            hostiles: 0,
            crowded: false,
            nearest: true,
            scripted: 0,
            hero_low: false,
            followers: 0,
            friends: (false, false),
            id: 0,
            hornets: (0, false),
            hornet_lives: false,
            listed: 0,
            difficulty: Difficulty::Bronze,
            fetzer: None,
            stare: None,
            group_strike: None,
            armed: false,
            leap: None,
        };
        // In its band: no stone (its roll 0), its casting path (1), its cast (2), its deadline's
        // roll (0): five seconds from the clock's whole second.
        let mut rolls = Script::new(vec![0, 1, 2, 0]);
        assert_eq!(
            skeleton.cast(&sight(270.0), &cast, || true, &mut rolls),
            Some(Pursues::Casts {
                spell: crate::spells::FIREBALL,
                variant: 1
            })
        );
        assert_eq!(skeleton.cast_deadline, 105.0);
        // It then stands facing its target for its ten decisions.
        let mut none = Script::new(Vec::new());
        for _ in 0..casts::STANDS {
            assert_eq!(
                skeleton.cast(&sight(270.0), &cast, || true, &mut none),
                Some(Pursues::Faces)
            );
        }
        // Nearer than 240 after its cast, it walks back to 270 from its target.
        let mut rolls = Script::new(vec![0, 1]);
        assert_eq!(
            skeleton.cast(&sight(200.0), &cast, || true, &mut rolls),
            Some(Pursues::KeepsBand(at(-70.0, 0.0)))
        );
        // Walking into its band, it decides nothing until it stands.
        let walking = Pursuit {
            walk: Some(Walking {
                target: at(-70.0, 0.0),
                comes_on: false,
                runs: false,
            }),
            ..sight(200.0)
        };
        assert_eq!(
            skeleton.cast(&walking, &cast, || true, &mut none),
            Some(Pursues::Faces)
        );
        // Coming on to its target, it decides none of its casts, its stands kept.
        skeleton.cast_ends();
        skeleton.stands = 3;
        let coming = Pursuit {
            walk: Some(Walking {
                target: at(200.0, 0.0),
                comes_on: true,
                runs: true,
            }),
            ..sight(500.0)
        };
        assert_eq!(skeleton.cast(&coming, &cast, || true, &mut none), None);
        assert_eq!(skeleton.stands, 3);
        // Its cast over, it takes its melee up from its start: near, it keeps no band, and its
        // deadline still running, it stands.
        skeleton.cast_ends();
        let mut rolls = Script::new(vec![0, 1, 2, 2]);
        assert_eq!(
            skeleton.cast(&sight(200.0), &cast, || true, &mut rolls),
            Some(Pursues::Faces)
        );
        // Off its casting path it fights hand to hand; another type never casts.
        skeleton.stands = 0;
        let mut rolls = Script::new(vec![0, 0]);
        assert_eq!(
            skeleton.cast(&sight(270.0), &cast, || true, &mut rolls),
            None
        );
        let mut goblin = Mind::new(at(0.0, 0.0), 0x1, (true, false), None, SPEEDS, (76, 2));
        assert!(goblin.sent_at());
        assert_eq!(goblin.cast(&sight(270.0), &cast, || true, &mut rolls), None);
    }

    #[test]
    fn a_raised_creature_keeps_of_its_mark_the_0xf000_bits_alone() {
        let mut raised = Mind::new(at(0.0, 0.0), 0x1, (false, false), None, SPEEDS, (76, 2));
        raised.phase = Some(0x9284);
        raised.raised();
        assert_eq!(raised.mark(), 0x9000);
        assert!(!raised.swoops());
        // A mark of none of those bits is cleared whole.
        let mut plain = Mind::new(at(0.0, 0.0), 0x1, (false, false), None, SPEEDS, (76, 2));
        plain.phase = Some(0x0284);
        plain.raised();
        assert_eq!(plain.mark(), 0);
    }

    #[test]
    fn a_struck_creature_turns_on_its_attacker_unless_busy_or_striking() {
        // A dormant goblin of no bit 0 struck: it takes the bit and the state 4, deciding (#3470).
        let mut goblin = Mind::new(at(0.0, 0.0), 0x4000, (false, false), None, SPEEDS, (76, 2));
        assert!(!goblin.fighting);
        assert!(goblin.turns_on(false, false, false));
        assert!(goblin.fighting && goblin.deciding && !goblin.active);
        assert_eq!(goblin.flags & 0x1, 0x1);
        // Busy, in its own strike or in a throw's flight, it keeps what it does, the bit taken all
        // the same.
        for (busy, striking, flying) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let mut other = Mind::new(at(0.0, 0.0), 0x4000, (false, false), None, SPEEDS, (76, 2));
            assert!(!other.turns_on(busy, striking, flying));
            assert!(!other.fighting && other.flags & 0x1 == 0x1);
        }
        // Held, it waits for its timer, its hold as it was (#3622).
        let mut stunned = Mind::new(at(0.0, 0.0), 0x4000, (false, false), None, SPEEDS, (76, 2));
        stunned.stunned(5.0);
        let clock = stunned.clock;
        assert!(!stunned.turns_on(false, false, false));
        assert!(!stunned.fighting && stunned.held() && stunned.flags & 0x1 == 0x1);
        assert_eq!(stunned.clock, clock);
    }

    #[test]
    fn a_dragon_casts_its_meteors_from_beyond_its_reach_and_then_stands() {
        use crate::spawning::Script;
        let mut dragon = Mind::new(at(0.0, 0.0), 0x1, (true, false), None, SPEEDS, (52, 10));
        dragon.level = 30;
        assert!(dragon.sent_at());
        let sight = |distance: f32| Pursuit {
            here: at(0.0, 0.0),
            hero: at(distance, 0.0),
            walk: None,
            striking: false,
            health: None,
            target_makes: false,
            listed: None,
            targeted: false,
            hero_size: SIZE,
            outdoors: true,
            strikes_down: false,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
        };
        let cast = CastSight {
            ranged_target: false,
            now: 0.0,
            at_hero: true,
            hero_level: 3,
            held: false,
            uncaged: false,
            elite: false,
            hostiles: 0,
            crowded: false,
            nearest: true,
            scripted: 0,
            hero_low: false,
            followers: 0,
            friends: (false, false),
            id: 0,
            hornets: (0, false),
            hornet_lives: false,
            listed: 0,
            difficulty: Difficulty::Bronze,
            fetzer: None,
            stare: None,
            group_strike: None,
            armed: false,
            leap: None,
        };
        let far = reach_f32(dragon.size(), SIZE) + casts::DRAGON_BEYOND + 1.0;
        // Far, by its roll of 0: its meteors, with no deadline and no test of the way.
        let mut rolls = Script::new(vec![0]);
        assert_eq!(
            dragon.cast(&sight(far), &cast, || false, &mut rolls),
            Some(Pursues::Casts {
                spell: casts::METEORS,
                variant: 0
            })
        );
        let mut none = Script::new(Vec::new());
        for _ in 0..casts::STANDS {
            assert_eq!(
                dragon.cast(&sight(far), &cast, || false, &mut none),
                Some(Pursues::Faces)
            );
        }
        // By its roll of 1, or nearer, it fights hand to hand.
        let mut rolls = Script::new(vec![1, 0]);
        assert_eq!(dragon.cast(&sight(far), &cast, || true, &mut rolls), None);
        assert_eq!(
            dragon.cast(&sight(far - 2.0), &cast, || true, &mut rolls),
            None
        );
        // Standing off its target within its reach and 400 more, it breathes in two decisions of
        // three, and in the third at a ranged target (#3263); the fire ghoul shoots so.
        let reach = reach_f32(dragon.size(), SIZE);
        for (roll, ranged, breathes) in [
            (1, false, true),
            (2, false, true),
            (0, false, false),
            (0, true, true),
        ] {
            let mut rolls = Script::new(vec![roll]);
            let sighted = CastSight {
                ranged_target: ranged,
                ..cast
            };
            let decided = dragon.cast(&sight(reach + 200.0), &sighted, || true, &mut rolls);
            let breath = Pursues::Casts {
                spell: casts::DRAGON_FIRE,
                variant: 0,
            };
            assert_eq!(decided, breathes.then_some(breath), "{roll} {ranged}");
        }
        let mut none = Script::new(Vec::new());
        assert_eq!(dragon.cast(&sight(reach), &cast, || true, &mut none), None);
        let mut ghoul = Mind::new(at(0.0, 0.0), 0x1, (true, false), None, SPEEDS, (73, 2));
        ghoul.level = 10;
        assert!(ghoul.sent_at());
        let reach = reach_f32(ghoul.size(), SIZE);
        let mut rolls = Script::new(vec![1]);
        assert_eq!(
            ghoul.cast(&sight(reach + 100.0), &cast, || true, &mut rolls),
            Some(Pursues::Casts {
                spell: casts::GHOUL_FIREBALL,
                variant: 0
            })
        );
        let mut rolls = Script::new(vec![0]);
        assert_eq!(
            ghoul.cast(&sight(reach + 100.0), &cast, || true, &mut rolls),
            None
        );
    }

    #[test]
    fn the_medium_spider_shoots_at_each_decision_of_its_melee() {
        use crate::spawning::Script;
        let sight = |comes_on: bool| Pursuit {
            here: at(0.0, 0.0),
            hero: at(100.0, 0.0),
            walk: comes_on.then_some(Walking {
                target: at(100.0, 0.0),
                comes_on: true,
                runs: true,
            }),
            striking: false,
            health: None,
            target_makes: false,
            listed: None,
            targeted: false,
            hero_size: SIZE,
            outdoors: true,
            strikes_down: false,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
        };
        let cast = CastSight {
            ranged_target: false,
            now: 0.0,
            at_hero: true,
            hero_level: 3,
            held: false,
            uncaged: false,
            elite: false,
            hostiles: 0,
            crowded: false,
            nearest: true,
            scripted: 0,
            hero_low: false,
            followers: 0,
            friends: (false, false),
            id: 0,
            hornets: (0, false),
            hornet_lives: false,
            listed: 0,
            difficulty: Difficulty::Bronze,
            fetzer: None,
            stare: None,
            group_strike: None,
            armed: false,
            leap: None,
        };
        let shot = Some(Pursues::Casts {
            spell: casts::SPIDER_SHOT,
            variant: 0,
        });
        let spider = |group| {
            let mut spider = Mind::new(
                at(0.0, 0.0),
                0x1,
                (true, false),
                group,
                SPEEDS,
                (crate::undead::MEDIUM_SPIDER, 0),
            );
            assert!(spider.sent_at());
            spider
        };
        // Of no group, a fill's: at every decision beside its target, whatever the dice.
        let mut lone = spider(None);
        for _ in 0..3 {
            assert_eq!(
                lone.cast(&sight(false), &cast, || true, &mut Script::new(vec![0])),
                shot
            );
        }
        // Of a group: in one decision of three, by a roll of 2 of `0..3`.
        let mut grouped = spider(Some(7));
        assert_eq!(
            grouped.cast(&sight(false), &cast, || true, &mut Script::new(vec![2])),
            shot
        );
        assert_eq!(
            grouped.cast(&sight(false), &cast, || true, &mut Script::new(vec![1])),
            None
        );
        // Coming on, by the approach's roll alone.
        assert_eq!(
            lone.cast(&sight(true), &cast, || true, &mut Script::new(vec![50])),
            None
        );
    }

    #[test]
    fn the_giant_spider_and_the_crab_queen_spit_at_their_melee_decisions() {
        use crate::spawning::Script;
        let sight = |distance: f32| Pursuit {
            here: at(0.0, 0.0),
            hero: at(distance, 0.0),
            walk: None,
            striking: false,
            health: None,
            target_makes: false,
            listed: None,
            targeted: false,
            hero_size: SIZE,
            outdoors: true,
            strikes_down: false,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
        };
        let cast = |ranged_target| CastSight {
            ranged_target,
            now: 0.0,
            at_hero: true,
            hero_level: 3,
            held: false,
            uncaged: false,
            elite: false,
            hostiles: 0,
            crowded: false,
            nearest: true,
            scripted: 0,
            hero_low: false,
            followers: 0,
            friends: (false, false),
            id: 0,
            hornets: (0, false),
            hornet_lives: false,
            listed: 0,
            difficulty: Difficulty::Bronze,
            fetzer: None,
            stare: None,
            group_strike: None,
            armed: false,
            leap: None,
        };
        let spit = Some(Pursues::Casts {
            spell: casts::SPIT,
            variant: 0,
        });
        for creature in [casts::GIANT_SPIDER, casts::CRAB_QUEEN] {
            let mut spitter = Mind::new(
                at(0.0, 0.0),
                0x1,
                (true, false),
                None,
                SPEEDS,
                (creature, 0),
            );
            assert!(spitter.sent_at());
            let reach = reach_f32(spitter.size(), SIZE);
            let mut decide = |distance: f32, ranged, rolls: Vec<u32>| {
                spitter.cast(
                    &sight(distance),
                    &cast(ranged),
                    || true,
                    &mut Script::new(rolls),
                )
            };
            // By the roll of 2, at any distance, within its reach too.
            assert_eq!(decide(1.0, false, vec![2]), spit);
            // Else within its special's band, in two decisions of three, or at an archer.
            assert_eq!(decide(reach + 100.0, false, vec![0, 1]), spit);
            assert_eq!(decide(reach + 100.0, false, vec![0, 0]), None);
            assert_eq!(decide(reach + 100.0, true, vec![0, 0]), spit);
            // Else hand to hand: within its reach, or beyond the band.
            assert_eq!(decide(1.0, false, vec![0, 1]), None);
            assert_eq!(decide(reach + 500.0, false, vec![0, 1]), None);
        }
    }

    #[test]
    fn a_big_demon_casts_coming_on_and_standing_and_walks_about_without_a_way() {
        use crate::spawning::Script;
        let mut demon = Mind::new(at(0.0, 0.0), 0x1, (true, false), None, SPEEDS, (53, 2));
        demon.level = 40;
        assert!(demon.sent_at());
        let sight = |distance: f32, comes_on: bool| Pursuit {
            here: at(0.0, 0.0),
            hero: at(distance, 0.0),
            walk: comes_on.then_some(Walking {
                target: at(distance, 0.0),
                comes_on: true,
                runs: true,
            }),
            striking: false,
            health: None,
            target_makes: false,
            listed: None,
            targeted: false,
            hero_size: SIZE,
            outdoors: true,
            strikes_down: false,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
        };
        let cast = CastSight {
            ranged_target: false,
            now: 0.0,
            at_hero: true,
            hero_level: 3,
            held: false,
            uncaged: false,
            elite: false,
            hostiles: 0,
            crowded: false,
            nearest: true,
            scripted: 0,
            hero_low: false,
            followers: 0,
            friends: (false, false),
            id: 0,
            hornets: (0, false),
            hornet_lives: false,
            listed: 0,
            difficulty: Difficulty::Bronze,
            fetzer: None,
            stare: None,
            group_strike: None,
            armed: false,
            leap: None,
        };
        // Coming on from 600, by its roll below 5: the eye lasers.
        let mut rolls = Script::new(vec![4, 0]);
        assert_eq!(
            demon.cast(&sight(600.0, true), &cast, || true, &mut rolls),
            Some(Pursues::Casts {
                spell: casts::EYE_LASERS,
                variant: 0
            })
        );
        // Standing, in its decision of three with a way: the fire by its choice of 2.
        let mut rolls = Script::new(vec![0, 2]);
        assert_eq!(
            demon.cast(&sight(200.0, false), &cast, || true, &mut rolls),
            Some(Pursues::Casts {
                spell: casts::DEMON_FIRE,
                variant: 0
            })
        );
        // Without a way it walks to a point 280 about its target (the gait 1, #2497), then stands
        // 50 decisions.
        let mut rolls = Script::new(vec![0, 0]);
        assert_eq!(
            demon.cast(&sight(200.0, false), &cast, || false, &mut rolls),
            Some(Pursues::Strolls(at(200.0 + casts::STROLL, 0.0), false))
        );
        let mut none = Script::new(Vec::new());
        for _ in 0..casts::DEMON_STANDS {
            assert_eq!(
                demon.cast(&sight(200.0, false), &cast, || false, &mut none),
                Some(Pursues::Faces)
            );
        }
        // Its other decisions it fights hand to hand.
        let mut rolls = Script::new(vec![1]);
        assert_eq!(
            demon.cast(&sight(200.0, false), &cast, || true, &mut rolls),
            None
        );
    }

    /// A sight of the hero `distance` along `x` from a creature at the origin, of the tests of the
    /// Underworld's hornets and larvae (#2562).
    fn hornets_sight(distance: f32, targeted: bool) -> Pursuit {
        Pursuit {
            here: at(0.0, 0.0),
            hero: at(distance, 0.0),
            walk: None,
            striking: false,
            health: None,
            target_makes: false,
            listed: None,
            targeted,
            hero_size: SIZE,
            outdoors: true,
            strikes_down: false,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
        }
    }

    fn hornets_cast(id: u32, hornets: (u32, bool), hornet_lives: bool) -> CastSight {
        CastSight {
            ranged_target: false,
            now: 50.0,
            at_hero: true,
            hero_level: 3,
            held: false,
            uncaged: false,
            elite: false,
            hostiles: 0,
            crowded: true,
            nearest: false,
            scripted: 0,
            hero_low: false,
            followers: 0,
            friends: (false, false),
            id,
            hornets,
            hornet_lives,
            listed: 0,
            difficulty: Difficulty::Bronze,
            fetzer: None,
            stare: None,
            group_strike: None,
            armed: false,
            leap: None,
        }
    }

    fn fighting(creature: u32) -> Mind {
        let mut mind = Mind::new(
            at(0.0, 0.0),
            0x1,
            (true, false),
            None,
            SPEEDS,
            (creature, 2),
        );
        mind.fighting = true;
        mind
    }

    #[test]
    fn the_ice_druid_and_the_guards_hold_the_hero_and_set_52_turns_the_cage() {
        use crate::spawning::Script;
        let decide = |creature: u32, uncaged: bool, rolls: Vec<u32>| {
            let mut mind = Mind::new(
                at(0.0, 0.0),
                0x1,
                (true, false),
                None,
                SPEEDS,
                (creature, 2),
            );
            mind.fighting = true;
            mind.level = 10;
            let cast = CastSight {
                uncaged,
                ..hornets_cast(0, (0, false), false)
            };
            mind.cast(
                &hornets_sight(600.0, false),
                &cast,
                || true,
                &mut Script::new(rolls),
            )
        };
        let casts = |spell| Some(Pursues::Casts { spell, variant: 0 });
        // A roll of 2 of 4 holds the hero, the deadline's roll after it: the ice druid's and the
        // prince's guards' cage, Anducar's guards' fire.
        assert_eq!(decide(141, false, vec![2, 0]), casts(casts::CAGE));
        assert_eq!(decide(205, false, vec![2, 0]), casts(casts::CAGE));
        assert_eq!(decide(184, false, vec![2, 0]), casts(casts::GUARDS_FIRE));
        // At a hero of set 52 a roll of 0 of 3 turns the cage, an odd coin onto the caster, an
        // even one onto the hero's nearest hostile; a roll of 1 leaves it; the fire never turns.
        let turned = |onto| {
            Some(Pursues::HoldsTurned {
                spell: casts::CAGE,
                onto,
            })
        };
        assert_eq!(
            decide(141, true, vec![2, 0, 0, 1]),
            turned(casts::Turned::Caster)
        );
        assert_eq!(
            decide(205, true, vec![2, 0, 0, 0]),
            turned(casts::Turned::Nearest)
        );
        assert_eq!(decide(141, true, vec![2, 0, 1]), casts(casts::CAGE));
        assert_eq!(
            decide(184, true, vec![2, 0, 0, 1]),
            casts(casts::GUARDS_FIRE)
        );
    }

    #[test]
    fn the_ice_druid_keeps_its_band_orders_itself_and_strolls_about_its_target() {
        use crate::spawning::Script;
        let cast = CastSight {
            ranged_target: false,
            at_hero: false,
            ..hornets_cast(0, (0, false), false)
        };
        // A hero of the size by which the two's reach is 100, five times it within 600.
        let druids = fighting(141).size();
        assert!(druids < 200);
        let sight = |distance: f32| Pursuit {
            hero_size: 200 - druids,
            ..hornets_sight(distance, false)
        };
        let decide = |mind: &mut Mind, sight: &Pursuit, rolls: Vec<u32>| {
            mind.stands = 0;
            mind.cast(sight, &cast, || true, &mut Script::new(rolls))
        };
        // Within five times its reach by 0 of 3: the blades about itself by 1 or 2 of 3.
        let mut druid = fighting(141);
        assert_eq!(
            decide(&mut druid, &sight(300.0), vec![0, 1]),
            Some(Pursues::Casts {
                spell: casts::BLADES,
                variant: 0,
            })
        );
        assert!(druid.cast_ordered && druid.stands == casts::ART_STANDS);
        // Else the BFG by 1 to 5 of 6, the energy bolts by 0.
        let art = |art| Some(Pursues::MakesArt { art });
        let mut druid = fighting(141);
        assert_eq!(
            decide(&mut druid, &sight(499.0), vec![0, 0, 5]),
            art(casts::ICE_DRUIDS_BFG)
        );
        assert!(druid.cast_ordered && druid.stands == casts::ART_STANDS);
        assert_eq!(
            decide(&mut fighting(141), &sight(300.0), vec![0, 0, 0]),
            art(casts::ICE_DRUIDS_BOLTS)
        );
        // Else a run to 280 about its target at a whole degree, standing 3 after.
        let mut druid = fighting(141);
        let Some(Pursues::Strolls(to, true)) = decide(&mut druid, &sight(300.0), vec![2, 90])
        else {
            panic!("the druid strolls");
        };
        assert!((to - at(300.0, casts::STROLL)).length() < 0.01, "{to:?}");
        assert_eq!(druid.stands, casts::ICE_DRUID_STROLL_STANDS);
        assert!(!druid.cast_ordered);
        // From five times its reach it strolls without the order's roll.
        let Some(Pursues::Strolls(to, true)) = decide(&mut fighting(141), &sight(500.0), vec![0])
        else {
            panic!("the druid strolls from afar");
        };
        assert!(
            (to - at(500.0 + casts::STROLL, 0.0)).length() < 0.01,
            "{to:?}"
        );
        // Ordered before, nearer than its band, it walks to its band's point.
        let mut ordered = fighting(141);
        ordered.cast_ordered = true;
        assert_eq!(
            decide(&mut ordered, &sight(100.0), vec![]),
            Some(Pursues::KeepsBand(at(100.0 - casts::BAND_POINT, 0.0)))
        );
        assert!(ordered.banding);
        // Its band by the distance between the two, wherever they stand.
        let aside = Pursuit {
            here: at(1000.0, 0.0),
            hero: at(1300.0, 0.0),
            ..sight(300.0)
        };
        assert!(matches!(
            decide(&mut fighting(141), &aside, vec![2, 0]),
            Some(Pursues::Strolls(_, true))
        ));
        // Beyond 600 too, facing its target while it walks.
        let walking = Pursuit {
            walk: Some(Walking {
                target: at(700.0, 0.0),
                comes_on: false,
                runs: true,
            }),
            ..sight(700.0)
        };
        assert_eq!(
            decide(&mut fighting(141), &walking, vec![]),
            Some(Pursues::Faces)
        );
    }

    #[test]
    fn a_hornet_flanks_the_hero_while_another_of_its_mark_is_listed() {
        use crate::spawning::Script;
        let mut hornet = fighting(casts::HORNET);
        let sight = hornets_sight(300.0, false);
        // Alone, it fights in melee.
        let mut rolls = Script::new(vec![0]);
        assert_eq!(
            hornet.cast(
                &sight,
                &hornets_cast(0, (0, false), false),
                || true,
                &mut rolls
            ),
            None
        );
        // Another that strikes: at once, 400 off for an even id of the low bits 0, the line from
        // the hero to it turned the even way.
        let mut rolls = Script::new(vec![]);
        let Some(Pursues::Strolls(to, true)) = hornet.cast(
            &sight,
            &hornets_cast(0, (1, true), true),
            || true,
            &mut rolls,
        ) else {
            panic!("no flank");
        };
        assert!(((to - at(300.0, 0.0)).length() - 400.0).abs() < 1e-3);
        assert_eq!(to, at(300.0, 0.0) + (at(-1.0, 0.0) * 400.0).turned(-45.0));
        // 550 for the low bits 3, turned the odd way.
        let mut rolls = Script::new(vec![]);
        let Some(Pursues::Strolls(to, true)) = hornet.cast(
            &sight,
            &hornets_cast(7, (1, true), true),
            || true,
            &mut rolls,
        ) else {
            panic!("no flank");
        };
        assert_eq!(to, at(300.0, 0.0) + (at(-1.0, 0.0) * 550.0).turned(45.0));
        // Two that do not strike: a roll of three each, the first 0 flanks.
        let mut rolls = Script::new(vec![2, 0]);
        assert!(matches!(
            hornet.cast(
                &sight,
                &hornets_cast(1, (2, false), true),
                || true,
                &mut rolls
            ),
            Some(Pursues::Strolls(_, true))
        ));
        let mut rolls = Script::new(vec![1, 2]);
        assert_eq!(
            hornet.cast(
                &sight,
                &hornets_cast(1, (2, false), true),
                || true,
                &mut rolls
            ),
            None
        );
    }

    #[test]
    fn the_queen_circles_the_hero_while_another_hornet_lives() {
        use crate::spawning::Script;
        let mut queen = fighting(casts::QUEEN);
        let sight = hornets_sight(300.0, false);
        let mut rolls = Script::new(vec![]);
        let alone = hornets_cast(0, (0, false), false);
        assert_eq!(queen.cast(&sight, &alone, || true, &mut rolls), None);
        // Another lives: 480 off, its angle turned one way for an odd id, the other for an even.
        let turn = casts::QUEEN_TURN.to_degrees();
        let away = at(-1.0, 0.0) * casts::QUEEN_CIRCLE;
        let odd = hornets_cast(1, (0, false), true);
        assert_eq!(
            queen.cast(&sight, &odd, || true, &mut rolls),
            Some(Pursues::Strolls(at(300.0, 0.0) + away.turned(turn), true))
        );
        assert_eq!(queen.stands, casts::QUEEN_STANDS);
        queen.stands = 0;
        let even = hornets_cast(4, (0, false), true);
        assert_eq!(
            queen.cast(&sight, &even, || true, &mut rolls),
            Some(Pursues::Strolls(at(300.0, 0.0) + away.turned(-turn), true))
        );
        // On its way, 100 or more from its point, it walks on; nearer, it decides anew.
        let walking = |target| Pursuit {
            here: at(50.0, 50.0),
            walk: Some(Walking {
                target,
                comes_on: false,
                runs: true,
            }),
            ..sight
        };
        let none = hornets_cast(1, (0, false), false);
        queen.stands = 0;
        assert_eq!(
            queen.cast(&walking(at(50.0, 200.0)), &none, || true, &mut rolls),
            Some(Pursues::Faces)
        );
        queen.stands = 0;
        assert_eq!(
            queen.cast(&walking(at(50.0, 100.0)), &none, || true, &mut rolls),
            None
        );
    }

    #[test]
    fn a_larva_dithers_and_hides_from_the_hero_near_it() {
        use crate::spawning::Script;
        let mut larva = fighting(191);
        let cast = hornets_cast(0, (0, false), false);
        let near = hornets_sight(100.0, false);
        // A roll of 0 of 3: it stands its ten decisions.
        let mut rolls = Script::new(vec![0]);
        assert_eq!(
            larva.cast(&near, &cast, || true, &mut rolls),
            Some(Pursues::Faces)
        );
        assert_eq!(larva.stands, casts::LARVA_STANDS);
        // No straight line to the hero: it stands.
        larva.stands = 0;
        let mut rolls = Script::new(vec![1]);
        assert_eq!(
            larva.cast(&near, &cast, || false, &mut rolls),
            Some(Pursues::Faces)
        );
        // From twice its reach on it fights in melee; within it, it may hide.
        let reach = reach_f32(larva.size(), SIZE);
        larva.stands = 0;
        let mut rolls = Script::new(vec![1]);
        let far = hornets_sight(2.0 * reach, false);
        assert_eq!(larva.cast(&far, &cast, || true, &mut rolls), None);
        larva.stands = 0;
        let mut rolls = Script::new(vec![1, 1, 0]);
        let within = hornets_sight(1.5 * reach, false);
        assert!(matches!(
            larva.cast(&within, &cast, || true, &mut rolls),
            Some(Pursues::Hides { .. })
        ));
        // Finding nowhere to hide, it decides again at once.
        larva.hides_nowhere();
        assert_eq!(larva.stands, 0);
        // Near, by its coin, or attacked whatever the coin, it hides from an angle at random.
        let mut rolls = Script::new(vec![1, 1, 90]);
        assert_eq!(
            larva.cast(&near, &cast, || true, &mut rolls),
            Some(Pursues::Hides { from: 90 })
        );
        larva.stands = 0;
        let mut rolls = Script::new(vec![1, 0, 30]);
        let attacked = hornets_sight(100.0, true);
        assert_eq!(
            larva.cast(&attacked, &cast, || true, &mut rolls),
            Some(Pursues::Hides { from: 30 })
        );
        larva.stands = 0;
        let mut rolls = Script::new(vec![1, 0]);
        assert_eq!(larva.cast(&near, &cast, || true, &mut rolls), None);
        // Its points: 800 from it, 20° apart from the angle, onward.
        let points: Vec<Spot> = hiding_points(at(0.0, 0.0), 90).collect();
        assert_eq!(points.len(), 18);
        assert!((points[0] - at(0.0, 800.0)).length() < 1e-2);
        let second = 110f32.to_radians();
        assert!((points[1] - at(second.cos(), second.sin()) * 800.0).length() < 1e-2);
    }

    #[test]
    fn the_hornet_hunter_charges_in_one_decision_of_three() {
        use crate::spawning::Script;
        let sight = hornets_sight(300.0, false);
        let not_charging = |mind: &mut Mind, rolls: Vec<u32>| {
            !matches!(
                mind.pursue(&sight, || true, &mut Script::new(rolls)),
                Some(Pursues::Charges { .. })
            )
        };
        // Not the roll of 2 of 3: it decides as any other.
        assert!(not_charging(
            &mut fighting(casts::HUNTER),
            vec![1, 0, 0, 0, 0, 0]
        ));
        let mut hunter = fighting(casts::HUNTER);
        assert_eq!(
            hunter.pursue(&sight, || true, &mut Script::new(vec![2])),
            Some(Pursues::Charges {
                to: at(300.0, 0.0),
                again: false
            })
        );
        // Whatever it does: moving too.
        let mut hunter = fighting(casts::HUNTER);
        let at_hunter = (at(300.0, 0.0), at(0.0, 0.0));
        let mut rolls = Script::new(vec![2]);
        assert!(hunter.charges(at_hunter, true, 130.0, &mut rolls).is_some());
        // Another creature charges by no roll, nor a black rider on foot.
        assert!(not_charging(&mut fighting(76), vec![2, 10, 0, 0, 0, 0]));
        assert!(not_charging(
            &mut fighting(BLACK_RIDER),
            vec![10, 0, 0, 0, 0, 0]
        ));
        // A creature riding but no black rider neither.
        let mut riding = fighting(76);
        riding.rides = Some(true);
        assert!(not_charging(&mut riding, vec![10, 0, 0, 0, 0, 0]));
        // A riding one by its roll of 10 of 11, standing alone.
        let mut rider = fighting(BLACK_RIDER);
        rider.rides = Some(true);
        let at_rider = (at(500.0, 0.0), at(0.0, 0.0));
        let roll = |n| Script::new(vec![n]);
        assert!(
            rider
                .charges(at_rider, true, 130.0, &mut roll(10))
                .is_none()
        );
        assert!(
            rider
                .charges(at_rider, false, 130.0, &mut roll(9))
                .is_none()
        );
        assert!(
            rider
                .charges(at_rider, false, 130.0, &mut roll(10))
                .is_some()
        );
    }

    #[test]
    fn a_whole_boss_keeps_back_unless_it_is_the_first_or_attacked() {
        use crate::spawning::Script;
        let sight = |distance: f32, current: u32| Pursuit {
            health: Some((current, 120)),
            here: at(10.0, 10.0),
            hero: at(10.0 + distance, 10.0),
            ..hornets_sight(distance, false)
        };
        let boss = |listed: u32| CastSight {
            ranged_target: false,
            elite: true,
            listed,
            ..hornets_cast(0, (0, false), false)
        };
        let decide = |mind: &mut Mind, sight: &Pursuit, cast: &CastSight, rolls: Vec<u32>| {
            mind.cast(sight, cast, || true, &mut Script::new(rolls))
        };
        let near = sight(270.0, 120);
        // A goblin (the mark 0x400) of no rank, a wounded boss, the first of the list, a list of
        // one, or one the hero attacks: the melee decides.
        let mut goblin = fighting(76);
        let common = CastSight {
            ranged_target: false,
            elite: false,
            ..boss(3)
        };
        assert_eq!(decide(&mut goblin, &near, &common, vec![2, 0]), None);
        assert_eq!(
            decide(&mut goblin, &sight(270.0, 110), &boss(3), vec![2, 0]),
            None
        );
        assert_eq!(goblin.stands, 0);
        let first = CastSight {
            ranged_target: false,
            nearest: true,
            ..boss(3)
        };
        assert_eq!(decide(&mut goblin, &near, &first, vec![2, 0]), None);
        assert_eq!(decide(&mut goblin, &near, &boss(1), vec![2, 0]), None);
        let attacked = Pursuit {
            targeted: true,
            ..near
        };
        assert_eq!(decide(&mut goblin, &attacked, &boss(3), vec![2, 0]), None);
        assert_eq!(goblin.stands, 0);
        // A list of two keeps it back already.
        assert!(decide(&mut goblin, &near, &boss(2), vec![2, 0]).is_some());
        goblin.stands = 0;
        // Missing less than a twelfth (9 of 120 below 10): it walks to 280 from the hero at the
        // angle of its roll, by its roll of 2 of 3, and stands 25 decisions.
        let to = decide(&mut goblin, &sight(270.0, 111), &boss(3), vec![2, 90]);
        let Some(Pursues::Strolls(to, false)) = to else {
            panic!("no keep-back: {to:?}");
        };
        assert!((to - at(280.0, 290.0)).length() < 1e-2, "{to:?}");
        assert_eq!(goblin.stands, casts::KEEP_STANDS);
        // Else by a roll of 4 of 6 the melee decides; else it turns to the hero where the list
        // holds more than three, else by a roll of 4 or 5 of 6.
        let mut goblin = fighting(76);
        assert_eq!(decide(&mut goblin, &near, &boss(3), vec![0, 4]), None);
        assert_eq!(goblin.stands, casts::KEEP_PAUSE);
        goblin.stands = 0;
        let faces = Some(Pursues::Faces);
        assert_eq!(decide(&mut goblin, &near, &boss(4), vec![0, 0]), faces);
        goblin.stands = 0;
        assert_eq!(decide(&mut goblin, &near, &boss(3), vec![0, 0, 4]), faces);
        goblin.stands = 0;
        assert_eq!(decide(&mut goblin, &near, &boss(3), vec![0, 0, 3]), None);
        // Walking, it walks not off.
        goblin.stands = 0;
        let walking = Pursuit {
            walk: Some(Walking {
                target: at(0.0, 0.0),
                comes_on: false,
                runs: false,
            }),
            ..near
        };
        assert_eq!(decide(&mut goblin, &walking, &boss(3), vec![2, 0]), None);
        // At 300 it keeps back; from beyond, it comes on, the melee deciding, for 25 moves; then
        // it keeps back.
        let mut goblin = fighting(76);
        assert!(decide(&mut goblin, &sight(300.0, 120), &boss(3), vec![2, 0]).is_some());
        let mut goblin = fighting(76);
        for _ in 0..24 {
            goblin.stands = 0;
            assert_eq!(
                decide(&mut goblin, &sight(301.0, 120), &boss(3), vec![2, 0]),
                None
            );
        }
        goblin.stands = 0;
        assert!(matches!(
            decide(&mut goblin, &sight(301.0, 120), &boss(3), vec![2, 0]),
            Some(Pursues::Strolls(_, false))
        ));
        // Within 240 it comes on once ordered alone.
        let mut goblin = fighting(76);
        assert!(matches!(
            decide(&mut goblin, &sight(239.0, 120), &boss(3), vec![2, 0]),
            Some(Pursues::Strolls(..))
        ));
        let mut goblin = fighting(76);
        goblin.cast_ordered = true;
        assert_eq!(
            decide(&mut goblin, &sight(239.0, 120), &boss(3), vec![2, 0]),
            None
        );
        goblin.stands = 0;
        assert!(matches!(
            decide(&mut goblin, &sight(240.0, 120), &boss(3), vec![2, 0]),
            Some(Pursues::Strolls(..))
        ));
        // A mark not of the keep-back: its own special.
        let mut hornet = fighting(casts::HORNET);
        assert_eq!(decide(&mut hornet, &near, &boss(3), vec![2, 0]), None);
        // A dragon of no rank casts as ever: the keep-back is no caster's gate.
        let mut dragon = fighting(52);
        let far = hornets_sight(2_000.0, false);
        let cast = hornets_cast(0, (0, false), false);
        assert!((0..2).any(|roll| matches!(
            dragon.cast(&far, &cast, || true, &mut Script::new(vec![roll, 0, 0])),
            Some(Pursues::Casts { .. })
        )));
    }

    #[test]
    fn a_lich_and_an_animated_conjurer_throw_their_traps_by_a_roll_of_three() {
        use crate::spawning::Script;
        let cast = hornets_cast(0, (0, false), false);
        // Point-blank: no test of the distance nor of the way (#2731).
        let near = hornets_sight(10.0, false);
        let trap = |spell| Some(Pursues::Casts { spell, variant: 0 });
        let mut lich = fighting(34);
        let mut dice = Script::new(vec![1, 0]);
        assert_eq!(
            lich.cast(&near, &cast, || false, &mut dice),
            trap(casts::VENOM)
        );
        // The roll of three, and the deadline's.
        assert_eq!(dice.taken(), 2);
        assert_eq!(lich.stands, casts::ART_STANDS);
        assert!(lich.cast_ordered);
        let renewed = cast.now.floor() + f64::from(casts::deadline(lich.level, false, 0, 0));
        assert!((lich.cast_deadline - renewed).abs() < 1e-9);
        // Its deadline not below the clock: melee, whatever the roll.
        lich.stands = 0;
        lich.cast_deadline = cast.now;
        assert_eq!(
            lich.cast(&near, &cast, || true, &mut Script::new(vec![1, 0])),
            None
        );
        lich.cast_deadline = cast.now - 0.5;
        assert_eq!(
            lich.cast(&near, &cast, || true, &mut Script::new(vec![1, 0])),
            trap(casts::VENOM)
        );
        // Rolls of 0 and 2: melee.
        for roll in [0, 2] {
            let mut lich = fighting(34);
            assert_eq!(
                lich.cast(&near, &cast, || true, &mut Script::new(vec![roll, 0])),
                None
            );
        }
        // The animated conjurer its explosive charge.
        let mut conjurer = fighting(81);
        assert_eq!(
            conjurer.cast(&near, &cast, || true, &mut Script::new(vec![1, 0])),
            trap(casts::BOMB)
        );
        assert_eq!(casts::own_mark(34), Some(casts::OwnMark::Trapper));
        assert!(casts::throws_trap(casts::VENOM) && casts::throws_trap(casts::BOMB));
        assert!(!casts::throws_trap(casts::FLOWER_LEAP));
        assert_eq!(casts::clip(casts::VENOM, 34, false), casts::TRAP_CLIP);
        assert_eq!(casts::clip(casts::BOMB, 81, false), casts::TRAP_CLIP);
        // Thrown once less than 0.7 of its clip is left.
        assert!((casts::TRAP_THROWN - 0.3).abs() < 1e-6);
    }

    #[test]
    fn the_underworlds_bosses_order_the_heroes_arts_by_their_rolls() {
        use crate::spawning::Script;
        let cast = hornets_cast(0, (0, false), false);
        let near = hornets_sight(100.0, false);
        let order = |art| Some(Pursues::MakesArt { art });
        let decide = |mind: &mut Mind, sight: &Pursuit, cast: &CastSight, rolls: Vec<u32>| {
            mind.cast(sight, cast, || true, &mut Script::new(rolls))
        };
        // The ice elf champion within its reach and 30, by a roll of 0 of 3, the coin's art.
        let mut champion = fighting(146);
        let reach = reach_f32(champion.size(), SIZE);
        let edge = hornets_sight(reach + casts::ICE_CHAMPION_REACH, false);
        assert_eq!(
            decide(&mut champion, &edge, &cast, vec![0, 0]),
            order(casts::DARK_ELFS_ATTACKE)
        );
        assert_eq!(champion.stands, casts::ART_STANDS);
        assert!(champion.cast_ordered);
        let mut champion = fighting(146);
        assert_eq!(
            decide(&mut champion, &near, &cast, vec![0, 1]),
            order(casts::DARK_ELFS_HARDHIT)
        );
        assert_eq!(decide(&mut fighting(146), &near, &cast, vec![1]), None);
        let beyond = hornets_sight(reach + casts::ICE_CHAMPION_REACH + 1.0, false);
        assert_eq!(decide(&mut fighting(146), &beyond, &cast, vec![0, 0]), None);
        // A hell golem by its roll of 15 p, 3 on bronze: R(1, 100) of 2 passes, of 3 not.
        assert_eq!(
            decide(&mut fighting(204), &near, &cast, vec![1]),
            order(casts::GLADIATORS_ATTACKE)
        );
        assert_eq!(decide(&mut fighting(350), &near, &cast, vec![2]), None);
        // A queen of 0x217 by 50 p, 65 on niobium.
        let niobium = CastSight {
            ranged_target: false,
            difficulty: Difficulty::Niobium,
            ..cast
        };
        assert_eq!(
            decide(&mut fighting(247), &near, &niobium, vec![63]),
            order(casts::DARK_ELFS_ATTACKE)
        );
        assert_eq!(decide(&mut fighting(354), &near, &niobium, vec![64]), None);
        // The rolls and the executors.
        assert!(casts::special_passes(30, Difficulty::Bronze, 5));
        assert!(!casts::special_passes(30, Difficulty::Bronze, 6));
        assert!(casts::special_passes(15, Difficulty::Gold, 11));
        assert!(!casts::special_passes(15, Difficulty::Gold, 12));
        assert_eq!(casts::executor(146), Some(4));
        assert_eq!(casts::executor(204), Some(2));
        assert_eq!(casts::executor(218), Some(5));
        assert_eq!(casts::executor(76), Some(4));
        // `0x5500D0` whole (#2731): a hero's type its own, and those it names.
        assert_eq!(casts::executor(34), Some(4));
        assert_eq!(casts::executor(5), Some(5));
        assert_eq!(casts::executor(80), Some(7));
        assert_eq!(casts::executor(137), Some(3));
        assert_eq!(casts::executor(701), Some(3));
        assert_eq!(casts::executor(141), Some(1));
    }

    #[test]
    fn a_fetzer_chooses_its_phase_once_and_makes_its_art_by_it() {
        use crate::spawning::Script;
        let cast = |fetzer| CastSight {
            ranged_target: false,
            fetzer,
            difficulty: Difficulty::Niobium,
            ..hornets_cast(0, (0, false), false)
        };
        let near = hornets_sight(100.0, false);
        let decide = |mind: &mut Mind, fetzer: Option<bool>, rolls: Vec<u32>| {
            mind.stands = 0;
            mind.cast(&near, &cast(fetzer), || true, &mut Script::new(rolls))
        };
        let art = Some(Pursues::MakesArt {
            art: casts::DARK_ELFS_ATTACKE,
        });
        // No other Fetzer fights the hero: 0x217 at once, standing a decision.
        let mut fetzer = fighting(202);
        assert_eq!(fetzer.mark(), casts::FETZER_CHOOSES);
        assert_eq!(decide(&mut fetzer, None, vec![]), Some(Pursues::Faces));
        assert_eq!(fetzer.mark(), casts::FETZER_PHASE);
        assert_eq!(fetzer.stands, casts::FETZER_STANDS);
        // Then by 50 p, 65 on niobium.
        assert_eq!(decide(&mut fetzer, None, vec![63]), art);
        assert_eq!(decide(&mut fetzer, None, vec![64]), None);
        // Another fights the hero, the hero not attacking it: it waits.
        let mut waiting = fighting(344);
        assert_eq!(
            decide(&mut waiting, Some(false), vec![]),
            Some(Pursues::Faces)
        );
        assert_eq!(waiting.mark(), casts::FETZER_CHOOSES);
        // One that the hero attacks: 0x21B by 0 of 3, else 0x217.
        let mut fast = fighting(202);
        decide(&mut fast, Some(true), vec![0]);
        assert_eq!(fast.mark(), casts::FETZER_FAST);
        let mut plain = fighting(202);
        decide(&mut plain, Some(true), vec![2]);
        assert_eq!(plain.mark(), casts::FETZER_PHASE);
        // 0x21B by 15 p, 19 on niobium; 344 of 0x217 by 30 p, 39.
        assert_eq!(decide(&mut fast, None, vec![17]), art);
        assert_eq!(decide(&mut fast, None, vec![18]), None);
        waiting.phase = Some(casts::FETZER_PHASE);
        assert_eq!(decide(&mut waiting, None, vec![37]), art);
        assert_eq!(decide(&mut waiting, None, vec![38]), None);
        // Struck while it chooses it takes its phase, and keeps it after.
        let mut struck = fighting(202);
        struck.fetzer_struck(0);
        assert_eq!(struck.mark(), casts::FETZER_FAST);
        struck.fetzer_struck(1);
        assert_eq!(struck.mark(), casts::FETZER_FAST);
        let mut other = fighting(344);
        other.fetzer_struck(1);
        assert_eq!(other.mark(), casts::FETZER_PHASE);
        // Of its phase 0x217 a whole boss keeps back as the mark's others.
        assert!(casts::KEEPS_BACK.contains(&other.mark()));
    }

    #[test]
    fn a_brain_footer_stares_by_its_roll_its_deadline_and_its_strength() {
        use crate::spawning::Script;
        let cast = |stare| CastSight {
            ranged_target: false,
            stare,
            ..hornets_cast(0, (0, false), false)
        };
        let near = hornets_sight(300.0, false);
        let decide = |mind: &mut Mind, stare: Option<f32>, clear: bool, rolls: Vec<u32>| {
            mind.stands = 0;
            mind.cast(&near, &cast(stare), || clear, &mut Script::new(rolls))
        };
        // Its roll of 30 p, 6 on bronze: R(1, 100) of 5 passes, of 6 not.
        let mut footer = fighting(203);
        assert_eq!(decide(&mut footer, Some(0.5), true, vec![5, 0]), None);
        assert_eq!(
            decide(&mut footer, Some(0.5), true, vec![4, 0]),
            Some(Pursues::Stares { strength: 0.5 })
        );
        assert_eq!(footer.stands, casts::STARE_STANDS);
        // Its deadline renewed as the casters', from the clock's whole second: none while it runs.
        assert!(footer.cast_deadline > 50.0);
        assert_eq!(decide(&mut footer, Some(0.5), true, vec![0, 0]), None);
        // Nor without a straight line, nor with its deadline more than 100 s ahead.
        let mut footer = fighting(351);
        assert_eq!(decide(&mut footer, Some(0.5), false, vec![0, 0]), None);
        footer.cast_deadline = 151.0;
        assert_eq!(decide(&mut footer, Some(0.5), true, vec![0, 0]), None);
        // Too weak: by a coin it fails, standing and its deadline renewed, or fights in melee.
        let mut weak = fighting(352);
        assert_eq!(decide(&mut weak, None, true, vec![0, 1]), None);
        assert_eq!(
            decide(&mut weak, None, true, vec![0, 0, 0]),
            Some(Pursues::Faces)
        );
        assert_eq!(weak.stands, casts::STARE_STANDS);
        assert!(weak.cast_deadline > 50.0);
        // Its strength by the levels.
        let terms = (0.85, 1.0, 1.1);
        let close = |a: Option<f32>, b: f32| a.is_some_and(|a| (a - b).abs() < 1e-3);
        assert!(close(casts::stare_strength(20, 20, terms), 0.3));
        assert!(close(
            casts::stare_strength(22, 20, terms),
            0.3 + 0.4 * (31.0 / 29.0 - 1.0) / 0.1
        ));
        assert!(close(casts::stare_strength(30, 20, terms), 1.0));
        assert!(close(
            casts::stare_strength(17, 20, terms),
            0.1 + 0.2 * (26.0 / 29.0 - 0.85) / 0.15
        ));
        assert_eq!(casts::stare_strength(15, 20, terms), None);
        // At most 0.04 of the way to UnterExpVoll: none.
        assert_eq!(casts::stare_strength(50, 60, terms), None);
        assert!(casts::stare_strength(51, 60, terms).is_some());
        // Up to the hero's level 10 the threshold is (H + 6)/(H + 9), from 92 (H − 6)/(H + 9).
        assert!(close(
            casts::stare_strength(4, 5, terms),
            0.1 + 0.2 * (13.0 / 14.0 - 11.0 / 14.0) / (1.0 - 11.0 / 14.0)
        ));
        assert!(close(casts::stare_strength(92, 92, terms), 0.3));
        assert_eq!(casts::stare_strength(77, 92, terms), None);
        assert!(casts::stare_strength(80, 92, terms).is_some());
        assert_eq!(casts::stare_strength(179, 200, terms), None);
        // The balance's terms, the installation's defaults.
        assert_eq!(
            crate::fight::Rules::default().weighing_terms(),
            (0.85, 1.0, 1.1)
        );
        // Its kinds by its type.
        assert_eq!(
            casts::stare(203).map(|s| (s.variant, s.whole)),
            Some((10, 2))
        );
        let blue = casts::stare(351).unwrap();
        assert!(blue.spells && !blue.weapon_arts && blue.combos);
        let yellow = casts::stare(352).unwrap();
        assert!(!yellow.spells && yellow.weapon_arts && yellow.combos);
        assert_eq!(casts::stare(76), None);
    }

    #[test]
    fn a_dryad_leaps_near_shoots_far_and_takes_its_bow_once_landed() {
        use crate::spawning::Script;
        let decide = |mind: &mut Mind, sight: &Pursuit, cast: &CastSight, rolls: Vec<u32>| {
            mind.stands = 0;
            mind.cast(sight, cast, || true, &mut Script::new(rolls))
        };
        let to = at(400.0, 0.0);
        let found = CastSight {
            ranged_target: false,
            leap: Some(to),
            ..hornets_cast(0, (0, false), false)
        };
        let none = hornets_cast(0, (0, false), false);
        let mut dryad = fighting(218);
        let reach = reach_f32(dryad.size(), SIZE);
        let near = hornets_sight(2.0 * reach.floor() - 1.0, false);
        let far = hornets_sight(2.0 * reach.floor(), false);
        // Near, in one decision of three, it leaps to the point found, or does nothing special.
        assert_eq!(
            decide(&mut dryad, &near, &found, vec![0]),
            Some(Pursues::Leaps(to))
        );
        assert!(dryad.cast_ordered && dryad.stands == casts::DRYAD_STANDS);
        assert_eq!(decide(&mut fighting(218), &near, &found, vec![1]), None);
        assert_eq!(decide(&mut fighting(218), &near, &none, vec![0]), None);
        // Nothing while it does not fight, or while it strikes.
        let mut idle = fighting(218);
        idle.fighting = false;
        assert_eq!(decide(&mut idle, &near, &found, vec![0]), None);
        let striking = Pursuit {
            striking: true,
            ..near
        };
        assert_eq!(decide(&mut fighting(218), &striking, &found, vec![0]), None);
        // Far, in one of six: 1062 by a roll of 0 of 3, else 1004 or 1008 by a coin; none with a
        // bow, which shoots over it.
        for (rolls, art) in [
            (vec![1, 0], 1062),
            (vec![1, 1, 0], 1004),
            (vec![1, 2, 1], 1008),
        ] {
            assert_eq!(
                decide(&mut fighting(219), &far, &none, rolls),
                Some(Pursues::MakesArt { art }),
                "{art}"
            );
        }
        assert_eq!(decide(&mut fighting(218), &far, &none, vec![0]), None);
        let mut archer = fighting(218);
        archer.ranged = true;
        assert_eq!(decide(&mut archer, &far, &none, vec![1]), None);
        // Landed (`0x210`): far, its bow of the two by a coin; with one, nothing; near, `0x20E`.
        for (coin, bow) in [(0, 1732), (1, 1733)] {
            let mut landed = fighting(218);
            landed.phase = Some(casts::DRYAD_LANDED);
            assert_eq!(
                decide(&mut landed, &far, &none, vec![coin]),
                Some(Pursues::TakesBow(bow))
            );
            assert!(landed.ranged);
        }
        let mut landed = fighting(218);
        landed.phase = Some(casts::DRYAD_LANDED);
        landed.ranged = true;
        assert_eq!(decide(&mut landed, &far, &none, vec![]), None);
        assert_eq!(decide(&mut landed, &near, &none, vec![]), None);
        assert_eq!(landed.mark(), 0x20E);
    }

    #[test]
    fn a_leaps_search_turns_by_a_tenth_from_its_angle_at_300_to_500() {
        use crate::spawning::Script;
        // From the angle 0, the first try 300 off along it; the second 0.1 on, 500 off.
        let mut tries = Vec::new();
        let found = casts::leap_point(at(0.0, 0.0), &mut Script::new(vec![0, 0, 200]), |to| {
            tries.push(to);
            tries.len() == 2
        });
        assert!((tries[0] - at(300.0, 0.0)).length() < 1e-3);
        let second = at(0.1f32.cos() * 500.0, 0.1f32.sin() * 500.0);
        assert_eq!(found, Some(tries[1]));
        assert!((tries[1] - second).length() < 1e-2);
        // None fits: some 603 tries, then none.
        let mut count = 0;
        let mut rng = crate::spawning::Rng::of(1, 2, 3);
        assert_eq!(
            casts::leap_point(at(0.0, 0.0), &mut rng, |_| {
                count += 1;
                false
            }),
            None
        );
        assert!((602..=604).contains(&count), "{count}");
    }

    #[test]
    fn a_minimummy_blinks_throws_runs_or_strikes() {
        use crate::spawning::Script;
        let cast = |elite, group_strike| CastSight {
            ranged_target: false,
            elite,
            group_strike,
            ..hornets_cast(0, (0, false), false)
        };
        let decide = |mind: &mut Mind, sight: &Pursuit, cast: &CastSight, rolls: Vec<u32>| {
            mind.stands = 0;
            mind.cast(sight, cast, || true, &mut Script::new(rolls))
        };
        let boss = cast(true, None);
        // Walking, it walks on.
        let mut mummy = fighting(192);
        let walking = Pursuit {
            walk: Some(Walking {
                target: at(0.0, 0.0),
                comes_on: false,
                runs: false,
            }),
            ..hornets_sight(300.0, false)
        };
        assert_eq!(
            decide(&mut mummy, &walking, &boss, vec![]),
            Some(Pursues::Faces)
        );
        // A boss nearer than 1.5 reaches blinks to 3 reaches from the hero at its angle.
        let reach = reach_f32(mummy.size(), SIZE);
        let near = hornets_sight((1.5 * reach).floor() - 1.0, false);
        let Some(Pursues::BlinksTo(to)) = decide(&mut mummy, &near, &boss, vec![90]) else {
            panic!("no blink");
        };
        assert!(
            (to - (near.hero + at(0.0, 3.0 * reach))).length() < 1e-2,
            "{to:?}"
        );
        assert!((mummy.cast_deadline - 52.0).abs() < 1e-9);
        // Its deadline running, it runs about the hero at 3 reaches, standing 15 decisions.
        let far = hornets_sight(3.0 * reach, false);
        let Some(Pursues::Strolls(to, true)) = decide(&mut mummy, &far, &boss, vec![0]) else {
            panic!("no run");
        };
        assert!(((to - far.hero).length() - 3.0 * reach).abs() < 1e-2);
        assert_eq!(mummy.stands, casts::MUMMY_STANDS);
        // Its deadline passed, by a coin of 0 it takes a dagger into its empty hand, and holding
        // one throws it and 2 to 4 more; Tuktuk whatever its deadline.
        assert_eq!(
            decide(&mut fighting(192), &far, &boss, vec![0]),
            Some(Pursues::TakesDagger)
        );
        let armed = CastSight {
            ranged_target: false,
            armed: true,
            ..boss
        };
        for (roll, more) in [(0, 2), (2, 4)] {
            let mut thrower = fighting(192);
            assert_eq!(
                decide(&mut thrower, &far, &armed, vec![0, roll]),
                Some(Pursues::ThrowsDaggers { more })
            );
            assert!(thrower.cast_ordered && thrower.stands == casts::ART_STANDS);
            assert!((thrower.cast_deadline - 52.0).abs() < 1e-9);
        }
        assert!(matches!(
            decide(&mut fighting(192), &far, &boss, vec![1, 0]),
            Some(Pursues::Strolls(..))
        ));
        let mut tuktuk = fighting(casts::TUKTUK);
        tuktuk.cast_deadline = 100.0;
        assert_eq!(
            decide(&mut tuktuk, &far, &cast(false, None), vec![0]),
            Some(Pursues::TakesDagger)
        );
        // A plain one: two of its group strike, it runs round the hero at 1.5 of its reach and
        // theirs.
        let mut plain = fighting(342);
        let Some(Pursues::Strolls(to, true)) =
            decide(&mut plain, &far, &cast(false, Some(SIZE)), vec![0])
        else {
            panic!("no round");
        };
        let round = (1.5 * reach_f32(plain.size(), SIZE)).floor();
        assert!(((to - far.hero).length() - round).abs() < 1e-2);
        // Else the Gladiator's Attacke by 40 p, 8 on bronze.
        let plain_cast = cast(false, None);
        assert_eq!(
            decide(&mut fighting(343), &far, &plain_cast, vec![6]),
            Some(Pursues::MakesArt {
                art: casts::GLADIATORS_ATTACKE
            })
        );
        assert_eq!(decide(&mut fighting(343), &far, &plain_cast, vec![7]), None);
        // At 1.5 reaches no blink; a deadline at the clock's second is not passed; the daggers'
        // and the plain one's deadlines 2 s on.
        let edge = hornets_sight((1.5 * reach).floor(), false);
        assert!(!matches!(
            decide(&mut fighting(192), &edge, &boss, vec![0, 0]),
            Some(Pursues::BlinksTo(_))
        ));
        let mut due = fighting(192);
        due.cast_deadline = 50.0;
        assert!(matches!(
            decide(&mut due, &far, &boss, vec![0]),
            Some(Pursues::Strolls(..))
        ));
        let mut thrower = fighting(192);
        decide(&mut thrower, &far, &boss, vec![0]);
        assert!((thrower.cast_deadline - 52.0).abs() < 1e-9);
        let mut striker = fighting(343);
        decide(&mut striker, &far, &plain_cast, vec![6]);
        assert!((striker.cast_deadline - 52.0).abs() < 1e-9);
        // The fogs' seconds.
        assert!((casts::blink_fog_seconds(10) - 2.2).abs() < 1e-5);
        assert!((casts::blink_fog_seconds(200) - 6.0).abs() < 1e-5);
    }

    #[test]
    fn a_black_magician_casts_keeps_its_band_and_runs_about() {
        use crate::spawning::Script;
        let mut mage = Mind::new(at(0.0, 0.0), 0x1, (true, false), None, SPEEDS, (266, 2));
        mage.level = 10;
        assert!(mage.sent_at());
        let sight = |distance: f32| Pursuit {
            here: at(0.0, 0.0),
            hero: at(distance, 0.0),
            walk: None,
            striking: false,
            health: None,
            target_makes: false,
            listed: None,
            targeted: false,
            hero_size: SIZE,
            outdoors: true,
            strikes_down: false,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
        };
        let cast = CastSight {
            ranged_target: false,
            now: 50.0,
            at_hero: true,
            hero_level: 3,
            held: false,
            uncaged: false,
            elite: false,
            hostiles: 0,
            crowded: false,
            nearest: true,
            scripted: 0,
            hero_low: false,
            followers: 0,
            friends: (false, false),
            id: 0,
            hornets: (0, false),
            hornet_lives: false,
            listed: 0,
            difficulty: Difficulty::Bronze,
            fetzer: None,
            stare: None,
            group_strike: None,
            armed: false,
            leap: None,
        };
        // At 500: no cage (0), its cast (1), its deadline's roll (0), the fireball (1 of 3).
        let mut rolls = Script::new(vec![0, 1, 0, 1]);
        assert_eq!(
            mage.cast(&sight(500.0), &cast, || true, &mut rolls),
            Some(Pursues::Casts {
                spell: crate::spells::FIREBALL,
                variant: 0
            })
        );
        // Near after its cast, it walks back to 270 from its target.
        let mut rolls = Script::new(vec![0]);
        assert_eq!(
            mage.cast(&sight(200.0), &cast, || true, &mut rolls),
            Some(Pursues::KeepsBand(at(-70.0, 0.0)))
        );
        // At 500, its deadline running: no cast (0), it stays by its roll of 0 of 10.
        let mut rolls = Script::new(vec![0, 0, 0]);
        assert_eq!(
            mage.cast(&sight(500.0), &cast, || true, &mut rolls),
            Some(Pursues::Faces)
        );
        // At 300 without a cast it runs to a point 300 about its target, then stands 3 ticks.
        mage.cast_ordered = false;
        let mut rolls = Script::new(vec![0, 0, 0, 0]);
        assert_eq!(
            mage.cast(&sight(380.0), &cast, || true, &mut rolls),
            Some(Pursues::Strolls(at(680.0, 0.0), true))
        );
        assert_eq!(mage.stands, casts::MAGE_RUN_STANDS);
    }

    #[test]
    fn an_attack_turns_one_of_a_friendly_pair_against_every_side() {
        let (monster, townsman) = ((2, 33), (3, 688));
        // Two monsters, friends: the attacker, hostile to the heroes, turns.
        assert_eq!(attack_sides(monster, Some(monster), false), Sided::Attacker);
        // Two townsfolk: none, but where a group attacks a group, the target.
        assert_eq!(
            attack_sides(townsman, Some(townsman), false),
            Sided::Neither
        );
        assert_eq!(attack_sides(townsman, Some(townsman), true), Sided::Target);
        // Against the hero: a monster is hostile already, a townsman stays its friend.
        assert_eq!(attack_sides(monster, None, false), Sided::Neither);
        assert_eq!(attack_sides(townsman, None, false), Sided::Neither);
        // The side turned is hostile to and from every side.
        assert!(hostile(AGAINST_EVERY_SIDE, 33, 2, 33) && hostile(2, 33, AGAINST_EVERY_SIDE, 33));
    }

    fn at(x: f32, y: f32) -> Spot {
        Spot::new(x, y)
    }

    #[test]
    fn a_group_steps_by_its_fellows_step_each_and_its_home_within_50() {
        let mut thief = Mind::new(at(0.0, 0.0), 0x1, (true, false), Some(3), SPEEDS, (307, 14));
        let mut rng = Rng::of(48, 38, 0);
        for _ in 0..20 {
            let target = thief.fellow_steps(at(100.0, 100.0), at(300.0, -40.0), &mut rng);
            assert!((target.x - 400.0).abs() <= 50.0 && (target.y - 60.0).abs() <= 50.0);
            let home = thief.home - target;
            assert!(home.x.abs() <= 50.0 && home.y.abs() <= 50.0);
        }
    }

    #[test]
    fn a_hire_keeps_the_kept_body_and_the_high_bits_and_drops_the_modes() {
        // The Dark Elf's quest master of the word 0x2000, hired (probed for #4268).
        assert_eq!(hired_flags(0x2000), 0x2100);
        assert_eq!(hired_flags(0), FOLLOWS);
        // A guard's and a townsperson's modes, the boss's and the juggler's bits go.
        assert_eq!(hired_flags(0x4000 | 0x8 | 0x8_0000 | 0x1000_0000), FOLLOWS);
        // A sight pending, the raised dead's and the parting's hold stay, with the high bits.
        let kept = SIGHT | 0x200_0000 | 0x800_0000 | 0x8000_0000 | 0x2_0000 | 0x4_0000;
        assert_eq!(hired_flags(kept | 0xFFF), kept | FOLLOWS);
        assert_eq!(hired_flags(u32::MAX), 0xEFF6_2100);
    }

    #[test]
    fn a_follower_keeps_the_band_of_150_to_240_about_its_master() {
        let master = at(1000.0, 1000.0);
        let off = |d: f32| keeps(at(1000.0 + d, 1000.0), master);
        assert_eq!(off(1_500.5), Keeps::PutNear);
        assert_eq!(off(1_499.0), Keeps::Walks);
        assert_eq!(off(240.5), Keeps::Walks);
        assert_eq!([240.0, 200.0, 149.5].map(off), [Keeps::Stands; 3]);
        assert_eq!(off(149.0), Keeps::StepsOff);
        // On its way to the master it heads again from beyond 270 and stops within 170; stepping
        // off it does neither.
        let way = |d: f32, off| on_the_way(at(1000.0 + d, 1000.0), master, off);
        assert_eq!(way(300.0, false), Some(OnTheWay::HeadsAgain));
        assert_eq!(way(200.0, false), None);
        assert_eq!(way(160.0, false), Some(OnTheWay::Stops));
        assert_eq!(way(100.0, true), None);
        assert_eq!(way(1_600.0, true), Some(OnTheWay::PutNear));
        // Farther than 2,000 it is put near the master whatever it does.
        assert!(pulled(at(3_001.0, 1000.0), master));
        assert!(!pulled(at(2_999.0, 1000.0), master));
    }

    #[test]
    fn an_escort_steps_off_220_at_random_and_stands_far_from_a_fight() {
        let mut dice = crate::spawning::Rng::of(50, 39, 0);
        let master = Spot::new(1_000.0, 2_000.0);
        let points = escort_stepping_off(master, 0, &mut dice);
        assert_eq!(points.len(), 10);
        for (point, on) in points {
            assert!(((point - master).length() - 220.0).abs() < 0.01);
            assert_eq!(on, 0);
        }
        let here = Spot::new(1_000.0, 1_400.0);
        // 600 from its master: it stands while a hostile is near the hero or the master fights.
        assert!(escort_stands(here, master, Some(250.0), false));
        assert!(escort_stands(here, master, None, true));
        assert!(!escort_stands(here, master, Some(350.0), false));
        assert!(!escort_stands(
            Spot::new(1_000.0, 1_600.0),
            master,
            Some(250.0),
            true
        ));
    }

    #[test]
    fn a_healer_heals_its_master_near_and_wounded_out_of_its_band() {
        let master = Spot::new(1_000.0, 2_000.0);
        let at = |d: f32| Spot::new(1_000.0, 2_000.0 - d);
        let heal = u8::try_from(casts::HEAL).unwrap();
        // The novice beside the Vampiress at 40 of 129, and at 86, two thirds whole; not at 87.
        assert!(heals_master(heal, at(100.0), master, (40, 129)));
        assert!(heals_master(heal, at(100.0), master, (86, 129)));
        assert!(!heals_master(heal, at(100.0), master, (87, 129)));
        // Farther than 240 up to 350, not at 350; not in its band, where it does nothing.
        assert!(heals_master(heal, at(300.0), master, (40, 129)));
        assert!(heals_master(heal, at(349.0), master, (40, 129)));
        assert!(!heals_master(heal, at(350.0), master, (40, 129)));
        assert!(!heals_master(heal, at(200.0), master, (40, 129)));
        assert!(heals_master(heal, at(149.0), master, (40, 129)));
        assert!(heals_master(heal, at(241.0), master, (40, 129)));
        // Only the heal's mark.
        assert!(!heals_master(5, at(100.0), master, (40, 129)));
        assert!(!heals_master(0, at(100.0), master, (40, 129)));
        assert_eq!(HEALS_WITHIN, 350.0);
    }

    #[test]
    fn a_follower_steps_off_ahead_of_its_master_then_behind_and_aside() {
        // Each axis by a roll of its own, the y's first: 0 turns it by −50/60, 100 by +50/60.
        struct Rolls(Vec<u32>);
        impl crate::spawning::Dice for Rolls {
            fn below(&mut self, _: u32) -> u32 {
                self.0.remove(0)
            }
        }
        let mut rolls = Rolls(vec![0, 100, 50, 50, 50, 50, 50, 50]);
        let points = stepping_off(at(0.0, 0.0), 0.0, 0, &mut rolls).map(|(point, floor)| {
            // On the ground, on the ground.
            assert_eq!(floor, 0);
            point
        });
        let turn = 50.0_f32 / 60.0;
        let near = |p: Spot, x: f32, y: f32| (p.x - x).abs() < 0.01 && (p.y - y).abs() < 0.01;
        assert!(
            near(points[0], 195.0 * turn.cos(), -195.0 * turn.sin()),
            "{:?}",
            points[0]
        );
        // Then the other way and either side, unturned.
        assert!(points[1].x < -194.9 && points[1].y.abs() < 0.2);
        assert!(near(
            points[2],
            195.0 * 1.51_f32.cos(),
            195.0 * 1.51_f32.sin()
        ));
        assert!(near(
            points[3],
            195.0 * 1.51_f32.cos(),
            -195.0 * 1.51_f32.sin()
        ));
    }

    #[test]
    fn a_follower_on_a_floor_rolls_each_points_floor_before_it() {
        struct Rolls(Vec<(u32, u32)>);
        impl crate::spawning::Dice for Rolls {
            fn below(&mut self, n: u32) -> u32 {
                let (wanted, roll) = self.0.remove(0);
                assert_eq!(n, wanted);
                roll
            }
        }
        // On floor 2: a floor of 0 to 2, then the point's two axes, for each point.
        let mut rolls = Rolls(
            [0, 2, 1, 2]
                .into_iter()
                .flat_map(|floor| [(3, floor), (101, 50), (101, 50)])
                .collect(),
        );
        let points = stepping_off(at(0.0, 0.0), 0.0, 2, &mut rolls);
        assert_eq!(points.map(|(_, floor)| floor), [0, 2, 1, 2]);
        assert!(points[0].0.x > 194.9 && points[1].0.x < -194.9);
    }

    #[test]
    fn a_follower_far_away_is_put_behind_its_master_first() {
        let points: Vec<Spot> = put_near(at(0.0, 0.0), 0.0, 1.0).collect();
        assert_eq!(points.len(), 63);
        assert!((points[0].x + 1024.0).abs() < 0.01 && points[0].y.abs() < 0.01);
        let near: Vec<Spot> = put_near(at(0.0, 0.0), 0.0, 2.0).take(1).collect();
        assert!((near[0].length() - 512.0).abs() < 0.01);
    }

    #[test]
    fn a_follower_takes_the_second_hostile_near_its_master_else_the_masters_target() {
        let wolf = Mind::new(
            Spot::default(),
            FOLLOWS,
            (false, true),
            None,
            SPEEDS,
            (588, 6),
        );
        let master = at(0.0, 0.0);
        assert_eq!(
            wolf.helps(master, Some(1), Some((2, at(300.0, 0.0)))),
            Some(2)
        );
        assert_eq!(
            wolf.helps(master, Some(1), Some((2, at(400.0, 0.0)))),
            Some(1)
        );
        assert_eq!(wolf.helps(master, Some(1), None), Some(1));
        assert_eq!(wolf.helps(master, None, Some((2, at(10.0, 0.0)))), None);
        // A creature that comes at the master sends it within 350, at range 600.
        assert!(defends(master, at(340.0, 0.0), false));
        assert!(!defends(master, at(360.0, 0.0), false));
        assert!(defends(master, at(590.0, 0.0), true));
        // A strike at the master sends it at the second hostile within 300, else the attacker.
        let struck = at(1_000.0, 0.0);
        assert_eq!(answers_strike(struck, 1, Some((2, at(1_290.0, 0.0)))), 2);
        assert_eq!(answers_strike(struck, 1, Some((2, at(1_000.0, 300.0)))), 1);
        assert_eq!(answers_strike(struck, 1, Some((2, at(1_310.0, 0.0)))), 1);
        assert_eq!(answers_strike(struck, 1, None), 1);
        // Sent at a foe it fights, but not twice, and no leash takes it home.
        let mut wolf = wolf;
        assert!(wolf.follows() && wolf.sent_at() && wolf.fighting());
        assert!(!wolf.sent_at());
    }

    #[test]
    fn a_creature_wounded_to_a_third_flees_once_near_a_hero_that_makes_no_art() {
        let goblin = Mind::new(Spot::default(), 0x1, (true, false), None, SPEEDS, (76, 2));
        let health = |current| (current, 72);
        assert!(flees(health(24), 150.0, &goblin, false, 0));
        // More than a third left, too far, the hero making an art or a spell (a plain strike
        // refuses none, #2497), or not this tick: it stays.
        assert!(!flees(health(25), 150.0, &goblin, false, 0));
        assert!(!flees(health(24), 200.0, &goblin, false, 0));
        assert!(!flees(health(24), 150.0, &goblin, true, 0));
        assert!(!flees(health(24), 150.0, &goblin, false, 3));
        // Once a fight, and never a creature of the classes 1 and 5.
        let fled = Mind {
            fled: true,
            ..goblin.clone()
        };
        assert!(!flees(health(10), 150.0, &fled, false, 0));
        let hero_like = Mind::new(Spot::default(), 0x1, (true, false), None, SPEEDS, (7, 1));
        assert!(!flees(health(10), 150.0, &hero_like, false, 0));
    }

    #[test]
    fn a_struck_guard_that_fights_a_living_foe_runs_off_and_the_others_stand() {
        let mut guard = on_guard();
        assert!(!guard.hostile());
        // Out of a fight it stands, and fighting none that lives too.
        assert!(!guard.runs_off_struck(false, false, true));
        guard.fighting = true;
        assert!(guard.runs_off_struck(false, false, true));
        assert!(!guard.runs_off_struck(false, false, false));
        // The hero's follower, a horse, one riding a horse of its own and an animal stand.
        assert!(!guard.runs_off_struck(true, false, true));
        assert!(!guard.runs_off_struck(false, true, true));
        let riding = Mind {
            rides: Some(false),
            ..guard.clone()
        };
        assert!(!riding.runs_off_struck(false, false, true));
        let animal = Mind {
            side: ANIMALS,
            ..guard.clone()
        };
        assert!(!animal.hostile() && !animal.runs_off_struck(false, false, true));
        // One hostile to the hero turns on its attacker instead.
        let mut goblin = Mind::new(Spot::default(), 0x1, (true, false), None, SPEEDS, (76, 2));
        goblin.fighting = true;
        assert!(goblin.hostile() && !goblin.runs_off_struck(false, false, true));
    }

    #[test]
    fn a_struck_creature_runs_off_700_from_its_target_or_about_itself() {
        let mut none = crate::spawning::Script::new(Vec::new());
        // From 10 to 1,000 off its target, 700 beyond its place along the line from it.
        assert_eq!(
            runs_off(at(110.0, 50.0), at(100.0, 50.0), &mut none),
            at(810.0, 50.0)
        );
        assert_eq!(
            runs_off(at(0.0, -1_000.0), at(0.0, 0.0), &mut none),
            at(0.0, -1_700.0)
        );
        // Nearer or farther, a point within 400 of itself along each axis.
        let mut rolls = crate::spawning::Script::new(vec![0, 800, 400, 0]);
        assert_eq!(
            runs_off(at(9.0, 0.0), at(0.0, 0.0), &mut rolls),
            at(-391.0, 400.0)
        );
        assert_eq!(
            runs_off(at(1_001.0, 0.0), at(0.0, 0.0), &mut rolls),
            at(1_001.0, -400.0)
        );
    }

    #[test]
    fn a_creature_ordered_off_runs_on_until_its_run_ends_and_then_comes_on() {
        let sight = Pursuit {
            hero_size: SIZE,
            outdoors: true,
            strikes_down: false,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
            here: at(0.0, 0.0),
            hero: at(300.0, 0.0),
            walk: Some(Walking {
                target: at(-700.0, 0.0),
                comes_on: false,
                runs: true,
            }),
            striking: false,
            health: None,
            target_makes: false,
            listed: None,
            targeted: false,
        };
        let mut guard = on_guard();
        guard.fighting = true;
        // Taking its place about its target, or stepped back, its fight would steer it at its
        // target at once; ordered off, its run goes on.
        for (placing, stepped) in [(Some(true), false), (None, true)] {
            let mut mind = Mind {
                placing,
                stepped,
                ..guard.clone()
            };
            let mut rolls = crate::spawning::Script::new(vec![1; 4]);
            assert!(matches!(
                mind.pursue(&sight, || true, &mut rolls),
                Some(Pursues::ComesOn { .. })
            ));
            let mut mind = Mind {
                placing,
                stepped,
                ..guard.clone()
            };
            mind.ordered_off();
            let mut rolls = crate::spawning::Script::new(vec![1; 4]);
            assert_eq!(mind.pursue(&sight, || true, &mut rolls), None);
        }
        // Its run over, it comes on at its target again.
        let ended = Pursuit {
            walk: None,
            ..sight
        };
        let mut rolls = crate::spawning::Script::new(vec![1; 4]);
        assert!(matches!(
            guard.pursue(&ended, || true, &mut rolls),
            Some(Pursues::ComesOn { .. })
        ));
    }

    #[test]
    fn the_hero_of_set_58_strikes_down_a_creature_that_would_flee_it() {
        let sight = |strikes_down| Pursuit {
            hero_size: SIZE,
            outdoors: true,
            strikes_down,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
            here: at(0.0, 0.0),
            hero: at(150.0, 0.0),
            walk: None,
            striking: false,
            health: Some((10, 72)),
            target_makes: false,
            listed: None,
            targeted: false,
        };
        let mut mind = Mind::new(Spot::default(), 0x1, (true, false), None, SPEEDS, (76, 6));
        mind.fighting = true;
        let mut rolls = crate::spawning::Script::new(vec![0; 4]);
        assert_eq!(
            mind.pursue(&sight(true), || true, &mut rolls),
            Some(Pursues::StruckDown)
        );
        // Struck down, it has not fled, and so may flee or be struck down again.
        assert!(!mind.fled);
        let mut rolls = crate::spawning::Script::new(vec![0; 4]);
        assert!(matches!(
            mind.pursue(&sight(false), || true, &mut rolls),
            Some(Pursues::Flees(_))
        ));
        assert!(mind.fled);
        // The levels: the hero's, twice the difficulty's index and 2 at least the creature's on
        // bronze's scale.
        assert!(struck_down(10, Difficulty::Bronze, 12));
        assert!(!struck_down(10, Difficulty::Bronze, 13));
        assert!(struck_down(10, Difficulty::Niobium, 20));
        assert!(!struck_down(10, Difficulty::Niobium, 21));
    }

    #[test]
    fn the_hero_of_set_60_cages_a_far_ranged_fighter_or_mage() {
        // ⌊30·D⌋: 30 on bronze to 70 on niobium, as the set's two lines tell.
        let chances = Difficulty::ALL.map(bind_chance);
        assert_eq!(chances, [30, 40, 50, 60, 70]);
        assert!(binds(201.0, true, 29, Difficulty::Bronze));
        assert!(!binds(201.0, true, 30, Difficulty::Bronze));
        assert!(binds(201.0, true, 69, Difficulty::Niobium));
        assert!(!binds(200.0, true, 0, Difficulty::Bronze));
        assert!(!binds(500.0, false, 0, Difficulty::Bronze));
        // A bow in hand, a caster's mark of the bits 0x25 or a script's spell.
        assert!(bindable(true, 76, 0));
        assert!(bindable(false, 44, 0));
        assert!(bindable(false, 271, 0));
        assert!(bindable(false, 186, 0));
        assert!(!bindable(false, 76, 0));
        // The magicians of the mark 8 only by their script's spell.
        assert!(!bindable(false, 105, 0));
        assert!(bindable(false, 105, 38));
        assert!(!bindable(false, 202, 0));
    }

    #[test]
    fn a_wounded_crow_takes_off_as_it_flees_outside_a_dungeon() {
        let sight = |outdoors| Pursuit {
            hero_size: SIZE,
            outdoors,
            strikes_down: false,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
            here: at(0.0, 0.0),
            hero: at(150.0, 0.0),
            walk: None,
            striking: false,
            health: Some((10, 72)),
            target_makes: false,
            listed: None,
            targeted: false,
        };
        for (creature, outdoors, flies) in
            [(513, true, true), (513, false, false), (76, true, false)]
        {
            let mut mind = Mind::new(
                Spot::default(),
                0x1,
                (true, false),
                None,
                SPEEDS,
                (creature, 6),
            );
            mind.fighting = true;
            let mut rolls = crate::spawning::Script::new(vec![0; 4]);
            assert!(matches!(
                mind.pursue(&sight(outdoors), || true, &mut rolls),
                Some(Pursues::Flees(_))
            ));
            assert_eq!(mind.flying, flies, "{creature} {outdoors}");
        }
    }

    #[test]
    fn a_fleeing_creature_runs_on_and_a_coming_one_follows_the_hero() {
        let mut goblin = Mind::new(Spot::default(), 0x1, (true, false), None, SPEEDS, (76, 2));
        goblin.fighting = true;
        let mut rng = Rng::of(51, 39, 0);
        // 700 off, the hero far from where its walk heads: a flight runs on (#387), a walk that
        // comes on turns after the hero.
        let sight = |comes_on| Pursuit {
            hero_size: SIZE,
            outdoors: true,
            strikes_down: false,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
            here: at(0.0, 0.0),
            hero: at(150.0, 0.0),
            walk: Some(Walking {
                target: at(-700.0, 0.0),
                comes_on,
                runs: true,
            }),
            striking: false,
            health: Some((72, 72)),
            target_makes: true,
            listed: None,
            targeted: false,
        };
        assert_eq!(goblin.pursue(&sight(false), || true, &mut rng), None);
        assert!(matches!(
            goblin.pursue(&sight(true), || true, &mut rng),
            Some(Pursues::ComesOn { runs: true, .. })
        ));
    }

    /// A bandit with a bow (the type 640, class 3) fighting the hero, deciding.
    fn archer() -> Mind {
        let mut bandit = Mind::new(Spot::default(), 0x1, (true, false), None, SPEEDS, (640, 3));
        bandit.ranged = true;
        bandit.fighting = true;
        bandit
    }

    /// What an archer at the origin sees of the hero at `d` along x, standing or walking.
    fn at_range(d: f32, walk: Option<Walking>) -> Pursuit {
        Pursuit {
            hero_size: SIZE,
            outdoors: true,
            strikes_down: false,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
            here: Spot::default(),
            hero: at(d, 0.0),
            walk,
            striking: false,
            health: Some((72, 72)),
            target_makes: false,
            listed: None,
            targeted: false,
        }
    }

    #[test]
    fn an_archer_shoots_from_250_to_650_as_it_decides_and_in_its_band_as_it_moves() {
        let mut rng = Rng::of(48, 38, 1);
        for d in [250.0, 400.0, 650.0] {
            let mut bandit = archer();
            assert!(
                matches!(
                    bandit.pursue(&at_range(d, None), || true, &mut rng),
                    Some(Pursues::Shoots { .. })
                ),
                "{d}"
            );
        }
        // At 700 it orders nothing as it decides, its walk going on, and shoots in its band along
        // a straight line at the next tick (#4306), but not while its shot plays.
        let mut bandit = archer();
        let strolling = Some(Walking {
            target: at(0.0, 300.0),
            comes_on: false,
            runs: false,
        });
        assert_eq!(
            bandit.pursue(&at_range(700.0, strolling), || true, &mut rng),
            None
        );
        let shot = bandit.pursue(&at_range(700.0, None), || true, &mut rng);
        assert!(matches!(shot, Some(Pursues::Shoots { .. })), "{shot:?}");
        let playing = Pursuit {
            striking: true,
            ..at_range(400.0, None)
        };
        assert_eq!(bandit.pursue(&playing, || true, &mut rng), None);
        // A shot leaves its chain as it is; a call of its group in mid-shot raises the next.
        let mut chains: Vec<f32> = (0..10)
            .filter_map(
                |_| match bandit.pursue(&at_range(400.0, None), || true, &mut rng) {
                    Some(Pursues::Shoots { chain, .. }) => Some(chain),
                    _ => None,
                },
            )
            .collect();
        assert_eq!(chains.len(), 10);
        assert!(chains.iter().all(|&chain| chain == 1.0), "{chains:?}");
        bandit.group = Some(1);
        bandit.called_mid_shot(1);
        chains.clear();
        if let Some(Pursues::Shoots { chain, .. }) =
            bandit.pursue(&at_range(400.0, None), || true, &mut rng)
        {
            chains.push(chain);
        }
        assert_eq!(chains.len(), 1);
        assert!((chains[0] - 1.1).abs() < 1e-5, "{chains:?}");
    }

    #[test]
    fn an_archer_backs_off_at_a_run_or_at_a_walk_backwards() {
        assert_eq!(backs_off_how(0, 3), (true, false));
        assert_eq!(backs_off_how(1, 3), (false, true));
        // Class 5 walks where another runs.
        assert_eq!(backs_off_how(0, 5), (false, false));
        assert_eq!(backs_off_how(1, 5), (false, true));
    }

    #[test]
    fn an_archer_backs_off_ten_times_then_shoots_near() {
        let mut rng = Rng::of(48, 38, 2);
        let mut bandit = archer();
        // Deciding, it orders nothing (#4306).
        assert_eq!(
            bandit.pursue(&at_range(200.0, None), || true, &mut rng),
            None
        );
        let (mut runs, mut walks) = (0, 0);
        for _ in 0..10 {
            match bandit.pursue(&at_range(200.0, None), || true, &mut rng) {
                // As far again from the hero, away from it.
                Some(Pursues::BacksOff {
                    to,
                    runs: run,
                    backwards,
                }) => {
                    assert!((to - at(-200.0, 0.0)).length() < 1e-3, "{to:?}");
                    // Backwards at a walk alone.
                    assert!(!(run && backwards));
                    if run {
                        runs += 1;
                    } else {
                        assert!(backwards);
                        walks += 1;
                    }
                }
                other => panic!("{other:?}"),
            }
        }
        assert!(runs > 0 && walks > 0, "{runs} {walks}");
        // While it walks, it walks on; the eleventh time it shoots where it stands.
        let walking = Some(Walking {
            target: at(-200.0, 0.0),
            comes_on: false,
            runs: false,
        });
        let mut fresh = archer();
        fresh.deciding = false;
        assert_eq!(
            fresh.pursue(&at_range(200.0, walking), || true, &mut rng),
            None
        );
        assert!(matches!(
            bandit.pursue(&at_range(200.0, None), || true, &mut rng),
            Some(Pursues::Shoots { .. })
        ));
        // A shot counts the backs anew, its next decision a tick before its back off.
        assert_eq!(
            bandit.pursue(&at_range(200.0, None), || true, &mut rng),
            None
        );
        assert!(matches!(
            bandit.pursue(&at_range(200.0, None), || true, &mut rng),
            Some(Pursues::BacksOff { .. })
        ));
    }

    #[test]
    fn an_archer_comes_on_from_afar_goes_round_without_a_line_and_gives_up_beyond_2000() {
        let mut rng = Rng::of(48, 38, 3);
        let mut bandit = archer();
        // Deciding, it orders nothing; it comes on at the next tick (#4306).
        assert_eq!(
            bandit.pursue(&at_range(900.0, None), || true, &mut rng),
            None
        );
        assert_eq!(
            bandit.pursue(&at_range(900.0, None), || true, &mut rng),
            Some(Pursues::ComesOn {
                runs: false,
                within: 450.0
            })
        );
        // Coming on after the hero, it walks on; the hero gone elsewhere, it turns after it.
        let coming = |target| {
            Some(Walking {
                target,
                comes_on: true,
                runs: false,
            })
        };
        assert_eq!(
            bandit.pursue(&at_range(900.0, coming(at(900.0, 0.0))), || true, &mut rng),
            None
        );
        assert!(matches!(
            bandit.pursue(&at_range(900.0, coming(at(600.0, 0.0))), || true, &mut rng),
            Some(Pursues::ComesOn { .. })
        ));
        // In the band without a straight line, it goes round the hero, keeping its distance.
        for _ in 0..50 {
            let Some(Pursues::GoesRound { to, within, .. }) =
                bandit.pursue(&at_range(500.0, None), || false, &mut rng)
            else {
                panic!("goes round");
            };
            let hero = at(500.0, 0.0);
            let turned = (to - hero).y.atan2(-(to - hero).x).to_degrees().abs();
            assert!(
                ((to - hero).length() - 500.0).abs() < 0.01 && turned <= 30.01,
                "{to:?}"
            );
            assert_eq!(within, 25.0);
        }
        assert_eq!(
            bandit.pursue(&at_range(2100.0, None), || true, &mut rng),
            Some(Pursues::GivesUp)
        );
        assert_eq!(
            bandit.pursue(&at_range(400.0, None), || true, &mut rng),
            None
        );
    }

    #[test]
    fn an_archer_gives_up_after_its_shot_a_hero_gone_beyond_800_or_out_of_its_line() {
        let mut rng = Rng::of(48, 38, 4);
        // A shot from 630, the hero then at `d`, with a straight line or not.
        let after_shot = |d: f32, line: bool, rng: &mut Rng| {
            let mut bandit = archer();
            let shot = bandit.pursue(&at_range(630.0, None), || true, rng);
            assert!(matches!(shot, Some(Pursues::Shoots { .. })), "{shot:?}");
            let next = bandit.pursue(&at_range(d, None), || line, rng);
            (next, bandit.fighting)
        };
        // Seen in the original: the thief of 50,41 dropped its target at 875 and 940 (#972); at
        // 800 it is no longer within.
        for d in [800.0, 875.0, 940.0] {
            assert_eq!(
                after_shot(d, true, &mut rng),
                (Some(Pursues::GivesUp), false)
            );
        }
        assert_eq!(
            after_shot(500.0, false, &mut rng),
            (Some(Pursues::GivesUp), false)
        );
        // Within 800 along its line, it decides again: it shoots from 250 to 650, else it orders
        // nothing and acts in its band at the next tick (#4306).
        assert!(matches!(
            after_shot(630.0, true, &mut rng),
            (Some(Pursues::Shoots { .. }), true)
        ));
        assert_eq!(after_shot(750.0, true, &mut rng), (None, true));
        let mut bandit = archer();
        bandit.pursue(&at_range(630.0, None), || true, &mut rng);
        bandit.pursue(&at_range(750.0, None), || true, &mut rng);
        assert!(matches!(
            bandit.pursue(&at_range(750.0, None), || true, &mut rng),
            Some(Pursues::Shoots { .. })
        ));
        // Before any shot, as its fight starts, it comes on from beyond 800.
        let mut bandit = archer();
        assert_eq!(
            bandit.pursue(&at_range(875.0, None), || true, &mut rng),
            None
        );
        assert!(matches!(
            bandit.pursue(&at_range(875.0, None), || true, &mut rng),
            Some(Pursues::ComesOn { .. })
        ));
        // A player's follower keeps its foe.
        let hired = |d| Pursuit {
            hired: true,
            ..at_range(d, None)
        };
        let mut follower = archer();
        follower.pursue(&hired(630.0), || true, &mut rng);
        assert_eq!(follower.pursue(&hired(875.0), || true, &mut rng), None);
        assert!(matches!(
            follower.pursue(&hired(875.0), || true, &mut rng),
            Some(Pursues::ComesOn { .. })
        ));
    }

    #[test]
    fn a_players_follower_goes_to_no_melee_from_its_bow() {
        let mut rng = Rng::of(48, 38, 9);
        // Its foe striking it from near, it neither switches as it decides nor as it would back
        // off: it backs off at the next tick, its band kept (#4309).
        let struck = Pursuit {
            hired: true,
            ..attacked(190.0)
        };
        for _ in 0..100 {
            let mut follower = archer();
            assert_eq!(follower.pursue(&struck, || true, &mut rng), None);
            let next = follower.pursue(&struck, || true, &mut rng);
            assert!(matches!(next, Some(Pursues::BacksOff { .. })), "{next:?}");
        }
    }

    /// The rolls of `rolls` in turn, each checked against the bound asked for: a scripted
    /// `rand() % n`.
    fn scripted(rolls: &[u32]) -> impl FnMut(u32) -> u32 + '_ {
        let mut rolls = rolls.iter();
        move |n| {
            let roll = *rolls.next().expect("a roll scripted");
            assert!(roll < n, "{roll} of {n}");
            roll
        }
    }

    #[test]
    fn the_switch_to_melee_rolls_its_weapon_and_the_bit_in_the_originals_order() {
        // A bandit (640, class 3): a coin to go, then the weapon, then the bit in three of four.
        let bandit = |rolls: &[u32]| melee_switch(640, 3, &mut scripted(rolls));
        assert_eq!(bandit(&[0]), None);
        assert_eq!(bandit(&[1, 0, 1]), Some((SWORD, true)));
        assert_eq!(bandit(&[1, 0, 0]), Some((SWORD, false)));
        assert_eq!(bandit(&[1, 3, 0, 3]), Some((DAGGER, true)));
        assert_eq!(bandit(&[1, 1, 1, 1, 2]), Some((STREITKOLBEN, true)));
        assert_eq!(bandit(&[1, 2, 2, 0, 1]), Some((SWORD_BASTARD, true)));
        // Of class 5, no bit and no roll for it, but the black rider (256) as the others.
        assert_eq!(
            melee_switch(300, 5, &mut scripted(&[1, 0])),
            Some((SWORD, false))
        );
        assert_eq!(
            melee_switch(BLACK_RIDER, 5, &mut scripted(&[1, 0, 1])),
            Some((SWORD, true))
        );
        // The goblin warrior (76) only when a roll of three comes 1, then as the others.
        let goblin = |rolls: &[u32]| melee_switch(GOBLIN_WARRIOR, 8, &mut scripted(rolls));
        assert_eq!(goblin(&[1, 0, 0]), Some((SWORD, false)));
        assert_eq!(goblin(&[1, 0, 2]), Some((SWORD, false)));
        assert_eq!(goblin(&[1, 0, 1, 3]), Some((SWORD, true)));
        assert_eq!(goblin(&[1, 0, 1, 0]), Some((SWORD, false)));
        // The bow taken again, by a coin.
        assert_eq!(bow(&mut scripted(&[0])), BOW_SHORT);
        assert_eq!(bow(&mut scripted(&[1])), BOW_LONG);
    }

    /// What an archer at the origin sees of the hero at `d` along x attacking it, standing.
    fn attacked(d: f32) -> Pursuit {
        Pursuit {
            targeted: true,
            ..at_range(d, None)
        }
    }

    #[test]
    fn an_archer_attacked_from_near_goes_to_melee_in_one_case_of_two_as_it_decides_or_backs_off() {
        let mut rng = Rng::of(48, 38, 4);
        let (mut melee, mut weapons, mut bits) = (0, HashSet::new(), 0);
        for _ in 0..400 {
            let mut bandit = archer();
            // Its switch as it decides, else its back off at the next tick (#4306).
            let next = bandit
                .pursue(&attacked(190.0), || true, &mut rng)
                .or_else(|| bandit.pursue(&attacked(190.0), || true, &mut rng));
            match next {
                Some(Pursues::ToMelee(Some(weapon))) => {
                    melee += 1;
                    weapons.insert(weapon);
                    bits += u32::from(bandit.takes_bow);
                    assert!(!bandit.ranged);
                    // Its melee decides at its next tick and acts at the one after (#4308).
                    assert_eq!(
                        [(); 2].map(|()| bandit.takes_up()),
                        [TakeUp::Decides, TakeUp::Acts]
                    );
                }
                // Not this time: it backs off, as one not attacked.
                Some(Pursues::BacksOff { .. }) => {}
                other => panic!("{other:?}"),
            }
        }
        // A coin as it decides, and another as it would back off: three cases of four.
        assert!((250..350).contains(&melee), "{melee}");
        assert_eq!(weapons.len(), 4);
        assert!(bits * 4 > melee * 2 && bits < melee, "{bits} of {melee}");
        // Not attacked, or attacked from beyond 1.5 times the reach, it never goes.
        for sight in [at_range(190.0, None), attacked(200.0)] {
            for _ in 0..50 {
                let mut bandit = archer();
                assert_eq!(bandit.pursue(&sight, || true, &mut rng), None);
                let next = bandit.pursue(&sight, || true, &mut rng);
                assert!(matches!(next, Some(Pursues::BacksOff { .. })), "{next:?}");
            }
        }
        // Backing off, it goes only once it stands.
        let mut backing = archer();
        backing.deciding = false;
        let walking = Some(Walking {
            target: at(-190.0, 0.0),
            comes_on: false,
            runs: false,
        });
        let sight = Pursuit {
            targeted: true,
            ..at_range(190.0, walking)
        };
        assert_eq!(backing.pursue(&sight, || true, &mut rng), None);
        let gone = (0..100)
            .filter(|_| {
                let mut standing = archer();
                standing.deciding = false;
                matches!(
                    standing.pursue(&attacked(190.0), || true, &mut rng),
                    Some(Pursues::ToMelee(Some(_)))
                )
            })
            .count();
        assert!((25..75).contains(&gone), "{gone}");
    }

    #[test]
    fn a_creature_that_went_to_melee_from_its_bow_takes_one_beyond_its_reach_and_100() {
        let mut rng = Rng::of(48, 38, 5);
        let mut bandit = archer();
        while !matches!(
            bandit.pursue(&attacked(190.0), || true, &mut rng),
            Some(Pursues::ToMelee(Some(_)))
        ) || !bandit.takes_bow
        {
            bandit = archer();
        }
        // In melee now: it comes on at the hero within its reach + 100.
        assert!(matches!(
            bandit.pursue(&attacked(230.0), || true, &mut rng),
            Some(Pursues::ComesOn { .. })
        ));
        // Beyond, coming on or not, it takes a bow and fights at range again, the bit cleared.
        let coming = Some(Walking {
            target: at(231.0, 0.0),
            comes_on: true,
            runs: true,
        });
        let taken = bandit.pursue(&at_range(231.0, coming), || true, &mut rng);
        assert!(
            matches!(taken, Some(Pursues::TakesBow(BOW_SHORT | BOW_LONG))),
            "{taken:?}"
        );
        assert!(bandit.ranged && !bandit.takes_bow);
        assert!(matches!(
            bandit.pursue(&at_range(400.0, None), || true, &mut rng),
            Some(Pursues::Shoots { .. })
        ));
        // A creature that started in melee never takes a bow.
        let mut goblin = goblin();
        assert!(matches!(
            goblin.pursue(&at_range(400.0, None), || true, &mut rng),
            Some(Pursues::ComesOn { .. })
        ));
    }

    #[test]
    fn an_archer_of_class_5_within_150_goes_to_melee_in_one_case_of_four_with_its_bow_away() {
        let mut rng = Rng::of(48, 38, 6);
        let skeleton = || {
            let mut skeleton = archer();
            skeleton.class = 5;
            skeleton
        };
        let gone = (0..400)
            .filter(|_| {
                let mut archer = skeleton();
                match archer.pursue(&at_range(140.0, None), || true, &mut rng) {
                    Some(Pursues::ToMelee(None)) => {
                        assert!(!archer.ranged && !archer.takes_bow);
                        true
                    }
                    _ => false,
                }
            })
            .count();
        assert!((60..140).contains(&gone), "{gone}");
        for _ in 0..50 {
            let mut archer = skeleton();
            assert_eq!(
                archer.pursue(&at_range(160.0, None), || true, &mut rng),
                None
            );
            let next = archer.pursue(&at_range(160.0, None), || true, &mut rng);
            assert!(matches!(next, Some(Pursues::BacksOff { .. })), "{next:?}");
        }
        // Not at 150 itself; the distance is the hero's from where the archer stands.
        for _ in 0..50 {
            let next = skeleton().pursue(&at_range(150.0, None), || true, &mut rng);
            assert!(!matches!(next, Some(Pursues::ToMelee(_))), "{next:?}");
        }
        let away = Pursuit {
            here: at(1_000.0, 0.0),
            hero: at(1_140.0, 0.0),
            ..at_range(140.0, None)
        };
        let gone = (0..100)
            .filter(|_| {
                let next = skeleton().pursue(&away, || true, &mut rng);
                matches!(next, Some(Pursues::ToMelee(None)))
            })
            .count();
        assert!(gone > 0, "{gone}");
        // The black rider (256, class 5) on foot, of the mark 10, keeps his bow.
        let rider = || {
            let mut rider = Mind::new(Spot::default(), 0x1, (true, false), None, SPEEDS, (256, 5));
            rider.ranged = true;
            rider.fighting = true;
            rider
        };
        assert_eq!(rider().mark(), KEEPS_BOW_MARK);
        for _ in 0..100 {
            let next = rider().pursue(&at_range(140.0, None), || true, &mut rng);
            assert!(!matches!(next, Some(Pursues::ToMelee(_))), "{next:?}");
        }
    }

    #[test]
    fn a_flyer_of_the_mark_2_takes_its_swoop_by_a_roll_and_strikes_not_on_the_point() {
        use crate::spawning::Script;
        let at = |x, y| Spot::new(x, y);
        let target = at(1_000.0, 500.0);
        let off = |x, y| target + at(x, y);
        // The gargoyle 02 (61), of the mark 2.
        let mut gargoyle = Mind::new(off(300.0, 0.0), 0x1, (true, false), None, SPEEDS, (61, 0));
        assert_eq!(gargoyle.mark(), SWOOPS_BY_ROLL);
        assert!(!gargoyle.swoops());
        gargoyle.fighting = true;
        let sight = |here: Spot| Pursuit {
            hero: target,
            ..listed(here, 0, here)
        };
        let reach = reach_f32(gargoyle.size(), SIZE);
        // On the ground, a roll of 0 of 4: no swoop.
        let next = gargoyle.pursue(
            &sight(off(reach + 100.0, 0.0)),
            || true,
            &mut Script::new(vec![0; 8]),
        );
        assert!(!matches!(next, Some(Pursues::Swoops { .. })), "{next:?}");
        assert!(!gargoyle.flying);
        // By a roll of 3 it takes its swoop and flies at its target, aloft.
        let next = gargoyle.pursue(
            &sight(off(reach + 100.0, 0.0)),
            || true,
            &mut Script::new(vec![3; 8]),
        );
        assert!(
            matches!(next, Some(Pursues::Swoops { strikes: false, .. })),
            "{next:?}"
        );
        assert!(gargoyle.swoops() && gargoyle.swooping());
        // On its target's own point its pass strikes nothing, and flies at it again.
        let next = gargoyle.pursue(&sight(target), || true, &mut Script::new(vec![0; 8]));
        assert!(
            matches!(next, Some(Pursues::Swoops { strikes: false, .. })),
            "{next:?}"
        );
        // Within its band, its pass strikes and moves its home to its place.
        let here = off(reach - SWOOP_BAND - 1.0, 0.0);
        let next = gargoyle.pursue(&sight(here), || true, &mut Script::new(vec![0; 8]));
        assert!(
            matches!(next, Some(Pursues::Swoops { strikes: true, .. })),
            "{next:?}"
        );
        assert_eq!(gargoyle.home, here);
        // Sharifo's mark of many bits takes no swoop.
        let sharifo = Mind::new(target, 0x1, (true, false), None, SPEEDS, (701, 0));
        assert!(!sharifo.swoops_by_roll());
    }

    #[test]
    fn the_marks_swoop_by_their_whole_values_not_their_bits() {
        use crate::spawning::Script;
        let at = |x, y| Spot::new(x, y);
        let target = at(1_000.0, 500.0);
        // The dark elf 319 (the Wood Elf's companion) and Sharifo 701, of the marks `0x1FF` and
        // `0x1FE`, hold the bits of `0x80` and `0x100` but are neither (#3972).
        for creature in [319, 320, 321, 326, 133, 701] {
            let mut mind = Mind::new(target, 0x1, (true, false), None, SPEEDS, (creature, 0));
            assert!(mind.mark() & 0x180 != 0, "{creature}");
            assert!(!mind.swoops(), "{creature}");
            mind.flying = true;
            assert!(!mind.swoops(), "{creature}");
            // In melee beyond its reach it walks at its target, its flyer's bit cleared.
            mind.fighting = true;
            let here = target + at(400.0, 0.0);
            let sight = Pursuit {
                hero: target,
                ..listed(here, 0, here)
            };
            let next = mind.pursue(&sight, || true, &mut Script::new(vec![3; 16]));
            assert!(!matches!(next, Some(Pursues::Swoops { .. })), "{next:?}");
            assert!(!mind.flying, "{creature}");
        }
        // The marks `0x80` and `0x100` swoop, and `0x80` with a bit of `0xF000` does not.
        let mut bat = Mind::new(target, 0x1, (true, false), None, SPEEDS, (594, 0));
        for (mark, swoops) in [(0x80, true), (0x100, true), (0x1080, false), (0x180, false)] {
            bat.phase = Some(mark);
            assert_eq!(bat.swoops(), swoops, "{mark:#x}");
        }
    }

    #[test]
    fn the_distracting_bat_swoops_through_its_target_and_turns_back() {
        let mut rng = Rng::of(7, 0, 1);
        let at = |x, y| Spot::new(x, y);
        // Its target at (1000, 500); its home far off.
        let target = at(1_000.0, 500.0);
        let off = |x, y| target + at(x, y);
        let mut bat = Mind::new(
            off(5_000.0, 0.0),
            0x1,
            (true, false),
            None,
            SPEEDS,
            (595, 0),
        );
        assert!(!bat.swoops());
        bat.distracts();
        assert_eq!(bat.mark(), 0x80);
        assert!(bat.swoops());
        // The mark keeps its high bits and its own `0x80`, clearing the rest; with a high bit it
        // is no `0x80`, and swoops not, as the dispatch compares the whole mark (#3972).
        bat.phase = Some(0x10A1);
        bat.distracts();
        assert_eq!(bat.mark(), 0x1080);
        assert!(!bat.swoops());
        bat.phase = None;
        bat.distracts();
        bat.fighting = true;
        let sight = |here: Spot, walk: Option<Spot>| Pursuit {
            hero: target,
            walk: walk.map(|target| Walking {
                target,
                comes_on: false,
                runs: true,
            }),
            ..listed(here, 0, here)
        };
        let reach = reach_f32(bat.size(), SIZE);
        let band = reach - SWOOP_BAND;
        let swoops = |next: Option<Pursues>, want: Spot, strike: bool| {
            matches!(next, Some(Pursues::Swoops { to, strikes })
                if (to - want).length() < 1e-2 && strikes == strike)
        };
        // Beyond its band, by a unit, it flies at its target, aloft.
        let next = bat.pursue(&sight(off(band + 1.0, 0.0), None), || true, &mut rng);
        assert!(swoops(next, target, false), "{next:?}");
        assert!(bat.swooping());
        // At its band, its pass strikes and flies on 350 beyond the target along its line.
        let next = bat.pursue(&sight(off(band, 0.0), None), || true, &mut rng);
        assert!(swoops(next, off(-SWOOP_BEYOND, 0.0), true), "{next:?}");
        // Felled, it passes again at once.
        bat.falls_from_swoop();
        let next = bat.pursue(&sight(off(0.0, band), None), || true, &mut rng);
        assert!(swoops(next, off(0.0, -SWOOP_BEYOND), true), "{next:?}");
        // Its pass's strike moved its home to its place (#3707).
        assert_eq!(bat.home, off(0.0, band));
        // Turning: near its target and far from home, standing, it flies off to 350 on its side;
        // moving, it flies on; at 300, not nearer, it does not.
        bat.home = off(5_000.0, 0.0);
        let next = bat.pursue(&sight(off(0.0, -200.0), None), || true, &mut rng);
        assert!(swoops(next, off(0.0, -TURN_OFF), false), "{next:?}");
        let moving = sight(off(-200.0, 0.0), Some(off(-350.0, 0.0)));
        assert_eq!(bat.pursue(&moving, || true, &mut rng), None);
        // Farther than 750 it flies at the target; at 750 it does not.
        let next = bat.pursue(&sight(off(-751.0, 0.0), None), || true, &mut rng);
        assert!(swoops(next, target, false), "{next:?}");
        // Between, moving away from it, it turns its heading by 0.05 rad, as the original turns
        // its heading's components, 300 on.
        let away = sight(off(-500.0, 0.0), Some(off(-900.0, 0.0)));
        let turned = at(-(TURN_STEP.cos()), -(TURN_STEP.sin())) * TURN_AHEAD;
        let next = bat.pursue(&away, || true, &mut rng);
        assert!(swoops(next, off(-500.0, 0.0) + turned, false), "{next:?}");
        // Its heading's cosine to the target at 0.8 is not below it: it passes again at its next
        // decision, the cosine taken of both components.
        let toward = sight(off(-500.0, 0.0), Some(off(-500.0 + 400.0, 300.0)));
        assert_eq!(bat.pursue(&toward, || true, &mut rng), None);
        let next = bat.pursue(&sight(off(-500.0, 0.0), None), || true, &mut rng);
        assert!(swoops(next, target, false), "{next:?}");
        // On a diagonal: its heading's cosine to the target at 0.8 passes again, at 0.79 turns.
        let here = off(-300.0, -400.0);
        let heading = |x: f32, y: f32| sight(here, Some(here + at(x, y) * 100.0));
        bat.swoop = Swoop::Turn;
        assert_eq!(bat.pursue(&heading(0.96, 0.28), || true, &mut rng), None);
        bat.swoop = Swoop::Turn;
        let next = bat.pursue(&heading(0.964_5, 0.264_1), || true, &mut rng);
        assert!(
            matches!(next, Some(Pursues::Swoops { strikes: false, .. })),
            "{next:?}"
        );
        // Turning at 300 from it with its home near: no flight off; at 750 none at the target.
        bat.swoop = Swoop::Turn;
        bat.home = off(-300.0, 0.0);
        assert_eq!(
            bat.pursue(&sight(off(-300.0, 0.0), None), || true, &mut rng),
            None
        );
        bat.swoop = Swoop::Turn;
        bat.home = off(5_000.0, 0.0);
        assert_eq!(
            bat.pursue(&sight(off(0.0, -300.0), None), || true, &mut rng),
            None
        );
        bat.swoop = Swoop::Turn;
        assert_eq!(
            bat.pursue(&sight(off(-750.0, 0.0), None), || true, &mut rng),
            None
        );
        // Its home 450 off is not farther than 450.
        bat.swoop = Swoop::Turn;
        bat.home = off(-650.0, 0.0);
        assert_eq!(
            bat.pursue(&sight(off(-200.0, 0.0), None), || true, &mut rng),
            None
        );
        // Out of the fight its swoop starts again from its pass.
        bat.swoop = Swoop::Turn;
        bat.leaves_fight();
        assert!(!bat.swooping());
        assert_eq!(bat.swoop, Swoop::Pass);
    }

    #[test]
    fn a_blow_fells_a_swooping_flyer_by_its_share_of_its_health() {
        // As seen: 11 of 26 left gives 29, 16 of 37 30, 33 of 20 62.
        assert_eq!(swoop_fall_chance(11, 26), 29);
        assert_eq!(swoop_fall_chance(16, 37), 30);
        assert_eq!(swoop_fall_chance(33, 20), 62);
        assert_eq!(swoop_fall_chance(0, 30), 0);
        assert_eq!(swoop_fall_chance(0, 0), 0);
        assert_eq!(swoop_fall_chance(10, 0), 100);
        assert!(swoop_falls(18, 30) && !swoop_falls(30, 30) && !swoop_falls(0, 0));
    }

    #[test]
    fn a_swooping_flyers_pass_at_a_bearer_of_855_or_set_41_sets_it_down_and_855_may_cage_it() {
        use PassTerror::{Caged, Flies, SetDown};
        // Neither: it flies on.
        assert_eq!(pass_terror(0.0, 0, [0, 0]), Flies);
        // 855 sets it down whatever the first roll, and cages it below its value.
        assert_eq!(pass_terror(20.0, 0, [100, 19]), Caged);
        assert_eq!(pass_terror(20.0, 0, [100, 20]), SetDown);
        assert_eq!(pass_terror(0.5, 0, [100, 0]), Caged);
        // Set 41 alone sets it down below its faces, and never cages it.
        assert_eq!(pass_terror(0.0, 20, [19, 0]), SetDown);
        assert_eq!(pass_terror(0.0, 20, [20, 0]), Flies);
        // The cage's chance: the faces of the roll's 101 below the value.
        assert!((crate::fight::caging_chance(20.0) - 20.0 / 101.0).abs() < 1e-6);
        assert!((crate::fight::caging_chance(0.5) - 1.0 / 101.0).abs() < 1e-6);
        assert!(crate::fight::caging_chance(0.0).abs() < 1e-6);
        assert!((crate::fight::caging_chance(500.0) - 1.0).abs() < 1e-6);
        // Set down, its flying is over at once, its swoop from its pass again.
        let mut gargoyle = Mind::new(Spot::default(), 0x1, (true, false), None, SPEEDS, (61, 0));
        gargoyle.flying = true;
        gargoyle.descends = true;
        gargoyle.swoop = Swoop::Turn;
        gargoyle.set_down();
        assert!(!gargoyle.flying && !gargoyle.descends);
        assert_eq!(gargoyle.swoop, Swoop::Pass);
    }

    /// Dice that give their rolls in turn.
    struct Rolls(Vec<u32>);

    impl crate::spawning::Dice for Rolls {
        fn below(&mut self, _: u32) -> u32 {
            self.0.remove(0)
        }
    }

    #[test]
    fn a_creature_steps_off_its_target_its_reach_along_their_line_or_at_a_rolled_angle() {
        let at = |x, y| Spot::new(x, y);
        // Seen (#4125): a goblin 75 from the Vampiress, its reach 100, stepped from
        // (221773, 142669) to (221703, 142739), each axis's share cut toward 0.
        let here = at(221_773.0, 142_669.0);
        let hero = at(221_826.0, 142_616.0);
        assert_eq!(
            step_off(here, hero, 100.0, &mut Rolls(Vec::new())),
            at(221_703.0, 142_739.0)
        );
        // On her place, within 2 units, at the rolled 338 degrees: 92 and −37 on (seen within a
        // unit, its place not whole), the share of 3.14 for pi.
        let here = at(221_907.0, 142_536.0);
        assert_eq!(
            step_off(here, at(221_908.0, 142_537.0), 100.0, &mut Rolls(vec![338])),
            at(221_999.0, 142_499.0)
        );
        // At 3 apart the line, not a roll.
        assert_eq!(
            step_off(at(3.0, 0.0), Spot::default(), 100.0, &mut Rolls(Vec::new())),
            at(103.0, 0.0)
        );
    }

    #[test]
    fn at_the_bands_near_edge_it_strikes_where_it_stands_deciding_or_taking_its_place() {
        let mut rng = Rng::of(7, 0, 1);
        let at = |x, y| Spot::new(x, y);
        // The band's near edge 115 from the hero: no step back, as it decides.
        let edge = listed(at(115.0, 0.0), 0, at(115.0, 0.0));
        assert!(matches!(
            goblin().pursue(&edge, || true, &mut rng),
            Some(Pursues::Strikes(_))
        ));
        // Nor where its place held it a tick, the second of the hero's hostiles.
        let mut second = goblin();
        let held = listed(at(-115.0, 0.0), 1, at(-100.0, 100.0));
        assert!(matches!(
            second.pursue(&held, || true, &mut rng),
            Some(Pursues::TakesPlace { .. })
        ));
        assert!(matches!(
            second.pursue(&held, || true, &mut rng),
            Some(Pursues::Strikes(_))
        ));
    }

    #[test]
    fn the_heroes_class_never_steps_back_and_strikes_where_it_stands() {
        let mut rng = Rng::of(7, 0, 1);
        let mut hero_like = goblin();
        hero_like.class = HEROES_CLASS;
        let sight = listed(Spot::new(40.0, 0.0), 0, Spot::new(40.0, 0.0));
        assert!(matches!(
            hero_like.pursue(&sight, || true, &mut rng),
            Some(Pursues::Strikes(_))
        ));
    }

    #[test]
    fn the_heroes_class_coming_on_nearer_than_its_band_strikes_and_pushes_its_target_back() {
        let mut rng = Rng::of(7, 0, 2);
        let coming = |here: Spot| Pursuit {
            walk: Some(Walking {
                target: Spot::default(),
                comes_on: true,
                runs: true,
            }),
            ..listed(here, 0, here)
        };
        let mut hero_like = goblin();
        hero_like.class = HEROES_CLASS;
        // 100 from the hero, below the band's lower bound of 115: the point 115 from it, through
        // the hero, 15 beyond the hero's place.
        assert!(matches!(
            hero_like.pursue(&coming(at(100.0, 0.0)), || true, &mut rng),
            Some(Pursues::Pushes { to, choice: Some(_) }) if to == at(-15.0, 0.0)
        ));
        // At 114.6, 115 by the nearest whole unit, it strikes in the band and pushes nothing.
        assert!(matches!(
            hero_like.pursue(&coming(at(114.6, 0.0)), || true, &mut rng),
            Some(Pursues::Strikes(_))
        ));
        // At 114.4 it pushes; a blow under way, it rolls none.
        let busy = Pursuit {
            striking: true,
            ..coming(at(114.4, 0.0))
        };
        assert!(matches!(
            hero_like.pursue(&busy, || true, &mut rng),
            Some(Pursues::Pushes { choice: None, .. })
        ));
        // Another class pushes none; nor does the heroes' class standing, or with its target on
        // another level.
        let mut other = goblin();
        assert!(!matches!(
            other.pursue(&coming(at(100.0, 0.0)), || true, &mut rng),
            Some(Pursues::Pushes { .. })
        ));
        let standing = listed(at(100.0, 0.0), 0, at(100.0, 0.0));
        assert!(matches!(
            hero_like.pursue(&standing, || true, &mut rng),
            Some(Pursues::Strikes(_))
        ));
        let elsewhere = Pursuit {
            levels_meet: false,
            ..coming(at(100.0, 0.0))
        };
        assert!(!matches!(
            hero_like.pursue(&elsewhere, || true, &mut rng),
            Some(Pursues::Pushes { .. })
        ));
    }

    #[test]
    fn a_push_puts_its_target_at_the_bands_lower_bound_from_the_pusher() {
        // Seen (#4156): the Vampiress at (222307, 142399), her goblin 44 off at (−31, −31), her
        // `R − 15` 85: the point (222248, 142340), each share of −59.9 cut toward 0.
        assert_eq!(
            push_off(at(222_307.0, 142_399.0), at(222_276.0, 142_368.0), 100.0),
            at(222_248.0, 142_340.0)
        );
        assert_eq!(
            push_off(at(0.0, 0.0), at(31.0, 31.0), 100.0),
            at(59.0, 59.0)
        );
        // On its target's own place the point is its own.
        assert_eq!(push_off(at(5.0, 7.0), at(5.4, 7.4), 100.0), at(5.0, 7.0));
    }

    #[test]
    fn the_hero_moving_nearer_than_its_band_pushes_its_target() {
        let reach = reach(SIZE, SIZE);
        let lo = units(reach) - BAND;
        let target = at(500.0, 300.0);
        let off = |x: f32| at(500.0 + x, 300.0);
        // Moving, nearer than the band's lower bound by the nearest whole unit: it pushes.
        assert_eq!(
            hero_pushes(true, off(lo - 0.6), target, reach),
            Some(push_off(off(lo - 0.6), target, units(reach)))
        );
        // At the bound by the nearest whole unit, or standing, it does not.
        assert_eq!(hero_pushes(true, off(lo - 0.4), target, reach), None);
        assert_eq!(hero_pushes(false, off(lo - 10.0), target, reach), None);
    }

    #[test]
    fn an_order_to_walk_within_30_along_each_axis_only_turns_one_that_stands() {
        let here = at(100.0, 100.0);
        // Standing or striking: within 30 along both axes it turns, beyond along either it walks.
        assert!(!walks_to_order(false, here, at(130.0, 70.0)));
        assert!(walks_to_order(false, here, at(130.5, 100.0)));
        assert!(walks_to_order(false, here, at(100.0, 69.0)));
        // Moving, it walks to any point, its own place too.
        assert!(walks_to_order(true, here, here));
    }

    /// The type 56 (class 8) fighting the hero in melee.
    fn dasher() -> Mind {
        let mut dasher = Mind::new(
            Spot::default(),
            0x1,
            (true, false),
            None,
            SPEEDS,
            (DASHER, 8),
        );
        dasher.fighting = true;
        dasher
    }

    #[test]
    fn the_type_56s_dash_takes_it_96_on_a_tick_a_figure_at_every_19th_step() {
        let along = |line: Vec<Spot>| line.into_iter().map(|p| (p.x, p.y)).collect::<Vec<_>>();
        // Seen (#4133): on a line of (−376, +407) the points after 1, 20, 39, 58, 77 and 96 steps,
        // 89 across after 96 along.
        assert_eq!(
            along(dash_line(at(0.0, 0.0), at(-376.0, 407.0))),
            [
                (-1.0, 1.0),
                (-18.0, 20.0),
                (-36.0, 39.0),
                (-54.0, 58.0),
                (-71.0, 77.0),
                (-89.0, 96.0)
            ]
        );
        // A line of 50 whole units along its longer axis: the points after 1, 20 and 39 steps,
        // from where it stands.
        assert_eq!(
            along(dash_line(at(1000.5, 2000.0), at(1051.2, 2010.0))),
            [(1001.5, 2000.0), (1020.5, 2004.0), (1039.5, 2008.0)]
        );
        // Of 96 steps the last point is the line's end; of 95 it stops at the 77th.
        assert_eq!(
            dash_line(at(0.0, 0.0), at(0.0, -96.0)).last(),
            Some(&at(0.0, -96.0))
        );
        assert_eq!(
            dash_line(at(0.0, 0.0), at(95.0, 0.0)).last(),
            Some(&at(77.0, 0.0))
        );
        assert!(dash_line(at(3.0, 4.0), at(3.5, 4.0)).is_empty());
    }

    #[test]
    fn the_type_56_dashes_at_its_target_by_its_roll_and_strikes_it_within_its_reach() {
        let sight = |x: f32, way: bool| Pursuit {
            way,
            ..listed(at(x, 0.0), 0, at(x, 0.0))
        };
        let dashes = |mut mind: Mind, sight: &Pursuit| {
            mind.pursue(sight, || true, &mut Rolls(vec![0; 20])) == Some(Pursues::Dashes)
        };
        // By its roll of 0 in 11, its target from 151 to 699 off by a straight way that the
        // creatures block, it takes the dash.
        for x in [151.0, 500.0, 699.0] {
            assert!(dashes(dasher(), &sight(x, true)), "{x}");
        }
        for x in [150.0, 700.0] {
            assert!(!dashes(dasher(), &sight(x, true)), "{x}");
        }
        assert!(!dashes(dasher(), &sight(500.0, false)));
        assert!(!dashes(goblin(), &sight(500.0, true)));
        let striking = Pursuit {
            striking: true,
            ..sight(500.0, true)
        };
        assert!(!dashes(dasher(), &striking));
        let mut fives = Rolls(vec![5; 20]);
        assert_ne!(
            dasher().pursue(&sight(500.0, true), || true, &mut fives),
            Some(Pursues::Dashes)
        );
        // Dashing, it rolls nothing and asks no way: a tick on beyond its reach, the strike within
        // it, and then it fights hand to hand.
        let mut dasher = dasher();
        let reach = reach_f32(dasher.size(), SIZE);
        let none = &mut Rolls(Vec::new());
        assert_eq!(
            dasher.pursue(&sight(500.0, true), || true, &mut Rolls(vec![0])),
            Some(Pursues::Dashes)
        );
        for x in [404.0, reach + 1.0] {
            assert_eq!(
                dasher.pursue(&sight(x, false), || true, none),
                Some(Pursues::Dashes)
            );
        }
        assert_eq!(
            dasher.pursue(&sight(reach, false), || true, none),
            Some(Pursues::DashStrikes)
        );
        assert!(matches!(
            dasher.pursue(&sight(reach, false), || true, &mut Rolls(vec![1; 20])),
            Some(Pursues::Strikes(_))
        ));
    }

    #[test]
    fn a_held_heros_foe_stands_off_the_type_56_always_another_by_its_roll_till_the_hold_ends() {
        let free = |x: f32| listed(at(x, 0.0), 0, at(x, 0.0));
        let held = |x: f32| Pursuit {
            held: Some(20),
            hired: false,
            ..free(x)
        };
        let none = &mut Rolls(Vec::new());
        // The type 56 at once, its dash ended.
        let mut dasher = dasher();
        dasher.dashing = true;
        assert_eq!(
            dasher.pursue(&held(400.0), || true, none),
            Some(Pursues::StandsOff)
        );
        assert_ne!(
            dasher.pursue(&free(400.0), || true, &mut Rolls(vec![1; 20])),
            Some(Pursues::Dashes)
        );
        // Another type by the balance's roll in 1,000: 20 fights on, 19 stands off, and standing
        // off it rolls no more until its target is free again, when it strikes.
        let mut goblin = goblin();
        assert_ne!(
            goblin.pursue(&held(130.0), || true, &mut Rolls(vec![20; 20])),
            Some(Pursues::StandsOff)
        );
        assert_eq!(
            goblin.pursue(&held(130.0), || true, &mut Rolls(vec![19])),
            Some(Pursues::StandsOff)
        );
        assert_eq!(
            goblin.pursue(&held(130.0), || true, none),
            Some(Pursues::StandsOff)
        );
        assert!(matches!(
            goblin.pursue(&free(130.0), || true, &mut Rolls(vec![1; 20])),
            Some(Pursues::Strikes(_))
        ));
        assert_ne!(
            goblin.pursue(&held(130.0), || true, &mut Rolls(vec![20; 20])),
            Some(Pursues::StandsOff)
        );
    }

    /// A goblin warrior (76, class 8) fighting the hero in melee.
    fn goblin() -> Mind {
        let mut goblin = Mind::new(Spot::default(), 0x1, (true, false), None, SPEEDS, (76, 8));
        goblin.fighting = true;
        goblin
    }

    /// What a goblin at `here` sees of the hero at the origin, standing, the `index`-th of the
    /// hero's hostiles, whose first stands at `first`.
    fn listed(here: Spot, index: usize, first: Spot) -> Pursuit {
        Pursuit {
            hero_size: SIZE,
            outdoors: true,
            strikes_down: false,
            levels_meet: true,
            way: false,
            held: None,
            hired: false,
            here,
            hero: Spot::default(),
            walk: None,
            striking: false,
            health: Some((72, 72)),
            target_makes: false,
            listed: Some((index, first)),
            targeted: false,
        }
    }

    #[test]
    fn a_creature_coming_on_strikes_at_the_first_tick_that_finds_it_in_the_band() {
        let mut rng = Rng::of(7, 0, 2);
        let coming = |here: Spot, levels_meet| Pursuit {
            walk: Some(Walking {
                target: Spot::default(),
                comes_on: true,
                runs: true,
            }),
            levels_meet,
            ..listed(here, 0, here)
        };
        // Seen (#4138): the goblin warrior that ran 19 units along each axis from 151 off stood a
        // tick on 124.5 off and struck there; at 145.4 and 114.6, its distance by the nearest
        // whole unit 145 and 115, it strikes too.
        for here in [at(-88.0, 88.0), at(145.4, 0.0), at(114.6, 0.0)] {
            let mut goblin = goblin();
            let pursues = goblin.pursue(&coming(here, true), || true, &mut rng);
            assert!(matches!(pursues, Some(Pursues::Strikes(_))), "{here:?}");
        }
        // A blow already under way, it rolls no new one.
        let busy = Pursuit {
            striking: true,
            ..coming(at(-88.0, 88.0), true)
        };
        assert_eq!(
            goblin().pursue(&busy, || true, &mut Rng::of(7, 0, 3)),
            Some(Pursues::Strikes(None))
        );
        // Beyond the band, at 145.6, it walks on; its target on another level, it strikes not.
        let mut goblin = goblin();
        let beyond = goblin.pursue(&coming(at(145.6, 0.0), true), || true, &mut rng);
        assert_eq!(beyond, None);
        let elsewhere = goblin.pursue(&coming(at(-88.0, 88.0), false), || true, &mut rng);
        assert!(!matches!(elsewhere, Some(Pursues::Strikes(_))));
        // Coming on from afar, its walk stops at the band's near edge at the latest.
        assert_eq!(
            goblin.pursue(
                &listed(at(600.0, 0.0), 0, at(600.0, 0.0)),
                || true,
                &mut rng
            ),
            Some(Pursues::ComesOn {
                runs: false,
                within: 115.0
            })
        );
    }

    #[test]
    fn a_creature_strikes_its_target_on_its_own_level_alone() {
        let mut rng = Rng::of(7, 0, 1);
        let at = |x, y| Spot::new(x, y);
        // In the band of an armed goblin and a hero of the size 130, 115 to 145, its far edge
        // too, on one level: it strikes.
        for x in [130.0, 145.0] {
            let sight = listed(at(x, 0.0), 0, at(x, 0.0));
            assert!(matches!(
                goblin().pursue(&sight, || true, &mut rng),
                Some(Pursues::Strikes(_))
            ));
        }
        // On another, as through a doorway, it comes on, in its band or nearer (#3852).
        for x in [130.0, 60.0] {
            let apart = Pursuit {
                levels_meet: false,
                way: false,
                held: None,
                hired: false,
                ..listed(at(x, 0.0), 0, at(x, 0.0))
            };
            assert!(matches!(
                goblin().pursue(&apart, || true, &mut rng),
                Some(Pursues::ComesOn { .. })
            ));
        }
    }

    #[test]
    fn a_creature_too_near_steps_off_its_reach_and_strikes_where_it_stops() {
        let mut rng = Rng::of(7, 0, 1);
        let at = |x, y| Spot::new(x, y);
        // The band of an armed goblin and a hero of the size 130: 115 to 145 about the reach of
        // 130, which it steps from its own place away from the hero.
        let mut near = goblin();
        let sight = listed(at(40.0, 0.0), 0, at(40.0, 0.0));
        assert_eq!(
            near.pursue(&sight, || true, &mut rng),
            Some(Pursues::StepsBack(at(170.0, 0.0)))
        );
        // Stepping back, it strikes as it reaches the band, and comes on beyond it.
        let stepping = |x| Pursuit {
            walk: Some(Walking {
                target: at(170.0, 0.0),
                comes_on: false,
                runs: true,
            }),
            ..listed(at(x, 0.0), 0, at(x, 0.0))
        };
        assert_eq!(near.pursue(&stepping(60.0), || true, &mut rng), None);
        assert!(matches!(
            near.pursue(&stepping(120.0), || true, &mut rng),
            Some(Pursues::Strikes(Some(_)))
        ));
        // Stopped short of the band, it strikes where it stands, the second of the hero's
        // hostiles too, deciding no place anew (the sub-state 2).
        let mut short = goblin();
        assert!(matches!(
            short.pursue(&sight, || true, &mut rng),
            Some(Pursues::StepsBack(_))
        ));
        let stopped = listed(at(90.0, 30.0), 2, at(90.0, 90.0));
        assert!(matches!(
            goblin().pursue(&stopped, || true, &mut rng),
            Some(Pursues::TakesPlace { .. })
        ));
        assert!(matches!(
            short.pursue(&stopped, || true, &mut rng),
            Some(Pursues::Strikes(Some(_)))
        ));
        // Then, at the strike's end, it decides anew.
        assert!(matches!(
            short.pursue(&stopped, || true, &mut rng),
            Some(Pursues::TakesPlace { .. })
        ));
        // One made at the hero's own point steps off it its reach in a rolled direction, and
        // where it stops it strikes (#2513, #4134).
        let off = |pursues| match pursues {
            Some(Pursues::StepsBack(to)) => (to - Spot::default()).length(),
            other => panic!("{other:?}"),
        };
        let mut risen = goblin();
        let on_the_hero = listed(Spot::default(), 0, Spot::default());
        let step = off(risen.pursue(&on_the_hero, || true, &mut rng));
        assert!((128.0..=130.0).contains(&step), "{step}");
        assert!(matches!(
            risen.pursue(&on_the_hero, || true, &mut rng),
            Some(Pursues::Strikes(Some(_)))
        ));
        // So does the second of the hero's hostiles there, whose place lies within its band.
        let mut second = goblin();
        let crowded = listed(Spot::default(), 1, at(50.0, 0.0));
        let step = off(second.pursue(&crowded, || true, &mut rng));
        assert!((128.0..=130.0).contains(&step), "{step}");
        assert!(matches!(
            second.pursue(&crowded, || true, &mut rng),
            Some(Pursues::Strikes(Some(_)))
        ));
    }

    #[test]
    fn the_reach_is_the_mean_of_the_two_types_sizes() {
        // The Seraphim, the Gladiator and the Mage beside a goblin warrior, of the default size.
        assert_eq!(reach(size(1, true), size(76, false)), 115);
        assert_eq!(reach(size(2, true), size(76, false)), 125);
        assert_eq!(reach(size(3, true), size(76, false)), 130);
        // The Dark Elf by what he holds, the Wood Elf, the types 32 to 34, a great beast.
        assert_eq!(size(4, false), 80);
        assert_eq!(size(4, true), 110);
        assert_eq!(size(290, true), 110);
        assert_eq!(size(5, true), 70);
        assert_eq!(size(33, false), 100);
        assert_eq!(size(52, false), 480);
        // In whole units: 70 and 125 reach 97.
        assert_eq!(reach(70, 125), 97);
        let mut mind = Mind::new(Spot::default(), 0x1, (true, false), None, SPEEDS, (4, 0));
        assert_eq!(mind.size(), 80);
        mind.armed = true;
        assert_eq!(mind.size(), 110);
        // The hero's band and hits by its reach with its target.
        assert!(!hero_comes_on(false, 160.0, 115));
        assert!(hero_comes_on(false, 161.0, 115));
        assert!(hero_hits(172.0, 115));
        assert!(!hero_hits(173.0, 115));
    }

    #[test]
    fn the_heros_attack_strikes_on_while_the_player_asks() {
        // Held or clicked again, it strikes on at its living target.
        assert!(!attack_ends(false, false, true, true));
        // Released with no click owed, it ends with its strike.
        assert!(attack_ends(false, false, true, false));
        // A strike at once, a click elsewhere or the target's death end it, held or not.
        assert!(attack_ends(true, false, true, true));
        assert!(attack_ends(false, true, true, true));
        assert!(attack_ends(false, false, false, true));
    }

    #[test]
    fn a_ctrl_click_on_the_ground_raises_the_chain_to_1_7() {
        // As seen: 1.5000001 to 1.6000001, then 1.7000001, which stays.
        let mut chain = 1.500_000_1;
        chain = ground_shot_chain(chain);
        assert!((chain - 1.6).abs() < 1e-5 && chain < GROUND_SHOT_CHAIN);
        chain = ground_shot_chain(chain);
        assert!((chain - 1.7).abs() < 1e-5 && chain >= GROUND_SHOT_CHAIN);
        assert_eq!(ground_shot_chain(chain), chain);
        assert_eq!(ground_shot_chain(GROUND_SHOT_CHAIN), GROUND_SHOT_CHAIN);
        // From the strikes' 1.0 it rises too.
        assert!((ground_shot_chain(1.0) - 1.1).abs() < 1e-6);
        // The held going on's raise leaves a chain above 1.5 as it is.
        assert_eq!(held_shot_chain(chain), chain);
    }

    #[test]
    fn the_heros_held_shot_goes_on_raising_its_chain_to_1_5() {
        // Five raises from 1.0, the last to 1.5000001, which stays.
        let mut chain = 1.0;
        let mut raised = Vec::new();
        for _ in 0..7 {
            chain = held_shot_chain(chain);
            raised.push(chain);
        }
        assert_eq!(raised[4], 1.500_000_1);
        assert_eq!(raised[5..], [1.500_000_1, 1.500_000_1]);
        assert!((raised[0] - 1.1).abs() < 1e-6 && raised[3] < HELD_SHOT_CHAIN);
        // A chain of 1.5 itself is not below 1.5, nor one raised to 1.7 by the state 8.
        assert_eq!(held_shot_chain(HELD_SHOT_CHAIN), HELD_SHOT_CHAIN);
        assert_eq!(held_shot_chain(1.7), 1.7);
        // It goes on with less than 0.1 s of its clip left.
        assert!(held_shot_goes_on(0.099) && held_shot_goes_on(0.0) && !held_shot_goes_on(0.1));
        // An eighth into its clip, or from its start with the effect 17 or a gun.
        assert_eq!(held_shot_restart(1.6, false), 0.2);
        assert_eq!(held_shot_restart(1.6, true), 0.0);
    }

    #[test]
    fn a_held_strike_gives_way_to_the_next_before_its_clip_ends() {
        // The Seraphim's one-handed clip: one hit, 0.987 s at 1.54 times 1.25; the next starts with
        // 0.13 s left, 0.857 s after the strike's start.
        let speed = 1.54;
        assert!(!strike_gives_way([0.39, 0.0], 0, (0.1, speed), 1));
        assert!(!strike_gives_way([0.39, 0.0], 1, (0.14, speed), 1));
        assert!(strike_gives_way([0.39, 0.0], 1, (0.129, speed), 1));
        assert!((0.987 - STRIKE_TURN / speed - 0.857).abs() < 0.001);
        // A clip of two hits waits for its second.
        assert!(!strike_gives_way([0.3, 0.95], 1, (0.05, speed), 1));
        assert!(strike_gives_way([0.3, 0.95], 2, (0.05, speed), 1));
        // A faster strike turns sooner.
        assert!(!strike_gives_way([0.39, 0.0], 1, (0.1, 2.2), 1));
        // Two weapons' strike of one hit point waits for its second hit too (#2748).
        assert!(!strike_gives_way([0.39, 0.0], 1, (0.05, speed), 8));
        assert!(strike_gives_way([0.39, 0.0], 2, (0.05, speed), 8));
    }

    #[test]
    fn two_weapons_hit_twice_whatever_the_clip() {
        // A clip of one hit point hits once with one weapon, and with two a second time at the
        // step after the first (`0x4EA1F0`, #2748).
        assert!(!hit_due([0.4, 0.0], 0, 0.39, 8, true));
        assert!(hit_due([0.4, 0.0], 0, 0.4, 1, true));
        assert!(!hit_due([0.4, 0.0], 1, 1.0, 1, true));
        assert!(hit_due([0.4, 0.0], 1, 0.4, 8, true));
        assert!(!hit_due([0.4, 0.0], 2, 1.0, 8, true));
        // A clip of two hit points hits its second at its own point.
        assert!(!hit_due([0.3, 0.4], 1, 0.39, 8, true));
        assert!(hit_due([0.3, 0.4], 1, 0.4, 1, true));
        // A first point of 0 is the clip's half.
        assert!(!hit_due([0.0, 0.0], 0, 0.49, 1, true));
        assert!(hit_due([0.0, 0.0], 0, 0.5, 1, true));
        assert_eq!(
            [-0.1, 0.0, 0.3, 1.2].map(first_hit_at),
            [0.5, 0.5, 0.3, 1.2]
        );
        assert!(hits_twice(0.0, 8) && hits_twice(0.4, 1) && !hits_twice(0.0, 1));
    }

    #[test]
    fn a_creature_not_of_the_heroes_class_lands_one_hit_a_swing() {
        // Its first at its first fraction (seen: an Amazon 316 at the first tick past 0.2389,
        // #3686), and no second, whatever its clip's second fraction or its two weapons.
        assert!(!hit_due([0.238_929, 0.449_757], 0, 0.21, 0, false));
        assert!(hit_due([0.238_929, 0.449_757], 0, 0.24, 0, false));
        assert!(!hit_due([0.238_929, 0.449_757], 1, 1.0, 0, false));
        assert!(!hit_due([0.4, 0.0], 1, 1.0, 8, false));
        assert!(hit_due([0.0, 0.0], 0, 0.5, 8, false));
    }

    #[test]
    fn the_second_to_fourth_of_the_heros_hostiles_take_their_places_about_it() {
        let hero = at(1000.0, 1000.0);
        let first = at(880.0, 1000.0);
        let near = at(900.0, 1060.0);
        // Along the world's +x, −y and +y, 115 from the hero; the first and the fifth have none,
        // nor one 115 or more from the first.
        assert_eq!(
            place(near, hero, (1, first), 130.0),
            Some(at(1115.0, 1000.0))
        );
        assert_eq!(
            place(near, hero, (2, first), 130.0),
            Some(at(1000.0, 885.0))
        );
        assert_eq!(
            place(near, hero, (3, first), 130.0),
            Some(at(1000.0, 1115.0))
        );
        assert_eq!(place(near, hero, (0, first), 130.0), None);
        assert_eq!(place(near, hero, (4, first), 130.0), None);
        assert_eq!(place(at(880.0, 1115.0), hero, (1, first), 130.0), None);
        // The second, in the band, its place farther than 145 from it: it walks there for a
        // tick, stopping within 40, at a run in one case of two.
        let mut rng = Rng::of(51, 39, 4);
        let here = at(-100.0, 60.0);
        let first = at(-120.0, 0.0);
        let mut runs = 0;
        for _ in 0..200 {
            let mut second = goblin();
            match second.pursue(&listed(here, 1, first), || true, &mut rng) {
                Some(Pursues::TakesPlace {
                    to,
                    runs: run,
                    within,
                }) => {
                    assert_eq!((to, within), (at(115.0, 0.0), 40.0));
                    runs += usize::from(run);
                }
                other => panic!("{other:?}"),
            }
            // Then, walking there, it is steered by the hero alone: in the band it strikes.
            let walking = Pursuit {
                walk: Some(Walking {
                    target: at(115.0, 0.0),
                    comes_on: false,
                    runs: false,
                }),
                ..listed(here, 1, first)
            };
            assert!(matches!(
                second.pursue(&walking, || true, &mut rng),
                Some(Pursues::Strikes(Some(_)))
            ));
        }
        assert!((70..130).contains(&runs), "{runs}");
        // Beyond the band it comes on at its place's gait, nearer it steps back.
        let mut second = goblin();
        let far = at(-140.0, 60.0);
        let Some(Pursues::TakesPlace { runs, .. }) =
            second.pursue(&listed(far, 1, first), || true, &mut rng)
        else {
            panic!("takes its place");
        };
        assert_eq!(
            second.pursue(&listed(far, 1, first), || true, &mut rng),
            Some(Pursues::ComesOn {
                runs,
                within: 115.0
            })
        );
        let close = at(-60.0, 60.0);
        assert!(matches!(
            second.pursue(&listed(close, 1, first), || true, &mut rng),
            Some(Pursues::TakesPlace { .. })
        ));
        assert!(matches!(
            second.pursue(&listed(close, 1, first), || true, &mut rng),
            Some(Pursues::StepsBack(_))
        ));
        // One of class 5 walks; one whose place lies within 145 of it fights as the others.
        let mut undead = goblin();
        undead.class = 5;
        for _ in 0..50 {
            assert!(matches!(
                undead.pursue(&listed(here, 1, first), || true, &mut rng),
                Some(Pursues::TakesPlace { runs: false, .. })
            ));
            undead.placing = None;
        }
        let by_its_place = at(100.0, 60.0);
        let mut third = goblin();
        assert!(matches!(
            third.pursue(&listed(by_its_place, 1, at(30.0, 100.0)), || true, &mut rng),
            Some(Pursues::Strikes(Some(_)))
        ));
        // The first itself fights as the others.
        let mut nearest = goblin();
        assert!(matches!(
            nearest.pursue(&listed(first, 0, first), || true, &mut rng),
            Some(Pursues::Strikes(Some(_)))
        ));
    }

    #[test]
    fn a_marked_creatures_strike_chains_in_one_case_of_four() {
        assert!(marked(76) && marked(118) && marked(34) && marked(573) && marked(701));
        assert!(!marked(77) && !marked(572) && !marked(1) && !marked(36));
        // A goblin warrior chains on a roll of 0, acting at once, else stands for the tick of
        // its strike's end and that of its decision, and acts at the one after (#4308).
        let mut rng = Rng::of(51, 39, 7);
        let mut warrior = goblin();
        assert!(warrior.ends_strike(0));
        assert_eq!(warrior.takes_up(), TakeUp::Acts);
        for roll in 1..4 {
            assert!(!warrior.ends_strike(roll));
            assert_eq!(
                [(); 3].map(|()| warrior.takes_up()),
                [TakeUp::Waits, TakeUp::Decides, TakeUp::Acts]
            );
        }
        let band = listed(at(-120.0, 0.0), 0, at(-120.0, 0.0));
        assert!(matches!(
            warrior.pursue(&band, || true, &mut rng),
            Some(Pursues::Strikes(Some(_)))
        ));
        // Out of its fight as its strike ends, it waits for nothing.
        let mut done = goblin();
        done.fighting = false;
        assert!(!done.ends_strike(1));
        assert_eq!(done.takes_up(), TakeUp::Acts);
        // One of a type not marked always chains; one of class 1 never does.
        let mut unmarked = goblin();
        unmarked.creature = 77;
        assert!(unmarked.ends_strike(3));
        assert_eq!(unmarked.takes_up(), TakeUp::Acts);
        let mut human = goblin();
        human.creature = 77;
        human.class = 1;
        assert!(!human.ends_strike(0));
        assert_eq!(human.takes_up(), TakeUp::Waits);
    }

    #[test]
    fn a_creature_goes_for_the_nearest_closed_door_that_a_hero_turned() {
        let door = |door, x, layer, open, barred, marked| DoorSeen {
            door,
            at: at(x, 0.0),
            layer,
            open,
            barred,
            marked,
        };
        let doors = [
            door("open", 50.0, 0, true, false, true),
            door("unmarked", 60.0, 0, false, false, false),
            door("barred", 70.0, 0, false, true, true),
            door("upstairs", 80.0, 2, false, false, true),
            door("far", 900.0, 1, false, false, true),
            door("farther", -1000.0, 0, false, false, true),
        ];
        assert_eq!(door_in_the_way(Spot::default(), 0, doors), Some("far"));
        assert_eq!(door_in_the_way(Spot::default(), 2, doors), Some("upstairs"));
        assert_eq!(door_in_the_way(Spot::default(), 3, doors), None);
        assert_eq!(door_in_the_way::<&str>(Spot::default(), 0, []), None);
        // The ground and the first floor meet either way, no other two.
        assert!(meets(0, 1) && meets(1, 0) && meets(2, 2) && !meets(0, 2) && !meets(2, 1));
        // It opens a door within 300 on a layer that meets the door's.
        assert!(opens(at(0.0, 0.0), 0, at(300.0, 0.0), 1));
        assert!(!opens(at(0.0, 0.0), 0, at(250.0, 200.0), 0));
        assert!(!opens(at(0.0, 0.0), 2, at(10.0, 0.0), 1));
    }

    #[test]
    fn a_creature_without_a_line_to_the_hero_goes_for_a_door_or_gives_up() {
        let mut rng = Rng::of(50, 40, 7);
        let hero = at(500.0, 0.0);
        // A way to the hero, or to its point moved by up to 50: it comes on.
        let mut coming = goblin();
        let blocked = coming.blocked(hero, |_| true, || panic!("no door asked"), &mut rng);
        assert_eq!(blocked, Blocked::ComesOn);
        assert!(coming.fighting);
        let mut tries = Vec::new();
        assert_eq!(
            coming.blocked(
                hero,
                |to| {
                    tries.push(to);
                    tries.len() == 2
                },
                || false,
                &mut rng
            ),
            Blocked::ComesOn
        );
        let astray = tries[1] - hero;
        assert!(tries[0] == hero && astray.x.abs() <= 50.0 && astray.y.abs() <= 50.0);
        // No way: the door, leaving the fight, or else it gives up.
        let mut opener = goblin();
        assert_eq!(
            opener.blocked(hero, |_| false, || true, &mut rng),
            Blocked::Door
        );
        assert!(!opener.fighting && opener.to_door());
        let mut stuck = goblin();
        assert_eq!(
            stuck.blocked(hero, |_| false, || false, &mut rng),
            Blocked::GivesUp
        );
        assert!(!stuck.fighting && !stuck.to_door());
        // The beasts, the undead of no mark and the animals seek no door.
        for class in [2, 5, 6] {
            let mut beast = goblin();
            beast.class = class;
            // A skeleton warrior's type, of no mark (#1369).
            beast.creature = 32;
            let blocked = beast.blocked(hero, |_| false, || panic!("no door asked"), &mut rng);
            assert_eq!(blocked, Blocked::GivesUp);
        }
        // Going for its door it thinks nothing and hears no alarm, and at the door it looks for
        // the hero again at once.
        opener.group = Some(9);
        opener.hears_alarm(9);
        assert!(!opener.fighting);
        let senses = Senses {
            hero_size: SIZE,
            dt: 0.01,
            seen: true,
            here: Spot::default(),
            hero,
            hero_moves: false,
            takes_on: true,
            walking: false,
            sliding: false,
            flight: false,
            foes: &[],
            listed: &[],
            own: 0.0,
        };
        let thought = opener.think(&senses, |_| true, || true, &mut rng);
        assert_eq!(thought, Thought::default());
        opener.left_door();
        assert!(!opener.to_door() && opener.awake);
    }

    #[test]
    fn the_hero_with_a_bow_shoots_where_it_stands_within_its_band() {
        // As the original's Wood Elf shot at once from 107 and from 537.
        assert!(!hero_comes_on_to_shoot(false, 107.0, false));
        assert!(!hero_comes_on_to_shoot(false, 537.0, false));
        // From farther it comes on, until within 450; at once it shoots where it stands.
        assert!(hero_comes_on_to_shoot(false, 966.0, false));
        assert!(hero_comes_on_to_shoot(false, 600.0, true));
        assert!(!hero_comes_on_to_shoot(false, 440.0, true));
        assert!(!hero_comes_on_to_shoot(true, 966.0, false));
    }

    #[test]
    fn a_timer_fires_after_its_period_less_its_jitter_and_counts_for_the_timed_and_the_held() {
        let mut rng = Rng::of(50, 40, 8);
        // A hostile creature woken by `CreateNPC` (the period 2.5 s), its clock at 0: run 2.55 s,
        // its timer fires, wakes it and keeps 0.05 s less the jitter `0.1·r − 1.5`.
        let mut timed = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        timed.clock = 0.0;
        timed.awake = false;
        let mut same = rng.clone();
        let jitter = f32::from(u16::try_from(same.below(31)).unwrap_or(0)) * 0.1;
        assert!(jitter > 0.0 && (jitter - JITTER).abs() > 0.05, "{jitter}");
        timed.run_timer(2.55, (false, false), &mut rng);
        assert!(timed.awake);
        assert!(
            (timed.clock - (0.05 - (jitter - JITTER))).abs() < 1e-4,
            "{}",
            timed.clock
        );
        // Not yet at its period, it sleeps on.
        let mut early = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        early.clock = 0.0;
        early.awake = false;
        early.run_timer(2.4, (false, false), &mut rng);
        assert!(!early.awake);
        // A creature of none of the timed flags counts no time but held, and its hold ends by it.
        let mut untimed = Mind::new(
            Spot::default(),
            0x4000,
            (false, false),
            None,
            SPEEDS,
            (76, 8),
        );
        untimed.clock = 0.0;
        untimed.awake = false;
        untimed.run_timer(30.0, (false, false), &mut rng);
        assert!(!untimed.awake && untimed.clock == 0.0);
        untimed.stunned(3.0);
        untimed.run_timer(2.9, (false, false), &mut rng);
        assert!(untimed.held());
        untimed.run_timer(0.2, (false, false), &mut rng);
        assert!(!untimed.held() && untimed.awake);
    }

    #[test]
    fn no_hold_lasts_past_its_bounds_and_a_throws_flight_counts_no_time() {
        let mut rng = Rng::of(50, 40, 8);
        let held = |seconds| {
            let mut mind = Mind::new(
                Spot::default(),
                0x4000,
                (false, false),
                None,
                SPEEDS,
                (76, 8),
            );
            mind.stunned(seconds);
            mind
        };
        // Held for 400 s, its count set back to −395: put to 0 at its next update, it is let go
        // a period later (`0x537F45`).
        let mut long = held(400.0);
        long.run_timer(0.1, (false, false), &mut rng);
        assert!(
            long.held() && (long.clock - 0.1).abs() < 1e-5,
            "{}",
            long.clock
        );
        long.run_timer(PERIOD, (false, false), &mut rng);
        assert!(!long.held());
        // Held for 100 s, within the bounds, it stays held past a period.
        let mut kept = held(100.0);
        kept.run_timer(10.0, (false, false), &mut rng);
        assert!(kept.held());
        // A period above 150 is put to 5 s (`0x537F5E`).
        let mut slow = held(3.0);
        slow.period = 200.0;
        slow.clock = 0.0;
        slow.run_timer(0.1, (false, false), &mut rng);
        assert_eq!(slow.period, PERIOD);
        // A count of −150 and a period of 150 are within them.
        let mut edge = held(3.0);
        edge.clock = COUNT_LEAST;
        edge.period = PERIOD_MOST;
        edge.run_timer(0.5, (false, false), &mut rng);
        assert!(
            (edge.clock - (COUNT_LEAST + 0.5)).abs() < 1e-4,
            "{}",
            edge.clock
        );
        assert_eq!(edge.period, PERIOD_MOST);
        // In a throw's flight its count stands, and its firing is tested still.
        let mut thrown = held(3.0);
        let count = thrown.clock;
        thrown.run_timer(2.9, (false, true), &mut rng);
        assert!(thrown.held() && thrown.clock == count);
        thrown.clock = thrown.period + 0.1;
        thrown.run_timer(0.1, (false, true), &mut rng);
        assert!(!thrown.held());
    }

    #[test]
    fn a_creature_that_takes_its_target_up_stands_two_ticks_in_melee_and_one_at_range() {
        let senses = Senses {
            hero_size: SIZE,
            dt: 0.1,
            seen: true,
            here: Spot::default(),
            hero: at(100.0, 0.0),
            hero_moves: false,
            takes_on: true,
            walking: false,
            sliding: false,
            flight: false,
            foes: &[],
            listed: &[],
            own: 0.0,
        };
        for (ranged, ticks) in [(false, 2), (true, 1)] {
            let mut rng = Rng::of(50, 40, 8);
            let mut goblin = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
            goblin.ranged = ranged;
            // Not yet taken up, it does not stand.
            assert_eq!(goblin.takes_up(), TakeUp::Acts);
            let thought = goblin.think(&senses, |_| true, || false, &mut rng);
            assert!(thought.attacks && goblin.fighting);
            for tick in 1..=ticks {
                let decides = tick == ticks && !ranged;
                let stands = if decides {
                    TakeUp::Decides
                } else {
                    TakeUp::Waits
                };
                assert_eq!(goblin.takes_up(), stands);
            }
            assert_eq!(goblin.takes_up(), TakeUp::Acts);
            // Fighting, it takes nothing up again at its next thought.
            goblin.think(&senses, |_| true, || false, &mut rng);
            assert_eq!(goblin.takes_up(), TakeUp::Acts);
        }
    }

    #[test]
    fn each_way_into_a_fight_takes_the_original_ticks_to_its_first_act() {
        // To the first walk or strike, and to the first shot (docs/re/ai.md, "The ticks before a
        // fight acts", #4300).
        for (entry, melee, shot) in [
            (Entry::Own, 2, 1),
            (Entry::Turned, 3, 2),
            (Entry::Sent, 1, 0),
            (Entry::Between, 2, 1),
        ] {
            assert_eq!(entry_ticks(entry, false), melee, "{entry:?}");
            assert_eq!(entry_ticks(entry, true), shot, "{entry:?}");
        }
        let stands = |mind: &mut Mind| {
            std::iter::from_fn(|| Some(mind.takes_up()))
                .take_while(|&up| up != TakeUp::Acts)
                .collect::<Vec<_>>()
        };
        let mut goblin = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        // Sent by an alarm before the tick's fight ran: it decides in that tick.
        goblin.enters(Entry::Sent, true);
        assert_eq!(stands(&mut goblin), [TakeUp::Decides]);
        // By a strike's tail after it ran: it acts at the next tick.
        goblin.enters(Entry::Sent, false);
        assert!(stands(&mut goblin).is_empty());
        // By an arrow after it ran: it decides at the next tick and acts at the one after.
        goblin.enters(Entry::Between, false);
        assert_eq!(stands(&mut goblin), [TakeUp::Decides]);
        // A guard's attack before it ran: its walk goes on through that tick.
        goblin.enters(Entry::Own, true);
        assert_eq!(stands(&mut goblin), [TakeUp::Waits, TakeUp::Decides]);
        // At range it shoots at its first update, after the arrow at the next tick.
        let mut archer = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        archer.ranged = true;
        archer.enters(Entry::Between, false);
        assert!(stands(&mut archer).is_empty());
        archer.enters(Entry::Turned, true);
        assert_eq!(stands(&mut archer), [TakeUp::Waits, TakeUp::Waits]);
        // Leaving its fight it waits no more.
        goblin.enters(Entry::Turned, true);
        goblin.fighting = true;
        goblin.loses_foe();
        assert_eq!(goblin.takes_up(), TakeUp::Acts);
    }

    #[test]
    fn a_knocked_creature_is_held_until_its_timer_fires_with_its_slide_over() {
        let mut rng = Rng::of(50, 40, 8);
        let senses = |dt, sliding| Senses {
            hero_size: SIZE,
            dt,
            seen: true,
            here: Spot::default(),
            hero: at(100.0, 0.0),
            hero_moves: false,
            takes_on: true,
            walking: false,
            sliding,
            flight: false,
            foes: &[],
            listed: &[],
            own: 0.0,
        };
        // A creature of a script, woken as it is made, with the period 2.5 s.
        let mut goblin = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        let thought = goblin.think(&senses(0.1, false), |_| true, || false, &mut rng);
        assert!(thought.attacks && goblin.fighting);
        goblin.knocked(0.0);
        assert!(goblin.held() && !goblin.fighting);
        // Held, it thinks nothing for 3 s, the hero beside it.
        for _ in 0..29 {
            let thought = goblin.think(&senses(0.1, false), |_| true, || false, &mut rng);
            assert_eq!(thought, Thought::default());
        }
        assert!(goblin.held());
        // Its timer fires: it goes, and takes the hero on again.
        let thought = goblin.think(&senses(0.11, false), |_| true, || false, &mut rng);
        assert!(!goblin.held() && thought.attacks);
        // A firing while it slides holds it on.
        goblin.knocked(0.0);
        for _ in 0..31 {
            goblin.think(&senses(0.1, true), |_| true, || false, &mut rng);
        }
        assert!(goblin.held());
        // The roar's hold of 3.35 s outlasts the event's 3.
        let mut roared = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        roared.knocked(3.35);
        for _ in 0..33 {
            roared.think(&senses(0.1, false), |_| true, || false, &mut rng);
        }
        assert!(roared.held());
        roared.think(&senses(0.1, false), |_| true, || false, &mut rng);
        assert!(!roared.held());
        // A stunned creature is held without a slide, at least 2 s.
        let mut stunned = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        stunned.stunned(0.5);
        for _ in 0..19 {
            stunned.think(&senses(0.1, false), |_| true, || false, &mut rng);
        }
        assert!(stunned.held());
        stunned.think(&senses(0.11, false), |_| true, || false, &mut rng);
        assert!(!stunned.held());
        // The cannon's knock leaves the fight and holds nothing (#3430).
        let mut shot = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        shot.think(&senses(0.1, false), |_| true, || false, &mut rng);
        assert!(shot.fighting);
        shot.to_door = true;
        shot.knocked_unheld();
        assert!(!shot.held() && !shot.fighting && !shot.to_door);
        // The bare-handed Attacke holds it 3 s at least, its fight kept (#3429).
        let mut gripped = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        gripped.think(&senses(0.1, false), |_| true, || false, &mut rng);
        assert!(gripped.fighting);
        gripped.held_at_least(3.0);
        assert!(gripped.held() && gripped.fighting);
        for _ in 0..29 {
            gripped.think(&senses(0.1, false), |_| true, || false, &mut rng);
        }
        assert!(gripped.held());
        gripped.think(&senses(0.11, false), |_| true, || false, &mut rng);
        assert!(!gripped.held());
        // A timer due later than 3 s keeps its own.
        let mut later = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        later.knocked(5.0);
        later.held_at_least(3.0);
        for _ in 0..45 {
            later.think(&senses(0.1, false), |_| true, || false, &mut rng);
        }
        assert!(later.held());
        // The backbreaker's let-go brings a stun's 5 s back to 0.5 s (#3621).
        let mut thrown = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        thrown.stunned(5.0);
        thrown.think(&senses(0.1, false), |_| true, || false, &mut rng);
        thrown.let_go(0.5);
        for _ in 0..4 {
            thrown.think(&senses(0.1, false), |_| true, || false, &mut rng);
        }
        assert!(thrown.held());
        thrown.think(&senses(0.11, false), |_| true, || false, &mut rng);
        assert!(!thrown.held());
        // Its timer runs without its thought, as while a script's clip plays (#3628): a stun of
        // 5 s run 4.9 s so and thought once at 5.0 s lets it go, and it attacks in that tick.
        let mut clipped = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        clipped.stunned(5.0);
        for _ in 0..49 {
            clipped.run_timer(0.1, (false, false), &mut rng);
        }
        assert!(clipped.held());
        let thought = clipped.think(&senses(0.11, false), |_| true, || false, &mut rng);
        assert!(!clipped.held() && thought.attacks);
        // A hold due sooner than 0.5 s keeps its own.
        let mut sooner = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        sooner.stunned(2.0);
        for _ in 0..18 {
            sooner.think(&senses(0.1, false), |_| true, || false, &mut rng);
        }
        sooner.let_go(0.5);
        sooner.think(&senses(0.11, false), |_| true, || false, &mut rng);
        assert!(sooner.held());
        sooner.think(&senses(0.11, false), |_| true, || false, &mut rng);
        assert!(!sooner.held());
    }

    #[test]
    fn an_idle_creature_without_a_straight_line_goes_for_the_door_in_its_way() {
        let mut rng = Rng::of(50, 40, 8);
        let senses = Senses {
            hero_size: SIZE,
            dt: 0.01,
            seen: false,
            here: Spot::default(),
            hero: at(500.0, 0.0),
            hero_moves: false,
            takes_on: true,
            walking: false,
            sliding: false,
            flight: false,
            foes: &[],
            listed: &[],
            own: 0.0,
        };
        // A creature of a script, awake as it is made, by the hero: with a straight line it
        // attacks; without, it goes for a door that is found, and is busy with it.
        let made = || Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (76, 8));
        let mut sees = made();
        let thought = sees.think(&senses, |_| true, || panic!("no door asked"), &mut rng);
        assert!(thought.attacks && !thought.door);
        let mut blind = made();
        let thought = blind.think(&senses, |_| false, || true, &mut rng);
        assert!(thought.door && !thought.attacks && blind.to_door() && !blind.fighting);
        // Without a door it stays as it was; a beast seeks none.
        let mut doorless = made();
        let thought = doorless.think(&senses, |_| false, || false, &mut rng);
        assert!(!thought.door && !thought.attacks && !doorless.to_door());
        let mut beast = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (75, 2));
        let thought = beast.think(&senses, |_| false, || panic!("no door asked"), &mut rng);
        assert!(!thought.door && !beast.to_door());
    }

    #[test]
    fn a_shots_arrow_leaves_at_its_clips_fraction() {
        assert!(looses(0.0, 0.0));
        assert!(!looses(0.4, 0.39) && looses(0.4, 0.4));
        assert!(!looses(1.2, 0.49) && looses(1.2, 0.5));
        assert_eq!(
            [-0.2, 0.0, 0.536, 1.0, 1.2].map(loose_at),
            [0.0, 0.0, 0.536, 0.5, 0.5]
        );
    }

    #[test]
    fn a_shot_steps_at_ticks_alone_and_ends_at_its_second_tick_after_its_arrow() {
        // A strike steps at a tick or as its clip ends, a shot at a tick alone (#4315).
        assert!(strike_steps(false, true, false) && strike_steps(false, false, true));
        assert!(strike_steps(true, true, false) && strike_steps(true, true, true));
        assert!(!strike_steps(true, false, true) && !strike_steps(false, false, false));
        // A strike ends with its clip whatever its ticks, a shot at its second tick after its
        // arrow whatever is left of its clip.
        assert!(strike_ends(false, 0, true) && !strike_ends(false, 2, false));
        assert!(!strike_ends(true, 1, true) && !strike_ends(true, 0, true));
        assert!(strike_ends(true, 2, false) && strike_ends(true, 3, true));
    }

    #[test]
    fn a_shooter_shoots_again_a_tick_after_its_wake_with_a_bow_two_without() {
        assert_eq!(shot_wake(true), 1);
        assert_eq!(shot_wake(false), 2);
    }

    #[test]
    fn a_shooter_without_a_bow_searches_a_way_in_its_wakes_tick() {
        assert!(searches_after_shot(0, false));
        assert!(!searches_after_shot(1, false) && !searches_after_shot(2, false));
        assert!(!searches_after_shot(0, true));
        // The search finds the stance in play once the shot's end's blend of 0.2 s is over.
        assert!(!search_paces(0.199) && search_paces(0.2) && search_paces(0.3));
    }

    #[test]
    fn a_motions_own_factor_speeds_its_clip_from_0_8_and_below_5() {
        // The Mage's bow, the Dwarf's crossbow, the riding crossbows' 0.8 itself, the Vampiress's
        // art clip, and the bounds.
        for factor in [1.4, 1.25, 0.8, 0.948_623, 4.99] {
            assert_eq!(motion_factor(factor), factor);
        }
        // None, 1, the record 0's 0.6, the riding crossbows' 0.7, the Dwarf's strikes' 0.4, 5.
        for factor in [0.0, 1.0, 0.6, 0.7, 0.79, 0.4, 5.0, 6.0] {
            assert_eq!(motion_factor(factor), 1.0);
        }
    }

    #[test]
    fn a_slot_of_79_to_153_takes_a_stand_in_and_another_none() {
        for slot in [79, 145, 153] {
            assert_eq!(stand_ins(slot), [89, 84, 79]);
        }
        for slot in [0, 78, 154, 164] {
            assert!(stand_ins(slot).is_empty());
        }
    }

    #[test]
    fn a_creature_is_hostile_to_the_hero_by_its_side() {
        for side in [0, 1, 3, 4, 6, 7] {
            assert!(!hostile_to_heroes(side, 295), "{side}");
        }
        for side in [2, 5, 8, 9, 10, 11, 12, 13, 14, 15, 16] {
            assert!(hostile_to_heroes(side, 295), "{side}");
        }
        // The spiders of type 75, whatever their side.
        assert!(hostile_to_heroes(6, 75));
        // A rabbit of its own side, a friend, a foe of the hero while the hero bears the bonus
        // 864, and a friend again as it goes (#3395); turned over, the other way about.
        let mut rabbit = Mind::new(Spot::default(), 0, (false, true), None, SPEEDS, (516, 6));
        assert!(!rabbit.hostile());
        rabbit.foe_of_bearer = true;
        assert!(rabbit.hostile());
        rabbit.turned = true;
        assert!(!rabbit.hostile());
        rabbit.turned = false;
        rabbit.foe_of_bearer = false;
        assert!(!rabbit.hostile());
        // The creature maker: a hostile bandit of class 7 on side 2, a peaceful goblin of class 2
        // on side 3, a rabbit on its own, an animal made hostile on side 2.
        assert_eq!(made_side(7, 279, true), 2);
        assert_eq!(made_side(2, 76, true), 2);
        assert_eq!(made_side(2, 76, false), 3);
        assert_eq!(made_side(6, 516, false), 6);
        assert_eq!(made_side(6, 516, true), 2);
        // `CreateNPC`: the last of `0x08` and `0x0E` and the peaceful modes counts; `0x8D`
        // makes peaceful whatever comes before.
        assert_eq!(created_hostility([0x08, 0x12]), Some(true));
        assert_eq!(created_hostility([0x08, 0x0E]), Some(false));
        assert_eq!(created_hostility([0x0E, 0x08]), Some(true));
        assert_eq!(created_hostility([0x08, 0x2B]), Some(false));
        assert_eq!(created_hostility([0x8D, 0x08]), Some(false));
        assert_eq!(created_hostility([0x46, 0x13]), None);
        let side = |class, creature, tags: &[u8]| {
            let flags = crate::ways::flags_word(tags.iter().copied());
            created_side(
                class,
                creature,
                flags,
                created_hostility(tags.iter().copied()),
            )
        };
        // The start's captain of the garrison of 52,39 (`0E 46 13`, class 7) stays on the side 7,
        // a friend of the hero, though its mode 2 stands in the hero's way (#580).
        assert_eq!(side(7, 297, &[0x0E, 0x46, 0x13]), 7);
        assert!(!hostile_to_heroes(side(7, 297, &[0x0E, 0x46, 0x13]), 297));
        // A quest's bandit (`08 46`, class 7) on the side 14, a monster (`08 12`) on its own.
        assert_eq!(side(7, 279, &[0x08, 0x46]), 14);
        assert_eq!(side(2, 76, &[0x08, 0x12]), 2);
        // Without either: its class's side, but the guards' modes make a hostile class peaceful.
        assert_eq!(side(7, 279, &[0x12]), 7);
        assert_eq!(side(2, 76, &[0x12]), 2);
        assert_eq!(side(2, 76, &[0x46]), 7);
        assert_eq!(side(2, 76, &[0x4C]), 3);
        assert_eq!(side(3, 640, &[0x0E]), 3);
        // The tag `0x85` puts it on the side 2.
        assert_eq!(side(3, 640, &[0x85]), 2);
        // `SetNPCState`: a townsperson made hostile on the side 2, or 14 with the guards' mode in
        // the record; a monster already hostile keeps its side, an animal does not; a hostile
        // bandit made peaceful on the side 3, or 7 on the side 14; a friend made peaceful keeps
        // its side.
        assert_eq!(stated_side(3, 640, 0, true), 2);
        assert_eq!(stated_side(3, 640, 0x4000, true), 14);
        assert_eq!(stated_side(7, 297, 0, true), 14);
        assert_eq!(stated_side(2, 76, 0, true), 2);
        assert_eq!(stated_side(5, 76, 0x4000, true), 5);
        assert_eq!(stated_side(6, 516, 0, true), 2);
        assert_eq!(stated_side(2, 279, 0, false), 3);
        assert_eq!(stated_side(14, 279, 0x4000, false), 7);
        assert_eq!(stated_side(3, 640, 0x4000, false), 3);
        // `SetGroupState`: a member turned flashes red or near white, one left on its side not
        // (#2893).
        assert_eq!(
            grouped_flash(3, 640, true),
            Some(crate::particles::TURNED_HOSTILE)
        );
        assert_eq!(grouped_flash(2, 76, true), None);
        assert_eq!(
            grouped_flash(2, 279, false),
            Some(crate::particles::TURNED_PEACEFUL)
        );
        assert_eq!(grouped_flash(3, 640, false), None);
        assert_ne!(
            crate::particles::TURNED_HOSTILE,
            crate::particles::TURNED_PEACEFUL
        );
        // A mind takes the maker's side by its flags' bit 0 until it is given one.
        let mind = |flags, class| {
            Mind::new(
                Spot::default(),
                flags,
                (true, false),
                None,
                SPEEDS,
                (640, class),
            )
        };
        assert!(mind(0x1, 3).hostile());
        assert!(!mind(0x4000, 3).hostile());
        assert!(mind(0x400, 2).hostile());
        let mut captain = mind(0x2, 7);
        assert!(!captain.hostile());
        captain.side = 2;
        assert!(captain.hostile());
    }

    #[test]
    fn a_hostile_creature_of_a_script_wakes_as_it_is_made_and_looks_every_2_5_s() {
        let home = Spot::default();
        let script = Mind::new(home, 0x1, (false, true), None, SPEEDS, (0, 0));
        assert!(script.awake && script.period == PERIOD_HOSTILE);
        // A fill's hostile creature and a peaceful one sleep until woken, on a timer of 5 s.
        let fill = Mind::new(home, 0x1, (true, false), Some(7), SPEEDS, (0, 0));
        assert!(!fill.awake && fill.period == PERIOD);
        let villager = Mind::new(home, 0x400, (true, true), None, SPEEDS, (0, 0));
        assert!(!villager.awake && !villager.hostile());
        // The mode 2 is not woken (#580).
        let captain = Mind::new(home, 0x2, (false, true), None, SPEEDS, (297, 7));
        assert!(!captain.awake && captain.period == PERIOD);
    }

    #[test]
    fn the_timers_keep_what_is_above_their_period() {
        // Ticks of 7 frames at 60 a second: the hero looks 3, 3 and then 2 ticks apart, as the
        // original's looks came 233 or 350 ms apart (#617).
        let mut look = Look::default();
        let looks: Vec<bool> = (0..8).map(|_| look.looks(7.0 / 60.0)).collect();
        assert_eq!(looks, [false, false, true, false, false, true, false, true]);
        // Exactly at its period it waits for the next tick.
        let mut clock = 0.3;
        assert!(!fires(&mut clock, 0.3));
        // A long tick fires once and keeps what is above its periods.
        let mut clock = 1.0;
        assert!(fires(&mut clock, 0.3) && (clock - 0.1).abs() < 1e-6);
        // Above ten periods it starts again from 0.
        let mut clock = 50.0;
        assert!(fires(&mut clock, 0.3) && clock == 0.0);
    }

    #[test]
    fn a_peaceful_creature_of_an_enter_function_takes_a_behaviour_by_its_class() {
        let made = |flags, created, creature, class| {
            let made = (true, created);
            Mind::new(
                Spot::default(),
                flags,
                made,
                None,
                SPEEDS,
                (creature, class),
            )
            .flags
        };
        // A fill's animals by the creature maker's lists and their constructor's critter bit: the
        // first rabbit wild, a pig farm, the other rabbits that bit alone, which no first update
        // replaces, so that they take no behaviour (#468).
        let fill = |creature| of_type(creature) | constructed(creature, 0);
        assert_eq!(made(fill(516), false, 516, 6), WILD | CRITTER);
        assert_eq!(made(fill(520), false, 520, 6), FARM);
        assert_eq!(made(fill(592), false, 592, 6), CRITTER);
        // A fill's type of class 6 on neither list and no critter: the loose farm animals' at the
        // first update.
        assert_eq!(made(fill(529), false, 529, 6), FARM_LOOSE);
        // `CreateNPC`'s without a tag: class 6 the loose farm animals', the jugglers theirs, the
        // others the townsfolk's; a tag or hostility keeps its own.
        assert_eq!(made(0, true, 560, 6), FARM_LOOSE);
        assert_eq!(made(0, true, 78, 3), JUGGLER);
        assert_eq!(made(0, true, 640, 3), TOWNSFOLK);
        assert_eq!(made(0x4000, true, 640, 3), 0x4000);
        assert_eq!(made(0x1, false, 512, 6), 0x1);
        // An `Init` function's creature without a tag keeps none and stands.
        let init = Mind::new(Spot::default(), 0, (false, true), None, SPEEDS, (560, 6));
        assert_eq!(init.flags, 0);
    }

    #[test]
    fn a_speaker_a_trader_or_a_kept_creature_takes_no_first_update() {
        let held = |flags, (dialogue, trader, kept)| {
            let mut mind = Mind::new(Spot::default(), flags, (true, true), None, SPEEDS, (692, 3));
            mind.hold(dialogue, trader, kept);
            mind.flags
        };
        // The merchant of 50,40 without a tag keeps none, as the novice with a dialogue does
        // (#482); a townsperson without either takes the townsfolk's.
        assert_eq!(held(0, (false, true, false)), 0);
        assert_eq!(held(0, (true, false, false)), 0);
        assert_eq!(held(0, (false, false, true)), 0);
        assert_eq!(held(0, (false, false, false)), TOWNSFOLK);
        // A tag's flags stay: the first update only gives a creature without any.
        assert_eq!(held(TOWNSFOLK, (false, true, false)), TOWNSFOLK);
    }

    #[test]
    fn a_crow_takes_off_from_one_near_and_walks_from_one_farther() {
        let mut rng = Rng::of(5, 13, 250);
        let home = at(1000.0, 1000.0);
        let mut crow = Mind::new(home, of_type(513), (true, false), None, SPEEDS, (513, 6));
        crow.flies = true;
        // Nearer than 200 it takes off, its point five runs' draws and 400 along the line away:
        // the one it fears 150 off along x, it flies 775 to 1,900 on along x.
        for _ in 0..200 {
            crow.flying = false;
            let fear = Some(at(850.0, 1000.0));
            let (to, why) = crow
                .behaves(home, fear, (false, None, true), &mut rng)
                .unwrap();
            assert_eq!(why, Why::Flees);
            assert!(crow.flying && crow.gait(why, true) == Gait::Flies);
            assert!((1775.0..=2900.0).contains(&to.x), "{to:?}");
            assert!((to.y - 1000.0).abs() < 1.0, "{to:?}");
        }
        // At 200 itself it takes off not: nearer than 200 alone.
        crow.flying = false;
        let (_, why) = crow
            .behaves(home, Some(at(800.0, 1000.0)), (false, None, true), &mut rng)
            .unwrap();
        assert!(why == Why::Flees && !crow.flying);
        // Farther, it walks away on the ground, and inside a dungeon or on a floor it runs.
        crow.flying = false;
        let fear = Some(at(750.0, 1000.0));
        let (_, why) = crow
            .behaves(home, fear, (false, None, true), &mut rng)
            .unwrap();
        assert!(!crow.flying && crow.gait(why, true) == Gait::Walks);
        let fear = Some(at(850.0, 1000.0));
        let (_, why) = crow
            .behaves(home, fear, (false, None, false), &mut rng)
            .unwrap();
        assert!(!crow.flying && crow.gait(why, false) == Gait::Runs);
        // A stroll takes it off, a crowded one at once.
        let (_, why) = crow
            .behaves(home, None, (true, None, true), &mut rng)
            .unwrap();
        assert!(why == Why::Strolls && crow.flying);
        // A rabbit does not fly.
        let mut rabbit = Mind::new(home, of_type(516), (true, false), None, SPEEDS, (516, 6));
        let fear = Some(at(850.0, 1000.0));
        let (_, why) = rabbit
            .behaves(home, fear, (false, None, true), &mut rng)
            .unwrap();
        assert!(!rabbit.flying && rabbit.gait(why, true) == Gait::Runs);
    }

    #[test]
    fn a_flyer_climbs_to_its_height_and_comes_down_where_it_stands() {
        let high = FLIES_HIGH;
        assert_eq!(climbs(0.0, (true, true), (0.5, high)), Some(55.0));
        // Below its height it climbs a whole step, past it; there or above, it is at it.
        assert_eq!(climbs(100.0, (true, true), (0.5, high)), Some(155.0));
        assert_eq!(climbs(155.0, (true, true), (0.5, high)), Some(high));
        assert_eq!(climbs(high, (true, true), (0.5, high)), Some(high));
        assert_eq!(climbs(100.0, (true, true), (0.1, 40.0)), Some(40.0));
        assert_eq!(climbs(100.0, (true, false), (0.5, high)), Some(45.0));
        assert_eq!(climbs(55.0, (true, false), (0.5, high)), None);
        assert_eq!(climbs(80.0, (false, true), (0.1, high)), None);
    }

    #[test]
    fn a_flyer_in_melee_is_no_flyer_but_in_its_flight_and_comes_down() {
        // A crow aloft in melee loses its flying at its decision, and comes down.
        let sight = hornets_sight(300.0, false);
        let mut crow = fighting(513);
        crow.flying = true;
        let mut rng = crate::spawning::Rng::of(1, 2, 3);
        crow.pursue(&sight, || true, &mut rng);
        assert!(!crow.flying && crow.descends);
        // Fled and walking its flight, it keeps it; a hornet always.
        let mut fleeing = fighting(513);
        fleeing.flying = true;
        fleeing.fled = true;
        let walking = Pursuit {
            walk: Some(Walking {
                target: Spot::new(10.0, 0.0),
                comes_on: false,
                runs: true,
            }),
            ..sight
        };
        fleeing.pursue(&walking, || true, &mut rng);
        assert!(fleeing.flying && !fleeing.descends);
        let mut hornet = fighting(190);
        hornet.flying = true;
        hornet.pursue(&sight, || true, &mut rng);
        assert!(hornet.flying && !hornet.descends);
        // Not fighting, nothing is taken.
        let mut idle = fighting(513);
        idle.fighting = false;
        idle.flying = true;
        idle.pursue(&sight, || true, &mut rng);
        assert!(idle.flying);
        // 110 a second, a hornet 220, to the ground.
        assert_eq!(descends(100.0, 513, 0.5), Some(45.0));
        assert_eq!(descends(30.0, 513, 0.5), None);
        assert_eq!(descends(55.0, 513, 0.5), None);
        assert_eq!(descends(150.0, 190, 0.5), Some(40.0));
        assert_eq!(descends(100.0, 336, 0.5), None);
    }

    #[test]
    fn a_flyer_in_melee_flies_at_most_half_its_distance_and_the_hornets_keep_flying() {
        // The hornets by their constructor's bit (#2569); a crow not.
        let hornet = |creature| {
            Mind::new(
                Spot::default(),
                HOSTILE | constructed(creature, crate::ways::FLIES),
                (false, false),
                None,
                SPEEDS,
                (creature, 2),
            )
        };
        for creature in [190, 335, 336] {
            assert!(hornet(creature).flying, "{creature}");
            assert!(!lands(creature), "{creature}");
        }
        assert!(!hornet(513).flying && lands(513) && lands(193));
        assert!(!lands(9) && !lands(514) && !lands(596));
        // 120 aloft, the Daemon's type 9 60, the bats none; in melee half the whole distance.
        assert_eq!(flies_up_to(190, None), FLIES_HIGH);
        assert_eq!(flies_up_to(9, None), 60.0);
        assert_eq!(flies_up_to(514, None), 0.0);
        assert_eq!(flies_up_to(595, Some(500.0)), 0.0);
        assert_eq!(flies_up_to(190, Some(97.9)), 48.0);
        assert_eq!(flies_up_to(190, Some(300.0)), FLIES_HIGH);
        assert_eq!(flies_up_to(9, Some(100.0)), 50.0);
        assert_eq!(flies_up_to(9, Some(150.0)), 60.0);
        assert_eq!(flies_up_to(190, Some(-4.0)), 0.0);
    }

    #[test]
    fn the_marked_undead_go_for_doors_and_the_rest_of_their_class_not() {
        let home = at(0.0, 0.0);
        let mind = |creature, class| {
            Mind::new(home, 0, (false, false), None, SPEEDS, (creature, class)).seeks_doors()
        };
        // A goblin goes; a skeleton warrior and a ghoul not, a magic skeleton, a mummy and the
        // black rider do (#1369); the beasts and the animals never.
        assert!(mind(76, 1));
        assert!(!mind(32, 5) && !mind(36, 5));
        assert!(mind(48, 5) && mind(44, 5) && mind(256, 5));
        assert!(!mind(190, 2) && !mind(516, 6));
    }

    #[test]
    fn an_animal_fears_one_that_attacks_from_farther() {
        let home = at(1000.0, 1000.0);
        let rabbit = Mind::new(home, of_type(516), (true, false), None, SPEEDS, (516, 6));
        let pig = Mind::new(home, of_type(520), (true, false), None, SPEEDS, (520, 6));
        let one = |x: f32, animal: bool, flags: u32, attacks: bool| Fearsome {
            at: at(x, 1000.0),
            animal,
            flags,
            attacks,
        };
        // The rabbit fears a creature within 300, one that attacks within 800, and an animal
        // only while it attacks.
        assert_eq!(rabbit.fears(&one(0.0, false, 0, false)), Some(300.0));
        assert_eq!(rabbit.fears(&one(0.0, false, 0, true)), Some(800.0));
        assert_eq!(rabbit.fears(&one(0.0, true, 0, false)), None);
        assert_eq!(rabbit.fears(&one(0.0, true, 0, true)), Some(800.0));
        // The pig within 200, an attacker within 800, a townsperson only while it attacks.
        assert_eq!(pig.fears(&one(0.0, false, 0, false)), Some(200.0));
        assert_eq!(pig.fears(&one(0.0, false, TOWNSFOLK, false)), None);
        assert_eq!(pig.fears(&one(0.0, false, TOWNSFOLK, true)), Some(800.0));
        assert_eq!(
            rabbit.fears(&one(0.0, false, TOWNSFOLK, false)),
            Some(300.0)
        );
        // The nearest within its own distance: an attacker 700 off over a walker 400 off, whom
        // the rabbit does not fear; none beyond.
        let feared = rabbit.nearest_feared(
            home,
            [one(1400.0, false, 0, false), one(1700.0, false, 0, true)],
        );
        assert_eq!(feared, Some(at(1700.0, 1000.0)));
        let feared = rabbit.nearest_feared(
            home,
            [one(1250.0, false, 0, false), one(1700.0, false, 0, true)],
        );
        assert_eq!(feared, Some(at(1250.0, 1000.0)));
        assert_eq!(
            rabbit.nearest_feared(
                home,
                [one(1300.0, false, 0, false), one(1800.0, false, 0, true)]
            ),
            None
        );
        assert_eq!(
            pig.nearest_feared(home, [one(1200.0, false, 0, false)]),
            None
        );
    }

    #[test]
    fn a_wild_animal_flees_at_a_run_and_a_farm_animal_steps_away() {
        let mut rng = Rng::of(48, 39, 2);
        let home = at(1000.0, 1000.0);
        let rabbit = Mind::new(home, of_type(516), (true, false), None, SPEEDS, (516, 6));
        let pig = Mind::new(home, of_type(520), (true, false), None, SPEEDS, (520, 6));
        let hero = at(1100.0, 1000.0);
        // Within 300 of the hero the rabbit runs from it, by half to twice its distance along x
        // and across by up to half of none; beyond, it stands.
        for _ in 0..100 {
            let (to, why) = behaviour(&rabbit, home, Some(hero), (false, None), &mut rng).unwrap();
            assert_eq!(why, Why::Flees);
            assert!(
                (800.0..=950.0).contains(&to.x) && (950.0..=1050.0).contains(&to.y),
                "{to:?}"
            );
        }
        // Within 200 the pig walks to the point beyond itself.
        let (to, why) = behaviour(&pig, home, Some(hero), (false, None), &mut rng).unwrap();
        assert!(
            why == Why::StepsAway && (to - at(900.0, 1000.0)).length() < 0.01,
            "{to:?}"
        );
        // Farther than 380 from home the rabbit walks back within 50 of it.
        let strayed = home + at(0.0, 400.0);
        let (to, why) = behaviour(&rabbit, strayed, None, (false, None), &mut rng).unwrap();
        let d = to - home;
        assert!(
            why == Why::GoesBack && d.x.abs() <= 50.0 && d.y.abs() <= 50.0,
            "{d:?}"
        );
        // A stroll stays within 100 of home for the rabbit, 150 for the pig.
        for _ in 0..200 {
            let (to, _) = behaviour(&rabbit, home, None, (true, None), &mut rng).unwrap();
            let d = to - home;
            assert!(d.x.abs() <= 100.0 && d.y.abs() <= 100.0, "{d:?}");
            let (to, _) = behaviour(&pig, home, None, (true, None), &mut rng).unwrap();
            let d = to - home;
            assert!(d.x.abs() <= 150.0 && d.y.abs() <= 150.0, "{d:?}");
        }
    }

    #[test]
    fn a_guard_strolls_about_its_post_and_goes_back_to_it() {
        let mut rng = Rng::of(50, 39, 4);
        let post = at(1000.0, 1000.0);
        let guard = Mind::new(post, 0x4000, (false, true), None, SPEEDS, (0, 3));
        // Within 90 of its post along each axis it stands; farther it walks back to it.
        let near = post + at(90.0, -90.0);
        assert_eq!(behaviour(&guard, near, None, (false, None), &mut rng), None);
        let far = post + at(20.0, 95.0);
        assert_eq!(
            behaviour(&guard, far, None, (false, None), &mut rng),
            Some((post, Why::GoesBack))
        );
        // By chance it strolls within 200 of its post, from wherever it stands; it fears no one.
        let hero = Some(far + at(1.0, 0.0));
        for _ in 0..100 {
            let (to, why) = behaviour(&guard, far, hero, (true, None), &mut rng).unwrap();
            let d = to - post;
            assert!(
                why == Why::Strolls && d.x.abs() <= 200.0 && d.y.abs() <= 200.0,
                "{d:?}"
            );
        }
        // Walking, it decides too: on a stroll farther than 90 it turns back to its post, within
        // 90 it walks on, going back already it goes on, and it may stroll again (#608).
        let stroll = Some(post + at(180.0, -150.0));
        assert_eq!(
            behaviour(&guard, far, None, (false, stroll), &mut rng),
            Some((post, Why::GoesBack))
        );
        assert_eq!(
            behaviour(&guard, near, None, (false, stroll), &mut rng),
            None
        );
        assert_eq!(
            behaviour(&guard, far, None, (false, Some(post)), &mut rng),
            None
        );
        let (_, why) = behaviour(&guard, far, None, (true, stroll), &mut rng).unwrap();
        assert_eq!(why, Why::Strolls);
        // An animal decides only standing.
        let rabbit = Mind::new(post, of_type(516), (true, false), None, SPEEDS, (516, 6));
        let strayed = post + at(500.0, 0.0);
        assert_eq!(
            behaviour(&rabbit, strayed, None, (true, stroll), &mut rng),
            None
        );
    }

    #[test]
    fn a_crowded_creature_parts_about_itself_but_near_the_worlds_diagonal() {
        let mut rng = Rng::of(50, 39, 5);
        let near = |to: Spot, at: Spot| (to - at).x.abs() <= 100.0 && (to - at).y.abs() <= 100.0;
        // At the start of the Seraphim, far from the diagonal: about itself, wherever home is.
        let here = at(173_688.0, 134_781.0);
        let home = here + at(250.0, 0.0);
        for _ in 0..50 {
            assert!(near(parting(home, here, &mut rng), here));
        }
        // Near the diagonal, its measure 30 to 400: about home.
        let here = at(10_000.0, 10_000.0);
        let home = at(10_100.0, 10_000.0);
        for _ in 0..50 {
            assert!(near(parting(home, here, &mut rng), home));
        }
        // On the diagonal at home, its measure 0: about itself.
        assert!(near(parting(here, here, &mut rng), here));
    }

    #[test]
    fn guards_and_townsfolk_take_torches_by_night_and_put_them_away_by_day() {
        let home = at(1000.0, 1000.0);
        let guard = Mind::new(home, GUARD, (false, false), None, SPEEDS, (640, 3));
        // A guard of an odd id: by night into its empty left hand, away by day or at dusk, a
        // shield kept.
        assert_eq!(guard.guard_torch(true, true, None), Some(Torch::Takes));
        assert_eq!(guard.guard_torch(true, true, Some(TORCH)), None);
        assert_eq!(
            guard.guard_torch(true, false, Some(TORCH)),
            Some(Torch::PutsAway)
        );
        assert_eq!(guard.guard_torch(true, true, Some(1753)), None);
        assert_eq!(guard.guard_torch(true, false, Some(1753)), None);
        assert_eq!(guard.guard_torch(true, false, None), None);
        // Of an even id, never; nor the types spared.
        assert_eq!(guard.guard_torch(false, true, None), None);
        assert_eq!(guard.guard_torch(false, false, Some(TORCH)), None);
        for spared in [71, 512, 600, 164] {
            let spared = Mind::new(home, GUARD, (false, false), None, SPEEDS, (spared, 3));
            assert_eq!(spared.guard_torch(true, true, None), None);
        }
        let animal = Mind::new(home, GUARD, (false, false), None, SPEEDS, (640, 6));
        assert_eq!(animal.guard_torch(true, true, None), None);
        // A townsperson on the evening's way outdoors by night takes one, not at dusk; on its
        // other ways it puts away whatever it holds there, but outdoors by night.
        let farmer = Mind::new(home, TOWNSFOLK, (true, true), None, SPEEDS, (640, 3));
        let outdoors_night = (true, true);
        assert_eq!(
            farmer.townsperson_torch(true, outdoors_night, None),
            Some(Torch::Takes)
        );
        assert_eq!(farmer.townsperson_torch(true, (true, false), None), None);
        assert_eq!(
            farmer.townsperson_torch(true, outdoors_night, Some(TORCH)),
            None
        );
        assert_eq!(
            farmer.townsperson_torch(false, outdoors_night, Some(TORCH)),
            None
        );
        assert_eq!(
            farmer.townsperson_torch(false, (false, true), Some(TORCH)),
            Some(Torch::PutsAway)
        );
        assert_eq!(
            farmer.townsperson_torch(false, (true, false), Some(1753)),
            Some(Torch::PutsAway)
        );
        assert_eq!(farmer.townsperson_torch(false, (true, false), None), None);
    }

    #[test]
    fn a_townsperson_rolls_home_an_animal_or_a_stop() {
        let mut rng = Rng::of(50, 39, 6);
        let home = at(1000.0, 1000.0);
        let farmer = Mind::new(home, TOWNSFOLK, (true, true), None, SPEEDS, (640, 3));
        let (pig, wife) = ("pig", "wife");
        let (mut homes, mut visits, mut stops) = (0, 0, 0);
        let (mut partners, mut walking, mut houses) = (0, 0, 0);
        for _ in 0..26_000 {
            match townsperson(&farmer, Some(wife), Some(pig), None, &mut rng) {
                Decision::GoesHome => homes += 1,
                Decision::Visits(animal) if animal == pig => visits += 1,
                Decision::Partner(partner, home) if partner == wife => {
                    partners += 1;
                    walking += usize::from(home);
                }
                Decision::House => houses += 1,
                Decision::Stop => stops += 1,
                other => panic!("{other:?}"),
            }
        }
        // Home in one roll of 26, the animal in one, a partner in two, one of them walking home.
        assert!((800..1_200).contains(&homes), "{homes}");
        assert!((800..1_200).contains(&visits), "{visits}");
        assert!((1_700..2_300).contains(&partners) && (800..1_200).contains(&walking));
        // A house in three rolls of 26.
        assert!((2_700..3_300).contains(&houses), "{houses}");
        assert_eq!(homes + visits + partners + houses + stops, 26_000);
        // Without a human or an animal those rolls walk home or stop.
        assert!((0..100).all(|_| !matches!(
            townsperson::<&str>(&farmer, None, None, None, &mut rng),
            Decision::Partner(..) | Decision::Visits(_)
        )));
        // Without an animal the roll of 1 stops; a child always rolls 20, a juggler 9.
        assert!((0..100).all(|_| roll(&farmer, &mut rng) != 9));
        let child = Mind::new(home, TOWNSFOLK, (true, true), None, SPEEDS, (702, 3));
        assert!((0..100).all(|_| roll(&child, &mut rng) == 20));
        let juggler = Mind::new(home, 0, (true, true), None, SPEEDS, (78, 3));
        assert_eq!(juggler.flags, JUGGLER);
        assert!((0..100).all(|_| roll(&juggler, &mut rng) == 9));
        assert!((0..100).all(|_| {
            townsperson(&juggler, Some(wife), Some(pig), None, &mut rng) == Decision::Juggle
        }));
    }

    #[test]
    fn a_townsperson_visits_the_second_nearest_trader_within_800() {
        let home = Spot::default();
        let smith = ("smith", at(300.0, 0.0));
        let wizard = ("wizard", at(700.0, 0.0));
        let merchant = ("merchant", at(900.0, 0.0));
        assert_eq!(
            trader_for(home, vec![wizard, smith, merchant]),
            Some("wizard")
        );
        assert_eq!(trader_for(home, vec![merchant, smith]), Some("smith"));
        assert_eq!(trader_for(home, vec![merchant]), Some("merchant"));
        assert_eq!(trader_for::<&str>(home, Vec::new()), None);
        // A citizen visits it in two rolls of 26, a farmer of the flag 8 in a third of those.
        let count = |flags| {
            let mind = Mind::new(home, flags, (true, true), None, SPEEDS, (652, 3));
            let mut rng = Rng::of(50, 39, 8);
            (0..26_000)
                .filter(|_| {
                    matches!(
                        townsperson(&mind, None, None, Some(smith.0), &mut rng),
                        Decision::Trade(_)
                    )
                })
                .count()
        };
        assert!(
            (1_700..2_300).contains(&count(CITIZEN)),
            "{}",
            count(CITIZEN)
        );
        assert!(
            (500..850).contains(&count(TOWNSFOLK)),
            "{}",
            count(TOWNSFOLK)
        );
    }

    #[test]
    fn a_child_plays_outside_and_gathers_about_the_hero_on_a_settlements_ground() {
        let mut rng = Rng::of(50, 39, 9);
        let home = Spot::default();
        let kid = Mind::new(home, TOWNSFOLK, (true, true), None, SPEEDS, (702, 3));
        let hero = at(1000.0, 0.0);
        // The hero off a settlement's ground, it plays about itself near home, toward home from
        // afar.
        for _ in 0..50 {
            let Child::Plays(to) = child(&kid, home, (hero, false, false), false, &mut rng) else {
                panic!("plays");
            };
            assert!(to.x.abs() <= 400.0 && to.y.abs() <= 400.0, "{to:?}");
            let far = at(2000.0, 0.0);
            let Child::Plays(to) = child(&kid, far, (hero, false, false), false, &mut rng) else {
                panic!("plays");
            };
            assert!((to - at(1200.0, 0.0)).length() < 0.01, "{to:?}");
        }
        // The hero on a settlement's ground, from afar it follows it (but in one case of 13 it
        // plays).
        let follows = (0..1300)
            .filter(|_| {
                child(&kid, home, (hero, false, false), true, &mut rng) == Child::FollowsHero
            })
            .count();
        assert!((1_150..1_250).contains(&follows), "{follows}");
        // Near, it mostly turns to the hero.
        let near = at(100.0, 0.0);
        let looks = (0..1300)
            .filter(|_| {
                matches!(
                    child(&kid, home, (near, false, false), true, &mut rng),
                    Child::LooksUp | Child::Speaks(_)
                )
            })
            .count();
        assert!((1_050..1_250).contains(&looks), "{looks}");
        // Before the Daemon it runs 700 away, within 400 more.
        let Child::Flees(to) = child(&kid, home, (near, true, false), true, &mut rng) else {
            panic!("flees");
        };
        assert!(
            (to.x + 700.0).abs() <= 400.0 && to.y.abs() <= 400.0,
            "{to:?}"
        );
        // The hero standing with Shift held shoos it within 500, about itself within 400, but
        // in one case of 13 it plays; farther it stays rather than follow.
        let shooed = (0..1300)
            .filter_map(
                |_| match child(&kid, home, (near, false, true), true, &mut rng) {
                    Child::Shooed(to) => Some(to),
                    _ => None,
                },
            )
            .inspect(|to| assert!(to.x.abs() <= 400.0 && to.y.abs() <= 400.0, "{to:?}"))
            .count();
        assert!((1_150..1_250).contains(&shooed), "{shooed}");
        let stays = (0..1300)
            .filter(|_| child(&kid, home, (hero, false, true), true, &mut rng) == Child::Stays)
            .count();
        assert!((1_150..1_250).contains(&stays), "{stays}");
    }

    #[test]
    fn a_townsperson_runs_700_from_its_threat() {
        let mut rng = Rng::of(50, 39, 10);
        let (here, goblin) = (Spot::default(), at(500.0, 0.0));
        for _ in 0..50 {
            let to = runs_from(here, goblin, &mut rng);
            assert!(
                (to.x + 700.0).abs() <= 100.0 && to.y.abs() <= 100.0,
                "{to:?}"
            );
        }
    }

    #[test]
    fn a_townsperson_follows_its_partner_and_meets_it() {
        let here = Spot::default();
        let partner = |d: f32| at(d, 0.0);
        assert_eq!(follow(here, partner(950.0), false), Why::GoesBack);
        assert_eq!(follow(here, partner(500.0), false), Why::Follows);
        assert_eq!(follow(here, partner(220.0), false), Why::GoesBack);
        assert_eq!(follow(here, partner(150.0), false), Why::Meets);
        assert_eq!(follow(here, partner(81.0), false), Why::Meets);
        assert_eq!(follow(here, partner(60.0), false), Why::StepsOff);
        // The hero is never left behind for its distance.
        assert_eq!(follow(here, partner(950.0), true), Why::Follows);
        assert_eq!(follow(here, partner(220.0), true), Why::GoesBack);
    }

    #[test]
    fn a_stroll_and_a_parting_come_in_one_tick_of_101_and_of_6() {
        let mut rng = Rng::of(0, 0, 3);
        let home = at(1000.0, 1000.0);
        let mut rabbit = Mind::new(home, of_type(516), (true, false), None, SPEEDS, (516, 6));
        // 10,000 ticks, about 99 strolls standing alone, and about 1,667 partings crowded.
        let strolls = (0..10_000)
            .filter(|_| {
                rabbit
                    .behaves(home, None, (false, None, false), &mut rng)
                    .is_some()
            })
            .count();
        assert!((70..130).contains(&strolls), "{strolls}");
        let mut farmer = Mind::new(home, TOWNSFOLK, (true, true), None, SPEEDS, (640, 3));
        let parts = (0..10_000)
            .filter(|_| farmer.parts(home, (true, true), &mut rng).is_some())
            .count();
        assert!((1_500..1_850).contains(&parts), "{parts}");
        assert!((0..100).all(|_| farmer.parts(home, (false, true), &mut rng).is_none()));
        assert!(!farmer.flying);
        // A crow takes its flight to part on the ground (`0x545D36`), on a floor not; crowded
        // or not, it takes none where it does not part.
        let crow = || {
            let mut crow = Mind::new(home, of_type(513), (true, false), None, SPEEDS, (513, 6));
            crow.flies = true;
            crow
        };
        let mut aloft = crow();
        while aloft.parts(home, (true, true), &mut rng).is_none() {
            assert!(!aloft.flying);
        }
        assert!(aloft.flying);
        let mut indoors = crow();
        while indoors.parts(home, (true, false), &mut rng).is_none() {}
        assert!(!indoors.flying);
        let mut alone = crow();
        assert!((0..100).all(|_| alone.parts(home, (false, true), &mut rng).is_none()));
        assert!(!alone.flying);
    }

    #[test]
    fn the_waters_crab_and_fish_take_no_behaviour() {
        let mut rng = Rng::of(0, 0, 3);
        let home = at(1000.0, 1000.0);
        let hero = Some(at(1020.0, 1000.0));
        for creature in [163, 164, 165, 166] {
            assert!(still(creature));
            // Made by the waters as by an `Enter` function, of class 6: the loose farm animals'
            // flag, which it keeps, and no stroll, no step away, crowded or not.
            let mut fish = Mind::new(home, 0, (true, false), None, SPEEDS, (creature, 6));
            assert_eq!(fish.flags, FARM_LOOSE);
            assert!((0..1_000).all(|_| {
                fish.behaves(home, hero, (true, None, false), &mut rng)
                    .is_none()
                    && fish
                        .behaves(home, None, (false, None, false), &mut rng)
                        .is_none()
            }));
        }
        // A chicken of the same flag steps away from the hero.
        assert!(!still(560) && !still(167) && !still(162));
        let mut chicken = Mind::new(home, 0, (true, false), None, SPEEDS, (560, 6));
        assert!(
            chicken
                .behaves(home, hero, (false, None, false), &mut rng)
                .is_some()
        );
    }

    #[test]
    fn the_idle_action_steps_about_home_or_turns_about_the_hero() {
        let hero = at(1000.0, 1000.0);
        let here = at(1500.0, 1000.0);
        let mut rng = Rng::of(48, 39, 1);
        let script = Mind::new(at(1480.0, 990.0), 0x1, (false, true), None, SPEEDS, (0, 0));
        let fill = Mind::new(here, 0x1, (true, false), None, SPEEDS, (0, 0));
        let (mut steps, mut homes, mut fidgets) = (0, 0, 0);
        let step = |mind: &Mind, rng: &mut Rng| match idle_action(mind, here, hero, rng) {
            Some(Idle::Step(target)) => Some(target),
            _ => None,
        };
        for _ in 0..2000 {
            if let Some(Idle::Fidget(_)) = idle_action(&script, here, hero, &mut rng) {
                fidgets += 1;
            }
            if let Some(target) = step(&script, &mut rng) {
                if target == script.home {
                    homes += 1;
                } else {
                    let d = target - here;
                    assert!(d.x.abs() <= 150.0 && d.y.abs() <= 150.0, "{d:?}");
                    steps += 1;
                }
            }
            // An `Enter` function's creature keeps its distance from the hero.
            if let Some(target) = step(&fill, &mut rng) {
                let (before, after) = ((here - hero).length(), (target - hero).length());
                assert!((before - after).abs() < 0.01, "{before} {after}");
            }
        }
        // A step in about 22 % of the actions, home in a quarter of them; a fidget in a tenth.
        assert!((350..550).contains(&(steps + homes)), "{steps} {homes}");
        assert!(homes > 50 && homes < steps, "{steps} {homes}");
        assert!((130..270).contains(&fidgets), "{fidgets}");
    }

    #[test]
    fn a_creature_riding_and_a_black_horse_take_no_idle_action_before_its_rolls() {
        let (hero, here) = (at(1000.0, 1000.0), at(1500.0, 1000.0));
        let mut rider = Mind::new(here, 0x1, (false, true), None, SPEEDS, (BLACK_RIDER, 5));
        rider.rides = Some(true);
        let horse = Mind::new(here, 0x1, (false, true), None, SPEEDS, (BLACK_HORSE, 0));
        let (mut rng, mut fresh) = (Rng::of(48, 22, 1), Rng::of(48, 22, 1));
        for _ in 0..500 {
            assert!(idle_action(&rider, here, hero, &mut rng).is_none());
            assert!(idle_action(&horse, here, hero, &mut rng).is_none());
        }
        // No roll taken: the dice go on as fresh ones.
        assert_eq!(
            [(); 8].map(|()| rng.below(1000)),
            [(); 8].map(|()| fresh.below(1000))
        );
        // On foot the rider fidgets and steps again, as any other creature.
        rider.rides = None;
        let acts = (0..500)
            .filter(|_| idle_action(&rider, here, hero, &mut rng).is_some())
            .count();
        assert!((50..250).contains(&acts), "{acts}");
    }

    #[test]
    fn a_woman_slaps_her_partner_in_one_meeting_of_eleven_from_100_to_140() {
        let mut rng = Rng::of(50, 39, 4);
        let home = Spot::default();
        let mut woman = Mind::new(home, TOWNSFOLK, (true, false), None, SPEEDS, (100, 3));
        woman.woman = true;
        let man = Mind::new(home, TOWNSFOLK, (true, false), None, SPEEDS, (101, 3));
        let slaps = |mind: &Mind, distance: f32, rng: &mut Rng| {
            (0..1100).filter(|_| mind.slaps(distance, rng)).count()
        };
        assert!((60..140).contains(&slaps(&woman, 120.0, &mut rng)));
        assert_eq!(slaps(&woman, 100.0, &mut rng), 0);
        assert_eq!(slaps(&woman, 140.0, &mut rng), 0);
        assert_eq!(slaps(&man, 120.0, &mut rng), 0);
    }

    #[test]
    fn a_fidget_tries_the_models_fun_clips_in_turn_else_its_attack() {
        let mut rng = Rng::of(48, 39, 3);
        // Without a fun clip, its attack's always.
        assert!((0..200).all(|_| fidget(0, &mut rng) == Fidget::Attack));
        // With the slots 181 and 185: half the attack's and a quarter more where neither is
        // taken; of the fun ones, the earlier taken twice as often as the later.
        let fun = (1 << 1) | (1 << 5);
        let (mut attack, mut first, mut second) = (0, 0, 0);
        for _ in 0..4000 {
            match fidget(fun, &mut rng) {
                Fidget::Attack => attack += 1,
                Fidget::Fun(181) => first += 1,
                Fidget::Fun(185) => second += 1,
                other => panic!("{other:?}"),
            }
        }
        assert!((2300..2700).contains(&attack), "{attack}");
        assert!((800..1200).contains(&first), "{first}");
        assert!((350..650).contains(&second), "{second}");
    }

    #[test]
    fn a_point_turns_about_the_vertical_as_the_worlds_do() {
        // A quarter turn takes the grid's x to its −y, and its y to its x.
        let x = Spot::new(1.0, 0.0).turned(90.0);
        let y = Spot::new(0.0, 1.0).turned(90.0);
        assert!((x - at(0.0, -1.0)).length() < 1e-6, "{x:?}");
        assert!((y - at(1.0, 0.0)).length() < 1e-6, "{y:?}");
        assert_eq!(Spot::default().unit(), Spot::default());
    }

    #[test]
    fn a_chain_of_shots_grows_by_a_tenth_up_to_1_7_and_falls_back_in_melee() {
        let mut chain = Chain::default();
        assert_eq!(chain.factor, 1.0);
        chain.raise();
        assert!((chain.factor - 1.1).abs() < 1e-6);
        for _ in 0..10 {
            chain.raise();
        }
        // Seven raises, the last from just below 1.7 to just above it.
        assert!((chain.factor - 1.7).abs() < 1e-5, "{}", chain.factor);
        chain.reset();
        assert_eq!(chain.factor, 1.0);
    }

    #[test]
    fn a_call_to_fight_in_mid_shot_raises_the_chain_once_until_the_next_update() {
        let mut mind = Mind::new(Spot::default(), 0x1, (false, true), None, SPEEDS, (75, 2));
        mind.group = Some(4);
        assert!(!mind.called_mid_shot(5));
        assert!(mind.called_mid_shot(4));
        assert!(!mind.called_mid_shot(4));
        assert!((mind.chain() - 1.1).abs() < 1e-6);
        mind.begins_update();
        assert!(mind.called_mid_shot(4));
        assert!((mind.chain() - 1.2).abs() < 1e-6);
        // A strike's end sets it back.
        mind.ends_strike(0);
        assert_eq!(mind.chain(), 1.0);
    }

    #[test]
    fn the_sides_make_two_creatures_hostile_by_the_table_and_the_spider() {
        // A peaceful creature of a side friendly to the heroes, 3 or 7, and a hostile one of 2 are
        // hostile both ways; two of a side are friends, as are the sides 0 and 6 of every side but
        // 13.
        for peaceful in [3, 7] {
            assert!(hostile(peaceful, 689, 2, 537) && hostile(2, 537, peaceful, 689));
        }
        assert!(!hostile(2, 76, 2, 537) && !hostile(3, 689, 3, 297));
        assert!(!hostile(6, 512, 2, 76) && !hostile(2, 76, 0, 0));
        assert!((0..16).all(|side| hostile(13, 0, side, 0)));
        // The medium spider is hostile to every creature but its own and the types 99 and 109,
        // and they to it, whatever their sides.
        assert!(hostile(2, 75, 2, 76) && hostile(2, 76, 2, 75));
        assert!(!hostile(2, 75, 2, 75) && !hostile(2, 99, 2, 75) && !hostile(2, 75, 2, 109));
        // The heroes' hostility is the same table's.
        assert_eq!(hostile_to_heroes(2, 76), hostile(2, 76, HEROES, 0));
        assert!(hostile_to_heroes(6, 75) && !hostile_to_heroes(3, 689));
    }

    #[test]
    fn a_creature_turned_over_takes_the_nearest_of_the_heros_hostiles_within_1000() {
        let seen = |distance| Listed {
            creature: 76,
            class: 8,
            hostile: false,
            distance,
        };
        let foe = |x| Foe {
            at: at(x, 0.0),
            takes_on: false,
            size: SIZE,
        };
        // The nearest of those nearer than 1,000, whatever their order; none beyond.
        let listed = [
            (foe(900.0), seen(900.0)),
            (foe(300.0), seen(300.0)),
            (foe(1_200.0), seen(1_200.0)),
        ];
        assert_eq!(turned_foe(&listed), Some(1));
        assert_eq!(turned_foe(&listed[2..]), None);
        assert_eq!(turned_foe(&[]), None);
        // Nearer than 1,000: one at 1,000 is not taken.
        assert_eq!(turned_foe(&[(foe(1_000.0), seen(1_000.0))]), None);
        // A goblin turned over by the effect 14, the hero seen near it, takes that foe at its
        // first look and fights it, its index after the fighters' (#3976).
        let mut goblin = Mind::new(at(0.0, 0.0), 0x1, (false, true), None, SPEEDS, (76, 2));
        goblin.turned = true;
        assert!(!goblin.hostile());
        let senses = Senses {
            dt: 0.1,
            seen: true,
            here: Spot::default(),
            hero: at(200.0, 0.0),
            hero_moves: false,
            takes_on: true,
            walking: false,
            sliding: false,
            flight: false,
            hero_size: SIZE,
            foes: &[foe(50.0)],
            listed: &listed,
            own: 0.0,
        };
        let thought = goblin.think(&senses, |_| true, || true, &mut Rng::of(1, 2, 3));
        assert!(thought.attacks && goblin.fighting);
        assert_eq!(thought.foe, Some(1 + 1));
        // From its idle state's thought, three ticks to its first walk or strike (#4300).
        let up = |mind: &mut Mind| (0..3).map(|_| mind.takes_up()).collect::<Vec<_>>();
        assert_eq!(
            up(&mut goblin),
            [TakeUp::Waits, TakeUp::Waits, TakeUp::Decides]
        );
        assert_eq!(goblin.takes_up(), TakeUp::Acts);
        // With none of the hero's hostiles near it, it takes none.
        let mut alone = Mind::new(at(0.0, 0.0), 0x1, (false, true), None, SPEEDS, (76, 2));
        alone.turned = true;
        let far = Senses {
            listed: &listed[2..],
            ..senses
        };
        let thought = alone.think(&far, |_| true, || true, &mut Rng::of(1, 2, 3));
        assert!(!thought.attacks && !alone.fighting);
        // So it waits for one, and goes at the one it finds a tick sooner.
        let thought = alone.think(&senses, |_| true, || true, &mut Rng::of(1, 2, 3));
        assert!(thought.attacks && alone.fighting);
        assert_eq!(
            up(&mut alone),
            [TakeUp::Waits, TakeUp::Decides, TakeUp::Acts]
        );
        // Its sides turned back meanwhile, it waits for none.
        let mut back = Mind::new(at(0.0, 0.0), 0x1, (false, true), None, SPEEDS, (76, 2));
        back.turned = true;
        back.think(&far, |_| true, || true, &mut Rng::of(1, 2, 3));
        back.turned = false;
        let unseen = Senses { seen: false, ..far };
        back.think(&unseen, |_| true, || true, &mut Rng::of(1, 2, 3));
        back.turned = true;
        let thought = back.think(&senses, |_| true, || true, &mut Rng::of(1, 2, 3));
        assert!(thought.attacks);
        assert_eq!(
            up(&mut back),
            [TakeUp::Waits, TakeUp::Waits, TakeUp::Decides]
        );
    }

    #[test]
    fn a_goblin_changed_into_a_chicken_stays_hostile_and_fights_not() {
        // A chicken (544, class 6) standing in for a goblin of the side 8 (#4057).
        let mut chicken = Mind::new(at(0.0, 0.0), 0x10, (false, true), None, SPEEDS, (544, 6));
        chicken.changed(8);
        assert!(chicken.hostile());
        assert_eq!((chicken.flags, chicken.side), (FARM_LOOSE, 8));
        // The hero seen beside it, it never comes at her, where a goblin does.
        let senses = Senses {
            dt: 0.5,
            seen: true,
            here: Spot::default(),
            hero: at(100.0, 0.0),
            hero_moves: false,
            takes_on: true,
            walking: false,
            sliding: false,
            flight: false,
            hero_size: SIZE,
            foes: &[],
            listed: &[],
            own: 0.0,
        };
        let mut rng = Rng::of(30, 73, 1);
        let attacks = |mind: &mut Mind, rng: &mut Rng| {
            (0..400).any(|_| mind.think(&senses, |_| true, || true, rng).attacks)
        };
        assert!(!attacks(&mut chicken, &mut rng) && !chicken.fighting);
        let mut goblin = Mind::new(at(0.0, 0.0), 0x1, (false, true), None, SPEEDS, (76, 8));
        assert!(attacks(&mut goblin, &mut rng));
    }

    #[test]
    fn a_hostile_guard_of_a_fill_stands_on_guard_where_it_would_step() {
        let senses = Senses {
            dt: 0.1,
            seen: true,
            here: Spot::default(),
            hero: at(1_000.0, 0.0),
            hero_moves: false,
            takes_on: true,
            walking: false,
            sliding: false,
            flight: false,
            hero_size: SIZE,
            foes: &[],
            listed: &[],
            own: 0.0,
        };
        // A plain hostile one steps about, beyond its wake's reach.
        let mut rng = Rng::of(30, 73, 1);
        let mut plain = Mind::new(at(0.0, 0.0), 0x1, (false, true), None, SPEEDS, (32, 2));
        let stepped = (0..400).any(|_| {
            plain
                .think(&senses, |_| true, || true, &mut rng)
                .step
                .is_some()
        });
        assert!(stepped && !plain.on_guard());
        // A fill's skeleton of the word `0x4001` stands on guard instead, its home moved, and
        // thinks nothing more there (#3073).
        let mut rng = Rng::of(30, 73, 1);
        let mut guard = Mind::new(at(0.0, 0.0), 0x4001, (false, true), None, SPEEDS, (32, 2));
        let mut steps = 0;
        for _ in 0..400 {
            steps += usize::from(
                guard
                    .think(&senses, |_| true, || true, &mut rng)
                    .step
                    .is_some(),
            );
            if guard.on_guard() {
                break;
            }
        }
        assert!(guard.on_guard() && steps == 0 && guard.home != at(0.0, 0.0));
        let near = Senses {
            hero: at(100.0, 0.0),
            ..senses
        };
        let thought = guard.think(&near, |_| true, || true, &mut rng);
        assert!(!thought.attacks && thought.step.is_none() && !guard.fighting());
        // A foe within 500 takes it into its fight.
        assert!(guard.guards(Spot::default(), at(400.0, 0.0)) && !guard.on_guard());
        // Fighting, or peaceful, or of no guards' mode, it does not.
        assert!(!guard.guards_instead() && !on_guard().guards_instead());
        assert!(!plain.guards_instead());
    }

    /// A guard of the start's kind, peaceful on the side 7, awake by its behaviour.
    fn on_guard() -> Mind {
        let mut guard = Mind::new(
            Spot::default(),
            0x4000,
            (false, true),
            None,
            SPEEDS,
            (689, 14),
        );
        guard.side = 7;
        guard.active = true;
        guard
    }

    #[test]
    fn a_hostile_guard_without_the_flags_bit_0_takes_its_behaviour_and_wakes_at_its_alarm() {
        let mut rng = Rng::of(22, 55, 2);
        // A bear of the start, `CreateNPC`'s mode `0x4000` with the tag `0x08`: hostile on the
        // side 14, its flags word the mode alone, in a group.
        let mut bear = Mind::new(
            at(0.0, 0.0),
            0x4000,
            (false, true),
            Some(7),
            SPEEDS,
            (537, 6),
        );
        bear.side = 14;
        assert!(bear.hostile() && !bear.awake());
        let senses = Senses {
            dt: 0.1,
            seen: true,
            here: Spot::default(),
            hero: at(300.0, 0.0),
            hero_moves: false,
            takes_on: true,
            walking: false,
            sliding: false,
            flight: false,
            hero_size: SIZE,
            foes: &[],
            listed: &[],
            own: 0.0,
        };
        // The hero's look gives it the idle action alone, without bit 0.
        let thought = bear.think(&senses, |_| true, || true, &mut rng);
        assert!(!thought.attacks && !bear.active && !bear.fighting());
        // Its group's alarm wakes it, and it takes its guard's behaviour, not the hero's pursuit.
        assert!(!bear.wakes(8) && bear.wakes(7));
        let thought = bear.think(&senses, |_| true, || true, &mut rng);
        assert!(!thought.attacks && bear.active && !bear.fighting());
        assert!(bear.guards(Spot::default(), at(300.0, 0.0)) && bear.fighting());
        // Busy, it neither wakes nor joins; one idle joins its fellow's fight.
        assert!(!bear.wakes(7) && !bear.joins(7));
        let mut fellow = Mind::new(
            at(0.0, 0.0),
            0x4000,
            (false, true),
            Some(7),
            SPEEDS,
            (538, 6),
        );
        fellow.side = 14;
        assert!(fellow.joins(7) && fellow.fighting());
        // With bit 0 it comes at the hero as before.
        let mut marked = Mind::new(at(0.0, 0.0), 0x4001, (false, false), None, SPEEDS, (537, 6));
        marked.side = 14;
        let thought = marked.think(&senses, |_| true, || true, &mut rng);
        assert!(thought.attacks && !marked.active);
    }

    #[test]
    fn a_guard_attacks_the_nearest_creature_hostile_to_it_within_500() {
        let here = Spot::default();
        let mut guard = on_guard();
        assert!(!guard.guards(here, at(500.0, 0.0)));
        assert!(guard.active && !guard.fighting());
        assert!(guard.guards(here, at(300.0, 400.0 - 0.01)));
        // It fights, and its behaviour waits.
        assert!(guard.fighting() && !guard.active);
        assert!(!guard.guards(here, at(10.0, 0.0)));
        // Its foe gone, it leaves the fight.
        guard.loses_foe();
        assert!(!guard.fighting() && !guard.active);
        // Not a guard, or one asleep.
        let mut asleep = on_guard();
        asleep.active = false;
        let mut farmer = on_guard();
        farmer.flags = TOWNSFOLK;
        for mut other in [asleep, farmer] {
            assert!(!other.guards(here, at(100.0, 0.0)));
        }
        // One with a bow attacks too, to fight at range (#670).
        let mut archer = on_guard();
        archer.ranged = true;
        assert!(archer.guards(here, at(100.0, 0.0)) && archer.fighting());
    }

    #[test]
    fn a_creature_waiting_in_its_queue_is_deaf_to_its_foes() {
        // `+0x200` bit `0x10` (#3253): a guard waiting leaves its fight, takes no event `0x100`,
        // its own, an alarm's or a sending's, and does not part; done, it hears them again.
        let here = Spot::default();
        let mut guard = on_guard();
        guard.group = Some(7);
        assert!(guard.guards(here, at(100.0, 0.0)));
        guard.waits(true);
        assert!(guard.deaf() && !guard.fighting());
        guard.active = true;
        assert!(!guard.guards(here, at(100.0, 0.0)));
        assert!(!guard.sent_at());
        assert!(!guard.joins(7));
        assert!(!guard.hears_alarm(7));
        let mut rng = Rng::of(1, 2, 3);
        for _ in 0..60 {
            assert!(guard.parts(here, (true, true), &mut rng).is_none());
        }
        guard.waits(false);
        assert!(!guard.deaf());
        assert!(guard.sent_at() && guard.fighting());
        // Hearing again leaves a fight it took up as it was.
        guard.waits(false);
        assert!(guard.fighting());
    }

    #[test]
    fn the_groups_alarm_sends_its_hostile_idle_members_at_the_hero() {
        let member = || {
            Mind::new(
                Spot::default(),
                0x1,
                (false, false),
                Some(7),
                SPEEDS,
                (76, 14),
            )
        };
        let mut idle = member();
        assert!(idle.hostile());
        assert!(!idle.hears_alarm(8));
        assert!(idle.hears_alarm(7) && idle.fighting());
        // Not one that fights already, goes for a door, waits deaf, or is no foe of the heroes.
        assert!(!idle.hears_alarm(7));
        let mut to_door = member();
        to_door.to_door = true;
        let mut deaf = member();
        deaf.waits(true);
        let mut friend = member();
        friend.turned = true;
        assert!(!friend.hostile());
        for mut other in [to_door, deaf] {
            assert!(!other.hears_alarm(7));
        }
        assert!(!friend.hears_alarm(7));
    }

    #[test]
    fn an_idle_hostile_creature_takes_a_creature_that_fights_near_it_in_a_tick_of_three() {
        let mut rng = Rng::of(22, 55, 1);
        // A bear woken by the hero 600 off, its home where it stands; a boss fights 200 from it.
        let senses = |foes| Senses {
            dt: 0.1,
            seen: true,
            here: Spot::default(),
            hero: at(600.0, 0.0),
            hero_moves: false,
            takes_on: true,
            walking: false,
            sliding: false,
            flight: false,
            hero_size: SIZE,
            foes,
            listed: &[],
            own: 0.0,
        };
        let bear = || {
            let mut bear = Mind::new(Spot::default(), 0x1, (false, false), None, SPEEDS, (537, 6));
            bear.side = 2;
            bear
        };
        let boss = [Foe {
            at: at(0.0, 200.0),
            takes_on: true,
            size: SIZE,
        }];
        let (mut at_boss, mut at_hero) = (0, 0);
        for _ in 0..600 {
            let mut mind = bear();
            let thought = mind.think(&senses(&boss), |_| true, || true, &mut rng);
            assert!(thought.attacks && mind.fighting(), "{thought:?}");
            match thought.foe {
                Some(0) => at_boss += 1,
                None => at_hero += 1,
                other => panic!("{other:?}"),
            }
        }
        // One tick in three, the boss in two cases of three of those: two in nine.
        assert!((100..170).contains(&at_boss), "{at_boss} {at_hero}");
        // None farther than the hero, nor beyond 800 of it; and the straight line is the foe's.
        let far = [
            Foe {
                at: at(0.0, 700.0),
                takes_on: true,
                size: SIZE,
            },
            Foe {
                at: at(-810.0, 0.0),
                takes_on: true,
                size: SIZE,
            },
        ];
        let mut blocked = 0;
        for _ in 0..200 {
            let mut mind = bear();
            let thought = mind.think(&senses(&far), |_| true, || true, &mut rng);
            assert_eq!(thought.foe, None);
            // With a straight line to the hero alone, it attacks the hero or, its foe taken,
            // nothing.
            let mut mind = bear();
            let to_hero = |to: Spot| to == at(600.0, 0.0);
            let thought = mind.think(&senses(&boss), to_hero, || false, &mut rng);
            assert_eq!(thought.foe, None);
            blocked += usize::from(!thought.attacks);
        }
        assert!((25..75).contains(&blocked), "{blocked}");
        // One with a bow takes the boss as often, to fight it at range (#670).
        let mut taken = 0;
        for _ in 0..600 {
            let mut archer = bear();
            archer.ranged = true;
            let thought = archer.think(&senses(&boss), |_| true, || true, &mut rng);
            taken += usize::from(thought.foe == Some(0));
        }
        assert!((100..170).contains(&taken), "{taken}");
    }

    #[test]
    fn the_underworlds_pairs_are_foes_and_take_each_other_among_the_heros_hostiles() {
        // 189 and 334 against 188 and 245, whatever their sides, both ways.
        for hunter in UNDERWORLD_HUNTERS {
            for hunted in UNDERWORLD_HUNTED {
                assert!(hostile(2, hunter, 2, hunted) && hostile(2, hunted, 2, hunter));
            }
        }
        assert!(!hostile(2, 189, 2, 334) && !hostile(2, 188, 2, 245));
        let listed = |creature, class, hostile, distance| Listed {
            creature,
            class,
            hostile,
            distance,
        };
        let no_roll = || -> u32 { unreachable!("no roll here") };
        // A hunter the nearest hunted within 500, with no roll.
        let near = [
            listed(245, 3, false, 450.0),
            listed(188, 3, false, 300.0),
            listed(700, 3, true, 100.0),
        ];
        assert_eq!(underworld_foe((189, 3), &near, 0.0, no_roll), Some(1));
        assert_eq!(underworld_foe((334, 15), &near[..1], 0.0, no_roll), Some(0));
        assert_eq!(
            underworld_foe((189, 3), &[listed(188, 3, false, 500.0)], 0.0, no_roll),
            None
        );
        // A dryad the nearest guard within 700 hostile one way or the other, by 1 of 2.
        let guards = [
            listed(10, GUARDS_CLASS, false, 100.0),
            listed(11, GUARDS_CLASS, true, 650.0),
            listed(12, GUARDS_CLASS, true, 300.0),
            listed(13, GUARDS_CLASS, true, 700.0),
        ];
        assert_eq!(
            underworld_foe((216, DRYADS_CLASS), &guards, 0.0, || 1),
            Some(2)
        );
        assert_eq!(
            underworld_foe((216, DRYADS_CLASS), &guards, 0.0, || 0),
            None
        );
        assert_eq!(
            underworld_foe((216, DRYADS_CLASS), &guards[3..], 0.0, no_roll),
            None
        );
        // A guard the nearest dryad nearer than it stands from the hero, hostile or not.
        let dryads = [
            listed(216, DRYADS_CLASS, false, 400.0),
            listed(217, DRYADS_CLASS, false, 250.0),
        ];
        assert_eq!(
            underworld_foe((10, GUARDS_CLASS), &dryads, 300.0, || 3),
            Some(1)
        );
        assert_eq!(
            underworld_foe((10, GUARDS_CLASS), &dryads, 250.0, no_roll),
            None
        );
        // Another creature none.
        assert_eq!(underworld_foe((537, 3), &near, 900.0, no_roll), None);
    }

    #[test]
    fn an_idle_hunter_of_the_underworld_takes_its_hunted_for_its_foe() {
        let mut rng = Rng::of(22, 55, 1);
        let hunted = Foe {
            at: at(0.0, 200.0),
            takes_on: true,
            size: SIZE,
        };
        let listed = [(
            hunted,
            Listed {
                creature: 188,
                class: 3,
                hostile: true,
                distance: 200.0,
            },
        )];
        let senses = Senses {
            dt: 0.1,
            seen: true,
            here: Spot::default(),
            hero: at(600.0, 0.0),
            hero_moves: false,
            takes_on: true,
            walking: false,
            sliding: false,
            flight: false,
            hero_size: SIZE,
            foes: &[],
            listed: &listed,
            own: 600.0,
        };
        let mut hunter = Mind::new(Spot::default(), 0x1, (false, false), None, SPEEDS, (189, 6));
        hunter.side = 2;
        let thought = hunter.think(&senses, |to| to == at(0.0, 200.0), || true, &mut rng);
        assert!(thought.attacks && thought.foe == Some(0), "{thought:?}");
        // Its index comes after the fighters': a fighter far beyond its look, and the nearer of
        // two hunted, the second of the list.
        let fighter = [Foe {
            at: at(-900.0, 0.0),
            takes_on: true,
            size: SIZE,
        }];
        let far = (
            Foe {
                at: at(0.0, 450.0),
                ..hunted
            },
            Listed {
                distance: 450.0,
                ..listed[0].1
            },
        );
        let two = [far, listed[0]];
        let senses = Senses {
            foes: &fighter,
            listed: &two,
            ..senses
        };
        let mut hunter = Mind::new(Spot::default(), 0x1, (false, false), None, SPEEDS, (189, 6));
        hunter.side = 2;
        let thought = hunter.think(&senses, |to| to == at(0.0, 200.0), || true, &mut rng);
        assert!(thought.attacks && thought.foe == Some(2), "{thought:?}");
    }
}
