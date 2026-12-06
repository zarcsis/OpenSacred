//! What the hero's spells do as they act (#872, #873; docs/re/arts.md, "The spells' cast", "The
//! objects' actions", "The Mage's spells"): `making` casts a spell and, once the share of its
//! clip still to play falls below the spell's, sends [`Acts`]. The fireball leaves for its
//! target's place as a bolt (`bolts`); the regeneration gives its bearer its record's effects
//! (`opensacred_rules::spells::effects`) at once, and the stone skin as its shield's clock passes
//! [`SHIELD_TIME`] at the cast's rate, and the crusader's strength after [`STRENGTH_TIME`]; the
//! holy shield turns arrows aside (`arrows`); the irritation and the conversion hold a hostile
//! creature with the effect 13, under which it leaves the hero alone (`ai`), and 14, which turns
//! its sides over (`effects`); the healing adds its health to its bearer's, its most at most. A
//! spell that lasts on its bearer gives it the effect `0x22` too. The Seraphim's
//! lightning strikes its target at once; her holy light stands at its point, and her blades of
//! light and her light go with their bearer, each striking about itself once a second for its
//! time ([`Aura`]). Each one's sight is its own module's (#1092): the stone skin's, the water
//! form's, the quickening's and the crusader's strength's strikes of light `light_strikes`'.
//!
//! The other spells act here too (docs/re/arts.md, "The Mage's other spells", "The Wood Elf's
//! spells", "The Dwarf's spells", "The Daemon's spells"): the Mage's teleport, water form
//! ([`Unseen`]), flesh to stone, ring of frost, banishing circle, hail of meteors, whirlwind, ice
//! splinters, chain lightning, fire spiral, purgatory, fire skin, quickening, gust, shield wall
//! and mana's spring; the Wood Elf's summoning (`followers`), changeling, speed, bubble, thorns,
//! plant cage, lost souls and plants' healing; the Dwarf's greed, mines, burrowing, armour and
//! steel; the Daemon's hell disk, call of death, force of hell, hellfire, tentacles, choir and
//! fear, a kill under his tentacles' effect raising a tentacle and one under his call's raising
//! its value ([`killed`]). Two of the weapon arts' objects fly and act here, as `making` sends
//! them: the Dark Elf's traps' ball, which lands as its explosion, pentagram, confusion, ground's
//! poison or fog ([`throw_trap()`]), and the Vampiress's death's kiss's skull ([`kiss()`]). A
//! creature's cast makes the same objects (`creature_casts`; [`meteors()`], [`thorns()`],
//! [`purgatory()`], [`skin()`], [`strikes_about()`], [`throw_trap()`]), which then strike the
//! heroes alone.

use bevy::prelude::*;
use opensacred_rules::arts::bolt_damages;
use opensacred_rules::fight::Effect;
use opensacred_rules::particles::{ChainBolt, Regen, StrikeKind};
use opensacred_rules::spells::{
    self, BEAT, BORNE, CONVERSION, CRUSADERS_STRENGTH, FIRE_SKIN, FIREBALL, HEALING, HOLY_SHIELD,
    IRRITATION, LIGHTNING, QUICKENING, REIKI, SHIELD_TIME, SHIELD_WALL, SPRING, STONE_SKIN,
    STRENGTH_TIME, WALL_TIME,
};

use crate::crowd::InTheWay;
use crate::effects::Effects;
use crate::fight::{self, Combat, Health};
use crate::frame::{Playing, Step};
use crate::game::AppState;
use crate::hero::Body;
use crate::npcs::Dies;
use crate::terrain::Level;
use crate::{ai, arrows};

/// A spell acting: its caster, the spell, its target (the caster for one on itself), the point
/// it was aimed at, and its level in play.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Acts {
    pub caster: Entity,
    pub spell: u16,
    pub target: Entity,
    pub point: Vec3,
    pub level: u32,
}

/// A spell's effects waiting for its object's clock, the stone skin's, the quickening's, the
/// shield wall's or the crusader's strength's: what is left of it in the world's seconds, and
/// the skin its action 6 asks with them, if any, for its seconds (`skins`).
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Shielding {
    left: f32,
    effects: Vec<(Effect, f32)>,
    #[serde(with = "crate::skins::kept")]
    skin: Option<(crate::skins::Overlay, f32)>,
}

impl bevy::ecs::entity::MapEntities for Shielding {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, _: &mut E) {}
}

/// A spell's effects waiting for its object's clock, which a save keeps with the skin they ask
/// (#3767).
impl crate::doings::Saves for Shielding {
    type Saved = Shielding;

    fn saved(&self, _: &crate::doings::Moment) -> Option<Self> {
        Some(self.clone())
    }

    fn again(saved: Self, _: &crate::doings::Moment) -> Option<Self> {
        Some(saved)
    }
}

/// An object that strikes about itself once a [`BEAT`] for its time (`opensacred_rules::spells::
/// area`): its caster, the bearer it follows, if any, its reach, the classes it strikes alone,
/// its damages, if any, the effects it gives a creature it strikes that holds none keyed by its
/// spell `key` (the Daemon's fear's), the level it strikes on, its time left and its cooldown.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "SpellAura")]
struct Aura {
    #[serde(with = "crate::names::required")]
    caster: Entity,
    #[serde(with = "crate::names::optional")]
    follows: Option<Entity>,
    reach: f32,
    /// Its area's classes, which a save keeps by its key ([`SpellObject::Aura`]).
    #[serde(skip)]
    classes: &'static [u8],
    damages: Option<[f32; 4]>,
    gives: Vec<(Effect, f32)>,
    key: u16,
    level: Level,
    left: f32,
    cooldown: f32,
    /// Whom it strikes: about itself, the creature it follows alone (the choir's), or one
    /// creature at random by the hellfire's choice.
    strikes: Strikes,
}

/// The factor of the strikes of a trap's aura, the ground's poison 1052's
/// (`fight::Rules::trap_factor`, `0x5AC6E9`); 1 for an aura without it.
#[derive(Component, Clone, Copy, Debug)]
struct TrapFactor(f32);

/// The level of a gust's spell, whose object disarms the creatures it strikes by its roll
/// (`spells::gust_disarms`, #2298).
#[derive(Component, Clone, Copy, Debug)]
struct Disarms(u32);

/// Whom an [`Aura`] strikes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
// Named apart from the bolts' strikes (`bolts::Strikes`), which the saves' layouts trace by name
// (#4097); RON writes no names.
#[serde(rename = "AuraStrikes")]
enum Strikes {
    About,
    Bearer,
    OneAtRandom,
}

/// The bone a soul turns toward, its target's or its caster's, else the root: `0x44CBB0`'s bone of
/// the kind 3, the neck, its second argument 1 asking for no jitter of its own (#4229).
const SOUL_AIM: [&str; 1] = [arrows::NECK];

/// The Daemon's hell disk, the Mage's purgatory or a lost soul of the Wood Elf's: its caster, the
/// creature it homes on, the one it struck last, its damages, its level, its time left, its
/// cooldown, its speed, how near it strikes a creature with the creature's size, whether it
/// strikes every creature within its reach rather than the first it touches (the purgatory's),
/// and how it flies.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct Disk {
    #[serde(with = "crate::names::required")]
    caster: Entity,
    #[serde(with = "crate::names::optional")]
    target: Option<Entity>,
    #[serde(with = "crate::names::optional")]
    last: Option<Entity>,
    damages: [f32; 4],
    level: Level,
    left: f32,
    cooldown: f32,
    speed: f32,
    reach: f32,
    all: bool,
    flight: Flight,
}

/// How a [`Disk`] flies: homing over the ground at once (the purgatory's), along a soul's heading
/// in three dimensions turning at its turn a second (#2058), or along the hell disk's, turning
/// past its slack toward its target's neck or a point over its caster's (#2115).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "DiskFlight")]
enum Flight {
    Homes,
    Soul { heading: Vec3, turn: f32 },
    HellDisk { heading: Vec3 },
}

/// A zone of the banishing circle (the kind 2, `0xAD2530`): its centre and cell, its level, and
/// its time left.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct Banishing {
    centre: Vec3,
    cell: (i32, i32),
    level: Level,
    left: f32,
}

/// A creature that the Wood Elf's changeling changed into an animal (the effect 20's adder,
/// `0x5848A8`): hidden, its mind and its place in the way kept for its change back.
#[derive(Component, Clone, Debug)]
pub(crate) struct Changed {
    mind: Box<ai::Mind>,
    way: InTheWay,
}

impl Changed {
    /// Its place in the others' way, kept for its change back: the level it stands on.
    pub(crate) fn way(&self) -> &InTheWay {
        &self.way
    }
}

/// A creature changed into an animal as a save keeps it (#3767): its mind, kept for its change
/// back, its references by their names; its place where it stands hidden, which its sector keeps
/// (`npcs`), and its animal, which the save keeps apart (`npcs::SavedAnimal`).
#[derive(
    Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, bevy::ecs::entity::MapEntities,
)]
pub struct SavedChanged {
    #[entities]
    mind: ai::SavedMind,
}

/// The change of `entity` as a save keeps it, if it is changed.
pub(crate) fn saved_changed(
    world: &World,
    entity: Entity,
    at: &crate::doings::Moment,
) -> Option<SavedChanged> {
    let changed = world.get::<Changed>(entity)?;
    let mind = <ai::Mind as crate::doings::Saves>::saved(&changed.mind, at)?;
    Some(SavedChanged { mind })
}

/// Changes the loaded creature `entity` again as `saved` keeps it (#3767), as [`change`] did:
/// hidden, its mind and its place in the way kept for its change back, its items gone; its
/// animal is the save's own, made again under its name (`npcs::animals_again`).
pub(crate) fn change_again(
    world: &mut World,
    entity: Entity,
    saved: SavedChanged,
    at: &crate::doings::Moment,
) {
    let Some(mind) = <ai::Mind as crate::doings::Saves>::again(saved.mind, at) else {
        return;
    };
    crate::npcs::strip(world, entity);
    let Ok(mut creature) = world.get_entity_mut(entity) else {
        return;
    };
    let Some(way) = creature.take::<InTheWay>() else {
        return;
    };
    creature.remove::<(ai::Mind, crate::npcs::Walk, crate::npcs::Strikes)>();
    creature.insert((
        Visibility::Hidden,
        Changed {
            mind: Box::new(mind),
            way,
        },
    ));
}

/// The animal that a changed creature, `original`, is for its time left (the effect 20 keyed by
/// 36, `0x795E20`).
#[derive(Component, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Changeling {
    #[serde(with = "crate::names::required")]
    original: Entity,
    left: f32,
}

impl bevy::ecs::entity::MapEntities for Changeling {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.original = mapper.get_mapped(self.original);
    }
}

/// The animal of a changed creature, which a save keeps with its creature by its name
/// (#3767): one whose creature the load finds not goes as its time is out, changing nothing
/// back.
impl crate::doings::Saves for Changeling {
    type Saved = Changeling;

    fn saved(&self, _: &crate::doings::Moment) -> Option<Self> {
        Some(*self)
    }

    fn again(saved: Self, _: &crate::doings::Moment) -> Option<Self> {
        Some(saved)
    }
}

/// A changeling's animal that stands in for its creature (the effect 20's adder, `0x5848A8`;
/// docs/re/arts.md, "The changed creature"), as [`stand_in`] made it: of its creature's side and
/// the loose farm animals' flags (`opensacred_rules::minds::Mind::changed`), and worth its
/// creature's experience, which the kill reads by the creature's stats; its own type's worth
/// kept for its drop, which reads the animal's type (`0x43AD80` at `0x559FAE`, `drops`).
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct StandsIn {
    pub(crate) own: Option<fight::Worth>,
}

/// Makes each changeling's animal stand in for its creature ([`StandsIn`]) once both are there:
/// as the change makes it, and as a load makes it again with its change. So it is the hero's
/// foe by its creature's side, struck by her and her arts, and it strikes nothing: the hero's
/// look and its timer wake it to no fight, and a strike turns it not (`ai`; docs/decisions/arts.md,
/// "Changeling a stand-in for its creature").
fn stand_in(
    mut commands: Commands,
    mut animals: Query<
        (Entity, &Changeling, &mut ai::Mind, Option<&fight::Worth>),
        Without<StandsIn>,
    >,
    creatures: Query<(&Changed, Option<&fight::Worth>)>,
) {
    for (animal, changeling, mut mind, own) in &mut animals {
        let Ok((changed, worth)) = creatures.get(changeling.original) else {
            continue;
        };
        mind.thinks.changed(changed.mind.side);
        let mut animal = commands.entity(animal);
        animal.insert(StandsIn { own: own.copied() });
        if let Some(&worth) = worth {
            animal.insert(worth);
        }
    }
}

/// The Dark Elf's trap's ball (867, `cParticleSystem_ball`): its caster, its art and level in
/// play, its damages' multipliers and its strikes' factor (`fight::Rules::trap_factor`), where it
/// flies from and to, its level, the part of its course flown, and whether its throw has sounded.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "SpellTrapBall")]
struct Ball {
    #[serde(with = "crate::names::required")]
    caster: Entity,
    art: u16,
    spell_level: u32,
    multipliers: [f32; 4],
    factor: f32,
    from: Vec3,
    to: Vec3,
    level: Level,
    s: f32,
    shown: bool,
}

/// The pentagram 782 of the trap 1050 (`0x772C40`): its caster, its damages and its strike's
/// factor, its level, the time until it is armed and its life, and the level at or below which it
/// slays outright.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
// Named apart from the particles' pentagram (`opensacred_rules::particles::Pentagram`), which the
// saves' layouts trace by name (#4097); RON writes no names.
#[serde(rename = "TrapPentagram")]
struct Pentagram {
    #[serde(with = "crate::names::required")]
    caster: Entity,
    damages: [f32; 4],
    factor: f32,
    level: Level,
    arms: f32,
    left: f32,
    slays: u32,
}

/// The confusion 871 of the trap 1051 (`0x778F40`): the trap's level in play, its caster's level,
/// its level, its life and its cooldown.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct Confusion {
    spell_level: u32,
    caster_level: u32,
    level: Level,
    left: f32,
    cooldown: f32,
}

/// The fog's zone of the trap 1053 (the kind 4, `0xAD2530`): its cell, its level, the trap's
/// level in play and its time left.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct Fog {
    cell: (i32, i32),
    level: Level,
    spell_level: u32,
    left: f32,
}

/// Throws the trap `art` at the level in play `spell_level` of `caster` from `from` to `to` on
/// `level`, its damages' multipliers `multipliers` (`0x506770`): a ball that makes the trap
/// where it lands.
pub fn throw_trap(
    commands: &mut Commands,
    caster: Entity,
    (art, spell_level): (u16, u32),
    (multipliers, factor): ([f32; 4], f32),
    (from, to, level): (Vec3, Vec3, Level),
) {
    commands.spawn((
        Ball {
            caster,
            art,
            spell_level,
            multipliers,
            factor,
            from,
            to,
            level,
            s: 0.0,
            shown: false,
        },
        crate::trap_balls::Thrown(art),
        Transform::from_translation(from),
        Visibility::Inherited,
        DespawnOnExit(AppState::InGame),
    ));
}

/// The trap's ball's sounds (`cParticleSystem_ball`, 867): `DELF_WURFCAST` as it is thrown
/// (`0x79EA50`), and `DELF_SPRENGSATZ` where the explosive charge's lands (`0x79E730`, the art
/// 1049), each at the volume 1 and the sample's own rate.
const THROW_SOUND: u32 = 2057;
const EXPLOSION_SOUND: u32 = 2056;
/// The pentagram's sounds (`cParticleSystem_pentagrammKiller`, 782): `MAGE_PENTAGRAMM_CAST` as it
/// starts (`0x773790`), `MAGE_PENTAGRAMM_LOOP` once it is armed, 2 s on, until it goes, and
/// `MAGE_PENTAGRAMM_HIT` as it bursts (`0x772C40`).
const PENTAGRAM_CAST: u32 = 2008;
const PENTAGRAM_HIT: u32 = 2009;
const PENTAGRAM_LOOP: u32 = 2010;
/// The other traps' objects: the confusion's `DELF_VERWIRRUNG_LOOP` and the ground poison's
/// `DELF_GIFTHAUCH_LOOP` from their starts while they live (`cParticleSystem_confusion`, 871,
/// `0x7792C0`; `cParticleSystem_groundPoison`, 792, `0x778D10`), and each of the fog's four sights'
/// `DELF_SCHLACHTENNEBEL` as it starts (`cParticleSystem_battlefog`, 868, `0x7709F0`).
const CONFUSION_LOOP: u32 = 2067;
const POISON_LOOP: u32 = 2054;
const FOG_SOUND: u32 = 2055;
/// The homing souls' loop, `HELF_AHNEN_LOOP` from each one's start while it flies: the lost
/// souls' (850 `FX_LOSTSOULS`, `0x79D36C`) and the death's kiss's skull's (905
/// `FX_FLYINGSKULL`, `0x7A6399`).
const SOULS_LOOP: u32 = 2058;
/// The Daemon's objects' loops from their starts while they live: the hell disk's
/// `DEMON_HOELLENDISK_LOOP` (1005, `0x7AE040`), the demon fire's `DEMON_HOELLENFEUER` (1015,
/// `0x7B3110`) and the tentacles' `DEMON_TENTAKEL_LOOP` (1013, `0x7B1990`).
const HELL_DISK_LOOP: u32 = 2119;
/// The Daemon's other two loops ([`HELL_DISK_LOOP`]): the demon fire's and the tentacles'.
const DEMON_FIRE_LOOP: u32 = 2124;
const TENTACLES_LOOP: u32 = 2123;
/// The call of death's object at each kill (1010, the particle system `callofdeath`, made at the
/// corpse at `0x533ABD`), whose sight is `doom_signs`': its `VAMP_SHORTCAST` once as it starts
/// (`0x7AFD9E`).
const DOOM_KILL_SOUND: u32 = 2078;

/// Flies each trap's ball on its arc to its point in 2/3 s (`0x5A706C`), gone without a trap at
/// a cell it may not cross, and makes its trap where it lands, of its spell's record at the
/// trap's level (`0x79E730`, `0x5B2600`'s action 1): the explosion 794 striking once within 80,
/// the pentagram 782, the confusion 871, the ground's poison 792 striking within 80 once a
/// second, or the fog's zone with its four sights 868. The ball sounds as it is thrown, and the
/// explosion's where it lands ([`THROW_SOUND`], [`EXPLOSION_SOUND`]).
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments, its queries with their \
              filters"
)]
fn balls(
    mut commands: Commands,
    time: Res<Time>,
    arts: Option<Res<crate::arts::HeroArts>>,
    heights: Res<crate::terrain::Heights>,
    experience: Res<fight::Experience>,
    (mut hits, mut sounds, mut points): (
        MessageWriter<fight::Hit>,
        MessageWriter<crate::sfx::Play>,
        MessageWriter<crate::sfx::PlayAt>,
    ),
    mut flying: Query<(Entity, &mut Ball, &mut Transform)>,
    creatures: Query<
        (
            Entity,
            &Transform,
            &InTheWay,
            &ai::Mind,
            &Health,
            Option<&arrows::Size>,
        ),
        (Without<Body>, Without<Dies>, Without<Ball>),
    >,
    bodies: Query<(Entity, &GlobalTransform, &Body, &Health), Without<Dies>>,
) {
    let dt = time.delta_secs();
    for (entity, mut ball, mut transform) in &mut flying {
        if !ball.shown {
            ball.shown = true;
            sounds.write(crate::sfx::Play {
                sound: crate::sfx::Of::Id(THROW_SOUND),
                at: Some(entity),
                rate: (0.5, crate::sfx::Roll::None),
            });
        }
        ball.s = (ball.s + opensacred_rules::arts::BALL_RATE * dt).min(1.0);
        let at = ball.from.lerp(ball.to, ball.s);
        let cell = crate::paths::cell_of(at.x, at.z);
        if !heights.passes(cell, ball.level) {
            debug!("spells: the trap's ball {entity} breaks at {cell:?}");
            commands.entity(entity).despawn();
            continue;
        }
        transform.translation =
            at + Vec3::Y * opensacred_rules::arts::ball_rise(ball.s) * crate::iso::MODEL_SCALE;
        if ball.s < 1.0 {
            continue;
        }
        commands.entity(entity).despawn();
        let spell = opensacred_rules::arts::trap_spell(ball.art);
        let Some(record) = arts
            .as_ref()
            .and_then(|arts| arts.tables.spells.iter().find(|s| s.id == spell))
        else {
            continue;
        };
        let level = i32::try_from(ball.spell_level).unwrap_or(1);
        let damages = bolt_damages(record, level, ball.multipliers);
        let seconds = fight_seconds(spells::value(record, 0, ball.spell_level));
        let here = ball.to;
        info!(
            "spells: the trap {} lands at {here} of the spell {spell}",
            ball.art
        );
        match ball.art {
            1049 => {
                points.write(crate::sfx::PlayAt {
                    sound: crate::sfx::Of::Id(EXPLOSION_SOUND),
                    point: here,
                    rate: (0.5, crate::sfx::Roll::None),
                    factor: 1.0,
                });
                // The explosion strikes once every hostile creature within 80 and its size; a
                // creature's, the heroes alone (#2731), as its objects that strike do (#1854).
                let struck: Vec<Entity> = if bodies.contains(ball.caster) {
                    creatures
                        .iter()
                        .filter(|(_, at, way, mind, health, size)| {
                            let reach = opensacred_rules::arts::EXPLOSION_REACH
                                + size.map_or(arrows::size(0), |size| size.0);
                            way.creature
                                && way.level == ball.level
                                && mind.hostile()
                                && health.current > 0
                                && (at.translation - here).xz().length() < reach
                        })
                        .map(|(target, ..)| target)
                        .collect()
                } else {
                    let reach = opensacred_rules::arts::EXPLOSION_REACH + arrows::size(0);
                    heroes_on(&bodies, ball.level)
                        .into_iter()
                        .filter(|&(_, at)| (at - here.xz()).length() < reach)
                        .map(|(hero, _)| hero)
                        .collect()
                };
                for target in struck {
                    hits.write(fight::Hit {
                        attacker: ball.caster,
                        target,
                        share: ball.factor,
                        ranged: false,
                        art: None,
                        fixed: Some(damages),
                        sure: true,
                        poison: false,
                        ward: true,
                        hurled: false,
                        object: true,
                        mount: false,
                        marks: false,
                    });
                }
                // The bomb trap's blast (`explosions`).
                crate::explosions::blast(&mut commands, here, true);
            }
            1050 => {
                points.write(crate::sfx::PlayAt {
                    sound: crate::sfx::Of::Id(PENTAGRAM_CAST),
                    point: here,
                    rate: (0.5, crate::sfx::Roll::None),
                    factor: 1.0,
                });
                commands.spawn((
                    Pentagram {
                        caster: ball.caster,
                        damages,
                        factor: ball.factor,
                        level: ball.level,
                        arms: opensacred_rules::arts::PENTAGRAM_ARMS,
                        left: seconds,
                        slays: spells::value(record, 1, ball.spell_level),
                    },
                    crate::trap_landings::Landing::Pentagram(seconds),
                    Transform::from_translation(here),
                    Visibility::Inherited,
                    DespawnOnExit(AppState::InGame),
                ));
            }
            1051 => {
                commands.spawn((
                    Confusion {
                        spell_level: ball.spell_level,
                        caster_level: experience.level,
                        level: ball.level,
                        left: seconds,
                        cooldown: 0.0,
                    },
                    crate::trap_landings::Landing::Confusion,
                    Transform::from_translation(here),
                    Visibility::Inherited,
                    crate::hums::Hum(CONFUSION_LOOP),
                    DespawnOnExit(AppState::InGame),
                ));
            }
            1052 => {
                commands.spawn((
                    Aura {
                        caster: ball.caster,
                        follows: None,
                        reach: opensacred_rules::arts::POISON_REACH,
                        classes: &[],
                        damages: Some(damages),
                        gives: Vec::new(),
                        key: ball.art,
                        level: ball.level,
                        left: seconds,
                        cooldown: 0.0,
                        strikes: Strikes::About,
                    },
                    crate::trap_landings::Landing::Poison {
                        by_hero: bodies.contains(ball.caster),
                    },
                    TrapFactor(ball.factor),
                    Transform::from_translation(here),
                    Visibility::Inherited,
                    crate::hums::Hum(POISON_LOOP),
                    DespawnOnExit(AppState::InGame),
                ));
            }
            _ => {
                commands.spawn((
                    Fog {
                        cell: crate::paths::cell_of(here.x, here.z),
                        level: ball.level,
                        spell_level: ball.spell_level,
                        left: seconds,
                    },
                    Transform::from_translation(here),
                    Visibility::Inherited,
                    DespawnOnExit(AppState::InGame),
                ));
                let from = opensacred_rules::arts::FOG_FROM;
                for (x, z) in [(from, from), (from, -from), (-from, from), (-from, -from)] {
                    points.write(crate::sfx::PlayAt {
                        sound: crate::sfx::Of::Id(FOG_SOUND),
                        point: here + Vec3::new(x, 0.0, z),
                        rate: (0.5, crate::sfx::Roll::None),
                        factor: 1.0,
                    });
                }
                // Its four fogs look as their system (`battle_fogs`).
                for (x, z) in [(from, from), (from, -from), (-from, from), (-from, -from)] {
                    crate::battle_fogs::rise(
                        &mut commands,
                        here + Vec3::new(x, 0.0, z),
                        seconds,
                        crate::battle_fogs::Variant::Plain,
                    );
                }
            }
        }
    }
}

