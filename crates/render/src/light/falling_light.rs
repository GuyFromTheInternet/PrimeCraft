//! The light round the falling blocks (sand, gravel) (Java: `client.renderer.FallingLight`), worked out each frame as
//! the game's light engine would have it with every falling block a block where it is drawn, so that the world round
//! them is lit as round blocks there, every step of the way down: sky light and block light, the moving lights (see
//! [`super::LightVolume`]) and the shade of the corners round them.
//!
//! A falling block is mostly in two places at once, the place its bottom is in and the one above. Its light is the
//! light with it in the lower place and with it in the upper, blended by how much of it is in each: as it falls, the
//! light it leaves goes smoothly from place to place, and wherever it is, it is the light of a block in one place or
//! the other. Falling blocks near enough to each other to shade the same places are worked out together: the blend is
//! over the light with each in its upper place while the share of it there is more than a mark and in its lower place
//! after, as the mark goes from 0 to 1, so each moves over by itself as it falls.
//!
//! With the falling blocks put in places, the light is worked out as the light engine works it out when blocks are put
//! down (b1.7.3's `LightUpdate`): the sky light no longer comes straight down the columns under them, the light that
//! came to any place through them is taken away, and the places it was taken from are lit again from round them.
//!
//! The arrays are the Java's, grown the same way, and the table of places hashes as the Java's did, so that every
//! place is looked at in the same order and the same number of them fit.

use super::light_volume::{self, HEIGHT};
use pc_core::java::round_f32;
use pc_core::mth;
use pc_world::block::blocks;
use pc_world::entity::EntityKind;
use pc_world::level::Level;
use pc_world::light::{LightLayer, light_color};

const CLOSED: i32 = 15;
/// How far apart falling blocks may be, along x or z, and still be worked out together.
const CLUSTER_REACH: i32 = 32;
/// The most falling blocks worked out in a frame, the nearest the camera.
const MAX_BLOCKS: usize = 256;
/// The most marks a cluster's blend is worked out at: beyond, shares are taken to sixteenths.
const MAX_MARKS: usize = 16;
/// The most places a falling block's light may be taken away from, in each light.
const MAX_REGION: usize = 1 << 15;
/// The most places looked at in a frame.
const MAX_PLACES: usize = 1 << 18;
const SIDE_X: [i32; 6] = [-1, 1, 0, 0, 0, 0];
const SIDE_Y: [i32; 6] = [0, 0, -1, 1, 0, 0];
const SIDE_Z: [i32; 6] = [0, 0, 0, 0, -1, 1];
/// The face of the neighbour on each side that looks back this way, as `LightUpdate` numbers faces.
const FACING_BACK: [i32; 6] = [5, 4, 1, 0, 3, 2];

/// See the module documentation.
#[derive(Debug)]
pub struct FallingLight {
    sky: bool,

    // The falling blocks this frame: the lower of the two places each is in, how much of it is in the upper one, and
    // the cluster it is worked out in.
    block_count: usize,
    block_x: Vec<i32>,
    block_y: Vec<i32>,
    block_z: Vec<i32>,
    block_share: Vec<f32>,
    block_distance: Vec<f64>,
    block_cluster: Vec<i32>,
    members: Vec<usize>,
    marks: Vec<f32>,

    // The places looked at this frame: a table of their indexes by their cell in the light volume, and for each its
    // place in the world, its block, what that takes of the light (LightVolume.COST), the block light it gives off by
    // itself, whether the sky light comes straight down to it, and the world's sky light and block light in it.
    table: Vec<i32>,
    count: usize,
    keys: Vec<i32>,
    xs: Vec<i32>,
    ys: Vec<i32>,
    zs: Vec<i32>,
    tiles: Vec<i32>,
    costs: Vec<i8>,
    emits: Vec<i8>,
    sky_lit: Vec<bool>,
    world_sky: Vec<i8>,
    world_block: Vec<i8>,

    // Each blend's: the places the falling blocks are in, those under them the sky no longer comes straight down to,
    // the places whose light was taken away and given back in each light and the light they have again, and which
    // were added to their cluster's sums.
    blend: i32,
    closed_at: Vec<i32>,
    unlit_at: Vec<i32>,
    sky_at: Vec<i32>,
    block_at: Vec<i32>,
    counted_at: Vec<i32>,
    sky_light: Vec<i8>,
    block_light: Vec<i8>,
    closed: Vec<usize>,
    sky_region: Vec<usize>,
    block_region: Vec<usize>,
    bucket: [Vec<usize>; 16],

