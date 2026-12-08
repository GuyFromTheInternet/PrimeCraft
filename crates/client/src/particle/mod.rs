//! The particles (Java: `client.particle.Particle` and its kinds, `ParticleEngine`, `LocalWind`, `TileSurface`).
//!
//! A Java particle is an `Entity`, and moves through the level as one: `Particle.move` is `Entity.move`, with its
//! collision, its step up, the blocks it is inside and the fire it touches. So here a particle implements
//! [`pc_world::entity::Entity`] too, and moves with WP07's [`entity_move`], the same code every entity moves with.
//! Particles never go into the level's entity arena: the [`ParticleEngine`] owns them, as the Java's did.
//!
//! [`ParticleBase`] holds `Particle`'s fields and derefs to [`EntityBase`]; the [`Particle`] trait holds what the kinds
//! override; the `particle_*` functions are `Particle`'s own bodies, for the kinds to call as `super`.
//!
//! A particle names its sprite as plain data ([`SpriteRef`]); the drawing looks it up in the atlas
//! ([`ParticleView`]). Randoms are drawn as Java drew them: `Math.random()` through [`pc_core::randoms::random`],
//! each particle's own random from its entity id, as every entity's is.

pub mod block_surface;
pub mod breaking_item;
pub mod bubble;
pub mod explode;
pub mod falling_leaf;
pub mod flame;
pub mod footstep;
pub mod heart;
pub mod lava;
pub mod local_wind;
pub mod note;
pub mod particle_engine;
pub mod portal;
pub mod red_dust;
pub mod smoke;
pub mod snow_shovel;
pub mod splash;
pub mod take_animation;
pub mod terrain;
pub mod water_drop;

pub use local_wind::LocalWind;
pub use particle_engine::{ParticleCamera, ParticleContext, ParticleEngine, ParticleFrame, ParticleSink};

use pc_core::{EntityId, mth, randoms};
use pc_render::gpu::RenderSystem;
use pc_render::particle::EntityPainter;
use pc_render::particle::particle_sprites::{ParticleSprite, ParticleSprites};
use pc_render::tesselator::Tesselator;
use pc_render::texture::{IconRef, TextureAtlas};
use pc_render::textures::Textures;
use pc_world::block::{Block, blocks, liquid};
use pc_world::entity::entity::{entity_get_light_color, entity_move};
use pc_world::entity::{Entity, EntityBase};
use pc_world::level::Level;
use pc_world::material::{self, Material};
use std::ops::{Deref, DerefMut};

/// The air near the ground and water, in kilograms a cubic metre: what drags on all that moves through them.
pub const AIR_DENSITY: f32 = 1.2;
pub const WATER_DENSITY: f32 = 1000.0;
/// Lying flat on a block, a flake shows the wind only its curled edge: about this share of its face (see
/// [`particle_drift`]).
pub const FLAT_EDGE: f32 = 0.15;
/// How fast into a block, in blocks a tick (1.2 metres a second), the particle must hit it to bounce at all: slower,
/// it comes to rest there, as physics engines take it, rather than bouncing ever lower.
const BOUNCE_SPEED: f64 = 0.06;

// ---- Java's float rules -----------------------------------------------------------------------------------------------

/// `Math.min(float, float)`: NaN if either is, and -0 below 0.
#[inline]
pub(crate) fn min_f(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && b.to_bits() == (-0.0f32).to_bits() {
        b
    } else if a <= b {
        a
    } else {
        b
    }
}

/// `Math.max(float, float)`.
#[inline]
pub(crate) fn max_f(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && a.to_bits() == (-0.0f32).to_bits() {
        b
    } else if a >= b {
        a
    } else {
        b
    }
}

/// `Math.min(double, double)`.
#[inline]
pub(crate) fn min_d(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && b.to_bits() == (-0.0f64).to_bits() {
        b
    } else if a <= b {
        a
    } else {
        b
    }
}

/// `Math.max(double, double)`.
#[inline]
pub(crate) fn max_d(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        a
    } else if a == 0.0 && b == 0.0 && a.to_bits() == (-0.0f64).to_bits() {
        b
    } else if a >= b {
        a
    } else {
        b
    }
}

/// `Math.signum(double)` as a byte: -1, 0 or 1 (NaN and zeros give 0).
#[inline]
fn signum_byte(v: f64) -> i8 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

/// `Math.random()`: in exact runs one seeded generator, as `util.Randoms.random()`.
#[inline]
pub(crate) fn math_random() -> f64 {
    randoms::random()
}

