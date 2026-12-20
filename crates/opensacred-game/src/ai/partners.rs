//! The townsfolk's partners as their followers find them ([`Partner`]), the gait the creatures
//! keep standing ([`Ran`], [`gaits`]), a follower's walk re-aimed at its partner ([`reaim`]), its
//! step-off's reach ([`reaches`]) and its meeting with its partner ([`meets`]), following
//! docs/re/ai.md, "Partners".

use super::*;

/// A creature whose last walk ran: the gait `+0x1F8` that a creature standing keeps and that its
/// follower's step-off copies (docs/re/ai.md, "Partners", "The gait").
#[derive(
    Component, Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize,
)]
pub struct Ran;

impl bevy::ecs::entity::MapEntities for Ran {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, _: &mut E) {}
}

impl crate::doings::Saves for Ran {
    type Saved = Ran;

    fn saved(&self, _: &crate::doings::Moment) -> Option<Self> {
        Some(*self)
    }

    fn again(saved: Self, _: &crate::doings::Moment) -> Option<Self> {
        Some(saved)
    }
}

/// Each creature's [`Ran`] kept by the walk it goes, as each order of a walk writes its gait and
/// a walk's end clears nothing (docs/re/ai.md, "Partners", "The gait").
pub(super) fn gaits(mut commands: Commands, walkers: Query<(Entity, &Walk, Has<Ran>), With<Mind>>) {
    for (entity, walk, ran) in &walkers {
        if walk.runs() && !ran {
            commands.entity(entity).insert(Ran);
        } else if !walk.runs() && ran {
            commands.entity(entity).remove::<Ran>();
        }
    }
}

/// A partner as its follower finds it at a tick: the hero ([`Partner::hero`]) or a creature
/// ([`Partner::creature`]).
#[derive(Clone, Copy, Debug)]
pub(super) struct Partner {
    /// Its place.
    pub(super) at: Vec3,
    /// Whether it is the hero, a player.
    pub(super) player: bool,
    /// Whether it walks.
    pub(super) walks: bool,
    /// Whether its gait is a run: its walk's, else its last walk's ([`Ran`]).
    pub(super) runs: bool,
    /// Whether it fights, which puts its follower in danger (`minds::in_danger`).
    pub(super) fights: bool,
    /// Whether it plays a clip once, a talk, a fidget or a script's clip, its action's sub-state
    /// at 100 or more, which a meeting finds not idle (`0x4FC57A`).
    pub(super) once: bool,
    /// Whether it trades ([`minds::Mind::trader`]), which ends a meeting (`0x4FC5AC`).
    pub(super) trades: bool,
    /// Whether it is deaf ([`minds::Mind::deaf`]), so that a meeting neither turns nor stops it
    /// (`0x4FC5CB`).
    pub(super) deaf: bool,
    /// Whether it takes its behaviour, the AI's state 2, out of which a meeting's stop takes it
    /// (`0x54E6D0`).
    pub(super) active: bool,
}

impl Partner {
    /// The hero at `at`, its gait a run where `runs`, fighting where `fights`.
    pub(super) fn hero(at: Vec3, runs: bool, fights: bool) -> Self {
        Self {
            at,
            player: true,
            walks: false,
            runs,
            fights,
            once: false,
            trades: false,
            deaf: false,
            active: false,
        }
    }

    /// A creature at `at` of the mind `mind` and the walk `walk`, whose last walk ran where `ran`
    /// and which plays a clip once where `once`.
    pub(super) fn creature(
        at: Vec3,
        mind: &Mind,
        walk: Option<&Walk>,
        (ran, once): (bool, bool),
    ) -> Self {
        Self {
            at,
            player: false,
            walks: walk.is_some(),
            runs: walk.map_or(ran, Walk::runs),
            fights: mind.fighting(),
            once,
            trades: mind.trader,
            deaf: mind.thinks.deaf(),
            active: mind.active,
        }
    }

    /// Whether its follower runs after it: at its gait where it walks or is the hero, else at a
    /// walk, as the moving action's start takes the gait for a walk of the mode 0
    /// (`0x4F51C6`–`0x4F524D`).
    pub(super) fn run_after(&self) -> bool {
        self.runs && (self.walks || self.player)
    }
}

