//! The look of the Daemon's ring of poison 1101 (#1092; docs/re/effects.md, "The ring of poison"):
//! where he makes it, `cParticleSystem_ringofpoison` lies for 3 s (1008, `0x7AF550`): its burst of
//! sparks (`opensacred_rules::particles::ring_sparks`, by `puffs`) and a screen's quake of 30 at
//! its start, its green ring spreading over the ground for 0.75 s (`poison_ring`), its two twirls
//! turning on the ground and shrinking (`poison_twirls`), both added whole and untinted by the
//! night, and its light of 200 at it. The blast of his charge 1091 (1168, `FX_KAMIKAZE`,
//! "The Daemon's blast") is the same but for its ring's reach and its blue-white colours
//! (`blast_ring`, `blast_sparks`, `BLAST_TWIRL_COLOUR`).

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::prelude::*;
use opensacred_rules::particles::{self, poison_ring, poison_twirls};

use crate::frame::Playing;
use crate::fx::{Effect, Quads, empty, particle_texture, whole_material};
use crate::game::{AppState, Data};
use crate::{daynight, iso};

/// How far over the ground the ring and the twirls lie, in world units, so that the ground's own
/// faces do not cut them.
const GROUND_LIFT: f32 = 0.5;

/// A ring: its kind, its clock, its place on the ground, its lamp, and its parts' meshes, the
/// ring's and the twirls'.
#[derive(Component)]
struct Ring {
    kind: Kind,
    clock: f32,
    place: Vec3,
    lamp: Entity,
    parts: [Handle<Mesh>; 2],
}

/// The ring's and the twirls' materials, made as the first ring is; none where a texture is
/// missing.
#[derive(Resource, Default)]
struct Materials(Option<[Option<Handle<Effect>>; 2]>);

/// A ring to make at the place on the ground `at` (`making`, `blast`), of its kind.
#[derive(Message)]
pub struct Made {
    pub at: Vec3,
    pub kind: Kind,
}

/// A ring's kind: the ring of poison 1008, or the blast 1168 of its reach a second.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "PoisonRingKind")]
pub enum Kind {
    Poison,
    Blast(f32),
}

/// The rings' dice of their sparks.
#[derive(Resource)]
struct Rolls(opensacred_rules::spawning::Rng);

impl Default for Rolls {
    fn default() -> Self {
        Self(crate::seed::dice(0x3F0))
    }
}

/// Makes each ring asked for: its sparks, its quake, its lamp and its parts (`0x7AF840`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources as arguments"
)]
fn make(
    mut commands: Commands,
    mut made: MessageReader<Made>,
    mut rolls: ResMut<Rolls>,
    (data, assets, mut made_materials, mut materials, mut meshes): (
        Option<Res<Data>>,
        Res<AssetServer>,
        ResMut<Materials>,
        ResMut<Assets<Effect>>,
        ResMut<Assets<Mesh>>,
    ),
) {
    for &Made { at, kind } in made.read() {
        let parts_materials = ring_materials(
            &mut made_materials,
            data.as_deref(),
            &assets,
            &mut materials,
        );
        let sparks = match kind {
            Kind::Poison => particles::ring_sparks(&mut rolls.0),
            Kind::Blast(_) => particles::blast_sparks(&mut rolls.0),
        };
        crate::puffs::spawn(&mut commands, sparks, at, None);
        // The charge's blast's quake alone as he lands (docs/decisions/weather.md, "Daemon's
        // charge lands with its blast's quake alone").
        commands.queue(|world: &mut World| {
            if let Some(mut weather) = world.get_resource_mut::<crate::weather::Weather>() {
                weather.set(opensacred_rules::weather::Event::Quake(
                    particles::POISON_RING_QUAKE,
                ));
            }
        });
        spawn_ring(
            &mut commands,
            (parts_materials, &mut meshes),
            (kind, 0.0, at),
        );
    }
}

/// The ring's and the twirls' materials, made as the first ring is.
fn ring_materials(
    made: &mut Materials,
    data: Option<&Data>,
    assets: &AssetServer,
    materials: &mut Assets<Effect>,
) -> [Option<Handle<Effect>>; 2] {
    made.0
        .get_or_insert_with(|| {
            [
                particles::POISON_RING_TEXTURE,
                particles::POISON_TWIRL_TEXTURE,
            ]
            .map(|texture| {
                let image = data.and_then(|data| particle_texture(&data.0.assets, assets, texture));
                if image.is_none() {
                    warn!("poison rings: no texture {texture}; its part is not drawn");
                }
                image.map(|image| materials.add(whole_material(image)))
            })
        })
        .clone()
}

