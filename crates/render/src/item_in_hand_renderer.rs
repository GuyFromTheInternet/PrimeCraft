//! `client.renderer.ItemInHandRenderer`: what the player holds, seen in first person (an item with depth, a block, a
//! map held in both hands, or the bare arm), swinging and lowered as the held item changes; what covers the view when
//! the player burns, is stuck in a block or is under water; and items held by mobs ([`render_item`]).
//!
//! Java read the player, the level and the textures from `Minecraft`; here the caller passes them, and the held map's
//! picture as a [`MapView`] of WP06's `MapSavedData` (the client reads it with
//! [`crate::map_drawer::MapPicture::of_held`]).

use crate::entity::humanoid_mob::is_drawn_as_block;
use crate::entity::{EntityContext, EntityRenderDispatcher, Frame, icon_rect, item_icon_rect, world_light};
use crate::light::item_lighting;
use crate::map_drawer::{MapDrawer, MapView};
use crate::textures::{AtlasKind, Textures};
use pc_core::mth;
use pc_world::block::fire::FireBlock;
use pc_world::block::{Icon, blocks};
use pc_world::entity::Entity;
use pc_world::entity::entity::{entity_get_light_color, entity_is_under_liquid};
use pc_world::ids::item as item_ids;
use pc_world::item::ItemStack;
use pc_world::item::fishing_rod::FishingRodItem;
use pc_world::level::LevelSource;
use pc_world::material;

/// `Mob.getItemInHandIcon`: the item's icon; a player's rod without its line while the hook is out.
pub fn item_in_hand_icon(mob: &dyn Entity, item: &ItemStack) -> Icon {
    if item.id == item_ids::FISHING_ROD {
        if let Some(p) = mob.as_player() {
            if p.player().fishing.is_some() {
                if let Some(rod) = item.get_item().and_then(|i| i.downcast_ref::<FishingRodItem>()) {
                    return rod.get_cast_icon();
                }
            }
        }
    }
    item.get_icon()
}

