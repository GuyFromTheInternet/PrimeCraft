//! `world.level.chunk.ChunkMap` (PrimeCraft): loaded chunks by position, an open-addressing table keyed by the packed
//! position `(x as i64) << 32 | z as u32`, with Fibonacci hashing, linear probing, backward-shift deletion and a small
//! cache of recent hits (RESEARCH.md E1).
//!
//! It replaced b1.7.3's `HashMap<Integer, LevelChunk>`, whose key put x and z in 16 bits each, so the bucket depended on
//! `x ^ z` alone and 30-47 % of the game thread went into lookups. Here the table is generic over what it stores,
//! and keeps at most half its slots full.
//!
//! The recent cache keeps, for each of 16 cells chosen by the low two bits of x and z, the slot of the last hit there.
//! A cached slot is trusted only while it still holds the key asked for, so the cache never needs clearing when
//! entries move (on growth or deletion). It is atomic so lookups can take `&self`; relaxed loads and stores are plain
//! moves on x86 and ARM. The map behaves exactly as a `HashMap<(i32, i32), V>` would, which a test checks.

use std::sync::atomic::{AtomicU32, Ordering};

const PHI: u64 = 0x9E37_79B9_7F4A_7C15;
/// The key of `(i32::MIN, i32::MIN)`: it marks free slots, and its own value is kept aside.
const FREE: i64 = 0x8000_0000_8000_0000u64 as i64;
const RECENT_BITS: i32 = 2;
const RECENT_MASK: i32 = (1 << RECENT_BITS) - 1;
const NO_SLOT: u32 = u32::MAX;

/// Chunks (or anything else) by chunk position. See the module docs.
pub struct ChunkMap<V> {
    keys: Box<[i64]>,
    values: Box<[Option<V>]>,
    mask: usize,
    shift: u32,
    size: usize,
    grow_at: usize,
    free_key_value: Option<V>,
    recent: [AtomicU32; 1 << (RECENT_BITS * 2)],
}

impl<V> Default for ChunkMap<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> ChunkMap<V> {
    /// Room for 1024 entries before it grows.
    pub fn new() -> Self {
        Self::with_expected(1024)
    }

    /// Room for `expected` entries before it grows: the capacity is the smallest power of two, 16 or more, that is
    /// at least twice that.
    pub fn with_expected(expected: usize) -> Self {
        let mut capacity = 16usize;
        while capacity < expected * 2 {
            capacity <<= 1;
        }
        let mut map = ChunkMap {
            keys: Box::new([]),
            values: Box::new([]),
            mask: 0,
            shift: 0,
            size: 0,
            grow_at: 0,
            free_key_value: None,
            recent: std::array::from_fn(|_| AtomicU32::new(NO_SLOT)),
        };
        map.allocate(capacity);
        map
    }

    /// `ChunkMap.key`: x in the high 32 bits, z in the low.
    #[inline]
    pub const fn key(x: i32, z: i32) -> i64 {
        (x as i64) << 32 | (z as u32 as i64)
    }

    #[inline]
    pub const fn key_x(key: i64) -> i32 {
        (key >> 32) as i32
    }

    #[inline]
    pub const fn key_z(key: i64) -> i32 {
        key as i32
    }

    fn allocate(&mut self, capacity: usize) {
        self.keys = vec![FREE; capacity].into_boxed_slice();
        self.values = std::iter::repeat_with(|| None).take(capacity).collect();
        self.mask = capacity - 1;
        self.shift = 64 - capacity.trailing_zeros();
        self.grow_at = capacity >> 1;
    }

    #[inline]
    fn home(&self, key: i64) -> usize {
        ((key as u64).wrapping_mul(PHI) >> self.shift) as usize
    }

    #[inline]
    fn recent_slot(x: i32, z: i32) -> usize {
        (x & RECENT_MASK | (z & RECENT_MASK) << RECENT_BITS) as usize
    }

