//! The Gladiator's arts' sights (#1092; docs/re/effects.md, "The Gladiator's sights"): as the
//! clip of his hand of god (1012), his awe (1014) or his heroism (1015) starts,
//! `cParticleSystem_glad_sm_cast` (803) shows at him: the hand of god's pale green sparks shed at
//! his right hand for 2.6 s, each left where it is born, under a swelling green glow; the awe's five
//! white snowflake auras on the ground about his feet, one after another, each held a second and
//! fading; the heroism's burst of sparks from his right hand, drawn back to it under a green
//! star. All untinted by the night and drawn at his place in the order, each quad at its own
//! depth from his root, as the original draws the system after the creature it follows
//! (`fx::Orders::borne_by`, #3458) (`opensacred_rules::particles::GladSight`).
//!
//! The awe made on a follower of his shows at that friend (#3124).

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers, VisibilitySystems};
use bevy::prelude::*;
use opensacred_rules::particles::{GLAD_BONE, GLAD_GREEN, GLAD_TEXTURES, GladSight, glad_green};

use crate::bolt_looks::{models, world};
use crate::frame::{Playing as Running, Unpaused};
use crate::fx::{
    Effect, Orders, Quads, empty, particle_material, particle_texture, whole_material,
};
use crate::game::{AppState, Data};
use crate::iso;
use crate::making::{Making, Playing};
use crate::spawning::Rng;

/// The sights' dice (`rand()`).
#[derive(Resource)]
struct Dice(Rng);

impl Default for Dice {
    fn default() -> Self {
        Self(crate::seed::dice(0x803))
    }
}

/// The Gladiator's awe, which shows about its target, himself or a friend (#3124).
const AWE: u16 = 1014;

/// The sights' materials, made as the first asks, none where a texture is missing: the sparks,
/// the hand of god's glow and the heroism's star added whole, the awe's auras laid over by their
/// alpha.
#[derive(Resource, Default)]
struct Looks(Option<[Option<Handle<Effect>>; 4]>);

/// A sight that shows: its Gladiator, its look, and its meshes, the sparks', the glow's, the
/// auras' and the star's.
#[derive(Component)]
struct Sight {
    caster: Entity,
    look: GladSight,
    meshes: [Handle<Mesh>; 4],
}

/// A saved Gladiator sight waiting to spawn on its creature without waiting for `Added<Playing>`
/// (#7343).
#[derive(Component)]
struct Unmade {
    caster: Entity,
    look: GladSight,
}

/// Marks a sight's creature whose saved sight was queued on load while `Playing` was also
/// restored, so [`start`] does not spawn a duplicate on the first frame.
#[derive(Component)]
struct JustResumed;

/// A Gladiator's sight as a save keeps it (#3777, #7343): the creature it shows on (`caster`)
/// and its look.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "SavedGladSight")]
pub struct SavedSight {
    #[serde(with = "crate::names::required")]
    caster: Entity,
    look: GladSight,
}

impl bevy::ecs::entity::MapEntities for SavedSight {
    fn map_entities<E: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut E) {
        self.caster = mapper.get_mapped(self.caster);
    }
}

/// All active Gladiator sights in `world` as a save keeps them (#3777, #7343).
pub(crate) fn saved(world: &mut World) -> Vec<SavedSight> {
    let mut sights = world.query::<&Sight>();
    sights
        .iter(world)
        .map(|sight| SavedSight {
            caster: sight.caster,
            look: sight.look.clone(),
        })
        .collect()
}

