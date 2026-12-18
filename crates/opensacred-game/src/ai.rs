//! The creatures' life and their way of fighting (docs/re/ai.md): each is dormant until its own
//! timer or the hero's look wakes it, and dormant again farther from the hero than its range
//! (`Mind::range`: the townsfolk's by the zoom, the others' 1,500); a
//! hostile creature in the hero's reach steps about by the idle action (`0x54EA30`), a group's
//! members together; a peaceful animal awake flees, steps away and strolls about home, and a
//! guard keeps its post, and a townsperson rolls what it does next at each of the hero's looks,
//! by their behaviours (`0x4EF150`); a creature that shares its cell with another parts from it,
//! and one that walks into the hero's way steps aside. An awake hostile creature that the test of
//! the levels sends at the hero, or that has the hero within its reach, comes at it from up to
//! 800 along a straight line of walkable cells and keeps the band of its reach, where it strikes;
//! wounded it flees, and too far from home it goes back ([`pursue`],
//! docs/decisions/fight.md, "Pursuit's chain and wait"); the second to the fourth of the
//! hero's hostiles beside the nearest take their places about the hero for a tick; one with a
//! ranged weapon keeps 300 to 800 from the hero and shoots, goes to melee when the hero attacks it
//! from near and takes a bow again beyond its reach (`npcs::Rearms`, docs/decisions/fight.md,
//! "Archers' melee switch and rearming"); one that the test holds back goes dormant again and steps
//! about as one beyond it.
//! Without a straight line or a way to the hero, a creature goes for the nearest closed door of
//! its sector that a hero turned, and opens it ([`open`], docs/decisions/fight.md, "Doors' measured
//! points and giving up").
//! The creatures of hostile sides fight one another (#630): a guard awake attacks the nearest
//! creature hostile to it within 500, and an idle hostile creature's look may take for its foe
//! instead of the hero a creature of its sector (`minds::Mind::think`); they fight as they fight
//! the hero, in melee or at range (#670; docs/re/ai.md, "Foes among the creatures").
//! By night the guards and the townsfolk take torches into their left hands, and put them away by
//! day (#61; docs/re/ai.md, "The torches by night").
//! A caster decides its cast before its pursuit (`minds::Mind::cast`, #1852): `creature_casts`
//! casts its spell, `creature_arts` makes its art, its leap, its daggers and its stare, and its
//! blink moves it here.
//! A struck creature raises its group's alarm ([`alarm`], #669), a creature that first sees the
//! hero runs its sight function ([`sight`], #2475), and one of a dialogue that stands turns to
//! the hero ([`face`], #2543).
//! The decisions are the rules' (`opensacred_rules::minds`); this module keeps the minds as
//! components, reads the world for them and carries them out: the walks, the strikes, the shots,
//! the doors, the lines and the turns. They decide at each of the world's ticks alone
//! (`frame::WorldTick`, `0x5375C0`, #617), as the original's creatures' updates run, while their
//! walks and clips go on at every frame.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
pub use opensacred_rules::minds::of_type;
use opensacred_rules::minds::{
    self, AT_THE_DOOR, AT_THE_DOOR_POINT, BEHAVES_WITHIN, Blocked, Child, Decision, DoorSeen,
    Entry, Evening, Foe, Pursues, Pursuit, Senses, Spot, TakeUp, Walking, Why, activity, child,
    daemon_fear, daemon_near, door_in_the_way, evening_way, follow, opens, runs_from, steps_off,
    townsperson, trader_for,
};
use opensacred_rules::ways::DoorPoints;

use crate::buildings::Layered;
use crate::crowd::{Crowd, InTheWay, Nearest};
use crate::daynight::{Clock, Phase};
use crate::frame::Step;
use crate::hero::Body;
use crate::lines::Says;
use crate::npcs::{Door, Npcs, Object, Plays, PutAt, Rearms, Strikes, Swing, Talks, Walk};
use crate::paths;
use crate::spawning::Rng;
use crate::terrain::{Heights, Level};
use houses::*;
pub use partners::Ran;
use partners::*;
use struck::turn_on_attackers;

/// The sparks of a flyer's swoop and a rider's pass at their target: the object 842 made there
/// with the art 1002, whose start bursts its plain 600 green sparks at the target's neck and
/// lights the night at it (`0x4E28A4`, `0x4E2FE6`; docs/re/effects.md, "The hit sparks"), as
/// `hit_sparks` bursts the Gladiator's awe's (the trample's); not 1002, whose strikes `hit_sparks`
/// bursts as the Wood Elf's.
const PASS_SPARKS: u16 = crate::trample::TRAMPLE_SPARKS;
/// How near a trader a townsperson that visits it stops (`0x4EE660`, `+0x176`).
const AT_THE_TRADER: f32 = 150.0;
/// How near a child at play the other idle children follow it (`0x4F2AD7`, `0x4EE820`).
const PLAYMATES: f32 = 600.0;
/// The cells' flag of a settlement's ground (`+0x1E` bit 1, docs/02 §5.2).
const SETTLEMENT: u8 = 0x2;
/// How near a hostile of the hero's puts a townsperson in danger (`0x4F0BDA`).
const DANGER: f32 = 800.0;
/// How far a townsperson takes the nearest door, on the evening's way, going in and going dormant
/// in a house (`0x4F1068`, `0x4F39BF`, `0x4EEFCB`), and the cells about a door it goes in to and
/// out to, in how many tries (`0x4EE300`, `0x4F1AB9`).
const DOOR_WITHIN: f32 = 1_500.0;
/// How near a townsperson the nearest door of its own sector is taken before those of the
/// sectors about it (`0x4EE4AE`–`0x4EE4C1`).
const OWN_SECTORS_DOOR: f32 = 300.0;
const INDOORS: (i32, i32) = (2, 9);
const OUTDOORS: (i32, i32) = (-4, 5);
const DOOR_TRIES: usize = 15;
/// The shade of the children's lines, green (**hypothesis**), and of the townsfolk's fear of the
/// Daemon, red (`0xFFFF3030`).
const CHILD_GREEN: Color = Color::srgb(0.19, 1.0, 0.19);
const FEAR_RED: Color = Color::srgb(1.0, 0.19, 0.19);

/// Whether the hero is the Daemon, its type 9, before whom the townsfolk are in danger and the
/// children flee (docs/re/ai.md, "Danger and the Daemon").
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Daemon(pub bool);

/// A creature's mind (`opensacred_rules::minds::Mind`), and the creatures it goes to.
#[derive(Component, Clone, Debug, Deref, DerefMut)]
#[require(crate::groups::Listed)]
pub struct Mind {
    /// Its home, its flags word, its kind and speeds, its level, and its thought and its fight.
    #[deref]
    pub thinks: minds::Mind,
    /// The creature it went to last, which it does not go to next (`+0x24D`).
    last: Option<Entity>,
    /// The partner it follows (`+0x251`, the flag 4).
    partner: Option<Entity>,
    /// The trader it walks to, at which it talks.
    visiting: Option<Entity>,
    /// The door it goes through, which it closes behind it (`+0x124`).
    door: Option<Entity>,
    /// The door in its way that it goes to open (the AI's state 1, `0x53A170`).
    opening: Option<Entity>,
    /// The door it goes into a house by, from its outer point, where the door stands, and the
    /// inner point it walks to once it opens it (the sub-states 8, 9 and 7, #431).
    entering: Option<(Entity, Vec3, Vec3)>,
    /// The creature it fights, its target (`+0x104`), while it fights one rather than the hero
    /// (#630).
    foe: Option<Entity>,
    /// Its script's spell (`+0x2B6`, its `CreateNPC`'s `0x67`), which a magician's chooser takes
    /// first (`0x4D31C0`, #1869); 0 for none.
    pub spell: u8,
    /// Whether its next strike in melee chains on the one that ended (`Mind::ends_strike`, #466),
    /// which an order other than that strike ends ([`chain_goes_on`]).
    chains: bool,
}

/// A creature's mind as a save keeps it (#3757; the original's creature's AI's state and order,
/// `+0xFC` to `+0x14F`, docs/re/saves.md, "A creature's record"): its thought whole, its clock of
/// the real time from the save's time ([`minds::Mind::rebase`]; docs/decisions/ai.md, "A caster's
/// deadline put on the load's clock"), and the creatures and doors it goes to by their names
/// (`names`), none where a load finds none.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedMind {
    thinks: minds::Mind,
    #[serde(with = "crate::names::optional")]
    last: Option<Entity>,
    #[serde(with = "crate::names::optional")]
    partner: Option<Entity>,
    #[serde(with = "crate::names::optional")]
    visiting: Option<Entity>,
    #[serde(with = "crate::names::optional")]
    door: Option<Entity>,
    #[serde(with = "crate::names::optional")]
    opening: Option<Entity>,
    entering: Option<SavedEntering>,
    #[serde(with = "crate::names::optional")]
    foe: Option<Entity>,
    spell: u8,
    chains: bool,
}

/// The door a creature goes into a house by, as a save keeps it, and its outer and inner points.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct SavedEntering {
    #[serde(with = "crate::names::required")]
    door: Entity,
    outer: Vec3,
    inner: Vec3,
}

impl bevy::ecs::entity::MapEntities for SavedMind {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        for entity in [
            &mut self.last,
            &mut self.partner,
            &mut self.visiting,
            &mut self.door,
            &mut self.opening,
            &mut self.foe,
        ]
        .into_iter()
        .flatten()
        {
            *entity = mapper.get_mapped(*entity);
        }
        if let Some(entering) = &mut self.entering {
            entering.door = mapper.get_mapped(entering.door);
        }
    }
}

impl crate::doings::Saves for Mind {
    type Saved = SavedMind;

    fn saved(&self, at: &crate::doings::Moment) -> Option<SavedMind> {
        let mut thinks = self.thinks.clone();
        thinks.rebase(-at.now);
        Some(SavedMind {
            thinks,
            last: self.last,
            partner: self.partner,
            visiting: self.visiting,
            door: self.door,
            opening: self.opening,
            entering: self.entering.map(|(door, outer, inner)| SavedEntering {
                door,
                outer,
                inner,
            }),
            foe: self.foe,
            spell: self.spell,
            chains: self.chains,
        })
    }

    fn again(saved: SavedMind, at: &crate::doings::Moment) -> Option<Self> {
        use crate::names::found;
        let mut thinks = saved.thinks;
        thinks.rebase(at.now);
        Some(Self {
            thinks,
            last: found(saved.last),
            partner: found(saved.partner),
            visiting: found(saved.visiting),
            door: found(saved.door),
            opening: found(saved.opening),
            entering: saved
                .entering
                .filter(|entering| entering.door != Entity::PLACEHOLDER)
                .map(|entering| (entering.door, entering.outer, entering.inner)),
            foe: found(saved.foe),
            spell: saved.spell,
            chains: saved.chains,
        })
    }
}

impl Mind {
    /// The mind of a creature made at `home` with the flags word `flags`, by an `Enter` function
    /// or not, by `CreateNPC` or a fill (`opensacred_rules::minds::Mind::new`).
    pub fn new(
        home: Vec3,
        flags: u32,
        made: (bool, bool),
        group: Option<u32>,
        speeds: [f32; 2],
        kind: (u32, u8),
    ) -> Self {
        Self {
            thinks: minds::Mind::new(spot(home), flags, made, group, speeds, kind),
            last: None,
            partner: None,
            visiting: None,
            door: None,
            opening: None,
            entering: None,
            foe: None,
            spell: 0,
            chains: false,
        }
    }

    /// The creature it fights, while it fights one rather than the hero (#630).
    pub fn foe(&self) -> Option<Entity> {
        self.foe.filter(|_| self.fighting())
    }

    /// Its foe `from` handed to `to`, the same creature in another entity (`spells`'
    /// changeling).
    pub(crate) fn hand_foe(&mut self, from: Entity, to: Entity) {
        if self.foe == Some(from) {
            self.foe = Some(to);
        }
    }

    /// A follower called off its fight, its foe forgotten, to be put near its master
    /// (`followers`).
    pub fn called_off(&mut self) {
        self.thinks.loses_foe();
        self.foe = None;
    }

    /// A follower sent at `foe` (`minds::Mind::sent_at`, the event `0x100`); whether it goes.
    pub fn send_at(&mut self, foe: Entity) -> bool {
        let goes = self.thinks.sent_at();
        if goes {
            self.foe = Some(foe);
        }
        goes
    }

    /// A creature struck turns on its attacker, the hero where `attacker` is none, unless it is
    /// held or `flying` in a throw's flight (`minds::Mind::turns_on`, #3470, #3622); whether it
    /// does.
    pub fn turns_on(
        &mut self,
        attacker: Option<Entity>,
        busy: bool,
        striking: bool,
        flying: bool,
    ) -> bool {
        let turns = self
            .thinks
            .turns_on(busy || self.opening.is_some(), striking, flying);
        if turns {
            self.foe = attacker;
        }
        turns
    }

    /// It fights the hero rather than its foe, as Anducar's guard after its fire at a follower of
    /// the hero (`minds::Mind::turns_to_hero`).
    pub(crate) fn takes_hero(&mut self) {
        self.foe = None;
    }

    /// A creature sent at the hero (the event `0x100` of a script's `Attack`, #1830); whether it
    /// goes.
    pub fn send_at_hero(&mut self) -> bool {
        let goes = self.thinks.sent_at();
        if goes {
            self.foe = None;
        }
        goes
    }
}

/// The Mage's hero type, a target that a creature of the mark 4 takes its special at the more
/// (`0x4D5CC1`, #3263).
const MAGE: u32 = 3;

/// A creature as another sees it for the fights between them (#630): its entity, where it
/// stands, its side and type, by which they are hostile or not (`minds::hostile`), and its level.
#[derive(Clone, Copy, Debug)]
struct Other {
    entity: Entity,
    at: Vec3,
    side: u8,
    creature: u32,
    /// Its `Creature.pak` class.
    class: u8,
    level: u32,
    /// Its size, of which and another's the reach is the mean (`minds::size`).
    size: u32,
    /// Whether its sides are turned over (`minds::Mind::turned`).
    turned: bool,
    /// Whether it fights, the AI's state 4 or 8 (`minds::Mind::fighting`).
    fighting: bool,
    /// Whether its flags hold the scripts' tag `0x50` (`minds::TAGGED`).
    tagged: bool,
}

impl Other {
    fn of(entity: Entity, at: Vec3, mind: &Mind) -> Self {
        Self {
            entity,
            at,
            side: mind.side,
            creature: mind.creature,
            class: mind.class,
            level: mind.level,
            size: mind.size(),
            turned: mind.turned,
            fighting: mind.fighting(),
            tagged: mind.flags & minds::TAGGED != 0,
        }
    }

    /// Whether `mind` is hostile to it (`0x549000`), the other way about where either's sides
    /// are turned over (`0x423580` at `0x4238C6`).
    fn hated_by(&self, mind: &Mind) -> bool {
        minds::hostile(mind.side, mind.creature, self.side, self.creature)
            != (self.turned || mind.turned)
    }

    /// Whether it is hostile to `mind`, so turned over too.
    fn hates(&self, mind: &Mind) -> bool {
        minds::hostile(self.side, self.creature, mind.side, mind.creature)
            != (self.turned || mind.turned)
    }
}

/// The rules' point of the ground under world point `point`.
fn spot(point: Vec3) -> Spot {
    Spot::new(point.x, point.z)
}

/// The world point over the rules' point of the ground `spot`, at height `y`.
fn point(spot: Spot, y: f32) -> Vec3 {
    Vec3::new(spot.x, y, spot.y)
}

/// Whether a guard's id is odd, which takes it a torch by night (`0x4EFA50`): the game, whose
/// creatures have no ids of the original's object manager, takes the cell of its home, the sum
/// of its coordinates odd (docs/decisions/ai.md, "The guards' torches").
fn odd(home: Spot) -> bool {
    let (x, y) = paths::cell_of(home.x, home.y);
    (x + y).rem_euclid(2) == 1
}

/// Where in the world's tick the hit `hit` sends its target into its fight (docs/re/ai.md, "The
/// ticks before a fight acts", #4300): between two ticks for an arrow's, a bolt's, a hurled
/// item's or an effect's object's, which land in no creature's update; in its attacker's update
/// for a strike's and for the hero's gun's shot (`gun`), which strikes as its clip begins.
pub(crate) fn hit_entry(hit: &crate::fight::Hit, gun: bool) -> Entry {
    if hit.object || hit.hurled().is_some() || (hit.ranged && !gun) {
        Entry::Between
    } else {
        Entry::Sent
    }
}

/// An order to walk that a creature of the heroes' class sends the target it walks into as it
/// strikes at once, the hero's or another's (the event 4 of the mode 1 and the walk's mode
/// `0x11`, `0x4E4589`–`0x4E4672`; docs/re/fight.md, "Stepping off its target", #4156): the
/// target and the point.
#[derive(Message, Clone, Copy, Debug)]
pub struct Push {
    pub creature: Entity,
    pub to: Vec3,
}

/// Each creature pushed ([`Push`]) takes its order to walk as the creatures' handler takes the
/// event 4 (`0x52EE60`–`0x52F201`; docs/re/ai.md, "An order to walk: the event 4", #4156): one
/// making an art that bars walks, or deaf (`+0x200` bit `0x10`), drops it (`0x52EE6B`); one that moves, or whose point lies
/// farther than 30 from it along an axis, its strike or its art cut off, walks there backwards
/// (the walk's mode `0x11`, `0x4F4F88`) at the gait it had, its fight given up until its walk
/// ends and its fight takes its target again ([`pursue`]); a nearer one that stands or strikes
/// only turns to face the point (`0x52F07A`–`0x52F0E9`). A rider walks as its horse would
/// (`0x52EF87`), the two moving as one. A player's hero is not pushed (docs/decisions/fight.md,
/// "A player's hero pushed").
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their components"
)]
fn take_pushes(
    mut commands: Commands,
    mut pushes: MessageReader<Push>,
    mut creatures: Query<
        (
            &mut Mind,
            &mut Transform,
            &InTheWay,
            Option<&Walk>,
            Option<&crate::creature_arts::Makes>,
        ),
        (Without<crate::npcs::Dies>, Without<Body>),
    >,
) {
    for push in pushes.read() {
        let Ok((mut mind, mut transform, way, walk, makes)) = creatures.get_mut(push.creature)
        else {
            debug!(
                "ai: {} is not pushed: a player's hero, or gone",
                push.creature
            );
            continue;
        };
        if makes.is_some_and(crate::creature_arts::Makes::bars_walks) || mind.thinks.deaf() {
            debug!("ai: {} drops its push", push.creature);
            continue;
        }
        let here = transform.translation;
        if !minds::walks_to_order(walk.is_some(), spot(here), spot(push.to)) {
            debug!("ai: {} is pushed and turns", push.creature);
            transform.rotation = crate::hero::facing(push.to - here);
            continue;
        }
        debug!(
            "ai: {} is pushed and walks back to {}",
            push.creature, push.to
        );
        let walk = if walk.is_some_and(Walk::runs) {
            Walk::run(push.to, way.level, mind.run)
        } else {
            Walk::to(push.to, way.level, mind.speed)
        };
        mind.ordered_off();
        let mut pushed = commands.entity(push.creature);
        pushed.remove::<Strikes>();
        if makes.is_some() {
            pushed.remove::<(crate::creature_arts::Makes, crate::npcs::ScriptClip)>();
        }
        pushed.insert(walk.backwards());
    }
}

/// Sends off each struck creature neither hostile to the hero nor her follower that fights a
/// living creature, at every blow, a hit or a miss, whatever it does: its own strike in play cut
/// off, it runs 700 beyond its place away from its own target, its fight's flight, and its fight
/// takes it back once its run ends ([`pursue`]; the event 5's tail, `0x535DDA`–`0x535DE8`, and
/// the flight's order `0x539F60(0)`; docs/re/ai.md, "Foes among the creatures", "What the order
/// comes to", #3591). A horse, an animal and one with no living target stand, as the original's
/// melee state stops them at once (`opensacred_rules::minds::Mind::runs_off_struck`); one in a
/// throw's flight takes its throw first, and a holder of its `+0x200` bit `0x10`, a cast's or a
/// deaf mind's, is spared (`0x534FB2`; docs/re/fight.md, "A strike at a holder of the bit
/// `0x10`").
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their components"
)]
fn run_off(
    mut commands: Commands,
    mut hits: MessageReader<crate::fight::Hit>,
    mut rolls: ResMut<Minds>,
    heroes: Query<(), With<Body>>,
    mut minds: Query<
        (
            &mut Mind,
            &Transform,
            &InTheWay,
            Option<&crate::followers::Follower>,
            Has<crate::riding::Horse>,
            (
                Option<&crate::making::Knocked>,
                Has<crate::backbreaker::Flung>,
                Has<crate::creature_casts::Casting>,
            ),
        ),
        (
            Without<crate::npcs::Dies>,
            Without<crate::riding::Ridden>,
            Without<crate::carried::Carried>,
        ),
    >,
    foes: Query<(&Transform, &crate::fight::Health), Without<crate::npcs::Dies>>,
) {
    for hit in hits.read() {
        if hit.attacker == hit.target {
            continue;
        }
        let Ok((mut mind, at, way, follower, horse, (knocked, flung, casting))) =
            minds.get_mut(hit.target)
        else {
            continue;
        };
        if flung || knocked.is_some_and(|knock| knock.throw.is_some()) {
            continue;
        }
        if casting || mind.thinks.deaf() {
            continue;
        }
        let follows_hero = follower.is_some_and(|follower| heroes.contains(follower.master));
        let foe = mind
            .foe()
            .and_then(|foe| foes.get(foe).ok())
            .filter(|(_, health)| health.current > 0);
        if !mind.runs_off_struck(follows_hero, horse, foe.is_some()) {
            continue;
        }
        let Some((from, _)) = foe else {
            continue;
        };
        let here = at.translation;
        let to = minds::runs_off(spot(here), spot(from.translation), &mut rolls.rng);
        debug!(
            "ai: {} is struck and runs off from its target to {:.0},{:.0}",
            hit.target, to.x, to.y
        );
        mind.ordered_off();
        commands
            .entity(hit.target)
            .remove::<Strikes>()
            .insert(Walk::run(point(to, here.y), way.level, mind.run));
    }
}