    // Each cluster's sums over its blends, for each place in any of them: the weight of the blends it was in, of
    // those it was open in, and its sky light and block light times weight.
    cluster: i32,
    cluster_at: Vec<i32>,
    seen: Vec<f32>,
    open: Vec<f32>,
    sum_sky: Vec<f32>,
    sum_block: Vec<f32>,
    cluster_places: Vec<usize>,

    // This frame's light, for each place the falling blocks change it in: how much less sky light and block light it
    // has, the share of it they leave open taken in (for the shaders, which blend it with the places round it), how
    // much less the part they leave open has (for the falling blocks themselves) and how much of it they fill.
    frame: i32,
    result_at: Vec<i32>,
    drop_sky: Vec<f32>,
    drop_block: Vec<f32>,
    dim_sky: Vec<f32>,
    dim_block: Vec<f32>,
    fill: Vec<f32>,
    results: Vec<usize>,
    last_result_count: usize,
}

impl Default for FallingLight {
    fn default() -> Self {
        Self::new()
    }
}

impl FallingLight {
    pub fn new() -> Self {
        let places = 1024;
        Self {
            sky: false,
            block_count: 0,
            block_x: vec![0; 16],
            block_y: vec![0; 16],
            block_z: vec![0; 16],
            block_share: vec![0.0; 16],
            block_distance: vec![0.0; 16],
            block_cluster: vec![0; 16],
            members: vec![0; 16],
            marks: Vec::new(),
            table: vec![0; 1 << 12],
            count: 0,
            keys: vec![0; places],
            xs: vec![0; places],
            ys: vec![0; places],
            zs: vec![0; places],
            tiles: vec![0; places],
            costs: vec![0; places],
            emits: vec![0; places],
            sky_lit: vec![false; places],
            world_sky: vec![0; places],
            world_block: vec![0; places],
            blend: 0,
            closed_at: vec![0; places],
            unlit_at: vec![0; places],
            sky_at: vec![0; places],
            block_at: vec![0; places],
            counted_at: vec![0; places],
            sky_light: vec![0; places],
            block_light: vec![0; places],
            closed: Vec::with_capacity(64),
            sky_region: Vec::with_capacity(256),
            block_region: Vec::with_capacity(256),
            bucket: std::array::from_fn(|_| Vec::with_capacity(64)),
            cluster: 0,
            cluster_at: vec![0; places],
            seen: vec![0.0; places],
            open: vec![0.0; places],
            sum_sky: vec![0.0; places],
            sum_block: vec![0.0; places],
            cluster_places: Vec::with_capacity(256),
            frame: 0,
            result_at: vec![0; places],
            drop_sky: vec![0.0; places],
            drop_block: vec![0.0; places],
            dim_sky: vec![0.0; places],
            dim_block: vec![0.0; places],
            fill: vec![0.0; places],
            results: Vec::with_capacity(256),
            last_result_count: 0,
        }
    }

    /// Works out the light round the falling blocks drawn this frame, a partial tick `a` on, within `reach` blocks of
    /// the camera at `cam_x`, `cam_z` along x and z. `sky` is whether the level has a sky (no ceiling).
    pub fn update(&mut self, level: &Level, sky: bool, cam_x: f64, cam_z: f64, a: f32, reach: f64) {
        self.sky = sky;
        self.frame += 1;
        self.last_result_count = self.results.len();
        self.results.clear();
        if self.count > 0 {
            self.table.fill(0);
            self.count = 0;
        }

        self.collect(level, cam_x, cam_z, a, reach);
        if self.block_count == 0 {
            return;
        }

        let clusters = self.cluster_blocks();
        for c in 0..clusters {
            let mut n = 0;
            for i in 0..self.block_count {
                if self.block_cluster[i] == c {
                    self.members[n] = i;
                    n += 1;
                }
            }
            self.solve_cluster(level, n);
        }
    }

    /// Whether the falling blocks change the light this frame or did last frame: what they change is to be sent again.
    pub fn changed(&self) -> bool {
        !self.results.is_empty() || self.last_result_count > 0
    }

    /// How many places the falling blocks change the light in this frame.
    pub fn result_count(&self) -> usize {
        self.results.len()
    }

