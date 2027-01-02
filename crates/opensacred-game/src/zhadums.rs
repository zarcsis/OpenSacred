//! The zhadum (1165, #2920; docs/re/effects.md, "The zhadum"): the guard that the `Enter` of the
//! sector 91,35 makes beside the sword that the start lays in its cave (`npcs`). Once a second,
//! while any living creature on the ground stands within its reach (its size 1,000 and the
//! creature's), the hero among them, it takes one of them at random, lays a laser beam of the
//! variant 5 from itself through the creature's neck and on, some 2,800 units (`beams`), and
//! kills it outright (`fight::Slay`), its glow of `PARTICLE_FLARE02` flashing white for a second
//! and fading over two thirds of one, added whole, untinted by the night
//! (`opensacred_rules::zhadum::Zhadum`). An immortal creature lives through it
//! (docs/decisions/fight.md, "Immortal creatures survive the zhadum's beam").

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::prelude::*;
use opensacred_rules::particles::ZHADUM_BEAM;
use opensacred_rules::spawning::Rng;
use opensacred_rules::zhadum::{self, GLOW_HALF, GLOW_TEXTURE};

use crate::beams::End;
use crate::frame::{Playing, Unpaused};
use crate::fx::{Effect, Orders, Quads, empty, particle_texture, whole_material};
use crate::game::{AppState, Data};
use crate::iso;

/// A zhadum that a script made, at its record's point raised by its height.
#[derive(Component, Debug, Clone, Copy)]
#[require(crate::sectors::EndsIdle)]
pub(crate) struct Zhadum;

/// A zhadum on guard: its rules and its glow's mesh.
#[derive(Component)]
#[require(crate::sectors::EndsIdle)]
struct Guarding {
    zhadum: zhadum::Zhadum,
    mesh: Handle<Mesh>,
}

/// A zhadum's guard as a save keeps it (#3768): its placement's name and its rules, its kills'
/// cooldown and its glow's; its sector's `Enter` makes it again as it comes in, and its guard
/// goes on.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SavedZhadum {
    index: u32,
    zhadum: zhadum::Zhadum,
}

/// A loaded zhadum's rules, which its guard takes in place of new ones ([`make`]).
#[derive(Component)]
struct Resumed(zhadum::Zhadum);

