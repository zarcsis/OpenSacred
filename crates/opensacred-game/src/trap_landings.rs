//! The looks of what the Dark Elf's trap balls make where they land (#1092; docs/re/effects.md,
//! "The traps' landings"): the pentagram 782 of 1050, a glow on the ground under a ring and a
//! star of twinkling sparks that draw themselves, chased by two comets once armed, bursting into
//! a column of fire or fading out (`opensacred_rules::particles::PentagramKiller`); the
//! confusion 871 of 1051, a turning rune circle, a small one flying up from it and a helix
//! sliding up about it (`ConfusionCircle`); and the ground's poison 792 of 1052, a green stain
//! with a circle turning under it where a hero threw the ball and green smoke rising
//! (`GroundPoison`, #2746). All are untinted by the night; the poison's circle, stain and smoke
//! sort in that draw order on `iso::UNTINTED`.

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::prelude::*;
use opensacred_rules::particles::{self, ConfusionCircle, GroundPoison, PentagramKiller};

use crate::bolt_looks::world;
use crate::frame::{Playing, Unpaused};
use crate::fx::{Effect, Quads, empty, particle_material, particle_texture, whole_material};
use crate::game::{AppState, Data};
use crate::iso;
use crate::spawning::Rng;

/// How much nearer the poison's stain sorts than its circle, and its smoke than its stain, on
/// `iso::UNTINTED` (`0x778980`; docs/re/effects.md, "The traps' landings").
const POISON_STEP: f32 = 1.0;

/// A pentagram landing that burst on targets (`spells::traps::pentagrams`), distinct from
/// timeout or idle-sector despawn (`0x772C40`, `+0x74` bit `0x2`).
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct Burst(pub(crate) Entity);

/// What a trap's ball made where it landed, which takes its look: the pentagram of its seconds,
/// the confusion or the ground's poison, whether a hero threw it (`spells`).
#[derive(Component, Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "TrapLanding")]
pub(crate) enum Landing {
    Pentagram(f32),
    Confusion,
    Poison { by_hero: bool },
}

/// The looks' dice.
#[derive(Resource)]
struct Dice(Rng);

impl Default for Dice {
    fn default() -> Self {
        Self(crate::seed::dice(0x1050))
    }
}

/// The materials the looks take, found at the first landing, by their textures: the pentagram's
/// glow, sparks and puffs; the confusion's circle, spinner and helix; the poison's circle, stain
/// and smoke.
#[derive(Resource, Default)]
struct Looks {
    made: bool,
    pentagram: [Option<Handle<Effect>>; 3],
    confusion: [Option<Handle<Effect>>; 3],
    poison: [Option<Handle<Effect>>; 3],
}

/// The ground poison's three materials in ascending `depth_bias` order on `iso::UNTINTED`:
/// circle (0), stain (`POISON_STEP`), and smoke (`2 * POISON_STEP`).
fn poison_materials(
    [circle, stain, smoke]: [Option<Handle<Image>>; 3],
    effects: &mut Assets<Effect>,
) -> [Option<Handle<Effect>>; 3] {
    let stain_mat = |image| {
        let mut material = particle_material(image, AlphaMode::Blend);
        material.base.depth_bias = POISON_STEP;
        material
    };
    let smoke_mat = |image| {
        let mut material = particle_material(image, AlphaMode::Add);
        material.base.depth_bias = 2.0 * POISON_STEP;
        material
    };
    [
        circle.map(|image| effects.add(whole_material(image))),
        stain.map(|image| effects.add(stain_mat(image))),
        smoke.map(|image| effects.add(smoke_mat(image))),
    ]
}

impl Looks {
    /// Finds the looks' textures at the first look asked.
    fn make(&mut self, data: Option<&Data>, assets: &AssetServer, effects: &mut Assets<Effect>) {
        if self.made {
            return;
        }
        self.made = true;
        let Some(data) = data else {
            return;
        };
        let texture = |name: &str| {
            let image = particle_texture(&data.0.assets, assets, name);
            if image.is_none() {
                warn!("trap landings: no texture {name}; it is not drawn");
            }
            image
        };
        let mut material = |name: &str, make: fn(Handle<Image>) -> Effect| {
            texture(name).map(|image| effects.add(make(image)))
        };
        let added = |image| particle_material(image, AlphaMode::Add);
        self.pentagram = [
            material(particles::PENTAGRAM_GLOW, whole_material),
            material(particles::PENTAGRAM_SPARK, added),
            material(particles::PENTAGRAM_PUFF, added),
        ];
        self.confusion = [
            material(particles::CONFUSION_CIRCLE, whole_material),
            material(particles::CONFUSION_SPINNER, whole_material),
            material(particles::CONFUSION_HELIX, added),
        ];
        self.poison = poison_materials(
            [
                texture(particles::POISON_CIRCLE),
                texture(particles::POISON_STAIN),
                texture(particles::POISON_SMOKE),
            ],
            effects,
        );
    }
}

