//! The big oak (Java: `net.minecraft.world.level.levelgen.feature.BasicTree`): a trunk, branches and clusters of
//! leaves laid out from a random of its own, seeded from the caller's.

use super::Feature;
use pc_core::JavaRandom;
use pc_core::java::{cos, sin};
use pc_core::mth::floor_f64;
use pc_world::ids::block;
use pc_world::level::Level;

/// `axisConversionArray`: for a main axis `a`, the two others are `[a]` and `[a + 3]`.
const AXIS_CONVERSION: [usize; 6] = [2, 0, 0, 1, 2, 1];

/// `BasicTree`. Its fields live between calls as Java's did: a height found by one `place` is kept by the next, though
/// population and saplings make a new one for each tree. Java's `branchDensity` (1.0, never read) is left out.
#[derive(Clone, Debug)]
pub struct BasicTree {
    rnd: JavaRandom,
    origin: [i32; 3],
    height: i32,
    trunk_height: i32,
    trunk_height_scale: f64,
    branch_slope: f64,
    width_scale: f64,
    foliage_density: f64,
    trunk_width: i32,
    height_variance: i32,
    foliage_height: i32,
    foliage_coords: Vec<[i32; 4]>,
}

impl Default for BasicTree {
    fn default() -> Self {
        Self::new()
    }
}

impl BasicTree {
    /// `new BasicTree()`, with Java's field defaults. Its own random is seeded on each `place`.
    pub fn new() -> Self {
        Self {
            rnd: JavaRandom::new(0),
            origin: [0, 0, 0],
            height: 0,
            trunk_height: 0,
            trunk_height_scale: 0.618,
            branch_slope: 0.381,
            width_scale: 1.0,
            foliage_density: 1.0,
            trunk_width: 1,
            height_variance: 12,
            foliage_height: 4,
            foliage_coords: Vec::new(),
        }
    }

    /// `prepare()`: lays out the leaf clusters, each with the height its branch leaves the trunk at.
    fn prepare(&mut self, level: &Level) {
        self.trunk_height = (self.height as f64 * self.trunk_height_scale) as i32;
        if self.trunk_height >= self.height {
            self.trunk_height = self.height - 1;
        }
        let density = self.foliage_density * self.height as f64 / 13.0;
        let mut clusters_per_y = (1.382 + density * density) as i32;
        if clusters_per_y < 1 {
            clusters_per_y = 1;
        }
        let mut coords: Vec<[i32; 4]> = Vec::with_capacity((clusters_per_y * self.height).max(1) as usize);
        let mut y = self.origin[1] + self.height - self.foliage_height;
        let trunk_top = self.origin[1] + self.trunk_height;
        // Java takes the relative height before the first `y--`, so the two stay one apart all the way down.
        let mut relative_y = y - self.origin[1];
        coords.push([self.origin[0], y, self.origin[2], trunk_top]);
        y -= 1;
        while relative_y >= 0 {
            let shape = self.tree_shape(relative_y);
            if shape < 0.0 {
                y -= 1;
                relative_y -= 1;
            } else {
                let offs = 0.5;
                for _ in 0..clusters_per_y {
                    let r = self.width_scale * (shape as f64 * (self.rnd.next_float() as f64 + 0.328));
                    // Java's 3.14159, not π.
                    #[allow(clippy::approx_constant)]
                    let angle = self.rnd.next_float() as f64 * 2.0 * 3.14159;
                    let x = floor_f64(r * sin(angle) + self.origin[0] as f64 + offs);
                    let z = floor_f64(r * cos(angle) + self.origin[2] as f64 + offs);
                    let foliage = [x, y, z];
                    let foliage_top = [x, y + self.foliage_height, z];
                    if Self::check_line(level, foliage, foliage_top) == -1 {
                        let mut trunk = [self.origin[0], self.origin[1], self.origin[2]];
                        let dx = (self.origin[0] - foliage[0]).abs() as f64;
                        let dz = (self.origin[2] - foliage[2]).abs() as f64;
                        let dist = (dx * dx + dz * dz).sqrt();
                        let drop = dist * self.branch_slope;
                        if foliage[1] as f64 - drop > trunk_top as f64 {
                            trunk[1] = trunk_top;
                        } else {
                            trunk[1] = (foliage[1] as f64 - drop) as i32;
                        }
                        if Self::check_line(level, trunk, foliage) == -1 {
                            coords.push([x, y, z, trunk[1]]);
                        }
                    }
                }
                y -= 1;
                relative_y -= 1;
            }
        }
        self.foliage_coords = coords;
    }

