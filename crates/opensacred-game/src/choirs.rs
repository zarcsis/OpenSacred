//! The look of the Daemon's choir (#1092; docs/re/effects.md, "The choir"): on each creature it
//! holds (`spells`), `cParticleSystem_songsfromhell` (1011, `0x7B0110`) fades in over a second,
//! then raises black wisps of `PARTICLE_GLOW01` about it over five black discs that beat with its
//! clock, both laid over by their alpha (`opensacred_rules::particles::Choir`); untinted by the
//! night. Its seconds over or its object gone, it makes no more wisps and goes with its last.

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::prelude::*;
use opensacred_rules::particles::{self, Choir};
use opensacred_rules::spawning::Rng;

use crate::bolt_looks::world;
use crate::frame::Playing;
use crate::fx::{Effect, Quads, empty, particle_material, particle_texture};
use crate::game::{AppState, Data};
use crate::iso;

/// A choir's object to give its look: the size of the creature it holds and its seconds
/// (`spells`).
#[derive(Component)]
pub(crate) struct Look {
    pub size: f32,
    pub seconds: f32,
}

/// A choir's look: its object while it lives, the bearer it rides on (from `Aura::follows`),
/// its system, its dice, its place, and its parts' meshes, the wisps' and the discs'.
#[derive(Component)]
struct Shown {
    object: Option<Entity>,
    bearer: Option<Entity>,
    choir: Choir,
    dice: Rng,
    place: Vec3,
    parts: [Handle<Mesh>; 2],
}

/// The choirs' material, made as the first choir shows; none where its texture is missing.
#[derive(Resource, Default)]
struct Material(Option<Option<Handle<Effect>>>);

/// A choir's look as a save keeps it with its object (#3775): its size and seconds, and its
/// wisps and discs, dice and place, none for one not shown yet.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
// Named apart from the other modules' saved looks, which the saves' layouts trace by name (#4097);
// RON writes no names.
#[serde(rename = "ChoirLook")]
pub struct SavedLook {
    size: f32,
    seconds: f32,
    shown: Option<(Choir, Rng, Vec3)>,
}

impl bevy::ecs::entity::MapEntities for SavedLook {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, _: &mut E) {}
}

/// The look of the choir's object `object` as a save keeps it, if it has one.
pub(crate) fn saved_look(world: &World, object: Entity) -> Option<SavedLook> {
    let look = world.get::<Look>(object)?;
    let shown = world.try_query::<&Shown>().and_then(|mut shown| {
        shown
            .iter(world)
            .find(|shown| shown.object == Some(object))
            .map(|shown| (shown.choir.clone(), shown.dice.clone(), shown.place))
    });
    Some(SavedLook {
        size: look.size,
        seconds: look.seconds,
        shown,
    })
}

/// Gives the loaded object `object` its look as the save kept it.
pub(crate) fn look_again(object: &mut EntityWorldMut<'_>, saved: SavedLook) {
    object.insert(Look {
        size: saved.size,
        seconds: saved.seconds,
    });
    if let Some(shown) = saved.shown {
        object.insert(crate::fx::Resumes(shown));
    }
}

/// The seed of the choirs' `rand()` (**estimate**: any).
const SEED: usize = 0x3F3;

/// Gives each new choir its look (`0x7B0200`): an entity of its own and its parts.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources as arguments"
)]
fn show(
    mut commands: Commands,
    choirs: Query<
        (
            Entity,
            &Look,
            Option<&crate::spells::Aura>,
            &GlobalTransform,
            Option<&crate::fx::Resumes<(Choir, Rng, Vec3)>>,
        ),
        Added<Look>,
    >,
    heights: Option<Res<crate::terrain::Heights>>,
    (data, assets, mut made, mut materials, mut meshes): (
        Option<Res<Data>>,
        Res<AssetServer>,
        ResMut<Material>,
        ResMut<Assets<Effect>>,
        ResMut<Assets<Mesh>>,
    ),
) {
    for (object, look, aura, place, resumed) in &choirs {
        let material = made
            .0
            .get_or_insert_with(|| {
                let image = data.as_ref().and_then(|data| {
                    particle_texture(&data.0.assets, &assets, particles::CHOIR_TEXTURE)
                });
                if image.is_none() {
                    warn!("choirs: no texture {}", particles::CHOIR_TEXTURE);
                }
                image.map(|image| materials.add(particle_material(image, AlphaMode::Blend)))
            })
            .clone();
        let place = place.translation();
        let shown = commands
            .spawn((
                Transform::from_translation(place),
                Visibility::default(),
                DespawnOnExit(AppState::InGame),
            ))
            .id();
        let parts = [meshes.add(empty()), meshes.add(empty())];
        if let Some(material) = material {
            for mesh in &parts {
                commands.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::IDENTITY,
                    NoFrustumCulling,
                    RenderLayers::layer(iso::UNTINTED),
                    ChildOf(shown),
                ));
            }
        }
        let index = usize::try_from(shown.index_u32()).unwrap_or(0);
        // A loaded look shows on as it showed (#3775).
        let (choir, dice, place) = match resumed {
            Some(crate::fx::Resumes(shown)) => shown.clone(),
            None => (
                Choir::new(look.size, look.seconds),
                crate::seed::dice(SEED ^ index),
                place,
            ),
        };
        commands
            .entity(object)
            .remove::<crate::fx::Resumes<(Choir, Rng, Vec3)>>();
        let bearer = aura.and_then(|aura| aura.follows);
        commands.entity(shown).insert(Shown {
            object: Some(object),
            bearer,
            choir,
            dice,
            place,
            parts,
        });
        if let Some(bearer) = bearer {
            crate::buildings::follow_layer(&mut commands, shown, vec![bearer]);
        } else if let Some(layered) = heights
            .as_deref()
            .zip(aura)
            .and_then(|(heights, aura)| crate::buildings::layer_at(heights, place, aura.level))
        {
            commands.entity(shown).insert(layered);
        } else {
            crate::buildings::follow_layer(&mut commands, shown, vec![object]);
        }
    }
}

