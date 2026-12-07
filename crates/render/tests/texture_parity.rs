//! Parity with the Java PrimeCraft's texture code: the animated textures' frames, texture atlases built from
//! synthetic sprites (layout, mipmaps, emission maps, lookups), and the stitcher's layout.
//!
//! The reference is printed by the JVM from the Java game's compiled classes:
//!
//! ```sh
//! "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin \
//!     tools/java-ref/TextureRef.java | gzip -9 > crates/render/tests/data/texture_ref.txt.gz
//! ```
//!
//! No texture of the game is in it: the clock and compass are given synthetic faces, and the atlases synthetic
//! sprites, made here by the same rules as in TextureRef.java.

use pc_assets::RgbaImage;
use pc_core::java::JavaRandom;
use pc_render::ptexture::*;
use pc_render::texture::stitcher::Stitcher;
use pc_render::texture::texture_atlas::{self, ResourceSource, TextureAtlas};
use pc_render::texture::{AtlasSprite, Icon, IconRegister};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::Arc;

fn reference() -> Vec<Vec<String>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/texture_ref.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).expect("reference data"))
        .read_to_string(&mut text)
        .expect("gzip text");
    text.lines().map(|l| l.split(' ').map(str::to_owned).collect()).collect()
}

fn fnv_bytes(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn fnv_ints(ints: &[i32]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &v in ints {
        for b in v.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}

// ---------------------------------------------------------------------------------------------------- animations

/// The synthetic faces of the clock and compass (TextureRef.face).
fn face(seed: i64, magenta: bool) -> [i32; 256] {
    let mut r = JavaRandom::new(seed);
    let mut argb = [0; 256];
    for p in argb.iter_mut() {
        if magenta && r.next_int_bounded(3) == 0 {
            let v = r.next_int_bounded(256);
            *p = 0xFF000000u32 as i32 | v << 16 | v;
        } else {
            let a = r.next_int_bounded(4) << 30;
            let rgb = r.next_int_bounded(0x1000000);
            *p = a | rgb | if r.next_boolean() { 0 } else { 0x3F000000 };
        }
    }
    argb
}

/// The world the clock and compass see at a tick (TextureRef.world).
fn world(tick: i32) -> AnimationContext {
    let present = tick % 50 >= 10;
    AnimationContext {
        world: present.then(|| WorldView {
            time_of_day: (tick * 37 % 1000) as f32 / 1000.0,
            foggy: tick / 40 % 3 == 2,
            spawn_x: 12,
            spawn_z: -40,
            player_x: (tick * 13 % 200) as f64 - 100.5,
            player_z: (tick * 7 % 300) as f64 - 150.25,
            player_y_rot: (tick * 29 % 720) as f32 - 360.0 + 0.5,
        }),
    }
}

fn animation(name: &str) -> (Box<dyn DynamicTexture>, bool) {
    let anaglyph = name.ends_with("_anaglyph");
    let texture: Box<dyn DynamicTexture> = match name.trim_end_matches("_anaglyph") {
        "water" => Box::new(WaterTexture::new()),
        "water_side" => Box::new(WaterSideTexture::new()),
        "lava" => Box::new(LavaTexture::new()),
        "lava_side" => Box::new(LavaSideTexture::new()),
        "fire0" => Box::new(FireTexture::new(0)),
        "fire1" => Box::new(FireTexture::new(1)),
        "portal" => Box::new(PortalTexture::new()),
        "clock" => Box::new(ClockTexture::with_images(face(1001, true), face(1002, false))),
        "compass" => Box::new(CompassTexture::with_image(face(1003, false))),
        other => panic!("no animation {other}"),
    };
    (texture, anaglyph)
}

#[test]
fn animated_textures_match_the_jvm() {
    let reference = reference();
    let mut runs: Vec<(String, i64)> = Vec::new();
    let mut expected: HashMap<(String, i64, i32), (u64, Option<String>)> = HashMap::new();
    for line in reference.iter().filter(|l| l[0] == "frame") {
        let key = (line[1].clone(), line[2].parse::<i64>().unwrap());
        if !runs.contains(&key) {
            runs.push(key.clone());
        }
        expected.insert((key.0, key.1, line[3].parse().unwrap()), (line[4].parse().unwrap(), line.get(5).cloned()));
    }
    assert_eq!(runs.len(), 14, "every animation run is in the reference");
    let mut frames = 0;
    for (name, seed) in &runs {
        let (mut texture, anaglyph) = animation(name);
        texture.restart(*seed);
        texture.base_mut().anaglyph3d = anaglyph;
        for tick in 1..=300 {
            texture.tick(&world(tick));
            let (hash, full) = &expected[&(name.clone(), *seed, tick)];
            let pixels = &texture.base().pixels;
            if let Some(full) = full {
                let hex: String = pixels.iter().map(|b| format!("{b:02x}")).collect();
                assert_eq!(&hex, full, "{name} seed {seed} tick {tick}: frame");
            }
            assert_eq!(fnv_bytes(pixels), *hash, "{name} seed {seed} tick {tick}: frame hash");
            frames += 1;
        }
    }
    assert_eq!(frames, 14 * 300);
}

// ---------------------------------------------------------------------------------------------------- atlases

/// Synthetic ARGB pixels (TextureRef.image).
fn image(w: i32, h: i32, seed: i64, holes: bool) -> Vec<i32> {
    let mut r = JavaRandom::new(seed);
    (0..w * h)
        .map(|_| {
            let mut a = 255;
            if holes {
                a = if r.next_int_bounded(4) == 0 {
                    0
                } else if r.next_int_bounded(3) == 0 {
                    r.next_int_bounded(256)
                } else {
                    255
                };
            }
            a << 24 | r.next_int_bounded(0x1000000)
        })
        .collect()
}

fn rgba_image(w: i32, h: i32, argb: &[i32]) -> RgbaImage {
    let pixels =
        argb.iter().flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8, (c as u32 >> 24) as u8]).collect();
    RgbaImage { width: w as u32, height: h as u32, pixels }
}