/// Arms each pentagram 2 s after it is made, and bursts it on the first hostile creature within
/// 50 and its size, once (`0x772C40`, the hits `0x30E`): each hostile creature so near takes its
/// fire and poison, or one of a level at or below its value 1 dies suddenly at its caster's hands
/// (`fight::SuddenDeath`, #4044); past its life it goes.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn pentagrams(
    mut commands: Commands,
    time: Res<Time>,
    (mut hits, mut deaths, mut sounds): (
        MessageWriter<fight::Hit>,
        MessageWriter<fight::SuddenDeath>,
        MessageWriter<crate::sfx::PlayAt>,
    ),
    mut pentagrams: Query<(Entity, &mut Pentagram, &Transform)>,
    creatures: Query<
        (
            Entity,
            &Transform,
            &InTheWay,
            &ai::Mind,
            &Health,
            Option<&arrows::Size>,
        ),
        (Without<Body>, Without<Dies>, Without<Pentagram>),
    >,
) {
    let dt = time.delta_secs();
    for (entity, mut pentagram, at) in &mut pentagrams {
        let armed = pentagram.arms <= 0.0;
        pentagram.arms -= dt;
        pentagram.left -= dt;
        if pentagram.left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        if pentagram.arms > 0.0 {
            continue;
        }
        // Armed, it loops its sound until it goes (`0x772C40`'s state 1).
        if !armed {
            commands
                .entity(entity)
                .insert(crate::hums::Hum(PENTAGRAM_LOOP));
        }
        let here = at.translation;
        let near: Vec<(Entity, u32)> = creatures
            .iter()
            .filter(|(_, there, way, mind, health, size)| {
                let reach = opensacred_rules::arts::PENTAGRAM_REACH
                    + size.map_or(arrows::size(0), |size| size.0);
                way.creature
                    && way.level == pentagram.level
                    && mind.hostile()
                    && health.current > 0
                    && (there.translation - here).xz().length() < reach
            })
            .map(|(target, _, _, _, health, _)| (target, health.level))
            .collect();
        if near.is_empty() {
            continue;
        }
        debug!(
            "spells: the pentagram {entity} bursts on {} creatures",
            near.len()
        );
        sounds.write(crate::sfx::PlayAt {
            sound: crate::sfx::Of::Id(PENTAGRAM_HIT),
            point: here,
            rate: (0.5, crate::sfx::Roll::None),
            factor: 1.0,
        });
        for (target, level) in near {
            // One at or below its value 1 dies suddenly at its caster's hands, of no strike
            // (the event 9, `0x5AC80A`; `fight::SuddenDeath`, #4044); another takes the event
            // 5, its strike, at the trap's factor.
            if level <= pentagram.slays {
                deaths.write(fight::SuddenDeath {
                    killer: Some(pentagram.caster),
                    target,
                });
                continue;
            }
            hits.write(fight::Hit {
                attacker: pentagram.caster,
                target,
                share: pentagram.factor,
                ranged: false,
                art: None,
                fixed: Some(pentagram.damages),
                sure: true,
                poison: false,
                ward: false,
                hurled: false,
                object: true,
                mount: false,
                marks: false,
            });
        }
        commands.entity(entity).despawn();
    }
}

/// Once a second gives each hostile creature within 160 and its size of each confusion, no boss
/// and without the effect 13 or 14, by a coin the effect 14, which turns its sides over, or 13,
/// under which it leaves the hero alone, for `3·min(1, 5·L/M)` s, stopping it (`0x5AD8D0`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn confusions(
    mut commands: Commands,
    time: Res<Time>,
    mut dice: ResMut<Dice>,
    mut clouds: Query<(Entity, &mut Confusion, &Transform)>,
    creatures: Query<
        (
            Entity,
            &Transform,
            &InTheWay,
            &ai::Mind,
            &Health,
            Option<&fight::Ranked>,
            Option<&Effects>,
            Option<&arrows::Size>,
        ),
        (Without<Body>, Without<Dies>, Without<Confusion>),
    >,
) {
    let dt = time.delta_secs();
    for (entity, mut cloud, at) in &mut clouds {
        cloud.left -= dt;
        cloud.cooldown -= dt;
        if cloud.left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        if cloud.cooldown > 0.0 {
            continue;
        }
        cloud.cooldown = BEAT;
        let here = at.translation;
        for (target, there, way, mind, health, rank, effects, size) in &creatures {
            let reach = opensacred_rules::arts::CONFUSION_REACH
                + size.map_or(arrows::size(0), |size| size.0);
            // No boss nor champion (`+0x2B8` bit `0x40`, #2826).
            let boss = proof(rank);
            let confused = effects.is_some_and(|effects| {
                effects.holds(opensacred_rules::arts::DOMINATED)
                    || effects.holds(opensacred_rules::spells::CONVERTED)
            });
            if !way.creature
                || way.level != cloud.level
                || !mind.hostile()
                || health.current == 0
                || boss
                || confused
                || (there.translation - here).xz().length() >= reach
            {
                continue;
            }
            let id = if dice.0.below(2) == 0 {
                opensacred_rules::spells::CONVERTED
            } else {
                opensacred_rules::arts::DOMINATED
            };
            let seconds =
                opensacred_rules::arts::confusion_seconds(cloud.spell_level, health.level);
            let effect = Effect {
                whole: i32::try_from(cloud.caster_level).unwrap_or(1),
                ..Effect::new(id, 0.0)
            };
            debug!("spells: the confusion gives {target} the effect {id} for {seconds} s");
            let mut confused = commands.entity(target);
            confused.remove::<(crate::npcs::Walk, crate::npcs::Strikes)>();
            confused
                .entry::<Effects>()
                .or_default()
                .and_modify(move |mut effects| effects.add(effect, seconds));
        }
    }
}

/// Counts each fog's zone down, and gives each hostile creature on its level that stands in it,
/// of no boss and a level up to `5·L + 3`, the effect 13 for 1 s, again while it stays, under
/// which it leaves the hero alone (the zone's kind 4, `0x59F960`, `0x5941A0`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn fogs(
    mut commands: Commands,
    time: Res<Time>,
    mut zones: Query<(Entity, &mut Fog)>,
    creatures: Query<
        (
            Entity,
            &Transform,
            &InTheWay,
            &ai::Mind,
            &Health,
            Option<&fight::Ranked>,
            Option<&Effects>,
        ),
        (Without<Body>, Without<Dies>),
    >,
) {
    let dt = time.delta_secs();
    for (entity, mut zone) in &mut zones {
        zone.left -= dt;
        if zone.left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        for (creature, at, way, mind, health, rank, effects) in &creatures {
            let cell = crate::paths::cell_of(at.translation.x, at.translation.z);
            let inside = spells::in_zone(cell, zone.cell);
            // Given again before it goes, so that no tick sees it gone while the creature stays.
            let held = effects.is_some_and(|effects| {
                effects.timed().iter().any(|timed| {
                    timed.effect.id == opensacred_rules::arts::DOMINATED && timed.left > 0.5
                })
            });
            let boss = proof(rank);
            if !inside
                || held
                || way.level != zone.level
                || !mind.hostile()
                || !opensacred_rules::arts::fog_takes(zone.spell_level, health.level, boss)
            {
                continue;
            }
            let effect = Effect::new(opensacred_rules::arts::DOMINATED, 0.0);
            commands
                .entity(creature)
                .entry::<Effects>()
                .or_default()
                .and_modify(move |mut effects| effects.add(effect, 1.0));
        }
    }
}

/// The death's kiss's skull 905 (`FX_FLYINGSKULL`, `0x7A6370`): its caster, the creature it homes
/// on, its direction, its curse's value and its bleeding's, its time left, and its level.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Skull {
    #[serde(with = "crate::names::required")]
    caster: Entity,
    #[serde(with = "crate::names::optional")]
    target: Option<Entity>,
    direction: Vec3,
    curse: f32,
    bleeds: f32,
    left: f32,
    level: Level,
}

impl bevy::ecs::entity::MapEntities for Skull {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.caster = mapper.get_mapped(self.caster);
        self.target = self.target.map(|target| mapper.get_mapped(target));
    }
}

/// A skull in flight as a save keeps it (#3769): its flight, its caster and its target by their
/// names, and where it is; a load sends it on again there, its look and its loop anew.
#[derive(
    Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, bevy::ecs::entity::MapEntities,
)]
pub struct SavedSkull {
    #[entities]
    skull: Skull,
    at: Vec3,
    /// Its look as it was (#3779).
    look: Option<crate::flying_skulls::SavedLook>,
}

/// The skulls in flight in `world` as a save keeps them (#3769).
pub(crate) fn saved_skulls(world: &mut World) -> Vec<SavedSkull> {
    let mut skulls = world.query::<(Entity, &Skull, &Transform)>();
    skulls
        .iter(world)
        .map(|(entity, skull, at)| SavedSkull {
            skull: skull.clone(),
            at: at.translation,
            look: crate::flying_skulls::saved_look(world, entity),
        })
        .collect()
}

/// Sends a loaded save's skulls on again (#3769); one whose target the load finds not seeks
/// another.
pub(crate) fn skulls_again(world: &mut World, skulls: Vec<SavedSkull>) {
    for saved in skulls {
        let skull = Skull {
            target: crate::names::found(saved.skull.target),
            ..saved.skull
        };
        let mut made = world.spawn((
            skull,
            Transform::from_translation(saved.at),
            Visibility::Inherited,
            crate::hums::Hum(SOULS_LOOP),
            DespawnOnExit(AppState::InGame),
        ));
        if let Some(look) = saved.look {
            made.insert(crate::fx::Resumes(look));
        }
    }
}

impl Skull {
    /// Its heading, a unit vector of the world; its look turns to it (`flying_skulls`).
    pub(crate) fn heading(&self) -> Vec3 {
        self.direction
    }

    /// Its seconds left.
    pub(crate) fn seconds(&self) -> f32 {
        self.left
    }
}

/// Sends the death's kiss's skull of `caster` at `target` from `from`, her neck, with its curse's
/// value and its bleeding's, for `life` seconds on `level` (`0x51042C`, the FX event `0x75`): it
/// leaves her going straight up.
pub fn kiss(
    commands: &mut Commands,
    (caster, target): (Entity, Entity),
    from: Vec3,
    (curse, bleeds): (f32, f32),
    life: f32,
    level: Level,
) {
    commands.spawn((
        Skull {
            caster,
            target: (target != caster).then_some(target),
            direction: Vec3::Y,
            curse,
            bleeds,
            left: life,
            level,
        },
        Transform::from_translation(from),
        Visibility::Inherited,
        crate::hums::Hum(SOULS_LOOP),
        DespawnOnExit(AppState::InGame),
    ));
}

/// Flies each skull at 150 a second, turning toward its aim by at most 3 radians a second, its
/// speed and its turn the effects' frame's as a soul's ([`homing`], #4222): its target's neck,
/// else the nearest hostile creature's within about 316, else its caster's within 50 at random
/// along each of the frame's axes on the ground, rolled anew at each run (`0x5A6680` with the flag
/// `0x10000`, `0x5A7DBF`); each hostile creature it touches (20 and its
/// size) that holds no effect keyed by 1033 takes the effects 2 and 1 of its curse and 23 of its
/// bleeding for 5 s keyed by 1033, and the skull turns to the nearest other one so uncursed within
/// 1,000, ending without one (`0x5ABD80` at `0x5AF091`); past its life or at a cell that may not
/// be walked on it ends.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn skulls(
    (mut commands, time, mut dice, heights): (
        Commands,
        Res<Time>,
        ResMut<Dice>,
        Res<crate::terrain::Heights>,
    ),
    mut skulls: Query<(Entity, &mut Skull, &mut Transform)>,
    casters: Query<&Transform, (With<Body>, Without<Skull>)>,
    (children, bones, worn): (
        Query<&Children>,
        Query<(&Name, &GlobalTransform)>,
        crate::making::Worn,
    ),
    creatures: Query<
        (
            Entity,
            &Transform,
            &InTheWay,
            &ai::Mind,
            &Health,
            Option<&Effects>,
            Option<&arrows::Size>,
        ),
        (Without<Body>, Without<Dies>, Without<Skull>),
    >,
) {
    let dt = time.delta_secs();
    let cursed =
        |effects: Option<&Effects>| effects.is_some_and(|effects| effects.holds_any(&[1033]));
    // The creatures cursed in this frame, whose effects the commands have not given yet.
    let mut given: Vec<Entity> = Vec::new();
    for (entity, mut skull, mut transform) in &mut skulls {
        skull.left -= dt;
        let here = transform.translation;
        let level = skull.level;
        let foe = |target: Entity| {
            creatures
                .get(target)
                .ok()
                .filter(|(_, _, way, mind, health, ..)| {
                    way.level == level && mind.hostile() && health.current > 0
                })
        };
        let nearest = |within: f32, uncursed: bool, given: &[Entity]| {
            creatures
                .iter()
                .filter(|(target, at, way, mind, health, effects, _)| {
                    way.level == level
                        && mind.hostile()
                        && health.current > 0
                        && (!uncursed || (!cursed(*effects) && !given.contains(target)))
                        && (at.translation - here).length() < within
                })
                .min_by(|a, b| {
                    let d = |at: &Transform| (at.translation - here).length();
                    d(a.1).total_cmp(&d(b.1))
                })
                .map(|(target, ..)| target)
        };
        if skull.target.and_then(foe).is_none() {
            skull.target = nearest(opensacred_rules::arts::SKULL_LOOKS, false, &given);
        }
        // Its aim: its target's neck, else about its caster's, ±50 along each of the frame's axes
        // on the ground.
        let target = skull.target.and_then(foe).map(|(target, ..)| target);
        let whom = target.unwrap_or(skull.caster);
        let Some(mut aim) = crate::making::bone(whom, &SOUL_AIM, &children, (&bones, &worn))
            .or_else(|| match target {
                Some(_) => creatures.get(whom).ok().map(|(_, at, ..)| at.translation),
                None => casters.get(whom).ok().map(|at| at.translation),
            })
        else {
            commands.entity(entity).despawn();
            continue;
        };
        if target.is_none() {
            let mut jitter = || fight_seconds(dice.0.below(0x8000)) / 32_767.0 * 100.0 - 50.0;
            let (x, y) = (jitter(), jitter());
            aim += crate::iso::flight([x, y]);
        }
        let (turned, step) = homing(
            skull.direction,
            aim - here,
            |angle| angle.min(opensacred_rules::arts::SKULL_TURNS * dt),
            opensacred_rules::arts::SKULL_SPEED * dt,
        );
        skull.direction = turned;
        let next = here + step;
        transform.translation = next;
        let cell = crate::paths::cell_of(next.x, next.z);
        if skull.left <= 0.0 || !heights.walkable_on(cell, level) {
            commands.entity(entity).despawn();
            continue;
        }
        let touched: Vec<(Entity, f32)> = creatures
            .iter()
            .filter(|(target, at, way, mind, health, effects, size)| {
                let reach = opensacred_rules::arts::SKULL_REACH
                    + size.map_or(arrows::size(0), |size| size.0);
                way.level == level
                    && mind.hostile()
                    && health.current > 0
                    && !cursed(*effects)
                    && !given.contains(target)
                    && (at.translation - next).xz().length() < reach
            })
            .map(|(target, .., size)| (target, size.map_or(arrows::size(0), |size| size.0)))
            .collect();
        if touched.is_empty() {
            continue;
        }
        let effect = |id, value| Effect {
            art: 1033,
            level: 1,
            ..Effect::new(id, value)
        };
        let curse = [
            (
                effect(opensacred_rules::fight::effects::DEFENCE, skull.curse),
                opensacred_rules::arts::CURSE_SECONDS,
            ),
            (
                effect(opensacred_rules::fight::effects::ATTACK, skull.curse),
                opensacred_rules::arts::CURSE_SECONDS,
            ),
            (
                effect(opensacred_rules::arts::BLEEDS, skull.bleeds),
                opensacred_rules::arts::CURSE_SECONDS,
            ),
        ];
        for (target, size) in touched {
            debug!("spells: the skull {entity} curses {target}");
            give(&mut commands, target, curse.to_vec());
            // Its object 862 (`FX_VAMP_SM_HIT`) at the target, looping `VAMP_BLUTKUSS` while it
            // lives (`bite_sights`, #2028, #3062).
            crate::bite_sights::curse(&mut commands, target, size);
            given.push(target);
        }
        // On to the nearest uncursed hostile creature within 1,000, else it ends.
        skull.target = nearest(opensacred_rules::arts::SKULL_NEXT, true, &given);
        if skull.target.is_none() {
            commands.entity(entity).despawn();
        }
    }
}

/// A zone of the ring of frost (the kind 3, `0xAD2530`): its cell, its level, the ring's level
/// in play, and its time left.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct Frosting {
    cell: (i32, i32),
    level: Level,
    spell: u32,
    left: f32,
}

/// A creature that a banishing circle about `from` sends away (`0x539F60`).
#[derive(Component, Clone, Copy, Debug)]
struct Banished {
    from: Vec3,
}

/// Whether world point `at` stands in `zone`: within 4 cells of its cell along each axis
/// (`opensacred_rules::spells::in_zone`).
fn inside(zone: &Banishing, at: Vec3) -> bool {
    spells::in_zone(crate::paths::cell_of(at.x, at.z), zone.cell)
}

/// A meteor of the Mage's hail: its caster, where it lands, its damages, its level, and how long
/// until it lands.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
// Named apart from the particles' meteor (`opensacred_rules::particles::Meteor`), which the saves'
// layouts trace by name (#4097); RON writes no names.
#[serde(rename = "SpellMeteor")]
struct Meteor {
    #[serde(with = "crate::names::required")]
    caster: Entity,
    at: Vec3,
    damages: [f32; 4],
    level: Level,
    lands: f32,
}

/// A chain lightning, the Mage's or a creature's: its caster, the one it struck last (its caster
/// before its first strike), the target of its first strike until it is made, the strikes left,
/// its damages, its level, and how long until it leaps on.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "ChainLightning")]
struct Chain {
    #[serde(with = "crate::names::required")]
    caster: Entity,
    #[serde(with = "crate::names::required")]
    last: Entity,
    #[serde(with = "crate::names::optional")]
    first: Option<Entity>,
    left: u32,
    damages: [f32; 4],
    level: Level,
    leaps: f32,
}

/// A flame of the Mage's fire spiral: its caster, its centre, its index, its angle and growth,
/// its damages, its level, its time left and its cooldown.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "SpiralFlame")]
struct Flame {
    #[serde(with = "crate::names::required")]
    caster: Entity,
    centre: Vec3,
    index: u8,
    angle: f32,
    grows: f32,
    damages: [f32; 4],
    level: Level,
    left: f32,
    cooldown: f32,
}

/// A spell's object as a save keeps it (#3770, the epic #3753), as the original's save keeps
/// its FX object (docs/re/saves.md, "What a load gives back of the doings"): its state with its
/// references by their names, its place where it has one, whether it is hidden yet, and its
/// loop; a load makes it again there once the creatures are back, and leaves out one whose
/// caster it finds not. Its look is its looks' to give back (#3774–#3779).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedSpellObject {
    object: SpellObject,
    at: Option<Vec3>,
    hidden: bool,
    hum: Option<u32>,
    /// Its look, which a load gives it again (#3775).
    look: Option<SpellLook>,
}

/// The look of a spell's object as a save keeps it with the object (#3775): each module's own.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SpellLook {
    HolyLight(crate::holy_lights::SavedLook),
    LightBlades(crate::light_blades::SavedLook),
    MagicLight(crate::magic_lights::SavedLook),
    Choir(crate::choirs::SavedLook),
    Iceberg(crate::icebergs::SavedLook),
    /// The Wood Elf's, the Dark Elf's and the Vampiress's objects' looks (#3776), and the Dwarf's
    /// mines' and the Daemon's tentacles'.
    KillerPlant(opensacred_rules::particles::KillerPlant),
    Tentacle(opensacred_rules::particles::Tentacle),
    TentacleAura(opensacred_rules::particles::TentacleAura),
    Mine(opensacred_rules::particles::DwarfMine),
    MineSign(opensacred_rules::particles::MineSign),
    LostSoul(crate::lost_souls::SavedLook),
    /// The Daemon's objects' and the fire skins' looks (#3777).
    DemonFire(opensacred_rules::particles::DemonFire),
    HellDisk(opensacred_rules::particles::HellDisk, Vec3, Option<Vec3>),
    HellScream(crate::hell_screams::SavedLook),
    Purgatory(crate::purgatories::SavedLook),
    FireSkin(crate::fire_skins::SavedLook),
    /// The Dark Elf's traps' balls' and landings' looks (#3779).
    TrapBall(crate::trap_balls::SavedLook),
    Landing(crate::trap_landings::SavedLook),
}

impl bevy::ecs::entity::MapEntities for SpellLook {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        match self {
            Self::HolyLight(look) => look.map_entities(mapper),
            Self::LightBlades(look) => look.map_entities(mapper),
            Self::MagicLight(look) => look.map_entities(mapper),
            Self::Choir(look) => look.map_entities(mapper),
            Self::Iceberg(look) => look.map_entities(mapper),
            Self::KillerPlant(_)
            | Self::Tentacle(_)
            | Self::TentacleAura(_)
            | Self::Mine(_)
            | Self::MineSign(_)
            | Self::LostSoul(_)
            | Self::DemonFire(_)
            | Self::HellDisk(..)
            | Self::HellScream(_)
            | Self::Purgatory(_)
            | Self::TrapBall(_)
            | Self::Landing(_) => {}
            Self::FireSkin(look) => look.map_entities(mapper),
        }
    }
}

/// The look of the spell's object `object` as a save keeps it, if it has one.
fn look_of(world: &World, object: Entity) -> Option<SpellLook> {
    crate::holy_lights::saved_look(world, object)
        .map(SpellLook::HolyLight)
        .or_else(|| crate::light_blades::saved_look(world, object).map(SpellLook::LightBlades))
        .or_else(|| crate::magic_lights::saved_look(world, object).map(SpellLook::MagicLight))
        .or_else(|| crate::choirs::saved_look(world, object).map(SpellLook::Choir))
        .or_else(|| crate::icebergs::saved_look(world, object).map(SpellLook::Iceberg))
        .or_else(|| crate::killer_plants::saved_look(world, object).map(SpellLook::KillerPlant))
        .or_else(|| crate::tentacles::saved_tentacle(world, object).map(SpellLook::Tentacle))
        .or_else(|| crate::tentacles::saved_aura(world, object).map(SpellLook::TentacleAura))
        .or_else(|| crate::mines::saved_mine(world, object).map(SpellLook::Mine))
        .or_else(|| crate::mines::saved_sign(world, object).map(SpellLook::MineSign))
        .or_else(|| crate::lost_souls::saved_look(world, object).map(SpellLook::LostSoul))
        .or_else(|| crate::demon_fires::saved_look(world, object).map(SpellLook::DemonFire))
        .or_else(|| {
            crate::hell_disks::saved_look(world, object)
                .map(|(look, place, before)| SpellLook::HellDisk(look, place, before))
        })
        .or_else(|| crate::hell_screams::saved_look(world, object).map(SpellLook::HellScream))
        .or_else(|| crate::purgatories::saved_look(world, object).map(SpellLook::Purgatory))
        .or_else(|| crate::fire_skins::saved_look(world, object).map(SpellLook::FireSkin))
        .or_else(|| crate::trap_balls::saved_look(world, object).map(SpellLook::TrapBall))
        .or_else(|| crate::trap_landings::saved_look(world, object).map(SpellLook::Landing))
}

/// Gives the loaded object `object` its look as the save kept it.
fn look_again(object: &mut EntityWorldMut<'_>, look: SpellLook) {
    match look {
        SpellLook::HolyLight(look) => crate::holy_lights::look_again(object, look),
        SpellLook::LightBlades(look) => crate::light_blades::look_again(object, look),
        SpellLook::MagicLight(look) => crate::magic_lights::look_again(object, look),
        SpellLook::Choir(look) => crate::choirs::look_again(object, look),
        SpellLook::Iceberg(look) => crate::icebergs::look_again(object, look),
        SpellLook::KillerPlant(look) => crate::killer_plants::look_again(object, look),
        SpellLook::LostSoul(look) => crate::lost_souls::look_again(object, look),
        SpellLook::Tentacle(look) => {
            object.insert(crate::fx::Resumes(look));
        }
        SpellLook::TentacleAura(look) => {
            object.insert(crate::fx::Resumes(look));
        }
        SpellLook::Mine(look) => {
            object.insert(crate::fx::Resumes(look));
        }
        SpellLook::MineSign(look) => {
            object.insert(crate::fx::Resumes(look));
        }
        SpellLook::DemonFire(look) => {
            object.insert(crate::fx::Resumes(look));
        }
        SpellLook::HellDisk(look, place, before) => {
            object.insert(crate::fx::Resumes((look, place, before)));
        }
        SpellLook::HellScream(look) => crate::hell_screams::look_again(object, look),
        SpellLook::Purgatory(look) => crate::purgatories::look_again(object, look),
        SpellLook::FireSkin(look) => crate::fire_skins::look_again(object, look),
        SpellLook::TrapBall(look) => {
            object.insert(crate::fx::Resumes(look));
        }
        SpellLook::Landing(look) => crate::trap_landings::look_again(object, look),
    }
}

/// The spells' objects that a save keeps ([`SavedSpellObject`]).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
enum SpellObject {
    /// An aura, its classes by its key where its area gives them, with its trap's factor, its
    /// gust's disarming, its thorn and its tentacle.
    Aura {
        aura: Aura,
        area: bool,
        trap_factor: Option<f32>,
        disarms: Option<u32>,
        thorn: Option<Thorn>,
        tentacle: Option<Tentacle>,
    },
    /// A disk, and whether it is the Daemon's hell disk.
    Disk {
        disk: Disk,
        hell_disk: bool,
    },
    Frosting(Frosting),
    Meteor(Meteor),
    Chain(Chain),
    Flame(Flame),
    /// The banishing circle's zone, the Dark Elf's trap's ball in flight and the traps that it
    /// lays: the pentagram, the confusion and the fog (#3771).
    Banishing(Banishing),
    Ball(Ball),
    Pentagram(Pentagram),
    Confusion(Confusion),
    Fog(Fog),
    /// The Daemon's tentacles' aura and his demon fire with its fading, and the Dwarf's sign of
    /// his mines and the mines it laid (#3772).
    TentacleAura(TentacleAura),
    DemonFire {
        fire: DemonFire,
        fades: Option<f32>,
    },
    MineSign(MineSign),
    Mine(Mine),
}

