//! The Dwarf's guns' sights at his cannon's muzzle, the bone `canon_fx01` of his back's cannon
//! (#1092; docs/re/effects.md, "The Dwarf's guns' fires"): his flamethrower's (1016) flames
//! streaming 200 a second along the muzzle's axis, re-aimed each frame, for `3.25/r` s, their
//! dark smoke laid over by its alpha and their fire added, then a thin smoke rising until
//! `6.25/r`; his cannon's flash (1017) and his mortar's (1018), placed once at the muzzle, smoke,
//! sparks drawn back, fire and streaks shot along it, for `0.18/r` and 0.15 s
//! (`opensacred_rules::particles::DwarfFireSight`). Each lights the models (1, 0.8, 0.4) at the
//! muzzle while it fires; none is tinted by the night. The flamethrower's flames lie at the
//! Dwarf's place, each quad at its own depth from his root, as their system follows him
//! (`fx::Orders::borne_by`, #3458), the shots' at their muzzle's place, where their objects were
//! placed, in the original's order of drawing (`fx::Orders`, #2220).

use std::collections::HashMap;

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers, VisibilitySystems};
use bevy::prelude::*;
use opensacred_rules::particles::{DWARF_SMOKE_TEXTURE, DwarfFire, DwarfFireSight, Particle, Ramp};

use crate::bolt_looks::{models, world};
use crate::frame::{Playing, Unpaused};
use crate::fx::{
    Effect, LaidApart, Orders, Quads, empty, mixed_material, particle_material, particle_texture,
};
use crate::game::{AppState, Data};
use crate::iso;
use crate::spawning::Rng;

/// The Dwarf's cannon's muzzle (46), else his right hand
/// (docs/decisions/drawing.md, "Sights fall back to the neck and the hands").
const MUZZLE: [&str; 2] = ["canon_fx01", "Bip01 R Hand"];

/// A sight that fires: its shooter, its look, its muzzle's point and axis in the models' frame
/// (the shots' fixed at their first frame), the meshes of its mixed smoke/fire and the
/// flamethrower's last smoke, and its light while it shines.
#[derive(Component)]
struct Firing {
    shooter: Entity,
    look: DwarfFireSight,
    muzzle: Option<([f32; 3], [f32; 3])>,
    meshes: [Handle<Mesh>; 2],
    light: Option<Entity>,
}

/// A Dwarf's gun's sight as a save keeps it (#3777): its shooter by its name, its look and its
/// fixed muzzle point and axis where placed; a load makes it again, going on as it went.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "SavedGunSight")]
pub struct SavedSight {
    #[serde(with = "crate::names::required")]
    shooter: Entity,
    look: DwarfFireSight,
    /// Fixed muzzle point and unit axis in the models' frame once placed (`0x40`), none in older
    /// saves.
    #[serde(default)]
    muzzle: Option<([f32; 3], [f32; 3])>,
}

impl bevy::ecs::entity::MapEntities for SavedSight {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.shooter = mapper.get_mapped(self.shooter);
    }
}

/// The sights in `world` as a save keeps them (#3777).
pub(crate) fn saved(world: &mut World) -> Vec<SavedSight> {
    let mut shown = world.query::<&Firing>();
    shown
        .iter(world)
        .map(|shown| SavedSight {
            shooter: shown.shooter,
            look: shown.look.clone(),
            muzzle: shown.muzzle,
        })
        .collect()
}

/// Makes a loaded save's sights again on their bearers (#3777); one whose bearer the load finds
/// not is left out.
pub(crate) fn again(world: &mut World, sights: Vec<SavedSight>) {
    for saved in sights {
        if crate::names::found(Some(saved.shooter)).is_none() {
            continue;
        }
        world.spawn((
            Unmade {
                look: saved.look,
                shooter: saved.shooter,
                muzzle: saved.muzzle,
            },
            Transform::IDENTITY,
            Visibility::default(),
            DespawnOnExit(AppState::InGame),
        ));
    }
}