/// A look's systems.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "TrapLandingSystem")]
enum System {
    Pentagram(PentagramKiller),
    Confusion(ConfusionCircle),
    /// The poison and whether its circle turns under it, a hero's trap's alone (`0x778980`
    /// draws it where the system's `+0xA9` is 0, a caster of an id up to 16, #2746).
    Poison(GroundPoison, bool),
}

/// A landing's look, the pentagram's outliving its object while it bursts or fades: its object
/// while it lasts, its system and its parts' meshes.
#[derive(Component)]
struct Shown {
    landing: Option<Entity>,
    system: System,
    meshes: [Handle<Mesh>; 3],
}

/// A look carried alone by a load, its pentagram gone, which [`show`] makes and then lets go
/// (#3779).
#[derive(Component)]
struct Alone;

/// A landing's look as a save keeps it (#3779, the epic #3753): what landed, its system and its
/// place. A load gives a landing's to its object made again (`spells::SpellLook`), and makes a
/// pentagram's that outlives its object again on its own.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "SavedTrapLanding")]
pub struct SavedLook {
    landing: Landing,
    system: System,
    at: Vec3,
}

/// The look of the landing `object` as a save keeps it with its object, if it shows (#3779).
pub(crate) fn saved_look(world: &World, object: Entity) -> Option<SavedLook> {
    let landing = *world.get::<Landing>(object)?;
    let mut shown = world.try_query::<(&Shown, &Transform)>()?;
    shown
        .iter(world)
        .find(|(shown, _)| shown.landing == Some(object))
        .map(|(shown, at)| SavedLook {
            landing,
            system: shown.system.clone(),
            at: at.translation,
        })
}

/// Gives the loaded object `object` its landing's look as the save kept it (#3779).
pub(crate) fn look_again(object: &mut EntityWorldMut<'_>, saved: SavedLook) {
    object.insert((saved.landing, crate::fx::Resumes(saved)));
}

/// The pentagrams' looks in `world` that outlive their objects, as a save keeps them (#3779).
pub(crate) fn saved(world: &mut World) -> Vec<SavedLook> {
    let mut shown = world.query::<(&Shown, &Transform)>();
    shown
        .iter(world)
        .filter_map(|(shown, at)| {
            let System::Pentagram(pentagram) = &shown.system else {
                return None;
            };
            shown.landing.is_none().then(|| SavedLook {
                landing: Landing::Pentagram(0.0),
                system: System::Pentagram(pentagram.clone()),
                at: at.translation,
            })
        })
        .collect()
}

/// Makes a loaded save's pentagrams' looks that outlived their objects again, each on its own
/// (#3779).
pub(crate) fn again(world: &mut World, looks: Vec<SavedLook>) {
    for saved in looks {
        world.spawn((
            Alone,
            Transform::from_translation(saved.at),
            crate::fx::Resumes(saved),
            DespawnOnExit(AppState::InGame),
        ));
    }
}

