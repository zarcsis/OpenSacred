//! The butterflies (#1073; docs/re/effects.md, "The butterflies", docs/re/weather.md): as a sector
//! of the butterflies' weather entries comes in, [`SWARMS`] swarms an entry at walkable places at
//! random (the event of kind 10), each of the rules' [`opensacred_rules::butterflies::Swarm`]; a
//! swarm wanders along its way in the effects' frame (`iso::flight`), turning by its own rate and
//! turning back from a cell of a kind that stops it or that neither a walker nor an arrow passes,
//! so that it flies over a cliff's edge and the water an arrow flies over (#3053), its butterflies
//! fluttering about a point above it (`cParticleSystem_butterfly`, `0x79B020`, the system's flag
//! `0x8000`). By day they are drawn as billboards of `PARTICLE_BUTTERFLY01` playing its wing beats
//! over their looping life, each its own colour, opaque at every life; by night as fireflies,
//! glows of `PARTICLE_GLOW03` tinted by the night's level; both at dusk and dawn (`0x79B3E0`). They
//! go with their sector. Each swarm lies at its place in the original's order of drawing as it
//! wanders (`fx::Orders::at`, #2220).

use bevy::prelude::*;
use opensacred_rules::butterflies::{Fly, SWARMS};
use opensacred_rules::particles;
use opensacred_rules::spawning::Rng;

use crate::daynight::{self, Clock};
use crate::frame::{Playing, Unpaused};
use crate::fx::{Orders, Quads, empty, particle_material, particle_texture};
use crate::game::{AppState, Data};
use crate::sectors::Streamer;
use crate::terrain::Heights;
use crate::weather::Weather;
use crate::{iso, paths};

/// The tries for a walkable place of a swarm in its sector (**estimate**).
const TRIES: u32 = 40;
/// A butterfly's size, in the models' units (the start's block, at `0x79B7CF`).
const SIZE: f32 = 4.0;
/// The night's level below which the butterflies show (the draw's, at `0x79B420`).
const DAY_BELOW: f64 = 240.0;
/// The night's level above which the fireflies show (the draw's, at `0x79B4C3`).
const NIGHT_ABOVE: f64 = 16.0;
/// The half side of a glowing swarm's glow at its first butterfly, in the models' units (the
/// draw's, at `0x79B4A7`).
const SWARM_GLOW: f32 = 7.5;
/// A firefly's half side, in the models' units (the draw's, at `0x79B53E`).
const FIREFLY: f32 = 5.0;
/// The frames a side of the wings' square atlas (the draw's grid, at `0x79B440`–`0x79B443`).
const GRID: u8 = 8;
/// The seed of the butterflies' `rand()` (**estimate**: any).
const SEED: usize = 0x369;

/// A swarm, at its entity's place: its rules' swarm, and its meshes of the butterflies and of the
/// glows.
#[derive(Component)]
struct Swarm {
    swarm: opensacred_rules::butterflies::Swarm,
    meshes: [Handle<Mesh>; 2],
}

/// The swarms' materials and dice, and the sectors whose swarms are made.
#[derive(Resource)]
struct Butterflies {
    wings: Option<Handle<crate::fx::Effect>>,
    glow: Option<Handle<crate::fx::Effect>>,
    dice: Rng,
    made: Vec<(u32, u32)>,
}

fn begin(
    mut commands: Commands,
    data: Option<Res<Data>>,
    assets: Res<AssetServer>,
    mut materials: ResMut<Assets<crate::fx::Effect>>,
) {
    let mut material = |name: &str, alpha_mode| {
        let data = data.as_ref()?;
        let image = particle_texture(&data.0.assets, &assets, name)?;
        Some(materials.add(particle_material(image, alpha_mode)))
    };
    let wings = material("particle_butterfly01", AlphaMode::Blend);
    let glow = material("particle_glow03", AlphaMode::Add);
    commands.insert_resource(Butterflies {
        wings,
        glow,
        dice: crate::seed::dice(SEED),
        made: Vec::new(),
    });
}

/// Makes the swarms of each sector that has come in, and forgets the sectors gone.
fn make(
    mut commands: Commands,
    mut butterflies: ResMut<Butterflies>,
    mut streamer: Option<ResMut<Streamer>>,
    weather: Option<Res<Weather>>,
    heights: Res<Heights>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (Some(streamer), Some(weather)) = (streamer.as_mut(), weather) else {
        return;
    };
    let loaded: Vec<(u32, u32)> = streamer.sectors().collect();
    butterflies.made.retain(|at| loaded.contains(at));
    let side = u32::try_from(opensacred_data::world::SIDE).unwrap_or(64);
    for at in loaded {
        if butterflies.made.contains(&at) {
            continue;
        }
        butterflies.made.push(at);
        let entries = weather.butterflies(at);
        for _ in 0..entries * SWARMS {
            let butterflies = &mut *butterflies;
            let mut place = None;
            for _ in 0..TRIES {
                let cell = (
                    at.0 * side + butterflies.dice.below(side),
                    at.1 * side + butterflies.dice.below(side),
                );
                let (Ok(cx), Ok(cy)) = (i32::try_from(cell.0), i32::try_from(cell.1)) else {
                    continue;
                };
                if heights.walkable((cx, cy)) {
                    place = Some(iso::ground(
                        f32::from(u16::try_from(cell.0).unwrap_or(0)) + 0.5,
                        f32::from(u16::try_from(cell.1).unwrap_or(0)) + 0.5,
                    ));
                    break;
                }
            }
            let Some(mut place) = place else {
                continue;
            };
            place.y = heights.standing(place.x, place.z, None).unwrap_or(0.0);
            let swarm = opensacred_rules::butterflies::Swarm::new(&mut butterflies.dice);
            let count = swarm.flies.len();
            let wings = meshes.add(empty());
            let glows = meshes.add(empty());
            let mut swarm = commands.spawn((
                Swarm {
                    swarm,
                    meshes: [wings.clone(), glows.clone()],
                },
                Transform::from_translation(place),
                Visibility::default(),
            ));
            swarm.with_children(|layers| {
                for (mesh, material) in [
                    (wings, butterflies.wings.clone()),
                    (glows, butterflies.glow.clone()),
                ] {
                    if let Some(material) = material {
                        layers.spawn((
                            Mesh3d(mesh),
                            MeshMaterial3d(material),
                            Transform::default(),
                            bevy::camera::visibility::NoFrustumCulling,
                            // Untinted by the night: the wings' draw flags `0x20` take each
                            // butterfly's own colour, which no tint touches (#1191).
                            bevy::camera::visibility::RenderLayers::layer(crate::iso::UNTINTED),
                        ));
                    }
                }
            });
            let swarm = swarm.id();
            let (cx, cy) = paths::cell_of(place.x, place.z);
            debug!("butterflies: a swarm of {count} in {at:?} at {cx},{cy}");
            streamer.adopt(&mut commands, at, swarm);
        }
    }
}