/// A swooping flyer that a blow turned on its attacker aloft, the attacker, whose blow's damage
/// may fell it ([`swoop_falls`]): the fall is the turn's, which precedes it in the event 5's
/// handler's tail (`0x535C89`).
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct TurnedAloft(pub(crate) Entity);

/// Fells each swooping flyer that a blow of some damage struck aloft as it turned it on its
/// attacker ([`TurnedAloft`]), by a roll of 0 to 100 below `⌊100·d/(h + d)⌋` of the blow's damage
/// `d` and its health left `h` (the event 5's handler's tail, `0x535C89`–`0x535D89`; docs/re/ai.md,
/// "Foes among the creatures", #3589): it stops, out of its fight, and is held as a knock-back
/// holds, its timer set to fire in [`minds::SWOOP_FALL_HOLD`] (`minds::Mind::falls_from_swoop`),
/// and plays its slot 173 once, its flyer's bit kept; and it hops from where it is, thrown by
/// [`minds::SWOOP_FALL_HOP`] and [`minds::SWOOP_FALL_RISE`] (`backbreaker::Flung`).
fn swoop_falls(
    mut commands: Commands,
    mut blows: MessageReader<crate::fight::Struck>,
    mut rolls: ResMut<Minds>,
    mut minds: Query<
        (&mut Mind, &crate::fight::Health, Option<&TurnedAloft>),
        Without<crate::npcs::Dies>,
    >,
) {
    for blow in blows.read() {
        let Ok((mut mind, health, aloft)) = minds.get_mut(blow.target) else {
            continue;
        };
        // Its blow's turn read, a hit or a miss.
        if aloft.is_none_or(|aloft| Some(aloft.0) != blow.attacker) {
            continue;
        }
        commands.entity(blow.target).remove::<TurnedAloft>();
        if !mind.swooping() || blow.damage == 0 {
            continue;
        }
        let chance = minds::swoop_fall_chance(blow.damage, health.current);
        let roll = rolls.rng.below(101);
        if !minds::swoop_falls(roll, chance) {
            continue;
        }
        debug!(
            "ai: {} falls from its swoop, {roll} below {chance}",
            blow.target
        );
        mind.falls_from_swoop();
        commands
            .entity(blow.target)
            .remove::<(Walk, Strikes)>()
            .insert((
                crate::npcs::ScriptClip::fidget(SWOOP_FALL_SLOT),
                crate::backbreaker::Flung::new(opensacred_rules::arts::Flight::new(
                    minds::SWOOP_FALL_HOP,
                    minds::SWOOP_FALL_RISE,
                )),
            ));
    }
}

/// The clip a felled swooping flyer plays once (`*_DYING_A`, `0x535D60`).
const SWOOP_FALL_SLOT: u16 = 173;

/// A swooping flyer's pass that struck its target ([`pass_terror`]).
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct SwoopPassed {
    flyer: Entity,
    target: Entity,
}

/// The hold of a creature's plant cage, in seconds, where its caster is no hero (`0x5B5CC8`).
const CREATURES_CAGE_HOLDS: f32 = 3.0;

/// The terror of each swooping flyer's pass on its target after its strike (`0x4E25E0`–`0x4E28A4`;
/// docs/re/ai.md, "The flyers", #3597; [`minds::pass_terror`]): where the target's items give
/// the effect 855, or set 41's four pieces on it make `R(0, 100)` fall below `⌊20·D⌋` (M16), the
/// flyer stops what it does and is set down at once ([`minds::Mind::set_down`], `flight`); with
/// 855 a second `R(0, 100)` below its value makes ten plant cages about it, silent, their caster
/// the target: a hero's of the spell 40's value 0 at a third of its level, else 3 s
/// (`plant_cages`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their components"
)]
fn pass_terror(
    mut commands: Commands,
    mut passes: MessageReader<SwoopPassed>,
    mut rolls: ResMut<Minds>,
    arts: Option<Res<crate::arts::HeroArts>>,
    targets: Query<(
        &crate::fight::Holding,
        Option<&crate::fight::Combat>,
        Option<&crate::fight::Health>,
        Has<Body>,
    )>,
    mut flyers: Query<&mut Mind, Without<crate::npcs::Dies>>,
) {
    for pass in passes.read() {
        let Ok((holding, combat, health, hero)) = targets.get(pass.target) else {
            continue;
        };
        let Ok(mut mind) = flyers.get_mut(pass.flyer) else {
            continue;
        };
        let caging = opensacred_rules::fight::item_effect(
            &holding.0.items,
            opensacred_rules::fight::CAGING,
            crate::drops::attributes_of(combat),
            None,
        );
        let faces = holding.0.sets.terror_faces();
        let terror = if caging > 0.0 {
            0
        } else {
            rolls.rng.below(101)
        };
        let cage = if caging > 0.0 {
            rolls.rng.below(101)
        } else {
            0
        };
        let done = minds::pass_terror(caging, faces, [terror, cage]);
        if done == minds::PassTerror::Flies {
            continue;
        }
        debug!(
            "ai: {} set down by its pass at {}, {done:?}",
            pass.flyer, pass.target
        );
        mind.set_down();
        commands.entity(pass.flyer).remove::<(Walk, Strikes)>();
        if done != minds::PassTerror::Caged {
            continue;
        }
        let seconds = if hero {
            let level = health.map_or(1, |health| health.level) / 3;
            arts.as_deref()
                .and_then(|arts| {
                    arts.tables
                        .spells
                        .iter()
                        .find(|spell| spell.id == opensacred_rules::spells::CAGE)
                })
                .map_or(CREATURES_CAGE_HOLDS, |record| {
                    crate::spells::fight_seconds(opensacred_rules::spells::value(record, 0, level))
                })
        } else {
            CREATURES_CAGE_HOLDS
        };
        crate::plant_cages::cage_silently(
            &mut commands,
            pass.flyer,
            minds::PASS_CAGES,
            (hero, seconds),
        );
    }
}

/// A creature's stand-in for the original's object id, which a hornet's flank and the queen's
/// circle take (#2562): the sum of its home cell's coordinates, as for the guards' torches
/// (docs/decisions/ai.md, "The guards' torches").
fn stand_in_id(home: Spot) -> u32 {
    let (x, y) = paths::cell_of(home.x, home.y);
    u32::try_from((x + y).rem_euclid(1 << 16)).unwrap_or(0)
}

/// The game's generator for the creatures' chances.
#[derive(Resource)]
struct Minds {
    rng: Rng,
}

impl Default for Minds {
    fn default() -> Self {
        Self {
            rng: crate::seed::dice(0),
        }
    }
}

/// A step to `target` on `way`'s level at `speed`, the idle action's, with the AI's state 0.
fn walk(target: Vec3, speed: f32, way: &InTheWay) -> Walk {
    Walk::to(target, way.level, speed).idle()
}

/// The sector of world point `p`.
fn sector_of(p: Vec3) -> (f32, f32) {
    let side = crate::iso::CELL * 64.0;
    ((p.x / side).floor(), (p.z / side).floor())
}

/// A door as a creature in its way sees it, with its entity, its world point, its points and
/// its type.
type Seen = DoorSeen<(Entity, Vec3, Option<DoorPoints>, u32)>;

/// The doors that the creatures in their way look at (`0x4D4800`), at their logical positions
/// (`npcs::Object`), and the hero's marks on them.
#[derive(SystemParam)]
struct Doors<'w, 's> {
    #[expect(
        clippy::type_complexity,
        reason = "a Bevy query's components and filters"
    )]
    doors: Query<
        'w,
        's,
        (
            Entity,
            &'static Object,
            &'static Door,
            Option<&'static Swing>,
            &'static Layered,
        ),
        Without<Mind>,
    >,
    npcs: Option<Res<'w, Npcs>>,
    /// The riders' seats, by which a rider goes for a gate alone (#2293).
    seats: Query<'w, 's, &'static crate::riding::Seat>,
}

impl Doors<'_, '_> {
    /// Whether `creature` rides a horse.
    fn rides(&self, creature: Entity) -> bool {
        self.seats
            .get(creature)
            .is_ok_and(|seat| seat.ridden().is_some())
    }

    /// Each door, where it stands and on which layer, its points ([`door_points`]), whether it
    /// is open, a door turned this tick as it will stand (`npcs::swing` turns it later in the
    /// frame), whether its trigger is barred, the bit 15 that the scripts' `SetObjState` sets
    /// (`npcs::Npcs::locked`, #1369), and whether a hero marked it.
    fn seen(&self, heights: &Heights) -> Vec<Seen> {
        self.doors
            .iter()
            .map(|(entity, object, door, swing, layered)| DoorSeen {
                door: (
                    entity,
                    object.at,
                    self.npcs
                        .as_ref()
                        .and_then(|npcs| door_points(door, npcs.door_cell(door), heights)),
                    door.kind(),
                ),
                at: spot(object.at),
                layer: layered.layer,
                open: swing.map_or(door.open, |swing| swing.open),
                barred: self.npcs.as_ref().is_some_and(|npcs| npcs.locked(door)),
                marked: self.npcs.as_ref().is_some_and(|npcs| npcs.marked(door)),
            })
            .collect()
    }
}

/// The door in the way of a creature at `here` on `layer`, of the doors of its sector, as the
/// rules choose it (`opensacred_rules::minds::door_in_the_way`, `0x4D4800`).
fn door_in_way(
    here: Vec3,
    layer: i32,
    doors: &[Seen],
) -> Option<(Entity, Vec3, Option<DoorPoints>, u32)> {
    let sector = sector_of(here);
    let ours = doors
        .iter()
        .copied()
        .filter(|door| sector_of(door.door.1) == sector);
    door_in_the_way(spot(here), layer, ours)
}

/// The points of `door` (`opensacred_rules::ways::DoorPoints`, docs/re/ai.md, "Houses and
/// doors", #431), from its trigger's cell `spot` and its leaf's direction: the cells beside it
/// walkable on its building's floor and on the ground; a door on a floor above the first has that
/// floor on both sides.
pub(crate) fn door_points(
    door: &Door,
    spot: Option<(i32, i32, i32)>,
    heights: &Heights,
) -> Option<DoorPoints> {
    let (x, y, floor) = spot?;
    let floor = usize::try_from(floor).unwrap_or(0).max(1);
    let walkable = |cell: (i32, i32), on_floor: bool| {
        if on_floor {
            heights
                .building_on_floor(cell, floor)
                .map(|building| heights.floor_level(building, floor))
                .is_some_and(|level| level.is_some() && heights.walkable_on(cell, level))
        } else {
            floor == 1 && heights.walkable_on(cell, None)
        }
    };
    let along = (door.along.x, door.along.y);
    Some(DoorPoints::of((x, y), along, walkable))
}

/// The point at which a creature at `here` on `level` stands to open a door (`0x53A170`,
/// `0x43B290`): its outer point on the ground and its inner on a building's floor, or the one on
/// its own side of a door with the same on both (`points`, #431); where the door has none, the
/// cell beside the door's that may be walked on at the creature's level, the nearest to it, or
/// the door itself where there is none.
pub(crate) fn door_point(
    points: Option<DoorPoints>,
    door: Vec3,
    here: Vec3,
    level: Level,
    heights: &Heights,
) -> Vec3 {
    let cell = crate::iso::CELL;
    points
        .and_then(|points| points.near((here.x / cell, here.z / cell), level.is_some()))
        .and_then(centre)
        .map_or_else(
            || beside(door, here, level, heights),
            |at| at.with_y(here.y),
        )
}

/// The cell beside the door at `door` that may be walked on at `level`, the nearest to a creature
/// at `here`, or the door itself where there is none: where a door has no points.
fn beside(door: Vec3, here: Vec3, level: Level, heights: &Heights) -> Vec3 {
    let (x, y) = paths::cell_of(door.x, door.z);
    opensacred_rules::ways::STEPS
        .iter()
        .map(|&(dx, dy)| (x + dx, y + dy))
        .filter(|&cell| heights.walkable_on(cell, level))
        .filter_map(centre)
        .min_by(|a, b| {
            let (da, db) = ((*a - here).xz().length(), (*b - here).xz().length());
            da.total_cmp(&db)
        })
        .unwrap_or(door)
        .with_y(here.y)
}

/// Sends the creature `entity` at `here` to the door in its way, `door` at `at` with its
/// `points` (the event 7 with the door, the AI's state 1, `0x53A170`): it walks to the door's
/// point on its side ([`door_point`]), stopping within 20, or stands where it is within 25 of
/// it along each axis, and opens it standing ([`open`]; docs/decisions/fight.md, "Doors' measured
/// points and giving up").
fn go_for_door(
    commands: &mut Commands,
    (entity, here, way, rides): (Entity, Vec3, &InTheWay, bool),
    mind: &mut Mind,
    (door, at, points, kind): (Entity, Vec3, Option<DoorPoints>, u32),
    heights: &Heights,
) {
    // A rider goes for a gate alone; another door gets it off its horse, its mount its target
    // (`0x53A170`, #2293), as a rider's click on its own horse gets it off, its dismount played
    // (`crate::npcs::GetsOff`, #4405); on foot it goes for the door at its next decision.
    if rides && !opensacred_rules::minds::rides_through(kind) {
        debug!("ai: {entity} rides to {door} in its way and gets off its horse");
        // A rider that is not made again on foot (a script's, of no fill) keeps its mind.
        mind.gets_off_for_door();
        commands.entity(entity).insert(crate::npcs::GetsOff);
        return;
    }
    let target = door_point(points, at, here, way.level, heights);
    mind.opening = Some(door);
    let off = (target - here).abs();
    if off.x <= AT_THE_DOOR_POINT && off.z <= AT_THE_DOOR_POINT {
        debug!("ai: {entity} stands at its point of {door} in its way");
        return;
    }
    debug!(
        "ai: {entity} goes for {door} in its way, from {:.0},{:.0} to {:.0},{:.0}",
        here.x, here.z, target.x, target.z
    );
    commands
        .entity(entity)
        .insert(Walk::to(target, way.level, mind.speed).within(AT_THE_DOOR));
}

/// Whether a way leads from a creature at `here` on `level` to the cell of `to` on any level,
/// round the cells that may not be walked on and through the doors, the creatures not counted
/// (`opensacred_rules::ways::path_onto`, `0x4F7710`): to a cell brought nearer along the line
/// where `to` lies farther than 25 cells along an axis (`opensacred_rules::ways::nearer`,
/// `0x4FABE0`).
pub(crate) fn way_to(here: Vec3, level: Level, to: Spot, heights: &Heights) -> bool {
    way_onto(here, level, (to, None), heights)
}

/// [`way_to`], onto the level `onto` where it is given: a follower's step off's floor (#1013).
pub(crate) fn way_onto(
    here: Vec3,
    level: Level,
    (to, onto): (Spot, Option<Level>),
    heights: &Heights,
) -> bool {
    let from = paths::cell_of(here.x, here.z);
    let to = opensacred_rules::ways::nearer(from, paths::cell_of(to.x, to.y), |cell| {
        heights.walkable_on(cell, level)
    });
    paths::path_onto(
        (from, (level, false)),
        to,
        |(at, _)| onto.is_none_or(|onto| at == onto),
        |place| heights.neighbours(place),
    )
    .is_some()
}

/// A creature whose cast (`cast`) or weapon art the launch test refused: it stops and leaves its
/// fight, awake after a cast, dormant after an art (`minds::Mind::cast_refused`,
/// `minds::Mind::art_refused`, #4381).
fn refused(commands: &mut Commands, entity: Entity, mind: &mut Mind, cast: bool) {
    if cast {
        mind.cast_refused();
    } else {
        mind.art_refused();
    }
    mind.foe = None;
    commands.entity(entity).remove::<Walk>();
}

/// A creature that its blink moved (`sdk_ENGINE_TP`, [`minds::Mind::teleported`]) stops and leaves its
/// fight, dormant, its target taken up again by its idle handler; its next step is tested
/// ([`crate::npcs::JustPlaced`], `0x54DE34`).
fn teleported(commands: &mut Commands, entity: Entity, mind: &mut Mind) {
    mind.teleported();
    mind.foe = None;
    commands
        .entity(entity)
        .remove::<Walk>()
        .insert(crate::npcs::JustPlaced);
}

/// Whether the launch test refuses a creature's spell or art of the launch type `launch` made from
/// the level `maker` at its decision's target on the level `target`
/// (`opensacred_rules::arts::launch_refused`): one on a friend (2) is tested once the cast chooses
/// its friend (#3857), not at the decision, whose target is its foe.
fn decision_refused<L: PartialEq>(launch: u16, maker: L, target: L) -> bool {
    launch != 2
        && u8::try_from(launch)
            .is_ok_and(|launch| opensacred_rules::arts::launch_refused(launch, maker, Some(target)))
}

/// Whether a straight line of a creature on the floor number `floor` passes `cell` by `test`, the
/// walker's or the flyer's, on the level that the original's line tests there: that floor of the
/// building of the cell on the ground, the ground where the cell is no building's, closed where
/// the building has no such floor (`terrain::Heights::line_level`, `0x4F7DD0`; docs/re/fight.md,
/// "Across a building's levels", #3852). So a line from a floor passes out through an open door
/// onto the ground beyond, and over a floor's grid above ground of no building it tests the
/// ground.
fn line_passes(
    heights: &Heights,
    floor: usize,
    cell: (i32, i32),
    test: impl Fn((i32, i32), Level) -> bool,
) -> bool {
    heights
        .line_level(cell, floor)
        .is_some_and(|at| test(cell, at))
}

/// Each creature that went for a door in its way, once it stands, opens it within 300 of it on
/// its layer or the ground and the first floor either way (`opensacred_rules::minds::opens`):
/// the event `0x21` of a creature that is no hero (`Swing::to`), which opens the closed door
/// that a hero marked; then it takes the AI's state 0 again, whose choice looks for the hero
/// anew (`0x53A170`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their filters"
)]
fn open(
    mut commands: Commands,
    doors: Query<(&Object, &Layered), With<Door>>,
    mut creatures: Query<
        (Entity, &Transform, &Layered, &mut Mind),
        (Without<Walk>, Without<crate::sectors::OffTimer>),
    >,
) {
    for (entity, transform, layered, mut mind) in &mut creatures {
        let Some(door) = mind.opening.take() else {
            continue;
        };
        mind.left_door();
        let Ok((at, door_layer)) = doors.get(door) else {
            continue;
        };
        let here = transform.translation;
        if opens(spot(here), layered.layer, spot(at.at), door_layer.layer) {
            debug!("ai: {entity} opens {door} in its way");
            commands.entity(door).insert(Swing::to(true));
        } else {
            let d = (at.at - here).xz().length();
            debug!("ai: {entity} stands {d:.0} from {door}, too far to open it");
        }
    }
}

/// The Dark Elf (the type 4).
const DARK_ELF: u32 = 4;

/// Whether the hero of the type `kind` goes unseen by the creatures and steps through them
/// (`0x54A6D0`; docs/re/movement.md, "The unseen walker", #3084), `attacking` nothing (no attack
/// ordered and no strike, cast or shot playing: the water form's AI's state not 4, 6 or 8 and its
/// action not 3, 4 or 5, the Dark Elf's action 0, 1 or 2 and its AI's state not 4, 6, 8 or 11):
/// in the water form (`spells::Unseen`), or the Dark Elf of seven pieces of set 26
/// (`set_bonuses::Stats::unseen`, #1727's M9) that `holding` gives.
pub(crate) fn unseen_hero(
    kind: Option<u32>,
    (unseen, holding): (
        Option<&crate::spells::Unseen>,
        Option<&crate::fight::Holding>,
    ),
    attacking: bool,
) -> bool {
    !attacking
        && (unseen.is_some_and(|unseen| unseen.holds())
            || kind == Some(DARK_ELF) && holding.is_some_and(|holding| holding.0.sets.unseen()))
}

