//! `world.level.tile.entity.PistonPieceEntity`: a block on its way between two places, moved by a piston over two
//! ticks, and pushing the entities in its path (Java: `PistonPieceEntity`).

use super::{BlockEntity, BlockEntityBase, block_entity_load, block_entity_save};
use crate::block::blocks;
use crate::block::piston_piece::PistonPieceBlock;
use crate::ids::block as tile;
use crate::level::{Level, with_entity_query};
use pc_core::direction::{STEP_X, STEP_Y, STEP_Z};
use pc_core::pos::BlockPos;
use pc_nbt::CompoundTag;
use std::any::Any;

/// See the module docs. The renderer (WP17) reads `block_id`, `block_data`, `facing`, `extending` and the progress
/// ([`PistonPieceBlockEntity::get_progress`] and the offsets).
#[derive(Clone, Debug, Default)]
pub struct PistonPieceBlockEntity {
    pub base: BlockEntityBase,
    /// `blockId`: the block being moved.
    pub block_id: i32,
    /// `blockData`: its data.
    pub block_data: i32,
    /// `facing`: the way the piston faces.
    pub facing: i32,
    /// `extending`: pushed out (true) or pulled back.
    pub extending: bool,
    /// `isBase`: the piston's own base moving (a sticky piston's arm pulled back). Not saved.
    pub is_base: bool,
    /// `nextProgress`.
    pub next_progress: f32,
    /// `progress`: 0 when it starts, 1 when it lands.
    pub progress: f32,
}

impl PistonPieceBlockEntity {
    /// `new PistonPieceEntity(blockId, blockData, facing, extending, isBase)` (`PistonPieceTile.newTileEntity`).
    pub fn new(block_id: i32, block_data: i32, facing: i32, extending: bool, is_base: bool) -> Self {
        PistonPieceBlockEntity {
            base: BlockEntityBase::default(),
            block_id,
            block_data,
            facing,
            extending,
            is_base,
            next_progress: 0.0,
            progress: 0.0,
        }
    }

    pub fn get_block_id(&self) -> i32 {
        self.block_id
    }

    /// `getData()`: the moving block's data (it overrides `TileEntity.getData`).
    pub fn get_data(&self) -> i32 {
        self.block_data
    }

    pub fn is_extending(&self) -> bool {
        self.extending
    }

    pub fn get_facing(&self) -> i32 {
        self.facing
    }

    pub fn is_base(&self) -> bool {
        self.is_base
    }

    /// `getProgress(a)`: between the last tick's progress and the next, `a` at most 1.
    pub fn get_progress(&self, a: f32) -> f32 {
        let a = if a > 1.0 { 1.0 } else { a };
        self.progress + (self.next_progress - self.progress) * a
    }

    pub fn get_x_offset(&self, a: f32) -> f32 {
        self.offset(a, STEP_X[self.facing as usize])
    }

    pub fn get_y_offset(&self, a: f32) -> f32 {
        self.offset(a, STEP_Y[self.facing as usize])
    }

    pub fn get_z_offset(&self, a: f32) -> f32 {
        self.offset(a, STEP_Z[self.facing as usize])
    }

    fn offset(&self, a: f32, step: i32) -> f32 {
        if self.extending {
            (self.get_progress(a) - 1.0) * step as f32
        } else {
            (1.0 - self.get_progress(a)) * step as f32
        }
    }

