//! `java.util.HashSet`, laid out as JDK 8 to 25 lay out the `HashMap` behind it, so that it iterates in Java's order:
//! an explosion's blocks (`HashSet<TilePos>`), the spawner's chunks (`HashSet<ChunkPos>`), and any other set of keys
//! with a [`JavaHash`]. (Java: `java.util.HashSet`, `java.util.HashMap`.)
//!
//! The order shows in the game. An explosion drops its blocks and draws its particles in this order, and the spawner
//! visits its chunks in it, drawing from the level's random at each. What decides it:
//! - the bucket: the key's `hashCode()` spread by `h ^ (h >>> 16)`, masked by the table size;
//! - the table: 16 buckets on the first add, doubling when the size passes 0.75 of it, or when a bucket reaches nine
//!   entries while the table is smaller than 64. `clear()` keeps the table;
//! - within a bucket, insertion order, kept through every resize;
//! - a bucket that reaches nine entries in a table of 64 or more becomes a red-black tree, whose list order is no
//!   longer insertion order: new nodes go after their tree parent, and the root moves to the front.
//!
//! The spawner's chunk set makes trees all the time: a chunk's bucket is `(x ^ z) & (n - 1)`, so the 289 chunks round
//! a player crowd into a few dozen buckets. So the tree is ported statement by statement, as `pc_nbt::java_map` ports
//! it for string keys, with removal as well.
//!
//! One difference: two different keys with the same hash code fall back on `System.identityHashCode` in Java's tree,
//! which differs from run to run; here the newer key always goes left, as if its identity hash were the smaller. The
//! sets the game keeps never meet it: block positions within an explosion's reach, and chunk positions under 32768,
//! never share a hash code.

use pc_core::pos::{BlockPos, ChunkPos};

const NIL: u32 = u32::MAX;
const DEFAULT_INITIAL_CAPACITY: usize = 16;
const MAXIMUM_CAPACITY: usize = 1 << 30;
const TREEIFY_THRESHOLD: usize = 8;
const UNTREEIFY_THRESHOLD: usize = 6;
const MIN_TREEIFY_CAPACITY: usize = 64;

/// A key with Java's `hashCode()`.
pub trait JavaHash: Copy + Eq {
    fn java_hash_code(&self) -> i32;
}

/// `Integer.hashCode()`: the value.
impl JavaHash for i32 {
    #[inline]
    fn java_hash_code(&self) -> i32 {
        *self
    }
}

/// A block position hashes as b1.7.3's `TilePos`, the class it kept in hash sets: `x * 8976890 + y * 981131 + z`.
impl JavaHash for BlockPos {
    #[inline]
    fn java_hash_code(&self) -> i32 {
        crate::chunk::tile_pos_map::tile_pos_hash(*self)
    }
}

/// `ChunkPos.hashCode()`.
impl JavaHash for ChunkPos {
    #[inline]
    fn java_hash_code(&self) -> i32 {
        ChunkPos::java_hash(self.x, self.z)
    }
}

/// `HashMap.hash(key)`: the hash code with its high half folded into the low.
#[inline]
fn spread(h: i32) -> i32 {
    h ^ ((h as u32) >> 16) as i32
}

/// One `HashMap.Node`, with the extra fields of a `TreeNode`; `tree` is Java's `instanceof TreeNode`.
#[derive(Clone, Copy, Debug)]
struct Node<K> {
    key: K,
    hash: i32,
    next: u32,
    parent: u32,
    left: u32,
    right: u32,
    prev: u32,
    red: bool,
    tree: bool,
}

/// See the module docs. Nodes live in an arena and point at each other by index, as Java's point by reference.
#[derive(Clone, Debug)]
pub struct JavaHashSet<K> {
    /// The buckets: the first node of each, or `NIL`. Empty until the first add, as Java's `table` is null.
    table: Vec<u32>,
    nodes: Vec<Node<K>>,
    /// Nodes of removed keys, for new keys to reuse.
    free: Vec<u32>,
    /// `size`: the keys held.
    size: usize,
    threshold: usize,
}

impl<K: JavaHash> Default for JavaHashSet<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: JavaHash> JavaHashSet<K> {
    /// `new HashSet<>()`: no table yet.
    pub const fn new() -> Self {
        Self { table: Vec::new(), nodes: Vec::new(), free: Vec::new(), size: 0, threshold: 0 }
    }

