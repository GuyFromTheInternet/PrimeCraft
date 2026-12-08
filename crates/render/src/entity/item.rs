//! `client.renderer.entity.ItemRenderer`: items lying on the ground, bobbing and spinning, one to four copies by how
//! many there are; and items in the interface's slots, with their counts and wear (`renderGuiItem` and
//! `renderGuiItemDecorations`, which the interface, WP19, calls). Also the item atlas's registrar
//! ([`register_item_icons`], Java's `Item.registerAllIcons`).

use super::humanoid_mob::is_drawn_as_block;
use super::{EntityContext, NoLevel, item_icon_rect, render_tile, world_light};
use crate::font::Font;
use crate::gpu::RenderSystem;
use crate::terrain::block_icons::BlockIcons;
use crate::terrain::block_renderer::MeshSettings;
use crate::tesselator::Tesselator;
use crate::texture::IconRegister;
use crate::textures::Textures;
use pc_core::{JavaRandom, mth};
use pc_world::block::{Icon, blocks};
use pc_world::entity::Entity;
use pc_world::entity::item::ItemEntity;
use pc_world::ids::block as block_ids;
use pc_world::item::dye_powder::DyePowderItem;
use pc_world::item::fishing_rod::FishingRodItem;
use pc_world::item::registry::items;
use pc_world::item::{Item, ItemStack};

/// `Item.registerAllIcons`: every item's textures on the item atlas, by item id, as each item's `registerIcons` asked.
/// Block items draw with block textures and register nothing; dyes register one texture a colour, and the fishing rod
/// its rod with and without the line.
pub fn register_item_icons(register: &mut dyn IconRegister) {
    for item in items().iter() {
        if item.has_block_icon() {
            continue;
        }
        if let Some(dye) = item.downcast_ref::<DyePowderItem>() {
            for aux in 0..16 {
                register.register_icon(dye.get_icon(aux).name);
            }
        } else if let Some(rod) = item.downcast_ref::<FishingRodItem>() {
            register.register_icon(rod.get_icon(0).name);
            register.register_icon(rod.get_cast_icon().name);
        } else if let Some(name) = item.get_texture_name() {
            register.register_icon(name);
        }
    }
}

/// `ItemRenderer`: see the module docs.
pub struct ItemRenderer {
    random: JavaRandom,
    /// `useColor`: whether items are tinted their colour (dyed wool, leaves).
    pub use_color: bool,
}

impl Default for ItemRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl ItemRenderer {
    pub fn new() -> Self {
        Self { random: JavaRandom::new(0), use_color: true }
    }

    /// `render`: an item on the ground. The copies of a stack are scattered the same way every frame (seed 187).
    pub fn render(&mut self, c: &mut EntityContext<'_>, e: &dyn Entity, x: f64, y: f64, z: f64, a: f32) {
        let Some(item_entity) = e.downcast_ref::<ItemEntity>() else { return };
        self.random.set_seed(187);
        let item = &item_entity.item;
        c.rs.push_matrix();
        let bob = mth::sin((item_entity.age as f32 + a) / 10.0 + item_entity.bob_offs) * 0.1 + 0.1;
        let spin = ((item_entity.age as f32 + a) / 20.0 + item_entity.bob_offs) * (180.0 / std::f32::consts::PI);
        let mut count = 1;
        if item.count > 1 {
            count = 2;
        }
        if item.count > 5 {
            count = 3;
        }
        if item.count > 20 {
            count = 4;
        }
        c.rs.translate(x as f32, y as f32 + bob, z as f32);
        if is_drawn_as_block(item) {
            let tile = blocks().block(item.id);
            c.rs.rotate(spin, 0.0, 1.0, 0.0);
            c.bind_block_atlas();
            let mut s = 0.25f32;
            if !tile.is_cube_shaped() && item.id != block_ids::STONE_SLAB_HALF && tile.get_render_shape() != 16 {
                s = 0.5;
            }
            c.rs.scale(s, s, s);
            for i in 0..count {
                c.rs.push_matrix();
                if i > 0 {
                    let xo = (self.random.next_float() * 2.0 - 1.0) * 0.2 / s;
                    let yo = (self.random.next_float() * 2.0 - 1.0) * 0.2 / s;
                    let zo = (self.random.next_float() * 2.0 - 1.0) * 0.2 / s;
                    c.rs.translate(xo, yo, zo);
                }
                world_light::for_entity(c.rs, e, c.level);
                c.render_tile(tile, item.get_aux_value());
                c.rs.pop_matrix();
            }
        } else {
            c.rs.scale(0.5, 0.5, 0.5);
            let Some(it) = item.get_item() else {
                c.rs.pop_matrix();
                return;
            };
            c.bind_icon_atlas(it.has_block_icon());
            let icon = item_icon_rect(c.textures, item.get_icon(), it.has_block_icon());
            let r = 1.0f32;
            let xo = 0.5f32;
            let yo = 0.25f32;
            if self.use_color {
                let col = it.get_color(item.get_aux_value());
                let r2 = (col >> 16 & 0xFF) as f32 / 255.0;
                let g = (col >> 8 & 0xFF) as f32 / 255.0;
                let b = (col & 0xFF) as f32 / 255.0;
                c.rs.color(r2, g, b, 1.0);
            }
            world_light::for_entity(c.rs, e, c.level);
            let light = world_light::for_item(c.rs.get_light(), Some(item));
            c.rs.set_light(light);
            let (u0, u1, v0, v1) = (icon.u0 as f64, icon.u1 as f64, icon.v0 as f64, icon.v1 as f64);
            for i in 0..count {
                c.rs.push_matrix();
                if i > 0 {
                    let xo2 = (self.random.next_float() * 2.0 - 1.0) * 0.3;
                    let yo2 = (self.random.next_float() * 2.0 - 1.0) * 0.3;
                    let zo2 = (self.random.next_float() * 2.0 - 1.0) * 0.3;
                    c.rs.translate(xo2, yo2, zo2);
                }
                c.rs.rotate(180.0 - c.camera.player_rot_y, 0.0, 1.0, 0.0);
                let t = &mut *c.t;
                t.begin();
                t.normal(0.0, 1.0, 0.0);
                t.vertex_uv((0.0 - xo) as f64, (0.0 - yo) as f64, 0.0, u0, v1);
                t.vertex_uv((r - xo) as f64, (0.0 - yo) as f64, 0.0, u1, v1);
                t.vertex_uv((r - xo) as f64, (1.0 - yo) as f64, 0.0, u1, v0);
                t.vertex_uv((0.0 - xo) as f64, (1.0 - yo) as f64, 0.0, u0, v0);
                t.end(c.rs);
                c.rs.pop_matrix();
            }
        }
        c.rs.pop_matrix();
    }

