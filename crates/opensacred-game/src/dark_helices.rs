//! The Dark Elf's casts' helices (#1092; docs/re/effects.md, "The Dark Elf's casts"): as the clip
//! of his testosterone (1047) or his adrenaline (1048) starts, `cParticleSystem_dark_sm_cast` (865)
//! goes with his root, and 3 s on a coil of `FX_HELIX01` of radius 20 winds up from it, red for
//! the testosterone and yellow for the adrenaline, spinning and stretching as it rises, fading in
//! and out over 1.67 s, added by its alpha, untinted by the night and drawn after his model at
//! its own depths from his root, as the original draws the system after the creature it follows,
//! depth tested (`fx::Orders::borne_by`) (`opensacred_rules::particles::DarkHelix`). Its
//! `DELF_CAST` is `art_sounds`'.

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers, VisibilitySystems};
use bevy::prelude::*;
use opensacred_rules::particles::{DarkHelix, HELIX_TEXTURE};

use crate::frame::{Playing as Running, Unpaused};
use crate::fx::{
    BoneMesh, BoneMeshes, Effect, LaidApart, Orders, Quads, empty, particle_material,
    particle_texture,
};
use crate::game::{AppState, Data};
use crate::iso;
use crate::making::{Making, Playing};
use crate::spawning::Rng;

/// The helices' dice, for their first steps' angles (`rand()`).
#[derive(Resource)]
struct Dice(Rng);

impl Default for Dice {
    fn default() -> Self {
        Self(crate::seed::dice(0x865))
    }
}

/// The helices' material, made as the first asks, `None` within where its texture is missing:
/// added by its alpha (`SRCALPHA`, `ONE`).
#[derive(Resource, Default)]
struct Looks(Option<Option<Handle<Effect>>>);

/// A helix that shows: its Dark Elf, its look and its mesh.
#[derive(Component)]
struct Helix {
    caster: Entity,
    look: DarkHelix,
    mesh: Handle<Mesh>,
}

/// A saved helix waiting to spawn on its caster without waiting for `Added<Playing>` (#7343).
#[derive(Component)]
struct Unmade {
    caster: Entity,
    look: DarkHelix,
}

/// Marks a caster whose saved helix was queued on load while `Playing` was also restored, so
/// [`start`] does not spawn a duplicate on the first frame.
#[derive(Component)]
struct JustResumed;

/// A helix as a save keeps it (#3776): its caster by its name and its look; a load gives it to
/// its caster immediately on the next frame, whether or not its clip is still playing.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedHelix {
    #[serde(with = "crate::names::required")]
    caster: Entity,
    look: DarkHelix,
}

impl bevy::ecs::entity::MapEntities for SavedHelix {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.caster = mapper.get_mapped(self.caster);
    }
}

/// The helices in `world` as a save keeps them (#3776).
pub(crate) fn saved(world: &mut World) -> Vec<SavedHelix> {
    let mut helices = world.query::<&Helix>();
    helices
        .iter(world)
        .map(|helix| SavedHelix {
            caster: helix.caster,
            look: helix.look,
        })
        .collect()
}

/// Resumes a loaded save's helices on their casters (#3776, #7343) without waiting for
/// `Added<Playing>`.
pub(crate) fn again(world: &mut World, helices: Vec<SavedHelix>) {
    let any_playing = world.query::<&Playing>().iter(world).next().is_some();
    for saved in helices {
        let Some(caster) = crate::names::found(Some(saved.caster)) else {
            continue;
        };
        if world.get_entity(caster).is_err() {
            continue;
        }
        world.spawn((
            Unmade {
                caster,
                look: saved.look,
            },
            DespawnOnExit(AppState::InGame),
        ));
        if any_playing && let Ok(mut caster) = world.get_entity_mut(caster) {
            caster.insert(JustResumed);
        }
    }
}

/// Spawns one helix entity for `caster` at `place` with `look`.
fn spawn_helix(
    commands: &mut Commands,
    (caster, place, look): (Entity, Vec3, DarkHelix),
    (data, assets, looks): (Option<&Data>, &AssetServer, &mut Looks),
    (effects, meshes): (&mut Assets<Effect>, &mut Assets<Mesh>),
) {
    let material = looks
        .0
        .get_or_insert_with(|| {
            let image =
                data.and_then(|data| particle_texture(&data.0.assets, assets, HELIX_TEXTURE));
            if image.is_none() {
                warn!("dark helices: no texture {HELIX_TEXTURE}; the helices are not drawn");
            }
            image.map(|image| effects.add(particle_material(image, AlphaMode::Add)))
        })
        .clone();
    let mesh = meshes.add(empty());
    let mut helix = commands.spawn((
        Transform::from_translation(place),
        Visibility::default(),
        DespawnOnExit(AppState::InGame),
    ));
    if let Some(material) = material {
        helix.with_child((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material),
            Transform::IDENTITY,
            NoFrustumCulling,
            RenderLayers::layer(iso::UNTINTED),
            BoneMesh,
        ));
    }
    helix.insert(Helix { caster, look, mesh });
}

/// Spawns loaded helices queued by [`again`] immediately on their casters.
fn resume(
    mut commands: Commands,
    unmade: Query<(Entity, &Unmade)>,
    places: Query<&GlobalTransform>,
    (data, assets, mut looks): (Option<Res<Data>>, Res<AssetServer>, ResMut<Looks>),
    (mut effects, mut meshes): (ResMut<Assets<Effect>>, ResMut<Assets<Mesh>>),
) {
    for (entity, unmade) in &unmade {
        commands.entity(entity).despawn();
        let Ok(at) = places.get(unmade.caster) else {
            continue;
        };
        spawn_helix(
            &mut commands,
            (unmade.caster, at.translation(), unmade.look),
            (data.as_deref(), &assets, &mut looks),
            (&mut effects, &mut meshes),
        );
    }
}