/// Gives each new landing its look (`0x7727E0`, `0x778E80`, `0x778760`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources and queries as arguments"
)]
fn show(
    mut commands: Commands,
    landings: Query<
        (
            Entity,
            Option<&Landing>,
            &Transform,
            Option<&crate::fx::Resumes<SavedLook>>,
            Has<Alone>,
        ),
        Or<(Added<Landing>, Added<Alone>)>,
    >,
    (data, assets, mut looks): (Option<Res<Data>>, Res<AssetServer>, ResMut<Looks>),
    (mut effects, mut meshes, mut dice): (
        ResMut<Assets<Effect>>,
        ResMut<Assets<Mesh>>,
        ResMut<Dice>,
    ),
) {
    for (entity, landing, place, resumed, alone) in &landings {
        // A loaded landing's look goes on as it went, a pentagram's that outlived its object on
        // its own (#3779).
        let resumed = resumed.map(|crate::fx::Resumes(saved)| saved);
        let Some(landing) = resumed.map(|saved| saved.landing).or(landing.copied()) else {
            continue;
        };
        looks.make(data.as_deref(), &assets, &mut effects);
        let materials = match landing {
            Landing::Pentagram(_) => looks.pentagram.clone(),
            Landing::Confusion => looks.confusion.clone(),
            Landing::Poison { by_hero } => {
                let [circle, stain, smoke] = looks.poison.clone();
                [circle.filter(|_| by_hero), stain, smoke]
            }
        };
        let system = match (resumed, landing) {
            (Some(saved), _) => saved.system.clone(),
            (None, Landing::Pentagram(seconds)) => System::Pentagram(PentagramKiller::new(seconds)),
            (None, Landing::Confusion) => System::Confusion(ConfusionCircle::new(&mut dice.0)),
            (None, Landing::Poison { by_hero }) => System::Poison(GroundPoison::new(), by_hero),
        };
        let parts: [Handle<Mesh>; 3] = std::array::from_fn(|_| meshes.add(empty()));
        let mut shown = commands.spawn((
            Transform::from_translation(place.translation),
            Visibility::default(),
            DespawnOnExit(AppState::InGame),
        ));
        // The ground poison's Direct3D light at its place (`0x778760`, `0x778980`), and its world
        // light.
        if matches!(landing, Landing::Poison { .. }) {
            shown.with_child(crate::daynight::lamp(particles::GROUND_POISON_LIGHT));
            let owner = shown.id();
            shown.commands().spawn(crate::fx_lights::child(
                crate::fx_lights::POISON,
                crate::fx_lights::HIGH,
                owner,
            ));
        }
        for (mesh, material) in parts.iter().zip(materials) {
            let Some(material) = material else {
                continue;
            };
            shown.with_child((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                Transform::IDENTITY,
                NoFrustumCulling,
                RenderLayers::layer(iso::UNTINTED),
            ));
        }
        shown.insert(Shown {
            landing: (!alone).then_some(entity),
            system,
            meshes: parts,
        });
        if alone {
            commands.entity(entity).despawn();
        } else if resumed.is_some() {
            commands
                .entity(entity)
                .remove::<crate::fx::Resumes<SavedLook>>();
        }
    }
}

