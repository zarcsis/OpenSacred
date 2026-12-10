//! The lava bursts (877, `FX_LAVABURST`, #1964; docs/re/effects.md, "The lava bursts"): while a
//! cell of deep lava is in view (`liquids`, [`Vents`]), at most once a second one of them throws a
//! rock of lava in an arc (`opensacred_rules::particles::LavaBurst`, `GIBS01.GRN` in `C_LAVA00`,
//! lit as the world's models are) with `LAVABURST` there, a glow at it and a trail of glows, and a
//! small fire where it leaves and where it lands (`opensacred_rules::particles::LavaFlames`); the
//! glows and the flames are added and untinted by the night, and the flames light it. A fire skin
//! throws an arrow off so ([`Thrown`]; docs/re/effects.md, "The fire skin's arrow").

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::prelude::*;
use opensacred_rules::particles::{self, LavaBurst, LavaFlames};

use crate::frame::{Playing, Unpaused};
use crate::fx::{
    Effect, Quads, empty, particle_material, particle_texture, texture_path, whole_material,
};
use crate::game::{AppState, Data};
use crate::npcs::Retexture;
use crate::sfx::{Of, PlayAt, Roll};
use crate::spawning::Rng;
use crate::terrain::Heights;
use crate::{bolt_looks, daynight, iso, models, npcs};

/// The middles of a sector's cells of deep lava (`liquids`), whence the bursts come; it goes with
/// its sector.
#[derive(Component)]
pub struct Vents(pub Vec<Vec3>);

/// The seconds before the next burst may come (the renderer's `+0x9E08`).
#[derive(Resource, Default)]
struct Cooldown(f32);

/// The bursts' dice: their rolls, their arcs and their flames.
#[derive(Resource)]
struct Dice(Rng);

impl Default for Dice {
    fn default() -> Self {
        Self(crate::seed::dice(0x877))
    }
}

/// An arrow that a fire skin ends thrown off in an arc (the object 877 of the variant 1,
/// `0x561751`; docs/re/effects.md, "The fire skin's arrow"): from its bearer's place toward its
/// shooter's feet.
#[derive(Message, Clone, Copy, Debug)]
pub struct Thrown {
    /// Where its bearer stands.
    pub bearer: Vec3,
    /// Where its shooter stands.
    pub shooter: Vec3,
}

/// The rock's and the thrown arrow's models and their texture, relative to the asset directory,
/// and the materials of the trail, the glow and the flames; made at the first burst, none where a
/// texture is missing.
#[derive(Resource, Default)]
struct Looks {
    made: bool,
    model: Option<String>,
    arrow: Option<String>,
    texture: Option<String>,
    trail: Option<Handle<Effect>>,
    glow: Option<Handle<Effect>>,
    flames: Option<Handle<Effect>>,
}

/// A burst in flight: its system in the frame of its vent, its rock and the rock's scale, and the
/// meshes of its trail and its glow.
#[derive(Component)]
struct Burst {
    burst: LavaBurst,
    rock: Option<Entity>,
    scale: f32,
    trail: Handle<Mesh>,
    glow: Handle<Mesh>,
}

/// A burst's small fire: its flames in the frame of its place, and their mesh.
#[derive(Component)]
struct Flames {
    flames: LavaFlames,
    mesh: Handle<Mesh>,
}

/// A mesh drawn under `parent` of `material`, untinted by the night.
fn part(
    commands: &mut Commands,
    parent: Entity,
    meshes: &mut Assets<Mesh>,
    material: Option<&Handle<Effect>>,
) -> Handle<Mesh> {
    let mesh = meshes.add(empty());
    if let Some(material) = material {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::IDENTITY,
            NoFrustumCulling,
            RenderLayers::layer(iso::UNTINTED),
            ChildOf(parent),
        ));
    }
    mesh
}