struct Spec(&'static str, i32, i32, i64, bool);

fn sprites(tiny: bool) -> Vec<Spec> {
    let mut specs = vec![
        Spec("stone", 16, 16, 11, false),
        Spec("leaves_oak", 16, 16, 12, true),
        Spec("flower_rose", 16, 16, 13, true),
        Spec("torch", 16, 16, 14, true),
        Spec("glass", 16, 16, 15, true),
        Spec("redstone_dust_line", 16, 16, 16, true),
        Spec("cactus_side", 16, 16, 17, true),
        Spec("mushroom_red", 16, 16, 18, true),
        Spec("big", 32, 32, 19, false),
        Spec("tall", 16, 48, 20, true),
        Spec("huge", 64, 64, 21, true),
        Spec("water_still", 16, 16, 22, false),
        Spec("glowstone", 16, 16, 23, false),
        Spec("pumpkin_face", 16, 16, 24, false),
        Spec("wide", 32, 16, 25, true),
    ];
    if tiny {
        specs.push(Spec("tiny", 8, 8, 26, true));
    }
    specs
}

fn emissions() -> Vec<Spec> {
    vec![
        Spec("glowstone_e", 8, 8, 31, true),
        Spec("pumpkin_face_e", 32, 32, 32, true),
        Spec("huge_e", 64, 64, 33, false),
    ]
}

struct Source {
    files: HashMap<String, RgbaImage>,
    replaced: HashSet<String>,
}

impl ResourceSource for Source {
    fn texture(&self, path: &str) -> Option<RgbaImage> {
        self.files.get(path).cloned()
    }

    fn replaces(&self, path: &str) -> bool {
        self.replaced.contains(path)
    }
}

fn strategy_name(sprite: &AtlasSprite) -> &'static str {
    use pc_render::texture::sprite_mipmaps::Strategy;
    match sprite.get_strategy() {
        Strategy::Mean => "MEAN",
        Strategy::Cutout => "CUTOUT",
        Strategy::StrictCutout => "STRICT_CUTOUT",
        Strategy::DarkCutout => "DARK_CUTOUT",
    }
}

