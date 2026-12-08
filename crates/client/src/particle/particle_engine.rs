//! The particles in the world: made, moved, broken off blocks and drawn (Java: `client.particle.ParticleEngine`, with
//! the two renderer methods that made particles, `LevelRenderer.addParticle` by name and the particle half of
//! `LevelRenderer.levelEvent`).
//!
//! **Four layers**, by `getParticleTexture`: the particle atlas, the block atlas (chips), the item atlas (poofs), and
//! those drawn with the entities. Each holds at most 4000; a new one past that pushes out the oldest. Each tick every
//! particle feels the air ([`LocalWind`]), then ticks, then counts a tick of its going; one gone is dropped. Java's
//! loop over each layer's list by index is kept, with its quirks: a particle made during another's tick (a lava drop's
//! smoke) is added at once and ticks in the same loop; and at the cap, where adding pushes out the front, the index
//! the loop drops is the one after the particle that ended.
//!
//! **Asking for particles.** Entities and blocks ask the level for a particle by name (`Level::add_particle`), which
//! tells its listeners. A listener gets no access to the level, so the client's level listener hands what it hears to
//! a [`ParticleSink`]; the engine makes the particles when it next takes its requests: in [`ParticleEngine::tick`],
//! after each particle's tick, and whenever the client calls [`ParticleEngine::take_requests`] (after the level's
//! ticks). Java made them at once, while the camera stood where it stood at the call; here the 16-block reach is
//! measured from where the camera is when the requests are taken.
//!
//! **Drawing** ([`ParticleFrame`]): the particles that face the camera are sorted farthest first and drawn without
//! leaving their depth, then their depth is left where they are; the soft ones over the water are drawn after it.

use super::block_surface::BlockSurface;
use super::breaking_item::BreakingItemParticle;
use super::bubble::BubbleParticle;
use super::explode::ExplodeParticle;
use super::falling_leaf::FallingLeafParticle;
use super::flame::FlameParticle;
use super::footstep::FootstepParticle;
use super::heart::HeartParticle;
use super::lava::LavaParticle;
use super::note::NoteParticle;
use super::portal::PortalParticle;
use super::red_dust::RedDustParticle;
use super::smoke::SmokeParticle;
use super::snow_shovel::SnowShovelParticle;
use super::splash::SplashParticle;
use super::terrain::{self, TerrainParticle};
use super::{LocalWind, Particle, ParticleView, max_d, min_d};
use pc_core::{EntityId, JavaRandom, Vec3, mth, randoms};
use pc_render::gpu::{BlendFunc, RenderSystem};
use pc_render::particle::particle_sprites::ParticleSprites;
use pc_render::particle::{EntityPainter, ParticleLayers};
use pc_render::terrain::block_icons::BlockIcons;
use pc_render::terrain::block_renderer::MeshSettings;
use pc_render::tesselator::Tesselator;
use pc_render::texture::TextureAtlas;
use pc_render::texture::stitcher::StitcherError;
use pc_render::textures::{AtlasKind, Textures};
use pc_render::weather::wind::Wind;
use pc_world::block::blocks;
use pc_world::ids::item;
use pc_world::level::{Level, LevelListener};
use pc_world::material;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// The most particles a layer holds.
pub const MAX_PER_LAYER: usize = 4000;
/// Particles' entity ids start here, far above the server's, so that a particle never stands for an entity of the
/// level: Java's particles drew their ids from the one counter every entity drew from.
pub const FIRST_ID: i32 = 1 << 30;
/// How far from the camera a particle asked for by name is made at all.
const PARTICLE_DISTANCE: f64 = 16.0;
/// In an entry of the drawing order: the particle is soft.
const SOFT: i32 = 1 << 30;
/// The salt of the engine's own random in exact runs (Java's `new Random()`, which nothing seeded): "PARTICLE".
const RANDOM_SALT: i64 = 0x5041_5254_4943_4C45;

/// A particle asked for by name (`LevelRenderer.addParticle`'s names).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleName {
    Bubble,
    Smoke,
    Note,
    Portal,
    Explode,
    Flame,
    Lava,
    Footstep,
    Splash,
    LargeSmoke,
    RedDust,
    SnowballPoof,
    SnowShovel,
    Slime,
    Heart,
    Leaf,
}

impl ParticleName {
    /// The particle a name asks for; none for a name the game does not know.
    pub fn of(name: &str) -> Option<Self> {
        Some(match name {
            "bubble" => Self::Bubble,
            "smoke" => Self::Smoke,
            "note" => Self::Note,
            "portal" => Self::Portal,
            "explode" => Self::Explode,
            "flame" => Self::Flame,
            "lava" => Self::Lava,
            "footstep" => Self::Footstep,
            "splash" => Self::Splash,
            "largesmoke" => Self::LargeSmoke,
            "reddust" => Self::RedDust,
            "snowballpoof" => Self::SnowballPoof,
            "snowshovel" => Self::SnowShovel,
            "slime" => Self::Slime,
            "heart" => Self::Heart,
            "leaf" => Self::Leaf,
            _ => return None,
        })
    }
}

/// What the level's listener heard that makes particles.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Request {
    Add {
        name: ParticleName,
        x: f64,
        y: f64,
        z: f64,
        xa: f64,
        ya: f64,
        za: f64,
    },
    /// `levelEvent` 2000 (a dispenser's smoke) or 2001 (a block broken).
    LevelEvent {
        type_: i32,
        x: i32,
        y: i32,
        z: i32,
        data: i32,
    },
}

#[derive(Default)]
struct SinkShared {
    pending: AtomicBool,
    requests: Mutex<Vec<Request>>,
}

/// Where the client's level listener sends the particles the level asks for, for the engine to make: see the module
/// documentation. Cloning it gives another handle to the same engine. It is a [`LevelListener`] itself, for levels
/// whose only listener is the particles (tests, examples).
#[derive(Clone, Default)]
pub struct ParticleSink {
    shared: Arc<SinkShared>,
}

impl ParticleSink {
    fn push(&self, request: Request) {
        self.shared.requests.lock().unwrap_or_else(|e| e.into_inner()).push(request);
        self.shared.pending.store(true, Ordering::Release);
    }

