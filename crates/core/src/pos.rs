//! Positions: `net.minecraft.Pos`, `world.level.TilePos` and `world.level.ChunkPos`.
//!
//! Ported gameplay code keeps Java's separate `x, y, z` int parameters (docs/PORTING.md); these types are for keys in
//! maps and sets and for new engine code. Their hashes are Rust's own: where Java iterated a hash map keyed by one of
//! these and the order showed in the game, the port must give that order explicitly (docs/PORTING.md, "Iteration
//! order").

/// A block position: `Pos` and `TilePos` in b1.7.3, which differ only in their Java hash.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// `Pos.distanceTo(int, int, int)`. The int products wrap as in Java.
    pub fn distance_to(self, x: i32, y: i32, z: i32) -> f64 {
        let xd = self.x.wrapping_sub(x);
        let yd = self.y.wrapping_sub(y);
        let zd = self.z.wrapping_sub(z);
        (xd.wrapping_mul(xd).wrapping_add(yd.wrapping_mul(yd)).wrapping_add(zd.wrapping_mul(zd)) as f64).sqrt()
    }

    pub const fn chunk(self) -> ChunkPos {
        ChunkPos { x: self.x >> 4, z: self.z >> 4 }
    }

    pub const fn offset(self, facing: i32) -> Self {
        let f = facing as usize;
        Self {
            x: self.x + crate::direction::STEP_X[f],
            y: self.y + crate::direction::STEP_Y[f],
            z: self.z + crate::direction::STEP_Z[f],
        }
    }
}

/// `Pos.compareTo`: by y, then z, then x. Used where b1.7.3 kept positions in a sorted set.
impl Ord for BlockPos {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.y.cmp(&other.y).then(self.z.cmp(&other.z)).then(self.x.cmp(&other.x))
    }
}

impl PartialOrd for BlockPos {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// A chunk column's position, in chunks.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkPos {
    pub x: i32,
    pub z: i32,
}

impl ChunkPos {
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    /// `ChunkPos.hashCode(x, z)`: b1.7.3 used it as a key in its chunk caches. Kept for code that needs the Java order.
    pub const fn java_hash(x: i32, z: i32) -> i32 {
        (if x < 0 { i32::MIN } else { 0 }) | ((x & 32767) << 16) | (if z < 0 { 32768 } else { 0 }) | (z & 32767)
    }

    /// The region file (32 x 32 chunks) this chunk is in.
    pub const fn region(self) -> (i32, i32) {
        (self.x >> 5, self.z >> 5)
    }

    /// The block position of this chunk's lowest north-west corner.
    pub const fn min_block(self) -> BlockPos {
        BlockPos { x: self.x << 4, y: 0, z: self.z << 4 }
    }
}
