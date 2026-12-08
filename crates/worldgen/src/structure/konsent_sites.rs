//! Where Konsent buildings stand in a world (Java: PrimeCraft's
//! `net.minecraft.world.level.levelgen.structure.KonsentSites`). The world is cut into square regions; each may hold
//! one site, at a place, turn and height fixed by the seed alone, and only where the bare terrain is dry, low and
//! nearly flat. Every chunk that decorates part of a site draws that part, so a site is finished once all its chunks
//! are decorated.

use super::konsent_building::{self, KonsentBuilding, SITE_U0, SITE_U1, SITE_W0, SITE_W1, TOP};
use crate::random_level_source::RandomLevelSource;
use pc_core::JavaRandom;
use std::collections::HashMap;
use std::sync::Arc;

/// The side of a region, in blocks.
pub const REGION: i32 = 512;
/// How far a site keeps from its region's edges; more than anything that avoids a site reaches.
const EDGE: i32 = 48;
/// Ground heights tried before a site is accepted, as local {u, w}: corners, edges and centre of the site and
/// building.
const PROBES: [[i32; 2]; 13] = [
    [SITE_U0, SITE_W0],
    [SITE_U1, SITE_W0],
    [SITE_U0, SITE_W1],
    [SITE_U1, SITE_W1],
    [28, SITE_W0],
    [28, SITE_W1],
    [SITE_U0, 11],
    [SITE_U1, 11],
    [0, 0],
    [57, 0],
    [0, 22],
    [57, 22],
    [28, 11],
];

/// `KonsentSites`: the planned regions of one overworld. Planning asks the overworld's terrain for heights, so the
/// sites are made with it ([`Self::new`]) and every call passes it in.
#[derive(Debug, Default)]
pub struct KonsentSites {
    seed: i64,
    /// Planned regions; a region without a site maps to `None`.
    planned: HashMap<(i32, i32), Option<Arc<KonsentBuilding>>>,
}

impl KonsentSites {
    /// `new KonsentSites(level, terrain)` for a level with this seed.
    pub fn new(seed: i64) -> Self {
        Self { seed, planned: HashMap::new() }
    }

    /// `site(rx, rz)`: the building of region (rx, rz), planned the first time it is asked for, or `None` if the
    /// region has none.
    pub fn site(&mut self, terrain: &RandomLevelSource, rx: i32, rz: i32) -> Option<Arc<KonsentBuilding>> {
        if let Some(planned) = self.planned.get(&(rx, rz)) {
            return planned.clone();
        }
        let planned = Self::plan(self.seed, terrain, rx, rz).map(Arc::new);
        self.planned.insert((rx, rz), planned.clone());
        planned
    }

    /// `plan(rx, rz)`: a random of the region's own picks whether it has a site (half do), its turn and its place;
    /// the bare terrain under 13 probes must be at least 64 high, within 6 of each other, and no more than 7 over the
    /// median, which is the site's ground floor.
    fn plan(seed: i64, terrain: &RandomLevelSource, rx: i32, rz: i32) -> Option<KonsentBuilding> {
        let mut random = JavaRandom::new(
            seed ^ (rx as i64).wrapping_mul(341873128712)
                ^ (rz as i64).wrapping_mul(132897987541)
                ^ 0x004B_6F6E_7365_6E74,
        );
        if random.next_int_bounded(2) != 0 {
            return None;
        }
        let rotation = random.next_int_bounded(4);
        let rel = konsent_building::bounds(0, 0, rotation);
        let x = place(&mut random, rx.wrapping_mul(REGION), rel[0], rel[2]);
        let z = place(&mut random, rz.wrapping_mul(REGION), rel[1], rel[3]);
        let mut heights = [0; PROBES.len()];
        for (height, p) in heights.iter_mut().zip(PROBES) {
            *height = terrain.terrain_height(
                konsent_building::world_x(x, rotation, p[0], p[1]),
                konsent_building::world_z(z, rotation, p[0], p[1]),
            );
            if *height < 64 {
                return None;
            }
        }
        heights.sort_unstable();
        let base = heights[heights.len() / 2].min(127 - TOP);
        if heights[heights.len() - 1] - heights[0] > 6 || heights[heights.len() - 1] > base + 7 {
            return None;
        }
        Some(KonsentBuilding::new(x, base, z, rotation, random.next_long()))
    }

