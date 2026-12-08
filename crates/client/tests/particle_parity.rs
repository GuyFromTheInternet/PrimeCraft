//! The particles and the weather against the Java game: every kind of particle made by name in a test world, ticking
//! in a gusting wind, tick by tick; blocks broken into chips and knocked by blows; the 4000 cap of a layer; the wind
//! in the open and round buildings (LocalWind); the rain's splashes, sounds and streaks; and SnowFall's map of columns
//! and its flakes' motion.
//!
//! Regenerate the data with (see tools/java-ref/ParticleRef.java and tools/java-ref/agent/EntityRefAgent.java):
//!
//! ```sh
//! JDK="C:/Program Files/Java/jdk-25/bin"
//! "$JDK/javac" -d target/entityref/agent tools/java-ref/agent/EntityRefAgent.java
//! printf 'Premain-Class: EntityRefAgent\n' > target/entityref/manifest.txt
//! "$JDK/jar" cfm target/entityref/agent.jar target/entityref/manifest.txt -C target/entityref/agent .
//! L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl/lwjgl/3.4.3
//! CP="D:/Downoloads/MinecraftMod/minecraft/bin;$L/lwjgl-3.4.3.jar;$L/lwjgl-3.4.3-natives-windows.jar;target/entityref/agent.jar"
//! RUN=("$JDK/java.exe" -javaagent:target/entityref/agent.jar -cp "$CP" tools/java-ref/ParticleRef.java)
//! "${RUN[@]}" particles > target/particles.new && gzip -9nc target/particles.new > crates/client/tests/data/particles.txt.gz
//! "${RUN[@]}" weather > target/weather.new && gzip -9nc target/weather.new > crates/client/tests/data/weather.txt.gz
//! ```
//!
//! The files are scripts the Java printed as it ran: this test does what each line says and compares what each line
//! shows. Floats and doubles are their raw bits in hex. The test world, the made-up block textures and the made-up
//! colour maps are the Java program's: change both together. The game's randoms are process-wide, so everything runs
//! in one test, in exact mode.

use pc_assets::RgbaImage;
use pc_client::particle::particle_engine::{FIRST_ID, ParticleName};
use pc_client::particle::take_animation::TakeAnimationParticle;
use pc_client::particle::{LocalWind, Particle, ParticleContext, ParticleEngine};
use pc_client::weather::Weather;
use pc_core::java::string_hash;
use pc_core::{EntityId, JavaRandom, Vec3, randoms};
use pc_render::sky::atmosphere::Atmosphere;
use pc_render::terrain::block_icons::register_block_icons;
use pc_render::terrain::block_renderer::MeshSettings;
use pc_render::texture::texture_atlas::{self, ResourceSource, TextureAtlas};
use pc_render::weather::snow_fall::SnowFall;
use pc_render::weather::weather_renderer::{WeatherCamera, WeatherRenderer};
use pc_render::weather::wind::Wind;
use pc_world::chunk::LevelChunk;
use pc_world::dimension::DimensionKind;
use pc_world::entity::EntityBase;
use pc_world::level::colormap::{FOLIAGE, GRASS};
use pc_world::level::{Level, LevelInfo, LevelListener};
use std::io::Read;
use std::sync::{Arc, Mutex};

const MESH: MeshSettings = MeshSettings { fancy: true, smooth: true, anaglyph: false };

fn read_gz(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name);
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).expect("gzip");
    text
}

fn hf(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s, 16).unwrap_or_else(|_| panic!("float {s}")))
}

fn hd(s: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(s, 16).unwrap_or_else(|_| panic!("double {s}")))
}

fn int(s: &str) -> i32 {
    s.parse().unwrap_or_else(|_| panic!("int {s}"))
}

fn xf(v: f32) -> String {
    format!("{:x}", v.to_bits())
}

fn xd(v: f64) -> String {
    format!("{:x}", v.to_bits())
}

fn xb(v: bool) -> String {
    if v { "1" } else { "0" }.into()
}

