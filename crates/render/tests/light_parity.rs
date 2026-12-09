//! WP16's parity with the Java PrimeCraft's world light and shadows: `WorldLight`, `LightSources`, `LightVolume`,
//! `FallingLight` and `SunShadow`, against `tests/data/light_ref.txt.gz`, which `tools/java-ref/LightRenderRef.java`
//! writes by running the Java game's own classes on an OpenGL context (the command is at the top of that file):
//!
//! ```sh
//! JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
//! L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl
//! CP=D:/Downoloads/MinecraftMod/minecraft/bin
//! for m in lwjgl lwjgl-glfw lwjgl-opengl; do CP="$CP;$L/$m/3.4.3/$m-3.4.3.jar;$L/$m/3.4.3/$m-3.4.3-natives-windows.jar"; done
//! "$JAVA" --enable-native-access=ALL-UNNAMED -cp "$CP" tools/java-ref/LightRenderRef.java \
//!     | gzip -9 > crates/render/tests/data/light_ref.txt.gz.new \
//!     && mv crates/render/tests/data/light_ref.txt.gz.new crates/render/tests/data/light_ref.txt.gz
//! ```
//!
//! Every float is compared bit for bit, and every texture brick the light volume sends by a hash of its texels, against
//! what the Java read back from its textures. The one exception is the matrix to the shadow map. The Java's is
//! OpenGL's (v up the map); the port's is wgpu's (v down it), made with glam, and is compared with the Java's turned
//! to wgpu's layout, to a millionth. Nothing here needs a graphics card.

use flate2::read::GzDecoder;
use glam::{Mat4, Vec4};
use pc_core::{Aabb, EntityId};
use pc_render::culling::Culler;
use pc_render::gpu::FrameUniforms;
use pc_render::light::light_volume::{LightVolume, VolumeSink};
use pc_render::light::{AtmosphereLight, LightView, ShadowFitter, WorldLight};
use pc_world::chunk::{FlatChunk, LevelChunk};
use pc_world::dimension::DimensionKind;
use pc_world::entity::item::{FallingBlock, ItemEntity, Minecart, PrimedTnt};
use pc_world::entity::lightning::Lightning;
use pc_world::entity::monster::{Creeper, Zombie};
use pc_world::entity::projectile::Fireball;
use pc_world::entity::{Entity, EntityKind, Mob, Player, PlayerBase};
use pc_world::item::ItemStack;
use pc_world::level::{EntityArena, Level, LevelInfo, LevelSource};
use pc_world::light::LightState;
use std::collections::HashMap;
use std::io::Read;

fn data() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/light_ref.txt.gz");
    let mut text = String::new();
    GzDecoder::new(std::fs::File::open(path).expect("the reference data")).read_to_string(&mut text).unwrap();
    text
}

fn f(word: &str) -> f32 {
    assert!(word.starts_with('f'), "not a float: {word}");
    f32::from_bits(u32::from_str_radix(&word[1..], 16).unwrap())
}

fn d(word: &str) -> f64 {
    assert!(word.starts_with('d'), "not a double: {word}");
    f64::from_bits(u64::from_str_radix(&word[1..], 16).unwrap())
}

fn hex(word: &str) -> String {
    format!("f{:08x}", f(word).to_bits())
}

fn fx(v: f32) -> String {
    format!("f{:08x}", v.to_bits())
}

