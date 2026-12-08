//! `world.level.tile.IceTile`: ice, slippery and translucent. It melts in block light and leaves water when broken
//! over something.

use super::blocks;
use super::half_transparent::{half_transparent_props, half_transparent_should_render_face};
use super::{Block, BlockProps};
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::Level;
use crate::level::LevelSource;
use crate::light::LightLayer;
use crate::material;
use pc_core::Aabb;
use pc_core::JavaRandom;

pub struct IceBlock {
    props: BlockProps,
}

impl IceBlock {
    pub fn new(id: i32) -> Self {
        let mut props = half_transparent_props(id, &material::ICE).set_ticking(true);
        props.friction = 0.98;
        IceBlock { props }
    }
}

impl Block for IceBlock {
    block_props!();

    /// Water takes its place when the block below stops movement or is a liquid.
    fn player_destroy(&self, level: &mut Level, player: &mut dyn Entity, x: i32, y: i32, z: i32, data: i32) {
        crate::stats::award(player, crate::stats::PlayerStat::BlockMined(self.props().id), 1);
        self.spawn_resources(level, x, y, z, data);
        let below = level.get_material(x, y - 1, z);
        if below.blocks_motion() || below.is_liquid() {
            level.set_tile(x, y, z, tile::WATER);
        }
    }

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        0
    }

    /// Melts into still water in block light over 11 less what ice stops.
    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.get_brightness_layer(LightLayer::Block, x, y, z) > 11 - blocks().light_block[self.props.id as usize] {
            let data = level.get_data(x, y, z);
            self.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, tile::CALM_WATER);
        }
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn get_render_layer(&self) -> i32 {
        1
    }

    /// b1.7.3 asks its parent about the opposite face (`1 - face`), which only matters for the shape test: the shape
    /// is the full cube, so the answer is the parent's.
    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        half_transparent_should_render_face(self, false, level, x, y, z, 1 - face, shape)
    }

    fn get_piston_reaction(&self) -> i32 {
        0
    }
}
