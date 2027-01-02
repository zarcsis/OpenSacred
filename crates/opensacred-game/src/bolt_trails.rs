//! The looks of the Mage's whirlwind and of the fire bolt (#1092; docs/re/effects.md, "The
//! whirlwind and the fire bolt"): the whirlwind's (831, `cParticleSystem_windstrike`) dust left
//! in the world along its way in the colour of the ground under its caster, laid over by the
//! alpha of its life and untinted by the night; the fire bolt's (922,
//! `cParticleSystem_shaddar_magic`) green smoke riding with it, added and untinted by the night
//! (`opensacred_rules::particles::BoltTrail`). A whirlwind that a cell stops vanishes at once, one
//! flown out its time leaves its dust to settle; a fire bolt's smoke fades where it ends.

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::prelude::*;
use opensacred_rules::particles::{self, BoltTrail, TrailKind, argb};

use crate::bolt_looks::{models, world};
use crate::frame::{Playing, Unpaused};
use crate::fx::{Effect, Quads, empty, particle_material, particle_texture};
use crate::game::{AppState, Data};
use crate::iso;
use crate::spawning::Rng;
use crate::terrain::Heights;

/// A bolt's trail, which takes its look ([`show`]).
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Trail(pub(crate) TrailKind);

/// The trails' dice.
#[derive(Resource)]
struct Dice(Rng);

impl Default for Dice {
    fn default() -> Self {
        Self(crate::seed::dice(0x33F))
    }
}

/// The trails' materials by their kind, each made at its first trail; none where its texture is
/// missing.
#[derive(Resource, Default)]
struct Looks {
    dust: Option<Option<Handle<Effect>>>,
    smoke: Option<Option<Handle<Effect>>>,
}

/// A trail's look, which outlives its bolt while its particles live: its bolt while it flies,
/// its particles, its bolt's place, its mesh, and (for the fire bolt 922) its world light child.
#[derive(Component)]
struct Shown {
    bolt: Option<Entity>,
    trail: BoltTrail,
    place: Vec3,
    mesh: Handle<Mesh>,
    lamp: Option<Entity>,
}

/// A trail as a save keeps it (#3774): its particles, its place, and
/// whether its bolt still flies; a load gives a flying bolt's trail to its bolt made again
/// (`bolts::SavedBolt`), and makes one that outlives its bolt again on its own.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedTrail {
    trail: BoltTrail,
    place: Vec3,
    flies: bool,
}

/// The trails in `world` as a save keeps them (#3774): of each flying bolt by its entity, and
/// those that outlive their bolts.
pub(crate) fn saved(world: &mut World) -> (Vec<(Entity, SavedTrail)>, Vec<SavedTrail>) {
    let mut shown = world.query::<&Shown>();
    let mut flying = Vec::new();
    let mut alone = Vec::new();
    for shown in shown.iter(world) {
        let kept = SavedTrail {
            trail: shown.trail.clone(),
            place: shown.place,
            flies: shown.bolt.is_some(),
        };
        match shown.bolt {
            Some(bolt) => flying.push((bolt, kept)),
            None => alone.push(kept),
        }
    }
    (flying, alone)
}

/// Makes a loaded save's trails that outlive their bolts again (#3774), each on its own.
pub(crate) fn again(world: &mut World, trails: Vec<SavedTrail>) {
    for saved in trails {
        world.spawn((
            Trail(saved.trail.kind),
            Transform::from_translation(saved.place),
            crate::fx::Resumes(saved),
            DespawnOnExit(AppState::InGame),
        ));
    }
}

