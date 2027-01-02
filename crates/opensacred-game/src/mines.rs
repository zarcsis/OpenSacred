//! The looks of the Dwarf's mines and of their sign (#1092; docs/re/effects.md, "The Dwarf's
//! mines"): each mine `spells` lays lies on the ground as its model at 0.4 of its size, turned
//! at random, in its own texture, its button flashing red for 0.2 s in every 1.7 s
//! (`opensacred_rules::particles::DwarfMine`), and puffs dark smoke as it is laid, darkened by
//! the night; the sign spreads blue tongues flat on the ground about the Dwarf's feet along the
//! arc of his mines left (`opensacred_rules::particles::MineSign`), added and untinted.

use bevy::camera::visibility::{DynamicSkinnedMeshBounds, NoFrustumCulling, RenderLayers};
use bevy::mesh::MeshTag;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;
use opensacred_rules::particles::{self, DwarfMine, MineSign};

use crate::blended::Layer;
use crate::fixed_step::LoadTracked as _;
use crate::frame::{Playing, Unpaused};
use crate::fx::{Effect, Quads, empty, particle_material, particle_texture, texture_path};
use crate::game::{AppState, Data};
use crate::models::{Anchors, ModelMaterial, Pass, in_order};
use crate::npcs::Retexture;
use crate::spawning::Rng;
use crate::spells::{Mine, MineSign as Sign};
use crate::{bolt_looks, iso, models};

/// The looks' dice.
#[derive(Resource)]
struct Dice(Rng);

impl Default for Dice {
    fn default() -> Self {
        Self(crate::seed::dice(0x1153))
    }
}

/// What the looks take, found at the first mine: the mine's model and texture, relative to the
/// asset directory, its flash's texture and material, the puffs' material and the tongues'.
#[derive(Resource, Default)]
struct Looks {
    made: bool,
    model: Option<String>,
    texture: Option<String>,
    flash: Option<Handle<Image>>,
    flash_material: Option<Handle<ModelMaterial>>,
    smoke: Option<Handle<Effect>>,
    tongues: Option<Handle<Effect>>,
}

impl Looks {
    /// Finds the looks' files at the first look asked.
    fn make(&mut self, data: Option<&Data>, assets: &AssetServer, effects: &mut Assets<Effect>) {
        if self.made {
            return;
        }
        self.made = true;
        let Some(data) = data else {
            return;
        };
        let shared = &data.0;
        self.model = crate::npcs::model_files(&shared.assets)
            .ok()
            .and_then(|files| files.get(particles::MINE_MODEL).cloned());
        if self.model.is_none() {
            warn!(
                "mines: no {}; the mines are not drawn",
                particles::MINE_MODEL
            );
        }
        self.texture = texture_path(&shared.assets, particles::MINE_TEXTURE);
        self.flash = texture_path(&shared.assets, particles::MINE_FLASH_TEXTURE)
            .map(|path| assets.load_tracked(path));
        let mut load = |name: &str, alpha: AlphaMode| {
            let image = particle_texture(&shared.assets, assets, name);
            if image.is_none() {
                warn!("mines: no texture {name}; its part is not drawn");
            }
            image.map(|image| effects.add(particle_material(image, alpha)))
        };
        self.smoke = load(particles::MINE_SMOKE_TEXTURE, AlphaMode::Blend);
        self.tongues = load(particles::MINE_SIGN_TEXTURE, AlphaMode::Add);
    }
}

/// A mine's look: its mine, its system, its model and the copies of its meshes that flash, and
/// the mesh its puffs go into.
#[derive(Component)]
struct MineLook {
    mine: Entity,
    look: DwarfMine,
    model: Option<Entity>,
    flashes: Vec<Entity>,
    smoke: Handle<Mesh>,
}

/// A sign's look on its sign: its system and the mesh its tongues go into.
#[derive(Component)]
struct SignLook {
    look: MineSign,
    mesh: Handle<Mesh>,
}

/// The mine's look as a save keeps it with the mine `object` (#3776, `spells::SpellLook`), if it
/// shows.
pub(crate) fn saved_mine(world: &World, object: Entity) -> Option<DwarfMine> {
    let mut looks = world.try_query::<&MineLook>()?;
    looks
        .iter(world)
        .find(|look| look.mine == object)
        .map(|look| look.look.clone())
}

/// The sign's look as a save keeps it with the sign `object`, if it shows.
pub(crate) fn saved_sign(world: &World, object: Entity) -> Option<MineSign> {
    world.get::<SignLook>(object).map(|look| look.look.clone())
}

