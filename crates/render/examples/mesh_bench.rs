//! How fast sections are built into meshes: seed 42's terrain round the origin (before population, sky light down each
//! column), every section whose neighbours are all there copied first, then built (`SectionMesher` and `QuadSlicer`)
//! over and over, on one thread and then on many (each its own share of the copies), as the builder threads build
//! them. Release builds only measure.
//!
//! ```sh
//! cargo run -p pc-render --release --example mesh_bench -- [--radius 8] [--rounds 5] [--threads 8] [--write chunks.gz]
//! ```
//!
//! `--write` saves the chunks for MeshRef's `speed` mode (tools/java-ref/MeshRef.java), which times the Java mesher on
//! the very same sections: per chunk its x and z, then its blocks, data, sky light and block light as b1.7.3 lays them
//! out, gzipped.

use flate2::Compression;
use flate2::write::GzEncoder;
use pc_render::terrain::biome_cache::BiomeCache;
use pc_render::terrain::block_icons::BlockIcons;
use pc_render::terrain::block_renderer::MeshSettings;
use pc_render::terrain::quad_slicer::QuadSlicer;
use pc_render::terrain::section_mesh::SectionMesh;
use pc_render::terrain::section_mesher::SectionMesher;
use pc_render::terrain::section_snapshot::SectionSnapshot;
use pc_world::chunk::LevelChunk;
use pc_world::dimension::{Dimension, DimensionKind};
use pc_world::level::colormap;
use pc_world::level::{Level, LevelInfo};
use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

type Error = Box<dyn std::error::Error>;

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let radius: i32 = flag("--radius").map_or(Ok(8), |s| s.parse())?;
    let rounds: usize = flag("--rounds").map_or(Ok(5), |s| s.parse())?;
    let threads: usize =
        flag("--threads").map_or(Ok(std::thread::available_parallelism().map_or(1, |n| n.get())), |s| s.parse())?;
    if cfg!(debug_assertions) {
        println!("a debug build: these times mean nothing");
    }

    // The world.
    let mut level = Level::new(LevelInfo::new(42, "bench"), DimensionKind::Normal);
    let dimension = Dimension::get_new(0, 42).ok_or("no overworld")?;
    let source = pc_worldgen::level_source_for(&dimension, 42);
    let mut out =
        flag("--write").map(|path| std::fs::File::create(path).map(|f| GzEncoder::new(f, Compression::fast())));
    for x in -radius..=radius {
        for z in -radius..=radius {
            let mut chunk = LevelChunk::from_blocks(x, z, &source.generate(x, z)[..]);
            chunk.recalc_heightmap_columns(false);
            if let Some(Ok(w)) = &mut out {
                let flat = chunk.to_flat();
                w.write_all(&x.to_be_bytes())?;
                w.write_all(&z.to_be_bytes())?;
                for part in [&flat.blocks, &flat.data, &flat.sky_light, &flat.block_light] {
                    w.write_all(part)?;
                }
            }
            level.insert_chunk(Box::new(chunk));
        }
    }
    if let Some(w) = out {
        w?.finish()?;
    }
    // The colour maps as MeshRef makes them up: what they hold costs nothing either way.
    colormap::GRASS.init(Arc::from((0..65536).map(|i| 0x40_80_20 + i).collect::<Vec<i32>>()));
    colormap::FOLIAGE.init(Arc::from((0..65536).map(|i| 0x30_60_10 + i).collect::<Vec<i32>>()));

    // The copies: every section of the chunks with all their neighbours.
    let biomes = Arc::new(BiomeCache::new(level.get_biome_source().clone()));
    let mut snapshots = Vec::new();
    let start = Instant::now();
    for x in 1 - radius..radius {
        for z in 1 - radius..radius {
            for y in 0..8 {
                let mut s = Box::new(SectionSnapshot::new());
                s.capture(&level, x, y, z, &biomes, true);
                snapshots.push(s);
            }
        }
    }
    let copy = start.elapsed().as_secs_f64();
    let n = snapshots.len();
    println!("{n} sections copied in {:.1} ms: {:.1} us each", copy * 1e3, copy * 1e6 / n as f64);

    let icons = BlockIcons::grid();
    let settings = MeshSettings::default();
    // One round unmeasured, for the caches.
    let mut mesher = SectionMesher::new();
    let mut slicer = QuadSlicer::new();
    let mut mesh = SectionMesh::new(0, 0, 0, 0);
    let mut quads = 0;
    for s in &snapshots {
        mesher.build(s, &icons, settings, 0, &mut mesh);
        slicer.slice(&mut mesh);
        quads += mesh.layers.iter().map(Vec::len).sum::<usize>() / 4;
    }
    println!("{quads} quads, {:.0} a section", quads as f64 / n as f64);

    let start = Instant::now();
    for _ in 0..rounds {
        for s in &snapshots {
            mesher.build(s, &icons, settings, 0, &mut mesh);
            slicer.slice(&mut mesh);
        }
    }
    let one = start.elapsed().as_secs_f64();
    let built = (n * rounds) as f64;
    println!(
        "1 thread: {:.0} sections a second, {:.1} us each, {:.1} M quads a second",
        built / one,
        one * 1e6 / built,
        (quads * rounds) as f64 / one / 1e6
    );

    // Each thread its own share of the copies, dealt round, as a copy goes to one builder in the game.
    let mut shares: Vec<Vec<Box<SectionSnapshot>>> = (0..threads).map(|_| Vec::new()).collect();
    for (i, s) in snapshots.into_iter().enumerate() {
        shares[i % threads].push(s);
    }
    let (icons, settings) = (&icons, settings);
    let start = Instant::now();
    std::thread::scope(|scope| {
        for share in shares {
            scope.spawn(move || {
                let mut mesher = SectionMesher::new();
                let mut slicer = QuadSlicer::new();
                let mut mesh = SectionMesh::new(0, 0, 0, 0);
                for _ in 0..rounds {
                    for s in &share {
                        mesher.build(s, icons, settings, 0, &mut mesh);
                        slicer.slice(&mut mesh);
                    }
                }
            });
        }
    });
    let all = start.elapsed().as_secs_f64();
    println!("{threads} threads: {:.0} sections a second, {:.2}x one thread", built / all, one / all);
    Ok(())
}
