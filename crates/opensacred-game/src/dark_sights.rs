//! The Dark Elf's sights of the hit sparks' class that are no hits (864, #2923;
//! docs/re/effects.md, "The hit sparks"): the magic circle that turns under each creature the
//! viper 1042 holds, for its seconds (`making`); the symbol of a turned spell's largest kind under
//! each creature the spellproof 1046 strikes, fading over 1.33 s (`spells`); the boons 1047
//! and 1048's crackle of red or yellow lightning at each hand, for the boon's seconds, in a glow
//! (`making`); and the fear's symbol under a creature that the banishing circle takes, fading
//! (`spells`); all of them lighting the night about them (`opensacred_rules::particles::
//! DarkSight`).

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers, VisibilitySystems};
use bevy::prelude::*;
use opensacred_rules::particles::{
    DARK_GLOW, DARK_LIGHTNING, DARK_LIGHTNING_GRID, DARK_SIGHT_HALF, DARK_SIGHT_LIGHT, DarkSight,
    DarkSightKind,
};
use opensacred_rules::spawning::Rng;

use crate::bolt_looks::{models, world};
use crate::frame::{Playing, Unpaused};
use crate::fx::{
    BoneMesh, BoneMeshes, Effect, LaidApart, Quads, empty, particle_material, particle_texture,
    whole_material,
};
use crate::game::{AppState, Data};
use crate::iso;
use crate::terror_sprinters::flat;

/// A sight asked for: its bearer, its kind, its seconds, the bone it sits at (its root where
/// none), and whether it follows its bearer rather than staying where it is first placed.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Sight {
    pub bearer: Entity,
    pub kind: DarkSightKind,
    pub seconds: f32,
    pub bone: Option<&'static str>,
    pub follows: bool,
}

/// A sight's entity, to spawn.
pub(crate) fn sight(sight: Sight) -> impl Bundle {
    (
        sight,
        Transform::default(),
        Visibility::default(),
        crate::daynight::Light(DARK_SIGHT_LIGHT),
        DespawnOnExit(AppState::InGame),
    )
}

/// A sight shown: its state, its place once placed, and its meshes, the flat quad's, the bolts'
/// and the glow's.
#[derive(Component)]
struct Shown {
    sight: DarkSight,
    placed: Option<Vec3>,
    meshes: [Handle<Mesh>; 3],
}

/// A Dark Elf sight (864) as a save keeps it (#7385; docs/decisions/drawing.md, "Effects in
/// flight kept through a load").
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "SavedDarkSight")]
pub struct SavedLook {
    /// Creature the sight belongs to, if still present in the world.
    #[serde(with = "crate::names::optional")]
    bearer: Option<Entity>,
    /// Visual variant (1042 circle, 1046 symbol, 16 fear, or 1047/1048 crackle).
    kind: DarkSightKind,
    /// Active duration in seconds passed when the sight was created.
    seconds: f32,
    /// Optional attachment bone name (hand bone for crackles).
    bone: Option<String>,
    /// Whether the sight follows its bearer (`0x200`) rather than staying where placed.
    follows: bool,
    /// Current particle, fade, and clock state of the sight.
    sight: DarkSight,
    /// World position once placed, allowing placed sights to outlive their bearer.
    placed: Option<Vec3>,
    /// Building floor layer kept for placed sights across save/load.
    layered: Option<crate::buildings::Layered>,
}

impl bevy::ecs::entity::MapEntities for SavedLook {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.bearer = self.bearer.map(|bearer| mapper.get_mapped(bearer));
    }
}

/// Resolves a saved bone name back to its static bone identifier.
fn saved_bone(name: &str) -> Option<&'static str> {
    match name {
        "Bip01 L Finger3" => Some("Bip01 L Finger3"),
        "Bip01 R Finger3" => Some("Bip01 R Finger3"),
        _ => None,
    }
}

/// The Dark Elf sights in `world` as a save keeps them (#7385).
pub(crate) fn saved(world: &mut World) -> Vec<SavedLook> {
    let mut query = world.query::<(&Sight, &Shown, Option<&crate::buildings::Layered>)>();
    let entries: Vec<(
        Sight,
        DarkSight,
        Option<Vec3>,
        Option<crate::buildings::Layered>,
    )> = query
        .iter(world)
        .map(|(ask, shown, layered)| (*ask, shown.sight.clone(), shown.placed, layered.copied()))
        .collect();
    entries
        .into_iter()
        .map(|(ask, sight, placed, layered)| SavedLook {
            bearer: world.get_entity(ask.bearer).is_ok().then_some(ask.bearer),
            kind: ask.kind,
            seconds: ask.seconds,
            bone: ask.bone.map(str::to_owned),
            follows: ask.follows,
            sight,
            placed,
            layered,
        })
        .collect()
}