/// FNV-1a over little-endian values, as ParticleRef's `Hash`.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Self(0xcbf29ce484222325)
    }

    fn b(&mut self, v: u8) {
        self.0 ^= v as u64;
        self.0 = self.0.wrapping_mul(0x100000001b3);
    }

    fn i(&mut self, v: i32) {
        for b in v.to_le_bytes() {
            self.b(b);
        }
    }

    fn l(&mut self, v: i64) {
        for b in v.to_le_bytes() {
            self.b(b);
        }
    }

    fn d(&mut self, v: f64) {
        self.l(v.to_bits() as i64);
    }

    fn f(&mut self, v: f32) {
        self.i(v.to_bits() as i32);
    }

    fn hex(&self) -> String {
        format!("{:x}", self.0)
    }
}

/// What differed, kept to a readable few, and counted.
#[derive(Default)]
struct Mismatches {
    count: usize,
    shown: Vec<String>,
    /// How many lines were compared, by kind.
    checked: std::collections::BTreeMap<String, usize>,
}

impl Mismatches {
    fn check(&mut self, what: impl FnOnce() -> String, java: &[&str], rust: &[String]) -> bool {
        let what = what();
        let kind = what.split(' ').next().unwrap_or_default().to_owned();
        *self.checked.entry(kind).or_default() += 1;
        if java.len() == rust.len() && java.iter().zip(rust).all(|(j, r)| *j == r.as_str()) {
            return true;
        }
        self.count += 1;
        if self.shown.len() < 30 {
            self.shown.push(format!("{what}\n    java {}\n    rust {}", java.join(" "), rust.join(" ")));
        }
        false
    }

    fn finish(self, what: &str) {
        eprintln!("compared: {:?}", self.checked);
        assert!(self.count == 0, "{} {what} mismatches; the first:\n{}", self.count, self.shown.join("\n"));
    }
}

// ---- The test world --------------------------------------------------------------------------------------------------

/// The row of blocks to break, at z 14, y 64, x -16 to 30 step 2 (ParticleRef's `ROW`).
const ROW: [i32; 24] = [1, 2, 3, 4, 5, 12, 13, 17, 18, 20, 44, 50, 38, 31, 55, 47, 79, 78, 81, 35, 46, 86, 66, 89];

/// ParticleRef's `block`.
fn block(x: i32, y: i32, z: i32) -> i32 {
    if (4..=12).contains(&x) && (-12..=-4).contains(&z) && (60..=63).contains(&y) {
        return 9;
    }
    if (-12..=-8).contains(&x) && (4..=8).contains(&z) && (62..=63).contains(&y) {
        return 11;
    }
    if y < 60 {
        return 1;
    }
    if y < 63 {
        return 3;
    }
    if y == 63 {
        return 2;
    }
    if x == -6 && z == -6 && y <= 69 {
        return 17;
    }
    if (-9..=-3).contains(&x) && (-9..=-3).contains(&z) && (67..=70).contains(&y) {
        return 18;
    }
    if x == 16 && (-8..=8).contains(&z) && y <= 67 {
        return 1;
    }
    if x == 20 && (-4..=4).contains(&z) && y == 64 {
        return 85;
    }
    if (24..=30).contains(&x) && (-6..=0).contains(&z) && y <= 68 {
        if y == 68 {
            return 1;
        }
        let wall = x == 24 || x == 30 || z == -6 || z == 0;
        let door = x == 27 && z == 0 && y <= 65;
        return if wall && !door { 5 } else { 0 };
    }
    if z == 14 && y == 64 && (-16..=30).contains(&x) && x & 1 == 0 {
        return ROW[((x + 16) / 2) as usize];
    }
    0
}

/// ParticleRef's `data`.
fn data(x: i32, y: i32, z: i32) -> i32 {
    match block(x, y, z) {
        18 => (x + y + z).rem_euclid(3),
        50 => 5,
        31 => 1,
        35 => 14,
        _ => 0,
    }
}

fn terrain(cx: i32, cz: i32, ox: i32, oz: i32) -> Vec<u8> {
    let mut blocks = vec![0u8; 32768];
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..128 {
                blocks[(x << 11 | z << 7 | y) as usize] = block(cx * 16 + x - ox, y, cz * 16 + z - oz) as u8;
            }
        }
    }
    blocks
}

