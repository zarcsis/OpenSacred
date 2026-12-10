//! The skins over a creature's model, its overlay state (the event `0x109`, the creature's
//! `+0x60`, one at a time, a new one in place of the one before): the fire skin's skin of lava
//! (#2042; docs/re/effects.md, "The fire skin"), the state 10 with the texture `A_LAVA00` that the
//! fire skin's system asks at its start (`0x78BE10`, the action 6) for the action's seconds, its
//! bearer's model drawn a second time with that texture by the model's own coordinates, unlit,
//! added to the frame (`ONE`, `ONE`) and its depth not written, in a grey that pulses by the
//! seconds left (`0x44AD7B`, `0x40D310`; `opensacred_rules::spells::lava_skin_grey`), and the
//! quickening's, the same in `FX_SPEEDUP`; the crusader's strength's crosses (#1092; "The light
//! strikes"), the state 6, its model drawn again so in `FX_CROSS` by its coordinates times 3, in a
//! grey that pulses by the real clock (`0x44AD29`, `0x40CD30`); the stone skin's glow, the state
//! 7, its model drawn again so in `FX_MULTITEXGLOW01` by its coordinates scrolled by the real
//! clock, white (`0x44ACAA`, `0x40CA20`), then the state 8 for 2 s, the glow and the plain model
//! in turns every 0.2 s; and the flesh to stone's skin of stone (#1092; "The flesh to stone"), the
//! state 9 with the texture `FREEZE_STONE01` that the stone's action 7 asks for its hold's
//! seconds, its model drawn again with that texture, lit, laid over by its alpha (`0x44AD50`,
//! `0x40D060`), which, the texture opaque, hides the model under it: here the model's own
//! materials take the stone's texture while it lasts, and give it back. The water form's look is
//! worn so too (#1092; "The light strikes"), the state 1 as its strike ends: the model drawn
//! instead, lit, blended by its alpha, in `GRN_SHADETEXTURE02` taken by its normals (`0x44AB44`,
//! `0x40BD70`; `models::Pass::Water`), then the state 3 for 2 s, that look and the plain model in
//! turns every 0.2 s. A vision, Valor's ghost, the Daemon's vision
//! (`opensacred_rules::spells::VISIONS`, #2519) or a creature that a script marks so
//! (`npcs::Vision`, #3064), wears its look for good, its model never drawn
//! plain (`0x44A9D0`'s state 22 or 23, `0x40C320`): its texture in a grey that pulses by the real
//! clock, times twice the vision's texture taken by its normals, unlit and added to the frame
//! (`models::Pass::Vision`). A creature that `CreateNPC`'s `0x8D` makes emerges in a glow, the
//! state 13 (#3074; docs/re/effects.md, "The emerging glow"): its model drawn again in white, unlit
//! and added, in a grey rising by 0.3 a second to full and falling by 0.2 a second to nothing
//! (`opensacred_rules::spells::emerging_glow`), its own meshes and their copies of a translucent
//! texture and of the effect not drawn while it rises, its shadow as ever. The items it wears,
//! merged onto its model (`GrannyWearSequence`), take the skin with it, and so do those it holds
//! in a hand or carries on its back, objects of their own, as the original's draw hands each its
//! holder's state, timer and texture (`0x44B87C`, #4078; docs/re/effects.md, "The overlay on what
//! a creature holds").

use std::collections::HashMap;

use bevy::camera::visibility::{DynamicSkinnedMeshBounds, NoFrustumCulling, RenderLayers};
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::math::Affine2;
use bevy::mesh::MeshTag;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;
use opensacred_rules::spells::{
    CROSS_SKIN_SCALE, CROSS_SKIN_TEXTURE, EMERGING_FALLS, EMERGING_RISES, GLOW_SKIN_SCROLL,
    GLOW_SKIN_TEXTURE, LAVA_SKIN_TEXTURE, SKIN_BLINK, SPEED_SKIN_TEXTURE, STONED_TEXTURE,
    WATER_SKIN_TEXTURE, cross_skin_grey, emerging_glow, lava_skin_grey, skin_shows, vision_grey,
};

use crate::blended::Layer;
use crate::frame::{Playing, Unpaused};
use crate::game::Data;
use crate::models::{Anchors, ModelMaterial, Pass, in_order};

