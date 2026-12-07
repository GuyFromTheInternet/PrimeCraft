//! `client.renderer.entity.PlayerRenderer`'s overrides of [`MobRenderer`]: a player's armour in its four layers, the
//! block worn on its head, what it holds, its name over it, and lying in bed.
//!
//! Skins, cloaks and deadmau5's ears came over HTTP; that is left out, so a player wears the default skin and no cloak,
//! as the Java game drew one whose download failed.

use super::mob::{self, MobRenderer, draw_name_backing, render_name_tag};
use super::{EntityContext, humanoid_mob};
use crate::item_in_hand_renderer;
use crate::model::Model;
use crate::model::humanoid::HumanoidModel;
use pc_world::block::blocks;
use pc_world::entity::Entity;
use pc_world::item::ItemStack;
use pc_world::item::armor::ArmorItem;

/// `MATERIAL_NAMES`: the armour textures' names, by `ArmorItem.renderIndex`.
const MATERIAL_NAMES: [&str; 5] = ["cloth", "chain", "iron", "diamond", "gold"];
/// The armour models' places in [`MobRenderer::armors`]: `armorParts1` (1.0) and `armorParts2` (0.5).
const ARMOR_PARTS_1: usize = 0;
const ARMOR_PARTS_2: usize = 1;

fn humanoid(model: &mut dyn Model) -> &mut HumanoidModel {
    model.as_humanoid_mut().expect("the player's models are humanoid")
}

/// Sets what the player's three models share: holding something in the right hand, and sneaking.
fn set_flags(r: &mut MobRenderer, holding_right_hand: bool, sneaking: bool) {
    for m in std::iter::once(&mut r.model).chain(r.armors.iter_mut()) {
        let h = humanoid(m.as_mut());
        h.holding_right_hand = holding_right_hand;
        h.sneaking = sneaking;
    }
}

/// `PlayerRenderer.render`: the hand is raised while it holds something, the player crouches while sneaking (lower,
/// unless it is the local player, whose eyes are lowered instead), and is drawn as any mob.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render(
    r: &mut MobRenderer,
    c: &mut EntityContext<'_>,
    e: &dyn Entity,
    x: f64,
    y: f64,
    z: f64,
    rot: f32,
    a: f32,
) {
    let Some(p) = e.as_player() else { return };
    let item = p.player().inventory.get_selected();
    let sneaking = e.is_sneaking();
    set_flags(r, item.is_some(), sneaking);
    let mut yp = y - e.base().height_offset as f64;
    if sneaking && !c.camera.is_local_player(e) {
        yp -= 0.125;
    }
    let _ = rot;
    r.render_mob(c, e, x, yp, z, a);
    set_flags(r, false, false);
}

/// `prepareArmor`: the armour worn in the slot for this layer (head, chest, legs, feet), its material's texture, on the
/// armour model of its layer with only that layer's parts shown.
pub(crate) fn prepare_armor(r: &mut MobRenderer, c: &mut EntityContext<'_>, e: &dyn Entity, layer: i32) -> bool {
    let Some(p) = e.as_player() else { return false };
    let Some(stack) = p.player().inventory.get_armor((3 - layer) as usize) else { return false };
    let Some(armor_item) = stack.get_item().and_then(|i| i.downcast_ref::<ArmorItem>()) else { return false };
    let name =
        format!("/armor/{}_{}.png", MATERIAL_NAMES[armor_item.render_index as usize], if layer == 2 { 2 } else { 1 });
    c.bind_texture(&name);
    let index = if layer == 2 { ARMOR_PARTS_2 } else { ARMOR_PARTS_1 };
    let armor = humanoid(r.armors[index].as_mut());
    armor.head.visible = layer == 0;
    armor.hair.visible = layer == 0;
    armor.body.visible = layer == 1 || layer == 2;
    armor.arm0.visible = layer == 1;
    armor.arm1.visible = layer == 1;
    armor.leg0.visible = layer == 2 || layer == 3;
    armor.leg1.visible = layer == 2 || layer == 3;
    r.set_armor(index);
    true
}

