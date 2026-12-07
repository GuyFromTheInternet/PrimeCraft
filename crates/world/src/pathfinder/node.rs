//! `world.level.pathfinder.Node`: one block a path can pass through, with its A* costs.

use pc_core::mth;

/// A node of a search. Nodes live in the search's list; `came_from` and the heap refer to them by index.
#[derive(Copy, Clone, Debug)]
pub struct Node {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub(crate) hash: i32,
    /// `heapIdx`: its place in the open set, or -1.
    pub(crate) heap_idx: i32,
    pub(crate) g: f32,
    pub(crate) h: f32,
    pub(crate) f: f32,
    pub(crate) came_from: Option<u32>,
    pub closed: bool,
}

impl Node {
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Node {
            x,
            y,
            z,
            hash: create_hash(x, y, z),
            heap_idx: -1,
            g: 0.0,
            h: 0.0,
            f: 0.0,
            came_from: None,
            closed: false,
        }
    }

    /// `distanceTo`: in floats.
    pub fn distance_to(&self, to: &Node) -> f32 {
        let xd = (to.x - self.x) as f32;
        let yd = (to.y - self.y) as f32;
        let zd = (to.z - self.z) as f32;
        mth::sqrt(xd * xd + yd * yd + zd * zd)
    }

    /// `equals`: the same hash and the same place.
    pub fn same_place(&self, other: &Node) -> bool {
        self.hash == other.hash && self.x == other.x && self.y == other.y && self.z == other.z
    }

    /// `inOpenSet`.
    pub fn in_open_set(&self) -> bool {
        self.heap_idx >= 0
    }
}

/// `Node.createHash`: the search finds nodes by this alone, so two places with the same hash share a node, as in
/// Java. (Within one search's reach no two places collide.)
pub fn create_hash(x: i32, y: i32, z: i32) -> i32 {
    y & 0xFF
        | (x & 32767) << 8
        | (z & 32767).wrapping_shl(24)
        | if x < 0 { i32::MIN } else { 0 }
        | if z < 0 { 32768 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_javas() {
        assert_eq!(create_hash(0, 64, 0), 64);
        assert_eq!(create_hash(1, 2, 3), 2 | 1 << 8 | 3 << 24);
        // A negative x sets the sign bit; a negative z sets bit 15, which x's bit 7 also uses.
        assert_eq!(create_hash(-1, 0, 0), (32767 << 8) | i32::MIN);
        assert_eq!(create_hash(0, 0, -1), (255 << 24) | 32768);
        assert_eq!(create_hash(128, 7, 0), create_hash(0, 7, -256));
    }
}