/// `renderItem(mob, item)`: an item as a mob holds it: a block as a small block, anything else as its icon given depth,
/// one thin quad per column and per row of its pixels.
pub fn render_item(c: &mut EntityContext<'_>, mob: &dyn Entity, item: &ItemStack) {
    c.rs.push_matrix();
    if is_drawn_as_block(item) {
        c.bind_block_atlas();
        world_light::for_entity(c.rs, mob, c.level);
        c.render_tile(blocks().block(item.id), item.get_aux_value());
    } else if let Some(it) = item.get_item() {
        let icon = item_in_hand_icon(mob, item);
        c.bind_icon_atlas(it.has_block_icon());
        let light = c.rs.get_light();
        if c.rs.is_world_lighting() {
            c.rs.set_light(world_light::for_item(light, Some(item)));
        }
        let rect = item_icon_rect(c.textures, icon, it.has_block_icon());
        let f15_99 = 15.99f32 as f64;
        let u1 = rect.get_u(0.0);
        let u0 = rect.get_u(f15_99);
        let v0 = rect.get_v(0.0);
        let v1 = rect.get_v(f15_99);
        let slices_x = rect.width;
        let slices_y = rect.height;
        // The sprite is given depth by one thin quad per column and per row of its pixels, each textured with the
        // middle of its column or row.
        let half_texel_u = (u0 - u1) / (slices_x * 2) as f32;
        let half_texel_v = (v1 - v0) / (slices_y * 2) as f32;
        let r = 1.0f32;
        let xo = 0.0f32;
        let yo = 0.3f32;
        c.rs.translate(-xo, -yo, 0.0);
        let s = 1.5f32;
        c.rs.scale(s, s, s);
        c.rs.rotate(50.0, 0.0, 1.0, 0.0);
        c.rs.rotate(335.0, 0.0, 0.0, 1.0);
        c.rs.translate(-0.9375, -0.0625, 0.0);
        let dd = 0.0625f32;
        let back = (0.0 - dd) as f64;
        let (fu0, fu1, fv0, fv1, fr) = (u0 as f64, u1 as f64, v0 as f64, v1 as f64, r as f64);
        let t = &mut *c.t;
        t.begin();
        t.normal(0.0, 0.0, 1.0);
        t.vertex_uv(0.0, 0.0, 0.0, fu0, fv1);
        t.vertex_uv(fr, 0.0, 0.0, fu1, fv1);
        t.vertex_uv(fr, 1.0, 0.0, fu1, fv0);
        t.vertex_uv(0.0, 1.0, 0.0, fu0, fv0);
        t.end(c.rs);
        t.begin();
        t.normal(0.0, 0.0, -1.0);
        t.vertex_uv(0.0, 1.0, back, fu0, fv0);
        t.vertex_uv(fr, 1.0, back, fu1, fv0);
        t.vertex_uv(fr, 0.0, back, fu1, fv1);
        t.vertex_uv(0.0, 0.0, back, fu0, fv1);
        t.end(c.rs);
        t.begin();
        t.normal(-1.0, 0.0, 0.0);
        for i in 0..slices_x {
            let p = i as f32 / slices_x as f32;
            let uu = (u0 + (u1 - u0) * p - half_texel_u) as f64;
            let xx = (r * p) as f64;
            t.vertex_uv(xx, 0.0, back, uu, fv1);
            t.vertex_uv(xx, 0.0, 0.0, uu, fv1);
            t.vertex_uv(xx, 1.0, 0.0, uu, fv0);
            t.vertex_uv(xx, 1.0, back, uu, fv0);
        }
        t.end(c.rs);
        t.begin();
        t.normal(1.0, 0.0, 0.0);
        for i in 0..slices_x {
            let p = i as f32 / slices_x as f32;
            let uu = (u0 + (u1 - u0) * p - half_texel_u) as f64;
            let xx = (r * p + 1.0 / slices_x as f32) as f64;
            t.vertex_uv(xx, 1.0, back, uu, fv0);
            t.vertex_uv(xx, 1.0, 0.0, uu, fv0);
            t.vertex_uv(xx, 0.0, 0.0, uu, fv1);
            t.vertex_uv(xx, 0.0, back, uu, fv1);
        }
        t.end(c.rs);
        t.begin();
        t.normal(0.0, 1.0, 0.0);
        for i in 0..slices_y {
            let p = i as f32 / slices_y as f32;
            let vv = (v1 + (v0 - v1) * p - half_texel_v) as f64;
            let yy = (r * p + 1.0 / slices_y as f32) as f64;
            t.vertex_uv(0.0, yy, 0.0, fu0, vv);
            t.vertex_uv(fr, yy, 0.0, fu1, vv);
            t.vertex_uv(fr, yy, back, fu1, vv);
            t.vertex_uv(0.0, yy, back, fu0, vv);
        }
        t.end(c.rs);
        t.begin();
        t.normal(0.0, -1.0, 0.0);
        for i in 0..slices_y {
            let p = i as f32 / slices_y as f32;
            let vv = (v1 + (v0 - v1) * p - half_texel_v) as f64;
            let yy = (r * p) as f64;
            t.vertex_uv(fr, yy, 0.0, fu1, vv);
            t.vertex_uv(0.0, yy, 0.0, fu0, vv);
            t.vertex_uv(0.0, yy, back, fu0, vv);
            t.vertex_uv(fr, yy, back, fu1, vv);
        }
        t.end(c.rs);
        c.rs.set_light(light);
    }
    c.rs.pop_matrix();
}

/// See the module docs.
pub struct ItemInHandRenderer {
    selected_item: Option<ItemStack>,
    height: f32,
    o_height: f32,
    last_slot: i32,
    map_drawer: MapDrawer,
}

impl ItemInHandRenderer {
    pub fn new(textures: &mut Textures) -> Self {
        Self { selected_item: None, height: 0.0, o_height: 0.0, last_slot: -1, map_drawer: MapDrawer::new(textures) }
    }

    /// The item shown in the hand, which follows the selected one as the hand comes back up.
    pub fn selected_item(&self) -> Option<&ItemStack> {
        self.selected_item.as_ref()
    }

