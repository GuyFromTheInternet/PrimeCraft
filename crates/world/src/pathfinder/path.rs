//! `world.level.pathfinder.Path`: a found path, the blocks to walk through in order, and how far along it a mob is.

use pc_core::Vec3;

/// See the module docs. The nodes are their places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Path {
    nodes: Vec<(i32, i32, i32)>,
    /// `length`.
    pub length: i32,
    pos: i32,
}

impl Path {
    pub fn new(nodes: Vec<(i32, i32, i32)>) -> Self {
        let length = nodes.len() as i32;
        Path { nodes, length, pos: 0 }
    }

    /// `next`.
    pub fn next(&mut self) {
        self.pos += 1;
    }

    /// `isDone`.
    pub fn is_done(&self) -> bool {
        self.pos >= self.nodes.len() as i32
    }

    /// `last`.
    pub fn last(&self) -> Option<(i32, i32, i32)> {
        self.nodes.last().copied()
    }

    /// The places, in order.
    pub fn nodes(&self) -> &[(i32, i32, i32)] {
        &self.nodes
    }

    /// `current(e)`: the middle of the current node for an entity `bb_width` wide.
    pub fn current(&self, bb_width: f32) -> Vec3 {
        let (nx, ny, nz) = self.nodes[self.pos as usize];
        let half = ((bb_width + 1.0) as i32) as f64 * 0.5;
        Vec3::new(nx as f64 + half, ny as f64, nz as f64 + half)
    }
}
