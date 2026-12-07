//! `world.level.tile.TopSnowTile`: the snow layer, as high as its data says. It needs a solid block under it and melts
//! in block light over 11; broken by a player it drops a snowball.

use super::{Block, BlockProps, shape, tile_should_render_face};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use super::blocks;
use crate::entity::Entity;
use crate::entity::item::ItemEntity;
use crate::ids::item;
use crate::item::ItemStack;
use crate::level::Level;
use crate::light::LightLayer;
use pc_core::JavaRandom;

pub struct TopSnowBlock {
    props: BlockProps,
}

impl TopSnowBlock {
    pub fn new(id: i32) -> Self {
        TopSnowBlock {
            props: BlockProps::new(id, &material::TOP_SNOW, false)
                .set_shape(0.0, 0.0, 0.0, 1.0, 0.125, 1.0)
                .set_ticking(true),
        }
    }
}

impl Block for TopSnowBlock {
    block_props!();

    /// On a solid-rendering block that stops movement.
    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        let t = level.get_tile(x, y - 1, z);
        if t != 0 && blocks().block(t).is_solid_render() { level.get_material(x, y - 1, z).blocks_motion() } else { false }
    }

    /// `checkCanSurvive`.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if !self.may_place(level, x, y, z) {
            let data = level.get_data(x, y, z);
            self.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, 0);
        }
    }

    /// One snowball, whatever the height, thrown as `popResource` throws, then the layer goes.
    fn player_destroy(&self, level: &mut Level, player: &mut dyn Entity, x: i32, y: i32, z: i32, _data: i32) {
        let s = 0.7f32;
        let xo = (level.random.next_float() * s) as f64 + (1.0f32 - s) as f64 * 0.5;
        let yo = (level.random.next_float() * s) as f64 + (1.0f32 - s) as f64 * 0.5;
        let zo = (level.random.next_float() * s) as f64 + (1.0f32 - s) as f64 * 0.5;
        let mut e = ItemEntity::new(
            level,
            x as f64 + xo,
            y as f64 + yo,
            z as f64 + zo,
            ItemStack::new(item::SNOW_BALL, 1, 0),
        );
        e.throw_time = 10;
        level.add_entity(Box::new(e));
        level.set_tile(x, y, z, 0);
        // WP22: player.awardStat(Stats.blockMined[id], 1).
        let _ = player;
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        item::SNOW_BALL
    }

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        0
    }

    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.get_brightness_layer(LightLayer::Block, x, y, z) > 11 {
            let data = level.get_data(x, y, z);
            self.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, 0);
        }
    }

    /// Only layers of 3 and up stop entities, and then half a block high. Java read the x and z extent from the shape
    /// fields; the snow's shape is always a full square, so they are 0 and 1.
    fn get_aabb(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Option<Aabb> {
        let height = level.get_data(x, y, z) & 7;
        let s = self.get_shape(level, x, y, z);
        if height >= 3 {
            Some(Aabb::new(
                x as f64 + s.x0,
                y as f64 + s.y0,
                z as f64 + s.z0,
                x as f64 + s.x1,
                (y as f32 + 0.5f32) as f64,
                z as f64 + s.z1,
            ))
        } else {
            None
        }
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let height = level.get_data(x, y, z) & 7;
        let y1 = (2 * (1 + height)) as f32 / 16.0f32;
        shape(0.0, 0.0, 0.0, 1.0, y1, 1.0)
    }

    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        if face == 1 { true } else { tile_should_render_face(self, level, x, y, z, face, shape) }
    }
}