/// Gives each mine laid its look at its place: its model, turned and scaled, and its puffs.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments"
)]
fn lay(
    mut commands: Commands,
    mines: Query<
        (
            Entity,
            &Mine,
            &Transform,
            Option<&crate::fx::Resumes<DwarfMine>>,
        ),
        Added<Mine>,
    >,
    heights: Option<Res<crate::terrain::Heights>>,
    (data, assets, mut looks, mut dice): (
        Option<Res<Data>>,
        Res<AssetServer>,
        ResMut<Looks>,
        ResMut<Dice>,
    ),
    (mut effects, mut meshes): (ResMut<Assets<Effect>>, ResMut<Assets<Mesh>>),
) {
    for (mine, mine_comp, place, resumed) in &mines {
        looks.make(data.as_deref(), &assets, &mut effects);
        // A loaded mine's look goes on as it went (#3776).
        let look = match resumed {
            Some(crate::fx::Resumes(look)) => look.clone(),
            None => DwarfMine::new(&mut dice.0),
        };
        commands
            .entity(mine)
            .remove::<crate::fx::Resumes<DwarfMine>>();
        let at = place.translation;
        let layered = heights
            .as_deref()
            .and_then(|heights| crate::buildings::layer_at(heights, at, mine_comp.level));
        let model = looks.model.as_ref().map(|model| {
            let mut made = commands.spawn((
                models::scene(&assets, model),
                Transform::from_translation(at)
                    .with_rotation(iso::model_turn(look.turn))
                    .with_scale(Vec3::splat(particles::MINE_SCALE * iso::MODEL_SCALE)),
                Visibility::default(),
                models::Ordered::default(),
                DespawnOnExit(AppState::InGame),
            ));
            if let Some(texture) = &looks.texture {
                made.insert(Retexture::load(&assets, texture));
            }
            if let Some(layered) = layered {
                made.insert(layered);
            }
            made.id()
        });
        let smoke = meshes.add(empty());
        let mut shown = commands.spawn((
            Transform::from_translation(at),
            Visibility::default(),
            DespawnOnExit(AppState::InGame),
        ));
        if let Some(layered) = layered {
            shown.insert(layered);
        }
        // The puffs take the light at them, as the world does (the flag `0x40`).
        if let Some(material) = looks.smoke.clone() {
            shown.with_child((
                Mesh3d(smoke.clone()),
                MeshMaterial3d(material),
                Transform::IDENTITY,
                NoFrustumCulling,
            ));
        }
        shown.insert(MineLook {
            mine,
            look,
            model,
            flashes: Vec::new(),
            smoke,
        });
    }
}

/// A mesh of a model, its material converted: its mesh, its joints, its tag and its bounds.
type ModelMesh = (
    &'static Mesh3d,
    Option<&'static SkinnedMesh>,
    &'static MeshTag,
    Has<DynamicSkinnedMeshBounds>,
    Has<NoFrustumCulling>,
);

/// Gives each mine's model, once its meshes are converted (`models`), the copies that draw its
/// flash: the same mesh in the flash's texture, unlit, added whole in the objects' layer of the
/// blended things, hidden between its flashes (`0x40D310`).
fn flash_copies(
    mut commands: Commands,
    mut mines: Query<&mut MineLook>,
    (children, meshes): (
        Query<&Children>,
        Query<ModelMesh, With<MeshMaterial3d<ModelMaterial>>>,
    ),
    (mut looks, anchors, mut materials): (
        ResMut<Looks>,
        Res<Anchors>,
        ResMut<Assets<ModelMaterial>>,
    ),
) {
    for mut mine in &mut mines {
        let Some(model) = mine.model else {
            continue;
        };
        if !mine.flashes.is_empty() {
            continue;
        }
        let own: Vec<Entity> = children
            .iter_descendants(model)
            .filter(|&entity| meshes.contains(entity))
            .collect();
        if own.is_empty() {
            continue;
        }
        let Some(flash) = looks.flash.clone() else {
            mine.model = None;
            continue;
        };
        let material = looks
            .flash_material
            .get_or_insert_with(|| {
                let added = StandardMaterial {
                    base_color_texture: Some(flash),
                    unlit: true,
                    ..default()
                };
                materials.add(in_order(added, &anchors, Pass::Added(Layer::Objects)))
            })
            .clone();
        for entity in own {
            let Ok((mesh, skinned, tag, dynamic, unculled)) = meshes.get(entity) else {
                continue;
            };
            let mut copy = commands.spawn((
                Mesh3d(mesh.0.clone()),
                MeshMaterial3d(material.clone()),
                tag.clone(),
                Visibility::Hidden,
                RenderLayers::layer(iso::UNTINTED),
                ChildOf(entity),
            ));
            if let Some(skinned) = skinned {
                copy.insert(skinned.clone());
            }
            if dynamic {
                copy.insert(DynamicSkinnedMeshBounds);
            }
            if unculled {
                copy.insert(NoFrustumCulling);
            }
            mine.flashes.push(copy.id());
        }
    }
}

