//! `java.util.HashMap<String, V>`, laid out as JDK 8 to 25 lay it out, so that a compound iterates, and is written,
//! in exactly the order Java's `CompoundTag` would give for the same keys and the same history of puts and removes.
//! (Java: `java.util.HashMap`, which `com.mojang.nbt.CompoundTag` keeps its tags in.)
//!
//! What decides the order:
//! - the bucket: `String.hashCode` spread by `h ^ (h >>> 16)`, masked by the table size;
//! - the table: 16 buckets on the first put, doubling when the size passes 0.75 of it, or when a bucket reaches nine
//!   entries while the table is smaller than 64;
//! - within a bucket, insertion order, kept through every resize;
//! - a bucket that reaches nine entries in a table of 64 or more becomes a red-black tree, whose list order is no
//!   longer insertion order (new nodes go after their tree parent, and the root moves to the front).
//!
//! All of it is ported statement by statement, the tree included, so the order matches in every case, and a hostile
//! file full of colliding keys costs what it costs Java: O(log n) per lookup, not O(n).

use std::borrow::Cow;
use std::cmp::Ordering;

/// A key: borrowed for the fixed names Rust code uses (`"Pos"`), owned for names read from files.
pub type Key = Cow<'static, str>;

const NIL: u32 = u32::MAX;
const DEFAULT_INITIAL_CAPACITY: usize = 16;
const MAXIMUM_CAPACITY: usize = 1 << 30;
const TREEIFY_THRESHOLD: usize = 8;
const UNTREEIFY_THRESHOLD: usize = 6;
const MIN_TREEIFY_CAPACITY: usize = 64;

/// `HashMap.hash(key)`: `String.hashCode` with the high half folded into the low half.
#[inline]
pub fn spread_hash(key: &str) -> i32 {
    let h = if key.is_ascii() {
        key.bytes().fold(0i32, |h, b| h.wrapping_mul(31).wrapping_add(b as i32))
    } else {
        pc_core::java::string_hash(key)
    };
    h ^ ((h as u32) >> 16) as i32
}

/// `String.compareTo`: UTF-16 code units in order, then length. Only the sign is used.
pub fn compare_keys(a: &str, b: &str) -> Ordering {
    if a.is_ascii() && b.is_ascii() {
        return a.as_bytes().cmp(b.as_bytes());
    }
    a.encode_utf16().cmp(b.encode_utf16())
}

/// One `HashMap.Node`. A removed node's slot is vacant (`value` is `None`) until a later put reuses it.
#[derive(Clone, Debug)]
struct Node<V> {
    hash: i32,
    next: u32,
    key: Key,
    value: Option<V>,
}

/// The extra fields of a `HashMap.TreeNode`. `tree` is Java's `instanceof TreeNode`.
#[derive(Clone, Copy, Debug)]
struct Links {
    parent: u32,
    left: u32,
    right: u32,
    prev: u32,
    red: bool,
    tree: bool,
}

const PLAIN: Links = Links { parent: NIL, left: NIL, right: NIL, prev: NIL, red: false, tree: false };
const TREE: Links = Links { tree: true, ..PLAIN };

/// The map. Nodes live in an arena and point at each other by index, as Java's point by reference.
#[derive(Clone, Debug)]
pub struct JavaHashMap<V> {
    /// The buckets: the first node of each, or `NIL`. Empty until the first put, as Java's `table` is null.
    table: Vec<u32>,
    nodes: Vec<Node<V>>,
    /// Tree links, one per node, allocated the first time a bucket becomes a tree. Empty means no node is a tree node.
    links: Vec<Links>,
    /// Vacant slots in `nodes`.
    free: Vec<u32>,
    size: usize,
    threshold: usize,
}

impl<V> Default for JavaHashMap<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> JavaHashMap<V> {
    /// `new HashMap<>()`: no table yet.
    pub const fn new() -> Self {
        Self { table: Vec::new(), nodes: Vec::new(), links: Vec::new(), free: Vec::new(), size: 0, threshold: 0 }
    }