/// A skin over a creature's model: the fire skin's lava and the quickening's speed (the state
/// 10), the crusader's strength's crosses (6), the stone skin's glow (7, then 8), the stone's (9),
/// the water form's (1, then 3), a vision's look of its texture (the states 22 and 23), which the
/// model wears in place of its own look, the emerging glow (13), or a split blow's (16 to 21).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Overlay {
    Lava,
    Speed,
    Cross,
    Glow,
    Stone,
    Water,
    Vision(&'static str),
    Emerging,
    /// The raised dead's blood lines (the state 11, `0x44AA8E`, #3447), for good.
    Bloodlines,
    /// A split blow's look in its flag's texture (the states 16 to 21,
    /// `opensacred_rules::set_bonuses::SPLIT_SKINS`), drawn as the stone skin's glow without its
    /// blink, which comes only where its bearer wears no other skin ([`ask`]).
    Split(&'static str),
}

/// The blood lines' texture, and their grey's middle and swing: `⌊192 + 64·sin(4t)⌋`, a pulse of
/// about 1.57 s from 128 up (`0x44AACE`, the float 192.0 at `0x890D30`).
const BLOODLINES_TEXTURE: &str = "FX_BLOODLINES";
const BLOODLINES_MIDDLE: f64 = 192.0;
const BLOODLINES_SWING: f64 = 64.0;
const BLOODLINES_PULSE: f64 = 4.0;

/// The blood lines' grey at `t` seconds, of the frame's values (`0x44AACE`), held at 255 at its
/// top's 256.
fn bloodlines_grey(t: f64) -> f32 {
    let grey = BLOODLINES_SWING
        .mul_add((BLOODLINES_PULSE * t).sin(), BLOODLINES_MIDDLE)
        .floor()
        .min(255.0)
        / 255.0;
    #[expect(clippy::cast_possible_truncation, reason = "a grey of 0 to 1")]
    let grey = grey as f32;
    grey
}

/// The emerging glow's seconds in all.
pub(crate) const EMERGING_SECONDS: f32 = EMERGING_RISES + EMERGING_FALLS;

/// A skin asked for its seconds as a save keeps it (#3767), `#[serde(with)]`: any overlay but a
/// vision's look, which its creature's placement asks as it is made and no saved state carries.
pub(crate) mod kept {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::Overlay;

    #[derive(Clone, Copy, Serialize, Deserialize)]
    #[serde(rename = "Overlay")]
    enum Kept {
        Lava,
        Speed,
        Cross,
        Glow,
        Stone,
        Water,
        Emerging,
        Bloodlines,
    }

    pub fn serialize<S: Serializer>(
        skin: &Option<(Overlay, f32)>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        skin.and_then(|(overlay, seconds)| {
            let kept = match overlay {
                Overlay::Lava => Kept::Lava,
                Overlay::Speed => Kept::Speed,
                Overlay::Cross => Kept::Cross,
                Overlay::Glow => Kept::Glow,
                Overlay::Stone => Kept::Stone,
                Overlay::Water => Kept::Water,
                Overlay::Emerging => Kept::Emerging,
                Overlay::Bloodlines => Kept::Bloodlines,
                // A split's look, of 0.3 s, goes unsaved.
                Overlay::Vision(_) | Overlay::Split(_) => return None,
            };
            Some((kept, seconds))
        })
        .serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        from: D,
    ) -> Result<Option<(Overlay, f32)>, D::Error> {
        let skin = Option::<(Kept, f32)>::deserialize(from)?;
        Ok(skin.map(|(kept, seconds)| {
            let overlay = match kept {
                Kept::Lava => Overlay::Lava,
                Kept::Speed => Overlay::Speed,
                Kept::Cross => Overlay::Cross,
                Kept::Glow => Overlay::Glow,
                Kept::Stone => Overlay::Stone,
                Kept::Water => Overlay::Water,
                Kept::Emerging => Overlay::Emerging,
                Kept::Bloodlines => Overlay::Bloodlines,
            };
            (overlay, seconds)
        }))
    }
}

impl Overlay {
    /// The texture its model is drawn in.
    fn texture(self) -> &'static str {
        match self {
            Self::Lava => LAVA_SKIN_TEXTURE,
            Self::Speed => SPEED_SKIN_TEXTURE,
            Self::Cross => CROSS_SKIN_TEXTURE,
            Self::Glow => GLOW_SKIN_TEXTURE,
            Self::Stone => STONED_TEXTURE,
            Self::Water => WATER_SKIN_TEXTURE,
            Self::Vision(texture) | Self::Split(texture) => texture,
            // `DUMMYA_16`, white whole, which the glow's grey alone stands for.
            Self::Emerging => "DUMMYA_16",
            Self::Bloodlines => BLOODLINES_TEXTURE,
        }
    }

    /// Whether its model wears it in place of its own materials, rather than under a copy added
    /// over it.
    fn worn(self) -> bool {
        matches!(self, Self::Stone | Self::Water | Self::Vision(_))
    }

    /// Whether it blinks out for 2 s after its seconds: the stone skin's glow (the state 8) and
    /// the water form (3).
    fn blinks(self) -> bool {
        matches!(self, Self::Glow | Self::Water)
    }
}

