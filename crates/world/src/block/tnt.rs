//! `world.level.tile.TntTile`: TNT. Redstone primes it, and so does breaking it after a strike of flint and steel
//! (data 1); an explosion primes it with a short fuse.

use super::blocks;
use super::{Block, BlockProps, Icon};
use crate::entity::Entity;
use crate::entity::item::PrimedTnt;
use crate::ids::{block as tile, item};
use crate::item::ItemStack;
use crate::level::Level;
use crate::material;
use pc_core::JavaRandom;

pub struct TntBlock {
    props: BlockProps,
}

impl TntBlock {
    pub fn new(id: i32) -> Self {
        TntBlock { props: BlockProps::new(id, &material::EXPLOSIVE, true) }
    }
}

impl Block for TntBlock {
    block_props!();

    /// Placed where it is powered, it goes off at once.
    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.has_neighbor_signal(x, y, z) {
            self.destroy(level, x, y, z, 1);
            level.set_tile(x, y, z, 0);
        }
    }

    /// Powered by a signal source changing beside it, it goes off.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, type_: i32) {
        if type_ > 0 && blocks().get(type_).is_some_and(|b| b.is_signal_source()) && level.has_neighbor_signal(x, y, z)
        {
            self.destroy(level, x, y, z, 1);
            level.set_tile(x, y, z, 0);
        }
    }

    fn get_resource_count(&self, _random: &mut JavaRandom) -> i32 {
        0
    }

    /// `wasExploded`: primed by another explosion, with a fuse of 10-29 ticks. The explosion (WP11) calls this
    /// for every TNT block it destroys.
    fn was_exploded(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let mut primed =
            PrimedTnt::new(level, (x as f32 + 0.5) as f64, (y as f32 + 0.5) as f64, (z as f32 + 0.5) as f64);
        primed.life = level.random.next_int_bounded(primed.life / 4) + primed.life / 8;
        level.add_entity(Box::new(primed));
    }

    /// Broken with data 0 it drops itself; with data 1 (struck, or powered) it becomes primed TNT and hisses.
    fn destroy(&self, level: &mut Level, x: i32, y: i32, z: i32, data: i32) {
        if level.is_online {
            return;
        }
        if (data & 1) == 0 {
            self.pop_resource(level, x, y, z, ItemStack::new(tile::TNT, 1, 0));
        } else {
            let tnt = PrimedTnt::new(level, (x as f32 + 0.5) as f64, (y as f32 + 0.5) as f64, (z as f32 + 0.5) as f64);
            let id = tnt.base().id;
            level.add_entity(Box::new(tnt));
            level.with_entity(id, |e, level| level.play_sound_at(e, "random.fuse", 1.0, 1.0));
        }
    }

    /// A strike with flint and steel sets data 1, so breaking it primes it.
    fn attack(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) {
        let flint = player
            .as_player()
            .and_then(|p| p.player().get_selected_item())
            .is_some_and(|item| item.id == item::FLINT_AND_STEEL);
        if flint {
            level.set_data_no_update(x, y, z, 1);
        }
    }

    fn get_texture(&self, face: i32) -> Icon {
        if face == 0 {
            Icon::new("tnt_bottom")
        } else if face == 1 {
            Icon::new("tnt_top")
        } else {
            Icon::new("tnt_side")
        }
    }
}
