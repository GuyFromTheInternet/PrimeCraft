//! `world.level.tile.PumpkinTile`: the pumpkin and the jack-o'-lantern, whose light comes out of its carved face
//! (PrimeCraft's faced light).

use super::{Block, BlockProps, Icon};
use crate::level::LevelSource;
use crate::material;
use super::entity::placer_quarter;
use crate::entity::Entity;
use crate::level::Level;

pub struct PumpkinBlock {
    props: BlockProps,
    lit: bool,
}

impl PumpkinBlock {
    pub fn new(id: i32, lit: bool) -> Self {
        PumpkinBlock { props: BlockProps::new(id, &material::VEGETABLE, true).set_ticking(true).faced_light(lit), lit }
    }

    /// `iconFace`: the lit face for the jack-o'-lantern, the unlit one otherwise.
    fn icon_face(&self) -> Icon {
        if self.lit { Icon::new("pumpkin_face_on") } else { Icon::new("pumpkin_face_off") }
    }
}

impl Block for PumpkinBlock {
    block_props!();

    /// A free place on a solid block.
    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        let t = level.get_tile(x, y, z);
        (t == 0 || super::blocks().block(t).material().is_replaceable()) && level.is_solid_tile(x, y - 1, z)
    }

    /// Faces the placer: `floor(yRot * 4 / 360 + 2.5) & 3`.
    fn set_placed_by(&self, level: &mut Level, x: i32, y: i32, z: i32, by: &mut dyn Entity) {
        let dir = (placer_quarter(by.base().y_rot) + 2) & 3;
        level.set_data(x, y, z, dir);
    }

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        if face == 1 || face == 0 {
            return Icon::new("pumpkin_top");
        }
        let t = self.icon_face();
        if (data == 2 && face == 2) || (data == 3 && face == 5) || (data == 0 && face == 3) || (data == 1 && face == 4)
        {
            t
        } else {
            Icon::new("pumpkin_side")
        }
    }

    fn get_glow(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> i32 {
        self.get_item_glow(face, level.get_data(x, y, z))
    }

    fn get_item_glow(&self, face: i32, data: i32) -> i32 {
        if self.lit && self.get_texture_data(face, data) == self.icon_face() { self.props.light_emission } else { 0 }
    }

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 || face == 0 {
            Icon::new("pumpkin_top")
        } else if face == 3 {
            Icon::new("pumpkin_face_off")
        } else {
            Icon::new("pumpkin_side")
        }
    }
}
