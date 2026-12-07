//! `world.level.tile.PistonPieceTile`: a block being moved by a piston. Its shape and collision box follow the moving
//! block, offset by the piston's progress, which its block entity (`PistonPieceEntity`, WP05) holds.

use super::entity::{entity_tile_on_place, entity_tile_on_remove};
use super::{Block, BlockProps, blocks};
use crate::block_entity::BlockEntity;
use crate::level::{Level, LevelSource};
use crate::material;
use pc_core::Aabb;
use pc_core::direction::{STEP_X, STEP_Y, STEP_Z};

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

    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        entity_tile_on_place(self, level, x, y, z);
    }

    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        entity_tile_on_remove(self, level, x, y, z);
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

    /// WP05: the moving block's box, through [`PistonPieceBlock::get_aabb_for`] with the progress, block and facing
    /// of the `PistonPieceEntity` here. Until then there is no piece entity, and Java answers `null` without one.
    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }
}