    pub fn len(&self) -> usize {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// The table's size (0 before the first put). Tests compare it with Java's.
    pub fn capacity(&self) -> usize {
        self.table.len()
    }

    // --- node field access ---

    #[inline]
    fn hash(&self, i: u32) -> i32 {
        self.nodes[i as usize].hash
    }

    #[inline]
    fn next(&self, i: u32) -> u32 {
        self.nodes[i as usize].next
    }

    #[inline]
    fn set_next(&mut self, i: u32, next: u32) {
        self.nodes[i as usize].next = next;
    }

    #[inline]
    fn key(&self, i: u32) -> &str {
        &self.nodes[i as usize].key
    }

    #[inline]
    fn is_tree(&self, i: u32) -> bool {
        !self.links.is_empty() && self.links[i as usize].tree
    }

    #[inline]
    fn lk(&mut self, i: u32) -> &mut Links {
        &mut self.links[i as usize]
    }

    #[inline]
    fn parent(&self, i: u32) -> u32 {
        self.links[i as usize].parent
    }

    #[inline]
    fn left(&self, i: u32) -> u32 {
        self.links[i as usize].left
    }

    #[inline]
    fn right(&self, i: u32) -> u32 {
        self.links[i as usize].right
    }

    #[inline]
    fn prev(&self, i: u32) -> u32 {
        self.links[i as usize].prev
    }

    /// `x != null && x.red`.
    #[inline]
    fn is_red(&self, i: u32) -> bool {
        i != NIL && self.links[i as usize].red
    }

    #[inline]
    fn set_red(&mut self, i: u32, red: bool) {
        self.lk(i).red = red;
    }

    #[inline]
    fn matches(&self, i: u32, hash: i32, key: &str) -> bool {
        let n = &self.nodes[i as usize];
        n.hash == hash && *n.key == *key
    }

    #[inline]
    fn index_for(&self, hash: i32) -> usize {
        (self.table.len() - 1) & hash as u32 as usize
    }

    /// `newNode` / `newTreeNode`: a slot for a new node, reusing a vacant one first.
    fn new_node(&mut self, hash: i32, key: Key, value: V, next: u32, links: Links) -> u32 {
        let node = Node { hash, next, key, value: Some(value) };
        let i = match self.free.pop() {
            Some(i) => {
                self.nodes[i as usize] = node;
                i
            }
            None => {
                self.nodes.push(node);
                if !self.links.is_empty() {
                    self.links.push(PLAIN);
                }
                (self.nodes.len() - 1) as u32
            }
        };
        if !self.links.is_empty() {
            self.links[i as usize] = links;
        }
        i
    }

    fn ensure_links(&mut self) {
        if self.links.is_empty() {
            self.links = vec![PLAIN; self.nodes.len()];
        }
    }

    // --- lookups ---

    /// `getNode(key)`: the node holding `key`, if any.
    fn get_node(&self, key: &str) -> Option<u32> {
        if self.table.is_empty() {
            return None;
        }
        let hash = spread_hash(key);
        let first = self.table[self.index_for(hash)];
        if first == NIL {
            return None;
        }
        if self.matches(first, hash, key) {
            return Some(first);
        }
        let mut e = self.next(first);
        if e != NIL {
            if self.is_tree(first) {
                return self.get_tree_node(first, hash, key);
            }
            while e != NIL {
                if self.matches(e, hash, key) {
                    return Some(e);
                }
                e = self.next(e);
            }
        }
        None
    }

    pub fn get(&self, key: &str) -> Option<&V> {
        self.get_node(key).and_then(|i| self.nodes[i as usize].value.as_ref())
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        self.get_node(key).and_then(|i| self.nodes[i as usize].value.as_mut())
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.get_node(key).is_some()
    }

    // --- put, remove ---

    /// `put(key, value)`: the old value if the key was there. An existing key keeps its place, and its old key.
    pub fn insert(&mut self, key: Key, value: V) -> Option<V> {
        let hash = spread_hash(&key);
        if self.table.is_empty() {
            self.resize();
        }
        let i = self.index_for(hash);
        let first = self.table[i];
        if first == NIL {
            self.table[i] = self.new_node(hash, key, value, NIL, PLAIN);
        } else if self.matches(first, hash, &key) {
            return self.nodes[first as usize].value.replace(value);
        } else if self.is_tree(first) {
            if let Err((e, value)) = self.put_tree_val(first, hash, key, value) {
                return self.nodes[e as usize].value.replace(value);
            }
        } else {
            let mut p = first;
            let mut bin_count = 0;
            loop {
                let e = self.next(p);
                if e == NIL {
                    let node = self.new_node(hash, key, value, NIL, PLAIN);
                    self.set_next(p, node);
                    if bin_count >= TREEIFY_THRESHOLD - 1 {
                        self.treeify_bin(hash);
                    }
                    break;
                }
                if self.matches(e, hash, &key) {
                    return self.nodes[e as usize].value.replace(value);
                }
                p = e;
                bin_count += 1;
            }
        }
        self.size += 1;
        if self.size > self.threshold {
            self.resize();
        }
        None
    }

    /// `remove(key)`: the value that was there.
    pub fn remove(&mut self, key: &str) -> Option<V> {
        if self.table.is_empty() {
            return None;
        }
        let hash = spread_hash(key);
        let index = self.index_for(hash);
        let mut p = self.table[index];
        if p == NIL {
            return None;
        }
        let mut node = NIL;
        if self.matches(p, hash, key) {
            node = p;
        } else {
            let mut e = self.next(p);
            if e != NIL {
                if self.is_tree(p) {
                    node = self.get_tree_node(p, hash, key).unwrap_or(NIL);
                } else {
                    while e != NIL {
                        if self.matches(e, hash, key) {
                            node = e;
                            break;
                        }
                        p = e;
                        e = self.next(e);
                    }
                }
            }
        }
        if node == NIL {
            return None;
        }
        if self.is_tree(node) {
            self.remove_tree_node(node, true);
        } else if node == p {
            self.table[index] = self.next(node);
        } else {
            let next = self.next(node);
            self.set_next(p, next);
        }
        self.size -= 1;
        let slot = &mut self.nodes[node as usize];
        slot.key = Cow::Borrowed("");
        slot.next = NIL;
        let value = slot.value.take();
        if !self.links.is_empty() {
            self.links[node as usize] = PLAIN;
        }
        self.free.push(node);
        value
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
            if self.next(head) == NIL {
                let i = self.hash(head) as u32 as usize & (new_cap - 1);
                self.table[i] = head;
            } else if self.is_tree(head) {
                self.split(head, j, old_cap);
            } else {
                let (mut lo_head, mut lo_tail, mut hi_head, mut hi_tail) = (NIL, NIL, NIL, NIL);
                let mut e = head;
                while e != NIL {
                    let next = self.next(e);
                    if self.hash(e) as u32 as usize & old_cap == 0 {
                        if lo_tail == NIL {
                            lo_head = e;
                        } else {
                            self.set_next(lo_tail, e);
                        }
                        lo_tail = e;
                    } else {
                        if hi_tail == NIL {
                            hi_head = e;
                        } else {
                            self.set_next(hi_tail, e);
                        }
                        hi_tail = e;
                    }
                    e = next;
                }
                if lo_tail != NIL {
                    self.set_next(lo_tail, NIL);
                    self.table[j] = lo_head;
                }
                if hi_tail != NIL {
                    self.set_next(hi_tail, NIL);
                    self.table[j + old_cap] = hi_head;
                }
            }
        }
    }