/// Runs each mine's look a frame on (`0x7BAD70`, `0x7BAF30`): its flash shown or hidden and its
/// puffs; it goes, its model with it, as its mine goes off.
fn run_mines(
    mut commands: Commands,
    time: Res<Time>,
    mut shown: Query<(Entity, &mut MineLook, &Transform)>,
    mines: Query<(), With<Mine>>,
    mut visibility: Query<&mut Visibility>,
    (mut dice, mut meshes, orders): (ResMut<Dice>, ResMut<Assets<Mesh>>, crate::fx::Orders),
) {
    let dt = time.delta_secs().min(0.1);
    let s = iso::MODEL_SCALE;
    let ramp = DwarfMine::ramp();
    for (entity, mut look, place) in &mut shown {
        if !mines.contains(look.mine) {
            if let Some(model) = look.model {
                commands.entity(model).try_despawn();
            }
            commands.entity(entity).despawn();
            continue;
        }
        let MineLook {
            look: mine,
            flashes,
            smoke,
            ..
        } = &mut *look;
        mine.update(dt, &mut dice.0);
        let shows = if mine.flashes() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        for &copy in flashes.iter() {
            if let Ok(mut visible) = visibility.get_mut(copy)
                && *visible != shows
            {
                *visible = shows;
            }
        }
        let mut quads = Quads::default();
        for puff in &mine.system.particles {
            quads.push(
                bolt_looks::world(puff.place),
                puff.size * s,
                puff.angle,
                (Vec2::ZERO, 1.0),
                ramp.at(puff.life),
            );
        }
        if let Some(mut mesh) = meshes.get_mut(&*smoke) {
            quads.in_order(orders.at(place.translation), place.translation);
            quads.into_mesh(&mut mesh);
        }
    }
}

/// Gives each new sign its look, on the sign itself, which rides with the Dwarf.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments"
)]
fn sign(
    mut commands: Commands,
    signs: Query<(Entity, &Sign, Option<&crate::fx::Resumes<MineSign>>), Added<Sign>>,
    (data, assets, mut looks): (Option<Res<Data>>, Res<AssetServer>, ResMut<Looks>),
    (mut effects, mut meshes): (ResMut<Assets<Effect>>, ResMut<Assets<Mesh>>),
) {
    for (sign, sign_comp, resumed) in &signs {
        looks.make(data.as_deref(), &assets, &mut effects);
        let mesh = meshes.add(empty());
        let mut shown = commands.entity(sign);
        shown.remove::<crate::fx::Resumes<MineSign>>().insert((
            Visibility::default(),
            SignLook {
                // A loaded sign's look goes on as it went (#3776).
                look: resumed.map_or_else(MineSign::new, |crate::fx::Resumes(look)| look.clone()),
                mesh: mesh.clone(),
            },
        ));
        if let Some(material) = looks.tongues.clone() {
            shown.with_child((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::IDENTITY,
                NoFrustumCulling,
                RenderLayers::layer(iso::UNTINTED),
            ));
        }
        crate::buildings::follow_layer(&mut commands, sign, vec![sign_comp.caster]);
    }
}

