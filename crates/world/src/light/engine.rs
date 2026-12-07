//! The light engine (Java: `LightUpdate.update` and `Level.updateLights`, redesigned; RESEARCH.md 5.3, E2): breadth-
//! first sky and block light over the loaded chunks, in place of b1.7.3's box relighting.
//!
//! # What it keeps of b1.7.3
//!
//! - **The rule.** Light converges to the one fixed point of `LightUpdate`'s rule ([`super::rules`]), which is what
//!   b1.7.3 converges to wherever it converges at all.
//! - **The timing.** Nothing moves until [`Level::update_lights`](crate::level::Level::update_lights), where b1.7.3
//!   drained its queue. Until then the light is what the chunk code wrote itself (`recalcHeight`'s columns of sky
//!   light, a new chunk's `recalcHeightmap`), as in b1.7.3, so whatever reads light between an edit and the next
//!   `update_lights` reads what b1.7.3 read.
//! - **The requests.** The chunk code asks for boxes with `update_light` in Java's order, and the level drops them where
//!   Java did (the middle column not loaded; sky light under a ceiling). The boxes are queued with Java's joining, so
//!   the pending count is Java's.
//!
//! # How it works
//!
//! Between runs the light satisfies the rule everywhere the chunk code has not touched. A run gathers what may have
//! broken it, then repairs it:
//!
//! 1. **New chunks** that are not lit yet ([`LightState::Unlit`]) are lit on their own ([`super::chunk_light`]).
//! 2. **Raw writes**: where `recalcHeight` wrote sky light directly, the old value may have lit neighbours. A place
//!    whose light went down starts a removal from its old value; one whose light went up starts an increase.
//! 3. **Boxes**: each place in a requested box is checked against the rule. Too bright starts a removal from its
//!    present value; too dark is raised and starts an increase. Block changes come in as one-block boxes, height
//!    changes as columns, faced lights turning as 3 × 3 × 3 boxes, as b1.7.3 asked for them.
//! 4. **Borders**: where a chunk came in beside loaded ones, light crosses each shared face. A chunk lit on its own
//!    was lit as if nothing were round it, so light can only go up on either side, and each pair of places facing
//!    each other is compared. A chunk that was joined before (saved light read back) is checked against the rule on
//!    both sides, since either side may hold light the other no longer gives.
//! 5. **Removal**, breadth first: each removed place is set dark, and each neighbour no brighter than the removed light
//!    could have made it is removed in turn; a brighter neighbour lit itself some other way and will light the hole.
//! 6. **Increase**, brightest first (a bucket per level): from the places that lit themselves, the removed places'
//!    own light, and the raised places, each neighbour takes the light less its attenuation if that is more.
//!
//! Light reaches at most 15 blocks, so a run touches the chunks round the changes only. The queues are kept between
//! runs, so a run in the steady state does not allocate. The sections whose light changed (and those beside a change
//! on a section's edge, whose faces and smooth lighting read it) are reported, so the level can tell its listeners.

use super::LightLayer;
use super::b173::LightMode;
use super::chunk_light::{ChunkLightScratch, LightState, light_chunk};
use super::light_update::{LightQueue, LightUpdate};
use super::rules::{FACE_OFFSETS, LightView, opposite, rule_value, rules};
use crate::chunk::{ChunkMap, LevelChunk};

/// More boxes than this waiting, and b1.7.3 threw them all away ("More than 1000000 updates, aborting lighting
/// updates").
pub const MAX_PENDING: usize = 1_000_000;

/// A place in a queue, with a light level.
#[derive(Copy, Clone, Debug)]
struct Node {
    x: i32,
    z: i32,
    y: u8,
    level: u8,
}

impl Node {
    #[inline]
    fn new(x: i32, y: i32, z: i32, level: i32) -> Self {
        Node { x, z, y: y as u8, level: level as u8 }
    }
}

/// A sky light value `recalcHeight` wrote directly.
#[derive(Copy, Clone, Debug)]
struct RawWrite {
    x: i32,
    y: i32,
    z: i32,
    old: u8,
}

