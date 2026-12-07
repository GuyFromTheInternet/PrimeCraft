//! Flat worlds' level source (Java: PrimeCraft's `net.minecraft.world.level.levelgen.FlatLevelSource`): every chunk
//! the same stack of horizontal layers, with no caves, ores, plants or animals. The layer string is read when the
//! dimension is made (`pc_world::dimension::FlatLayers`).

use crate::ChunkBlocks;
use pc_world::dimension::FlatLayers;

/// `FlatLevelSource`.
#[derive(Clone, Debug)]
pub struct FlatLevelSource {
    layers: FlatLayers,
}

impl FlatLevelSource {
    /// `new FlatLevelSource(level, layers)`.
    pub fn new(layers: &FlatLayers) -> Self {
        Self { layers: layers.clone() }
    }

    /// `getSurfaceY()`: the first empty y above the layers.
    pub fn get_surface_y(&self) -> i32 {
        self.layers.surface_y()
    }

    /// `getChunk(x, z)`'s blocks: the column copied into all 256 columns. The same for every chunk.
    pub fn get_chunk(&self, _x: i32, _z: i32, blocks: &mut ChunkBlocks) {
        for column in blocks.chunks_exact_mut(128) {
            column.copy_from_slice(self.layers.column());
        }
    }
}