/// Makes a ring of `kind` at `at` on the ground, `clock` seconds on: its lamp and its parts.
fn spawn_ring(
    commands: &mut Commands,
    (parts_materials, meshes): ([Option<Handle<Effect>>; 2], &mut Assets<Mesh>),
    (kind, clock, at): (Kind, f32, Vec3),
) {
    let lamp = commands
        .spawn((
            Transform::from_translation(at.with_y(0.0)),
            daynight::Light(particles::POISON_RING_LIGHT),
            DespawnOnExit(AppState::InGame),
        ))
        .id();
    let parts = [meshes.add(empty()), meshes.add(empty())];
    let ring = commands
        .spawn((
            Transform::IDENTITY,
            Visibility::default(),
            DespawnOnExit(AppState::InGame),
        ))
        .id();
    for (mesh, material) in parts.iter().zip(parts_materials) {
        if let Some(material) = material {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                Transform::IDENTITY,
                NoFrustumCulling,
                RenderLayers::layer(iso::UNTINTED),
                ChildOf(ring),
            ));
        }
    }
    commands.entity(ring).insert(Ring {
        kind,
        clock,
        place: at,
        lamp,
        parts,
    });
    debug!("poison rings: {ring} at {:.0},{:.0}", at.x, at.z);
}

/// A ring as a save keeps it (#3812, the epic #3753): its kind, its clock and its place; a load
/// makes it again there, its sparks kept with the bursts.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "SavedPoisonRing")]
pub struct SavedRing {
    kind: Kind,
    clock: f32,
    place: Vec3,
}

/// The rings in `world` as a save keeps them (#3812).
pub(crate) fn saved(world: &mut World) -> Vec<SavedRing> {
    let mut rings = world.query::<&Ring>();
    rings
        .iter(world)
        .map(|ring| SavedRing {
            kind: ring.kind,
            clock: ring.clock,
            place: ring.place,
        })
        .collect()
}

/// Makes a loaded save's rings again (#3812).
pub(crate) fn again(world: &mut World, rings: Vec<SavedRing>) {
    if rings.is_empty() {
        return;
    }
    if let Err(e) = world.run_system_cached_with(rings_again, rings) {
        warn!("poison rings: the saved rings are not made: {e}");
    }
}

/// Makes the saved rings `rings` again ([`again`]).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments"
)]
fn rings_again(
    In(rings): In<Vec<SavedRing>>,
    mut commands: Commands,
    (data, assets, mut made, mut materials, mut meshes): (
        Option<Res<Data>>,
        Res<AssetServer>,
        ResMut<Materials>,
        ResMut<Assets<Effect>>,
        ResMut<Assets<Mesh>>,
    ),
) {
    let parts_materials = ring_materials(&mut made, data.as_deref(), &assets, &mut materials);
    for saved in rings {
        spawn_ring(
            &mut commands,
            (parts_materials.clone(), &mut meshes),
            (saved.kind, saved.clock, saved.place),
        );
    }
}

/// Runs each ring a frame on (`0x7AF550`, `0x7AF650`): its ring and its twirls by its clock; at
/// 3 s it goes, its lamp with it.
fn run(
    mut commands: Commands,
    time: Res<Time>,
    mut rings: Query<(Entity, &mut Ring)>,
    mut meshes: ResMut<Assets<Mesh>>,
    orders: crate::fx::Orders,
) {
    let s = iso::MODEL_SCALE;
    for (entity, mut ring) in &mut rings {
        ring.clock += time.delta_secs();
        if ring.clock >= particles::POISON_RING_LIVES {
            commands.entity(ring.lamp).despawn();
            commands.entity(entity).despawn();
            continue;
        }
        let ground = ring.place + Vec3::Y * GROUND_LIFT;
        let mut band = Quads::default();
        let band_at = match ring.kind {
            Kind::Poison => poison_ring(ring.clock),
            Kind::Blast(reach) => particles::blast_ring(ring.clock, reach),
        };
        let twirl = match ring.kind {
            Kind::Poison => particles::POISON_TWIRL_COLOUR,
            Kind::Blast(_) => particles::BLAST_TWIRL_COLOUR,
        };
        if let Some((inner, outer, colour)) = band_at {
            band.push_ring(
                ground,
                (inner * s, outer * s),
                particles::POISON_RING_SEGMENTS,
                colour,
            );
        }
        let mut twirls = Quads::default();
        for (half, angle) in poison_twirls(ring.clock).into_iter().flatten() {
            let (sin, cos) = angle.sin_cos();
            let corner = |x: f32, y: f32| {
                // The models' frame turned about its upright as `0x653790` turns it, its `x`
                // toward its `−y`.
                ground
                    + crate::bolt_looks::world([x * cos + y * sin, -x * sin + y * cos, 0.0]) * half
            };
            twirls.push_corners(
                [
                    corner(-1.0, -1.0),
                    corner(1.0, -1.0),
                    corner(1.0, 1.0),
                    corner(-1.0, 1.0),
                ],
                [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
                twirl,
            );
        }
        // At its object's place in the order, as the original draws the system (#2188).
        let order = orders.at(ring.place);
        for (handle, mut quads) in ring.parts.iter().zip([band, twirls]) {
            if let Some(mut mesh) = meshes.get_mut(handle) {
                quads.in_order(order, Vec3::ZERO);
                quads.into_mesh(&mut mesh);
            }
        }
    }
}

/// The Daemon's rings of poison.
pub struct PoisonRingsPlugin;

impl Plugin for PoisonRingsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Made>()
            .init_resource::<Materials>()
            .init_resource::<Rolls>()
            .add_systems(
                Update,
                (make, run)
                    .chain()
                    .in_set(Playing)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}