/// Runs each sign's look a frame on (`0x7BA610`, `0x7BA830`): its tongues lie flat on the ground,
/// each standing on its foot on the circle and pointing out by its turn, the texture's foot at it.
fn run_signs(
    time: Res<Time>,
    mut signs: Query<(&Sign, &mut SignLook, &Transform)>,
    (mut dice, mut meshes, orders): (ResMut<Dice>, ResMut<Assets<Mesh>>, crate::fx::Orders),
) {
    let dt = time.delta_secs().min(0.1);
    let ramp = MineSign::ramp();
    let lift = Vec3::Y * crate::iso::GROUND_LIFT;
    for (sign, mut look, place) in &mut signs {
        let SignLook {
            look: tongues,
            mesh,
        } = &mut *look;
        tongues.update(dt, sign.share_left(), &mut dice.0);
        let mut quads = Quads::default();
        for tongue in &tongues.system.particles {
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
        if let Some(mut mesh) = meshes.get_mut(&*mesh) {
            let origin = place.translation;
            quads.in_order(
                orders.borne_by(sign.caster).or_else(|| orders.at(origin)),
                origin,
            );
            quads.into_mesh(&mut mesh);
        }
    }
}

/// The mines' and their sign's looks.
pub struct MinesPlugin;

impl Plugin for MinesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dice>()
            .init_resource::<Looks>()
            .add_systems(
                Update,
                (lay, flash_copies, run_mines, sign, run_signs)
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
    fn mine_flash_copies_receive_untinted_render_layer() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<bevy::render::storage::ShaderBuffer>()
            .init_asset::<ModelMaterial>()
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_resource::<Anchors>()
            .insert_resource(Looks {
                made: true,
                model: None,
                texture: None,
                flash: Some(Handle::default()),
                flash_material: None,
                smoke: None,
                tongues: None,
            })
            .add_systems(Update, flash_copies);
        let plain_mat = app
            .world_mut()
            .resource_scope(|world, anchors: Mut<Anchors>| {
                let mut mats = world.resource_mut::<Assets<ModelMaterial>>();
                mats.add(in_order(
                    StandardMaterial::default(),
                    &anchors,
                    Pass::Added(Layer::Objects),
                ))
            });
        let mine_root = app.world_mut().spawn_empty().id();
        let mesh_handle = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Mesh::new(
                bevy::mesh::PrimitiveTopology::TriangleList,
                Default::default(),
            ));
        let base_mesh = app
            .world_mut()
            .spawn((
                ChildOf(mine_root),
                Mesh3d(mesh_handle),
                MeshMaterial3d(plain_mat),
                MeshTag::new(0),
            ))
            .id();
        let mine_entity = app
            .world_mut()
            .spawn(MineLook {
                mine: mine_root,
                look: DwarfMine::new(&mut Rng::of(1, 2, 3)),
                model: Some(mine_root),
                flashes: Vec::new(),
                smoke: Handle::default(),
            })
            .id();

        app.update();
        let flashes = &app.world().get::<MineLook>(mine_entity).unwrap().flashes;
        assert_eq!(flashes.len(), 1);
        assert_eq!(
            app.world().get::<RenderLayers>(flashes[0]),
            Some(&RenderLayers::layer(iso::UNTINTED))
        );
        assert_eq!(app.world().get::<RenderLayers>(base_mesh), None);
    }

    #[test]
    fn run_mines_and_run_signs_order_quads_in_order() {
        // #7353: `mines::run_mines` uses `orders.at(origin)` and `mines::run_signs` uses
        // `orders.borne_by(sign.caster)`.
        let back = -iso::forward();
        let looked = iso::ground(10.0, 10.0);
        let origin = iso::ground(22.7, 13.6);
        let anchor = iso::ground(30.5, 13.5).extend(crate::models::PLACE);
        let mut app = crate::fx::tests::looks_app();
        app.init_resource::<Dice>();
        let world = app.world_mut();
        world.spawn((
            Camera3d::default(),
            GlobalTransform::from_translation(looked - iso::forward() * iso::DISTANCE),
        ));
        let slot = world
            .resource_mut::<crate::models::Anchors>()
            .set_test_slot(anchor, Vec4::ZERO);
        let dwarf = world
            .spawn((
                crate::models::Ordered::with_slot(slot),
                GlobalTransform::from_translation(origin),
            ))
            .id();

        let mine_entity = world
            .spawn((Mine::for_test(dwarf), Transform::from_translation(origin)))
            .id();
        let smoke_mesh = world.resource_mut::<Assets<Mesh>>().add(empty());
        let mut mine_look = DwarfMine::new(&mut Rng::of(1, 2, 3));
        mine_look.system.particles.push(particles::Particle {
            place: [0.0, 0.0, 80.0],
            velocity: [0.0; 3],
            buoyancy: 0.0,
            size: 12.0,
            life: 200.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        });
        world.spawn((
            Transform::from_translation(origin),
            MineLook {
                mine: mine_entity,
                look: mine_look,
                model: None,
                flashes: Vec::new(),
                smoke: smoke_mesh.clone(),
            },
        ));

        let sign_mesh = world.resource_mut::<Assets<Mesh>>().add(empty());
        world.spawn((
            Transform::from_translation(origin),
            Sign::for_test(dwarf),
            SignLook {
                look: MineSign::new(),
                mesh: sign_mesh.clone(),
            },
        ));

        crate::fx::tests::tick(world, 0.05);
        world.run_system_cached(run_mines).unwrap();
        world.run_system_cached(run_signs).unwrap();

        let smoke_quads = crate::fx::tests::quads_of(world, &smoke_mesh);
        assert!(!smoke_quads.is_empty());
        let max_depth = (origin - looked).dot(back) + 5.0;
        for (corners, _) in smoke_quads {
            for corner in corners {
                let depth = (origin + corner - looked).dot(back);
                assert!(
                    depth <= max_depth,
                    "mine smoke unsqueezed: depth={depth} > max={max_depth}"
                );
            }
        }

        let sign_quads = crate::fx::tests::quads_of(world, &sign_mesh);
        assert!(!sign_quads.is_empty());
        let un_clamped = (origin - looked).dot(back);
        let sign_depth = (origin + sign_quads[0].0[0] - looked).dot(back);
        assert!(
            sign_depth > un_clamped + 100.0,
            "expected mine sign tongues to take bearer floor clamp ({sign_depth} vs {un_clamped})"
        );
    }
}
