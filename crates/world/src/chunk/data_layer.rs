//! `world.level.chunk.DataLayer`: 4-bit values (block data, sky light, block light), two to a byte, for one 16³
//! section.
//!
//! b1.7.3 kept one 16 KB layer per chunk, indexed `x << 11 | z << 7 | y`, with the even index in the low nibble. A
//! section's layer is the same layout cut to sixteen layers: index `x << 8 | z << 4 | (y & 15)`, even index low. A
//! layer whose every value is the same takes no memory: it is just that value (its `fill`), until a different value is
//! set.

/// Nibbles in one section.
pub const SECTION_NIBBLES: usize = 4096;
/// Bytes of a section's nibble array.
pub const SECTION_BYTES: usize = SECTION_NIBBLES / 2;

/// One section's 4096 nibbles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataLayer {
    data: Option<Box<[u8; SECTION_BYTES]>>,
    fill: u8,
}

impl DataLayer {
    /// A layer holding `fill` (0-15) everywhere, taking no memory.
    pub const fn filled(fill: u8) -> Self {
        DataLayer { data: None, fill: fill & 15 }
    }

    /// The value at section index `i` (`x << 8 | z << 4 | y`).
    #[inline]
    pub fn get_index(&self, i: usize) -> i32 {
        match &self.data {
            Some(data) => {
                let b = data[i >> 1];
                (if i & 1 == 0 { b & 15 } else { b >> 4 & 15 }) as i32
            }
            None => self.fill as i32,
        }
    }

    /// Sets the value at section index `i`; only the low four bits of `val` count, as in Java.
    #[inline]
    pub fn set_index(&mut self, i: usize, val: i32) {
        let val = (val & 15) as u8;
        let data = match &mut self.data {
            Some(data) => data,
            None if val == self.fill => return,
            None => self.data.insert(Box::new([self.fill | self.fill << 4; SECTION_BYTES])),
        };
        let slot = &mut data[i >> 1];
        if i & 1 == 0 {
            *slot = *slot & 0xF0 | val;
        } else {
            *slot = *slot & 0x0F | val << 4;
        }
    }

    /// The value at `(x, y & 15, z)`.
    #[inline]
    pub fn get(&self, x: i32, y: i32, z: i32) -> i32 {
        self.get_index(index(x, y, z))
    }

    #[inline]
    pub fn set(&mut self, x: i32, y: i32, z: i32, val: i32) {
        self.set_index(index(x, y, z), val);
    }

    /// Whether the layer takes memory.
    pub fn is_allocated(&self) -> bool {
        self.data.is_some()
    }

    /// The value everywhere, if it is the same everywhere.
    pub fn uniform(&self) -> Option<u8> {
        match &self.data {
            None => Some(self.fill),
            Some(data) => {
                let b = data[0];
                // The whole layer is compared, with no early exit, so that the compiler vectorises it (WP10: loading a
                // chunk spent most of its time here).
                (b & 15 == b >> 4 && data.iter().fold(0, |diff, &x| diff | (x ^ b)) == 0).then_some(b & 15)
            }
        }
    }

    /// Frees the memory of a layer whose values are all the same.
    pub fn compact(&mut self) {
        if self.data.is_some() {
            if let Some(v) = self.uniform() {
                *self = DataLayer::filled(v);
            }
        }
    }

    /// The section's nibbles as b1.7.3 packs them, allocated or not.
    pub fn to_bytes(&self) -> [u8; SECTION_BYTES] {
        match &self.data {
            Some(data) => **data,
            None => [self.fill | self.fill << 4; SECTION_BYTES],
        }
    }

    /// A layer from packed nibbles, compacted.
    pub fn from_bytes(bytes: &[u8; SECTION_BYTES]) -> Self {
        let mut layer = DataLayer { data: Some(Box::new(*bytes)), fill: 0 };
        layer.compact();
        layer
    }
}

/// The section index of `(x, y & 15, z)`.
#[inline]
pub const fn index(x: i32, y: i32, z: i32) -> usize {
    (x << 8 | z << 4 | (y & 15)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nibbles_round_trip_and_compact() {
        let mut layer = DataLayer::filled(15);
        assert_eq!(layer.get(3, 7, 9), 15);
        layer.set(3, 7, 9, 15);
        assert!(!layer.is_allocated());
        layer.set(3, 7, 9, 0x12);
        assert!(layer.is_allocated());
        assert_eq!(layer.get(3, 7, 9), 2);
        assert_eq!(layer.get(3, 6, 9), 15);
        assert_eq!(layer.get(3, 8, 9), 15);
        layer.set(3, 7, 9, 15);
        layer.compact();
        assert!(!layer.is_allocated());
        assert_eq!(layer.uniform(), Some(15));
    }

    #[test]
    fn layout_is_b173_low_nibble_first() {
        let mut layer = DataLayer::filled(0);
        layer.set(0, 0, 0, 1);
        layer.set(0, 1, 0, 2);
        layer.set(1, 0, 0, 3);
        let bytes = layer.to_bytes();
        assert_eq!(bytes[0], 0x21);
        assert_eq!(bytes[(1 << 8) >> 1], 0x03);
    }
}
