//! `world.level.pathfinder.PathFinder`: A* over the blocks round a mob, walking, stepping up one block, and dropping
//! at most three, avoiding lava and closed doors.
//!
//! It reads blocks through [`PathRegion`], the chunks `Level.findPath` gathered into its `Region`: outside them, and
//! below 0 or from 128 up, everything is air. The search's lists are kept between searches, so a search allocates
//! only when it goes further than any before it on the thread.

use super::binary_heap::BinaryHeap;
use super::node::{Node, create_hash};
use super::path::Path;
use crate::block::blocks;
use crate::block::door::DoorBlock;
use crate::ids::block as tile;
use crate::level::Level;
use crate::material;
use pc_core::{Aabb, mth};
use std::cell::RefCell;
use std::collections::HashMap;

/// The blocks a search may read: `Region(level, x1, y1, z1, x2, y2, z2)`.
pub struct PathRegion<'a> {
    level: &'a Level,
    xc1: i32,
    zc1: i32,
    xcs: i32,
    zcs: i32,
}

impl<'a> PathRegion<'a> {
    pub fn new(level: &'a Level, x1: i32, z1: i32, x2: i32, z2: i32) -> Self {
        let xc1 = x1 >> 4;
        let zc1 = z1 >> 4;
        PathRegion { level, xc1, zc1, xcs: (x2 >> 4) - xc1 + 1, zcs: (z2 >> 4) - zc1 + 1 }
    }

    /// `Region.getTile`.
    pub fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        if !(0..128).contains(&y) {
            return 0;
        }
        let xc = (x >> 4) - self.xc1;
        let zc = (z >> 4) - self.zc1;
        if xc >= 0 && xc < self.xcs && zc >= 0 && zc < self.zcs { self.level.get_tile(x, y, z) } else { 0 }
    }

    /// `Region.getData`.
    pub fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        if !(0..128).contains(&y) { 0 } else { self.level.get_data(x, y, z) }
    }
}

/// What the search needs of the entity: its box and size.
#[derive(Copy, Clone, Debug)]
pub struct PathEntity {
    pub bb: Aabb,
    pub bb_width: f32,
    pub bb_height: f32,
}

/// The search's lists, kept between searches.
#[derive(Default)]
struct Scratch {
    nodes: Vec<Node>,
    by_hash: HashMap<i32, u32>,
    open_set: BinaryHeap,
    neighbors: Vec<u32>,
}

thread_local! {
    static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch::default());
}

/// `new PathFinder(region).findPath(e, xt, yt, zt, maxDist)`: a path toward `(xt, yt, zt)`, or `None` if it could
/// get no nearer.
pub fn find_path(region: &PathRegion<'_>, e: &PathEntity, xt: f64, yt: f64, zt: f64, max_dist: f32) -> Option<Path> {
    SCRATCH.with(|s| {
        let mut s = s.borrow_mut();
        let s = &mut *s;
        s.open_set.clear();
        s.nodes.clear();
        s.by_hash.clear();
        let mut search = Search { region, s };
        let from = search.get_node(mth::floor_f64(e.bb.x0), mth::floor_f64(e.bb.y0), mth::floor_f64(e.bb.z0));
        let to = search.get_node(
            mth::floor_f64(xt - (e.bb_width / 2.0) as f64),
            mth::floor_f64(yt),
            mth::floor_f64(zt - (e.bb_width / 2.0) as f64),
        );
        let size = Node::new(mth::floor(e.bb_width + 1.0), mth::floor(e.bb_height + 1.0), mth::floor(e.bb_width + 1.0));
        search.find(from, to, &size, max_dist)
    })
}

struct Search<'r, 'a> {
    region: &'r PathRegion<'a>,
    s: &'r mut Scratch,
}

impl Search<'_, '_> {
    /// `getNode(x, y, z)`: the node with this place's hash, made if there is none.
    fn get_node(&mut self, x: i32, y: i32, z: i32) -> u32 {
        let hash = create_hash(x, y, z);
        let nodes = &mut self.s.nodes;
        *self.s.by_hash.entry(hash).or_insert_with(|| {
            nodes.push(Node::new(x, y, z));
            (nodes.len() - 1) as u32
        })
    }

    fn node(&self, i: u32) -> &Node {
        &self.s.nodes[i as usize]
    }

    fn dist(&self, a: u32, b: u32) -> f32 {
        self.node(a).distance_to(self.node(b))
    }