    pub fn len(&self) -> usize {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// The table's size (0 before the first add).
    pub fn capacity(&self) -> usize {
        self.table.len()
    }

    /// `clear()`: empty, keeping the table, so the next fill iterates as a table of this size does.
    pub fn clear(&mut self) {
        if self.size > 0 {
            self.table.fill(NIL);
        }
        self.nodes.clear();
        self.free.clear();
        self.size = 0;
    }

    /// The keys in Java's iteration order: bucket by bucket, each bucket's list in order.
    pub fn iter(&self) -> Iter<'_, K> {
        Iter { set: self, bucket: 0, node: NIL }
    }

    /// `contains(key)`.
    pub fn contains(&self, key: &K) -> bool {
        if self.table.is_empty() {
            return false;
        }
        let hash = spread(key.java_hash_code());
        let first = self.table[self.index_for(hash)];
        if first == NIL {
            return false;
        }
        if self.n(first).tree {
            let root = self.root_of(first);
            return self.find(root, hash, key) != NIL;
        }
        let mut e = first;
        while e != NIL {
            if self.matches(e, hash, key) {
                return true;
            }
            e = self.n(e).next;
        }
        false
    }

    /// `add(key)` (`HashMap.putVal`): whether the key was new. A key already there keeps its place.
    pub fn insert(&mut self, key: K) -> bool {
        let hash = spread(key.java_hash_code());
        if self.table.is_empty() {
            self.resize();
        }
        let i = self.index_for(hash);
        let first = self.table[i];
        if first == NIL {
            self.table[i] = self.new_node(key, hash, NIL);
        } else if self.matches(first, hash, &key) {
            return false;
        } else if self.n(first).tree {
            if !self.put_tree_val(first, hash, key) {
                return false;
            }
        } else {
            let mut p = first;
            let mut bin_count = 0;
            loop {
                let e = self.n(p).next;
                if e == NIL {
                    let node = self.new_node(key, hash, NIL);
                    self.m(p).next = node;
                    if bin_count >= TREEIFY_THRESHOLD - 1 {
                        self.treeify_bin(hash);
                    }
                    break;
                }
                if self.matches(e, hash, &key) {
                    return false;
                }
                p = e;
                bin_count += 1;
            }
        }
        self.size += 1;
        if self.size > self.threshold {
            self.resize();
        }
        true
    }

    /// `remove(key)` (`HashMap.removeNode`): whether the key was there. The other keys keep Java's order: a tree
    /// bucket is rebalanced as Java's is, or turned back into a list when it gets too small.
    pub fn remove(&mut self, key: &K) -> bool {
        if self.table.is_empty() {
            return false;
        }
        let hash = spread(key.java_hash_code());
        let index = self.index_for(hash);
        let mut p = self.table[index];
        if p == NIL {
            return false;
        }
        let mut node = NIL;
        if self.matches(p, hash, key) {
            node = p;
        } else {
            let mut e = self.n(p).next;
            if e != NIL {
                if self.n(p).tree {
                    let root = if self.n(p).parent != NIL { self.root_of(p) } else { p };
                    node = self.find(root, hash, key);
                } else {
                    while e != NIL {
                        if self.matches(e, hash, key) {
                            node = e;
                            break;
                        }
                        p = e;
                        e = self.n(e).next;
                    }
                }
            }
        }
        if node == NIL {
            return false;
        }
        if self.n(node).tree {
            self.remove_tree_node(node);
        } else if node == p {
            self.table[index] = self.n(node).next;
        } else {
            let next = self.n(node).next;
            self.m(p).next = next;
        }
        self.size -= 1;
        self.free.push(node);
        true
    }

    // ---- Nodes ----------------------------------------------------------------------------------------------------

    #[inline]
    fn n(&self, i: u32) -> &Node<K> {
        &self.nodes[i as usize]
    }

    #[inline]
    fn m(&mut self, i: u32) -> &mut Node<K> {
        &mut self.nodes[i as usize]
    }

    #[inline]
    fn matches(&self, i: u32, hash: i32, key: &K) -> bool {
        let n = self.n(i);
        n.hash == hash && n.key == *key
    }

    #[inline]
    fn index_for(&self, hash: i32) -> usize {
        (self.table.len() - 1) & hash as u32 as usize
    }

    /// `x != null && x.red`.
    #[inline]
    fn is_red(&self, i: u32) -> bool {
        i != NIL && self.n(i).red
    }