    /// The cell in the light volume of the i-th place the light is changed in.
    pub fn result_cell(&self, i: usize) -> i32 {
        self.keys[self.results[i]]
    }

    /// What the falling blocks do to the i-th place, for the shaders, as the bytes of a texel: how much less sky light
    /// and block light it has, the share of it they leave open taken in (17 a level), and how much of it they fill
    /// (out of 255).
    pub fn result_texel(&self, i: usize) -> i32 {
        let p = self.results[i];
        let sky = round_f32(self.drop_sky[p] * 17.0).clamp(0, 255);
        let block = round_f32(self.drop_block[p] * 17.0).clamp(0, 255);
        let filled = round_f32(self.fill[p] * 255.0).clamp(0, 255);
        sky | block << 8 | filled << 16
    }

    /// How much of the cell in the light volume the falling blocks leave open, out of 256: for the moving lights.
    pub fn open_share(&self, cell: i32) -> i32 {
        if self.results.is_empty() {
            return 256;
        }
        match self.index_of(cell) {
            Some(p) if self.result_at[p] == self.frame => 256 - round_f32(self.fill[p].min(1.0) * 256.0),
            _ => 256,
        }
    }

    /// The light at x, y, z, given as the world has it, in the part of the place the falling blocks leave open, with
    /// them as blocks where they are: for a falling block to be lit as the block it was and will be is (`lightAt`).
    pub fn light_at(&self, x: i32, y: i32, z: i32, light: i32) -> i32 {
        if self.results.is_empty() || !(0..HEIGHT).contains(&y) {
            return light;
        }
        match self.find(x, y, z) {
            Some(p) if self.result_at[p] == self.frame => {
                light_color::less(light, round_f32(self.dim_sky[p] * 16.0), round_f32(self.dim_block[p] * 16.0))
            }
            _ => light,
        }
    }

    // ------------------------------------------------------------------------------------------------ the blocks

    fn collect(&mut self, level: &Level, cam_x: f64, cam_z: f64, a: f32, reach: f64) {
        self.block_count = 0;
        for &id in &level.entities.order {
            let Some(e) = level.entities.get(id) else { continue };
            if e.kind() != EntityKind::FallingBlock || e.base().removed {
                continue;
            }

            // Its least corner, where it is drawn.
            let b = e.base();
            let x = b.x_old + (b.x - b.x_old) * a as f64 - 0.5;
            let y = b.y_old + (b.y - b.y_old) * a as f64 - 0.5;
            let z = b.z_old + (b.z - b.z_old) * a as f64 - 0.5;
            let dx = (x + 0.5 - cam_x).abs();
            let dz = (z + 0.5 - cam_z).abs();
            if dx > reach || dz > reach {
                continue;
            }

            let by = mth::floor_f64(y);
            if by < -1 || by >= HEIGHT {
                continue;
            }

            if self.block_count == self.block_x.len() {
                let length = self.block_count * 2;
                self.block_x.resize(length, 0);
                self.block_y.resize(length, 0);
                self.block_z.resize(length, 0);
                self.block_share.resize(length, 0.0);
                self.block_distance.resize(length, 0.0);
                self.block_cluster.resize(length, 0);
                self.members.resize(length, 0);
            }

            let i = self.block_count;
            self.block_count += 1;
            // Falling blocks fall straight down, in the middle of their column.
            self.block_x[i] = mth::floor_f64(x + 0.5);
            self.block_y[i] = by;
            self.block_z[i] = mth::floor_f64(z + 0.5);
            self.block_share[i] = (y - by as f64) as f32;
            self.block_distance[i] = dx.max(dz);
        }

        if self.block_count > MAX_BLOCKS {
            // Only the nearest: sorted by how far off they are (stably, as Java's sort of objects is).
            let mut order: Vec<usize> = (0..self.block_count).collect();
            order.sort_by(|&p, &q| self.block_distance[p].total_cmp(&self.block_distance[q]));
            let x: Vec<i32> = order[..MAX_BLOCKS].iter().map(|&i| self.block_x[i]).collect();
            let y: Vec<i32> = order[..MAX_BLOCKS].iter().map(|&i| self.block_y[i]).collect();
            let z: Vec<i32> = order[..MAX_BLOCKS].iter().map(|&i| self.block_z[i]).collect();
            let share: Vec<f32> = order[..MAX_BLOCKS].iter().map(|&i| self.block_share[i]).collect();
            self.block_x[..MAX_BLOCKS].copy_from_slice(&x);
            self.block_y[..MAX_BLOCKS].copy_from_slice(&y);
            self.block_z[..MAX_BLOCKS].copy_from_slice(&z);
            self.block_share[..MAX_BLOCKS].copy_from_slice(&share);
            self.block_count = MAX_BLOCKS;
        }
    }

