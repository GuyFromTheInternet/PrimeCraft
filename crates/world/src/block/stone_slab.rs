//! `world.level.tile.StoneSlabTile`: the double slab (43) and the half slab (44), in stone, sandstone, wood and
//! cobblestone (data 0-3).

use super::{Block, BlockProps, Icon, blocks, tile_should_render_face};
use crate::ids::block as ids;
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use crate::level::Level;
use pc_core::JavaRandom;

/// `StoneSlabTile.SLAB_NAMES`.
pub const SLAB_NAMES: [&str; 4] = ["stone", "sand", "wood", "cobble"];

pub struct StoneSlabBlock {
    props: BlockProps,
    full_size: bool,
}

impl StoneSlabBlock {
    /// `fullSize` is still `false` while the `Tile` constructor asks `isSolidRender()`, so `Tile.solid` is `false`
    /// for both slabs, and both block all light because of `setLightBlock(255)`.
    pub fn new(id: i32, full_size: bool) -> Self {
        let mut props = BlockProps::new(id, &material::STONE, false);
        if !full_size {
            props = props.set_shape(0.0, 0.0, 0.0, 1.0, 0.5, 1.0);
        }
        StoneSlabBlock { props: props.set_light_block(255), full_size }
    }
}

impl Block for StoneSlabBlock {
    block_props!();

    /// A slab placed on a half slab of the same kind makes a double slab of the two. b1.7.3 checks this for the
    /// double slab too: one placed on a matching half slab goes, and the half slab below becomes double.
    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let tile = level.get_tile(x, y - 1, z);
        let data = level.get_data(x, y, z);
        let below_data = level.get_data(x, y - 1, z);
        if data == below_data && tile == ids::STONE_SLAB_HALF {
            level.set_tile(x, y, z, 0);
            level.set_tile_and_data(x, y - 1, z, ids::STONE_SLAB, data);
        }
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        ids::STONE_SLAB_HALF
    }

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        if self.full_size { 2 } else { 1 }
    }

    /// The slab's kind: its data.
    fn get_spawn_resources_aux_value(&self, data: i32) -> i32 {
        data
    }

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        if data == 0 {
            return if face <= 1 { Icon::new("stone_slab_top") } else { Icon::new("stone_slab_side") };
        }
        if data == 1 {
            blocks().block(ids::SAND_STONE).get_texture(face)
        } else if data == 2 {
            blocks().block(ids::WOOD).get_texture(face)
        } else if data == 3 {
            blocks().block(ids::STONE_BRICK).get_texture(face)
        } else {
            Icon::new("stone_slab_top")
        }
    }

    fn get_texture(&self, face: i32) -> Icon {
        self.get_texture_data(face, 0)
    }

    fn is_solid_render(&self) -> bool {
        self.full_size
    }

    fn is_cube_shaped(&self) -> bool {
        self.full_size
    }

    /// Java also called the parent's test once for the double slab and threw the answer away; it has no effect.
    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        if face == 1 {
            true
        } else if !tile_should_render_face(self, level, x, y, z, face, shape) {
            false
        } else {
            face == 0 || level.get_tile(x, y, z) != self.props.id
        }
    }
}