/// The zhadums on guard in `world` as a save keeps them (#3768).
pub(crate) fn saved(world: &mut World) -> Vec<SavedZhadum> {
    let mut zhadums = world.query::<(&crate::names::Named, &Guarding)>();
    zhadums
        .iter(world)
        .filter_map(|(named, guarding)| match named.0 {
            crate::names::Id::Placed(index) => Some(SavedZhadum {
                index,
                zhadum: guarding.zhadum.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// Gives each loaded zhadum its guard as the save kept it (#3768), by its name.
pub(crate) fn again(world: &mut World, zhadums: Vec<SavedZhadum>) {
    for saved in zhadums {
        let Some(entity) = world
            .get_resource::<crate::names::Names>()
            .and_then(|names| names.get(crate::names::Id::Placed(saved.index)))
        else {
            continue;
        };
        let Ok(mut zhadum) = world.get_entity_mut(entity) else {
            continue;
        };
        match zhadum.get_mut::<Guarding>() {
            Some(mut guarding) => guarding.zhadum = saved.zhadum,
            None => {
                zhadum.insert(Resumed(saved.zhadum));
            }
        }
    }
}

/// The glow's material, made as the first zhadum guards; none where its texture is missing.
#[derive(Resource, Default)]
struct Made(Option<Option<Handle<Effect>>>);

/// The zhadums' dice (`rand()`; **estimate**: any seed).
#[derive(Resource)]
struct Dice(Rng);

impl Default for Dice {
    fn default() -> Self {
        Self(crate::seed::dice(0x48D))
    }
}

/// Gives each new zhadum its rules and its glow (`0x7C2E50`, `0x7C3000`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources as arguments"
)]
fn make(
    mut commands: Commands,
    zhadums: Query<(Entity, Option<&Resumed>), (With<Zhadum>, Without<Guarding>)>,
    (data, assets, mut made, mut materials, mut meshes): (
        Option<Res<Data>>,
        Res<AssetServer>,
        ResMut<Made>,
        ResMut<Assets<Effect>>,
        ResMut<Assets<Mesh>>,
    ),
) {
    for (entity, resumed) in &zhadums {
        let material = made
            .0
            .get_or_insert_with(|| {
                let image = data
                    .as_ref()
                    .and_then(|data| particle_texture(&data.0.assets, &assets, GLOW_TEXTURE));
                if image.is_none() {
                    warn!("zhadums: no texture {GLOW_TEXTURE}; the glow is not drawn");
                }
                image.map(|image| materials.add(whole_material(image)))
            })
            .clone();
        let mesh = meshes.add(empty());
        let mut guard = commands.entity(entity);
        if let Some(material) = material {
            guard.with_child((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                Transform::IDENTITY,
                NoFrustumCulling,
                RenderLayers::layer(iso::UNTINTED),
            ));
        }
        // A loaded zhadum guards on as it guarded (#3768).
        guard.remove::<Resumed>().insert(Guarding {
            zhadum: resumed
                .map(|Resumed(zhadum)| zhadum.clone())
                .unwrap_or_default(),
            mesh,
        });
        debug!("zhadums: {entity} guards");
    }
}

/// Where a zhadum at `from` lays its beam at a creature whose neck stands at `neck`: through the
/// neck and on, `BEAM_REACH` of the effects' frame along the ground (`0x5B2144`…`0x5B21B3`), its
/// height on the line through the neck.
fn beam_end(from: Vec3, neck: Vec3) -> Vec3 {
    let toward = neck - from;
    let along = iso::flight(zhadum::Zhadum::beam(iso::in_flight(toward)));
    let near = toward.xz().length();
    let rise = if near > 0.0 {
        toward.y * along.length() / near
    } else {
        0.0
    };
    from + along + Vec3::Y * rise
}

/// Runs each zhadum a frame on (`0x5A6680`, `0x5ABD80`, `0x7C2EE0`): of the living creatures on
/// the ground within its size and theirs, it takes one at random once a second, lays its beam at
/// it and slays it.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments, grouped"
)]
fn guard(
    mut commands: Commands,
    (time, mut dice, data): (Res<Time>, ResMut<Dice>, Option<Res<Data>>),
    mut zhadums: Query<(Entity, &mut Guarding, &GlobalTransform)>,
    creatures: Query<
        (
            Entity,
            (&Transform, &GlobalTransform),
            &crate::crowd::InTheWay,
            &crate::fight::Health,
            Option<&crate::arrows::Size>,
        ),
        (Without<crate::hero::Body>, Without<crate::npcs::Dies>),
    >,
    heroes: Query<
        (
            Entity,
            (&Transform, &GlobalTransform),
            &crate::hero::Body,
            &crate::fight::Health,
            Option<&crate::arrows::Size>,
        ),
        Without<crate::npcs::Dies>,
    >,
    (children, bones, worn): (
        Query<&Children>,
        Query<(&Name, &GlobalTransform)>,
        crate::making::Worn,
    ),
    mut slays: MessageWriter<crate::fight::Slay>,
) {
    let dt = time.delta_secs().min(0.1);
    let own = opensacred_rules::arrows::size(0);
    let zhadum_size = crate::tables::fx_size(data.as_deref(), zhadum::ZHADUM, zhadum::SIZE);
    // Each living creature on the ground (docs/decisions/drawing.md, "Shaddar's slaves and the
    // zhadum on the ground"): its place now, its root's drawn place, which its bones' follow a
    // frame late, and its size.
    let living: Vec<(Entity, [Vec3; 2], f32)> = heroes
        .iter()
        .filter(|(_, _, body, health, _)| body.level().is_none() && health.current > 0)
        .map(|(entity, (at, root), _, _, size)| {
            let places = [at.translation, root.translation()];
            (entity, places, size.map_or(own, |s| s.0))
        })
        .chain(
            creatures
                .iter()
                .filter(|(_, _, way, health, _)| {
                    way.creature && way.level.is_none() && health.current > 0
                })
                .map(|(entity, (at, root), _, _, size)| {
                    let places = [at.translation, root.translation()];
                    (entity, places, size.map_or(own, |s| s.0))
                }),
        )
        .collect();
    for (entity, mut guarding, place) in &mut zhadums {
        guarding.zhadum.update(dt);
        let here = place.translation();
        let near: Vec<(Entity, [Vec3; 2])> = living
            .iter()
            .filter(|(_, [at, _], size)| {
                zhadum::reaches((at.xz() - here.xz()).length(), zhadum_size, *size)
            })
            .map(|&(target, places, _)| (target, places))
            .collect();
        if let Some(&(target, [at, root])) = guarding
            .zhadum
            .strike(near.len(), &mut dice.0)
            .and_then(|index| near.get(index))
        {
            // Its neck, else its root, where it stands now, its model drawn or not
            // (docs/decisions/drawing.md, "Zhadum's beam at a target not drawn").
            let neck = crate::making::bone(
                target,
                &[crate::making::NECK, "__Root"],
                &children,
                (&bones, &worn),
            )
            .map_or(at, |bone| at + bone - root);
            let to = beam_end(here, neck);
            debug!("zhadums: {entity} slays {target}, its beam to {to}");
            crate::beams::lay(&mut commands, (End::At(here), End::At(to)), ZHADUM_BEAM);
            slays.write(crate::fight::Slay { target });
        }
    }
}

/// Draws each zhadum's glow (`0x7C2F90`): a camera-facing quad of a half side of 60 at its place,
/// grey by its flash and its fade, at its place in the order.
fn draw(
    zhadums: Query<(&Guarding, &GlobalTransform)>,
    orders: Orders,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (guarding, place) in &zhadums {
        let grey = guarding.zhadum.glow();
        let mut quads = Quads::default();
        if grey > 0.0 {
            quads.push_facing(
                Vec3::ZERO,
                GLOW_HALF * iso::MODEL_SCALE,
                [[grey, grey, grey, 1.0]; 4],
            );
        }
        if let Some(mut mesh) = meshes.get_mut(&guarding.mesh) {
            quads.in_order(orders.at(place.translation()), place.translation());
            quads.into_mesh(&mut mesh);
        }
    }
}

/// The zhadum.
pub struct ZhadumsPlugin;

impl Plugin for ZhadumsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dice>()
            .init_resource::<Made>()
            .add_systems(
                Update,
                (make, guard, draw)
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

    #[test]
    fn the_beam_goes_through_the_neck_and_some_2800_units_on() {
        let from = Vec3::new(1000.0, 30.0, 2000.0);
        // A neck to the west on the ground, 100 higher, 500 away.
        let neck = from + Vec3::new(-500.0, 100.0, 0.0);
        let to = beam_end(from, neck);
        let ground = (to - from).xz();
        assert!((ground.normalize() - Vec2::new(-1.0, 0.0)).length() < 1e-4);
        assert!(
            (ground.length() - 2860.0).abs() < 2.0,
            "{}",
            ground.length()
        );
        // On the line through the neck.
        assert!((to.y - from.y - 100.0 * ground.length() / 500.0).abs() < 1e-2);
        // Along the screen's vertical, foreshortened: some 2,710.
        let down = beam_end(from, from + Vec3::new(300.0, 0.0, 300.0));
        assert!(((down - from).length() - 2712.0).abs() < 2.0);
        // A neck right over it: the beam stays level.
        assert_eq!(beam_end(from, from + Vec3::Y * 50.0), from);
    }

    #[test]
    fn a_zhadum_loaded_guards_on_as_it_guarded() {
        use crate::names::{Id, Named, NamesPlugin};
        let mut app = App::new();
        app.add_plugins(NamesPlugin);
        let state = zhadum::Zhadum {
            cooldown: 0.4,
            hold: 0.2,
            fade: 0.5,
        };
        let world = app.world_mut();
        world.spawn((
            Zhadum,
            Named(Id::Placed(7)),
            Guarding {
                zhadum: state.clone(),
                mesh: Handle::default(),
            },
        ));
        let kept = saved(world);
        assert_eq!(
            kept,
            [SavedZhadum {
                index: 7,
                zhadum: state.clone(),
            }]
        );
        let text = crate::saves::text_of(&kept).unwrap();
        let kept: Vec<SavedZhadum> = ron::from_str(&text).unwrap();
        // Made again by its sector's `Enter`, one guarding already and one not yet.
        let mut loaded = App::new();
        loaded.add_plugins(NamesPlugin);
        let world = loaded.world_mut();
        let waiting = world.spawn((Zhadum, Named(Id::Placed(7)))).id();
        again(world, kept.clone());
        assert_eq!(
            world.get::<Resumed>(waiting).map(|Resumed(zhadum)| zhadum),
            Some(&state)
        );
        world
            .entity_mut(waiting)
            .remove::<Resumed>()
            .insert(Guarding {
                zhadum: zhadum::Zhadum::default(),
                mesh: Handle::default(),
            });
        again(world, kept);
        assert_eq!(
            world
                .get::<Guarding>(waiting)
                .map(|guarding| &guarding.zhadum),
            Some(&state)
        );
    }

    #[test]
    fn guard_updates_before_strike_and_zhadum_ends_outside_active_sectors() {
        use bevy::ecs::system::RunSystemOnce;

        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<Dice>()
            .add_message::<crate::fight::Slay>()
            .add_systems(Update, guard);

        let origin = Vec3::new(100.0, 0.0, 100.0);
        app.world_mut().spawn((
            crate::hero::Body::standing(),
            Transform::from_translation(origin),
            GlobalTransform::from_translation(origin),
            crate::fight::Health {
                current: 100,
                most: 100,
                level: 10,
            },
        ));
        let zhadum_entity = app
            .world_mut()
            .spawn((
                Zhadum,
                Guarding {
                    zhadum: zhadum::Zhadum::default(),
                    mesh: Handle::default(),
                },
                Transform::from_translation(origin),
                GlobalTransform::from_translation(origin),
            ))
            .id();

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(50));
        app.update();

        let state = &app.world().get::<Guarding>(zhadum_entity).unwrap().zhadum;
        assert!(
            (state.cooldown - 1.0).abs() < 1e-6,
            "cooldown={}",
            state.cooldown
        );
        assert!((state.hold - 1.0).abs() < 1e-6, "hold={}", state.hold);

        // Move hero outside active 3 x 3 sectors and run `sectors::end_idle`.
        let size = iso::CELL * opensacred_data::world::SIDE as f32;
        let far_hero = Vec3::new(50.5 * size, 0.0, 50.5 * size);
        let mut world = World::new();
        world.spawn((
            Transform::from_translation(far_hero),
            crate::hero::Body::standing(),
        ));
        let far_zhadum = world
            .spawn((
                Zhadum,
                Transform::from_translation(Vec3::new(52.5 * size, 0.0, 50.5 * size)),
            ))
            .id();
        let near_zhadum = world
            .spawn((Zhadum, Transform::from_translation(far_hero)))
            .id();
        world
            .run_system_once(crate::sectors::end_idle)
            .expect("end_idle runs");
        assert!(world.get_entity(far_zhadum).is_err());
        assert!(world.get_entity(near_zhadum).is_ok());
    }
}
