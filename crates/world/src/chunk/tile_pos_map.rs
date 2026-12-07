//! A map keyed by `TilePos` that iterates in the order Java's `HashMap<TilePos, _>` did: a chunk's block entities
//! (`LevelChunk.tileEntities`), and the `HashSet<TilePos>`s of blocks (redstone dust's `toUpdate`, with `()` values).
//!
//! The order shows in the game. A chunk being loaded hands its block entities to the level in this order, the level
//! ticks them in the order it got them, and mob spawners draw from the level's random as they tick. So this map does
//! what `java.util.HashMap` did with `TilePos` keys: `TilePos.hashCode()` (`x * 8976890 + y * 981131 + z`), spread by
//! `h ^ (h >>> 16)`, a table of 16 buckets that doubles when more than three quarters full, or when a bucket reaches
//! nine entries while the table is smaller than 64, and buckets that keep their entries in the order they came,
//! splitting in order when the table grows.
//!
//! One difference: Java turned a bucket of nine or more entries into a tree once the table had 64 buckets, which can
//! change the order within that bucket. That needs about fifty entries, most of them colliding in one bucket; this
//! map keeps such buckets as lists.

use pc_core::pos::BlockPos;

const INITIAL_CAPACITY: usize = 16;
const TREEIFY_THRESHOLD: usize = 8;
const MIN_TREEIFY_CAPACITY: usize = 64;

/// `TilePos.hashCode()`.
#[inline]
pub const fn tile_pos_hash(pos: BlockPos) -> i32 {
    pos.x.wrapping_mul(8976890).wrapping_add(pos.y.wrapping_mul(981131)).wrapping_add(pos.z)
}

/// `HashMap.hash(key)`: the hash code with its high half folded into the low.
#[inline]
const fn spread(h: i32) -> i32 {
    h ^ ((h as u32) >> 16) as i32
}

/// See the module docs.
///
/// A value can be taken out and put back without its entry losing its place ([`TilePosMap::take`],
/// [`TilePosMap::put_back`]): the level does that to tick a block entity. While taken, the entry is there (it counts,
/// and keeps its place) but has no value to read.
#[derive(Clone, Debug)]
pub struct TilePosMap<V> {
    buckets: Vec<Vec<(BlockPos, Option<V>)>>,
    size: usize,
}

impl<V> Default for TilePosMap<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> TilePosMap<V> {
    /// An empty map. Like Java's, it makes its table on the first insert.
    pub const fn new() -> Self {
        TilePosMap { buckets: Vec::new(), size: 0 }
    }