/// A chunk to light on its own if it is not lit, and to join to its neighbours.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Inserted {
    x: i32,
    z: i32,
    /// Check both sides of its borders against the rule, rather than only letting light cross.
    full: bool,
}

/// What a run did, for tests and measurements.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct LightStats {
    /// Chunks lit on their own.
    pub chunks_lit: u32,
    /// Places checked against the rule (boxes and borders).
    pub checked: u64,
    /// Places whose light was taken away.
    pub removed: u64,
    /// Places whose light went up.
    pub raised: u64,
}

/// See the module docs. One per level.
///
/// In [`LightMode::B173`] (exact runs) it only holds the queue, for b1.7.3's drain ([`super::b173`]): chunks coming in,
/// `recalcHeightmap` and `recalcHeight`'s sky writes are what b1.7.3 made of them and no more, and [`LightEngine::run`]
/// is not called.
#[derive(Default)]
pub struct LightEngine {
    mode: LightMode,
    /// `Level.maxRecurse`: how deep b1.7.3's drain is in itself.
    pub(super) max_recurse: i32,
    queue: LightQueue,
    raw_writes: Vec<RawWrite>,
    inserted: Vec<Inserted>,
    lit: Vec<(i32, i32)>,
    boxes: Vec<LightUpdate>,
    removal: Vec<Node>,
    removed: Vec<Node>,
    joins: Vec<Node>,
    increase: [Vec<Node>; 16],
    dirty: Vec<(i32, i32, i32)>,
    chunk_scratch: Option<Box<ChunkLightScratch>>,
    /// What the last run did.
    pub stats: LightStats,
}