    fn new_node(&mut self, key: K, hash: i32, next: u32) -> u32 {
        let node = Node { key, hash, next, parent: NIL, left: NIL, right: NIL, prev: NIL, red: false, tree: false };
        if let Some(i) = self.free.pop() {
            self.nodes[i as usize] = node;
            return i;
        }
        self.nodes.push(node);
        (self.nodes.len() - 1) as u32
    }

    /// `tieBreakOrder(a, b)`, the tree order of two keys of one class with the same hash: Java compares identity hashes,
    /// here `a` always comes first (see the module docs).
    fn tie_break(_a: &K, _b: &K) -> i32 {
        -1
    }

    /// `resize()`: the first table, or twice the last, with every bucket split in order.
    fn resize(&mut self) {
        let old_cap = self.table.len();
        let old_thr = self.threshold;
        let new_cap;
        let mut new_thr = 0;
        if old_cap > 0 {
            if old_cap >= MAXIMUM_CAPACITY {
                self.threshold = i32::MAX as usize;
                return;
            }
            new_cap = old_cap << 1;
            if new_cap < MAXIMUM_CAPACITY && old_cap >= DEFAULT_INITIAL_CAPACITY {
                new_thr = old_thr << 1;
            }
        } else {
            new_cap = DEFAULT_INITIAL_CAPACITY;
            new_thr = (0.75f32 * DEFAULT_INITIAL_CAPACITY as f32) as usize;
        }
        if new_thr == 0 {
            let ft = new_cap as f32 * 0.75;
            new_thr = if new_cap < MAXIMUM_CAPACITY && ft < MAXIMUM_CAPACITY as f32 {
                ft as usize
            } else {
                i32::MAX as usize
            };
        }
        self.threshold = new_thr;
        let old_tab = std::mem::replace(&mut self.table, vec![NIL; new_cap]);
        for (j, &head) in old_tab.iter().enumerate() {
            if head == NIL {
                continue;
            }
            if self.n(head).next == NIL {
                let i = self.n(head).hash as u32 as usize & (new_cap - 1);
                self.table[i] = head;
            } else if self.n(head).tree {
                self.split(head, j, old_cap);
            } else {
                let (mut lo_head, mut lo_tail, mut hi_head, mut hi_tail) = (NIL, NIL, NIL, NIL);
                let mut e = head;
                while e != NIL {
                    let next = self.n(e).next;
                    if self.n(e).hash as u32 as usize & old_cap == 0 {
                        if lo_tail == NIL {
                            lo_head = e;
                        } else {
                            self.m(lo_tail).next = e;
                        }
                        lo_tail = e;
                    } else {
                        if hi_tail == NIL {
                            hi_head = e;
                        } else {
                            self.m(hi_tail).next = e;
                        }
                        hi_tail = e;
                    }
                    e = next;
                }
                if lo_tail != NIL {
                    self.m(lo_tail).next = NIL;
                    self.table[j] = lo_head;
                }
                if hi_tail != NIL {
                    self.m(hi_tail).next = NIL;
                    self.table[j + old_cap] = hi_head;
                }
            }
        }
    }

    /// `treeifyBin`: a bucket of nine or more becomes a tree, or the table grows while it is under 64.
    fn treeify_bin(&mut self, hash: i32) {
        if self.table.len() < MIN_TREEIFY_CAPACITY {
            self.resize();
            return;
        }
        let first = self.table[self.index_for(hash)];
        if first == NIL {
            return;
        }
        let mut tl = NIL;
        let mut e = first;
        while e != NIL {
            let node = self.m(e);
            node.tree = true;
            node.prev = tl;
            node.parent = NIL;
            node.left = NIL;
            node.right = NIL;
            node.red = false;
            tl = e;
            e = node.next;
        }
        self.treeify(first);
    }

    // ---- TreeNode -------------------------------------------------------------------------------------------------

    /// `TreeNode.root()`.
    fn root_of(&self, mut r: u32) -> u32 {
        loop {
            let p = self.n(r).parent;
            if p == NIL {
                return r;
            }
            r = p;
        }
    }

