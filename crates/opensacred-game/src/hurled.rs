//! The Gladiator's hurled weapon (1013, #755; docs/re/arts.md, "The Gladiator's"). As below 0.6 of
//! the art's clip is left (`making`), the item in his left hand, whatever it is, else the one in
//! his right, leaves it (`0x556A30`): the item itself goes out of the selected weapon set's half,
//! his hand then empty and his arms made anew without it (`sets`, #4029), and flies on an arc from
//! him to 200 beyond his target along the line to it (`0x501D39`), 80 high, for the ground distance
//! to the target over 1,000 seconds (`0x44DFE0`'s arc branch). It strikes the first creature that
//! it touches by the sum of their sizes, alive and not the hero (`0x600340`), once, with its own
//! damages and its bonus slots' by his attributes (#3372), those against the struck one's class
//! among them (#3383), times `1 + c(s₂)/100 + (e0 + a0)/BalanceGeschick`, each rolled between its
//! least and most, in the place of his attack record's, so without the survival's raise (#3382),
//! and the art's factor (`0x56B130` at `0x56BCE2`); its hit takes the arts' roll while his action
//! is still the art's, its clip playing and no walk or attack ordered since, and lands without one
//! after (`0x56BC81`, #3381), and bursts the Dark Elf's hit sparks there (the object 864,
//! `0x44E570`, `hit_sparks`, #3129); then it falls there, or at its end, the item lying on the
//! ground as any other, which the hero picks up as he does any (`pickup`): into his hand where both
//! are empty.

use bevy::prelude::*;
use opensacred_rules::arts;
use opensacred_rules::drops::Dropped;

use crate::arts::HeroArts;
use crate::drops::{Lying, Tables};
use crate::fight::{self, Combat, Health};
use crate::frame::{Playing, Step, Unpaused};
use crate::game::AppState;
use crate::hero::Body;
use crate::npcs::{Dies, Npcs, Retexture};
use crate::sets::WeaponSets;
use crate::spawning::Rng;
use crate::terrain::{Heights, Level};
use crate::{iso, models};

/// The hero's throw of its weapon, as the art's clip reaches it (`making`): where its target
/// stood, the art's level in play and its factor, and the seconds its clip still plays, through
/// which the hero's action stays the art's (`0x4FF0B0`; docs/re/arts.md, "The Gladiator's").
#[derive(Component, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hurls {
    pub at: Vec3,
    pub level: u32,
    pub factor: f32,
    pub clip_left: f32,
}

impl bevy::ecs::entity::MapEntities for Hurls {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, _: &mut E) {}
}

/// The hero's hurling, which a save keeps (#3765).
impl crate::doings::Saves for Hurls {
    type Saved = Hurls;

    fn saved(&self, _: &crate::doings::Moment) -> Option<Self> {
        Some(*self)
    }

    fn again(saved: Self, _: &crate::doings::Moment) -> Option<Self> {
        Some(saved)
    }
}

/// A weapon in flight: the item, its arc's ends on the ground, its height, its time and the time
/// flown, the level it flies on, its thrower, the art's level and factor, the seconds the art's
/// clip played on after the throw, and its size.
#[derive(Component, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "HurledFlying")]
pub struct Flying {
    item: Dropped,
    from: Vec2,
    to: Vec2,
    height: f32,
    time: f32,
    flown: f32,
    level: Level,
    #[serde(with = "crate::names::required")]
    thrower: Entity,
    art: (u32, f32),
    clip_left: f32,
    size: f32,
}

impl bevy::ecs::entity::MapEntities for Flying {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.thrower = mapper.get_mapped(self.thrower);
    }
}

/// A hurled weapon in flight as a save keeps it (#3769): its item and flight, its thrower by his
/// name, and where it is; a load makes it again there, flying on.
#[derive(
    Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, bevy::ecs::entity::MapEntities,
)]
pub struct SavedHurled {
    #[entities]
    flying: Flying,
    at: Vec3,
}

/// The hurled weapons in flight in `world` as a save keeps them (#3769).
pub(crate) fn saved(world: &mut World) -> Vec<SavedHurled> {
    let mut flying = world.query::<(&Flying, &Transform)>();
    flying
        .iter(world)
        .map(|(flying, at)| SavedHurled {
            flying: flying.clone(),
            at: at.translation,
        })
        .collect()
}

/// Sends a loaded save's hurled weapons on their flights again (#3769), each in its item's look.
pub(crate) fn again(world: &mut World, hurled: Vec<SavedHurled>) {
    let assets = world.resource::<AssetServer>().clone();
    for saved in hurled {
        let item = saved.flying.item.item;
        let look = world
            .get_resource::<Npcs>()
            .and_then(|npcs| look(npcs, item));
        let layered = world.get_resource::<Heights>().map(|heights| {
            crate::buildings::Layered::at(heights, saved.at.x, saved.at.z, saved.flying.level)
        });
        let visibility = layered.map_or(Visibility::Inherited, |layered| {
            world
                .get_resource::<crate::buildings::Buildings>()
                .map_or(Visibility::Inherited, |buildings| {
                    layered.visibility(buildings)
                })
        });
        let entity = world
            .spawn((
                Transform::from_translation(saved.at).with_scale(Vec3::splat(iso::MODEL_SCALE)),
                visibility,
                saved.flying,
                DespawnOnExit(AppState::InGame),
            ))
            .id();
        if let Some(layered) = layered {
            world.entity_mut(entity).insert(layered);
        }
        dress(&mut world.commands(), entity, &assets, item, look);
    }
    world.flush();
}

/// The model and the texture of the item of the type `item` in a hand, if it has a model.
fn look(npcs: &Npcs, item: u32) -> Option<(String, Option<String>)> {
    npcs.held_model(item)
        .map(|(model, texture, _)| (model.to_owned(), texture.map(str::to_owned)))
}

