//! `client.renderer.terrain.TerrainBuilder`: threads that build sections' meshes while the game goes on. Each takes a
//! [`Task`] (a copy of the world round a section, taken on the game thread), builds it with a [`SectionMesher`] of its
//! own, sorts its quads ([`QuadSlicer`]) and hands back what it built, which the game thread picks up
//! ([`TerrainBuilder::poll`]) and puts on the graphics card. Tasks are taken in the order they were queued: the game
//! thread queues them nearest first.
//!
//! A task the game no longer wants (its section moved on, the world was let go) is still built, and its result thrown
//! away; tasks are small, and the queue is kept short. The copies of the world and the meshes are handed back and
//! forth and kept for the next task, so building allocates nothing once the game has run a little.
//!
//! A build that panics (a bug in a block's drawing) is caught: the task comes back with the failure, and the thread
//! goes on with a fresh mesher. Java's threads ran at a lower priority than the game's; the standard library has no
//! way to ask for that.

use super::block_icons::BlockIcons;
use super::block_renderer::MeshSettings;
use super::quad_slicer::QuadSlicer;
use super::section_mesh::SectionMesh;
use super::section_mesher::SectionMesher;
use super::section_snapshot::SectionSnapshot;
use crate::gpu::frame_profiler::ChunkCounter;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A section to build: the copy of the world it is built from, how, and what came of it.
pub struct Task {
    /// The section's slot in the renderer's grid.
    pub section: usize,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub version: i32,
    pub generation: u32,
    /// The grid it was queued for: a task from a grid since replaced is thrown away.
    pub epoch: u32,
    pub settings: MeshSettings,
    pub icons: Arc<BlockIcons>,
    pub snapshot: Option<Box<SectionSnapshot>>,
    pub block_entities: Vec<[i32; 3]>,
    pub mesh: Option<Box<SectionMesh>>,
    pub failure: Option<String>,
}

struct Shared {
    queue: Mutex<VecDeque<Task>>,
    ready: Condvar,
    done: Mutex<VecDeque<Task>>,
    // The pools keep the very boxes the tasks carry, so handing a copy or a mesh over moves a pointer.
    #[allow(clippy::vec_box)]
    snapshots: Mutex<Vec<Box<SectionSnapshot>>>,
    #[allow(clippy::vec_box)]
    meshes: Mutex<Vec<Box<SectionMesh>>>,
    working: AtomicUsize,
    running: AtomicBool,
    counter: Mutex<Option<Arc<ChunkCounter>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// See the module docs.
pub struct TerrainBuilder {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

/// How many threads to build with: all the cores but two, for the game and the graphics driver; 1 to 8.
pub fn default_threads() -> usize {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    cores.saturating_sub(2).clamp(1, 8)
}

impl TerrainBuilder {
    pub fn new(threads: usize) -> Self {
        let shared = Arc::new(Shared {
            queue: Mutex::new(VecDeque::new()),
            ready: Condvar::new(),
            done: Mutex::new(VecDeque::new()),
            snapshots: Mutex::new(Vec::new()),
            meshes: Mutex::new(Vec::new()),
            working: AtomicUsize::new(0),
            running: AtomicBool::new(true),
            counter: Mutex::new(None),
        });
        let threads = (0..threads.max(1))
            .map(|i| {
                let shared = shared.clone();
                std::thread::Builder::new()
                    .name(format!("Terrain builder {}", i + 1))
                    .spawn(move || work(&shared))
                    .expect("a terrain builder thread")
            })
            .collect();
        Self { shared, threads }
    }

    pub fn threads(&self) -> usize {
        self.threads.len()
    }

    /// Counts each build in the frame profiler's chunk counter.
    pub fn set_counter(&self, counter: Arc<ChunkCounter>) {
        *lock(&self.shared.counter) = Some(counter);
    }

    /// A copy of the world to fill, used before or new.
    pub fn snapshot(&self) -> Box<SectionSnapshot> {
        lock(&self.shared.snapshots).pop().unwrap_or_default()
    }

    /// Gives back a copy of the world that was not queued after all.
    pub fn recycle(&self, snapshot: Box<SectionSnapshot>) {
        lock(&self.shared.snapshots).push(snapshot);
    }

    /// A mesh to build into, used before or new.
    pub fn mesh(&self) -> Box<SectionMesh> {
        lock(&self.shared.meshes).pop().unwrap_or_else(|| Box::new(SectionMesh::new(0, 0, 0, 0)))
    }

    /// Gives back a mesh whose vertices are on the card, or that is not wanted.
    pub fn recycle_mesh(&self, mesh: Box<SectionMesh>) {
        lock(&self.shared.meshes).push(mesh);
    }

    pub fn submit(&self, task: Task) {
        lock(&self.shared.queue).push_back(task);
        self.shared.ready.notify_one();
    }

    /// A finished task, if there is one.
    pub fn poll(&self) -> Option<Task> {
        lock(&self.shared.done).pop_front()
    }

