//! `world.level.pathfinder.BinaryHeap`: the open set of a path search, a binary min-heap on `f` that keeps each
//! node's place in it. Ties fall as Java's `upHeap` and `downHeap` let them, which decides which of two equally good
//! paths is found.

use super::node::Node;

/// See the module docs. It holds indices into the search's node list.
#[derive(Default, Debug)]
pub struct BinaryHeap {
    heap: Vec<u32>,
}

impl BinaryHeap {
    pub fn new() -> Self {
        BinaryHeap { heap: Vec::with_capacity(1024) }
    }

    /// `insert`. Java threw if the node was in the heap already.
    pub fn insert(&mut self, nodes: &mut [Node], node: u32) {
        assert!(nodes[node as usize].heap_idx < 0, "OW KNOWS!");
        let size = self.heap.len();
        self.heap.push(node);
        nodes[node as usize].heap_idx = size as i32;
        self.up_heap(nodes, size);
    }

    pub fn clear(&mut self) {
        self.heap.clear();
    }

    /// `pop`: the node with the lowest `f`.
    pub fn pop(&mut self, nodes: &mut [Node]) -> u32 {
        let popped = self.heap[0];
        let last = self.heap.pop().expect("a non-empty heap");
        if !self.heap.is_empty() {
            self.heap[0] = last;
            self.down_heap(nodes, 0);
        }
        nodes[popped as usize].heap_idx = -1;
        popped
    }

    /// `changeCost`.
    pub fn change_cost(&mut self, nodes: &mut [Node], node: u32, new_cost: f32) {
        let n = &mut nodes[node as usize];
        let old_cost = n.f;
        n.f = new_cost;
        let idx = n.heap_idx as usize;
        if new_cost < old_cost {
            self.up_heap(nodes, idx);
        } else {
            self.down_heap(nodes, idx);
        }
    }

    fn up_heap(&mut self, nodes: &mut [Node], mut idx: usize) {
        let node = self.heap[idx];
        let cost = nodes[node as usize].f;
        while idx > 0 {
            let parent_idx = (idx - 1) >> 1;
            let parent = self.heap[parent_idx];
            if !(cost < nodes[parent as usize].f) {
                break;
            }
            self.heap[idx] = parent;
            nodes[parent as usize].heap_idx = idx as i32;
            idx = parent_idx;
        }
        self.heap[idx] = node;
        nodes[node as usize].heap_idx = idx as i32;
    }

    fn down_heap(&mut self, nodes: &mut [Node], mut idx: usize) {
        let node = self.heap[idx];
        let cost = nodes[node as usize].f;
        let size = self.heap.len();
        loop {
            let left_idx = 1 + (idx << 1);
            let right_idx = left_idx + 1;
            if left_idx >= size {
                break;
            }
            let left_node = self.heap[left_idx];
            let left_cost = nodes[left_node as usize].f;
            let (right_node, right_cost) = if right_idx >= size {
                (None, f32::INFINITY)
            } else {
                let r = self.heap[right_idx];
                (Some(r), nodes[r as usize].f)
            };
            if left_cost < right_cost {
                if !(left_cost < cost) {
                    break;
                }
                self.heap[idx] = left_node;
                nodes[left_node as usize].heap_idx = idx as i32;
                idx = left_idx;
            } else {
                if !(right_cost < cost) {
                    break;
                }
                // Java read a null right node here only when both costs were infinite, and then broke out above.
                let right_node = right_node.expect("a right child");
                self.heap[idx] = right_node;
                nodes[right_node as usize].heap_idx = idx as i32;
                idx = right_idx;
            }
        }
        self.heap[idx] = node;
        nodes[node as usize].heap_idx = idx as i32;
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }
}