    /// `treeifyBin`: a bucket of nine or more becomes a tree, or the table grows while it is under 64.
    fn treeify_bin(&mut self, hash: i32) {
        let n = self.table.len();
        if n < MIN_TREEIFY_CAPACITY {
            self.resize();
            return;
        }
        let index = self.index_for(hash);
        let first = self.table[index];
        if first == NIL {
            return;
        }
        self.ensure_links();
        let mut tl = NIL;
        let mut e = first;
        while e != NIL {
            *self.lk(e) = Links { prev: tl, ..TREE };
            tl = e;
            e = self.next(e);
        }
        self.treeify(first);
    }

    // --- iteration ---

    /// Entries in Java's iteration order: bucket by bucket, each bucket's list in order.
    pub fn iter(&self) -> Iter<'_, V> {
        Iter { map: self, bucket: 0, node: NIL, left: self.size }
    }

    /// The nodes in iteration order, for mutation through `iter_mut`.
    fn order(&self) -> Vec<u32> {
        let mut out = Vec::with_capacity(self.size);
        for &head in &self.table {
            let mut e = head;
            while e != NIL {
                out.push(e);
                e = self.next(e);
            }
        }
        out
    }

    /// Values, mutably, in iteration order.
    pub fn for_each_mut(&mut self, mut f: impl FnMut(&str, &mut V)) {
        for i in self.order() {
            let node = &mut self.nodes[i as usize];
            if let Some(v) = node.value.as_mut() {
                f(&node.key, v);
            }
        }
    }

    // --- TreeNode ---

    /// `TreeNode.root()`.
    fn root_of(&self, mut r: u32) -> u32 {
        loop {
            let p = self.parent(r);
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
        let index = self.index_for(self.hash(root));
        let first = self.table[index];
        if root != first {
            self.table[index] = root;
            let rp = self.prev(root);
            let rn = self.next(root);
            if rn != NIL {
                self.lk(rn).prev = rp;
            }
            if rp != NIL {
                self.set_next(rp, rn);
            }
            if first != NIL {
                self.lk(first).prev = root;
            }
            self.set_next(root, first);
            self.lk(root).prev = NIL;
        }
    }

    /// `TreeNode.find`. Keys are strings, so two different keys always compare unequal and Java's fallback search of
    /// both subtrees runs only for equal hashes with equal strings, which cannot be two nodes. It is kept anyway.
    fn find(&self, mut p: u32, h: i32, k: &str) -> Option<u32> {
        loop {
            let (pl, pr) = (self.left(p), self.right(p));
            let ph = self.hash(p);
            if ph > h {
                p = pl;
            } else if ph < h {
                p = pr;
            } else if self.key(p) == k {
                return Some(p);
            } else if pl == NIL {
                p = pr;
            } else if pr == NIL {
                p = pl;
            } else {
                match compare_keys(k, self.key(p)) {
                    Ordering::Less => p = pl,
                    Ordering::Greater => p = pr,
                    Ordering::Equal => {
                        if let Some(q) = self.find(pr, h, k) {
                            return Some(q);
                        }
                        p = pl;
                    }
                }
            }
            if p == NIL {
                return None;
            }
        }
    }

    /// `TreeNode.getTreeNode`.
    fn get_tree_node(&self, first: u32, h: i32, k: &str) -> Option<u32> {
        let root = if self.parent(first) != NIL { self.root_of(first) } else { first };
        self.find(root, h, k)
    }

    /// `TreeNode.treeify`: builds the tree from the list starting at `first`, in list order.
    fn treeify(&mut self, first: u32) {
        let mut root = NIL;
        let mut x = first;
        while x != NIL {
            let next = self.next(x);
            self.lk(x).left = NIL;
            self.lk(x).right = NIL;
            if root == NIL {
                self.lk(x).parent = NIL;
                self.set_red(x, false);
                root = x;
            } else {
                let h = self.hash(x);
                let mut p = root;
                loop {
                    let ph = self.hash(p);
                    let dir = if ph > h {
                        -1
                    } else if ph < h {
                        1
                    } else {
                        // Distinct strings never compare equal, so Java's identity tie-break cannot run.
                        compare_keys(self.key(x), self.key(p)) as i32
                    };
                    let xp = p;
                    p = if dir <= 0 { self.left(p) } else { self.right(p) };
                    if p == NIL {
                        self.lk(x).parent = xp;
                        if dir <= 0 {
                            self.lk(xp).left = x;
                        } else {
                            self.lk(xp).right = x;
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
            self.links[q as usize] = PLAIN;
            q = self.next(q);
        }
        first
    }

    /// `TreeNode.putTreeVal`: inserts into the tree bucket whose first node is `first`, or gives back the node that
    /// already holds the key, with the value unused.
    fn put_tree_val(&mut self, first: u32, h: i32, k: Key, v: V) -> Result<(), (u32, V)> {
        let root = if self.parent(first) != NIL { self.root_of(first) } else { first };
        let mut searched = false;
        let mut p = root;
        loop {
            let ph = self.hash(p);
            let dir = if ph > h {
                -1
            } else if ph < h {
                1
            } else if self.key(p) == &*k {
                return Err((p, v));
            } else {
                match compare_keys(&k, self.key(p)) {
                    Ordering::Less => -1,
                    Ordering::Greater => 1,
                    Ordering::Equal => {
                        if !searched {
                            searched = true;
                            let (l, r) = (self.left(p), self.right(p));
                            let found = (if l != NIL { self.find(l, h, &k) } else { None })
                                .or_else(|| if r != NIL { self.find(r, h, &k) } else { None });
                            if let Some(q) = found {
                                return Err((q, v));
                            }
                        }
                        -1
                    }
                }
            };
            let xp = p;
            p = if dir <= 0 { self.left(p) } else { self.right(p) };
            if p == NIL {
                let xpn = self.next(xp);
                let x = self.new_node(h, k, v, xpn, Links { parent: xp, prev: xp, ..TREE });
                if dir <= 0 {
                    self.lk(xp).left = x;
                } else {
                    self.lk(xp).right = x;
                }
                self.set_next(xp, x);
                if xpn != NIL {
                    self.lk(xpn).prev = x;
                }
                let root = self.balance_insertion(root, x);
                self.move_root_to_front(root);
                return Ok(());
            }
        }
    }

    /// `TreeNode.removeTreeNode`, for `this` = `node`.
    fn remove_tree_node(&mut self, node: u32, movable: bool) {
        if self.table.is_empty() {
            return;
        }
        let index = self.index_for(self.hash(node));
        let mut first = self.table[index];
        let mut root = first;
        let succ = self.next(node);
        let pred = self.prev(node);
        if pred == NIL {
            first = succ;
            self.table[index] = first;
        } else {
            self.set_next(pred, succ);
        }
        if succ != NIL {
            self.lk(succ).prev = pred;
        }
        if first == NIL {
            return;
        }
        if self.parent(root) != NIL {
            root = self.root_of(root);
        }
        if root == NIL
            || (movable && {
                let rl = self.left(root);
                self.right(root) == NIL || rl == NIL || self.left(rl) == NIL
            })
        {
            self.table[index] = self.untreeify(first); // too small
            return;
        }
        let p = node;
        let (pl, pr) = (self.left(p), self.right(p));
        let replacement;
        if pl != NIL && pr != NIL {
            let mut s = pr;
            loop {
                let sl = self.left(s);
                if sl == NIL {
                    break;
                }
                s = sl;
            }
            let c = self.links[s as usize].red; // swap colours
            let pred_red = self.links[p as usize].red;
            self.set_red(s, pred_red);
            self.set_red(p, c);
            let sr = self.right(s);
            let pp = self.parent(p);
            if s == pr {
                // p was s's direct parent
                self.lk(p).parent = s;
                self.lk(s).right = p;
            } else {
                let sp = self.parent(s);
                self.lk(p).parent = sp;
                if sp != NIL {
                    if s == self.left(sp) {
                        self.lk(sp).left = p;
                    } else {
                        self.lk(sp).right = p;
                    }
                }
                self.lk(s).right = pr;
                if pr != NIL {
                    self.lk(pr).parent = s;
                }
            }
            self.lk(p).left = NIL;
            self.lk(p).right = sr;
            if sr != NIL {
                self.lk(sr).parent = p;
            }
            self.lk(s).left = pl;
            if pl != NIL {
                self.lk(pl).parent = s;
            }
            self.lk(s).parent = pp;
            if pp == NIL {
                root = s;
            } else if p == self.left(pp) {
                self.lk(pp).left = s;
            } else {
                self.lk(pp).right = s;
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
            let pp = self.parent(p);
            self.lk(replacement).parent = pp;
            if pp == NIL {
                root = replacement;
                self.set_red(root, false);
            } else if p == self.left(pp) {
                self.lk(pp).left = replacement;
            } else {
                self.lk(pp).right = replacement;
            }
            let l = self.lk(p);
            l.left = NIL;
            l.right = NIL;
            l.parent = NIL;
        }

        let r = if self.links[p as usize].red { root } else { self.balance_deletion(root, replacement) };

        if replacement == p {
            // detach
            let pp = self.parent(p);
            self.lk(p).parent = NIL;
            if pp != NIL {
                if p == self.left(pp) {
                    self.lk(pp).left = NIL;
                } else if p == self.right(pp) {
                    self.lk(pp).right = NIL;
                }
            }
        }
        if movable {
            self.move_root_to_front(r);
        }
    }

    /// `TreeNode.split`: a tree bucket's nodes go to `index` or `index + bit` in the new table, in list order; each
    /// half stays a tree if it has more than six nodes.
    fn split(&mut self, first: u32, index: usize, bit: usize) {
        let (mut lo_head, mut lo_tail, mut hi_head, mut hi_tail) = (NIL, NIL, NIL, NIL);
        let (mut lc, mut hc) = (0, 0);
        let mut e = first;
        while e != NIL {
            let next = self.next(e);
            self.set_next(e, NIL);
            if self.hash(e) as u32 as usize & bit == 0 {
                self.lk(e).prev = lo_tail;
                if lo_tail == NIL {
                    lo_head = e;
                } else {
                    self.set_next(lo_tail, e);
                }
                lo_tail = e;
                lc += 1;
            } else {
                self.lk(e).prev = hi_tail;
                if hi_tail == NIL {
                    hi_head = e;
                } else {
                    self.set_next(hi_tail, e);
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
            let r = self.right(p);
            if r != NIL {
                let rl = self.left(r);
                self.lk(p).right = rl;
                if rl != NIL {
                    self.lk(rl).parent = p;
                }
                let pp = self.parent(p);
                self.lk(r).parent = pp;
                if pp == NIL {
                    root = r;
                    self.set_red(r, false);
                } else if self.left(pp) == p {
                    self.lk(pp).left = r;
                } else {
                    self.lk(pp).right = r;
                }
                self.lk(r).left = p;
                self.lk(p).parent = r;
            }
        }
        root
    }

    /// `TreeNode.rotateRight`.
    fn rotate_right(&mut self, mut root: u32, p: u32) -> u32 {
        if p != NIL {
            let l = self.left(p);
            if l != NIL {
                let lr = self.right(l);
                self.lk(p).left = lr;
                if lr != NIL {
                    self.lk(lr).parent = p;
                }
                let pp = self.parent(p);
                self.lk(l).parent = pp;
                if pp == NIL {
                    root = l;
                    self.set_red(l, false);
                } else if self.right(pp) == p {
                    self.lk(pp).right = l;
                } else {
                    self.lk(pp).left = l;
                }
                self.lk(l).right = p;
                self.lk(p).parent = l;
            }
        }
        root
    }

    /// `TreeNode.balanceInsertion`.
    fn balance_insertion(&mut self, mut root: u32, mut x: u32) -> u32 {
        self.set_red(x, true);
        loop {
            let mut xp = self.parent(x);
            if xp == NIL {
                self.set_red(x, false);
                return x;
            }
            if !self.is_red(xp) {
                return root;
            }
            let mut xpp = self.parent(xp);
            if xpp == NIL {
                return root;
            }
            let xppl = self.left(xpp);
            if xp == xppl {
                let xppr = self.right(xpp);
                if self.is_red(xppr) {
                    self.set_red(xppr, false);
                    self.set_red(xp, false);
                    self.set_red(xpp, true);
                    x = xpp;
                } else {
                    if x == self.right(xp) {
                        x = xp;
                        root = self.rotate_left(root, x);
                        xp = self.parent(x);
                        xpp = if xp == NIL { NIL } else { self.parent(xp) };
                    }
                    if xp != NIL {
                        self.set_red(xp, false);
                        if xpp != NIL {
                            self.set_red(xpp, true);
                            root = self.rotate_right(root, xpp);
                        }
                    }
                }
            } else {
                if self.is_red(xppl) {
                    self.set_red(xppl, false);
                    self.set_red(xp, false);
                    self.set_red(xpp, true);
                    x = xpp;
                } else {
                    if x == self.left(xp) {
                        x = xp;
                        root = self.rotate_right(root, x);
                        xp = self.parent(x);
                        xpp = if xp == NIL { NIL } else { self.parent(xp) };
                    }
                    if xp != NIL {
                        self.set_red(xp, false);
                        if xpp != NIL {
                            self.set_red(xpp, true);
                            root = self.rotate_left(root, xpp);
                        }
                    }
                }
            }
        }
    }

    /// `TreeNode.balanceDeletion`.
    fn balance_deletion(&mut self, mut root: u32, mut x: u32) -> u32 {
        loop {
            if x == NIL || x == root {
                return root;
            }
            let mut xp = self.parent(x);
            if xp == NIL {
                self.set_red(x, false);
                return x;
            }
            if self.links[x as usize].red {
                self.set_red(x, false);
                return root;
            }
            let mut xpl = self.left(xp);
            if xpl == x {
                let mut xpr = self.right(xp);
                if self.is_red(xpr) {
                    self.set_red(xpr, false);
                    self.set_red(xp, true);
                    root = self.rotate_left(root, xp);
                    xp = self.parent(x);
                    xpr = if xp == NIL { NIL } else { self.right(xp) };
                }
                if xpr == NIL {
                    x = xp;
                } else {
                    let sl = self.left(xpr);
                    let mut sr = self.right(xpr);
                    if !self.is_red(sr) && !self.is_red(sl) {
                        self.set_red(xpr, true);
                        x = xp;
                    } else {
                        if !self.is_red(sr) {
                            if sl != NIL {
                                self.set_red(sl, false);
                            }
                            self.set_red(xpr, true);
                            root = self.rotate_right(root, xpr);
                            xp = self.parent(x);
                            xpr = if xp == NIL { NIL } else { self.right(xp) };
                        }
                        if xpr != NIL {
                            let red = xp != NIL && self.links[xp as usize].red;
                            self.set_red(xpr, red);
                            sr = self.right(xpr);
                            if sr != NIL {
                                self.set_red(sr, false);
                            }
                        }
                        if xp != NIL {
                            self.set_red(xp, false);
                            root = self.rotate_left(root, xp);
                        }
                        x = root;
                    }
                }
            } else {
                // symmetric
                if self.is_red(xpl) {
                    self.set_red(xpl, false);
                    self.set_red(xp, true);
                    root = self.rotate_right(root, xp);
                    xp = self.parent(x);
                    xpl = if xp == NIL { NIL } else { self.left(xp) };
                }
                if xpl == NIL {
                    x = xp;
                } else {
                    let mut sl = self.left(xpl);
                    let sr = self.right(xpl);
                    if !self.is_red(sl) && !self.is_red(sr) {
                        self.set_red(xpl, true);
                        x = xp;
                    } else {
                        if !self.is_red(sl) {
                            if sr != NIL {
                                self.set_red(sr, false);
                            }
                            self.set_red(xpl, true);
                            root = self.rotate_left(root, xpl);
                            xp = self.parent(x);
                            xpl = if xp == NIL { NIL } else { self.left(xp) };
                        }
                        if xpl != NIL {
                            let red = xp != NIL && self.links[xp as usize].red;
                            self.set_red(xpl, red);
                            sl = self.left(xpl);
                            if sl != NIL {
                                self.set_red(sl, false);
                            }
                        }
                        if xp != NIL {
                            self.set_red(xp, false);
                            root = self.rotate_right(root, xp);
                        }
                        x = root;
                    }
                }
            }
        }
    }
}

/// Iterates a [`JavaHashMap`] in Java's order.
pub struct Iter<'a, V> {
    map: &'a JavaHashMap<V>,
    bucket: usize,
    node: u32,
    left: usize,
}

impl<'a, V> Iterator for Iter<'a, V> {
    type Item = (&'a str, &'a V);

    fn next(&mut self) -> Option<Self::Item> {
        let map = self.map;
        while self.node == NIL {
            if self.bucket >= map.table.len() {
                return None;
            }
            self.node = map.table[self.bucket];
            self.bucket += 1;
        }
        let node = &map.nodes[self.node as usize];
        self.node = node.next;
        self.left = self.left.saturating_sub(1);
        node.value.as_ref().map(|v| (&*node.key, v))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl<V> ExactSizeIterator for Iter<'_, V> {}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(m: &JavaHashMap<i32>) -> Vec<String> {
        m.iter().map(|(k, _)| k.to_owned()).collect()
    }

    #[test]
    fn small_maps_iterate_by_bucket() {
        // "b" (98) and "a" (97) land in buckets 2 and 1.
        let mut m = JavaHashMap::new();
        m.insert("b".into(), 1);
        m.insert("a".into(), 2);
        assert_eq!(keys(&m), ["a", "b"]);
        assert_eq!(m.capacity(), 16);
        assert_eq!(m.insert("a".into(), 3), Some(2));
        assert_eq!(keys(&m), ["a", "b"]);
        assert_eq!(m.remove("a"), Some(3));
        assert_eq!(keys(&m), ["b"]);
        assert_eq!(m.get("b"), Some(&1));
        assert_eq!(m.get("a"), None);
    }

    #[test]
    fn grows_at_three_quarters() {
        let mut m = JavaHashMap::new();
        for i in 0..12 {
            m.insert(format!("k{i}").into(), i);
        }
        assert_eq!(m.capacity(), 16);
        m.insert("k12".into(), 12);
        assert_eq!(m.capacity(), 32);
    }

    #[test]
    fn colliding_keys_make_a_tree_and_stay_findable() {
        // Strings built from "Aa" and "BB" all share one hash code.
        let collide =
            |n: usize, bits: u32| -> String { (0..n).map(|i| if bits >> i & 1 == 1 { "BB" } else { "Aa" }).collect() };
        let mut m = JavaHashMap::new();
        for i in 0..100 {
            m.insert(format!("x{i}").into(), i);
        }
        for b in 0..64u32 {
            m.insert(collide(6, b).into(), b as i32 + 1000);
        }
        assert!(!m.links.is_empty());
        for b in 0..64u32 {
            assert_eq!(m.get(&collide(6, b)), Some(&(b as i32 + 1000)));
        }
        for b in (0..64u32).step_by(3) {
            assert_eq!(m.remove(&collide(6, b)), Some(b as i32 + 1000));
        }
        for b in 0..64u32 {
            let want = if b % 3 == 0 { None } else { Some(b as i32 + 1000) };
            assert_eq!(m.get(&collide(6, b)).copied(), want);
        }
        assert_eq!(m.len(), 100 + 64 - 22);
        assert_eq!(m.iter().count(), m.len());
    }
}
