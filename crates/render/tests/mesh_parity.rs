//! Parity with the Java PrimeCraft's terrain meshing: the same test world, built section by section with the same
//! settings, gives the same vertices, byte for byte, and the same flags, visibility and quad groups.
//!
//! The reference is written by the JVM from the Java game's compiled classes, running its SectionSnapshot,
//! SectionMesher (and so TileRenderer) and QuadSlicer:
//!
//! ```sh
//! JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
//! L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl/lwjgl/3.4.3
//! CP="D:/Downoloads/MinecraftMod/minecraft/bin;$L/lwjgl-3.4.3.jar;$L/lwjgl-3.4.3-natives-windows.jar"
//! "$JAVA" -cp "$CP" tools/java-ref/MeshRef.java mesh crates/render/tests/data/meshes.txt.gz
//! ```
//!
//! It holds the world's blocks and data, and what was built; the light and the colour maps are made up by the same
//! rules here as there (`light_at`, `colormap_pixel`), and the textures are a made-up grid of icons
//! ([`BlockIcons::grid`]). No texture of the game is in it.

use pc_render::gpu::vertex_layout::Vertex;
use pc_render::terrain::biome_cache::BiomeCache;
use pc_render::terrain::block_icons::BlockIcons;
use pc_render::terrain::block_renderer::MeshSettings;
use pc_render::terrain::quad_slicer::QuadSlicer;
use pc_render::terrain::section_mesh::SectionMesh;
use pc_render::terrain::section_mesher::SectionMesher;
use pc_render::terrain::section_snapshot::SectionSnapshot;
use pc_world::biome::BiomeSource;
use pc_world::chunk::{FlatChunk, LevelChunk};
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo, colormap};
use std::io::Read;
use std::sync::{Arc, Mutex};

fn reference() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/meshes.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).expect("reference data"))
        .read_to_string(&mut text)
        .expect("gzip text");
    text
}

/// MeshRef.lightAt.
fn light_at(x: i32, y: i32, z: i32, salt: i32) -> u8 {
    let mut h = x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ z.wrapping_mul(83492791) ^ salt;
    h = h.wrapping_mul(0x27D4EB2D);
    h ^= (h as u32 >> 15) as i32;
    (h & 15) as u8
}

/// MeshRef.colormapPixel.
fn colormap_pixel(i: i32, salt: i32) -> i32 {
    let mut h = (i + salt).wrapping_mul(-1640531535);
    h ^= (h as u32 >> 15) as i32;
    h = h.wrapping_mul(0x2C1B3C6D);
    h ^= (h as u32 >> 12) as i32;
    h & 0xFFFFFF
}

fn unhex(s: &str) -> Vec<u8> {
    s.as_bytes().chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap()).collect()
}

fn fnv64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    h
}

fn fnv32(bytes: &[u8]) -> u32 {
    let mut h = 0x811c9dc5u32;
    for &b in bytes {
        h = (h ^ b as u32).wrapping_mul(0x01000193);
    }
    h
}

fn layer_hash(layer: &[Vertex]) -> String {
    if layer.is_empty() { "0".into() } else { format!("{:x}", fnv64(bytemuck::cast_slice(layer))) }
}

fn b(v: bool) -> &'static str {
    if v { "1" } else { "0" }
}

/// A block the block renderer was handed: place, id, layer, vertices before and after.
type Traced = (i32, i32, i32, i32, usize, usize, usize);

/// The `mesh` and `sliced` lines MeshRef writes for a section.
fn mesh_line(mesh: &SectionMesh) -> String {
    let solid = mesh.solid.iter().fold(0xcbf29ce484222325u64, |h, &q| (h ^ q as u64).wrapping_mul(0x100000001b3));
    format!(
        "mesh {} {} {} {} {} {} {:x} {} {} {:x}",
        b(mesh.rendered[0]),
        b(mesh.rendered[1]),
        mesh.layers[0].len(),
        mesh.layers[1].len(),
        layer_hash(&mesh.layers[0]),
        layer_hash(&mesh.layers[1]),
        mesh.visibility,
        b(mesh.touched_sky),
        mesh.misses,
        solid
    )
}

fn sliced_line(mesh: &SectionMesh) -> String {
    let mut line = format!("sliced {}", layer_hash(&mesh.layers[0]));
    match &mesh.slots {
        None => line.push_str(" none"),
        Some(slots) => {
            for f in mesh.bounds {
                line.push_str(&format!(" {:x}", f.to_bits()));
            }
            for s in slots {
                line.push_str(&format!(" {s}"));
            }
        }
    }
    line
}