    fn find(&mut self, from: u32, to: u32, size: &Node, max_dist: f32) -> Option<Path> {
        {
            let h = self.dist(from, to);
            let f = &mut self.s.nodes[from as usize];
            f.g = 0.0;
            f.h = h;
            f.f = h;
        }
        self.s.open_set.clear();
        self.s.open_set.insert(&mut self.s.nodes, from);
        let mut closest = from;
        while !self.s.open_set.is_empty() {
            let x = self.s.open_set.pop(&mut self.s.nodes);
            if self.node(x).same_place(self.node(to)) {
                return Some(self.reconstruct_path(to));
            }
            if self.dist(x, to) < self.dist(closest, to) {
                closest = x;
            }
            self.s.nodes[x as usize].closed = true;
            let count = self.get_neighbors(x, size, to, max_dist);
            for i in 0..count {
                let y = self.s.neighbors[i];
                let tentative_g_score = self.node(x).g + self.dist(x, y);
                let yn = self.node(y);
                if !yn.in_open_set() || tentative_g_score < yn.g {
                    let h = self.dist(y, to);
                    let yn = &mut self.s.nodes[y as usize];
                    yn.came_from = Some(x);
                    yn.g = tentative_g_score;
                    yn.h = h;
                    if yn.in_open_set() {
                        let cost = yn.g + yn.h;
                        self.s.open_set.change_cost(&mut self.s.nodes, y, cost);
                    } else {
                        yn.f = yn.g + yn.h;
                        self.s.open_set.insert(&mut self.s.nodes, y);
                    }
                }
            }
        }
        if closest == from { None } else { Some(self.reconstruct_path(closest)) }
    }

    /// `getNeighbors`: north (z + 1), west, east, south, each if open, not closed and nearer the target than
    /// `max_dist`.
    fn get_neighbors(&mut self, pos: u32, size: &Node, target: u32, max_dist: f32) -> usize {
        let (px, py, pz) = (self.node(pos).x, self.node(pos).y, self.node(pos).z);
        let jump_size = if self.is_free(px, py + 1, pz, size) == 1 { 1 } else { 0 };
        let n = self.get_node_for(px, py, pz + 1, size, jump_size);
        let w = self.get_node_for(px - 1, py, pz, size, jump_size);
        let e = self.get_node_for(px + 1, py, pz, size, jump_size);
        let s = self.get_node_for(px, py, pz - 1, size, jump_size);
        self.s.neighbors.clear();
        for node in [n, w, e, s].into_iter().flatten() {
            if !self.node(node).closed && self.dist(node, target) < max_dist {
                self.s.neighbors.push(node);
            }
        }
        self.s.neighbors.len()
    }

    /// `getNode(entity, x, y, z, size, jumpSize)`: where it can stand going to `(x, z)`, stepping up `jump_size`
    /// if it must, and falling at most three blocks; none into lava.
    fn get_node_for(&mut self, x: i32, y: i32, z: i32, size: &Node, jump_size: i32) -> Option<u32> {
        let mut y = y;
        let mut best = None;
        if self.is_free(x, y, z, size) == 1 {
            best = Some(self.get_node(x, y, z));
        }
        if best.is_none() && jump_size > 0 && self.is_free(x, y + jump_size, z, size) == 1 {
            best = Some(self.get_node(x, y + jump_size, z));
            y += jump_size;
        }
        if best.is_some() {
            let mut drop = 0;
            let mut cost = 0;
            while y > 0 && {
                cost = self.is_free(x, y - 1, z, size);
                cost == 1
            } {
                drop += 1;
                if drop >= 4 {
                    return None;
                }
                y -= 1;
                if y > 0 {
                    best = Some(self.get_node(x, y, z));
                }
            }
            if cost == -2 {
                return None;
            }
        }
        best
    }

    /// `isFree`: 1 open, 0 blocked (or a closed door), -1 water, -2 lava, for a body `size` big at `(x, y, z)`.
    fn is_free(&self, x: i32, y: i32, z: i32, size: &Node) -> i32 {
        for xx in x..x + size.x {
            for yy in y..y + size.y {
                for zz in z..z + size.z {
                    let tile_id = self.region.get_tile(xx, yy, zz);
                    if tile_id > 0 {
                        if tile_id != tile::DOOR_IRON && tile_id != tile::DOOR_WOOD {
                            let Some(block) = blocks().get(tile_id) else { continue };
                            let m = block.material();
                            if m.blocks_motion() {
                                return 0;
                            }
                            if *m == material::WATER {
                                return -1;
                            }
                            if *m == material::LAVA {
                                return -2;
                            }
                        } else if !DoorBlock::is_open(self.region.get_data(xx, yy, zz)) {
                            return 0;
                        }
                    }
                }
            }
        }
        1
    }

    /// `reconstruct_path(from, to)`: from the start to `to`, through each node's `came_from`. Counted first, so the
    /// path takes one allocation of the right size, as Java's `Node[]` did.
    fn reconstruct_path(&self, to: u32) -> Path {
        let mut count = 0;
        let mut n = Some(to);
        while let Some(i) = n {
            count += 1;
            n = self.node(i).came_from;
        }
        let mut nodes = vec![(0, 0, 0); count];
        let mut n = Some(to);
        for slot in nodes.iter_mut().rev() {
            let node = self.node(n.expect("counted"));
            *slot = (node.x, node.y, node.z);
            n = node.came_from;
        }
        Path::new(nodes)
    }
}
