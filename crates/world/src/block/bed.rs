//! `world.level.tile.BedTile`: the bed, two blocks (foot and head, data bit 8) facing data & 3. Sleeping is WP05's.

use super::{Block, BlockProps, Icon, blocks};
use crate::material;
use pc_core::direction::RELATIVE_DIRECTION_FACING;

/// `BedTile.HEAD_DIRECTION_OFFSETS`: from the foot to the head, by direction.
pub const HEAD_DIRECTION_OFFSETS: [[i32; 2]; 4] = [[0, 1], [-1, 0], [0, -1], [1, 0]];

pub struct BedBlock {
    props: BlockProps,
}

impl BedBlock {
    pub fn new(id: i32) -> Self {
        BedBlock { props: BlockProps::new(id, &material::CLOTH, false).set_shape(0.0, 0.0, 0.0, 1.0, 0.5625, 1.0) }
    }

    pub fn get_direction(data: i32) -> i32 {
        data & 3
    }

    pub fn is_head_piece(data: i32) -> bool {
        (data & 8) != 0
    }

    pub fn is_occupied(data: i32) -> bool {
        (data & 4) != 0
    }

    /// `setOccupied`: sets or clears the occupied bit (4) of the bed piece at `(x, y, z)`.
    pub fn set_occupied(level: &mut crate::level::Level, x: i32, y: i32, z: i32, occupied: bool) {
        let mut data = level.get_data(x, y, z);
        if occupied {
            data |= 4;
        } else {
            data &= -5;
        }
        level.set_data(x, y, z, data);
    }

    /// `findStandUpPosition`: the `skip_count`-th place beside the bed, over the foot then the head, with a solid
    /// block below and two empty blocks above.
    pub fn find_stand_up_position(
        level: &crate::level::Level,
        x: i32,
        y: i32,
        z: i32,
        mut skip_count: i32,
    ) -> Option<pc_core::pos::BlockPos> {
        use crate::level::LevelSource;
        let data = level.get_data(x, y, z);
        let direction = Self::get_direction(data) as usize;
        for step in 0..=1 {
            let start_x = x - HEAD_DIRECTION_OFFSETS[direction][0] * step - 1;
            let start_z = z - HEAD_DIRECTION_OFFSETS[direction][1] * step - 1;
            let end_x = start_x + 2;
            let end_z = start_z + 2;
            for stand_x in start_x..=end_x {
                for stand_z in start_z..=end_z {
                    if level.is_solid_tile(stand_x, y - 1, stand_z)
                        && level.is_empty_tile(stand_x, y, stand_z)
                        && level.is_empty_tile(stand_x, y + 1, stand_z)
                    {
                        if skip_count <= 0 {
                            return Some(pc_core::pos::BlockPos::new(stand_x, y, stand_z));
                        }
                        skip_count -= 1;
                    }
                }
            }
        }
        None
    }
}

impl Block for BedBlock {
    block_props!();

    /// `this.icon` is the foot's top.
    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new("bed_feet_top")
    }

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        if face == 0 {
            return blocks().block(crate::ids::block::WOOD).get_texture(face);
        }
        let direction = Self::get_direction(data);
        let tile_facing = RELATIVE_DIRECTION_FACING[direction as usize][face as usize];
        if Self::is_head_piece(data) {
            if tile_facing == 2 {
                Icon::new("bed_head_end")
            } else if tile_facing != 5 && tile_facing != 4 {
                Icon::new("bed_head_top")
            } else {
                Icon::new("bed_head_side")
            }
        } else if tile_facing == 3 {
            Icon::new("bed_feet_end")
        } else if tile_facing != 5 && tile_facing != 4 {
            Icon::new("bed_feet_top")
        } else {
            Icon::new("bed_feet_side")
        }
    }

    fn get_render_shape(&self) -> i32 {
        14
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn get_piston_reaction(&self) -> i32 {
        1
    }
}