impl bevy::ecs::entity::MapEntities for SavedSpellObject {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        if let Some(look) = &mut self.look {
            look.map_entities(mapper);
        }
        let mut map = |entity: &mut Entity| *entity = mapper.get_mapped(*entity);
        match &mut self.object {
            SpellObject::Aura { aura, .. } => {
                map(&mut aura.caster);
                aura.follows.iter_mut().for_each(&mut map);
            }
            SpellObject::Disk { disk, .. } => {
                map(&mut disk.caster);
                disk.target.iter_mut().for_each(&mut map);
                disk.last.iter_mut().for_each(&mut map);
            }
            SpellObject::Frosting(_) => {}
            SpellObject::Meteor(meteor) => map(&mut meteor.caster),
            SpellObject::Chain(chain) => {
                map(&mut chain.caster);
                map(&mut chain.last);
                chain.first.iter_mut().for_each(&mut map);
            }
            SpellObject::Flame(flame) => map(&mut flame.caster),
            SpellObject::Ball(ball) => map(&mut ball.caster),
            SpellObject::Pentagram(pentagram) => map(&mut pentagram.caster),
            SpellObject::TentacleAura(aura) => map(&mut aura.bearer),
            SpellObject::MineSign(sign) => map(&mut sign.caster),
            SpellObject::Mine(mine) => map(&mut mine.caster),
            SpellObject::Banishing(_)
            | SpellObject::Confusion(_)
            | SpellObject::Fog(_)
            | SpellObject::DemonFire { .. } => {}
        }
    }
}

impl SpellObject {
    /// Its caster, whom the load must find; none for a zone, which has none.
    fn caster(&self) -> Option<Entity> {
        match self {
            Self::Aura { aura, .. } => Some(aura.caster),
            Self::Disk { disk, .. } => Some(disk.caster),
            Self::Frosting(_) => None,
            Self::Meteor(meteor) => Some(meteor.caster),
            Self::Chain(chain) => Some(chain.caster),
            Self::Flame(flame) => Some(flame.caster),
            Self::Ball(ball) => Some(ball.caster),
            Self::Pentagram(pentagram) => Some(pentagram.caster),
            Self::TentacleAura(aura) => Some(aura.bearer),
            Self::MineSign(sign) => Some(sign.caster),
            Self::Mine(mine) => Some(mine.caster),
            Self::Banishing(_) | Self::Confusion(_) | Self::Fog(_) | Self::DemonFire { .. } => None,
        }
    }
}

/// The parts of a spell's object beside its state: its place, whether it is hidden, its loop.
type ObjectParts<'a> = (
    Option<&'a Transform>,
    Option<&'a Visibility>,
    Option<&'a crate::hums::Hum>,
);

/// A spell's object as a save keeps it, of its state `object` and its parts.
fn kept(object: SpellObject, (at, shown, hum): ObjectParts<'_>) -> SavedSpellObject {
    SavedSpellObject {
        object,
        at: at.map(|at| at.translation),
        hidden: shown.is_some_and(|shown| *shown == Visibility::Hidden),
        hum: hum.map(|hum| hum.0),
        look: None,
    }
}

/// The spells' objects in `world` as a save keeps them (#3770).
pub(crate) fn saved_objects(world: &mut World) -> Vec<SavedSpellObject> {
    let mut objects = Vec::new();
    let mut auras = world.query::<(
        Entity,
        &Aura,
        (
            Option<&TrapFactor>,
            Option<&Disarms>,
            Option<&Thorn>,
            Option<&Tentacle>,
        ),
        (
            Option<&Transform>,
            Option<&Visibility>,
            Option<&crate::hums::Hum>,
        ),
    )>();
    objects.extend(auras.iter(world).map(
        |(entity, aura, (factor, disarms, thorn, tentacle), parts)| {
            let mut saved = kept(
                SpellObject::Aura {
                    aura: aura.clone(),
                    area: !aura.classes.is_empty(),
                    trap_factor: factor.map(|factor| factor.0),
                    disarms: disarms.map(|disarms| disarms.0),
                    thorn: thorn.copied(),
                    tentacle: tentacle.copied(),
                },
                parts,
            );
            saved.look = look_of(world, entity);
            saved
        },
    ));
    macro_rules! each {
        ($kind:ident) => {
            let mut found = world.query::<(
                Entity,
                &$kind,
                (
                    Option<&Transform>,
                    Option<&Visibility>,
                    Option<&crate::hums::Hum>,
                ),
            )>();
            objects.extend(found.iter(world).map(|(entity, object, parts)| {
                let mut saved = kept(SpellObject::$kind(object.clone()), parts);
                saved.look = look_of(world, entity);
                saved
            }));
        };
    }
    let mut disks = world.query::<(
        Entity,
        &Disk,
        Has<HellDisk>,
        (
            Option<&Transform>,
            Option<&Visibility>,
            Option<&crate::hums::Hum>,
        ),
    )>();
    objects.extend(disks.iter(world).map(|(entity, disk, hell_disk, parts)| {
        let mut saved = kept(
            SpellObject::Disk {
                disk: disk.clone(),
                hell_disk,
            },
            parts,
        );
        saved.look = look_of(world, entity);
        saved
    }));
    let mut fires = world.query::<(
        &DemonFire,
        Option<&Fades>,
        (
            Option<&Transform>,
            Option<&Visibility>,
            Option<&crate::hums::Hum>,
        ),
    )>();
    objects.extend(fires.iter(world).map(|(fire, fades, parts)| {
        kept(
            SpellObject::DemonFire {
                fire: *fire,
                fades: fades.map(|fades| fades.0),
            },
            parts,
        )
    }));
    each!(Frosting);
    each!(Meteor);
    each!(Chain);
    each!(Flame);
    each!(Banishing);
    each!(Ball);
    each!(Pentagram);
    each!(Confusion);
    each!(Fog);
    each!(TentacleAura);
    each!(MineSign);
    each!(Mine);
    objects
}

/// Makes a loaded save's spells' objects again (#3770), each going on as it went.
pub(crate) fn objects_again(world: &mut World, objects: Vec<SavedSpellObject>) {
    for saved in objects {
        if saved
            .object
            .caster()
            .is_some_and(|caster| crate::names::found(Some(caster)).is_none())
        {
            continue;
        }
        let mut made = world.spawn(DespawnOnExit(AppState::InGame));
        if let Some(at) = saved.at {
            made.insert((
                Transform::from_translation(at),
                if saved.hidden {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                },
            ));
        }
        if let Some(sound) = saved.hum {
            made.insert(crate::hums::Hum(sound));
        }
        if let Some(look) = saved.look {
            look_again(&mut made, look);
        }
        match saved.object {
            SpellObject::Aura {
                mut aura,
                area,
                trap_factor,
                disarms,
                thorn,
                tentacle,
            } => {
                if area {
                    aura.classes = spells::area(aura.key).map_or(&[], |area| area.classes);
                }
                made.insert(aura);
                if let Some(factor) = trap_factor {
                    made.insert(TrapFactor(factor));
                }
                if let Some(level) = disarms {
                    made.insert(Disarms(level));
                }
                if let Some(thorn) = thorn {
                    made.insert(thorn);
                }
                if let Some(tentacle) = tentacle {
                    made.insert(tentacle);
                }
            }
            SpellObject::Disk { disk, hell_disk } => {
                made.insert(disk);
                if hell_disk {
                    made.insert(HellDisk);
                }
            }
            SpellObject::Frosting(frosting) => {
                made.insert(frosting);
            }
            SpellObject::Meteor(meteor) => {
                made.insert(meteor);
            }
            SpellObject::Chain(chain) => {
                made.insert(chain);
            }
            SpellObject::Flame(flame) => {
                made.insert(flame);
            }
            SpellObject::Banishing(zone) => {
                made.insert(zone);
            }
            SpellObject::Ball(ball) => {
                // Its look's variant, as it was thrown (`throw_trap`).
                made.insert((crate::trap_balls::Thrown(ball.art), ball));
            }
            SpellObject::Pentagram(pentagram) => {
                made.insert(pentagram);
            }
            SpellObject::Confusion(confusion) => {
                made.insert(confusion);
            }
            SpellObject::Fog(fog) => {
                made.insert(fog);
            }
            SpellObject::TentacleAura(aura) => {
                made.insert(aura);
            }
            SpellObject::DemonFire { fire, fades } => {
                made.insert(fire);
                if let Some(left) = fades {
                    made.insert(Fades(left));
                }
            }
            SpellObject::MineSign(sign) => {
                made.insert(sign);
            }
            SpellObject::Mine(mine) => {
                made.insert(mine);
            }
        }
    }
}

/// The hero in its water form, which no creature takes for its target (`0x54A6D0`; docs/re/
/// arts.md, "The Mage's other spells"): the seconds until it starts, 1.6 over the cast's rate
/// after the act (its system's action 6), and how long it lasts then.
#[derive(Component, Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Unseen {
    pub after: f32,
    pub left: f32,
}

impl bevy::ecs::entity::MapEntities for Unseen {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, _: &mut E) {}
}

/// The hero's water form, which a save keeps (#3767).
impl crate::doings::Saves for Unseen {
    type Saved = Unseen;

    fn saved(&self, _: &crate::doings::Moment) -> Option<Self> {
        Some(*self)
    }

    fn again(saved: Self, _: &crate::doings::Moment) -> Option<Self> {
        Some(saved)
    }
}

impl Unseen {
    /// Whether it holds now.
    pub fn holds(self) -> bool {
        self.after <= 0.0
    }
}

/// The hero teleporting: where to, and how long until it is put there.
#[derive(Component, Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Teleporting {
    to: Vec3,
    left: f32,
}

impl bevy::ecs::entity::MapEntities for Teleporting {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, _: &mut E) {}
}

/// The hero teleporting, which a save keeps (#3767).
impl crate::doings::Saves for Teleporting {
    type Saved = Teleporting;

    fn saved(&self, _: &crate::doings::Moment) -> Option<Self> {
        Some(*self)
    }

    fn again(saved: Self, _: &crate::doings::Moment) -> Option<Self> {
        Some(saved)
    }
}

/// The dice of the spells' choices at random.
#[derive(Resource)]
pub(crate) struct Dice(pub(crate) crate::spawning::Rng);

/// A sight that goes after its time.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Fades(pub(crate) f32);

/// The demon fire's object (1015, `0x528566`): until when it strikes and how long it lives
/// (`opensacred_rules::spells::hellfire_times`); its look is `demon_fires`'.
#[derive(Component, Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
// Named apart from the particles' demon fire (`opensacred_rules::particles::DemonFire`), which the
// saves' layouts trace by name (#4097); RON writes no names.
#[serde(rename = "SpellDemonFire")]
pub(crate) struct DemonFire {
    pub(crate) times: (f32, f32),
}

/// The Dwarf's sign of his mines, going with him: its caster, the mines it still carries and
/// all it carried, its cooldown, the mines' damages and its level; its look is `mines`'.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
// Named apart from the particles' mine sign (`opensacred_rules::particles::MineSign`), which the
// saves' layouts trace by name (#4097); RON writes no names.
#[serde(rename = "SpellMineSign")]
pub(crate) struct MineSign {
    #[serde(with = "crate::names::required")]
    caster: Entity,
    left: u32,
    total: u32,
    cooldown: f32,
    damages: [f32; 4],
    level: Level,
}

impl MineSign {
    /// The share of its mines it still carries, the arc of its look (`0x7BA610`).
    pub(crate) fn share_left(&self) -> f32 {
        if self.total == 0 {
            return 0.0;
        }
        let share = f64::from(self.left) / f64::from(self.total);
        #[expect(clippy::cast_possible_truncation, reason = "a share of 0 to 1")]
        let share = share as f32;
        share
    }
}

/// A mine lying where the sign laid it: its caster, its damages, its level and its time left;
/// its look is `mines`'.
#[derive(Component, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Mine {
    #[serde(with = "crate::names::required")]
    caster: Entity,
    damages: [f32; 4],
    level: Level,
    left: f32,
}

/// The Daemon's hell disk (1005, `0x527BA9`); its look is `hell_disks`'.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct HellDisk;

/// Makes a hail of meteors, the hero's or a creature's (#1852): the record's count at the
/// spell's level `level`, each about `point` within its scatter, falling after a wait at random
/// (`0x524A83`), striking with `damages` on the level `on` what is hostile to its caster; each
/// looks as its system (`meteors`).
pub(crate) fn meteors(
    commands: &mut Commands,
    dice: &mut Dice,
    (record, level): (&opensacred_data::tables::Spell, u32),
    (caster, on): (Entity, Level),
    point: Vec3,
    damages: [f32; 4],
) {
    for _ in 0..spells::count(record, level) {
        let mut off = || {
            let span = u32::try_from(2 * spells::METEOR_SCATTER + 1).unwrap_or(1);
            let roll = i32::try_from(dice.0.below(span)).unwrap_or(0);
            f32::from(i16::try_from(spells::METEOR_SCATTER - roll).unwrap_or(0))
        };
        let (dx, dz) = (off(), off());
        let wait = fight_seconds(dice.0.below(spells::METEOR_WAIT + 1)) / 1000.0;
        crate::meteors::fall(commands, point + Vec3::new(dx, 0.0, dz), on, wait);
        commands.spawn((
            Meteor {
                caster,
                at: point + Vec3::new(dx, 0.0, dz),
                damages,
                level: on,
                lands: wait + spells::METEOR_FALLS,
            },
            Transform::from_translation(point + Vec3::new(dx, 500.0, dz)),
            Visibility::Hidden,
            DespawnOnExit(AppState::InGame),
        ));
    }
}

/// The scatter of the thorns about their centre along each axis: the first offset and how many
/// whole offsets from it, the Wood Elf's or a creature's cast of the spell (`0x5260CB`).
/// (`spells::THORNS_SCATTER` either way).
pub(crate) const THORNS_SCATTER: (f32, u32) = (-75.0, 2 * spells::THORNS_SCATTER + 1);

/// A thorn of the thorns' spell (848, `0x799640`): how long it stands after its rise, and whether
/// a hero's, green, or a creature's, blue; its plant grows from it (`killer_plants`).
#[derive(Component, Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Thorn {
    pub(crate) stands: f32,
    pub(crate) hero: bool,
}

/// Makes the thorns about `centre`, the Wood Elf's or a creature's (#1854): the record's count
/// at the spell's level, each within its scatter (`from` and `span` whole offsets from it along
/// each axis) where it may stand on the level `on`, else at the centre, at its standing height
/// there, a [`Thorn`], striking about itself what is hostile to its caster through its rise,
/// its seconds (the record's value 1 for a hero's, 3 for a creature's) and its sink, every fifth
/// sounding at its place (#2104).
pub(crate) fn thorns(
    commands: &mut Commands,
    (dice, heights): (&mut Dice, &crate::terrain::Heights),
    points: &mut MessageWriter<crate::sfx::PlayAt>,
    (record, level): (&opensacred_data::tables::Spell, u32),
    (caster, on, hero): (Entity, Level, bool),
    (centre, (from, span)): (Vec3, (f32, u32)),
    damages: [f32; 4],
) {
    let seconds = spells::thorn_seconds(record, level, hero);
    let stands = spells::thorn_stands(record, level, hero);
    for thorn in 0..spells::count(record, level) {
        let mut off = || from + f32::from(u16::try_from(dice.0.below(span)).unwrap_or(0));
        let mut place = centre + Vec3::new(off(), 0.0, off());
        if !heights.walkable_on(crate::paths::cell_of(place.x, place.z), on) {
            place = centre;
        }
        place.y = heights.standing(place.x, place.z, on).unwrap_or(place.y);
        if thorn % spells::THORNS_SOUNDED == 0 {
            points.write(crate::sfx::PlayAt {
                sound: crate::sfx::Of::Id(spells::THORNS_SOUND),
                point: place,
                rate: (0.5, crate::sfx::Roll::None),
                factor: 1.0,
            });
        }
        commands.spawn((
            Aura {
                caster,
                follows: None,
                reach: spells::THORNS_REACH,
                classes: &[],
                damages: Some(damages),
                gives: Vec::new(),
                key: spells::THORNS,
                level: on,
                left: seconds,
                cooldown: 0.0,
                strikes: Strikes::About,
            },
            Thorn { stands, hero },
            Transform::from_translation(place),
            Visibility::Inherited,
            DespawnOnExit(AppState::InGame),
        ));
    }
}

/// The Mage's objects' loops while they live: the purgatory's `MAGE_HELLFIRE_LOOP`
/// (`cParticleSystem_hellFire`, 820, `0x776860`) and the fire spiral's `MAGE_FIRECIRCLE_LOOP`,
/// which the first of its five flames alone starts (`cParticleSystem_fireCircle`, 790, `0x775DF0`,
/// the event's `+0x38` 0).
const HELLFIRE_LOOP: u32 = 2006;
const FIRE_CIRCLE_LOOP: u32 = 2019;
/// The healing's object's `MAGE_HEALING` as it starts, at its target (`cParticleSystem_healing`,
/// 784, `0x774330`), besides the cast's `SPELL_HEALING`.
const HEALING_SOUND: u32 = 2020;

/// Makes the purgatory's disk at `point`, the Mage's (`hero`) or a creature's (#1854): it flies
/// among what is hostile to its caster on the level `on` for the record's value 0 in seconds,
/// striking all it touches once a second, its loop at it ([`HELLFIRE_LOOP`]), its look its system's
/// on the ground under it (`purgatories`).
pub(crate) fn purgatory(
    commands: &mut Commands,
    hero: bool,
    (record, level): (&opensacred_data::tables::Spell, u32),
    (caster, on): (Entity, Level),
    point: Vec3,
    damages: [f32; 4],
) {
    commands.spawn((
        Disk {
            caster,
            target: None,
            last: None,
            damages,
            level: on,
            left: fight_seconds(spells::value(record, 0, level)),
            cooldown: 0.0,
            speed: spells::PURGATORY_SPEED,
            reach: spells::DISK_REACH,
            all: true,
            flight: Flight::Homes,
        },
        Transform::from_translation(point),
        Visibility::Inherited,
        crate::hums::Hum(HELLFIRE_LOOP),
        crate::purgatories::Look { hero, level: on },
        DespawnOnExit(AppState::InGame),
    ));
}

