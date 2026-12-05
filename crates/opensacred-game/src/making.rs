//! The hero makes its combat arts (#509; docs/re/arts.md, "An art in a strike", "The arts'
//! clips"): a right click on a hostile creature makes the selected art on it, as the original's
//! does, and the console's `arts make` on the nearest. The order (`0x4FD0F0`) needs the art
//! ready and of a style whose action is read; the hero comes on to within 10 of the reach of the
//! two creatures, stops, turns to the target and plays its class's clip of the art for what it
//! holds (`opensacred_rules::arts::action`) at its attack's speed; the strikes are the rules'
//! (`arts::attacke_target`, `arts::rundum_target`, `fight::art_strike`), the first starting the
//! regeneration of every art of its kind (`arts::HeroArts::start`). A spell is cast where the
//! hero stands with the clip of its slot at its casts' speed, and acts once the share of its clip
//! still to play falls below its own (`opensacred_rules::spells`, #872): its regeneration starts
//! and `spells` carries out what it does.
//!
//! The special weapon arts (docs/re/arts.md, "The special weapon arts") are carried out in the
//! arms of `make`, by their styles (`opensacred_rules::arts::Style`), and the right button aims
//! them by their launch types (`aim`, `launch`). Here too are the hurled blades' strikes
//! (`blades`), the jumps' flights (`Leap`), the knockbacks and the throws (`Knocked`), and the
//! point of a model's bone but its worn items' (`bone`, `Worn`), which the effects' modules read.

use std::collections::HashMap;
use std::time::Duration;

use bevy::prelude::*;
use opensacred_data::tables::WeaponArt;
use opensacred_rules::arts::{
    self, ArtClip, Candidate, Creature, Reach, SaddleRate, Style, attacke_target, hardhit_point,
    held_factor, made_from, rundum_radius, rundum_target,
};
use opensacred_rules::particles::DarkSightKind;
use opensacred_rules::{minds, spells};

use crate::ai::Mind;
use crate::arts::HeroArts;
use crate::fight::{self, Combat, Experience, Health};
use crate::frame::{Control, Step, Unpaused, WorldTick};
use crate::hero::{self, ArtClipName, Body, Clips, GameSpeed};
use crate::hit_sparks::Spark;
use crate::motions::Slots;
use crate::npcs::Dies;
use crate::spawning::Rng;

/// The blend that the Daemon's 1094 gives his form's stance over its clip (its second run's
/// `0x593320` at the rate 1.0; seen, #3907).
const FORM_BLEND: f32 = 0.5;
/// The bones a `Rundum` strikes about: a weapon's effects' bone, else the right hand
/// (`0x44CA30`).
const WEAPON_BONES: [&str; 2] = ["weapon_fx01", "Weapon_fx01"];
const HAND_BONE: &str = "Bip01 R Hand";
/// The domination's object's loop (857, `cParticleSystem` at `0x79DBF0`'s start):
/// `VAMP_BEHERRSCHUNG_LOOP`.
const DOMINATION_LOOP: u32 = 2075;
/// The raising's object's sound as it starts (866, `0x79E5D0`): `VAMP_PENTA`.
const RAISE_SOUND: u32 = 2082;
/// The soulcatcher's object's loop (869 `FX_SOULCATCHER`, `0x76AA40`).
pub(crate) const SOULCATCHER_LOOP: u32 = 2068;
/// The Dark Elf's testosterone and adrenaline, whose two objects 864 (`dark_sm_hit`) loop
/// `DELF_ADRENALIN_LOOP` from their starts (`0x79503D`).
const ADRENALINE: [u16; 2] = [1047, 1048];
const ADRENALINE_LOOP: u32 = 2053;
/// The Dwarf's frenzy, whose object 1019 (`kriegsrausch`) loops `SERA_LICHTSCHILD_LOOP` from its
/// start (`0x7B65F1`), with its effect 47, fading in over a second, holding for the effect's time
/// and fading out over a second (`0x7B5F30`).
const FRENZY: u16 = 1082;
const FRENZY_EFFECT: u32 = 47;
const FRENZY_LOOP: u32 = 2040;

/// The art that the right button makes: the original's right button's slot, at a new game the
/// hero's first art whose action is read.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selected(pub Option<u16>);

/// The hero's order to make an art on a creature, or at a point on the ground (`0x4FD0F0`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Making {
    pub art: u16,
    pub target: Entity,
    /// The order's point, the walkable cell under the cursor (docs/re/arts.md, "The right
    /// button"): where an art of the launch type 3, a trap, a breath, a summoning, the panther and
    /// the dash go, and an art or a spell of no other target, whatever its target, a cast that
    /// turns to its point, faces; none where the launch test makes the hero his own target.
    pub point: Option<Vec3>,
    /// The level of a combo's step, which its executor takes instead of the art's own
    /// (`0x56ABE0`, `combos`).
    pub level: Option<u32>,
}

/// An art's action under way: its style, its clip's node and length, its hit points and how many
/// strikes it has sent, its target, the creature a `Rundum` struck last, and its strikes' level
/// and factor.
#[derive(Component, Debug, Clone)]
pub struct Playing {
    style: Style,
    node: AnimationNodeIndex,
    length: f32,
    /// How long its clip plays, in seconds, at its speed.
    seconds: f32,
    /// Its target's place as it started, a jump's point where its target is gone.
    point: Vec3,
    points: Vec<f32>,
    struck: usize,
    /// How many of its hit points a `Rundum` of a gun has fired at (#1963).
    fired: usize,
    /// The creatures that the Dwarf's `Rundum` with a gun gathered before its clip, which its
    /// second to fourth shots take in turn (`arts::gun_rundum_gathers`, #3122).
    gathered: Vec<Entity>,
    /// Whether the Dwarf's `Rundum` has started its regeneration (#3011).
    regenerated: bool,
    target: Entity,
    last: Option<Entity>,
    level: u32,
    factor: f32,
    /// Whether its clip is to play again from its start, a loaded save's art's (#3764), as the
    /// original's load plays the slot in play anew: its hits, shots and regeneration counted on,
    /// so that none acts twice.
    resume: bool,
    /// Its clip, none for a loaded save's art until its clip plays again.
    clip: Option<Handle<AnimationClip>>,
    /// The hero's graph its node lies in ([`Clips::graph_id`]).
    graph: AssetId<AnimationGraph>,
    /// How far its clip had played, in the clip's seconds, at the last frame.
    played: f32,
    /// The points of the Vampiress's dash at which her figures in red sparks stand, laid along its
    /// line as it was ordered (`arts::dash`); none for a loaded save's art.
    figures: Vec<[f32; 2]>,
    /// The world's ticks since its last act, by which an attack ordered meanwhile is taken
    /// ([`Playing::lets_go`]); none before it, for an art whose act is not marked, and for a
    /// loaded save's art.
    acted: Option<u8>,
    /// The world's ticks since the stance queued after its clip started, by which it ends
    /// (`arts::ends_after_stance`); none before.
    stance: Option<u8>,
    /// How long its first clip blends in, in seconds, until which it does not act
    /// ([`Playing::blended`]); none once that has run, for a cast, which does not wait, and for
    /// a loaded save's art, whose clip plays again with no blend.
    blend: f32,
}

/// The hero walks to the distance of the art it was ordered to make, or steps back to it from a
/// target too near, its order's state 1 (`0x4FD0F0`): at each tick of the world it makes the art
/// within 35 short of the distance to 30 beyond it, and where its walk ends (docs/re/arts.md, "The
/// order's distance", #3943). A new order takes it away ([`ordered`]).
#[derive(Component)]
struct OnTheWay;

/// The hero's order to make an art as a save keeps it (#3764): its target by its name.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedMaking {
    art: u16,
    #[serde(with = "crate::names::required")]
    target: Entity,
    point: Option<Vec3>,
    level: Option<u32>,
}

impl bevy::ecs::entity::MapEntities for SavedMaking {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.target = mapper.get_mapped(self.target);
    }
}

impl crate::doings::Saves for Making {
    type Saved = SavedMaking;

    fn saved(&self, _: &crate::doings::Moment) -> Option<SavedMaking> {
        Some(SavedMaking {
            art: self.art,
            target: self.target,
            point: self.point,
            level: self.level,
        })
    }

    fn again(saved: SavedMaking, _: &crate::doings::Moment) -> Option<Self> {
        // One at a point needs no creature: its target the hero's own entity's stand-in.
        let target =
            crate::names::found(Some(saved.target)).or(saved.point.map(|_| saved.target))?;
        Some(Self {
            art: saved.art,
            target,
            point: saved.point,
            level: saved.level,
        })
    }
}

/// An art playing as a save keeps it (#3764): its clip by its node in the hero's graph and its
/// time, what it has struck, shot, gathered and regenerated, its targets by their names.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedPlaying {
    style: Style,
    node: u32,
    length: f32,
    seconds: f32,
    point: Vec3,
    points: Vec<f32>,
    struck: usize,
    fired: usize,
    #[serde(with = "crate::names::many")]
    gathered: Vec<Entity>,
    regenerated: bool,
    #[serde(with = "crate::names::required")]
    target: Entity,
    #[serde(with = "crate::names::optional")]
    last: Option<Entity>,
    level: u32,
    factor: f32,
}

impl bevy::ecs::entity::MapEntities for SavedPlaying {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.target = mapper.get_mapped(self.target);
        self.last = self.last.map(|last| mapper.get_mapped(last));
        for gathered in &mut self.gathered {
            *gathered = mapper.get_mapped(*gathered);
        }
    }
}

impl crate::doings::Saves for Playing {
    type Saved = SavedPlaying;

    fn saved(&self, _: &crate::doings::Moment) -> Option<SavedPlaying> {
        Some(SavedPlaying {
            style: self.style,
            node: u32::try_from(self.node.index()).ok()?,
            length: self.length,
            seconds: self.seconds,
            point: self.point,
            points: self.points.clone(),
            struck: self.struck,
            fired: self.fired,
            gathered: self.gathered.clone(),
            regenerated: self.regenerated,
            target: self.target,
            last: self.last,
            level: self.level,
            factor: self.factor,
        })
    }

    fn again(saved: SavedPlaying, _: &crate::doings::Moment) -> Option<Self> {
        Some(Self {
            style: saved.style,
            node: AnimationNodeIndex::new(usize::try_from(saved.node).ok()?),
            length: saved.length,
            seconds: saved.seconds,
            point: saved.point,
            points: saved.points,
            struck: saved.struck,
            fired: saved.fired,
            gathered: saved
                .gathered
                .into_iter()
                .filter(|&entity| entity != Entity::PLACEHOLDER)
                .collect(),
            regenerated: saved.regenerated,
            target: saved.target,
            last: crate::names::found(saved.last),
            level: saved.level,
            factor: saved.factor,
            resume: true,
            clip: None,
            graph: AssetId::default(),
            played: 0.0,
            figures: Vec::new(),
            acted: None,
            stance: None,
            blend: 0.0,
        })
    }
}

impl Playing {
    /// Its target.
    pub fn target(&self) -> Entity {
        self.target
    }

    /// Whether an attack ordered while it plays is taken at this tick: at the second tick after
    /// its last act (`arts::click_taken`; docs/re/arts.md, "The click after the act", #4203).
    pub(crate) fn lets_go(&self) -> bool {
        arts::click_taken(self.acted)
    }

    /// Its clip, none for a loaded save's art until its clip plays again.
    pub(crate) fn clip(&self) -> Option<&Handle<AnimationClip>> {
        self.clip.as_ref()
    }

    /// Its last act made: the ticks after it counted from here on.
    fn act(&mut self) {
        self.acted.get_or_insert(0);
    }

    /// Whether its first clip has blended in, `done` of its clip played: until then each later
    /// run of a weapon art's executor returns at once, so that its act comes at the first run
    /// after the blend however early its point lies (its maker's `+0x241`, the slot blending in,
    /// which the animation step clears at the blend's end; the eight executors' tests from
    /// `0x4FF2D2` to `0x5194EF`; docs/re/arts.md, "The wait for the clip's blend", #4259).
    /// Once blended it waits no more, a later clip of it included.
    fn blended(&mut self, done: f32) -> bool {
        if done * self.seconds >= self.blend {
            self.blend = 0.0;
        }
        self.blend <= 0.0
    }

    /// The rate its clip plays at, its length over its seconds (the original's `+0x3E6` over 100).
    fn rate(&self) -> f32 {
        self.length / self.seconds.max(f32::EPSILON)
    }

    /// The share of its clip played on `player`, none where the clip is gone.
    pub fn done(&self, player: &AnimationPlayer) -> Option<f32> {
        player
            .animation(self.node)
            .map(|active| active.seek_time() / self.length.max(f32::EPSILON))
    }
}

/// The hero's making of its arts, which the combos' steps follow (`combos`).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Made;

/// Ends the art that `hero` makes: its order and its action taken away, the stance or the clip
/// that plays left as it is.
pub(crate) fn end_art(commands: &mut Commands, hero: Entity) {
    commands
        .entity(hero)
        .remove::<(Making, Playing, OnTheWay)>();
}

/// The dice of the hero's arts (the `Hardhit` of an attack's clip at random).
#[derive(Resource)]
struct Dice(Rng);

/// The clips of the arts' actions of a hero of type `kind` holding what is of `class`, by the
/// slots of its model, `slots`, and the hit points of the motions, `points` (`npcs::hit_points`).
pub fn clips(
    kind: u32,
    class: u8,
    slots: Option<&Slots>,
    points: &HashMap<String, Vec<f32>>,
) -> Vec<ArtClipName> {
    [
        Style::Attacke,
        Style::Rundum,
        Style::Hardhit,
        Style::Kick,
        Style::Boon,
        Style::Frenzy,
        Style::Bolts,
        Style::Glance,
        Style::Charge,
        Style::Ring,
        Style::Fan,
        Style::Flamer,
        Style::Mortar,
        Style::Cannon,
        Style::Breath,
        Style::Sweep,
        Style::Hurl,
        Style::Cast(154),
        Style::Cast(155),
        Style::Cast(156),
        Style::Cast(157),
        Style::Cast(158),
        Style::Cast(159),
        Style::Cast(160),
        Style::Cast(161),
        Style::Cast(162),
        Style::Cast(163),
        Style::Cast(164),
        // The riders' clips of the spells and, with the slots 169 and 194, of the arts from the
        // saddle (`arts::saddle_clip`, #3134).
        Style::Cast(169),
        Style::Cast(194),
        Style::Cast(197),
        Style::Cast(199),
        Style::Smite,
        Style::Blades,
        Style::Throw,
        Style::Whirl,
        Style::Jump,
        Style::Roar,
        Style::Viper,
        Style::Ward,
        Style::WardSpells,
        Style::Trap,
        Style::Form,
        Style::Panther,
        Style::Changeling,
        Style::Dash,
        Style::Backbreaker,
        Style::Bite,
        Style::Dominate,
        Style::Summon,
        Style::Raise,
        Style::MasterBite,
        Style::Bats,
        Style::Kiss,
    ]
    .into_iter()
    .filter_map(|style| {
        let action = arts::action(kind, style, class)?;
        // The slot's clip, else the one it falls back to (the Dwarf's).
        let clip = match action.clip {
            ArtClip::Slot(slot) => Some(
                slots?
                    .slot(slot)
                    .or_else(|| slots?.slot(action.fallback?))?
                    .to_owned(),
            ),
            ArtClip::Attack => None,
        };
        let floats = clip
            .as_ref()
            .and_then(|name| points.get(&name.to_ascii_uppercase()))
            .cloned()
            .unwrap_or_default();
        // A kick strikes at its class's point of its clip, not at the clip's hit points, and the
        // backbreaker at its own by what the hero holds.
        let points = if style == Style::Kick {
            arts::kick_point(kind, class).into_iter().collect()
        } else if style == Style::Backbreaker {
            vec![1.0 - arts::backbreaker_lets_go(class)]
        } else {
            arts::hit_points(&floats)
        };
        Some(ArtClipName {
            style,
            clip,
            points,
            rate: action.rate,
            fixed: action.fixed,
            halved: class == 8,
            blend: action.blend,
        })
    })
    .collect()
}

/// What a boon of `record` gives at the level in play `level` ([`Style::Boon`] and its kin): the
/// effects of `arts::boon` (1094's time `flight` times as long, set 59's), `ward`, `form` or
/// `glance` (by the factor `glance`), or the Dark Elf's 1044's by the first table's record 47
/// (`arts::soulcatcher`).
fn boon_of(
    arts: &HeroArts,
    record: &WeaponArt,
    level: u32,
    (glance, flight): (f64, f32),
) -> Option<arts::Boon> {
    arts::boon(record, level, flight)
        .or_else(|| arts::ward(record, level))
        .or_else(|| arts::form(record, level))
        .or_else(|| arts::glance(record, level, glance))
        .or_else(|| {
            let spell = arts.tables.spells.iter().find(|spell| spell.id == 47)?;
            // Its shown time, its time over the weapon arts' speed (`0x5828E0`).
            let speed = arts.speeds.weapon_arts;
            let time = arts.arts.time_of(record.id, &arts.tables);
            let shown = if speed > 0.0 { time / speed } else { time };
            (record.id == 1044).then(|| arts::soulcatcher(spell, level, shown))
        })
}

/// The launch type of `art`, a weapon art's or a spell's (`0x51D840`): 1 on an enemy, 2 on a
/// friend, 3 on the ground, 4 on the dead, 5 on itself, 0 any.
pub fn launch(arts: &HeroArts, art: u16) -> Option<u8> {
    let weapon = arts.tables.weapon_arts.iter().find(|a| a.id == art);
    weapon.map(|a| a.launch).or_else(|| {
        let spell = arts.tables.spells.iter().find(|s| s.id == art)?;
        u8::try_from(spell.launch).ok()
    })
}

/// The hero's first art whose action is read, which a new game's first art slot holds (#678,
/// `art_slots`).
pub(crate) fn first_art(arts: &HeroArts) -> Option<u16> {
    arts.arts
        .entries
        .iter()
        .find(|e| arts::style(e.art).is_some())
        .map(|e| e.art)
}

/// Whether the hero may make `art` now: it holds it, it is ready, its action is read, no effect
/// holds on it that refuses it (`effects`, `arts::refused_while`), the Vampiress's form is the
/// art's (`arts::in_form`), and it wears the cannon that its art wants (`pack`'s slot 14,
/// `arts::wants_cannon`; `0x51D840`); riding (`riding`, with a bow or a crossbow in hand or not),
/// an art that may be made on horseback alone (`HeroArts::on_horseback`; the others go to the
/// horse, whose trample they start, `trample`).
pub fn may_make(
    arts: &HeroArts,
    art: u16,
    (effects, pack, riding): (
        Option<&crate::effects::Effects>,
        Option<&crate::pickup::Pack>,
        Option<bool>,
    ),
    standing: Option<(bool, bool)>,
) -> Result<(), String> {
    if arts.arts.get(art).is_none() {
        return Err(format!("the hero holds no art {art}"));
    }
    if !arts.arts.ready(art) {
        return Err(format!("{art} is not ready"));
    }
    if arts::style(art).is_none() {
        return Err(format!("{art}'s action is not read yet"));
    }
    if effects.is_some_and(|effects| effects.holds_any(arts::refused_while(art))) {
        return Err(format!("{art}'s effects still hold"));
    }
    if !arts::in_form(art, arts.kind) {
        return Err(format!("{art} is not made in this form"));
    }
    // The Daemon's 1094 on a town's cell, his forms where he wades (`0x51D840`, #3895).
    let wading = effects.is_some_and(|effects| effects.holds_any(&[arts::FORM]));
    if standing.is_some_and(|standing| arts::refused_where(art, standing, wading)) {
        return Err(format!("{art} is refused where the hero stands"));
    }
    let cannon = pack
        .and_then(|pack| pack.worn.get(usize::from(arts::CANNON_SLOT)))
        .is_some_and(Option::is_some);
    if arts::wants_cannon(art) && !cannon {
        return Err(format!("{art} wants a cannon worn"));
    }
    if let Some(bow) = riding
        && !arts.on_horseback(art, bow)
    {
        return Err(format!("{art} is not made on horseback"));
    }
    Ok(())
}

/// Where the hero at `at` on the level `level` stands for the order's test of its arts
/// ([`may_make`], `0x51D840`): whether its cell is a structure's or a settlement's, the ground's
/// bit 0 (`0x635240`), which the inside layers' cells have not; and whether it may be walked on
/// (`0x636890`).
pub fn standing(
    heights: &crate::terrain::Heights,
    at: Vec3,
    level: crate::terrain::Level,
) -> (bool, bool) {
    let cell = crate::paths::cell_of(at.x, at.z);
    let town = level.is_none()
        && heights
            .flags(cell)
            .is_some_and(|flags| flags & crate::buildings::BUILDING_CELL != 0);
    (town, heights.walkable_at(cell, level))
}

/// Whether the mortar 1086 may be made at `point` on the level `on`, made from `here` on the level
/// `level` (`0x51D840`, its case of 1086): the point on the maker's floor (`0x6354D0` against
/// the maker's `+0x2C`, `0x449930`), and where the maker stands in a dungeon's sector (`dungeon`;
/// `0x63D260`, `0x622E20`) a straight way of cells that `walkable` takes to it (`0x4FCC80`);
/// outside one the shell flies over whatever lies between.
pub(crate) fn mortar_reaches(
    (here, level): (Vec3, crate::terrain::Level),
    (point, on): (Vec3, crate::terrain::Level),
    dungeon: bool,
    walkable: impl Fn(crate::paths::Cell) -> bool,
) -> bool {
    level == on && (!dungeon || crate::paths::straight(here.xz(), point.xz(), walkable))
}

/// Whether an art of the launch type 1 may be made at the enemy standing at `target`, made from
/// `here` on the level `level` (`0x51D840`, its case 1): a line of sight to it, the straight way's
/// test with the flyer's flag (`0x51DD7B`), else a way to its place (`0x4F7710` at `0x51DDC5`;
/// docs/re/arts.md, "The special weapon arts", #3361).
pub(crate) fn enemy_reached(
    (here, level): (Vec3, crate::terrain::Level),
    target: Vec3,
    heights: &crate::terrain::Heights,
) -> bool {
    crate::paths::straight(here.xz(), target.xz(), |cell| {
        heights.flown_onto(cell, level)
    }) || crate::ai::way_to(
        here,
        level,
        opensacred_rules::minds::Spot::new(target.x, target.z),
        heights,
    )
}

/// Whether an art of the launch type 3 may be made at `point` on the level `on`, made from `here`
/// on the level `level` (`0x51D840`, its case 3): the point on the maker's floor (`0x6354D0`
/// against `0x449930`, asked where either stands above the ground), a straight line of cells that
/// `flown` takes to it, the test with the flyer's flag, over the water and the fences
/// (`0x4FCC80`, #3358), and a cell there that `stands` takes (`0x636890`); a jump's and the
/// Daemon's charge's start too, on the maker's own floor (`0x505B6E`, `0x51B65D`).
pub(crate) fn point_reached(
    (here, level): (Vec3, crate::terrain::Level),
    (point, on): (Vec3, crate::terrain::Level),
    (flown, stands): (
        impl Fn(crate::paths::Cell) -> bool,
        impl Fn(crate::paths::Cell) -> bool,
    ),
) -> bool {
    level == on
        && crate::paths::straight(here.xz(), point.xz(), &flown)
        && stands(crate::paths::cell_of(point.x, point.z))
}

