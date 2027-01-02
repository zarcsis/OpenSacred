//! A trampling horse's floops (#2329; docs/re/horses.md, "Fighting from horseback"): as its trample
//! starts, the effect 24's adder makes an object 842 at the horse, of the sight 1077, standing at
//! the horse at each frame (`opensacred_rules::particles::HorseFloops`): red tongues spread flat on
//! the ground about its feet while the trample runs, added and untinted, as the Dwarf's mines'
//! sign spreads its blue ones (`mines`). Its light of 200 lights the night about the horse while
//! the floops are drawn (`daynight::Light`, #2909).

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::prelude::*;
use opensacred_rules::particles::{HorseFloops, MINE_SIGN_TEXTURE, SPARKS_LIGHT};

use crate::frame::{Playing, Unpaused};
use crate::fx::{Effect, Quads, empty, particle_material, particle_texture};
use crate::game::{AppState, Data};
use crate::spawning::Rng;
use crate::trample::Trampling;
use crate::{bolt_looks, iso};

/// The floops' dice.
#[derive(Resource)]
struct Dice(Rng);

impl Default for Dice {
    fn default() -> Self {
        Self(crate::seed::dice(0x1077))
    }
}

/// The tongues' material, made at the first floops, none where its texture is missing.
#[derive(Resource, Default)]
struct Looks(Option<Option<Handle<Effect>>>);

/// A horse's floops, on an entity riding with it: its horse, its system and the mesh its tongues
/// go into.
#[derive(Component)]
struct Floops {
    horse: Entity,
    look: HorseFloops,
    mesh: Handle<Mesh>,
}

/// A horse's floops as a save keeps them (#3775): their horse by its name and their look; a load
/// gives them to the horse, whose trample its doing gives back, and they go on as they went.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedFloops {
    #[serde(with = "crate::names::required")]
    horse: Entity,
    look: HorseFloops,
}

impl bevy::ecs::entity::MapEntities for SavedFloops {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.horse = mapper.get_mapped(self.horse);
    }
}

/// The floops in `world` as a save keeps them (#3775).
pub(crate) fn saved(world: &mut World) -> Vec<SavedFloops> {
    let mut floops = world.query::<&Floops>();
    floops
        .iter(world)
        .map(|floops| SavedFloops {
            horse: floops.horse,
            look: floops.look.clone(),
        })
        .collect()
}

/// Gives a loaded save's floops to their horses (#3775).
pub(crate) fn again(world: &mut World, floops: Vec<SavedFloops>) {
    for saved in floops {
        let Some(horse) = crate::names::found(Some(saved.horse)) else {
            continue;
        };
        if let Ok(mut horse) = world.get_entity_mut(horse) {
            horse.insert(crate::fx::Resumes(saved.look));
        }
    }
}

/// Gives each horse whose trample starts its floops, following its place and layer without taking
/// its turn.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries and resources as arguments, grouped"
)]
fn start(
    mut commands: Commands,
    horses: Query<
        (
            Entity,
            Option<&GlobalTransform>,
            Option<&Transform>,
            Option<&crate::fx::Resumes<HorseFloops>>,
        ),
        Added<Trampling>,
    >,
    (data, assets, mut looks): (Option<Res<Data>>, Res<AssetServer>, ResMut<Looks>),
    (mut effects, mut meshes): (ResMut<Assets<Effect>>, ResMut<Assets<Mesh>>),
) {
    for (horse, global, local, resumed) in &horses {
        let material = looks
            .0
            .get_or_insert_with(|| {
                let image = data
                    .as_deref()
                    .and_then(|data| particle_texture(&data.0.assets, &assets, MINE_SIGN_TEXTURE));
                if image.is_none() {
                    warn!("floops: no texture {MINE_SIGN_TEXTURE}; the floops are not drawn");
                }
                image.map(|image| effects.add(particle_material(image, AlphaMode::Add)))
            })
            .clone();
        let at = global
            .map(GlobalTransform::translation)
            .or_else(|| local.map(|at| at.translation))
            .unwrap_or(Vec3::ZERO);
        let mesh = meshes.add(empty());
        let mut floops = commands.spawn((
            Transform::from_translation(at),
            Visibility::default(),
            Floops {
                horse,
                // Loaded floops go on as they went (#3775).
                look: resumed
                    .map_or_else(HorseFloops::new, |crate::fx::Resumes(look)| look.clone()),
                mesh: mesh.clone(),
            },
            // Its light, a source of the night's while it is drawn (`+0x9C`).
            crate::daynight::Light(SPARKS_LIGHT),
            DespawnOnExit(AppState::InGame),
        ));
        if let Some(material) = material {
            floops.with_child((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::IDENTITY,
                NoFrustumCulling,
                RenderLayers::layer(iso::UNTINTED),
            ));
        }
        let id = floops.id();
        crate::buildings::follow_layer(&mut commands, id, vec![horse]);
    }
}

