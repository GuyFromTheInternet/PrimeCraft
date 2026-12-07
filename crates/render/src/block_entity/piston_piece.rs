//! `client.renderer.tileentity.PistonPieceRenderer`: a block on its way from one place to the next, pushed or pulled
//! by a piston, drawn whole where it is between them. A retracting piston's own arm is drawn with the piston's top.

use super::PistonPieceView;
use super::block_entity::bind_block_atlas;
use crate::entity::Frame;
use crate::light::item_lighting;
use crate::terrain::block_icons::BlockIcons;
use crate::terrain::block_renderer::{BlockRenderer, MeshSettings};
use pc_world::block::piston_base::PistonBaseBlock;
use pc_world::block::{Block, blocks};
use pc_world::ids::block as block_ids;

/// `render(piece, x, y, z, a)` for the piece at block (`bx`, `by`, `bz`), drawn at (`x`, `y`, `z`) from the camera.
/// Java's renderer kept a `TileRenderer` of the level; this makes one for the draw.
#[allow(clippy::too_many_arguments)]
pub fn render(
    frame: &mut Frame<'_>,
    icons: &BlockIcons,
    settings: MeshSettings,
    piece: &PistonPieceView,
    bx: i32,
    by: i32,
    bz: i32,
    x: f64,
    y: f64,
    z: f64,
    a: f32,
) {
    let Some(tile) = blocks().get(piece.block_id) else { return };
    if piece.get_progress(a) >= 1.0 {
        return;
    }
    bind_block_atlas(frame);
    let rs = &mut *frame.rs;
    item_lighting::turn_off(rs);
    rs.blend_func_gl(770, 771);
    rs.enable_blend();
    rs.disable_cull();
    let (fx, fy, fz) = (x as f32, y as f32, z as f32);
    let level = frame.level;
    let mut renderer = BlockRenderer::new(level, icons, settings, frame.t);
    let t = &mut *renderer.t;
    t.begin();
    t.offset(
        (fx - bx as f32 + piece.get_x_offset(a)) as f64,
        (fy - by as f32 + piece.get_y_offset(a)) as f64,
        (fz - bz as f32 + piece.get_z_offset(a)) as f64,
    );
    t.color_i(1, 1, 1);
    if piece.block_id == block_ids::PISTON_ARM && piece.get_progress(a) < 0.5 {
        renderer.tesselate_piston_arm_in_world_no_culling(tile, bx, by, bz, false);
    } else if piece.is_base && !piece.extending {
        renderer.arm_head = tile.downcast_ref::<PistonBaseBlock>().map(|base| base.get_texture(0));
        let arm = blocks().block(block_ids::PISTON_ARM);
        renderer.tesselate_piston_arm_in_world_no_culling(arm, bx, by, bz, piece.get_progress(a) < 0.5);
        renderer.arm_head = None;
        renderer.t.offset((fx - bx as f32) as f64, (fy - by as f32) as f64, (fz - bz as f32) as f64);
        renderer.tesselate_piston_base_in_world_no_culling(tile, bx, by, bz);
    } else {
        renderer.tesselate_in_world_no_culling(tile, bx, by, bz);
    }
    let t = renderer.t;
    t.offset(0.0, 0.0, 0.0);
    t.end(frame.rs);
    item_lighting::turn_on(frame.rs);
}
