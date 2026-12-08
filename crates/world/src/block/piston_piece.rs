//! `world.level.tile.PistonPieceTile`: a block being moved by a piston. Its shape and collision box follow the moving
//! block, offset by the piston's progress, which its block entity ([`PistonPieceBlockEntity`]) holds.

use super::entity::entity_tile_on_remove;
use super::{Block, BlockProps, blocks};
use crate::block_entity::piston_piece::finish_move;
use crate::block_entity::{BlockEntity, PistonPieceBlockEntity};
use crate::entity::Entity;
use crate::level::{Level, LevelSource};
use crate::material;
use pc_core::direction::{STEP_X, STEP_Y, STEP_Z};
use pc_core::{Aabb, JavaRandom};

/// `getPieceEntity`: the piece's block entity there.
fn get_piece_entity(level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Option<&PistonPieceBlockEntity> {
    level.get_tile_entity(x, y, z)?.downcast_ref::<PistonPieceBlockEntity>()
}

/// `PistonPieceTile.newTileEntity(blockId, blockData, facing, extending, isBase)`.
pub fn new_tile_entity(
    block_id: i32,
    block_data: i32,
    facing: i32,
    extending: bool,
    is_base: bool,
) -> Box<dyn BlockEntity> {
    Box::new(PistonPieceBlockEntity::new(block_id, block_data, facing, extending, is_base))
}

pub struct PistonPieceBlock {
    props: BlockProps,
}

impl PistonPieceBlock {
    pub fn new(id: i32) -> Self {
        PistonPieceBlock {
            props: super::entity::entity_tile_props(id, &material::PISTON, false).set_destroy_time(-1.0),
        }
    }

    /// `getAABB(level, x, y, z, t, progress, facing)`: block `t`'s box at the place, moved back along `facing` by
    /// `progress`. The subtractions are double minus `int * float` (a float product), as in Java.
    pub fn get_aabb_for(
        &self,
        level: &dyn LevelSource,
        x: i32,
        y: i32,
        z: i32,
        t: i32,
        progress: f32,
        facing: i32,
    ) -> Option<Aabb> {
        if t != 0 && t != self.props.id {
            let mut aabb = blocks().get(t)?.get_aabb(level, x, y, z)?;
            let f = facing as usize;
            aabb.x0 -= (STEP_X[f] as f32 * progress) as f64;
            aabb.x1 -= (STEP_X[f] as f32 * progress) as f64;
            aabb.y0 -= (STEP_Y[f] as f32 * progress) as f64;
            aabb.y1 -= (STEP_Y[f] as f32 * progress) as f64;
            aabb.z0 -= (STEP_Z[f] as f32 * progress) as f64;
            aabb.z1 -= (STEP_Z[f] as f32 * progress) as f64;
            Some(aabb)
        } else {
            None
        }
    }
}

impl Block for PistonPieceBlock {
    block_props!();

    /// Nothing: the piston gives the piece its block entity.
    fn on_place(&self, _level: &mut Level, _x: i32, _y: i32, _z: i32) {}

    /// A piece replaced before it lands finishes its move at once (and its block does not come back, as the place
    /// holds something else); without a piece, `EntityTile`'s.
    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.get_tile_entity_mut(x, y, z).is_some_and(|e| e.downcast_ref::<PistonPieceBlockEntity>().is_some()) {
            finish_move(level, x, y, z);
        } else {
            entity_tile_on_remove(self, level, x, y, z);
        }
    }

    fn may_place(&self, _level: &Level, _x: i32, _y: i32, _z: i32) -> bool {
        false
    }

    fn may_place_on_face(&self, _level: &Level, _x: i32, _y: i32, _z: i32, _face: i32) -> bool {
        false
    }

    /// A piece with no block entity left is cleared by a right click.
    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, _player: &mut dyn Entity) -> bool {
        if !level.is_online && level.get_tile_entity_mut(x, y, z).is_none() {
            level.set_tile(x, y, z, 0);
            true
        } else {
            false
        }
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        0
    }

    /// Drops what the moving block would drop.
    fn spawn_resources_odds(&self, level: &mut Level, x: i32, y: i32, z: i32, _data: i32, _odds: f32) {
        if !level.is_online {
            let piece = get_piece_entity(level, x, y, z).map(|p| (p.get_block_id(), p.get_data()));
            if let Some((block_id, data)) = piece {
                if let Some(b) = blocks().get(block_id) {
                    b.spawn_resources(level, x, y, z, data);
                }
            }
        }
    }

    /// Java's body tested for a missing block entity and did nothing either way; the test made one if it was missing.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if !level.is_online {
            let _ = level.get_tile_entity_mut(x, y, z);
        }
    }

    /// `updateShape`: the moving block's shape, moved back along the facing by the progress.
    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let Some(piece) = get_piece_entity(level, x, y, z) else { return self.props.shape };
        let Some(tile) = blocks().get(piece.get_block_id()) else { return self.props.shape };
        if tile.id() == self.props.id {
            return self.props.shape;
        }
        let s = tile.get_shape(level, x, y, z);
        let mut progress = piece.get_progress(0.0);
        if piece.is_extending() {
            progress = 1.0 - progress;
        }
        let f = piece.get_facing() as usize;
        Aabb::new(
            s.x0 - (STEP_X[f] as f32 * progress) as f64,
            s.y0 - (STEP_Y[f] as f32 * progress) as f64,
            s.z0 - (STEP_Z[f] as f32 * progress) as f64,
            s.x1 - (STEP_X[f] as f32 * progress) as f64,
            s.y1 - (STEP_Y[f] as f32 * progress) as f64,
            s.z1 - (STEP_Z[f] as f32 * progress) as f64,
        )
    }

    /// Java's `newTileEntity()` returns null: the piston makes the piece's block entity itself.
    fn new_tile_entity(&self) -> Option<Box<dyn BlockEntity>> {
        None
    }

    fn get_render_shape(&self) -> i32 {
        -1
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    /// The moving block's box, through [`PistonPieceBlock::get_aabb_for`] with the progress, block and facing of the
    /// piece here; none without a piece.
    fn get_aabb(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Option<Aabb> {
        let piece = get_piece_entity(level, x, y, z)?;
        let mut progress = piece.get_progress(0.0);
        if piece.is_extending() {
            progress = 1.0 - progress;
        }
        self.get_aabb_for(level, x, y, z, piece.get_block_id(), progress, piece.get_facing())
    }
}
