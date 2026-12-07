//! Meshing allocates nothing once warmed up: a section built again with the same mesher, copy and mesh takes no memory
//! from the allocator, however many quads it has, once each buffer has grown to the most a section needs. Counted by a global allocator.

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
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

struct Counting;

// While on, every allocation counts, on any thread: this binary holds one test, and nothing it calls starts threads.
static COUNTING: AtomicBool = AtomicBool::new(false);
static COUNT: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

fn count() {
    if COUNTING.load(Ordering::Relaxed) {
        COUNT.fetch_add(1, Ordering::Relaxed);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn allocations(f: impl FnOnce()) -> usize {
    COUNT.store(0, Ordering::SeqCst);
    COUNTING.store(true, Ordering::SeqCst);
    f();
    COUNTING.store(false, Ordering::SeqCst);
    COUNT.load(Ordering::SeqCst)
}

#[test]
fn building_a_section_again_allocates_nothing() {
    let mut level = Level::new(LevelInfo::new(42, "alloc"), DimensionKind::Normal);
    let dimension = Dimension::get_new(0, 42).unwrap();
    let source = pc_worldgen::level_source_for(&dimension, 42);
    for x in -1..=1 {
        for z in -1..=1 {
            let mut chunk = LevelChunk::from_blocks(x, z, &source.generate(x, z)[..]);
            chunk.recalc_heightmap_columns(false);
            level.insert_chunk(Box::new(chunk));
        }
    }
    colormap::GRASS.init(Arc::from(vec![0x7f_b0_40; 65536]));
    colormap::FOLIAGE.init(Arc::from(vec![0x40_a0_30; 65536]));
    let biomes = Arc::new(BiomeCache::new(level.get_biome_source().clone()));
    let icons = BlockIcons::grid();
    let settings = MeshSettings::default();
    let mut snapshot = Box::new(SectionSnapshot::new());
    let mut mesher = SectionMesher::new();
    let mut slicer = QuadSlicer::new();
    let mut mesh = SectionMesh::new(0, 0, 0, 0);
    // Twice over every section of the column at the origin's chunk, through the one mesh: the tesselator's buffer and
    // the mesh's layers are swapped round as they are built, and each grows to the most any section needs.
    for _ in 0..2 {
        for sy in 0..8 {
            snapshot.capture(&level, 0, sy, 0, &biomes, true);
            mesher.build(&snapshot, &icons, settings, 0, &mut mesh);
            slicer.slice(&mut mesh);
        }
    }
    let mut quads = 0;
    for sy in 0..8 {
        let copy = allocations(|| snapshot.capture(&level, 0, sy, 0, &biomes, true));
        let build = allocations(|| mesher.build(&snapshot, &icons, settings, 0, &mut mesh));
        let slice = allocations(|| slicer.slice(&mut mesh));
        let n = mesh.layers.iter().map(Vec::len).sum::<usize>() / 4;
        assert_eq!(
            (copy, build, slice),
            (0, 0, 0),
            "section {sy} ({n} quads) allocated when built again: copying, building, slicing"
        );
        quads += n;
    }
    assert!(quads > 500, "only {quads} quads built");
}