/// FNV-1a, 64 bits, as LightRenderRef hashes.
fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn base64(text: &str) -> Vec<u8> {
    let value = |c: u8| -> u32 {
        match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a') as u32 + 26,
            b'0'..=b'9' => (c - b'0') as u32 + 52,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("not base64: {c}"),
        }
    };
    let bytes = text.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for group in bytes.chunks(4) {
        let mut n = 0u32;
        for (i, &c) in group.iter().enumerate() {
            n |= value(c) << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if group.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if group.len() > 3 {
            out.push(n as u8);
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------ the world light

#[test]
fn the_world_light_matches_the_java() {
    let text = data();
    let mut light = WorldLight::new();
    let mut frame = FrameUniforms::new();
    let mut cases = 0;
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let w: Vec<&str> = line.split(' ').collect();
        if w[0] != "light" {
            continue;
        }
        let name = w[1];
        let nether = w[2] == "1";
        light.view = LightView { gamma: f(w[3]), under_water: w[4] == "1", under_lava: w[5] == "1" };
        let atmosphere = AtmosphereLight {
            sun_height: f(w[6]),
            sun_x: f(w[7]),
            sun_y: f(w[8]),
            sun_z: f(w[9]),
            moon_light: f(w[10]),
            rain: f(w[11]),
            sky_light: [f(w[12]), f(w[13]), f(w[14])],
            zenith: [f(w[15]), f(w[16]), f(w[17])],
            sky_darken: f(w[18]),
            flicker: f(w[19]),
        };
        light.update_from(&atmosphere, nether, &mut frame);

        let written: Vec<String> = lines.next().unwrap().split(' ').skip(1).map(hex).collect();
        let ours: Vec<String> =
            frame.data[FrameUniforms::SKY_AMBIENT..FrameUniforms::TINT + 4].iter().map(|&v| fx(v)).collect();
        assert_eq!(ours, written, "{name}: the frame's light");

        let colors: Vec<&str> = lines.next().unwrap().split(' ').skip(1).collect();
        let mut at = 0;
        for sky in [0.0, 2.5, 6.0, 9.75, 11.5, 12.25, 13.0, 14.5, 15.0] {
            for block in [0.0, 1.5, 7.0, 11.25, 14.0, 15.0] {
                let c = light.color_at(sky, block);
                for (k, v) in c.iter().enumerate() {
                    assert_eq!(fx(*v), hex(colors[at + k]), "{name}: colorAt({sky}, {block})[{k}]");
                }
                at += 3;
                cases += 1;
            }
        }

        let luminance: Vec<&str> = lines.next().unwrap().split(' ').skip(1).collect();
        for (i, packed) in
            [0, 15 << 20 | 15 << 4, 7 << 20, 3 << 4, 12 << 20 | 9 << 4 | 0x8000A, 0x3C3C3C3C].iter().enumerate()
        {
            assert_eq!(fx(light.luminance(*packed)), hex(luminance[i]), "{name}: luminance({packed:#x})");
        }
        cases += 1;
    }
    assert!(cases > 2000, "only {cases} cases");
}

// ------------------------------------------------------------------------------------------------ the scene

/// `LightRenderRef.RefPlayer`: a player that only stands there, holding what it is given.
struct RefPlayer {
    player: PlayerBase,
}

pc_world::entity_deref!(RefPlayer, player, PlayerBase);

impl Entity for RefPlayer {
    pc_world::entity_common!(EntityKind::Player);
    pc_world::entity_as_player!();
}

impl Mob for RefPlayer {
    pc_world::mob_common!();
}

impl Player for RefPlayer {
    fn player(&self) -> &PlayerBase {
        &self.player
    }

    fn player_mut(&mut self) -> &mut PlayerBase {
        &mut self.player
    }

    fn prepare_for_tick(&mut self, _level: &mut Level) {}
}

/// An entity from an `entity` line, with every field the light reads as the Java had it.
fn entity(level: &mut Level, w: &[&str]) -> Box<dyn Entity> {
    let int = |i: usize| w[i].parse::<i32>().unwrap();
    let (x, y, z) = (d(w[6]), d(w[7]), d(w[8]));
    let mut e: Box<dyn Entity> = match w[3] {
        "Player" => {
            let mut p = RefPlayer { player: PlayerBase::new(level, "ref") };
            let held = int(14);
            p.player.inventory.items[0] = (held >= 0).then(|| ItemStack::new(held, 1, 0));
            p.player.inventory.selected = 0;
            Box::new(p)
        }
        "Item" => Box::new(ItemEntity::new(level, x, y, z, ItemStack::new(int(14), 1, 0))),
        "Zombie" => Box::new(Zombie::new(level)),
        "Fireball" => Box::new(Fireball::new_at(level, x, y, z, 0.0, 0.0, 0.0)),
        "Lightning" => {
            let mut l = Lightning::new(level, x, y, z);
            l.life = int(14);
            Box::new(l)
        }
        "PrimedTnt" => {
            let mut t = PrimedTnt::new(level, x, y, z);
            t.life = int(14);
            Box::new(t)
        }
        "Creeper" => {
            let mut c = Creeper::new(level);
            c.swell = int(14);
            c.old_swell = int(15);
            Box::new(c)
        }
        "Minecart" => {
            let mut m = Minecart::new(level, x, y, z, int(14));
            m.fuel = int(15);
            Box::new(m)
        }
        "FallingTile" => Box::new(FallingBlock::new(level, x, y, z, int(14))),
        other => panic!("no entity {other}"),
    };
    let b = e.base_mut();
    b.id = EntityId(int(2));
    b.removed = w[4] == "1";
    b.on_fire = int(5);
    (b.x, b.y, b.z) = (x, y, z);
    (b.x_old, b.y_old, b.z_old) = (d(w[9]), d(w[10]), d(w[11]));
    (b.xo, b.yo, b.zo) = (b.x_old, b.y_old, b.z_old);
    b.height_offset = f(w[12]);
    b.bb_height = f(w[13]);
    e
}

fn chunk(w: &[&str]) -> Box<LevelChunk> {
    let (x, z) = (w[1].parse().unwrap(), w[2].parse().unwrap());
    let all = base64(w[3]);
    assert_eq!(all.len(), 32768 + 3 * 16384);
    let flat = FlatChunk {
        blocks: all[..32768].to_vec(),
        data: all[32768..49152].to_vec(),
        sky_light: all[49152..65536].to_vec(),
        block_light: all[65536..].to_vec(),
    };
    let mut chunk = LevelChunk::from_flat(x, z, &flat);
    chunk.recalc_heightmap_only();
    chunk.light_state = LightState::Joined;
    Box::new(chunk)
}

/// What the volume sends, kept as the textures would hold it: the last brick sent to each place.
#[derive(Default)]
struct Textures {
    bricks: [HashMap<usize, Vec<u8>>; 3],
}

fn brick(x: u32, y: u32, z: u32) -> usize {
    ((z >> 4) * 128 + (y >> 4) * 16 + (x >> 4)) as usize
}

impl VolumeSink for Textures {
    fn world(&mut self, x: u32, y: u32, z: u32, texels: &[u8]) {
        self.bricks[0].insert(brick(x, y, z), texels.to_vec());
    }

    fn dynamic(&mut self, x: u32, y: u32, z: u32, texels: &[u8]) {
        self.bricks[1].insert(brick(x, y, z), texels.to_vec());
    }

    fn falling(&mut self, x: u32, y: u32, z: u32, texels: &[u8]) {
        self.bricks[2].insert(brick(x, y, z), texels.to_vec());
    }
}

impl Textures {
    /// The bricks that are not all zero, as LightRenderRef lists them: `index:hash`, by index.
    fn listing(&self, texture: usize) -> Vec<String> {
        let mut bricks: Vec<(&usize, &Vec<u8>)> =
            self.bricks[texture].iter().filter(|(_, texels)| texels.iter().any(|&b| b != 0)).collect();
        bricks.sort_by_key(|(b, _)| **b);
        bricks.iter().map(|(b, texels)| format!("{b}:{:x}", fnv(texels))).collect()
    }
}

/// Plays a scene's frames through the light volume, checking each against the Java's.
fn scene(name: &str) {
    let text = data();
    let mut lines = text.lines().skip_while(|l| *l != format!("scene {name}")).skip(1).peekable();
    let kind = if name == "nether" { DimensionKind::Hell } else { DimensionKind::Normal };
    let mut level = Level::new(LevelInfo::new(42, "ref"), kind);
    while lines.peek().is_some_and(|l| l.starts_with("chunk ")) {
        let w: Vec<&str> = lines.next().unwrap().split(' ').collect();
        level.insert_chunk(chunk(&w));
    }

    let mut volume = LightVolume::new();
    volume.set_fill_budget(None);
    volume.set_level();
    let mut sink = Textures::default();
    let mut frames = 0;
    let mut lights_checked = 0;
    let mut falling_checked = 0;
    while let Some(line) = lines.next() {
        let w: Vec<&str> = line.split(' ').collect();
        match w[0] {
            "frame" => {}
            "scene" | "shadow" => break,
            other => panic!("{name}: unexpected line {other}"),
        }
        let frame: i32 = w[1].parse().unwrap();
        let time: i64 = w[2].parse().unwrap();
        let a = f(w[3]);
        let (cx, cy, cz) = (d(w[4]), d(w[5]), d(w[6]));
        level.set_time(time);
        level.entities = EntityArena::new();
        level.level_entities.clear();
        let mut falling = Vec::new();
        while lines.peek().is_some_and(|l| l.starts_with("entity ")) {
            let w: Vec<&str> = lines.next().unwrap().split(' ').collect();
            let e = entity(&mut level, &w);
            if e.kind() == EntityKind::FallingBlock && !e.base().removed {
                falling.push((e.base().x, e.base().y, e.base().z));
            }
            if w[1] == "global" {
                level.level_entities.push(e);
            } else {
                let id = e.base().id;
                level.entities.insert(e);
                level.entities.order.push(id);
            }
        }
        while lines.peek().is_some_and(|l| l.starts_with("chunk ")) {
            let w: Vec<&str> = lines.next().unwrap().split(' ').collect();
            let c = chunk(&w);
            level.remove_chunk(c.x, c.z);
            level.insert_chunk(c);
        }
        if lines.peek().is_some_and(|l| l.starts_with("told")) {
            for b in lines.next().unwrap().split(' ').skip(1) {
                let v: Vec<i32> = b.split(',').map(|n| n.parse().unwrap()).collect();
                volume.blocks_changed(v[0], v[1], v[2], v[3], v[4], v[5]);
            }
        }

        let uniform = volume.update_with(&level, cx, cy, cz, a, &mut sink);
        let at = format!("{name} frame {frame}");

        let w: Vec<&str> = lines.next().unwrap().split(' ').collect();
        assert_eq!(w[0], "lights");
        let count: usize = w[1].parse().unwrap();
        let ours = volume.moving_lights();
        assert_eq!(ours.len() / 4, count, "{at}: how many moving lights");
        for i in 0..count {
            let w: Vec<String> = lines.next().unwrap().split(' ').skip(1).map(hex).collect();
            let mine: Vec<String> = ours[i * 4..i * 4 + 4].iter().map(|&v| fx(v)).collect();
            assert_eq!(mine, w, "{at}: moving light {i}");
            lights_checked += 1;
        }

        let w: Vec<String> = lines.next().unwrap().split(' ').skip(1).map(hex).collect();
        assert_eq!(uniform.map(fx).to_vec(), w, "{at}: the volume's place");

        let w: Vec<&str> = lines.next().unwrap().split(' ').collect();
        assert_eq!(w[0], "arrays");
        assert_eq!(format!("{:x}", fnv(volume.costs())), w[1], "{at}: the cells' costs");
        assert_eq!(format!("{:x}", fnv(volume.dynamic())), w[2], "{at}: the moving lights in the cells");

        let w: Vec<&str> = lines.next().unwrap().split(' ').collect();
        assert_eq!(w[0], "falling");
        let fl = volume.falling_light();
        let results: Vec<String> =
            (0..fl.result_count()).map(|i| format!("{}:{}", fl.result_cell(i), fl.result_texel(i))).collect();
        assert_eq!(results.len(), w[1].parse::<usize>().unwrap(), "{at}: places the falling blocks change");
        assert_eq!(results, w[2..].to_vec(), "{at}: the falling blocks' light");
        falling_checked += results.len();

        let w: Vec<&str> = lines.next().unwrap().split(' ').skip(1).collect();
        let mut k = 0;
        for &(x, y, z) in &falling {
            let (x0, y0, z0) = (x.floor() as i32 - 1, (y - 0.5).floor() as i32 - 1, z.floor() as i32 - 1);
            for x in x0..=x0 + 2 {
                for y in y0..=y0 + 3 {
                    for z in z0..=z0 + 2 {
                        let light = level.get_light_color(x, y, z, 0);
                        let lit = volume.falling_light_at(x, y, z, light);
                        assert_eq!(lit.to_string(), w[k], "{at}: the light a falling block is drawn in at {x} {y} {z}");
                        k += 1;
                    }
                }
            }
        }
        assert_eq!(k, w.len(), "{at}: falling blocks' places");

        for (texture, label) in ["worldTexture", "dynamicTexture", "fallingTexture"].iter().enumerate() {
            let w: Vec<&str> = lines.next().unwrap().split(' ').collect();
            assert_eq!((w[0], w[1]), ("texture", *label));
            let listing = sink.listing(texture);
            assert_eq!(listing.len(), w.len() - 2, "{at}: bricks of {label}");
            assert_eq!(listing, w[2..].to_vec(), "{at}: {label}");
        }
        frames += 1;
    }
    assert!(frames >= 5, "{name}: {frames} frames");
    assert!(lights_checked > 0 && falling_checked > 0, "{name}: {lights_checked} lights, {falling_checked} places");
}

#[test]
fn the_light_volume_matches_the_java() {
    scene("overworld");
}

#[test]
fn the_light_volume_under_the_nethers_ceiling_matches_the_java() {
    scene("nether");
}

// ------------------------------------------------------------------------------------------------ the shadow

#[test]
fn the_shadow_map_is_fitted_as_the_java_fits_it() {
    let text = data();
    let mut fitter = ShadowFitter::new();
    let mut lines = text.lines().skip_while(|l| !l.starts_with("shadow ")).peekable();
    let mut frames = 0;
    while let Some(line) = lines.next() {
        let w: Vec<&str> = line.split(' ').collect();
        assert_eq!(w[0], "shadow");
        let frame = w[1];
        let sky = w[2] == "1";
        let (sun_y, sun_z) = (f(w[3]), f(w[4]));
        let (x, y, z) = (d(w[5]), d(w[6]), d(w[7]));
        let reach = f(w[8]);
        let info: Vec<String> = lines.next().unwrap().split(' ').skip(1).map(hex).collect();
        if !sky {
            assert_eq!(info, [1.0f32, 0.0, 0.0, 1.0].map(fx).to_vec(), "frame {frame}: no shadows");
            continue;
        }
        let fit = fitter.fit(sun_y, sun_y, sun_z, x, y, z, reach);
        let b = fit.bounds;
        assert_eq!(info, [b.z1 - b.z0, 1.0, b.ly, b.lz].map(fx).to_vec(), "frame {frame}: the shadow's info");

        let java: Vec<f32> = lines.next().unwrap().split(' ').skip(1).map(f).collect();
        // OpenGL's map runs v up from its first row and wgpu's down: v becomes w - v. Depth is the same in both, as
        // GL's z * 0.5 + 0.5 is wgpu's depth from 0 to 1.
        let flip = Mat4::from_cols(Vec4::X, Vec4::new(0.0, -1.0, 0.0, 0.0), Vec4::Z, Vec4::new(0.0, 1.0, 0.0, 1.0));
        let expected = (flip * Mat4::from_cols_slice(&java)).to_cols_array();
        let ours = fitter.to_map().to_cols_array();
        for k in 0..16 {
            assert!(
                (ours[k] - expected[k]).abs() <= 1e-6 * expected[k].abs().max(1.0),
                "frame {frame}: the matrix to the map, element {k}: {ours:?} and {expected:?}"
            );
        }

        let w: Vec<&str> = lines.next().unwrap().split(' ').skip(1).collect();
        let bounds: Vec<String> = [b.u0, b.u1, b.v0, b.v1, b.z0, b.z1, b.ly, b.lz].iter().map(|&v| fx(v)).collect();
        assert_eq!(bounds, w[..8].iter().map(|v| hex(v)).collect::<Vec<_>>(), "frame {frame}: the box");
        let anchor = [fitter.anchor_x, fitter.anchor_y, fitter.anchor_z];
        for (k, v) in anchor.iter().enumerate() {
            assert_eq!(v.to_bits(), d(w[8 + k]).to_bits(), "frame {frame}: the anchor's {k}");
        }

        let seen = lines.next().unwrap().split(' ').nth(1).unwrap().to_owned();
        let mut ours = String::new();
        for bx in (-12..=12).step_by(3) {
            for by in (0..8).step_by(2) {
                for bz in (-12..=12).step_by(4) {
                    let x0 = (x / 16.0).floor() * 16.0 + bx as f64 * 16.0;
                    let z0 = (z / 16.0).floor() * 16.0 + bz as f64 * 16.0;
                    let bb = Aabb::new(x0, by as f64 * 16.0, z0, x0 + 16.0, by as f64 * 16.0 + 16.0, z0 + 16.0);
                    ours.push(if b.is_visible(&bb) { '1' } else { '0' });
                }
            }
        }
        assert_eq!(ours, seen, "frame {frame}: which boxes cast shadows");
        frames += 1;
    }
    assert!(frames > 50, "{frames} frames");
}