/// A creature that wears the raised dead's blood lines already ([`bloodlines`]).
#[derive(Component)]
struct Bloodlined;

/// Gives each creature of the raised dead's flag (`+0x1F4` bit `0x2000000`) its blood lines for
/// good, once (the event `0x109` with 11 and `FX_BLOODLINES.TGA`; docs/re/effects.md, "The light
/// strikes", #3447): the Vampiress's raised (1034, `0x511088`), the raised dead's kills that
/// rise (`followers::chain`) and the scripts' creatures of `0x85` (`CreateNPC`'s `0x48343C`,
/// `SetNPCState`'s `0x46176A`–`0x4618E7`); one of the scripts', no follower, takes the side 2 and
/// the raising's pentagram at its feet too (866).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their components"
)]
fn bloodlines(
    mut commands: Commands,
    mut creatures: Query<
        (
            Entity,
            &mut crate::ai::Mind,
            &GlobalTransform,
            Has<crate::followers::Follower>,
        ),
        (Without<Bloodlined>, Without<crate::npcs::Dies>),
    >,
) {
    for (entity, mut mind, at, follows) in &mut creatures {
        if mind.flags & crate::followers::RAISED == 0 {
            continue;
        }
        debug!("skins: {entity} wears the blood lines");
        commands
            .entity(entity)
            .insert((Bloodlined, Asked(Overlay::Bloodlines, f32::INFINITY)));
        if !follows {
            mind.side = SCRIPTS_RAISED_SIDE;
            crate::vamp_sights::raise(&mut commands, entity, at.translation());
        }
    }
}

/// The side that a script's `0x85` puts its creature on (`0x48BE22`, `0x46176A`).
const SCRIPTS_RAISED_SIDE: u8 = 2;

/// An ask for a bearer's skin, of its seconds (`spells`, `stones`, a split blow's `fight`; a
/// vision's for good, `npcs`).
#[derive(Component, Clone, Copy)]
pub(crate) struct Asked(pub Overlay, pub f32);

/// A bearer's skin: its overlay, its seconds left, whether it blinks out (the stone skin's state
/// 8, the water form's 3), the copies' material once made, whether its model is dressed in it, the
/// copies of its model's meshes that draw it, or its meshes that wear it, each with the material
/// it wore before and the one it wears, and whether they wear it now.
#[derive(Component)]
struct Skin {
    overlay: Overlay,
    left: f32,
    blinking: bool,
    material: Option<Handle<ModelMaterial>>,
    dressed: bool,
    copies: Vec<Entity>,
    swapped: Vec<(Entity, Handle<ModelMaterial>)>,
    worn: Vec<Handle<ModelMaterial>>,
    wearing: bool,
    /// The emerging glow's bearer's own meshes with the layers they are drawn in, which they
    /// leave while it rises, and whether they are left.
    own: Vec<(Entity, Option<RenderLayers>)>,
    unseen: bool,
    /// Whether it is held each frame rather than timed: the water form's look of the Dark Elf
    /// whom set 26 hides ([`hidden_by_set`], #3396), which counts no seconds and blinks not, and
    /// goes at once with the hiding.
    held: bool,
}

impl Skin {
    fn new(overlay: Overlay, left: f32) -> Self {
        Self {
            overlay,
            left,
            blinking: false,
            material: None,
            dressed: false,
            copies: Vec::new(),
            swapped: Vec::new(),
            worn: Vec::new(),
            wearing: true,
            own: Vec::new(),
            unseen: false,
            held: false,
        }
    }

    /// Takes its bearer's own meshes out of every layer (`out`) or puts them back into theirs.
    /// They leave by their render layers, not by their visibility, which `models::follow_detail`
    /// sets again at every frame on the effect's copies (`models::WithEffect`).
    fn unseen(&mut self, commands: &mut Commands, out: bool) {
        if self.unseen == out {
            return;
        }
        self.unseen = out;
        for (mesh, layers) in &self.own {
            if let Ok(mut mesh) = commands.get_entity(*mesh) {
                match (out, layers) {
                    (true, _) => {
                        mesh.insert(RenderLayers::none());
                    }
                    (false, Some(layers)) => {
                        mesh.insert(layers.clone());
                    }
                    (false, None) => {
                        mesh.remove::<RenderLayers>();
                    }
                }
            }
        }
    }