/// Runs each horse's floops a frame on (`0x78EA70`, `0x78ED70`): its tongues lie flat on the
/// ground, each standing on its foot on the circle and pointing out by its turn; new ones come
/// while the horse tramples, and the floops go once the last tongue dies.
fn run(
    mut commands: Commands,
    time: Res<Time>,
    tramplers: Query<(), With<Trampling>>,
    places: Query<&GlobalTransform, Without<Floops>>,
    mut floops: Query<(Entity, &mut Floops, &mut Transform)>,
    (mut dice, mut meshes, orders): (ResMut<Dice>, ResMut<Assets<Mesh>>, crate::fx::Orders),
) {
    let dt = time.delta_secs().min(0.1);
    let ramp = HorseFloops::ramp();
    let lift = Vec3::Y * crate::iso::GROUND_LIFT;
    for (entity, mut floops, mut transform) in &mut floops {
        let horse = floops.horse;
        if let Ok(place) = places.get(horse) {
            transform.translation = place.translation();
        }
        let on = tramplers.contains(horse);
        let Floops { look, mesh, .. } = &mut *floops;
        look.update(dt, on, &mut dice.0);
        if !on && look.system.particles.is_empty() {
            commands.entity(entity).despawn();
            continue;
        }
        let mut quads = Quads::default();
        for tongue in &look.system.particles {
            let (sin, cos) = tongue.angle.sin_cos();
            let [x, y, _] = tongue.place;
            let size = tongue.size;
            let at = |across: f32, out: f32| {
                bolt_looks::world([
                    x + cos * across + sin * out,
                    y - sin * across + cos * out,
                    0.0,
                ]) + lift
            };
            quads.push_corners(
                [
                    at(-size, 0.0),
                    at(size, 0.0),
                    at(size, 2.0 * size),
                    at(-size, 2.0 * size),
                ],
                [Vec2::Y, Vec2::ONE, Vec2::X, Vec2::ZERO],
                ramp.at(tongue.life),
            );
        }
        let origin = transform.translation;
        if let Some(mut mesh) = meshes.get_mut(&*mesh) {
            quads.in_order(orders.borne_by(horse).or_else(|| orders.at(origin)), origin);
            quads.into_mesh(&mut mesh);
        }
    }
}

/// The horses' floops.
pub struct FloopsPlugin;

impl Plugin for FloopsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dice>()
            .init_resource::<Looks>()
            .add_systems(
                Update,
                (start, run)
                    .chain()
                    .in_set(Playing)
                    .in_set(Unpaused)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::tests::{looks_app, quads_of, tick};

    #[test]
    fn run_orders_floops_by_horse_without_inheriting_horse_turn() {
        // #7353: `floops::run` orders tongues with `orders.borne_by(horse)` without rotating by
        // the horse's facing.
        let back = -iso::forward();
        let looked = iso::ground(10.0, 10.0);
        let at = iso::ground(22.7, 13.6);
        let anchor = iso::ground(30.5, 13.5).extend(crate::models::PLACE);
        let mut app = looks_app();
        app.init_resource::<Dice>().init_resource::<Looks>();
        let world = app.world_mut();
        world.spawn((
            Camera3d::default(),
            GlobalTransform::from_translation(looked - iso::forward() * iso::DISTANCE),
        ));
        let slot = world
            .resource_mut::<crate::models::Anchors>()
            .set_test_slot(anchor, Vec4::ZERO);
        let _horse = world
            .spawn((
                Transform::from_translation(at).with_rotation(iso::model_turn(1.2)),
                GlobalTransform::from(
                    Transform::from_translation(at).with_rotation(iso::model_turn(1.2)),
                ),
                crate::models::Ordered::with_slot(slot),
                Trampling::for_test(),
            ))
            .id();
        world.run_system_cached(start).unwrap();
        let (floops_entity, rotation, mesh) = {
            let mut q = world.query::<(Entity, &Transform, &Floops)>();
            let (e, t, f) = q.single(world).expect("Floops");
            (e, t.rotation, f.mesh.clone())
        };
        assert_eq!(rotation, Quat::IDENTITY);
        assert!(world.get::<ChildOf>(floops_entity).is_none());

        tick(world, 0.05);
        world.run_system_cached(run).unwrap();
        let quads = quads_of(world, &mesh);
        assert!(!quads.is_empty());
        let un_clamped = (at - looked).dot(back);
        let depth = (at + quads[0].0[0] - looked).dot(back);
        assert!(
            depth > un_clamped + 100.0,
            "expected floops to take horse upper-floor clamp ({depth} vs {un_clamped})"
        );
    }
}