impl LightEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// An engine that keeps the light `mode` says.
    pub fn with_mode(mode: LightMode) -> Self {
        LightEngine { mode, ..Self::default() }
    }

    /// Which light this engine keeps.
    pub fn mode(&self) -> LightMode {
        self.mode
    }

    /// Takes the last box off the queue, as b1.7.3's drain took them.
    pub(crate) fn pop_request(&mut self) -> Option<LightUpdate> {
        self.queue.pop()
    }

    /// Queues a box the level accepted (`Level.updateLight` after its checks), joined into one of the last five as
    /// b1.7.3 joined it. Past [`MAX_PENDING`] boxes the queue is emptied, as b1.7.3 emptied it.
    pub fn request(&mut self, update: LightUpdate) {
        self.queue.push(update);
        if self.queue.len() > MAX_PENDING {
            tracing::warn!("more than {MAX_PENDING} light updates waiting; dropping them, as b1.7.3 did");
            self.queue.clear();
        }
    }

    /// `getPendingLightUpdates`: the boxes queued, joined as Java joined them.
    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// Whether a run has anything to do.
    pub fn has_work(&self) -> bool {
        !self.queue.is_empty() || !self.raw_writes.is_empty() || !self.inserted.is_empty()
    }

    /// The chunk at `(cx, cz)` came into the level: at the next run, light it on its own if it is
    /// [`LightState::Unlit`], and join it to its neighbours (fully if it was [`LightState::Joined`]). Nothing in
    /// [`LightMode::B173`]: b1.7.3 neither lit a new chunk nor joined it.
    pub fn chunk_inserted(&mut self, chunk: &LevelChunk) {
        if self.mode == LightMode::B173 {
            return;
        }
        let full = chunk.light_state == LightState::Joined;
        self.inserted.push(Inserted { x: chunk.x, z: chunk.z, full });
    }

    /// The loaded chunk's light was rewritten wholesale (`recalcHeightmap` on a chunk in the level): light it again
    /// on its own at the next run, then check both sides of its borders. Nothing in [`LightMode::B173`].
    pub fn chunk_relit(&mut self, chunk: &mut LevelChunk) {
        if self.mode == LightMode::B173 {
            return;
        }
        chunk.light_state = LightState::Unlit;
        self.inserted.push(Inserted { x: chunk.x, z: chunk.z, full: true });
    }

    /// Writes sky light directly into a loaded chunk, as `recalcHeight` does, remembering the old value so the next
    /// run can take back what it lit. `x` and `z` are chunk-local. In [`LightMode::B173`] it only writes, as Java did.
    pub fn set_sky_raw(&mut self, chunk: &mut LevelChunk, x: i32, y: i32, z: i32, value: i32) {
        let old = chunk.get_brightness(LightLayer::Sky, x, y, z);
        chunk.set_brightness_raw(LightLayer::Sky, x, y, z, value);
        if old != value & 15 && chunk.light_state != LightState::Unlit && self.mode == LightMode::Engine {
            self.raw_writes.push(RawWrite { x: chunk.x * 16 + x, y, z: chunk.z * 16 + z, old: old as u8 });
        }
    }

    /// The sections whose light the last run changed, or that read light from a changed place on their edge, as
    /// section positions `(x, y, z)`, each once.
    pub fn changed_sections(&self) -> &[(i32, i32, i32)] {
        &self.dirty
    }

    /// Works through everything queued since the last run (see the module docs). Under a ceiling only block light
    /// moves, as in b1.7.3.
    pub fn run(&mut self, chunks: &mut ChunkMap<Box<LevelChunk>>, has_ceiling: bool) {
        self.stats = LightStats::default();
        self.dirty.clear();
        if !self.has_work() {
            return;
        }
        let mut boxes = std::mem::take(&mut self.boxes);
        self.queue.swap_out(&mut boxes);
        let mut inserted = std::mem::take(&mut self.inserted);
        inserted.sort_unstable();
        // One entry per chunk, full if any asked for it (`full` sorts after `!full`).
        inserted.reverse();
        inserted.dedup_by_key(|i| (i.x, i.z));

        // 1. New chunks.
        self.lit.clear();
        for i in &inserted {
            if let Some(chunk) = chunks.get_mut(i.x, i.z) {
                if chunk.light_state == LightState::Unlit {
                    let scratch = self.chunk_scratch.get_or_insert_with(|| Box::new(ChunkLightScratch::new()));
                    light_chunk(chunk, has_ceiling, scratch);
                    chunk.unsaved = true;
                    self.lit.push((i.x, i.z));
                    self.stats.chunks_lit += 1;
                    for sy in 0..8 {
                        self.dirty.push((i.x, sy, i.z));
                    }
                }
            }
        }
        self.lit.sort_unstable();
        if has_ceiling {
            // Sky light never moves under a ceiling, so what `recalcHeight` wrote there stays as it is.
            self.raw_writes.clear();
        }

        let layers: &[LightLayer] =
            if has_ceiling { &[LightLayer::Block] } else { &[LightLayer::Sky, LightLayer::Block] };
        for &layer in layers {
            let sky = layer == LightLayer::Sky;
            let mut pass = Pass { engine: self, world: World { chunks }, sky };

            // 2. Raw writes. Those in a chunk lit just now were written over.
            if sky {
                let writes = std::mem::take(&mut pass.engine.raw_writes);
                for w in &writes {
                    if !pass.world.loaded(w.x, w.z) || pass.engine.lit.binary_search(&(w.x >> 4, w.z >> 4)).is_ok() {
                        continue;
                    }
                    let (now, old) = (pass.world.light(true, w.x, w.y, w.z), w.old as i32);
                    if old > now {
                        pass.remove_from(w.x, w.y, w.z, old);
                    } else if now > old {
                        pass.push_increase(w.x, w.y, w.z, now);
                    }
                }
                pass.engine.raw_writes = writes;
                pass.engine.raw_writes.clear();
            }

            // 3. Boxes.
            for b in boxes.iter().filter(|b| b.layer == layer) {
                let (y0, y1) = (b.y0.max(0), b.y1.min(127));
                for x in b.x0..=b.x1 {
                    for z in b.z0..=b.z1 {
                        if !pass.world.loaded(x, z) {
                            continue;
                        }
                        for y in y0..=y1 {
                            pass.check(x, y, z);
                        }
                    }
                }
            }

            // 4. Borders, each shared face once.
            for (n, i) in inserted.iter().enumerate() {
                if !pass.world.chunks.contains(i.x, i.z) {
                    continue;
                }
                for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (nx, nz) = (i.x + dx, i.z + dz);
                    if !pass.world.chunks.contains(nx, nz) {
                        continue;
                    }
                    // `inserted` is sorted by position, highest first.
                    let other = inserted.binary_search_by(|o| (nx, nz).cmp(&(o.x, o.z))).ok();
                    if other.is_some_and(|o| o < n) {
                        continue;
                    }
                    let full = i.full || other.is_some_and(|o| inserted[o].full);
                    pass.join_face(i.x, i.z, dx, dz, full);
                }
            }

            // 5. Removal, then each removed place's own light, then 6. the increase.
            pass.run_removal();
            pass.reseed_removed();
            pass.run_increase();
        }

        for i in &inserted {
            if let Some(chunk) = chunks.get_mut(i.x, i.z) {
                chunk.light_state = LightState::Joined;
            }
        }
        self.inserted = inserted;
        self.inserted.clear();
        self.boxes = boxes;
        self.boxes.clear();
        self.dirty.sort_unstable();
        self.dirty.dedup();
    }
}