    /// Puts its meshes in its own look (`on`) or in their own materials.
    fn wear(&mut self, commands: &mut Commands, on: bool) {
        if self.wearing == on {
            return;
        }
        self.wearing = on;
        for ((mesh, own), worn) in self.swapped.iter().zip(&self.worn) {
            if let Ok(mut mesh) = commands.get_entity(*mesh) {
                mesh.insert(MeshMaterial3d(if on { worn.clone() } else { own.clone() }));
            }
        }
    }

    /// Takes the skin off its bearer's meshes: its copies go, and its meshes wear their own
    /// materials again.
    fn undress(&mut self, commands: &mut Commands) {
        for copy in self.copies.drain(..) {
            commands.entity(copy).try_despawn();
        }
        for (mesh, own) in self.swapped.drain(..) {
            if let Ok(mut mesh) = commands.get_entity(mesh) {
                mesh.insert(MeshMaterial3d(own));
            }
        }
        self.worn.clear();
        self.unseen(commands, false);
        self.own.clear();
    }
}

/// A mesh of a model, its material converted: its mesh, its material, its joints, its tag and
/// its bounds.
type ModelMesh = (
    &'static Mesh3d,
    &'static MeshMaterial3d<ModelMaterial>,
    Option<&'static SkinnedMesh>,
    &'static MeshTag,
    Has<DynamicSkinnedMeshBounds>,
    Has<NoFrustumCulling>,
);

/// Draws the Dark Elf whom seven pieces of set 26 hide in the water form's look while they hide
/// him (`ai::unseen_hero` of his set alone), as his effect 63 forces his overlay state to 1 for
/// his draw at every tick (`0x5396DB`, `0x599952`–`0x59997B`; docs/re/sets.md §4, "The effect
/// 63", #3396), in place of any other skin; plain at once as he strikes, shoots or casts.
/// The seconds left of the emerging glow that `entity` bears or is asked, as a save keeps it with
/// its model's overlay (`+0x60` to `+0x6C`; docs/re/fight.md, "Sides"); none where it bears none.
pub(crate) fn emerging_left(world: &World, entity: Entity) -> Option<f32> {
    if let Some(&Asked(Overlay::Emerging, left)) = world.get::<Asked>(entity) {
        return Some(left);
    }
    world
        .get::<Skin>(entity)
        .filter(|skin| skin.overlay == Overlay::Emerging)
        .map(|skin| skin.left)
}

/// Gives a loaded creature the emerging glow that its save kept ([`emerging_left`]) in place of
/// the one its making asked anew: the glow going on from its seconds `left`, or, where none, the
/// glow ending at its next frame.
pub(crate) fn emerge_again(creature: &mut EntityWorldMut<'_>, left: Option<f32>) {
    if creature
        .get::<Asked>()
        .is_some_and(|asked| asked.0 == Overlay::Emerging)
    {
        creature.remove::<Asked>();
    }
    match creature.get_mut::<Skin>() {
        Some(mut skin) if skin.overlay == Overlay::Emerging => {
            skin.left = left.unwrap_or(0.0);
        }
        _ => {
            if let Some(left) = left {
                creature.insert(Asked(Overlay::Emerging, left));
            }
        }
    }
}

#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries carry their components"
)]
fn hidden_by_set(
    mut commands: Commands,
    kind: Option<Res<crate::hero::Hero>>,
    mut heroes: Query<
        (
            Entity,
            Option<&crate::fight::Holding>,
            (Has<crate::attack::Striking>, Option<&crate::attack::Attack>),
            Option<&mut Skin>,
        ),
        With<crate::hero::Body>,
    >,
) {
    for (hero, holding, (striking, attack), skin) in &mut heroes {
        let attacking = striking || attack.and_then(crate::attack::Attack::target).is_some();
        let hides = crate::ai::unseen_hero(
            kind.as_deref().map(|hero| hero.creature),
            (None, holding),
            attacking,
        );
        match (hides, skin) {
            (true, Some(skin)) if skin.held => {}
            (true, skin) => {
                if let Some(mut skin) = skin {
                    skin.undress(&mut commands);
                }
                commands.entity(hero).insert(Skin {
                    held: true,
                    ..Skin::new(Overlay::Water, f32::INFINITY)
                });
            }
            (false, Some(mut skin)) if skin.held => {
                skin.undress(&mut commands);
                commands.entity(hero).remove::<Skin>();
            }
            (false, _) => {}
        }
    }
}

