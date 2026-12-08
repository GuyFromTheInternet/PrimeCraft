//! `world.level.tile.RedStoneOreTile`: redstone ore, which lights up when touched, stepped on or used, and goes dark
//! at its next random tick.

use super::{Block, BlockProps};
use crate::entity::Entity;
use crate::ids::{block as tile, item};
use crate::level::{Level, LevelSource};
use crate::material;
use pc_core::JavaRandom;

pub struct RedStoneOreBlock {
    props: BlockProps,
    lit: bool,
}

impl RedStoneOreBlock {
    pub fn new(id: i32, lit: bool) -> Self {
        let mut props = BlockProps::new(id, &material::STONE, true);
        if lit {
            props = props.set_ticking(true);
        }
        RedStoneOreBlock { props, lit }
    }

    pub fn is_lit(&self) -> bool {
        self.lit
    }

    /// `interact`: red dust, and the ore lights.
    fn interact(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        poof_particles(level, x, y, z);
        if self.props.id == tile::RED_STONE_ORE {
            level.set_tile(x, y, z, tile::RED_STONE_ORE_LIT);
        }
    }
}

impl Block for RedStoneOreBlock {
    block_props!();

    fn attack(&self, level: &mut Level, x: i32, y: i32, z: i32, _player: &mut dyn Entity) {
        self.interact(level, x, y, z);
    }

    fn step_on(&self, level: &mut Level, x: i32, y: i32, z: i32, _entity: &mut dyn Entity) {
        self.interact(level, x, y, z);
    }

    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, _player: &mut dyn Entity) -> bool {
        self.interact(level, x, y, z);
        false
    }

    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if self.props.id == tile::RED_STONE_ORE_LIT {
            level.set_tile(x, y, z, tile::RED_STONE_ORE);
        }
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        item::RED_STONE
    }

    fn get_resource_count(&self, random: &mut JavaRandom) -> i32 {
        4 + random.next_int_bounded(2)
    }

    /// Lit ore glitters. Java drew this from the level's random, not the one it was given.
    fn animate_tick(&self, level: &mut Level, x: i32, y: i32, z: i32, _random: &mut JavaRandom) {
        if self.lit {
            poof_particles(level, x, y, z);
        }
    }

    fn get_tick_delay(&self) -> i32 {
        30
    }
}

/// `poofParticles`: red dust on the open faces, from the level's random. b1.7.3 tested `yy < 0.0` where it meant
/// `yy < y`, so the bottom face shows no dust (above the bottom of the world); the test is kept.
fn poof_particles(level: &mut Level, x: i32, y: i32, z: i32) {
    let r = 0.0625;
    for i in 0..6 {
        // `x + nextFloat()` is a float sum.
        let mut xx = (x as f32 + level.random.next_float()) as f64;
        let mut yy = (y as f32 + level.random.next_float()) as f64;
        let mut zz = (z as f32 + level.random.next_float()) as f64;
        if i == 0 && !level.is_solid_render_tile(x, y + 1, z) {
            yy = (y + 1) as f64 + r;
        }
        if i == 1 && !level.is_solid_render_tile(x, y - 1, z) {
            yy = y as f64 - r;
        }
        if i == 2 && !level.is_solid_render_tile(x, y, z + 1) {
            zz = (z + 1) as f64 + r;
        }
        if i == 3 && !level.is_solid_render_tile(x, y, z - 1) {
            zz = z as f64 - r;
        }
        if i == 4 && !level.is_solid_render_tile(x + 1, y, z) {
            xx = (x + 1) as f64 + r;
        }
        if i == 5 && !level.is_solid_render_tile(x - 1, y, z) {
            xx = x as f64 - r;
        }
        if xx < x as f64
            || xx > (x + 1) as f64
            || yy < 0.0
            || yy > (y + 1) as f64
            || zz < z as f64
            || zz > (z + 1) as f64
        {
            level.add_particle("reddust", xx, yy, zz, 0.0, 0.0, 0.0);
        }
    }
}
