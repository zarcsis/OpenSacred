//! The look of the fire skin and of the fire spiral's flames (#1092; docs/re/effects.md, "The fire
//! skin", "The fire spiral"): on its bearer for its seconds (`spells`), `cParticleSystem_fireskin`
//! (821, `0x78BBA0`) leaves flames standing on the ground about it, added by their alpha
//! (`opensacred_rules::particles::fire_skin`), over a glow on the ground added whole, both untinted
//! by the night, its light of 200 with it; its seconds over, its flames burn out. Each of the
//! spiral's five objects leaves the wider flames of `cParticleSystem_fireCircle` (790, `0x775BC0`;
//! `particles::fire_circle`) where it goes, with no glow, its light of 300. A creature's skin or
//! spiral is blue, of `PARTICLE_FIRE09` (`+0xA9`).
//! Its bearer's skin of lava is `skins`'.

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::prelude::*;
use opensacred_rules::particles::{self, System, fire_circle, fire_skin};
use opensacred_rules::spawning::Rng;

use crate::bolt_looks::models;
use crate::frame::Playing;
use crate::fx::{
    Effect, InOrder, Orders, Quads, empty, particle_material, particle_texture, whole_material,
};
use crate::game::{AppState, Data};
use crate::{daynight, iso};

/// How far over the ground the glow lies, in world units, so that the ground's own faces do not
/// cut it.
const GROUND_LIFT: f32 = 0.5;

/// An object to give its look (`spells`): a fire skin, a hero's or a creature's, on its bearer,
/// or a flame of the fire spiral, a hero's or a creature's.
#[derive(Component, Clone, Copy)]
pub(crate) enum Look {
    Skin { hero: bool, bearer: Option<Entity> },
    Spiral { creature: bool },
}

impl Look {
    /// Its kind, the index of its fire: 0 a hero's skin, 1 a creature's, 2 a hero's spiral's
    /// flame, 3 a creature's.
    fn kind(self) -> usize {
        match self {
            Self::Skin { hero: true, .. } => 0,
            Self::Skin { hero: false, .. } => 1,
            Self::Spiral { creature: false } => 2,
            Self::Spiral { creature: true } => 3,
        }
    }
}

/// A look, which outlives its object while its flames burn out: its object while it lives, its
/// kind ([`Look::kind`]), a skin's bearer and the depth of its place in the order of drawing,
/// which its flames keep as they burn out (`fx::Orders`, #2178), its flames, their dice, its
/// place and the place before, its lamp, and its parts' meshes, the flames' and the glow's.
#[derive(Component)]
struct Skin {
    object: Option<Entity>,
    kind: usize,
    bearer: Option<Entity>,
    order: Option<InOrder>,
    flames: System,
    dice: Rng,
    place: Vec3,
    before: Option<Vec3>,
    lamp: Entity,
    parts: [Handle<Mesh>; 2],
}

/// The flames' systems by their kind, and their materials and the glow's (the fire skin's alone),
/// made as the first look shows; none where a texture is missing.
#[derive(Resource)]
struct Looks {
    fires: [particles::Fire; 4],
    materials: Option<[Option<Handle<Effect>>; 5]>,
}

impl Default for Looks {
    fn default() -> Self {
        Self {
            fires: [
                fire_skin(true),
                fire_skin(false),
                fire_circle(true),
                fire_circle(false),
            ],
            materials: None,
        }
    }
}

/// The index of the glow's material among the looks' materials.
const GLOW: usize = 4;

/// The seed of the looks' `rand()` (**estimate**: any).
const SEED: usize = 0x335;

/// A fire skin's look as a save keeps it with its object (#3777, `spells::SpellLook`): its kind,
/// whose (a skin's `hero`, a spiral's `creature`) and its bearer by its name, and its flames,
/// dice, place and the place before, none for one not shown yet.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
// Named apart from the other modules' saved looks, which the saves' layouts trace by name (#4097);
// RON writes no names.
#[serde(rename = "FireSkinLook")]
pub struct SavedLook {
    spiral: bool,
    hero: bool,
    // A save of the version 114 or older keeps no whose: its spiral takes the hero's look.
    #[serde(default)]
    creature: bool,
    #[serde(with = "crate::names::optional")]
    bearer: Option<Entity>,
    shown: Option<(System, Rng, Vec3, Option<Vec3>)>,
}

impl bevy::ecs::entity::MapEntities for SavedLook {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.bearer = self.bearer.map(|bearer| mapper.get_mapped(bearer));
    }
}