/// Gives the hurled weapon `entity` its item's look `look`, its model drawn among the sprites.
fn dress(
    commands: &mut Commands,
    entity: Entity,
    assets: &AssetServer,
    item: u32,
    look: Option<(String, Option<String>)>,
) {
    let Some((model, texture)) = look else {
        return;
    };
    let mut entity = commands.entity(entity);
    entity.insert((
        models::scene(assets, &model),
        crate::model_effects::ItemType(item),
        models::Ordered::default(),
    ));
    if let Some(texture) = texture {
        entity.insert(Retexture::load(assets, &texture));
    }
}

/// Whether the hurled weapon's thrower is still in the art's action at its hit, by which the hit
/// takes the arts' roll (`0x56BC81`, #3381): `making::Playing` is still present (including during
/// a queued `Attack` waiting for `lets_go` and during the 2-tick post-stance window until the art
/// ends, and cleared as soon as a walk, engaged attack, or knock cancels the art) and the thrower
/// is `alive`.
fn in_the_art(playing: bool, alive: bool) -> bool {
    playing && alive
}

/// The art of the hurled weapon, whose hit sparks its strike bursts.
const HURLED: u16 = 1013;

/// The dice of the hurled weapons' damages.
#[derive(Resource)]
struct Dice(Rng);

/// The creature that a hurled item strikes, against which its slots of a class of opponents count
/// (`fight::HurledAt`, #3383): its side, whether it holds a ranged weapon or is of the type's
/// mark 8, and whether it rides a horse or is one ridden; the thrower of the hero's type
/// `thrower`.
fn struck_at(
    thrower: u32,
    mind: Option<&crate::ai::Mind>,
    arms: Option<&crate::npcs::Arms>,
    ridden: bool,
) -> opensacred_rules::fight::HurledAt {
    opensacred_rules::fight::HurledAt {
        thrower,
        side: mind.map_or(0, |mind| mind.side),
        ranged: arms.is_some_and(crate::npcs::Arms::ranged)
            || mind.is_some_and(|mind| mind.mark() & 0xFFF == MAGICIANS),
        mounted: ridden || mind.is_some_and(|mind| mind.rides),
    }
}

/// Whether the hurled item of the values `item` marks the creature it strikes, `struck`, before
/// its hit (`+0x2B7` bit `0x80`; `0x56ACD0` at `0x56AE38`, #3385; docs/re/fight.md, "The undead
/// that rise again"): one of the undead's side whose slot against them admits the thrower's type
/// (`opensacred_rules::fight::marks_undead`).
fn marks_undead(struck: opensacred_rules::fight::HurledAt, item: &fight::ItemValues) -> bool {
    struck.side == opensacred_rules::undead::CLASS
        && opensacred_rules::fight::marks_undead(std::slice::from_ref(item), struck.thrower)
}

/// The mark of the type's magicians (`+0x25F`'s low 12 bits), whom the slots against the ranged
/// count against with those that hold a ranged weapon (`0x80`, docs/re/arts.md, "The art lines
/// by id").
const MAGICIANS: u16 = 8;

/// World units of a height of `height` units of the models' height, as a drop's (`drops`).
fn up(height: f32) -> f32 {
    iso::height(height * iso::PIXELS_PER_MODEL_HEIGHT)
}

/// The item category of weapons (`items.pak +0x2E`), taken when tables are absent.
const WEAPON_CATEGORY: u8 = 5;

/// The right hand's socket bones that a hurled item leaves from by its category (`0x501EA5`,
/// `0x401AE0`; docs/re/arts.md, "The Gladiator's"): the right hand for categories 5 and 7, the
/// right forearm for a shield (13).
fn throw_bone(category: u8) -> &'static [&'static str] {
    match category {
        5 | 7 => &["Bip01 R Hand"],
        13 => &["Bip01 R Forearm"],
        _ => &[],
    }
}

/// The hero's item leaves its hand as its throw comes: out of the selected weapon set's half, its
/// arms made anew without it (`sets`), and the item in flight from its right-hand socket at its
/// bone's height toward the end of the arc (`0x501D39`, `0x501EA5`).
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes its resources and queries as arguments"
)]
fn throw(
    mut commands: Commands,
    mut sets: Option<ResMut<WeaponSets>>,
    (npcs, tables): (Option<Res<Npcs>>, Option<Res<Tables>>),
    data: Option<Res<crate::game::Data>>,
    (heights, buildings): (
        Option<Res<Heights>>,
        Option<Res<crate::buildings::Buildings>>,
    ),
    mut emptied: MessageWriter<crate::sets::Hurled>,
    assets: Option<Res<AssetServer>>,
    heroes: Query<(Entity, &Transform, &Body, &Hurls)>,
    mut streaks: Query<&mut crate::weapon_streaks::Streak>,
    (children, bones, worn): (
        Query<&Children>,
        Query<(&Name, &GlobalTransform)>,
        crate::making::Worn,
    ),
) {
    for (hero, transform, body, hurls) in &heroes {
        commands.entity(hero).remove::<Hurls>();
        let Some(item) = sets.as_deref_mut().and_then(WeaponSets::hurl) else {
            continue;
        };
        emptied.write(crate::sets::Hurled);
        let category = tables
            .as_deref()
            .map_or(WEAPON_CATEGORY, |tables| tables.category(item.item));
        let start = crate::making::bone(hero, throw_bone(category), &children, (&bones, &worn))
            .unwrap_or(transform.translation);
        let from = start.xz();
        let (to, d) = arts::throw_end(from.into(), hurls.at.xz().into(), true);
        info!(
            "hurled: the hero hurls {} toward {:.0},{:.0}",
            item.item, to[0], to[1]
        );
        let item_id = item.item;
        let look = npcs.as_deref().and_then(|npcs| look(npcs, item_id));
        let level = body.level();
        let layered = heights
            .as_deref()
            .map(|heights| crate::buildings::Layered::at(heights, start.x, start.z, level));
        let visibility = layered.map_or(Visibility::Inherited, |layered| {
            buildings
                .as_deref()
                .map_or(Visibility::Inherited, |b| layered.visibility(b))
        });
        let mut spawned = commands.spawn((
            Transform::from_translation(start).with_scale(Vec3::splat(iso::MODEL_SCALE)),
            visibility,
            Flying {
                item,
                from,
                to: to.into(),
                height: arts::throw_height(true),
                time: arts::throw_time(d),
                flown: 0.0,
                level,
                thrower: hero,
                art: (hurls.level, hurls.factor),
                clip_left: hurls.clip_left,
                // `0x428CE0`: the hurled item's own `items.pak +0x14` size (`tables.item_size`),
                // falling back to size 0 (`50`) when `items.ron` lacks it.
                size: data
                    .as_deref()
                    .and_then(|data| data.0.tables.item_size(item_id))
                    .unwrap_or_else(|| crate::arrows::size(0)),
            },
            DespawnOnExit(AppState::InGame),
        ));
        if let Some(layered) = layered {
            spawned.insert(layered);
        }
        let entity = spawned.id();
        for mut streak in &mut streaks {
            streak.retarget(hero, HURLED, entity);
        }
        if let Some(assets) = assets.as_deref() {
            dress(&mut commands, entity, assets, item_id, look);
        }
    }
}