    /// `renderGuiItem(font, textures, id, data, icon, x, y)`: an item in a slot at (x, y), as a small block turned to
    /// show three faces if it can be drawn as one, else its flat icon. `icons` are the block atlas's coordinates and
    /// `mesh` the look blocks are drawn with.
    #[allow(clippy::too_many_arguments)]
    pub fn render_gui_item_id(
        &self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        t: &mut Tesselator,
        icons: &BlockIcons,
        mesh: MeshSettings,
        id: i32,
        data: i32,
        icon: Option<Icon>,
        x: i32,
        y: i32,
    ) {
        let Some(item) = items().get(id) else { return };
        let block = if id < 256 { blocks().get(id) } else { None };
        if let Some(tile) = block.filter(|t| super::BlockRenderer::can_render(t.get_render_shape())) {
            if let Err(e) = textures.bind_block_atlas(rs) {
                tracing::warn!("cannot bind the block atlas: {e}");
            }
            rs.push_matrix();
            rs.translate((x - 2) as f32, (y + 3) as f32, -3.0);
            rs.scale(10.0, 10.0, 10.0);
            rs.translate(1.0, 0.5, 1.0);
            rs.scale(1.0, 1.0, -1.0);
            rs.rotate(210.0, 1.0, 0.0, 0.0);
            rs.rotate(45.0, 0.0, 1.0, 0.0);
            let col = item.get_color(data);
            let r = (col >> 16 & 0xFF) as f32 / 255.0;
            let g = (col >> 8 & 0xFF) as f32 / 255.0;
            let b = (col & 0xFF) as f32 / 255.0;
            if self.use_color {
                rs.color(r, g, b, 1.0);
            }
            rs.rotate(-90.0, 0.0, 1.0, 0.0);
            render_tile(rs, t, &NoLevel, icons, mesh, tile, data, self.use_color);
            rs.pop_matrix();
        } else if let Some(icon) = icon {
            rs.disable_lighting();
            if let Err(e) = textures.bind_icon_atlas(rs, item.has_block_icon()) {
                tracing::warn!("cannot bind an icon atlas: {e}");
            }
            let col = item.get_color(data);
            let r = (col >> 16 & 0xFF) as f32 / 255.0;
            let g = (col >> 8 & 0xFF) as f32 / 255.0;
            let b = (col & 0xFF) as f32 / 255.0;
            if self.use_color {
                rs.color(r, g, b, 1.0);
            }
            let rect = item_icon_rect(textures, icon, item.has_block_icon());
            blit_icon(rs, t, x, y, rect, 16, 16);
            rs.enable_lighting();
        }
        rs.enable_cull();
    }