/// Resumes a loaded save's Gladiator sights on their creatures (#3777, #7343) without waiting
/// for `Added<Playing>`, falling back to the legacy single hero sight for pre-v176 saves.
pub(crate) fn again(world: &mut World, sights: Vec<SavedSight>, legacy: Option<GladSight>) {
    let any_playing = world.query::<&Playing>().iter(world).next().is_some();
    let entries: Vec<(Entity, GladSight)> = if !sights.is_empty() {
        sights
            .into_iter()
            .filter_map(|saved| Some((crate::names::found(Some(saved.caster))?, saved.look)))
            .collect()
    } else if let Some(look) = legacy {
        let mut heroes = world.query_filtered::<Entity, With<crate::hero::Body>>();
        heroes
            .iter(world)
            .next()
            .map(|hero| vec![(hero, look)])
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    for (caster, look) in entries {
        if world.get_entity(caster).is_err() {
            continue;
        }
        world.spawn((Unmade { caster, look }, DespawnOnExit(AppState::InGame)));
        if any_playing && let Ok(mut entity) = world.get_entity_mut(caster) {
            entity.insert(JustResumed);
        }
    }
}

/// Spawns one Gladiator sight entity for `at` with `look`.
fn spawn_sight(
    commands: &mut Commands,
    (at, look): (Entity, GladSight),
    (data, assets, looks): (Option<&Data>, &AssetServer, &mut Looks),
    (effects, meshes): (&mut Assets<Effect>, &mut Assets<Mesh>),
) {
    let materials = looks
        .0
        .get_or_insert_with(|| {
            let mut material = |name: &str, whole: bool| {
                let image = data.and_then(|data| particle_texture(&data.0.assets, assets, name));
                if image.is_none() {
                    warn!("glad sights: no texture {name}; its part is not drawn");
                }
                image.map(|image| {
                    effects.add(if whole {
                        whole_material(image)
                    } else {
                        particle_material(image, AlphaMode::Blend)
                    })
                })
            };
            let [sparks, glow, aura, star] = GLAD_TEXTURES;
            [
                material(sparks, true),
                material(glow, true),
                material(aura, false),
                material(star, true),
            ]
        })
        .clone();
    let parts: [Handle<Mesh>; 4] = std::array::from_fn(|_| meshes.add(empty()));
    let mut sight = commands.spawn((
        Transform::IDENTITY,
        Visibility::default(),
        DespawnOnExit(AppState::InGame),
    ));
    for (mesh, material) in parts.iter().zip(materials) {
        if let Some(material) = material {
            sight.with_child((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                Transform::IDENTITY,
                NoFrustumCulling,
                RenderLayers::layer(iso::UNTINTED),
            ));
        }
    }
    sight.insert(Sight {
        caster: at,
        look,
        meshes: parts,
    });
}

/// Spawns loaded Gladiator sights queued by [`again`] immediately on their creatures.
fn resume(
    mut commands: Commands,
    unmade: Query<(Entity, &Unmade)>,
    places: Query<&GlobalTransform>,
    (data, assets, mut looks): (Option<Res<Data>>, Res<AssetServer>, ResMut<Looks>),
    (mut effects, mut meshes): (ResMut<Assets<Effect>>, ResMut<Assets<Mesh>>),
) {
    for (entity, unmade) in &unmade {
        commands.entity(entity).despawn();
        if !places.contains(unmade.caster) {
            continue;
        }
        spawn_sight(
            &mut commands,
            (unmade.caster, unmade.look.clone()),
            (data.as_deref(), &assets, &mut looks),
            (&mut effects, &mut meshes),
        );
    }
}

/// Makes the sight of each of the Gladiator's three arts whose clip starts (`0x5035A1`,
/// `0x5036A0`, `0x50375D`: the event `0x41`, at the art's first run).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries with their filters"
)]
fn start(
    mut commands: Commands,
    started: Query<(Entity, &Making, Option<&crate::hero::Body>), Added<Playing>>,
    resumed: Query<Entity, With<JustResumed>>,
    creatures: Query<
        (&crate::ai::Mind, &crate::fight::Health),
        (Without<crate::npcs::Dies>, Without<crate::hero::Body>),
    >,
    (followers, ways): (
        Query<&crate::followers::Follower>,
        Query<&crate::crowd::InTheWay>,
    ),
    (data, assets, mut looks): (Option<Res<Data>>, Res<AssetServer>, ResMut<Looks>),
    (mut effects, mut meshes): (ResMut<Assets<Effect>>, ResMut<Assets<Mesh>>),
) {
    for (caster, making, body) in &started {
        // The awe about the friend it is made on, its root (`0x5490B0`, #3124), re-verified
        // against alive, non-hostile, follower and matching building floor at act start.
        let caster_level = body.and_then(crate::hero::Body::level);
        let at = if making.art == AWE
            && making.target != caster
            && creatures
                .get(making.target)
                .is_ok_and(|(mind, health)| health.current > 0 && !mind.hostile())
            && followers
                .get(making.target)
                .is_ok_and(|follower| follower.master == caster)
            && ways.get(making.target).ok().and_then(|way| way.level) == caster_level
        {
            making.target
        } else {
            caster
        };
        if resumed.contains(at) {
            continue;
        }
        let Some(look) = GladSight::new(making.art) else {
            continue;
        };
        spawn_sight(
            &mut commands,
            (at, look),
            (data.as_deref(), &assets, &mut looks),
            (&mut effects, &mut meshes),
        );
        debug!("glad sights: {caster}'s {} shows", making.art);
    }
    for entity in &resumed {
        commands.entity(entity).remove::<JustResumed>();
    }
}