/// Runs the creatures' timers, the wakes of the hero's look (`crowd::look`), and the awake
/// creatures' thought (`opensacred_rules::minds::Mind::think`), and walks them where it sends
/// them: a creature without a straight line to the hero to the door in its way, if it finds one.
/// It raises the groups' alarms that the thought raises: one that takes its target up sends the
/// group's members that the alarm reaches at it ([`sent_by_alarm`]), and one that stands while a
/// fellow fights wakes them ([`woken_by_alarm`], #4639).
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments, its queries with their filters"
)]
fn think(
    mut commands: Commands,
    tick: Res<crate::frame::WorldTick>,
    mut minds: ResMut<Minds>,
    nearest: Res<Nearest>,
    (heights, dungeons): (Res<Heights>, Option<Res<crate::daynight::Dungeons>>),
    (balance, rules): (Res<FightRules>, Option<Res<crate::fight::Rules>>),
    experience: Res<crate::fight::Experience>,
    doors: Doors,
    hero: Query<
        (
            &Transform,
            Option<&crate::hero::Size>,
            Option<&crate::spells::Unseen>,
            (
                Has<crate::attack::Striking>,
                Option<&crate::attack::Attack>,
                Option<&crate::fight::Holding>,
            ),
            (
                Has<crate::knock_down::KnockHeld>,
                Has<crate::fight::Downed>,
                Has<crate::hero::Fallen>,
            ),
        ),
        With<Body>,
    >,
    kind: Option<Res<crate::hero::Hero>>,
    mut creatures: Query<
        (
            Entity,
            &Transform,
            &InTheWay,
            &mut Mind,
            Has<Walk>,
            &Layered,
            (
                Option<&crate::making::Knocked>,
                Has<crate::backbreaker::Flung>,
                Option<&crate::followers::Follower>,
            ),
            Option<&crate::fight::Ranked>,
        ),
        (
            Without<Body>,
            Without<crate::npcs::Dies>,
            Without<crate::carried::Carried>,
            Without<crate::sectors::OffTimer>,
        ),
    >,
    acting: Query<
        (),
        Or<(
            With<Strikes>,
            With<crate::creature_casts::Casting>,
            With<crate::creature_arts::Ordered>,
        )>,
    >,
    (queued, npcs, mut shots, heroes, mut waits): (
        Query<
            Option<&crate::npcs::ScriptClip>,
            Or<(
                With<crate::npcs::ScriptQueue>,
                With<crate::npcs::ScriptClip>,
            )>,
        >,
        Query<&crate::npcs::Npc>,
        Query<&mut Strikes>,
        Query<Entity, With<Body>>,
        Query<&mut crate::npcs::ShotEnded>,
    ),
) {
    let Some((hero, size, unseen, (striking, attack, holding), (knock_held, downed, fallen))) =
        hero.iter().next()
    else {
        return;
    };
    // The hero held, by a knock-back or lying knocked down (`+0x200` bit `0x40000`).
    let hero_held = knock_held || downed;
    let attacking = striking || attack.and_then(crate::attack::Attack::target).is_some();
    let unseen = unseen_hero(
        kind.as_deref().map(|hero| hero.creature),
        (unseen, holding),
        attacking,
    );
    // The creatures that an idle hostile creature of their sector weighs for its foe
    // (`0x5433F2`–`0x54361A`).
    let others: Vec<Other> = creatures
        .iter()
        .map(|(entity, transform, _, mind, ..)| Other::of(entity, transform.translation, mind))
        .collect();
    // Whether the hero's list of followers holds one that stops the plain looks
    // (`0x543278`–`0x543387`).
    let followed = creatures
        .iter()
        .any(|(_, _, _, mind, _, _, (.., follower), _)| {
            follower.is_some_and(|follower| heroes.contains(follower.master))
                && minds::stops_looks(mind.flags)
        });
    // As the look weighs it: it fights in the AI's state 4 or 8, with its strike or its shot
    // playing, or in a cast or a weapon art that a special orders (the AI's states 6 and 11),
    // its target any (`0x5434C2`–`0x543508`).
    let looked = |other: &Other, takes_on| Foe {
        at: spot(other.at),
        takes_on,
        size: other.size,
        creature: other.creature,
        side: other.side,
        fights: other.fighting || acting.contains(other.entity),
        marked: other.tagged || other.turned,
    };
    // The members of a group that fight, with their groups: in the AI's state 4 or 8, or their
    // strike or shot playing, but none dormant after its shot's end, which stands in the AI's
    // state 0 and its action 0 (`0x46B370`).
    let fellows: Vec<(u32, Entity)> = creatures
        .iter()
        .filter(|&(entity, _, _, mind, ..)| {
            mind.fighting() && !waits.get(entity).is_ok_and(crate::npcs::ShotEnded::dormant)
        })
        .filter_map(|(entity, _, _, mind, ..)| Some((mind.group?, entity)))
        .collect();
    // The hero's list of hostiles, nearest first, among which the Underworld's pairs look for
    // each other (`0xAD3CE0`, #2905).
    let listed_others: Vec<Other> = nearest
        .hostiles
        .iter()
        .filter_map(|&other| creatures.get(other).ok())
        .map(|(entity, transform, _, mind, ..)| Other::of(entity, transform.translation, mind))
        .collect();
    let hero = hero.translation;
    let hero_size = size.map_or(opensacred_rules::minds::SIZE, |size| size.0);
    let dt = tick.seconds.unwrap_or_default();
    let minds = &mut *minds;
    let look = nearest.looked;
    let side = crate::iso::CELL * 64.0;
    let sector = |p: Vec3| ((p.x / side).floor(), (p.z / side).floor());
    let (sx, sy) = sector(hero);
    let hero_moves = nearest.hero_moves;
    // The steps taken this tick: a creature, its target, and its group's step to share; the
    // groups whose alarm goes, each with its raiser and the raiser's target, a creature or the
    // hero (none); and those whose alarm a standing member raises, with that member.
    let mut steps: Vec<(Entity, Vec3)> = Vec::new();
    let mut fidgets: Vec<(Entity, minds::Fidget)> = Vec::new();
    let mut alarms: Vec<(Entity, u32, Option<Entity>)> = Vec::new();
    let mut wakes: Vec<(Entity, u32)> = Vec::new();
    let mut grouped: Vec<(u32, Vec3)> = Vec::new();
    let seen = doors.seen(&heights);
    // A creature's level on bronze's scale, which it weighs against its foe's (`0x5522D0`).
    let on_bronze = |level| rules.as_ref().map_or(level, |rules| rules.on_bronze(level));
    for (entity, transform, way, mut mind, walking, layered, (knocked, flung, _), ranked) in
        &mut creatures
    {
        // Knocked, it slides; thrown by the Dwarf's 1083 or let go by the backbreaker, it is in a
        // throw's flight, which its timer counts not (`+0x14` bit `0x100000`, #4115).
        let sliding = knocked.is_some();
        let flight = flung || knocked.is_some_and(|knocked| knocked.throw.is_some());
        // A knocked creature thinks nothing while it slides, but for its timer and the hero's
        // look's idle action while it is held (`opensacred_rules::minds::Mind::knocked`).
        if sliding && !mind.held() {
            continue;
        }
        // One whose script's queue runs or whose script's clip plays leaves its idle thought,
        // fighting still where it fights (`0x542B20` at `0x542D9E`, #1220); its timer runs on all
        // the same, as the creatures' update runs it, so that a hold ends while a clip plays
        // (`0x53947B`, #3628). A wake that finds it in a fidget's clip is lost.
        if let Ok(clip) = queued.get(entity)
            && !mind.fighting()
        {
            mind.run_timer(dt, (sliding, flight), &mut minds.rng);
            if clip.is_some_and(crate::npcs::ScriptClip::fidgets) {
                mind.loses_wake();
            }
            continue;
        }
        let here = transform.translation;
        let (x, y) = sector(here);
        // The living creatures of its sector hostile to it, the sides turned over by either
        // turning the answer, which an idle hostile creature weighs for its foe, and whether it
        // takes each on by its level.
        let candidates: Vec<&Other> = if (mind.hostile() || mind.turned) && !mind.fighting() {
            others
                .iter()
                .filter(|other| {
                    other.entity != entity && sector(other.at) == (x, y) && other.hated_by(&mind)
                })
                .collect()
        } else {
            Vec::new()
        };
        let takes_on = |other: &Other| {
            crate::fight::takes_on(on_bronze(mind.level), other.level, balance.experience)
        };
        let foes: Vec<Foe> = candidates
            .iter()
            .map(|other| looked(other, takes_on(other)))
            .collect();
        // The hero's hostiles but itself, as foes and as the Underworld's pairs see them, and its
        // own distance from the hero, where it is in the list, else the first's.
        let hostiles: Vec<&Other> = if (mind.hostile() || mind.turned) && !mind.fighting() {
            listed_others
                .iter()
                .filter(|other| other.entity != entity)
                .collect()
        } else {
            Vec::new()
        };
        let listed: Vec<(Foe, minds::Listed)> = hostiles
            .iter()
            .map(|other| {
                (
                    looked(other, takes_on(other)),
                    minds::Listed {
                        creature: other.creature,
                        class: other.class,
                        hostile: other.hated_by(&mind) || other.hates(&mind),
                        distance: (other.at - here).xz().length(),
                    },
                )
            })
            .collect();
        let own = listed_others
            .iter()
            .find(|other| other.entity == entity)
            .or(listed_others.first())
            .map_or(0.0, |other| (other.at - hero).xz().length());
        // No creature sees the hero in its water form for a foe (`0x54A6D0`); one confused by
        // the effect 13 sees it, takes it for its target and stands in its melee (`pursue`).
        let senses = Senses {
            dt,
            seen: look && (x - sx).abs() <= 1.0 && (y - sy).abs() <= 1.0 && !unseen,
            here: spot(here),
            hero: spot(hero),
            hero_moves,
            hero_held,
            looked_held: nearest.looked_held,
            hero_idle: nearest.hero_idle,
            takes_on: crate::fight::takes_on(
                on_bronze(mind.level),
                experience.level,
                balance.experience,
            ),
            // Its strike or its shot playing, it stands not, as when it walks (the action not 0).
            walking: walking || shots.contains(entity),
            striking: shots.contains(entity),
            // The hero fallen, dead until it rises.
            hero_down: fallen,
            sliding,
            flight,
            hero_size,
            foes: &foes,
            listed: &listed,
            own,
            // A boss or a champion of the mark, not of a champion's levelling alone.
            ranked: ranked.is_some_and(|ranked| {
                matches!(
                    ranked.0,
                    crate::fight::Rank::Boss | crate::fight::Rank::Champion
                )
            }),
            fellow_fights: mind.group.is_some_and(|group| {
                fellows
                    .iter()
                    .any(|&(fellows, fellow)| fellows == group && fellow != entity)
            }),
            followed,
        };
        // A line of sight to its target, the straight way's test with the flyer's flag, over the
        // water and the fences (`0x4FCC80` from `0x544138`, #3358), on its floor of the building
        // at each cell (#3852).
        let floor = heights.floor_number(way.level);
        let dungeon = dungeons
            .as_deref()
            .is_some_and(|dungeons| dungeons.holds(here.x, here.z));
        let clear = |to: Spot| {
            paths::straight(here.xz(), Vec2::new(to.x, to.y), |cell| {
                line_passes(&heights, floor, cell, |cell, at| {
                    heights.flown_onto(cell, at, dungeon)
                })
            })
        };
        // The door in its way, if no straight line leads to the hero (`0x5442E8`).
        let mut found = None;
        let door = || {
            found = door_in_way(here, layered.layer, &seen);
            found.is_some()
        };
        // A way to its target, round the cells that may not be walked on and through the doors
        // (`0x4F7710` at `0x544217`).
        let reached = |to: Spot| way_to(here, way.level, to, &heights);
        let thought = mind.think(&senses, clear, door, reached, &mut minds.rng);
        if let (true, Some(found)) = (thought.door, found) {
            go_for_door(
                &mut commands,
                (entity, here, way, doors.rides(entity)),
                &mut mind,
                found,
                &heights,
            );
        }
        if let Some(home) = thought.home {
            steps.push((entity, point(home, here.y)));
        }
        if thought.attacks {
            // A fighter, else one of the hero's hostiles, its index after the fighters'.
            let picked = thought.foe.and_then(|index| {
                candidates
                    .get(index)
                    .or_else(|| hostiles.get(index.checked_sub(candidates.len())?))
                    .copied()
            });
            mind.foe = picked.map(|other| other.entity);
            match picked {
                Some(foe) => {
                    let distance = (here - foe.at).xz().length();
                    debug!(
                        "ai: {entity} {:?} {}, a {} that fights, from {distance:.0}",
                        Why::Attacks,
                        foe.entity,
                        foe.creature
                    );
                }
                None => {
                    let distance = (here - hero).xz().length();
                    debug!(
                        "ai: {entity} {:?} the hero from {distance:.0}",
                        Why::Attacks
                    );
                }
            }
            if let (true, Some(group)) = (thought.alarm, mind.group) {
                alarms.push((entity, group, mind.foe));
            }
        } else if let (true, Some(group)) = (thought.alarm, mind.group) {
            // Standing, its idle action raises its group's alarm while a fellow fights
            // (`0x54EB19`).
            wakes.push((entity, group));
        }
        // A step of a group's member of an `Enter` function moves the whole group, the stepper
        // among them, below (`0x54F2AE`).
        if let Some(fidget) = thought.fidget {
            fidgets.push((entity, fidget));
        }
        if let Some(step) = thought.step {
            let target = point(step, here.y);
            match (mind.group, mind.enter) {
                (Some(group), true) => grouped.push((group, target - here)),
                _ => steps.push((entity, target)),
            }
        }
    }
    // A group's members, the stepper among them, step by the same step, each within 50 more and
    // its home within 50 of its target; a walking member is sent anew (`0x54F2AE` to `0x54F725`).
    for (group, step) in grouped {
        for (entity, transform, _, mut mind, ..) in &mut creatures {
            if mind.group != Some(group) {
                continue;
            }
            let here = transform.translation;
            let target = mind.fellow_steps(spot(here), spot(step), &mut minds.rng);
            // A confused one is sent nothing, its home moved all the same (`0x54F436`); a hostile
            // one of the guards' mode takes its behaviour instead, its home moved (#3073).
            if mind.confused || mind.guards_instead() {
                continue;
            }
            // The event 4 takes it whatever it does (`0x52F13D`): one going for a door leaves it,
            // and one held or knocked walks as its hold ends, its walk waiting (`npcs::walking`).
            mind.opening = None;
            mind.takes_order();
            steps.push((entity, point(target, here.y)));
        }
    }
    // A fidget plays its clip once where it stands (the standing action's sub-state `0x65`,
    // `0x54EA30`, #1364): its model's fun clip, or its attack's.
    for (entity, fidget) in fidgets {
        if let Ok(npc) = npcs.get(entity) {
            let slot = npc.fidget_slot(fidget);
            debug!("ai: {entity} fidgets with the slot {slot}");
            commands
                .entity(entity)
                .insert(crate::npcs::ScriptClip::fidget(slot));
        }
    }
    // A step or a walk home is the event 4, which a deaf one drops, its home moved all the same
    // (`0x52EE6B`, `0x54F772`–`0x54F7F4`; docs/re/ai.md, "The bit `0x10` of `+0x200`"); it walks
    // in this update (docs/decisions/ai.md, "A step from a creature's own idle handler walks in
    // that tick").
    for (entity, target) in steps {
        if let Ok((_, _, way, mind, ..)) = creatures.get(entity) {
            if mind.thinks.deaf() {
                debug!("ai: {entity} is deaf to its step");
                continue;
            }
            commands
                .entity(entity)
                .insert(walk(target, mind.speed, way));
        }
    }
    // The alarm sends a group's members that it reaches at its raiser's target, the event
    // `0x100` carrying it (`0x46AE70`, `0x4DC503`–`0x4DC577`; `minds::Mind::joins`): at a
    // creature any of them, at the hero the hostile ones; a member in mid-shot takes it in its
    // shots' chain and aims its playing shot at that target (docs/re/fight.md, "The shots'
    // chain", #3313); one dormant after its shot decides at once (#4370), and one whose strike
    // plays takes the target as its strike goes on.
    let the_hero = heroes.iter().next();
    for (raiser, group, foe) in alarms {
        for (entity, _, _, mut mind, ..) in &mut creatures {
            if entity == raiser {
                continue;
            }
            let striking = shots.contains(entity);
            if let Ok(mut strikes) = shots.get_mut(entity)
                && strikes.is_shot()
            {
                if let Some(target) = foe.or(the_hero).filter(|&target| target != entity)
                    && mind.called_mid_shot(group)
                {
                    debug!(
                        "ai: {entity} is called in mid-shot at {target}, its chain {}",
                        mind.chain()
                    );
                    strikes.retarget(target);
                }
            } else if (!mind.fighting()
                || striking
                || waits.get(entity).is_ok_and(crate::npcs::ShotEnded::dormant))
                // In the update of its raiser, before the tick's fight (#4300;
                // docs/decisions/ai.md, "The creatures' updates in no order within a tick").
                && sent_by_alarm(&mut mind, entity, (group, foe, striking), (Entry::Sent, true))
            {
                commands.entity(entity).remove::<crate::npcs::ShotEnded>();
            }
        }
    }
    // The alarm of a member that stands, which fights no one, wakes the group's members that it
    // reaches, each to decide at its next tick (`0x46AE70`, `sdk_WAKE` from `0x46B336`;
    // docs/decisions/ai.md, "The creatures' updates in no order within a tick").
    for (raiser, group) in wakes {
        let mut woken = 0;
        for (entity, _, _, mut mind, ..) in &mut creatures {
            if entity != raiser {
                let wait = waits.get_mut(entity).ok();
                woken += usize::from(woken_by_alarm(
                    &mut commands,
                    entity,
                    &mut mind,
                    wait,
                    (group, shots.contains(entity)),
                ));
            }
        }
        if woken > 0 {
            debug!("ai: {raiser} stands while its group {group} fights, {woken} woken");
        }
    }
}

/// The balance's values of the fight that the AI takes: the threshold of the test of the levels
/// and its full share (`UnterExpAnteil`, `UnterExpVoll`).
#[derive(Resource, Clone, Copy, Debug)]
pub struct FightRules {
    pub experience: (f32, f32),
}

impl Default for FightRules {
    /// The original's values of bronze, where the balance lacks them (docs/re/fight.md).
    fn default() -> Self {
        Self {
            experience: (0.85, 1.0),
        }
    }
}

