//! A set that iterates in the order Java's `java.util.HashSet` did (JDK 8 and later, as JDK 25 runs it).
//!
//! b1.7.3 walked some sets whose order shows in the world: `Level.chunksToPoll`, the chunks whose blocks tick at
//! random, takes its random picks chunk by chunk in that order. This set gives the same order for the same keys added
//! in the same order. It keeps what the order depends on:
//! - the table never shrinks: `clear` empties the bins and keeps their number, so a set that once held many keys
//!   iterates as a big table;
//! - a bin is a list in insertion order until it holds 9 keys in a table of 64 bins or more, when it becomes a
//!   red-black tree. Iteration then follows the tree's node list, in which a new key goes just after its parent and
//!   the root moves to the front;
//! - resizing splits each bin into two, keeping the order, and turns trees of 6 keys or fewer back into lists.
//!
//! Keys equal in hash but not in value would make Java break the tie by identity hash, which no port can follow. The
//! keys used here (`ChunkPos`, whose PrimeCraft hash is unique within ±32,767) never do; such a key panics.

/// A key with Java's `hashCode`.
pub trait JavaHash: Eq + Copy {
    fn java_hash_code(&self) -> i32;
}

impl JavaHash for i32 {
    /// `Integer.hashCode`: the value.
    fn java_hash_code(&self) -> i32 {
        *self
    }
}

impl JavaHash for pc_core::pos::ChunkPos {
    /// PrimeCraft's `ChunkPos.hashCode`.
    fn java_hash_code(&self) -> i32 {
        pc_core::pos::ChunkPos::java_hash(self.x, self.z)
    }
}

const NIL: u32 = u32::MAX;
const DEFAULT_CAPACITY: usize = 16;
const TREEIFY_THRESHOLD: usize = 8;
const UNTREEIFY_THRESHOLD: usize = 6;
const MIN_TREEIFY_CAPACITY: usize = 64;

#[derive(Clone, Copy)]
struct Node<K> {
    hash: i32,
    key: K,
    next: u32,
    // The tree links, used while the node's bin is a tree.
    tree: bool,
    parent: u32,
    left: u32,
    right: u32,
    prev: u32,
    red: bool,
}

/// See the module docs.
#[derive(Clone)]
pub struct JavaHashSet<K: JavaHash> {
    nodes: Vec<Node<K>>,
    /// Nodes of removed keys, to reuse.
    free: Vec<u32>,
    table: Vec<u32>,
    threshold: usize,
    size: usize,
}

impl<K: JavaHash> Default for JavaHashSet<K> {
    fn default() -> Self {
        Self::new()
    }
}

/// `HashMap.hash(key)`: the hash with its high half folded into the low.
fn spread(h: i32) -> i32 {
    h ^ ((h as u32) >> 16) as i32
}

impl<K: JavaHash> JavaHashSet<K> {
    /// `new HashSet<>()`: no table until the first key.
    pub fn new() -> Self {
        JavaHashSet { nodes: Vec::new(), free: Vec::new(), table: Vec::new(), threshold: 0, size: 0 }
    }

    pub fn len(&self) -> usize {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// The number of bins, which only grows.
    pub fn capacity(&self) -> usize {
        self.table.len()
    }

    /// `clear()`: the keys go; the table keeps its size.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.free.clear();
        self.table.iter_mut().for_each(|b| *b = NIL);
        self.size = 0;
    }

    pub fn contains(&self, key: &K) -> bool {
        if self.table.is_empty() {
            return false;
        }
        let h = spread(key.java_hash_code());
        let mut e = self.table[(self.table.len() - 1) & h as usize];
        while e != NIL {
            let n = &self.nodes[e as usize];
            if n.hash == h && n.key == *key {
                return true;
            }
            e = n.next;
        }
        false
    }