    /// Puts falling blocks near enough to shade the same places in the same cluster; returns how many clusters there
    /// are (`cluster`).
    fn cluster_blocks(&mut self) -> i32 {
        let n = self.block_count;
        let parent = &mut self.block_cluster;
        for (i, p) in parent.iter_mut().enumerate().take(n) {
            *p = i as i32;
        }

        for i in 0..n {
            for j in i + 1..n {
                if (self.block_x[i] - self.block_x[j]).abs() <= CLUSTER_REACH
                    && (self.block_z[i] - self.block_z[j]).abs() <= CLUSTER_REACH
                {
                    let ri = root(parent, i as i32);
                    let rj = root(parent, j as i32);
                    if ri != rj {
                        parent[ri.max(rj) as usize] = ri.min(rj);
                    }
                }
            }
        }

        // Number the clusters by their roots, which come first.
        let mut clusters = 0;
        for i in 0..n {
            let r = root(parent, i as i32);
            parent[i] = if r == i as i32 {
                let numbered = -1 - clusters;
                clusters += 1;
                numbered
            } else {
                parent[r as usize]
            };
        }

        for p in parent.iter_mut().take(n) {
            *p = -1 - *p;
        }

        clusters
    }

    /// Works out the light round the falling blocks in `members[..n]` together.
    fn solve_cluster(&mut self, level: &Level, n: usize) {
        // The shares in their upper places, each where a block moves over: sorted, each once.
        let mut mark_count = self.find_marks(n, 256.0);
        if mark_count > MAX_MARKS {
            mark_count = self.find_marks(n, 16.0);
        }

        self.cluster += 1;
        self.cluster_places.clear();
        let mut from = 0.0f32;
        for k in 0..=mark_count {
            let to = if k < mark_count { self.marks[k] } else { 1.0 };
            if to - from > 1.0e-4 {
                // While the mark goes from `from` to `to`, the blocks with more than that in their upper places are
                // there.
                self.solve_blend(level, n, to, to - from);
            }
            from = to;
        }

        self.fold();
    }

    /// The members' shares in their upper places, rounded to 1/steps (between 0 and 1, not either), sorted, each once,
    /// into `self.marks` (`marks`).
    fn find_marks(&mut self, n: usize, steps: f32) -> usize {
        self.marks.clear();
        for i in 0..n {
            let b = self.members[i];
            let share = round_f32(self.block_share[b] * steps) as f32 / steps;
            self.block_share[b] = share;
            if share > 0.0 && share < 1.0 {
                self.marks.push(share);
            }
        }

        self.marks.sort_by(f32::total_cmp);
        self.marks.dedup();
        self.marks.len()
    }

    /// Works out the light with each of the members in its upper place if its share there is at least `upper`, and in
    /// its lower place otherwise, and adds it to the cluster's sums, by `weight`.
    fn solve_blend(&mut self, level: &Level, n: usize, upper: f32, weight: f32) {
        self.blend += 1;
        let b = self.blend;
        self.closed.clear();
        self.sky_region.clear();
        self.block_region.clear();
        for i in 0..n {
            let m = self.members[i];
            let y = self.block_y[m] + if self.block_share[m] >= upper { 1 } else { 0 };
            if !(0..HEIGHT).contains(&y) {
                continue;
            }

            let Some(p) = self.place(level, self.block_x[m], y, self.block_z[m]) else { continue };
            // Not in a place that is closed already, nor one with a light in it (a torch it falls past): it shines on.
            if self.costs[p] as i32 == CLOSED || self.emits[p] > 0 || self.closed_at[p] == b {
                continue;
            }

            self.closed_at[p] = b;
            self.closed.push(p);
            self.block_at[p] = b;
            self.block_region.push(p);
            if self.sky {
                self.sky_at[p] = b;
                self.sky_region.push(p);
            }
        }

        if self.sky {
            // Under each, the sky light no longer comes straight down, as far down as it did.
            for i in 0..self.closed.len() {
                let p = self.closed[i];
                if !self.sky_lit[p] {
                    continue;
                }

                let mut y = self.ys[p] - 1;
                while y >= 0 {
                    let q = match self.place(level, self.xs[p], y, self.zs[p]) {
                        Some(q) if self.sky_lit[q] && self.unlit_at[q] != b => q,
                        _ => break,
                    };
                    if self.closed_at[q] != b {
                        self.unlit_at[q] = b;
                        self.sky_at[q] = b;
                        self.sky_region.push(q);
                    }
                    y -= 1;
                }
            }

            self.relight(level, true);
        }

        self.relight(level, false);

        // Add this light to the cluster's sums, for every place it took light from or filled.
        let mut places = std::mem::take(&mut self.closed);
        self.count_places(&places, b, weight);
        self.closed = places;
        places = std::mem::take(&mut self.sky_region);
        self.count_places(&places, b, weight);
        self.sky_region = places;
        places = std::mem::take(&mut self.block_region);
        self.count_places(&places, b, weight);
        self.block_region = places;
    }

