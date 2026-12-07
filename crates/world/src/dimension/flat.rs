//! Flat worlds' layers (Java: PrimeCraft's `net.minecraft.world.level.dimension.FlatDimension`, and the constructor of
//! `levelgen.FlatLevelSource` that reads the layer string). The string is read here, when the dimension is made, so
//! that a bad one is an error at that moment and generation itself cannot fail.

use crate::ids::block;
use thiserror::Error;

/// `FlatLevelSource.DEFAULT_LAYERS`: bedrock, 59 stone, 3 dirt and grass, with the surface at y = 64.
pub const DEFAULT_LAYERS: &str = "1*7,59*1,3*3,1*2";

/// Why a layer string was refused. Java threw `NumberFormatException` or `IllegalArgumentException` for these.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum FlatLayersError {
    #[error("For input string: \"{0}\"")]
    BadNumber(String),
    #[error("Unknown block id {id} in flat layers \"{layers}\"")]
    UnknownBlock { id: i32, layers: String },
}

/// A flat world's column of blocks, bottom up, as `FlatLevelSource` builds it from its layer string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatLayers {
    /// The string it was read from: the flat dimension keeps it.
    layers: String,
    column: [u8; 128],
    surface_y: i32,
}

/// `String.trim()`: Java trims every char up to and including the space, and nothing else.
fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// `Integer.parseInt`. Java also takes digits of other scripts; only ASCII digits are taken here.
fn parse_int(s: &str) -> Result<i32, FlatLayersError> {
    s.parse::<i32>().map_err(|_| FlatLayersError::BadNumber(s.to_owned()))
}

impl FlatLayers {
    /// `new FlatLevelSource(level, layers)`: reads `"count*block"` entries, bottom up, separated by commas. A count may
    /// be left out (`"7"` is one bedrock), and layers past y = 127 are dropped.
    pub fn parse(layers: &str) -> Result<Self, FlatLayersError> {
        let mut column = [0u8; 128];
        let mut y = 0usize;
        for entry in layers.split(',') {
            let entry = java_trim(entry);
            if entry.is_empty() {
                continue;
            }
            let mut count = 1;
            let mut block_name = entry;
            if let Some(star) = entry.find('*') {
                count = parse_int(java_trim(&entry[..star]))?;
                block_name = java_trim(&entry[star + 1..]);
            }
            let id = parse_int(block_name)?;
            // Tile.tiles has a block at every id from 1 to COUNT - 1, and none above.
            if id < 0 || id > 255 || id != 0 && id >= block::COUNT {
                return Err(FlatLayersError::UnknownBlock { id, layers: layers.to_owned() });
            }
            let mut i = 0;
            while i < count && y < 128 {
                column[y] = id as u8;
                y += 1;
                i += 1;
            }
        }
        Ok(Self { layers: layers.to_owned(), column, surface_y: y as i32 })
    }

    /// The default layers.
    pub fn default_layers() -> Self {
        Self::parse(DEFAULT_LAYERS).expect("the default layers parse")
    }

    /// The string these layers were read from.
    pub fn layers(&self) -> &str {
        &self.layers
    }

    /// The column of block ids, from y = 0 up.
    pub fn column(&self) -> &[u8; 128] {
        &self.column
    }

    /// `getSurfaceY()`: the first empty y above the layers, where a mob standing on the surface has its feet.
    pub fn surface_y(&self) -> i32 {
        self.surface_y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_layers() {
        let f = FlatLayers::default_layers();
        assert_eq!(f.surface_y(), 64);
        assert_eq!(f.column()[0], 7);
        assert_eq!(f.column()[1], 1);
        assert_eq!(f.column()[59], 1);
        assert_eq!(f.column()[60], 3);
        assert_eq!(f.column()[63], 2);
        assert_eq!(f.column()[64], 0);
    }

    #[test]
    fn entries_and_errors() {
        let f = FlatLayers::parse(" 7 , ,2 * 3,200*1,").unwrap();
        assert_eq!(f.surface_y(), 128);
        assert_eq!(&f.column()[..4], &[7, 3, 3, 1]);
        assert_eq!(FlatLayers::parse("").unwrap().surface_y(), 0);
        assert_eq!(FlatLayers::parse("-3*1").unwrap().surface_y(), 0);
        assert!(matches!(FlatLayers::parse("1*x"), Err(FlatLayersError::BadNumber(_))));
        assert!(matches!(FlatLayers::parse("102"), Err(FlatLayersError::UnknownBlock { id: 102, .. })));
        assert!(matches!(FlatLayers::parse("-1"), Err(FlatLayersError::UnknownBlock { id: -1, .. })));
        assert!(FlatLayers::parse("0,101").is_ok());
    }
}