/// Each creature that fights the hero keeps the band of its reach, flees wounded and goes home
/// from too far, as the rules decide (`opensacred_rules::minds::Mind::pursue`, `0x4E0300`): it
/// comes on, after the hero as it moves, steps back, flees and goes home at its walk or run, and
/// in the band stands turned to the hero, where it strikes (#280). The second to the fourth of the
/// hero's list of hostiles (`crowd::Nearest`), deciding near the first, walk to their places
/// about the hero for a tick (`0x4E224E`). One that comes on in melee without a straight line of
/// walkable cells to the hero, and without a way to it, goes for the door in its way, or gives
/// up (`opensacred_rules::minds::Mind::blocked`). One with a ranged weapon keeps 300 to 800 from
/// the hero (`0x4DBFC0`, #391): it backs off, comes on, goes round where no straight line leads to
/// the hero, and shoots, standing turned to the hero. As a strike in melee ends, its next chains,
/// or it stands for the tick of the strike's end and that of its decision and acts at the one
/// after, as the rules decide (`Mind::ends_strike`, #466, #4308).
/// One that fights a creature, its foe (#630), fights it so, in melee or at range (#670), steered
/// by the foe alone without places about it; it leaves the fight once its foe is dead or gone
/// (**hypothesis**).
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments, its queries with their filters"
)]
fn pursue(
    mut commands: Commands,
    mut lines: MessageWriter<crate::voices::Speak>,
    mut minds: ResMut<Minds>,
    (heights, dungeons, crowd, groups): (
        Res<Heights>,
        Option<Res<crate::daynight::Dungeons>>,
        Res<Crowd>,
        Option<Res<crate::groups::Sights>>,
    ),
    nearest: Res<Nearest>,
    hero: Query<
        (
            Entity,
            &Transform,
            (Has<crate::attack::Striking>, Has<crate::making::Playing>),
            (
                Option<&crate::attack::Attack>,
                Option<&crate::making::Making>,
            ),
            Option<&crate::hero::Size>,
            Option<&crate::spells::Unseen>,
            Option<&crate::fight::Holding>,
            Has<crate::hero_held::HeroHeld>,
            Option<&crate::fight::Health>,
            &Body,
            Has<crate::knock_down::KnockHeld>,
            Has<crate::fight::Downed>,
        ),
        (Without<crate::npcs::Dies>,),
    >,
    kind: Option<Res<crate::hero::Hero>>,
    mut creatures: Query<
        (
            Entity,
            &mut Transform,
            &InTheWay,
            &mut Mind,
            Option<&Walk>,
            Has<Strikes>,
            Option<&crate::fight::Health>,
            Has<crate::npcs::StrikeEnded>,
            Option<&crate::effects::Effects>,
            (
                Option<&crate::fight::Ranked>,
                Has<crate::creature_casts::Casting>,
                Option<&crate::creature_casts::Summoned>,
                Option<&crate::followers::Follower>,
                Option<&mut crate::npcs::ShotEnded>,
                Option<&crate::bolt_hands::BoltHands>,
                Option<&crate::spider_leaps::Hops>,
            ),
        ),
        (
            With<Layered>,
            Without<Body>,
            Without<crate::making::Knocked>,
            Without<crate::backbreaker::Flung>,
            Without<crate::sectors::OffTimer>,
        ),
    >,
    (real, experience, rules, difficulty, arts, mut pushes): (
        Res<Time<bevy::time::Real>>,
        Option<Res<crate::fight::Experience>>,
        Option<Res<crate::fight::Rules>>,
        Option<Res<crate::game::Difficulty>>,
        Option<Res<crate::arts::HeroArts>>,
        MessageWriter<Push>,
    ),
    (clips, scripted, makers, arms): (
        Query<&crate::npcs::Npc>,
        Query<&crate::npcs::ScriptClip>,
        Query<
            (),
            Or<(
                With<crate::creature_arts::Makes>,
                With<crate::creature_arts::Ordered>,
                With<crate::creature_arts::Volley>,
                With<crate::creature_arts::Leaps>,
            )>,
        >,
        Query<&crate::npcs::Arms>,
    ),
    (mut hits, mut passes, mut decisions): (
        MessageWriter<crate::fight::Hit>,
        MessageWriter<SwoopPassed>,
        MessageWriter<crate::fight::DecidesAtRange>,
    ),
) {
    let Some((
        the_hero,
        hero,
        (hero_strikes, hero_makes),
        (attack, making),
        size,
        unseen,
        holding,
        hero_held,
        hero_health,
        body,
        knock_held,
        downed,
    )) = hero.iter().next()
    else {
        return;
    };
    // The chance in 1,000 at a tick that a creature stands off from the hero held by a knock-back
    // or lying knocked down (#4147, #4373).
    let stands_off = rules.as_deref().map_or(
        opensacred_rules::fight::Rules::default().stands_off(),
        |rules| rules.0.stands_off(),
    );
    // The level the hero stands on, against which a creature in melee strikes it (#3852).
    let hero_layer = body.level();
    let hero_health = hero_health.map(|health| (health.current, health.most));
    let attacking = hero_strikes || attack.and_then(crate::attack::Attack::target).is_some();
    let unseen = unseen_hero(
        kind.as_deref().map(|hero| hero.creature),
        (unseen, holding),
        attacking,
    );
    let hero = hero.translation;
    // The creature the hero attacks.
    let attacked = attack.and_then(crate::attack::Attack::target);
    // The creature the hero fights (`0x4EB890`): the one it attacks, or makes an art or a spell
    // at (its AI's states 11 and 6).
    let fought = |creature| {
        attacked == Some(creature) || making.is_some_and(|making| making.target == creature)
    };
    // Where the nearest of the hero's hostiles stands.
    let first = nearest
        .hostiles
        .first()
        .and_then(|&first| creatures.get(first).ok())
        .map(|(_, transform, ..)| spot(transform.translation));
    // Where each creature stands, whether it casts, the creature it fights, its size, its level
    // and whether it is the hero's follower, whether it fights and the level it stands on: the
    // foes.
    let foes: std::collections::HashMap<
        Entity,
        (Vec3, bool, Option<Entity>, u32, (u32, bool), bool, Level),
    > = creatures
        .iter()
        .map(
            |(entity, transform, way, mind, .., (_, casting, _, follower, ..))| {
                let led = follower.is_some_and(|follower| follower.master == the_hero);
                (
                    entity,
                    (
                        transform.translation,
                        casting,
                        mind.foe(),
                        mind.size(),
                        (mind.level, led),
                        mind.fighting(),
                        way.level,
                    ),
                )
            },
        )
        .collect();
    // The hero's hostiles alive, which a magician aids (#1854): each with its place, whether it
    // is wounded and whether it fights.
    let friends: Vec<(Entity, Vec3, bool, bool)> = creatures
        .iter()
        .filter(|(_, _, _, mind, _, _, health, ..)| {
            mind.hostile() && health.is_some_and(|health| health.current > 0)
        })
        .map(|(entity, transform, _, mind, _, _, health, ..)| {
            let wounded = health.is_some_and(|health| {
                opensacred_rules::casts::wounded(health.current, health.most)
            });
            (entity, transform.translation, wounded, mind.fighting())
        })
        .collect();
    // The creatures not hostile to the hero alive, with their places and their health: the
    // friends of a caster not hostile to him, the hero among them (Sharifa's heal, #1883).
    let allies: Vec<(Entity, Vec3, u32, u32)> = creatures
        .iter()
        .filter_map(|(entity, transform, _, mind, _, _, health, ..)| {
            let health = health.filter(|health| health.current > 0)?;
            (!mind.hostile()).then_some((
                entity,
                transform.translation,
                health.current,
                health.most,
            ))
        })
        .chain(hero_health.map(|(current, most)| (the_hero, hero, current, most)))
        .collect();
    let hero_size = size.map_or(opensacred_rules::minds::SIZE, |size| size.0);
    // The living creatures that each caster's summons made (#1869).
    let mut summoned: std::collections::HashMap<Entity, u32> = std::collections::HashMap::new();
    for (.., health, _, _, (_, _, by, ..)) in &creatures {
        if let Some(by) = by
            && health.is_some_and(|health| health.current > 0)
        {
            *summoned.entry(by.0).or_default() += 1;
        }
    }
    // The hero's followers, which a magician's cast takes for the hero (#1869).
    let hero_followers: std::collections::HashSet<Entity> = creatures
        .iter()
        .filter(|(.., (_, _, _, follower, ..))| {
            follower.is_some_and(|follower| follower.master == the_hero)
        })
        .map(|(entity, ..)| entity)
        .collect();
    let now = real.elapsed_secs_f64();
    let hero_level = experience
        .as_deref()
        .map_or(1, |experience| experience.level);
    // The hornets alive in the hero's list (#2562): each one's type and whether it strikes.
    let hornets: Vec<(Entity, u32, bool)> = nearest
        .hostiles
        .iter()
        .filter_map(|&other| {
            let (_, _, _, mind, _, strikes, health, ..) = creatures.get(other).ok()?;
            let alive = health.is_none_or(|health| health.current > 0);
            (alive && opensacred_rules::casts::HORNETS.contains(&mind.creature)).then_some((
                other,
                mind.creature,
                strikes,
            ))
        })
        .collect();
    // The creatures of a group that strike or make an art, each its group, its size, its place
    // and whether it strikes (#2565, #4666).
    let strikers: Vec<(Entity, u32, u32, Spot, bool)> = creatures
        .iter()
        .filter(|(other, _, _, _, _, strikes, ..)| *strikes || makers.contains(*other))
        .filter_map(|(other, transform, _, mind, _, strikes, ..)| {
            Some((
                other,
                mind.group?,
                mind.size(),
                spot(transform.translation),
                strikes,
            ))
        })
        .collect();
    // The Fetzers of the hero's list that fight the hero (#2568).
    let fetzers: Vec<Entity> = nearest
        .hostiles
        .iter()
        .copied()
        .filter(|&other| {
            creatures.get(other).is_ok_and(|(_, _, _, mind, ..)| {
                matches!(mind.creature, 202 | 344) && mind.fighting() && mind.foe().is_none()
            })
        })
        .collect();
    // The hero's hostiles of the marks 8 and `0x200` themselves that fight hand to hand (the AI's
    // state 4: fighting with no ranged weapon), which a caster's deadline and its holds' roll
    // count (`0x4D4670`, #2944).
    let hand_to_hand = u32::try_from(
        nearest
            .hostiles
            .iter()
            .filter(|&&other| {
                creatures.get(other).is_ok_and(|(_, _, _, mind, ..)| {
                    matches!(mind.mark(), 8 | 0x200) && mind.fighting() && !mind.ranged
                })
            })
            .count(),
    )
    .unwrap_or(u32::MAX);
    // The hero of set 58's six pieces, who strikes down a creature that would flee it (#2547).
    let strikes_fleeing = holding.is_some_and(|holding| holding.0.sets.strikes_fleeing());
    let difficulty = difficulty.map_or_else(Default::default, |difficulty| difficulty.0);
    for (
        entity,
        mut transform,
        way,
        mut mind,
        walk,
        striking,
        health,
        ended,
        effects,
        (rank, casting, _, follower, shot_ended, hands, hops),
    ) in &mut creatures
    {
        mind.begins_update(walk.is_some());
        // A spider in its leap decides nothing until it strikes (`spider_leaps`).
        if hops.is_some_and(crate::spider_leaps::Hops::waits) {
            continue;
        }
        // Its own timer's or the hero's look's wake at its thought of this tick, as it stood
        // dormant after its shot, which a wake while the shot still plays loses.
        let woken = mind.woken_after_shot();
        if ended {
            let roll = minds.rng.below(4);
            if mind.ends_strike(roll) {
                mind.chains = true;
            }
            commands.entity(entity).remove::<crate::npcs::StrikeEnded>();
        }
        // After its shot it stands dormant until its own timer or the hero's look through its
        // gate wakes it at a later tick (`Mind::think`), its idle handler takes it up in the
        // wake's own tick, and its decisions shoot again a tick later, two for one with no ranged
        // weapon in hand, which goes through the melee state first (`0x542B20`, `0x547070`,
        // `0x4E0300`, `0x4DBFC0`; docs/re/fight.md, "At range: the AI's state 8"; seen 0.20 to
        // 0.45 s and 0.30 to 0.67 s from a shot's end to the next, #3312, and tick by tick, #3572).
        if let Some(mut wait) = shot_ended {
            // By its hands, not by its fight at range, which the ice druid's bolts' effects give it
            // (#3571); its group's alarm that carries no target wakes it as the look does
            // (`ai::alarm`, #4370), and a fidget loses each wake.
            let fidgets = scripted
                .get(entity)
                .is_ok_and(crate::npcs::ScriptClip::fidgets);
            let wakes = minds::ShotWakes {
                woken,
                held: mind.foe().is_none() && (knock_held || downed),
                rides: mind.rides,
                roused: wait.roused,
                fidgets,
            };
            if fidgets && wait.roused {
                wait.roused = false;
            }
            let holds_ranged = arms.get(entity).is_ok_and(crate::npcs::Arms::ranged);
            let step = minds::after_shot(wait.woken, wakes, holds_ranged);
            if wait.woken != step.woken {
                wait.woken = step.woken;
            }
            if step.searches {
                commands.entity(entity).insert(crate::npcs::SearchesWay);
            }
            if !step.decides {
                continue;
            }
            commands.entity(entity).remove::<crate::npcs::ShotEnded>();
        }
        // A parry plays to its end before its creature decides again (the action 0's sub-state
        // `0x65`, #2487).
        // So an art it makes (#2564).
        if scripted
            .get(entity)
            .is_ok_and(crate::npcs::ScriptClip::parries)
            || makers.contains(entity)
        {
            continue;
        }
        let here = transform.translation;
        // Its target: its foe, a creature, or the hero. A foe dead or gone it leaves; the hero it
        // leaves alone while its sides are turned over (the effect 14); confused (the effect 13)
        // it strikes none, its melee stopped at each decision (`0x4E0509`, `0x4E05C5`, #3976).
        let foe = mind.foe();
        let confused =
            effects.is_some_and(|effects| effects.holds(opensacred_rules::arts::DOMINATED));
        if confused || (foe.is_none() && (mind.turned || unseen)) {
            continue;
        }
        // Whether its target makes an art or a spell, which refuses its flight: the hero's art
        // under way, a creature's cast (#2497).
        let (target, aimed, target_makes, listed, targeted, target_size, target_level) = match foe {
            Some(foe) => match foes.get(&foe) {
                Some(&(at, casts, its_foe, size, _, _, level)) => {
                    (at, foe, casts, None, its_foe == Some(entity), size, level)
                }
                _ => {
                    debug!("ai: {entity} leaves its fight with {foe}, dead or gone");
                    mind.loses_foe();
                    mind.foe = None;
                    continue;
                }
            },
            None => (
                hero,
                the_hero,
                hero_makes,
                nearest
                    .hostiles
                    .iter()
                    .position(|&hostile| hostile == entity)
                    .zip(first),
                fought(entity),
                hero_size,
                hero_layer,
            ),
        };
        // Gone into its fight at this tick or the ones before, it stands until its fight's first
        // decision acts, a walk it began before going on until its melee decides (`0x542B20`,
        // `0x4E0300`, #4289, #4300); so after a strike that did not chain, after its switch
        // from a bow and after a walk its melee let run on ended, until its melee's next
        // decision acts (`0x4E09D7`, #4308, #4361).
        mind.walk_goes_on(walk.is_some());
        match mind.takes_up() {
            TakeUp::Acts => {}
            TakeUp::Waits => continue,
            TakeUp::Decides => {
                commands.entity(entity).remove::<Walk>();
                continue;
            }
        }
        // A walk begun outside the fight (an idle step, a walk home) it ends as it fights in melee:
        // the original's sub-state 1 points its move at the target at once (`0x4E2066`–`0x4E20FA`,
        // #2489); the fight's own walks run on (#387). At range it walks on until its fight's
        // move takes it over or waits for its end, or its shot cuts it (`0x4DC5FC`, #4306).
        let walk = match walk {
            Some(walk) if walk.is_idle() && mind.fighting() && !mind.ranged => {
                commands.entity(entity).remove::<Walk>();
                None
            }
            walk => walk,
        };
        let dungeon = dungeons
            .as_deref()
            .is_some_and(|dungeons| dungeons.holds(here.x, here.z));
        let mut sight = Pursuit {
            here: spot(here),
            hero: spot(target),
            walk: walk.map(|walk| Walking {
                target: spot(walk.target()),
                comes_on: walk.comes_on(),
                runs: walk.runs(),
            }),
            striking,
            health: health.map(|health| (health.current, health.most)),
            target_makes,
            listed,
            targeted,
            hero_size: target_size,
            // On the ground outside a dungeon, where a crow fleeing takes off (#2291).
            outdoors: way.level.is_none() && !dungeon,
            ground: way.level.is_none(),
            // Its level on bronze's scale against the hero's (`0x4E1061`).
            strikes_down: strikes_fleeing
                && aimed == the_hero
                && rules.as_deref().is_some_and(|rules| {
                    minds::struck_down(hero_level, difficulty, rules.on_bronze(mind.level))
                }),
            levels_meet: target_level == way.level,
            way: false,
            // The hero held, by a knock-back or lying knocked down (`+0x200` bit `0x40000`,
            // #4147, #4373).
            held: (foe.is_none() && (knock_held || downed)).then_some(stands_off),
            hired: follower.is_some(),
            boss: rank.is_some_and(|rank| rank.0 == crate::fight::Rank::Boss),
            target_level: foe
                .and_then(|foe| foes.get(&foe))
                .map_or(hero_level, |&(_, _, _, _, (level, _), ..)| level),
        };
        // The hero itself, which a magician casts at in place of its follower (#1869).
        let heros_place = hero;
        let hero = target;
        // A straight line of walkable cells to its target, asked again below (`0x4FCC80`), and a
        // line of sight, the test with the flyer's flag, over the water and the fences: the fight
        // at range's (`0x4DC89C`) and the brain-footers' stare's (`0x4D9D7C`; #3358).
        // Each on its floor of the building at each cell (#3852).
        let floor = heights.floor_number(way.level);
        let clear = || {
            paths::straight(here.xz(), hero.xz(), |cell| {
                line_passes(&heights, floor, cell, |cell, at| {
                    heights.walkable_on(cell, at)
                })
            })
        };
        let sighted = || {
            paths::straight(here.xz(), hero.xz(), |cell| {
                line_passes(&heights, floor, cell, |cell, at| {
                    heights.flown_onto(cell, at, dungeon)
                })
            })
        };
        // And a walk's line that the creatures on it stop but its target (`0x4FCC80` with the
        // target's id): the melee's beyond its band (`0x4E4887`) and the big demon's standing
        // cast (`0x4D5E0B`; #3360).
        let walked = || {
            paths::straight(here.xz(), hero.xz(), |cell| {
                line_passes(&heights, floor, cell, |cell, at| {
                    heights.walkable_on(cell, at)
                        && !crowd.stops_but(cell, at, (entity, false), aimed)
                })
            })
        };
        // The type 56's straight way at its target, which its dash's decision asks (`0x4FCC80`,
        // the flag 0, #4133).
        sight.way = mind.creature == minds::DASHER
            && {
                let d = (hero - here).xz().length().round();
                d > minds::DASH_FROM && d < minds::DASH_TO
            }
            && walked();
        let stares = opensacred_rules::casts::stare(mind.creature).is_some();
        let demon = opensacred_rules::casts::big_demon(mind.creature);
        // A magician's friends within its reach of them, the first wounded and the first that
        // fights (#1854).
        let near: Vec<&(Entity, Vec3, bool, bool)> = friends
            .iter()
            .filter(|(friend, at, ..)| {
                *friend != entity
                    && (*at - here).xz().length() <= opensacred_rules::casts::FRIENDS_WITHIN
            })
            .collect();
        let wounded_friend = near
            .iter()
            .find(|(.., wounded, _)| *wounded)
            .map(|f| (f.0, f.1));
        let fighting_friend = near.iter().find(|(.., fights)| *fights).map(|f| (f.0, f.1));
        // A caster's decision first (#1852), while it casts none; the casts the game follows.
        // A boss's or a champion's keep-back too, whatever its mark (#2563), and the goblins' run
        // round their group's striker (#4666).
        let elite = rank.is_some_and(|rank| rank.0 != crate::fight::Rank::Common);
        let special = crate::creature_casts::casts(mind.creature)
            || elite
            || mind.mark() == opensacred_rules::casts::GOBLINS_MARK;
        // Its melee's decision dodges and flees before the specials are asked.
        let first = if casting {
            None
        } else {
            mind.decides_first(&sight, &mut minds.rng)
        };
        let cast = (!casting && special && first.is_none()).then(|| {
            let sight_of_cast = opensacred_rules::minds::CastSight {
                now,
                at_hero: foe.is_none(),
                target_level: foe
                    .and_then(|foe| foes.get(&foe))
                    .map_or(hero_level, |&(_, _, _, _, (level, _), ..)| level),
                held: hero_held,
                // The hero of set 52's six pieces, whose holds may be turned (#3437).
                uncaged: foe.is_none()
                    && holding.is_some_and(|holding| holding.0.sets.turns_holds()),
                // The hero with a bow or a crossbow in a hand (`0x54A2A0`), or the Mage (the
                // type 3), by which a creature of the mark 4 takes its special the more
                // (#3263); a creature fought, none.
                ranged_target: foe.is_none()
                    && (holding.is_some_and(|holding| holding.0.ranged)
                        || kind.as_deref().is_some_and(|hero| hero.creature == MAGE)),
                elite: rank.is_some_and(|rank| rank.0 != crate::fight::Rank::Common),
                hostiles: hand_to_hand,
                crowded: nearest.hostiles.len() > 1,
                nearest: nearest.hostiles.first() == Some(&entity),
                scripted: u16::from(mind.spell),
                hero_low: mind.creature == opensacred_rules::casts::SHARIFA
                    && hero_health.is_some_and(|(current, most)| {
                        opensacred_rules::casts::hero_low(current, most)
                    }),
                followers: summoned.get(&entity).copied().unwrap_or(0),
                friends: (wounded_friend.is_some(), fighting_friend.is_some()),
                id: stand_in_id(mind.home),
                hornets: {
                    let others = || {
                        hornets.iter().filter(|&&(other, creature, _)| {
                            other != entity && creature == opensacred_rules::casts::HORNET
                        })
                    };
                    (
                        u32::try_from(others().count()).unwrap_or(u32::MAX),
                        others().any(|&(.., strikes)| strikes),
                    )
                },
                hornet_lives: hornets.iter().any(|&(other, ..)| other != entity),
                listed: u32::try_from(nearest.hostiles.len()).unwrap_or(u32::MAX),
                difficulty,
                fetzer: fetzers
                    .iter()
                    .find(|&&other| other != entity)
                    .map(|&other| attacked == Some(other)),
                // Whether its right hand holds an item, a minimummy's dagger (#2575).
                armed: arms.get(entity).is_ok_and(|arms| arms.right().is_some()),
                // A dryad of `0x20E` near its target, the point it may leap to (#2566).
                leap: dryads_leap(
                    (entity, &mind),
                    (here, target, target_size),
                    (way.level, &heights, &crowd, dungeon),
                    &mut minds.rng,
                ),
                group_strike: mind.group.and_then(|group| {
                    strikers
                        .iter()
                        .filter(|&&(other, of, ..)| other != entity && of == group)
                        .nth(1)
                        .map(|&(_, _, size, ..)| size)
                }),
                striker: mind.group.and_then(|group| {
                    strikers
                        .iter()
                        .filter(|&&(other, of, .., strikes)| {
                            other != entity && of == group && strikes
                        })
                        .nth(1)
                        .map(|&(_, _, size, at, _)| (at, size))
                }),
                // A brain-footer's strength by its level on bronze's scale against the
                // hero's (#2567).
                stare: opensacred_rules::casts::stare(mind.creature)
                    .and(rules.as_deref())
                    .and_then(|rules| {
                        opensacred_rules::casts::stare_strength(
                            rules.on_bronze(mind.level),
                            hero_level,
                            rules.weighing_terms(),
                        )
                    }),
                group: groups
                    .as_deref()
                    .map(|groups| groups.of(entity))
                    .unwrap_or_default(),
                // Its foe a follower of the hero; its target fighting nothing (`0x4EB890`).
                target_led: foe
                    .and_then(|foe| foes.get(&foe))
                    .is_some_and(|&(.., (_, led), _, _)| led),
                target_idle: foe.map_or(attacked.is_none() && making.is_none(), |foe| {
                    foes.get(&foe).is_some_and(|&(.., fights, _)| !fights)
                }),
            };
            let line = || {
                if stares {
                    sighted()
                } else if demon {
                    walked()
                } else {
                    clear()
                }
            };
            mind.cast(&sight, &sight_of_cast, line, &mut minds.rng)
        });
        if casting {
            continue;
        }
        // Fighting the hero or one the hero leads, a player's or one a player controls
        // (`0x4E4023`), far from home in another sector, it may go home (the leash, #2489,
        // #4377), weighing its target's level.
        let home_elsewhere = sector_of(point(mind.home, here.y)) != sector_of(here);
        let led = match foe {
            Some(foe) => foes
                .get(&foe)
                .and_then(|&(_, _, _, _, (level, led), ..)| led.then_some(level)),
            None => Some(hero_level),
        };
        let leashed = first.is_none()
            && !striking
            && led.is_some_and(|level| {
                mind.leash(
                    spot(here),
                    ((target - here).xz().length(), level),
                    home_elsewhere,
                    sight.health,
                )
            });
        let pursued = if first.is_some() {
            first
        } else if leashed {
            Some(Pursues::GoesBack)
        } else if let Some(order) = cast.flatten() {
            mind.decides_special();
            Some(order)
        } else {
            mind.pursue(&sight, sighted, &mut minds.rng)
        };
        if !chain_goes_on(pursued.as_ref()) {
            mind.chains = false;
        }
        // A boss's or a champion's decision at range, by which one still unfought takes the
        // hero's level (`npcs::first_fight`).
        if mind.decided_at_range()
            && rank.is_some_and(|rank| {
                matches!(
                    rank.0,
                    crate::fight::Rank::Boss | crate::fight::Rank::Champion
                )
            })
        {
            decisions.write(crate::fight::DecidesAtRange {
                creature: entity,
                hero: the_hero,
            });
        }
        let Some(pursues) = pursued else {
            continue;
        };
        if !mind.fighting() {
            mind.foe = None;
        }
        // Of the heroes' class, coming on nearer than its band, it strikes at once and sends its
        // target an order to walk back to the band's lower bound ([`take_pushes`], #4156).
        if let Pursues::Pushes { to, .. } = pursues {
            debug!(
                "ai: {entity} walks into {aimed} and pushes it to {:.0},{:.0}",
                to.x, to.y
            );
            pushes.write(Push {
                creature: aimed,
                to: point(to, target.y),
            });
        }
        match pursues {
            Pursues::GivesUp => {
                let d = (hero - here).xz().length();
                debug!("ai: {entity} {:?} at {d:.0}", Why::GivesUp);
            }
            Pursues::StruckDown => {
                // It stops what it does (`0x54E6D0(1, 0)`) and takes the hero's sure strike, the
                // event 5 that it sends itself from the hero (`0x4E1157`).
                debug!("ai: {entity} would flee, struck down by the hero's set 58");
                commands.entity(entity).remove::<(Walk, Strikes)>();
                hits.write(crate::fight::Hit {
                    attacker: the_hero,
                    target: entity,
                    share: 1.0,
                    ranged: false,
                    art: None,
                    fixed: Some(minds::STRUCK_DOWN),
                    kind: crate::fight::Kind::StruckDown,
                    word: crate::fight::Word::StruckDown,
                    ward: false,
                    object: false,
                });
            }
            Pursues::Flees(to) => {
                debug!("ai: {entity} {:?} the hero", Why::Flees);
                // A crow that took off flies its flight (`0x4E1336`, #2291).
                let walk = if mind.flying {
                    Walk::fly(point(to, here.y), way.level, mind.fly)
                } else {
                    Walk::run(point(to, here.y), way.level, mind.run)
                };
                commands.entity(entity).insert(walk);
            }
            Pursues::Dodges { to, runs } => {
                debug!("ai: {entity} dodges its target, to {:.0},{:.0}", to.x, to.y);
                // A crow that took off flies its dodge (`0x4E0E83`).
                let to = point(to, here.y);
                let walk = if mind.flying {
                    Walk::fly(to, way.level, mind.fly)
                } else if runs {
                    Walk::run(to, way.level, mind.run)
                } else {
                    Walk::to(to, way.level, mind.speed)
                };
                commands.entity(entity).insert(walk);
            }
            Pursues::ComesOn { runs, within } => {
                // In melee without a straight line: a way to the hero, or it gives up
                // (`0x4E48F1`, `0x4E4940`).
                if !mind.ranged && !walked() {
                    let reaches = |to: Spot| way_to(here, way.level, to, &heights);
                    match mind.blocked(spot(hero), sight.walk.is_none(), reaches) {
                        Blocked::ComesOn => {}
                        Blocked::GivesUp => {
                            let (from, to) = (
                                paths::cell_of(here.x, here.z),
                                paths::cell_of(hero.x, hero.z),
                            );
                            debug!(
                                "ai: {entity} {:?}, no way from {from:?} on {:?} to the hero at \
                                 {to:?}",
                                Why::GivesUp,
                                way.level
                            );
                            continue;
                        }
                    }
                }
                commands
                    .entity(entity)
                    .insert(come_on(&mind, hero, way, runs, within));
            }
            Pursues::TakesPlace { to, runs, within } => {
                debug!(
                    "ai: {entity} takes its place about the hero at {:.0},{:.0}, running {runs}",
                    to.x, to.y
                );
                let to = point(to, here.y);
                let walk = if runs {
                    Walk::run(to, way.level, mind.run)
                } else {
                    Walk::to(to, way.level, mind.speed)
                };
                commands.entity(entity).insert(walk.within(within));
            }
            Pursues::Charges { to, again } => {
                debug!("ai: {entity} charges the hero, again {again}");
                commands
                    .entity(entity)
                    .insert(Walk::run(point(to, here.y), way.level, mind.run).within(0.0));
                // Again, with the effect 24 on its horse for 10 s: its floops, its trample
                // striking nothing, no player riding (`0x4E33D5`).
                if again {
                    commands.queue(move |world: &mut World| {
                        crate::trample::charge(world, entity);
                    });
                }
            }
            Pursues::Passes { to } => {
                debug!("ai: {entity} strikes the hero in passing");
                // A plain strike with no clip, and the 842's sparks at its target, their light
                // there (`0x4E2FE6`–`0x4E308D`, [`PASS_SPARKS`]).
                commands.queue(move |world: &mut World| {
                    world.write_message(crate::fight::Hit {
                        attacker: entity,
                        target: aimed,
                        share: 1.0,
                        ranged: false,
                        art: None,
                        fixed: None,
                        kind: crate::fight::Kind::Plain,
                        word: crate::fight::Word::None,
                        ward: false,
                        object: false,
                    });
                    world.write_message(crate::hit_sparks::Spark::at_struck(PASS_SPARKS, aimed));
                });
                commands
                    .entity(entity)
                    .insert(Walk::run(point(to, here.y), way.level, mind.run));
            }
            Pursues::Swoops { to, strikes } => {
                debug!(
                    "ai: {entity} swoops to {:.0},{:.0} from {:.0},{:.0}, {:.0} from {aimed},                      moving {}",
                    to.x,
                    to.y,
                    here.x,
                    here.z,
                    (hero - here).xz().length(),
                    walk.is_some()
                );
                // Its pass strikes its target once with no clip as it flies on beyond it
                // (`0x4EA3F0` at the sub-state 7, #3589); its flight at the gait 2, aloft.
                if strikes {
                    debug!("ai: {entity} swoops through {aimed}");
                    passes.write(SwoopPassed {
                        flyer: entity,
                        target: aimed,
                    });
                    // The 842's sparks at its target after each pass's strike, whatever the
                    // terror, their light there (`0x4E28A4`–`0x4E2948`, [`PASS_SPARKS`], #4104).
                    commands.queue(move |world: &mut World| {
                        world
                            .write_message(crate::hit_sparks::Spark::at_struck(PASS_SPARKS, aimed));
                    });
                    hits.write(crate::fight::Hit {
                        attacker: entity,
                        target: aimed,
                        share: 1.0,
                        ranged: false,
                        art: None,
                        fixed: None,
                        kind: crate::fight::Kind::Plain,
                        word: crate::fight::Word::None,
                        ward: false,
                        object: false,
                    });
                }
                commands
                    .entity(entity)
                    .remove::<Strikes>()
                    .insert(Walk::fly(point(to, here.y), way.level, mind.fly));
            }
            Pursues::RidesAway { to } => {
                commands
                    .entity(entity)
                    .insert(Walk::run(point(to, here.y), way.level, mind.run));
            }
            // At a run as it comes on (`Mind::steps_back_runs`, #2489, #4421).
            Pursues::StepsBack(to) => {
                let to = point(to, here.y);
                // A step back to where it stands, the mirror of the hero's own point as it moves
                // (`0x4E4677`), ends at once: it stands, and strikes as it decides next (#2513).
                if (to - here).xz().length() < crate::hero::ARRIVED {
                    debug!("ai: {entity} stands on the hero's point and steps nowhere");
                    commands.entity(entity).remove::<Walk>();
                } else {
                    // Backwards, facing the hero (#3948).
                    let walk = if mind.steps_back_runs(&mut minds.rng) {
                        Walk::run(to, way.level, mind.run)
                    } else {
                        Walk::to(to, way.level, mind.speed)
                    };
                    commands.entity(entity).insert(walk.backwards());
                }
            }
            // Steered by the step's counters, at its gait, its walk stopping near the point
            // (#4401).
            Pursues::Steers {
                to,
                runs,
                backwards,
            } => {
                debug!(
                    "ai: {entity} is steered to {:.0},{:.0}, {:.0} from {aimed}",
                    to.x,
                    to.y,
                    (hero - here).xz().length()
                );
                let to = point(to, here.y);
                let walk = if runs {
                    Walk::run(to, way.level, mind.run)
                } else {
                    Walk::to(to, way.level, mind.speed)
                }
                .within(minds::STEERED_WITHIN);
                commands
                    .entity(entity)
                    .insert(if backwards { walk.backwards() } else { walk });
            }
            Pursues::GoesBack => {
                debug!("ai: {entity} {:?} from the fight", Why::GoesBack);
                let home = point(mind.home, here.y);
                commands
                    .entity(entity)
                    .insert(Walk::to(home, way.level, mind.speed));
            }
            // In the band, turned to the hero, it strikes, its walk to its place ended.
            Pursues::Strikes(choice) | Pursues::Pushes { choice, .. } => {
                transform.rotation = crate::hero::facing(hero - here);
                if let Some(choice) = choice {
                    let chains = std::mem::take(&mut mind.chains);
                    // A parry (`opensacred_rules::minds::parry`, #2487), at a target that fights
                    // (the hero attacking, a creature fighting) along its walk's line: it plays
                    // its defending clip once in place of the strike, neither striking nor
                    // speaking.
                    let target_fights = match foe {
                        Some(foe) => foes.get(&foe).is_some_and(|&(.., fighting, _)| fighting),
                        None => attacking,
                    };
                    if let Some(slot) = opensacred_rules::minds::parry(
                        chains,
                        target_fights,
                        walked,
                        || minds.rng.below(4),
                        clips.get(entity).ok().and_then(|npc| npc.defend_slot()),
                    ) {
                        debug!("ai: {entity} parries {aimed} by its slot {slot}");
                        commands
                            .entity(entity)
                            .remove::<Walk>()
                            .insert(crate::npcs::ScriptClip::parry(slot));
                        continue;
                    }
                    // A strike that does not chain speaks (`0x4E52D1`, #711).
                    if !chains {
                        lines.write(crate::voices::Speak {
                            speaker: entity,
                            group: crate::voices::ATTACK,
                        });
                    }
                    commands
                        .entity(entity)
                        .remove::<Walk>()
                        .insert(Strikes::at(aimed, choice).opening(!chains));
                }
            }
            // Its strike refused by the attack's start, nearer than its band (#4582): turned to
            // its target, it parries where the parry takes it, else stands, its walk ended, and
            // decides again at its next update; it does not speak.
            Pursues::Refused => {
                transform.rotation = crate::hero::facing(hero - here);
                let chains = std::mem::take(&mut mind.chains);
                let target_fights = match foe {
                    Some(foe) => foes.get(&foe).is_some_and(|&(.., fighting, _)| fighting),
                    None => attacking,
                };
                if let Some(slot) = opensacred_rules::minds::parry(
                    chains,
                    target_fights,
                    walked,
                    || minds.rng.below(4),
                    clips.get(entity).ok().and_then(|npc| npc.defend_slot()),
                ) {
                    debug!("ai: {entity} parries {aimed} by its slot {slot}");
                    commands
                        .entity(entity)
                        .remove::<Walk>()
                        .insert(crate::npcs::ScriptClip::parry(slot));
                    continue;
                }
                debug!("ai: {entity}'s strike at {aimed} is refused, nearer than its band");
                commands.entity(entity).remove::<Walk>();
            }
            Pursues::BacksOff {
                to,
                runs,
                backwards,
            } => {
                let d = (hero - here).xz().length();
                debug!(
                    "ai: {entity} backs off from the hero at {d:.0}, running {runs}, backwards                      {backwards}"
                );
                let to = point(to, here.y);
                let walk = if runs {
                    Walk::run(to, way.level, mind.run)
                } else {
                    Walk::to(to, way.level, mind.speed)
                };
                commands
                    .entity(entity)
                    .insert(if backwards { walk.backwards() } else { walk });
            }
            Pursues::GoesRound { to, runs, within } => {
                debug!("ai: {entity} goes round the hero, no straight line to it");
                let to = point(to, here.y);
                let walk = if runs {
                    Walk::run(to, way.level, mind.run)
                } else {
                    Walk::to(to, way.level, mind.speed)
                };
                commands.entity(entity).insert(walk.within(within));
            }
            // It stops where it stands, turns to the hero and shoots.
            Pursues::Shoots { choice, chain } => {
                let d = (hero - here).xz().length();
                debug!("ai: {entity} shoots at {aimed} from {d:.0}, its chain {chain:.1}");
                transform.rotation = crate::hero::facing(hero - here);
                // A shot speaks (`0x4DF06C`, #711).
                lines.write(crate::voices::Speak {
                    speaker: entity,
                    group: crate::voices::ATTACK,
                });
                // Its bolts under the Seraphim's effect 16, else 17, in place of its arrow
                // (`0x4DCB80`, #2899): the clip the effect 16's where it holds it, the bolts the
                // effect 17's where it holds it, else the effect 16's while its staff is in its
                // hand, else none (`0x4DCD70`, `0x4DD92F`, `0x4DE38C`; #3030).
                let holds = |effect| effects.is_some_and(|effects| effects.holds(effect));
                let (bfg, railgun) = (
                    holds(opensacred_rules::arts::BFG),
                    holds(opensacred_rules::arts::RAILGUN),
                );
                let bolt = opensacred_rules::arts::Bolt::of(bfg, railgun, None);
                let staff = hands.is_some_and(|hands| hands.staff);
                let fires = opensacred_rules::arts::Bolt::fired(bfg, railgun, staff);
                // Its start writes its arrows' or bolts' count into its dodge's word
                // (`0x4DD097`–`0x4DD367`).
                mind.counts(fires.map_or(1, opensacred_rules::arts::Bolt::count));
                commands.entity(entity).remove::<Walk>().insert(
                    Strikes::shot(aimed, choice, chain)
                        .bolts(bolt)
                        .firing(fires),
                );
            }
            // It stops where it stands and changes its weapons (`npcs::rearm`).
            Pursues::ToMelee(weapon) => {
                let d = (hero - here).xz().length();
                debug!(
                    "ai: {entity} puts its bow away for melee, the hero at {d:.0}, taking \
                     {weapon:?}, to take a bow again {}",
                    mind.takes_bow()
                );
                commands
                    .entity(entity)
                    .remove::<Walk>()
                    .insert(Rearms::to_melee(weapon));
            }
            // A spell that no creature of the data casts (`creature_casts::follows`): it stands
            // facing its target.
            Pursues::Casts { spell, .. } if !crate::creature_casts::follows(spell) => {
                debug!("ai: {entity} would cast {spell}, not followed");
                transform.rotation = crate::hero::facing(hero - here);
                mind.orders(spell, true);
            }
            // The terror sprinter mage's aura while its key holds it, refused (`0x51D840`).
            // On itself, a spell refused while its key holds the caster (`0x51D840`); the stone
            // and the cage at a hero above their bound of levels (`0x51D90D`, #3239); one on an
            // enemy, on the ground or on the dead at a target on another level than its own
            // (`0x51D840` at `0x449930`, docs/re/fight.md, "Across a building's levels", #3852).
            Pursues::Casts { spell, .. }
                if arts.as_deref().is_some_and(|arts| {
                    arts.tables
                        .spells
                        .iter()
                        .find(|known| known.id == spell)
                        .is_some_and(|known| {
                            decision_refused(known.launch, way.level, target_level)
                        })
                }) || ((spell == opensacred_rules::casts::SPRINTERS_AURA
                    || opensacred_rules::casts::on_itself(spell))
                    && opensacred_rules::casts::refused_while_keyed(spell)
                    && effects.is_some_and(|effects| effects.holds_any(&[spell])))
                    || rules.as_deref().is_some_and(|rules| {
                        let rank = rank.map_or(crate::fight::Rank::Common, |rank| rank.0);
                        let level = rules.creature_spell_level(mind.level, rank);
                        !opensacred_rules::spells::level_admits(
                            spell,
                            (hero_level, false),
                            (mind.level, level),
                        )
                    }) =>
            {
                // Refused, it stops facing its target and leaves its fight awake, its next thought
                // taking its target up again (#4381).
                debug!("ai: {entity} would cast {spell}, refused");
                transform.rotation = crate::hero::facing(hero - here);
                // Its cast's start wrote its count before its launch test refused it.
                mind.orders(spell, false);
                refused(&mut commands, entity, &mut mind, true);
            }
            Pursues::Casts { spell, variant } => {
                // Its cast's start writes its count, whether its launch test refuses it below, and
                // an art of its marks' (the flowers' leap) as its order first runs.
                mind.orders(spell, true);
                // A heal or a shield on its friend (#1854), else at its target; Sharifa's heal on
                // the friend of the least share of health within 700, herself first (#1883).
                let friend = if spell == opensacred_rules::casts::HEAL
                    && mind.creature == opensacred_rules::casts::SHARIFA
                {
                    let own = health.map(|health| (entity, here, health.current, health.most));
                    let candidates: Vec<((Entity, Vec3), u32, u32)> = own
                        .into_iter()
                        .chain(allies.iter().copied().filter(|&(ally, at, ..)| {
                            ally != entity
                                && (at - here).xz().length()
                                    < opensacred_rules::casts::FRIENDS_WITHIN
                        }))
                        .map(|(who, at, current, most)| ((who, at), current, most))
                        .collect();
                    opensacred_rules::casts::least_share(&candidates)
                } else if spell == opensacred_rules::casts::HEAL {
                    wounded_friend
                } else {
                    fighting_friend
                };
                let (aimed, hero) = if opensacred_rules::casts::on_a_friend(spell) {
                    friend.unwrap_or((entity, here))
                } else if opensacred_rules::casts::on_itself(spell) {
                    (entity, here)
                } else if opensacred_rules::casts::mark_8(mind.creature)
                    && hero_followers.contains(&aimed)
                    && opensacred_rules::casts::at_the_hero((heros_place - here).xz().length())
                {
                    // A follower of the hero within 750 of the hero: at the hero (`0x4D6939`).
                    (the_hero, heros_place)
                } else {
                    (aimed, hero)
                };
                // A friend on another level the launch test refuses, the caster itself passing
                // (`0x51D840`; docs/re/fight.md, "A friend on another level", #3857): it casts
                // nothing, stops and leaves its fight awake, its next thought taking its target up
                // again (#4381).
                let friend_level = if aimed == entity {
                    way.level
                } else if aimed == the_hero {
                    hero_layer
                } else {
                    foes.get(&aimed).map_or(way.level, |&(.., level)| level)
                };
                // It faces its target as it casts (docs/decisions/arts.md, "A creature's every
                // cast faces its target"), and keeps its facing for one on itself.
                if (hero - here).xz().length() > f32::EPSILON {
                    transform.rotation = crate::hero::facing(hero - here);
                }
                if opensacred_rules::casts::on_a_friend(spell)
                    && opensacred_rules::arts::launch_refused(
                        2,
                        way.level,
                        (aimed != entity).then_some(friend_level),
                    )
                {
                    debug!("ai: {entity} would cast {spell} at {aimed} on another level, refused");
                    refused(&mut commands, entity, &mut mind, true);
                } else {
                    let d = (hero - here).xz().length();
                    debug!("ai: {entity} casts {spell} at {aimed} from {d:.0}");
                    commands.entity(entity).remove::<Walk>().insert(
                        crate::creature_casts::Casting::new(spell, variant, aimed, hero),
                    );
                }
            }
            // A hold that the hero's set 52 turns (#3437): cast toward the hero still, at the
            // caster itself or at the hero's nearest hostile; with none listed it casts nothing
            // (**hypothesis**: the launch test refuses an order at no creature), and no level's
            // test (**hypothesis**: the launch test lets the caster through).
            Pursues::HoldsTurned { spell, onto } => {
                transform.rotation = crate::hero::facing(hero - here);
                mind.orders(spell, true);
                let aimed = match onto {
                    opensacred_rules::casts::Turned::Caster => Some(entity),
                    opensacred_rules::casts::Turned::Nearest => nearest.hostiles.first().copied(),
                };
                if let Some(aimed) = aimed {
                    debug!("ai: {entity} casts {spell} toward the hero, turned onto {aimed}");
                    commands
                        .entity(entity)
                        .remove::<Walk>()
                        .insert(crate::creature_casts::Casting::new(spell, 0, aimed, hero));
                } else {
                    debug!("ai: {entity}'s {spell} turned onto no hostile of the hero");
                }
            }
            // From the hero held by a knock-back it stands off, stopped out of its fight, its
            // strike and walk ended (`0x54E6D0(1, 0)`).
            Pursues::StandsOff => {
                debug!("ai: {entity} stands off from the held hero");
                commands.entity(entity).remove::<(Walk, Strikes)>();
            }
            // The type 56's dash: turned to its target, a figure of it in red sparks at each point
            // of the tick's line, and put on the last (`0x4E18CF`–`0x4E1A29`, `0x5FCCB0`, #4133).
            Pursues::Dashes => {
                transform.rotation = crate::hero::facing(hero - here);
                let line = minds::dash_line(spot(here), spot(hero));
                if let Some(&last) = line.last() {
                    let places: Vec<[f32; 2]> = line.iter().map(|p| [p.x, p.y]).collect();
                    commands.queue(move |world: &mut World| {
                        crate::group_looks::figures_at(
                            world,
                            entity,
                            &places,
                            opensacred_rules::arts::DASH_SPARKS,
                        );
                    });
                    let to = point(last, here.y);
                    let y = heights.standing(to.x, to.z, way.level).unwrap_or(here.y);
                    transform.translation = Vec3::new(to.x, y, to.z);
                }
                commands.entity(entity).remove::<(Walk, Strikes)>();
            }
            // Its dash reaches its target: a plain strike, whose reaction plays the target's hit
            // clip as any blow's, then the knock-back of 60 from where it stands ([`DashKnock`]),
            // and the 842's green sparks at its target, hit or miss (`0x4E166B`–`0x4E1716`,
            // [`PASS_SPARKS`], #4133).
            Pursues::DashStrikes => {
                transform.rotation = crate::hero::facing(hero - here);
                debug!("ai: {entity} dashes into {aimed}");
                hits.write(crate::fight::Hit {
                    attacker: entity,
                    target: aimed,
                    share: 1.0,
                    ranged: false,
                    art: None,
                    fixed: None,
                    kind: crate::fight::Kind::Plain,
                    word: crate::fight::Word::None,
                    ward: false,
                    object: false,
                });
                if aimed == the_hero {
                    commands.queue(move |world: &mut World| {
                        world.write_message(crate::knock_down::Knock {
                            hero: aimed,
                            from: here,
                            left: minds::DASH_KNOCKBACK,
                        });
                    });
                } else {
                    commands
                        .entity(aimed)
                        .remove::<(Walk, Strikes)>()
                        .insert(DashKnock(crate::making::Knocked {
                            by: entity,
                            left: minds::DASH_KNOCKBACK,
                            held: 0.0,
                            throw: None,
                            unheld: false,
                        }));
                }
                commands.queue(move |world: &mut World| {
                    world.write_message(crate::hit_sparks::Spark::at_struck(PASS_SPARKS, aimed));
                });
                commands.entity(entity).remove::<Walk>();
            }
            Pursues::Faces => {
                if walk.is_none() {
                    transform.rotation = crate::hero::facing(hero - here);
                }
            }
            Pursues::TurnsAs(facing) => {
                transform.rotation = crate::hero::facing(Vec3::new(facing.x, 0.0, facing.y));
            }
            // At a run near its target, else as it comes on (#2489).
            Pursues::KeepsBand(to) => {
                let d = (hero - here).xz().length();
                let to = point(to, here.y);
                commands
                    .entity(entity)
                    .insert(if mind.keeps_band_runs(d, &mut minds.rng) {
                        Walk::run(to, way.level, mind.run)
                    } else {
                        Walk::to(to, way.level, mind.speed)
                    });
            }
            Pursues::Strolls(to, runs) => {
                let to = point(to, here.y);
                let walk = if runs {
                    Walk::run(to, way.level, mind.run)
                } else {
                    Walk::to(to, way.level, mind.speed)
                };
                commands.entity(entity).insert(walk.within(STROLL_WITHIN));
            }
            Pursues::BlinksTo(to) => {
                // Where it may stand, with a battle fog where it leaves and where it lands
                // (`0x54D9D0`, `0x4D8F49`); else nothing.
                let at = point(to, here.y);
                if let Some(height) = heights.standing(at.x, at.z, way.level) {
                    let to = Vec3::new(at.x, height, at.z);
                    let seconds = opensacred_rules::casts::blink_fog_seconds(mind.level);
                    debug!("ai: {entity} blinks from {here} to {to}");
                    crate::battle_fogs::rise(
                        &mut commands,
                        here,
                        seconds,
                        crate::battle_fogs::Variant::Leaves,
                    );
                    crate::battle_fogs::rise(
                        &mut commands,
                        to,
                        seconds,
                        crate::battle_fogs::Variant::Lands,
                    );
                    transform.translation = to;
                    teleported(&mut commands, entity, &mut mind);
                }
            }
            Pursues::Leaps(to) => {
                let to = point(to, here.y);
                debug!("ai: {entity} leaps to {to}");
                commands
                    .entity(entity)
                    .remove::<(Walk, Strikes)>()
                    .insert(crate::creature_arts::Leaps::start(here, to));
            }
            Pursues::Hops { velocity, spin } => {
                debug!("ai: {entity} leaps at {aimed}");
                crate::spider_leaps::leap(&mut commands, entity, foe, (velocity, spin));
            }
            Pursues::TakesDagger => {
                debug!("ai: {entity} takes a dagger");
                commands
                    .entity(entity)
                    .insert(crate::npcs::Rearms::dagger());
            }
            Pursues::ThrowsDaggers { more } => {
                debug!("ai: {entity} throws its dagger at {aimed} and {more} more");
                transform.rotation = crate::hero::facing(target - here);
                commands
                    .entity(entity)
                    .remove::<(Walk, Strikes)>()
                    .insert(crate::creature_arts::Volley::new(aimed, more));
            }
            Pursues::Stares { strength } => {
                debug!("ai: {entity} stares at {aimed} of the strength {strength:.2}");
                commands.entity(entity).remove::<(Walk, Strikes)>();
                let creature = mind.creature;
                let roll = minds.rng.below(opensacred_rules::casts::STARE_BONES);
                commands.queue(move |world: &mut World| {
                    crate::creature_arts::stare(world, (entity, aimed), (creature, strength), roll);
                });
            }
            // A weapon art on an enemy, a point or the dead (the launch types 1, 3 and 4) at a
            // target on another level the launch test refuses, its creature stopping and leaving
            // its fight, dormant; one on itself is made (`0x51D840`, #3857, #4381).
            Pursues::MakesArt { art }
                if arts.as_deref().is_some_and(|arts| {
                    arts.tables
                        .weapon_arts
                        .iter()
                        .find(|known| known.id == art)
                        .is_some_and(|known| {
                            decision_refused(u16::from(known.launch), way.level, target_level)
                        })
                }) =>
            {
                debug!(
                    "ai: {entity} would make the art {art} at {aimed} on another level, refused"
                );
                refused(&mut commands, entity, &mut mind, false);
            }
            Pursues::MakesArt { art } => {
                debug!("ai: {entity} is ordered the art {art} at {aimed}");
                mind.orders(art, true);
                commands
                    .entity(entity)
                    .remove::<Walk>()
                    .insert(crate::creature_arts::Ordered { art, target: aimed });
            }
            Pursues::Hides { from } => {
                // The first of its points on the ground that it may stand on, out of the hero's
                // straight line, with a path to it (`0x4D98A4`); with none it decides again.
                let found =
                    opensacred_rules::minds::hiding_points(spot(here), from).find_map(|to| {
                        let at = point(to, here.y);
                        let height = heights.standing(at.x, at.z, None)?;
                        // The creatures on the line stop it but its target (`0x4D9995`, #3360).
                        let seen = paths::straight(hero.xz(), at.xz(), |cell| {
                            heights.walkable_on(cell, None)
                                && !crowd.stops_but(cell, None, (entity, false), aimed)
                        });
                        (!seen && way_to(here, way.level, to, &heights))
                            .then_some(Vec3::new(at.x, height, at.z))
                    });
                // Finding nowhere to hide, it decides again at its next tick.
                if let Some(to) = found {
                    debug!("ai: {entity} hides from the hero at {to}");
                    commands
                        .entity(entity)
                        .insert(Walk::run(to, None, mind.run).within(STROLL_WITHIN));
                }
            }
            Pursues::Blinks => {
                // The first of its tries about it that a straight way reaches, each within ±500
                // along each axis (`0x4D722B`).
                let level = way.level;
                let found = (0..opensacred_rules::casts::BLINK_TRIES).find_map(|_| {
                    let (x, y) = (minds.rng.below(0x8000), minds.rng.below(0x8000));
                    let (dx, dz) = opensacred_rules::casts::blink_try(x, y);
                    let to = here.xz() + Vec2::new(dx, dz);
                    // The creatures on the line stop it but the hero (`0x4D72C3`, #3360).
                    let reaches = paths::straight(here.xz(), to, |cell| {
                        heights.walkable_on(cell, level)
                            && !crowd.stops_but(cell, level, (entity, false), the_hero)
                    });
                    let height = heights.standing(to.x, to.y, level)?;
                    reaches.then_some(Vec3::new(to.x, height, to.y))
                });
                if let Some(to) = found {
                    debug!("ai: {entity} blinks from {here} to {to}");
                    // The pale green sparks of its figure where it stood (`0x4D72E8`, #2898).
                    commands.queue(move |world: &mut World| {
                        crate::group_looks::flash(
                            world,
                            entity,
                            opensacred_rules::casts::BLINK_COLOUR,
                        );
                    });
                    transform.translation = to;
                    teleported(&mut commands, entity, &mut mind);
                }
            }
            Pursues::DruidBlinks { to, level } => {
                // The blink where it may stand there (`0x54D9D0`), else nothing.
                let at = point(to, here.y);
                let Some(height) = heights.standing(at.x, at.z, way.level) else {
                    continue;
                };
                let to = Vec3::new(at.x, height, at.z);
                debug!("ai: {entity} blinks from {here} to {to} and sets thorns at {hero}");
                transform.translation = to;
                transform.rotation = crate::hero::facing(hero - to);
                teleported(&mut commands, entity, &mut mind);
                commands
                    .entity(entity)
                    .insert(crate::creature_casts::DruidThorns {
                        from: here,
                        to,
                        target: hero,
                        level,
                    });
            }
            Pursues::TakesBow(bow) => {
                let d = (hero - here).xz().length();
                debug!("ai: {entity} takes the bow {bow} again, the hero at {d:.0}");
                commands
                    .entity(entity)
                    .remove::<Walk>()
                    .insert(Rearms::bow(bow));
            }
        }
    }
}