    /// `render(a)`: the held item, the held map or the bare arm, for `player` (the local player) at partial tick `a`,
    /// with the camera's matrices current. `map` is what the held map shows, if one is held.
    pub fn render(
        &mut self,
        frame: &mut Frame<'_>,
        dispatcher: &mut EntityRenderDispatcher,
        player: &dyn Entity,
        map: Option<&MapView<'_>>,
        a: f32,
    ) {
        let h = self.o_height + (self.height - self.o_height) * a;
        let b = player.base();
        let xr = b.x_rot_o + (b.x_rot - b.x_rot_o) * a;
        let rs = &mut *frame.rs;
        rs.push_matrix();
        rs.rotate(xr, 1.0, 0.0, 0.0);
        rs.rotate(b.y_rot_o + (b.y_rot - b.y_rot_o) * a, 0.0, 1.0, 0.0);
        item_lighting::turn_on(rs);
        rs.pop_matrix();
        let item = self.selected_item.clone();
        let light = frame.level.get_light_color(mth::floor_f64(b.x), mth::floor_f64(b.y), mth::floor_f64(b.z), 0);
        frame.rs.set_light(light);
        match item.as_ref().and_then(|i| i.get_item().map(|it| (i, it))) {
            Some((i, it)) => {
                let col = it.get_color(i.get_aux_value());
                let r = (col >> 16 & 0xFF) as f32 / 255.0;
                let g = (col >> 8 & 0xFF) as f32 / 255.0;
                let b = (col & 0xFF) as f32 / 255.0;
                frame.rs.color(r, g, b, 1.0);
            }
            None => frame.rs.color(1.0, 1.0, 1.0, 1.0),
        }
        let attack = player.as_mob().map_or(0.0, |m| m.mob().get_attack_anim(a));
        let pi = std::f32::consts::PI;
        let skin = player.get_texture().unwrap_or("/mob/char.png");

        if let Some(item) = item.as_ref().filter(|i| i.id == item_ids::MAP) {
            let _ = item;
            let rs = &mut *frame.rs;
            rs.push_matrix();
            let d = 0.8f32;
            let mut swing = attack;
            let mut swing1 = mth::sin(swing * pi);
            let mut swing2 = mth::sin(mth::sqrt(swing) * pi);
            rs.translate(-swing2 * 0.4, mth::sin(mth::sqrt(swing) * pi * 2.0) * 0.2, -swing1 * 0.2);
            swing = 1.0 - xr / 45.0 + 0.1;
            swing = swing.clamp(0.0, 1.0);
            swing = -mth::cos(swing * pi) * 0.5 + 0.5;
            rs.translate(0.0, 0.0 * d - (1.0 - h) * 1.2 - swing * 0.5 + 0.04, -0.9 * d);
            rs.rotate(90.0, 0.0, 1.0, 0.0);
            rs.rotate(swing * -85.0, 0.0, 0.0, 1.0);
            let id = frame.textures.load_texture(skin);
            frame.textures.bind(frame.rs, id);
            for i in 0..2 {
                let dir = i * 2 - 1;
                let rs = &mut *frame.rs;
                rs.push_matrix();
                rs.translate(-0.0, -0.6, 1.1 * dir as f32);
                rs.rotate((-45 * dir) as f32, 1.0, 0.0, 0.0);
                rs.rotate(-90.0, 0.0, 0.0, 1.0);
                rs.rotate(59.0, 0.0, 0.0, 1.0);
                rs.rotate((-65 * dir) as f32, 0.0, 1.0, 0.0);
                let s = 1.0f32;
                rs.scale(s, s, s);
                dispatcher.render_hand(frame);
                frame.rs.pop_matrix();
            }
            let rs = &mut *frame.rs;
            swing1 = attack;
            swing2 = mth::sin(swing1 * swing1 * pi);
            let swing3 = mth::sin(mth::sqrt(swing1) * pi);
            rs.rotate(-swing2 * 20.0, 0.0, 1.0, 0.0);
            rs.rotate(-swing3 * 20.0, 0.0, 0.0, 1.0);
            rs.rotate(-swing3 * 80.0, 1.0, 0.0, 0.0);
            swing1 = 0.38;
            rs.scale(swing1, swing1, swing1);
            rs.rotate(90.0, 0.0, 1.0, 0.0);
            rs.rotate(180.0, 0.0, 0.0, 1.0);
            rs.translate(-1.0, -1.0, 0.0);
            swing2 = 0.015625;
            rs.scale(swing2, swing2, swing2);
            let bg = frame.textures.load_texture("/misc/mapbg.png");
            frame.textures.bind(frame.rs, bg);
            frame.rs.normal(0.0, 0.0, -1.0);
            let t = &mut *frame.t;
            t.begin();
            let vo = 7.0f64;
            t.vertex_uv(0.0 - vo, 128.0 + vo, 0.0, 0.0, 1.0);
            t.vertex_uv(128.0 + vo, 128.0 + vo, 0.0, 1.0, 1.0);
            t.vertex_uv(128.0 + vo, 0.0 - vo, 0.0, 1.0, 0.0);
            t.vertex_uv(0.0 - vo, 0.0 - vo, 0.0, 0.0, 0.0);
            t.end(frame.rs);
            if let Some(map) = map {
                let anaglyph = dispatcher.camera.options.mesh.anaglyph;
                self.map_drawer.render(frame.rs, frame.textures, frame.t, frame.font, map, anaglyph);
            }
            frame.rs.pop_matrix();
        } else if let Some(item) = item.as_ref() {
            let rs = &mut *frame.rs;
            rs.push_matrix();
            let d = 0.8f32;
            let mut swing = attack;
            let mut swing1 = mth::sin(swing * pi);
            let mut swing2 = mth::sin(mth::sqrt(swing) * pi);
            rs.translate(-swing2 * 0.4, mth::sin(mth::sqrt(swing) * pi * 2.0) * 0.2, -swing1 * 0.2);
            rs.translate(0.7 * d, -0.65 * d - (1.0 - h) * 0.6, -0.9 * d);
            rs.rotate(45.0, 0.0, 1.0, 0.0);
            swing = attack;
            swing1 = mth::sin(swing * swing * pi);
            swing2 = mth::sin(mth::sqrt(swing) * pi);
            rs.rotate(-swing1 * 20.0, 0.0, 1.0, 0.0);
            rs.rotate(-swing2 * 20.0, 0.0, 0.0, 1.0);
            rs.rotate(-swing2 * 80.0, 1.0, 0.0, 0.0);
            swing = 0.4;
            rs.scale(swing, swing, swing);
            if item.get_item().is_some_and(|i| i.is_mirrored_art()) {
                rs.rotate(180.0, 0.0, 1.0, 0.0);
            }
            {
                let mut c = dispatcher.context(frame);
                render_item(&mut c, player, item);
            }
            frame.rs.pop_matrix();
        } else {
            let rs = &mut *frame.rs;
            rs.push_matrix();
            let d = 0.8f32;
            let mut swing = attack;
            let mut swing1 = mth::sin(swing * pi);
            let mut swing2 = mth::sin(mth::sqrt(swing) * pi);
            rs.translate(-swing2 * 0.3, mth::sin(mth::sqrt(swing) * pi * 2.0) * 0.4, -swing1 * 0.4);
            rs.translate(0.8 * d, -0.75 * d - (1.0 - h) * 0.6, -0.9 * d);
            rs.rotate(45.0, 0.0, 1.0, 0.0);
            swing = attack;
            swing1 = mth::sin(swing * swing * pi);
            swing2 = mth::sin(mth::sqrt(swing) * pi);
            rs.rotate(swing2 * 70.0, 0.0, 1.0, 0.0);
            rs.rotate(-swing1 * 20.0, 0.0, 0.0, 1.0);
            let id = frame.textures.load_texture(skin);
            frame.textures.bind(frame.rs, id);
            let rs = &mut *frame.rs;
            rs.translate(-1.0, 3.6, 3.5);
            rs.rotate(120.0, 0.0, 0.0, 1.0);
            rs.rotate(200.0, 1.0, 0.0, 0.0);
            rs.rotate(-135.0, 0.0, 1.0, 0.0);
            rs.scale(1.0, 1.0, 1.0);
            rs.translate(5.6, 0.0, 0.0);
            swing2 = 1.0;
            rs.scale(swing2, swing2, swing2);
            dispatcher.render_hand(frame);
            frame.rs.pop_matrix();
        }
        item_lighting::turn_off(frame.rs);
    }