/// Gives each asking bearer its skin, or its skin its new seconds, as the event `0x109` sets the
/// state and its timer anew: a skin of another overlay in place of the one it wore; a split's look
/// only to a bearer of none, as a blow's handler sets its state only where the state is 0
/// (`0x5321AD`–`0x532571`).
fn ask(mut commands: Commands, mut asked: Query<(Entity, &Asked, Option<&mut Skin>)>) {
    for (bearer, &Asked(overlay, seconds), skin) in &mut asked {
        commands.entity(bearer).remove::<Asked>();
        match skin {
            Some(_) if matches!(overlay, Overlay::Split(_)) => {}
            Some(mut skin) if skin.overlay == overlay => {
                skin.left = seconds;
                skin.blinking = false;
            }
            skin => {
                if let Some(mut skin) = skin {
                    skin.undress(&mut commands);
                }
                commands.entity(bearer).insert(Skin::new(overlay, seconds));
            }
        }
    }
}

/// The texture of `overlay`, loaded, where the assets have it: the stone's as a model's own; any
/// other skin's repeated along both its axes, as the crosses' and the glow's coordinates run past
/// its edges, and without its smaller levels, as the original's textures have one, so that its
/// streaks and crosses keep their contrast on a small model rather than averaging out (#2169).
fn texture(data: Option<&Data>, server: &AssetServer, overlay: Overlay) -> Option<Handle<Image>> {
    let name = overlay.texture();
    let path = data.and_then(|data| crate::fx::texture_path(&data.0.assets, name));
    let Some(path) = path else {
        warn!("skins: no texture {name}; the skin is not drawn");
        return None;
    };
    if overlay == Overlay::Stone {
        return Some(server.load(path));
    }
    Some(
        server
            .load_builder()
            .with_settings(|settings: &mut ImageLoaderSettings| {
                settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    lod_max_clamp: 0.0,
                    address_mode_u: ImageAddressMode::Repeat,
                    address_mode_v: ImageAddressMode::Repeat,
                    ..ImageSamplerDescriptor::linear()
                });
            })
            .load::<Image>(path),
    )
}

