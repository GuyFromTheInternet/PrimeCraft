//! `world.level.tile.DoorTile`: wooden and iron doors, two blocks high. The lower block's data holds the hinge
//! direction (bits 0-1) and whether it is open (bit 2); bit 3 marks the upper block. Opening is WP05's.

use super::{Block, BlockProps, Icon, shape};
use crate::level::LevelSource;
use crate::material::Material;
use pc_core::Aabb;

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
}

impl Block for DoorBlock {
    block_props!();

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