/// Whether a strike that chained goes on into the pursuit's order `pursued`: a strike ordered at
/// once, the attack action's sub-state 1 anew as its sub-state 2 ends (`0x4E4CF0`; docs/re/fight.md,
/// "The strike's end and its chain"). Any other order, a come-on, a flight, a give-up or the
/// leash, or none, ends the chain, so that the next bout's first strike opens anew: it may parry
/// and it speaks.
fn chain_goes_on(pursued: Option<&Pursues>) -> bool {
    matches!(
        pursued,
        Some(
            Pursues::Strikes(Some(_))
                | Pursues::Pushes {
                    choice: Some(_),
                    ..
                }
        )
    )
}

/// The point a dryad of `0x20E` near its target at `target` may leap to (`0x4D86BC`, #2566), none
/// for another creature or where none fits: one it may stand on, to which its straight way runs
/// clear of all but the creatures (the order's test, `0x4FD0F0`, its flag 1), but whose straight
/// way back to it some creature blocks (`0x4FCC80`, its flag 0; the target and itself aside),
/// and from which a way leads to its target (`0x4F7710`); each point tested from where it
/// stands, in a dungeon's sector or not (docs/decisions/ai.md, "The dryads' leap's search").
fn dryads_leap(
    (entity, mind): (Entity, &Mind),
    (here, target, target_size): (Vec3, Vec3, u32),
    (level, heights, crowd, dungeon): (Level, &Heights, &Crowd, bool),
    rng: &mut Rng,
) -> Option<Spot> {
    let reach = minds::reach_f32(mind.size(), target_size).floor();
    if !matches!(mind.creature, 218 | 219)
        || mind.mark() == opensacred_rules::casts::DRYAD_LANDED
        || (target - here).xz().length().floor() >= 2.0 * reach
    {
        return None;
    }
    let target_cell = paths::cell_of(target.x, target.z);
    let open = |cell| heights.walkable_on(cell, level);
    // Its leap's line flown over the water and the fences, its way back walked (`0x4D87E8`,
    // #3358).
    let flown = |cell| heights.flown_onto(cell, level, dungeon);
    opensacred_rules::casts::leap_point(spot(here), rng, |to| {
        let at = Vec2::new(to.x, to.y);
        heights.standing(at.x, at.y, level).is_some()
            && paths::straight(here.xz(), at, flown)
            && !paths::straight(at, here.xz(), |cell| {
                open(cell) && (cell == target_cell || !crowd.stops(cell, level, entity, false))
            })
            && way_to(point(to, here.y), level, spot(target), heights)
    })
}

