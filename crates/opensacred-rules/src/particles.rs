//! The particle systems' machinery (docs/re/effects.md, "The particle systems"), with no engine:
//! the particles of 64 bytes, the emitter layers of their rates, the emission blocks, the colour
//! ramps of 256 entries over a particle's life, the update of `0x7640C0` and the emission of
//! `0x764760`; and the systems made of it, class by class of the original's `cParticleSystem_*`,
//! each with its tables and its clock: the fires, the smokes, the geyser and the magic fire of
//! `cParticleSystem_smoke` (#1092, docs/re/effects.md, "The fires and smokes"), the torches'
//! flames, the bursts at a body's or a model's vertices, the items' glitter and their own glows,
//! the bolts, the sights of the spells and of the combat arts, the creatures' fires and spits,
//! the blood and the bodies' ends, and the looks of the traps' and the scripts' objects.
//!
//! Places, sizes and speeds are in the models' units, the third coordinate up.
//!
//! Every system emits at the options' detail that held as it started ([`set_detail`],
//! [`interval_factor`]), as every class of the original multiplies its blocks' intervals at its
//! start.

use std::sync::atomic::{AtomicU8, Ordering};

use crate::spawning::Dice;

/// Whether an FX object of the type `kind` is persistent (the set-up `0x5A0C50`'s tail, its
/// `+0x14` bit `0x10000000` left clear; docs/re/effects.md, "The set-up: one system per type"):
/// the simulation's tick keeps it in a sector that is not active, where it ends one of any other
/// type at once (`0x5A6210`, #3049).
pub fn persistent(kind: u32) -> bool {
    matches!(
        kind,
        768 | 771
            | 787
            | 795
            | 802
            | 810..=813
            | 827..=830
            | 832
            | 833
            | 841
            | 853
            | 854
            | 876
            | 879
            | 881
            | 882
            | 884..=886
            | 889
            | 890
            | 894..=900
            | 904
            | 939
            | 1160
            | 1161
            | 1175..=1181
    )
}

/// The options' detail (`DETAILLEVEL`, the byte `0x182EE78`), 0 to 2, that the systems started
/// from now take: the high's 2 until the game sets it.
static DETAIL: AtomicU8 = AtomicU8::new(2);

/// Sets the options' detail, 0 to 2, that the systems started from now take ([`System::new`]).
pub fn set_detail(detail: u8) {
    DETAIL.store(detail.min(2), Ordering::Relaxed);
}

/// The factor of the emitters' intervals at the options' detail `detail`: 1 at 2, 1.5 at 1 and
/// 2.2 at 0, which every class of the original multiplies its blocks' intervals by at its start
/// (docs/re/effects.md, "The particle systems").
pub fn interval_factor(detail: u8) -> f32 {
    match detail {
        0 => 2.2,
        1 => 1.5,
        _ => 1.0,
    }
}

/// A particle (`0x7640C0`, `0x764760`): its place, velocity, buoyancy (each second its upward
/// velocity falls by it, so a negative one rises), size (the half side of its quad), life (255 at
/// its birth, dying at 0), angle and its speed, and its layer.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Particle {
    pub place: [f32; 3],
    pub velocity: [f32; 3],
    pub buoyancy: f32,
    pub size: f32,
    pub life: f32,
    pub angle: f32,
    pub spin: f32,
    pub layer: u8,
    /// Its frame of the texture's grid.
    pub frame: u8,
    /// Its own colour, of 1, where its block gives one (the plants' healing's butterflies), else
    /// white.
    pub colour: [f32; 3],
}

impl Particle {
    /// Whether it lives: its life and its size above 0.
    pub fn alive(&self) -> bool {
        self.life > 0.0 && self.size > 0.0
    }
}

/// An emitter layer's rates a second (32 bytes): of the buoyancy, the life (−200 lives 1.275 s),
/// the size and the angle; the wind its buoyancy carries it by; and its pull toward the system's
/// place (`+0x1C`), by which its particles' velocity turns toward it each second.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Layer {
    pub buoyancy: f32,
    pub life: f32,
    pub size: f32,
    pub angle: f32,
    pub wind: [f32; 3],
    pub pull: f32,
}

impl Layer {
    /// The layer with `wind` for its own, as the classes that copy the renderer's wind into their
    /// layers' (`+0x10` … `+0x18`) have it.
    pub fn blown(self, wind: [f32; 3]) -> Self {
        Self { wind, ..self }
    }
}

/// The renderer's wind at the minute `minute` of the day, in the models' frame (`0x41A4F0`
/// writes it at each frame, `+0x68` … `+0x74`; docs/re/effects.md, "The update"):
/// `(cos θ, sin θ, 0)` times its length `k`, `θ = 0.0043641417·m` and
/// `k = 2·|m/1439 − 0.5| + 0.2`, so that it turns once a day in the ground's plane, 1.2 long at
/// midnight and 0.2 at noon.
pub fn renderer_wind(minute: u16) -> [f32; 3] {
    let m = f32::from(minute);
    let theta = 0.004_364_141_7 * m;
    let k = 2.0 * (m / 1439.0 - 0.5).abs() + 0.2;
    [k * theta.cos(), k * theta.sin(), 0.0]
}

/// A value and its spread, which adds a uniform `[−spread, spread]`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spread<T> {
    pub value: T,
    pub spread: T,
}

/// A spread as a save keeps it: its value and its spread, a pair of no name, so that the spreads
/// of a number and of a point keep apart in the saves' layout.
impl<T: serde::Serialize> serde::Serialize for Spread<T> {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        (&self.value, &self.spread).serialize(to)
    }
}

impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for Spread<T> {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let (value, spread) = <(T, T)>::deserialize(from)?;
        Ok(Self { value, spread })
    }
}

const fn spread<T>(value: T, spread: T) -> Spread<T> {
    Spread { value, spread }
}

/// An emission block (100 bytes a layer): a particle's buoyancy, size, angle, its speed, its
/// velocity and its offset from the system's place, each with its spread, and the interval
/// between two particles in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Block {
    pub buoyancy: Spread<f32>,
    pub size: Spread<f32>,
    pub angle: Spread<f32>,
    pub spin: Spread<f32>,
    pub velocity: Spread<[f32; 3]>,
    pub offset: Spread<[f32; 3]>,
    pub interval: f32,
    /// A frame of the texture's grid at random below it, the first for 0 or 1, the particle's
    /// layer for [`FRAME_OF_LAYER`] (`+0x60`).
    pub frames: u8,
    /// A colour of each particle's own and its spread, of 1 (`+0x50`, `+0x54`): rolled where it
    /// spreads, else white.
    pub colour: Spread<[f32; 3]>,
}

/// A block's frames that give each particle the frame of its layer's index (`0x764760`).
pub const FRAME_OF_LAYER: u8 = 0xFF;

/// A colour ramp over a particle's life (`0x763F50`): 256 entries of red, green, blue and alpha in
/// 0 to 1, the entry 255 the colour at its birth and the entry 0 at its death.
#[derive(Clone, Debug, PartialEq)]
pub struct Ramp(pub [[f32; 4]; 256]);

/// A ramp as a save keeps it: its entries in order, a shorter list read back padded with none.
impl serde::Serialize for Ramp {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.0.as_slice().serialize(to)
    }
}

impl<'de> serde::Deserialize<'de> for Ramp {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let kept = Vec::<[f32; 4]>::deserialize(from)?;
        let mut entries = [[0.0; 4]; 256];
        for (entry, kept) in entries.iter_mut().zip(kept) {
            *entry = kept;
        }
        Ok(Self(entries))
    }
}

impl Ramp {
    /// The ramp from `start` through `keys`, from the entry 255 down, each key's count of entries
    /// going from the colour before it toward it, `s/count` of the way at its `s`-th entry
    /// (`0x763FB7`…`0x76406E`): its first entry the colour before it, and the key itself first
    /// reached at the next key's first entry; the counts sum to 256.
    pub fn new(start: [f32; 4], keys: &[([f32; 4], u16)]) -> Self {
        let mut entries = [[0.0; 4]; 256];
        let mut at = 255_usize;
        let mut from = start;
        for &(to, count) in keys {
            for step in 0..count {
                let share = f32::from(step) / f32::from(count);
                if let Some(entry) = entries.get_mut(at) {
                    *entry = std::array::from_fn(|k| from[k] + (to[k] - from[k]) * share);
                }
                at = at.saturating_sub(1);
            }
            from = to;
        }
        Self(entries)
    }

    /// The colour at the life `life`, its entry rounded down.
    pub fn at(&self, life: f32) -> [f32; 4] {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a life of 0 to 255, rounded down to its entry"
        )]
        let entry = life.clamp(0.0, 255.0) as usize;
        self.0[entry.min(255)]
    }
}

/// A uniform number of `[−1, 1]` by `dice`, as the client's `rand()` / 32767 · 2 − 1.
fn signed(dice: &mut impl Dice) -> f32 {
    let roll = f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
    roll * 2.0 - 1.0
}

fn spread_f32(value: Spread<f32>, dice: &mut impl Dice) -> f32 {
    value.value + value.spread * signed(dice)
}

fn spread_3(value: Spread<[f32; 3]>, dice: &mut impl Dice) -> [f32; 3] {
    std::array::from_fn(|k| value.value[k] + value.spread[k] * signed(dice))
}

/// A particle's own colour, of 1, rolled about `colour` by `spread`, both of 1, as the emission
/// rolls it (`0x764760` at `0x765209`, #3155): each byte of the colour's word, the alpha (opaque,
/// with no spread), red, green and blue in turn, its value less its spread plus twice its spread
/// by a roll, truncated and ORed unclamped into the word shifted a byte on, so that a byte above
/// 255 sets the lowest bit of the byte above it and one below 0 every bit above it.
pub fn rolled_colour(colour: [f32; 3], spread: [f32; 3], dice: &mut impl Dice) -> [f32; 3] {
    let [r, g, b] = colour.map(|c| c * 255.0);
    let [sr, sg, sb] = spread.map(|s| s * 255.0);
    let word = [(255.0, 0.0), (r, sr), (g, sg), (b, sb)].into_iter().fold(
        0_u32,
        |word, (value, spread)| {
            let unit = f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
            let byte = crate::fight::truncated(f64::from(value - spread + 2.0 * spread * unit));
            let byte = i32::try_from(byte).unwrap_or(0).cast_unsigned();
            (word << 8) | byte
        },
    );
    [16, 8, 0].map(|shift| f32::from(u8::try_from((word >> shift) & 0xFF).unwrap_or(0)) / 255.0)
}

/// A system's particles, its clock, when it last emitted (0 before its first emission), and the
/// detail's factor of its intervals ([`interval_factor`]).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct System {
    pub particles: Vec<Particle>,
    pub clock: f32,
    last: f32,
    factor: f32,
}

impl Default for System {
    fn default() -> Self {
        Self::new(0)
    }
}

impl System {
    /// A system of up to `count` particles, at the options' detail that holds now
    /// ([`set_detail`]).
    pub fn new(count: usize) -> Self {
        Self::at_factor(count, interval_factor(DETAIL.load(Ordering::Relaxed)))
    }

    /// A system of up to `count` particles whose blocks' intervals take the factor `factor`.
    pub fn at_factor(count: usize, factor: f32) -> Self {
        Self {
            particles: Vec::with_capacity(count),
            clock: 0.0,
            last: 0.0,
            factor,
        }
    }

    /// The detail's factor of its intervals.
    pub fn factor(&self) -> f32 {
        self.factor
    }

    /// One frame of `dt` seconds of each living particle by its layer's rates (`0x7640C0`): its
    /// place moves by its velocity, its upward velocity falls by `dt` times its buoyancy and its
    /// velocity takes that much of the wind, its angle turns by its speed, and its buoyancy, life,
    /// size and angle change by the layer's rates; the dead are dropped.
    pub fn update(&mut self, dt: f32, layers: &[Layer]) {
        self.update_over(dt, layers, None);
    }

    /// [`Self::update`], each particle bouncing at the height `ground` of the system's frame
    /// without loss (`0x7645C0`, the mode 0): its vertical velocity turned about where its place
    /// lies at or below it, after its move and before its layer's rates.
    pub fn update_over(&mut self, dt: f32, layers: &[Layer], ground: Option<f32>) {
        self.run(dt, layers, ground.map(Ground::Bounces));
    }

    /// [`Self::update`], each particle dying at the height `ground` of the system's frame
    /// (`0x7645C0`, the mode 2): its life set to 0 where its place lies at or below it, after its
    /// move and before its layer's rates.
    pub fn update_to_ground(&mut self, dt: f32, layers: &[Layer], ground: f32) {
        self.run(dt, layers, Some(Ground::Stops(ground)));
    }

    /// [`Self::update`] of a system at `place`, which its layers' pull draws its particles to.
    pub fn update_toward(&mut self, dt: f32, layers: &[Layer], place: [f32; 3]) {
        self.clock += dt;
        for particle in &mut self.particles {
            let Some(layer) = layers.get(usize::from(particle.layer)) else {
                particle.life = 0.0;
                continue;
            };
            age(particle, dt, layer, None, Some(place));
        }
        self.particles.retain(Particle::alive);
    }

    fn run(&mut self, dt: f32, layers: &[Layer], ground: Option<Ground>) {
        self.clock += dt;
        for particle in &mut self.particles {
            let Some(layer) = layers.get(usize::from(particle.layer)) else {
                particle.life = 0.0;
                continue;
            };
            age(particle, dt, layer, ground, None);
        }
        self.particles.retain(Particle::alive);
    }

    /// Emits, at the system's place (the origin), its first particle at once and then as many
    /// particles as whole intervals of the first block, times the detail's factor, have passed
    /// since the last emission, each of a block that `pick` chooses and aged by its share of the
    /// time (`0x764760`), up to `count` alive.
    pub fn emit(&mut self, blocks: &[Block], layers: &[Layer], count: usize, dice: &mut impl Dice) {
        self.emit_at(blocks, layers, count, dice, |_, _| [0.0; 3]);
    }

    /// [`Self::emit`] by a system whose place went from `from` to `to` in the frame of `dt`
    /// seconds that its clock ran last (no flag 2: the particles stay in the world): each
    /// particle born at its offset from the place the system passed at its moment, so that a
    /// trail lies along its way.
    pub fn emit_along(
        &mut self,
        blocks: &[Block],
        layers: &[Layer],
        count: usize,
        (from, to): ([f32; 3], [f32; 3]),
        dt: f32,
        dice: &mut impl Dice,
    ) {
        let start = self.clock - dt;
        self.emit_at(blocks, layers, count, dice, |moment, _| {
            let share = if dt > 0.0 {
                ((moment - start) / dt).clamp(0.0, 1.0)
            } else {
                1.0
            };
            std::array::from_fn(|k| from[k] + (to[k] - from[k]) * share)
        });
    }

    /// [`Self::emit_along`] by a system of two points that went from `from` to `to` (`0x766200`):
    /// each particle born at a point at random along the segment between them at its moment.
    pub fn emit_along_segment(
        &mut self,
        blocks: &[Block],
        layers: &[Layer],
        count: usize,
        (from, to): ([[f32; 3]; 2], [[f32; 3]; 2]),
        dt: f32,
        dice: &mut impl Dice,
    ) {
        let start = self.clock - dt;
        self.emit_at(blocks, layers, count, dice, |moment, dice| {
            let share = if dt > 0.0 {
                ((moment - start) / dt).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let [a, b]: [[f32; 3]; 2] = std::array::from_fn(|end| {
                std::array::from_fn(|k| from[end][k] + (to[end][k] - from[end][k]) * share)
            });
            let along = f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
            std::array::from_fn(|k| a[k] + (b[k] - a[k]) * along)
        });
    }

    /// A burst of `count` particles of `block` at once, of the layer 0, while the system has room
    /// below `room` (`0x764760` of a block of the interval 0).
    pub fn burst(&mut self, block: &Block, count: usize, room: usize, dice: &mut impl Dice) {
        for _ in 0..count {
            if self.particles.len() >= room {
                break;
            }
            self.particles.push(born(block, 0, dice));
        }
    }

    /// [`Self::emit`], each particle born at its offset from `place` of its moment: the first
    /// block's offset, whatever the particle's block, and its own block's spread about it, as the
    /// steady emission of `0x764760` reads the first block's `+0x38` alone (#2070).
    fn emit_at<D: Dice>(
        &mut self,
        blocks: &[Block],
        layers: &[Layer],
        count: usize,
        dice: &mut D,
        mut place: impl FnMut(f32, &mut D) -> [f32; 3],
    ) {
        let Some(first) = blocks.first() else {
            return;
        };
        let interval = first.interval * self.factor;
        if interval <= 0.0 {
            return;
        }
        // While it has not emitted, the moment of its last emission 0, its first particle at
        // once, of the block that `pick` chooses at that block's own offset, unaged, and the
        // moment its clock, so that the others come whole intervals after it; with no room,
        // none, and it tries again at its next call (`0x764760`'s `+0x2084`, #4270).
        if self.last == 0.0 {
            if self.particles.len() >= count {
                return;
            }
            let layer = pick(blocks, dice);
            if let (Some(block), Some(_)) = (blocks.get(layer), layers.get(layer)) {
                let mut particle = born(block, layer, dice);
                let at = place(self.clock, dice);
                for (axis, at) in particle.place.iter_mut().zip(at) {
                    *axis += at;
                }
                self.particles.push(particle);
            }
            self.last = self.clock;
        }
        while self.last + interval <= self.clock {
            self.last += interval;
            if self.particles.len() >= count {
                continue;
            }
            let layer = pick(blocks, dice);
            let (Some(block), Some(rates)) = (blocks.get(layer), layers.get(layer)) else {
                continue;
            };
            let mut particle = born(block, layer, dice);
            let at = place(self.last, dice);
            let shift: [f32; 3] =
                std::array::from_fn(|k| at[k] + first.offset.value[k] - block.offset.value[k]);
            for (axis, shift) in particle.place.iter_mut().zip(shift) {
                *axis += shift;
            }
            age(&mut particle, self.clock - self.last, rates, None, None);
            if particle.alive() {
                self.particles.push(particle);
            }
        }
    }
}

/// A particle of the block `block` of the layer `layer`, at its offset from the system's place,
/// each value rolled about its spread (`0x764760`).
fn born(block: &Block, layer: usize, dice: &mut impl Dice) -> Particle {
    Particle {
        place: spread_3(block.offset, dice),
        velocity: spread_3(block.velocity, dice),
        buoyancy: spread_f32(block.buoyancy, dice),
        size: spread_f32(block.size, dice),
        life: 255.0,
        angle: spread_f32(block.angle, dice),
        spin: spread_f32(block.spin, dice),
        layer: u8::try_from(layer).unwrap_or(0),
        frame: match block.frames {
            FRAME_OF_LAYER => u8::try_from(layer).unwrap_or(0),
            frames if frames > 1 => u8::try_from(dice.below(u32::from(frames))).unwrap_or(0),
            _ => 0,
        },
        colour: if block.colour.spread == [0.0; 3] {
            [1.0; 3]
        } else {
            rolled_colour(block.colour.value, block.colour.spread, dice)
        },
    }
}

/// What a particle does at its system's ground (`0x7645C0`'s mode): it bounces without loss (the
/// mode 0) or it dies (the mode 2).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ground {
    Bounces(f32),
    Stops(f32),
}

/// A particle aged by `dt` seconds under the layer `layer`, at `ground` where given, drawn by the
/// layer's pull toward the system's place `centre` where given: its velocity less `dt` times the
/// pull along the unit way from the place to it.
fn age(
    particle: &mut Particle,
    dt: f32,
    layer: &Layer,
    ground: Option<Ground>,
    centre: Option<[f32; 3]>,
) {
    for k in 0..3 {
        particle.place[k] += dt * particle.velocity[k];
    }
    let fall = dt * particle.buoyancy;
    particle.velocity[2] -= fall;
    for k in 0..3 {
        particle.velocity[k] += fall * layer.wind[k];
    }
    particle.angle += dt * particle.spin;
    if let Some(centre) = centre.filter(|_| layer.pull != 0.0) {
        let away: [f32; 3] = std::array::from_fn(|k| particle.place[k] - centre[k]);
        let length = away.iter().map(|v| v * v).sum::<f32>().sqrt();
        if length >= 1e-7 {
            let pull = dt * layer.pull / length;
            for (velocity, away) in particle.velocity.iter_mut().zip(away) {
                *velocity -= pull * away;
            }
        }
    }
    match ground {
        Some(Ground::Bounces(ground)) if particle.place[2] <= ground => {
            particle.velocity[2] = -particle.velocity[2];
        }
        Some(Ground::Stops(ground)) if particle.place[2] <= ground => particle.life = 0.0,
        _ => {}
    }
    particle.buoyancy += dt * layer.buoyancy;
    particle.life += dt * layer.life;
    particle.size += dt * layer.size;
    particle.angle += dt * layer.angle;
}

/// The layer that a particle of the blocks `blocks` takes (`0x7687F0`): the first for one, the
/// first four times in five for two, and for three or more each by its share of their rates, the
/// inverses of their intervals, by one roll.
fn pick(blocks: &[Block], dice: &mut impl Dice) -> usize {
    match blocks {
        [] | [_] => 0,
        [_, _] => usize::from(dice.below(5) == 0),
        _ => {
            let rate = |block: &Block| {
                if block.interval > 0.0 {
                    1.0 / block.interval
                } else {
                    0.0
                }
            };
            let whole: f32 = blocks.iter().map(rate).sum();
            let roll = f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
            let mut reached = 0.0;
            for (index, block) in blocks.iter().enumerate() {
                reached += rate(block);
                if roll < reached / whole {
                    return index;
                }
            }
            blocks.len() - 1
        }
    }
}

/// How a layer of particles is drawn (docs/re/effects.md, "The billboards"): added to the frame
/// by its alpha (`SRCALPHA`, `ONE`), added whole (`ONE`, `ONE`), or laid over it by its alpha
/// (`SRCALPHA`, `INVSRCALPHA`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Blend {
    Add,
    Whole,
    Over,
}

/// A fire of `cParticleSystem_smoke`: its texture's name, its layers, blocks, ramps and blends,
/// its count of particles and the radius of its light.
#[derive(Clone, Debug, PartialEq)]
pub struct Fire {
    pub texture: &'static str,
    pub layers: Vec<Layer>,
    pub blocks: Vec<Block>,
    pub ramps: Vec<Ramp>,
    pub blends: Vec<Blend>,
    /// The texture's frames along each side: 1 whole, 2 a grid of 2 × 2.
    pub grid: u8,
    pub count: usize,
    pub light: f32,
    /// Whether the light at it tints its colours (the flags' bit `0x40`): the chimneys' smokes and
    /// the geyser's jet darken by night, the fires and the lavas' smokes keep their colours.
    pub tinted: bool,
}

/// The smoke class's particles (`0x76E200`).
pub const SMOKE_PARTICLES: usize = 200;

/// The flame's ramp A: from (254, 243, 131) at an alpha of 90 to (254, 80, 40) opaque over 22
/// entries, to (232, 67, 20) at 229 over 29, to black at 139 over 85, to transparent black over 120.
fn flame_ramp() -> Ramp {
    let c = |r: f32, g: f32, b: f32, a: f32| [r / 255.0, g / 255.0, b / 255.0, a / 255.0];
    Ramp::new(
        c(254.0, 243.0, 131.0, 90.0),
        &[
            (c(254.0, 80.0, 40.0, 255.0), 22),
            (c(232.0, 67.0, 20.0, 229.0), 29),
            (c(0.0, 0.0, 0.0, 139.0), 85),
            (c(0.0, 0.0, 0.0, 0.0), 120),
        ],
    )
}

/// The fire smoke's ramp B, its alpha `alpha`: from a grey of 60 at an alpha of 0 to a grey of 33
/// at `alpha` over 110 entries, to transparent black over 146.
fn fire_smoke_ramp(alpha: f32) -> Ramp {
    let grey = |g: f32, a: f32| [g / 255.0, g / 255.0, g / 255.0, a];
    Ramp::new(
        grey(60.0, 0.0),
        &[(grey(33.0, alpha), 110), (grey(0.0, 0.0), 146)],
    )
}

/// The fire's smoke's ramp C: from a grey of 159 at an alpha of 0 to a grey of 133 at 80 over
/// 110 entries, to a grey of 100 at 0 over 146.
fn smoke_ramp() -> Ramp {
    let grey = |g: f32, a: f32| [g / 255.0, g / 255.0, g / 255.0, a / 255.0];
    Ramp::new(
        grey(159.0, 0.0),
        &[(grey(133.0, 80.0), 110), (grey(100.0, 0.0), 146)],
    )
}

/// The fire of the smoke class's variant `variant` (the FX event's `+0x38`): 4, 5 and 6 the fire
/// smokes `FX_FI_SMOKE_S`, `_M` and `_L`, 10, 11 and 12 the fires `FX_FIRE_L` of the radii 40,
/// 70 and 100 (docs/re/effects.md, the table of the variants); the others `smoke`'s (the smokes
/// 1 to 3, 8 and 9, the geyser 7 and the magic fire 13), none for a variant outside 1 to 13.
pub fn fire(variant: u8) -> Option<Fire> {
    // The flame's and the smoke's life and growth a second, the flame's and the smoke's sizes, the
    // places' spread along x and y, the velocities' spreads, the smoke's ramp and the light.
    let (lives, sizes, flame_size, smoke_size, place, velocities, smoke, light) = match variant {
        4 => (
            [-200.0, -180.0],
            [15.0, 10.0],
            spread(0.5, 0.2),
            spread(1.0, 0.5),
            [4.0, 0.0],
            [0.2, 0.3],
            fire_smoke_ramp(0.5),
            280.0,
        ),
        5 => (
            [-150.0, -130.0],
            [17.5, 10.0],
            spread(0.75, 0.35),
            spread(2.0, 0.75),
            [9.0, 0.0],
            [0.35, 0.4],
            fire_smoke_ramp(0.77),
            370.0,
        ),
        6 => (
            [-100.0, -80.0],
            [20.0, 10.0],
            spread(1.0, 0.5),
            spread(3.0, 1.0),
            [9.0, 0.0],
            [0.5, 0.5],
            fire_smoke_ramp(1.0),
            530.0,
        ),
        10 => (
            [-200.0, -200.0],
            [8.0, 10.0],
            spread(0.5, 0.2),
            spread(1.0, 0.5),
            [3.5, 1.0],
            [0.2, 0.3],
            smoke_ramp(),
            280.0,
        ),
        11 => (
            [-160.0, -150.0],
            [10.0, 10.0],
            spread(0.75, 0.35),
            spread(2.0, 0.75),
            [7.0, 0.0],
            [0.35, 0.4],
            smoke_ramp(),
            370.0,
        ),
        12 => (
            [-100.0, -100.0],
            [12.0, 12.0],
            spread(1.0, 0.5),
            spread(3.0, 1.0),
            [9.0, 0.0],
            [0.5, 0.5],
            smoke_ramp(),
            530.0,
        ),
        _ => return smoke(variant),
    };
    let layer = |k: usize| Layer {
        life: lives[k],
        size: sizes[k],
        ..Layer::default()
    };
    let block = |buoyancy: Spread<f32>, size: Spread<f32>, velocity: f32| Block {
        buoyancy,
        size,
        velocity: spread([0.0; 3], [velocity; 3]),
        offset: spread([0.0; 3], [place[0], place[1], 0.0]),
        interval: 0.02,
        ..Block::default()
    };
    Some(Fire {
        texture: "particle_fire03",
        layers: vec![layer(0), layer(1)],
        blocks: vec![
            block(spread(-35.0, 34.0), flame_size, velocities[0]),
            block(spread(-35.0, 5.0), smoke_size, velocities[1]),
        ],
        ramps: vec![flame_ramp(), smoke],
        blends: vec![Blend::Add, Blend::Over],
        grid: 1,
        count: SMOKE_PARTICLES,
        light,
        tinted: false,
    })
}

/// How long the steps' small fire emits, in seconds (`0x890918`; [`small_fire`]), after which it
/// lives on until its last particle dies.
pub const SMALL_FIRE_EMITS: f32 = 8.0;
/// The steps' small fire's burnt ground: its quad's half side in the models' units, its texture's
/// frames along each side, and the texture (`FX_GROUNDSTEP`, `0x79F7D0`).
pub const GROUND_HALF: f32 = 50.0;
pub const GROUND_GRID: u8 = 4;
pub const GROUND_TEXTURE: &str = "fx_groundstep";

/// The small fire of `cParticleSystem_smallfire` (`0x79F600`, the type 878, `FX_SMALLFIRE`) of the
/// variant 2, which six pieces of set 23 leave at each of the hero's steps (#1808; docs/re/
/// effects.md): the smoke class's `FX_FI_SMOKE_L` in its flame, its places spread ± 15 along
/// both axes of the ground, a shorter smoke that spins ± 2, and a light of 150 (`0x79F970`); it
/// emits for [`SMALL_FIRE_EMITS`] seconds.
pub fn small_fire() -> Fire {
    let block = |buoyancy: Spread<f32>, size: Spread<f32>, spin: f32| Block {
        buoyancy,
        size,
        angle: spread(std::f32::consts::PI, std::f32::consts::PI),
        spin: spread(0.0, spin),
        velocity: spread([0.0; 3], [0.5; 3]),
        offset: spread([0.0; 3], [15.0, 15.0, 0.0]),
        interval: 0.02,
        ..Block::default()
    };
    let layer = |life: f32, size: f32| Layer {
        life,
        size,
        ..Layer::default()
    };
    Fire {
        texture: "particle_fire03",
        layers: vec![layer(-100.0, 20.0), layer(-180.0, 10.0)],
        blocks: vec![
            block(spread(-35.0, 34.0), spread(1.0, 0.5), 0.0),
            block(spread(-35.0, 5.0), spread(3.0, 1.0), 2.0),
        ],
        ramps: vec![flame_ramp(), fire_smoke_ramp(0.996_093_75)],
        blends: vec![Blend::Add, Blend::Over],
        grid: 1,
        count: SMOKE_PARTICLES,
        light: 150.0,
        tinted: false,
    }
}

/// The small fire of the variant 1 that the Daemon's breath leaves at each bounce (878 by the FX
/// event `0x65` of the variant 1, `0x5AA5A9`; `0x79F970`; docs/re/effects.md, "The steps' small
/// fire"): as [`small_fire`]'s variant 2 but narrower and shorter, its flame's layer of the life
/// −200 a second and the size +15, its block's size 0.5 ± 0.2, velocity ± 0.2 and places ± 4
/// along the screen's horizontal alone; its smoke of the size 1 ± 0.5, the velocity ± 0.3, the
/// places ± 4 and the spin 0.5, its ramp ending at the alpha 0.496; its light 100.
pub fn breath_small_fire() -> Fire {
    let narrow = |speed: f32| Block {
        velocity: spread([0.0; 3], [speed; 3]),
        offset: spread([0.0; 3], [4.0, 0.0, 0.0]),
        ..Block::default()
    };
    let variant_2 = small_fire();
    let [flame, smoke] = [&variant_2.blocks[0], &variant_2.blocks[1]];
    Fire {
        layers: vec![
            Layer {
                life: -200.0,
                size: 15.0,
                ..Layer::default()
            },
            variant_2.layers[1],
        ],
        blocks: vec![
            Block {
                size: spread(0.5, 0.2),
                ..Block {
                    buoyancy: flame.buoyancy,
                    angle: flame.angle,
                    interval: flame.interval,
                    ..narrow(0.2)
                }
            },
            Block {
                size: spread(1.0, 0.5),
                spin: spread(0.0, 0.5),
                ..Block {
                    buoyancy: smoke.buoyancy,
                    angle: smoke.angle,
                    interval: smoke.interval,
                    ..narrow(0.3)
                }
            },
        ],
        ramps: vec![flame_ramp(), fire_smoke_ramp(0.496_093_75)],
        light: 100.0,
        ..variant_2
    }
}

/// Whether the Daemon's breath bounces between its times `before` and `now` (`0x5A6F46` to
/// `0x5A6FA2`): where `cos 3t`, the hop's rate of 3 radians a second (`+0xB0`), changes its sign,
/// at `t = π/6 + kπ/3`, one every 1.05 s.
pub fn breath_bounced(before: f32, now: f32) -> bool {
    ((3.0 * before).cos() >= 0.0) != ((3.0 * now).cos() >= 0.0)
}

/// The sparks that leap where the Daemon's breath bounces (1009, `cParticleSystem_sparks`, its
/// start `0x7AF2E0` of the variant 0; docs/re/effects.md, "The bounce's sparks (1009)"): a burst
/// of 80 of `PARTICLE_SPARK06` within (7, 7, 0) of the place, shot up at (0, 0, 140) ± (30, 30,
/// 60) and falling at a buoyancy of 110 ± 40, of a half side of 7 ± 2 shrinking by 2 a second,
/// living 1.275 s, from a white of 254 to (254, 129, 74) and to black, added whole, turned at
/// random, its light 200.
pub fn bounce_sparks(dice: &mut impl Dice) -> Burst {
    let pi = std::f32::consts::PI;
    let block = Block {
        buoyancy: spread(110.0, 40.0),
        size: spread(7.0, 2.0),
        angle: spread(pi, pi),
        velocity: spread([0.0, 0.0, 140.0], [30.0, 30.0, 60.0]),
        offset: spread([0.0; 3], [7.0, 7.0, 0.0]),
        ..Block::default()
    };
    let particles = (0..BOUNCE_SPARKS).map(|_| born(&block, 0, dice)).collect();
    let white = 254.0 / 255.0;
    Burst {
        texture: "PARTICLE_SPARK06",
        grid: 1,
        blend: Blend::Whole,
        layer: Layer {
            life: -200.0,
            size: -2.0,
            ..Layer::default()
        },
        ramp: Ramp::new(
            [white, white, white, 0.0],
            &[
                ([white, 129.0 / 255.0, 74.0 / 255.0, 0.0], 100),
                ([0.0; 4], 156),
            ],
        ),
        particles,
        ground: None,
        light: 200.0,
        tinted: false,
        stream: None,
    }
}

/// The bounce's sparks' particles (`0x7AEFC0`), all of its burst.
const BOUNCE_SPARKS: usize = 80;

/// The frame of the steps' small fire's burnt ground at its clock `t` (`0x79F7D0`), of the
/// [`GROUND_GRID`]'s 16: the frames 4 to 0 over the first 0.3 s, as it spreads in, then the frame
/// 0 to 8 s, then the frames 0 to 15 over the ninth second, as it shrinks away; none after.
pub fn ground_frame(t: f32) -> Option<u8> {
    let frame = |x: f32| u8::try_from(crate::fight::whole_part(x * 16.0) % 16).unwrap_or(0);
    if t <= 0.3 {
        Some(frame(0.3 - t))
    } else if t <= SMALL_FIRE_EMITS {
        Some(0)
    } else if t <= SMALL_FIRE_EMITS + 1.0 {
        Some(frame(t - 3.0))
    } else {
        None
    }
}

/// The smokes of the smoke class's variants 1 to 3, the chimneys' `FX_HS_SMOKE_S`, `_M` and `_L`,
/// a grey of 224 at the alpha of the life (the flags `0x146`), and 8 and 9, the lavas'
/// `FX_LV_SMOKE_M` and `_L`, ramp B starting opaque (`0x10C`): one layer of `PARTICLE_SMOKE03`'s
/// 2 × 2 frames, a frame at random, turned and spinning, laid over by its alpha, no light. The
/// variant 7 is [`geyser`]'s and 13 [`magic_fire`]'s; none for another.
fn smoke(variant: u8) -> Option<Fire> {
    let grey = 224.0 / 255.0;
    let fading = || Ramp::new([grey, grey, grey, 1.0], &[([grey, grey, grey, 0.0], 256)]);
    let lava = |alpha: f32| {
        let grey = |g: f32, a: f32| [g / 255.0, g / 255.0, g / 255.0, a];
        Ramp::new(
            grey(60.0, 1.0),
            &[(grey(33.0, alpha), 110), (grey(0.0, 0.0), 146)],
        )
    };
    // The life and the growth a second, the buoyancy, the size, the place's spread, the velocity
    // and its spread, the spin's spread, the interval and the ramp.
    let (life, growth, buoyancy, size, place, velocity, spin, interval, ramp) = match variant {
        1 => (
            -300.0,
            10.0,
            spread(-50.0, 0.0),
            spread(6.0, 2.0),
            [2.0; 3],
            spread([0.0, 0.0, 1.0], [0.3; 3]),
            3.0,
            0.04,
            fading(),
        ),
        2 => (
            -120.0,
            10.0,
            spread(1.5, 0.0),
            spread(5.0, 2.0),
            [2.0; 3],
            spread([0.0, 0.0, 23.0], [2.0; 3]),
            3.0,
            0.1,
            fading(),
        ),
        3 => (
            -75.0,
            8.0,
            spread(2.0, 0.0),
            spread(5.0, 2.0),
            [2.0; 3],
            spread([0.0, 0.0, 30.0], [2.0; 3]),
            3.0,
            0.1,
            fading(),
        ),
        8 => (
            -200.0,
            12.0,
            spread(-35.0, 5.0),
            spread(1.0, 0.75),
            [5.0, 0.0, 0.0],
            spread([0.0; 3], [0.4; 3]),
            1.0,
            0.03,
            lava(0.77),
        ),
        9 => (
            -150.0,
            14.0,
            spread(-35.0, 5.0),
            spread(1.5, 1.0),
            [20.0, 0.0, 0.0],
            spread([0.0; 3], [0.5; 3]),
            2.0,
            0.03,
            lava(1.0),
        ),
        7 => return Some(geyser()),
        13 => return Some(magic_fire()),
        _ => return None,
    };
    Some(Fire {
        texture: "particle_smoke03",
        layers: vec![Layer {
            life,
            size: growth,
            ..Layer::default()
        }],
        blocks: vec![Block {
            buoyancy,
            size,
            spin: spread(0.0, spin),
            velocity,
            offset: spread([0.0; 3], place),
            interval,
            frames: 4,
            ..Block::default()
        }],
        ramps: vec![ramp],
        blends: vec![Blend::Over],
        grid: 2,
        count: SMOKE_PARTICLES,
        light: 0.0,
        // The chimneys' flags `0x146`, the lavas' `0x10C`.
        tinted: variant <= 3,
    })
}

/// The magic fire of the variant 13 (`FX_FIRE_MAGIC`, 904; `0x76E980`, `0x76E2D0`): three layers
/// of `PARTICLE_MULTI02`'s 2 × 2 frames, each particle the frame of its layer, turned at random
/// and added whole (the flags `0x11D`), a light of 230; the system emits every 0.0265 s, each
/// particle of a block by its share of the three blocks' rates (`0x7687F0`):
/// - a flame rising at 35 ± 5, of 5, spinning ± 1.5, drifting ± 4 across, every 0.0265 s, living
///   1.4 s and growing by 11 a second, from white to pink, magenta and teal;
/// - a spark rising at 70, of 5, drifting ± 4 across, every 0.06545 s, living 1 s and growing by
///   1, from orange to blue;
/// - a glow of 8 ± 0.5, drifting ± 2, every 0.02222 s, living a third of a second, from pink to
///   purple.
///
/// The sparks' and the glows' blocks lie 20 up, which the steady emission does not read: all are
/// born at the system's place, the glows on the brazier's bowl ([`System::emit`]). The ramps'
/// values are out of 256.
fn magic_fire() -> Fire {
    let c = |r: f32, g: f32, b: f32, a: f32| [r / 256.0, g / 256.0, b / 256.0, a / 256.0];
    let clear = [0.0; 4];
    let layer = |life: f32, size: f32| Layer {
        life,
        size,
        ..Layer::default()
    };
    let block = |buoyancy: Spread<f32>, size: Spread<f32>, drift: [f32; 3], up: f32| Block {
        buoyancy,
        size,
        angle: spread(std::f32::consts::PI, std::f32::consts::PI),
        velocity: spread([0.0; 3], drift),
        offset: spread([0.0, 0.0, up], [0.0; 3]),
        frames: FRAME_OF_LAYER,
        ..Block::default()
    };
    let interval = |block: Block, interval: f32| Block { interval, ..block };
    Fire {
        texture: "particle_multi02",
        layers: vec![layer(-180.0, 11.0), layer(-256.0, 1.0), layer(-768.0, 0.0)],
        blocks: vec![
            Block {
                spin: spread(0.0, 1.5),
                ..interval(
                    block(spread(-35.0, 5.0), spread(5.0, 0.0), [4.0, 4.0, 0.0], 0.0),
                    0.0265,
                )
            },
            interval(
                block(spread(-70.0, 0.0), spread(5.0, 0.0), [4.0, 4.0, 0.0], 20.0),
                0.06545,
            ),
            interval(
                block(spread(0.0, 0.0), spread(8.0, 0.5), [2.0; 3], 20.0),
                0.02222,
            ),
        ],
        ramps: vec![
            Ramp::new(
                c(255.0, 255.0, 255.0, 0.0),
                &[
                    (c(255.0, 205.0, 248.0, 248.0), 20),
                    (c(254.0, 12.0, 223.0, 254.0), 82),
                    (c(39.0, 137.0, 162.0, 158.0), 65),
                    (clear, 45),
                    (clear, 44),
                ],
            ),
            Ramp::new(
                c(255.0, 184.0, 97.0, 255.0),
                &[(c(90.0, 52.0, 253.0, 255.0), 166), (clear, 44), (clear, 46)],
            ),
            Ramp::new(
                c(247.0, 167.0, 245.0, 247.0),
                &[
                    (c(172.0, 9.0, 142.0, 173.0), 110),
                    (clear, 105),
                    (clear, 41),
                ],
            ),
        ],
        blends: vec![Blend::Whole; 3],
        grid: 2,
        count: SMOKE_PARTICLES,
        light: 230.0,
        tinted: false,
    }
}

/// The geyser's jet at rest (the variant 7, `FX_GEYSIR`, the flags `0x46`): one layer of
/// `PARTICLE_WATER01` whole, a blue-white of (208, 212, 228) at the alpha of the life, laid over
/// by its alpha; its drops falling by 100 a second's buoyancy, of 5 ± 1, ± 1 about the system,
/// rising at 40 ± 5 every 0.1 s and living 0.73 s (`0x76E980`, `0x76E2D0`).
fn geyser() -> Fire {
    let [r, g, b] = [208.0 / 255.0, 212.0 / 255.0, 228.0 / 255.0];
    Fire {
        texture: "particle_water01",
        layers: vec![Layer {
            life: -350.0,
            size: 15.0,
            ..Layer::default()
        }],
        blocks: vec![Block {
            buoyancy: spread(100.0, 0.0),
            size: spread(5.0, 1.0),
            velocity: spread([0.0, 0.0, 40.0], [0.0, 0.0, 5.0]),
            offset: spread([0.0; 3], [1.0; 3]),
            interval: 0.1,
            ..Block::default()
        }],
        ramps: vec![Ramp::new([r, g, b, 1.0], &[([r, g, b, 0.0], 256)])],
        blends: vec![Blend::Over],
        grid: 1,
        count: SMOKE_PARTICLES,
        light: 0.0,
        tinted: true,
    }
}

/// A geyser's clock (`+0x2E38`): its jet bursts for a second as the clock runs from 1 to 0, then
/// rests 30 to 100 s (`0x76E2D0`'s case of the variant 7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geyser {
    pub clock: f32,
}

/// What a geyser's frame asks: its jet at rest, its jet bursting, and whether its burst's sound
/// is to start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jet {
    Rests,
    Bursts { sounds: bool },
}

/// A share of 0 to 1 by `dice`, as the client's `rand()` / 32767.
fn share(dice: &mut impl Dice) -> f32 {
    f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0
}

impl Geyser {
    /// Whether its jet bursts, the second before its clock runs out, while it strikes about it
    /// (the flag `0x400`, `0x76E4AD`; #2518).
    pub fn bursting(&self) -> bool {
        (0.0..1.0).contains(&self.clock)
    }

    /// A geyser as it starts, its first burst 3 to 20 s on (**estimate** for the roll's form).
    pub fn new(dice: &mut impl Dice) -> Self {
        Self {
            clock: 3.0 + 17.0 * share(dice),
        }
    }

    /// One frame of `dt` seconds of the geyser of the jet `fire`, `latch` the sound's latch that
    /// every geyser shares (`0x17EEBC8`): the clock run below 0 rests it again 30 to 100 s on and
    /// opens the latch; below 1 its jet bursts upward at 200 and lives longer, its drops every
    /// 0.035 s, its sound starting where the latch is open, which it then closes; else its jet
    /// rests as [`geyser`] makes it.
    pub fn update(
        &mut self,
        dt: f32,
        fire: &mut Fire,
        latch: &mut bool,
        dice: &mut impl Dice,
    ) -> Jet {
        self.clock -= dt;
        let (Some(layer), Some(block)) = (fire.layers.first_mut(), fire.blocks.first_mut()) else {
            return Jet::Rests;
        };
        if self.clock < 0.0 {
            *latch = false;
            self.clock = 30.0 + 70.0 * share(dice);
            return Jet::Rests;
        }
        block.velocity.value = [0.0, 0.0, 40.0];
        if self.clock < 1.0 {
            block.velocity.value[2] = 200.0;
            layer.life = -75.0;
            block.interval = 0.035;
            let sounds = !*latch;
            *latch = true;
            Jet::Bursts { sounds }
        } else {
            layer.life = -350.0;
            block.interval = 0.1;
            Jet::Rests
        }
    }
}

/// The smoke class's variant of the FX type `kind` that the scripts' `CreateObj` gives it
/// (`0x48907C`): 771, 810 and 811 the chimneys' smokes, 812, 813 and 876 the fire smokes, 879 the
/// geyser, 882 and 881 the lavas' smokes, 886, 885 and 884 the fires, 904 the magic fire
/// (`0x489C3F`).
pub fn fire_variant(kind: u32) -> Option<u8> {
    match kind {
        904 => Some(13),
        879 => Some(7),
        771 => Some(1),
        810 => Some(2),
        811 => Some(3),
        882 => Some(8),
        881 => Some(9),
        812 => Some(4),
        813 => Some(5),
        876 => Some(6),
        886 => Some(10),
        885 => Some(11),
        884 => Some(12),
        _ => None,
    }
}

/// A system that makes its particles once, as it starts, and lives while they do: the classes
/// whose update only ages them (as `cParticleSystem_puzzleSolved_v`'s, `0x76CF20`): its texture,
/// its grid, how it is drawn, its one layer's rates, its ramp, and its particles.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Burst {
    #[serde(with = "statics")]
    pub texture: statics::Name,
    pub grid: u8,
    pub blend: Blend,
    pub layer: Layer,
    pub ramp: Ramp,
    pub particles: Vec<Particle>,
    /// The height in its frame at which its particles bounce, where they do ([`System::update_over`]).
    pub ground: Option<f32>,
    /// The radius of its light while it lives, 0 for none.
    pub light: f32,
    /// Whether the light at it tints it (the draw's flag `0x40`), so that it darkens by night.
    pub tinted: bool,
    /// Particles it emits on from its start, where it does ([`Stream`]).
    pub stream: Option<Stream>,
}

/// A burst's emission from its start (`0x764760` of an interval above 0): its block, for how long
/// it emits, and how many of its particles may live at once.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stream {
    pub block: Block,
    pub until: f32,
    pub count: usize,
}

/// The `&'static` names of the particle systems' classes as a save keeps them (`#[serde(with)]`,
/// #3773): a name written as its text and read back as the one `&'static` copy of that text,
/// made once for each text that a load meets.
pub mod statics {
    use std::collections::HashSet;
    use std::sync::{LazyLock, Mutex, PoisonError};

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// A `&'static` name, which serde reads through [`deserialize`] rather than borrowing it of
    /// the save's bytes.
    pub type Name = &'static str;

    /// The names read back so far.
    static NAMES: LazyLock<Mutex<HashSet<&'static str>>> =
        LazyLock::new(|| Mutex::new(HashSet::new()));

    /// The one `&'static` copy of `name`.
    pub fn intern(name: &str) -> &'static str {
        let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(&kept) = names.get(name) {
            return kept;
        }
        let kept: &'static str = Box::leak(name.to_owned().into_boxed_str());
        names.insert(kept);
        kept
    }

    pub fn serialize<S: Serializer>(name: &&'static str, to: S) -> Result<S::Ok, S::Error> {
        name.serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<&'static str, D::Error> {
        let name = String::deserialize(from)?;
        Ok(intern(&name))
    }
}

/// The colour of a creature's burst by its gib set (`0x427160`, `items.pak +0x6F`): 0 red, 1
/// green, 2 black, 3 the bones' brown, 4 a translucent pale blue; another set black.
pub fn burst_colour(set: u8) -> u32 {
    match set {
        0 => 0xFFAA_0000,
        1 => 0xFF00_AA00,
        2 => 0xFF11_1111,
        3 => 0xFF73_5623,
        4 => 0x80AB_BECD,
        _ => 0xFF00_0000,
    }
}

/// The cloud of a creature's burst (809, `FX_CLOUD`, `cParticleSystem_cloud`, its start
/// `0x784220` and update `0x783F70`; #1264), in the colour `colour` (the FX event's `+0x38`, the
/// set's): for 1 s, a particle every 0.02 s (the `DETAILLEVEL` 2's; 1.5 and 2.2 times that below),
/// up to 100, within (10, 10, 25) of 50 over the place, of a velocity of ± 2 along each axis, a
/// buoyancy of 40 (they sink), a size of 10 ± 4 that grows by 20 a second and an angle of π ± π,
/// living 1.275 s (−200); `PARTICLE_CLOUD01` laid over the frame by its alpha and turned, of the
/// colour at the alpha of its life, tinted by the light at it (the flags `0x46`).
pub fn burst_cloud(colour: u32) -> Burst {
    let [_, r, g, b] = colour.to_be_bytes().map(|c| f32::from(c) / 255.0);
    Burst {
        texture: "PARTICLE_CLOUD01",
        grid: 1,
        blend: Blend::Over,
        layer: Layer {
            life: -200.0,
            size: 20.0,
            ..Layer::default()
        },
        ramp: Ramp::new([r, g, b, 1.0], &[([r, g, b, 0.0], 256)]),
        particles: Vec::new(),
        ground: None,
        light: 0.0,
        tinted: true,
        stream: Some(Stream {
            block: Block {
                buoyancy: spread(40.0, 0.0),
                size: spread(10.0, 4.0),
                angle: spread(std::f32::consts::PI, std::f32::consts::PI),
                velocity: spread([0.0; 3], [2.0, 2.0, 2.0]),
                offset: spread([0.0, 0.0, 50.0], [10.0, 10.0, 25.0]),
                interval: 0.02,
                ..Block::default()
            },
            until: 1.0,
            count: 100,
        }),
    }
}

/// The hop of an FX object that the event 9 throws (`0x5A3840`'s case 9, its flight in
/// `0x5A6680` by the system's flag `0x800`; #1935): along its horizontal `direction` on the
/// world's ground at `speed·s` world units a second, `s = (T − t)/T` falling from 1 to 0 over its
/// time `T`, at `s·H·|cos ωt|` over the ground, `H` its height and `ω` its rate; each `cos ωt`
/// crossing 0 a bounce; past `T` it lies.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hop {
    direction: [f32; 2],
    lasts: f32,
    height: f32,
    rate: f32,
    speed: f32,
    clock: f32,
}

/// What a hop does in a frame ([`Hop::update`]): how far it moves along the world's ground, how
/// high it is over the ground, whether it bounced and whether it lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HopStep {
    pub moved: [f32; 2],
    pub lift: f32,
    pub bounced: bool,
    pub lies: bool,
}

impl Hop {
    /// A hop at the angle `angle` (radians) on the ground, of the time `lasts`, the height
    /// `height`, the rate `rate` and the speed `speed`.
    pub fn new(angle: f32, (lasts, height, rate, speed): (f32, f32, f32, f32)) -> Self {
        Self {
            direction: [angle.cos(), angle.sin()],
            lasts,
            height,
            rate,
            speed,
            clock: 0.0,
        }
    }

    /// The share `s` of its speed and height at its clock, 0 once it lies.
    fn share(&self) -> f32 {
        ((self.lasts - self.clock) / self.lasts).max(0.0)
    }

    /// A frame of `dt` seconds: it moves at the speed of its share before the frame, then its
    /// clock runs and its height follows (`0x5A6680`).
    pub fn update(&mut self, dt: f32) -> HopStep {
        if self.clock >= self.lasts {
            return HopStep {
                moved: [0.0; 2],
                lift: 0.0,
                bounced: false,
                lies: true,
            };
        }
        let step = self.speed * dt * self.share();
        let moved = self.direction.map(|d| d * step);
        let before = (self.clock * self.rate).cos();
        self.clock += dt;
        let after = (self.clock * self.rate).cos();
        let bounced = (before <= 0.0 && after > 0.0) || (before >= 0.0 && after < 0.0);
        HopStep {
            moved,
            lift: self.share() * self.height * after.abs(),
            bounced,
            lies: false,
        }
    }

    /// Turns it about, as it meets a cell that it may not walk on (`0x5A703E`).
    pub fn turn_about(&mut self) {
        self.direction = self.direction.map(|d| -d);
    }
}

/// A body part of a creature's burst under the violence (800, `cParticleSystem_bodyparts`,
/// its start `0x783B50`, its run `0x783900`, its draw `0x7839C0`; #1935): thrown by the event 9
/// ([`Hop`], the speed 300), it turns about two axes at 2 to 4 radians a second each while it
/// flies, trailing [`PARTICLE_CLOUD`] puffs in its burst's colour; it lies 30 to 60 s from its
/// start, then goes.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BodyPart {
    pub hop: Hop,
    turns: [f32; 2],
    rates: [f32; 2],
    ends: f32,
    clock: f32,
    lies: bool,
    /// Its trail's puffs, in the models' frame of the world.
    pub trail: System,
}

/// The trail's texture, the body parts' speed (`+0x98`) and the scale of their models
/// (`0x7839C0`'s `0x6539D0` of 2).
pub const PARTICLE_CLOUD: &str = "PARTICLE_CLOUD01";
const PART_SPEED: f32 = 300.0;
pub const PART_SCALE: f32 = 2.0;
/// The trail's puffs at most (**estimate**: the system's room).
const TRAIL_ROOM: usize = 300;

impl BodyPart {
    /// A part thrown from a point `rise` over its ground (the event's `+0x28`, **hypothesis**: 0
    /// for a creature on its ground), its rolls by `dice` (`0x5A3840`'s case 9, `0x783B50`).
    pub fn new(rise: f32, dice: &mut impl Dice) -> Self {
        let mut share = || f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
        let angle = share() * std::f32::consts::TAU;
        let lasts = share() - 0.8 + 1.0;
        let height = share() * 50.0 - 30.0 + rise + 50.0;
        let rate = share() * 6.0 + 6.0;
        let ends = (share() + 1.0) * 30.0;
        let rates = [(share() + 1.0) * 2.0, (share() + 1.0) * 2.0];
        Self {
            hop: Hop::new(angle, (lasts, height, rate, PART_SPEED)),
            turns: [0.0; 2],
            rates,
            ends,
            clock: 0.0,
            lies: false,
            trail: System::new(TRAIL_ROOM),
        }
    }

    /// Its trail's layer: the life falling by 300 a second, the size growing by 15.
    pub fn trail_layer() -> Layer {
        Layer {
            life: -300.0,
            size: 15.0,
            ..Layer::default()
        }
    }

    /// Its trail's block: a buoyancy of 2, the size 3 ± 1, the angle π ± π, the velocity ± 2 and
    /// the place ± 3 along each axis, one every `0.01·f` s by the detail's factor (its system's).
    fn trail_block() -> Block {
        Block {
            buoyancy: spread(2.0, 0.0),
            size: spread(3.0, 1.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0; 3], [2.0; 3]),
            offset: spread([0.0; 3], [3.0; 3]),
            interval: 0.01,
            ..Block::default()
        }
    }

    /// A frame of `dt` seconds (`0x783900`): its clock, its hop's step, and its turns while it
    /// flies.
    pub fn update(&mut self, dt: f32) -> HopStep {
        self.clock += dt;
        let step = self.hop.update(dt);
        if step.lies {
            self.lies = true;
        }
        if !self.lies {
            for (turn, rate) in self.turns.iter_mut().zip(self.rates) {
                *turn += rate * dt;
            }
        }
        step
    }

    /// Its trail a frame of `dt` seconds on, the part having gone from `from` to `to` in the
    /// models' frame: its puffs aged and, while it flies, emitted along that way.
    pub fn trail_on(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = [Self::trail_layer()];
        self.trail.update(dt, &layers);
        if !self.lies {
            let block = Self::trail_block();
            self.trail
                .emit_along(&[block], &layers, TRAIL_ROOM, (from, to), dt, dice);
        }
    }

    /// Its two turns in radians, its model drawn turned about the models' `x` by the first
    /// (`0x653910`) and then about `y` by the second (`0x653850`), at [`PART_SCALE`] times its
    /// size (`0x7839C0`).
    pub fn turns(&self) -> [f32; 2] {
        self.turns
    }

    /// Whether it lies on the ground, its flight over.
    pub fn lies(&self) -> bool {
        self.lies
    }

    /// Whether it goes: past its 30 to 60 s, its trail gone.
    pub fn done(&self) -> bool {
        self.clock > self.ends && self.trail.particles.is_empty()
    }
}

/// The ring of an undead that rises again (781, `TYPE_FX_PUZZLE_SOLVED_V`, its variant 3,
/// `0x76D260` at `0x76D5A3`; #1261): 75 particles on a ring of 17.5 about the system's place,
/// each rising at 70, the even ones falling back by a buoyancy of 100, of a size of 10 that falls
/// by 8 a second, living 1.275 s (−200), from magenta through blue to a pale blue and to black;
/// `PARTICLE_GLOW03` added to the frame (the flags `0x19`, `0x76CF60`).
pub fn rise_ring() -> Burst {
    let particles = (0..75_u8)
        .map(|k| {
            let angle = f32::from(k) * std::f32::consts::TAU / 75.0;
            Particle {
                place: [angle.cos() * 17.5, angle.sin() * 17.5, 0.0],
                velocity: [0.0, 0.0, 70.0],
                buoyancy: if k % 2 == 0 { 100.0 } else { 0.0 },
                size: 10.0,
                life: 255.0,
                angle: 0.0,
                spin: 0.0,
                layer: 0,
                frame: 0,
                colour: [1.0; 3],
            }
        })
        .collect();
    Burst {
        texture: "PARTICLE_GLOW03",
        grid: 1,
        blend: Blend::Whole,
        layer: Layer {
            life: -200.0,
            size: -8.0,
            ..Layer::default()
        },
        ramp: Ramp::new(
            [0.898, 0.0195, 0.996, 1.0],
            &[
                ([0.0117, 0.422, 0.996, 1.0], 126),
                ([0.0664, 0.621, 0.9375, 0.949], 45),
                ([0.0, 0.0, 0.0, 0.0], 85),
            ],
        ),
        particles,
        ground: None,
        light: 0.0,
        tinted: false,
        stream: None,
    }
}

/// The ring of the Vampiress's change (781, `TYPE_FX_PUZZLE_SOLVED_V`, its variant 2,
/// `0x76D260`): 50 particles on a ring of 17.5 about her, 40 over her place, at the angles of a
/// 50th of a turn, the even ones falling at 70 and the odd rising at 70 (their buoyancy −10), of a
/// size of 25 that falls by 30 a second, living half a second (−512), from (1, 0.5, 0.5) to black;
/// `PARTICLE_SPARK06` added to the frame whole (the flags `0x19`, `0x76CF60`), riding with her
/// (the system flags `0x202`).
pub fn change_ring() -> Burst {
    let particles = (0..50_u8)
        .map(|k| {
            let angle = f32::from(k) * std::f32::consts::TAU / 50.0;
            Particle {
                place: [angle.cos() * 17.5, angle.sin() * 17.5, 40.0],
                velocity: [0.0, 0.0, if k % 2 == 0 { -70.0 } else { 70.0 }],
                buoyancy: -10.0,
                size: 25.0,
                life: 255.0,
                angle: 0.0,
                spin: 0.0,
                layer: 0,
                frame: 0,
                colour: [1.0; 3],
            }
        })
        .collect();
    Burst {
        texture: "PARTICLE_SPARK06",
        grid: 1,
        blend: Blend::Whole,
        layer: Layer {
            life: -512.0,
            size: -30.0,
            ..Layer::default()
        },
        ramp: Ramp::new([1.0, 0.5, 0.5, 1.0], &[([0.0, 0.0, 0.0, 1.0], 256)]),
        particles,
        ground: None,
        light: 0.0,
        tinted: false,
        stream: None,
    }
}

/// The bursts of 781 (`TYPE_FX_PUZZLE_SOLVED_V`, `0x76D260`) at a body's vertices as it ends
/// (#1261, #2514), by the event's variant (`+0x38`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyEnd {
    /// 0: blue-white sparks, a ghost's, a crow's, a body's on water (`undead::AtOnce::Sparks`).
    Sparks,
    /// 1: black smoke, the Vampiress's raised dead's.
    Smoke,
    /// 4: a pale bone dust, the undead's of the class 5 that vanish (docs/re/fight.md, "The other
    /// deaths of class 5").
    Dust,
    /// 5: a pale green dust, a body's turned to stone.
    Stone,
}

impl BodyEnd {
    /// How many of the body's vertices it takes at most (`0x44FC30`'s and `0x767FB0`'s count,
    /// [`vertex_picks_at_most`]): 500, 250, 150 and 150.
    pub fn count(self) -> usize {
        match self {
            Self::Sparks => 500,
            Self::Smoke => 250,
            Self::Dust | Self::Stone => 150,
        }
    }

    /// Its block (`+0x24C8`), the rest 0: the sparks a buoyancy of −5 ± 5 and a size of 2; the
    /// smoke a size of 10, an angle of π ± π, a velocity of ± 1 along each axis and a frame of
    /// the 2 × 2 grid; the dusts a buoyancy of −20 ± 8 (the bone's) or −16 ± 8 (the stone's), a
    /// size of 10 or 7, an angle of π ± π turning by 0.5 ± 0.2 a second, a velocity of ± 3
    /// along each axis and a frame of the grid.
    fn block(self) -> Block {
        let (buoyancy, size) = match self {
            Self::Sparks => return Self::sparks_block(),
            Self::Smoke => return Self::smoke_block(),
            Self::Dust => (-20.0, 10.0),
            Self::Stone => (-16.0, 7.0),
        };
        Block {
            buoyancy: spread(buoyancy, 8.0),
            size: spread(size, 0.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            spin: spread(0.5, 0.2),
            velocity: spread([0.0; 3], [3.0; 3]),
            frames: 4,
            ..Block::default()
        }
    }

    fn sparks_block() -> Block {
        Block {
            buoyancy: spread(-5.0, 5.0),
            size: spread(2.0, 0.0),
            ..Block::default()
        }
    }

    fn smoke_block() -> Block {
        Block {
            size: spread(10.0, 0.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0; 3], [1.0; 3]),
            frames: 4,
            ..Block::default()
        }
    }
}

/// The burst of 781's variant `end` at a body's points `points` in the system's frame
/// ([`vertex_picks_at_most`] of [`BodyEnd::count`]), one particle at each, at once
/// (`0x767FB0`):
/// - the sparks (0) live 1.7 s (the life's rate −150) and grow by 1 a second, from (0.8, 0.9, 1)
///   to black, `PARTICLE_SPARK06` added whole (the flags `0x19`, `0x76CF60`);
/// - the smoke (1) lives 1.7 s, its buoyancy falling by 1 a second and its angle turning by 1,
///   black at the alpha of its life (the ramp's first four words, which its start clears, the
///   flags `0x106`: `0x02`), `PARTICLE_SMOKE03` of the 2 × 2 grid turned and laid over the frame
///   by its alpha;
/// - the dusts (4, 5) live 2.55 s (−100), their buoyancy falling by 10 a second (they rise ever
///   faster), their size growing by 8 and their angle turning by 1, a pale bone (0.898, 0.836,
///   0.664) or a pale green (0.625, 0.684, 0.625) from an alpha of 0.5 to none,
///   `PARTICLE_SMOKE03` of the grid laid over the frame by its alpha (the flags `0x10C`).
///
/// The dusts keep in their layer the renderer's `wind` of the minute they start in (`+0x24B8`,
/// copied once at the start; [`renderer_wind`]); the sparks and the smoke take none.
pub fn body_end(end: BodyEnd, points: &[[f32; 3]], wind: [f32; 3], dice: &mut impl Dice) -> Burst {
    let block = end.block();
    let particles = points
        .iter()
        .take(end.count())
        .map(|&at| Particle {
            place: at,
            velocity: spread_3(block.velocity, dice),
            buoyancy: spread_f32(block.buoyancy, dice),
            size: spread_f32(block.size, dice),
            life: 255.0,
            angle: spread_f32(block.angle, dice),
            spin: spread_f32(block.spin, dice),
            layer: 0,
            frame: if block.frames > 1 {
                u8::try_from(dice.below(u32::from(block.frames))).unwrap_or(0)
            } else {
                0
            },
            colour: [1.0; 3],
        })
        .collect();
    let dust = |[r, g, b]: [f32; 3]| Ramp::new([r, g, b, 0.5], &[([r, g, b, 0.0], 256)]);
    let (texture, grid, blend, layer, ramp) = match end {
        BodyEnd::Sparks => (
            "PARTICLE_SPARK06",
            1,
            Blend::Whole,
            Layer {
                life: -150.0,
                size: 1.0,
                ..Layer::default()
            },
            Ramp::new([0.8, 0.9, 1.0, 1.0], &[([0.0, 0.0, 0.0, 1.0], 256)]),
        ),
        BodyEnd::Smoke => (
            "PARTICLE_SMOKE03",
            2,
            Blend::Over,
            Layer {
                buoyancy: -1.0,
                life: -150.0,
                angle: 1.0,
                ..Layer::default()
            },
            Ramp::new([0.0, 0.0, 0.0, 1.0], &[([0.0; 4], 256)]),
        ),
        BodyEnd::Dust | BodyEnd::Stone => (
            "PARTICLE_SMOKE03",
            2,
            Blend::Over,
            Layer {
                buoyancy: -10.0,
                life: -100.0,
                size: 8.0,
                angle: 1.0,
                ..Layer::default()
            },
            dust(if end == BodyEnd::Dust {
                [0.898, 0.836, 0.664]
            } else {
                [0.625, 0.684, 0.625]
            }),
        ),
    };
    let layer = match end {
        BodyEnd::Dust | BodyEnd::Stone => layer.blown(wind),
        BodyEnd::Sparks | BodyEnd::Smoke => layer,
    };
    Burst {
        texture,
        grid,
        blend,
        layer,
        ramp,
        particles,
        ground: None,
        light: 0.0,
        tinted: false,
        stream: None,
    }
}

/// The particles of `cParticleSystem_generic` (`0x796150`, 856, `FX_GENERIC`).
pub const GENERIC_PARTICLES: usize = 500;
/// The colour of an undead goblin's sparks at its last death (`0x541B95`, the event's `+0x38`).
pub const BURN_SPARKS: u32 = 0xFFFF_4040;
/// The colours of the generic sparks of the variant 0 that a `SetGroupState`'s hostility makes at
/// a member whose side it changes (`0x49E760`, the 856 by the FX event `0x50` at `0x49F172` and
/// `0x49F276`; #2893): red as it turns hostile, the undead goblins' burning's, and near white as
/// it turns peaceful.
pub const TURNED_HOSTILE: u32 = 0xFFFF_4040;
pub const TURNED_PEACEFUL: u32 = 0xFFF0_F0F0;

/// The variant of the 856 that a creature of the type `creature` makes at its last death
/// (`0x53ECA0`'s cases 3 to 5): 0, the red sparks, for the undead goblins 142 and 143; 7, the
/// flames, for the fire ghoul 73; 8, the pale flames, for the magic skeletons 48, 80 and 81; none
/// for another.
pub fn burn_variant(creature: u32) -> Option<u8> {
    match creature {
        142 | 143 => Some(0),
        73 => Some(7),
        48 | 80 | 81 => Some(8),
        _ => None,
    }
}

/// The colour of the generic system's variant 2 that the Seraphim's energy bolts' effect makes of
/// her weapons, (128, 128, 255) (the adder `0x582D50`'s case 17).
pub const WEAPON_SPARKS: u32 = 0xFF80_80FF;

/// The texture of the aura over the head of a creature under the effect 33 (`cGranny +0xC8`,
/// loaded at `0x401318`): a white ring of rays about a black middle.
pub const AURA_TEXTURE: &str = "FX_AURA01";
/// The bone the aura stands at, and how far above it in the models' units (`0x40A690`'s point,
/// `+5` at `0x40AE02`).
pub const AURA_BONE: &str = "Bip01 Head";
pub const AURA_RISE: f32 = 5.0;

/// The colour of the aura that the effect 33 of the whole value `whole` puts over its bearer's
/// head (#2767): the adder sets the bit `0x8000`, `0x10000`, `0x20000`, `0x40000`, `0x80000` or
/// `0x1000000` of `+0xB0` by the whole values 0 to 5 (a statue's power-ups of the four damage
/// kinds, the purple and the blue potions), and the model's draw (`0x44A9D0`) draws `0x40A690`
/// of the style 1 to 6 for each, in a grey, a red, a green, a blue, a cyan and an orange
/// (`0x40A782` to `0x40A7B4`); none for another whole value.
pub fn power_aura(whole: i32) -> Option<u32> {
    match whole {
        0 => Some(0xFF30_3030),
        1 => Some(0xFF30_0000),
        2 => Some(0xFF00_3000),
        3 => Some(0xFF00_0030),
        4 => Some(0xFF00_3030),
        5 => Some(0xFFFF_8030),
        _ => None,
    }
}

/// The aura's two quads at the real time `millis` in milliseconds (`0x40A690`, the styles 1 to 7):
/// each camera-facing, of the half side `20·(1 + 0.05·sin(πt/1024))` in the models' units, a
/// pulse of 2,048 ms, and turned in the screen's plane by `t/8192` and `−t/16384` radians, `t`
/// the time modulo 65,536 (`0x40A74A`, `0x89070C`, `0x890794`, `0x890790`).
pub fn aura_quads(millis: u64) -> [(f32, f32); 2] {
    let t = f32::from(u16::try_from(millis % 65_536).unwrap_or(0));
    let half = 20.0 * (1.0 + 0.05 * (t * std::f32::consts::PI / 1024.0).sin());
    [(half, t / 8192.0), (half, -t / 16_384.0)]
}

/// Who rises a level, which picks the colour of the generic system's variant 2 that
/// `addExperience` makes at it once the level's setter has run (`0x57E160`, `0x57F4F2` to
/// `0x57F59E`; docs/re/fight.md, "The hero's levels").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Riser {
    /// A player's hero, an id of 16 or below.
    Hero,
    /// A creature whose master (`+0x251`) is a player, 1 to 16: a follower.
    Follower,
    /// Another creature, an id above 16.
    Creature,
}

impl Riser {
    /// Who rises: a creature that follows a player (`follows`) a follower, whose master the
    /// original tests first, else a hero (`hero`) or another creature.
    pub fn of(hero: bool, follows: bool) -> Self {
        if follows {
            Self::Follower
        } else if hero {
            Self::Hero
        } else {
            Self::Creature
        }
    }

    /// The colour of its level-up's sparks (`0x57F523` to `0x57F544`): a hero's the gold
    /// (208, 165, 39) of a statue's power-up, a follower's a darker gold (192, 149, 23), another
    /// creature's a red (192, 32, 32).
    pub fn colour(self) -> u32 {
        match self {
            Self::Hero => STATUE_COLOUR,
            Self::Follower => 0xFFC0_9517,
            Self::Creature => 0xFFC0_2020,
        }
    }
}

/// The vertices of a model whose meshes hold `counts` vertices each that a burst of at most
/// [`GENERIC_PARTICLES`] at its vertices takes ([`vertex_picks_at_most`]).
pub fn vertex_picks(counts: &[usize]) -> Vec<(usize, usize)> {
    vertex_picks_at_most(counts, GENERIC_PARTICLES)
}

/// The vertices of a model whose meshes hold `counts` vertices each that a burst of at most `most`
/// at its vertices takes (`0x767FB0`), each a mesh's index and its vertex's: `N`, the least of
/// `most` and all its vertices `V`, every `⌊V/N⌋`th vertex of each mesh from its first in turn,
/// until `N`.
pub fn vertex_picks_at_most(counts: &[usize], most: usize) -> Vec<(usize, usize)> {
    let total: usize = counts.iter().sum();
    let wanted = total.min(most);
    if wanted == 0 {
        return Vec::new();
    }
    let step = (total / wanted).max(1);
    counts
        .iter()
        .enumerate()
        .flat_map(|(mesh, &count)| (0..count).step_by(step).map(move |vertex| (mesh, vertex)))
        .take(wanted)
        .collect()
}

/// The changeling's sparks' colour, (128, 255, 128) (`0x795E20`'s corners).
pub const CHANGELING_GREEN: u32 = 0xFF80_FF80;

/// The Wood Elf's changeling's sparks (845, `cParticleSystem_changeling`, its start `0x795E20`,
/// run `0x795BC0` and draw `0x795C00`; #1092): one at each of the points `points` of the
/// creature's model in the system's frame ([`vertex_picks`]), of a size of 5 ± 2 that falls by 2
/// a second, never ageing otherwise; at the change falling at a buoyancy of 150 ± 30 and moving at
/// ± (3, 3, 0), bouncing at the ground of the system's frame (0) without loss, and at the change
/// back (`back`) rising at 150 ± 30; `PARTICLE_SPARK06` added whole in its green; no light. The
/// system ends with its last spark, within 3.5 s.
pub fn changeling_sparks(points: &[[f32; 3]], back: bool, dice: &mut impl Dice) -> Burst {
    let [a, r, g, b] = CHANGELING_GREEN.to_be_bytes().map(|c| f32::from(c) / 255.0);
    let block = Block {
        buoyancy: spread(if back { -150.0 } else { 150.0 }, 30.0),
        size: spread(5.0, 2.0),
        velocity: spread([0.0; 3], if back { [0.0; 3] } else { [3.0, 3.0, 0.0] }),
        ..Block::default()
    };
    let particles = points
        .iter()
        .take(GENERIC_PARTICLES)
        .map(|&place| Particle {
            place,
            velocity: spread_3(block.velocity, dice),
            buoyancy: spread_f32(block.buoyancy, dice),
            size: spread_f32(block.size, dice),
            life: 255.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        })
        .collect();
    Burst {
        texture: "PARTICLE_SPARK06",
        grid: 1,
        blend: Blend::Add,
        layer: Layer {
            size: -2.0,
            ..Layer::default()
        },
        ramp: Ramp::new([r, g, b, a], &[([r, g, b, a], 256)]),
        particles,
        ground: Some(0.0),
        light: 0.0,
        tinted: false,
        stream: None,
    }
}

/// The sparks of the generic system's variant 2 in the colour `colour` (`0x796E10`'s case 2;
/// #2211): one at each of the points `points` of a model in the system's frame
/// ([`vertex_picks`]), an item's that leaves the Seraphim's hands or a creature's that rises a
/// level ([`Riser`]), of a size of 7 ± 3 that falls by 5 a second, still, never ageing; each
/// `PARTICLE_SPARK06` added whole in the colour; no light. The system ends with its last spark,
/// within 2 s.
pub fn vertex_sparks(points: &[[f32; 3]], colour: u32, dice: &mut impl Dice) -> Burst {
    let [a, r, g, b] = colour.to_be_bytes().map(|c| f32::from(c) / 255.0);
    let size = spread(7.0, 3.0);
    let particles = points
        .iter()
        .take(GENERIC_PARTICLES)
        .map(|&place| Particle {
            place,
            velocity: [0.0; 3],
            buoyancy: 0.0,
            size: spread_f32(size, dice),
            life: 255.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        })
        .collect();
    Burst {
        texture: "PARTICLE_SPARK06",
        grid: 1,
        blend: Blend::Add,
        layer: Layer {
            size: -5.0,
            ..Layer::default()
        },
        ramp: Ramp::new([r, g, b, a], &[([r, g, b, a], 256)]),
        particles,
        ground: None,
        light: 0.0,
        tinted: false,
        stream: None,
    }
}

/// The sparks of the generic system's variant 0 in the colour `colour` (`0x796E86`; #1262): one
/// at each of the points `points` of a body in the system's frame, at most [`GENERIC_PARTICLES`]
/// (the original's every `⌊V/500⌋`th vertex of its model, the game's points; of a model of fewer
/// vertices one at each, `0x767FB0`, #4149), each of a buoyancy of 150 ± 30, a size of 5 ± 2 that
/// falls by 2 a second, a velocity
/// of ± (3, 3, 0), never ageing otherwise, bouncing at the ground of the system's frame (0);
/// `PARTICLE_SPARK06` added in the colour, a light of 100 while they live.
pub fn generic_sparks(points: &[[f32; 3]], colour: u32, dice: &mut impl Dice) -> Burst {
    let [a, r, g, b] = colour.to_be_bytes().map(|c| f32::from(c) / 255.0);
    let block = Block {
        buoyancy: spread(150.0, 30.0),
        size: spread(5.0, 2.0),
        velocity: spread([0.0; 3], [3.0, 3.0, 0.0]),
        ..Block::default()
    };
    let particles = points
        .iter()
        .take(GENERIC_PARTICLES)
        .map(|&place| Particle {
            place,
            velocity: spread_3(block.velocity, dice),
            buoyancy: spread_f32(block.buoyancy, dice),
            size: spread_f32(block.size, dice),
            life: 255.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        })
        .collect();
    Burst {
        texture: "PARTICLE_SPARK06",
        grid: 1,
        blend: Blend::Add,
        layer: Layer {
            size: -2.0,
            ..Layer::default()
        },
        ramp: Ramp::new([r, g, b, a], &[([r, g, b, a], 256)]),
        particles,
        ground: Some(0.0),
        light: 100.0,
        tinted: false,
        stream: None,
    }
}

/// The colours of the fight's flashes, the generic sparks' (docs/re/effects.md, "The generic
/// system's flashes", #3081): a critical hit's at its defender (859's, `0x56EF58`), and 842's at
/// its attacker as it pays (`0x570803`), whose alpha by its value adds nothing, the variant 0
/// adding whole.
pub const CRITICAL_FLASH: u32 = 0xFFFF_2020;
pub const PAINKILLER_FLASH: u32 = 0xFFF0_4040;

/// The seconds of the burning light (816) that a stun makes at its creature (`0x56D739`, the FX
/// event `0x2B` with an array of 0s, `0x77FA60`; #3081).
pub const STUN_LIGHT: f32 = 0.5;

/// The most glows of the generic system's variant 6 (`0x79727E`).
pub const POISON_GLOWS: usize = 300;
/// The poison's glows' life a second (`0x79727E`–`0x79738A`): they live 0.498 s.
const POISON_GLOW_LIFE: f32 = -512.0;

/// The glows of the generic system's variant 6, a poison's strike's at its bearer (`0x560872`;
/// docs/re/effects.md, "The generic system's flashes", #3081): at most [`POISON_GLOWS`] of its
/// figure's points `points`, every `⌊V/300⌋`th, each still, of the size 0.03·s growing by 0.3·s a
/// second and of a buoyancy of −5·s, `s` the bearer's type's size, living 0.498 s,
/// `PARTICLE_GLOW03` added whole in its ramp's colour, the entry `k` (⌊20k/256⌋, ⌊127k/256⌋,
/// ⌊25k/256⌋) of 255, a green from (19, 126, 24) to black, untinted and lighting nothing.
pub fn poison_glows(points: &[[f32; 3]], size: f32) -> Burst {
    let step = (points.len() / POISON_GLOWS).max(1);
    let particles = points
        .iter()
        .step_by(step)
        .take(POISON_GLOWS)
        .map(|&place| Particle {
            place,
            velocity: [0.0; 3],
            buoyancy: -5.0 * size,
            size: 0.03 * size,
            life: 255.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        })
        .collect();
    let mut entries = [[0.0; 4]; 256];
    for (k, entry) in entries.iter_mut().enumerate() {
        let k = f32::from(u16::try_from(k).unwrap_or(0));
        let part = |most: f32| (most * k / 256.0).floor() / 255.0;
        *entry = [part(20.0), part(127.0), part(25.0), 1.0];
    }
    Burst {
        texture: "PARTICLE_GLOW03",
        grid: 1,
        blend: Blend::Whole,
        layer: Layer {
            life: POISON_GLOW_LIFE,
            size: 0.3 * size,
            ..Layer::default()
        },
        ramp: Ramp(entries),
        particles,
        ground: None,
        light: 0.0,
        tinted: false,
        stream: None,
    }
}

/// The variant of the generic system that a statue's power-up makes on the hero (`0x4A95B4`,
/// #1846), and its colour, a gold: its sparks at the hero's model's vertices
/// ([`vertex_sparks`], #2766).
pub const STATUE_SPARKS: u8 = 2;
pub const STATUE_COLOUR: u32 = 0xFFD0_A527;

/// The variant of the generic system that a script's `Partikel` makes most (`0x796E10`, #1828):
/// a ring of sparks rising about its place.
pub const RISING_RING: u8 = 1;
/// The variant of a script's object or creature appearing in tight sparks, with its sound
/// (`SOUND_FX_SPAWN`).
pub const SPAWN_RING: u8 = 4;
/// The sound that the generic system's variant 4 plays as it starts (`0x693510(2050, …)`).
pub const SPAWN_SOUND: u32 = 2050;

/// The sparks of the generic system's variants 1 and 4 in the colour `colour` (`0x796E10`,
/// `0x7962F0`; #1828), none for another variant: at its first update a ring about the system's
/// place, of 150 particles of radius 25 and a size of 20 rising at 2 (variant 1), or of 500 of
/// radius 10 and a size of 7 rising at 1 (variant 4), each at an angle θ round the ring, of a
/// buoyancy of −(10 + 80·U) (they rise ever faster) and of a random angle; all living 2.45 s
/// (−104), shrinking by 8 a second and turning by 3 radians a second, bouncing at the ground of
/// the system's frame (0); `PARTICLE_SPARK02` added in the colour (the flags `0x05`), a light of
/// 150, or 100, while they live. The rolls' order within a particle is an **estimate**.
pub fn generic_ring(variant: u8, colour: u32, dice: &mut impl Dice) -> Option<Burst> {
    let (count, radius, rise, size, light) = match variant {
        RISING_RING => (150, 25.0, 2.0, 20.0, 150.0),
        SPAWN_RING => (GENERIC_PARTICLES, 10.0, 1.0, 7.0, 100.0),
        _ => return None,
    };
    let [a, r, g, b] = colour.to_be_bytes().map(|c| f32::from(c) / 255.0);
    let particles = (0..count)
        .map(|_| {
            let theta = share(dice) * std::f32::consts::TAU;
            let buoyancy = -(10.0 + 80.0 * share(dice));
            let angle = share(dice) * std::f32::consts::TAU;
            Particle {
                place: [theta.cos() * radius, theta.sin() * radius, 0.0],
                velocity: [0.0, 0.0, rise],
                buoyancy,
                size,
                life: 255.0,
                angle,
                spin: 0.0,
                layer: 0,
                frame: 0,
                colour: [1.0; 3],
            }
        })
        .collect();
    Some(Burst {
        texture: "PARTICLE_SPARK02",
        grid: 1,
        blend: Blend::Add,
        layer: Layer {
            life: -104.0,
            size: -8.0,
            angle: 3.0,
            ..Layer::default()
        },
        ramp: Ramp::new([r, g, b, a], &[([r, g, b, a], 256)]),
        particles,
        ground: Some(0.0),
        light,
        tinted: false,
        stream: None,
    })
}

/// The variant of the generic system that puffs a smoke (`0x796E10`'s case 10; #1846), quests
/// 10251's and 10252's.
pub const SMOKE_PUFFS: u8 = 10;
/// The particles of the variant 10's burst (`+0x5C` of its block).
const PUFFS: u8 = 25;

/// The smoke of the generic system's variant 10 in the colour `colour` (`0x796E10`'s case 10,
/// `0x7962F0`; #1846): at its clock's 0 a burst of 25 particles (`0x764760` of the interval 0)
/// within ± (15, 15, 4) of the system's place, each of a velocity of (0, 0, 5) ± (15, 15, 0), a
/// buoyancy of −60 ± 10 (they rise ever faster), a size of 8 ± 1 that grows by 10 a second and
/// an angle of π ± π, living 1.275 s (−200); `PARTICLE_SMOKE04` laid over by its alpha and turned,
/// in the colour (its bytes over 256) from an alpha of 0.996 through 0.39 over 60 entries to 0
/// over 196, tinted by the light at it (the flags `0x4C`), with no light of its own.
pub fn generic_smoke(colour: u32, dice: &mut impl Dice) -> Burst {
    let [_, r, g, b] = colour.to_be_bytes().map(|c| f32::from(c) / 256.0);
    let block = Block {
        buoyancy: spread(-60.0, 10.0),
        size: spread(8.0, 1.0),
        angle: spread(std::f32::consts::PI, std::f32::consts::PI),
        velocity: spread([0.0, 0.0, 5.0], [15.0, 15.0, 0.0]),
        offset: spread([0.0; 3], [15.0, 15.0, 4.0]),
        ..Block::default()
    };
    Burst {
        texture: "PARTICLE_SMOKE04",
        grid: 1,
        blend: Blend::Over,
        layer: Layer {
            life: -200.0,
            size: 10.0,
            ..Layer::default()
        },
        ramp: Ramp::new(
            [r, g, b, 0.996],
            &[([r, g, b, 0.390_625], 60), ([r, g, b, 0.0], 196)],
        ),
        particles: (0..PUFFS).map(|_| born(&block, 0, dice)).collect(),
        ground: None,
        light: 0.0,
        tinted: true,
        stream: None,
    }
}

/// The variant of the generic system that marks a place with a gold arrow (`0x796E10`'s case 3;
/// #1846): the Gladiator's quest 30's two teleports.
pub const GOLD_ARROW: u8 = 3;
/// The arrow's model and texture and the helix's texture (`0x796150`).
pub const ARROW_MODEL: &str = "ARROW2.GRN";
pub const ARROW_TEXTURE: &str = "ARROW2_GOLD";
pub const HELIX_TEXTURE: &str = "FX_HELIX01";
/// The helix's segments, its radius, its half width, and its rise and turn a segment (`0x762C30`
/// of the parameters at `+0x252C`).
const HELIX_SEGMENTS: u8 = 50;
const HELIX_RADIUS: f32 = 17.0;
const HELIX_HALF: f32 = 2.0;
const HELIX_RISE: f32 = 0.25;
const HELIX_TURN: f32 = 0.2;
/// The helix's height over the system's place (`+0x254C`), and the arrow's (`+0x2560` less 5).
const HELIX_HEIGHT: f32 = 50.0;
const ARROW_HEIGHT: f32 = 45.0;

/// A ribbon of the helix: each segment's two edges, its texture's `u` running along it and its `v`
/// 0 at the first edge and 1 at the second.
pub type Ribbon = Vec<[[f32; 3]; 2]>;

/// The gold arrow of the generic system's variant 3 (`0x796E10`'s case 3, its update `0x7962F0`,
/// drawn by `0x7967B0`; #1846): [`ARROW_MODEL`] in [`ARROW_TEXTURE`], lit with its specular
/// highlights (the state `0x80`), standing 45 over the system's place and bobbing by 10 at 7.5
/// radians a second, turning about the upright at 2 radians a second; about it a helix of
/// [`HELIX_TEXTURE`] in the colour, added by its alpha (`0x762C30`), which climbs and turns once
/// in 3.33 s, its alpha `sin(πs)` over the cycle's share `s`, each cycle at a new angle; and a
/// light of `100 + 75 sin 5t` (`+0x9C`). It never ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beacon {
    clock: f32,
    spin: f32,
    bob: f32,
    cycle: f32,
    turn: f32,
    alpha: f32,
}

impl Beacon {
    /// A beacon at its start, its helix at an angle at random (`+0x2540`).
    pub fn new(dice: &mut impl Dice) -> Self {
        Self {
            clock: 0.0,
            spin: 0.0,
            bob: 0.0,
            cycle: 0.0,
            turn: share(dice) * std::f32::consts::TAU,
            alpha: 0.0,
        }
    }

    /// A frame of `dt` seconds on: the arrow turns and bobs, and the helix's cycle runs, a new
    /// angle at random as it ends, its alpha at the cycle's share otherwise.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        self.spin += 2.0 * dt;
        self.bob += 7.5 * dt;
        self.cycle += 0.3 * dt;
        if self.cycle < 1.0 {
            self.alpha = ((self.cycle * std::f32::consts::PI).sin() * 255.0).trunc() / 255.0;
        } else {
            self.cycle = 0.0;
            self.turn = share(dice) * std::f32::consts::TAU;
        }
        self.clock += dt;
    }

    /// The radius of its light, in the pixels of the original's screen.
    pub fn light(&self) -> f32 {
        ((5.0 * self.clock).sin() * 75.0 + 100.0).trunc()
    }

    /// The arrow's turn about the upright, in radians, and its height over the system's place.
    pub fn arrow(&self) -> (f32, f32) {
        (self.spin, ARROW_HEIGHT + self.bob.sin() * 10.0)
    }

    /// The helix's alpha, 0 to 1.
    pub fn alpha(&self) -> f32 {
        self.alpha
    }

    /// The helix's two ribbons in the system's frame: one flat, from the radius less the half
    /// width to the radius plus it, one upright, from the half width above to it below; both
    /// starting at the cycle's height and angle (a hundredth of the cycle a quarter of a unit up
    /// and a fifth of a radian on).
    pub fn helix(&self) -> [Ribbon; 2] {
        let t = self.cycle * 100.0;
        helix_ribbons(
            (t * HELIX_RISE + HELIX_HEIGHT, t * HELIX_TURN + self.turn),
            (HELIX_RISE, HELIX_TURN),
            (HELIX_RADIUS, HELIX_HALF),
            HELIX_SEGMENTS,
        )
    }
}

/// A helix's two ribbons of `segments` points (`0x762C30`): from the height and the angle
/// `(z, angle)`, each point `rise` higher and `turn` on, one flat from `radius − half` to
/// `radius + half`, one upright from `half` above to `half` below, at `(cos, sin)` of the angle.
pub fn helix_ribbons(
    (mut z, mut angle): (f32, f32),
    (rise, turn): (f32, f32),
    (radius, half): (f32, f32),
    segments: u8,
) -> [Ribbon; 2] {
    let mut flat = Vec::with_capacity(usize::from(segments));
    let mut upright = Vec::with_capacity(usize::from(segments));
    for _ in 0..segments {
        let (sin, cos) = angle.sin_cos();
        let at = |radius: f32, height: f32| [cos * radius, sin * radius, height];
        flat.push([at(radius - half, z), at(radius + half, z)]);
        upright.push([at(radius, z + half), at(radius, z - half)]);
        z += rise;
        angle += turn;
    }
    [flat, upright]
}

/// The Dark Elf's casts' helices' colours, the testosterone's (1047) red and the adrenaline's
/// (1048) yellow (`0x794300`).
pub const DARK_HELIX_COLOURS: [[f32; 3]; 2] =
    [[1.0, 64.0 / 255.0, 64.0 / 255.0], [1.0, 1.0, 64.0 / 255.0]];
/// When the helix shows, how fast its phase grows and how fast its steps' rise grows, a second,
/// and its first rise a step (`0x793E50`, `0x794300`).
const DARK_HELIX_START: f32 = 3.0;
const DARK_HELIX_RATE: f32 = 0.6;
const DARK_HELIX_STRETCH: f32 = 1.5;
const DARK_HELIX_RISE: f32 = 0.1;
/// The helix's steps, their turn, its radius and its ribbons' half width (`0x794300`).
const DARK_HELIX_STEPS: u8 = 50;
const DARK_HELIX_TURN: f32 = -0.4;
const DARK_HELIX_RADIUS: f32 = 20.0;
const DARK_HELIX_HALF: f32 = 3.0;

/// The Dark Elf's casts' helix (1047, 1048; 865, `cParticleSystem_dark_sm_cast`, its start
/// `0x794300`, run `0x793E50` and draw `0x793FD0`; docs/re/effects.md, "The Dark Elf's casts"):
/// 3 s after the art starts, a coil of [`HELIX_TEXTURE`] of radius 20 winds up from his root,
/// spinning and stretching as it rises, red or yellow, fading in and out over 1.67 s.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DarkHelix {
    clock: f32,
    phase: f32,
    rise: f32,
    base: f32,
    colour: [f32; 3],
}

impl DarkHelix {
    /// The helix of `art`, where it is the testosterone (1047) or the adrenaline (1048), its first
    /// step at the angle `base` (`rand()/32767·2π`).
    pub fn new(art: u16, base: f32) -> Option<Self> {
        let colour = match art {
            1047 => DARK_HELIX_COLOURS[0],
            1048 => DARK_HELIX_COLOURS[1],
            _ => return None,
        };
        Some(Self {
            clock: 0.0,
            phase: 0.0,
            rise: DARK_HELIX_RISE,
            base,
            colour,
        })
    }

    /// A run of `dt` seconds: its clock; from 3 s its phase grows by 0.6 a second and its steps'
    /// rise by `1 + 1.5 dt` a frame.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        if self.clock < DARK_HELIX_START {
            return;
        }
        self.phase += DARK_HELIX_RATE * dt;
        self.rise *= 1.0 + DARK_HELIX_STRETCH * dt;
    }

    /// Whether its phase has reached 1.
    pub fn done(&self) -> bool {
        self.phase >= 1.0
    }

    /// Whether it shows: from 3 s until it is done.
    pub fn shows(&self) -> bool {
        self.clock >= DARK_HELIX_START && !self.done()
    }

    /// Its colour, at the alpha `⌊255 sin(π·phase)⌋`.
    pub fn colour(&self) -> [f32; 4] {
        let alpha = (255.0 * (std::f32::consts::PI * self.phase).sin().max(0.0)).floor() / 255.0;
        let [r, g, b] = self.colour;
        [r, g, b, alpha]
    }

    /// Its two ribbons (`0x762C30` with `t = 100·phase`): its 50 steps from the height `t` times
    /// the rise and the angle `base − 0.4 t`, each a rise higher and 0.4 rad on clockwise.
    pub fn ribbons(&self) -> [Ribbon; 2] {
        let t = 100.0 * self.phase;
        helix_ribbons(
            (t * self.rise, DARK_HELIX_TURN * t + self.base),
            (self.rise, DARK_HELIX_TURN),
            (DARK_HELIX_RADIUS, DARK_HELIX_HALF),
            DARK_HELIX_STEPS,
        )
    }
}

/// How long the generic system's variants 7 and 8 emit their flames, in seconds (`0x796660`).
pub const DEATH_FLAMES_EMIT: f32 = 1.0;
/// The burning's scorch: its quad's half side in the models' units, how long it holds whole and
/// how fast its alpha falls after, a second (`0x796A44`, `0x7966EF`).
pub const SCORCH_HALF: f32 = 50.0;
pub const SCORCH_HOLDS: f32 = 10.0;
pub const SCORCH_FADES: f32 = 0.5;

/// The flames of the generic system's variant 7 (the fire ghoul's) or 8 (the magic skeletons')
/// (`0x797394`, `0x79749F`; #1262): every 0.003 s for [`DEATH_FLAMES_EMIT`], `PARTICLE_CLOUD01`
/// of a half side of 20, turned at random, shot up at 350 ± 130 (± 15 across) from within 8 of the
/// place, living 0.34 s (−750 a second), added by their alpha: white to orange to a fading red for
/// 7, pale cyan to blue for 8; no light; none for another variant.
pub fn death_flames(variant: u8) -> Option<Fire> {
    let ramp = match variant {
        7 => Ramp::new(
            [1.0, 1.0, 1.0, 1.0],
            &[([1.0, 0.5, 0.2, 1.0], 60), ([1.0, 0.2, 0.0, 0.0], 196)],
        ),
        8 => Ramp::new(
            [0.7, 1.0, 1.0, 1.0],
            &[([0.5, 0.8, 1.0, 1.0], 60), ([0.3, 0.6, 1.0, 0.0], 196)],
        ),
        _ => return None,
    };
    Some(Fire {
        texture: "particle_cloud01",
        layers: vec![Layer {
            life: -750.0,
            ..Layer::default()
        }],
        blocks: vec![Block {
            size: spread(20.0, 0.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0, 0.0, 350.0], [15.0, 15.0, 130.0]),
            offset: spread([0.0; 3], [8.0, 8.0, 0.0]),
            interval: 0.003,
            ..Block::default()
        }],
        ramps: vec![ramp],
        blends: vec![Blend::Add],
        grid: 1,
        count: GENERIC_PARTICLES,
        light: 0.0,
        tinted: false,
    })
}

/// The scorch's alpha at the system's clock `t`: whole to [`SCORCH_HOLDS`], then falling by
/// [`SCORCH_FADES`] a second; none once it is gone, when the system ends.
pub fn scorch_alpha(t: f32) -> Option<f32> {
    let alpha = if t <= SCORCH_HOLDS {
        1.0
    } else {
        1.0 - SCORCH_FADES * (t - SCORCH_HOLDS)
    };
    (alpha > 0.0).then_some(alpha)
}

/// The scorch's texture by the coin of its making (`0x796150`'s end): `FX_STREAKS02` where
/// `rand()` is even, else `FX_STREAKS01`.
pub fn scorch_texture(even: bool) -> &'static str {
    if even { "fx_streaks02" } else { "fx_streaks01" }
}

/// The glitter's numbers (`0x8E808C`), whose sines move its sparks; the mouse events' sparks
/// take the sixteen after them (`0x8E80CC`), which hold the same numbers.
const GLITTER: [f32; 16] = [
    1.3452, 6.6458, 4.6646, 2.7472, 6.4337, 4.5351, 1.7371, 0.9962, 2.5993, 3.9645, 2.3992, 1.7379,
    2.8925, 0.0085, 6.7786, 5.5555,
];

/// The sparks of the glitter at each `DETAILLEVEL`, 0 to 2 (2 in the installation).
pub const GLITTER_SPARKS: [u8; 3] = [3, 5, 8];
/// A spark's coloured square's half side, and its grey square's colour, in the frame's values.
pub const SPARK_HALF: f32 = 4.0;
pub const SPARK_GREY: f32 = 187.0 / 255.0;

/// A spark of the glitter: its offset from the glitter's point (across, along, up), its coloured
/// square's colour, and its grey square's half side, in the models' units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub offset: [f32; 3],
    pub colour: [f32; 3],
    pub half: f32,
}

/// The glitter over an item that lies on the ground, at its time `t` (`sdk_GLOW`, `0x408B70`;
/// docs/re/items.md, "The glitter"): the half of the game's seconds plus its object's phase. Each
/// of its `count` sparks wanders within 10 of the point by the sines of [`GLITTER`], its coloured
/// square turning round the hues in two seconds, its grey square's half side from 1 to 3.
pub fn glitter(t: f32, count: u8) -> Vec<Spark> {
    sparks(t, count, false)
}

/// The sparks of a mouse event that neither hides nor blinks, at its time `t` (`0x409D00`, the
/// cursed gold's; docs/re/containers.md, "The mouse events"): as the glitter's, but each rising
/// `25 |sin(3t + a[i + 6])|` above the point, its coloured square at half the glitter's value.
pub fn event_sparks(t: f32, count: u8) -> Vec<Spark> {
    sparks(t, count, true)
}

/// The glitter's sparks, or a mouse event's where `event`.
fn sparks(t: f32, count: u8, event: bool) -> Vec<Spark> {
    let a = |i: i32| GLITTER[usize::try_from(i.rem_euclid(16)).unwrap_or(0)];
    let wave = |i: i32, [p, q, r, s]: [i32; 4]| {
        let first = (t * a(i + p) + a(i + q)).sin();
        (first, first * ((t * a(i + r) + a(i + s)).sin() + 1.0) * 5.0)
    };
    let value = if event { 125.0 } else { 250.0 } / 255.0;
    (1..=i32::from(count))
        .map(|i| {
            let (_, across) = wave(i, [-6, -7, -5, 0]);
            let (_, along) = wave(i, [7, -8, 5, 1]);
            let (rise, up) = wave(i, [4, 6, 2, 3]);
            let up = if event {
                (3.0 * t + a(i + 6)).sin().abs() * 25.0
            } else {
                up
            };
            let hue = (a(i + 4) - t).rem_euclid(1.0);
            Spark {
                offset: [across, along, up],
                colour: hue_colour(hue, value),
                half: rise + 2.0,
            }
        })
        .collect()
}

/// The colour of the hue `hue` (0 to 1) at the value `value` and full saturation, round the wheel
/// from blue through cyan, green, yellow, red and magenta (`0x642420`).
fn hue_colour(hue: f32, value: f32) -> [f32; 3] {
    let at = hue.clamp(0.0, 1.0) * 6.0;
    let sextant = at.floor().min(5.0);
    let share = at - sextant;
    let (rising, falling) = (share * value, (1.0 - share) * value);
    match sextant {
        0.0 => [0.0, rising, value],
        1.0 => [0.0, value, falling],
        2.0 => [rising, value, 0.0],
        3.0 => [value, falling, 0.0],
        4.0 => [value, 0.0, rising],
        _ => [falling, 0.0, value],
    }
}

/// The frame of a grid's flip-book that a particle of the life `life` shows, played once over its
/// life (`0x761B00` with a grid and no flag `0x100`): `⌊(255 − life) · G² / 256⌋` of the `G × G`
/// frames, row by row.
pub fn age_frame(life: f32, grid: u8) -> u8 {
    let frames = f32::from(grid) * f32::from(grid);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a frame below the grid's count, at most 255"
    )]
    let frame = ((255.0 - life.clamp(0.0, 255.0)) * frames / 256.0) as u32;
    u8::try_from(frame.min(u32::from(grid) * u32::from(grid) - 1).min(255)).unwrap_or(0)
}

/// The railgun's bolt (801, `cParticleSystem_railgun`, docs/re/effects.md, "The bolts"): no
/// particles but two crossed quads of `FX_PLASMA_CENTER`, one flat and one upright, of these half
/// sides along the flight and across it (`0x77E7A0`), laid over by their alpha; and, for a hero's
/// bolt, a line of [`RAILGUN_GLOWS`] glows of `PARTICLE_GLOW01` facing the camera, of the half side
/// [`RAILGUN_GLOW_HALF`] and the colour [`RAILGUN_GLOW_COLOUR`], added, the first
/// [`RAILGUN_GLOW_BEHIND`] behind the bolt's centre and each [`RAILGUN_GLOW_STEP`] on (`0x40DA80`
/// from `0x77EBC0`); its light [`RAILGUN_LIGHT`].
pub const RAILGUN_HALF: (f32, f32) = (20.0, 15.0);
pub const RAILGUN_GLOWS: usize = 8;
pub const RAILGUN_GLOW_HALF: f32 = 15.0;
pub const RAILGUN_GLOW_BEHIND: f32 = 20.0;
pub const RAILGUN_GLOW_STEP: f32 = 5.0;
pub const RAILGUN_GLOW_COLOUR: [f32; 4] = [32.0 / 255.0, 32.0 / 255.0, 64.0 / 255.0, 1.0];

/// The bolts' lights, their systems' radii (`+0x9C`) in the pixels of the original's screen, which
/// their objects' draw adds at their places on the ground (`0x5AA26E`, docs/re/effects.md,
/// "Lights"): the railgun's, the BFG's and the fireball's; the Daemon's bolt has none.
pub const RAILGUN_LIGHT: f32 = 100.0;
pub const BFG_LIGHT: f32 = 120.0;
pub const FIRESTRIKE_LIGHT: f32 = 200.0;

/// The BFG's bolt (875, `cParticleSystem_bfg`): three glows of `FX_BFG_1` to `3` of this half
/// side, added, in greys that pulse ([`bfg_greys`]); and a flat quad of `PARTICLE_GLOW03` on the
/// ground under it, of this half side and colour, added (`0x77F290`); its light [`BFG_LIGHT`].
pub const BFG_GLOW_HALF: f32 = 35.0;
pub const BFG_GROUND_HALF: f32 = 60.0;
pub const BFG_GROUND_COLOUR: [f32; 4] = [72.0 / 255.0, 185.0 / 255.0, 1.0, 1.0];
/// The BFG's pulse, in radians a second of its clock (`0x897E5C`).
const BFG_PULSE: f32 = 4.21;

/// The greys of the BFG's three glows at its clock `t` (`0x77F1C0`): with `a = 4.21 t`, the first
/// `⌊127 (sin a + 1)⌋`, the second 255 less that, the third `⌊127 (cos a + 1)⌋`, as shares of 255.
pub fn bfg_greys(t: f32) -> [f32; 3] {
    let a = BFG_PULSE * t;
    let first = (127.0 * (a.sin() + 1.0)).floor();
    let third = (127.0 * (a.cos() + 1.0)).floor();
    [first, 255.0 - first, third].map(|grey| grey / 255.0)
}

/// What a fireball's system does (`cParticleSystem_firestrike`'s state, `+0x20A8`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flames {
    /// It flies, leaving its trail of flames.
    Flying,
    /// It hit or stopped: one flame more at its place, at its next run.
    Burst,
    /// It makes no more; it ends as its last flame dies.
    Out,
}

/// The Mage's fireball (778, `cParticleSystem_firestrike`, `0x76BAE0`; docs/re/effects.md, "The
/// bolts"): a trail of `FIRE01` flames left along its way in the world, one every 0.07 s, each of a
/// half side of 15 growing by 16 a second, turned at random, drifting by up to 4 a second along
/// each axis and living 0.73 s, added and turned, its 4 × 4 frames played once over its life
/// ([`age_frame`]); at a hit or a stop one flame more of the burst's block, then none, the system
/// ending with its last flame; at its time's end none more and no burst. Its light
/// [`FIRESTRIKE_LIGHT`] lasts as long as it does.
#[derive(Clone, Debug, PartialEq)]
pub struct Firestrike {
    pub system: System,
    pub state: Flames,
}

/// The fireball's texture and its grid.
pub const FIRESTRIKE_TEXTURE: &str = "PARTICLE_FIRE01";
pub const FIRESTRIKE_GRID: u8 = 4;
/// Its particles at most (`0x76BAE0`).
const FIRESTRIKE_COUNT: usize = 50;

impl Firestrike {
    pub fn new() -> Self {
        Self {
            system: System::new(FIRESTRIKE_COUNT),
            state: Flames::Flying,
        }
    }

    /// Its one layer (`+0x20C0`, written anew at each run).
    fn layer() -> Layer {
        Layer {
            life: -350.0,
            size: 16.0,
            ..Layer::default()
        }
    }

    /// The flying block (`+0x20E0`) at the detail 2.
    fn flying() -> Block {
        Block {
            size: spread(15.0, 0.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0; 3], [4.0; 3]),
            interval: 0.07,
            ..Block::default()
        }
    }

    /// The burst's block (`+0x2144`).
    fn burst() -> Block {
        Block {
            size: spread(10.0, 0.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0; 3], [20.0; 3]),
            offset: spread([0.0; 3], [15.0; 3]),
            ..Block::default()
        }
    }

    /// A run of `dt` seconds, its place gone from `from` to `to` in the models' frame
    /// (`0x76BBD0`): its flames age; flying, it leaves them along the way at their interval;
    /// burst, one at `to`.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        match self.state {
            Flames::Flying => {
                self.system.emit_along(
                    &[Self::flying()],
                    &layers,
                    FIRESTRIKE_COUNT,
                    (from, to),
                    dt,
                    dice,
                );
            }
            Flames::Burst => {
                let mut flame = born(&Self::burst(), 0, dice);
                for (axis, at) in flame.place.iter_mut().zip(to) {
                    *axis += at;
                }
                self.system.particles.push(flame);
                self.state = Flames::Out;
            }
            Flames::Out => {}
        }
    }

    /// Its hit or its stop at a cell: one flame more at its next run, then none.
    pub fn hit(&mut self) {
        if self.state == Flames::Flying {
            self.state = Flames::Burst;
        }
    }

    /// Its time's end: no flame more.
    pub fn out(&mut self) {
        if self.state == Flames::Flying {
            self.state = Flames::Out;
        }
    }

    /// Whether it ended: no flame more to make and none alive.
    pub fn done(&self) -> bool {
        self.state == Flames::Out && self.system.particles.is_empty()
    }
}

impl Default for Firestrike {
    fn default() -> Self {
        Self::new()
    }
}

/// The Daemon's bolt of his 1103 (1159, `cParticleSystem_emperor`, `0x7BD9B0`; docs/re/effects.md,
/// "The bolts"): rays of `LIGHTNING01`'s 2 × 2 frames riding with it, one every 0.005 s for its
/// first 1.14 s, each of a half side of 10 ± 7, turned at random about its foot at the bolt's
/// centre and living 0.21 s, added in a ramp from (220, 220, 255) to black; and while it makes
/// them a glow of `PARTICLE_GLOW03` of (224, 224, 255) flickering at its centre. At a hit (on its
/// target's neck) or a stop it flares 2 s more, its rays and its glow 1.75 times as large.
#[derive(Clone, Debug, PartialEq)]
pub struct Emperor {
    pub system: System,
    /// Until when of its clock it makes rays, and its flare's scale.
    until: f32,
    pub scale: f32,
}

/// The emperor's rays' texture and grid, its glow's texture and colour (its half side is
/// [`Emperor::glow_half`]).
pub const EMPEROR_TEXTURE: &str = "PARTICLE_LIGHTNING01";
pub const EMPEROR_GRID: u8 = 2;
pub const EMPEROR_GLOW_TEXTURE: &str = "PARTICLE_GLOW03";
pub const EMPEROR_GLOW_COLOUR: [f32; 4] = [224.0 / 255.0, 224.0 / 255.0, 1.0, 1.0];
/// Its particles at most, how long it makes rays, its flare's time and scale.
const EMPEROR_COUNT: usize = 400;
const EMPEROR_EMITS: f32 = 1.14;
const EMPEROR_FLARE: f32 = 2.0;
const EMPEROR_FLARE_SCALE: f32 = 1.75;

impl Emperor {
    pub fn new() -> Self {
        Self {
            system: System::new(EMPEROR_COUNT),
            until: EMPEROR_EMITS,
            scale: 1.0,
        }
    }

    /// Its layer (`+0x20B0`) and its block (`+0x20D0`) at the detail 2, the block's size and its
    /// spread by its scale.
    fn layer() -> Layer {
        Layer {
            life: -1200.0,
            ..Layer::default()
        }
    }

    fn block(&self) -> Block {
        Block {
            size: spread(10.0 * self.scale, 7.0 * self.scale),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            interval: 0.005,
            frames: 4,
            ..Block::default()
        }
    }

    /// Its ramp (`+0x2134`, computed): the entry `i` of `(⌊220 i / 256⌋, ⌊220 i / 256⌋,
    /// ⌊255 i / 256⌋)`, opaque.
    pub fn ramp() -> Ramp {
        Ramp(std::array::from_fn(|i| {
            #[expect(clippy::cast_precision_loss, reason = "an entry below 256")]
            let i = i as f32;
            [
                (220.0 * i / 256.0).floor() / 255.0,
                (220.0 * i / 256.0).floor() / 255.0,
                (255.0 * i / 256.0).floor() / 255.0,
                1.0,
            ]
        }))
    }

    /// A run of `dt` seconds (`0x7BDA50`): its rays age, and it makes them about its centre while
    /// its clock is below their end.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if self.emits() {
            self.system
                .emit(&[self.block()], &layers, EMPEROR_COUNT, dice);
        }
    }

    /// Whether it makes rays still, and draws its glow.
    pub fn emits(&self) -> bool {
        self.system.clock < self.until
    }

    /// Its flare at a hit or a stop: 2 s more of rays, 1.75 times as large (`+0x74` 2).
    pub fn flare(&mut self) {
        self.until = self.system.clock + EMPEROR_FLARE;
        self.scale = EMPEROR_FLARE_SCALE;
    }

    /// The half side of its glow at a roll `roll` of `[0, 1)`: `(10 + 4 roll)` times its scale.
    pub fn glow_half(&self, roll: f32) -> f32 {
        (10.0 + 4.0 * roll) * self.scale
    }

    /// Whether it ended: no ray more to make and none alive.
    pub fn done(&self) -> bool {
        !self.emits() && self.system.particles.is_empty()
    }
}

impl Default for Emperor {
    fn default() -> Self {
        Self::new()
    }
}

/// A lit torch's flame (787 `FX_TORCHSMOKE`, `cParticleSystem_torchsmoke`, `0x774F00`;
/// docs/re/effects.md, "The torches' flames"), which the torch's `cWeapon3D` makes and ends: a
/// flame of `PARTICLE_FIRE01` every 0.03 s at its bone, of a half side of 7, turned at random,
/// rising at 50 ± 10 within 1.5 of the bone and living 0.32 s, riding with the torch's holder
/// (its flags `0x204`: the system's frame has its origin at the holder's place on the ground, so
/// that its flames trail the bone's swing about the holder alone), added and turned, its 4 × 4
/// frames played once over its life ([`age_frame`]); and a glow of `PARTICLE_GLOW01` at the bone
/// ([`TORCH_GLOW_HALF`],
/// [`TORCH_GLOW_COLOUR`]), added by its alpha. Put out, it makes no more and ends with its last
/// flame.
#[derive(Clone, Debug, PartialEq)]
pub struct Torchsmoke {
    pub system: System,
    pub lit: bool,
}

/// The torch's flames' texture and grid, its glow's texture, half side and colour (the style 3,
/// `SRCALPHA`, `ONE`, `0x775050`), and the loop it plays at the torch while it burns
/// (`TORCHFIRE_LOOP` at the volume 0.4, `0x7753AC`).
pub const TORCH_TEXTURE: &str = "PARTICLE_FIRE01";
pub const TORCH_GRID: u8 = 4;
pub const TORCH_GLOW_TEXTURE: &str = "PARTICLE_GLOW01";
pub const TORCH_GLOW_HALF: f32 = 20.0;
pub const TORCH_GLOW_COLOUR: [f32; 4] = [1.0, 234.0 / 255.0, 59.0 / 255.0, 128.0 / 255.0];
pub const TORCH_LOOP: u32 = 219;
pub const TORCH_LOOP_VOLUME: f32 = 0.4;
/// Its particles at most (`0x774F00`).
const TORCH_COUNT: usize = 200;

impl Torchsmoke {
    pub fn new() -> Self {
        Self {
            system: System::new(TORCH_COUNT),
            lit: true,
        }
    }

    /// Its layer: the life −800 a second, no growth.
    fn layer() -> Layer {
        Layer {
            life: -800.0,
            ..Layer::default()
        }
    }

    /// Its block, at the detail 2.
    fn block() -> Block {
        Block {
            size: spread(7.0, 0.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0, 0.0, 50.0], [10.0; 3]),
            offset: spread([0.0; 3], [1.5; 3]),
            interval: 0.03,
            ..Block::default()
        }
    }

    /// A run of `dt` seconds, its bone gone from `from` to `to` in its frame, the models' about
    /// its holder's place (`0x774FE0`): its flames age and, while it burns, it leaves new ones
    /// along the way.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if self.lit {
            self.system
                .emit_along(&[Self::block()], &layers, TORCH_COUNT, (from, to), dt, dice);
        }
    }

    /// Put out (`+0x20A8` 1): no flame more.
    pub fn put_out(&mut self) {
        self.lit = false;
    }

    /// Whether it ended: put out and no flame alive.
    pub fn done(&self) -> bool {
        !self.lit && self.system.particles.is_empty()
    }
}

impl Default for Torchsmoke {
    fn default() -> Self {
        Self::new()
    }
}

/// The particles of the Daemon's breath and of its wall's fires (`0x5A0C50`'s count for the types
/// 1006 and 1007).
const WALLOFFIRE_COUNT: usize = 250;

/// The look of the Daemon's breath of fire 1102, `cParticleSystem_walloffire` (`FX_WALLOFFIRE`,
/// 1006, its start `0x7AE5A0` and its run `0x7AE290`; docs/re/effects.md, "The breath of fire"):
/// a fire of the smoke class's make that it leaves along its way while it flies, a flame of
/// `PARTICLE_FIRE03` every 0.01 s, one in five a smoke, both rising at 35 within 9 of its place
/// along x, the flame of a half side of 5 growing by 12 a second for 2.55 s in the fires' ramp
/// ([`fire`]'s), added, the smoke of 3 growing by 15 for 1.96 s in their smoke's, laid over, both
/// turned at random and untinted; stopped, it makes no more. Its light is 100, and its glow
/// ([`WALLOFFIRE_GLOW_TEXTURE`]) lies at its place while it lives.
pub fn walloffire() -> Fire {
    let pi = std::f32::consts::PI;
    let layer = |life: f32, size: f32| Layer {
        life,
        size,
        ..Layer::default()
    };
    let block = |buoyancy: Spread<f32>, size: Spread<f32>, spin: f32| Block {
        buoyancy,
        size,
        angle: spread(pi, pi),
        spin: spread(0.0, spin),
        velocity: spread([0.0; 3], [0.5; 3]),
        offset: spread([0.0; 3], [9.0, 0.0, 0.0]),
        interval: 0.01,
        frames: 0,
        colour: Spread::default(),
    };
    Fire {
        texture: "particle_fire03",
        layers: vec![layer(-100.0, 12.0), layer(-130.0, 15.0)],
        blocks: vec![
            block(spread(-35.0, 34.0), spread(5.0, 0.5), 0.0),
            block(spread(-35.0, 5.0), spread(3.0, 1.0), 2.0),
        ],
        ramps: vec![flame_ramp(), fire_smoke_ramp(1.0)],
        blends: vec![Blend::Add, Blend::Over],
        grid: 1,
        count: WALLOFFIRE_COUNT,
        light: 100.0,
        tinted: false,
    }
}

/// The look of the Daemon's ring of poison 1101, `cParticleSystem_ringofpoison`
/// (`FX_RINGOFPOISON`, 1008, its start `0x7AF840`, its run `0x7AF550` and its draw `0x7AF650`;
/// docs/re/effects.md, "The ring of poison"), which lies where it was made for 3 s: its burst of
/// sparks ([`ring_sparks`]) and a screen's quake of 30 at its start, its ring spreading over the
/// ground ([`poison_ring`]) and its two twirls turning on it ([`poison_twirls`]), its light 200.
pub const POISON_RING_LIVES: f32 = 3.0;
pub const POISON_RING_LIGHT: f32 = 200.0;
pub const POISON_RING_QUAKE: u32 = 30;
/// The ring's texture, its segments, the twirls' texture and colour (`0xFF41FF42`).
pub const POISON_RING_TEXTURE: &str = "fx_ringofpoison01";
pub const POISON_RING_SEGMENTS: u16 = 50;
pub const POISON_TWIRL_TEXTURE: &str = "Fx_twirl_rays";
pub const POISON_TWIRL_COLOUR: [f32; 4] = [65.0 / 255.0, 1.0, 66.0 / 255.0, 1.0];

/// The ring of poison's ring at its clock `t` (`0x763530`): flat on the ground, 50 segments
/// between the radii `150 t` and 40 more, each segment the texture's width along it and its height
/// from the inner radius out, added whole, of the colour (34, 128, 34) times a share that holds
/// 1 to 0.45 s and falls to 0 at 0.75 s; none from then.
pub fn poison_ring(t: f32) -> Option<(f32, f32, [f32; 4])> {
    ring_band(t, 150.0, [34.0, 128.0, 34.0])
}

/// The Daemon's blast's ring at its clock `t` (1168, `FX_KAMIKAZE`, `cParticleSystem_kamikaze`,
/// its draw `0x7C1890`; #1092): the ring of poison's band but spreading at its reach `reach` a
/// second (`min(150 + 2·L, 400)`, the event's `+0x44`), of (100, 100, 128).
pub fn blast_ring(t: f32, reach: f32) -> Option<(f32, f32, [f32; 4])> {
    ring_band(t, reach, [100.0, 100.0, 128.0])
}

/// A ring's band at its clock `t` spreading at `rate` a second, of the bytes `colour` times its
/// share (`0x763530`).
fn ring_band(t: f32, rate: f32, colour: [f32; 3]) -> Option<(f32, f32, [f32; 4])> {
    if !(0.0..0.75).contains(&t) {
        return None;
    }
    let share = if t < 0.45 {
        1.0
    } else {
        1.0 - (t - 0.45) * (10.0 / 3.0)
    };
    // The bytes rounded toward 0, as `__ftol`.
    let byte = |value: f32| (value * share).trunc() / 255.0;
    let inner = rate * t;
    let [r, g, b] = colour;
    Some((inner, inner + 40.0, [byte(r), byte(g), byte(b), 1.0]))
}

/// The blast's twirls' colour (`0xFFE0E0FF`); its twirls are the ring of poison's otherwise
/// ([`poison_twirls`]).
pub const BLAST_TWIRL_COLOUR: [f32; 4] = [224.0 / 255.0, 224.0 / 255.0, 1.0, 1.0];

/// The ring of poison's twirls at its clock `t` (`0x7631E0` twice): flat quads at its place of
/// the half sides `100 (1 − (t/3)²)` and `90 (1 − (t/3)²)`, turned by `−1.7 t` and `−1.3 t`
/// radians, of [`POISON_TWIRL_TEXTURE`] in [`POISON_TWIRL_COLOUR`] added whole; none from 3 s.
pub fn poison_twirls(t: f32) -> Option<[(f32, f32); 2]> {
    let share = t / POISON_RING_LIVES;
    if !(0.0..1.0).contains(&share) {
        return None;
    }
    let shrink = 1.0 - share * share;
    Some([(100.0 * shrink, -1.7 * t), (90.0 * shrink, -1.3 * t)])
}

/// The ring of poison's sparks at its start (`0x7AF840`, `0x764760` of the interval 0): its 150
/// particles of `PARTICLE_SPARK06` at once within 7 of its place along x and y, shot up at
/// 150 ± 40 (± 40 across) and falling back at a buoyancy of 180 ± 40, of a half side of 7 ± 2
/// shrinking by 6 a second, living 1.5 s, white for their first 100 entries and fading to black
/// over the rest, added whole (the flags `0x19`), not turned.
pub fn ring_sparks(dice: &mut impl Dice) -> Burst {
    sparks_burst([254.0 / 255.0; 3], dice)
}

/// The blast's sparks at its start (`0x7C1AB0`, `0x7C1790`): the ring of poison's, turning pale
/// blue (0.820, 0.820, 0.996) over their first 100 entries rather than staying white.
pub fn blast_sparks(dice: &mut impl Dice) -> Burst {
    sparks_burst([0.820, 0.820, 0.996], dice)
}

/// A ring's burst of sparks whose colour goes from white to `middle` over 100 entries and to
/// black over the rest.
fn sparks_burst(middle: [f32; 3], dice: &mut impl Dice) -> Burst {
    let block = Block {
        buoyancy: spread(180.0, 40.0),
        size: spread(7.0, 2.0),
        velocity: spread([0.0, 0.0, 150.0], [40.0; 3]),
        offset: spread([0.0; 3], [7.0, 7.0, 0.0]),
        ..Block::default()
    };
    let particles = (0..RING_SPARKS)
        .map(|_| Particle {
            place: spread_3(block.offset, dice),
            velocity: spread_3(block.velocity, dice),
            buoyancy: spread_f32(block.buoyancy, dice),
            size: spread_f32(block.size, dice),
            life: 255.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        })
        .collect();
    let white = [254.0 / 255.0, 254.0 / 255.0, 254.0 / 255.0, 1.0];
    let [r, g, b] = middle;
    Burst {
        texture: "PARTICLE_SPARK06",
        grid: 1,
        blend: Blend::Add,
        layer: Layer {
            life: -170.0,
            size: -6.0,
            ..Layer::default()
        },
        // Its alpha is 0 in the original's, which its source `ONE` does not take.
        ramp: Ramp::new(white, &[([r, g, b, 1.0], 100), ([0.0, 0.0, 0.0, 1.0], 156)]),
        particles,
        ground: None,
        light: 0.0,
        tinted: false,
        stream: None,
    }
}

/// The ring of poison's particles (`0x5A0C50`'s count for the type 1008), all of its burst.
const RING_SPARKS: usize = 150;

/// The look of the Seraphim's holy light, `cParticleSystem_holylight` (`SERA_HEILIGES_LICHT`,
/// 804, its start `0x7816A0`, its run `0x781030` and its draw `0x781100`; docs/re/effects.md,
/// "The holy light"), standing at its point for its seconds: a column of light 1,000 high
/// ([`HOLY_COLUMN`]), its ground symbol turning ([`HOLY_SYMBOL_HALF`]), a glow on the ground
/// ([`HOLY_GLOW_HALF`]) and sparks rising ([`HolyLight`]), its column and sparks narrowing as it
/// fades, its light 200.
pub const HOLY_LIGHT_LIGHT: f32 = 200.0;
/// The column (`+0x214C`, `+0x248C`): a cylinder of 12 segments of the radius 7 and the height
/// 1,000, white at its foot and (160, 160, 255) at its top, and two bands across it from 7 out
/// to 17.5 along x, fading to nothing at their outer edges; its alphas, the cylinder's foot's
/// and the bands' inner foot's, its pulse times 112 and 128, the tops' 112 and 128.
pub const HOLY_COLUMN: Column = Column {
    radius: 7.0,
    height: 1_000.0,
    segments: 12,
    band: 17.5,
    foot: [1.0, 1.0, 1.0],
    top: [160.0 / 255.0, 160.0 / 255.0, 1.0],
    alphas: [112.0, 128.0],
    tops: [112.0, 128.0],
};
/// The ground symbol's texture, half side, grey and turn a second (`FX_GROUNDSYMBOL01`), and the
/// glow's texture, half side and colour, both flat quads added whole.
pub const HOLY_SYMBOL_TEXTURE: &str = "FX_GROUNDSYMBOL01";
pub const HOLY_SYMBOL_HALF: f32 = 50.0;
pub const HOLY_SYMBOL_GREY: f32 = 128.0 / 255.0;
pub const HOLY_SYMBOL_TURN: f32 = 0.5;
pub const HOLY_GLOW_TEXTURE: &str = "PARTICLE_GLOW03";
pub const HOLY_GLOW_HALF: f32 = 100.0;
pub const HOLY_GLOW_COLOUR: [f32; 4] = [75.0 / 255.0, 233.0 / 255.0, 247.0 / 255.0, 1.0];
/// The sparks' colour (`+0x2134`, `0x708080F0`), added whole (the flags `0x31`), each spark's own
/// rolled about it by [`HOLY_SPARK_SPREAD`] (`+0x2138`, `0x0F` in each byte; #3155).
pub const HOLY_SPARK_COLOUR: [f32; 4] = [128.0 / 255.0, 128.0 / 255.0, 240.0 / 255.0, 1.0];
pub const HOLY_SPARK_SPREAD: f32 = 15.0 / 255.0;

/// A column of light's measures, the holy light's ([`HOLY_COLUMN`]) and the purgatory's
/// ([`hellfire_column`]): a cylinder of its segments of its radius and height, and two bands
/// across it from its edge out to `band` along x, fading to nothing at their outer edges; its
/// colours at its foot and its top, and its alphas at its foot and its top (out of 255), the
/// cylinder's and the bands' inner edges'.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    pub radius: f32,
    pub height: f32,
    pub segments: u16,
    pub band: f32,
    pub foot: [f32; 3],
    pub top: [f32; 3],
    pub alphas: [f32; 2],
    pub tops: [f32; 2],
}

/// The holy light's pulse at its clock `t` (`+0x20AC`): `0.8 + 0.1 sin 4t`, which its column's
/// alphas take, its cylinder's foot's and its bands' inner foot's ([`HOLY_COLUMN`]).
pub fn holy_pulse(t: f32) -> f32 {
    0.8 + 0.1 * (4.0 * t).sin()
}

/// The holy light's sparks and its fade (`+0x20B0`): from 1 down by `dt / seconds` a run, its
/// column's and its sparks' breadth and its sparks' size; at 0.01 it ends.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HolyLight {
    pub system: System,
    pub fade: f32,
    seconds: f32,
}

/// Its sparks at most (`0x5A0C50`'s count for the type 804).
const HOLY_SPARKS: usize = 50;

impl HolyLight {
    /// The look of a holy light of `seconds`.
    pub fn new(seconds: f32) -> Self {
        Self {
            system: System::new(HOLY_SPARKS),
            fade: 1.0,
            seconds,
        }
    }

    /// Its layer: the life −300 a second, its sparks living 0.85 s.
    fn layer() -> Layer {
        Layer {
            life: -300.0,
            ..Layer::default()
        }
    }

    /// A run of `dt` seconds (`0x781030`): its sparks aged, and new ones every 0.03 s at its place,
    /// rising at a buoyancy of −1,500, of the half side `3.5 ± 1.75` and within 7 along x and y,
    /// both times its fade; its fade down by `dt / seconds`.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let breadth = 7.0 * self.fade;
        let [r, g, b, _] = HOLY_SPARK_COLOUR;
        let block = Block {
            buoyancy: spread(-1_500.0, 0.0),
            size: spread(breadth * 0.5, breadth * 0.25),
            offset: spread([0.0; 3], [breadth, breadth, 0.0]),
            interval: 0.03,
            colour: spread([r, g, b], [HOLY_SPARK_SPREAD; 3]),
            ..Block::default()
        };
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        self.system.emit(&[block], &layers, HOLY_SPARKS, dice);
        if self.seconds > 0.0 {
            self.fade -= dt / self.seconds;
        } else {
            self.fade = 0.0;
        }
    }

    /// Whether it ended: its fade at 0.01 or below.
    pub fn done(&self) -> bool {
        self.fade <= 0.01
    }
}

/// The look of the Seraphim's blades of light, `cParticleSystem_holywall` (814, its start
/// `0x784C90`, its run `0x784630` and its draw `0x7846C0`; docs/re/effects.md, "The blades of
/// light"), which goes with its caster for its seconds: a glow under it ([`BLADES_DISC_TEXTURE`]),
/// a ring of dots of light at its size about it and two spirals of them climbing from the ring
/// and turning ([`Blades`]), and a spark at each spiral's top.
pub const BLADES_DISC_TEXTURE: &str = "PARTICLE_GLOW01";
/// The glow under it: a flat quad of a half side 20 beyond its radius, of (175, 175, 255), laid
/// over by its alpha.
pub const BLADES_DISC_BEYOND: f32 = 20.0;
pub const BLADES_DISC_COLOUR: [f32; 4] = [175.0 / 255.0, 175.0 / 255.0, 1.0, 1.0];
/// Its dots (`+0x20B8`): quads facing the camera of `PARTICLE_GLOW03`, of a half side of 4, their
/// corners' colours (0, 0, 128), (64, 64, 128), (0, 64, 128) and (64, 0, 128) from the bottom
/// left, the top left, the bottom right and the top right, added whole.
pub const BLADES_DOT_TEXTURE: &str = "PARTICLE_GLOW03";
pub const BLADES_DOT_HALF: f32 = 4.0;
pub const BLADES_DOT_COLOURS: [[f32; 4]; 4] = [
    [0.0, 0.0, 128.0 / 255.0, 1.0],
    [64.0 / 255.0, 64.0 / 255.0, 128.0 / 255.0, 1.0],
    [0.0, 64.0 / 255.0, 128.0 / 255.0, 1.0],
    [64.0 / 255.0, 0.0, 128.0 / 255.0, 1.0],
];
/// Its sparks (`+0x2138`): white quads facing the camera of `PARTICLE_SPARK06`, of a half side of
/// 15 and up to 10 more at random at each draw, added whole.
pub const BLADES_SPARK_TEXTURE: &str = "PARTICLE_SPARK06";
pub const BLADES_SPARK_HALF: (f32, f32) = (15.0, 10.0);

/// The blades of light's turn and height (`+0x20A8`, `+0x20AC`).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Blades {
    pub angle: f32,
    pub height: f32,
}

impl Blades {
    /// A run of `dt` seconds (`0x784630`): its turn on by 5 radians a second, its height up by 33
    /// a second to 100.
    pub fn update(&mut self, dt: f32) {
        self.angle = (self.angle + 5.0 * dt) % std::f32::consts::TAU;
        if self.height < 100.0 {
            self.height += 33.0 * dt;
        }
    }

    /// Its dots about its place at the radius `radius`, in its frame, the third coordinate up: 100
    /// on the ring, every 1/50 of a turn (each place twice), then each spiral's 200, from a
    /// quarter turn either side of its turn round twice, one up, one down, to its height.
    pub fn dots(&self, radius: f32) -> Vec<[f32; 3]> {
        let at = |angle: f32, height: f32| [angle.sin() * radius, angle.cos() * radius, height];
        let step = |k: u16| f32::from(k) * 0.005;
        let quarter = std::f32::consts::FRAC_PI_2;
        let turns = 4.0 * std::f32::consts::PI;
        let ring = (0..100_u16).map(|k| at(f32::from(k) * std::f32::consts::TAU / 50.0, 0.0));
        let up = (0..200_u16).map(|k| {
            at(
                step(k) * turns + self.angle + quarter,
                step(k) * self.height,
            )
        });
        let down = (0..200_u16).map(|k| {
            at(
                self.angle - step(k) * turns - quarter,
                step(k) * self.height,
            )
        });
        ring.chain(up).chain(down).collect()
    }

    /// Its two sparks about its place at the radius `radius`: a quarter turn either side of its
    /// turn, at its height.
    pub fn sparks(&self, radius: f32) -> [[f32; 3]; 2] {
        let quarter = std::f32::consts::FRAC_PI_2;
        [self.angle + quarter, self.angle - quarter]
            .map(|angle| [angle.sin() * radius, angle.cos() * radius, self.height])
    }
}

/// The look of the lightning 13, `cParticleSystem_lightningStrike` (798, its start `0x77D5C0`, its
/// run `0x77CF70` and its draw `0x77D000`; docs/re/effects.md, "The lightning"), at what it
/// strikes: three bolts rising from it out of the screen for 0.25 s ([`LightningBolt`]), a glow
/// for 0.1 s and a burst of sparks ([`lightning_sparks`]), its light 200; a hero's of
/// `FX_LIGHTSTRIKE05` in (160, 176, 255), a creature's of `FX_LIGHTSTRIKE06` in (231, 73, 255)
/// (`+0xA9`).
pub const LIGHTNING_LIGHT: f32 = 200.0;
pub const LIGHTNING_BOLTS: usize = 3;
pub const LIGHTNING_BOLTS_SHOW: f32 = 0.25;
pub const LIGHTNING_GLOW_SHOWS: f32 = 0.1;
pub const LIGHTNING_TEXTURES: [&str; 2] = ["FX_LIGHTSTRIKE05", "FX_LIGHTSTRIKE06"];
pub const LIGHTNING_COLOURS: [[f32; 4]; 2] = [
    [160.0 / 255.0, 176.0 / 255.0, 1.0, 1.0],
    [231.0 / 255.0, 73.0 / 255.0, 1.0, 1.0],
];
/// The glow: `PARTICLE_GLOW05` of a half side of 25 in its colour, added whole (the style 2).
pub const LIGHTNING_GLOW_TEXTURE: &str = "PARTICLE_GLOW05";
pub const LIGHTNING_GLOW_HALF: f32 = 25.0;
/// A bolt's segments: 20 wide and 250 high, each the next 40 times its slant along x
/// (`+0x2168`); and of the texture the strip along `u` of the height 1/8 of it.
pub const LIGHTNING_SEGMENT: (f32, f32, f32) = (20.0, 250.0, 40.0);
pub const LIGHTNING_STRIP: f32 = 0.125;

/// A bolt of the lightning: its slant in −1 to 1 (`+0x20BC`), which shifts each segment up from
/// the last by 40 times it along x, and the texture's `u` by it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LightningBolt {
    pub slant: f32,
}

impl LightningBolt {
    /// The three bolts of a lightning, of slants at random (`2 rand() / 32767 − 1`).
    pub fn three(dice: &mut impl Dice) -> [Self; LIGHTNING_BOLTS] {
        std::array::from_fn(|_| Self {
            slant: signed(dice),
        })
    }

    /// Its segment `k` from its foot, in its frame, the third coordinate up, with the texture's
    /// points: its bottom left, bottom right, top right and top left corners, its strip turned
    /// over and shifted by half its width where `flip` (a roll of `rand() & 1` at each draw).
    pub fn segment(&self, k: u16, flip: bool) -> [([f32; 3], [f32; 2]); 4] {
        let (width, height, drift) = LIGHTNING_SEGMENT;
        let half = width * 0.5;
        let (low, high) = (f32::from(k), f32::from(k) + 1.0);
        let corner =
            |step: f32, side: f32| [drift * self.slant * step + side * half, 0.0, height * step];
        let o = self.slant;
        // The top's `u` the slant, the foot's one more; across, the strip's height.
        let (u, v) = if flip {
            ((o + 0.5, o + 1.5), (LIGHTNING_STRIP, 0.0))
        } else {
            ((o, o + 1.0), (0.0, LIGHTNING_STRIP))
        };
        [
            (corner(low, -1.0), [u.1, v.1]),
            (corner(low, 1.0), [u.1, v.0]),
            (corner(high, 1.0), [u.0, v.0]),
            (corner(high, -1.0), [u.0, v.1]),
        ]
    }
}

/// The lightning's burst of sparks at its start (`0x77D5C0`, `0x764760` of the interval 0): 150
/// of `PARTICLE_SPARK06` within 10 of its place, shot up at 50 ± (40, 40, 20) and falling back at
/// a buoyancy of 150 ± 40, of a half side of 7 ± 1 shrinking by 2 a second, living 1.02 s, in its
/// colour (`colour`, the flags `0x13`: its corners' colour, added whole), turned at random.
pub fn lightning_sparks(colour: [f32; 4], dice: &mut impl Dice) -> Burst {
    let pi = std::f32::consts::PI;
    let block = Block {
        buoyancy: spread(150.0, 40.0),
        size: spread(7.0, 1.0),
        angle: spread(pi, pi),
        velocity: spread([0.0, 0.0, 50.0], [40.0, 40.0, 20.0]),
        offset: spread([0.0; 3], [10.0; 3]),
        ..Block::default()
    };
    let particles = (0..LIGHTNING_SPARKS)
        .map(|_| born(&block, 0, dice))
        .collect();
    Burst {
        texture: "PARTICLE_SPARK06",
        grid: 1,
        blend: Blend::Add,
        layer: Layer {
            life: -250.0,
            size: -2.0,
            ..Layer::default()
        },
        ramp: Ramp::new(colour, &[(colour, 256)]),
        particles,
        ground: None,
        light: 0.0,
        tinted: false,
        stream: None,
    }
}

/// The lightning's particles (`0x5A0C50`'s count for the type 798), all of its burst.
const LIGHTNING_SPARKS: usize = 150;

/// A bolt of the chain lightning 33 (docs/re/effects.md, "The chain lightning"): its segments of
/// `cParticleSystem_freeze` (799, its start `0x77DE80`, its run `0x77DAC0` and its draw
/// `0x77DB20`) along the line from its start to its end, each 30 long but the last, which the
/// executor (`0x526CAA`) lays one after the other, at most 19; and their fade, whole for 0.4 s,
/// then falling by 20 a second, so that the bolt shows for 0.45 s.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChainBolt {
    pub segments: Vec<ChainSegment>,
    pub fade: f32,
    clock: f32,
}

/// A segment of a chain lightning's bolt: its index along the bolt, its length, and its ends'
/// offsets across it (`+0x4C`, `+0x50` and `+0x58`, `+0x5C` of its event), along its frame's `y`
/// and `z`, its `x` along the bolt.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChainSegment {
    pub index: u16,
    pub length: f32,
    pub near: [f32; 2],
    pub far: [f32; 2],
}

/// A segment's step along the bolt, its segments at most, its quads' half breadth (`+0x20F0`: one
/// in its frame's `x`–`y` plane, one in its `x`–`z`, each from −50 to 50 across), the texture's
/// `u` a unit along the bolt on each quad (`+0x2108`), the texture, the first segment's glow's
/// texture and half side (the style 6), and the lights of the first and the others.
pub const CHAIN_STEP: f32 = 30.0;
const CHAIN_SEGMENTS: u16 = 19;
pub const CHAIN_HALF: f32 = 50.0;
pub const CHAIN_U: [f32; 2] = [1.0 / 300.0, 0.02];
pub const CHAIN_TEXTURE: &str = "FX_LIGHTNING01";
pub const CHAIN_GLOW_TEXTURE: &str = "PARTICLE_GLOW06";
pub const CHAIN_GLOW_HALF: f32 = 20.0;
pub const CHAIN_LIGHTS: [f32; 2] = [150.0, 100.0];

/// An offset across a segment's end (`0x63FDE0`): along `y` and `z`, each 16 times a share at
/// random less 8, the `z` rolled first.
fn chain_offset(dice: &mut impl Dice) -> [f32; 2] {
    let z = share(dice) * 16.0 - 8.0;
    let y = share(dice) * 16.0 - 8.0;
    [y, z]
}

impl ChainBolt {
    /// A bolt over `total` (`0x526CAA`): segments of 30 while any of it is left, the last of its
    /// rest rounded down; each end's offset across it the offset rolled for it times
    /// `sin(π l / total)`, `l` what is left of the bolt from it, so that the bolt bulges at its
    /// middle and none at its ends; a segment's far offset rolled anew for each, its near one its
    /// predecessor's far one.
    pub fn new(total: f32, dice: &mut impl Dice) -> Self {
        let mut near = chain_offset(dice);
        let mut far = chain_offset(dice);
        let mut segments = Vec::new();
        let mut left = total;
        let mut index = 0;
        let bulge = |l: f32| {
            if total > 0.0 {
                (std::f32::consts::PI * l / total).sin()
            } else {
                0.0
            }
        };
        while left > 0.0 && index < CHAIN_SEGMENTS {
            segments.push(ChainSegment {
                index,
                length: if left < CHAIN_STEP {
                    left.trunc()
                } else {
                    CHAIN_STEP
                },
                near: near.map(|offset| offset * bulge(left)),
                far: far.map(|offset| offset * bulge(left - CHAIN_STEP)),
            });
            near = far;
            far = chain_offset(dice);
            left -= CHAIN_STEP;
            index += 1;
        }
        Self {
            segments,
            fade: 1.0,
            clock: 0.0,
        }
    }

    /// How many segments of a bolt over `total` are laid before the first whose start's cell
    /// fails `passes`, which takes that start's distance along the bolt from its first end
    /// (`0x526EC6`, `0x5B4B60`): `None` where every one's passes and the bolt is whole, its
    /// impact made and its target struck; else the segments before it alone, the bolt ending
    /// there with no impact, no strike and no leap on (`0x5B4DC5`).
    pub fn laid(total: f32, mut passes: impl FnMut(f32) -> bool) -> Option<usize> {
        let mut left = total;
        let mut index = 0;
        while left > 0.0 && index < CHAIN_SEGMENTS {
            if !passes(CHAIN_STEP * f32::from(index)) {
                return Some(usize::from(index));
            }
            left -= CHAIN_STEP;
            index += 1;
        }
        None
    }

    /// A run of `dt` seconds (`0x77DAC0`).
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        if self.clock > 0.4 {
            self.fade = (self.fade - 20.0 * dt).max(0.0);
        }
    }

    /// Its segments' grey (`0x77DB20`): half of `⌊255 f⌋`, `f` its fade.
    pub fn grey(&self) -> f32 {
        (255.0 * self.fade).trunc() / 2.0 / 255.0
    }

    /// Whether it ended: faded out.
    pub fn done(&self) -> bool {
        self.clock > 0.4 && self.fade <= 0.0
    }
}

/// The impact of a chain lightning's bolt at its end, `cParticleSystem_freeze_impact` (872, its
/// start `0x77E630`, its run `0x77E2A0` and its draw `0x77E3A0`): a burst of 15 sparks of
/// `PARTICLE_SPARK06` at its start, within 3 of its place, of a half side of 4 ± 1, flying off
/// at up to 150 along each axis and drawn back toward its place by 150 a second, falling by
/// 50 ± 40 a second, living 0.64 s, from (127, 127, 255) to black, added whole; and a glow of the
/// half side 30 at its place, in the grey of its fade, which falls as the bolt's.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChainImpact {
    pub sparks: System,
    pub fade: f32,
    clock: f32,
}

/// The impact's sparks' texture, their pull toward its place (its layer's `+0x1C`), its glow's
/// half side, and its light times its fade (`0x77E3BD`).
pub const IMPACT_TEXTURE: &str = "PARTICLE_SPARK06";
const IMPACT_PULL: f32 = 150.0;
pub const IMPACT_GLOW_HALF: f32 = 30.0;
pub const IMPACT_LIGHT: f32 = 200.0;
/// Its sparks (`0x5A0C50`'s count for the type 872), all of its burst.
const IMPACT_SPARKS: usize = 15;

impl ChainImpact {
    pub fn new(dice: &mut impl Dice) -> Self {
        let block = Block {
            buoyancy: spread(50.0, 40.0),
            size: spread(4.0, 1.0),
            velocity: spread([0.0; 3], [150.0; 3]),
            offset: spread([0.0; 3], [3.0; 3]),
            ..Block::default()
        };
        let mut sparks = System::new(IMPACT_SPARKS);
        sparks.particles = (0..IMPACT_SPARKS).map(|_| born(&block, 0, dice)).collect();
        Self {
            sparks,
            fade: 1.0,
            clock: 0.0,
        }
    }

    /// Its sparks' layer (`+0x20AC`): the life −400 a second.
    pub fn layer() -> Layer {
        Layer {
            life: -400.0,
            ..Layer::default()
        }
    }

    /// Its sparks' ramp (`+0x2130`): the entry `k` of `(k/2, k/2, k)`, from (127, 127, 255) at
    /// their birth to black.
    pub fn ramp() -> Ramp {
        Ramp(std::array::from_fn(|k| {
            let k = f32::from(u8::try_from(k).unwrap_or(u8::MAX));
            [
                (k / 2.0).trunc() / 255.0,
                (k / 2.0).trunc() / 255.0,
                k / 255.0,
                0.0,
            ]
        }))
    }

    /// A run of `dt` seconds (`0x77E2A0`, `0x7640C0`): its sparks age, each drawn toward its place
    /// by the pull, and after 0.4 s its fade falls by 20 a second.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        self.sparks.update(dt, &[Self::layer()]);
        for spark in &mut self.sparks.particles {
            let length = spark
                .place
                .iter()
                .map(|axis| axis * axis)
                .sum::<f32>()
                .sqrt();
            if length >= 1e-7 {
                for (velocity, axis) in spark.velocity.iter_mut().zip(spark.place) {
                    *velocity -= dt * IMPACT_PULL * axis / length;
                }
            }
        }
        if self.clock > 0.4 {
            self.fade = (self.fade - 20.0 * dt).max(0.0);
        }
    }

    /// Its glow's grey: `⌊255 f⌋`, `f` its fade.
    pub fn grey(&self) -> f32 {
        (255.0 * self.fade).trunc() / 255.0
    }

    /// Whether it ended: its last spark gone (`0x7640C0`'s answer).
    pub fn done(&self) -> bool {
        self.sparks.particles.is_empty()
    }
}

/// The look of the light 20, `cParticleSystem_maglite` (817, its start `0x7850D0` and its draw
/// `0x784E90`; docs/re/effects.md, "The light"), which goes with its caster for its seconds: a
/// ball of light of the radius 55 about its place, of 21 flat slices of `PARTICLE_GLOW03`
/// ([`maglite_slices`]), each of (175, 175, 255) at an alpha of 24, added by its alpha; its light
/// at night the spell's second value at its level.
pub const MAGLITE_TEXTURE: &str = "PARTICLE_GLOW03";
pub const MAGLITE_COLOUR: [f32; 4] = [175.0 / 255.0, 175.0 / 255.0, 1.0, 24.0 / 255.0];

/// The light's slices: at the heights `2.5 (k − 10)` for `k` of 0 to 20 about its place, each of
/// the half side `√(55² − h²)`.
pub fn maglite_slices() -> impl Iterator<Item = (f32, f32)> {
    (0..21_u8).map(|k| {
        let height = (f32::from(k) - 10.0) * 2.5;
        (height, (3_025.0 - height * height).sqrt())
    })
}

/// The look of a soul of the Wood Elf's lost souls 41, `cParticleSystem_lostsouls` (850, its
/// start `0x79D310`, its run `0x79CEB0` and its draw `0x79CFB0`; docs/re/effects.md, "The lost
/// souls"), which goes with its object for its seconds: green dots of `PARTICLE_DOTS01` left
/// behind it from a point that wobbles about its place ([`soul_wobble`]), one every 0.01 s, of a
/// half side of 7 shrinking by 4 a second and spinning at 6 radians a second, fading out over
/// 0.64 s, added by their alpha (the flags `0xD`); and a glow beating once a second at that point
/// ([`soul_glow`]). Its seconds over, it makes no more and ends with its last dot.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LostSoul {
    pub system: System,
    seconds: f32,
    out: bool,
    colour: [f32; 3],
}

/// The dryad ghost (1162, `cParticleSystem_dryad_ghost`, its start `0x7BF3A0`, its run `0x7BF1E0`
/// and its draw `0x7BF2C0`; docs/re/effects.md, "The dryad ghost"), which a sector's fill makes
/// for its dummy 1249 (`0x480D40`): a lost soul's look with blue dots ([`LostSoul::dryad_ghost`]),
/// which flies at 120 a second (`+0x98`), turning by 3 radians a second at most (`+0xE0`), at the
/// nearest creature hostile to its dummy within a squared 100,000 (`0x600570`), at its bone 3
/// (`Bip01 Neck`), else hovers 10 over its place (`0x5A7F28`); once a second it strikes every such
/// creature within its size and theirs (`0x5B17AB`), and it loops `HELF_AHNEN_LOOP` (2058).
pub const DRYAD_GHOST: u32 = 1162;
pub const DRYAD_GHOST_DUMMY: u32 = 1249;
pub const DRYAD_GHOST_SPEED: f32 = 120.0;
pub const DRYAD_GHOST_TURN: f32 = 3.0;
pub const DRYAD_GHOST_LOOKS: f32 = 316.2;
pub const DRYAD_GHOST_HOVER: f32 = 10.0;
pub const DRYAD_GHOST_SIZE: f32 = 50.0;
pub const DRYAD_GHOST_BEAT: f32 = 1.0;
pub const DRYAD_GHOST_LOOP: u32 = 2058;

/// A soul's dots' texture, their particles at most (`0x5A0C50`'s count for the type 850), and its
/// glow's texture (the style 5).
pub const SOUL_TEXTURE: &str = "PARTICLE_DOTS01";
const SOUL_COUNT: usize = 200;
pub const SOUL_GLOW_TEXTURE: &str = "PARTICLE_GLOW03";

/// A beat of a second at the clock `t` (`0x768790`, `0x768600`): from 0 up to 1 over the first
/// 0.3 s of each second, down to 0 over the rest.
pub fn beat(t: f32) -> f32 {
    let phase = t - t.floor();
    if phase < 0.3 {
        phase / 0.3
    } else {
        (1.0 - phase) / 0.7
    }
}

/// The point a soul's dots leave from and its glow lies at, about its place at its clock `t`
/// (`+0x2508`): `5 sin` of 6.58, 6.87 and 7.49 times `t` along each axis.
pub fn soul_wobble(t: f32) -> [f32; 3] {
    [6.58, 6.87, 7.49].map(|rate: f32| 5.0 * (rate * t).sin())
}

/// A soul's glow at its clock `t` (`0x79CFB0`): its half side `20 + 8 b` and its colour
/// (128, 239, 128) plus `b` times (64, 16, 64), `b` its beat ([`beat`]), added whole.
pub fn soul_glow(t: f32) -> (f32, [f32; 4]) {
    let b = beat(t);
    let c = |base: f32, more: f32| (base + more * b).round() / 255.0;
    (
        20.0 + 8.0 * b,
        [c(128.0, 64.0), c(239.0, 16.0), c(128.0, 64.0), 1.0],
    )
}

/// The look of the Daemon's choir 66 on a creature it holds, `cParticleSystem_songsfromhell`
/// (1011, its start `0x7B0200`, its run `0x7B0040` and its draw `0x7B0110`; docs/re/effects.md,
/// "The choir"), which goes with its creature for its seconds: it fades in over its first second,
/// then black wisps of `PARTICLE_GLOW01` rise from within its base of the creature's size over 6
/// along each axis of the ground, one every 0.07 s, of a half side of 6 ± 3 shrinking by 2 a
/// second, rising ever faster by 20 ± 15 a second, living 2.55 s, opaque at every life and laid
/// over by their texture's alpha (the flags 2, [`Choir::WISP`]); and five black discs under it
/// ([`Choir::discs`]). Its seconds over, it
/// makes no more and ends with its last wisp.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Choir {
    pub system: System,
    pub clock: f32,
    /// Its fade (`+0x20B0`), from 0 up to 1 over its first second.
    pub fade: f32,
    /// Its base (`+0x20AC`): its event's `+0x38`, the creature's size (`0x428CE0`), over 6.
    pub base: f32,
    seconds: f32,
}

/// The choir's texture, its wisps at most (`0x5A0C50`'s count for the type 1011), and its discs.
pub const CHOIR_TEXTURE: &str = "PARTICLE_GLOW01";
const CHOIR_COUNT: usize = 150;
const CHOIR_DISCS: u8 = 5;

/// The look of a magic bar or barrier of the scripts, `cParticleSystem_magicprison`
/// (`FX_MAGICPRISON`, 854, its start `0x79CC80`, its run `0x79C9F0` and its draw `0x79CA40`;
/// docs/re/effects.md, "The magic prison"), which stands where its record puts it until its
/// `DelNPC`: glows of `PARTICLE_GLOW03` rising within 2 of its place along the ground and up to
/// 100 above it, one every 0.05 s, of a half side of 5 ± 2 growing by 10 a second, drifting up or
/// down by up to 20 a second, living 1.275 s, from (64, 64, 128) to black, added whole (the flags
/// `0x19`); over a glow of `PARTICLE_GLOW03` on the ground ([`PRISON_GLOW_HALF`]). No light.
pub fn magic_prison() -> Fire {
    Fire {
        texture: PRISON_TEXTURE,
        layers: vec![Layer {
            life: -200.0,
            size: 10.0,
            ..Layer::default()
        }],
        blocks: vec![Block {
            buoyancy: spread(0.0, 20.0),
            size: spread(5.0, 2.0),
            offset: spread([0.0, 0.0, 50.0], [2.0, 2.0, 50.0]),
            interval: 0.05,
            ..Block::default()
        }],
        ramps: vec![prison_ramp()],
        blends: vec![Blend::Add],
        grid: 1,
        count: PRISON_COUNT,
        light: 0.0,
        tinted: false,
    }
}

/// The magic prison's ramp (`+0x20A8`): the entry `k` of `⌊64 k / 256⌋` red and green and
/// `⌊128 k / 256⌋` blue, from (63, 63, 127) at a glow's birth to black.
fn prison_ramp() -> Ramp {
    Ramp(std::array::from_fn(|k| {
        let k = f32::from(u16::try_from(k).unwrap_or(0));
        let rg = (64.0 * k / 256.0).trunc() / 255.0;
        [rg, rg, (128.0 * k / 256.0).trunc() / 255.0, 1.0]
    }))
}

/// Its texture, its glows at most (`0x5A0C50`'s count for the type 854), and its glow on the
/// ground (`0x7631E0`): a half side of 40 in (128, 128, 255), added by its alpha over the opaque
/// texture.
pub const PRISON_TEXTURE: &str = "PARTICLE_GLOW03";
const PRISON_COUNT: usize = 100;
pub const PRISON_GLOW_HALF: f32 = 40.0;
pub const PRISON_GLOW_COLOUR: [f32; 4] = [128.0 / 255.0, 128.0 / 255.0, 1.0, 1.0];
/// Its sound as it is made (`0x79CC80`): `SPELL_BANNKREIS` once, at the rate's factor 0.5.
pub const PRISON_SOUND: u32 = 2029;

/// The bubble prison's textures (`0x79C380`): its glowing ring on the ground and its cylinders'
/// blobs, white in their alpha.
pub const BUBBLE_RING: &str = "FX_RINGXGLOW";
pub const BUBBLE_BLOB: &str = "PARTICLE_BLOB01";
/// Its ring's half side and colour, flat on the ground under it, added whole (`0x79C570`'s
/// `0x7631E0`).
pub const BUBBLE_RING_HALF: f32 = 85.0;
pub const BUBBLE_RING_COLOUR: u32 = 0xFFD0_80FF;
/// Its cylinders' colour, added by their alpha, their radius, their height, their sides and their
/// count (`0x79C380`).
pub const BUBBLE_COLOUR: u32 = 0xFFA0_60FF;
pub const BUBBLE_RADIUS: f32 = 35.0;
pub const BUBBLE_HIGH: f32 = 40.0;
pub const BUBBLE_SIDES: u8 = 12;
pub const BUBBLE_CYLINDERS: usize = 10;
/// The height past which its last cylinder starts again from the ground (`0x79C490`).
const BUBBLE_RISES_TO: f32 = 150.0;

/// A side of a cylinder: its four corners in the models' frame, the foot's two and then the
/// top's, and their texture's points.
pub type BubbleSide = ([[f32; 3]; 4], [[f32; 2]; 4]);

/// The bubble prison (853, `FX_BUBBLEPRISON`, `cParticleSystem_bubbleprison`, its constructor
/// `0x79C380`, start `0x79C860`, run `0x79C490` and draw `0x79C570`; #2750), which a script's
/// `CreateObj` stands about a captive (the Daemon's quest 209's Seraphim, `buble1`): a ring of
/// [`BUBBLE_RING`] flat on the ground, and ten open cylinders of [`BUBBLE_BLOB`] about its place,
/// each turning about the upright at its own speed at its own height, its texture once around;
/// nine stand within the first 64 over the ground, and the last rises ever faster to 150 and
/// starts again from the ground. It has no particles and no light, and stands until its `DelNPC`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BubblePrison {
    turns: [f32; BUBBLE_CYLINDERS],
    speeds: [f32; BUBBLE_CYLINDERS],
    heights: [f32; BUBBLE_CYLINDERS],
}

impl BubblePrison {
    /// A prison as it starts (`0x79C860`): the cylinder `k` turned at random, turning at 3 to 10
    /// radians a second, and at most `3k` over the ground at random; then the last turned anew, 0.02
    /// over the ground and turning at 1 to 11.
    pub fn new(dice: &mut impl Dice) -> Self {
        let mut turns = [0.0; BUBBLE_CYLINDERS];
        let mut speeds = [0.0; BUBBLE_CYLINDERS];
        let mut heights = [0.0; BUBBLE_CYLINDERS];
        for (k, ((turn, speed), height)) in
            (0_u8..).zip(turns.iter_mut().zip(&mut speeds).zip(&mut heights))
        {
            *turn = share(dice) * std::f32::consts::TAU;
            *speed = share(dice) * 7.0 + 3.0;
            *height = f32::from(k) * 3.0 * share(dice);
        }
        let last = BUBBLE_CYLINDERS - 1;
        turns[last] = share(dice) * std::f32::consts::TAU;
        heights[last] = 0.02;
        speeds[last] = share(dice) * 10.0 + 1.0;
        Self {
            turns,
            speeds,
            heights,
        }
    }

    /// A run of `dt` seconds (`0x79C490`): each cylinder turns by its speed; the last rises by four
    /// times its height a second and turns faster by 3 a second, and past 150 it starts again 0.01
    /// to 0.03 over the ground, turned at random and turning at 4 to 5.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        for (turn, speed) in self.turns.iter_mut().zip(&self.speeds) {
            *turn += dt * speed;
        }
        let last = BUBBLE_CYLINDERS - 1;
        self.heights[last] *= dt * 4.0 + 1.0;
        self.speeds[last] += dt * 3.0;
        if self.heights[last] > BUBBLE_RISES_TO {
            self.heights[last] = share(dice) * 0.02 + 0.01;
            self.turns[last] = share(dice) * std::f32::consts::TAU;
            self.speeds[last] = share(dice) + 4.0;
        }
    }

    /// Its cylinders' turns and heights now.
    pub fn cylinders(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        self.turns.iter().copied().zip(self.heights.iter().copied())
    }

    /// The sides of a cylinder turned by `turn` and `height` over its place, in the models' frame
    /// (`0x79C380`'s strip of 26 points, its world matrix the turn about the upright and the
    /// height): the point `j` of its foot at `(35 sin(jπ/6 − turn), 35 cos(jπ/6 − turn))`, its
    /// top 40 higher, its texture's `u` `j/12` along it and its `v` 1 at the foot and 0 at the top.
    pub fn sides(turn: f32, height: f32) -> impl Iterator<Item = BubbleSide> {
        let point = move |j: u8, up: f32| {
            let angle = f32::from(j) * std::f32::consts::TAU / f32::from(BUBBLE_SIDES) - turn;
            [
                BUBBLE_RADIUS * angle.sin(),
                BUBBLE_RADIUS * angle.cos(),
                height + up,
            ]
        };
        let u = |j: u8| f32::from(j) / f32::from(BUBBLE_SIDES);
        (0..BUBBLE_SIDES).map(move |j| {
            (
                [
                    point(j, 0.0),
                    point(j + 1, 0.0),
                    point(j + 1, BUBBLE_HIGH),
                    point(j, BUBBLE_HIGH),
                ],
                [[u(j), 1.0], [u(j + 1), 1.0], [u(j + 1), 0.0], [u(j), 0.0]],
            )
        })
    }
}

/// The look of an object of a big demon's summoning, `cParticleSystem_bigdemonsummon`
/// (`FX_BIG_DEMON_SUMMON`, 918, its start `0x7A92E0`, its run `0x7A8C10` and its draw
/// `0x7A9060`; docs/re/effects.md, "The big demon's summoning"), which the scripts make six at
/// once about one place (the record's `0x03` its variant): its emitter goes, a turn every 4 s,
/// about a circle of the radius 285 (the variant 0) or to and fro along a side of the pentagram
/// in it (1 to 5), and leaves glows of `PARTICLE_GLOW03` where it passes for 8 s, added whole,
/// so that a burning pentagram in a circle is drawn on the ground. The circle's light is 600.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DemonSummon {
    pub system: System,
    pub variant: u8,
    /// Its emitter's share of its turn (`+0x20A8`), up by 0.25 a second.
    pub phase: f32,
    /// Its emitter's place in its frame (`+0x2508`).
    pub emitter: [f32; 3],
}

/// The summoning's texture, its glows at most (`0x5A0C50`'s count for the type 918), its circle's
/// radius, how long it emits, its circle's light and its sounds as each object is set up (the FX
/// event `0x7E`'s case, `0x5A48F0`): `BOSS_SAKKARA_DEMON_GROWL01` or `02` at even odds, at the
/// rate's factor 0.5.
pub const SUMMON_TEXTURE: &str = "PARTICLE_GLOW03";
const SUMMON_COUNT: usize = 400;
pub const SUMMON_RADIUS: f32 = 285.0;
const SUMMON_EMITS: f32 = 8.0;
pub const SUMMON_LIGHT: f32 = 600.0;
pub const SUMMON_GROWLS: [u32; 2] = [11426, 11427];

/// The pentagram's points (`0x7A8A60`): on the circle at the angles 0, 4π/5, 8π/5, 2π/5, 6π/5
/// and 0 again along its frame's `sin` and `cos`, so that each side joins two of its points.
fn summon_point(k: usize) -> [f32; 3] {
    let angle = std::f32::consts::TAU * 0.4 * f32::from(u8::try_from(k % 5).unwrap_or(0));
    [
        SUMMON_RADIUS * angle.sin(),
        SUMMON_RADIUS * angle.cos(),
        0.0,
    ]
}

impl DemonSummon {
    /// An object of the variant `variant` (`0x7A92E0`).
    pub fn new(variant: u8) -> Self {
        let mut summon = Self {
            system: System::new(SUMMON_COUNT),
            variant,
            phase: 0.0,
            emitter: [0.0; 3],
        };
        summon.emitter = summon.place();
        summon
    }

    /// Whether it draws the circle (0 and 10) rather than a side.
    fn circle(&self) -> bool {
        self.variant == 0 || self.variant == 10
    }

    /// Its light: the circle's alone.
    pub fn light(&self) -> f32 {
        if self.circle() { SUMMON_LIGHT } else { 0.0 }
    }

    /// Its layer (`+0x24B0`): the life −150 a second, the size −2.
    pub fn layer() -> Layer {
        Layer {
            life: -150.0,
            size: -2.0,
            ..Layer::default()
        }
    }

    /// Its ramp (`+0x20B0`): from black over 5 entries to (150, 150, 196) (a red (150, 100,
    /// 100) for the variants from 10), over 50 to (196, 105, 30) ((196, 38, 30)), and over 201 to
    /// black; the values out of 256, added whole.
    pub fn ramp(&self) -> Ramp {
        let c = |r: f32, g: f32, b: f32| [r / 256.0, g / 256.0, b / 256.0, 1.0];
        let (first, second) = if self.variant < 10 {
            (c(150.0, 150.0, 196.0), c(196.0, 105.0, 30.0))
        } else {
            (c(150.0, 100.0, 100.0), c(196.0, 38.0, 30.0))
        };
        let black = [0.0, 0.0, 0.0, 1.0];
        Ramp::new(black, &[(first, 5), (second, 50), (black, 201)])
    }

    /// Its block (`+0x24D0`), at its emitter: the size 10, one every 0.01 s for the circle and
    /// 0.02 s for a side, at the detail 2.
    fn block(&self) -> Block {
        Block {
            size: spread(10.0, 0.0),
            interval: if self.circle() { 0.01 } else { 0.02 },
            ..Block::default()
        }
    }

    /// Its emitter's place at its phase (`0x7A8C10`): about the circle from (285, 0) turned by a
    /// whole turn of its phase; on its side, from its point to the next over the first half of its
    /// phase and back over the second.
    fn place(&self) -> [f32; 3] {
        if self.circle() {
            let angle = self.phase * std::f32::consts::TAU;
            return [
                SUMMON_RADIUS * angle.cos(),
                SUMMON_RADIUS * angle.sin(),
                0.0,
            ];
        }
        let side = usize::from(self.variant % 10).saturating_sub(1);
        let (from, to) = (summon_point(side), summon_point(side + 1));
        let share = if self.phase < 0.5 {
            2.0 * self.phase
        } else {
            2.0 * (1.0 - self.phase)
        };
        std::array::from_fn(|k| from[k] + (to[k] - from[k]) * share)
    }

    /// A run of `dt` seconds: its glows age, its emitter goes on, and for its first 8 s it leaves
    /// glows along its way.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        self.phase += 0.25 * dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let from = self.emitter;
        self.emitter = self.place();
        if self.system.clock < SUMMON_EMITS {
            let block = self.block();
            self.system.emit_along(
                &[block],
                &layers,
                SUMMON_COUNT,
                (from, self.emitter),
                dt,
                dice,
            );
        }
    }

    /// Whether it ended: past its 8 s and no glow alive.
    pub fn done(&self) -> bool {
        self.system.clock >= SUMMON_EMITS && self.system.particles.is_empty()
    }
}

/// The variant of an element stone of the FX type `kind` (`FX_ELEMENTSTONE01` to `07`, the FX
/// event `0x36`'s variants 1 to 7 by the scripts' `CreateObj`, #2915), none for another type.
pub fn element_stone(kind: u32) -> Option<u8> {
    Some(match kind {
        827 => 1,
        828 => 2,
        829 => 3,
        830 => 4,
        841 => 5,
        939 => 6,
        768 => 7,
        _ => return None,
    })
}

/// An element stone's model and sign by its variant less 1 (`cParticleSystem_elementstone`'s
/// start, `0x7897E0`): the water's, the air's, the earth's, the fire's, the lost element's, and
/// the holy and the unholy symbols'.
pub const ELEMENT_STONE_LOOKS: [(&str, &str); 7] = [
    ("HQ_WATERELEMENT.GRN", "FX_WATER"),
    ("HQ_AIRELEMENT.GRN", "FX_AIR"),
    ("HQ_EARTHELEMENT_01.GRN", "FX_EARTH"),
    ("HQ_FIREELEMENT.GRN", "FX_FIRE"),
    ("HQ_LOSTELEMENT.GRN", "FX_VOID"),
    ("SACREDSYMBOL01_01.GRN", "FX_HOLY"),
    ("SACREDSYMBOL02_01.GRN", "FX_UNHOLY"),
];
/// The texture its model wears in place of its own (`FX_MULTITEXBASE01`, `03` for the unholy
/// symbol), its beam's, and its large and small glows' (`PARTICLE_GLOW03`, `05`).
pub const ELEMENT_STONE_TEXTURES: [&str; 5] = [
    "FX_MULTITEXBASE01",
    "FX_MULTITEXBASE03",
    "FX_LIGHTSTRIKE05",
    "PARTICLE_GLOW03",
    "PARTICLE_GLOW05",
];
/// Its model: twice the models' scale, 200 over its point.
pub const ELEMENT_STONE_SCALE: f32 = 2.0;
pub const ELEMENT_STONE_LIFT: f32 = 200.0;
/// Its signs: three upright squares of the half side 20, each tangent to a circle of the radius
/// 40 about its upright, their middles 210 up, 120° apart, of the colour (160, 160, 255), added
/// by their texture's alpha.
pub const ELEMENT_SIGN_HALF: f32 = 20.0;
pub const ELEMENT_SIGN_RADIUS: f32 = 40.0;
pub const ELEMENT_SIGN_LIFT: f32 = 210.0;
pub const ELEMENT_SIGN_COLOUR: [f32; 4] = [160.0 / 255.0, 160.0 / 255.0, 1.0, 1.0];
/// Its beam: an upright strip 10 to each side, from 118 to 200 up, which does not turn.
pub const ELEMENT_BEAM_HALF: f32 = 10.0;
pub const ELEMENT_BEAM_FOOT: f32 = 118.0;
pub const ELEMENT_BEAM_TOP: f32 = 200.0;
/// The share of the beam's texture its height shows (`0x890E94`) and the share across its width.
pub const ELEMENT_BEAM_SPAN: f32 = 0.4;
pub const ELEMENT_BEAM_ACROSS: f32 = 0.125;
/// Its glows: the large one's half side at 210 up, the small one's at least at the beam's foot.
pub const ELEMENT_GLOW_HALF: f32 = 100.0;
pub const ELEMENT_SPARK_HALF: f32 = 10.0;

/// An element stone (`cParticleSystem_elementstone`, #2915; docs/re/effects.md, "The element
/// stones"): no particle of its own; its model turning and its signs going round it at 1 radian a
/// second (`0x7892C0`), its beam's stretch and its spark's size by a roll at each frame drawn, for
/// ever.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ElementStone {
    /// The phase, in radians, below a whole turn.
    pub phase: f32,
}

impl ElementStone {
    /// The stone `dt` seconds on: its phase by 1 radian a second, a whole turn taken off it at
    /// one.
    pub fn update(&mut self, dt: f32) {
        self.phase = (self.phase + dt).rem_euclid(std::f32::consts::TAU);
    }

    /// The colours of its beam's foot, its large glow and its small glow by its `variant`
    /// (`0x78939C`): white and blue-white, the unholy symbol's (7) red.
    pub fn colours(variant: u8) -> [[f32; 4]; 3] {
        let rgb = |r: u8, g: u8, b: u8| {
            [
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                1.0,
            ]
        };
        if variant == 7 {
            [rgb(255, 64, 64), rgb(192, 128, 128), rgb(240, 64, 64)]
        } else {
            [rgb(255, 255, 255), rgb(128, 128, 192), rgb(240, 240, 240)]
        }
    }

    /// The middle of the sign `index` (0 to 2) and its facing's across, in the models' frame about
    /// the stone's point: 40 toward the viewer turned by the phase and a third of a turn a sign
    /// (`0x653790`: (x, y) to (x cos φ + y sin φ, −x sin φ + y cos φ)).
    pub fn sign(&self, index: u8) -> ([f32; 3], [f32; 2]) {
        let angle = self.phase + std::f32::consts::TAU * f32::from(index) / 3.0;
        let (sin, cos) = angle.sin_cos();
        let turn = |x: f32, y: f32| [x * cos + y * sin, -x * sin + y * cos];
        let [x, y] = turn(0.0, ELEMENT_SIGN_RADIUS);
        ([x, y, ELEMENT_SIGN_LIFT], turn(1.0, 0.0))
    }

    /// The beam's texture's `u` at its top and at its foot by a roll `r` of 0 to 1 (`0x849B40`
    /// over 32,767).
    pub fn beam_u(r: f32) -> [f32; 2] {
        [r, r + ELEMENT_BEAM_SPAN]
    }
}

/// The hell gates' FX types (#2917; docs/re/effects.md, "The hell gates"): the gate up
/// (`FX_HELLGATE_UP`), the gate down (`FX_HELLGATE_DOWN`) and the gate's head
/// (`FX_HELLGATE_HEAD`).
pub const HELLGATE_UP: u32 = 1160;
pub const HELLGATE_DOWN: u32 = 1161;
pub const HELLGATE_HEAD: u32 = 1181;

/// The gate up's textures (`0x7BDF50`): its threads' glows and its pools' quads.
pub const GATE_UP_TEXTURES: [&str; 2] = ["PARTICLE_GLOW08", "PARTICLE_GLOW03"];
/// Its threads' half sides (`+0x20A8`…) and lengths, of the detail's factor
/// ([`interval_factor`]), and the height they reach.
const THREAD_HALVES: [f32; 15] = [
    20.0, 12.0, 10.0, 6.0, 4.0, 4.0, 4.0, 4.0, 2.0, 2.0, 2.0, 2.0, 2.0, 2.0, 2.0,
];
const THREAD_LENGTHS: [f32; 15] = [
    1000.0, 800.0, 800.0, 800.0, 600.0, 600.0, 600.0, 600.0, 600.0, 600.0, 600.0, 600.0, 600.0,
    600.0, 600.0,
];
pub const THREAD_HEIGHT: f32 = 300.0;
/// A pool's half side for a thread's half side, and its colour (`0xFFA0A0FF`).
const POOL_SIZE: f32 = 4.5;
pub const GATE_POOL_COLOUR: [f32; 4] = [160.0 / 255.0, 160.0 / 255.0, 1.0, 1.0];
/// The gate up's fade a second once signalled (`0x7BDFF0`).
const GATE_UP_FADING: f32 = 0.07;

/// A thread of light of the gate up (`0x7BE3A0`): its glows' half side, its length that sets how
/// many glows it draws, its foot's offset, its three rates `A`, `B`, `C`, and its ten waves along
/// each of x and y, each an amplitude, a frequency along the height and a speed.
#[derive(Clone, Debug, PartialEq)]
pub struct GateThread {
    pub half: f32,
    pub length: f32,
    pub foot: [f32; 2],
    pub rates: [f32; 3],
    pub waves: [[[f32; 3]; 10]; 2],
}

/// A glow of a thread: its place in the models' frame about the gate's point and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateGlow {
    pub place: [f32; 3],
    pub colour: [f32; 4],
}

/// The gate up (`cParticleSystem_hellgate_up`): fifteen threads of light swaying over its point,
/// its clock, and its fade once the scripts signal it (`+0x305C`), which ends it at 0.
#[derive(Clone, Debug, PartialEq)]
pub struct HellgateUp {
    pub threads: Vec<GateThread>,
    pub clock: f32,
    pub fade: f32,
    pub signalled: bool,
}

impl HellgateUp {
    /// The gate at its start (`0x7BE3A0`), of the detail's factor `factor`: each thread's foot
    /// within 50 of its point at random, its rates and its waves rolled.
    pub fn new(factor: f32, dice: &mut impl Dice) -> Self {
        let threads = THREAD_HALVES
            .iter()
            .zip(THREAD_LENGTHS)
            .map(|(&half, length)| {
                let angle = std::f32::consts::TAU * unit(dice);
                let radius = 50.0 * unit(dice);
                let rates = [
                    0.8 + 0.2 * unit(dice),
                    0.02 + 0.0467 * unit(dice),
                    2.2 + 2.5 * unit(dice),
                ];
                let waves = [(); 2].map(|()| {
                    [(); 10].map(|()| {
                        [
                            5.0 + 3.0 * unit(dice),
                            0.006_67 + 0.0333 * unit(dice),
                            0.2 + 2.5 * unit(dice),
                        ]
                    })
                });
                GateThread {
                    half,
                    length: factor * length,
                    foot: [radius * angle.cos(), radius * angle.sin()],
                    rates,
                    waves,
                }
            })
            .collect();
        Self {
            threads,
            clock: 0.0,
            fade: 1.0,
            signalled: false,
        }
    }

    /// The gate `dt` seconds on (`0x7BDFF0`): its clock, and once signalled its fade falling by
    /// 0.07 a second. Whether it lives: its fade above 0.
    pub fn update(&mut self, dt: f32) -> bool {
        self.clock += dt;
        if self.signalled {
            self.fade -= GATE_UP_FADING * dt;
        }
        self.fade >= 0.0
    }

    /// A thread's offset from the gate's point at the height `t` along it: its foot and the sum of
    /// its ten waves along each axis at the gate's clock.
    pub fn sway(&self, thread: &GateThread, t: f32) -> [f32; 2] {
        let tau = self.clock;
        let along = |axis: usize| {
            thread.foot[axis]
                + thread.waves[axis]
                    .iter()
                    .map(|[amplitude, frequency, speed]| {
                        amplitude * (frequency * t - speed * tau).sin()
                    })
                    .sum::<f32>()
        };
        [along(0), along(1)]
    }

    /// Whether a thread shows (`0x7BE060`): always before the signal; after it while
    /// `2(F − 0.5) + (sin Aτ + sin Bτ + sin Cτ)/3` holds at 0 or more, so that the threads blink
    /// out one by one as the fade falls.
    pub fn shows(&self, thread: &GateThread) -> bool {
        if !self.signalled {
            return true;
        }
        let tau = self.clock;
        let [a, b, c] = thread.rates;
        2.0 * (self.fade - 0.5) + ((a * tau).sin() + (b * tau).sin() + (c * tau).sin()) / 3.0 >= 0.0
    }

    /// A thread's glows (`0x7BE060`): `⌊L/s⌋` of them up its height, each swayed, of its colour
    /// `0.6 + 0.5·sin²(B t − C τ)` of (128, 128, 196); after the signal two dark gaps run up it,
    /// growing as the fade falls, where no glow shows.
    pub fn glows(&self, thread: &GateThread) -> Vec<GateGlow> {
        let tau = self.clock;
        let [a, b, c] = thread.rates;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a count of glows of 0 to some thousands, rounded down"
        )]
        let count = (thread.length / thread.half).floor().clamp(0.0, 60_000.0) as u16;
        let gaps = self.signalled.then(|| {
            let open = 1.0 - self.fade;
            [(50.0, 160.0), (133.0, 114.0)].map(|(speed, width): (f32, f32)| {
                let from = (speed * c * tau).rem_euclid(THREAD_HEIGHT);
                (from, from + width * a * open)
            })
        });
        let mut glows = Vec::new();
        for k in 0..count {
            let t = THREAD_HEIGHT * f32::from(k) / f32::from(count);
            if gaps.is_some_and(|gaps| gaps.iter().any(|&(from, to)| from < t && t < to)) {
                continue;
            }
            let [x, y] = self.sway(thread, t);
            let q = 0.6 + 0.5 * (b * t - c * tau).sin().powi(2);
            let red = (128.0 * q).floor() / 255.0;
            glows.push(GateGlow {
                place: [x, y, t],
                colour: [red, red, (196.0 * q).floor() / 255.0, 1.0],
            });
        }
        glows
    }

    /// A thread's pool of light on the ground under its foot: its centre and its half side.
    pub fn pool(&self, thread: &GateThread) -> ([f32; 3], f32) {
        let [x, y] = self.sway(thread, 0.0);
        ([x, y, 0.0], POOL_SIZE * thread.half)
    }
}

/// The gate down's texture (`0x7BEA70`), its grid of 2 × 2, its particles, and how fast its
/// sparks' turn grows, a second each second (`+0x20EC`, `+0x20F0`).
pub const GATE_DOWN_TEXTURE: &str = "particle_multi03";
pub const GATE_DOWN_GRID: u8 = 2;
const GATE_DOWN_COUNT: usize = 999;
const GATE_DOWN_SPIN_GROWTH: f32 = 2.5;

/// The gate down (`cParticleSystem_hellgate_down`): rings of sparks laid flat on the ground at its
/// point, spinning ever faster as they shrink, red laid over by their alpha four times in five,
/// yellow added the fifth; it never ends of itself, and loops the tentacles' sound
/// ([`GATE_DOWN_LOOP`]).
#[derive(Clone, Debug, PartialEq)]
pub struct HellgateDown {
    pub system: System,
}

/// The gate down's loop, `DEMON_TENTAKEL_LOOP` (`0x7BEBF0`).
pub const GATE_DOWN_LOOP: u32 = 2123;

impl Default for HellgateDown {
    fn default() -> Self {
        Self {
            system: System::new(GATE_DOWN_COUNT),
        }
    }
}

impl HellgateDown {
    /// Its two layers (`+0x20AC`, `+0x20CC`): the life −50 and the size −35 a second.
    pub fn layers() -> [Layer; 2] {
        [Layer {
            life: -50.0,
            size: -35.0,
            ..Layer::default()
        }; 2]
    }

    /// Its two blocks (`+0x20F4`, `+0x2158`): falling, the buoyancy 4; the size 140 ± 15; any
    /// angle, turning at 0.5 ± 0.15 a second; at its point; each of its layer's frame; one every
    /// 0.005 s at the detail 2.
    pub fn blocks() -> [Block; 2] {
        [Block {
            buoyancy: spread(4.0, 0.0),
            size: spread(140.0, 15.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            spin: spread(0.5, 0.15),
            interval: 0.005,
            frames: FRAME_OF_LAYER,
            ..Block::default()
        }; 2]
    }

    /// Its ramps (`0x763F50` at `+0x21BC` and `+0x25BC`): the layer 0's red pulsing dark and
    /// bright toward black, the layer 1's yellow fading in and darkening.
    pub fn ramps() -> [Ramp; 2] {
        let c = |r: f32, g: f32, b: f32, a: f32| [r / 255.0, g / 255.0, b / 255.0, a / 255.0];
        [
            Ramp::new(
                c(254.0, 9.0, 9.0, 89.0),
                &[
                    (c(99.0, 4.0, 4.0, 254.0), 80),
                    (c(199.0, 9.0, 9.0, 239.0), 50),
                    (c(49.0, 4.0, 4.0, 229.0), 50),
                    (c(0.0, 0.0, 0.0, 139.0), 76),
                ],
            ),
            Ramp::new(
                c(249.0, 208.0, 80.0, 0.0),
                &[
                    (c(249.0, 208.0, 80.0, 254.0), 20),
                    (c(219.0, 179.0, 64.0, 239.0), 160),
                    (c(79.0, 44.0, 14.0, 139.0), 76),
                ],
            ),
        ]
    }

    /// How its layers are drawn: the red laid over by its alpha, the yellow added.
    pub const BLENDS: [Blend; 2] = [Blend::Over, Blend::Add];

    /// The gate `dt` seconds on (`0x7BEB00`): its sparks aged, each one's turn growing by 2.5 a
    /// second each second (`0x764330`), and new ones emitted.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = Self::layers();
        self.system.update(dt, &layers);
        for particle in &mut self.system.particles {
            particle.spin += GATE_DOWN_SPIN_GROWTH * dt;
        }
        self.system
            .emit(&Self::blocks(), &layers, GATE_DOWN_COUNT, dice);
    }
}

/// The gate's head's textures (`0x7C6CA0`, `0x762E10`'s styles 3 and 9): its smoke's, of a grid
/// of 2 × 2, and its eyes' large and small glows'.
pub const GATE_HEAD_TEXTURES: [&str; 3] =
    ["PARTICLE_SMOKE03", "PARTICLE_GLOW01", "PARTICLE_GLOW08"];
pub const GATE_HEAD_GRID: u8 = 2;
const GATE_HEAD_COUNT: usize = 250;
/// Its two eyes' places about its point (`0xC2100000`…), and their pulse's rate a second.
const GATE_EYES: [[f32; 3]; 2] = [[-36.0, -257.0, 60.0], [57.0, -207.0, 60.0]];
const GATE_EYE_RATE: f32 = 0.945;
/// Its fade's fall at each run for each second of its clock once signalled (`0x7C6D5F`).
const GATE_HEAD_FADING: f32 = 0.25;

/// An eye of the gate's head (`0x7C6E00`): its place about the head's point, its large glow's
/// half side and colour, and its small glow's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateEye {
    pub place: [f32; 3],
    pub large: (f32, [f32; 4]),
    pub small: (f32, [f32; 4]),
}

/// The gate's head (`cParticleSystem_hellgate_head`): pale red smoke drifting before two pulsing
/// red eyes, its clock, and its fade once the scripts signal it.
#[derive(Clone, Debug, PartialEq)]
pub struct HellgateHead {
    pub system: System,
    pub clock: f32,
    pub fade: f32,
    pub signalled: bool,
}

impl Default for HellgateHead {
    fn default() -> Self {
        Self {
            system: System::new(GATE_HEAD_COUNT),
            clock: 0.0,
            fade: 1.0,
            signalled: false,
        }
    }
}

impl HellgateHead {
    /// Its layer (`+0x24B0`): the life −65 and the size +12 a second.
    pub fn layers() -> [Layer; 1] {
        [Layer {
            life: -65.0,
            size: 12.0,
            ..Layer::default()
        }]
    }

    /// Its block (`+0x24D0`): rising ever faster, the buoyancy −30; the size 25 ± 6; any angle,
    /// turning at 0 ± 1 a second; drifting toward the viewer and to the left; from a point before
    /// the eyes; a frame of four at random; one every 0.06 s at the detail 2.
    pub fn blocks() -> [Block; 1] {
        [Block {
            buoyancy: spread(-30.0, 0.0),
            size: spread(25.0, 6.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            spin: spread(0.0, 1.0),
            velocity: spread([-30.0, 60.0, 0.0], [6.0; 3]),
            offset: spread([-22.0, -113.0, 30.0], [5.0; 3]),
            interval: 0.06,
            frames: 4,
            ..Block::default()
        }]
    }

    /// Its ramp (`+0x20AC`): a pale red, its alpha up to 49 over 20 entries, held over 30, and
    /// gone over 206.
    pub fn ramp() -> Ramp {
        let red = |a: f32| [254.0 / 255.0, 99.0 / 255.0, 99.0 / 255.0, a / 255.0];
        Ramp::new(
            red(0.0),
            &[(red(49.0), 20), (red(49.0), 30), (red(0.0), 206)],
        )
    }

    /// The head `dt` seconds on (`0x7C6D30`): its clock; before the signal its smoke aged and
    /// emitted (the original's emission while the fade holds above 0.75, which it always does
    /// before the signal); after it the smoke stands, and its fade falls by a quarter of its whole
    /// clock at each run, not of the frame's time, so that a head signalled after 4 s goes at
    /// once. Whether it lives: its fade at 0 or above.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) -> bool {
        self.clock += dt;
        if self.signalled {
            self.fade -= GATE_HEAD_FADING * self.clock;
            return self.fade >= 0.0;
        }
        let layers = Self::layers();
        self.system.update(dt, &layers);
        self.system
            .emit(&Self::blocks(), &layers, GATE_HEAD_COUNT, dice);
        true
    }

    /// Its two eyes at its clock (`0x7C6E00`): each a large glow of the half side
    /// `80·(1 + 0.2 sin 0.945τ)` and a small one of 17, both by the fade, in reds brightening by
    /// the beat of `0.945τ` (`0x768600`).
    pub fn eyes(&self) -> [GateEye; 2] {
        let phase = GATE_EYE_RATE * self.clock;
        let b = beat(phase);
        let channel = |base: f32| (base + 16.0 * b).round() / 255.0;
        let large = 80.0 * (1.0 + 0.2 * phase.sin()) * self.fade;
        GATE_EYES.map(|place| GateEye {
            place,
            large: (large, [1.0, channel(48.0), channel(48.0), 1.0]),
            small: (17.0 * self.fade, [1.0, channel(112.0), channel(112.0), 1.0]),
        })
    }
}

/// The forge's elements' FX types, the air's first (`FX_FORGE_AIRELEM` to `FX_FORGE_LOSTELEM`,
/// 911 to 915): an element's variant is its type less 911.
pub const FORGE_ELEMENTS: std::ops::RangeInclusive<u32> = 911..=915;
/// Each variant's model and its texture (`0x7A72E0`): the air's, the earth's, the water's, the
/// fire's and the lost element's.
pub const FORGE_ELEMENT_LOOKS: [(&str, &str); 5] = [
    ("HQ_AIRELEMENT.GRN", "HQ_AIRELEMENT"),
    ("HQ_EARTHELEMENT_01.GRN", "HQ_EARTHELEMENT"),
    ("HQ_WATERELEMENT.GRN", "HQ_WATERELEMENT"),
    ("HQ_FIREELEMENT.GRN", "HQ_FIREELEMENT"),
    ("HQ_LOSTELEMENT.GRN", "HQ_LOSTELEMENT"),
];
/// An element's column's, ring's and glow's textures (`+0x2878` to `+0x2880`).
pub const FORGE_TEXTURES: [&str; 3] = ["FX_FORGE01", "FX_FORGE02", "FX_FORGE03"];
/// Its column (`+0x20B8`): 31 pairs of points about a circle of the radius 20, at the angles
/// `i · 12°`, from its foot to 60 up, the texture's `u` 0.1 a pair (three times about it) and its
/// `v` from 1 at the foot to 0.1 at the top; its foot, its ring and its glow 35 over its place.
pub const FORGE_COLUMN_PAIRS: u8 = 31;
pub const FORGE_COLUMN_RADIUS: f32 = 20.0;
pub const FORGE_COLUMN_HEIGHT: f32 = 60.0;
pub const FORGE_LIFT: f32 = 35.0;
/// The half side of its ring and its glow, flat over it.
pub const FORGE_RING_HALF: f32 = 23.0;
/// How high its model floats over its place, and how far it bobs, at 1.4 radians a second.
const FORGE_MODEL_LIFT: f32 = 55.0;
const FORGE_MODEL_BOB: f32 = 5.0;
/// The air element's quake from 2 s after its fading to its beam at 10 s (`0x7A7689`).
const FORGE_QUAKE_FROM: f32 = 2.0;
const FORGE_BEAM_AFTER: f32 = 10.0;

/// What a run of an element asks: the screen's quake of its value (`cEventWeather` of the kind 7),
/// and the beam, made at the forge's middle ([`FORGE_BEAM_AT`]) as the element ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ForgeAsks {
    pub quake: Option<u32>,
    pub beam: bool,
}

/// An element of the forge's ritual, `cParticleSystem_forgeelem` (911 to 915, the FX kind `0x7B`,
/// its start `0x7A7C30`, its run `0x7A7500` and its draw `0x7A7720`; docs/re/effects.md, "The
/// forge's elements"), standing where the scripts make it: its model ([`FORGE_ELEMENT_LOOKS`])
/// floating and turning over a column of light and a ring and a glow flat under it, all added
/// but the model, which is blended by its alpha. It fades in over 2 s and stays; the scripts'
/// signal (`SetObjState`'s `0x3C`) shrinks it to a twentieth over 2.375 s and fades it over
/// 1.25 s more; then it ends, but the air element, which shakes the screen ever harder from 2 s
/// on and at 10 s asks the beam ([`ForgeBeam`]) and ends. No light, no sound of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct ForgeElement {
    pub variant: u8,
    /// Its clock (`+0x20A0`), the share of the column's sweep (`+0x20A4`), its fade (`+0x20A8`),
    /// its scale (`+0x20AC`), the air's timer (`+0x20B0`) and its state (`+0x20B6`).
    clock: f32,
    phase: f32,
    fade: f32,
    scale: f32,
    timer: f32,
    state: u8,
    signalled: bool,
    ended: bool,
}

impl ForgeElement {
    /// An element of the variant `variant` as it is made (`0x7A7C30`).
    pub fn new(variant: u8) -> Self {
        Self {
            variant,
            clock: 0.0,
            phase: 0.0,
            fade: 0.0,
            scale: 1.0,
            timer: 0.0,
            state: 0,
            signalled: false,
            ended: false,
        }
    }

    /// The scripts' signal (the FX event's `+0x3C` 1, `0x5A4E17`: the system's word `+0x74` 8),
    /// which the next run takes.
    pub fn signal(&mut self) {
        self.signalled = true;
    }

    /// A run of `dt` seconds (`0x7A7500`): its clock goes on and its column's sweep back by half a
    /// turn a second; it fades in by 0.5 a second to 1 (the state 0, then 1, where it waits);
    /// shrinks by 0.4 a second to 0.05 (2), fades out by 0.8 a second (3); then (4) ends, or as the
    /// air counts its timer, past 2 s quakes the screen by `⌊6(t − 2)⌋` at every run and past 10 s
    /// asks the beam and ends. A signal then puts it to shrinking, whatever its state.
    pub fn update(&mut self, dt: f32) -> ForgeAsks {
        let mut asks = ForgeAsks::default();
        if self.ended {
            return asks;
        }
        self.clock += dt;
        self.phase = (self.phase - 0.5 * dt).rem_euclid(1.0);
        match self.state {
            0 => {
                self.fade += 0.5 * dt;
                if self.fade >= 1.0 {
                    self.fade = 1.0;
                    self.state = 1;
                }
            }
            2 => {
                self.scale -= 0.4 * dt;
                if self.scale <= 0.05 {
                    self.scale = 0.05;
                    self.state = 3;
                }
            }
            3 => {
                self.fade -= 0.8 * dt;
                if self.fade <= 0.0 {
                    self.fade = 0.0;
                    self.state = 4;
                }
            }
            4 if self.variant == 0 => {
                self.timer += dt;
                if self.timer > FORGE_QUAKE_FROM {
                    let value = (6.0 * (self.timer - FORGE_QUAKE_FROM)).floor();
                    asks.quake = Some(forge_whole(value));
                }
                if self.timer > FORGE_BEAM_AFTER {
                    asks.beam = true;
                    self.ended = true;
                }
            }
            4 => self.ended = true,
            _ => {}
        }
        if std::mem::take(&mut self.signalled) {
            self.state = 2;
        }
        asks
    }

    /// Whether it is drawn: below its state 4.
    pub fn shows(&self) -> bool {
        self.state < 4 && !self.ended
    }

    /// Whether it ended, its object gone.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// Its fade and its scale.
    pub fn fade(&self) -> f32 {
        self.fade
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// The grey of its column's pair `pair`, of 1 (`0x7A7720`): from the pair `⌊31 p⌋` of its
    /// sweep's share `p` on, the pairs `j` later take `255 − 6j` of 255, a bright edge and a tail
    /// that dims around the column.
    pub fn column_grey(&self, pair: u8) -> f32 {
        let pairs = u16::from(FORGE_COLUMN_PAIRS);
        let first = forge_whole(f32::from(pairs) * self.phase).min(u32::from(pairs) - 1);
        let first = u16::try_from(first).unwrap_or(0);
        let later = (u16::from(pair) + pairs - first) % pairs;
        f32::from(255 - 6 * later) / 255.0
    }

    /// The turn of its ring about the upright: a turn in 2 s with its column's sweep, from
    /// `π − 0.1`.
    pub fn ring_turn(&self) -> f32 {
        std::f32::consts::TAU * self.phase + std::f32::consts::PI - 0.1
    }

    /// Its model's turn about the upright, 2 radians a second, and its height over its place.
    pub fn model_turn(&self) -> f32 {
        2.0 * self.clock
    }

    pub fn model_lift(&self) -> f32 {
        FORGE_MODEL_LIFT + FORGE_MODEL_BOB * (1.4 * self.clock).sin()
    }
}

/// The world position of the forge's beam (`0x5B38A0`, a constant of the air element's action
/// 1), the middle of the five elements, on the ground's height at the air element.
pub const FORGE_BEAM_AT: [f32; 2] = [335_920.0, 207_822.0];
/// The beam's textures (`0x7A7C80`): its core, its horizon, its rings and its glow.
pub const FORGE_BEAM_TEXTURES: [&str; 4] = [
    "LASERBEAMPART2",
    "FX_HORIZON",
    "PARTICLE_RING01",
    "PARTICLE_GLOW05",
];
/// Its quads, upright facing the viewer, 70 over its place: the core 25 to each side and 1000
/// up, white; the horizon 500 to each side and 50 up and down, in (240, 240, 255); and its glow's
/// half side; all of them by its pulse and its fade.
pub const FORGE_BEAM_LIFT: f32 = 70.0;
pub const FORGE_BEAM_CORE: [f32; 2] = [25.0, 1000.0];
pub const FORGE_BEAM_HORIZON: [f32; 2] = [500.0, 50.0];
pub const FORGE_BEAM_HORIZON_COLOUR: [f32; 4] = [240.0 / 255.0, 240.0 / 255.0, 1.0, 1.0];
pub const FORGE_BEAM_GLOW_HALF: f32 = 60.0;
/// Its light, and its sound as it starts (`SPELL_BIGSUMMON`, at the sample's own rate).
pub const FORGE_BEAM_LIGHT: f32 = 500.0;
pub const FORGE_BEAM_SOUND: u32 = 2089;
/// Its rings at most (`0x5A2540`), and how long it holds before it fades out.
const FORGE_BEAM_RINGS: usize = 50;
const FORGE_BEAM_HOLDS: f32 = 6.0;

/// The forge's beam, `cParticleSystem_forgebeam` (916, the FX kind `0x7C`, its start `0x7A8430`,
/// its run `0x7A7F50` and its draw `0x7A8030`; docs/re/effects.md, "The forge's elements"), which
/// the air element makes at the forge's middle as it ends: a column of light 1000 up and a
/// streak of the horizon across it, upright and facing the viewer, a glow at its foot, all
/// swelling by a tenth once a second, and rings of `PARTICLE_RING01` rising ever faster from it,
/// one every 0.5 s at the detail 2, living 0.85 s; added whole. It fades in over 0.2 s, holds to
/// 6 s and fades out over 0.2 s. Its light is 500.
#[derive(Clone, Debug, PartialEq)]
pub struct ForgeBeam {
    pub system: System,
    /// Its fade (`+0x20A8`), its state (`+0x20AC`), and whether it ended (`+0x20A4`).
    fade: f32,
    state: u8,
    ended: bool,
}

impl Default for ForgeBeam {
    fn default() -> Self {
        Self::new()
    }
}

impl ForgeBeam {
    /// A beam as it starts (`0x7A8430`).
    pub fn new() -> Self {
        Self {
            system: System::new(FORGE_BEAM_RINGS),
            fade: 0.0,
            state: 0,
            ended: false,
        }
    }

    fn layer() -> Layer {
        Layer {
            life: -300.0,
            ..Layer::default()
        }
    }

    fn block() -> Block {
        Block {
            buoyancy: spread(-1000.0, 0.0),
            size: spread(20.0, 0.0),
            offset: spread([0.0, 0.0, FORGE_BEAM_LIFT], [0.0; 3]),
            interval: 0.5,
            ..Block::default()
        }
    }

    /// A run of `dt` seconds (`0x7A7F50`): it fades in by 5 a second, holds while its clock is
    /// within 6 s, fades out by 5 a second and ends; its rings age and a new one rises at each
    /// interval.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        if self.ended {
            return;
        }
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        match self.state {
            0 => {
                self.fade += 5.0 * dt;
                if self.fade >= 1.0 {
                    self.fade = 1.0;
                    self.state = 1;
                }
            }
            1 => {
                if self.system.clock > FORGE_BEAM_HOLDS {
                    self.state = 2;
                }
            }
            _ => {
                self.fade -= 5.0 * dt;
                if self.fade <= 0.0 {
                    self.fade = 0.0;
                    self.ended = true;
                }
            }
        }
        self.system
            .emit(&[Self::block()], &layers, FORGE_BEAM_RINGS, dice);
    }

    /// Its fade.
    pub fn fade(&self) -> f32 {
        self.fade
    }

    /// Its pulse (`0x768790` of 0.95 and 0.1): 0.95 up to 1.05 over 0.3 s of each second and back.
    pub fn pulse(&self) -> f32 {
        0.95 + 0.1 * beat(self.system.clock)
    }

    /// Whether it ended.
    pub fn done(&self) -> bool {
        self.ended
    }
}

/// A small value truncated toward zero, at least 0 (`_ftol`).
fn forge_whole(value: f32) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a value of 0 to 48, its whole part, as `_ftol` takes it"
    )]
    let whole = value.clamp(0.0, 1000.0) as u32;
    whole
}

/// The look of an object of the Daemon's fear 67, `cParticleSystem_hellscream` (1012, its start
/// `0x7B0AF0`, its run `0x7B07B0` and its draw `0x7B0870`; docs/re/effects.md, "The fear"), where
/// it stands for its seconds: a glow on the ground ([`FEAR_GLOW_HALF`]), a ring spreading from
/// 10 to 100 over and over ([`HellScream::ring`]), and a column of light of camera-facing glows
/// stacked up as it fades in ([`HellScream::column`]). It fades in at 1 a second and out at 0.3
/// a second after its seconds. Its light is 350.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HellScream {
    pub clock: f32,
    /// Its fade (`+0x20AC`).
    pub fade: f32,
    /// Its ring's inner radius (`+0x20B0`).
    pub radius: f32,
    seconds: f32,
    out: bool,
}

/// The fear's glow (`+0x2138`, `PARTICLE_GLOW03`, added whole) and its colour (`0xFF8246`), its
/// ring's texture (`+0x213C`), breadth and segments, its column's texture (`+0x2134`, added by
/// its alpha), colour (`0xFFFFA266`) and glows, and its light.
pub const FEAR_GLOW_TEXTURE: &str = "PARTICLE_GLOW03";
pub const FEAR_GLOW_HALF: f32 = 60.0;
pub const FEAR_GLOW_COLOUR: [f32; 4] = [1.0, 130.0 / 255.0, 70.0 / 255.0, 1.0];
pub const FEAR_RING_TEXTURE: &str = "laserbeampart";
pub const FEAR_RING_BREADTH: f32 = 20.0;
pub const FEAR_RING_SEGMENTS: u16 = 50;
pub const FEAR_COLUMN_TEXTURE: &str = "PARTICLE_GLOW01";
pub const FEAR_COLUMN_COLOUR: [f32; 4] = [1.0, 162.0 / 255.0, 102.0 / 255.0, 1.0];
const FEAR_COLUMN_GLOWS: u8 = 32;
pub const FEAR_LIGHT: f32 = 350.0;

impl HellScream {
    /// An object of the fear for `seconds` (its record's value 0 at its level, `0x7B0AF0`).
    pub fn new(seconds: f32) -> Self {
        Self {
            clock: 0.0,
            fade: 0.0,
            radius: 10.0,
            seconds,
            out: false,
        }
    }

    /// A run of `dt` seconds (`0x7B07B0`).
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        if self.clock <= self.seconds {
            self.fade = if self.fade >= 1.0 {
                1.0
            } else {
                self.fade + dt
            };
        } else if self.fade <= 0.0 {
            self.fade = 0.0;
            self.out = true;
        } else {
            self.fade -= 0.3 * dt;
        }
        self.radius += 70.0 * dt;
        if self.radius > 100.0 {
            self.radius = 10.0;
        }
    }

    /// Its ring (`0x763530`): flat between its radius and 20 more, of (255, 162, 102) times a
    /// share that holds 1 to the radius 75 and falls to 0 at 100, each byte taken whole, added
    /// whole.
    pub fn ring(&self) -> (f32, f32, [f32; 4]) {
        let share = if self.radius < 75.0 {
            1.0
        } else {
            1.0 - (self.radius - 75.0) * 0.04
        };
        let byte = |value: f32| (value * share).trunc().max(0.0) / 255.0;
        (
            self.radius,
            self.radius + FEAR_RING_BREADTH,
            [byte(255.0), byte(162.0), byte(102.0), 1.0],
        )
    }

    /// Its column's glows (`0x7B0A0D`): the `i`-th of 32 at the height `4 i f` over its place, of
    /// the half side `1.7 sin(0.3 i + t) + 1.6 (sin(i − 3t) + 1) + 6 + f`, `t` its clock and `f`
    /// its fade.
    pub fn column(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        let (t, f) = (self.clock, self.fade);
        (0..FEAR_COLUMN_GLOWS).map(move |i| {
            let i = f32::from(i);
            (
                4.0 * i * f,
                1.7 * (0.3 * i + t).sin() + 1.6 * ((i - 3.0 * t).sin() + 1.0) + 6.0 + f,
            )
        })
    }

    /// Its object's end: its seconds over, so that it fades out.
    pub fn end(&mut self) {
        self.seconds = self.seconds.min(self.clock);
    }

    /// Whether it ended: faded out after its seconds.
    pub fn done(&self) -> bool {
        self.out
    }
}

impl Choir {
    /// A choir on a creature of the size `size` for `seconds` (`0x7B0200`).
    pub fn new(size: f32, seconds: f32) -> Self {
        Self {
            system: System::new(CHOIR_COUNT),
            clock: 0.0,
            fade: 0.0,
            base: size / 6.0,
            seconds,
        }
    }

    /// Its wisps' layer (`+0x20C4`): the life −100 a second and the size −2.
    pub fn layer() -> Layer {
        Layer {
            life: -100.0,
            size: -2.0,
            ..Layer::default()
        }
    }

    /// Its block (`+0x20E4`): the buoyancy −20 ± 15, the size 6 ± 3, within its base along each
    /// axis of the ground, one every 0.07 s at the detail 2.
    fn block(&self) -> Block {
        Block {
            buoyancy: spread(-20.0, 15.0),
            size: spread(6.0, 3.0),
            offset: spread([0.0; 3], [self.base, self.base, 0.0]),
            interval: 0.07,
            ..Block::default()
        }
    }

    /// A run of `dt` seconds (`0x7B0040`): fading in, nothing more; whole, its wisps age and,
    /// while its seconds last, it makes new ones about its place.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        self.clock += dt;
        if self.fade < 1.0 {
            self.fade += dt;
            return;
        }
        self.fade = 1.0;
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if self.clock < self.seconds {
            self.system
                .emit(&[self.block()], &layers, CHOIR_COUNT, dice);
        }
    }

    /// Its object's end: no wisp more, its seconds over.
    pub fn end(&mut self) {
        self.seconds = self.seconds.min(self.clock);
        self.fade = 1.0;
    }

    /// Its wisps' colour: black, opaque at every life, its corners' word `0xFF000000` taking the
    /// life ORed into its alpha byte unchanged (the flags 2; docs/re/effects.md, "The classes'
    /// alphas", #4278).
    pub const WISP: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

    /// Its discs (`0x7631E0`): the `k`-th of five `3 k` over its place, of the half side
    /// `(10 − k)(sin t + b) f`, `t` its clock, `b` its base and `f` its fade, black, laid over
    /// by their alpha.
    pub fn discs(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        (0..CHOIR_DISCS).map(|k| {
            let k = f32::from(k);
            (
                3.0 * k,
                (10.0 - k) * (self.clock.sin() + self.base) * self.fade,
            )
        })
    }

    /// Whether it ended: past its seconds and no wisp alive.
    pub fn done(&self) -> bool {
        self.fade >= 1.0 && self.clock >= self.seconds && self.system.particles.is_empty()
    }
}

impl LostSoul {
    /// A soul for `seconds` (its record's value 1 at its level, `0x79D310`).
    pub fn new(seconds: f32) -> Self {
        Self {
            system: System::new(SOUL_COUNT),
            seconds,
            out: false,
            colour: [60.0, 255.0, 60.0],
        }
    }

    /// A dryad ghost's look ([`DRYAD_GHOST`]): its dots (60, 60, 255) out of 256 (`0x7BF3A0`),
    /// with no seconds of its own, as long as its object lives.
    pub fn dryad_ghost() -> Self {
        Self {
            colour: [60.0, 60.0, 255.0],
            ..Self::new(f32::INFINITY)
        }
    }

    /// Its dots' layer (`+0x24B0`): the life −400 a second and the size −4.
    pub fn layer() -> Layer {
        Layer {
            life: -400.0,
            size: -4.0,
            ..Layer::default()
        }
    }

    /// Its dots' ramp (`+0x20B0`): its colour, (60, 255, 60) out of 256 a soul's, from opaque to
    /// nothing.
    pub fn ramp(&self) -> Ramp {
        let [r, g, b] = self.colour.map(|c| c / 256.0);
        let colour = |alpha: f32| [r, g, b, alpha];
        Ramp::new(colour(255.0 / 256.0), &[(colour(0.0), 256)])
    }

    /// Its block at the clock `t` (`+0x24D0`): the size 7, the angle's speed 6, from its wobbling
    /// point, one every 0.01 s at the detail 2.
    fn block(t: f32) -> Block {
        Block {
            size: spread(7.0, 0.0),
            spin: spread(6.0, 0.0),
            offset: spread(soul_wobble(t), [0.0; 3]),
            interval: 0.01,
            ..Block::default()
        }
    }

    /// A run of `dt` seconds, its place gone from `from` to `to` in the models' frame
    /// (`0x79CEB0`): its dots age, and while its seconds last it leaves new ones along its way.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if self.out {
            return;
        }
        let block = Self::block(self.system.clock);
        self.system
            .emit_along(&[block], &layers, SOUL_COUNT, (from, to), dt, dice);
        if self.system.clock > self.seconds {
            self.out = true;
        }
    }

    /// Its object's end (`+0x74` bit 1): no dot more.
    pub fn end(&mut self) {
        self.out = true;
    }

    /// Whether it ended: out and no dot alive.
    pub fn done(&self) -> bool {
        self.out && self.system.particles.is_empty()
    }
}

/// The look of the fire skin, `cParticleSystem_fireskin` (821, its start `0x78BE10`, its run
/// `0x78BB00` and its draw `0x78BBA0`; docs/re/effects.md, "The fire skin"), on its bearer for its
/// seconds: a flame every 0.01 s within 15 of its place along x and y, of a half side of 20 ± 10
/// shrinking by 50 a second, standing on its foot, living 0.73 s and playing its 4 × 4 frames
/// once over it, white coming up over its first 32 entries and going to black over the rest,
/// added by its alpha (`0x761B00`'s flags `0x89`); a hero's of `PARTICLE_FIRE02`, a creature's of
/// `PARTICLE_FIRE09` (`+0xA9`; [`FIRE_SKIN_TEXTURES`]). Its light is 200.
pub fn fire_skin(hero: bool) -> Fire {
    let white = |alpha: f32| [1.0, 1.0, 1.0, alpha];
    Fire {
        texture: FIRE_SKIN_TEXTURES[usize::from(!hero)],
        layers: vec![Layer {
            life: -350.0,
            size: -50.0,
            ..Layer::default()
        }],
        blocks: vec![Block {
            size: spread(20.0, 10.0),
            offset: spread([0.0; 3], [15.0, 15.0, 0.0]),
            interval: 0.01,
            ..Block::default()
        }],
        ramps: vec![Ramp::new(
            white(0.0),
            &[(white(1.0), 32), ([0.0, 0.0, 0.0, 1.0], 224)],
        )],
        blends: vec![Blend::Add],
        grid: 4,
        count: FIRE_SKIN_COUNT,
        light: 200.0,
        tinted: false,
    }
}

/// The fire skin's flames' textures, a hero's and a creature's, and its particles at most.
pub const FIRE_SKIN_TEXTURES: [&str; 2] = ["PARTICLE_FIRE02", "PARTICLE_FIRE09"];
const FIRE_SKIN_COUNT: usize = 100;
/// The fire skin's glow under it while it burns (`0x7631E0`): `PARTICLE_GLOW03` of a half side of
/// 60, flat on the ground and added whole, a hero's (255, 192, 1), a creature's (64, 64, 255).
pub const FIRE_SKIN_GLOW_TEXTURE: &str = "PARTICLE_GLOW03";
pub const FIRE_SKIN_GLOW_HALF: f32 = 60.0;
pub const FIRE_SKIN_GLOW_COLOURS: [[f32; 4]; 2] = [
    [1.0, 192.0 / 255.0, 1.0 / 255.0, 1.0],
    [64.0 / 255.0, 64.0 / 255.0, 1.0, 1.0],
];

/// The look of a flame of the fire spiral 11, `cParticleSystem_fireCircle` (790, its start
/// `0x775DF0`, its run `0x775A70` and its draw `0x775BC0`; docs/re/effects.md, "The fire
/// spiral"), which goes with its object about the caster's place: a flame every 0.01 s within 7
/// of its place along x and y, of a half side of 40 ± 20 shrinking by 70 a second, standing on its
/// foot, living 0.73 s and playing its 4 × 4 frames once over it, an orange (255, 178, 127) coming
/// up over its first 32 entries and holding to its death, added by its alpha (`0x761B00`'s flags
/// `0x89`), of `PARTICLE_FIRE02` (a creature's `PARTICLE_FIRE09`, `+0xA9`). Its light is 300.
pub fn fire_circle() -> Fire {
    let orange = |alpha: f32| [1.0, 0.7, 0.5, alpha];
    Fire {
        texture: FIRE_SKIN_TEXTURES[0],
        layers: vec![Layer {
            life: -350.0,
            size: -70.0,
            ..Layer::default()
        }],
        blocks: vec![Block {
            size: spread(40.0, 20.0),
            offset: spread([0.0; 3], [7.0, 7.0, 0.0]),
            interval: 0.01,
            ..Block::default()
        }],
        ramps: vec![Ramp::new(
            orange(0.0),
            &[(orange(1.0), 32), (orange(1.0), 224)],
        )],
        blends: vec![Blend::Add],
        grid: 4,
        count: FIRE_CIRCLE_COUNT,
        light: 300.0,
        tinted: false,
    }
}

/// The fire spiral's flame's particles at most (`0x5A0C50`'s count for the type 790).
const FIRE_CIRCLE_COUNT: usize = 100;

/// The look of the purgatory 23, `cParticleSystem_hellFire` (820, its start `0x776860`, its run
/// `0x7762D0` and its draw `0x776390`; docs/re/effects.md, "The purgatory"), which goes with its
/// object for its seconds: its flames as the fire spiral's ([`fire_circle`]) but within 25 of its
/// place, a creature's white of `PARTICLE_FIRE09` (`+0xA9`); and while it burns its column of light
/// ([`hellfire_column`]) and its glow on the ground ([`HELLFIRE_GLOW_HALF`]) in its colour
/// ([`HELLFIRE_COLOURS`]). Its light is 200.
pub fn hellfire(hero: bool) -> Fire {
    let colour = |alpha: f32| {
        if hero {
            [1.0, 0.7, 0.5, alpha]
        } else {
            [1.0, 1.0, 1.0, alpha]
        }
    };
    Fire {
        texture: FIRE_SKIN_TEXTURES[usize::from(!hero)],
        blocks: vec![Block {
            size: spread(40.0, 20.0),
            offset: spread([0.0; 3], [25.0, 25.0, 0.0]),
            interval: 0.01,
            ..Block::default()
        }],
        ramps: vec![Ramp::new(
            colour(0.0),
            &[(colour(1.0), 32), (colour(1.0), 224)],
        )],
        count: HELLFIRE_COUNT,
        light: 200.0,
        ..fire_circle()
    }
}

/// The purgatory's particles at most (`0x5A0C50`'s count for the type 820).
const HELLFIRE_COUNT: usize = 100;
/// The purgatory's colour (`+0x24C0`), its column's and its glow's: a hero's (255, 192, 1), a
/// creature's (64, 64, 255).
pub const HELLFIRE_COLOURS: [[f32; 3]; 2] = [
    [1.0, 192.0 / 255.0, 1.0 / 255.0],
    [64.0 / 255.0, 64.0 / 255.0, 1.0],
];
/// Its glow (`0x7631E0`): `PARTICLE_GLOW03` of a half side of 75, flat on the ground, added whole.
pub const HELLFIRE_GLOW_TEXTURE: &str = "PARTICLE_GLOW03";
pub const HELLFIRE_GLOW_HALF: f32 = 75.0;

/// The purgatory's column of light (`+0x254C`, `+0x288C`; [`Column`]), of no texture, added by its
/// alpha (`SRCALPHA`, `ONE`) with no faces culled: a cylinder of 12 segments of the radius 7 and the
/// height 200, and its bands from 7 out to 17.5; all in its colour, of the alphas 160 at the
/// cylinder's foot and 128 at the bands', fading to nothing at their tops.
pub fn hellfire_column(hero: bool) -> Column {
    let colour = HELLFIRE_COLOURS[usize::from(!hero)];
    Column {
        radius: 7.0,
        height: 200.0,
        segments: 12,
        band: 17.5,
        foot: colour,
        top: colour,
        alphas: [160.0, 128.0],
        tops: [0.0, 0.0],
    }
}

/// The look of a meteor of the hail of meteors 26, `cParticleSystem_meteor` (823, its start
/// `0x786EF0`, its run `0x7866C0` and its draw `0x786AC0`; docs/re/effects.md, "The hail of
/// meteors"), at the place where it lands: after its wait its head falls from (−100, 0, 500) of
/// its frame at (160, 0, −800) a second, its rock ([`METEOR_MODEL`] in [`METEOR_TEXTURE`],
/// [`METEOR_SCALE`] times its size, turned at random) and a glow ([`METEOR_GLOW_HALF`]) at it,
/// leaving fire and smoke behind it; at the ground a quake of [`METEOR_QUAKE`] and a burst of 10
/// of them at its place, and its crater ([`METEOR_CRATERS`]) under them, which lies 15 s after
/// they are gone and fades over 3. No light.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Meteor {
    pub system: System,
    pub phase: MeteorPhase,
    /// Its head's place in its frame (the blocks' offset, `+0x2924`).
    pub head: [f32; 3],
    /// Its rock's two angles (`+0x29B8`, `+0x29BC`), a whole turn at random each.
    pub turns: [f32; 2],
    /// Its crater's texture by the constructor's coin ([`METEOR_CRATERS`]).
    pub crater: usize,
}

/// A meteor's phase (`+0x29B4`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum MeteorPhase {
    /// Before it falls, its seconds left (its event's `+0x38` in milliseconds).
    Waiting(f32),
    Falling,
    /// Landed, its fire and smoke burning out.
    Burning,
    /// Its crater lying, its seconds left.
    Lying(f32),
    /// Its crater fading, its seconds left.
    Fading(f32),
    Done,
}

/// The meteor's rock, its texture and its scale (`0x6539D0` of 4), its particles' texture, its
/// craters' textures (`FX_KRATER02` where the coin is even), its crater's half side, its glow's
/// texture (the style 5), half side and colour (`0xFFB0750A`), and its quake.
pub const METEOR_MODEL: &str = "GIBS01.GRN";
pub const METEOR_TEXTURE: &str = "C_LAVA00";
pub const METEOR_SCALE: f32 = 4.0;
pub const METEOR_PARTICLES: &str = "PARTICLE_SMOKE04";
pub const METEOR_CRATERS: [&str; 2] = ["FX_KRATER02", "FX_KRATER01"];
pub const METEOR_CRATER_HALF: f32 = 50.0;
pub const METEOR_GLOW_TEXTURE: &str = "PARTICLE_GLOW03";
pub const METEOR_GLOW_HALF: f32 = 30.0;
pub const METEOR_GLOW_COLOUR: [f32; 4] = [176.0 / 255.0, 117.0 / 255.0, 10.0 / 255.0, 1.0];
pub const METEOR_QUAKE: u32 = 30;
/// Its particles at most (`0x5A0C50`'s count for the type 823).
const METEOR_COUNT: usize = 700;
/// Its head's start and velocity, how long its crater lies at the detail 2 (15 over the detail's
/// factor) and fades, and its burst's particles (the blocks' `+0x5C`).
const METEOR_FROM: [f32; 3] = [-100.0, 0.0, 500.0];
const METEOR_VELOCITY: [f32; 3] = [160.0, 0.0, -800.0];
const METEOR_LIES: f32 = 15.0;
const METEOR_FADES: f32 = 3.0;
const METEOR_BURST: usize = 10;

impl Meteor {
    /// A meteor that falls after `wait` seconds (`0x786EF0`); its crater's coin is rolled first, as
    /// its constructor rolls it (`0x786390`), then its rock's angles.
    pub fn new(wait: f32, dice: &mut impl Dice) -> Self {
        let crater = usize::from(dice.below(2) == 1);
        let turns = [
            share(dice) * std::f32::consts::TAU,
            share(dice) * std::f32::consts::TAU,
        ];
        Self {
            system: System::new(METEOR_COUNT),
            phase: MeteorPhase::Waiting(wait),
            head: METEOR_FROM,
            turns,
            crater,
        }
    }

    /// Its two layers (`+0x28AC`): the fire's, of the life −400 a second and the size −5, and the
    /// smoke's, of the life −150 and the size +8.
    pub fn layers() -> [Layer; 2] {
        [
            Layer {
                life: -400.0,
                size: -5.0,
                ..Layer::default()
            },
            Layer {
                life: -150.0,
                size: 8.0,
                ..Layer::default()
            },
        ]
    }

    /// Its ramps (`+0x20AC`, `+0x24AC`): the fire's from a grey of 86 to (134, 116, 20) at an
    /// alpha of 134 over 14 entries, to (233, 128, 47) at 152 over 13, to (152, 83, 31) at 230
    /// over 60, to nothing over 107 and 62; the smoke's from a grey of 43 to (120, 128, 128) over
    /// 24, to a grey of 60 at 203 over 44, to nothing over 188; both from an alpha of 255.
    pub fn ramps() -> [Ramp; 2] {
        let c = |r: f32, g: f32, b: f32, a: f32| [r / 256.0, g / 256.0, b / 256.0, a / 256.0];
        let none = [0.0; 4];
        [
            Ramp::new(
                c(86.0, 86.0, 86.0, 255.0),
                &[
                    (c(134.0, 116.0, 20.0, 134.0), 14),
                    (c(233.0, 128.0, 47.0, 152.0), 13),
                    (c(152.0, 83.0, 31.0, 230.0), 60),
                    (none, 107),
                    (none, 62),
                ],
            ),
            Ramp::new(
                c(43.0, 43.0, 43.0, 255.0),
                &[
                    (c(120.0, 128.0, 128.0, 255.0), 24),
                    (c(60.0, 60.0, 60.0, 203.0), 44),
                    (none, 188),
                ],
            ),
        ]
    }

    /// Its blocks as it falls (`+0x28EC`, `+0x2950`), at its head: the fire of the size 6 ± 1,
    /// drifting by up to 3 along each axis, and the smoke of the size 5 ± 1, its buoyancy 5 ± 10
    /// and its spin ± 3; both turned at random, one every 0.0012 s at the detail 2, the smoke one in
    /// five.
    fn falling() -> [Block; 2] {
        let pi = std::f32::consts::PI;
        [
            Block {
                size: spread(6.0, 1.0),
                angle: spread(pi, pi),
                velocity: spread([0.0; 3], [3.0; 3]),
                interval: 0.0012,
                ..Block::default()
            },
            Block {
                buoyancy: spread(5.0, 10.0),
                size: spread(5.0, 1.0),
                angle: spread(pi, pi),
                spin: spread(0.0, 3.0),
                interval: 0.0012,
                ..Block::default()
            },
        ]
    }

    /// Its blocks as it lands (`0x7867E5`), at its place: the fire of the size 15 ± 5 within 3 of
    /// it, the smoke of the size 15 ± 5 within 2, its buoyancy −5 ± 2; both flying off at
    /// (15, 15, 30) ± 5 along each axis, turned at random.
    fn burst() -> [Block; 2] {
        let pi = std::f32::consts::PI;
        let block = |offset: f32| Block {
            size: spread(15.0, 5.0),
            angle: spread(pi, pi),
            velocity: spread([15.0, 15.0, 30.0], [5.0; 3]),
            offset: spread([0.0; 3], [offset; 3]),
            ..Block::default()
        };
        [
            block(3.0),
            Block {
                buoyancy: spread(-5.0, 2.0),
                ..block(2.0)
            },
        ]
    }

    /// A run of `dt` seconds (`0x7866C0`); whether it lands in it, when its quake shakes the
    /// screen.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) -> bool {
        let layers = Self::layers();
        match self.phase {
            MeteorPhase::Waiting(left) => {
                self.phase = if left - dt <= 0.0 {
                    MeteorPhase::Falling
                } else {
                    MeteorPhase::Waiting(left - dt)
                };
                false
            }
            MeteorPhase::Falling => {
                self.system.update(dt, &layers);
                let from = self.head;
                for (axis, speed) in self.head.iter_mut().zip(METEOR_VELOCITY) {
                    *axis += speed * dt;
                }
                self.system.emit_along(
                    &Self::falling(),
                    &layers,
                    METEOR_COUNT,
                    (from, self.head),
                    dt,
                    dice,
                );
                if self.head[2] > 0.0 {
                    return false;
                }
                let blocks = Self::burst();
                for _ in 0..METEOR_BURST {
                    let layer = pick(&blocks, dice);
                    if let Some(block) = blocks.get(layer)
                        && self.system.particles.len() < METEOR_COUNT
                    {
                        self.system.particles.push(born(block, layer, dice));
                    }
                }
                self.phase = MeteorPhase::Burning;
                true
            }
            MeteorPhase::Burning => {
                self.system.update(dt, &layers);
                if self.system.particles.is_empty() {
                    self.phase = MeteorPhase::Lying(METEOR_LIES / self.system.factor());
                }
                false
            }
            MeteorPhase::Lying(left) => {
                self.phase = if left - dt <= 0.0 {
                    MeteorPhase::Fading(METEOR_FADES)
                } else {
                    MeteorPhase::Lying(left - dt)
                };
                false
            }
            MeteorPhase::Fading(left) => {
                self.phase = if left - dt <= 0.0 {
                    MeteorPhase::Done
                } else {
                    MeteorPhase::Fading(left - dt)
                };
                false
            }
            MeteorPhase::Done => false,
        }
    }

    /// Whether its rock and its glow show: while it falls.
    pub fn falling_now(&self) -> bool {
        self.phase == MeteorPhase::Falling
    }

    /// Its crater's alpha, from its landing: whole, then `⌊85 t⌋ / 255` over its last 3 s, `t`
    /// its seconds left; none before it lands or once it is gone.
    pub fn crater_alpha(&self) -> Option<f32> {
        match self.phase {
            MeteorPhase::Burning | MeteorPhase::Lying(_) => Some(1.0),
            MeteorPhase::Fading(left) => Some((85.0 * left).floor().clamp(0.0, 255.0) / 255.0),
            MeteorPhase::Waiting(_) | MeteorPhase::Falling | MeteorPhase::Done => None,
        }
    }

    /// Whether it ended: its crater faded out.
    pub fn done(&self) -> bool {
        self.phase == MeteorPhase::Done
    }
}

/// The colours of the grounds by their nature (the cell's `+0x1F` high nibble), in the
/// renderer's table at `+0x9DC8` (`0x418EF3`, read by `0x41BA00`): the dust that the gust raises
/// takes the colour of the ground its bearer stands on; the nature 0's entry is left 0, and a
/// place of no cell takes (128, 128, 128) (`0x524DDC`).
pub const GROUND_COLOURS: [u32; 16] = [
    0x0000_0000,
    0xFFEF_EFC0,
    0xFFE0_E0EF,
    0xFF30_4010,
    0xFF30_4010,
    0xFF86_9A26,
    0xFFEF_9019,
    0xFF80_8080,
    0xFFC0_C0C0,
    0xFF19_C1EF,
    0xFF19_4AEF,
    0xFF80_8080,
    0xFF80_8080,
    0xFFB5_B3B3,
    0xFFE3_752B,
    0xFFEC_CB30,
];
pub const NO_GROUND_COLOUR: u32 = 0xFF80_8080;

/// The colour of an ARGB word, its red, green, blue and alpha in 0 to 1.
pub fn argb(word: u32) -> [f32; 4] {
    let [a, r, g, b] = word.to_be_bytes().map(|byte| f32::from(byte) / 255.0);
    [r, g, b, a]
}

/// The look of the gust 28, `cParticleSystem_twister` (826, its start `0x788D90`, its run
/// `0x7888E0` and its draw `0x788B80`; docs/re/effects.md, "The gust"), on its bearer for its
/// seconds: 250 puffs of `PARTICLE_CLOUD01` circling it in the colour of the ground under it,
/// laid over by their alpha and tinted by the light at it, their column rising to 100 over its
/// first seconds, and once its seconds are over spinning faster and climbing for 2 s more.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Twister {
    pub puffs: Vec<Puff>,
    /// Its column's height (`+0x20AC`), its phase (`+0x20B4`: 0 rising, 1 standing, 2 going),
    /// its clock and its seconds, and how far it has gone in its last phase (`+0x20B0`).
    pub height: f32,
    phase: u8,
    clock: f32,
    seconds: f32,
    gone: f32,
}

/// A puff of the gust: its angle about its bearer, its radius, its share of the column's height,
/// its turn's speed a second, and its quad's angle in the screen's plane.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Puff {
    pub angle: f32,
    pub radius: f32,
    pub share: f32,
    pub spin: f32,
    pub turn: f32,
}

impl Puff {
    /// Its place about its bearer at the column's height `height`, in the systems' frame, the
    /// third coordinate up, and its quad's half side: the radius widening by 0.6 of its share,
    /// the half side `7 (2 share + 1)`.
    pub fn at(&self, height: f32) -> ([f32; 3], f32) {
        let radius = (self.share * 0.6 + 1.0) * self.radius;
        (
            [
                self.angle.cos() * radius,
                self.angle.sin() * radius,
                height * self.share,
            ],
            (self.share * 2.0 + 1.0) * 7.0,
        )
    }
}

/// The gust's puffs (`0x5A0C50`'s count for the type 826).
const TWISTER_PUFFS: usize = 250;

impl Twister {
    /// A gust of `seconds`, its puffs rolled at its first run: their angles of a whole turn,
    /// their radii 30 to 35, their shares the cube of a roll of 0 to 1, their speeds 0.3 to 4
    /// radians a second.
    pub fn new(seconds: f32, dice: &mut impl Dice) -> Self {
        let roll = |dice: &mut _| (signed(dice) + 1.0) * 0.5;
        let tau = std::f32::consts::TAU;
        let puffs = (0..TWISTER_PUFFS)
            .map(|_| {
                let angle = roll(dice) * tau;
                let radius = roll(dice) * 5.0 + 30.0;
                let share = roll(dice).powi(3);
                let spin = roll(dice) * 3.7 + 0.3;
                let turn = roll(dice) * tau;
                Puff {
                    angle,
                    radius,
                    share,
                    spin,
                    turn,
                }
            })
            .collect();
        Self {
            puffs,
            height: 0.0,
            phase: 0,
            clock: 0.0,
            seconds,
            gone: 1.0,
        }
    }

    /// A run of `dt` seconds (`0x7888E0`): each puff on about its bearer by its speed, faster by
    /// 6 a second once it goes; its column rising at 30 a second to 100, standing to its
    /// seconds, then climbing at 50 a second for 2 s.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        let tau = std::f32::consts::TAU;
        for puff in &mut self.puffs {
            puff.angle += dt * puff.spin;
            if puff.angle > tau {
                puff.angle -= tau;
            }
            if self.phase == 2 {
                puff.spin += dt * 6.0;
            }
        }
        match self.phase {
            0 => {
                self.height += dt * 30.0;
                if self.height > 100.0 {
                    self.height = 100.0;
                    self.phase = 1;
                }
            }
            1 if self.clock > self.seconds => self.phase = 2,
            2 => {
                self.gone += dt * 0.5;
                self.height += dt * 50.0;
            }
            _ => {}
        }
    }

    /// Whether it ended: 2 s after its seconds.
    pub fn done(&self) -> bool {
        self.gone > 2.0
    }
}

/// The look of the battle fog, `cParticleSystem_battlefog` (868, its start `0x7709F0`, its run
/// `0x770700` and its draw `0x7707D0`; docs/re/effects.md, "The battle fog"), for its seconds: a
/// puff of `PARTICLE_SMOKE03` every 0.3 s within (30, 80) of its place and 50 above it, give or
/// take 50, of a half side of 60 ± 20, turned at random and spinning by up to 0.3 radians a
/// second, a frame of the 2 × 2 at random, living 5.1 s in its ramp, laid over by its alpha and
/// tinted by the light at it; its seconds over, its puffs live out. Its ramp's start by its
/// event's variant (`+0x3C`): 1 a warm grey, 2 a cool one, else a grey of 120 at no alpha.
pub fn battle_fog(variant: u32) -> Fire {
    let c = |r: u32, g: u32, b: u32, a: u32| {
        [r, g, b, a].map(|v| f32::from(u16::try_from(v).unwrap_or(0)) / 256.0)
    };
    let start = match variant {
        1 => c(193, 183, 173, 150),
        2 => c(173, 183, 193, 150),
        _ => c(120, 120, 120, 0),
    };
    let pi = std::f32::consts::PI;
    Fire {
        texture: "PARTICLE_SMOKE03",
        layers: vec![Layer {
            life: -50.0,
            ..Layer::default()
        }],
        blocks: vec![Block {
            buoyancy: spread(0.0, 3.0),
            size: spread(60.0, 20.0),
            angle: spread(pi, pi),
            spin: spread(0.0, 0.3),
            offset: spread([0.0, 0.0, 50.0], [30.0, 80.0, 50.0]),
            interval: 0.3,
            frames: 4,
            ..Block::default()
        }],
        ramps: vec![Ramp::new(
            start,
            &[(c(193, 193, 193, 150), 64), (c(150, 150, 150, 0), 192)],
        )],
        blends: vec![Blend::Over],
        grid: 2,
        count: BATTLE_FOG_COUNT,
        light: 0.0,
        tinted: true,
    }
}

/// The battle fog's particles (`0x5A0C50`'s count for the type 868).
const BATTLE_FOG_COUNT: usize = 100;

/// The look of a rune of the banishing circle 16, `cParticleSystem_groundsymbol` (805, its start
/// `0x7825E0`, its run `0x781D60` and its draw `0x781DC0`; docs/re/effects.md, "The banishing
/// circle's runes"), standing for its seconds: its rune `runeshield<n>` facing the camera, laid
/// over by its alpha, with its two glows added over it, its first pulsing by its clock; light
/// bars of `runeshield_gradient` rising above it in a warm colour; and tiny sparks rising.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rune {
    pub sparks: System,
    seconds: f32,
}

/// A rune's quads facing the camera, in its frame's screen's right and up about its place: the
/// rune and its glows (`+0x2144`), the bar (`+0x21C4`) and the three rays (`+0x2244`, `+0x22C4`,
/// `+0x2344`), each its left, right, bottom and top, and its texture's width across.
pub const RUNE_QUAD: [f32; 4] = [-32.0, 32.0, -16.0, 16.0];
pub const RUNE_BAR: [f32; 4] = [-6.0, 6.0, 0.0, 64.0];
pub const RUNE_RAYS: [([f32; 4], f32); 3] = [
    ([-8.0, 8.0, -4.0, 48.0], 1.0),
    ([-8.0, 8.0, -4.0, 48.0], 2.0),
    ([-8.0, 8.0, -4.0, 64.0], 1.0),
];
/// The rune's light (`+0x9C`), and its sparks' colour, (128, 64, 0) added whole (the flags
/// `0x13`).
pub const RUNE_LIGHT: f32 = 50.0;
pub const RUNE_SPARK_COLOUR: [f32; 4] = [128.0 / 255.0, 64.0 / 255.0, 0.0, 1.0];
/// The rune ring's place about its caster (`0x522DE3`): the rune `i` at the angle
/// `i·π/4 + π − 0.5`, 200 off, along the world's `sin` and `cos`.
pub const RUNES_APART: f32 = std::f32::consts::FRAC_PI_4;
pub const RUNES_START: f32 = std::f32::consts::PI - 0.5;

/// A rune's colours at its clock `t` (`0x781DC0`): its first glow's grey
/// `⌊128 (sin t + 1)⌋`, its bar's `(2c, c, 0)` for `c = ⌊16 (sin t + 1) + 32⌋`, and its rays'
/// the same of `c = ⌊4 (sin t + 1) sin²(k t) + 8⌋`, `k` 2.1 for the first ray and 1.5 for the
/// others, each a share of 255.
pub fn rune_colours(t: f32) -> ([f32; 4], [f32; 4], [[f32; 4]; 3]) {
    let s = t.sin() + 1.0;
    let byte = |value: f32| value.trunc().min(255.0) / 255.0;
    let grey = byte(128.0 * s);
    let warm = |c: f32| [byte(2.0 * c.trunc()), byte(c), 0.0, 1.0];
    let ray = |k: f32| warm(4.0 * s * (k * t).sin().powi(2) + 8.0);
    (
        [grey, grey, grey, 1.0],
        warm(16.0 * s + 32.0),
        [ray(2.1), ray(1.5), ray(1.5)],
    )
}

/// Its sparks at most (`0x5A0C50`'s count for the type 805).
const RUNE_SPARKS: usize = 50;

/// The look of an object of the ring of frost 35, `cParticleSystem_circleofice` (840, its start
/// `0x78E070`, its run `0x78DC10` and its draw `0x78DD00`; docs/re/effects.md, "The ring of
/// frost"), where it stands for its seconds: for its first 1.5 s a strike of light flickering
/// down on its place ([`ICE_STRIKE_QUAD`]), its frame of eight rolled anew every 0.07 s, over a
/// glow; then a burst of sparks falling about it, and its iceberg ([`ICE_MODELS`], turned at
/// random) standing on a wider glow to its end. Its light is 150.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Iceberg {
    pub sparks: System,
    /// Its clock (`+0x20A0`).
    pub clock: f32,
    /// Its strike's frame (`+0x20B4`, 0 to 7): its texture the half of it, its half of the
    /// texture's breadth the rest ([`Iceberg::strike`]).
    pub frame: u8,
    /// Its iceberg's angle about the upright (`+0x20AC`) and its model of the four (`+0x21C4`).
    pub turn: f32,
    pub model: usize,
    seconds: f32,
    flicker: f32,
    stands: bool,
}

/// The strikes' textures (`+0x21D4`, two frames each), their quad (`+0x2144`: from −60 to 60
/// across and −40 to 400 up, the texture's `u` up it and its `v` across), the glow's texture and
/// its half sides while it strikes and while it stands, the colours of a hero's and a
/// creature's (`+0x20B8`, white and `0xFFFF4040`), the icebergs, their textures (a hero's and a
/// creature's), the sparks' texture and the light.
pub const ICE_STRIKES: [&str; 4] = [
    "FX_LIGHTSTRIKE01",
    "FX_LIGHTSTRIKE02",
    "FX_LIGHTSTRIKE03",
    "FX_LIGHTSTRIKE04",
];
pub const ICE_STRIKE_QUAD: [f32; 4] = [-60.0, 60.0, -40.0, 400.0];
pub const ICE_GLOW_TEXTURE: &str = "PARTICLE_GLOW03";
pub const ICE_GLOW_HALVES: [f32; 2] = [25.0, 50.0];
pub const ICE_COLOURS: [[f32; 4]; 2] = [[1.0; 4], [1.0, 64.0 / 255.0, 64.0 / 255.0, 1.0]];
pub const ICE_MODELS: [&str; 4] = [
    "ICEBERG01.GRN",
    "ICEBERG02.GRN",
    "ICEBERG03.GRN",
    "ICEBERG04.GRN",
];
pub const ICE_TEXTURES: [&str; 2] = ["ICEBERG", "ICEBERG2"];
pub const ICE_SPARK_TEXTURE: &str = "PARTICLE_SPARK02";
pub const ICE_LIGHT: f32 = 150.0;
/// How long it strikes, how often its strike's frame changes, and its sparks (`0x5A0C50`'s count
/// for the type 840, all of them in its burst).
const ICE_STRIKES_FOR: f32 = 1.5;
const ICE_FLICKER: f32 = 0.07;
const ICE_SPARKS: usize = 50;

impl Iceberg {
    /// An object of the ring of frost for `seconds` (`0x78D870`, `0x78E070`): its iceberg's model
    /// rolled first, as its constructor rolls it, then its angle.
    pub fn new(seconds: f32, dice: &mut impl Dice) -> Self {
        let model = usize::try_from(dice.below(4)).unwrap_or(0);
        let turn = share(dice) * std::f32::consts::TAU;
        Self {
            sparks: System::new(ICE_SPARKS),
            clock: 0.0,
            frame: 0,
            turn,
            model,
            seconds,
            flicker: 0.0,
            stands: false,
        }
    }

    /// Its sparks' layer (`+0x20BC`): the life −150 a second.
    pub fn layer() -> Layer {
        Layer {
            life: -150.0,
            ..Layer::default()
        }
    }

    /// Its sparks' ramp (`+0x21FC`): the grey of its entry, from white at their birth to black.
    pub fn ramp() -> Ramp {
        Ramp(std::array::from_fn(|k| {
            let grey = f32::from(u8::try_from(k).unwrap_or(u8::MAX)) / 255.0;
            [grey, grey, grey, 0.0]
        }))
    }

    /// Its sparks' block (`+0x20DC`): the size 10, 30 up within 30 of its place along each axis,
    /// flying at up to 10 along each, falling by 140 ± 20 a second.
    fn burst() -> Block {
        Block {
            buoyancy: spread(140.0, 20.0),
            size: spread(10.0, 0.0),
            velocity: spread([0.0; 3], [10.0; 3]),
            offset: spread([0.0, 0.0, 30.0], [30.0; 3]),
            ..Block::default()
        }
    }

    /// A run of `dt` seconds (`0x78DC10`): striking, its frame rolled anew every 0.07 s, and past
    /// 1.5 s its burst; standing, its sparks age, bouncing on the ground.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        self.clock += dt;
        if self.stands {
            self.sparks.update_over(dt, &[Self::layer()], Some(0.0));
            return;
        }
        if self.clock > ICE_STRIKES_FOR {
            let block = Self::burst();
            for _ in 0..ICE_SPARKS {
                self.sparks.particles.push(born(&block, 0, dice));
            }
            self.stands = true;
        }
        self.flicker += dt;
        if self.flicker > ICE_FLICKER {
            self.flicker -= ICE_FLICKER;
            self.frame = u8::try_from(dice.below(8)).unwrap_or(0);
        }
    }

    /// Whether it strikes yet, before its iceberg stands.
    pub fn striking(&self) -> bool {
        !self.stands
    }

    /// Its strike's texture (of [`ICE_STRIKES`]) and the texture's breadth it takes, from its
    /// left edge to its right: an even frame's from a half to nothing, an odd frame's from all of
    /// it to a half.
    pub fn strike(&self) -> (usize, [f32; 2]) {
        strike_frame(self.frame)
    }

    /// Whether it ended: standing past its seconds.
    pub fn done(&self) -> bool {
        self.stands && self.clock > self.seconds
    }
}

/// A strike of light's frame `frame` (0 to 7, `rand() & 7`): its texture of [`ICE_STRIKES`], the
/// half of it, and the texture's breadth it takes from its left edge to its right, an even
/// frame's from a half to nothing, an odd frame's from all of it to a half (the ring of frost's
/// and the light strikes' draws, `0x78DD00`, `0x770F30`).
pub fn strike_frame(frame: u8) -> (usize, [f32; 2]) {
    let texture = usize::from(frame / 2);
    if frame.is_multiple_of(2) {
        (texture, [0.5, 0.0])
    } else {
        (texture, [1.0, 0.5])
    }
}

/// The spells whose sight is a strike of light down onto their bearer's neck (docs/re/effects.md,
/// "The light strikes"): the Mage's stone skin (2, 769 `FX_SHIELDED`), his water form (4, 783
/// `FX_SUPERFLUID`), the Seraphim's crusader's strength (21, 818 `FX_CRUSADERSTRENGTH`) and the
/// Mage's quickening (27, 825 `FX_SPEEDUP`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StrikeKind {
    StoneSkin,
    WaterForm,
    Crusader,
    Quickening,
}

impl StrikeKind {
    /// Its glow's texture, of the styles 1, 2, 4 and 5 of `0x762E10`.
    pub fn glow(self) -> &'static str {
        match self {
            Self::StoneSkin => "PARTICLE_GLOW04",
            Self::WaterForm => "PARTICLE_GLOW05",
            Self::Crusader => "PARTICLE_SPARK07",
            Self::Quickening => "PARTICLE_GLOW03",
        }
    }

    /// Its strike's colour: a creature's stone skin's a light red (`+0x20B4`, `0xFF8080` where
    /// its bearer is no hero), else white.
    pub fn colour(self, creature: bool) -> [f32; 4] {
        if self == Self::StoneSkin && creature {
            [1.0, 128.0 / 255.0, 128.0 / 255.0, 1.0]
        } else {
            [1.0; 4]
        }
    }

    /// Its glow's colour: the stone skin's its strike's, the quickening's (160, 160, 255), else
    /// white.
    pub fn glow_colour(self, creature: bool) -> [f32; 4] {
        match self {
            Self::StoneSkin => self.colour(creature),
            Self::Quickening => [160.0 / 255.0, 160.0 / 255.0, 1.0, 1.0],
            Self::WaterForm | Self::Crusader => [1.0; 4],
        }
    }

    /// Whether its clock runs at its caster's cast rate: all but the crusader's strength's, at
    /// the frame's time alone.
    pub fn at_rate(self) -> bool {
        self != Self::Crusader
    }
}

/// A light strike's quad in the models' frame (from −30 to 30 across and −20 to 200 up about its
/// anchor, opaque at its foot and clear at its top, the texture's `u` up it and its `v` across),
/// its glow's half side and its height under the anchor, and its light, for its time.
pub const LIGHT_STRIKE_QUAD: [f32; 4] = [-30.0, 30.0, -20.0, 200.0];
pub const LIGHT_STRIKE_GLOW: [f32; 2] = [30.0, -2.0];
pub const LIGHT_STRIKE_LIGHT: f32 = 200.0;

/// A light strike (769, 783, 818, 825: `cParticleSystem_shielded`, `_superfluid`,
/// `_crusaderstrength` and `_speedup`, four copies of one code; their runs `0x770EA0`,
/// `0x773AB0`, `0x7853E0`, `0x7883C0` and draws `0x770F30`, `0x773B40`, `0x785480`, `0x788460`;
/// #1092): a strike of light flickering down onto its bearer's neck, its frame of eight rolled
/// anew every 0.07 s, over a glow, for 1.6 s of its clock ([`crate::spells::SHIELD_TIME`]), when
/// its spell gives its effects; no particle.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LightStrike {
    pub kind: StrikeKind,
    /// Its frame (`+0x20B0`, `+0x20AC`: 0 to 7, [`strike_frame`]).
    pub frame: u8,
    clock: f32,
    flicker: f32,
    rate: f32,
}

impl LightStrike {
    /// A strike of `kind` of the cast's rate `rate` (the FX event's `+0x20`, 1 for 100), which
    /// the crusader's strength does not take.
    pub fn new(kind: StrikeKind, rate: f32) -> Self {
        Self {
            kind,
            frame: 0,
            clock: 0.0,
            flicker: 0.0,
            rate: if kind.at_rate() { rate } else { 1.0 },
        }
    }

    /// A run of `dt` seconds: its clock at its rate, and its frame rolled anew each time its
    /// flicker, at the frame's time alone, passes 0.07 s.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        self.clock += dt * self.rate;
        self.flicker += dt;
        if self.flicker > ICE_FLICKER {
            self.flicker -= ICE_FLICKER;
            self.frame = u8::try_from(dice.below(8)).unwrap_or(0);
        }
    }

    /// Whether it ended, its clock past 1.6 s.
    pub fn done(&self) -> bool {
        self.clock > crate::spells::SHIELD_TIME
    }

    /// Its frame's texture and breadth ([`strike_frame`]).
    pub fn strike(&self) -> (usize, [f32; 2]) {
        strike_frame(self.frame)
    }
}

/// The columns of the holy shield's and the shield wall's cylinders about their bearer, a pair of
/// vertices each 12° apart and the 31st at the first's place, their radius in the models'
/// frame, and the world light of the two (`0x785860`, `0x78A8A0`; #1092; docs/re/effects.md,
/// "The holy shield, the shield wall, the mana's spring and the regeneration").
pub const SHIELD_COLUMNS: u8 = 30;
pub const SHIELD_RADIUS: f32 = 35.0;
pub const SHIELD_LIGHT: f32 = 300.0;

/// The holy shield's height, the turns of its texture about it (its `u` 0.1 a column), its
/// ground's half side, and its textures, the cylinder's then the ground's.
pub const HOLY_SHIELD_HEIGHT: f32 = 120.0;
pub const HOLY_SHIELD_U: f32 = 0.1;
pub const HOLY_SHIELD_GROUND: f32 = 41.0;
pub const HOLY_SHIELD_TEXTURES: [&str; 2] = ["FX_SHIELD", "FX_SHIELDGROUND"];

/// The greys of the holy shield's band at its columns' feet, from its head back, of 255; the
/// columns behind them dark.
const HOLY_SHIELD_BAND: [i32; 8] = [255, 223, 191, 159, 127, 95, 63, 31];
/// How fast its flash fades, in its greys a second, truncated each frame; and how fast its band
/// goes round, in turns a second.
const HOLY_SHIELD_FADE: f32 = 400.0;
const HOLY_SHIELD_TURN: f32 = 0.5;

/// The holy shield (819, `cParticleSystem_holyshield`; its start `0x785DE0`, its run
/// `0x785970`, its draw `0x785A20`): a pale blue cylinder of light about its bearer, of the
/// radius 35 and 120 high, lit only by a band of eight columns at its foot that sweeps round
/// clockwise on the screen every 2 s, over a matching arc on the ground; an arrow it turns aside
/// lights it whole for some 0.6 s; it goes at once at the end of its seconds. No particle.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HolyShield {
    clock: f32,
    seconds: f32,
    phase: f32,
    flash: i32,
}

impl HolyShield {
    /// A holy shield of `seconds`, its spell's value 0 at its level.
    pub fn new(seconds: f32) -> Self {
        Self {
            clock: 0.0,
            seconds,
            phase: 0.0,
            flash: 0,
        }
    }

    /// A run of `dt` seconds: its clock, its band's phase falling by half a turn a second and
    /// wrapping, its flash fading by `⌊400·dt⌋`.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        self.phase -= dt * HOLY_SHIELD_TURN;
        if self.phase < 0.0 {
            self.phase += 1.0;
        }
        if self.flash > 0 {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a frame's fade of a few greys, truncated as `__ftol` does"
            )]
            let fade = (HOLY_SHIELD_FADE * dt) as i32;
            self.flash = (self.flash - fade).max(0);
        }
    }

    /// An arrow turned aside: the whole cylinder lit (`+0x74`'s bit 8).
    pub fn flash(&mut self) {
        self.flash = 255;
    }

    /// Whether its seconds are over.
    pub fn done(&self) -> bool {
        self.clock > self.seconds
    }

    /// The grey, of 1, at the foot of the column pair `pair` (0 to 30): the band's from its head
    /// at `⌊31·phase⌋` back, each plus the flash, held at 1.
    pub fn foot(&self, pair: u8) -> f32 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a share of 31 below 31, truncated as `__ftol` does"
        )]
        let head = (31.0 * self.phase) as i32;
        let behind = (i32::from(pair) - head).rem_euclid(31);
        let band = usize::try_from(behind)
            .ok()
            .and_then(|behind| HOLY_SHIELD_BAND.get(behind))
            .copied()
            .unwrap_or(0);
        grey(band + self.flash)
    }

    /// The grey, of 1, at its columns' tops: its flash's.
    pub fn top(&self) -> f32 {
        grey(self.flash)
    }

    /// The angle of its ground's arc, turning with its band (`2π·phase + π − 0.1`).
    pub fn ground_angle(&self) -> f32 {
        std::f32::consts::TAU * self.phase + std::f32::consts::PI - 0.1
    }
}

/// A grey of 255 as a share, held at 1.
fn grey(value: i32) -> f32 {
    f32::from(u8::try_from(value.clamp(0, 255)).unwrap_or(255)) / 255.0
}

/// The shield wall's height, the `v` at its top, its colour (opaque (255, 128, 128)), its
/// textures (the two walls' gradients and the glows'), its glows' half side and their corners'
/// colours from (−, −) round by (−, +), (+, −) to (+, +), with their textures' points.
pub const SHIELD_WALL_HEIGHT: f32 = 70.0;
pub const SHIELD_WALL_TOP_V: f32 = 0.02;
pub const SHIELD_WALL_COLOUR: [f32; 4] = [1.0, 128.0 / 255.0, 128.0 / 255.0, 1.0];
pub const SHIELD_WALL_TEXTURES: [&str; 3] = [
    "RUNESHIELD_GRADIENT",
    "RUNESHIELD_GRADIENT2",
    "PARTICLE_GLOW01",
];
pub const SHIELD_WALL_GLOW: f32 = 10.0;
pub const SHIELD_WALL_GLOW_CORNERS: [([f32; 2], [f32; 2], [f32; 4]); 4] = [
    (
        [-1.0, -1.0],
        [0.0, 1.0],
        [1.0, 128.0 / 255.0, 128.0 / 255.0, 1.0],
    ),
    (
        [-1.0, 1.0],
        [0.0, 0.0],
        [1.0, 64.0 / 255.0, 128.0 / 255.0, 1.0],
    ),
    (
        [1.0, -1.0],
        [1.0, 1.0],
        [1.0, 128.0 / 255.0, 64.0 / 255.0, 1.0],
    ),
    (
        [1.0, 1.0],
        [1.0, 0.0],
        [1.0, 64.0 / 255.0, 64.0 / 255.0, 1.0],
    ),
];

/// How fast the shield wall is built and unbuilt, in columns a second, and how fast its flash
/// falls, a second.
const SHIELD_WALL_BUILD: f32 = 30.0;
const SHIELD_WALL_FADE: f32 = 0.75;

/// The shield wall (834, `cParticleSystem_magicshield`; its start `0x78B040`, its run
/// `0x78AAF0`, its draw `0x78AC00`): two red-tinted walls about its bearer, at the radius 35,
/// built column by column counterclockwise on the screen from the front over a second, a red
/// glow at each built column's foot; they stand bobbing between 56 and 84 high out of step with
/// each other, a spell or an arrow turned aside doubling their height at once, which falls back
/// over 1.33 s; past its seconds they are unbuilt the other way over a second. No particle.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShieldWall {
    clock: f32,
    seconds: f32,
    build: f32,
    flash: f32,
    stage: u8,
}

impl ShieldWall {
    /// A shield wall of `seconds`, its spell's value 0 at its level.
    pub fn new(seconds: f32) -> Self {
        Self {
            clock: 0.0,
            seconds,
            build: 0.0,
            flash: 0.0,
            stage: 0,
        }
    }

    /// A run of `dt` seconds: its clock; built at 30 columns a second up to 30, then held, its
    /// flash falling by 0.75 a second, until its seconds; then unbuilt at 30 a second.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        match self.stage {
            0 => {
                self.build += SHIELD_WALL_BUILD * dt;
                if self.build > f32::from(SHIELD_COLUMNS) {
                    self.build = f32::from(SHIELD_COLUMNS);
                    self.stage = 1;
                }
            }
            1 => {
                if self.clock > self.seconds {
                    self.stage = 2;
                }
                if self.flash > 0.0 {
                    self.flash -= SHIELD_WALL_FADE * dt;
                }
            }
            _ => {
                self.build = (self.build - SHIELD_WALL_BUILD * dt).max(0.0);
            }
        }
    }

    /// An arrow or a spell turned aside: the walls' height doubled (`+0x74`'s bit 8).
    pub fn flash(&mut self) {
        self.flash = 1.0;
    }

    /// Whether it is unbuilt after its seconds.
    pub fn done(&self) -> bool {
        self.stage == 2 && self.build <= 0.0
    }

    /// How many of its columns stand, from the front.
    pub fn columns(&self) -> u8 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a count of columns from 0 to 30, truncated as `__ftol` does"
        )]
        let columns = self.build as u8;
        columns.min(SHIELD_COLUMNS)
    }

    /// The scale of its glows, breathing between 1.7 and 2.3 (`2 + 0.3 cos t`).
    pub fn glow_scale(&self) -> f32 {
        2.0 + 0.3 * self.clock.cos()
    }

    /// The two walls' heights' factors, bobbing out of step, plus the flash
    /// (`1 + 0.2 cos 3t + f`, `1 + 0.2 sin 2.6t + f`).
    pub fn heights(&self) -> [f32; 2] {
        [
            1.0 + 0.2 * (3.0 * self.clock).cos() + self.flash,
            1.0 + 0.2 * (2.6 * self.clock).sin() + self.flash,
        ]
    }
}

/// The models of the Dark Elf's two wards, the arrowproof's (1045, 883) and the spellproof's
/// (1046, 870), as `npcs::model_files` names them; each carries its own texture,
/// `MAGICSHIELD2` and `MAGICSHIELD` (`0x7A0790`, `0x7A01D0`).
pub const DARK_WARD_MODELS: [&str; 2] = ["MAGICSHIELD2.GRN", "MAGICSHIELD.GRN"];
/// The wards' world light (`+0x9C`).
pub const DARK_WARD_LIGHT: f32 = 300.0;
/// How fast a ward turns about the upright and rises out of the ground or sinks back, in radians
/// a second (`0x7A0940`).
const DARK_WARD_TURN: f32 = 0.5;
const DARK_WARD_RISE: f32 = 0.5;
/// How fast a ward's flash falls, a second (`0x7A0940`).
const DARK_WARD_FADE: f32 = 1.0;

/// One of the Dark Elf's wards about its bearer (docs/re/effects.md, "The Dark Elf's wards"): the
/// arrowproof's model (`cParticleSystem_fernumleitung`, 883, its run `0x7A0940`, its draw
/// `0x7A0A60`) or the spellproof's (`cParticleSystem_magieumleitung`, 870, `0x7A0380`,
/// `0x7A0490`), a cylinder of runes that rises out of the ground over π s, stands for its seconds
/// turning at 0.5 rad a second and pulsing grey once a second, and sinks back over π s; the
/// arrowproof's breathes a little wider and narrower. Each arrow or spell it turns aside widens
/// it by a tenth for a moment. No particle.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DarkWard {
    clock: f32,
    seconds: f32,
    turn: f32,
    rise: f32,
    flash: f32,
    breathes: bool,
}

impl DarkWard {
    /// A ward of `seconds`, its effect's (44 + L); the arrowproof's `breathes`.
    pub fn new(seconds: f32, breathes: bool) -> Self {
        Self {
            clock: 0.0,
            seconds,
            turn: 0.0,
            rise: 0.0,
            flash: 0.0,
            breathes,
        }
    }

    /// A run of `dt` seconds: its clock; its turn falling by 0.5 a second; within its seconds
    /// risen by 0.5 a second up to π/2, past them sunk by as much; its flash falling by 1 a
    /// second.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        self.turn -= DARK_WARD_TURN * dt;
        if self.clock <= self.seconds {
            self.rise = (self.rise + DARK_WARD_RISE * dt).min(std::f32::consts::FRAC_PI_2);
        } else {
            self.rise -= DARK_WARD_RISE * dt;
        }
        self.flash = (self.flash - DARK_WARD_FADE * dt).max(0.0);
    }

    /// An arrow or a spell turned aside: its flash at 1 (its word's bit 8).
    pub fn flash(&mut self) {
        self.flash = 1.0;
    }

    /// Whether it has sunk back into the ground past its seconds.
    pub fn done(&self) -> bool {
        self.clock > self.seconds && self.rise <= 0.0
    }

    /// Its scale across, `0.75 + 0.03 sin t` for the arrowproof and 1 for the spellproof, plus a
    /// tenth of its flash.
    pub fn breadth(&self) -> f32 {
        let breadth = if self.breathes {
            0.75 + 0.03 * self.clock.sin()
        } else {
            1.0
        };
        breadth + 0.1 * self.flash
    }

    /// Its scale upright, `sin` of its rise.
    pub fn height(&self) -> f32 {
        self.rise.max(0.0).sin()
    }

    /// Its turn about the upright in the models' frame, in radians: clockwise on the screen.
    pub fn turn(&self) -> f32 {
        self.turn
    }

    /// The grey of its vertices, a share of 255: 128 up to 240 and back each second
    /// ([`beat`] about `0x808080` by `0x707070`).
    pub fn grey(&self) -> f32 {
        (128.0 + 112.0 * beat(self.clock)) / 255.0
    }
}

/// The two regenerations' sights: the mana's spring's (835, `cParticleSystem_manaregen`, its
/// draw `0x78B230`) and the regeneration's (836, `cParticleSystem_hpregen`, `0x78B680`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Regen {
    Mana,
    Health,
}

/// The regenerations' symbol's half side, their glows' texture, and the glows' half sides and
/// heights over their bearer's root.
pub const REGEN_SYMBOL: f32 = 40.0;
pub const REGEN_GLOW_TEXTURE: &str = "PARTICLE_GLOW03";
pub const REGEN_GLOWS: [[f32; 2]; 5] = [
    [100.0, 0.0],
    [90.0, 3.0],
    [80.0, 6.0],
    [70.0, 9.0],
    [60.0, 12.0],
];

impl Regen {
    /// Its symbol's texture.
    pub fn texture(self) -> &'static str {
        match self {
            Self::Mana => "FX_MANAREGEN",
            Self::Health => "FX_HPREGEN",
        }
    }

    /// Its glows' colour: a pale blue (143, 143, 255) or a red (255, 79, 79), at the alpha 64.
    pub fn glow_colour(self) -> [f32; 4] {
        match self {
            Self::Mana => [143.0 / 255.0, 143.0 / 255.0, 1.0, 64.0 / 255.0],
            Self::Health => [1.0, 79.0 / 255.0, 79.0 / 255.0, 64.0 / 255.0],
        }
    }

    /// Its symbol's angle at `t` seconds: turning clockwise on the screen for the mana's spring,
    /// counterclockwise for the regeneration, half a radian a second (`∓0.5·t`).
    pub fn angle(self, t: f32) -> f32 {
        match self {
            Self::Mana => -0.5 * t,
            Self::Health => 0.5 * t,
        }
    }
}

/// The speed's two systems' textures, the twirls' and the dots', by their variant (`0x79A750`).
pub const SPEED_TEXTURES: [&str; 2] = ["PARTICLE_TWIRL02", "PARTICLE_DOTS02"];
/// A speed's system's particles at most, its size and the size's spread, its interval at the
/// detail 2, by its variant, and its growth from its start, by a second.
const SPEED_PARTICLES: usize = 250;
const SPEED_SIZES: [(f32, f32); 2] = [(40.0, 1.0), (30.0, 0.0)];
const SPEED_INTERVALS: [f32; 2] = [0.1, 0.25];
const SPEED_GROWTH: (f32, f32) = (0.2, 0.66);

/// A colour of the speed's ramps, given in 256ths, opaque.
fn s256(r: u16, g: u16, b: u16) -> [f32; 4] {
    [
        f32::from(r) / 256.0,
        f32::from(g) / 256.0,
        f32::from(b) / 256.0,
        1.0,
    ]
}

/// The speed's ramp of its variant (`0x79AB70`): the twirls' green, a yellow flash, green, cyan,
/// a deep blue, sea green, blue and at their death almost white; the dots' at half the
/// brightness, from dark blue through teal and green to grey.
fn speed_ramp(variant: usize) -> Ramp {
    if variant == 0 {
        Ramp::new(
            s256(20, 255, 22),
            &[
                (s256(249, 233, 18), 53),
                (s256(80, 243, 13), 54),
                (s256(17, 245, 252), 12),
                (s256(22, 23, 252), 12),
                (s256(6, 254, 155), 57),
                (s256(27, 69, 255), 56),
                (s256(237, 240, 255), 12),
            ],
        )
    } else {
        Ramp::new(
            s256(5, 25, 127),
            &[
                (s256(3, 127, 111), 119),
                (s256(40, 127, 8), 14),
                (s256(50, 127, 6), 110),
                (s256(120, 127, 119), 13),
            ],
        )
    }
}

/// One of the speed's two systems (846, `cParticleSystem_highspeed`; its start `0x79AB70`, its run
/// `0x79A840`, its draw `0x79A8F0`; #1092): at its bearer's root and riding with it, squares flat
/// on the ground about its feet, turned at random, added whole in the ramp of their life of 1 s,
/// born within 5 of it and drifting up to 5 a second; the twirls (variant 0) of the half side
/// 40 ± 1 every 0.1 s, the dots (1) of 30 every 0.25 s, both grown from a fifth of it by 0.66 a
/// second; until its seconds, when it goes at once.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SpeedSight {
    pub system: System,
    variant: usize,
    growth: f32,
    seconds: f32,
    ramp: Ramp,
}

impl SpeedSight {
    /// The system of `variant` (0 or 1) for `seconds`, the spell's value 0 at its level.
    pub fn new(variant: usize, seconds: f32) -> Self {
        let variant = variant.min(1);
        Self {
            system: System::new(SPEED_PARTICLES),
            variant,
            growth: SPEED_GROWTH.0,
            seconds,
            ramp: speed_ramp(variant),
        }
    }

    /// A run of `dt` seconds: its growth up to 1, its particles aged over their second, and new
    /// ones of its size grown so far at its interval.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        self.growth = (self.growth + SPEED_GROWTH.1 * dt).min(1.0);
        let layers = [Layer {
            life: -255.0,
            ..Layer::default()
        }];
        let (size, spreading) = SPEED_SIZES[self.variant];
        let block = Block {
            size: spread(size * self.growth, spreading),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0; 3], [5.0, 5.0, 0.0]),
            offset: spread([0.0; 3], [5.0, 5.0, 0.0]),
            interval: SPEED_INTERVALS[self.variant],
            ..Block::default()
        };
        self.system.update(dt, &layers);
        self.system.emit(&[block], &layers, SPEED_PARTICLES, dice);
    }

    /// Whether its seconds are over.
    pub fn done(&self) -> bool {
        self.system.clock > self.seconds
    }

    /// Its texture.
    pub fn texture(&self) -> &'static str {
        SPEED_TEXTURES[self.variant]
    }

    /// The colour of a particle of the life `life`.
    pub fn colour(&self, life: f32) -> [f32; 4] {
        self.ramp.at(life)
    }
}

/// The lost souls' (41) mark at each soul's starting point (`0x5268E5`, `0x526B49`): its texture,
/// its seconds before it fades and its half side.
pub const SOUL_MARK: (&str, f32, f32) = ("FX_STREAKS01", 10.0, 30.0);
/// How fast a mark fades, of its alpha a second.
const MARK_FADE: f32 = 0.25;

/// A body's blood puddle (907, `FX_BLOODPUDDLE_BIG`, `cParticleSystem_bloodpuddle_big`; its start
/// `0x76E150`, its run `0x76DE50`, its draw `0x76DF00`; #2516): a square of its texture flat on
/// the ground, unturned, laid over by its alpha in the light's colour, of a half side of
/// `32·√g`; `g` grows from 0.05 by 0.3 a second up to 1 (over 3.17 s), and it holds until 20 s
/// from its start, then its alpha falls from 1 by 1 a second. No particle.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Puddle {
    clock: f32,
    growth: f32,
    fade: f32,
    state: u8,
}

/// A puddle's half side at its full growth, and how long it holds from its start.
const PUDDLE_HALF: f32 = 32.0;
const PUDDLE_HOLDS: f32 = 20.0;

impl Default for Puddle {
    fn default() -> Self {
        Self {
            clock: 0.0,
            growth: 0.05,
            fade: 1.0,
            state: 0,
        }
    }
}

impl Puddle {
    /// A run of `dt` seconds: its clock; growing, then holding past 20 s, then fading.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        match self.state {
            0 => {
                self.growth += 0.3 * dt;
                if self.growth > 1.0 {
                    self.growth = 1.0;
                    self.state = 1;
                }
            }
            1 => {
                if self.clock > PUDDLE_HOLDS {
                    self.state = 2;
                }
            }
            _ => {
                self.fade -= dt;
                if self.fade < 0.0 {
                    self.fade = 0.0;
                    self.state = 3;
                }
            }
        }
    }

    /// Whether it faded away (its alive flag `+0x20B4` cleared).
    pub fn done(&self) -> bool {
        self.state == 3
    }

    /// Its half side.
    pub fn half(&self) -> f32 {
        self.growth.sqrt() * PUDDLE_HALF
    }

    /// Its alpha, of 1, as the colour's byte takes it (`⌊255·fade⌋`).
    pub fn alpha(&self) -> f32 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "an alpha of 0 to 255, truncated as `__ftol` does"
        )]
        let byte = (255.0 * self.fade.clamp(0.0, 1.0)) as u8;
        f32::from(byte) / 255.0
    }
}

/// The butterflies about a head (874, `cParticleSystem_knockout`; its start `0x79BDC0`, its run
/// `0x79B920`, its draw `0x79BBB0`; #3023): five of `PARTICLE_BUTTERFLY01`'s 8 × 8 frames, each
/// circling its bearer's head, which the object follows (the FX event `0x62`, the bone 20
/// `Bip01 Head`), at 7 to 12 units off it along the ground and 10 to 12 above it, 4 to 6 radians a
/// second, of half side 3 to 5, its frame playing the 64 over 2.55 s; in the event's colour (`+0x3C`)
/// laid over by its alpha and tinted by the light (the draw's flags `0x40`), for the event's
/// milliseconds (`+0x38`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Knockout {
    butterflies: [Butterfly; KNOCKOUT_COUNT],
    age: f32,
    lasts: f32,
    alive: bool,
}

/// A butterfly of [`Knockout`]: where it flies from its bearer's head in the models' frame, its
/// half side, its life of 0 to 255, which plays its frames, and its turn's speed.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Butterfly {
    pub offset: [f32; 3],
    pub size: f32,
    pub life: f32,
    spin: f32,
}

/// The butterflies' count, their texture and its grid.
pub const KNOCKOUT_COUNT: usize = 5;
pub const KNOCKOUT_TEXTURE: &str = "PARTICLE_BUTTERFLY01";
pub const KNOCKOUT_GRID: u8 = 8;
/// The colour of the butterflies of the effect 31 (`0xFF6060FF` at `0x584455` and `0x584564`), and
/// of a knock-down's, white for 6 s (`0x56E7D6`).
pub const KNOCKOUT_COLOUR: [f32; 4] = [96.0 / 255.0, 96.0 / 255.0, 1.0, 1.0];
pub const KNOCKED_DOWN_COLOUR: [f32; 4] = [1.0; 4];
pub const KNOCKED_DOWN_SECONDS: f32 = 6.0;
/// How long the white butterflies of a hero's follower that falls unconscious to rise again
/// circle its head, its 20 s of lying (`0x53EA1E`–`0x53EAB3`, its `+0x38` 20,000 ms; #3087).
pub const FAINTED_SECONDS: f32 = 20.0;
/// How long the butterflies of the effect 31 last for each unit of its art, in seconds (150 ms).
const KNOCKOUT_PER_ART: f32 = 0.15;
/// How fast a butterfly's life falls, a second, and its whole cycle.
const KNOCKOUT_LIFE_FALLS: f32 = 100.0;
const KNOCKOUT_LIFE: f32 = 255.0;

/// How long the butterflies of an effect 31 of the art `art` last (`0x58445A`: 150 ms a unit).
pub fn knockout_seconds(art: u32) -> f32 {
    f32::from(u16::try_from(art).unwrap_or(u16::MAX)) * KNOCKOUT_PER_ART
}

impl Knockout {
    /// The butterflies of a start for `seconds`, rolled at their first run.
    pub fn new(seconds: f32) -> Self {
        Self {
            butterflies: [Butterfly::default(); KNOCKOUT_COUNT],
            age: 0.0,
            lasts: seconds,
            alive: true,
        }
    }

    /// A run of `dt` seconds (`0x79B920`): at its first, each butterfly's half side `3 + 2r`, its
    /// direction along the ground at random times `7 + 5r`, its height `10 + 2r` and its turn
    /// `4 + 2r` radians a second; past its seconds it ends; each one's life falls by 100 a
    /// second, round from 0 to 255, and it turns about the head by its speed.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        if self.age == 0.0 {
            for butterfly in &mut self.butterflies {
                butterfly.size = 2.0 * unit(dice) + 3.0;
                let y = 2.0 * unit(dice) - 1.0;
                let x = 2.0 * unit(dice) - 1.0;
                let length = (x * x + y * y).sqrt();
                let (x, y) = if length >= 1e-7 {
                    (x / length, y / length)
                } else {
                    (0.0, 0.0)
                };
                let far = unit(dice) * 5.0 + 7.0;
                let z = 2.0 * unit(dice) + 10.0;
                butterfly.offset = [x * far, y * far, z];
                butterfly.spin = 2.0 * unit(dice) + 4.0;
            }
        }
        if self.lasts < self.age {
            self.alive = false;
        }
        for butterfly in &mut self.butterflies {
            butterfly.life -= dt * KNOCKOUT_LIFE_FALLS;
            if butterfly.life < 0.0 {
                butterfly.life += KNOCKOUT_LIFE;
            }
            let (sin, cos) = (dt * butterfly.spin).sin_cos();
            let [x, y, z] = butterfly.offset;
            butterfly.offset = [x * cos - y * sin, y * cos + x * sin, z];
        }
        self.age += dt;
    }

    /// Whether its seconds ran out.
    pub fn done(&self) -> bool {
        !self.alive
    }

    /// Its butterflies.
    pub fn butterflies(&self) -> &[Butterfly] {
        &self.butterflies
    }
}

impl Butterfly {
    /// Its frame of the grid's 64, by its life (`⌊(255 − life)·64/256⌋`, the draw's flags without
    /// `0x100`).
    pub fn frame(&self) -> u8 {
        let cells = f32::from(KNOCKOUT_GRID) * f32::from(KNOCKOUT_GRID);
        let frame = ((KNOCKOUT_LIFE - self.life) * cells / 256.0).floor();
        u8::try_from(frame_index(frame)).unwrap_or(0)
    }
}

/// A frame's index of its float, held within the grid.
fn frame_index(frame: f32) -> u16 {
    let cells = u16::from(KNOCKOUT_GRID) * u16::from(KNOCKOUT_GRID);
    (0..cells)
        .rev()
        .find(|&index| f32::from(index) <= frame)
        .unwrap_or(0)
}

/// A mark on the ground (779, `cParticleSystem_temptex`; its start `0x76DD40`, its run `0x76DAC0`,
/// its draw `0x76DB40` and `0x763CB0`; #1092): a square of a texture flat on the ground at a turn
/// at random, laid over by its alpha in the light's colour, under what stands on the ground,
/// holding for its seconds and then fading over 4 s. No particle.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mark {
    clock: f32,
    hold: f32,
    alpha: f32,
}

impl Mark {
    /// A mark that holds for `hold` seconds.
    pub fn new(hold: f32) -> Self {
        Self {
            clock: 0.0,
            hold,
            alpha: 1.0,
        }
    }

    /// A run of `dt` seconds: its clock; past its hold its alpha falls by 0.25 a second.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        if self.clock >= self.hold {
            self.alpha -= MARK_FADE * dt;
        }
    }

    /// Whether it faded away.
    pub fn done(&self) -> bool {
        self.alpha <= 0.0
    }

    /// Its alpha, of 1, as the vertices' byte takes it (`⌊255·alpha⌋`).
    pub fn alpha(&self) -> f32 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "an alpha of 0 to 255, truncated as `__ftol` does"
        )]
        let byte = (255.0 * self.alpha.clamp(0.0, 1.0)) as u8;
        f32::from(byte) / 255.0
    }
}

/// The plants' healing's textures, its butterflies' (8 × 8 frames) and their glows'; the glows'
/// colour, a grey of 80; the butterflies' grid.
pub const NATURE_HEALING_TEXTURES: [&str; 2] = ["PARTICLE_BUTTERFLY01", "PARTICLE_GLOW03"];
pub const NATURE_HEALING_GLOW: [f32; 4] = [80.0 / 255.0, 80.0 / 255.0, 80.0 / 255.0, 1.0];
pub const NATURE_HEALING_GRID: u8 = 8;
/// Its butterflies at most, and how long it lays them.
const NATURE_HEALING_PARTICLES: usize = 200;
const NATURE_HEALING_EMITS: f32 = 3.0;

/// The plants' healing's sight (851, `cParticleSystem_naturehealing`; its start `0x79C1D0`, its
/// run `0x79BEF0`, its draw `0x79BF60`; #1092): for 3 s one butterfly every 0.01 s at its
/// bearer's root, within 12 of it, left in the world, rising (the buoyancy −35 ± 10, the
/// velocity (0, 0, 15) ± (15, 15, 5)), of the half side 3, of a colour of its own at random
/// about the grey 128, living 1.457 s, beating its wings through its 64 frames once and fading
/// by its life; each with a faint grey glow; its layer keeps the renderer's wind of the minute it
/// starts in ([`Self::wind`], `0x79C1D0`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NatureHealing {
    pub system: System,
    /// The renderer's wind as it started ([`renderer_wind`]), which its start copies into its
    /// layer once.
    pub wind: [f32; 3],
}

impl NatureHealing {
    /// Its layer: the life rate −175, and its wind.
    fn layers(&self) -> [Layer; 1] {
        [Layer {
            life: -175.0,
            wind: self.wind,
            ..Layer::default()
        }]
    }

    /// A run of `dt` seconds, its bearer's root gone from `from` to `to` in the models' frame: its
    /// butterflies aged, and for its first 3 s new ones along the way.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = self.layers();
        let grey = 128.0 / 255.0;
        let block = Block {
            buoyancy: spread(-35.0, 10.0),
            size: spread(3.0, 0.0),
            velocity: spread([0.0, 0.0, 15.0], [15.0, 15.0, 5.0]),
            offset: spread([0.0; 3], [12.0, 12.0, 0.0]),
            colour: spread([grey; 3], [127.0 / 255.0; 3]),
            interval: 0.01,
            ..Block::default()
        };
        self.system.update(dt, &layers);
        if self.system.clock <= NATURE_HEALING_EMITS {
            self.system.emit_along(
                &[block],
                &layers,
                NATURE_HEALING_PARTICLES,
                (from, to),
                dt,
                dice,
            );
        }
    }

    /// Whether it ended: past its 3 s with no butterfly left.
    pub fn done(&self) -> bool {
        self.system.clock > NATURE_HEALING_EMITS && self.system.particles.is_empty()
    }

    /// A butterfly's frame of the grid by its age, and its colour, opaque at every life: the
    /// block's colour word holds the alpha `0xFF`, which the billboards' alpha of the life is
    /// ORed into (`0x79C2EE`, `0x76232A`; docs/re/effects.md, "The billboards", #4246).
    pub fn butterfly(butterfly: &Particle) -> (u8, [f32; 4]) {
        let [r, g, b] = butterfly.colour;
        (
            age_frame(butterfly.life, NATURE_HEALING_GRID),
            [r, g, b, 1.0],
        )
    }
}

/// The multi-shot's sight's textures: its comets' tails' glows (the style 5), their heads (the
/// style 4) and its burst's sparks; its colour, (128, 255, 128); the bone it stands at.
pub const MULTI_SHOT_TEXTURES: [&str; 3] =
    ["PARTICLE_GLOW03", "PARTICLE_SPARK07", "PARTICLE_SPARK06"];
pub const MULTI_SHOT_GREEN: [f32; 4] = [128.0 / 255.0, 1.0, 128.0 / 255.0, 1.0];
pub const MULTI_SHOT_BONE: &str = "Bip01 L Finger3";
/// The `Rundum` with a bow's ring (861 of the art 1061, its start `0x795880`, its run
/// `0x795140`, its draw `0x7952C0`; #2240): for 1.3 s at the shooter's root, which it follows, a
/// horizontal ring of 50 glows of [`MULTI_SHOT_TEXTURES`]' first through the shooter's left
/// hand's third finger as it looses, beginning one step past the hand and ending on it, each of
/// the half side `0.2·|i − 25|` (none on the far side), and a star of the second at the hand of
/// the half side 25; all shrinking to nothing by `1.3 − t`, in [`MULTI_SHOT_GREEN`], added whole.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BowRundumRing {
    /// The hand's point from the root as it looses, in the models' frame (`+0x2534`), and the
    /// clock.
    offset: [f32; 3],
    clock: f32,
}

/// Its seconds, its glows, each a step of the turn on from the one before, their half sides'
/// factor and the star's.
const BOW_RING_SECONDS: f32 = 1.3;
const BOW_RING_GLOWS: u16 = 50;
const BOW_RING_GLOW: f32 = 0.2;
const BOW_RING_STAR: f32 = 25.0;

impl BowRundumRing {
    /// A ring through the hand's point `offset` from the shooter's root, in the models' frame.
    pub fn new(offset: [f32; 3]) -> Self {
        Self { offset, clock: 0.0 }
    }

    /// A run of `dt` seconds: its clock.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
    }

    /// Whether it ended: past its 1.3 s.
    pub fn done(&self) -> bool {
        self.clock > BOW_RING_SECONDS
    }

    fn left(&self) -> f32 {
        (BOW_RING_SECONDS - self.clock).max(0.0)
    }

    /// Its glows in the root's frame, each its point and its half side: the `i`-th the hand's
    /// point turned about the upright by `(i + 1)` steps of `2π/50`.
    pub fn glows(&self) -> Vec<([f32; 3], f32)> {
        let [x, y, z] = self.offset;
        let step = std::f32::consts::TAU / f32::from(BOW_RING_GLOWS);
        (0..BOW_RING_GLOWS)
            .map(|i| {
                let (sin, cos) = (step * f32::from(i + 1)).sin_cos();
                let half = BOW_RING_GLOW * (f32::from(i) - 25.0).abs() * self.left();
                ([x * cos - y * sin, x * sin + y * cos, z], half)
            })
            .collect()
    }

    /// Its star at the hand: its point and its half side.
    pub fn star(&self) -> ([f32; 3], f32) {
        (self.offset, BOW_RING_STAR * self.left())
    }
}

/// The changeling's ring about its caster (the spell 36's cast, `0x51E110` at `0x51FF65` to
/// `0x5201F7`; docs/re/effects.md, "The Wood Elf's sights"): up to 16 objects 888, the `i`-th at
/// the angle `i·π/8 + π − 0.5`, from the banishing's runes' [`RUNES_START`], 200 off along the
/// world's `sin` and `cos`, each made only where it may be walked on;
/// `HELF_VERWANDLUNG_CAST` plays at those of [`CHANGELING_RING_SOUNDED`] as they are made.
pub const CHANGELING_RING_OBJECTS: u8 = 16;
pub const CHANGELING_RING_APART: f32 = std::f32::consts::FRAC_PI_8;
pub const CHANGELING_RING_FROM: f32 = 200.0;
pub const CHANGELING_RING_SOUNDED: [u8; 2] = [0, 8];

/// The places of the changeling's ring's objects about its caster's place `[x, z]` on the
/// ground, the original's `x` and `y`: each object's index and its place, the caster's plus the
/// object's offset truncated to a whole unit.
pub fn changeling_ring([x, z]: [f32; 2]) -> impl Iterator<Item = (u8, [f32; 2])> {
    (0..CHANGELING_RING_OBJECTS).map(move |i| {
        let (sin, cos) = (RUNES_START + CHANGELING_RING_APART * f32::from(i)).sin_cos();
        (
            i,
            [
                (x + CHANGELING_RING_FROM * sin).trunc(),
                (z + CHANGELING_RING_FROM * cos).trunc(),
            ],
        )
    })
}

/// The changeling's ring's texture, its glows' and its pools'.
pub const CHANGELING_RING_TEXTURE: &str = "PARTICLE_GLOW03";
/// Its glows at most (`0x7A13C0`), how long they come, when its pool is gone (it fades from 1 s,
/// [`ChangelingColumn::pool`]), the pool's half side, and its colour (48, 255, 64).
const CHANGELING_GLOWS: usize = 100;
const CHANGELING_EMITS: f32 = 1.0;
const CHANGELING_POOL_SECONDS: f32 = 1.5;
pub const CHANGELING_POOL_HALF: f32 = 40.0;
const CHANGELING_POOL_GREEN: [f32; 3] = [48.0 / 255.0, 1.0, 64.0 / 255.0];
/// Its glows' layer: the life −200 a second (1.275 s) and the size +5.
const CHANGELING_LAYER: Layer = Layer {
    buoyancy: 0.0,
    life: -200.0,
    size: 5.0,
    angle: 0.0,
    wind: [0.0; 3],
    pull: 0.0,
};

/// Its glows' block (`0x7A1750`): the buoyancy −20 ± 10, the size 5 ± 2, rising at 15 ± 3, born
/// 10 ± 5 above its place within 3 along each axis of the ground, one every 0.05 s.
fn changeling_block() -> Block {
    Block {
        buoyancy: spread(-20.0, 10.0),
        size: spread(5.0, 2.0),
        velocity: spread([0.0, 0.0, 15.0], [0.0, 0.0, 3.0]),
        offset: spread([0.0, 0.0, 10.0], [3.0, 3.0, 5.0]),
        interval: 0.05,
        ..Block::default()
    }
}

/// The look of an object of the changeling's ring, `cParticleSystem_changeling_cast` (888, its
/// start `0x7A1750`, its run `0x7A1450`, its draw `0x7A14C0`; docs/re/effects.md, "The Wood
/// Elf's sights"), standing where it was made: for its first second a glow of
/// [`CHANGELING_RING_TEXTURE`] every 0.05 s rising from it ever faster, green going dark over its
/// 1.275 s ([`ChangelingColumn::glow_colour`]), added whole; and under it to 1.5 s a pool of the
/// texture flat on the ground ([`ChangelingColumn::pool`]), added by its alpha. It ends with its
/// last glow, near 2.3 s; it has no light, and the night tints it not.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChangelingColumn {
    pub glows: System,
}

impl Default for ChangelingColumn {
    fn default() -> Self {
        Self {
            glows: System::new(CHANGELING_GLOWS),
        }
    }
}

impl ChangelingColumn {
    /// A run of `dt` seconds (`0x7A1450`): its clock on and its glows aged, and while the clock
    /// is below 1 s its glows come.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [CHANGELING_LAYER];
        self.glows.update(dt, &layers);
        if self.glows.clock < CHANGELING_EMITS {
            self.glows
                .emit(&[changeling_block()], &layers, CHANGELING_GLOWS, dice);
        }
    }

    /// Whether it ended: past its emission with no glow left.
    pub fn done(&self) -> bool {
        self.glows.clock >= CHANGELING_EMITS && self.glows.particles.is_empty()
    }

    /// Its pool's colour by its clock `t`, none from 1.5 s: (48, 255, 64), opaque to 1 s and of
    /// the alpha `⌊255·(3 − 2t)⌋` after (`0x7A14C0`).
    pub fn pool(&self) -> Option<[f32; 4]> {
        let t = self.glows.clock;
        if t >= CHANGELING_POOL_SECONDS {
            return None;
        }
        // The fade's `3 − 2t` is 1 at 1 s and more before it, where the pool is opaque.
        let alpha = ((255.0 * (3.0 - 2.0 * t)).floor() / 255.0).min(1.0);
        let [r, g, b] = CHANGELING_POOL_GREEN;
        Some([r, g, b, alpha])
    }

    /// A glow's colour at its life `life`, its ramp's entry `i` its life rounded down:
    /// `(⌊48·i/256⌋, ⌊255·i/256⌋, ⌊64·i/256⌋)`, green at its birth and black at its death.
    pub fn glow_colour(life: f32) -> [f32; 4] {
        let i = life.clamp(0.0, 255.0).floor();
        let entry = |k: f32| (k * i / 256.0).floor() / 255.0;
        [entry(48.0), entry(255.0), entry(64.0), 1.0]
    }
}

/// The `Hardhit`'s ray's sight's texture (887, `cParticleSystem_hardhitbow`'s motes; its line the
/// items' lines' [`GLOW_LINE_TEXTURE`]).
pub const HARD_RAY_TEXTURE: &str = "PARTICLE_GLOW03";
/// Its motes, their offset from its line and their speed off it for each unit of the offset,
/// their size, their layer's rates (the life −180 a second, 1.42 s, the size 0.5), its line's
/// density, half side and colour (`0xD0D0FF`), and how fast the line fades (`1 − 3t`).
const HARD_RAY_MOTES: u16 = 30;
const HARD_RAY_OFFSET: f32 = 3.0;
const HARD_RAY_SPEED: f32 = 0.7;
const HARD_RAY_SIZE: f32 = 3.0;
const HARD_RAY_LAYER: Layer = Layer {
    buoyancy: 0.0,
    life: -180.0,
    size: 0.5,
    angle: 0.0,
    wind: [0.0; 3],
    pull: 0.0,
};
const HARD_RAY_LINE: (f32, f32, u32) = (0.7, 1.5, 0x00D0_D0FF);
const HARD_RAY_FADE: f32 = 3.0;

/// The `Hardhit`'s ray's sight at a step of the ray (887, `cParticleSystem_hardhitbow`, its start
/// `0x7A1320`, its run `0x7A0DF0`, its draw `0x7A1080`; #2279), along its segment from `from` to
/// `to` (the FX event `0x68`'s point less and plus 20 along the ray, `0x5A4F90`), in the models'
/// frame: a line of glows over the segment, pale blue at the alpha `1 − 3t`, gone after a third of
/// a second (`0x40DA80`); and 30 motes of [`HARD_RAY_TEXTURE`] set at its first run, the `i`-th
/// at `i/30` along the segment and 3 off it, each turned a step of `2π/30` about the segment from
/// the one before, the first straight up, flying off at 0.7 times that offset a second, of the
/// size 3 growing by 0.5 a second, aging from 255 by −180 a second, in the ramp's
/// `(⌊k/8⌋, ⌊k/4⌋, ⌊k/8⌋)` of the life `k`, added whole; it ends with its last mote.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HardRay {
    from: [f32; 3],
    to: [f32; 3],
    clock: f32,
    motes: System,
    ramp: Ramp,
}

impl HardRay {
    /// The sight along the segment from `from` to `to`, its motes set about it.
    pub fn new(from: [f32; 3], to: [f32; 3]) -> Self {
        let n = f32::from(HARD_RAY_MOTES);
        let way: [f32; 3] = std::array::from_fn(|k| to[k] - from[k]);
        let length = way.iter().map(|d| d * d).sum::<f32>().sqrt();
        let axis = if length > 1e-7 {
            way.map(|d| d / length)
        } else {
            [1.0, 0.0, 0.0]
        };
        let step = std::f32::consts::TAU / n;
        let mut offset = [0.0, 0.0, HARD_RAY_OFFSET];
        let mut motes = System::new(usize::from(HARD_RAY_MOTES));
        for i in 0..HARD_RAY_MOTES {
            let share = f32::from(i) / n;
            motes.particles.push(Particle {
                place: std::array::from_fn(|k| from[k] + way[k] * share + offset[k]),
                velocity: offset.map(|o| o * HARD_RAY_SPEED),
                buoyancy: 0.0,
                size: HARD_RAY_SIZE,
                life: 255.0,
                angle: 0.0,
                spin: 0.0,
                layer: 0,
                frame: 0,
                colour: [1.0; 3],
            });
            offset = turned(offset, axis, step);
        }
        let ramp = Ramp(std::array::from_fn(|k| {
            let x = f32::from(u16::try_from(k).unwrap_or(0)) / 256.0;
            let channel = |c: f32| {
                f32::from(u16::try_from(crate::fight::whole_part(x * c)).unwrap_or(0)) / 255.0
            };
            [channel(32.0), channel(64.0), channel(32.0), 0.0]
        }));
        Self {
            from,
            to,
            clock: 0.0,
            motes,
            ramp,
        }
    }

    /// A run of `dt` seconds: its clock, and its motes by their layer.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        self.motes.update(dt, &[HARD_RAY_LAYER]);
    }

    /// Whether it ended: its last mote gone.
    pub fn done(&self) -> bool {
        self.motes.particles.is_empty()
    }

    /// Its line of glows over its segment while it fades out, none after.
    pub fn line(&self) -> Option<(GlowLine, [f32; 3], [f32; 3])> {
        let left = 1.0 - self.clock * HARD_RAY_FADE;
        (left > 0.0).then(|| {
            let (density, half, rgb) = HARD_RAY_LINE;
            let alpha = crate::fight::whole_part(left * 255.0).min(255);
            let line = GlowLine {
                density,
                half,
                argb: alpha << 24 | rgb,
            };
            (line, self.from, self.to)
        })
    }

    /// Its motes, each its place, size and colour.
    pub fn motes(&self) -> impl Iterator<Item = ([f32; 3], f32, [f32; 4])> + '_ {
        self.motes
            .particles
            .iter()
            .map(|mote| (mote.place, mote.size, self.ramp.at(mote.life)))
    }
}

/// Its comets at most; how fast they go round, in radians a second; the point they go round
/// through, along the models' `x` from the hand; their tails' glows, each a step of the turn
/// behind the one before, of the half sides `k/15`; their heads' half side.
const MULTI_SHOT_ORBITS: u32 = 6;
const MULTI_SHOT_TURN: f32 = 5.0;
const MULTI_SHOT_FROM: [f32; 3] = [4.0, 0.0, 0.0];
const MULTI_SHOT_TAIL: u8 = 20;
const MULTI_SHOT_STEP: f32 = 0.15;
pub const MULTI_SHOT_HEAD: f32 = 5.0;
/// Its burst's sparks at its first run; their half side, their speed along each axis at most,
/// how fast they age (−400, 0.6375 s) and the pull back to the hand are [`MultiShot::update`]'s.
const MULTI_SHOT_SPARKS: usize = 200;

/// The Seraphim's bolts' sight (844 of 1019): its comets, the point they go round through, their
/// colour, (96, 96, 192), and the bones it stands at, an object each (`0x504B96`, `0x504C4F`).
const SERA_BOLTS_ORBITS: u32 = 4;
const SERA_BOLTS_FROM: [f32; 3] = [6.0, 0.0, 0.0];
pub const SERA_BOLTS_BLUE: [f32; 4] = [96.0 / 255.0, 96.0 / 255.0, 192.0 / 255.0, 1.0];
pub const SERA_BOLTS_BONES: [&str; 2] = ["Bip01 L Hand", "Bip01 R Hand"];

/// The Seraphim's charge (844 of 1018): its textures, its glow before its sparks (the style 2)
/// and its sparks and its glow after (the style 4); the glow's colour, (160, 160, 255); the bone
/// it stands at; when its sparks and its light start and when its sparks stop, in seconds from
/// its start (`0x790CE0`); its sparks at most.
pub const SERA_CHARGE_TEXTURES: [&str; 2] = ["PARTICLE_GLOW05", "PARTICLE_SPARK07"];
pub const SERA_CHARGE_GLOW: [f32; 4] = [160.0 / 255.0, 160.0 / 255.0, 1.0, 1.0];
pub const SERA_CHARGE_BONE: &str = "Bip01 R Finger3";
pub const SERA_CHARGE_START: f32 = 3.0;
pub const SERA_CHARGE_SECONDS: f32 = 4.3;
const SERA_CHARGE_SPARKS: usize = 200;

/// A comet of the multi-shot's sight: its tail's glows from its end on, each its place about the
/// hand in the models' frame and its half side, and its head's place.
pub type Comet = (Vec<([f32; 3], f32)>, [f32; 3]);

/// `v` turned about the unit axis `axis` by `angle` radians (Rodrigues's rotation).
fn turned(v: [f32; 3], axis: [f32; 3], angle: f32) -> [f32; 3] {
    let (sin, cos) = angle.sin_cos();
    let [x, y, z] = axis;
    let dot = x * v[0] + y * v[1] + z * v[2];
    let cross = [
        y * v[2] - z * v[1],
        z * v[0] - x * v[2],
        x * v[1] - y * v[0],
    ];
    std::array::from_fn(|k| v[k] * cos + cross[k] * sin + axis[k] * dot * (1.0 - cos))
}

/// The Wood Elf's multi-shot's sight (861, `cParticleSystem_elve_sm_cast` of the art 1005; its
/// start `0x795880`, its run `0x795140`, its draw `0x7952C0`; #1092): at her left hand's third
/// finger for the art's seconds, `min(L + 1, 6)` green comets going round the hand on axes at
/// random at 5 radians a second, each a star of the half side 5 with a tail of 20 glows shrinking
/// behind it over 3 radians; and at its first run a burst of 200 sparks that fly out at up to 60
/// along each axis from the hand's place, standing in the world and pulled toward the hand's
/// place of the moment, pale green fading to black over 0.64 s; all added whole, untinted.
///
/// The Seraphim's bolts' sight (844 of 1019, `cParticleSystem_sera_sm_cast`, its start
/// `0x790CE0`, its run `0x790680`, its draw `0x790820`) is the same but for its comets, four
/// headless ones going round 6 from the hand, their glows of the half sides `k/10`, and its
/// colours, blue ([`MultiShot::seraphim`]).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MultiShot {
    pub sparks: System,
    axes: Vec<[f32; 3]>,
    angle: f32,
    seconds: f32,
    burst: bool,
    seraphim: bool,
    /// The hand's place in the models' frame where its burst left it, from which its sparks'
    /// places are taken: none before its first run, or in a save made before #4202.
    #[serde(default)]
    from: Option<[f32; 3]>,
    /// The hand's place in the models' frame at its last run.
    #[serde(default)]
    hand: [f32; 3],
}

/// `count` axes at random, each three `rand()` of −1 to 1 made unit.
fn comet_axes(count: u32, dice: &mut impl Dice) -> Vec<[f32; 3]> {
    let mut unit = || {
        let roll = f32::from(u16::try_from(dice.below(32_768)).unwrap_or(0));
        roll / 32_767.0 * 2.0 - 1.0
    };
    (0..count)
        .map(|_| {
            let axis = [unit(), unit(), unit()];
            let length = axis.iter().map(|a| a * a).sum::<f32>().sqrt();
            if length > f32::EPSILON {
                axis.map(|a| a / length)
            } else {
                [0.0, 0.0, 1.0]
            }
        })
        .collect()
}

impl MultiShot {
    /// The sight of the art at its level `level` for `seconds`, its comets' axes rolled.
    pub fn new(level: u32, seconds: f32, dice: &mut impl Dice) -> Self {
        Self {
            sparks: System::new(MULTI_SHOT_SPARKS),
            axes: comet_axes((level + 1).min(MULTI_SHOT_ORBITS), dice),
            angle: 0.0,
            seconds,
            burst: false,
            seraphim: false,
            from: None,
            hand: [0.0; 3],
        }
    }

    /// The Seraphim's bolts' sight at a hand for `seconds`, the effect's (`29.5 + 0.5·L`), its
    /// four comets' axes rolled.
    pub fn seraphim(seconds: f32, dice: &mut impl Dice) -> Self {
        Self {
            sparks: System::new(MULTI_SHOT_SPARKS),
            axes: comet_axes(SERA_BOLTS_ORBITS, dice),
            angle: 0.0,
            seconds,
            burst: false,
            seraphim: true,
            from: None,
            hand: [0.0; 3],
        }
    }

    /// A run of `dt` seconds, the hand at `hand` in the models' frame: its burst at its first, from
    /// the hand's place then, its sparks aged where they stand in the world and pulled toward the
    /// hand's place of the moment (`0x7640C0` applies a layer's pull to every system toward its
    /// place, #2198; docs/re/effects.md, "The bursts over her figure, measured"), its comets'
    /// angle on by 5 radians a second, wrapping.
    pub fn update(&mut self, dt: f32, hand: [f32; 3], dice: &mut impl Dice) {
        let from = *self.from.get_or_insert(hand);
        self.hand = hand;
        if !self.burst {
            self.burst = true;
            let block = Block {
                size: spread(2.5, 0.0),
                velocity: spread([0.0; 3], [60.0, 60.0, 60.0]),
                ..Block::default()
            };
            self.sparks
                .burst(&block, MULTI_SHOT_SPARKS, MULTI_SHOT_SPARKS, dice);
        }
        let layers = [Layer {
            life: -400.0,
            pull: 250.0,
            ..Layer::default()
        }];
        self.sparks
            .update_toward(dt, &layers, std::array::from_fn(|k| hand[k] - from[k]));
        self.angle = (self.angle + MULTI_SHOT_TURN * dt).rem_euclid(std::f32::consts::TAU);
    }

    /// Its burst's sparks, each with its place from the hand at its last run, in the models'
    /// frame: where it stands in the world from the burst's place.
    pub fn sparks_at_hand(&self) -> impl Iterator<Item = ([f32; 3], &Particle)> + '_ {
        let from = self.from.unwrap_or(self.hand);
        let shift: [f32; 3] = std::array::from_fn(|k| from[k] - self.hand[k]);
        self.sparks
            .particles
            .iter()
            .map(move |spark| (std::array::from_fn(|k| spark.place[k] + shift[k]), spark))
    }

    /// Whether its seconds are over.
    pub fn done(&self) -> bool {
        self.sparks.clock > self.seconds
    }

    /// Its comets, each its tail's glows from its end on, of their places about the hand in the
    /// models' frame and their half sides, then its head (the Seraphim's draws none).
    pub fn comets(&self) -> Vec<Comet> {
        let (from, halves) = if self.seraphim {
            (SERA_BOLTS_FROM, 10.0)
        } else {
            (MULTI_SHOT_FROM, 15.0)
        };
        self.axes
            .iter()
            .map(|&axis| {
                let mut point = turned(from, axis, self.angle);
                let mut tail = Vec::with_capacity(usize::from(MULTI_SHOT_TAIL));
                for k in 0..MULTI_SHOT_TAIL {
                    tail.push((point, f32::from(k) / halves));
                    point = turned(point, axis, MULTI_SHOT_STEP);
                }
                (tail, point)
            })
            .collect()
    }

    /// Its comets' heads' half side, none for the Seraphim's.
    pub fn head(&self) -> Option<f32> {
        (!self.seraphim).then_some(MULTI_SHOT_HEAD)
    }

    /// Its comets' colour: the multi-shot's green, the Seraphim's blue.
    pub fn colour(&self) -> [f32; 4] {
        if self.seraphim {
            SERA_BOLTS_BLUE
        } else {
            MULTI_SHOT_GREEN
        }
    }

    /// The colour of a spark of the life `life`: of its ramp's entry `i`, `(⌊i/2⌋, i, ⌊i/2⌋)`
    /// pale green or the Seraphim's `(⌊i/2⌋, ⌊i/2⌋, i)` pale blue at its birth, black at its
    /// death.
    pub fn spark_colour(&self, life: f32) -> [f32; 4] {
        let [half, whole] = ramp_entry(life);
        if self.seraphim {
            [half, half, whole, 1.0]
        } else {
            [half, whole, half, 1.0]
        }
    }
}

/// A ramp's entry `i` of the life `life` as two shares: `⌊i/2⌋` and `i`.
fn ramp_entry(life: f32) -> [f32; 2] {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a life of 0 to 255, rounded down to its entry"
    )]
    let entry = life.clamp(0.0, 255.0) as u8;
    [f32::from(entry / 2) / 255.0, f32::from(entry) / 255.0]
}

/// The Seraphim's charge (844 of 1018, `cParticleSystem_sera_sm_cast`; its start `0x790CE0`, its
/// run `0x790680`, its draw `0x790820`; #1092), made at her right hand's third finger as her BFG
/// starts: for 3 s a glow of `PARTICLE_GLOW05` growing to the half side 21, then until 4.3 s a
/// `PARTICLE_SPARK07` star of the half side 30, sparks of the size 3 every 0.01 s flying out at
/// up to 45 along each axis, pulled back at 50, shrinking, pale blue fading to black over 0.85 s,
/// and from 3 s its light (0.7, 0.7, 1); past 4.3 s it ends with its last spark; all added whole,
/// untinted.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SeraCharge {
    pub sparks: System,
    clock: f32,
}

impl Default for SeraCharge {
    fn default() -> Self {
        Self {
            sparks: System::new(SERA_CHARGE_SPARKS),
            clock: 0.0,
        }
    }
}

impl SeraCharge {
    /// A run of `dt` seconds: from its start its sparks age, pulled back to the finger, and until
    /// its seconds it makes them there; its clock on last.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        if self.clock >= SERA_CHARGE_START {
            let layers = [Layer {
                life: -300.0,
                size: -0.1,
                pull: 50.0,
                ..Layer::default()
            }];
            self.sparks.update_toward(dt, &layers, [0.0; 3]);
            if self.clock <= SERA_CHARGE_SECONDS {
                let block = Block {
                    size: spread(3.0, 0.3),
                    velocity: spread([0.0; 3], [45.0; 3]),
                    interval: 0.01,
                    ..Block::default()
                };
                self.sparks
                    .emit(&[block], &layers, SERA_CHARGE_SPARKS, dice);
            }
        }
        self.clock += dt;
    }

    /// Its glow, while it charges: its texture of [`SERA_CHARGE_TEXTURES`] and its half side,
    /// `7·t` to 3 s, then 30.
    pub fn glow(&self) -> Option<(usize, f32)> {
        let glow = if self.clock <= SERA_CHARGE_START {
            (0, 7.0 * self.clock)
        } else {
            (1, 30.0)
        };
        (self.clock < SERA_CHARGE_SECONDS).then_some(glow)
    }

    /// Whether its light shines: from its sparks' start on.
    pub fn lit(&self) -> bool {
        self.clock >= SERA_CHARGE_START
    }

    /// Whether it is over: its seconds passed and its last spark gone.
    pub fn done(&self) -> bool {
        self.clock > SERA_CHARGE_SECONDS && self.sparks.particles.is_empty()
    }

    /// A spark's colour at its life, the bolts' ramp's.
    pub fn spark_colour(life: f32) -> [f32; 4] {
        let [half, whole] = ramp_entry(life);
        [half, half, whole, 1.0]
    }
}

impl Rune {
    /// A rune of `seconds`.
    pub fn new(seconds: f32) -> Self {
        Self {
            sparks: System::new(RUNE_SPARKS),
            seconds,
        }
    }

    /// A run of `dt` seconds (`0x781D60`): its sparks aged and a new one every 0.05 s, within 6
    /// of its place along x and y, rising at 30 ± 5 and lifted on at a buoyancy of −200, of a half
    /// side of 1 ± 0.25, living 0.51 s.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [Layer {
            life: -500.0,
            ..Layer::default()
        }];
        let block = Block {
            buoyancy: spread(-200.0, 0.0),
            size: spread(1.0, 0.25),
            velocity: spread([0.0, 0.0, 30.0], [0.0, 0.0, 5.0]),
            offset: spread([0.0; 3], [6.0, 6.0, 0.0]),
            interval: 0.05,
            ..Block::default()
        };
        self.sparks.update(dt, &layers);
        self.sparks.emit(&[block], &layers, RUNE_SPARKS, dice);
    }

    /// Whether it ended: past its seconds.
    pub fn done(&self) -> bool {
        self.sparks.clock > self.seconds
    }
}

/// The breath's glow at its place (`0x7AE4F0`): `PARTICLE_GLOW03` of a half side of 20, white,
/// added whole (the style 5, `ONE`, `ONE`), its depth tested.
pub const WALLOFFIRE_GLOW_TEXTURE: &str = "PARTICLE_GLOW03";
pub const WALLOFFIRE_GLOW_HALF: f32 = 20.0;

/// The look of a fire of the breath's wall, `cParticleSystem_walloffire_line`
/// (`FX_WALLOFFIRE_LINE`, 1007, its start `0x7AEC60` and its run `0x7AEB80`): a flame of
/// `PARTICLE_FIRE02` every 0.08 s within 40 of its place on the ground along each axis, of a half
/// side of 40 ± 10 shrinking by 17 a second, standing on its foot, living 2.55 s and playing its
/// 4 × 4 frames once over it, in a grey of 199 that comes up over its first 10 entries and goes
/// over its last 46, added whole (`0x761B00`'s flags `0x99`: `ONE`, `ONE`), untinted; it makes
/// them for the seconds of its event (`+0x48`, 10: the art's [`crate::arts::WALL_BURNS`]) and
/// ends with its last. Its light is 200.
pub fn walloffire_line() -> Fire {
    let grey = |g: f32| [g / 255.0, g / 255.0, g / 255.0, 1.0];
    Fire {
        texture: "particle_fire02",
        layers: vec![Layer {
            life: -100.0,
            size: -17.0,
            ..Layer::default()
        }],
        blocks: vec![Block {
            size: spread(40.0, 10.0),
            offset: spread([0.0; 3], [40.0, 40.0, 0.0]),
            interval: 0.08,
            ..Block::default()
        }],
        // The ramp's alpha is 0 in the original's, which its source `ONE` does not take.
        ramps: vec![Ramp::new(
            grey(0.0),
            &[(grey(199.0), 10), (grey(199.0), 200), (grey(0.0), 46)],
        )],
        blends: vec![Blend::Add],
        grid: 4,
        count: WALLOFFIRE_COUNT,
        light: 200.0,
        tinted: false,
    }
}

/// The combat arts' hit sparks (docs/re/effects.md, "The hit sparks"): the five classes of the
/// heroes' strikes, `FX_GLAD_SM_HIT` (842), `FX_SERA_SM_HIT` (843), `FX_ELVE_SM_HIT` (860),
/// `FX_VAMP_SM_HIT` (862) and `FX_DARK_SM_HIT` (864), which differ in their count, their colour and
/// one texture alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sparks {
    Glad,
    Sera,
    Elve,
    Vamp,
    Dark,
}

/// Where a strike's sparks burst: at the struck creature's neck (bone 3, `Bip01 Neck`), else its
/// root (bone 0, where its model has no neck, `0x44CB80`); at its root (bone 0); or at the striker's
/// own foot (the bones 36, the right, and 37, the left), as the kicks make them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SparksAt {
    Neck,
    Root,
    RightFoot,
    LeftFoot,
}

/// The sparks that a strike of the art `art` makes and where (the heroes' executors' sites,
/// `0x4FF0B0` to `0x5192E0`, the FX events `0x42`, `0x44`, `0x55`, `0x57`, `0x59`), whether it lands
/// or not: the `Attacke`s, `Hardhit`s and `Rundum`s of every class, the kicks, the Gladiator's
/// 1012 and 1014, the Seraphim's 1017, 1020 and 1054, the Dwarf's 1084 and the Daemon's 1091;
/// the Gladiator's hurled weapon 1013 at the creature it strikes (`0x44E570`) and the Wood Elf's
/// explosive arrow 1004 at one its strike leaves alive ([`sparks_if_alive`], `0x5BC958`; #3129);
/// none for the other arts.
pub fn sparks_of(art: u16) -> Option<(Sparks, SparksAt)> {
    let (sparks, at) = match art {
        // The Gladiator's, the Dwarf's and the Daemon's, and the Vampiress's kick.
        1012 | 1014 | 1057..=1059 | 1078..=1080 | 1084 | 1091 | 1092 => {
            (Sparks::Glad, SparksAt::Neck)
        }
        // The hurled weapon's object 864 (`FX_DARK_SM_HIT`), the Dark Elf's class's burst.
        1013 => (Sparks::Dark, SparksAt::Neck),
        1060 | 1041 | 1076 => (Sparks::Glad, SparksAt::RightFoot),
        // The Seraphim's, and the Mage's `Hardhit` and `Rundum`.
        1000 | 1001 | 1020 | 1054 | 1069..=1071 => (Sparks::Sera, SparksAt::Neck),
        1072 => (Sparks::Sera, SparksAt::LeftFoot),
        1017 => (Sparks::Sera, SparksAt::Root),
        // The Wood Elf's, her explosive arrow's, and the Mage's `Attacke`.
        1002 | 1004 | 1061..=1063 => (Sparks::Elve, SparksAt::Neck),
        1038..=1040 | 1073..=1075 => (Sparks::Vamp, SparksAt::Neck),
        1065..=1068 => (Sparks::Dark, SparksAt::Neck),
        _ => return None,
    };
    Some((sparks, at))
}

/// Whether the sparks of the art `art` burst only at a creature that its strike leaves alive, the
/// strike resolved first: the explosive arrow 1004's (`0x5BC8FE` to `0x5BC958`), whose dead burst
/// instead.
pub fn sparks_if_alive(art: u16) -> bool {
    art == 1004
}

impl Sparks {
    /// Its particles (the class's whole count, burst at once).
    pub fn count(self) -> usize {
        match self {
            Self::Glad => 600,
            Self::Sera => 151,
            Self::Elve => 152,
            Self::Vamp => 250,
            Self::Dark => 153,
        }
    }

    /// Its texture: `PARTICLE_SPARK06`, the Vampiress's `PARTICLE_GLOW07`.
    pub fn texture(self) -> &'static str {
        match self {
            Self::Vamp => "PARTICLE_GLOW07",
            _ => "PARTICLE_SPARK06",
        }
    }

    /// Its ramp's entry `i`, from the death (0) to the birth (255), with `h = ⌊i/2⌋`: the
    /// Gladiator's and the Wood Elf's (h, i, h) green, the Seraphim's (h, h, i) blue, the
    /// Vampiress's (i, h, h) red, the Dark Elf's (i, i, h) yellow; added whole, as the original's
    /// `ONE`, `ONE` adds it whatever its alpha (`0x78F323`, `0x79054B`, `0x791530`, `0x793A10`,
    /// `0x794E47`).
    pub fn ramp(self) -> Ramp {
        Ramp(std::array::from_fn(|i| {
            let full = u8::try_from(i).unwrap_or(u8::MAX);
            let (i, h) = (f32::from(full) / 255.0, f32::from(full / 2) / 255.0);
            match self {
                Self::Glad | Self::Elve => [h, i, h, 1.0],
                Self::Sera => [h, h, i, 1.0],
                Self::Vamp => [i, h, h, 1.0],
                Self::Dark => [i, i, h, 1.0],
            }
        }))
    }
}

/// The hit sparks' light, at the striker's place (`+0x9C`).
pub const SPARKS_LIGHT: f32 = 200.0;
/// The light of a trampling horse's floops (the object 842 of the sight 1077, its `+0x9C`), at
/// the horse while they are drawn.
pub const FLOOPS_LIGHT: f32 = 200.0;
/// How long the sparks live: their life's rate of −200 a second.
pub const SPARKS_LIFE: f32 = 255.0 / 200.0;

/// The club arrow's ring's texture, its segments and its light at the struck creature
/// (`0x7911C4`–`0x79124A`, the system's light 200).
pub const CLUB_RING_TEXTURE: &str = "RUNESHIELD_GRADIENT";
pub const CLUB_RING_SEGMENTS: u16 = 20;
pub const CLUB_RING_LIGHT: f32 = 200.0;

/// The club arrow 1007's ring at the creature it strikes (860 `FX_ELVE_SM_HIT` of the event's
/// `+0x3C` 1007, its start `0x791450`–`0x79151C`, its run `0x7910B0`, its draw `0x7911C4`;
/// docs/re/effects.md, "The Wood Elf's arrows' sights", #3129): a flat green ring at the
/// creature's neck whose growth `s` rises by 2 a second, between the radii `20·s` and
/// `20·s + 13`, fading to black as it grows and gone past 1, half a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ClubRing {
    /// Its growth (`+0x2534`).
    pub growth: f32,
}

impl ClubRing {
    /// A run of `dt` seconds.
    pub fn update(&mut self, dt: f32) {
        self.growth += 2.0 * dt;
    }

    /// Its inner and outer radii.
    pub fn radii(&self) -> (f32, f32) {
        let inner = 20.0 * self.growth;
        (inner, inner + 13.0)
    }

    /// Its colour, `(⌊128·(1 − s)⌋, ⌊255·(1 − s)⌋, ⌊128·(1 − s)⌋)`, drawn whole.
    pub fn colour(&self) -> [f32; 4] {
        let f = (1.0 - self.growth).clamp(0.0, 1.0);
        let byte = |most: f32| (most * f).floor() / 255.0;
        [byte(128.0), byte(255.0), byte(128.0), 1.0]
    }

    /// Whether it ended: its growth past 1.
    pub fn done(&self) -> bool {
        self.growth > 1.0
    }
}

/// The way an explosive arrow or a homing blade flies between two of its trail's systems, and
/// half the way each system spans along its direction (`0x890974`, the event `0x26`'s 20 at
/// `0x890798`).
pub const ARROW_TRAIL_EVERY: f32 = 40.0;
pub const ARROW_TRAIL_HALF: f32 = 20.0;
/// The trail's texture and its glows.
pub const ARROW_TRAIL_TEXTURE: &str = "PARTICLE_GLOW03";
const ARROW_TRAIL_COUNT: usize = 20;

/// A piece of the trail of the explosive arrow 1004 and of the homing blades 1008 (807
/// `FX_ARROWTRAIL`, `cParticleSystem_arrowtrail`, its start `0x783400` of the variant 0, its run
/// `0x7830A0`, its draw `0x783190`; docs/re/effects.md, "The Wood Elf's arrows' sights", #3131),
/// between its points 0 and 1 (`from`, `to`, the event `0x26`'s, 20 to either side of its place
/// along the arrow's way): twenty glows at once at points at random between them (`0x766200`),
/// each within 3 of its point on each axis, of the size 7 ± 5 shrinking by 8 a second, so dying
/// within 0.25 to 1.5 s, rising at the buoyancy −30 ± 4, each of its own colour (80, 224, 80) ±
/// (64, 31, 64), added whole and not turned, untinted.
pub fn arrow_trail((from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) -> Burst {
    let byte = |c: f32| c / 255.0;
    let block = Block {
        buoyancy: spread(-30.0, 4.0),
        size: spread(7.0, 5.0),
        offset: spread([0.0; 3], [3.0; 3]),
        colour: spread(
            [byte(80.0), byte(224.0), byte(80.0)],
            [byte(64.0), byte(31.0), byte(64.0)],
        ),
        ..Block::default()
    };
    let particles = (0..ARROW_TRAIL_COUNT)
        .map(|_| {
            let mut glow = born(&block, 0, dice);
            let t = spread_f32(spread(0.5, 0.5), dice);
            for (k, axis) in glow.place.iter_mut().enumerate() {
                *axis += from[k] + (to[k] - from[k]) * t;
            }
            glow
        })
        .collect();
    Burst {
        texture: ARROW_TRAIL_TEXTURE,
        grid: 1,
        blend: Blend::Whole,
        layer: Layer {
            life: -1.0,
            size: -8.0,
            ..Layer::default()
        },
        ramp: Ramp([[1.0; 4]; 256]),
        particles,
        ground: None,
        light: 0.0,
        tinted: false,
        stream: None,
    }
}

/// The spider arrow's smoke's texture and its puffs.
pub const SPIDER_SMOKE_TEXTURE: &str = "PARTICLE_SMOKE01";
const SPIDER_SMOKE_COUNT: usize = 10;

/// The spider arrow 1006's smoke at the creature it hits (855 `FX_ARACATTACK`,
/// `cParticleSystem_aracattack`, its start `0x78E630`, its run `0x78E550`, its draw `0x78E5C0`;
/// docs/re/effects.md, "The Wood Elf's arrows' sights", #3129): ten puffs at once within
/// (20, 20, 30) of its place, each of the size 20 ± 5, turned at random, moving at most 5 along
/// each axis, swelling by 30 a second and rising ever faster (the buoyancy −30 a second), living
/// 1.275 s in a pale green (127, 195, 127) that darkens to black, added by their alpha and
/// turned, untinted.
pub fn spider_smoke(dice: &mut impl Dice) -> Burst {
    let block = Block {
        size: spread(20.0, 5.0),
        angle: spread(std::f32::consts::PI, std::f32::consts::PI),
        velocity: spread([0.0; 3], [5.0; 3]),
        offset: spread([0.0; 3], [20.0, 20.0, 30.0]),
        ..Block::default()
    };
    let particles = (0..SPIDER_SMOKE_COUNT)
        .map(|_| Particle {
            place: spread_3(block.offset, dice),
            velocity: spread_3(block.velocity, dice),
            buoyancy: 0.0,
            size: spread_f32(block.size, dice),
            life: 255.0,
            angle: spread_f32(block.angle, dice),
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        })
        .collect();
    Burst {
        texture: SPIDER_SMOKE_TEXTURE,
        grid: 1,
        blend: Blend::Add,
        layer: Layer {
            buoyancy: -30.0,
            life: -200.0,
            size: 30.0,
            ..Layer::default()
        },
        ramp: Ramp(std::array::from_fn(|i| {
            let i = u16::try_from(i).unwrap_or(255);
            [
                f32::from(i / 2) / 255.0,
                f32::from(196 * i / 256) / 255.0,
                f32::from(i / 2) / 255.0,
                1.0,
            ]
        })),
        particles,
        ground: None,
        light: 0.0,
        tinted: false,
        stream: None,
    }
}

/// A strike's sparks of the class `sparks` (the default of the five classes' starts, `0x78F180`,
/// `0x790340`, `0x791410`, `0x7938D0`, `0x794CE0`): all at once about the point it bursts at, each
/// of a buoyancy of 180 ± 40, so that it falls, a size of 6 ± 1 shrinking by 4 a second, the
/// velocity (0, 0, 60) ± 40 and the place ± 10 on each axis, living 1.275 s, drawn added and not
/// turned (the flags `0x19`) in its class's ramp. Its light ([`SPARKS_LIGHT`]) is not the burst's:
/// it lies at the striker.
pub fn hit_sparks(sparks: Sparks, dice: &mut impl Dice) -> Burst {
    let block = Block {
        buoyancy: spread(180.0, 40.0),
        size: spread(6.0, 1.0),
        velocity: spread([0.0, 0.0, 60.0], [40.0; 3]),
        offset: spread([0.0; 3], [10.0; 3]),
        ..Block::default()
    };
    let particles = (0..sparks.count())
        .map(|_| Particle {
            place: spread_3(block.offset, dice),
            velocity: spread_3(block.velocity, dice),
            buoyancy: spread_f32(block.buoyancy, dice),
            size: spread_f32(block.size, dice),
            life: 255.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        })
        .collect();
    Burst {
        texture: sparks.texture(),
        grid: 1,
        blend: Blend::Add,
        layer: Layer {
            life: -200.0,
            size: -4.0,
            ..Layer::default()
        },
        ramp: sparks.ramp(),
        particles,
        ground: None,
        light: 0.0,
        tinted: false,
        stream: None,
    }
}

/// What a sight of the Dark Elf's hit sparks' class shows that is no hit (864,
/// `cParticleSystem_dark_sm_hit` of the event's `+0x3C` 1042, 1046 to 1048 or 16; #2923).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DarkSightKind {
    /// 1042: the magic circle under a creature that the viper holds, for its seconds.
    Circle,
    /// 1046: the symbol of the kind of a turned spell's largest damage under a creature it
    /// strikes (0 the physical, 1 the magic, 2 the fire, 3 the poison), fading.
    Symbol(u8),
    /// 16: the fear's symbol under a creature that the banishing circle takes, at its cast and at
    /// each cell it steps onto within it, fading (`0x59FD33`, `0x597D87`).
    Fear,
    /// 1047, red, and 1048, yellow: a boon's crackle of lightning at his hand, for its seconds.
    Crackle { red: bool },
}

impl DarkSightKind {
    /// The symbol under a creature that a turned spell of the damages `damages` strikes (the
    /// physical, the fire, the magic and the poison's): its largest kind's, the first of equal
    /// ones (**hypothesis**: the event's `+0x44` names the kind by the symbols' order).
    pub fn turned(damages: [f32; 4]) -> Self {
        let largest = (1..4).fold(0, |best, kind| {
            if damages[kind] > damages[best] {
                kind
            } else {
                best
            }
        });
        Self::Symbol([0, 2, 1, 3][largest])
    }
}

/// The sights' textures: the circle's, the fear's, the four kinds' symbols, the crackle's
/// lightning (a grid of 2 by 2) and the glow that the crackle shines in.
pub const DARK_CIRCLE: &str = "FX_MAGICCIRCLE04";
pub const DARK_FEAR: &str = "FXGROUND_FEAR";
pub const DARK_SYMBOLS: [&str; 4] = [
    "FXGROUND_PHYSISCH",
    "FXGROUND_MAGISCH",
    "FXGROUND_FEUER",
    "FXGROUND_GIFT",
];
pub const DARK_LIGHTNING: &str = "PARTICLE_LIGHTNING01";
pub const DARK_LIGHTNING_GRID: u8 = 2;
pub const DARK_GLOW: &str = "PARTICLE_GLOW03";
/// The light of every sight of the class (`+0x9C`), and its flat quads' half side.
pub const DARK_SIGHT_LIGHT: f32 = 200.0;
pub const DARK_SIGHT_HALF: f32 = 40.0;
const DARK_SIGHT_COUNT: usize = 153;

/// A flat quad of a sight: its texture, its turn, its colour, and whether it is added whole
/// (`ONE`, `ONE`) rather than laid over by its alpha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DarkFlat {
    pub texture: &'static str,
    pub turn: f32,
    pub colour: [f32; 4],
    pub whole: bool,
}

/// A sight of the Dark Elf's hit sparks' class that is no hit (864, its start `0x794CE0`, run
/// `0x7946A0` and draw `0x794820`; #2923): its kind, its particles, its clock, its time and its
/// fade.
#[derive(Clone, Debug, PartialEq)]
pub struct DarkSight {
    pub kind: DarkSightKind,
    pub system: System,
    clock: f32,
    time: f32,
    fade: f32,
}

impl DarkSight {
    /// A sight of `kind`, the circle and the crackle of `seconds` (the event's `+0x2C`).
    pub fn new(kind: DarkSightKind, seconds: f32) -> Self {
        Self {
            kind,
            system: System::new(DARK_SIGHT_COUNT),
            clock: 0.0,
            time: seconds,
            fade: 1.0,
        }
    }

    /// The crackle's layer: the life −800 a second (0.32 s).
    pub fn layers() -> [Layer; 1] {
        [Layer {
            life: -800.0,
            ..Layer::default()
        }]
    }

    /// The crackle's block: the size 4 ± 3, any angle, one every 0.02 s at the detail 2.
    pub fn block() -> Block {
        Block {
            size: spread(4.0, 3.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            interval: 0.02,
            ..Block::default()
        }
    }

    /// The crackle's colour at a bolt's life `life`, 0 to 255, opaque: `(i, i/2, i/2)` red or
    /// `(i, i, i/2)` yellow of `i` its life whole (`0x794E8F`, `0x794F60`).
    pub fn crackle_colour(red: bool, life: f32) -> [f32; 4] {
        let i = life.clamp(0.0, 255.0).floor();
        let half = (i / 2.0).floor();
        let [r, g, b] = if red { [i, half, half] } else { [i, i, half] };
        [r / 255.0, g / 255.0, b / 255.0, 1.0]
    }

    /// Its run of `dt` seconds (`0x7946A0`): the circle stands past its time; the symbols fade by
    /// 0.75 a second; the crackle's bolts age and come while its time runs, and it ends with the
    /// last. Whether it lives.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) -> bool {
        match self.kind {
            DarkSightKind::Circle => {
                self.clock += dt;
                self.clock <= self.time
            }
            DarkSightKind::Symbol(_) | DarkSightKind::Fear => {
                self.clock += dt;
                self.fade -= 0.75 * dt;
                self.fade >= 0.0
            }
            DarkSightKind::Crackle { .. } => {
                let layers = Self::layers();
                self.system.update(dt, &layers);
                let lives = if self.clock < self.time {
                    self.system
                        .emit(&[Self::block()], &layers, DARK_SIGHT_COUNT, dice);
                    true
                } else {
                    !self.system.particles.is_empty()
                };
                self.clock += dt;
                lives
            }
        }
    }

    /// Its flat quad of the half side [`DARK_SIGHT_HALF`] (`0x7631E0`): the circle white, added
    /// whole, turning a radian a second; a symbol white at the alpha of its fade, laid over,
    /// turning a radian a second, the fear's four; none for the crackle.
    pub fn flat(&self) -> Option<DarkFlat> {
        let faded = [1.0, 1.0, 1.0, (255.0 * self.fade.max(0.0)).floor() / 255.0];
        match self.kind {
            DarkSightKind::Circle => Some(DarkFlat {
                texture: DARK_CIRCLE,
                turn: self.clock,
                colour: [1.0; 4],
                whole: true,
            }),
            DarkSightKind::Symbol(kind) => Some(DarkFlat {
                texture: DARK_SYMBOLS[usize::from(kind.min(3))],
                turn: self.clock,
                colour: faded,
                whole: false,
            }),
            DarkSightKind::Fear => Some(DarkFlat {
                texture: DARK_FEAR,
                turn: 4.0 * self.clock,
                colour: faded,
                whole: false,
            }),
            DarkSightKind::Crackle { .. } => None,
        }
    }

    /// The crackle's glow at its place (`0x762E10` of the style 5): its half side `7 + 2·r` of a
    /// roll `r` of 0 to 1, and its colour, (255, 64, 64) or (255, 255, 64); none for the others.
    pub fn glow(&self, roll: f32) -> Option<(f32, [f32; 4])> {
        match self.kind {
            DarkSightKind::Crackle { red } => {
                let colour = if red {
                    [1.0, 64.0 / 255.0, 64.0 / 255.0, 1.0]
                } else {
                    [1.0, 1.0, 64.0 / 255.0, 1.0]
                };
                Some((7.0 + 2.0 * roll, colour))
            }
            _ => None,
        }
    }
}

/// The gun's fire's textures (1172, `cParticleSystem_gunfire`, its constructor `0x7C3200`), one
/// at random for each flash (`rand() % 4`, its start `0x7C3AC0`).
pub const GUNFIRE_TEXTURES: [&str; 4] = [
    "particle_gunfire01",
    "particle_gunfire02",
    "particle_gunfire03",
    "particle_gunfire04",
];
/// How long a flash shows (its run `0x7C38C0`), its world light's radius, and how far along its
/// shot from its place its Direct3D light stands (**hypothesis**: `+0x2C` times 5).
pub const GUNFIRE_LIFE: f32 = 0.1;
pub const GUNFIRE_LIGHT: f32 = 300.0;
pub const GUNFIRE_LIGHT_AHEAD: f32 = 5.0;

/// A quad of the gun's fire in its own frame, the shot along its `y` and its third coordinate
/// its `z`: its corners in order about it, its texture's points (the flame's tip at the texture's
/// top, forward) and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunfireQuad {
    pub corners: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    pub colour: [f32; 4],
}

/// The gun's fire's four quads (its constructor's 24 vertices, `0x7C3200`), lit by their own
/// colours and added whole (`ONE`, `ONE`): a narrow flame of (255, 176, 159), flat (`z` 0) of the
/// half width 5 and upright (`x` 0) of the half height 10, from 2.5 behind its place to 12.5
/// ahead, and about it a wide one of a grey of 160, of the half sides 10, from 5 behind to 25
/// ahead. One corner of its narrow flat quad lies 12.5 behind in the original's table, read as a
/// slip of its 2.5 (**hypothesis**).
pub fn gunfire_quads() -> [GunfireQuad; 4] {
    let warm = [1.0, 176.0 / 255.0, 159.0 / 255.0, 1.0];
    let grey = [160.0 / 255.0, 160.0 / 255.0, 160.0 / 255.0, 0.0];
    let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    let flat = |half: f32, (back, ahead): (f32, f32)| {
        [
            [-half, back, 0.0],
            [half, back, 0.0],
            [half, ahead, 0.0],
            [-half, ahead, 0.0],
        ]
    };
    let upright = |half: f32, (back, ahead): (f32, f32)| {
        [
            [0.0, back, -half],
            [0.0, back, half],
            [0.0, ahead, half],
            [0.0, ahead, -half],
        ]
    };
    let narrow = (-2.5, 12.5);
    let wide = (-5.0, 25.0);
    [
        (flat(5.0, narrow), warm),
        (upright(10.0, narrow), warm),
        (flat(10.0, wide), grey),
        (upright(10.0, wide), grey),
    ]
    .map(|(corners, colour)| GunfireQuad {
        corners,
        uvs,
        colour,
    })
}

/// The gun's fire's scale by the gun's type (the event's `+0x38`, its start `0x7C3AC0`): the
/// pistols 1855 2, 1856 0.7 and 1857 1.4, every other gun 1.
pub fn gunfire_scale(gun: Option<u32>) -> f32 {
    match gun {
        Some(1855) => 2.0,
        Some(1856) => 0.7,
        Some(1857) => 1.4,
        _ => 1.0,
    }
}

/// The texture of a flash, by `rand() % 4` (its start `0x7C3AC0`).
pub fn gunfire_texture(dice: &mut impl Dice) -> &'static str {
    let index = usize::try_from(dice.below(4)).unwrap_or(0);
    GUNFIRE_TEXTURES
        .get(index)
        .copied()
        .unwrap_or(GUNFIRE_TEXTURES[0])
}

/// The shot's impact's texture (1151, `cParticleSystem_shoot_impact`, its constructor
/// `0x7B9020`) and its particles (all of its 200 at once).
pub const SHOOT_IMPACT_TEXTURE: &str = "particle_dots03";
const SHOOT_IMPACT_COUNT: usize = 200;

/// A shot's impact at the struck creature along the shot's `direction` (its frame's, the third
/// coordinate up; its start `0x7B9180` and run `0x7B90B0`): every particle at once at its first
/// run, of a buoyancy of 30 ± 5, so that it falls, a size of 5 ± 1 growing by 4 a second, turned
/// by π ± π, the velocity 120 along the shot ± 40 on each axis and the place ± 5, drawn back to
/// its place by 80 a second, living 0.73 s (the life's rate −350); laid over by its alpha, turned
/// and tinted by the night (the flags `0x4C`), in its red ramp (its `+0x3C` 0) from (254, 12, 0)
/// opaque to (164, 3, 0) at 164 over 124 entries, to (137, 3, 0) at 139 over 61 and to nothing
/// over 71; no light.
pub fn shoot_impact(direction: [f32; 3], dice: &mut impl Dice) -> Burst {
    let length = direction.iter().map(|v| v * v).sum::<f32>().sqrt();
    let along: [f32; 3] = if length > f32::EPSILON {
        direction.map(|v| 120.0 * v / length)
    } else {
        [0.0; 3]
    };
    let block = Block {
        buoyancy: spread(30.0, 5.0),
        size: spread(5.0, 1.0),
        angle: spread(std::f32::consts::PI, std::f32::consts::PI),
        velocity: spread(along, [40.0; 3]),
        offset: spread([0.0; 3], [5.0; 3]),
        ..Block::default()
    };
    let particles = (0..SHOOT_IMPACT_COUNT)
        .map(|_| Particle {
            place: spread_3(block.offset, dice),
            velocity: spread_3(block.velocity, dice),
            buoyancy: spread_f32(block.buoyancy, dice),
            size: spread_f32(block.size, dice),
            life: 255.0,
            angle: spread_f32(block.angle, dice),
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        })
        .collect();
    let red = |r: f32, g: f32, a: f32| [r / 255.0, g / 255.0, 0.0, a / 255.0];
    Burst {
        texture: SHOOT_IMPACT_TEXTURE,
        grid: 1,
        blend: Blend::Over,
        layer: Layer {
            life: -350.0,
            size: 4.0,
            pull: 80.0,
            ..Layer::default()
        },
        ramp: Ramp::new(
            red(254.0, 12.0, 255.0),
            &[
                (red(164.0, 3.0, 164.0), 124),
                (red(137.0, 3.0, 139.0), 61),
                (red(137.0, 3.0, 0.0), 71),
            ],
        ),
        particles,
        ground: None,
        light: 0.0,
        tinted: true,
        stream: None,
    }
}

/// The goblin mages' ball's impact's textures (786, `cParticleSystem_goblinimpact`, its
/// constructor `0x774670`): the cracks' lightning, a 2 × 2 grid of bolts, the glow and the
/// streaks.
pub const GOBLIN_IMPACT_CRACKS: &str = "PARTICLE_LIGHTNING01";
pub const GOBLIN_IMPACT_GLOW: &str = "PARTICLE_GLOW03";
pub const GOBLIN_IMPACT_STREAKS: &str = "PARTICLE_LINE01";
/// Its particles at most, and the radius of its world light, every variant's (`+0x9C`).
const GOBLIN_IMPACT_COUNT: usize = 200;
pub const GOBLIN_IMPACT_LIGHT: f32 = 200.0;
/// Its glow's colour (160, 176, 255), added whole.
pub const GOBLIN_IMPACT_GLOW_COLOUR: [f32; 4] = [160.0 / 255.0, 176.0 / 255.0, 1.0, 1.0];
/// The streaks' half width by their size (the draw's factor 0.125).
pub const GOBLIN_STREAK_WIDTH: f32 = 0.125;

/// What a goblin mages' ball's landing makes (the event's `+0x38`): its impact at each hostile it
/// strikes (the variant 0, `0x5AED3E`), or, landing on no creature, a summoning at its own place
/// (`0x5A7531`): the variant 2 for a caster of the type 144, 3 for 143, else 1, of which the
/// variant 1 alone draws its streaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GoblinLanding {
    Hit,
    Summons(u8),
}

impl GoblinLanding {
    /// A miss's variant by its caster's type.
    pub fn missed_by(caster: u32) -> Self {
        match caster {
            144 => Self::Summons(2),
            143 => Self::Summons(3),
            _ => Self::Summons(1),
        }
    }

    /// The creature a miss summons, by its variant (`0x5B2600`'s action 1): the god's child 145,
    /// the undead goblin 142, else the goblin warrior 76.
    pub fn summoned(self) -> Option<u32> {
        match self {
            Self::Hit => None,
            Self::Summons(2) => Some(145),
            Self::Summons(3) => Some(142),
            Self::Summons(_) => Some(76),
        }
    }

    /// The item that the summoned creature of the type `creature` takes into its right hand (the
    /// slot 13), made by the item maker at its level, the creature then a boss by its flags word's
    /// bit `0x80000` alone, at its level (`0x5B2600`'s action 1, `0x5B45CD` to `0x5B4670`): the
    /// god's child 145 the magic wand 1850; none for the others, made as their types make them.
    pub fn summoned_wand(creature: u32) -> Option<u32> {
        (creature == 145).then_some(1850)
    }
}

/// The goblin mages' ball's impact (786, `cParticleSystem_goblinimpact`, its start `0x774C40`, run
/// `0x774730` and draw `0x774910`; docs/re/effects.md, "The goblin mages' ball"): its variant,
/// its particles, the glow's half side that falls from 20 by 5 a second (`+0x20AC`) and its turn
/// (`+0x20A4`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GoblinImpact {
    pub landing: GoblinLanding,
    pub system: System,
    pub glow: f32,
    turn: f32,
}

/// How much its glow's half side falls a second, and how fast its turn grows.
const GOBLIN_GLOW_FALLS: f32 = 5.0;
const GOBLIN_TURNS: f32 = 10.0;
/// How long after a miss its creature is made: once its turn passes π (`0x774730`'s action 1).
pub const GOBLIN_SUMMONS: f32 = std::f32::consts::PI / GOBLIN_TURNS;
/// The radius of the circle a miss's streaks are traced along.
const GOBLIN_RING: f32 = 15.0;

impl GoblinImpact {
    /// An impact of `landing` at its start: its glow's half side 20, its turn 0.
    pub fn new(landing: GoblinLanding) -> Self {
        Self {
            landing,
            system: System::new(GOBLIN_IMPACT_COUNT),
            glow: 20.0,
            turn: 0.0,
        }
    }

    /// Its layer: a hit's cracks live about 1 s (the life's rate −256), a miss's streaks 2.55 s
    /// (−100) shrinking by 10 a second.
    pub fn layer(&self) -> Layer {
        match self.landing {
            GoblinLanding::Hit => Layer {
                life: -256.0,
                ..Layer::default()
            },
            GoblinLanding::Summons(_) => Layer {
                life: -100.0,
                size: -10.0,
                ..Layer::default()
            },
        }
    }

    /// Its block: a hit's crack of a size 30 ± 8 turned by π ± π, one of the grid's four frames at
    /// random, every 0.01 s; a miss's streak of a size 40 ± 10 every 0.004 s, at its turn's point
    /// of the circle of 15 ([`Self::update`]); the variants 2 and 3 emit none.
    pub fn block(&self) -> Option<Block> {
        match self.landing {
            GoblinLanding::Hit => Some(Block {
                size: spread(30.0, 8.0),
                angle: spread(std::f32::consts::PI, std::f32::consts::PI),
                interval: 0.01,
                frames: 4,
                ..Block::default()
            }),
            GoblinLanding::Summons(1) => Some(Block {
                size: spread(40.0, 10.0),
                interval: 0.004,
                ..Block::default()
            }),
            GoblinLanding::Summons(_) => None,
        }
    }

    /// Its ramp: a hit's pale blue (0.6, 0.8, 1.0) showing over the first 25 entries of its
    /// life, its alpha rising from 0 over 10 and falling to 0 over 15; a miss's blue (0.39, 0.39,
    /// 1.0) rising over 10, held over 200 and fading over 46.
    pub fn ramp(&self) -> Ramp {
        match self.landing {
            GoblinLanding::Hit => {
                let blue = |a: f32| [0.6, 0.8, 1.0, a];
                Ramp::new(
                    blue(0.0),
                    &[(blue(1.0), 10), (blue(0.0), 15), (blue(0.0), 231)],
                )
            }
            GoblinLanding::Summons(_) => {
                let blue = |a: f32| [0.390_625, 0.390_625, 1.0, a];
                Ramp::new(
                    blue(0.0),
                    &[(blue(1.0), 10), (blue(1.0), 200), (blue(0.0), 46)],
                )
            }
        }
    }

    /// Runs it `dt` seconds on: a hit ages its cracks and makes them while its glow's half side
    /// stays above 10, which falls by 5 a second; a miss ages its streaks and makes them along
    /// its circle while its turn, growing by 10 a second, stays below 2π. The original sets its
    /// block's offset to the turn's point once a frame, so that a frame's streaks stand together;
    /// they are born here along the turn's way in the frame, as at any frame's rate
    /// (**estimate**).
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [self.layer()];
        self.system.update(dt, &layers);
        match self.landing {
            GoblinLanding::Hit => {
                if self.glow > 10.0
                    && let Some(block) = self.block()
                {
                    self.system
                        .emit(&[block], &layers, GOBLIN_IMPACT_COUNT, dice);
                }
                self.glow -= GOBLIN_GLOW_FALLS * dt;
            }
            GoblinLanding::Summons(_) => {
                if self.turn < std::f32::consts::TAU {
                    let ring =
                        |turn: f32| [GOBLIN_RING * turn.cos(), GOBLIN_RING * turn.sin(), 0.0];
                    if let Some(block) = self.block() {
                        let way = (
                            ring((self.turn - GOBLIN_TURNS * dt).max(0.0)),
                            ring(self.turn),
                        );
                        self.system.emit_along(
                            &[block],
                            &layers,
                            GOBLIN_IMPACT_COUNT,
                            way,
                            dt,
                            dice,
                        );
                    }
                    self.turn += GOBLIN_TURNS * dt;
                }
            }
        }
    }

    /// Whether it is over: a hit once its glow's half side reaches 10 (2 s), at once; a miss once
    /// its turn has passed 2π and its last streak is gone.
    pub fn done(&self) -> bool {
        match self.landing {
            GoblinLanding::Hit => self.glow <= 10.0,
            GoblinLanding::Summons(_) => {
                self.turn >= std::f32::consts::TAU && self.system.particles.is_empty()
            }
        }
    }
}

/// The bleed's droplets' texture (772, `cParticleSystem_bleed`, its draw `0x76AFF0`).
pub const BLEED_TEXTURE: &str = "PARTICLE_DOTS03";

/// The colour of a creature's blood (`0x427160`), of 1: by its gib set (`items.pak +0x6F`) green,
/// black, the bones' brown or a pale blue, else red; black for a type outside the categories 2,
/// 3 and `0x20` (`+0x2E`).
pub fn blood_colour(category: u8, gib_set: u8) -> [f32; 3] {
    let [r, g, b]: [u8; 3] = if !matches!(category, 2 | 3 | 0x20) {
        [0, 0, 0]
    } else {
        match gib_set {
            1 => [0, 170, 0],
            2 => [17, 17, 17],
            3 => [115, 86, 35],
            4 => [171, 190, 205],
            _ => [170, 0, 0],
        }
    };
    [r, g, b].map(|c| f32::from(c) / 255.0)
}

/// Whether a blow of `damage` bleeds a creature of the health `most` at its most: one that does
/// damage, a fiftieth of that at least (`0x532617`, `0x549460(1)`).
pub fn blow_bleeds(damage: u32, most: u32) -> bool {
    damage > 0 && f64::from(damage) >= f64::from(most) / 50.0
}

/// The droplets of a bleed at most at once.
const BLEED_COUNT: usize = 50;

/// A blow's bleed (772, `cParticleSystem_bleed`, its start `0x76B060` and run `0x76AEF0`;
/// docs/re/effects.md, "The bleed and the parade"): from about the struck creature's neck, its
/// fifty droplets of its blood spray out sideways in one direction at 50 to 80 a second, falling,
/// tumbling, swelling from 8 to about 14 and fading in 0.43 s, riding with the creature.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Bleed {
    pub system: System,
    burst: Option<Block>,
}

impl Bleed {
    /// A bleed, its direction, its speed and the place it sprays from rolled once.
    pub fn new(dice: &mut impl Dice) -> Self {
        let mut roll = || f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
        let (angle, speed) = (std::f32::consts::TAU * roll(), 50.0 + 30.0 * roll());
        let offset = [
            roll() * 12.0 - 6.0,
            roll() * 12.0 - 6.0,
            roll() * 30.0 - 30.0,
        ];
        Self {
            system: System::new(BLEED_COUNT),
            burst: Some(Block {
                buoyancy: spread(60.0, 0.0),
                size: spread(8.0, 3.0),
                angle: spread(std::f32::consts::PI, std::f32::consts::PI),
                velocity: spread([speed * angle.cos(), speed * angle.sin(), 0.0], [40.0; 3]),
                offset: spread(offset, [3.0; 3]),
                ..Block::default()
            }),
        }
    }

    /// Its droplets' layer: the life by −600 a second (0.425 s), the size by +15.
    fn layer() -> Layer {
        Layer {
            life: -600.0,
            size: 15.0,
            ..Layer::default()
        }
    }

    /// A run of `dt` seconds: its burst at the first, then its droplets age.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        if let Some(block) = self.burst.take() {
            self.system.burst(&block, BLEED_COUNT, BLEED_COUNT, dice);
            return;
        }
        self.system.update(dt, &[Self::layer()]);
    }

    /// Whether its last droplet is gone.
    pub fn done(&self) -> bool {
        self.burst.is_none() && self.system.particles.is_empty()
    }
}

/// The texture of a blow's blood splashes and the side of its grid of frames (`0x7A58E0`,
/// `0x7A59E0`).
pub const SPLASH_TEXTURE: &str = "FX_BLOB_ALL";
pub const SPLASH_GRID: u8 = 2;
/// The splashes at most at once (`0x5A0C50`'s count for the type 903).
const SPLASH_COUNT: usize = 100;
/// The seconds for which the splashes fall (`0x7A5970`).
const SPLASH_FALLS: f32 = 1.1;

/// Whether a bleed of a creature of the gib set `gib_set` leaves its splashes on the ground as
/// it ends (`0x76AEF0`): every set but 3 and 4; the setting `VIOLENCE` aside (`0x5B34A8`).
pub fn bleed_splashes(gib_set: u8) -> bool {
    !matches!(gib_set, 3 | 4)
}

/// Where a bleed's splashes lie from its place, in whole units of the world along the cells' `x`
/// and `y` (#2777): the bleed rolls two offsets of `U·30 − 15`, the one along `y` first
/// (`0x76AEF0`), and the action that makes the splashes adds each, truncated, to the bleed's
/// object's place (`0x5B34E3`); −14 to 14, and 15 either way at a roll's very end.
pub fn splash_offset(dice: &mut impl Dice) -> [f32; 2] {
    let mut roll = || {
        let unit = f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
        (unit * 30.0 - 15.0).trunc()
    };
    let y = roll();
    [roll(), y]
}

/// A blow's blood splashes on the ground (903, `FX_BLOODPUDDLE`, `cParticleSystem_bloodpuddle`,
/// its start `0x7A5C30`, run `0x7A5970` and draw `0x7A59E0`; #2773; docs/re/effects.md, "The
/// blood splashes"): for 1.1 s a blob falls every 0.04 s (the `DETAILLEVEL` 2's) within 25 of
/// its place along the ground's two axes, of a half side of 3 ± 2, turned at random, of one of
/// the texture's four frames at random, still; each lies 12.75 s (−20), in the blood's colour,
/// whole for its first 220 parts of 256 and fading over the last 36.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Splashes {
    pub system: System,
    pub ramp: Ramp,
}

impl Splashes {
    /// The splashes of the blood `colour`.
    pub fn new([r, g, b]: [f32; 3]) -> Self {
        Self {
            system: System::new(SPLASH_COUNT),
            ramp: Ramp::new(
                [r, g, b, 1.0],
                &[([r, g, b, 1.0], 220), ([r, g, b, 0.0], 36)],
            ),
        }
    }

    /// The blobs' layer: the life by −20 a second.
    fn layer() -> Layer {
        Layer {
            life: -20.0,
            ..Layer::default()
        }
    }

    /// The blobs' block (the FX event's `+0x38`, 25, its spread along the ground).
    fn block() -> Block {
        Block {
            size: spread(3.0, 2.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            offset: spread([0.0; 3], [25.0, 25.0, 0.0]),
            interval: 0.04,
            frames: 4,
            ..Block::default()
        }
    }

    /// A run of `dt` seconds: its blobs age, and new ones fall while its clock is below 1.1 s.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [Self::layer()];
        let falling = self.system.clock < SPLASH_FALLS;
        self.system.update(dt, &layers);
        if falling {
            self.system
                .emit(&[Self::block()], &layers, SPLASH_COUNT, dice);
        }
    }

    /// Whether they fell and the last is gone.
    pub fn done(&self) -> bool {
        self.system.clock >= SPLASH_FALLS && self.system.particles.is_empty()
    }
}

/// The parade's streaks, the colours of their five points from the head (`0x76C150`).
pub const PARADE_STREAKS: usize = 10;
pub const PARADE_COLOURS: [[f32; 4]; 5] = [
    [240.0 / 255.0, 209.0 / 255.0, 0.0, 1.0],
    [240.0 / 255.0, 209.0 / 255.0, 0.0, 1.0],
    [208.0 / 255.0, 177.0 / 255.0, 0.0, 191.0 / 255.0],
    [176.0 / 255.0, 145.0 / 255.0, 0.0, 127.0 / 255.0],
    [144.0 / 255.0, 113.0 / 255.0, 0.0, 63.0 / 255.0],
];
/// The streaks' speed, their drag a second, their life's fall a second and their points' places
/// along them (`0x76C2F0`).
const PARADE_SPEED: f32 = 350.0;
const PARADE_DRAG: f32 = 4.0;
const PARADE_FADE: f32 = 1000.0;
const PARADE_POINTS: [f32; 5] = [20.0, 15.0, 10.0, 5.0, 0.0];

/// A blow of no damage's parade (773, `cParticleSystem_parade`, its run `0x76C2F0` and draw
/// `0x76C630`; docs/re/effects.md, "The bleed and the parade"): ten thin golden streaks, bright at
/// their heads, burst from about the struck creature's neck, slowing, gone in a quarter of a
/// second. Each streak's five points, from its head, in the system's frame.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Parade {
    pub streaks: Vec<[[f32; 3]; 5]>,
    velocities: Vec<[f32; 3]>,
    life: f32,
}

impl Parade {
    /// A parade, its streaks along `normalise(d ± 0.2)` about `d = normalise(cos φ, sin φ, 4)`,
    /// `φ` rolled.
    pub fn new(dice: &mut impl Dice) -> Self {
        let mut roll = || f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
        let normalise = |v: [f32; 3]| {
            let length = v
                .iter()
                .map(|c| c * c)
                .sum::<f32>()
                .sqrt()
                .max(f32::EPSILON);
            v.map(|c| c / length)
        };
        let angle = std::f32::consts::TAU * roll();
        let d = normalise([angle.cos(), angle.sin(), 4.0]);
        let (mut streaks, mut velocities) = (Vec::new(), Vec::new());
        for _ in 0..PARADE_STREAKS {
            let e = normalise(std::array::from_fn(|k| d[k] + (roll() * 0.4 - 0.2)));
            streaks.push(PARADE_POINTS.map(|along| e.map(|c| c * along)));
            velocities.push(e.map(|c| c * PARADE_SPEED));
        }
        Self {
            streaks,
            velocities,
            life: 255.0,
        }
    }

    /// A run of `dt` seconds: each point moves by its streak's velocity, which loses `4 dt` of
    /// itself; the life falls by 1,000 a second.
    pub fn update(&mut self, dt: f32) {
        for (streak, velocity) in self.streaks.iter_mut().zip(&mut self.velocities) {
            for point in streak.iter_mut() {
                for k in 0..3 {
                    point[k] += velocity[k] * dt;
                }
            }
            *velocity = velocity.map(|c| c - c * PARADE_DRAG * dt);
        }
        self.life -= PARADE_FADE * dt;
    }

    /// Whether its streaks are gone (0.255 s).
    pub fn done(&self) -> bool {
        self.life <= 0.0
    }
}

/// The Gladiator's sights' textures (803, `cParticleSystem_glad_sm_cast`, its constructor
/// `0x78F640`): the sparks, the hand of god's glow (`GLOW04`, the glow style 1), the awe's auras
/// and the heroism's star (`SPARK07`, the glow style 4).
pub const GLAD_TEXTURES: [&str; 4] = [
    "PARTICLE_SPARK06",
    "PARTICLE_GLOW04",
    "FX_AURA",
    "PARTICLE_SPARK07",
];
/// The green of the sights' glows and stars (`0xFF80FF80`), and the half side of the heroism's
/// star in the models' units.
pub const GLAD_GREEN: [f32; 4] = [128.0 / 255.0, 1.0, 128.0 / 255.0, 1.0];
pub const GLAD_STAR_HALF: f32 = 20.0;
/// The bone the hand of god and the heroism stand at (the event's `+0x38` 22).
pub const GLAD_BONE: &str = "Bip01 R Finger3";

/// The sparks' ramp (`0x78FD20`): the entry `i` (`⌊i/2⌋`, `i`, `⌊i/2⌋`), pale green at a spark's
/// birth to black at its death.
pub fn glad_green() -> Ramp {
    Ramp(std::array::from_fn(|i| {
        let full = u8::try_from(i).unwrap_or(u8::MAX);
        let (i, h) = (f32::from(full) / 255.0, f32::from(full / 2) / 255.0);
        [h, i, h, 1.0]
    }))
}

/// The sparks of a sight at most at once.
const GLAD_COUNT: usize = 100;
/// The hand of god's seconds and the heroism's start and end.
const HAND_OF_GOD: f32 = 2.6;

/// The factor of the hand of god's interval at the options' detail `detail`, its class's own
/// (`0x78FD20`): 1 at 2, 0.75 at 1 and 1.1 at 0, its spark every 0.05, 0.0375 and 0.055 s
/// (docs/re/effects.md, "The Gladiator's sights", #2817).
pub fn hand_of_god_factor(detail: u8) -> f32 {
    match detail {
        0 => 1.1,
        1 => 0.75,
        _ => 1.0,
    }
}
const HEROISM: [f32; 2] = [0.65, 1.3];

/// One of the Gladiator's arts' sights (803, `cParticleSystem_glad_sm_cast`, its start
/// `0x78FD20`, run `0x78F6E0` and draw `0x78F890`; docs/re/effects.md, "The Gladiator's sights"),
/// made as the art's clip starts: the hand of god's (1012) pale green sparks shed at his right hand
/// for 2.6 s under a swelling glow; the awe's (1014) five white snowflake auras on the ground about
/// his feet, one after another; the heroism's (1015) burst of sparks from his right hand, drawn
/// back to it under a green star.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GladSight {
    art: u16,
    pub system: System,
    timers: [f32; 5],
    burst: bool,
}

impl GladSight {
    /// The sight of `art`, where it is the hand of god, the awe or the heroism.
    pub fn new(art: u16) -> Option<Self> {
        let mut timers = [0.0; 5];
        match art {
            1012 | 1015 => {}
            1014 => timers[0] = 3.0,
            _ => return None,
        }
        Some(Self {
            art,
            system: System::at_factor(
                GLAD_COUNT,
                hand_of_god_factor(DETAIL.load(Ordering::Relaxed)),
            ),
            timers,
            burst: false,
        })
    }

    /// The sparks' layer: their life by −400 a second (0.64 s), the heroism's drawn back to his
    /// hand at 400 a second each second.
    fn layer(&self) -> Layer {
        Layer {
            life: -400.0,
            pull: if self.art == 1015 { 400.0 } else { 0.0 },
            ..Layer::default()
        }
    }

    /// Runs it `dt` seconds on, its bone gone from `from` to `to` in its frame: the hand of god
    /// sheds a spark every 0.05 s within 5 of the bone, of the size `2 + 3.5 t`, left where it is
    /// born; the awe's timers fall by 2 a second, each starting the next as it passes 2.85; the
    /// heroism bursts all its sparks at the bone at 0.65 s, of the size 3.5 and the velocity
    /// up to 100 along each axis, drawn back to it.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = [self.layer()];
        match self.art {
            1012 => {
                self.system.update(dt, &layers);
                if self.system.clock < HAND_OF_GOD {
                    let block = Block {
                        size: spread(2.0 + 3.5 * self.system.clock, 0.0),
                        offset: spread([0.0; 3], [5.0; 3]),
                        interval: 0.05,
                        ..Block::default()
                    };
                    self.system
                        .emit_along(&[block], &layers, GLAD_COUNT, (from, to), dt, dice);
                }
            }
            1014 => {
                self.system.clock += dt;
                for i in 0..self.timers.len() {
                    if self.timers[i] <= 0.0 {
                        continue;
                    }
                    let was = self.timers[i];
                    self.timers[i] = (was - 2.0 * dt).max(0.0);
                    if was >= 2.85
                        && self.timers[i] < 2.85
                        && let Some(next) = self.timers.get_mut(i + 1)
                    {
                        *next = 3.0;
                    }
                }
            }
            _ => {
                self.system.update_toward(dt, &layers, to);
                if !self.burst && self.system.clock >= HEROISM[0] {
                    self.burst = true;
                    let block = Block {
                        size: spread(3.5, 0.0),
                        velocity: spread([0.0; 3], [100.0; 3]),
                        ..Block::default()
                    };
                    let first = self.system.particles.len();
                    self.system.burst(&block, GLAD_COUNT, GLAD_COUNT, dice);
                    for particle in &mut self.system.particles[first..] {
                        particle.place = std::array::from_fn(|k| particle.place[k] + to[k]);
                    }
                }
            }
        }
    }

    /// Whether it is over: the hand of god past its seconds with its last spark gone, the awe
    /// with its fifth aura gone, the heroism at 1.3 s whatever lives.
    pub fn done(&self) -> bool {
        match self.art {
            1012 => self.system.clock >= HAND_OF_GOD && self.system.particles.is_empty(),
            1014 => self.timers.iter().all(|&t| t <= 0.0),
            _ => self.system.clock > HEROISM[1],
        }
    }

    /// Its glow at the bone, the half side and whether it is the heroism's star: the hand of
    /// god's swelling by 7 a second, the heroism's from 0.65 s.
    pub fn glow(&self) -> Option<(f32, bool)> {
        match self.art {
            1012 => Some((7.0 * self.system.clock, false)),
            1015 if self.system.clock >= HEROISM[0] => Some((GLAD_STAR_HALF, true)),
            _ => None,
        }
    }

    /// The awe's auras that show: each one's half side (30 to 110 by 20), its turn (π/6 for the
    /// even ones) and its alpha, whole while its timer is above 1 and fading with it below.
    pub fn auras(&self) -> Vec<(f32, f32, f32)> {
        self.timers
            .iter()
            .zip([0.0_f32, 1.0, 2.0, 3.0, 4.0])
            .filter(|&(&timer, _)| timer > 0.0)
            .map(|(&timer, i)| {
                let turn = if i % 2.0 == 0.0 {
                    std::f32::consts::FRAC_PI_6
                } else {
                    0.0
                };
                (30.0 + 20.0 * i, turn, timer.min(1.0))
            })
            .collect()
    }
}

/// The Gladiator's heroic courage's rings' textures (842, its constructor `0x78E910`): the five
/// rings `FX_RINGX1` to `FX_RINGX5` and the glow `FX_RINGXGLOW` under them, each drawn as a flat
/// square of [`GLAD_RINGS_HALF`].
pub const GLAD_RINGS_TEXTURES: [&str; 6] = [
    "FX_RINGX1",
    "FX_RINGX2",
    "FX_RINGX3",
    "FX_RINGX4",
    "FX_RINGX5",
    "FX_RINGXGLOW",
];
/// The dagger stare's rays' texture (842's `+0x2580`), of [`GLAD_RAYS_SEGMENTS`] segments a ring.
pub const GLAD_RAYS_TEXTURE: &str = "FX_GRADIENT3";
pub const GLAD_RAYS_SEGMENTS: u16 = 15;
/// The half side of each of the heroic courage's squares, in the models' units (`0x78ED70`).
pub const GLAD_RINGS_HALF: f32 = 75.0;
/// Every 842's light (`+0x9C`).
pub const GLAD_RINGS_LIGHT: f32 = 200.0;
/// The heroic courage's ramp's dim blue (32, 32, 128) and its pulse's raise at its peak, (144,
/// 144, 80) more (the floats 176 at `0x898298` and 208 at `0x898294`).
const COURAGE_DIM: [f32; 3] = [32.0, 32.0, 128.0];
const COURAGE_PULSE: [f32; 3] = [144.0, 144.0, 80.0];
/// The entries of the clock a second and of the lag of each ring behind the one within it (the
/// floats 100 at `0x890998` and −100 at `0x892120`, the ring's index times 40).
const COURAGE_ENTRIES: f32 = 100.0;
const COURAGE_LAG: i64 = 40;
/// The dagger stare's three rings' first values, how fast each grows a second and where it goes
/// back to 0 (the float 40 at `0x890974`), and its radii's inner and outer offsets
/// (`0x89076C`, `0x8907D0`).
const STARE_STARTS: [f32; 3] = [0.0, -5.0, -10.0];
const STARE_GROWS: f32 = 40.0;
const STARE_INNER: f32 = 10.0;
const STARE_OUTER: f32 = 50.0;
/// The dagger stare's rays' colour at their brightest, (128, 96, 32) (`0x892118`, `0x896770`).
const STARE_COLOUR: [f32; 3] = [128.0, 96.0, 32.0];

/// The Gladiator's rings under the bearer of his heroic courage (1015) or his dagger stare (1016)
/// (842 of the value 1015 or 1016, its start `0x78F180`, run `0x78EA70` and draw `0x78ED70`;
/// docs/re/effects.md, "The hit sparks"), lying for the art's effect's seconds: the heroic
/// courage's dim blue disc of five rings and a glow, a pale pulse running out across it every 2.56
/// s; the dagger stare's three orange-yellow rings of rays swelling out to the radius 90 every
/// second. No particle.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GladRings {
    /// The art, 1015 or 1016.
    pub art: u16,
    /// Its clock and its seconds, the effect's.
    pub clock: f32,
    pub seconds: f32,
    /// The dagger stare's three rings' values, each from 0 to 40 (`+0x20AC`…).
    values: [f32; 3],
}

impl GladRings {
    /// The rings of `art` for `seconds`, where it is the heroic courage or the dagger stare.
    pub fn new(art: u16, seconds: f32) -> Option<Self> {
        matches!(art, 1015 | 1016).then_some(Self {
            art,
            clock: 0.0,
            seconds,
            values: STARE_STARTS,
        })
    }

    /// Runs it `dt` seconds on: its clock, and each of the dagger stare's values by 40 a second,
    /// back to 0 once it passes 40; whether it still lies (`0x78EA70`).
    pub fn update(&mut self, dt: f32) -> bool {
        self.clock += dt;
        for value in &mut self.values {
            *value += STARE_GROWS * dt;
            if *value > STARE_GROWS {
                *value = 0.0;
            }
        }
        self.clock <= self.seconds
    }

    /// The heroic courage's six squares' colours, the five rings' and then the glow's, in 0 to 1:
    /// the ring `k` in the ramp's entry `(⌊100·t⌋ − 40·k) mod 256`, the glow in `⌊100·t⌋ mod 256`
    /// (`0x78ED70`); `None` for the dagger stare.
    pub fn courage(&self) -> Option<[[f32; 4]; 6]> {
        if self.art != 1015 {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a clock of some seconds times 100, its whole part, as `__ftol` takes it"
        )]
        let now = (self.clock * COURAGE_ENTRIES).clamp(0.0, 1.0e9) as i64;
        let lags: [i64; 6] = [0, 1, 2, 3, 4, 0];
        Some(lags.map(|k| {
            courage_entry(u8::try_from((now - COURAGE_LAG * k).rem_euclid(256)).unwrap_or(0))
        }))
    }

    /// The dagger stare's rings that show: each one's inner and outer radius, `v + 10` and
    /// `v + 50`, and its colour `(⌊128·s⌋, ⌊96·s⌋, ⌊32·s⌋)`, `s = sin(π·(1 − v/40)²)`, of each
    /// value `v` of 0 or more (`0x78EA70`, `0x78ED70`); none for the heroic courage.
    pub fn rays(&self) -> Vec<(f32, f32, [f32; 4])> {
        if self.art != 1016 {
            return Vec::new();
        }
        self.values
            .iter()
            .filter(|&&value| value >= 0.0)
            .map(|&value| {
                let s = (std::f32::consts::PI * (1.0 - value / STARE_GROWS).powi(2)).sin();
                let [r, g, b] = STARE_COLOUR.map(|top| (top * s).trunc().max(0.0) / 255.0);
                (value + STARE_INNER, value + STARE_OUTER, [r, g, b, 1.0])
            })
            .collect()
    }
}

/// The heroic courage's ramp's entry `entry`, of 0 to 255 (`0x78F180`): the dim blue outside 64
/// to 191, and within them the pulse `dim + raise·cos((i − 128)·π/128)`, its peak at 128.
fn courage_entry(entry: u8) -> [f32; 4] {
    let c = if (64..=191).contains(&entry) {
        (f32::from(entry.abs_diff(128)) * std::f32::consts::PI / 128.0).cos()
    } else {
        0.0
    };
    let channel = |k: usize| (COURAGE_DIM[k] + COURAGE_PULSE[k] * c).trunc() / 255.0;
    [channel(0), channel(1), channel(2), 1.0]
}

/// The domination's textures (857, `cParticleSystem_beherrschung`, its constructor `0x79D480`):
/// the band's runes laid over, their red glow added, and the glow at the band's head.
pub const DOMINATION_TEXTURES: [&str; 3] =
    ["FX_TRIBALS_VAMP", "FX_TRIBALS_VAMP_G", "PARTICLE_GLOW03"];
/// The domination's band: its segments (31 pairs of vertices, its texture twice round it) and
/// its half height, in the models' units.
pub const DOMINATION_SEGMENTS: u8 = 30;
pub const DOMINATION_HALF_HEIGHT: f32 = 7.5;
/// The glow at the band's head: its colour (`0xFFFF4848`), its half side at the full growth and
/// the Direct3D light's colour that goes with it (`0x79D480`, `0x642B90`).
pub const DOMINATION_GLOW: [f32; 4] = [1.0, 72.0 / 255.0, 72.0 / 255.0, 1.0];
pub const DOMINATION_GLOW_HALF: f32 = 13.0;
pub const DOMINATION_LIGHT: [f32; 3] = [1.0, 0.28, 0.28];

/// The Vampiress's domination's ring (1024, 1025; 857, `cParticleSystem_beherrschung`, its start
/// `0x79DBF0`, run `0x79D610` and draw `0x79D770`; docs/re/effects.md, "The Vampiress's
/// domination and raising"): a band of runes about the dominated creature's neck, of its size's
/// radius and 15 high, growing up from nothing over a second, turning counterclockwise on the
/// screen at 0.5 rad a second and swelling by a tenth once a second, a bright red band of twelve
/// columns with a glow at its head sweeping round it the other way; for the domination's seconds,
/// then it shrinks away over a second. No particle.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Domination {
    clock: f32,
    seconds: f32,
    radius: f32,
    turn: f32,
    phase: f32,
    growth: f32,
    stage: u8,
}

impl Domination {
    /// A ring of `seconds`, the domination's, about a creature of the size `radius`
    /// (`items.pak +0x14`, 50 for 0).
    pub fn new(seconds: f32, radius: f32) -> Self {
        Self {
            clock: 0.0,
            seconds,
            radius,
            turn: 0.0,
            phase: 0.0,
            growth: 0.0,
            stage: 0,
        }
    }

    /// A run of `dt` seconds: its clock; its turn up by 0.5 a second and its phase down by as
    /// much, both wrapped; grown by 1 a second to 1, held until its seconds, shrunk by 1 a second.
    pub fn update(&mut self, dt: f32) {
        use std::f32::consts::TAU;
        self.clock += dt;
        self.turn = (self.turn + 0.5 * dt).rem_euclid(TAU);
        self.phase = (self.phase - 0.5 * dt).rem_euclid(1.0);
        match self.stage {
            0 => {
                self.growth += dt;
                if self.growth >= 1.0 {
                    self.growth = 1.0;
                    self.stage = 1;
                }
            }
            1 if self.clock >= self.seconds => self.stage = 2,
            1 => {}
            _ => self.growth -= dt,
        }
    }

    /// Whether it has shrunk away.
    pub fn done(&self) -> bool {
        self.stage == 2 && self.growth <= 0.0
    }

    /// Its radius, swelling by a tenth once a second (`0x768790`).
    pub fn radius(&self) -> f32 {
        self.radius * (1.0 + 0.1 * beat(self.clock))
    }

    /// Its growth, its height's share and its glow's.
    pub fn growth(&self) -> f32 {
        self.growth.max(0.0)
    }

    /// Its turn about the upright, which takes a point at the angle `a` of the band (`sin a`,
    /// `cos a`) to the angle `a + turn`.
    pub fn turn(&self) -> f32 {
        self.turn
    }

    /// The grey of the band's column `column` (0 to 30) in its glowing strip: 255 at its head's
    /// column `⌊31·phase⌋`, 20 less for each column after it, held at 15 from the twelfth on.
    pub fn grey(&self, column: u8) -> f32 {
        let columns = i32::from(DOMINATION_SEGMENTS) + 1;
        // The head's column of the phase in [0, 1), within the band's 31.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the phase lies in [0, 1), its column below 31"
        )]
        let head = ((self.phase * 31.0) as i32).clamp(0, columns - 1);
        let after = (i32::from(column) - head).rem_euclid(columns);
        f32::from(u8::try_from((255 - 20 * after).max(15)).unwrap_or(15)) / 255.0
    }

    /// The angle on the band of its head's glow, `2π·phase + turn`.
    pub fn glow_angle(&self) -> f32 {
        std::f32::consts::TAU * self.phase + self.turn
    }
}

/// The raising's textures (866, `cParticleSystem_liveundead`, its constructor `0x79E180`): the
/// pentagram and the ring of runes laid over, and their red glows added.
pub const RAISING_TEXTURES: [&str; 4] = [
    "FX_PENTA",
    "FX_TRIBALS3_VAMP",
    "FX_PENTA_G",
    "FX_TRIBALS3_VAMP_G",
];
/// The half sides of the pentagram and of the ring, in the models' units.
pub const RAISING_HALVES: [f32; 2] = [30.0, 40.0];

/// The Vampiress's raising's sight (1034; 866, `cParticleSystem_liveundead`, its start
/// `0x79E5D0`, run `0x79E250` and draw `0x79E300`; docs/re/effects.md, "The Vampiress's domination
/// and raising"): a pentagram inside a ring of runes flat on the ground under the rising dead,
/// both glowing red, the pentagram turning counterclockwise on the screen at 2 rad a second and
/// the ring the other way; up in a third of a second, gone in 1.33 s more. No particle.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Raising {
    turn: f32,
    fade: f32,
    rising: bool,
}

impl Default for Raising {
    fn default() -> Self {
        Self {
            turn: 0.0,
            fade: 0.0,
            rising: true,
        }
    }
}

impl Raising {
    /// A run of `dt` seconds: its turn up by 2 a second, wrapped; its fade up by 3 a second to
    /// 1, then down by 0.75 a second.
    pub fn update(&mut self, dt: f32) {
        self.turn = (self.turn + 2.0 * dt).rem_euclid(std::f32::consts::TAU);
        if self.rising {
            self.fade += 3.0 * dt;
            if self.fade >= 1.0 {
                self.fade = 1.0;
                self.rising = false;
            }
        } else {
            self.fade -= 0.75 * dt;
        }
    }

    /// Whether it has faded out.
    pub fn done(&self) -> bool {
        !self.rising && self.fade < 0.0
    }

    /// Its fade, the pentagram's and the ring's alpha and their glows' grey, `⌊255·fade⌋`.
    pub fn fade(&self) -> f32 {
        (255.0 * self.fade.clamp(0.0, 1.0)).floor() / 255.0
    }

    /// The pentagram's turn; the ring turns by minus it.
    pub fn turn(&self) -> f32 {
        self.turn
    }
}

/// The Vampiress's casts' sights (863, `cParticleSystem_vamp_sm_cast`, its constructor
/// `0x7915C0`, start `0x791FB0`, run `0x7918D0` and draw `0x791AB0`; docs/re/effects.md, "The
/// Vampiress's casts"): the claws' glows, the bats' sparks and the bats' runes, the plain and the
/// glowing ring.
pub const VAMP_CLAW_TEXTURE: &str = "PARTICLE_GLOW03";
pub const VAMP_SPARK_TEXTURE: &str = "PARTICLE_SPARK07";
pub const VAMP_RUNES: [&str; 2] = ["FX_TRIBALS2_VAMP", "FX_TRIBALS2_VAMP_G"];

/// The Vampiress's change's ribbons (the case 0 of 863, her 1022 and 1023): their particles'
/// texture of a 2 × 2 grid, the head's glow and spark, the model whose bone they follow and that
/// bone, its clip's length where the model gives none (**hypothesis**: the control's span is the
/// clip's), their four angles about the upright, and the night's light of the first.
pub const VAMP_RIBBON_TEXTURE: &str = "PARTICLE_MULTI01";
pub const VAMP_HEAD_GLOW: &str = "PARTICLE_GLOW03";
pub const VAMP_HEAD_SPARK: &str = "PARTICLE_SPARK06";
pub const VAMP_RIBBON_MODEL: &str = "CAST01.GRN";
pub const VAMP_RIBBON_BONE: &str = "particle_source_01";
pub const VAMP_RIBBON_SECONDS: f32 = 3.98;
pub const VAMP_RIBBON_ANGLES: [f32; 4] = [
    0.0,
    std::f32::consts::FRAC_PI_2,
    std::f32::consts::PI,
    3.0 * std::f32::consts::FRAC_PI_2,
];
pub const VAMP_RIBBON_LIGHT: f32 = 250.0;
/// The head's red glow of the half side 25 and its white spark of 12, added whole.
pub const VAMP_HEAD_GLOW_LOOK: (f32, [f32; 4]) = (25.0, [1.0, 0.0, 0.0, 1.0]);
pub const VAMP_HEAD_SPARK_LOOK: (f32, [f32; 4]) = (12.0, [1.0; 4]);

/// A ribbon of the Vampiress's change, one of the four that its start makes at her root
/// (`0x51431A`, placed there once, the flag `0x40`): at each run the model's bone's point, turned
/// about the upright by its angle, and its particles born along that way of three blocks, each of
/// its layer and its frame of the grid, until the clip's length.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VampRibbon {
    pub system: System,
    angle: f32,
    end: f32,
}

/// The ribbons' particles at most at once.
const VAMP_RIBBON_COUNT: usize = 200;

impl VampRibbon {
    /// A ribbon of the angle `angle` that ends at `end` seconds, its clip's length.
    pub fn new(angle: f32, end: f32) -> Self {
        Self {
            system: System::new(VAMP_RIBBON_COUNT),
            angle,
            end,
        }
    }

    /// `point` of the model's frame turned about the upright by its angle (`0x7918D0`).
    pub fn turned(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let (sin, cos) = self.angle.sin_cos();
        [x * cos - y * sin, y * cos + x * sin, z]
    }

    /// Its three layers: the life −260 and the size −1 a second, −320, and −150 (the size's rate
    /// written three times at the first, the others keep 0).
    pub fn layers() -> [Layer; 3] {
        let layer = |life: f32, size: f32| Layer {
            life,
            size,
            ..Layer::default()
        };
        [layer(-260.0, -1.0), layer(-320.0, 0.0), layer(-150.0, 0.0)]
    }

    /// Its three blocks: the sizes 8 ± 1, 8 ± 1 and 2 ± 0.3, the velocity 0 ± 12 on each axis, the
    /// intervals 0.01, 0.0666 and 0.0333 s, which choose a particle's block by their rates, the
    /// first's timing them (100 a second), each particle of its block's frame.
    fn blocks() -> [Block; 3] {
        let block = |size: Spread<f32>, interval: f32| Block {
            size,
            velocity: spread([0.0; 3], [12.0; 3]),
            interval,
            frames: FRAME_OF_LAYER,
            ..Block::default()
        };
        [
            block(spread(8.0, 1.0), 0.01),
            block(spread(8.0, 1.0), 0.0666),
            block(spread(2.0, 0.3), 0.0333),
        ]
    }

    /// Its three ramps, a layer's each, from magenta to orange to nothing, the third's through
    /// yellow and white.
    pub fn ramps() -> [Ramp; 3] {
        let none = [0.0; 4];
        [
            Ramp::new(
                [0.996_09, 0.0, 0.277_34, 1.0],
                &[
                    ([0.996_09, 0.664_06, 0.296_88, 1.0], 158),
                    (none, 55),
                    (none, 43),
                ],
            ),
            Ramp::new(
                [0.996_09, 0.0, 0.277_34, 1.0],
                &[
                    ([0.996_09, 0.605_47, 0.277_34, 1.0], 153),
                    (none, 72),
                    (none, 31),
                ],
            ),
            Ramp::new(
                [0.996_09, 0.0, 0.285_16, 0.0],
                &[
                    ([0.992_19, 0.671_88, 0.507_81, 0.0], 103),
                    ([0.992_19, 0.992_19, 0.613_28, 1.0], 50),
                    ([0.996_09, 0.996_09, 0.996_09, 1.0], 25),
                    ([0.757_81, 0.757_81, 0.757_81, 0.988_28], 11),
                    (none, 35),
                    (none, 32),
                ],
            ),
        ]
    }

    /// Runs it `dt` seconds on, its head gone from `from` to `to` in its frame (turned): its
    /// particles age, and until its end it makes them along that way.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = Self::layers();
        self.system.update(dt, &layers);
        if self.system.clock <= self.end {
            self.system.emit_along(
                &Self::blocks(),
                &layers,
                VAMP_RIBBON_COUNT,
                (from, to),
                dt,
                dice,
            );
        }
    }

    /// Whether its head's glow and spark show: while its clock is above 0 and at most its end.
    pub fn heads(&self) -> bool {
        self.system.clock > 0.0 && self.system.clock <= self.end
    }

    /// Whether it is over: past its end, its last particle gone.
    pub fn done(&self) -> bool {
        self.system.clock > self.end && self.system.particles.is_empty()
    }
}

/// The red ramp of the claws' glows and the bats' sparks, worked out entry by entry rather than
/// from keys (`0x791FB0`): the entry `i` (i, ⌊i/4⌋, ⌊i/4⌋), from (255, 63, 63) at the birth to
/// black, added whole whatever its alpha (the flags `0x19`).
pub fn vamp_red() -> Ramp {
    Ramp(std::array::from_fn(|i| {
        let full = u8::try_from(i).unwrap_or(u8::MAX);
        let (i, q) = (f32::from(full) / 255.0, f32::from(full / 4) / 255.0);
        [i, q, q, 1.0]
    }))
}

/// How long the claws of the Vampiress's night arts glow at her fingers (the start's cases 2 to
/// 4): her `Rundum` 1038 2.2 s, her `Hardhit` 1039 0.7 s and her `Attacke` 1040 1.5 s.
pub fn vamp_claws_until(art: u16) -> Option<f32> {
    match art {
        1038 => Some(2.2),
        1039 => Some(0.7),
        1040 => Some(1.5),
        _ => None,
    }
}

/// The glow of a claw of the Vampiress's night arts at a finger, one of the two at her bones 22
/// and 21 (`Bip01 R Finger3`, `Bip01 L Finger3`) that the art's start makes (`0x513E3B`): it
/// stands at its bone each frame and leaves its glows where they are born (the flag `0x200`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VampClaw {
    pub system: System,
    until: f32,
}

/// The claws' glows at most at once.
const VAMP_CLAW_COUNT: usize = 200;

impl VampClaw {
    /// The claw of `art`, where it is one of the night's three.
    pub fn new(art: u16) -> Option<Self> {
        Some(Self {
            system: System::new(VAMP_CLAW_COUNT),
            until: vamp_claws_until(art)?,
        })
    }

    /// Its glows' layer: the life −400 and the size −20 a second, so that a glow of 6 is gone in
    /// 0.3 s.
    fn layer() -> Layer {
        Layer {
            life: -400.0,
            size: -20.0,
            ..Layer::default()
        }
    }

    /// Its block: a glow of the size 6, still, every 0.01 s.
    fn block() -> Block {
        Block {
            size: spread(6.0, 0.0),
            interval: 0.01,
            ..Block::default()
        }
    }

    /// Runs it `dt` seconds on, its bone gone from `from` to `to` in its frame: its glows age,
    /// and it makes them along the bone's way until its time.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if self.system.clock < self.until {
            self.system.emit_along(
                &[Self::block()],
                &layers,
                VAMP_CLAW_COUNT,
                (from, to),
                dt,
                dice,
            );
        }
    }

    /// Whether it is over: its time passed and its last glow gone.
    pub fn done(&self) -> bool {
        self.system.clock >= self.until && self.system.particles.is_empty()
    }
}

/// The sight of a bat that the Vampiress calls (her 1035 to 1037, the start's case 1), at the
/// bat's place as it comes (`0x510B89`, `0x51190A`, `0x51210B`): ten red sparks burst up and
/// falling, each with its trail, over the bats' runes flat on the ground, two of each ring turning
/// either way and fading.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VampBats {
    pub system: System,
    turn: f32,
    fade: f32,
}

/// Its sparks, how fast its runes turn and fade a second, and the half sides of its two rings.
const VAMP_SPARKS: usize = 10;
const VAMP_RUNES_TURN: f32 = 2.0;
const VAMP_RUNES_FADE: f32 = 0.75;
const VAMP_RUNE_HALVES: [f32; 2] = [18.0, 30.0];

/// A quad of the bats' runes: its texture's index in [`VAMP_RUNES`], its half side, its turn and
/// its colour, laid over by its alpha for the plain ring and added whole for the glowing one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VampRune {
    pub texture: usize,
    pub half: f32,
    pub turn: f32,
    pub colour: [f32; 4],
}

impl VampBats {
    /// Its burst at its start: each spark of a buoyancy of 180 ± 40, so that it falls, a size of
    /// 6 ± 1, the velocity (0, 0, 100) ± (20, 20, 10) and the place ± 10 on each axis; its runes
    /// unturned and whole.
    pub fn new(dice: &mut impl Dice) -> Self {
        let block = Block {
            buoyancy: spread(180.0, 40.0),
            size: spread(6.0, 1.0),
            velocity: spread([0.0, 0.0, 100.0], [20.0, 20.0, 10.0]),
            offset: spread([0.0; 3], [10.0; 3]),
            ..Block::default()
        };
        let mut system = System::new(VAMP_SPARKS);
        system.particles = (0..VAMP_SPARKS)
            .map(|_| Particle {
                place: spread_3(block.offset, dice),
                velocity: spread_3(block.velocity, dice),
                buoyancy: spread_f32(block.buoyancy, dice),
                size: spread_f32(block.size, dice),
                life: 255.0,
                angle: 0.0,
                spin: 0.0,
                layer: 0,
                frame: 0,
                colour: [1.0; 3],
            })
            .collect();
        Self {
            system,
            turn: 0.0,
            fade: 1.0,
        }
    }

    /// Its sparks' layer: the life −250 a second (about 1 s) and the size −4.
    pub fn layer() -> Layer {
        Layer {
            life: -250.0,
            size: -4.0,
            ..Layer::default()
        }
    }

    /// Runs it `dt` seconds on: its sparks age, its runes turn by 2 a second and fade by 0.75.
    pub fn update(&mut self, dt: f32) {
        self.system.update(dt, &[Self::layer()]);
        self.turn = (self.turn + VAMP_RUNES_TURN * dt) % std::f32::consts::TAU;
        self.fade = (self.fade - VAMP_RUNES_FADE * dt).max(0.0);
    }

    /// Whether it is over: its last spark gone (about 1 s on), which cuts its runes off before
    /// they have faded.
    pub fn done(&self) -> bool {
        self.system.particles.is_empty()
    }

    /// Its runes in their order (`0x7631E0`): the plain ring of the half sides 18, turned by its
    /// turn, and 30, against it, white at its fade's alpha; then the glowing ring alike, grey at
    /// its fade.
    pub fn runes(&self) -> [VampRune; 4] {
        let fade = self.fade;
        let rune = |texture: usize, half: f32, turn: f32| VampRune {
            texture,
            half,
            turn,
            colour: if texture == 0 {
                [1.0, 1.0, 1.0, fade]
            } else {
                [fade, fade, fade, 1.0]
            },
        };
        let [small, large] = VAMP_RUNE_HALVES;
        [
            rune(0, small, self.turn),
            rune(0, large, -self.turn),
            rune(1, small, self.turn),
            rune(1, large, -self.turn),
        ]
    }
}

/// The trail of a spark (the draw's `0x761B00` with a layer, the bats' alone): its places a
/// hundredth of a second apart back along its way, its velocity's fall undone at each step, each
/// a dot of the half side `min(size, 0.63)` less 0.03 a step, up to 21; a young spark's stops where
/// its life, stepping back by its layer's rate, would pass its birth, an older one's (above ten
/// steps) or one whose life does not fall takes the rate `−0.2·(255 − life)`, which never does.
pub fn spark_trail(particle: &Particle, layer: &Layer) -> Vec<([f32; 3], f32)> {
    const STEP: f32 = 0.01;
    let age = (255.0 - particle.life) / -layer.life.min(-f32::EPSILON);
    let rate = if age > 10.0 * STEP || layer.life >= 0.0 {
        -0.2 * (255.0 - particle.life)
    } else {
        layer.life
    };
    let (mut place, mut velocity, mut life) = (particle.place, particle.velocity, particle.life);
    let mut half = particle.size.min(0.63);
    let mut dots = Vec::new();
    for _ in 0..21 {
        velocity[2] += particle.buoyancy * STEP;
        for (axis, speed) in place.iter_mut().zip(velocity) {
            *axis -= speed * STEP;
        }
        life -= rate * STEP;
        if life > 255.0 || half <= 0.0 {
            break;
        }
        dots.push((place, half));
        half -= 0.03;
    }
    dots
}

/// The blood fountain's texture and the sounds of its start (`BLEEDING01` and `02`, `0x77BD60`).
pub const BLOOD_TEXTURE: &str = "particle_dots03";
pub const BLOOD_SOUNDS: [u32; 2] = [710, 711];
/// Its particles at most (`0x5A0C50`).
const BLOOD_COUNT: usize = 400;
/// The blood's speed out of its bone at the fountain's whole strength, how long that strength
/// holds and how fast it falls after (`0x77BA90`).
const BLOOD_SPEED: f32 = 35.0;
const BLOOD_HOLDS: f32 = 5.0;
const BLOOD_FALLS: f32 = 0.5;
/// The factor of `rand()` / 32767 whose truncation chooses its sound (`0x897D58`, just below 2).
const BLOOD_SOUND_FACTOR: f32 = f32::from_bits(0x3FFF_DF3B);

/// The bones that a creature's blood fountain may spurt from, by the part that its making rolls
/// (`+0x574`, `rand() % 6`, `0x52DFA1`), of which the sixth makes none (`0x4E87E0`): the head, the
/// upper arms and the thighs (the bones 20, 43, 44, 6 and 7).
pub const BLOOD_BONES: [&str; 5] = [
    "Bip01 Head",
    "Bip01 L UpperArm",
    "Bip01 R UpperArm",
    "Bip01 L Thigh",
    "Bip01 R Thigh",
];
/// The parts that a making rolls among.
pub const BLOOD_PARTS: u32 = 6;

/// How many of the bones' table's first names a fountain of the part 100, a strike's open
/// wound's, rolls among (`rand() % 45`, `0x4E8C80`): `__Root` to `Bip01 R UpperArm` (`0x8E7200`).
pub const HIT_BLOOD_BONES: u32 = 45;

/// The types that bleed no blood whatever their class and gib set (`0x4281F0`), the dragons
/// among them.
const BLOODLESS: [u32; 23] = [
    1, 2, 3, 4, 5, 6, 7, 46, 52, 53, 55, 63, 74, 88, 100, 101, 102, 103, 125, 126, 130, 700, 706,
];

/// Whether a creature of the type `kind`, of the `Creature.pak` class `class` and the gib set
/// `set` (`items.pak +0x6F`), bleeds (`0x4281F0`): no undead (the class 5), no set of bones (3) nor
/// of none (4), none of [`BLOODLESS`].
pub fn bleeds(kind: u32, class: u8, set: u8) -> bool {
    class != 5 && !matches!(set, 3 | 4) && !BLOODLESS.contains(&kind)
}

/// Whether a creature that bleeds spurts blood as it dies, by a roll of `rand() % 101` on `dice`
/// below 10, or 30 for one `marked`, of the bit 1 of its `+0x2B8`: its second knock-down's mark,
/// or its death by a strike whose record's kind is not 0, a combat art's (`0x53F38F`–`0x53F3B7`,
/// `0x532AF5`; docs/re/effects.md, "The bit 1 of `+0x2B8`").
pub fn spurts_at_death(dice: &mut impl Dice, marked: bool) -> bool {
    dice.below(101) < if marked { SPURTS_MARKED } else { SPURTS }
}

/// The threshold of the death's roll of the blood fountain, of 101, and of a marked creature's
/// (`0x53F38F`–`0x53F3B7`).
const SPURTS: u32 = 10;
const SPURTS_MARKED: u32 = 30;

/// The sound of a blood fountain's start, by a roll of `rand()` on `dice` (`0x77BFB3`): each of
/// [`BLOOD_SOUNDS`] at about even odds.
pub fn blood_sound(dice: &mut impl Dice) -> u32 {
    let roll = f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
    if roll * BLOOD_SOUND_FACTOR < 1.0 {
        BLOOD_SOUNDS[0]
    } else {
        BLOOD_SOUNDS[1]
    }
}

/// A creature's blood fountain, `cParticleSystem_bloodfontain` (`FX_BLOODFONTAIN`, 908, its start
/// `0x77BD60` and its update `0x77BA90`; docs/re/effects.md, "The blood fountain"), which keeps to
/// its bone: a drop of `particle_dots03` every 0.005 s at the bone, within 1 of it on each axis,
/// leaving along the bone's axis at 35 times the fountain's strength ± 3 on each axis, of a
/// buoyancy of 45 ± 10, so that it falls, a size of 5 ± 3 that grows by 12 a second and an angle
/// of π ± π, living 1.42 s (−180) unless it reaches the ground first, where it dies; its strength
/// holds at 1 for 5 s, then falls by 0.5 a second, and the fountain ends as it reaches 0. Its
/// drops stay in the world, laid over the frame by their alpha, turned, of their ramp's colour and
/// tinted by the light at them (the flags `0x4C`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BloodFountain {
    pub system: System,
    pub strength: f32,
    pub ramp: Ramp,
}

impl BloodFountain {
    /// A fountain of the blood of the gib set `set`.
    pub fn new(set: u8) -> Self {
        Self {
            system: System::new(BLOOD_COUNT),
            strength: 1.0,
            ramp: Self::blood(set),
        }
    }

    /// The blood's ramp by the gib set (the FX event's `+0x3C`, `0x427630`): from its colour at
    /// the whole alpha over 124 entries to a darker one at 165/256, over 61 to a darker still at
    /// 140/256 and over 71 to nothing; red, green for the set 1, near black for 2.
    pub fn blood(set: u8) -> Ramp {
        let [first, second, third]: [[u8; 2]; 3] = match set {
            1 => [[12, 255], [3, 165], [0, 138]],
            2 => [[12, 12], [3, 3], [0, 0]],
            _ => [[255, 12], [165, 3], [138, 0]],
        };
        let colour = |[red, green]: [u8; 2], alpha: f32| {
            [f32::from(red) / 256.0, f32::from(green) / 256.0, 0.0, alpha]
        };
        Ramp::new(
            colour(first, 1.0),
            &[
                (colour(second, 165.0 / 256.0), 124),
                (colour(third, 140.0 / 256.0), 61),
                ([0.0; 4], 71),
            ],
        )
    }

    /// Its layer: the life −180 a second, the size +12.
    pub fn layer() -> Layer {
        Layer {
            life: -180.0,
            size: 12.0,
            ..Layer::default()
        }
    }

    /// Its block at the detail 2, the drops' velocity `velocity`.
    fn block(velocity: [f32; 3]) -> Block {
        Block {
            buoyancy: spread(45.0, 10.0),
            size: spread(5.0, 3.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread(velocity, [3.0; 3]),
            offset: spread([0.0; 3], [1.0; 3]),
            interval: 0.005,
            ..Block::default()
        }
    }

    /// A run of `dt` seconds, its bone gone from `from` to `to` in its frame and its axis
    /// `along` (of length 1), the ground at the height `ground` (`0x77BA90`): its strength falls
    /// once 5 s have run, its drops age and die on the ground, and new ones leave along the way.
    pub fn update(
        &mut self,
        dt: f32,
        (from, to): ([f32; 3], [f32; 3]),
        (along, ground): ([f32; 3], f32),
        dice: &mut impl Dice,
    ) {
        if self.system.clock + dt > BLOOD_HOLDS {
            self.strength = (self.strength - dt * BLOOD_FALLS).max(0.0);
        }
        let velocity = along.map(|axis| axis * self.strength * BLOOD_SPEED);
        let layers = [Self::layer()];
        self.system.update_to_ground(dt, &layers, ground);
        self.system.emit_along(
            &[Self::block(velocity)],
            &layers,
            BLOOD_COUNT,
            (from, to),
            dt,
            dice,
        );
    }

    /// Whether it ended: its strength gone (`+0x20A8` 0), its drops with it.
    pub fn done(&self) -> bool {
        self.strength <= 0.0
    }
}

/// The dragons' breath's textures by its variant (`0x77AA20`), its grid, how long it waits before
/// it burns and when it ends, its flames' speed and its light while it burns (`0x77AAE0`).
pub const DRAGON_FIRE_TEXTURES: [&str; 3] =
    ["PARTICLE_FIRE01", "PARTICLE_FIRE06", "PARTICLE_FIRE07"];
pub const DRAGON_FIRE_GRID: u8 = 4;
const DRAGON_FIRE_WAITS: f32 = 1.5;
const DRAGON_FIRE_ENDS: f32 = 4.0;
const DRAGON_FIRE_SPEED: f32 = 1000.0;
pub const DRAGON_FIRE_LIGHT: f32 = 400.0;
/// Its particles at most (`0x5A0C50`).
const DRAGON_FIRE_COUNT: usize = 500;
/// How often it lays a fire on the ground while it burns (`0x77AB8C`).
const GROUND_FIRE_EVERY: f32 = 0.3;

/// A dragon's breath of fire, `cParticleSystem_dragonfire` (`FX_DRAGONFIRE`, 852, its start
/// `0x77AE90`, its run `0x77AAE0` and its draw `0x77AC20`; docs/re/effects.md, "The dragons'
/// fire"), which keeps to the dragon's head: for 1.5 s nothing, then until 4 s a flame of its
/// variant's texture every 0.001 s at the head, within 5 of it on each axis, leaving along the
/// head's own `−y` at 1,000 ± 50 on each axis, of a size of 7 ± 3 that grows by 80 a second and
/// an angle of π ± π, living 0.2 s (−1,300), added whole, turned, its 4 × 4 frames played once
/// over its life; it lights the night by 400 while it burns, and lays a [`GroundFire`] where its
/// head is above the ground every 0.3 s from a first moment at random below 0.3 s.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DragonFire {
    #[serde(skip)]
    pub system: System,
    pub variant: u8,
    clock: f32,
    next: f32,
    alive: bool,
}

impl DragonFire {
    /// A breath of the variant `variant` (the FX event's `+0x38`).
    pub fn new(variant: u8, dice: &mut impl Dice) -> Self {
        let roll = f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
        Self {
            system: System::new(DRAGON_FIRE_COUNT),
            variant,
            clock: 0.0,
            next: roll * GROUND_FIRE_EVERY,
            alive: true,
        }
    }

    /// Its layer: the life −1,300 a second, the size +80.
    fn layer() -> Layer {
        Layer {
            life: -1300.0,
            size: 80.0,
            ..Layer::default()
        }
    }

    /// Its block at the detail 2, its flames' velocity `velocity`.
    fn block(velocity: [f32; 3]) -> Block {
        Block {
            size: spread(7.0, 3.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread(velocity, [50.0; 3]),
            offset: spread([0.0; 3], [5.0; 3]),
            interval: 0.001,
            ..Block::default()
        }
    }

    /// A run of `dt` seconds, the head gone from `from` to `to` in its frame and its `−y` axis
    /// `along` (of length 1): whether it lays a fire on the ground at `to` this run.
    pub fn update(
        &mut self,
        dt: f32,
        (from, to): ([f32; 3], [f32; 3]),
        along: [f32; 3],
        dice: &mut impl Dice,
    ) -> bool {
        self.clock += dt;
        if self.clock <= DRAGON_FIRE_WAITS {
            return false;
        }
        let layers = [Self::layer()];
        self.system.clock = self.clock - dt;
        self.system.update(dt, &layers);
        let velocity = along.map(|axis| axis * DRAGON_FIRE_SPEED);
        self.system.emit_along(
            &[Self::block(velocity)],
            &layers,
            DRAGON_FIRE_COUNT,
            (from, to),
            dt,
            dice,
        );
        if self.clock > DRAGON_FIRE_ENDS {
            self.alive = false;
            return false;
        }
        self.next -= dt;
        if self.next >= 0.0 {
            return false;
        }
        self.next = GROUND_FIRE_EVERY;
        true
    }

    /// Whether it burns: past its wait and before its end, so that it lights the night.
    pub fn burns(&self) -> bool {
        self.alive && self.clock > DRAGON_FIRE_WAITS
    }

    /// Whether it ended (`+0x20B4` 0), its flames with it.
    pub fn done(&self) -> bool {
        !self.alive
    }
}

/// The variant of the breath of a dragon of type `creature` (`0x4E3B6D`): 1 for the types 74 and
/// 100, 2 for 88, 0 for the others.
pub fn dragon_fire_variant(creature: u32) -> u8 {
    match creature {
        74 | 100 => 1,
        88 => 2,
        _ => 0,
    }
}

/// The fires on the ground's FX type (`FX_DRAGON_GROUNDFIRE`), their textures by their variant
/// (`0x7AAFB0`), and their light.
pub const GROUND_FIRE: u16 = 923;
pub const GROUND_FIRE_TEXTURES: [&str; 3] =
    ["PARTICLE_FIRE02", "PARTICLE_FIRE05", "PARTICLE_FIRE08"];
pub const GROUND_FIRE_LIGHT: f32 = 200.0;
/// How long a fire on the ground makes flames (`0x7AB070`).
const GROUND_FIRE_BURNS: f32 = 2.0;
const GROUND_FIRE_COUNT: usize = 100;

/// A fire that a dragon's breath lays on the ground, `cParticleSystem_dragon_groundfire`
/// (`FX_DRAGON_GROUNDFIRE`, 923, its start `0x7AB1A0`, its run `0x7AB070` and its draw
/// `0x7AB0E0`), of its breath's variant: for 2 s a flame every 0.04 s within 50 of its place on
/// the ground along each of its axes, of a size of 40 ± 10 that shrinks by 17 a second, living
/// 2.55 s (−100), standing on its foot, added whole in a grey of 200/256 that rises from nothing
/// over the first 10 entries of its ramp and falls to nothing over the last 46, its 4 × 4 frames
/// played once over its life; it lights the night by 200 while a flame lives.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GroundFire {
    #[serde(skip)]
    pub system: System,
    pub variant: u8,
    clock: f32,
}

impl GroundFire {
    /// A fire of the variant `variant`.
    pub fn new(variant: u8) -> Self {
        Self {
            system: System::new(GROUND_FIRE_COUNT),
            variant,
            clock: 0.0,
        }
    }

    /// Its ramp: from nothing over 10 entries to a grey of 200/256, held over 200 and to nothing
    /// over 46, at an alpha of 0 (it adds whole).
    pub fn ramp() -> Ramp {
        let grey = [200.0 / 256.0, 200.0 / 256.0, 200.0 / 256.0, 0.0];
        Ramp::new([0.0; 4], &[(grey, 10), (grey, 200), ([0.0; 4], 46)])
    }

    /// Its layer: the life −100 a second, the size −17.
    fn layer() -> Layer {
        Layer {
            life: -100.0,
            size: -17.0,
            ..Layer::default()
        }
    }

    /// Its block at the detail 2.
    fn block() -> Block {
        Block {
            size: spread(40.0, 10.0),
            offset: spread([0.0; 3], [50.0, 50.0, 0.0]),
            interval: 0.04,
            ..Block::default()
        }
    }

    /// A run of `dt` seconds (`0x7AB070`): its flames age, and before 2 s new ones rise.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if self.clock < GROUND_FIRE_BURNS {
            self.system.clock = self.clock;
            self.system
                .emit(&[Self::block()], &layers, GROUND_FIRE_COUNT, dice);
        }
        self.clock += dt;
    }

    /// Whether it ended: past its 2 s and no flame alive.
    pub fn done(&self) -> bool {
        self.clock >= GROUND_FIRE_BURNS && self.system.particles.is_empty()
    }
}

/// The lava bursts' sound (`LAVABURST`, `0x79F2E5`), the chance in per cent that a cell of deep
/// lava drawn makes one (`0x41AF60`), and the seconds after one before the next may come.
pub const LAVA_BURST_SOUND: u32 = 206;
const LAVA_BURST_CHANCE: f32 = 0.3;
pub const LAVA_BURST_COOLDOWN: f32 = 1.0;
/// A burst's glow at its rock (`0x79F12A`, the style 5): its half side and its colour, in
/// [`METEOR_GLOW_TEXTURE`], its trail's texture too.
pub const LAVA_GLOW_HALF: f32 = 30.0;
pub const LAVA_GLOW_COLOUR: [f32; 4] = [128.0 / 255.0, 53.0 / 255.0, 10.0 / 255.0, 1.0];
/// Its particles at most (`0x5A0C50`).
const LAVA_BURST_COUNT: usize = 100;

/// Whether a liquid cell of the material `material` and the corner heights `heights` is deep
/// lava (`0x62B680`): of the materials 4 to 6 (`a_lava`, `b_lava`, `c_lava`) and every corner's
/// bed 2 or more below the surface; the cells about it must be liquid too.
pub fn deep_lava(material: u8, heights: [i8; 4]) -> bool {
    (4..=6).contains(&material) && heights.iter().all(|&height| height <= -2)
}

/// Whether a cell of deep lava drawn makes a burst, by a roll of `rand()` on `dice`
/// (`0x41AF60`): its share of 100 below 0.3.
pub fn lava_bursts(dice: &mut impl Dice) -> bool {
    let roll = f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
    roll * 100.0 < LAVA_BURST_CHANCE
}

/// A lava burst, `cParticleSystem_lavaburst` (`FX_LAVABURST`, 877, its start `0x79F160`, its run
/// `0x79EEE0` and its draw `0x79EFB0`; docs/re/effects.md, "The lava bursts"), of the variant 0:
/// a rock of lava ([`METEOR_MODEL`] in [`METEOR_TEXTURE`], [`METEOR_SCALE`] times its size,
/// turned about two axes at 2 to 4 radians a second each) thrown from the lava in an arc (the
/// object's flag 8): toward a heading at random, 150 to 250 away, as high as 80 to 180 at its
/// middle, in 1.7 to 2.5 s (its share of the way rising by 0.4 to 0.6 a second); a glow at it and
/// a trail of glows every 0.02 s within 1 of it, of a size of 5 ± 2 shrinking by 10 a second,
/// living 1.275 s, added by their alpha in a dim orange fading to black. Landed, it lays a small
/// fire there ([`LavaFlames`]) and ends with its trail.
#[derive(Clone, Debug, PartialEq)]
pub struct LavaBurst {
    pub system: System,
    /// Its rock's two angles and their speeds (`+0x252C` to `+0x2538`).
    pub turns: [f32; 2],
    spins: [f32; 2],
    /// Its share of the way (`+0xA8`), its rate, the arc's height and the way's end in its frame.
    share: f32,
    rate: f32,
    height: f32,
    end: [f32; 3],
    /// Its place in its frame, set at each run for the next one's emission.
    place: [f32; 3],
    landing: bool,
    landed: bool,
}

impl LavaBurst {
    /// A burst from its frame's origin, its arc and its rock's spins rolled on `dice` (`0x5A3C88`,
    /// `0x79F1E7`).
    pub fn new(dice: &mut impl Dice) -> Self {
        let mut unit = || f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
        let height = unit() * 100.0 + 80.0;
        let rate = unit() * 0.2 + 0.4;
        let heading = unit() * std::f32::consts::TAU;
        let distance = unit() * 100.0 + 150.0;
        let spins = [unit() * 2.0 + 2.0, unit() * 2.0 + 2.0];
        let (sin, cos) = heading.sin_cos();
        Self {
            system: System::new(LAVA_BURST_COUNT),
            turns: [0.0; 2],
            spins,
            share: 0.0,
            rate,
            height,
            end: [cos * distance, sin * distance, 0.0],
            place: [0.0; 3],
            landing: false,
            landed: false,
        }
    }

    /// Its trail's ramp (`0x79F180`): at the entry `k` the colour `⌊128·k/256⌋`, `⌊50·k/256⌋`,
    /// `⌊10·k/256⌋` of 255, opaque.
    pub fn ramp() -> Ramp {
        Ramp(std::array::from_fn(|k| {
            let share = f32::from(u16::try_from(k).unwrap_or(0)) / 256.0;
            let [red, green, blue] =
                [128.0_f32, 50.0, 10.0].map(|top| (share * top).floor() / 255.0);
            [red, green, blue, 1.0]
        }))
    }

    fn layer() -> Layer {
        Layer {
            life: -200.0,
            size: -10.0,
            ..Layer::default()
        }
    }

    fn block() -> Block {
        Block {
            size: spread(5.0, 2.0),
            offset: spread([0.0; 3], [1.0; 3]),
            interval: 0.02,
            ..Block::default()
        }
    }

    /// Its rock's place in its frame: along the way by its share, raised by the arc
    /// `(1 − 4(s − ½)²)` of its height (`0x5A7108`).
    pub fn place(&self) -> [f32; 3] {
        let s = self.share;
        let lift = (1.0 - (s - 0.5) * (s - 0.5) * 4.0) * self.height;
        [self.end[0] * s, self.end[1] * s, self.end[2] * s + lift]
    }

    /// A run of `dt` seconds (`0x79EEE0`, then the object's flag 8 of `0x5A6680`): its trail ages
    /// and, while it flies, leaves new glows from where its rock was; its rock turns; then its rock
    /// goes on along the arc, and once its share reaches 1 it lands. Whether it landed this run,
    /// where a small fire is to be laid at its place ([`Self::place`]).
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) -> bool {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        let from = self.place;
        let mut lands = false;
        if !self.landed {
            if self.landing {
                self.landed = true;
                lands = true;
            } else {
                self.system.emit_along(
                    &[Self::block()],
                    &layers,
                    LAVA_BURST_COUNT,
                    (from, from),
                    dt,
                    dice,
                );
            }
        }
        for (turn, spin) in self.turns.iter_mut().zip(self.spins) {
            *turn += dt * spin;
        }
        if !self.landed {
            self.place = self.place();
            if self.share >= 1.0 {
                self.landing = true;
            }
            self.share += dt * self.rate;
        }
        lands
    }

    /// Whether its rock flies, drawn with its glow.
    pub fn flies(&self) -> bool {
        !self.landed
    }

    /// Whether it ended: landed and its trail gone.
    pub fn done(&self) -> bool {
        self.landed && self.system.particles.is_empty()
    }
}

/// The small fire that a lava burst lays where it comes from and where it lands, its texture, its
/// grid and its flames' colour (`0x79F9B5`, `0xFFFF701A`), and its light.
pub const LAVA_FLAMES_TEXTURE: &str = "PARTICLE_FIRE02";
pub const LAVA_FLAMES_GRID: u8 = 4;
pub const LAVA_FLAMES_COLOUR: [f32; 4] = [1.0, 112.0 / 255.0, 26.0 / 255.0, 1.0];
pub const LAVA_FLAMES_LIGHT: f32 = 100.0;
/// Its flames, made at once.
const LAVA_FLAMES: usize = 5;

/// The small fire of a lava burst, `cParticleSystem_smallfire` of the variant 0 (`FX_SMALLFIRE`,
/// 878, its start `0x79F970`, its run `0x79F6D0` and its draw `0x79F7D0`): five flames at once
/// within 5 of its place along the ground's axes, of a size of 20 ± 3 that shrinks by 12 a second,
/// living until they shrink away, standing on their feet, added by their alpha in their orange,
/// their 4 × 4 frames played once over their lives; it lights the night by 100 and strikes
/// nothing (its system's flags 0).
#[derive(Clone, Debug, PartialEq)]
pub struct LavaFlames {
    pub system: System,
}

impl LavaFlames {
    /// Its flames, rolled on `dice` (`0x764760` at its clock's 0, the block's burst of 5).
    pub fn new(dice: &mut impl Dice) -> Self {
        let block = Block {
            size: spread(20.0, 3.0),
            offset: spread([0.0; 3], [5.0, 5.0, 0.0]),
            ..Block::default()
        };
        let mut system = System::new(LAVA_FLAMES);
        system
            .particles
            .extend((0..LAVA_FLAMES).map(|_| born(&block, 0, dice)));
        Self { system }
    }

    /// A run of `dt` seconds: its flames age.
    pub fn update(&mut self, dt: f32) {
        let layer = Layer {
            life: -100.0,
            size: -12.0,
            ..Layer::default()
        };
        self.system.update(dt, &[layer]);
    }

    /// Whether its flames are gone.
    pub fn done(&self) -> bool {
        self.system.particles.is_empty()
    }
}

/// The spit's model, a part of the giant spider's gib set whoever spits (`0x427650(55, rand() & 3)`
/// in its constructor `0x77B040`): of a roll `rand() & 3`, the ribcage (999), the lung (998), one of
/// 994 to 998 (the skulls and the lung) by `rand() % 5`, or one of 991 to 994 (the hearts and a
/// skull) by `rand() & 3`.
pub fn spit_part(dice: &mut impl Dice) -> u32 {
    match dice.below(0x8000) & 3 {
        0 => 999,
        1 => 998,
        2 => 994 + dice.below(0x8000) % 5,
        _ => 991 + (dice.below(0x8000) & 3),
    }
}

/// The spit's blobs' textures (the spiders' and the flowers', the crab queen's) and their grid, its
/// model's scale, its size, within which and a creature's own it hits (`items.pak +0x14` of 880),
/// and the seconds after a strike before it strikes again (`+0x11C`).
pub const SPIT_TEXTURES: [&str; 2] = ["PARTICLE_BLOB01", "FX_BLOB_ALL"];
pub const SPIT_GRID: u8 = 2;
pub const SPIT_SCALE: f32 = 2.0;
pub const SPIT_SIZE: f32 = 40.0;
const SPIT_COOLDOWN: f32 = 1.0;
/// Its blobs at most (`0x77B040`).
const SPIT_COUNT: usize = 500;

/// A creature's spit, `cParticleSystem_spiderpuke` (`FX_SPIDERPUKE`, 880, its start `0x77B700`, its
/// run `0x77B180` and its draw `0x77B3C0`; docs/re/effects.md, "The creatures' spit"): a gib part
/// ([`spit_part`]) at twice its size, tumbling about two axes at 1 to 3 radians a second each,
/// thrown in an arc (the object's flag 8) from the spitter's head to a point ahead of it, as high
/// as 60 to 80 over the line at its middle, in 0.83 to 1.11 s (its share of the way rising by 0.9
/// to 1.2 a second), leaving a trail of green blobs every 0.005 s, of a size of 15 ± 5 shrinking by
/// 25 a second and living 0.51 s, each turned at random and of a frame of 2 × 2 at random, in a
/// colour of its own ([`Spit::colour`]), opaque at every life and untinted, laid over by their
/// texture's alpha (its block's alpha byte `0xFF`, the flags `0x164`); the crab queen's of red
/// blobs. It strikes in flight the creatures it comes within its size and theirs of
/// ([`Spit::strikes`]) and flies on; landed, it lays a mark and ends with its trail.
/// A save keeps it but its blobs, which a load starts anew.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Spit {
    #[serde(skip)]
    pub system: System,
    /// Whether it is the crab queen's (the caster's type 348).
    pub crab: bool,
    /// Its model's two angles and their speeds (`+0x213C` to `+0x2148`).
    pub turns: [f32; 2],
    spins: [f32; 2],
    /// Its share of the way (`+0xA8`), its rate (`+0xB0`), the arc's height (`+0xAC`), the way's
    /// ends in its frame, its place now and at its last run, and its strike's cooldown.
    share: f32,
    rate: f32,
    height: f32,
    start: [f32; 3],
    end: [f32; 3],
    place: [f32; 3],
    last: [f32; 3],
    cooldown: f32,
    landing: bool,
    landed: bool,
}

impl Spit {
    /// A spit of the crab queen's or not (`crab`) from `start` to `end` in its frame: its arc rolled
    /// on `dice` (the FX event `0x66`, `0x5A53AA`), then its tumble (`0x77B700`).
    pub fn new(crab: bool, (start, end): ([f32; 3], [f32; 3]), dice: &mut impl Dice) -> Self {
        let mut unit = || f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0;
        let height = unit() * 20.0 + 60.0;
        let rate = unit() * 0.3 + 0.9;
        let spins = [unit() * 2.0 + 1.0, unit() * 2.0 + 1.0];
        Self {
            system: System::new(SPIT_COUNT),
            crab,
            turns: [0.0; 2],
            spins,
            share: 0.0,
            rate,
            height,
            start,
            end,
            place: start,
            last: start,
            cooldown: 0.0,
            landing: false,
            landed: false,
        }
    }

    fn layer() -> Layer {
        Layer {
            life: -500.0,
            size: -25.0,
            ..Layer::default()
        }
    }

    fn block() -> Block {
        Block {
            size: spread(15.0, 5.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            offset: spread([0.0; 3], [2.0; 3]),
            interval: 0.005,
            frames: 4,
            ..Block::default()
        }
    }

    /// A blob's colour, of 1 (`0x764760` at `0x765209`): each byte of `0xFF2E8500` ± `0x302000`
    /// (the crab queen's `0xFFE07070` ± `0x1E2020`), alpha, red, green and blue in turn, its value
    /// less its spread plus twice its spread by a roll, truncated and put back unclamped: a red
    /// below 0 (about one spider's blob in a hundred) sets the whole red byte, a yellow blob.
    pub fn colour(crab: bool, dice: &mut impl Dice) -> [f32; 3] {
        let (base, spread) = if crab {
            ([224.0, 112.0, 112.0], [30.0, 32.0, 32.0])
        } else {
            ([46.0, 133.0, 0.0], [48.0, 32.0, 0.0])
        };
        rolled_colour(
            base.map(|byte: f32| byte / 255.0),
            spread.map(|byte: f32| byte / 255.0),
            dice,
        )
    }

    /// Its model's place in its frame, where it flies or where it landed.
    pub fn place(&self) -> [f32; 3] {
        self.place
    }

    /// Its place along the way by its share, raised by the arc `(1 − 4(s − ½)²)` of its height
    /// (`0x5A7108`).
    fn arc(&self) -> [f32; 3] {
        let s = self.share;
        let lift = (1.0 - (s - 0.5) * (s - 0.5) * 4.0) * self.height;
        std::array::from_fn(|k| {
            let along = self.start[k] + (self.end[k] - self.start[k]) * s;
            if k == 2 { along + lift } else { along }
        })
    }

    /// A run of `dt` seconds (`0x77B180`, then the object's flag 8 of `0x5A6680`): its trail ages
    /// and, while it flies, leaves new blobs along its way since its last run; its model tumbles;
    /// its strike's cooldown runs down; then it goes on along the arc, and once its share reaches 1
    /// it lands. Whether it landed this run, where its mark is to be laid at its place
    /// ([`Self::place`]).
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) -> bool {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        self.cooldown = (self.cooldown - dt).max(0.0);
        let mut lands = false;
        if !self.landed {
            if self.landing {
                self.landed = true;
                lands = true;
            } else {
                let before = self.system.particles.len();
                self.system.emit_along(
                    &[Self::block()],
                    &layers,
                    SPIT_COUNT,
                    (self.last, self.place),
                    dt,
                    dice,
                );
                for blob in self.system.particles.iter_mut().skip(before) {
                    blob.colour = Self::colour(self.crab, dice);
                }
            }
        }
        for (turn, spin) in self.turns.iter_mut().zip(self.spins) {
            *turn += dt * spin;
        }
        if !self.landed {
            self.last = self.place;
            self.place = self.arc();
            if self.share >= 1.0 {
                self.landing = true;
            }
            self.share += dt * self.rate;
        }
        lands
    }

    /// Whether it strikes the creatures it touches now (`0x5AE93E`): while it flies and its
    /// cooldown has run out, which a strike sets to 1 s; every creature touched in that run is
    /// struck.
    pub fn strikes(&mut self) -> bool {
        if self.landed || self.cooldown > 0.0 {
            return false;
        }
        self.cooldown = SPIT_COOLDOWN;
        true
    }

    /// Whether its model flies, drawn.
    pub fn flies(&self) -> bool {
        !self.landed
    }

    /// Whether it ended: landed and its trail gone.
    pub fn done(&self) -> bool {
        self.landed && self.system.particles.is_empty()
    }
}

/// The force of hell's colour, (255, 170, 101) (`0x7C40E0`), and its glow line along a blade:
/// a bead every 2 units of a half side of 3 and a roll of up to 1 more (`0x40DA80`).
pub const FORCE_COLOUR: [f32; 3] = [1.0, 170.0 / 255.0, 101.0 / 255.0];
pub const FORCE_LINE: GlowLine = GlowLine {
    density: 0.5,
    half: 3.0,
    argb: 0xFFFF_AA65,
};
/// A segment's sweep over a frame: its two ends a frame ago and now.
pub type Sweep = ([[f32; 3]; 2], [[f32; 3]; 2]);
/// The force of hell's sparks at most (`0x5A0C50`).
const FORCE_COUNT: usize = 500;
/// The force of hell's texture, of its sparks and its line's beads.
pub const FORCE_TEXTURE: &str = "PARTICLE_GLOW01";

/// The Daemon's force of hell along a blade (1173, `cParticleSystem_forceofhell`, its start
/// `0x7C40E0`, run `0x7C3F80` and draw `0x7C4000`; docs/re/effects.md, "The force of hell"): for
/// its seconds tiny orange sparks rain from random points along the blade that the bearer holds,
/// between its bones `weapon_fx01` and `weapon_fx02` as they swept since the frame before
/// (`0x766200`), falling, fading over 0.85 s, riding with the bearer; past its seconds it ends
/// with its last spark.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ForceOfHell {
    pub system: System,
    seconds: f32,
}

impl ForceOfHell {
    /// A force of `seconds`, its spell's value 0 at its level (`29 + L`, at most 90).
    pub fn new(seconds: f32) -> Self {
        Self {
            system: System::new(FORCE_COUNT),
            seconds,
        }
    }

    /// Its sparks' layer: the life by −300 a second (0.85 s).
    fn layer() -> Layer {
        Layer {
            life: -300.0,
            ..Layer::default()
        }
    }

    /// A spark's trail at the top detail, its draw passing its one layer as the trail's
    /// (`0x7C4000` at `DETAILLEVEL` 2, `0x761B00`): the bats' ([`spark_trail`]).
    pub fn trail(spark: &Particle) -> Vec<([f32; 3], f32)> {
        spark_trail(spark, &Self::layer())
    }

    /// Its block: a spark of the size 0.65 every 0.01 s, of the velocity up to 20 along each axis,
    /// falling at 60 ± 10.
    fn block() -> Block {
        Block {
            buoyancy: spread(60.0, 10.0),
            size: spread(0.65, 0.0),
            velocity: spread([0.0; 3], [20.0; 3]),
            interval: 0.01,
            ..Block::default()
        }
    }

    /// A run of `dt` seconds, its blade gone over the sweep `blade` in its frame where it has
    /// one: its sparks age, and within its seconds it makes them along the blade's sweep.
    pub fn update(&mut self, dt: f32, blade: Option<Sweep>, dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if let Some(sweep) = blade.filter(|_| self.system.clock < self.seconds) {
            self.system
                .emit_along_segment(&[Self::block()], &layers, FORCE_COUNT, sweep, dt, dice);
        }
    }

    /// Whether it shows its line: within its seconds.
    pub fn lit(&self) -> bool {
        self.system.clock < self.seconds
    }

    /// Whether it is over: its seconds passed and its last spark gone.
    pub fn done(&self) -> bool {
        !self.lit() && self.system.particles.is_empty()
    }

    /// A spark's colour at its life: the force's at the alpha of its life.
    pub fn colour(life: f32) -> [f32; 4] {
        let [r, g, b] = FORCE_COLOUR;
        [r, g, b, life.clamp(0.0, 255.0) / 255.0]
    }

    /// A bead's half side, rolled for each bead each frame: 3 and up to 1 more (`0x40DA80`).
    pub fn bead_half(dice: &mut impl Dice) -> f32 {
        FORCE_LINE.half + share(dice)
    }
}

/// The Dwarf's berserk's model (`fx_dwarf_kriegsrausch.grn`, no mesh: nine points and a clip),
/// its points, its ribbons' texture and its world light's reach.
pub const BERSERK_MODEL: &str = "FX_DWARF_KRIEGSRAUSCH.GRN";
pub const BERSERK_POINTS: [&str; 9] = [
    "particle_source_01",
    "particle_source_02",
    "particle_source_03",
    "particle_source_04",
    "particle_source_05",
    "particle_source_06",
    "particle_source_07",
    "particle_source_08",
    "particle_source_09",
];
pub const BERSERK_TEXTURE: &str = "fx_kriegsrausch";
pub const BERSERK_LIGHT: f32 = 150.0;
/// Its ribbons at most.
const BERSERK_RIBBONS: u8 = 8;

/// A ribbon of the berserk: its nine pairs of points, each of the outer and the inner side.
pub type BerserkRibbon = [[[f32; 3]; 2]; 9];

/// The Dwarf's berserk (1082's object 1019, `cParticleSystem_kriegsrausch`, its start
/// `0x7B64D0`, run `0x7B5F30` and draw `0x7B60D0`; docs/re/effects.md, "The Dwarf's berserk"):
/// over his head for the effect's seconds, ribbons along the nine points of its model's clip, an
/// arc sweeping round and widening, each ribbon turned and tilted its own way, as many and as
/// wide as his frenzy is high; fading in over a second and out over a second.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Berserk {
    clock: f32,
    seconds: f32,
    stage: u8,
    fade: f32,
    turns: [f32; 8],
    tilts: [f32; 8],
    scale: f32,
    speed: f32,
    count: u8,
    width: f32,
    beat: f32,
}

impl Berserk {
    /// A berserk for `seconds`, its eight ribbons' turns `2π·U` and tilts `2U − 1`, its scale
    /// `35/(55 + 10·U)` and its clip's speed `0.7 + 0.6·U` (**hypothesis**: the controlled
    /// animation's parameter 2) rolled; one ribbon of the width 0.5 until its first beat.
    pub fn new(seconds: f32, dice: &mut impl Dice) -> Self {
        let turns = std::array::from_fn(|_| share(dice) * std::f32::consts::TAU);
        let tilts = std::array::from_fn(|_| 2.0f32.mul_add(share(dice), -1.0));
        let scale = 35.0 / 10.0f32.mul_add(share(dice), 55.0);
        let speed = 0.6f32.mul_add(share(dice), 0.7);
        Self {
            clock: 0.0,
            seconds,
            stage: 0,
            fade: 0.0,
            turns,
            tilts,
            scale,
            speed,
            count: 1,
            width: 0.5,
            beat: 1.0,
        }
    }

    /// Its clip's speed.
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// A run of `dt` seconds at its bearer's frenzy's share `frenzy` of the effect's whole value:
    /// it fades in by 1 a second, holds through its seconds and fades out by 1 a second; once a
    /// second its beat takes `p = ⌊100·share⌋`, its ribbons `⌊p/12⌋ + 1` and their width `p/150`
    /// held within 0.4 and 1.5 (the step's case `0x3FB`, `0x5B04DC`; `0x7B5F30`, #4082).
    pub fn update(&mut self, dt: f32, frenzy: f32) {
        self.clock += dt;
        match self.stage {
            0 => {
                self.fade += dt;
                if self.fade > 1.0 {
                    self.fade = 1.0;
                    self.stage = 1;
                }
            }
            1 => {
                if self.seconds < self.clock {
                    self.stage = 2;
                }
            }
            _ => self.fade = (self.fade - dt).max(0.0),
        }
        self.beat -= dt;
        if self.beat <= 0.0 {
            self.beat += 1.0;
            let p = (100.0 * frenzy.max(0.0)).trunc();
            self.count = ribbon_count(p);
            self.width = (p / 150.0).clamp(BERSERK_WIDTH.0, BERSERK_WIDTH.1);
        }
    }

    /// Whether it has faded out.
    pub fn done(&self) -> bool {
        self.stage == 2 && self.fade <= 0.0
    }

    /// Its ribbons along the points `points` of its clip (the model's frame, `z` up), each point
    /// turned about the upright by the ribbon's turn and then in the plane of `x` and `z` by its
    /// tilt, its side the unit of its way to the next point (the last's the eighth's) crossed with
    /// `(0, −2, −1)`, its pair `10·width·fade` either side; all at its scale.
    pub fn ribbons(&self, points: &[[f32; 3]; 9]) -> Vec<BerserkRibbon> {
        let reach = 10.0 * self.width * self.fade;
        (0..usize::from(self.count))
            .map(|n| ribbon(points, (self.turns[n], self.tilts[n]), reach, self.scale))
            .collect()
    }
}

/// A ribbon along the nine `points` of a clip (the model's frame, `z` up) (`0x7B60D0`,
/// `0x793230`): each point turned about the upright by `turn` and then in the plane of `x` and
/// `z` by `tilt`, its side the unit of its way to the next point (the last's the eighth's)
/// crossed with `(0, −2, −1)`, its pair `reach` either side; all at `scale`.
fn ribbon(
    points: &[[f32; 3]; 9],
    (turn, tilt): (f32, f32),
    reach: f32,
    scale: f32,
) -> BerserkRibbon {
    let (sin_a, cos_a) = turn.sin_cos();
    let (sin_b, cos_b) = tilt.sin_cos();
    let turned = |[x, y, z]: [f32; 3]| {
        let across = x * cos_a - y * sin_a;
        [
            across * cos_b - z * sin_b,
            x * sin_a + y * cos_a,
            across * sin_b + z * cos_b,
        ]
    };
    let mut side = [0.0; 3];
    std::array::from_fn(|k| {
        if k < 8 {
            let way: [f32; 3] = std::array::from_fn(|axis| points[k + 1][axis] - points[k][axis]);
            let [x, y, z] = turned(way);
            let cross = [-y + 2.0 * z, x, -2.0 * x];
            let length = cross.iter().map(|c| c * c).sum::<f32>().sqrt();
            side = if length >= 1e-7 {
                cross.map(|c| c / length)
            } else {
                [0.0; 3]
            };
        }
        let at = turned(points[k]);
        [1.0, -1.0]
            .map(|sign| std::array::from_fn(|axis| (at[axis] + sign * side[axis] * reach) * scale))
    })
}

/// The model whose clip's nine points the master's bite's ghosts sweep along (`cast02.grn`, the
/// berserk's under another name, [`BERSERK_POINTS`]), their texture and each one's world light
/// (862 of the mode 1031, `0x792890`, `0x793C98`; docs/re/effects.md, "The hit sparks").
pub const GHOST_MODEL: &str = "CAST02.GRN";
pub const GHOST_TEXTURE: &str = "FX_GHOST";
pub const GHOST_LIGHT: f32 = 150.0;
/// How many ghosts the master's bite makes (`0x50FC88` to `0x50FF05`).
pub const MASTER_GHOSTS: usize = 3;

/// A ghost of the Vampiress's master's bite (862 of the mode 1031, its start `0x793C98`, run
/// `0x792F60` and draw `0x793230`): a ribbon of `FX_GHOST` along its clip's nine points about the
/// bitten creature's head, at its own scale, turn and tilt, widening over its first second, held
/// through the bite's seconds and thinning away over a second more.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MasterGhost {
    clock: f32,
    seconds: f32,
    held: bool,
    fade: f32,
    turn: f32,
    tilt: f32,
    scale: f32,
    speed: f32,
}

impl MasterGhost {
    /// A ghost of a creature of the size `size` (`items.pak +0x14`) for the bite's `seconds`: its
    /// clip's speed `0.7 + 0.6·U` (`0x792890`), then its scale `size/(55 + 10·U)`, its turn `2π·U`
    /// and its tilt `U − 0.5` rolled in that order.
    pub fn new(size: f32, seconds: f32, dice: &mut impl Dice) -> Self {
        let speed = 0.6f32.mul_add(share(dice), 0.7);
        let scale = size / 10.0f32.mul_add(share(dice), 55.0);
        let turn = share(dice) * std::f32::consts::TAU;
        let tilt = share(dice) - 0.5;
        Self {
            clock: 0.0,
            seconds,
            held: false,
            fade: 0.0,
            turn,
            tilt,
            scale,
            speed,
        }
    }

    /// Its clip's speed.
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// A run of `dt` seconds: it fades in by 1 a second to 1, holds until its clock reaches its
    /// seconds and fades out by 1 a second.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        if self.clock >= self.seconds && self.held {
            self.fade = (self.fade - dt).max(0.0);
        } else if !self.held {
            self.fade = (self.fade + dt).min(1.0);
            self.held = self.fade >= 1.0;
        }
    }

    /// Whether it has faded out, `max(seconds, 1) + 1` seconds after its start.
    pub fn done(&self) -> bool {
        self.held && self.fade <= 0.0
    }

    /// Its ribbon along the points `points` of its clip, `10·fade` either side.
    pub fn ribbon(&self, points: &[[f32; 3]; 9]) -> BerserkRibbon {
        ribbon(points, (self.turn, self.tilt), 10.0 * self.fade, self.scale)
    }
}

/// The blood bite's star (862 of the mode 1030, `0x793A61`, `0x793230`): `PARTICLE_GLOW07` of the
/// half side 40 in (255, 176, 144), added whole, placed once at a `Bip01 Spine2`, for the bite's
/// hold of 4.4 s.
pub const BITE_GLOW: &str = "PARTICLE_GLOW07";
pub const BITE_GLOW_HALF: f32 = 40.0;
pub const BITE_GLOW_COLOUR: [u8; 3] = [255, 176, 144];
pub const BITE_GLOW_SECONDS: f32 = 4.4;

/// The skull's curse's drops, its glow without the violence, and its blood splashes' colour and
/// reach (862 of the mode 1033, `0x793AA4`, `0x793230`, `0x5B34A8`).
pub const CURSE_DROPS: &str = "PARTICLE_DOTS03";
pub const CURSE_GLOW: &str = "PARTICLE_GLOW03";
pub const CURSE_GLOW_HALF: f32 = 30.0;
pub const CURSE_GLOW_COLOUR: [u8; 3] = [255, 51, 51];
pub const CURSE_SPLASH_COLOUR: [u8; 3] = [239, 16, 16];
pub const CURSE_SPLASH_REACH: f32 = 20.0;
/// How long the curse's drops are born, the event's `+0x30` (the curse's 5 s), and how long it
/// lives with its last drop's 1.7 s.
pub const CURSE_EMITS: f32 = 5.0;
pub const CURSE_LIFE: f32 = CURSE_EMITS + 255.0 / 150.0;
const CURSE_COUNT: usize = 250;

/// The skull's curse at a creature (862 of the mode 1033, its start `0x793AA4`, run `0x792F60`
/// and draw `0x793230`): drops of blood born over its neck for 5 s that fall and grow, darkening
/// from red to nothing over 1.7 s, the drops lying in the world as the neck moves on; and a blood
/// splash beside it at 1.5 s and every 1 to 2 s after.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SkullCurse {
    pub system: System,
    size: f32,
    splash: f32,
}

impl SkullCurse {
    /// A curse at a creature of the size `size` (`items.pak +0x14`, 50 for 0).
    pub fn new(size: f32) -> Self {
        Self {
            system: System::new(CURSE_COUNT),
            size,
            splash: 1.5,
        }
    }

    fn layer(&self) -> Layer {
        Layer {
            life: -150.0,
            size: 0.9 * self.size,
            ..Layer::default()
        }
    }

    fn block(&self) -> Block {
        let s = self.size;
        Block {
            buoyancy: spread(1.7 * s, 0.2 * s),
            size: spread(0.4 * s, 0.1 * s),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0; 3], [0.3 * s, 0.3 * s, 3.0]),
            offset: spread([0.0, 0.0, 0.8 * s], [0.1 * s; 3]),
            interval: 0.008,
            ..Block::default()
        }
    }

    /// Its drops' ramp: (0.996, 0.047, 0) opaque, to (0.645, 0.012, 0) at 0.645 over 124
    /// entries, to (0.539, 0, 0) at 0.547 over 61 and to nothing over 71.
    pub fn ramp() -> Ramp {
        Ramp::new(
            [0.996_093_75, 0.046_875, 0.0, 1.0],
            &[
                ([0.644_531_25, 0.011_718_75, 0.0, 0.644_531_25], 124),
                ([0.539_062_5, 0.0, 0.0, 0.546_875], 61),
                ([0.0; 4], 71),
            ],
        )
    }

    /// A run of `dt` seconds, its neck gone from `from` to `to` in the models' frame: its drops
    /// age, and through its first 5 s it leaves new ones along the neck's way. The angle of a
    /// blood splash due now, `2π·U`, its next then `1 + U` s on.
    pub fn update(
        &mut self,
        dt: f32,
        (from, to): ([f32; 3], [f32; 3]),
        dice: &mut impl Dice,
    ) -> Option<f32> {
        let layers = [self.layer()];
        self.system.update(dt, &layers);
        if self.system.clock < CURSE_EMITS {
            self.system
                .emit_along(&[self.block()], &layers, CURSE_COUNT, (from, to), dt, dice);
        }
        self.splash -= dt;
        if self.splash > 0.0 {
            return None;
        }
        let angle = share(dice) * std::f32::consts::TAU;
        self.splash += 1.0 + share(dice);
        Some(angle)
    }

    /// Whether it ended: past its 5 s, its last drop gone.
    pub fn done(&self) -> bool {
        self.system.clock >= CURSE_EMITS && self.system.particles.is_empty()
    }
}

/// The ribbons of the share `p` per cent: `⌊p/12⌋ + 1`, at most 8.
/// The bounds of a berserk's ribbons' width (`0x7B5F30`, #4082).
const BERSERK_WIDTH: (f32, f32) = (0.4, 1.5);

fn ribbon_count(p: f32) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share of 0 to a few hundred per cent, its twelfths' whole part"
    )]
    let count = (p / 12.0).clamp(0.0, 7.0) as u8;
    (count + 1).min(BERSERK_RIBBONS)
}

/// The Dwarf's war cry's ghosts' model (`fx_dwar_ghost.grn`, a floating dwarf), its textures,
/// the ghosts', the sparks' and the glow's, and its glow's colour, (64, 128, 240).
pub const WAR_CRY_MODEL: &str = "FX_DWAR_GHOST.GRN";
pub const WAR_CRY_TEXTURES: [&str; 3] = ["fx_dwarf_ghost", "PARTICLE_SPARK07", "PARTICLE_GLOW03"];
pub const WAR_CRY_GLOW: [f32; 3] = [64.0 / 255.0, 128.0 / 255.0, 240.0 / 255.0];
/// Its sparks at most and in its burst; the delay before its ghosts rise, and the clock of its
/// burst, both at its rate; how its ghosts grow a run, a share of their phase, at 60 runs a second.
const WAR_CRY_COUNT: usize = 700;
const WAR_CRY_BURST: usize = 170;
const WAR_CRY_DELAY: f32 = 0.7;
const WAR_CRY_BURST_AT: f32 = 1.1;
const WAR_CRY_GROWTH: f32 = 0.013;

/// The Dwarf's war cry (1023, `cParticleSystem_kriegsschrei`, its start `0x7B8300`, run
/// `0x7B7F10` and draw `0x7B80F0`; docs/re/effects.md, "The Dwarf's war cry"): as the art starts,
/// at its clips' rate, a blue glow flat at his feet growing for 1.1 s; three dwarf ghosts rising
/// one after another from 0.7 s, growing, glowing up and dark again; at 1.1 s a burst of 170
/// sparks leaping and bouncing on the ground, white through blue to black; the glow shrinking
/// after it by 10 a second, and with it the cry ends.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WarCry {
    pub sparks: System,
    clock: f32,
    rate: f32,
    stage: u8,
    phases: [f32; 3],
    heights: [f32; 3],
    scales: [f32; 3],
    glow: f32,
    burst: bool,
    ramp: Ramp,
}

impl WarCry {
    /// A cry at the clips' rate `rate` (the Dwarf's `+0x3E6` over 100).
    pub fn new(rate: f32) -> Self {
        let c = |r: f32, g: f32, b: f32| [r / 255.0, g / 255.0, b / 255.0, 1.0];
        Self {
            sparks: System::new(WAR_CRY_COUNT),
            clock: 0.0,
            rate,
            stage: 0,
            phases: [0.0, -0.5, -1.0],
            heights: [0.0; 3],
            scales: [1.5; 3],
            glow: 0.0,
            burst: false,
            ramp: Ramp::new(
                c(254.0, 254.0, 254.0),
                &[
                    (c(79.0, 115.0, 133.0), 14),
                    (c(67.0, 127.0, 232.0), 13),
                    (c(40.0, 82.0, 151.0), 60),
                    (c(0.0, 0.0, 0.0), 169),
                ],
            ),
        }
    }

    /// A run of `dt` seconds: its clock on by `dt` at its rate; past its delay its ghosts' phases
    /// on by twice that, their heights `50.2·sin(φ/2)` and their scales growing by `0.013·φ` a
    /// run, until the last's passes π; until its burst its glow `25·t`, and at 1.1 its burst;
    /// after it its sparks age, bouncing on the ground, and its glow shrinks by 10 a second.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let d = dt * self.rate;
        self.clock += d;
        match self.stage {
            0 => {
                if WAR_CRY_DELAY < self.clock {
                    self.stage = 1;
                }
            }
            1 => {
                for phase in &mut self.phases {
                    *phase += 2.0 * d;
                }
                if self.phases[2] > std::f32::consts::PI {
                    self.stage = 2;
                }
                let runs = dt * 60.0;
                for ((phase, height), scale) in self
                    .phases
                    .iter()
                    .zip(&mut self.heights)
                    .zip(&mut self.scales)
                {
                    *height = 50.2 * (phase / 2.0).sin();
                    *scale += WAR_CRY_GROWTH * phase * runs;
                }
            }
            _ => {}
        }
        if !self.burst {
            self.glow = 25.0 * self.clock;
            if self.clock >= WAR_CRY_BURST_AT {
                self.burst = true;
                self.glow = 27.5;
                let block = Block {
                    buoyancy: spread(280.0, 60.0),
                    size: spread(2.0, 1.0),
                    velocity: spread([0.0, 0.0, 80.0], [25.0, 25.0, 5.0]),
                    offset: spread([0.0; 3], [12.0, 12.0, 0.0]),
                    ..Block::default()
                };
                self.sparks
                    .burst(&block, WAR_CRY_BURST, WAR_CRY_COUNT, dice);
            }
        } else {
            self.sparks.update_over(dt, &[Self::layer()], Some(0.0));
            self.glow = (self.glow - 10.0 * dt).max(0.0);
        }
    }

    /// Its sparks' layer: their life falling by 50 a second, their size by 1.5.
    fn layer() -> Layer {
        Layer {
            life: -50.0,
            size: -1.5,
            ..Layer::default()
        }
    }

    /// Whether it has ended: its glow gone after its burst.
    pub fn done(&self) -> bool {
        self.burst && self.glow <= 0.0
    }

    /// Whether it has burst.
    pub fn burst(&self) -> bool {
        self.burst
    }

    /// Its glow's half side.
    pub fn glow_half(&self) -> f32 {
        self.glow
    }

    /// Its ghosts that show, each its index, its height over his feet, its scale and its colour:
    /// while they rise, those whose phase `φ` lies within 0 to π, of `(⌊32·v⌋, ⌊64·v⌋, ⌊128·v⌋)`,
    /// `v = sin φ·(1 − 0.3·i)`.
    pub fn ghosts(&self) -> Vec<(usize, f32, f32, [f32; 3])> {
        if self.stage != 1 {
            return Vec::new();
        }
        (0..3)
            .filter(|&i| (0.0..std::f32::consts::PI).contains(&self.phases[i]))
            .map(|i| {
                let fade = [1.0, 0.7, 0.4][i];
                let v = self.phases[i].sin() * fade;
                let colour = [32.0, 64.0, 128.0].map(|c: f32| (c * v).trunc() / 255.0);
                (i, self.heights[i], self.scales[i], colour)
            })
            .collect()
    }

    /// A spark's colour at its life.
    pub fn colour(&self, life: f32) -> [f32; 4] {
        self.ramp.at(life)
    }
}

/// The Dwarf's burrowing's dome's models, a phase each (`fx_shield_phase1` to `4`, each a mesh
/// `Hedra01`: its cap, its upper part, down to the ground, and whole), its textures, the dome's
/// lit and added passes' and its glow's, the glow's half side and the dome's scale.
pub const BURROW_MODELS: [&str; 4] = [
    "FX_SHIELD_PHASE1.GRN",
    "FX_SHIELD_PHASE2.GRN",
    "FX_SHIELD_PHASE3.GRN",
    "FX_SHIELD_PHASE4.GRN",
];
pub const BURROW_TEXTURES: [&str; 3] = ["Fx_dwarf_shield", "Fx_dwarf_shield2", "PARTICLE_GLOW03"];
pub const BURROW_GLOW_HALF: f32 = 60.0;
pub const BURROW_SCALE: f32 = 1.2;
/// How fast its phases come and go, a phase a second.
const BURROW_PACE: f32 = 2.7;

/// The Dwarf's burrowing's dome (1152, `cParticleSystem_dwarf_shield`, its start `0x7B9C80`, run
/// `0x7B98C0` and draw `0x7B99D0`; docs/re/effects.md, "The Dwarf's burrowing"): a dome over him,
/// built down from its cap in three phases over 1.11 s, whole through the spell's seconds, and
/// taken back up over 1.30 s; turning a radian a second, its two textures scrolling, its
/// brightness breathing, a blue glow flat at his feet.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Burrow {
    clock: f32,
    seconds: f32,
    stage: u8,
    progress: f32,
    phase: usize,
}

impl Burrow {
    /// A dome for `seconds`, its spell's value 0 at its level (`7 + L`).
    pub fn new(seconds: f32) -> Self {
        Self {
            clock: 0.0,
            seconds,
            stage: 0,
            progress: 0.0,
            phase: 0,
        }
    }

    /// A run of `dt` seconds: its clock on; its phases come at 2.7 a second until the fourth,
    /// whole, which holds through its seconds; then they go at 2.7 a second, and past the first it
    /// ends.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        match self.stage {
            0 => {
                self.progress += BURROW_PACE * dt;
                self.phase = phase_of(self.progress);
                if self.phase > 2 {
                    self.stage = 1;
                    self.phase = 3;
                    self.progress = 3.5;
                }
            }
            1 => {
                if self.seconds < self.clock {
                    self.stage = 2;
                }
            }
            2 => {
                self.progress -= BURROW_PACE * dt;
                self.phase = phase_of(self.progress);
                if self.progress < 0.0 {
                    self.stage = 3;
                    self.phase = 0;
                }
            }
            _ => {}
        }
    }

    /// Whether it has ended.
    pub fn done(&self) -> bool {
        self.stage == 3
    }

    /// Its phase's model of [`BURROW_MODELS`].
    pub fn phase(&self) -> usize {
        self.phase
    }

    /// Its turn about the upright in the models' frame, a radian a second (`0x653790`,
    /// anticlockwise as seen from above).
    pub fn turn(&self) -> f32 {
        self.clock
    }

    /// Its brightness, `0.7 + 0.3·sin 2.5t`.
    fn brightness(&self) -> f32 {
        0.3f32.mul_add((2.5 * self.clock).sin(), 0.7)
    }

    /// Its lit pass's alpha, `⌊128·b⌋`, white.
    pub fn lit_alpha(&self) -> f32 {
        (128.0 * self.brightness()).trunc() / 255.0
    }

    /// Its added pass's grey, `⌊255·b⌋`.
    pub fn added_grey(&self) -> f32 {
        (255.0 * self.brightness()).trunc() / 255.0
    }

    /// Its glow's colour, `(⌊96·b⌋, ⌊100·b⌋, ⌊255·b⌋)`.
    pub fn glow_colour(&self) -> [f32; 3] {
        let b = self.brightness();
        [96.0, 100.0, 255.0].map(|c: f32| (c * b).trunc() / 255.0)
    }

    /// Its textures' offsets, the lit pass's `(sin 0.285t, cos 0.193t)` and the added pass's
    /// `(sin 0.247t, cos 0.125t)` (the texture transform's translation, `0x8000`).
    pub fn offsets(&self) -> [[f32; 2]; 2] {
        let t = self.clock;
        [
            [(0.285 * t).sin(), (0.193 * t).cos()],
            [(0.247 * t).sin(), (0.125 * t).cos()],
        ]
    }
}

/// The Underworld's FX types of its main quests 52 and 53 (#2918; docs/re/effects.md, "The
/// Underworld's glyphs"): the temple door's spikes, the four locks' glyphs (their variant the type
/// less 1175) and the glyphs' fire.
pub const DOOR_SPIKES: u32 = 1174;
pub const UW_GLYPHS: std::ops::RangeInclusive<u32> = 1175..=1178;
pub const UW_GLYPH_FIRE: u32 = 1179;

/// The textures' offsets of a glyph's model and of the fire's at the clock `t`, its two passes'
/// (the texture transform's translation, `0x898DC0`, `0x8990F0`): `(sin 0.285t, cos 0.193t)`, the
/// Dwarf's burrowing's lit pass's too, and `(sin 0.063t, cos 0.143t)`.
pub fn glyph_offsets(t: f32) -> [[f32; 2]; 2] {
    [
        [(0.285 * t).sin(), (0.193 * t).cos()],
        [(0.063 * t).sin(), (0.143 * t).cos()],
    ]
}

/// The temple door's spikes' model (`0x7C4470`), how many of the ten made are drawn, and their
/// tilt of the model's up toward its +x before each one's turn (`0x653850`).
pub const DOOR_SPIKE_MODEL: &str = "DOOR_SPIKE.GRN";
pub const DOOR_SPIKE_TEXTURE: &str = "door_spike";
const SPIKES_DRAWN: u8 = 6;
pub const SPIKE_TILT: f32 = 0.6;

/// A spike of the door (`+0x20AC`, `+0x20D8`): its size, the model's scale at its whole growth;
/// its foot's offset from the system's point along the models' diagonal (1, 1); and its turn about
/// the upright after its tilt (`0x653790`), so that each leans in over the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DoorSpike {
    pub size: f32,
    pub offset: [f32; 2],
    pub turn: f32,
}

/// The temple door's spikes (`cParticleSystem_doorspikes`): their growth from the ground, and
/// their state: growing for a second, standing until the scripts signal them, then sinking for a
/// second and gone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DoorSpikes {
    pub growth: f32,
    pub sinking: bool,
    pub signalled: bool,
}

impl DoorSpikes {
    /// The spikes `dt` seconds on (`0x7C4520`): grown by the time to 1; then, once signalled (a
    /// signal while they grow waits), sinking by the time, and gone below 0. Whether they stand.
    pub fn update(&mut self, dt: f32) -> bool {
        if self.sinking {
            self.growth -= dt;
            return self.growth >= 0.0;
        }
        if self.growth < 1.0 {
            self.growth = (self.growth + dt).min(1.0);
        } else if self.signalled {
            self.sinking = true;
        }
        true
    }

    /// The six spikes drawn (`0x7C4780`, `0x7C45C0`): the `i`-th of the size `7 + 2.7·⌊i/2⌋` at
    /// `13·(⌊i/2⌋ + 0.5)` along (1, 1), the even ones forward and turned by `3π/4`, the odd ones
    /// back and turned by `−π/4`.
    pub fn spikes() -> Vec<DoorSpike> {
        (0..SPIKES_DRAWN)
            .map(|i| {
                let pair = f32::from(i / 2);
                let along = 13.0 * (pair + 0.5);
                let forward = i % 2 == 0;
                DoorSpike {
                    size: 7.0 + 2.7 * pair,
                    offset: if forward {
                        [along, along]
                    } else {
                        [-along, -along]
                    },
                    turn: if forward {
                        3.0 * std::f32::consts::FRAC_PI_4
                    } else {
                        -std::f32::consts::FRAC_PI_4
                    },
                }
            })
            .collect()
    }
}

/// A glyph's models by its variant (`0x7C5100`), its textures (`0x7C4A00`): its model's in place
/// of its own and its rings', and its model's scale, lift and grey (`0x80808080`); its rings'
/// lift, half width, colour (`0xFF644B00`) and count; its glow's half side and colour
/// (`0xFF5E4700`).
pub const UW_GLYPH_MODELS: [&str; 4] = ["GLYPH_A.GRN", "GLYPH_B.GRN", "GLYPH_C.GRN", "GLYPH_D.GRN"];
pub const UW_GLYPH_TEXTURES: [&str; 3] =
    ["FX_MULTITEXBASE06", "fx_demonform_demon", "PARTICLE_GLOW03"];
pub const UW_GLYPH_SCALE: f32 = 0.35;
pub const UW_GLYPH_LIFT: f32 = 140.0;
pub const UW_GLYPH_GREY: f32 = 128.0 / 255.0;
pub const UW_RING_LIFT: f32 = 145.0;
pub const UW_RING_HALF: f32 = 3.0;
pub const UW_RING_COLOUR: [f32; 4] = [100.0 / 255.0, 75.0 / 255.0, 0.0, 1.0];
const UW_RINGS: usize = 20;
const UW_RING_POINTS: usize = 9;
pub const UW_GLOW_HALF: f32 = 100.0;
pub const UW_GLOW_COLOUR: [f32; 4] = [94.0 / 255.0, 71.0 / 255.0, 0.0, 1.0];

/// A lock's glyph (`cParticleSystem_uw_glyph`): its clock, its model's turn, and its twenty
/// rings' speeds and radii.
#[derive(Clone, Debug, PartialEq)]
pub struct UwGlyph {
    pub clock: f32,
    pub phase: f32,
    pub rings: [[f32; 2]; UW_RINGS],
}

impl UwGlyph {
    /// The glyph at its start (`0x7C5100`): each ring's speed `−0.45 − 0.8 r` and radius
    /// `10 + 5 r`, rolled in that order.
    pub fn new(dice: &mut impl Dice) -> Self {
        let rings = [(); UW_RINGS].map(|()| {
            let speed = -0.45 - 0.8 * unit(dice);
            let radius = 10.0 + 5.0 * unit(dice);
            [speed, radius]
        });
        Self {
            clock: 0.0,
            phase: 0.0,
            rings,
        }
    }

    /// The glyph `dt` seconds on (`0x7C4B40`): its clock, and its model's turn a radian a second,
    /// wrapped at a whole turn. It never ends.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        self.phase = (self.phase + dt).rem_euclid(std::f32::consts::TAU);
    }

    /// The ring `k`'s nine points about the glyph's rings' lift: an arc of 160° of 1.2 times its
    /// radius at the height `2(k − 10)`, turning at its speed times π a second.
    pub fn ring(&self, k: usize) -> [[f32; 3]; UW_RING_POINTS] {
        let [speed, radius] = self.rings.get(k).copied().unwrap_or([0.0; 2]);
        let height = 2.0 * (f32::from(u8::try_from(k).unwrap_or(0)) - 10.0);
        std::array::from_fn(|j| {
            let share = f32::from(u8::try_from(j).unwrap_or(0)) / 9.0;
            let angle = (share + speed * self.clock) * std::f32::consts::PI;
            [
                1.2 * radius * angle.cos(),
                1.2 * radius * angle.sin(),
                height,
            ]
        })
    }

    /// A ring's band facing the camera (`0x7C4C10`): at each point the pair 3 to each side of it,
    /// across the band's way and the view's, the last point taking the one before's.
    pub fn band(points: &[[f32; 3]; UW_RING_POINTS]) -> [[[f32; 3]; 2]; UW_RING_POINTS] {
        let across = |j: usize| {
            let [a, b] = [points[j], points[j + 1]];
            let [x, y, z] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            // The way × the view's (0, −2, −1) in the models' frame (`0x89094C`, `0x89074C`).
            let n = [2.0 * z - y, x, -2.0 * x];
            let length = n.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
            n.map(|v| UW_RING_HALF * v / length)
        };
        std::array::from_fn(|j| {
            let n = across(j.min(UW_RING_POINTS - 2));
            let p = points[j];
            [
                [p[0] + n[0], p[1] + n[1], p[2] + n[2]],
                [p[0] - n[0], p[1] - n[1], p[2] - n[2]],
            ]
        })
    }
}

/// The glyphs' fire's model, its textures (its model's two passes' and its glows'), and its
/// model's scale and lift (`0x7C54C0`, `0x7C5680`).
pub const UW_FIRE_MODEL: &str = "FIRE-GLYPH.GRN";
pub const UW_FIRE_TEXTURES: [&str; 3] =
    ["FX_MULTITEXBASE03", "FX_MULTITEXBASE06", "PARTICLE_GLOW03"];
pub const UW_FIRE_SCALE: f32 = 0.16;
pub const UW_FIRE_LIFT: f32 = 130.0;
const UW_FIRE_COUNT: usize = 300;

/// The glyphs' fire (`cParticleSystem_uw_glyph_fire`): its glows about its sign, its clock and
/// its model's turn; it never ends of itself.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphFire {
    pub system: System,
    pub phase: f32,
}

impl Default for GlyphFire {
    fn default() -> Self {
        Self {
            system: System::new(UW_FIRE_COUNT),
            phase: 0.0,
        }
    }
}

impl GlyphFire {
    /// Its layer (`+0x24AC`): the life −150 a second.
    pub fn layers() -> [Layer; 1] {
        [Layer {
            life: -150.0,
            ..Layer::default()
        }]
    }

    /// Its block (`+0x24CC`): the size 20 ± 5, still, within (25, 25, 45) of 128 over its point,
    /// one every 0.015 s at the detail 2.
    pub fn blocks() -> [Block; 1] {
        [Block {
            size: spread(20.0, 5.0),
            offset: spread([0.0, 0.0, 128.0], [25.0, 25.0, 45.0]),
            interval: 0.015,
            ..Block::default()
        }]
    }

    /// Its ramp (`+0x20AC`): from black up to a faint red over 40 entries, to a faint orange over
    /// 160 and back to black over 56, its alpha 0 throughout.
    pub fn ramp() -> Ramp {
        Ramp::new(
            [0.0; 4],
            &[
                ([0.125, 0.011_718_75, 0.001_953_125, 0.0], 40),
                ([0.125, 0.042_968_75, 0.003_906_25, 0.0], 160),
                ([0.0; 4], 56),
            ],
        )
    }

    /// The fire `dt` seconds on (`0x7C5600`): its model's turn a radian a second, wrapped at a
    /// whole turn, and its glows aged and emitted.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        self.phase = (self.phase + dt).rem_euclid(std::f32::consts::TAU);
        let layers = Self::layers();
        self.system.update(dt, &layers);
        self.system
            .emit(&Self::blocks(), &layers, UW_FIRE_COUNT, dice);
    }
}

/// A phase's index of the progress `progress`, truncated as `__ftol` takes it.
fn phase_of(progress: f32) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a progress of 0 to 3.5, its whole part"
    )]
    let phase = progress.clamp(0.0, 3.0) as usize;
    phase
}

/// The Dwarf's war cry's sign's textures, its glow's and its rays' (`+0x20C4`, `+0x20C0`), and
/// its colour, (64, 128, 255).
pub const WAR_CRY_SIGN_TEXTURES: [&str; 2] = ["PARTICLE_GLOW03", "PARTICLE_LINE02"];
pub const WAR_CRY_BLUE: [f32; 3] = [64.0 / 255.0, 128.0 / 255.0, 1.0];
/// Its rays' half width, and where they start and end from its place at the whole fade.
pub const WAR_CRY_RAY_HALF: f32 = 4.0;
pub const WAR_CRY_RAY_FROM: f32 = 20.0;
const WAR_CRY_RAY_TO: f32 = 65.0;
/// Its rays about it, the share of the round its sweep takes, and how fast its phase goes back.
const WAR_CRY_RAYS: u8 = 80;
const WAR_CRY_SWEEP: f32 = 0.4;
const WAR_CRY_TURN: f32 = 0.35;

/// A ray of the war cry's sign: its angle about the upright, its outer end's distance, and the
/// alphas it is drawn at, once whole and three more times where it flashes.
#[derive(Clone, Debug, PartialEq)]
pub struct Ray {
    pub angle: f32,
    pub outer: f32,
    pub alphas: Vec<f32>,
}

/// The sign of the Dwarf's war cry on its bearer (1150, `cParticleSystem_kriegsschrei_sign`, its
/// start `0x7B8E10`, run `0x7B88E0` and draw `0x7B89C0`; docs/re/effects.md, "The Dwarf's war
/// cry's sign"): for the boon's seconds a blue glow flat at its feet and two opposite fans of
/// blue rays flat about it, each of 40% of the round, its leading rays the longest, going round
/// once in 2.86 s, the rays flashing where they pass a side; fading in over 2 s and out over 2 s
/// past its seconds.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WarCrySign {
    clock: f32,
    seconds: f32,
    stage: u8,
    fade: f32,
    phase: f32,
}

impl WarCrySign {
    /// A sign for `seconds`, the boon's.
    pub fn new(seconds: f32) -> Self {
        Self {
            clock: 0.0,
            seconds,
            stage: 0,
            fade: 0.0,
            phase: 0.0,
        }
    }

    /// A run of `dt` seconds: its clock on, its phase back by 0.35 a second, wrapping; it fades in
    /// by 0.5 a second to 1, holds through its seconds, then fades out by 0.5 a second.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        self.phase -= WAR_CRY_TURN * dt;
        if self.phase < 0.0 {
            self.phase += 1.0;
        }
        match self.stage {
            0 => {
                self.fade += 0.5 * dt;
                if self.fade > 1.0 {
                    self.fade = 1.0;
                    self.stage = 1;
                }
            }
            1 => {
                if self.seconds < self.clock {
                    self.stage = 2;
                }
            }
            _ => self.fade = (self.fade - 0.5 * dt).max(0.0),
        }
    }

    /// Whether it has faded out.
    pub fn done(&self) -> bool {
        self.stage == 2 && self.fade <= 0.0
    }

    /// Its glow's half side, 30 at the whole fade.
    pub fn glow_half(&self) -> f32 {
        30.0 * self.fade
    }

    /// Its rays: of the 80 at the shares `f = i/80` of the round, those within the sweep of 0.4
    /// past its phase `p`, at `δ = f − p` (wrapped), each reaching `20 + 45·(1 − 2.5·δ)·fade`,
    /// at the angle `2π·f` and again at `2π·f + π`; where `S = sin 2π(f + p)` passes 0.5, drawn
    /// three more times at the alpha `⌊510·(S − 0.5)⌋`.
    pub fn rays(&self) -> Vec<Ray> {
        let p = self.phase;
        let mut rays = Vec::new();
        for i in 0..WAR_CRY_RAYS {
            let f = f32::from(i) * 0.0125;
            let within = |f: f32| p < f && f < p + WAR_CRY_SWEEP;
            if !within(f) && !within(f + 1.0) {
                continue;
            }
            let mut delta = f - p;
            if delta < 0.0 {
                delta += 1.0;
            }
            let outer = (1.0 - 2.5 * delta).mul_add(
                (WAR_CRY_RAY_TO - WAR_CRY_RAY_FROM) * self.fade,
                WAR_CRY_RAY_FROM,
            );
            let flash = (std::f32::consts::TAU * (f + p)).sin();
            let mut alphas = vec![1.0];
            if flash > 0.5 {
                let alpha = (510.0 * (flash - 0.5)).trunc() / 255.0;
                alphas.extend([alpha; 3]);
            }
            let angle = std::f32::consts::TAU * f;
            for angle in [angle, angle + std::f32::consts::PI] {
                rays.push(Ray {
                    angle,
                    outer,
                    alphas: alphas.clone(),
                });
            }
        }
        rays
    }
}

/// The Dwarf's greed's sparks' texture (`+0x294C`), the bone they stand at, its light's colour
/// at its brightest's half, (1, 0.5, 0.1), and its sparks at most (`0x5A0C50`).
pub const GREED_TEXTURE: &str = "PARTICLE_SPARK07";
pub const GREED_BONE: &str = "Bip01 Neck";
pub const GREED_LIGHT: [f32; 3] = [1.0, 0.5, 0.1];
const GREED_COUNT: usize = 100;
/// Its sparks' white cores' size, a share of theirs (the second pass of `0x7BB830`).
pub const GREED_CORE: f32 = 0.4;
/// How long its light stays at a point before it leaps to another.
const GREED_LEAP: f32 = 0.2;

/// The Dwarf's greed (1155, `cParticleSystem_dwarf_gier`, its start `0x7BB8D0`, run `0x7BB620`
/// and draw `0x7BB830`; docs/re/effects.md, "The Dwarf's greed"): for its seconds tiny sparks
/// about his neck, a spark every 0.007 s within 18 across and 20 up and down of a point 15 under
/// it, swelling, brightening from black to gold, held, then fading over 0.32 s, each with a white
/// core; and its light leaping about them every 0.2 s, flaring up and out each time; past its
/// seconds it ends with its last spark.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Greed {
    pub sparks: System,
    seconds: f32,
    leap: f32,
    light: [f32; 3],
    ramps: [Ramp; 2],
}

impl Greed {
    /// The greed for `seconds`, its spell's value 0 at its level (`19 + L`).
    pub fn new(seconds: f32) -> Self {
        let ramp = |[r, g, b]: [f32; 3]| {
            let black = [0.0, 0.0, 0.0, 1.0];
            let colour = [r / 255.0, g / 255.0, b / 255.0, 1.0];
            Ramp::new(black, &[(colour, 60), (colour, 140), (black, 56)])
        };
        Self {
            sparks: System::new(GREED_COUNT),
            seconds,
            leap: 0.0,
            light: [0.0; 3],
            ramps: [ramp([223.0, 153.0, 17.0]), ramp([254.0, 254.0, 254.0])],
        }
    }

    /// Its sparks' block: the size 3 ± 2 at a point within (18, 18, 20) of (0, 0, −15) from the
    /// neck, still, every 0.007 s.
    fn block() -> Block {
        Block {
            size: spread(3.0, 2.0),
            offset: spread([0.0, 0.0, -15.0], [18.0, 18.0, 20.0]),
            interval: 0.007,
            ..Block::default()
        }
    }

    /// A run of `dt` seconds: its clock on and its sparks aged, made within its seconds; its
    /// light's time down, and spent, 0.2 again at a point at random within its sparks' block.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [Layer {
            life: -800.0,
            size: 1.0,
            ..Layer::default()
        }];
        self.sparks.update(dt, &layers);
        if self.sparks.clock < self.seconds {
            self.sparks
                .emit(&[Self::block()], &layers, GREED_COUNT, dice);
        }
        self.leap -= dt;
        if self.leap < 0.0 {
            self.leap = GREED_LEAP;
            let block = Self::block();
            // Its rolls of `z`, `y`, then `x`.
            let [z, y, x] =
                [2, 1, 0].map(|k| block.offset.value[k] + block.offset.spread[k] * signed(dice));
            self.light = [x, y, z];
        }
    }

    /// Whether it is over: its seconds passed and its last spark gone.
    pub fn done(&self) -> bool {
        self.sparks.clock >= self.seconds && self.sparks.particles.is_empty()
    }

    /// Its light's point from the neck.
    pub fn light_point(&self) -> [f32; 3] {
        self.light
    }

    /// Its light's colour: `2·sin(5π·τ)` times [`GREED_LIGHT`], `τ` its time left at its point,
    /// from dark up to twice and back over its 0.2 s.
    pub fn light_colour(&self) -> [f32; 3] {
        let flare = 2.0 * (5.0 * std::f32::consts::PI * self.leap).sin();
        GREED_LIGHT.map(|c| c * flare.max(0.0))
    }

    /// A spark's colour at its life: gold, else the white of its core.
    pub fn colour(&self, life: f32, core: bool) -> [f32; 4] {
        self.ramps[usize::from(core)].at(life)
    }
}

/// The Dwarf's armour's (1021) and steel's (1022) textures, each a ring of runes on black.
pub const DWARF_ARMOUR_TEXTURES: [&str; 2] = ["fx_dwarf_panzer", "fx_dwarf_stahl"];
/// Their rings' half side; the copies stacked over the first and how far apart, by the height
/// `0.2·(sin t + 2)` at the whole fade; how fast they turn, in radians a second.
pub const DWARF_ARMOUR_HALF: f32 = 45.0;
const DWARF_ARMOUR_COPIES: u8 = 70;
const DWARF_ARMOUR_TURN: f32 = 0.6524;

/// The Dwarf's armour (1021, `cParticleSystem_panzer`, its start `0x7B7B50`, run `0x7B78E0` and
/// draw `0x7B79A0`) or steel (1022, `cParticleSystem_stahl`, `0x7BA240`, `0x7B9FE0`, `0x7BA0A0`)
/// on its bearer (docs/re/effects.md, "The Dwarf's armour and steel"): its ring flat at the
/// bearer's feet and 70 fainter copies stacked over it, a column breathing up and down, turning,
/// its colour swinging between red and green, fading in over 2 s and out over 2 s from half a
/// second before its seconds end; its light the same colour, unfaded.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DwarfArmour {
    steel: bool,
    clock: f32,
    seconds: f32,
    stage: u8,
    fade: f32,
}

impl DwarfArmour {
    /// The armour's, or the steel's where `steel`, for `seconds`, its spell's value 0 at its level.
    pub fn new(steel: bool, seconds: f32) -> Self {
        Self {
            steel,
            clock: 0.0,
            seconds,
            stage: 0,
            fade: 0.0,
        }
    }

    /// Its texture of [`DWARF_ARMOUR_TEXTURES`].
    pub fn texture(&self) -> &'static str {
        DWARF_ARMOUR_TEXTURES[usize::from(self.steel)]
    }

    /// A run of `dt` seconds: its clock on; it fades in by 0.5 a second to 1, holds until half a
    /// second before its seconds, then fades out by 0.5 a second.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        match self.stage {
            0 => {
                self.fade += 0.5 * dt;
                if self.fade > 1.0 {
                    self.fade = 1.0;
                    self.stage = 1;
                }
            }
            1 => {
                if self.seconds - 0.5 < self.clock {
                    self.stage = 2;
                }
            }
            _ => self.fade = (self.fade - 0.5 * dt).max(0.0),
        }
    }

    /// Whether it has faded out.
    pub fn done(&self) -> bool {
        self.stage == 2 && self.fade <= 0.0
    }

    /// Its colour, of its light and its rings: with `c = cos 0.5425·t`, the armour's
    /// `(0.15 + 0.35·(1 + c), 0.15 + 0.35·(1 − c), 0.137)`, the steel's
    /// `(0.25 + 0.2·c, 0.25 − 0.2·c, 1)`.
    pub fn colour(&self) -> [f32; 3] {
        let c = (0.5425 * self.clock).cos();
        if self.steel {
            [0.2f32.mul_add(c, 0.25), 0.2f32.mul_add(-c, 0.25), 1.0]
        } else {
            [
                0.35f32.mul_add(1.0 + c, 0.15),
                0.35f32.mul_add(1.0 - c, 0.15),
                0.137,
            ]
        }
    }

    /// Its rings' turn: the armour's `−0.6524·t`, the steel's `+0.6524·t`.
    pub fn turn(&self) -> f32 {
        let turn = DWARF_ARMOUR_TURN * self.clock;
        if self.steel { turn } else { -turn }
    }

    /// Its rings' colour at the alpha `alpha`: the colour's bytes, the blue the armour's 34 or the
    /// steel's 255.
    fn ring_colour(&self, alpha: f32) -> [f32; 4] {
        let [r, g, _] = self.colour().map(|c| (c * 255.0).trunc() / 255.0);
        let b = if self.steel { 1.0 } else { 34.0 / 255.0 };
        [r, g, b, alpha]
    }

    /// Its rings, each its height over the bearer's feet and its colour: the first at the alpha
    /// `⌊140·f⌋`, then the copy `i` of 0 to 69 at `i·0.2·(sin t + 2)·f` and the alpha
    /// `⌊45·(1 − i/70)·f⌋`.
    pub fn rings(&self) -> Vec<(f32, [f32; 4])> {
        let byte = |a: f32| a.trunc() / 255.0;
        let step = 0.2 * (self.clock.sin() + 2.0) * self.fade;
        let copies = f32::from(DWARF_ARMOUR_COPIES);
        std::iter::once((0.0, self.ring_colour(byte(140.0 * self.fade))))
            .chain((0..DWARF_ARMOUR_COPIES).map(|i| {
                let i = f32::from(i);
                let alpha = byte(45.0 * (1.0 - i / copies) * self.fade);
                (i * step, self.ring_colour(alpha))
            }))
            .collect()
    }
}

/// The call of death's sign at a kill, its texture (`+0x20B0`).
pub const DOOM_SIGN_TEXTURE: &str = "fx_transdim_sign";

/// The Daemon's call of death's sign at a kill (1010, `cParticleSystem_callofdeath`, its start
/// `0x7AFD70`, run `0x7AFC10` and draw `0x7AFC60`; docs/re/effects.md, "The call of death's
/// sign"): at the corpse of each creature killed by one who holds the call of death, flat on the
/// ground, its sign of the half side 1.4 times the dead type's size three times over, each turned
/// the less the later it is drawn, braking, fading from the third on over 1.76 s.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DoomSign {
    clock: f32,
    fade: f32,
    size: f32,
}

impl DoomSign {
    /// A sign at the corpse of a type of the size `size` (`items.pak +0x14`, 50 for 0), of the fade
    /// 3.
    pub fn new(size: f32) -> Self {
        Self {
            clock: 0.0,
            fade: 3.0,
            size,
        }
    }

    /// A run of `dt` seconds: its clock on, its fade down by 1.7 a second.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        self.fade = (self.fade - 1.7 * dt).max(0.0);
    }

    /// Whether its fade is gone.
    pub fn done(&self) -> bool {
        self.fade <= 0.0
    }

    /// Its signs' half side, 1.4 times its size.
    pub fn half(&self) -> f32 {
        1.4 * self.size
    }

    /// Its signs, each its turn and its alpha, none at its first: `⌊f⌋` whole, the `j`-th turned
    /// by `0.3/(t + 0.2·j)`, and one more of the alpha of the fade's fraction, `⌊255·frac f⌋`,
    /// turned a step further.
    pub fn signs(&self) -> Vec<(f32, f32)> {
        if self.clock == 0.0 {
            return Vec::new();
        }
        let whole = self.fade.trunc();
        let last = ((self.fade - whole) * 255.0).trunc() / 255.0;
        let mut at = self.clock;
        let mut signs = Vec::new();
        for _ in 0..whole_count(whole) {
            signs.push((0.3 / at, 1.0));
            at += 0.2;
        }
        signs.push((0.3 / at, last));
        signs
    }
}

/// A count of whole signs, the fade's whole part (0 to 3).
fn whole_count(whole: f32) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a fade of 0 to 3, its whole part, as `__ftol` takes it"
    )]
    let count = whole.clamp(0.0, 3.0) as u8;
    count
}

/// The sparks' texture of an arrow's fire and poison, and their particles at most (`0x5A0C50`).
pub const ARROW_SPARKS_TEXTURE: &str = "PARTICLE_GLOW01";
const ARROW_SPARKS_COUNT: usize = 500;

/// The sparks of an arrow's fire or poison, `cParticleSystem_magicfire` (`FX_MAGICFIRE`, 796, its
/// start `0x77A8E0`, its run `0x77A650` and its draw `0x77A6C0`) and `cParticleSystem_magicgift`
/// (`FX_MAGICGIFT`, 808, `0x77C3E0`), of the variant 1, at the share `share` that its event
/// carries (`+0x3C`, in thousandths): 0 for an arrow, its element's for a weapon in hand; a
/// spark of `PARTICLE_GLOW01` every 0.1 s at a point at random along the arrow's shaft (its bones
/// `weapon_fx01` and `weapon_fx02`, `0x766200`), of the size `2·(share + 1)` growing by
/// `15·share + 10` a second, living 0.425 s (−600), riding with the arrow (the system's flags
/// `0x1204`), added by the alpha of its life in its element's colour; the fire lights the night
/// by `200 + 200·share`.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrowSparks {
    pub system: System,
    share: f32,
    colour: [f32; 3],
    lights: bool,
}

impl ArrowSparks {
    /// The sparks of an arrow of `element`: of the share 0 whatever its element's, which its shot's
    /// event carries (`0x5BD76E`, #2093); the arrow's own share sizes its line of glows alone.
    pub fn of_arrow(element: crate::arrows::Element) -> Option<Self> {
        Self::new(element, 0.0)
    }

    /// The sparks of a weapon in hand of `element` at `share`: its share in thousandths, truncated,
    /// as its event carries it (`0x5CE308`) and the start takes it back (`0x77A8E0`).
    pub fn of_weapon(element: crate::arrows::Element, share: f32) -> Option<Self> {
        Self::new(element, (share * 1000.0).trunc() * 0.001)
    }

    /// The sparks of `element` at `share`: none of the magic, which only glows.
    fn new(element: crate::arrows::Element, share: f32) -> Option<Self> {
        let (colour, lights) = match element {
            crate::arrows::Element::Fire => ([255.0, 136.0, 68.0], true),
            crate::arrows::Element::Poison => ([68.0, 255.0, 68.0], false),
            crate::arrows::Element::Magic => return None,
        };
        Some(Self {
            system: System::new(ARROW_SPARKS_COUNT),
            share,
            colour: colour.map(|c: f32| c / 255.0),
            lights,
        })
    }

    fn layer(&self) -> Layer {
        Layer {
            life: -600.0,
            size: self.share * 15.0 + 10.0,
            ..Layer::default()
        }
    }

    fn block(&self) -> Block {
        Block {
            size: spread((self.share + 1.0) * 2.0, 0.0),
            interval: 0.1,
            ..Block::default()
        }
    }

    /// A spark's colour at its life: its element's, at the alpha of its life (the draw's flag 2).
    pub fn colour(&self, life: f32) -> [f32; 4] {
        let [r, g, b] = self.colour;
        [r, g, b, life.clamp(0.0, 255.0) / 255.0]
    }

    /// Its light's radius: the fire's `200 + 200·share` (`0x77A9C7`), none of the poison.
    pub fn light(&self) -> f32 {
        if self.lights {
            self.share * 200.0 + 200.0
        } else {
            0.0
        }
    }

    /// A run of `dt` seconds, the arrow's shaft gone from `from` to `to` in its frame: its sparks
    /// age, and new ones rise along the way the shaft swept.
    pub fn update(
        &mut self,
        dt: f32,
        (from, to): ([[f32; 3]; 2], [[f32; 3]; 2]),
        dice: &mut impl Dice,
    ) {
        let layers = [self.layer()];
        self.system.update(dt, &layers);
        self.system.emit_along_segment(
            &[self.block()],
            &layers,
            ARROW_SPARKS_COUNT,
            (from, to),
            dt,
            dice,
        );
    }
}

/// The burning bone's texture, its grid and its light (`0x775420`, `0x77583D`).
pub const BURNING_BONE_TEXTURE: &str = "PARTICLE_FIRE01";
pub const BURNING_BONE_GRID: u8 = 4;
pub const BURNING_BONE_LIGHT: f32 = 150.0;
/// Its particles at most (`0x5A0C50`), and how long it makes flames past its start.
const BURNING_BONE_COUNT: usize = 300;
const BURNING_BONE_BURNS: f32 = 0.5;

/// The bones of the table of bones' names that a blaze rolls, 0 to 49, and the `+0x34` of each
/// that burns (`0x584E17` to `0x584F60`, #4098).
pub const BLAZE_BONES: usize = 50;
const BLAZE_SIZE: f32 = 100.0;

/// The bones of the table of bones' names that a blaze rolls to burn (`0x584E17` to `0x584F60`,
/// #4098): as the effect 62's burn in fire is added on a creature, each of the bones 0 to 49 of a
/// roll of 0 to 2 (`0x443B20(0, 2)`) of 0, about a third of them; of those the creature's
/// skeleton holds, each burns ([`BurningBone::blaze`]).
pub fn blaze_bones(dice: &mut impl Dice) -> Vec<usize> {
    (0..BLAZE_BONES).filter(|_| dice.below(3) == 0).collect()
}

/// A burning bone, `cParticleSystem_burningBone` (`FX_BURNING_BONE`, 788, its start `0x775750`
/// and its run `0x7754B0`), which keeps to its creature's bone (the FX event `0x14`, the bone 20,
/// `Bip01 Head`): from `−0.1·delay` until 0.5 s on its clock a flame of `PARTICLE_FIRE01` every
/// 0.02 s within 6 of the bone on each axis, of the velocity (5, 5, 15) ± 3, a buoyancy of
/// −100 ± 20 that falls by 100 a second, so that it rises ever faster, of a size by the event's
/// `+0x34` (10 for 0, a fifth of it up to 60, else 12) growing by 4 a second, living 0.36 s
/// (−700), in a grey of `+0x34 + 35` (white for 0 and above 220), added whole, turned, its 4 × 4
/// frames played once over its life; it lights the night by 150 and ends with its last flame.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BurningBone {
    pub system: System,
    clock: f32,
    size: f32,
    pub grey: f32,
    burning: bool,
}

impl BurningBone {
    /// A burning bone of the event's `+0x34` `size` and `+0x3C` `delay`.
    pub fn new(size: f32, delay: u32) -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a grey of 0 to 255 or more, truncated as `__ftol` does"
        )]
        let grey = (size + 35.0).max(0.0) as u32;
        let grey = if grey > 255 || grey == 35 { 255 } else { grey };
        let flame = if size == 0.0 {
            10.0
        } else if size <= 60.0 {
            size * 0.2
        } else {
            12.0
        };
        let delay = f32::from(u16::try_from(delay).unwrap_or(u16::MAX));
        Self {
            system: System::new(BURNING_BONE_COUNT),
            clock: delay * -0.1,
            size: flame,
            grey: f32::from(u8::try_from(grey).unwrap_or(u8::MAX)) / 255.0,
            burning: true,
        }
    }

    /// A bone of a blaze of the burn's `seconds` (`0x584F60`, #4098): of the `+0x34` 100, flames
    /// of the size 12 in the grey 135, from its clock's `−⌊10·seconds⌋ / 10` on.
    pub fn blaze(seconds: f32) -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "tenths of a burn's seconds, whole as `__ftol` makes them"
        )]
        let delay = (seconds * 10.0) as u32;
        Self::new(BLAZE_SIZE, delay)
    }

    fn layer() -> Layer {
        Layer {
            buoyancy: -100.0,
            life: -700.0,
            size: 4.0,
            ..Layer::default()
        }
    }

    fn block(&self) -> Block {
        Block {
            buoyancy: spread(-100.0, 20.0),
            size: spread(self.size, 0.0),
            velocity: spread([5.0, 5.0, 15.0], [3.0; 3]),
            offset: spread([0.0; 3], [6.0; 3]),
            interval: 0.02,
            ..Block::default()
        }
    }

    /// A run of `dt` seconds, its bone gone from `from` to `to` in its frame (`0x7754B0`): its
    /// flames age and, until its clock passes 0.5 s, new ones leave along the way.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        self.clock += dt;
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if self.burning {
            let block = self.block();
            self.system
                .emit_along(&[block], &layers, BURNING_BONE_COUNT, (from, to), dt, dice);
        }
        if self.clock > BURNING_BONE_BURNS {
            self.burning = false;
        }
    }

    /// Whether it ended: its flames done and gone.
    pub fn done(&self) -> bool {
        !self.burning && self.system.particles.is_empty()
    }
}

/// The texture of an item's lines of glows (`0x40DA80`, the display's `+0xD4`, loaded at
/// `0x401353`).
pub const GLOW_LINE_TEXTURE: &str = "PARTICLE_GLOW01";

/// A line of glows that an item draws of its own (`0x5BEE90`, through `0x40DA80`): its glows a
/// unit of its length, the half side of each, and its colour (`0xAARRGGBB`), added by its alpha
/// (the source's alpha, the render flag 8 off).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlowLine {
    pub density: f32,
    pub half: f32,
    pub argb: u32,
}

impl GlowLine {
    /// Its colour, red, green, blue and alpha.
    pub fn colour(&self) -> [f32; 4] {
        argb(self.argb)
    }

    /// Its glows' points from `a` to `b`: `⌊length · density⌋` of them, at least one, from `a`
    /// on at even steps, `b` left out.
    pub fn points(&self, a: [f32; 3], b: [f32; 3]) -> Vec<[f32; 3]> {
        let step = std::array::from_fn::<f32, 3, _>(|axis| b[axis] - a[axis]);
        let length = step.iter().map(|d| d * d).sum::<f32>().sqrt();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a count of glows, truncated as `__ftol` does"
        )]
        let count = ((length * self.density) as u32).max(1);
        let count_f = f64::from(count);
        (0..count)
            .map(|k| {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a share of the line of 0 to 1"
                )]
                let share = (f64::from(k) / count_f) as f32;
                std::array::from_fn(|axis| a[axis] + step[axis] * share)
            })
            .collect()
    }
}

/// The segments of an item's line of glows over the first `found` of its bones 15, 16 and 17
/// (`weapon_fx01` to `weapon_fx03`, `0x5BEE90`): a glow at the first for one, from the first to
/// the second for two, and on from the second to the third for three; none for none.
pub fn glow_segments(found: usize) -> &'static [(usize, usize)] {
    match found {
        0 => &[],
        1 => &[(0, 0)],
        2 => &[(0, 1)],
        _ => &[(0, 1), (1, 2)],
    }
}

/// A glow that an item draws of its own at one of its bones (`0x5BEE90`, through `0x40E2B0`): its
/// half side, its colour (`0xAARRGGBB`), added whole (the source `ONE`, the render flag 8), and
/// its texture (the display's `+0xD8` or `+0xE0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub half: f32,
    pub argb: u32,
    pub texture: &'static str,
}

impl Glow {
    /// Its colour, red, green, blue and alpha.
    pub fn colour(&self) -> [f32; 4] {
        argb(self.argb)
    }
}

/// The bones at which an item's model glows blue, as many of them from the first as it has
/// (`0x5BE5E0`, the names of `0x401010`): the Seraphim's wings 2 and 4, her lance and her long
/// swords.
pub const BLUE_GLOW_BONES: [&str; 10] = [
    "stdfx_bone01",
    "stdfx_bone02",
    "stdfx_bone03",
    "stdfx_bone04",
    "stdfx_bone05",
    "stdfx_bone06",
    "stdfx_bone07",
    "stdfx_bone08",
    "stdfx_bone09",
    "stdfx_bone10",
];

/// The glow at each of those bones (`0x5BF433`): of a half side 15, blue, of `PARTICLE_GLOW03`.
pub const BLUE_GLOW: Glow = Glow {
    half: 15.0,
    argb: 0xFF10_80FF,
    texture: "PARTICLE_GLOW03",
};

/// The bones at which the wings of the second renderer's effect 9 glitter (`0x5BF540`), and
/// their glitter's texture (the display's `+0xE0`).
pub const GLITTER_BONES: [&str; 4] = ["sera03_fx0", "sera03_fx1", "sera03_fx2", "sera03_fx3"];
pub const GLITTER_TEXTURE: &str = "PARTICLE_SERA03";

/// A glitter's glow at each of those bones and each frame (`0x5BF576`): white, of
/// `PARTICLE_SERA03`, of a half side of 3 to 4 at random.
pub fn wings_glitter(dice: &mut impl Dice) -> Glow {
    Glow {
        half: share(dice) + 3.0,
        argb: 0xFFFF_FFFF,
        texture: GLITTER_TEXTURE,
    }
}

/// The type of the Seraphim's staff (`SeraBFG`), the lightsaber's, and the second renderer's
/// effect of the glittering wings (`Item::model_effect`, `SeraWings05`).
pub const SERAPHIM_STAFF: u32 = 0xEE1;
pub const LIGHTSABER: u32 = 0xC00;
pub const GLITTERING_WINGS: u8 = 9;

/// The Seraphim's staff's line along its bones 15 and 16 (`0x5BF4E6`).
const SERAPHIM_STAFF_LINE: [GlowLine; 1] = [GlowLine {
    density: 0.3,
    half: 15.0,
    argb: 0x3888_88FF,
}];

/// The lightsaber's two lines along its bones 15 and 16 (`0x5BF77B`, `0x5BF7CA`): a thin core
/// and a wide faint halo.
const LIGHTSABER_LINES: [GlowLine; 2] = [
    GlowLine {
        density: 0.8,
        half: 1.5,
        argb: 0xFF88_88FF,
    },
    GlowLine {
        density: 0.1,
        half: 10.0,
        argb: 0x4088_88FF,
    },
];

/// What an item's model draws of its own by its type, besides its element's line
/// (`crate::arrows::element_line`) and its bones' blue glows ([`BLUE_GLOW_BONES`]): its lines
/// along its bones 15 and 16, and whether it glitters at its [`GLITTER_BONES`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OwnGlows {
    pub lines: &'static [GlowLine],
    pub glitters: bool,
}

/// What an item of the type `item` draws of its own (`0x5BEE90`), its weapon record's parent
/// `parent` (`Weapon.pak +0x24`, 0 for none) and its entry's effect of the second renderer
/// `effect` (`Item::model_effect`'s kind): the Seraphim's staff's line, the two lines of a
/// lightsaber, its own type or of that parent (`0x4283C0`), and the glittering wings' glitter.
pub fn own_glows(item: u32, parent: u32, effect: Option<u8>) -> OwnGlows {
    let lines: &'static [GlowLine] = if item == SERAPHIM_STAFF {
        &SERAPHIM_STAFF_LINE
    } else if item == LIGHTSABER || parent == LIGHTSABER {
        &LIGHTSABER_LINES
    } else {
        &[]
    };
    OwnGlows {
        lines,
        glitters: effect == Some(GLITTERING_WINGS),
    }
}

/// The ring's texture, its quads' share of its particles' sizes, its light, and its particles at
/// most (`0x7AB500`, `0x7AB680`, `0x7AB6F0`).
pub const REANIMATE_TEXTURE: &str = "PARTICLE_LINE01";
pub const REANIMATE_SIZE: f32 = 0.125;
pub const REANIMATE_LIGHT: f32 = 200.0;
const REANIMATE_COUNT: usize = 500;
/// How fast its point turns about its place, in radians a second, and how far from it.
const REANIMATE_TURN: f32 = 10.0;
const REANIMATE_RADIUS: f32 = 25.0;

/// The ring about a creature that a caster raises (924, `FX_REANIMATE`,
/// `cParticleSystem_reanimate`, its constructor `0x7AB500`, its start `0x7AB6F0`, its run
/// `0x7AB590` and its draw `0x7AB680`; the FX event `0x84`): a point that turns once about its
/// place on a circle of 25, at ten radians a second (some 0.63 s), leaves particles of
/// `PARTICLE_LINE01` that stand where they are born, one every 0.004 s at the detail 2, of a size
/// of 40 ± 10 falling by 10 a second, living 2.55 s (−100), a pale blue that rises over the first
/// 10 entries of their life, holds over 200 and fades over the last 46 ([`Reanimate::ramp`]);
/// drawn standing on their feet at an eighth of their size, the ramp's colour added by its alpha
/// (the flags `0x89`); it lights the night by 200 and ends with its last particle.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Reanimate {
    pub system: System,
    angle: f32,
}

impl Default for Reanimate {
    fn default() -> Self {
        Self::new()
    }
}

impl Reanimate {
    /// A ring as it starts, its point at the angle 0.
    pub fn new() -> Self {
        Self {
            system: System::new(REANIMATE_COUNT),
            angle: 0.0,
        }
    }

    fn layer() -> Layer {
        Layer {
            life: -100.0,
            size: -10.0,
            ..Layer::default()
        }
    }

    /// Its block at its point's angle `angle`: its offset on the circle.
    fn block(angle: f32) -> Block {
        let (sin, cos) = angle.sin_cos();
        Block {
            size: spread(40.0, 10.0),
            offset: spread(
                [REANIMATE_RADIUS * cos, REANIMATE_RADIUS * sin, 0.0],
                [0.0; 3],
            ),
            interval: 0.004,
            ..Block::default()
        }
    }

    /// Its ramp (`+0x20AC`): (100, 100, 256) of 256, from nothing to whole over 10 entries,
    /// whole over 200, to nothing over 46.
    pub fn ramp() -> Ramp {
        let blue = |alpha: f32| [100.0 / 256.0, 100.0 / 256.0, 1.0, alpha];
        Ramp::new(
            blue(0.0),
            &[(blue(1.0), 10), (blue(1.0), 200), (blue(0.0), 46)],
        )
    }

    /// A run of `dt` seconds (`0x7AB590`): its particles age, and while its point has not turned
    /// once it leaves new ones from it.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if self.angle < std::f32::consts::TAU {
            let block = Self::block(self.angle);
            self.system.emit(&[block], &layers, REANIMATE_COUNT, dice);
        }
        self.angle += dt * REANIMATE_TURN;
    }

    /// Whether it ended: its turn over and its particles gone.
    pub fn done(&self) -> bool {
        self.angle >= std::f32::consts::TAU && self.system.particles.is_empty()
    }
}

/// The blast's flames' textures, the mine's and the bomb trap's, of a grid of 4; its scorch's two,
/// one by a coin; the trap's ring's; the scorch's half side; the ring's width and segments; the
/// quake of a mine's blast (`0x779960`, `0x779B60`, `0x7BAD70`).
pub const EXPLOSION_FLAMES: [&str; 2] = ["PARTICLE_FIRE01", "PARTICLE_FIRE04"];
pub const EXPLOSION_GRID: u8 = 4;
pub const EXPLOSION_SCORCHES: [&str; 2] = ["FX_STREAKS02", "FX_STREAKS01"];
pub const EXPLOSION_RING: &str = "Fx_ExplosionCircle01";
pub const EXPLOSION_SCORCH_HALF: f32 = 50.0;
pub const EXPLOSION_RING_WIDTH: f32 = 20.0;
pub const EXPLOSION_RING_SEGMENTS: u16 = 15;
pub const MINE_QUAKE: u32 = 21;
const EXPLOSION_COUNT: usize = 100;
/// How long it makes flames and strikes, how long its scorch lies whole, and how fast it fades
/// and its ring grows (`0x779A50`, the floats at `0x890820`, `0x89076C` and `0x8907D8`).
const EXPLOSION_BURNS: f32 = 0.8;
const EXPLOSION_SCORCHED: f32 = 10.0;
const EXPLOSION_FADES: f32 = 0.2;
const EXPLOSION_RING_GROWS: f32 = 50.0;
const EXPLOSION_RING_FROM: f32 = 10.0;
const EXPLOSION_RING_TO: f32 = 50.0;

/// A blast, `cParticleSystem_explosion` (794, `FX_EXPLOSION`, its constructor `0x779960`, its
/// start `0x779F60`, its run `0x779A50` and its draw `0x779B60`), of the scale 1 that both its
/// makers give it (the variant 100): a Dwarf's mine's (`+0x3C` 0) and the Dark Elf's bomb trap's
/// (1). For 0.8 s a flame every 0.02 s at the detail 2 within 20 of a point 10 over its place, of
/// a size of 10 ± 5 growing by 20 a second, living 0.85 s (−300), turned at random, its 4 × 4
/// frames played once over its life, white at the alpha of its life, added (the flags 7): of
/// `PARTICLE_FIRE01` the mine's, of `FIRE04` the trap's; a scorch of `FX_STREAKS02` or `01` under
/// it on the ground, of a half side of 50 at a turn at random, whole for 10 s and fading over 5,
/// laid over by its alpha; and the trap's alone, a ring of `Fx_ExplosionCircle01` from 10 out to
/// 50 at 50 a second, 20 wide, added whole. It strikes while it burns (its flags `0x400`) and it
/// ends with its scorch.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Explosion {
    pub system: System,
    trap: bool,
    clock: f32,
    /// Its scorch's texture of [`EXPLOSION_SCORCHES`], its turn, and its alpha.
    pub scorch: usize,
    pub scorch_turn: f32,
    pub fade: f32,
    ring: f32,
}

impl Explosion {
    /// Whether it is a trap's, the explosive charge's (#3775).
    pub fn trap(&self) -> bool {
        self.trap
    }

    /// A mine's blast, or the bomb trap's where `trap`: its scorch's coin rolled as it is made,
    /// then its turn as it starts.
    pub fn new(trap: bool, dice: &mut impl Dice) -> Self {
        let scorch = usize::try_from(dice.below(2)).unwrap_or(0);
        let scorch_turn = share(dice) * std::f32::consts::TAU;
        Self {
            system: System::new(EXPLOSION_COUNT),
            trap,
            clock: 0.0,
            scorch,
            scorch_turn,
            fade: 1.0,
            ring: EXPLOSION_RING_FROM,
        }
    }

    fn layer() -> Layer {
        Layer {
            life: -300.0,
            size: 20.0,
            ..Layer::default()
        }
    }

    fn block() -> Block {
        Block {
            size: spread(10.0, 5.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            offset: spread([0.0, 0.0, 10.0], [20.0; 3]),
            interval: 0.02,
            ..Block::default()
        }
    }

    /// Its flames' texture of [`EXPLOSION_FLAMES`].
    pub fn flames(&self) -> usize {
        usize::from(self.trap)
    }

    /// Whether it strikes still: while it burns.
    pub fn strikes(&self) -> bool {
        self.clock <= EXPLOSION_BURNS
    }

    /// Its ring's inner radius while it shows, the trap's alone.
    pub fn ring(&self) -> Option<f32> {
        (self.trap && self.ring < EXPLOSION_RING_TO).then_some(self.ring)
    }

    /// A run of `dt` seconds (`0x779A50`): its flames age, and while it burns new ones rise; past
    /// 10 s its scorch fades; its ring grows.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if self.strikes() {
            self.system
                .emit(&[Self::block()], &layers, EXPLOSION_COUNT, dice);
        } else if self.clock > EXPLOSION_SCORCHED {
            self.fade = (self.fade - EXPLOSION_FADES * dt).max(0.0);
        }
        self.clock += dt;
        self.ring += EXPLOSION_RING_GROWS * dt;
    }

    /// Whether it ended: its scorch gone.
    pub fn done(&self) -> bool {
        self.fade <= 0.0
    }
}

/// A Dwarf's mine's model and its textures, its own and its flash's, its smoke's, its model's
/// scale, and its particles at most (`0x7BAC30`, `0x7BAF30`).
pub const MINE_MODEL: &str = "DWARF_MINE.GRN";
pub const MINE_TEXTURE: &str = "DWARF_MINE";
pub const MINE_FLASH_TEXTURE: &str = "DWARF_MINE2";
pub const MINE_SMOKE_TEXTURE: &str = "PARTICLE_SMOKE04";
pub const MINE_SCALE: f32 = 0.4;
const MINE_COUNT: usize = 100;
const MINE_PUFFS: usize = 20;
/// Its flash's clock's turn (`0x7BAD70`, the float at `0x8909A8`): from 1.5 it goes back to −0.2,
/// and below 0 the flash shows.
const MINE_BLINK_TOP: f32 = 1.5;
const MINE_BLINK_FROM: f32 = -0.2;

/// A Dwarf's mine lying on the ground (1153, `FX_DWARF_MINE`, `cParticleSystem_dwarf_mine`, its
/// constructor `0x7BAC30`, its start `0x7BB0B0`, its run `0x7BAD70` and its draw `0x7BAF30`): its
/// model [`MINE_MODEL`] at 0.4 of its size, turned about the vertical at random, in its own
/// texture, lit as the world's models are; its button's flash, the model again in
/// [`MINE_FLASH_TEXTURE`] added whole, for 0.2 s in every 1.7 s from 1.5 s after it is laid;
/// and as it is laid a burst of 20 dark puffs of [`MINE_SMOKE_TEXTURE`] rising ever faster,
/// growing by 8 a second, living 1.275 s (−200), of the ramp [`DwarfMine::ramp`], laid over by
/// their alpha, turned, darkened by the night (the flags `0x4C`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DwarfMine {
    pub system: System,
    /// Its turn about the vertical.
    pub turn: f32,
    blink: f32,
    smoked: bool,
}

impl DwarfMine {
    /// A mine as it is laid, its turn rolled.
    pub fn new(dice: &mut impl Dice) -> Self {
        Self {
            system: System::new(MINE_COUNT),
            turn: share(dice) * std::f32::consts::TAU,
            blink: 0.0,
            smoked: false,
        }
    }

    fn layer() -> Layer {
        Layer {
            life: -200.0,
            size: 8.0,
            ..Layer::default()
        }
    }

    fn block() -> Block {
        Block {
            buoyancy: spread(-35.0, 5.0),
            size: spread(6.0, 2.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0, 0.0, 15.0], [20.0, 20.0, 0.0]),
            offset: spread([0.0; 3], [5.0; 3]),
            frames: FRAME_OF_LAYER,
            ..Block::default()
        }
    }

    /// Its puffs' ramp (`+0x20B8`): a grey (50, 50, 50) of 256 at the alpha 0.996, to the alpha
    /// 0.39 over 60 entries, then to (74, 56, 71) at the alpha 0 over 196.
    pub fn ramp() -> Ramp {
        let grey = |alpha: f32| [50.0 / 256.0, 50.0 / 256.0, 50.0 / 256.0, alpha];
        Ramp::new(
            grey(255.0 / 256.0),
            &[
                (grey(100.0 / 256.0), 60),
                ([74.0 / 256.0, 56.0 / 256.0, 71.0 / 256.0, 0.0], 196),
            ],
        )
    }

    /// A run of `dt` seconds (`0x7BAD70`): its flash's clock turns, its puffs age, and at its
    /// first run they burst.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        self.blink += dt;
        if self.blink > MINE_BLINK_TOP {
            self.blink = MINE_BLINK_FROM;
        }
        self.system.update(dt, &[Self::layer()]);
        if !self.smoked {
            self.smoked = true;
            self.system
                .burst(&Self::block(), MINE_PUFFS, MINE_COUNT, dice);
        }
    }

    /// Whether its button flashes.
    pub fn flashes(&self) -> bool {
        self.blink < 0.0
    }
}

/// The mines' sign's texture, its particles at most, the circle its tongues stand on, and how
/// many it makes a second while every mine is left (`0x7BA580`, `0x7BA610`, the float at
/// `0x890D48`).
pub const MINE_SIGN_TEXTURE: &str = "PARTICLE_FLOOP01";
const MINE_SIGN_COUNT: usize = 500;
pub const MINE_SIGN_RADIUS: f32 = 25.0;
const MINE_SIGN_RATE: f32 = 200.0;
/// Its accumulator's top, at which it starts again (the float at `0x890998`).
const MINE_SIGN_TOP: f32 = 100.0;

/// The Dwarf's sign of his mines (1154, `FX_DWARF_MINE_SIGN`, `cParticleSystem_dwarf_mine_sign`,
/// its constructor `0x7BA580`, its start `0x7BA8D0`, its run `0x7BA610` and its draw `0x7BA830`),
/// riding with him (its flags `0x2202`): tongues of [`MINE_SIGN_TEXTURE`] lying flat on the ground
/// about his feet, each standing on the circle of 25 and pointing out from it at a turn of ±0.1,
/// along an arc from his right that is the share of his mines left, as many a second as 200
/// times that share; of a size of 4 ± 2 growing by 8 a second, living 1.275 s (−200), of the ramp
/// [`MineSign::ramp`], added by their alpha (the flags `0x8D`). It goes with his last mine.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MineSign {
    pub system: System,
    due: f32,
}

impl Default for MineSign {
    fn default() -> Self {
        Self::new()
    }
}

impl MineSign {
    /// A sign as it starts.
    pub fn new() -> Self {
        Self {
            system: System::new(MINE_SIGN_COUNT),
            due: 0.0,
        }
    }

    fn layer() -> Layer {
        Layer {
            life: -200.0,
            size: 8.0,
            ..Layer::default()
        }
    }

    /// Its ramp (`+0x20B4`): from (17, 7, 228) of 256 at the alpha 1, to (51, 126, 203) at 0.79
    /// over 96 entries, to (60, 141, 141) at 0.55 over 49, to (64, 64, 64) at 0.25 over 111.
    pub fn ramp() -> Ramp {
        let c = |r: f32, g: f32, b: f32, a: f32| [r / 256.0, g / 256.0, b / 256.0, a];
        Ramp::new(
            c(17.0, 7.0, 228.0, 1.0),
            &[
                (c(51.0, 126.0, 203.0, 0.79), 96),
                (c(60.0, 141.0, 141.0, 0.55), 49),
                (c(64.0, 64.0, 64.0, 0.25), 111),
            ],
        )
    }

    /// A run of `dt` seconds (`0x7BA610`) with the share `share_left` of the mines left: its
    /// tongues age, and new ones stand along its arc, each at a point at random on it, its turn
    /// pointing out.
    pub fn update(&mut self, dt: f32, share_left: f32, dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        self.due += share_left * dt * MINE_SIGN_RATE;
        if self.due > MINE_SIGN_TOP {
            self.due = 0.0;
        }
        while self.due >= 1.0 {
            let a = std::f32::consts::TAU * share_left * share(dice);
            let (sin, cos) = a.sin_cos();
            let block = Block {
                size: spread(4.0, 2.0),
                angle: spread(std::f32::consts::FRAC_PI_2 - a, 0.1),
                offset: spread(
                    [MINE_SIGN_RADIUS * cos, MINE_SIGN_RADIUS * sin, 0.0],
                    [0.0; 3],
                ),
                ..Block::default()
            };
            self.system.burst(&block, 1, MINE_SIGN_COUNT, dice);
            self.due -= 1.0;
        }
    }
}

/// The horse's floops' tongues at most at once (`FX_GLAD_SM_HIT`'s 600), their circle's radius
/// and how many a second they come (`0x78EA70`).
const FLOOPS_COUNT: usize = 600;
pub const FLOOPS_RADIUS: f32 = 45.0;
const FLOOPS_RATE: f32 = 400.0;

/// A trampling horse's floops (842, `FX_GLAD_SM_HIT`, its variant 1077; the start `0x78F180`,
/// the run `0x78EA70` and the draw `0x78ED70`), standing at the horse at each frame (its flags
/// `0x202`): tongues of [`MINE_SIGN_TEXTURE`] lying flat on the ground about the horse's feet,
/// each standing on the circle of [`FLOOPS_RADIUS`] at a point at random and pointing out from it
/// at a turn of ±0.1, 400 a second while the trample runs, as the mines' sign makes its own
/// ([`MineSign`]); of a size of 6 ± 3 growing by 8 a second, living 1.7 s (−150), of the ramp
/// [`HorseFloops::ramp`], added by their alpha (the flags `0x8D`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HorseFloops {
    pub system: System,
    due: f32,
}

impl Default for HorseFloops {
    fn default() -> Self {
        Self::new()
    }
}

impl HorseFloops {
    /// The floops as they start.
    pub fn new() -> Self {
        Self {
            system: System::new(FLOOPS_COUNT),
            due: 0.0,
        }
    }

    fn layer() -> Layer {
        Layer {
            life: -150.0,
            size: 8.0,
            ..Layer::default()
        }
    }

    /// Its ramp (`+0x20B4`): from (228, 7, 7) of 256 at the alpha 1, to (203, 126, 1) at 0.79
    /// over 96 entries, to (141, 141, 0) at 0.55 over 49, to (64, 64, 64) at 0.25 over 111.
    pub fn ramp() -> Ramp {
        let c = |r: f32, g: f32, b: f32, a: f32| [r / 256.0, g / 256.0, b / 256.0, a];
        Ramp::new(
            c(228.0, 7.0, 7.0, 1.0),
            &[
                (c(203.0, 126.0, 1.0, 0.79), 96),
                (c(141.0, 141.0, 0.0, 0.55), 49),
                (c(64.0, 64.0, 64.0, 0.25), 111),
            ],
        )
    }

    /// A run of `dt` seconds (`0x78EA70`): its tongues age, and while `on`, the trample running,
    /// new ones stand on its circle, each at a point at random, its turn pointing out; the
    /// count due starts again past 100.
    pub fn update(&mut self, dt: f32, on: bool, dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if !on {
            return;
        }
        self.due += dt * FLOOPS_RATE;
        if self.due > MINE_SIGN_TOP {
            self.due = 0.0;
        }
        while self.due >= 1.0 {
            let a = std::f32::consts::TAU * share(dice);
            let (sin, cos) = a.sin_cos();
            let block = Block {
                size: spread(6.0, 3.0),
                angle: spread(std::f32::consts::FRAC_PI_2 - a, 0.1),
                offset: spread([FLOOPS_RADIUS * cos, FLOOPS_RADIUS * sin, 0.0], [0.0; 3]),
                ..Block::default()
            };
            self.system.burst(&block, 1, FLOOPS_COUNT, dice);
            self.due -= 1.0;
        }
    }
}

/// The flying skull's model and its scale, its trail's texture and its particles at most
/// (`0x7A5DE0`, `0x7A6040`).
pub const SKULL_MODEL: &str = "SKULL.GRN";
pub const SKULL_SCALE: f32 = 2.0;
pub const SKULL_TRAIL_TEXTURE: &str = "PARTICLE_GLOW03";
const SKULL_COUNT: usize = 200;

/// The death's kiss's flying skull (905, `FX_FLYINGSKULL`, `cParticleSystem_flyingskull`, its
/// constructor `0x7A5DE0`, its start `0x7A6370`, its run `0x7A5F40` and its draw `0x7A6040`),
/// which flies as the homing souls (its flags `0x10000`, its speed 150): its model [`SKULL_MODEL`]
/// at twice its size, turned about the vertical to its heading (`atan2(−y, x) + π/2`), at a point
/// that wobbles about its place as a soul's ([`soul_wobble`]); and from that point a trail of
/// glows of [`SKULL_TRAIL_TEXTURE`], one every 0.05 s at the detail 2, of a size of 18 ± 2 falling
/// by 15 a second, living 0.85 s (−300), of the ramp [`FlyingSkull::ramp`], added whole (the
/// flags `0x19`). Its seconds over, or its object ended, it shows no more and makes no more, and
/// ends with its last glow.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FlyingSkull {
    pub system: System,
    seconds: f32,
    out: bool,
}

impl FlyingSkull {
    /// A skull for `seconds` (its FX event's `+0x4C`).
    pub fn new(seconds: f32) -> Self {
        Self {
            system: System::new(SKULL_COUNT),
            seconds,
            out: false,
        }
    }

    fn layer() -> Layer {
        Layer {
            life: -300.0,
            size: -15.0,
            ..Layer::default()
        }
    }

    fn block(t: f32) -> Block {
        Block {
            size: spread(18.0, 2.0),
            offset: spread(soul_wobble(t), [0.0; 3]),
            interval: 0.05,
            ..Block::default()
        }
    }

    /// Its trail's ramp (`+0x20B0`): from nothing to an orange (0.996, 0.852, 0.051) over 10
    /// entries, to a rust (0.879, 0.383, 0.160) over 126, to nothing over 120.
    pub fn ramp() -> Ramp {
        Ramp::new(
            [0.0; 4],
            &[
                ([0.996, 0.852, 0.051, 0.996], 10),
                ([0.879, 0.383, 0.160, 0.781], 126),
                ([0.0; 4], 120),
            ],
        )
    }

    /// A run of `dt` seconds, its place gone from `from` to `to` in the models' frame
    /// (`0x7A5F40`): its glows age, and while it flies it leaves new ones along its way.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if self.out {
            return;
        }
        let block = Self::block(self.system.clock);
        self.system
            .emit_along(&[block], &layers, SKULL_COUNT, (from, to), dt, dice);
        if self.system.clock > self.seconds {
            self.out = true;
        }
    }

    /// Its object's end (`+0x74` bit 1): it shows and makes no more.
    pub fn end(&mut self) {
        self.out = true;
    }

    /// Whether it shows its model and its wobbling point there: while it flies.
    pub fn flies(&self) -> Option<[f32; 3]> {
        (!self.out).then(|| soul_wobble(self.system.clock))
    }

    /// Whether it ended: out and no glow alive.
    pub fn done(&self) -> bool {
        self.out && self.system.particles.is_empty()
    }
}

/// The skull's turn about the vertical in the models' frame by its heading `(x, y)` there
/// (`0x7A6040`): `atan2(−y, x) + π/2`.
pub fn skull_turn([x, y]: [f32; 2]) -> f32 {
    (-y).atan2(x) + std::f32::consts::FRAC_PI_2
}

/// The eye lasers' impact's texture, its sparks, its light in the world and its Direct3D
/// light's colour, the priority 2 (909, `0x7A6510`; docs/re/effects.md, "The systems' Direct3D
/// lights").
pub const LASER_IMPACT_TEXTURE: &str = "PARTICLE_SPARK06";
const LASER_IMPACT_COUNT: usize = 50;
pub const LASER_IMPACT_LIGHT: f32 = 200.0;
pub const LASER_IMPACT_D3D: [f32; 3] = [1.0, 0.8, 0.2];

/// The eye lasers' impact where a beam reaches its target (909, `FX_LASERBEAM_IMPACT`,
/// `cParticleSystem_laserbeam_impact`, its start `0x7A68A0`, its run `0x7A65F0`, its draw
/// `0x7A6660`; docs/re/effects.md, "The eye lasers' impact (909)", #3152): fifty sparks at once
/// within 5 of its place, of the size 4 shrinking by 7 a second (gone within 0.57 s), flying
/// (0, 0, 50) ± (80, 80, 40) and falling at the buoyancy 100 ± 40, from a pale yellow
/// (199, 199, 39) to an orange (159, 99, 19) over 200 entries and to black, added whole and not
/// turned, untinted, lighting the world by 200.
pub fn laser_impact(dice: &mut impl Dice) -> Burst {
    let block = Block {
        buoyancy: spread(100.0, 40.0),
        size: spread(4.0, 0.0),
        velocity: spread([0.0, 0.0, 50.0], [80.0, 80.0, 40.0]),
        offset: spread([0.0; 3], [5.0; 3]),
        ..Block::default()
    };
    let byte = |c: f32| c / 255.0;
    // Not turned (the draw's flags `0x19`): the block's angle, π ± π, is drawn by nothing.
    let particles = (0..LASER_IMPACT_COUNT)
        .map(|_| born(&block, 0, dice))
        .collect();
    Burst {
        texture: LASER_IMPACT_TEXTURE,
        grid: 1,
        blend: Blend::Whole,
        layer: Layer {
            life: -350.0,
            size: -7.0,
            ..Layer::default()
        },
        ramp: Ramp::new(
            [byte(199.0), byte(199.0), byte(39.0), 1.0],
            &[
                ([byte(159.0), byte(99.0), byte(19.0), 1.0], 200),
                ([0.0, 0.0, 0.0, 1.0], 56),
            ],
        ),
        particles,
        ground: None,
        light: LASER_IMPACT_LIGHT,
        tinted: false,
        stream: None,
    }
}

/// The laser beams' variants that their callers lay (`0x604030`'s flags byte): the Vampiress's
/// bite's, the hellfire's and the eye lasers', the drains'.
pub const BITE_BEAM: u8 = 0;
pub const LASER_BEAM: u8 = 1;
pub const DRAIN_BEAM: u8 = 2;
/// The zhadum's (1165, `0x5B2263`; docs/re/effects.md, "The zhadum").
pub const ZHADUM_BEAM: u8 = 5;

/// Each laser segment's light (`0x7A5327`, its start's alone): the world lit by 80 at its start,
/// whole until it ends.
pub const LASER_LIGHT: f32 = 80.0;

/// A laser segment's quad: its four corners in its own frame and their texture's points.
pub type LaserQuad = ([[f32; 3]; 4], [[f32; 2]; 4]);

/// A segment of a laser beam (901, `FX_LASERBEAM`, `cParticleSystem_laserbeam`, its constructor
/// `0x7A3790`, start `0x7A50B0`, run `0x7A3DF0` and draw `0x7A4D50`; #1092, #2119): the `k`-th of
/// the `n` that `createLaserbeam` (`0x604030`) lays along a line, a cell of ground long each,
/// staying where it was laid. It is two crossed quads along its axis, one across and one upright,
/// added whole in its variant's texture and colour times its fade, which holds for its variant's
/// seconds and then falls by its rate a second, when it ends: the bite's (0) and the drains' (2 and
/// the others) 20 wide in `FX_VAMPBLOODLINE`, a quarter of the texture stepping every 0.1 s,
/// swaying across and up and down by up to 7 at the chain's middle, half grey or tinted; the
/// lasers' (1) and the variant 4's 30 wide in `LASERBEAMPART`, straight, orange and pale pink;
/// the zhadum's (5) 70 wide, straight, in two sets of quads, `LASERBEAMPART3` and
/// `LASERBEAMPART4`, flowing from its start to its end at 0.44 and 0.78 of the texture a second,
/// white.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LaserSegment {
    variant: u8,
    k: u16,
    n: u16,
    clock: f32,
    fade: f32,
}

impl LaserSegment {
    /// Its variant, of which its look's textures and flow are (#3774).
    pub fn variant(&self) -> u8 {
        self.variant
    }

    /// The `k`-th segment of `n` of the variant `variant` as it starts (`0x7A50B0`).
    pub fn new(variant: u8, (k, n): (u16, u16)) -> Self {
        Self {
            variant,
            k,
            n: n.max(1),
            clock: 0.0,
            fade: 1.0,
        }
    }

    /// Its variant's hold in seconds and the fall of its fade a second (`+0x20F4`, `+0x20F8`).
    fn hold_rate(&self) -> (f32, f32) {
        match self.variant {
            0 => (4.4, 20.0),
            1 | 4 => (0.0, 2.0),
            3 => (2.0, 1.0),
            5 => (1.0, 1.5),
            _ => (0.0, 1.0),
        }
    }

    /// Whether it is straight, the texture whole (the variants 1, 4 and 5), rather than swaying
    /// and 20 wide on a quarter of it.
    fn straight(&self) -> bool {
        matches!(self.variant, 1 | 4 | 5)
    }

    /// Whether its texture flows along it (the variant 5), so that it repeats along its `u`.
    pub fn flows(variant: u8) -> bool {
        variant == ZHADUM_BEAM
    }

    /// Its texture by its variant (`+0x2404`, `+0x2408`; the variant 5's first set's
    /// `+0x240C`).
    pub fn texture(variant: u8) -> &'static str {
        match variant {
            1 | 4 => "LASERBEAMPART",
            ZHADUM_BEAM => "LASERBEAMPART3",
            _ => "FX_VAMPBLOODLINE",
        }
    }

    /// The texture of its second set of quads, the variant 5's alone (`+0x2410`).
    pub fn second_texture(variant: u8) -> Option<&'static str> {
        (variant == ZHADUM_BEAM).then_some("LASERBEAMPART4")
    }

    /// The sound each segment of the variant plays as it starts: the bite's `VAMP_BLUTBISS`, the
    /// lasers' `SPELL_LASER` (`0x7A50B0`).
    pub fn sound(variant: u8) -> Option<u32> {
        match variant {
            0 => Some(2076),
            1 => Some(2074),
            _ => None,
        }
    }

    /// A run of `dt` seconds (`0x7A3DF0`): past its hold its fade falls by its rate.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        let (hold, rate) = self.hold_rate();
        if self.clock > hold {
            self.fade -= rate * dt;
        }
    }

    /// Whether it ended: its fade below 0.
    pub fn done(&self) -> bool {
        self.fade < 0.0
    }

    /// Its colour now, as the frame's values (`⌊255 f⌋`, halved but for the lasers and the
    /// zhadum's).
    pub fn colour(&self) -> [f32; 4] {
        let c = (255.0 * self.fade.max(0.0)).floor();
        let [r, g, b] = match self.variant {
            1 => [255.0, 146.0, 39.0].map(|v| (v * self.fade.max(0.0)).floor()),
            4 => [255.0, 235.0, 235.0].map(|v| (v * self.fade.max(0.0)).floor()),
            10 => [
                (c / 2.0).floor(),
                (c * 50.0 / 255.0).floor(),
                (c * 50.0 / 255.0).floor(),
            ],
            11 => [
                (c * 50.0 / 255.0).floor(),
                (c * 50.0 / 255.0).floor(),
                (c / 2.0).floor(),
            ],
            12 => [
                (c / 2.0).floor(),
                (c / 2.0).floor(),
                (c * 50.0 / 255.0).floor(),
            ],
            ZHADUM_BEAM => [c; 3],
            _ => [(c / 2.0).floor(); 3],
        };
        [r / 255.0, g / 255.0, b / 255.0, 1.0]
    }

    /// The sway of the joint `j` of the chain at its clock, across and up (`0x7A3DF0`): 0 at both
    /// ends of the chain, up to 7 at its middle.
    fn sway(&self, j: u16) -> (f32, f32) {
        let (j, t) = (f32::from(j), self.clock);
        let s = (j * std::f32::consts::PI / f32::from(self.n)).sin();
        let a = 4.0 * (1.456_34 * j + 3.0 * t + 1.783_56).cos()
            + 3.0 * (2.852_61 * j + 5.895_635 * t).cos();
        let b = 4.0 * (0.964_52 * j + 3.0 * t + 0.743_72).cos()
            + 3.0 * (2.578_38 * j + 5.836_23 * t).cos();
        (a * s, b * s)
    }

    /// Its two quads in its own frame, `x` along it from 0 to `length`, `y` across and `z` up,
    /// each its corners from its start's minus side to its end's and back on the plus side, and
    /// their texture's points: the across one and the upright one.
    pub fn quads(&self, length: f32) -> [LaserQuad; 2] {
        self.set(length, FLOWS[0])
    }

    /// The variant 5's second set of quads, as [`Self::quads`] but flowing at 0.78 a second.
    pub fn second_quads(&self, length: f32) -> Option<[LaserQuad; 2]> {
        (self.variant == ZHADUM_BEAM).then(|| self.set(length, FLOWS[1]))
    }

    /// A set of its two quads, its texture's `u` falling by `flow` a second where its variant
    /// flows.
    fn set(&self, length: f32, flow: f32) -> [LaserQuad; 2] {
        let (half, ends) = match self.variant {
            ZHADUM_BEAM => (35.0, [(0.0, 0.0); 2]),
            1 | 4 => (15.0, [(0.0, 0.0); 2]),
            _ => (10.0, [self.sway(self.k), self.sway(self.k + 1)]),
        };
        // The band of the texture: whole, or the quarter that steps every 0.1 s.
        let (low, high) = if self.straight() {
            (0.0, 1.0)
        } else {
            let quarter = (10.0 * self.clock).floor().rem_euclid(4.0) * 0.25;
            (quarter, quarter + 0.25)
        };
        // Its `u` from its start to its end, falling, so that the texture flows on along it
        // (`0x7A46CA`).
        let shift = if Self::flows(self.variant) {
            flow * self.clock
        } else {
            0.0
        };
        let [u0, u1] = [-shift, 1.0 - shift];
        let uvs = [[u0, high], [u1, high], [u1, low], [u0, low]];
        let [(a0, b0), (a1, b1)] = ends;
        let across = [
            [0.0, a0 - half, b0],
            [length, a1 - half, b1],
            [length, a1 + half, b1],
            [0.0, a0 + half, b0],
        ];
        let upright = [
            [0.0, a0, b0 - half],
            [length, a1, b1 - half],
            [length, a1, b1 + half],
            [0.0, a0, b0 + half],
        ];
        [(across, uvs), (upright, uvs)]
    }
}

/// The flows of the variant 5's two sets of quads along their texture, a second (`0x8987EC`,
/// `0x8987E8`).
const FLOWS: [f32; 2] = [0.44, 0.78];

/// The axes of a laser segment's frame along `direction` in the models' frame (`0x7A50B0`):
/// turned about `(0, −n.z, n.y)` by `acos(n.x)`, so that its `x` lies along the unit direction
/// `n`; its `x`, `y` and `z` there.
pub fn laser_axes(direction: [f32; 3]) -> [[f32; 3]; 3] {
    let length = direction.iter().map(|v| v * v).sum::<f32>().sqrt();
    let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    if length < 1e-7 {
        return identity;
    }
    let n = direction.map(|v| v / length);
    let axis = [0.0, -n[2], n[1]];
    let size = axis.iter().map(|v| v * v).sum::<f32>().sqrt();
    if size < 1e-7 {
        return identity;
    }
    let a = axis.map(|v| v / size);
    let angle = n[0].clamp(-1.0, 1.0).acos();
    let (sin, cos) = angle.sin_cos();
    // Rodrigues's turn of `v` about `a` by the angle.
    let turn = |v: [f32; 3]| {
        let cross = [
            a[1] * v[2] - a[2] * v[1],
            a[2] * v[0] - a[0] * v[2],
            a[0] * v[1] - a[1] * v[0],
        ];
        let dot = a[0] * v[0] + a[1] * v[1] + a[2] * v[2];
        std::array::from_fn(|i| v[i] * cos + cross[i] * sin + a[i] * dot * (1.0 - cos))
    };
    identity.map(turn)
}

/// The points of a vine, the thorns' plant's or a tentacle's tendril's (`0x798820`, `0x7B0DF0`).
pub const VINE_POINTS: u16 = 128;
/// The thorns' plant's textures: its vine's and spurs' dots and its glow on the ground.
pub const PLANT_TEXTURE: &str = "PARTICLE_GLOW01";
pub const PLANT_GLOW_TEXTURE: &str = "PARTICLE_GLOW03";
/// The colours of a hero's plant and of a creature's (`0x799640`: `0xFF40FF40`, `0xFF4040FF`).
pub const PLANT_GREEN: [f32; 4] = [64.0 / 255.0, 1.0, 64.0 / 255.0, 1.0];
pub const PLANT_BLUE: [f32; 4] = [64.0 / 255.0, 64.0 / 255.0, 1.0, 1.0];

/// The forms of a vine's curve along each axis by its rolls `U1` to `U4`: `sin(0.1 k f)·a`, its
/// size `a` and its frequency `f` each `p·U + q`, its size along x by `U1`, its frequency by `U2`,
/// along y by `U3` and `U4`; the curve turned by `2π·U0` about the vertical.
struct Curve {
    x_size: [f32; 2],
    x_freq: [f32; 2],
    y_size: [f32; 2],
    y_freq: [f32; 2],
}

/// A vine's stem (`+0x20C4`), its two sways (`+0x26C4`, `+0x2CC4`).
const STEM: Curve = Curve {
    x_size: [2.0, 4.5],
    x_freq: [1.0, 0.5],
    y_size: [2.0, 6.5],
    y_freq: [1.0, 0.7],
};
const SWAY_A: Curve = Curve {
    x_size: [3.0, 3.5],
    x_freq: [0.8, 0.2],
    y_size: [3.0, 6.0],
    y_freq: [0.4, 0.1],
};
const SWAY_B: Curve = Curve {
    x_size: [3.0, 2.5],
    x_freq: [1.0, 0.5],
    y_size: [2.0, 7.0],
    y_freq: [1.0, 1.0],
};
/// The plant cage's vine's stem and sways (`0x799720`), narrower than the thorns'.
const CAGE_STEM: Curve = Curve {
    x_size: [1.0, 2.5],
    x_freq: [1.0, 0.5],
    y_size: [1.0, 3.5],
    y_freq: [1.0, 0.7],
};
const CAGE_SWAY_A: Curve = Curve {
    x_size: [2.0, 1.5],
    x_freq: [0.8, 0.2],
    y_size: [1.0, 3.0],
    y_freq: [0.4, 0.1],
};
const CAGE_SWAY_B: Curve = Curve {
    x_size: [1.0, 1.5],
    x_freq: [1.0, 0.5],
    y_size: [1.0, 3.0],
    y_freq: [1.0, 1.0],
};

/// A [`Curve`] of its rolls: its sizes and frequencies along each axis and its turn's sine and
/// cosine.
struct Rolled {
    x: [f32; 2],
    y: [f32; 2],
    turn: (f32, f32),
}

impl Curve {
    /// The curve of five rolls of `dice`, `U0` to `U4` in turn.
    fn roll(&self, dice: &mut impl Dice) -> Rolled {
        let [u0, u1, u2, u3, u4]: [f32; 5] = std::array::from_fn(|_| share(dice));
        let of = |[p, q]: [f32; 2], u: f32| p * u + q;
        Rolled {
            x: [of(self.x_size, u1), of(self.x_freq, u2)],
            y: [of(self.y_size, u3), of(self.y_freq, u4)],
            turn: (std::f32::consts::TAU * u0).sin_cos(),
        }
    }
}

impl Rolled {
    /// Its point `k` across the vertical.
    fn at(&self, k: f32) -> [f32; 2] {
        let ([x_size, x_freq], [y_size, y_freq], (sin, cos)) = (self.x, self.y, self.turn);
        let x = (0.1 * k * x_freq).sin() * x_size;
        let y = (0.1 * k * y_freq).sin() * y_size;
        [x * cos - y * sin, x * sin + y * cos]
    }
}

/// A vine's shape, rolled as it is made (`0x798820`, `0x7B0DF0`): its stem of 128 points in the
/// models' frame from its foot, rising half a unit a point and winding out as it rises, and its
/// two sways, each a loop of 128 offsets across, the first 64 rolled and the rest mirrored, which
/// climb it at 30 and 27 entries a second.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Vine {
    stem: Vec<[f32; 3]>,
    sways: [Vec<[f32; 2]>; 2],
}

impl Vine {
    /// A vine of the rolls of `dice`: its stem's five, then each sway's five.
    pub fn new(dice: &mut impl Dice) -> Self {
        Self::of(
            [&STEM, &SWAY_A, &SWAY_B],
            |k| k / f32::from(VINE_POINTS),
            dice,
        )
    }

    /// A vine of the curves `curves`, its stem's and its two sways', the stem winding out by
    /// `winds` of its point.
    fn of(curves: [&Curve; 3], winds: impl Fn(f32) -> f32, dice: &mut impl Dice) -> Self {
        let [stem, sway_a, sway_b] = curves;
        let stem = stem.roll(dice);
        let stem = (0..VINE_POINTS)
            .map(|k| {
                let k = f32::from(k);
                let [x, y] = stem.at(k);
                let share = winds(k);
                [x * share, y * share, 0.5 * k]
            })
            .collect();
        let sways = [sway_a, sway_b].map(|curve| {
            let sway = curve.roll(dice);
            let half: Vec<[f32; 2]> = (0..VINE_POINTS / 2)
                .map(|k| sway.at(f32::from(k)))
                .collect();
            half.iter().chain(half.iter().rev()).copied().collect()
        });
        Self { stem, sways }
    }

    /// Its stem's point `k`.
    pub fn stem(&self, k: usize) -> [f32; 3] {
        self.stem.get(k).copied().unwrap_or_default()
    }

    /// Its sways' offsets at the point `k` at the clock `t`, added: the first's entry
    /// `k − ⌊30 t⌋` about its loop, the second's `k − ⌊27 t⌋` (`0x798F10`).
    pub fn sway(&self, k: usize, t: f32) -> [f32; 2] {
        let points = f32::from(VINE_POINTS);
        let entry = |sway: &[[f32; 2]], rate: f32| {
            let k = f32::from(u16::try_from(k).unwrap_or(0));
            let at = (k - (rate * t).floor()).rem_euclid(points);
            let at = usize::try_from(crate::fight::truncated(f64::from(at))).unwrap_or(0);
            sway.get(at).copied().unwrap_or_default()
        };
        let ([ax, ay], [bx, by]) = (entry(&self.sways[0], 30.0), entry(&self.sways[1], 27.0));
        [ax + bx, ay + by]
    }
}

/// How a [`KillerPlant`] grows: it rises, stands for its seconds, sinks, and ends.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
enum Growth {
    Rises,
    Stands,
    Sinks,
    Done,
}

/// The thorns' plant (848, `FX_KILLERPLANTS`, `cParticleSystem_killerplants`, its constructor
/// `0x798820`, start `0x799640`, run `0x798E50` and draw `0x798F10`; #1092): a vine of 128
/// dots of [`PLANT_TEXTURE`] facing the camera, from a half side of 3 at its foot to 1 at its
/// tip, 64 high, swaying as its two sways climb it, seven spurs of dots straight out along its
/// bends, and a glow of [`PLANT_GLOW_TEXTURE`] flat on the ground under it, all added by their
/// alpha in its colour, green a hero's and blue a creature's. Its rise goes from −3 to 0 over a
/// second, which every dot's half side takes, so that it grows from its foot up; it stands for
/// its seconds, and sinks as it rose.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct KillerPlant {
    vine: Vine,
    spurs: [usize; 7],
    clock: f32,
    rise: f32,
    stands: f32,
    growth: Growth,
    pub colour: [f32; 4],
}

impl KillerPlant {
    /// A plant that stands `seconds` after its rise, a hero's or a creature's, of the rolls of
    /// `dice`: its seven spurs' points first, the `m`-th `⌊128 m / 7⌋ + rand() % 7` and at least
    /// 1, then its vine's.
    pub fn new(seconds: f32, hero: bool, dice: &mut impl Dice) -> Self {
        let spurs = std::array::from_fn(|m| {
            let m = u32::try_from(m).unwrap_or(0);
            let at = (128 * m / 7 + dice.below(7)).max(1);
            usize::try_from(at).unwrap_or(1)
        });
        Self {
            vine: Vine::new(dice),
            spurs,
            clock: 0.0,
            rise: -3.0,
            stands: seconds,
            growth: Growth::Rises,
            colour: if hero { PLANT_GREEN } else { PLANT_BLUE },
        }
    }

    /// A run of `dt` seconds (`0x798E50`): its rise grows by 3 a second to 0, it stands its
    /// seconds, and its rise falls by 3 a second until it ends below −3.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        match self.growth {
            Growth::Rises => {
                self.rise += 3.0 * dt;
                if self.rise >= 0.0 {
                    self.rise = 0.0;
                    self.growth = Growth::Stands;
                }
            }
            Growth::Stands => {
                self.stands -= dt;
                if self.stands <= 0.0 {
                    self.growth = Growth::Sinks;
                }
            }
            Growth::Sinks => {
                self.rise -= 3.0 * dt;
                if self.rise < -3.0 {
                    self.rise = -3.0;
                    self.growth = Growth::Done;
                }
            }
            Growth::Done => {}
        }
    }

    /// Whether it ended.
    pub fn done(&self) -> bool {
        self.growth == Growth::Done
    }

    /// The half side of its glow on the ground: `5·(rise + 3)`, 15 at its full rise.
    pub fn glow(&self) -> f32 {
        5.0 * (self.rise + 3.0)
    }

    /// Its vine's point `k` at its clock, from its foot in the models' frame: the stem's, and the
    /// sways' times `k / 128` across it.
    fn point(&self, k: usize) -> [f32; 3] {
        let [x, y, z] = self.vine.stem(k);
        let [sx, sy] = self.vine.sway(k, self.clock);
        let share = f32::from(u16::try_from(k).unwrap_or(0)) / f32::from(VINE_POINTS);
        [x + share * sx, y + share * sy, z]
    }

    /// Its dots, each a centre from its foot in the models' frame and a half side (`0x798F10`):
    /// the vine's where its half side, its width `1 + (128 − k)/64` and its rise, is above 0, and
    /// at each of its seven spurs' points so drawn while its rise is above −1, a spur's dots 0.75
    /// apart straight on along the vine from the point before, of the half side `1.5 + rise`
    /// falling by 0.075 a dot while above 0.5, 14 at its full rise.
    pub fn dots(&self) -> Vec<([f32; 3], f32)> {
        let mut dots = Vec::new();
        let mut spurs = self.spurs.iter().copied().peekable();
        for k in 0..usize::from(VINE_POINTS) {
            let width = 1.0 + f32::from(VINE_POINTS - u16::try_from(k).unwrap_or(0)) / 64.0;
            let half = width + self.rise;
            if half <= 0.0 {
                continue;
            }
            let at = self.point(k);
            dots.push((at, half));
            if k == 0 || spurs.peek() != Some(&k) {
                continue;
            }
            spurs.next();
            if self.rise <= -1.0 {
                continue;
            }
            let before = self.point(k - 1);
            let along = [0, 1, 2].map(|i| at[i] - before[i]);
            let length = along.iter().map(|v| v * v).sum::<f32>().sqrt();
            let along = if length < 1e-7 {
                [0.0; 3]
            } else {
                along.map(|v| v / length)
            };
            let mut n = 1.0_f32;
            loop {
                let half = 1.5 + self.rise - 0.075 * (n - 1.0);
                if half <= 0.5 {
                    break;
                }
                dots.push(([0, 1, 2].map(|i| at[i] + 0.75 * n * along[i]), half));
                n += 1.0;
            }
        }
        dots
    }
}

/// A plant cage's vine about a held creature (849, `FX_PLANTCAGE`, `cParticleSystem_plantcage`,
/// its constructor `0x799720`, start `0x79A610`, run `0x799D30` and draw `0x799E10`; #1092): a vine
/// of 128 dots of [`PLANT_TEXTURE`] facing the camera from the creature's neck down to its base
/// point on the ground, thin at the neck and thick at the ground, winding and swaying across as
/// its two sways run down it, seven spurs of dots from its bends, and a glow of
/// [`PLANT_GLOW_TEXTURE`] flat on the ground at its base, all added by their alpha in its colour,
/// green a hero's and blue a creature's. Its rise goes from −2 to 0 over 0.667 s, so that it grows
/// from the ground up; it stands for its hold's seconds, and sinks as it rose. The thorns' plant's
/// code (848) on another vine.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlantCage {
    vine: Vine,
    spurs: [usize; 7],
    clock: f32,
    rise: f32,
    stands: f32,
    growth: Growth,
    pub colour: [f32; 4],
    /// Its base point's offset from the event's point, on the ground (`+0x20B0`).
    pub base: [f32; 3],
}

impl PlantCage {
    /// A cage that stands `seconds` after its rise, a hero's or a creature's, of the rolls of
    /// `dice`: its seven spurs' points, its vine's, then its base point within 50 of the event's
    /// point along each axis, its `y` rolled first.
    pub fn new(seconds: f32, hero: bool, dice: &mut impl Dice) -> Self {
        let spurs = std::array::from_fn(|m| {
            let m = u32::try_from(m).unwrap_or(0);
            let at = (128 * m / 7 + dice.below(7)).max(1);
            usize::try_from(at).unwrap_or(1)
        });
        let points = f32::from(VINE_POINTS);
        let vine = Vine::of(
            [&CAGE_STEM, &CAGE_SWAY_A, &CAGE_SWAY_B],
            |k| (k / points).sin(),
            dice,
        );
        let y = 100.0 * share(dice) - 50.0;
        let x = 100.0 * share(dice) - 50.0;
        Self {
            vine,
            spurs,
            clock: 0.0,
            rise: -2.0,
            stands: seconds,
            growth: Growth::Rises,
            colour: if hero { PLANT_GREEN } else { PLANT_BLUE },
            base: [x, y, 0.0],
        }
    }

    /// A run of `dt` seconds (`0x799D30`): its rise grows by 3 a second to 0, it stands its
    /// seconds, and its rise falls by 3 a second until it ends at −2.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        match self.growth {
            Growth::Rises => {
                self.rise += 3.0 * dt;
                if self.rise >= 0.0 {
                    self.rise = 0.0;
                    self.growth = Growth::Stands;
                }
            }
            Growth::Stands => {
                self.stands -= dt;
                if self.stands <= 0.0 {
                    self.growth = Growth::Sinks;
                }
            }
            Growth::Sinks => {
                self.rise -= 3.0 * dt;
                if self.rise <= -2.0 {
                    self.rise = -2.0;
                    self.growth = Growth::Done;
                }
            }
            Growth::Done => {}
        }
    }

    /// Whether it ended.
    pub fn done(&self) -> bool {
        self.growth == Growth::Done
    }

    /// Whether it has grown to its full rise, when its action 7 holds its creature (`0x799D30`,
    /// `0x5B5CC8`).
    pub fn grown(&self) -> bool {
        self.growth != Growth::Rises
    }

    /// The half side of its glow on the ground at its base: `10·(rise + 2)`, 20 at its full rise.
    pub fn glow(&self) -> f32 {
        10.0 * (self.rise + 2.0)
    }

    /// The sways' share at the point `k`, `sin(π k / 127)`, nothing at either end.
    fn swayed(k: usize) -> f32 {
        let k = f32::from(u16::try_from(k).unwrap_or(0));
        (std::f32::consts::PI * k / 127.0).sin()
    }

    /// Its vine's point `k` without its straightening: the stem's and the sways' at `share`.
    fn bent(&self, k: usize, share: f32) -> [f32; 3] {
        let [x, y, z] = self.vine.stem(k);
        let [sx, sy] = self.vine.sway(k, self.clock);
        [x + share * sx, y + share * sy, z]
    }

    /// Its dots, each a centre from the neck in the models' frame and a half side (`0x799E10`),
    /// its base `to_base` from the neck: the vine's point `k` the stem's, the sways' times
    /// `sin(π k/127)` and the share `k/127` of the way from the stem's end to the base, so that it
    /// runs from the neck to the base, where its half side, its width `1 + k/128` and its rise, is
    /// above 0; and at each of its seven spurs' points so drawn while its rise is above −1, a
    /// spur's dots 0.75 apart along the stem's way there, of the half side `1.5 + rise` falling by
    /// 0.1 a dot while above 0.5.
    pub fn dots(&self, to_base: [f32; 3]) -> Vec<([f32; 3], f32)> {
        let points = f32::from(VINE_POINTS);
        let end = self.vine.stem(usize::from(VINE_POINTS) - 1);
        let straighten: [f32; 3] = std::array::from_fn(|i| to_base[i] - end[i]);
        let mut dots = Vec::new();
        let mut spurs = self.spurs.iter().copied().peekable();
        for k in 0..usize::from(VINE_POINTS) {
            let index = f32::from(u16::try_from(k).unwrap_or(0));
            let half = 1.0 + index / points + self.rise;
            if half <= 0.0 {
                continue;
            }
            let share = Self::swayed(k);
            let bent = self.bent(k, share);
            let at: [f32; 3] = std::array::from_fn(|i| bent[i] + index / 127.0 * straighten[i]);
            dots.push((at, half));
            if k == 0 || spurs.peek() != Some(&k) {
                continue;
            }
            spurs.next();
            if self.rise <= -1.0 {
                continue;
            }
            let before = self.bent(k - 1, share);
            let along = [0, 1, 2].map(|i| bent[i] - before[i]);
            let length = along.iter().map(|v| v * v).sum::<f32>().sqrt();
            let along = if length < 1e-7 {
                [0.0; 3]
            } else {
                along.map(|v| 0.75 * v / length)
            };
            let mut n = 1.0_f32;
            loop {
                let half = 1.5 + self.rise - 0.1 * (n - 1.0);
                if half <= 0.5 {
                    break;
                }
                dots.push(([0, 1, 2].map(|i| at[i] + n * along[i]), half));
                n += 1.0;
            }
        }
        dots
    }
}

/// The summoning's runes, the Vampiress's and the others', plain and glowing (777,
/// `cParticleSystem_bigsummon`, its constructor `0x7699A0`), and its glows' texture.
pub const SUMMON_RUNES: [[&str; 2]; 2] = [
    ["FX_TRIBALS3_VAMP", "FX_TRIBALS3_VAMP_G"],
    ["FX_TRIBALS3_ELVE", "FX_TRIBALS3_ELVE_G"],
];
pub const SUMMON_GLOW: &str = "PARTICLE_FLARE04";
/// Its glows' colour (`0xFFFFA0A0`), added whole.
pub const SUMMON_GLOW_COLOUR: [f32; 4] = [1.0, 160.0 / 255.0, 160.0 / 255.0, 1.0];
/// Its orbits, its bolts and their points, the height of its middle over its place.
const SUMMON_ORBITS: usize = 20;
const SUMMON_BOLTS: usize = 10;
const SUMMON_BOLT_POINTS: usize = 6;
const SUMMON_RISE: f32 = 20.0;
/// The original's whole turn of its rolls, 6.28 rather than 2π: the summoning's (and its end), the
/// teleport's.
#[expect(
    clippy::approx_constant,
    reason = "the original's 6.28, a little short of 2π"
)]
const ROLLED_TURN: f32 = 6.28;
/// A triangle of the summoning: its corners and their colours.
pub type SummonTriangle = ([[f32; 3]; 3], [[f32; 4]; 3]);

/// The summoning's colour by its caster's type (`0x427130`, the event's `+0x3C`): the Wood
/// Elf's (5) green, the Vampiress's (6 and 7) red, any other's violet.
pub fn summon_colour(caster: u32) -> [f32; 3] {
    let rgb: [u8; 3] = match caster {
        5 => [0x40, 0xFF, 0x40],
        6 | 7 => [0xFF, 0x48, 0x48],
        _ => [0xE7, 0x49, 0xFF],
    };
    rgb.map(|c| f32::from(c) / 255.0)
}

/// A particle of the summoning, orbiting its middle: its azimuth and elevation and their rates.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Orbit {
    azimuth: f32,
    elevation: f32,
    rates: [f32; 2],
}

/// A quad of the summoning's runes flat on the ground: its texture's index in its pair (0 the
/// plain, laid over by its alpha, 1 the glowing, added whole), its half side, its turn and its
/// colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SummonRune {
    pub texture: usize,
    pub half: f32,
    pub turn: f32,
    pub colour: [f32; 4],
}

/// The summoning's sight (777, `FX_BIGSUMMON`, `cParticleSystem_bigsummon`, its start `0x76A440`,
/// run `0x769C60` and draw `0x769FC0`; #1092) at the summoning's point: twenty particles orbiting
/// its middle 20 over the ground, each a rim of ten translucent triangles of its colour from the
/// middle, out to `80·(1 − cos φ)` and back as its phase φ runs at 2 a second, glows at its
/// middle, white bolts from it as the creature comes, and for a hero's summoning the runes on the
/// ground, turning either way and fading in and out; it ends as its phase passes 2π (3.14 s).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BigSummon {
    pub clock: f32,
    phase: f32,
    orbits: Vec<Orbit>,
    places: Vec<[f32; 3]>,
    bolts: Vec<[f32; 3]>,
    colour: [f32; 3],
    runes: bool,
}

impl BigSummon {
    /// A summoning of `colour`, with runes for a hero's (`+0xA9` 0), of the rolls of `dice` at its
    /// first run: each orbit's azimuth and elevation of a whole turn and their rates of 1 to 3 a
    /// second, either way by an odd roll, then each bolt's step of ±30 along each axis.
    pub fn new<D: Dice>(colour: [f32; 3], runes: bool, dice: &mut D) -> Self {
        let rate = |dice: &mut D| {
            let rate = 2.0 * share(dice) + 1.0;
            if dice.below(2) == 1 { rate } else { -rate }
        };
        let orbits = (0..SUMMON_ORBITS)
            .map(|_| Orbit {
                azimuth: ROLLED_TURN * share(dice),
                elevation: ROLLED_TURN * share(dice),
                rates: [rate(dice), rate(dice)],
            })
            .collect();
        let bolts = (0..SUMMON_BOLTS)
            .map(|_| std::array::from_fn(|_| 60.0 * share(dice) - 30.0))
            .collect();
        Self {
            clock: 0.0,
            phase: 0.0,
            orbits,
            places: vec![[0.0; 3]; SUMMON_ORBITS],
            bolts,
            colour,
            runes,
        }
    }

    /// Its swell, `1 − cos φ`, from 0 to 2 and back.
    pub fn swell(&self) -> f32 {
        1.0 - self.phase.cos()
    }

    /// A run of `dt` seconds, none of a frame longer than a second (`0x769C60`): each orbit out at
    /// `80·(1 − cos φ)` of the phase before, its angles on by their rates within a whole turn,
    /// the clock on and the phase by twice the time.
    pub fn update(&mut self, dt: f32) {
        if dt > 1.0 {
            return;
        }
        let reach = 80.0 * self.swell();
        for (orbit, place) in self.orbits.iter_mut().zip(self.places.iter_mut()) {
            orbit.azimuth = (orbit.azimuth + dt * orbit.rates[0]).rem_euclid(6.29);
            orbit.elevation = (orbit.elevation + dt * orbit.rates[1]).rem_euclid(6.29);
            let (a, b) = (orbit.azimuth, orbit.elevation);
            *place = [
                reach * a.cos() * b.cos(),
                reach * a.sin() * b.cos(),
                reach * b.sin(),
            ];
        }
        self.clock += dt;
        self.phase += 2.0 * dt;
    }

    /// Whether it ended, its phase past 2π.
    pub fn done(&self) -> bool {
        self.phase > ROLLED_TURN
    }

    /// The radius of its world light, `⌊100·(1 − cos φ)⌋`, from 0 to 200 and back.
    pub fn light(&self) -> f32 {
        (100.0 * self.swell()).floor()
    }

    /// Its runes for a hero's summoning (`0x769FC0`): the plain ring black at the alpha
    /// `⌊127·(1 − cos φ)⌋`, of the half sides 55 turned by its clock and 40 against it, then the
    /// glowing ring alike grey at that alpha; none for a creature's.
    pub fn runes(&self) -> Vec<SummonRune> {
        if !self.runes {
            return Vec::new();
        }
        let alpha = (127.0 * self.swell()).floor() / 255.0;
        let rune = |texture: usize, half: f32, turn: f32| SummonRune {
            texture,
            half,
            turn,
            colour: if texture == 0 {
                [0.0, 0.0, 0.0, alpha]
            } else {
                [alpha, alpha, alpha, 1.0]
            },
        };
        vec![
            rune(0, 55.0, self.clock),
            rune(0, 40.0, -self.clock),
            rune(1, 55.0, self.clock),
            rune(1, 40.0, -self.clock),
        ]
    }

    /// Its ten triangles from its middle, 20 over its place, each to two of its orbits, its
    /// colour at the alpha 0xAA at the middle and at none at the rim: their corners from its
    /// place and their colours.
    pub fn triangles(&self) -> Vec<SummonTriangle> {
        let [r, g, b] = self.colour;
        let (middle, rim) = ([r, g, b, 170.0 / 255.0], [r, g, b, 0.0]);
        let up = |[x, y, z]: [f32; 3]| [x, y, z + SUMMON_RISE];
        self.places
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[a, b]| ([up([0.0; 3]), up(a), up(b)], [middle, rim, rim]))
            .collect()
    }

    /// Whether its bolts show: while its phase is within 2.9 and 3.4 (1.45 to 1.7 s on), as its
    /// creature comes.
    pub fn bolts_show(&self) -> bool {
        self.phase > 2.9 && self.phase < 3.4
    }

    /// Its ten white bolts, each of six points from its middle, a step its bolt's and ±10 more
    /// along each axis rolled anew each frame.
    pub fn bolts(&self, dice: &mut impl Dice) -> Vec<[[f32; 3]; SUMMON_BOLT_POINTS]> {
        self.bolts
            .iter()
            .map(|step| {
                let mut at = [0.0, 0.0, SUMMON_RISE];
                std::array::from_fn(|n| {
                    if n > 0 {
                        for (axis, step) in at.iter_mut().zip(step) {
                            *axis += step + 20.0 * share(dice) - 10.0;
                        }
                    }
                    at
                })
            })
            .collect()
    }

    /// Its two glows at its middle, of the half sides `20·(1 − cos φ)` and `15·(1 − cos φ)²`, in
    /// [`SUMMON_GLOW_COLOUR`].
    pub fn glows(&self) -> [f32; 2] {
        let swell = self.swell();
        [20.0 * swell, 15.0 * swell * swell]
    }

    /// Its middle, 20 over its place.
    pub fn middle() -> [f32; 3] {
        [0.0, 0.0, SUMMON_RISE]
    }
}

/// The healing's sight's texture (784, `cParticleSystem_healing`, its constructor `0x773F30`) and
/// its particles, all made at once.
pub const HEALING_TEXTURE: &str = "PARTICLE_SPARK02";
const HEALING_COUNT: usize = 400;
/// The radius of the ring the healing's sparks are born on about its creature's root.
const HEALING_RING: f32 = 20.0;

/// The colours of the healing's sparks' corners, from the bottom left, the top left, the bottom
/// right and the top right (its start `0x774330`): a hero's red with a pink corner, a creature's
/// pale blue.
pub fn healing_corners(hero: bool) -> [[f32; 4]; 4] {
    let colour = |argb: u32| {
        let [a, r, g, b] = argb.to_be_bytes().map(|c| f32::from(c) / 255.0);
        [r, g, b, a]
    };
    if hero {
        [0xFFFF_0000, 0xFFFF_7F7F, 0xFFFF_0000, 0xFFFF_0000].map(colour)
    } else {
        [colour(0xFF80_80FF); 4]
    }
}

/// The healing's sight (784, `FX_HEALING`, `cParticleSystem_healing`, its start `0x774330`, run
/// `0x773FC0` and draw `0x774120`; #1092): at its first run 400 sparks on a ring of 20 about its
/// creature's root, each turned at random and rising ever faster (a buoyancy of −(80U + 10)),
/// of a size 20 shrinking by 8 a second and turning by 3, living 2.45 s (the life's rate −104),
/// drawn turned and added by their alpha in its corners' colours, whatever their life; it ends
/// with them.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HealingSight {
    pub system: System,
}

impl HealingSight {
    /// Its sparks of the rolls of `dice`, each its angle on the ring, its buoyancy and its turn.
    pub fn new(dice: &mut impl Dice) -> Self {
        let mut system = System::new(HEALING_COUNT);
        system.particles = (0..HEALING_COUNT)
            .map(|_| {
                let at = std::f32::consts::TAU * share(dice);
                let buoyancy = -(80.0 * share(dice) + 10.0);
                Particle {
                    place: [HEALING_RING * at.cos(), HEALING_RING * at.sin(), 0.0],
                    velocity: [0.0, 0.0, 2.0],
                    buoyancy,
                    size: 20.0,
                    life: 255.0,
                    angle: std::f32::consts::TAU * share(dice),
                    spin: 0.0,
                    layer: 0,
                    frame: 0,
                    colour: [1.0; 3],
                }
            })
            .collect();
        Self { system }
    }

    /// Its layer: the life −104, the size −8 and the angle +3 a second.
    pub fn layer() -> Layer {
        Layer {
            life: -104.0,
            size: -8.0,
            angle: 3.0,
            ..Layer::default()
        }
    }

    /// A run of `dt` seconds.
    pub fn update(&mut self, dt: f32) {
        self.system.update(dt, &[Self::layer()]);
    }

    /// Whether it ended, its last spark gone.
    pub fn done(&self) -> bool {
        self.system.particles.is_empty()
    }
}

/// The level of the heal that the goblin mages' ball gives each creature of its caster's side it
/// lands among, of the spell 7's record (`0x5A7336`): a quarter of its caster's level, at least 1.
pub fn ball_heal_level(caster: u32) -> u32 {
    (caster / 4).max(1)
}

/// The Dwarf's guns' sights at his cannon's muzzle, the bone `canon_fx01` (46): the flamethrower's
/// (1016, `cParticleSystem_dwarf_flamethrower`, its constructor `0x7B34D0`, start `0x7B3870`, run
/// `0x7B35F0` and draw `0x7B37A0`), the cannon's flash (1017, `cParticleSystem_dwarf_shoot`,
/// `0x7B40D0`, `0x7B4480`, `0x7B41B0`, `0x7B4410`) and the mortar's (1018,
/// `cParticleSystem_dwarf_grenade`, `0x7B4CB0`, `0x7B50F0`, `0x7B4DC0`, `0x7B5080`), the last two
/// alike but for their times.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DwarfFire {
    Flamer,
    Shoot,
    Grenade,
}

impl DwarfFire {
    /// Its texture, a 2 × 2 grid whose frame is a particle's layer.
    pub fn texture(self) -> &'static str {
        match self {
            Self::Flamer => "particle_flamethrower",
            Self::Shoot | Self::Grenade => "particle_shoot",
        }
    }
}

/// The flamethrower's smoke's texture.
pub const DWARF_SMOKE_TEXTURE: &str = "particle_smoke04";
/// Their particles at most: the flamethrower's 999, the others' 500.
const DWARF_FLAMER_COUNT: usize = 999;
const DWARF_SHOOT_COUNT: usize = 500;
/// The flamethrower's flames' speed along the muzzle's axis.
const DWARF_FLAMES_SPEED: f32 = 200.0;

/// A colour of a ramp's key, of the original's fractions of 256.
const fn rgba(r: f32, g: f32, b: f32, a: f32) -> [f32; 4] {
    [r, g, b, a]
}

/// The sight of one of the Dwarf's guns ([`DwarfFire`]): its particles in the models' frame, the
/// flamethrower's smoke, its clock, its emission's end and the smoke's.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DwarfFireSight {
    pub kind: DwarfFire,
    pub system: System,
    pub smoke: System,
    clock: f32,
    smoking: bool,
    until: f32,
    smoke_until: f32,
}

impl DwarfFireSight {
    /// The sight of `kind` at the clips' rate `rate`: the flamethrower's flames until `3.25/r` and
    /// its smoke until `6.25/r`, the cannon's flash until `0.18/r`, the mortar's 0.15 s.
    pub fn new(kind: DwarfFire, rate: f32) -> Self {
        let rate = rate.max(f32::EPSILON);
        let (count, until, smoke_until) = match kind {
            DwarfFire::Flamer => (DWARF_FLAMER_COUNT, 3.25 / rate, 6.25 / rate),
            DwarfFire::Shoot => (DWARF_SHOOT_COUNT, 0.18 / rate, 0.0),
            DwarfFire::Grenade => (DWARF_SHOOT_COUNT, 0.15, 0.0),
        };
        Self {
            kind,
            system: System::new(count),
            smoke: System::new(DWARF_FLAMER_COUNT),
            clock: 0.0,
            smoking: false,
            until,
            smoke_until,
        }
    }

    /// Its layers, the shots' streaks' wind against `along`: the flamethrower's three flames' of
    /// the life −250 and the sizes +13, +4 and +20 a second; the shots' smoke of −100 and +20,
    /// their sparks of −300 drawn back by 80 a second, their fire of −350 and +17, and their
    /// streaks of −1200 blown back along the shot.
    pub fn layers(&self, along: [f32; 3]) -> Vec<Layer> {
        let layer = |life: f32, size: f32| Layer {
            life,
            size,
            ..Layer::default()
        };
        match self.kind {
            DwarfFire::Flamer => vec![layer(-250.0, 13.0), layer(-250.0, 4.0), layer(-250.0, 20.0)],
            DwarfFire::Shoot | DwarfFire::Grenade => vec![
                layer(-100.0, 20.0),
                Layer {
                    pull: 80.0,
                    ..layer(-300.0, 0.0)
                },
                layer(-350.0, 17.0),
                Layer {
                    wind: along.map(|v| -100.0 * v),
                    ..layer(-1200.0, 0.0)
                },
            ],
        }
    }

    /// The flamethrower's smoke's layer: the life −200 and the size +4 a second.
    fn smoke_layer() -> Layer {
        Layer {
            life: -200.0,
            size: 4.0,
            ..Layer::default()
        }
    }

    /// Its blocks along `along`, each particle of its block's frame: the flamethrower's flames at
    /// 200 along it, of the sizes 2 ± 1, 2 ± 1 and 2 ± 0.7, spinning, every 0.003, 0.001 and 0.001
    /// s; the shots' smoke, sparks, fire and streaks at 25, 100, 15 and 1500 along it, every
    /// 0.001, 0.00007, 0.0006 and 0.0001 s.
    fn blocks(&self, along: [f32; 3]) -> Vec<Block> {
        let at = |speed: f32, spread_by: f32| spread(along.map(|v| speed * v), [spread_by; 3]);
        let block =
            |size: Spread<f32>, spin: Spread<f32>, velocity: Spread<[f32; 3]>, interval| Block {
                size,
                spin,
                velocity,
                interval,
                frames: FRAME_OF_LAYER,
                ..Block::default()
            };
        match self.kind {
            DwarfFire::Flamer => vec![
                block(
                    spread(2.0, 1.0),
                    spread(4.0, 3.0),
                    at(DWARF_FLAMES_SPEED, 5.0),
                    0.003,
                ),
                block(
                    spread(2.0, 1.0),
                    spread(3.0, 3.0),
                    at(DWARF_FLAMES_SPEED, 8.0),
                    0.001,
                ),
                block(
                    spread(2.0, 0.7),
                    spread(3.0, 3.0),
                    at(DWARF_FLAMES_SPEED, 10.0),
                    0.001,
                ),
            ],
            DwarfFire::Shoot | DwarfFire::Grenade => vec![
                Block {
                    buoyancy: spread(-60.0, 20.0),
                    ..block(spread(10.0, 4.0), spread(0.0, 3.0), at(25.0, 5.0), 0.001)
                },
                block(
                    spread(4.0, 1.0),
                    spread(0.0, 0.0),
                    at(100.0, 40.0),
                    0.000_07,
                ),
                Block {
                    offset: spread([0.0; 3], [5.0; 3]),
                    ..block(spread(4.0, 2.0), spread(0.0, 3.0), at(15.0, 7.0), 0.000_6)
                },
                Block {
                    buoyancy: spread(11.0, 10.0),
                    ..block(spread(5.0, 1.0), spread(0.0, 3.0), at(1500.0, 2.0), 0.000_1)
                },
            ],
        }
    }

    /// The flamethrower's smoke's block: rising (a buoyancy of −55 ± 10), of the size 1, spinning
    /// ± 10, every 0.05 s.
    fn smoke_block() -> Block {
        Block {
            buoyancy: spread(-55.0, 10.0),
            size: spread(1.0, 0.0),
            spin: spread(0.0, 10.0),
            velocity: spread([0.0; 3], [1.0; 3]),
            interval: 0.05,
            ..Block::default()
        }
    }

    /// Its ramps, a layer's each, from its birth (`0x763F50`).
    pub fn ramps(&self) -> Vec<Ramp> {
        let grey = |g: f32, a: f32| rgba(g, g, g, a);
        let none = [0.0; 4];
        match self.kind {
            DwarfFire::Flamer => vec![
                Ramp::new(
                    rgba(0.1992, 0.1953, 0.1875, 0.0),
                    &[
                        (rgba(0.2227, 0.1289, 0.0, 0.0), 10),
                        (rgba(0.1797, 0.0586, 0.0625, 0.8867), 10),
                        (rgba(0.0938, 0.0234, 0.0234, 0.1992), 201),
                        (rgba(0.0, 0.0, 0.0, 0.0508), 30),
                        (none, 5),
                    ],
                ),
                Ramp::new(
                    grey(0.2031, 0.0),
                    &[
                        (rgba(0.5312, 0.4609, 0.0078, 0.0), 13),
                        (rgba(0.9766, 0.9258, 0.7852, 0.9961), 13),
                        (rgba(0.9961, 0.957, 0.832, 0.9961), 179),
                        (none, 37),
                        (none, 14),
                    ],
                ),
                Ramp::new(
                    rgba(0.5312, 0.2852, 0.0391, 0.0),
                    &[
                        (rgba(0.5312, 0.2852, 0.0391, 0.0), 10),
                        (rgba(0.5312, 0.2852, 0.0391, 0.5312), 10),
                        (rgba(0.5312, 0.2852, 0.0391, 0.5312), 185),
                        (none, 39),
                        (none, 12),
                    ],
                ),
            ],
            DwarfFire::Shoot | DwarfFire::Grenade => vec![
                Ramp::new(
                    rgba(0.0, 0.0, 0.0, 0.4961),
                    &[(grey(0.1992, 0.4961), 128), (grey(0.1992, 0.0), 128)],
                ),
                Ramp::new(
                    grey(0.9961, 0.9961),
                    &[
                        (rgba(0.9922, 0.3906, 0.0703, 0.9961), 56),
                        (rgba(0.4883, 0.2656, 0.1523, 0.9961), 47),
                        (grey(0.1992, 0.9961), 27),
                        (grey(0.1992, 0.9961), 46),
                        (rgba(0.2266, 0.1992, 0.1992, 0.8086), 14),
                        (rgba(0.8672, 0.2617, 0.2148, 0.6875), 11),
                        (rgba(0.1289, 0.1484, 0.1055, 0.5781), 10),
                        (rgba(0.1406, 0.1523, 0.1094, 0.0), 45),
                    ],
                ),
                Ramp::new(
                    rgba(0.9961, 0.9375, 0.7812, 0.9961),
                    &[
                        (rgba(0.9961, 0.3203, 0.0898, 0.9961), 104),
                        (rgba(0.9961, 0.0, 0.0, 0.4531), 84),
                        (rgba(0.9961, 0.0, 0.0, 0.0), 68),
                    ],
                ),
                Ramp::new(
                    rgba(0.9531, 0.8359, 0.5547, 0.9531),
                    &[
                        (rgba(0.9062, 0.4961, 0.0625, 0.9102), 40),
                        (grey(0.2227, 0.0), 109),
                        (none, 107),
                    ],
                ),
            ],
        }
    }

    /// The flamethrower's smoke's ramp: a grey of 0.117 coming in over 10 entries, to a
    /// translucent black over 160, to nothing over 86.
    pub fn smoke_ramp() -> Ramp {
        Ramp::new(
            rgba(0.1172, 0.1172, 0.1172, 0.0),
            &[
                (rgba(0.1172, 0.1172, 0.1172, 0.9961), 10),
                (rgba(0.0, 0.0, 0.0, 0.9375), 160),
                ([0.0; 4], 86),
            ],
        )
    }

    /// A run of `dt` seconds, its muzzle gone from `from` to `to` in its frame along `along`: the
    /// flamethrower's flames age and stream along its way until their time, their last gone its
    /// smoke streams there until its own; the shots' particles age, drawn back to `to`, and stream
    /// there until their time.
    pub fn update(
        &mut self,
        dt: f32,
        ((from, to), along): (([f32; 3], [f32; 3]), [f32; 3]),
        dice: &mut impl Dice,
    ) {
        self.clock += dt;
        let layers = self.layers(along);
        let blocks = self.blocks(along);
        match self.kind {
            DwarfFire::Flamer => {
                self.system.update(dt, &layers);
                if !self.smoking {
                    if self.clock < self.until {
                        self.system.emit_along(
                            &blocks,
                            &layers,
                            DWARF_FLAMER_COUNT,
                            (from, to),
                            dt,
                            dice,
                        );
                    } else if self.system.particles.is_empty() {
                        self.smoking = true;
                    }
                }
                if self.smoking {
                    let layers = [Self::smoke_layer()];
                    self.smoke.update(dt, &layers);
                    if self.clock < self.smoke_until {
                        self.smoke.emit_along(
                            &[Self::smoke_block()],
                            &layers,
                            DWARF_FLAMER_COUNT,
                            (from, to),
                            dt,
                            dice,
                        );
                    }
                }
            }
            DwarfFire::Shoot | DwarfFire::Grenade => {
                self.system.update_toward(dt, &layers, to);
                if self.clock < self.until {
                    self.system.emit_along(
                        &blocks,
                        &layers,
                        DWARF_SHOOT_COUNT,
                        (from, to),
                        dt,
                        dice,
                    );
                }
            }
        }
    }

    /// Whether its Direct3D light shines: the flamethrower's while its flames live, the shots'
    /// while they stream.
    pub fn lit(&self) -> bool {
        match self.kind {
            DwarfFire::Flamer => !self.smoking,
            DwarfFire::Shoot | DwarfFire::Grenade => self.clock < self.until,
        }
    }

    /// Whether it ended: its time past and its last particle gone, the flamethrower's smoke's too.
    pub fn done(&self) -> bool {
        match self.kind {
            DwarfFire::Flamer => {
                self.smoking && self.clock >= self.smoke_until && self.smoke.particles.is_empty()
            }
            DwarfFire::Shoot | DwarfFire::Grenade => {
                self.clock >= self.until && self.system.particles.is_empty()
            }
        }
    }
}

/// The weapons' streaks in the arts (797, `cParticleSystem_magicfade`, its constructor
/// `0x77C970`; docs/re/effects.md, "The arts' streaks"): their ribbon's texture, the most pairs a
/// streak keeps (its 500 particles), and their life's rate (−1000 a second, 0.255 s).
pub const STREAK_TEXTURE: &str = "FADESTREAK";
const STREAK_PAIRS: usize = 250;
const STREAK_LIFE: f32 = -1000.0;
/// The weapon's bones that a streak runs between, its points 0 and 1 (15 and 16, `0x5A4FB3`).
pub const STREAK_BONES: [&str; 2] = ["weapon_fx01", "weapon_fx02"];

/// The hands whose weapons an art streaks: the slot 13's item, else the slot 12's, one streak
/// (the Gladiator's executor), or each of them that holds one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreakHands {
    One,
    Both,
}

/// The hands whose weapons the art `art` streaks as it starts, made through the executor of the
/// hero's type `executor` (`crate::casts::executor`; 1 the Seraphim to 9 the Daemon, 6 and 7 the
/// Vampiress by day and by night), none for an art that streaks nothing: the Gladiator's 1003,
/// 1013, 1054 and 1057 to 1059, one hand; the Seraphim's 1003, 1013, 1017, 1020, 1054 and 1069 to
/// 1071, the Wood Elf's 1061 to 1063, the generic 1000 to 1002 of the Magician's type, the Dark
/// Elf's 1065 to 1067 (`0x50A5E8`, #4070), the Vampiress's 1073 to 1075, the Dwarf's 1078 to 1080
/// and the Daemon's 1091 and 1092, both (the executors' switches after their first runs,
/// docs/re/effects.md, "The arts' streaks", #3454).
pub fn streak_hands(executor: u32, art: u16) -> Option<StreakHands> {
    let streaks = match executor {
        1 => matches!(art, 1003 | 1013 | 1017 | 1020 | 1054 | 1069..=1071),
        2 => matches!(art, 1003 | 1013 | 1054 | 1057..=1059),
        3 => matches!(art, 1000..=1002),
        4 => matches!(art, 1065..=1067),
        5 => matches!(art, 1061..=1063),
        6 | 7 => matches!(art, 1073..=1075),
        8 => matches!(art, 1078..=1080),
        9 => matches!(art, 1091 | 1092),
        _ => false,
    };
    match (streaks, executor) {
        (false, _) => None,
        (true, 2) => Some(StreakHands::One),
        (true, _) => Some(StreakHands::Both),
    }
}

/// Whether an item of the category `category` lays a streak: a `cWeapon3D` alone, the weapons
/// (5) and the cannons (33); a shield's, an armour's and a plain item's virtual `+0x34` does
/// nothing (`0x451300`, `0x5BA9A0`).
pub fn streaks_on(category: u8) -> bool {
    matches!(category, 5 | 33)
}

/// A streak's colour, of 1, made through the executor `executor`: the Wood Elf's a pale green,
/// the Dark Elf's a pale yellow (`0x50A5E8`, #4070), the Vampiress's a pale red, the others' a
/// pale blue; a Gladiator's of no player's by its weapon's most damages `most` (physical, fire,
/// magic, poison): a poison's a pale green, else a magic's a blue, else a fire's a pale red, else
/// a grey (`0x5BEB30(−1)`).
pub fn streak_colour(executor: u32, player: bool, most: [f32; 4]) -> [f32; 3] {
    let colour: u32 = match executor {
        4 => 0xFF_FF80,
        5 => 0x80_FF80,
        6 | 7 => 0xFF_8080,
        2 if !player => {
            let [_, fire, magic, poison] = most;
            if poison > 0.0 {
                0x80_FF80
            } else if magic > 0.0 {
                0x40_40FF
            } else if fire > 0.0 {
                0xFF_8080
            } else {
                0x80_8080
            }
        }
        _ => 0x80_80FF,
    };
    let [_, r, g, b] = colour.to_be_bytes();
    [r, g, b].map(|c| f32::from(c) / 255.0)
}

/// A quad of a streak's ribbon ([`WeaponStreak::quads`]): its corners, their texture's points and
/// their alphas, of 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StreakQuad {
    pub corners: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    pub alphas: [f32; 4],
}

/// A weapon's streak in an art (797, its start `0x77CCB0`, run `0x77CA10` and draw `0x77CA90`;
/// #3454): for its seconds, at each frame, a pair of particles born at the weapon's two bones'
/// points of that frame, which stay where they are born, each of the life 255 falling by 1,000 a
/// second; it ends with its last pair. Its ribbon is a quad between each pair and the one born
/// before it, each corner in its colour at the alpha of its own particle's life.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WeaponStreak {
    /// Its pairs, the newest first: their points 0 and 1 and their life.
    pairs: std::collections::VecDeque<([[f32; 3]; 2], f32)>,
    seconds: f32,
    pub colour: [f32; 3],
}

impl WeaponStreak {
    /// A streak of `seconds`, its art's clip's length at its speed, in `colour`.
    pub fn new(seconds: f32, colour: [f32; 3]) -> Self {
        Self {
            pairs: std::collections::VecDeque::new(),
            seconds,
            colour,
        }
    }

    /// A frame of `dt` seconds, the weapon's bones at `points` where found: its pairs age, and
    /// while its seconds last a pair is born there.
    pub fn update(&mut self, dt: f32, points: Option<[[f32; 3]; 2]>) {
        for (_, life) in &mut self.pairs {
            *life += STREAK_LIFE * dt;
        }
        while self.pairs.back().is_some_and(|&(_, life)| life <= 0.0) {
            self.pairs.pop_back();
        }
        if self.seconds > 0.0 {
            if let Some(points) = points {
                self.pairs.push_front((points, 255.0));
                self.pairs.truncate(STREAK_PAIRS);
            }
            self.seconds -= dt;
        }
    }

    /// It makes no more pairs.
    pub fn stop(&mut self) {
        self.seconds = 0.0;
    }

    /// Whether it ended, its seconds over and no pair alive.
    pub fn done(&self) -> bool {
        self.seconds <= 0.0 && self.pairs.is_empty()
    }

    /// Its ribbon's quads (`0x762650` of the flags 3): for each pair and the one born before it,
    /// the corners the newer pair's points 0 and 1 and the older's 1 and 0, the texture's `u` 1 at
    /// the points 0 and 0 at the points 1 and its `v` 0, and each corner's alpha its particle's
    /// life truncated, of 1.
    pub fn quads(&self) -> Vec<StreakQuad> {
        let alpha = |life: f32| life.trunc().max(0.0) / 255.0;
        self.pairs
            .iter()
            .zip(self.pairs.iter().skip(1))
            .map(|(&([a0, a1], newer), &([b0, b1], older))| StreakQuad {
                corners: [a0, a1, b1, b0],
                uvs: [[1.0, 0.0], [0.0, 0.0], [0.0, 0.0], [1.0, 0.0]],
                alphas: [alpha(newer), alpha(newer), alpha(older), alpha(older)],
            })
            .collect()
    }
}

/// The teleport's sights' texture (774 `FX_TELEPORT_OUT` and 775 `FX_TELEPORT_IN`, one class,
/// `cParticleSystem_teleport`, its constructor `0x771370`), their particles, their world light and
/// their corners' colours (from the bottom left, the top left, the bottom right and the top right),
/// a blue.
pub const TELEPORT_TEXTURE: &str = "PARTICLE_SPARK02";
const TELEPORT_COUNT: usize = 500;
pub const TELEPORT_LIGHT: f32 = 170.0;
pub const TELEPORT_CORNERS: [[f32; 4]; 4] = [
    [0x55 as f32 / 255.0, 0x66 as f32 / 255.0, 1.0, 1.0],
    [0x66 as f32 / 255.0, 0x55 as f32 / 255.0, 1.0, 1.0],
    [0x66 as f32 / 255.0, 0x66 as f32 / 255.0, 1.0, 1.0],
    [0x55 as f32 / 255.0, 0x55 as f32 / 255.0, 1.0, 1.0],
];
/// The ring's radius and its height over its place, the half side of its sparks, and its stages'
/// paces in the run's time (the time times the cast's rate): how fast its arc opens and closes,
/// in radians a second, how fast its cylinder rises and sinks, and how long it holds and pauses.
const TELEPORT_RING: f32 = 30.0;
const TELEPORT_HEIGHT: f32 = 50.0;
const TELEPORT_SPARK: f32 = 7.0;
const TELEPORT_OPENS: f32 = 6.0;
const TELEPORT_RISES: f32 = 25.0;
const TELEPORT_HOLDS: f32 = 0.3;

/// A spark of the teleport: its angle about the ring and its rate, its bob's phase, its star's
/// turn, and for one that broke away its place, its velocity and its life.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct TeleportSpark {
    angle: f32,
    rate: f32,
    bob: f32,
    turn: f32,
    loose: Option<([f32; 3], [f32; 3], f32)>,
}

/// The stages of a teleport's sight (`+0x20B0`).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
enum TeleportStage {
    Opens,
    Rises,
    Holds,
    Waits,
    Sinks,
    Closes,
    Done,
}

/// The teleport's sight (774 at the caster's departure, 775 at the arrival; its start `0x771E20`,
/// run `0x771410` and draw `0x771C10`; #1092): 500 sparks on a ring of 30 about its place, 50
/// over it, each running about it at its own rate either way; the ring opens from an arc to the
/// whole circle, rises into a cylinder of 0 to 100, holds 0.3 s, when the hero is put at the
/// arrival, and 0.3 s more, then sinks and closes as it came; a spark now and then breaks away,
/// falls bouncing on the ground and shrinks, and comes back to the ring. Its time runs at the
/// cast's rate; it is added by its alpha in its blue corners, each star at a turn rolled over a
/// whole turn as it is put on the ring and never turned after (the billboards' flags 5, #3455).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TeleportSight {
    sparks: Vec<TeleportSpark>,
    arc: f32,
    height: f32,
    timer: f32,
    stage: TeleportStage,
    rate: f32,
}

impl TeleportSight {
    /// A sight at the cast's rate `rate` of the rolls of `dice`: each spark's bob's phase, its
    /// rate of 0.5 to 3 a second either way and its star's turn.
    pub fn new<D: Dice>(rate: f32, dice: &mut D) -> Self {
        let sparks = (0..TELEPORT_COUNT)
            .map(|_| {
                let bob = ROLLED_TURN * share(dice);
                let speed = 2.5 * share(dice) + 0.5;
                let rate = if dice.below(2) == 1 { speed } else { -speed };
                TeleportSpark {
                    angle: 0.0,
                    rate,
                    bob,
                    turn: ROLLED_TURN * share(dice),
                    loose: None,
                }
            })
            .collect();
        Self {
            sparks,
            arc: 0.0,
            height: 0.0,
            timer: TELEPORT_HOLDS,
            stage: TeleportStage::Opens,
            rate: rate.max(f32::EPSILON),
        }
    }

    /// A ring spark's place about its sight's place: `(30 cos φ, 30 sin φ, 50 + H sin θ)`.
    fn ringed(&self, spark: &TeleportSpark) -> [f32; 3] {
        [
            TELEPORT_RING * spark.angle.cos(),
            TELEPORT_RING * spark.angle.sin(),
            TELEPORT_HEIGHT + self.height * spark.bob.sin(),
        ]
    }

    /// Whether its hold has ended, when its caster is put at the arrival (`0x771410`): the
    /// departure's stands where he was from then, the arrival's rides on him.
    pub fn arrived(&self) -> bool {
        self.stage >= TeleportStage::Waits
    }

    /// A run of `dt` seconds, the ground at the height `ground` in its frame, of the rolls of
    /// `dice`; whether the hero is put at the arrival now, as its hold ends.
    pub fn update(&mut self, dt: f32, ground: f32, dice: &mut impl Dice) -> bool {
        if dt > 1.0 || self.stage == TeleportStage::Done {
            return false;
        }
        let d = dt * self.rate;
        let tau = std::f32::consts::TAU;
        let mut arrives = false;
        // Each of the arc's and the height's stages tests its end before it steps on, so that it
        // ends a run after its value is reached (`0x771410`, #4079).
        match self.stage {
            TeleportStage::Opens => {
                if self.arc >= tau {
                    self.arc = tau;
                    self.stage = TeleportStage::Rises;
                } else {
                    self.arc += TELEPORT_OPENS * d;
                }
            }
            TeleportStage::Rises => {
                if self.height >= TELEPORT_HEIGHT {
                    self.height = TELEPORT_HEIGHT;
                    self.stage = TeleportStage::Holds;
                } else {
                    self.height += TELEPORT_RISES * d;
                }
            }
            TeleportStage::Holds => {
                self.timer -= d;
                if self.timer <= 0.0 {
                    self.timer = TELEPORT_HOLDS;
                    self.stage = TeleportStage::Waits;
                    arrives = true;
                }
            }
            TeleportStage::Waits => {
                self.timer -= d;
                if self.timer <= 0.0 {
                    self.stage = TeleportStage::Sinks;
                }
            }
            TeleportStage::Sinks => {
                if self.height <= 0.0 {
                    self.height = 0.0;
                    self.stage = TeleportStage::Closes;
                } else {
                    self.height -= TELEPORT_RISES * d;
                }
            }
            TeleportStage::Closes => {
                if self.arc <= 0.0 {
                    self.arc = 0.0;
                    self.stage = TeleportStage::Done;
                } else {
                    self.arc -= TELEPORT_OPENS * d;
                }
            }
            TeleportStage::Done => {}
        }
        let arc = self.arc;
        for index in 0..self.sparks.len() {
            let spark = self.sparks[index];
            let next = match spark.loose {
                None => {
                    let mut spark = spark;
                    spark.angle += spark.rate * d;
                    if arc > 0.0 {
                        spark.angle = spark.angle.rem_euclid(arc);
                    } else {
                        spark.angle = 0.0;
                    }
                    spark.bob = (spark.bob + d).rem_euclid(tau);
                    if dice.below(5001) == 0 {
                        let at = self.ringed(&spark);
                        let length = at.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
                        let speed = 10.0 * (share(dice) + 1.0);
                        spark.loose =
                            Some((at, at.map(|v| v / length * speed), TELEPORT_SPARK - d));
                    }
                    spark
                }
                Some((mut at, mut velocity, mut life)) => {
                    for (axis, speed) in at.iter_mut().zip(velocity) {
                        *axis += speed * d;
                    }
                    velocity[2] -= 90.0 * d;
                    if at[2] < ground {
                        velocity[2] *= -0.9;
                    }
                    life -= 2.0 * d;
                    let mut spark = spark;
                    spark.loose = if life <= 0.0 {
                        spark.angle = 0.0;
                        spark.turn = ROLLED_TURN * share(dice);
                        None
                    } else {
                        Some((at, velocity, life))
                    };
                    spark
                }
            };
            self.sparks[index] = next;
        }
        arrives
    }

    /// Whether it ended, its arc closed.
    pub fn done(&self) -> bool {
        self.stage == TeleportStage::Done
    }

    /// Its sparks, each a place about its own, a half side and its star's turn: the ring's of 7,
    /// the loose ones' their life, now and then 10 to 12 more (`rand() % 51` 0).
    pub fn sparks(&self, dice: &mut impl Dice) -> Vec<([f32; 3], f32, f32)> {
        self.sparks
            .iter()
            .map(|spark| match spark.loose {
                None => (self.ringed(spark), TELEPORT_SPARK, spark.turn),
                Some((at, _, life)) => {
                    let size = if dice.below(51) == 0 {
                        let more = f32::from(u16::try_from(dice.below(3)).unwrap_or(0));
                        life + 10.0 + more
                    } else {
                        life
                    };
                    (at, size, spark.turn)
                }
            })
            .collect()
    }
}

/// The mortar shell's impact's textures (1020, `cParticleSystem_grenadeimpact`, its constructor
/// `0x7B67E0`): its four explosions' (`fx_dwarf_explosion1` to `4`: the dark cloud, the flash,
/// the sparks' grid and the tongues' grid) and its two craters, one at random.
pub const GRENADE_EXPLOSIONS: [&str; 4] = [
    "fx_dwarf_explosion1",
    "fx_dwarf_explosion2",
    "fx_dwarf_explosion3",
    "fx_dwarf_explosion4",
];
pub const GRENADE_CRATERS: [&str; 2] = ["fx_krater04", "fx_krater03"];
/// The screen's quake as it lands (8 pixels, `cEventWeather` 7), the crater's half side, and how
/// long the crater lies whole before it fades by a quarter a second.
pub const GRENADE_QUAKE: u32 = 24;
pub const GRENADE_CRATER_HALF: f32 = 50.0;
const GRENADE_CRATER_LIES: f32 = 10.0;
/// Its particles, its sparks' blocks' counts, and its tongues.
const GRENADE_COUNT: usize = 300;
const GRENADE_BLOCKS: [u32; 3] = [150, 30, 30];
const GRENADE_TONGUES: usize = 75;

/// A tongue of the impact's fire: its four corners in its frame, the near pair on the ground and
/// the far pair up, and their points of the 2 × 2 grid.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GrenadeTongue {
    pub corners: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
}

/// The mortar shell's impact (1020, `FX_GRENADEIMPACT`, its start `0x7B70A0`, run `0x7B6BE0` and
/// draw `0x7B6DD0`; #2160) at its point on the ground: for 0.6 s a flash added and a dark cloud
/// laid over, growing as they fade, 75 tongues of fire flaring up and out, 210 sparks bursting
/// up and falling, bouncing on the ground; and a crater under them that lies 10 s and fades over
/// 4 s. Its fields: the flash's half side `A` and alpha `B`, the cloud's `C` and `D`, the tongues'
/// scale `E` and alpha `F`, the crater's alpha `G`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GrenadeImpact {
    pub system: System,
    pub tongues: Vec<GrenadeTongue>,
    /// Its crater's index in [`GRENADE_CRATERS`].
    pub crater: usize,
    clock: f32,
    fired: bool,
    bursting: bool,
    flash: (f32, f32),
    cloud: (f32, f32),
    tongue: (f32, f32),
    crater_alpha: f32,
}

impl GrenadeImpact {
    /// An impact of the rolls of `dice`: its tongues, each turned on from the one before by up to
    /// a whole turn, of a scale of 0.3 to 1 across and a height of 21 to 33, of a cell of the grid
    /// at random; then its crater, one in two.
    pub fn new<D: Dice>(dice: &mut D) -> Self {
        let mut turn = 0.0_f32;
        let tongues = (0..GRENADE_TONGUES)
            .map(|_| {
                turn += std::f32::consts::TAU * share(dice);
                let scale = 0.3 + 0.7 * share(dice);
                let high = 30.0 * (0.7 + 0.4 * share(dice));
                let cell = |dice: &mut D| 0.5 * f32::from(u8::try_from(dice.below(2)).unwrap_or(0));
                let (u, v) = (cell(dice), cell(dice));
                let (sin, cos) = turn.sin_cos();
                let at = |x: f32, y: f32, z: f32| {
                    let (x, y) = (x * scale, y * scale);
                    [x * cos - y * sin, x * sin + y * cos, z]
                };
                GrenadeTongue {
                    corners: [
                        at(-10.0, 10.0, 0.0),
                        at(10.0, 10.0, 0.0),
                        at(15.0, 25.0, high),
                        at(-15.0, 25.0, high),
                    ],
                    uvs: [[u, v + 0.5], [u + 0.5, v + 0.5], [u + 0.5, v], [u, v]],
                }
            })
            .collect();
        let crater = usize::try_from(dice.below(2)).unwrap_or(0);
        Self {
            system: System::new(GRENADE_COUNT),
            tongues,
            crater,
            clock: 0.0,
            fired: false,
            bursting: true,
            flash: (0.0, 1.0),
            cloud: (0.0, 1.0),
            tongue: (0.0, 1.0),
            crater_alpha: 1.0,
        }
    }

    /// Its sparks' layers: the life −400 a second (0.64 s), the falling ones' −250 (1.02 s).
    pub fn layers() -> [Layer; 3] {
        let layer = |life: f32| Layer {
            life,
            ..Layer::default()
        };
        [layer(-400.0), layer(-250.0), layer(-250.0)]
    }

    /// Its sparks' blocks: 150 of the size 3 ± 1 flying up at 150 ± (100, 100, 50), not falling,
    /// then twice 30 of the size 2 ± 1 turning by ± π, flying up at 130 ± 40 and falling (a
    /// buoyancy of 300 ± 50).
    fn blocks() -> [Block; 3] {
        let rising = Block {
            size: spread(3.0, 1.0),
            velocity: spread([0.0, 0.0, 150.0], [100.0, 100.0, 50.0]),
            frames: FRAME_OF_LAYER,
            ..Block::default()
        };
        let falling = Block {
            buoyancy: spread(300.0, 50.0),
            size: spread(2.0, 1.0),
            spin: spread(0.0, std::f32::consts::PI),
            velocity: spread([0.0, 0.0, 130.0], [40.0; 3]),
            frames: FRAME_OF_LAYER,
            ..Block::default()
        };
        [rising, falling, falling]
    }

    /// Its sparks' ramps: the first from white through orange and grey to nothing, the others
    /// white, fading at the last.
    pub fn ramps() -> [Ramp; 3] {
        let white = [0.996_093_75; 4];
        let grey = |a: f32| [0.199_218_75, 0.199_218_75, 0.199_218_75, a];
        let first = Ramp::new(
            white,
            &[
                ([0.992_187_5, 0.390_625, 0.070_312_5, 0.996_093_75], 56),
                ([0.488_281_25, 0.265_625, 0.152_343_75, 0.996_093_75], 47),
                (grey(0.996_093_75), 27),
                (grey(0.996_093_75), 46),
                ([0.226_562_5, 0.199_218_75, 0.199_218_75, 0.808_593_75], 14),
                ([0.867_187_5, 0.261_718_75, 0.214_843_75, 0.6875], 11),
                ([0.128_906_25, 0.148_437_5, 0.105_468_75, 0.578_125], 10),
                ([0.140_625, 0.152_343_75, 0.109_375, 0.0], 45),
            ],
        );
        let white_out = Ramp::new(
            white,
            &[
                (white, 220),
                ([0.996_093_75, 0.996_093_75, 0.996_093_75, 0.0], 36),
            ],
        );
        [first, white_out.clone(), white_out]
    }

    /// A run of `dt` seconds (`0x7B6BE0`): at its first its 210 sparks burst at its place, each
    /// of its block by a roll of 211 against their counts (the last roll of none, dropped); while it
    /// bursts its flash grows by 200 a second and past 70 fades by 4, its cloud grows by 170 and
    /// past 25 fades by 10, its tongues' scale grows by 4 and past 1.3 they fade by 4, its sparks
    /// age, bouncing on the ground; with all faded and the sparks gone it stops, its crater lies
    /// until 10 s from its start and fades by a quarter a second.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        self.clock += dt;
        if self.bursting {
            if !self.fired {
                self.fired = true;
                let blocks = Self::blocks();
                let whole: u32 = GRENADE_BLOCKS.iter().sum::<u32>() + 1;
                for _ in 0..whole - 1 {
                    let roll = dice.below(whole);
                    let mut reached = 0;
                    let layer = GRENADE_BLOCKS.iter().position(|&count| {
                        reached += count;
                        roll < reached
                    });
                    if let Some(layer) = layer
                        && let Some(block) = blocks.get(layer)
                    {
                        self.system.particles.push(born(block, layer, dice));
                    }
                }
            }
            let grow = |(size, alpha): &mut (f32, f32), rate: f32, past: f32, fades: f32| {
                *size += rate * dt;
                if *size > past {
                    *alpha = (*alpha - fades * dt).max(0.0);
                }
            };
            grow(&mut self.flash, 200.0, 70.0, 4.0);
            grow(&mut self.cloud, 170.0, 25.0, 10.0);
            grow(&mut self.tongue, 4.0, 1.3, 4.0);
            self.system.update_over(dt, &Self::layers(), Some(0.0));
            if self.flash.1 <= 0.0
                && self.cloud.1 <= 0.0
                && self.tongue.1 <= 0.0
                && self.system.particles.is_empty()
            {
                self.bursting = false;
            }
        } else if self.clock > GRENADE_CRATER_LIES {
            self.crater_alpha -= 0.25 * dt;
        }
    }

    /// Whether it ended, its crater faded.
    pub fn done(&self) -> bool {
        self.crater_alpha < 0.0
    }

    /// Whether its burst shows: its flash, its cloud, its tongues and its sparks.
    pub fn bursting(&self) -> bool {
        self.bursting
    }

    /// Its flash's half side and alpha, while it shows.
    pub fn flash(&self) -> Option<(f32, f32)> {
        (self.bursting && self.flash.1 > 0.0).then_some(self.flash)
    }

    /// Its cloud's half side and alpha, while it shows.
    pub fn cloud(&self) -> Option<(f32, f32)> {
        (self.bursting && self.cloud.1 > 0.0).then_some(self.cloud)
    }

    /// Its tongues' scale and alpha.
    pub fn tongue(&self) -> (f32, f32) {
        self.tongue
    }

    /// Its crater's alpha.
    pub fn crater_alpha(&self) -> f32 {
        self.crater_alpha.max(0.0)
    }
}

/// The burning light's texture (816, `cParticleSystem_burninglight`, its constructor `0x77F5C0`)
/// and its particles at most.
pub const BURNING_TEXTURE: &str = "PARTICLE_SPARK06";
const BURNING_COUNT: usize = 200;
/// The seconds its sparks burst on a knocked creature, a stunned one's, and the least where none
/// are given (the event's `[1]`, 0 making 0.5 s).
pub const BURNING_KNOCKED: f32 = 3.0;
const BURNING_LEAST: f32 = 0.5;

/// The burning light about a held creature (816, `FX_BURNINGLIGHT`, its start `0x77FA60`, run
/// `0x77F6B0` and draw `0x77F840`; #1092): the Seraphim's irritation (18), every knock-back and the
/// Dwarf's and the Gladiator's stuns. Until its time, now and then (every 0.01 to 0.2 s) 30 sparks
/// burst together at a point within the creature's half size across and 10 up and down of its
/// neck, falling (a buoyancy of 30), of the size 4 ± 2 shrinking by 2 a second, turned at random,
/// flying ± 17 on each axis, living 1.02 s, left in the world; added by their alpha from a pale
/// blue-white to black; it ends with its last spark.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BurningLight {
    pub system: System,
    clock: f32,
    timer: f32,
    seconds: f32,
    spread: f32,
}

impl BurningLight {
    /// A light of `seconds` (0 making 0.5) about a creature of the size `size` (its type's, 50 where
    /// it has none).
    pub fn new(seconds: f32, size: f32) -> Self {
        let size = if size > 0.0 { size } else { 50.0 };
        Self {
            system: System::new(BURNING_COUNT),
            clock: 0.0,
            timer: 0.0,
            seconds: if seconds > 0.0 {
                seconds
            } else {
                BURNING_LEAST
            },
            spread: size / 2.0,
        }
    }

    /// Its layer: the life −250 and the size −2 a second.
    pub fn layer() -> Layer {
        Layer {
            life: -250.0,
            size: -2.0,
            ..Layer::default()
        }
    }

    /// Its ramp: from (0.7, 0.7, 1) to black over its life, opaque.
    pub fn ramp() -> Ramp {
        Ramp::new([0.7, 0.7, 1.0, 1.0], &[([0.0, 0.0, 0.0, 1.0], 256)])
    }

    /// A run of `dt` seconds, none of a frame longer than a second, its creature's neck at `at` in
    /// its frame: until its time each burst's 30 sparks at one point about it, its rolls the next
    /// timer's, then the point's height, its `y` and its `x`.
    pub fn update(&mut self, dt: f32, at: [f32; 3], dice: &mut impl Dice) {
        if dt > 1.0 {
            return;
        }
        self.clock += dt;
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        self.timer -= dt;
        if self.clock >= self.seconds || self.timer >= 0.0 {
            return;
        }
        self.timer = 0.01 + 0.19 * share(dice);
        let z = 20.0 * share(dice) - 10.0;
        let y = 2.0 * self.spread * share(dice) - self.spread;
        let x = 2.0 * self.spread * share(dice) - self.spread;
        let block = Block {
            buoyancy: spread(30.0, 0.0),
            size: spread(4.0, 2.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0; 3], [17.0; 3]),
            ..Block::default()
        };
        for _ in 0..30 {
            if self.system.particles.len() >= BURNING_COUNT {
                break;
            }
            let mut spark = born(&block, 0, dice);
            spark.place = [at[0] + x, at[1] + y, at[2] + z];
            self.system.particles.push(spark);
        }
    }

    /// Whether it ended: its time past and its last spark gone.
    pub fn done(&self) -> bool {
        self.clock >= self.seconds && self.system.particles.is_empty()
    }
}

/// The holy conversion's texture (806, `cParticleSystem_holyconvert`, its constructor `0x7827D0`),
/// its glows, and the three among them that a larger grey glow doubles.
pub const CONVERSION_TEXTURE: &str = "PARTICLE_GLOW03";
const CONVERSION_GLOWS: u16 = 40;
const CONVERSION_GREYS: [u16; 3] = [10, 20, 30];

/// A glow of the holy conversion: its place in the frame of its creature's head (the head bone's
/// axes), its half side and its colour, added whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConversionGlow {
    pub place: [f32; 3],
    pub half: f32,
    pub colour: [f32; 4],
}

/// The holy conversion's halo (806, `FX_HOLYCONVERT`, its start `0x782EF0`, run `0x782A60` and
/// draw `0x782AD0`; #1092) at a converted creature's head: forty small blue-violet glows on a
/// ring of 5 about a point 9.6 along the head bone's `x`, three of them doubled by a large grey
/// one; after its time it swells to eleven times its size and fades over a second.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HolyConversion {
    clock: f32,
    seconds: f32,
    scale: f32,
    fade: f32,
}

impl HolyConversion {
    /// A halo of `seconds`.
    pub fn new(seconds: f32) -> Self {
        Self {
            clock: 0.0,
            seconds,
            scale: 1.0,
            fade: 1.0,
        }
    }

    /// A run of `dt` seconds: past its time it swells by 10 a second and fades by 1.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        if self.clock > self.seconds {
            self.scale += 10.0 * dt;
            self.fade = (self.fade - dt).max(0.0);
        }
    }

    /// Whether it ended, faded.
    pub fn done(&self) -> bool {
        self.clock > self.seconds && self.fade <= 0.0
    }

    /// Its glows: each of the forty at `a = 2πi/40` at `(10 − 0.2·(5 cos a + 2), 5 cos a + 2,
    /// 5 sin a)` in the head's frame, a small one of its scale in `(100, 100, 255)` times its fade,
    /// and at the tenth, the twentieth and the thirtieth a large one of eight times its scale in a
    /// grey of 64 times its fade.
    pub fn glows(&self) -> Vec<ConversionGlow> {
        let fade = self.fade;
        let small = [100.0 / 255.0 * fade, 100.0 / 255.0 * fade, fade, 1.0];
        let grey = [
            64.0 / 255.0 * fade,
            64.0 / 255.0 * fade,
            64.0 / 255.0 * fade,
            1.0,
        ];
        let mut glows = Vec::new();
        for i in 0..CONVERSION_GLOWS {
            let a = std::f32::consts::TAU * f32::from(i) / f32::from(CONVERSION_GLOWS);
            let ring = 5.0 * a.cos() + 2.0;
            let place = [10.0 - 0.2 * ring, ring, 5.0 * a.sin()];
            glows.push(ConversionGlow {
                place,
                half: self.scale,
                colour: small,
            });
            if CONVERSION_GREYS.contains(&i) {
                glows.push(ConversionGlow {
                    place,
                    half: 8.0 * self.scale,
                    colour: grey,
                });
            }
        }
        glows
    }
}

/// The thrown ball's model and its glows' texture (867, `0x79E630`), and its particles.
pub const BALL_MODEL: &str = "BOTTLE01.GRN";
pub const BALL_TEXTURE: &str = "PARTICLE_GLOW03";
const BALL_COUNT: usize = 100;

/// The colour of a thrown ball's glows by its variant, the art or the spell that throws it
/// (`0x79EA50`, the event's `+0x3C`): the Dark Elf's traps 1049 and 1050 a pale cyan, 1051 a grey,
/// 1052 a green and 1053 a light grey, the goblin mages' spell 53 white; none for another.
pub fn ball_colour(variant: u16) -> Option<[f32; 4]> {
    let [r, g, b] = match variant {
        1049 | 1050 => [0x80, 0xF0, 0xFF],
        1051 => [0xA0, 0xA0, 0xA0],
        1052 => [0x20, 0xFF, 0x20],
        1053 => [0xC0, 0xC0, 0xC0],
        53 => [0xFF, 0xFF, 0xFF],
        _ => return None,
    }
    .map(|c: u8| f32::from(c) / 255.0);
    Some([r, g, b, 1.0])
}

/// A thrown ball (867, `FX_BALL`, `cParticleSystem_ball`, its constructor `0x79E630`, start
/// `0x79EA50`, run `0x79E730` and draw `0x79E900`; #1092): its model [`BALL_MODEL`] tumbling
/// about the models' x and y at 2 to 4 radians a second each, rolled as it is thrown, and a
/// trail of glows of [`BALL_TEXTURE`] behind it, one every 0.005 s at the detail 2, of the size
/// 7 ± 2 falling by 30 a second and the buoyancy 0 ± 5, within 3 of its place along each axis,
/// their life falling by 350 a second, added by their alpha in its colour, whole at every life
/// (the billboards' flags 3, its alpha byte `0xFF`). Landed, it makes no more and ends with its
/// last glow, its model drawn till then.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TrapBall {
    pub system: System,
    pub colour: [f32; 4],
    pub turns: [f32; 2],
    rates: [f32; 2],
    out: bool,
}

impl TrapBall {
    /// A ball of the colour `colour`, its two rates rolled by `dice`, `2·(1 + U)` each.
    pub fn new(colour: [f32; 4], dice: &mut impl Dice) -> Self {
        let rates = std::array::from_fn(|_| 2.0 * (1.0 + share(dice)));
        Self {
            system: System::new(BALL_COUNT),
            colour,
            turns: [0.0; 2],
            rates,
            out: false,
        }
    }

    fn layer() -> Layer {
        Layer {
            life: -350.0,
            size: -30.0,
            ..Layer::default()
        }
    }

    fn block() -> Block {
        Block {
            buoyancy: spread(0.0, 5.0),
            size: spread(7.0, 2.0),
            offset: spread([0.0; 3], [3.0; 3]),
            interval: 0.005,
            ..Block::default()
        }
    }

    /// A run of `dt` seconds, its place gone from `from` to `to` in the models' frame
    /// (`0x79E730`): its glows age, it leaves new ones along its way while it flies, and it
    /// tumbles.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if !self.out {
            self.system
                .emit_along(&[Self::block()], &layers, BALL_COUNT, (from, to), dt, dice);
        }
        for (turn, rate) in self.turns.iter_mut().zip(self.rates) {
            *turn += dt * rate;
        }
    }

    /// Its landing (its object's `+0x74` bit 2): it makes no more glows.
    pub fn end(&mut self) {
        self.out = true;
    }

    /// Whether it ended: landed and no glow alive.
    pub fn done(&self) -> bool {
        self.out && self.system.particles.is_empty()
    }

    /// A glow's colour: its colour whole at every life, its corners' alpha byte `0xFF` taking
    /// the life ORed into it unchanged, so that a glow thins by its size alone (docs/re/effects.md,
    /// "The classes' alphas", #4278).
    pub fn glow_colour(&self) -> [f32; 4] {
        self.colour
    }
}

/// The tentacles' textures: their tendrils' dots and their runes, `fx_tentacle_rune1` to 15.
pub const TENTACLE_TEXTURE: &str = "particle_glow01";
pub const TENTACLE_RUNES: u8 = 15;
/// The terror sprinters' aura's circle (`Fx_circle03`), its runes (`fx_terrorsp_rune1` to `5`),
/// each segment's rolled `rand() % 5 + 1` (`0x7C1050`), its ring's segments and the mage's light
/// (`0x7C1474`, of the priority 1).
pub const TERROR_CIRCLE: &str = "Fx_circle03";
pub const TERROR_RUNES: u8 = 5;
const TERROR_SEGMENTS: u16 = 20;
pub const TERROR_LIGHT: [f32; 3] = [1.0, 0.1, 1.0];

/// The name of the terror sprinters' rune `rune`, 1 to 5.
pub fn terror_rune(rune: u8) -> String {
    format!("fx_terrorsp_rune{rune}")
}

/// The look of the terror sprinters' aura (1167, `FX_TERRORSPRINTER`,
/// `cParticleSystem_terrorsprinter`, its constructor `0x7C1050`, start `0x7C1390`, run `0x7C1120`
/// and draw `0x7C11C0`; #2921): about its bearer's feet a circle of `Fx_circle03` added whole in
/// purple, turning at 3.2 radians a second, and over it a still ring of twenty black runes laid
/// over by their alpha, both growing in over half a second, standing for its seconds and shrinking
/// away over half a second; the mage's own (the event's variant 0) larger and lit purple, a
/// sprinter's copy (any other) smaller.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrorSprinter {
    pub runes: Vec<u8>,
    pub copy: bool,
    seconds: f32,
    clock: f32,
    fade: f32,
    phase: u8,
}

impl TerrorSprinter {
    /// A look of `seconds`, a sprinter's `copy` or the mage's own, its runes rolled by `dice`.
    pub fn new(copy: bool, seconds: f32, dice: &mut impl Dice) -> Self {
        let runes = (0..TERROR_SEGMENTS)
            .map(|_| u8::try_from(dice.below(u32::from(TERROR_RUNES))).unwrap_or(0) + 1)
            .collect();
        Self {
            runes,
            copy,
            seconds,
            clock: 0.0,
            fade: 0.0,
            phase: 0,
        }
    }

    /// A run of `dt` seconds (`0x7C1120`): its fade rises by 2 a second past 1, where it stands
    /// until its clock passes its seconds, then falls by 2 a second below 0, where it ends.
    /// Whether it lives.
    pub fn update(&mut self, dt: f32) -> bool {
        self.clock += dt;
        match self.phase {
            0 => {
                self.fade += 2.0 * dt;
                if self.fade > 1.0 {
                    self.fade = 1.0;
                    self.phase = 1;
                }
            }
            1 => {
                if self.clock > self.seconds {
                    self.phase = 2;
                }
            }
            _ => {
                self.fade -= 2.0 * dt;
                if self.fade < 0.0 {
                    self.fade = 0.0;
                    return false;
                }
            }
        }
        true
    }

    /// Its circle (`0x7631E0`, `ONE`, `ONE`): its half side, its turn and its colour, `⌊k·f⌋` of
    /// the purple `k` (120, 20, 120) for the mage's, (70, 10, 70) for a copy, `f` its fade.
    pub fn circle(&self) -> (f32, f32, [f32; 4]) {
        let (half, bright, dim) = if self.copy {
            (25.0, 70.0, 10.0)
        } else {
            (40.0, 120.0, 20.0)
        };
        let [c, d] = [bright, dim].map(|k: f32| (k * self.fade).floor() / 255.0);
        (half, -3.2 * self.clock, [c, d, c, 1.0])
    }

    /// Its ring of runes (`0x7638E0`, black, unturned): 34 ± 4·f for the mage's, 21 ± 2.5·f for
    /// a copy.
    pub fn ring(&self) -> RuneRing {
        let (radius, width) = if self.copy { (21.0, 2.5) } else { (34.0, 4.0) };
        RuneRing {
            inner: radius - width * self.fade,
            outer: radius + width * self.fade,
            segments: TERROR_SEGMENTS,
            turn: 0.0,
        }
    }
}

/// The runes an object of the tentacles rolls, one a segment of its rings, each of the 15 at
/// random (`0x7B0DF0`'s `+0x7CEC`: `rand() % 15 + 1`).
const RUNE_ROLLS: usize = 50;

/// The name of the tentacles' rune `rune`, 1 to 15.
pub fn tentacle_rune(rune: u8) -> String {
    format!("fx_tentacle_rune{rune}")
}

/// A ring of runes flat on the ground (`0x7638E0`): its inner and outer radius, its segments,
/// each of the next of its object's runes from the first, and its turn about the vertical.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuneRing {
    pub inner: f32,
    pub outer: f32,
    pub segments: u16,
    pub turn: f32,
}

impl RuneRing {
    /// Its segments, each its index among its object's runes and its corners in the models'
    /// frame from its centre, at the angles `θ` from `(i − 1)·2π/n` to `i·2π/n` turned by its
    /// turn, `(sin θ, cos θ)` times its radii: the inner corner, the outer, the next outer and
    /// the next inner; the texture's `u` runs along it, its `v` from the outer edge in.
    pub fn segments(&self) -> Vec<(usize, [[f32; 2]; 4])> {
        let n = f32::from(self.segments.max(1));
        let edge = |i: u16, radius: f32| {
            let angle = std::f32::consts::TAU * f32::from(i) / n - self.turn;
            [radius * angle.sin(), radius * angle.cos()]
        };
        (0..self.segments)
            .map(|i| {
                (
                    usize::from(i),
                    [
                        edge(i, self.inner),
                        edge(i, self.outer),
                        edge(i + 1, self.outer),
                        edge(i + 1, self.inner),
                    ],
                )
            })
            .collect()
    }
}

/// An object's runes rolled by `dice`, 1 to 15 each.
fn runes(dice: &mut impl Dice) -> Vec<u8> {
    (0..RUNE_ROLLS)
        .map(|_| u8::try_from(dice.below(u32::from(TENTACLE_RUNES))).unwrap_or(0) + 1)
        .collect()
}

/// The four rings of the tentacles' aura about the Daemon (1013 of the variant 0, `0x7B14F0`):
/// their radii, their segments and their turns in radians a second.
const AURA_RINGS: [(f32, f32, u16, f32); 4] = [
    (25.0, 32.0, 17, -0.873_88),
    (30.0, 39.0, 22, 0.783_45),
    (37.0, 46.0, 27, -0.543_21),
    (44.0, 53.0, 32, 0.376_46),
];
/// The two rings under a tentacle (1013 of the variant 1), at their full size.
const TENTACLE_RINGS: [(f32, f32, u16, f32); 2] =
    [(25.0, 32.0, 17, 0.584_63), (30.0, 39.0, 17, -0.752_35)];
/// A tentacle's tendrils.
const TENDRILS: usize = 5;

/// The rings of `rings` at the clock `t`, their radii times `size`.
fn rune_rings(rings: &[(f32, f32, u16, f32)], t: f32, size: f32) -> Vec<RuneRing> {
    rings
        .iter()
        .map(|&(inner, outer, segments, turn)| RuneRing {
            inner: inner * size,
            outer: outer * size,
            segments,
            turn: turn * t,
        })
        .collect()
}

/// The tentacles' aura about the Daemon (1013, `FX_DAYOFTHETENTACLE`,
/// `cParticleSystem_dayofthetentacle` of the variant 0, its constructor `0x7B0DF0`, start
/// `0x7B1990`, run `0x7B1480` and draw `0x7B14F0`; #1092): four rings of black runes laid over
/// the ground about his feet by their alpha, turning against each other, for his effect's
/// seconds and its sink's second, whole until it ends.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TentacleAura {
    pub runes: Vec<u8>,
    clock: f32,
    left: f32,
}

impl TentacleAura {
    /// An aura of `seconds`, its runes rolled by `dice`.
    pub fn new(seconds: f32, dice: &mut impl Dice) -> Self {
        Self {
            runes: runes(dice),
            clock: 0.0,
            left: seconds + crate::spells::TENTACLE_SINKS,
        }
    }

    /// A run of `dt` seconds.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        self.left -= dt;
    }

    /// Whether it ended.
    pub fn done(&self) -> bool {
        self.left <= 0.0
    }

    /// Its rings now.
    pub fn rings(&self) -> Vec<RuneRing> {
        rune_rings(&AURA_RINGS, self.clock, 1.0)
    }
}

/// A tentacle at a corpse (1013 of the variant 1, `0x7B0DF0`, `0x7B1990`, `0x7B1480`,
/// `0x7B14F0`; #1092): five tendrils of black dots of [`TENTACLE_TEXTURE`] facing the camera,
/// each a vine scaled from its foot, `(k/128)·(stem + sways)`, so that its dots crowd at its foot
/// and it rises 63 high, its foot `0.2·o` and its tip `1.2·o` from the corpse, `o` its offset of
/// up to 40 along each axis, of the half side `1 + (128 − k)/51.2` from 3.5 to 1, over two rings
/// of black runes turning against each other, all laid over the scene by their alpha. It stands
/// whole for its seconds, then sinks for a second, its dots' half sides falling by 3 a second and
/// its rings shrinking to nothing.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tentacle {
    pub runes: Vec<u8>,
    vines: Vec<(Vine, [f32; 2])>,
    clock: f32,
    seconds: f32,
    sink: f32,
}

impl Tentacle {
    /// A tentacle that stands `seconds` before it sinks, of the rolls of `dice`: its runes, then
    /// each tendril's vine and its foot's offset, along y first.
    pub fn new(seconds: f32, dice: &mut impl Dice) -> Self {
        let runes = runes(dice);
        let vines = (0..TENDRILS)
            .map(|_| {
                let vine = Vine::new(dice);
                let y = 80.0 * share(dice) - 40.0;
                let x = 80.0 * share(dice) - 40.0;
                (vine, [x, y])
            })
            .collect();
        Self {
            runes,
            vines,
            clock: 0.0,
            seconds,
            sink: 0.0,
        }
    }

    /// A run of `dt` seconds (`0x7B1480`): past its seconds its sink falls by 3 a second.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        if self.clock > self.seconds {
            self.sink -= 3.0 * dt;
        }
    }

    /// Whether it ended: sunk below −3.
    pub fn done(&self) -> bool {
        self.sink < -3.0
    }

    /// Its rings now, of their full size times `(sink + 3)/3`.
    pub fn rings(&self) -> Vec<RuneRing> {
        let size = ((self.sink + 3.0) / 3.0).max(0.0);
        rune_rings(&TENTACLE_RINGS, self.clock, size)
    }

    /// Its tendrils' dots, each a centre from the corpse in the models' frame and a half side,
    /// where that is above 0.
    pub fn dots(&self) -> Vec<([f32; 3], f32)> {
        let points = f32::from(VINE_POINTS);
        let mut dots = Vec::new();
        for (vine, [ox, oy]) in &self.vines {
            for k in 0..usize::from(VINE_POINTS) {
                let index = u16::try_from(k).unwrap_or(0);
                let half = 1.0 + f32::from(VINE_POINTS - index) / 51.2 + self.sink;
                if half <= 0.0 {
                    continue;
                }
                let share = f32::from(index) / points;
                let [x, y, z] = vine.stem(k);
                let [sx, sy] = vine.sway(k, self.clock);
                let foot = share + 0.2;
                dots.push((
                    [
                        share * (x + sx) + foot * ox,
                        share * (y + sy) + foot * oy,
                        share * z,
                    ],
                    half,
                ));
            }
        }
        dots
    }
}

/// The whirlwind's texture and particles (831, `0x789E10`), and the fire bolt's (922,
/// `0x7AA980`).
pub const WINDSTRIKE_TEXTURE: &str = "PARTICLE_CLOUD01";
pub const SHADDAR_TEXTURE: &str = "PARTICLE_SMOKE03";
const WINDSTRIKE_COUNT: usize = 200;
const SHADDAR_COUNT: usize = 200;

/// Which of the two bolts' trails: the Mage's whirlwind's dust (831, `FX_WINDSTRIKE`, of the spell
/// 29) or the fire bolt's green smoke (922, `FX_SHADDAR_MAGIC`, of the creatures' spell 52).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TrailKind {
    Windstrike,
    Shaddar,
}

/// A bolt's trail of particles (#1092): the whirlwind's (831, `cParticleSystem_windstrike`, its
/// start `0x78A170`, run `0x789EA0` and draw `0x789F50`), puffs of [`WINDSTRIKE_TEXTURE`] in the
/// colour of the ground under its caster, one every 0.01 s at the detail 2, shot up at 350 ± 50
/// and falling back at the buoyancy 700, of the size 10 ± 5 growing by 30 a second, within 15 of
/// its way, living 0.64 s, laid over the scene by their life's alpha and untinted (the flags
/// `0x64`, whose tint reads no particle's own colour), left in the world along its way, a column
/// of dust about 90 high behind it, gone at once at a cell that stops it; or the fire bolt's (922, `cParticleSystem_shaddar_magic`, `0x7AAC20`,
/// `0x7AAA60`, `0x7AAB90`), puffs of [`SHADDAR_TEXTURE`]'s first frame riding with it, one every
/// 0.05 s, of the size 12 ± 6 growing by 13 a second, flying off at up to 18 along each axis and
/// turning, living 0.57 s, of the ramp [`BoltTrail::ramp`] added by their alpha, a cloud of green
/// smoke about it that fades where it stops.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BoltTrail {
    pub system: System,
    pub kind: TrailKind,
    out: bool,
    /// The colour of the ground where the whirlwind leaves, of 1, about which each puff's own is
    /// rolled ([`WINDSTRIKE_SPREAD`]); white for the fire bolt.
    ground: [f32; 3],
}

/// The spread of each whirlwind's puff's own colour about the ground's (`0x78A170`, 16 in each
/// byte; #3155).
pub const WINDSTRIKE_SPREAD: f32 = 16.0 / 255.0;

impl BoltTrail {
    /// A trail of `kind` as its bolt starts.
    pub fn new(kind: TrailKind) -> Self {
        let count = match kind {
            TrailKind::Windstrike => WINDSTRIKE_COUNT,
            TrailKind::Shaddar => SHADDAR_COUNT,
        };
        Self {
            system: System::new(count),
            kind,
            out: false,
            ground: [1.0; 3],
        }
    }

    /// The whirlwind's trail of the ground's colour `ground`, of 1, where it leaves.
    pub fn with_ground(self, ground: [f32; 3]) -> Self {
        Self { ground, ..self }
    }

    fn layer(&self) -> Layer {
        match self.kind {
            TrailKind::Windstrike => Layer {
                life: -400.0,
                size: 30.0,
                ..Layer::default()
            },
            TrailKind::Shaddar => Layer {
                life: -450.0,
                size: 13.0,
                ..Layer::default()
            },
        }
    }

    fn block(&self) -> Block {
        match self.kind {
            TrailKind::Windstrike => Block {
                buoyancy: spread(700.0, 0.0),
                size: spread(10.0, 5.0),
                angle: spread(std::f32::consts::PI, std::f32::consts::PI),
                velocity: spread([0.0, 0.0, 350.0], [0.0, 0.0, 50.0]),
                offset: spread([0.0; 3], [15.0, 15.0, 0.0]),
                interval: 0.01,
                colour: spread(self.ground, [WINDSTRIKE_SPREAD; 3]),
                ..Block::default()
            },
            TrailKind::Shaddar => Block {
                size: spread(12.0, 6.0),
                angle: spread(std::f32::consts::PI, std::f32::consts::PI),
                spin: spread(0.0, 10.0),
                velocity: spread([0.0; 3], [18.0; 3]),
                interval: 0.05,
                ..Block::default()
            },
        }
    }

    /// The fire bolt's puffs' ramp (`+0x20B0`), at the alpha 0.781: from (0.332, 0.980, 0.758) to
    /// (0.555, 0.984, 0.645) over 76 entries, to (0.129, 0.996, 0.641) over 66, to nothing over
    /// 114.
    pub fn ramp() -> Ramp {
        Ramp::new(
            [0.332, 0.980, 0.758, 0.781],
            &[
                ([0.555, 0.984, 0.645, 0.781], 76),
                ([0.129, 0.996, 0.641, 0.781], 66),
                ([0.129, 0.996, 0.641, 0.0], 114),
            ],
        )
    }

    /// A run of `dt` seconds, its bolt gone from `from` to `to` in the models' frame
    /// (`0x789EA0`, `0x7AAA60`): its puffs age, and while its bolt flies it makes new ones, the
    /// whirlwind's along its way, the fire bolt's about its origin, riding with it.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = [self.layer()];
        self.system.update(dt, &layers);
        if self.out {
            return;
        }
        let blocks = [self.block()];
        match self.kind {
            TrailKind::Windstrike => {
                self.system
                    .emit_along(&blocks, &layers, WINDSTRIKE_COUNT, (from, to), dt, dice);
            }
            TrailKind::Shaddar => self.system.emit(&blocks, &layers, SHADDAR_COUNT, dice),
        }
    }

    /// Its bolt's end: it makes no more; the whirlwind's at a cell that stops it, `at_once`, goes
    /// at once with its puffs (`+0x74` bit 2); the fire bolt's at its hit or a cell that stops
    /// it, not past its 2 s (`timed`), first bursts one puff more about its place, of the size 10,
    /// turned at random, up to 15 off and flying off at up to 20 along each axis
    /// (`0x7AAAC0`–`0x7AAB46`, #3457), of the trail's ramp and life.
    pub fn end(&mut self, at_once: bool, timed: bool, dice: &mut impl Dice) {
        if !self.out && self.kind == TrailKind::Shaddar && !timed {
            let last = Block {
                size: spread(10.0, 0.0),
                angle: spread(std::f32::consts::PI, std::f32::consts::PI),
                velocity: spread([0.0; 3], [20.0; 3]),
                offset: spread([0.0; 3], [15.0; 3]),
                ..Block::default()
            };
            self.system.burst(&last, 1, SHADDAR_COUNT, dice);
        }
        self.out = true;
        if at_once && self.kind == TrailKind::Windstrike {
            self.system.particles.clear();
        }
    }

    /// Whether it ended: out and no puff alive.
    pub fn done(&self) -> bool {
        self.out && self.system.particles.is_empty()
    }
}

/// The ice splinters' model and textures (839, `0x78CA30`): the icicle (the first of the three
/// it loads, the one drawn), the hero's icicles' texture and the others', the rings' and the
/// sparks'.
pub const SPLINTER_MODEL: &str = "ICICLE01.GRN";
pub const SPLINTER_TEXTURE: &str = "ICICLE";
pub const SPLINTER_OTHERS_TEXTURE: &str = "ICICLE2";
pub const SPLINTER_RING_TEXTURE: &str = "FX_CIRCLE02";
pub const SPLINTER_SPARK_TEXTURE: &str = "PARTICLE_SPARK07";
const SPLINTER_SHARDS: usize = 5;
const SPLINTER_COUNT: usize = 200;
/// How many of the places it passed each icicle draws a ring at (of the ten it keeps).
pub const SPLINTER_RINGS: usize = 4;

/// The ice splinters (839, `cParticleSystem_icebullets`, `0x78D640`, `0x78CD10`, `0x78CF50`):
/// five icicles about their place, each within 20 of it along each axis, laid along their flight
/// and turning about it at a radian a second, each trailing rings at the places they passed, one
/// every 0.1 s; at their end they burst into 40 sparks each, which fall and bounce off the
/// ground.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct IceSplinters {
    pub system: System,
    /// The icicles' offsets from their place.
    pub offsets: [[f32; 3]; SPLINTER_SHARDS],
    /// How long they flew, their turn about their flight in radians.
    pub clock: f32,
    /// The time to the next ring's place, from 1 down by 10 a second (`+0x265C`).
    pub timer: f32,
    /// The places they passed, the newest first (`+0x25E4`).
    pub history: [Option<[f32; 3]>; SPLINTER_RINGS],
    pub hero: bool,
    burst: bool,
}

impl IceSplinters {
    /// The splinters leaving `start` in the models' frame, a hero's or another's.
    pub fn new(start: [f32; 3], hero: bool, dice: &mut impl Dice) -> Self {
        let mut history = [None; SPLINTER_RINGS];
        history[0] = Some(start);
        Self {
            system: System::new(SPLINTER_COUNT),
            offsets: std::array::from_fn(|_| spread_3(spread([0.0; 3], [20.0; 3]), dice)),
            clock: 0.0,
            timer: 1.0,
            history,
            hero,
            burst: false,
        }
    }

    /// Whether they still fly: drawn as icicles and rings, not burst.
    pub fn flying(&self) -> bool {
        !self.burst
    }

    /// The sparks' ramp (`+0x20A8`): each entry `i` a hero's blue white `(⌊i/2⌋, ⌊i/2⌋, i)`,
    /// another's grey `⌊i/4⌋`, in 255ths, its alpha 0 (drawn whole).
    pub fn ramp(&self) -> Ramp {
        let hero = self.hero;
        Ramp(std::array::from_fn(|i| {
            let i = f32::from(u8::try_from(i).unwrap_or(u8::MAX));
            if hero {
                let half = (i / 2.0).floor();
                [half / 255.0, half / 255.0, i / 255.0, 0.0]
            } else {
                let grey = (i / 4.0).floor() / 255.0;
                [grey, grey, grey, 0.0]
            }
        }))
    }

    /// A run of `dt` seconds at `place` in the models' frame, `ground` the ground's height under
    /// it: they turn, and while they fly take a ring's place every 0.1 s; their sparks age,
    /// their upward velocity turned back at the ground (`0x7645C0` of the mode 0).
    pub fn update(&mut self, dt: f32, place: [f32; 3], ground: f32) {
        self.clock += dt;
        if !self.burst {
            self.timer -= 10.0 * dt;
            if self.timer <= 0.0 {
                self.history.rotate_right(1);
                self.history[0] = Some(place);
                self.timer = 1.0;
            }
        }
        let layers = [Layer {
            life: -150.0,
            ..Layer::default()
        }];
        self.system.update_over(dt, &layers, Some(ground));
    }

    /// The rings to draw: each icicle's at each place it passed, its centre, its half side
    /// `2·((2 − timer) + j)` for the `j`-th place back, and its colour's share, the last fading
    /// by the timer; none once they burst.
    pub fn rings(&self) -> Vec<([f32; 3], f32, f32)> {
        if self.burst {
            return Vec::new();
        }
        let mut rings = Vec::new();
        for offset in &self.offsets {
            for (j, place) in self.history.iter().enumerate() {
                let Some(place) = place else {
                    continue;
                };
                // A place not yet passed is skipped, as the original skips one of x and y 0.
                let j = f32::from(u8::try_from(j).unwrap_or(0));
                let share = if j >= 3.0 { self.timer } else { 1.0 };
                rings.push((
                    std::array::from_fn(|k| place[k] + offset[k]),
                    2.0 * ((2.0 - self.timer) + j),
                    share,
                ));
            }
        }
        rings
    }

    /// Their end at `place`, flying along the unit `direction`, both in the models' frame, at
    /// their time's end or at a cell that stops them: the icicles go, 40 sparks bursting from
    /// each, flying on at 70 along their way within 10 along each axis.
    pub fn burst(&mut self, place: [f32; 3], direction: [f32; 3], dice: &mut impl Dice) {
        if self.burst {
            return;
        }
        self.burst = true;
        let per = SPLINTER_COUNT / SPLINTER_SHARDS;
        for offset in self.offsets {
            let block = Block {
                buoyancy: spread(140.0, 20.0),
                size: spread(2.0, 0.0),
                velocity: spread(direction.map(|d| 70.0 * d), [10.0; 3]),
                offset: spread(std::array::from_fn(|k| place[k] + offset[k]), [2.0; 3]),
                ..Block::default()
            };
            self.system.burst(&block, per, SPLINTER_COUNT, dice);
        }
    }

    /// Whether they ended: burst and no spark alive.
    pub fn done(&self) -> bool {
        self.burst && self.system.particles.is_empty()
    }
}

/// The Wood Elf's bubble's model and textures (847, `0x797B30`): the bush, the hero's texture
/// and the others', its burst's glows; and its burst's sonar ring's (906, `0x798460`).
pub const BUBBLE_MODEL: &str = "ELVESTRAUCH.GRN";
pub const BUBBLE_TEXTURE: &str = "ELVESTRAUCH";
pub const BUBBLE_OTHERS_TEXTURE: &str = "ELVESTRAUCH2";
pub const BUBBLE_GLOW_TEXTURE: &str = "PARTICLE_GLOW03";
pub const SONAR_TEXTURE: &str = "FX_SONAREFFECT";
const BUBBLE_GLOWS: usize = 75;

/// The bush's bone at which its burst's glows start (`0x797B30` loads it, `0x797D80` takes its
/// place as its clip has it).
pub const BUBBLE_BONE: &str = "Bone01";

/// The bubble's light while it flies (`0x798380`) and once burst (`0x797D80`), and its sonar
/// ring's (`0x7985D0`).
pub const BUBBLE_LIGHT: f32 = 100.0;
pub const BUBBLE_BURST_LIGHT: f32 = 150.0;
pub const SONAR_LIGHT: f32 = 200.0;

/// The bubble's stages (`+0x20B1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum BubbleStage {
    Grows,
    Flies,
    Shrinks,
    Burst,
}

/// The Wood Elf's bubble (847, `cParticleSystem_bubbletrap`, `0x798380`, `0x797D80`,
/// `0x798030`): its bush grows to its size in a third of a second, flies, and shrinks away over
/// its last half second, or at once where a cell stops it; an arrow that bursts it leaves 75
/// green glows drifting about where it was.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BubbleTrap {
    pub system: System,
    pub clock: f32,
    /// Its bush's share of its size, 0 to 1 (`+0x20AC`).
    pub scale: f32,
    seconds: f32,
    stage: BubbleStage,
}

impl BubbleTrap {
    /// A bubble of `seconds` seconds.
    pub fn new(seconds: f32) -> Self {
        Self {
            system: System::new(BUBBLE_GLOWS),
            clock: 0.0,
            scale: 0.0,
            seconds,
            stage: BubbleStage::Grows,
        }
    }

    /// Whether its bush shows, not burst and not shrunk away.
    pub fn drawn(&self) -> bool {
        self.stage != BubbleStage::Burst && self.scale > 0.0
    }

    /// Its light's radius (`+0x9C`): [`BUBBLE_LIGHT`] from its start, [`BUBBLE_BURST_LIGHT`]
    /// once burst, while it lasts.
    pub fn light(&self) -> f32 {
        if self.stage == BubbleStage::Burst {
            BUBBLE_BURST_LIGHT
        } else {
            BUBBLE_LIGHT
        }
    }

    /// The glows' ramp (`+0x20B4`): each entry `i` green, `(⌊i/2⌋, i, ⌊i/2⌋)` in 255ths, its alpha
    /// 0 (drawn whole).
    pub fn ramp() -> Ramp {
        Ramp(std::array::from_fn(|i| {
            let i = f32::from(u8::try_from(i).unwrap_or(u8::MAX));
            let half = (i / 2.0).floor() / 255.0;
            [half, i / 255.0, half, 0.0]
        }))
    }

    /// A run of `dt` seconds: its bush grows by 3 a second to its size, shrinks by 2 a second
    /// from half a second before its seconds' end, and its glows age.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        match self.stage {
            BubbleStage::Grows => {
                self.scale = (self.scale + 3.0 * dt).min(1.0);
                if self.scale >= 1.0 {
                    self.stage = BubbleStage::Flies;
                }
            }
            BubbleStage::Flies if self.clock > self.seconds - 0.5 => {
                self.stage = BubbleStage::Shrinks;
            }
            BubbleStage::Shrinks => self.scale = (self.scale - 2.0 * dt).max(0.0),
            _ => {}
        }
        let layers = [Layer {
            life: -150.0,
            ..Layer::default()
        }];
        self.system.update(dt, &layers);
    }

    /// Its stop at a cell it may not pass (`+0x74` bit 2): it shrinks away where it is, without
    /// a burst.
    pub fn stop(&mut self) {
        if self.stage != BubbleStage::Burst {
            self.stage = BubbleStage::Shrinks;
        }
    }

    /// Its burst at `at` in the models' frame (`+0x74` bit 8): its bush goes, 75 glows within 10
    /// of it, drifting by up to 10 a second along each axis.
    pub fn burst(&mut self, at: [f32; 3], dice: &mut impl Dice) {
        if self.stage == BubbleStage::Burst {
            return;
        }
        self.stage = BubbleStage::Burst;
        let block = Block {
            buoyancy: spread(0.0, 10.0),
            size: spread(10.0, 3.0),
            velocity: spread([0.0; 3], [10.0; 3]),
            offset: spread(at, [10.0; 3]),
            ..Block::default()
        };
        self.system.burst(&block, BUBBLE_GLOWS, BUBBLE_GLOWS, dice);
    }

    /// Whether it ended: shrunk away, or burst and no glow alive.
    pub fn done(&self) -> bool {
        match self.stage {
            BubbleStage::Shrinks => self.scale <= 0.0,
            BubbleStage::Burst => self.system.particles.is_empty(),
            _ => false,
        }
    }
}

/// The bubble's burst's sonar ring (906, `cParticleSystem_bubbletrap_explo`, `0x7985D0`,
/// `0x7984F0`, `0x798530`): a flat green ring on the ground from the radius 10, 30 wide, growing
/// by 250 a second and fading for half a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SonarRing {
    pub clock: f32,
}

impl SonarRing {
    /// A run of `dt` seconds.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
    }

    /// Its inner and outer radii.
    pub fn radii(&self) -> (f32, f32) {
        let inner = 10.0 + 250.0 * self.clock;
        (inner, inner + 30.0)
    }

    /// Its colour, `(⌊128 f⌋, ⌊255 f⌋, ⌊128 f⌋)` for `f = 2·(0.5 − t)`, drawn whole.
    pub fn colour(&self) -> [f32; 4] {
        let f = (2.0 * (0.5 - self.clock)).clamp(0.0, 1.0);
        let byte = |most: f32| (most * f).floor() / 255.0;
        [byte(128.0), byte(255.0), byte(128.0), 1.0]
    }

    /// Whether it ended: past half a second.
    pub fn done(&self) -> bool {
        self.clock > 0.5
    }
}

/// The Dark Elf's soulcatcher's twirls' and glow's textures (869, `0x76A6D0`), its particles, its
/// height over its bone, and its glow's colour `0xFFFFEF80`.
pub const SOULCATCHER_TEXTURE: &str = "PARTICLE_TWIRL01";
pub const SOULCATCHER_GLOW_TEXTURE: &str = "PARTICLE_SPARK07";
const SOULCATCHER_COUNT: usize = 100;
pub const SOULCATCHER_HIGH: f32 = 40.0;
pub const SOULCATCHER_GLOW: [f32; 4] = [1.0, 239.0 / 255.0, 128.0 / 255.0, 1.0];

/// The Dark Elf's soulcatcher (869, `cParticleSystem_soulcatcher`, `0x76AA40`, `0x76A860`,
/// `0x76A960`): twirls spinning 40 over his neck, four in five of a layer added in gold, one in
/// five of a longer one laid over in black, riding with him; each soul it absorbs swells them by
/// 20, which falls by 13 a second, and lights a pale yellow glow of a half side of twice that.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Soulcatcher {
    pub system: System,
    /// The swelling of its last soul (`+0x29B4`).
    pub pulse: f32,
}

impl Default for Soulcatcher {
    fn default() -> Self {
        Self {
            system: System::new(SOULCATCHER_COUNT),
            pulse: 0.0,
        }
    }
}

impl Soulcatcher {
    /// Its two layers (`+0x28AC`): the gold of the life −500 a second (0.51 s), the black of −250
    /// (1.02 s).
    fn layers() -> [Layer; 2] {
        [-500.0, -250.0].map(|life| Layer {
            life,
            ..Layer::default()
        })
    }

    /// Its two ramps (`+0x20A4`, `+0x24A4`): the gold (0.977, 0.883, 0.1875) and black, each
    /// from nothing to its alpha, 0.25 and 0.996, over 128 entries and back to nothing over 128.
    pub fn ramps() -> [Ramp; 2] {
        [([0.977, 0.883, 0.1875], 0.25), ([0.0; 3], 0.996)].map(|([r, g, b], alpha)| {
            Ramp::new(
                [r, g, b, 0.0],
                &[([r, g, b, alpha], 128), ([r, g, b, 0.0], 128)],
            )
        })
    }

    /// A run of `dt` seconds, its bone at `at` in the models' frame from the place it rides with
    /// (`0x76A860`): its twirls age, its blocks' size is its pulse and 20, its pulse falls by 13
    /// a second, and it makes twirls at 40 over its bone, one every 0.02 s.
    pub fn update(&mut self, dt: f32, at: [f32; 3], dice: &mut impl Dice) {
        let layers = Self::layers();
        self.system.update(dt, &layers);
        let block = Block {
            size: spread(self.pulse + 20.0, 8.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            spin: spread(6.0, 2.0),
            offset: spread([at[0], at[1], at[2] + SOULCATCHER_HIGH], [1.0; 3]),
            interval: 0.02,
            ..Block::default()
        };
        self.pulse = (self.pulse - 13.0 * dt).max(0.0);
        self.system
            .emit(&[block, block], &layers, SOULCATCHER_COUNT, dice);
    }

    /// A soul absorbed (`+0x74` bit 8): its pulse 20.
    pub fn absorb(&mut self) {
        self.pulse = 20.0;
    }

    /// Its glow's half side while its pulse lasts (`0x762E10` of the style 4): twice its pulse.
    pub fn glow(&self) -> Option<f32> {
        (self.pulse > 0.0).then_some(2.0 * self.pulse)
    }
}

/// The souls' texture, colour and particles (780, `cParticleSystem_puzzleSolved`, `0x76C930`): its
/// corners' `0x00A0FFB0`, drawn whole.
pub const SOUL_SPARK_TEXTURE: &str = "PARTICLE_SPARK06";
pub const SOUL_COLOUR: [f32; 4] = [160.0 / 255.0, 1.0, 176.0 / 255.0, 1.0];
pub const SOUL_SPARKS: usize = 500;
/// How long a soul's sparks live at most.
const SOUL_SECONDS: f32 = 10.0;

/// A soul homing on a soulcatcher (780, `0x76CD50`, `0x76C9D0`, `0x76CB10` with the flag
/// `0x4000`): the dying creature's figure in pale green sparks, one at each of its vertices it
/// takes, rising and drawn to its place by a pull of 50 that grows by 100 a second, their size 5
/// shrinking by 2 a second, that rate rising by 0.5 a second to 0; where it arrives or a cell
/// stops it they stop and fade out in 1.02 s; it ends past 10 s. Without the flag
/// ([`Self::rising`]) it is a vanishing body's figure.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SoulSparks {
    pub system: System,
    clock: f32,
    pull: f32,
    size: f32,
    life: f32,
    homing: bool,
}

impl SoulSparks {
    /// A soul of sparks at `points` in the models' frame, the first [`SOUL_SPARKS`] of them
    /// (`0x767FB0`).
    pub fn new(points: impl IntoIterator<Item = [f32; 3]>) -> Self {
        let mut system = System::new(SOUL_SPARKS);
        system.particles = points
            .into_iter()
            .take(SOUL_SPARKS)
            .map(|place| Particle {
                place,
                velocity: [0.0; 3],
                buoyancy: -50.0,
                size: 5.0,
                life: 255.0,
                angle: 0.0,
                spin: 0.0,
                layer: 0,
                frame: 0,
                colour: [1.0; 3],
            })
            .collect();
        Self {
            system,
            clock: 0.0,
            pull: 50.0,
            size: -2.0,
            life: 0.0,
            homing: true,
        }
    }

    /// A soul that homes on nothing (780 without the flag `0x4000`, `0x76CDD4`, `0x76CA9D`), the
    /// figure of a body that vanishes as it has lain its time (`0x541491`, #2501): its sparks at
    /// `points` rise, of no pull, their life falling by 100 a second and their size by 2, so that
    /// they are gone in 2.5 s.
    pub fn rising(points: impl IntoIterator<Item = [f32; 3]>) -> Self {
        Self {
            pull: 0.0,
            life: -100.0,
            homing: false,
            ..Self::new(points)
        }
    }

    /// A run of `dt` seconds, its place at `centre` in the models' frame: homing, its pull grows
    /// by 100 a second and its size's rate by 0.5 to 0; its sparks age, drawn toward its place.
    pub fn update(&mut self, dt: f32, centre: [f32; 3]) {
        self.clock += dt;
        if self.homing {
            self.pull += 100.0 * dt;
            self.size = (self.size + 0.5 * dt).min(0.0);
        }
        let layers = [Layer {
            life: self.life,
            size: self.size,
            pull: self.pull,
            ..Layer::default()
        }];
        self.system.update_toward(dt, &layers, centre);
    }

    /// Its arrival, or its stop at a cell (`+0x74` bit 2): every spark stops, and they fade at
    /// 250 a second.
    pub fn arrive(&mut self) {
        for spark in &mut self.system.particles {
            spark.velocity = [0.0; 3];
        }
        self.life = -250.0;
    }

    /// Whether it ended: no spark alive, or homing past its 10 s.
    pub fn done(&self) -> bool {
        self.system.particles.is_empty() || self.homing && self.clock > SOUL_SECONDS
    }
}

/// The spikes' models and textures (1163 `0x7C0020`, 1166 `0x7C0830`): five models, one taken at
/// random, the texture over them and the glows added over them, Anducar's demon's and the demon
/// prince's.
pub const SPIKE_MODELS: [&str; 5] = [
    "ANDUCAR_SPIKES1.GRN",
    "ANDUCAR_SPIKES2.GRN",
    "ANDUCAR_SPIKES3.GRN",
    "ANDUCAR_SPIKES4.GRN",
    "ANDUCAR_SPIKES5.GRN",
];
pub const SPIKE_TEXTURE: &str = "ANDUKAR_DEMON_512";
pub const SPIKE_GLOWS: [&str; 2] = ["ANDUKAR_DEMON_GLOW", "ANDUKAR_DEMON_GLOW2"];
/// How many spikes an object raises at the options' detail `detail` (`0x7C04B0`, `0x7C0CC0`): 3
/// at 0, 6 at 1 and 10 at 2 (#2817).
pub fn spikes_at(detail: u8) -> usize {
    match detail {
        0 => 3,
        1 => 6,
        _ => 10,
    }
}

/// Whose spikes: Anducar's demon's rings (1163, `FX_ANDUCAR_DEMON`, of the spell 69) or the demon
/// prince's fan (1166, `FX_DAEMONENFUERST`, of the spell 71).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SpikesKind {
    Demon,
    Prince,
}

impl SpikesKind {
    /// Its spikes' scale's least and spread, their place's spread, their wave's speed and the
    /// time they stand.
    fn rolls(self) -> (f32, f32, f32, f32, f32) {
        match self {
            SpikesKind::Demon => (0.65, 0.55, 70.0, 350.0, 0.75),
            SpikesKind::Prince => (0.45, 0.25, 65.0, 550.0, 0.5),
        }
    }

    /// The glow of a prince of the type `creature` (`0x529037`): the fire's orange `0xFFFFA010`
    /// for 250, the poison's green `0xFF20FF20` for 185, the magic's blue `0xFF6060FF` for 251,
    /// else white (**hypothesis**: the register it keeps holds −1).
    pub fn prince_glow(creature: u32) -> [f32; 4] {
        let argb: u32 = match creature {
            250 => 0xFFFF_A010,
            185 => 0xFF20_FF20,
            251 => 0xFF60_60FF,
            _ => 0xFFFF_FFFF,
        };
        argb_rgba(argb)
    }
}

fn argb_rgba(argb: u32) -> [f32; 4] {
    let [a, r, g, b] = argb.to_be_bytes().map(|c| f32::from(c) / 255.0);
    [r, g, b, a]
}

/// A spike's stage (`+0x21EC`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum SpikeStage {
    Waits,
    Rises,
    Stands,
    Sinks,
    Gone,
}

/// A spike: its offset from its object's place, its size, its turn about the vertical, its model
/// of the five, the time it waits and stands, and its growth from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Spike {
    pub offset: [f32; 3],
    pub size: f32,
    pub turn: f32,
    pub model: u8,
    pub growth: f32,
    wait: f32,
    stands: f32,
    stage: SpikeStage,
}

impl Spike {
    /// Its scale along the models' axes at its growth (`0x7C02B0`): half its size across, its
    /// size up.
    pub fn scale(&self) -> [f32; 3] {
        let up = self.size * self.growth;
        [0.5 * up, 0.5 * up, up]
    }

    /// Whether it shows: risen and not yet gone.
    pub fn shown(&self) -> bool {
        matches!(
            self.stage,
            SpikeStage::Rises | SpikeStage::Stands | SpikeStage::Sinks
        )
    }
}

/// The spikes of one object of Anducar's demon's rings or the demon prince's fan
/// (`cParticleSystem_anducar_demon`, `cParticleSystem_daemonenfuerst`; `0x7C04B0`, `0x7C0150`;
/// `0x7C0CC0`, `0x7C0960`): 3, 6 or 10 spikes by the detail ([`spikes_at`]) about its place, each
/// waiting its distance from the wave's
/// origin over the wave's speed, then rising in half a second, standing, and sinking in half a
/// second.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Spikes {
    pub spikes: Vec<Spike>,
}

impl Spikes {
    /// The spikes of an object `from` away from the wave's origin, in the models' frame.
    pub fn new(kind: SpikesKind, from: [f32; 3], dice: &mut impl Dice) -> Self {
        let (least, spread, place, wave, stands) = kind.rolls();
        let spikes = (0..spikes_at(DETAIL.load(Ordering::Relaxed)))
            .map(|_| {
                let size = least + spread * share(dice);
                let turn = std::f32::consts::TAU * share(dice);
                let y = 2.0 * place * share(dice) - place;
                let x = 2.0 * place * share(dice) - place;
                let offset = [x, y, 0.0];
                let away: [f32; 3] = std::array::from_fn(|k| from[k] + offset[k]);
                let distance = away.iter().map(|v| v * v).sum::<f32>().sqrt();
                Spike {
                    offset,
                    size,
                    turn,
                    model: u8::try_from(dice.below(5)).unwrap_or(0),
                    growth: 0.0,
                    wait: distance / wave,
                    stands,
                    stage: SpikeStage::Waits,
                }
            })
            .collect();
        Self { spikes }
    }

    /// A run of `dt` seconds: each spike waits, rises by 2 a second, stands, and sinks by 2 a
    /// second.
    pub fn update(&mut self, dt: f32) {
        for spike in &mut self.spikes {
            match spike.stage {
                SpikeStage::Waits => {
                    spike.wait -= dt;
                    if spike.wait <= 0.0 {
                        spike.stage = SpikeStage::Rises;
                    }
                }
                SpikeStage::Rises => {
                    spike.growth += 2.0 * dt;
                    if spike.growth > 1.0 {
                        spike.growth = 1.0;
                        spike.stage = SpikeStage::Stands;
                    }
                }
                SpikeStage::Stands => {
                    spike.stands -= dt;
                    if spike.stands < 0.0 {
                        spike.stage = SpikeStage::Sinks;
                    }
                }
                SpikeStage::Sinks => {
                    spike.growth -= 2.0 * dt;
                    if spike.growth < 0.0 {
                        spike.growth = 0.0;
                        spike.stage = SpikeStage::Gone;
                    }
                }
                SpikeStage::Gone => {}
            }
        }
    }

    /// Whether every spike is gone.
    pub fn done(&self) -> bool {
        self.spikes
            .iter()
            .all(|spike| spike.stage == SpikeStage::Gone)
    }
}

/// The stargates' pictures (802 `0x77FBE0`, 1180 `0x7C5C10`): the world map's sectors' pictures
/// that their windows show, sixteen slots each, the add-on's seven with repeats.
pub const STARGATE_PICTURES: [[&str; 16]; 2] = [
    [
        "MINIMAP058028",
        "MINIMAP063031",
        "MINIMAP049032",
        "MINIMAP034035",
        "MINIMAP061032",
        "MINIMAP044044",
        "MINIMAP044043",
        "MINIMAP044042",
        "MINIMAP044041",
        "MINIMAP045044",
        "MINIMAP050036",
        "MINIMAP050035",
        "MINIMAP050037",
        "MINIMAP051034",
        "MINIMAP051035",
        "MINIMAP051036",
    ],
    [
        "MINIMAP005005",
        "MINIMAP005026",
        "MINIMAP024018",
        "MINIMAP033009",
        "MINIMAP027022",
        "MINIMAP009015",
        "MINIMAP050070",
        "MINIMAP005005",
        "MINIMAP005026",
        "MINIMAP024018",
        "MINIMAP033009",
        "MINIMAP027022",
        "MINIMAP009015",
        "MINIMAP050070",
        "MINIMAP027022",
        "MINIMAP024018",
    ],
];
/// Their whirls' textures, a gate's and an add-on gate's: the blended and the added.
pub const STARGATE_WHIRLS: [[&str; 2]; 2] =
    [["FX_WHIRL01", "FX_WHIRL02"], ["FX_WHIRL03", "FX_WHIRL04"]];
/// How high over its point a gate's middle stands, in the models' units.
pub const STARGATE_HIGH: f32 = 95.0;
/// The world's light about a gate (`+0x9C`).
pub const STARGATE_LIGHT: f32 = 200.0;
/// Its window's grid: its columns and its rows.
pub const STARGATE_COLUMNS: u16 = 20;
pub const STARGATE_ROWS: u16 = 34;
/// Its whirls' alphas (`0x8FFFFFFF`, `0xAFFFFFFF`).
pub const STARGATE_WHIRL_ALPHAS: [f32; 2] = [143.0 / 255.0, 175.0 / 255.0];
/// The direction of the light that shades its window's ripples (`0x7802A0`).
const STARGATE_SHADE: [f32; 3] = [2.0 / 3.0, -2.0 / 3.0, 1.0 / 3.0];

/// The level 0 to 15 that `value` truncates to.
fn truncated_level(value: f32) -> u8 {
    (0..=15_u8)
        .rev()
        .find(|&level| f32::from(level) <= value)
        .unwrap_or(0)
}

/// A gate's window's vertex: its place in the gate's own frame (the models' axes, its middle at
/// the origin, not yet scaled), its texture's coordinates, and its colour in its two copies, the
/// picture shown and the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateVertex {
    pub place: [f32; 3],
    pub uv: [f32; 2],
    pub colours: [[f32; 4]; 2],
}

/// A stargate (802, `cParticleSystem_stargate`, and the add-on's 1180, `0x780BB0`, `0x780450`,
/// `0x780790`): an upright window facing the viewer, 114 by 198, of a world map's picture, its
/// edges fading in a capsule, its ripples running out from its middle; its picture changes every
/// 5 s, the next fading in over a second and the shown out over the next; two whirls turn about
/// it in an ellipse of 250 by 440; it grows from nothing over 2 s.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stargate {
    clock: f32,
    /// Its ripples' phase, by 5 a second (`+0x20AC`).
    phase: f32,
    /// Its growth, from 0 to 1 by 0.5 a second (`+0x20B8`).
    growth: f32,
    state: u8,
    /// The pictures shown and next, of the sixteen (`+0x20C4`, `+0x20C8`).
    pub pictures: [usize; 2],
    /// Their levels, 0 to 15 (`+0x20CC`, `+0x20D0`).
    pub levels: [u8; 2],
    /// Its whirls' turns (`+0x20B0`, `+0x20B4`).
    pub turns: [f32; 2],
}

impl Stargate {
    /// A gate as it starts, its two pictures rolled.
    pub fn new(dice: &mut impl Dice) -> Self {
        Self {
            clock: 0.0,
            phase: 0.0,
            growth: 0.0,
            state: 0,
            pictures: [0, 0].map(|_| usize::try_from(dice.below(16)).unwrap_or(0)),
            levels: [15, 0],
            turns: [std::f32::consts::FRAC_PI_4; 2],
        }
    }

    /// Its scale, `sin(g·π/2)` of its growth `g` (`0x6539D0`).
    pub fn scale(&self) -> f32 {
        (self.growth * std::f32::consts::FRAC_PI_2).sin()
    }

    /// A run of `dt` seconds (none past a second): its ripples run, it grows, its pictures
    /// change at 3, 4 and 5 s, and its whirls turn by 0.3 and 0.4 a second, faster while it is
    /// small.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        if dt > 1.0 {
            return;
        }
        let level = |share: f32| truncated_level(share * 15.9);
        self.clock += dt;
        self.phase += 5.0 * dt;
        if self.phase > std::f32::consts::TAU {
            self.phase -= std::f32::consts::TAU;
        }
        if self.growth < 1.0 {
            self.growth = (self.growth + 0.5 * dt).min(1.0);
        }
        match self.state {
            0 if self.clock > 3.0 => self.state = 1,
            1 => {
                self.levels[1] = level(self.clock - 3.0);
                if self.clock > 4.0 {
                    self.levels[1] = 15;
                    self.state = 2;
                }
            }
            2 => {
                self.levels[0] = level(5.0 - self.clock);
                if self.clock > 5.0 {
                    self.levels = [15, 0];
                    self.pictures[0] = self.pictures[1];
                    self.pictures[1] = usize::try_from(dice.below(16)).unwrap_or(0);
                    self.clock = 0.0;
                    self.state = 0;
                }
            }
            _ => {}
        }
        let rate = if self.growth <= 0.1 {
            0.1
        } else {
            1.0 / self.growth
        };
        self.turns[0] += 0.3 * rate * dt;
        self.turns[1] += 0.4 * rate * dt;
    }

    /// The fade of its window's vertex in the column `i` and the row `j`, 0 to 15 (`0x77FBE0`):
    /// `3.2·(10 − d)` truncated, `d` its distance in the grid's steps from the segment of
    /// (9.5, 10) to (9.5, 24), none beyond 10 of its round ends.
    pub fn mask(i: u16, j: u16) -> u8 {
        let x = f32::from(i) - 9.5;
        let d = if j < 10 {
            (x * x + (f32::from(j) - 10.0).powi(2)).sqrt()
        } else if j >= 24 {
            (x * x + (f32::from(j) - 24.0).powi(2)).sqrt()
        } else {
            x.abs()
        };
        if d > 10.0 {
            return 0;
        }
        truncated_level(3.2 * (10.0 - d))
    }

    /// Its window's vertices, row by row (`0x7802A0`): each at `(6·(i − 10), y, 6·(j − 17))`, `y`
    /// its ripple `5·cos(2r − t)`, `r` its distance from (9.5, 17) in steps, `t` the phase; its
    /// grey the shading of a slope of `sin(r − t)` under the light, 213 of 255 when flat; its
    /// alpha the level of its copy's picture times its fade, in 225ths.
    pub fn window(&self) -> Vec<GateVertex> {
        let t = self.phase;
        let mut vertices = Vec::with_capacity(usize::from(STARGATE_COLUMNS * STARGATE_ROWS));
        for j in 0..STARGATE_ROWS {
            for i in 0..STARGATE_COLUMNS {
                let (dx, dy) = (f32::from(i) - 9.5, f32::from(j) - 17.0);
                let r = (dx * dx + dy * dy).sqrt();
                let slope = (r - t).sin() / r.max(f32::EPSILON);
                let normal = [-dx * slope, -1.0, -dy * slope];
                let length = normal.iter().map(|v| v * v).sum::<f32>().sqrt();
                let lit: f32 = normal
                    .iter()
                    .zip(STARGATE_SHADE)
                    .map(|(n, l)| n / length * l)
                    .sum();
                let grey = (127.9 * (1.0 + lit)).trunc().clamp(0.0, 255.0) / 255.0;
                let mask = f32::from(Self::mask(i, j));
                let colours = self.levels.map(|level| {
                    let alpha = (f32::from(level) * mask * 1.133_333_4).trunc() / 255.0;
                    [grey, grey, grey, alpha]
                });
                vertices.push(GateVertex {
                    place: [
                        6.0 * (f32::from(i) - 10.0),
                        5.0 * (2.0 * r - t).cos(),
                        6.0 * (f32::from(j) - 17.0),
                    ],
                    uv: [f32::from(i) / 33.0, 1.0 - f32::from(j) / 33.0],
                    colours,
                });
            }
        }
        vertices
    }

    /// Its window's triangles over [`Self::window`]'s vertices.
    pub fn triangles() -> Vec<u32> {
        let columns = u32::from(STARGATE_COLUMNS);
        let mut indices = Vec::new();
        for j in 0..u32::from(STARGATE_ROWS) - 1 {
            for i in 0..columns - 1 {
                let v = i + columns * j;
                indices.extend([v, v + columns, v + 1, v + 1, v + columns, v + columns + 1]);
            }
        }
        indices
    }

    /// The corners of its whirl `k` in the gate's frame, about its middle, in the order of a
    /// quad's bottom left, top left, top right and bottom right of the texture: each at
    /// `(125·sin(a), 0, 220·cos(a))` for its turn `a` and its corner's quarter.
    pub fn whirl(&self, k: usize) -> [[f32; 3]; 4] {
        let turn = self.turns.get(k).copied().unwrap_or(0.0);
        let corner = |quarter: f32| {
            let a = turn + quarter * std::f32::consts::FRAC_PI_2;
            [125.0 * a.sin(), 0.0, 220.0 * a.cos()]
        };
        // The strip's (0, 1), (0, 0), (1, 1), (1, 0) at the quarters 0, 1, 3 and 2.
        [corner(0.0), corner(1.0), corner(2.0), corner(3.0)]
    }
}

/// The dwarves' magic's texture and particles (832, 833, `0x78A2D0`).
pub const DWARF_MAGIC_TEXTURE: &str = "PARTICLE_SPARK04";
const DWARF_MAGIC_COUNT: usize = 100;

/// The world light of a dwarves' magic of the variant 1 (832) and 2 (833) (`+0x9C`).
pub fn dwarf_magic_light(variant: u8) -> f32 {
    if variant == 2 { 400.0 } else { 350.0 }
}

/// The dwarves' magic (832 of the variant 1 and 833 of the variant 2, `cParticleSystem_dwarfmagic`,
/// `0x78A5D0`, `0x78A360`, `0x78A3B0`): the scripts' lamps of the dwarves' halls and the caves,
/// a star of `PARTICLE_SPARK04` every 0.2 s 100 over its place, rising, swelling and turning as
/// it fades from white through pale yellow (832) or pale blue (833) to nothing; it never ends.
#[derive(Clone, Debug, PartialEq)]
pub struct DwarfMagic {
    pub system: System,
    variant: u8,
}

impl DwarfMagic {
    /// A magic of its variant, 1 or 2.
    pub fn new(variant: u8) -> Self {
        Self {
            // One every 0.2 s whatever the detail (`0x78A5D0`, #2817).
            system: System::at_factor(DWARF_MAGIC_COUNT, 1.0),
            variant,
        }
    }

    fn blue(&self) -> bool {
        self.variant == 2
    }

    /// Its layer: the buoyancy −10 (−12), the life −175 (−150), the size +1.5 (+2.5), the angle
    /// +2.1 a second.
    fn layer(&self) -> Layer {
        let (buoyancy, life, size) = if self.blue() {
            (-12.0, -150.0, 2.5)
        } else {
            (-10.0, -175.0, 1.5)
        };
        Layer {
            buoyancy,
            life,
            size,
            angle: 2.1,
            ..Layer::default()
        }
    }

    /// Its block: the buoyancy −30 (−40), the size 1 ± 0.5 (2 ± 1), the angle π ± π, the place
    /// (0, 0, 100) ± 5 (± 15), one every 0.2 s.
    fn block(&self) -> Block {
        let (buoyancy, size, place) = if self.blue() {
            (-40.0, spread(2.0, 1.0), 15.0)
        } else {
            (-30.0, spread(1.0, 0.5), 5.0)
        };
        Block {
            buoyancy: spread(buoyancy, 0.0),
            size,
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            offset: spread([0.0, 0.0, 100.0], [place; 3]),
            interval: 0.2,
            ..Block::default()
        }
    }

    /// Its ramp: from white to pale yellow (1, 1, 0.6), else pale blue (0.7, 0.7, 1), over 128
    /// entries, to black over 128, whole.
    pub fn ramp(&self) -> Ramp {
        let middle = if self.blue() {
            [0.7, 0.7, 1.0, 1.0]
        } else {
            [1.0, 1.0, 0.6, 1.0]
        };
        Ramp::new([1.0; 4], &[(middle, 128), ([0.0, 0.0, 0.0, 1.0], 128)])
    }

    /// A run of `dt` seconds: its stars age, and it makes them.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [self.layer()];
        self.system.update(dt, &layers);
        let blocks = [self.block()];
        self.system.emit(&blocks, &layers, DWARF_MAGIC_COUNT, dice);
    }
}

/// The Daemon's forms' look's textures (1014, `0x7B1D50`): its crest's three ray bursts, one of
/// them at random in each of its seven squares, its ribbons' streak and its flares'.
pub const DEMON_FORM_CRESTS: [&str; 3] = ["FX_PUNK_1", "FX_PUNK_2", "FX_PUNK_3"];
pub const DEMON_FORM_RIBBON: &str = "FX_DEMONFORM_DEMON";
pub const DEMON_FORM_FLARE: &str = "PARTICLE_FLARE04";
/// Its crest's squares and its rings' points.
pub const DEMON_FORM_SQUARES: usize = 7;
const DEMON_FORM_POINTS: usize = 9;
/// Its ribbons' half width and its flares' half side.
pub const DEMON_FORM_RIBBON_HALF: f32 = 3.0;
pub const DEMON_FORM_FLARE_HALF: f32 = 8.0;
/// How high over the head its crest stands.
pub const DEMON_FORM_CREST_HIGH: f32 = 8.0;

/// Its three rings' figures (`+0x2228`): their heads' turns `A`, their tails' spread `B`, the
/// periods and the swings of their heights `C`, `D` about `E`, and of their radii `F`, `G` about
/// `H`.
const DEMON_FORM_RINGS: [[f32; 8]; 3] = [
    [2.0, 0.6, 0.354_63, 1.2, -0.7, 1.463, 7.0, 18.0],
    [1.7, 0.5, 0.635_1, 1.1, -0.9, 1.946, 5.0, 16.0],
    [1.5, 0.65, 0.275_5, 1.05, -0.78, 1.102, 5.8, 17.0],
];

/// The Daemon's form's look (1014, `cParticleSystem_demonform`, `0x7B27D0`, `0x7B20F0`,
/// `0x7B2230`), at his head while a form of 1097 to 1100 holds: three comets of its colour
/// whirling about him, each a ribbon of nine points along its head's path led by a flare, and a
/// crest of seven ray bursts fanned over his head, growing over 2 s and pulsing; it goes at once
/// at its seconds' end.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DemonForm {
    pub clock: f32,
    growth: f32,
    seconds: f32,
    variant: u8,
}

impl DemonForm {
    /// The look of the variant of a form: 3 of 1097, 2 of 1098, 1 of 1099, 0 of 1100
    /// (`0x51A4EB`).
    pub fn variant_of(art: u16) -> u8 {
        match art {
            1097 => 3,
            1098 => 2,
            1099 => 1,
            _ => 0,
        }
    }

    /// The look of `variant` for `seconds` (the event's `+0x48`).
    pub fn new(variant: u8, seconds: f32) -> Self {
        Self {
            clock: 0.0,
            growth: 0.0,
            seconds,
            variant,
        }
    }

    /// Its ribbons' and flares' colour (`+0x20D8`): the energy's pale blue, the poison's green,
    /// the fire's orange, the physical's white.
    pub fn colour(&self) -> [f32; 4] {
        let [r, g, b] = match self.variant {
            0 => [116, 190, 255],
            1 => [107, 255, 128],
            2 => [255, 170, 101],
            _ => [255, 255, 255],
        }
        .map(|c: u8| f32::from(c) / 255.0);
        [r, g, b, 1.0]
    }

    /// Its light's colour (`+0x20CC`), and its crest's.
    pub fn light(&self) -> [f32; 3] {
        match self.variant {
            0 => [0.5, 0.7, 1.0],
            1 => [0.4, 1.0, 0.5],
            2 => [1.0, 0.7, 0.4],
            _ => [1.0, 1.0, 1.0],
        }
    }

    /// A run of `dt` seconds: it grows by 0.5 a second to 1.
    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        self.growth = (self.growth + 0.5 * dt).min(1.0);
    }

    /// Whether its seconds are over.
    pub fn done(&self) -> bool {
        self.clock > self.seconds
    }

    /// Its ring `r`'s nine points about his head, its head first: each at `R·(cos φ, sin φ,
    /// E + D·sin(C·φ))`, `R = H + G·sin(F·φ)`, `φ = π·(A·t − i·B/9)`.
    pub fn ring(&self, r: usize) -> [[f32; 3]; DEMON_FORM_POINTS] {
        let [a, b, c, d, e, f, g, h] = DEMON_FORM_RINGS.get(r).copied().unwrap_or_default();
        std::array::from_fn(|i| {
            let i = f32::from(u8::try_from(i).unwrap_or(0));
            let phi = std::f32::consts::PI * (a * self.clock - i * b / 9.0);
            let radius = h + g * (f * phi).sin();
            [
                radius * phi.cos(),
                radius * phi.sin(),
                radius * (e + d * (c * phi).sin()),
            ]
        })
    }

    /// Its ring `r`'s ribbon: at each point its two edges `3·n` either side, `n` across the way
    /// to the next point and the line of sight (0, −2, −1), the last point's the one before's.
    pub fn ribbon(&self, r: usize) -> [([f32; 3], [f32; 3]); DEMON_FORM_POINTS] {
        let points = self.ring(r);
        let across = |k: usize| {
            let (Some(from), Some(to)) = (points.get(k), points.get(k + 1)) else {
                return [0.0; 3];
            };
            let d: [f32; 3] = std::array::from_fn(|j| to[j] - from[j]);
            let sight = [0.0, -2.0, -1.0];
            let n = [
                d[1] * sight[2] - d[2] * sight[1],
                d[2] * sight[0] - d[0] * sight[2],
                d[0] * sight[1] - d[1] * sight[0],
            ];
            let length = n.iter().map(|v| v * v).sum::<f32>().sqrt();
            if length < 1e-7 {
                [0.0; 3]
            } else {
                n.map(|v| v / length)
            }
        };
        std::array::from_fn(|k| {
            let n = across(k.min(DEMON_FORM_POINTS - 2));
            let p = points[k];
            let edge =
                |side: f32| std::array::from_fn(|j| p[j] + side * DEMON_FORM_RIBBON_HALF * n[j]);
            (edge(1.0), edge(-1.0))
        })
    }

    /// Its crest's square `k`: its half side `13·g·(1.5 + 0.5·sin(t + 0.8k))`, its turn
    /// `(k − 3)/17` about the world's upright, and its colour's share `0.2 + 0.3·(1 +
    /// sin(2.4t + 1.5k))` of its light's colour, added whole.
    pub fn square(&self, k: usize) -> (f32, f32, [f32; 4]) {
        let k = f32::from(u8::try_from(k).unwrap_or(0));
        let t = self.clock;
        let half = 13.0 * self.growth * (1.5 + 0.5 * (t + 0.8 * k).sin());
        let share = 0.2 + 0.3 * (1.0 + (2.4 * t + 1.5 * k).sin());
        let [r, g, b] = self.light();
        (
            half,
            (k - 3.0) / 17.0,
            [r * share, g * share, b * share, 1.0],
        )
    }
}

/// Where a cast's sight follows its caster (the FX event's bone, `+0x38`): the left hand's ring
/// finger (21), the right's (22), the root (0), or the feet (36, 37).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CastBone {
    Left,
    Right,
    Root,
    LeftFoot,
    RightFoot,
}

/// The sights a spell's cast makes (`0x51E110`, the jump table `0x521C34`): each at its bone, of
/// its style; the fireball's of the style 12 for an undead caster (`0x426A80`), else 9.
pub fn cast_sights(spell: u16, undead: bool) -> Vec<(CastBone, u8)> {
    use CastBone::{Left, Right, Root};
    let both = |style: u8| vec![(Left, style), (Right, style)];
    match spell {
        3 => both(3),
        5 => vec![(Left, if undead { 12 } else { 9 })],
        6 | 26 => vec![(Left, if spell == 6 { 0 } else { 1 })],
        11 => vec![(Right, 9)],
        13 => both(1),
        15 => vec![(Right, 6)],
        17 | 20 | 21 | 22 => vec![(Right, 8), (Left, 8)],
        18 => vec![(Right, 7)],
        23 | 43 => vec![(Left, 5)],
        24 => vec![(Left, 6)],
        29 => vec![(Left, 9)],
        35 | 41 => both(5),
        36 => both(10),
        37 => both(11),
        39 => vec![(Left, 2)],
        40 => vec![(Right, 4)],
        52 => both(12),
        60 => vec![(Left, 14), (Right, 14), (Root, 22)],
        61..=65 | 67 => both(14),
        66 => both(16),
        72 => vec![(Right, 24), (Left, 24)],
        _ => Vec::new(),
    }
}

/// The sights a Daemon's art makes as it starts (`0x51B46E`): 1101 and 1102 at both hands of the
/// styles 15 and 14, 1103 at the right of 21, and his forms 1097 to 1100 at both hands of 20, 18,
/// 17 and 19.
pub fn art_sights(art: u16) -> Vec<(CastBone, u8)> {
    let both = |style: u8| vec![(CastBone::Left, style), (CastBone::Right, style)];
    match art {
        1101 => both(15),
        1102 => both(14),
        1103 => vec![(CastBone::Right, 21)],
        1097 => both(20),
        1098 => both(18),
        1099 => both(17),
        1100 => both(19),
        _ => Vec::new(),
    }
}

/// The sights that a scripts' `Partikel` of `n0` −2 makes at its creature as its turn comes in a
/// queue (the step `0x59CE78`, its table `0x59F558` by `n1`, #1890): two objects 791 of one style,
/// at both hands for `n1` −1 to −8, the styles 0, 1, 2, 3, 5, 6, 7 and 8, at both feet for −10,
/// the style 8; none for −9 or another. The add-on's ritual of `magisches_ritual_beginnen` takes
/// −1, −5, −2, −6, −3 and −7 in turn, and its quest 55 −1.
pub fn ritual_sights(code: i32) -> Vec<(CastBone, u8)> {
    use CastBone::{Left, LeftFoot, Right, RightFoot};
    let style = match code {
        -1 => 0,
        -2 => 1,
        -3 => 2,
        -4 => 3,
        -5 => 5,
        -6 => 6,
        -7 => 7,
        -8 => 8,
        -10 => return vec![(LeftFoot, 8), (RightFoot, 8)],
        _ => return Vec::new(),
    };
    vec![(Left, style), (Right, style)]
}

/// The style of a creature's casts' sights: the blue glow 13, which the FX handler gives a
/// caster above the id 16 whose event's `+0x28` is not 1.0 (`0x5A3A4A`), as the spells' cast
/// writes the point's `x` alone (**seen** 2026-11-05: Anducar's demon's fire bolt's sights of the
/// style 13, its `+0xA9` 2).
pub const CREATURES_CAST_STYLE: u8 = 13;

/// A cast's sight's texture of its particles, by its style (`0x776CA0`).
pub fn cast_texture(style: u8) -> &'static str {
    match style {
        5..=8 | 9 | 12 | 24 => "PARTICLE_GLOW03",
        11 => "PARTICLE_SPARK08",
        16 => "PARTICLE_GLOW01",
        _ => "PARTICLE_SPARK06",
    }
}

/// How a cast's sight's particles are drawn by its style: added whole, but the style 16's dark
/// puffs, laid over by their alpha; turned (the style 11).
pub fn cast_blend(style: u8) -> (Blend, bool) {
    if style == 16 {
        (Blend::Over, false)
    } else {
        (Blend::Whole, style == 11)
    }
}

/// A spell's cast's sight in its caster's hands (791, `cParticleSystem_castSpell`, `0x7773D0`,
/// `0x776BB0`, `0x776CA0`): by its style, its particles left where they are born at its bone,
/// from its clock's first time to its second, on its caster's clip's rate, or a glow growing and
/// shrinking between them, or the style 22's twirl on the ground; it ends past its second time
/// with its last particle.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CastSight {
    pub system: System,
    pub style: u8,
    pub clock: f32,
    rate: f32,
    out: bool,
}

const CAST_SIGHT_COUNT: usize = 300;

impl CastSight {
    /// A sight of `style` on a clip of the rate `rate` (the caster's casts' speed over 100, 1 for
    /// the Daemon's arts).
    pub fn new(style: u8, rate: f32) -> Self {
        Self {
            system: System::new(CAST_SIGHT_COUNT),
            style,
            clock: 0.0,
            rate,
            out: false,
        }
    }

    /// Its clock's times, from which and to which it shows.
    pub fn times(&self) -> (f32, f32) {
        match self.style {
            0 => (1.0, 4.0),
            1 => (0.7, 2.3),
            2 => (0.5, 1.2),
            3 => (0.5, 2.0),
            4 => (0.3, 3.5),
            5 | 11 => (1.0, 2.9),
            6 => (0.7, 2.9),
            7 => (2.0, 3.5),
            8 | 24 => (4.2, 8.0),
            9 | 12 => (0.1, 1.0),
            10 => (0.5, 2.3),
            13 => (0.5, 2.5),
            14..=16 => (0.2, 1.7),
            17..=20 => (0.2, 2.8),
            21 => (0.7, 1.7),
            22 => (1.8, 10.0),
            _ => (0.0, 0.0),
        }
    }

    /// Its layer: the life's and the size's rates.
    fn layer(&self) -> Layer {
        let (life, size) = match self.style {
            0 | 1 => (-300.0, 2.0),
            2 => (-150.0, 0.0),
            3 => (-200.0, 0.0),
            4 => (-100.0, 0.0),
            5 => (-1.0, -20.0),
            6 => (-1.0, -4.0),
            7 | 8 | 24 => (-1.0, -6.0),
            9 | 12 => (-700.0, -16.0),
            11 => (-200.0, 0.0),
            14 | 15 => (-80.0, -7.0),
            16 => (-200.0, 10.0),
            17..=20 => (-60.0, -1.5),
            21 => (-200.0, -1.5),
            _ => (0.0, 0.0),
        };
        Layer {
            life,
            size,
            ..Layer::default()
        }
    }

    /// Its block, its interval at the detail 2 over its clock's rate.
    fn block(&self) -> Option<Block> {
        let turn = spread(std::f32::consts::PI, std::f32::consts::PI);
        let (buoyancy, size, angle, velocity, place, interval) = match self.style {
            0 | 1 => (
                spread(0.0, 0.0),
                spread(8.0, 0.0),
                spread(0.0, 0.0),
                5.0,
                2.0,
                0.02,
            ),
            2 | 3 => (
                spread(-10.0, 0.0),
                spread(4.0, 0.0),
                spread(0.0, 0.0),
                0.0,
                2.0,
                0.005,
            ),
            4 => (
                spread(0.0, 0.0),
                spread(2.5, 0.0),
                spread(0.0, 0.0),
                0.0,
                0.0,
                0.015,
            ),
            5 => (
                spread(0.0, 0.0),
                spread(8.0, 5.0),
                spread(0.0, 0.0),
                0.0,
                4.0,
                0.02,
            ),
            6 => (
                spread(-15.0, 2.0),
                spread(7.0, 5.0),
                spread(0.0, 0.0),
                0.0,
                3.0,
                0.035,
            ),
            7 => (
                spread(0.0, 0.0),
                spread(10.0, 5.0),
                spread(0.0, 0.0),
                0.0,
                3.0,
                0.1,
            ),
            8 | 24 => (
                spread(-30.0, 10.0),
                spread(6.0, 2.0),
                spread(0.0, 0.0),
                0.0,
                2.0,
                0.025,
            ),
            9 | 12 => (
                spread(0.0, 0.0),
                spread(10.0, 0.0),
                spread(0.0, 0.0),
                0.0,
                1.0,
                0.045,
            ),
            11 => (spread(0.0, 0.0), spread(10.0, 0.0), turn, 0.0, 3.0, 0.0666),
            14 => (spread(0.0, 0.0), spread(10.0, 3.0), turn, 0.0, 0.0, 0.01),
            15 => (spread(0.0, 0.0), spread(7.0, 2.0), turn, 0.0, 0.0, 0.01),
            16 => (
                spread(0.0, 0.0),
                spread(8.0, 0.0),
                spread(0.0, 0.0),
                0.0,
                0.0,
                0.017,
            ),
            17..=20 => (spread(-10.0, 2.0), spread(4.0, 2.0), turn, 0.0, 0.0, 0.01),
            21 => (spread(0.0, 0.0), spread(4.0, 2.0), turn, 0.0, 0.0, 0.01),
            _ => return None,
        };
        Some(Block {
            buoyancy,
            size,
            angle,
            velocity: spread([0.0; 3], [velocity; 3]),
            offset: spread([0.0; 3], [place; 3]),
            interval: interval / self.rate.max(0.01),
            ..Block::default()
        })
    }

    /// Its ramp, by its style.
    pub fn ramp(&self) -> Ramp {
        let entry = |f: fn(f32) -> [f32; 3]| {
            Ramp(std::array::from_fn(|i| {
                let i = f32::from(u8::try_from(i).unwrap_or(u8::MAX));
                let [r, g, b] = f(i);
                [r / 255.0, g / 255.0, b / 255.0, 1.0]
            }))
        };
        let keys = |start: [f32; 3], rest: &[([f32; 3], u16)]| {
            let [r, g, b] = start;
            let keys: Vec<([f32; 4], u16)> = rest
                .iter()
                .map(|&([r, g, b], n)| ([r, g, b, 1.0], n))
                .collect();
            Ramp::new([r, g, b, 1.0], &keys)
        };
        match self.style {
            0 => entry(|i| [i, (i / 2.0).floor(), i]),
            1 => entry(|i| [(i / 2.0).floor(), (i / 2.0).floor(), i]),
            2..=4 => entry(|i| [(i / 2.0).floor(), i, (i / 2.0).floor()]),
            11 => keys(
                [0.504, 0.996, 0.023],
                &[
                    ([0.414, 0.996, 0.039], 119),
                    ([0.992, 0.676, 0.0], 15),
                    ([0.133, 0.137, 0.094], 108),
                    ([0.973, 0.969, 0.938], 5),
                    ([0.992, 0.992, 0.988], 9),
                ],
            ),
            14 => keys(
                [0.996, 0.379, 0.008],
                &[
                    ([0.992, 0.516, 0.301], 76),
                    ([0.656, 0.387, 0.266], 66),
                    ([0.219, 0.215, 0.219], 114),
                ],
            ),
            15 => keys(
                [0.008, 0.996, 0.379],
                &[
                    ([0.301, 0.992, 0.516], 76),
                    ([0.266, 0.656, 0.387], 66),
                    ([0.219, 0.215, 0.219], 114),
                ],
            ),
            16 => Ramp::new(
                [0.0, 0.0, 0.0, 0.996],
                &[([0.0, 0.0, 0.0, 0.996], 80), ([0.0; 4], 176)],
            ),
            17..=21 => {
                let [r, g, b] = self.tint();
                Ramp::new(
                    [0.0, 0.0, 0.0, 1.0],
                    &[
                        ([r, g, b, 1.0], 10),
                        ([r, g, b, 1.0], 150),
                        ([0.0, 0.0, 0.0, 1.0], 96),
                    ],
                )
            }
            _ => Ramp::new([1.0; 4], &[([1.0; 4], 256)]),
        }
    }

    /// The styles 17 to 21's colour.
    fn tint(&self) -> [f32; 3] {
        match self.style {
            17 => [0.195, 0.977, 0.195],
            18 => [0.996, 0.430, 0.195],
            20 => [0.781, 0.781, 0.781],
            _ => [0.547, 0.547, 0.625],
        }
    }

    /// The styles 5 to 8 and 24's own colour and its spread, of 1, about which each particle's
    /// colour is rolled as it is made, each channel apart ([`rolled_colour`]).
    fn own(&self) -> Option<([f32; 3], [f32; 3])> {
        let of = |rgb: [u8; 3]| rgb.map(|c| f32::from(c) / 255.0);
        let (base, spread) = match self.style {
            5 => ([0x80; 3], [0x6F; 3]),
            6 => ([0x50, 0x50, 0xE0], [0x30, 0x30, 0x0F]),
            7 => ([0x50; 3], [0x30; 3]),
            8 | 24 => ([0x50, 0x50, 0x80], [0x10, 0x10, 0x30]),
            _ => return None,
        };
        Some((of(base), of(spread)))
    }

    /// A particle's colour by its style: the styles 5 to 8 and 24's own, rolled as it was made
    /// ([`CastSight::own`]), the styles 9 and 12's fixed, else its ramp's at its life.
    pub fn colour(&self, particle: &Particle, ramp: &Ramp) -> [f32; 4] {
        if self.own().is_some() {
            let [r, g, b] = particle.colour;
            return [r, g, b, particle.life / 255.0];
        }
        match self.style {
            9 => [1.0, 175.0 / 255.0, 47.0 / 255.0, particle.life / 255.0],
            12 => [
                143.0 / 255.0,
                252.0 / 255.0,
                244.0 / 255.0,
                particle.life / 255.0,
            ],
            _ => ramp.at(particle.life),
        }
    }

    /// A run of `dt` seconds (its clock on the clip's rate): from its first time its particles age,
    /// and to its second it makes them at its bone, gone from `from` to `to` in the models' frame.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        self.clock += dt * self.rate;
        let (first, second) = self.times();
        if self.clock < first {
            return;
        }
        let layers = [self.layer()];
        self.system.update(dt, &layers);
        if self.clock <= second
            && !self.out
            && let Some(block) = self.block()
        {
            let before = self.system.particles.len();
            self.system
                .emit_along(&[block], &layers, CAST_SIGHT_COUNT, (from, to), dt, dice);
            if let Some((base, spread)) = self.own() {
                for particle in self.system.particles.iter_mut().skip(before) {
                    particle.colour = rolled_colour(base, spread, dice);
                }
            }
        }
    }

    /// Its caster's end: it makes no more.
    pub fn end(&mut self) {
        self.out = true;
    }

    /// The style of its glow, where it has one: 7 of the styles 10 and 13, 8 of 17 to 21.
    pub fn glow_style(&self) -> Option<u8> {
        match self.style {
            10 | 13 => Some(7),
            17..=21 => Some(8),
            _ => None,
        }
    }

    /// Its glow's style, its half side and its colour, while it shows (`0x762E10`): the styles 10
    /// and 13 a glow of the style 7 of 35 and 40, green and blue, 17 to 21 a flare of the style 8
    /// of 15 in its colour, each `S·sin(π·(t − A)/(B − A))`.
    pub fn glow(&self) -> Option<(u8, f32, [f32; 4])> {
        let (first, second) = self.times();
        if self.clock <= first || self.clock >= second {
            return None;
        }
        let swell = (std::f32::consts::PI * (self.clock - first) / (second - first)).sin();
        let argb = |c: u32| {
            let [_, r, g, b] = c.to_be_bytes().map(|v| f32::from(v) / 255.0);
            [r, g, b, 1.0]
        };
        match self.style {
            10 => Some((7, 35.0 * swell, argb(0xFF80_FF80))),
            13 => Some((7, 40.0 * swell, argb(0xFF40_40FF))),
            17 => Some((8, 15.0 * swell, argb(0xFF14_FF14))),
            18 => Some((8, 15.0 * swell, argb(0xFFFF_8014))),
            19..=21 => Some((8, 15.0 * swell, argb(0xFF90_90A0))),
            _ => None,
        }
    }

    /// The style 22's two twirls on the ground while it shows: their half sides `80·(1 − f²)` and
    /// `70·(1 − f²)`, `f = (t − 1.8)/8.2`, turned by `−1.7·t` and `−1.3·t`, in `0xFF804122`.
    pub fn twirls(&self) -> Option<[(f32, f32); 2]> {
        let (first, second) = self.times();
        if self.style != 22 || self.clock <= first || self.clock >= second {
            return None;
        }
        let f = (self.clock - first) / (second - first);
        let shrink = 1.0 - f * f;
        Some([
            (80.0 * shrink, -1.7 * self.clock),
            (70.0 * shrink, -1.3 * self.clock),
        ])
    }

    /// Whether it ended: past its second time, and no particle alive.
    pub fn done(&self) -> bool {
        let (_, second) = self.times();
        (self.clock > second || self.out) && self.system.particles.is_empty()
    }
}

/// The homing fires' texture and particles (910 and 1164, `0x7A6A40`, `0x7BF690`).
pub const HOMING_FIRE_TEXTURE: &str = "PARTICLE_FIRE03";
const HOMING_FIRE_COUNT: usize = 300;

/// The two homing fires, of one code (`0x7A6AD0`, `0x7BF720`): the big demons' (910,
/// `FX_DAEMONFIRE`, of the spell 50) and Anducar's guards' (1164, `FX_ANDUCAR_GARDE`, of the
/// spell 70).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HomingKind {
    Demon,
    Guard,
}

/// A homing fire's flames (910 and 1164, `cParticleSystem_daemonfire` and
/// `cParticleSystem_anducar_garde`, their starts `0x7A6F50` and `0x7BFA90`, their run and draw
/// of one code; #1092): flames of [`HOMING_FIRE_TEXTURE`] at the fire, one every 0.006 s at the
/// detail 2, rising (the buoyancy −35 ± 34) and growing as they burn for 0.85 s, the demons' of
/// the size 12 ± 1.5 within 15 of it growing by 15 a second, the guards' of 6 ± 0.5 within 5
/// growing by 10, of the ramp [`HomingFlames::ramp`], turned at random, added by their alpha,
/// left in the world behind it as it flies; at its burst all its dead flames at once in a ball,
/// and none more; past its flight it makes no more and ends with its last.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HomingFlames {
    pub system: System,
    kind: HomingKind,
    out: bool,
    burst: bool,
    /// The renderer's wind, which its run copies into both its layers at each frame
    /// ([`renderer_wind`]).
    pub wind: [f32; 3],
}

impl HomingFlames {
    /// The flames of a fire of `kind` as it starts.
    pub fn new(kind: HomingKind) -> Self {
        Self {
            system: System::new(HOMING_FIRE_COUNT),
            kind,
            out: false,
            burst: false,
            wind: [0.0; 3],
        }
    }

    /// Its flames' layer: theirs as it burns, the burst's after it (its layers cleared and set
    /// anew at the burst).
    fn layer(&self) -> Layer {
        if self.burst {
            return Layer {
                life: -200.0,
                size: -15.0,
                wind: self.wind,
                ..Layer::default()
            };
        }
        Layer {
            life: -300.0,
            size: match self.kind {
                HomingKind::Demon => 15.0,
                HomingKind::Guard => 10.0,
            },
            wind: self.wind,
            ..Layer::default()
        }
    }

    fn block(&self) -> Block {
        let (size, offset) = match self.kind {
            HomingKind::Demon => (spread(12.0, 1.5), 15.0),
            HomingKind::Guard => (spread(6.0, 0.5), 5.0),
        };
        Block {
            buoyancy: spread(-35.0, 34.0),
            size,
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0; 3], [0.5; 3]),
            offset: spread([0.0; 3], [offset; 3]),
            interval: 0.006,
            ..Block::default()
        }
    }

    /// Its flames' ramp (`+0x20AC`): from nothing to a pale yellow at the alpha 0.352 over 5
    /// entries, to an orange red at 0.996 over 40, to a darker red at 0.898 over 29, to black at
    /// 0.547 over 85, to nothing over 97.
    pub fn ramp() -> Ramp {
        Ramp::new(
            [0.0; 4],
            &[
                ([0.996, 0.953, 0.516, 0.352], 5),
                ([0.996, 0.313, 0.156, 0.996], 40),
                ([0.910, 0.262, 0.078, 0.898], 29),
                ([0.0, 0.0, 0.0, 0.547], 85),
                ([0.0; 4], 97),
            ],
        )
    }

    /// A run of `dt` seconds, the fire gone from `from` to `to` in the models' frame: its flames
    /// age, and until it stops it leaves new ones along its way.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = [self.layer()];
        self.system.update(dt, &layers);
        if !self.out {
            self.system.emit_along(
                &[self.block()],
                &layers,
                HOMING_FIRE_COUNT,
                (from, to),
                dt,
                dice,
            );
        }
    }

    /// Its burst at `at` in the models' frame, its contact or a cell that stops it: all its dead
    /// flames at once, of the size 12 ± 1.5 within 15 of it, flying out at up to 25 along each
    /// axis, their life falling by 200 a second and their size by 15; then none more.
    pub fn burst(&mut self, at: [f32; 3], dice: &mut impl Dice) {
        self.out = true;
        let block = Block {
            size: spread(12.0, 1.5),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0; 3], [25.0; 3]),
            offset: spread(at, [15.0; 3]),
            ..Block::default()
        };
        self.burst = true;
        let room = HOMING_FIRE_COUNT.saturating_sub(self.system.particles.len());
        self.system.burst(&block, room, HOMING_FIRE_COUNT, dice);
    }

    /// Its flight's end: it makes no more.
    pub fn end(&mut self) {
        self.out = true;
    }

    /// Whether it ended: out and no flame alive.
    pub fn done(&self) -> bool {
        self.out && self.system.particles.is_empty()
    }
}

/// The demon fire's model, its lava's frames (`A_LAVA00` to `A_LAVA49`) and its rays' texture
/// (1015, `0x7B2B00`), and its particles.
pub const DEMON_FIRE_MODEL: &str = "SPHERE.GRN";
/// The sphere's radius in the models' frame, at its size 1.
pub const SPHERE_RADIUS: f32 = 20.0;
pub const LAVA_FRAMES: u8 = 50;
pub const DEMON_FIRE_RAYS: &str = "PARTICLE_LINE01";
const DEMON_FIRE_COUNT: usize = 500;

/// The name of the lava's frame `frame`, 0 to 49.
pub fn lava_frame_name(frame: u8) -> String {
    format!("A_LAVA{frame:02}")
}

/// The lava's frame at the clock `t` running at `rate` frames a second: `⌊fmod(rate·t, 49.5)⌋`, so
/// that its last frame shows half as long (`0x7B2DF0`, `0x7ADBC0`).
pub fn lava_frame(t: f32, rate: f32) -> u8 {
    let at = (rate * t).rem_euclid(49.5).floor();
    u8::try_from(crate::fight::truncated(f64::from(at))).unwrap_or(0)
}

/// The demon fire (1015, `FX_DEMONFIRE`, `cParticleSystem_demonfire`, its constructor
/// `0x7B2B00`, start `0x7B3110`, run `0x7B2CA0` and draw `0x7B2DF0`; #1092): a ball of lava
/// hanging `45 + 3 sin(1.17 t)` over its point, two spheres of [`DEMON_FIRE_MODEL`] in the lava's
/// frames at 70 a second, the inner lit and turning at a radian a second, the outer added over it
/// and turning at 1.2456, of the sizes `(0.3 + 0.05 sin t)·g` and `(0.35 + 0.05 sin t)·g`; and a
/// starburst of thin rays of [`DEMON_FIRE_RAYS`] about it, one every 0.004 s at the detail 2, of
/// the size 30 ± 7 falling by 25 a second, turned at random, within 1 of the ball's centre along
/// each axis, their life falling by 200 a second, of the ramp [`DemonFire::ramp`], added by their
/// alpha. Its growth `g` rises from 0 to 1 over 2 s, holds until it strikes no more, and falls to
/// 0 over 2 s more, when it ends; it makes rays until it strikes no more.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DemonFire {
    pub system: System,
    strikes: f32,
    lives: f32,
}

impl DemonFire {
    /// A fire that strikes until `strikes` seconds from its start and lives `lives`
    /// (`crate::spells::hellfire_times`).
    pub fn new((strikes, lives): (f32, f32)) -> Self {
        Self {
            system: System::new(DEMON_FIRE_COUNT),
            strikes,
            lives,
        }
    }

    fn layer() -> Layer {
        Layer {
            life: -200.0,
            size: -25.0,
            ..Layer::default()
        }
    }

    fn block(centre: [f32; 3]) -> Block {
        Block {
            size: spread(30.0, 7.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            offset: spread(centre, [1.0; 3]),
            interval: 0.004,
            ..Block::default()
        }
    }

    /// Its rays' ramp (`+0x20B0`): from nothing in an orange (0.922, 0.363, 0.035) to its full
    /// alpha over 76 entries, to a yellow (0.996, 0.617, 0.25) over 66, to nothing in a brown
    /// (0.566, 0.371, 0.184) over 114.
    pub fn ramp() -> Ramp {
        Ramp::new(
            [0.922, 0.363, 0.035, 0.0],
            &[
                ([0.922, 0.363, 0.035, 0.996], 76),
                ([0.996, 0.617, 0.25, 0.996], 66),
                ([0.566, 0.371, 0.184, 0.0], 114),
            ],
        )
    }

    /// A run of `dt` seconds (`0x7B2CA0`): its rays age, and while it strikes it makes new ones
    /// about its ball's centre.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if self.system.clock < self.strikes {
            let block = Self::block(self.centre());
            self.system.emit(&[block], &layers, DEMON_FIRE_COUNT, dice);
        }
    }

    /// Its ball's centre over its point, in the models' frame (`+0x250C`).
    pub fn centre(&self) -> [f32; 3] {
        [0.0, 0.0, 45.0 + 3.0 * (1.17 * self.system.clock).sin()]
    }

    /// Its growth `g` (`+0x20A8`).
    pub fn growth(&self) -> f32 {
        let t = self.system.clock;
        if t <= self.strikes {
            (t / 2.0).min(1.0)
        } else {
            (1.0 - (t - self.strikes) / 2.0).max(0.0)
        }
    }

    /// Its two spheres' sizes and turns about the vertical, the inner's and the outer's.
    pub fn spheres(&self) -> [(f32, f32); 2] {
        let (t, g) = (self.system.clock, self.growth());
        let pulse = 0.05 * t.sin();
        [((0.3 + pulse) * g, t), ((0.35 + pulse) * g, 1.2456 * t)]
    }

    /// Its lava's frame now.
    pub fn frame(&self) -> u8 {
        lava_frame(self.system.clock, 70.0)
    }

    /// Whether it ended.
    pub fn done(&self) -> bool {
        self.system.clock >= self.lives
    }
}

/// The hell disk's model, at its size (1005, `0x7AD8C0`, `0x7ADBC0`), and its particles.
pub const HELL_DISK_MODEL: &str = "HELL_DISK.GRN";
pub const HELL_DISK_SCALE: f32 = 0.08;
pub const HELL_DISK_GLOW: &str = "PARTICLE_GLOW03";
const HELL_DISK_COUNT: usize = 300;
/// The colour of its glow (`0x00B07151`).
pub const HELL_DISK_GLOW_COLOUR: [f32; 4] = [176.0 / 255.0, 113.0 / 255.0, 81.0 / 255.0, 1.0];

/// The hell disk (1005, `FX_HELLDISK`, `cParticleSystem_helldisk`, its constructor `0x7AD8C0`,
/// start `0x7AE040`, run `0x7ADB10` and draw `0x7ADBC0`; #1092): its model
/// [`HELL_DISK_MODEL`] at 0.08 of its size, its rings whirling in its clip's loop, in the lava's
/// frames at 100 a second and again added over itself half a frame on; a glow of
/// [`HELL_DISK_GLOW`] about it, of the half side `30 + 10·(1 + sin t)`, added whole in
/// [`HELL_DISK_GLOW_COLOUR`]; and a trail of glows behind it, one every 0.015 s at the detail 2,
/// of the size 10 falling by 4 a second, their life falling by 200 a second, of the ramp
/// [`HellDisk::ramp`], added by their alpha. Stopped past its seconds, it makes no more and ends
/// with its last glow, its model and its glow shown till then.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HellDisk {
    pub system: System,
    out: bool,
}

impl Default for HellDisk {
    fn default() -> Self {
        Self::new()
    }
}

impl HellDisk {
    /// A hell disk as it starts (`0x7AE040`).
    pub fn new() -> Self {
        Self {
            system: System::new(HELL_DISK_COUNT),
            out: false,
        }
    }

    fn layer() -> Layer {
        Layer {
            life: -200.0,
            size: -4.0,
            ..Layer::default()
        }
    }

    fn block() -> Block {
        Block {
            size: spread(10.0, 0.0),
            interval: 0.015,
            ..Block::default()
        }
    }

    /// Its trail's ramp (`+0x20B0`): (0.996, 0.391, 0.234) throughout, its alpha 0 for 20 entries,
    /// up to 0.781 over 30 and down to 0 over 206.
    pub fn ramp() -> Ramp {
        let [r, g, b] = [0.996, 0.391, 0.234];
        Ramp::new(
            [r, g, b, 0.0],
            &[
                ([r, g, b, 0.0], 20),
                ([r, g, b, 0.781], 30),
                ([r, g, b, 0.0], 206),
            ],
        )
    }

    /// A run of `dt` seconds, its place gone from `from` to `to` in the models' frame
    /// (`0x7ADB10`): its glows age, and until it stops it leaves new ones along its way.
    pub fn update(&mut self, dt: f32, (from, to): ([f32; 3], [f32; 3]), dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        if !self.out {
            self.system.emit_along(
                &[Self::block()],
                &layers,
                HELL_DISK_COUNT,
                (from, to),
                dt,
                dice,
            );
        }
    }

    /// Its stop past its seconds (`+0x20AC` 1): it makes no more glows.
    pub fn end(&mut self) {
        self.out = true;
    }

    /// Whether it ended: stopped and no glow alive.
    pub fn done(&self) -> bool {
        self.out && self.system.particles.is_empty()
    }

    /// The half side of its glow now.
    pub fn glow(&self) -> f32 {
        30.0 + 10.0 * (1.0 + self.system.clock.sin())
    }

    /// Its lava's frames now, its model's and its added copy's half a frame on (`0x7ADBC0`: the
    /// second `⌊fmod(100 t + 50, 49.5)⌋`).
    pub fn frames(&self) -> [u8; 2] {
        let t = self.system.clock;
        [lava_frame(t, 100.0), lava_frame(t + 0.5, 100.0)]
    }
}

/// The pentagram's textures, its glow's colour and half side, its sparks' colour and half side,
/// and its ring's radius (782, `0x7727E0`, `0x773020`).
pub const PENTAGRAM_GLOW: &str = "PARTICLE_GLOW03";
pub const PENTAGRAM_SPARK: &str = "PARTICLE_SPARK02";
pub const PENTAGRAM_PUFF: &str = "PARTICLE_CLOUD01";
pub const PENTAGRAM_GLOW_COLOUR: [f32; 4] = [96.0 / 255.0, 192.0 / 255.0, 207.0 / 255.0, 1.0];
pub const PENTAGRAM_GLOW_HALF: f32 = 70.0;
pub const PENTAGRAM_SPARK_COLOUR: [f32; 4] = [128.0 / 255.0, 240.0 / 255.0, 1.0, 96.0 / 255.0];
pub const PENTAGRAM_SPARK_HALF: f32 = 4.0;
const PENTAGRAM_RADIUS: f32 = 40.0;
const PENTAGRAM_COUNT: usize = 300;
/// The star's points by its turn, at the ring's radius: the pentagram `{5/2}` and back to the
/// first (`+0x2544`).
const STAR: [f32; 6] = [
    0.0,
    4.0 * std::f32::consts::PI / 5.0,
    8.0 * std::f32::consts::PI / 5.0,
    2.0 * std::f32::consts::PI / 5.0,
    6.0 * std::f32::consts::PI / 5.0,
    0.0,
];

/// How a [`PentagramKiller`] goes on: it draws itself over 2 s, it lies armed, it bursts (the
/// burst's clock), it fades out unburst, and it ends.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
enum Pentagram {
    Arming,
    Armed,
    Burst(f32),
    Expired,
    Done,
}

/// The point at the angle `angle` on a circle of `radius` in the models' frame, `(sin, cos)`.
fn on_circle(angle: f32, radius: f32) -> [f32; 3] {
    [radius * angle.sin(), radius * angle.cos(), 0.0]
}

/// The pentagram of the trap 1050 (782, `FX_PENTAGRAMMKILLER`,
/// `cParticleSystem_pentagrammKiller`, its constructor `0x7727E0`, start `0x773790`, run
/// `0x772C40` and draw `0x773020`; #1092): a glow of [`PENTAGRAM_GLOW`] flat on the ground, 140
/// across, in [`PENTAGRAM_GLOW_COLOUR`]; over its 2 s of arming a ring of radius 40 of twinkling
/// sparks of [`PENTAGRAM_SPARK`] draws itself about it and a five-pointed star of them fills in,
/// turning at a radian a second; armed, two comets of sparks chase about the ring against the
/// star; burst, the comets go, the ring and the star thin out over a second and a column of fire
/// puffs of [`PENTAGRAM_PUFF`] shoots up; expired, the ring and the star fade out over 2 s. Its
/// sparks lie anew at random each frame.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PentagramKiller {
    pub system: System,
    seconds: f32,
    turn: f32,
    fade: f32,
    stage: Pentagram,
}

impl PentagramKiller {
    /// A pentagram that stands armed until `seconds` from its start (`0x773790`).
    pub fn new(seconds: f32) -> Self {
        Self {
            system: System::new(PENTAGRAM_COUNT),
            seconds,
            turn: 0.0,
            fade: 0.0,
            stage: Pentagram::Arming,
        }
    }

    fn layer() -> Layer {
        Layer {
            life: -650.0,
            ..Layer::default()
        }
    }

    fn block() -> Block {
        Block {
            size: spread(30.0, 0.0),
            angle: spread(std::f32::consts::PI, std::f32::consts::PI),
            velocity: spread([0.0, 0.0, 350.0], [15.0, 15.0, 150.0]),
            offset: spread([0.0; 3], [10.0, 10.0, 0.0]),
            interval: 0.003,
            ..Block::default()
        }
    }

    /// Its puffs' ramp (`+0x20BC`): white, to (1, 0.5, 0.2) over 60 entries, to nothing in
    /// (1, 0.2, 0) over 196.
    pub fn ramp() -> Ramp {
        Ramp::new(
            [1.0; 4],
            &[([1.0, 0.5, 0.2, 1.0], 60), ([1.0, 0.2, 0.0, 0.0], 196)],
        )
    }

    /// A run of `dt` seconds (`0x772C40`), its object `gone`: it arms, and gone it bursts, or
    /// fades out past its seconds.
    pub fn update(&mut self, dt: f32, gone: bool, dice: &mut impl Dice) {
        self.system.clock += dt;
        let clock = self.system.clock;
        self.turn = (self.turn + dt).rem_euclid(std::f32::consts::TAU);
        let expired = clock >= self.seconds;
        self.stage = match self.stage {
            Pentagram::Arming if gone || expired => Pentagram::Expired,
            Pentagram::Arming => {
                self.fade = (self.fade + 0.5 * dt).min(1.0);
                if self.fade >= 1.0 {
                    Pentagram::Armed
                } else {
                    Pentagram::Arming
                }
            }
            Pentagram::Armed if expired => Pentagram::Expired,
            Pentagram::Armed if gone => Pentagram::Burst(0.0),
            Pentagram::Burst(b) => {
                let b = b + dt;
                let layers = [Self::layer()];
                self.system.clock -= dt;
                self.system.update(dt, &layers);
                if b <= 1.0 {
                    self.system
                        .emit(&[Self::block()], &layers, PENTAGRAM_COUNT, dice);
                }
                if b > 1.0 && self.system.particles.is_empty() {
                    Pentagram::Done
                } else {
                    Pentagram::Burst(b)
                }
            }
            Pentagram::Expired => {
                self.fade -= 0.5 * dt;
                if self.fade <= 0.0 {
                    Pentagram::Done
                } else {
                    Pentagram::Expired
                }
            }
            other => other,
        };
    }

    /// Whether it ended.
    pub fn done(&self) -> bool {
        self.stage == Pentagram::Done
    }

    /// Its ring's and star's radius, which shrinks as it bursts (`+0x20B4`).
    fn radius(&self) -> f32 {
        match self.stage {
            Pentagram::Burst(b) => ((1.0 - b) * PENTAGRAM_RADIUS).max(0.0),
            _ => PENTAGRAM_RADIUS,
        }
    }

    /// Its sparks now, each a point from its place in the models' frame, rolled anew by `dice`:
    /// `⌊4·f·r⌋` on its ring within the share `f` of its turn that its fade draws, its comets'
    /// 80 while armed, and `⌊2·f·r⌋` along each of its star's five sides, `r` its radius.
    pub fn sparks(&self, dice: &mut impl Dice) -> Vec<[f32; 3]> {
        if self.stage == Pentagram::Done {
            return Vec::new();
        }
        let (f, r) = (self.fade, self.radius());
        let whole = |n: f32| usize::try_from(crate::fight::truncated(f64::from(n))).unwrap_or(0);
        let mut sparks = Vec::new();
        for _ in 0..whole(4.0 * f * r) {
            let angle = share(dice) * f * std::f32::consts::TAU;
            sparks.push(on_circle(angle, PENTAGRAM_RADIUS));
        }
        if self.stage == Pentagram::Armed {
            let head = 1.0 - self.turn;
            for start in [head, head + std::f32::consts::PI] {
                for i in 0..whole(r) {
                    let i = f32::from(u16::try_from(i).unwrap_or(0));
                    let angle = (start + share(dice) * i / 30.0).rem_euclid(std::f32::consts::TAU);
                    sparks.push(on_circle(angle, PENTAGRAM_RADIUS));
                }
            }
        }
        let points = STAR.map(|angle| on_circle(self.turn + angle, PENTAGRAM_RADIUS));
        for side in points.windows(2) {
            let [from, to] = [side[0], side[1]];
            for _ in 0..whole(2.0 * f * r) {
                let along = share(dice);
                sparks.push([0, 1, 2].map(|k| from[k] + along * (to[k] - from[k])));
            }
        }
        sparks
    }
}

/// The confusion's textures, its circles' half sides and its helix's colour (871, `0x778E80`,
/// `0x779020`).
pub const CONFUSION_CIRCLE: &str = "FX_MAGICCIRCLE01";
pub const CONFUSION_SPINNER: &str = "FX_MAGICCIRCLE02";
pub const CONFUSION_HELIX: &str = "FX_HELIX01";
pub const CONFUSION_CIRCLE_HALF: f32 = 70.0;
pub const CONFUSION_SPINNER_HALF: f32 = 17.0;
pub const CONFUSION_HELIX_COLOUR: [f32; 3] = [13.0 / 255.0, 253.0 / 255.0, 228.0 / 255.0];
/// The confusion's helix's segments, its radius and half width, and its rise and turn a segment
/// (`+0x20AC`).
const CONFUSION_SEGMENTS: u8 = 50;
const CONFUSION_RADIUS: f32 = 30.0;
const CONFUSION_HALF: f32 = 2.0;
const CONFUSION_RISE: f32 = 0.5;
const CONFUSION_TURN: f32 = -0.3;

/// The confusion of the trap 1051 (871, `FX_CONFUSION`, `cParticleSystem_confusion`, its
/// constructor `0x778E80`, start `0x7792C0`, run `0x778F40` and draw `0x779020`; #1092): a rune
/// circle of [`CONFUSION_CIRCLE`] flat on the ground, 140 across, turning at a radian a second; a
/// small one of [`CONFUSION_SPINNER`] spinning at 5 against it, flying up from it ever faster to 100
/// high and starting again; and a screw-thread ribbon of [`CONFUSION_HELIX`] of 50 segments at
/// the radius 30, sliding up a screw line from a turn at random and fading in and out over each
/// 6.67 s; all added. It ends at once with its seconds.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ConfusionCircle {
    clock: f32,
    phase: f32,
    start: f32,
    rise: f32,
    alpha: f32,
}

impl ConfusionCircle {
    /// A confusion as it starts (`0x7792C0`), its helix's first turn rolled by `dice`.
    pub fn new(dice: &mut impl Dice) -> Self {
        Self {
            clock: 0.0,
            phase: 0.0,
            start: share(dice) * std::f32::consts::TAU,
            rise: 1.0,
            alpha: 0.0,
        }
    }

    /// A run of `dt` seconds (`0x778F40`): its helix's phase grows by 0.15 a second, at 1 back to
    /// 0 on a turn rolled anew, its alpha `⌊255·sin(π·phase)⌋`; its small circle's height grows
    /// by itself times the frame's time, back to 1 past 100.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        self.clock += dt;
        self.phase += 0.15 * dt;
        if self.phase >= 1.0 {
            self.phase = 0.0;
            self.start = share(dice) * std::f32::consts::TAU;
        } else {
            self.alpha = (255.0 * (std::f32::consts::PI * self.phase).sin()).floor() / 255.0;
        }
        self.rise += self.rise * dt;
        if self.rise > 100.0 {
            self.rise = 1.0;
        }
    }

    /// Its circles' turns now, the big one's and the small one's, and the small one's height.
    pub fn circles(&self) -> (f32, f32, f32) {
        (self.clock, -5.0 * self.clock, self.rise)
    }

    /// Its helix's alpha now.
    pub fn alpha(&self) -> f32 {
        self.alpha
    }

    /// Its helix's two ribbons from its place in the models' frame (`0x762C30`): the point `j`
    /// at `θ₀ − 0.3·(k + j)` and `0.5·(k + j)` high at the radius 30, `k = 100·phase`, a band 4
    /// across flat and one 4 high upright.
    pub fn helix(&self) -> [Ribbon; 2] {
        let k = 100.0 * self.phase;
        helix_ribbons(
            (CONFUSION_RISE * k, self.start + CONFUSION_TURN * k),
            (CONFUSION_RISE, CONFUSION_TURN),
            (CONFUSION_RADIUS, CONFUSION_HALF),
            CONFUSION_SEGMENTS,
        )
    }
}

/// The ground's poison's textures, its circle's half side and colour, its stain's half side
/// (792, `0x778760`, `0x778980`).
pub const POISON_STAIN: &str = "FX_GROUNDPOISON";
pub const POISON_SMOKE: &str = "PARTICLE_SMOKE03";
pub const POISON_CIRCLE: &str = "FX_MAGICCIRCLE03";
pub const POISON_CIRCLE_HALF: f32 = 65.0;
pub const POISON_CIRCLE_COLOUR: [f32; 4] = [160.0 / 255.0, 160.0 / 255.0, 160.0 / 255.0, 1.0];
pub const POISON_STAIN_HALF: f32 = 70.0;
const POISON_COUNT: usize = 200;

/// The ground's poison of the trap 1052 (792, `FX_GROUND_POISON`, `cParticleSystem_groundPoison`,
/// its constructor `0x778760`, start `0x778D10`, run `0x7788F0` and draw `0x778980`; #1092): a
/// green stain of [`POISON_STAIN`] laid flat on the ground by its alpha, 140 across; under a
/// player's trap a circle of [`POISON_CIRCLE`] turning at 0.2 radians a second, added in
/// [`POISON_CIRCLE_COLOUR`]; and puffs of green smoke of [`POISON_SMOKE`] rising from a square of
/// 30 about it, one every 0.04 s at the detail 2, of the size 18 falling by 2 a second, the
/// buoyancy −100 falling by 5 a second, a frame of its grid of 2 at random, their life falling by
/// 200 a second, of the ramp [`GroundPoison::ramp`], added. It ends at once with its seconds.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GroundPoison {
    pub system: System,
}

impl Default for GroundPoison {
    fn default() -> Self {
        Self::new()
    }
}

impl GroundPoison {
    /// A poison as it starts (`0x778D10`).
    pub fn new() -> Self {
        Self {
            system: System::new(POISON_COUNT),
        }
    }

    fn layer() -> Layer {
        Layer {
            buoyancy: -5.0,
            life: -200.0,
            size: -2.0,
            ..Layer::default()
        }
    }

    fn block() -> Block {
        Block {
            buoyancy: spread(-100.0, 0.0),
            size: spread(18.0, 0.0),
            offset: spread([0.0; 3], [15.0, 15.0, 0.0]),
            interval: 0.04,
            frames: 4,
            ..Block::default()
        }
    }

    /// Its smoke's ramp (`+0x20A8`): (0.5, 1, 0.5), to (0.2, 1, 0.2) over 128 entries, to black
    /// over 128, opaque.
    pub fn ramp() -> Ramp {
        Ramp::new(
            [0.5, 1.0, 0.5, 1.0],
            &[([0.2, 1.0, 0.2, 1.0], 128), ([0.0, 0.0, 0.0, 1.0], 128)],
        )
    }

    /// A run of `dt` seconds (`0x7788F0`): its puffs rise and age, and it makes new ones.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        let layers = [Self::layer()];
        self.system.update(dt, &layers);
        self.system
            .emit(&[Self::block()], &layers, POISON_COUNT, dice);
    }

    /// Its circle's turn now.
    pub fn turn(&self) -> f32 {
        0.2 * self.system.clock
    }
}

/// The big demons' death (919, `FX_BIG_DEMON_DEATH`, `cParticleSystem_bigdemondeath`, its
/// virtual table `0x898974`; the constructor `0x7A94F0`, the start `0x7A9D30`, the run `0x7A9610`,
/// the draw `0x7A97F0`; #2537): made once at a big demon's body (53, 94) at its first tick of
/// lying (`0x53FC5C`, the FX event `0x7F`). It grows over 2 s (`g` by 0.5 a second to 1), holds
/// until 15 s from its start, and fades by 0.3 a second to its end, its light `⌊200·g⌋`:
/// - a ball of 15 glows of style 5 (`PARTICLE_GLOW03`, added whole) of (40, 40, 56), its slices
///   at `(k − 7)/7` of its radius `R = (100 + 10 sin t)·g` along the models' `y`, each of a half
///   side `√(R² − h²)`, depth tested;
/// - ten rays of `FX_GHOST2` from its place, added whole, depth tested and not written: each
///   tilted from the upright by two turns of ±0.5 rad at random, its length `L` growing by 15 a
///   second from its growth's end (the first's from 0, the others' from −2 to −50, so that they
///   start in turn); its points `10·(L − 1.3 j)` along it, `j` of 0 to 8 while that is not below
///   0, each moved `cos((L − 1.3 j)/2)·L/2` along the models' `x`, so that it writhes; a ribbon
///   7 to either side of them facing the viewer (the normal `(0, 2, 1) × d`), its `v` `j/8`; while
///   it holds, a ray whose `L` passes `30 + 20·U` starts again from 0; the rays at a scale of
///   `1 + U` at random, the glows not.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DemonDeath {
    clock: f32,
    state: u8,
    growth: f32,
    scale: f32,
    rays: [([f32; 3], f32); DEMON_DEATH_RAYS],
}

/// The big demons' death's rays, their points at most, and their texture.
pub const DEMON_DEATH_RAYS: usize = 10;
const DEMON_DEATH_POINTS: u8 = 9;
pub const DEMON_DEATH_TEXTURE: &str = "FX_GHOST2";
/// Its ball's glows: their texture (the glows' style 5), their count and colour, added whole.
pub const DEMON_DEATH_GLOW: &str = "PARTICLE_GLOW03";
const DEMON_DEATH_SLICES: u8 = 15;
pub const DEMON_DEATH_GLOW_COLOUR: [f32; 4] = [40.0 / 255.0, 40.0 / 255.0, 56.0 / 255.0, 1.0];
/// Its Direct3D light's colour, the priority 2, while it lives (919's constructor; docs/re/
/// effects.md, "The systems' Direct3D lights", #3152).
pub const DEMON_DEATH_D3D: [f32; 3] = [0.8, 0.8, 1.0];
/// How long it holds from its start, and its light's radius at its whole growth.
const DEMON_DEATH_HOLDS: f32 = 15.0;
const DEMON_DEATH_LIGHT: f32 = 200.0;

/// A roll of `rand()/32767` on `dice`.
fn unit(dice: &mut impl Dice) -> f32 {
    f32::from(u16::try_from(dice.below(0x8000)).unwrap_or(0)) / 32_767.0
}

impl DemonDeath {
    /// Its start (`0x7A9D30`): each ray's direction and its first length, then its rays' scale,
    /// by `dice`.
    pub fn new(dice: &mut impl Dice) -> Self {
        let rays = std::array::from_fn(|k| {
            let (x, y, z) = (0.0_f32, 0.0_f32, 1.0_f32);
            let (sin, cos) = (unit(dice) - 0.5).sin_cos();
            let (y, z) = (z * sin + y * cos, z * cos - y * sin);
            let (sin, cos) = (unit(dice) - 0.5).sin_cos();
            let (x, z) = (x * cos - z * sin, z * cos + x * sin);
            let length = -2.0 - unit(dice) * 48.0;
            ([x, y, z], if k == 0 { 0.0 } else { length })
        });
        let scale = unit(dice) + 1.0;
        Self {
            clock: 0.0,
            state: 0,
            growth: 0.0,
            scale,
            rays,
        }
    }

    /// A run of `dt` seconds (`0x7A9610`): its growth, its hold and its fade; past its growth its
    /// rays grow, and while it holds one long enough starts again, by `dice`.
    pub fn update(&mut self, dt: f32, dice: &mut impl Dice) {
        match self.state {
            0 => {
                self.growth += 0.5 * dt;
                if self.growth >= 1.0 {
                    self.growth = 1.0;
                    self.state = 1;
                }
            }
            1 => {
                if self.clock > DEMON_DEATH_HOLDS {
                    self.state = 2;
                }
            }
            2 => {
                self.growth -= 0.3 * dt;
                if self.growth < 0.0 {
                    self.growth = 0.0;
                    self.state = 3;
                }
            }
            _ => {}
        }
        if self.state != 0 {
            let holds = self.state == 1;
            for (_, length) in &mut self.rays {
                *length += 15.0 * dt;
                if holds && unit(dice) * 20.0 + 30.0 < *length {
                    *length = 0.0;
                }
            }
        }
        self.clock += dt;
    }

    /// Whether it has faded away (its alive flag `+0x20A4` cleared).
    pub fn done(&self) -> bool {
        self.state == 3
    }

    /// Its light's radius (`+0x9C`, `⌊200·g⌋`).
    pub fn light(&self) -> f32 {
        (DEMON_DEATH_LIGHT * self.growth).floor()
    }

    /// Its ball's glows (`0x7A982B`–`0x7A98CA`): each one's offset from its place in the models'
    /// frame and its half side.
    pub fn glows(&self) -> Vec<([f32; 3], f32)> {
        let radius = (self.clock.sin() * 10.0 + 100.0) * self.growth;
        (0..DEMON_DEATH_SLICES)
            .map(|k| {
                let h = (f32::from(k) - 7.0) * radius / 7.0;
                ([0.0, h, 0.0], (radius * radius - h * h).max(0.0).sqrt())
            })
            .collect()
    }

    /// The ray `k`'s ribbon in the models' frame, its rays' scale applied (`0x7A9610`,
    /// `0x7A99B0`–`0x7A9B4E`): each of its points' two edges and its `v`; none while it is
    /// shorter than two points or the system still grows.
    pub fn ribbon(&self, k: usize) -> Vec<([[f32; 3]; 2], f32)> {
        let Some(&(dir, length)) = self.rays.get(k) else {
            return Vec::new();
        };
        if self.state == 0 {
            return Vec::new();
        }
        let points: Vec<[f32; 3]> = (0..DEMON_DEATH_POINTS)
            .map_while(|j| {
                let t = length - 1.3 * f32::from(j);
                (t >= 0.0).then(|| {
                    let [x, y, z] = dir.map(|c| c * t * 10.0);
                    [x + (t * 0.5).cos() * length * 0.5, y, z]
                })
            })
            .collect();
        if points.len() < 2 {
            return Vec::new();
        }
        let mut normal = [0.0_f32; 3];
        points
            .iter()
            .zip(0_u8..)
            .map(|(&at, j)| {
                // Toward the next point, the last keeping the one before's.
                if let Some(next) = points.get(usize::from(j) + 1) {
                    let d = [next[0] - at[0], next[1] - at[1], next[2] - at[2]];
                    let n = [-d[1] + 2.0 * d[2], d[0], -2.0 * d[0]];
                    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    normal = if length >= 1e-7 {
                        n.map(|c| c / length)
                    } else {
                        [0.0; 3]
                    };
                }
                let edge = |side: f32| {
                    std::array::from_fn(|c| (at[c] + normal[c] * 7.0 * side) * self.scale)
                };
                ([edge(1.0), edge(-1.0)], f32::from(j) * 0.125)
            })
            .collect()
    }
}

/// The big demon's illusion of side quest 402 (917, `FX_BIG_DEMON_ILLUSION`,
/// `cParticleSystem_big_demon_illusion`, its constructor `0x7A8550`, start `0x7A8A40`, run
/// `0x7A8780` and draw `0x7A87B0`; docs/re/effects.md, "The big demon's illusion"; #3059).
pub const BIG_DEMON_ILLUSION: u32 = 917;
/// Its model and the slot of the clip it plays once, `BDMN_CAST_MAGIC01`, and the texture it is
/// drawn in (`0x7A8550`).
pub const ILLUSION_MODEL: &str = "BIG_DEMON.GRN";
pub const ILLUSION_SLOT: u16 = 154;
pub const ILLUSION_TEXTURE: &str = "BIG_DEMON_TEX_FX";
/// The rate its clip plays at, Granny's parameter 2, without the game's speed (`0x7A8550`).
pub const ILLUSION_RATE: f32 = 0.5;
/// Its world light's radius (`+0x9C`, `0x7A8A40`), the same through its life.
pub const ILLUSION_LIGHT: f32 = 200.0;
/// Where its model's `x`, a creature's front, points in the models' frame: a turn of 5π/4 about
/// the upright, its matrix's rows taken as a row vector's (`0x653790`, probed at `0x7A8826`), so
/// that it faces the screen's left a little downward, as a creature of the heading 156° does
/// (seen).
pub const ILLUSION_FRONT: [f32; 3] = [
    -std::f32::consts::FRAC_1_SQRT_2,
    std::f32::consts::FRAC_1_SQRT_2,
    0.0,
];

/// The illusion's life, its clip's `length` played once at [`ILLUSION_RATE`]: the control's end
/// less its start (`0x7A8550`).
pub fn illusion_life(length: f32) -> f32 {
    length / ILLUSION_RATE
}

/// The illusion's grey at its clock `t` of its `life` (`0x7A87B0`): `⌊255·min(1, 3·sin(π·t/T))⌋`
/// of 255, so that it grows in over its first ninth and fades over its last; 0 past its life.
pub fn illusion_grey(t: f32, life: f32) -> f32 {
    if life <= 0.0 {
        return 0.0;
    }
    let grey = (3.0 * (std::f32::consts::PI * t / life).sin()).clamp(0.0, 1.0);
    (255.0 * grey).floor() / 255.0
}

/// A footprint's look by the ground's nature that a step lays it on (`0x639080`, `0x6392AE`;
/// docs/re/drawing.md, "The footprints"; #3066): the desert's print, the snow's, or the ripples
/// on either water; none on any other nature, the swamp's among them, whose texture no pak holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Print {
    Desert,
    Snow,
    Ripple,
}

impl Print {
    /// The print of the nature `nature` (the ground byte's high nibble, docs/02 §5.2): `DESERT`
    /// 1, `ARCTIC` 2, `WATERA` 9 and `WATERB` 10.
    pub fn of(nature: u8) -> Option<Self> {
        match nature {
            1 => Some(Self::Desert),
            2 => Some(Self::Snow),
            9 | 10 => Some(Self::Ripple),
            _ => None,
        }
    }

    /// How long it lies, in seconds: a print 500 of the original's frames, taken at 60 a second
    /// (docs/decisions/drawing.md, "Footprints stand 8.3 s of the game's time"); the ripples their five frames at
    /// [`RIPPLE_RATE`] (**hypothesis** that they end with their last frame).
    pub fn seconds(self) -> f32 {
        match self {
            Self::Desert | Self::Snow => 500.0 / 60.0,
            Self::Ripple => f32::from(RIPPLE_FRAMES) / RIPPLE_RATE,
        }
    }
}

/// The prints' textures and the ripples' five (the `A` series on both waters; `Sacred.exe` names
/// no `B` frame).
pub const PRINT_TEXTURES: [&str; 2] = ["FOOTSTEPDESERT", "FOOTSTEPSNOW"];
pub const RIPPLE_TEXTURES: [&str; 5] = [
    "footstepWaterA_01",
    "footstepWaterA_02",
    "footstepWaterA_03",
    "footstepWaterA_04",
    "footstepWaterA_05",
];
/// The ripples' frames and how many a second of the real clock they turn (`0x41EAF0`).
pub const RIPPLE_FRAMES: u8 = 5;
pub const RIPPLE_RATE: f32 = 7.0;
/// How many footprints lie at once, the oldest giving way (`+0x842C`).
pub const FOOTPRINTS: usize = 64;
/// A footprint's side and how far its middle lies ahead of its creature's place, in world units:
/// a square of 34 by 34 of the ground's screen units, 34 pixels across and 17 down at the zoom
/// 1, its middle 24 ahead (`0x41EC20`).
pub const FOOTPRINT_SIDE: f32 = 26.879_36;
pub const FOOTPRINT_AHEAD: f32 = 18.973_665;

/// Whether a creature of the `Creature.pak` class `class`, whose type's `items.pak` class byte is
/// `item_class`, lays footprints (`0x426480`): the class 4, the horses, always; else a type whose
/// byte lacks the bit `0x40` (the animals) and that is not of the class 11 (the ghosts).
pub fn lays_footprints(class: u8, item_class: u8) -> bool {
    class == 4 || (item_class & 0x40 == 0 && class != 11)
}

/// A footprint's forward axis and its right side on the ground for its creature's facing
/// `(dx, dy)` along the grid (`0x450680` taking the facing as a screen angle, laid as one on the
/// ground): `(3dx − dy, 3dy − dx)` and `(dx − 3dy, 3dx − dy)`, each a unit, which lean toward the
/// screen's level but along its four axes.
pub fn footprint_axes([dx, dy]: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
    let unit = |[x, y]: [f32; 2]| {
        let length = x.hypot(y);
        (length > 0.0).then(|| [x / length, y / length])
    };
    Some((
        unit([3.0 * dx - dy, 3.0 * dy - dx])?,
        unit([dx - 3.0 * dy, 3.0 * dx - dy])?,
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_heroic_courages_pulse_runs_out_across_its_rings_and_the_dagger_stares_rays_swell() {
        assert!(GladRings::new(1014, 40.0).is_none());
        let mut courage = GladRings::new(1015, 40.0).unwrap();
        let dim = [32.0 / 255.0, 32.0 / 255.0, 128.0 / 255.0, 1.0];
        // At the making the glow and the inner ring at the entry 0, dim, and each ring outside
        // 40 entries behind the one within it, back round the ramp: the second at 216, dim, the
        // third at 176, in the pulse's fall.
        let made = courage.courage().unwrap();
        assert_eq!([made[0], made[1], made[5]], [dim; 3]);
        assert_eq!(made[2], courage_entry(176));
        assert!(made[2][0] > dim[0]);
        assert!(courage.rays().is_empty());
        // At 1.28 s the inner ring and the glow at the pulse's peak, the second ring 0.4 s behind.
        assert!(courage.update(1.28));
        let colours = courage.courage().unwrap();
        let peak = [176.0 / 255.0, 176.0 / 255.0, 208.0 / 255.0, 1.0];
        assert_eq!((colours[0], colours[5]), (peak, peak));
        assert_eq!(colours[1], courage_entry(88));
        assert!(colours[1][0] > dim[0] && colours[1][0] < peak[0]);
        assert_eq!(colours[4], courage_entry(224));
        // A quarter of the way from the peak, cos π/4: (133, 133, 184), on either side of it.
        let quarter = [133.0 / 255.0, 133.0 / 255.0, 184.0 / 255.0, 1.0];
        assert_eq!([courage_entry(96), courage_entry(160)], [quarter; 2]);
        // At 1.0 s the inner ring at the entry 100, in the pulse's rise, the second at 60, dim.
        let mut early = GladRings::new(1015, 40.0).unwrap();
        early.update(1.0);
        let colours = early.courage().unwrap();
        assert_eq!(colours[1], dim);
        assert!(colours[0][0] > dim[0]);
        // The whole again every 2.56 s, and gone past its seconds.
        let mut again = GladRings::new(1015, 40.0).unwrap();
        again.update(2.56 + 1.28);
        assert_eq!(again.courage().unwrap()[0], peak);
        assert!(!courage.update(39.0));

        let mut stare = GladRings::new(1016, 40.0).unwrap();
        assert!(stare.courage().is_none());
        // At first the inner ring alone, at 0, black (`s` = sin π = 0).
        let rays = stare.rays();
        assert_eq!(rays.len(), 1);
        assert_eq!((rays[0].0, rays[0].1), (10.0, 50.0));
        assert!(rays[0].2[0] < 1e-6);
        // At 0.25 s all three, the first at 10 and brightest near there.
        stare.update(0.25);
        let rays = stare.rays();
        assert_eq!(rays.len(), 3);
        assert!((rays[0].0 - 20.0).abs() < 1e-4 && (rays[2].0 - 10.0).abs() < 1e-4);
        let s = (std::f32::consts::PI * 0.75_f32.powi(2)).sin();
        assert!((rays[0].2[0] - (128.0 * s).trunc() / 255.0).abs() < 1e-6);
        assert!((rays[0].2[1] - (96.0 * s).trunc() / 255.0).abs() < 1e-6);
        assert!((rays[0].2[2] - (32.0 * s).trunc() / 255.0).abs() < 1e-6);
        // Past 40 each goes back to 0; at 40 it stays.
        stare.update(0.8);
        assert!(stare.rays()[0].0 < 15.0);
        let mut whole = GladRings::new(1016, 40.0).unwrap();
        for _ in 0..4 {
            whole.update(0.25);
        }
        assert_eq!(whole.rays()[0].0, 50.0);
    }

    use super::*;

    #[test]
    fn a_footprint_lies_by_the_nature_and_the_type_and_turns_with_its_creature() {
        assert_eq!(Print::of(1), Some(Print::Desert));
        assert_eq!(Print::of(2), Some(Print::Snow));
        assert_eq!(Print::of(9), Some(Print::Ripple));
        assert_eq!(Print::of(10), Some(Print::Ripple));
        for nature in [0, 3, 4, 5, 6, 7, 8, 11, 15] {
            assert_eq!(Print::of(nature), None);
        }
        assert!((Print::Desert.seconds() - 8.333_333).abs() < 1e-4);
        assert!((Print::Ripple.seconds() - 5.0 / 7.0).abs() < 1e-6);
        // The horses lay them whatever their byte; the animals and the ghosts none.
        assert!(lays_footprints(4, 0x40));
        assert!(lays_footprints(0, 0));
        assert!(!lays_footprints(2, 0x40));
        assert!(!lays_footprints(11, 0));
        assert!(lays_footprints(10, 0x3F));
        // Along a grid axis the square leans toward the screen's level, 18.4°.
        let (forward, right) = footprint_axes([1.0, 0.0]).unwrap();
        let s10 = 10.0f32.sqrt();
        assert!((forward[0] - 3.0 / s10).abs() < 1e-6 && (forward[1] + 1.0 / s10).abs() < 1e-6);
        assert!((right[0] - 1.0 / s10).abs() < 1e-6 && (right[1] - 3.0 / s10).abs() < 1e-6);
        assert!((forward[0] * right[0] + forward[1] * right[1]).abs() < 1e-6);
        // Along a screen axis, the grid's diagonal, it does not.
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let (forward, _) = footprint_axes([half, half]).unwrap();
        assert!((forward[0] - half).abs() < 1e-6 && (forward[1] - half).abs() < 1e-6);
        assert_eq!(footprint_axes([0.0, 0.0]), None);
        // Askew: a facing of (0.6, 0.8) leans its axes (1.0, 1.8) and (−1.8, 1.0).
        let (forward, right) = footprint_axes([0.6, 0.8]).unwrap();
        let norm = 1.0f32.hypot(1.8);
        assert!((forward[0] - 1.0 / norm).abs() < 1e-6 && (forward[1] - 1.8 / norm).abs() < 1e-6);
        assert!((right[0] + 1.8 / norm).abs() < 1e-6 && (right[1] - 1.0 / norm).abs() < 1e-6);
        // 34 and 24 of the ground's screen units in world units.
        assert!((FOOTPRINT_SIDE - 34.0 * (5.0f32 / 8.0).sqrt()).abs() < 1e-3);
        assert!((FOOTPRINT_AHEAD - 24.0 * (5.0f32 / 8.0).sqrt()).abs() < 1e-3);
    }

    #[test]
    fn the_renderers_wind_turns_once_a_day_and_carries_a_layers_particles() {
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3);
        // 1.2 along the models' `x` at midnight, 0.7 along `y` at 6:00, 0.2 against `x` at noon
        // and 0.7 against `y` at 18:00.
        assert!(near(renderer_wind(0), [1.2, 0.0, 0.0]));
        assert!(near(renderer_wind(360), [0.0, 0.699_65, 0.0]));
        assert!(near(renderer_wind(720), [-0.200_7, 0.0, 0.0]));
        assert!(near(renderer_wind(1080), [0.0, -0.701_04, 0.0]));
        // At 3:00: θ = 0.78555, k = 2·(0.5 − 180/1439) + 0.2 = 0.94983.
        assert!(near(renderer_wind(180), [0.671_49, 0.671_80, 0.0]));
        // A layer blown keeps its rates and takes the wind.
        let layer = Layer {
            buoyancy: -35.0,
            life: -200.0,
            ..Layer::default()
        };
        let blown = layer.blown([1.2, 0.0, 0.0]);
        assert_eq!(blown.wind, [1.2, 0.0, 0.0]);
        assert_eq!(blown.blown([0.0; 3]), layer);
        // A rising smoke (the buoyancy −35) drifts against it: 42 units a second each second.
        let mut system = System::new(1);
        system.particles.push(Particle {
            place: [0.0; 3],
            velocity: [0.0; 3],
            buoyancy: -35.0,
            size: 1.0,
            life: 255.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        });
        system.update(1.0, &[blown]);
        let velocity = system.particles[0].velocity;
        assert!((velocity[0] + 42.0).abs() < 1e-3 && velocity[1].abs() < 1e-6);
    }

    #[test]
    fn the_illusion_grows_in_casts_and_fades_over_twice_its_clip() {
        // `BDMN_CAST_MAGIC01`'s 8.9667 s at half speed.
        let life = illusion_life(8.9667);
        assert!((life - 17.9334).abs() < 1e-3);
        assert_eq!(illusion_grey(0.0, life), 0.0);
        // A third of the sine at 0.108 of its life: full from about 1.94 s to its last 1.94 s.
        assert_eq!(illusion_grey(1.0, life), 133.0 / 255.0);
        assert_eq!(illusion_grey(2.0, life), 1.0);
        assert_eq!(illusion_grey(life / 2.0, life), 1.0);
        assert_eq!(illusion_grey(life - 2.0, life), 1.0);
        assert!(illusion_grey(life - 1.0, life) < 1.0);
        // Floored to a 255th: 3·sin of 0.01 of π is 0.0942, 24.02 of 255.
        assert_eq!(illusion_grey(0.01 * life, life), 24.0 / 255.0);
        assert_eq!(illusion_grey(life + 1.0, life), 0.0);
        assert_eq!(illusion_grey(1.0, 0.0), 0.0);
        // It faces the screen's left a little downward: the models' `−x` and `+y`.
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert_eq!(ILLUSION_FRONT, [-half, half, 0.0]);
    }

    /// Dice that roll `0` alone, or the highest roll of 0 to 0x7FFF.
    struct Ends(bool);

    impl Dice for Ends {
        fn below(&mut self, n: u32) -> u32 {
            if self.0 { n.saturating_sub(1) } else { 0 }
        }
    }

    #[test]
    fn a_particles_colour_rolls_each_byte_and_ors_it_into_the_word() {
        let byte = |b: f32| b / 255.0;
        let colour = |c: [f32; 3]| c.map(byte);
        // No spread: the colour itself, truncated to its bytes.
        let mut low = Ends(false);
        assert_eq!(
            rolled_colour(colour([100.0, 128.0, 240.0]), [0.0; 3], &mut low),
            colour([100.0, 128.0, 240.0])
        );
        // At the highest roll each byte its value plus its spread.
        let mut high = Ends(true);
        assert_eq!(
            rolled_colour(colour([128.0, 128.0, 240.0]), [byte(15.0); 3], &mut high),
            colour([143.0, 143.0, 255.0])
        );
        // A green above 255 sets the lowest bit of the red above it.
        assert_eq!(
            rolled_colour(
                colour([100.0, 250.0, 0.0]),
                [0.0, byte(16.0), 0.0],
                &mut high
            ),
            colour([101.0, 10.0, 0.0])
        );
        // A blue below 0 sets every byte above it.
        assert_eq!(
            rolled_colour(colour([10.0, 20.0, 0.0]), [0.0, 0.0, byte(16.0)], &mut low),
            colour([255.0, 255.0, 240.0])
        );
        // A block's spread of colour gives each particle its own.
        let block = Block {
            colour: spread(colour([128.0, 128.0, 240.0]), [byte(15.0); 3]),
            ..Block::default()
        };
        assert_eq!(
            born(&block, 0, &mut high).colour,
            colour([143.0, 143.0, 255.0])
        );
        assert_eq!(born(&Block::default(), 0, &mut high).colour, [1.0; 3]);
    }

    #[test]
    fn the_persistent_fx_types_are_the_set_ups_list() {
        let kept: Vec<u32> = (768..=1181).filter(|&kind| persistent(kind)).collect();
        let mut want = vec![768, 771, 787, 795, 802];
        want.extend(810..=813);
        want.extend(827..=830);
        want.extend([832, 833, 841, 853, 854, 876, 879, 881, 882]);
        want.extend(884..=886);
        want.extend([889, 890]);
        want.extend(894..=900);
        want.extend([904, 939, 1160, 1161]);
        want.extend(1175..=1181);
        assert_eq!(kept, want);
        // The temple door's spikes, the scripts' field and the butterflies are not.
        assert!(!persistent(1174) && !persistent(891) && !persistent(873));
    }

    #[test]
    fn a_bubble_prisons_cylinders_turn_and_its_last_rises_and_starts_again() {
        // Every roll the highest: each cylinder turned a whole turn, turning at 10, `3k` high; the
        // last turned anew, 0.02 high and turning at 11 (`0x79C860`, #2750).
        let mut dice = crate::spawning::Script::new(vec![32_767; 64]);
        let mut bubble = BubblePrison::new(&mut dice);
        assert_eq!(dice.taken(), 32);
        let tau = std::f32::consts::TAU;
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        for (k, (turn, height)) in (0_u8..).zip(bubble.cylinders()) {
            assert!(close(turn, tau), "{k}: {turn}");
            let high = if k == 9 { 0.02 } else { 3.0 * f32::from(k) };
            assert!(close(height, high), "{k}: {height}");
        }
        assert!(close(bubble.speeds[0], 10.0) && close(bubble.speeds[9], 11.0));
        // Half a second on: each turns by half its speed; the last rises to three times its
        // height and turns faster by 1.5 (`0x79C490`).
        bubble.update(0.5, &mut dice);
        let (turn, _) = bubble.cylinders().next().unwrap_or_default();
        assert!(close(turn, tau + 5.0));
        let (turn, height) = bubble.cylinders().last().unwrap_or_default();
        assert!(close(turn, tau + 5.5) && close(height, 0.06));
        assert!(close(bubble.speeds[9], 12.5));
        assert_eq!(dice.taken(), 32);
        // It rises past 150 and starts again, its rolls the highest: 0.03 high, a whole turn,
        // turning at 5; the others stand as they were.
        let rises = (1..=20).find(|_| {
            bubble.update(0.5, &mut dice);
            bubble.heights[9] < 0.05
        });
        assert_eq!(
            rises,
            Some(8),
            "0.06 times 3 a step passes 150 at the eighth"
        );
        assert!(close(bubble.heights[9], 0.03));
        assert!(close(bubble.turns[9], tau));
        assert!(close(bubble.speeds[9], 5.0));
        assert_eq!(dice.taken(), 35);
        assert!(close(bubble.heights[3], 9.0));
        // At 150 it rises on.
        bubble.heights[9] = 150.0;
        bubble.update(0.0, &mut dice);
        assert!(close(bubble.heights[9], 150.0));
        // Every roll the lowest: no turn, turning at 3 and the last at 1, on the ground.
        let mut low = crate::spawning::Script::new(vec![0; 32]);
        let bubble = BubblePrison::new(&mut low);
        assert!(
            bubble
                .cylinders()
                .all(|(turn, height)| turn == 0.0 && height < 0.03)
        );
        assert!(close(bubble.speeds[0], 3.0) && close(bubble.speeds[9], 1.0));
    }

    #[test]
    fn a_bubble_prisons_cylinder_stands_its_sides_about_its_place() {
        // Unturned, its first side runs from 35 along y to its next point a twelfth round, 40
        // high, the texture's foot at v 1 (`0x79C380`).
        let sides: Vec<BubbleSide> = BubblePrison::sides(0.0, 10.0).collect();
        assert_eq!(sides.len(), 12);
        let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3);
        let (corners, uvs) = sides[0];
        assert!(close(corners[0], [0.0, 35.0, 10.0]), "{corners:?}");
        assert!(close(corners[1], [17.5, 30.311, 10.0]), "{corners:?}");
        assert!(close(corners[2], [17.5, 30.311, 50.0]), "{corners:?}");
        assert!(close(corners[3], [0.0, 35.0, 50.0]), "{corners:?}");
        let twelfth = 1.0 / 12.0;
        assert_eq!(
            uvs,
            [[0.0, 1.0], [twelfth, 1.0], [twelfth, 0.0], [0.0, 0.0]]
        );
        // The last side closes the round at u 1.
        let (corners, uvs) = sides[11];
        assert!(close(corners[1], [0.0, 35.0, 10.0]), "{corners:?}");
        assert!((uvs[1][0] - 1.0).abs() < 1e-6);
        // Turned a quarter, its first point lies at −35 along x.
        let (corners, _) = BubblePrison::sides(std::f32::consts::FRAC_PI_2, 0.0)
            .next()
            .unwrap_or_default();
        assert!(close(corners[0], [-35.0, 0.0, 0.0]), "{corners:?}");
    }

    #[test]
    fn a_big_demons_death_grows_writhes_its_rays_and_fades() {
        let mut dice = Rng::of(0, 0, 9);
        let mut death = DemonDeath::new(&mut dice);
        // Its rays lean at most half a radian from the upright, the first starting at once.
        assert!(death.rays.iter().all(|(dir, _)| dir[2] > 0.75));
        assert_eq!(death.rays[0].1, 0.0);
        assert!(
            death.rays[1..]
                .iter()
                .all(|(_, l)| (-50.0..=-2.0).contains(l))
        );
        assert!((1.0..=2.0).contains(&death.scale));
        // No ray while it grows; its ball's middle slice its whole radius.
        for _ in 0..19 {
            death.update(0.1, &mut dice);
        }
        assert!(death.ribbon(0).is_empty());
        assert_eq!(death.light(), 190.0);
        death.update(0.1, &mut dice);
        death.update(0.1, &mut dice);
        assert_eq!(death.light(), 200.0);
        let glows = death.glows();
        assert_eq!(glows.len(), 15);
        let radius = death.clock.sin() * 10.0 + 100.0;
        assert!((glows[7].1 - radius).abs() < 1e-3 && glows[0].1.abs() < 1e-2);
        // The first ray reaches out once its length passes 1.3.
        for _ in 0..3 {
            death.update(0.1, &mut dice);
        }
        let ribbon = death.ribbon(0);
        assert!((2..=9).contains(&ribbon.len()), "{}", ribbon.len());
        assert_eq!(ribbon[1].1, 0.125);
        // It holds to 15 s and fades in 3.3 s more.
        for _ in 0..120 {
            death.update(0.1, &mut dice);
        }
        assert!(!death.done() && death.light() == 200.0);
        for _ in 0..50 {
            death.update(0.1, &mut dice);
        }
        assert!(death.done());
        assert_eq!(death.light(), 0.0);
    }
    use crate::spawning::Rng;

    #[test]
    fn a_strike_spills_its_classs_sparks_and_they_fall_and_go() {
        let mut dice = Rng::of(3, 4, 5);
        let mut burst = hit_sparks(Sparks::Sera, &mut dice);
        assert_eq!(burst.particles.len(), 151);
        assert_eq!(burst.texture, "PARTICLE_SPARK06");
        assert_eq!(
            hit_sparks(Sparks::Vamp, &mut dice).texture,
            "PARTICLE_GLOW07"
        );
        // Born blue (127, 127, 255), dying black.
        let born = burst.ramp.at(255.0);
        assert!((born[0] - 127.0 / 255.0).abs() < 1e-6 && (born[2] - 1.0).abs() < 1e-6);
        assert_eq!(burst.ramp.at(0.0), [0.0, 0.0, 0.0, 1.0]);
        let mut system = System::new(burst.particles.len());
        system.particles = std::mem::take(&mut burst.particles);
        let layers = [burst.layer];
        for _ in 0..20 {
            system.update(0.025, &layers);
        }
        // Half a second on, they have risen at most some 60 and come back down.
        assert!(system.particles.iter().all(|spark| spark.place[2] < 60.0));
        for _ in 0..40 {
            system.update(0.025, &layers);
        }
        assert!(system.particles.is_empty());
    }

    #[test]
    fn a_guns_fire_is_two_crossed_flames_along_its_shot() {
        let quads = gunfire_quads();
        // The narrow flames reach 12.5 ahead and 2.5 behind, the wide ones 25 and 5.
        let reach = |quad: &GunfireQuad| {
            let ys = quad.corners.map(|corner| corner[1]);
            (
                ys.iter().copied().fold(f32::MAX, f32::min),
                ys.iter().copied().fold(f32::MIN, f32::max),
            )
        };
        assert_eq!(reach(&quads[0]), (-2.5, 12.5));
        assert_eq!(reach(&quads[3]), (-5.0, 25.0));
        // The first and third lie flat, the second and fourth upright.
        assert!(quads[0].corners.iter().all(|corner| corner[2] == 0.0));
        assert!(quads[1].corners.iter().all(|corner| corner[0] == 0.0));
        // The flame's tip, the texture's top, lies ahead.
        assert_eq!(quads[2].uvs[2][1], 0.0);
        assert_eq!(quads[2].corners[2][1], 25.0);
        assert!((quads[0].colour[1] - 176.0 / 255.0).abs() < 1e-6);
        assert_eq!(gunfire_scale(Some(1855)), 2.0);
        assert_eq!(gunfire_scale(Some(1856)), 0.7);
        assert_eq!(gunfire_scale(Some(1857)), 1.4);
        assert_eq!(gunfire_scale(Some(1481)), 1.0);
        let mut dice = Rng::of(1, 7, 2);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..64 {
            seen.insert(gunfire_texture(&mut dice));
        }
        assert_eq!(seen.len(), 4);
    }

    #[test]
    fn a_shots_impact_sprays_red_along_the_shot_and_is_drawn_back() {
        let mut dice = Rng::of(5, 1, 9);
        let mut burst = shoot_impact([0.0, 2.0, 0.0], &mut dice);
        assert_eq!(burst.particles.len(), 200);
        assert_eq!(burst.texture, "particle_dots03");
        assert!(burst.tinted && burst.blend == Blend::Over);
        // Born opaque red, dying transparent.
        let born = burst.ramp.at(255.0);
        assert!((born[0] - 254.0 / 255.0).abs() < 1e-6 && born[3] == 1.0);
        assert!(burst.ramp.at(0.0)[3] < 0.01);
        let mean = burst.particles.iter().map(|p| p.velocity[1]).sum::<f32>() / 200.0;
        assert!((mean - 120.0).abs() < 10.0, "{mean}");
        let mut system = System::new(burst.particles.len());
        system.particles = std::mem::take(&mut burst.particles);
        let layers = [burst.layer];
        for _ in 0..10 {
            system.update_toward(0.025, &layers, [0.0; 3]);
        }
        // A quarter of a second on, the pull has slowed them along the shot.
        let mean = system.particles.iter().map(|p| p.velocity[1]).sum::<f32>()
            / f32::from(u16::try_from(system.particles.len()).unwrap_or(1));
        assert!(mean < 110.0, "{mean}");
        for _ in 0..20 {
            system.update_toward(0.025, &layers, [0.0; 3]);
        }
        assert!(system.particles.is_empty());
    }

    #[test]
    fn a_goblin_balls_hit_cracks_for_two_seconds_and_a_miss_summons_once() {
        let mut dice = Rng::of(4, 2, 7);
        let mut hit = GoblinImpact::new(GoblinLanding::Hit);
        let mut most = 0;
        for _ in 0..39 {
            hit.update(0.05, &mut dice);
            most = most.max(hit.system.particles.len());
            assert!(!hit.done());
        }
        // A hundred a second living about a second.
        assert!((90..=105).contains(&most), "{most}");
        assert!(hit.system.particles.iter().all(|p| p.frame < 4));
        hit.update(0.05, &mut dice);
        assert!(hit.done());
        // Its cracks show over the first tenth of their life.
        assert_eq!(hit.ramp().at(255.0)[3], 0.0);
        assert_eq!(hit.ramp().at(245.0)[3], 1.0);
        assert_eq!(hit.ramp().at(200.0)[3], 0.0);

        assert_eq!(GoblinLanding::missed_by(127), GoblinLanding::Summons(1));
        assert_eq!(GoblinLanding::missed_by(143).summoned(), Some(142));
        assert_eq!(GoblinLanding::missed_by(144).summoned(), Some(145));
        assert_eq!(GoblinLanding::missed_by(127).summoned(), Some(76));
        // The god's child takes its wand, the others nothing.
        assert_eq!(GoblinLanding::summoned_wand(145), Some(1850));
        assert_eq!(GoblinLanding::summoned_wand(76), None);
        // Its creature comes as its turn passes π, some 0.31 s on.
        assert!((GOBLIN_SUMMONS - 0.314).abs() < 0.001);
        let mut miss = GoblinImpact::new(GoblinLanding::missed_by(127));
        for _ in 0..100 {
            miss.update(0.01, &mut dice);
        }
        assert!(!miss.done());
        // The streaks ring the circle of 15 about its place.
        let far = miss
            .system
            .particles
            .iter()
            .map(|p| p.place[0].hypot(p.place[1]))
            .fold(0.0_f32, f32::max);
        assert!((far - 15.0).abs() < 0.01, "{far}");
        for _ in 0..300 {
            miss.update(0.01, &mut dice);
        }
        assert!(miss.done());
        // The god's and the undead goblin mage's misses make no streaks.
        let mut quiet = GoblinImpact::new(GoblinLanding::missed_by(144));
        for _ in 0..70 {
            quiet.update(0.01, &mut dice);
        }
        assert!(quiet.system.particles.is_empty() && quiet.done());
    }

    #[test]
    fn the_vampiresss_claws_glow_for_their_arts_time_and_her_bats_runes_fade() {
        assert_eq!(vamp_red().at(255.0), [1.0, 63.0 / 255.0, 63.0 / 255.0, 1.0]);
        assert_eq!(vamp_red().at(0.0), [0.0, 0.0, 0.0, 1.0]);
        assert!(VampClaw::new(1073).is_none());
        let mut dice = Rng::of(2, 9, 4);
        let mut claw = VampClaw::new(1039).unwrap_or_else(|| unreachable!());
        let mut most = 0;
        for step in 0..120 {
            let x = f32::from(u8::try_from(step).unwrap_or(0));
            claw.update(0.01, ([x, 0.0, 50.0], [x + 1.0, 0.0, 50.0]), &mut dice);
            most = most.max(claw.system.particles.len());
            if claw.done() {
                // Its 0.7 s and the 0.3 s its last glow lives.
                assert!((97..=103).contains(&step), "{step}");
                break;
            }
        }
        assert!((28..=31).contains(&most), "{most}");
        assert!(claw.done());

        let mut bats = VampBats::new(&mut dice);
        assert_eq!(bats.system.particles.len(), 10);
        let runes = bats.runes();
        assert_eq!(runes.map(|rune| rune.half), [18.0, 30.0, 18.0, 30.0]);
        for _ in 0..50 {
            bats.update(0.01);
        }
        let runes = bats.runes();
        assert!((runes[0].turn - 1.0).abs() < 1e-4 && (runes[1].turn + 1.0).abs() < 1e-4);
        assert!((runes[0].colour[3] - 0.625).abs() < 1e-4);
        assert!((runes[2].colour[0] - 0.625).abs() < 1e-4 && runes[2].colour[3] == 1.0);
        // The sparks die about 1 s on, the runes cut off before they fade.
        for _ in 0..55 {
            bats.update(0.01);
        }
        assert!(bats.done());
    }

    #[test]
    fn the_vampiresss_change_trails_its_ribbons_along_the_bones_way_till_its_clip_ends() {
        let mut dice = Rng::of(8, 3, 1);
        let ribbon = VampRibbon::new(VAMP_RIBBON_ANGLES[1], 1.0);
        let turned = ribbon.turned([10.0, 0.0, 5.0]);
        assert!(turned[0].abs() < 1e-5 && (turned[1] - 10.0).abs() < 1e-5 && turned[2] == 5.0);
        let mut ribbon = VampRibbon::new(0.0, 1.0);
        let mut frames = std::collections::HashSet::new();
        for step in 0..100_u8 {
            let x = f32::from(step);
            ribbon.update(0.01, ([x, 0.0, 100.0], [x + 1.0, 0.0, 100.0]), &mut dice);
            assert!(ribbon.heads());
            for particle in &ribbon.system.particles {
                frames.insert(particle.frame);
            }
        }
        // A hundred a second, of the three blocks' frames, along the way.
        assert!(
            ribbon.system.particles.len() > 80,
            "{}",
            ribbon.system.particles.len()
        );
        assert_eq!(frames.len(), 3);
        let far = ribbon
            .system
            .particles
            .iter()
            .map(|p| p.place[0])
            .fold(0.0_f32, f32::max);
        assert!(far > 90.0, "{far}");
        for _ in 0..200 {
            ribbon.update(0.01, ([100.0, 0.0, 100.0], [100.0, 0.0, 100.0]), &mut dice);
        }
        assert!(!ribbon.heads() && ribbon.done());
        // Born magenta, orange later, nothing at the last.
        let [first, _, third] = VampRibbon::ramps();
        assert_eq!(first.at(255.0), [0.996_09, 0.0, 0.277_34, 1.0]);
        assert!(first.at(100.0)[1] > 0.6);
        assert_eq!(first.at(0.0), [0.0; 4]);
        assert!(third.at(110.0)[1] > 0.9);
    }

    #[test]
    fn a_sparks_trail_runs_back_along_its_fall() {
        let layer = VampBats::layer();
        let old = Particle {
            place: [0.0, 0.0, 50.0],
            velocity: [0.0, 0.0, -30.0],
            buoyancy: 180.0,
            size: 4.0,
            life: 100.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        };
        let trail = spark_trail(&old, &layer);
        assert_eq!(trail.len(), 21);
        assert!((trail[0].1 - 0.63).abs() < 1e-6);
        // Back in time it was higher, and rising faster before.
        assert!(trail[0].0[2] > 50.0 && trail[20].0[2] > trail[10].0[2]);
        // A spark born a twentieth of a second ago has a shorter trail.
        let young = Particle {
            life: 255.0 - 250.0 * 0.05,
            ..old
        };
        assert_eq!(spark_trail(&young, &layer).len(), 5);
    }

    #[test]
    fn a_plant_cage_runs_from_the_neck_to_its_base_and_grows_from_the_ground() {
        let mut dice = Rng::of(6, 6, 2);
        let mut cage = PlantCage::new(1.0, false, &mut dice);
        assert_eq!(cage.colour, PLANT_BLUE);
        assert!(cage.base.iter().all(|v| v.abs() <= 50.0) && cage.base[2] == 0.0);
        let to_base = [20.0, -10.0, -90.0];
        // At its start nothing shows; a twentieth of a second on, the ground's end alone.
        assert!(cage.dots(to_base).is_empty());
        for _ in 0..2 {
            cage.update(0.025);
        }
        assert!(!cage.grown());
        let dots = cage.dots(to_base);
        assert!(!dots.is_empty());
        assert!(
            dots.iter().all(|(at, _)| at[2] < -40.0),
            "the ground's end first"
        );
        for _ in 0..30 {
            cage.update(0.025);
        }
        // Grown: from the neck to the base, thin at the neck and thick at the ground.
        assert!(cage.grown());
        let dots = cage.dots(to_base);
        let (first, last) = (dots[0], dots[dots.len() - 1]);
        assert!(first.0.iter().all(|v| v.abs() < 1e-4) && (first.1 - 1.0).abs() < 1e-4);
        let near = dots
            .iter()
            .filter(|(at, _)| (at[0] - 20.0).abs() < 1.0 && (at[2] + 90.0).abs() < 1.0)
            .count();
        assert!(near > 0, "{last:?}");
        assert!((cage.glow() - 20.0).abs() < 1e-4);
        // It stands its second and sinks in 0.667 s.
        for _ in 0..40 {
            cage.update(0.025);
        }
        assert!(!cage.done());
        for _ in 0..30 {
            cage.update(0.025);
        }
        assert!(cage.done() && cage.grown());
    }

    #[test]
    fn a_summoning_swells_and_bolts_as_its_creature_comes_and_ends_at_pi() {
        assert_eq!(summon_colour(5), [64.0 / 255.0, 1.0, 64.0 / 255.0]);
        assert_eq!(summon_colour(6), summon_colour(7));
        assert_eq!(summon_colour(127), [231.0 / 255.0, 73.0 / 255.0, 1.0]);
        let mut dice = Rng::of(7, 1, 3);
        let mut summon = BigSummon::new(summon_colour(5), true, &mut dice);
        assert_eq!(summon.runes()[0].colour[3], 0.0);
        let mut bolted = Vec::new();
        let mut widest = 0.0_f32;
        for step in 0..400_u16 {
            summon.update(0.01);
            if summon.bolts_show() {
                bolted.push(step);
            }
            for (corners, _) in summon.triangles() {
                widest = widest.max(
                    corners[1][0]
                        .hypot(corners[1][1])
                        .hypot(corners[1][2] - 20.0),
                );
            }
            if summon.done() {
                // Its phase past 2π, 3.14 s on.
                assert!((312..=315).contains(&step), "{step}");
                break;
            }
        }
        assert!(summon.done());
        // The bolts from 1.45 to 1.7 s, the orbits out to 160.
        assert!(
            bolted.first().is_some_and(|&s| (143..=146).contains(&s)),
            "{bolted:?}"
        );
        assert!(
            bolted.last().is_some_and(|&s| (168..=170).contains(&s)),
            "{bolted:?}"
        );
        assert!(widest > 155.0 && widest <= 160.0, "{widest}");
        assert_eq!(summon.triangles().len(), 10);
        assert_eq!(summon.bolts(&mut dice).len(), 10);
        // A creature's has no runes.
        assert!(
            BigSummon::new(summon_colour(127), false, &mut dice)
                .runes()
                .is_empty()
        );
        // A frame longer than a second is skipped.
        let mut stalled = BigSummon::new(summon_colour(6), true, &mut dice);
        stalled.update(1.5);
        assert_eq!(stalled.clock, 0.0);
    }

    #[test]
    fn a_healing_rises_from_a_ring_about_its_creature_and_ends_in_two_and_a_half_seconds() {
        let mut dice = Rng::of(9, 2, 4);
        let mut sight = HealingSight::new(&mut dice);
        assert_eq!(sight.system.particles.len(), 400);
        assert!(sight.system.particles.iter().all(|p| {
            (p.place[0].hypot(p.place[1]) - 20.0).abs() < 1e-3 && p.buoyancy <= -10.0
        }));
        for _ in 0..100 {
            sight.update(0.02);
        }
        // Two seconds on, risen and shrunk.
        assert!(
            sight
                .system
                .particles
                .iter()
                .all(|p| p.place[2] > 20.0 && p.size < 5.0)
        );
        for _ in 0..30 {
            sight.update(0.02);
        }
        assert!(sight.done());
        assert_eq!(
            healing_corners(true)[1],
            [1.0, 127.0 / 255.0, 127.0 / 255.0, 1.0]
        );
        assert_eq!(
            healing_corners(false)[0],
            [128.0 / 255.0, 128.0 / 255.0, 1.0, 1.0]
        );
        assert_eq!(ball_heal_level(3), 1);
        assert_eq!(ball_heal_level(22), 5);
    }

    #[test]
    fn the_dwarfs_flamethrower_streams_its_flames_then_smokes_and_his_cannon_flashes() {
        let mut dice = Rng::of(5, 8, 1);
        let along = [1.0, 0.0, 0.0];
        let muzzle = ([0.0, 0.0, 60.0], [0.0, 0.0, 60.0]);
        let mut flamer = DwarfFireSight::new(DwarfFire::Flamer, 1.2);
        let mut steps = 0_u32;
        let mut most = 0;
        while !flamer.done() && steps < 1000 {
            flamer.update(0.02, (muzzle, along), &mut dice);
            most = most.max(flamer.system.particles.len());
            steps += 1;
            if steps == 50 {
                // A second on, its flames run along the muzzle's axis, 200 a second.
                let far = flamer
                    .system
                    .particles
                    .iter()
                    .map(|p| p.place[0])
                    .fold(0.0_f32, f32::max);
                assert!(far > 150.0 && far < 230.0, "{far}");
                assert!(flamer.lit());
            }
        }
        // About 333 a second living a second; its smoke till 6.25/1.2 s and its last puff.
        assert!((300..=360).contains(&most), "{most}");
        assert!(flamer.done() && !flamer.lit());
        let seconds = f32::from(u16::try_from(steps).unwrap_or(0)) * 0.02;
        assert!((6.2..=6.6).contains(&seconds), "{seconds}");
        let mut shot = DwarfFireSight::new(DwarfFire::Shoot, 1.2);
        let mut layers = std::collections::HashSet::new();
        for _ in 0..8 {
            shot.update(0.02, (muzzle, along), &mut dice);
            for particle in &shot.system.particles {
                layers.insert(particle.layer);
            }
        }
        assert!(!shot.lit());
        assert_eq!(layers.len(), 4);
        // Its streaks shoot 1500 a second along the shot.
        assert!(
            shot.system
                .particles
                .iter()
                .any(|p| p.layer == 3 && p.place[0] > 50.0)
        );
        while !shot.done() {
            shot.update(0.05, (muzzle, along), &mut dice);
        }
        assert!(shot.system.particles.is_empty());
        assert_eq!(DwarfFireSight::new(DwarfFire::Grenade, 2.0).until, 0.15);
    }

    #[test]
    fn the_arts_streak_their_weapons_by_their_executors() {
        // The Gladiator's one hand, the others' both.
        assert_eq!(streak_hands(2, 1003), Some(StreakHands::One));
        assert_eq!(streak_hands(4, 1065), Some(StreakHands::Both));
        assert_eq!(streak_hands(4, 1067), Some(StreakHands::Both));
        assert_eq!(streak_hands(2, 1059), Some(StreakHands::One));
        assert_eq!(streak_hands(1, 1003), Some(StreakHands::Both));
        assert_eq!(streak_hands(1, 1071), Some(StreakHands::Both));
        for (executor, art) in [
            (1, 1013),
            (1, 1017),
            (1, 1020),
            (1, 1054),
            (1, 1069),
            (2, 1013),
            (2, 1054),
            (2, 1057),
            (3, 1000),
            (3, 1002),
            (5, 1061),
            (5, 1063),
            (6, 1073),
            (7, 1075),
            (8, 1078),
            (8, 1080),
            (9, 1091),
            (9, 1092),
        ] {
            assert!(streak_hands(executor, art).is_some(), "{executor} {art}");
        }
        // The kicks, the Seraphim's casts, the Gladiator's others, the Dark Elf's others, another
        // type.
        for (executor, art) in [
            (1, 1072),
            (2, 1060),
            (1, 1018),
            (1, 1019),
            (1, 1021),
            (2, 1010),
            (2, 1016),
            (1, 1057),
            (5, 1060),
            (5, 1064),
            (6, 1076),
            (8, 1081),
            (9, 1090),
            (9, 1093),
            (3, 1003),
            (4, 1064),
            (4, 1068),
            (4, 1042),
            (4, 1003),
            (0, 1003),
        ] {
            assert_eq!(streak_hands(executor, art), None, "{executor} {art}");
        }
        assert!(streaks_on(5) && streaks_on(33));
        assert!(!streaks_on(13) && !streaks_on(6) && !streaks_on(0));
    }

    #[test]
    fn a_streaks_colour_is_its_class_and_a_creature_gladiators_its_weapons() {
        let blue = [128.0 / 255.0, 128.0 / 255.0, 1.0];
        let green = [128.0 / 255.0, 1.0, 128.0 / 255.0];
        let red = [1.0, 128.0 / 255.0, 128.0 / 255.0];
        let grey = [128.0 / 255.0; 3];
        assert_eq!(streak_colour(1, true, [0.0; 4]), blue);
        assert_eq!(streak_colour(2, true, [9.0, 0.0, 0.0, 5.0]), blue);
        assert_eq!(streak_colour(5, false, [0.0; 4]), green);
        assert_eq!(streak_colour(4, true, [0.0; 4]), [1.0, 1.0, 128.0 / 255.0]);
        assert_eq!(streak_colour(6, true, [0.0; 4]), red);
        assert_eq!(streak_colour(7, false, [0.0; 4]), red);
        assert_eq!(streak_colour(8, false, [0.0, 0.0, 0.0, 9.0]), blue);
        // A creature Gladiator's: poison, else magic, else fire, else grey.
        assert_eq!(streak_colour(2, false, [9.0, 1.0, 1.0, 1.0]), green);
        assert_eq!(
            streak_colour(2, false, [9.0, 1.0, 1.0, 0.0]),
            [64.0 / 255.0, 64.0 / 255.0, 1.0]
        );
        assert_eq!(streak_colour(2, false, [9.0, 1.0, 0.0, 0.0]), red);
        assert_eq!(streak_colour(2, false, [9.0, 0.0, 0.0, 0.0]), grey);
    }

    #[test]
    fn a_streak_lays_a_pair_a_frame_for_its_seconds_and_each_fades_in_a_quarter_second() {
        let mut streak = WeaponStreak::new(0.09, [1.0; 3]);
        let at = |x: f32| [[x, 0.0, 0.0], [x, 0.0, 50.0]];
        for k in 0..6_u8 {
            streak.update(0.02, Some(at(f32::from(k))));
        }
        // Five frames within its 0.09 s, then none.
        let quads = streak.quads();
        assert_eq!(quads.len(), 4);
        let StreakQuad {
            corners,
            uvs,
            alphas,
        } = quads[0];
        assert_eq!(
            corners,
            [
                [4.0, 0.0, 0.0],
                [4.0, 0.0, 50.0],
                [3.0, 0.0, 50.0],
                [3.0, 0.0, 0.0]
            ]
        );
        assert_eq!(uvs, [[1.0, 0.0], [0.0, 0.0], [0.0, 0.0], [1.0, 0.0]]);
        // The newest born 0.02 s ago at 255, aged 20; the one before 40.
        assert_eq!(
            alphas,
            [235.0 / 255.0, 235.0 / 255.0, 215.0 / 255.0, 215.0 / 255.0]
        );
        // Without the bones it lays none, and it ends 0.255 s after its last pair.
        let mut lost = WeaponStreak::new(1.0, [1.0; 3]);
        lost.update(0.02, None);
        assert!(lost.quads().is_empty() && !lost.done());
        let mut frames = 0;
        while !streak.done() && frames < 100 {
            streak.update(0.01, Some(at(9.0)));
            frames += 1;
        }
        assert_eq!(frames, 24);
        // Stopped, it makes no more.
        let mut stopped = WeaponStreak::new(5.0, [1.0; 3]);
        stopped.update(0.01, Some(at(0.0)));
        stopped.stop();
        stopped.update(0.01, Some(at(1.0)));
        assert!(stopped.quads().is_empty());
        stopped.update(0.3, Some(at(1.0)));
        assert!(stopped.done());
    }

    #[test]
    fn a_teleport_opens_rises_puts_the_hero_and_closes_at_the_casts_rate() {
        let mut dice = Rng::of(3, 3, 8);
        let mut sight = TeleportSight::new(1.2, &mut dice);
        let mut arrival = None;
        let mut steps = 0_u32;
        while !sight.done() && steps < 2000 {
            let before = sight.arrived();
            if sight.update(0.01, -10.0, &mut dice) {
                arrival = Some(steps);
                // Arrived as its hold ends, not before (#4079).
                assert!(!before && sight.arrived());
            }
            steps += 1;
        }
        assert!(sight.arrived());
        // The hero at the arrival 3.35/1.2 = 2.8 s on, the sight over at 6.69/1.2 = 5.6 s, a run
        // later for each of the four stages that test their ends before they step on.
        let at = arrival.map(|s| f32::from(u16::try_from(s).unwrap_or(0)) * 0.01);
        assert!(at.is_some_and(|at| (2.78..=2.85).contains(&at)), "{at:?}");
        let end = f32::from(u16::try_from(steps).unwrap_or(0)) * 0.01;
        assert!((5.62..=5.7).contains(&end), "{end}");
        // At its full height, its ring's sparks lie 30 about it between 0 and 100 up.
        let mut sight = TeleportSight::new(1.0, &mut dice);
        for _ in 0..300 {
            sight.update(0.01, -10.0, &mut dice);
        }
        let sparks = sight.sparks(&mut dice);
        assert_eq!(sparks.len(), 500);
        let ringed: Vec<_> = sparks.iter().filter(|(_, half, _)| *half == 7.0).collect();
        assert!(ringed.iter().all(|(at, ..)| {
            (at[0].hypot(at[1]) - 30.0).abs() < 1e-3 && (0.0..=100.0).contains(&at[2])
        }));
        assert!(
            ringed.iter().any(|(at, ..)| at[2] > 90.0)
                && ringed.iter().any(|(at, ..)| at[2] < 10.0)
        );
        // Each star at a turn of its own over a whole turn, kept from frame to frame.
        let turns: Vec<f32> = sparks.iter().map(|&(_, _, turn)| turn).collect();
        assert!(turns.iter().all(|turn| (0.0..ROLLED_TURN).contains(turn)));
        assert!(turns.iter().any(|&turn| turn > 3.0) && turns.iter().any(|&turn| turn < 1.0));
        // Each spark on the ring in both frames keeps its turn.
        let before = sight.sparks.clone();
        sight.update(0.01, -10.0, &mut dice);
        let both: Vec<(f32, f32)> = before
            .iter()
            .zip(&sight.sparks)
            .filter(|(was, is)| was.loose.is_none() && is.loose.is_none())
            .map(|(was, is)| (was.turn, is.turn))
            .collect();
        assert!(both.len() > 450, "{}", both.len());
        assert!(both.iter().all(|(was, is)| was == is));
    }

    #[test]
    fn a_teleports_loose_spark_takes_a_new_turn_as_it_comes_back_to_the_ring() {
        let mut dice = Rng::of(5, 1, 4);
        let mut sight = TeleportSight::new(1.0, &mut dice);
        let turn = sight.sparks[0].turn;
        sight.sparks[0].loose = Some(([0.0, 0.0, 50.0], [0.0; 3], 0.01));
        sight.update(0.01, -10.0, &mut dice);
        assert!(sight.sparks[0].loose.is_none());
        assert_ne!(sight.sparks[0].turn, turn);
        assert!((0.0..ROLLED_TURN).contains(&sight.sparks[0].turn));
    }

    #[test]
    fn a_mortar_shells_impact_flashes_for_a_second_and_its_crater_lies_fourteen() {
        let mut dice = Rng::of(2, 6, 9);
        let mut impact = GrenadeImpact::new(&mut dice);
        assert_eq!(impact.tongues.len(), 75);
        assert!(impact.tongues.iter().all(|tongue| {
            let high = tongue.corners[2][2];
            tongue.corners[0][2] == 0.0 && (21.0..=33.0).contains(&high)
        }));
        impact.update(0.01, &mut dice);
        let sparks = impact.system.particles.len();
        assert!((195..=210).contains(&sparks), "{sparks}");
        let mut steps = 1_u32;
        let mut stopped = None;
        while !impact.done() && steps < 3000 {
            impact.update(0.01, &mut dice);
            steps += 1;
            if !impact.bursting() && stopped.is_none() {
                stopped = Some(steps);
            }
            if steps == 30 {
                // The flash grows, the cloud gone at 0.25 s, the sparks fly.
                let (half, alpha) = impact.flash().unwrap_or_default();
                assert!((55.0..=65.0).contains(&half) && alpha == 1.0, "{half}");
                assert!(impact.cloud().is_none());
                assert!(impact.system.particles.iter().all(|p| p.place[2] >= -5.0));
            }
        }
        // The burst over at about a second, the crater faded at 14.
        let stopped = stopped.map(|s| f32::from(u16::try_from(s).unwrap_or(0)) * 0.01);
        assert!(
            stopped.is_some_and(|s| (0.95..=1.1).contains(&s)),
            "{stopped:?}"
        );
        let end = f32::from(u16::try_from(steps).unwrap_or(0)) * 0.01;
        assert!((13.9..=14.1).contains(&end), "{end}");
        assert!(impact.crater < 2);
    }

    #[test]
    fn a_burning_light_bursts_about_its_creature_till_its_time_and_a_halo_swells_away() {
        let mut dice = Rng::of(4, 4, 1);
        let mut light = BurningLight::new(BURNING_KNOCKED, 25.0);
        let mut most = 0;
        let mut steps = 0_u32;
        while !light.done() && steps < 1000 {
            light.update(0.02, [0.0, 0.0, 50.0], &mut dice);
            most = most.max(light.system.particles.len());
            steps += 1;
        }
        // Bursts of 30 till 3 s, their last sparks a second after.
        let end = f32::from(u16::try_from(steps).unwrap_or(0)) * 0.02;
        assert!((3.0..=4.1).contains(&end), "{end}");
        assert!((60..=200).contains(&most), "{most}");
        assert_eq!(BurningLight::new(0.0, 0.0).seconds, 0.5);
        let mut halo = HolyConversion::new(2.0);
        let glows = halo.glows();
        assert_eq!(glows.len(), 43);
        assert!(glows.iter().all(|glow| (glow.place[0] - 9.6).abs() <= 1.01));
        for _ in 0..100 {
            halo.update(0.02);
        }
        assert!(!halo.done());
        for _ in 0..60 {
            halo.update(0.02);
        }
        assert!(halo.done());
    }

    #[test]
    fn a_light_strike_flickers_for_its_time_at_its_rate_but_the_crusaders() {
        let mut dice = Rng::of(7, 7, 1);
        let mut strike = LightStrike::new(StrikeKind::StoneSkin, 2.0);
        let mut frames = std::collections::BTreeSet::new();
        let mut steps = 0_u16;
        while !strike.done() {
            strike.update(0.01, &mut dice);
            frames.insert(strike.frame);
            steps += 1;
        }
        // 1.6 s of its clock at twice the frame's time, its frame rolled about every 0.07 s.
        assert!((80..=81).contains(&steps), "{steps}");
        assert!(frames.len() > 3 && frames.iter().all(|&frame| frame < 8));
        let mut crusader = LightStrike::new(StrikeKind::Crusader, 2.0);
        for _ in 0..100 {
            crusader.update(0.01, &mut dice);
        }
        assert!(!crusader.done());
        assert_eq!(strike_frame(0), (0, [0.5, 0.0]));
        assert_eq!(strike_frame(7), (3, [1.0, 0.5]));
        assert_eq!(StrikeKind::StoneSkin.colour(true)[1], 128.0 / 255.0);
        assert_eq!(StrikeKind::StoneSkin.colour(false), [1.0; 4]);
        assert_eq!(StrikeKind::Quickening.glow_colour(true)[2], 1.0);
    }

    #[test]
    fn the_holy_shields_band_goes_round_and_an_arrow_lights_it_whole() {
        let mut shield = HolyShield::new(45.0);
        // At the phase 0 the band's head is the column pair 0, its tail behind it to the pair 7.
        assert_eq!(shield.foot(0), 1.0);
        assert_eq!(shield.foot(1), 223.0 / 255.0);
        assert_eq!(shield.foot(7), 31.0 / 255.0);
        assert_eq!(shield.foot(8), 0.0);
        assert_eq!(shield.foot(30), 0.0);
        assert_eq!(shield.top(), 0.0);
        // A quarter second on, the phase down to 0.875, the head at the pair 27, the band
        // wrapping past the pair 30 onto 0 to 3.
        for _ in 0..25 {
            shield.update(0.01);
        }
        assert!((shield.phase - 0.875).abs() < 1e-4, "{}", shield.phase);
        assert_eq!(shield.foot(27), 1.0);
        assert_eq!(shield.foot(30), 159.0 / 255.0);
        assert_eq!(shield.foot(3), 31.0 / 255.0);
        assert_eq!(shield.foot(4), 0.0);
        // Its ground's arc under the band's head.
        let angle = shield.ground_angle();
        assert!(
            (angle - (std::f32::consts::TAU * 0.875 + std::f32::consts::PI - 0.1)).abs() < 1e-3
        );
        // An arrow turned aside lights every column whole, fading by 4 a frame of 0.01 s.
        shield.flash();
        assert_eq!(shield.foot(10), 1.0);
        assert_eq!(shield.top(), 1.0);
        shield.update(0.01);
        assert_eq!(shield.top(), 251.0 / 255.0);
        for _ in 0..70 {
            shield.update(0.01);
        }
        assert_eq!(shield.top(), 0.0);
        // Its seconds over, it goes at once.
        assert!(!shield.done());
        for _ in 0..4500 {
            shield.update(0.01);
        }
        assert!(shield.done());
    }

    #[test]
    fn the_shield_wall_is_built_in_a_second_and_unbuilt_after_its_seconds() {
        let mut wall = ShieldWall::new(3.0);
        assert_eq!(wall.columns(), 0);
        for _ in 0..50 {
            wall.update(0.01);
        }
        assert_eq!(wall.columns(), 15);
        for _ in 0..60 {
            wall.update(0.01);
        }
        assert_eq!(wall.columns(), 30);
        // Standing, bobbing about its height; a turned arrow doubles it, falling back.
        let [a, b] = wall.heights();
        assert!(
            (0.8..=1.2).contains(&a) && (0.8..=1.2).contains(&b),
            "{a} {b}"
        );
        wall.flash();
        assert!(wall.heights()[0] > 1.7);
        for _ in 0..140 {
            wall.update(0.01);
        }
        assert!(wall.heights()[0] < 1.3, "{:?}", wall.heights());
        assert!((1.7..=2.3).contains(&wall.glow_scale()));
        // Past its seconds, unbuilt over a second, then gone.
        for _ in 0..100 {
            wall.update(0.01);
        }
        assert!(wall.columns() < 30 && !wall.done());
        for _ in 0..110 {
            wall.update(0.01);
        }
        assert!(wall.done());
        assert_eq!(wall.columns(), 0);
    }

    #[test]
    fn the_speeds_twirls_grow_ride_their_second_and_end_with_its_seconds() {
        let mut dice = Rng::of(3, 5, 7);
        let mut twirls = SpeedSight::new(0, 2.0);
        let mut dots = SpeedSight::new(1, 2.0);
        // At their first interval little more than a fifth of their size grown.
        for _ in 0..11 {
            twirls.update(0.01, &mut dice);
            dots.update(0.01, &mut dice);
        }
        let first = twirls.system.particles[0];
        assert!((7.0..=12.0).contains(&first.size), "{}", first.size);
        for _ in 0..140 {
            twirls.update(0.01, &mut dice);
            dots.update(0.01, &mut dice);
        }
        // Grown whole, some ten twirls and four dots alive, each born within 5 of the root.
        let newest = twirls.system.particles.last().copied().unwrap();
        assert!((39.0..=41.0).contains(&newest.size), "{}", newest.size);
        assert!((9..=11).contains(&twirls.system.particles.len()));
        assert!((3..=5).contains(&dots.system.particles.len()));
        assert!(twirls.system.particles.iter().all(|p| p.place[2] == 0.0));
        // Green at birth, near white at death; the dots dark blue at birth.
        assert_eq!(twirls.colour(255.0), s256(20, 255, 22));
        // Its last key, over 12 entries, 11/12 of the way at the death.
        let near_white = s256(237, 240, 255);
        let before = s256(27, 69, 255);
        let death = twirls.colour(0.0);
        assert!((0..4).all(|k| {
            (death[k] - (before[k] + (near_white[k] - before[k]) * 11.0 / 12.0)).abs() < 1e-5
        }));
        assert_eq!(dots.colour(255.0), s256(5, 25, 127));
        assert_eq!(twirls.texture(), "PARTICLE_TWIRL02");
        for _ in 0..50 {
            twirls.update(0.01, &mut dice);
        }
        assert!(twirls.done());
    }

    #[test]
    fn the_knockouts_butterflies_circle_the_head_for_their_seconds() {
        // `rand()` answering the half way each time: a butterfly of half side 4, at 9.5 along the
        // ground and 11 up, turning at 5 radians a second.
        let mut dice = crate::spawning::Script::new(vec![16_383; 64]);
        let mut knockout = Knockout::new(knockout_seconds(20));
        assert!((knockout_seconds(500) - 75.0).abs() < 1e-3);
        knockout.update(0.1, &mut dice);
        for butterfly in knockout.butterflies() {
            assert!((butterfly.size - 4.0).abs() < 1e-3);
            let [x, y, z] = butterfly.offset;
            assert!(((x * x + y * y).sqrt() - 9.5).abs() < 1e-3, "{x} {y}");
            assert!((z - 11.0).abs() < 1e-3);
            // Its life round from 0 to 245 after its first tenth of a second: the frame 2.
            assert!((butterfly.life - 245.0).abs() < 1e-3);
            assert_eq!(butterfly.frame(), 2);
        }
        let before = knockout.butterflies()[0].offset;
        knockout.update(0.2, &mut dice);
        let after = knockout.butterflies()[0].offset;
        // A turn of one radian about the upright, its distance kept.
        let turned = (before[0] * after[0] + before[1] * after[1]) / (9.5 * 9.5);
        assert!((turned - 1.0_f32.cos()).abs() < 1e-3, "{turned}");
        // Its 3 s run out a run past their end.
        for _ in 0..27 {
            knockout.update(0.1, &mut dice);
        }
        assert!(!knockout.done());
        knockout.update(0.1, &mut dice);
        knockout.update(0.1, &mut dice);
        assert!(knockout.done());
        // The frames play the grid's 64 over a life's 2.55 s.
        let frame = |life: f32| {
            Butterfly {
                life,
                ..Butterfly::default()
            }
            .frame()
        };
        assert_eq!(frame(255.0), 0);
        assert_eq!(frame(0.0), 63);
    }

    #[test]
    fn the_knockouts_rolls_and_bounds() {
        // The effect 31's blue, `0xFF6060FF`.
        assert_eq!(
            KNOCKOUT_COLOUR.map(|c| (c * 255.0).round()),
            [96.0, 96.0, 255.0, 255.0]
        );
        // Each butterfly's rolls: its size, its direction's `y` and `x`, its distance, its height
        // and its turn; `y` three quarters, `x` the least: toward (−1, 0.5) along the ground.
        let mut rolls = Vec::new();
        for _ in 0..KNOCKOUT_COUNT {
            rolls.extend([0, 24_575, 0, 0, 0, 0]);
        }
        let mut dice = crate::spawning::Script::new(rolls);
        let mut knockout = Knockout::new(0.5);
        // A run of no time leaves a life of 0 at 0, the last frame.
        knockout.update(0.0, &mut dice);
        let butterfly = knockout.butterflies()[0];
        assert!((butterfly.size - 3.0).abs() < 1e-6);
        let along = 7.0 / 1.25_f32.sqrt();
        assert!(
            (butterfly.offset[0] + along).abs() < 1e-3,
            "{:?}",
            butterfly.offset
        );
        assert!(
            (butterfly.offset[1] - along / 2.0).abs() < 1e-3,
            "{:?}",
            butterfly.offset
        );
        assert!((butterfly.offset[2] - 10.0).abs() < 1e-6);
        assert_eq!(butterfly.life, 0.0);
        assert_eq!(butterfly.frame(), 63);
        // Its 0.5 s end once its age has passed them, not as it reaches them.
        for _ in 0..3 {
            knockout.update(0.25, &mut dice);
        }
        assert!(!knockout.done());
        knockout.update(0.25, &mut dice);
        assert!(knockout.done());
    }

    #[test]
    fn a_mark_holds_its_seconds_and_fades_over_four() {
        let (_, hold, _) = SOUL_MARK;
        let mut mark = Mark::new(hold);
        for _ in 0..999 {
            mark.update(0.01);
        }
        assert_eq!(mark.alpha(), 1.0);
        // Two seconds into its fade, half of it left, the byte truncated (the sum of the frames'
        // times may reach its hold a frame either way).
        for _ in 0..201 {
            mark.update(0.01);
        }
        let byte = mark.alpha() * 255.0;
        assert!((125.5..=128.5).contains(&byte), "{byte}");
        assert!(!mark.done());
        for _ in 0..200 {
            mark.update(0.01);
        }
        assert!(mark.done());
    }

    #[test]
    fn the_plants_healing_lays_coloured_butterflies_for_three_seconds() {
        let mut dice = Rng::of(19, 23, 29);
        let mut healing = NatureHealing::default();
        for _ in 0..100 {
            healing.update(0.01, ([0.0; 3], [0.0; 3]), &mut dice);
        }
        // One every 0.01 s, each living 1.457 s: a hundred after a second.
        let count = healing.system.particles.len();
        assert!((95..=101).contains(&count), "{count}");
        // Their colours each its own about the grey 128.
        let colours: std::collections::BTreeSet<u32> = healing
            .system
            .particles
            .iter()
            .map(|p| p.colour[0].to_bits())
            .collect();
        assert!(colours.len() > 50, "{}", colours.len());
        // Opaque at every life (#4246).
        let first = &healing.system.particles[0];
        let (frame, colour) = NatureHealing::butterfly(first);
        let [r, g, b] = first.colour;
        assert_eq!(colour, [r, g, b, 1.0]);
        assert!(r < 0.99);
        assert_eq!(frame, age_frame(first.life, NATURE_HEALING_GRID));
        assert!((2..64).contains(&frame), "{frame}");
        assert!(first.life < 255.0);
        for _ in 0..200 {
            healing.update(0.01, ([0.0; 3], [0.0; 3]), &mut dice);
        }
        assert!(!healing.done());
        for _ in 0..160 {
            healing.update(0.01, ([0.0; 3], [0.0; 3]), &mut dice);
        }
        assert!(healing.done());
        // Its butterflies rise against the renderer's wind of its start.
        let mean_x = |wind: [f32; 3]| {
            let mut dice = Rng::of(19, 23, 29);
            let mut healing = NatureHealing {
                wind,
                ..NatureHealing::default()
            };
            for _ in 0..100 {
                healing.update(0.01, ([0.0; 3], [0.0; 3]), &mut dice);
            }
            let flies = &healing.system.particles;
            flies.iter().map(|p| p.place[0]).sum::<f32>()
                / f32::from(u16::try_from(flies.len()).unwrap_or(1))
        };
        assert!(mean_x([1.2, 0.0, 0.0]) < mean_x([0.0; 3]) - 1.0);
    }

    #[test]
    fn the_multi_shots_comets_go_round_the_hand_after_a_burst() {
        let mut dice = Rng::of(11, 13, 17);
        let mut sight = MultiShot::new(1, 20.0, &mut dice);
        assert_eq!(MultiShot::new(9, 20.0, &mut dice).comets().len(), 6);
        sight.update(0.01, [0.0; 3], &mut dice);
        assert_eq!(sight.sparks.particles.len(), 200);
        // Two comets at the level 1, each 20 glows and a head 4 from the hand.
        let comets = sight.comets();
        assert_eq!(comets.len(), 2);
        for (tail, head) in &comets {
            assert_eq!(tail.len(), 20);
            assert_eq!(tail[19].1, 19.0 / 15.0);
            for point in tail.iter().map(|(p, _)| p).chain([head]) {
                let length = point.iter().map(|a| a * a).sum::<f32>().sqrt();
                assert!((length - 4.0).abs() < 1e-3, "{length}");
            }
        }
        // The burst gone in 0.64 s, pulled back near the hand: a spark of the speed `v` turns at
        // `v²/500` from it, 22 at most (#2198), where without the pull the fastest would be 31
        // away by 0.3 s.
        for _ in 0..30 {
            sight.update(0.01, [0.0; 3], &mut dice);
        }
        assert!(!sight.sparks.particles.is_empty());
        let farthest = sight
            .sparks
            .particles
            .iter()
            .map(|p| p.place.iter().map(|a| a * a).sum::<f32>().sqrt())
            .fold(0.0_f32, f32::max);
        assert!(farthest < 23.0, "{farthest}");
        for _ in 0..40 {
            sight.update(0.01, [0.0; 3], &mut dice);
        }
        assert!(sight.sparks.particles.is_empty());
        assert_eq!(
            sight.spark_colour(255.0),
            [127.0 / 255.0, 1.0, 127.0 / 255.0, 1.0]
        );
        assert!(!sight.done());
    }

    #[test]
    fn the_seraphims_bolts_go_round_her_hand_in_four_headless_blue_comets() {
        let mut dice = Rng::of(5, 9, 21);
        let mut sight = MultiShot::seraphim(30.0, &mut dice);
        sight.update(0.01, [0.0; 3], &mut dice);
        assert_eq!(sight.sparks.particles.len(), 200);
        let comets = sight.comets();
        assert_eq!(comets.len(), 4);
        for (tail, head) in &comets {
            assert_eq!(tail.len(), 20);
            assert!((tail[19].1 - 1.9).abs() < 1e-6);
            for point in tail.iter().map(|(p, _)| p).chain([head]) {
                let length = point.iter().map(|a| a * a).sum::<f32>().sqrt();
                assert!((length - 6.0).abs() < 1e-3, "{length}");
            }
        }
        assert_eq!(sight.head(), None);
        assert_eq!(sight.colour(), SERA_BOLTS_BLUE);
        assert_eq!(
            sight.spark_colour(255.0),
            [127.0 / 255.0, 127.0 / 255.0, 1.0, 1.0]
        );
        assert_eq!(MultiShot::new(1, 20.0, &mut dice).head(), Some(5.0));
        // Its seconds the effect's.
        for _ in 0..3000 {
            sight.update(0.01, [0.0; 3], &mut dice);
        }
        assert!(sight.done());
    }

    #[test]
    fn the_bolts_sparks_stand_in_the_world_and_are_pulled_toward_the_moving_hand() {
        let mean = |sight: &MultiShot| -> [f32; 3] {
            let mut sum = [0.0_f32; 3];
            let mut count = 0.0_f32;
            for (place, _) in sight.sparks_at_hand() {
                for k in 0..3 {
                    sum[k] += place[k];
                }
                count += 1.0;
            }
            sum.map(|v| v / count)
        };
        // Burst at a hand standing at (100, 50, 40), the sparks' mean at the hand.
        let mut dice = Rng::of(5, 9, 21);
        let mut sight = MultiShot::seraphim(30.0, &mut dice);
        let hand = [100.0, 50.0, 40.0];
        sight.update(0.01, hand, &mut dice);
        let at_burst = mean(&sight);
        assert!(at_burst.iter().all(|v| v.abs() < 3.0), "{at_burst:?}");
        // The hand still for 0.3 s: the sparks pulled toward it where it stands, their mean at it.
        for _ in 0..30 {
            sight.update(0.01, hand, &mut dice);
        }
        let still = mean(&sight);
        assert!(still.iter().all(|v| v.abs() < 3.0), "{still:?}");
        // Then it rises 17 in 0.03 s: the sparks stay behind it, their mean about 17 below the
        // hand, where riding the hand they would keep with it.
        let risen = [100.0, 50.0, 57.0];
        for step in 1..=3 {
            let z = 40.0 + 17.0 * f32::from(u8::try_from(step).unwrap_or(0)) / 3.0;
            sight.update(0.01, [100.0, 50.0, z], &mut dice);
        }
        assert_eq!(sight.hand, risen);
        let behind = mean(&sight);
        assert!((behind[2] + 17.0).abs() < 4.0, "{behind:?}");
        // Pulled toward the hand where it stands now: the mean rises toward it.
        for _ in 0..20 {
            sight.update(0.01, risen, &mut dice);
        }
        let pulled = mean(&sight);
        assert!(pulled[2] > behind[2] + 2.0, "{pulled:?} against {behind:?}");
        // A sight saved before #4202, of no burst's place, takes the hand's place at its next run.
        let mut old = MultiShot::seraphim(30.0, &mut dice);
        old.update(0.01, [0.0; 3], &mut dice);
        old.from = None;
        old.update(0.01, hand, &mut dice);
        assert_eq!(old.from, Some(hand));
        let near = mean(&old);
        assert!(near.iter().all(|v| v.abs() < 5.0), "{near:?}");
    }

    #[test]
    fn the_seraphims_charge_glows_for_three_seconds_then_sparks() {
        let mut dice = Rng::of(3, 1, 4);
        let mut charge = SeraCharge::default();
        let dt = 0.01;
        let mut clock = 0.0_f32;
        let mut step = |charge: &mut SeraCharge, clock: &mut f32| {
            charge.update(dt, &mut dice);
            *clock += dt;
        };
        // Its glow grows to 21 over its first 3 s, no spark nor light.
        while clock < 1.995 {
            step(&mut charge, &mut clock);
        }
        let (texture, half) = charge.glow().unwrap_or_default();
        assert_eq!(texture, 0);
        assert!((half - 14.0).abs() < 0.1, "{half}");
        assert!(charge.sparks.particles.is_empty() && !charge.lit());
        // Then the star of 30, the light and its sparks, about 85 at once by 4.3 s.
        while clock < 4.2 {
            step(&mut charge, &mut clock);
        }
        assert_eq!(charge.glow(), Some((1, 30.0)));
        assert!(charge.lit());
        let alive = charge.sparks.particles.len();
        assert!((80..=95).contains(&alive), "{alive}");
        // Pulled back at 50: none farther than 45·√3 · 0.85 s at most.
        let farthest = charge
            .sparks
            .particles
            .iter()
            .map(|p| p.place.iter().map(|a| a * a).sum::<f32>().sqrt())
            .fold(0.0_f32, f32::max);
        assert!(farthest < 66.3, "{farthest}");
        // Past 4.3 s no glow, and it ends with its last spark 0.85 s on.
        while clock < 4.4 {
            step(&mut charge, &mut clock);
        }
        assert_eq!(charge.glow(), None);
        assert!(!charge.done());
        while !charge.done() {
            step(&mut charge, &mut clock);
            assert!(clock < 6.0);
        }
        assert!((clock - 5.15).abs() < 0.05, "{clock}");
        assert_eq!(SeraCharge::spark_colour(0.0), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn the_regenerations_symbols_turn_their_ways() {
        assert!(Regen::Mana.angle(2.0) < 0.0 && Regen::Health.angle(2.0) > 0.0);
        assert_eq!(Regen::Mana.texture(), "FX_MANAREGEN");
        assert_eq!(Regen::Health.glow_colour()[3], 64.0 / 255.0);
    }

    #[test]
    fn the_arts_spark_by_their_classes() {
        assert_eq!(sparks_of(1059), Some((Sparks::Glad, SparksAt::Neck)));
        assert_eq!(sparks_of(1072), Some((Sparks::Sera, SparksAt::LeftFoot)));
        assert_eq!(sparks_of(1060), Some((Sparks::Glad, SparksAt::RightFoot)));
        assert_eq!(sparks_of(1041), Some((Sparks::Glad, SparksAt::RightFoot)));
        assert_eq!(sparks_of(1002), Some((Sparks::Elve, SparksAt::Neck)));
        assert_eq!(sparks_of(1001), Some((Sparks::Sera, SparksAt::Neck)));
        assert_eq!(sparks_of(1017), Some((Sparks::Sera, SparksAt::Root)));
        assert_eq!(sparks_of(1074), Some((Sparks::Vamp, SparksAt::Neck)));
        assert_eq!(sparks_of(1068), Some((Sparks::Dark, SparksAt::Neck)));
        // The jumps of the Gladiator and the Vampiress, the throw and the spells, none.
        assert_eq!(sparks_of(1003), None);
        assert_eq!(sparks_of(1032), None);
        assert_eq!(sparks_of(5), None);
        // The hurled weapon's and the explosive arrow's, at the struck creature (#3129); the
        // explosive arrow's only where it lives.
        assert_eq!(sparks_of(1013), Some((Sparks::Dark, SparksAt::Neck)));
        assert_eq!(sparks_of(1004), Some((Sparks::Elve, SparksAt::Neck)));
        assert!(sparks_if_alive(1004));
        assert!(!sparks_if_alive(1013) && !sparks_if_alive(1002));
        // The club arrow's and the spider arrow's are their own looks.
        assert_eq!(sparks_of(1007), None);
        assert_eq!(sparks_of(1006), None);
    }

    #[test]
    fn an_arrows_trail_lays_twenty_green_glows_along_its_way_that_rise_and_shrink_away() {
        let mut dice = Rng::of(7, 8, 7);
        let trail = arrow_trail(([-20.0, 0.0, 0.0], [20.0, 0.0, 0.0]), &mut dice);
        assert_eq!(trail.particles.len(), 20);
        assert_eq!(
            (trail.texture, trail.blend),
            ("PARTICLE_GLOW03", Blend::Whole)
        );
        assert_eq!((trail.layer.life, trail.layer.size), (-1.0, -8.0));
        assert_eq!(trail.ramp.0[17], [1.0; 4]);
        for glow in &trail.particles {
            // Along its way, within 3 of it.
            assert!(glow.place[0].abs() <= 23.0, "{:?}", glow.place);
            assert!(glow.place[1].abs() <= 3.0 && glow.place[2].abs() <= 3.0);
            assert!((2.0..=12.0).contains(&glow.size), "{}", glow.size);
            assert!(
                (-34.0..=-26.0).contains(&glow.buoyancy),
                "{}",
                glow.buoyancy
            );
            let [r, g, b] = glow.colour.map(|c| c * 255.0);
            assert!(
                (16.0..=144.0).contains(&r) && (193.0..=255.0).contains(&g),
                "{r} {g}"
            );
            assert!((16.0..=144.0).contains(&b), "{b}");
        }
        // Spread over its whole way, both halves.
        assert!(trail.particles.iter().any(|glow| glow.place[0] < -8.0));
        assert!(trail.particles.iter().any(|glow| glow.place[0] > 8.0));
        // Each its own shade, and scattered about the line.
        assert!(
            trail
                .particles
                .windows(2)
                .any(|pair| pair[0].colour != pair[1].colour)
        );
        assert!(
            trail
                .particles
                .iter()
                .any(|glow| glow.place[1].abs() > 0.5 || glow.place[2].abs() > 0.5)
        );
        // Between its own two points, wherever they lie.
        let ahead = arrow_trail(([0.0, 10.0, 0.0], [40.0, 10.0, 0.0]), &mut dice);
        for glow in &ahead.particles {
            assert!((-3.0..=43.0).contains(&glow.place[0]), "{:?}", glow.place);
            assert!((7.0..=13.0).contains(&glow.place[1]), "{:?}", glow.place);
        }
    }

    #[test]
    fn the_eye_lasers_impact_bursts_fifty_yellow_sparks_that_fall_away() {
        let mut dice = Rng::of(7, 8, 7);
        let impact = laser_impact(&mut dice);
        assert_eq!(impact.particles.len(), 50);
        assert_eq!(
            (impact.blend, impact.light, impact.tinted),
            (Blend::Whole, 200.0, false)
        );
        assert_eq!((impact.layer.life, impact.layer.size), (-350.0, -7.0));
        for spark in &impact.particles {
            assert_eq!((spark.size, spark.angle), (4.0, 0.0));
            assert!(spark.place.iter().all(|p| p.abs() <= 5.0));
            assert!(
                (60.0..=140.0).contains(&spark.buoyancy),
                "{}",
                spark.buoyancy
            );
            assert!(
                (10.0..=90.0).contains(&spark.velocity[2]),
                "{:?}",
                spark.velocity
            );
            assert!(spark.velocity[0].abs() <= 80.0 && spark.velocity[1].abs() <= 80.0);
        }
        assert!(
            impact
                .particles
                .iter()
                .any(|spark| spark.velocity[0].abs() > 10.0)
        );
        assert!(
            impact
                .particles
                .iter()
                .any(|spark| spark.place[0].abs() > 1.0)
        );
        assert_eq!(
            impact.ramp.0[255],
            [199.0 / 255.0, 199.0 / 255.0, 39.0 / 255.0, 1.0]
        );
        // Toward black at the death, the last key's first entry its own.
        assert!(impact.ramp.0[0][..3].iter().all(|&c| c < 0.02));
        let orange = impact.ramp.0[255 - 200];
        assert!((orange[0] - 159.0 / 255.0).abs() < 0.02, "{orange:?}");
    }

    #[test]
    fn the_club_arrows_ring_spreads_and_fades_in_half_a_second() {
        let mut ring = ClubRing::default();
        assert_eq!(ring.radii(), (0.0, 13.0));
        assert_eq!(ring.colour(), [128.0 / 255.0, 1.0, 128.0 / 255.0, 1.0]);
        ring.update(0.25);
        assert_eq!(ring.radii(), (10.0, 23.0));
        assert_eq!(
            ring.colour(),
            [64.0 / 255.0, 127.0 / 255.0, 64.0 / 255.0, 1.0]
        );
        assert!(!ring.done());
        ring.update(0.25);
        assert_eq!(ring.radii(), (20.0, 33.0));
        assert!(!ring.done());
        ring.update(0.01);
        assert!(ring.done());
        assert_eq!(ring.colour(), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn the_spider_arrows_smoke_is_ten_pale_green_puffs_rising_away() {
        let mut dice = Rng::of(7, 8, 7);
        let smoke = spider_smoke(&mut dice);
        assert_eq!(smoke.particles.len(), 10);
        assert_eq!(smoke.texture, "PARTICLE_SMOKE01");
        for puff in &smoke.particles {
            assert!((15.0..=25.0).contains(&puff.size), "{}", puff.size);
            assert!(puff.place[0].abs() <= 20.0 && puff.place[2].abs() <= 30.0);
            assert!(puff.velocity.iter().all(|v| v.abs() <= 5.0));
            assert!((0.0..=std::f32::consts::TAU).contains(&puff.angle));
        }
        assert!(
            smoke
                .particles
                .iter()
                .any(|puff| puff.place[2].abs() > 20.0)
        );
        // Turned at random and moving a little, each its own way.
        assert!(smoke.particles.iter().any(|puff| puff.angle > 1.0));
        assert!(
            smoke
                .particles
                .iter()
                .any(|puff| puff.velocity.iter().any(|v| v.abs() > 1.0))
        );
        assert_eq!(
            smoke.ramp.0[255],
            [127.0 / 255.0, 195.0 / 255.0, 127.0 / 255.0, 1.0]
        );
        assert_eq!(smoke.ramp.0[0], [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(
            smoke.ramp.0[100],
            [50.0 / 255.0, 76.0 / 255.0, 50.0 / 255.0, 1.0]
        );
        assert_eq!(
            (smoke.layer.buoyancy, smoke.layer.life, smoke.layer.size),
            (-30.0, -200.0, 30.0)
        );
        assert_eq!(smoke.blend, Blend::Add);
        assert!(!smoke.tinted);
    }

    #[test]
    fn a_torch_burns_a_tongue_of_flames_and_goes_out_with_its_last() {
        let mut dice = Rng::of(7, 8, 7);
        let mut torch = Torchsmoke::new();
        for _ in 0..40 {
            torch.update(0.025, ([0.0; 3], [0.0; 3]), &mut dice);
        }
        // One flame every 0.03 s, each living 0.32 s: some ten alive, risen at most about 19.
        let alive = torch.system.particles.len();
        assert!((9..=12).contains(&alive), "{alive}");
        assert!(
            torch
                .system
                .particles
                .iter()
                .all(|flame| flame.place[2] <= 20.0)
        );
        torch.put_out();
        for _ in 0..20 {
            torch.update(0.025, ([0.0; 3], [0.0; 3]), &mut dice);
        }
        assert!(torch.done());
    }

    #[test]
    fn the_breath_leaves_flames_and_smoke_along_its_way_and_its_wall_burns_its_seconds() {
        let mut dice = Rng::of(10, 0x6, 2);
        let breath = walloffire();
        let mut system = System::new(breath.count);
        // A second's flight at 150 a second along x: a particle every 0.01 s, one in five smoke,
        // laid along the way it flew.
        for step in 0..40 {
            let from = [
                150.0 * 0.025 * f32::from(u8::try_from(step).unwrap_or(0)),
                0.0,
                80.0,
            ];
            let to = [from[0] + 150.0 * 0.025, 0.0, 80.0];
            system.update(0.025, &breath.layers);
            system.emit_along(
                &breath.blocks,
                &breath.layers,
                breath.count,
                (from, to),
                0.025,
                &mut dice,
            );
        }
        let alive = system.particles.len();
        assert!((95..=101).contains(&alive), "{alive}");
        let smoke = system.particles.iter().filter(|p| p.layer == 1).count();
        assert!((10..=30).contains(&smoke), "{smoke}");
        let reach = system
            .particles
            .iter()
            .map(|p| p.place[0])
            .fold(f32::MIN, f32::max);
        assert!((140.0..=160.0).contains(&reach), "{reach}");
        // Born yellow-white at an alpha of 90, the smoke a transparent grey.
        assert_eq!(breath.ramps[0].at(255.0)[3], 90.0 / 255.0);
        assert_eq!(breath.ramps[1].at(255.0)[3], 0.0);
        // A wall's fire: a flame every 0.08 s for its 10 s, each living 2.55 s, then none.
        let wall = walloffire_line();
        let mut fire = System::new(wall.count);
        for _ in 0..400 {
            fire.update(0.025, &wall.layers);
            if fire.clock < crate::arts::WALL_BURNS {
                fire.emit(&wall.blocks, &wall.layers, wall.count, &mut dice);
            }
        }
        let burning = fire.particles.len();
        assert!((24..=33).contains(&burning), "{burning}");
        assert!(fire.particles.iter().all(|p| p.place[2] == 0.0));
        for _ in 0..110 {
            fire.update(0.025, &wall.layers);
        }
        assert!(fire.particles.is_empty());
        // Its grey up over its first entries, held, and gone at its death.
        assert!((wall.ramps[0].at(200.0)[0] - 199.0 / 255.0).abs() < 1e-6);
        assert!(wall.ramps[0].at(0.0)[0] < 0.02);
    }

    #[test]
    fn the_ring_of_poison_spreads_fades_and_its_twirls_shrink_over_3_s() {
        // The ring: 40 wide from 150 t, green, held to 0.45 s, gone at 0.75 s.
        let (inner, outer, colour) = poison_ring(0.2).unwrap_or_default();
        assert!((inner - 30.0).abs() < 1e-4 && (outer - 70.0).abs() < 1e-4);
        assert_eq!(colour, [34.0 / 255.0, 128.0 / 255.0, 34.0 / 255.0, 1.0]);
        let (_, _, fading) = poison_ring(0.55).unwrap_or_default();
        assert_eq!(fading[1], 85.0 / 255.0);
        assert!(poison_ring(0.75).is_none());
        // The twirls: whole at the start, turning the other way at their two rates, gone at 3 s.
        assert_eq!(poison_twirls(0.0), Some([(100.0, 0.0), (90.0, 0.0)]));
        let [(half, angle), (_, other)] = poison_twirls(1.5).unwrap_or_default();
        assert!((half - 75.0).abs() < 1e-4 && (angle + 2.55).abs() < 1e-4);
        assert!((other + 1.95).abs() < 1e-4);
        assert!(poison_twirls(POISON_RING_LIVES).is_none());
        // The sparks: 150 at once, shot up and falling back, gone within 1.5 s.
        let mut dice = Rng::of(11, 0x8, 4);
        let mut burst = ring_sparks(&mut dice);
        assert_eq!(burst.particles.len(), 150);
        assert!(
            burst
                .particles
                .iter()
                .all(|p| p.place[2] == 0.0 && (110.0..=190.0).contains(&p.velocity[2]))
        );
        let mut system = System::new(150);
        system.particles = std::mem::take(&mut burst.particles);
        for _ in 0..61 {
            system.update(0.025, &[burst.layer]);
        }
        assert!(system.particles.is_empty());
    }

    #[test]
    fn the_blast_spreads_its_ring_at_its_reach_in_its_blue() {
        let (inner, outer, colour) = blast_ring(0.5, 160.0).unwrap_or_default();
        assert!((inner - 80.0).abs() < 1e-4 && (outer - 120.0).abs() < 1e-4);
        // Fading from 0.45 s: a share of 5/6.
        assert_eq!(colour, [83.0 / 255.0, 83.0 / 255.0, 106.0 / 255.0, 1.0]);
        assert!(blast_ring(0.75, 160.0).is_none());
        let mut dice = Rng::of(12, 0x9, 5);
        let burst = blast_sparks(&mut dice);
        assert_eq!(burst.particles.len(), 150);
        assert_eq!(burst.ramp.at(155.0), [0.820, 0.820, 0.996, 1.0]);
        assert_eq!(ring_sparks(&mut dice).ramp.at(156.0)[0], 254.0 / 255.0);
    }

    #[test]
    fn the_holy_light_rises_in_sparks_pulses_and_fades_over_its_seconds() {
        assert!((holy_pulse(0.0) - 0.8).abs() < 1e-6);
        assert!((holy_pulse(std::f32::consts::FRAC_PI_8) - 0.9).abs() < 1e-6);
        let mut dice = Rng::of(12, 0x3, 24);
        let mut light = HolyLight::new(4.0);
        for _ in 0..80 {
            light.update(0.025, &mut dice);
        }
        // A spark every 0.03 s living 0.85 s: some 28 alive, risen fast, at half its fade.
        let alive = light.system.particles.len();
        assert!((26..=30).contains(&alive), "{alive}");
        assert!(light.system.particles.iter().any(|p| p.place[2] > 300.0));
        assert!((light.fade - 0.5).abs() < 1e-3, "{}", light.fade);
        assert!(!light.done());
        // Each spark its own colour about `0x8080F0` by 15 in each byte, not all one (#3155).
        let bytes = |c: f32| (c * 255.0).round();
        let colours: Vec<[f32; 3]> = light
            .system
            .particles
            .iter()
            .map(|p| p.colour.map(bytes))
            .collect();
        assert!(colours.iter().all(|&[r, g, b]| {
            (113.0..=143.0).contains(&r)
                && (113.0..=143.0).contains(&g)
                && (225.0..=255.0).contains(&b)
        }));
        assert!(colours.windows(2).any(|pair| pair[0] != pair[1]));
        // Its glow's colour, `0xFF4BE9F7`.
        assert_eq!(HOLY_GLOW_COLOUR.map(bytes), [75.0, 233.0, 247.0, 255.0]);
        for _ in 0..80 {
            light.update(0.025, &mut dice);
        }
        assert!(light.done());
    }

    #[test]
    fn the_blades_of_light_climb_in_two_turning_spirals_over_a_ring() {
        let mut blades = Blades::default();
        // Three seconds: 99 high and turned by 15 radians less two whole turns.
        for _ in 0..120 {
            blades.update(0.025);
        }
        assert!((blades.height - 99.0).abs() < 0.1, "{}", blades.height);
        let turned = 15.0 - 2.0 * std::f32::consts::TAU;
        assert!((blades.angle - turned).abs() < 1e-3, "{}", blades.angle);
        // It rises no higher than 100 and a step more.
        for _ in 0..40 {
            blades.update(0.025);
        }
        assert!(blades.height < 101.0);
        let dots = blades.dots(50.0);
        assert_eq!(dots.len(), 500);
        // The ring on the ground at the radius, the spirals rising to under the height.
        assert!(dots[..100].iter().all(|d| d[2] == 0.0));
        assert!(dots.iter().all(|d| (d[0].hypot(d[1]) - 50.0).abs() < 1e-3));
        let top = dots[100..].iter().map(|d| d[2]).fold(0.0, f32::max);
        assert!(top < blades.height && top > 0.99 * blades.height);
        // The sparks at the spirals' tops, on either side.
        let [a, b] = blades.sparks(50.0);
        assert!((a[0] + b[0]).abs() < 1e-3 && (a[1] + b[1]).abs() < 1e-3);
        assert_eq!(a[2], blades.height);
    }

    #[test]
    fn a_chain_lightnings_bolt_bulges_between_its_ends_and_its_impact_draws_its_sparks_back() {
        let mut dice = Rng::of(20, 0x31F, 8);
        let mut bolt = ChainBolt::new(100.0, &mut dice);
        let lengths: Vec<f32> = bolt.segments.iter().map(|s| s.length).collect();
        assert_eq!(lengths, [30.0, 30.0, 30.0, 10.0]);
        // Its start lies on its line; each segment's far end is the next's near end.
        assert!(bolt.segments[0].near.iter().all(|o| o.abs() < 1e-5));
        for pair in bolt.segments.windows(2) {
            let s =
                (std::f32::consts::PI * (100.0 - 30.0 * f32::from(pair[1].index)) / 100.0).sin();
            let t = (std::f32::consts::PI * (100.0 - 30.0 * f32::from(pair[0].index) - 30.0)
                / 100.0)
                .sin();
            for k in 0..2 {
                assert!((pair[1].near[k] * t - pair[0].far[k] * s).abs() < 1e-4);
            }
        }
        assert!(
            bolt.segments
                .iter()
                .all(|s| s.far.iter().all(|o| o.abs() <= 8.0))
        );
        assert_eq!(ChainBolt::new(1_000.0, &mut dice).segments.len(), 19);
        // Whole for 0.4 s, gone 0.05 s after.
        for _ in 0..15 {
            bolt.update(0.025);
        }
        assert_eq!((bolt.fade, bolt.grey()), (1.0, 127.5 / 255.0));
        for _ in 0..4 {
            bolt.update(0.025);
        }
        assert!(bolt.done());
        let mut impact = ChainImpact::new(&mut dice);
        assert_eq!(impact.sparks.particles.len(), 15);
        // Its sparks fly off and the pull draws them back: nearer than without it.
        let mut free = impact.sparks.clone();
        for _ in 0..12 {
            impact.update(0.025);
            free.update(0.025, &[ChainImpact::layer()]);
        }
        let reach = |sparks: &System| {
            sparks
                .particles
                .iter()
                .map(|p| p.place.iter().map(|a| a * a).sum::<f32>().sqrt())
                .sum::<f32>()
        };
        assert!(reach(&impact.sparks) < reach(&free));
        for _ in 0..16 {
            impact.update(0.025);
        }
        assert!(impact.done());
        assert_eq!(
            ChainImpact::ramp().at(255.0),
            [127.0 / 255.0, 127.0 / 255.0, 1.0, 0.0]
        );
    }

    #[test]
    fn a_chain_lightnings_bolt_is_laid_up_to_the_first_segment_whose_cell_fails() {
        // Each segment's start tested, from the hand on by 30, while any of the bolt is left.
        let mut tested = Vec::new();
        let whole = ChainBolt::laid(100.0, |at| {
            tested.push(at);
            true
        });
        assert_eq!((whole, tested), (None, vec![0.0, 30.0, 60.0, 90.0]));
        // The first that fails ends it with the segments before it alone, the first too.
        assert_eq!(ChainBolt::laid(100.0, |at| at < 60.0), Some(2));
        assert_eq!(ChainBolt::laid(100.0, |_| false), Some(0));
        assert_eq!(ChainBolt::laid(45.0, |at| at < 60.0), None);
        // None to lay, none tested; at most 19, the 20th's start never tested.
        assert_eq!(ChainBolt::laid(0.0, |_| false), None);
        assert_eq!(ChainBolt::laid(1_000.0, |at| at < 570.0), None);
        assert_eq!(ChainBolt::laid(1_000.0, |at| at < 540.0), Some(18));
    }

    #[test]
    fn the_lightnings_bolts_climb_slanted_and_its_sparks_fall() {
        let mut dice = Rng::of(13, 0x31E, 1);
        let bolts = LightningBolt::three(&mut dice);
        assert!(bolts.iter().all(|b| (-1.0..=1.0).contains(&b.slant)));
        let bolt = LightningBolt { slant: 0.5 };
        // The foot of the first segment 20 wide about its place, its top 20 to the side, 250 up.
        let [bl, br, tr, tl] = bolt.segment(0, false);
        assert_eq!((bl.0, br.0), ([-10.0, 0.0, 0.0], [10.0, 0.0, 0.0]));
        assert_eq!((tl.0, tr.0), ([10.0, 0.0, 250.0], [30.0, 0.0, 250.0]));
        // The strip along `u`, from the slant at the top to one more at the foot.
        assert_eq!(
            (tl.1, tr.1, br.1, bl.1),
            ([0.5, 0.125], [0.5, 0.0], [1.5, 0.0], [1.5, 0.125])
        );
        // Turned over and shifted by half.
        let [fbl, _, ftr, _] = bolt.segment(0, true);
        assert_eq!((fbl.1, ftr.1), ([2.0, 0.0], [1.0, 0.125]));
        // The third segment follows the second.
        let [second_bl, ..] = bolt.segment(2, false);
        assert_eq!(second_bl.0, [30.0, 0.0, 500.0]);
        let burst = lightning_sparks(LIGHTNING_COLOURS[0], &mut dice);
        assert_eq!(burst.particles.len(), 150);
        assert_eq!(burst.ramp.at(128.0), LIGHTNING_COLOURS[0]);
    }

    #[test]
    fn the_light_is_a_ball_of_slices() {
        let slices: Vec<(f32, f32)> = maglite_slices().collect();
        assert_eq!(slices.len(), 21);
        assert_eq!(slices[0], (-25.0, 2_400.0_f32.sqrt()));
        assert_eq!(slices[10], (0.0, 55.0));
        assert_eq!(slices[20].0, 25.0);
    }

    #[test]
    fn a_lost_soul_trails_green_dots_from_its_wobble_and_beats_its_glow() {
        assert_eq!((beat(0.0), beat(0.15), beat(0.3)), (0.0, 0.5, 1.0));
        assert!((beat(0.65) - 0.5).abs() < 1e-5 && (beat(1.0)).abs() < 1e-5);
        assert_eq!(
            soul_glow(0.3),
            (28.0, [192.0 / 255.0, 1.0, 192.0 / 255.0, 1.0])
        );
        assert!(soul_wobble(0.4).iter().all(|o| o.abs() <= 5.0));
        let mut dice = Rng::of(21, 0x352, 9);
        let mut soul = LostSoul::new(1.0);
        let mut at = [0.0f32; 3];
        for _ in 0..30 {
            let from = at;
            at[0] += 150.0 * 0.025;
            soul.update(0.025, (from, at), &mut dice);
        }
        // A dot every 0.01 s, living 0.64 s: its trail lies behind it along its way.
        let dots = soul.system.particles.len();
        assert!((60..=76).contains(&dots), "{dots}");
        assert!(
            soul.system
                .particles
                .iter()
                .all(|p| p.place[0] <= at[0] + 5.0)
        );
        assert!(
            soul.system
                .particles
                .iter()
                .any(|p| p.place[0] < at[0] - 50.0)
        );
        assert_eq!(LostSoul::new(1.0).ramp().at(255.0)[1], 255.0 / 256.0);
        // A dryad ghost's dots are blue, its seconds endless.
        let ghost = LostSoul::dryad_ghost();
        assert_eq!(ghost.ramp().at(255.0)[2], 255.0 / 256.0);
        assert_eq!(ghost.ramp().at(255.0)[1], 60.0 / 256.0);
        for _ in 0..70 {
            soul.update(0.025, (at, at), &mut dice);
        }
        assert!(soul.done());
    }

    #[test]
    fn a_magic_prison_stands_a_column_of_lilac_glows() {
        let mut dice = Rng::of(23, 0x356, 11);
        let prison = magic_prison();
        let mut glows = System::new(prison.count);
        for _ in 0..120 {
            glows.update(0.025, &prison.layers);
            glows.emit(&prison.blocks, &prison.layers, prison.count, &mut dice);
        }
        // One every 0.05 s living 1.275 s: about 25 at once, in a column up to 100 high.
        let alive = glows.particles.len();
        assert!((20..=27).contains(&alive), "{alive}");
        assert!(glows.particles.iter().all(|p| p.place[0].abs() <= 2.0
            && p.place[1].abs() <= 2.0
            && p.place[2] >= -30.0
            && p.place[2] <= 130.0));
        assert!(glows.particles.iter().any(|p| p.place[2] > 50.0));
        assert_eq!(
            prison.ramps[0].at(255.0)[..3],
            [63.0 / 255.0, 63.0 / 255.0, 127.0 / 255.0]
        );
        assert_eq!(prison.ramps[0].at(0.0)[..3], [0.0; 3]);
    }

    #[test]
    fn a_fears_column_rises_as_it_fades_in_and_its_ring_spreads_over_and_over() {
        let mut fear = HellScream::new(25.0);
        assert_eq!(fear.ring().0, 10.0);
        for _ in 0..40 {
            fear.update(0.025);
        }
        // Whole after a second, its column 124 high, its ring at 80 and dimming.
        assert!((fear.fade - 1.0).abs() < 1e-3);
        let top = fear.column().last().map_or(0.0, |(height, _)| height);
        assert!((top - 124.0).abs() < 0.2, "{top}");
        assert!(fear.column().all(|(_, half)| (2.6..=18.0).contains(&half)));
        let (inner, outer, colour) = fear.ring();
        assert!((inner - 80.0).abs() < 0.1 && (outer - inner - 20.0).abs() < 1e-4);
        assert!(colour[0] < 1.0 && colour[0] > 0.7);
        for _ in 0..12 {
            fear.update(0.025);
        }
        // Past 100 it starts again at 10.
        assert!(fear.ring().0 < 20.0);
        for _ in 0..958 {
            fear.update(0.025);
        }
        assert!(!fear.done() && fear.fade < 1.0);
        for _ in 0..200 {
            fear.update(0.025);
        }
        assert!(fear.done());
    }

    #[test]
    fn a_summonings_six_objects_draw_a_burning_pentagram_in_its_circle() {
        let mut dice = Rng::of(24, 0x396, 12);
        let mut circle = DemonSummon::new(0);
        let mut side = DemonSummon::new(1);
        assert_eq!((circle.light(), side.light()), (SUMMON_LIGHT, 0.0));
        for _ in 0..80 {
            circle.update(0.025, &mut dice);
            side.update(0.025, &mut dice);
        }
        // The circle's glows lie on its radius; the side's on the line from its first point,
        // half way along it after 2 s of the 4 s of its turn.
        assert!(circle.system.particles.iter().all(|p| {
            let r = (p.place[0] * p.place[0] + p.place[1] * p.place[1]).sqrt();
            (r - SUMMON_RADIUS).abs() < 1.0
        }));
        let to = summon_point(1);
        assert!((side.emitter[0] - to[0]).abs() < 10.0 && (side.emitter[1] - to[1]).abs() < 10.0);
        assert!(side.system.particles.iter().all(|p| {
            // On the segment from (0, 285) to its second point: across it, under 1.
            let (a, b) = (summon_point(0), to);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let cross = ((p.place[0] - a[0]) * dy - (p.place[1] - a[1]) * dx).abs();
            cross / (dx * dx + dy * dy).sqrt() < 1.0
        }));
        // It emits for 8 s, its last glows dying 1.7 s after.
        for _ in 0..400 {
            circle.update(0.025, &mut dice);
        }
        assert!(circle.done());
        assert!(circle.ramp().at(0.0)[..3].iter().all(|c| *c < 0.01));
        assert_eq!(
            DemonSummon::new(10).ramp().at(250.0)[..3],
            [150.0 / 256.0, 100.0 / 256.0, 100.0 / 256.0]
        );
    }

    #[test]
    fn a_gate_up_raises_fifteen_threads_of_glows_and_breaks_them_up_as_it_fades() {
        let mut dice = Rng::of(1, 2, 2917);
        let mut gate = HellgateUp::new(1.0, &mut dice);
        assert_eq!(gate.threads.len(), 15);
        let first = &gate.threads[0].clone();
        assert_eq!((first.half, first.length), (20.0, 1000.0));
        assert!(first.foot[0].hypot(first.foot[1]) <= 50.0);
        assert!(gate.threads.iter().all(|thread| {
            let [a, b, c] = thread.rates;
            (0.8..=1.0).contains(&a) && (0.02..=0.0667).contains(&b) && (2.2..=4.7).contains(&c)
        }));
        // 50 glows up the first thread, every 6, its foot at the ground and swaying with the clock.
        let glows = gate.glows(first);
        assert_eq!(glows.len(), 50);
        assert_eq!(glows[1].place[2], 6.0);
        assert!(glows.iter().all(|glow| {
            (76.0 / 255.0..=140.0 / 255.0).contains(&glow.colour[0])
                && glow.colour[0] == glow.colour[1]
                && glow.colour[2] > glow.colour[0]
        }));
        let ([x, y, z], half) = gate.pool(first);
        assert_eq!(([x, y], z, half), (gate.sway(first, 0.0), 0.0, 90.0));
        let still = gate.sway(first, 100.0);
        assert!(gate.update(0.5));
        assert_ne!(gate.sway(first, 100.0), still);
        // A lower detail draws more glows of the same threads.
        let more = HellgateUp::new(2.2, &mut dice);
        assert_eq!(more.glows(&more.threads[0]).len(), 110);
        // Signalled, it fades by 0.07 a second, its threads gapped, and ends in 14.3 s.
        assert!(gate.threads.iter().all(|thread| gate.shows(thread)));
        gate.signalled = true;
        assert!(gate.update(7.0));
        assert!((gate.fade - 0.51).abs() < 1e-5);
        let thread = gate.threads[0].clone();
        assert!(gate.glows(&thread).len() < 50);
        gate.fade = 0.0;
        assert!(gate.threads.iter().all(|thread| !gate.shows(thread)));
        assert!(!gate.update(0.1));
    }

    #[test]
    fn a_gate_down_spins_its_rings_faster_as_they_shrink() {
        let mut dice = Rng::of(1, 2, 1161);
        let mut gate = HellgateDown::default();
        for _ in 0..40 {
            gate.update(0.05, &mut dice);
        }
        // Two hundred a second, living some 4 s.
        let count = gate.system.particles.len();
        assert!((350..=420).contains(&count), "{count}");
        let reds = gate
            .system
            .particles
            .iter()
            .filter(|p| p.layer == 0)
            .count();
        assert!(reds * 10 > count * 7, "{reds} of {count}");
        assert!(gate.system.particles.iter().all(|p| p.frame == p.layer));
        // A spark of 2 s turns at 0.5 + 2.5·2 a second, give or take its roll, sunk 8.
        let old = gate
            .system
            .particles
            .iter()
            .max_by(|a, b| b.life.total_cmp(&a.life))
            .unwrap();
        assert!((5.0..=5.8).contains(&old.spin), "{}", old.spin);
        assert!((-8.5..=-7.0).contains(&old.place[2]), "{}", old.place[2]);
        assert!((54.0..=86.0).contains(&old.size), "{}", old.size);
        let [red, yellow] = HellgateDown::ramps();
        assert!(red.at(255.0)[0] > 0.99 && red.at(255.0)[3] < 0.36);
        assert_eq!(yellow.at(255.0)[3], 0.0);
        assert_eq!(yellow.at(235.0)[3], 254.0 / 255.0);
        assert_eq!(HellgateDown::BLENDS, [Blend::Over, Blend::Add]);
    }

    #[test]
    fn a_gates_threads_and_eyes_follow_their_formulas() {
        let close = |got: f32, want: f32| (got - want).abs() < 1e-3;
        let mut waves = [[[0.0; 3]; 10]; 2];
        waves[0][0] = [5.0, 0.01, 1.0];
        waves[0][3] = [7.0, 0.03, 2.0];
        waves[1][0] = [6.0, 0.02, 0.5];
        waves[1][9] = [8.0, 0.005, 3.0];
        let thread = GateThread {
            half: 10.0,
            length: 600.0,
            foot: [12.0, -7.0],
            rates: [0.9, 0.05, 3.0],
            waves,
        };
        let mut gate = HellgateUp {
            threads: vec![thread.clone()],
            clock: 1.0,
            fade: 1.0,
            signalled: false,
        };
        assert!(gate.update(0.5));
        assert_eq!(gate.clock, 1.5);
        let tau: f32 = 1.5;
        // Its sway: its foot and its waves' sum.
        let [x, y] = gate.sway(&thread, 40.0);
        let want_x = 12.0 + 5.0 * (0.4 - tau).sin() + 7.0 * (1.2 - 2.0 * tau).sin();
        let want_y = -7.0 + 6.0 * (0.8 - 0.5 * tau).sin() + 8.0 * (0.2 - 3.0 * tau).sin();
        assert!(close(x, want_x) && close(y, want_y), "{x} {y}");
        // Its glows, 600/10 of them every 5 up, banded.
        let height = |k: usize| 5.0 * f32::from(u16::try_from(k).unwrap());
        let glows = gate.glows(&thread);
        assert_eq!(glows.len(), 60);
        for (k, glow) in glows.iter().enumerate() {
            let t = height(k);
            let q = 0.6 + 0.5 * (0.05 * t - 3.0 * tau).sin().powi(2);
            let red = (128.0 * q).floor() / 255.0;
            assert!(close(glow.place[2], t));
            assert_eq!(glow.colour, [red, red, (196.0 * q).floor() / 255.0, 1.0]);
            assert_eq!(
                [glow.place[0], glow.place[1]],
                gate.sway(&thread, glow.place[2])
            );
        }
        // Signalled: a thread blinks by its rates and the fade, and two gaps run up it.
        gate.signalled = true;
        for step in 0..200u16 {
            gate.clock = 0.1 * f32::from(step);
            gate.fade = 1.0 - 0.005 * f32::from(step);
            let (tau, open) = (gate.clock, 1.0 - gate.fade);
            let blink = 2.0 * (gate.fade - 0.5)
                + ((0.9 * tau).sin() + (0.05 * tau).sin() + (3.0 * tau).sin()) / 3.0;
            assert_eq!(gate.shows(&thread), blink >= 0.0, "{step}");
            let g = (150.0 * tau).rem_euclid(300.0);
            let h = (399.0 * tau).rem_euclid(300.0);
            let gapped =
                |t: f32| (g < t && t < g + 144.0 * open) || (h < t && t < h + 102.6 * open);
            let want: Vec<f32> = (0..60).map(height).filter(|&t| !gapped(t)).collect();
            let got: Vec<f32> = gate.glows(&thread).iter().map(|g| g.place[2]).collect();
            assert_eq!(got.len(), want.len(), "{step}");
            assert!(got.iter().zip(&want).all(|(got, want)| close(*got, *want)));
        }
        let pale = 160.0 / 255.0;
        assert_eq!(GATE_POOL_COLOUR, [pale, pale, 1.0, 1.0]);
        assert!(close(pale, 0.627));
        // The gate down's and the head's blocks, layers and ramps.
        let pi = std::f32::consts::PI;
        assert_eq!(
            HellgateDown::blocks()[1],
            Block {
                buoyancy: spread(4.0, 0.0),
                size: spread(140.0, 15.0),
                angle: spread(pi, pi),
                spin: spread(0.5, 0.15),
                interval: 0.005,
                frames: FRAME_OF_LAYER,
                ..Block::default()
            }
        );
        let [red, yellow] = HellgateDown::ramps();
        let c = |r: f32, g: f32, b: f32, a: f32| [r / 255.0, g / 255.0, b / 255.0, a / 255.0];
        assert_eq!(red.at(255.0), c(254.0, 9.0, 9.0, 89.0));
        assert_eq!(red.at(175.0), c(99.0, 4.0, 4.0, 254.0));
        assert_eq!(yellow.at(235.0), c(249.0, 208.0, 80.0, 254.0));
        assert_eq!(
            HellgateHead::layers()[0],
            Layer {
                life: -65.0,
                size: 12.0,
                ..Layer::default()
            }
        );
        assert_eq!(
            HellgateHead::blocks()[0],
            Block {
                buoyancy: spread(-30.0, 0.0),
                size: spread(25.0, 6.0),
                angle: spread(pi, pi),
                spin: spread(0.0, 1.0),
                velocity: spread([-30.0, 60.0, 0.0], [6.0; 3]),
                offset: spread([-22.0, -113.0, 30.0], [5.0; 3]),
                interval: 0.06,
                frames: 4,
                ..Block::default()
            }
        );
        assert_eq!(HellgateHead::ramp().at(235.0), c(254.0, 99.0, 99.0, 49.0));
        // The eyes at the clock 0.7: the large by `80(1 + 0.2 sin 0.945τ)`, both by the beat.
        let head = HellgateHead {
            clock: 0.7,
            fade: 0.5,
            ..HellgateHead::default()
        };
        let phase = 0.945 * 0.7;
        let b = beat(phase);
        let [eye, _] = head.eyes();
        assert!(close(eye.large.0, 80.0 * (1.0 + 0.2 * phase.sin()) * 0.5));
        assert_eq!(eye.small.0, 8.5);
        let reds = |base: f32| (base + 16.0 * b).round() / 255.0;
        assert_eq!(eye.large.1, [1.0, reds(48.0), reds(48.0), 1.0]);
        assert_eq!(eye.small.1, [1.0, reds(112.0), reds(112.0), 1.0]);
        assert!(eye.large.1[1] > 48.0 / 255.0);
    }

    #[test]
    fn a_gate_head_smokes_before_its_pulsing_eyes_and_goes_at_once_when_signalled() {
        let mut dice = Rng::of(1, 2, 1181);
        let mut head = HellgateHead::default();
        for _ in 0..100 {
            assert!(head.update(0.05, &mut dice));
        }
        // Some 65 puffs alive, rising and drifting toward the viewer and to the left.
        let count = head.system.particles.len();
        assert!((55..=70).contains(&count), "{count}");
        assert!(head.system.particles.iter().all(|p| p.frame < 4));
        let old = head
            .system
            .particles
            .iter()
            .min_by(|a, b| a.life.total_cmp(&b.life))
            .unwrap();
        assert!(old.place[0] < -22.0 && old.place[1] > -113.0 && old.place[2] > 30.0);
        let ramp = HellgateHead::ramp();
        assert_eq!(ramp.at(255.0)[3], 0.0);
        assert_eq!(ramp.at(235.0)[3], 49.0 / 255.0);
        // The eyes: at the clock 0 the large 80 and the small 17, their reds at the beat's foot.
        let still = HellgateHead::default();
        let [left, right] = still.eyes();
        assert_eq!(left.place, [-36.0, -257.0, 60.0]);
        assert_eq!(right.place, [57.0, -207.0, 60.0]);
        assert_eq!(left.large.0, 80.0);
        assert_eq!(left.small, (17.0, [1.0, 112.0 / 255.0, 112.0 / 255.0, 1.0]));
        assert_eq!(left.large.1, [1.0, 48.0 / 255.0, 48.0 / 255.0, 1.0]);
        // Signalled after 5 s, it goes at its next run.
        head.signalled = true;
        let puffs = head.system.particles.clone();
        assert!(!head.update(0.05, &mut dice));
        assert_eq!(head.system.particles, puffs);
        let mut early = HellgateHead {
            signalled: true,
            ..HellgateHead::default()
        };
        assert!(early.update(0.5, &mut dice));
        assert!((early.fade - 0.875).abs() < 1e-6);
        assert_eq!(early.eyes()[0].small.0, 17.0 * 0.875);
    }

    #[test]
    fn the_temple_doors_spikes_grow_stand_and_sink_at_the_signal() {
        let mut spikes = DoorSpikes::default();
        assert!(spikes.update(0.4));
        assert!((spikes.growth - 0.4).abs() < 1e-6);
        // A signal while they grow waits.
        spikes.signalled = true;
        assert!(spikes.update(0.7));
        assert_eq!(spikes.growth, 1.0);
        assert!(!spikes.sinking);
        assert!(spikes.update(0.1));
        assert!(spikes.sinking);
        assert_eq!(spikes.growth, 1.0);
        assert!(spikes.update(0.5));
        assert!((spikes.growth - 0.5).abs() < 1e-6);
        assert!(spikes.update(0.5));
        assert!(!spikes.update(0.01));
        // Unsignalled, they stand.
        let mut standing = DoorSpikes {
            growth: 1.0,
            ..DoorSpikes::default()
        };
        assert!(standing.update(5.0) && standing.growth == 1.0 && !standing.sinking);
        // Six of them, mirrored pairs along (1, 1), leaning in.
        let six = DoorSpikes::spikes();
        assert_eq!(six.len(), 6);
        let quarter = std::f32::consts::FRAC_PI_4;
        assert_eq!(
            six[0],
            DoorSpike {
                size: 7.0,
                offset: [6.5, 6.5],
                turn: 3.0 * quarter
            }
        );
        assert_eq!(
            six[3],
            DoorSpike {
                size: 9.7,
                offset: [-19.5, -19.5],
                turn: -quarter
            }
        );
        assert!((six[5].size - 12.4).abs() < 1e-5 && six[5].offset == [-32.5, -32.5]);
        assert_eq!((six[1].offset, six[1].turn), ([-6.5, -6.5], -quarter));
        assert_eq!((six[2].offset, six[2].turn), ([19.5, 19.5], 3.0 * quarter));
    }

    #[test]
    fn a_glyph_turns_and_its_rings_swirl_about_it_facing_the_camera() {
        let mut dice = crate::spawning::Script::new(vec![0, 32_767, 16_384, 0]);
        let mut glyph = UwGlyph::new(&mut dice);
        assert_eq!(glyph.rings[0], [-0.45, 15.0]);
        assert!((glyph.rings[1][0] - (-0.45 - 0.8 * 16_384.0 / 32_767.0)).abs() < 1e-6);
        assert_eq!(glyph.rings[1][1], 10.0);
        glyph.update(1.0);
        assert_eq!((glyph.clock, glyph.phase), (1.0, 1.0));
        glyph.update(6.0);
        assert!((glyph.phase - (7.0 - std::f32::consts::TAU)).abs() < 1e-5);
        assert_eq!(glyph.clock, 7.0);
        // The ring 0's nine points: 18 out, 20 under the rings' lift, from its turn on.
        let points = glyph.ring(0);
        let pi = std::f32::consts::PI;
        for (j, point) in points.iter().enumerate() {
            let share = f32::from(u8::try_from(j).unwrap()) / 9.0;
            let angle = (share - 0.45 * 7.0) * pi;
            assert!((point[0] - 18.0 * angle.cos()).abs() < 1e-3);
            assert!((point[1] - 18.0 * angle.sin()).abs() < 1e-3);
            assert_eq!(point[2], -20.0);
        }
        assert_eq!(glyph.ring(19)[0][2], 18.0);
        // Its band 3 to each side, across its way and the view's (0, −2, −1).
        let flat = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [3.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [5.0, 0.0, 0.0],
            [6.0, 0.0, 0.0],
            [7.0, 0.0, 0.0],
            [8.0, 0.0, 0.0],
        ];
        let band = UwGlyph::band(&flat);
        let n = [0.0, 3.0 / 5.0_f32.sqrt(), -6.0 / 5.0_f32.sqrt()];
        for (j, [plus, minus]) in band.iter().enumerate() {
            let x = f32::from(u8::try_from(j).unwrap());
            for k in 0..3 {
                let p = if k == 0 { x } else { 0.0 };
                assert!((plus[k] - (p + n[k])).abs() < 1e-5, "{j} {k}");
                assert!((minus[k] - (p - n[k])).abs() < 1e-5, "{j} {k}");
            }
        }
        // Along the ring's own arc: each pair across its way to the next point and the view's,
        // the last pair the one before's.
        let band = UwGlyph::band(&points);
        let across = |j: usize| {
            let (a, b) = (points[j], points[j + 1]);
            let way = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            // way × (0, −2, −1)
            let n = [-way[1] + 2.0 * way[2], way[0], -2.0 * way[0]];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            n.map(|v| 3.0 * v / length)
        };
        for (j, [plus, minus]) in band.iter().enumerate() {
            let n = across(j.min(7));
            for k in 0..3 {
                assert!((plus[k] - (points[j][k] + n[k])).abs() < 1e-4, "{j} {k}");
                assert!((minus[k] - (points[j][k] - n[k])).abs() < 1e-4, "{j} {k}");
            }
        }
        let tilted = [
            [0.0, 0.0, 0.0],
            [1.0, 2.0, 3.0],
            [3.0, 1.0, 5.0],
            [4.0, 4.0, 4.0],
            [6.0, 3.0, 7.0],
            [7.0, 7.0, 2.0],
            [9.0, 5.0, 1.0],
            [8.0, 9.0, 6.0],
            [11.0, 8.0, 3.0],
        ];
        let band = UwGlyph::band(&tilted);
        let [a, b] = [tilted[2], tilted[3]];
        let way = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let n = [-way[1] + 2.0 * way[2], way[0], -2.0 * way[0]];
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        for k in 0..3 {
            assert!(
                (band[2][0][k] - (a[k] + 3.0 * n[k] / length)).abs() < 1e-4,
                "{k}"
            );
        }
        // The two passes' offsets.
        let [first, second] = glyph_offsets(2.0);
        assert_eq!(first, [(0.57_f32).sin(), (0.386_f32).cos()]);
        assert_eq!(second, [(0.126_f32).sin(), (0.286_f32).cos()]);
        assert!(
            (UW_RING_COLOUR[0] - 0.392).abs() < 1e-3 && (UW_RING_COLOUR[1] - 0.294).abs() < 1e-3
        );
        assert!(
            (UW_GLOW_COLOUR[0] - 0.369).abs() < 1e-3 && (UW_GLOW_COLOUR[1] - 0.278).abs() < 1e-3
        );
        assert!((UW_GLYPH_GREY - 0.502).abs() < 1e-3);
    }

    #[test]
    fn the_glyphs_fire_glows_faintly_about_its_turning_sign() {
        let mut dice = Rng::of(1, 2, 1179);
        let mut fire = GlyphFire::default();
        for _ in 0..40 {
            fire.update(0.05, &mut dice);
        }
        // Some 113 glows at the detail 2, each still within its spread of 128 up.
        let count = fire.system.particles.len();
        assert!((105..=120).contains(&count), "{count}");
        assert!(fire.system.particles.iter().all(|p| {
            p.place[0].abs() <= 25.0
                && p.place[1].abs() <= 25.0
                && (83.0..=173.0).contains(&p.place[2])
                && p.velocity == [0.0; 3]
        }));
        assert!((fire.phase - 2.0).abs() < 1e-4);
        assert_eq!(
            GlyphFire::blocks()[0],
            Block {
                size: spread(20.0, 5.0),
                offset: spread([0.0, 0.0, 128.0], [25.0, 25.0, 45.0]),
                interval: 0.015,
                ..Block::default()
            }
        );
        assert_eq!(
            GlyphFire::layers()[0],
            Layer {
                life: -150.0,
                ..Layer::default()
            }
        );
        let ramp = GlyphFire::ramp();
        assert_eq!(ramp.at(255.0), [0.0; 4]);
        assert_eq!(ramp.at(215.0), [0.125, 0.011_718_75, 0.001_953_125, 0.0]);
        assert_eq!(ramp.at(55.0), [0.125, 0.042_968_75, 0.003_906_25, 0.0]);
    }

    #[test]
    fn an_element_stone_turns_its_signs_about_it_and_its_beam_jumps() {
        assert_eq!(
            [827, 828, 829, 830, 841, 939, 768].map(element_stone),
            [1, 2, 3, 4, 5, 6, 7].map(Some)
        );
        assert_eq!(element_stone(831), None);
        // A radian a second, a whole turn taken off past one.
        let mut stone = ElementStone::default();
        stone.update(1.0);
        assert!((stone.phase - 1.0).abs() < 1e-6);
        stone.update(6.0);
        assert!((stone.phase - (7.0 - std::f32::consts::TAU)).abs() < 1e-5);
        // The first sign 40 toward the viewer at the phase 0, the second a third of a turn on.
        let still = ElementStone::default();
        let ([x, y, z], across) = still.sign(0);
        assert!(x.abs() < 1e-5 && (y - 40.0).abs() < 1e-5 && (z - 210.0).abs() < 1e-5);
        assert!((across[0] - 1.0).abs() < 1e-6 && across[1].abs() < 1e-6);
        let ([x, y, _], _) = still.sign(1);
        let angle = std::f32::consts::TAU / 3.0;
        assert!((x - 40.0 * angle.sin()).abs() < 1e-4 && (y - 40.0 * angle.cos()).abs() < 1e-4);
        // A quarter turn on, the first sign at x 40, its across turned with it.
        let ([x, y, _], across) = ElementStone {
            phase: std::f32::consts::FRAC_PI_2,
        }
        .sign(0);
        assert!((x - 40.0).abs() < 1e-4 && y.abs() < 1e-4);
        assert!(across[0].abs() < 1e-4 && (across[1] + 1.0).abs() < 1e-4);
        // The colours: the signs' pale blue, the unholy symbol's red.
        assert!((ELEMENT_SIGN_COLOUR[0] - 0.627).abs() < 1e-3);
        assert!((ELEMENT_SIGN_COLOUR[1] - 0.627).abs() < 1e-3);
        assert_eq!(ElementStone::colours(1)[0], [1.0; 4]);
        assert_eq!(ElementStone::colours(7)[0][1], 64.0 / 255.0);
        assert_eq!(ElementStone::colours(6), ElementStone::colours(2));
        assert_eq!(ElementStone::beam_u(0.25), [0.25, 0.65]);
    }

    #[test]
    fn a_forge_element_shrinks_at_the_signal_and_the_air_asks_the_beam() {
        // Runs of a hundredth of a second each.
        let run = |element: &mut ForgeElement, hundredths: u32| {
            let mut asks = Vec::new();
            for _ in 0..hundredths {
                asks.push(element.update(0.01));
            }
            asks
        };
        let mut earth = ForgeElement::new(1);
        run(&mut earth, 205);
        assert!((earth.fade() - 1.0).abs() < 1e-6 && (earth.scale() - 1.0).abs() < 1e-6);
        // It waits until the signal, then shrinks to a twentieth in 2.375 s.
        run(&mut earth, 500);
        assert!(earth.shows() && (earth.scale() - 1.0).abs() < 1e-6);
        earth.signal();
        run(&mut earth, 240);
        assert!((earth.scale() - 0.05).abs() < 1e-6 && earth.fade() > 0.95);
        // Then it fades in 1.25 s, and ends at the next run.
        run(&mut earth, 126);
        assert!(!earth.shows() && earth.fade() == 0.0);
        let asks = run(&mut earth, 2);
        assert!(earth.ended() && asks.iter().all(|asks| *asks == ForgeAsks::default()));
        // The air quakes the screen from 2 s after its fading, harder and harder, and at 10 s
        // asks the beam with its hardest quake, 48, and ends.
        let mut air = ForgeElement::new(0);
        air.signal();
        run(&mut air, 365);
        assert!(!air.shows() && !air.ended());
        let asks = run(&mut air, 1050);
        let quakes: Vec<u32> = asks.iter().filter_map(|asks| asks.quake).collect();
        assert_eq!(quakes.first(), Some(&0));
        assert!(quakes.windows(2).all(|pair| pair[0] <= pair[1]));
        let beam = asks.iter().position(|asks| asks.beam).unwrap();
        assert_eq!(asks[beam].quake, Some(48));
        assert_eq!(asks.iter().filter(|asks| asks.beam).count(), 1);
        assert!(air.ended());
        // Its column's bright edge leads a tail dimming by 6 a pair around it.
        let edge = (0..FORGE_COLUMN_PAIRS)
            .find(|&pair| (earth.column_grey(pair) - 1.0).abs() < 1e-6)
            .unwrap();
        let after = (edge + 1) % FORGE_COLUMN_PAIRS;
        assert!((earth.column_grey(after) - 249.0 / 255.0).abs() < 1e-6);
        let before = (edge + FORGE_COLUMN_PAIRS - 1) % FORGE_COLUMN_PAIRS;
        assert!((earth.column_grey(before) - 75.0 / 255.0).abs() < 1e-6);
    }

    #[test]
    fn the_forge_beam_holds_six_seconds_and_rises_its_rings() {
        let mut dice = Rng::of(24, 0x394, 12);
        let mut beam = ForgeBeam::new();
        for _ in 0..25 {
            beam.update(0.01, &mut dice);
        }
        assert!((beam.fade() - 1.0).abs() < 1e-6);
        assert!((0.95..=1.05).contains(&beam.pulse()));
        for _ in 0..200 {
            beam.update(0.01, &mut dice);
        }
        // A ring every 0.5 s, living 0.85 s, rising ever faster from 70 up.
        assert!((1..=2).contains(&beam.system.particles.len()));
        assert!(
            beam.system
                .particles
                .iter()
                .all(|ring| ring.place[2] >= FORGE_BEAM_LIFT && ring.size == 20.0)
        );
        for _ in 0..385 {
            beam.update(0.01, &mut dice);
        }
        assert!(!beam.done() && beam.fade() < 1.0);
        for _ in 0..25 {
            beam.update(0.01, &mut dice);
        }
        assert!(beam.done());
    }

    #[test]
    fn a_spit_flies_its_arc_trailing_blobs_and_strikes_once_a_second() {
        let mut dice = Rng::of(24, 0x370, 12);
        let mut spit = Spit::new(false, ([0.0, 0.0, 120.0], [350.0, 0.0, 0.0]), &mut dice);
        assert!(spit.strikes() && !spit.strikes());
        let mut landed = None;
        for step in 0..200 {
            if spit.update(0.01, &mut dice) {
                landed = Some(step);
                break;
            }
        }
        // It lands in 0.83 to 1.11 s, at the end of its way.
        let step = landed.unwrap();
        assert!((83..=113).contains(&step), "{step}");
        let [x, y, z] = spit.place();
        assert!((x - 350.0).abs() < 1.0 && y.abs() < 1e-3 && z.abs() < 1.0);
        assert!(!spit.flies() && !spit.strikes());
        // Its blobs are green, but for the rare yellow ones, and fade out after it lands.
        assert!(!spit.system.particles.is_empty());
        assert!(spit.system.particles.iter().all(|blob| {
            let [r, g, b] = blob.colour;
            b == 0.0
                && (101.0 / 255.0..=165.0 / 255.0).contains(&g)
                && (r <= 94.0 / 255.0 || r >= 254.0 / 255.0)
        }));
        for _ in 0..60 {
            spit.update(0.01, &mut dice);
        }
        assert!(spit.done());
        // The crab queen's are red.
        let [r, g, b] = Spit::colour(true, &mut dice);
        assert!(r >= 194.0 / 255.0 && g <= 144.0 / 255.0 && b <= 144.0 / 255.0);
        // Its part, of the giant spider's set.
        assert!((0..50).all(|_| (991..=999).contains(&spit_part(&mut dice))));
    }

    #[test]
    fn a_body_part_hops_away_bouncing_and_lies_turned() {
        // A hop of 1 s at the speed 300, the height 50 and the rate 6.
        let mut hop = Hop::new(0.0, (1.0, 50.0, 6.0, 300.0));
        let mut along = 0.0;
        let mut bounces = 0;
        let mut highest: f32 = 0.0;
        for _ in 0..100 {
            let step = hop.update(0.01);
            along += step.moved[0];
            bounces += usize::from(step.bounced);
            highest = highest.max(step.lift);
        }
        // About 300·T/2 along its way, bouncing at each half turn of 6 radians a second (π/12,
        // 3π/12 … within 1 s: 2 crossings), never higher than its height.
        assert!((along - 150.0).abs() < 2.0, "{along}");
        assert_eq!(bounces, 2);
        assert!(highest <= 50.0 && highest > 40.0, "{highest}");
        // Its last frame past its time (the sum of the frames falls a little short of 1 s).
        hop.update(0.01);
        assert!(hop.update(0.01).lies);
        // A part thrown flies a while, turned, trailing puffs, then lies; it goes past its end.
        let mut dice = crate::spawning::Rng::of(50, 39, 1);
        let mut part = BodyPart::new(0.0, &mut dice);
        let mut place = [0.0_f32; 3];
        let mut puffs = 0;
        for _ in 0..200 {
            let step = part.update(0.01);
            let next = [
                place[0] + step.moved[0],
                place[1] + step.moved[1],
                step.lift,
            ];
            part.trail_on(0.01, (place, next), &mut dice);
            place = next;
            puffs = puffs.max(part.trail.particles.len());
        }
        assert!(part.lies() && puffs > 10 && part.turns()[0] >= 0.39);
        let turned = part.turns();
        part.update(0.5);
        assert_eq!(part.turns(), turned);
        for _ in 0..70 {
            part.update(1.0);
            part.trail_on(1.0, (place, place), &mut dice);
        }
        assert!(part.done());
    }

    #[test]
    fn the_changelings_ring_stands_its_columns_about_her_and_they_rise_and_go() {
        // The first at π − 0.5 from her, 200 off, truncated; the fifth and the ninth a quarter
        // and a half turn on.
        let places: Vec<_> = changeling_ring([1_000.5, 2_000.5]).collect();
        assert_eq!(places.len(), 16);
        assert_eq!(places[0], (0, [1_096.0, 1_824.0]));
        assert_eq!(places[4], (4, [824.0, 1_904.0]));
        assert_eq!(places[8], (8, [904.0, 2_176.0]));
        // A glow every 0.05 s for its first second, born about 10 above its place and rising.
        let mut dice = Rng::of(7, 8, 9);
        let mut column = ChangelingColumn {
            glows: System::at_factor(100, 1.0),
        };
        assert_eq!(column.pool(), Some([48.0 / 255.0, 1.0, 64.0 / 255.0, 1.0]));
        column.update(0.06, &mut dice);
        assert_eq!(column.glows.particles.len(), 1);
        let glow = column.glows.particles[0];
        assert!(glow.place[0].abs() <= 3.0 && glow.place[1].abs() <= 3.0);
        assert!((5.0..=15.5).contains(&glow.place[2]));
        assert!(glow.velocity[2] >= 12.0 && (3.0..=7.5).contains(&glow.size));
        for _ in 0..94 {
            column.update(0.01, &mut dice);
        }
        let born = column.glows.particles.len();
        assert!((19..=20).contains(&born), "{born}");
        assert!(column.glows.particles[0].velocity[2] > glow.velocity[2]);
        for _ in 0..20 {
            column.update(0.01, &mut dice);
        }
        assert!(column.glows.particles.len() <= 20 && !column.done());
        // It ends with its last glow, near 2.3 s.
        for _ in 0..90 {
            column.update(0.01, &mut dice);
        }
        assert!(!column.done());
        for _ in 0..20 {
            column.update(0.01, &mut dice);
        }
        assert!(column.done());
        // A run that brings its clock to its first second's end makes no glow.
        let mut late = ChangelingColumn {
            glows: System::at_factor(100, 1.0),
        };
        late.update(1.0, &mut dice);
        assert!(late.glows.particles.is_empty() && late.done());
        // Its pool fades from 1 s and is gone at 1.5 s.
        let mut pool = ChangelingColumn::default();
        pool.glows.clock = 1.25;
        assert_eq!(pool.pool().map(|pool| pool[3]), Some(127.0 / 255.0));
        pool.glows.clock = 1.5;
        assert_eq!(pool.pool(), None);
        // Its glows green at their birth and black at their death.
        let byte = |b: f32| b / 255.0;
        let colour = ChangelingColumn::glow_colour;
        assert_eq!(colour(255.0), [byte(47.0), byte(254.0), byte(63.0), 1.0]);
        assert_eq!(colour(128.5), [byte(24.0), byte(127.0), byte(32.0), 1.0]);
        assert_eq!(colour(-3.0), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn the_rundum_with_a_bows_ring_shrinks_about_its_shooter() {
        let mut ring = BowRundumRing::new([30.0, 0.0, 60.0]);
        let glows = ring.glows();
        assert_eq!(glows.len(), 50);
        // The last on the hand, the first a step past it, the 26th none.
        let [x, y, z] = glows[49].0;
        assert!((x - 30.0).abs() < 1e-3 && y.abs() < 1e-3 && (z - 60.0).abs() < 1e-6);
        assert!((glows[49].1 - 6.24).abs() < 1e-4 && (glows[0].1 - 6.5).abs() < 1e-4);
        assert!(glows[25].1.abs() < 1e-6);
        assert!((ring.star().1 - 32.5).abs() < 1e-4);
        ring.update(1.31);
        assert!(ring.done() && ring.star().1 == 0.0);
    }

    #[test]
    fn the_hardhits_ray_sight_spirals_its_motes_off_a_fading_line() {
        let mut ray = HardRay::new([-20.0, 0.0, 80.0], [20.0, 0.0, 80.0]);
        let motes: Vec<_> = ray.motes().collect();
        assert_eq!(motes.len(), 30);
        // The first at the start straight above it, the eighth a quarter turn on beside it.
        let ([x, y, z], size, colour) = motes[0];
        assert!((x + 20.0).abs() < 1e-4 && y.abs() < 1e-4 && (z - 83.0).abs() < 1e-4);
        assert_eq!(size, 3.0);
        assert!((colour[1] - 63.0 / 255.0).abs() < 1e-6 && colour[3] == 0.0);
        let ([_, y, z], ..) = motes[7];
        assert!((y.abs() - 3.0 * (7.0 * std::f32::consts::TAU / 30.0).sin().abs()).abs() < 1e-3);
        assert!(z < 83.0);
        // The line full, then at its third gone; the motes a little later.
        let (line, ..) = ray.line().expect("a line");
        assert_eq!(line.argb, 0xFFD0_D0FF);
        ray.update(0.34);
        assert!(ray.line().is_none() && !ray.done());
        ray.update(1.1);
        assert!(ray.done());
    }

    #[test]
    fn a_choir_fades_in_then_rises_black_wisps_over_its_beating_discs() {
        let mut dice = Rng::of(22, 0x3F3, 10);
        let mut choir = Choir::new(60.0, 3.0);
        assert_eq!(choir.base, 10.0);
        for _ in 0..40 {
            choir.update(0.025, &mut dice);
        }
        // A second of fading in, with no wisp yet.
        assert!(choir.fade < 1.0 + 1e-3 && choir.system.particles.is_empty());
        for _ in 0..41 {
            choir.update(0.025, &mut dice);
        }
        assert!(!choir.system.particles.is_empty());
        assert!(
            choir
                .system
                .particles
                .iter()
                .all(|p| p.place[0].abs() <= 10.0 && p.place[1].abs() <= 10.0 && p.place[2] >= 0.0)
        );
        let discs: Vec<(f32, f32)> = choir.discs().collect();
        assert_eq!(discs.len(), 5);
        assert_eq!(discs[4].0, 12.0);
        let t = choir.clock;
        assert!((discs[0].1 - 10.0 * (t.sin() + 10.0)).abs() < 1e-3);
        assert_eq!(Choir::WISP, [0.0, 0.0, 0.0, 1.0]);
        for _ in 0..200 {
            choir.update(0.025, &mut dice);
        }
        assert!(choir.done());
    }

    #[test]
    fn the_fire_skin_burns_flames_about_its_bearer() {
        let mut dice = Rng::of(14, 0x335, 2);
        let skin = fire_skin(true);
        assert_eq!(skin.texture, "PARTICLE_FIRE02");
        assert_eq!(fire_skin(false).texture, "PARTICLE_FIRE09");
        let mut flames = System::new(skin.count);
        for _ in 0..40 {
            flames.update(0.025, &skin.layers);
            flames.emit(&skin.blocks, &skin.layers, skin.count, &mut dice);
        }
        // A flame every 0.01 s, living up to 0.73 s but shrinking out at 50 a second: under 73.
        let alive = flames.particles.len();
        assert!((25..=73).contains(&alive), "{alive}");
        assert!(
            flames
                .particles
                .iter()
                .all(|p| p.place[0].abs() <= 15.0 && p.place[2] == 0.0)
        );
        // Born transparent, at its whitest 32 entries on, black at its death.
        assert_eq!(skin.ramps[0].at(255.0)[3], 0.0);
        assert_eq!(skin.ramps[0].at(223.0), [1.0, 1.0, 1.0, 1.0]);
        let death = skin.ramps[0].at(0.0);
        assert!(death[..3].iter().all(|c| *c < 0.02) && death[3] == 1.0);
    }

    #[test]
    fn a_fire_spirals_flame_burns_wide_and_orange_to_its_end() {
        let mut dice = Rng::of(16, 0x316, 4);
        let circle = fire_circle();
        assert_eq!(circle.texture, "PARTICLE_FIRE02");
        assert_eq!(circle.light, 300.0);
        let mut flames = System::new(circle.count);
        for _ in 0..40 {
            flames.update(0.025, &circle.layers);
            flames.emit(&circle.blocks, &circle.layers, circle.count, &mut dice);
        }
        // A flame every 0.01 s, of 20 to 60 shrinking at 70 a second: the smallest out by 0.29 s.
        let alive = flames.particles.len();
        assert!((25..=73).contains(&alive), "{alive}");
        assert!(flames.particles.iter().all(|p| p.place[0].abs() <= 7.0
            && p.place[1].abs() <= 7.0
            && p.place[2] == 0.0
            && p.size <= 60.0));
        // Born transparent, its orange whole 32 entries on and to its death.
        let orange = [1.0, 0.7, 0.5, 1.0];
        assert_eq!(circle.ramps[0].at(255.0)[3], 0.0);
        assert_eq!(circle.ramps[0].at(223.0), orange);
        assert_eq!(circle.ramps[0].at(0.0), orange);
    }

    #[test]
    fn a_meteor_falls_from_aside_bursts_and_leaves_its_crater_to_fade() {
        let mut dice = Rng::of(18, 0x337, 6);
        let mut meteor = Meteor::new(0.2, &mut dice);
        assert!(
            meteor
                .turns
                .iter()
                .all(|turn| (0.0..=std::f32::consts::TAU).contains(turn))
        );
        assert!(!meteor.update(0.1, &mut dice));
        assert_eq!(meteor.crater_alpha(), None);
        let mut steps = 0;
        while !meteor.update(0.025, &mut dice) {
            steps += 1;
            assert!(steps < 40, "it lands 0.625 s after its wait");
        }
        // It comes down from the side onto its place, its trail behind it.
        assert!((-1.0..=5.0).contains(&meteor.head[0]), "{:?}", meteor.head);
        assert!(meteor.system.particles.len() > 300);
        assert!(meteor.system.particles.iter().any(|p| p.place[2] > 250.0));
        assert_eq!(meteor.phase, MeteorPhase::Burning);
        assert_eq!(meteor.crater_alpha(), Some(1.0));
        // Its fire and smoke burn out in under 2 s; its crater lies 15 s and fades over 3.
        for _ in 0..80 {
            meteor.update(0.025, &mut dice);
        }
        assert!(matches!(meteor.phase, MeteorPhase::Lying(_)));
        for _ in 0..640 {
            meteor.update(0.025, &mut dice);
        }
        let alpha = meteor.crater_alpha().unwrap_or(0.0);
        assert!(
            matches!(meteor.phase, MeteorPhase::Fading(_)) && alpha < 1.0,
            "{alpha}"
        );
        for _ in 0..120 {
            meteor.update(0.025, &mut dice);
        }
        assert!(meteor.done());
        // The fire's ramp warms from grey; the smoke's greys.
        let [fire, smoke] = Meteor::ramps();
        assert_eq!(
            fire.at(255.0),
            [86.0 / 256.0, 86.0 / 256.0, 86.0 / 256.0, 255.0 / 256.0]
        );
        assert!(smoke.at(0.0).iter().all(|c| *c < 0.01));
    }

    #[test]
    fn the_purgatory_burns_wider_under_its_column_a_creatures_white() {
        let mut dice = Rng::of(17, 0x334, 5);
        let fire = hellfire(true);
        assert_eq!(fire.light, 200.0);
        assert_eq!(fire.layers, fire_circle().layers);
        let mut flames = System::new(fire.count);
        for _ in 0..40 {
            flames.update(0.025, &fire.layers);
            flames.emit(&fire.blocks, &fire.layers, fire.count, &mut dice);
        }
        assert!(
            flames
                .particles
                .iter()
                .all(|p| p.place[0].abs() <= 25.0 && p.place[1].abs() <= 25.0 && p.place[2] == 0.0)
        );
        assert!(flames.particles.iter().any(|p| p.place[0].abs() > 7.0));
        let creatures = hellfire(false);
        assert_eq!(creatures.texture, "PARTICLE_FIRE09");
        assert_eq!(creatures.ramps[0].at(0.0), [1.0; 4]);
        // Its column fades from its foot to nothing at its top, in its colour.
        let column = hellfire_column(false);
        assert_eq!(column.foot, [64.0 / 255.0, 64.0 / 255.0, 1.0]);
        assert_eq!(
            (column.height, column.alphas, column.tops),
            (200.0, [160.0, 128.0], [0.0; 2])
        );
    }

    #[test]
    fn the_gust_circles_rises_and_goes_in_the_grounds_colour() {
        assert_eq!(
            argb(GROUND_COLOURS[3]),
            [48.0 / 255.0, 64.0 / 255.0, 16.0 / 255.0, 1.0]
        );
        let mut dice = Rng::of(15, 0x33A, 3);
        let mut gust = Twister::new(5.0, &mut dice);
        assert_eq!(gust.puffs.len(), 250);
        assert!(gust.puffs.iter().all(|p| (30.0..=35.0).contains(&p.radius)
            && (0.0..=1.0).contains(&p.share)
            && (0.3..=4.0).contains(&p.spin)));
        // Its column at 100 by 3.4 s, standing to its 5 s, then 2 s of climbing.
        for _ in 0..140 {
            gust.update(0.025);
        }
        assert_eq!(gust.height, 100.0);
        for _ in 0..70 {
            gust.update(0.025);
        }
        assert!(gust.height > 100.0 && !gust.done());
        for _ in 0..80 {
            gust.update(0.025);
        }
        assert!(gust.done());
        // A puff at the top widens by 0.6 and grows to a half side of 21.
        let puff = Puff {
            angle: 0.0,
            radius: 30.0,
            share: 1.0,
            spin: 1.0,
            turn: 0.0,
        };
        assert_eq!(puff.at(100.0), ([48.0, 0.0, 100.0], 21.0));
    }

    #[test]
    fn the_battle_fog_puffs_for_its_seconds_and_lives_out() {
        let fog = battle_fog(0);
        assert_eq!(fog.ramps[0].at(255.0)[3], 0.0);
        assert_eq!(battle_fog(1).ramps[0].at(255.0)[0], 193.0 / 256.0);
        let mut dice = Rng::of(16, 0x364, 4);
        let mut puffs = System::new(fog.count);
        for _ in 0..400 {
            puffs.update(0.025, &fog.layers);
            puffs.emit(&fog.blocks, &fog.layers, fog.count, &mut dice);
        }
        // A puff every 0.3 s living 5.1 s: 17 alive, each a frame of the four.
        let alive = puffs.particles.len();
        assert!((16..=18).contains(&alive), "{alive}");
        assert!(
            puffs
                .particles
                .iter()
                .all(|p| p.frame < 4 && p.place[1].abs() <= 80.0)
        );
        for _ in 0..210 {
            puffs.update(0.025, &fog.layers);
        }
        assert!(puffs.particles.is_empty());
    }

    #[test]
    fn a_ring_of_frosts_object_strikes_bursts_and_stands_its_iceberg() {
        let mut dice = Rng::of(19, 0x348, 7);
        let mut ice = Iceberg::new(25.0, &mut dice);
        assert!(ice.model < 4 && (0.0..=std::f32::consts::TAU).contains(&ice.turn));
        let mut frames = std::collections::BTreeSet::new();
        for _ in 0..59 {
            ice.update(0.025, &mut dice);
            frames.insert(ice.frame);
        }
        // It strikes for 1.5 s, its frame of eight flickering; no sparks yet.
        assert!(ice.striking() && ice.sparks.particles.is_empty());
        assert!(frames.len() > 4 && frames.iter().all(|&frame| frame < 8));
        ice.update(0.025, &mut dice);
        ice.update(0.025, &mut dice);
        assert!(!ice.striking());
        assert_eq!(ice.sparks.particles.len(), 50);
        // Its sparks fall onto the ground and die within 1.7 s; it stands to its 25 s.
        for _ in 0..80 {
            ice.update(0.025, &mut dice);
        }
        assert!(ice.sparks.particles.is_empty() && !ice.done());
        for _ in 0..900 {
            ice.update(0.025, &mut dice);
        }
        assert!(ice.done());
        assert_eq!(Iceberg::ramp().at(255.0), [1.0, 1.0, 1.0, 0.0]);
        let mut odd = Iceberg::new(1.0, &mut dice);
        odd.frame = 5;
        assert_eq!(odd.strike(), (2, [1.0, 0.5]));
    }

    #[test]
    fn a_banishing_rune_pulses_warm_and_ends_with_its_seconds() {
        let (grey, bar, rays) = rune_colours(0.0);
        assert_eq!(grey, [128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 1.0]);
        assert_eq!(bar, [96.0 / 255.0, 48.0 / 255.0, 0.0, 1.0]);
        assert_eq!(rays[0], [16.0 / 255.0, 8.0 / 255.0, 0.0, 1.0]);
        // At its brightest the grey holds at 255.
        let (bright, ..) = rune_colours(std::f32::consts::FRAC_PI_2);
        assert_eq!(bright[0], 1.0);
        let mut dice = Rng::of(17, 0x325, 5);
        let mut rune = Rune::new(2.0);
        for _ in 0..40 {
            rune.update(0.025, &mut dice);
        }
        // A spark every 0.05 s living 0.51 s: some ten, rising.
        let alive = rune.sparks.particles.len();
        assert!((9..=11).contains(&alive), "{alive}");
        assert!(rune.sparks.particles.iter().all(|p| p.place[2] >= 0.0));
        assert!(!rune.done());
        for _ in 0..41 {
            rune.update(0.025, &mut dice);
        }
        assert!(rune.done());
    }

    #[test]
    fn a_flip_book_plays_once_over_a_particles_life() {
        assert_eq!(age_frame(255.0, 4), 0);
        assert_eq!(age_frame(127.5, 4), 7);
        assert_eq!(age_frame(0.0, 4), 15);
        assert_eq!(age_frame(-5.0, 2), 3);
    }

    #[test]
    fn the_bfgs_glows_pulse_against_one_another() {
        assert_eq!(
            bfg_greys(0.0),
            [127.0 / 255.0, 128.0 / 255.0, 254.0 / 255.0]
        );
        // A quarter of its period on: the first at its brightest, the second at its darkest.
        let quarter = bfg_greys(std::f32::consts::FRAC_PI_2 / 4.21);
        assert!((quarter[0] - 254.0 / 255.0).abs() < 1e-6, "{quarter:?}");
        assert!((quarter[1] - 1.0 / 255.0).abs() < 1e-6, "{quarter:?}");
    }

    #[test]
    fn a_fireball_leaves_its_flames_along_its_way_and_burns_out_after_its_hit() {
        let mut dice = Rng::of(7, 7, 8);
        let mut fireball = Firestrike::new();
        // A second at 160 a second along x, in frames of 0.05 s.
        let mut at = [0.0; 3];
        for _ in 0..20 {
            let to = [at[0] + 8.0, 0.0, 0.0];
            fireball.update(0.05, (at, to), &mut dice);
            at = to;
        }
        // One flame every 0.07 s, each living 0.73 s: some ten alive, along the way behind it.
        let alive = fireball.system.particles.len();
        assert!((9..=11).contains(&alive), "{alive}");
        assert!(
            fireball
                .system
                .particles
                .iter()
                .all(|flame| (40.0..=164.0).contains(&flame.place[0])),
            "{:?}",
            fireball.system.particles
        );
        // A hit: one flame more about its place, then none, and it ends with its last.
        fireball.hit();
        fireball.update(0.05, (at, at), &mut dice);
        assert_eq!(fireball.state, Flames::Out);
        let burst = fireball.system.particles.last().expect("the burst's flame");
        assert!((burst.place[0] - at[0]).abs() <= 16.0, "{burst:?}");
        for _ in 0..20 {
            fireball.update(0.05, (at, at), &mut dice);
        }
        assert!(fireball.done());
    }

    #[test]
    fn the_emperors_rays_crackle_for_their_time_and_flare_at_a_hit() {
        let mut dice = Rng::of(11, 5, 9);
        let mut emperor = Emperor::new();
        for _ in 0..50 {
            emperor.update(0.01, &mut dice);
        }
        // One ray every 0.005 s, each living 0.21 s: some 42 alive.
        let alive = emperor.system.particles.len();
        assert!((38..=44).contains(&alive), "{alive}");
        assert!((emperor.glow_half(0.5) - 12.0).abs() < 1e-6);
        // A hit: 2 s more, 1.75 times as large.
        emperor.flare();
        for _ in 0..150 {
            emperor.update(0.01, &mut dice);
        }
        assert!(emperor.emits() && (emperor.glow_half(0.0) - 17.5).abs() < 1e-6);
        for _ in 0..80 {
            emperor.update(0.01, &mut dice);
        }
        assert!(emperor.done());
        // Its ramp: black at death, (220, 220, 255) at birth.
        let ramp = Emperor::ramp();
        assert_eq!(ramp.at(0.0), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(
            ramp.at(255.0),
            [219.0 / 255.0, 219.0 / 255.0, 254.0 / 255.0, 1.0]
        );
    }

    #[test]
    fn a_burst_clouds_in_its_sets_colour_for_a_second() {
        assert_eq!(
            [0, 1, 2, 3, 4, 9].map(burst_colour),
            [
                0xFFAA_0000,
                0xFF00_AA00,
                0xFF11_1111,
                0xFF73_5623,
                0x80AB_BECD,
                0xFF00_0000
            ]
        );
        let cloud = burst_cloud(0xFF00_AA00);
        // Green at its birth, gone at its death.
        assert_eq!(cloud.ramp.at(255.0), [0.0, 170.0 / 255.0, 0.0, 1.0]);
        assert!(cloud.ramp.at(0.0)[3] < 0.01);
        let stream = cloud.stream.expect("a stream");
        let mut system = System::new(stream.count);
        let mut dice = Rng::of(1, 2, 3);
        let layers = std::slice::from_ref(&cloud.layer);
        let mut most = 0;
        for _ in 0..60 {
            system.update(1.0 / 60.0, layers);
            if system.clock < stream.until {
                system.emit(
                    std::slice::from_ref(&stream.block),
                    layers,
                    stream.count,
                    &mut dice,
                );
            }
            most = most.max(system.particles.len());
        }
        // A particle each 0.02 s for a second, none dying before 1.275 s.
        assert!((48..=50).contains(&most), "{most}");
        for _ in 0..90 {
            system.update(1.0 / 60.0, layers);
        }
        assert!(system.particles.is_empty());
    }

    #[test]
    fn a_poisons_strike_glows_green_about_its_bearer_by_its_size() {
        // A hero's 50: 1.5 growing by 15 a second, rising by 250, living 0.498 s.
        let few: Vec<[f32; 3]> = (0..10).map(|k| [k as f32, 0.0, 0.0]).collect();
        let glows = poison_glows(&few, 50.0);
        assert_eq!(glows.particles.len(), 10);
        let first = glows.particles[0];
        assert!((first.size - 1.5).abs() < 1e-6 && (first.buoyancy + 250.0).abs() < 1e-4);
        assert_eq!((first.velocity, first.life), ([0.0; 3], 255.0));
        assert!((glows.layer.size - 15.0).abs() < 1e-5 && glows.layer.life == -512.0);
        assert!(glows.blend == Blend::Whole && !glows.tinted && glows.light == 0.0);
        assert_eq!(glows.texture, "PARTICLE_GLOW03");
        // Of a body of many points, every ⌊V/300⌋th, 300 at the most.
        let many: Vec<[f32; 3]> = (0..1_000).map(|k| [k as f32, 0.0, 0.0]).collect();
        let glows = poison_glows(&many, 50.0);
        assert_eq!(glows.particles.len(), 300);
        assert_eq!(glows.particles[1].place, [3.0, 0.0, 0.0]);
        // Its ramp from (19, 126, 24) at its birth down to black.
        let at = |k: usize| glows.ramp.0[k].map(|c| (c * 255.0).round());
        assert_eq!(at(255), [19.0, 126.0, 24.0, 255.0]);
        assert_eq!(at(128), [10.0, 63.0, 12.0, 255.0]);
        assert_eq!(at(0), [0.0, 0.0, 0.0, 255.0]);
    }

    #[test]
    fn the_last_burnings_sparks_bounce_and_their_flames_and_scorch_fade() {
        // The goblins' red sparks, the ghoul's and the skeletons' flames, none for another.
        assert_eq!(
            [142, 73, 81, 76].map(burn_variant),
            [Some(0), Some(7), Some(8), None]
        );
        let mut dice = Rng::of(1, 2, 3);
        // One at each point, at most 500 (`0x767FB0`, #4149).
        let sparks = generic_sparks(&[[0.0, 0.0, 10.0]; 600], BURN_SPARKS, &mut dice);
        assert_eq!(sparks.particles.len(), GENERIC_PARTICLES);
        let points: Vec<[f32; 3]> = (0..300_u16).map(|k| [f32::from(k), 0.0, 0.0]).collect();
        let sparks = generic_sparks(&points, BURN_SPARKS, &mut dice);
        assert_eq!(sparks.particles.len(), 300);
        assert_eq!(sparks.particles[299].place, [299.0, 0.0, 0.0]);
        assert_eq!(sparks.ramp.at(255.0)[1], 64.0 / 255.0);
        // A spark that falls onto the ground bounces back up without loss.
        let mut system = System::new(1);
        system.particles.push(Particle {
            place: [0.0, 0.0, 0.5],
            velocity: [0.0, 0.0, -10.0],
            size: 5.0,
            life: 255.0,
            buoyancy: 0.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        });
        system.update_over(0.1, &[sparks.layer], Some(0.0));
        assert!(system.particles[0].velocity[2] > 0.0);
        assert!(
            death_flames(7).is_some() && death_flames(8).is_some() && death_flames(0).is_none()
        );
        // The scorch whole to 10 s, half at 11 s, gone at 12 s; its texture by the coin.
        assert_eq!(scorch_alpha(9.0), Some(1.0));
        assert_eq!(scorch_alpha(11.0), Some(0.5));
        assert_eq!(scorch_alpha(12.0), None);
        assert_eq!(scorch_texture(true), "fx_streaks02");
    }

    #[test]
    fn a_scripts_ring_of_sparks_rises_about_its_place_and_is_gone_in_two_and_a_half_seconds() {
        let mut dice = Rng::of(4, 5, 6);
        // The variant 1 in red: 150 on a ring of 25, rising ever faster, in the colour.
        let ring = generic_ring(RISING_RING, 0xFFFF_0000, &mut dice).unwrap();
        assert_eq!(ring.particles.len(), 150);
        assert_eq!(ring.ramp.at(128.0), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(ring.light, 150.0);
        for particle in &ring.particles {
            let [x, y, z] = particle.place;
            assert!(((x * x + y * y).sqrt() - 25.0).abs() < 1e-3 && z == 0.0);
            assert!((-90.0..=-10.0).contains(&particle.buoyancy));
        }
        // The variant 4: 500 tighter and smaller; another variant none.
        let spawn = generic_ring(SPAWN_RING, 0xFFFF_FFFF, &mut dice).unwrap();
        assert_eq!(spawn.particles.len(), GENERIC_PARTICLES);
        assert_eq!(spawn.particles[0].size, 7.0);
        assert!(generic_ring(10, 0xFFFF_FFFF, &mut dice).is_none());
        // They live 255 / 104 s.
        let mut system = System::new(150);
        system.particles = ring.particles;
        for _ in 0..24 {
            system.update_over(0.1, &[ring.layer], ring.ground);
        }
        assert!(!system.particles.is_empty());
        system.update_over(0.1, &[ring.layer], ring.ground);
        assert!(system.particles.is_empty());
    }

    #[test]
    fn a_scripts_smoke_puffs_rise_ever_faster_tinted_and_are_gone_in_1_275_seconds() {
        let mut dice = Rng::of(7, 8, 9);
        // The variant 10 in a grey: 25 about the place, of the colour's bytes over 256, tinted.
        let smoke = generic_smoke(0xFF80_8080, &mut dice);
        assert_eq!(smoke.particles.len(), 25);
        assert_eq!(smoke.ramp.at(255.0), [0.5, 0.5, 0.5, 0.996]);
        assert!(smoke.ramp.at(0.0)[3] < 0.01);
        assert!(smoke.tinted && smoke.light == 0.0 && smoke.blend == Blend::Over);
        for particle in &smoke.particles {
            let [x, y, z] = particle.place;
            assert!(x.abs() <= 15.0 && y.abs() <= 15.0 && z.abs() <= 4.0);
            assert!((-70.0..=-50.0).contains(&particle.buoyancy));
            assert!((7.0..=9.0).contains(&particle.size));
            assert_eq!(particle.velocity[2], 5.0);
        }
        // They rise, grow by 10 a second and live 255 / 200 s.
        let mut system = System::new(25);
        system.particles.clone_from(&smoke.particles);
        for _ in 0..12 {
            system.update(0.1, &[smoke.layer]);
        }
        let first = (smoke.particles[0], system.particles[0]);
        assert!(first.1.place[2] > first.0.place[2] + 30.0);
        assert!((first.1.size - first.0.size - 12.0).abs() < 1e-3);
        system.update(0.1, &[smoke.layer]);
        assert!(system.particles.is_empty());
    }

    #[test]
    fn a_gold_arrow_bobs_and_turns_under_a_helix_that_fades_in_and_out() {
        let mut dice = Rng::of(1, 2, 3);
        let mut beacon = Beacon::new(&mut dice);
        assert_eq!(beacon.arrow(), (0.0, 45.0));
        assert_eq!(beacon.light(), 100.0);
        // Half a cycle on (1.6 s): the helix whole, the arrow turned by 3.2 radians.
        for _ in 0..16 {
            beacon.update(0.1, &mut dice);
        }
        assert!(beacon.alpha() > 0.99);
        let (spin, height) = beacon.arrow();
        assert!((spin - 3.2).abs() < 1e-3 && (35.0..=55.0).contains(&height));
        // The ribbons: 50 segments each, a fifth of a radian and a quarter of a unit apart.
        let [flat, upright] = beacon.helix();
        assert_eq!((flat.len(), upright.len()), (50, 50));
        let [inner, outer] = flat[0];
        let radius = |[x, y, _]: [f32; 3]| x.hypot(y);
        assert!((radius(inner) - 15.0).abs() < 1e-3 && (radius(outer) - 19.0).abs() < 1e-3);
        assert!((upright[0][0][2] - upright[0][1][2] - 4.0).abs() < 1e-3);
        assert!((flat[1][0][2] - flat[0][0][2] - 0.25).abs() < 1e-4);
        // The cycle ends at 3.33 s, the helix starting again at its foot, 50 over the place.
        for _ in 0..18 {
            beacon.update(0.1, &mut dice);
        }
        assert!((beacon.helix()[0][0][0][2] - 50.0).abs() < 1.0);
        assert!((25.0..=175.0).contains(&beacon.light()));
    }

    #[test]
    fn the_glitter_wanders_within_ten_its_sparks_in_full_hues() {
        for step in 0..200 {
            let t = step as f32 * 0.137;
            let sparks = glitter(t, GLITTER_SPARKS[2]);
            assert_eq!(sparks.len(), 8);
            for spark in sparks {
                assert!(spark.offset.iter().all(|v| v.abs() <= 10.0));
                assert!((1.0..=3.0).contains(&spark.half));
                let peak = spark.colour.iter().copied().fold(0.0, f32::max);
                assert!((peak - 250.0 / 255.0).abs() < 1e-5);
                assert!(spark.colour.contains(&0.0));
            }
        }
        // The wheel runs on round its turn: blue at 0, yellow at a half, red at two thirds.
        assert_eq!(hue_colour(0.0, 1.0), [0.0, 0.0, 1.0]);
        assert_eq!(hue_colour(0.5, 1.0), [1.0, 1.0, 0.0]);
        assert_eq!(hue_colour(4.0 / 6.0, 1.0), [1.0, 0.0, 0.0]);
        let near_end = hue_colour(0.999, 1.0);
        assert!(near_end[2] == 1.0 && near_end[0] < 0.01);
        // A spark's hue turns once in two seconds of the game, its time running at half of them.
        let (now, later) = (glitter(3.0, 3), glitter(4.0, 3));
        assert!((now[0].colour[0] - later[0].colour[0]).abs() < 1e-4);
    }

    #[test]
    fn a_mouse_events_sparks_rise_as_high_as_25_at_half_the_value() {
        for step in 0..200 {
            let t = step as f32 * 0.137;
            let (event, glitter) = (event_sparks(t, 8), glitter(t, 8));
            for (spark, glint) in event.iter().zip(&glitter) {
                assert!((0.0..=25.0).contains(&spark.offset[2]));
                // The same wander across and along, and the same grey square.
                assert_eq!(spark.offset[..2], glint.offset[..2]);
                assert!((spark.half - glint.half).abs() < f32::EPSILON);
                let peak = spark.colour.iter().copied().fold(0.0, f32::max);
                assert!((peak - 125.0 / 255.0).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn a_ramp_runs_from_its_birth_to_its_death() {
        let ramp = flame_ramp();
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(close(ramp.at(255.0)[3], 90.0 / 255.0));
        // The 23rd entry, the next key's first, opaque, the 22nd a step short of it.
        assert!(close(ramp.at(255.0 - 22.0)[3], 1.0));
        assert!(ramp.at(255.0 - 21.0)[3] < 1.0);
        assert!(ramp.at(0.0).iter().all(|c| *c < 0.01));
    }

    #[test]
    fn a_risen_undeads_ring_rises_and_its_even_half_falls_back() {
        let burst = rise_ring();
        assert_eq!(burst.particles.len(), 75);
        let radius = |p: &Particle| p.place[0].hypot(p.place[1]);
        assert!(
            burst
                .particles
                .iter()
                .all(|p| (radius(p) - 17.5).abs() < 1e-3)
        );
        let mut system = System::new(75);
        system.particles = burst.particles.clone();
        for _ in 0..42 {
            system.update(1.0 / 60.0, &[burst.layer]);
        }
        // At 0.7 s the even ones stand at their highest, about 24.5, the odd ones at 49.
        let even = system.particles[0].place[2];
        let odd = system.particles[1].place[2];
        assert!((even - 24.5).abs() < 1.0, "{even}");
        assert!((odd - 49.0).abs() < 1.0, "{odd}");
        // All gone at 1.275 s.
        for _ in 0..36 {
            system.update(1.0 / 60.0, &[burst.layer]);
        }
        assert!(system.particles.is_empty());
    }

    #[test]
    fn a_vanishing_corpses_dust_leaves_its_points_and_fades() {
        let mut dice = Rng::of(0, 0, 9);
        let points: Vec<[f32; 3]> = (0..200_u8).map(|k| [0.0, 0.0, f32::from(k)]).collect();
        let burst = body_end(BodyEnd::Dust, &points, [0.0; 3], &mut dice);
        assert_eq!(burst.particles.len(), 150);
        assert!(
            burst
                .particles
                .iter()
                .zip(&points)
                .all(|(p, &at)| p.place == at && p.frame < 4)
        );
        assert!((burst.ramp.at(255.0)[3] - 0.5).abs() < 1e-3);
        assert!(
            body_end(BodyEnd::Dust, &[], [0.0; 3], &mut dice)
                .particles
                .is_empty()
        );
        let mut system = System::new(150);
        system.particles = burst.particles;
        for _ in 0..154 {
            system.update(1.0 / 60.0, &[burst.layer]);
        }
        assert!(system.particles.is_empty());
    }

    #[test]
    fn the_bodies_ends_burst_by_their_variants() {
        let mut dice = Rng::of(0, 0, 9);
        let points = vec![[0.0, 0.0, 10.0]; 600];
        let counts = [BodyEnd::Sparks, BodyEnd::Smoke, BodyEnd::Stone]
            .map(|end| body_end(end, &points, [0.0; 3], &mut dice).particles.len());
        assert_eq!(counts, [500, 250, 150]);
        // The sparks: blue-white to black, added whole, of a size of 2, rising by −5 ± 5; no
        // wind.
        let wind = [1.2, 0.0, 0.0];
        let sparks = body_end(BodyEnd::Sparks, &points, wind, &mut dice);
        assert_eq!(sparks.layer.wind, [0.0; 3]);
        assert_eq!(
            (sparks.texture, sparks.blend),
            ("PARTICLE_SPARK06", Blend::Whole)
        );
        assert_eq!(sparks.ramp.at(255.0), [0.8, 0.9, 1.0, 1.0]);
        assert!(
            sparks
                .particles
                .iter()
                .all(|p| p.size == 2.0 && (-10.0..=0.0).contains(&p.buoyancy) && p.frame == 0)
        );
        // The smoke: black at the alpha of its life, laid over, gone at 1.7 s.
        let smoke = body_end(BodyEnd::Smoke, &points, wind, &mut dice);
        assert_eq!(smoke.layer.wind, [0.0; 3]);
        assert_eq!(
            (smoke.texture, smoke.blend),
            ("PARTICLE_SMOKE03", Blend::Over)
        );
        assert_eq!(smoke.ramp.at(255.0), [0.0, 0.0, 0.0, 1.0]);
        assert!((smoke.ramp.at(128.0)[3] - 0.5).abs() < 0.01);
        // The dusts keep the wind of their start; the stone's pale green, smaller and slower than
        // the bone's.
        assert_eq!(
            body_end(BodyEnd::Dust, &points, wind, &mut dice).layer.wind,
            wind
        );
        let stone = body_end(BodyEnd::Stone, &points, wind, &mut dice);
        assert_eq!(stone.layer.wind, wind);
        assert!((stone.ramp.at(255.0)[1] - 0.684).abs() < 1e-3);
        assert!(
            stone
                .particles
                .iter()
                .all(|p| p.size == 7.0 && (-24.0..=-8.0).contains(&p.buoyancy))
        );
        assert_eq!(vertex_picks_at_most(&[400, 200], 150).len(), 150);
        assert_eq!(vertex_picks_at_most(&[400, 200], 150)[1], (0, 4));
    }

    #[test]
    fn a_fire_rises_and_dies_by_its_layers() {
        let fire = fire(10).unwrap();
        let mut system = System::new(fire.count);
        let mut dice = Rng::of(0, 0, 7);
        for _ in 0..60 {
            system.update(1.0 / 60.0, &fire.layers);
            system.emit(&fire.blocks, &fire.layers, fire.count, &mut dice);
        }
        // About 50 a second, the flames four in five.
        let flames = system.particles.iter().filter(|p| p.layer == 0).count();
        let smokes = system.particles.len() - flames;
        assert!(
            (40..=60).contains(&system.particles.len()),
            "{}",
            system.particles.len()
        );
        assert!(flames > smokes);
        // The flames rise.
        assert!(system.particles.iter().all(|p| p.velocity[2] > -1.0));
        // A flame lives 1.275 s.
        for _ in 0..90 {
            system.update(1.0 / 60.0, &fire.layers);
        }
        assert!(system.particles.iter().all(|p| p.layer == 1));
        assert_eq!(fire_variant(884), Some(12));
    }

    #[test]
    fn a_magic_fire_burns_three_layers_each_of_its_frame_by_their_rates() {
        let fire = fire(fire_variant(904).unwrap()).unwrap();
        assert_eq!((fire.layers.len(), fire.grid, fire.light), (3, 2, 230.0));
        assert!(fire.blends.iter().all(|&blend| blend == Blend::Whole));
        let mut system = System::new(fire.count);
        let mut dice = Rng::of(0, 0, 11);
        let mut born = [0_usize; 3];
        for _ in 0..600 {
            let before = system.particles.len();
            system.update(1.0 / 60.0, &fire.layers);
            let survived = system.particles.len();
            system.emit(&fire.blocks, &fire.layers, fire.count, &mut dice);
            for particle in &system.particles[survived..] {
                born[usize::from(particle.layer)] += 1;
            }
            assert!(survived <= before);
        }
        // Each particle takes its layer's frame.
        assert!(system.particles.iter().all(|p| p.frame == p.layer));
        // About 38 a second over 10 s, by the rates' shares 0.38, 0.16 and 0.46.
        let all: usize = born.iter().sum();
        assert!((360..=400).contains(&all), "{all}");
        let share = |k: usize| born[k] as f32 / all as f32;
        assert!((share(0) - 0.385).abs() < 0.06, "{born:?}");
        assert!((share(1) - 0.156).abs() < 0.05, "{born:?}");
        assert!((share(2) - 0.459).abs() < 0.06, "{born:?}");
        // The flames rise; the glows hang about the system's place, not their block's 20 up.
        assert!(
            system
                .particles
                .iter()
                .filter(|p| p.layer == 0)
                .all(|p| p.velocity[2] > 0.0)
        );
        let glows: Vec<_> = system.particles.iter().filter(|p| p.layer == 2).collect();
        assert!(!glows.is_empty() && glows.iter().all(|p| p.place[2].abs() < 2.0));
    }

    #[test]
    fn a_geyser_bursts_a_second_and_one_of_them_sounds() {
        let mut dice = Rng::of(0, 0, 3);
        let mut fire = fire(7).unwrap();
        let mut latch = false;
        let mut geyser = Geyser { clock: 1.5 };
        assert_eq!(
            geyser.update(0.4, &mut fire, &mut latch, &mut dice),
            Jet::Rests
        );
        assert_eq!(fire.blocks[0].interval, 0.1);
        // Below 1, the burst; its sound once, and none for another geyser while it bursts.
        assert_eq!(
            geyser.update(0.2, &mut fire, &mut latch, &mut dice),
            Jet::Bursts { sounds: true }
        );
        assert_eq!(fire.blocks[0].velocity.value[2], 200.0);
        let mut other = Geyser { clock: 0.5 };
        assert_eq!(
            other.update(0.1, &mut fire, &mut latch, &mut dice),
            Jet::Bursts { sounds: false }
        );
        // Past 0, at rest again 30 to 100 s on, the latch open.
        assert_eq!(
            geyser.update(1.0, &mut fire, &mut latch, &mut dice),
            Jet::Rests
        );
        assert!((30.0..=100.0).contains(&geyser.clock) && !latch);
    }

    #[test]
    fn a_creature_bleeds_by_its_class_its_set_and_its_type() {
        assert!(bleeds(30, 1, 0) && bleeds(36, 2, 1) && bleeds(44, 3, 2));
        // No undead, no set of bones nor of none, no dragon.
        assert!(!bleeds(30, 5, 0) && !bleeds(30, 1, 3) && !bleeds(30, 1, 4));
        assert!(!bleeds(52, 1, 0) && !bleeds(1, 1, 0));
    }

    #[test]
    fn a_blood_fountain_spurts_five_seconds_then_dries_up() {
        let mut dice = Rng::of(9, 0, 8);
        let mut fountain = BloodFountain::new(0);
        assert_eq!(
            fountain.ramp.at(255.0),
            [255.0 / 256.0, 12.0 / 256.0, 0.0, 1.0]
        );
        let place = ([0.0, 0.0, 50.0], [0.0, 0.0, 50.0]);
        for _ in 0..50 {
            fountain.update(0.1, place, ([0.0, 0.0, 1.0], 0.0), &mut dice);
        }
        assert_eq!(fountain.strength, 1.0);
        // A drop every 0.005 s living 1.42 s, unless the ground takes it first.
        let count = fountain.system.particles.len();
        assert!((200..=284).contains(&count), "{count}");
        assert!(fountain.system.particles.iter().all(|p| p.place[2] > 0.0));
        fountain.update(0.1, place, ([0.0, 0.0, 1.0], 0.0), &mut dice);
        assert!((fountain.strength - 0.95).abs() < 1e-4);
        for _ in 0..19 {
            fountain.update(0.1, place, ([0.0, 0.0, 1.0], 0.0), &mut dice);
        }
        assert!(fountain.done());
    }

    #[test]
    fn a_death_spurts_in_one_case_of_ten_and_a_marked_one_in_three() {
        struct Roll(u32);
        impl Dice for Roll {
            fn below(&mut self, n: u32) -> u32 {
                assert_eq!(n, 101);
                self.0
            }
        }
        let spurts = |roll, marked| spurts_at_death(&mut Roll(roll), marked);
        assert!(spurts(9, false) && !spurts(10, false));
        assert!(spurts(10, true) && spurts(29, true) && !spurts(30, true));
    }

    #[test]
    fn a_blood_fountain_bleeds_the_colour_of_its_set() {
        assert_eq!(
            BloodFountain::blood(1).at(255.0)[..2],
            [12.0 / 256.0, 255.0 / 256.0]
        );
        assert_eq!(BloodFountain::blood(2).at(255.0)[..2], [12.0 / 256.0; 2]);
        // Its death one entry short of its last key, transparent black.
        assert!(BloodFountain::blood(0).at(0.0).iter().all(|c| *c < 0.01));
        let mut dice = Rng::of(1, 2, 3);
        let sounds: std::collections::HashSet<u32> =
            (0..50).map(|_| blood_sound(&mut dice)).collect();
        assert_eq!(sounds.len(), 2);
    }

    #[test]
    fn a_dragons_breath_burns_from_its_head_after_its_wait_and_lays_fires() {
        let mut dice = Rng::of(5, 2, 852);
        let mut fire = DragonFire::new(dragon_fire_variant(88), &mut dice);
        assert_eq!(fire.variant, 2);
        let head = ([0.0, 0.0, 200.0], [0.0, 0.0, 200.0]);
        let mut laid = 0;
        for _ in 0..14 {
            laid += u32::from(fire.update(0.1, head, [0.0, -1.0, 0.0], &mut dice));
        }
        // Nothing for 1.5 s.
        assert!(!fire.burns() && fire.system.particles.is_empty() && laid == 0);
        for _ in 0..11 {
            laid += u32::from(fire.update(0.1, head, [0.0, -1.0, 0.0], &mut dice));
        }
        // Then a jet along the head's −y, at most 0.2 s long, and a fire every 0.3 s.
        assert!(fire.burns() && !fire.system.particles.is_empty());
        assert!(fire.system.particles.iter().all(|p| p.place[1] < 10.0));
        assert!(fire.system.particles.iter().all(|p| p.place[1] > -260.0));
        assert!((3..=4).contains(&laid), "{laid}");
        for _ in 0..16 {
            fire.update(0.1, head, [0.0, -1.0, 0.0], &mut dice);
        }
        assert!(fire.done());
    }

    #[test]
    fn a_fire_on_the_ground_burns_two_seconds_and_dies_down() {
        let mut dice = Rng::of(5, 3, 923);
        let mut fire = GroundFire::new(0);
        for _ in 0..20 {
            fire.update(0.1, &mut dice);
        }
        let count = fire.system.particles.len();
        assert!((45..=51).contains(&count), "{count}");
        assert!(
            fire.system
                .particles
                .iter()
                .all(|p| p.place[0].abs() <= 50.0 && p.place[2] == 0.0)
        );
        assert!(!fire.done());
        for _ in 0..26 {
            fire.update(0.1, &mut dice);
        }
        assert!(fire.done());
        assert_eq!(GroundFire::ramp().at(255.0), [0.0; 4]);
        assert_eq!(GroundFire::ramp().at(128.0)[0], 200.0 / 256.0);
    }

    #[test]
    fn the_breath_bounces_every_third_of_pi_and_leaves_a_narrower_fire_and_sparks() {
        // Its bounces at π/6 + kπ/3: 0.52, 1.57 and 2.62 s.
        let bounces: Vec<u32> = (1..=300_u16)
            .filter(|&k| breath_bounced(f32::from(k - 1) / 100.0, f32::from(k) / 100.0))
            .map(u32::from)
            .collect();
        assert_eq!(bounces, [53, 158, 262]);
        // Its fire of the variant 1: the flame shorter and narrower, the light 100.
        let fire = breath_small_fire();
        let variant_2 = small_fire();
        assert_eq!(fire.layers[0].life, -200.0);
        assert_eq!(fire.layers[0].size, 15.0);
        assert_eq!(fire.layers[1], variant_2.layers[1]);
        assert_eq!(fire.blocks[0].size, spread(0.5, 0.2));
        assert_eq!(fire.blocks[0].velocity, spread([0.0; 3], [0.2; 3]));
        assert_eq!(fire.blocks[0].offset, spread([0.0; 3], [4.0, 0.0, 0.0]));
        assert_eq!(fire.blocks[0].buoyancy, variant_2.blocks[0].buoyancy);
        assert_eq!(fire.blocks[1].size, spread(1.0, 0.5));
        assert_eq!(fire.blocks[1].spin, spread(0.0, 0.5));
        assert_eq!(fire.blocks[1].velocity, spread([0.0; 3], [0.3; 3]));
        assert_eq!(fire.blocks[1].buoyancy, variant_2.blocks[1].buoyancy);
        assert_eq!(fire.light, 100.0);
        let peak = |fire: &Fire| {
            (145..=255_u8)
                .map(|life| fire.ramps[1].at(f32::from(life))[3])
                .fold(0.0, f32::max)
        };
        assert!((peak(&fire) - 0.496).abs() < 0.01 && (peak(&variant_2) - 0.996).abs() < 0.01);
        assert_eq!(
            (fire.texture, fire.count),
            (variant_2.texture, variant_2.count)
        );
        // Its sparks: 80, white at birth, falling to black, added whole, its light 200.
        let sparks = bounce_sparks(&mut Rng::of(9, 9, 1009));
        assert_eq!(sparks.particles.len(), 80);
        assert_eq!(sparks.blend, Blend::Whole);
        assert_eq!(sparks.light, 200.0);
        assert_eq!((sparks.layer.life, sparks.layer.size), (-200.0, -2.0));
        assert!((sparks.ramp.at(255.0)[0] - 254.0 / 255.0).abs() < 1e-6);
        let orange = sparks.ramp.at(155.0);
        let expected = [254.0 / 255.0, 129.0 / 255.0, 74.0 / 255.0];
        assert!(
            (0..3).all(|c| (orange[c] - expected[c]).abs() < 0.01),
            "{orange:?}"
        );
        assert!(sparks.ramp.at(0.0)[0] < 0.01);
        let all = |test: &dyn Fn(&Particle) -> bool| sparks.particles.iter().all(test);
        let most = |value: &dyn Fn(&Particle) -> f32| {
            sparks.particles.iter().map(value).fold(0.0, f32::max)
        };
        assert!(all(&|p| p.place[0].abs() <= 7.0
            && p.place[1].abs() <= 7.0
            && p.place[2] == 0.0));
        assert!(most(&|p| p.place[0].abs()) > 3.0 && most(&|p| p.place[1].abs()) > 3.0);
        assert!(all(&|p| (80.0..=200.0).contains(&p.velocity[2])));
        assert!(all(&|p| (70.0..=150.0).contains(&p.buoyancy)));
        assert!(all(&|p| (5.0..=9.0).contains(&p.size)));
        let pi = std::f32::consts::PI;
        assert!(all(&|p| (0.0..=2.0 * pi).contains(&p.angle)) && most(&|p| p.angle) > pi);
    }

    #[test]
    fn deep_lava_bursts_throw_a_rock_in_an_arc_that_lays_a_small_fire() {
        assert!(deep_lava(5, [-10, -5, -2, -30]));
        assert!(!deep_lava(5, [-10, -5, -1, -30]) && !deep_lava(1, [-10; 4]));
        assert!(!deep_lava(8, [-10; 4]));
        let mut dice = Rng::of(4, 8, 877);
        let mut burst = LavaBurst::new(&mut dice);
        let mut highest = 0.0_f32;
        let mut seconds = 0.0;
        while !burst.update(0.05, &mut dice) {
            highest = highest.max(burst.place()[2]);
            seconds += 0.05;
            assert!(seconds < 3.0);
        }
        // 1.7 to 2.5 s up to 80 to 180 high, 150 to 250 away.
        assert!((1.6..=2.6).contains(&seconds), "{seconds}");
        assert!((79.0..=181.0).contains(&highest), "{highest}");
        // Past the way's end by the last run's step, under it a little: the fire goes on the ground.
        let [x, y, z] = burst.place();
        assert!(
            (149.0..=260.0).contains(&x.hypot(y)) && z < 1.0,
            "{x} {y} {z}"
        );
        assert!(!burst.flies() && !burst.done());
        assert_eq!(
            LavaBurst::ramp().at(255.0),
            [127.0 / 255.0, 49.0 / 255.0, 9.0 / 255.0, 1.0]
        );
        let mut flames = LavaFlames::new(&mut dice);
        assert_eq!(flames.system.particles.len(), 5);
        for _ in 0..40 {
            flames.update(0.05);
        }
        assert!(flames.done());
    }

    #[test]
    fn an_arrows_fire_sparks_along_its_shaft_and_lights_by_its_share() {
        let mut dice = Rng::of(7, 9, 796);
        let mut sparks = ArrowSparks::of_weapon(crate::arrows::Element::Fire, 0.5).unwrap();
        assert!(ArrowSparks::of_weapon(crate::arrows::Element::Magic, 0.5).is_none());
        assert_eq!(sparks.light(), 300.0);
        // An arrow's are of the share 0 whatever its element's: of the size 2, its fire's light 200.
        let arrow = ArrowSparks::of_arrow(crate::arrows::Element::Fire).unwrap();
        assert_eq!(arrow.light(), 200.0);
        assert_eq!(arrow.block().size, spread(2.0, 0.0));
        assert_eq!(arrow.layer().size, 10.0);
        // A weapon's in thousandths, truncated.
        let weapon = ArrowSparks::of_weapon(crate::arrows::Element::Poison, 0.4129).unwrap();
        assert!((weapon.share - 0.412).abs() < 1e-6);
        let shaft = (
            [[0.0, 0.0, 50.0], [60.0, 0.0, 50.0]],
            [[0.0, 0.0, 50.0], [60.0, 0.0, 50.0]],
        );
        for _ in 0..10 {
            sparks.update(0.05, shaft, &mut dice);
        }
        // A spark every 0.1 s, living 0.425 s, on the shaft.
        let count = sparks.system.particles.len();
        assert!((4..=5).contains(&count), "{count}");
        assert!(
            sparks
                .system
                .particles
                .iter()
                .all(|p| (0.0..=60.0).contains(&p.place[0]) && p.place[2] == 50.0)
        );
        assert_eq!(
            sparks.colour(255.0),
            [1.0, 136.0 / 255.0, 68.0 / 255.0, 1.0]
        );
    }

    #[test]
    fn a_burning_bone_burns_white_half_a_second_and_its_flames_rise() {
        let mut dice = Rng::of(7, 8, 788);
        let mut bone = BurningBone::new(0.0, 0);
        assert_eq!(bone.grey, 1.0);
        assert_eq!(BurningBone::new(20.0, 0).grey, 55.0 / 255.0);
        let at = ([0.0, 0.0, 100.0], [0.0, 0.0, 100.0]);
        for _ in 0..10 {
            bone.update(0.05, at, &mut dice);
        }
        assert!(!bone.system.particles.is_empty());
        assert!(bone.system.particles.iter().all(|p| p.velocity[2] > 0.0));
        for _ in 0..12 {
            bone.update(0.05, at, &mut dice);
        }
        assert!(bone.done());
    }

    #[test]
    fn a_blaze_burns_a_third_of_the_bones_its_burns_seconds_and_half_a_second_more() {
        // Each of the 50 bones of a roll of 0 burns: rolls of 0, 1 and 2 by turns, a third.
        let rolls: Vec<u32> = (0..50).collect();
        let mut dice = crate::spawning::Script::new(rolls);
        let bones = blaze_bones(&mut dice);
        assert_eq!(dice.taken(), 50);
        assert_eq!(bones, (0..50).step_by(3).collect::<Vec<_>>());
        // The Dwarf's 1085 at the level 1: 3 seconds, flames of 12 in the grey 135 for 3.5 s.
        let mut bone = BurningBone::blaze(3.0);
        assert_eq!(bone.grey, 135.0 / 255.0);
        assert_eq!(bone.size, 12.0);
        let mut dice = Rng::of(7, 8, 788);
        let at = ([0.0, 0.0, 100.0], [0.0, 0.0, 100.0]);
        for _ in 0..69 {
            bone.update(0.05, at, &mut dice);
        }
        assert!(bone.burning);
        bone.update(0.05, at, &mut dice);
        bone.update(0.05, at, &mut dice);
        assert!(!bone.burning);
        assert_eq!(BurningBone::blaze(0.29).clock, -0.2);
        assert_eq!(BurningBone::blaze(-1.0).clock, 0.0);
    }

    #[test]
    fn a_line_of_glows_has_a_glow_a_unit_over_its_density_from_its_start() {
        let line = GlowLine {
            density: 0.5,
            half: 2.0,
            argb: 0x40FF_8844,
        };
        let points = line.points([0.0; 3], [10.0, 0.0, 0.0]);
        assert_eq!(points.len(), 5);
        assert_eq!(points[0], [0.0; 3]);
        assert_eq!(points[4], [8.0, 0.0, 0.0]);
        // A line of no length still has its one glow.
        assert_eq!(line.points([1.0; 3], [1.0; 3]), vec![[1.0; 3]]);
        assert_eq!(
            line.colour(),
            [1.0, 136.0 / 255.0, 68.0 / 255.0, 64.0 / 255.0]
        );
    }

    #[test]
    fn a_line_of_glows_runs_over_the_bones_found() {
        assert!(glow_segments(0).is_empty());
        assert_eq!(glow_segments(1), &[(0, 0)]);
        assert_eq!(glow_segments(2), &[(0, 1)]);
        assert_eq!(glow_segments(3), &[(0, 1), (1, 2)]);
    }

    #[test]
    fn the_staff_the_lightsabers_and_the_glittering_wings_draw_their_own() {
        assert_eq!(own_glows(SERAPHIM_STAFF, 0, None).lines.len(), 1);
        assert_eq!(own_glows(LIGHTSABER, 0, None).lines.len(), 2);
        // A type derived from the lightsaber, not one of its model alone.
        assert_eq!(own_glows(2296, LIGHTSABER, None).lines.len(), 2);
        assert_eq!(own_glows(3073, 0, None), OwnGlows::default());
        assert!(own_glows(3111, 0, Some(GLITTERING_WINGS)).glitters);
        assert!(!own_glows(4018, 0, Some(3)).glitters);
    }

    #[test]
    fn a_glitter_is_white_of_a_half_side_of_3_to_4() {
        let mut low = crate::spawning::Script::new(vec![0]);
        let mut high = crate::spawning::Script::new(vec![32_767]);
        assert_eq!(wings_glitter(&mut low).half, 3.0);
        assert_eq!(wings_glitter(&mut high).half, 4.0);
        assert_eq!(wings_glitter(&mut low).colour(), [1.0; 4]);
        assert_eq!(BLUE_GLOW.colour()[2], 1.0);
    }

    #[test]
    fn a_raised_creatures_ring_turns_once_and_its_lines_stand_and_fade() {
        let mut dice = Rng::of(3, 5, 924);
        let mut ring = Reanimate::new();
        for _ in 0..13 {
            ring.update(0.05, &mut dice);
        }
        // Some 0.63 s of a line every 0.004 s, on the circle of 25, none moving.
        let count = ring.system.particles.len();
        assert!((140..=170).contains(&count), "{count}");
        assert!(ring.system.particles.iter().all(|p| {
            let r = p.place[0].hypot(p.place[1]);
            (r - 25.0).abs() < 0.01 && p.place[2] == 0.0
        }));
        assert!(!ring.done());
        for _ in 0..60 {
            ring.update(0.05, &mut dice);
        }
        assert!(ring.done());
        let ramp = Reanimate::ramp();
        assert_eq!(ramp.at(255.0)[3], 0.0);
        assert_eq!(ramp.at(200.0), [100.0 / 256.0, 100.0 / 256.0, 1.0, 1.0]);
    }

    #[test]
    fn a_blast_burns_for_0_8_s_and_its_scorch_lies_15_s() {
        let mut dice = Rng::of(1, 2, 794);
        let mut mine = Explosion::new(false, &mut dice);
        assert_eq!(mine.flames(), 0);
        assert_eq!(mine.ring(), None);
        for _ in 0..16 {
            mine.update(0.05, &mut dice);
        }
        // A flame every 0.02 s over 0.8 s, none dead yet.
        let count = mine.system.particles.len();
        assert!((38..=42).contains(&count), "{count}");
        assert!(!mine.strikes());
        let mut steps = 0;
        while !mine.done() {
            mine.update(0.05, &mut dice);
            steps += 1;
        }
        // Whole until 10 s, then 5 s of fading: 14.2 s past its first 0.8.
        assert!((280..=290).contains(&steps), "{steps}");
        let trap = Explosion::new(true, &mut dice);
        assert_eq!((trap.flames(), trap.ring()), (1, Some(10.0)));
    }

    #[test]
    fn a_mine_puffs_once_and_flashes_two_tenths_in_every_1_7_s() {
        let mut dice = Rng::of(5, 6, 1153);
        let mut mine = DwarfMine::new(&mut dice);
        mine.update(0.05, &mut dice);
        assert_eq!(mine.system.particles.len(), 20);
        let mut flashing = 0;
        for _ in 0..340 {
            mine.update(0.05, &mut dice);
            flashing += usize::from(mine.flashes());
        }
        // 17 s: ten flashes of four or five frames each.
        assert!((36..=50).contains(&flashing), "{flashing}");
        assert!(mine.system.particles.is_empty());
    }

    #[test]
    fn a_trampling_horses_floops_stand_on_their_circle_while_it_runs() {
        let mut dice = Rng::of(8, 9, 1077);
        let mut floops = HorseFloops::new();
        for _ in 0..10 {
            floops.update(0.05, true, &mut dice);
        }
        // 400 a second over half a second, all on the whole circle.
        let count = floops.system.particles.len();
        assert!((195..=205).contains(&count), "{count}");
        assert!(
            floops
                .system
                .particles
                .iter()
                .all(|p| { (p.place[0].hypot(p.place[1]) - FLOOPS_RADIUS).abs() < 0.1 })
        );
        // The trample over, none more come, and those there die within 1.7 s.
        for _ in 0..40 {
            floops.update(0.05, false, &mut dice);
        }
        assert!(floops.system.particles.is_empty());
    }

    #[test]
    fn the_mines_sign_stands_its_tongues_on_the_arc_of_the_mines_left() {
        let mut dice = Rng::of(8, 9, 1154);
        let mut sign = MineSign::new();
        for _ in 0..20 {
            sign.update(0.05, 0.25, &mut dice);
        }
        // 200 a second times a quarter over a second.
        let count = sign.system.particles.len();
        assert!((45..=55).contains(&count), "{count}");
        assert!(sign.system.particles.iter().all(|p| {
            let a = p.place[1].atan2(p.place[0]);
            p.place[0].hypot(p.place[1]) > 24.9
                && (-0.01..=std::f32::consts::FRAC_PI_2 + 0.01).contains(&a)
        }));
    }

    #[test]
    fn a_flying_skull_trails_a_glow_every_twentieth_and_ends_after_its_seconds() {
        let mut dice = Rng::of(4, 4, 905);
        let mut skull = FlyingSkull::new(1.0);
        for k in 0..10 {
            let x = f32::from(u8::try_from(k).unwrap_or(0)) * 7.5;
            skull.update(0.05, ([x, 0.0, 50.0], [x + 7.5, 0.0, 50.0]), &mut dice);
        }
        assert_eq!(skull.system.particles.len(), 10);
        assert!(skull.flies().is_some());
        for _ in 0..40 {
            skull.update(0.05, ([0.0; 3], [0.0; 3]), &mut dice);
        }
        assert!(skull.flies().is_none() && skull.done());
        assert_eq!(FlyingSkull::ramp().at(255.0), [0.0; 4]);
        assert!((skull_turn([1.0, 0.0]) - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    }

    #[test]
    fn a_laser_segment_holds_and_fades_by_its_variant_and_lies_along_its_axis() {
        // The hellfire's: 0.5 s, orange, 30 wide, straight.
        let mut laser = LaserSegment::new(LASER_BEAM, (0, 3));
        assert_eq!(laser.colour(), [1.0, 146.0 / 255.0, 39.0 / 255.0, 1.0]);
        let [(across, uvs), _] = laser.quads(53.0);
        assert_eq!(
            (across[0], across[2]),
            ([0.0, -15.0, 0.0], [53.0, 15.0, 0.0])
        );
        assert_eq!(uvs[0], [0.0, 1.0]);
        for _ in 0..15 {
            laser.update(1.0 / 30.0);
        }
        assert!(!laser.done());
        for _ in 0..2 {
            laser.update(1.0 / 30.0);
        }
        assert!(laser.done());
        // The drain's: half grey, 20 wide, pinned at the chain's start, a quarter of the texture.
        let drain = LaserSegment::new(DRAIN_BEAM, (0, 4));
        assert_eq!(drain.colour()[0], 127.0 / 255.0);
        let [(across, uvs), (upright, _)] = drain.quads(53.0);
        assert_eq!(
            (across[0], upright[0]),
            ([0.0, -10.0, 0.0], [0.0, 0.0, -10.0])
        );
        assert_eq!((uvs[0], uvs[2]), ([0.0, 0.25], [1.0, 0.0]));
        // Its end at the chain's next joint, swayed across by a quarter turn's sine.
        let sway = (4.0 * (1.456_34_f32 + 1.783_56).cos() + 3.0 * 2.852_61_f32.cos())
            * std::f32::consts::FRAC_PI_4.sin();
        assert!((across[1][1] - (sway - 10.0)).abs() < 1e-4);
        // The bite's holds 4.4 s.
        let mut bite = LaserSegment::new(BITE_BEAM, (1, 2));
        for _ in 0..130 {
            bite.update(1.0 / 30.0);
        }
        assert!(!bite.done());
        // A segment along y turns its x onto y, its z kept up.
        let [x, _, z] = laser_axes([0.0, 2.0, 0.0]);
        assert!((x[1] - 1.0).abs() < 1e-6 && (z[2] - 1.0).abs() < 1e-6);
        assert_eq!(LaserSegment::texture(LASER_BEAM), "LASERBEAMPART");
        assert_eq!(LaserSegment::sound(BITE_BEAM), Some(2076));
        assert_eq!(LaserSegment::second_texture(LASER_BEAM), None);
        assert!(drain.second_quads(53.0).is_none() && !LaserSegment::flows(LASER_BEAM));
    }

    #[test]
    fn the_zhadums_beam_is_70_wide_white_and_flows_in_two_textures() {
        let mut beam = LaserSegment::new(ZHADUM_BEAM, (2, 5));
        assert_eq!(beam.colour(), [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(LaserSegment::texture(ZHADUM_BEAM), "LASERBEAMPART3");
        assert_eq!(
            LaserSegment::second_texture(ZHADUM_BEAM),
            Some("LASERBEAMPART4")
        );
        assert!(LaserSegment::flows(ZHADUM_BEAM) && LaserSegment::sound(ZHADUM_BEAM).is_none());
        let [(across, uvs), (upright, _)] = beam.quads(53.0);
        assert_eq!(
            (across[0], across[2], upright[3]),
            ([0.0, -35.0, 0.0], [53.0, 35.0, 0.0], [0.0, 0.0, 35.0])
        );
        assert_eq!((uvs[0], uvs[2]), ([0.0, 1.0], [1.0, 0.0]));
        // Half a second on: the first set's `u` fell by 0.22, the second's by 0.39.
        beam.update(0.25);
        beam.update(0.25);
        let [(_, first), _] = beam.quads(53.0);
        let Some([(_, second), _]) = beam.second_quads(53.0) else {
            panic!("the zhadum's beam has a second set");
        };
        assert!((first[0][0] + 0.22).abs() < 1e-5 && (first[1][0] - 0.78).abs() < 1e-5);
        assert!((second[0][0] + 0.39).abs() < 1e-5 && (second[2][0] - 0.61).abs() < 1e-5);
        // It holds a second and fades over two thirds of one, white times its fade.
        beam.update(0.25);
        beam.update(0.25);
        assert_eq!(beam.colour(), [1.0, 1.0, 1.0, 1.0]);
        beam.update(0.2);
        let c = (255.0_f32 * (1.0 - 1.5 * 0.2)).floor() / 255.0;
        assert!((beam.colour()[0] - c).abs() < 1e-6);
        for _ in 0..5 {
            beam.update(0.1);
        }
        assert!(beam.done());
    }

    #[test]
    fn a_killer_plant_grows_from_its_foot_stands_and_sinks_with_its_seven_spurs() {
        let mut dice = Rng::of(5, 5, 848);
        let mut plant = KillerPlant::new(2.0, true, &mut dice);
        assert_eq!(plant.colour, PLANT_GREEN);
        assert!(plant.dots().is_empty());
        assert_eq!(plant.glow(), 0.0);
        // A third of its rise: the dots of a width above 2, its lower half.
        for _ in 0..10 {
            plant.update(1.0 / 30.0);
        }
        let low = plant.dots();
        assert_eq!(low.len(), 64);
        assert!(low.iter().all(|&([_, _, z], _)| z < 32.0));
        // Risen: the 128 dots of its vine to 63.5 high and its seven spurs' 14 each.
        for _ in 0..25 {
            plant.update(1.0 / 30.0);
        }
        let dots = plant.dots();
        assert_eq!(dots.len(), 128 + 7 * 14);
        assert_eq!(plant.glow(), 15.0);
        assert!((dots[0].1 - 3.0).abs() < 1e-6);
        assert!(dots.iter().any(|&([_, _, z], _)| z == 63.5));
        // Its two seconds, then its sink of a second.
        for _ in 0..60 {
            plant.update(1.0 / 30.0);
        }
        assert!(!plant.done());
        for _ in 0..32 {
            plant.update(1.0 / 30.0);
        }
        assert!(plant.done() && plant.dots().is_empty());
        assert_eq!(KillerPlant::new(3.0, false, &mut dice).colour, PLANT_BLUE);
    }

    #[test]
    fn the_dark_elfs_sights_stand_fade_and_crackle() {
        let mut dice = Rng::of(4, 2, 864);
        // The viper's circle: white, added whole, turning a radian a second, its time.
        let mut circle = DarkSight::new(DarkSightKind::Circle, 1.0);
        assert!(circle.update(0.5, &mut dice));
        let flat = circle.flat().unwrap();
        assert_eq!(
            (flat.texture, flat.turn, flat.colour, flat.whole),
            (DARK_CIRCLE, 0.5, [1.0; 4], true)
        );
        assert!(circle.update(0.5, &mut dice));
        assert!(!circle.update(0.25, &mut dice));
        assert!(circle.glow(0.5).is_none());
        // A turned spell's fire symbol fades by 0.75 a second; the fear's turns four times.
        let mut symbol = DarkSight::new(DarkSightKind::Symbol(2), 0.0);
        assert!(symbol.update(0.5, &mut dice));
        let flat = symbol.flat().unwrap();
        assert_eq!(
            (flat.texture, flat.turn, flat.whole),
            ("FXGROUND_FEUER", 0.5, false)
        );
        assert_eq!(
            flat.colour,
            [1.0, 1.0, 1.0, (255.0_f32 * 0.625).floor() / 255.0]
        );
        assert!(symbol.update(0.5, &mut dice));
        assert!(!symbol.update(0.5, &mut dice));
        // The symbol of a turned spell's largest kind, the first of equal ones.
        assert_eq!(
            DarkSightKind::turned([1.0, 0.0, 0.0, 0.0]),
            DarkSightKind::Symbol(0)
        );
        assert_eq!(
            DarkSightKind::turned([1.0, 2.0, 0.0, 2.0]),
            DarkSightKind::Symbol(2)
        );
        assert_eq!(
            DarkSightKind::turned([1.0, 0.0, 3.0, 0.0]),
            DarkSightKind::Symbol(1)
        );
        assert_eq!(
            DarkSightKind::turned([0.0, 0.0, 0.0, 0.5]),
            DarkSightKind::Symbol(3)
        );
        assert_eq!(DarkSightKind::turned([0.0; 4]), DarkSightKind::Symbol(0));
        let mut fear = DarkSight::new(DarkSightKind::Fear, 0.0);
        fear.update(0.25, &mut dice);
        let flat = fear.flat().unwrap();
        assert_eq!((flat.texture, flat.turn), (DARK_FEAR, 1.0));
        assert_eq!(
            DarkSight::new(DarkSightKind::Symbol(0), 0.0)
                .flat()
                .unwrap()
                .texture,
            "FXGROUND_PHYSISCH"
        );
        assert_eq!(
            DarkSight::new(DarkSightKind::Symbol(9), 0.0)
                .flat()
                .unwrap()
                .texture,
            "FXGROUND_GIFT"
        );
        // A boon's crackle: bolts of 0.32 s while its time runs, then its last die.
        let mut crackle = DarkSight::new(DarkSightKind::Crackle { red: true }, 0.2);
        assert!(crackle.flat().is_none());
        for _ in 0..4 {
            assert!(crackle.update(0.05, &mut dice));
        }
        let count = crackle.system.particles.len();
        assert!((8..=12).contains(&count), "{count}");
        assert!(crackle.update(0.05, &mut dice));
        let mut ended = false;
        for _ in 0..10 {
            ended |= !crackle.update(0.05, &mut dice);
        }
        assert!(ended && crackle.system.particles.is_empty());
        // One whose time is over at its start makes no bolt and ends at once.
        let mut over = DarkSight::new(DarkSightKind::Crackle { red: false }, 0.0);
        assert!(!over.update(0.05, &mut dice) && over.system.particles.is_empty());
        assert_eq!(DarkSight::layers()[0].life, -800.0);
        assert_eq!(
            (
                DarkSight::block().size.value,
                DarkSight::block().size.spread
            ),
            (4.0, 3.0)
        );
        assert_eq!(DarkSight::block().angle.spread, std::f32::consts::PI);
        assert_eq!(DarkSight::block().interval, 0.02);
        assert_eq!(
            DarkSight::crackle_colour(true, 255.0),
            [1.0, 127.0 / 255.0, 127.0 / 255.0, 1.0]
        );
        assert_eq!(
            DarkSight::crackle_colour(false, 100.0),
            [100.0 / 255.0, 100.0 / 255.0, 50.0 / 255.0, 1.0]
        );
        assert_eq!(
            crackle.glow(0.5),
            Some((8.0, [1.0, 64.0 / 255.0, 64.0 / 255.0, 1.0]))
        );
        let yellow = DarkSight::new(DarkSightKind::Crackle { red: false }, 1.0);
        assert_eq!(yellow.glow(0.0), Some((7.0, [1.0, 1.0, 64.0 / 255.0, 1.0])));
    }

    #[test]
    fn a_terror_sprinters_aura_grows_in_stands_and_shrinks_away() {
        let mut dice = crate::spawning::Script::new(vec![7; 20]);
        let mut aura = TerrorSprinter::new(false, 1.0, &mut dice);
        assert_eq!(aura.runes, vec![3; 20]);
        assert_eq!(terror_rune(5), "fx_terrorsp_rune5");
        assert_eq!(aura.circle(), (40.0, 0.0, [0.0, 0.0, 0.0, 1.0]));
        // A quarter second in: half grown, turned by −0.8.
        assert!(aura.update(0.25));
        let (half, turn, colour) = aura.circle();
        assert_eq!((half, turn), (40.0, -0.8));
        assert_eq!(colour, [60.0 / 255.0, 10.0 / 255.0, 60.0 / 255.0, 1.0]);
        assert_eq!((aura.ring().inner, aura.ring().outer), (32.0, 36.0));
        assert_eq!((aura.ring().segments, aura.ring().turn), (20, 0.0));
        // Grown past 1, then standing until its second has passed.
        assert!(aura.update(0.375));
        assert_eq!((aura.ring().inner, aura.ring().outer), (30.0, 38.0));
        assert!(aura.update(0.375));
        assert_eq!(aura.circle().2[0], 120.0 / 255.0);
        assert!(aura.update(0.125));
        assert!(aura.update(0.25));
        assert_eq!(aura.circle().2[0], (120.0_f32 * 0.5).floor() / 255.0);
        assert!(aura.update(0.25));
        assert!(!aura.update(0.125));
        assert_eq!(aura.circle().2, [0.0, 0.0, 0.0, 1.0]);
        // A sprinter's copy: smaller and dimmer.
        let mut copy = TerrorSprinter::new(true, 9.0, &mut dice);
        copy.update(0.5);
        assert_eq!(
            copy.circle(),
            (25.0, -1.6, [70.0 / 255.0, 10.0 / 255.0, 70.0 / 255.0, 1.0])
        );
        assert_eq!((copy.ring().inner, copy.ring().outer), (18.5, 23.5));
        // A fade of 1 exactly is not past it: it stands a run later, and shrinks a run later
        // still.
        let mut short = TerrorSprinter::new(true, 0.5, &mut dice);
        short.update(0.5);
        short.update(0.25);
        short.update(0.25);
        assert_eq!(short.circle().2[0], 70.0 / 255.0);
        short.update(0.25);
        assert_eq!(short.circle().2[0], 35.0 / 255.0);
    }

    #[test]
    fn a_tentacle_stands_its_seconds_over_its_rune_rings_then_sinks_in_a_second() {
        let mut dice = Rng::of(6, 6, 1013);
        let mut tentacle = Tentacle::new(1.0, &mut dice);
        assert_eq!(tentacle.runes.len(), 50);
        assert!(tentacle.runes.iter().all(|&rune| (1..=15).contains(&rune)));
        let dots = tentacle.dots();
        assert_eq!(dots.len(), 5 * 128);
        assert!((dots[0].1 - 3.5).abs() < 1e-6);
        // Its tips 63.5 · 127/128 high, its feet within 8 of the corpse.
        assert!(
            dots.iter()
                .all(|&([x, y, z], _)| z < 63.1 && (z > 0.0 || x.abs().max(y.abs()) <= 8.0))
        );
        let rings = tentacle.rings();
        assert_eq!(rings.len(), 2);
        assert_eq!(
            (rings[0].inner, rings[1].outer, rings[1].segments),
            (25.0, 39.0, 17)
        );
        let segment = rings[0].segments()[0];
        assert_eq!(segment.0, 0);
        assert!((segment.1[0][1] - 25.0).abs() < 1e-4 && (segment.1[1][1] - 32.0).abs() < 1e-4);
        for _ in 0..45 {
            tentacle.update(1.0 / 30.0);
        }
        assert!(!tentacle.done() && tentacle.rings()[0].inner < 25.0);
        for _ in 0..30 {
            tentacle.update(1.0 / 30.0);
        }
        assert!(tentacle.done() && tentacle.dots().is_empty());
        let mut aura = TentacleAura::new(2.0, &mut dice);
        assert_eq!(
            aura.rings().iter().map(|ring| ring.segments).sum::<u16>(),
            98
        );
        for _ in 0..85 {
            aura.update(1.0 / 30.0);
        }
        assert!(!aura.done());
        for _ in 0..6 {
            aura.update(1.0 / 30.0);
        }
        assert!(aura.done());
        assert_eq!(tentacle_rune(15), "fx_tentacle_rune15");
    }

    #[test]
    fn a_thrown_ball_trails_its_glows_tumbling_and_ends_with_its_last() {
        let mut dice = Rng::of(7, 7, 867);
        let colour = ball_colour(1052).unwrap_or_default();
        assert_eq!(colour, [32.0 / 255.0, 1.0, 32.0 / 255.0, 1.0]);
        assert_eq!(ball_colour(1048), None);
        let mut ball = TrapBall::new(colour, &mut dice);
        for k in 0..10u8 {
            let x = f32::from(k) * 5.0;
            ball.update(0.01, ([x, 0.0, 40.0], [x + 5.0, 0.0, 40.0]), &mut dice);
        }
        // The first at once and then two a hundredth of a second, the first born 0.09 s ago and
        // still alive (7 ± 2 by 30).
        let glows = ball.system.particles.len();
        assert!((18..=19).contains(&glows), "{glows}");
        assert!(ball.turns.iter().all(|turn| (0.2..=0.4).contains(turn)));
        assert_eq!(ball.glow_colour(), colour);
        ball.end();
        for _ in 0..40 {
            ball.update(0.01, ([50.0, 0.0, 40.0], [50.0, 0.0, 40.0]), &mut dice);
        }
        assert!(ball.done());
    }

    #[test]
    fn a_demon_fire_grows_bursts_its_rays_while_it_strikes_and_shrinks() {
        let mut dice = Rng::of(8, 8, 1015);
        let mut fire = DemonFire::new((3.0, 5.0));
        for _ in 0..30 {
            fire.update(1.0 / 30.0, &mut dice);
        }
        // A second on: half grown, its rays of the last second alive, 250 a second.
        assert!((fire.growth() - 0.5).abs() < 1e-3);
        assert!((240..=251).contains(&fire.system.particles.len()));
        let [(inner, _), (outer, _)] = fire.spheres();
        assert!(inner < outer && inner > 0.1);
        for _ in 0..90 {
            fire.update(1.0 / 30.0, &mut dice);
        }
        // Past its strikes: shrinking, no more rays made.
        assert!((fire.growth() - 0.5).abs() < 1e-2);
        assert!(fire.system.particles.len() < 240 && !fire.done());
        for _ in 0..31 {
            fire.update(1.0 / 30.0, &mut dice);
        }
        assert!(fire.done());
        assert_eq!((lava_frame(0.5, 70.0), lava_frame(0.71, 70.0)), (35, 0));
        assert_eq!(lava_frame_name(7), "A_LAVA07");
    }

    #[test]
    fn a_hell_disk_trails_its_glows_and_ends_with_its_last() {
        let mut dice = Rng::of(9, 9, 1005);
        let mut disk = HellDisk::new();
        for k in 0..20u8 {
            let x = f32::from(k) * 4.0;
            disk.update(0.015, ([x, 0.0, 60.0], [x + 4.0, 0.0, 60.0]), &mut dice);
        }
        // One every 0.015 s.
        assert!((19..=20).contains(&disk.system.particles.len()));
        assert!((disk.glow() - (40.0 + 10.0 * 0.3_f32.sin())).abs() < 1e-3);
        // At 0.3 s: the frame 30, the copy's 80 less 49.5.
        let [own, copy] = disk.frames();
        assert!((29..=30).contains(&own) && copy == 30);
        disk.end();
        for _ in 0..90 {
            disk.update(0.015, ([80.0, 0.0, 60.0], [80.0, 0.0, 60.0]), &mut dice);
        }
        assert!(disk.done());
        assert_eq!(HellDisk::ramp().at(255.0)[3], 0.0);
    }

    #[test]
    fn a_pentagram_draws_itself_bursts_into_fire_and_ends() {
        let mut dice = Rng::of(10, 10, 782);
        let mut pentagram = PentagramKiller::new(30.0);
        for _ in 0..30 {
            pentagram.update(1.0 / 30.0, false, &mut dice);
        }
        // Half drawn: 80 of the ring's and 40 of each side's.
        assert_eq!(pentagram.sparks(&mut dice).len(), 80 + 5 * 40);
        for _ in 0..31 {
            pentagram.update(1.0 / 30.0, false, &mut dice);
        }
        // Armed: the ring's 160, the comets' 80 and the star's 400.
        assert_eq!(pentagram.sparks(&mut dice).len(), 160 + 80 + 400);
        assert!(
            pentagram
                .sparks(&mut dice)
                .iter()
                .all(|&[x, y, _]| (x * x + y * y).sqrt() <= 40.001)
        );
        pentagram.update(1.0 / 30.0, true, &mut dice);
        for _ in 0..15 {
            pentagram.update(1.0 / 30.0, true, &mut dice);
        }
        assert!(!pentagram.system.particles.is_empty());
        assert!(
            pentagram
                .system
                .particles
                .iter()
                .all(|p| p.velocity[2] >= 200.0)
        );
        for _ in 0..60 {
            pentagram.update(1.0 / 30.0, true, &mut dice);
        }
        assert!(pentagram.done() && pentagram.sparks(&mut dice).is_empty());
        // Unburst, it fades out over 2 s past its seconds.
        let mut expired = PentagramKiller::new(3.0);
        for _ in 0..90 {
            expired.update(1.0 / 30.0, false, &mut dice);
        }
        for _ in 0..58 {
            expired.update(1.0 / 30.0, true, &mut dice);
        }
        assert!(!expired.done());
        for _ in 0..5 {
            expired.update(1.0 / 30.0, true, &mut dice);
        }
        assert!(expired.done());
    }

    #[test]
    fn a_confusions_helix_climbs_fading_in_and_out_and_its_spinner_rises() {
        let mut dice = Rng::of(11, 11, 871);
        let mut confusion = ConfusionCircle::new(&mut dice);
        for _ in 0..100 {
            confusion.update(1.0 / 30.0, &mut dice);
        }
        // A phase of 0.5: fully shown, its helix from 25 to 49.5 high.
        assert!(confusion.alpha() > 0.99);
        let [flat, upright] = confusion.helix();
        assert_eq!((flat.len(), upright.len()), (50, 50));
        assert!((flat[0][0][2] - 25.0).abs() < 0.1 && (flat[49][0][2] - 49.5).abs() < 0.1);
        assert!((upright[0][0][2] - upright[0][1][2] - 4.0).abs() < 1e-4);
        let (big, small, rise) = confusion.circles();
        assert!((small + 5.0 * big).abs() < 1e-4 && rise > 1.0);
        let mut poison = GroundPoison::new();
        for _ in 0..30 {
            poison.update(1.0 / 30.0, &mut dice);
        }
        // 25 a second, rising.
        assert!((24..=26).contains(&poison.system.particles.len()));
        assert!(
            poison
                .system
                .particles
                .iter()
                .all(|p| p.frame < 4 && p.place[2] >= 0.0)
        );
        assert_eq!(GroundPoison::ramp().at(255.0), [0.5, 1.0, 0.5, 1.0]);
    }

    #[test]
    fn a_homing_fire_trails_its_flames_and_bursts_into_a_ball() {
        let mut dice = Rng::of(13, 13, 910);
        let mut fire = HomingFlames::new(HomingKind::Demon);
        for k in 0..30u8 {
            let x = f32::from(k) * 4.0;
            fire.update(
                1.0 / 60.0,
                ([x, 0.0, 60.0], [x + 4.0, 0.0, 60.0]),
                &mut dice,
            );
        }
        // Half a second at one every 0.006 s, each living 0.85 s.
        assert!((80..=84).contains(&fire.system.particles.len()));
        assert!(fire.system.particles.iter().all(|p| p.place[2] >= 40.0));
        fire.burst([120.0, 0.0, 60.0], &mut dice);
        assert_eq!(fire.system.particles.len(), 300);
        for _ in 0..80 {
            fire.update(
                1.0 / 60.0,
                ([120.0, 0.0, 60.0], [120.0, 0.0, 60.0]),
                &mut dice,
            );
        }
        assert!(fire.done());
        let mut guard = HomingFlames::new(HomingKind::Guard);
        guard.update(0.1, ([0.0; 3], [0.0; 3]), &mut dice);
        assert!(guard.system.particles.iter().all(|p| p.size < 8.0));
        assert_eq!(HomingFlames::ramp().at(250.0)[3], 0.352);
        // The renderer's wind carries its rising flames against it, before its burst and after.
        let mean_x = |wind: [f32; 3], burst: bool| {
            let mut dice = Rng::of(5, 5, 910);
            let mut fire = HomingFlames::new(HomingKind::Demon);
            // Burst, the wind blows after the burst alone, on its layer of then.
            fire.wind = if burst { [0.0; 3] } else { wind };
            for _ in 0..30 {
                fire.update(1.0 / 60.0, ([0.0; 3], [0.0; 3]), &mut dice);
            }
            if burst {
                fire.wind = wind;
                fire.burst([0.0; 3], &mut Ends(false));
                fire.system.particles.retain(|p| p.buoyancy < 0.0);
                for _ in 0..10 {
                    fire.update(1.0 / 60.0, ([0.0; 3], [0.0; 3]), &mut dice);
                }
            }
            let flames = &fire.system.particles;
            flames.iter().map(|p| p.place[0]).sum::<f32>()
                / f32::from(u16::try_from(flames.len()).unwrap_or(1))
        };
        for burst in [false, true] {
            assert!(
                mean_x([1.2, 0.0, 0.0], burst) < mean_x([0.0; 3], burst) - 0.5,
                "{burst}"
            );
        }
    }

    #[test]
    fn a_whirlwind_leaves_its_dust_and_a_fire_bolt_carries_its_smoke() {
        let mut dice = Rng::of(14, 14, 831);
        let ground = [120.0 / 255.0, 100.0 / 255.0, 60.0 / 255.0];
        let mut dust = BoltTrail::new(TrailKind::Windstrike).with_ground(ground);
        for k in 0..30u8 {
            let x = f32::from(k) * 3.3;
            dust.update(1.0 / 60.0, ([x, 0.0, 0.0], [x + 3.3, 0.0, 0.0]), &mut dice);
        }
        // Half a second at a hundred a second, each living 0.64 s and rising to at most
        // 400² / 1400.
        assert!((48..=51).contains(&dust.system.particles.len()));
        assert!(
            dust.system
                .particles
                .iter()
                .all(|p| p.place[2] >= 0.0 && p.place[2] < 115.0)
        );
        // Each puff its own colour about the ground's by 16 in each byte, not all one (#3155).
        let bytes: Vec<[f32; 3]> = dust
            .system
            .particles
            .iter()
            .map(|p| p.colour.map(|c| (c * 255.0).round()))
            .collect();
        assert!(bytes.iter().all(|&[r, g, b]| {
            (104.0..=136.0).contains(&r)
                && (84.0..=116.0).contains(&g)
                && (44.0..=76.0).contains(&b)
        }));
        assert!(bytes.iter().any(|&[r, ..]| r < 112.0) && bytes.iter().any(|&[r, ..]| r > 128.0));
        dust.end(true, false, &mut dice);
        assert!(dust.done());
        let mut smoke = BoltTrail::new(TrailKind::Shaddar);
        for _ in 0..30 {
            smoke.update(1.0 / 60.0, ([0.0; 3], [5.0, 0.0, 0.0]), &mut dice);
        }
        // Twenty a second about its origin.
        assert!((9..=11).contains(&smoke.system.particles.len()));
        assert!(
            smoke
                .system
                .particles
                .iter()
                .all(|p| p.place.iter().all(|v| v.abs() < 20.0))
        );
        // Past its 2 s it makes no more.
        let puffs = smoke.system.particles.len();
        let mut timed = smoke.clone();
        timed.end(false, true, &mut dice);
        assert_eq!(timed.system.particles.len(), puffs);
        // At its hit it bursts one more, of the size 10, within 15 of its place.
        smoke.end(false, false, &mut dice);
        assert_eq!(smoke.system.particles.len(), puffs + 1);
        let last = smoke.system.particles.last().copied();
        assert!(last.is_some_and(|p| {
            p.size == 10.0
                && p.life == 255.0
                && p.place.iter().all(|v| v.abs() <= 15.0)
                && p.velocity.iter().all(|v| v.abs() <= 20.0)
        }));
        // Ended once, it bursts no more.
        smoke.end(false, false, &mut dice);
        assert_eq!(smoke.system.particles.len(), puffs + 1);
        assert!(!smoke.done());
        for _ in 0..40 {
            smoke.update(1.0 / 60.0, ([0.0; 3], [0.0; 3]), &mut dice);
        }
        assert!(smoke.done());
        assert_eq!(BoltTrail::ramp().at(255.0)[3], 0.781);
        // Each last puff turned, placed and flying off at random.
        let lasts: Vec<_> = (0..20)
            .filter_map(|_| {
                let mut smoke = BoltTrail::new(TrailKind::Shaddar);
                smoke.end(false, false, &mut dice);
                smoke.system.particles.first().copied()
            })
            .collect();
        assert_eq!(lasts.len(), 20);
        assert!(lasts.iter().any(|p| p.angle.abs() > 0.5));
        assert!(lasts.iter().any(|p| p.place.iter().any(|v| v.abs() > 3.0)));
        assert!(
            lasts
                .iter()
                .any(|p| p.velocity.iter().any(|v| v.abs() > 3.0))
        );
        // The whirlwind's dust bursts none.
        let mut dust = BoltTrail::new(TrailKind::Windstrike);
        dust.end(false, false, &mut dice);
        assert!(dust.system.particles.is_empty());
    }

    #[test]
    fn the_splinters_trail_rings_and_burst_into_sparks() {
        let mut dice = Rng::of(14, 14, 839);
        let mut ice = IceSplinters::new([0.0, 0.0, 60.0], true, &mut dice);
        assert!(ice.offsets.iter().flatten().all(|v| v.abs() <= 20.0));
        // A ring's place every 0.1 s: four places after 0.3 s and more.
        for k in 0..30u8 {
            ice.update(0.0125, [f32::from(k) * 2.0, 0.0, 60.0], 0.0);
        }
        assert_eq!(ice.history.iter().flatten().count(), 4);
        let rings = ice.rings();
        assert_eq!(rings.len(), 20);
        assert!(
            rings
                .iter()
                .all(|&(_, half, _)| (2.0..=10.0).contains(&half))
        );
        ice.burst([60.0, 0.0, 60.0], [1.0, 0.0, 0.0], &mut dice);
        assert!(ice.rings().is_empty() && !ice.flying());
        assert_eq!(ice.system.particles.len(), 200);
        // They fall and bounce off the ground and live 1.7 s.
        for _ in 0..100 {
            ice.update(0.0125, [60.0, 0.0, 60.0], 0.0);
        }
        assert!(ice.system.particles.iter().all(|p| p.place[2] > -20.0));
        for _ in 0..80 {
            ice.update(0.0125, [60.0, 0.0, 60.0], 0.0);
        }
        assert!(ice.done());
        assert_eq!(
            ice.ramp().at(255.0),
            [127.0 / 255.0, 127.0 / 255.0, 1.0, 0.0]
        );
        let grey = IceSplinters::new([0.0; 3], false, &mut dice)
            .ramp()
            .at(255.0);
        assert_eq!(grey, [63.0 / 255.0, 63.0 / 255.0, 63.0 / 255.0, 0.0]);
    }

    #[test]
    fn a_bubble_grows_flies_and_shrinks_or_bursts() {
        let mut bubble = BubbleTrap::new(7.35);
        bubble.update(0.2);
        assert!((bubble.scale - 0.6).abs() < 1e-5 && bubble.drawn());
        bubble.update(0.2);
        assert_eq!(bubble.scale, 1.0);
        // Half a second before its end it shrinks, gone at its end.
        for _ in 0..66 {
            bubble.update(0.1);
        }
        assert!(bubble.scale < 1.0 && bubble.scale > 0.0);
        for _ in 0..6 {
            bubble.update(0.1);
        }
        assert!(bubble.done() && !bubble.drawn());
        // A cell stops it: it shrinks where it is.
        let mut stopped = BubbleTrap::new(7.35);
        stopped.update(0.5);
        stopped.stop();
        stopped.update(0.3);
        assert!((stopped.scale - 0.4).abs() < 1e-5 && !stopped.done());
        // An arrow bursts it into 75 green glows living 1.7 s.
        let mut dice = Rng::of(14, 14, 847);
        let mut popped = BubbleTrap::new(7.35);
        popped.update(1.0);
        // It lights the world by 100 while it flies, by 150 once burst.
        assert_eq!(popped.light(), 100.0);
        popped.burst([0.0, 0.0, 60.0], &mut dice);
        assert!(!popped.drawn() && popped.system.particles.len() == 75);
        assert_eq!(popped.light(), 150.0);
        for _ in 0..18 {
            popped.update(0.1);
        }
        assert!(popped.done());
        assert_eq!(
            BubbleTrap::ramp().at(255.0),
            [127.0 / 255.0, 1.0, 127.0 / 255.0, 0.0]
        );
        let mut ring = SonarRing::default();
        assert_eq!(ring.radii(), (10.0, 40.0));
        assert_eq!(ring.colour(), [128.0 / 255.0, 1.0, 128.0 / 255.0, 1.0]);
        ring.update(0.25);
        assert_eq!(ring.radii(), (72.5, 102.5));
        assert_eq!(
            ring.colour(),
            [64.0 / 255.0, 127.0 / 255.0, 64.0 / 255.0, 1.0]
        );
        ring.update(0.3);
        assert!(ring.done());
    }

    #[test]
    fn a_soulcatcher_twirls_over_its_bone_and_swells_at_a_soul() {
        let mut dice = Rng::of(14, 14, 869);
        let mut catcher = Soulcatcher::default();
        for _ in 0..60 {
            catcher.update(1.0 / 60.0, [0.0, 0.0, 100.0], &mut dice);
        }
        // Fifty a second, four in five gold living 0.51 s, one in five black living 1.02 s.
        let n = catcher.system.particles.len();
        assert!((25..=40).contains(&n), "{n}");
        assert!(
            catcher
                .system
                .particles
                .iter()
                .all(|p| (p.place[2] - 140.0).abs() <= 1.0 && (12.0..=28.0).contains(&p.size))
        );
        assert_eq!(catcher.glow(), None);
        catcher.absorb();
        assert_eq!(catcher.glow(), Some(40.0));
        catcher.update(0.5, [0.0, 0.0, 100.0], &mut dice);
        assert_eq!(catcher.pulse, 13.5);
        let [gold, black] = Soulcatcher::ramps();
        assert_eq!(gold.at(127.0)[3], 0.25);
        assert_eq!(black.at(127.0)[3], 0.996);
    }

    #[test]
    fn a_souls_sparks_stream_to_its_place_and_fade_where_it_arrives() {
        let points = (0..600u16).map(|k| [f32::from(k % 10), f32::from(k / 10), 0.0]);
        let mut soul = SoulSparks::new(points);
        assert_eq!(soul.system.particles.len(), SOUL_SPARKS);
        let centre = [200.0, 0.0, 90.0];
        let far = |soul: &SoulSparks| {
            soul.system
                .particles
                .iter()
                .map(|p| {
                    let d: [f32; 3] = std::array::from_fn(|k| p.place[k] - centre[k]);
                    d.iter().map(|v| v * v).sum::<f32>().sqrt()
                })
                .fold(0.0, f32::max)
        };
        let before = far(&soul);
        for _ in 0..60 {
            soul.update(1.0 / 60.0, centre);
        }
        // Drawn toward its place, the size shrunk by about 1.75.
        assert!(far(&soul) < before);
        let size = soul.system.particles[0].size;
        assert!((size - (5.0 - 2.0 + 0.25)).abs() < 0.05, "{size}");
        soul.arrive();
        assert!(soul.system.particles.iter().all(|p| p.velocity == [0.0; 3]));
        for _ in 0..62 {
            soul.update(1.0 / 60.0, centre);
        }
        assert!(soul.done());
    }

    #[test]
    fn a_vanishing_bodys_sparks_rise_and_are_gone_in_two_and_a_half_seconds() {
        let points = (0..10u16).map(|k| [f32::from(k), 0.0, 0.0]);
        let mut soul = SoulSparks::rising(points);
        let centre = [500.0, 0.0, 0.0];
        for _ in 0..60 {
            soul.update(1.0 / 60.0, centre);
        }
        // No pull: each rises straight up, its size 5 shrunk by 2 and its life 255 by 100.
        let spark = &soul.system.particles[3];
        assert!((spark.place[0] - 3.0).abs() < 1e-4 && spark.place[1] == 0.0);
        assert!(spark.place[2] > 20.0, "{:?}", spark.place);
        assert!((spark.size - 3.0).abs() < 0.01, "{}", spark.size);
        assert!((spark.life - 155.0).abs() < 0.1, "{}", spark.life);
        for _ in 0..84 {
            soul.update(1.0 / 60.0, centre);
        }
        assert!(!soul.done());
        for _ in 0..12 {
            soul.update(1.0 / 60.0, centre);
        }
        assert!(soul.done());
    }

    #[test]
    fn a_layers_pull_turns_its_particles_toward_the_place() {
        let mut system = System::new(1);
        system.particles.push(Particle {
            place: [10.0, 0.0, 0.0],
            velocity: [0.0; 3],
            buoyancy: 0.0,
            size: 1.0,
            life: 255.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        });
        let layers = [Layer {
            pull: 50.0,
            ..Layer::default()
        }];
        system.update_toward(0.1, &layers, [0.0; 3]);
        assert_eq!(system.particles[0].velocity, [-5.0, 0.0, 0.0]);
    }

    #[test]
    fn four_systems_take_the_notes_figures() {
        // The rising ring added whole, the flags 0x19.
        assert_eq!(rise_ring().blend, Blend::Whole);
        // The dwarves' magic every 0.2 s whatever the detail.
        assert_eq!(DwarfMagic::new(1).system.factor(), 1.0);
        // The hand of god's own factors, and the spikes by the detail.
        assert_eq!([0, 1, 2].map(hand_of_god_factor), [1.1, 0.75, 1.0]);
        assert_eq!([0, 1, 2].map(spikes_at), [3, 6, 10]);
    }

    #[test]
    fn the_spikes_rise_with_the_wave_stand_and_sink() {
        let mut dice = Rng::of(14, 14, 1163);
        let mut spikes = Spikes::new(SpikesKind::Demon, [320.0, 0.0, 0.0], &mut dice);
        assert_eq!(spikes.spikes.len(), 10);
        assert!(spikes.spikes.iter().all(|spike| {
            (0.65..=1.2).contains(&spike.size)
                && spike.offset[..2].iter().all(|v| v.abs() <= 70.0)
                && spike.model < 5
                && !spike.shown()
        }));
        // The wave comes to them at 350 a second, 250 to 390 away, within 1.12 s.
        for _ in 0..72 {
            spikes.update(1.0 / 60.0);
        }
        assert!(
            spikes
                .spikes
                .iter()
                .all(|spike| spike.shown() && spike.growth > 0.0)
        );
        let tall = spikes.spikes[0];
        assert_eq!(tall.scale()[0], 0.5 * tall.scale()[2]);
        // Up in 0.5 s, standing 0.75 s and down in 0.5 s, all gone by 2.9 s.
        for _ in 0..110 {
            spikes.update(1.0 / 60.0);
        }
        assert!(spikes.done());
        let prince = Spikes::new(SpikesKind::Prince, [0.0; 3], &mut dice);
        assert!(
            prince
                .spikes
                .iter()
                .all(|spike| (0.45..=0.7).contains(&spike.size))
        );
        assert_eq!(
            SpikesKind::prince_glow(185),
            [32.0 / 255.0, 1.0, 32.0 / 255.0, 1.0]
        );
        assert_eq!(SpikesKind::prince_glow(252), [1.0; 4]);
    }

    #[test]
    fn a_stargate_grows_ripples_and_changes_its_picture() {
        let mut dice = Rng::of(14, 14, 802);
        let mut gate = Stargate::new(&mut dice);
        assert!(gate.pictures.iter().all(|&p| p < 16));
        assert_eq!(gate.scale(), 0.0);
        // The capsule: the middle rows fade over their outer five columns, the first row clear.
        assert_eq!(
            (0..10).map(|i| Stargate::mask(i, 17)).collect::<Vec<_>>(),
            [1, 4, 8, 11, 14, 15, 15, 15, 15, 15]
        );
        assert!((0..20).all(|i| Stargate::mask(i, 0) == 0));
        assert_eq!(Stargate::triangles().len(), 3762);
        let window = gate.window();
        assert_eq!(window.len(), 680);
        // A flat place shades it at 213 of 255; the shown picture whole at its middle.
        let middle = window[usize::from(17 * STARGATE_COLUMNS + 9)];
        assert!(middle.colours[0][3] > 0.99 && middle.colours[1][3] == 0.0);
        let first = gate.pictures[1];
        for _ in 0..70 {
            gate.update(0.05, &mut dice);
        }
        // Grown by 2 s; at 3.5 s the next picture half in.
        assert_eq!(gate.scale(), 1.0);
        assert_eq!(gate.levels, [15, 7]);
        for _ in 0..32 {
            gate.update(0.05, &mut dice);
        }
        // Past 5 s the next is shown.
        assert_eq!(gate.pictures[0], first);
        assert_eq!(gate.levels, [15, 0]);
        let corners = gate.whirl(0);
        assert!(
            corners
                .iter()
                .all(|c| { ((c[0] / 125.0).powi(2) + (c[2] / 220.0).powi(2) - 1.0).abs() < 1e-4 })
        );
    }

    #[test]
    fn the_dwarves_magic_twinkles_and_rises() {
        let mut dice = Rng::of(14, 14, 832);
        let mut yellow = DwarfMagic::new(1);
        for _ in 0..300 {
            yellow.update(1.0 / 60.0, &mut dice);
        }
        // Five a second, each living 1.46 s: about seven at once, 100 over its place and above.
        let n = yellow.system.particles.len();
        assert!((6..=8).contains(&n), "{n}");
        assert!(
            yellow
                .system
                .particles
                .iter()
                .all(|p| p.place[2] >= 95.0 && p.place[2] < 145.0)
        );
        assert_eq!(yellow.ramp().at(127.0), [1.0, 1.0, 0.6, 1.0]);
        let blue = DwarfMagic::new(2);
        assert_eq!(blue.ramp().at(127.0), [0.7, 0.7, 1.0, 1.0]);
        assert_eq!((dwarf_magic_light(1), dwarf_magic_light(2)), (350.0, 400.0));
    }

    #[test]
    fn the_daemons_form_whirls_its_comets_and_grows_its_crest() {
        let mut look = DemonForm::new(DemonForm::variant_of(1098), 45.0);
        assert_eq!(look.colour(), [1.0, 170.0 / 255.0, 101.0 / 255.0, 1.0]);
        // At first the crest has no size; grown in 2 s.
        assert_eq!(look.square(3).0, 0.0);
        for _ in 0..40 {
            look.update(0.05);
        }
        let (half, turn, colour) = look.square(3);
        assert!((13.0..=26.0).contains(&half) && turn == 0.0);
        assert!(colour[0] >= 0.2 && colour[0] <= 0.8);
        // Each ring's points within its radii, its head turning at A·π a second.
        for r in 0..3 {
            for p in look.ring(r) {
                let radius = (p[0] * p[0] + p[1] * p[1]).sqrt();
                assert!((10.9..=25.1).contains(&radius), "{radius}");
            }
        }
        let head = look.ring(0)[0];
        look.update(0.5);
        let later = look.ring(0)[0];
        let turned = later[1].atan2(later[0]) - head[1].atan2(head[0]);
        assert!((turned.rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI).abs() < 1e-3);
        // Its ribbons 6 wide.
        let (a, b) = look.ribbon(1)[4];
        let width = a
            .iter()
            .zip(b)
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f32>()
            .sqrt();
        assert!((width - 6.0).abs() < 1e-3);
        assert!(!look.done());
        look.update(43.0);
        assert!(look.done());
    }

    #[test]
    fn the_vampiress_change_ring_splits_and_fades() {
        let ring = change_ring();
        assert_eq!(ring.particles.len(), 50);
        assert!(ring.particles.iter().all(|p| {
            ((p.place[0].hypot(p.place[1])) - 17.5).abs() < 1e-3 && p.place[2] == 40.0
        }));
        let falling = ring
            .particles
            .iter()
            .filter(|p| p.velocity[2] < 0.0)
            .count();
        assert_eq!(falling, 25);
        let mut system = System::new(50);
        system.particles = ring.particles.clone();
        system.update(0.25, &[ring.layer]);
        assert_eq!(system.particles.len(), 50);
        system.update(0.3, &[ring.layer]);
        assert!(system.particles.is_empty());
        assert_eq!(ring.ramp.at(255.0), [1.0, 0.5, 0.5, 1.0]);
    }

    #[test]
    fn a_queued_partikels_codes_make_the_sights_of_their_styles() {
        // The ritual's codes in turn, both hands each.
        let styles: Vec<u8> = [-1, -5, -2, -6, -3, -7]
            .into_iter()
            .map(|code| {
                let sights = ritual_sights(code);
                assert_eq!(sights.len(), 2);
                assert_eq!(
                    (sights[0].0, sights[1].0),
                    (CastBone::Left, CastBone::Right)
                );
                sights[0].1
            })
            .collect();
        assert_eq!(styles, [0, 5, 1, 6, 2, 7]);
        assert_eq!(
            ritual_sights(-10),
            [(CastBone::LeftFoot, 8), (CastBone::RightFoot, 8)]
        );
        assert!(ritual_sights(-9).is_empty());
        assert!(ritual_sights(-11).is_empty());
        assert!(ritual_sights(0).is_empty());
    }

    #[test]
    fn a_fireballs_cast_pops_orange_glows_at_the_left_hand() {
        assert_eq!(cast_sights(5, false), [(CastBone::Left, 9)]);
        assert_eq!(cast_sights(5, true), [(CastBone::Left, 12)]);
        assert_eq!(
            art_sights(1098),
            [(CastBone::Left, 18), (CastBone::Right, 18)]
        );
        assert!(cast_sights(1, false).is_empty());
        let mut dice = Rng::of(14, 14, 791);
        let mut sight = CastSight::new(9, 1.2);
        // Nothing before 0.1 of its clock; then about 27 a second to 1.0.
        let mut most = 0;
        for k in 0..90u8 {
            let x = f32::from(k);
            sight.update(
                1.0 / 60.0,
                ([x, 0.0, 80.0], [x + 1.0, 0.0, 80.0]),
                &mut dice,
            );
            most = most.max(sight.system.particles.len());
        }
        assert!((8..=12).contains(&most), "{most}");
        let ramp = sight.ramp();
        let first = sight.system.particles.first().copied();
        if let Some(p) = first {
            assert_eq!(sight.colour(&p, &ramp)[0], 1.0);
        }
        for _ in 0..60 {
            sight.update(1.0 / 60.0, ([0.0; 3], [0.0; 3]), &mut dice);
        }
        assert!(sight.done());
        // A form's flare swells and shrinks between 0.2 and 2.8.
        let mut flare = CastSight::new(19, 1.0);
        flare.update(1.5, ([0.0; 3], [0.0; 3]), &mut dice);
        let (style, half, _) = flare.glow().unwrap_or_default();
        assert_eq!(style, 8);
        assert!((half - 15.0).abs() < 0.1, "{half}");
        // Irritation's sight (the style 7) rolls each particle's channels apart about the grey 80
        // by 48, as the original's emission does (#4185): any hue, green and cyan among them.
        let mut irritation = CastSight::new(7, 1.0);
        let ramp = irritation.ramp();
        let mut colours = Vec::new();
        for _ in 0..240 {
            irritation.update(1.0 / 60.0, ([0.0; 3], [0.0; 3]), &mut dice);
            let particles = irritation.system.particles.iter();
            colours.extend(particles.map(|p| irritation.colour(p, &ramp)));
        }
        let (low, high) = (32.0 / 255.0 - 1e-3, 128.0 / 255.0 + 1e-3);
        assert!(!colours.is_empty());
        assert!(
            colours
                .iter()
                .all(|c| c[..3].iter().all(|v| (low..=high).contains(v)))
        );
        let green = |c: &&[f32; 4]| c[1] > c[0] + 0.1 && c[1] > c[2] + 0.1;
        let cyan = |c: &&[f32; 4]| c[1] > c[0] + 0.1 && c[2] > c[0] + 0.1;
        assert!(colours.iter().any(|c| green(&c)) && colours.iter().any(|c| cyan(&c)));
    }

    #[test]
    fn a_cast_sights_particles_take_their_styles_colours() {
        let mut dice = Rng::of(14, 14, 791);
        // The styles 5 to 8 and 24 roll each particle's own colour within their base's spread,
        // which the drawing then takes as it is (#4185).
        let own: [(u8, [u8; 3], [u8; 3]); 5] = [
            (5, [0x80; 3], [0x6F; 3]),
            (6, [0x50, 0x50, 0xE0], [0x30, 0x30, 0x0F]),
            (7, [0x50; 3], [0x30; 3]),
            (8, [0x50, 0x50, 0x80], [0x10, 0x10, 0x30]),
            (24, [0x50, 0x50, 0x80], [0x10, 0x10, 0x30]),
        ];
        for (style, base, spread) in own {
            let mut sight = CastSight::new(style, 1.0);
            let ramp = sight.ramp();
            let mut colours = Vec::new();
            // Past the latest's making, the styles 8 and 24's from 4.2 to 8.0 s of its clock.
            for _ in 0..600 {
                sight.update(1.0 / 60.0, ([0.0; 3], [0.0; 3]), &mut dice);
                for p in &sight.system.particles {
                    let c = sight.colour(p, &ramp);
                    assert_eq!(c, [p.colour[0], p.colour[1], p.colour[2], p.life / 255.0]);
                    colours.push(c);
                }
            }
            assert!(colours.len() > 1, "style {style}");
            for c in &colours {
                for k in 0..3 {
                    let low = f32::from(base[k] - spread[k]) / 255.0 - 1e-3;
                    let high = f32::from(base[k] + spread[k]) / 255.0 + 1e-3;
                    assert!((low..=high).contains(&c[k]), "style {style}: {c:?}");
                }
            }
            assert!(colours.iter().any(|c| c != &colours[0]), "style {style}");
        }
        // The fireball's styles 9 and 12 take a fixed colour, their alpha the particle's life.
        let mut p = Particle {
            place: [0.0; 3],
            velocity: [0.0; 3],
            buoyancy: 0.0,
            size: 1.0,
            life: 127.5,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [0.0; 3],
        };
        let fixed = |style: u8, p: &Particle| {
            let sight = CastSight::new(style, 1.0);
            sight.colour(p, &sight.ramp())
        };
        assert_eq!(fixed(9, &p), [1.0, 175.0 / 255.0, 47.0 / 255.0, 0.5]);
        assert_eq!(
            fixed(12, &p),
            [143.0 / 255.0, 252.0 / 255.0, 244.0 / 255.0, 0.5]
        );
        p.life = 255.0;
        assert_eq!(fixed(9, &p)[3], 1.0);
    }

    #[test]
    fn the_raising_fades_in_a_third_of_a_second_and_out_in_a_second_and_a_third() {
        let mut raising = Raising::default();
        let (dt, mut lived, mut brightest) = (0.001, 0.0, 0.0_f32);
        while !raising.done() {
            raising.update(dt);
            lived += dt;
            if raising.fade() >= 1.0 && brightest == 0.0 {
                brightest = lived;
            }
        }
        assert!((brightest - 1.0 / 3.0).abs() < 0.01, "{brightest}");
        assert!((lived - (1.0 / 3.0 + 4.0 / 3.0)).abs() < 0.01, "{lived}");
    }

    #[test]
    fn the_domination_grows_holds_shrinks_and_sweeps_its_red_band() {
        // A domination of 5 s: a second growing, held to 5 s, a second shrinking.
        let mut ring = Domination::new(5.0, 25.0);
        let (dt, mut lived) = (0.001, 0.0);
        while !ring.done() {
            ring.update(dt);
            lived += dt;
            assert!(ring.radius() >= 25.0 - 1e-4 && ring.radius() <= 27.5 + 1e-4);
        }
        assert!((lived - 6.0).abs() < 0.01, "{lived}");
        // One shorter than a second lives two.
        let mut short = Domination::new(0.4, 25.0);
        let mut lived = 0.0;
        while !short.done() {
            short.update(dt);
            lived += dt;
        }
        assert!((lived - 2.0).abs() < 0.01, "{lived}");
        // The band's greys: 255 at its head, 20 less a column after it, 15 from the twelfth on;
        // its head steps back a column every 2/31 s.
        let mut band = Domination::new(5.0, 25.0);
        band.update(0.5);
        let greys: Vec<f32> = (0..=30).map(|c| band.grey(c) * 255.0).collect();
        let head = greys.iter().position(|&g| (g - 255.0).abs() < 0.5).unwrap();
        assert_eq!(head, 23);
        assert!((greys[(head + 1) % 31] - 235.0).abs() < 0.5);
        assert!((greys[(head + 12) % 31] - 15.0).abs() < 0.5);
        assert!((greys[(head + 20) % 31] - 15.0).abs() < 0.5);
    }

    #[test]
    fn a_dark_ward_rises_stands_its_seconds_and_sinks() {
        use std::f32::consts::PI;
        // The arrowproof of level 3: 47 s standing, π s rising and π sinking.
        let mut ward = DarkWard::new(47.0, true);
        let dt = 0.01;
        let (mut lived, mut breadths, mut greys) = (0.0, Vec::new(), Vec::new());
        while !ward.done() {
            ward.update(dt);
            lived += dt;
            breadths.push(ward.breadth());
            greys.push(ward.grey());
            assert!(lived < 60.0);
        }
        assert!((lived - (47.0 + PI)).abs() < 0.05, "{lived}");
        // Risen whole π s in, turned a turn every 4π s, clockwise.
        let mut risen = DarkWard::new(47.0, true);
        for _ in 0..315 {
            risen.update(dt);
        }
        assert!((risen.height() - 1.0).abs() < 1e-3 && risen.turn() < -1.5);
        // Breathing 0.72 to 0.78 wide, pulsing 128 to 240 grey.
        let (low, high) = breadths
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        assert!((low - 0.72).abs() < 1e-3 && (high - 0.78).abs() < 1e-3);
        let (low, high) = greys
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        assert!((low * 255.0 - 128.0).abs() < 2.0 && (high * 255.0 - 240.0).abs() < 2.0);
        // The spellproof stands whole; a turned aside arrow widens it by a tenth, back in 1 s.
        let mut spellproof = DarkWard::new(47.0, false);
        spellproof.update(dt);
        spellproof.flash();
        assert!((spellproof.breadth() - 1.1).abs() < 1e-6);
        for _ in 0..100 {
            spellproof.update(dt);
        }
        assert!((spellproof.breadth() - 1.0).abs() < 1e-3);
    }

    #[test]
    fn the_dark_helix_shows_three_seconds_on_and_stretches_as_it_fades() {
        let mut helix = DarkHelix::new(1047, 0.0).unwrap();
        let dt = 0.001;
        let (mut lived, mut first, mut brightest) = (0.0, None, (0.0, 0.0_f32));
        while !helix.done() {
            helix.update(dt);
            lived += dt;
            if helix.shows() && first.is_none() {
                first = Some(lived);
            }
            let alpha = helix.colour()[3];
            if alpha > brightest.1 {
                brightest = (lived, alpha);
            }
        }
        assert!((first.unwrap() - 3.0).abs() < 0.01);
        assert!((lived - (3.0 + 1.0 / 0.6)).abs() < 0.01, "{lived}");
        // Brightest about the middle of its phase, rounded down within 0.03 of it.
        assert!((brightest.0 - (3.0 + 0.5 / 0.6)).abs() < 0.06 && brightest.1 > 0.99);
        // Its steps' rise from 0.1 to about 1.2 (`0.1·e^{2.5·phase}`), its 50 steps a coil of
        // radius 20 whose foot rises with the phase.
        let mut half = DarkHelix::new(1048, 0.0).unwrap();
        for _ in 0..3833 {
            half.update(dt);
        }
        let [flat, upright] = half.ribbons();
        assert_eq!((flat.len(), upright.len()), (50, 50));
        let [inner, outer] = flat[0];
        assert!((inner[0].hypot(inner[1]) - 17.0).abs() < 1e-3);
        assert!((outer[0].hypot(outer[1]) - 23.0).abs() < 1e-3);
        assert!(inner[2] > 10.0 && inner[2] < 25.0, "{inner:?}");
        assert!(half.colour()[1] > 0.99);
    }

    #[test]
    fn the_gladiators_sights_last_as_the_originals() {
        let mut dice = Rng::of(7, 3, 1);
        let dt = 0.001;
        let run = |art: u16, dice: &mut Rng| {
            let mut sight = GladSight::new(art).unwrap();
            let (mut lived, mut most, mut auras) = (0.0, 0, Vec::new());
            while !sight.done() {
                sight.update(dt, ([0.0; 3], [0.0; 3]), dice);
                lived += dt;
                most = most.max(sight.system.particles.len());
                let shown = sight.auras().len();
                if auras.len() < shown {
                    auras.push(lived);
                }
                assert!(lived < 10.0);
            }
            (lived, most, auras)
        };
        // The awe: five auras 0.075 s apart, the last gone 1.5 s after it showed.
        let (lived, _, auras) = run(1014, &mut dice);
        assert_eq!(auras.len(), 5);
        assert!((auras[4] - auras[0] - 0.3).abs() < 0.01, "{auras:?}");
        assert!((lived - 1.8).abs() < 0.01, "{lived}");
        // The heroism: all its sparks at 0.65 s, gone with it at 1.3 s.
        let (lived, most, _) = run(1015, &mut dice);
        assert_eq!(most, 100);
        assert!((lived - 1.3).abs() < 0.01, "{lived}");
        // The hand of god: a spark every 0.05 s for 2.6 s, its last gone 0.64 s later.
        let (lived, most, _) = run(1012, &mut dice);
        assert!((lived - (2.6 + 0.6375)).abs() < 0.06, "{lived}");
        assert!((12..=14).contains(&most), "{most}");
        assert!(GladSight::new(1013).is_none());
    }

    #[test]
    fn a_blow_bleeds_from_a_fiftieth_of_the_health_in_the_types_blood() {
        assert!(!blow_bleeds(0, 100));
        assert!(!blow_bleeds(1, 100));
        assert!(blow_bleeds(2, 100) && blow_bleeds(1, 50));
        let red = blood_colour(2, 0);
        assert!((red[0] - 170.0 / 255.0).abs() < 1e-6 && red[1] == 0.0);
        assert!((blood_colour(3, 1)[1] - 170.0 / 255.0).abs() < 1e-6);
        assert_eq!(blood_colour(5, 0), [0.0; 3]);
        // Its fifty droplets at once, gone in 0.425 s, sideways at 50 to 80 ± 40.
        let mut dice = Rng::of(4, 7, 2);
        let mut bleed = Bleed::new(&mut dice);
        bleed.update(0.0, &mut dice);
        assert_eq!(bleed.system.particles.len(), 50);
        let mut lived = 0.0_f32;
        while !bleed.done() {
            bleed.update(0.001, &mut dice);
            lived += 0.001;
        }
        assert!((lived - 0.425).abs() < 0.01, "{lived}");
    }

    #[test]
    fn a_parade_flies_its_streaks_about_56_and_is_gone_in_a_quarter_second() {
        let mut dice = Rng::of(9, 1, 3);
        let mut parade = Parade::new(&mut dice);
        assert_eq!(parade.streaks.len(), 10);
        let head = parade.streaks[0][0];
        let mut lived = 0.0_f32;
        while !parade.done() {
            parade.update(0.001);
            lived += 0.001;
        }
        assert!((lived - 0.255).abs() < 0.002, "{lived}");
        let moved = parade.streaks[0][0];
        let flown = (0..3)
            .map(|k| (moved[k] - head[k]).powi(2))
            .sum::<f32>()
            .sqrt();
        assert!((flown - 56.0).abs() < 1.0, "{flown}");
        // Up, about 76° above the ground's plane, its spread of 0.2 on each axis bringing it to
        // about 60° at the least.
        assert!(moved[2] > 1.5 * moved[0].hypot(moved[1]));
    }

    #[test]
    fn a_master_bites_ghost_rolls_its_look_and_lives_its_seconds_and_one_more() {
        // Each roll the highest: the speed 1.3, the scale s/65, the turn 2π, the tilt 0.5.
        let ghost = MasterGhost::new(65.0, 15.0, &mut Ends(true));
        assert!((ghost.speed() - 1.3).abs() < 1e-6);
        assert!((ghost.scale - 1.0).abs() < 1e-6);
        assert!((ghost.turn - std::f32::consts::TAU).abs() < 1e-5);
        assert!((ghost.tilt - 0.5).abs() < 1e-6);
        let mut ghost = MasterGhost::new(50.0, 15.0, &mut Ends(false));
        assert!((ghost.scale - 50.0 / 55.0).abs() < 1e-6 && ghost.tilt == -0.5);
        let points: [[f32; 3]; 9] =
            std::array::from_fn(|k| [f32::from(u8::try_from(k).unwrap_or(0)), 0.0, 0.0]);
        // No width before it fades in, its whole 10 once it has.
        let width = |ghost: &MasterGhost| {
            let [a, b] = ghost.ribbon(&points)[0];
            (0..3)
                .map(|axis| (a[axis] - b[axis]).powi(2))
                .sum::<f32>()
                .sqrt()
                / ghost.scale
        };
        assert!(width(&ghost) < 1e-6);
        let mut seconds = 0.0;
        while !ghost.done() {
            ghost.update(0.05);
            seconds += 0.05;
            if (seconds - 2.0f32).abs() < 0.01 {
                assert!((width(&ghost) - 20.0).abs() < 1e-3);
            }
            assert!(seconds < 30.0);
        }
        assert!((seconds - 16.0).abs() < 0.1, "{seconds}");
    }

    #[test]
    fn a_ribbon_turns_its_points_and_lays_its_pairs_across_their_way() {
        let points: [[f32; 3]; 9] = std::array::from_fn(|k| {
            let k = f32::from(u8::try_from(k).unwrap_or(0));
            [k, 0.5 * k * k, 2.0 - k]
        });
        let made = ribbon(&points, (0.7, 0.4), 3.0, 2.0);
        // Worked apart from the code: the first pair, the fifth and the last, which keeps the
        // eighth's side.
        let want = [
            (
                0,
                [[-6.45857, 1.54798, 0.58829], [3.34323, -1.54798, 6.7802]],
            ),
            (
                4,
                [
                    [-7.74232, 16.26111, -3.05521],
                    [3.14149, 18.52132, -7.57563],
                ],
            ),
            (
                8,
                [
                    [-27.04096, 57.78102, -19.3902],
                    [-17.02064, 60.73375, -25.29566],
                ],
            ),
        ];
        for (k, pair) in want {
            for (side, want) in made[k].iter().zip(pair) {
                for (got, want) in side.iter().zip(want) {
                    assert!((got - want).abs() < 1e-3, "{k}: {:?}", made[k]);
                }
            }
        }
        // Points that do not move give no side.
        let still = ribbon(&[[1.0, 2.0, 3.0]; 9], (0.0, 0.0), 3.0, 1.0);
        assert_eq!(still[0], [[1.0, 2.0, 3.0]; 2]);
    }

    #[test]
    fn the_skulls_curse_takes_its_drops_by_its_creatures_size() {
        let curse = SkullCurse::new(10.0);
        assert_eq!(
            curse.layer(),
            Layer {
                life: -150.0,
                size: 9.0,
                ..Layer::default()
            }
        );
        let block = curse.block();
        assert_eq!(block.buoyancy, spread(17.0, 2.0));
        assert_eq!(block.size, spread(4.0, 1.0));
        assert_eq!(
            block.angle,
            spread(std::f32::consts::PI, std::f32::consts::PI)
        );
        assert_eq!(block.velocity, spread([0.0; 3], [3.0, 3.0, 3.0]));
        assert_eq!(block.offset, spread([0.0, 0.0, 8.0], [1.0; 3]));
        assert_eq!(block.interval, 0.008);
    }

    #[test]
    fn the_skulls_curse_emits_below_5_s_and_splashes_at_its_timer() {
        let mut curse = SkullCurse::new(25.0);
        let mut dice = Ends(true);
        let mut splashes = Vec::new();
        for step in 1..=10u8 {
            if let Some(angle) = curse.update(0.5, ([0.0; 3], [0.0; 3]), &mut dice) {
                splashes.push((step, angle));
            }
        }
        // At 5 s no drop is born: the youngest has aged half a second since 4.5 s.
        let youngest = curse
            .system
            .particles
            .iter()
            .map(|drop| drop.life)
            .fold(0.0, f32::max);
        assert!(youngest <= 180.0 + 1e-3, "{youngest}");
        // The first splash at 1.5 s, the next 2 s on at the highest roll, at the angle 2π.
        assert_eq!(splashes[0], (3, std::f32::consts::TAU));
        assert_eq!(splashes[1].0, 7);
    }

    #[test]
    fn the_skulls_curse_drops_blood_for_5_s_and_splashes_beside_it() {
        let mut curse = SkullCurse::new(25.0);
        let mut dice = Ends(false);
        let mut splashes = Vec::new();
        let mut seconds = 0.0;
        while !curse.done() {
            if let Some(angle) = curse.update(0.01, ([0.0; 3], [0.0; 3]), &mut dice) {
                splashes.push((seconds, angle));
            }
            seconds += 0.01;
            if (seconds - 4.0f32).abs() < 0.005 {
                assert!(
                    curse.system.particles.len() > 150,
                    "{}",
                    curse.system.particles.len()
                );
            }
            assert!(seconds < 10.0);
        }
        // Its drops for 5 s and the last one's 1.7 s.
        assert!((seconds - CURSE_LIFE).abs() < 0.05, "{seconds}");
        // A splash at 1.5 s, then one each second at the lowest rolls.
        assert!((splashes[0].0 - 1.49).abs() < 0.02, "{splashes:?}");
        assert!(
            (splashes[1].0 - splashes[0].0 - 1.0).abs() < 0.02,
            "{splashes:?}"
        );
        assert!(splashes.iter().all(|&(_, angle)| angle == 0.0));
        // The drops fall, grow and darken to nothing.
        let ramp = SkullCurse::ramp();
        assert_eq!(ramp.at(255.0), [0.996_093_75, 0.046_875, 0.0, 1.0]);
        assert!(ramp.at(0.0)[3] < 0.01);
        assert!(curse.block().buoyancy.value > 0.0 && curse.layer().size > 0.0);
    }

    #[test]
    fn the_berserks_ribbons_follow_its_frenzy_and_fade_over_its_seconds() {
        let mut dice = Rng::of(2, 7, 1);
        let mut berserk = Berserk::new(5.0, &mut dice);
        assert!((0.7..=1.3).contains(&berserk.speed()));
        let arc: [[f32; 3]; 9] = std::array::from_fn(|k| {
            let angle = f32::from(u8::try_from(k).unwrap_or(0)) * 0.314;
            [60.0 * angle.cos(), 60.0 * angle.sin(), 0.0]
        });
        berserk.update(0.5, 0.0);
        // One ribbon of the width 0.5 until its first beat, its pairs 10·0.5·fade either side.
        let ribbons = berserk.ribbons(&arc);
        assert_eq!(ribbons.len(), 1);
        let [a, b] = ribbons[0][3];
        let apart = a
            .iter()
            .zip(&b)
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f32>()
            .sqrt();
        let expected = 2.0 * 10.0 * 0.5 * 0.5 * berserk.scale;
        assert!((apart - expected).abs() < 1e-3, "{apart} {expected}");
        // A frenzy of 60% of its whole: 6 ribbons of the width 0.4.
        berserk.update(0.6, 0.6);
        assert_eq!(berserk.ribbons(&arc).len(), 6);
        assert!((berserk.width - 0.4).abs() < 1e-6);
        // None: one ribbon, still of the width 0.4; a frenzy of 3 its whole: 8 of 1.5 (#4082).
        let mut held = Berserk::new(60.0, &mut dice);
        held.update(1.0, 0.0);
        assert_eq!((held.ribbons(&arc).len(), held.width), (1, 0.4));
        held.update(1.0, 3.0);
        assert_eq!((held.ribbons(&arc).len(), held.width), (8, 1.5));
        held.update(1.0, 0.9);
        assert!((held.width - 0.6).abs() < 1e-6);
        berserk.update(1.0, 1.0);
        assert_eq!(berserk.ribbons(&arc).len(), 8);
        // Gone a second after its seconds.
        let mut clock = 2.1_f32;
        while !berserk.done() {
            berserk.update(0.01, 1.0);
            clock += 0.01;
            assert!(clock < 7.0);
        }
        assert!((clock - 6.0).abs() < 0.03, "{clock}");
    }

    #[test]
    fn the_war_cry_raises_three_ghosts_bursts_and_fades_with_its_glow() {
        let mut dice = Rng::of(9, 1, 7);
        let mut cry = WarCry::new(1.2);
        let dt = 1.0 / 60.0;
        let mut clock = 0.0_f32;
        let (mut seen, mut burst_at, mut highest) = ([false; 3], None, 0.0_f32);
        while !cry.done() {
            cry.update(dt, &mut dice);
            clock += dt;
            for (i, height, _, _) in cry.ghosts() {
                seen[i] = true;
                highest = highest.max(height);
            }
            if cry.burst() && burst_at.is_none() {
                burst_at = Some(clock);
                assert_eq!(cry.sparks.particles.len(), 170);
            }
            for spark in &cry.sparks.particles {
                assert!(spark.place[2] > -10.0);
            }
            assert!(clock < 5.0);
        }
        // Three ghosts, rising to 50; the burst at 1.1 / 1.2 s, the end 2.75 s after it.
        assert_eq!(seen, [true; 3]);
        assert!(highest > 49.0 && highest <= 50.2, "{highest}");
        let burst_at = burst_at.unwrap_or_default();
        assert!((burst_at - 1.1 / 1.2).abs() < 0.03, "{burst_at}");
        assert!((clock - burst_at - 2.75).abs() < 0.03, "{clock}");
        // White at its birth, black at its death.
        assert_eq!(
            cry.colour(255.0),
            [254.0 / 255.0, 254.0 / 255.0, 254.0 / 255.0, 1.0]
        );
        let death = cry.colour(0.0);
        assert!(death[..3].iter().all(|c| *c < 0.01) && death[3] == 1.0);
    }

    #[test]
    fn the_dwarfs_burrowing_builds_its_dome_down_holds_it_and_takes_it_back() {
        let mut dome = Burrow::new(8.0);
        let mut clock = 0.0_f32;
        let mut phases = Vec::new();
        while !dome.done() {
            dome.update(0.01);
            clock += 0.01;
            if phases.last() != Some(&dome.phase()) {
                phases.push(dome.phase());
            }
            assert!(clock < 12.0);
        }
        // Built over 1.11 s, held to 8 s, taken back over 1.30 s.
        assert_eq!(phases, [0, 1, 2, 3, 2, 1, 0]);
        assert!((clock - (8.0 + 3.5 / 2.7)).abs() < 0.03, "{clock}");
        let fresh = Burrow::new(1.0);
        assert!((fresh.lit_alpha() - 89.0 / 255.0).abs() < 1e-6);
        assert!((fresh.added_grey() - 178.0 / 255.0).abs() < 1e-6);
        assert_eq!(fresh.offsets()[0], [0.0, 1.0]);
    }

    #[test]
    fn the_war_crys_sign_sweeps_two_fans_of_rays_and_fades_over_its_seconds() {
        let mut sign = WarCrySign::new(5.0);
        assert!(sign.glow_half() == 0.0);
        // Faded in after 2 s, its phase 0.7 back from 1: 0.3.
        for _ in 0..200 {
            sign.update(0.01);
        }
        sign.update(0.01);
        assert!((sign.glow_half() - 30.0).abs() < 1e-4);
        let rays = sign.rays();
        // 32 rays of the 80 within the sweep, each twice.
        assert_eq!(rays.len(), 64, "{}", rays.len());
        let longest = rays.iter().map(|r| r.outer).fold(0.0_f32, f32::max);
        let shortest = rays.iter().map(|r| r.outer).fold(f32::MAX, f32::min);
        assert!(longest > 63.0 && longest <= 65.0, "{longest}");
        assert!((20.0..23.0).contains(&shortest), "{shortest}");
        // Opposite fans.
        assert!((rays[1].angle - rays[0].angle - std::f32::consts::PI).abs() < 1e-5);
        assert!(rays.iter().all(|r| r.alphas[0] == 1.0));
        // Its rays flash at some phases of a lap, three more times each.
        let mut probe = sign.clone();
        let mut flashed = false;
        for _ in 0..286 {
            probe.update(0.01);
            flashed |= probe.rays().iter().any(|r| r.alphas.len() == 4);
        }
        assert!(flashed);
        // Gone 2 s past its seconds.
        let mut clock = 2.01_f32;
        while !sign.done() {
            sign.update(0.01);
            clock += 0.01;
            assert!(clock < 8.0);
        }
        assert!((clock - 7.0).abs() < 0.03, "{clock}");
    }

    #[test]
    fn the_dwarfs_greed_sparkles_gold_about_his_neck_with_a_leaping_light() {
        let mut dice = Rng::of(4, 4, 2);
        let mut greed = Greed::new(3.0);
        greed.update(0.01, &mut dice);
        let first = greed.light_point();
        // The light 15 under the neck within (18, 18, 20), flaring up and out over 0.2 s.
        assert!(first[0].abs() <= 18.0 && first[1].abs() <= 18.0);
        assert!((-35.0..=5.0).contains(&first[2]), "{first:?}");
        for _ in 0..9 {
            greed.update(0.01, &mut dice);
        }
        let bright = greed.light_colour();
        assert!(
            bright[0] > 1.9 && (bright[1] - bright[0] / 2.0).abs() < 1e-5,
            "{bright:?}"
        );
        for _ in 0..12 {
            greed.update(0.01, &mut dice);
        }
        assert_ne!(greed.light_point(), first);
        // About 45 sparks alive at once (one every 0.007 s, 0.32 s each), within reach of it.
        for _ in 0..100 {
            greed.update(0.01, &mut dice);
        }
        let alive = greed.sparks.particles.len();
        assert!((40..=50).contains(&alive), "{alive}");
        for spark in &greed.sparks.particles {
            assert!(spark.place[2] <= 5.0 + 1e-3 && spark.place[2] >= -35.0 - 1e-3);
        }
        // Born black, gold through its middle, a white core.
        assert_eq!(greed.colour(255.0, false), [0.0, 0.0, 0.0, 1.0]);
        let gold = greed.colour(128.0, false);
        assert!((gold[0] - 223.0 / 255.0).abs() < 1e-5 && (gold[2] - 17.0 / 255.0).abs() < 1e-5);
        assert!((greed.colour(128.0, true)[1] - 254.0 / 255.0).abs() < 1e-5);
        // Ends 0.32 s after its seconds.
        let mut clock = 1.22_f32;
        while !greed.done() {
            greed.update(0.01, &mut dice);
            clock += 0.01;
            assert!(clock < 4.0);
        }
        assert!((clock - 3.32).abs() < 0.03, "{clock}");
    }

    #[test]
    fn the_dwarfs_armour_and_steel_breathe_turn_and_fade_over_their_seconds() {
        let mut armour = DwarfArmour::new(false, 10.0);
        let steel = DwarfArmour::new(true, 10.0);
        assert_eq!(armour.texture(), "fx_dwarf_panzer");
        assert_eq!(steel.texture(), "fx_dwarf_stahl");
        // At its start the armour red, the steel blue.
        assert!(
            (armour.colour()[0] - 0.85).abs() < 1e-6 && (armour.colour()[1] - 0.15).abs() < 1e-6
        );
        assert!((steel.colour()[0] - 0.45).abs() < 1e-6 && steel.colour()[2] == 1.0);
        // Faded in after 2 s: its first ring at 140, its copies from 45 down, 71 in all.
        for _ in 0..210 {
            armour.update(0.01);
        }
        let rings = armour.rings();
        assert_eq!(rings.len(), 71);
        assert!((rings[0].1[3] - 140.0 / 255.0).abs() < 1e-6);
        assert!((rings[1].1[3] - 45.0 / 255.0).abs() < 1e-6);
        assert!((rings[1].1[2] - 34.0 / 255.0).abs() < 1e-6);
        // Its column 0.2·(sin t + 2) a copy apart, 69 copies up.
        let top = rings[70].0;
        let expected = 69.0 * 0.2 * (armour.clock.sin() + 2.0);
        assert!((top - expected).abs() < 1e-3, "{top} {expected}");
        assert!(armour.turn() < 0.0 && DwarfArmour::new(true, 1.0).turn() == 0.0);
        // It fades out from 9.5 s and is gone 2 s on.
        let mut clock = 2.1_f32;
        while !armour.done() {
            armour.update(0.01);
            clock += 0.01;
            assert!(clock < 12.0);
        }
        assert!((clock - 11.5).abs() < 0.03, "{clock}");
    }

    #[test]
    fn the_call_of_deaths_sign_spins_braking_and_fades_over_its_three() {
        let mut sign = DoomSign::new(50.0);
        assert!(sign.signs().is_empty());
        assert!((sign.half() - 70.0).abs() < 1e-4);
        sign.update(0.1);
        // At 0.1 s its fade 2.83: two whole, turned 3 and 1, and one of 211 turned 0.6.
        let signs = sign.signs();
        assert_eq!(signs.len(), 3);
        assert!((signs[0].0 - 3.0).abs() < 1e-4 && signs[0].1 == 1.0);
        assert!((signs[1].0 - 1.0).abs() < 1e-4);
        assert!((signs[2].0 - 0.6).abs() < 1e-4);
        assert!((signs[2].1 - 211.0 / 255.0).abs() < 1e-4, "{}", signs[2].1);
        let mut lived = 0.1_f32;
        while !sign.done() {
            sign.update(0.01);
            lived += 0.01;
            assert!(lived < 2.0);
        }
        // Gone at 3 / 1.7 s.
        assert!((lived - 3.0 / 1.7).abs() < 0.02, "{lived}");
    }

    #[test]
    fn the_changelings_sparks_fall_at_the_change_and_rise_at_the_change_back() {
        let mut dice = Rng::of(8, 1, 3);
        let points = [[0.0, 0.0, 40.0]; 30];
        let change = changeling_sparks(&points, false, &mut dice);
        let back = changeling_sparks(&points, true, &mut dice);
        assert_eq!(change.particles.len(), 30);
        assert!(
            change
                .particles
                .iter()
                .all(|p| (120.0..=180.0).contains(&p.buoyancy))
        );
        assert!(
            back.particles
                .iter()
                .all(|p| (-180.0..=-120.0).contains(&p.buoyancy))
        );
        assert!(back.particles.iter().all(|p| p.velocity == [0.0; 3]));
        assert!(
            change
                .particles
                .iter()
                .all(|p| (3.0..=7.0).contains(&p.size))
        );
        assert_eq!(
            change.ramp.at(0.0),
            [128.0 / 255.0, 1.0, 128.0 / 255.0, 1.0]
        );
        assert_eq!(change.ground, Some(0.0));
        assert_eq!(change.layer.size, -2.0);
    }

    #[test]
    fn a_weapon_bursts_into_still_blue_sparks_at_its_vertices() {
        // A model of 1,200 vertices in two meshes: 500 of them, every second one of each mesh.
        let picks = vertex_picks(&[700, 500]);
        assert_eq!(picks.len(), 500);
        assert_eq!(picks[1], (0, 2));
        assert_eq!(picks[350], (1, 0));
        assert_eq!(picks[499], (1, 298));
        // A small one: every vertex.
        assert_eq!(
            vertex_picks(&[3, 2]),
            [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1)]
        );
        assert!(vertex_picks(&[]).is_empty());
        let mut dice = Rng::of(4, 2, 9);
        let points = [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]];
        let burst = vertex_sparks(&points, WEAPON_SPARKS, &mut dice);
        assert_eq!(burst.particles.len(), 2);
        assert_eq!(burst.particles[1].place, [4.0, 5.0, 6.0]);
        assert!(
            burst
                .particles
                .iter()
                .all(|p| (4.0..=10.0).contains(&p.size))
        );
        assert_eq!(
            burst.ramp.at(128.0),
            [128.0 / 255.0, 128.0 / 255.0, 1.0, 1.0]
        );
        assert_eq!(burst.layer.size, -5.0);
        assert_eq!(burst.light, 0.0);
    }

    #[test]
    fn a_bleeds_splashes_fall_for_a_second_and_lie_twelve() {
        assert_eq!(
            [0, 1, 2, 3, 4, 5].map(bleed_splashes),
            [true, true, true, false, false, true]
        );
        let mut dice = Rng::of(4, 2, 9);
        let offsets: Vec<[f32; 2]> = (0..200).map(|_| splash_offset(&mut dice)).collect();
        for axis in 0..2 {
            let along = offsets.iter().map(|offset| offset[axis]);
            // Whole units of the world.
            assert!(
                along
                    .clone()
                    .all(|v| (-15.0..=15.0).contains(&v) && v.fract() == 0.0)
            );
            // Over the whole of ± 15.
            assert!(along.clone().fold(f32::MAX, f32::min) < -10.0);
            assert!(along.fold(f32::MIN, f32::max) > 10.0);
        }
        assert!(offsets.iter().any(|[x, y]| (x - y).abs() > 5.0));
        // The offset along `y` is the first roll, the one along `x` the second.
        let mut rolls = Rng::of(7, 7, 7);
        let [first, second] = [(); 2].map(|()| {
            let unit = f32::from(u16::try_from(rolls.below(0x8000)).unwrap()) / 32_767.0;
            (unit * 30.0 - 15.0).trunc()
        });
        assert_ne!(first, second);
        assert_eq!(splash_offset(&mut Rng::of(7, 7, 7)), [second, first]);
        let mut splashes = Splashes::new([170.0 / 255.0, 0.0, 0.0]);
        splashes.system = System::at_factor(100, 1.0);
        assert!(!splashes.done());
        // Half a second: a blob every 0.04 s.
        for _ in 0..50 {
            splashes.update(0.01, &mut dice);
        }
        let fallen = splashes.system.particles.len();
        assert!((11..=14).contains(&fallen), "{fallen}");
        // Past 1.1 s no more fall: 27 or so in all, flat within 25 of the place, still.
        for _ in 0..100 {
            splashes.update(0.01, &mut dice);
        }
        let all = splashes.system.particles.len();
        assert!((26..=29).contains(&all), "{all}");
        for blob in &splashes.system.particles {
            assert!(blob.place[0].abs() <= 25.0 && blob.place[1].abs() <= 25.0);
            assert_eq!(blob.place[2], 0.0);
            assert_eq!(blob.velocity, [0.0; 3]);
            assert!((1.0..=5.0).contains(&blob.size) && blob.frame < 4);
            assert!((0.0..=std::f32::consts::TAU).contains(&blob.angle));
        }
        // About the whole of ± 25, turned every way, of every frame.
        let blobs = &splashes.system.particles;
        assert!(blobs.iter().any(|blob| blob.place[0].abs() > 12.0));
        assert!(blobs.iter().any(|blob| blob.place[1].abs() > 12.0));
        assert!(blobs.iter().any(|blob| blob.angle < 2.0) && blobs.iter().any(|b| b.angle > 4.0));
        assert!((0..4).all(|frame| blobs.iter().any(|blob| blob.frame == frame)));
        assert!(!splashes.done());
        // At 1.1 s exactly none falls: two runs of 0.55 s drop as many as three.
        let fallen_by = |runs: usize| {
            let mut dice = Rng::of(4, 2, 9);
            let mut splashes = Splashes::new([1.0; 3]);
            splashes.system = System::at_factor(100, 1.0);
            for _ in 0..runs {
                splashes.update(0.55, &mut dice);
            }
            splashes.system.particles.len()
        };
        // The first at once, then one every 0.04 s after it.
        assert!(fallen_by(2) > 10, "{}", fallen_by(2));
        assert_eq!(fallen_by(2), fallen_by(3));
        // Whole in its blood until its last 36 parts, then fading.
        assert_eq!(splashes.ramp.at(255.0), [170.0 / 255.0, 0.0, 0.0, 1.0]);
        assert_eq!(splashes.ramp.at(40.0)[3], 1.0);
        let fading = splashes.ramp.at(18.0)[3];
        assert!(fading > 0.3 && fading < 0.7, "{fading}");
        // The first lies 12.75 s; the last falls at 1.1 s and is gone by 13.9 s.
        for _ in 0..120 {
            splashes.update(0.1, &mut dice);
        }
        assert!(splashes.system.particles.len() < all && !splashes.done());
        for _ in 0..10 {
            splashes.update(0.1, &mut dice);
        }
        assert!(splashes.done());
    }

    #[test]
    fn the_effect_33_puts_an_aura_of_its_whole_values_colour_over_the_head() {
        let colours = [-1, 0, 1, 2, 3, 4, 5, 6].map(power_aura);
        assert_eq!(
            colours,
            [
                None,
                Some(0xFF30_3030),
                Some(0xFF30_0000),
                Some(0xFF00_3000),
                Some(0xFF00_0030),
                Some(0xFF00_3030),
                Some(0xFFFF_8030),
                None
            ]
        );
        // At 0 ms both quads of the half side 20, unturned.
        assert_eq!(aura_quads(0), [(20.0, 0.0), (20.0, -0.0)]);
        // A quarter of the pulse on, the largest, 21; the first turned twice as far as the
        // second the other way.
        let [(half, first), (other, second)] = aura_quads(512);
        assert!((half - 21.0).abs() < 1e-4 && half == other);
        assert!((first - 0.0625).abs() < 1e-6 && (second + 0.03125).abs() < 1e-6);
        // Three quarters on, the smallest, 19; the time wraps at 65,536 ms.
        assert!((aura_quads(1536)[0].0 - 19.0).abs() < 1e-4);
        assert_eq!(aura_quads(65_536 + 512), aura_quads(512));
        assert!((aura_quads(65_535)[0].1 - 65_535.0 / 8192.0).abs() < 1e-3);
    }

    #[test]
    fn a_level_up_flares_gold_on_a_hero_dark_gold_on_a_follower_and_red_on_a_creature() {
        let colours = [Riser::Hero, Riser::Follower, Riser::Creature].map(Riser::colour);
        assert_eq!(colours, [0xFFD0_A527, 0xFFC0_9517, 0xFFC0_2020]);
        assert_eq!(Riser::of(true, false), Riser::Hero);
        assert_eq!(Riser::of(false, true), Riser::Follower);
        assert_eq!(Riser::of(false, false), Riser::Creature);
        // The hero's sparks are a statue's power-up's gold, (208, 165, 39).
        let mut dice = Rng::of(4, 2, 9);
        let burst = vertex_sparks(&[[0.0; 3]], Riser::Hero.colour(), &mut dice);
        assert_eq!(
            burst.ramp.at(0.0),
            [208.0 / 255.0, 165.0 / 255.0, 39.0 / 255.0, 1.0]
        );
    }

    #[test]
    fn the_force_of_hell_rains_sparks_along_its_blade_for_its_seconds() {
        let mut dice = Rng::of(6, 3, 8);
        let mut force = ForceOfHell::new(2.0);
        let blade = [[0.0, 0.0, 40.0], [0.0, 30.0, 70.0]];
        let dt = 0.01;
        let (mut lived, mut most) = (0.0_f32, 0);
        while !force.done() {
            force.update(dt, Some((blade, blade)), &mut dice);
            lived += dt;
            most = most.max(force.system.particles.len());
            assert!(lived < 5.0);
        }
        // About 85 alive at once (100 a second, 0.85 s each); its last gone 0.85 s after its
        // seconds.
        assert!((80..=90).contains(&most), "{most}");
        assert!((lived - 2.85).abs() < 0.03, "{lived}");
        // Its line: a bead every 2 units along the blade, 21 along its 42.
        let beads = FORCE_LINE.points(blade[0], blade[1]).len();
        assert_eq!(beads, 21);
        assert!((ForceOfHell::colour(255.0)[3] - 1.0).abs() < 1e-6);
        for _ in 0..100 {
            assert!((3.0..=4.0).contains(&ForceOfHell::bead_half(&mut dice)));
        }
        // A spark's trail is the bats' of its layer, its dots shrinking from 0.62 by 0.03: a
        // spark 0.05 s old leaves five.
        let spark = Particle {
            place: [0.0, 0.0, 50.0],
            velocity: [10.0, 0.0, 0.0],
            buoyancy: 60.0,
            size: 0.65,
            life: 240.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        };
        let trail = ForceOfHell::trail(&spark);
        assert_eq!(
            trail,
            spark_trail(
                &spark,
                &Layer {
                    life: -300.0,
                    ..Layer::default()
                }
            )
        );
        assert_eq!(trail.len(), 5);
        assert!((trail[0].1 - 0.63).abs() < 1e-6 && (trail[4].1 - 0.51).abs() < 1e-6);
        assert!((trail[0].0[0] + 0.1).abs() < 1e-5);
    }

    #[test]
    fn a_system_emits_its_first_particle_at_once_and_the_others_by_its_moment() {
        let blocks = [Block {
            size: spread(5.0, 0.0),
            offset: spread([1.0, 2.0, 3.0], [0.0; 3]),
            interval: 0.05,
            ..Block::default()
        }];
        let layers = [Layer {
            life: -100.0,
            ..Layer::default()
        }];
        let mut dice = crate::spawning::Rng::of(1, 2, 3);
        let mut system = System::at_factor(10, 1.0);
        // At its first call, one at once at its place and its block's offset, unaged.
        system.clock = 0.0144;
        system.emit_at(&blocks, &layers, 10, &mut dice, |_, _| [10.0, 0.0, 0.0]);
        assert_eq!(system.particles.len(), 1);
        assert_eq!(system.particles[0].place, [11.0, 2.0, 3.0]);
        assert_eq!(system.particles[0].life, 255.0);
        // The next a whole interval after that call, not after the clock's 0.
        system.clock = 0.0640;
        system.emit(&blocks, &layers, 10, &mut dice);
        assert_eq!(system.particles.len(), 1);
        system.clock = 0.0650;
        system.emit(&blocks, &layers, 10, &mut dice);
        assert_eq!(system.particles.len(), 2);
        assert!(system.particles[1].life < 255.0);
        // With no room none, and it tries again at its next call.
        let mut full = System::at_factor(0, 1.0);
        full.clock = 0.5;
        full.emit(&blocks, &layers, 0, &mut dice);
        assert!(full.particles.is_empty());
        full.emit(&blocks, &layers, 1, &mut dice);
        assert_eq!(full.particles.len(), 1);
        // A first call at the clock's 0 leaves its moment 0, and the next emits at once again.
        let mut early = System::at_factor(10, 1.0);
        early.emit(&blocks, &layers, 10, &mut dice);
        early.clock = 0.01;
        early.emit(&blocks, &layers, 10, &mut dice);
        assert_eq!(early.particles.len(), 2);
    }

    #[test]
    fn the_detail_stretches_the_emitters_intervals() {
        assert_eq!([0, 1, 2, 3].map(interval_factor), [2.2, 1.5, 1.0, 1.0]);
        let blocks = [Block {
            size: spread(5.0, 0.0),
            interval: 0.125,
            ..Block::default()
        }];
        let layers = [Layer::default()];
        let emitted = |factor: f32| {
            let mut system = System::at_factor(100, factor);
            let mut dice = crate::spawning::Rng::of(1, 2, 3);
            for clock in [0.5, 1.5] {
                system.clock = clock;
                system.emit(&blocks, &layers, 100, &mut dice);
            }
            system.particles.len()
        };
        // The first at once, then every 0.125 s at the detail 2, every 0.1875 s at 1, every
        // 0.275 s at 0.
        assert_eq!(
            [2, 1, 0].map(|detail| emitted(interval_factor(detail))),
            [1 + 8, 1 + 5, 1 + 3]
        );
    }

    #[test]
    fn a_burst_kept_reads_back_whole() {
        let burst = Burst {
            texture: "PARTICLE_GLOW01",
            grid: 2,
            blend: Blend::Over,
            layer: Layer {
                life: -150.0,
                ..Layer::default()
            },
            ramp: Ramp::new([1.0, 0.5, 0.25, 1.0], &[([0.0, 0.0, 0.0, 0.0], 200)]),
            particles: vec![Particle {
                place: [1.0, 2.0, 3.0],
                velocity: [0.5; 3],
                buoyancy: 0.1,
                size: 4.0,
                life: 120.0,
                angle: 0.3,
                spin: 0.2,
                layer: 0,
                frame: 1,
                colour: [0.9, 0.8, 0.7],
            }],
            ground: Some(5.0),
            light: 100.0,
            tinted: true,
            stream: Some(Stream {
                block: Block {
                    size: Spread {
                        value: 3.0,
                        spread: 1.0,
                    },
                    velocity: Spread {
                        value: [1.0, 2.0, 3.0],
                        spread: [0.5; 3],
                    },
                    interval: 0.01,
                    ..Block::default()
                },
                until: 0.5,
                count: 40,
            }),
        };
        let bytes = postcard::to_stdvec(&burst).unwrap();
        let back: Burst = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(back, burst);
        // Its texture's name is one copy, the same at each load.
        let again: Burst = postcard::from_bytes(&bytes).unwrap();
        assert!(std::ptr::eq(back.texture, again.texture));
        assert!(std::ptr::eq(
            statics::intern("PARTICLE_GLOW01"),
            back.texture
        ));
        // A ramp kept short reads back padded with none.
        let short = postcard::to_stdvec(&vec![[1.0_f32; 4]; 3]).unwrap();
        let ramp: Ramp = postcard::from_bytes(&short).unwrap();
        assert_eq!(&ramp.0[..3], &[[1.0; 4]; 3]);
        assert_eq!(ramp.0[3], [0.0; 4]);
    }

    #[test]
    fn a_system_kept_reads_back_with_its_clocks() {
        let mut system = System::at_factor(4, 1.5);
        system.clock = 2.5;
        system.particles.push(Particle {
            place: [0.0; 3],
            velocity: [0.0; 3],
            buoyancy: 0.0,
            size: 1.0,
            life: 50.0,
            angle: 0.0,
            spin: 0.0,
            layer: 0,
            frame: 0,
            colour: [1.0; 3],
        });
        let bytes = postcard::to_stdvec(&system).unwrap();
        let back: System = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(back, system);
    }

    #[test]
    fn a_laser_segment_tells_its_variant() {
        assert_eq!(LaserSegment::new(5, (2, 7)).variant(), 5);
        assert_eq!(LaserSegment::new(1, (0, 1)).variant(), 1);
    }

    #[test]
    fn an_explosion_tells_whether_a_traps() {
        let mut dice = crate::spawning::Rng::of(1, 2, 3);
        assert!(Explosion::new(true, &mut dice).trap());
        assert!(!Explosion::new(false, &mut dice).trap());
    }
}