    /// `LevelListener.addParticle`: a particle by name.
    #[allow(clippy::too_many_arguments)]
    pub fn add_particle(&self, name: &str, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64) {
        if let Some(name) = ParticleName::of(name) {
            self.push(Request::Add { name, x, y, z, xa, ya, za });
        }
    }

    /// The particles of `LevelListener.levelEvent`: a dispenser's smoke (2000) and a block broken into chips (2001,
    /// its id and data in `data`). The sounds of these and the other events are the client's.
    pub fn level_event(&self, type_: i32, x: i32, y: i32, z: i32, data: i32) {
        if type_ == 2000 || type_ == 2001 {
            self.push(Request::LevelEvent { type_, x, y, z, data });
        }
    }
}

impl LevelListener for ParticleSink {
    fn add_particle(&mut self, name: &str, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64) {
        ParticleSink::add_particle(self, name, x, y, z, xa, ya, za);
    }

    fn level_event(&mut self, _source: Option<EntityId>, type_: i32, x: i32, y: i32, z: i32, data: i32) {
        ParticleSink::level_event(self, type_, x, y, z, data);
    }
}

/// What a tick of the particles needs besides the level.
#[derive(Clone, Copy, Default)]
pub struct ParticleContext<'a> {
    /// The wind the particles drift in: the atmosphere's (`atmosphere.air`); none for still air with no wind at all,
    /// as Java's engine made without one.
    pub wind: Option<&'a Wind>,
    /// Where the camera entity is now, for particles asked for by name: none, and they are not made (Java's
    /// `addParticle` with no camera entity).
    pub camera: Option<[f64; 3]>,
    /// The block atlas, for the chips of blocks broken; none, and blocks break into no chips.
    pub block_atlas: Option<&'a TextureAtlas>,
    /// How blocks are drawn (fancy leaves, the grass's fringe), for what they break into.
    pub mesh: MeshSettings,
}

/// The camera the particles are drawn for: the camera entity's place now and a tick ago, its turn, and whether its
/// eyes are under water.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParticleCamera {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub x_old: f64,
    pub y_old: f64,
    pub z_old: f64,
    pub y_rot: f32,
    pub x_rot: f32,
    /// `isUnderLiquid(Material.water)`.
    pub under_water: bool,
}

impl ParticleCamera {
    /// A camera standing still at x, y, z, turned so.
    pub fn still(x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32) -> Self {
        Self { x, y, z, x_old: x, y_old: y, z_old: z, y_rot, x_rot, under_water: false }
    }
}

/// See the module documentation.
pub struct ParticleEngine {
    particles: [VecDeque<Box<dyn Particle>>; 4],
    /// Java's `new Random()`: from the clock, or in exact runs seeded.
    random: JavaRandom,
    /// The wind the particles drift in, as the ground and the blocks round each leave it.
    air: LocalWind,
    /// The particles that face the camera, in the order to draw them.
    order: Vec<i64>,
    /// The way the camera looks, for the particles that face it, and where it is.
    xa: f32,
    ya: f32,
    za: f32,
    xa2: f32,
    za2: f32,
    x_off: f64,
    y_off: f64,
    z_off: f64,
    /// The ticks the particles have moved on, to tell how long ago the last block was looked at.
    ticks: i64,
    /// The last block looked at to break into chips, where it is, its id and data, and when.
    last_surface: Option<BlockSurface>,
    last_x: i32,
    last_y: i32,
    last_z: i32,
    last_id: i32,
    last_data: i32,
    last_at: i64,
    next_id: i32,
    sink: ParticleSink,
    spare: Vec<Request>,
    tesselator: Tesselator,
    surface_tesselator: Tesselator,
    /// The block atlas's stitchings, counted by its reload listener; and the icons of the last one used.
    block_generation: Arc<AtomicU64>,
    block_icons: Option<(u64, Arc<BlockIcons>)>,
    /// The particle atlas's stitchings, and its sprites as last looked up.
    particle_generation: Arc<AtomicU64>,
    sprites: Option<(u64, ParticleSprites)>,
}

impl Default for ParticleEngine {
    fn default() -> Self {
        Self::new(None)
    }
}

/// A particle the cap pushed out of the layer being ticked, while the loop stands on it.
enum Current {
    At(usize),
    Out(Box<dyn Particle>),
}

impl ParticleEngine {
    /// An engine with no particles. With the textures, it watches the block and particle atlases for being stitched
    /// again (for the chips and the sprites); without, call the `watch_` methods for the atlases it is given.
    pub fn new(textures: Option<&mut Textures>) -> Self {
        let mut engine = Self {
            particles: Default::default(),
            random: randoms::create(RANDOM_SALT),
            air: LocalWind::new(),
            order: Vec::with_capacity(256),
            xa: 0.0,
            ya: 0.0,
            za: 0.0,
            xa2: 0.0,
            za2: 0.0,
            x_off: 0.0,
            y_off: 0.0,
            z_off: 0.0,
            ticks: 0,
            last_surface: None,
            last_x: 0,
            last_y: 0,
            last_z: 0,
            last_id: 0,
            last_data: 0,
            last_at: 0,
            next_id: FIRST_ID,
            sink: ParticleSink::default(),
            spare: Vec::new(),
            tesselator: Tesselator::with_capacity(4096),
            surface_tesselator: Tesselator::with_capacity(256),
            block_generation: Arc::new(AtomicU64::new(0)),
            block_icons: None,
            particle_generation: Arc::new(AtomicU64::new(0)),
            sprites: None,
        };
        if let Some(textures) = textures {
            engine.watch_block_atlas(textures.atlas_mut(AtlasKind::Blocks));
            engine.watch_particle_atlas(textures.atlas_mut(AtlasKind::Particles));
        }
        engine
    }

    /// Counts the block atlas's stitchings: the chips' look of a block is worked out again after one.
    pub fn watch_block_atlas(&mut self, atlas: &mut TextureAtlas) {
        let generation = self.block_generation.clone();
        atlas.add_reload_listener(move || {
            generation.fetch_add(1, Ordering::AcqRel);
        });
    }