/// Runs each choir's look a frame on (`0x7B0040`, `0x7B0110`): with its creature, its wisps riding
/// with it and its discs under it; then its last wisps die and it goes.
fn sing(
    mut commands: Commands,
    time: Res<Time>,
    mut shown: Query<(Entity, &mut Shown, &mut Transform)>,
    objects: Query<&GlobalTransform, With<Look>>,
    mut meshes: ResMut<Assets<Mesh>>,
    orders: crate::fx::Orders,
) {
    let dt = time.delta_secs().min(0.1);
    let s = iso::MODEL_SCALE;
    let (across, depth) = iso::fx_axes();
    for (entity, mut look, mut transform) in &mut shown {
        let look = &mut *look;
        match look.object.map(|object| objects.get(object)) {
            Some(Ok(place)) => look.place = place.translation(),
            _ => {
                if look.object.take().is_some() {
                    look.choir.end();
                }
            }
        }
        look.choir.update(dt, &mut look.dice);
        if look.choir.done() {
            commands.entity(entity).despawn();
            continue;
        }
        transform.translation = look.place;
        let mut wisps = Quads::default();
        for wisp in &look.choir.system.particles {
            wisps.push(
                world(wisp.place),
                wisp.size * s,
                0.0,
                (Vec2::ZERO, 1.0),
                Choir::WISP,
            );
        }
        let mut discs = Quads::default();
        for (height, half) in look.choir.discs() {
            let lift = Vec3::Y * (height * s + crate::iso::GROUND_LIFT);
            let half = half * s;
            discs.push_corners(
                [
                    lift + (-across - depth) * half,
                    lift + (across - depth) * half,
                    lift + (across + depth) * half,
                    lift + (-across + depth) * half,
                ],
                [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
                [0.0, 0.0, 0.0, 1.0],
            );
        }
        // At its bearer's place in the order while it rides on it, else at its last place (#3458).
        let order = look
            .bearer
            .and_then(|bearer| orders.borne_by(bearer))
            .or_else(|| orders.at(look.place));
        for (handle, mut part) in look.parts.iter().zip([wisps, discs]) {
            if let Some(mut mesh) = meshes.get_mut(handle) {
                part.in_order(order, look.place);
                part.into_mesh(&mut mesh);
            }
        }
    }
}

/// The choirs' looks.
pub struct ChoirsPlugin;

impl Plugin for ChoirsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Material>().add_systems(
            Update,
            (show, sing)
                .chain()
                .in_set(Playing)
                .run_if(in_state(AppState::InGame)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::tests::{looks_app, quads_of, tick};

    #[test]
    fn show_captures_aura_bearer_and_sing_orders_by_bearer() {
        // #7353: `choirs::show` captures `Aura.follows` as bearer and `sing` uses
        // `orders.borne_by(bearer)` so discs/wisps honour the bearer's `Ordered` slot and floor.
        let back = -iso::forward();
        let looked = iso::ground(10.0, 10.0);
        let at = iso::ground(22.7, 13.6);
        let anchor = iso::ground(30.5, 13.5).extend(crate::models::PLACE);
        let mut app = looks_app();
        app.init_resource::<Material>();
        let world = app.world_mut();
        world.spawn((
            Camera3d::default(),
            GlobalTransform::from_translation(looked - iso::forward() * iso::DISTANCE),
        ));
        let slot = world
            .resource_mut::<crate::models::Anchors>()
            .set_test_slot(anchor, Vec4::ZERO);
        let bearer = world
            .spawn((
                crate::models::Ordered::with_slot(slot),
                GlobalTransform::from_translation(at),
            ))
            .id();
        world.spawn((
            crate::spells::Aura::for_test_following(bearer),
            Look {
                size: 50.0,
                seconds: 5.0,
            },
            GlobalTransform::from_translation(at),
        ));
        world.run_system_cached(show).unwrap();
        let (shown_bearer, parts) = {
            let mut q = world.query::<&Shown>();
            let s = q.single(world).expect("Shown");
            (s.bearer, s.parts.clone())
        };
        assert_eq!(shown_bearer, Some(bearer));

        tick(world, 0.1);
        world.run_system_cached(sing).unwrap();
        let discs = quads_of(world, &parts[1]);
        assert!(!discs.is_empty());
        let un_clamped = (at - looked).dot(back);
        let depth = (at + discs[0].0[0] - looked).dot(back);
        assert!(
            depth > un_clamped + 100.0,
            "expected choir discs to take bearer upper-floor clamp ({depth} vs {un_clamped})"
        );
    }
}