    /// `renderGuiItem(font, textures, item, x, y)`.
    #[allow(clippy::too_many_arguments)]
    pub fn render_gui_item(
        &self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        t: &mut Tesselator,
        icons: &BlockIcons,
        mesh: MeshSettings,
        item: Option<&ItemStack>,
        x: i32,
        y: i32,
    ) {
        if let Some(item) = item {
            let icon = item.get_item().map(|_| item.get_icon());
            self.render_gui_item_id(rs, textures, t, icons, mesh, item.id, item.get_aux_value(), icon, x, y);
        }
    }

    /// `renderGuiItemDecorations`: a slot's count, bottom right, and the bar of a worn tool.
    #[allow(clippy::too_many_arguments)]
    pub fn render_gui_item_decorations(
        &self,
        rs: &mut RenderSystem,
        textures: &Textures,
        t: &mut Tesselator,
        font: &Font,
        item: Option<&ItemStack>,
        x: i32,
        y: i32,
    ) {
        let Some(item) = item else { return };
        if item.count > 1 {
            let amount = item.count.to_string();
            rs.disable_lighting();
            rs.disable_depth_test();
            font.draw_shadow(rs, textures, t, &amount, x + 19 - 2 - font.width(&amount), y + 6 + 3, 16777215);
            rs.enable_lighting();
            rs.enable_depth_test();
        }
        if item.is_damaged() {
            let damage = item.get_damage_value() as f64;
            let max = item.get_max_damage() as f64;
            let p = java_round(13.0 - damage * 13.0 / max) as i32;
            let cc = java_round(255.0 - damage * 255.0 / max) as i32;
            rs.disable_lighting();
            rs.disable_depth_test();
            rs.disable_texture();
            let ca = (255 - cc) << 16 | cc << 8;
            let cb = ((255 - cc) / 4) << 16 | 16128;
            fill_rect(rs, t, x + 2, y + 13, 13, 2, 0);
            fill_rect(rs, t, x + 2, y + 13, 12, 1, cb);
            fill_rect(rs, t, x + 2, y + 13, p, 1, ca);
            rs.enable_texture();
            rs.enable_lighting();
            rs.enable_depth_test();
            rs.color(1.0, 1.0, 1.0, 1.0);
        }
    }
}

/// `Math.round(double)`: the nearest integer, halves rounded up.
fn java_round(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

/// `fillRect`: a rectangle of one colour.
fn fill_rect(rs: &mut RenderSystem, t: &mut Tesselator, x: i32, y: i32, w: i32, h: i32, c: i32) {
    t.begin();
    t.color_rgb(c);
    t.vertex(x as f64, y as f64, 0.0);
    t.vertex(x as f64, (y + h) as f64, 0.0);
    t.vertex((x + w) as f64, (y + h) as f64, 0.0);
    t.vertex((x + w) as f64, y as f64, 0.0);
    t.end(rs);
}

/// `blitIcon`: all of an icon in the bound texture, as a `w` by `h` rectangle at (x, y).
pub fn blit_icon(rs: &mut RenderSystem, t: &mut Tesselator, x: i32, y: i32, icon: super::IconRect, w: i32, h: i32) {
    let blit_offset = 0.0f64;
    let (u0, u1, v0, v1) = (icon.u0 as f64, icon.u1 as f64, icon.v0 as f64, icon.v1 as f64);
    t.begin();
    t.vertex_uv(x as f64, (y + h) as f64, blit_offset, u0, v1);
    t.vertex_uv((x + w) as f64, (y + h) as f64, blit_offset, u1, v1);
    t.vertex_uv((x + w) as f64, y as f64, blit_offset, u1, v0);
    t.vertex_uv(x as f64, y as f64, blit_offset, u0, v0);
    t.end(rs);
}

/// `blit`: a part of a 256 by 256 texture.
pub fn blit(rs: &mut RenderSystem, t: &mut Tesselator, x: i32, y: i32, sx: i32, sy: i32, w: i32, h: i32) {
    let blit_offset = 0.0f64;
    let us = 0.00390625f32;
    let vs = 0.00390625f32;
    let u = |v: i32| (v as f32 * us) as f64;
    let v = |v: i32| (v as f32 * vs) as f64;
    t.begin();
    t.vertex_uv(x as f64, (y + h) as f64, blit_offset, u(sx), v(sy + h));
    t.vertex_uv((x + w) as f64, (y + h) as f64, blit_offset, u(sx + w), v(sy + h));
    t.vertex_uv((x + w) as f64, y as f64, blit_offset, u(sx + w), v(sy));
    t.vertex_uv(x as f64, y as f64, blit_offset, u(sx), v(sy));
    t.end(rs);
}

/// Whether an item stands for a block the block renderer draws as a box: the same test as [`is_drawn_as_block`].
pub fn draws_as_block(item: &dyn Item) -> bool {
    let id = item.id();
    id < 256 && blocks().get(id).is_some_and(|t| super::BlockRenderer::can_render(t.get_render_shape()))
}
