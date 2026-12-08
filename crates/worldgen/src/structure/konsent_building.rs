//! The Konsent building (Java: PrimeCraft's `net.minecraft.world.level.levelgen.structure.KonsentBuilding`): ZhK
//! Konsent, 2-ya Vladimirskaya ulitsa 10A, Perovo, Moscow, a 13-storey cream-brick block of flats whose construction
//! stopped in 2019, rebuilt at about 0.85 m a block as it stands abandoned, with its scaffolding, netting, hoist,
//! fenced site and overgrowth.
//!
//! Local coordinates: u runs along the building from its west end (0) to its east end (57); w runs across it from the
//! fronts of the north bays (0) to the south front (22); y is up from the ground floor slab (0). The building can be
//! turned in quarter turns.
//!
//! [`KonsentBuilding::build`] draws only what lies in the box it is given, and every random choice is a hash of its
//! position, so the chunks that decorate a site can each draw their own share, in any order, and together make one
//! building.

use pc_core::java::round_f64;
use pc_world::ids::block;
use pc_world::level::Level;
use std::sync::atomic::{AtomicI32, Ordering};

/// Along u, west end to east end.
pub const LENGTH: i32 = 58;
/// The north fronts: of the bays, and of the ends and the centre between them.
pub const NORTH: i32 = 0;
pub const RECESS: i32 = 2;
/// The south front.
pub const SOUTH: i32 = 22;
/// The roof slab.
pub const ROOF: i32 = 53;
/// The highest block placed: the tops of the plant rooms.
pub const TOP: i32 = ROOF + 6;
/// The site, in local coordinates: levelled flat and fenced.
pub const SITE_U0: i32 = -10;
pub const SITE_U1: i32 = 67;
pub const SITE_W0: i32 = -13;
pub const SITE_W1: i32 = 30;
/// The width of the band round the site that is blended back into the natural ground.
pub const BLEND: i32 = 6;

const BAYS: [[i32; 2]; 2] = [[6, 23], [34, 51]];
/// North: windows two blocks tall on storeys 2-13, as {first u, last u}.
const N_WINDOWS: &[[i32; 2]] = &[[2, 3], [11, 12], [25, 26], [28, 29], [31, 32], [45, 46], [53, 55]];
/// North: the corner loggias at both ends of each bay, four wide, on storeys 2-13.
const N_LOGGIAS: [i32; 4] = [6, 20, 34, 48];
const N_SHOPS: &[[i32; 2]] = &[
    [2, 3],
    [7, 8],
    [11, 12],
    [16, 17],
    [21, 22],
    [25, 26],
    [28, 29],
    [31, 32],
    [35, 36],
    [40, 41],
    [45, 46],
    [49, 50],
    [53, 55],
];
/// South: windows two blocks tall on storeys 2-13.
const S_WINDOWS: &[[i32; 2]] = &[[3, 6], [9, 10], [13, 14], [25, 26], [37, 38], [41, 41], [43, 44], [56, 56]];
/// South: loggia groups {first u, last u, dividing fin} on storeys 3-13, with plain windows on storey 2.
const S_LOGGIAS: [[i32; 3]; 3] = [[16, 23, 20], [29, 34, 32], [46, 54, 50]];
const S_WINDOWS_2: &[[i32; 2]] = &[[17, 18], [21, 22], [29, 30], [33, 34], [47, 48], [52, 53]];
const S_SHOPS: &[[i32; 2]] = &[
    [3, 5],
    [9, 10],
    [13, 14],
    [17, 18],
    [21, 22],
    [25, 26],
    [29, 30],
    [33, 34],
    [37, 38],
    [43, 44],
    [47, 48],
    [52, 53],
];
/// West and east ends: windows two tall as {first w, last w}, doors to the corner balconies, ground-floor openings.
const W_WINDOWS: &[[i32; 2]] = &[[4, 4], [8, 9], [13, 14], [21, 21]];
const W_DOOR: [i32; 2] = [18, 19];
const W_SHOPS: &[[i32; 2]] = &[[6, 6], [11, 11], [14, 14], [18, 19]];
const E_WINDOWS: &[[i32; 2]] = &[[4, 4], [8, 9], [12, 13], [20, 20]];
const E_DOOR: [i32; 2] = [17, 18];
const E_SHOPS: &[[i32; 2]] = &[[5, 5], [9, 9], [13, 13], [17, 17]];
/// Torn netting, what is left of it on the third to seventh floors: {face, first, last, top y, lowest y, cover}, the
/// cover being how much of the sheet still hangs, in percent of noise. Faces 0 N, 1 S, 2 W, 3 E.
const NET_SHEETS: [[i32; 6]; 5] = [
    [3, 2, 22, 29, 10, 52],
    [3, 5, 13, 38, 30, 22],
    [1, 1, 14, 22, 10, 48],
    [1, 18, 26, 21, 10, 34],
    [1, 37, 61, 24, 10, 48],
];
/// Trees: {u, w, height, kind} with kind 0 oak, 2 birch.
const TREES: [[i32; 4]; 11] = [
    [3, 27, 16, 2],
    [14, 28, 13, 0],
    [25, 27, 18, 2],
    [36, 28, 15, 2],
    [47, 27, 17, 0],
    [58, 28, 14, 2],
    [63, 6, 19, 2],
    [64, 18, 18, 0],
    [-6, 24, 14, 2],
    [-6, 4, 11, 0],
    [-5, -10, 10, 2],
];
const GRAFFITI: [i32; 8] = [6, 15, 14, 3, 5, 10, 0, 4];

const AIR: i32 = 0;
const CREAM: i32 = block::CREAM_BRICK;
/// Cream brick data with the thin red band across it.
const BAND: i32 = 1;
const WINDOW: i32 = block::WINDOW;
const RED: i32 = block::RED_BRICK;
const CONCRETE: i32 = block::STONE_SLAB;
const SLAB: i32 = block::STONE_SLAB_HALF;
const WOOD_SLAB_DATA: i32 = 2;
const GLASS: i32 = block::GLASS;
const WOOL: i32 = block::CLOTH;
const TUBE: i32 = block::SCAFFOLD;
const NET: i32 = block::NETTING;
const DECK: i32 = block::DECK;
const PLANKS: i32 = block::WOOD;
const STAIRS: i32 = block::STAIRS_STONE;

const SITE_LEN_U: i32 = SITE_U1 - SITE_U0 + 1;
const SITE_LEN_W: i32 = SITE_W1 - SITE_W0 + 1;

/// The outward direction {du, dw} of each front.
const OUT: [[i32; 2]; 4] = [[0, -1], [0, 1], [-1, 0], [1, 0]];