/// Makes the helix of each testosterone and adrenaline whose clip starts (`0x50A986`, `0x50AA4A`:
/// the event `0x58` at his root).
fn start(
    mut commands: Commands,
    started: Query<(Entity, &Making, &GlobalTransform, Has<JustResumed>), Added<Playing>>,
    resumed: Query<Entity, With<JustResumed>>,
    (data, assets, mut looks, mut dice): (
        Option<Res<Data>>,
        Res<AssetServer>,
        ResMut<Looks>,
        ResMut<Dice>,
    ),
    (mut effects, mut meshes): (ResMut<Assets<Effect>>, ResMut<Assets<Mesh>>),
) {
    for (caster, making, at, skip) in &started {
        if skip {
            continue;
        }
        let roll = dice.0.unit();
        let Some(look) = DarkHelix::new(making.art, roll * std::f32::consts::TAU) else {
            continue;
        };
        spawn_helix(
            &mut commands,
            (caster, at.translation(), look),
            (data.as_deref(), &assets, &mut looks),
            (&mut effects, &mut meshes),
        );
    }
    for entity in &resumed {
        commands.entity(entity).remove::<JustResumed>();
    }
}

/// Runs each helix a frame on (`0x793E50`) and draws it (`0x793FD0`, `0x762C30`): at its Dark
/// Elf's root, its two ribbons in its colour once it shows; it goes once its phase is done, or
/// with him.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments"
)]
fn run(
    mut commands: Commands,
    time: Res<Time>,
    mut helices: Query<
        (
            Entity,
            &mut Helix,
            (&mut Transform, &mut GlobalTransform),
            Option<&Children>,
        ),
        LaidApart,
    >,
    places: Query<&GlobalTransform, (Without<Helix>, Without<BoneMesh>)>,
    (mut meshes, orders, mut laid): (ResMut<Assets<Mesh>>, Orders, BoneMeshes),
) {
    let dt = time.delta_secs();
    for (entity, mut helix, (mut transform, mut global), parts) in &mut helices {
        let Ok(root) = places.get(helix.caster).map(GlobalTransform::translation) else {
            commands.entity(entity).despawn();
            continue;
        };
        helix.look.update(dt);
        if helix.look.done() {
            commands.entity(entity).despawn();
            continue;
        }
        crate::fx::lay(root, (&mut transform, &mut global), parts, &mut laid);
        let mut quads = Quads::default();
        if helix.look.shows() {
            crate::beacons::ribbon_quads(&mut quads, &helix.look.ribbons(), helix.look.colour());
        }
        if let Some(mut mesh) = meshes.get_mut(&helix.mesh) {
            quads.in_order(orders.borne_by(helix.caster), root);
            quads.into_mesh(&mut mesh);
        }
    }
}

/// The Dark Elf's casts' helices.
pub struct DarkHelicesPlugin;

impl Plugin for DarkHelicesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Looks>()
            .init_resource::<Dice>()
            .add_systems(
                Update,
                (resume, start)
                    .chain()
                    .in_set(Running)
                    .in_set(Unpaused)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                PostUpdate,
                run.after(TransformSystems::Propagate)
                    .before(VisibilitySystems::VisibilityPropagate)
                    .in_set(Running)
                    .in_set(Unpaused)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_helix_resumes_without_playing_and_later_cast_starts_fresh() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Effect>()
            .init_asset::<Mesh>()
            .init_resource::<Looks>()
            .init_resource::<Dice>()
            .add_systems(Update, (resume, start).chain());

        let caster = app
            .world_mut()
            .spawn((
                Transform::from_xyz(5.0, 0.0, 7.0),
                GlobalTransform::from_translation(Vec3::new(5.0, 0.0, 7.0)),
            ))
            .id();
        let mut look = DarkHelix::new(1047, 1.0).expect("testosterone helix");
        look.update(1.5);
        app.world_mut().spawn(Helix {
            caster,
            look,
            mesh: Handle::default(),
        });
        let kept = saved(app.world_mut());
        assert_eq!(kept.len(), 1);
        for entity in app
            .world_mut()
            .query_filtered::<Entity, With<Helix>>()
            .iter(app.world())
            .collect::<Vec<_>>()
        {
            app.world_mut().entity_mut(entity).despawn();
        }

        // Reload into a world with no `Playing` component: helix must resume on the very next update.
        again(app.world_mut(), kept);
        app.update();
        let resumed: Vec<_> = app
            .world_mut()
            .query::<&Helix>()
            .iter(app.world())
            .map(|h| (h.caster, h.look))
            .collect();
        assert_eq!(resumed, vec![(caster, look)]);

        // A later cast of 1048 (adrenaline) starts fresh rather than being hijacked by stale state.
        app.world_mut().entity_mut(caster).insert((
            Making {
                art: 1048,
                target: caster,
                point: None,
                level: None,
            },
            Playing::stand_in(caster),
        ));
        app.update();
        let all: Vec<_> = app
            .world_mut()
            .query::<&Helix>()
            .iter(app.world())
            .map(|h| h.look)
            .collect();
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|l| *l != look));
    }
}
