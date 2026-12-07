//! `world.entity.monster.Slime`: hops toward the nearest player and splits in four when a big one dies. Data 16 is its
//! size (1, 2 or 4). It spawns only below y 16 in one chunk of ten (the "slime chunks").

use crate::chunk::level_chunk::chunk_random;
use crate::entity::entity::{Source, play_sound};
use crate::entity::mob::{self, MobBase, mob_can_see};
use crate::entity::player::Player;
use crate::entity::{Entity, EntityBase, EntityKind, Mob};
use crate::ids::item;
use crate::level::Level;
use pc_core::mth;
use pc_nbt::CompoundTag;
use std::f32::consts::PI;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Slime {
    pub mob: MobBase,
    pub squish: f32,
    pub o_squish: f32,
    pub jump_delay: i32,
}

crate::entity_deref!(Slime, mob, MobBase);

impl Slime {
    /// `new Slime(level)`: size 1, 2 or 4 from its own random.
    pub fn new(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.entity_data.define_byte(16, 1);
        let mut mob = MobBase::new(entity);
        mob.texture_name = "/mob/slime.png";
        let size = 1 << mob.random.next_int_bounded(3);
        mob.height_offset = 0.0;
        let jump_delay = mob.random.next_int_bounded(20) + 10;
        let mut slime = Slime { mob, squish: 0.0, o_squish: 0.0, jump_delay };
        slime.set_slime_size(size);
        slime
    }

    /// `setSize(int)`: its data, box (0.6 per size), health (size squared) and place.
    pub fn set_slime_size(&mut self, size: i32) {
        self.entity_data.set_byte(16, size as i8);
        self.mob.entity.set_size(0.6 * size as f32, 0.6 * size as f32);
        self.health = size * size;
        let (x, y, z) = (self.x, self.y, self.z);
        self.mob.entity.set_pos(x, y, z);
    }

    /// `getSize`.
    pub fn get_slime_size(&self) -> i32 {
        self.entity_data.get_byte(16) as i32
    }
}

impl Entity for Slime {
    crate::entity_common!(EntityKind::Slime);
    crate::entity_as_mob!();

    fn tick(&mut self, level: &mut Level) {
        self.o_squish = self.squish;
        let was_on_ground = self.on_ground;
        mob::mob_tick(self, level);
        if self.on_ground && !was_on_ground {
            let size = self.get_slime_size();
            for _ in 0..size * 8 {
                let dir = self.random.next_float() * PI * 2.0;
                let d = self.random.next_float() * 0.5 + 0.5;
                let xd = mth::sin(dir) * size as f32 * 0.5 * d;
                let zd = mth::cos(dir) * size as f32 * 0.5 * d;
                let (x, y0, z) = (self.x, self.bb.y0, self.z);
                level.add_particle("slime", x + xd as f64, y0, z + zd as f64, 0.0, 0.0, 0.0);
            }
            if size > 2 {
                let pitch = ((self.random.next_float() - self.random.next_float()) * 0.2 + 1.0) / 0.8;
                play_sound(level, self, "mob.slime", self.get_sound_volume(), pitch);
            }
            self.squish = -0.5;
        }
        self.squish *= 0.6;
    }

    /// A big slime that died splits into four of half its size.
    fn remove(&mut self, level: &mut Level) {
        let size = self.get_slime_size();
        if !level.is_online && size > 1 && self.health == 0 {
            for i in 0..4 {
                let xd = ((i % 2) as f32 - 0.5) * size as f32 / 4.0;
                let zd = ((i / 2) as f32 - 0.5) * size as f32 / 4.0;
                let mut slime = Slime::new(level);
                slime.set_slime_size(size / 2);
                let y_rot = self.random.next_float() * 360.0;
                slime.mob.entity.move_to(self.x + xd as f64, self.y + 0.5, self.z + zd as f64, y_rot, 0.0);
                level.add_entity(Box::new(slime));
            }
        }
        self.removed = true;
    }

    /// A slime bigger than the smallest hurts a player it touches and can see, by its size.
    fn player_touch(&mut self, level: &mut Level, player: &mut dyn Player) {
        let dmg = self.get_slime_size();
        if dmg > 1
            && mob_can_see(self, level, player.as_entity())
            && (self.distance_to(player.base()) as f64) < 0.6 * dmg as f64
            && player.hurt(level, Source::Entity(self), dmg)
        {
            let pitch = (self.random.next_float() - self.random.next_float()) * 0.2 + 1.0;
            play_sound(level, self, "mob.slimeattack", 1.0, pitch);
        }
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        mob::mob_add_additional_save_data(self, tag);
        tag.put_int("Size", self.get_slime_size() - 1);
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        mob::mob_read_additional_save_data(self, tag);
        self.set_slime_size(tag.get_int("Size") + 1);
    }
}

impl Mob for Slime {
    crate::mob_common!();

    /// Hops: toward the nearest player within 16 blocks, faster when it has one.
    fn update_ai(&mut self, level: &mut Level) {
        mob::mob_check_despawn(self, level);
        let player = level.get_nearest_player(self, 16.0);
        if let Some(player) = player {
            mob::mob_look_at(self, level, player, 10.0, 20.0);
        }
        let hop = self.on_ground && {
            self.jump_delay -= 1;
            self.jump_delay < 0
        };
        if hop {
            self.jump_delay = self.random.next_int_bounded(20) + 10;
            if player.is_some() {
                self.jump_delay /= 3;
            }
            self.jumping = true;
            if self.get_slime_size() > 1 {
                let pitch = ((self.random.next_float() - self.random.next_float()) * 0.2 + 1.0) * 0.8;
                play_sound(level, self, "mob.slime", self.get_sound_volume(), pitch);
            }
            self.squish = 1.0;
            self.xxa = 1.0 - self.random.next_float() * 2.0;
            self.yya = self.get_slime_size() as f32;
        } else {
            self.jumping = false;
            if self.on_ground {
                self.xxa = 0.0;
                self.yya = 0.0;
            }
        }
    }

    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("mob.slime")
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        Some("mob.slime")
    }

    fn get_death_loot(&self) -> i32 {
        if self.get_slime_size() == 1 { item::SLIME_BALL } else { 0 }
    }

    /// One in ten tries, in one chunk of ten (by the chunk's random), below y 16; big ones not on peaceful.
    fn can_spawn(&mut self, level: &mut Level) -> bool {
        let cx = mth::floor_f64(self.x) >> 4;
        let cz = mth::floor_f64(self.z) >> 4;
        (self.get_slime_size() == 1 || level.difficulty > 0)
            && self.random.next_int_bounded(10) == 0
            && chunk_random(level.get_seed(), cx, cz, 987234911).next_int_bounded(10) == 0
            && self.y < 16.0
    }

    fn get_sound_volume(&self) -> f32 {
        0.6
    }
}