/// Each walking townsperson that follows its partner re-aimed at the partner's place at each of
/// the world's ticks, to stop within [`minds::FOLLOWER_STOPS`] of it, where the rules re-aim it
/// ([`minds::partner_reaimed`], `0x4F4C57`–`0x4F4F60`): one that neither steps off
/// ([`Walk::steps_off`]), fights (the AI's states 4 and 8), comes on nor rides, its partner
/// found; so that it stops by where its partner then stands, for its next run's meeting
/// (docs/re/ai.md, "Partners", "The walk"). The hero's followers keep by their master
/// (`followers`), and one whose script's queue runs walks by its queue.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their filters"
)]
pub(super) fn reaim(
    nearest: Res<Nearest>,
    hero: Query<(Entity, &Transform), With<Body>>,
    partners: Query<
        &Transform,
        (
            With<Mind>,
            Without<Body>,
            Without<crate::npcs::Dies>,
            Without<crate::sectors::OffTimer>,
        ),
    >,
    mut walkers: Query<
        (&Transform, &Mind, &mut Walk),
        (
            Without<Body>,
            Without<crate::followers::Follower>,
            Without<crate::npcs::ScriptQueue>,
            Without<crate::riding::Seat>,
        ),
    >,
) {
    let hero = hero.iter().next();
    let nearest_hostile = (!nearest.hostiles.is_empty()).then_some(nearest.distance);
    for (transform, mind, mut walk) in &mut walkers {
        let Some(partner) = mind.partner else {
            continue;
        };
        if walk.steps_off() || walk.comes_on() || mind.fighting() {
            continue;
        }
        let found = match hero {
            Some((the_hero, at)) if the_hero == partner => Some((at.translation, true)),
            _ => partners.get(partner).ok().map(|at| (at.translation, false)),
        };
        let Some((at, player)) = found else {
            continue;
        };
        if minds::partner_reaimed(
            spot(transform.translation),
            spot(at),
            player,
            nearest_hostile,
        ) {
            // Not followed (#5661): it takes its partner's floor too (`0x4F4F09`).
            walk.aim(at, minds::FOLLOWER_STOPS);
        }
    }
}

/// Whether a follower at `here` on `level` reaches its step-off's point `to`
/// (`0x4EF5CC`–`0x4EF613`): a straight way asked with its own id and the flag 0, a walk's line
/// of cells that no creature stops, the point's own cell passing closed (`0x4FCC80`).
pub(super) fn reaches(here: Vec3, level: Level, to: Spot, heights: &Heights) -> bool {
    let floor = heights.floor_number(level);
    paths::straight(here.xz(), Vec2::new(to.x, to.y), |cell| {
        line_passes(heights, floor, cell, |cell, at| {
            heights.walkable_on(cell, at)
        })
    })
}

/// How a follower talks at its meeting ([`meets`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Talk {
    /// It does not talk.
    Silent,
    /// It plays its talk once ([`Talks`]).
    Talks,
    /// It plays its attack's clip once in place of its talk (#2251).
    Slaps,
}

/// What a meeting does to others than the follower: the creatures turned and to where, the
/// doings written, and the partners stopped.
pub(super) type Meeting<'a> = (
    &'a mut Vec<(Entity, Vec3)>,
    &'a mut Vec<(Entity, u16)>,
    &'a mut Vec<Entity>,
);

/// The meeting of the follower `entity` at `here` with its partner `id` as found (`0x4FC490`;
/// docs/re/ai.md, "Partners", "The meeting"): it forgets its partner, and an adult, in one case
/// of two, turns to it; a partner that plays a clip once or trades ends the meeting there; one
/// not deaf is turned back to it, and stopped where it walks or takes its behaviour; then the
/// follower takes its doing and its partner listens, and it talks, or a woman slaps where she may
/// (`slaps`; [`minds::Mind::slaps`]).
pub(super) fn meets(
    (entity, here): (Entity, Vec3),
    (id, partner): (Entity, &Partner),
    (mind, slaps): (&mut Mind, bool),
    rng: &mut Rng,
    (turns, doings, stops): Meeting,
) -> Talk {
    mind.last = Some(id);
    mind.partner = None;
    mind.activity = activity::NONE;
    if !mind.talks_at_meeting(rng) {
        return Talk::Silent;
    }
    turns.push((entity, partner.at));
    // Not followed (#5658): a creature of a dialogue of its own meets only a partner whose talk
    // bears an icon above 50 (`0x499E90`, `0x4FC588`–`0x4FC5A6`).
    // Not followed (#5663): the trade is `+0x200 & 0x7000` alone, and a partner of the bits `0x80`
    // or `0x400` or riding is neither turned nor stopped (`0x4FC5AC`–`0x4FC613`).
    if partner.once || partner.trades {
        return Talk::Silent;
    }
    if !partner.deaf {
        turns.push((id, here));
        // Not followed (#5659): one that fights is stopped too, out of its fight.
        if partner.walks || partner.active {
            stops.push(id);
        }
    }
    mind.activity = mind.talks_of(rng);
    doings.push((id, activity::LISTENS));
    let distance = (partner.at - here).xz().length();
    if slaps && mind.slaps(distance, rng) {
        mind.activity = activity::SLAPS;
        doings.push((id, activity::SLAPPED));
        Talk::Slaps
    } else {
        Talk::Talks
    }
}