    /// `renderScreenEffect(a)`: what covers the view: flames while burning, the inside of the block the head is in,
    /// and the water's murk under water. Drawn with the screen's own matrices current.
    pub fn render_screen_effect(&mut self, frame: &mut Frame<'_>, player: &dyn Entity, a: f32) {
        frame.rs.disable_alpha_test();
        if player.base().is_on_fire() {
            bind_blocks(frame);
            render_fire(frame);
        }
        if player.is_in_wall(frame.level) {
            let b = player.base();
            let x = mth::floor_f64(b.x);
            let y = mth::floor_f64(b.y);
            let z = mth::floor_f64(b.z);
            bind_blocks(frame);
            let mut tile = frame.level.get_tile(x, y, z);
            if frame.level.is_solid_tile(x, y, z) {
                if let Some(block) = blocks().get(tile) {
                    let tex = icon_rect(frame.textures, AtlasKind::Blocks, block.get_texture(2));
                    render_tex(frame, tex);
                }
            } else {
                for i in 0..8 {
                    let xo = ((i % 2) as f32 - 0.5) * b.bb_width * 0.9;
                    let yo = (((i >> 1) % 2) as f32 - 0.5) * b.bb_height * 0.2;
                    let zo = (((i >> 2) % 2) as f32 - 0.5) * b.bb_width * 0.9;
                    let xt = mth::floor(x as f32 + xo);
                    let yt = mth::floor(y as f32 + yo);
                    let zt = mth::floor(z as f32 + zo);
                    if frame.level.is_solid_tile(xt, yt, zt) {
                        tile = frame.level.get_tile(xt, yt, zt);
                    }
                }
            }
            if let Some(block) = blocks().get(tile) {
                let tex = icon_rect(frame.textures, AtlasKind::Blocks, block.get_texture(2));
                render_tex(frame, tex);
            }
        }
        if entity_is_under_liquid(player, frame.level, &material::WATER) {
            let id = frame.textures.load_texture("/misc/water.png");
            frame.textures.bind(frame.rs, id);
            render_water(frame, player);
        }
        frame.rs.enable_alpha_test();
        let _ = a;
    }