/// The loaded chunks as the engine reads and writes them.
struct World<'a> {
    chunks: &'a mut ChunkMap<Box<LevelChunk>>,
}

impl World<'_> {
    #[inline]
    fn chunk(&self, x: i32, z: i32) -> Option<&LevelChunk> {
        self.chunks.get(x >> 4, z >> 4).map(|c| &**c)
    }

    #[inline]
    fn chunk_mut(&mut self, x: i32, z: i32) -> Option<&mut LevelChunk> {
        self.chunks.get_mut(x >> 4, z >> 4).map(|c| &mut **c)
    }
}

impl LightView for World<'_> {
    #[inline]
    fn loaded(&self, x: i32, z: i32) -> bool {
        self.chunks.contains(x >> 4, z >> 4)
    }

    #[inline]
    fn tile(&self, x: i32, y: i32, z: i32) -> i32 {
        self.chunk(x, z).map_or(0, |c| c.get_tile(x & 15, y, z & 15))
    }

    #[inline]
    fn data(&self, x: i32, y: i32, z: i32) -> i32 {
        self.chunk(x, z).map_or(0, |c| c.get_data(x & 15, y, z & 15))
    }

    #[inline]
    fn light(&self, sky: bool, x: i32, y: i32, z: i32) -> i32 {
        let layer = if sky { LightLayer::Sky } else { LightLayer::Block };
        self.chunk(x, z).map_or(0, |c| c.get_brightness(layer, x & 15, y, z & 15))
    }

    #[inline]
    fn sky_lit(&self, x: i32, y: i32, z: i32) -> bool {
        self.chunk(x, z).is_some_and(|c| c.is_sky_lit(x & 15, y, z & 15))
    }
}

/// One layer's repair within a run.
struct Pass<'e, 'w> {
    engine: &'e mut LightEngine,
    world: World<'w>,
    sky: bool,
}

impl Pass<'_, '_> {
    #[inline]
    fn layer(&self) -> LightLayer {
        if self.sky { LightLayer::Sky } else { LightLayer::Block }
    }

    /// Writes light at a loaded place, marking the chunk unsaved and the sections that read the place changed.
    #[inline]
    fn set(&mut self, x: i32, y: i32, z: i32, value: i32) {
        let layer = self.layer();
        if let Some(chunk) = self.world.chunk_mut(x, z) {
            chunk.set_brightness_raw(layer, x & 15, y, z & 15, value);
            chunk.unsaved = true;
            self.mark_dirty(x, y, z);
        }
    }

