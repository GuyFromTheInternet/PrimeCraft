//! `world.level.tile.DoorTile`: wooden and iron doors, two blocks high. The lower block's data holds the hinge
//! direction (bits 0-1) and whether it is open (bit 2); bit 3 marks the upper block. Players open wooden doors by
//! hand and redstone opens both.

use super::{Block, BlockProps, Icon, shape};
use crate::level::LevelSource;
use crate::material::Material;
use pc_core::Aabb;
use super::{blocks, tile_may_place};
use crate::entity::Entity;
use crate::ids::item;
use crate::level::Level;
use crate::material;
use pc_core::JavaRandom;

pub struct DoorBlock {
    props: BlockProps,
    lower: &'static str,
    upper: &'static str,
}

impl DoorBlock {
    /// `lower` and `upper` are the textures `registerIcons` derives from the texture name (`door_wood_lower` and so
    /// on); the registry passes them.
    pub fn new(id: i32, material: &'static Material, lower: &'static str, upper: &'static str) -> Self {
        let r = 0.5f32;
        let h = 1.0f32;
        DoorBlock {
            props: BlockProps::new(id, material, false).set_shape(0.5 - r, 0.0, 0.5 - r, 0.5 + r, h, 0.5 + r),
            lower,
            upper,
        }
    }

    /// `getDir`: which way the door faces, with its open state folded in.
    pub fn get_dir(data: i32) -> i32 {
        if (data & 4) == 0 { (data - 1) & 3 } else { data & 3 }
    }

    pub fn is_open(data: i32) -> bool {
        (data & 4) != 0
    }

    /// `setShape(int compositeData)`, returned: a thin slab along one side, or two blocks high for other values.
    pub fn shape_for(composite_data: i32) -> Aabb {
        let r = 0.1875f32;
        match composite_data {
            0 => shape(0.0, 0.0, 0.0, 1.0, 1.0, r),
            1 => shape(1.0 - r, 0.0, 0.0, 1.0, 1.0, 1.0),
            2 => shape(0.0, 0.0, 1.0 - r, 1.0, 1.0, 1.0),
            3 => shape(0.0, 0.0, 0.0, r, 1.0, 1.0),
            _ => shape(0.0, 0.0, 0.0, 1.0, 2.0, 1.0),
        }
    }

    /// `setOpen`: opens or shuts the door the block at `(x, y, z)` belongs to, if it is not so already.
    pub fn set_open(&self, level: &mut Level, x: i32, y: i32, z: i32, should_open: bool) {
        let composite_data = level.get_data(x, y, z);
        if (composite_data & 8) != 0 {
            if level.get_tile(x, y - 1, z) == self.props.id {
                self.set_open(level, x, y - 1, z, should_open);
            }
        } else {
            let open = (level.get_data(x, y, z) & 4) > 0;
            if open != should_open {
                if level.get_tile(x, y + 1, z) == self.props.id {
                    level.set_data(x, y + 1, z, (composite_data ^ 4) + 8);
                }
                level.set_data(x, y, z, composite_data ^ 4);
                level.set_tiles_dirty(x, y - 1, z, x, y, z);
                level.level_event(None, 1003, x, y, z, 0);
            }
        }
    }
}

impl Block for DoorBlock {
    block_props!();

    fn attack(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) {
        self.use_(level, x, y, z, player);
    }

    /// A wooden door swings: the click on the upper half works the lower. Iron doors take no hands.
    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) -> bool {
        if *self.props.material == material::METAL {
            return true;
        }
        let composite_data = level.get_data(x, y, z);
        if (composite_data & 8) != 0 {
            if level.get_tile(x, y - 1, z) == self.props.id {
                self.use_(level, x, y - 1, z, player);
            }
            true
        } else {
            if level.get_tile(x, y + 1, z) == self.props.id {
                level.set_data(x, y + 1, z, (composite_data ^ 4) + 8);
            }
            level.set_data(x, y, z, composite_data ^ 4);
            level.set_tiles_dirty(x, y - 1, z, x, y, z);
            level.level_event(Some(player.base().id), 1003, x, y, z, 0);
            true
        }
    }

    /// The upper half goes without its lower half. The lower half goes, and drops the door, without its upper half
    /// or the solid block under it. A signal source changing next to it opens or shuts it to the power at either
    /// half.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, type_: i32) {
        let data = level.get_data(x, y, z);
        let signal_source = type_ > 0 && blocks().get(type_).is_some_and(|b| b.is_signal_source());
        if (data & 8) != 0 {
            if level.get_tile(x, y - 1, z) != self.props.id {
                level.set_tile(x, y, z, 0);
            }
            if signal_source {
                self.neighbor_changed(level, x, y - 1, z, type_);
            }
        } else {
            let mut spawn = false;
            if level.get_tile(x, y + 1, z) != self.props.id {
                level.set_tile(x, y, z, 0);
                spawn = true;
            }
            if !level.is_solid_tile(x, y - 1, z) {
                level.set_tile(x, y, z, 0);
                spawn = true;
                if level.get_tile(x, y + 1, z) == self.props.id {
                    level.set_tile(x, y + 1, z, 0);
                }
            }
            if spawn {
                if !level.is_online {
                    self.spawn_resources(level, x, y, z, data);
                }
            } else if signal_source {
                let signal = level.has_neighbor_signal(x, y, z) || level.has_neighbor_signal(x, y + 1, z);
                self.set_open(level, x, y, z, signal);
            }
        }
    }

    /// The door item, from the lower half only.
    fn get_resource(&self, data: i32, _random: &mut JavaRandom) -> i32 {
        if (data & 8) != 0 {
            0
        } else if *self.props.material == material::METAL {
            item::DOOR_IRON
        } else {
            item::DOOR_WOOD
        }
    }

    /// On a solid block, with room for both halves, below the top of the world.
    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        if y >= 127 {
            false
        } else {
            level.is_solid_tile(x, y - 1, z) && tile_may_place(level, x, y, z) && tile_may_place(level, x, y + 1, z)
        }
    }

    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new(self.lower)
    }

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        if face != 0 && face != 1 {
            let dir = Self::get_dir(data);
            if (dir == 0 || dir == 2) ^ (face <= 3) {
                return Icon::new(self.lower);
            }
            let mut t = dir / 2 + ((face & 1) ^ dir);
            t += (data & 4) / 4;
            let upper = (data & 8) != 0;
            let icon = Icon::new(if upper { self.upper } else { self.lower });
            if (t & 1) != 0 { icon.flipped(true, false) } else { icon }
        } else {
            Icon::new(self.lower)
        }
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        7
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        Self::shape_for(Self::get_dir(level.get_data(x, y, z)))
    }

    fn get_piston_reaction(&self) -> i32 {
        1
    }
}