/// Whether the launch test refuses an art of the launch type 3 made from the level `level` at a
/// point on the level `on` (`0x51D840` at `0x51DEF3`, #3857): where either stands above the
/// ground, the point's floor not the maker's.
fn point_refused(level: crate::terrain::Level, on: crate::terrain::Level) -> bool {
    (level.is_some() || on.is_some()) && on != level
}

/// On a press of the right button on a hostile creature alive that the cursor picks
/// (`under_cursor`), the hero makes the selected art on it (a launch on an enemy, the type 1), its
/// attack ending; with the art not ready it walks to the creature's place instead, as the
/// original's handler of the order takes it (about `0x52FE40`, docs/re/arts.md, "The right
/// button", #654), and with Ctrl held does nothing, the walk to himself that the original's then
/// posts doing nothing (`0x52FE9D`, seen, #3434). A press of the left button ends an order not yet
/// under way.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments, its queries with their filters"
)]
pub(crate) fn aim(
    mut commands: Commands,
    (buttons, keys): (Res<ButtonInput<MouseButton>>, crate::controls::Keys),
    (pointer, under, heights, buildings): (
        Res<crate::hud::Pointer>,
        Res<crate::under_cursor::UnderCursor>,
        Option<Res<crate::terrain::Heights>>,
        Option<Res<crate::buildings::Buildings>>,
    ),
    camera: Single<(&Camera, &GlobalTransform), crate::iso::Eye<With<Camera>>>,
    (selected, arts, pack, mut tramples): (
        Res<Selected>,
        Option<Res<HeroArts>>,
        Option<Res<crate::pickup::Pack>>,
        MessageWriter<crate::trample::Start>,
    ),
    (creatures, corpses, ranks, experience, followers, ways): (
        Query<(Entity, &GlobalTransform, &Mind, &Health), Without<Dies>>,
        Query<(Entity, &GlobalTransform), With<crate::npcs::Corpse>>,
        Query<&fight::Ranked>,
        Option<Res<fight::Experience>>,
        Query<(&crate::followers::Follower, Option<&crate::crowd::InTheWay>)>,
        Query<&crate::crowd::InTheWay>,
    ),
    mut heroes: Query<
        (
            Entity,
            &GlobalTransform,
            &mut Body,
            Has<Playing>,
            Option<&crate::effects::Effects>,
            Option<&crate::riding::Seat>,
            Option<&fight::Holding>,
        ),
        (
            Without<Dies>,
            Without<fight::Downed>,
            Without<fight::Pushed>,
        ),
    >,
) {
    if buttons.just_pressed(MouseButton::Left) {
        for (hero, _, _, playing, ..) in &heroes {
            if !playing {
                commands.entity(hero).remove::<Making>();
            }
        }
    }
    if !buttons.just_pressed(MouseButton::Right) {
        return;
    }
    let (Some(cursor), Some(art), Some(arts)) = (pointer.0, selected.0, arts) else {
        return;
    };
    // A combo on the right button is the combos' to run (`combos`, #1531).
    if crate::combos::is_combo(art) {
        return;
    }
    let (camera, view) = *camera;
    let Ok(ray) = camera.viewport_to_world(view, cursor) else {
        return;
    };
    let under = under.0;
    let picked = under.and_then(|entity| {
        let (_, at, mind, health) = creatures.get(entity).ok()?;
        (mind.hostile() && health.current > 0).then(|| (entity, at.translation()))
    });
    // The dead creature under the cursor, an art of the launch type 4's (`0x51D840`, case 4).
    let dead = under
        .and_then(|entity| corpses.get(entity).ok())
        .map(|(entity, at)| (entity, at.translation()));
    let selected = art;
    for (hero, at, mut body, playing, effects, seat, holding) in &mut heroes {
        if playing {
            continue;
        }
        // The art of the hero's form for the selected one (`0x552370`).
        let art = arts::right_button(selected, arts.kind, |key| {
            effects.is_some_and(|effects| effects.holds_any(&[key]))
        });
        let launch = launch(&arts, art);
        let spell = art < 1000;
        // The right button on the hero himself, picked, makes him the target (seen: the
        // Gladiator's 1015, of the launch type 2, made on himself so, and refused on a hostile
        // creature or on the ground).
        let on_hero = under == Some(hero);
        // The order's point, the walkable cell under the cursor whatever it picks, as the hero's
        // walk takes it (`0x617BF6` to `0x617C1D`; `pick`), else where the cursor's line meets
        // the hero's height (docs/re/arts.md, "The right button").
        let along = (at.translation().y - ray.origin.y) / ray.direction.y;
        let ground = heights
            .as_deref()
            .zip(buildings.as_deref())
            .and_then(|(heights, buildings)| {
                crate::pick::pick(ray, heights, buildings, (at.translation().y, body.level()))
            })
            .map_or(ray.origin + ray.direction.as_vec3() * along, |picked| {
                picked.point
            });
        // Whether a creature alive is under the cursor, which an art of the launch type 2 that
        // is no friend's refuses.
        let over_creature =
            under.is_some_and(|entity| entity != hero && creatures.contains(entity));
        // The order's target, the place the hero walks to where the art is not ready, and its
        // point; none where the launch test makes him his own target, so that he keeps his
        // facing (`0x51D840`; docs/decisions/arts.md, "Self-made arts keep the maker's facing").
        let (target, place, point) = match (launch, on_hero, picked) {
            (Some(3), ..) => (hero, ground, Some(ground)),
            (Some(4), ..) => match dead {
                Some((corpse, place)) => (corpse, place, Some(ground)),
                None => {
                    info!("making: {art} wants a dead creature under the cursor");
                    continue;
                }
            },
            // A spell of the launch type 5 takes its caster for its target, whatever the cursor
            // is on (`0x51D840`).
            (Some(5), ..) if spell => (hero, at.translation(), Some(ground)),
            (Some(2), true, _) => (hero, at.translation(), None),
            // A follower of his alive on his floor, his friend (`0x5490B0`, #3124), but for the
            // Daemon's forms, which are his alone.
            (Some(2), false, _)
                if !arts::forms(art)
                    && let Some(friend) = under.and_then(|entity| {
                        let (_, place, _, health) = creatures.get(entity).ok()?;
                        let (follower, way) = followers.get(entity).ok()?;
                        let on_floor = way.is_none_or(|way| way.level == body.level());
                        (follower.master == hero && health.current > 0 && on_floor)
                            .then(|| (entity, place.translation()))
                    }) =>
            {
                (friend.0, friend.1, Some(ground))
            }
            (Some(2), false, _) if over_creature => {
                info!("making: {art} wants a friend, or the hero himself, under the cursor");
                continue;
            }
            // On the ground the launch test makes him its target (`0x51D840`; seen, #4046).
            (Some(2), false, _) => (hero, at.translation(), None),
            (_, true, _)
                if matches!(
                    arts::style(art),
                    Some(Style::Boon | Style::Frenzy | Style::Bolts | Style::Glance)
                ) =>
            {
                (hero, at.translation(), None)
            }
            // The dash is made at the ground under the cursor; the changeling, of the launch
            // type 0, keeps a creature under it for its target and is made where the hero
            // stands (`0x51D840`; seen, #4124).
            _ if arts::style(art) == Some(Style::Dash) => (hero, ground, Some(ground)),
            // An art of the launch type 5 over a creature is made on himself (`0x51D840`; seen,
            // #4046), and on the ground on himself toward its point.
            (Some(5), _, Some(_)) => (hero, at.translation(), None),
            (Some(5), _, None) => (hero, at.translation(), Some(ground)),
            (_, _, Some((entity, place))) => (entity, place, Some(ground)),
            // An art of the launch type 0 admits the ground under the cursor, of no target, the
            // pick of himself dropped (`0x51D840`, `0x61762A`; seen for the traps, the guns and
            // the spells, #4046).
            (Some(0), _, None) => (hero, ground, Some(ground)),
            _ => continue,
        };
        let riding = crate::riding::riding_with(seat, holding);
        // From the saddle an art that may not be made on horseback reaches the horse, whose
        // trample it starts where it may (`0x52FEEB`, `trample`).
        if let Some(bow) = riding
            && arts.arts.get(art).is_some()
            && !arts.on_horseback(art, bow)
        {
            tramples.write(crate::trample::Start);
            continue;
        }
        // The launch test's levels (`0x51D840`; docs/re/fight.md, "Across a building's levels",
        // #3857): an art or a spell on an enemy, a friend or the dead wants its target on the
        // hero's level, one at a point, where he or the point stands above the ground, the floor
        // under the cursor his own; refused, he stands, nothing played, nothing told.
        let point_level = || {
            let (Some(heights), Some(buildings)) = (heights.as_deref(), buildings.as_deref())
            else {
                return body.level();
            };
            crate::pick::pick(ray, heights, buildings, (at.translation().y, body.level()))
                .and_then(|picked| picked.level)
        };
        let other_level = match launch {
            Some(1 | 2 | 4) => {
                target != hero && ways.get(target).is_ok_and(|way| way.level != body.level())
            }
            Some(3) => point_refused(body.level(), point_level()),
            _ => false,
        };
        if other_level {
            info!("making: {art} refused at {target}, on another level");
            continue;
        }
        // An art on an enemy wants a line of sight or a way to it (`0x51DD7B`, `0x51DDC5`,
        // #3361).
        if launch == Some(1)
            && target != hero
            && heights.as_deref().is_some_and(|heights| {
                !enemy_reached((at.translation(), body.level()), place, heights)
            })
        {
            info!("making: {art} refused at {target}, no line nor way to it");
            continue;
        }
        // The stone, the cage, 19 and 36 are refused at a creature above their bound of levels
        // (`0x51D840` at `0x51D90D`, #3239).
        let hero_level = experience
            .as_deref()
            .map_or(1, |experience| experience.level);
        if spell
            && launch == Some(1)
            && target != hero
            && let Ok((_, _, mind, _)) = creatures.get(target)
            && let Some(level) = arts.arts.level_in_play(
                art,
                Creature {
                    kind: arts.kind,
                    level: hero_level,
                    player: true,
                },
            )
        {
            let boss = ranks
                .get(target)
                .is_ok_and(|rank| rank.0 == fight::Rank::Boss);
            if !opensacred_rules::spells::level_admits(art, (mind.level, boss), (hero_level, level))
            {
                info!("making: {art} refused at {target}, of a level too high");
                continue;
            }
        }
        let standing = heights
            .as_deref()
            .map(|heights| standing(heights, at.translation(), body.level()));
        match may_make(&arts, art, (effects, pack.as_deref(), riding), standing) {
            Ok(()) => {
                // A boon's target is its maker (the launch type 5, `0x51D840`).
                let target = if matches!(
                    arts::style(art),
                    Some(Style::Boon | Style::Frenzy | Style::Bolts | Style::Glance | Style::Dash)
                ) {
                    hero
                } else {
                    target
                };
                info!("making: the hero makes {art} on {target}");
                commands
                    .entity(hero)
                    .remove::<(crate::attack::Attack, crate::attack::Striking)>()
                    .insert(Making {
                        art,
                        target,
                        point,
                        level: None,
                    });
            }
            Err(_)
                if arts.arts.get(art).is_some()
                    && !arts.arts.ready(art)
                    && keys.pressed(crate::controls::Action::StrikeAtOnce) =>
            {
                info!("making: {art} is not ready: under Ctrl the hero does nothing");
            }
            Err(_) if arts.arts.get(art).is_some() && !arts.arts.ready(art) => {
                info!("making: {art} is not ready: the hero walks to {target}");
                commands
                    .entity(hero)
                    .remove::<(crate::attack::Attack, crate::attack::Striking, Making)>();
                body.send(place);
            }
            Err(why) => info!("making: {why}"),
        }
    }
}

/// The worn items' models (`npcs::WornBy`), whose nodes of their wearers' bones' names keep their
/// rest pose under their wearers, their skinned meshes following the wearers' bones (#2030).
pub(crate) type Worn<'w, 's> = Query<'w, 's, (), With<crate::npcs::WornBy>>;

/// The world point of the first of `names` among `root`'s descendants, but its worn items'
/// ([`Worn`]).
pub(crate) fn bone(
    root: Entity,
    names: &[&str],
    children: &Query<&Children>,
    (bones, worn): (&Query<(&Name, &GlobalTransform)>, &Worn),
) -> Option<Vec3> {
    bone_entity(root, names, children, (bones, worn))
        .and_then(|bone| bones.get(bone).ok())
        .map(|(_, at)| at.translation())
}

/// The first of `names` among `root`'s descendants, but its worn items' ([`Worn`]).
pub(crate) fn bone_entity(
    root: Entity,
    names: &[&str],
    children: &Query<&Children>,
    (bones, worn): (&Query<(&Name, &GlobalTransform)>, &Worn),
) -> Option<Entity> {
    let mut found: Option<(usize, Entity)> = None;
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if entity != root && worn.contains(entity) {
            continue;
        }
        if let Ok((name, _)) = bones.get(entity)
            && let Some(rank) = names.iter().position(|n| *n == name.as_str())
            && found.is_none_or(|(best, _)| rank < best)
        {
            found = Some((rank, entity));
        }
        if let Ok(kids) = children.get(entity) {
            stack.extend(kids.iter());
        }
    }
    found.map(|(_, bone)| bone)
}

/// The distance of `point` from the segment from `from` to `to` (`0x6226B0`).
fn segment_distance(point: Vec2, from: Vec2, to: Vec2) -> f32 {
    let line = to - from;
    let along = if line.length_squared() > f32::EPSILON {
        ((point - from).dot(line) / line.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (from + line * along - point).length()
}

/// A whole distance on the ground, as the original's integer square root gives it.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a distance on the ground, whole and positive, far below the integers' range"
)]
pub(crate) fn whole_distance(a: Vec3, b: Vec3) -> u32 {
    (a - b).xz().length().round() as u32
}

