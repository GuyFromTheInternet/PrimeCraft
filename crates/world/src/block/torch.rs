//! `world.level.tile.TorchTile`: the torch, on the floor (data 5) or on a wall (data 1-4).
//!
//! Java set the torch's shape inside `clip` only; here [`Block::get_shape`] gives that shape, so the selection box
//! (which Java read from whatever `clip` had left) agrees with it.

use super::{Block, BlockProps, shape};
use crate::material;
use pc_core::Aabb;

pub struct TorchBlock {
    props: BlockProps,
}

impl TorchBlock {
    pub fn new(id: i32) -> Self {
        TorchBlock { props: torch_props(id) }
    }
}

/// The `TorchTile` constructor.
pub fn torch_props(id: i32) -> BlockProps {
    BlockProps::new(id, &material::DECORATION, false).set_ticking(true)
}

/// The shape `TorchTile.clip` sets for its data.
pub fn torch_shape(data: i32) -> Aabb {
    let dir = data & 7;
    let mut r = 0.15f32;
    if dir == 1 {
        shape(0.0, 0.2, 0.5 - r, r * 2.0, 0.8, 0.5 + r)
    } else if dir == 2 {
        shape(1.0 - r * 2.0, 0.2, 0.5 - r, 1.0, 0.8, 0.5 + r)
    } else if dir == 3 {
        shape(0.5 - r, 0.2, 0.0, 0.5 + r, 0.8, r * 2.0)
    } else if dir == 4 {
        shape(0.5 - r, 0.2, 1.0 - r * 2.0, 0.5 + r, 0.8, 1.0)
    } else {
        r = 0.1;
        shape(0.5 - r, 0.0, 0.5 - r, 0.5 + r, 0.6, 0.5 + r)
    }
}

/// Implements `TorchTile`'s overrides of the shape methods, for it and the redstone torch.
macro_rules! torch_shape_methods {
    () => {
        fn get_aabb(
            &self,
            _level: &dyn $crate::level::LevelSource,
            _x: i32,
            _y: i32,
            _z: i32,
        ) -> Option<pc_core::Aabb> {
            None
        }

        fn is_solid_render(&self) -> bool {
            false
        }

        fn is_cube_shaped(&self) -> bool {
            false
        }

        fn get_render_shape(&self) -> i32 {
            2
        }

        fn get_shape(&self, level: &dyn $crate::level::LevelSource, x: i32, y: i32, z: i32) -> pc_core::Aabb {
            $crate::block::torch::torch_shape(level.get_data(x, y, z))
        }
    };
}
pub(crate) use torch_shape_methods;

impl Block for TorchBlock {
    block_props!();
    torch_shape_methods!();
}