    /// `crossection(...)`: a disc of `tile` across `axis`, put into air and leaves only.
    fn crossection(level: &mut Level, x: i32, y: i32, z: i32, radius: f32, axis: usize, tile: i32) {
        let r = (radius as f64 + 0.618) as i32;
        let axis1 = AXIS_CONVERSION[axis];
        let axis2 = AXIS_CONVERSION[axis + 3];
        let center = [x, y, z];
        let mut pos = [0, 0, 0];
        pos[axis] = center[axis];
        for i in -r..=r {
            pos[axis1] = center[axis1] + i;
            for j in -r..=r {
                let a = i.abs() as f64 + 0.5;
                let b = j.abs() as f64 + 0.5;
                let dist = (a * a + b * b).sqrt();
                if dist > radius as f64 {
                    continue;
                }
                pos[axis2] = center[axis2] + j;
                let tile2 = level.get_tile(pos[0], pos[1], pos[2]);
                if tile2 == 0 || tile2 == block::LEAVES {
                    level.set_tile_no_update(pos[0], pos[1], pos[2], tile);
                }
            }
        }
    }

    /// `treeShape(y)`: the radius of the crown at a height up the tree, or below zero where there is none.
    fn tree_shape(&self, y: i32) -> f32 {
        if (y as f64) < (self.height as f32) as f64 * 0.3 {
            return -1.618;
        }
        let r = self.height as f32 / 2.0;
        let dist = self.height as f32 / 2.0 - y as f32;
        let length = if dist == 0.0 {
            r
        } else if dist.abs() >= r {
            0.0
        } else {
            let r2 = r.abs() as f64;
            let d2 = dist.abs() as f64;
            (r2 * r2 - d2 * d2).sqrt() as f32
        };
        length * 0.5
    }

    /// `foliageShape(y)`: a cluster's radius at a height up it.
    fn foliage_shape(&self, y: i32) -> f32 {
        if y < 0 || y >= self.foliage_height {
            -1.0
        } else if y != 0 && y != self.foliage_height - 1 {
            3.0
        } else {
            2.0
        }
    }

    /// `foliageCluster(x, y, z)`.
    fn foliage_cluster(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        for yy in y..y + self.foliage_height {
            let r = self.foliage_shape(yy - y);
            Self::crossection(level, x, yy, z, r, 1, block::LEAVES);
        }
    }

    /// `limb(start, end, tile)`: a line of `tile` from `start` to `end`, put in whatever is there.
    fn limb(level: &mut Level, start: [i32; 3], end: [i32; 3], tile: i32) {
        let mut delta = [0, 0, 0];
        let mut axis = 0;
        for i in 0..3 {
            delta[i] = end[i] - start[i];
            if delta[i].abs() > delta[axis].abs() {
                axis = i;
            }
        }
        if delta[axis] != 0 {
            let axis1 = AXIS_CONVERSION[axis];
            let axis2 = AXIS_CONVERSION[axis + 3];
            let dir = if delta[axis] > 0 { 1 } else { -1 };
            let slope1 = delta[axis1] as f64 / delta[axis] as f64;
            let slope2 = delta[axis2] as f64 / delta[axis] as f64;
            let mut pos = [0, 0, 0];
            let stop = delta[axis] + dir;
            let mut step = 0;
            while step != stop {
                pos[axis] = floor_f64((start[axis] + step) as f64 + 0.5);
                pos[axis1] = floor_f64(start[axis1] as f64 + step as f64 * slope1 + 0.5);
                pos[axis2] = floor_f64(start[axis2] as f64 + step as f64 * slope2 + 0.5);
                level.set_tile_no_update(pos[0], pos[1], pos[2], tile);
                step += dir;
            }
        }
    }

    /// `makeFoliage()`.
    fn make_foliage(&self, level: &mut Level) {
        for c in &self.foliage_coords {
            self.foliage_cluster(level, c[0], c[1], c[2]);
        }
    }

    /// `trimBranches(y)`: whether a branch leaving the trunk this high up is made.
    fn trim_branches(&self, y: i32) -> bool {
        !((y as f64) < self.height as f64 * 0.2)
    }