/// Gives each new trail its look (`0x789E10`, `0x78A170`; `0x7AA980`, `0x7AAC20`): the
/// whirlwind's dust takes the colour of the ground where it leaves (`0x52507C`, `0x41BA00`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments"
)]
fn show(
    mut commands: Commands,
    trails: Query<
        (
            Entity,
            &Trail,
            &Transform,
            Option<&crate::fx::Resumes<SavedTrail>>,
        ),
        Added<Trail>,
    >,
    heights: Res<Heights>,
    (data, assets, mut looks): (Option<Res<Data>>, Res<AssetServer>, ResMut<Looks>),
    (mut effects, mut meshes): (ResMut<Assets<Effect>>, ResMut<Assets<Mesh>>),
) {
    for (entity, trail, place, resumed) in &trails {
        // A loaded trail goes on as it went, one that outlived its bolt on its own (#3774).
        let resumed = resumed.map(|crate::fx::Resumes(saved)| saved);
        let alone = resumed.is_some_and(|saved| !saved.flies);
        let (made, texture, alpha_mode) = match trail.0 {
            TrailKind::Windstrike => (
                &mut looks.dust,
                particles::WINDSTRIKE_TEXTURE,
                AlphaMode::Blend,
            ),
            TrailKind::Shaddar => (&mut looks.smoke, particles::SHADDAR_TEXTURE, AlphaMode::Add),
        };
        let material = made
            .get_or_insert_with(|| {
                let image = data
                    .as_deref()
                    .and_then(|data| particle_texture(&data.0.assets, &assets, texture));
                if image.is_none() {
                    warn!("bolt trails: no texture {texture}; its trails are not drawn");
                }
                image.map(|image| effects.add(particle_material(image, alpha_mode)))
            })
            .clone();
        let at = place.translation;
        let colour = argb(
            heights
                .nature(at.x, at.z)
                .and_then(|nature| particles::GROUND_COLOURS.get(usize::from(nature)))
                .copied()
                .unwrap_or(particles::NO_GROUND_COLOUR),
        );
        let mesh = meshes.add(empty());
        let mut shown = commands.spawn((
            Transform::IDENTITY,
            Visibility::default(),
            // Its bolt's floor while it flies, and the last after.
            crate::buildings::OnLayer::of(entity),
            DespawnOnExit(AppState::InGame),
        ));
        if let Some(material) = material {
            let drawn = (
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                Transform::IDENTITY,
                NoFrustumCulling,
            );
            // Both untinted by the night: the dust's flag `0x40` tints none of its own colours of
            // `0x20` (docs/re/effects.md, "The classes' alphas", #4278).
            shown.with_child((drawn, RenderLayers::layer(iso::UNTINTED)));
        }
        // The fire bolt's world light (200, `0x7AAC20`) and Direct3D light (`0x7AA980`,
        // `0x7AAB90`), active while it flies and while its fading puffs outlive it (including an
        // `Alone` save reload).
        let lamp = matches!(trail.0, TrailKind::Shaddar).then(|| {
            let light = shown
                .commands()
                .spawn((
                    Transform::from_translation(
                        resumed.map_or(at, |saved| saved.place).with_y(0.0),
                    ),
                    Visibility::default(),
                    crate::daynight::Light(particles::SHADDAR_LIGHT),
                ))
                .id();
            shown.add_child(light);
            let owner = shown.id();
            shown.commands().spawn(crate::fx_lights::light(
                crate::fx_lights::FIRE,
                crate::fx_lights::LOW,
                resumed.map_or(at, |saved| saved.place),
                owner,
                ((!alone).then_some(entity), Vec3::ZERO),
            ));
            light
        });
        let [r, g, b, _] = colour;
        shown.insert(Shown {
            bolt: (!alone).then_some(entity),
            trail: resumed.map_or_else(
                || BoltTrail::new(trail.0).with_ground([r, g, b]),
                |saved| saved.trail.clone(),
            ),
            place: resumed.map_or(at, |saved| saved.place),
            mesh,
            lamp,
        });
        if alone {
            commands.entity(entity).despawn();
        } else {
            commands
                .entity(entity)
                .remove::<crate::fx::Resumes<SavedTrail>>();
        }
    }
}

/// Filter selecting child world-light transforms disjoint from flying [`Trail`] bolts.
type LampFilter = (With<crate::daynight::Light>, Without<Trail>);