/// Lays a burst's small fire on the ground at `point`.
fn flames(
    commands: &mut Commands,
    point: Vec3,
    looks: &Looks,
    (meshes, dice): (&mut Assets<Mesh>, &mut Rng),
) {
    let entity = commands
        .spawn((
            Transform::from_translation(point),
            Visibility::default(),
            daynight::Light(particles::LAVA_FLAMES_LIGHT),
            DespawnOnExit(AppState::InGame),
        ))
        .id();
    let mesh = part(commands, entity, meshes, looks.flames.as_ref());
    commands.entity(entity).insert(Flames {
        flames: LavaFlames::new(dice),
        mesh,
    });
}

/// Makes the bursts' looks ([`Looks`]) at the first burst.
fn make_looks(
    looks: &mut Looks,
    data: &Data,
    (assets, materials, npcs): (&AssetServer, &mut Assets<Effect>, Option<&npcs::Npcs>),
) {
    if looks.made {
        return;
    }
    let shared = &data.0;
    looks.made = true;
    looks.model = npcs::model_files(&shared.assets)
        .ok()
        .and_then(|files| files.get(particles::METEOR_MODEL).cloned());
    // The long arrow's, `ARROW_LONG.GRN`.
    looks.arrow = npcs
        .and_then(|npcs| npcs.arrow(opensacred_rules::arrows::ARROW))
        .map(|(model, _, _)| model.to_owned());
    looks.texture = texture_path(&shared.assets, particles::METEOR_TEXTURE);
    let load = |name: &str| {
        let image = particle_texture(&shared.assets, assets, name);
        if image.is_none() {
            warn!("lava bursts: no texture {name}; its part is not drawn");
        }
        image
    };
    let glow = load(particles::METEOR_GLOW_TEXTURE);
    let fire = load(particles::LAVA_FLAMES_TEXTURE);
    looks.trail = glow
        .clone()
        .map(|image| materials.add(particle_material(image, AlphaMode::Add)));
    looks.glow = glow.map(|image| materials.add(whole_material(image)));
    looks.flames = fire.map(|image| materials.add(particle_material(image, AlphaMode::Add)));
}

/// Throws `burst` from `point` with its trail and its glow, its rock the model `model` at `scale`
/// times its size, textured as the rock ([`Looks`]).
fn launch(
    commands: &mut Commands,
    point: Vec3,
    (burst, model, scale): (LavaBurst, Option<&str>, f32),
    looks: &Looks,
    (assets, meshes): (&AssetServer, &mut Assets<Mesh>),
) {
    let shown = commands
        .spawn((
            Transform::from_translation(point),
            Visibility::default(),
            DespawnOnExit(AppState::InGame),
        ))
        .id();
    let trail = part(commands, shown, meshes, looks.trail.as_ref());
    let glow = part(commands, shown, meshes, looks.glow.as_ref());
    let rock = model.map(|model| {
        let mut rock = commands.spawn((
            models::scene(assets, model),
            Transform::from_scale(Vec3::ZERO),
            models::Ordered::default(),
            DespawnOnExit(AppState::InGame),
        ));
        if let Some(texture) = &looks.texture {
            rock.insert(Retexture::load(assets, texture));
        }
        rock.id()
    });
    commands.entity(shown).insert(Burst {
        burst,
        rock,
        scale,
        trail,
        glow,
    });
}

/// A burst's `LAVABURST` at `point` ([`particles::LAVA_BURST_SOUND`]), at a rate's factor of 0.4
/// to 0.6.
fn sound(point: Vec3) -> PlayAt {
    PlayAt {
        sound: Of::Id(particles::LAVA_BURST_SOUND),
        point,
        rate: (0.4, Roll::Share(0.2)),
        factor: 1.0,
    }
}

