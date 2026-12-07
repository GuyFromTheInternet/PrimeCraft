//! `world.level.tile.GrassTile`: grass, with its snowy sides and its biome colour.

use super::{Block, BlockProps, Icon, blocks};
use crate::level::LevelSource;
use crate::material;

pub struct GrassBlock {
    props: BlockProps,
}

impl GrassBlock {
    pub fn new(id: i32) -> Self {
        GrassBlock { props: BlockProps::new(id, &material::GRASS, true).set_ticking(true) }
    }

    /// `getSideIcon`: the plain side, which the renderer draws under the tinted overlay.
    pub fn get_side_icon(&self) -> Icon {
        Icon::new("grass_side")
    }

    /// `getSideOverlayIcon`: the tinted overlay of the sides.
    pub fn get_side_overlay_icon(&self) -> Icon {
        Icon::new("grass_side_overlay")
    }
}

impl Block for GrassBlock {
    block_props!();

    /// `registerIcons` gives `this.icon` the side texture, so the face and data forms draw the side everywhere.
    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new("grass_side")
    }

    fn get_texture_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> Icon {
        if face == 1 {
            return Icon::new("grass_top");
        }
        if face == 0 {
            return blocks().block(crate::ids::block::DIRT).get_texture(face);
        }
        let above = level.get_material(x, y + 1, z);
        if *above != material::TOP_SNOW && *above != material::SNOW {
            Icon::new("grass_side")
        } else {
            Icon::new("grass_side_snowed")
        }
    }

    fn get_color_at(&self, level: &dyn LevelSource, x: i32, _y: i32, z: i32) -> i32 {
        level.get_grass_color(x, z)
    }
}