    /// The keys in Java's iteration order.
    pub fn iter(&self) -> impl Iterator<Item = K> + '_ {
        self.table.iter().flat_map(move |&head| {
            let mut e = head;
            std::iter::from_fn(move || {
                if e == NIL {
                    return None;
                }
                let n = &self.nodes[e as usize];
                e = n.next;
                Some(n.key)
            })
        })
    }

    /// `add(key)`: true if the key was not there.
    pub fn insert(&mut self, key: K) -> bool {
        let h = spread(key.java_hash_code());
        if self.table.is_empty() {
            self.resize();
        }
        let n = self.table.len();
        let i = (n - 1) & h as usize;
        let p = self.table[i];
        if p == NIL {
            self.table[i] = self.new_node(h, key, NIL);
        } else {
            let first = self.nodes[p as usize];
            if first.hash == h && first.key == key {
                return false;
            }
            if first.tree {
                if !self.put_tree_val(i, h, key) {
                    return false;
                }
            } else {
                let mut p = p;
                let mut bin_count = 0;
                loop {
                    let e = self.nodes[p as usize].next;
                    if e == NIL {
                        let x = self.new_node(h, key, NIL);
                        self.nodes[p as usize].next = x;
                        if bin_count >= TREEIFY_THRESHOLD - 1 {
                            self.treeify_bin(h);
                        }
                        break;
                    }
                    let en = &self.nodes[e as usize];
                    if en.hash == h && en.key == key {
                        return false;
                    }
                    p = e;
                    bin_count += 1;
                }
            }
        }
        self.size += 1;
        if self.size > self.threshold {
            self.resize();
        }
        true
    }

    /// `remove(key)`: true if the key was there. A list bin keeps Java's order exactly. A tree bin loses the key from
    /// its node list as Java's did, but its tree is rebuilt from that list rather than rebalanced as Java's
    /// `removeTreeNode` would, so later keys in that bin may land in other places of its order.
    pub fn remove(&mut self, key: &K) -> bool {
        if self.table.is_empty() {
            return false;
        }
        let h = spread(key.java_hash_code());
        let index = (self.table.len() - 1) & h as usize;
        let mut prev = NIL;
        let mut e = self.table[index];
        while e != NIL {
            let n = self.nodes[e as usize];
            if n.hash == h && n.key == *key {
                if prev == NIL {
                    self.table[index] = n.next;
                } else {
                    self.nodes[prev as usize].next = n.next;
                }
                self.size -= 1;
                self.free.push(e);
                let head = self.table[index];
                if n.tree && head != NIL {
                    let mut count = 0;
                    let mut p = NIL;
                    let mut c = head;
                    while c != NIL {
                        self.nodes[c as usize].prev = p;
                        p = c;
                        c = self.nodes[c as usize].next;
                        count += 1;
                    }
                    if count <= UNTREEIFY_THRESHOLD {
                        self.untreeify(head);
                    } else {
                        self.treeify(head);
                    }
                }
                return true;
            }
            prev = e;
            e = n.next;
        }
        false
    }

    fn new_node(&mut self, hash: i32, key: K, next: u32) -> u32 {
        let node = Node { hash, key, next, tree: false, parent: NIL, left: NIL, right: NIL, prev: NIL, red: false };
        if let Some(i) = self.free.pop() {
            self.nodes[i as usize] = node;
            return i;
        }
        self.nodes.push(node);
        (self.nodes.len() - 1) as u32
    }

    fn resize(&mut self) {
        let old_cap = self.table.len();
        let (new_cap, new_thr) =
            if old_cap > 0 { (old_cap * 2, self.threshold * 2) } else { (DEFAULT_CAPACITY, DEFAULT_CAPACITY * 3 / 4) };
        self.threshold = new_thr;
        let old = std::mem::replace(&mut self.table, vec![NIL; new_cap]);
        for (j, &e) in old.iter().enumerate() {
            if e == NIL {
                continue;
            }
            let node = self.nodes[e as usize];
            if node.next == NIL {
                self.table[(new_cap - 1) & node.hash as usize] = e;
            } else if node.tree {
                self.split(e, j, old_cap);
            } else {
                let (mut lo_head, mut lo_tail, mut hi_head, mut hi_tail) = (NIL, NIL, NIL, NIL);
                let mut e = e;
                while e != NIL {
                    let next = self.nodes[e as usize].next;
                    if self.nodes[e as usize].hash as usize & old_cap == 0 {
                        if lo_tail == NIL {
                            lo_head = e;
                        } else {
                            self.nodes[lo_tail as usize].next = e;
                        }
                        lo_tail = e;
                    } else {
                        if hi_tail == NIL {
                            hi_head = e;
                        } else {
                            self.nodes[hi_tail as usize].next = e;
                        }
                        hi_tail = e;
                    }
                    e = next;
                }
                if lo_tail != NIL {
                    self.nodes[lo_tail as usize].next = NIL;
                    self.table[j] = lo_head;
                }
                if hi_tail != NIL {
                    self.nodes[hi_tail as usize].next = NIL;
                    self.table[j + old_cap] = hi_head;
                }
            }
        }
    }

    /// `treeifyBin`: a small table grows instead.
    fn treeify_bin(&mut self, hash: i32) {
        let n = self.table.len();
        if n < MIN_TREEIFY_CAPACITY {
            self.resize();
            return;
        }
        let index = (n - 1) & hash as usize;
        let mut e = self.table[index];
        let mut prev = NIL;
        while e != NIL {
            let node = &mut self.nodes[e as usize];
            node.tree = true;
            node.prev = prev;
            node.parent = NIL;
            node.left = NIL;
            node.right = NIL;
            prev = e;
            e = node.next;
        }
        let head = self.table[index];
        self.treeify(head);
    }

    /// `TreeNode.treeify`: builds the tree from the bin's list, in list order, then moves the root to the front.
    fn treeify(&mut self, head: u32) {
        let mut root = NIL;
        let mut x = head;
        while x != NIL {
            let next = self.nodes[x as usize].next;
            self.nodes[x as usize].left = NIL;
            self.nodes[x as usize].right = NIL;
            if root == NIL {
                self.nodes[x as usize].parent = NIL;
                self.nodes[x as usize].red = false;
                root = x;
            } else {
                let h = self.nodes[x as usize].hash;
                let mut p = root;
                loop {
                    let dir = self.dir(p, h, x);
                    let xp = p;
                    p = if dir <= 0 { self.nodes[p as usize].left } else { self.nodes[p as usize].right };
                    if p == NIL {
                        self.nodes[x as usize].parent = xp;
                        if dir <= 0 {
                            self.nodes[xp as usize].left = x;
                        } else {
                            self.nodes[xp as usize].right = x;
                        }
                        root = self.balance_insertion(root, x);
                        break;
                    }
                }
            }
            x = next;
        }
        self.move_root_to_front(root);
    }

    /// The side of `p` a node of hash `h` goes. Equal hashes of different keys are the tie Java broke by identity.
    fn dir(&self, p: u32, h: i32, x: u32) -> i32 {
        let ph = self.nodes[p as usize].hash;
        if ph > h {
            -1
        } else if ph < h {
            1
        } else {
            panic!("JavaHashSet: keys {p} and {x} share a hash; Java broke the tie by identity hash");
        }
    }

    /// `putTreeVal`: false if the key is there.
    fn put_tree_val(&mut self, index: usize, h: i32, key: K) -> bool {
        let root = self.table[index];
        let mut p = root;
        loop {
            let pn = self.nodes[p as usize];
            let dir = if pn.hash > h {
                -1
            } else if pn.hash < h {
                1
            } else if pn.key == key {
                return false;
            } else {
                panic!("JavaHashSet: two keys share a hash; Java broke the tie by identity hash");
            };
            let xp = p;
            p = if dir <= 0 { pn.left } else { pn.right };
            if p == NIL {
                let xpn = self.nodes[xp as usize].next;
                let x = self.new_node(h, key, xpn);
                self.nodes[x as usize].tree = true;
                if dir <= 0 {
                    self.nodes[xp as usize].left = x;
                } else {
                    self.nodes[xp as usize].right = x;
                }
                self.nodes[xp as usize].next = x;
                self.nodes[x as usize].parent = xp;
                self.nodes[x as usize].prev = xp;
                if xpn != NIL {
                    self.nodes[xpn as usize].prev = x;
                }
                let root = self.balance_insertion(root, x);
                self.move_root_to_front(root);
                return true;
            }
        }
    }

    fn move_root_to_front(&mut self, root: u32) {
        if root == NIL || self.table.is_empty() {
            return;
        }
        let index = (self.table.len() - 1) & self.nodes[root as usize].hash as usize;
        let first = self.table[index];
        if root != first {
            self.table[index] = root;
            let rp = self.nodes[root as usize].prev;
            let rn = self.nodes[root as usize].next;
            if rn != NIL {
                self.nodes[rn as usize].prev = rp;
            }
            if rp != NIL {
                self.nodes[rp as usize].next = rn;
            }
            if first != NIL {
                self.nodes[first as usize].prev = root;
            }
            self.nodes[root as usize].next = first;
            self.nodes[root as usize].prev = NIL;
        }
    }

    fn balance_insertion(&mut self, mut root: u32, mut x: u32) -> u32 {
        self.nodes[x as usize].red = true;
        loop {
            let mut xp = self.nodes[x as usize].parent;
            if xp == NIL {
                self.nodes[x as usize].red = false;
                return x;
            }
            if !self.nodes[xp as usize].red {
                return root;
            }
            let mut xpp = self.nodes[xp as usize].parent;
            if xpp == NIL {
                return root;
            }
            let xppl = self.nodes[xpp as usize].left;
            if xp == xppl {
                let xppr = self.nodes[xpp as usize].right;
                if xppr != NIL && self.nodes[xppr as usize].red {
                    self.nodes[xppr as usize].red = false;
                    self.nodes[xp as usize].red = false;
                    self.nodes[xpp as usize].red = true;
                    x = xpp;
                } else {
                    if x == self.nodes[xp as usize].right {
                        x = xp;
                        root = self.rotate_left(root, x);
                        xp = self.nodes[x as usize].parent;
                        xpp = if xp == NIL { NIL } else { self.nodes[xp as usize].parent };
                    }
                    if xp != NIL {
                        self.nodes[xp as usize].red = false;
                        if xpp != NIL {
                            self.nodes[xpp as usize].red = true;
                            root = self.rotate_right(root, xpp);
                        }
                    }
                }
            } else if xppl != NIL && self.nodes[xppl as usize].red {
                self.nodes[xppl as usize].red = false;
                self.nodes[xp as usize].red = false;
                self.nodes[xpp as usize].red = true;
                x = xpp;
            } else {
                if x == self.nodes[xp as usize].left {
                    x = xp;
                    root = self.rotate_right(root, x);
                    xp = self.nodes[x as usize].parent;
                    xpp = if xp == NIL { NIL } else { self.nodes[xp as usize].parent };
                }
                if xp != NIL {
                    self.nodes[xp as usize].red = false;
                    if xpp != NIL {
                        self.nodes[xpp as usize].red = true;
                        root = self.rotate_left(root, xpp);
                    }
                }
            }
        }
    }

    fn rotate_left(&mut self, mut root: u32, p: u32) -> u32 {
        if p == NIL {
            return root;
        }
        let r = self.nodes[p as usize].right;
        if r == NIL {
            return root;
        }
        let rl = self.nodes[r as usize].left;
        self.nodes[p as usize].right = rl;
        if rl != NIL {
            self.nodes[rl as usize].parent = p;
        }
        let pp = self.nodes[p as usize].parent;
        self.nodes[r as usize].parent = pp;
        if pp == NIL {
            root = r;
            self.nodes[r as usize].red = false;
        } else if self.nodes[pp as usize].left == p {
            self.nodes[pp as usize].left = r;
        } else {
            self.nodes[pp as usize].right = r;
        }
        self.nodes[r as usize].left = p;
        self.nodes[p as usize].parent = r;
        root
    }

    fn rotate_right(&mut self, mut root: u32, p: u32) -> u32 {
        if p == NIL {
            return root;
        }
        let l = self.nodes[p as usize].left;
        if l == NIL {
            return root;
        }
        let lr = self.nodes[l as usize].right;
        self.nodes[p as usize].left = lr;
        if lr != NIL {
            self.nodes[lr as usize].parent = p;
        }
        let pp = self.nodes[p as usize].parent;
        self.nodes[l as usize].parent = pp;
        if pp == NIL {
            root = l;
            self.nodes[l as usize].red = false;
        } else if self.nodes[pp as usize].right == p {
            self.nodes[pp as usize].right = l;
        } else {
            self.nodes[pp as usize].left = l;
        }
        self.nodes[l as usize].right = p;
        self.nodes[p as usize].parent = l;
        root
    }

    /// `TreeNode.split`: a tree bin of the old table into its two bins of the new one.
    fn split(&mut self, b: u32, index: usize, bit: usize) {
        let (mut lo_head, mut lo_tail, mut hi_head, mut hi_tail) = (NIL, NIL, NIL, NIL);
        let (mut lc, mut hc) = (0, 0);
        let mut e = b;
        while e != NIL {
            let next = self.nodes[e as usize].next;
            self.nodes[e as usize].next = NIL;
            if self.nodes[e as usize].hash as usize & bit == 0 {
                self.nodes[e as usize].prev = lo_tail;
                if lo_tail == NIL {
                    lo_head = e;
                } else {
                    self.nodes[lo_tail as usize].next = e;
                }
                lo_tail = e;
                lc += 1;
            } else {
                self.nodes[e as usize].prev = hi_tail;
                if hi_tail == NIL {
                    hi_head = e;
                } else {
                    self.nodes[hi_tail as usize].next = e;
                }
                hi_tail = e;
                hc += 1;
            }
            e = next;
        }
        if lo_head != NIL {
            if lc <= UNTREEIFY_THRESHOLD {
                self.untreeify(lo_head);
                self.table[index] = lo_head;
            } else {
                self.table[index] = lo_head;
                if hi_head != NIL {
                    self.treeify(lo_head);
                }
            }
        }
        if hi_head != NIL {
            if hc <= UNTREEIFY_THRESHOLD {
                self.untreeify(hi_head);
                self.table[index + bit] = hi_head;
            } else {
                self.table[index + bit] = hi_head;
                if lo_head != NIL {
                    self.treeify(hi_head);
                }
            }
        }
    }

    /// `untreeify`: the bin back to a plain list, in its node order.
    fn untreeify(&mut self, head: u32) {
        let mut e = head;
        while e != NIL {
            let node = &mut self.nodes[e as usize];
            node.tree = false;
            node.parent = NIL;
            node.left = NIL;
            node.right = NIL;
            node.prev = NIL;
            node.red = false;
            e = node.next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_core::pos::ChunkPos;

    #[test]
    fn keeps_keys_once_and_grows() {
        let mut set = JavaHashSet::new();
        for x in -9..=9 {
            for z in -9..=9 {
                assert!(set.insert(ChunkPos::new(x, z)));
            }
        }
        assert!(!set.insert(ChunkPos::new(0, 0)));
        assert_eq!(set.len(), 361);
        assert_eq!(set.capacity(), 512);
        let mut keys: Vec<_> = set.iter().collect();
        assert_eq!(keys.len(), 361);
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), 361);
        set.clear();
        assert_eq!(set.capacity(), 512);
        assert!(set.is_empty());
        assert!(!set.contains(&ChunkPos::new(0, 0)));
    }

    #[test]
    fn small_plain_bins_iterate_by_bin_then_insertion() {
        let mut set = JavaHashSet::new();
        // Hashes 1, 17 and 2 in a table of 16: bins 1 (1, 17) and 2.
        set.insert(ChunkPos::new(0, 17));
        set.insert(ChunkPos::new(0, 2));
        set.insert(ChunkPos::new(0, 1));
        let keys: Vec<_> = set.iter().collect();
        assert_eq!(keys, vec![ChunkPos::new(0, 17), ChunkPos::new(0, 1), ChunkPos::new(0, 2)]);
    }
}