    /// `makeTrunk()`.
    fn make_trunk(&self, level: &mut Level) {
        let x = self.origin[0];
        let y0 = self.origin[1];
        let y1 = self.origin[1] + self.trunk_height;
        let z = self.origin[2];
        let mut start = [x, y0, z];
        let mut end = [x, y1, z];
        Self::limb(level, start, end, block::TREE_TRUNK);
        if self.trunk_width == 2 {
            start[0] += 1;
            end[0] += 1;
            Self::limb(level, start, end, block::TREE_TRUNK);
            start[2] += 1;
            end[2] += 1;
            Self::limb(level, start, end, block::TREE_TRUNK);
            start[0] -= 1;
            end[0] -= 1;
            Self::limb(level, start, end, block::TREE_TRUNK);
        }
    }

    /// `makeBranches()`.
    fn make_branches(&self, level: &mut Level) {
        let mut start = [self.origin[0], self.origin[1], self.origin[2]];
        for coord in &self.foliage_coords {
            let end = [coord[0], coord[1], coord[2]];
            start[1] = coord[3];
            let y = start[1] - self.origin[1];
            if self.trim_branches(y) {
                Self::limb(level, start, end, block::TREE_TRUNK);
            }
        }
    }

    /// `checkLine(start, end)`: -1 if the line from `start` to `end` is all air and leaves, else how far it got.
    fn check_line(level: &Level, start: [i32; 3], end: [i32; 3]) -> i32 {
        let mut delta = [0, 0, 0];
        let mut axis = 0;
        for i in 0..3 {
            delta[i] = end[i] - start[i];
            if delta[i].abs() > delta[axis].abs() {
                axis = i;
            }
        }
        if delta[axis] == 0 {
            return -1;
        }
        let axis1 = AXIS_CONVERSION[axis];
        let axis2 = AXIS_CONVERSION[axis + 3];
        let dir = if delta[axis] > 0 { 1 } else { -1 };
        let slope1 = delta[axis1] as f64 / delta[axis] as f64;
        let slope2 = delta[axis2] as f64 / delta[axis] as f64;
        let mut pos = [0, 0, 0];
        let stop = delta[axis] + dir;
        let mut step = 0;
        while step != stop {
            pos[axis] = start[axis] + step;
            pos[axis1] = floor_f64(start[axis1] as f64 + step as f64 * slope1);
            pos[axis2] = floor_f64(start[axis2] as f64 + step as f64 * slope2);
            let tile = level.get_tile(pos[0], pos[1], pos[2]);
            if tile != 0 && tile != block::LEAVES {
                break;
            }
            step += dir;
        }
        if step == stop { -1 } else { step.abs() }
    }

    /// `checkLocation()`: grass or dirt below, and room for a trunk of at least 6 (the height shrinks to fit).
    fn check_location(&mut self, level: &Level) -> bool {
        let start = [self.origin[0], self.origin[1], self.origin[2]];
        let end = [self.origin[0], self.origin[1] + self.height - 1, self.origin[2]];
        let tile = level.get_tile(self.origin[0], self.origin[1] - 1, self.origin[2]);
        if tile != block::GRASS && tile != block::DIRT {
            return false;
        }
        let length = Self::check_line(level, start, end);
        if length == -1 {
            return true;
        }
        if length < 6 {
            return false;
        }
        self.height = length;
        true
    }
}

impl Feature for BasicTree {
    /// `init(v1, v2, v3)`: population calls `init(1, 1, 1)`, which makes the clusters 5 high.
    fn init(&mut self, v1: f64, v2: f64, v3: f64) {
        self.height_variance = (v1 * 12.0) as i32;
        if v1 > 0.5 {
            self.foliage_height = 5;
        }
        self.width_scale = v2;
        self.foliage_density = v3;
    }

    /// The caller's random gives one `nextLong`, which seeds the tree's own; everything else draws from that. The dirt
    /// below is left as it is, unlike the small trees.
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        let seed = random.next_long();
        self.rnd.set_seed(seed);
        self.origin = [x, y, z];
        if self.height == 0 {
            self.height = 5 + self.rnd.next_int_bounded(self.height_variance);
        }
        if !self.check_location(level) {
            return false;
        }
        self.prepare(level);
        self.make_foliage(level);
        self.make_trunk(level);
        self.make_branches(level);
        true
    }
}