    fn count_places(&mut self, places: &[usize], b: i32, weight: f32) {
        for &p in places {
            if self.counted_at[p] == b {
                continue;
            }

            self.counted_at[p] = b;
            if self.cluster_at[p] != self.cluster {
                self.cluster_at[p] = self.cluster;
                self.seen[p] = 0.0;
                self.open[p] = 0.0;
                self.sum_sky[p] = 0.0;
                self.sum_block[p] = 0.0;
                self.cluster_places.push(p);
            }

            self.seen[p] += weight;
            if self.closed_at[p] != b {
                self.open[p] += weight;
                let sky = if self.sky_at[p] == b { self.sky_light[p] } else { self.world_sky[p] };
                let block = if self.block_at[p] == b { self.block_light[p] } else { self.world_block[p] };
                self.sum_sky[p] += weight * sky as f32;
                self.sum_block[p] += weight * block as f32;
            }
        }
    }

    /// Takes away the light that came through the places in the region so far (sky light, or block light), from every
    /// place that has the light of one taken away from less what it takes, as far as that goes; then lights them all
    /// again from what they give off themselves and from the places round them that kept their light, spreading from
    /// the brightest down, as the light engine does (`relight`).
    fn relight(&mut self, level: &Level, sky_layer: bool) {
        let b = self.blend;
        let mut size = self.region(sky_layer).len();
        let mut head = 0;
        while head < size {
            let m = self.region(sky_layer)[head];
            let from = if sky_layer { self.world_sky[m] } else { self.world_block[m] } as i32;
            for side in 0..6 {
                let ny = self.ys[m] + SIDE_Y[side];
                if !(0..HEIGHT).contains(&ny) {
                    continue;
                }

                // Every place beside one in the region is looked at here, so the rest need only find them.
                let Some(q) = self.place(level, self.xs[m] + SIDE_X[side], ny, self.zs[m] + SIDE_Z[side]) else {
                    continue;
                };
                if self.costs[q] as i32 == CLOSED || self.closed_at[q] == b || self.in_region(sky_layer, q) {
                    continue;
                }

                let lq = if sky_layer { self.world_sky[q] } else { self.world_block[q] } as i32;
                if lq > 0 && lq == from - self.costs[q] as i32 && size < MAX_REGION {
                    if sky_layer {
                        self.sky_at[q] = b;
                        self.sky_region.push(q);
                    } else {
                        self.block_at[q] = b;
                        self.block_region.push(q);
                    }
                    size += 1;
                }
            }
            head += 1;
        }

        for i in 0..size {
            let p = self.region(sky_layer)[i];
            let mut v = 0;
            if self.closed_at[p] != b {
                v = if sky_layer {
                    if self.sky_lit[p] && self.unlit_at[p] != b { 15 } else { 0 }
                } else {
                    self.emits[p] as i32
                };
                for side in 0..6 {
                    let ny = self.ys[p] + SIDE_Y[side];
                    if !(0..HEIGHT).contains(&ny) {
                        continue;
                    }

                    let Some(q) = self.find(self.xs[p] + SIDE_X[side], ny, self.zs[p] + SIDE_Z[side]) else {
                        continue;
                    };
                    if self.closed_at[q] == b || self.in_region(sky_layer, q) {
                        continue;
                    }

                    v = v.max(self.light_from(level, sky_layer, q, side) - self.costs[p] as i32);
                }
            }

            v = v.max(0);
            self.set_light(sky_layer, p, v);
            if v > 1 {
                self.bucket[v as usize].push(p);
            }
        }

        for v in (2..=15).rev() {
            let mut k = 0;
            while k < self.bucket[v].len() {
                let p = self.bucket[v][k];
                k += 1;
                if self.light_of(sky_layer, p) != v as i32 {
                    continue;
                }

                for side in 0..6 {
                    let ny = self.ys[p] + SIDE_Y[side];
                    if !(0..HEIGHT).contains(&ny) {
                        continue;
                    }

                    let Some(q) = self.find(self.xs[p] + SIDE_X[side], ny, self.zs[p] + SIDE_Z[side]) else {
                        continue;
                    };
                    if !self.in_region(sky_layer, q) || self.closed_at[q] == b {
                        continue;
                    }

                    // Spreading only ever goes to a lower level (every place takes at least one), never into this
                    // bucket.
                    let nv = v as i32 - self.costs[q] as i32;
                    if nv > self.light_of(sky_layer, q) {
                        self.set_light(sky_layer, q, nv);
                        if nv > 1 {
                            self.bucket[nv as usize].push(q);
                        }
                    }
                }
            }
            self.bucket[v].clear();
        }

        // Never lighter than the world has it: blocks only take light away.
        for i in 0..size {
            let p = self.region(sky_layer)[i];
            let world = if sky_layer { self.world_sky[p] } else { self.world_block[p] } as i32;
            if self.light_of(sky_layer, p) > world {
                self.set_light(sky_layer, p, world);
            }
        }
    }