    /// Notes the sections a light change at `(x, y, z)` shows in: its own, and those across any section edge it is
    /// on (faces and smooth lighting read light one block away, diagonals included).
    #[inline]
    fn mark_dirty(&mut self, x: i32, y: i32, z: i32) {
        let dirty = &mut self.engine.dirty;
        let inner = |v: i32| (1..15).contains(&(v & 15));
        if inner(x) && inner(y) && inner(z) {
            let section = (x >> 4, y >> 4, z >> 4);
            if dirty.last() != Some(&section) {
                dirty.push(section);
            }
        } else {
            for sx in (x - 1) >> 4..=(x + 1) >> 4 {
                for sy in (y - 1).max(0) >> 4..=(y + 1).min(127) >> 4 {
                    for sz in (z - 1) >> 4..=(z + 1) >> 4 {
                        if dirty.last() != Some(&(sx, sy, sz)) {
                            dirty.push((sx, sy, sz));
                        }
                    }
                }
            }
        }
        if dirty.len() >= 1 << 14 {
            dirty.sort_unstable();
            dirty.dedup();
        }
    }

    #[inline]
    fn push_increase(&mut self, x: i32, y: i32, z: i32, level: i32) {
        if level > 1 {
            self.engine.increase[level as usize].push(Node::new(x, y, z, level));
        }
    }

    /// Takes the light at a place away, as if it had been `old`: it goes dark now and its own light comes back after
    /// the removal.
    fn remove_from(&mut self, x: i32, y: i32, z: i32, old: i32) {
        self.set(x, y, z, 0);
        let node = Node::new(x, y, z, old);
        self.engine.removal.push(node);
        self.engine.removed.push(node);
        self.engine.stats.removed += 1;
    }

    /// Checks a loaded place against the rule.
    fn check(&mut self, x: i32, y: i32, z: i32) {
        self.engine.stats.checked += 1;
        let now = self.world.light(self.sky, x, y, z);
        let want = rule_value(&self.world, self.sky, x, y, z);
        if want > now {
            self.set(x, y, z, want);
            self.engine.stats.raised += 1;
            self.push_increase(x, y, z, want);
        } else if want < now {
            self.remove_from(x, y, z, now);
        }
    }

    /// Joins the chunk at `(cx, cz)` to its neighbour across the face towards `(dx, dz)`: every place on either side
    /// checked against the rule if `full`, else light let across where it raises the place it comes into.
    fn join_face(&mut self, cx: i32, cz: i32, dx: i32, dz: i32, full: bool) {
        // Place `i` along the face on this chunk's side, and the place facing it on the neighbour's.
        let pair = |i: i32| {
            let (ax, az) = match (dx, dz) {
                (-1, 0) => (cx * 16, cz * 16 + i),
                (1, 0) => (cx * 16 + 15, cz * 16 + i),
                (0, -1) => (cx * 16 + i, cz * 16),
                _ => (cx * 16 + i, cz * 16 + 15),
            };
            (ax, az, ax + dx, az + dz)
        };
        if full {
            for i in 0..16 {
                let (ax, az, bx, bz) = pair(i);
                for y in 0..128 {
                    self.check(ax, y, az);
                    self.check(bx, y, bz);
                }
            }
            return;
        }
        // The pairs are compared reading the two chunks directly, and the raises gathered (a level of 0 asks for a
        // check against the rule, for a place beside a faced light), then made.
        let r = rules();
        let (layer, sky) = (self.layer(), self.sky);
        let (Some(a), Some(b)) = (self.world.chunks.get(cx, cz), self.world.chunks.get(cx + dx, cz + dz)) else {
            return;
        };
        let joins = &mut self.engine.joins;
        joins.clear();
        for i in 0..16 {
            let (ax, az, bx, bz) = pair(i);
            let (alx, alz, blx, blz) = (ax & 15, az & 15, bx & 15, bz & 15);
            for y in 0..128 {
                let ta = a.get_tile(alx, y, alz) as usize & 255;
                let tb = b.get_tile(blx, y, blz) as usize & 255;
                let la = a.get_brightness(layer, alx, y, alz);
                let lb = b.get_brightness(layer, blx, y, blz);
                if !sky && r.faced[ta] {
                    joins.push(Node::new(bx, y, bz, 0));
                }
                if !sky && r.faced[tb] {
                    joins.push(Node::new(ax, y, az, 0));
                }
                let into_b = la - r.attenuation[tb] as i32;
                if !r.opaque[tb] && into_b > lb {
                    joins.push(Node::new(bx, y, bz, into_b));
                }
                let into_a = lb - r.attenuation[ta] as i32;
                if !r.opaque[ta] && into_a > la {
                    joins.push(Node::new(ax, y, az, into_a));
                }
            }
        }
        let joins = std::mem::take(&mut self.engine.joins);
        for node in &joins {
            let (x, y, z, level) = (node.x, node.y as i32, node.z, node.level as i32);
            if level == 0 {
                self.check(x, y, z);
            } else if level > self.world.light(sky, x, y, z) {
                self.set(x, y, z, level);
                self.engine.stats.raised += 1;
                self.push_increase(x, y, z, level);
            }
        }
        self.engine.joins = joins;
    }