    /// Counts the particle atlas's stitchings: its sprites are looked up again after one.
    pub fn watch_particle_atlas(&mut self, atlas: &mut TextureAtlas) {
        let generation = self.particle_generation.clone();
        atlas.add_reload_listener(move || {
            generation.fetch_add(1, Ordering::AcqRel);
        });
    }

    /// Where the level's listener sends particles asked for (see the module documentation).
    pub fn sink(&self) -> ParticleSink {
        self.sink.clone()
    }

    /// The next particle's entity id.
    pub fn next_id(&mut self) -> EntityId {
        let id = EntityId(self.next_id);
        self.next_id = if self.next_id == i32::MAX { FIRST_ID } else { self.next_id + 1 };
        id
    }

    /// Sets the next particle's entity id: for tests that make particles alongside the Java's.
    pub fn set_next_id(&mut self, id: i32) {
        self.next_id = id;
    }

    /// Sets the engine's own random (Java's `new Random()`): for tests.
    pub fn set_random(&mut self, random: JavaRandom) {
        self.random = random;
    }

    /// `add`: adds a particle to its layer, pushing out the oldest at the cap. Returns the layer and the one pushed
    /// out, if one was.
    pub fn add(&mut self, p: Box<dyn Particle>) -> (usize, Option<Box<dyn Particle>>) {
        let t = (p.get_particle_texture() & 3) as usize;
        let out = if self.particles[t].len() >= MAX_PER_LAYER { self.particles[t].pop_front() } else { None };
        self.particles[t].push_back(p);
        (t, out)
    }

    /// `tick`: moves the particles on a tick, each on the wind first; drops those that have gone.
    pub fn tick(&mut self, level: &mut Level, ctx: &ParticleContext<'_>) {
        self.take_requests(level, ctx);
        self.ticks += 1;
        if let Some(wind) = ctx.wind {
            self.air.tick(wind);
        }
        for tt in 0..4 {
            let mut i = 0;
            while i < self.particles[tt].len() {
                {
                    let air = if ctx.wind.is_some() { Some(&mut self.air) } else { None };
                    let p = &mut self.particles[tt][i];
                    p.drift(level, air);
                    Particle::tick(p.as_mut(), level);
                }
                // What the particle asked for in its tick (a lava drop's smoke) is added now, as Java added it then:
                // at the cap, the front goes, and the loop's particles move down under it.
                let mut current = Current::At(i);
                if self.sink.shared.pending.load(Ordering::Acquire) {
                    self.take_requests_ticking(level, ctx, tt, &mut current);
                }
                let ended = match &mut current {
                    Current::At(at) => self.particles[tt][*at].particle_mut().ended(),
                    Current::Out(p) => p.particle_mut().ended(),
                };
                if ended {
                    // Java drops the index it stands on: the particle itself, or past the cap the one after it.
                    self.particles[tt].remove(i);
                } else {
                    i += 1;
                }
            }
        }
    }

    /// Makes the particles asked for since it last did (see the module documentation).
    pub fn take_requests(&mut self, level: &mut Level, ctx: &ParticleContext<'_>) {
        let mut current = Current::At(usize::MAX);
        self.take_requests_ticking(level, ctx, usize::MAX, &mut current);
    }

    fn take_requests_ticking(
        &mut self,
        level: &mut Level,
        ctx: &ParticleContext<'_>,
        layer: usize,
        current: &mut Current,
    ) {
        while self.sink.shared.pending.swap(false, Ordering::AcqRel) {
            let mut requests = std::mem::take(&mut self.spare);
            std::mem::swap(&mut requests, &mut *self.sink.shared.requests.lock().unwrap_or_else(|e| e.into_inner()));
            for request in requests.drain(..) {
                let added = match request {
                    Request::Add { name, x, y, z, xa, ya, za } => {
                        self.add_particle(level, ctx.camera, name, x, y, z, xa, ya, za).into_iter().collect()
                    }
                    Request::LevelEvent { type_, x, y, z, data } => self.level_event(level, ctx, type_, x, y, z, data),
                };
                for (t, out) in added {
                    if t != layer {
                        continue;
                    }
                    if let Some(out) = out {
                        match current {
                            Current::At(0) => *current = Current::Out(out),
                            Current::At(at) => *at -= 1,
                            Current::Out(_) => {}
                        }
                    }
                }
            }
            self.spare = requests;
        }
    }

    /// `LevelRenderer.addParticle`: a particle by name, made only within 16 blocks of the camera. Returns where it
    /// went, as [`ParticleEngine::add`] does.
    #[allow(clippy::too_many_arguments)]
    pub fn add_particle(
        &mut self,
        level: &Level,
        camera: Option<[f64; 3]>,
        name: ParticleName,
        x: f64,
        y: f64,
        z: f64,
        xa: f64,
        ya: f64,
        za: f64,
    ) -> Option<(usize, Option<Box<dyn Particle>>)> {
        let [cx, cy, cz] = camera?;
        let (xd, yd, zd) = (cx - x, cy - y, cz - z);
        if xd * xd + yd * yd + zd * zd > PARTICLE_DISTANCE * PARTICLE_DISTANCE {
            return None;
        }
        let id = self.next_id();
        let p: Box<dyn Particle> = match name {
            ParticleName::Bubble => Box::new(BubbleParticle::new(id, x, y, z, xa, ya, za)),
            ParticleName::Smoke => Box::new(SmokeParticle::new(id, x, y, z, xa, ya, za, 1.0)),
            ParticleName::Note => Box::new(NoteParticle::new(id, x, y, z, xa, 2.0)),
            ParticleName::Portal => Box::new(PortalParticle::new(id, x, y, z, xa, ya, za)),
            ParticleName::Explode => Box::new(ExplodeParticle::new(id, x, y, z, xa, ya, za)),
            ParticleName::Flame => Box::new(FlameParticle::new(id, x, y, z, xa, ya, za)),
            ParticleName::Lava => Box::new(LavaParticle::new(id, x, y, z)),
            ParticleName::Footstep => Box::new(FootstepParticle::new(id, x, y, z)),
            ParticleName::Splash => Box::new(SplashParticle::new(id, x, y, z, xa, ya, za)),
            ParticleName::LargeSmoke => Box::new(SmokeParticle::new(id, x, y, z, xa, ya, za, 2.5)),
            ParticleName::RedDust => Box::new(RedDustParticle::new(id, x, y, z, xa as f32, ya as f32, za as f32)),
            ParticleName::SnowballPoof => Box::new(BreakingItemParticle::new(id, x, y, z, item::SNOW_BALL)),
            ParticleName::SnowShovel => Box::new(SnowShovelParticle::new(id, x, y, z, xa, ya, za, 1.0)),
            ParticleName::Slime => Box::new(BreakingItemParticle::new(id, x, y, z, item::SLIME_BALL)),
            ParticleName::Heart => Box::new(HeartParticle::new(id, x, y, z, 2.0)),
            ParticleName::Leaf => Box::new(FallingLeafParticle::new(id, level, x, y, z)),
        };
        Some(self.add(p))
    }