// ---- Sprites ------------------------------------------------------------------------------------------------------------

/// What a particle shows: a sprite of the particle atlas, a block's texture (a chip) or an item's (a poof).
#[derive(Clone, Debug)]
pub enum SpriteRef {
    Particle(ParticleSprite),
    /// A sprite of the block atlas.
    Block(IconRef),
    /// An item's texture, by name, on the item atlas.
    Item(&'static str),
}

/// What a frame's particles are drawn with: the camera's way and place, the atlases' sprites, and the level for their
/// light (Java: the arguments of `Particle.render` and its statics `xOff`, `yOff`, `zOff`).
pub struct ParticleView<'a> {
    pub level: &'a Level,
    pub sprites: &'a ParticleSprites,
    /// The item atlas, for items' textures; none, and they are not drawn.
    pub item_atlas: Option<&'a TextureAtlas>,
    /// The camera's way, for the particles that face it (`ParticleEngine.face`).
    pub xa: f32,
    pub ya: f32,
    pub za: f32,
    pub xa2: f32,
    pub za2: f32,
    /// The camera's place at the partial tick (`Particle.xOff` and the rest).
    pub x_off: f64,
    pub y_off: f64,
    pub z_off: f64,
}

impl ParticleView<'_> {
    /// The icon a sprite names; none for an item's the item atlas does not have.
    pub fn icon(&self, sprite: &SpriteRef) -> Option<IconRef> {
        match sprite {
            SpriteRef::Particle(s) => Some(self.sprites.get(*s).clone()),
            SpriteRef::Block(icon) => Some(icon.clone()),
            SpriteRef::Item(name) => self.item_atlas.map(|atlas| atlas.get_icon(name)),
        }
    }
}

// ---- The particle ------------------------------------------------------------------------------------------------------

/// `Particle`'s fields, after `Entity`'s, which it derefs to.
#[derive(Clone, Debug)]
pub struct ParticleBase {
    pub entity: EntityBase,
    /// The sprite drawn; none, and it is not drawn.
    pub sprite: Option<SpriteRef>,
    pub uo: f32,
    pub vo: f32,
    pub age: i32,
    pub lifetime: i32,
    pub size: f32,
    pub gravity: f32,
    pub r_col: f32,
    pub g_col: f32,
    pub b_col: f32,
    /// What the particle weighs, in kilograms, if it is a thing of its own weight in the air ([`ParticleBase::weighs`]);
    /// else 0.
    mass: f32,
    /// How hard the air drags on the particle for its weight, per block: half the air's density times its drag area
    /// over its mass; 0 if it is not a thing of its own weight in the air.
    drag: f32,
    /// Whether the particle is a wisp of the air itself ([`ParticleBase::of_the_air`]).
    of_air: bool,
    /// The air's velocity where the particle is, in blocks a tick, as [`particle_drift`] last found it.
    pub air_x: f32,
    pub air_y: f32,
    pub air_z: f32,
    /// Whether the particle is a thin flat bit ([`ParticleBase::flake_of`]), which lies flat on what it comes down on.
    flat: bool,
    /// How hard the particle grips what it lies on or touches: friction, about 0.6 for most things on most blocks.
    pub grip: f32,
    /// How springy the particle is: the share of its speed it keeps bouncing off a block of its own stuff; 0 if it
    /// does not bounce at all.
    pub bounce: f32,
    /// The faces of blocks the particle lay on or leaned against in its last move, by axis: -1 or 1 the way the block
    /// is, 0 none.
    touch_x: i8,
    touch_y: i8,
    touch_z: i8,
    /// Whether the particle is soft, a puff or a wisp that thins away as it goes, drawn over the water rather than
    /// before it; a solid one shrinks away instead.
    pub soft: bool,
    /// How many ticks the particle takes to go once it is done; 0: at once.
    pub end_ticks: i32,
    /// The ticks since the particle was done, or -1 while it lasts.
    ending: i32,
    /// Whether the particle is under water, below its surface.
    pub submerged: bool,
}

impl Deref for ParticleBase {
    type Target = EntityBase;
    fn deref(&self) -> &EntityBase {
        &self.entity
    }
}

impl DerefMut for ParticleBase {
    fn deref_mut(&mut self) -> &mut EntityBase {
        &mut self.entity
    }
}