/// A creature's shield on its friend `bearer` (#1854), at the spell's level `level`: the stone
/// skin's effects once its shield's time runs at the caster's cast rate `rate`, or the fire skin
/// about the friend for the record's value 0 in seconds, striking what is hostile to the caster
/// (the hero), with the record's effects and its turning aside at once.
pub(crate) fn skin(
    commands: &mut Commands,
    (record, level): (&opensacred_data::tables::Spell, u32),
    (caster, bearer, on): (Entity, Entity, Level),
    rate: f32,
    damages: [f32; 4],
) {
    if record.id == STONE_SKIN {
        commands.entity(bearer).insert(Shielding {
            left: SHIELD_TIME / rate.max(f32::EPSILON),
            effects: spells::effects(record, level),
            skin: Some((
                crate::skins::Overlay::Glow,
                fight_seconds(spells::value(record, 0, level)),
            )),
        });
        crate::light_strikes::strike(commands, StrikeKind::StoneSkin, (bearer, bearer), rate);
        return;
    }
    let Some(area) = spells::area(FIRE_SKIN) else {
        return;
    };
    let mut made = commands.spawn((
        Aura {
            caster,
            follows: Some(bearer),
            reach: area.reach,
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
    let mut given = spells::turning(record, level);
    given.extend(spells::effects(record, level));
    give(commands, bearer, given);
}

/// The loops of the areas' objects while they live, by their spells: the holy light's
/// `SERA_HEILIGES_LICHT_LOOP` (804, `0x7816A0`), the blades of light's `SERA_KLINGENWALL_LOOP`
/// (814, `0x784C90`) and the gust's twister's `MAGE_WIRBELWIND_LOOP` (826, `0x788D90`); the light's
/// (817) and the fire skin's (821) objects play none.
fn area_loop(spell: u16) -> Option<u32> {
    match spell {
        spells::HOLY_LIGHT => Some(2031),
        spells::BLADES_OF_LIGHT => Some(2036),
        spells::GUST => Some(2017),
        _ => None,
    }
}

/// Makes the object of an area's spell (`spells::area`), the hero's or a creature's (#1855): it
/// strikes about itself at `centre`, or about the bearer it follows, for the record's value 0 in
/// seconds what is hostile to its caster, its loop at it ([`area_loop`]).
pub(crate) fn strikes_about(
    commands: &mut Commands,
    (record, level): (&opensacred_data::tables::Spell, u32),
    (caster, follows, on): (Entity, Option<Entity>, Level),
    centre: Vec3,
    damages: [f32; 4],
) {
    let Some(area) = spells::area(record.id) else {
        return;
    };
    let mut made = commands.spawn((
        Aura {
            caster,
            follows,
            reach: area.reach,
            classes: area.classes,
            damages: Some(damages),
            gives: Vec::new(),
            key: record.id,
            level: on,
            left: fight_seconds(spells::value(record, 0, level)),
            cooldown: 0.0,
            strikes: Strikes::About,
        },
        Transform::from_translation(centre),
        Visibility::Inherited,
        DespawnOnExit(AppState::InGame),
    ));
    if let Some(sound) = area_loop(record.id) {
        made.insert(crate::hums::Hum(sound));
    }
    // The holy light, the blades of light, the fire skin, the light and the gust look as their
    // systems (`holy_lights`, `light_blades`, `fire_skins`, `magic_lights`, `twisters`).
    if record.id == spells::HOLY_LIGHT {
        made.insert(crate::holy_lights::Look(fight_seconds(spells::value(
            record, 0, level,
        ))));
    } else if record.id == spells::BLADES_OF_LIGHT {
        made.insert(crate::light_blades::Look(caster));
    } else if record.id == FIRE_SKIN {
        made.insert(crate::fire_skins::Look::Skin {
            hero: true,
            bearer: follows,
        });
        if let Some(bearer) = follows {
            commands.entity(bearer).insert(crate::skins::Asked(
                crate::skins::Overlay::Lava,
                fight_seconds(spells::value(record, 0, level)),
            ));
        }
    } else if record.id == spells::LIGHT {
        // Its light at night its second value (`0x7850D0`, the caster's factor 1.0 a hero's).
        made.insert(crate::magic_lights::Look {
            light: fight_seconds(spells::value(record, 1, level)),
            bearer: follows,
        });
    } else if record.id == spells::GUST {
        made.insert(Disarms(level));
        made.insert(crate::twisters::Look {
            bearer: follows,
            seconds: fight_seconds(spells::value(record, 0, level)),
        });
    }
}

/// The heroes on the level `on` that a creature's object strikes (#1854), alive: each with its
/// place on the ground.
fn heroes_on(
    heroes: &Query<(Entity, &GlobalTransform, &Body, &Health), Without<Dies>>,
    on: Level,
) -> Vec<(Entity, Vec2)> {
    heroes
        .iter()
        .filter(|(_, _, body, health)| body.level() == on && health.current > 0)
        .map(|(hero, at, ..)| (hero, at.translation().xz()))
        .collect()
}

/// Carries out each spell that acts.
#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments, its resources grouped; \
              the spells read best together"
)]
fn act(
    mut commands: Commands,
    mut acts: MessageReader<Acts>,
    (arts, rules, experience): (
        Option<Res<crate::arts::HeroArts>>,
        Res<crate::fight::Rules>,
        Res<fight::Experience>,
    ),
    casters: Query<(&Transform, &Body, Option<&Combat>)>,
    places: Query<&GlobalTransform>,
    mut targets: Query<(&mut Health, Option<&ai::Mind>, Option<&fight::Ranked>)>,
    (mut launches, mut sounds, mut points): (
        MessageWriter<crate::bolts::Launch>,
        MessageWriter<crate::sfx::Play>,
        MessageWriter<crate::sfx::PlayAt>,
    ),
    (mut hits, mut dice, heights, animals): (
        MessageWriter<fight::Hit>,
        ResMut<Dice>,
        Res<crate::terrain::Heights>,
        Query<(), With<Changeling>>,
    ),
    hearers: Query<
        (
            Entity,
            &GlobalTransform,
            &ai::Mind,
            Option<&Effects>,
            Option<&arrows::Size>,
        ),
        (Without<Body>, Without<Dies>),
    >,
) {
    let Some(arts) = arts else {
        acts.clear();
        return;
    };
    for act in acts.read() {
        let Some(record) = arts.tables.spells.iter().find(|s| s.id == act.spell) else {
            warn!("spells: no record {} of the first table", act.spell);
            continue;
        };
        let Ok((at, body, combat)) = casters.get(act.caster) else {
            continue;
        };
        let here = at.translation;
        let multipliers = combat.map_or([1.0; 4], |combat| combat.spells);
        let level = i32::try_from(act.level).unwrap_or(1);
        let mut given = Vec::new();
        if spells::lasts(act.spell) && act.spell != spells::SOULS {
            given.push(spells::lasting(record, act.level));
        }
        // The sound of the spell's object at its target, whose sight is `shields`' (below): a
        // loop for the spell's time (**hypothesis** for the object's life), or once.
        match object_sound(act.spell) {
            Some((sound, true)) => {
                let (_, seconds) = spells::lasting(record, act.level);
                commands.entity(act.target).with_child((
                    crate::hums::Hum(sound),
                    Fades(seconds),
                    Transform::default(),
                ));
            }
            Some((sound, false)) => {
                sounds.write(crate::sfx::Play {
                    sound: crate::sfx::Of::Id(sound),
                    at: Some(act.target),
                    rate: (0.5, crate::sfx::Roll::None),
                });
            }
            None => {}
        }
        // The shields' and the regenerations' sights about their bearer for the spell's time.
        let sight = match act.spell {
            HOLY_SHIELD => Some(crate::shields::Kind::Holy),
            SHIELD_WALL => Some(crate::shields::Kind::Wall),
            SPRING => Some(crate::shields::Kind::Regen(Regen::Mana)),
            REIKI => Some(crate::shields::Kind::Regen(Regen::Health)),
            _ => None,
        };
        if let Some(kind) = sight {
            let (_, seconds) = spells::lasting(record, act.level);
            crate::shields::show(&mut commands, kind, act.target, seconds);
        }
        match act.spell {
            FIREBALL => {
                // For its target's place, or the point where it is gone (`0x522480`).
                let toward = places
                    .get(act.target)
                    .ok()
                    .filter(|_| act.target != act.caster)
                    .map_or(act.point, GlobalTransform::translation);
                let direction = (toward - here)
                    .xz()
                    .try_normalize()
                    .unwrap_or_else(|| (at.rotation * Vec3::X).xz().normalize_or(Vec2::X));
                let damages = bolt_damages(record, level, multipliers);
                info!("spells: the fireball leaves for {toward} with {damages:?}");
                launches.write(crate::bolts::Launch {
                    shooter: act.caster,
                    direction,
                    course: crate::bolts::Course::fireball(act.level, true),
                    damages,
                    wait: 0.0,
                });
            }
            REIKI | SPRING => given.extend(spells::effects(record, act.level)),
            // The Daemon's: the call of death's, the force of hell's and the tentacles' effects
            // on him; the fear's five objects about him.
            spells::DOOM | spells::FORCE | spells::TENTACLES => {
                given.extend(spells::daemons(record, act.level));
                if act.spell == spells::FORCE {
                    let seconds = fight_seconds(spells::value(record, 0, act.level));
                    crate::hell_forces::show(&mut commands, act.target, seconds);
                }
                if act.spell == spells::TENTACLES {
                    commands.spawn((
                        TentacleAura {
                            bearer: act.caster,
                            seconds: fight_seconds(spells::value(record, 0, act.level)),
                        },
                        Transform::from_translation(here),
                        Visibility::Inherited,
                        DespawnOnExit(AppState::InGame),
                    ));
                }
            }
            spells::FEAR => {
                let fear = spells::fear(record, act.level);
                for k in 0..5u8 {
                    let angle = spells::FEAR_ANGLE + spells::FEAR_STEP * f32::from(k);
                    let at = here + Vec3::new(angle.cos(), 0.0, angle.sin()) * spells::FEAR_FROM;
                    commands.spawn((
                        Aura {
                            caster: act.caster,
                            follows: None,
                            reach: spells::FEAR_REACH,
                            classes: &[],
                            damages: None,
                            gives: fear.clone(),
                            key: act.spell,
                            level: body.level(),
                            left: spells::FEAR_LIFE,
                            cooldown: 0.0,
                            strikes: Strikes::About,
                        },
                        Transform::from_translation(at),
                        Visibility::Inherited,
                        // It looks as its system (`hell_screams`).
                        crate::hell_screams::Look {
                            seconds: spells::FEAR_LIFE,
                            level: body.level(),
                        },
                        DespawnOnExit(AppState::InGame),
                    ));
                }
            }
            // The Wood Elf's summoning at the order's point, which makes her creature of
            // `0x426F60`, her unicorn, of the level `v₀` for her follower (`0x523413`).
            spells::SUMMON => crate::followers::summon(
                &mut commands,
                act.caster,
                spells::summoned(arts.kind),
                spells::value(record, 0, act.level),
                act.point,
            ),
            // The Wood Elf's: the speed's effects from each of its two objects, the second's 28
            // refused (`0x526625`).
            spells::SPEED => {
                // Its two systems at the bearer's root for its seconds (846, `0x526625`).
                let seconds = fight_seconds(spells::value(record, 0, act.level));
                crate::speed_sights::show(&mut commands, act.target, seconds);
                let once = spells::effects(record, act.level);
                given.extend(once.iter().copied());
                given.extend(once.into_iter().filter(|(e, _)| e.id != 28));
            }
            spells::PLANT_HEAL => {
                // Its butterflies about the bearer (851, `0x526806`).
                crate::plant_healings::show(&mut commands, act.target);
                let lore = opensacred_rules::fight::magic_lore(&arts.skills, &rules);
                let health = spells::healing(record, act.level, lore);
                if let Ok((mut bearer, ..)) = targets.get_mut(act.target) {
                    bearer.current = bearer.current.saturating_add(health).min(bearer.most);
                    info!("spells: the plants heal {health}, to {}", bearer.current);
                }
                crate::effects::heal_cures(&mut commands, act.target);
            }
            spells::BUBBLE => {
                let toward = places
                    .get(act.target)
                    .ok()
                    .filter(|_| act.target != act.caster)
                    .map_or(act.point, GlobalTransform::translation);
                let direction = (toward - here)
                    .xz()
                    .try_normalize()
                    .unwrap_or_else(|| (at.rotation * Vec3::X).xz().normalize_or(Vec2::X));
                let mut course = crate::bolts::Course::passing(spells::BUBBLE_COURSE, 6);
                course.beat = spells::BUBBLE_BEAT;
                course.bursts = Some(spells::BURST);
                launches.write(crate::bolts::Launch {
                    shooter: act.caster,
                    direction,
                    course,
                    damages: bolt_damages(record, level, multipliers),
                    wait: 0.0,
                });
            }
            spells::THORNS => {
                // About the target's place, else the point.
                let centre = places
                    .get(act.target)
                    .ok()
                    .filter(|_| act.target != act.caster)
                    .map_or(act.point, GlobalTransform::translation);
                thorns(
                    &mut commands,
                    (&mut dice, &heights),
                    &mut points,
                    (record, act.level),
                    (act.caster, body.level(), true),
                    (centre, THORNS_SCATTER),
                    bolt_damages(record, level, multipliers),
                );
            }
            spells::SOULS => {
                // Its souls about her, homing, each striking the first it touches once a
                // second; her effect `0x22` for their value 1 (`0x5268E5`).
                let seconds = fight_seconds(spells::value(record, 1, act.level));
                let effect = Effect {
                    id: spells::LASTS,
                    whole: 0,
                    value: 0.0,
                    art: u32::from(act.spell),
                    level: 0,
                };
                given.push((effect, seconds));
                let damages = bolt_damages(record, level, multipliers);
                let n = spells::count(record, act.level);
                for i in 0..n {
                    let angle = std::f32::consts::TAU * fight_seconds(i) / fight_seconds(n)
                        + spells::SOULS_ANGLE;
                    // 50 off along the world's sin and cos, only where a creature may stand, on
                    // the ground there (`0x5268E5`, `0x636890`; #2056).
                    let place =
                        here + Vec3::new(angle.sin(), 0.0, angle.cos()) * spells::SOULS_FROM;
                    let cell = crate::paths::cell_of(place.x, place.z);
                    let Some(ground) = heights
                        .standing(place.x, place.z, body.level())
                        .filter(|_| heights.walkable_at(cell, body.level()))
                    else {
                        continue;
                    };
                    let place = place.with_y(ground);
                    commands.spawn((
                        Disk {
                            caster: act.caster,
                            target: None,
                            last: None,
                            damages,
                            level: body.level(),
                            left: seconds,
                            cooldown: 0.0,
                            speed: spells::SOULS_SPEED,
                            reach: spells::SOULS_REACH,
                            all: false,
                            flight: Flight::Soul {
                                heading: Vec3::Y,
                                turn: spells::SOULS_TURN,
                            },
                        },
                        Transform::from_translation(place),
                        Visibility::Inherited,
                        crate::hums::Hum(SOULS_LOOP),
                        // It looks as its system (`lost_souls`).
                        crate::lost_souls::Look(seconds),
                        DespawnOnExit(AppState::InGame),
                    ));
                    // Its mark on the ground where it starts (779, `0x526B49`).
                    crate::marks::lay(
                        &mut commands,
                        (place, body.level()),
                        opensacred_rules::particles::SOUL_MARK,
                    );
                }
            }
            spells::TELEPORT => {
                // Along the line to the point, the last point where he may stand, some 3.35 s
                // over the cast's rate later (`0x522742`).
                let level = body.level();
                let passes = |[x, z]: [f32; 2]| {
                    let cell = crate::paths::cell_of(x, z);
                    heights.walkable_on(cell, level)
                };
                let stands = |[x, z]: [f32; 2]| heights.standing(x, z, level).is_some();
                let [x, z] = spells::teleport(
                    [here.x, here.z],
                    [act.point.x, act.point.z],
                    spells::value(record, 0, act.level),
                    passes,
                    stands,
                );
                let rate = combat.map_or(opensacred_rules::fight::CAST_SPEED, |c| c.cast) / 100.0;
                let to = Vec3::new(x, heights.standing(x, z, level).unwrap_or(here.y), z);
                commands.entity(act.caster).insert(Teleporting {
                    to: Vec3::new(x, here.y, z),
                    left: spells::TELEPORT_TIME / rate.max(f32::EPSILON),
                });
                // Its sights at his feet and at the arrival on the ground (774, 775, `teleports`).
                crate::teleports::spawn(&mut commands, act.caster, (here, to), rate);
            }
            spells::WATER_FORM => {
                let seconds = fight_seconds(spells::value(record, 0, act.level));
                let rate = combat.map_or(opensacred_rules::fight::CAST_SPEED, |c| c.cast) / 100.0;
                commands.entity(act.caster).insert(Unseen {
                    after: SHIELD_TIME / rate.max(f32::EPSILON),
                    left: seconds + spells::WATER_AFTER,
                });
                // Its strike follows its caster, its object at his place (783, `0x52313A`).
                crate::light_strikes::strike(
                    &mut commands,
                    StrikeKind::WaterForm,
                    (act.caster, act.caster),
                    rate,
                );
            }
            spells::STONE | spells::CAGE => {
                // A creature of no big type held for its value 0 (the effect 15, action 7): the
                // Mage's stone, or the Wood Elf's cages about it.
                let Ok((health, Some(mind), _)) = targets.get(act.target) else {
                    continue;
                };
                if mind.big || health.current == 0 {
                    continue;
                }
                let seconds = fight_seconds(spells::value(record, 0, act.level));
                if act.spell == spells::STONE {
                    let effect = Effect {
                        id: spells::HELD,
                        whole: 0,
                        value: 0.0,
                        art: u32::from(act.spell),
                        level: 0,
                    };
                    given.push((effect, seconds));
                    // The stone's sight and skin as long (822, `stones`); its effect 15 freezes
                    // it in what it does (`npc_time`).
                    crate::stones::stone(&mut commands, act.target, seconds);
                } else {
                    // The cages about it (849, `plant_cages`), which hold it as they have grown
                    // (#3166).
                    let cages = spells::count(record, act.level);
                    crate::plant_cages::cage(&mut commands, act.target, cages, (true, seconds));
                }
            }
            spells::CHANGELING => {
                // The first 20 hostile creatures within about 179 of her that it may change, the
                // nearest first, each into an animal at random (`0x525C8C`, `0x795E20`); not an
                // animal that stands in for one changed, which holds the effect.
                let mut changed: Vec<(Entity, f32, bool)> = hearers
                    .iter()
                    .filter(|(entity, _, mind, ..)| mind.hostile() && !animals.contains(*entity))
                    .filter_map(|(entity, at, mind, ..)| {
                        let d = (at.translation() - here).xz().length();
                        let boss = targets
                            .get(entity)
                            .ok()
                            .and_then(|(.., rank)| rank)
                            .is_some_and(|rank| rank.0 == fight::Rank::Boss);
                        (d < spells::CHANGES_WITHIN
                            && spells::changes(
                                mind.class,
                                mind.big,
                                mind.level,
                                boss,
                                experience.level,
                                act.level,
                            ))
                        .then_some((entity, d, boss))
                    })
                    .collect();
                changed.sort_by(|a, b| a.1.total_cmp(&b.1));
                changed.truncate(spells::CHANGES_MOST);
                for (entity, _, boss) in changed {
                    let roll = dice
                        .0
                        .below(u32::try_from(spells::ANIMALS.len()).unwrap_or(1));
                    let animal = spells::ANIMALS[usize::try_from(roll).unwrap_or(0)];
                    let seconds = spells::changed_seconds(record, act.level, boss);
                    commands.queue(move |world: &mut World| change(world, entity, animal, seconds));
                }
            }
            spells::BANISHING => {
                // Eight runes at 200 about him, and a zone of 4 cells along each axis about his
                // cell for `v₀` seconds, which sends the creatures in it away (`0x522DE3`).
                let seconds = fight_seconds(spells::value(record, 0, act.level));
                let cell = crate::paths::cell_of(here.x, here.z);
                let zone = Banishing {
                    centre: here,
                    cell,
                    level: body.level(),
                    left: seconds,
                };
                // At its cast, the creatures in it of no boss nor champion and of a level up to
                // 5·L + 3; every hostile one in it, sent away or not, gets the fear's symbol at
                // its feet (`0x59F960`, the object 864 of 16 at `0x59FD33`).
                for (entity, at, mind, ..) in &hearers {
                    if !inside(&zone, at.translation()) || !mind.hostile() {
                        continue;
                    }
                    commands.spawn(fear(entity));
                    let boss = proof(targets.get(entity).ok().and_then(|(.., rank)| rank));
                    if spells::banishes(act.level, mind.level, boss) {
                        commands.entity(entity).insert(Banished { from: here });
                    }
                }
                commands.spawn((
                    zone,
                    Transform::from_translation(here),
                    Visibility::Inherited,
                    DespawnOnExit(AppState::InGame),
                ));
                // Its eight runes look as their systems (`banishing_runes`).
                crate::banishing_runes::circle(
                    &mut commands,
                    &heights,
                    (here, body.level()),
                    seconds,
                );
            }
            spells::FROST_RING => {
                // And its zone, 4 cells along each axis about his cell for 25 s (`0x52555A`).
                commands.spawn((
                    Frosting {
                        cell: crate::paths::cell_of(here.x, here.z),
                        level: body.level(),
                        spell: act.level,
                        left: spells::FROST_LIFE,
                    },
                    DespawnOnExit(AppState::InGame),
                ));
                let damages = bolt_damages(record, level, multipliers);
                for k in 0..8u8 {
                    // 170 off along the world's sin and cos, at a whole place (#4077), only
                    // where a creature may stand, on the ground there (`0x52555A`, `0x636890`;
                    // #2050, #2052).
                    let [x, z] = spells::frost_place(here.xz().into(), k);
                    let at = Vec3::new(x, here.y, z);
                    let cell = crate::paths::cell_of(at.x, at.z);
                    let Some(ground) = heights
                        .standing(at.x, at.z, body.level())
                        .filter(|_| heights.walkable_at(cell, body.level()))
                    else {
                        continue;
                    };
                    let at = at.with_y(ground);
                    commands.spawn((
                        Aura {
                            caster: act.caster,
                            follows: None,
                            reach: spells::FROST_REACH,
                            classes: &[],
                            damages: Some(damages),
                            gives: Vec::new(),
                            key: act.spell,
                            level: body.level(),
                            left: spells::FROST_LIFE,
                            cooldown: 0.0,
                            strikes: Strikes::About,
                        },
                        Transform::from_translation(at),
                        Visibility::Inherited,
                        // It looks as its system (`icebergs`).
                        crate::icebergs::Look(spells::FROST_LIFE),
                        DespawnOnExit(AppState::InGame),
                    ));
                }
            }
            spells::WHIRLWIND | spells::SPLINTERS => {
                // A fan of bolts along the line to the target's place, or the point, passing
                // through what they strike once a second (`0x524EA2`, `0x5258B5`).
                let toward = places
                    .get(act.target)
                    .ok()
                    .filter(|_| act.target != act.caster)
                    .map_or(act.point, GlobalTransform::translation);
                let line = (toward - here).xz();
                let base = line
                    .try_normalize()
                    .unwrap_or_else(|| (at.rotation * Vec3::X).xz().normalize_or(Vec2::X));
                let n = spells::count(record, act.level);
                let (course, look) = if act.spell == spells::WHIRLWIND {
                    (spells::WHIRLWIND_COURSE, 4)
                } else {
                    (spells::SPLINTERS_COURSE, 5)
                };
                let damages = bolt_damages(record, level, multipliers);
                let mut course = crate::bolts::Course::passing(course, look);
                if act.spell == spells::WHIRLWIND {
                    course.knocks = Some(spells::whirlwind_knocks(
                        record,
                        act.level,
                        experience.level,
                    ));
                }
                for angle in spells::fan(act.spell, n, in_frame(line).length()) {
                    launches.write(crate::bolts::Launch {
                        shooter: act.caster,
                        direction: fanned(base, angle),
                        course,
                        damages,
                        wait: 0.0,
                    });
                }
            }
            spells::METEORS => {
                let damages = bolt_damages(record, level, multipliers);
                meteors(
                    &mut commands,
                    &mut dice,
                    (record, act.level),
                    (act.caster, body.level()),
                    act.point,
                    damages,
                );
            }
            spells::CHAIN => {
                // Its first strike on its target at once where its bolt reaches it, then its
                // leaps (`0x526CAA`).
                if act.target == act.caster || places.get(act.target).is_err() {
                    continue;
                }
                let damages = bolt_damages(record, level, multipliers);
                chain_lightning(
                    &mut commands,
                    (act.caster, act.target),
                    spells::value(record, 0, act.level),
                    damages,
                    body.level(),
                );
            }
            spells::SPIRAL => {
                let damages = bolt_damages(record, level, multipliers);
                for index in 0..spells::SPIRAL_FLAMES {
                    let mut made = commands.spawn((
                        Flame {
                            caster: act.caster,
                            centre: here,
                            index,
                            angle: 0.0,
                            grows: 0.0,
                            damages,
                            level: body.level(),
                            left: fight_seconds(spells::value(record, 0, act.level)),
                            cooldown: 0.0,
                        },
                        // At the height of the caster's place as it goes (`0x5A6B1E`), its
                        // flames as its system's (`fire_skins`).
                        Transform::from_translation(here),
                        Visibility::Inherited,
                        crate::fire_skins::Look::Spiral,
                        DespawnOnExit(AppState::InGame),
                    ));
                    if index == 0 {
                        made.insert(crate::hums::Hum(FIRE_CIRCLE_LOOP));
                    }
                }
            }
            spells::PURGATORY => {
                purgatory(
                    &mut commands,
                    true,
                    (record, act.level),
                    (act.caster, body.level()),
                    act.point,
                    bolt_damages(record, level, multipliers),
                );
            }
            spells::DISK => {
                let damages = bolt_damages(record, level, multipliers);
                commands.spawn((
                    Disk {
                        caster: act.caster,
                        target: None,
                        last: None,
                        damages,
                        level: body.level(),
                        left: fight_seconds(spells::value(record, 0, act.level)),
                        cooldown: 0.0,
                        speed: spells::DISK_SPEED,
                        reach: spells::DISK_REACH,
                        all: false,
                        // From his feet, straight up (`0x527BA9`, `0x5A55F8`, #2115).
                        flight: Flight::HellDisk { heading: Vec3::Y },
                    },
                    HellDisk,
                    Transform::from_translation(here),
                    Visibility::Inherited,
                    crate::hums::Hum(HELL_DISK_LOOP),
                    DespawnOnExit(AppState::InGame),
                ));
            }
            spells::HELLFIRE => {
                // It strikes from its growth's end to its seconds, and lives and sounds while it
                // shrinks after (#2114).
                let (strikes, lives) =
                    spells::hellfire_times(fight_seconds(spells::value(record, 0, act.level)));
                commands.spawn((
                    Aura {
                        caster: act.caster,
                        follows: None,
                        reach: spells::HELLFIRE_NEAR,
                        classes: &[],
                        damages: Some(bolt_damages(record, level, multipliers)),
                        gives: Vec::new(),
                        key: act.spell,
                        level: body.level(),
                        left: strikes,
                        cooldown: spells::HELLFIRE_GROWS,
                        strikes: Strikes::OneAtRandom,
                    },
                    Transform::from_translation(act.point),
                    DespawnOnExit(AppState::InGame),
                ));
                commands.spawn((
                    DemonFire {
                        times: (strikes, lives),
                    },
                    Fades(lives),
                    Transform::from_translation(act.point),
                    Visibility::Inherited,
                    crate::hums::Hum(DEMON_FIRE_LOOP),
                    DespawnOnExit(AppState::InGame),
                ));
            }
            spells::CHOIR => {
                // The first 20 creatures hostile to the hero, alive, within its reach, of no
                // big type and without its effect: each with a choir following it, striking it
                // once a second, the effect 35 keyed by the spell, and the effect 15 of its
                // time's factor by its level for the spell's seconds (`spells::choir_slows`).
                let seconds = fight_seconds(spells::value(record, 0, act.level));
                let damages = bolt_damages(record, level, multipliers);
                let taken: Vec<(Entity, f32)> = hearers
                    .iter()
                    .filter(|(hearer, at, mind, effects, _)| {
                        mind.hostile()
                            && targets
                                .get(*hearer)
                                .is_ok_and(|(health, ..)| health.current > 0)
                            && !mind.big
                            && !effects.is_some_and(|e| e.holds_any(&[act.spell]))
                            && (at.translation() - here).xz().length() < spells::CHOIR_REACH
                    })
                    .map(|(entity, .., size)| (entity, size.map_or(arrows::size(0), |size| size.0)))
                    .take(spells::CHOIR_MOST)
                    .collect();
                for (hearer, size) in taken {
                    let effect = Effect {
                        id: BORNE,
                        whole: 0,
                        value: 0.0,
                        art: u32::from(act.spell),
                        level: 0,
                    };
                    let slows = targets.get(hearer).map_or(1.0, |(health, _, rank)| {
                        let boss = rank.is_some_and(|rank| rank.0 == fight::Rank::Boss);
                        spells::choir_slows(health.level, boss, act.level)
                    });
                    let slowing = Effect {
                        art: u32::from(act.spell),
                        ..Effect::new(opensacred_rules::fight::TIME, slows)
                    };
                    debug!("spells: the choir slows {hearer} to {slows:.2}");
                    give(
                        &mut commands,
                        hearer,
                        vec![(effect, seconds), (slowing, seconds)],
                    );
                    commands.spawn((
                        Aura {
                            caster: act.caster,
                            follows: Some(hearer),
                            reach: 0.0,
                            classes: &[],
                            damages: Some(damages),
                            gives: Vec::new(),
                            key: act.spell,
                            level: body.level(),
                            left: seconds,
                            cooldown: 0.0,
                            strikes: Strikes::Bearer,
                        },
                        Transform::from_translation(here),
                        // It looks as its system on the creature (`choirs`).
                        crate::choirs::Look { size, seconds },
                        DespawnOnExit(AppState::InGame),
                    ));
                }
            }
            spells::MINES => {
                // His sign, with the mines' count of its values' ratio; their damages by his
                // weapons' multipliers, the second array (`0x528995`).
                let damages = bolt_damages(
                    record,
                    level,
                    combat.map_or([1.0; 4], |combat| combat.multipliers),
                );
                let left = spells::ratio(record, 0, 1, act.level);
                commands.spawn((
                    MineSign {
                        caster: act.caster,
                        left,
                        total: left,
                        cooldown: 0.0,
                        damages,
                        level: body.level(),
                    },
                    Transform::from_translation(here),
                    DespawnOnExit(AppState::InGame),
                ));
            }
            // The Dwarf's: the greed's and the steel's effects at once; the burrowing's and the
            // armour's with their action 6, the armour's object's effect 35 too.
            spells::GREED | spells::STEEL => {
                given.extend(spells::dwarfs(record, act.level));
                // The steel's object 1022 on its target (`0x5288BF`, `dwarf_armours`), the
                // greed's 1155 at its caster (`0x528A9C`, `dwarf_greeds`).
                let seconds = fight_seconds(spells::value(record, 0, act.level));
                if act.spell == spells::STEEL {
                    crate::dwarf_armours::show(&mut commands, act.target, true, seconds);
                } else {
                    crate::dwarf_greeds::show(&mut commands, act.caster, seconds);
                }
            }
            spells::BURROWING | spells::ARMOUR => {
                given.extend(spells::dwarfs(record, act.level));
                given.extend(spells::effects(record, act.level));
                if act.spell == spells::BURROWING {
                    // Its dome 1152 over its caster (`0x5287B9`, `dwarf_burrows`).
                    let seconds = fight_seconds(spells::value(record, 0, act.level));
                    crate::dwarf_burrows::show(&mut commands, act.caster, seconds);
                }
                if act.spell == spells::ARMOUR {
                    // Its object 1021 on its target (`0x5286CE`, `dwarf_armours`).
                    let seconds = fight_seconds(spells::value(record, 0, act.level));
                    crate::dwarf_armours::show(&mut commands, act.target, false, seconds);
                    let effect = Effect {
                        id: BORNE,
                        whole: 0,
                        value: 0.0,
                        art: u32::from(act.spell),
                        level: 0,
                    };
                    given.push((effect, fight_seconds(spells::value(record, 0, act.level))));
                }
            }
            QUICKENING => {
                // As the stone skin's, its clock at the cast's rate (`0x7883C0`).
                let rate = combat.map_or(opensacred_rules::fight::CAST_SPEED, |c| c.cast) / 100.0;
                commands.entity(act.target).insert(Shielding {
                    left: SHIELD_TIME / rate.max(f32::EPSILON),
                    effects: spells::effects(record, act.level),
                    skin: Some((
                        crate::skins::Overlay::Speed,
                        fight_seconds(spells::value(record, 0, act.level)),
                    )),
                });
                // Its strike follows its caster, its object at his place (825, `0x524C8C`).
                crate::light_strikes::strike(
                    &mut commands,
                    StrikeKind::Quickening,
                    (act.caster, act.caster),
                    rate,
                );
            }
            SHIELD_WALL => {
                given.extend(spells::turning(record, act.level));
                commands.entity(act.target).insert(Shielding {
                    left: WALL_TIME,
                    effects: spells::effects(record, act.level),
                    skin: None,
                });
            }
            HOLY_SHIELD => given.push(spells::holy_shield(record, act.level)),
            IRRITATION | CONVERSION => {
                // On a hostile creature alive, no boss nor champion (`+0x2B8` bit `0x40`), nor of
                // a big type for the conversion (`0x524196`, `0x5242D3`, the action 7).
                let Ok((health, Some(mind), rank)) = targets.get(act.target) else {
                    continue;
                };
                let ranked = rank.map(|rank| rank.0);
                let held = !matches!(
                    ranked,
                    Some(
                        opensacred_rules::fight::Rank::Boss
                            | opensacred_rules::fight::Rank::Champion
                    )
                );
                if !mind.hostile()
                    || health.current == 0
                    || !held
                    || (act.spell == CONVERSION && mind.big)
                {
                    info!("spells: {} does not hold {}", act.spell, act.target);
                    continue;
                }
                given.extend(spells::holding(
                    record,
                    act.level,
                    experience.level,
                    health.level,
                ));
                // Its sight for the hold's seconds untruncated (816, 806; `holding_sights`).
                let seconds =
                    spells::holding_sight(record, act.level, experience.level, health.level);
                if act.spell == IRRITATION {
                    crate::holding_sights::burn(&mut commands, act.target, seconds);
                } else {
                    crate::holding_sights::convert(&mut commands, act.target, seconds);
                }
            }
            CRUSADERS_STRENGTH => {
                commands.entity(act.target).insert(Shielding {
                    left: STRENGTH_TIME,
                    effects: spells::effects(record, act.level),
                    skin: Some((
                        crate::skins::Overlay::Cross,
                        fight_seconds(spells::value(record, 0, act.level)),
                    )),
                });
                // Its strike follows its target, its object at its caster's place, at the
                // world's time (818, `0x5244EF`).
                crate::light_strikes::strike(
                    &mut commands,
                    StrikeKind::Crusader,
                    (act.target, act.caster),
                    1.0,
                );
            }
            STONE_SKIN => {
                // The shield's clock runs at the cast's rate (`+0x3E`).
                let rate = combat.map_or(opensacred_rules::fight::CAST_SPEED, |c| c.cast) / 100.0;
                commands.entity(act.target).insert(Shielding {
                    left: SHIELD_TIME / rate.max(f32::EPSILON),
                    effects: spells::effects(record, act.level),
                    skin: Some((
                        crate::skins::Overlay::Glow,
                        fight_seconds(spells::value(record, 0, act.level)),
                    )),
                });
                // Its strike follows its bearer, its object at its place (769, `0x522CDD`).
                crate::light_strikes::strike(
                    &mut commands,
                    StrikeKind::StoneSkin,
                    (act.target, act.target),
                    rate,
                );
            }
            HEALING => {
                let lore = opensacred_rules::fight::magic_lore(&arts.skills, &rules);
                let health = spells::healing(record, act.level, lore);
                if let Ok((mut bearer, ..)) = targets.get_mut(act.target) {
                    bearer.current = bearer.current.saturating_add(health).min(bearer.most);
                    info!("spells: the healing gives {health}, to {}", bearer.current);
                }
                crate::effects::heal_cures(&mut commands, act.target);
                // Its object's sound as it starts, at the target it follows, and its sparks
                // (784, `healings`).
                sounds.write(crate::sfx::Play {
                    sound: crate::sfx::Of::Id(HEALING_SOUND),
                    at: Some(act.target),
                    rate: (0.5, crate::sfx::Roll::None),
                });
                crate::healings::heal(&mut commands, act.target, true);
            }
            LIGHTNING => {
                // Its object at its target strikes it alone at its first frame, of the record's
                // damages by the caster's spells' multipliers (`0x5B5069`).
                let Ok(place) = places.get(act.target) else {
                    continue;
                };
                let damages = bolt_damages(record, level, multipliers);
                info!(
                    "spells: the lightning strikes {} for {damages:?}",
                    act.target
                );
                hits.write(fight::Hit {
                    attacker: act.caster,
                    target: act.target,
                    share: 1.0,
                    ranged: false,
                    art: None,
                    fixed: Some(damages),
                    sure: true,
                    poison: false,
                    ward: true,
                    hurled: false,
                    object: true,
                    mount: false,
                    marks: false,
                });
                crate::lightning_strikes::strike(
                    &mut commands,
                    act.target,
                    place.translation(),
                    true,
                );
            }
            spell => {
                let Some(area) = spells::area(spell) else {
                    continue;
                };
                let seconds = fight_seconds(spells::value(record, 0, act.level));
                let follows = area.follows.then_some(act.target);
                let centre = match follows {
                    Some(bearer) => places.get(bearer).map_or(here, |at| at.translation()),
                    None => act.point,
                };
                let damages = bolt_damages(record, level, multipliers);
                info!(
                    "spells: {spell} strikes within {} for {seconds} s with {damages:?}",
                    area.reach
                );
                strikes_about(
                    &mut commands,
                    (record, act.level),
                    (act.caster, follows, body.level()),
                    centre,
                    damages,
                );
                // The fire skin's effects of its record at once, and the turning aside of the
                // fire skin and the gust.
                given.extend(spells::turning(record, act.level));
                if spell == FIRE_SKIN {
                    given.extend(spells::effects(record, act.level));
                }
                if spells::borne(spell) {
                    let effect = Effect {
                        id: BORNE,
                        whole: 0,
                        value: 0.0,
                        art: u32::from(spell),
                        level: 0,
                    };
                    given.push((effect, seconds));
                }
            }
        }
        give(&mut commands, act.target, given);
    }
}

/// The sound of the object of the spell `spell` whose sight `shields` draws, and whether it loops
/// (docs/re/sound.md, "Spells and arts"): the holy shield's 819 (`0x785DE0`) loops
/// `SERA_LICHTSCHILD_LOOP` (2040), the shield wall's 834 (`0x78B040`) `MAGE_MAGIESCHILD_LOOP`
/// (2022) and the mana's spring's 835 (`0x78B4B0`) 2028 from their starts while they live, and
/// the regeneration's 836 (`0x78B900`) plays 2042 once as it starts.
fn object_sound(spell: u16) -> Option<(u32, bool)> {
    match spell {
        HOLY_SHIELD => Some((2040, true)),
        SHIELD_WALL => Some((2022, true)),
        SPRING => Some((2028, true)),
        REIKI => Some((2042, false)),
        _ => None,
    }
}

/// A whole number of seconds as a float.
pub(crate) fn fight_seconds(seconds: u32) -> f32 {
    u16::try_from(seconds).map_or(f32::MAX, f32::from)
}

/// Runs each object that strikes about itself: it goes with its bearer, ends with its time or
/// its bearer, and once its cooldown is over strikes the creatures on its level that are
/// hostile to the hero, alive, of its classes where it names some, and nearer it than its reach
/// and their size, each with the fight's sure strike of its damages or its effects, then waits a
/// [`BEAT`] (`0x5A85A8`, `0x5AB490`, `0x5ABD80`); the choir's strikes the creature it follows
/// alone, and the hellfire one creature at random ([`Strikes`]).
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments, its queries with their filters"
)]
fn strike(
    mut commands: Commands,
    (time, heights): (Res<Time>, Res<crate::terrain::Heights>),
    mut dice: ResMut<Dice>,
    heroes: Query<&GlobalTransform, (With<Body>, Without<Aura>)>,
    mut auras: Query<(
        Entity,
        &mut Aura,
        &mut Transform,
        Option<&Disarms>,
        Option<&TrapFactor>,
    )>,
    bearers: Query<&GlobalTransform, (Without<Aura>, Without<Dies>)>,
    bodies: Query<(Entity, &GlobalTransform, &Body, &Health), Without<Dies>>,
    creatures: Query<
        (
            Entity,
            &GlobalTransform,
            &InTheWay,
            &ai::Mind,
            &Health,
            Option<&arrows::Size>,
            Option<&Effects>,
        ),
        (Without<Body>, Without<Aura>, Without<Dies>),
    >,
    (mut hits, mut gifts): (MessageWriter<fight::Hit>, MessageWriter<fight::Gift>),
) {
    let dt = time.delta_secs();
    // The creatures given an effect keyed by a spell in this frame, which the adder would find
    // holding it for the next object.
    let mut given: Vec<(Entity, u16)> = Vec::new();
    for (entity, mut aura, mut transform, disarms, factor) in &mut auras {
        let share = factor.map_or(1.0, |factor| factor.0);
        aura.left -= dt;
        let bearer = aura.follows.map(|bearer| bearers.get(bearer));
        if aura.left <= 0.0 || bearer.as_ref().is_some_and(Result::is_err) {
            commands.entity(entity).despawn();
            continue;
        }
        if let Some(Ok(bearer)) = bearer {
            transform.translation = bearer.translation();
        }
        aura.cooldown = (aura.cooldown - dt).max(0.0);
        if aura.cooldown > 0.0 {
            continue;
        }
        let centre = transform.translation.xz();
        let hero = heroes.iter().next().map(|at| at.translation().xz());
        if aura.strikes == Strikes::OneAtRandom {
            // The hellfire: one creature at random among those near the hero and it, weighed
            // by a ranged weapon and a caster's mark (#3432), else among those within its reach
            // (`0x5AFF86`).
            let alive = |(_, at, way, mind, health, ..): &(
                Entity,
                &GlobalTransform,
                &InTheWay,
                &ai::Mind,
                &Health,
                Option<&arrows::Size>,
                Option<&Effects>,
            )| {
                way.creature
                    && way.level == aura.level
                    && mind.hostile()
                    && health.current > 0
                    && at.translation().y.is_finite()
            };
            let mut weighed: Vec<(Entity, u32)> = creatures
                .iter()
                .filter(|c| alive(c))
                .filter(|(_, at, ..)| {
                    let d = at.translation().xz() - centre;
                    hero.is_some_and(|hero| {
                        (at.translation().xz() - hero).length() <= spells::HELLFIRE_HERO
                    }) && d.x.abs() <= spells::HELLFIRE_BOX
                        && d.y.abs() <= spells::HELLFIRE_BOX
                })
                .map(|(target, _, _, mind, ..)| {
                    (
                        target,
                        spells::hellfire_weight(mind.ranged, mind.mark(), mind.spell),
                    )
                })
                .collect();
            if weighed.is_empty() {
                weighed = creatures
                    .iter()
                    .filter(|c| alive(c))
                    .filter(|(_, at, .., size, _)| {
                        (at.translation().xz() - centre).length()
                            < aura.reach + size.map_or(arrows::size(0), |size| size.0)
                    })
                    .map(|(target, ..)| (target, 1))
                    .collect();
            }
            let total: u32 = weighed.iter().map(|&(_, w)| w).sum();
            if total == 0 {
                continue;
            }
            let mut roll = dice.0.below(total);
            let picked = weighed.iter().find(|&&(_, w)| {
                let here = roll < w;
                roll = roll.saturating_sub(w);
                here
            });
            // Its beam's line from it to the target, which a cell it may not pass cuts short
            // and the strike with it (`0x5B0259`, `0x604030`, #2123).
            let reaches = |target: Entity| {
                creatures.get(target).is_ok_and(|(_, at, ..)| {
                    crate::paths::laser_reaches(transform.translation, at.translation(), |cell| {
                        heights.passes(cell, aura.level)
                    })
                })
            };
            // Its laser beam from its ball, 45 over its point, to the target's neck, as far as
            // its line reaches (`0x5B0259`, `beams`, #2119).
            if let Some(&(target, _)) = picked {
                crate::beams::lay(
                    &mut commands,
                    (
                        crate::beams::End::At(
                            transform.translation + Vec3::Y * 45.0 * crate::iso::MODEL_SCALE,
                        ),
                        crate::beams::End::neck(target),
                    ),
                    opensacred_rules::particles::LASER_BEAM,
                );
            }
            if let (Some(&(target, _)), Some(damages)) = (picked, aura.damages)
                && reaches(target)
            {
                debug!("spells: the hellfire strikes {target} for {damages:?}");
                hits.write(fight::Hit {
                    attacker: aura.caster,
                    target,
                    share: 1.0,
                    ranged: false,
                    art: None,
                    fixed: Some(damages),
                    sure: true,
                    poison: false,
                    ward: opensacred_rules::spells::warded(aura.key),
                    hurled: false,
                    object: true,
                    mount: false,
                    marks: false,
                });
            }
            aura.cooldown = BEAT;
            continue;
        }
        // A creature's (#1854) strikes the hero alone.
        if !bodies.contains(aura.caster) {
            let reach = aura.reach + arrows::size(0);
            let struck: Vec<Entity> = heroes_on(&bodies, aura.level)
                .into_iter()
                .filter(|&(_, at)| (at - centre).length() < reach)
                .map(|(hero, _)| hero)
                .collect();
            for target in struck {
                // The fire skin sets each target's head burning (`0x5AD4F0`).
                if aura.key == FIRE_SKIN {
                    crate::burning_bones::burn(&mut commands, target);
                }
                if let Some(damages) = aura.damages {
                    debug!("spells: {entity} of {} strikes {target}", aura.caster);
                    hits.write(fight::Hit {
                        attacker: aura.caster,
                        target,
                        share: 1.0,
                        ranged: false,
                        art: None,
                        fixed: Some(damages),
                        sure: true,
                        poison: false,
                        ward: opensacred_rules::spells::warded(aura.key),
                        hurled: false,
                        object: true,
                        mount: false,
                        marks: false,
                    });
                }
                aura.cooldown = BEAT;
            }
            continue;
        }
        let only = (aura.strikes == Strikes::Bearer)
            .then_some(aura.follows)
            .flatten();
        let struck: Vec<Entity> = creatures
            .iter()
            .filter(|(target, at, way, mind, health, size, _)| {
                only.is_none_or(|only| only == *target)
                    && way.creature
                    && way.level == aura.level
                    && mind.hostile()
                    && health.current > 0
                    && (aura.classes.is_empty() || aura.classes.contains(&mind.class))
                    && (only.is_some()
                        || (at.translation().xz() - centre).length()
                            < aura.reach + size.map_or(arrows::size(0), |size| size.0))
            })
            .map(|(target, .., effects)| {
                (target, effects.is_some_and(|e| e.holds_any(&[aura.key])))
            })
            .collect::<Vec<_>>()
            .into_iter()
            .filter_map(|(target, keyed)| {
                let keyed = keyed || given.contains(&(target, aura.key));
                (aura.damages.is_some() || !keyed).then_some(target)
            })
            .collect();
        if struck.is_empty() {
            continue;
        }
        for target in struck {
            if aura.key == FIRE_SKIN {
                crate::burning_bones::burn(&mut commands, target);
            }
            // The gust's roll to disarm each (`0x5ACFEF`, #2298).
            if let Some(&Disarms(spell)) = disarms
                && let Ok((.., health, _, _)) = creatures.get(target)
                && spells::gust_disarms(spell, health.level, &mut dice.0)
            {
                commands.queue(move |world: &mut World| crate::npcs::disarm(world, target));
            }
            if let Some(damages) = aura.damages {
                debug!("spells: {entity} strikes {target} for {damages:?} at {share}");
                hits.write(fight::Hit {
                    attacker: aura.caster,
                    target,
                    share,
                    ranged: false,
                    art: None,
                    fixed: Some(damages),
                    sure: true,
                    poison: false,
                    ward: opensacred_rules::spells::warded(aura.key),
                    hurled: false,
                    object: true,
                    mount: false,
                    marks: false,
                });
            }
            if !aura.gives.is_empty() && !given.contains(&(target, aura.key)) {
                // An object whose strike asks the magic defence asks it for what it gives in
                // place of a strike too, the fear's (`0x561860`, #3078).
                if opensacred_rules::spells::warded(aura.key) {
                    gifts.write(fight::Gift {
                        caster: aura.caster,
                        target,
                        gives: aura.gives.clone(),
                    });
                } else {
                    give(&mut commands, target, aura.gives.clone());
                }
                given.push((target, aura.key));
            }
        }
        aura.cooldown = BEAT;
    }
}