    /// The particles of `levelEvent`: 2000, a dispenser's smoke, ten puffs out of its face from the level's random;
    /// 2001, a block broken into chips. Returns where each went.
    #[allow(clippy::too_many_arguments)]
    pub fn level_event(
        &mut self,
        level: &mut Level,
        ctx: &ParticleContext<'_>,
        type_: i32,
        x: i32,
        y: i32,
        z: i32,
        data: i32,
    ) -> Vec<(usize, Option<Box<dyn Particle>>)> {
        let mut added = Vec::new();
        match type_ {
            2000 => {
                let xd = data % 3 - 1;
                let zd = data / 3 % 3 - 1;
                let xp = x as f64 + xd as f64 * 0.6 + 0.5;
                let yp = y as f64 + 0.5;
                let zp = z as f64 + zd as f64 * 0.6 + 0.5;
                for _ in 0..10 {
                    let r = &mut level.random;
                    let pow = r.next_double() * 0.2 + 0.01;
                    let x2 = xp + xd as f64 * 0.01 + (r.next_double() - 0.5) * zd as f64 * 0.5;
                    let y2 = yp + (r.next_double() - 0.5) * 0.5;
                    let z2 = zp + zd as f64 * 0.01 + (r.next_double() - 0.5) * xd as f64 * 0.5;
                    let xa = xd as f64 * pow + r.next_gaussian() * 0.01;
                    let ya = -0.03 + r.next_gaussian() * 0.01;
                    let za = zd as f64 * pow + r.next_gaussian() * 0.01;
                    added.extend(self.add_particle(level, ctx.camera, ParticleName::Smoke, x2, y2, z2, xa, ya, za));
                }
            }
            2001 => {
                if let Some(atlas) = ctx.block_atlas {
                    self.destroy(level, atlas, ctx.mesh, x, y, z, data & 0xFF, data >> 8 & 0xFF, &mut added);
                }
            }
            _ => {}
        }
        added
    }

    /// `destroy`: breaks a block into chips, as it is broken: the block of the id and data given at x, y, z, which
    /// may be there still or gone already. It breaks into chips of what can be seen of it, as many as it shows surface
    /// for and from where they are on it, each showing the texture there. The break throws them out from the middle of
    /// what it was made of, and every way at random besides, and up, every one alike.
    #[allow(clippy::too_many_arguments)]
    pub fn destroy(
        &mut self,
        level: &Level,
        atlas: &TextureAtlas,
        mesh: MeshSettings,
        x: i32,
        y: i32,
        z: i32,
        tid: i32,
        data: i32,
        added: &mut Vec<(usize, Option<Box<dyn Particle>>)>,
    ) {
        let Some(tile) = (if tid > 0 { blocks().get(tid) } else { None }) else { return };
        self.look_at(level, atlas, mesh, x, y, z, tid, data);
        let Some(surface) = self.last_surface.take() else { return };
        let n = surface.chips(&mut self.random);
        for i in 0..n {
            let Some(piece) = surface.piece(atlas, i, n, terrain::HALF_WIDTH, &mut self.random) else { break };
            let r = &mut self.random;
            let dx = (piece.x - surface.mid_x() + (r.next_float() * 2.0 - 1.0) * 0.4) as f64;
            let dy = (piece.y - surface.mid_y() + (r.next_float() * 2.0 - 1.0) * 0.4) as f64;
            let dz = (piece.z - surface.mid_z() + (r.next_float() * 2.0 - 1.0) * 0.4) as f64;
            let throw = terrain::THROW * (r.next_float() + r.next_float() + 1.0);
            let speed = throw as f64 / max_d((dx * dx + dy * dy + dz * dz).sqrt(), 1.0E-6);
            let id = self.next_id();
            let chip = TerrainParticle::new(
                id,
                (x as f32 + piece.x) as f64,
                (y as f32 + piece.y) as f64,
                (z as f32 + piece.z) as f64,
                dx * speed,
                dy * speed + terrain::TOSS as f64,
                dz * speed,
                tile,
                &piece,
            );
            added.push(self.add(Box::new(chip)));
        }
        self.last_surface = Some(surface);
    }