impl ParticleBase {
    /// `new Particle(level, x, y, z, xa, ya, za)`, as the entity `id`: a 0.2 box at x, y, z, thrown off at random
    /// about the motion given, a random size and life.
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64) -> Self {
        let mut e = EntityBase::new(id);
        e.set_size(0.2, 0.2);
        e.height_offset = e.bb_height / 2.0;
        e.set_pos(x, y, z);
        e.xd = xa + ((math_random() * 2.0 - 1.0) as f32 * 0.4) as f64;
        e.yd = ya + ((math_random() * 2.0 - 1.0) as f32 * 0.4) as f64;
        e.zd = za + ((math_random() * 2.0 - 1.0) as f32 * 0.4) as f64;
        let speed = (math_random() + math_random() + 1.0) as f32 * 0.15;
        let dd = mth::sqrt_f64(e.xd * e.xd + e.yd * e.yd + e.zd * e.zd) as f64;
        e.xd = e.xd / dd * speed as f64 * 0.4f32 as f64;
        e.yd = e.yd / dd * speed as f64 * 0.4f32 as f64 + 0.1f32 as f64;
        e.zd = e.zd / dd * speed as f64 * 0.4f32 as f64;
        let uo = e.random.next_float() * 3.0;
        let vo = e.random.next_float() * 3.0;
        let size = (e.random.next_float() * 0.5 + 0.5) * 2.0;
        let lifetime = (4.0 / (e.random.next_float() * 0.9 + 0.1)) as i32;
        Self {
            entity: e,
            sprite: Some(SpriteRef::Particle(ParticleSprite::Generic(0))),
            uo,
            vo,
            age: 0,
            lifetime,
            size,
            gravity: 0.0,
            r_col: 1.0,
            g_col: 1.0,
            b_col: 1.0,
            mass: 0.0,
            drag: 0.0,
            of_air: false,
            air_x: 0.0,
            air_y: 0.0,
            air_z: 0.0,
            flat: false,
            grip: 0.6,
            bounce: 0.0,
            touch_x: 0,
            touch_y: 0,
            touch_z: 0,
            soft: false,
            end_ticks: 3,
            ending: -1,
            submerged: false,
        }
    }

    /// `setPower`: faster or slower by the power, but for the toss up every particle has.
    pub fn set_power(&mut self, power: f32) {
        self.xd *= power as f64;
        self.yd = (self.yd - 0.1f32 as f64) * power as f64 + 0.1f32 as f64;
        self.zd *= power as f64;
    }

    /// `Particle.scale`: bigger or smaller, box and all.
    pub fn scale_base(&mut self, scale: f32) {
        self.set_size(0.2 * scale, 0.2 * scale);
        self.size *= scale;
    }

    /// `remove()`: ends the particle, not at once but over its end ticks, as it thins or shrinks away, so that it
    /// does not blink out of the world. It goes on moving while it goes; ending it again changes nothing.
    pub fn remove(&mut self) {
        if self.ending < 0 {
            self.ending = 0;
        }
    }

    /// The ticks since the particle was done, or -1 while it lasts.
    pub fn ending(&self) -> i32 {
        self.ending
    }

    /// `isEnding`: whether the particle is done and going.
    pub fn is_ending(&self) -> bool {
        self.ending >= 0
    }

    /// `ended`: counts a tick of the particle's going, after its tick; whether it is gone now, to be dropped.
    pub fn ended(&mut self) -> bool {
        if self.ending >= 0 {
            let was = self.ending;
            self.ending += 1;
            if was >= self.end_ticks {
                self.entity.removed = true;
            }
        }
        self.entity.removed
    }

    /// `left`: how much is left of the particle as it goes: 1 while it lasts, falling smoothly to 0 over its end ticks.
    pub fn left(&self, a: f32) -> f32 {
        if self.ending <= 0 {
            return 1.0;
        }
        let gone = min_f(((self.ending - 1) as f32 + a) / self.end_ticks as f32, 1.0);
        1.0 - gone * gone * (3.0 - 2.0 * gone)
    }

    /// `Particle.alpha`: how opaque the particle is drawn; a soft one thins away as it goes.
    pub fn alpha_base(&self, a: f32) -> f32 {
        if self.soft { self.left(a) } else { 1.0 }
    }

    /// `Particle.shrink`: the share of its size the particle is drawn at; a solid one shrinks away as it goes.
    pub fn shrink_base(&self, a: f32) -> f32 {
        if self.soft { 1.0 } else { self.left(a) }
    }

    /// `thinning`: 1 until the share `from` of its life, then falling smoothly to 0 as its age reaches its lifetime.
    pub fn thinning(&self, a: f32, from: f32) -> f32 {
        let s = ((self.age as f32 + a) / self.lifetime as f32 - from) / (1.0 - from);
        let s = max_f(0.0, min_f(s, 1.0));
        1.0 - s * s * (3.0 - 2.0 * s)
    }

    /// `weighs`: a thing of its own weight in the air, so many kilograms with so many square metres of drag area.
    pub fn weighs(&mut self, kilograms: f32, drag_area: f32) {
        self.mass = kilograms;
        self.drag = AIR_DENSITY * drag_area / (2.0 * kilograms);
        self.of_air = false;
        self.flat = false;
    }

    /// `chunkOf`: a chunk of a material so dense, in kilograms a cubic metre, and so big each way.
    pub fn chunk_of(&mut self, density: f32, size: f32) {
        self.weighs(density * size * size * size, size * size);
    }

    /// `flakeOf`: a thin flat bit, so many kilograms a square metre of it, and so big each way.
    pub fn flake_of(&mut self, kilograms_per_square_metre: f32, size: f32) {
        self.weighs(kilograms_per_square_metre * size * size, size * size);
        self.flat = true;
    }

    /// `ballOf`: a ball, a drop of water or a blob of lava, so dense and so wide; drag coefficient 0.47.
    pub fn ball_of(&mut self, density: f32, diameter: f32) {
        let r = diameter * 0.5;
        let pi = std::f32::consts::PI;
        self.weighs(density * 4.0 / 3.0 * pi * r * r * r, 0.47 * pi * r * r);
    }

    /// `ofTheAir`: a wisp of the air itself, which goes as the air goes.
    pub fn of_the_air(&mut self) {
        self.mass = 0.0;
        self.drag = 0.0;
        self.of_air = true;
    }

    /// `feelAir`: the air's velocity where the particle is, after [`ParticleBase::submerged`].
    pub fn feel_air(&mut self, level: &Level, air: Option<&mut LocalWind>) {
        self.air_x = 0.0;
        self.air_y = 0.0;
        self.air_z = 0.0;
        let Some(air) = air else { return };
        if self.submerged {
            return;
        }
        let v = air.velocity_at(level, self.x, self.y, self.z);
        self.air_x = v[0];
        self.air_y = v[1];
        self.air_z = v[2];
    }

    /// `dragShare`: of the difference between the air's velocity and the particle's, the share its drag makes up in
    /// a tick, the drag so many times as hard.
    pub fn drag_share(&self, times: f32) -> f32 {
        let ux = self.air_x - self.xd as f32;
        let uy = self.air_y - self.yd as f32;
        let uz = self.air_z - self.zd as f32;
        let k = self.drag * times * mth::sqrt(ux * ux + uy * uy + uz * uz);
        k / (1.0 + k)
    }

    /// `slowInAir`: slows a wisp's own motion through the air by the share `keep` in a tick.
    pub fn slow_in_air(&mut self, keep: f32) {
        self.xd = self.air_x as f64 + (self.xd - self.air_x as f64) * keep as f64;
        self.yd = self.air_y as f64 + (self.yd - self.air_y as f64) * keep as f64;
        self.zd = self.air_z as f64 + (self.zd - self.air_z as f64) * keep as f64;
    }

    /// `drag()`.
    pub fn drag(&self) -> f32 {
        self.drag
    }

    /// `mass()`: what it weighs, in kilograms.
    pub fn mass(&self) -> f32 {
        self.mass
    }

    /// `fallSpeed()`: the fastest it falls through still air, in metres a second.
    pub fn fall_speed(&self) -> f32 {
        if self.drag > 0.0 { mth::sqrt(9.81 / self.drag) } else { 0.0 }
    }

    /// `ofAir()`.
    pub fn of_air(&self) -> bool {
        self.of_air
    }

    /// `lying`: whether it lay on a block in its last move.
    pub fn lying(&self) -> bool {
        self.touch_y < 0
    }

    /// `side`: the side of a block it leaned on in its last move: 1 one facing along x, 2 along z; 0 none.
    pub fn side(&self) -> i32 {
        if self.touch_x != 0 {
            1
        } else if self.touch_z != 0 {
            2
        } else {
            0
        }
    }

    /// `contact`: 0 in the air, 1 lying on a block, 2 against a block's side or under one.
    pub fn contact(&self) -> i32 {
        if self.touch_y < 0 {
            1
        } else if self.touch_x != 0 || self.touch_y != 0 || self.touch_z != 0 {
            2
        } else {
            0
        }
    }

    /// `touched`: the block just past the particle's side along an axis (0 x, 1 y, 2 z), the way given by its sign.
    fn touched(&self, level: &Level, axis: i32, way: f64) -> Option<&'static dyn Block> {
        let bb = &self.bb;
        let side = |lo: f64, hi: f64, this: i32| {
            if axis == this { if way > 0.0 { hi + 0.01 } else { lo - 0.01 } } else { (lo + hi) * 0.5 }
        };
        let px = side(bb.x0, bb.x1, 0);
        let py = side(bb.y0, bb.y1, 1);
        let pz = side(bb.z0, bb.z1, 2);
        let id = level.get_tile(mth::floor_f64(px), mth::floor_f64(py), mth::floor_f64(pz));
        if id > 0 { blocks().get(id) } else { None }
    }

    /// `gripOn`: how hard it grips the block it presses on along an axis, the way given.
    fn grip_on(&self, level: &Level, axis: i32, press: f64) -> f32 {
        if press == 0.0 {
            return 0.0;
        }
        match self.touched(level, axis, press) {
            None => self.grip,
            Some(tile) => self.grip * holds(tile),
        }
    }

    /// `hold`: friction from the blocks it presses on, along each axis as hard as given, signed the way the block is.
    fn hold(&mut self, level: &Level, press_x: f64, press_y: f64, press_z: f64) {
        let held = self.grip_on(level, 0, press_x) as f64 * press_x.abs()
            + self.grip_on(level, 1, press_y) as f64 * press_y.abs()
            + self.grip_on(level, 2, press_z) as f64 * press_z.abs();
        if held <= 0.0 {
            return;
        }
        let tx = if press_x != 0.0 { 0.0 } else { self.xd };
        let ty = if press_y != 0.0 { 0.0 } else { self.yd };
        let tz = if press_z != 0.0 { 0.0 } else { self.zd };
        let sliding = (tx * tx + ty * ty + tz * tz).sqrt();
        if sliding > 0.0 {
            let keep = max_d(0.0, 1.0 - held / sliding);
            if press_x == 0.0 {
                self.xd *= keep;
            }
            if press_y == 0.0 {
                self.yd *= keep;
            }
            if press_z == 0.0 {
                self.zd *= keep;
            }
        }
    }

    /// `rebound`: the share of its speed it bounces back with off the block it hits along an axis.
    fn rebound(&self, level: &Level, axis: i32, hit: f64) -> f64 {
        if self.bounce <= 0.0 || hit.abs() <= BOUNCE_SPEED {
            return 0.0;
        }
        match self.touched(level, axis, hit) {
            None => 0.0,
            Some(tile) => ((self.bounce * springiness(tile.material())) as f64).sqrt(),
        }
    }
}