/// Throws each arrow that a fire skin throws off ([`Thrown`]) from [`particles::THROWN_FROM`]
/// above the ground's zero at its bearer's place to its shooter's feet, its arrow
/// [`particles::THROWN_ARROW_SCALE`] times its size, with `LAVABURST` there (`0x561751`,
/// `0x5A3DD7`; docs/re/effects.md, "The fire skin's arrow").
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its resources in groups"
)]
fn throw(
    mut commands: Commands,
    mut thrown: MessageReader<Thrown>,
    (data, assets, npcs): (Option<Res<Data>>, Res<AssetServer>, Option<Res<npcs::Npcs>>),
    (mut dice, mut looks, mut materials, mut meshes, mut sounds): (
        ResMut<Dice>,
        ResMut<Looks>,
        ResMut<Assets<Effect>>,
        ResMut<Assets<Mesh>>,
        MessageWriter<PlayAt>,
    ),
) {
    for &Thrown { bearer, shooter } in thrown.read() {
        let Some(data) = data.as_deref() else {
            continue;
        };
        make_looks(&mut looks, data, (&assets, &mut materials, npcs.as_deref()));
        let point = bearer.with_y(0.0) + bolt_looks::world([0.0, 0.0, particles::THROWN_FROM]);
        debug!("lava bursts: an arrow thrown off from {point} toward {shooter}");
        let burst = LavaBurst::thrown(bolt_looks::models(shooter - point), &mut dice.0);
        let arrow = looks.arrow.clone();
        launch(
            &mut commands,
            point,
            (burst, arrow.as_deref(), particles::THROWN_ARROW_SCALE),
            &looks,
            (&assets, &mut meshes),
        );
        sounds.write(sound(point));
    }
}

/// Rolls a burst at each vent in view while none has come for a second (`0x62B7FA`, `0x41AF60`):
/// each vent's roll in turn, the first that wins throws a rock from it, with its sound and a small
/// fire there.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes its queries in groups"
)]
fn vent(
    mut commands: Commands,
    time: Res<Time>,
    vents: Query<&Vents>,
    cameras: Query<(&Camera, &GlobalTransform), (With<daynight::Night>, Without<iso::Untinted>)>,
    (data, assets, npcs): (Option<Res<Data>>, Res<AssetServer>, Option<Res<npcs::Npcs>>),
    (mut cooldown, mut dice, mut looks, mut materials, mut meshes, mut sounds): (
        ResMut<Cooldown>,
        ResMut<Dice>,
        ResMut<Looks>,
        ResMut<Assets<Effect>>,
        ResMut<Assets<Mesh>>,
        MessageWriter<PlayAt>,
    ),
) {
    if cooldown.0 > 0.0 {
        cooldown.0 -= time.delta_secs();
        return;
    }
    let Some((camera, view)) = cameras.iter().next() else {
        return;
    };
    let Some(size) = camera.logical_viewport_size() else {
        return;
    };
    let in_view = |point: Vec3| {
        camera
            .world_to_viewport(view, point)
            .is_ok_and(|p| (0.0..=size.x).contains(&p.x) && (0.0..=size.y).contains(&p.y))
    };
    let Some(point) = vents
        .iter()
        .flat_map(|vents| vents.0.iter().copied())
        .filter(|&point| in_view(point))
        .find(|_| particles::lava_bursts(&mut dice.0))
    else {
        return;
    };
    cooldown.0 = particles::LAVA_BURST_COOLDOWN;
    let Some(data) = data.as_deref() else {
        return;
    };
    make_looks(&mut looks, data, (&assets, &mut materials, npcs.as_deref()));
    debug!("lava bursts: a burst at {point}");
    let burst = LavaBurst::new(&mut dice.0);
    let rock = looks.model.clone();
    launch(
        &mut commands,
        point,
        (burst, rock.as_deref(), particles::METEOR_SCALE),
        &looks,
        (&assets, &mut meshes),
    );
    sounds.write(sound(point));
    flames(&mut commands, point, &looks, (&mut meshes, &mut dice.0));
}

