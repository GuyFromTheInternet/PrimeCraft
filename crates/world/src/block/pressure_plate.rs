//! `world.level.tile.PressurePlateTile`: the stone and wooden pressure plates, pressed (data 1) while an entity of
//! the kind they sense is on them, checked again every 20 ticks.

use super::{Block, BlockProps, shape};
use crate::level::LevelSource;
use crate::material::Material;
use pc_core::Aabb;
use crate::entity::{Entity, EntityClass};
use crate::level::{Level, with_entity_query};

/// `PressurePlateTile.Sensitivity`: what presses the plate.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Sensitivity {
    Everything,
    Mobs,
    Players,
}

pub struct PressurePlateBlock {
    props: BlockProps,
    sensitivity: Sensitivity,
}

impl PressurePlateBlock {
    pub fn new(id: i32, sensitivity: Sensitivity, material: &'static Material) -> Self {
        let o = 0.0625f32;
        PressurePlateBlock {
            props: BlockProps::new(id, material, false).set_ticking(true).set_shape(
                o,
                0.0,
                o,
                1.0 - o,
                0.03125,
                1.0 - o,
            ),
            sensitivity,
        }
    }

    pub fn sensitivity(&self) -> Sensitivity {
        self.sensitivity
    }

    /// `checkPressed`: whether an entity the plate senses is on it, and the switch if that changed. Java found every
    /// entity in the box; the entity whose step calls this is out of the level's arena while it moves
    /// (`acting`), so it is checked by itself.
    fn check_pressed(&self, level: &mut Level, x: i32, y: i32, z: i32, acting: Option<&dyn Entity>) {
        let was_pressed = level.get_data(x, y, z) == 1;
        let b = 0.125f32;
        // `x + b` is a float sum.
        let bb = Aabb::new(
            (x as f32 + b) as f64,
            y as f64,
            (z as f32 + b) as f64,
            ((x + 1) as f32 - b) as f64,
            y as f64 + 0.25,
            ((z + 1) as f32 - b) as f64,
        );
        let class = match self.sensitivity {
            Sensitivity::Everything => EntityClass::Entity,
            Sensitivity::Mobs => EntityClass::Mob,
            Sensitivity::Players => EntityClass::Player,
        };
        let found = with_entity_query(|ids| {
            match self.sensitivity {
                Sensitivity::Everything => level.get_entities_into(None, &bb, ids),
                _ => level.get_entities_of_class_into(class, &bb, ids),
            }
            !ids.is_empty()
        });
        let acting_on = acting.is_some_and(|e| class.matches(e.kind()) && e.base().bb.intersects(&bb));
        let should_be_pressed = found || acting_on;
        if should_be_pressed && !was_pressed {
            level.set_data(x, y, z, 1);
            level.update_neighbors_at(x, y, z, self.props.id);
            level.update_neighbors_at(x, y - 1, z, self.props.id);
            level.set_tiles_dirty(x, y, z, x, y, z);
            level.play_sound(x as f64 + 0.5, y as f64 + 0.1, z as f64 + 0.5, "random.click", 0.3, 0.6);
        }
        if !should_be_pressed && was_pressed {
            level.set_data(x, y, z, 0);
            level.update_neighbors_at(x, y, z, self.props.id);
            level.update_neighbors_at(x, y - 1, z, self.props.id);
            level.set_tiles_dirty(x, y, z, x, y, z);
            level.play_sound(x as f64 + 0.5, y as f64 + 0.1, z as f64 + 0.5, "random.click", 0.3, 0.5);
        }
        if should_be_pressed {
            level.add_to_tick_next_tick(x, y, z, self.props.id, self.get_tick_delay());
        }
    }
}

impl Block for PressurePlateBlock {
    block_props!();

    fn may_place(&self, level: &Level, x: i32, y: i32, z: i32) -> bool {
        level.is_solid_tile(x, y - 1, z)
    }

    /// Java's `onPlace` did nothing.
    fn on_place(&self, _level: &mut Level, _x: i32, _y: i32, _z: i32) {}

    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if !level.is_solid_tile(x, y - 1, z) {
            let data = level.get_data(x, y, z);
            self.spawn_resources(level, x, y, z, data);
            level.set_tile(x, y, z, 0);
        }
    }

    fn tick(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if !level.is_online && level.get_data(x, y, z) != 0 {
            self.check_pressed(level, x, y, z, None);
        }
    }

    fn entity_inside(&self, level: &mut Level, x: i32, y: i32, z: i32, entity: &mut dyn Entity) {
        if !level.is_online && level.get_data(x, y, z) != 1 {
            self.check_pressed(level, x, y, z, Some(&*entity));
        }
    }

    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if level.get_data(x, y, z) > 0 {
            level.update_neighbors_at(x, y, z, self.props.id);
            level.update_neighbors_at(x, y - 1, z, self.props.id);
        }
    }

    fn get_signal(&self, level: &Level, x: i32, y: i32, z: i32, _dir: i32) -> bool {
        level.get_data(x, y, z) > 0
    }

    /// Pressed, it powers the block under it.
    fn get_direct_signal(&self, level: &Level, x: i32, y: i32, z: i32, dir: i32) -> bool {
        if level.get_data(x, y, z) == 0 { false } else { dir == 1 }
    }

    fn get_tick_delay(&self) -> i32 {
        20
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

    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let pressed = level.get_data(x, y, z) == 1;
        let o = 0.0625f32;
        if pressed { shape(o, 0.0, o, 1.0 - o, 0.03125, 1.0 - o) } else { shape(o, 0.0, o, 1.0 - o, 0.0625, 1.0 - o) }
    }

    fn is_signal_source(&self) -> bool {
        true
    }

    fn get_default_shape(&self) -> Aabb {
        let x = 0.5f32;
        let y = 0.125f32;
        let z = 0.5f32;
        shape(0.5 - x, 0.5 - y, 0.5 - z, 0.5 + x, 0.5 + y, 0.5 + z)
    }

    fn get_piston_reaction(&self) -> i32 {
        1
    }
}
