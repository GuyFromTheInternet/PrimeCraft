//! `world.level.tile.RailTile`: rails, the plain kind (which also curves) and the straight-only powered and detector
//! rails. Laying out connections is WP05's.

use super::{Block, BlockProps, Icon, shape};
use crate::ids::block as ids;
use crate::material;
use pc_core::Aabb;

pub struct RailBlock {
    props: BlockProps,
    straight_only: bool,
}

impl RailBlock {
    pub fn new(id: i32, straight_only: bool) -> Self {
        RailBlock { props: rail_props(id), straight_only }
    }

    pub fn is_straight_only(&self) -> bool {
        self.straight_only
    }
}

/// The `RailTile` constructor.
pub fn rail_props(id: i32) -> BlockProps {
    BlockProps::new(id, &material::DECORATION, false).set_shape(0.0, 0.0, 0.0, 1.0, 0.125, 1.0)
}

/// `RailTile.updateShape`: sloped rails (data 2-5) stand higher.
pub fn rail_shape(data: i32) -> Aabb {
    if (2..=5).contains(&data) { shape(0.0, 0.0, 0.0, 1.0, 0.625, 1.0) } else { shape(0.0, 0.0, 0.0, 1.0, 0.125, 1.0) }
}

/// `RailTile.getTexture(face, data)`. `iconAlt` is `_turned` for the plain rail, `_powered` for the golden rail and
/// the plain icon for the detector rail.
pub fn rail_get_texture_data(props: &BlockProps, straight_only: bool, data: i32) -> Icon {
    if straight_only {
        if props.id == ids::GOLDEN_RAIL && (data & 8) != 0 {
            return Icon::new("rail_golden_powered");
        }
    } else if data >= 6 {
        return Icon::new("rail_normal_turned");
    }
    props.icon()
}

/// Implements `RailTile`'s overrides of the shape methods, for it and the detector rail.
macro_rules! rail_shape_methods {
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

        fn get_shape(&self, level: &dyn $crate::level::LevelSource, x: i32, y: i32, z: i32) -> pc_core::Aabb {
            $crate::block::rail::rail_shape(level.get_data(x, y, z))
        }

        fn is_cube_shaped(&self) -> bool {
            false
        }

        fn get_render_shape(&self) -> i32 {
            9
        }

        fn get_piston_reaction(&self) -> i32 {
            0
        }
    };
}
pub(crate) use rail_shape_methods;

impl Block for RailBlock {
    block_props!();
    rail_shape_methods!();

    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        rail_get_texture_data(&self.props, self.straight_only, data)
    }
}
