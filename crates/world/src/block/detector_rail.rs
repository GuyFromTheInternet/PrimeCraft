//! `world.level.tile.DetectorRailTile`: the detector rail, a straight rail that powers (data bit 8) while a minecart
//! is on it, checked again every 20 ticks.

use super::rail::{rail_get_texture_data, rail_methods, rail_props, rail_shape_methods};
use super::{Block, BlockProps, Icon};
use crate::entity::{Entity, EntityClass, EntityKind};
use crate::level::{Level, with_entity_query};
use pc_core::Aabb;

pub struct DetectorRailBlock {
    props: BlockProps,
}

impl DetectorRailBlock {
    pub fn new(id: i32) -> Self {
        DetectorRailBlock { props: rail_props(id).set_ticking(true) }
    }
}

impl DetectorRailBlock {
    fn straight_only(&self) -> bool {
        true
    }

    /// `checkPressed`: whether a minecart is on it, and the switch if that changed. The minecart whose move calls
    /// this is out of the level's arena (`acting`), so it is checked by itself.
    fn check_pressed(&self, level: &mut Level, x: i32, y: i32, z: i32, data: i32, acting: Option<&dyn Entity>) {
        let was_pressed = (data & 8) != 0;
        let b = 0.125f32;
        let bb = Aabb::new(
            (x as f32 + b) as f64,
            y as f64,
            (z as f32 + b) as f64,
            ((x + 1) as f32 - b) as f64,
            y as f64 + 0.25,
            ((z + 1) as f32 - b) as f64,
        );
        let class = EntityClass::Kind(EntityKind::Minecart);
        let found = with_entity_query(|ids| {
            level.get_entities_of_class_into(class, &bb, ids);
            !ids.is_empty()
        });
        let should_be_pressed =
            found || acting.is_some_and(|e| class.matches(e.kind()) && e.base().bb.intersects(&bb));
        if should_be_pressed && !was_pressed {
            level.set_data(x, y, z, data | 8);
            level.update_neighbors_at(x, y, z, self.props.id);
            level.update_neighbors_at(x, y - 1, z, self.props.id);
            level.set_tiles_dirty(x, y, z, x, y, z);
        }
        if !should_be_pressed && was_pressed {
            level.set_data(x, y, z, data & 7);
            level.update_neighbors_at(x, y, z, self.props.id);
            level.update_neighbors_at(x, y - 1, z, self.props.id);
            level.set_tiles_dirty(x, y, z, x, y, z);
        }
        if should_be_pressed {
            level.add_to_tick_next_tick(x, y, z, self.props.id, self.get_tick_delay());
        }
    }
}

impl Block for DetectorRailBlock {
    block_props!();
    rail_shape_methods!();
    rail_methods!();

    fn entity_inside(&self, level: &mut Level, x: i32, y: i32, z: i32, entity: &mut dyn Entity) {
        if !level.is_online {
            let data = level.get_data(x, y, z);
            if (data & 8) == 0 {
                self.check_pressed(level, x, y, z, data, Some(&*entity));
            }
        }
    }

    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if !level.is_online {
            let data = level.get_data(x, y, z);
            if (data & 8) != 0 {
                self.check_pressed(level, x, y, z, data, None);
            }
        }
    }

    fn get_signal(&self, level: &Level, x: i32, y: i32, z: i32, _dir: i32) -> bool {
        (level.get_data(x, y, z) & 8) != 0
    }

    /// On, it powers the block under it.
    fn get_direct_signal(&self, level: &Level, x: i32, y: i32, z: i32, dir: i32) -> bool {
        if (level.get_data(x, y, z) & 8) == 0 { false } else { dir == 1 }
    }

    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        rail_get_texture_data(&self.props, true, data)
    }

    fn get_tick_delay(&self) -> i32 {
        20
    }

    fn is_signal_source(&self) -> bool {
        true
    }
}
