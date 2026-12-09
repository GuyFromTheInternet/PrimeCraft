//! Scheduled block ticks: `Level.tickNextTickList` (a `TreeSet<TickNextTickData>`) and `tickNextTickSet` (a
//! `HashSet` of the same), ordered by due time and then by when each was made.
//!
//! This is the plain port, so blocks can schedule ticks now. WP11 replaces it with the tick wheel (E3), which must
//! give the same order. Java numbered every `TickNextTickData` from one static counter shared by all levels; here
//! each level counts its own, which keeps the order within a level.

use std::collections::{BTreeMap, HashSet};

/// `TickNextTickData`: a block to tick at a place when the level's tick time reaches `delay`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickNextTickData {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub tile_id: i32,
    /// The tick time it is due at (0 for tile id 0).
    pub delay: i64,
    /// The order it was made in: `c`.
    pub c: i64,
}

/// See the module docs.
#[derive(Default)]
pub struct ScheduledTicks {
    list: BTreeMap<(i64, i64), TickNextTickData>,
    /// `equals` and `hashCode` used place and tile id only.
    set: HashSet<(i32, i32, i32, i32)>,
    next_c: i64,
}

impl ScheduledTicks {
    pub fn new() -> Self {
        Self::default()
    }

    /// `new TickNextTickData(x, y, z, tileId)`: takes the next number.
    pub fn make(&mut self, x: i32, y: i32, z: i32, tile_id: i32) -> TickNextTickData {
        let c = self.next_c;
        self.next_c += 1;
        TickNextTickData { x, y, z, tile_id, delay: 0, c }
    }

    /// Adds `td` unless one for the same place and block is waiting.
    pub fn add(&mut self, td: TickNextTickData) {
        if self.set.insert((td.x, td.y, td.z, td.tile_id)) {
            self.list.insert((td.delay, td.c), td);
        }
    }

    /// The first by due time, then by number.
    pub fn first(&self) -> Option<TickNextTickData> {
        self.list.values().next().copied()
    }

    pub fn remove(&mut self, td: &TickNextTickData) {
        self.list.remove(&(td.delay, td.c));
        self.set.remove(&(td.x, td.y, td.z, td.tile_id));
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The set's size, which Java checked against the list's.
    pub fn set_len(&self) -> usize {
        self.set.len()
    }

    /// Moves every waiting tick `by` ticks later (earlier if negative). Their order stays.
    pub fn shift(&mut self, by: i64) {
        let list = std::mem::take(&mut self.list);
        self.list = list
            .into_values()
            .map(|mut td| {
                td.delay += by;
                ((td.delay, td.c), td)
            })
            .collect();
    }

    /// Every waiting tick, in order.
    pub fn iter(&self) -> impl Iterator<Item = &TickNextTickData> {
        self.list.values()
    }
}