    /// `tick()`: the hand lowers when the selected item changes, and comes back up with the new one.
    ///
    /// Java compared the stacks as objects; here a stack is the same one when it is equal and in the same slot, which
    /// differs only for a stack moved to another slot while held.
    pub fn tick(&mut self, player: &dyn Entity) {
        self.o_height = self.height;
        let Some(p) = player.as_player() else { return };
        let inventory = &p.player().inventory;
        let selected = inventory.get_selected().cloned();
        let same = same_stack(selected.as_ref(), self.selected_item.as_ref());
        let mut matches = self.last_slot == inventory.selected && same;
        if self.selected_item.is_none() && selected.is_none() {
            matches = true;
        }
        if let (Some(next), Some(current)) = (&selected, &self.selected_item) {
            if !same && next.id == current.id && next.get_aux_value() == current.get_aux_value() {
                self.selected_item = selected.clone();
                matches = true;
            }
        }
        let max = 0.4f32;
        let t_height = if matches { 1.0 } else { 0.0 };
        let dd = (t_height - self.height).clamp(-max, max);
        self.height += dd;
        if self.height < 0.1 {
            self.selected_item = selected;
            self.last_slot = inventory.selected;
        }
    }

    /// `itemPlaced()`: the hand drops, as after placing a block.
    pub fn item_placed(&mut self) {
        self.height = 0.0;
    }

    /// `settle()`: the selected item fully raised at once, skipping the swap.
    pub fn settle(&mut self, player: &dyn Entity) {
        if let Some(p) = player.as_player() {
            self.selected_item = p.player().inventory.get_selected().cloned();
            self.last_slot = p.player().inventory.selected;
        }
        self.height = 1.0;
        self.o_height = 1.0;
    }

    /// `itemUsed()`.
    pub fn item_used(&mut self) {
        self.height = 0.0;
    }
}

/// Java's `==` on two stacks: here the same item, count and aux value, the stand-in for one object.
fn same_stack(a: Option<&ItemStack>, b: Option<&ItemStack>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.id == b.id && a.count == b.count && a.get_aux_value() == b.get_aux_value(),
        _ => false,
    }
}

fn bind_blocks(frame: &mut Frame<'_>) {
    if let Err(e) = frame.textures.bind_block_atlas(frame.rs) {
        tracing::warn!("cannot bind the block atlas: {e}");
    }
}

