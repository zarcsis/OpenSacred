//! The burning bones (788, `FX_BURNING_BONE`, #2061; docs/re/effects.md, "The arrows'
//! elements"): a hero's burning arrow sets the head of what it hits burning for half a second
//! (`opensacred_rules::particles::BurningBone`), and the fire skin the head of each one it strikes
//! (`spells`), one at a time on a creature; a burn of the effect 62 in fire (`burns`) sets about a
//! third of its target's bones burning in grey flames for its seconds and half a second more
//! (#4098; docs/re/arts.md, "The Daemon's"): flames rising from each, added whole and untinted by
//! the night, lighting it.

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::prelude::*;
use opensacred_rules::particles::{self, BurningBone};

use crate::beams::BONES;
use crate::frame::{Playing, Unpaused};
use crate::fx::{Effect, Quads, empty, particle_texture, whole_material};
use crate::game::{AppState, Data};
use crate::spawning::Rng;
use crate::{bolt_looks, daynight, iso};

/// The bone of the table of bones' names (`beams::BONES`) that an arrow's or the fire skin's
/// burning keeps to (the FX event `0x14`'s bone 20, `Bip01 Head`).
const HEAD: usize = 20;

/// The flames' dice.
#[derive(Resource)]
struct Dice(Rng);

impl Default for Dice {
    fn default() -> Self {
        Self(crate::seed::dice(0x788))
    }
}

/// The flames' material, made at the first burning; none where the texture is missing.
#[derive(Resource, Default)]
struct Material(Option<Option<Handle<Effect>>>);

/// A burning to start on its target.
#[derive(Component)]
struct Unmade {
    target: Entity,
    kind: Kind,
}

/// What an [`Unmade`] burning starts: the head's, unless one burns on its target already
/// (`0x5FA150`); a blaze of its seconds, on its target's bones that its roll burns; or a saved
/// one at its bone of the table, going on as it went.
enum Kind {
    Head,
    Blaze(f32),
    Again(usize, BurningBone),
}

/// A bone that burns: its flames in the frame of its entity's place, its creature, the bone of
/// the table of bones' names (`beams::BONES`) and its node, where the bone was a frame ago, and
/// the mesh its flames go into.
#[derive(Component)]
struct Burning {
    bone: BurningBone,
    target: Entity,
    index: usize,
    joint: Option<Entity>,
    last: Option<[f32; 3]>,
    mesh: Handle<Mesh>,
}

/// A burning bone as a save keeps it (#3778): its creature by its name, its bone of the table and
/// its look.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "SavedBurningBone")]
pub struct SavedLook {
    #[serde(with = "crate::names::required")]
    target: Entity,
    index: usize,
    bone: BurningBone,
}

impl bevy::ecs::entity::MapEntities for SavedLook {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.target = mapper.get_mapped(self.target);
    }
}

/// The looks in `world` as a save keeps them (#3778).
pub(crate) fn saved(world: &mut World) -> Vec<SavedLook> {
    let mut burning = world.query::<&Burning>();
    burning
        .iter(world)
        .map(|burning| SavedLook {
            target: burning.target,
            index: burning.index,
            bone: burning.bone.clone(),
        })
        .collect()
}

/// Makes a loaded save's looks again (#3778), each going on as it went; one of a creature the
/// load finds not is left out.
pub(crate) fn again(world: &mut World, looks: Vec<SavedLook>) {
    for saved in looks {
        if crate::names::found(Some(saved.target)).is_none() {
            continue;
        }
        world.spawn((
            Unmade {
                target: saved.target,
                kind: Kind::Again(saved.index, saved.bone),
            },
            DespawnOnExit(AppState::InGame),
        ));
    }
}

/// Sets `target`'s head burning, unless one burns there already (`0x5FA150`).
pub fn burn(commands: &mut Commands, target: Entity) {
    commands.spawn(Unmade {
        target,
        kind: Kind::Head,
    });
}

/// Sets `target` ablaze for a burn of `seconds` (`0x584E17` to `0x584F60`, #4098): each of the
/// bones that its roll burns and its skeleton holds burns, whatever burns on it already.
pub fn blaze(commands: &mut Commands, target: Entity, seconds: f32) {
    commands.spawn(Unmade {
        target,
        kind: Kind::Blaze(seconds),
    });
}

/// `target`'s bone of the table's `index` ([`BONES`]), but its worn items'.
fn joint(
    target: Entity,
    index: usize,
    children: &Query<&Children>,
    (bones, worn): (&Query<(&Name, &GlobalTransform)>, &crate::making::Worn),
) -> Option<Entity> {
    let name = BONES.get(index..=index)?;
    crate::making::bone_entity(target, name, children, (bones, worn))
}

