//! How block entities with a look of their own are drawn (Java: `net.minecraft.client.renderer.tileentity`): signs
//! with their text, spawners with their mob turning inside, and blocks being moved by a piston.
//!
//! Java looked the renderer up by the block entity's class. Here a block entity is drawn from a [`BlockEntityView`],
//! the fields of it a renderer reads, and [`view_of`] makes the view from WP05's sign, spawner or piston piece. The
//! renderers can also be driven with views made by hand.

pub mod block_entity;
pub mod block_entity_render_dispatcher;
pub mod mob_spawner;
pub mod piston_piece;
pub mod sign;

pub use block_entity_render_dispatcher::BlockEntityRenderDispatcher;

use pc_core::direction::{STEP_X, STEP_Y, STEP_Z};
use pc_world::block_entity::{BlockEntity, MobSpawnerBlockEntity, PistonPieceBlockEntity, SignBlockEntity};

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

/// The view of a block entity that is drawn: a sign, a mob spawner or a piston piece. None for any other, which has no
/// renderer (`TileEntityRenderDispatcher.hasRenderer`).
pub fn view_of(e: &dyn BlockEntity) -> Option<BlockEntityView<'_>> {
    let any = e.as_any();
    if let Some(sign) = any.downcast_ref::<SignBlockEntity>() {
        return Some(BlockEntityView::Sign(SignView { messages: &sign.messages, selected_line: sign.selected_line }));
    }
    if let Some(spawner) = any.downcast_ref::<MobSpawnerBlockEntity>() {
        return Some(BlockEntityView::MobSpawner(MobSpawnerView {
            entity_id: &spawner.entity_id,
            spin: spawner.spin,
            o_spin: spawner.o_spin,
        }));
    }
    if let Some(piece) = any.downcast_ref::<PistonPieceBlockEntity>() {
        return Some(BlockEntityView::PistonPiece(PistonPieceView {
            block_id: piece.block_id,
            facing: piece.facing,
            extending: piece.extending,
            is_base: piece.is_base,
            progress: piece.progress,
            next_progress: piece.next_progress,
        }));
    }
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

    #[test]
    fn the_views_carry_the_block_entities_fields() {
        let mut sign = SignBlockEntity::default();
        sign.messages[1] = "Hello".into();
        sign.selected_line = 2;
        let Some(BlockEntityView::Sign(view)) = view_of(&sign) else { panic!("a sign has a view") };
        assert_eq!(view.messages[1], "Hello");
        assert_eq!(view.selected_line, 2);

        let spawner = MobSpawnerBlockEntity { spin: 3.0, o_spin: 2.0, ..MobSpawnerBlockEntity::default() };
        let Some(BlockEntityView::MobSpawner(view)) = view_of(&spawner) else { panic!("a spawner has a view") };
        assert_eq!((view.entity_id, view.spin, view.o_spin), (spawner.entity_id.as_str(), 3.0, 2.0));

        let mut piece = PistonPieceBlockEntity::new(1, 0, 5, true, false);
        piece.next_progress = 0.5;
        let Some(BlockEntityView::PistonPiece(view)) = view_of(&piece) else { panic!("a piece has a view") };
        for a in [0.0, 0.25, 1.0] {
            assert_eq!(view.get_x_offset(a), piece.get_x_offset(a));
            assert_eq!(view.get_progress(a), piece.get_progress(a));
        }

        assert!(view_of(&pc_world::block_entity::FurnaceBlockEntity::default()).is_none());
    }
}
