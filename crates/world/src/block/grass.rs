//! `world.level.tile.GrassTile`: grass, with its snowy sides and its biome colour. It dies in the dark and spreads to
//! lit dirt.

use super::{Block, BlockProps, Icon, blocks};
use crate::level::LevelSource;
use crate::material;
use crate::ids::block as tile;
use crate::level::Level;
use pc_core::JavaRandom;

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

    /// Under a block that stops light and in light under 4 it turns to dirt (one time in four); in light of 9 it
    /// spreads to a random dirt block near it, if that one has light of 4 and nothing dark on top.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.is_online {
            return;
        }
        let light_block = &blocks().light_block;
        if level.get_raw_brightness(x, y + 1, z) < 4 && light_block[level.get_tile(x, y + 1, z) as usize] > 2 {
            if level.random.next_int_bounded(4) != 0 {
                return;
            }
            level.set_tile(x, y, z, tile::DIRT);
        } else if level.get_raw_brightness(x, y + 1, z) >= 9 {
            let xt = x + level.random.next_int_bounded(3) - 1;
            let yt = y + level.random.next_int_bounded(5) - 3;
            let zt = z + level.random.next_int_bounded(3) - 1;
            let above = level.get_tile(xt, yt + 1, zt);
            if level.get_tile(xt, yt, zt) == tile::DIRT
                && level.get_raw_brightness(xt, yt + 1, zt) >= 4
                && light_block[above as usize] <= 2
            {
                level.set_tile(xt, yt, zt, tile::GRASS);
            }
        }
    }

    /// Dirt's drop.
    fn get_resource(&self, _data: i32, random: &mut JavaRandom) -> i32 {
        blocks().block(tile::DIRT).get_resource(0, random)
    }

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