/// The look of the object `object` as a save keeps it, if it has one.
pub(crate) fn saved_look(world: &World, object: Entity) -> Option<SavedLook> {
    let (spiral, hero, creature, bearer) = match *world.get::<Look>(object)? {
        Look::Skin { hero, bearer } => (false, hero, false, bearer),
        Look::Spiral { creature } => (true, false, creature, None),
    };
    let shown = world.try_query::<&Skin>().and_then(|mut skins| {
        skins
            .iter(world)
            .find(|skin| skin.object == Some(object))
            .map(|skin| {
                (
                    skin.flames.clone(),
                    skin.dice.clone(),
                    skin.place,
                    skin.before,
                )
            })
    });
    Some(SavedLook {
        spiral,
        hero,
        creature,
        bearer,
        shown,
    })
}

/// Gives the loaded object `object` its look as the save kept it.
pub(crate) fn look_again(object: &mut EntityWorldMut<'_>, saved: SavedLook) {
    object.insert(if saved.spiral {
        Look::Spiral {
            creature: saved.creature,
        }
    } else {
        Look::Skin {
            hero: saved.hero,
            bearer: crate::names::found(saved.bearer),
        }
    });
    if let Some(shown) = saved.shown {
        object.insert(crate::fx::Resumes(shown));
    }
}

/// Gives each new object its look (`0x78BE10`, `0x775DF0`): an entity of its own, its lamp and
/// its parts.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources as arguments"
)]
fn show(
    mut commands: Commands,
    skins: Query<
        (
            Entity,
            &Look,
            &GlobalTransform,
            Option<&crate::fx::Resumes<(System, Rng, Vec3, Option<Vec3>)>>,
        ),
        Added<Look>,
    >,
    mut looks: ResMut<Looks>,
    (data, assets, mut materials, mut meshes): (
        Option<Res<Data>>,
        Res<AssetServer>,
        ResMut<Assets<Effect>>,
        ResMut<Assets<Mesh>>,
    ),
) {
    for (object, look, place, resumed) in &skins {
        let textures = looks.fires.each_ref().map(|fire| fire.texture);
        let made = looks
            .materials
            .get_or_insert_with(|| {
                let image = |name: &str| {
                    let image = data
                        .as_ref()
                        .and_then(|data| particle_texture(&data.0.assets, &assets, name));
                    if image.is_none() {
                        warn!("fire skins: no texture {name}; its part is not drawn");
                    }
                    image
                };
                let [hero, creature, spiral, creature_spiral] = textures.map(|name| {
                    image(name).map(|image| materials.add(particle_material(image, AlphaMode::Add)))
                });
                let glow = image(particles::FIRE_SKIN_GLOW_TEXTURE)
                    .map(|image| materials.add(whole_material(image)));
                [hero, creature, spiral, creature_spiral, glow]
            })
            .clone();
        let kind = look.kind();
        let place = place.translation();
        let lamp = commands
            .spawn((
                Transform::from_translation(place.with_y(0.0)),
                daynight::Light(looks.fires[kind].light),
                DespawnOnExit(AppState::InGame),
            ))
            .id();
        let skin = commands
            .spawn((
                Transform::IDENTITY,
                Visibility::default(),
                DespawnOnExit(AppState::InGame),
            ))
            .id();
        let parts = [meshes.add(empty()), meshes.add(empty())];
        let glow = made[GLOW]
            .clone()
            .filter(|_| matches!(look, Look::Skin { .. }));
        for (mesh, material) in parts.iter().zip([made[kind].clone(), glow]) {
            if let Some(material) = material {
                commands.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material),
                    Transform::IDENTITY,
                    NoFrustumCulling,
                    RenderLayers::layer(iso::UNTINTED),
                    ChildOf(skin),
                ));
            }
        }
        let index = usize::try_from(skin.index_u32()).unwrap_or(0);
        // A loaded look burns on as it burned (#3777).
        let (flames, dice, place, before) = match resumed {
            Some(crate::fx::Resumes(shown)) => shown.clone(),
            None => (
                System::new(looks.fires[kind].count),
                crate::seed::dice(SEED ^ index),
                place,
                None,
            ),
        };
        commands
            .entity(object)
            .remove::<crate::fx::Resumes<(System, Rng, Vec3, Option<Vec3>)>>();
        // On the layer its bearer, else its object, stands on as it is made, hidden with that
        // floor (#3843).
        let bearer = match *look {
            Look::Skin { bearer, .. } => bearer,
            Look::Spiral { .. } => None,
        };
        crate::buildings::take_layer(
            &mut commands,
            skin,
            bearer.into_iter().chain(std::iter::once(object)).collect(),
        );
        commands.entity(skin).insert(Skin {
            object: Some(object),
            kind,
            bearer,
            order: None,
            flames,
            dice,
            place,
            before,
            lamp,
            parts,
        });
    }
}