/// `holds`: how much a block's face holds what lies on it, against most blocks', from its slipperiness.
fn holds(tile: &dyn Block) -> f32 {
    max_f(0.05, min_f((1.0 - tile.props().friction) / 0.4, 1.5))
}

/// `springiness`: the share of its speed a piece of a material keeps bouncing off a broad face of the same.
pub fn springiness(m: &Material) -> f32 {
    if *m == material::METAL {
        0.6
    } else if *m == material::STONE || *m == material::GLASS {
        0.5
    } else if *m == material::WOOD || *m == material::PISTON {
        0.4
    } else if *m == material::ICE {
        0.35
    } else if *m == material::CACTUS {
        0.2
    } else if *m == material::DIRT || *m == material::GRASS {
        0.15
    } else if *m == material::SAND {
        0.1
    } else if *m == material::CLAY || *m == material::LEAVES || *m == material::PLANT {
        0.05
    } else if *m == material::CLOTH
        || *m == material::SNOW
        || *m == material::TOP_SNOW
        || *m == material::SPONGE
        || *m == material::CAKE
        || *m == material::WEB
    {
        0.02
    } else {
        // TNT, pumpkins, torches, rails, levers and the like: firm, of wood and iron and stone.
        0.3
    }
}

/// `isUnderWater`: whether x, y, z is in a water block, below the water's surface in it.
pub fn is_under_water(level: &Level, x: f64, y: f64, z: f64) -> bool {
    let bx = mth::floor_f64(x);
    let by = mth::floor_f64(y);
    let bz = mth::floor_f64(z);
    if *level.get_material(bx, by, bz) != material::WATER {
        return false;
    }
    *level.get_material(bx, by + 1, bz) == material::WATER
        || y < ((by + 1) as f32 - liquid::get_height(level.get_data(bx, by, bz))) as f64
}

