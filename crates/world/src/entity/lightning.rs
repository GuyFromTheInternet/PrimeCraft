//! `world.entity.Lightning`: a bolt. It sets fire where it strikes (on normal difficulty and harder), thunders, and
//! strikes the entities near it for a few flashes. PrimeCraft adds `is_flashing`, for drawing.

use crate::block::blocks;
use crate::entity::EntityKind;
use crate::entity::entity::{Entity, EntityBase};
use crate::ids::block as tile;
use crate::level::Level;
use pc_core::{Aabb, mth};
use pc_nbt::CompoundTag;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Lightning {
    pub entity: EntityBase,
    pub life: i32,
    /// The seed of the bolt's drawn shape.
    pub shape_seed: i64,
    pub flashes_left: i32,
}

crate::entity_deref!(Lightning, entity, EntityBase);

/// Sets fire to an empty block where fire may go.
fn ignite(level: &mut Level, x: i32, y: i32, z: i32) {
    if level.get_tile(x, y, z) == 0 && blocks().block(tile::FIRE).may_place(level, x, y, z) {
        level.set_tile(x, y, z, tile::FIRE);
    }
}

impl Lightning {
    /// `new Lightning(level, x, y, z)`: strikes there, setting fires around on normal difficulty and harder.
    pub fn new(level: &mut Level, x: f64, y: f64, z: f64) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.move_to(x, y, z, 0.0, 0.0);
        let shape_seed = entity.random.next_long();
        let flashes_left = entity.random.next_int_bounded(3) + 1;
        if level.difficulty >= 2 && level.has_chunks_at_r(mth::floor_f64(x), mth::floor_f64(y), mth::floor_f64(z), 10) {
            ignite(level, mth::floor_f64(x), mth::floor_f64(y), mth::floor_f64(z));
            for _ in 0..4 {
                let xx = mth::floor_f64(x) + entity.random.next_int_bounded(3) - 1;
                let yy = mth::floor_f64(y) + entity.random.next_int_bounded(3) - 1;
                let zz = mth::floor_f64(z) + entity.random.next_int_bounded(3) - 1;
                ignite(level, xx, yy, zz);
            }
        }
        Lightning { entity, life: 2, shape_seed, flashes_left }
    }

    /// Whether the bolt is striking now; between its flashes it is gone for a moment.
    pub fn is_flashing(&self) -> bool {
        self.life >= 0
    }
}

impl Entity for Lightning {
    crate::entity_common!(EntityKind::Lightning);

    fn tick(&mut self, level: &mut Level) {
        crate::entity::entity::entity_tick(self, level);
        let b = &mut self.entity;
        if self.life == 2 {
            let pitch = 0.8 + b.random.next_float() * 0.2;
            level.play_sound(b.x, b.y, b.z, "ambient.weather.thunder", 10000.0, pitch);
            let pitch = 0.5 + b.random.next_float() * 0.2;
            level.play_sound(b.x, b.y, b.z, "random.explode", 2.0, pitch);
        }
        self.life -= 1;
        if self.life < 0 {
            if self.flashes_left == 0 {
                self.remove(level);
            } else if self.life < -self.entity.random.next_int_bounded(10) {
                self.flashes_left -= 1;
                self.life = 1;
                self.shape_seed = self.entity.random.next_long();
                let (x, y, z) = (mth::floor_f64(self.x), mth::floor_f64(self.y), mth::floor_f64(self.z));
                if level.has_chunks_at_r(x, y, z, 10) {
                    ignite(level, x, y, z);
                }
            }
        }
        if self.life >= 0 {
            let r = 3.0;
            let (x, y, z) = (self.x, self.y, self.z);
            let bb = Aabb::new(x - r, y - r, z - r, x + r, y + 6.0 + r, z + r);
            let me = self.id;
            crate::level::with_entity_query(|list| {
                level.get_entities_into(Some(me), &bb, list);
                for &id in list.iter() {
                    level.with_entity(id, |e, level| e.lightning_hit(level));
                }
            });
            level.lightning_flash = 2;
        }
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        let _ = tag;
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        let _ = tag;
    }
}
