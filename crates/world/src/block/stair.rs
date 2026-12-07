//! `world.level.tile.StairTile`: stairs of planks or cobblestone, which take most of their looks from that block.

use super::{Block, BlockProps, FULL_CUBE, Icon, at, blocks, shape};
use crate::entity::Entity;
use crate::level::LevelSource;
use pc_core::Aabb;

pub struct StairBlock {
    props: BlockProps,
    base: i32,
}

impl StairBlock {
    /// `new StairTile(id, base)`: material, destroy time, a third of the explosion resistance (which
    /// `setExplodeable` triples back) and the sound come from the base block.
    pub fn new(id: i32, base: &dyn Block) -> Self {
        let b = base.props();
        let props = BlockProps::new(id, b.material, false)
            .set_destroy_time(b.destroy_speed)
            .set_explodeable(b.explosion_resistance / 3.0)
            .set_sound_type(b.sound_type)
            .set_light_block(255);
        StairBlock { props, base: b.id }
    }

    /// The block these stairs are made of.
    pub fn base(&self) -> &'static dyn Block {
        blocks().block(self.base)
    }

    /// The two boxes `addAABBs` adds for data 0-3, none for other data.
    pub fn boxes(data: i32) -> &'static [Aabb] {
        const B: [[Aabb; 2]; 4] = [
            [shape(0.0, 0.0, 0.0, 0.5, 0.5, 1.0), shape(0.5, 0.0, 0.0, 1.0, 1.0, 1.0)],
            [shape(0.0, 0.0, 0.0, 0.5, 1.0, 1.0), shape(0.5, 0.0, 0.0, 1.0, 0.5, 1.0)],
            [shape(0.0, 0.0, 0.0, 1.0, 0.5, 0.5), shape(0.0, 0.0, 0.5, 1.0, 1.0, 1.0)],
            [shape(0.0, 0.0, 0.0, 1.0, 1.0, 0.5), shape(0.0, 0.0, 0.5, 1.0, 0.5, 1.0)],
        ];
        if (0..4).contains(&data) { &B[data as usize] } else { &[] }
    }
}

impl Block for StairBlock {
    block_props!();

    fn get_shape(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Aabb {
        FULL_CUBE
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        10
    }

    fn add_aabbs(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, bb: &Aabb, boxes: &mut Vec<Aabb>) {
        for part in Self::boxes(level.get_data(x, y, z)) {
            let aabb = at(*part, x, y, z);
            if bb.intersects(&aabb) {
                boxes.push(aabb);
            }
        }
    }

    fn get_brightness(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> f32 {
        self.base().get_brightness(level, x, y, z)
    }

    fn get_light_color(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> i32 {
        self.base().get_light_color(level, x, y, z)
    }

    fn get_explosion_resistance(&self, source: Option<&dyn Entity>) -> f32 {
        self.base().get_explosion_resistance(source)
    }

    fn get_render_layer(&self) -> i32 {
        self.base().get_render_layer()
    }

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        self.base().get_texture_data(face, data)
    }

    fn get_texture(&self, face: i32) -> Icon {
        self.base().get_texture(face)
    }

    fn get_texture_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> Icon {
        self.base().get_texture_at(level, x, y, z, face)
    }

    fn get_tick_delay(&self) -> i32 {
        self.base().get_tick_delay()
    }

    fn get_tile_aabb(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        self.base().get_tile_aabb(level, x, y, z)
    }

    fn may_pick(&self) -> bool {
        self.base().may_pick()
    }

    fn may_pick_data(&self, data: i32, liquid: bool) -> bool {
        self.base().may_pick_data(data, liquid)
    }
}