/// The hero's order (`0x4FD0F0`) and its art's action (the executors, `0x4FF0B0`, `0x5038F0`):
/// it comes on to within 10 of the reach of the two creatures, or makes it where it stands for
/// an art of the distance 0, then plays its art's clip and strikes: an `Attacke` at each of its
/// clip's hit points, on its target or the next hostile creature within the reach and 45, and
/// ends with none or after its last; a `Rundum`, the Gladiator's from 0.3 of its clip, about its
/// weapon's or its hand's bone, on the nearest creature within its radius but the one it struck
/// last, until its clip ends; a `Hardhit` once at its hit point, on its target. The Dwarf's three
/// with a gun are made where he stands, a pistol's by a line of sight, his `Attacke` striking its
/// one target at any distance and his `Rundum` its target and those it gathered in turn, a shot at
/// each hit point (#3122). The first strike, or a `Rundum`'s start, starts the regeneration. The
/// spells' casts and the special weapon arts are carried out in their styles' arms, told there.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::too_many_lines,
    reason = "a Bevy system takes its resources and queries as arguments; the order and its three \
              styles read best together"
)]
fn make(
    mut commands: Commands,
    (tick, speed, buttons, clock, rules): (
        Res<WorldTick>,
        Res<GameSpeed>,
        Res<ButtonInput<MouseButton>>,
        Option<Res<crate::daynight::Clock>>,
        Res<fight::Rules>,
    ),
    experience: Res<Experience>,
    clips: Option<Res<Clips>>,
    mut arts: Option<ResMut<HeroArts>>,
    mut dice: ResMut<Dice>,
    (animations, factors, sets, tables): (
        Res<Assets<AnimationClip>>,
        Res<crate::motions::Factors>,
        Option<Res<crate::sets::WeaponSets>>,
        Option<Res<crate::drops::Tables>>,
    ),
    mut heroes: Query<
        (
            Entity,
            &mut Transform,
            &mut Body,
            &Making,
            Option<&mut Playing>,
            Option<&Combat>,
            Option<&hero::Size>,
            Option<&fight::Holding>,
            Option<&fight::Frenzy>,
            Option<&crate::riding::Seat>,
            Option<&fight::Base>,
            Option<&crate::effects::Effects>,
            Has<OnTheWay>,
        ),
        (
            Without<Dies>,
            Without<fight::Downed>,
            Without<fight::Pushed>,
        ),
    >,
    creatures: Query<(Entity, &GlobalTransform, &Mind, &Health), (Without<Dies>, Without<Body>)>,
    children: Query<&Children>,
    bones: Query<(&Name, &GlobalTransform)>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    (mut hits, mut cries, ranks, leaps, sizes, mut launches, mut acts, corpses, ways, mut points): (
        MessageWriter<fight::Hit>,
        MessageWriter<crate::voices::BattleCry>,
        Query<&fight::Ranked>,
        Query<(), With<Leap>>,
        Query<&crate::arrows::Size>,
        MessageWriter<crate::bolts::Launch>,
        MessageWriter<crate::spells::Acts>,
        Query<(&GlobalTransform, &crate::npcs::Corpse)>,
        Query<&crate::crowd::InTheWay>,
        MessageWriter<crate::sfx::PlayAt>,
    ),
    (nearest, heights, mut fires, mut sparks, worn, mut rings, mut impacts, dungeons, wielded): (
        Res<crate::crowd::Nearest>,
        Res<crate::terrain::Heights>,
        MessageWriter<crate::sfx::Gunfire>,
        MessageWriter<Spark>,
        Worn,
        MessageWriter<crate::poison_rings::Made>,
        MessageWriter<crate::gun_fires::Impact>,
        Option<Res<crate::daynight::Dungeons>>,
        Query<(Entity, &crate::npcs::Wielded, &crate::models::OrderedWith)>,
    ),
    places: Query<&GlobalTransform>,
) {
    let (Some(clips), Some(arts)) = (clips, arts.as_mut()) else {
        return;
    };
    let by_day = clock.is_none_or(|clock| clock.phase() == crate::daynight::Phase::Day);
    for (
        hero,
        mut transform,
        mut body,
        making,
        playing,
        combat,
        size,
        holding,
        frenzy,
        seat,
        base,
        effects,
        on_the_way,
    ) in &mut heroes
    {
        // From the saddle its spells take the rider's clips and its `Hardhit` the rider's 194
        // (#2302), and its orders turn the horse with him (#4045).
        let riding = seat.is_some_and(|seat| seat.ridden().is_some());
        // The type of the horse he rides, which a shot's turn of it reads.
        let mount = seat
            .and_then(crate::riding::Seat::ridden)
            .and_then(|horse| creatures.get(horse).ok())
            .map_or(0, |(_, _, mind, _)| mind.creature);
        // How many times as long set 59 makes the Daemon's 1094 last (#3136).
        let flight_times = holding.map_or(1.0, |holding| holding.0.sets.flight_times());
        // The reach of the hero and a creature, by their sizes (`0x4DBC60`, #642).
        let size = size.map_or(minds::SIZE, |size| size.0);
        let reach = |mind: &Mind| minds::reach(size, mind.size());
        let Some((mut player, mut transitions)) =
            clips.player.and_then(|player| players.get_mut(player).ok())
        else {
            continue;
        };
        let here = transform.translation;
        let end = |commands: &mut Commands| end_art(commands, hero);
        let Some(mut playing) = playing else {
            // The order's state runs at the world's ticks alone, so that the art's clip starts
            // at the first tick after its order (`0x4FD0F0` in the creature's update at
            // `0x5398F6`; docs/re/arts.md, "At the world's ticks", #4135).
            if tick.seconds.is_none() {
                continue;
            }
            // An art made at a point wants it on the hero's floor, a straight way to it and a
            // cell there he may stand on, else it ends without its regeneration, the hero
            // standing (`0x51D840`, its case 3).
            if launch(arts, making.art) == Some(3)
                && let Some(point) = making.point
            {
                let level = body.level();
                let walkable = |cell| heights.walkable_on(cell, level);
                let flown = |cell| heights.flown_onto(cell, level);
                if !point_reached((here, level), (point, level), (flown, walkable)) {
                    info!(
                        "making: no straight way leads to {}'s point, or it may not be stood on",
                        making.art
                    );
                    body.stop();
                    end(&mut commands);
                    continue;
                }
            }
            if let Some(Style::Cast(slot)) = arts::style(making.art) {
                // A rider's cast plays its own slot (`0x522030`).
                let slot = if riding {
                    spells::riding_slot(making.art)
                } else {
                    slot
                };
                // A spell is cast where the hero stands (its order's reach not read), with the
                // clip of its slot, blended in over 0.2, at its casts' speed (`+0x3E`).
                body.stop();
                // Its target's place where it is another creature, and its point: the order's,
                // the cell under the cursor, else that place.
                let aimed = creatures
                    .get(making.target)
                    .ok()
                    .filter(|_| making.target != hero)
                    .map(|(_, at, ..)| at.translation());
                let point = making.point.or(aimed).unwrap_or(here);
                // Its cast turns him first, at once, to its target else its point, or to its
                // point, by the spell (`0x51E110`'s cases; docs/re/arts.md, "The spells' cast"),
                // from the saddle his horse with him, straight (`0x4DBC10`; seen, #4045); a spell
                // that does not turn him leaves him facing as he faced.
                let toward = match spells::turn(making.art) {
                    Some(spells::Turn::Target) => aimed.unwrap_or(point),
                    Some(spells::Turn::Point) => point,
                    None => here,
                };
                let toward = (toward - here).with_y(0.0);
                if toward.length() > f32::EPSILON {
                    transform.rotation = hero::facing(toward);
                }
                let level = making.level.or_else(|| {
                    arts.arts.level_in_play(
                        making.art,
                        Creature {
                            kind: arts.kind,
                            level: experience.level,
                            player: true,
                        },
                    )
                });
                let action = clips
                    .arts
                    .iter()
                    .find(|a| a.style == Style::Cast(slot) && a.node.is_some())
                    .or_else(|| {
                        let mut arts = clips.arts.iter();
                        arts.find(|a| a.style == Style::Cast(154) && a.node.is_some())
                    });
                let (Some(level), Some(share), Some(action)) =
                    (level, spells::share(making.art), action)
                else {
                    info!("making: the hero has no cast of {} read", making.art);
                    end(&mut commands);
                    continue;
                };
                let (Some(node), Some(clip)) = (action.node, &action.clip) else {
                    end(&mut commands);
                    continue;
                };
                let length = animations
                    .get(clip)
                    .map_or(1.0, AnimationClip::duration)
                    .max(0.01);
                let cast = combat.map_or(opensacred_rules::fight::CAST_SPEED, |combat| combat.cast);
                // Times its motion's own factor (`0x413610`, #3567), and blended in over its
                // blend, 0.2, over the casts' speed, not that factor (`0x593320` from
                // `0x521BD2`).
                let rate = cast / 100.0;
                let played = speed.0 * rate * factors.of(clip);
                let blend = Duration::from_secs_f32(arts::clip_blend(action.blend, rate));
                transitions.play(&mut player, node, blend).set_speed(played);
                // Its clip starts here: the spells' captures time their frames from this record
                // (`tools/game/arts.py`, #4285).
                info!(
                    "making: the hero casts {} at level {level} on {}",
                    making.art, making.target
                );
                commands.entity(hero).insert(Playing {
                    style: Style::Cast(slot),
                    node,
                    length,
                    seconds: length / played.max(f32::EPSILON),
                    point,
                    points: vec![1.0 - share],
                    struck: 0,
                    fired: 0,
                    gathered: Vec::new(),
                    regenerated: false,
                    target: making.target,
                    last: None,
                    level,
                    factor: 1.0,
                    resume: false,
                    clip: Some(clip.clone()),
                    graph: clips.graph_id(),
                    played: 0.0,
                    figures: Vec::new(),
                    acted: None,
                    stance: None,
                    // A spell's cast acts at its share whatever its blend (`0x522480` and
                    // `0x51D150` read no `+0x241`).
                    blend: 0.0,
                });
                continue;
            }
            let Some(record) = arts.tables.weapon_arts.iter().find(|a| a.id == making.art) else {
                end(&mut commands);
                continue;
            };
            // The awakening takes a dead creature that it may raise within 400, with a straight
            // way to it, else it ends without its regeneration (`0x513868`).
            let raises = arts::style(making.art) == Some(Style::Raise);
            // A class's own `Rundum`, `Hardhit` or `Attacke` with a bow or a crossbow in hand, not
            // a gun (#2238, #2275): the art whose shot it makes.
            let bow = [
                (arts::bow_rundum as fn(u16) -> bool, arts::BOW_RUNDUM),
                (arts::bow_hardhit, arts::BOW_HARDHIT),
                (arts::bow_attacke, arts::BOW_ATTACKE),
            ]
            .into_iter()
            .find(|(own, _)| own(making.art))
            .map(|(_, shot)| shot)
            .filter(|_| holding.is_some_and(|holding| holding.0.ranged && !holding.0.gun));
            // The class of the gun in hand of one of the Dwarf's own three (#3122), a musket's
            // as his order reads it (#3961).
            let gun = holding
                .filter(|holding| holding.0.gun && arts::dwarf_gun_art(making.art))
                .map(|holding| arts::executors_class(holding.0.class, holding.0.gun));
            if raises {
                let level = body.level();
                let takes = corpses.get(making.target).is_ok_and(|(at, corpse)| {
                    let at = at.translation();
                    arts::raises(corpse.class, corpse.creature, corpse.dialogue, false)
                        && (at - here).xz().length() <= arts::RAISES_WITHIN
                        && crate::paths::clear(here.xz(), at.xz(), |cell| {
                            heights.walkable_on(cell, level)
                        })
                });
                if !takes {
                    info!("making: {} finds no dead creature to raise", making.art);
                    end(&mut commands);
                    continue;
                }
            }
            // The mortar wants its target's place, else its point, on the hero's floor and in a
            // dungeon a straight way to it, else it ends without its regeneration, the hero
            // standing (`0x51D840`).
            if arts::style(making.art) == Some(Style::Mortar) {
                let level = body.level();
                let aimed = creatures.get(making.target).ok().map(|(_, at, ..)| {
                    let on = ways.get(making.target).map_or(level, |way| way.level);
                    (at.translation(), on)
                });
                let point = aimed.or_else(|| making.point.map(|point| (point, level)));
                let dungeon = dungeons
                    .as_deref()
                    .is_some_and(|dungeons| dungeons.holds(here.x, here.z));
                let reaches = point.is_some_and(|point| {
                    mortar_reaches((here, level), point, dungeon, |cell| {
                        heights.flown_onto(cell, level)
                    })
                });
                if !reaches {
                    info!(
                        "making: {}'s point is off the hero's floor or no straight way leads there",
                        making.art
                    );
                    body.stop();
                    end(&mut commands);
                    continue;
                }
            }
            // A boon is made where the hero stands, on itself, and the changeling there whatever
            // its target (`0x50E6C0`, #4124); any other art on its target alive, within its
            // distance.
            let changeling = arts::style(making.art) == Some(Style::Changeling);
            // The changeling's creature, at its place of this tick.
            let changelings_target = creatures
                .get(making.target)
                .ok()
                .filter(|_| changeling && making.target != hero)
                .map(|(_, at, ..)| at.translation());
            if making.target != hero && !raises && !changeling {
                // On an enemy hostile; one of the launch type 2 on a friend, which the aim
                // admitted (#3124).
                let friendly = launch(arts, making.art) == Some(2);
                let Some((target, target_reach)) = creatures
                    .get(making.target)
                    .ok()
                    .filter(|(_, _, mind, health)| {
                        (mind.hostile() || friendly) && health.current > 0
                    })
                    .map(|(_, at, mind, _)| (at.translation(), reach(mind)))
                else {
                    end(&mut commands);
                    continue;
                };
                // With a bow, the `Rundum`, the `Hardhit` and the `Attacke` are shots made where
                // the hero stands (`0x4FD0F0`); with a gun the Dwarf's own three too, a pistol's
                // only by a line of sight to the target, which the order asks again as he walks.
                let level = body.level();
                let by_gun = gun.and_then(|class| {
                    arts::gun_order_distance(class, || in_sight(here, target, level, &heights))
                });
                let distance = if bow.is_some() {
                    0
                } else if let Some(distance) = by_gun {
                    distance
                } else {
                    arts::order_distance(making.art, record.distance)
                };
                let Some((at, within)) = made_from(distance, to_f32(target_reach)) else {
                    info!("making: {}'s distance is not made yet", making.art);
                    end(&mut commands);
                    continue;
                };
                let distance = (target - here).with_y(0.0).length();
                // On the level it stands on, which the hero's way to it is tested on
                // (`0x4F8560`).
                let onto = ways.get(making.target).ok().map(|way| way.level);
                // A rider within 120 of it at the order (`0x4FE630`).
                let within = if riding { arts::RIDER_WITHIN } else { within };
                let reach = if !on_the_way {
                    arts::at_order(at, within, distance)
                } else if !body.ordered() && body.target().is_none() {
                    // Its walk over, it makes the art where it stands (`0x4FD87A`).
                    Reach::Make
                } else if tick.seconds.is_some() {
                    arts::on_the_way(at, distance)
                } else {
                    continue;
                };
                match reach {
                    Reach::Make => {}
                    Reach::Approach => {
                        body.send_to(target, onto);
                        commands.entity(hero).insert(OnTheWay);
                        continue;
                    }
                    Reach::StepBack => {
                        // The first point it may stand on, a straight walk's line leading there,
                        // the cells alone counting (`0x4EBC40`, `0x4FCC80`).
                        let floor = onto.unwrap_or(level);
                        let tries = if on_the_way {
                            arts::step_back_again([here.x, here.z], [target.x, target.z], at)
                        } else {
                            arts::step_back_points([here.x, here.z], [target.x, target.z], at)
                        };
                        let point = tries
                            .into_iter()
                            .map(|[x, z]| Vec3::new(x, here.y, z))
                            .find(|point| {
                                heights.walkable_on(crate::paths::cell_of(point.x, point.z), floor)
                                    && crate::paths::clear(here.xz(), point.xz(), |cell| {
                                        heights.walkable_on(cell, floor)
                                    })
                            });
                        match point {
                            // Backwards on foot; a rider's horse to it (**hypothesis**: not seen).
                            Some(point) => {
                                if riding {
                                    body.send_to(point, onto);
                                } else {
                                    body.send_back_to(point, onto);
                                }
                                commands.entity(hero).insert(OnTheWay);
                            }
                            // None at the order: it stops, and makes nothing (`0x54E6D0(1, 0)`).
                            None if !on_the_way => {
                                info!("making: no point to step back to for {}", making.art);
                                body.stop();
                                end(&mut commands);
                            }
                            // None on the way: it walks on to the point it had.
                            None => {}
                        }
                        continue;
                    }
                }
                debug!(
                    "making: {} made {distance:.0} from its target, its distance {at:.0}",
                    making.art
                );
                // From the saddle his order turns the horse with him by its executor, off the
                // line to its target, a shot of a bow as a shot does (`0x4DBAD0`, `0x4DBB70`;
                // docs/re/horses.md, "The mount's turns"; seen, #2908, #4045); an art of no such
                // turn keeps the pair's facing.
                let toward = (target - here).with_y(0.0);
                if !riding {
                    transform.rotation = hero::facing(toward);
                } else if let Some(turn) = bow
                    .map(|_| opensacred_rules::horses::MountTurn::Shot)
                    .or_else(|| arts::mount_turn(arts.kind, making.art, true))
                    && let Some(facing) =
                        crate::riding::mount_facing(toward, turn, (arts.kind, mount))
                {
                    transform.rotation = facing;
                }
            } else if riding {
                // From the saddle, made on no living creature, it turns the horse with him by
                // its executor to the dead one it raises, else to its point, one made on himself
                // of no point keeping the pair's facing (docs/re/horses.md, "The mount's turns",
                // #4045).
                let toward = if raises {
                    corpses
                        .get(making.target)
                        .ok()
                        .map(|(at, _)| at.translation())
                } else if changeling {
                    changelings_target.or(making.point)
                } else {
                    making.point
                };
                if let Some(toward) = toward
                    && let Some(turn) = arts::mount_turn(arts.kind, making.art, false)
                    && let Some(facing) =
                        crate::riding::mount_facing(toward - here, turn, (arts.kind, mount))
                {
                    transform.rotation = facing;
                }
            } else if arts::turns_to_point(arts.kind, making.art) {
                // Made on no living creature, it turns him on foot at once, before its clip, to the
                // dead one it raises, else to its point where his executor turns to the order's
                // point (docs/re/arts.md, "The maker's turn"); one made on himself, of no point,
                // keeps his facing (docs/decisions/arts.md, "Self-made arts keep the maker's
                // facing"). The changeling, made where she stands, turns her to its creature
                // first, else to its point (`0x5131C7` to `0x513299`, #4124).
                let toward = if raises {
                    corpses
                        .get(making.target)
                        .ok()
                        .map(|(at, _)| at.translation())
                } else if changeling {
                    changelings_target.or(making.point)
                } else {
                    making.point
                };
                if let Some(toward) = toward.map(|to| (to - here).with_y(0.0))
                    && toward.length() > f32::EPSILON
                {
                    transform.rotation = hero::facing(toward);
                }
            }
            body.stop();
            // Its clip starts in this run, or its shot or its act where it has none, as the
            // original's executor's first run plays its clip at the tick its action is set
            // (`0x4FD0F0`): the arts' captures time their frames from here (`tools/game/arts.py`,
            // #4272).
            info!("making: {} begins where the hero stands", making.art);
            // A combo's step at its own level (`0x56ABE0`).
            let (Some(style), Some(level)) = (
                arts::style(making.art),
                making.level.or_else(|| {
                    arts.arts.level_in_play(
                        making.art,
                        Creature {
                            kind: arts.kind,
                            level: experience.level,
                            player: true,
                        },
                    )
                }),
            ) else {
                end(&mut commands);
                continue;
            };
            // The backbreaker takes up a creature of its classes alone, small, and for any other
            // ends at once, without its regeneration (`0x4FF0B0` at `0x502D01`).
            if style == Style::Backbreaker
                && !creatures.get(making.target).is_ok_and(|(_, _, mind, _)| {
                    let thinks = &mind.thinks;
                    arts::backbreaker_takes(thinks.creature, thinks.class, thinks.big)
                })
            {
                info!("making: {} does not take up {}", making.art, making.target);
                end(&mut commands);
                continue;
            }
            // The hurled weapon wants a weapon in the right hand, else in the left where the
            // right is empty, and without one ends at once, without its clip and its
            // regeneration (`0x5031C6`, `0x4FF82E`; seen 2026-12-01, #4029).
            if style == Style::Throw
                && !sets
                    .as_deref()
                    .zip(tables.as_deref())
                    .is_some_and(|(sets, tables)| sets.hurls(|item| tables.category(item)))
            {
                info!("making: {} finds no weapon to hurl", making.art);
                end(&mut commands);
                continue;
            }
            // The multi-shot plays no clip: its effect at once, its regeneration, and it ends
            // (`0x50AC00` at `0x50C585`).
            if style == Style::Volley {
                let Some(record) = arts.tables.weapon_arts.iter().find(|a| a.id == making.art)
                else {
                    end(&mut commands);
                    continue;
                };
                let (effect, seconds) = arts::volley(record, level);
                info!(
                    "making: {} gives the hero {} arrows a shot for {seconds} s",
                    making.art, effect.whole
                );
                commands
                    .entity(hero)
                    .entry::<crate::effects::Effects>()
                    .or_default()
                    .and_modify(move |mut effects| effects.add(effect, seconds));
                // Its comets at her left hand for its seconds (861, `0x50C633`).
                crate::elf_sights::multi_shot(&mut commands, hero, level, seconds);
                arts.start(making.art);
                end(&mut commands);
                continue;
            }
            // The `Rundum` with a bow is the hero's shot of its arrows at its target and its
            // nearest hostiles, by 1061's factor at the art's level (#2238); the `Hardhit` its
            // ray at its target by 1062's, the `Attacke` its arrows fanned by 1063's at the level
            // of 1063 itself, which the hero may not hold (#2275).
            if let Some(shot) = bow {
                let struck = if shot == arts::BOW_ATTACKE {
                    arts.arts
                        .level_in_play(
                            shot,
                            Creature {
                                kind: arts.kind,
                                level: experience.level,
                                player: true,
                            },
                        )
                        .unwrap_or(0)
                } else {
                    level
                };
                let factor = arts
                    .tables
                    .weapon_arts
                    .iter()
                    .find(|a| a.id == shot)
                    .map_or(1.0, |record| arts::factor(record, struck));
                let special = crate::arrows::Special {
                    art: shot,
                    level: struck,
                    factor,
                    seconds: None,
                    count: if shot == arts::BOW_HARDHIT {
                        1
                    } else {
                        arts::bow_rundum_arrows(level)
                    },
                };
                info!(
                    "making: {} with a bow shoots {} at the level {level}",
                    making.art, making.target
                );
                commands
                    .entity(hero)
                    .insert(crate::attack::Attack::shot(making.target, special));
                // The `Hardhit`'s and the `Attacke`'s start of the group 0, their time to every art
                // of their kind, the Vampiress's bites and the Dark Elf's traps too (`0x5133A1`,
                // `0x50A29C`, `0x50A409`; #2995); the `Rundum`'s executor starts none, its shot
                // starts 1061's time as it looses (`arrows::loose`, `0x4DEB8C`; #3297).
                if shot != arts::BOW_RUNDUM {
                    arts.start_with(making.art, 1.0, None);
                }
                end(&mut commands);
                continue;
            }
            // A special arrow is the hero's shot at its target, of the art's own arrows, with a
            // bow or a crossbow in hand, its regeneration started; without one, nothing
            // (`0x50AC00`).
            if style == Style::Arrow {
                if holding.is_some_and(|holding| holding.0.ranged) && making.target != hero {
                    // The blades' strikes carry their own factor, and fly for a time.
                    let (seconds, factor) = if making.art == 1008 {
                        let (seconds, factor) = arts::blades(record, level);
                        (Some(seconds), factor)
                    } else {
                        (None, arts::factor(record, level))
                    };
                    let special = crate::arrows::Special {
                        art: making.art,
                        level,
                        factor,
                        seconds,
                        count: 1,
                    };
                    info!(
                        "making: {} shoots {} at the level {level}",
                        making.art, making.target
                    );
                    commands
                        .entity(hero)
                        .insert(crate::attack::Attack::shot(making.target, special));
                    arts.start(making.art);
                } else {
                    info!("making: {} wants a bow or a crossbow", making.art);
                }
                end(&mut commands);
                continue;
            }
            // With a gun the Dwarf's own three test a line of sight to their target from his floor,
            // the way of the flyer's flag, at their first run; without it he stands and the art
            // ends without its clip or its regeneration (`0x518484` to `0x51852B`).
            if gun.is_some()
                && making.target != hero
                && let Ok((_, at, ..)) = creatures.get(making.target)
                && !in_sight(here, at.translation(), body.level(), &heights)
            {
                info!("making: {} sees no line to its target", making.art);
                end(&mut commands);
                continue;
            }
            let Some(action) = clips.arts.iter().find(|a| a.style == style) else {
                info!(
                    "making: the hero has no clip of {} for its model and what it holds",
                    making.art
                );
                end(&mut commands);
                continue;
            };
            // From the saddle a `Hardhit` plays the rider's 194 at its attack speed (the Gladiator's
            // `0x4FF0B0` at `0x502B01`, the Seraphim's `0x5038F0` at `0x505EC6`, the Wood Elf's
            // `0x50AC00` at `0x50C35D`, the others' alike), at its first hit; the arts of a
            // rider's clip of their own play it, at its hit points where it has them, else at
            // the art's (`arts::saddle_clip`, #3134).
            let saddle = if !riding {
                None
            } else if style == Style::Hardhit {
                clips.riding_attack.as_ref().map(|(node, clip, fractions)| {
                    let points = vec![fractions[0]];
                    (
                        *node,
                        clip.clone(),
                        points,
                        SaddleRate::Attack,
                        arts::RIDER_BLEND,
                    )
                })
            } else {
                arts::saddle_clip(making.art).and_then(|(slot, rate)| {
                    let own = clips
                        .arts
                        .iter()
                        .find(|a| a.style == Style::Cast(slot) && a.node.is_some())?;
                    let points = if own.points.is_empty() {
                        action.points.clone()
                    } else {
                        own.points.clone()
                    };
                    Some((
                        own.node?,
                        own.clip.clone()?,
                        points,
                        rate,
                        arts::saddle_blend(slot),
                    ))
                })
            };
            // The art's clip, or one of the attack's at random for the Seraphim's `Hardhit`.
            let (node, clip, mut points) = match (action.node, &action.clip) {
                _ if let Some((node, clip, points, ..)) = &saddle => {
                    (*node, clip.clone(), points.clone())
                }
                // The Daemon's charge plays his running clip, his form's while it holds
                // (`0x5467A0(2)` at `0x51B68A`, #3887).
                _ if style == Style::Charge => {
                    let (node, clip) = clips.running(hero::soaring(effects));
                    (node, clip, action.points.clone())
                }
                (Some(node), Some(clip)) => (node, clip.clone(), action.points.clone()),
                _ => {
                    let count = u32::try_from(clips.attacks.len()).unwrap_or(0);
                    let Some((node, clip, fractions)) = usize::try_from(dice.0.below(count))
                        .ok()
                        .and_then(|index| clips.attacks.get(index))
                    else {
                        end(&mut commands);
                        continue;
                    };
                    (*node, clip.clone(), vec![fractions[0]])
                }
            };
            let length = animations
                .get(&clip)
                .map_or(1.0, AnimationClip::duration)
                .max(0.01);
            // At the attack speed, quickened by the Dwarf's frenzy (`0x584FE0`).
            let clip_speed = combat.map_or(1.0, |combat| {
                arts::quickened(combat.speed, frenzy.map_or(0.0, |frenzy| frenzy.0)) / 100.0
            });
            // The target's place, the jump's point, else the order's point; the order's point,
            // whatever the target, for the arts that go to it: the traps' ball, the breath and
            // the summoning (docs/re/arts.md, "The right button"; seen for the traps, #4046).
            let target_place = creatures
                .get(making.target)
                .ok()
                .map(|(_, at, ..)| at.translation());
            let mut point = match (style, making.point) {
                (Style::Trap | Style::Breath | Style::Summon, Some(point)) => point,
                _ => target_place.or(making.point).unwrap_or(here),
            };
            let mut rate = action.rate;
            if style == Style::Panther {
                // Its point at its reach at most, at its reach where the middle button is held,
                // where it may stand, and its clip at a rate by its reach (`0x506770` at
                // `0x509E7B`).
                let aimed = making.point.unwrap_or(point);
                let reach = arts::panther_reach(record, level);
                let [x, z] = arts::panther_point(
                    here.xz().into(),
                    aimed.xz().into(),
                    reach,
                    buttons.pressed(MouseButton::Middle),
                );
                point = Vec3::new(x, here.y, z);
                // He turned above to the order's point, or its creature, along the same line,
                // before its cell is tested, and keeps that facing through the flight (the
                // executor's block `0x509CCB` to `0x509DA9`; the flight `0x44DED0` turns no one).
                let to = crate::paths::cell_of(point.x, point.z);
                if !heights.walkable_on(to, body.level()) {
                    info!("making: the panther may not stand at its point");
                    end(&mut commands);
                    continue;
                }
                rate = arts::panther_rate(reach);
            }
            let mut figures = Vec::new();
            if style == Style::Dash {
                // A straight way to its point and a place to stand there, else it ends at once
                // (`0x5139FA`); its line ends at the first thirtieth step beyond her reach, counted
                // along its longer axis, where she may stand, else at its point (`0x50F6AD`).
                let aimed = making.point.unwrap_or(point);
                let floor = body.level();
                let walkable = |cell| heights.walkable_on(cell, floor);
                let stands = |at: Vec3| walkable(crate::paths::cell_of(at.x, at.z));
                if !stands(aimed) || !crate::paths::clear(here.xz(), aimed.xz(), walkable) {
                    info!(
                        "making: the dash's point {:?} from {:?} has no straight way or may not \
                         be stood on",
                        crate::paths::cell_of(aimed.x, aimed.z),
                        crate::paths::cell_of(here.x, here.z)
                    );
                    end(&mut commands);
                    continue;
                }
                let reach = arts::dash_reach(record, level);
                let dash = arts::dash(here.xz().into(), aimed.xz().into(), reach, |at| {
                    stands(Vec3::new(at[0], here.y, at[1]))
                });
                point = Vec3::new(dash.end[0], here.y, dash.end[1]);
                figures = dash.figures;
            }
            if matches!(style, Style::Jump | Style::Charge) {
                // A jump, and the Daemon's charge, want a straight way to their point and a place
                // to stand there, else end at once (`0x5038F0` at `0x505B6E`; `0x5192E0` at
                // `0x51B65D`, #3173).
                let level = body.level();
                let walkable = |cell| heights.walkable_on(cell, level);
                let flown = |cell| heights.flown_onto(cell, level);
                if !point_reached((here, level), (point, level), (flown, walkable)) {
                    info!("making: no straight way for the jump or the charge to its target");
                    end(&mut commands);
                    continue;
                }
            }
            if style == Style::Jump {
                // A jump plays at a rate by its length (`0x5038F0` at `0x505B6E`).
                rate = if arts.kind == arts::VAMPIRESS_BY_NIGHT {
                    arts::CLAW_JUMP_RATE
                } else {
                    arts::jump_rate(whole_distance(here, point))
                };
            }
            // From the saddle at the attack speed (`0x593320`'s rate; seen 1.54 at the speed 154,
            // #2908).
            // Times its motion's own factor, the Vampiress's clip of the slot 221 among them
            // (`0x413610`, #3567).
            let rate = match saddle.as_ref().map(|saddle| saddle.3) {
                Some(SaddleRate::Attack) => clip_speed,
                Some(SaddleRate::One) => 1.0,
                None if action.fixed => rate,
                None => clip_speed * rate,
            };
            let played = speed.0 * factors.of(&clip) * rate;
            // Blended in over its executor's blend over that rate, not its motion's factor, at
            // most 0.2 s (`0x593320`; docs/re/arts.md, "The blends of the arts' clips").
            let blend = saddle.as_ref().map_or(action.blend, |saddle| saddle.4);
            let blend = Duration::from_secs_f32(arts::clip_blend(blend, rate));
            transitions.play(&mut player, node, blend).set_speed(played);
            let factor = if style == Style::Backbreaker {
                arts::backbreaker_factor(level)
            } else {
                held_factor(arts::factor(record, level), action.halved)
            };
            // The backbreaker takes its target up, at his neck, and holds it (`0x4FF0B0`,
            // `backbreaker`).
            if style == Style::Backbreaker
                && let Ok((_, at, _, health)) = creatures.get(making.target)
            {
                let seconds = arts::backbreaker_hold(experience.level, health.level);
                let mut held = commands.entity(making.target);
                held.remove::<(crate::npcs::Walk, crate::npcs::Strikes)>();
                held.entry::<Mind>()
                    .and_modify(move |mut mind| mind.stunned(seconds));
                crate::backbreaker::take_up(&mut commands, making.target, hero, at.rotation());
            }
            // A smite strikes at its own point of its clip, the hurled blades throw at theirs.
            if style == Style::Smite {
                points = vec![1.0 - arts::SMITE_LEFT];
            }
            if style == Style::Throw {
                points = vec![1.0 - arts::THROW_LEFT];
            }
            // A boon gives its effects at its own point of its clip.
            if matches!(
                style,
                Style::Boon
                    | Style::Frenzy
                    | Style::Bolts
                    | Style::Glance
                    | Style::Ward
                    | Style::WardSpells
                    | Style::Form
            ) {
                let boon = boon_of(arts, record, level, (1.0, flight_times));
                points = boon
                    .as_ref()
                    .map(|boon| vec![boon.point])
                    .unwrap_or_default();
                // What it takes off and gives as it starts (the Daemon's 1094).
                if let Some(boon) = boon.filter(|b| !b.clears.is_empty() || !b.starts.is_empty()) {
                    commands
                        .entity(hero)
                        .entry::<crate::effects::Effects>()
                        .or_default()
                        .and_modify(move |mut effects| {
                            effects.take_off(&boon.clears);
                            for (effect, seconds) in boon.starts {
                                effects.add(effect, seconds);
                            }
                        });
                }
            }
            // A `Rundum` and the whirling blow start their regeneration as they start, by their
            // classes' groups (`arts::rundum_starts`, #2995), but the Gladiator's and the
            // Dwarf's, later; the hurled blades likewise, its own group. The backbreaker starts
            // its at its let-go and the domination at its point (#4073).
            if matches!(style, Style::Rundum | Style::Whirl) {
                if let Some(group) = arts::rundum_starts(making.art) {
                    arts.start_with(making.art, 1.0, group);
                }
            } else if style == Style::Blades {
                arts.start(making.art);
            }
            info!(
                "making: the hero makes {} ({style:?}) at level {level}, its factor {factor}",
                making.art
            );
            // The hero's battle cry (`0x67A7A0`'s event 5, `0x693FE0`, #713, #3938), after a walk
            // to the art's distance too, where the original's post finds no maker (#3947;
            // docs/decisions/sound.md, "Battle cry after a walk to the art's distance").
            if let Some(cry) = crate::art_sounds::battle_cry(making.art, arts.kind) {
                cries.write(crate::voices::BattleCry {
                    hero,
                    sure: cry == crate::art_sounds::Cry::Sure,
                });
            }
            let seconds = length / played.max(f32::EPSILON);
            // The Dwarf's `Rundum` with a gun gathers up to three other hostiles of the hero's
            // list before its clip (`0x518760` to `0x518894`).
            let gathered = if gun.is_some() && style == Style::Rundum {
                let listed = nearest.hostiles.iter().filter_map(|&entity| {
                    let (_, at, mind, health) = creatures.get(entity).ok()?;
                    let hostile = mind.hostile() && health.current > 0;
                    Some((entity, at.translation(), reach(mind), hostile))
                });
                gathers((here, body.level(), making.target), listed, &heights)
            } else {
                Vec::new()
            };
            commands.entity(hero).remove::<OnTheWay>().insert(Playing {
                style,
                node,
                length,
                seconds,
                point,
                points,
                struck: 0,
                fired: 0,
                gathered,
                regenerated: false,
                target: making.target,
                last: None,
                level,
                factor,
                resume: false,
                clip: Some(clip),
                graph: clips.graph_id(),
                played: 0.0,
                figures,
                acted: None,
                stance: None,
                blend: blend.as_secs_f32(),
            });
            // The weapons' streaks of the arts that its executor streaks, for its clip (#3454).
            crate::weapon_streaks::lay(
                &mut commands,
                hero,
                (making.art, arts.kind, true),
                crate::weapon_streaks::Lasts::Seconds(seconds),
            );
            continue;
        };
        // A walk ordered while it plays takes the action from it at the next tick of the
        // world, before its act or after it, and the hero walks off (`0x4EE030`); while the
        // maker's `+0x200` bit `0x10` holds, and while a flight carries the hero, the walk is
        // lost (`0x52EE6B`; docs/re/arts.md, "A walk while an art plays", #4123).
        if body.ordered() {
            if arts::walk_lost(making.art, playing.struck) || leaps.contains(hero) {
                body.stop();
            } else if tick.seconds.is_some() {
                info!("making: a walk takes the action from {}", making.art);
                end(&mut commands);
                continue;
            }
        }
        let at_tick = tick.seconds.is_some();
        // The world's ticks since its last act and since its stance started, each counted at
        // the ticks after it.
        if at_tick {
            let Playing { acted, stance, .. } = &mut *playing;
            for ticks in [acted, stance].into_iter().flatten() {
                *ticks = ticks.saturating_add(1);
            }
        }
        // The clip the hero stands in after the art, of what it holds now.
        let standing = clips.standing(&nearest, holding, (riding, effects));
        // A loaded save's art plays its clip again from its start (#3764).
        if std::mem::take(&mut playing.resume) {
            transitions
                .play(&mut player, playing.node, Duration::ZERO)
                .set_speed(playing.rate());
            playing.graph = clips.graph_id();
            playing.clip = clips.clip_at(playing.node).cloned();
        } else if playing.graph != clips.graph_id() && playing.stance.is_some() {
            // The hero's clips made anew while its stance blends in: the new graph's stance at
            // once.
            transitions
                .play(&mut player, standing, Duration::ZERO)
                .repeat()
                .set_speed(speed.0);
            playing.graph = clips.graph_id();
        } else if playing.graph != clips.graph_id() {
            // The hero's clips made anew under it, its model kept, as the BFG comes into the
            // Seraphim's hands at her 1018's act (`arsenal`): its clip plays on in the new graph
            // from where it was, as the original's plays on to its end (`0x503B52`, #4065).
            // A new model, the Vampiress's change of form, plays its own clip of the art's
            // slot from the time the old one had reached, at the art's rate: the original's
            // change keeps the clip's time and puts it back on the new model's same slot
            // (`0x557040`, #4124).
            let kept = playing
                .clip
                .as_ref()
                .and_then(|clip| Some((clips.node_of(clip)?, clip.clone())));
            let slots = || {
                let art = clips.arts.iter().find(|art| art.style == playing.style)?;
                Some((art.node?, art.clip.clone()?))
            };
            if let Some((node, clip)) = kept.or_else(slots) {
                let rate = playing.rate();
                transitions
                    .play(&mut player, node, Duration::ZERO)
                    .seek_to(playing.played)
                    .set_speed(rate);
                playing.node = node;
                playing.length = animations
                    .get(&clip)
                    .map_or(playing.length, AnimationClip::duration)
                    .max(0.01);
                playing.seconds = playing.length / rate.max(f32::EPSILON);
                playing.clip = Some(clip);
            }
            playing.graph = clips.graph_id();
        }
        // Its clip, gone once the stance after it has blended in.
        let clip = player
            .animation(playing.node)
            .map(|active| (active.seek_time(), active.speed()));
        let done = match clip {
            Some((seek, rate)) => {
                playing.played = seek;
                // The stance queued after its clip, of what the hero holds then, starts once
                // what is left of the clip is the stance's blend, 0.1 over the rate of the attack
                // speed, none after the jumps, at the rate 1.0 (docs/re/arts.md, "The art's end
                // and the stance after it", #4203, "The art's later clips").
                let left = (playing.length - seek).max(0.0) / rate.abs().max(f32::EPSILON);
                let quickened = combat.map_or(100.0, |combat| {
                    arts::quickened(combat.speed, frenzy.map_or(0.0, |frenzy| frenzy.0))
                });
                let blend = arts::stance_blend(arts.kind, playing.style, quickened);
                if playing.stance.is_none() && arts::stance_starts(left, blend) {
                    transitions
                        .play(&mut player, standing, Duration::from_secs_f32(blend))
                        .repeat()
                        .set_speed(speed.0);
                    playing.stance = Some(0);
                }
                seek / playing.length
            }
            None if playing.stance.is_some() => 1.0,
            None => {
                end(&mut commands);
                continue;
            }
        };
        // Its executor runs at the world's ticks alone: it acts at the first tick past its share
        // of the clip, counted from the clip's start at a tick (docs/re/arts.md, "At the world's
        // ticks", #4135); it ends at the second tick after its stance started, the stance then
        // whole (`arts::ends_after_stance`, #4203). An attack ordered while it plays is taken at
        // the second tick after its last act (`Playing::act`), and its strike's clip ends the art
        // (`attack::engage`); the Vampiress's arts so too (`0x50E8D7`, `0x53AAAA`–`0x53AAC8`;
        // docs/re/arts.md, "Her arts' ends", "The click after the act", #4072). It acts only
        // once its first clip has blended in (`Playing::blended`, #4259).
        let finished = arts::ends_after_stance(playing.stance);
        let blended = playing.blended(done);
        let due = |point: f32, done: f32| at_tick && blended && arts::due(point, done);
        let hit = |target: Entity, playing: &Playing| fight::Hit {
            fixed: None,
            sure: false,
            poison: false,
            ward: false,
            hurled: false,
            object: false,
            mount: false,
            marks: true,
            attacker: hero,
            target,
            share: playing.factor,
            ranged: false,
            art: Some(playing.level),
        };
        let gun_held = holding.is_some_and(|holding| holding.0.gun);
        match playing.style {
            Style::Cast(_) => {
                // Once the share of its clip still to play falls below the spell's, it acts
                // once: its regeneration starts and its object does what it does (`0x521D60`,
                // `0x522480`; `spells`); with less than 0.3 s of its clip to play after, or its
                // clip done, it ends.
                if playing.struck == 0 && playing.points.first().is_some_and(|&p| due(p, done)) {
                    playing.struck = 1;
                    arts.start(making.art);
                    // The fireball turns him again as it acts, to its target's place of that tick
                    // where it has one (`0x522480` at `0x5235D1`), from the saddle his horse with
                    // him (`0x52364D`, #4045).
                    if spells::turns_at_act(making.art)
                        && playing.target != hero
                        && let Ok((_, at, ..)) = creatures.get(playing.target)
                    {
                        let toward = (at.translation() - here).with_y(0.0);
                        if toward.length() > f32::EPSILON {
                            transform.rotation = hero::facing(toward);
                        }
                    }
                    acts.write(crate::spells::Acts {
                        caster: hero,
                        spell: making.art,
                        target: playing.target,
                        point: playing.point,
                        level: playing.level,
                    });
                }
                let left = (1.0 - done) * playing.seconds;
                if finished || (playing.struck > 0 && left < spells::STANDS_WITHIN) {
                    end(&mut commands);
                }
            }
            Style::Kiss => {
                // Below 0.6 left of its clip a skull leaves her neck and homes on its target,
                // cursing each hostile creature it touches (`0x51042C`, `spells::kiss`); its
                // regeneration starts; its clip plays on to its end.
                if playing.struck > 0 || !due(1.0 - arts::KISSES, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                // Its regeneration as the skull leaves her, whatever its target (`0x50E6C0`,
                // #2827).
                arts.start(making.art);
                if let Some(record) = arts.tables.weapon_arts.iter().find(|a| a.id == making.art) {
                    let neck = bone(hero, &[crate::arrows::NECK], &children, (&bones, &worn))
                        .unwrap_or(here + Vec3::Y * 100.0);
                    crate::spells::kiss(
                        &mut commands,
                        (hero, playing.target),
                        neck,
                        (
                            arts::curse(record, playing.level),
                            arts::bleed_value(record, playing.level),
                        ),
                        arts::skull_life(record, playing.level),
                        body.level(),
                    );
                    info!(
                        "making: {} sends its skull at {}",
                        making.art, playing.target
                    );
                }
            }
            Style::Dominate => {
                // Below 0.6 left of its clip its target, no boss nor champion, is stopped and takes
                // the effect 13, under which it does not fight her (`ai`); its clip plays on to its
                // end (`0x50E6C0`).
                if playing.struck > 0 || !due(1.0 - arts::DOMINATES, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                // Its regeneration starts there, whatever the target, with the group 1024 for
                // both arts (`0x51258F`–`0x5125A9`, `0x512CCB`, #4073).
                arts.start_with(making.art, 1.0, Some(arts::DOMINATION));
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                let ranked = ranks.get(playing.target).map(|rank| rank.0).ok();
                let common = !matches!(
                    ranked,
                    Some(
                        opensacred_rules::fight::Rank::Boss
                            | opensacred_rules::fight::Rank::Champion
                    )
                );
                if let (Some(record), Ok((_, _, mind, health))) =
                    (record, creatures.get(playing.target))
                    && mind.hostile()
                    && health.current > 0
                    && common
                {
                    let seconds = arts::domination_seconds(record, playing.level, health.level);
                    let effect = opensacred_rules::fight::Effect {
                        whole: 1,
                        ..opensacred_rules::fight::Effect::new(arts::DOMINATED, 0.0)
                    };
                    let mut dominated = commands.entity(playing.target);
                    dominated.remove::<(crate::npcs::Walk, crate::npcs::Strikes)>();
                    dominated
                        .entry::<Mind>()
                        .and_modify(|mut mind| mind.stunned(0.1));
                    dominated
                        .entry::<crate::effects::Effects>()
                        .or_default()
                        .and_modify(move |mut effects| effects.add(effect, seconds));
                    // Its object 857 at it (`0x5124CE`), looping `VAMP_BEHERRSCHUNG_LOOP` while
                    // it lives, for the effect's time (**hypothesis** for its life), and its
                    // ring about its neck (`vamp_sights`).
                    dominated.with_child((
                        crate::hums::Hum(DOMINATION_LOOP),
                        crate::spells::Fades(seconds),
                        Transform::default(),
                    ));
                    crate::vamp_sights::dominate(&mut commands, playing.target, seconds);
                    info!(
                        "making: {} dominates {} for {seconds} s",
                        making.art, playing.target
                    );
                }
            }
            Style::Trap => {
                // Below 0.7 left of its clip he throws its ball to the action's point, which makes
                // the trap where it lands; its regeneration starts; then it plays on to its end
                // after the stance (`0x506770`; docs/re/arts.md, "Which arts end at their act",
                // #4264).
                if playing.struck > 0 || !due(1.0 - arts::TRAPS, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                arts.start(making.art);
                let multipliers = combat.map_or([1.0; 4], |combat| combat.spells);
                // Its strikes' factor by his skills 2 and 26, his `a2` and the points spent on it
                // (`0x5AC6E9`, #3135).
                let trap = rules.trap_factor(
                    &arts.skills,
                    (
                        combat.map_or(0.0, |combat| combat.attributes[2]),
                        base.map_or(0, |base| base.extras[2]),
                    ),
                );
                // From his right hand (the bone 2, `0x5A55B2`, #2112).
                let hand = bone(hero, &[HAND_BONE], &children, (&bones, &worn)).unwrap_or(here);
                crate::spells::throw_trap(
                    &mut commands,
                    hero,
                    (making.art, playing.level),
                    (multipliers, trap),
                    (hand, playing.point, body.level()),
                );
                playing.struck = 1;
                playing.act();
            }
            Style::Bats => {
                // Below 0.87 left of its clip a bat of its type beside her as her follower, her
                // older bats of that type beyond its number killed; its regeneration starts; its
                // clip plays on to its end (`0x50E6C0`).
                if playing.struck > 0 || !due(1.0 - arts::BATS, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                arts.start(making.art);
                if let Some(record) = arts.tables.weapon_arts.iter().find(|a| a.id == making.art) {
                    crate::followers::bats(
                        &mut commands,
                        hero,
                        arts::bat(making.art),
                        arts::bats_most(record, playing.level),
                    );
                }
            }
            Style::MasterBite => {
                // Below 0.6 left of its clip its target, of no big type and below her bound,
                // takes the effect 14 for 12 + 3·L s, which turns
                // its sides over, so that it fights its old friends (seen); its clip plays on to
                // its end (`0x50E6C0`).
                if playing.struck > 0 || !due(1.0 - arts::MASTER_BITES, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                // Its regeneration once it has a target of no big type (`0x426CB0`), whether its
                // level lets it take it or not; without one it waits at each frame, and a clip
                // that ends so starts none (`0x50E6C0` at `0x50FF4D`, #2827).
                if !creatures
                    .get(playing.target)
                    .is_ok_and(|(_, _, mind, _)| !mind.big)
                {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                arts.start(making.art);
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                let boss = ranks
                    .get(playing.target)
                    .is_ok_and(|rank| rank.0 == opensacred_rules::fight::Rank::Boss);
                if let (Some(record), Ok((_, _, mind, health))) =
                    (record, creatures.get(playing.target))
                    && mind.hostile()
                    && health.current > 0
                    && arts::master_bites(
                        mind.big,
                        health.level,
                        boss,
                        experience.level,
                        playing.level,
                    )
                {
                    let seconds = arts::master_bite_seconds(record, playing.level);
                    // Its three ghosts about its head, each lighting where she stands
                    // (`0x50FC88`, #3062).
                    let size = sizes
                        .get(playing.target)
                        .map_or(crate::arrows::size(0), |size| size.0);
                    crate::bite_sights::master_bite(
                        &mut commands,
                        playing.target,
                        (size, seconds),
                        transform.translation,
                    );
                    let effect = opensacred_rules::fight::Effect {
                        whole: 1,
                        art: u32::from(making.art),
                        ..opensacred_rules::fight::Effect::new(
                            opensacred_rules::spells::CONVERTED,
                            0.0,
                        )
                    };
                    let mut bitten = commands.entity(playing.target);
                    bitten.remove::<(crate::npcs::Walk, crate::npcs::Strikes)>();
                    bitten
                        .entry::<crate::effects::Effects>()
                        .or_default()
                        .and_modify(move |mut effects| effects.add(effect, seconds));
                    info!(
                        "making: {} turns {} over for {seconds} s",
                        making.art, playing.target
                    );
                }
            }
            Style::Raise => {
                // Below 0.6 left of its clip its dead creature rises as her follower, its level
                // `⌊3·L + 0.4·l⌋`, for twice its factor in seconds (the effect 29); its
                // regeneration starts; its clip plays on to its end (`0x511088`).
                if playing.struck > 0 || !due(1.0 - arts::RAISES, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                arts.start(making.art);
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                if let Some(record) = record
                    && let Ok((corpse, _)) = corpses.get(playing.target)
                {
                    // Its object 866 at the corpse (`0x51127E`): its `VAMP_PENTA` as it starts
                    // (`0x79E5D0`), and its pentagram under it (`vamp_sights`).
                    points.write(crate::sfx::PlayAt {
                        sound: crate::sfx::Of::Id(RAISE_SOUND),
                        point: corpse.translation(),
                        rate: (0.5, crate::sfx::Roll::None),
                        factor: 1.0,
                    });
                    crate::vamp_sights::raise(&mut commands, playing.target, corpse.translation());
                    crate::followers::raise(
                        &mut commands,
                        hero,
                        playing.target,
                        arts::raised_level(experience.level, playing.level),
                        Some(arts::raised_seconds(record, playing.level)),
                    );
                }
            }
            Style::Summon => {
                // Below 0.6 left of its clip a summoning at the first point about the call's that a
                // straight way from her reaches, which makes her a wolf of her level and the
                // call's for her follower; its regeneration starts whether one is made or not;
                // its clip plays on to its end (`0x512A13`, `0x512AEC`).
                if playing.struck > 0 || !due(1.0 - arts::SUMMONS, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                arts.start(making.art);
                let level = body.level();
                let reaches = |[x, z]: [f32; 2]| {
                    heights.walkable_on(crate::paths::cell_of(x, z), level)
                        && crate::paths::straight(here.xz(), Vec2::new(x, z), |cell| {
                            heights.walkable_on(cell, level)
                        })
                };
                let point = [playing.point.x, playing.point.z];
                match arts::summoning_point(point, &mut dice.0, reaches) {
                    Some([x, z]) => crate::followers::summon(
                        &mut commands,
                        hero,
                        opensacred_rules::spells::summoned(arts.kind),
                        arts::wolf_level(experience.level, playing.level, !by_day),
                        Vec3::new(x, here.y, z),
                    ),
                    None => info!("making: {} finds no point to summon at", making.art),
                }
            }
            Style::Bite => {
                // Below 0.9 left of its clip its target is held with the effect 15 and struck with
                // a fixed physical damage of its drain, and she takes as much health as a heal,
                // her poisons cured; its clip plays on to its end (`0x50E6C0`).
                if playing.struck > 0 || !due(1.0 - arts::BITES, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                // Its regeneration, with a target or none, whatever her bones and her beam reach
                // (`0x50E6C0` at `0x510418`, #2827).
                arts.start(making.art);
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                // Her star at her spine where her target is a creature (`0x50FFAC`, #3062).
                if creatures.contains(playing.target) {
                    crate::bite_sights::bite(&mut commands, hero);
                }
                // Her beam from her spine to its (`beams`, #2119), whose line, which a cell it may
                // not pass cuts short, the bite's hold and drain go with (`0x510140`, `0x604030`,
                // #2123).
                crate::beams::lay(
                    &mut commands,
                    (
                        crate::beams::End::spine(hero),
                        crate::beams::End::spine(playing.target),
                    ),
                    opensacred_rules::particles::BITE_BEAM,
                );
                if let (Some(record), Ok((_, at, mind, health))) =
                    (record, creatures.get(playing.target))
                    && mind.hostile()
                    && health.current > 0
                    && crate::paths::laser_reaches(
                        transform.translation,
                        at.translation(),
                        |cell| heights.passes(cell, body.level()),
                    )
                {
                    let drain = arts::bite_drain(record, playing.level);
                    // Its star at its spine, as the bite reaches it (`0x51014D`, #3062).
                    crate::bite_sights::bite(&mut commands, playing.target);
                    let effect = opensacred_rules::fight::Effect {
                        art: u32::from(making.art),
                        ..opensacred_rules::fight::Effect::new(15, 0.0)
                    };
                    // Its effect 15 freezes it in what it does (`npc_time`).
                    commands
                        .entity(playing.target)
                        .entry::<crate::effects::Effects>()
                        .or_default()
                        .and_modify(move |mut effects| effects.add(effect, arts::BITE_HOLD));
                    // A record of fixed damages of the kind 0, which takes no hit chance
                    // (`0x5102EA`, `0x56B939`, #4106).
                    hits.write(fight::Hit {
                        share: 1.0,
                        fixed: Some([to_f32(drain), 0.0, 0.0, 0.0]),
                        sure: true,
                        marks: false,
                        ..hit(playing.target, &playing)
                    });
                    // Her health by her own event 6 of the sub-kind 3, the heal's, which cures
                    // her poisons too (`0x510248` to `0x5102DC`, #3213).
                    commands
                        .entity(hero)
                        .entry::<Health>()
                        .and_modify(move |mut health| {
                            health.current = (health.current + drain).min(health.most);
                        });
                    crate::effects::heal_cures(&mut commands, hero);
                    info!("making: {} drains {drain}", making.art);
                }
            }
            Style::Backbreaker => {
                // At its point it lets its target go with its strike, thrown from his right hand
                // along the line from him to where it was taken up (`0x5014C7`–`0x501769`,
                // `backbreaker`); the target stays held by a roll, else its timer comes back
                // within 0.5 s (`0x4FF0B0`).
                let point = playing.points.first().copied().unwrap_or(0.5);
                // Its regeneration starts at its end, whether it let its target go or found it
                // gone, with the group 0 (`0x4FFB49`–`0x4FFB5A`, #4073). After its let-go it
                // plays on to its end after the stance (`0x5019C9`, #4264).
                if playing.struck > 0 || !due(point, done) {
                    if finished {
                        if playing.struck == 0 {
                            arts.start_with(making.art, 1.0, None);
                        }
                        end(&mut commands);
                    }
                    continue;
                }
                arts.start_with(making.art, 1.0, None);
                if let Ok((_, _, _, health)) = creatures.get(playing.target)
                    && health.current > 0
                {
                    let speed = arts
                        .tables
                        .weapon_arts
                        .iter()
                        .find(|a| a.id == making.art)
                        .map_or(0.0, |record| {
                            arts::backbreaker_throw(
                                record,
                                playing.level,
                                experience.level,
                                health.level,
                            )
                        });
                    let hand = bone(
                        hero,
                        &crate::backbreaker::LET_GO_AT,
                        &children,
                        (&bones, &worn),
                    )
                    .unwrap_or(here);
                    let level = ways.get(playing.target).ok().and_then(|way| way.level);
                    let ground = heights.standing(hand.x, hand.z, level).unwrap_or(here.y);
                    let along = (playing.point - here).xz().normalize_or_zero() * speed;
                    let flight = arts::Flight {
                        height: crate::backbreaker::model_height(hand.y, ground),
                        ..arts::Flight::new(along.into(), arts::BACKBREAKER_RISE)
                    };
                    info!(
                        "making: {} throws {} at {speed:.0}",
                        making.art, playing.target
                    );
                    crate::backbreaker::throw(&mut commands, playing.target, hand, flight);
                    hits.write(hit(playing.target, &playing));
                    sparks.write(Spark {
                        art: making.art,
                        by: hero,
                        on: playing.target,
                    });
                    let boss = ranks
                        .get(playing.target)
                        .is_ok_and(|rank| rank.0 == opensacred_rules::fight::Rank::Boss);
                    let roll = dice.0.below(100);
                    if !arts::backbreaker_holds(playing.level, health.level, boss, roll) {
                        commands
                            .entity(playing.target)
                            .entry::<Mind>()
                            .and_modify(|mut mind| mind.let_go(arts::LET_GO));
                    }
                }
                playing.struck = 1;
                playing.act();
            }
            Style::Dash => {
                // Below 0.8 left of its clip, at the world's first tick past it as her executor
                // runs (#4071), she runs her line, a figure of her in red sparks at every 30th
                // count of it (`0x50F857`, #3468, #4126), is put at its point, starts its
                // regeneration and plays on to its end after the stance (`0x50E6C0`, `0x50F980`,
                // #4264).
                let dashes = playing.struck == 0 && due(1.0 - arts::DASHES, done);
                if dashes && tick.seconds.is_some() {
                    let places = std::mem::take(&mut playing.figures);
                    commands.queue(move |world: &mut World| {
                        crate::group_looks::figures_at(world, hero, &places, arts::DASH_SPARKS);
                    });
                    body.teleport(&mut transform, playing.point);
                    arts.start(making.art);
                    playing.struck = 1;
                    playing.act();
                } else if finished {
                    end(&mut commands);
                }
            }
            Style::Changeling => {
                // Below 0.5 left of its clip the Vampiress changes her form: 1022 into her
                // night's for its time and its regeneration started, 1023 back to her day's, the
                // change setting 1022's regeneration whole again (seen; `0x50E6C0`, `0x557040`);
                // its clip plays on to its end, the new form's model playing it on (#4124).
                if playing.struck > 0 || !due(1.0 - arts::CHANGES, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                playing.struck = 1;
                playing.act();
                let night = making.art == 1022;
                let seconds = arts
                    .tables
                    .weapon_arts
                    .iter()
                    .find(|a| a.id == making.art)
                    .map_or(0.0, |record| {
                        arts::changeling_seconds(
                            record,
                            playing.level,
                            by_day,
                            holding.map_or(1.0, |holding| holding.0.sets.night_form_times()),
                        )
                    });
                // Her change's event with no ring (`0x51285A`, `0x512963`, #4249).
                commands.trigger(crate::forms::Change {
                    night,
                    seconds,
                    again: false,
                    ring: false,
                });
                // 1022 its own start; 1023 its own only out of her night's form, which it is
                // made in, so none then (`0x5129D7`); her change of form then sets her day's
                // arts' waits whole (`forms`, `0x557040`; #2995).
                if night || arts.kind != opensacred_rules::arts::VAMPIRESS_BY_NIGHT {
                    arts.start(making.art);
                }
            }
            Style::Panther => {
                // Below 0.7 left of its clip it leaps to its point in half its clip's time and
                // starts its regeneration (`0x506770` at `0x507DAA`); its executor ends there, but
                // the hero's action stays the art's while its clip plays on through the flight and
                // the landing, and the making ends with the clip.
                if playing.struck == 0 && due(1.0 - arts::PANTHER_LEAPS, done) {
                    playing.struck = 1;
                    let to = Vec3::new(playing.point.x, here.y, playing.point.z);
                    commands.entity(hero).insert(Leap {
                        from: here,
                        to,
                        time: playing.seconds * arts::PANTHER_FLIGHT,
                        flown: 0.0,
                        peak: arts::jump_height((to - here).xz().length(), 0.5),
                        stops: arts::flight_stops(arts.kind),
                    });
                    arts.start(making.art);
                } else if finished {
                    end(&mut commands);
                }
            }
            Style::Viper => {
                // Below 0.2 left of its clip, at the world's first tick past it as its executor
                // runs (seen 2.18 s into its clip, #4069), its target and each hostile of the
                // hero's look within its radius of the target, by a kick's roll, stunned with the
                // effect 35; then it plays on to its end after the stance (`0x506770` at
                // `0x508C3B`, `0x5090B7`, #4264).
                let stings = playing.struck == 0 && due(1.0 - arts::VIPER_LEFT, done);
                if !stings || tick.seconds.is_none() {
                    if finished && !stings {
                        end(&mut commands);
                    }
                    continue;
                }
                // Its regeneration, with a target or none (`0x506770` at `0x507D84`, #2827).
                arts.start(making.art);
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                if let (Some(record), Ok((_, centre, ..))) = (record, creatures.get(playing.target))
                {
                    let (radius, seconds) = arts::viper(record, playing.level);
                    let centre = centre.translation();
                    let mut stung = Vec::new();
                    let others = nearest.hostiles.iter().filter(|&&e| e != playing.target);
                    for &entity in std::iter::once(&playing.target).chain(others) {
                        let Ok((_, at, mind, health)) = creatures.get(entity) else {
                            continue;
                        };
                        let near = entity == playing.target
                            || to_f32(whole_distance(at.translation(), centre)) < radius;
                        if !near || !mind.hostile() || health.current == 0 {
                            continue;
                        }
                        if knocks_back(&mut dice.0, playing.level, mind) {
                            stung.push(entity);
                            let effect = opensacred_rules::fight::Effect {
                                id: 35,
                                whole: 0,
                                value: 0.0,
                                art: u32::from(making.art),
                                level: 0,
                            };
                            let mut stunned = commands.entity(entity);
                            stunned.remove::<(crate::npcs::Walk, crate::npcs::Strikes)>();
                            stunned
                                .entry::<Mind>()
                                .and_modify(move |mut mind| mind.stunned(seconds));
                            stunned
                                .entry::<crate::effects::Effects>()
                                .or_default()
                                .and_modify(move |mut effects| effects.add(effect, seconds));
                            // Its object 864 at it, the magic circle for its time
                            // (`dark_sights`).
                            commands.spawn(crate::dark_sights::sight(crate::dark_sights::Sight {
                                bearer: entity,
                                kind: DarkSightKind::Circle,
                                seconds,
                                bone: None,
                                follows: true,
                            }));
                        }
                    }
                    info!(
                        "making: {} stuns {} creatures for {seconds} s",
                        making.art,
                        stung.len()
                    );
                }
                playing.struck = 1;
                playing.act();
            }
            Style::Roar => {
                // At its first run each hostile creature within its radius of the hero, or of
                // the friend it is made on (`0x5490B0`, #3124), by a kick's roll, is knocked back
                // from there and held; then its regeneration starts and its clip plays on
                // (`0x4FF0B0` at `0x4FFB75`).
                if playing.struck == 0 {
                    playing.struck = 1;
                    let here = creatures
                        .get(playing.target)
                        .map_or(here, |(_, at, ..)| at.translation());
                    if let Some(record) =
                        arts.tables.weapon_arts.iter().find(|a| a.id == making.art)
                    {
                        let radius = arts::roar_radius(record, playing.level);
                        let left = to_f32(arts::roar_knockback(record, playing.level));
                        let held = arts::roar_hold(record, playing.level);
                        let mut roared = 0;
                        for (entity, at, mind, health) in &creatures {
                            if !mind.hostile()
                                || health.current == 0
                                || whole_distance(at.translation(), here) >= radius
                            {
                                continue;
                            }
                            roared += 1;
                            sparks.write(Spark {
                                art: making.art,
                                by: hero,
                                on: entity,
                            });
                            // Its hit clip, roared at, knocked or not (`0x593770`, #3141).
                            hit_clip(&mut commands, entity, left);
                            if knocks_back(&mut dice.0, playing.level, mind) {
                                commands
                                    .entity(entity)
                                    .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                                    .insert(Knocked {
                                        by: hero,
                                        from: here,
                                        left,
                                        held,
                                        throw: None,
                                        unheld: false,
                                    });
                            }
                        }
                        info!("making: {} roars at {roared} creatures", making.art);
                    }
                    arts.start(making.art);
                }
                if finished {
                    end(&mut commands);
                }
            }
            Style::Hurl => {
                // Once what is left of its clip is below its first hit point, once: its target
                // thrown along the line from the hero, held where it lives and struck; then its
                // regeneration starts, with a target or without, and it ends (`0x514790` at
                // `0x517EE2`).
                let Some(&point) = playing.points.first() else {
                    end(&mut commands);
                    continue;
                };
                if !due(point, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                if let (Some(record), Ok((_, at, mind, health))) =
                    (record, creatures.get(playing.target))
                    && health.current > 0
                {
                    let speed = arts::hurl_speed(
                        record,
                        playing.level,
                        (mind.creature, mind.level),
                        mind.big,
                    );
                    let along = (at.translation() - here).xz().normalize_or_zero() * speed;
                    let hold = arts::hurl_hold(playing.level, mind.level);
                    info!(
                        "making: {} throws {} at {speed:.0}, held {hold:.1} s",
                        making.art, playing.target
                    );
                    // Its burning light for its hold's whole seconds (the FX event `0x2B`'s `[1]`,
                    // #3142).
                    crate::holding_sights::burn(&mut commands, playing.target, hold);
                    // Its hit clip at the rate 1.0 (`0x5182F3`, seen, #3141).
                    commands
                        .entity(playing.target)
                        .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                        .insert((
                            Knocked {
                                by: hero,
                                from: here,
                                left: 0.0,
                                held: hold,
                                throw: Some(arts::Flight::new(along.into(), arts::THROW_RISE)),
                                unheld: false,
                            },
                            crate::npcs::ScriptClip::fall(arts::HIT_CLIP),
                        ));
                    hits.write(fight::Hit {
                        share: arts::hurl_factor(record, playing.level),
                        ..hit(playing.target, &playing)
                    });
                }
                arts.start(making.art);
                end(&mut commands);
            }
            Style::Throw => {
                // Once what is left of its clip is below 0.6, once: the weapon leaves the hero's
                // hand toward where its target stands (`hurled`) and its regeneration starts
                // (`0x501D39`, `0x50226D`); its clip plays on to its end, the throw its act (seen
                // for 1013, docs/re/arts.md, "The click after the act", #4203).
                let point = playing.points.first().copied().unwrap_or(0.4);
                if playing.struck > 0 || !due(point, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                let at = creatures.get(playing.target).map_or_else(
                    |_| here + transform.rotation * Vec3::X,
                    |(_, at, ..)| at.translation(),
                );
                commands.entity(hero).insert(crate::hurled::Hurls {
                    at,
                    level: playing.level,
                    factor: playing.factor,
                    clip_left: playing.seconds * (1.0 - done.clamp(0.0, 1.0)),
                });
                arts.start(making.art);
                playing.struck = 1;
                playing.act();
            }
            Style::Sweep => {
                // Once what is left of its clip is below its first hit point: its target alive and
                // every hostile creature alive about it, those at a part of its factor; then its
                // regeneration starts, with a target or without, and it ends (`0x514790` at
                // `0x517BB5`).
                let Some(&point) = playing.points.first() else {
                    end(&mut commands);
                    continue;
                };
                if !due(point, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                let target = creatures
                    .get(playing.target)
                    .ok()
                    .filter(|(.., health)| health.current > 0);
                if let (Some(record), Some((_, at, ..))) = (record, target) {
                    hits.write(hit(playing.target, &playing));
                    sparks.write(Spark {
                        art: making.art,
                        by: hero,
                        on: playing.target,
                    });
                    let centre = at.translation();
                    let part = arts::sweep_factor(record, playing.level);
                    let about: Vec<Entity> = creatures
                        .iter()
                        .filter(|&(entity, at, mind, health)| {
                            entity != playing.target
                                && mind.hostile()
                                && health.current > 0
                                && arts::sweep_reaches(
                                    record,
                                    (at.translation() - centre).xz().into(),
                                )
                        })
                        .map(|(entity, ..)| entity)
                        .collect();
                    info!(
                        "making: {} strikes its target and {} about it",
                        making.art,
                        about.len()
                    );
                    for entity in about {
                        hits.write(fight::Hit {
                            share: part,
                            ..hit(entity, &playing)
                        });
                        sparks.write(Spark {
                            art: making.art,
                            by: hero,
                            on: entity,
                        });
                    }
                }
                arts.start(making.art);
                end(&mut commands);
            }
            Style::Flamer | Style::Mortar | Style::Cannon => {
                // The Dwarf's guns (`0x514790`), their damages by his multipliers and his gun's
                // factor, his `a2`'s and his skill 2's (`0x4D21C0`).
                let Some(record) = arts
                    .tables
                    .weapon_arts
                    .iter()
                    .find(|a| a.id == making.art)
                    .cloned()
                else {
                    end(&mut commands);
                    continue;
                };
                let multipliers = combat.map_or([1.0; 4], |combat| combat.multipliers);
                let gun = rules.glance_factor(
                    &arts.skills,
                    combat.map_or(0.0, |combat| combat.attributes[2]),
                );
                let facing = (transform.rotation * Vec3::X).xz().normalize_or(Vec2::X);
                let target = creatures
                    .get(playing.target)
                    .ok()
                    .filter(|(.., health)| health.current > 0)
                    .map(|(_, at, ..)| at.translation());
                let first = playing.points.first().copied().unwrap_or(0.5);
                let hostile_near = |from: Vec2, to: Vec2| -> Vec<(Entity, &Mind)> {
                    creatures
                        .iter()
                        .filter(|&(entity, at, mind, health)| {
                            let size = sizes.get(entity).map_or(crate::arrows::size(0), |s| s.0);
                            mind.hostile()
                                && health.current > 0
                                && segment_distance(at.translation().xz(), from, to)
                                    < crate::arrows::size(0) + size
                        })
                        .map(|(entity, _, mind, _)| (entity, mind))
                        .collect()
                };
                match playing.style {
                    Style::Flamer => {
                        // At its clip's first hit point its regeneration starts; while what is
                        // left of its clip lies within the flames' part, every hostile creature
                        // along the line before him burns, once a burn (`0x516D45`); below it, its
                        // act marked, it plays on to its end after the stance (`0x517208`,
                        // #4264).
                        if playing.struck == 0 && due(first, done) {
                            playing.struck = 1;
                            arts.start(making.art);
                            gun_sound(&mut points, FLAMER_SOUND, here);
                            // Its flames at his cannon's muzzle (1016, `dwarf_fires`).
                            crate::dwarf_fires::fire(
                                &mut commands,
                                opensacred_rules::particles::DwarfFire::Flamer,
                                hero,
                            );
                        }
                        let left = 1.0 - done;
                        if finished {
                            end(&mut commands);
                            continue;
                        }
                        if left < arts::FLAMES[1] {
                            if playing.struck == 1 {
                                playing.struck = 2;
                                playing.act();
                            }
                            continue;
                        }
                        if left < arts::FLAMES[0] {
                            let fire = arts::gun_damage(
                                record.value_58,
                                playing.level,
                                multipliers[1],
                                gun,
                            );
                            let seconds = to_f32(arts::flame_seconds(&record, playing.level));
                            let from = here.xz();
                            // On his layer and reached by a straight way from him (`0x5FFC70`,
                            // `0x4FCC80`; #3143).
                            let level = body.level();
                            let reached = |entity: Entity| {
                                ways.get(entity).is_ok_and(|way| way.level == level)
                                    && creatures.get(entity).is_ok_and(|(_, at, ..)| {
                                        crate::paths::straight(
                                            from,
                                            at.translation().xz(),
                                            |cell| heights.walkable_on(cell, level),
                                        )
                                    })
                            };
                            let burned: Vec<Entity> =
                                hostile_near(from, from + facing * arts::FLAMES_LENGTH)
                                    .into_iter()
                                    .map(|(entity, _)| entity)
                                    .filter(|&entity| reached(entity))
                                    .collect();
                            if !burned.is_empty() {
                                commands
                                    .entity(hero)
                                    .entry::<crate::burns::Burns>()
                                    .or_default()
                                    .and_modify(move |mut burns| {
                                        for entity in burned {
                                            if burns.add(entity, arts::Burn::new(fire, 1, seconds))
                                            {
                                                debug!("making: the flames burn {entity}");
                                            }
                                        }
                                    });
                            }
                        }
                    }
                    Style::Mortar => {
                        // At the world's first tick past its clip's first hit point, as its
                        // executor runs (seen, #4099), a shell to its target's place, else its
                        // point, at least 200 off, which strikes 0.775 s later; its regeneration
                        // starts and it plays on to its end after the stance (`0x514790`,
                        // `0x5B40CD`, `0x516BE8`, #4264).
                        if playing.struck > 0
                            || !due(first, done)
                            || (tick.seconds.is_none() && !finished)
                        {
                            if finished {
                                end(&mut commands);
                            }
                            continue;
                        }
                        let aim = target.unwrap_or(playing.point);
                        let at =
                            arts::mortar_point(here.xz().into(), aim.xz().into(), facing.into());
                        let damages = [
                            arts::gun_damage(record.factor, playing.level, multipliers[0], gun),
                            arts::gun_damage(record.value_58, playing.level, multipliers[1], gun),
                            0.0,
                            0.0,
                        ];
                        info!(
                            "making: {} throws a shell to {at:?} of {damages:?}",
                            making.art
                        );
                        gun_sound(&mut points, MORTAR_SOUND, here);
                        // Its burst at his cannon's muzzle (1018, `dwarf_fires`).
                        crate::dwarf_fires::fire(
                            &mut commands,
                            opensacred_rules::particles::DwarfFire::Grenade,
                            hero,
                        );
                        commands.spawn(crate::guns::Shell::thrown(
                            hero,
                            Vec2::from(at),
                            body.level(),
                            damages,
                        ));
                        arts.start(making.art);
                        playing.struck = 1;
                        playing.act();
                    }
                    _ => {
                        // While what is left of its clip lies above `0.5 − 0.0002·d` he turns to
                        // his target; then the shot along the line to it, to the first cell
                        // that stops it, strikes every hostile creature on it and may knock it
                        // back; its regeneration starts and it plays on to its end after the
                        // stance (`0x5174E7`, `0x517AF4`, #4264).
                        // Its flash 1017 once what is left of its clip falls below
                        // `1 − h₀ + 0.05·r` (`0x5172F0`).
                        if playing.struck == 0 && due(first - 0.05 * arts::GUN_RATE, done) {
                            playing.struck = 1;
                            gun_sound(&mut points, CANNON_SOUND, here);
                            // Its flash at his cannon's muzzle (1017, `dwarf_fires`).
                            crate::dwarf_fires::fire(
                                &mut commands,
                                opensacred_rules::particles::DwarfFire::Shoot,
                                hero,
                            );
                        }
                        let aim = target.unwrap_or(playing.point);
                        let line = (aim - here).xz();
                        if playing.struck > 1 || !due(1.0 - arts::cannon_left(line.length()), done)
                        {
                            if playing.struck < 2
                                && target.is_some()
                                && line.length() > f32::EPSILON
                            {
                                transform.rotation = hero::facing(line.extend(0.0).xzy());
                            }
                            if finished {
                                end(&mut commands);
                            }
                            continue;
                        }
                        let direction = line.try_normalize().unwrap_or(facing);
                        let from = here.xz();
                        let mut reach = 0.0;
                        for step in 1..=arts::CANNON_STEPS {
                            let at = from + direction * arts::CANNON_STEP * to_f32(step);
                            if !heights.walkable_on(crate::paths::cell_of(at.x, at.y), body.level())
                            {
                                break;
                            }
                            reach = arts::CANNON_STEP * to_f32(step);
                        }
                        let far = from + direction * reach;
                        let struck = hostile_near(from, far);
                        info!("making: {} shoots {} creatures", making.art, struck.len());
                        for (entity, mind) in struck {
                            // Its impact at the creature along the line's far end less it
                            // (`0x517A10`, `gun_fires`).
                            let away = creatures
                                .get(entity)
                                .ok()
                                .and_then(|(_, at, _, _)| {
                                    (far - at.translation().xz()).try_normalize()
                                })
                                .unwrap_or(direction);
                            impacts.write(crate::gun_fires::Impact {
                                on: entity,
                                direction: Vec3::new(away.x, 0.0, away.y),
                            });
                            let damages = arts::cannon_damages(
                                &record,
                                playing.level,
                                multipliers,
                                gun,
                                entity == playing.target,
                            );
                            hits.write(fight::Hit {
                                attacker: hero,
                                target: entity,
                                share: 1.0,
                                ranged: false,
                                art: None,
                                fixed: Some(damages),
                                sure: true,
                                poison: false,
                                ward: false,
                                hurled: false,
                                object: false,
                                mount: false,
                                marks: false,
                            });
                            if !mind.big && knocks_back(&mut dice.0, playing.level, mind) {
                                hit_clip(&mut commands, entity, arts::CANNON_KNOCK);
                                commands
                                    .entity(entity)
                                    .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                                    .insert(Knocked {
                                        by: hero,
                                        from: here,
                                        left: arts::CANNON_KNOCK,
                                        held: 0.0,
                                        throw: None,
                                        // Its hold cleared at once (`0x51798E`, #3430).
                                        unheld: true,
                                    });
                            }
                        }
                        arts.start(making.art);
                        playing.struck = 2;
                        playing.act();
                    }
                }
            }
            Style::Ring | Style::Fan | Style::Breath => {
                // Below 0.3 of its clip, once: the ring of poison burns every hostile creature
                // alive within its reach and the creature's size (`0x5192E0` at `0x51A9B7`), or
                // the fan of bolts leaves him toward his target, else his point (at `0x51AD88`);
                // its regeneration starts, and the art plays on to its end after the stance, as
                // the original's AI state 11 holds, which keeps his health ring (`0x599A04`,
                // #4239).
                if playing.struck > 0 || !due(1.0 - arts::DAEMON_ACTS, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                let multipliers = combat.map_or([1.0; 4], |combat| combat.multipliers);
                if let Some(record) = record {
                    if playing.style == Style::Breath {
                        // His breath toward his point (`0x51AD2B`).
                        let fire = crate::breath::Fire {
                            by: hero,
                            damage: arts::ring_poison(record, playing.level, multipliers[1]),
                            seconds: to_f32(arts::daemon_ratio(record, playing.level)),
                        };
                        info!("making: {} breathes {fire:?}", making.art);
                        commands.spawn(crate::breath::Breath::new(
                            fire,
                            here.xz(),
                            playing.point.xz(),
                            body.level(),
                        ));
                    } else if playing.style == Style::Ring {
                        let seconds = to_f32(arts::daemon_ratio(record, playing.level));
                        let poison = arts::ring_poison(record, playing.level, multipliers[3]);
                        let burned: Vec<Entity> = creatures
                            .iter()
                            .filter(|&(entity, at, mind, health)| {
                                let size =
                                    sizes.get(entity).map_or(crate::arrows::size(0), |s| s.0);
                                mind.hostile()
                                    && health.current > 0
                                    && (at.translation() - here).xz().length()
                                        < arts::RING_REACH + size
                            })
                            .map(|(entity, ..)| entity)
                            .collect();
                        info!(
                            "making: {}'s ring burns {} creatures for {poison} a second, {seconds} s",
                            making.art,
                            burned.len()
                        );
                        // Its look, the object 1008 at him (`0x51B46E`).
                        rings.write(crate::poison_rings::Made {
                            at: here,
                            kind: crate::poison_rings::Kind::Poison,
                        });
                        commands
                            .entity(hero)
                            .entry::<crate::burns::Burns>()
                            .or_default()
                            .and_modify(move |mut burns| {
                                for entity in burned {
                                    burns.add(entity, arts::Burn::new(poison, 3, seconds));
                                }
                            });
                    } else {
                        let aim = creatures
                            .get(playing.target)
                            .ok()
                            .filter(|(.., health)| health.current > 0)
                            .map_or(playing.point, |(_, at, ..)| at.translation());
                        let n = arts::daemon_ratio(record, playing.level);
                        let physical = arts::ring_poison(record, playing.level, multipliers[0]);
                        let magic = arts::fan_magic(record, playing.level, multipliers[2]);
                        // The line, its length and its turns in the effects' frame, the bolts'
                        // directions brought to the ground (`0x51AF2B`; #4228).
                        let line = (aim - here).xz();
                        let fan = arts::fan(crate::spells::in_frame(line).into(), n);
                        info!(
                            "making: {} fans out {} bolts of {magic} magic",
                            making.art,
                            fan.len()
                        );
                        for direction in fan {
                            launches.write(crate::bolts::Launch {
                                shooter: hero,
                                direction: crate::iso::flight(direction).xz().normalize_or(line),
                                course: crate::bolts::Course::emperor(),
                                damages: [physical, 0.0, magic, 0.0],
                                wait: 0.0,
                            });
                        }
                    }
                }
                arts.start(making.art);
                playing.struck = 1;
                playing.act();
            }
            Style::Charge => {
                // At its first run once its clip has blended in, 0.2 s, mostly the third tick of
                // the world, he flies to his target short of half the two's reach, or to its
                // point, in a flight of his own (`0x5192E0` at `0x519BD0`; it waits at `0x5194EF`
                // while his `+0x241`, the slot blending in, holds, #4221, `Playing::blended`, as
                // every weapon art, #4259); landed, at the next
                // tick, his rage's effects go (those keyed by 1094 and `DAEMON_FORM`), its
                // regeneration starts, he strikes his target within the reach, else the first of
                // his hostiles within it, makes his blast about him (at `0x519D41`) and plays on
                // through a loop of his stance (#4264).
                if tick.seconds.is_none() {
                    continue;
                }
                if playing.struck > 1 {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                if playing.struck == 0 {
                    if !blended {
                        continue;
                    }
                    playing.struck = 1;
                    let target = creatures
                        .get(playing.target)
                        .ok()
                        .filter(|(.., health)| health.current > 0);
                    let to = target.map_or(playing.point, |(_, at, ..)| at.translation());
                    let within = target.map(|(_, _, mind, _)| reach(mind));
                    let [x, z] = arts::jump_landing(here.xz().into(), to.xz().into(), within);
                    let (time, peak) = arts::charge_flight((to - here).xz().length());
                    commands.entity(hero).insert(Leap {
                        from: here,
                        to: Vec3::new(x, here.y, z),
                        time,
                        flown: 0.0,
                        peak,
                        stops: arts::flight_stops(arts.kind),
                    });
                    continue;
                }
                if leaps.contains(hero) {
                    continue;
                }
                commands
                    .entity(hero)
                    .entry::<crate::effects::Effects>()
                    .or_default()
                    .and_modify(|mut effects| effects.take_off(&[1094, arts::DAEMON_FORM]));
                arts.start(making.art);
                let near = |(_, at, _, health): &(Entity, &GlobalTransform, &Mind, &Health),
                            within: u32| {
                    health.current > 0 && whole_distance(at.translation(), here) <= within
                };
                let struck = creatures
                    .get(playing.target)
                    .ok()
                    .filter(|target| near(target, reach(target.2)))
                    .or_else(|| {
                        let first = creatures.get(*nearest.hostiles.first()?).ok()?;
                        near(&first, reach(first.2).saturating_sub(1)).then_some(first)
                    })
                    .filter(|(_, _, mind, _)| mind.hostile());
                if let Some((entity, ..)) = struck {
                    hits.write(hit(entity, &playing));
                    sparks.write(Spark {
                        art: making.art,
                        by: hero,
                        on: entity,
                    });
                }
                if let Some(record) = arts.tables.weapon_arts.iter().find(|a| a.id == making.art) {
                    let blast = arts::Blast::of(record, playing.level);
                    info!("making: the hero's charge lands, its blast {blast:?}");
                    commands.spawn(crate::blast::Blasting::new(
                        hero,
                        blast,
                        body.level(),
                        playing.level,
                        here,
                    ));
                }
                // Landed, he plays his stance, out of his form, over the charge's clip at the
                // blend 0.5 (`0x519E6E`; docs/re/arts.md, "The art's later clips"), queues his
                // standing clip again and marks his act (`0x519EB6`, `0x519ECF`): the art plays
                // on through that loop, its clip now, and ends a tick after the stance after it
                // (docs/re/arts.md, "Which arts end at their act", #4264).
                let stance = clips.standing(&nearest, holding, (riding, None));
                let blend = arts::clip_blend(arts::CLIP_BLEND, 1.0);
                transitions
                    .play(&mut player, stance, Duration::from_secs_f32(blend))
                    .repeat()
                    .set_speed(speed.0);
                let Some(clip) = clips.clip_at(stance).cloned() else {
                    end(&mut commands);
                    continue;
                };
                let length = animations
                    .get(&clip)
                    .map_or(1.0, AnimationClip::duration)
                    .max(0.01);
                playing.node = stance;
                playing.length = length;
                playing.seconds = length / speed.0.max(f32::EPSILON);
                playing.clip = Some(clip);
                playing.struck = 2;
                playing.act();
            }
            Style::Jump => {
                // Once what is left of its clip is below its first point it flies to its target,
                // short of it by half the two's reach, or to its point; below its second it lands:
                // the Seraphim strikes her target where it lives (`0x5038F0` at `0x504570`), the
                // Gladiator every hostile of his list about him, stunning some by the kicks' roll
                // (`0x4FF0B0` at `0x50057C`); then its clip plays on to its end (seen for 1003,
                // docs/re/arts.md, "The Gladiator's", #4203).
                let [flies, lands] = arts::jump_points(arts.kind);
                if playing.struck == 0 && due(1.0 - flies, done) {
                    playing.struck = 1;
                    let target = creatures
                        .get(playing.target)
                        .ok()
                        .filter(|(.., health)| health.current > 0);
                    let to = target.map_or(playing.point, |(_, at, ..)| at.translation());
                    // Its height a twelfth of the way to its target's place, before its landing
                    // comes short of it (`0x5005CD`–`0x50067B`, `0x504624`–`0x5046A4`; #4205).
                    let peak = arts::jump_height((to - here).xz().length(), 0.5);
                    let within = target.map(|(_, _, mind, _)| reach(mind));
                    let [x, z] = arts::jump_landing(here.xz().into(), to.xz().into(), within);
                    let to = Vec3::new(x, here.y, z);
                    commands.entity(hero).insert(Leap {
                        from: here,
                        to,
                        time: playing.seconds * arts::JUMP_FLIGHT,
                        flown: 0.0,
                        peak,
                        stops: arts::flight_stops(arts.kind),
                    });
                    arts.start(making.art);
                } else if playing.struck == 1 && due(1.0 - lands, done) {
                    playing.struck = 2;
                    let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                    match (arts.kind, record) {
                        (2, Some(record)) => {
                            // The screen's quake of 45 as it lands (`0x4FF0B0` at `0x500765`).
                            commands.queue(|world: &mut World| {
                                if let Some(mut weather) =
                                    world.get_resource_mut::<crate::weather::Weather>()
                                {
                                    weather.set(opensacred_rules::weather::Event::Quake(
                                        arts::JUMP_SHAKES,
                                    ));
                                }
                            });
                            let (radius, factor) = arts::jump_quake(record, playing.level);
                            // Each hostile in reach struck once, where the original's strikes all
                            // fall on the art's target (`0x5008BF`; docs/decisions/arts.md,
                            // "Gladiator's jump strikes each creature in reach once").
                            for &entity in &nearest.hostiles {
                                let Ok((_, at, mind, health)) = creatures.get(entity) else {
                                    continue;
                                };
                                let distance = to_f32(whole_distance(at.translation(), here));
                                if !mind.hostile() || health.current == 0 || distance >= radius {
                                    continue;
                                }
                                hits.write(fight::Hit {
                                    fixed: None,
                                    sure: false,
                                    poison: false,
                                    ward: false,
                                    share: factor,
                                    ..hit(entity, &playing)
                                });
                                if knocks_back(&mut dice.0, playing.level, mind) {
                                    let seconds = arts::jump_stun(mind.level);
                                    // Its burning light for its hold, where the original's shows
                                    // at the Gladiator for 0.5 s (`0x5009F6`; docs/decisions/
                                    // arts.md, "Gladiator's jump's light at each creature it
                                    // stuns").
                                    crate::holding_sights::burn(&mut commands, entity, seconds);
                                    commands
                                        .entity(entity)
                                        .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                                        .entry::<Mind>()
                                        .and_modify(move |mut mind| mind.stunned(seconds));
                                }
                            }
                        }
                        (arts::VAMPIRESS_BY_NIGHT, Some(record)) => {
                            // Each hostile about her beyond the two's reach: a strike of a fixed
                            // physical damage, and held by the kicks' roll (`0x50E6C0` at
                            // `0x512F6F`).
                            let (radius, damage) = arts::claw_quake(record, playing.level);
                            for &entity in &nearest.hostiles {
                                let Ok((_, at, mind, health)) = creatures.get(entity) else {
                                    continue;
                                };
                                let distance = to_f32(whole_distance(at.translation(), here));
                                if !mind.hostile()
                                    || health.current == 0
                                    || distance >= radius + to_f32(reach(mind))
                                {
                                    continue;
                                }
                                if knocks_back(&mut dice.0, playing.level, mind) {
                                    commands
                                        .entity(entity)
                                        .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                                        .entry::<Mind>()
                                        .and_modify(|mut mind| mind.stunned(arts::CLAW_HOLD));
                                }
                                // Its landing's record of the kind 0 (`0x51308A`), of fixed
                                // damages, which takes no hit chance (`0x56B939`, #4106).
                                hits.write(fight::Hit {
                                    share: 1.0,
                                    fixed: Some([damage, 0.0, 0.0, 0.0]),
                                    sure: true,
                                    marks: false,
                                    ..hit(entity, &playing)
                                });
                            }
                        }
                        _ => {
                            if let Ok((_, _, mind, health)) = creatures.get(playing.target)
                                && mind.hostile()
                                && health.current > 0
                            {
                                hits.write(hit(playing.target, &playing));
                                sparks.write(Spark {
                                    art: making.art,
                                    by: hero,
                                    on: playing.target,
                                });
                            }
                        }
                    }
                    // Its clip plays on to its end, the landing its act (#4203).
                    playing.act();
                } else if finished {
                    end(&mut commands);
                }
            }
            // The multi-shot ends as it starts, without a clip.
            Style::Volley | Style::Arrow => end(&mut commands),
            // Its strikes are `blades`'; it ends with its clip.
            Style::Blades => {
                if finished {
                    end(&mut commands);
                }
            }
            Style::Smite => {
                // Its target and the hero's hostiles nearer it than the two's reach, once
                // (`0x4FF0B0`).
                if playing.struck == 0
                    && playing
                        .points
                        .first()
                        .is_some_and(|&point| due(point, done))
                {
                    playing.struck = 1;
                    // The hostiles about the target, by their distance from it (`0x4FF0B0`).
                    let target = creatures.get(playing.target).ok();
                    let within = target.map_or(0, |(_, _, mind, _)| reach(mind));
                    let centre = target.map_or(here, |(_, at, ..)| at.translation());
                    let others: Vec<(Entity, Candidate)> = nearest
                        .hostiles
                        .iter()
                        .enumerate()
                        .filter_map(|(index, &entity)| {
                            let (_, at, mind, health) = creatures.get(entity).ok()?;
                            Some((
                                entity,
                                Candidate {
                                    id: u32::try_from(index).ok()?,
                                    distance: whole_distance(at.translation(), centre),
                                    reach: reach(mind),
                                    hostile: mind.hostile() && health.current > 0,
                                },
                            ))
                        })
                        .collect();
                    let target_id = others
                        .iter()
                        .find(|(entity, _)| *entity == playing.target)
                        .map(|&(_, c)| c.id);
                    let candidates: Vec<Candidate> = others.iter().map(|&(_, c)| c).collect();
                    let mut struck: Vec<Entity> = Vec::new();
                    if target.is_some() && target_id.is_none() {
                        struck.push(playing.target);
                    }
                    for id in arts::smitten(target_id, &candidates, within) {
                        if let Some(&(entity, _)) =
                            usize::try_from(id).ok().and_then(|index| others.get(index))
                        {
                            struck.push(entity);
                        }
                    }
                    info!("making: {} strikes {} creatures", making.art, struck.len());
                    for entity in struck {
                        hits.write(hit(entity, &playing));
                        sparks.write(Spark {
                            art: making.art,
                            by: hero,
                            on: entity,
                        });
                    }
                    // It plays on to its end after the stance (`0x4FFB3A`, #4264).
                    arts.start(making.art);
                    playing.act();
                } else if finished {
                    end(&mut commands);
                }
            }
            Style::Boon
            | Style::Frenzy
            | Style::Bolts
            | Style::Glance
            | Style::Ward
            | Style::WardSpells
            | Style::Form => {
                // Its effects on the hero at its point (`0x506770`), and its regeneration.
                if playing.struck == 0
                    && playing
                        .points
                        .first()
                        .is_some_and(|&point| due(point, done))
                {
                    playing.struck = 1;
                    for &id in crate::art_sounds::objects(making.art).1 {
                        points.write(crate::sfx::PlayAt {
                            sound: crate::sfx::Of::Id(id),
                            point: transform.translation,
                            rate: (0.5, crate::sfx::Roll::None),
                            factor: 1.0,
                        });
                    }
                    let boon = arts
                        .tables
                        .weapon_arts
                        .iter()
                        .find(|a| a.id == making.art)
                        .and_then(|record| {
                            // The Gladiator's 1016 by his skill 2 and his `a0`.
                            let glance = rules.glance_factor(
                                &arts.skills,
                                combat.map_or(0.0, |combat| combat.attributes[0]),
                            );
                            boon_of(arts, record, playing.level, (glance, flight_times))
                        });
                    // The soulcatcher and the Daemon's 1094 end as they give their effects.
                    let ends = boon.as_ref().is_some_and(|boon| boon.ends);
                    // An art of the launch type 2 made on a friend gives it its effects and its
                    // sights there (`0x5490B0`; 1015's target, the wards' objects at it; #3124).
                    let bearer = if launch(arts, making.art) == Some(2)
                        && creatures.contains(playing.target)
                    {
                        playing.target
                    } else {
                        hero
                    };
                    if let Some(boon) = boon {
                        info!("making: {} gives {bearer} {:?}", making.art, boon.effects);
                        // The soulcatcher's object 869 hangs at him for its effect's time,
                        // looping `DELF_SOULCATCHER_LOOP` from its start (`0x76AC5F`), its
                        // twirls over his neck (`soulcatchers`).
                        if let Some(&(_, seconds)) = boon
                            .effects
                            .iter()
                            .find(|(effect, _)| effect.id == arts::SOULCATCHER)
                        {
                            commands.entity(hero).with_child((
                                crate::hums::Hum(SOULCATCHER_LOOP),
                                crate::spells::Fades(seconds),
                                crate::soulcatchers::Catcher,
                                Transform::default(),
                            ));
                        }
                        // The Daemon's forms' object 1014 at his head for the form's time
                        // (`0x51A47B`; `demon_forms`).
                        if (1097..=1100).contains(&making.art)
                            && let Some(&(_, seconds)) = boon.effects.first()
                        {
                            commands.spawn((
                                crate::demon_forms::Form {
                                    bearer: hero,
                                    art: making.art,
                                    seconds,
                                },
                                DespawnOnExit(crate::game::AppState::InGame),
                            ));
                        }
                        // The Dwarf's war cry's sign 1150 on him for the boon's seconds
                        // (`0x51630A`; `war_cry_signs`), and its effects at half their values
                        // on each of his followers, the sign on those within 500 (#3431).
                        if making.art == 1089
                            && let Some(&(_, seconds)) = boon.effects.first()
                        {
                            crate::war_cry_signs::show(&mut commands, hero, seconds);
                            let effects = boon.effects.clone();
                            let at = transform.translation;
                            commands.queue(move |world: &mut World| {
                                crate::war_cry_signs::share(world, (hero, at), &effects);
                            });
                        }
                        // The Seraphim's energy bolts' two objects 844 at her hands for the
                        // effect's seconds (`0x504B96`, `0x504C4F`; `sera_sights`).
                        if making.art == 1019
                            && let Some(&(_, seconds)) = boon.effects.first()
                        {
                            crate::sera_sights::bolts(&mut commands, hero, seconds);
                        }
                        // The heroic courage's and the dagger stare's object 842 at their
                        // bearer for their effects' seconds, made with them (`0x500030`,
                        // `0x5002B5`; `glad_rings`, #4074).
                        if matches!(making.art, 1015 | 1016)
                            && let Some(&(_, seconds)) = boon.effects.first()
                        {
                            commands.spawn((
                                crate::glad_rings::Rings {
                                    bearer,
                                    art: making.art,
                                    seconds,
                                },
                                DespawnOnExit(crate::game::AppState::InGame),
                            ));
                        }
                        // The arrowproof's object 883 and the spellproof's 870 about him for
                        // their effects' seconds, made with them (`0x5085DE`, `0x50894B`;
                        // `dark_wards`).
                        if matches!(making.art, 1045 | 1046)
                            && let Some(&(_, seconds)) = boon.effects.first()
                        {
                            commands.spawn((
                                crate::dark_wards::Ward {
                                    bearer,
                                    arrows: making.art == 1045,
                                    seconds,
                                },
                                DespawnOnExit(crate::game::AppState::InGame),
                            ));
                        }
                        // The testosterone's and the adrenaline's two objects 864 at his hands'
                        // bones 21 and 22, made with their effects (`0x5080F0`, `0x5081CB`;
                        // `0x508396`, `0x508471`), each living the effects' time (the event's
                        // `+0x2C`), crackling red or yellow (`dark_sights`) and looping its sound.
                        if ADRENALINE.contains(&making.art)
                            && let Some(&(_, seconds)) = boon.effects.first()
                        {
                            for hand in ["Bip01 L Finger3", "Bip01 R Finger3"] {
                                commands.entity(hero).with_child((
                                    crate::hums::Hum(ADRENALINE_LOOP),
                                    crate::spells::Fades(seconds),
                                    Transform::default(),
                                ));
                                commands.spawn(crate::dark_sights::sight(
                                    crate::dark_sights::Sight {
                                        bearer: hero,
                                        kind: DarkSightKind::Crackle {
                                            red: making.art == ADRENALINE[0],
                                        },
                                        seconds,
                                        bone: Some(hand),
                                        follows: true,
                                    },
                                ));
                            }
                        }
                        // The frenzy's object 1019 at him, made with its effect 47 (`0x5160AA`),
                        // for the effect's time (its event's `+0x30`) and a second's fades.
                        if making.art == FRENZY
                            && let Some(&(effect, seconds)) = boon
                                .effects
                                .iter()
                                .find(|(effect, _)| effect.id == FRENZY_EFFECT)
                        {
                            // Its ribbons over his head (`dwarf_berserks`).
                            let whole = f32::from(i16::try_from(effect.whole).unwrap_or(i16::MAX));
                            crate::dwarf_berserks::show(&mut commands, hero, seconds, whole);
                            commands.entity(hero).with_child((
                                crate::hums::Hum(FRENZY_LOOP),
                                crate::spells::Fades(seconds + 1.0),
                                Transform::default(),
                            ));
                        }
                        commands
                            .entity(bearer)
                            .entry::<crate::effects::Effects>()
                            .or_default()
                            .and_modify(move |mut effects| {
                                effects.take_off(&boon.replaces);
                                for (effect, seconds) in boon.effects {
                                    effects.add(effect, seconds);
                                }
                            });
                    }
                    arts.start(making.art);
                    if ends {
                        // The Daemon's 1094 cuts its clip at its point with his form's stance,
                        // blended in over its blend at the rate 1.0, so 0.2 s (its second run's
                        // `0x593320`; seen, #3907).
                        if making.art == arts::FORM
                            && let Some(node) = clips.soaring_stand()
                        {
                            let blend = arts::clip_blend(FORM_BLEND, 1.0);
                            transitions
                                .play(&mut player, node, Duration::from_secs_f32(blend))
                                .repeat()
                                .set_speed(speed.0);
                        }
                        end(&mut commands);
                    }
                }
                if finished {
                    end(&mut commands);
                }
            }
            Style::Attacke => {
                // Its strikes at its points, then its clip plays on to its end, its last strike
                // its act (seen for 1059, docs/re/arts.md, "The click after the act", #4203).
                // With no hit points its act is marked at once and it plays on so too (#4264).
                let Some(&point) = playing.points.get(playing.struck) else {
                    if playing.points.is_empty() {
                        playing.act();
                    }
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                };
                if !due(point, done) {
                    if finished {
                        end(&mut commands);
                    }
                    continue;
                }
                // The Dwarf's with a gun fires at each point at its one target, alive or not, at
                // any distance (`0x514B62` to `0x514CA8`, `0x514E8F`).
                if making.art == arts::DWARF_ATTACKE {
                    fires.write(crate::sfx::Gunfire { shooter: hero });
                }
                if making.art == arts::DWARF_ATTACKE && gun_held {
                    if playing.struck == 0 {
                        arts.start(making.art);
                    }
                    if creatures.contains(playing.target) {
                        hits.write(hit(playing.target, &playing));
                    }
                    if places.contains(playing.target) {
                        sparks.write(Spark {
                            art: making.art,
                            by: hero,
                            on: playing.target,
                        });
                    }
                    playing.struck += 1;
                    if playing.struck >= playing.points.len() {
                        playing.act();
                    }
                    continue;
                }
                // Its target, else the first hostile creature within the reach and 45.
                let mut found: Vec<(Entity, Candidate)> = Vec::new();
                let candidate =
                    |index: usize, at: &GlobalTransform, mind: &Mind, health: &Health| Candidate {
                        id: u32::try_from(index).unwrap_or(u32::MAX),
                        distance: whole_distance(at.translation(), here),
                        reach: reach(mind),
                        hostile: mind.hostile() && health.current > 0,
                    };
                for (entity, at, mind, health) in &creatures {
                    let index = found.len();
                    found.push((entity, candidate(index, at, mind, health)));
                }
                let current = found
                    .iter()
                    .find(|(entity, _)| *entity == playing.target)
                    .map(|&(_, c)| c);
                // A target gone from the world ends the Gladiator's and the Daemon's at the next
                // tick, its clip playing on (`0x4FF827`, `0x5199E4`, #4264).
                if current.is_none() && arts::attacke_ends_with_target_gone(arts.kind) {
                    playing.struck = playing.points.len();
                    playing.stance = Some(1);
                    playing.act();
                    continue;
                }
                let others: Vec<Candidate> = found.iter().map(|&(_, c)| c).collect();
                let Some(chosen) = attacke_target(current, &others)
                    .and_then(|id| usize::try_from(id).ok())
                    .and_then(|index| found.get(index))
                    .map(|&(entity, _)| entity)
                else {
                    // With no target left for its next strike it plays the standing clip over
                    // its own, which empties its queued stance, marks its act and ends at the
                    // second tick, the Dwarf's at the next (docs/re/arts.md, "The art's later
                    // clips", "Which arts end at their act", #4264).
                    let blend = arts::clip_blend(arts::attacke_end_blend(arts.kind), 1.0);
                    transitions
                        .play(&mut player, standing, Duration::from_secs_f32(blend))
                        .repeat()
                        .set_speed(speed.0);
                    playing.struck = playing.points.len();
                    playing.stance = Some(arts::attacke_end_counted(arts.kind));
                    playing.act();
                    continue;
                };
                if playing.struck == 0 {
                    arts.start(making.art);
                }
                hits.write(hit(chosen, &playing));
                sparks.write(Spark {
                    art: making.art,
                    by: hero,
                    on: chosen,
                });
                // The Gladiator's bare-handed one holds its creature 3 s at least, as a knock does,
                // without ending what it does (the slot 210, `0x502711`, #3429).
                if making.art == opensacred_rules::casts::GLADIATORS_ATTACKE
                    && holding.is_none_or(|holding| holding.0.class == 0)
                {
                    commands
                        .entity(chosen)
                        .entry::<Mind>()
                        .and_modify(|mut mind| mind.held_at_least(BARE_ATTACKE_HOLD));
                }
                playing.target = chosen;
                playing.struck += 1;
                if playing.struck >= playing.points.len() {
                    playing.act();
                }
            }
            Style::Kick => {
                // One strike at its point, which may knock its target back; its clip plays on
                // to its end (#650). The Wood Elf's 1064 and the generic 1009 have none and
                // strike nothing, their regeneration not started (#3121).
                if playing.struck == 0 && playing.points.first().is_some_and(|&at| due(at, done)) {
                    playing.struck = 1;
                    if let Ok((_, _, mind, health)) = creatures.get(playing.target)
                        && health.current > 0
                    {
                        hits.write(hit(playing.target, &playing));
                        sparks.write(Spark {
                            art: making.art,
                            by: hero,
                            on: playing.target,
                        });
                        let knocks = knocks_back(&mut dice.0, playing.level, mind);
                        let record = arts.tables.weapon_arts.iter().find(|a| a.id == making.art);
                        if knocks
                            && let Some(left) = record.and_then(|record| {
                                arts::knockback(record, playing.level, mind.level)
                            })
                        {
                            hit_clip(&mut commands, playing.target, to_f32(left));
                            commands
                                .entity(playing.target)
                                .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                                .insert(Knocked {
                                    by: hero,
                                    from: here,
                                    left: to_f32(left),
                                    held: 0.0,
                                    throw: None,
                                    unheld: false,
                                });
                        }
                    }
                    arts.start(making.art);
                    playing.act();
                }
                if finished {
                    end(&mut commands);
                }
            }
            Style::Hardhit => {
                // One strike at its point, then its clip plays on to its end (seen for 1058,
                // docs/re/arts.md, "The art's end and the stance after it", #4203).
                if playing.struck == 0 && due(hardhit_point(&playing.points), done) {
                    // The Dwarf's fires a gun held at its point (`0x515298`).
                    if making.art == arts::DWARF_HARDHIT {
                        fires.write(crate::sfx::Gunfire { shooter: hero });
                    }
                    if creatures.get(playing.target).is_ok() {
                        hits.write(hit(playing.target, &playing));
                        sparks.write(Spark {
                            art: making.art,
                            by: hero,
                            on: playing.target,
                        });
                    }
                    arts.start(making.art);
                    playing.struck = 1;
                    playing.act();
                    // The Dwarf's cuts its clip with the standing clip and ends at the next tick
                    // (`0x515500`, `0x515507`, #4264).
                    if let Some(blend) = arts::hardhit_cut(making.art) {
                        transitions
                            .play(
                                &mut player,
                                standing,
                                Duration::from_secs_f32(arts::clip_blend(blend, 1.0)),
                            )
                            .repeat()
                            .set_speed(speed.0);
                        playing.stance = Some(1);
                    }
                } else if finished {
                    end(&mut commands);
                }
            }
            Style::Rundum | Style::Whirl => {
                // The Dwarf's with a gun fires at each of its clip's hit points, its target first,
                // the gathered three in turn, the fifth at no one, turning to each, and ends after
                // its last, its clip playing on (`0x515C21` to `0x516028`, #3122); each shot at
                // the world's first tick after its point, as its executor runs (seen, #3607).
                if making.art == arts::DWARF_RUNDUM && gun_held {
                    while tick.seconds.is_some()
                        && playing
                            .points
                            .get(playing.fired)
                            .is_some_and(|&point| due(point, done))
                    {
                        let shot = playing.fired;
                        let whom =
                            arts::gun_rundum_shot(shot, Some(playing.target), &playing.gathered)
                                .filter(|&whom| places.contains(whom));
                        // At an object of the shot's word, alive or not, at any distance; with
                        // none toward the order's point, striking nothing.
                        let at = whom
                            .and_then(|whom| places.get(whom).ok())
                            .map_or(playing.point, GlobalTransform::translation);
                        let toward = (at - here).with_y(0.0);
                        if toward.length() > f32::EPSILON {
                            transform.rotation = hero::facing(toward);
                        }
                        info!(
                            "making: {}'s shot {shot} with a gun at {whom:?}, {} gathered",
                            making.art,
                            playing.gathered.len()
                        );
                        fires.write(crate::sfx::Gunfire { shooter: hero });
                        if let Some(whom) = whom {
                            if creatures.contains(whom) {
                                hits.write(hit(whom, &playing));
                            }
                            sparks.write(Spark {
                                art: making.art,
                                by: hero,
                                on: whom,
                            });
                        }
                        // The first starts its regeneration, of the group 0 (`0x515FB3`).
                        if shot == 0 {
                            arts.start_with(making.art, 1.0, None);
                        }
                        playing.fired += 1;
                    }
                    if finished || playing.fired >= playing.points.len() {
                        end(&mut commands);
                    }
                    continue;
                }
                // The Gladiator's, and the Dwarf's without a gun, start their regeneration below
                // a part of the clip left, once, of the group 0 (`0x500CCC`, `0x51556D`; #3011,
                // #4073).
                if let Some(left) = arts::rundum_starts_late(making.art)
                    && !playing.regenerated
                    && due(1.0 - left, done)
                {
                    arts.start_with(making.art, 1.0, None);
                    playing.regenerated = true;
                }
                if finished {
                    end(&mut commands);
                    continue;
                }
                // It looks for the creatures about its bones as its executor runs, on the
                // world's tick (**hypothesis**, #617), the Gladiator's from 0.3 of its clip and
                // the Dwarf's without a gun from 0.4 (#4083).
                if !arts::rundum_looks(making.art, done) || tick.seconds.is_none() {
                    continue;
                }
                // The tables apart from the arts, whose regeneration each strike starts.
                let tables = std::sync::Arc::clone(&arts.tables);
                let Some(record) = tables.weapon_arts.iter().find(|a| a.id == making.art) else {
                    continue;
                };
                // About the effects' bone of the item in the right hand, else the hand's own,
                // its radius truncated; then about the bone of the item in the left hand, its
                // radius whole (docs/re/arts.md, "A `Rundum`'s run", #3120).
                let held_bone = |half: usize| {
                    wielded
                        .iter()
                        .find(|(_, hand, by)| by.0 == hero && hand.half() == half)
                        .and_then(|(model, ..)| {
                            bone(model, &WEAPON_BONES, &children, (&bones, &worn))
                        })
                };
                let hand = || bone(hero, &[HAND_BONE], &children, (&bones, &worn));
                for (point, truncated) in rundum_points((held_bone(1), hand), held_bone(0), here) {
                    let radius = |reach| {
                        let radius = rundum_radius(record, playing.level, reach);
                        if truncated { radius.trunc() } else { radius }
                    };
                    let found: Vec<(Entity, Candidate)> = creatures
                        .iter()
                        .enumerate()
                        .map(|(index, (entity, at, mind, health))| {
                            (
                                entity,
                                Candidate {
                                    id: u32::try_from(index).unwrap_or(u32::MAX),
                                    distance: whole_distance(at.translation(), point),
                                    reach: reach(mind),
                                    hostile: mind.hostile() && health.current > 0,
                                },
                            )
                        })
                        .collect();
                    let last = playing.last.and_then(|last| {
                        found
                            .iter()
                            .find(|(entity, _)| *entity == last)
                            .map(|&(_, c)| c.id)
                    });
                    let candidates: Vec<Candidate> = found.iter().map(|&(_, c)| c).collect();
                    if let Some(&(chosen, _)) = rundum_target(&candidates, radius, last)
                        .and_then(|id| usize::try_from(id).ok())
                        .and_then(|index| found.get(index))
                    {
                        hits.write(hit(chosen, &playing));
                        sparks.write(Spark {
                            art: making.art,
                            by: hero,
                            on: chosen,
                        });
                        playing.last = Some(chosen);
                        // A fifth of its time again for each new creature struck, by its class
                        // (`0x50F318`, `0x50758A`, `0x505434`, `0x50BAC7`, `0x50DA5D`; #2995).
                        if arts::rundum_hops(making.art) {
                            arts.start_with(making.art, arts::RUNDUM_HOP, Some(making.art));
                        }
                        // The whirling blow knocks back each creature it strikes by a kick's roll
                        // (`0x5038F0` at `0x50522A`), and so do the Dark Elf's 1065 and the
                        // generic 1000, 200 whatever its level (`0x5073CF`, #4066).
                        let knockback = if playing.style == Style::Whirl {
                            Some(to_f32(arts::whirl_knockback(record, playing.level)))
                        } else {
                            arts::rundum_knockback(making.art)
                        };
                        if let Some(left) = knockback
                            && let Ok((_, _, mind, _)) = creatures.get(chosen)
                            && knocks_back(&mut dice.0, playing.level, mind)
                        {
                            commands
                                .entity(chosen)
                                .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                                .insert(Knocked {
                                    by: hero,
                                    from: here,
                                    left,
                                    held: 0.0,
                                    throw: None,
                                    unheld: false,
                                });
                        }
                    }
                }
            }
        }
    }
}

/// Whether a line of sight or of flight leads from `here` to `there`, tested on the level `level`:
/// the straight way of the flyer's flag (`0x4FCC80`), over the water and the fences, which the
/// Dwarf's gun arts ask at their order, at their first run and of the creatures his `Rundum`
/// gathers (`0x4FD40D`, `0x51852B`, `0x518760`), and a gun's shot of its target (`0x4DD2B4`,
/// `attack`).
pub(crate) fn in_sight(
    here: Vec3,
    there: Vec3,
    level: crate::terrain::Level,
    heights: &crate::terrain::Heights,
) -> bool {
    crate::paths::straight(here.xz(), there.xz(), |cell| {
        heights.flown_onto(cell, level)
    })
}

/// The creatures that the Dwarf's `Rundum` with a gun, made from `here` on the level `level` at
/// `target`, gathers of the hero's list of hostiles `listed` (`crowd::Nearest`, nearest first:
/// each creature with its place, its reach with the hero and whether it lives and he may strike
/// it; `arts::gun_rundum_gathers`): up to three others alive that he may strike, nearer him than
/// 1,000 and in his line of sight ([`in_sight`]), in the list's order.
fn gathers(
    (here, level, target): (Vec3, crate::terrain::Level, Entity),
    listed: impl IntoIterator<Item = (Entity, Vec3, u32, bool)>,
    heights: &crate::terrain::Heights,
) -> Vec<Entity> {
    let listed: Vec<(Entity, Vec3, Candidate)> = listed
        .into_iter()
        .enumerate()
        .map(|(index, (entity, at, reach, hostile))| {
            let candidate = Candidate {
                id: u32::try_from(index).unwrap_or(u32::MAX),
                distance: whole_distance(at, here),
                reach,
                hostile,
            };
            (entity, at, candidate)
        })
        .collect();
    let of = |id: u32| usize::try_from(id).ok().and_then(|index| listed.get(index));
    let target = listed
        .iter()
        .find(|(entity, ..)| *entity == target)
        .map(|(_, _, candidate)| candidate.id);
    let candidates: Vec<Candidate> = listed.iter().map(|&(_, _, candidate)| candidate).collect();
    let sees = |candidate: &Candidate| {
        of(candidate.id).is_some_and(|&(_, at, _)| in_sight(here, at, level, heights))
    };
    arts::gun_rundum_gathers(target, &candidates, sees)
        .into_iter()
        .filter_map(|id| of(id).map(|&(entity, ..)| entity))
        .collect()
}

/// The points about which a `Rundum` looks for a creature in turn, and whether the radius of each
/// is truncated (docs/re/arts.md, "A `Rundum`'s run", #3120): the effects' bone of the item in the
/// right hand (`right`), else the hand's own (`hand`), else its place `here`, truncated; then the
/// bone of the item in the left hand (`left`), whole, where it has one.
fn rundum_points(
    (right, hand): (Option<Vec3>, impl FnOnce() -> Option<Vec3>),
    left: Option<Vec3>,
    here: Vec3,
) -> impl Iterator<Item = (Vec3, bool)> {
    let right = right.or_else(hand).unwrap_or(here);
    std::iter::once((right, true)).chain(left.map(|left| (left, false)))
}

/// Whether an art of the level in play `level` may knock back the creature of `mind` at all
/// (`0x4FC9D0` above 0, `arts::knockback_chance`), as the club arrow asks.
pub(crate) fn may_knock(level: u32, mind: &minds::Mind) -> bool {
    arts::knockback_chance(
        level,
        (mind.creature, mind.level),
        mind.flags & BOSS != 0,
        mind.big,
    ) > 0.0
}

/// Whether a kick's roll of 0 to 99, an art's of the level in play `level`, knocks back the
/// creature of `mind` (`0x4FC9D0`, `arts::knockback_chance`).
pub(crate) fn knocks_back(dice: &mut Rng, level: u32, mind: &Mind) -> bool {
    let chance = arts::knockback_chance(
        level,
        (mind.creature, mind.level),
        mind.flags & BOSS != 0,
        mind.big,
    );
    to_f32(dice.below(100)) < chance
}

/// The item in a hero's hand that its hurled blades strike with (`0x5038F0`): the one in its
/// right hand, else its left's (`+0x1D8`, `+0x1D4`), and its size (`items.pak +0x14`, 50 for 0,
/// `0x428CE0`); a hero without one strikes nothing with them.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Blade {
    pub right: bool,
    pub size: f32,
}

/// The bones whose point the hurled blades strike from, by the hand of the hero's [`Blade`]: the
/// hero's own socket of the item in that hand, else the hand.
fn blade_bones(blade: Blade) -> [&'static str; 2] {
    if blade.right {
        ["Bone_weapon_01", HAND_BONE]
    } else {
        ["Bone_weapon_02", "Bip01 L Hand"]
    }
}

/// The hurled blades' strikes (the Seraphim's 1054, `0x5038F0`), at each of the world's ticks
/// as its executor runs: the point of the hero's socket of its [`Blade`] (`0x44CA30` of
/// `Bone_weapon_01` or `Bone_weapon_02`), and the living creature nearest it that it touches by
/// the two sizes (`arts::blade_touches`, the creature's `arrows::Size`), where it is hostile and
/// not the one struck last, takes a strike of the art's level and factor and becomes the last.
/// The original takes the first object of its sectors' lists that the point touches
/// (`0x600340`), of any kind, and strikes nothing that tick where that is the last struck or one
/// it may not strike (`0x549000`); the nearest creature stands for the first.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their filters"
)]
fn blades(
    tick: Res<WorldTick>,
    mut heroes: Query<(Entity, &mut Playing, Option<&Blade>, Option<&Making>), Without<Dies>>,
    creatures: Query<
        (
            Entity,
            &GlobalTransform,
            &Mind,
            &Health,
            Option<&crate::arrows::Size>,
        ),
        (Without<Dies>, Without<Body>),
    >,
    (children, bones, worn): (Query<&Children>, Query<(&Name, &GlobalTransform)>, Worn),
    (mut hits, mut sparks): (MessageWriter<fight::Hit>, MessageWriter<Spark>),
) {
    if tick.seconds.is_none() {
        return;
    }
    for (hero, mut playing, blade, making) in &mut heroes {
        if playing.style != Style::Blades {
            continue;
        }
        let Some(blade) = blade.copied() else {
            continue;
        };
        let Some(point) = bone(hero, &blade_bones(blade), &children, (&bones, &worn)) else {
            continue;
        };
        let touched = creatures
            .iter()
            .filter(|&(.., health, _)| health.current > 0)
            .map(|(entity, at, mind, _, size)| {
                let distance = (at.translation() - point).xz().length();
                let size = size.map_or(opensacred_rules::arrows::SIZE, |size| size.0);
                (entity, mind.hostile(), distance, size)
            })
            .filter(|&(.., distance, size)| arts::blade_touches(distance, size, blade.size))
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((entity, true, ..)) = touched
            && Some(entity) != playing.last
        {
            hits.write(fight::Hit {
                fixed: None,
                sure: false,
                poison: false,
                ward: false,
                hurled: false,
                object: false,
                mount: false,
                marks: true,
                attacker: hero,
                target: entity,
                share: playing.factor,
                ranged: false,
                art: Some(playing.level),
            });
            if let Some(making) = making {
                sparks.write(Spark {
                    art: making.art,
                    by: hero,
                    on: entity,
                });
            }
            playing.last = Some(entity);
        }
    }
}

/// A hero's or a creature's flight of its jump (`0x44DED0`, `0x44DFE0`; the flowers' leap,
/// `creature_casts`, #2231): from `from` to `to` on the ground in
/// `time` seconds, `flown` of them gone, its height on the arc of `arts::arc` of the height
/// `peak` at its middle above the ground under it; and whether it `stops` at a cell of its way
/// that it may not pass (`arts::flight_stops`, by the flier's type).
#[derive(Component, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Leap {
    pub from: Vec3,
    pub to: Vec3,
    pub time: f32,
    pub flown: f32,
    pub peak: f32,
    pub stops: bool,
}

/// The art whose hit sparks a flight that a cell stops makes at its flier, the Dark Elf's
/// `Hardhit` (the event's `+0x3C` `0x42A`, `0x44E68D`).
const FLIGHT_STOP_SPARKS: u16 = 1066;

/// Flies each hero and each creature in its jump (`0x44DFE0`): along the line to its landing in
/// its flight's time, on its arc, and lands it there; one that stops ends its flight at the first
/// of the parts of its way that it tests each step (`arts::flight_samples`) whose cell it may not
/// pass (`terrain::Heights::passes`, `0x636A60`), on the ground where the last it passed put it,
/// with the Dark Elf's yellow hit sparks at its neck whatever its class (864 by the FX event
/// `0x59` of the bone 3 and the art 1066, `0x44E662`; #3203).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their components"
)]
pub(crate) fn leap(
    mut commands: Commands,
    time: Res<Time>,
    heights: Res<crate::terrain::Heights>,
    mut leapers: Query<(
        Entity,
        &mut Transform,
        Option<&Body>,
        Option<&crate::crowd::InTheWay>,
        &mut Leap,
    )>,
    mut sparks: MessageWriter<crate::hit_sparks::Spark>,
) {
    for (hero, mut transform, body, way, mut leap) in &mut leapers {
        let level = body.map_or_else(|| way.and_then(|way| way.level), Body::level);
        leap.flown += time.delta_secs();
        let t = if leap.time > 0.0 {
            (leap.flown / leap.time).min(1.0)
        } else {
            1.0
        };
        if leap.stops && t < 1.0 {
            let mut passed = None;
            let stopped = arts::flight_samples(t).any(|part| {
                let at = leap.from.lerp(leap.to, part);
                let passes = heights.passes(crate::paths::cell_of(at.x, at.z), level);
                if passes {
                    passed = Some(at);
                }
                !passes
            });
            if stopped {
                let at = passed.unwrap_or(transform.translation);
                let y = heights.standing(at.x, at.z, level).unwrap_or(at.y);
                transform.translation = Vec3::new(at.x, y, at.z);
                commands.entity(hero).remove::<Leap>();
                sparks.write(crate::hit_sparks::Spark {
                    art: FLIGHT_STOP_SPARKS,
                    by: hero,
                    on: hero,
                });
                debug!("making: {hero}'s flight ends at a cell it may not pass");
                continue;
            }
        }
        let ground = leap.from.lerp(leap.to, t);
        let y = heights
            .standing(ground.x, ground.z, level)
            .unwrap_or(ground.y);
        let up = crate::iso::height(arts::arc(leap.peak, t) * crate::iso::PIXELS_PER_MODEL_HEIGHT);
        transform.translation = Vec3::new(ground.x, y + up, ground.z);
        if t >= 1.0 {
            commands.entity(hero).remove::<Leap>();
        }
    }
}

/// A creature that a kick knocks back (`0x594D12`, the flag `0x20000` of `+0x200`): it slides
/// away from its kicker `by`, from its place `from` where it is gone, at
/// `arts::KNOCKBACK_SPEED` until it has gone `left` (`+0x24D`), doing nothing else; its walk
/// and strike are ended as it is knocked. One thrown (`throw`, the Dwarf's 1083) flies its flight
/// instead, striking what it meets, and is held as a stunned creature is.
#[derive(Component, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Knocked {
    #[serde(with = "crate::names::required")]
    pub by: Entity,
    pub from: Vec3,
    pub left: f32,
    /// How long it is held at least beyond the event's own 3 s (the roar's,
    /// `opensacred_rules::minds::Mind::knocked`), 0 for the others; a thrown one's whole hold.
    pub held: f32,
    pub throw: Option<arts::Flight>,
    /// Whether it is held not at all, the cannon's (`opensacred_rules::minds::Mind::knocked_unheld`,
    /// #3430).
    pub unheld: bool,
}

impl bevy::ecs::entity::MapEntities for Leap {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, _: &mut E) {}
}

/// A leap of an art in its flight, which a save keeps (#3764).
impl crate::doings::Saves for Leap {
    type Saved = Leap;

    fn saved(&self, _: &crate::doings::Moment) -> Option<Self> {
        Some(*self)
    }

    fn again(saved: Self, _: &crate::doings::Moment) -> Option<Self> {
        Some(saved)
    }
}

impl bevy::ecs::entity::MapEntities for Knocked {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.by = mapper.get_mapped(self.by);
    }
}

/// A creature knocked back by an art, which a save keeps with its knocker by its name (#3764).
impl crate::doings::Saves for Knocked {
    type Saved = Knocked;

    fn saved(&self, _: &crate::doings::Moment) -> Option<Self> {
        Some(*self)
    }

    fn again(saved: Self, _: &crate::doings::Moment) -> Option<Self> {
        Some(saved)
    }
}

/// A creature's flags word's bit of a boss (`+0x1F4` bit `0x80000`).
const BOSS: u32 = 0x80000;

/// Plays the hit clip of the creature `entity` that a knock of `strength` reaches, its slot 175 at
/// three times the rate over its clip in play from the weight 0.25 whatever the creature, where
/// the strength is above 10 (`0x593770`; `opensacred_rules::arts::knock_plays_hit_clip`, #3141,
/// `hit_clips`, #3637): the kicks', the roar's, the cannon's and the blast's.
pub(crate) fn hit_clip(commands: &mut Commands, entity: Entity, strength: f32) {
    if arts::knock_plays_hit_clip(strength) {
        crate::hit_clips::ask_clip(commands, entity, arts::HIT_CLIP_WEIGHT);
    }
}

/// Slides each knocked-back creature away from its kicker at every frame (`0x594D12`): a step of
/// `arts::KNOCKBACK_SPEED` times the frame's time, at most `arts::KNOCKBACK_STEP` of it, taken
/// from what is left; the step moves it where it may stand on its level, else it stays; with
/// nothing left it is free again. A creature that dies knocked slides on dead, on the level it
/// died on, as the original's step runs on a corpse (`0x5941A0`, #4076).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn knock(
    mut commands: Commands,
    time: Res<Time>,
    heights: Res<crate::terrain::Heights>,
    places: Query<&GlobalTransform>,
    mut knocked: Query<(
        Entity,
        &mut Transform,
        &mut Knocked,
        (
            Option<&crate::crowd::InTheWay>,
            Option<&crate::npcs::Corpse>,
        ),
        Option<&crate::arrows::Size>,
    )>,
    others: Query<(Entity, &Transform, &Mind, &Health), (Without<Knocked>, Without<Dies>)>,
    mut hits: MessageWriter<fight::Hit>,
) {
    let dt = time.delta_secs().min(arts::KNOCKBACK_STEP);
    for (entity, mut transform, mut knock, (way, corpse), size) in &mut knocked {
        let Some(level) = way
            .map(|way| way.level)
            .or_else(|| corpse.map(|corpse| corpse.level))
        else {
            continue;
        };
        if let Some(mut flight) = knock.throw {
            // A thrown creature flies its flight; a cell it may not enter stops it, the ground
            // ends its flight (`0x44DFE0`).
            let ground = crate::backbreaker::fly(
                &mut transform,
                &mut flight,
                &heights,
                level,
                time.delta_secs(),
            );
            // The first creature it meets, alive, not big, not flying, nearer than the two
            // sizes: struck by its thrower, his ordinary strike, which lands without a roll as his
            // art has ended (`0x56B130`), thrown on along its way, held 2 s; it keeps 0.9 of its
            // speed (`0x44DFE0`'s blows).
            let own = size.map_or(crate::arrows::size(0), |size| size.0);
            let here = transform.translation.xz();
            if let Some((other, at)) = others
                .iter()
                .filter(|&(e, _, mind, health)| {
                    e != entity && e != knock.by && !mind.big && health.current > 0
                })
                .map(|(e, at, ..)| (e, at.translation))
                .find(|(_, at)| (at.xz() - here).length() < own + crate::arrows::size(0))
            {
                let to_it = (at.xz() - here).into();
                debug!("making: {entity} thrown knocks {other} over");
                hits.write(fight::Hit {
                    attacker: knock.by,
                    target: other,
                    share: 1.0,
                    ranged: false,
                    art: None,
                    fixed: None,
                    sure: true,
                    poison: false,
                    ward: false,
                    hurled: false,
                    object: false,
                    mount: false,
                    marks: true,
                });
                // Its dying clip at the rate 1.0 (`0x44DFE0`'s blows, #3141).
                commands
                    .entity(other)
                    .remove::<(crate::npcs::Walk, crate::npcs::Strikes)>()
                    .insert((
                        Knocked {
                            by: knock.by,
                            from: knock.from,
                            left: 0.0,
                            held: arts::BOWL_HOLD,
                            throw: Some(arts::bowled(flight.velocity, to_it)),
                            unheld: false,
                        },
                        crate::npcs::ScriptClip::fall(arts::BOWLED_CLIP),
                    ));
                // Its burning light for its hold's 2 s (the blows' object 816, #3142).
                crate::holding_sights::burn(&mut commands, other, arts::BOWL_HOLD);
                flight.velocity = flight.velocity.map(|v| v * arts::BOWL_KEEPS);
            }
            if flight.landed() {
                transform.translation.y = ground;
                commands.entity(entity).remove::<Knocked>();
            } else {
                knock.throw = Some(flight);
            }
            continue;
        }
        if knock.left <= 0.0 {
            commands.entity(entity).remove::<Knocked>();
            continue;
        }
        let from = places
            .get(knock.by)
            .map_or(knock.from, GlobalTransform::translation);
        let away = (transform.translation - from)
            .with_y(0.0)
            .normalize_or_zero();
        let step = arts::KNOCKBACK_SPEED * dt;
        knock.left -= step;
        let to = transform.translation + away * step;
        let cell = crate::paths::cell_of(to.x, to.z);
        if heights.walkable_on((cell.0, cell.1), level) {
            transform.translation.x = to.x;
            transform.translation.z = to.z;
        }
    }
}

/// A new order to make an art is taken anew from where the hero stands ([`OnTheWay`]).
fn ordered(made: On<Insert<Making>>, mut commands: Commands) {
    commands.entity(made.entity).remove::<OnTheWay>();
}

/// A creature knocked back leaves its fight and is held until its timer fires with its slide
/// over (`0x531AF7`, `opensacred_rules::minds::Mind::knocked`), at each knockback.
fn held(knocked: On<Insert<Knocked>>, mut minds: Query<(&mut Mind, &Knocked)>) {
    if let Ok((mut mind, knock)) = minds.get_mut(knocked.entity) {
        if knock.throw.is_some() {
            mind.stunned(knock.held);
        } else if knock.unheld {
            mind.knocked_unheld();
        } else {
            mind.knocked(knock.held);
        }
    }
}

/// The sounds of the Dwarf's guns' objects at him, each once as it starts: the flames' 1016
/// `DWARF_FLAMMENWERFER` (`0x516C36`, `0x7B3EFB`), the mortar's grenade's 1018
/// `DWARF_MOERSER_ABSCHUSS` (`0x516A4A`, `0x7B577E`) and the cannon's flash's 1017
/// `DWARF_KANONE_ABSCHUSS` (`0x5172F0`, `0x7B4AD8`); their sights are `dwarf_fires`'.
const FLAMER_SOUND: u32 = 2113;
const MORTAR_SOUND: u32 = 2114;
const CANNON_SOUND: u32 = 2116;
/// How long the Gladiator's bare-handed `Attacke` holds its creature at least, in seconds (the
/// float 3.0 at `0x890768`, `0x502711`).
const BARE_ATTACKE_HOLD: f32 = 3.0;

/// A gun's object's sound at `at`.
fn gun_sound(points: &mut MessageWriter<crate::sfx::PlayAt>, sound: u32, at: Vec3) {
    points.write(crate::sfx::PlayAt {
        sound: crate::sfx::Of::Id(sound),
        point: at,
        rate: (0.5, crate::sfx::Roll::None),
        factor: 1.0,
    });
}

/// A whole number of world units as a float.
fn to_f32(value: u32) -> f32 {
    f32::from(u16::try_from(value).unwrap_or(u16::MAX))
}

/// The hero's making of its arts.
pub struct MakingPlugin;

/// The Seraphim's whirling blow, whose bit `0x800000` spins her heading while it runs.
const WHIRLING_BLOW: u16 = 1020;
/// How fast it spins her heading, in degrees a second (`0x890B54`).
const WHIRL_SPIN: f32 = 1_000.0;

/// Spins the heading of a hero who makes the whirling blow 1020 by [`WHIRL_SPIN`] a second of the
/// frame's time while it runs, as its bit `0x800000` turns her at each frame of her animation's
/// step (`0x594C8F`; docs/re/arts.md, "The Seraphim's", #3435).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's query carries its filters"
)]
fn spin(
    time: Res<Time>,
    mut heroes: Query<(&mut Transform, &Making), (With<Playing>, With<Body>)>,
) {
    for (mut transform, making) in &mut heroes {
        if making.art == WHIRLING_BLOW {
            transform.rotate_y(WHIRL_SPIN.to_radians() * time.delta_secs());
        }
    }
}

impl Plugin for MakingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Selected>()
            .insert_resource(Dice(crate::seed::dice(2)))
            .add_systems(
                Update,
                (
                    aim.in_set(Control)
                        .in_set(crate::frame::OnWorld)
                        .before(hero::steer),
                    make.in_set(Made)
                        .after(hero::steer)
                        .before(hero::take_orders),
                    blades.after(make),
                    leap.after(make),
                    spin.after(make),
                )
                    .in_set(Unpaused)
                    .in_set(Step::HeroMove),
            )
            .add_systems(Update, knock.in_set(Unpaused).in_set(Step::HeroMove))
            .add_observer(held)
            .add_observer(ordered);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_on_another_floor_is_refused_where_either_stands_above_the_ground() {
        let floor = Some((0, 0, 1));
        // Both on the ground, or both on one floor: made.
        assert!(!point_refused(None, None));
        assert!(!point_refused(floor, floor));
        // From a floor at the ground outside, or from the ground at a floor: refused (#3857).
        assert!(point_refused(floor, None));
        assert!(point_refused(None, floor));
        assert!(point_refused(floor, Some((0, 0, 2))));
    }

    #[test]
    fn an_art_acts_only_once_its_first_clip_has_blended_in() {
        let mut world = World::new();
        let target = world.spawn_empty().id();
        // The Dwarf's 1080 bare-handed: its hit point at 0.015 of a clip of 3.98 s, its blend
        // 0.2 s (docs/re/arts.md, "The wait for the clip's blend").
        let mut playing = Playing {
            style: Style::Attacke,
            node: AnimationNodeIndex::new(7),
            length: 3.98,
            seconds: 3.98,
            point: Vec3::ZERO,
            points: vec![0.015],
            struck: 0,
            fired: 0,
            gathered: Vec::new(),
            regenerated: false,
            target,
            last: None,
            level: 1,
            factor: 1.0,
            resume: false,
            clip: None,
            graph: AssetId::default(),
            played: 0.0,
            figures: Vec::new(),
            acted: None,
            stance: None,
            blend: 0.2,
        };
        // Past its point at 0.1 s, but blending: it waits.
        assert!(!playing.blended(0.1 / 3.98));
        assert!(!playing.blended(0.199 / 3.98));
        // The blend has run just after 0.2 s, and from then on it waits no more, a later
        // clip's start included.
        assert!(playing.blended(0.201 / 3.98));
        assert!(playing.blended(0.0));
        // A cast's, with no blend, never waits.
        playing.blend = 0.0;
        assert!(playing.blended(0.0));
    }

    #[test]
    fn an_art_playing_plays_its_clip_again_after_a_load_its_hits_counted_on() {
        use crate::doings::{Moment, Saves};
        let mut world = World::new();
        let (target, gone) = (world.spawn_empty().id(), Entity::PLACEHOLDER);
        let playing = Playing {
            style: Style::Hardhit,
            node: AnimationNodeIndex::new(7),
            length: 1.2,
            seconds: 0.8,
            point: Vec3::ZERO,
            points: vec![0.4],
            struck: 1,
            fired: 0,
            gathered: vec![target, gone],
            regenerated: true,
            target,
            last: Some(gone),
            level: 3,
            factor: 1.0,
            resume: false,
            clip: None,
            graph: AssetId::default(),
            played: 0.0,
            figures: Vec::new(),
            acted: Some(1),
            stance: Some(1),
            blend: 0.0,
        };
        let saved = playing.saved(&Moment::default()).unwrap();
        let text = crate::saves::text_of(&saved).unwrap();
        let back = Playing::again(ron::from_str(&text).unwrap(), &Moment::default()).unwrap();
        assert!(back.resume);
        // Its clip plays again from its start: no act nor stance counted from before the save.
        assert_eq!((back.acted, back.stance), (None, None));
        assert_eq!(
            (back.node, back.struck, back.regenerated),
            (playing.node, 1, true)
        );
        assert_eq!((back.gathered.clone(), back.last), (vec![target], None));
        assert!((back.length / back.seconds - 1.5).abs() < 1e-6);
    }

    #[test]
    fn a_knock_above_10_plays_the_hit_clip_and_a_weaker_none() {
        let mut world = World::new();
        let strong = world.spawn_empty().id();
        let weak = world.spawn_empty().id();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        {
            let mut commands = Commands::new(&mut queue, &world);
            hit_clip(&mut commands, strong, 1_000.0);
            hit_clip(&mut commands, weak, 10.0);
        }
        queue.apply(&mut world);
        // Laid over the clip in play from 0.25 whatever the creature (#3637).
        assert_eq!(
            world.get::<crate::hit_clips::HitClipAsked>(strong),
            Some(&crate::hit_clips::HitClipAsked {
                weight: 0.25,
                layers: 1
            })
        );
        assert!(world.get::<crate::hit_clips::HitClipAsked>(weak).is_none());
    }

    #[test]
    fn a_rundum_looks_about_the_right_blade_then_the_left_one() {
        let (right, hand, left, here) = (Vec3::X, Vec3::Y, Vec3::Z, Vec3::ONE);
        let points = |r, h: Option<Vec3>, l| rundum_points((r, || h), l, here).collect::<Vec<_>>();
        assert_eq!(
            points(Some(right), Some(hand), Some(left)),
            [(right, true), (left, false)]
        );
        // No weapon's bone in the right hand: the hand's own; the left's alone without its hand.
        assert_eq!(points(None, Some(hand), None), [(hand, true)]);
        assert_eq!(
            points(None, None, Some(left)),
            [(here, true), (left, false)]
        );
    }

    /// Sector (0, 0) walked on, but for the column of cells 3, open at the row `gap` if any.
    fn column_walled(gap: Option<usize>) -> crate::terrain::Heights {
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
                let wall = k % SIDE == 3 && Some(k / SIDE) != gap;
                cell(if wall { 0x41 } else { 0x40 })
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

    #[test]
    fn an_art_on_an_enemy_wants_a_line_of_sight_or_a_way() {
        let at = |x: f32, y: f32| crate::iso::ground(x + 0.5, y + 0.5);
        let walled = column_walled(None);
        // On the same side, the line.
        assert!(enemy_reached((at(5.0, 5.0), None), at(9.0, 5.0), &walled));
        // Beyond the wall, neither a line nor a way (#3361).
        assert!(!enemy_reached((at(1.0, 5.0), None), at(6.0, 5.0), &walled));
        // A gap down the wall: no line, but a way.
        let gapped = column_walled(Some(20));
        assert!(enemy_reached((at(1.0, 5.0), None), at(6.0, 5.0), &gapped));
    }

    #[test]
    fn the_dwarfs_gun_rundum_gathers_the_hostiles_in_his_sight() {
        let at = |x: f32, y: f32| crate::iso::ground(x + 0.5, y + 0.5);
        let walled = column_walled(None);
        let mut world = World::new();
        let [target, behind, dead, far, near, nearer, next] =
            std::array::from_fn(|_| world.spawn_empty().id());
        let here = at(5.0, 5.0);
        // Nearest first: its target, one behind the wall, one dead, one 1,000 off or more, and
        // three in his sight, of which the first two fill the slots left.
        let listed = [
            (target, at(6.0, 5.0), 60, true),
            (behind, at(1.0, 5.0), 60, true),
            (dead, at(7.0, 5.0), 60, false),
            (near, at(8.0, 5.0), 60, true),
            (nearer, at(9.0, 5.0), 60, true),
            (next, at(10.0, 5.0), 60, true),
            (far, here + Vec3::X * 1_000.0, 60, true),
        ];
        assert_eq!(
            gathers((here, None, target), listed, &walled),
            [near, nearer, next]
        );
        // The wall gapped, the one behind it is in sight.
        let gapped = column_walled(Some(5));
        assert_eq!(
            gathers((here, None, target), listed, &gapped),
            [behind, near, nearer]
        );
        // Only the target listed: none.
        assert!(gathers((here, None, target), listed.into_iter().take(1), &walled).is_empty());
    }

    #[test]
    fn a_flight_that_a_wall_stops_sparks_at_its_flier() {
        use opensacred_data::world::{Cell, SIDE, Sector};
        use std::time::Duration;
        #[derive(Resource, Default)]
        struct Seen(Vec<crate::hit_sparks::Spark>);
        fn seen(mut sparks: MessageReader<crate::hit_sparks::Spark>, mut seen: ResMut<Seen>) {
            seen.0.extend(sparks.read().copied());
        }
        // The ground of sector (0, 0) walked on, but for the column of cells 3.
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
            .map(|k| cell(if k % SIDE == 3 { 0x41 } else { 0x40 }))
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
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(50),
            ))
            .insert_resource(heights)
            .init_resource::<Seen>()
            .add_message::<crate::hit_sparks::Spark>()
            .add_systems(Update, (leap, seen).chain());
        let at = |cells: f32| Vec3::new(cells * crate::iso::CELL, 0.0, 30.0);
        // A hero's flight from the column 1 to the 5, over the wall, stops there with the sparks;
        // one within the open ground lands with none.
        for (to, sparked) in [(5.5, true), (2.5, false)] {
            app.world_mut().resource_mut::<Seen>().0.clear();
            let flier = app
                .world_mut()
                .spawn((
                    Transform::from_translation(at(1.5)),
                    Leap {
                        from: at(1.5),
                        to: at(to),
                        time: 0.5,
                        flown: 0.0,
                        peak: 0.0,
                        stops: true,
                    },
                ))
                .id();
            for _ in 0..15 {
                app.update();
            }
            let expected = if sparked {
                vec![crate::hit_sparks::Spark {
                    art: FLIGHT_STOP_SPARKS,
                    by: flier,
                    on: flier,
                }]
            } else {
                Vec::new()
            };
            assert_eq!(app.world().resource::<Seen>().0, expected);
            // Stopped short of the wall, or landed on its point.
            let x = app.world().get::<Transform>(flier).map(|t| t.translation.x);
            let landed = |x: f32| (x - to * crate::iso::CELL).abs() < 1.0;
            assert!(x.is_some_and(|x| x < 3.0 * crate::iso::CELL && landed(x) != sparked));
        }
    }

    #[test]
    fn a_wearers_bone_is_its_own_not_its_worn_items() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let at = |y: f32| GlobalTransform::from_translation(Vec3::Y * y);
        let wearer = world.spawn(GlobalTransform::IDENTITY).id();
        world.spawn((Name::new(HAND_BONE), at(60.0), ChildOf(wearer)));
        // The worn item's node of the same name, at its rest pose, its last child, met first.
        let piece = world
            .spawn((
                crate::npcs::WornBy(wearer),
                GlobalTransform::IDENTITY,
                ChildOf(wearer),
            ))
            .id();
        world.spawn((Name::new(HAND_BONE), at(-36.0), ChildOf(piece)));
        let found = world
            .run_system_once(
                move |children: Query<&Children>,
                      bones: Query<(&Name, &GlobalTransform)>,
                      worn: Worn| {
                    bone(wearer, &[HAND_BONE], &children, (&bones, &worn))
                },
            )
            .ok()
            .flatten();
        assert_eq!(found, Some(Vec3::Y * 60.0));
    }

    #[test]
    fn the_heroes_arts_play_their_models_clips_with_their_hit_points() {
        let slots = Slots::of([
            (211, "SERA_SPECIAL_MULTI_1H"),
            (153, "SERA_ATTACK_SPECIAL10"),
        ]);
        let points = HashMap::from([(
            "SERA_SPECIAL_MULTI_1H".to_owned(),
            vec![0.137, 0.228, 0.316, 0.454, 0.577, 0.726, 0.747, 0.0],
        )]);
        let clips = clips(1, 1, Some(&slots), &points);
        let attacke = clips.iter().find(|c| c.style == Style::Attacke).unwrap();
        assert_eq!(attacke.clip.as_deref(), Some("SERA_SPECIAL_MULTI_1H"));
        assert_eq!((attacke.points.len(), attacke.rate), (7, 0.73));
        let rundum = clips.iter().find(|c| c.style == Style::Rundum).unwrap();
        assert!(rundum.points.is_empty());
        // Her `Hardhit` plays one of the attack's clips.
        let hardhit = clips.iter().find(|c| c.style == Style::Hardhit).unwrap();
        assert_eq!(hardhit.clip, None);
        // The Mage, whose weapon arts' executor is not read, has none of those; his spells play
        // the clip of their slot whatever he holds, at their own rate (#872).
        assert!(super::clips(3, 1, Some(&slots), &points).is_empty());
        let mage = Slots::of([(155, "MAGE_CAST_MAGIC02"), (161, "MAGE_CAST_MAGIC08")]);
        let casts = super::clips(3, 4, Some(&mage), &points);
        let fireball = arts::style(spells::FIREBALL).unwrap();
        let cast = casts.iter().find(|c| c.style == fireball).unwrap();
        assert_eq!(cast.clip.as_deref(), Some("MAGE_CAST_MAGIC02"));
        assert!(cast.fixed && cast.rate == 1.0);
        assert_eq!(
            casts.iter().map(|c| c.style).collect::<Vec<_>>(),
            [Style::Cast(155), Style::Cast(161)]
        );
    }

    #[test]
    fn the_mortar_wants_its_point_on_the_makers_floor_and_a_straight_way_in_a_dungeon() {
        let cell = crate::iso::CELL;
        let here = Vec3::new(0.5, 0.0, 0.5) * cell;
        let point = Vec3::new(6.5, 0.0, 0.5) * cell;
        // A wall across the line at the cell 3.
        let walkable = |(x, _): crate::paths::Cell| x != 3;
        let floor = Some((1, 2, 0));
        // Outside a dungeon the shell flies over the wall.
        assert!(mortar_reaches((here, None), (point, None), false, walkable));
        // In one it wants a straight way.
        assert!(!mortar_reaches((here, None), (point, None), true, walkable));
        assert!(mortar_reaches((here, None), (point, None), true, |_| true));
        // Its point on another floor than the maker's, never.
        assert!(!mortar_reaches((here, None), (point, floor), false, |_| {
            true
        }));
        assert!(!mortar_reaches((here, floor), (point, None), true, |_| {
            true
        }));
        assert!(mortar_reaches((here, floor), (point, floor), true, |_| {
            true
        }));
    }

    #[test]
    fn a_point_wants_a_straight_way_a_place_to_stand_and_the_makers_floor() {
        let cell = crate::iso::CELL;
        let here = Vec3::new(0.5, 0.0, 0.5) * cell;
        let point = Vec3::new(6.5, 0.0, 0.5) * cell;
        let floor = Some((1, 2, 0));
        let open = |_| true;
        assert!(point_reached((here, None), (point, None), (open, open)));
        // A wall across the line at the cell 3, wherever.
        assert!(!point_reached(
            (here, None),
            (point, None),
            (|(x, _)| x != 3, open)
        ));
        // The water there, which the line flies over and nothing stands on (#3358).
        assert!(point_reached(
            (here, None),
            (point, None),
            (open, |(x, _)| x != 3)
        ));
        // The point's own cell not to be stood on.
        assert!(!point_reached(
            (here, None),
            (point, None),
            (open, |(x, _)| x != 6)
        ));
        // Another floor than the maker's.
        assert!(!point_reached((here, None), (point, floor), (open, open)));
        assert!(point_reached((here, floor), (point, floor), (open, open)));
    }
}