    /// `TreeNode.moveRootToFront`: the root becomes the first node of its bucket's list.
    fn move_root_to_front(&mut self, root: u32) {
        if root == NIL || self.table.is_empty() {
            return;
        }
        let index = self.index_for(self.n(root).hash);
        let first = self.table[index];
        if root != first {
            self.table[index] = root;
            let rp = self.n(root).prev;
            let rn = self.n(root).next;
            if rn != NIL {
                self.m(rn).prev = rp;
            }
            if rp != NIL {
                self.m(rp).next = rn;
            }
            if first != NIL {
                self.m(first).prev = root;
            }
            let r = self.m(root);
            r.next = first;
            r.prev = NIL;
        }
    }

    /// `TreeNode.find`: the node holding `k` in the subtree at `p`, or `NIL`.
    fn find(&self, mut p: u32, h: i32, k: &K) -> u32 {
        while p != NIL {
            let n = self.n(p);
            let (pl, pr) = (n.left, n.right);
            if n.hash > h {
                p = pl;
            } else if n.hash < h {
                p = pr;
            } else if n.key == *k {
                return p;
            } else if pl == NIL {
                p = pr;
            } else if pr == NIL {
                p = pl;
            } else {
                // Not `Comparable`: search the right side, then go left.
                let q = self.find(pr, h, k);
                if q != NIL {
                    return q;
                }
                p = pl;
            }
        }
        NIL
    }