    /// `crack`: knocks a chip off the block at x, y, z with a blow on the face given (0 to 5): from about where the
    /// blow lands (`hit`, on the face of the block's shape; anywhere on it if none), within about a chip of it, just
    /// out in front of the face. It shows the texture of the nearest place there that can be seen. The blow knocks it
    /// out of the face toward whoever struck it, and every way at random besides, at a fifth of a break's throw.
    #[allow(clippy::too_many_arguments)]
    pub fn crack(
        &mut self,
        level: &Level,
        atlas: &TextureAtlas,
        mesh: MeshSettings,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
        hit: Option<Vec3>,
    ) {
        let tid = level.get_tile(x, y, z);
        let Some(tile) = (if tid > 0 { blocks().get(tid) } else { None }) else { return };
        if !(0..=5).contains(&face) {
            return;
        }
        let data = level.get_data(x, y, z);
        self.look_at(level, atlas, mesh, x, y, z, tid, data);
        let Some(surface) = self.last_surface.take() else { return };
        let shape = tile.get_shape(level, x, y, z);
        let r = 0.1f32;
        let rd = r as f64;
        let two_r = (r * 2.0) as f64;
        // Within a chip of where the blow lands, on the face, and its width of it clear of the face's edges.
        let reach = 0.125;
        let rnd = &mut self.random;
        let mut xp = match hit {
            None => x as f64 + shape.x0 + rd + rnd.next_double() * (shape.x1 - shape.x0 - two_r),
            Some(h) => h.x + (rnd.next_double() * 2.0 - 1.0) * reach,
        };
        let mut yp = match hit {
            None => y as f64 + shape.y0 + rd + rnd.next_double() * (shape.y1 - shape.y0 - two_r),
            Some(h) => h.y + (rnd.next_double() * 2.0 - 1.0) * reach,
        };
        let mut zp = match hit {
            None => z as f64 + shape.z0 + rd + rnd.next_double() * (shape.z1 - shape.z0 - two_r),
            Some(h) => h.z + (rnd.next_double() * 2.0 - 1.0) * reach,
        };
        xp = within(xp, x as f64 + shape.x0 + rd, x as f64 + shape.x1 - rd);
        yp = within(yp, y as f64 + shape.y0 + rd, y as f64 + shape.y1 - rd);
        zp = within(zp, z as f64 + shape.z0 + rd, z as f64 + shape.z1 - rd);
        match face {
            0 => yp = y as f64 + shape.y0,
            1 => yp = y as f64 + shape.y1,
            2 => zp = z as f64 + shape.z0,
            3 => zp = z as f64 + shape.z1,
            4 => xp = x as f64 + shape.x0,
            _ => xp = x as f64 + shape.x1,
        }
        let piece = surface.struck(
            atlas,
            face,
            (xp - x as f64) as f32,
            (yp - y as f64) as f32,
            (zp - z as f64) as f32,
            &mut self.random,
        );
        self.last_surface = Some(surface);
        let Some(piece) = piece else { return };
        let nx = if face == 4 {
            -1.0
        } else if face == 5 {
            1.0
        } else {
            0.0
        };
        let ny = if face == 0 {
            -1.0
        } else if face == 1 {
            1.0
        } else {
            0.0
        };
        let nz = if face == 2 {
            -1.0
        } else if face == 3 {
            1.0
        } else {
            0.0
        };
        let rnd = &mut self.random;
        let dx = nx + ((rnd.next_float() * 2.0 - 1.0) * 0.5) as f64;
        let dy = ny + ((rnd.next_float() * 2.0 - 1.0) * 0.5) as f64;
        let dz = nz + ((rnd.next_float() * 2.0 - 1.0) * 0.5) as f64;
        let throw = terrain::THROW * terrain::KNOCK * (rnd.next_float() + rnd.next_float() + 1.0);
        let speed = throw as f64 / (dx * dx + dy * dy + dz * dz).sqrt();
        let id = self.next_id();
        let mut chip = TerrainParticle::new(
            id,
            xp + nx * rd,
            yp + ny * rd,
            zp + nz * rd,
            dx * speed,
            dy * speed + terrain::TOSS as f64,
            dz * speed,
            tile,
            &piece,
        );
        chip.scale(0.6);
        self.add(Box::new(chip));
    }

    /// `surface`: what a block of the id and data given at x, y, z looks like, to break into chips: looked at afresh,
    /// or as it was looked at for the blows on it just before, if it is the same block and the atlas the same. It is
    /// left in `last_surface`.
    #[allow(clippy::too_many_arguments)]
    fn look_at(
        &mut self,
        level: &Level,
        atlas: &TextureAtlas,
        mesh: MeshSettings,
        x: i32,
        y: i32,
        z: i32,
        tid: i32,
        data: i32,
    ) {
        let generation = self.block_generation.load(Ordering::Acquire);
        let stale = match &self.last_surface {
            None => true,
            Some(s) => {
                self.last_x != x
                    || self.last_y != y
                    || self.last_z != z
                    || self.last_id != tid
                    || self.last_data != data
                    || self.ticks - self.last_at > 20
                    || !s.is_current(generation)
            }
        };
        if !stale {
            return;
        }
        let icons = match &self.block_icons {
            Some((g, icons)) if *g == generation => icons.clone(),
            _ => {
                let icons = Arc::new(BlockIcons::from_atlas(atlas));
                self.block_icons = Some((generation, icons.clone()));
                icons
            }
        };
        let tile = blocks().block(tid);
        let t = &mut self.surface_tesselator;
        self.last_surface = Some(BlockSurface::of(level, atlas, generation, &icons, mesh, t, x, y, z, tile, data));
        self.last_x = x;
        self.last_y = y;
        self.last_z = z;
        self.last_id = tid;
        self.last_data = data;
        self.last_at = self.ticks;
    }

    /// For the test harness (`chipsFor`): how many chips the block at x, y, z breaks into, on average; 0 for none.
    pub fn chips_for(
        &mut self,
        level: &Level,
        atlas: &TextureAtlas,
        mesh: MeshSettings,
        x: i32,
        y: i32,
        z: i32,
    ) -> f32 {
        let tid = level.get_tile(x, y, z);
        if tid <= 0 || blocks().get(tid).is_none() {
            return 0.0;
        }
        let generation = self.block_generation.load(Ordering::Acquire);
        let icons = BlockIcons::from_atlas(atlas);
        let data = level.get_data(x, y, z);
        let t = &mut self.surface_tesselator;
        BlockSurface::of(level, atlas, generation, &icons, mesh, t, x, y, z, blocks().block(tid), data).chips_for()
    }

    /// The chips there are, layer by layer.
    fn chips(&self) -> impl Iterator<Item = &TerrainParticle> {
        self.particles().filter_map(|p| p.as_terrain())
    }

    /// For the test harness (`chipsWithHoles`): how many chips show a texel too see-through to be drawn.
    pub fn chips_with_holes(&self, atlas: &TextureAtlas) -> usize {
        self.chips().filter(|c| c.shows_hole(atlas)).count()
    }

