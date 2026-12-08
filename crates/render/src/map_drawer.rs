//! `client.renderer.MapDrawer`: a map's picture, from its colours, with its markers and its name over it, as the map in
//! hand draws it.
//!
//! What it draws comes as a [`MapView`] of WP06's `MapSavedData`: its `id`, `colors` and `markers`. The level's map
//! data is read through `MapItem`, which needs the level mutable, so the frame takes a [`MapPicture`] of the held map
//! before it draws.

use crate::font::Font;
use crate::gpu::RenderSystem;
use crate::tesselator::Tesselator;
use crate::textures::{TextureId, Textures};
use pc_assets::RgbaImage;
use pc_world::ids::item as item_ids;
use pc_world::item::ItemStack;
use pc_world::item::map::MapItem;
use pc_world::item::map_data::MapSavedData;
use pc_world::level::Level;
use pc_world::material::material_tint::TINTS;

pub use pc_world::item::map_data::MapMarker;

/// The marker textures, `/textures/map/decorations/<name>.png`, by marker type (`MARKER_TEXTURES`). Other types are
/// not drawn.
pub const MARKER_TEXTURES: [&str; 5] = ["player", "frame", "red_marker", "blue_marker", "target_x"];

/// What a map shows: `MapSavedData`'s `id`, `colors` (128 by 128, row by row, each a material tint times four plus a
/// shade) and `markers`.
#[derive(Copy, Clone, Debug)]
pub struct MapView<'a> {
    pub id: &'a str,
    pub colors: &'a [u8],
    pub markers: &'a [MapMarker],
}

impl<'a> MapView<'a> {
    pub fn of(data: &'a MapSavedData) -> Self {
        MapView { id: &data.base.id, colors: &data.colors, markers: &data.markers }
    }
}

/// A held map's picture, taken from the level for a frame: what its [`MapView`] borrows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapPicture {
    pub id: String,
    pub colors: Vec<u8>,
    pub markers: Vec<MapMarker>,
}

impl MapPicture {
    /// The picture of the map `item` is, if it is one (its aux value is the map's number): `Item.map.getSavedData(item,
    /// level)` as `ItemInHandRenderer` read it. A level with no data for it gets blank data under the next free number,
    /// as the client's `MapItem.getSavedData(id, level)` made it.
    pub fn of_item(level: &mut Level, item: &ItemStack) -> Option<Self> {
        if item.id != item_ids::MAP {
            return None;
        }
        let id = MapItem::get_saved_data_by_id(item.get_aux_value() as i16, level);
        MapItem::with_saved_data(level, &id, |data, _| MapPicture {
            id: data.base.id.clone(),
            colors: data.colors.clone(),
            markers: data.markers.clone(),
        })
    }

    /// The picture of a held map as the client has it: the map the server sent under the stack's aux value
    /// (`map_<aux>`), or none yet. Unlike [`Self::of_item`] it files no new map for one the client has not been sent.
    pub fn of_held(level: &mut Level, item: &ItemStack) -> Option<Self> {
        if item.id != item_ids::MAP {
            return None;
        }
        let id = format!("map_{}", item.get_aux_value());
        MapItem::with_saved_data(level, &id, |data, _| MapPicture {
            id: data.base.id.clone(),
            colors: data.colors.clone(),
            markers: data.markers.clone(),
        })
    }

    pub fn view(&self) -> MapView<'_> {
        MapView { id: &self.id, colors: &self.colors, markers: &self.markers }
    }
}

/// See the module docs.
pub struct MapDrawer {
    pixels: Vec<i32>,
    texture: TextureId,
}

impl MapDrawer {
    /// A drawer with its own 128 by 128 texture, to put each map's picture in.
    pub fn new(textures: &mut Textures) -> Self {
        let texture = textures.get_texture(RgbaImage { width: 128, height: 128, pixels: vec![0; 128 * 128 * 4] });
        Self { pixels: vec![0; 16384], texture }
    }

