//! `world.level.tile.WebTile`: cobweb, which holds what is in it and drops string.

use super::{Block, BlockProps};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;
use crate::entity::Entity;
use crate::ids::item;
use crate::level::Level;
use pc_core::JavaRandom;

pub struct WebBlock {
    props: BlockProps,
}

impl WebBlock {
    pub fn new(id: i32) -> Self {
        WebBlock { props: BlockProps::new(id, &material::WEB, false) }
    }
}

impl Block for WebBlock {
    block_props!();

    /// The entity moves slowly through it this tick (`hovered`, which Java's entities called `isInWeb`).
    fn entity_inside(&self, _level: &mut Level, _x: i32, _y: i32, _z: i32, entity: &mut dyn Entity) {
        entity.base_mut().hovered = true;
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        item::STRING
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }

    fn get_render_shape(&self) -> i32 {
        1
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }
}