fn build(case: &str) -> TextureAtlas {
    let (tiny, mips, aniso, replaced): (bool, i32, i32, &[&str]) = match case {
        "plain" => (false, 0, 0, &[]),
        "aniso8" => (false, 4, 3, &[]),
        "aniso2_tiny" => (true, 4, 1, &[]),
        "aniso16" => (false, 4, 4, &[]),
        "replaced" => (false, 4, 2, &["glowstone", "pumpkin_face", "pumpkin_face_e"]),
        other => panic!("no atlas case {other}"),
    };
    let specs = sprites(tiny);
    let mut files = HashMap::new();
    for Spec(name, w, h, seed, holes) in specs.iter().chain(emissions().iter()) {
        files.insert(format!("{}{name}", texture_atlas::BLOCKS), rgba_image(*w, *h, &image(*w, *h, *seed, *holes)));
    }
    let source = Source { files, replaced: replaced.iter().map(|r| format!("{}{r}", texture_atlas::BLOCKS)).collect() };
    let names: Vec<&'static str> = specs.iter().map(|s| s.0).collect();
    let mut atlas = TextureAtlas::new(texture_atlas::BLOCKS);
    atlas.add_registrar(move |register: &mut dyn IconRegister| {
        for name in &names {
            register.register_icon(name);
        }
        register.register_icon("nothing");
    });
    atlas.stitch(&source, 8192, mips, aniso).expect("fits");
    atlas
}

fn sprite_of(atlas: &TextureAtlas, name: &str) -> Arc<AtlasSprite> {
    if name == "missingno" { atlas.missing().clone() } else { atlas.sprite(name) }
}

#[test]
fn atlases_match_the_jvm() {
    let reference = reference();
    let mut atlases: HashMap<String, TextureAtlas> = HashMap::new();
    let mut checks = 0;
    for line in &reference {
        let Some(case) = line.get(1) else { continue };
        let atlas = || build(case);
        match line[0].as_str() {
            "atlas" => {
                let a = atlases.entry(case.clone()).or_insert_with(atlas);
                let got = [a.get_width(), a.get_height(), a.get_mip_levels()].map(|v| v.to_string());
                assert_eq!(got.as_slice(), &line[2..5], "{case}: size and levels");
            }
            "sprite" => {
                let a = &atlases[case];
                let s = sprite_of(a, &line[2]);
                let got = [
                    s.get_x().to_string(),
                    s.get_y().to_string(),
                    s.get_width().to_string(),
                    s.get_height().to_string(),
                    s.get_padding().to_string(),
                    strategy_name(&s).to_owned(),
                    format!("{:x}", s.get_u0().to_bits()),
                    format!("{:x}", s.get_v1().to_bits()),
                    format!("{:x}", s.get_u(5.5).to_bits()),
                ];
                assert_eq!(got.as_slice(), &line[3..12], "{case}: sprite {}", line[2]);
            }
            "level" => {
                let a = &atlases[case];
                let level: usize = line[2].parse().unwrap();
                let hash = fnv_ints(&a.get_levels().unwrap()[level]);
                assert_eq!(hash.to_string(), line[3], "{case}: level {level}");
            }
            "emission" => {
                let a = &atlases[case];
                if line[2] == "none" {
                    assert!(a.get_emission_levels().is_none(), "{case}: no emission maps");
                } else {
                    let level: usize = line[2].parse().unwrap();
                    let hash = fnv_bytes(&a.get_emission_levels().expect("emission maps")[level]);
                    assert_eq!(hash.to_string(), line[3], "{case}: emission level {level}");
                }
            }
            "query" => {
                let a = &atlases[case];
                let s = sprite_of(a, &line[2]);
                let k: f64 = line[3].parse().unwrap();
                let (u, v) = (k * 3.1, 15.9 - k * 2.7);
                let got = [a.alpha_at(&s, u, v), a.emission_at(&s, u, v), a.least_alpha_in(&s, u, u * 0.5, u + 2.5, v)]
                    .map(|v| v.to_string());
                assert_eq!(got.as_slice(), &line[4..7], "{case}: queries on {} at {k}", line[2]);
            }
            "at" => {
                let a = &atlases[case];
                let s = sprite_of(a, &line[2]);
                let u = (s.get_u0() + s.get_u1()) * 0.5;
                let v = (s.get_v0() + s.get_v1()) * 0.5;
                let found = a.sprite_at(u, v).map_or("null".to_owned(), |s| s.get_name().to_owned());
                assert_eq!(found, line[3], "{case}: sprite at the middle of {}", line[2]);
            }
            "frame_levels" => {
                let a = &atlases[case];
                let level: usize = line[2].parse().unwrap();
                let copies = a.sprite_levels(&a.sprite("leaves_oak"), &image(16, 16, 99, true));
                assert_eq!(copies[level].len().to_string(), line[3], "{case}: frame level {level} size");
                assert_eq!(fnv_ints(&copies[level]).to_string(), line[4], "{case}: frame level {level}");
            }
            _ => continue,
        }
        checks += 1;
    }
    assert_eq!(atlases.len(), 5, "every atlas case is in the reference");
    assert!(checks > 400, "only {checks} checks");
}