/// Runs each trail a frame on (`0x789EA0`, `0x789F50`; `0x7AAA60`, `0x7AAB90`): its particles
/// along its bolt's way, its end with its bolt's, and its own end with its last particle.
fn blow(
    mut commands: Commands,
    time: Res<Time>,
    mut shown: Query<(Entity, &mut Shown)>,
    (bolts, mut lamps): (
        Query<&Transform, With<Trail>>,
        Query<&mut Transform, LampFilter>,
    ),
    mut ends: MessageReader<crate::bolt_looks::Ended>,
    (mut dice, mut meshes, orders): (ResMut<Dice>, ResMut<Assets<Mesh>>, crate::fx::Orders),
) {
    let dt = time.delta_secs().min(0.1);
    let s = iso::MODEL_SCALE;
    let ramp = BoltTrail::ramp();
    let ended: Vec<crate::bolt_looks::Ended> = ends.read().copied().collect();
    for (entity, mut look) in &mut shown {
        let look = &mut *look;
        if let Some(bolt) = look.bolt {
            if let Some(end) = ended.iter().find(|end| end.bolt == bolt) {
                look.bolt = None;
                look.place = end.at;
                // A cell that stops a whirlwind ends its dust at once (`+0x74`'s bit `0x2`); a
                // fire bolt's hit or a cell that stops it bursts its last puff, its 2 s run out
                // none (`0x7AAAC0`, #3457), while `at_once` clears either without bursting.
                let at_once = end.at_once
                    || (look.trail.kind == TrailKind::Windstrike
                        && !end.timed
                        && end.hit.is_none());
                debug!(
                    "bolt trails: {bolt} ends, at once {at_once}, timed {}",
                    end.timed
                );
                look.trail.end(at_once, end.timed, &mut dice.0);
            } else if let Ok(place) = bolts.get(bolt) {
                look.place = place.translation;
            } else {
                look.bolt = None;
                debug!("bolt trails: {bolt} gone without Ended, timed true");
                look.trail.end(false, true, &mut dice.0);
            }
        }
        if let Some(lamp) = look.lamp
            && let Ok(mut at) = lamps.get_mut(lamp)
        {
            at.translation = look.place.with_y(0.0);
        }
        look.trail.update(dt, models(look.place), &mut dice.0);
        if look.trail.done() {
            commands.entity(entity).despawn();
            continue;
        }
        let mut quads = Quads::default();
        for particle in &look.trail.system.particles {
            match look.trail.kind {
                // Its own colour, rolled about the ground's (#3155), at the alpha of its life
                // (the flags `0x64`), the grid 1.
                TrailKind::Windstrike => {
                    let [r, g, b] = particle.colour;
                    quads.push(
                        world(particle.place),
                        particle.size * s,
                        particle.angle,
                        (Vec2::ZERO, 1.0),
                        [r, g, b, particle.life / 255.0],
                    );
                }
                // The ramp's colour, riding with its bolt (the flags `0x10D`, the system flag 2),
                // the first frame of the grid 2.
                TrailKind::Shaddar => quads.push(
                    look.place + world(particle.place),
                    particle.size * s,
                    particle.angle,
                    (Vec2::ZERO, 0.5),
                    ramp.at(particle.life),
                ),
            }
        }
        if let Some(mut mesh) = meshes.get_mut(&look.mesh) {
            // At its place in the order as it flies, which a moving object heads in its cell (#2188).
            quads.in_order(orders.at(look.place), Vec3::ZERO);
            quads.into_mesh(&mut mesh);
        }
    }
}

/// The whirlwinds' and the fire bolts' looks.
pub struct BoltTrailsPlugin;