/// The mines' sounds: the sign's `DWARF_TELLERMINE_LEGEN` as it lays one, at a rate's factor of
/// 0.45 and a tenth at random (`cParticleSystem_dwarf_mine_sign`, 1154, `0x7BA610`), and the
/// mine's `DWARF_TELLERMINE_EXPLOSION` as it goes off, of 0.3 and up to 0.4 more
/// (`cParticleSystem_dwarf_mine`, 1153, `0x7BAD70`).
const MINE_LAID: u32 = 2110;
const MINE_BLAST: u32 = 2111;

/// Each sign of mines goes with its Dwarf and lays a mine where it stands once a second, unless
/// another lies within [`spells::MINES_APART`], until it carries none (`0x5B0719`); each mine goes
/// off as a hostile creature comes within its reach while its Dwarf is gone or stands
/// [`spells::MINE_SAFE`] or more off, or after [`spells::MINE_LIFE`] by itself, striking once the
/// hostile creatures within [`spells::BLAST_REACH`] and their size (`0x5B094A`, the object 794);
/// each laying and each blast with its sound ([`MINE_LAID`], [`MINE_BLAST`]).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn mine(
    mut commands: Commands,
    time: Res<Time>,
    mut signs: Query<(Entity, &mut MineSign, &mut Transform), Without<Mine>>,
    mut mines: Query<(Entity, &mut Mine, &Transform), Without<MineSign>>,
    casters: Query<&GlobalTransform, (With<Body>, Without<Dies>)>,
    creatures: Query<
        (
            Entity,
            &GlobalTransform,
            &InTheWay,
            &ai::Mind,
            &Health,
            Option<&arrows::Size>,
        ),
        (Without<Body>, Without<Dies>),
    >,
    (mut hits, mut sounds, mut points): (
        MessageWriter<fight::Hit>,
        MessageWriter<crate::sfx::Play>,
        MessageWriter<crate::sfx::PlayAt>,
    ),
) {
    let dt = time.delta_secs();
    let laid: Vec<Vec3> = mines.iter().map(|(_, _, at)| at.translation).collect();
    for (entity, mut sign, mut transform) in &mut signs {
        let Ok(caster) = casters.get(sign.caster) else {
            commands.entity(entity).despawn();
            continue;
        };
        transform.translation = caster.translation();
        sign.cooldown = (sign.cooldown - dt).max(0.0);
        let here = transform.translation;
        let near = laid
            .iter()
            .any(|at| (*at - here).xz().length() < spells::MINES_APART);
        if sign.cooldown > 0.0 || near {
            continue;
        }
        commands.spawn((
            Mine {
                caster: sign.caster,
                damages: sign.damages,
                level: sign.level,
                left: spells::MINE_LIFE,
            },
            Transform::from_translation(here),
            DespawnOnExit(AppState::InGame),
        ));
        sounds.write(crate::sfx::Play {
            sound: crate::sfx::Of::Id(MINE_LAID),
            at: Some(entity),
            rate: (0.45, crate::sfx::Roll::Share(0.1)),
        });
        sign.left = sign.left.saturating_sub(1);
        sign.cooldown = BEAT;
        if sign.left == 0 {
            commands.entity(entity).despawn();
        }
    }
    // The creatures on `level`, alive and hostile to the hero, nearer `centre` than `reach` and
    // their size.
    let near = |level: Level, centre: Vec2, reach: f32| {
        creatures
            .iter()
            .filter(move |(_, at, way, mind, health, size)| {
                way.creature
                    && way.level == level
                    && mind.hostile()
                    && health.current > 0
                    && (at.translation().xz() - centre).length()
                        < reach + size.map_or(arrows::size(0), |size| size.0)
            })
            .map(|(target, ..)| target)
    };
    for (entity, mut mine, at) in &mut mines {
        mine.left -= dt;
        let centre = at.translation.xz();
        let away = casters.get(mine.caster).map_or(true, |caster| {
            (caster.translation().xz() - centre).length() >= spells::MINE_SAFE
        });
        let touched = away
            && near(mine.level, centre, spells::MINE_REACH)
                .next()
                .is_some();
        if !touched && mine.left > 0.0 {
            continue;
        }
        debug!("spells: a mine of {} goes off", mine.caster);
        points.write(crate::sfx::PlayAt {
            sound: crate::sfx::Of::Id(MINE_BLAST),
            point: at.translation,
            rate: (0.3, crate::sfx::Roll::Share(0.4)),
            factor: 1.0,
        });
        for target in near(mine.level, centre, spells::BLAST_REACH) {
            hits.write(fight::Hit {
                attacker: mine.caster,
                target,
                share: 1.0,
                ranged: false,
                art: None,
                fixed: Some(mine.damages),
                sure: true,
                poison: false,
                ward: true,
                hurled: false,
                object: true,
                mount: false,
                marks: false,
            });
        }
        crate::explosions::blast(&mut commands, at.translation, false);
        commands.entity(entity).despawn();
    }
}

/// Each creature that the hero kills (its fall not a creature's) while the hero holds the
/// tentacles' effect bursts and raises a tentacle at its place, which strikes about itself once a
/// second for the record's value 1, 10 s, and its sink (`0x533818`, `0x53382F`, #2104); while it
/// holds the call of death's, it raises its value and the object 1010 sounds and shows its sign
/// at the corpse (`0x5339F3`, `doom_signs`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy observer takes its queries as arguments"
)]
fn killed(
    died: On<Insert<Dies>>,
    mut commands: Commands,
    arts: Option<Res<crate::arts::HeroArts>>,
    dead: Query<
        (
            &Dies,
            &GlobalTransform,
            Option<&InTheWay>,
            Option<&crate::arrows::Size>,
        ),
        Without<Body>,
    >,
    mut heroes: Query<(Entity, &mut Effects, Option<&Combat>), With<Body>>,
    mut points: MessageWriter<crate::sfx::PlayAt>,
) {
    let Ok((dies, at, way, size)) = dead.get(died.entity) else {
        return;
    };
    // A sudden death is no strike's kill (`0x52F3C3`, #4044).
    if dies.by_creature || dies.sudden {
        return;
    }
    let Some((hero, mut effects, combat)) = heroes.iter_mut().next() else {
        return;
    };
    if effects.change(spells::DOOMED, |doom| {
        doom.value = spells::doom_kills(doom.value, doom.level);
    }) {
        points.write(crate::sfx::PlayAt {
            sound: crate::sfx::Of::Id(DOOM_KILL_SOUND),
            point: at.translation(),
            rate: (0.5, crate::sfx::Roll::None),
            factor: 1.0,
        });
        // Its sign at the corpse, of the dead type's size (`doom_signs`).
        let size = size.map_or(50.0, |size| size.0);
        crate::doom_signs::show(&mut commands, at.translation(), size);
    }
    let tentacles = effects
        .timed()
        .iter()
        .find(|timed| timed.effect.id == spells::TENTACLED)
        .map(|timed| u32::try_from(timed.effect.whole).unwrap_or(1));
    let (Some(level), Some(arts)) = (tentacles, arts) else {
        return;
    };
    let Some(record) = arts
        .tables
        .spells
        .iter()
        .find(|s| s.id == spells::TENTACLES)
    else {
        return;
    };
    let multipliers = combat.map_or([1.0; 4], |combat| combat.spells);
    let damages = bolt_damages(record, i32::try_from(level).unwrap_or(1), multipliers);
    commands.spawn((
        Aura {
            caster: hero,
            follows: None,
            reach: spells::TENTACLE_REACH,
            classes: &[],
            damages: Some(damages),
            gives: Vec::new(),
            key: spells::TENTACLES,
            level: way.and_then(|way| way.level),
            left: spells::tentacle_seconds(record, level),
            cooldown: 0.0,
            strikes: Strikes::About,
        },
        Tentacle {
            stands: fight_seconds(spells::value(record, 1, level)),
        },
        Transform::from_translation(at.translation()),
        Visibility::Inherited,
        crate::hums::Hum(TENTACLES_LOOP),
        DespawnOnExit(AppState::InGame),
    ));
    if !dies.rises {
        commands.entity(died.entity).insert(crate::undead::Bursts);
    }
    debug!(
        "spells: a tentacle rises at {} for {damages:?}",
        died.entity
    );
}

/// A tentacle at a corpse (1013 of the variant 1, `0x7B1990`): how long it stands before it
/// sinks; its tendrils and rings rise from it (`tentacles`).
#[derive(Component, Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
// Named apart from the particles' tentacle (`opensacred_rules::particles::Tentacle`), which the
// saves' layouts trace by name (#4097); RON writes no names.
#[serde(rename = "CorpseTentacle")]
pub(crate) struct Tentacle {
    pub(crate) stands: f32,
}

/// The tentacles' aura about the Daemon (1013 of the variant 0, `0x52829F`, `0x7B1990`): whom it
/// follows and for how long, his effect's seconds; its rings turn about his feet
/// (`tentacles`), which ends it.
#[derive(Component, Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
// Named apart from the particles' tentacle aura (`opensacred_rules::particles::TentacleAura`),
// which the saves' layouts trace by name (#4097); RON writes no names.
#[serde(rename = "SpellTentacleAura")]
pub(crate) struct TentacleAura {
    #[serde(with = "crate::names::required")]
    pub(crate) bearer: Entity,
    pub(crate) seconds: f32,
}

/// A hell disk's move of `dt` seconds at `speed` along its `heading` in three dimensions on its
/// `level` (`0x5A7F4B`, #2115), toward `aim`, its target's neck, else its root, else 50 of the
/// models' frame over its caster's neck, where it `hovers`, slowing within 10 and stopping within
/// 6, or a point of its way there ([`disk_way`]); its heading turns toward its aim once more than
/// its slack off it. Its speed, its turns and
/// its distances are the effects' frame's ([`homing`], #4234). A cell it may not pass
/// turns it back about the vertical and undoes its move; at or below the ground its heading turns
/// up (the original flips its vertical part, **estimate**: only while it goes down, so that it
/// does not flip back below the ground). Its new heading.
fn hell_disk(
    transform: &mut Transform,
    heading: Vec3,
    (aim, hovers): (Vec3, bool),
    (speed, dt): (f32, f32),
    level: Level,
    heights: &crate::terrain::Heights,
) -> Vec3 {
    let to = aim - transform.translation;
    let travel = if hovers {
        speed * dt * spells::disk_slows(Vec3::from(crate::iso::in_flight_3d(to)).length())
    } else {
        speed * dt
    };
    let (turned, step) = homing(heading, to, |angle| spells::disk_turns(angle, dt), travel);
    let mut heading = turned;
    let next = transform.translation + step;
    if heights.passes(crate::paths::cell_of(next.x, next.z), level) {
        transform.translation = next;
    } else {
        heading = Vec3::new(-heading.x, heading.y, -heading.z);
    }
    let here = transform.translation;
    if heading.y < 0.0
        && heights
            .standing(here.x, here.z, level)
            .is_some_and(|ground| here.y <= ground)
    {
        heading.y = -heading.y;
    }
    heading
}

/// Where a hell disk at `from` heads on its way to `aim` over the cells it may pass (`passes`):
/// `aim` itself while the line to it on the ground crosses only those, else the centre of the
/// farthest cell of the way of the fewest steps to a cell beside `aim`'s
/// (`opensacred_rules::ways::path_beside`, within its window of 64 cells about the disk's) that the
/// line from the disk reaches, at `aim`'s height, so that it flies round a wall or a fence that
/// the original's beats against (#4330); `aim` itself again where the way's end is reached and
/// `aim`'s own cell may not be passed. `None` where no way leads there.
fn disk_way(from: Vec3, aim: Vec3, passes: impl Fn(crate::paths::Cell) -> bool) -> Option<Vec3> {
    let (here, there) = (from.xz(), aim.xz());
    if crate::paths::clear(here, there, &passes) {
        return Some(aim);
    }
    let way = crate::paths::path_beside(
        (crate::paths::cell_of(here.x, here.y), ()),
        crate::paths::cell_of(there.x, there.y),
        |()| true,
        |(cell, ())| {
            crate::paths::around(cell, &passes)
                .map(|next| (next, ()))
                .collect()
        },
    )?;
    let point = way
        .iter()
        .skip(1)
        .rev()
        .map(|&(cell, ())| crate::paths::centre(cell))
        .find(|&point| crate::paths::clear(here, point, &passes));
    Some(point.map_or(aim, |point| Vec3::new(point.x, aim.y, point.y)))
}