/// Makes a loaded save's Dark Elf sights again (#7385); following sights whose bearer is gone are
/// left out, while placed sights with a saved world position finish fading on their own.
pub(crate) fn again(world: &mut World, looks: Vec<SavedLook>) {
    for saved in looks {
        let bearer = crate::names::found(saved.bearer);
        if saved.follows && bearer.is_none() {
            continue;
        }
        if !saved.follows && saved.placed.is_none() && bearer.is_none() {
            continue;
        }
        let mut entity = world.spawn((
            sight(Sight {
                bearer: bearer.unwrap_or(Entity::PLACEHOLDER),
                kind: saved.kind,
                seconds: saved.seconds,
                bone: saved.bone.as_deref().and_then(saved_bone),
                follows: saved.follows,
            }),
            crate::fx::Resumes((saved.sight, saved.placed)),
        ));
        if let Some(layered) = saved.layered {
            entity.insert(layered);
        }
    }
}

/// The sights' materials by texture, made as first asked; none where a texture is missing.
#[derive(Resource, Default)]
struct Materials(Vec<(&'static str, Option<Handle<Effect>>)>);

impl Materials {
    fn of(
        &mut self,
        texture: &'static str,
        make: impl Fn(Handle<Image>) -> Effect,
        (data, assets, effects): (Option<&Data>, &AssetServer, &mut Assets<Effect>),
    ) -> Option<Handle<Effect>> {
        if let Some((_, material)) = self.0.iter().find(|(name, _)| *name == texture) {
            return material.clone();
        }
        let image = data.and_then(|data| particle_texture(&data.0.assets, assets, texture));
        if image.is_none() {
            warn!("dark sights: no texture {texture}; it is not drawn");
        }
        let material = image.map(|image| effects.add(make(image)));
        self.0.push((texture, material.clone()));
        material
    }
}

/// The sights' dice (`rand()`; **estimate**: any seed).
#[derive(Resource)]
struct Dice(Rng);

impl Default for Dice {
    fn default() -> Self {
        Self(crate::seed::dice(0x864))
    }
}

/// Gives each new sight its state and its meshes (`0x794CE0`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments, grouped"
)]
fn make(
    mut commands: Commands,
    sights: Query<
        (
            Entity,
            &Sight,
            Option<&crate::fx::Resumes<(DarkSight, Option<Vec3>)>>,
            Has<crate::buildings::Layered>,
        ),
        Without<Shown>,
    >,
    (data, assets, mut made): (Option<Res<Data>>, Res<AssetServer>, ResMut<Materials>),
    (mut effects, mut meshes): (ResMut<Assets<Effect>>, ResMut<Assets<Mesh>>),
) {
    for (entity, ask, resumed, has_layered) in &sights {
        let (state, placed) = match resumed {
            Some(crate::fx::Resumes((sight, placed))) => (sight.clone(), *placed),
            None => (DarkSight::new(ask.kind, ask.seconds), None),
        };
        let flat = state.flat().and_then(|flat| {
            let make: fn(Handle<Image>) -> Effect = if flat.whole {
                whole_material
            } else {
                |image| particle_material(image, AlphaMode::Blend)
            };
            made.of(flat.texture, make, (data.as_deref(), &assets, &mut effects))
        });
        let crackles = matches!(ask.kind, DarkSightKind::Crackle { .. });
        let (bolts, glow) = if crackles {
            (
                made.of(
                    DARK_LIGHTNING,
                    |image| particle_material(image, AlphaMode::Add),
                    (data.as_deref(), &assets, &mut effects),
                ),
                made.of(
                    DARK_GLOW,
                    whole_material,
                    (data.as_deref(), &assets, &mut effects),
                ),
            )
        } else {
            (None, None)
        };
        let parts: [Handle<Mesh>; 3] = std::array::from_fn(|_| meshes.add(empty()));
        let mut shown = commands.entity(entity);
        shown.remove::<crate::fx::Resumes<(DarkSight, Option<Vec3>)>>();
        for (mesh, material) in parts.iter().zip([flat, bolts, glow]) {
            if let Some(material) = material {
                shown.with_child((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material),
                    Transform::IDENTITY,
                    NoFrustumCulling,
                    RenderLayers::layer(iso::UNTINTED),
                    BoneMesh,
                ));
            }
        }
        shown.insert(Shown {
            sight: state,
            placed,
            meshes: parts,
        });
        if ask.follows {
            crate::buildings::follow_layer(&mut commands, entity, vec![ask.bearer]);
        } else if !has_layered {
            crate::buildings::take_layer(&mut commands, entity, vec![ask.bearer]);
        }
        debug!(
            "dark sights: {:?} on {} for {} s",
            ask.kind, ask.bearer, ask.seconds
        );
    }
}