impl Plugin for BoltTrailsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dice>()
            .init_resource::<Looks>()
            .add_systems(
                Update,
                (show, blow)
                    .chain()
                    .after(crate::bolts::Flown)
                    .in_set(Playing)
                    .in_set(Unpaused)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaddar_magic_spawns_world_light_200_and_alone_reload_keeps_d3d_light() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Effect>()
            .init_asset::<Mesh>()
            .init_resource::<Heights>()
            .init_resource::<Looks>()
            .add_systems(Update, show);
        // Flying fire bolt 922.
        app.world_mut().spawn((
            Trail(TrailKind::Shaddar),
            Transform::from_xyz(10.0, 5.0, 20.0),
        ));
        // Reloaded `Alone` fire bolt 922 (`flies: false`).
        let mut fading = BoltTrail::new(TrailKind::Shaddar);
        fading.update(0.05, [0.0; 3], &mut crate::seed::dice(1));
        app.world_mut().spawn((
            Trail(TrailKind::Shaddar),
            Transform::from_xyz(30.0, 5.0, 40.0),
            crate::fx::Resumes(SavedTrail {
                trail: fading,
                place: Vec3::new(30.0, 5.0, 40.0),
                flies: false,
            }),
        ));
        app.update();

        let world_lights: Vec<(f32, bool)> = app
            .world_mut()
            .query::<(&crate::daynight::Light, Has<Visibility>)>()
            .iter(app.world())
            .map(|(light, has_vis)| (light.0, has_vis))
            .collect();
        assert_eq!(
            world_lights,
            vec![
                (particles::SHADDAR_LIGHT, true),
                (particles::SHADDAR_LIGHT, true),
            ]
        );
        let d3d_lights: Vec<Option<Entity>> = app
            .world_mut()
            .query::<&crate::fx_lights::FxLight>()
            .iter(app.world())
            .map(|light| light.follows)
            .collect();
        assert_eq!(d3d_lights.len(), 2);
        assert!(d3d_lights.iter().any(Option::is_some));
        assert!(d3d_lights.iter().any(Option::is_none));
    }

    #[test]
    fn shaddar_wall_stop_bursts_while_at_once_clears_immediately() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<bevy::render::storage::ShaderBuffer>>()
            .init_resource::<crate::models::Anchors>()
            .init_resource::<Dice>()
            .add_message::<crate::bolt_looks::Ended>()
            .add_systems(Update, blow);

        let spawn_pair = |app: &mut App| {
            let bolt = app
                .world_mut()
                .spawn((Trail(TrailKind::Shaddar), Transform::default()))
                .id();
            let mut trail = BoltTrail::new(TrailKind::Shaddar);
            let mut dice = crate::seed::dice(1);
            for _ in 0..3 {
                trail.update(0.05, [0.0; 3], &mut dice);
            }
            let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(empty());
            let shown = app
                .world_mut()
                .spawn(Shown {
                    bolt: Some(bolt),
                    trail,
                    place: Vec3::ZERO,
                    mesh,
                    lamp: None,
                })
                .id();
            (bolt, shown)
        };

        let (wall_bolt, wall_shown) = spawn_pair(&mut app);
        let (under_bolt, under_shown) = spawn_pair(&mut app);
        let wall_before = app
            .world()
            .get::<Shown>(wall_shown)
            .unwrap()
            .trail
            .system
            .particles
            .len();

        // Wall-stopped 922 (`at_once: false, timed: false, hit: None`) bursts 1 last puff.
        app.world_mut().write_message(crate::bolt_looks::Ended {
            bolt: wall_bolt,
            at: Vec3::ZERO,
            hit: None,
            timed: false,
            at_once: false,
        });
        // Underground/unloaded 922 (`at_once: true`) clears immediately and despawns.
        app.world_mut().write_message(crate::bolt_looks::Ended {
            bolt: under_bolt,
            at: Vec3::ZERO,
            hit: None,
            timed: false,
            at_once: true,
        });
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(0.01));
        app.update();

        let wall = app
            .world()
            .get::<Shown>(wall_shown)
            .expect("wall-stopped 922 fades instead of despawning immediately");
        assert_eq!(wall.trail.system.particles.len(), wall_before + 1);
        assert!(
            app.world().get_entity(under_shown).is_err(),
            "at_once 922 must clear and despawn immediately"
        );
    }
}