/// How long a hell disk that found no way to a creature leaves it be (#4330): a foe it may not
/// reach is not taken again, nor a way to its caster searched again, for so many seconds.
const UNREACHED: f32 = 1.0;

/// A homing flight's turn and step (`0x5A7DBF` to `0x5A853E`), all of it in the effects' frame in
/// three dimensions (`iso::in_flight_3d`; docs/re/effects.md, "The frames of the offsets about a
/// point"): the world's `heading` turned toward the world's line `to` by `turn` of its angle off it
/// (radians of the frame), and the step of `travel` frame units along the turned heading. Its new
/// heading and its step, both the world's.
pub(crate) fn homing(
    heading: Vec3,
    to: Vec3,
    turn: impl Fn(f32) -> f32,
    travel: f32,
) -> (Vec3, Vec3) {
    let frame = Vec3::from(crate::iso::in_flight_3d(heading)).normalize_or(Vec3::Z);
    let aim = Vec3::from(crate::iso::in_flight_3d(to)).normalize_or_zero();
    let angle = (frame.dot(aim) * 0.9999).clamp(-1.0, 1.0).acos();
    let turned = match frame.cross(aim).try_normalize() {
        Some(axis) => (Quat::from_axis_angle(axis, turn(angle)) * frame).normalize_or(frame),
        None => frame,
    };
    (
        crate::iso::flight_3d(turned.into()).normalize_or(heading),
        crate::iso::flight_3d((turned * travel).into()),
    )
}

/// The call of death's value falls with the time to no less than 1 (`0x56373E`); the effects'
/// recomputation does not take it, so its change is not one of theirs.
fn doom(time: Res<Time>, mut heroes: Query<&mut Effects, With<Body>>) {
    let dt = time.delta_secs();
    for mut effects in &mut heroes {
        effects
            .bypass_change_detection()
            .change(spells::DOOMED, |doom| {
                doom.value = spells::doom_fades(doom.value, doom.whole, dt);
            });
    }
}

/// Flies each hell disk on its target at its speed, the nearest hostile creature within its
/// look else, hovering over its caster with none ([`hell_disk`]), round what blocks its line by
/// a way over the cells it may pass, leaving a foe that no way reaches for a moment
/// ([`disk_way`], [`UNREACHED`]); once a second it strikes the
/// first creature it touches and turns to the nearest other, else the same (`0x5A7DE0`,
/// `0x5AF93F`). A soul flies along its heading, which turns toward its target's neck, else its
/// caster's within 50 at random along each of the effects' frame's axes on the ground, rolled anew
/// at each run, at its turn a second at most (`0x5A7DBF`, #2058), its speed and its turn the
/// frame's ([`homing`], #4234). The purgatory homes over the ground.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn disk(
    (mut commands, time, mut dice, mut hits, heights): (
        Commands,
        Res<Time>,
        ResMut<Dice>,
        MessageWriter<fight::Hit>,
        Res<crate::terrain::Heights>,
    ),
    mut disks: Query<(Entity, &mut Disk, &mut Transform)>,
    (children, bones, worn): (
        Query<&Children>,
        Query<(&Name, &GlobalTransform)>,
        crate::making::Worn,
    ),
    casters: Query<&GlobalTransform, Without<Disk>>,
    bodies: Query<(Entity, &GlobalTransform, &Body, &Health), Without<Dies>>,
    creatures: Query<
        (
            Entity,
            &GlobalTransform,
            &InTheWay,
            &ai::Mind,
            &Health,
            Option<&arrows::Size>,
        ),
        (Without<Body>, Without<Disk>, Without<Dies>),
    >,
    mut unreached: Local<std::collections::HashMap<(Entity, Entity), f32>>,
) {
    let dt = time.delta_secs();
    unreached.retain(|_, left| {
        *left -= dt;
        *left > 0.0
    });
    for (entity, mut disk, mut transform) in &mut disks {
        disk.left -= dt;
        disk.cooldown = (disk.cooldown - dt).max(0.0);
        if disk.left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let here = transform.translation.xz();
        let level = disk.level;
        // A creature's (#1854) flies at the hero and strikes it alone.
        if !bodies.contains(disk.caster) {
            let heroes = heroes_on(&bodies, level);
            let toward = heroes.first().map(|&(_, at)| at).or_else(|| {
                casters
                    .get(disk.caster)
                    .ok()
                    .map(|at| at.translation().xz())
            });
            if let Some(toward) = toward {
                let next = homed(here, toward, disk.speed * dt);
                transform.translation = Vec3::new(next.x, transform.translation.y, next.y);
            }
            if disk.cooldown > 0.0 {
                continue;
            }
            let here = transform.translation.xz();
            for (target, at) in heroes {
                if (at - here).length() < disk.reach + arrows::size(0) {
                    debug!("spells: {entity} of {} strikes {target}", disk.caster);
                    hits.write(fight::Hit {
                        attacker: disk.caster,
                        target,
                        share: 1.0,
                        ranged: false,
                        art: None,
                        fixed: Some(disk.damages),
                        sure: true,
                        poison: false,
                        ward: true,
                        hurled: false,
                        object: true,
                        mount: false,
                        marks: false,
                    });
                    disk.cooldown = BEAT;
                }
            }
            continue;
        }
        // The foes it found no way to lately, which it leaves be ([`UNREACHED`]).
        let unreachable: Vec<Entity> = unreached
            .keys()
            .filter(|&&(disk, _)| disk == entity)
            .map(|&(_, target)| target)
            .collect();
        let live = |target: Entity| {
            creatures
                .get(target)
                .ok()
                .filter(|(_, _, way, mind, health, _)| {
                    !unreachable.contains(&target)
                        && way.creature
                        && way.level == level
                        && mind.hostile()
                        && health.current > 0
                })
        };
        let nearest = |not: Option<Entity>| {
            creatures
                .iter()
                .filter(|(target, at, way, mind, health, _)| {
                    Some(*target) != not
                        && !unreachable.contains(target)
                        && way.creature
                        && way.level == level
                        && mind.hostile()
                        && health.current > 0
                        && (at.translation().xz() - here).length() < spells::DISK_LOOKS
                })
                .min_by(|a, b| {
                    let d = |at: &GlobalTransform| (at.translation().xz() - here).length();
                    d(a.1).total_cmp(&d(b.1))
                })
                .map(|(target, ..)| target)
        };
        if disk.target.and_then(live).is_none() {
            disk.target = nearest(None);
        }
        let goal = disk.target.and_then(live).map(|(target, ..)| target);
        let toward = match goal {
            Some(target) => casters.get(target).ok().map(|at| at.translation().xz()),
            None => casters
                .get(disk.caster)
                .ok()
                .map(|at| at.translation().xz()),
        };
        match disk.flight {
            Flight::Soul { heading, turn } => {
                let whom = goal.unwrap_or(disk.caster);
                let neck = crate::making::bone(whom, &SOUL_AIM, &children, (&bones, &worn))
                    .or_else(|| casters.get(whom).ok().map(GlobalTransform::translation));
                if let Some(mut point) = neck {
                    if goal.is_none() {
                        // Along each of the frame's axes on the ground, its height kept.
                        let mut jitter =
                            || fight_seconds(dice.0.below(0x8000)) / 32_767.0 * 100.0 - 50.0;
                        let (x, y) = (jitter(), jitter());
                        point += crate::iso::flight([x, y]);
                    }
                    let (turned, step) = homing(
                        heading,
                        point - transform.translation,
                        |angle| angle.min(turn * dt),
                        disk.speed * dt,
                    );
                    transform.translation += step;
                    disk.flight = Flight::Soul {
                        heading: turned,
                        turn,
                    };
                }
            }
            Flight::HellDisk { heading } => {
                let at = |whom: Entity| casters.get(whom).ok().map(GlobalTransform::translation);
                let neck = |whom: Entity| {
                    crate::making::bone(whom, &[arrows::NECK], &children, (&bones, &worn))
                        .or_else(|| at(whom))
                };
                let aim = match goal {
                    Some(target) => neck(target),
                    None => neck(disk.caster)
                        .map(|neck| neck + Vec3::Y * spells::DISK_HOVERS * crate::iso::MODEL_SCALE),
                };
                if let Some(aim) = aim {
                    // Round what blocks the line to it, by a way over the cells it may pass; a
                    // foe that no way reaches is left for another, and with no way to its caster
                    // it flies straight on, as the original's does (#4330).
                    let whom = goal.unwrap_or(disk.caster);
                    let toward = match unreached.entry((entity, whom)) {
                        std::collections::hash_map::Entry::Occupied(_) => aim,
                        std::collections::hash_map::Entry::Vacant(left) => {
                            disk_way(transform.translation, aim, |cell| {
                                heights.passes(cell, level)
                            })
                            .unwrap_or_else(|| {
                                debug!("spells: {entity} finds no way to {whom}");
                                left.insert(UNREACHED);
                                aim
                            })
                        }
                    };
                    let heading = hell_disk(
                        &mut transform,
                        heading,
                        (toward, goal.is_none() && toward == aim),
                        (disk.speed, dt),
                        level,
                        &heights,
                    );
                    disk.flight = Flight::HellDisk { heading };
                }
            }
            Flight::Homes => {
                if let Some(toward) = toward {
                    let next = homed(here, toward, disk.speed * dt);
                    transform.translation = Vec3::new(next.x, transform.translation.y, next.y);
                }
            }
        }
        if disk.cooldown > 0.0 {
            continue;
        }
        let here = transform.translation.xz();
        let touched: Vec<Entity> = creatures
            .iter()
            .filter(|(_, at, way, mind, health, size)| {
                way.creature
                    && way.level == level
                    && mind.hostile()
                    && health.current > 0
                    && (at.translation().xz() - here).length()
                        < disk.reach + size.map_or(arrows::size(0), |size| size.0)
            })
            .map(|(target, ..)| target)
            .take(if disk.all { usize::MAX } else { 1 })
            .collect();
        let Some(&struck) = touched.first() else {
            continue;
        };
        for &target in &touched {
            debug!("spells: {entity} strikes {target} for {:?}", disk.damages);
            hits.write(fight::Hit {
                attacker: disk.caster,
                target,
                share: 1.0,
                ranged: false,
                art: None,
                fixed: Some(disk.damages),
                sure: true,
                poison: false,
                ward: true,
                hurled: false,
                object: true,
                mount: false,
                marks: false,
            });
        }
        disk.cooldown = BEAT;
        disk.last = Some(struck);
        disk.target = nearest(Some(struck)).or(Some(struck));
    }
}

/// The purgatory's place on the ground after it homes from `here` toward `toward` by `travel` of
/// the effects' frame, never past it: its speed and its line are the frame's, which its flight
/// brings to the ground (`0x5A780B` to `0x5A79D0`; docs/re/effects.md, "The frames of the offsets
/// about a point"), so that it goes 1.516 times as far across the screen as along a world axis
/// and 1.356 times as far up or down it.
fn homed(here: Vec2, toward: Vec2, travel: f32) -> Vec2 {
    let line = in_frame(toward - here);
    let length = line.length();
    if length <= travel {
        return toward;
    }
    here + crate::iso::flight((line / length * travel).into()).xz()
}

/// Ends each purgatory at once at a cell that it may not pass, after its move and its strikes,
/// the hero's and a creature's (`0x5A7B7F`, `0x636D20`): its look goes with it, its flames too
/// (`purgatories::Quenched`).
fn quench(
    mut commands: Commands,
    heights: Res<crate::terrain::Heights>,
    disks: Query<(Entity, &Disk, &Transform)>,
    mut quenched: MessageWriter<crate::purgatories::Quenched>,
) {
    for (entity, disk, transform) in &disks {
        let at = transform.translation;
        if disk.flight == Flight::Homes
            && disk.left > 0.0
            && !heights.passes(crate::paths::cell_of(at.x, at.z), disk.level)
        {
            debug!("spells: the purgatory {entity} ends at a cell that it may not pass");
            quenched.write(crate::purgatories::Quenched(entity));
            commands.entity(entity).despawn();
        }
    }
}

/// A meteor's sounds as it starts to fall (`cParticleSystem_meteor`, 823, `0x7866C0`'s state 0):
/// `MAGE_METEOREINSCHLAG02` where a coin is even, else `01`, at a rate's factor of
/// `0.4 + (rand() % 10) / 45`, rolled first.
const METEOR_SOUNDS: [u32; 2] = [2025, 2024];

/// Lands each meteor after its wait, striking once the creatures within its reach and their
/// size (`0x5ACDC6`); it sounds as it starts to fall ([`METEOR_SOUNDS`]).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn meteor(
    mut commands: Commands,
    time: Res<Time>,
    mut meteors: Query<(Entity, &mut Meteor, &mut Transform, &mut Visibility)>,
    creatures: Query<
        (
            Entity,
            &GlobalTransform,
            &InTheWay,
            &ai::Mind,
            &Health,
            Option<&arrows::Size>,
        ),
        (Without<Body>, Without<Meteor>, Without<Dies>),
    >,
    heroes: Query<(Entity, &GlobalTransform, &Body, &Health), (Without<Meteor>, Without<Dies>)>,
    (mut hits, mut sounds, mut dice): (
        MessageWriter<fight::Hit>,
        MessageWriter<crate::sfx::Play>,
        ResMut<Dice>,
    ),
) {
    let dt = time.delta_secs();
    for (entity, mut meteor, mut transform, mut visibility) in &mut meteors {
        meteor.lands -= dt;
        if meteor.lands > spells::METEOR_FALLS {
            continue;
        }
        if meteor.lands + dt > spells::METEOR_FALLS {
            let tenths = f32::from(u16::try_from(dice.0.below(10)).unwrap_or(0));
            let coin = usize::try_from(dice.0.below(2)).unwrap_or(0);
            sounds.write(crate::sfx::Play {
                sound: crate::sfx::Of::Id(METEOR_SOUNDS[coin]),
                at: Some(entity),
                rate: (0.4 + tenths / 45.0, crate::sfx::Roll::None),
            });
        }
        if meteor.lands > 0.0 {
            // Falling from 500 at 800 a second.
            *visibility = Visibility::Inherited;
            transform.translation =
                meteor.at + Vec3::Y * (meteor.lands / spells::METEOR_FALLS * 500.0);
            continue;
        }
        // The creatures hostile to the hero, or a creature's meteor (#1852) the hero alone.
        let centre = meteor.at.xz();
        let near = |at: &GlobalTransform, size: f32| {
            (at.translation().xz() - centre).length() < spells::METEOR_REACH + size
        };
        let struck: Vec<Entity> = if heroes.contains(meteor.caster) {
            creatures
                .iter()
                .filter(|(_, at, way, mind, health, size)| {
                    way.creature
                        && way.level == meteor.level
                        && mind.hostile()
                        && health.current > 0
                        && near(at, size.map_or(arrows::size(0), |size| size.0))
                })
                .map(|(target, ..)| target)
                .collect()
        } else {
            heroes
                .iter()
                .filter(|(_, at, body, health)| {
                    body.level() == meteor.level && health.current > 0 && near(at, arrows::size(0))
                })
                .map(|(target, ..)| target)
                .collect()
        };
        for target in struck {
            hits.write(fight::Hit {
                attacker: meteor.caster,
                target,
                share: 1.0,
                ranged: false,
                art: None,
                fixed: Some(meteor.damages),
                sure: true,
                poison: false,
                ward: true,
                hurled: false,
                object: true,
                mount: false,
                marks: false,
            });
        }
        commands.entity(entity).despawn();
    }
}

/// Starts the chain lightning of `caster`, the hero's or a creature's (#2900), at `target`: its
/// first strike as its bolt reaches it ([`chain`]), and its leaps after it, `strikes` in all with
/// the first, of `damages`, on the level `level` (`0x526CAA`).
pub(crate) fn chain_lightning(
    commands: &mut Commands,
    (caster, target): (Entity, Entity),
    strikes: u32,
    damages: [f32; 4],
    level: Level,
) {
    commands.spawn((
        Chain {
            caster,
            last: caster,
            first: Some(target),
            left: strikes,
            damages,
            level,
            leaps: 0.0,
        },
        DespawnOnExit(AppState::InGame),
    ));
}

/// Strikes each chain lightning's target, its first at once and then, after each wait, the
/// nearest of its caster's foes within its look of the last it struck, the last aside, while
/// strikes are left (`0x526CAA`, `0x5B46CA`): the hero's, the creatures hostile to the hero; a
/// creature's, the creatures hostile to it and the hero where it is hostile to the hero
/// (`0x548F30`, #2900), so that it may come back to the hero from a follower of hers; a
/// creature's whose caster is gone ends. Each strike's bolt (`chain_bolts`) runs from the last's
/// hand to the target's, each of its segments' starts tested on the chain's level
/// (`particles::ChainBolt::laid`, `0x636A60`): at the first that may not be passed it ends, laid
/// up to there, with no strike and no leap on (#3158).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn chain(
    mut commands: Commands,
    (time, heights): (Res<Time>, Res<crate::terrain::Heights>),
    mut chains: Query<(Entity, &mut Chain)>,
    creatures: Query<
        (Entity, &GlobalTransform, &InTheWay, &ai::Mind, &Health),
        (Without<Body>, Without<Dies>),
    >,
    heroes: Query<(Entity, &GlobalTransform, &Body, &Health)>,
    (minds, places, hands): (
        Query<&ai::Mind>,
        Query<&GlobalTransform>,
        crate::chain_bolts::Hands,
    ),
    mut hits: MessageWriter<fight::Hit>,
) {
    let dt = time.delta_secs();
    for (entity, mut chain) in &mut chains {
        chain.leaps -= dt;
        if chain.leaps > 0.0 {
            continue;
        }
        let first = chain.first.take();
        let Ok(from) = places.get(chain.last).map(GlobalTransform::translation) else {
            commands.entity(entity).despawn();
            continue;
        };
        let by_hero = heroes.contains(chain.caster);
        let caster = minds.get(chain.caster).ok();
        if !by_hero && caster.is_none() {
            commands.entity(entity).despawn();
            continue;
        }
        let near = |at: &GlobalTransform| {
            let d = (at.translation() - from).xz().length();
            (d < spells::CHAIN_LOOKS).then_some(d)
        };
        let foes = creatures
            .iter()
            .filter(|(target, _, way, mind, health)| {
                *target != chain.last
                    && *target != chain.caster
                    && way.creature
                    && way.level == chain.level
                    && health.current > 0
                    && caster.map_or_else(|| mind.hostile(), |caster| caster.hostile_to(mind))
            })
            .filter_map(|(target, at, ..)| Some((target, near(at)?)));
        let hero = heroes
            .iter()
            .filter(|(hero, _, body, health)| {
                *hero != chain.last
                    && caster.is_some_and(|caster| caster.hostile())
                    && body.level() == chain.level
                    && health.current > 0
            })
            .filter_map(|(hero, at, ..)| Some((hero, near(at)?)));
        let next = match first {
            Some(first) => places.contains(first).then_some(first),
            None => foes
                .chain(hero)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(target, _)| target),
        };
        let Some(target) = (chain.left > 0).then_some(next).flatten() else {
            commands.entity(entity).despawn();
            continue;
        };
        let (Some(start), Some(end)) = (hands.of(chain.last), hands.of(target)) else {
            commands.entity(entity).despawn();
            continue;
        };
        let s = crate::iso::MODEL_SCALE;
        let along = (end - start).normalize_or(Vec3::X);
        let laid = ChainBolt::laid((end - start).length() / s, |at| {
            let at = start + along * at * s;
            heights.passes(crate::paths::cell_of(at.x, at.z), chain.level)
        });
        crate::chain_bolts::bolt(&mut commands, (start, end), laid);
        if let Some(kept) = laid {
            debug!("spells: the chain lightning to {target} ends at a cell after {kept} segments");
            commands.entity(entity).despawn();
            continue;
        }
        debug!("spells: the chain lightning strikes {target}");
        hits.write(fight::Hit {
            attacker: chain.caster,
            target,
            share: 1.0,
            ranged: false,
            art: None,
            fixed: Some(chain.damages),
            sure: true,
            poison: false,
            ward: true,
            hurled: false,
            object: true,
            mount: false,
            marks: false,
        });
        chain.last = target;
        chain.left -= 1;
        chain.leaps = spells::CHAIN_LEAPS;
    }
}

/// Turns each flame of the fire spiral about its centre, its radius growing, and strikes the
/// creatures it touches once a second (`0x5A6B1E`, `0x5ACB9C`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn spiral(
    mut commands: Commands,
    time: Res<Time>,
    mut flames: Query<(Entity, &mut Flame, &mut Transform)>,
    creatures: Query<
        (
            Entity,
            &GlobalTransform,
            &InTheWay,
            &ai::Mind,
            &Health,
            Option<&arrows::Size>,
        ),
        (Without<Body>, Without<Flame>, Without<Dies>),
    >,
    mut hits: MessageWriter<fight::Hit>,
) {
    let dt = time.delta_secs();
    for (entity, mut flame, mut transform) in &mut flames {
        flame.left -= dt;
        if flame.left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        flame.angle += spells::SPIRAL_TURNS * dt;
        flame.grows = (flame.grows + spells::SPIRAL_GROWS * dt).min(spells::SPIRAL_MOST);
        let radius = spells::spiral_radius(flame.grows, flame.angle);
        let at = flame.angle
            + std::f32::consts::TAU * f32::from(flame.index) / f32::from(spells::SPIRAL_FLAMES);
        // At `(−r·sin θ, r·cos θ)` in the effects' frame about its centre, which its flight takes
        // to the ground, the first flame toward the viewer (`0x7CBB00` at `0x5A6B1E` to
        // `0x5A6C00`, `0x5AA330`; docs/re/effects.md, "The fire spiral").
        let place = flame.centre + crate::iso::flight([-radius * at.sin(), radius * at.cos()]);
        transform.translation = place.with_y(transform.translation.y);
        flame.cooldown = (flame.cooldown - dt).max(0.0);
        if flame.cooldown > 0.0 {
            continue;
        }
        let mut struck = false;
        for (target, at, way, mind, health, size) in &creatures {
            if way.creature
                && way.level == flame.level
                && mind.hostile()
                && health.current > 0
                && (at.translation() - place).xz().length()
                    < spells::SPIRAL_REACH + size.map_or(arrows::size(0), |size| size.0)
            {
                hits.write(fight::Hit {
                    attacker: flame.caster,
                    target,
                    share: 1.0,
                    ranged: false,
                    art: None,
                    fixed: Some(flame.damages),
                    sure: true,
                    poison: false,
                    ward: true,
                    hurled: false,
                    object: true,
                    mount: false,
                    marks: false,
                });
                struck = true;
            }
        }
        if struck {
            flame.cooldown = BEAT;
        }
    }
}