    /// `moveEntities(progress, amount)`: moves every entity in the block's box at `progress` by `amount` along the
    /// facing.
    ///
    /// Java's piece was in its chunk while it ticked, so the entities it moved collided with it. Here it is taken out
    /// to tick, so a copy of it stands in its place while they move.
    fn move_entities(&self, level: &mut Level, progress: f32, amount: f32) {
        let progress = if !self.extending { progress - 1.0 } else { 1.0 - progress };
        let (x, y, z) = (self.base.x, self.base.y, self.base.z);
        let Some(bb) = piston_piece_block().get_aabb_for(level, x, y, z, self.block_id, progress, self.facing) else {
            return;
        };
        let f = self.facing as usize;
        let (xa, ya, za) = (
            (amount * STEP_X[f] as f32) as f64,
            (amount * STEP_Y[f] as f32) as f64,
            (amount * STEP_Z[f] as f32) as f64,
        );
        with_entity_query(|ids| {
            level.get_entities_into(None, &bb, ids);
            if ids.is_empty() {
                return;
            }
            let local = BlockPos::new(x & 15, y, z & 15);
            let stand_in = level
                .get_chunk_mut(x >> 4, z >> 4)
                .is_some_and(|c| c.block_entities.put_back(local, Box::new(self.clone())).is_ok());
            for &id in ids.iter() {
                level.with_entity(id, |e, level| e.move_(level, xa, ya, za));
            }
            if stand_in {
                if let Some(c) = level.get_chunk_mut(x >> 4, z >> 4) {
                    c.block_entities.take(local);
                }
            }
        });
    }
}

/// `Tile.pistonPiece`.
fn piston_piece_block() -> &'static PistonPieceBlock {
    blocks().block(tile::PISTON_PIECE).downcast_ref::<PistonPieceBlock>().expect("the piston piece")
}

/// `finishMove()` on the piece at `(x, y, z)`, if one is there and has not landed: it lands at once, leaves the level,
/// and the block it carries takes its place (unless something else has).
pub fn finish_move(level: &mut Level, x: i32, y: i32, z: i32) {
    let Some(piece) = level.get_tile_entity_mut(x, y, z).and_then(|e| e.downcast_mut::<PistonPieceBlockEntity>())
    else {
        return;
    };
    if piece.progress < 1.0 {
        piece.progress = 1.0;
        piece.next_progress = 1.0;
        let (block_id, block_data) = (piece.block_id, piece.block_data);
        if let Some(mut removed) = level.remove_tile_entity(x, y, z) {
            removed.set_removed();
        }
        if level.get_tile(x, y, z) == tile::PISTON_PIECE {
            level.set_tile_and_data(x, y, z, block_id, block_data);
        }
    }
}

impl BlockEntity for PistonPieceBlockEntity {
    fn base(&self) -> &BlockEntityBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut BlockEntityBase {
        &mut self.base
    }

    fn save_id(&self) -> &'static str {
        "Piston"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn load(&mut self, tag: &CompoundTag) {
        block_entity_load(&mut self.base, tag);
        self.block_id = tag.get_int("blockId");
        self.block_data = tag.get_int("blockData");
        self.facing = tag.get_int("facing");
        self.progress = tag.get_float("progress");
        self.next_progress = self.progress;
        self.extending = tag.get_boolean("extending");
    }

    fn save(&self, tag: &mut CompoundTag) {
        block_entity_save(self.save_id(), &self.base, tag);
        tag.put_int("blockId", self.block_id);
        tag.put_int("blockData", self.block_data);
        tag.put_int("facing", self.facing);
        tag.put_float("progress", self.progress);
        tag.put_boolean("extending", self.extending);
    }

    /// `tick`: half a block a tick. On landing it pushes once more, leaves, and its block takes the place.
    fn tick(&mut self, level: &mut Level) {
        self.progress = self.next_progress;
        if self.progress >= 1.0 {
            self.move_entities(level, 1.0, 0.25);
            let (x, y, z) = (self.base.x, self.base.y, self.base.z);
            level.remove_tile_entity(x, y, z);
            self.base.removed = true;
            if level.get_tile(x, y, z) == tile::PISTON_PIECE {
                level.set_tile_and_data(x, y, z, self.block_id, self.block_data);
            }
        } else {
            self.next_progress += 0.5;
            if self.next_progress >= 1.0 {
                self.next_progress = 1.0;
            }
            if self.extending {
                self.move_entities(level, self.next_progress, self.next_progress - self.progress + 0.0625);
            }
        }
    }
}