/// Runs each look a frame on (`0x78BB00`, `0x78BBA0`; `0x775A70`, `0x775BC0`): while its object
/// lives, flames at its place and, for a fire skin, the glow under it, both drawn at its bearer's
/// place in the order, each quad at its own depth from the root, as the original draws the system
/// after the creature it follows (#3458); a spiral's flames, which its moving object leaves over
/// many cells, each quad where a model's texel at its point of the cell under its centre lies, as
/// the original depth tests them against the creatures about them (#4080); then its flames burn
/// out and it goes, its lamp with it.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes its resources and queries as arguments"
)]
fn burn(
    mut commands: Commands,
    time: Res<Time>,
    looks: Res<Looks>,
    mut skins: Query<(Entity, &mut Skin)>,
    objects: Query<&GlobalTransform, With<Look>>,
    mut lamps: Query<&mut Transform, With<daynight::Light>>,
    mut meshes: ResMut<Assets<Mesh>>,
    orders: Orders,
) {
    let dt = time.delta_secs().min(0.1);
    for (entity, mut skin) in &mut skins {
        let skin = &mut *skin;
        let fire = &looks.fires[skin.kind];
        let burning = match skin.object.map(|object| objects.get(object)) {
            Some(Ok(place)) => {
                skin.place = place.translation();
                true
            }
            _ => {
                skin.object = None;
                false
            }
        };
        skin.flames.update(dt, &fire.layers);
        if burning {
            let before = skin.before.unwrap_or(skin.place);
            skin.flames.emit_along(
                &fire.blocks,
                &fire.layers,
                fire.count,
                (models(before), models(skin.place)),
                dt,
                &mut skin.dice,
            );
        }
        skin.before = Some(skin.place);
        // A skin at its bearer's place, each quad at its own depth from the root (#3458); a
        // spiral's glow at its object's place, each quad where a model's texel at its point of the
        // cell lies (#4080).
        if burning {
            skin.order = match skin.bearer {
                Some(bearer) => orders.borne_by(bearer),
                None => orders.drawn_at(skin.place),
            };
        }
        if !burning && skin.flames.particles.is_empty() {
            commands.entity(skin.lamp).despawn();
            commands.entity(entity).despawn();
            continue;
        }
        if let Ok(mut lamp) = lamps.get_mut(skin.lamp) {
            lamp.translation = skin.place.with_y(0.0);
        }
        if let Some(mut mesh) = meshes.get_mut(&skin.parts[0]) {
            let mut flames = crate::breath::wall_quads(fire, &skin.flames);
            if skin.bearer.is_some() {
                flames.in_order(skin.order, Vec3::ZERO);
            } else {
                let ground = skin.place.y;
                flames.in_cells(Vec3::ZERO, |centre| orders.drawn_at(centre.with_y(ground)));
            }
            flames.into_mesh(&mut mesh);
        }
        if let Some(mut mesh) = meshes.get_mut(&skin.parts[1]) {
            let mut glow = Quads::default();
            if burning && skin.kind < 2 {
                let s = iso::MODEL_SCALE;
                let (across, down) = iso::fx_axes();
                let half = particles::FIRE_SKIN_GLOW_HALF * s;
                let ground = skin.place + Vec3::Y * GROUND_LIFT;
                glow.push_corners(
                    [
                        ground + (-across - down) * half,
                        ground + (across - down) * half,
                        ground + (across + down) * half,
                        ground + (-across + down) * half,
                    ],
                    [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
                    particles::FIRE_SKIN_GLOW_COLOURS[skin.kind],
                );
            }
            glow.in_order(skin.order, Vec3::ZERO);
            glow.into_mesh(&mut mesh);
        }
    }
}

/// The fire skins' and the fire spiral's looks.
pub struct FireSkinsPlugin;

impl Plugin for FireSkinsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Looks>().add_systems(
            Update,
            (show, burn)
                .chain()
                .in_set(Playing)
                .run_if(in_state(AppState::InGame)),
        );
    }
}
