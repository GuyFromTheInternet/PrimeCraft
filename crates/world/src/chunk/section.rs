//! A 16³ section of a chunk: blocks, block data, sky light and block light, each in b1.7.3's layout cut to sixteen
//! layers (index `x << 8 | z << 4 | (y & 15)`). Not a Java class: b1.7.3 kept whole 16×128×16 arrays per chunk.
//!
//! Blocks take no memory while the section has none; each [`DataLayer`] takes none while it holds one value
//! everywhere. A chunk keeps no section at all where every block is air, data and block light are 0 and sky light is
//! 15 ([`Section::is_default`]).

use super::data_layer::{DataLayer, SECTION_BYTES, SECTION_NIBBLES, index};
use crate::light::LightLayer;

/// Sky light where a chunk keeps no section.
pub const DEFAULT_SKY_LIGHT: u8 = 15;

/// One 16³ section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    blocks: Option<Box<[u8; SECTION_NIBBLES]>>,
    /// How many blocks are not air.
    non_air: u16,
    pub data: DataLayer,
    pub sky_light: DataLayer,
    pub block_light: DataLayer,
}

impl Default for Section {
    fn default() -> Self {
        Section::new(DEFAULT_SKY_LIGHT)
    }
}

impl Section {
    /// An empty section: air, data 0, block light 0, sky light `sky`.
    pub const fn new(sky: u8) -> Self {
        Section {
            blocks: None,
            non_air: 0,
            data: DataLayer::filled(0),
            sky_light: DataLayer::filled(sky),
            block_light: DataLayer::filled(0),
        }
    }

    #[inline]
    pub fn get_block_index(&self, i: usize) -> i32 {
        match &self.blocks {
            Some(blocks) => blocks[i] as i32,
            None => 0,
        }
    }

    /// The block at `(x, y & 15, z)`, 0-255.
    #[inline]
    pub fn get_block(&self, x: i32, y: i32, z: i32) -> i32 {
        self.get_block_index(index(x, y, z))
    }

    /// Sets the block at section index `i` to `tile` as a byte (Java's `(byte) tile`), and returns the old block.
    #[inline]
    pub fn set_block_index(&mut self, i: usize, tile: i32) -> i32 {
        let new = tile as u8;
        let blocks = match &mut self.blocks {
            Some(blocks) => blocks,
            None if new == 0 => return 0,
            None => self.blocks.insert(Box::new([0; SECTION_NIBBLES])),
        };
        let old = blocks[i];
        blocks[i] = new;
        if old == 0 && new != 0 {
            self.non_air += 1;
        } else if old != 0 && new == 0 {
            self.non_air -= 1;
        }
        old as i32
    }

    #[inline]
    pub fn set_block(&mut self, x: i32, y: i32, z: i32, tile: i32) -> i32 {
        self.set_block_index(index(x, y, z), tile)
    }

    /// How many blocks are not air.
    pub fn non_air_count(&self) -> i32 {
        self.non_air as i32
    }

    pub fn light(&self, layer: LightLayer) -> &DataLayer {
        match layer {
            LightLayer::Sky => &self.sky_light,
            LightLayer::Block => &self.block_light,
        }
    }

    pub fn light_mut(&mut self, layer: LightLayer) -> &mut DataLayer {
        match layer {
            LightLayer::Sky => &mut self.sky_light,
            LightLayer::Block => &mut self.block_light,
        }
    }

    /// Frees what holds one value everywhere.
    pub fn compact(&mut self) {
        if self.non_air == 0 {
            self.blocks = None;
        }
        self.data.compact();
        self.sky_light.compact();
        self.block_light.compact();
    }

    /// Whether this section is what a chunk without it answers: all air, data and block light 0, sky light 15.
    pub fn is_default(&self) -> bool {
        self.non_air == 0
            && self.data.uniform() == Some(0)
            && self.block_light.uniform() == Some(0)
            && self.sky_light.uniform() == Some(DEFAULT_SKY_LIGHT)
    }

    /// The blocks as bytes, allocated or not.
    pub fn blocks_bytes(&self) -> [u8; SECTION_NIBBLES] {
        match &self.blocks {
            Some(blocks) => **blocks,
            None => [0; SECTION_NIBBLES],
        }
    }

    /// A section from its four arrays, compacted.
    pub fn from_arrays(
        blocks: &[u8; SECTION_NIBBLES],
        data: &[u8; SECTION_BYTES],
        sky_light: &[u8; SECTION_BYTES],
        block_light: &[u8; SECTION_BYTES],
    ) -> Self {
        let non_air = blocks.iter().filter(|&&b| b != 0).count() as u16;
        let mut section = Section {
            blocks: (non_air != 0).then(|| Box::new(*blocks)),
            non_air,
            data: DataLayer::from_bytes(data),
            sky_light: DataLayer::from_bytes(sky_light),
            block_light: DataLayer::from_bytes(block_light),
        };
        section.compact();
        section
    }
}