/// Flies each hurled weapon on its arc a frame on: it strikes the first creature it touches, and
/// falls there or at its arc's end, an item lying on the ground.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments"
)]
fn fly(
    mut commands: Commands,
    time: Res<Time>,
    (heights, buildings): (Res<Heights>, Option<Res<crate::buildings::Buildings>>),
    rules: Res<fight::Rules>,
    (arts, experience): (Option<Res<HeroArts>>, Option<Res<fight::Experience>>),
    tables: Option<Res<Tables>>,
    mut dice: ResMut<Dice>,
    (mut hits, mut sparks): (
        MessageWriter<fight::Hit>,
        MessageWriter<crate::hit_sparks::Spark>,
    ),
    mut flying: Query<(Entity, &mut Transform, &mut Flying)>,
    throwers: Query<(
        &Combat,
        Option<&crate::fight::Base>,
        Option<&Health>,
        Has<crate::making::Playing>,
    )>,
    creatures: Query<
        (
            Entity,
            &GlobalTransform,
            &Health,
            Option<&crate::arrows::Size>,
            (
                Option<&crate::ai::Mind>,
                Option<&crate::npcs::Arms>,
                Has<crate::riding::Ridden>,
                Option<&crate::crowd::InTheWay>,
            ),
        ),
        (
            Without<Dies>,
            Without<Body>,
            Without<Flying>,
            Without<crate::backbreaker::TakenUp>,
            Without<crate::carried::Carried>,
            Without<crate::sectors::Unlinked>,
        ),
    >,
) {
    for (entity, mut transform, mut flight) in &mut flying {
        flight.flown += time.delta_secs();
        let share = flight.flown / flight.time.max(f32::EPSILON);
        let (at, rise) =
            arts::throw_point(flight.from.into(), flight.to.into(), share, flight.height);
        let at = Vec2::from(at);
        let ground = heights
            .standing(at.x, at.y, flight.level)
            .unwrap_or(transform.translation.y);
        transform.translation = Vec3::new(at.x, ground + up(rise), at.y);
        // Walks the arc from the start at six samples (`t/15` to about `1.07·t`, `0x44DFE0`'s
        // arc branch, `arts::flight_samples`), striking the first living creature any sample
        // touches by the sum of their sizes (`0x600340`), in the world's order
        // (docs/decisions/arts.md, "Hurled blade strikes the nearest creature it touches").
        let thrower_type = arts.as_deref().map_or(0, |arts| arts.kind);
        let sampled = share.min(1.0);
        let samples: Vec<f32> = if sampled > 0.0 {
            arts::flight_samples(sampled).collect()
        } else {
            vec![0.0]
        };
        let struck = samples.into_iter().find_map(|part| {
            let (point, _) =
                arts::throw_point(flight.from.into(), flight.to.into(), part, flight.height);
            let point = Vec2::from(point);
            creatures
                .iter()
                .filter(|(_, _, health, _, (_, _, _, way))| {
                    health.current > 0 && way.and_then(|way| way.level) == flight.level
                })
                .find(|(_, place, _, size, _)| {
                    let size = size.map_or(crate::arrows::size(0), |size| size.0);
                    arts::blade_touches(
                        (place.translation().xz() - point).length(),
                        size,
                        flight.size,
                    )
                })
                .map(|(target, _, _, _, (mind, arms, ridden, _))| {
                    let hostile = mind.is_some_and(|mind| mind.hostile());
                    (
                        target,
                        struck_at(thrower_type, mind, arms, ridden),
                        hostile,
                        point,
                    )
                })
        });
        if let (Some((target, struck_at, hostile, _)), Some(tables)) = (struck, tables.as_deref()) {
            let item = tables.values(&flight.item);
            // Its own record (`0x5BEB30(-1)`), carrying flat scaled socketed damages (`0x5BFB60`)
            // and its own bonus slots (never socketed items' bonus records, `0x56ACD0`), by the
            // thrower's attributes (#3372), those against the struck one's class among them
            // (#3383), times `1 + c(s₂)/100 + (a0 + e0)/BalanceGeschick`, `e0` the points spent on
            // `a0`, which `a0` holds already (`0x56ACD0`, the stats' byte `+0x1C`, #3135), each
            // rolled at the hundredth between its least and most.
            let thrower = throwers.get(flight.thrower).ok();
            let attributes = thrower.map_or([0.0; 6], |(combat, ..)| combat.attributes);
            let strength = thrower.map_or(0.0, |(combat, base, ..)| {
                combat.attributes[0] + base.map_or(0.0, |base| f32::from(base.extras[0]))
            });
            let in_art = thrower.is_some_and(|(_, _, health, playing)| {
                let alive = health.is_none_or(|health| health.current > 0);
                in_the_art(playing, alive)
            });
            // Read `1013`'s level in play and factor at hit time (`0x56BE95`, `0x580A10`,
            // `0x4D1AF0(1013)`), after the thrown weapon has left the hero's hand and its bonuses
            // have been refitted out.
            let (art_level, art_factor) = arts
                .as_deref()
                .and_then(|arts| {
                    let record = arts
                        .tables
                        .weapon_arts
                        .iter()
                        .find(|record| record.id == HURLED)?;
                    let level = arts
                        .arts
                        .level_in_play(
                            HURLED,
                            opensacred_rules::arts::Creature {
                                kind: arts.kind,
                                level: experience.as_deref().map_or(1, |e| e.level),
                                player: true,
                            },
                        )
                        .unwrap_or(0);
                    Some((level, arts::factor(record, level)))
                })
                .unwrap_or(flight.art);
            let skills = arts
                .as_deref()
                .map(|arts| arts.skills.clone())
                .unwrap_or_default();
            let times = rules.glance_factor(&skills, strength);
            let fixed = arts::thrown_damage(
                &item.hurled_damage(attributes, Some(struck_at)),
                times,
                &mut dice.0,
            );
            info!(
                "hurled: the hurled weapon strikes {target}, {:?}, {}",
                fixed.map(|d| d.round()),
                if in_art { "the arts' roll" } else { "no roll" }
            );
            // Only mark undead when `0x548F60` admits the hit (`hostile`), never on peaceful
            // undead whose hit `fight::resolve` drops (`0x56BC81`, `0x56AE38`).
            if hostile && marks_undead(struck_at, &item) {
                commands.entity(target).insert(crate::undead::Marked);
            }
            hits.write(fight::Hit {
                attacker: flight.thrower,
                target,
                share: art_factor,
                ranged: false,
                // The arts' roll by the thrower's `A` of what he holds now, the weapon out of his
                // hand, while his action is the art's; none after (the kind 3 never takes the
                // plain one).
                art: in_art.then_some(art_level),
                fixed: None,
                kind: fight::Kind::Hurled(fixed),
                word: fight::Word::None,
                ward: false,
                object: false,
                weapon: Some(flight.item.item),
            });
            // The object 864 made at it, its light there (`0x44E56A`).
            sparks.write(crate::hit_sparks::Spark::at_struck(HURLED, target));
        }
        if struck.is_none() && share < 1.0 {
            continue;
        }
        // It falls where it struck, or at its arc's end, the item on the ground.
        let land = struck.map_or(at, |(_, _, _, hit_at)| hit_at);
        let ground_y = heights
            .standing(land.x, land.y, flight.level)
            .unwrap_or(ground);
        transform.translation = Vec3::new(land.x, ground_y, land.y);
        let layered = crate::buildings::Layered::at(&heights, land.x, land.y, flight.level);
        let visibility = buildings
            .as_deref()
            .map_or(Visibility::Inherited, |b| layered.visibility(b));
        commands.entity(entity).remove::<Flying>().insert((
            Lying {
                dropped: flight.item.clone(),
                resting: true,
                level: flight.level,
            },
            models::Sinks,
            layered,
            visibility,
        ));
    }
}

