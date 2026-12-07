//! `client.renderer.terrain.TerrainBuffer`: the terrain on the graphics card. Pages of 32 MB, each a buffer of its own
//! that sections' vertices live in, in ranges a [`BufferArena`] hands out. Nothing is ever copied to make room, and no
//! one great buffer ever has to be made or moved. Making a page can stall the card, so pages are made when the grid is
//! ([`TerrainBuffer::reserve`]), as many as it is likely to need, and kept when they empty; one more is made only when
//! they are all full. Each layer has pages of its own, so a pass draws from as few pages as its layer needs.
//!
//! The draws: each pass writes one indirect command per section it draws, and the section's corner relative to the
//! camera with how far it has faded in, then draws them with one call a page (`RenderSystem::draw_terrain`). A pass
//! whose order does not matter (solid blocks, which the depth test sorts out, and the shadow map) is grouped by page,
//! in the order added within each; one whose order shows (water, blended over what is behind it) is drawn in its order
//! exactly, a call for each run of draws from one page.
//!
//! Java gave the command and offset buffers fresh storage for each pass. wgpu runs every buffer write of a frame
//! before the frame's draws, so here each pass of a frame writes after the last, from the start again each frame
//! ([`TerrainBuffer::begin_frame`]); the buffers grow when a frame needs more. For the same reason vertices are only
//! uploaded and freed between frames, before the frame's first terrain pass (`TerrainRenderer::update`), never between
//! two passes of one frame.
//!
//! A device without `INDIRECT_FIRST_INSTANCE` cannot pick each command's offset by its instance: there each section is
//! drawn with a call of its own, its offset bound where it is.

use super::buffer_arena::BufferArena;
use crate::gpu::pipelines::RenderSystem;
use crate::gpu::vertex_layout::{self, SectionOffset, Vertex};

/// Vertices a page holds: 32 MB of them. The most one section's layer can have (16³ blocks, six faces each) fits.
pub const PAGE_VERTICES: u64 = 1 << 20;
/// Bytes an indirect command takes: count, instance count, first index, base vertex, base instance.
const COMMAND_BYTES: u64 = 20;
/// Draws the command and offset buffers hold to begin with.
const FIRST_DRAWS: u64 = 4096;

/// A range's handle: its page in the high half, its first vertex in the page in the low.
pub type Handle = u64;

pub fn handle(page: usize, start: u64) -> Handle {
    (page as u64) << 32 | start
}

pub fn page_of(handle: Handle) -> usize {
    (handle >> 32) as usize
}

pub fn start_of(handle: Handle) -> u64 {
    handle & 0xFFFF_FFFF
}

/// A buffer of vertices for one layer, and the arena handing out its ranges.
struct Page {
    layer: usize,
    buffer: wgpu::Buffer,
    arena: BufferArena,
}

#[derive(Clone, Copy)]
struct Draw {
    page: u32,
    start: u32,
    count: u32,
    offset: SectionOffset,
}

#[derive(Clone, Copy)]
struct Batch {
    page: usize,
    /// The batch's first draw among those written this frame.
    first: u64,
    count: u32,
    vertices: u64,
}

/// See the module docs.
pub struct TerrainBuffer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// Whether each draw's offset can be picked by its instance (`INDIRECT_FIRST_INSTANCE`).
    multi_draw: bool,
    /// The pages, by number; a page let go leaves a gap that the next page made fills.
    pages: Vec<Option<Page>>,
    commands: wgpu::Buffer,
    offsets: wgpu::Buffer,
    /// Draws the command and offset buffers have room for, and how many the frame has written.
    capacity: u64,
    written: u64,
    /// The draws being written, as added.
    draws: Vec<Draw>,
    // What was last sent: commands and offsets in the order drawn, and the batches they make.
    command_bytes: Vec<u8>,
    offset_list: Vec<SectionOffset>,
    sent_draws: Vec<Draw>,
    batches: Vec<Batch>,
    sent: usize,
    max_quads: u32,
    pages_made: u64,
}