/// What every particle kind overrides of `Particle`. A kind is an [`Entity`] too (see the module documentation).
pub trait Particle: Entity {
    fn particle(&self) -> &ParticleBase;

    fn particle_mut(&mut self) -> &mut ParticleBase;

    /// `drift(air)`: feels the air, before its tick moves it.
    fn drift(&mut self, level: &Level, air: Option<&mut LocalWind>) {
        particle_drift(self.particle_mut(), level, air);
    }

    /// `tick()`.
    fn tick(&mut self, level: &mut Level) {
        particle_tick(self, level);
    }

    /// `render(t, a, xa, ya, za, xa2, za2)`: its quads, facing the camera.
    fn render(&mut self, t: &mut Tesselator, view: &ParticleView<'_>, a: f32) {
        particle_render(self, t, view, a);
    }

    /// `render` for the particles drawn with the entities (`renderLit`, texture 3), which draw themselves their own
    /// way, some through the entities' renderers (`painter`, when the frame has them). The rest are drawn as Java drew
    /// them there, facing nowhere: as nothing.
    fn render_lit(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        t: &mut Tesselator,
        view: &ParticleView<'_>,
        a: f32,
        painter: Option<&mut EntityPainter<'_>>,
    ) {
        let _ = (rs, textures, painter);
        self.render(t, view, a);
    }

