//! `world.level.tile.CakeTile`: the cake, a slice shorter for each bite (data 0-5). A bite heals 3 to a hurt player;
//! the sixth finishes it.

use super::{Block, BlockProps, Icon, shape};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use super::tile_may_place;
use crate::entity::Entity;
use crate::level::Level;
use pc_core::JavaRandom;

pub struct CakeBlock {
    props: BlockProps,
}

impl CakeBlock {
    pub fn new(id: i32) -> Self {
        CakeBlock { props: BlockProps::new(id, &material::CAKE, false).set_ticking(true) }
    }

    /// `eat`: a bite, if the player is hurt.
    fn eat(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) {
        let Some(mob) = player.as_mob_mut() else { return };
        if mob.mob().health < 20 {
            mob.mob_mut().heal(3);
            let age = level.get_data(x, y, z) + 1;
            if age >= 6 {
                level.set_tile(x, y, z, 0);
            } else {
                level.set_data(x, y, z, age);
                level.set_tile_dirty(x, y, z);
            }
        }
    }
}

/// `(1 + data * 2) / 16.0F`: where the cake starts on x.
fn bitten(data: i32) -> f32 {
    (1i32.wrapping_add(data.wrapping_mul(2))) as f32 / 16.0
}

impl Block for CakeBlock {
    block_props!();

    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) -> bool {
        self.eat(level, x, y, z, player);
        true
    }

    fn attack(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) {
        self.eat(level, x, y, z, player);
    }

    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        tile_may_place(level, x, y, z) && self.can_survive(level, x, y, z)
    }

    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if !self.can_survive(level, x, y, z) {
            let data = level.get_data(x, y, z);
            self.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, 0);
        }
    }

    /// On something solid.
    fn can_survive(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        level.get_material(x, y - 1, z).is_solid()
    }

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        0
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        0
    }

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let data = level.get_data(x, y, z);
        let r = 0.0625f32;
        let h = 0.5f32;
        shape(bitten(data), 0.0, r, 1.0 - r, h, 1.0 - r)
    }

    fn get_default_shape(&self) -> Aabb {
        let r = 0.0625f32;
        shape(r, 0.0, r, 1.0 - r, 0.5, 1.0 - r)
    }

    /// A sixteenth lower than it looks. Java adds the float offsets to the int position in float arithmetic.
    fn get_aabb(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Option<Aabb> {
        let data = level.get_data(x, y, z);
        let r = 0.0625f32;
        let h = 0.5f32;
        Some(Aabb::new(
            (x as f32 + bitten(data)) as f64,
            y as f64,
            (z as f32 + r) as f64,
            ((x + 1) as f32 - r) as f64,
            (y as f32 + h - r) as f64,
            ((z + 1) as f32 - r) as f64,
        ))
    }

    fn get_tile_aabb(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let data = level.get_data(x, y, z);
        let r = 0.0625f32;
        let h = 0.5f32;
        Aabb::new(
            (x as f32 + bitten(data)) as f64,
            y as f64,
            (z as f32 + r) as f64,
            ((x + 1) as f32 - r) as f64,
            (y as f32 + h) as f64,
            ((z + 1) as f32 - r) as f64,
        )
    }

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        if face == 1 {
            Icon::new("cake_top")
        } else if face == 0 {
            Icon::new("cake_bottom")
        } else if data > 0 && face == 4 {
            Icon::new("cake_inner")
        } else {
            Icon::new("cake_side")
        }
    }

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 {
            Icon::new("cake_top")
        } else if face == 0 {
            Icon::new("cake_bottom")
        } else {
            Icon::new("cake_side")
        }
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn is_solid_render(&self) -> bool {
        false
    }
}
