//! How block entities with a look of their own are drawn (Java: `net.minecraft.client.renderer.tileentity`): signs
//! with their text, spawners with their mob turning inside, and blocks being moved by a piston.
//!
//! Java looked the renderer up by the block entity's class. Here a block entity is drawn from a [`BlockEntityView`],
//! the fields of it a renderer reads, and [`view_of`] makes the view from the block entity. The block entities
//! themselves are WP05's: `// WP05:` [`view_of`] is where WP05's sign, spawner and piston piece hand their fields over.
//! Until then no block entity of the level is drawn, and the renderers can be driven with views made by hand.

pub mod block_entity;
pub mod block_entity_render_dispatcher;
pub mod mob_spawner;
pub mod piston_piece;
pub mod sign;

pub use block_entity_render_dispatcher::BlockEntityRenderDispatcher;

use pc_core::direction::{STEP_X, STEP_Y, STEP_Z};
use pc_world::block_entity::BlockEntity;

/// What a renderer reads from a block entity.
#[derive(Copy, Clone, Debug)]
pub enum BlockEntityView<'a> {
    Sign(SignView<'a>),
    MobSpawner(MobSpawnerView<'a>),
    PistonPiece(PistonPieceView),
}

/// `SignTileEntity`'s `messages` and `selectedLine` (the line being typed, -1 for none). Which sign it is (standing or
/// on a wall) and which way it faces are read from the level, as Java's `getTile()` and `getData()` did.
#[derive(Copy, Clone, Debug)]
pub struct SignView<'a> {
    pub messages: &'a [String],
    pub selected_line: i32,
}

/// `MobSpawnerTileEntity`'s `getEntityId()`, `spin` and `oSpin`.
#[derive(Copy, Clone, Debug)]
pub struct MobSpawnerView<'a> {
    pub entity_id: &'a str,
    pub spin: f64,
    pub o_spin: f64,
}

/// `PistonPieceEntity`'s fields.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PistonPieceView {
    pub block_id: i32,
    pub facing: i32,
    pub extending: bool,
    pub is_base: bool,
    pub progress: f32,
    pub next_progress: f32,
}

impl PistonPieceView {
    /// `getProgress(a)`: how far it has moved, 0 to 1.
    pub fn get_progress(&self, a: f32) -> f32 {
        let a = if a > 1.0 { 1.0 } else { a };
        self.progress + (self.next_progress - self.progress) * a
    }

    /// `getXOffset(a)`: where it is drawn from its block, along x.
    pub fn get_x_offset(&self, a: f32) -> f32 {
        self.offset(a, &STEP_X)
    }

    pub fn get_y_offset(&self, a: f32) -> f32 {
        self.offset(a, &STEP_Y)
    }

    pub fn get_z_offset(&self, a: f32) -> f32 {
        self.offset(a, &STEP_Z)
    }

    fn offset(&self, a: f32, step: &[i32; 6]) -> f32 {
        let step = step.get(self.facing as usize).copied().unwrap_or(0) as f32;
        if self.extending { (self.get_progress(a) - 1.0) * step } else { (1.0 - self.get_progress(a)) * step }
    }
}

/// The view of a block entity that is drawn; none for one that is not.
///
/// `// WP05:` downcast WP05's sign, spawner and piston piece here and return their views.
pub fn view_of(e: &dyn BlockEntity) -> Option<BlockEntityView<'_>> {
    let _ = e;
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piston_piece_moves_towards_its_block() {
        let mut p = PistonPieceView {
            block_id: 1,
            facing: 5,
            extending: true,
            is_base: false,
            progress: 0.5,
            next_progress: 1.0,
        };
        assert_eq!(p.get_progress(0.5), 0.75);
        assert_eq!(p.get_progress(3.0), 1.0);
        assert_eq!(p.get_x_offset(0.0), -0.5);
        assert_eq!(p.get_y_offset(0.0), 0.0);
        p.extending = false;
        assert_eq!(p.get_x_offset(0.0), 0.5);
    }
}