    fn region(&self, sky_layer: bool) -> &[usize] {
        if sky_layer { &self.sky_region } else { &self.block_region }
    }

    fn in_region(&self, sky_layer: bool, p: usize) -> bool {
        (if sky_layer { self.sky_at[p] } else { self.block_at[p] }) == self.blend
    }

    fn light_of(&self, sky_layer: bool, p: usize) -> i32 {
        (if sky_layer { self.sky_light[p] } else { self.block_light[p] }) as i32
    }

    fn set_light(&mut self, sky_layer: bool, p: usize, v: i32) {
        if sky_layer {
            self.sky_light[p] = v as i8;
        } else {
            self.block_light[p] = v as i8;
        }
    }

    /// The light that comes from the place q to the one beside it on the side given, as `LightUpdate` takes it.
    fn light_from(&self, level: &Level, sky_layer: bool, q: usize, side: usize) -> i32 {
        if sky_layer {
            return self.world_sky[q] as i32;
        }

        let mut light = self.world_block[q] as i32;
        let tile = self.tiles[q];
        if light < 15 && blocks().faced_light[(tile & 255) as usize] {
            let glow = blocks().block(tile).get_glow(level, self.xs[q], self.ys[q], self.zs[q], FACING_BACK[side]);
            light = light.max(glow);
        }
        light
    }

    /// Adds the cluster's light to the frame's: what it changes in each place it was worked out in.
    fn fold(&mut self) {
        for i in 0..self.cluster_places.len() {
            let p = self.cluster_places[i];
            // The blends it was not in, it kept the world's light in.
            let rest = 1.0 - self.seen[p];
            let w_sky = self.world_sky[p] as f32;
            let w_block = self.world_block[p] as f32;
            let open_share = self.open[p] + rest;
            let sky = self.sum_sky[p] + rest * w_sky;
            let block = self.sum_block[p] + rest * w_block;
            let open_sky = if open_share > 1.0e-3 { sky / open_share } else { w_sky };
            let open_block = if open_share > 1.0e-3 { block / open_share } else { w_block };
            if self.result_at[p] != self.frame {
                self.result_at[p] = self.frame;
                self.drop_sky[p] = 0.0;
                self.drop_block[p] = 0.0;
                self.dim_sky[p] = 0.0;
                self.dim_block[p] = 0.0;
                self.fill[p] = 0.0;
                self.results.push(p);
            }

            self.drop_sky[p] += w_sky - sky;
            self.drop_block[p] += w_block - block;
            self.dim_sky[p] += w_sky - open_sky;
            self.dim_block[p] += w_block - open_block;
            self.fill[p] += 1.0 - open_share;
        }
    }

    // ------------------------------------------------------------------------------------------------ the places

    fn hash(key: i32, mask: usize) -> usize {
        (key.wrapping_mul(0x9E37_79B9_u32 as i32) as u32 >> 7) as usize & mask
    }

