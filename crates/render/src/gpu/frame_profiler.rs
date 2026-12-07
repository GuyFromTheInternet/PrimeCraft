//! Where each frame's time goes, on the game thread and on the graphics card (Java: `gpu.FrameProfiler`): for the test
//! harness's benchmarks and the debug screen.
//!
//! A frame is cut into sections, the named phases below, each begun and ended on the render thread through the
//! [`super::RenderSystem`] (`begin_section`, `end_section`), which flushes the draws before so that the graphics card's
//! timestamps fall between the right draws. Every section is timed by the clock and, while GPU timing is on and the
//! device has timestamp queries inside encoders, by a timestamp at each end; those are read back a few frames later,
//! once the card has got that far, so reading them never stalls the frame. A section may be entered more than once a
//! frame (the two eyes of anaglyph): its times add up. Sections must not overlap.
//!
//! Alongside the times it counts what the frame did: draw calls and the vertices they drew, chunk sections built and
//! the time that took (from any thread, through a [`ChunkCounter`]), and bytes sent to the graphics card.
//!
//! While off it costs one test of a boolean per call.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::time::Instant;

pub const TICK: usize = 0;
pub const LIGHT_ENGINE: usize = 1;
pub const PREPARE: usize = 2;
pub const LIGHT_VOLUME: usize = 3;
pub const SHADOW: usize = 4;
pub const SKY: usize = 5;
pub const CULL: usize = 6;
pub const CHUNK_UPDATE: usize = 7;
pub const TERRAIN: usize = 8;
pub const ENTITIES: usize = 9;
pub const PARTICLES: usize = 10;
pub const TRANSLUCENT: usize = 11;
pub const OVERLAY: usize = 12;
pub const WEATHER: usize = 13;
pub const CLOUDS: usize = 14;
pub const HAND: usize = 15;
pub const POST: usize = 16;
pub const GUI: usize = 17;
pub const SWAP: usize = 18;
pub const SECTIONS: usize = 19;
pub const NAMES: [&str; SECTIONS] = [
    "tick",
    "lightEngine",
    "prepare",
    "lightVolume",
    "shadow",
    "sky",
    "cull",
    "chunkUpdate",
    "terrain",
    "entities",
    "particles",
    "translucent",
    "overlay",
    "weather",
    "clouds",
    "hand",
    "post",
    "gui",
    "swap",
];

// Counters, read from a frame's record.
pub const DRAW_CALLS: usize = 0;
pub const DRAW_VERTICES: usize = 1;
pub const CHUNKS_BUILT: usize = 2;
pub const CHUNK_BUILD_NANOS: usize = 3;
pub const UPLOAD_BYTES: usize = 4;
pub const COUNTERS: usize = 5;
pub const COUNTER_NAMES: [&str; COUNTERS] =
    ["drawCalls", "drawVertices", "chunksBuilt", "chunkBuildNanos", "uploadBytes"];

/// How many frames of records are kept, and how far behind the graphics card's answers may come in.
const HISTORY: usize = 128;
const GPU_SLOTS: usize = 6;
/// Sections timed on the graphics card in one frame, at most (each section entered counts once).
const GPU_PAIRS: u32 = 64;

/// Chunk sections built on any thread, and the time they took; the profiler adds them to the frame that ends next.
#[derive(Debug, Default)]
pub struct ChunkCounter {
    built: AtomicU64,
    nanos: AtomicU64,
    enabled: std::sync::atomic::AtomicBool,
}