/// Runs each sight a frame on (`0x78F6E0`) and draws it (`0x78F890`): the sparks facing the
/// camera in the green ramp of their life, the glow or the star at his right hand, the auras flat
/// on the ground at his root, white at their alpha; it goes once it is over, or with him.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments, grouped"
)]
fn run(
    mut commands: Commands,
    time: Res<Time>,
    mut sights: Query<(Entity, &mut Sight)>,
    (places, children, bones, worn): (
        Query<&GlobalTransform>,
        Query<&Children>,
        Query<(&Name, &GlobalTransform)>,
        crate::making::Worn,
    ),
    (mut dice, mut meshes): (ResMut<Dice>, ResMut<Assets<Mesh>>),
    orders: Orders,
) {
    let dt = time.delta_secs().min(0.1);
    let s = iso::MODEL_SCALE;
    let ramp = glad_green();
    let (across, depth) = iso::fx_axes();
    for (entity, mut sight) in &mut sights {
        let sight = &mut *sight;
        let Ok(root) = places.get(sight.caster).map(GlobalTransform::translation) else {
            commands.entity(entity).despawn();
            continue;
        };
        let hand = crate::making::bone(sight.caster, &[GLAD_BONE], &children, (&bones, &worn))
            .unwrap_or(root);
        sight.look.update(dt, models(hand), &mut dice.0);
        if sight.look.done() {
            commands.entity(entity).despawn();
            continue;
        }
        let whole = (Vec2::ZERO, 1.0);
        let mut quads: [Quads; 4] = std::array::from_fn(|_| Quads::default());
        for spark in &sight.look.system.particles {
            quads[0].push(
                world(spark.place),
                spark.size * s,
                0.0,
                whole,
                ramp.at(spark.life),
            );
        }
        if let Some((half, star)) = sight.look.glow() {
            quads[if star { 3 } else { 1 }].push(hand, half * s, 0.0, whole, GLAD_GREEN);
        }
        for (half, turn, alpha) in sight.look.auras() {
            let (sin, cos) = turn.sin_cos();
            let corner = |x: f32, y: f32| {
                root + (across * (x * cos + y * sin) + depth * (y * cos - x * sin)) * half * s
                    + Vec3::Y * crate::iso::GROUND_LIFT
            };
            quads[2].push_corners(
                [
                    corner(-1.0, -1.0),
                    corner(1.0, -1.0),
                    corner(1.0, 1.0),
                    corner(-1.0, 1.0),
                ],
                [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
                [1.0, 1.0, 1.0, alpha],
            );
        }
        let order = orders.borne_by(sight.caster);
        for (handle, mut part) in sight.meshes.iter().zip(quads) {
            if let Some(mut mesh) = meshes.get_mut(handle) {
                part.in_order(order, Vec3::ZERO);
                part.into_mesh(&mut mesh);
            }
        }
    }
}

/// The Gladiator's arts' sights.
pub struct GladSightsPlugin;

impl Plugin for GladSightsPlugin {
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
    fn saved_glad_sights_preserve_all_casters_and_resume_without_playing() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Effect>()
            .init_asset::<Mesh>()
            .init_resource::<Looks>()
            .init_resource::<Dice>()
            .add_systems(Update, (resume, start).chain());

        let hero = app
            .world_mut()
            .spawn((
                crate::hero::Body::standing(),
                GlobalTransform::from_translation(Vec3::ZERO),
            ))
            .id();
        let friend = app
            .world_mut()
            .spawn(GlobalTransform::from_translation(Vec3::new(10.0, 0.0, 0.0)))
            .id();
        let mut hand = GladSight::new(1012).expect("hand of god");
        hand.update(0.8, [0.0; 3], &mut Rng::of(1, 2, 3));
        let mut awe = GladSight::new(AWE).expect("awe");
        awe.update(0.5, [0.0; 3], &mut Rng::of(4, 5, 6));
        let empty_parts = || std::array::from_fn(|_| Handle::default());
        app.world_mut().spawn(Sight {
            caster: hero,
            look: hand.clone(),
            meshes: empty_parts(),
        });
        app.world_mut().spawn(Sight {
            caster: friend,
            look: awe.clone(),
            meshes: empty_parts(),
        });

        let kept = saved(app.world_mut());
        assert_eq!(kept.len(), 2);
        for entity in app
            .world_mut()
            .query_filtered::<Entity, With<Sight>>()
            .iter(app.world())
            .collect::<Vec<_>>()
        {
            app.world_mut().entity_mut(entity).despawn();
        }

        // Reload without `Playing`: both sights must resume immediately on their own casters.
        again(app.world_mut(), kept, None);
        app.update();
        let mut resumed: Vec<_> = app
            .world_mut()
            .query::<&Sight>()
            .iter(app.world())
            .map(|s| (s.caster, s.look.clone()))
            .collect();
        resumed.sort_by_key(|(caster, _)| *caster);
        let mut expected = vec![(hero, hand.clone()), (friend, awe.clone())];
        expected.sort_by_key(|(caster, _)| *caster);
        assert_eq!(resumed, expected);

        // A later cast of 1015 (heroism) starts fresh without being hijacked.
        app.world_mut().entity_mut(hero).insert((
            Making {
                art: 1015,
                target: hero,
                point: None,
                level: None,
            },
            Playing::stand_in(hero),
        ));
        app.update();
        let all: Vec<_> = app
            .world_mut()
            .query::<&Sight>()
            .iter(app.world())
            .collect();
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn awe_1014_sight_falls_back_to_caster_unless_target_is_same_floor_living_follower() {
        // #7523: `glad_sights::start` verifies `0x5490B0` (living, non-hostile, `Follower`, same
        // building floor) for `AWE` (1014), falling back to `caster` otherwise.
        let check = |hostile: bool, follower: bool, floor: crate::terrain::Level| -> bool {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .init_resource::<Assets<Effect>>()
                .init_resource::<Assets<Mesh>>()
                .init_resource::<Looks>()
                .add_systems(Update, start);
            let hero = app.world_mut().spawn(crate::hero::Body::standing()).id();
            let mut mind =
                crate::ai::Mind::new(Vec3::ZERO, 0, (false, false), None, [70.0, 180.0], (76, 8));
            mind.turned = !hostile;
            let mut target_cmd = app.world_mut().spawn((
                mind,
                crate::fight::Health {
                    current: 100,
                    most: 100,
                    level: 1,
                },
                crate::crowd::InTheWay::of(0, 0, floor),
            ));
            if follower {
                target_cmd.insert(crate::followers::Follower::of(hero));
            }
            let target = target_cmd.id();
            app.world_mut().entity_mut(hero).insert((
                Making {
                    art: AWE,
                    target,
                    point: None,
                    level: None,
                },
                Playing::stand_in(target),
            ));
            app.update();
            let mut sights = app.world_mut().query::<&Sight>();
            let sight = sights.iter(app.world()).next().expect("awe sight spawned");
            sight.caster == target
        };
        assert!(check(false, true, None));
        assert!(!check(false, false, None));
        assert!(!check(true, true, None));
        assert!(!check(false, true, Some((0, 0, 1))));
    }

    #[test]
    fn awe_quads_sit_at_ground_lift() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<bevy::render::storage::ShaderBuffer>>()
            .init_resource::<crate::models::Anchors>()
            .init_resource::<Dice>()
            .add_systems(Update, run);
        let caster = app
            .world_mut()
            .spawn(GlobalTransform::from_xyz(10.0, 0.0, 20.0))
            .id();
        let meshes: [Handle<Mesh>; 4] =
            std::array::from_fn(|_| app.world_mut().resource_mut::<Assets<Mesh>>().add(empty()));
        let aura_mesh = meshes[2].clone();
        app.world_mut().spawn((
            Sight {
                caster,
                look: GladSight::new(AWE).expect("awe"),
                meshes,
            },
            Transform::default(),
            GlobalTransform::default(),
        ));
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(0.1));
        app.update();
        let mesh = app
            .world()
            .resource::<Assets<Mesh>>()
            .get(&aura_mesh)
            .unwrap();
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("expected awe aura mesh positions");
        };
        assert!(!positions.is_empty());
        for &[_, y, _] in positions {
            assert!(
                (y - crate::iso::GROUND_LIFT).abs() < 1e-4,
                "expected awe quad at GROUND_LIFT ({}), got y = {y}",
                crate::iso::GROUND_LIFT
            );
        }
    }
}