    pub fn len(&self) -> usize {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// The table slot holding `key`, if any.
    #[inline]
    fn find(&self, x: i32, z: i32, key: i64) -> Option<usize> {
        let r = &self.recent[Self::recent_slot(x, z)];
        let cached = r.load(Ordering::Relaxed) as usize;
        if self.keys.get(cached) == Some(&key) {
            return Some(cached);
        }
        let mut i = self.home(key);
        loop {
            let k = self.keys[i];
            if k == key {
                r.store(i as u32, Ordering::Relaxed);
                return Some(i);
            }
            if k == FREE {
                return None;
            }
            i = (i + 1) & self.mask;
        }
    }

    /// What is stored under `(x, z)`.
    #[inline]
    pub fn get(&self, x: i32, z: i32) -> Option<&V> {
        let key = Self::key(x, z);
        if key == FREE {
            return self.free_key_value.as_ref();
        }
        let i = self.find(x, z, key)?;
        self.values[i].as_ref()
    }

    #[inline]
    pub fn get_mut(&mut self, x: i32, z: i32) -> Option<&mut V> {
        let key = Self::key(x, z);
        if key == FREE {
            return self.free_key_value.as_mut();
        }
        let i = self.find(x, z, key)?;
        self.values[i].as_mut()
    }

    pub fn contains(&self, x: i32, z: i32) -> bool {
        self.get(x, z).is_some()
    }

    /// Stores `value` under `(x, z)` and returns what was there.
    pub fn insert(&mut self, x: i32, z: i32, value: V) -> Option<V> {
        let key = Self::key(x, z);
        if key == FREE {
            let old = self.free_key_value.replace(value);
            if old.is_none() {
                self.size += 1;
            }
            return old;
        }
        let mut i = self.home(key);
        loop {
            let k = self.keys[i];
            if k == key {
                return self.values[i].replace(value);
            }
            if k == FREE {
                self.keys[i] = key;
                self.values[i] = Some(value);
                self.size += 1;
                if self.size > self.grow_at {
                    self.rehash(self.keys.len() << 1);
                }
                return None;
            }
            i = (i + 1) & self.mask;
        }
    }

    /// Removes what is stored under `(x, z)` and returns it.
    pub fn remove(&mut self, x: i32, z: i32) -> Option<V> {
        let key = Self::key(x, z);
        if key == FREE {
            let old = self.free_key_value.take();
            if old.is_some() {
                self.size -= 1;
            }
            return old;
        }
        let mut i = self.home(key);
        loop {
            let k = self.keys[i];
            if k == key {
                break;
            }
            if k == FREE {
                return None;
            }
            i = (i + 1) & self.mask;
        }
        let old = self.values[i].take();
        self.size -= 1;
        // Backward-shift deletion: later entries of the run move into the hole when their home slot allows, so no
        // lookup stops early at the hole and no tombstones build up.
        let mut hole = i;
        loop {
            i = (i + 1) & self.mask;
            let k = self.keys[i];
            if k == FREE {
                break;
            }
            let home = self.home(k);
            // The entry at i may move to the hole unless its home lies cyclically in (hole, i].
            let stays = if hole <= i { hole < home && home <= i } else { hole < home || home <= i };
            if !stays {
                self.keys[hole] = k;
                self.values[hole] = self.values[i].take();
                hole = i;
            }
        }
        self.keys[hole] = FREE;
        self.values[hole] = None;
        old
    }

    pub fn clear(&mut self) {
        self.keys.fill(FREE);
        self.values.iter_mut().for_each(|v| *v = None);
        self.free_key_value = None;
        self.size = 0;
    }

    fn rehash(&mut self, capacity: usize) {
        let old_keys = std::mem::take(&mut self.keys);
        let mut old_values = std::mem::take(&mut self.values);
        self.allocate(capacity);
        for (j, &key) in old_keys.iter().enumerate() {
            if key != FREE {
                let mut i = self.home(key);
                while self.keys[i] != FREE {
                    i = (i + 1) & self.mask;
                }
                self.keys[i] = key;
                self.values[i] = old_values[j].take();
            }
        }
    }

    /// Every entry as `(x, z, value)`, the kept-aside key first, then in table order (Java's `forEach`).
    pub fn iter(&self) -> impl Iterator<Item = (i32, i32, &V)> {
        let free = self.free_key_value.as_ref().map(|v| (Self::key_x(FREE), Self::key_z(FREE), v));
        let table = self.keys.iter().zip(self.values.iter()).filter_map(|(&k, v)| {
            if k == FREE { None } else { v.as_ref().map(|v| (Self::key_x(k), Self::key_z(k), v)) }
        });
        free.into_iter().chain(table)
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (i32, i32, &mut V)> {
        let free = self.free_key_value.as_mut().map(|v| (Self::key_x(FREE), Self::key_z(FREE), v));
        let table = self.keys.iter().zip(self.values.iter_mut()).filter_map(|(&k, v)| {
            if k == FREE { None } else { v.as_mut().map(|v| (Self::key_x(k), Self::key_z(k), v)) }
        });
        free.into_iter().chain(table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_core::JavaRandom;
    use std::collections::HashMap;

    /// Random inserts, removes and lookups on a small area (so runs collide and deletion shifts), checked against a
    /// HashMap after every step.
    #[test]
    fn behaves_as_a_hash_map() {
        let mut random = JavaRandom::new(42);
        let mut map: ChunkMap<u32> = ChunkMap::with_expected(4);
        let mut reference: HashMap<(i32, i32), u32> = HashMap::new();
        for step in 0..200_000u32 {
            let spread = if step % 1000 < 500 { 24 } else { 3000 };
            let x = random.next_int_bounded(spread) - spread / 2;
            let z = random.next_int_bounded(spread) - spread / 2;
            let (x, z) = if random.next_int_bounded(500) == 0 { (i32::MIN, i32::MIN) } else { (x, z) };
            match random.next_int_bounded(10) {
                0..=3 => assert_eq!(map.insert(x, z, step), reference.insert((x, z), step)),
                4..=6 => assert_eq!(map.remove(x, z), reference.remove(&(x, z))),
                7 => {
                    if let Some(v) = map.get_mut(x, z) {
                        *v += 1;
                    }
                    if let Some(v) = reference.get_mut(&(x, z)) {
                        *v += 1;
                    }
                }
                _ => assert_eq!(map.get(x, z), reference.get(&(x, z))),
            }
            assert_eq!(map.len(), reference.len());
        }
        let mut entries: Vec<_> = map.iter().map(|(x, z, &v)| ((x, z), v)).collect();
        let mut expected: Vec<_> = reference.into_iter().collect();
        entries.sort();
        expected.sort();
        assert_eq!(entries, expected);
    }

    #[test]
    fn keys_pack_like_java() {
        assert_eq!(ChunkMap::<()>::key(-1, -1), -1);
        assert_eq!(ChunkMap::<()>::key(1, -1), 0x1_FFFF_FFFF);
        assert_eq!(ChunkMap::<()>::key_x(ChunkMap::<()>::key(-7, 9)), -7);
        assert_eq!(ChunkMap::<()>::key_z(ChunkMap::<()>::key(-7, 9)), 9);
        assert_eq!(ChunkMap::<()>::key(i32::MIN, i32::MIN), FREE);
    }
}