impl ChunkCounter {
    /// Counts a chunk section built, and the time it took.
    pub fn built(&self, nanos: u64) {
        if self.enabled.load(Ordering::Relaxed) {
            self.built.fetch_add(1, Ordering::Relaxed);
            self.nanos.fetch_add(nanos, Ordering::Relaxed);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Record {
    frame: u64,
    wall: u64,
    cpu: [u64; SECTIONS],
    gpu: [u64; SECTIONS],
    counters: [u64; COUNTERS],
    gpu_done: bool,
}

const MAP_NONE: u8 = 0;
const MAP_WAITING: u8 = 1;
const MAP_READY: u8 = 2;
const MAP_FAILED: u8 = 3;

/// One frame in flight's timestamps: pairs of queries, the section of each, and the buffers they are read back by.
struct Slot {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    sections: Vec<usize>,
    pairs: u32,
    frame: u64,
    pending: bool,
    mapped: Arc<AtomicU8>,
}

struct GpuTimer {
    device: wgpu::Device,
    /// Nanoseconds a timestamp tick.
    period: f64,
    slots: Vec<Slot>,
}

pub struct FrameProfiler {
    enabled: bool,
    gpu_enabled: bool,
    sync: bool,
    frame: u64,
    frame_start: Option<Instant>,
    open: Option<usize>,
    opened_at: Option<Instant>,
    cpu: [u64; SECTIONS],
    counters: [u64; COUNTERS],
    chunks: Arc<ChunkCounter>,
    records: Box<[Record; HISTORY]>,
    last_frame_end: Option<Instant>,
    gpu: Option<GpuTimer>,
}

impl FrameProfiler {
    /// A profiler, off. GPU timing is possible only on a device with timestamp queries inside encoders.
    pub fn new(gpu: &super::Gpu) -> Self {
        let features = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        let timer = gpu.has(features).then(|| GpuTimer {
            device: gpu.device.clone(),
            period: gpu.queue.get_timestamp_period() as f64,
            slots: (0..GPU_SLOTS)
                .map(|_| {
                    let size = GPU_PAIRS as u64 * 2 * 8;
                    let buffer = |label, usage| {
                        gpu.device.create_buffer(&wgpu::BufferDescriptor {
                            label: Some(label),
                            size,
                            usage,
                            mapped_at_creation: false,
                        })
                    };
                    Slot {
                        queries: gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
                            label: Some("frame profiler"),
                            ty: wgpu::QueryType::Timestamp,
                            count: GPU_PAIRS * 2,
                        }),
                        resolve: buffer("timestamps", wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
                        readback: buffer(
                            "timestamps read back",
                            wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                        ),
                        sections: vec![0; GPU_PAIRS as usize],
                        pairs: 0,
                        frame: 0,
                        pending: false,
                        mapped: Arc::new(AtomicU8::new(MAP_NONE)),
                    }
                })
                .collect(),
        });
        Self {
            enabled: false,
            gpu_enabled: false,
            sync: false,
            frame: 0,
            frame_start: None,
            open: None,
            opened_at: None,
            cpu: [0; SECTIONS],
            counters: [0; COUNTERS],
            chunks: Arc::new(ChunkCounter::default()),
            records: Box::new([Record::default(); HISTORY]),
            last_frame_end: None,
            gpu: timer,
        }
    }

    /// Whether each section waits for the graphics card to finish everything before it and everything it sent: then
    /// a section's time on this thread is its whole cost. Slow, and for finding where a frame goes only.
    pub fn set_sync(&mut self, on: bool) {
        self.sync = on;
    }

    pub fn sync(&self) -> bool {
        self.enabled && self.sync
    }

    /// Starts or stops measuring; GPU timing only while measuring at all, and where the device can.
    pub fn set_enabled(&mut self, on: bool, gpu: bool) {
        self.enabled = on;
        self.gpu_enabled = on && gpu && self.gpu.is_some();
        self.chunks.enabled.store(on, Ordering::Relaxed);
        if !on {
            self.open = None;
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn gpu_enabled(&self) -> bool {
        self.gpu_enabled
    }

    /// Whether the device can time sections on the graphics card at all.
    pub fn gpu_available(&self) -> bool {
        self.gpu.is_some()
    }

    /// The number of the frame being drawn; frames are numbered from the first one measured.
    pub fn current_frame(&self) -> u64 {
        self.frame
    }

    /// For the chunk builders on other threads.
    pub fn chunk_counter(&self) -> Arc<ChunkCounter> {
        self.chunks.clone()
    }

    /// Called at the very start of a frame, before its ticks.
    pub fn begin_frame(&mut self) {
        if !self.enabled {
            return;
        }
        self.frame_start = Some(Instant::now());
        self.cpu = [0; SECTIONS];
        self.counters = [0; COUNTERS];
        self.open = None;
        if self.gpu_enabled {
            let slot = (self.frame % GPU_SLOTS as u64) as usize;
            if self.gpu.as_ref().is_some_and(|g| g.slots[slot].pending) {
                // The card is GPU_SLOTS frames behind: wait for that frame's answers rather than lose them.
                self.resolve(slot, true);
            }
            if let Some(gpu) = &mut self.gpu {
                gpu.slots[slot].pairs = 0;
                gpu.slots[slot].frame = self.frame;
            }
        }
    }

    /// Begins a section of the frame; the one before must have ended. The encoder is where its draws go, for the
    /// graphics card's timestamp.
    pub fn begin(&mut self, section: usize, encoder: Option<&mut wgpu::CommandEncoder>) {
        if !self.enabled {
            return;
        }
        if let Some(open) = self.open {
            self.end_cpu(open);
        }
        self.open = Some(section);
        self.opened_at = Some(Instant::now());
        if let (true, Some(gpu), Some(encoder)) = (self.gpu_enabled, &mut self.gpu, encoder) {
            let slot = &mut gpu.slots[(self.frame % GPU_SLOTS as u64) as usize];
            if slot.pairs < GPU_PAIRS {
                slot.sections[slot.pairs as usize] = section;
                encoder.write_timestamp(&slot.queries, slot.pairs * 2);
            }
        }
    }

    /// Ends a section; does nothing if it is not the one open.
    pub fn end(&mut self, section: usize, encoder: Option<&mut wgpu::CommandEncoder>) {
        if !self.enabled || self.open != Some(section) {
            return;
        }
        self.end_cpu(section);
        if let (true, Some(gpu), Some(encoder)) = (self.gpu_enabled, &mut self.gpu, encoder) {
            let slot = &mut gpu.slots[(self.frame % GPU_SLOTS as u64) as usize];
            if slot.pairs < GPU_PAIRS {
                encoder.write_timestamp(&slot.queries, slot.pairs * 2 + 1);
                slot.pairs += 1;
            }
        }
    }

    fn end_cpu(&mut self, section: usize) {
        if let Some(at) = self.opened_at.take() {
            self.cpu[section] += at.elapsed().as_nanos() as u64;
        }
        self.open = None;
    }

    /// The section open now, if any.
    pub fn open_section(&self) -> Option<usize> {
        self.open
    }

    /// Counts a draw call of so many vertices.
    pub fn draw(&mut self, vertices: u64) {
        if self.enabled {
            self.counters[DRAW_CALLS] += 1;
            self.counters[DRAW_VERTICES] += vertices;
        }
    }

    /// Counts several draw calls at once, as one multi-draw issues them.
    pub fn draws(&mut self, calls: u64, vertices: u64) {
        if self.enabled {
            self.counters[DRAW_CALLS] += calls;
            self.counters[DRAW_VERTICES] += vertices;
        }
    }

    /// Counts bytes sent to the graphics card.
    pub fn upload(&mut self, bytes: u64) {
        if self.enabled {
            self.counters[UPLOAD_BYTES] += bytes;
        }
    }

    /// Before the frame's last commands are submitted: has the frame's timestamps copied to where they are read from.
    pub fn resolve_queries(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if !self.gpu_enabled {
            return;
        }
        if let Some(gpu) = &mut self.gpu {
            let slot = &mut gpu.slots[(self.frame % GPU_SLOTS as u64) as usize];
            if slot.pairs > 0 && slot.mapped.load(Ordering::Acquire) == MAP_NONE {
                let bytes = slot.pairs as u64 * 2 * 8;
                encoder.resolve_query_set(&slot.queries, 0..slot.pairs * 2, &slot.resolve, 0);
                encoder.copy_buffer_to_buffer(&slot.resolve, 0, &slot.readback, 0, bytes);
            } else {
                slot.pairs = 0;
            }
        }
    }

    /// Called at the very end of a frame, after its commands were submitted: files its record.
    pub fn end_frame(&mut self) {
        if !self.enabled {
            return;
        }
        if let Some(open) = self.open {
            self.end_cpu(open);
        }
        let now = Instant::now();
        let at = (self.frame % HISTORY as u64) as usize;
        let wall = match (self.last_frame_end, self.frame_start) {
            (Some(last), _) => now - last,
            (None, Some(start)) => now - start,
            (None, None) => Default::default(),
        };
        self.last_frame_end = Some(now);
        self.counters[CHUNKS_BUILT] += self.chunks.built.swap(0, Ordering::Relaxed);
        self.counters[CHUNK_BUILD_NANOS] += self.chunks.nanos.swap(0, Ordering::Relaxed);
        self.records[at] = Record {
            frame: self.frame,
            wall: wall.as_nanos() as u64,
            cpu: self.cpu,
            gpu: [0; SECTIONS],
            counters: self.counters,
            gpu_done: !self.gpu_enabled,
        };
        if self.gpu_enabled {
            let slot = (self.frame % GPU_SLOTS as u64) as usize;
            if let Some(gpu) = &mut self.gpu {
                let s = &mut gpu.slots[slot];
                s.pending = true;
                if s.pairs > 0 {
                    s.mapped.store(MAP_WAITING, Ordering::Release);
                    let mapped = s.mapped.clone();
                    s.readback.slice(..s.pairs as u64 * 16).map_async(wgpu::MapMode::Read, move |result| {
                        mapped.store(if result.is_ok() { MAP_READY } else { MAP_FAILED }, Ordering::Release);
                    });
                }
                let _ = gpu.device.poll(wgpu::PollType::Poll);
            }
            for s in 0..GPU_SLOTS {
                if s != slot && self.gpu.as_ref().is_some_and(|g| g.slots[s].pending) {
                    self.resolve(s, false);
                }
            }
        }
        self.frame += 1;
    }

    /// Forgets the time between frames, as after a pause, so the next frame's wall time counts only itself.
    pub fn restart_wall_clock(&mut self) {
        self.last_frame_end = None;
    }

    /// Reads a frame's timestamps back if the card has them (or waits for them), into that frame's record.
    fn resolve(&mut self, slot: usize, wait: bool) {
        let Some(gpu) = &mut self.gpu else { return };
        let s = &mut gpu.slots[slot];
        let mut state = s.mapped.load(Ordering::Acquire);
        if state == MAP_WAITING && wait {
            let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            state = s.mapped.load(Ordering::Acquire);
        }
        if state == MAP_WAITING {
            return;
        }
        let at = (s.frame % HISTORY as u64) as usize;
        let record = &mut self.records[at];
        if state == MAP_READY {
            if record.frame == s.frame {
                let bytes = s.pairs as u64 * 16;
                if let Ok(mapped) = s.readback.slice(..bytes).get_mapped_range() {
                    let stamps: &[u64] = bytemuck::cast_slice(&mapped);
                    for (i, pair) in stamps.chunks_exact(2).enumerate() {
                        let ticks = pair[1].saturating_sub(pair[0]);
                        record.gpu[s.sections[i]] += (ticks as f64 * gpu.period) as u64;
                    }
                }
            }
            s.readback.unmap();
        }
        if record.frame == s.frame {
            record.gpu_done = true;
        }
        s.mapped.store(MAP_NONE, Ordering::Release);
        s.pending = false;
    }

    // ------------------------------------------------------------------------------------------------ reading records

    fn record(&self, frame: u64) -> &Record {
        &self.records[(frame % HISTORY as u64) as usize]
    }

    /// Whether the record of a frame is still kept: no more than HISTORY frames back.
    pub fn has_record(&self, frame: u64) -> bool {
        frame < self.frame && self.record(frame).frame == frame
    }

    /// Whether the graphics card's times of a frame have come in (always, with GPU timing off).
    pub fn has_gpu_record(&self, frame: u64) -> bool {
        self.has_record(frame) && self.record(frame).gpu_done
    }

    /// The time from the end of the frame before to the end of this one, in nanoseconds.
    pub fn wall_nanos(&self, frame: u64) -> u64 {
        self.record(frame).wall
    }

    /// A section's time on the render thread in a frame, in nanoseconds.
    pub fn cpu_nanos(&self, frame: u64, section: usize) -> u64 {
        self.record(frame).cpu[section]
    }

    /// A section's time on the graphics card in a frame, in nanoseconds; 0 until it has come in.
    pub fn gpu_nanos(&self, frame: u64, section: usize) -> u64 {
        self.record(frame).gpu[section]
    }

    pub fn counter(&self, frame: u64, counter: usize) -> u64 {
        self.record(frame).counters[counter]
    }
}