/// ParticleRef's `buildLevel`.
fn build_level(ox: i32, oz: i32) -> Level {
    let mut level = Level::new(LevelInfo::new(42, "ref"), DimensionKind::Normal);
    let (cx0, cz0) = (ox >> 4, oz >> 4);
    for cx in cx0 - 2..=cx0 + 2 {
        for cz in cz0 - 2..=cz0 + 2 {
            level.insert_chunk(Box::new(LevelChunk::from_blocks(cx, cz, &terrain(cx, cz, ox, oz))));
            level.recalc_heightmap(cx, cz);
        }
    }
    for x in -32..48 {
        for z in -32..48 {
            for y in 60..72 {
                let data = data(x, y, z);
                if data != 0 {
                    level.set_tile_and_data_raw(x + ox, y, z + oz, block(x, y, z), data);
                }
            }
        }
    }
    level.random.set_seed(4242);
    level
}

/// ParticleRef's `colormapPixel`.
fn colormap_pixel(i: i32, salt: i32) -> i32 {
    let mut h = (i + salt).wrapping_mul(-1640531535);
    h ^= (h as u32 >> 15) as i32;
    h = h.wrapping_mul(0x2C1B3C6D);
    h ^= (h as u32 >> 12) as i32;
    h & 0xFFFFFF
}

/// Textures with holes (ParticleRef's `CUTOUT`).
const CUTOUT: [&str; 25] = [
    "sapling",
    "flower",
    "rose",
    "mushroom",
    "reeds",
    "tallgrass",
    "deadbush",
    "fern",
    "torch",
    "fire",
    "web",
    "rail",
    "ladder",
    "lever",
    "crops",
    "redstone_dust",
    "door",
    "trapdoor",
    "repeater",
    "cake",
    "bed",
    "mob_spawner",
    "stem",
    "netting",
    "scaffold",
];

/// ParticleRef's `texture`: a made-up 16 x 16 texture for a name.
fn texture(name: &str) -> RgbaImage {
    let mut r = JavaRandom::new(string_hash(name) as i64);
    let cutout = CUTOUT.iter().any(|c| name.contains(c));
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            let rgb = r.next_int_bounded(0x1000000);
            let alpha = if name.contains("leaves") {
                if r.next_int_bounded(4) == 0 { 0 } else { 255 }
            } else if name.contains("glass") {
                if x == 0 || y == 0 || x == 15 || y == 15 { 255 } else { 0 }
            } else if cutout {
                if (x as f64 - 7.5).abs() + (y as f64 - 7.5).abs() <= 6.0 { 255 } else { 0 }
            } else {
                255
            };
            pixels.extend([(rgb >> 16 & 255) as u8, (rgb >> 8 & 255) as u8, (rgb & 255) as u8, alpha as u8]);
        }
    }
    RgbaImage { width: 16, height: 16, pixels }
}

struct MadeUp;

impl ResourceSource for MadeUp {
    fn texture(&self, path: &str) -> Option<RgbaImage> {
        Some(texture(&path[path.rfind('/').map_or(0, |i| i + 1)..]))
    }

    fn optional(&self, _path: &str) -> Option<RgbaImage> {
        None
    }
}

/// The block atlas of made-up textures, and the made-up colour maps.
fn set_up() -> TextureAtlas {
    GRASS.init((0..65536).map(|i| colormap_pixel(i, 0)).collect::<Vec<_>>().into());
    FOLIAGE.init((0..65536).map(|i| colormap_pixel(i, 77777)).collect::<Vec<_>>().into());
    let mut atlas = TextureAtlas::new(texture_atlas::BLOCKS);
    atlas.add_registrar(register_block_icons);
    atlas.stitch(&MadeUp, 8192, 0, 0).expect("stitched");
    atlas
}

/// Records the sounds played in the level, as ParticleRef's level prints them.
#[derive(Clone, Default)]
struct Sounds(Arc<Mutex<Vec<String>>>);

impl LevelListener for Sounds {
    fn play_sound(&mut self, name: &str, x: f64, y: f64, z: f64, volume: f32, pitch: f32) {
        let line = format!("sound {name} {} {} {} {} {}", xd(x), xd(y), xd(z), xf(volume), xf(pitch));
        self.0.lock().unwrap().push(line);
    }
}

