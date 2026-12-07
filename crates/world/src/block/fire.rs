//! `world.level.tile.FireTile`: fire, and the odds that it catches on (`flameOdds`) and burns up (`burnOdds`) each
//! block. Spreading is WP05's.

use super::{Block, BlockProps};
use crate::ids::block as ids;
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

pub struct FireBlock {
    props: BlockProps,
    flame_odds: [i32; 256],
    burn_odds: [i32; 256],
}

impl FireBlock {
    /// The constructor and `init()` together: Java filled the odds in `init`, which `Tile`'s static block called once
    /// every block existed. The ids are constants here, so the constructor can.
    pub fn new(id: i32) -> Self {
        let mut fire = FireBlock {
            props: BlockProps::new(id, &material::FIRE, false).set_ticking(true),
            flame_odds: [0; 256],
            burn_odds: [0; 256],
        };
        fire.set_flammable(ids::WOOD, 5, 20);
        fire.set_flammable(ids::FENCE, 5, 20);
        fire.set_flammable(ids::STAIRS_WOOD, 5, 20);
        fire.set_flammable(ids::TREE_TRUNK, 5, 5);
        fire.set_flammable(ids::LEAVES, 30, 60);
        fire.set_flammable(ids::BOOKSHELF, 30, 20);
        fire.set_flammable(ids::TNT, 15, 100);
        fire.set_flammable(ids::TALLGRASS, 60, 100);
        fire.set_flammable(ids::CLOTH, 30, 60);
        fire
    }

    fn set_flammable(&mut self, id: i32, flame_odds: i32, burn_odds: i32) {
        self.flame_odds[id as usize] = flame_odds;
        self.burn_odds[id as usize] = burn_odds;
    }

    /// `flameOdds`: how readily fire catches on to a block, by id.
    pub fn flame_odds(&self, id: i32) -> i32 {
        self.flame_odds[id as usize & 255]
    }

    /// `burnOdds`: how readily fire burns a block up, by id.
    pub fn burn_odds(&self, id: i32) -> i32 {
        self.burn_odds[id as usize & 255]
    }

    /// `textureName + "_layer_" + layer`: the two flame textures the renderer layers.
    pub const LAYERS: [&str; 2] = ["fire_layer_0", "fire_layer_1"];
}

impl Block for FireBlock {
    block_props!();

    /// `this.icon` is the first layer.
    fn get_texture(&self, _face: i32) -> super::Icon {
        super::Icon::new(Self::LAYERS[0])
    }

    fn get_aabb(&self, _level: &dyn LevelSource, _x: i32, _y: i32, _z: i32) -> Option<Aabb> {
        None
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }

    fn get_render_shape(&self) -> i32 {
        3
    }

    fn get_tick_delay(&self) -> i32 {
        40
    }

    fn may_pick(&self) -> bool {
        false
    }
}