    /// `getParticleTexture`: 0 the particle atlas, 1 the block atlas, 2 the item atlas, 3 drawn by itself with the
    /// entities.
    fn get_particle_texture(&self) -> i32 {
        0
    }

    /// `getLightColor(a)`: the light it is drawn in.
    fn get_light_color(&self, level: &Level, a: f32) -> i32 {
        let _ = a;
        entity_get_light_color(self.base(), level)
    }

    /// `alpha(a)`.
    fn alpha(&self, a: f32) -> f32 {
        self.particle().alpha_base(a)
    }

    /// `shrink(a)`.
    fn shrink(&self, a: f32) -> f32 {
        self.particle().shrink_base(a)
    }

    /// `scale(scale)`.
    fn scale(&mut self, scale: f32) {
        self.particle_mut().scale_base(scale);
    }

    /// `kind()`: what kind of particle it is, as the test harness counts them (the Java class's simple name).
    fn kind_name(&self) -> String;

    /// A chip of a block, if it is one.
    fn as_terrain(&self) -> Option<&terrain::TerrainParticle> {
        None
    }

    /// A falling leaf, if it is one.
    fn as_falling_leaf(&self) -> Option<&falling_leaf::FallingLeafParticle> {
        None
    }
}

/// `Particle.drift`: the air where it is drags on it. A thing of its own weight ([`ParticleBase::weighs`]) is dragged
/// by the air going past it by its drag times the square of that speed, water eight hundred times as hard; a flake
/// lying flat shows the air only its curled edge, which lifts it as hard as it pushes it; a wisp of the air goes with
/// it from the first. Anything else the air leaves be.
pub fn particle_drift(p: &mut ParticleBase, level: &Level, air: Option<&mut LocalWind>) {
    p.submerged = is_under_water(level, p.x, p.y, p.z);
    if !p.of_air && p.drag <= 0.0 {
        return;
    }
    p.feel_air(level, air);
    if p.of_air {
        if p.age == 0 {
            p.xd += p.air_x as f64;
            p.yd += p.air_y as f64;
            p.zd += p.air_z as f64;
        }
    } else {
        let lying_flat = p.flat && p.touch_y < 0 && !p.submerged;
        let times = if p.submerged {
            WATER_DENSITY / AIR_DENSITY
        } else if lying_flat {
            FLAT_EDGE
        } else {
            1.0
        };
        let share = p.drag_share(times);
        let ux = p.air_x as f64 - p.xd;
        let uz = p.air_z as f64 - p.zd;
        p.xd += ux * share as f64;
        p.yd += (p.air_y as f64 - p.yd) * share as f64;
        p.zd += uz * share as f64;
        if lying_flat {
            p.yd += (ux * ux + uz * uz).sqrt() * share as f64;
        }
    }
}