    /// How many entries, taken ones included.
    pub fn len(&self) -> usize {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    #[inline]
    fn bucket_of(&self, pos: BlockPos) -> usize {
        (spread(tile_pos_hash(pos)) as u32 as usize) & (self.buckets.len() - 1)
    }

    fn slot(&self, pos: BlockPos) -> Option<&Option<V>> {
        if self.buckets.is_empty() {
            return None;
        }
        self.buckets[self.bucket_of(pos)].iter().find(|(p, _)| *p == pos).map(|(_, v)| v)
    }

    fn slot_mut(&mut self, pos: BlockPos) -> Option<&mut Option<V>> {
        if self.buckets.is_empty() {
            return None;
        }
        let b = self.bucket_of(pos);
        self.buckets[b].iter_mut().find(|(p, _)| *p == pos).map(|(_, v)| v)
    }

    pub fn get(&self, pos: BlockPos) -> Option<&V> {
        self.slot(pos)?.as_ref()
    }

    pub fn get_mut(&mut self, pos: BlockPos) -> Option<&mut V> {
        self.slot_mut(pos)?.as_mut()
    }

    /// Whether there is an entry, taken or not.
    pub fn contains(&self, pos: BlockPos) -> bool {
        self.slot(pos).is_some()
    }

    /// Whether there is an entry whose value is taken out.
    pub fn is_taken(&self, pos: BlockPos) -> bool {
        matches!(self.slot(pos), Some(None))
    }

    /// `put`: replaces the value in place if the key is there (taken or not), or adds it at the end of its bucket.
    pub fn insert(&mut self, pos: BlockPos, value: V) -> Option<V> {
        if let Some(slot) = self.slot_mut(pos) {
            return slot.replace(value);
        }
        if self.buckets.is_empty() {
            self.resize();
        }
        let b = self.bucket_of(pos);
        self.buckets[b].push((pos, Some(value)));
        if self.buckets[b].len() > TREEIFY_THRESHOLD && self.buckets.len() < MIN_TREEIFY_CAPACITY {
            // treeifyBin on a small table grows it instead.
            self.resize();
        }
        self.size += 1;
        if self.size > self.threshold() {
            self.resize();
        }
        None
    }

    /// Removes the entry, taken or not, and returns its value if it had one.
    pub fn remove(&mut self, pos: BlockPos) -> Option<V> {
        if self.buckets.is_empty() {
            return None;
        }
        let b = self.bucket_of(pos);
        let i = self.buckets[b].iter().position(|(p, _)| *p == pos)?;
        self.size -= 1;
        self.buckets[b].remove(i).1
    }

    /// Takes the value out, leaving its entry in place.
    pub fn take(&mut self, pos: BlockPos) -> Option<V> {
        self.slot_mut(pos)?.take()
    }

    /// Puts a taken value back. If the entry is gone, or has a value again, the value comes back as the error.
    pub fn put_back(&mut self, pos: BlockPos, value: V) -> Result<(), V> {
        match self.slot_mut(pos) {
            Some(slot @ None) => {
                *slot = Some(value);
                Ok(())
            }
            _ => Err(value),
        }
    }

    /// The table's capacity times 0.75.
    fn threshold(&self) -> usize {
        self.buckets.len() * 3 / 4
    }

    /// `HashMap.resize`: 16 buckets at first, then twice as many, each bucket split in order into the same index and
    /// the index plus the old capacity.
    fn resize(&mut self) {
        let old_cap = self.buckets.len();
        let new_cap = if old_cap == 0 { INITIAL_CAPACITY } else { old_cap << 1 };
        let old = std::mem::replace(&mut self.buckets, std::iter::repeat_with(Vec::new).take(new_cap).collect());
        for bucket in old {
            for (pos, value) in bucket {
                let b = self.bucket_of(pos);
                self.buckets[b].push((pos, value));
            }
        }
    }

    pub fn clear(&mut self) {
        for bucket in &mut self.buckets {
            bucket.clear();
        }
        self.size = 0;
    }

    /// Entries with values, in Java's iteration order.
    pub fn iter(&self) -> impl Iterator<Item = (BlockPos, &V)> {
        self.buckets.iter().flatten().filter_map(|(p, v)| v.as_ref().map(|v| (*p, v)))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (BlockPos, &mut V)> {
        self.buckets.iter_mut().flatten().filter_map(|(p, v)| v.as_mut().map(|v| (*p, v)))
    }

    /// Every key, taken or not, in Java's iteration order.
    pub fn keys(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.buckets.iter().flatten().map(|(p, _)| *p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_tile_pos_hash_code() {
        assert_eq!(tile_pos_hash(BlockPos::new(1, 2, 3)), 8976890 + 2 * 981131 + 3);
        assert_eq!(tile_pos_hash(BlockPos::new(15, 127, 15)), 15 * 8976890 + 127 * 981131 + 15);
    }

    #[test]
    fn replaces_in_place_and_grows_in_order() {
        let mut map = TilePosMap::new();
        for i in 0..40 {
            map.insert(BlockPos::new(i % 16, i * 3 % 128, i / 3 % 16), i);
        }
        assert_eq!(map.len(), 40);
        let before: Vec<_> = map.keys().collect();
        map.insert(before[5], 99);
        let after: Vec<_> = map.keys().collect();
        assert_eq!(before, after);
        assert_eq!(map.get(before[5]), Some(&99));
        let v = *map.get(before[6]).expect("present");
        assert_eq!(map.take(before[6]), Some(v));
        assert!(map.is_taken(before[6]) && map.get(before[6]).is_none());
        assert_eq!(map.keys().collect::<Vec<_>>(), before);
        assert!(map.put_back(before[6], v).is_ok());
        assert!(map.put_back(before[6], v).is_err());
        assert_eq!(map.remove(before[5]), Some(99));
        assert_eq!(map.len(), 39);
    }
}