    /// For the test harness (`chipsWhole`): how many chips are whole, or (`whole` false) narrower than a whole one.
    pub fn chips_whole(&self, whole: bool) -> usize {
        self.chips().filter(|c| (c.square_side() == super::block_surface::SQUARE) == whole).count()
    }

    /// For the test harness (`newChipSpeed`): how fast the chips that have not moved yet fly on average, in blocks a
    /// tick; -1 if there are none.
    pub fn new_chip_speed(&self) -> f64 {
        let (mut speeds, mut n) = (0.0, 0);
        for c in self.chips().filter(|c| c.particle().age == 0) {
            let b = c.particle();
            speeds += (b.xd * b.xd + b.yd * b.yd + b.zd * b.zd).sqrt();
            n += 1;
        }
        if n == 0 { -1.0 } else { speeds / n as f64 }
    }

    /// For the test harness (`chipTumbling`): how many chips are lit from all round from the start, still partly as
    /// their face, and as tumbling lumps.
    pub fn chip_tumbling(&self) -> [usize; 3] {
        let mut counts = [0; 3];
        for c in self.chips() {
            counts[c.tumbling() as usize] += 1;
        }
        counts
    }

    /// For the test harness (`chipFlight`): how far across from where they were made the chips have gone on average,
    /// or (`rise`) how high above it they have been, in blocks; -1 if there are none.
    pub fn chip_flight(&self, rise: bool) -> f64 {
        let (mut sum, mut n) = (0.0, 0);
        for c in self.chips() {
            sum += if rise { c.rise() } else { c.spread() };
            n += 1;
        }
        if n == 0 { -1.0 } else { sum / n as f64 }
    }

    /// For the test harness: what the block at x, y, z looks like to break into chips.
    pub fn describe_surface(
        &mut self,
        level: &Level,
        atlas: &TextureAtlas,
        mesh: MeshSettings,
        x: i32,
        y: i32,
        z: i32,
    ) -> Vec<String> {
        let tid = level.get_tile(x, y, z);
        if blocks().get(tid).is_none() || tid == 0 {
            return vec![format!("no block at {x} {y} {z}")];
        }
        let generation = self.block_generation.load(Ordering::Acquire);
        let icons = BlockIcons::from_atlas(atlas);
        let tile = blocks().block(tid);
        let data = level.get_data(x, y, z);
        let t = &mut self.surface_tesselator;
        BlockSurface::of(level, atlas, generation, &icons, mesh, t, x, y, z, tile, data).describe()
    }

    /// `setLevel`: another world, with no particles in it.
    pub fn set_level(&mut self) {
        self.last_surface = None;
        self.air.clear();
        for layer in &mut self.particles {
            layer.clear();
        }
    }

    /// `air()`: the wind the particles drift in, at each place.
    pub fn air(&mut self) -> &mut LocalWind {
        &mut self.air
    }

    /// `countParticles`: how many particles there are, but for those drawn with the entities.
    pub fn count_particles(&self) -> usize {
        self.particles[0].len() + self.particles[1].len() + self.particles[2].len()
    }

    /// Every particle, layer by layer, in order.
    pub fn particles(&self) -> impl Iterator<Item = &dyn Particle> {
        self.particles.iter().flat_map(|l| l.iter().map(|p| p.as_ref()))
    }

    /// The particles of one layer, in order.
    pub fn layer(&self, layer: usize) -> &VecDeque<Box<dyn Particle>> {
        &self.particles[layer]
    }