// ---------------------------------------------------------------------------------------------------- stitcher

#[test]
fn stitcher_layout_matches_the_jvm() {
    let reference = reference();
    let mut layouts: HashMap<String, (i32, i32, HashMap<String, Arc<AtlasSprite>>)> = HashMap::new();
    let mut placed = 0;
    for line in &reference {
        match line[0].as_str() {
            "stitcher" => {
                let case = line[1].as_str();
                let (seed, count, max, padding, align, pow2) = match case {
                    "pow2" => (501, 60, 4096, 1, 1, true),
                    "any" => (502, 80, 4096, 1, 1, false),
                    "padded" => (503, 40, 8192, 64, 16, true),
                    "aligned" => (504, 50, 8192, 8, 4, false),
                    "same" => (505, 30, 4096, 2, 1, true),
                    other => panic!("no stitcher case {other}"),
                };
                let mut r = JavaRandom::new(seed);
                let mut stitcher = Stitcher::new(max, padding, align);
                let mut sprites = HashMap::new();
                for i in 0..count {
                    let (w, h) = if case == "same" {
                        (16, 16)
                    } else if pow2 {
                        let w = 1 << r.next_int_bounded(7);
                        (w, 1 << r.next_int_bounded(7))
                    } else {
                        let w = r.next_int_bounded(100) + 1;
                        (w, r.next_int_bounded(100) + 1)
                    };
                    let name = format!("s{}{}", count - i, if i % 3 == 0 { "_b" } else { "" });
                    let sprite = Arc::new(AtlasSprite::new(&name));
                    sprite.set_size(w, h);
                    stitcher.add(sprite.clone());
                    sprites.insert(name, sprite);
                }
                stitcher.stitch().expect("fits");
                let size = [stitcher.get_width(), stitcher.get_height()].map(|v| v.to_string());
                assert_eq!(size.as_slice(), &line[2..4], "{case}: atlas size");
                layouts.insert(case.to_owned(), (stitcher.get_width(), stitcher.get_height(), sprites));
            }
            "placed" => {
                let sprite = &layouts[&line[1]].2[&line[2]];
                let got =
                    [sprite.get_x(), sprite.get_y(), sprite.get_width(), sprite.get_height()].map(|v| v.to_string());
                assert_eq!(got.as_slice(), &line[3..7], "{}: {}", line[1], line[2]);
                placed += 1;
            }
            _ => {}
        }
    }
    assert_eq!(layouts.len(), 5);
    assert_eq!(placed, 60 + 80 + 40 + 50 + 30);
}

#[test]
fn srgb_tables_match_the_jvm() {
    // Java's Math.pow and Math.round, here powf and round_f64: every entry, as both round them.
    let (to_linear, to_srgb) = pc_render::texture::sprite_mipmaps::tables();
    let reference = reference();
    let line = |key: &str| reference.iter().find(|l| l[0] == key).expect(key)[1..].to_vec();
    let got: Vec<String> = to_linear.iter().map(|v| v.to_string()).collect();
    assert_eq!(got, line("srgb_to_linear"));
    let got: Vec<String> = to_srgb.iter().map(|v| v.to_string()).collect();
    assert_eq!(got, line("linear_to_srgb"));
}