    fn index_of(&self, key: i32) -> Option<usize> {
        let mask = self.table.len() - 1;
        let mut h = Self::hash(key, mask);
        loop {
            let at = self.table[h];
            if at == 0 {
                return None;
            }
            if self.keys[at as usize - 1] == key {
                return Some(at as usize - 1);
            }
            h = (h + 1) & mask;
        }
    }

    fn find(&self, x: i32, y: i32, z: i32) -> Option<usize> {
        let key = light_volume::cell_of(x, y, z);
        let mask = self.table.len() - 1;
        let mut h = Self::hash(key, mask);
        loop {
            let at = self.table[h];
            if at == 0 {
                return None;
            }
            let i = at as usize - 1;
            if self.xs[i] == x && self.ys[i] == y && self.zs[i] == z {
                return Some(i);
            }
            h = (h + 1) & mask;
        }
    }

    /// The index of the place at x, y, z, which is looked at in the world the first time; `None` if too many are.
    fn place(&mut self, level: &Level, x: i32, y: i32, z: i32) -> Option<usize> {
        let key = light_volume::cell_of(x, y, z);
        let mask = self.table.len() - 1;
        let mut h = Self::hash(key, mask);
        while self.table[h] != 0 {
            let i = self.table[h] as usize - 1;
            if self.xs[i] == x && self.ys[i] == y && self.zs[i] == z {
                return Some(i);
            }
            h = (h + 1) & mask;
        }

        if self.count >= MAX_PLACES {
            return None;
        }
        if self.count == self.xs.len() {
            self.grow();
        }

        let i = self.count;
        self.count += 1;
        self.table[h] = i as i32 + 1;
        self.keys[i] = key;
        self.xs[i] = x;
        self.ys[i] = y;
        self.zs[i] = z;
        let id = level.get_tile(x, y, z);
        self.tiles[i] = id;
        self.costs[i] = light_volume::cost(id) as i8;
        let at = (id & 255) as usize;
        self.emits[i] = if blocks().faced_light[at] { 0 } else { blocks().light_emission[at] } as i8;
        self.sky_lit[i] = self.sky && level.is_sky_lit(x, y, z);
        self.world_sky[i] = if self.sky { level.get_brightness_layer(LightLayer::Sky, x, y, z) } else { 0 } as i8;
        self.world_block[i] = level.get_brightness_layer(LightLayer::Block, x, y, z) as i8;
        if self.count * 2 > self.table.len() {
            self.rehash();
        }
        Some(i)
    }

    fn rehash(&mut self) {
        let mut table = vec![0; self.table.len() * 2];
        let mask = table.len() - 1;
        for i in 0..self.count {
            let mut h = Self::hash(self.keys[i], mask);
            while table[h] != 0 {
                h = (h + 1) & mask;
            }
            table[h] = i as i32 + 1;
        }
        self.table = table;
    }

    fn grow(&mut self) {
        let length = self.xs.len() * 2;
        self.keys.resize(length, 0);
        self.xs.resize(length, 0);
        self.ys.resize(length, 0);
        self.zs.resize(length, 0);
        self.tiles.resize(length, 0);
        self.costs.resize(length, 0);
        self.emits.resize(length, 0);
        self.sky_lit.resize(length, false);
        self.world_sky.resize(length, 0);
        self.world_block.resize(length, 0);
        self.closed_at.resize(length, 0);
        self.unlit_at.resize(length, 0);
        self.sky_at.resize(length, 0);
        self.block_at.resize(length, 0);
        self.counted_at.resize(length, 0);
        self.sky_light.resize(length, 0);
        self.block_light.resize(length, 0);
        self.cluster_at.resize(length, 0);
        self.seen.resize(length, 0.0);
        self.open.resize(length, 0.0);
        self.sum_sky.resize(length, 0.0);
        self.sum_block.resize(length, 0.0);
        self.result_at.resize(length, 0);
        self.drop_sky.resize(length, 0.0);
        self.drop_block.resize(length, 0.0);
        self.dim_sky.resize(length, 0.0);
        self.dim_block.resize(length, 0.0);
        self.fill.resize(length, 0.0);
    }
}

fn root(parent: &[i32], mut i: i32) -> i32 {
    // Roots are numbered (negative) once their whole cluster is joined, which happens only after every join.
    while parent[i as usize] >= 0 && parent[i as usize] != i {
        i = parent[i as usize];
    }
    i
}