#[test]
fn sections_mesh_as_in_java() {
    let text = reference();
    let mut lines = text.lines().peekable();
    assert_eq!(lines.next(), Some("meshref 1"));

    let mut seed = 0;
    let mut level: Option<Level> = None;
    let mut chunks = Vec::new();
    let mut sky_darken = 0;
    let mut ramp = Vec::new();
    while let Some(&line) = lines.peek() {
        let f: Vec<&str> = line.split(' ').collect();
        match f[0] {
            "seed" => seed = f[1].parse().unwrap(),
            "skydarken" => sky_darken = f[1].parse().unwrap(),
            "ramp" => ramp = f[1..].iter().map(|h| u32::from_str_radix(h, 16).unwrap()).collect(),
            "throws" => panic!("the Java renderer threw on a block alone: {line}"),
            "chunk" => {
                let (cx, cz): (i32, i32) = (f[1].parse().unwrap(), f[2].parse().unwrap());
                let mut flat = FlatChunk::zeroed();
                flat.blocks.copy_from_slice(&unhex(f[3]));
                flat.data.copy_from_slice(&unhex(f[4]));
                for x in 0..16 {
                    for z in 0..16 {
                        for y in 0..128 {
                            let pos = (x << 11 | z << 7 | y) as usize;
                            let shift = (pos & 1) << 2;
                            let (wx, wz) = (cx * 16 + x, cz * 16 + z);
                            flat.sky_light[pos >> 1] |= light_at(wx, y, wz, 0) << shift;
                            flat.block_light[pos >> 1] |= light_at(wx, y, wz, 1234567) << shift;
                        }
                    }
                }
                chunks.push(Box::new(LevelChunk::from_flat(cx, cz, &flat)));
            }
            _ => break,
        }
        lines.next();
    }
    let level = level.get_or_insert_with(|| {
        let mut level = Level::new(LevelInfo::new(seed, "parity"), DimensionKind::Normal);
        for c in chunks.drain(..) {
            level.insert_chunk(c);
        }
        level.sky_darken = sky_darken;
        level
    });
    let ours: Vec<u32> = level.dimension.brightness_ramp.iter().map(|f| f.to_bits()).collect();
    assert_eq!(ours, ramp, "the brightness ramp");

    colormap::GRASS.init((0..65536).map(|i| colormap_pixel(i, 0)).collect());
    colormap::FOLIAGE.init((0..65536).map(|i| colormap_pixel(i, 77777)).collect());
    let icons = BlockIcons::grid();
    let biomes = Arc::new(BiomeCache::new(BiomeSource::new(seed)));
    let mut snapshot = SectionSnapshot::new();
    let mut slicer = QuadSlicer::new();
    let mut mesh = SectionMesh::new(0, 0, 0, 0);
    let traced: Arc<Mutex<Vec<Traced>>> = Arc::default();

    let mut failures = Vec::new();
    let mut sections = 0;
    let mut settings = MeshSettings::default();
    let mut trace = false;
    let mut mesher = SectionMesher::new();
    let sink = traced.clone();
    mesher.trace = Some(Box::new(move |x, y, z, id, layer, before, after| {
        sink.lock().unwrap().push((x, y, z, id, layer, before, after));
    }));
    while let Some(line) = lines.next() {
        let f: Vec<&str> = line.split(' ').collect();
        match f[0] {
            "settings" => {
                settings = MeshSettings { fancy: f[1] == "1", smooth: f[2] == "1", anaglyph: f[3] == "1" };
                trace = f[4] == "1";
            }
            "section" => {
                let (sx, sy, sz) = (f[1].parse().unwrap(), f[2].parse().unwrap(), f[3].parse().unwrap());
                sections += 1;
                traced.lock().unwrap().clear();
                snapshot.capture(level, sx, sy, sz, &biomes, settings.fancy);
                mesher.build(&snapshot, &icons, settings, 1, &mut mesh);
                let at = format!("section {sx} {sy} {sz} with {settings:?}");

                if trace {
                    let blocks = traced.lock().unwrap().clone();
                    let mut parted = false;
                    let mut n = 0;
                    while lines.peek().is_some_and(|l| l.starts_with("b ")) {
                        let java = lines.next().unwrap();
                        if parted {
                            continue;
                        }
                        let ours = blocks.get(n).map(|&(x, y, z, id, layer, before, after)| {
                            let bytes: &[u8] = bytemuck::cast_slice(&mesh.layers[layer][before..after]);
                            (
                                format!("b {id} {layer} {} {:x}", after - before, fnv32(bytes) & 0xFFFF),
                                (x, y, z, level.get_data(x, y, z)),
                            )
                        });
                        match ours {
                            Some((line, _)) if line == java => {}
                            Some((line, (x, y, z, data))) => {
                                failures.push(format!(
                                    "{at}: block {n} at {x} {y} {z} (data {data}): Java `{java}`, ours `{line}`"
                                ));
                                parted = true;
                            }
                            None => {
                                failures.push(format!("{at}: Java built more blocks: `{java}`"));
                                parted = true;
                            }
                        }
                        n += 1;
                    }
                    if !parted && n != blocks.len() {
                        failures.push(format!("{at}: we built {} blocks, Java {n}", blocks.len()));
                    }
                }

                let java = lines.next().unwrap();
                let ours = mesh_line(&mesh);
                if ours != java {
                    failures.push(format!("{at}: Java `{java}`, ours `{ours}`"));
                }
                slicer.slice(&mut mesh);
                let java = lines.next().unwrap();
                let ours = sliced_line(&mesh);
                if ours != java {
                    failures.push(format!("{at}: Java `{java}`, ours `{ours}`"));
                }
            }
            "end" => break,
            other => panic!("unexpected line `{other}`"),
        }
    }
    assert_eq!(sections, 180, "sections in the reference");
    assert!(
        failures.is_empty(),
        "{} differences from Java, the first:\n{}",
        failures.len(),
        failures.iter().take(40).cloned().collect::<Vec<_>>().join("\n")
    );
}
