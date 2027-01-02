//! The burns of the effect 62 (#760; docs/re/arts.md, "The Daemon's"), which the Daemon's 1101 and
//! the like give: their caster keeps them, one a target, each striking its target about once a
//! second, at once the first time, with its damage in its kind for its seconds
//! (`opensacred_rules::arts::Burn`), the fight's hit of fixed damages, which always lands; a burn
//! ends with its seconds or with its target gone or dead. A burn in fire sets its target ablaze as
//! it is added, about a third of its bones burning (`burning_bones`, #4098); a blow of a burn in
//! poison glows green at its target (`group_looks::poison_glows`).

use bevy::ecs::entity::{EntityMapper, MapEntities};
use bevy::prelude::*;
use opensacred_rules::arts::Burn;

use crate::ai::Mind;
use crate::crowd::InTheWay;
use crate::fight::{self, Health};
use crate::frame::{Playing, Step};
use crate::game::AppState;
use crate::hero::Body;
use crate::npcs::Dies;
use crate::terrain::Level;

/// The damage kind of a burn that sets its target ablaze (`0x584E17`).
const FIRE: usize = 1;
/// The damage kind of a burn whose blows glow green at its target (`0x563A4B`).
const POISON: usize = 3;

/// Seconds the Daemon's ring of poison (object 1008) lives waiting for its first occupied update
/// (`0x5AFC45`, `0x7AF550`; docs/re/arts.md, "The Daemon's", 1101).
pub const RING_LIFE: f32 = 3.0;

/// A caster's burns: each its target and its burn, and the targets of those in fire added since
/// the last run with their seconds, to set ablaze.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct Burns {
    burns: Vec<(Entity, Burn)>,
    ablaze: Vec<(Entity, f32)>,
}

/// One active burn of a caster as a save keeps it (effect 62, #7542).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct SavedBurn {
    #[serde(with = "crate::names::required")]
    target: Entity,
    burn: Burn,
}

/// A caster's active effect-62 burns as a save keeps them (`Burns`, #7542).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedBurns(Vec<SavedBurn>);

impl MapEntities for SavedBurns {
    fn map_entities<E: EntityMapper>(&mut self, mapper: &mut E) {
        for entry in &mut self.0 {
            entry.target = mapper.get_mapped(entry.target);
        }
    }
}

impl crate::doings::Saves for Burns {
    type Saved = SavedBurns;

    fn saved(&self, _: &crate::doings::Moment) -> Option<SavedBurns> {
        (!self.burns.is_empty()).then(|| {
            SavedBurns(
                self.burns
                    .iter()
                    .map(|&(target, burn)| SavedBurn { target, burn })
                    .collect(),
            )
        })
    }

    fn again(saved: SavedBurns, _: &crate::doings::Moment) -> Option<Self> {
        let burns: Vec<(Entity, Burn)> = saved
            .0
            .into_iter()
            .filter(|entry| entry.target != Entity::PLACEHOLDER)
            .map(|entry| (entry.target, entry.burn))
            .collect();
        (!burns.is_empty()).then_some(Self {
            burns,
            ablaze: Vec::new(),
        })
    }
}

/// A Daemon's ring of poison (object 1008, `0x51A97D`, `0x5AFC45`) waiting up to [`RING_LIFE`]
/// seconds at her cast cell's centre on the ground for its first update with hostile targets in
/// reach.
#[derive(Component, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PoisonRing {
    /// The caster who owns the ring and receives the effect-62 burns on trigger.
    #[serde(with = "crate::names::required")]
    pub caster: Entity,
    /// Centre of the cast cell on the ground.
    pub at: Vec3,
    /// Floor layer of the ring.
    pub level: Level,
    /// Item-1008 reach (`items.pak +0x14`, or `arrows::size(0)` fallback).
    pub reach: f32,
    /// Poison damage per second (`arts::ring_poison`).
    pub poison: f32,
    /// Burn duration in seconds (`arts::daemon_ratio`).
    pub seconds: f32,
    /// Seconds remaining before the ring ends without burning.
    pub left: f32,
}

impl MapEntities for PoisonRing {
    fn map_entities<E: EntityMapper>(&mut self, mapper: &mut E) {
        self.caster = mapper.get_mapped(self.caster);
    }
}

/// Active poison rings waiting to burn in `world`, as a save keeps them.
pub(crate) fn saved_rings(world: &mut World) -> Vec<PoisonRing> {
    let mut rings = world.query::<&PoisonRing>();
    rings.iter(world).copied().collect()
}

/// Restores saved poison rings into `world`, skipping any whose caster was lost.
pub(crate) fn again_rings(world: &mut World, rings: Vec<PoisonRing>) {
    for ring in rings {
        if ring.caster != Entity::PLACEHOLDER {
            world.spawn((ring, DespawnOnExit(AppState::InGame)));
        }
    }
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

    /// Its burns, each with its target, for the other modules' tests.
    #[cfg(test)]
    pub(crate) fn burning(&self) -> &[(Entity, Burn)] {
        &self.burns
    }
}