    /// The sites whose bounds overlap the world box x0..x1, z0..z1, in Java's order (regions x-major).
    pub fn overlapping(
        &mut self,
        terrain: &RandomLevelSource,
        x0: i32,
        z0: i32,
        x1: i32,
        z1: i32,
    ) -> Vec<Arc<KonsentBuilding>> {
        let mut sites = Vec::new();
        for rx in x0.div_euclid(REGION)..=x1.div_euclid(REGION) {
            for rz in z0.div_euclid(REGION)..=z1.div_euclid(REGION) {
                if let Some(site) = self.site(terrain, rx, rz)
                    && overlaps(site.bounds(), x0, z0, x1, z1)
                {
                    sites.push(site);
                }
            }
        }
        sites
    }

    /// `decorate(x0, z0, x1, z1)`: draws the part of any site that lies in the world box x0..x1, z0..z1. Reads
    /// outside the box see air where their chunk is missing; population builds with a chunk demand instead
    /// (`crate::population`).
    pub fn decorate(
        &mut self,
        terrain: &RandomLevelSource,
        level: &mut pc_world::level::Level,
        x0: i32,
        z0: i32,
        x1: i32,
        z1: i32,
    ) {
        for site in self.overlapping(terrain, x0, z0, x1, z1) {
            site.build(level, x0, z0, x1, z1);
        }
    }

    /// `touches(x0, z0, x1, z1)`: whether the world box touches a site, which trees and lakes must then leave alone.
    pub fn touches(&mut self, terrain: &RandomLevelSource, x0: i32, z0: i32, x1: i32, z1: i32) -> bool {
        for rx in x0.div_euclid(REGION)..=x1.div_euclid(REGION) {
            for rz in z0.div_euclid(REGION)..=z1.div_euclid(REGION) {
                if let Some(site) = self.site(terrain, rx, rz)
                    && overlaps(site.bounds(), x0, z0, x1, z1)
                {
                    return true;
                }
            }
        }
        false
    }

    /// `nearest(x, z, regions)`: the site nearest to block (x, z), measured to the building's centre (local 28, 11),
    /// within the given number of regions each way; the first found wins a tie.
    pub fn nearest(
        &mut self,
        terrain: &RandomLevelSource,
        x: i32,
        z: i32,
        regions: i32,
    ) -> Option<Arc<KonsentBuilding>> {
        let mut best = None;
        let mut best_dist = i64::MAX;
        let cx = x.div_euclid(REGION);
        let cz = z.div_euclid(REGION);
        for rx in cx - regions..=cx + regions {
            for rz in cz - regions..=cz + regions {
                if let Some(site) = self.site(terrain, rx, rz) {
                    let dx = site.world_x(28, 11).wrapping_sub(x) as i64;
                    let dz = site.world_z(28, 11).wrapping_sub(z) as i64;
                    if dx * dx + dz * dz < best_dist {
                        best_dist = dx * dx + dz * dz;
                        best = Some(site);
                    }
                }
            }
        }
        best
    }
}

/// An origin coordinate that keeps the site's relative extent lo..hi inside the region with its edge to spare.
fn place(random: &mut JavaRandom, region_start: i32, lo: i32, hi: i32) -> i32 {
    let first = region_start.wrapping_add(EDGE).wrapping_sub(lo);
    let last = region_start.wrapping_add(REGION - 1 - EDGE).wrapping_sub(hi);
    first.wrapping_add(random.next_int_bounded(last.wrapping_sub(first).wrapping_add(1)))
}

fn overlaps(b: [i32; 4], x0: i32, z0: i32, x1: i32, z1: i32) -> bool {
    b[0] <= x1 && b[2] >= x0 && b[1] <= z1 && b[3] >= z0
}