    /// A place's own light: 15 at or above its column's height for sky light; for block light its emission, or the
    /// glow of a faced light beside it less its attenuation.
    fn own_light(&self, x: i32, y: i32, z: i32) -> i32 {
        let r = rules();
        if self.sky {
            return if self.world.sky_lit(x, y, z) { 15 } else { 0 };
        }
        let tile = self.world.tile(x, y, z);
        if r.dark_block(tile) {
            return 0;
        }
        let mut own = r.own_emission[tile as usize & 255] as i32;
        let attenuation = r.attenuation[tile as usize & 255] as i32;
        for (face, (dx, dy, dz)) in FACE_OFFSETS.into_iter().enumerate() {
            let (nx, ny, nz) = (x + dx, y + dy, z + dz);
            if !(0..128).contains(&ny) || !self.world.loaded(nx, nz) {
                continue;
            }
            let t = self.world.tile(nx, ny, nz);
            if r.faced[t as usize & 255] {
                own = own.max(r.glow(t, self.world.data(nx, ny, nz), opposite(face)) - attenuation);
            }
        }
        own
    }

    fn run_removal(&mut self) {
        let r = rules();
        let layer = self.layer();
        while let Some(node) = self.engine.removal.pop() {
            let (x, y, z, level) = (node.x, node.y as i32, node.z, node.level as i32);
            for (dx, dy, dz) in FACE_OFFSETS {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if !(0..128).contains(&ny) {
                    continue;
                }
                let Some(chunk) = self.world.chunk(nx, nz) else { continue };
                let light = chunk.get_brightness(layer, nx & 15, ny, nz & 15);
                if light == 0 {
                    continue;
                }
                let tile = chunk.get_tile(nx & 15, ny, nz & 15);
                if light <= level - r.attenuation[tile as usize & 255] as i32 {
                    self.remove_from(nx, ny, nz, light);
                } else {
                    self.push_increase(nx, ny, nz, light);
                }
            }
        }
    }

    fn reseed_removed(&mut self) {
        let removed = std::mem::take(&mut self.engine.removed);
        for node in &removed {
            let (x, y, z) = (node.x, node.y as i32, node.z);
            let own = self.own_light(x, y, z);
            if own > self.world.light(self.sky, x, y, z) {
                self.set(x, y, z, own);
                self.push_increase(x, y, z, own);
            }
        }
        self.engine.removed = removed;
        self.engine.removed.clear();
    }

    fn run_increase(&mut self) {
        let r = rules();
        let layer = self.layer();
        for level in (2..16).rev() {
            while let Some(node) = self.engine.increase[level].pop() {
                let (x, y, z) = (node.x, node.y as i32, node.z);
                if self.world.light(self.sky, x, y, z) != level as i32 {
                    continue;
                }
                for (dx, dy, dz) in FACE_OFFSETS {
                    let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                    if !(0..128).contains(&ny) {
                        continue;
                    }
                    let Some(chunk) = self.world.chunk(nx, nz) else { continue };
                    let tile = chunk.get_tile(nx & 15, ny, nz & 15) as usize & 255;
                    if r.opaque[tile] {
                        continue;
                    }
                    let candidate = level as i32 - r.attenuation[tile] as i32;
                    if candidate > chunk.get_brightness(layer, nx & 15, ny, nz & 15) {
                        self.set(nx, ny, nz, candidate);
                        self.engine.stats.raised += 1;
                        self.push_increase(nx, ny, nz, candidate);
                    }
                }
            }
        }
    }
}