/// `move(xa, ya, za)`: `Entity.move`, which particles do not override.
pub fn particle_move<P: Particle + ?Sized>(p: &mut P, level: &mut Level, xa: f64, ya: f64, za: f64) {
    entity_move(p.as_entity_mut(), level, xa, ya, za);
}

/// `moveTouching`: moves the particle by its velocity against the blocks it meets, as a thing of its own weight. A
/// block it is pushed into pushes back as hard, and along the block's face friction holds it by its grip times that
/// push, as far as stopping it; a springy bit that hits a block hard bounces back.
pub fn move_touching<P: Particle + ?Sized>(p: &mut P, level: &mut Level) {
    // Lying or leaning where it was last move, and pressing there still: held by how hard it presses now, before it
    // moves, so that what friction holds does not creep. Each press is signed the way its block is.
    let b = p.particle_mut();
    let press_x = if b.touch_x != 0 && b.xd * b.touch_x as f64 > 0.0 { b.xd } else { 0.0 };
    let press_y = if b.touch_y != 0 && b.yd * b.touch_y as f64 > 0.0 { b.yd } else { 0.0 };
    let press_z = if b.touch_z != 0 && b.zd * b.touch_z as f64 > 0.0 { b.zd } else { 0.0 };
    b.hold(level, press_x, press_y, press_z);
    let (vx, vy, vz) = (b.xd, b.yd, b.zd);
    particle_move(p, level, vx, vy, vz);
    let b = p.particle_mut();
    // Where a block stopped it, move took its speed into the block.
    let nx = vx - b.xd;
    let ny = vy - b.yd;
    let nz = vz - b.zd;
    b.touch_x = signum_byte(nx);
    b.touch_y = signum_byte(ny);
    b.touch_z = signum_byte(nz);
    // Blocks it hits anew: it bounces off them if it hits them hard, and they hold it as hard as they push it back.
    let hx = if press_x != 0.0 { 0.0 } else { nx };
    let hy = if press_y != 0.0 { 0.0 } else { ny };
    let hz = if press_z != 0.0 { 0.0 } else { nz };
    let ex = b.rebound(level, 0, hx);
    let ey = b.rebound(level, 1, hy);
    let ez = b.rebound(level, 2, hz);
    b.hold(level, hx * (1.0 + ex), hy * (1.0 + ey), hz * (1.0 + ez));
    if ex > 0.0 {
        b.xd = -hx * ex;
    }
    if ey > 0.0 {
        b.yd = -hy * ey;
    }
    if ez > 0.0 {
        b.zd = -hz * ez;
    }
}

/// `Particle.tick`: it ages, falls by its gravity and moves: held by the blocks it touches if it is a thing of its
/// own weight, else slowing by itself, as the game's particles did.
pub fn particle_tick<P: Particle + ?Sized>(p: &mut P, level: &mut Level) {
    let b = p.particle_mut();
    b.xo = b.x;
    b.yo = b.y;
    b.zo = b.z;
    let age = b.age;
    b.age += 1;
    if age >= b.lifetime {
        b.remove();
    }
    b.yd -= 0.04 * b.gravity as f64;
    if b.drag > 0.0 {
        // A thing of its own weight: the air drags on it (drift), and the blocks it lies on or touches hold it.
        move_touching(p, level);
    } else {
        // Not one: it slows by itself, as the game's particles did.
        let (xd, yd, zd) = (b.xd, b.yd, b.zd);
        particle_move(p, level, xd, yd, zd);
        let b = p.particle_mut();
        b.xd *= 0.98f32 as f64;
        b.yd *= 0.98f32 as f64;
        b.zd *= 0.98f32 as f64;
        if b.on_ground {
            b.xd *= 0.7f32 as f64;
            b.zd *= 0.7f32 as f64;
        }
    }
}

/// The light a particle is drawn in (`useLight`): its own, from where it is.
pub fn use_light<P: Particle + ?Sized>(p: &P, t: &mut Tesselator, level: &Level, a: f32) {
    t.tex2(p.get_light_color(level, a));
}

