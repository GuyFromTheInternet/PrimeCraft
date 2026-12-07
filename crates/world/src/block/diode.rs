//! `world.level.tile.DiodeTile`: the redstone repeater, off and on. Its timing is WP05's.

use super::{Block, BlockProps, Icon, blocks};
use crate::ids::block as ids;
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

/// `DiodeTile.TORCH_OFFSETS`: where the renderer puts the moving torch for each delay.
pub const TORCH_OFFSETS: [f64; 4] = [-0.0625, 0.0625, 0.1875, 0.3125];
/// `DiodeTile.DELAY_STEPS`.
pub const DELAY_STEPS: [i32; 4] = [1, 2, 3, 4];

pub struct DiodeBlock {
    props: BlockProps,
    on: bool,
}

impl DiodeBlock {
    pub fn new(id: i32, on: bool) -> Self {
        DiodeBlock {
            props: BlockProps::new(id, &material::DECORATION, false).set_shape(0.0, 0.0, 0.0, 1.0, 0.125, 1.0),
            on,
        }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }
}

impl Block for DiodeBlock {
    block_props!();

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_texture_data(&self, face: i32, _data: i32) -> Icon {
        if face == 0 {
            let torch = if self.on { ids::NOT_GATE_ON } else { ids::NOT_GATE_OFF };
            blocks().block(torch).get_texture(0)
        } else if face == 1 {
            if self.on { Icon::new("repeater_on") } else { Icon::new("repeater_off") }
        } else {
            blocks().block(ids::STONE_SLAB).get_texture(2)
        }
    }

    fn should_render_face(
        &self,
        _level: &dyn LevelSource,
        _x: i32,
        _y: i32,
        _z: i32,
        face: i32,
        _shape: &Aabb,
    ) -> bool {
        face != 0 && face != 1
    }

    fn get_glow(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32, _face: i32) -> i32 {
        0
    }

    fn get_render_shape(&self) -> i32 {
        15
    }

    fn get_texture(&self, face: i32) -> Icon {
        self.get_texture_data(face, 0)
    }

    fn is_signal_source(&self) -> bool {
        false
    }

    fn is_solid_render(&self) -> bool {
        false
    }
}