/// Sets each target of a burn in fire just added ablaze, where it is a creature
/// (`0x584E17`, #4098), then steps each caster's burns and strikes as they come due (`0x562730` at
/// `0x563786`); a blow of the poison's kind glows green at its target and at its horse where it
/// rides, as a poison's strike does (`0x563A4B`, `0x563B36`; `group_looks::poison_glows`).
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
                if burn.kind == POISON {
                    let target = *target;
                    commands.queue(move |world: &mut World| {
                        crate::group_looks::poison_glows(world, target);
                    });
                }
                hits.write(fight::Hit {
                    attacker: caster,
                    target: *target,
                    share: 1.0,
                    ranged: false,
                    art: None,
                    fixed: Some(burn.damages()),
                    kind: fight::Kind::Plain,
                    word: fight::Word::Burn,
                    ward: false,
                    object: false,
                    weapon: None,
                });
            }
            !burn.over()
        });
    }
}

/// Steps active Daemon poison rings (object 1008, `0x5AFC45`): each lives up to [`RING_LIFE`] s
/// at its cast cell's centre and, at its first update with living hostile targets in reach on its
/// floor, adds effect-62 poison burns to its caster and despawns.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
pub(crate) fn ring_burns(
    mut commands: Commands,
    time: Res<Time>,
    mut rings: Query<(Entity, &mut PoisonRing)>,
    casters: Query<(), With<Body>>,
    creatures: Query<
        (
            Entity,
            &GlobalTransform,
            &Mind,
            &Health,
            Option<&InTheWay>,
            Option<&crate::arrows::Size>,
        ),
        (Without<Body>, Without<Dies>),
    >,
) {
    let dt = time.delta_secs();
    for (entity, mut ring) in &mut rings {
        if casters.get(ring.caster).is_err() {
            commands.entity(entity).despawn();
            continue;
        }
        ring.left -= dt;
        if ring.left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let burned: Vec<Entity> = creatures
            .iter()
            .filter(|&(_, at, mind, health, way, size)| {
                let size = size.map_or(crate::arrows::size(0), |s| s.0);
                mind.hostile()
                    && health.current > 0
                    && way.and_then(|way| way.level) == ring.level
                    && (at.translation() - ring.at).xz().length() < ring.reach + size
            })
            .map(|(target, ..)| target)
            .collect();
        if !burned.is_empty() {
            let (caster, poison, seconds) = (ring.caster, ring.poison, ring.seconds);
            commands
                .entity(caster)
                .entry::<Burns>()
                .or_default()
                .and_modify(move |mut burns| {
                    for target in burned {
                        burns.add(target, Burn::new(poison, POISON, seconds));
                    }
                });
            commands.entity(entity).despawn();
        }
    }
}

/// The burns.
pub struct BurnsPlugin;