/// `Particle.render`: a square of its sprite facing the camera, as big as it is, in its colour and light.
pub fn particle_render<P: Particle + ?Sized>(p: &P, t: &mut Tesselator, view: &ParticleView<'_>, a: f32) {
    let b = p.particle();
    let Some(icon) = b.sprite.as_ref().and_then(|s| view.icon(s)) else { return };
    let u0 = icon.get_u0();
    let u1 = icon.get_u(15.984f32 as f64);
    let v0 = icon.get_v0();
    let v1 = icon.get_v(15.984f32 as f64);
    let r = 0.1 * b.size * p.shrink(a);
    let (x, y, z) = interpolated(b, view, a);
    use_light(p, t, view.level, a);
    t.color_fa(b.r_col, b.g_col, b.b_col, p.alpha(a));
    quad(t, view, x, y, z, r, u1, u0, v0, v1);
}

/// Where a particle is at the partial tick, from the camera (`(float)(xo + (x - xo) * a - xOff)`).
pub fn interpolated(b: &ParticleBase, view: &ParticleView<'_>, a: f32) -> (f32, f32, f32) {
    let a = a as f64;
    (
        (b.xo + (b.x - b.xo) * a - view.x_off) as f32,
        (b.yo + (b.y - b.yo) * a - view.y_off) as f32,
        (b.zo + (b.z - b.zo) * a - view.z_off) as f32,
    )
}

/// The four corners of a particle's square, r out each way from x, y, z, facing the camera, in `Particle.render`'s
/// order: the first two at `ua` across the texture, the last two at `ub` (`Particle.render` has u1 first, a broken
/// item's poof u0).
#[allow(clippy::too_many_arguments)]
pub fn quad(
    t: &mut Tesselator,
    v: &ParticleView<'_>,
    x: f32,
    y: f32,
    z: f32,
    r: f32,
    ua: f32,
    ub: f32,
    v0: f32,
    v1: f32,
) {
    let (xa, ya, za, xa2, za2) = (v.xa, v.ya, v.za, v.xa2, v.za2);
    t.vertex_uv(
        (x - xa * r - xa2 * r) as f64,
        (y - ya * r) as f64,
        (z - za * r - za2 * r) as f64,
        ua as f64,
        v1 as f64,
    );
    t.vertex_uv(
        (x - xa * r + xa2 * r) as f64,
        (y + ya * r) as f64,
        (z - za * r + za2 * r) as f64,
        ua as f64,
        v0 as f64,
    );
    t.vertex_uv(
        (x + xa * r + xa2 * r) as f64,
        (y + ya * r) as f64,
        (z + za * r + za2 * r) as f64,
        ub as f64,
        v0 as f64,
    );
    t.vertex_uv(
        (x + xa * r - xa2 * r) as f64,
        (y - ya * r) as f64,
        (z + za * r - za2 * r) as f64,
        ub as f64,
        v1 as f64,
    );
}

/// Implements [`Entity`] for a particle kind that derefs to [`ParticleBase`]: no step sounds, and `remove` ends it
/// over its end ticks, as `Particle` overrode them.
#[macro_export]
macro_rules! particle_entity {
    ($t:ty) => {
        impl pc_world::entity::Entity for $t {
            pc_world::entity_common!(pc_world::entity::EntityKind::Other);

            fn make_step_sound(&self) -> bool {
                false
            }

            fn remove(&mut self, _level: &mut pc_world::level::Level) {
                $crate::particle::Particle::particle_mut(self).remove();
            }
        }
    };
}

/// Implements `Deref` and `DerefMut` to [`ParticleBase`] through a field.
#[macro_export]
macro_rules! particle_deref {
    ($t:ty, $field:ident) => {
        impl ::std::ops::Deref for $t {
            type Target = $crate::particle::ParticleBase;
            fn deref(&self) -> &$crate::particle::ParticleBase {
                &self.$field
            }
        }

        impl ::std::ops::DerefMut for $t {
            fn deref_mut(&mut self) -> &mut $crate::particle::ParticleBase {
                &mut self.$field
            }
        }
    };
}

/// The plain `Particle`, which the engine never makes by name but its tests do.
#[derive(Clone, Debug)]
pub struct PlainParticle {
    p: ParticleBase,
}

particle_deref!(PlainParticle, p);
particle_entity!(PlainParticle);

impl PlainParticle {
    pub fn new(id: EntityId, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64) -> Self {
        Self { p: ParticleBase::new(id, x, y, z, xa, ya, za) }
    }
}

impl Particle for PlainParticle {
    fn particle(&self) -> &ParticleBase {
        &self.p
    }

    fn particle_mut(&mut self) -> &mut ParticleBase {
        &mut self.p
    }

    fn kind_name(&self) -> String {
        "Particle".into()
    }
}