/// Counts each banishing circle down, and sends away anew each hostile creature on its level at
/// each cell it steps onto within one, whatever its level or rank (a creature's step, `0x5941A0`,
/// `0x597D73`); each banished creature leaves its fight and runs 700 beyond its place away from
/// the circle's centre (`0x539F60`, `opensacred_rules::spells::banished_to`), where it comes on
/// again as it will.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn banish(
    mut commands: Commands,
    time: Res<Time>,
    mut cells: Local<std::collections::HashMap<Entity, (i32, i32)>>,
    mut zones: Query<(Entity, &mut Banishing)>,
    mut creatures: Query<
        (
            Entity,
            &Transform,
            &InTheWay,
            &mut ai::Mind,
            Option<&Banished>,
        ),
        (Without<Body>, Without<Dies>),
    >,
) {
    let dt = time.delta_secs();
    if zones.is_empty() {
        cells.clear();
    }
    // A hostile creature's step onto another cell within a zone sends it away anew and makes the
    // fear's symbol at its feet (`0x597206` to `0x597216`, `0x597D73`, `0x597D87`).
    for (creature, at, way, mind, _) in creatures.iter().filter(|_| !zones.is_empty()) {
        let cell = crate::paths::cell_of(at.translation.x, at.translation.z);
        let moved = cells
            .insert(creature, cell)
            .is_some_and(|last| last != cell);
        if !moved || !mind.hostile() {
            continue;
        }
        if let Some((_, zone)) = zones
            .iter()
            .find(|(_, zone)| way.level == zone.level && inside(zone, at.translation))
        {
            commands.spawn(fear(creature));
            commands
                .entity(creature)
                .insert(Banished { from: zone.centre });
        }
    }
    for (entity, mut zone) in &mut zones {
        zone.left -= dt;
        if zone.left <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
    for (creature, at, way, mut mind, banished) in &mut creatures {
        let Some(banished) = banished else {
            continue;
        };
        let here = at.translation;
        let [x, z] = spells::banished_to([here.x, here.z], [banished.from.x, banished.from.z]);
        debug!("spells: {creature} is banished to {x:.0},{z:.0}");
        mind.called_off();
        commands
            .entity(creature)
            .remove::<(Banished, crate::npcs::Strikes)>()
            .insert(crate::npcs::Walk::run(
                Vec3::new(x, here.y, z),
                way.level,
                mind.run,
            ));
    }
}

/// The fear's symbol at the feet of the creature `bearer` that the banishing circle takes, as it
/// follows it and fades (the object 864 of the event's `+0x3C` 16; docs/re/arts.md, "The Mage's
/// other spells").
fn fear(bearer: Entity) -> impl Bundle {
    crate::dark_sights::sight(crate::dark_sights::Sight {
        bearer,
        kind: opensacred_rules::particles::DarkSightKind::Fear,
        seconds: 0.0,
        bone: None,
        follows: true,
    })
}

/// `HELF_VERWANDLUNG_HIT`, which the changeling's object plays as it starts (845, `0x795E20`).
const CHANGE_SOUND: u32 = 2064;

/// Hands the foe `from` of every creature, and the hero's target, to `to`: to the changeling's
/// animal as it stands in for its creature, and back to the creature as it changes back. The
/// original's change keeps the creature's own object, so that a target held by it still names it,
/// and its followers and the creatures that fought it fight it on (the effect 20's adder,
/// `0x5848A8`; docs/re/arts.md, "The changed creature", #4089).
fn hand_foes(world: &mut World, from: Entity, to: Entity) {
    let mut minds = world.query::<&mut ai::Mind>();
    for mut mind in minds.iter_mut(world) {
        mind.hand_foe(from, to);
    }
    let mut attacks = world.query::<&mut crate::attack::Attack>();
    for mut attack in attacks.iter_mut(world) {
        attack.hand_target(from, to);
    }
}

/// Changes `original` into an `animal` for `seconds` (the effect 20's adder, `0x5848A8`): an
/// animal of its level and health where it stands, made peaceful and then standing in for it
/// ([`stand_in`]), it hidden, its mind and its place in the way kept, the foes it was and the
/// hero's target handed to the animal ([`hand_foes`]), with the changeling's sound there
/// ([`CHANGE_SOUND`]).
fn change(world: &mut World, original: Entity, animal: u32, seconds: f32) {
    let (Some(at), Some(mind), Some(way), Some(health)) = (
        world.get::<Transform>(original).map(|at| at.translation),
        world.get::<ai::Mind>(original).cloned(),
        world.get::<InTheWay>(original).copied(),
        world.get::<Health>(original).copied(),
    ) else {
        return;
    };
    let Some(heights) = world.get_resource::<crate::terrain::Heights>() else {
        return;
    };
    let floor = heights
        .floor(way.level)
        .map_or(0, |(_, floor)| i32::from(floor));
    let (x, y) = crate::paths::cell_of(at.x, at.z);
    let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
        return;
    };
    let request = crate::npcs::Spawn {
        creature: animal,
        cells: vec![(x, y)],
        floor,
        level: Some(health.level),
        rank: fight::Rank::Common,
        hostile: Some(false),
        immortal: false,
        roams: true,
    };
    let made = match world.run_system_cached_with(crate::npcs::spawn_creatures, request) {
        Ok(Ok(made)) => made,
        Ok(Err(e)) => {
            warn!("spells: {original} is not changed: {e}");
            return;
        }
        Err(e) => {
            warn!("spells: {original} is not changed: {e}");
            return;
        }
    };
    let Some(&made) = made.first() else {
        return;
    };
    info!("spells: {original} changes into {made}, a {animal}, for {seconds} s");
    // Its items are destroyed, so that it comes back without them (`0x5848A8`, #3146).
    crate::npcs::strip(world, original);
    // Its figure bursts into the changeling's sparks, falling (845, `change_sparks`).
    if let Err(e) = world.run_system_cached_with(crate::change_sparks::burst, (original, false)) {
        warn!("spells: no sparks of {original}'s change: {e}");
    }
    // The changeling's object's sound as it starts, where the creature stands
    // (`cParticleSystem_changeling`, 845, `0x795E20`: `HELF_VERWANDLUNG_HIT`).
    world.write_message(crate::sfx::PlayAt {
        sound: crate::sfx::Of::Id(CHANGE_SOUND),
        point: at,
        rate: (0.5, crate::sfx::Roll::None),
        factor: 1.0,
    });
    world.entity_mut(made).insert((
        health,
        Changeling {
            original,
            left: seconds,
        },
    ));
    hand_foes(world, original, made);
    world
        .entity_mut(original)
        .remove::<(ai::Mind, InTheWay, crate::npcs::Walk, crate::npcs::Strikes)>()
        .insert((
            Visibility::Hidden,
            Changed {
                mind: Box::new(mind),
                way,
            },
        ));
}

/// Changes each changeling's creature back once its time is out, where the animal stands with
/// the animal's health, the animal gone and the foes it was handed back ([`hand_foes`]; the
/// effect 20's taker, `0x587F6A`). One whose animal died dies there unseen and goes, its death's
/// function run: the animal's death was its kill, its drop and its body, as the original's
/// creature dies as the animal (docs/re/arts.md, "The changed creature").
fn changelings(
    mut commands: Commands,
    time: Res<Time>,
    mut animals: Query<(Entity, &mut Changeling, &Transform, &Health, Has<Dies>)>,
) {
    let dt = time.delta_secs();
    for (animal, mut changeling, at, health, dead) in &mut animals {
        changeling.left -= dt;
        if !dead && changeling.left > 0.0 {
            continue;
        }
        let (original, place, health) = (changeling.original, at.translation, *health);
        commands.entity(animal).remove::<Changeling>();
        // The animal's figure bursts into the changeling's sparks, rising, before it goes
        // (845, `0x587F91`, `change_sparks`).
        commands.run_system_cached_with(crate::change_sparks::burst, (animal, true));
        if !dead {
            commands.entity(animal).despawn();
        }
        commands.queue(move |world: &mut World| {
            let Ok(mut entity) = world.get_entity_mut(original) else {
                return;
            };
            let Some(changed) = entity.take::<Changed>() else {
                return;
            };
            info!("spells: {original} changes back, dead {dead}");
            let level = changed.way.level;
            entity.insert((
                *changed.mind,
                changed.way,
                crate::npcs::PutAt { at: place, level },
            ));
            if let Some(mut kept) = entity.get_mut::<Health>() {
                kept.current = if dead {
                    0
                } else {
                    health.current.min(kept.most)
                };
            }
            if dead {
                // No one's kill, no drop, no line, no blood and no body.
                let mut dies = Dies::unkilled();
                dies.sudden = true;
                dies.vanishes = true;
                entity.insert((dies, crate::fight::Vanishes::default()));
            } else {
                entity.insert(Visibility::Inherited);
                hand_foes(world, animal, original);
            }
        });
    }
}

/// Whether a creature of the rank `rank` is a boss (`+0x1F4` bit `0x80000`) or a champion
/// (`+0x2B8` bit `0x40`), whom the confusion, the fog and the banishing circle pass over
/// (docs/re/arts.md; #2826).
fn proof(rank: Option<&fight::Ranked>) -> bool {
    rank.is_some_and(|rank| matches!(rank.0, fight::Rank::Boss | fight::Rank::Champion))
}

/// Shares a spell of the damages `damages` that the spellproof of the value `value` on `bearer`
/// turned aside (`0x561860`, #2945): each creature hostile to the hero within
/// [`opensacred_rules::spells::SHARED_WITHIN`] of the bearer, alive and not the bearer, takes a
/// sure strike from the bearer of its share (`opensacred_rules::spells::spellproof_share`), and
/// the symbol of the spell's largest kind fades under it, placed once (the object 864 of the event
/// 1046, `dark_sights`).
pub(crate) fn share_turned(world: &mut World, bearer: Entity, damages: [f32; 4], value: f32) {
    let Some(at) = world
        .get::<GlobalTransform>(bearer)
        .map(GlobalTransform::translation)
    else {
        return;
    };
    let mut creatures =
        world.query_filtered::<(Entity, &GlobalTransform, &ai::Mind, &Health), Without<Dies>>();
    let struck: Vec<Entity> = creatures
        .iter(world)
        .filter(|&(entity, there, mind, health)| {
            entity != bearer
                && mind.hostile()
                && health.current > 0
                && (there.translation() - at).xz().length() < spells::SHARED_WITHIN
        })
        .map(|(entity, ..)| entity)
        .collect();
    let Some(share) = spells::spellproof_share(damages, value, struck.len()) else {
        return;
    };
    let symbol = opensacred_rules::particles::DarkSightKind::turned(damages);
    for target in struck {
        world.spawn(crate::dark_sights::sight(crate::dark_sights::Sight {
            bearer: target,
            kind: symbol,
            seconds: 0.0,
            bone: None,
            follows: false,
        }));
        world.write_message(fight::Hit {
            attacker: bearer,
            target,
            share: 1.0,
            ranged: false,
            art: None,
            fixed: Some(share),
            sure: true,
            poison: false,
            ward: false,
            hurled: false,
            object: false,
            mount: false,
            marks: false,
        });
    }
}

/// The direction on the ground of a fan's bolt at `angle` off the line `base` (`spells::fan`),
/// the whirlwind's and the splinters': turned in the effects' frame, as their makers turn the
/// line there (`0x5250F4` to `0x52518B`, #4076; `0x525A78` to `0x525B62`, #4228), so that the
/// fan is narrower across the screen and wider up and down it than on the ground.
pub(crate) fn fanned(base: Vec2, angle: f32) -> Vec2 {
    let turned = Vec2::from_angle(angle).rotate(in_frame(base));
    crate::iso::flight(turned.into()).xz().normalize_or(base)
}

/// The effects' frame's vector of the ground's `line` (the world's x and z), in which the makers
/// of the fans measure the distance to the aim and turn the line (`iso::in_flight`; docs/re/
/// effects.md, "The frames of the offsets about a point").
pub(crate) fn in_frame(line: Vec2) -> Vec2 {
    Vec2::from(crate::iso::in_flight(line.extend(0.0).xzy()))
}

/// Counts each ring of frost's zone down, and gives each hostile creature on its level that stands
/// in it the effect 15 keyed by the ring for 1 s, again while it stays, whose value is its time's
/// factor (`0x59F960`, `0x5941A0`, `opensacred_rules::spells::frost_slow`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn frost(
    mut commands: Commands,
    time: Res<Time>,
    mut zones: Query<(Entity, &mut Frosting)>,
    creatures: Query<
        (
            Entity,
            &Transform,
            &InTheWay,
            &ai::Mind,
            &Health,
            Option<&fight::Ranked>,
            Option<&Effects>,
        ),
        (Without<Body>, Without<Dies>),
    >,
) {
    let dt = time.delta_secs();
    for (entity, mut zone) in &mut zones {
        zone.left -= dt;
        if zone.left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        for (creature, at, way, mind, health, rank, effects) in &creatures {
            let cell = crate::paths::cell_of(at.translation.x, at.translation.z);
            let inside = spells::in_zone(cell, zone.cell);
            let slowed = effects.is_some_and(|effects| effects.holds_any(&[spells::FROST_RING]));
            if !inside || slowed || way.level != zone.level || !mind.hostile() {
                continue;
            }
            let boss = rank.is_some_and(|rank| rank.0 == fight::Rank::Boss);
            let value = spells::frost_slow(zone.spell, health.level, boss, mind.class == 10);
            let effect = Effect {
                art: u32::from(spells::FROST_RING),
                ..Effect::new(opensacred_rules::fight::TIME, value)
            };
            debug!("spells: the frost slows {creature} to {value:.2}");
            commands
                .entity(creature)
                .entry::<Effects>()
                .or_default()
                .and_modify(move |mut effects| effects.add(effect, spells::FROST_SLOWS_FOR));
        }
    }
}

/// Puts each teleporting hero at its point as its departure's sight's hold ends
/// (`teleports::Arrives`, #4079), or `teleports::LATE` past its time should that sight be gone,
/// and counts the water form down.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their components"
)]
fn teleport(
    mut commands: Commands,
    time: Res<Time>,
    mut heroes: Query<(
        Entity,
        &mut Transform,
        &mut Body,
        Option<&mut Teleporting>,
        Option<&mut Unseen>,
    )>,
    mut arrives: MessageReader<crate::teleports::Arrives>,
) {
    let dt = time.delta_secs();
    let arrived: Vec<Entity> = arrives.read().map(|arrives| arrives.0).collect();
    for (hero, mut transform, mut body, teleporting, unseen) in &mut heroes {
        if let Some(mut teleporting) = teleporting {
            teleporting.left -= dt;
            if arrived.contains(&hero) || teleporting.left <= -crate::teleports::LATE {
                debug!("spells: the hero teleports to {}", teleporting.to);
                body.teleport(&mut transform, teleporting.to);
                commands.entity(hero).remove::<Teleporting>();
            }
        }
        if let Some(mut unseen) = unseen {
            if unseen.after > 0.0 {
                unseen.after -= dt;
                // Its look as its strike ends, for the spell's seconds, then its blink (the
                // action 6's overlay of the state 1, `0x44AB44`).
                if unseen.after <= 0.0 {
                    let seconds = (unseen.left - spells::WATER_AFTER).max(0.0);
                    commands
                        .entity(hero)
                        .insert(crate::skins::Asked(crate::skins::Overlay::Water, seconds));
                }
            } else {
                unseen.left -= dt;
                if unseen.left <= 0.0 {
                    commands.entity(hero).remove::<Unseen>();
                }
            }
        }
    }
}

/// Takes each sight away after its time.
fn fade(time: Res<Time>, mut commands: Commands, mut sights: Query<(Entity, &mut Fades)>) {
    for (entity, mut fades) in &mut sights {
        fades.0 -= time.delta_secs();
        if fades.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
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
/// system's update and the action 6).
fn shield(time: Res<Time>, mut commands: Commands, mut shields: Query<(Entity, &mut Shielding)>) {
    for (bearer, mut shielding) in &mut shields {
        shielding.left -= time.delta_secs();
        if shielding.left > 0.0 {
            continue;
        }
        let given = std::mem::take(&mut shielding.effects);
        commands.entity(bearer).remove::<Shielding>();
        give(&mut commands, bearer, given);
        // Its overlay with its effects (the event `0x109`).
        if let Some((overlay, seconds)) = shielding.skin {
            commands
                .entity(bearer)
                .insert(crate::skins::Asked(overlay, seconds));
        }
    }
}

/// The spells' acts.
pub struct SpellsPlugin;

/// The hero whose set 32 keeps his spring going, its sight shown about him ([`set_spring`]).
#[derive(Component)]
struct SpringKept;

/// Set 32 at seven pieces keeps its Mage's mana spring going for as long as he wears them
/// (`+0x1FC` bit 8; `0x57AF1E`, `0x586EAF`; docs/re/sets.md, "Set 32's spring", #3634): as the set
/// is whole, the spring's sight 835 about him and, where he holds no marker, the marker 40 and the
/// spring's effect 11 at his level of the spell 31 in play, both keyed by it, or, where a spring
/// cast before the set was whole runs, that spring kept going instead, one spring at a time
/// (docs/decisions/arts.md, "Set 32's spring not doubled by a cast's", #3723); then, at every
/// frame, the marker held at a second and the spring's effect 11 at 10 s; taking a piece off ends
/// the sight, the marker and the spring at once. The spring's cast is refused meanwhile, as
/// effects keyed by it hold (`making::may_make`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their components"
)]
fn set_spring(
    mut commands: Commands,
    (arts, experience): (Option<Res<crate::arts::HeroArts>>, Res<fight::Experience>),
    mut heroes: Query<
        (
            Entity,
            &fight::Holding,
            Option<&mut Effects>,
            Has<SpringKept>,
        ),
        With<Body>,
    >,
) {
    use opensacred_rules::set_bonuses::{
        SPRING as KEY, SPRING_HELD, SPRING_MARK, SPRING_MARK_HELD, keeps_spring,
    };
    let Some(arts) = arts else {
        return;
    };
    for (entity, holding, effects, kept) in &mut heroes {
        let keeps = keeps_spring(arts.kind, holding.0.sets.creature_flags);
        let mut effects = effects;
        let marked = effects
            .as_deref()
            .is_some_and(|effects| effects.holds_keyed(SPRING_MARK, KEY));
        if keeps && !kept {
            commands.entity(entity).insert(SpringKept);
            crate::shields::show(
                &mut commands,
                crate::shields::Kind::Regen(Regen::Mana),
                entity,
                f32::MAX,
            );
            if marked {
                continue;
            }
            // A Mage who has not learnt the spell makes it at his items' bonus alone
            // (**hypothesis**, docs/re/sets.md, "Set 32's spring").
            let level = arts
                .arts
                .level_in_play(
                    SPRING,
                    opensacred_rules::arts::Creature {
                        kind: arts.kind,
                        level: experience.level,
                        player: true,
                    },
                )
                .unwrap_or(0);
            let spring = arts
                .tables
                .spells
                .iter()
                .find(|s| s.id == SPRING)
                .map(|record| spells::effects(record, level))
                .unwrap_or_default()
                .into_iter()
                .filter(|(effect, _)| effect.id == 11);
            info!("spells: set 32 keeps the Mage's spring going at the level {level}");
            let mark = Effect {
                art: KEY,
                ..Effect::new(SPRING_MARK, 0.0)
            };
            let mut given = Effects::default();
            let to = match effects.as_deref_mut() {
                Some(effects) => effects,
                None => &mut given,
            };
            to.add(mark, SPRING_MARK_HELD);
            // A spring cast before the set is whole is kept going for it, where the original adds
            // the set's own beside it (#3723).
            if !to.hold_last(11, KEY, SPRING_HELD) {
                for (effect, _) in spring {
                    to.add(effect, SPRING_HELD);
                }
            }
            if effects.is_none() {
                commands.entity(entity).insert(given);
            }
        } else if keeps {
            if let Some(effects) = effects.as_deref_mut() {
                effects.hold_last(SPRING_MARK, KEY, SPRING_MARK_HELD);
                effects.hold_last(11, KEY, SPRING_HELD);
            }
        } else if kept || marked {
            info!("spells: set 32's spring ends with a piece taken off");
            commands.entity(entity).remove::<SpringKept>();
            crate::shields::show(
                &mut commands,
                crate::shields::Kind::Regen(Regen::Mana),
                entity,
                0.0,
            );
            if let Some(effects) = effects.as_deref_mut()
                && marked
            {
                effects.remove_last(SPRING_MARK, KEY);
                effects.remove_last(11, KEY);
            }
        }
    }
}