/// The sights' materials by their texture and whether mixed (`fx::mixed_material`); none where a
/// texture is missing.
#[derive(Resource, Default)]
struct Looks(HashMap<(&'static str, bool), Option<Handle<Effect>>>);

/// The sights' dice.
#[derive(Resource)]
struct Dice(Rng);

impl Default for Dice {
    fn default() -> Self {
        Self(crate::seed::dice(0x1016))
    }
}

/// Starts the sight of `kind` at `shooter`'s muzzle at the clips' rate `rate`, his casts' rate
/// (the FX events `0x94` to `0x96`, `0x516C36`, `0x5172F0`, `0x516A4A`).
pub(crate) fn fire(commands: &mut Commands, kind: DwarfFire, shooter: Entity, rate: f32) {
    commands.spawn((
        Unmade {
            look: DwarfFireSight::new(kind, rate),
            shooter,
            muzzle: None,
        },
        Transform::IDENTITY,
        Visibility::default(),
        DespawnOnExit(AppState::InGame),
    ));
}

/// A sight to make ([`make`]).
#[derive(Component)]
struct Unmade {
    /// Its look, new or as a save kept it.
    look: DwarfFireSight,
    /// Its shooter.
    shooter: Entity,
    /// Its fixed muzzle point and axis where resumed from a save.
    muzzle: Option<([f32; 3], [f32; 3])>,
}

/// Gives each new sight its look, its meshes and their materials, in the camera that draws after
/// the night's pass: one [`mixed_material`] mesh for layers 0 and 1–3 in birth order
/// (`0x761B00`; docs/decisions/drawing.md, "A system's particles drawn in the order of their
/// births"), and one blended mesh for the flamethrower's trailing smoke.
fn make(
    mut commands: Commands,
    unmade: Query<(Entity, &Unmade)>,
    (data, assets, mut looks): (Option<Res<Data>>, Res<AssetServer>, ResMut<Looks>),
    (mut effects, mut meshes): (ResMut<Assets<Effect>>, ResMut<Assets<Mesh>>),
) {
    for (entity, unmade) in &unmade {
        let mut material = |name: &'static str, mixed: bool| {
            looks
                .0
                .entry((name, mixed))
                .or_insert_with(|| {
                    let image = data
                        .as_ref()
                        .and_then(|data| particle_texture(&data.0.assets, &assets, name));
                    if image.is_none() {
                        warn!("dwarf fires: no texture {name}; its part is not drawn");
                    }
                    image.map(|image| {
                        effects.add(if mixed {
                            mixed_material(image)
                        } else {
                            particle_material(image, AlphaMode::Blend)
                        })
                    })
                })
                .clone()
        };
        let texture = unmade.look.kind.texture();
        let parts = [
            material(texture, true),
            material(DWARF_SMOKE_TEXTURE, false),
        ];
        let meshes_of: [Handle<Mesh>; 2] = std::array::from_fn(|_| meshes.add(empty()));
        let mut made = commands.entity(entity);
        made.remove::<Unmade>().insert(Firing {
            shooter: unmade.shooter,
            look: unmade.look.clone(),
            muzzle: unmade.muzzle,
            meshes: meshes_of.clone(),
            light: None,
        });
        for (mesh, material) in meshes_of.into_iter().zip(parts) {
            if let Some(material) = material {
                made.with_child((
                    Mesh3d(mesh),
                    MeshMaterial3d(material),
                    Transform::IDENTITY,
                    NoFrustumCulling,
                    RenderLayers::layer(iso::UNTINTED),
                ));
            }
        }
        if unmade.look.kind == DwarfFire::Flamer {
            crate::buildings::follow_layer(&mut commands, entity, vec![unmade.shooter]);
        } else {
            crate::buildings::take_layer(&mut commands, entity, vec![unmade.shooter]);
        }
        debug!("dwarf fires: {:?} of {}", unmade.look.kind, unmade.shooter);
    }
}

/// The muzzle's point and its unit axis, the bone's `x`, in the models' frame.
fn muzzle(
    shooter: Entity,
    children: &Query<&Children>,
    (bones, worn): (&Query<(&Name, &GlobalTransform)>, &crate::making::Worn),
) -> Option<([f32; 3], [f32; 3])> {
    let bone = crate::making::bone_entity(shooter, &MUZZLE, children, (bones, worn))?;
    let (_, at) = bones.get(bone).ok()?;
    let axis = Vec3::from(models(at.affine().transform_vector3(Vec3::X))).try_normalize()?;
    Some((models(at.translation()), axis.to_array()))
}

/// Lays `particles` out facing the camera, turned, each of its layer's ramp's colour at its life
/// and its frame of the grid of `side` frames a side, into one [`Quads`] in birth order; when
/// `mixed` holds, layers other than `over_layer` negate their alpha for [`mixed_material`].
fn lay(
    (particles, ramps, side): (&[Particle], &[Ramp], u8),
    over_layer: Option<u8>,
    mixed: bool,
    quads: &mut Quads,
) {
    let grid = f32::from(side.max(1));
    for particle in particles {
        let Some(ramp) = ramps.get(usize::from(particle.layer)) else {
            continue;
        };
        let cell = Vec2::new(
            f32::from(particle.frame % side.max(1)),
            f32::from(particle.frame / side.max(1) % side.max(1)),
        ) / grid;
        let mut colour = ramp.at(particle.life);
        if mixed && Some(particle.layer) != over_layer {
            colour[3] = -colour[3];
        }
        quads.push(
            world(particle.place),
            particle.size * iso::MODEL_SCALE,
            particle.angle,
            (cell, 1.0 / grid),
            colour,
        );
    }
}

/// Runs each sight a frame on (`0x7B35F0`, `0x7B41B0`, `0x7B4DC0`): the flamethrower at its
/// muzzle each frame, the shots where they were placed, their particles in the world, their light
/// at the muzzle while they fire; it goes once it is over, or with its shooter. The
/// flamethrower's lie at its shooter's place, each quad at its own depth from the root (its flag
/// `0x200`, #3458), the shots' at their muzzle's place (their flag `0x40`), in the order (#2220).
fn run(
    mut commands: Commands,
    time: Res<Time>,
    mut sights: Query<(Entity, &mut Firing)>,
    mut lights: Query<
        (&mut Transform, &mut GlobalTransform),
        (With<crate::fx_lights::FxLight>, LaidApart),
    >,
    (children, bones, worn): (
        Query<&Children>,
        Query<(&Name, &GlobalTransform)>,
        crate::making::Worn,
    ),
    (mut meshes, mut dice, orders): (ResMut<Assets<Mesh>>, ResMut<Dice>, Orders),
) {
    let dt = time.delta_secs().min(0.1);
    for (entity, mut firing) in &mut sights {
        let firing = &mut *firing;
        let now = muzzle(firing.shooter, &children, (&bones, &worn));
        let placed = match (firing.look.kind, firing.muzzle) {
            (DwarfFire::Flamer, _) | (_, None) => now,
            (_, Some(fixed)) => Some(fixed),
        };
        let Some((point, along)) = placed.or(firing.muzzle) else {
            commands.entity(entity).despawn();
            continue;
        };
        firing.muzzle = Some((point, along));
        firing.look.update(dt, (point, along), &mut dice.0);
        if firing.look.done() {
            commands.entity(entity).despawn();
            continue;
        }
        // Its Direct3D light (1, 0.8, 0.4) at the muzzle while it fires (`0x642EF0`).
        match (firing.look.lit(), firing.light) {
            (true, None) => {
                let light = commands
                    .spawn(crate::fx_lights::light(
                        crate::fx_lights::FIRE,
                        crate::fx_lights::HIGH,
                        world(point),
                        entity,
                        (None, Vec3::ZERO),
                    ))
                    .id();
                firing.light = Some(light);
            }
            (true, Some(light)) => {
                if let Ok((mut at, mut global)) = lights.get_mut(light) {
                    let origin = world(point);
                    at.translation = origin;
                    *global = GlobalTransform::from_translation(origin);
                }
            }
            (false, Some(light)) => {
                commands.entity(light).try_despawn();
                firing.light = None;
            }
            (false, None) => {}
        }
        let (mut mixed, mut smoke) = (Quads::default(), Quads::default());
        let ramps = firing.look.ramps();
        lay(
            (&firing.look.system.particles, &ramps, 2),
            Some(0),
            true,
            &mut mixed,
        );
        let smoke_ramp = [DwarfFireSight::smoke_ramp()];
        lay(
            (&firing.look.smoke.particles, &smoke_ramp, 1),
            Some(0),
            false,
            &mut smoke,
        );
        let order = match firing.look.kind {
            DwarfFire::Flamer => orders.borne_by(firing.shooter),
            _ => orders.at(world(point)),
        };
        for (handle, mut quads) in firing.meshes.iter().zip([mixed, smoke]) {
            if let Some(mut mesh) = meshes.get_mut(handle) {
                quads.in_order(order, Vec3::ZERO);
                quads.into_mesh(&mut mesh);
            }
        }
    }
}

/// The Dwarf's guns' sights.
pub struct DwarfFiresPlugin;

impl Plugin for DwarfFiresPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Looks>()
            .init_resource::<Dice>()
            .add_systems(
                Update,
                make.in_set(Playing)
                    .in_set(Unpaused)
                    .after(crate::frame::Step::Npcs)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                PostUpdate,
                run.after(TransformSystems::Propagate)
                    .before(VisibilitySystems::VisibilityPropagate)
                    .in_set(Playing)
                    .in_set(Unpaused)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::tests::looks_app;

    #[test]
    fn dwarf_fires_uses_mixed_material_for_layers_and_saves_fixed_muzzle() {
        let mut app = looks_app();
        app.init_resource::<Looks>().init_resource::<Dice>();
        let shooter = app.world_mut().spawn_empty().id();
        let mut flamer = DwarfFireSight::new(DwarfFire::Flamer, 1.0);
        let fixed = ([10.0, 20.0, 30.0], [1.0, 0.0, 0.0]);
        let mut dice = Rng::of(1, 2, 3);
        for _ in 0..5 {
            flamer.update(0.05, fixed, &mut dice);
        }
        // `lay` encodes layer 0 with positive alpha and layers 1–3 with negative alpha for
        // `fx::mixed_material`.
        let ramps = flamer.ramps();
        let mut quads = Quads::default();
        lay(
            (&flamer.system.particles, &ramps, 2),
            Some(0),
            true,
            &mut quads,
        );
        assert!(quads.colours().iter().any(|c| c[3] > 0.0));
        assert!(quads.colours().iter().any(|c| c[3] < 0.0));
        let mut look = DwarfFireSight::new(DwarfFire::Shoot, 1.0);
        look.update(0.05, fixed, &mut dice);
        // `make` attaches a single mixed mesh + one smoke mesh (2 meshes total, not 3), and
        // `saved`/`again` round-trip fixed `muzzle`.
        let meshes_h = std::array::from_fn(|_| {
            app.world_mut()
                .resource_mut::<Assets<Mesh>>()
                .add(crate::fx::empty())
        });
        let entity = app
            .world_mut()
            .spawn(Firing {
                shooter,
                look: look.clone(),
                muzzle: Some(fixed),
                meshes: meshes_h,
                light: None,
            })
            .id();
        let kept = saved(app.world_mut());
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].muzzle, Some(fixed));
        app.world_mut().despawn(entity);
        again(app.world_mut(), kept);
        app.world_mut().run_system_cached(make).unwrap();
        let restored = app
            .world_mut()
            .query::<&Firing>()
            .single(app.world())
            .expect("restored firing sight");
        assert_eq!(restored.muzzle, Some(fixed));
        assert_eq!(restored.meshes.len(), 2);
    }
}