/// The hurled weapons.
pub struct HurledPlugin;

impl Plugin for HurledPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Dice(crate::seed::dice(1013)))
            .add_systems(
                Update,
                // `fly` runs before `throw` so a newly thrown weapon waits for `sets::Hurled` to
                // unequip the hand and refit stats/skills/art levels before its first flight hit.
                (fly, throw)
                    .chain()
                    .after(Step::Models)
                    .in_set(Playing)
                    .in_set(Unpaused),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hit_takes_the_arts_roll_while_the_throwers_clip_plays_and_no_order_came() {
        // Takes the arts' roll while `making::Playing` is present and the thrower is alive
        // (`0x56BC81`); none once `Playing` is gone or the thrower is dead.
        assert!(in_the_art(true, true));
        assert!(!in_the_art(false, true));
        assert!(!in_the_art(true, false));
        assert!(!in_the_art(false, false));
    }

    #[test]
    fn a_hurled_item_of_a_slot_against_the_undead_marks_an_undead_that_it_strikes() {
        // docs/re/fight.md, "The undead that rise again", "The mark": a slot whose condition's
        // low byte is the undead's class, 5, whose bits 8 to 11 admit the thrower's type (0 any),
        // against an opponent of that side, whatever the slot's effect.
        let item = |condition: u16| {
            let mut item = fight::ItemValues::default();
            item.bonuses[3] = opensacred_rules::fight::Bonus {
                condition,
                effect: opensacred_rules::fight::CRITICAL,
                value: 1,
            };
            item
        };
        let mind = |side: u8| {
            let mut mind = crate::ai::Mind::new(
                Vec3::ZERO,
                1,
                (false, false),
                None,
                [70.0, 180.0],
                (48, opensacred_rules::undead::CLASS),
            );
            mind.side = side;
            mind
        };
        // The Gladiator, the type 2, throws.
        let at = |side: u8| struck_at(2, Some(&mind(side)), None, false);
        assert!(marks_undead(at(5), &item(5)));
        assert!(marks_undead(at(5), &item(0x0205)));
        // Of the side 5 alone, whatever its class; a slot of another class or of another
        // holder's type marks nothing.
        assert!(!marks_undead(at(8), &item(5)));
        assert!(!marks_undead(at(5), &item(8)));
        assert!(!marks_undead(at(5), &item(0x0105)));
        assert!(!marks_undead(at(5), &fight::ItemValues::default()));
        // A creature of no mind is of the side 0.
        assert!(!marks_undead(struck_at(2, None, None, false), &item(5)));
    }

    #[test]
    fn a_hurled_weapon_uses_strict_less_than_for_touch_distance() {
        // docs/re/arts.md, "The Gladiator's" (`0x600340`, #5884): exact equality `distance ==
        // size + blade` does not touch, whereas strictly smaller distance hits.
        let run = |creature_x: f32| -> usize {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(Heights::row(&[0x40; 4]))
                .init_resource::<fight::Rules>()
                .insert_resource(Tables::of_items(&[]))
                .insert_resource(Dice(crate::seed::dice(1)))
                .add_message::<fight::Hit>()
                .add_message::<crate::hit_sparks::Spark>()
                .add_systems(Update, fly);
            let world = app.world_mut();
            let thrower = world.spawn_empty().id();
            world.spawn((
                GlobalTransform::from_translation(Vec3::new(creature_x, 0.0, 0.0)),
                Health {
                    current: 50,
                    most: 50,
                    level: 1,
                },
                crate::arrows::Size(10.0),
            ));
            world.spawn((
                Transform::default(),
                Flying {
                    item: Dropped {
                        kind: opensacred_rules::drops::Kind::Other,
                        item: 1,
                        level: 1,
                        key: 0,
                        quality: 0,
                        amount: 1,
                        values: None,
                        named: None,
                        socketed: Vec::new(),
                        name_key: 0,
                        script: None,
                    },
                    from: Vec2::ZERO,
                    to: Vec2::new(100.0, 0.0),
                    height: 10.0,
                    time: 10.0,
                    flown: 0.0,
                    level: None,
                    thrower,
                    art: (1, 1.0),
                    clip_left: 1.0,
                    size: 5.0,
                },
            ));
            app.update();
            app.world()
                .resource::<Messages<fight::Hit>>()
                .iter_current_update_messages()
                .count()
        };
        assert_eq!(run(15.0), 0);
        assert_eq!(run(14.9), 1);
    }

    #[test]
    fn a_hurled_weapon_leaves_from_its_right_hand_socket_at_its_bones_height() {
        // docs/re/arts.md, "The Gladiator's" (`0x501D39`, `0x501EA5`, `0x401AE0`): the item
        // leaves from the right hand's bone (or forearm for a shield) at that bone's height.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<crate::sets::Hurled>()
            .add_systems(Update, throw);
        let mut sets = WeaponSets::default();
        sets.halves[0][1] = Some(Dropped {
            kind: opensacred_rules::drops::Kind::Other,
            item: 7900,
            level: 1,
            key: 0,
            quality: 0,
            amount: 1,
            values: None,
            named: None,
            socketed: Vec::new(),
            name_key: 0,
            script: None,
        });
        app.insert_resource(sets);
        let hero = app
            .world_mut()
            .spawn((
                Transform::from_xyz(0.0, 0.0, 0.0),
                Body::standing(),
                Hurls {
                    at: Vec3::new(100.0, 0.0, 0.0),
                    level: 1,
                    factor: 3.0,
                    clip_left: 0.5,
                },
            ))
            .id();
        let hand = Vec3::new(12.0, 48.0, 7.0);
        app.world_mut().spawn((
            Name::new("Bip01 R Hand"),
            GlobalTransform::from_translation(hand),
            ChildOf(hero),
        ));
        app.update();
        let mut flying = app.world_mut().query::<(&Transform, &Flying)>();
        let (transform, flight) = flying.single(app.world()).unwrap();
        assert_eq!(transform.translation, hand);
        assert_eq!(flight.from, hand.xz());
        // A shield (category 13) uses the right forearm socket.
        assert_eq!(throw_bone(13), &["Bip01 R Forearm"]);
    }

    #[test]
    fn a_hurled_weapon_tests_six_samples_a_frame_and_strikes_a_creature_behind_it() {
        // docs/re/arts.md, "The Gladiator's" (`0x44DFE0`'s arc branch): six samples from `t/15`
        // to about `1.07·t` walk the flown arc again each frame, so a creature that steps onto the
        // flown part behind the item is struck.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Heights::row(&[0x40; 4]))
            .init_resource::<fight::Rules>()
            .insert_resource(Tables::of_items(&[]))
            .insert_resource(Dice(crate::seed::dice(1)))
            .add_message::<fight::Hit>()
            .add_message::<crate::hit_sparks::Spark>()
            .add_systems(Update, fly);
        let world = app.world_mut();
        let thrower = world.spawn_empty().id();
        // Item has flown to share = 0.8 (x = 800); its six samples lie at 53.3, 213.3, 373.3,
        // 533.3, 693.3 and 853.3. A creature stepping onto x = 215 (far behind x = 800) is struck.
        let target = world
            .spawn((
                GlobalTransform::from_translation(Vec3::new(215.0, 0.0, 0.0)),
                Health {
                    current: 50,
                    most: 50,
                    level: 1,
                },
                crate::arrows::Size(10.0),
            ))
            .id();
        let item = world
            .spawn((
                Transform::default(),
                Flying {
                    item: Dropped {
                        kind: opensacred_rules::drops::Kind::Other,
                        item: 1,
                        level: 1,
                        key: 0,
                        quality: 0,
                        amount: 1,
                        values: None,
                        named: None,
                        socketed: Vec::new(),
                        name_key: 0,
                        script: None,
                    },
                    from: Vec2::ZERO,
                    to: Vec2::new(1000.0, 0.0),
                    height: 80.0,
                    time: 1.0,
                    flown: 0.8,
                    level: None,
                    thrower,
                    art: (1, 3.0),
                    clip_left: 1.0,
                    size: 5.0,
                },
            ))
            .id();
        app.update();
        let hits: Vec<Entity> = app
            .world()
            .resource::<Messages<fight::Hit>>()
            .iter_current_update_messages()
            .map(|hit| hit.target)
            .collect();
        assert_eq!(hits, [target]);
        assert!(app.world().get::<Flying>(item).is_none());
        assert!(app.world().get::<Lying>(item).is_some());
    }

    #[test]
    fn hurled_weapon_on_building_floor_carries_layered_and_toggles_visibility() {
        // docs/re/drawing.md, "Buildings: masks and layers" (`0x62AE90`, `0x5FBA40`, `0x5FCCB0`):
        // a hurled weapon thrown and landed on floor 1 carries `Layered` and `Visibility`, hiding
        // when the building is closed (`OUTSIDE`) and showing when entered (`INSIDE`).
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Heights::built_house())
            .init_resource::<crate::buildings::Buildings>()
            .init_resource::<fight::Rules>()
            .insert_resource(Tables::of_items(&[]))
            .insert_resource(Dice(crate::seed::dice(1)))
            .add_message::<crate::sets::Hurled>()
            .add_message::<fight::Hit>()
            .add_message::<crate::hit_sparks::Spark>()
            .add_systems(Update, (throw, fly, crate::buildings::enter).chain());

        let floor1 = app
            .world()
            .resource::<Heights>()
            .on_floor((5, 5), 1)
            .expect("built_house has floor 1 at (5, 5)");
        let at = iso::ground(5.5, 5.5);
        let mut sets = WeaponSets::default();
        sets.halves[0][1] = Some(Dropped {
            kind: opensacred_rules::drops::Kind::Other,
            item: 7900,
            level: 1,
            key: 0,
            quality: 0,
            amount: 1,
            values: None,
            named: None,
            socketed: Vec::new(),
            name_key: 0,
            script: None,
        });
        app.insert_resource(sets);
        let hero = app
            .world_mut()
            .spawn((
                Transform::from_translation(at),
                Body::standing_on(Some(floor1)),
                Hurls {
                    at,
                    level: 1,
                    factor: 3.0,
                    clip_left: 0.5,
                },
            ))
            .id();

        app.update();
        let hurled = app
            .world_mut()
            .query_filtered::<Entity, With<Flying>>()
            .single(app.world())
            .expect("hurled weapon spawned in flight");
        let layered = app
            .world()
            .get::<crate::buildings::Layered>(hurled)
            .copied()
            .expect("flying hurled weapon has Layered");
        assert_eq!(layered.building, Some((4, 4)));
        assert_eq!(layered.layer, 1);
        assert_eq!(
            app.world().get::<Visibility>(hurled).copied(),
            Some(Visibility::Inherited)
        );

        // Hero leaves the building; hurled weapon lands at (5, 5) on floor 1 and hides.
        app.world_mut().entity_mut(hero).insert((
            Transform::from_translation(iso::ground(1.5, 1.5)),
            Body::standing(),
        ));
        {
            let mut flying = app.world_mut().get_mut::<Flying>(hurled).unwrap();
            flying.to = at.xz();
            flying.flown = flying.time + 1.0;
        }
        app.update();
        assert!(app.world().get::<Lying>(hurled).is_some());
        assert_eq!(
            app.world()
                .get::<crate::buildings::Layered>(hurled)
                .copied(),
            Some(layered)
        );
        assert_eq!(
            app.world().get::<Visibility>(hurled).copied(),
            Some(Visibility::Hidden)
        );

        // Hero re-enters floor 1: landed weapon shows again.
        app.world_mut().entity_mut(hero).insert((
            Transform::from_translation(at),
            Body::standing_on(Some(floor1)),
        ));
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(hurled).copied(),
            Some(Visibility::Inherited)
        );
    }

    #[test]
    fn hurled_socketed_weapon_includes_flat_socket_damages_but_not_socket_bonus_slots() {
        // docs/re/arts.md, "The art lines by id" (`0x5BEB30(-1)`, `0x56ACD0`, `0x5BFB60`) and
        // docs/re/fight.md, "The undead that rise again" (`0x56AE38`): a hurled item's record
        // carries scaled flat damages folded in when sockets were filled (`tables.values`), while
        // `0x56ACD0` never reads socketed items' bonus records (neither their 801–808 slots nor
        // class-5 undead marking).
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Heights::row(&[0x40; 4]))
            .init_resource::<fight::Rules>()
            .insert_resource(Tables::of_items(&[]))
            .insert_resource(Dice(crate::seed::dice(1)))
            .add_message::<fight::Hit>()
            .add_message::<crate::hit_sparks::Spark>()
            .add_systems(Update, fly);

        let mut host = fight::ItemValues::default();
        host.damage[0] = [10.0, 10.0];
        host.sockets[0] = 3; // gold socket (+9% at smith tier 0)
        let mut ring = fight::ItemValues::default();
        ring.damage[1] = [100.0, 100.0];
        ring.bonuses[0] = opensacred_rules::fight::Bonus {
            condition: u16::from(opensacred_rules::undead::CLASS),
            effect: 802,
            value: 50,
        };
        let socketed = opensacred_rules::smith::Socketed {
            item: Dropped {
                kind: opensacred_rules::drops::Kind::Other,
                item: 4864,
                level: 1,
                key: 0,
                quality: 0,
                amount: 1,
                values: Some(ring),
                named: None,
                socketed: Vec::new(),
                name_key: 0,
                script: None,
            },
            values: ring,
            tier: 0,
        };
        let weapon = Dropped {
            kind: opensacred_rules::drops::Kind::Other,
            item: 7900,
            level: 1,
            key: 0,
            quality: 0,
            amount: 1,
            values: Some(host),
            named: None,
            socketed: vec![socketed],
            name_key: 0,
            script: None,
        };

        let world = app.world_mut();
        let thrower = world.spawn_empty().id();
        let mut undead = crate::ai::Mind::new(
            Vec3::ZERO,
            1,
            (false, false),
            None,
            [70.0, 180.0],
            (48, opensacred_rules::undead::CLASS),
        );
        undead.side = opensacred_rules::undead::CLASS;
        let target = world
            .spawn((
                GlobalTransform::from_translation(Vec3::new(5.0, 0.0, 0.0)),
                Health {
                    current: 500,
                    most: 500,
                    level: 1,
                },
                crate::arrows::Size(10.0),
                undead,
            ))
            .id();
        world.spawn((
            Transform::default(),
            Flying {
                item: weapon,
                from: Vec2::ZERO,
                to: Vec2::new(100.0, 0.0),
                height: 10.0,
                time: 10.0,
                flown: 0.0,
                level: None,
                thrower,
                art: (1, 1.0),
                clip_left: 1.0,
                size: 5.0,
            },
        ));
        app.update();

        let hits: Vec<fight::Hit> = app
            .world()
            .resource::<Messages<fight::Hit>>()
            .iter_current_update_messages()
            .copied()
            .collect();
        assert_eq!(hits.len(), 1);
        let fight::Kind::Hurled(damages) = hits[0].kind else {
            panic!("expected Kind::Hurled, got {:?}", hits[0].kind);
        };
        assert_eq!(damages[0], 10.0);
        // 100 fire scaled by gold socket (+9% at tier 0) via `0x5BFB60` = 108 (53-bit `0.01f`),
        // without the socket ring's +50 class-5 bonus slot.
        assert_eq!(damages[1], 108.0);
        assert!(app.world().get::<crate::undead::Marked>(target).is_none());
    }

    #[test]
    fn hurled_weapon_uses_item_size_filters_floor_and_taken_up_checks_hostility_playing_and_live_level()
     {
        // #7535 (a)(b)(c) (`0x428CE0`, `0x600340`, `0x56BC81`–`0x56BE95`):
        // 1. `throw` reads `data.0.tables.item_size(item_id)` instead of hardcoding size 50.
        let mut throw_app = App::new();
        let item_rec = opensacred_data::tables::Item {
            slot: 7900,
            kind: 2,
            class: 0,
            subclass: 0,
            name: "TEST_SWORD".into(),
            texture: 0,
            sprite: 0,
            byte_03: 0,
            words_08: [0; 2],
            words_14: [80, 0, 0, 0, 0, 0, 0, 0],
            bytes_34: [0; 3],
            byte_57: 0,
            words_58: [0; 10],
        };
        let expected_size = crate::arrows::size(80);
        assert_ne!(expected_size, crate::arrows::size(0));
        let item_data = crate::game::Data(std::sync::Arc::new(crate::sectors::Shared {
            assets: std::path::PathBuf::from("no assets"),
            world: opensacred_data::world::World {
                sectors: Vec::new(),
                sheets: Vec::new(),
                atlases: Vec::new(),
                assembled_from: Vec::new(),
            },
            sprites: opensacred_data::world::Sprites {
                sprites: Vec::new(),
            },
            tables: crate::tables::Tables::with_items(vec![item_rec]),
            shadows: None,
        }));
        let mut sets = WeaponSets::default();
        sets.halves[0][1] = Some(Dropped {
            kind: opensacred_rules::drops::Kind::Other,
            item: 7900,
            level: 1,
            key: 0,
            quality: 0,
            amount: 1,
            values: None,
            named: None,
            socketed: Vec::new(),
            name_key: 0,
            script: None,
        });
        throw_app
            .add_plugins(MinimalPlugins)
            .insert_resource(sets)
            .insert_resource(Tables::of_items(&[]))
            .insert_resource(item_data)
            .add_message::<crate::sets::Hurled>()
            .add_systems(Update, throw);
        throw_app.world_mut().spawn((
            Transform::default(),
            Body::standing(),
            Hurls {
                at: Vec3::new(100.0, 0.0, 0.0),
                level: 1,
                factor: 3.0,
                clip_left: 0.5,
            },
        ));
        throw_app.update();
        let mut q = throw_app.world_mut().query::<&Flying>();
        let flight = q.iter(throw_app.world()).next().expect("weapon flying");
        assert!(
            (flight.size - expected_size).abs() < 1e-6,
            "hurled weapon must use items.pak +0x14 size ({expected_size}), got {}",
            flight.size
        );

        // 2. `fly` filters by `InTheWay.level == flight.level`, excludes `TakenUp`/`Carried`/
        //    `Unlinked`, marks undead only when hostile, uses `Has<making::Playing>` for
        //    `in_the_art` (true during queued Attack / post-stance window, false after canceled
        //    walk), and reads live post-unequip `HeroArts` level/factor at hit time.
        let mut app = App::new();
        let entry_1013 = opensacred_data::heroes::HeroArt {
            table: 2,
            id: HURLED,
            level: 2,
            bonus: 0,
            flags: 0,
            time: 15.0,
            factor: 1.0,
            remaining: 0.0,
        };
        let mut hero_arts = HeroArts::new_game(
            &crate::tables::Tables::new(std::path::Path::new("no assets")),
            2,
            &[entry_1013],
            Vec::new(),
            None,
        );
        let rec_1013 = opensacred_data::tables::WeaponArt {
            id: HURLED,
            name: 0,
            description: 0,
            short_description: 0,
            icon: String::new(),
            sprites: [0; 3],
            value_3c: 0,
            regeneration: [10.0, 2.0],
            distance: 0,
            launch: 1,
            factor: [2.75, 0.25],
            value_58: [0.0; 2],
            value_60: [0; 2],
            value_68: [0; 2],
            classes: 0,
            flags: 0,
        };
        hero_arts.tables = std::sync::Arc::new(opensacred_data::tables::Arts {
            spells: Vec::new(),
            weapon_arts: vec![rec_1013],
        });
        app.add_plugins(MinimalPlugins)
            .insert_resource(Heights::row(&[0x40; 4]))
            .init_resource::<fight::Rules>()
            .init_resource::<fight::Experience>()
            .insert_resource(hero_arts)
            .insert_resource(Tables::of_items(&[]))
            .insert_resource(Dice(crate::seed::dice(1)))
            .add_message::<fight::Hit>()
            .add_message::<crate::hit_sparks::Spark>()
            .add_systems(Update, fly);

        let mut undead_item = fight::ItemValues::default();
        undead_item.damage[0] = [10.0, 10.0];
        undead_item.bonuses[0] = opensacred_rules::fight::Bonus {
            condition: u16::from(opensacred_rules::undead::CLASS),
            effect: opensacred_rules::fight::CRITICAL,
            value: 1,
        };
        let dropped_weapon = Dropped {
            kind: opensacred_rules::drops::Kind::Other,
            item: 7900,
            level: 1,
            key: 0,
            quality: 0,
            amount: 1,
            values: Some(undead_item),
            named: None,
            socketed: Vec::new(),
            name_key: 0,
            script: None,
        };
        let combat = Combat(opensacred_rules::fight::combat(
            &opensacred_rules::fight::Base::default(),
            1,
            Default::default(),
            &[],
            &opensacred_rules::fight::Rules::default(),
        ));
        let spawn_flight = |app: &mut App, thrower: Entity, flown: f32, clip_left: f32| {
            app.world_mut()
                .spawn((
                    Transform::default(),
                    Flying {
                        item: dropped_weapon.clone(),
                        from: Vec2::ZERO,
                        to: Vec2::new(100.0, 0.0),
                        height: 10.0,
                        time: 10.0,
                        flown,
                        level: None,
                        thrower,
                        // Deliberately stale pre-unequip snapshot (level 9, factor 5.0):
                        art: (9, 5.0),
                        clip_left,
                        size: 5.0,
                    },
                ))
                .id()
        };

        // Thrower with `Playing` AND queued `Attack` AND `flown > clip_left` (post-stance window):
        // `in_the_art` must still be `true`!
        let thrower_playing = app
            .world_mut()
            .spawn((
                combat,
                Health {
                    current: 100,
                    most: 100,
                    level: 1,
                },
                crate::making::Playing::for_test(),
                crate::attack::Attack::ordered(Entity::PLACEHOLDER),
            ))
            .id();
        // Skipped creatures at `(5, 0)`: wrong floor, `TakenUp`, `Carried`, `Unlinked`.
        let upstairs = Some((1, 2, 1));
        let make_undead = |hostile: bool| {
            let mut m = crate::ai::Mind::new(
                Vec3::ZERO,
                1,
                (false, false),
                None,
                [70.0, 180.0],
                (48, opensacred_rules::undead::CLASS),
            );
            m.side = opensacred_rules::undead::CLASS;
            m.turned = !hostile;
            m
        };
        app.world_mut().spawn((
            GlobalTransform::from_translation(Vec3::new(5.0, 0.0, 0.0)),
            Health {
                current: 50,
                most: 50,
                level: 1,
            },
            crate::arrows::Size(10.0),
            crate::crowd::InTheWay::of(0, 0, upstairs),
            make_undead(true),
        ));
        app.world_mut().spawn((
            GlobalTransform::from_translation(Vec3::new(5.0, 0.0, 0.0)),
            Health {
                current: 50,
                most: 50,
                level: 1,
            },
            crate::arrows::Size(10.0),
            crate::backbreaker::TakenUp::for_test(thrower_playing),
            make_undead(true),
        ));
        app.world_mut().spawn((
            GlobalTransform::from_translation(Vec3::new(5.0, 0.0, 0.0)),
            Health {
                current: 50,
                most: 50,
                level: 1,
            },
            crate::arrows::Size(10.0),
            crate::sectors::Unlinked,
            make_undead(true),
        ));
        // Peaceful undead on ground floor: touched, hit emitted (dropped later by `0x548F60`),
        // MUST NOT receive `undead::Marked`.
        let peaceful_undead = app
            .world_mut()
            .spawn((
                GlobalTransform::from_translation(Vec3::new(5.0, 0.0, 0.0)),
                Health {
                    current: 50,
                    most: 50,
                    level: 1,
                },
                crate::arrows::Size(10.0),
                make_undead(false),
            ))
            .id();
        spawn_flight(&mut app, thrower_playing, 2.0, 0.5);
        app.update();
        let hits: Vec<fight::Hit> = app
            .world()
            .resource::<Messages<fight::Hit>>()
            .iter_current_update_messages()
            .copied()
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].target, peaceful_undead);
        // Live post-unequip `HeroArts` level = 2, factor = 2.75 + 0.25 * 2 = 3.25 (NOT stale 9/5.0).
        assert_eq!(hits[0].art, Some(2));
        assert!((hits[0].share - 3.25).abs() < 1e-6);
        assert!(
            app.world()
                .get::<crate::undead::Marked>(peaceful_undead)
                .is_none(),
            "peaceful undead must not be marked by hurled weapon"
        );

        // Now despawn peaceful undead, spawn hostile undead, and test canceled-walk thrower
        // (no `Playing` even though `flown < clip_left` and standing still) -> `art: None` AND
        // hostile undead DOES get `undead::Marked`.
        app.world_mut()
            .resource_mut::<Messages<fight::Hit>>()
            .clear();
        app.world_mut().despawn(peaceful_undead);
        let hostile_undead = app
            .world_mut()
            .spawn((
                GlobalTransform::from_translation(Vec3::new(5.0, 0.0, 0.0)),
                Health {
                    current: 50,
                    most: 50,
                    level: 1,
                },
                crate::arrows::Size(10.0),
                make_undead(true),
            ))
            .id();
        let thrower_canceled = app
            .world_mut()
            .spawn((
                combat,
                Health {
                    current: 100,
                    most: 100,
                    level: 1,
                },
                Body::standing(),
            ))
            .id();
        spawn_flight(&mut app, thrower_canceled, 0.1, 1.0);
        app.update();
        let hits: Vec<fight::Hit> = app
            .world()
            .resource::<Messages<fight::Hit>>()
            .iter_current_update_messages()
            .copied()
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].target, hostile_undead);
        assert_eq!(
            hits[0].art, None,
            "thrower without Playing must not get arts roll even when flown < clip_left"
        );
        assert!(
            app.world()
                .get::<crate::undead::Marked>(hostile_undead)
                .is_some(),
            "hostile undead must be marked by hurled weapon"
        );
    }

    #[test]
    fn throw_retargets_active_1013_streak_to_flying_entity() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<crate::sets::Hurled>()
            .add_systems(Update, throw);
        let mut sets = WeaponSets::default();
        sets.halves[0][0] = Some(Tables::of_items(&[(500, 5, 0)]).held_item(500, 1, None));
        app.insert_resource(sets);
        let hero = app
            .world_mut()
            .spawn((
                Transform::from_xyz(10.0, 0.0, 20.0),
                Body::standing(),
                Hurls {
                    at: Vec3::new(200.0, 0.0, 20.0),
                    level: 1,
                    factor: 1.0,
                    clip_left: 0.5,
                },
            ))
            .id();
        let old_wielded = app.world_mut().spawn_empty().id();
        let old_bone = app.world_mut().spawn_empty().id();
        let streak = app
            .world_mut()
            .spawn(crate::weapon_streaks::Streak::for_test(
                hero,
                old_wielded,
                HURLED,
                Some([old_bone, old_bone]),
            ))
            .id();
        app.update();
        let flying = app
            .world_mut()
            .query_filtered::<Entity, With<Flying>>()
            .single(app.world())
            .expect("flying hurled item");
        let streak = app
            .world()
            .get::<crate::weapon_streaks::Streak>(streak)
            .unwrap();
        assert_eq!(streak.weapon_entity(), flying);
        assert!(!streak.has_bones());
    }
}