    /// `TreeNode.treeify`: builds the tree from the list starting at `first`, in list order.
    fn treeify(&mut self, first: u32) {
        let mut root = NIL;
        let mut x = first;
        while x != NIL {
            let next = self.n(x).next;
            self.m(x).left = NIL;
            self.m(x).right = NIL;
            if root == NIL {
                self.m(x).parent = NIL;
                self.m(x).red = false;
                root = x;
            } else {
                let h = self.n(x).hash;
                let mut p = root;
                loop {
                    let ph = self.n(p).hash;
                    let dir = if ph > h {
                        -1
                    } else if ph < h {
                        1
                    } else {
                        Self::tie_break(&self.n(x).key, &self.n(p).key)
                    };
                    let xp = p;
                    p = if dir <= 0 { self.n(p).left } else { self.n(p).right };
                    if p == NIL {
                        self.m(x).parent = xp;
                        if dir <= 0 {
                            self.m(xp).left = x;
                        } else {
                            self.m(xp).right = x;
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

    /// `TreeNode.untreeify`: the list from `first` becomes plain nodes, in the same order.
    fn untreeify(&mut self, first: u32) -> u32 {
        let mut q = first;
        while q != NIL {
            let node = self.m(q);
            node.tree = false;
            node.parent = NIL;
            node.left = NIL;
            node.right = NIL;
            node.prev = NIL;
            node.red = false;
            q = node.next;
        }
        first
    }

    /// `TreeNode.putTreeVal`: adds to the tree bucket whose first node is `first`; false if the key is there.
    fn put_tree_val(&mut self, first: u32, h: i32, k: K) -> bool {
        let root = if self.n(first).parent != NIL { self.root_of(first) } else { first };
        let mut searched = false;
        let mut p = root;
        loop {
            let ph = self.n(p).hash;
            let dir = if ph > h {
                -1
            } else if ph < h {
                1
            } else if self.n(p).key == k {
                return false;
            } else {
                if !searched {
                    searched = true;
                    let (l, r) = (self.n(p).left, self.n(p).right);
                    if (l != NIL && self.find(l, h, &k) != NIL) || (r != NIL && self.find(r, h, &k) != NIL) {
                        return false;
                    }
                }
                Self::tie_break(&k, &self.n(p).key)
            };
            let xp = p;
            p = if dir <= 0 { self.n(p).left } else { self.n(p).right };
            if p == NIL {
                let xpn = self.n(xp).next;
                let x = self.new_node(k, h, xpn);
                {
                    let node = self.m(x);
                    node.tree = true;
                    node.parent = xp;
                    node.prev = xp;
                }
                if dir <= 0 {
                    self.m(xp).left = x;
                } else {
                    self.m(xp).right = x;
                }
                self.m(xp).next = x;
                if xpn != NIL {
                    self.m(xpn).prev = x;
                }
                let root = self.balance_insertion(root, x);
                self.move_root_to_front(root);
                return true;
            }
        }
    }

    /// `TreeNode.split`: a tree bucket's nodes go to `index` or `index + bit` in the new table, in list order; each
    /// half stays a tree if it has more than six nodes.
    fn split(&mut self, first: u32, index: usize, bit: usize) {
        let (mut lo_head, mut lo_tail, mut hi_head, mut hi_tail) = (NIL, NIL, NIL, NIL);
        let (mut lc, mut hc) = (0, 0);
        let mut e = first;
        while e != NIL {
            let next = self.n(e).next;
            self.m(e).next = NIL;
            if self.n(e).hash as u32 as usize & bit == 0 {
                self.m(e).prev = lo_tail;
                if lo_tail == NIL {
                    lo_head = e;
                } else {
                    self.m(lo_tail).next = e;
                }
                lo_tail = e;
                lc += 1;
            } else {
                self.m(e).prev = hi_tail;
                if hi_tail == NIL {
                    hi_head = e;
                } else {
                    self.m(hi_tail).next = e;
                }
                hi_tail = e;
                hc += 1;
            }
            e = next;
        }
        if lo_head != NIL {
            if lc <= UNTREEIFY_THRESHOLD {
                self.table[index] = self.untreeify(lo_head);
            } else {
                self.table[index] = lo_head;
                if hi_head != NIL {
                    self.treeify(lo_head);
                }
            }
        }
        if hi_head != NIL {
            if hc <= UNTREEIFY_THRESHOLD {
                self.table[index + bit] = self.untreeify(hi_head);
            } else {
                self.table[index + bit] = hi_head;
                if lo_head != NIL {
                    self.treeify(hi_head);
                }
            }
        }
    }

    /// `TreeNode.rotateLeft`.
    fn rotate_left(&mut self, mut root: u32, p: u32) -> u32 {
        if p != NIL {
            let r = self.n(p).right;
            if r != NIL {
                let rl = self.n(r).left;
                self.m(p).right = rl;
                if rl != NIL {
                    self.m(rl).parent = p;
                }
                let pp = self.n(p).parent;
                self.m(r).parent = pp;
                if pp == NIL {
                    root = r;
                    self.m(r).red = false;
                } else if self.n(pp).left == p {
                    self.m(pp).left = r;
                } else {
                    self.m(pp).right = r;
                }
                self.m(r).left = p;
                self.m(p).parent = r;
            }
        }
        root
    }

    /// `TreeNode.rotateRight`.
    fn rotate_right(&mut self, mut root: u32, p: u32) -> u32 {
        if p != NIL {
            let l = self.n(p).left;
            if l != NIL {
                let lr = self.n(l).right;
                self.m(p).left = lr;
                if lr != NIL {
                    self.m(lr).parent = p;
                }
                let pp = self.n(p).parent;
                self.m(l).parent = pp;
                if pp == NIL {
                    root = l;
                    self.m(l).red = false;
                } else if self.n(pp).right == p {
                    self.m(pp).right = l;
                } else {
                    self.m(pp).left = l;
                }
                self.m(l).right = p;
                self.m(p).parent = l;
            }
        }
        root
    }

    /// `TreeNode.balanceInsertion`.
    fn balance_insertion(&mut self, mut root: u32, mut x: u32) -> u32 {
        self.m(x).red = true;
        loop {
            let mut xp = self.n(x).parent;
            if xp == NIL {
                self.m(x).red = false;
                return x;
            }
            if !self.is_red(xp) {
                return root;
            }
            let mut xpp = self.n(xp).parent;
            if xpp == NIL {
                return root;
            }
            let xppl = self.n(xpp).left;
            if xp == xppl {
                let xppr = self.n(xpp).right;
                if self.is_red(xppr) {
                    self.m(xppr).red = false;
                    self.m(xp).red = false;
                    self.m(xpp).red = true;
                    x = xpp;
                } else {
                    if x == self.n(xp).right {
                        x = xp;
                        root = self.rotate_left(root, x);
                        xp = self.n(x).parent;
                        xpp = if xp == NIL { NIL } else { self.n(xp).parent };
                    }
                    if xp != NIL {
                        self.m(xp).red = false;
                        if xpp != NIL {
                            self.m(xpp).red = true;
                            root = self.rotate_right(root, xpp);
                        }
                    }
                }
            } else if self.is_red(xppl) {
                self.m(xppl).red = false;
                self.m(xp).red = false;
                self.m(xpp).red = true;
                x = xpp;
            } else {
                if x == self.n(xp).left {
                    x = xp;
                    root = self.rotate_right(root, x);
                    xp = self.n(x).parent;
                    xpp = if xp == NIL { NIL } else { self.n(xp).parent };
                }
                if xp != NIL {
                    self.m(xp).red = false;
                    if xpp != NIL {
                        self.m(xpp).red = true;
                        root = self.rotate_left(root, xpp);
                    }
                }
            }
        }
    }

    /// `TreeNode.removeTreeNode(map, tab, true)`: takes node `this` out of its tree bucket's list and its tree.
    fn remove_tree_node(&mut self, this: u32) {
        let index = self.index_for(self.n(this).hash);
        let mut first = self.table[index];
        // Java's `root` starts as the bucket's first node before the removal, which may be `this` itself.
        let mut root = first;
        let succ = self.n(this).next;
        let pred = self.n(this).prev;
        if pred == NIL {
            self.table[index] = succ;
            first = succ;
        } else {
            self.m(pred).next = succ;
        }
        if succ != NIL {
            self.m(succ).prev = pred;
        }
        if first == NIL {
            return;
        }
        if self.n(root).parent != NIL {
            root = self.root_of(root);
        }
        let too_small = self.n(root).right == NIL || {
            let rl = self.n(root).left;
            rl == NIL || self.n(rl).left == NIL
        };
        if too_small {
            self.table[index] = self.untreeify(first);
            return;
        }
        let p = this;
        let (pl, pr) = (self.n(p).left, self.n(p).right);
        let replacement;
        if pl != NIL && pr != NIL {
            // The successor `s` takes `p`'s place in the tree, and `p` takes `s`'s.
            let mut s = pr;
            loop {
                let sl = self.n(s).left;
                if sl == NIL {
                    break;
                }
                s = sl;
            }
            let c = self.n(s).red;
            let p_red = self.n(p).red;
            self.m(s).red = p_red;
            self.m(p).red = c;
            let sr = self.n(s).right;
            let pp = self.n(p).parent;
            if s == pr {
                self.m(p).parent = s;
                self.m(s).right = p;
            } else {
                let sp = self.n(s).parent;
                self.m(p).parent = sp;
                if sp != NIL {
                    if s == self.n(sp).left {
                        self.m(sp).left = p;
                    } else {
                        self.m(sp).right = p;
                    }
                }
                self.m(s).right = pr;
                if pr != NIL {
                    self.m(pr).parent = s;
                }
            }
            self.m(p).left = NIL;
            self.m(p).right = sr;
            if sr != NIL {
                self.m(sr).parent = p;
            }
            self.m(s).left = pl;
            if pl != NIL {
                self.m(pl).parent = s;
            }
            self.m(s).parent = pp;
            if pp == NIL {
                root = s;
            } else if p == self.n(pp).left {
                self.m(pp).left = s;
            } else {
                self.m(pp).right = s;
            }
            replacement = if sr != NIL { sr } else { p };
        } else if pl != NIL {
            replacement = pl;
        } else if pr != NIL {
            replacement = pr;
        } else {
            replacement = p;
        }
        if replacement != p {
            let pp = self.n(p).parent;
            self.m(replacement).parent = pp;
            if pp == NIL {
                root = replacement;
                self.m(replacement).red = false;
            } else if p == self.n(pp).left {
                self.m(pp).left = replacement;
            } else {
                self.m(pp).right = replacement;
            }
            let pn = self.m(p);
            pn.left = NIL;
            pn.right = NIL;
            pn.parent = NIL;
        }

        let r = if self.n(p).red { root } else { self.balance_deletion(root, replacement) };

        if replacement == p {
            // Detach.
            let pp = self.n(p).parent;
            self.m(p).parent = NIL;
            if pp != NIL {
                if p == self.n(pp).left {
                    self.m(pp).left = NIL;
                } else if p == self.n(pp).right {
                    self.m(pp).right = NIL;
                }
            }
        }
        self.move_root_to_front(r);
    }

    /// `TreeNode.balanceDeletion(root, x)`: restores the red-black rules after a removal; gives the root.
    fn balance_deletion(&mut self, mut root: u32, mut x: u32) -> u32 {
        loop {
            if x == NIL || x == root {
                return root;
            }
            let mut xp = self.n(x).parent;
            if xp == NIL {
                self.m(x).red = false;
                return x;
            }
            if self.n(x).red {
                self.m(x).red = false;
                return root;
            }
            let xpl = self.n(xp).left;
            if xpl == x {
                let mut xpr = self.n(xp).right;
                if self.is_red(xpr) {
                    self.m(xpr).red = false;
                    self.m(xp).red = true;
                    root = self.rotate_left(root, xp);
                    xp = self.n(x).parent;
                    xpr = if xp == NIL { NIL } else { self.n(xp).right };
                }
                if xpr == NIL {
                    x = xp;
                } else {
                    let (sl, sr) = (self.n(xpr).left, self.n(xpr).right);
                    if !self.is_red(sr) && !self.is_red(sl) {
                        self.m(xpr).red = true;
                        x = xp;
                    } else {
                        if !self.is_red(sr) {
                            if sl != NIL {
                                self.m(sl).red = false;
                            }
                            self.m(xpr).red = true;
                            root = self.rotate_right(root, xpr);
                            xp = self.n(x).parent;
                            xpr = if xp == NIL { NIL } else { self.n(xp).right };
                        }
                        if xpr != NIL {
                            let red = xp != NIL && self.n(xp).red;
                            self.m(xpr).red = red;
                            let sr = self.n(xpr).right;
                            if sr != NIL {
                                self.m(sr).red = false;
                            }
                        }
                        if xp != NIL {
                            self.m(xp).red = false;
                            root = self.rotate_left(root, xp);
                        }
                        x = root;
                    }
                }
            } else {
                // The mirror image.
                let mut xpl = xpl;
                if self.is_red(xpl) {
                    self.m(xpl).red = false;
                    self.m(xp).red = true;
                    root = self.rotate_right(root, xp);
                    xp = self.n(x).parent;
                    xpl = if xp == NIL { NIL } else { self.n(xp).left };
                }
                if xpl == NIL {
                    x = xp;
                } else {
                    let (sl, sr) = (self.n(xpl).left, self.n(xpl).right);
                    if !self.is_red(sl) && !self.is_red(sr) {
                        self.m(xpl).red = true;
                        x = xp;
                    } else {
                        if !self.is_red(sl) {
                            if sr != NIL {
                                self.m(sr).red = false;
                            }
                            self.m(xpl).red = true;
                            root = self.rotate_left(root, xpl);
                            xp = self.n(x).parent;
                            xpl = if xp == NIL { NIL } else { self.n(xp).left };
                        }
                        if xpl != NIL {
                            let red = xp != NIL && self.n(xp).red;
                            self.m(xpl).red = red;
                            let sl = self.n(xpl).left;
                            if sl != NIL {
                                self.m(sl).red = false;
                            }
                        }
                        if xp != NIL {
                            self.m(xp).red = false;
                            root = self.rotate_right(root, xp);
                        }
                        x = root;
                    }
                }
            }
        }
    }
}

/// The keys in Java's order; see [`JavaHashSet::iter`].
pub struct Iter<'a, K> {
    set: &'a JavaHashSet<K>,
    bucket: usize,
    node: u32,
}

impl<K: Copy> Iterator for Iter<'_, K> {
    type Item = K;

    fn next(&mut self) -> Option<K> {
        while self.node == NIL {
            if self.bucket >= self.set.table.len() {
                return None;
            }
            self.node = self.set.table[self.bucket];
            self.bucket += 1;
        }
        let n = &self.set.nodes[self.node as usize];
        self.node = n.next;
        Some(n.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_and_keeps_insertion_order_within_a_bucket() {
        let mut set = JavaHashSet::new();
        assert_eq!(set.capacity(), 0);
        for x in 0..13 {
            assert!(set.insert(ChunkPos::new(x, 0)));
        }
        assert!(!set.insert(ChunkPos::new(3, 0)));
        assert_eq!(set.len(), 13);
        assert_eq!(set.capacity(), 32);
        let keys: Vec<_> = set.iter().map(|c| c.x).collect();
        assert_eq!(keys, (0..13).collect::<Vec<_>>());
        set.clear();
        assert!(set.is_empty());
        assert_eq!(set.capacity(), 32);
    }

    /// Nine chunks with the same `x ^ z` share a bucket, which becomes a tree once the table has 64 buckets.
    #[test]
    fn a_crowded_bucket_becomes_a_tree() {
        let mut set = JavaHashSet::new();
        for i in 0..40 {
            set.insert(ChunkPos::new(i + 100, i + 100));
        }
        assert_eq!(set.capacity(), 64);
        let n = set.table[0];
        assert!(set.nodes[n as usize].tree);
        assert!((0..40).all(|i| set.contains(&ChunkPos::new(i + 100, i + 100))));
        assert!(!set.contains(&ChunkPos::new(1, 2)));
        assert_eq!(set.iter().count(), 40);
    }
}