/// `renderTex`: the block the head is stuck in, seen from inside: dark whatever the light.
fn render_tex(frame: &mut Frame<'_>, tex: crate::entity::IconRect) {
    let br = 0.1f32;
    frame.rs.color(br, br, br, 0.5);
    frame.rs.push_matrix();
    let (x0, x1, y0, y1, z0) = (-1.0f64, 1.0f64, -1.0f64, 1.0f64, -0.5f64);
    let f15_99 = 15.99f32 as f64;
    let u0 = tex.get_u(0.0) as f64;
    let u1 = tex.get_u(f15_99) as f64;
    let v0 = tex.get_v(0.0) as f64;
    let v1 = tex.get_v(f15_99) as f64;
    let t = &mut *frame.t;
    t.begin();
    t.vertex_uv(x0, y0, z0, u1, v1);
    t.vertex_uv(x1, y0, z0, u0, v1);
    t.vertex_uv(x1, y1, z0, u0, v0);
    t.vertex_uv(x0, y1, z0, u1, v0);
    t.end(frame.rs);
    frame.rs.pop_matrix();
    frame.rs.color(1.0, 1.0, 1.0, 1.0);
}

/// `renderWater`: the water's murk, tinted by the colour of the light the player is in, sliding as the view turns.
fn render_water(frame: &mut Frame<'_>, player: &dyn Entity) {
    let c = world_light::color_of(entity_get_light_color(player.base(), frame.level), frame.light);
    frame.rs.color(c[0], c[1], c[2], 0.5);
    frame.rs.enable_blend();
    frame.rs.blend_func_gl(770, 771);
    frame.rs.push_matrix();
    let size = 4.0f32;
    let (x0, x1, y0, y1, z0) = (-1.0f64, 1.0f64, -1.0f64, 1.0f64, -0.5f64);
    let uo = -player.base().y_rot / 64.0;
    let vo = player.base().x_rot / 64.0;
    let t = &mut *frame.t;
    t.begin();
    t.vertex_uv(x0, y0, z0, (size + uo) as f64, (size + vo) as f64);
    t.vertex_uv(x1, y0, z0, (0.0 + uo) as f64, (size + vo) as f64);
    t.vertex_uv(x1, y1, z0, (0.0 + uo) as f64, (0.0 + vo) as f64);
    t.vertex_uv(x0, y1, z0, (size + uo) as f64, (0.0 + vo) as f64);
    t.end(frame.rs);
    frame.rs.pop_matrix();
    frame.rs.color(1.0, 1.0, 1.0, 1.0);
    frame.rs.disable_blend();
}

/// `renderFire`: the two layers of flame at the bottom corners of the view.
fn render_fire(frame: &mut Frame<'_>) {
    frame.rs.color(1.0, 1.0, 1.0, 0.9);
    frame.rs.enable_blend();
    frame.rs.blend_func_gl(770, 771);
    let size = 1.0f32;
    let f15_99 = 15.99f32 as f64;
    for i in 0..2 {
        frame.rs.push_matrix();
        let tex = icon_rect(frame.textures, AtlasKind::Blocks, Icon::new(FireBlock::LAYERS[i as usize]));
        let u0 = tex.get_u(0.0) as f64;
        let u1 = tex.get_u(f15_99) as f64;
        let v0 = tex.get_v(0.0) as f64;
        let v1 = tex.get_v(f15_99) as f64;
        let x0 = (0.0 - size) / 2.0;
        let x1 = x0 + size;
        let y0 = 0.0 - size / 2.0;
        let y1 = y0 + size;
        let z0 = -0.5f32;
        frame.rs.translate(-(i * 2 - 1) as f32 * 0.24, -0.3, 0.0);
        frame.rs.rotate((i * 2 - 1) as f32 * 10.0, 0.0, 1.0, 0.0);
        let (x0, x1, y0, y1, z0) = (x0 as f64, x1 as f64, y0 as f64, y1 as f64, z0 as f64);
        let t = &mut *frame.t;
        t.begin();
        t.vertex_uv(x0, y0, z0, u1, v1);
        t.vertex_uv(x1, y0, z0, u0, v1);
        t.vertex_uv(x1, y1, z0, u0, v0);
        t.vertex_uv(x0, y1, z0, u1, v0);
        t.end(frame.rs);
        frame.rs.pop_matrix();
    }
    frame.rs.color(1.0, 1.0, 1.0, 1.0);
    frame.rs.disable_blend();
}