// Not followed (#4925): the arc ends at once at a cell on its way that bars both walks and arrows,
// with no small fire (`0x636D20`, `0x5A7162`).
/// Flies each burst a frame on (`0x79EEE0`, `0x5A6680`'s flag 8): its rock and its glow along the
/// arc, its trail behind; landed, a small fire on the ground there, and it goes with its trail.
fn fly(
    mut commands: Commands,
    time: Res<Time>,
    mut bursts: Query<(Entity, &mut Burst, &Transform)>,
    mut rocks: Query<&mut Transform, Without<Burst>>,
    (heights, orders): (Res<Heights>, crate::fx::Orders),
    (looks, mut meshes, mut dice): (Res<Looks>, ResMut<Assets<Mesh>>, ResMut<Dice>),
) {
    let dt = time.delta_secs().min(0.1);
    let s = iso::MODEL_SCALE;
    let ramp = LavaBurst::ramp();
    for (entity, mut shown, place) in &mut bursts {
        let origin = place.translation;
        let Burst {
            burst,
            rock,
            scale,
            trail,
            glow,
        } = &mut *shown;
        if burst.update(dt, &mut dice.0) {
            let landing = origin + bolt_looks::world(burst.place());
            let ground = heights
                .standing(landing.x, landing.z, None)
                .unwrap_or(origin.y);
            flames(
                &mut commands,
                landing.with_y(ground),
                &looks,
                (&mut meshes, &mut dice.0),
            );
        }
        if burst.done() {
            if let Some(rock) = *rock {
                commands.entity(rock).despawn();
            }
            commands.entity(entity).despawn();
            continue;
        }
        let head = bolt_looks::world(burst.place());
        if let Some(mut transform) = rock.and_then(|rock| rocks.get_mut(rock).ok()) {
            let [a, b] = burst.turns;
            *transform = Transform::from_translation(origin + head)
                .with_rotation(Quat::from_rotation_z(b) * Quat::from_rotation_x(a))
                .with_scale(Vec3::splat(if burst.flies() { *scale * s } else { 0.0 }));
        }
        let mut quads = Quads::default();
        for particle in &burst.system.particles {
            quads.push(
                bolt_looks::world(particle.place),
                particle.size * s,
                particle.angle,
                (Vec2::ZERO, 1.0),
                ramp.at(particle.life),
            );
        }
        // At its object's place in the order, as the original draws the system (#2220).
        let order = orders.at(origin + head);
        if let Some(mut mesh) = meshes.get_mut(&*trail) {
            quads.in_order(order, origin);
            quads.into_mesh(&mut mesh);
        }
        let mut quads = Quads::default();
        if burst.flies() {
            quads.push(
                head,
                particles::LAVA_GLOW_HALF * s,
                0.0,
                (Vec2::ZERO, 1.0),
                particles::LAVA_GLOW_COLOUR,
            );
        }
        if let Some(mut mesh) = meshes.get_mut(&*glow) {
            quads.in_order(order, origin);
            quads.into_mesh(&mut mesh);
        }
    }
}

/// Burns each small fire a frame on (`0x79F6D0`), its flames standing on their feet in their
/// orange, their frames by their age; it goes with its last flame.
fn burn(
    mut commands: Commands,
    time: Res<Time>,
    mut fires: Query<(Entity, &mut Flames, &Transform)>,
    (mut meshes, orders): (ResMut<Assets<Mesh>>, crate::fx::Orders),
) {
    let dt = time.delta_secs().min(0.1);
    let grid = particles::LAVA_FLAMES_GRID;
    for (entity, mut fire, place) in &mut fires {
        let Flames { flames, mesh } = &mut *fire;
        flames.update(dt);
        if flames.done() {
            commands.entity(entity).despawn();
            continue;
        }
        let mut quads = Quads::default();
        for particle in &flames.system.particles {
            let frame = particles::age_frame(particle.life, grid);
            let side = f32::from(grid);
            let corner = Vec2::new(f32::from(frame % grid), f32::from(frame / grid)) / side;
            quads.push_footed(
                bolt_looks::world(particle.place),
                particle.size * iso::MODEL_SCALE,
                0.0,
                (corner, 1.0 / side),
                particles::LAVA_FLAMES_COLOUR,
            );
        }
        if let Some(mut mesh) = meshes.get_mut(&*mesh) {
            // At its object's place in the order, as the original draws the system (#2220).
            let origin = place.translation;
            quads.in_order(orders.at(origin), origin);
            quads.into_mesh(&mut mesh);
        }
    }
}

/// The lava bursts and their small fires.
pub struct LavaBurstsPlugin;

impl Plugin for LavaBurstsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cooldown>()
            .init_resource::<Dice>()
            .init_resource::<Looks>()
            .add_message::<Thrown>()
            .add_systems(
                Update,
                (throw, vent, fly, burn)
                    .chain()
                    .in_set(Playing)
                    .in_set(Unpaused)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}