impl Plugin for BurnsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (ring_burns, burn).chain().after(Step::Npcs).in_set(Playing),
        );
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;

    #[test]
    fn a_burns_blow_of_the_poisons_kind_glows_at_its_target_and_the_horse_it_rides() {
        let mut app = App::new();
        app.add_plugins(crate::group_looks::GroupLooksPlugin)
            .add_message::<fight::Hit>();
        let world = app.world_mut();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>();
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_millis(100));
        world.insert_resource(time);
        let health = Health {
            current: 50,
            most: 50,
            level: 1,
        };
        let horse = world.spawn(GlobalTransform::from_xyz(30.0, 0.0, 0.0)).id();
        let seat = crate::riding::Seat::Riding {
            horse,
            speeds: [0.0; 2],
            offset: Vec3::ZERO,
        };
        let poisoned = world
            .spawn((GlobalTransform::from_xyz(10.0, 0.0, 0.0), health, seat))
            .id();
        let struck = world
            .spawn((GlobalTransform::from_xyz(20.0, 0.0, 0.0), health))
            .id();
        let mut burns = Burns::default();
        assert!(burns.add(poisoned, Burn::new(5.0, POISON, 3.0)));
        assert!(burns.add(struck, Burn::new(5.0, 0, 3.0)));
        world.spawn(burns);
        world.run_system_once(burn).unwrap();
        // Both strike at once with second word 18 (`Word::Burn`, `0x56387E`); the poison's blow
        // glows at its target and at its horse alone.
        let emitted: Vec<fight::Hit> = world
            .resource_mut::<Messages<fight::Hit>>()
            .drain()
            .collect();
        assert_eq!(emitted.len(), 2);
        assert!(emitted.iter().all(|hit| hit.word == fight::Word::Burn));
        let mut glows = world.query_filtered::<&Transform, With<crate::puffs::Unmade>>();
        let mut at: Vec<f32> = glows.iter(world).map(|at| at.translation.x).collect();
        at.sort_by(f32::total_cmp);
        assert_eq!(at, [10.0, 30.0]);
    }

    #[test]
    fn poison_ring_lives_3s_and_burns_first_occupied_update() {
        // #7542 (c) (`0x5AFC45`): object 1008 lives 3.0 s at cast cell centre, burns on first
        // update with hostiles in reach, and expires without burning after 3.0 s.
        let mut world = World::new();
        world.init_resource::<Time>();
        let caster = world.spawn(Body::standing()).id();
        let mind = Mind::new(Vec3::ZERO, 0, (true, false), None, [70.0, 180.0], (76, 8));
        let foe = world
            .spawn((
                GlobalTransform::from_xyz(500.0, 0.0, 0.0),
                mind.clone(),
                Health {
                    current: 50,
                    most: 50,
                    level: 1,
                },
                InTheWay::of(0, 0, None),
            ))
            .id();
        let ring = world
            .spawn(PoisonRing {
                caster,
                at: Vec3::ZERO,
                level: None,
                reach: 100.0,
                poison: 20.0,
                seconds: 3.0,
                left: RING_LIFE,
            })
            .id();
        // 1.5 s with foe out of reach: ring still alive, no burn yet.
        world
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(1.5));
        world.run_system_once(ring_burns).unwrap();
        assert!(world.get_entity(ring).is_ok());
        assert!(world.get::<Burns>(caster).is_none());
        // Foe enters within 3.0 s (at 2.0 s total): burns once and ring despawns.
        *world.get_mut::<GlobalTransform>(foe).unwrap() = GlobalTransform::from_xyz(50.0, 0.0, 0.0);
        world
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(0.5));
        world.run_system_once(ring_burns).unwrap();
        assert!(world.get_entity(ring).is_err());
        let burns = world.get::<Burns>(caster).expect("foe burned on entry");
        assert_eq!(burns.burning().len(), 1);
        assert_eq!(burns.burning()[0].0, foe);
        assert_eq!(burns.burning()[0].1.damage, 20.0);
        assert_eq!(burns.burning()[0].1.kind, POISON);

        // Second ring with nobody in reach expires past 3.0 s without burning.
        let caster2 = world.spawn(Body::standing()).id();
        let ring2 = world
            .spawn(PoisonRing {
                caster: caster2,
                at: Vec3::new(1_000.0, 0.0, 0.0),
                level: None,
                reach: 100.0,
                poison: 20.0,
                seconds: 3.0,
                left: RING_LIFE,
            })
            .id();
        world
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(3.1));
        world.run_system_once(ring_burns).unwrap();
        assert!(world.get_entity(ring2).is_err());
        assert!(world.get::<Burns>(caster2).is_none());
    }

    #[test]
    fn burns_round_trip_through_doings_save_and_load() {
        // #7542 (d): effect-62 `Burns` saves and restores via `doings::Doing` with entity mapping.
        use crate::doings::Doing;
        use crate::names::{Id, Loading, Named, Names, NamesPlugin, Refs, Saving, mapped};
        let mut app = App::new();
        app.add_plugins(NamesPlugin);
        let caster = app
            .world_mut()
            .spawn((Body::standing(), Named(Id::Hero)))
            .id();
        let target = app.world_mut().spawn(Named(Id::Born(7))).id();
        let mut burns = Burns::default();
        assert!(burns.add(target, Burn::new(24.0, POISON, 2.5)));
        app.world_mut().entity_mut(caster).insert(burns);
        let doing = Doing::of(app.world(), caster).expect("caster doing saved");
        let mut refs = Refs::default();
        let kept = mapped(
            doing,
            &mut Saving {
                world: app.world(),
                refs: &mut refs,
            },
        );
        let text = crate::saves::text_of(&(&refs, &kept)).unwrap();
        let (refs, kept): (Refs, Doing) = ron::from_str(&text).unwrap();

        let mut loaded = App::new();
        loaded.add_plugins(NamesPlugin);
        loaded.world_mut().spawn_batch((0..4).map(|_| ()));
        let loaded_target = loaded.world_mut().spawn(Named(Id::Born(7))).id();
        let loaded_caster = loaded
            .world_mut()
            .spawn((Body::standing(), Named(Id::Hero)))
            .id();
        let kept = mapped(
            kept,
            &mut Loading {
                refs: &refs,
                names: loaded.world().resource::<Names>(),
                lost: 0,
            },
        );
        kept.give(loaded.world_mut(), loaded_caster);
        let restored = loaded
            .world()
            .get::<Burns>(loaded_caster)
            .expect("Burns restored on load");
        assert_eq!(restored.burning().len(), 1);
        assert_eq!(restored.burning()[0].0, loaded_target);
        assert_eq!(restored.burning()[0].1, Burn::new(24.0, POISON, 2.5));
    }
}
