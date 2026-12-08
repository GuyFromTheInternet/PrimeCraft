//! `client.renderer.entity.HumanoidMobRenderer`'s override of [`MobRenderer`]: what a skeleton or a zombie carries,
//! held in its right hand.

use super::EntityContext;
use super::mob::MobRenderer;
use crate::item_in_hand_renderer;
use crate::terrain::block_renderer::BlockRenderer;
use pc_world::block::blocks;
use pc_world::entity::Entity;
use pc_world::item::ItemStack;

/// `additionalRendering`: the carried item, in the right hand.
pub(crate) fn additional_rendering(r: &mut MobRenderer, c: &mut EntityContext<'_>, e: &dyn Entity) {
    let Some(mob) = e.as_mob() else { return };
    let Some(item) = mob.get_carried_item() else { return };
    c.rs.push_matrix();
    if let Some(h) = r.model.as_humanoid_mut() {
        h.arm0.translate_to(0.0625, &mut c.rs.model_view);
    }
    c.rs.translate(-0.0625, 0.4375, 0.0625);
    hold(c, &item, false);
    item_in_hand_renderer::render_item(c, e, &item);
    c.rs.pop_matrix();
}

/// Whether an item is held as a small block: a block the block renderer can draw as one.
pub(crate) fn is_drawn_as_block(item: &ItemStack) -> bool {
    item.id < 256 && blocks().get(item.id).is_some_and(|t| BlockRenderer::can_render(t.get_render_shape()))
}

/// How a mob holds an item in its hand, from the hand's end: a block upright and small, a tool or weapon pointed
/// forward, anything else flat. A player holds art made mirrored (the fishing rod) turned round (`mirrored`).
pub(crate) fn hold(c: &mut EntityContext<'_>, item: &ItemStack, mirrored: bool) {
    let rs = &mut *c.rs;
    if is_drawn_as_block(item) {
        let mut s = 0.5f32;
        rs.translate(0.0, 0.1875, -0.3125);
        s *= 0.75;
        rs.rotate(20.0, 1.0, 0.0, 0.0);
        rs.rotate(45.0, 0.0, 1.0, 0.0);
        rs.scale(s, -s, s);
    } else if item.get_item().is_some_and(|i| i.is_hand_equipped()) {
        let s = 0.625f32;
        if mirrored && item.get_item().is_some_and(|i| i.is_mirrored_art()) {
            rs.rotate(180.0, 0.0, 0.0, 1.0);
            rs.translate(0.0, -0.125, 0.0);
        }
        rs.translate(0.0, 0.1875, 0.0);
        rs.scale(s, -s, s);
        rs.rotate(-100.0, 1.0, 0.0, 0.0);
        rs.rotate(45.0, 0.0, 1.0, 0.0);
    } else {
        let s = 0.375f32;
        rs.translate(0.25, 0.1875, -0.1875);
        rs.scale(s, s, s);
        rs.rotate(60.0, 0.0, 0.0, 1.0);
        rs.rotate(-90.0, 1.0, 0.0, 0.0);
        rs.rotate(20.0, 0.0, 0.0, 1.0);
    }
}