/// A walk or a run at the hero at `hero`, stopping within `within` of it, in the band.
fn come_on(mind: &Mind, hero: Vec3, way: &InTheWay, runs: bool, within: f32) -> Walk {
    let walk = if runs {
        Walk::run(hero, way.level, mind.run)
    } else {
        Walk::to(hero, way.level, mind.speed)
    };
    walk.within(within).coming_on()
}

/// How near its point a caster's run about its target ends (`0x4D51ED`, #1852).
const STROLL_WITHIN: f32 = 20.0;

/// Where a townsperson at `here` in danger runs from its threat, the nearest of `hostiles` within
/// 800 (`0x4F0BDA`), as the rules send it (`opensacred_rules::minds::runs_from`), not into a
/// house (docs/decisions/ai.md, "Townsfolk's traders, doors and danger"); `None` out of danger.
fn danger(here: Vec3, hostiles: &[Vec3], rng: &mut Rng) -> Option<Vec3> {
    let threat = hostiles
        .iter()
        .copied()
        .filter(|at| (*at - here).xz().length() < DANGER)
        .min_by(|a, b| {
            (*a - here)
                .length_squared()
                .total_cmp(&(*b - here).length_squared())
        })?;
    Some(point(runs_from(spot(here), spot(threat), rng), here.y))
}

/// Sends the creatures not hostile that walk under an order of their own within 91 of the hero,
/// at its look, to a point within 200 of themselves that they reach, the first of 10 tries
/// (`opensacred_rules::minds::Mind::steps_aside`, `0x547070`): only while the look finds the
/// hero's AI's state 0 (`crowd::Nearest::hero_idle`), and only a creature whose AI is not, whose
/// walk is not one of the AI's state 0 (`Walk::is_idle`). A script's walk, the original's `NPC_Goto`, stops at the hero
/// instead, whom the step's test does not let it pass (#977). The original's look stops such a
/// creature and uses its point for nothing (docs/decisions/ai.md, "Creature walking by the
/// standing hero steps aside"); a deaf one drops that stop, the event 4 (`0x52EE6B`), and walks
/// on.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their filters"
)]
fn aside(
    mut commands: Commands,
    mut minds: ResMut<Minds>,
    nearest: Res<Nearest>,
    heights: Res<Heights>,
    crowd: Res<Crowd>,
    hero: Query<&Transform, With<Body>>,
    creatures: Query<
        (Entity, &Transform, &InTheWay, &Mind, &Walk),
        (Without<Body>, Without<crate::sectors::OffTimer>),
    >,
) {
    let (Some(hero), true) = (hero.iter().next(), nearest.looked && nearest.hero_idle) else {
        return;
    };
    let hero = hero.translation;
    for (entity, transform, way, mind, walk) in &creatures {
        if walk.is_idle() || mind.thinks.deaf() {
            continue;
        }
        let here = transform.translation;
        let from = (paths::cell_of(here.x, here.z), (way.level, false));
        let reaches = |to: Spot| {
            paths::path_onto(
                from,
                paths::cell_of(to.x, to.y),
                |_| true,
                |place| {
                    let mut next = heights.neighbours(place);
                    next.retain(|&(cell, (at, _))| !crowd.stops(cell, at, entity, false));
                    next
                },
            )
            .is_some()
        };
        let Some(target) = mind.steps_aside(spot(here), spot(hero), &mut minds.rng, reaches) else {
            continue;
        };
        let target = point(target, here.y);
        debug!(
            "ai: {entity} {:?} from {:.0},{:.0} to {:.0},{:.0}",
            Why::StepsAside,
            here.x,
            here.z,
            target.x,
            target.z
        );
        commands
            .entity(entity)
            .insert(Walk::to(target, way.level, mind.speed));
    }
}

