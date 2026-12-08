//! `world.level.tile.entity.MobSpawnerTileEntity`: a monster spawner, which spins and puts out up to four mobs every
//! 10-40 seconds while a player is within 16 blocks (Java: `MobSpawnerTileEntity`).

use super::{BlockEntity, BlockEntityBase, block_entity_load, block_entity_save};
use crate::entity::mob::mob_spawn_anim;
use crate::entity::{EntityClass, entity_io};
use crate::level::{Level, with_entity_query};
use pc_core::Aabb;
use pc_nbt::CompoundTag;
use std::any::Any;

/// See the module docs. The renderer (WP17) reads `entity_id`, `spin` and `o_spin`.
#[derive(Clone, Debug)]
pub struct MobSpawnerBlockEntity {
    pub base: BlockEntityBase,
    /// `spawnDelay`: ticks until the next spawn; -1 means pick one.
    pub spawn_delay: i32,
    /// `entityId`: the save id of the mob it makes.
    pub entity_id: String,
    /// `spin`: the turning mob's angle, in degrees.
    pub spin: f64,
    /// `oSpin`: the angle at the last tick.
    pub o_spin: f64,
}

impl Default for MobSpawnerBlockEntity {
    fn default() -> Self {
        Self::new()
    }
}

impl MobSpawnerBlockEntity {
    pub fn new() -> Self {
        MobSpawnerBlockEntity {
            base: BlockEntityBase::default(),
            spawn_delay: 20,
            entity_id: "Pig".to_owned(),
            spin: 0.0,
            o_spin: 0.0,
        }
    }

    pub fn get_entity_id(&self) -> &str {
        &self.entity_id
    }

    pub fn set_entity_id(&mut self, entity_id: impl Into<String>) {
        self.entity_id = entity_id.into();
    }

    /// `isNearPlayer`: a player within 16 blocks of the centre.
    pub fn is_near_player(&self, level: &Level) -> bool {
        let b = &self.base;
        level.get_nearest_player_xyz(b.x as f64 + 0.5, b.y as f64 + 0.5, b.z as f64 + 0.5, 16.0).is_some()
    }

    /// `delay`: 200-799 ticks to the next spawn.
    fn delay(&mut self, level: &mut Level) {
        self.spawn_delay = 200 + level.random.next_int_bounded(600);
    }
}

impl BlockEntity for MobSpawnerBlockEntity {
    fn base(&self) -> &BlockEntityBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut BlockEntityBase {
        &mut self.base
    }

    fn save_id(&self) -> &'static str {
        "MobSpawner"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn load(&mut self, tag: &CompoundTag) {
        block_entity_load(&mut self.base, tag);
        self.entity_id = tag.get_string("EntityId").to_owned();
        self.spawn_delay = tag.get_short("Delay") as i32;
    }

    fn save(&self, tag: &mut CompoundTag) {
        block_entity_save(self.save_id(), &self.base, tag);
        tag.put_string("EntityId", self.entity_id.clone());
        tag.put_short("Delay", self.spawn_delay as i16);
    }

    /// `tick`: with a player near, smoke and flame, a spin, and when the delay runs out up to four mobs placed at
    /// random within 4 blocks, unless six of the kind are close already.
    fn tick(&mut self, level: &mut Level) {
        self.o_spin = self.spin;
        if !self.is_near_player(level) {
            return;
        }
        let (bx, by, bz) = (self.base.x, self.base.y, self.base.z);
        // `this.x + nextFloat()` is a float sum.
        let x = (bx as f32 + level.random.next_float()) as f64;
        let y = (by as f32 + level.random.next_float()) as f64;
        let z = (bz as f32 + level.random.next_float()) as f64;
        level.add_particle("smoke", x, y, z, 0.0, 0.0, 0.0);
        level.add_particle("flame", x, y, z, 0.0, 0.0, 0.0);
        // `spin + 1000.0F / (spawnDelay + 200.0F)`: a float quotient added to the double.
        self.spin += (1000.0f32 / (self.spawn_delay as f32 + 200.0f32)) as f64;
        while self.spin > 360.0 {
            self.spin -= 360.0;
            self.o_spin -= 360.0;
        }
        if level.is_online {
            return;
        }
        if self.spawn_delay == -1 {
            self.delay(level);
        }
        if self.spawn_delay > 0 {
            self.spawn_delay -= 1;
            return;
        }
        let count = 4;
        for _ in 0..count {
            // Java cast the new entity to `Mob`; an id that names no mob made nothing here, where Java threw.
            let Some(mut mob) = entity_io::new_entity(&self.entity_id, level) else { return };
            if mob.as_mob().is_none() {
                return;
            }
            let area = Aabb::new(bx as f64, by as f64, bz as f64, (bx + 1) as f64, (by + 1) as f64, (bz + 1) as f64)
                .grow(8.0, 4.0, 8.0);
            let class = EntityClass::Kind(mob.kind());
            let near = with_entity_query(|ids| {
                level.get_entities_of_class_into(class, &area, ids);
                ids.len()
            });
            if near >= 6 {
                self.delay(level);
                return;
            }
            let xp = bx as f64 + (level.random.next_double() - level.random.next_double()) * 4.0;
            let yp = (by + level.random.next_int_bounded(3) - 1) as f64;
            let zp = bz as f64 + (level.random.next_double() - level.random.next_double()) * 4.0;
            let y_rot = level.random.next_float() * 360.0;
            mob.base_mut().move_to(xp, yp, zp, y_rot, 0.0);
            let can_spawn = mob.as_mob_mut().is_some_and(|m| m.can_spawn(level));
            if can_spawn {
                let id = mob.base().id;
                level.add_entity(mob);
                for _ in 0..20 {
                    let x = bx as f64 + 0.5 + (level.random.next_float() as f64 - 0.5) * 2.0;
                    let y = by as f64 + 0.5 + (level.random.next_float() as f64 - 0.5) * 2.0;
                    let z = bz as f64 + 0.5 + (level.random.next_float() as f64 - 0.5) * 2.0;
                    level.add_particle("smoke", x, y, z, 0.0, 0.0, 0.0);
                    level.add_particle("flame", x, y, z, 0.0, 0.0, 0.0);
                }
                level.with_entity(id, |e, level| {
                    if let Some(m) = e.as_mob_mut() {
                        mob_spawn_anim(m.mob_mut(), level);
                    }
                });
                self.delay(level);
            }
        }
    }
}
