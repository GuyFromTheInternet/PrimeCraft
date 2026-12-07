//! `world.level.tile.ScaffoldTile` (PrimeCraft): scaffolding tubes, grey or yellow (data 1), that join up with
//! their neighbours: a post where the tube runs up or down or stands alone, rails toward neighbouring tubes.

use super::{Block, BlockProps, FULL_CUBE, Icon, shape};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

/// `ScaffoldTile.RENDER_SHAPE`, `LO` and `HI`.
pub const RENDER_SHAPE: i32 = 18;
pub const LO: f32 = 0.4375;
pub const HI: f32 = 0.5625;

pub struct ScaffoldBlock {
    props: BlockProps,
}

impl ScaffoldBlock {
    pub fn new(id: i32) -> Self {
        ScaffoldBlock { props: BlockProps::new(id, &material::METAL, false) }
    }

    fn tube(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> bool {
        level.get_tile(x, y, z) == self.props.id
    }

    /// Whether the tube here has a vertical post: where the tube runs on up or down, or stands alone.
    pub fn has_post(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> bool {
        self.tube(level, x, y + 1, z)
            || self.tube(level, x, y - 1, z)
            || !self.tube(level, x - 1, y, z)
                && !self.tube(level, x + 1, y, z)
                && !self.tube(level, x, y, z - 1)
                && !self.tube(level, x, y, z + 1)
    }
}

/// `ScaffoldTile.addPart`: Java adds the float corners to the int position in float arithmetic.
fn add_part(x: i32, y: i32, z: i32, c: [f32; 6], bb: &Aabb, boxes: &mut Vec<Aabb>) {
    let part = Aabb::new(
        (x as f32 + c[0]) as f64,
        (y as f32 + c[1]) as f64,
        (z as f32 + c[2]) as f64,
        (x as f32 + c[3]) as f64,
        (y as f32 + c[4]) as f64,
        (z as f32 + c[5]) as f64,
    );
    if bb.intersects(&part) {
        boxes.push(part);
    }
}

impl Block for ScaffoldBlock {
    block_props!();

    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        if (data & 1) == 1 { Icon::new("scaffold_yellow") } else { self.props.icon() }
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        RENDER_SHAPE
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let w = self.tube(level, x - 1, y, z);
        let e = self.tube(level, x + 1, y, z);
        let n = self.tube(level, x, y, z - 1);
        let s = self.tube(level, x, y, z + 1);
        let post = self.has_post(level, x, y, z);
        let y0 = if post { 0.0 } else { LO };
        let y1 = if post { 1.0 } else { HI };
        shape(
            if w { 0.0 } else { LO },
            y0,
            if n { 0.0 } else { LO },
            if e { 1.0 } else { HI },
            y1,
            if s { 1.0 } else { HI },
        )
    }

    fn get_default_shape(&self) -> Aabb {
        FULL_CUBE
    }

    fn add_aabbs(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, bb: &Aabb, boxes: &mut Vec<Aabb>) {
        let w = self.tube(level, x - 1, y, z);
        let e = self.tube(level, x + 1, y, z);
        let n = self.tube(level, x, y, z - 1);
        let s = self.tube(level, x, y, z + 1);
        if self.has_post(level, x, y, z) {
            add_part(x, y, z, [LO, 0.0, LO, HI, 1.0, HI], bb, boxes);
        }
        if w || e {
            add_part(x, y, z, [if w { 0.0 } else { LO }, LO, LO, if e { 1.0 } else { HI }, HI, HI], bb, boxes);
        }
        if n || s {
            add_part(x, y, z, [LO, LO, if n { 0.0 } else { LO }, HI, HI, if s { 1.0 } else { HI }], bb, boxes);
        }
    }
}