impl Plugin for SpellsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Acts>()
            .add_observer(killed)
            .insert_resource(Dice(crate::seed::dice(64)))
            .add_systems(
                Update,
                (
                    act,
                    shield,
                    strike,
                    mine,
                    (disk, quench).chain(),
                    meteor,
                    chain,
                    spiral,
                    banish,
                    frost,
                    (stand_in, changelings).chain(),
                    (balls, pentagrams, confusions, fogs),
                    skulls,
                    teleport,
                    doom,
                    (fade, set_spring),
                )
                    .chain()
                    .after(Step::Npcs)
                    .in_set(Playing),
            );
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;
    use opensacred_rules::ways;

    use super::*;

    #[test]
    fn the_fans_turn_in_the_effects_frame() {
        // The angle on the ground of a bolt turned by 0.35 off `base`, to the same side.
        let ground = |base: Vec2| {
            let turned = fanned(base, 0.35);
            assert!(base.perp_dot(turned) > 0.0);
            base.angle_to(turned)
        };
        let across = crate::iso::right().xz().normalize();
        let up = across.perp();
        // Narrower across the screen, wider up and down it, about the same along a world axis.
        assert!((0.3..0.34).contains(&ground(across)));
        assert!((0.36..0.4).contains(&ground(up)));
        assert!((0.33..0.37).contains(&ground(Vec2::X)));
        assert_eq!(fanned(Vec2::X, 0.0), Vec2::X);
        // A line of 124.5 world units across the screen is 82.1 frame units long, the original's
        // 82.09 to the goblin of #4224; up the screen, 124.5 is 91.8 of them.
        assert!((in_frame(across * 124.5).length() - 82.1).abs() < 0.1);
        assert!((in_frame(up * 124.5).length() - 91.8).abs() < 0.1);
        // The original's splinters' directions in the frame, its line (−82.09, 0): the turn by
        // `15/82.09` toward the frame's second axis's less, up the screen.
        let line = -across;
        let first = in_frame(fanned(line, -15.0 / 82.09)).normalize();
        assert!(
            (first - Vec2::new(-0.983, 0.182)).length() < 1e-3,
            "{first}"
        );
        let last = in_frame(fanned(line, 30.0 / 82.09)).normalize();
        assert!((last - Vec2::new(-0.934, -0.357)).length() < 1e-3, "{last}");
        let down = crate::iso::fx_axes().1.xz();
        assert!(fanned(line, 30.0 / 82.09).dot(down) < 0.0);
    }

    #[test]
    fn the_purgatory_homes_at_its_speed_in_the_effects_frame() {
        let across = crate::iso::right().xz().normalize();
        let down = crate::iso::fx_axes().1.xz();
        let here = Vec2::new(1000.0, 2000.0);
        // 40 of the frame a second: 60.6 world units across the screen, as the original's 60.4
        // seen for #4224, and 54.2 up or down it.
        let a_second = |line: Vec2| (homed(here, here + line * 500.0, 40.0) - here).length();
        assert!(
            (a_second(-across) - 60.6).abs() < 0.1,
            "{}",
            a_second(-across)
        );
        assert!((a_second(down) - 54.2).abs() < 0.1, "{}", a_second(down));
        // Along its line, and never past its target.
        let toward = here + Vec2::new(300.0, -40.0);
        let next = homed(here, toward, 40.0);
        assert!((next - here).normalize().dot((toward - here).normalize()) > 0.9999);
        assert_eq!(
            homed(here, here + across * 50.0, 40.0),
            here + across * 50.0
        );
    }

    #[derive(Resource, Default)]
    struct Struck(Vec<Entity>);

    fn collect(mut hits: MessageReader<fight::Hit>, mut struck: ResMut<Struck>) {
        struck.0.extend(hits.read().map(|hit| hit.target));
    }

    /// The ground of sector (0, 0) walked on, but for the cells of the column `wall` where one is.
    fn ground(wall: Option<i32>) -> crate::terrain::Heights {
        ground_by(|x, _| Some(x) == wall)
    }

    /// One sector of flat ground whose cells that `closed` takes may not be walked on.
    fn ground_by(closed: impl Fn(i32, i32) -> bool) -> crate::terrain::Heights {
        use opensacred_data::world::{Cell, SIDE, Sector};
        let cell = |ground| Cell {
            tile: 0,
            overlays: Vec::new(),
            heights: [0; 4],
            light: [255; 4],
            heights2: [0; 4],
            offsets: [0; 2],
            flags: 0,
            ground,
        };
        let cells = (0..SIDE * SIDE)
            .map(|k| {
                let x = i32::try_from(k % SIDE).unwrap_or(0);
                let y = i32::try_from(k / SIDE).unwrap_or(0);
                cell(if closed(x, y) { 0x41 } else { 0x40 })
            })
            .collect();
        let mut heights = crate::terrain::Heights::default();
        heights.add(&Sector {
            x: 0,
            y: 0,
            id: 0,
            liquids: [0; 2],
            cells,
            statics: Vec::new(),
            layers: Vec::new(),
            buildings: Vec::new(),
        });
        heights
    }

    /// An app that runs the chain lightnings on `heights`, collecting their strikes.
    fn chains(heights: crate::terrain::Heights) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                50,
            )))
            .insert_resource(heights)
            .init_resource::<Struck>()
            .add_message::<fight::Hit>()
            .add_systems(Update, (chain, collect).chain());
        app
    }

    #[test]
    fn a_homing_flight_turns_and_steps_in_the_effects_frame_in_three_dimensions() {
        let (right, down) = crate::iso::fx_axes();
        let in_frame_3d = |world: Vec3| Vec3::from(crate::iso::in_flight_3d(world));
        // Straight on across the screen, a step of 10 of the frame is 15.16 world units; down
        // the screen, 13.56.
        let (heading, step) = homing(right, right * 500.0, |angle| angle, 10.0);
        assert!(heading.dot(right) > 0.9999);
        assert!((step.length() - 15.16).abs() < 0.01, "{}", step.length());
        let (heading, step) = homing(down, down * 500.0, |angle| angle, 10.0);
        assert!(heading.dot(down) > 0.9999);
        assert!((step.length() - 13.56).abs() < 0.01, "{}", step.length());
        // A neck as high over the ground ahead as it is far, of the frame: turned by at most
        // 0.1 rad of the frame, the flight rises by that, its step still 10 of the frame.
        let to = (right + Vec3::Y) * 100.0;
        let (heading, step) = homing(right, to, |angle| angle.min(0.1), 10.0);
        let frame = in_frame_3d(heading).normalize();
        assert!((frame.z - 0.1_f32.sin()).abs() < 1e-3, "{frame}");
        assert!((in_frame_3d(step).length() - 10.0).abs() < 1e-3);
        assert!(step.y > 0.0);
        // Turned the whole way: along its line.
        let (heading, _) = homing(right, to, |angle| angle, 10.0);
        assert!(heading.dot(to.normalize()) > 0.999);
    }

    #[test]
    fn a_hell_disk_heads_round_a_fence_by_its_way() {
        // A fence along the column 5 from the row 0 to the row 8, open beyond.
        let fence = |x: i32, y: i32| x == 5 && (0..=8).contains(&y);
        let passes = |(x, y): crate::paths::Cell| !fence(x, y);
        let at = |x: f32, y: f32, height: f32| {
            Vec3::new(
                (x + 0.5) * crate::iso::CELL,
                height,
                (y + 0.5) * crate::iso::CELL,
            )
        };
        // A clear line: the aim itself.
        let (open, beyond) = (at(3.0, 10.0, 50.0), at(7.0, 10.0, 100.0));
        assert_eq!(disk_way(open, beyond, passes), Some(beyond));
        // Across the fence: the farthest cell of its way round by the opening that it reaches in
        // a straight line, at the aim's height.
        let (from, aim) = (at(3.0, 4.0, 50.0), at(7.0, 4.0, 100.0));
        let point = disk_way(from, aim, passes).expect("a way round");
        assert_eq!(point.y, 100.0);
        let cell = crate::paths::cell_of(point.x, point.z);
        assert!(cell.0 < 5 && cell.1 > 4, "{cell:?}");
        assert!(crate::paths::clear(from.xz(), point.xz(), passes));
        // Closed along the whole window: no way.
        assert_eq!(disk_way(from, aim, |(x, _)| x != 5), None);
        // Flown by its way, it comes round to its aim within three seconds, where the line
        // straight at it beat against the fence.
        let heights = ground_by(fence);
        let fly = |by_way: bool| {
            let mut transform = Transform::from_translation(from);
            let mut heading = Vec3::Y;
            for _ in 0..180 {
                let toward = if by_way {
                    disk_way(transform.translation, aim, |cell| {
                        heights.passes(cell, None)
                    })
                    .unwrap_or(aim)
                } else {
                    aim
                };
                heading = hell_disk(
                    &mut transform,
                    heading,
                    (toward, false),
                    (spells::DISK_SPEED, 1.0 / 60.0),
                    None,
                    &heights,
                );
            }
            (transform.translation.xz() - aim.xz()).length()
        };
        assert!(fly(true) < crate::iso::CELL, "{}", fly(true));
        assert!(fly(false) > 2.0 * crate::iso::CELL, "{}", fly(false));
    }

    #[test]
    fn a_purgatory_is_quenched_at_a_cell_that_it_may_not_pass() {
        #[derive(Resource, Default)]
        struct Seen(Vec<Entity>);
        fn seen(mut quenched: MessageReader<crate::purgatories::Quenched>, mut seen: ResMut<Seen>) {
            seen.0.extend(quenched.read().map(|quenched| quenched.0));
        }
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ground(Some(3)))
            .init_resource::<Seen>()
            .add_message::<crate::purgatories::Quenched>()
            .add_systems(Update, (quench, seen).chain());
        let disk = |flight, left| Disk {
            caster: Entity::PLACEHOLDER,
            target: None,
            last: None,
            damages: [1.0; 4],
            level: None,
            left,
            cooldown: 0.0,
            speed: spells::PURGATORY_SPEED,
            reach: spells::DISK_REACH,
            all: true,
            flight,
        };
        let at = |cell: f32| Transform::from_xyz((cell + 0.5) * crate::iso::CELL, 0.0, 30.0);
        let walled = app
            .world_mut()
            .spawn((disk(Flight::Homes, 5.0), at(3.0)))
            .id();
        let open = app
            .world_mut()
            .spawn((disk(Flight::Homes, 5.0), at(2.0)))
            .id();
        // A hell disk flies over it; one whose time ran out goes by its own system.
        let hell = app
            .world_mut()
            .spawn((disk(Flight::HellDisk { heading: Vec3::Y }, 5.0), at(3.0)))
            .id();
        let over = app
            .world_mut()
            .spawn((disk(Flight::Homes, 0.0), at(3.0)))
            .id();
        app.update();
        assert_eq!(app.world().resource::<Seen>().0, vec![walled]);
        let world = app.world();
        assert!(world.get_entity(walled).is_err());
        assert!(
            [open, hell, over]
                .iter()
                .all(|e| world.get_entity(*e).is_ok())
        );
    }

    #[test]
    fn a_heros_chain_lightning_ends_at_a_cell_that_may_not_be_passed() {
        let health = Health {
            current: 50,
            most: 50,
            level: 1,
        };
        let way = InTheWay {
            stands: ways::InTheWay {
                stops: true,
                hostile: true,
                creature: true,
            },
            level: None,
        };
        let goblin = || ai::Mind::new(Vec3::ZERO, 0x1, (true, false), None, [10.0, 20.0], (1, 10));
        let at = |x: f32| GlobalTransform::from_translation(Vec3::new(x, 0.0, 0.0));
        let chain = |caster, first| Chain {
            caster,
            last: caster,
            first: Some(first),
            left: 2,
            damages: [1.0; 4],
            level: None,
            leaps: 0.0,
        };
        // The Mage, a goblin 100 before her and another 300 off, with or without a wall of the
        // cells of the column 3 between them: with none, her chain strikes the far one and leaps
        // to the near one; with it, her first strike at the far one stops at the wall, none
        // struck, and from the near one her leap to the far one stops there too.
        for (wall, near_first, struck) in [
            (None, false, vec![1, 0]),
            (Some(3), false, vec![]),
            (Some(3), true, vec![0]),
        ] {
            let mut app = chains(ground(wall));
            let hero = app
                .world_mut()
                .spawn((at(0.0), crate::hero::Body::standing(), health))
                .id();
            let goblins =
                [100.0, 300.0].map(|x| app.world_mut().spawn((at(x), goblin(), way, health)).id());
            let first = goblins[if near_first { 0 } else { 1 }];
            app.world_mut().spawn(chain(hero, first));
            for _ in 0..20 {
                app.update();
            }
            let expected: Vec<Entity> = struck.iter().map(|&k| goblins[k]).collect();
            assert_eq!(app.world().resource::<Struck>().0, expected, "{wall:?}");
            assert!(
                app.world_mut()
                    .query::<&Chain>()
                    .iter(app.world())
                    .next()
                    .is_none()
            );
        }
    }

    #[test]
    fn a_creatures_chain_lightning_leaps_between_the_hero_and_her_follower() {
        let mut app = chains(ground(None));
        let health = Health {
            current: 50,
            most: 50,
            level: 1,
        };
        let way = InTheWay {
            stands: ways::InTheWay {
                stops: true,
                hostile: false,
                creature: true,
            },
            level: None,
        };
        let mind = |creature, side| {
            let mut mind = ai::Mind::new(
                Vec3::ZERO,
                0x1,
                (false, false),
                None,
                [10.0, 20.0],
                (creature, 10),
            );
            mind.side = side;
            mind
        };
        let at = |x: f32| GlobalTransform::from_translation(Vec3::new(x, 0.0, 0.0));
        // The god's child, of the monsters' side, beside the hero and a follower of hers of the
        // townsfolk's; another monster beside her, which its chain leaves alone.
        let caster = app
            .world_mut()
            .spawn((at(150.0), mind(145, 2), way, health))
            .id();
        let hero = app
            .world_mut()
            .spawn((at(0.0), crate::hero::Body::standing(), health))
            .id();
        let follower = app
            .world_mut()
            .spawn((at(100.0), mind(679, 3), way, health))
            .id();
        app.world_mut()
            .spawn((at(-50.0), mind(145, 2), way, health));
        // Its first strike on the hero, four to leap after.
        app.world_mut().spawn(Chain {
            caster,
            last: caster,
            first: Some(hero),
            left: 5,
            damages: [1.0; 4],
            level: None,
            leaps: 0.0,
        });
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(
            app.world().resource::<Struck>().0,
            vec![hero, follower, hero, follower, hero]
        );
        // Its caster gone, a chain ends.
        app.world_mut().resource_mut::<Struck>().0.clear();
        app.world_mut().entity_mut(caster).despawn();
        app.world_mut().spawn(Chain {
            caster,
            last: hero,
            first: None,
            left: 4,
            damages: [1.0; 4],
            level: None,
            leaps: 0.0,
        });
        app.update();
        app.update();
        assert!(app.world().resource::<Struck>().0.is_empty());
    }

    /// A hero of the creature type `kind` wearing what gives the creature's flags `flags`, with
    /// the spring's record (its effect 11 of `95 + 5·L`, its seconds `70 + 2·L`).
    fn spring_world(kind: u32, flags: u32) -> (World, Entity) {
        let mut spring = opensacred_data::tables::Spell {
            id: SPRING,
            name: 0,
            description: 0,
            short_description: 0,
            icon: String::new(),
            sprites: [0; 3],
            launch: 5,
            regeneration: [10, 2],
            effects: [[0, 0]; 13],
            values: [[0, 0]; 3],
            caps: [0; 3],
            element: 0,
            classes: 4,
            flags: 0,
        };
        spring.effects[11] = [95, 5];
        spring.values[0] = [70, 2];
        let mut world = World::new();
        world.insert_resource(crate::arts::HeroArts {
            kind,
            tables: std::sync::Arc::new(opensacred_data::tables::Arts {
                spells: vec![spring],
                weapon_arts: Vec::new(),
            }),
            ..default()
        });
        world.init_resource::<fight::Experience>();
        let holding = fight::Holding(opensacred_rules::fight::Holds {
            sets: opensacred_rules::set_bonuses::Stats {
                creature_flags: flags,
                ..default()
            },
            ..default()
        });
        let hero = world.spawn((Body::standing(), holding)).id();
        (world, hero)
    }

    fn springs(world: &World, hero: Entity) -> Vec<(u32, u32, f32, f32)> {
        world.get::<Effects>(hero).map_or_else(Vec::new, |effects| {
            effects
                .timed()
                .iter()
                .map(|timed| {
                    (
                        timed.effect.id,
                        timed.effect.art,
                        timed.effect.value,
                        timed.left,
                    )
                })
                .collect()
        })
    }

    #[test]
    fn set_32_keeps_the_mages_spring_going_until_a_piece_is_taken_off() {
        use bevy::ecs::system::RunSystemOnce;
        use opensacred_rules::set_bonuses::SPRING_FLAG;
        let (mut world, hero) = spring_world(3, SPRING_FLAG);
        world.run_system_once(set_spring).unwrap();
        // The marker for a second and the spring at the level 0, the items' bonus alone, held at
        // 10 s.
        assert_eq!(
            springs(&world, hero),
            [(40, 31, 0.0, 1.0), (11, 31, 0.95, 10.0)]
        );
        assert!(world.get::<SpringKept>(hero).is_some());
        // Held at every frame, given no second time.
        let mut effects = world.get_mut::<Effects>(hero).unwrap();
        effects.hold_last(40, 31, 0.2);
        effects.hold_last(11, 31, 3.0);
        world.run_system_once(set_spring).unwrap();
        assert_eq!(
            springs(&world, hero),
            [(40, 31, 0.0, 1.0), (11, 31, 0.95, 10.0)]
        );
        // A piece taken off ends the marker and the spring at once.
        world
            .get_mut::<fight::Holding>(hero)
            .unwrap()
            .0
            .sets
            .creature_flags = 0;
        world.run_system_once(set_spring).unwrap();
        assert_eq!(springs(&world, hero), []);
        assert!(world.get::<SpringKept>(hero).is_none());
    }

    #[test]
    fn set_32_keeps_a_cast_spring_going_rather_than_doubling_it() {
        use bevy::ecs::system::RunSystemOnce;
        use opensacred_rules::set_bonuses::SPRING_FLAG;
        let (mut world, hero) = spring_world(3, SPRING_FLAG);
        let mut cast = Effects::default();
        cast.add(
            Effect {
                art: 31,
                ..Effect::new(11, 1.2)
            },
            80.0,
        );
        world.entity_mut(hero).insert(cast);
        world.run_system_once(set_spring).unwrap();
        // The cast's held at 10 s for the set, no second spring beside it (#3723).
        assert_eq!(
            springs(&world, hero),
            [(11, 31, 1.2, 10.0), (40, 31, 0.0, 1.0)]
        );
        // A piece taken off ends the spring.
        world
            .get_mut::<fight::Holding>(hero)
            .unwrap()
            .0
            .sets
            .creature_flags = 0;
        world.run_system_once(set_spring).unwrap();
        assert_eq!(springs(&world, hero), []);
    }

    #[test]
    fn set_32_keeps_no_spring_for_another_type_nor_for_six_pieces() {
        use bevy::ecs::system::RunSystemOnce;
        use opensacred_rules::set_bonuses::SPRING_FLAG;
        for (kind, flags) in [(1, SPRING_FLAG), (3, 0)] {
            let (mut world, hero) = spring_world(kind, flags);
            world.run_system_once(set_spring).unwrap();
            assert_eq!(springs(&world, hero), []);
            assert!(world.get::<SpringKept>(hero).is_none());
        }
    }

    #[test]
    fn a_changed_creature_saved_is_changed_again_with_its_animal_by_name() {
        use crate::doings::Doings;
        use crate::names::{Id, Loading, Named, Names, NamesPlugin, Refs, mapped};
        let way = InTheWay {
            stands: ways::InTheWay {
                stops: true,
                hostile: true,
                creature: true,
            },
            level: None,
        };
        let goblin = || ai::Mind::new(Vec3::ZERO, 0x1, (true, false), None, [10.0, 20.0], (1, 10));
        let mut saved = App::new();
        saved.add_plugins(NamesPlugin);
        let original = saved
            .world_mut()
            .spawn((
                Named(Id::Placed(12)),
                Changed {
                    mind: Box::new(goblin()),
                    way,
                },
                Visibility::Hidden,
            ))
            .id();
        saved.world_mut().spawn((
            Named(Id::Born(3)),
            goblin(),
            Changeling {
                original,
                left: 7.5,
            },
        ));
        let mut refs = Refs::default();
        let doings = crate::doings::gather(saved.world_mut(), &mut refs);
        assert_eq!(
            doings.owners().collect::<Vec<_>>(),
            [Id::Placed(12), Id::Born(3)]
        );
        let text = crate::saves::text_of(&(&refs, &doings)).unwrap();
        let (refs, doings): (Refs, Doings) = ron::from_str(&text).unwrap();
        // The load makes the creature anew by its placement, as it stood, and its animal under
        // its name, at other slots.
        let mut loaded = App::new();
        loaded.add_plugins(NamesPlugin);
        loaded.world_mut().spawn_batch((0..6).map(|_| ()));
        let again = loaded
            .world_mut()
            .spawn((Named(Id::Placed(12)), goblin(), way, Visibility::Inherited))
            .id();
        let animal = loaded
            .world_mut()
            .spawn((Named(Id::Born(3)), goblin()))
            .id();
        let doings = mapped(
            doings,
            &mut Loading {
                refs: &refs,
                names: loaded.world().resource::<Names>(),
                lost: 0,
            },
        );
        assert_eq!(crate::doings::give(loaded.world_mut(), doings), (2, 0));
        let world = loaded.world();
        // Hidden, its mind and its place in the way kept for its change back.
        assert!(world.get::<ai::Mind>(again).is_none());
        assert!(world.get::<InTheWay>(again).is_none());
        assert_eq!(world.get::<Visibility>(again), Some(&Visibility::Hidden));
        assert_eq!(
            world.get::<Changed>(again).map(|changed| changed.way),
            Some(way)
        );
        assert_eq!(
            world.get::<Changeling>(animal),
            Some(&Changeling {
                original: again,
                left: 7.5,
            })
        );
    }

    #[test]
    fn a_spells_object_saved_goes_on_with_its_areas_classes_by_its_key() {
        use crate::names::{Id, Loading, Named, Names, NamesPlugin, Refs, Saving, mapped};
        let mut saved = App::new();
        saved.add_plugins(NamesPlugin);
        let mage = saved.world_mut().spawn(Named(Id::Hero)).id();
        let goblin = saved.world_mut().spawn(Named(Id::Born(2))).id();
        let gone = saved.world_mut().spawn_empty().id();
        let area = spells::area(spells::LIGHT).unwrap();
        let aura = Aura {
            caster: mage,
            follows: None,
            reach: area.reach,
            classes: area.classes,
            damages: Some([1.0; 4]),
            gives: Vec::new(),
            key: spells::LIGHT,
            level: None,
            left: 4.0,
            cooldown: 0.5,
            strikes: Strikes::About,
        };
        let at = Vec3::new(3.0, 0.0, 4.0);
        saved.world_mut().spawn((
            aura.clone(),
            Transform::from_translation(at),
            Visibility::Inherited,
            crate::hums::Hum(2031),
        ));
        let chain = Chain {
            caster: mage,
            last: goblin,
            first: None,
            left: 2,
            damages: [2.0; 4],
            level: None,
            leaps: 0.1,
        };
        saved.world_mut().spawn(chain.clone());
        // A meteor of a caster that no save names, which the load leaves out.
        saved.world_mut().spawn((
            Meteor {
                caster: gone,
                at,
                damages: [0.0; 4],
                level: None,
                lands: 1.0,
            },
            Transform::default(),
            Visibility::Hidden,
        ));
        let mut refs = Refs::default();
        let objects = saved_objects(saved.world_mut());
        let objects = mapped(
            objects,
            &mut Saving {
                world: saved.world(),
                refs: &mut refs,
            },
        );
        let text = crate::saves::text_of(&(&refs, &objects)).unwrap();
        let (refs, objects): (Refs, Vec<SavedSpellObject>) = ron::from_str(&text).unwrap();
        let mut loaded = App::new();
        loaded.add_plugins(NamesPlugin);
        loaded.world_mut().spawn_batch((0..4).map(|_| ()));
        let mage = loaded.world_mut().spawn(Named(Id::Hero)).id();
        let goblin = loaded.world_mut().spawn(Named(Id::Born(2))).id();
        let objects = mapped(
            objects,
            &mut Loading {
                refs: &refs,
                names: loaded.world().resource::<Names>(),
                lost: 0,
            },
        );
        objects_again(loaded.world_mut(), objects);
        let world = loaded.world_mut();
        let auras: Vec<_> = world
            .query::<(&Aura, &Transform, &crate::hums::Hum)>()
            .iter(world)
            .map(|(aura, place, hum)| (aura.clone(), place.translation, hum.0))
            .collect();
        assert_eq!(
            auras,
            [(
                Aura {
                    caster: mage,
                    ..aura
                },
                at,
                2031
            )]
        );
        let chains: Vec<Chain> = world.query::<&Chain>().iter(world).cloned().collect();
        assert_eq!(
            chains,
            [Chain {
                caster: mage,
                last: goblin,
                ..chain
            }]
        );
        assert_eq!(world.query::<&Meteor>().iter(world).count(), 0);
    }

    #[test]
    fn a_traps_ball_and_a_thorns_aura_saved_go_on_by_their_casters_name() {
        use crate::names::{Id, Loading, Named, Names, NamesPlugin, Refs, Saving, mapped};
        let mut saved = App::new();
        saved.add_plugins(NamesPlugin);
        let elf = saved.world_mut().spawn(Named(Id::Hero)).id();
        let ball = Ball {
            caster: elf,
            art: 1050,
            spell_level: 4,
            multipliers: [1.0; 4],
            factor: 1.2,
            from: Vec3::ZERO,
            to: Vec3::X * 300.0,
            level: None,
            s: 0.4,
            shown: true,
        };
        saved.world_mut().spawn((
            ball.clone(),
            Transform::from_xyz(120.0, 40.0, 0.0),
            Visibility::Inherited,
        ));
        let thorn = Thorn {
            stands: 2.5,
            hero: true,
        };
        saved.world_mut().spawn((
            Aura {
                caster: elf,
                follows: None,
                reach: spells::THORNS_REACH,
                classes: &[],
                damages: Some([1.0; 4]),
                gives: Vec::new(),
                key: spells::THORNS,
                level: None,
                left: 3.0,
                cooldown: 0.0,
                strikes: Strikes::About,
            },
            thorn,
            Transform::default(),
            Visibility::Inherited,
        ));
        saved.world_mut().spawn(Fog {
            cell: (10, 12),
            level: None,
            spell_level: 2,
            left: 5.0,
        });
        let mut refs = Refs::default();
        let objects = mapped(
            saved_objects(saved.world_mut()),
            &mut Saving {
                world: saved.world(),
                refs: &mut refs,
            },
        );
        let text = crate::saves::text_of(&(&refs, &objects)).unwrap();
        let (refs, objects): (Refs, Vec<SavedSpellObject>) = ron::from_str(&text).unwrap();
        let mut loaded = App::new();
        loaded.add_plugins(NamesPlugin);
        loaded.world_mut().spawn_batch((0..3).map(|_| ()));
        let elf = loaded.world_mut().spawn(Named(Id::Hero)).id();
        let objects = mapped(
            objects,
            &mut Loading {
                refs: &refs,
                names: loaded.world().resource::<Names>(),
                lost: 0,
            },
        );
        objects_again(loaded.world_mut(), objects);
        let world = loaded.world_mut();
        let balls: Vec<(Ball, Vec3)> = world
            .query::<(&Ball, &Transform)>()
            .iter(world)
            .map(|(ball, at)| (ball.clone(), at.translation))
            .collect();
        assert_eq!(
            balls,
            [(
                Ball {
                    caster: elf,
                    ..ball
                },
                Vec3::new(120.0, 40.0, 0.0)
            )]
        );
        let thorns: Vec<(Thorn, Entity)> = world
            .query::<(&Thorn, &Aura)>()
            .iter(world)
            .map(|(thorn, aura)| (*thorn, aura.caster))
            .collect();
        assert_eq!(thorns, [(thorn, elf)]);
        assert_eq!(world.query::<&Fog>().iter(world).count(), 1);
    }

    #[test]
    fn the_daemons_and_the_dwarfs_objects_saved_go_on() {
        use crate::names::{Id, Loading, Named, Names, NamesPlugin, Refs, Saving, mapped};
        let mut saved = App::new();
        saved.add_plugins(NamesPlugin);
        let hero = saved.world_mut().spawn(Named(Id::Hero)).id();
        let disk = Disk {
            caster: hero,
            target: None,
            last: None,
            damages: [1.0; 4],
            level: None,
            left: 6.0,
            cooldown: 0.0,
            speed: spells::DISK_SPEED,
            reach: spells::DISK_REACH,
            all: false,
            flight: Flight::HellDisk { heading: Vec3::Y },
        };
        saved.world_mut().spawn((
            disk.clone(),
            HellDisk,
            Transform::default(),
            Visibility::Inherited,
        ));
        let fire = DemonFire { times: (2.0, 3.0) };
        saved.world_mut().spawn((
            fire,
            Fades(2.5),
            Transform::default(),
            Visibility::Inherited,
        ));
        let sign = MineSign {
            caster: hero,
            left: 3,
            total: 5,
            cooldown: 0.2,
            damages: [4.0; 4],
            level: None,
        };
        saved
            .world_mut()
            .spawn((sign.clone(), Transform::default()));
        let mut refs = Refs::default();
        let objects = mapped(
            saved_objects(saved.world_mut()),
            &mut Saving {
                world: saved.world(),
                refs: &mut refs,
            },
        );
        let text = crate::saves::text_of(&(&refs, &objects)).unwrap();
        let (refs, objects): (Refs, Vec<SavedSpellObject>) = ron::from_str(&text).unwrap();
        let mut loaded = App::new();
        loaded.add_plugins(NamesPlugin);
        loaded.world_mut().spawn_batch((0..2).map(|_| ()));
        let hero = loaded.world_mut().spawn(Named(Id::Hero)).id();
        let objects = mapped(
            objects,
            &mut Loading {
                refs: &refs,
                names: loaded.world().resource::<Names>(),
                lost: 0,
            },
        );
        objects_again(loaded.world_mut(), objects);
        let world = loaded.world_mut();
        let disks: Vec<Disk> = world
            .query_filtered::<&Disk, With<HellDisk>>()
            .iter(world)
            .cloned()
            .collect();
        assert_eq!(
            disks,
            [Disk {
                caster: hero,
                ..disk
            }]
        );
        let fires: Vec<(DemonFire, f32)> = world
            .query::<(&DemonFire, &Fades)>()
            .iter(world)
            .map(|(fire, fades)| (*fire, fades.0))
            .collect();
        assert_eq!(fires, [(fire, 2.5)]);
        let signs: Vec<MineSign> = world.query::<&MineSign>().iter(world).cloned().collect();
        assert_eq!(
            signs,
            [MineSign {
                caster: hero,
                ..sign
            }]
        );
    }

    #[test]
    fn an_auras_look_saved_goes_with_its_aura() {
        use crate::names::{Id, Loading, Named, Names, NamesPlugin, Refs, Saving, mapped};
        let mut app = App::new();
        app.add_plugins(NamesPlugin);
        let seraphim = app.world_mut().spawn(Named(Id::Hero)).id();
        let area = spells::area(spells::HOLY_LIGHT).unwrap();
        let aura = Aura {
            caster: seraphim,
            follows: None,
            reach: area.reach,
            classes: area.classes,
            damages: Some([1.0; 4]),
            gives: Vec::new(),
            key: spells::HOLY_LIGHT,
            level: None,
            left: 6.0,
            cooldown: 0.0,
            strikes: Strikes::About,
        };
        app.world_mut().spawn((
            aura,
            crate::holy_lights::Look(8.0),
            Transform::default(),
            Visibility::Inherited,
        ));
        let mut refs = Refs::default();
        let objects = mapped(
            saved_objects(app.world_mut()),
            &mut Saving {
                world: app.world(),
                refs: &mut refs,
            },
        );
        let text = crate::saves::text_of(&(&refs, &objects)).unwrap();
        let (refs, objects): (Refs, Vec<SavedSpellObject>) = ron::from_str(&text).unwrap();
        let mut loaded = App::new();
        loaded.add_plugins(NamesPlugin);
        loaded.world_mut().spawn(Named(Id::Hero));
        let objects = mapped(
            objects,
            &mut Loading {
                refs: &refs,
                names: loaded.world().resource::<Names>(),
                lost: 0,
            },
        );
        objects_again(loaded.world_mut(), objects);
        let world = loaded.world_mut();
        let looks: Vec<f32> = world
            .query_filtered::<&crate::holy_lights::Look, With<Aura>>()
            .iter(world)
            .map(|look| look.0)
            .collect();
        assert_eq!(looks, [8.0]);
    }

    #[test]
    fn a_changelings_animal_stands_in_for_its_creature_as_the_heros_foe_once() {
        let mut app = App::new();
        app.add_systems(Update, stand_in);
        let way = InTheWay {
            stands: ways::InTheWay::object(),
            level: None,
        };
        // A goblin hidden, changed into a chicken (#4057).
        let goblin = ai::Mind::new(Vec3::ZERO, 0x1, (true, false), None, [10.0, 20.0], (76, 8));
        let side = goblin.side;
        let original = app
            .world_mut()
            .spawn((
                Changed {
                    mind: Box::new(goblin),
                    way,
                },
                fight::Worth([20, 7]),
            ))
            .id();
        let chicken = ai::Mind::new(
            Vec3::ZERO,
            0x10,
            (false, true),
            None,
            [10.0, 20.0],
            (544, 6),
        );
        let animal = app
            .world_mut()
            .spawn((
                Changeling {
                    original,
                    left: 10.0,
                },
                chicken,
                fight::Worth([1, 0]),
            ))
            .id();
        app.update();
        let world = app.world();
        let mind = world.get::<ai::Mind>(animal).expect("its mind");
        assert!(mind.hostile());
        assert_eq!((mind.side, mind.creature), (side, 544));
        assert_eq!(
            world.get::<fight::Worth>(animal),
            Some(&fight::Worth([20, 7]))
        );
        let own = world
            .get::<StandsIn>(animal)
            .and_then(|stands_in| stands_in.own);
        assert_eq!(own, Some(fight::Worth([1, 0])));
        // Once: what the play makes of its mind after stays.
        let mut mind = app
            .world_mut()
            .get_mut::<ai::Mind>(animal)
            .expect("its mind");
        mind.thinks.flags = 0x21;
        app.update();
        let mind = app.world().get::<ai::Mind>(animal).expect("its mind");
        assert_eq!(mind.flags, 0x21);
    }
}
