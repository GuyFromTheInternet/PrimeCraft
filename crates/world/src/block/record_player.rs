//! `world.level.tile.RecordPlayerTile`: the jukebox. A record goes in from the record item (WP06 calls
//! [`RecordPlayerBlock::set_recording`]) and comes out on a right click or when the jukebox goes.

use super::entity::{entity_tile_methods, entity_tile_on_remove, entity_tile_props};
use super::{Block, BlockProps, Icon, tile_spawn_resources_odds};
use crate::block_entity::RecordPlayerBlockEntity;
use crate::entity::Entity;
use crate::entity::item::ItemEntity;
use crate::item::ItemStack;
use crate::level::Level;
use crate::material;

pub struct RecordPlayerBlock {
    props: BlockProps,
}

impl RecordPlayerBlock {
    pub fn new(id: i32) -> Self {
        RecordPlayerBlock { props: entity_tile_props(id, &material::WOOD, true) }
    }

    /// `setRecording`: puts the record in and marks the jukebox full (data 1).
    pub fn set_recording(&self, level: &mut Level, x: i32, y: i32, z: i32, record: i32) {
        if level.is_online {
            return;
        }
        let Some(rte) = level.get_tile_entity_mut(x, y, z).and_then(|e| e.downcast_mut::<RecordPlayerBlockEntity>())
        else {
            return;
        };
        rte.record = record;
        level.tile_entity_changed_at(x, y, z);
        level.set_data(x, y, z, 1);
    }

    /// `dropRecording`: stops the music and throws the record out of the top.
    pub fn drop_recording(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.is_online {
            return;
        }
        let Some(rte) = level.get_tile_entity_mut(x, y, z).and_then(|e| e.downcast_mut::<RecordPlayerBlockEntity>())
        else {
            return;
        };
        let data = rte.record;
        if data == 0 {
            return;
        }
        level.level_event(None, 1005, x, y, z, 0);
        // Java passed a null name: no music.
        level.play_streaming_music("", x, y, z);
        if let Some(rte) = level.get_tile_entity_mut(x, y, z).and_then(|e| e.downcast_mut::<RecordPlayerBlockEntity>())
        {
            rte.record = 0;
        }
        level.tile_entity_changed_at(x, y, z);
        level.set_data(x, y, z, 0);
        let type_ = data;
        let s = 0.7f32;
        let xo = (level.random.next_float() * s) as f64 + (1.0f32 - s) as f64 * 0.5;
        let yo = (level.random.next_float() * s) as f64 + (1.0f32 - s) as f64 * 0.2 + 0.6;
        let zo = (level.random.next_float() * s) as f64 + (1.0f32 - s) as f64 * 0.5;
        let mut item = ItemEntity::new(level, x as f64 + xo, y as f64 + yo, z as f64 + zo, ItemStack::new(type_, 1, 0));
        item.throw_time = 10;
        level.add_entity(Box::new(item));
    }
}

impl Block for RecordPlayerBlock {
    block_props!();
    entity_tile_methods!("RecordPlayer", keep_on_remove);

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 { Icon::new("jukebox_top") } else { Icon::new("jukebox_side") }
    }

    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, _player: &mut dyn Entity) -> bool {
        if level.get_data(x, y, z) == 0 {
            return false;
        }
        self.drop_recording(level, x, y, z);
        true
    }

    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        self.drop_recording(level, x, y, z);
        entity_tile_on_remove(self, level, x, y, z);
    }

    fn spawn_resources_odds(&self, level: &mut Level, x: i32, y: i32, z: i32, data: i32, odds: f32) {
        if !level.is_online {
            tile_spawn_resources_odds(self, level, x, y, z, data, odds);
        }
    }
}