/// A square of the half side `half` flat on the ground about the look's place, turned by `turn`
/// in the models' frame ([`opensacred_rules::particles::flat_turn`]), `height` over it, the whole texture.
fn flat(quads: &mut Quads, (half, turn, height): (f32, f32, f32), colour: [f32; 4]) {
    let corner = |(x, y): (f32, f32)| {
        let [x, y] = opensacred_rules::particles::flat_turn([x, y], turn);
        world([half * x, half * y, height]) + Vec3::Y * crate::iso::GROUND_LIFT
    };
    quads.push_corners(
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(corner),
        [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
        colour,
    );
}

/// Runs each landing's look a frame on (`0x772C40` and `0x773020`, `0x778F40` and `0x779020`,
/// `0x7788F0` and `0x778980`); the confusion and the poison go with their objects, the pentagram
/// once it has burst or faded.
fn run(
    mut commands: Commands,
    time: Res<Time>,
    mut shown: Query<(Entity, &mut Shown, &GlobalTransform)>,
    landings: Query<(), With<Landing>>,
    mut bursts: MessageReader<Burst>,
    (mut dice, mut meshes, orders): (ResMut<Dice>, ResMut<Assets<Mesh>>, crate::fx::Orders),
) {
    let dt = time.delta_secs().min(0.1);
    let s = iso::MODEL_SCALE;
    let bursted: Vec<Entity> = bursts.read().map(|b| b.0).collect();
    for (entity, mut look, at) in &mut shown {
        let look = &mut *look;
        let burst = look
            .landing
            .is_some_and(|landing| bursted.contains(&landing));
        let gone = burst
            || look
                .landing
                .is_none_or(|landing| !landings.contains(landing));
        if gone {
            look.landing = None;
        }
        let mut quads: [Quads; 3] = std::array::from_fn(|_| Quads::default());
        match &mut look.system {
            System::Pentagram(pentagram) => {
                pentagram.update(dt, gone, burst, &mut dice.0);
                if pentagram.done() {
                    commands.entity(entity).despawn();
                    continue;
                }
                flat(
                    &mut quads[0],
                    (particles::PENTAGRAM_GLOW_HALF, 0.0, 0.0),
                    particles::PENTAGRAM_GLOW_COLOUR,
                );
                for spark in pentagram.sparks(&mut dice.0) {
                    quads[1].push(
                        world(spark),
                        particles::PENTAGRAM_SPARK_HALF * s,
                        0.0,
                        (Vec2::ZERO, 1.0),
                        particles::PENTAGRAM_SPARK_COLOUR,
                    );
                }
                let ramp = PentagramKiller::ramp();
                for puff in &pentagram.system.particles {
                    quads[2].push(
                        world(puff.place),
                        puff.size * s,
                        puff.angle,
                        (Vec2::ZERO, 1.0),
                        ramp.at(puff.life),
                    );
                }
            }
            System::Confusion(confusion) => {
                if gone {
                    commands.entity(entity).despawn();
                    continue;
                }
                confusion.update(dt, &mut dice.0);
                let (big, small, rise) = confusion.circles();
                flat(
                    &mut quads[0],
                    (particles::CONFUSION_CIRCLE_HALF, big, 0.0),
                    [1.0; 4],
                );
                flat(
                    &mut quads[1],
                    (particles::CONFUSION_SPINNER_HALF, small, rise),
                    [1.0; 4],
                );
                let [r, g, b] = particles::CONFUSION_HELIX_COLOUR;
                crate::beacons::ribbon_quads(
                    &mut quads[2],
                    &confusion.helix(),
                    [r, g, b, confusion.alpha()],
                );
            }
            System::Poison(poison, circle) => {
                if gone {
                    commands.entity(entity).despawn();
                    continue;
                }
                poison.update(dt, &mut dice.0);
                if *circle {
                    flat(
                        &mut quads[0],
                        (particles::POISON_CIRCLE_HALF, poison.turn(), 0.0),
                        particles::POISON_CIRCLE_COLOUR,
                    );
                }
                flat(
                    &mut quads[1],
                    (particles::POISON_STAIN_HALF, 0.0, 0.0),
                    [1.0; 4],
                );
                let ramp = GroundPoison::ramp();
                for puff in &poison.system.particles {
                    let corner =
                        Vec2::new(f32::from(puff.frame % 2), f32::from(puff.frame / 2 % 2));
                    quads[2].push(
                        world(puff.place),
                        puff.size * s,
                        0.0,
                        (corner * 0.5, 0.5),
                        ramp.at(puff.life),
                    );
                }
            }
        }
        // At its object's place in the order, as the original draws the system (#2188), each
        // quad where a model's texel at its point of the cell lies, as the original depth tests
        // the system against the creatures there (#4081); the rising puffs and the helix, which
        // spread over the cells about it, each by the cell under its centre (#4080).
        let origin = at.translation();
        let order = orders.drawn_at(origin);
        for (part, (mesh, mut quads)) in look.meshes.iter().zip(quads).enumerate() {
            if let Some(mut mesh) = meshes.get_mut(mesh) {
                if part == 2 {
                    quads.in_cells(origin, |centre| orders.drawn_at(centre.with_y(origin.y)));
                } else {
                    quads.in_order(order, origin);
                }
                quads.into_mesh(&mut mesh);
            }
        }
    }
}

/// The traps' landings' looks.
pub struct TrapLandingsPlugin;

impl Plugin for TrapLandingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dice>()
            .init_resource::<Looks>()
            .add_message::<Burst>()
            .add_systems(
                Update,
                (show, run)
                    .chain()
                    .after(crate::spells::Updated)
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
    fn a_landing_keeps_its_look_with_its_object_and_a_pentagram_alone_on_its_own() {
        let mut world = World::new();
        let object = world.spawn(Landing::Pentagram(2.0)).id();
        let meshes = || std::array::from_fn(|_| Handle::default());
        let mut fading = PentagramKiller::new(2.0);
        fading.update(0.5, true, false, &mut crate::seed::dice(1));
        world.spawn((
            Shown {
                landing: Some(object),
                system: System::Pentagram(PentagramKiller::new(2.0)),
                meshes: meshes(),
            },
            Transform::from_xyz(1.0, 0.0, 2.0),
        ));
        world.spawn((
            Shown {
                landing: None,
                system: System::Pentagram(fading.clone()),
                meshes: meshes(),
            },
            Transform::from_xyz(3.0, 0.0, 4.0),
        ));
        let with_object = saved_look(&world, object).unwrap();
        assert_eq!(
            with_object,
            SavedLook {
                landing: Landing::Pentagram(2.0),
                system: System::Pentagram(PentagramKiller::new(2.0)),
                at: Vec3::new(1.0, 0.0, 2.0),
            }
        );
        let alone = saved(&mut world);
        let text = crate::saves::text_of(&(&with_object, &alone)).unwrap();
        let (with_object, alone): (SavedLook, Vec<SavedLook>) = ron::from_str(&text).unwrap();
        assert_eq!(alone.len(), 1);
        assert_eq!(alone[0].system, System::Pentagram(fading));
        let mut loaded = World::new();
        again(&mut loaded, alone);
        let made: Vec<Vec3> = loaded
            .query_filtered::<&Transform, (With<Alone>, With<crate::fx::Resumes<SavedLook>>)>()
            .iter(&loaded)
            .map(|at| at.translation)
            .collect();
        assert_eq!(made, [Vec3::new(3.0, 0.0, 4.0)]);
        let mut object = loaded.spawn_empty();
        look_again(&mut object, with_object);
        assert_eq!(object.get::<Landing>(), Some(&Landing::Pentagram(2.0)));
        assert!(object.contains::<crate::fx::Resumes<SavedLook>>());
    }

    #[test]
    fn ground_poison_parts_sit_on_untinted_with_ascending_depth_bias() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Effect>()
            .init_asset::<Mesh>()
            .init_resource::<Dice>()
            .add_systems(Update, show);
        let poison = {
            let mut effects = app.world_mut().resource_mut::<Assets<Effect>>();
            poison_materials(
                [
                    Some(Handle::default()),
                    Some(Handle::default()),
                    Some(Handle::default()),
                ],
                &mut effects,
            )
        };
        let [circle_h, stain_h, smoke_h] = poison.clone().map(|m| m.expect("poison material"));
        app.insert_resource(Looks {
            made: true,
            poison,
            ..default()
        });
        app.world_mut()
            .spawn((Landing::Poison { by_hero: true }, Transform::default()));
        app.update();

        let effects = app.world().resource::<Assets<Effect>>();
        let circle_bias = effects.get(&circle_h).unwrap().base.depth_bias;
        let stain_bias = effects.get(&stain_h).unwrap().base.depth_bias;
        let smoke_bias = effects.get(&smoke_h).unwrap().base.depth_bias;
        assert!(
            circle_bias < stain_bias && stain_bias < smoke_bias,
            "expected circle ({circle_bias}) < stain ({stain_bias}) < smoke ({smoke_bias})"
        );
        let layers: Vec<_> = app
            .world_mut()
            .query_filtered::<Option<&RenderLayers>, With<Mesh3d>>()
            .iter(app.world())
            .map(|l| l.cloned())
            .collect();
        assert_eq!(layers, vec![Some(RenderLayers::layer(iso::UNTINTED)); 3]);
    }

    #[test]
    fn expired_or_idle_ended_pentagram_fades_without_bursting() {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<bevy::render::storage::ShaderBuffer>>()
            .init_resource::<crate::models::Anchors>()
            .init_resource::<Dice>()
            .add_message::<Burst>()
            .add_systems(Update, run);

        let spawn_armed = |app: &mut App, seconds: f32| {
            let landing = app.world_mut().spawn(Landing::Pentagram(seconds)).id();
            let mut pentagram = PentagramKiller::new(seconds);
            let mut dice = crate::seed::dice(1);
            // Arm it to t = 2.85 s (clock < 3.0 s so clamped dt 0.1 s leaves clock = 2.95 < 3.0).
            for _ in 0..57 {
                pentagram.update(0.05, false, false, &mut dice);
            }
            let meshes: [Handle<Mesh>; 3] = std::array::from_fn(|_| {
                app.world_mut().resource_mut::<Assets<Mesh>>().add(empty())
            });
            let shown = app
                .world_mut()
                .spawn((
                    Shown {
                        landing: Some(landing),
                        system: System::Pentagram(pentagram),
                        meshes,
                    },
                    GlobalTransform::default(),
                ))
                .id();
            (landing, shown)
        };

        // 1. Timeout / EndsIdle despawn with `dt = 0.2` (clamped to 0.1 -> clock 2.95 < 3.0):
        //    must fade with zero fire puffs instead of entering Burst.
        let (expired_landing, expired_shown) = spawn_armed(&mut app, 3.0);
        // 2. Real burst on targets (Burst message emitted even before despawn flushes):
        //    must enter Burst and emit fire puffs.
        let (burst_landing, burst_shown) = spawn_armed(&mut app, 10.0);

        app.world_mut().despawn(expired_landing);
        app.world_mut().write_message(Burst(burst_landing));
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(0.2));
        app.update();
        app.world_mut().despawn(burst_landing);
        for _ in 0..5 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs_f32(0.05));
            app.update();
        }

        let System::Pentagram(expired) = &app.world().get::<Shown>(expired_shown).unwrap().system
        else {
            panic!("expected expired pentagram");
        };
        assert!(
            expired.system.particles.is_empty(),
            "expired/idle-ended pentagram must not emit burst fire puffs"
        );
        let System::Pentagram(bursted) = &app.world().get::<Shown>(burst_shown).unwrap().system
        else {
            panic!("expected burst pentagram");
        };
        assert!(
            !bursted.system.particles.is_empty(),
            "real burst pentagram must emit fire puffs"
        );
    }
}