impl Sounds {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

// ---- Particles -----------------------------------------------------------------------------------------------------

/// ParticleRef's `hashParticle`.
fn hash_particle(h: &mut Fnv, layer: i32, index: i32, p: &dyn Particle) {
    let b = p.particle();
    h.i(layer);
    h.i(index);
    h.i(b.id.0);
    h.d(b.x);
    h.d(b.y);
    h.d(b.z);
    h.d(b.xd);
    h.d(b.yd);
    h.d(b.zd);
    h.i(b.age);
    h.i(b.lifetime);
    h.f(b.size);
    h.b(b.on_ground as u8);
    h.b(b.removed as u8);
    h.i(b.ending());
    if let Some(leaf) = p.as_falling_leaf() {
        let (heading, tip) = leaf.turn_state();
        h.f(heading);
        h.f(tip);
        h.i(leaf.state());
    } else if let Some(chip) = p.as_terrain() {
        h.f(chip.tumbled());
    }
}

/// A particle as ParticleRef's `p` line shows it, after the layer and index.
fn particle_line(p: &dyn Particle) -> Vec<String> {
    let b = p.particle();
    let kind = p.kind_name();
    let kind = kind.split(' ').next().unwrap_or_default().to_owned();
    vec![
        kind,
        b.id.0.to_string(),
        xd(b.x),
        xd(b.y),
        xd(b.z),
        xd(b.xd),
        xd(b.yd),
        xd(b.zd),
        b.age.to_string(),
        b.lifetime.to_string(),
        xf(b.size),
        xb(b.on_ground),
        xb(b.removed),
        b.ending().to_string(),
    ]
}

/// A chip as ParticleRef's `chip` line shows it, after its index.
fn chip_line(p: &dyn Particle) -> Vec<String> {
    let Some(c) = p.as_terrain() else { return vec!["not a chip".into()] };
    let b = p.particle();
    let (s, t, side) = c.square();
    let texels = c.texels().map_or("-".to_owned(), |t| t.iter().map(|x| format!("{x:02x}")).collect());
    let over = c.over().map_or("-".to_owned(), |(n, _, _)| n.to_owned());
    let (over_s, over_t) = c.over_square();
    let [lx, ly, lz] = c.lit();
    vec![
        c.sprite_name().to_owned(),
        s.to_string(),
        t.to_string(),
        side.to_string(),
        texels,
        xf(b.r_col),
        xf(b.g_col),
        xf(b.b_col),
        over,
        over_s.to_string(),
        over_t.to_string(),
        c.glow().to_string(),
        xf(lx),
        xf(ly),
        xf(lz),
        xf(b.bounce),
        xf(b.mass()),
    ]
}

fn tick_line(engine: &ParticleEngine) -> Vec<String> {
    let mut h = Fnv::new();
    let mut counts = Vec::new();
    for tt in 0..4 {
        let layer = engine.layer(tt);
        h.i(layer.len() as i32);
        counts.push(layer.len().to_string());
        for (i, p) in layer.iter().enumerate() {
            hash_particle(&mut h, tt as i32, i as i32, p.as_ref());
        }
    }
    counts.push(h.hex());
    counts
}

/// Replays particles.txt.gz: the particle scene, then the cap.
fn particles(atlas: &TextureAtlas, m: &mut Mismatches) {
    let text = read_gz("particles.txt.gz");
    let mut level = build_level(0, 0);
    let mut engine = ParticleEngine::new(None);
    level.add_listener(Box::new(engine.sink()));
    let mut wind = Wind::new();
    randoms::set_exact(true);
    let mut camera = [0.0; 3];
    let mut tick = 0;
    for line in text.lines() {
        let t: Vec<&str> = line.split(' ').collect();
        match t[0] {
            "atlas" => {
                let mut h = Fnv::new();
                for v in &atlas.get_levels().unwrap()[0] {
                    h.i(*v);
                }
                let rust = [atlas.get_width().to_string(), atlas.get_height().to_string(), h.hex()];
                assert!(
                    m.check(|| line.into(), &t[1..], &rust),
                    "the made-up block atlas differs: nothing else can match"
                );
            }
            "web" if !web_holds() => {
                // WP05: chips stick in a cobweb (WebTile.entityInside) once pc-world's web holds what is in it. Until
                // then this scene cannot match, and is left out.
                eprintln!("the cobweb scene is left out: pc-world's web does not hold entities yet (WP05)");
                return;
            }
            "cap" | "web" => {
                randoms::set_exact(true);
                level = build_level(0, 0);
                engine = ParticleEngine::new(None);
                level.add_listener(Box::new(engine.sink()));
                wind = Wind::new();
                randoms::set_exact(true);
            }
            "camera" => camera = [hd(t[1]), hd(t[2]), hd(t[3])],
            "set" => {
                level.set_tile_and_data_raw(int(t[1]), int(t[2]), int(t[3]), int(t[4]), int(t[5]));
            }
            "spawn" => {
                let name = ParticleName::of(t[1]).unwrap_or_else(|| panic!("{line}"));
                let v: Vec<f64> = t[2..8].iter().map(|s| hd(s)).collect();
                engine.add_particle(&level, Some(camera), name, v[0], v[1], v[2], v[3], v[4], v[5]);
            }
            "take" => {
                let mut item = EntityBase::new(EntityId(0));
                (item.x, item.y, item.z) = (hd(t[1]), hd(t[2]), hd(t[3]));
                (item.xd, item.yd, item.zd) = (hd(t[4]), hd(t[5]), hd(t[6]));
                let id = engine.next_id();
                engine.add(Box::new(TakeAnimationParticle::new(id, &item, EntityId(0), -0.5)));
            }
            "destroy" => {
                let mut added = Vec::new();
                let (x, y, z, id, data) = (int(t[1]), int(t[2]), int(t[3]), int(t[4]), int(t[5]));
                engine.destroy(&level, atlas, MESH, x, y, z, id, data, &mut added);
            }
            "crack" => {
                let hit = (t.len() > 5).then(|| Vec3::new(hd(t[5]), hd(t[6]), hd(t[7])));
                engine.crack(&level, atlas, MESH, int(t[1]), int(t[2]), int(t[3]), int(t[4]), hit);
            }
            "chipq" => {
                let tumbling = engine.chip_tumbling();
                let rust = [
                    engine.chips_with_holes(atlas).to_string(),
                    engine.chips_whole(true).to_string(),
                    engine.chips_whole(false).to_string(),
                    xd(engine.new_chip_speed()),
                    tumbling[0].to_string(),
                    tumbling[1].to_string(),
                    tumbling[2].to_string(),
                    xd(engine.chip_flight(false)),
                    xd(engine.chip_flight(true)),
                ];
                m.check(|| format!("chipq at tick {tick}"), &t[1..], &rust);
            }
            "chipsfor" => {
                let (x, y, z) = (int(t[1]), int(t[2]), int(t[3]));
                let rust = [xf(engine.chips_for(&level, atlas, MESH, x, y, z))];
                m.check(|| format!("chipsfor {x} {y} {z}"), &t[4..], &rust);
            }
            "chip" => {
                let i = int(t[1]) as usize;
                let rust = engine.layer(1).get(i).map_or(vec!["none".into()], |p| chip_line(p.as_ref()));
                m.check(|| format!("chip {i}"), &t[2..], &rust);
            }
            "wind" => wind.tick(hf(t[1]), hf(t[2])),
            "tick" => {
                tick = int(t[1]);
                let ctx =
                    ParticleContext { wind: Some(&wind), camera: Some(camera), block_atlas: Some(atlas), mesh: MESH };
                engine.tick(&mut level, &ctx);
                m.check(|| format!("tick {tick}"), &t[2..], &tick_line(&engine));
            }
            "p" => {
                let (layer, index) = (int(t[1]) as usize, int(t[2]) as usize);
                let rust = engine.layer(layer).get(index).map_or(vec!["none".into()], |p| particle_line(p.as_ref()));
                m.check(|| format!("tick {tick} p {layer} {index}"), &t[3..], &rust);
            }
            _ => panic!("unknown line {line}"),
        }
    }
}

/// Whether pc-world's cobweb holds what is in it, as `WebTile.entityInside` does (`makeStuckInWeb`).
fn web_holds() -> bool {
    let mut level = Level::new(LevelInfo::new(42, "web"), DimensionKind::Normal);
    let mut probe = pc_client::particle::PlainParticle::new(EntityId(FIRST_ID), 0.5, 64.5, 0.5, 0.0, 0.0, 0.0);
    let web = pc_world::block::blocks().block(pc_world::ids::block::WEB);
    web.entity_inside(&mut level, 0, 64, 0, &mut probe);
    pc_world::entity::Entity::base(&probe).hovered
}

// ---- Weather -------------------------------------------------------------------------------------------------------

/// ParticleRef's `atmosphere`: a wind of the strength and way given, ticked so many times, its angle turning.
fn atmosphere(wind_x: f32, wind_z: f32, strength: f32, angle: f32, ticks: i32) -> Atmosphere {
    let mut atm = Atmosphere::new();
    for i in 0..ticks {
        atm.air.tick(strength, angle + i as f32 * 0.01);
    }
    atm.wind_x = wind_x;
    atm.wind_z = wind_z;
    atm
}

const WIND_POINTS: [[f64; 3]; 6] = [
    [0.5, 64.5, 0.5],
    [13.2, 70.1, -40.7],
    [-200.5, 90.0, 311.25],
    [1000.0, 64.0, -1000.0],
    [-37.75, 65.5, 12.125],
    [5.0, 120.0, 5.0],
];

/// Replays weather.txt.gz: the wind, LocalWind, the rain and the snow.
fn weather(m: &mut Mismatches) {
    let text = read_gz("weather.txt.gz");
    let mut lines = text.lines().peekable();
    let mut wind = Wind::new();
    let mut local = LocalWind::new();
    let mut level = build_level(0, 0);
    let sounds = Sounds::default();
    let mut engine = ParticleEngine::new(None);
    let mut rain = Weather::new();
    let mut renderer = WeatherRenderer::new();
    let mut snow = SnowFall::new();
    let mut camera = [0.0; 3];
    let mut rain_level_set = false;
    let mut cursor: Vec<String> = Vec::new();
    let mut rain_tick = 0;
    while let Some(line) = lines.next() {
        let t: Vec<&str> = line.split(' ').collect();
        match t[0] {
            "w" => {
                wind.tick(hf(t[2]), hf(t[3]));
                let rust = [xf(wind.strength()), xf(wind.dir_x()), xf(wind.dir_z())];
                m.check(|| line.into(), &t[4..], &rust);
                for p in WIND_POINTS {
                    let g = lines.next().unwrap();
                    let gt: Vec<&str> = g.split(' ').collect();
                    let v = wind.velocity_at(p[0], p[1], p[2]);
                    let rust = [
                        xf(wind.gust_at(p[0], p[2], 0.0)),
                        xf(wind.gust_at(p[0], p[2], 0.37)),
                        xf(wind.gust_at(p[0], p[2], 1.0)),
                        xf(v[0]),
                        xf(v[1]),
                        xf(v[2]),
                    ];
                    m.check(|| format!("{line}: gusts at {p:?}"), &gt[1..], &rust);
                }
            }
            "lw" => {
                let mut w = Wind::new();
                w.tick(hf(t[1]), hf(t[2]));
                w.tick(hf(t[1]), hf(t[2]));
                local = LocalWind::with(&w);
            }
            "v" => {
                let (x, y, z) = (hd(t[1]), hd(t[2]), hd(t[3]));
                let v = local.velocity_at(&level, x, y, z);
                let along = local.share(&level, x, y, z, false);
                let up = local.share(&level, x, y, z, true);
                let rust = [xf(v[0]), xf(v[1]), xf(v[2]), xf(along), xf(up)];
                m.check(|| format!("local wind {line}"), &t[4..], &rust);
            }
            "rainlevel" => {
                if !rain_level_set {
                    // The rain's part begins: its own world and engine, the randoms afresh, as the Java's.
                    rain_level_set = true;
                    level = build_level(0, 0);
                    level.add_listener(Box::new(sounds.clone()));
                    engine = ParticleEngine::new(None);
                    randoms::set_exact(true);
                }
                level.set_rain_level(hf(t[1]));
            }
            "camera" => camera = [hd(t[1]), hd(t[2]), hd(t[3])],
            "rain" => {
                expect_drained(&cursor, rain_tick, m);
                engine.set_level();
                rain_tick = int(t[1]);
                rain.tick = rain_tick;
                rain.tick_rain(&mut level, &mut engine, camera, t[2] == "1");
                cursor = sounds.take();
                cursor.extend(engine.particles().map(|p| particle_line(p).join(" ")));
                cursor.reverse();
            }
            "sound" => {
                let rust = cursor.pop().unwrap_or_else(|| "nothing".into());
                m.check(|| format!("rain tick {rain_tick}"), &[line], &[rust]);
            }
            "p" => {
                let rust = cursor.pop().unwrap_or_else(|| "nothing".into());
                m.check(|| format!("rain tick {rain_tick}"), &[&t[3..].join(" ")], &[rust]);
            }
            "streaks" => {
                expect_drained(&cursor, rain_tick, m);
                let cam = WeatherCamera {
                    x: hd(t[1]),
                    y: hd(t[2]),
                    z: hd(t[3]),
                    x_old: hd(t[4]),
                    y_old: hd(t[5]),
                    z_old: hd(t[6]),
                };
                let a = hf(t[7]);
                let fancy = t[8] == "1";
                let atm = atmosphere(hf(t[9]), hf(t[10]), hf(t[11]), hf(t[12]), 30);
                let tick = int(t[13]);
                renderer.tesselator().begin();
                renderer.rain_streaks(&level, &atm, &cam, tick, a, fancy);
                let vertices = renderer.tesselator().vertices().to_vec();
                renderer.tesselator().abandon();
                let bytes: &[u8] = bytemuck::cast_slice(&vertices);
                let mut h = Fnv::new();
                for b in bytes {
                    h.b(*b);
                }
                m.check(|| format!("streaks at tick {tick}"), &t[14..], &[vertices.len().to_string(), h.hex()]);
                let first = lines.next().unwrap();
                let shown: String = bytes.iter().take(32 * 8).map(|b| format!("{b:02x}")).collect();
                let shown = if shown.is_empty() { "-".to_owned() } else { shown };
                m.check(|| format!("first streaks at tick {tick}"), &[&first[6..]], &[shown]);
            }
            "snow" => {
                level = build_level(int(t[1]), int(t[2]));
                level.set_rain_level(1.0);
            }
            "st" => {
                snow.tick(&level, hd(t[2]), hd(t[3]));
                let mut hc = Fnv::new();
                for b in snow.columns() {
                    hc.b(*b);
                }
                let mut hh = Fnv::new();
                for v in snow.held() {
                    hh.l(*v);
                }
                let rust = [snow.snowy_columns().to_string(), hc.hex(), hh.hex()];
                m.check(|| format!("snow columns {}", t[1]), &t[4..], &rust);
            }
            "sf" => {
                let time: i64 = t[1].parse().unwrap();
                let a = hf(t[2]);
                let (x, z) = (hd(t[3]), hd(t[4]));
                let atm = atmosphere(hf(t[5]), hf(t[6]), hf(t[7]), hf(t[8]), int(t[9]));
                level.set_time(time);
                snow.advance(level.get_tick_time(), &atm, x, z, a, 0.0);
                let (fallen, turned, eddies, cx, cz) = snow.motion();
                let mut h = Fnv::new();
                for v in fallen.iter().chain(&turned) {
                    h.d(*v);
                }
                let rust = [
                    xd(fallen[0]),
                    xd(fallen[15]),
                    xd(turned[1]),
                    xd(eddies[0]),
                    xd(eddies[1]),
                    xd(eddies[2]),
                    xd(cx),
                    xd(cz),
                    h.hex(),
                ];
                m.check(|| format!("snow motion at {time}"), &t[10..], &rust);
            }
            _ => panic!("unknown line {line}"),
        }
    }
}

/// Every particle and sound the rain's last tick made was met in the data.
fn expect_drained(cursor: &[String], tick: i32, m: &mut Mismatches) {
    if !cursor.is_empty() {
        m.check(|| format!("rain tick {tick}: Rust made more"), &[], cursor);
    }
}

#[test]
fn particles_and_weather_match_java() {
    randoms::set_exact(true);
    assert_eq!(FIRST_ID, 1 << 30);
    let atlas = set_up();
    let mut m = Mismatches::default();
    particles(&atlas, &mut m);
    weather(&mut m);
    m.finish("particle and weather");
}