/// The peaceful creatures' behaviours while they stand awake, at every tick (`0x4EF150`); a
/// creature farther than 1,500 from the hero goes dormant again, a townsperson farther than 600
/// times the camera's zoom. A townsperson decides at each of the hero's looks, which wake it, as
/// the original's goes dormant after most of its rolls and decides again when woken. An idle
/// creature, or a townsperson between its rolls, that shares its cell with another parts from it
/// by chance (`0x544890`); an animal awake strolls at once. The decisions are the rules'
/// (`opensacred_rules::minds`); this system finds the creatures, the doors and the cells they
/// take, and walks, turns and stops them.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their filters"
)]
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes its resources and queries as arguments"
)]
fn behave(
    mut commands: Commands,
    mut minds: ResMut<Minds>,
    nearest: Res<Nearest>,
    crowd: Res<Crowd>,
    (heights, dungeons): (Res<Heights>, Option<Res<crate::daynight::Dungeons>>),
    (hero, keys, hero_gait): (
        Query<(Entity, &Transform, &Body, Option<&crate::attack::Attack>)>,
        crate::controls::Keys,
        Option<Res<crate::hero::Hero>>,
    ),
    cameras: Query<&Projection, crate::iso::Eye>,
    doors: Query<(Entity, &Object, &Door), Without<Mind>>,
    npcs: Option<Res<Npcs>>,
    clock: Res<Clock>,
    daemon: Res<Daemon>,
    mut creatures: Query<
        (Entity, &mut Transform, &InTheWay, &mut Mind, Option<&Walk>),
        (
            Without<Body>,
            Without<crate::npcs::Dies>,
            Without<crate::sectors::OffTimer>,
        ),
    >,
    forms: Option<Res<crate::forms::Forms>>,
    (followers, queued, arms, clips, (ran, once)): (
        Query<(), With<crate::followers::Follower>>,
        Query<
            (),
            Or<(
                With<crate::npcs::ScriptQueue>,
                With<crate::npcs::ScriptClip>,
            )>,
        >,
        Query<&crate::npcs::Arms>,
        Query<&crate::npcs::Npc>,
        (
            Query<(), With<Ran>>,
            Query<(), Or<(With<crate::npcs::ScriptClip>, With<Talks>)>>,
        ),
    ),
) {
    let Some((the_hero, hero, body, attack)) = hero.iter().next() else {
        return;
    };
    // The hero shoos the children standing with Shift held, the walk's key (`0x4F2AD7`, #1364).
    let shoos = body.moving().is_none() && keys.pressed(crate::controls::Action::Walk);
    // The hero attacks while its attack has a target (`0x4EB890`).
    let hero_attacks = attack.is_some_and(|attack| attack.target().is_some());
    // The hero's gait, which a child that follows her takes (docs/re/ai.md, "Partners").
    let hero_runs = hero_gait.is_none_or(|hero| hero.gait == crate::hero::Gait::Run);
    let hero = hero.translation;
    // Every creature as a guard sees it, for the nearest hostile to it, the hero among them
    // (`0x4EEE40`): the hero of its side 1 and a type of no exception's.
    let others: Vec<Other> = creatures
        .iter()
        .map(|(entity, transform, _, mind, _)| Other::of(entity, transform.translation, mind))
        .chain(std::iter::once(Other {
            entity: the_hero,
            at: hero,
            side: minds::HEROES,
            creature: 0,
            class: 0,
            level: 0,
            size: minds::SIZE,
            turned: false,
            fighting: false,
            tagged: false,
        }))
        .collect();
    // Whether the hero stands on a settlement's ground, where the children gather about it.
    let in_settlement = heights
        .flags(paths::cell_of(hero.x, hero.z))
        .is_some_and(|flags| flags & SETTLEMENT != 0);
    // The children at play this tick, whom the others follow.
    let mut playing: Vec<(Entity, Vec3)> = Vec::new();
    // The camera's zoom, its scale.
    let zoom = cameras
        .iter()
        .find_map(|projection| match projection {
            Projection::Orthographic(ortho) => Some(ortho.scale),
            _ => None,
        })
        .unwrap_or(1.0);
    let side = crate::iso::CELL * 64.0;
    let sector = |p: Vec3| ((p.x / side).floor(), (p.z / side).floor());
    // What the animals may fear: every creature, an animal of the classes 4 and 6 only while it
    // attacks, and the hero (`minds::Mind::fears`, #1364).
    let feared: Vec<(Entity, Vec3, bool, u32, bool)> = creatures
        .iter()
        .map(|(entity, transform, _, mind, _)| {
            (
                entity,
                transform.translation,
                matches!(mind.class, 4 | 6),
                mind.flags,
                mind.fighting(),
            )
        })
        .chain(std::iter::once((
            Entity::PLACEHOLDER,
            hero,
            false,
            0,
            hero_attacks,
        )))
        .collect();
    // What the townsfolk visit and take for partners: the farm and wild animals, the humans of
    // class 3 and the traders, at the hero's looks.
    let [animals, humans, traders]: [Vec<(Entity, Vec3)>; 3] = if nearest.looked {
        let of = |wanted: fn(&Mind) -> bool| -> Vec<(Entity, Vec3)> {
            creatures
                .iter()
                .filter(|(_, _, _, mind, _)| wanted(mind))
                .map(|(entity, transform, ..)| (entity, transform.translation))
                .collect()
        };
        [
            of(|mind| mind.class == minds::ANIMAL_CLASS && mind.is_animal()),
            of(|mind| mind.class == 3),
            of(|mind| mind.trader),
        ]
    } else {
        [Vec::new(), Vec::new(), Vec::new()]
    };
    // The creatures that others follow as their partners.
    let followed: std::collections::HashMap<Entity, Partner> = creatures
        .iter()
        .filter_map(|(_, _, _, mind, _)| mind.partner)
        .filter_map(|partner| {
            let (_, transform, _, mind, walk) = creatures.get(partner).ok()?;
            let kept = (ran.contains(partner), once.contains(partner));
            Some((
                partner,
                Partner::creature(transform.translation, mind, walk, kept),
            ))
        })
        .collect();
    // The hero's hostiles, which put the townsfolk near them in danger: those its last look
    // took (`0xAD3CE0`, `crowd::look`).
    let hostiles: Vec<Vec3> = nearest
        .hostiles
        .iter()
        .filter_map(|&hostile| creatures.get(hostile).ok())
        .map(|(_, transform, ..)| transform.translation)
        .collect();
    // The doors at their logical positions, with their points, and those barred, at the hero's
    // looks.
    let barred: Vec<Entity> = if nearest.looked {
        doors
            .iter()
            .filter(|(_, _, door)| npcs.as_ref().is_some_and(|npcs| npcs.locked(door)))
            .map(|(entity, ..)| entity)
            .collect()
    } else {
        Vec::new()
    };
    let barred = |door: Entity| barred.contains(&door);
    let doors: Vec<(Entity, Vec3, Option<DoorPoints>)> = if nearest.looked {
        doors
            .iter()
            .map(|(entity, object, door)| {
                let points = npcs
                    .as_ref()
                    .and_then(|npcs| door_points(door, npcs.door_cell(door), &heights));
                (entity, object.at, points)
            })
            .collect()
    } else {
        Vec::new()
    };
    // The doors to open and to close this tick.
    let mut swings: Vec<(Entity, bool)> = Vec::new();
    // At dusk and by night the townsfolk take the evening's way (`0x41BB50`, `0x41BAB0`).
    let evening = matches!(clock.phase(), Phase::Dusk | Phase::Night);
    // By night, not at dusk, the guards and the townsfolk take torches (`0x41BAB0`).
    let night = clock.phase() == Phase::Night;
    let mut walks = Vec::new();
    let mut turns: Vec<(Entity, Vec3)> = Vec::new();
    // The last child shooed this tick, which the hero faces (#3150).
    let mut shooed: Option<Vec3> = None;
    let mut stops: Vec<Entity> = Vec::new();
    // The doings written on others than the one deciding: a meeting's partner's (`0x4FC650`).
    let mut doings: Vec<(Entity, u16)> = Vec::new();
    let mut torches: Vec<(Entity, minds::Torch)> = Vec::new();
    for (entity, transform, way, mut mind, walk) in &mut creatures {
        // A follower keeps by its master instead (`followers`), and one whose script's queue runs
        // by its queue (`0x544890` at `0x545B1B`, #1220).
        if followers.contains(entity) || queued.contains(entity) {
            continue;
        }
        let here = transform.translation;
        let left = || arms.get(entity).ok().and_then(crate::npcs::Arms::left);
        // On the ground outside a dungeon a flyer takes off (`+0x24` 0, `0x63D180`, #2250).
        let in_the_open = way.level.is_none()
            && !dungeons
                .as_deref()
                .is_some_and(|dungeons| dungeons.holds(here.x, here.z));
        // Its first test (`0x4EF97D`).
        if mind.guards_far((here - hero).xz().length(), &mut minds.rng) {
            continue;
        }
        // A guard awake within 1,500 of the hero takes a torch into its empty left hand by night
        // and puts it away by day (`0x4EFA50`), before it looks for a foe.
        if mind.active
            && mind.is_guard()
            && (here - hero).xz().length() <= BEHAVES_WITHIN
            && let Some(torch) = mind.guard_torch(odd(mind.home), night, left())
        {
            torches.push((entity, torch));
        }
        // A guard awake, walking or standing, attacks the nearest creature of the 3 × 3 sectors
        // about it that it is hostile to, within 500 (`0x4EF150`, `0x4EEE40`, the event `0x100`).
        if mind.active
            && mind.is_guard()
            && (here - hero).xz().length() <= BEHAVES_WITHIN
            && let Some(foe) = nearest_foe(entity, here, &mind, &others)
            && mind.guards(spot(here), spot(foe.at))
        {
            let d = (foe.at - here).xz().length();
            debug!(
                "ai: {entity} {:?} {}, a {} of the side {}, from {d:.0}",
                Why::Attacks,
                foe.entity,
                foe.creature,
                foe.side
            );
            mind.foe = (foe.entity != the_hero).then_some(foe.entity);
            mind.activity = activity::FIGHTS;
            // The event `0x100` it sends itself stops nothing: a stroll walks on until its
            // melee decides (#4300).
            mind.enters(Entry::Own, true);
            continue;
        }
        // Its doing at every run of its behaviour: a guard's post, one that stands its own
        // (`0x4EFB03`, `0x4F46C9`).
        if mind.active && mind.is_guard() {
            mind.activity = activity::GUARDS;
        } else if mind.stands_by_flags() {
            mind.activity = activity::STANDS;
        }
        if let Some(walk) = walk {
            // A guard decides as it walks too, the others only standing (`0x4EE030`, #608): on a
            // stroll it turns back to its post from farther than 90.
            let walking = (false, Some(spot(walk.target())), in_the_open);
            if mind.active
                && mind.is_guard()
                && !walk.comes_on()
                && let Some((target, why)) = mind.behaves(spot(here), None, walking, &mut minds.rng)
            {
                let target = point(target, here.y);
                debug!(
                    "ai: {entity} {why:?} on its way from {:.0},{:.0} to {:.0},{:.0}",
                    here.x, here.z, target.x, target.z
                );
                walks.push((entity, Walk::to(target, way.level, mind.speed)));
                // A hostile guard's walk takes it back to the AI's state 0 (#3073).
                if mind.on_guard() {
                    mind.active = false;
                }
            }
            continue;
        }
        // Through its door, in or out, it closes it behind it (the sub-states 2 and 3).
        if let Some(door) = mind.door.take() {
            swings.push((door, false));
        }
        // At its door's outer point it opens the door and walks through to its inner point onto
        // the building's floor (the sub-states 9 and 7); one that stopped farther than
        // [`OPENS_WITHIN`] from the door gives up, to decide again (docs/decisions/ai.md,
        // "Townsfolk's traders, doors and danger").
        if let Some((door, at, inner)) = mind.entering.take()
            && (at - here).xz().length() <= OPENS_WITHIN
        {
            debug!(
                "ai: {entity} {:?} from {:.0},{:.0} to {:.0},{:.0}",
                Why::GoesIn,
                here.x,
                here.z,
                inner.x,
                inner.z
            );
            mind.door = Some(door);
            swings.push((door, true));
            // Before the Daemon it runs through.
            let runs = daemon_near(daemon.0, spot(here), spot(hero));
            walks.push((entity, townsfolk_walk(inner, way.level, &mind, runs)));
            continue;
        }
        // At the trader it walked to, it talks once (the sub-states 12 and 13), and stays, where
        // the original's goes into a house (docs/decisions/ai.md, "Townsfolk's traders, doors and
        // danger").
        if mind.visiting.take().is_some() {
            commands.entity(entity).insert(Talks);
            continue;
        }
        // A creature with a partner follows it, before its own behaviour, while the hero is
        // within 1,500 of it; a child forgets it where the hero stands off a settlement's ground
        // (`0x4EF191`–`0x4EF29D`), the hero's followers skipped above.
        if let Some(partner) = mind.partner {
            mind.activity = activity::FOLLOWS;
            if mind.keeps_to_settlements() && !in_settlement {
                mind.partner = None;
                continue;
            }
            if (here - hero).xz().length() > BEHAVES_WITHIN {
                mind.active = false;
                continue;
            }
            // Not followed (#5664): a partner in the action 3 or 5 or the AI's state 11 or 6 with
            // `+0x158` set fights too (`0x4EF373`–`0x4EF455`).
            let found = if partner == the_hero {
                Some(Partner::hero(hero, hero_runs, hero_attacks))
            } else {
                followed.get(&partner).copied()
            };
            // Not followed (#5665): the original finds its partner by its id's slot alone
            // (`0x5FE000`), a dead one as its body, and stands where the slot holds no creature.
            let Some(found) = found else {
                mind.partner = None;
                continue;
            };
            let at = found.at;
            // Not followed (#5659): it follows while it plays a clip once (`0x4EF4BD`).
            let nearest_hostile = (!nearest.hostiles.is_empty()).then_some(nearest.distance);
            let danger = minds::in_danger(nearest_hostile, found.fights);
            let why = follow(spot(here), spot(at), (found.player, danger));
            debug!(
                "ai: {entity} {why:?} from {:.0},{:.0} about {partner} at {:.0},{:.0}",
                here.x, here.z, at.x, at.z
            );
            let gait = |to: Vec3, runs: bool| {
                if runs {
                    Walk::run(to, way.level, mind.run)
                } else {
                    Walk::to(to, way.level, mind.speed)
                }
            };
            // Not followed (#5661): its walk takes its partner's floor (`0x4EF6E4`–`0x4EF724`),
            // and its step-off the ground or a floor up to its own at random
            // (`0x4EF63C`–`0x4EF681`).
            match why {
                // In danger, its partner farther than 500, it stands (`0x4F363D`).
                // Not followed (#5657): within 500 it is ordered off first (`0x539F60`).
                Why::Stands => {}
                Why::Follows => {
                    // Not followed (#5659): its walk's each search takes its partner's gait again
                    // (`0x4F6073`–`0x4F61D9`).
                    // Not followed (#5660): its moving action re-aims it at its partner farther
                    // than 270 and stops it within 200 (`0x4F4C57`–`0x4F4F60`).
                    walks.push((entity, gait(at, found.run_after())));
                    if minds::forgets_on_its_way((at - here).xz().length()) {
                        mind.last = Some(partner);
                        mind.partner = None;
                    }
                }
                // To no point that it reaches it stands, its partner kept (`0x4F00B4`).
                Why::StepsOff => {
                    let reached = |to: Spot| reaches(here, way.level, to, &heights);
                    if let Some(target) = steps_off(spot(at), &mut minds.rng, reached) {
                        walks.push((entity, gait(point(target, at.y), found.runs)));
                    }
                }
                // Not followed (#5662): within 150 it steps off first, and stands with no point
                // reached (`0x4F00B4`).
                Why::Meets => {
                    let npc = clips.get(entity).ok();
                    let meeting = (&mut turns, &mut doings, &mut stops);
                    let mind = (&mut *mind, npc.is_some());
                    let met = (partner, &found);
                    match meets((entity, here), met, mind, &mut minds.rng, meeting) {
                        Talk::Slaps => {
                            if let Some(npc) = npc {
                                debug!("ai: {entity} slaps {partner}");
                                let slot = npc.fidget_slot(minds::Fidget::Attack);
                                commands
                                    .entity(entity)
                                    .insert(crate::npcs::ScriptClip::fidget(slot));
                            }
                        }
                        Talk::Talks => {
                            commands.entity(entity).insert(Talks);
                        }
                        Talk::Silent => {}
                    }
                }
                // Beyond 900 it forgets its partner, its last kept (`0x4EF6AF`–`0x4EF6DF`).
                Why::GoesBack => mind.partner = None,
                _ => {
                    mind.last = Some(partner);
                    mind.partner = None;
                }
            }
            continue;
        }
        let crowded = crowd.crowded(paths::cell_of(here.x, here.z), way.level, entity);
        let folk = mind.is_townsperson();
        if mind.active && !mind.is_guard() && (here - hero).xz().length() > mind.range(zoom) {
            mind.active = false;
            // At dusk and by night one on the ground goes dormant in a house: by the nearest door
            // within [`DOOR_WITHIN`] of it, put there at once (`0x4F0ADC`, `0x4EEFCB`).
            if folk && evening && way.level.is_none() {
                let door = nearest_door(here, &doors, barred)
                    .map(|(_, at, _)| at)
                    .filter(|&at| (at - here).xz().length() <= DOOR_WITHIN);
                if let Some((at, level)) =
                    door.and_then(|door| indoors(door, &heights, &mut minds.rng))
                {
                    debug!(
                        "ai: {entity} {:?} from {:.0},{:.0} to {:.0},{:.0}",
                        Why::PutIn,
                        here.x,
                        here.z,
                        at.x,
                        at.z
                    );
                    commands
                        .entity(entity)
                        .insert((PutAt { at, level }, crate::npcs::JustPlaced));
                }
            }
        }
        // A townsperson awake in danger runs from its threat, at every tick it stands
        // (docs/decisions/ai.md, "Townsfolk's traders, doors and danger").
        if mind.active
            && folk
            && !mind.dialogue
            && let Some(target) = danger(here, &hostiles, &mut minds.rng)
        {
            // Away from a danger (`0x4F1875`).
            mind.activity = activity::WALKS + 1;
            debug!(
                "ai: {entity} {:?} from {:.0},{:.0} to {:.0},{:.0}",
                Why::Flees,
                here.x,
                here.z,
                target.x,
                target.z
            );
            walks.push((entity, Walk::run(target, way.level, mind.run)));
            continue;
        }
        // A townsperson awake decides at a look of the hero's, unless its dialogue holds it.
        if mind.active && folk && nearest.looked && !mind.dialogue {
            let (x, y) = sector(here);
            // The nearest door (`0x4EE300`), which the day's way leaves by and the roll's stop
            // measures from, and the one the evening's way and the going in take, within
            // [`DOOR_WITHIN`] (`0x4F1068`, `0x4F39BF`).
            // Not followed (#5652): these two leave out the door of `+0x124`, one within 350 of
            // which their event `0x21` left closed.
            let nearest_door = nearest_door(here, &doors, barred);
            let door_within =
                nearest_door.filter(|&(_, at, _)| (at - here).xz().length() <= DOOR_WITHIN);
            let door = door_within.map(|(_, at, _)| at);
            // Going through it, it opens its door (`0x4FC8D0`).
            let through =
                |mind: &mut Mind,
                 swings: &mut Vec<(Entity, bool)>,
                 by: Option<(Entity, Vec3, Option<DoorPoints>)>| {
                    if let Some((door, ..)) = by {
                        mind.door = Some(door);
                        swings.push((door, true));
                    }
                };
            // Going in, it walks to the door's outer point from afar, and within 350 opens it and
            // walks through to its inner point (#431); without the points, through the
            // building's entrance to a cell inside.
            let goes_in = |mind: &mut Mind,
                           swings: &mut Vec<(Entity, bool)>,
                           rng: &mut Rng|
             -> Option<Vec3> {
                match door_within.and_then(|door| entering(door, here, &heights)) {
                    Some(Entering::ToDoor(outer, then)) => {
                        mind.entering = Some(then);
                        Some(outer)
                    }
                    Some(Entering::Through(door, inner)) => {
                        mind.door = Some(door);
                        swings.push((door, true));
                        Some(inner)
                    }
                    None => {
                        let (inside, _) = door.and_then(|door| indoors(door, &heights, rng))?;
                        through(mind, swings, door_within);
                        Some(inside)
                    }
                }
            };
            // At dusk and by night, or with the Daemon near, on a free cell, it takes the
            // evening's way (`0x4F0F5E`): indoors it walks among the building's cells; outdoors
            // it goes into the house of the nearest door, by stages from afar, and without a
            // door it wanders.
            let before_daemon = daemon_near(daemon.0, spot(here), spot(hero));
            // Not followed (#5550): before the Daemon a townsperson is in danger only while the
            // hero has solved fewer than 25 quests (`+0x2CF`); else its line is yellow or green by
            // its rolls and it walks to within 50 to 150 of her.
            // Before the Daemon, in one case of three, it shows its fear over itself
            // (`0x4F0DAC`, red while the hero has solved fewer than 25 quests).
            if before_daemon
                && !crowded
                && let Some(line) = daemon_fear(&mut minds.rng)
            {
                commands.entity(entity).insert(Says::new(line, FEAR_RED));
            }
            if (evening || before_daemon) && !crowded {
                let inside = way.level.is_some();
                // Outdoors by night it takes a torch; indoors it puts away what it holds in its
                // left hand (`0x4F0FA8`, `0x4F1898`).
                if let Some(torch) = mind.townsperson_torch(!inside, (!inside, night), left()) {
                    torches.push((entity, torch));
                }
                // Its doing: the evening's way taken, then its stage's, one more before the
                // Daemon (`0x4F0F72`, `0x4F1037`, `0x4F1AAB`, `0x4F2FEB`).
                let danger = u16::from(before_daemon);
                mind.activity = activity::SLEEPS + danger;
                let stage = match evening_way(spot(here), inside, door.map(spot), &mut minds.rng) {
                    Evening::Indoors => {
                        mind.activity = activity::NERVOUS;
                        indoors(here, &heights, &mut minds.rng).map(|(to, _)| (to, Why::Wanders))
                    }
                    Evening::Toward(to) => {
                        mind.activity = activity::TO_DOOR + danger;
                        Some((point(to, here.y), Why::GoesIn))
                    }
                    Evening::GoesIn => {
                        mind.activity = activity::TO_DOOR + danger;
                        goes_in(&mut mind, &mut swings, &mut minds.rng).map(|to| (to, Why::GoesIn))
                    }
                    Evening::Wanders(to) => {
                        mind.activity = activity::WALKS + danger;
                        Some((point(to, here.y), Why::Wanders))
                    }
                };
                if let Some((target, why)) = stage {
                    debug!(
                        "ai: {entity} {why:?} from {:.0},{:.0} to {:.0},{:.0}",
                        here.x, here.z, target.x, target.z
                    );
                    // Outdoors, before the Daemon, it runs (`0x4F138D`, `0x4F17B7`).
                    let runs = before_daemon && !inside;
                    walks.push((entity, townsfolk_walk(target, way.level, &mind, runs)));
                }
                continue;
            }
            // On the day's way it puts away what its left hand holds, but outdoors by night
            // (`0x4F1ACF`).
            if let Some(torch) = mind.townsperson_torch(false, (way.level.is_none(), night), left())
            {
                torches.push((entity, torch));
            }
            // Indoors on a free cell, it leaves by day (`0x4F1AB9`).
            if way.level.is_some()
                && !crowded
                && let Some(target) =
                    nearest_door.and_then(|(_, door, _)| outdoors(door, &heights, &mut minds.rng))
            {
                debug!(
                    "ai: {entity} {:?} from {:.0},{:.0} to {:.0},{:.0}",
                    Why::GoesOut,
                    here.x,
                    here.z,
                    target.x,
                    target.z
                );
                through(&mut mind, &mut swings, nearest_door);
                mind.activity = activity::GOES_OUT;
                walks.push((entity, Walk::to(target, way.level, mind.speed)));
                continue;
            }
            let nearest = |of: &[(Entity, Vec3)]| {
                of.iter()
                    .filter(|&&(other, at)| {
                        let (ax, ay) = sector(at);
                        other != entity
                            && Some(other) != mind.last
                            && (ax - x).abs() <= 1.0
                            && (ay - y).abs() <= 1.0
                    })
                    .min_by(|a, b| {
                        let da = (a.1 - here).length_squared();
                        da.total_cmp(&(b.1 - here).length_squared())
                    })
                    .copied()
            };
            let (human, animal) = (nearest(&humans), nearest(&animals));
            let near_traders = traders
                .iter()
                .filter(|&&(other, at)| {
                    let (ax, ay) = sector(at);
                    other != entity && (ax - x).abs() <= 1.0 && (ay - y).abs() <= 1.0
                })
                .map(|&trader| (trader, spot(trader.1)))
                .collect();
            let trader = trader_for(spot(here), near_traders);
            match townsperson(&mind, human, animal, trader, &mut minds.rng) {
                Decision::Visits((animal, target)) => {
                    mind.last = Some(animal);
                    mind.activity = activity::ANIMAL;
                    debug!(
                        "ai: {entity} {:?} from {:.0},{:.0} to {:.0},{:.0}",
                        Why::Visits,
                        here.x,
                        here.z,
                        target.x,
                        target.z
                    );
                    walks.push((entity, Walk::to(target, way.level, mind.speed)));
                    continue;
                }
                Decision::GoesHome => {
                    mind.activity = activity::GOES_HOME;
                    let target = point(mind.home, here.y);
                    debug!(
                        "ai: {entity} {:?} from {:.0},{:.0} to {:.0},{:.0}",
                        Why::GoesHome,
                        here.x,
                        here.z,
                        target.x,
                        target.z
                    );
                    walks.push((entity, Walk::to(target, way.level, mind.speed)));
                    continue;
                }
                Decision::Partner((partner, _), home) => {
                    debug!("ai: {entity} {:?} {partner}", Why::TakesPartner);
                    mind.partner = Some(partner);
                    mind.activity = if home {
                        activity::GOES_HOME
                    } else {
                        activity::ROMANCE
                    };
                    if home {
                        let home = point(mind.home, here.y);
                        walks.push((entity, Walk::to(home, way.level, mind.speed)));
                    }
                    continue;
                }
                Decision::Trade((trader, at)) => {
                    debug!(
                        "ai: {entity} {:?} from {:.0},{:.0} at {trader} at {:.0},{:.0}",
                        Why::Trades,
                        here.x,
                        here.z,
                        at.x,
                        at.z
                    );
                    mind.last = Some(trader);
                    mind.visiting = Some(trader);
                    mind.activity = activity::TRADER;
                    let walk = Walk::to(at, way.level, mind.speed).within(AT_THE_TRADER);
                    walks.push((entity, walk));
                    continue;
                }
                Decision::Child => {
                    // A child flees before a hero of the type 7, the Vampiress by night, as
                    // before the Daemon's 9 (`0x4F2AD7`, #2897).
                    let feared =
                        daemon.0 || forms.as_deref().is_some_and(crate::forms::Forms::by_night);
                    let does = child(
                        &mind,
                        spot(here),
                        (spot(hero), feared, shoos),
                        in_settlement,
                        &mut minds.rng,
                    );
                    debug!("ai: {entity} {:?} {does:?}", Why::Plays);
                    match does {
                        Child::Plays(to) => {
                            mind.activity = activity::WALKS;
                            let to = point(to, here.y);
                            walks.push((entity, Walk::run(to, way.level, mind.run)));
                            playing.push((entity, here));
                        }
                        Child::FollowsHero => mind.partner = Some(the_hero),
                        Child::LooksUp => turns.push((entity, hero)),
                        Child::Speaks(line) => {
                            turns.push((entity, hero));
                            commands.entity(entity).insert(Says::new(line, CHILD_GREEN));
                        }
                        Child::RunsUp(to) | Child::Flees(to) => {
                            let to = point(to, here.y);
                            walks.push((entity, Walk::run(to, way.level, mind.run)));
                        }
                        Child::Shooed(to) => {
                            mind.activity = activity::WALKS;
                            shooed = Some(here);
                            let to = point(to, here.y);
                            walks.push((entity, Walk::run(to, way.level, mind.run)));
                        }
                        Child::Stays => {}
                    }
                    continue;
                }
                Decision::House => {
                    mind.activity = activity::GOES_IN;
                    if let Some(target) = goes_in(&mut mind, &mut swings, &mut minds.rng) {
                        debug!(
                            "ai: {entity} {:?} from {:.0},{:.0} to {:.0},{:.0}",
                            Why::GoesIn,
                            here.x,
                            here.z,
                            target.x,
                            target.z
                        );
                        walks.push((entity, Walk::to(target, way.level, mind.speed)));
                        continue;
                    }
                }
                Decision::Juggle => {
                    let (instrument, on) = mind.juggles(&mut minds.rng);
                    debug!("ai: {entity} {:?} {instrument} on {on}", Why::Juggles);
                    commands.entity(entity).insert(Plays { instrument, on });
                    continue;
                }
                Decision::Stop => {
                    mind.activity = activity::NONE;
                    // Standing by a door's point, it walks off within 250 of itself as a trader's
                    // visit's sub-state 12, to talk once where it stands again (`0x4F332F`,
                    // docs/re/ai.md, "The roll", #3424).
                    if by_door_point(nearest_door, here) {
                        mind.activity = activity::WALKS_OFF;
                        mind.visiting = Some(entity);
                        let target = point(minds::walks_off(spot(here), &mut minds.rng), here.y);
                        debug!(
                            "ai: {entity} walks off a door's point from {:.0},{:.0} to {:.0},{:.0}",
                            here.x, here.z, target.x, target.z
                        );
                        walks.push((entity, Walk::to(target, way.level, mind.speed)));
                        continue;
                    }
                }
            }
        }
        // Held (`+0x200` bit `0x40000`, `Mind::held`), it neither parts, its standing action
        // returning at once (`0x5448CA`), nor takes a behaviour's decision, every hold but the
        // bare-handed `Attacke`'s stopping it into the idle state, which does nothing while it is
        // held (`0x542B4B`; docs/re/ai.md, "A held creature").
        if mind.held() {
            continue;
        }
        if !mind.active || folk {
            // Not followed (#5552): a creature of a behaviour that stands crowded wakes
            // (`0x54647A`), and so an animal strolls at once.
            let on_ground = way.level.is_none();
            if let Some(target) = mind.parts(spot(here), (crowded, on_ground), &mut minds.rng) {
                let target = point(target, here.y);
                debug!(
                    "ai: {entity} {:?} from {:.0},{:.0} to {:.0},{:.0}",
                    Why::Parts,
                    here.x,
                    here.z,
                    target.x,
                    target.z
                );
                // The standing action's (`0x544890`), with the AI's state 0; a flyer's flown
                // (`flight::take_wing`).
                walks.push((entity, Walk::to(target, way.level, mind.speed).idle()));
            }
            continue;
        }
        // The nearest it fears in its own sector, each within its distance; it flees whatever
        // the hero wears, the effect 855's and set 41's terror being a swooping flyer's (#3596).
        let fear = mind.nearest_feared(
            spot(here),
            feared
                .iter()
                .filter(|&&(other, at, ..)| other != entity && sector(at) == sector(here))
                .map(|&(_, at, animal, flags, attacks)| minds::Fearsome {
                    at: spot(at),
                    animal,
                    flags,
                    attacks,
                }),
        );
        let Some((target, why)) = mind.behaves(
            spot(here),
            fear,
            (crowded, None, in_the_open),
            &mut minds.rng,
        ) else {
            continue;
        };
        let target = point(target, here.y);
        debug!(
            "ai: {entity} {why:?} from {:.0},{:.0} to {:.0},{:.0}",
            here.x, here.z, target.x, target.z
        );
        walks.push((
            entity,
            match mind.gait(why, in_the_open) {
                minds::Gait::Flies => Walk::fly(target, way.level, mind.fly),
                minds::Gait::Runs => Walk::run(target, way.level, mind.run),
                minds::Gait::Walks => Walk::to(target, way.level, mind.speed),
            },
        ));
        // A hostile guard's walk back to its post or its stroll takes it back to the AI's state 0
        // (#3073).
        if mind.on_guard() {
            mind.active = false;
        }
    }
    let sent: std::collections::HashSet<Entity> = walks.iter().map(|&(entity, _)| entity).collect();
    for (entity, walk) in walks {
        commands.entity(entity).insert(walk);
    }
    // A partner stopped at a meeting stands in the AI's state 0, its behaviour ended
    // (`0x54E6D0`).
    for entity in stops {
        commands.entity(entity).remove::<Walk>();
        if let Ok((.., mut mind, _)) = creatures.get_mut(entity) {
            mind.active = false;
        }
    }
    for (door, open) in swings {
        commands.entity(door).insert(Swing::to(open));
    }
    // Its torch taken or put away as it rearms (`npcs::Rearms`), unless it rearms already.
    for (entity, torch) in torches {
        debug!("ai: {entity} {torch:?} a torch");
        commands.entity(entity).insert_if_new(Rearms::torch(torch));
    }
    // The other idle children within 600 of one at play, without a dialogue, run after it
    // (`0x4EE820`); not one sent off this tick (`sent`).
    for (leader, at) in playing {
        let (lx, ly) = sector(at);
        for (entity, transform, _, mut mind, walk) in &mut creatures {
            let (x, y) = sector(transform.translation);
            if entity != leader
                && walk.is_none()
                && !sent.contains(&entity)
                && mind.is_child()
                && mind.partner.is_none()
                && !mind.dialogue
                && (x - lx).abs() <= 1.0
                && (y - ly).abs() <= 1.0
                && (transform.translation - at).xz().length() <= PLAYMATES
            {
                debug!("ai: {entity} {:?} {leader}", Why::Gathers);
                mind.partner = Some(leader);
            }
        }
    }
    for (entity, doing) in doings {
        if let Ok((_, _, _, mut mind, ..)) = creatures.get_mut(entity) {
            mind.activity = doing;
        }
    }
    for (entity, at) in turns {
        if let Ok((_, mut transform, ..)) = creatures.get_mut(entity) {
            transform.rotation = crate::hero::facing(at - transform.translation);
        }
    }
    if let Some(toward) = shooed {
        commands.entity(the_hero).insert(Shoos {
            toward,
            left: SHOO_HOLDS,
        });
    }
}

