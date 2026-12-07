//! `world.level.LightUpdate`'s box, and `Level.updateLight`'s queue of them: what the chunk code asks to be lit again,
//! waiting for [`Level::update_lights`](crate::level::Level::update_lights).
//!
//! b1.7.3 recomputed each box block by block when its turn came (`LightUpdate.update`), and spread changes by asking
//! for more boxes. Here a box only says where the light may have gone wrong: the engine ([`super::engine`]) checks
//! each place in it against the rule and spreads the changes breadth first. The queue keeps Java's joining of a new
//! box into one of the last five (`expandToContain`), so it holds as many boxes as b1.7.3's did and
//! [`LightQueue::len`] is Java's `getPendingLightUpdates`.

use super::LightLayer;

/// A box of places whose light may be wrong, inclusive at both ends.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LightUpdate {
    pub layer: LightLayer,
    pub x0: i32,
    pub y0: i32,
    pub z0: i32,
    pub x1: i32,
    pub y1: i32,
    pub z1: i32,
}

impl LightUpdate {
    pub const fn new(layer: LightLayer, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) -> Self {
        LightUpdate { layer, x0, y0, z0, x1, y1, z1 }
    }

    /// `expandToContain`: whether this box takes in the other one, growing to do so when the other reaches at most one
    /// block beyond it and the "volume" grows by at most 2. b1.7.3 measured volume as the product of the box's
    /// differences (`x1 - x0`, not its size), so a box one block thick has none and takes in any neighbour within a
    /// block that is also one block thick that way: kept, as it decides how many boxes the queue holds.
    pub fn expand_to_contain(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) -> bool {
        if x0 >= self.x0 && y0 >= self.y0 && z0 >= self.z0 && x1 <= self.x1 && y1 <= self.y1 && z1 <= self.z1 {
            return true;
        }
        let r = 1;
        if x0 >= self.x0 - r
            && y0 >= self.y0 - r
            && z0 >= self.z0 - r
            && x1 <= self.x1 + r
            && y1 <= self.y1 + r
            && z1 <= self.z1 + r
        {
            let xs = self.x1 - self.x0;
            let ys = self.y1 - self.y0;
            let zs = self.z1 - self.z0;
            let (x0, y0, z0) = (x0.min(self.x0), y0.min(self.y0), z0.min(self.z0));
            let (x1, y1, z1) = (x1.max(self.x1), y1.max(self.y1), z1.max(self.z1));
            let xs2 = x1 - x0;
            let ys2 = y1 - y0;
            let zs2 = z1 - z0;
            let os = xs.wrapping_mul(ys).wrapping_mul(zs);
            let ns = xs2.wrapping_mul(ys2).wrapping_mul(zs2);
            if ns.wrapping_sub(os) <= 2 {
                *self = LightUpdate::new(self.layer, x0, y0, z0, x1, y1, z1);
                return true;
            }
        }
        false
    }
}

/// `Level.lightUpdates`: the boxes asked for since the engine last ran.
#[derive(Default)]
pub struct LightQueue {
    boxes: Vec<LightUpdate>,
}

impl LightQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// The join and the add of `Level.updateLight(..., join = true)`: the box goes into one of the last five boxes of
    /// its layer that can take it in, or on the end.
    pub fn push(&mut self, update: LightUpdate) {
        let count = self.boxes.len();
        let to_check = count.min(5);
        for i in 0..to_check {
            let last = &mut self.boxes[count - i - 1];
            if last.layer == update.layer
                && last.expand_to_contain(update.x0, update.y0, update.z0, update.x1, update.y1, update.z1)
            {
                return;
            }
        }
        self.boxes.push(update);
    }

    /// Takes the last box off: `lightUpdates.remove(size - 1)`, as b1.7.3's drain took them.
    pub fn pop(&mut self) -> Option<LightUpdate> {
        self.boxes.pop()
    }

    pub fn len(&self) -> usize {
        self.boxes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }

    pub fn boxes(&self) -> &[LightUpdate] {
        &self.boxes
    }

    pub fn clear(&mut self) {
        self.boxes.clear();
    }

    /// Takes the boxes out, leaving the queue empty with its capacity.
    pub(crate) fn swap_out(&mut self, into: &mut Vec<LightUpdate>) {
        into.clear();
        std::mem::swap(&mut self.boxes, into);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thin_boxes_join_and_thick_ones_do_not() {
        let mut q = LightQueue::new();
        // One column after another along z: each is one block thick in x, so the box grows along z.
        for z in 0..10 {
            q.push(LightUpdate::new(LightLayer::Sky, 5, 0, z, 5, 127, z));
        }
        assert_eq!(q.len(), 1);
        assert_eq!(q.boxes()[0], LightUpdate::new(LightLayer::Sky, 5, 0, 0, 5, 127, 9));
        // The next column over in x would give the box volume: a new box.
        q.push(LightUpdate::new(LightLayer::Sky, 6, 0, 0, 6, 127, 0));
        assert_eq!(q.len(), 2);
        // Another layer never joins.
        q.push(LightUpdate::new(LightLayer::Block, 6, 0, 0, 6, 127, 0));
        assert_eq!(q.len(), 3);
        // A box already inside one of the last five joins it.
        q.push(LightUpdate::new(LightLayer::Sky, 5, 3, 4, 5, 5, 4));
        assert_eq!(q.len(), 3);
    }

    #[test]
    fn a_three_by_three_box_takes_in_a_neighbouring_point_only_when_thin() {
        let mut b = LightUpdate::new(LightLayer::Block, 0, 0, 0, 2, 2, 2);
        // Volume 8 grows to 3 * 2 * 2 = 12: too much.
        assert!(!b.expand_to_contain(3, 1, 1, 3, 1, 1));
        let mut flat = LightUpdate::new(LightLayer::Block, 0, 5, 0, 2, 5, 2);
        // Volume 0 grows to 0 + 2 * 1 * 2 = 4: too much as well.
        assert!(!flat.expand_to_contain(1, 6, 1, 1, 6, 1));
        let mut column = LightUpdate::new(LightLayer::Block, 4, 0, 4, 4, 9, 4);
        assert!(column.expand_to_contain(4, 10, 4, 4, 10, 4));
        assert_eq!(column, LightUpdate::new(LightLayer::Block, 4, 0, 4, 4, 10, 4));
    }
}