/// Starts each burning asked for at its target's place: an arrow's on a target that has none,
/// a blaze's on each bone it burns.
fn make(
    mut commands: Commands,
    unmade: Query<(Entity, &Unmade)>,
    burning: Query<&Burning>,
    places: Query<&GlobalTransform>,
    (children, bones, worn): (
        Query<&Children>,
        Query<(&Name, &GlobalTransform)>,
        crate::making::Worn,
    ),
    (data, assets, mut dice): (Option<Res<Data>>, Res<AssetServer>, ResMut<Dice>),
    (mut made, mut materials, mut meshes): (
        ResMut<Material>,
        ResMut<Assets<Effect>>,
        ResMut<Assets<Mesh>>,
    ),
) {
    for (entity, unmade) in &unmade {
        commands.entity(entity).despawn();
        let target = unmade.target;
        let Ok(at) = places.get(target) else {
            continue;
        };
        let burns: Vec<(usize, Option<Entity>, BurningBone)> = match &unmade.kind {
            Kind::Head => {
                if burning.iter().any(|burning| burning.target == target) {
                    continue;
                }
                vec![(HEAD, None, BurningBone::new(0.0, 0))]
            }
            Kind::Blaze(seconds) => particles::blaze_bones(&mut dice.0)
                .into_iter()
                .filter_map(|index| {
                    let joint = joint(target, index, &children, (&bones, &worn))?;
                    Some((index, Some(joint), BurningBone::blaze(*seconds)))
                })
                .collect(),
            Kind::Again(index, bone) => vec![(*index, None, bone.clone())],
        };
        if burns.is_empty() {
            continue;
        }
        let material = made
            .0
            .get_or_insert_with(|| {
                let image = data.as_ref().and_then(|data| {
                    particle_texture(&data.0.assets, &assets, particles::BURNING_BONE_TEXTURE)
                });
                if image.is_none() {
                    warn!(
                        "burning bones: no texture {}; they are not drawn",
                        particles::BURNING_BONE_TEXTURE
                    );
                }
                image.map(|image| materials.add(whole_material(image)))
            })
            .clone();
        for (index, joint, bone) in burns {
            debug!("burning bones: {target} burns at its bone {index}");
            let mesh = meshes.add(empty());
            let mut shown = commands.spawn((
                Transform::from_translation(at.translation()),
                Visibility::default(),
                daynight::Light(particles::BURNING_BONE_LIGHT),
                DespawnOnExit(AppState::InGame),
            ));
            if let Some(material) = material.clone() {
                shown.with_children(|children| {
                    children.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material),
                        Transform::IDENTITY,
                        NoFrustumCulling,
                        RenderLayers::layer(iso::UNTINTED),
                    ));
                });
            }
            shown.insert(Burning {
                bone,
                target,
                index,
                joint,
                last: None,
                mesh,
            });
        }
    }
}

/// Burns each bone a frame on at its creature's bone (`0x7754B0`), its flames rising in the world;
/// it goes with its last flame, or as its creature goes.
fn run(
    mut commands: Commands,
    time: Res<Time>,
    mut burning: Query<(Entity, &mut Burning, &Transform)>,
    places: Query<&GlobalTransform>,
    (children, bones, worn): (
        Query<&Children>,
        Query<(&Name, &GlobalTransform)>,
        crate::making::Worn,
    ),
    (mut dice, mut meshes, orders): (ResMut<Dice>, ResMut<Assets<Mesh>>, crate::fx::Orders),
) {
    let dt = time.delta_secs().min(0.1);
    let s = iso::MODEL_SCALE;
    let grid = particles::BURNING_BONE_GRID;
    for (entity, mut fire, place) in &mut burning {
        if places.get(fire.target).is_err() {
            commands.entity(entity).despawn();
            continue;
        }
        if fire.joint.is_none() {
            fire.joint = joint(fire.target, fire.index, &children, (&bones, &worn));
        }
        let at = fire
            .joint
            .and_then(|joint| places.get(joint).ok())
            .or_else(|| places.get(fire.target).ok())
            .map(GlobalTransform::translation)
            .unwrap_or(place.translation);
        let to = bolt_looks::models(at - place.translation);
        let from = fire.last.unwrap_or(to);
        let Burning { bone, mesh, .. } = &mut *fire;
        bone.update(dt, (from, to), &mut dice.0);
        if bone.done() {
            commands.entity(entity).despawn();
            continue;
        }
        let grey = bone.grey;
        let mut quads = Quads::default();
        for particle in &bone.system.particles {
            let frame = particles::age_frame(particle.life, grid);
            let side = f32::from(grid);
            let corner = Vec2::new(f32::from(frame % grid), f32::from(frame / grid)) / side;
            quads.push(
                bolt_looks::world(particle.place),
                particle.size * s,
                particle.angle,
                (corner, 1.0 / side),
                [grey, grey, grey, 0.0],
            );
        }
        if let Some(mut mesh) = meshes.get_mut(&*mesh) {
            // At the place of the creature it burns, each quad at its own depth from the root, as
            // the original draws the system after the creature it follows (#3458).
            quads.in_order(orders.borne_by(fire.target), place.translation);
            quads.into_mesh(&mut mesh);
        }
        fire.last = Some(to);
    }
}

/// The burning bones.
pub struct BurningBonesPlugin;

impl Plugin for BurningBonesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dice>()
            .init_resource::<Material>()
            .add_systems(
                Update,
                (make, run)
                    .chain()
                    .in_set(Playing)
                    .in_set(Unpaused)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}
