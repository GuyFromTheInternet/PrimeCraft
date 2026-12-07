//! `world.level.tile.BedTile`: the bed, two blocks (foot and head, data bit 8) facing data & 3, with an occupied bit
//! (4). Players sleep in it; outside the overworld it explodes.

use super::{Block, BlockProps, Icon, blocks};
use crate::material;
use pc_core::direction::RELATIVE_DIRECTION_FACING;
use crate::entity::Entity;
use crate::entity::player::BedSleepingResult;
use crate::entity::player::player::player_start_sleep_in_bed;
use crate::ids::item;
use crate::level::Level;
use pc_core::JavaRandom;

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

    /// Sleeps in the bed, from either piece. Where players cannot respawn the bed goes off like TNT, with fire.
    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) -> bool {
        if level.is_online {
            return true;
        }
        let (mut x, mut z) = (x, z);
        let mut data = level.get_data(x, y, z);
        if !Self::is_head_piece(data) {
            let direction = Self::get_direction(data) as usize;
            x += HEAD_DIRECTION_OFFSETS[direction][0];
            z += HEAD_DIRECTION_OFFSETS[direction][1];
            if level.get_tile(x, y, z) != self.props.id {
                return true;
            }
            data = level.get_data(x, y, z);
        }
        if !level.dimension.may_respawn() {
            // Java worked out the bed's centre here and never used it.
            level.set_tile(x, y, z, 0);
            let direction = Self::get_direction(data) as usize;
            x += HEAD_DIRECTION_OFFSETS[direction][0];
            z += HEAD_DIRECTION_OFFSETS[direction][1];
            if level.get_tile(x, y, z) == self.props.id {
                level.set_tile(x, y, z, 0);
            }
            // `x + 0.5F` is a float sum.
            level.explode(
                None,
                (x as f32 + 0.5) as f64,
                (y as f32 + 0.5) as f64,
                (z as f32 + 0.5) as f64,
                5.0,
                true,
            );
            return true;
        }
        let Some(p) = player.as_player_mut() else { return true };
        if Self::is_occupied(data) {
            let me = p.base().id;
            let sleeping_here = |q: &dyn crate::entity::player::Player| {
                q.player().is_sleeping()
                    && q.player().bed_position.is_some_and(|pos| pos.x == x && pos.y == y && pos.z == z)
            };
            let mut sleeping_player = false;
            for &id in &level.players {
                // The player using the bed is out of the arena while it acts.
                let found = if id == me {
                    sleeping_here(&*p)
                } else {
                    level.entities.get(id).and_then(|e| e.as_player()).is_some_and(sleeping_here)
                };
                if found {
                    sleeping_player = true;
                }
            }
            if sleeping_player {
                p.display_client_message("tile.bed.occupied");
                return true;
            }
            Self::set_occupied(level, x, y, z, false);
        }
        // WP12: the server's player tells the players around when it lies down (its `startSleepInBed` override).
        let result = player_start_sleep_in_bed(p, level, x, y, z);
        if result == BedSleepingResult::Ok {
            Self::set_occupied(level, x, y, z, true);
            return true;
        }
        if result == BedSleepingResult::NotPossibleNow {
            p.display_client_message("tile.bed.noSleep");
        }
        true
    }

    /// A piece without its other half goes; the foot drops the bed.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        let data = level.get_data(x, y, z);
        let direction = Self::get_direction(data) as usize;
        let [dx, dz] = HEAD_DIRECTION_OFFSETS[direction];
        if Self::is_head_piece(data) {
            if level.get_tile(x - dx, y, z - dz) != self.props.id {
                level.set_tile(x, y, z, 0);
            }
        } else if level.get_tile(x + dx, y, z + dz) != self.props.id {
            level.set_tile(x, y, z, 0);
            if !level.is_online {
                self.spawn_resources(level, x, y, z, data);
            }
        }
    }

    fn get_resource(&self, data: i32, _random: &mut JavaRandom) -> i32 {
        if Self::is_head_piece(data) { 0 } else { item::BED }
    }

    /// Only the foot drops anything.
    fn spawn_resources_odds(&self, level: &mut Level, x: i32, y: i32, z: i32, data: i32, odds: f32) {
        if !Self::is_head_piece(data) {
            super::tile_spawn_resources_odds(self, level, x, y, z, data, odds);
        }
    }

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