/// How long the hero's stance's bit of a shoo holds, until its next look clears it (**estimate**:
/// its look every 0.3 s; seen 0.08 to 0.33 s, #3517).
const SHOO_HOLDS: f32 = 0.3;

/// The hero's stance's bit of a shoo (`0x4F2C8C`; docs/re/ai.md, "Children and jugglers",
/// #3150): it faces the child that it shooed last, `toward`, at once (`0x44DD90`), and its ring
/// shows while the bit holds (`health_rings`), `left` seconds more.
#[derive(Component, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Shoos {
    pub toward: Vec3,
    pub left: f32,
}

/// Turns the hero to the child it shoos at once, no clip turning it, and lets the shoo's bit go
/// as its time runs out.
fn face_shooed(
    mut commands: Commands,
    time: Res<Time>,
    mut heroes: Query<(Entity, &mut Transform, &mut Shoos), With<Body>>,
) {
    for (hero, mut transform, mut shoos) in &mut heroes {
        if shoos.is_changed() {
            let to = (shoos.toward - transform.translation).with_y(0.0);
            if to.length_squared() > 0.0 {
                transform.rotation = crate::hero::facing(to);
            }
        }
        shoos.left -= time.delta_secs();
        if shoos.left <= 0.0 {
            commands.entity(hero).remove::<Shoos>();
        }
    }
}

/// The member `entity` of the group `group`, its strike or shot playing where `striking`, sent
/// at the raiser's target `foe`, a creature or the hero (none), which the event `0x100` carries
/// (`0x46AE70`, `0x52FA63`): at a creature it joins whatever its side where the alarm reaches it
/// ([`minds::Mind::joins`]), never at itself (docs/decisions/ai.md, "No alarm sends a member, nor
/// a ridden horse its rider, at itself"); at the hero it comes if it hears the alarm, hostile
/// ([`minds::Mind::hears_alarm`]; docs/decisions/ai.md, "A group's alarm at the hero sends its
/// hostile members alone"), and any other, a follower among them, keeps its foe (#1638).
/// Sent, it enters its fight by `entry` ([`minds::Mind::enters`]). Whether it goes.
fn sent_by_alarm(
    mind: &mut Mind,
    entity: Entity,
    (group, foe, striking): (u32, Option<Entity>, bool),
    (entry, before): (Entry, bool),
) -> bool {
    let sent = match foe {
        Some(foe) if foe == entity => false,
        Some(_) => mind.joins(group, striking),
        None => mind.hears_alarm(group, striking),
    };
    if sent {
        mind.foe = foe;
        mind.enters(entry, before);
    }
    sent
}

/// The member `entity` of the group `group`, its strike or shot playing where `striking`, that
/// the group's alarm reaches from a raiser that fights no one and lives (`0x46AE70`, `sdk_WAKE`
/// from `0x46B336`): one dormant after its shot (`wait`) is roused, to take its target up at the
/// next tick as the hero's look does; one that has taken its target up again after its shot is
/// passed by; any other wakes where the alarm reaches it ([`minds::Mind::wakes`]), its sight
/// running where it sees the hero ([`Woken`], #3149). Whether it hears the alarm.
fn woken_by_alarm(
    commands: &mut Commands,
    entity: Entity,
    mind: &mut Mind,
    wait: Option<Mut<crate::npcs::ShotEnded>>,
    (group, striking): (u32, bool),
) -> bool {
    match wait {
        Some(wait) if !wait.dormant() => false,
        Some(mut wait) if mind.group == Some(group) => {
            wait.roused = true;
            true
        }
        _ => {
            let wakes = mind.wakes(group, striking);
            if wakes {
                commands.entity(entity).insert(Woken);
            }
            wakes
        }
    }
}

/// Raises the group's alarm of each creature in a group that a strike reaches, as the strike's
/// event comes (`0x5337CE`, `0x46AE70`), whatever the strike resolves to: the group's other
/// members that it reaches (`minds::Mind::joins`), a striker's among them, take its foe for
/// theirs where it fights a creature, come at the hero where it fights the hero, and else wake,
/// to decide at their next tick (#669); so the
/// start's bears by the boss 689, hostile guards without the flags' bit 0 that the hero's look
/// does not wake, wake as the boss strikes one of them and take their guards' behaviour. A
/// member in mid-shot that the alarm of a member that fights reaches takes it in its shots' chain
/// and aims its playing shot at that member's foe (docs/re/fight.md, "The shots' chain", #3313);
/// one dormant after its shot ([`crate::npcs::ShotEnded`]) is sent as an idle one is, or woken
/// as the hero's look wakes it (#4370). A member sent at a foe stands the ticks of the hit's
/// entry ([`hit_entry`], `minds::Mind::enters`, #4300).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their components"
)]
fn alarm(
    mut commands: Commands,
    mut hits: MessageReader<crate::fight::Hit>,
    mut creatures: Query<(Entity, &mut Mind)>,
    ridden: Query<&crate::riding::Ridden>,
    (mut shots, heroes, mut waits): (
        Query<&mut Strikes>,
        Query<(Entity, Option<&crate::fight::Holding>), With<Body>>,
        Query<&mut crate::npcs::ShotEnded>,
    ),
) {
    let the_hero = heroes.iter().next().map(|(hero, _)| hero);
    // The struck members, their groups, whom they fight (a creature, the hero, or no one) and
    // where in the tick the hit sends the alarm's members.
    let mut alarms: Vec<(Entity, u32, Option<Option<Entity>>, Entry)> = Vec::new();
    // Not followed (#5553): in a group the event 5's tail raises the alarm again in one case of
    // three after the turn, and a dead raiser sends the idle members at the local hero.
    for hit in hits.read() {
        if let Ok((_, mind)) = creatures.get(hit.target)
            && let Some(group) = mind.group
            && !alarms.iter().any(|&(struck, ..)| struck == hit.target)
        {
            let fights = mind.fighting().then(|| mind.foe());
            let gun = heroes
                .get(hit.attacker)
                .is_ok_and(|(_, holding)| holding.is_some_and(|holding| holding.0.gun));
            alarms.push((hit.target, group, fights, hit_entry(hit, gun)));
        }
    }
    for (struck, group, fights, entry) in alarms {
        let mut woken = 0;
        // The riders that their horses send the event `0x100` on to, and whom at.
        let mut forwarded: Vec<(Entity, Option<Entity>)> = Vec::new();
        for (entity, mut mind) in &mut creatures {
            if entity == struck {
                continue;
            }
            let striking = shots.contains(entity);
            if let (Some(foe), Ok(mut strikes)) = (fights, shots.get_mut(entity))
                && strikes.is_shot()
            {
                if let Some(target) = foe.or(the_hero).filter(|&target| target != entity)
                    && mind.called_mid_shot(group)
                {
                    debug!(
                        "ai: {entity} is called in mid-shot, its chain {}",
                        mind.chain()
                    );
                    strikes.retarget(target);
                }
                continue;
            }
            // A ridden horse in the world sends the event `0x100` on to its rider, a creature
            // that is no horse (`0x52FA63`), which takes it as any creature does; but to the
            // player's hero (docs/decisions/ai.md, "A ridden horse's alarm passes the player's
            // hero by"), the raiser and the alarm's foe (docs/decisions/ai.md, "No alarm sends a
            // member, nor a ridden horse its rider, at itself").
            if let (Some(foe), Ok(ridden)) = (fights, ridden.get(entity))
                && mind.group == Some(group)
                && mind.idle()
            {
                let hero = Some(ridden.rider) == the_hero;
                if !hero && ridden.rider != struck && foe != Some(ridden.rider) {
                    forwarded.push((ridden.rider, foe));
                }
                continue;
            }
            // One that its timer or the hero's look woke after its shot has taken its target up
            // again, in the AI's state 8, which the alarm passes by (`0x46B17F`).
            let wait = waits.get_mut(entity).ok();
            if wait.as_ref().is_some_and(|wait| !wait.dormant()) {
                continue;
            }
            let heard = match (fights, wait) {
                (Some(foe), wait) => {
                    let sent =
                        sent_by_alarm(&mut mind, entity, (group, foe, striking), (entry, false));
                    if sent && wait.is_some() {
                        commands.entity(entity).remove::<crate::npcs::ShotEnded>();
                    }
                    sent
                }
                (None, wait) => {
                    woken_by_alarm(&mut commands, entity, &mut mind, wait, (group, striking))
                }
            };
            woken += usize::from(heard);
        }
        for (rider, foe) in forwarded {
            if let Ok((_, mut mind)) = creatures.get_mut(rider) {
                let goes = match foe {
                    Some(foe) => mind.send_at(foe),
                    None => mind.send_at_hero(),
                };
                if goes {
                    mind.enters(entry, false);
                    debug!(
                        "ai: {rider}'s horse sends it its group {group}'s alarm against {foe:?}"
                    );
                }
                woken += usize::from(goes);
            }
        }
        if woken > 0 {
            debug!("ai: {struck} is struck and raises its group {group}'s alarm, {woken} answer");
        }
    }
}

/// The nearest creature to `here` of the 3 × 3 sectors about it, of `others`, that the creature
/// `entity` of `mind` is hostile to (`0x4EEE40`, a guard's foe), straight from it.
fn nearest_foe(entity: Entity, here: Vec3, mind: &Mind, others: &[Other]) -> Option<Other> {
    let (x, y) = sector_of(here);
    others
        .iter()
        .filter(|other| {
            let (ox, oy) = sector_of(other.at);
            other.entity != entity
                && (ox - x).abs() <= 1.0
                && (oy - y).abs() <= 1.0
                && other.hated_by(mind)
        })
        .min_by(|a, b| {
            let (da, db) = ((a.at - here).xz().length(), (b.at - here).xz().length());
            da.total_cmp(&db)
        })
        .copied()
}

/// The creatures' thoughts, behaviours and fights at a tick of the world, after which the
/// followers keep by their masters (`followers`).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Thinks;

/// The creatures' life and their way of fighting.
pub struct AiPlugin;

/// Turns each creature of a dialogue that stands to the hero at each tick, wherever the hero is
/// (the standing action `0x544890` at `0x5464C4`–`0x546565`, #2543): one of a dialogue below
/// 100,000 (`Talk`; the stables' and the trader's stamps are none), no horse (`0x4266F0`, the
/// class 4), in the world, turned at once along the line to the hero (`0x44DD90`). One that
/// walks, strikes, plays a talk of its own or dies stands no more.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their filters"
)]
fn face(
    heroes: Query<&Transform, With<Body>>,
    mut talkers: Query<
        (&mut Transform, &Mind),
        (
            With<crate::npcs::Talk>,
            Without<Body>,
            Without<Walk>,
            Without<Strikes>,
            Without<Talks>,
            Without<crate::npcs::Dies>,
            Without<crate::sectors::OffTimer>,
        ),
    >,
) {
    let Ok(hero) = heroes.single() else {
        return;
    };
    for (mut transform, mind) in &mut talkers {
        if mind.class == opensacred_rules::horses::CLASS {
            continue;
        }
        let to = hero.translation - transform.translation;
        if to.xz().length_squared() > f32::EPSILON {
            transform.rotation = crate::hero::facing(to);
        }
    }
}

/// A creature that a wake other than the hero's look woke this frame (`sdk_WAKE`'s other callers;
/// docs/re/ai.md, "Dormant and awake", #3149): `CreateNPC`'s of the flags' bit 0 as it is made,
/// `SetNPCState`'s writing that bit, the group's alarm at an idle member, the hiring and the
/// undead's rising; its sight runs where it sees the hero ([`sight`]), and the mark goes.
#[derive(
    Component, Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize,
)]
pub struct Woken;

impl bevy::ecs::entity::MapEntities for Woken {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, _: &mut E) {}
}

impl crate::doings::Saves for Woken {
    type Saved = Woken;

    fn saved(&self, _: &crate::doings::Moment) -> Option<Self> {
        Some(*self)
    }

    fn again(saved: Self, _: &crate::doings::Moment) -> Option<Self> {
        Some(saved)
    }
}

impl bevy::ecs::entity::MapEntities for Shoos {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, _: &mut E) {}
}

impl crate::doings::Saves for Shoos {
    type Saved = Shoos;

    fn saved(&self, _: &crate::doings::Moment) -> Option<Self> {
        Some(*self)
    }

    fn again(saved: Self, _: &crate::doings::Moment) -> Option<Self> {
        Some(saved)
    }
}

/// Runs each creature's sight function as it first sees the hero (`sdk_WAKE` `0x59F580`, #2475;
/// docs/re/ai.md, "Dormant and awake"): at each of the hero's looks, a creature of a sight
/// pending (`minds::SIGHT`) that the look wakes (`minds::look_wakes`), and at each of the other
/// wakes a creature [`Woken`] that fights no one (#3149), that sees the hero within 600 along x
/// and 400 along y and within 1 rad of its heading on the screen (`minds::sees`), by a straight
/// way (`0x4FCC80`), runs its first `See:` function, and its bit clears, its kept placement's
/// with it (`0x59F78F`), whether it had one or not. Quest 11 of the Underworld is entered so, as
/// its guards see the hero come through the gate.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their components"
)]
fn sight(
    mut commands: Commands,
    nearest: Res<Nearest>,
    heroes: Query<&Transform, With<Body>>,
    mut creatures: Query<
        (
            Entity,
            &Transform,
            &mut Mind,
            &InTheWay,
            (Option<&crate::npcs::OnDeath>, Option<&crate::npcs::Placed>),
            Has<Woken>,
        ),
        (
            Without<crate::npcs::Dies>,
            Without<crate::sectors::OffTimer>,
        ),
    >,
    (heights, dungeons): (Res<Heights>, Option<Res<crate::daynight::Dungeons>>),
    mut npcs: ResMut<Npcs>,
) {
    let Ok(hero) = heroes.single() else {
        return;
    };
    let at = spot(hero.translation);
    // No look comes while the hero is held, and the first at its hold's end finds it held.
    let (moves, held, idle) = (nearest.hero_moves, nearest.looked_held, nearest.hero_idle);
    for (entity, transform, mut mind, way, (on_death, placed), woken) in &mut creatures {
        if woken {
            commands.entity(entity).remove::<Woken>();
        }
        if mind.flags & minds::SIGHT == 0 {
            continue;
        }
        let here = spot(transform.translation);
        let (hostile, fighting) = (mind.hostile(), mind.fighting());
        // The look's wake, or another's of one that fights no one (`0x59F580`).
        let looks = nearest.looked
            && minds::look_wakes(
                hostile,
                (mind.flags, fighting),
                (here - at).length(),
                (moves, held, idle),
            );
        if !looks && !(woken && !fighting) {
            continue;
        }
        let heading = transform.rotation * Vec3::X;
        let dungeon = dungeons.as_deref().is_some_and(|dungeons| {
            dungeons.holds(transform.translation.x, transform.translation.z)
        });
        if !minds::sees(here, Spot::new(heading.x, heading.z), at)
            // A line of sight, over the water and the fences (`0x59F6B2`, #3358), on its floor of
            // the building at each cell (#3852).
            || !paths::straight(transform.translation.xz(), hero.translation.xz(), |cell| {
                let floor = heights.floor_number(way.level);
                line_passes(&heights, floor, cell, |cell, at| {
                    heights.flown_onto(cell, at, dungeon)
                })
            })
        {
            continue;
        }
        mind.flags &= !minds::SIGHT;
        if let Some(index) = placed.and_then(crate::npcs::Placed::kept) {
            npcs.sighted(index);
        }
        let Some(function) = on_death
            .and_then(|on_death| on_death.0.sight())
            .map(str::to_owned)
        else {
            continue;
        };
        info!(
            "ai: {entity}, a {}, sees the hero and runs {function}",
            mind.creature
        );
        commands.queue(move |world: &mut World| {
            if let Err(e) = crate::scripts::run_function(world, &function) {
                warn!("ai: {e}");
            }
        });
    }
}

/// The knock-back of a creature that a dash reached, waiting in its frame for the dash's strike's
/// reaction ([`crate::hit_clips`]): the strike's event 5 is handled before the knock's event 3
/// (`0x4E15BA`, `0x4E15BF`; docs/re/fight.md, "The struck creature's hit clip").
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct DashKnock(pub(crate) crate::making::Knocked);

/// Knocks back each creature that a dash reached, once its strike's reaction has played: the event
/// 3 of the strength 60 holds it and plays no clip (`0x4E15BF`–`0x4E165B`).
pub(crate) fn dash_knocks(mut commands: Commands, dashed: Query<(Entity, &DashKnock)>) {
    for (entity, knock) in &dashed {
        commands
            .entity(entity)
            .remove::<DashKnock>()
            .queue(crate::making::stop)
            .insert(knock.0);
    }
}

/// Gives each creature's mind whether it bears a name of its own
/// (`opensacred_rules::minds::Mind::named`, its key `+0x3C`): a `CreateNPC`'s name of the prefix
/// `res:`, or a fill's rule's or a `SetGroupState`'s key ([`crate::npcs::Called`]).
fn names(
    mut creatures: Query<(
        &mut Mind,
        Option<&crate::npcs::ScriptName>,
        Has<crate::npcs::Called>,
    )>,
) {
    for (mut mind, script, called) in &mut creatures {
        let named = called || script.is_some_and(|name| name.0.starts_with("res:"));
        if mind.named != named {
            mind.named = named;
        }
    }
}

/// The struck creatures' answers to the tick's hits, in the order of the original's handler of a
/// strike's event: the group's alarm first (`0x5337CE`), which reads the struck one as it stood
/// before the hit ([`alarm`]), then the tail's turn on the attacker
/// ([`turn_on_attackers`], `0x535A72`–`0x535C45`), a swooping flyer's fall that the turn makes
/// ([`swoop_falls`], `0x535C89`–`0x535D89`) and the run off ([`run_off`]).
fn struck_answers() -> bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem> {
    (alarm, turn_on_attackers, swoop_falls, run_off).chain()
}

impl Plugin for AiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Minds>()
            .init_resource::<Daemon>()
            .init_resource::<FightRules>()
            .add_systems(
                Update,
                (
                    open, names, sight, think, aside, gaits, behave, pursue, face,
                )
                    .chain()
                    .in_set(Thinks)
                    .after(crate::crowd::gather)
                    .after(crate::crowd::look)
                    .in_set(Step::Crowd)
                    .run_if(crate::frame::ticked),
            )
            .add_systems(Update, struck_answers().in_set(Step::Crowd).before(think))
            .add_message::<SwoopPassed>()
            .add_message::<Push>()
            .add_systems(Update, take_pushes.in_set(Step::Crowd).after(pursue))
            .add_systems(
                Update,
                pass_terror
                    .after(pursue)
                    .in_set(Step::Crowd)
                    .run_if(crate::frame::ticked),
            )
            .add_systems(Update, face_shooed.in_set(Step::Crowd).after(behave))
            .add_systems(Update, dash_knocks.after(crate::hit_clips::ask));
    }
}

mod houses;
mod partners;
mod struck;
#[cfg(test)]
mod tests;