/// `renderName`: another player's name over them (lower while they sleep), with the interface shown; a sneaking
/// player's name is fainter, nearer, and hidden behind walls.
pub(crate) fn render_name(c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64) {
    if !c.camera.options.gui_visible || c.camera.is_local_player(e) {
        return;
    }
    let Some(p) = e.as_player() else { return };
    let size = 1.6f32;
    let s = 0.016666668f32 * size;
    let dist = c.camera.distance_to_player(e.base());
    let sneaking = e.is_sneaking();
    let max_dist = if sneaking { 32.0 } else { 64.0 };
    if dist >= max_dist {
        return;
    }
    let name = p.player().name.clone();
    if !sneaking {
        if p.player().is_sleeping() {
            render_name_tag(c, e, &name, x, y - 1.5, z, 64);
        } else {
            render_name_tag(c, e, &name, x, y, z, 64);
        }
        return;
    }
    c.rs.push_matrix();
    c.rs.translate(x as f32 + 0.0, y as f32 + 2.3, z as f32);
    c.rs.normal(0.0, 1.0, 0.0);
    c.rs.rotate(-c.camera.player_rot_y, 0.0, 1.0, 0.0);
    c.rs.rotate(c.camera.player_rot_x, 1.0, 0.0, 0.0);
    c.rs.scale(-s, -s, s);
    c.rs.disable_lighting();
    c.rs.translate(0.0, 0.25 / s, 0.0);
    c.rs.depth_mask(false);
    c.rs.enable_blend();
    c.rs.blend_func_gl(770, 771);
    draw_name_backing(c, &name, 0);
    c.rs.depth_mask(true);
    let font = c.font;
    font.draw(c.rs, c.textures, c.t, &name, -font.width(&name) / 2, 0, 553648127);
    c.rs.enable_lighting();
    c.rs.disable_blend();
    c.rs.color(1.0, 1.0, 1.0, 1.0);
    c.rs.pop_matrix();
}

/// `additionalRendering`: a block worn on the head, then what the player holds (a stick while fishing: the rod's line
/// is the hook's to draw). The ears and the cloak came over HTTP and are left out.
pub(crate) fn additional_rendering(r: &mut MobRenderer, c: &mut EntityContext<'_>, e: &dyn Entity, a: f32) {
    let _ = a;
    let Some(p) = e.as_player() else { return };
    let pb = p.player();
    if let Some(head_gear) = pb.inventory.get_armor(3) {
        if head_gear.get_item().is_some_and(|i| i.id() < 256) {
            c.rs.push_matrix();
            humanoid(r.model.as_mut()).head.translate_to(0.0625, &mut c.rs.model_view);
            if blocks()
                .get(head_gear.id)
                .is_some_and(|t| crate::terrain::block_renderer::BlockRenderer::can_render(t.get_render_shape()))
            {
                let s = 0.625f32;
                c.rs.translate(0.0, -0.25, 0.0);
                c.rs.rotate(180.0, 0.0, 1.0, 0.0);
                c.rs.scale(s, -s, s);
            }
            item_in_hand_renderer::render_item(c, e, head_gear);
            c.rs.pop_matrix();
        }
    }

    if let Some(selected) = pb.inventory.get_selected() {
        c.rs.push_matrix();
        humanoid(r.model.as_mut()).arm0.translate_to(0.0625, &mut c.rs.model_view);
        c.rs.translate(-0.0625, 0.4375, 0.0625);
        let stick;
        let item = if pb.fishing.is_some() {
            stick = ItemStack::new(pc_world::ids::item::STICK, 1, 0);
            &stick
        } else {
            selected
        };
        humanoid_mob::hold(c, item, true);
        item_in_hand_renderer::render_item(c, e, item);
        c.rs.pop_matrix();
    }
}

/// `scale`: a player is a little smaller than its model.
pub(crate) fn scale(c: &mut EntityContext<'_>) {
    let s = 0.9375f32;
    c.rs.scale(s, s, s);
}

/// `setupPosition`: a sleeping player lies in its bed.
pub(crate) fn setup_position(c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64) {
    if let Some(p) = e.as_player().filter(|p| e.is_alive() && p.player().is_sleeping()) {
        let pb = p.player();
        mob::setup_position(c, x + pb.bed_offset_x as f64, y + pb.bed_offset_y as f64, z + pb.bed_offset_z as f64);
    } else {
        mob::setup_position(c, x, y, z);
    }
}

/// `setupRotations`: a sleeping player lies along its bed.
pub(crate) fn setup_rotations(c: &mut EntityContext<'_>, e: &dyn Entity, body_rot: f32, a: f32, flip_degrees: f32) {
    if let Some(p) = e.as_player().filter(|p| e.is_alive() && p.player().is_sleeping()) {
        c.rs.rotate(p.player().get_sleep_rotation(c.level), 0.0, 1.0, 0.0);
        c.rs.rotate(flip_degrees, 0.0, 0.0, 1.0);
        c.rs.rotate(270.0, 0.0, 1.0, 0.0);
    } else {
        mob::setup_rotations(c, e, body_rot, a, flip_degrees);
    }
}

/// `renderHand`: the player's right arm alone, at rest, for the first-person view.
pub fn render_hand(r: &mut MobRenderer, c: &mut EntityContext<'_>) {
    let h = humanoid(r.model.as_mut());
    h.base.attack_time = 0.0;
    let pose = crate::model::Pose { time: 0.0, r: 0.0, bob: 0.0, y_rot: 0.0, x_rot: 0.0, scale: 0.0625 };
    h.setup_anim(&pose);
    h.arm0.render(0.0625, &mut r.out);
    r.out.draw(c.rs);
}