impl TerrainBuffer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let multi_draw = device.features().contains(wgpu::Features::INDIRECT_FIRST_INSTANCE);
        let (commands, offsets) = Self::draw_buffers(device, FIRST_DRAWS);
        Self {
            device: device.clone(),
            queue: queue.clone(),
            multi_draw,
            pages: Vec::new(),
            commands,
            offsets,
            capacity: FIRST_DRAWS,
            written: 0,
            draws: Vec::with_capacity(1024),
            command_bytes: Vec::new(),
            offset_list: Vec::new(),
            sent_draws: Vec::new(),
            batches: Vec::new(),
            sent: 0,
            max_quads: 0,
            pages_made: 0,
        }
    }

    /// Draws a section at a time even where the device could do better: for testing that way of drawing.
    pub fn set_multi_draw(&mut self, on: bool) {
        self.multi_draw = on && self.device.features().contains(wgpu::Features::INDIRECT_FIRST_INSTANCE);
    }

    pub fn multi_draw(&self) -> bool {
        self.multi_draw
    }

    fn draw_buffers(device: &wgpu::Device, draws: u64) -> (wgpu::Buffer, wgpu::Buffer) {
        let commands = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("terrain commands"),
            size: draws * COMMAND_BYTES,
            usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let offsets = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("terrain section offsets"),
            size: draws * vertex_layout::SECTION_OFFSET_STRIDE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        (commands, offsets)
    }

    /// Starts a frame: the frame before was submitted, so its commands and offsets may be written over.
    pub fn begin_frame(&mut self) {
        self.written = 0;
    }

    // ------------------------------------------------------------------------------------------------ ranges

    /// Puts vertices of a layer on the card, in a page of that layer's; returns the handle of where they went, for
    /// [`TerrainBuffer::free`] and the draws.
    pub fn upload(&mut self, layer: usize, vertices: &[Vertex]) -> Handle {
        let count = vertices.len() as u64;
        assert!(
            count > 0 && count <= PAGE_VERTICES,
            "cannot put {count} terrain vertices in a page of {PAGE_VERTICES}"
        );
        // The fullest page with room, so that the others empty out.
        let mut best = None;
        let mut best_free = u64::MAX;
        for (i, p) in self.pages.iter().enumerate() {
            if let Some(p) = p
                && p.layer == layer
                && p.arena.largest_free() >= count
            {
                let free = p.arena.capacity() - p.arena.used();
                if free < best_free {
                    best = Some(i);
                    best_free = free;
                }
            }
        }
        let best = best.unwrap_or_else(|| self.make_page(layer));
        let page = self.pages[best].as_mut().expect("a page with room");
        let start = page.arena.allocate(count).expect("room for the vertices in the page chosen");
        self.queue.write_buffer(&page.buffer, start * vertex_layout::STRIDE, bytemuck::cast_slice(vertices));
        self.max_quads = self.max_quads.max((count / 4) as u32);
        handle(best, start)
    }

    /// Gives back vertices uploaded earlier; their page stays, empty or not, for what comes next.
    pub fn free(&mut self, handle: Handle, count: u32) {
        let page = self.pages[page_of(handle)].as_mut().expect("the page of a range taken");
        page.arena.free(start_of(handle), count as u64);
    }

    /// Makes a layer's pages enough for this many vertices, now, and lets go of empty ones beyond that: when a grid is
    /// made, where a pause is no surprise, rather than while the world is being drawn.
    pub fn reserve(&mut self, layer: usize, vertices: u64) {
        let wanted = vertices.div_ceil(PAGE_VERTICES).max(1) as usize;
        let mut have = self.pages.iter().flatten().filter(|p| p.layer == layer).count();
        for slot in &mut self.pages {
            if have <= wanted {
                break;
            }
            if slot.as_ref().is_some_and(|p| p.layer == layer && p.arena.used() == 0) {
                *slot = None;
                have -= 1;
            }
        }
        while have < wanted {
            self.make_page(layer);
            have += 1;
        }
    }

    fn make_page(&mut self, layer: usize) -> usize {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("terrain page"),
            size: PAGE_VERTICES * vertex_layout::STRIDE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let page = Page { layer, buffer, arena: BufferArena::new(PAGE_VERTICES) };
        self.pages_made += 1;
        match self.pages.iter().position(Option::is_none) {
            Some(slot) => {
                self.pages[slot] = Some(page);
                slot
            }
            None => {
                self.pages.push(Some(page));
                self.pages.len() - 1
            }
        }
    }

    // ------------------------------------------------------------------------------------------------ draws

    /// Starts writing a pass's draws.
    pub fn begin_draws(&mut self) {
        self.draws.clear();
    }

    /// Adds a draw of vertices uploaded earlier (by their handle), at the given offset from the camera, faded in as
    /// far as `fade` says (1 for all the way).
    pub fn add_draw(&mut self, handle: Handle, count: u32, x: f32, y: f32, z: f32, fade: f32) {
        self.draws.push(Draw {
            page: page_of(handle) as u32,
            start: start_of(handle) as u32,
            count,
            offset: SectionOffset { corner: [x, y, z], fade },
        });
    }

    /// Sends the pass's draws to the card: in the order added (`ordered`), a call for each run of draws from one
    /// page, or grouped by page, in the order added within each. Returns how many there are.
    pub fn send_draws(&mut self, ordered: bool) -> usize {
        self.batches.clear();
        self.sent_draws.clear();
        let n = self.draws.len();
        self.sent = n;
        if n == 0 {
            return 0;
        }
        if ordered {
            for i in 0..n {
                let page = self.draws[i].page as usize;
                if self.batches.last().is_none_or(|b| b.page != page) {
                    self.batches.push(Batch { page, first: i as u64, count: 0, vertices: 0 });
                }
                self.sent_draws.push(self.draws[i]);
                let b = self.batches.last_mut().expect("a batch");
                b.count += 1;
                b.vertices += self.draws[i].count as u64;
            }
        } else {
            // Each page's draws together, the pages in order: counted, then each put in its page's next place.
            let pages = self.pages.len();
            let mut next = vec![0usize; pages];
            let mut batch_of = vec![0usize; pages];
            for d in &self.draws {
                next[d.page as usize] += 1;
            }
            let mut first = 0;
            for p in 0..pages {
                let count = next[p];
                next[p] = first;
                if count > 0 {
                    batch_of[p] = self.batches.len();
                    self.batches.push(Batch { page: p, first: first as u64, count: 0, vertices: 0 });
                    first += count;
                }
            }
            self.sent_draws.resize(n, self.draws[0]);
            for d in &self.draws {
                let p = d.page as usize;
                self.sent_draws[next[p]] = *d;
                next[p] += 1;
                let b = &mut self.batches[batch_of[p]];
                b.count += 1;
                b.vertices += d.count as u64;
            }
        }

        // Room in this frame's command and offset buffers, after what its passes before wrote.
        if self.written + n as u64 > self.capacity {
            let mut capacity = self.capacity * 2;
            while capacity < n as u64 {
                capacity *= 2;
            }
            // Passes before keep the old buffers, which their draws hold on to.
            let (commands, offsets) = Self::draw_buffers(&self.device, capacity);
            self.commands = commands;
            self.offsets = offsets;
            self.capacity = capacity;
            self.written = 0;
        }
        let base = self.written;
        for b in &mut self.batches {
            b.first += base;
        }
        self.offset_list.clear();
        self.offset_list.extend(self.sent_draws.iter().map(|d| d.offset));
        self.queue.write_buffer(
            &self.offsets,
            base * vertex_layout::SECTION_OFFSET_STRIDE,
            bytemuck::cast_slice(&self.offset_list),
        );
        if self.multi_draw {
            self.command_bytes.clear();
            for (slot, d) in self.sent_draws.iter().enumerate() {
                // Each draw's instance is its place, which picks its offset.
                for word in [d.count / 4 * 6, 1, 0, d.start, (base + slot as u64) as u32] {
                    self.command_bytes.extend_from_slice(&word.to_le_bytes());
                }
            }
            self.queue.write_buffer(&self.commands, base * COMMAND_BYTES, &self.command_bytes);
        }
        self.written += n as u64;
        n
    }

    /// Draws what was last sent, with the current state of the render system.
    pub fn draw(&self, rs: &mut RenderSystem) {
        for b in &self.batches {
            let Some(Some(page)) = self.pages.get(b.page) else {
                // Let go since it was sent: nothing of it is left to draw.
                continue;
            };
            if self.multi_draw {
                rs.draw_terrain(
                    &page.buffer,
                    &self.offsets,
                    &self.commands,
                    b.first * COMMAND_BYTES,
                    b.count,
                    b.vertices,
                    self.max_quads,
                );
            } else {
                let first = b.first - (self.written - self.sent as u64);
                for (i, d) in self.sent_draws[first as usize..first as usize + b.count as usize].iter().enumerate() {
                    let at = (b.first + i as u64) * vertex_layout::SECTION_OFFSET_STRIDE;
                    rs.draw_terrain_section(&page.buffer, &self.offsets, at, d.start, d.count);
                }
            }
        }
    }

    // ------------------------------------------------------------------------------------------------ for the debug screen and tests

    /// How many draws were last sent.
    pub fn draws(&self) -> usize {
        self.sent
    }

    /// How many calls drawing what was last sent takes.
    pub fn batches(&self) -> usize {
        if self.multi_draw { self.batches.len() } else { self.sent }
    }

    pub fn pages(&self) -> usize {
        self.pages.iter().flatten().count()
    }

    pub fn pages_made(&self) -> u64 {
        self.pages_made
    }

    /// Bytes the pages take on the card.
    pub fn page_bytes(&self) -> u64 {
        self.pages() as u64 * PAGE_VERTICES * vertex_layout::STRIDE
    }

    pub fn used_vertices(&self) -> u64 {
        self.pages.iter().flatten().map(|p| p.arena.used()).sum()
    }

    pub fn ranges(&self) -> u32 {
        self.pages.iter().flatten().map(|p| p.arena.ranges()).sum()
    }

    pub fn free_ranges(&self) -> usize {
        self.pages.iter().flatten().map(|p| p.arena.free_ranges()).sum()
    }

    /// Checks every page's arena; panics if one is inconsistent.
    pub fn verify(&self) {
        for p in self.pages.iter().flatten() {
            p.arena.verify();
        }
    }
}