    /// Draws a frame's particles for this camera at partial tick `a`: what the level renderer calls at its marks.
    pub fn frame(&mut self, camera: ParticleCamera, a: f32) -> ParticleFrame<'_> {
        ParticleFrame { engine: self, camera, a }
    }

    // ---- Drawing ------------------------------------------------------------------------------------------------------

    /// `face`: takes the way the camera looks, for the particles that face it, and where it is.
    fn face(&mut self, c: &ParticleCamera, a: f32) {
        use std::f32::consts::PI;
        self.xa = mth::cos(c.y_rot * PI / 180.0);
        self.za = mth::sin(c.y_rot * PI / 180.0);
        self.xa2 = -self.za * mth::sin(c.x_rot * PI / 180.0);
        self.za2 = self.xa * mth::sin(c.x_rot * PI / 180.0);
        self.ya = mth::cos(c.x_rot * PI / 180.0);
        let a = a as f64;
        self.x_off = c.x_old + (c.x - c.x_old) * a;
        self.y_off = c.y_old + (c.y - c.y_old) * a;
        self.z_off = c.z_old + (c.z - c.z_old) * a;
    }

    /// `sort`: the particles that face the camera in the order to draw them, farthest first along the way the camera
    /// looks; those as far off in the order they were added. Over the water the soft ones above it; before it the
    /// rest, and every one of them while the camera is under water. Returns how many.
    fn sort(&mut self, c: &ParticleCamera, a: f32, over_water: bool, under: bool) -> usize {
        use std::f32::consts::PI;
        let yaw = c.y_rot * PI / 180.0;
        let pitch = c.x_rot * PI / 180.0;
        let fx = -mth::sin(yaw) * mth::cos(pitch);
        let fy = -mth::sin(pitch);
        let fz = mth::cos(yaw) * mth::cos(pitch);
        self.order.clear();
        let a = a as f64;
        for tt in 0..3 {
            for (i, p) in self.particles[tt].iter().enumerate() {
                let b = p.particle();
                let over = b.soft && !b.submerged && !under;
                if over != over_water {
                    continue;
                }
                let depth = ((b.xo + (b.x - b.xo) * a - self.x_off) * fx as f64
                    + (b.yo + (b.y - b.yo) * a - self.y_off) * fy as f64
                    + (b.zo + (b.z - b.zo) * a - self.z_off) * fz as f64) as f32;
                // Nearer first as numbers go, so the negated depth; its bits turned so that they sort as the float does.
                let mut bits = float_to_int_bits(-depth);
                bits ^= bits >> 31 & 0x7FFF_FFFF;
                let entry = (tt as i32) << 24 | i as i32 | if b.soft { SOFT } else { 0 };
                self.order.push((bits as i64) << 32 | entry as i64 & 0xFFFF_FFFF);
            }
        }
        self.order.sort_unstable();
        self.order.len()
    }

    /// `draw`: the particles in the order sorted, each with its own atlas bound, one draw for each run of them; but
    /// for the soft ones if `solid_only`. In colour, a soft one is drawn down to its faintest; a solid one from a
    /// tenth.
    fn draw(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
        a: f32,
        solid_only: bool,
        colour: bool,
    ) -> Result<(), StitcherError> {
        self.refresh_sprites(textures);
        // Each layer's atlas, built if it has not been, as binding it built it; the view then reads the item atlas.
        let mut materials = [None, None, None];
        for (tt, kind) in [AtlasKind::Particles, AtlasKind::Blocks, AtlasKind::Items].into_iter().enumerate() {
            if !self.particles[tt].is_empty() {
                materials[tt] = Some(textures.atlas_material(kind)?.clone());
            }
        }
        let textures: &Textures = textures;
        let Some((_, sprites)) = &self.sprites else { return Ok(()) };
        let view = ParticleView {
            level,
            sprites,
            item_atlas: Some(textures.get_item_atlas()),
            xa: self.xa,
            ya: self.ya,
            za: self.za,
            xa2: self.xa2,
            za2: self.za2,
            x_off: self.x_off,
            y_off: self.y_off,
            z_off: self.z_off,
        };
        let t = &mut self.tesselator;
        let mut bound: i32 = -1;
        let mut cut: i32 = -1;
        for &entry in &self.order {
            let low = entry as i32;
            let soft = low & SOFT != 0;
            if solid_only && soft {
                continue;
            }
            let tt = (low as u32 >> 24 & 3) as i32;
            let soft_cut = if soft { 1 } else { 0 };
            if tt != bound || colour && soft_cut != cut {
                if bound >= 0 {
                    t.end(rs);
                }
                if colour && soft_cut != cut {
                    rs.alpha_threshold(if soft { 0.004 } else { 0.1 });
                    cut = soft_cut;
                }
                if let Some(material) = &materials[tt as usize] {
                    rs.bind_texture(material);
                }
                bound = tt;
                t.begin();
            }
            let p = &mut self.particles[tt as usize][(low & 0xFF_FFFF) as usize];
            p.render(t, &view, a);
        }
        if bound >= 0 {
            t.end(rs);
        }
        if colour {
            rs.alpha_threshold(0.1);
        }
        Ok(())
    }

    /// Looks the particle atlas's sprites up again if it has been stitched since.
    fn refresh_sprites(&mut self, textures: &Textures) {
        let generation = self.particle_generation.load(Ordering::Acquire);
        if !matches!(&self.sprites, Some((g, _)) if *g == generation) {
            self.sprites = Some((generation, ParticleSprites::from_atlas(textures.get_particle_atlas())));
        }
    }

    /// `render`: the particles that face the camera, before the water: the solid ones, farthest first, drawn without
    /// leaving their depth and tested only against the world's, then their depth left where they are, colour aside.
    /// The soft ones under the water, or all of them while the camera is in water, are drawn with them.
    pub fn render(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
        camera: &ParticleCamera,
        a: f32,
    ) -> Result<(), StitcherError> {
        self.face(camera, a);
        let count = self.sort(camera, a, false, camera.under_water);
        if count == 0 {
            return Ok(());
        }
        let blend = rs.is_blend();
        rs.enable_blend();
        rs.blend_func(BlendFunc::ALPHA);
        rs.depth_mask(false);
        self.draw(rs, textures, level, a, false, true)?;
        rs.depth_mask(true);
        rs.disable_blend();
        rs.color_mask(false, false, false, false);
        self.draw(rs, textures, level, a, true, false)?;
        rs.color_mask(true, true, true, true);
        if blend {
            rs.enable_blend();
        }
        Ok(())
    }

    /// `renderSoft`: the soft particles over the water, farthest first; then their depth is left where they are mostly
    /// there, for the rain and the snow drawn after them. Under water they were drawn before it.
    pub fn render_soft(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
        camera: &ParticleCamera,
        a: f32,
    ) -> Result<(), StitcherError> {
        if camera.under_water {
            return Ok(());
        }
        self.face(camera, a);
        let count = self.sort(camera, a, true, false);
        if count == 0 {
            return Ok(());
        }
        rs.enable_blend();
        rs.blend_func(BlendFunc::ALPHA);
        rs.depth_mask(false);
        self.draw(rs, textures, level, a, false, true)?;
        rs.depth_mask(true);
        rs.disable_blend();
        rs.color_mask(false, false, false, false);
        rs.alpha_threshold(0.5);
        self.draw(rs, textures, level, a, false, false)?;
        rs.alpha_threshold(0.1);
        rs.color_mask(true, true, true, true);
        rs.enable_blend();
        Ok(())
    }

    /// `renderLit`: the particles drawn with the entities, each its own way; those drawn as entities only with the
    /// entities' renderers (`painter`).
    pub fn render_lit(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
        camera: &ParticleCamera,
        a: f32,
        mut painter: Option<&mut EntityPainter<'_>>,
    ) {
        if self.particles[3].is_empty() {
            return;
        }
        self.face(camera, a);
        self.refresh_sprites(textures);
        let Some((_, sprites)) = self.sprites.take() else { return };
        let view = ParticleView {
            level,
            sprites: &sprites,
            item_atlas: None,
            xa: 0.0,
            ya: 0.0,
            za: 0.0,
            xa2: 0.0,
            za2: 0.0,
            x_off: self.x_off,
            y_off: self.y_off,
            z_off: self.z_off,
        };
        let t = &mut self.tesselator;
        for p in self.particles[3].iter_mut() {
            p.render_lit(rs, textures, t, &view, a, painter.as_deref_mut());
        }
        let generation = self.particle_generation.load(Ordering::Acquire);
        self.sprites = Some((generation, sprites));
    }

    /// For the test harness: how many particles there are, the soft ones and those going; for each kind how many,
    /// what one weighs and how fast it falls at most, how fast they move; the falling leaves flying, lying and afloat;
    /// and the wind.
    pub fn describe(&mut self) -> Vec<String> {
        use std::collections::BTreeMap;
        let mut kinds: BTreeMap<String, [f64; 15]> = BTreeMap::new();
        let (mut all, mut soft, mut going) = (0, 0, 0);
        let mut leaves = [0; 3];
        let (mut drift_x, mut drift_z, mut fall) = (0.0, 0.0, 0.0);
        for p in self.particles() {
            let b = p.particle();
            all += 1;
            let k = kinds.entry(p.kind_name()).or_insert_with(|| {
                let mut k = [0.0; 15];
                k[2] = f64::MAX;
                k
            });
            k[0] += 1.0;
            k[1] += b.mass() as f64;
            k[2] = min_d(k[2], b.mass() as f64);
            k[3] = max_d(k[3], b.mass() as f64);
            k[4] += b.fall_speed() as f64;
            k[5] += b.xd;
            k[6] += b.yd;
            k[7] += b.zd;
            k[8] = if b.of_air() { 1.0 } else { 0.0 };
            k[9 + b.contact() as usize] += 1.0;
            k[12] += ((b.air_x * b.air_x + b.air_z * b.air_z) as f64).sqrt();
            k[13] += if b.yd > 0.005 { 1.0 } else { 0.0 };
            k[14] += if b.contact() == 1 { (b.xd * b.xd + b.zd * b.zd).sqrt() } else { 0.0 };
            soft += b.soft as i32;
            going += b.is_ending() as i32;
            if let Some(leaf) = p.as_falling_leaf() {
                let state = leaf.state();
                leaves[state as usize] += 1;
                if state == 0 {
                    drift_x += b.xd;
                    drift_z += b.zd;
                    fall += b.yd;
                }
            }
        }
        let mut lines = vec![format!("particles {all} soft {soft} going {going}")];
        for (name, k) in &kinds {
            let n = k[0];
            let body = if k[1] > 0.0 {
                format!(
                    "weighs {} ({} to {}), falls at most {:.1} m/s",
                    weight(k[1] / n),
                    weight(k[2]),
                    weight(k[3]),
                    k[4] / n
                )
            } else if k[8] > 0.0 {
                "of the air".into()
            } else {
                "not in the air".into()
            };
            lines.push(format!(
                "  {name} {}: {body}, moving {:.4} {:.4} {:.4}, {} going up; in the air {}, lying {} (sliding {:.4}), \
                 against a block {}; wind on them {:.4}",
                n as i32,
                k[5] / n,
                k[6] / n,
                k[7] / n,
                k[13] as i32,
                k[9] as i32,
                k[10] as i32,
                k[14] / k[10].max(1.0),
                k[11] as i32,
                k[12] / n
            ));
        }
        let flying = leaves[0].max(1) as f64;
        lines.push(format!(
            "leaves flying {} lying {} afloat {}, flying drift {:.4} {:.4} fall {:.4}",
            leaves[0],
            leaves[1],
            leaves[2],
            drift_x / flying,
            drift_z / flying,
            fall / flying
        ));
        let wind = self.air.weather().clone();
        lines.push(format!(
            "wind strength {:.3} toward {:.3} {:.3}, {:.4} blocks a tick in the open 2 m up",
            wind.strength(),
            wind.dir_x(),
            wind.dir_z(),
            wind.strength() * pc_render::weather::wind::SPEED
        ));
        lines.push(self.air.cost());
        lines
    }
}