/// What a build does before it reads a block outside its box: the crane truck's rust is the one place that does.
/// b1.7.3's single-player chunk cache made a missing chunk there and then, populating chunks round it as its rule
/// said; [`crate::population`] passes a hook that does the same. Given block (x, z), the hook makes sure its chunk is
/// in the level, or leaves it out so that the read sees air.
pub type ChunkDemand<'a> = &'a mut dyn FnMut(&mut Level, i32, i32);

/// `KonsentBuilding`: one site, planned by [`super::KonsentSites`] or made where a caller chooses.
///
/// The box a build draws in is kept in the building, as Java kept it in fields, so a build that starts another build
/// of the same site (through the crane truck's chunk demand) leaves its own box changed for the rest of the outer
/// build, as it did in Java. Hence atomics: the building is shared, and a build takes `&self`.
#[derive(Debug)]
pub struct KonsentBuilding {
    ox: i32,
    oy: i32,
    oz: i32,
    rotation: i32,
    seed: i64,
    /// Chebyshev distance from each site cell to the building's outline: 0 inside, capped at 9.
    dist: Box<[u8]>,
    clip: [AtomicI32; 4],
}

impl KonsentBuilding {
    /// `new KonsentBuilding(level, x, y, z, rotation, seed)`: (x, y, z) is the world position of local (0, 0, 0), the
    /// north-west corner of the building at ground-floor level, the first block above the ground; `rotation` is
    /// quarter turns clockwise seen from above, 0 putting the north front facing north; `seed` keys every hash.
    pub fn new(x: i32, y: i32, z: i32, rotation: i32, seed: i64) -> Self {
        let mut dist = vec![0u8; (SITE_LEN_U * SITE_LEN_W) as usize].into_boxed_slice();
        for u in SITE_U0..=SITE_U1 {
            for w in SITE_W0..=SITE_W1 {
                let mut d: i32 = 9;
                let mut r: i32 = 0;
                while r < 9 && d == 9 {
                    let mut du = -r;
                    while du <= r && d == 9 {
                        for dw in -r..=r {
                            if (du.abs() == r || dw.abs() == r) && occupied(u + du, w + dw) {
                                d = r;
                                break;
                            }
                        }
                        du += 1;
                    }
                    r += 1;
                }
                dist[((u - SITE_U0) * SITE_LEN_W + w - SITE_W0) as usize] = d as u8;
            }
        }
        Self {
            ox: x,
            oy: y,
            oz: z,
            rotation: rotation & 3,
            seed,
            dist,
            clip: [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)],
        }
    }

    // ---- The frame ------------------------------------------------------------------------------------------------

    /// The world x of local (u, w).
    pub fn world_x(&self, u: i32, w: i32) -> i32 {
        world_x(self.ox, self.rotation, u, w)
    }

    /// The world z of local (u, w).
    pub fn world_z(&self, u: i32, w: i32) -> i32 {
        world_z(self.oz, self.rotation, u, w)
    }

    /// The world y of the ground floor slab: local y 0.
    pub fn base_y(&self) -> i32 {
        self.oy
    }

    /// Quarter turns clockwise, 0 to 3.
    pub fn rotation(&self) -> i32 {
        self.rotation
    }

    /// The seed every hash of the site is keyed by.
    pub fn seed(&self) -> i64 {
        self.seed
    }

    /// The world box `[x0, z0, x1, z1]` that the site and its blended margin cover.
    pub fn bounds(&self) -> [i32; 4] {
        bounds(self.ox, self.oz, self.rotation)
    }

    fn dist(&self, u: i32, w: i32) -> i32 {
        if !(SITE_U0..=SITE_U1).contains(&u) || !(SITE_W0..=SITE_W1).contains(&w) {
            return 9;
        }
        self.dist[((u - SITE_U0) * SITE_LEN_W + w - SITE_W0) as usize] as i32
    }

    /// A hash of the position and salt, in [0, 1).
    fn rand(&self, u: i32, y: i32, w: i32, salt: i32) -> f64 {
        let mut h = self.seed as u64;
        h = mix(h ^ (u as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        h = mix(h ^ (y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
        h = mix(h ^ (w as i64 as u64).wrapping_mul(0x1656_67B1_9E37_79F9));
        h = mix(h ^ (salt as i64 as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
        (h >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    fn clip(&self) -> [i32; 4] {
        std::array::from_fn(|i| self.clip[i].load(Ordering::Relaxed))
    }

    fn in_clip(&self, u: i32, w: i32) -> bool {
        let x = self.world_x(u, w);
        let z = self.world_z(u, w);
        let [x0, z0, x1, z1] = self.clip();
        x >= x0 && x <= x1 && z >= z0 && z <= z1
    }

    fn set(&self, level: &mut Level, u: i32, y: i32, w: i32, id: i32, data: i32) {
        let wy = y + self.oy;
        if (0..128).contains(&wy) && self.in_clip(u, w) {
            level.set_tile_and_data_no_update(self.world_x(u, w), wy, self.world_z(u, w), id, data);
        }
    }

    fn set0(&self, level: &mut Level, u: i32, y: i32, w: i32, id: i32) {
        self.set(level, u, y, w, id, 0);
    }

    #[allow(clippy::too_many_arguments)]
    fn fill(&self, level: &mut Level, u0: i32, y0: i32, w0: i32, u1: i32, y1: i32, w1: i32, id: i32, data: i32) {
        for u in u0..=u1 {
            for w in w0..=w1 {
                if self.in_clip(u, w) {
                    for y in y0..=y1 {
                        self.set(level, u, y, w, id, data);
                    }
                }
            }
        }
    }

    /// The stair data for steps that climb towards local direction (du, dw).
    fn stair_data(&self, du: i32, dw: i32) -> i32 {
        let dx = self.world_x(du, dw) - self.world_x(0, 0);
        let dz = self.world_z(du, dw) - self.world_z(0, 0);
        if dx > 0 {
            0
        } else if dx < 0 {
            1
        } else if dz > 0 {
            2
        } else {
            3
        }
    }

    // ---- Building it ----------------------------------------------------------------------------------------------

    /// `build(x0, z0, x1, z1)`: draws everything of the site that lies in the world box x0..x1, z0..z1 (inclusive).
    /// The crane truck reads blocks outside the box; where their chunk is missing they read as air.
    pub fn build(&self, level: &mut Level, x0: i32, z0: i32, x1: i32, z1: i32) {
        self.build_with(level, x0, z0, x1, z1, &mut |_, _, _| {});
    }

    /// [`Self::build`], asking `demand` for the chunk of each block the crane truck reads outside the box, first.
    pub fn build_with(&self, level: &mut Level, x0: i32, z0: i32, x1: i32, z1: i32, demand: ChunkDemand<'_>) {
        let b = self.bounds();
        let clip = [x0.max(b[0]), z0.max(b[1]), x1.min(b[2]), z1.min(b[3])];
        for (field, value) in self.clip.iter().zip(clip) {
            field.store(value, Ordering::Relaxed);
        }
        if clip[0] > clip[2] || clip[1] > clip[3] {
            return;
        }
        self.level_ground(level);
        self.yard_ground(level);
        self.floors_and_walls(level);
        self.north_front(level);
        self.south_front(level);
        self.ends(level);
        self.roof(level);
        self.core(level);
        self.interior(level);
        self.scaffolding(level);
        self.netting(level);
        self.chute_and_hoist(level);
        self.fences(level);
        self.yard_props(level, demand);
        self.vegetation(level);
    }

    /// The top block of natural ground in a world column, ignoring plants and trees: its y, or -1.
    fn natural_surface(level: &Level, x: i32, z: i32) -> i32 {
        for y in (1..=127).rev() {
            let id = level.get_tile(x, y, z);
            if id != 0 && !is_plant_or_tree(id) {
                return y;
            }
        }
        -1
    }

    /// Levels the site to the ground floor, cutting and filling, and eases the margin back to the natural ground.
    fn level_ground(&self, level: &mut Level) {
        let ground = self.oy - 1;
        for u in SITE_U0 - BLEND..=SITE_U1 + BLEND {
            for w in SITE_W0 - BLEND..=SITE_W1 + BLEND {
                if !self.in_clip(u, w) {
                    continue;
                }
                let x = self.world_x(u, w);
                let z = self.world_z(u, w);
                let edge = (SITE_U0 - u).max(u - SITE_U1).max((SITE_W0 - w).max(w - SITE_W1));
                let mut natural = Self::natural_surface(level, x, z);
                if natural < 0 {
                    natural = ground;
                }
                let top = level.get_tile(x, natural, z);
                let cover = if top == block::SAND || top == block::SAND_STONE { block::SAND } else { block::GRASS };
                let mut target = ground;
                if edge > 0 {
                    target = round_f64(ground as f64 + (natural - ground) as f64 * (edge as f64 / (BLEND + 1) as f64))
                        as i32;
                    if target < natural && level.get_tile(x, natural + 1, z) == block::TREE_TRUNK {
                        target = natural;
                    }
                }
                if edge <= 0 {
                    for y in (target + 1..=127).rev() {
                        if level.get_tile(x, y, z) != 0 {
                            level.set_tile_and_data_no_update(x, y, z, 0, 0);
                        }
                    }
                } else {
                    for y in (target + 1..=natural).rev() {
                        level.set_tile_and_data_no_update(x, y, z, 0, 0);
                    }
                }
                let mut y = target;
                while y > target - 12 && y > 0 {
                    let id = level.get_tile(x, y, z);
                    if y < target && !is_loose_ground(id) {
                        break;
                    }
                    let tile = if y == target {
                        cover
                    } else if cover == block::SAND {
                        block::SAND
                    } else {
                        block::DIRT
                    };
                    level.set_tile_and_data_no_update(x, y, z, tile, 0);
                    y -= 1;
                }
            }
        }
    }

    /// Gravel and dirt where the site was worked, grass further out, a trodden path from the gate.
    fn yard_ground(&self, level: &mut Level) {
        for u in SITE_U0..=SITE_U1 {
            for w in SITE_W0..=SITE_W1 {
                if !self.in_clip(u, w) {
                    continue;
                }
                let d = self.dist(u, w);
                if d == 0 {
                    self.fill(level, u, -4, w, u, -1, w, CONCRETE, 0);
                    continue;
                }
                let r = self.rand(u, -1, w, 1);
                let path = (27..=30).contains(&u) && w < 0;
                let mut id = if d <= 2 || path && r < 0.8 {
                    if r < 0.5 { block::GRAVEL } else { block::DIRT }
                } else if d <= 5 {
                    if r < 0.3 {
                        block::DIRT
                    } else if r < 0.45 {
                        block::GRAVEL
                    } else {
                        block::GRASS
                    }
                } else if r < 0.07 {
                    block::DIRT
                } else {
                    block::GRASS
                };
                if id == block::GRASS
                    && level.get_tile(self.world_x(u, w), self.oy - 1, self.world_z(u, w)) == block::SAND
                {
                    id = block::SAND;
                }
                self.set0(level, u, -1, w, id);
                self.set0(level, u, -2, w, if id == block::GRAVEL { block::GRAVEL } else { block::DIRT });
            }
        }
    }

    // ---- The shell ------------------------------------------------------------------------------------------------

    /// Glass while it lasts on the lower floors, an empty opening higher up.
    fn pane(&self, u: i32, y: i32, w: i32, storey: i32, glazed_up_to: i32) -> i32 {
        if storey <= glazed_up_to && self.rand(u, y, w, 2) > 0.22 { WINDOW } else { AIR }
    }

    /// What closes a ground-floor opening: mostly nothing, now and then boards or a mesh grille.
    fn shop_opening(&self, level: &mut Level, u: i32, y: i32, w: i32) {
        let r = self.rand(u, 1, w, 3);
        if r < 0.14 {
            self.set0(level, u, y, w, PLANKS);
        } else if r < 0.24 {
            self.set(level, u, y, w, NET, 1);
        } else {
            self.set0(level, u, y, w, AIR);
        }
    }

    /// Floor slabs, and the outer walls as solid brick with their bands; the fronts then cut their openings.
    fn floors_and_walls(&self, level: &mut Level) {
        for n in 1..=13 {
            let ys = slab(n);
            let top = slab(n + 1) - 1;
            for u in 0..LENGTH {
                for w in NORTH..=SOUTH {
                    if !in_footprint(u, w) || !self.in_clip(u, w) {
                        continue;
                    }
                    if !footprint_edge(u, w) {
                        self.set0(level, u, ys, w, CONCRETE);
                        continue;
                    }
                    let south = w == SOUTH;
                    let north = w == NORTH || w == RECESS && !in_bay(u);
                    for y in ys..=top {
                        if n == 1 || n == 2 && y == ys {
                            self.set0(level, u, y, w, RED);
                        } else if y == ys && n == 3 && !north {
                            self.set0(level, u, y, w, CONCRETE);
                        } else {
                            self.set(level, u, y, w, CREAM, if y == ys && !south { BAND } else { 0 });
                        }
                    }
                }
            }
        }
        // Graffiti on the ground floor, where anyone can reach.
        for u in -1..=LENGTH {
            for w in -1..=SOUTH + 1 {
                if in_footprint(u, w) || !self.in_clip(u, w) {
                    continue;
                }
                for d in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                    let bu = u + d[0];
                    let bw = w + d[1];
                    if !in_footprint(bu, bw) {
                        continue;
                    }
                    for y in 1..=3 {
                        if self.rand(bu, y, bw, 4) < 0.07 {
                            self.set(level, bu, y, bw, WOOL, self.graffiti(bu, y, bw, 5));
                        }
                    }
                }
            }
        }
    }

    /// `GRAFFITI[(int)(rand(...) * GRAFFITI.length)]`.
    fn graffiti(&self, u: i32, y: i32, w: i32, salt: i32) -> i32 {
        GRAFFITI[(self.rand(u, y, w, salt) * GRAFFITI.len() as f64) as usize]
    }

    fn north_front(&self, level: &mut Level) {
        for u in 0..LENGTH {
            let w = if in_bay(u) { NORTH } else { RECESS };
            if between(u, N_SHOPS) {
                for y in 1..=4 {
                    self.shop_opening(level, u, y, w);
                }
                self.set0(level, u, 5, w, CONCRETE);
            }
            if between(u, N_WINDOWS) {
                for n in 2..=13 {
                    let ys = slab(n);
                    for y in ys + 2..=ys + 3 {
                        self.set0(level, u, y, w, self.pane(u, y, w, n, 6));
                    }
                }
            }
        }
        // Corner loggias at the ends of the bays: open two deep, a thin slab, a door in the wall behind.
        for c in N_LOGGIAS {
            for n in 2..=13 {
                let ys = slab(n);
                for u in c..c + 4 {
                    for w in NORTH..RECESS {
                        self.set(level, u, ys, w, SLAB, 0);
                        for y in ys + 1..=ys + 3 {
                            self.set0(level, u, y, w, AIR);
                        }
                    }
                    self.set0(level, u, ys, RECESS, CONCRETE);
                    let door = u == c + 1 || u == c + 2;
                    for y in ys + 1..=ys + 3 {
                        let id = if door { self.pane(u, y, RECESS, n, 6) } else { CREAM };
                        self.set0(level, u, y, RECESS, id);
                    }
                }
            }
        }
    }

    fn south_front(&self, level: &mut Level) {
        for u in 0..LENGTH {
            if between(u, S_SHOPS) {
                for y in 1..=4 {
                    self.shop_opening(level, u, y, SOUTH);
                }
                self.set0(level, u, 5, SOUTH, CONCRETE);
            }
            for n in 2..=13 {
                if between(u, S_WINDOWS) || n == 2 && between(u, S_WINDOWS_2) {
                    let ys = slab(n);
                    for y in ys + 2..=ys + 3 {
                        self.set0(level, u, y, SOUTH, self.pane(u, y, SOUTH, n, 7));
                    }
                }
            }
        }
        // Loggias: recessed one block behind the front, their slabs standing one block out, a fin between pairs.
        for g in S_LOGGIAS {
            for n in 3..=13 {
                let ys = slab(n);
                for u in g[0]..=g[1] {
                    if u == g[2] {
                        self.fill(level, u, ys, SOUTH - 1, u, ys + 3, SOUTH + 1, CREAM, 0);
                        continue;
                    }
                    let a = if u < g[2] { g[0] } else { g[2] + 1 };
                    let b = if u < g[2] { g[2] - 1 } else { g[1] };
                    let door = a + (b - a - 1) / 2;
                    self.set0(level, u, ys, SOUTH - 1, CONCRETE);
                    self.set(level, u, ys, SOUTH, SLAB, 0);
                    self.set(level, u, ys, SOUTH + 1, SLAB, 0);
                    for y in ys + 1..=ys + 3 {
                        self.set0(level, u, y, SOUTH, AIR);
                        let id = if u == door || u == door + 1 { self.pane(u, y, SOUTH - 1, n, 7) } else { CREAM };
                        self.set0(level, u, y, SOUTH - 1, id);
                    }
                }
            }
        }
    }

    /// The west and east ends: windows, the doors to the cantilevered corner balconies, and the balconies.
    fn ends(&self, level: &mut Level) {
        for side in 0..2 {
            let u = if side == 0 { 0 } else { LENGTH - 1 };
            let out = if side == 0 { -1 } else { 1 };
            let windows = if side == 0 { W_WINDOWS } else { E_WINDOWS };
            let door = if side == 0 { W_DOOR } else { E_DOOR };
            let shops = if side == 0 { W_SHOPS } else { E_SHOPS };
            let b0 = if side == 0 { 17 } else { 16 };
            for w in RECESS..=SOUTH {
                if between(w, shops) {
                    let y0 = if side == 0 { 1 } else { 2 };
                    for y in y0..=3 {
                        self.shop_opening(level, u, y, w);
                    }
                    self.set0(level, u, 4, w, CONCRETE);
                }
                for n in 2..=13 {
                    let ys = slab(n);
                    let is_door = w >= door[0] && w <= door[1];
                    if is_door && n >= 3 {
                        for y in ys + 1..=ys + 3 {
                            self.set0(level, u, y, w, self.pane(u, y, w, n, 6));
                        }
                    } else if between(w, windows) || is_door {
                        for y in ys + 2..=ys + 3 {
                            self.set0(level, u, y, w, self.pane(u, y, w, n, 6));
                        }
                    }
                }
            }
            for n in 3..=13 {
                let ys = slab(n);
                for w in b0..=b0 + 5 {
                    self.set(level, u + out, ys, w, SLAB, 0);
                    self.set(level, u + 2 * out, ys, w, SLAB, 0);
                }
            }
        }
    }

    /// The roof: the slab with its membrane, the parapet with a red band and coping, the bays' attics, the boxes on top.
    fn roof(&self, level: &mut Level) {
        for u in 0..LENGTH {
            for w in NORTH..=SOUTH {
                if !in_footprint(u, w) {
                    continue;
                }
                if footprint_edge(u, w) {
                    self.set0(level, u, ROOF, w, CREAM);
                    self.set(level, u, ROOF + 1, w, CREAM, BAND);
                    self.set0(level, u, ROOF + 2, w, CREAM);
                    self.set(level, u, ROOF + 3, w, SLAB, 0);
                } else {
                    self.set0(level, u, ROOF, w, CONCRETE);
                    self.set(level, u, ROOF + 1, w, WOOL, 7);
                }
            }
        }
        // The raised attics over the north bays.
        for bay in BAYS {
            self.attic(level, bay[0], bay[1], NORTH, NORTH + 3);
        }
        // Plant rooms behind the bay attics.
        self.box_(level, BAYS[0][0] + 4, NORTH + 4, BAYS[0][0] + 13, NORTH + 9, ROOF + 2, ROOF + 6);
        self.box_(level, BAYS[1][0] + 4, NORTH + 4, BAYS[1][0] + 13, NORTH + 9, ROOF + 2, ROOF + 6);
        // Vents and a little left-behind clutter.
        for v in [[4, 12], [22, 17], [36, 15], [54, 12], [14, 19], [44, 19]] {
            self.set0(level, v[0], ROOF + 2, v[1], CONCRETE);
            self.set(level, v[0], ROOF + 3, v[1], SLAB, 0);
        }
        for p in [[8, 14], [9, 14], [40, 12], [48, 16], [49, 16]] {
            self.set(level, p[0], ROOF + 2, p[1], SLAB, WOOD_SLAB_DATA);
        }
        self.set0(level, 17, ROOF + 2, 13, block::GRAVEL);
        self.set0(level, 18, ROOF + 2, 13, block::GRAVEL);
        self.set0(level, 41, ROOF + 2, 17, block::GRAVEL);
    }

    /// A bay's raised attic: a parapet block on the front with a red band under a concrete cornice that juts out.
    fn attic(&self, level: &mut Level, u0: i32, u1: i32, w0: i32, w1: i32) {
        for u in u0..=u1 {
            for w in w0..=w1 {
                let rim = u == u0 || u == u1 || w == w0 || w == w1;
                if rim {
                    self.set0(level, u, ROOF + 1, w, CREAM);
                    self.set0(level, u, ROOF + 2, w, CREAM);
                    self.set(level, u, ROOF + 3, w, CREAM, if w == w1 { 0 } else { BAND });
                }
                self.set0(level, u, ROOF + 4, w, CONCRETE);
            }
        }
        for u in u0 - 1..=u1 + 1 {
            self.set(level, u, ROOF + 4, w0 - 1, SLAB, 0);
        }
        for w in w0..=w1 {
            self.set(level, u0 - 1, ROOF + 4, w, SLAB, 0);
            self.set(level, u1 + 1, ROOF + 4, w, SLAB, 0);
        }
    }

    /// A box on the roof: brick walls, a concrete top.
    #[allow(clippy::too_many_arguments)]
    fn box_(&self, level: &mut Level, u0: i32, w0: i32, u1: i32, w1: i32, y0: i32, y1: i32) {
        for u in u0..=u1 {
            for w in w0..=w1 {
                let rim = u == u0 || u == u1 || w == w0 || w == w1;
                for y in y0..y1 {
                    self.set0(level, u, y, w, if rim { CREAM } else { AIR });
                }
                self.set(level, u, y1, w, if rim { CONCRETE } else { WOOL }, if rim { 0 } else { 7 });
            }
        }
    }

    // ---- Inside ---------------------------------------------------------------------------------------------------

    /// The stair core: concrete walls, switchback stairs from the ground floor to the roof, a door on every floor.
    fn core(&self, level: &mut Level) {
        let (u0, u1, w0, w1) = (25, 32, 9, 14);
        let top = ROOF + 3;
        for u in u0..=u1 {
            for w in w0..=w1 {
                let rim = u == u0 || u == u1 || w == w0 || w == w1;
                for y in 1..=top {
                    self.set0(level, u, y, w, if rim { CONCRETE } else { AIR });
                }
                self.set0(level, u, top + 1, w, CONCRETE);
            }
        }
        for n in 1..=14 {
            let ys = slab(n);
            for w in 10..=11 {
                for y in ys + 1..=ys + 3 {
                    self.set0(level, u0, y, w, AIR);
                }
            }
        }
        let up = self.stair_data(1, 0);
        let down = self.stair_data(-1, 0);
        let mut landing = 0;
        self.landing(level, 26, 27, landing);
        // Two half flights a storey; the ground floor is a block taller, so its second flight ends a step below the
        // landing.
        while landing < ROOF {
            let mid = landing + 2;
            for w in 10..=11 {
                self.set(level, 28, landing + 1, w, STAIRS, up);
                self.set(level, 29, landing + 2, w, STAIRS, up);
            }
            self.landing(level, 30, 31, mid);
            for w in 12..=13 {
                self.set(level, 29, mid + 1, w, STAIRS, down);
                self.set(level, 28, mid + 2, w, STAIRS, down);
            }
            landing = if landing == 0 { slab(2) } else { mid + 2 };
            self.landing(level, 26, 27, landing);
        }
    }

    fn landing(&self, level: &mut Level, u0: i32, u1: i32, y: i32) {
        self.fill(level, u0, y, 10, u1, y, 13, CONCRETE, 0);
    }

    /// Columns of the frame, and what was left lying about.
    fn interior(&self, level: &mut Level) {
        for n in 1..=13 {
            let ys = slab(n);
            let top = slab(n + 1) - 1;
            for u in (6..LENGTH - 1).step_by(6) {
                for w in (7..=16).step_by(9) {
                    if (24..=33).contains(&u) {
                        continue;
                    }
                    for y in ys + 1..=top {
                        self.set0(level, u, y, w, CONCRETE);
                    }
                }
            }
            for u in 2..LENGTH - 2 {
                for w in RECESS + 2..=SOUTH - 2 {
                    if (24..=33).contains(&u) && (8..=15).contains(&w) || !self.in_clip(u, w) {
                        continue;
                    }
                    let r = self.rand(u, ys, w, 6);
                    if r < 0.010 {
                        self.set0(level, u, ys + 1, w, block::GRAVEL);
                    } else if r < 0.022 {
                        self.set(level, u, ys + 1, w, SLAB, WOOD_SLAB_DATA);
                    } else if r < 0.026 {
                        self.set0(level, u, ys + 1, w, CREAM);
                        self.set0(level, u, ys + 2, w, CREAM);
                    } else if r < 0.031 {
                        self.set0(level, u, top, w, block::WEB);
                    }
                }
            }
        }
    }

    // ---- The abandoned site ---------------------------------------------------------------------------------------

    fn scaffold_plane(&self, u: i32, w: i32) -> bool {
        self.dist(u, w) == 2 && !(w == NORTH - 2 && (6..=9).contains(&u))
    }

    fn scaffold_post(&self, u: i32, w: i32) -> bool {
        let e = self.scaffold_plane(u + 1, w);
        let west = self.scaffold_plane(u - 1, w);
        let n = self.scaffold_plane(u, w - 1);
        let s = self.scaffold_plane(u, w + 1);
        let along_u = e || west;
        let along_w = n || s;
        if along_u && along_w || !along_u && !along_w {
            return true;
        }
        if along_u { u.rem_euclid(3) == 0 || !(e && west) } else { w.rem_euclid(3) == 0 || !(n && s) }
    }

    /// Whether the scaffold post at (u, w) on front f carries a canopy bracket: it does where the scaffold runs
    /// straight.
    fn bracket(&self, u: i32, w: i32, f: i32) -> bool {
        let o = OUT[f as usize];
        self.dist(u, w) == 2
            && face(u, w) == f
            && self.scaffold_plane(u, w)
            && self.scaffold_post(u, w)
            && self.scaffold_plane(u + o[1], w + o[0])
            && self.scaffold_plane(u - o[1], w - o[0])
    }

    /// Frame scaffolding two blocks out all round, posts every three blocks and ledgers every two, boards on the
    /// ledgers. On the street side it stands on the ground; elsewhere it stands on a protective canopy over the ground
    /// floor, at the second floor on the west end and the third on the south and east: boards on brackets out from
    /// the slab, which keep the ground floor clear.
    fn scaffolding(&self, level: &mut Level) {
        let height = ROOF + 4;
        for u in SITE_U0..=SITE_U1 {
            for w in SITE_W0..=SITE_W1 {
                if !self.in_clip(u, w) {
                    continue;
                }
                let d = self.dist(u, w);
                let f = face(u, w);
                let canopy = canopy(f);
                if d == 2 && self.scaffold_plane(u, w) {
                    let post = self.scaffold_post(u, w);
                    for y in canopy.max(0)..=height {
                        if post || y & 1 == 1 {
                            self.set(level, u, y, w, TUBE, 0);
                        }
                    }
                }
                if !(1..=4).contains(&d) {
                    continue;
                }
                // The canopy's brackets, out from the wall under each post, and its boards from the wall to past the
                // scaffold.
                if f != 0 {
                    let o = OUT[f as usize];
                    if self.bracket(u - (d - 2) * o[0], w - (d - 2) * o[1], f) {
                        self.set(level, u, canopy - 1, w, TUBE, 0);
                    }
                    if d != 2 && !loggia_front(u, w) {
                        self.set0(level, u, canopy, w, DECK);
                    }
                }
                let hoist = (6..=9).contains(&u) && w == NORTH - 1;
                if d == 1 && !hoist && !loggia_front(u, w) {
                    // Most boards are gone from the decks: fewest on the street side.
                    let kept = if f == 0 {
                        0.12
                    } else if f == 1 {
                        0.22
                    } else {
                        0.4
                    };
                    for n in 3..=13 {
                        let ys = slab(n);
                        if ys != canopy && self.rand(u, ys, w, 7) < kept {
                            self.set0(level, u, ys, w, DECK);
                        }
                    }
                    // And a few loose ones left on the ledgers between the decks of the two ends.
                    let mut y = slab(4) + 2;
                    while f >= 2 && y < ROOF {
                        if self.rand(u, y, w, 8) < 0.05 {
                            self.set0(level, u, y, w, DECK);
                        }
                        y += 4;
                    }
                }
            }
        }
    }

    /// Smooth value noise in [0, 1) over cells of size sa by sb.
    fn noise(&self, a: i32, b: i32, salt: i32, sa: i32, sb: i32) -> f64 {
        let ca = a.div_euclid(sa);
        let cb = b.div_euclid(sb);
        let mut fa = (a - ca * sa) as f64 / sa as f64;
        let mut fb = (b - cb * sb) as f64 / sb as f64;
        fa = fa * fa * (3.0 - 2.0 * fa);
        fb = fb * fb * (3.0 - 2.0 * fb);
        let v0 = self.rand(ca, cb, 0, salt) + (self.rand(ca + 1, cb, 0, salt) - self.rand(ca, cb, 0, salt)) * fa;
        let v1 =
            self.rand(ca, cb + 1, 0, salt) + (self.rand(ca + 1, cb + 1, 0, salt) - self.rand(ca, cb + 1, 0, salt)) * fa;
        v0 + (v1 - v0) * fb
    }

    /// The cell of the netting ring (three out) on front f at position s along it, as (u, w).
    fn net_cell(&self, f: i32, s: i32) -> Option<(i32, i32)> {
        for a in -12..=12 {
            let u = if f <= 1 {
                s
            } else if f == 2 {
                -a - 1
            } else {
                LENGTH + a
            };
            let w = if f <= 1 { if f == 0 { -a - 1 } else { SOUTH + a } } else { s };
            if self.dist(u, w) == 3 && face(u, w) == f {
                return Some((u, w));
            }
        }
        None
    }

    /// Netting hung outside the scaffold: what is left of it hangs in torn strips, ragged at the bottom.
    fn netting(&self, level: &mut Level) {
        for sheet in NET_SHEETS {
            let f = sheet[0];
            let cover = sheet[5] as f64 / 100.0;
            for s in sheet[1]..=sheet[2] {
                let Some((cu, cw)) = self.net_cell(f, s) else { continue };
                let mut tatter = 0;
                for y in (sheet[4]..=sheet[3]).rev() {
                    let patch = self.noise(s, y, 30 + f, 3, 6) < cover && self.rand(s, y, f, 14) > 0.08;
                    if patch {
                        tatter =
                            if self.rand(s, y, f, 15) < 0.45 { 1 + (self.rand(s, y, f, 16) * 5.0) as i32 } else { 0 };
                    }
                    // Java's `patch || tatter-- > 0`: the count goes down only when there is no patch.
                    let hangs = patch || {
                        let t = tatter;
                        tatter -= 1;
                        t > 0
                    };
                    if hangs {
                        self.set(level, cu, y, cw, NET, 0);
                    }
                }
            }
        }
    }

    /// The blue debris chute with its red lengths, and the yellow mast of the goods hoist.
    fn chute_and_hoist(&self, level: &mut Level) {
        let u = 27;
        let w = RECESS - 3;
        let top = slab(13) + 1;
        for y in 1..=top {
            let red = (13..=17).contains(&y) || (40..=42).contains(&y);
            self.set(level, u, y, w, WOOL, if red { 14 } else { 11 });
        }
        self.set(level, u, top + 1, w, WOOL, 11);
        self.set(level, u, top + 1, w + 1, WOOL, 11);
        self.set0(level, u, 0, w, block::GRAVEL);
        self.set0(level, u - 1, 0, w, block::GRAVEL);
        self.set0(level, u, 0, w - 1, block::GRAVEL);
        self.set0(level, u + 1, 0, w - 1, block::GRAVEL);
        for y in 0..=ROOF + 4 {
            self.set(level, 7, y, NORTH - 1, TUBE, 1);
            self.set(level, 8, y, NORTH - 1, TUBE, 1);
        }
    }

    /// Blue mesh panels along the street, white sheet fencing with tags elsewhere; a gap someone made in the south
    /// fence.
    fn fences(&self, level: &mut Level) {
        let fu0 = SITE_U0 + 1;
        let fu1 = SITE_U1 - 1;
        let fw0 = SITE_W0 + 1;
        let fw1 = SITE_W1;
        for u in fu0..=fu1 {
            for y in 0..=1 {
                let post = u.rem_euclid(3) == 0;
                self.set(level, u, y, fw0, if post { TUBE } else { NET }, if post { 0 } else { 1 });
                if !(18..=19).contains(&u) {
                    self.panel(level, u, y, fw1);
                }
            }
        }
        for w in fw0 + 1..=fw1 {
            for y in 0..=1 {
                self.panel(level, fu0, y, w);
                self.panel(level, fu1, y, w);
            }
        }
    }

    fn panel(&self, level: &mut Level, u: i32, y: i32, w: i32) {
        let r = self.rand(u, y, w, 15);
        let data = if r < 0.12 { self.graffiti(u, y, w, 16) } else { 0 };
        self.set(level, u, y, w, WOOL, data);
    }

    /// Site cabins, a container, the little pavilion, pallets and the crane truck left to rust.
    fn yard_props(&self, level: &mut Level, demand: ChunkDemand<'_>) {
        self.cabin(level, 15, -9, 25, -7, 0, 8);
        self.cabin(level, -4, -8, 1, -6, 0, 0);
        self.cabin(level, 54, -10, 59, -8, 11, 11);
        // The pavilion by the north-east corner, over the ramp down to the car park.
        for u in 61..=65 {
            for w in -9..=-3 {
                let rim = u == 61 || u == 65 || w == -9 || w == -3;
                for y in 0..=3 {
                    self.set0(level, u, y, w, if rim { RED } else { AIR });
                }
                self.set0(level, u, 4, w, CONCRETE);
            }
        }
        for y in 0..=2 {
            self.set0(level, 63, y, -9, AIR);
        }
        self.set0(level, 61, 2, -6, GLASS);
        self.set0(level, 65, 2, -6, AIR);
        // Pallets, some stacked, a pallet of bricks, sand and gravel heaps.
        let pallets =
            [[28, -6], [29, -6], [33, -7], [34, -7], [33, -6], [-6, 25], [-5, 25], [10, -10], [37, -9], [38, -9]];
        for p in pallets {
            self.set(level, p[0], 0, p[1], SLAB, WOOD_SLAB_DATA);
            if self.rand(p[0], 0, p[1], 17) < 0.4 {
                self.set(level, p[0], 1, p[1], SLAB, WOOD_SLAB_DATA);
                self.set0(level, p[0], 0, p[1], PLANKS);
            }
        }
        self.fill(level, 37, 1, -9, 38, 2, -9, CREAM, 0);
        for h in [[-6, -2, 12], [50, 25, 13], [12, 25, 13]] {
            let id = if h[2] == 12 { block::SAND } else { block::GRAVEL };
            self.fill(level, h[0] - 1, 0, h[1] - 1, h[0] + 1, 0, h[1] + 1, id, 0);
            self.set0(level, h[0], 1, h[1], id);
        }
        self.crane_truck(level, 42, -11, demand);
    }

    /// A site cabin: wall colour, roof colour, windows on the street side and a door on the other.
    #[allow(clippy::too_many_arguments)]
    fn cabin(&self, level: &mut Level, u0: i32, w0: i32, u1: i32, w1: i32, wall: i32, roof: i32) {
        for u in u0..=u1 {
            for w in w0..=w1 {
                let rim = u == u0 || u == u1 || w == w0 || w == w1;
                for y in 0..=2 {
                    self.set(level, u, y, w, if rim { WOOL } else { AIR }, if rim { wall } else { 0 });
                }
                self.set(level, u, 3, w, WOOL, roof);
            }
        }
        let mut u = u0 + 1;
        while u < u1 {
            self.set0(level, u, 1, w0, GLASS);
            u += 3;
        }
        self.set0(level, u1 - 1, 0, w1, AIR);
        self.set0(level, u1 - 1, 1, w1, AIR);
        for u in u0..=u1 {
            if self.rand(u, 1, w0, 18) < 0.25 {
                self.set(level, u, 0, w0, WOOL, self.graffiti(u, 0, w0, 19));
            }
        }
    }

    /// The truck crane: rusty yellow cab and superstructure, the boom laid along it, black wheels, tags on it.
    ///
    /// Its rust reads every block of the truck before asking whether the block is in the box, as Java did; those
    /// reads reach outside the box, and `demand` hears of each first.
    fn crane_truck(&self, level: &mut Level, u0: i32, w0: i32, demand: ChunkDemand<'_>) {
        let w = w0 + 1;
        for u in u0..=u0 + 8 {
            self.set(level, u, 1, w, WOOL, 15);
            for dw in -1..=1 {
                let front = u >= u0 + 7;
                self.set(level, u, 2, w + dw, if front { WOOL } else { SLAB }, if front { 4 } else { 0 });
            }
        }
        for u in [u0 + 1, u0 + 3, u0 + 7] {
            self.set(level, u, 0, w - 1, WOOL, 15);
            self.set(level, u, 0, w + 1, WOOL, 15);
        }
        // The cab at the front, windscreen facing on.
        for dw in -1..=1 {
            for y in 2..=3 {
                self.set(level, u0 + 7, y, w + dw, WOOL, 4);
                self.set(level, u0 + 8, y, w + dw, if y == 3 { GLASS } else { WOOL }, if y == 3 { 0 } else { 4 });
            }
            self.set(level, u0 + 7, 4, w + dw, WOOL, 4);
            self.set(level, u0 + 8, 4, w + dw, WOOL, 4);
        }
        self.set0(level, u0 + 7, 3, w - 1, GLASS);
        self.set0(level, u0 + 7, 3, w + 1, GLASS);
        // The turntable and operator's cabin.
        for u in u0 + 2..=u0 + 4 {
            for dw in -1..=1 {
                self.set(level, u, 3, w + dw, WOOL, 4);
            }
        }
        self.set0(level, u0 + 4, 4, w + 1, GLASS);
        self.set(level, u0 + 4, 5, w + 1, WOOL, 4);
        // The boom, resting on its frame over the cab.
        for u in u0 + 1..=u0 + 9 {
            self.set(level, u, if u >= u0 + 5 { 5 } else { 4 }, w, WOOL, 4);
        }
        // Rust and tags.
        for u in u0..=u0 + 9 {
            for y in 1..=5 {
                for dw in -1..=1 {
                    let x = self.world_x(u, w + dw);
                    let z = self.world_z(u, w + dw);
                    let wy = self.oy + y;
                    if (0..128).contains(&wy) {
                        demand(level, x, z);
                    }
                    if level.get_tile(x, wy, z) == WOOL && self.in_clip(u, w + dw) {
                        let r = self.rand(u, y, w + dw, 20);
                        if r < 0.18 {
                            self.set(level, u, y, w + dw, WOOL, if r < 0.1 { 1 } else { 12 });
                        } else if r < 0.26 {
                            self.set(level, u, y, w + dw, WOOL, self.graffiti(u, y, w + dw, 21));
                        }
                    }
                }
            }
        }
    }

    /// Birches and other trees round the edges, still bare-ish in spring, bushes along the fences, grass everywhere
    /// else.
    fn vegetation(&self, level: &mut Level) {
        for t in TREES {
            self.tree(level, t[0], t[1], t[2], t[3]);
        }
        for u in SITE_U0 + 2..=SITE_U1 - 2 {
            for w in SITE_W0 + 2..=SITE_W1 - 1 {
                if self.dist(u, w) < 5 || (26..=31).contains(&u) && w < 0 || !self.in_clip(u, w) {
                    continue;
                }
                if level.get_tile(self.world_x(u, w), self.oy, self.world_z(u, w)) != 0 {
                    continue;
                }
                let ground = level.get_tile(self.world_x(u, w), self.oy - 1, self.world_z(u, w));
                if ground != block::GRASS {
                    continue;
                }
                let r = self.rand(u, 0, w, 22);
                let near_fence = u <= SITE_U0 + 4 || u >= SITE_U1 - 4 || w <= SITE_W0 + 4 || w >= SITE_W1 - 3;
                if r < if near_fence { 0.10 } else { 0.025 } {
                    self.set(level, u, 0, w, block::LEAVES, 0);
                    if self.rand(u, 1, w, 23) < 0.4 {
                        self.set(level, u, 1, w, block::LEAVES, 0);
                    }
                } else if r < 0.40 {
                    self.set(level, u, 0, w, block::TALLGRASS, 1);
                } else if r < 0.41 {
                    self.set0(level, u, 0, w, block::FLOWER);
                }
            }
        }
    }

    fn tree(&self, level: &mut Level, u: i32, w: i32, height: i32, kind: i32) {
        let crown = if kind == 2 { 2 } else { 3 };
        let trunk_top = height - 2;
        for y in 0..=trunk_top {
            self.set(level, u, y, w, block::TREE_TRUNK, kind);
        }
        for y in trunk_top - crown - 1..=height {
            let r = if y >= height - 1 { crown - 1 } else { crown };
            for du in -r..=r {
                for dw in -r..=r {
                    if du == 0 && dw == 0 && y <= trunk_top {
                        continue;
                    }
                    if du * du + dw * dw > r * r + 1 || self.rand(u + du, y, w + dw, 24) > 0.4 {
                        continue;
                    }
                    self.set(level, u + du, y, w + dw, block::LEAVES, kind);
                }
            }
        }
    }
}

/// `worldX(ox, rotation, u, w)`.
pub fn world_x(ox: i32, rotation: i32, u: i32, w: i32) -> i32 {
    match rotation & 3 {
        1 => ox - w,
        2 => ox - u,
        3 => ox + w,
        _ => ox + u,
    }
}

/// `worldZ(oz, rotation, u, w)`.
pub fn world_z(oz: i32, rotation: i32, u: i32, w: i32) -> i32 {
    match rotation & 3 {
        1 => oz + u,
        2 => oz - w,
        3 => oz - u,
        _ => oz + w,
    }
}

/// `bounds(x, z, rotation)`: the world box `[x0, z0, x1, z1]` covered by a site whose origin is at (x, z), turned by
/// `rotation`.
pub fn bounds(x: i32, z: i32, rotation: i32) -> [i32; 4] {
    let u0 = SITE_U0 - BLEND;
    let u1 = SITE_U1 + BLEND;
    let w0 = SITE_W0 - BLEND;
    let w1 = SITE_W1 + BLEND;
    let xa = world_x(x, rotation, u0, w0);
    let xb = world_x(x, rotation, u1, w1);
    let za = world_z(z, rotation, u0, w0);
    let zb = world_z(z, rotation, u1, w1);
    [xa.min(xb), za.min(zb), xa.max(xb), za.max(zb)]
}

/// `slab(n)`: the slab of storey n. 1 is the ground floor, five blocks tall, 14 the roof; the storeys between are
/// four.
pub fn slab(n: i32) -> i32 {
    if n <= 1 { 0 } else { 5 + 4 * (n - 2) }
}

fn in_bay(u: i32) -> bool {
    u >= BAYS[0][0] && u <= BAYS[0][1] || u >= BAYS[1][0] && u <= BAYS[1][1]
}

fn in_footprint(u: i32, w: i32) -> bool {
    (0..LENGTH).contains(&u) && ((RECESS..=SOUTH).contains(&w) || (NORTH..RECESS).contains(&w) && in_bay(u))
}

/// Whether a footprint cell has a cell outside the footprint among its eight neighbours.
fn footprint_edge(u: i32, w: i32) -> bool {
    for du in -1..=1 {
        for dw in -1..=1 {
            if !in_footprint(u + du, w + dw) {
                return true;
            }
        }
    }
    false
}

/// The cantilevered balconies off the west and east ends at their south corners.
fn in_corner_balconies(u: i32, w: i32) -> bool {
    (u == -2 || u == -1) && (17..=22).contains(&w) || (u == LENGTH || u == LENGTH + 1) && (16..=21).contains(&w)
}

fn occupied(u: i32, w: i32) -> bool {
    in_footprint(u, w) || in_corner_balconies(u, w)
}

fn mix(mut z: u64) -> u64 {
    z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ z >> 31
}

fn is_plant_or_tree(id: i32) -> bool {
    matches!(
        id,
        block::TREE_TRUNK
            | block::LEAVES
            | block::TALLGRASS
            | block::DEAD_BUSH
            | block::FLOWER
            | block::ROSE
            | block::MUSHROOM1
            | block::MUSHROOM2
            | block::REEDS
            | block::CACTUS
            | block::TOP_SNOW
            | block::PUMPKIN
            | block::SAPLING
    )
}

fn is_loose_ground(id: i32) -> bool {
    id == 0
        || is_plant_or_tree(id)
        || matches!(id, block::WATER | block::CALM_WATER | block::LAVA | block::CALM_LAVA | block::ICE | block::SNOW)
}

fn between(v: i32, ranges: &[[i32; 2]]) -> bool {
    ranges.iter().any(|r| v >= r[0] && v <= r[1])
}

/// Which front a cell outside the building faces: 0 north, 1 south, 2 west, 3 east.
fn face(u: i32, w: i32) -> i32 {
    if w < RECESS {
        0
    } else if w > SOUTH {
        1
    } else if u < LENGTH / 2 {
        2
    } else {
        3
    }
}

/// Whether a cell in front of the south front holds a loggia slab or fin, which the scaffolding leaves alone. Java
/// tested the loggia groups' first two numbers as a range.
fn loggia_front(u: i32, w: i32) -> bool {
    w == SOUTH + 1 && S_LOGGIAS.iter().any(|g| u >= g[0] && u <= g[1])
}

/// The slab whose protective canopy the scaffold on front f stands on, or -1 where it stands on the ground.
fn canopy(f: i32) -> i32 {
    if f == 0 {
        -1
    } else if f == 2 {
        slab(2)
    } else {
        slab(3)
    }
}
