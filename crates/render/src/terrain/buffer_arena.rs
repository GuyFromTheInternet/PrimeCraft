//! `client.renderer.terrain.BufferArena`: hands out ranges of a buffer, in whole units (vertices, for the terrain),
//! and takes them back: the bookkeeping only, with no buffer of its own. Each request gets the smallest free range that
//! fits it (best fit), from that range's start; a range given back joins the free ranges either side of it, so the free
//! space never splits into pieces that need not be apart.
//!
//! Free ranges are kept twice: by where they start, to find the neighbours of one given back, and by size, to find the
//! best fit, both in logarithmic time. Sizes and offsets must stay below 2^31. Asking for nothing, or giving back a
//! range that was not taken, is a bug and panics, where Java threw.

use std::collections::{BTreeMap, BTreeSet};

const LIMIT: u64 = 1 << 31;

/// See the module docs.
#[derive(Debug, Default)]
pub struct BufferArena {
    /// Free ranges by start, to their sizes.
    free_by_offset: BTreeMap<u64, u64>,
    /// The same free ranges as `size << 32 | start`, so the first at or above a size is the best fit.
    free_by_size: BTreeSet<u64>,
    capacity: u64,
    used: u64,
    ranges: u32,
}

impl BufferArena {
    pub fn new(capacity: u64) -> Self {
        assert!(capacity < LIMIT, "capacity {capacity}");
        let mut arena = Self { capacity, ..Self::default() };
        if capacity > 0 {
            arena.add_free(0, capacity);
        }
        arena
    }

    /// The start of a newly taken range of the given size, or `None` if no free range is big enough.
    pub fn allocate(&mut self, size: u64) -> Option<u64> {
        assert!(size > 0 && size < LIMIT, "size {size}");
        let fit = *self.free_by_size.range(size << 32..).next()?;
        let range_size = fit >> 32;
        let start = fit & 0xFFFF_FFFF;
        self.remove_free(start, range_size);
        if range_size > size {
            self.add_free(start + size, range_size - size);
        }
        self.used += size;
        self.ranges += 1;
        Some(start)
    }

    /// Gives back a range taken earlier, of the size it was taken with.
    pub fn free(&mut self, start: u64, size: u64) {
        assert!(size > 0 && start + size <= self.capacity, "free {start}+{size} in {}", self.capacity);
        let end = start + size;
        let before = self.free_by_offset.range(..=start).next_back().map(|(&k, &v)| (k, v));
        if let Some((b, bs)) = before {
            assert!(b + bs <= start, "range {start}+{size} overlaps free range {b}+{bs}");
        }
        let after = self.free_by_offset.range(start..).next().map(|(&k, &v)| (k, v));
        if let Some((a, as_)) = after {
            assert!(a >= end, "range {start}+{size} overlaps free range {a}+{as_}");
        }

        self.used -= size;
        self.ranges -= 1;
        let mut new_start = start;
        let mut new_size = size;
        if let Some((b, bs)) = before
            && b + bs == start
        {
            self.remove_free(b, bs);
            new_start = b;
            new_size += bs;
        }
        if let Some((a, as_)) = after
            && a == end
        {
            self.remove_free(a, as_);
            new_size += as_;
        }
        self.add_free(new_start, new_size);
    }

    /// Makes the arena bigger: the new space joins the free range at the end, if there is one.
    pub fn grow(&mut self, new_capacity: u64) {
        assert!(new_capacity >= self.capacity && new_capacity < LIMIT, "grow from {} to {new_capacity}", self.capacity);
        let added = new_capacity - self.capacity;
        if added == 0 {
            return;
        }
        let mut start = self.capacity;
        let mut size = added;
        if let Some((&last, &last_size)) = self.free_by_offset.iter().next_back()
            && last + last_size == self.capacity
        {
            self.remove_free(last, last_size);
            start = last;
            size += last_size;
        }
        self.capacity = new_capacity;
        self.add_free(start, size);
    }

    pub fn capacity(&self) -> u64 {
        self.capacity
    }

    /// How much is taken.
    pub fn used(&self) -> u64 {
        self.used
    }

    /// How many ranges are taken.
    pub fn ranges(&self) -> u32 {
        self.ranges
    }

    /// The biggest range that could be taken now.
    pub fn largest_free(&self) -> u64 {
        self.free_by_size.iter().next_back().map_or(0, |&f| f >> 32)
    }

    /// How many free ranges the free space is in.
    pub fn free_ranges(&self) -> usize {
        self.free_by_offset.len()
    }

    /// Checks the bookkeeping against itself: both indexes alike, no free ranges touching or overlapping, the free and
    /// taken space adding up to the capacity. Panics if not; for tests.
    pub fn verify(&self) {
        assert_eq!(self.free_by_offset.len(), self.free_by_size.len(), "free indexes differ in size");
        let mut free = 0;
        let mut last_end: Option<u64> = None;
        for (&start, &size) in &self.free_by_offset {
            assert!(size > 0, "empty free range at {start}");
            assert!(last_end.is_none_or(|e| start > e), "free ranges touch or overlap at {start}");
            assert!(
                self.free_by_size.contains(&(size << 32 | start)),
                "free range {start}+{size} not in the size index"
            );
            last_end = Some(start + size);
            free += size;
        }
        assert!(last_end.is_none_or(|e| e <= self.capacity), "free range runs past the end");
        assert_eq!(free + self.used, self.capacity, "free + used != capacity");
    }

    fn add_free(&mut self, start: u64, size: u64) {
        self.free_by_offset.insert(start, size);
        self.free_by_size.insert(size << 32 | start);
    }

    fn remove_free(&mut self, start: u64, size: u64) {
        self.free_by_offset.remove(&start);
        self.free_by_size.remove(&(size << 32 | start));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_core::JavaRandom;

    #[test]
    fn best_fit_and_joining() {
        let mut a = BufferArena::new(100);
        let x = a.allocate(10).unwrap();
        let y = a.allocate(20).unwrap();
        let z = a.allocate(30).unwrap();
        assert_eq!((x, y, z), (0, 10, 30));
        a.free(y, 20);
        // A 15 fits the 20 left by y better than the 40 at the end.
        assert_eq!(a.allocate(15), Some(10));
        a.free(10, 15);
        a.free(x, 10);
        a.free(z, 30);
        a.verify();
        assert_eq!(a.free_ranges(), 1);
        assert_eq!(a.largest_free(), 100);
        assert_eq!(a.allocate(101), None);
        a.grow(150);
        assert_eq!(a.largest_free(), 150);
        a.verify();
    }

    #[test]
    fn random_use_keeps_the_books() {
        let mut a = BufferArena::new(1 << 20);
        let mut taken: Vec<(u64, u64)> = Vec::new();
        let mut r = JavaRandom::new(7);
        for _ in 0..20000 {
            if taken.is_empty() || r.next_int_bounded(3) != 0 {
                let size = 1 + r.next_int_bounded(6000) as u64;
                if let Some(start) = a.allocate(size) {
                    taken.push((start, size));
                }
            } else {
                let i = r.next_int_bounded(taken.len() as i32) as usize;
                let (start, size) = taken.swap_remove(i);
                a.free(start, size);
            }
        }
        a.verify();
        assert_eq!(a.ranges() as usize, taken.len());
        for (start, size) in taken.drain(..) {
            a.free(start, size);
        }
        a.verify();
        assert_eq!(a.free_ranges(), 1);
    }

    #[test]
    #[should_panic(expected = "overlaps")]
    fn giving_back_free_space_is_a_bug() {
        let mut a = BufferArena::new(100);
        a.allocate(10);
        a.free(5, 10);
    }
}
