//! `world.level.tile.DispenserTile`: the dispenser, facing its data, which fires arrows, eggs and snowballs and
//! throws out other items when powered. Its random for spilling its contents lives in the level's
//! [`crate::level::BlockRuntime`]; the one that picks what to fire is its block entity's.

use super::entity::{
    drop_container_items, entity_tile_methods, entity_tile_on_place, entity_tile_on_remove, entity_tile_props,
};
use super::furnace::{face_placer, recalc_lock_dir};
use super::{Block, BlockProps, Icon, blocks};
use crate::block_entity::DispenserBlockEntity;
use crate::entity::Entity;
use crate::entity::item::ItemEntity;
use crate::entity::projectile::{Arrow, Snowball, ThrownEgg};
use crate::ids::{block as tile, item};
use crate::inventory::ContainerRef;
use crate::level::{Level, LevelSource};
use crate::material;
use pc_core::JavaRandom;

pub struct DispenserBlock {
    props: BlockProps,
}

const TOP: Icon = Icon::new("furnace_top");
const SIDE: Icon = Icon::new("furnace_side");
const FRONT: Icon = Icon::new("dispenser_front");

impl DispenserBlock {
    pub fn new(id: i32) -> Self {
        DispenserBlock { props: entity_tile_props(id, &material::STONE, true) }
    }

    /// `fireArrow`: takes a random item and fires it out of the front, or clicks when empty.
    fn fire_arrow(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let data = level.get_data(x, y, z);
        let (mut xd, mut zd) = (0i32, 0i32);
        if data == 3 {
            zd = 1;
        } else if data == 2 {
            zd = -1;
        } else if data == 5 {
            xd = 1;
        } else {
            xd = -1;
        }
        let item = level
            .get_tile_entity_mut(x, y, z)
            .and_then(|e| e.downcast_mut::<DispenserBlockEntity>())
            .and_then(|trap| trap.remove_random_item());
        if item.is_some() {
            // removeItem's setChanged.
            level.tile_entity_changed_at(x, y, z);
        }
        let xp = x as f64 + xd as f64 * 0.6 + 0.5;
        let yp = y as f64 + 0.5;
        let zp = z as f64 + zd as f64 * 0.6 + 0.5;
        let Some(item) = item else {
            level.level_event(None, 1001, x, y, z, 0);
            return;
        };
        if item.id == item::ARROW {
            let mut arrow = Arrow::new_at(level, xp, yp, zp);
            arrow.shoot(xd as f64, 0.1f32 as f64, zd as f64, 1.1, 6.0);
            arrow.player_arrow = true;
            level.add_entity(Box::new(arrow));
            level.level_event(None, 1002, x, y, z, 0);
        } else if item.id == item::EGG {
            let mut e = ThrownEgg::new_at(level, xp, yp, zp);
            e.shoot(xd as f64, 0.1f32 as f64, zd as f64, 1.1, 6.0);
            level.add_entity(Box::new(e));
            level.level_event(None, 1002, x, y, z, 0);
        } else if item.id == item::SNOW_BALL {
            let mut e = Snowball::new_at(level, xp, yp, zp);
            e.shoot(xd as f64, 0.1f32 as f64, zd as f64, 1.1, 6.0);
            level.add_entity(Box::new(e));
            level.level_event(None, 1002, x, y, z, 0);
        } else {
            let mut e = ItemEntity::new(level, xp, yp - 0.3, zp, item);
            let pow = level.random.next_double() * 0.1 + 0.2;
            e.xd = xd as f64 * pow;
            e.yd = 0.2f32 as f64;
            e.zd = zd as f64 * pow;
            e.xd += level.random.next_gaussian() * 0.0075f32 as f64 * 6.0;
            e.yd += level.random.next_gaussian() * 0.0075f32 as f64 * 6.0;
            e.zd += level.random.next_gaussian() * 0.0075f32 as f64 * 6.0;
            level.add_entity(Box::new(e));
            level.level_event(None, 1000, x, y, z, 0);
        }
        level.level_event(None, 2000, x, y, z, xd + 1 + (zd + 1) * 3);
    }
}

impl Block for DispenserBlock {
    block_props!();
    entity_tile_methods!("Trap", new_only);

    fn get_tick_delay(&self) -> i32 {
        4
    }

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        tile::DISPENSER
    }

    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        entity_tile_on_place(self, level, x, y, z);
        recalc_lock_dir(level, x, y, z);
    }

    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) -> bool {
        if level.is_online {
            return true;
        }
        let _ = level.get_tile_entity_mut(x, y, z);
        if let Some(p) = player.as_player_mut() {
            p.open_trap(level, ContainerRef::Block { x, y, z });
        }
        true
    }

    /// A change from a signal source schedules a shot if the dispenser, or the block above it, is powered.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, type_: i32) {
        if type_ > 0 && blocks().block(type_).is_signal_source() {
            let signal = level.has_neighbor_signal(x, y, z) || level.has_neighbor_signal(x, y + 1, z);
            if signal {
                level.add_to_tick_next_tick(x, y, z, self.props.id, self.get_tick_delay());
            }
        }
    }

    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.has_neighbor_signal(x, y, z) || level.has_neighbor_signal(x, y + 1, z) {
            self.fire_arrow(level, x, y, z);
        }
    }

    fn set_placed_by(&self, level: &mut Level, x: i32, y: i32, z: i32, by: &mut dyn Entity) {
        face_placer(level, x, y, z, by);
    }

    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let items: Vec<_> = level
            .get_tile_entity_mut(x, y, z)
            .and_then(|e| e.downcast_mut::<DispenserBlockEntity>())
            .map(|d| (0..d.get_container_size()).filter_map(|i| d.get_item(i).cloned()).collect())
            .unwrap_or_default();
        drop_container_items(level, |r| &mut r.dispenser_random, x, y, z, items);
        entity_tile_on_remove(self, level, x, y, z);
    }

    fn get_texture_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> Icon {
        if face == 1 || face == 0 {
            return TOP;
        }
        let lock_dir = level.get_data(x, y, z);
        if face != lock_dir { SIDE } else { FRONT }
    }

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 || face == 0 {
            TOP
        } else if face == 3 {
            FRONT
        } else {
            SIDE
        }
    }
}