    /// How many tasks are queued or being built.
    pub fn in_flight(&self) -> usize {
        let queued = lock(&self.shared.queue).len();
        queued + self.shared.working.load(Ordering::Acquire)
    }

    /// Takes back every task not yet started (their copies of the world are recycled); the sections they were for go
    /// back to dirty.
    pub fn drain_queued(&self) -> Vec<Task> {
        let mut drained: Vec<Task> = lock(&self.shared.queue).drain(..).collect();
        let mut snapshots = lock(&self.shared.snapshots);
        for task in &mut drained {
            if let Some(s) = task.snapshot.take() {
                snapshots.push(s);
            }
        }
        drained
    }
}

impl Drop for TerrainBuilder {
    /// Stops the threads, waiting for them to finish what they are building.
    fn drop(&mut self) {
        self.shared.running.store(false, Ordering::Release);
        self.drain_queued();
        self.shared.ready.notify_all();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

fn work(shared: &Shared) {
    let mut mesher = SectionMesher::new();
    let mut slicer = QuadSlicer::new();
    while shared.running.load(Ordering::Acquire) {
        let mut task = {
            let mut queue = lock(&shared.queue);
            loop {
                if !shared.running.load(Ordering::Acquire) {
                    return;
                }
                if let Some(task) = queue.pop_front() {
                    // Counted as working while the queue is still locked, so that in_flight never misses it.
                    shared.working.fetch_add(1, Ordering::AcqRel);
                    break task;
                }
                queue =
                    shared.ready.wait_timeout(queue, Duration::from_millis(100)).unwrap_or_else(|e| e.into_inner()).0;
            }
        };

        let start = Instant::now();
        let mut mesh = lock(&shared.meshes).pop().unwrap_or_else(|| Box::new(SectionMesh::new(0, 0, 0, 0)));
        let snapshot = task.snapshot.take().expect("a task carries its copy of the world");
        let built = catch_unwind(AssertUnwindSafe(|| {
            mesher.build(&snapshot, &task.icons, task.settings, task.generation, &mut mesh);
            slicer.slice(&mut mesh);
        }));
        match built {
            Ok(()) => {
                mesh.build_nanos = start.elapsed().as_nanos() as u64;
                if let Some(counter) = &*lock(&shared.counter) {
                    counter.built(mesh.build_nanos);
                }
                task.mesh = Some(mesh);
            }
            Err(panic) => {
                let message = panic
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "a panic".into());
                task.failure = Some(message);
                lock(&shared.meshes).push(mesh);
                mesher = SectionMesher::new();
                slicer = QuadSlicer::new();
            }
        }
        lock(&shared.snapshots).push(snapshot);
        lock(&shared.done).push_back(task);
        shared.working.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::biome_cache::BiomeCache;
    use pc_world::biome::BiomeSource;
    use pc_world::chunk::LevelChunk;
    use pc_world::dimension::DimensionKind;
    use pc_world::level::{Level, LevelInfo};

    #[test]
    fn the_threads_build_what_they_are_given() {
        let mut level = Level::new(LevelInfo::new(42, "test"), DimensionKind::Normal);
        for cx in -1..=1 {
            for cz in -1..=1 {
                level.insert_chunk(Box::new(LevelChunk::new(cx, cz)));
            }
        }
        level.get_chunk_mut(0, 0).unwrap().set_block_raw(3, 4, 5, 1);
        let biomes = Arc::new(BiomeCache::new(BiomeSource::new(42)));
        let icons = Arc::new(BlockIcons::grid());
        let builder = TerrainBuilder::new(2);
        for (i, y) in [0, 16].into_iter().enumerate() {
            let mut snapshot = builder.snapshot();
            snapshot.capture(&level, 0, y >> 4, 0, &biomes, true);
            builder.submit(Task {
                section: i,
                x: 0,
                y,
                z: 0,
                version: 1,
                generation: 7,
                epoch: 1,
                settings: MeshSettings::default(),
                icons: icons.clone(),
                snapshot: Some(snapshot),
                block_entities: Vec::new(),
                mesh: None,
                failure: None,
            });
        }
        let mut done = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        while done.len() < 2 && Instant::now() < deadline {
            match builder.poll() {
                Some(task) => done.push(task),
                None => std::thread::yield_now(),
            }
        }
        assert_eq!(done.len(), 2);
        assert_eq!(builder.in_flight(), 0);
        done.sort_by_key(|t| t.section);
        let stone = done[0].mesh.as_ref().unwrap();
        let air = done[1].mesh.as_ref().unwrap();
        assert!(done.iter().all(|t| t.failure.is_none() && t.snapshot.is_none()));
        assert_eq!(stone.generation, 7);
        // One stone block alone shows six faces.
        assert_eq!(stone.layers[0].len(), 24);
        assert!(stone.slots.is_some());
        assert!(air.is_empty());
    }
}