/// Dresses each bearer's model in its skin once its meshes are converted (`models`): its own
/// meshes and the items it wears, not those it holds or carries on its back. The lava, the speed,
/// the crosses and the glow draw a copy of each, the same mesh skinned to the same joints, tagged
/// with the same slot, added in the objects' layer of the blended things; the stone gives each its
/// material with the stone's texture, lit, a material of the stone for each material the model
/// wears; the water form and a vision give each a material of their looks so (`models::water`,
/// `models::vision`).
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system's queries name their components"
)]
fn dress(
    mut commands: Commands,
    mut skins: Query<(Entity, &mut Skin)>,
    (children, meshes, looks): (
        Query<&Children>,
        Query<ModelMesh>,
        Query<
            (
                Option<&RenderLayers>,
                Has<crate::models::Fringe>,
                Has<crate::models::WithEffect>,
            ),
            With<Mesh3d>,
        >,
    ),
    (data, server, anchors): (Option<Res<Data>>, Res<AssetServer>, Res<Anchors>),
    mut materials: ResMut<Assets<ModelMaterial>>,
    real: Res<Time<Real>>,
) {
    for (bearer, mut skin) in &mut skins {
        if skin.dressed {
            continue;
        }
        let mut own = Vec::new();
        let mut stack = vec![bearer];
        while let Some(entity) = stack.pop() {
            if meshes.contains(entity) {
                own.push(entity);
            }
            stack.extend(children.get(entity).into_iter().flatten());
        }
        if own.is_empty() {
            continue;
        }
        skin.dressed = true;
        let overlay = skin.overlay;
        if overlay.worn() {
            // Without its texture the skin lasts unseen.
            let Some(look) = texture(data.as_deref(), &server, overlay) else {
                continue;
            };
            let mut made: HashMap<AssetId<ModelMaterial>, Handle<ModelMaterial>> = HashMap::new();
            for entity in own {
                let Ok((_, worn, ..)) = meshes.get(entity) else {
                    continue;
                };
                let Some(base) = materials.get(&worn.0).cloned() else {
                    continue;
                };
                let material = made
                    .entry(worn.0.id())
                    .or_insert_with(|| {
                        if overlay == Overlay::Water {
                            return materials.add(crate::models::water(
                                base.base,
                                &anchors,
                                look.clone(),
                            ));
                        }
                        if let Overlay::Vision(_) = overlay {
                            return materials.add(crate::models::vision(
                                base.base,
                                &anchors,
                                look.clone(),
                                grey(overlay, 0.0, real.elapsed_secs_f64()),
                            ));
                        }
                        let mut base = base;
                        base.base.base_color = Color::WHITE;
                        base.base.base_color_texture = Some(look.clone());
                        crate::models::set_lit(&mut base, true);
                        materials.add(base)
                    })
                    .clone();
                skin.swapped.push((entity, worn.0.clone()));
                skin.worn.push(material.clone());
                commands.entity(entity).insert(MeshMaterial3d(material));
            }
        } else {
            let left = skin.left;
            // The emerging glow is drawn once over each of its bearer's own meshes, not over their
            // copies of a translucent texture and of the effect, which go out with them while it
            // rises (`0x44ADA7`, #3074).
            if overlay == Overlay::Emerging {
                skin.own = own
                    .iter()
                    .map(|&mesh| {
                        let layers = looks
                            .get(mesh)
                            .ok()
                            .and_then(|(layers, ..)| layers.cloned());
                        (mesh, layers)
                    })
                    .collect();
                own.retain(|&mesh| {
                    looks
                        .get(mesh)
                        .is_ok_and(|(_, fringe, with_effect)| !fringe && !with_effect)
                });
            }
            let material = skin
                .material
                .get_or_insert_with(|| {
                    let added = StandardMaterial {
                        base_color: grey(overlay, left, 0.0),
                        base_color_texture: (overlay != Overlay::Emerging)
                            .then(|| texture(data.as_deref(), &server, overlay))
                            .flatten(),
                        uv_transform: coordinates(overlay, 0.0),
                        unlit: true,
                        ..default()
                    };
                    materials.add(in_order(added, &anchors, Pass::Added(Layer::Objects)))
                })
                .clone();
            for entity in own {
                let Ok((mesh, _, skinned, tag, dynamic, unculled)) = meshes.get(entity) else {
                    continue;
                };
                // After the night's pass, which leaves it as it is: the original adds it unlit in
                // its own grey, which no night's light darkens (`0x40D310`; #2172).
                let mut copy = commands.spawn((
                    Mesh3d(mesh.0.clone()),
                    MeshMaterial3d(material.clone()),
                    tag.clone(),
                    ChildOf(entity),
                    RenderLayers::layer(crate::iso::UNTINTED),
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
                skin.copies.push(copy.id());
            }
        }
        debug!(
            "skins: {bearer} wears {:?} over {} meshes for {:.1} s",
            skin.overlay,
            skin.copies.len() + skin.swapped.len(),
            skin.left
        );
    }
}

/// An added skin's grey at `left` seconds still to run and `real` seconds of the real clock: the
/// lava's and the speed's by the seconds left, the crosses' and a vision's by the real clock, the
/// glow and a split's white. A
/// grey of the frame's values in linear light, as the model's material takes it: its texels are
/// decoded, multiplied by it and encoded again (`standard.wesl`), so that the frame takes the
/// texels' values times the grey, as the original's device adds them (#2169).
fn grey(overlay: Overlay, left: f32, real: f64) -> Color {
    let grey = match overlay {
        Overlay::Lava | Overlay::Speed => lava_skin_grey(left),
        Overlay::Cross => cross_skin_grey(real * 1000.0),
        Overlay::Vision(_) => vision_grey(real * 1000.0),
        Overlay::Emerging => emerging_glow(EMERGING_SECONDS - left).0,
        // The skin's own timer counted by the real clock (**estimate**: its phase alone).
        Overlay::Bloodlines => bloodlines_grey(real),
        Overlay::Glow | Overlay::Split(_) | Overlay::Stone | Overlay::Water => 1.0,
    };
    Color::srgb(grey, grey, grey)
}

/// An added skin's texture coordinates at `real` seconds of the real clock: the crosses' times 3,
/// the glow's and a split's scrolled along both by 0.05 a second.
fn coordinates(overlay: Overlay, real: f64) -> Affine2 {
    match overlay {
        Overlay::Cross => Affine2::from_scale(Vec2::splat(CROSS_SKIN_SCALE)),
        Overlay::Glow | Overlay::Split(_) => {
            let scroll = (real * f64::from(GLOW_SKIN_SCROLL)).fract();
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a share of the texture below 1"
            )]
            let scroll = scroll as f32;
            Affine2::from_translation(Vec2::splat(scroll))
        }
        Overlay::Lava
        | Overlay::Speed
        | Overlay::Stone
        | Overlay::Water
        | Overlay::Vision(_)
        | Overlay::Emerging
        | Overlay::Bloodlines => Affine2::IDENTITY,
    }
}