/// Runs and draws each sight a frame on at its bearer's bone, or where it was placed
/// (`0x7946A0`, `0x794820`); it goes as it ends or with its bearer.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments, grouped"
)]
fn run(
    mut commands: Commands,
    time: Res<Time>,
    mut shown: Query<
        (
            Entity,
            &Sight,
            &mut Shown,
            (&mut Transform, &mut GlobalTransform),
        ),
        LaidApart,
    >,
    places: Query<&GlobalTransform, (Without<Shown>, Without<BoneMesh>)>,
    (children, bones, worn): (
        Query<&Children>,
        Query<(&Name, &GlobalTransform)>,
        crate::making::Worn,
    ),
    (mut dice, mut meshes, orders, mut laid): (
        ResMut<Dice>,
        ResMut<Assets<Mesh>>,
        crate::fx::Orders,
        BoneMeshes,
    ),
) {
    let dt = time.delta_secs().min(0.1);
    let s = iso::MODEL_SCALE;
    for (entity, ask, mut look, (mut transform, mut global)) in &mut shown {
        let look = &mut *look;
        let bearer = places.get(ask.bearer).ok();
        let crackle = matches!(ask.kind, DarkSightKind::Crackle { .. });
        let origin = match look.placed {
            Some(placed) if !ask.follows => placed,
            _ => {
                let Some(bearer) = bearer else {
                    commands.entity(entity).despawn();
                    continue;
                };
                if crackle {
                    bearer.translation()
                } else {
                    ask.bone
                        .and_then(|name| {
                            crate::making::bone(ask.bearer, &[name], &children, (&bones, &worn))
                        })
                        .unwrap_or_else(|| bearer.translation())
                }
            }
        };
        let emit_at = if crackle {
            let hand = ask
                .bone
                .and_then(|name| {
                    crate::making::bone(ask.bearer, &[name], &children, (&bones, &worn))
                })
                .unwrap_or(origin);
            models(hand - origin)
        } else {
            [0.0; 3]
        };
        if !look.sight.update(dt, emit_at, &mut dice.0) {
            commands.entity(entity).despawn();
            continue;
        }
        look.placed = Some(origin);
        crate::fx::lay(
            origin,
            (&mut transform, &mut global),
            children.get(entity).ok(),
            &mut laid,
        );
        let order = if ask.follows {
            orders.borne_by(ask.bearer)
        } else {
            orders.at(origin)
        };
        let [flat_mesh, bolts_mesh, glow_mesh] = &look.meshes;
        let mut quads = Quads::default();
        if let Some(flat_quad) = look.sight.flat() {
            quads.push_corners(
                flat(DARK_SIGHT_HALF, flat_quad.turn),
                [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
                flat_quad.colour,
            );
        }
        if let Some(mut mesh) = meshes.get_mut(flat_mesh) {
            quads.in_order(order, origin);
            quads.into_mesh(&mut mesh);
        }
        let mut bolts = Quads::default();
        let mut glow = Quads::default();
        if let DarkSightKind::Crackle { red } = ask.kind {
            let grid = f32::from(DARK_LIGHTNING_GRID);
            for bolt in &look.sight.system.particles {
                // Its frame of the grid by its age.
                let frame = opensacred_rules::particles::age_frame(bolt.life, DARK_LIGHTNING_GRID);
                let corner = Vec2::new(
                    f32::from(frame % DARK_LIGHTNING_GRID),
                    f32::from(frame / DARK_LIGHTNING_GRID),
                ) / grid;
                bolts.push_footed(
                    world(bolt.place),
                    bolt.size * s,
                    bolt.angle,
                    (corner, 1.0 / grid),
                    DarkSight::crackle_colour(red, bolt.life),
                );
            }
            let roll = f32::from(u16::try_from(dice.0.below(32_768)).unwrap_or(0)) / 32_768.0;
            if let Some((half, colour)) = look.sight.glow(roll) {
                glow.push_facing(world(emit_at), half * s, [colour; 4]);
            }
        }
        for (mut quads, mesh) in [bolts, glow].into_iter().zip([bolts_mesh, glow_mesh]) {
            if let Some(mut mesh) = meshes.get_mut(mesh) {
                quads.in_order(order, origin);
                quads.into_mesh(&mut mesh);
            }
        }
    }
}

/// The Dark Elf's sights.
pub struct DarkSightsPlugin;

impl Plugin for DarkSightsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dice>()
            .init_resource::<Materials>()
            .add_systems(
                Update,
                make.in_set(Playing)
                    .in_set(Unpaused)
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
    use crate::fx::tests::{looks_app, tick};

    #[test]
    fn crackle_bolts_trail_in_bearer_space_and_placed_symbol_outlives_bearer() {
        let mut app = looks_app();
        app.init_resource::<Dice>().init_resource::<Materials>();
        let world = app.world_mut();
        let bearer = world
            .spawn(GlobalTransform::from_xyz(100.0, 0.0, 50.0))
            .id();
        let hand = world
            .spawn((
                Name::new("Bip01 L Finger3"),
                GlobalTransform::from_xyz(110.0, 20.0, 50.0),
                ChildOf(bearer),
            ))
            .id();
        let crackle = world
            .spawn(sight(Sight {
                bearer,
                kind: DarkSightKind::Crackle { red: true },
                seconds: 1.0,
                bone: Some("Bip01 L Finger3"),
                follows: true,
            }))
            .id();
        let placed = world
            .spawn(sight(Sight {
                bearer,
                kind: DarkSightKind::Symbol(0),
                seconds: 0.0,
                bone: None,
                follows: false,
            }))
            .id();
        world.run_system_cached(make).unwrap();
        tick(world, 0.05);
        world.run_system_cached(run).unwrap();
        // Crackle origin sits at bearer's root (100, 0, 50), not the hand.
        assert_eq!(
            world.get::<Transform>(crackle).unwrap().translation,
            Vec3::new(100.0, 0.0, 50.0)
        );
        let first_place = world.get::<Shown>(crackle).unwrap().sight.system.particles[0].place;
        // Move hand +100 along world X while bearer stays still: existing bolts keep old offset!
        world
            .entity_mut(hand)
            .insert(GlobalTransform::from_xyz(210.0, 20.0, 50.0));
        tick(world, 0.05);
        world.run_system_cached(run).unwrap();
        let particles = &world.get::<Shown>(crackle).unwrap().sight.system.particles;
        assert_eq!(
            particles[0].place, first_place,
            "existing crackle bolt must trail at its emission offset in bearer space"
        );
        let last_world = crate::bolt_looks::world(particles.last().unwrap().place);
        assert!(
            last_world.x > 70.0 && (last_world.y - 20.0).abs() < 1e-2,
            "new crackle bolt interpolates toward moved hand offset: {last_world}"
        );
        // Despawning bearer ends following crackle, while placed 1046 finishes its ~1.33 s fade.
        world.despawn(bearer);
        tick(world, 0.1);
        world.run_system_cached(run).unwrap();
        assert!(world.get_entity(crackle).is_err());
        assert!(world.get_entity(placed).is_ok());
        for _ in 0..10 {
            tick(world, 0.1);
            world.run_system_cached(run).unwrap();
        }
        assert!(world.get_entity(placed).is_ok());
        for _ in 0..4 {
            tick(world, 0.1);
            world.run_system_cached(run).unwrap();
        }
        assert!(world.get_entity(placed).is_err());
    }

    #[test]
    fn dark_sights_attach_building_layers_and_round_trip_through_saves() {
        let mut app = looks_app();
        app.init_resource::<Dice>()
            .init_resource::<Materials>()
            .init_resource::<crate::buildings::Buildings>()
            .insert_resource(crate::terrain::Heights::built_house());
        let world = app.world_mut();
        let floor = crate::buildings::Layered {
            building: Some((4, 4)),
            layer: 1,
            open: false,
        };
        let bearer = world
            .spawn((GlobalTransform::from_xyz(100.0, 0.0, 50.0), floor))
            .id();
        let crackle = world
            .spawn(sight(Sight {
                bearer,
                kind: DarkSightKind::Crackle { red: true },
                seconds: 2.0,
                bone: Some("Bip01 L Finger3"),
                follows: true,
            }))
            .id();
        let placed = world
            .spawn(sight(Sight {
                bearer,
                kind: DarkSightKind::Symbol(2),
                seconds: 0.0,
                bone: None,
                follows: false,
            }))
            .id();
        world.run_system_cached(make).unwrap();
        tick(world, 0.25);
        world.run_system_cached(run).unwrap();

        // Following crackle tracks bearer's layer; placed symbol takes initial floor without LayerOf.
        assert_eq!(
            world.get::<crate::buildings::Layered>(crackle),
            Some(&floor)
        );
        assert_eq!(
            world.get::<crate::buildings::LayerOf>(crackle),
            Some(&crate::buildings::LayerOf(bearer))
        );
        assert_eq!(world.get::<crate::buildings::Layered>(placed), Some(&floor));
        assert!(world.get::<crate::buildings::LayerOf>(placed).is_none());

        // Snapshot both live crackle and placed symbol (with bearer still alive for crackle).
        let mut saved_list = saved(world);
        assert_eq!(saved_list.len(), 2);
        let crackle_before = world.get::<Shown>(crackle).unwrap().sight.clone();
        let placed_before = world.get::<Shown>(placed).unwrap().sight.clone();

        // Round-trip through RON via names::Saving/Loading style mapping on placeholder IDs.
        let mut refs = crate::names::Refs::default();
        let mut mapped = crate::names::mapped(
            saved_list.clone(),
            &mut crate::names::Saving {
                world,
                refs: &mut refs,
            },
        );
        let text = ron::to_string(&mapped).expect("SavedDarkSight serializes");
        let decoded: Vec<SavedLook> = ron::from_str(&text).expect("SavedDarkSight deserializes");
        assert_eq!(decoded, mapped);

        // Restore into a fresh world with a live bearer for crackle.
        let mut fresh = looks_app();
        fresh
            .init_resource::<Dice>()
            .init_resource::<Materials>()
            .init_resource::<crate::buildings::Buildings>();
        let restored_bearer = fresh
            .world_mut()
            .spawn((GlobalTransform::from_xyz(100.0, 0.0, 50.0), floor))
            .id();
        for entry in &mut saved_list {
            if entry.follows {
                entry.bearer = Some(restored_bearer);
            } else {
                // Placed sight survives even when bearer is gone.
                entry.bearer = None;
            }
        }
        again(fresh.world_mut(), saved_list);
        fresh.world_mut().run_system_cached(make).unwrap();
        let mut q = fresh.world_mut().query::<(
            &Sight,
            &Shown,
            Option<&crate::buildings::Layered>,
            Option<&crate::buildings::LayerOf>,
        )>();
        let restored: Vec<_> = q
            .iter(fresh.world())
            .map(|(ask, shown, layered, of)| {
                (
                    *ask,
                    shown.sight.clone(),
                    shown.placed,
                    layered.copied(),
                    of.copied(),
                )
            })
            .collect();
        assert_eq!(restored.len(), 2);
        let (r_crackle, r_crackle_sight, _, r_crackle_layer, r_crackle_of) = restored
            .iter()
            .find(|(ask, ..)| ask.follows)
            .expect("following crackle restored");
        assert_eq!(r_crackle.bone, Some("Bip01 L Finger3"));
        assert_eq!(*r_crackle_sight, crackle_before);
        assert_eq!(*r_crackle_layer, Some(floor));
        assert_eq!(
            *r_crackle_of,
            Some(crate::buildings::LayerOf(restored_bearer))
        );

        let (_, r_placed_sight, r_placed_at, r_placed_layer, r_placed_of) = restored
            .iter()
            .find(|(ask, ..)| !ask.follows)
            .expect("placed symbol restored without bearer");
        assert_eq!(*r_placed_sight, placed_before);
        assert_eq!(*r_placed_at, Some(Vec3::new(100.0, 0.0, 50.0)));
        assert_eq!(*r_placed_layer, Some(floor));
        assert!(r_placed_of.is_none());

        // Following crackle with missing bearer (`Entity::PLACEHOLDER`) is skipped on load.
        let mut skipped = looks_app();
        skipped.init_resource::<Dice>().init_resource::<Materials>();
        mapped.retain(|entry| entry.follows);
        for entry in &mut mapped {
            entry.bearer = Some(Entity::PLACEHOLDER);
        }
        again(skipped.world_mut(), mapped);
        assert_eq!(
            skipped
                .world_mut()
                .query::<&Sight>()
                .iter(skipped.world())
                .count(),
            0
        );
    }
}