/// Moves each swarm and its butterflies a frame on (`0x5A8885`, `0x79B020`).
fn wander(
    time: Res<Time>,
    mut butterflies: ResMut<Butterflies>,
    heights: Res<Heights>,
    mut swarms: Query<(&mut Swarm, &mut Transform)>,
) {
    let dt = time.delta_secs().min(0.1);
    for (mut swarm, mut transform) in &mut swarms {
        let swarm = &mut swarm.swarm;
        // Its step in the effects' frame, taken to the ground (`0x5AA330`); a cell that stops it
        // (`0x636D70`) or that may not be walked on unless an arrow flies over it (`0x636D20`)
        // turns it back.
        let next = transform.translation + iso::flight(swarm.way.map(|v| v * swarm.speed * dt));
        let cell = paths::cell_of(next.x, next.z);
        if heights.passes(cell, None) && !heights.stops_flight(cell) {
            transform.translation = next;
            if let Some(y) = heights.standing(next.x, next.z, None) {
                transform.translation.y = y;
            }
        } else {
            (swarm.way, swarm.turn) = particles::bounced(swarm.way, &mut butterflies.dice);
        }
        swarm.way = particles::wandered(swarm.way, swarm.turn, dt);
        for fly in &mut swarm.flies {
            fly.update(dt, &mut butterflies.dice);
        }
    }
}

/// Lays each swarm's butterflies and glows out by the night's level (`0x79B3E0`), at its place in
/// the order (#2220).
fn draw(
    clock: Option<Res<Clock>>,
    swarms: Query<(&Swarm, &Transform)>,
    (mut meshes, orders): (ResMut<Assets<Mesh>>, Orders),
) {
    let night = clock.map_or(0.0, |clock| daynight::level(clock.minutes()));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the night's level, 0 to 255"
    )]
    let n = (night / 255.0) as f32;
    for (swarm, at) in &swarms {
        let mut wings = Quads::default();
        let mut glows = Quads::default();
        // The models' frame, its third coordinate up, at the world's scale.
        let place = |fly: &Fly| crate::bolt_looks::world(fly.offset);
        let swarm_glow = swarm.swarm.glow;
        let flies = &swarm.swarm.flies;
        if night < DAY_BELOW {
            for fly in flies {
                // Its wing beat, a frame of the grid by its age.
                let frame = opensacred_rules::particles::age_frame(fly.life, GRID);
                let corner =
                    Vec2::new(f32::from(frame % GRID), f32::from(frame / GRID)) / f32::from(GRID);
                let [r, g, b] = fly.colour;
                wings.push(
                    place(fly),
                    SIZE * iso::MODEL_SCALE,
                    0.0,
                    (corner, 1.0 / f32::from(GRID)),
                    // Opaque at every life: the block's colour word holds the alpha `0xFF`
                    // (`0x79B7F5`; docs/re/effects.md, "The billboards", #4246).
                    [r, g, b, 1.0],
                );
            }
            if swarm_glow && let Some(first) = flies.first() {
                let [r, g, b] = first.colour;
                glows.push(
                    place(first),
                    SWARM_GLOW * iso::MODEL_SCALE,
                    0.0,
                    (Vec2::ZERO, 1.0),
                    [r, g, b, 1.0],
                );
            }
        }
        if night > NIGHT_ABOVE {
            for fly in flies {
                glows.push(
                    place(fly),
                    FIREFLY * iso::MODEL_SCALE,
                    0.0,
                    (Vec2::ZERO, 1.0),
                    [n, n, n / 2.0, 1.0],
                );
            }
        }
        let order = orders.at(at.translation);
        for (mesh, mut quads) in swarm.meshes.iter().zip([wings, glows]) {
            if let Some(mut mesh) = meshes.get_mut(mesh) {
                quads.in_order(order, at.translation);
                quads.into_mesh(&mut mesh);
            }
        }
    }
}

fn end(mut commands: Commands) {
    commands.remove_resource::<Butterflies>();
}

/// The butterflies and the fireflies.
pub struct ButterfliesPlugin;

impl Plugin for ButterfliesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), begin)
            .add_systems(OnExit(AppState::InGame), end)
            .add_systems(
                Update,
                (make, wander, draw)
                    .chain()
                    .run_if(resource_exists::<Butterflies>)
                    .in_set(Playing)
                    .in_set(Unpaused),
            );
    }
}