    /// `render(player, textures, data)`: the map at (0, 0) to (128, 128), its markers and its name.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        t: &mut Tesselator,
        font: &Font,
        data: &MapView<'_>,
        anaglyph3d: bool,
    ) {
        for i in 0..16384usize {
            // Java's colours are bytes: signed.
            let col = data.colors.get(i).copied().unwrap_or(0) as i8 as i32;
            // Java indexed the tints with col / 4 and failed on a colour with no tint; such a colour is left clear
            // here, as nothing was drawn.
            let tint =
                if col / 4 == 0 { None } else { usize::try_from(col / 4).ok().and_then(|k| TINTS.get(k)?.as_ref()) };
            let Some(tint) = tint else {
                let i = i as i32;
                self.pixels[i as usize] = ((((i + i / 128) & 1) * 8) + 16) << 24;
                continue;
            };
            let rgb = tint.rgb;
            let shade = col & 3;
            let mut br = 220;
            if shade == 2 {
                br = 255;
            }
            if shade == 0 {
                br = 180;
            }
            let mut r = (rgb >> 16 & 0xFF) * br / 255;
            let mut g = (rgb >> 8 & 0xFF) * br / 255;
            let mut b = (rgb & 0xFF) * br / 255;
            if anaglyph3d {
                let rr = (r * 30 + g * 59 + b * 11) / 100;
                let gg = (r * 30 + g * 70) / 100;
                let bb = (r * 30 + b * 70) / 100;
                r = rr;
                g = gg;
                b = bb;
            }
            self.pixels[i] = 0xFF000000u32 as i32 | r << 16 | g << 8 | b;
        }

        textures.update_texture(self.texture, &self.pixels, 128, 128);
        let (x, y) = (0i32, 0i32);
        let vo = 0.0f32;
        textures.bind(rs, self.texture);
        rs.enable_blend();
        rs.disable_alpha_test();
        let z = -0.01f32 as f64;
        t.begin();
        t.vertex_uv((x as f32 + 0.0 + vo) as f64, (y as f32 + 128.0 - vo) as f64, z, 0.0, 1.0);
        t.vertex_uv((x as f32 + 128.0 - vo) as f64, (y as f32 + 128.0 - vo) as f64, z, 1.0, 1.0);
        t.vertex_uv((x as f32 + 128.0 - vo) as f64, (y as f32 + 0.0 + vo) as f64, z, 1.0, 0.0);
        t.vertex_uv((x as f32 + 0.0 + vo) as f64, (y as f32 + 0.0 + vo) as f64, z, 0.0, 0.0);
        t.end(rs);
        rs.enable_alpha_test();
        rs.disable_blend();
        for marker in data.markers {
            if marker.type_ < 0 || marker.type_ as usize >= MARKER_TEXTURES.len() {
                continue;
            }
            let id = textures
                .load_texture(&format!("/textures/map/decorations/{}.png", MARKER_TEXTURES[marker.type_ as usize]));
            textures.bind(rs, id);
            rs.push_matrix();
            rs.translate(x as f32 + marker.x as f32 / 2.0 + 64.0, y as f32 + marker.z as f32 / 2.0 + 64.0, -0.02);
            rs.rotate((marker.rotation as i32 * 360) as f32 / 16.0, 0.0, 0.0, 1.0);
            rs.scale(4.0, 4.0, 3.0);
            rs.translate(-0.125, 0.125, 0.0);
            let (u, v, u1, v1) = (0.0, 0.0, 1.0, 1.0);
            t.begin();
            t.vertex_uv(-1.0, 1.0, 0.0, u, v);
            t.vertex_uv(1.0, 1.0, 0.0, u1, v);
            t.vertex_uv(1.0, -1.0, 0.0, u1, v1);
            t.vertex_uv(-1.0, -1.0, 0.0, u, v1);
            t.end(rs);
            rs.pop_matrix();
        }
        rs.push_matrix();
        rs.translate(0.0, 0.0, -0.04);
        rs.scale(1.0, 1.0, 1.0);
        font.draw(rs, textures, t, data.id, x, y, -16777216);
        rs.pop_matrix();
    }

    /// The pixels last drawn, ARGB: for tests.
    pub fn pixels(&self) -> &[i32] {
        &self.pixels
    }
}