/// `within`: v within min to max; the middle of them if they are the wrong way round.
fn within(v: f64, min: f64, max: f64) -> f64 {
    if min > max { (min + max) * 0.5 } else { max_d(min, min_d(v, max)) }
}

/// `Float.floatToIntBits`.
fn float_to_int_bits(v: f32) -> i32 {
    if v.is_nan() { 0x7fc0_0000 } else { v.to_bits() as i32 }
}

/// `weight`: a weight in kilograms, grams or milligrams, whichever it comes to.
fn weight(kilograms: f64) -> String {
    if kilograms >= 1.0 {
        format!("{kilograms:.1} kg")
    } else if kilograms >= 0.001 {
        format!("{:.1} g", kilograms * 1000.0)
    } else {
        format!("{:.2} mg", kilograms * 1.0e6)
    }
}

/// A frame's particles, for one camera at one partial tick: what the level renderer draws at its particle marks.
pub struct ParticleFrame<'e> {
    engine: &'e mut ParticleEngine,
    camera: ParticleCamera,
    a: f32,
}

impl ParticleLayers for ParticleFrame<'_> {
    fn render_lit(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
    ) -> Result<(), StitcherError> {
        self.engine.render_lit(rs, textures, level, &self.camera, self.a, None);
        Ok(())
    }

    fn render_lit_with(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
        painter: &mut EntityPainter<'_>,
    ) -> Result<(), StitcherError> {
        self.engine.render_lit(rs, textures, level, &self.camera, self.a, Some(painter));
        Ok(())
    }

    fn render(&mut self, rs: &mut RenderSystem, textures: &mut Textures, level: &Level) -> Result<(), StitcherError> {
        self.engine.render(rs, textures, level, &self.camera, self.a)
    }

    fn render_soft(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
    ) -> Result<(), StitcherError> {
        self.engine.render_soft(rs, textures, level, &self.camera, self.a)
    }
}

// The engine's water test for the camera, for callers that have the camera's eyes but not an entity.
/// Whether a camera's eyes at x, y, z are under water, as `isUnderLiquid(Material.water)` asks of an entity's.
pub fn eyes_under_water(level: &Level, x: f64, y_eyes: f64, z: f64) -> bool {
    let xt = mth::floor_f64(x);
    let yt = mth::floor_f64(y_eyes);
    let zt = mth::floor_f64(z);
    let t = level.get_tile(xt, yt, zt);
    if t != 0 && blocks().get(t).is_some_and(|b| *b.material() == material::WATER) {
        let hh = pc_world::block::liquid::get_height(level.get_data(xt, yt, zt)) - 0.11111111;
        let h = (yt + 1) as f32 - hh;
        y_eyes < h as f64
    } else {
        false
    }
}