/// Runs each skin on: its seconds count down (`0x44A520`), the lava's and the speed's grey pulses
/// by them, the crosses' by the real clock, and the glow scrolls; its seconds over, the glow and
/// the water form blink for 2 s more (the states 8 and 3), then the skin is taken off and its
/// bearer is as before.
fn run(
    mut commands: Commands,
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut skins: Query<(Entity, &mut Skin)>,
    mut visibilities: Query<&mut Visibility>,
    mut materials: ResMut<Assets<ModelMaterial>>,
) {
    let dt = time.delta_secs();
    let now = real.elapsed_secs_f64();
    for (bearer, mut skin) in &mut skins {
        if !skin.held {
            skin.left -= dt;
        }
        if skin.left < 0.0 && skin.overlay.blinks() && !skin.blinking {
            skin.blinking = true;
            skin.left += SKIN_BLINK;
        }
        if skin.left < 0.0 {
            skin.undress(&mut commands);
            commands.entity(bearer).remove::<Skin>();
            continue;
        }
        // Its bearer's model made anew (a quickening's pace, an item worn or taken in hand), its
        // copies or its swapped meshes went with its meshes: it is dressed again on the new ones.
        if skin.copies.iter().any(|&copy| !visibilities.contains(copy))
            || skin
                .swapped
                .iter()
                .any(|&(mesh, _)| !visibilities.contains(mesh))
        {
            skin.undress(&mut commands);
            skin.dressed = false;
            continue;
        }
        // The emerging glow's bearer unseen while it rises (`0x44ADA7`, #3074), and drawn by the
        // options' detail while it falls (docs/decisions/drawing.md, "Emerging glow's fall by the
        // options' detail").
        if skin.overlay == Overlay::Emerging && skin.dressed {
            let rises = emerging_glow(EMERGING_SECONDS - skin.left).1;
            skin.unseen(&mut commands, rises);
        }
        if skin.blinking {
            // The water form's look and its plain model in turns.
            let shows = skin_shows(skin.left);
            skin.wear(&mut commands, shows);
            let shown = if shows {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            for &copy in &skin.copies {
                if let Ok(mut visibility) = visibilities.get_mut(copy) {
                    visibility.set_if_neq(shown);
                }
            }
        }
        if let Some(mut material) = skin
            .material
            .as_ref()
            .and_then(|material| materials.get_mut(material))
        {
            material.base.base_color = grey(skin.overlay, skin.left, now);
            material.base.uv_transform = coordinates(skin.overlay, now);
        }
        // A vision's own materials pulse by the real clock.
        if let Overlay::Vision(_) = skin.overlay {
            let grey = grey(skin.overlay, skin.left, now);
            for worn in &skin.worn {
                if let Some(mut material) = materials.get_mut(worn) {
                    material.base.base_color = grey;
                }
            }
        }
    }
}

/// The skins over the creatures' models.
pub struct SkinsPlugin;

impl Plugin for SkinsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (hidden_by_set, bloodlines, ask, dress, run)
                .chain()
                .in_set(Playing)
                .in_set(Unpaused),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loaded_creature_takes_its_emerging_glow_as_saved_in_place_of_its_makings() {
        let mut world = World::new();
        let asked = world.spawn(Asked(Overlay::Emerging, EMERGING_SECONDS)).id();
        let worn = world.spawn(Skin::new(Overlay::Emerging, 3.0)).id();
        let other = world.spawn(Skin::new(Overlay::Glow, 3.0)).id();
        assert_eq!(emerging_left(&world, asked), Some(EMERGING_SECONDS));
        assert_eq!(emerging_left(&world, worn), Some(3.0));
        assert_eq!(emerging_left(&world, other), None);
        // Its making's ask gives way to the saved seconds, or goes where none was saved.
        emerge_again(&mut world.entity_mut(asked), Some(5.0));
        assert!(matches!(
            world.get::<Asked>(asked),
            Some(&Asked(Overlay::Emerging, left)) if left == 5.0
        ));
        emerge_again(&mut world.entity_mut(asked), None);
        assert!(world.get::<Asked>(asked).is_none());
        // A glow worn already goes on from the saved seconds, or ends at its next frame.
        emerge_again(&mut world.entity_mut(worn), Some(1.5));
        assert_eq!(emerging_left(&world, worn), Some(1.5));
        emerge_again(&mut world.entity_mut(worn), None);
        assert_eq!(emerging_left(&world, worn), Some(0.0));
        // Another skin stays as it is where no glow was saved.
        emerge_again(&mut world.entity_mut(other), None);
        assert!(world.get::<Asked>(other).is_none());
        assert_eq!(world.get::<Skin>(other).map(|skin| skin.left), Some(3.0));
    }

    #[test]
    fn a_raised_creature_wears_the_blood_lines_and_a_scripts_takes_the_side_2() {
        let mut app = App::new();
        app.add_systems(Update, bloodlines);
        let mind = |flags| {
            crate::ai::Mind::new(
                Vec3::ZERO,
                flags,
                (false, false),
                None,
                [70.0, 180.0],
                (76, 3),
            )
        };
        let raised = crate::followers::RAISED;
        let scripts = app
            .world_mut()
            .spawn((mind(raised | 0x1), GlobalTransform::default()))
            .id();
        let master = app.world_mut().spawn_empty().id();
        let followers = app
            .world_mut()
            .spawn((
                mind(raised),
                GlobalTransform::default(),
                crate::followers::Follower::of(master),
            ))
            .id();
        let plain = app
            .world_mut()
            .spawn((mind(0x1), GlobalTransform::default()))
            .id();
        let side = app
            .world()
            .get::<crate::ai::Mind>(followers)
            .map(|m| m.side);
        app.update();
        let world = app.world();
        assert!(world.get::<Bloodlined>(scripts).is_some());
        assert!(
            world
                .get::<Asked>(scripts)
                .is_some_and(|asked| asked.0 == Overlay::Bloodlines)
        );
        assert_eq!(
            world.get::<crate::ai::Mind>(scripts).map(|m| m.side),
            Some(2)
        );
        assert!(world.get::<Bloodlined>(followers).is_some());
        assert_eq!(
            world.get::<crate::ai::Mind>(followers).map(|m| m.side),
            side
        );
        assert!(world.get::<Bloodlined>(plain).is_none());
    }

    #[test]
    fn the_blood_lines_pulse_from_128_to_255_about_every_1_57_s() {
        assert!((bloodlines_grey(0.0) - 192.0 / 255.0).abs() < 1e-6);
        let top = std::f64::consts::FRAC_PI_8;
        assert!((bloodlines_grey(top) - 1.0).abs() < 1e-6);
        assert!((bloodlines_grey(3.0 * top) - 128.0 / 255.0).abs() < 1e-6);
        assert!((bloodlines_grey(top + std::f64::consts::FRAC_PI_2) - 1.0).abs() < 1e-6);
    }

    /// The grey is the original's value in the frame (#2169): an sRGB colour, which the material
    /// takes in linear light and its encoding gives back, so that the texels' values are
    /// multiplied by it, not linear light, which the encoding would raise.
    #[test]
    fn grey_is_the_frames_value() {
        for left in [0.0, 0.3, 0.7, 1.2] {
            let grey = grey(Overlay::Speed, left, 0.0);
            assert!((grey.to_srgba().red - lava_skin_grey(left)).abs() < 1e-6);
            assert!(grey.to_linear().red < lava_skin_grey(left));
        }
        let crosses = grey(Overlay::Cross, 0.0, 0.25);
        assert!((crosses.to_srgba().red - cross_skin_grey(250.0)).abs() < 1e-6);
        assert_eq!(grey(Overlay::Glow, 0.0, 0.0).to_srgba().red, 1.0);
    }

    /// The stone and the water form are worn in place of the model's look; the glow and the water
    /// form blink out for 2 s after their seconds.
    #[test]
    fn the_worn_and_the_blinking_skins() {
        assert!(Overlay::Stone.worn() && Overlay::Water.worn());
        assert!(!Overlay::Lava.worn() && !Overlay::Glow.worn());
        assert!(Overlay::Glow.blinks() && Overlay::Water.blinks());
        assert!(!Overlay::Stone.blinks() && !Overlay::Speed.blinks());
        assert_eq!(Overlay::Water.texture(), "GRN_SHADETEXTURE02");
    }

    /// A split blow's look comes only to a bearer of no skin, white, scrolled as the glow, with no
    /// blink, and goes unsaved.
    #[test]
    fn a_split_blows_look_comes_only_where_no_skin_is_worn() {
        use bevy::ecs::system::RunSystemOnce;
        let split = Overlay::Split("FX_MULTITEXBASE02");
        let mut world = World::new();
        let bare = world.spawn(Asked(split, 0.3)).id();
        let glowing = world
            .spawn((Skin::new(Overlay::Glow, 5.0), Asked(split, 0.3)))
            .id();
        world.run_system_once(ask).unwrap();
        let worn = |world: &World, bearer| {
            world
                .get::<Skin>(bearer)
                .map(|skin| (skin.overlay, skin.left))
        };
        assert_eq!(worn(&world, bare), Some((split, 0.3)));
        assert_eq!(worn(&world, glowing), Some((Overlay::Glow, 5.0)));
        assert!(world.get::<Asked>(glowing).is_none());
        assert_eq!(split.texture(), "FX_MULTITEXBASE02");
        assert!(!split.worn() && !split.blinks());
        assert_eq!(grey(split, 0.3, 0.0).to_srgba().red, 1.0);
        assert_eq!(coordinates(split, 2.0), coordinates(Overlay::Glow, 2.0));
        let mut saved = String::new();
        kept::serialize(
            &Some((split, 0.3)),
            &mut ron::Serializer::new(&mut saved, None).unwrap(),
        )
        .unwrap();
        assert_eq!(saved, "None");
    }
}
