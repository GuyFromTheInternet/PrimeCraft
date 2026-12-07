//! `world.entity.projectile.Arrow`: flies with gravity, hurts the first pickable entity in its way by 4 for its owner,
//! or sticks in a block for a minute. A player's arrow stuck in the ground can be picked up.

use crate::block::blocks;
use crate::entity::EntityKind;
use crate::entity::entity::{self, Entity, EntityBase, hurt_by, play_sound};
use crate::entity::mob::Mob;
use crate::entity::player::Player;
use crate::ids::item;
use crate::item::ItemStack;
use crate::level::Level;
use pc_core::java::atan2;
use pc_core::{EntityId, HitResult, Vec3, mth};
use pc_nbt::CompoundTag;
use std::f32::consts::PI;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Arrow {
    pub entity: EntityBase,
    pub x_tile: i32,
    pub y_tile: i32,
    pub z_tile: i32,
    pub last_tile: i32,
    pub last_data: i32,
    pub in_ground: bool,
    pub player_arrow: bool,
    pub shake_time: i32,
    /// `owner`: the mob that shot it.
    pub owner: Option<EntityId>,
    pub life: i32,
    pub flight_time: i32,
}

crate::entity_deref!(Arrow, entity, EntityBase);

/// `(float)(Math.atan2(a, b) * 180.0 / (float)Math.PI)`: an angle from a direction, in degrees.
pub(crate) fn degrees(a: f64, b: f64) -> f32 {
    (atan2(a, b) * 180.0 / PI as f64) as f32
}

impl Arrow {
    /// `new Arrow(level)`, for loading.
    pub fn new(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.set_size(0.5, 0.5);
        Arrow {
            entity,
            x_tile: -1,
            y_tile: -1,
            z_tile: -1,
            last_tile: 0,
            last_data: 0,
            in_ground: false,
            player_arrow: false,
            shake_time: 0,
            owner: None,
            life: 0,
            flight_time: 0,
        }
    }

    /// `new Arrow(level, x, y, z)`: still, at a place (the dispenser's).
    pub fn new_at(level: &Level, x: f64, y: f64, z: f64) -> Self {
        let mut a = Self::new(level);
        a.entity.set_pos(x, y, z);
        a.entity.height_offset = 0.0;
        a
    }

    /// `new Arrow(level, mob)`: shot from the mob's eyes the way it faces, at speed 1.5.
    pub fn new_shot(level: &Level, mob: &dyn Mob) -> Self {
        let mut a = Self::new(level);
        a.owner = Some(mob.base().id);
        a.player_arrow = mob.is_player();
        let m = mob.base();
        let b = &mut a.entity;
        b.move_to(m.x, m.y + mob.get_head_height() as f64, m.z, m.y_rot, m.x_rot);
        b.x -= (mth::cos(b.y_rot / 180.0 * PI) * 0.16) as f64;
        b.y -= 0.1f32 as f64;
        b.z -= (mth::sin(b.y_rot / 180.0 * PI) * 0.16) as f64;
        let (x, y, z) = (b.x, b.y, b.z);
        b.set_pos(x, y, z);
        b.height_offset = 0.0;
        b.xd = (-mth::sin(b.y_rot / 180.0 * PI) * mth::cos(b.x_rot / 180.0 * PI)) as f64;
        b.zd = (mth::cos(b.y_rot / 180.0 * PI) * mth::cos(b.x_rot / 180.0 * PI)) as f64;
        b.yd = (-mth::sin(b.x_rot / 180.0 * PI)) as f64;
        let (xd, yd, zd) = (b.xd, b.yd, b.zd);
        a.shoot(xd, yd, zd, 1.5, 1.0);
        a
    }

    /// `shoot(xd, yd, zd, pow, uncertainty)`: sets off in that direction at `pow`, a little off by chance.
    pub fn shoot(&mut self, xd: f64, yd: f64, zd: f64, pow: f32, uncertainty: f32) {
        let (mut xd, mut yd, mut zd) = (xd, yd, zd);
        let dist = mth::sqrt_f64(xd * xd + yd * yd + zd * zd) as f64;
        xd /= dist;
        yd /= dist;
        zd /= dist;
        let b = &mut self.entity;
        xd += b.random.next_gaussian() * 0.0075f32 as f64 * uncertainty as f64;
        yd += b.random.next_gaussian() * 0.0075f32 as f64 * uncertainty as f64;
        zd += b.random.next_gaussian() * 0.0075f32 as f64 * uncertainty as f64;
        xd *= pow as f64;
        yd *= pow as f64;
        zd *= pow as f64;
        b.xd = xd;
        b.yd = yd;
        b.zd = zd;
        let sd = mth::sqrt_f64(xd * xd + zd * zd);
        b.y_rot = degrees(xd, zd);
        b.y_rot_o = b.y_rot;
        b.x_rot = degrees(yd, sd as f64);
        b.x_rot_o = b.x_rot;
        self.life = 0;
    }
}

impl Entity for Arrow {
    crate::entity_common!(EntityKind::Arrow);

    fn lerp_motion(&mut self, xd: f64, yd: f64, zd: f64) {
        let b = &mut self.entity;
        b.xd = xd;
        b.yd = yd;
        b.zd = zd;
        if b.x_rot_o == 0.0 && b.y_rot_o == 0.0 {
            let sd = mth::sqrt_f64(xd * xd + zd * zd);
            b.y_rot = degrees(xd, zd);
            b.y_rot_o = b.y_rot;
            b.x_rot = degrees(yd, sd as f64);
            b.x_rot_o = b.x_rot;
            let (x, y, z, yr, xr) = (b.x, b.y, b.z, b.y_rot, b.x_rot);
            b.move_to(x, y, z, yr, xr);
            self.life = 0;
        }
    }

    fn tick(&mut self, level: &mut Level) {
        entity::entity_tick(self, level);
        {
            let b = &mut self.entity;
            if b.x_rot_o == 0.0 && b.y_rot_o == 0.0 {
                let sd = mth::sqrt_f64(b.xd * b.xd + b.zd * b.zd);
                b.y_rot = degrees(b.xd, b.zd);
                b.y_rot_o = b.y_rot;
                b.x_rot = degrees(b.yd, sd as f64);
                b.x_rot_o = b.x_rot;
            }
        }
        let t = level.get_tile(self.x_tile, self.y_tile, self.z_tile);
        if t > 0 {
            let aabb = blocks().block(t).get_aabb(level, self.x_tile, self.y_tile, self.z_tile);
            if aabb.is_some_and(|bb| bb.contains(Vec3::new(self.x, self.y, self.z))) {
                self.in_ground = true;
            }
        }
        if self.shake_time > 0 {
            self.shake_time -= 1;
        }

        if self.in_ground {
            let t = level.get_tile(self.x_tile, self.y_tile, self.z_tile);
            let data = level.get_data(self.x_tile, self.y_tile, self.z_tile);
            if t == self.last_tile && data == self.last_data {
                self.life += 1;
                if self.life == 1200 {
                    self.remove(level);
                }
            } else {
                self.in_ground = false;
                let b = &mut self.entity;
                b.xd *= (b.random.next_float() * 0.2) as f64;
                b.yd *= (b.random.next_float() * 0.2) as f64;
                b.zd *= (b.random.next_float() * 0.2) as f64;
                self.life = 0;
                self.flight_time = 0;
            }
            return;
        }

        self.flight_time += 1;
        let b = &self.entity;
        let from = Vec3::new(b.x, b.y, b.z);
        let mut to = Vec3::new(b.x + b.xd, b.y + b.yd, b.z + b.zd);
        let mut res = level.clip(from, to, false, true);
        let l = Vec3::new(b.x, b.y, b.z);
        to = Vec3::new(b.x + b.xd, b.y + b.yd, b.z + b.zd);
        if let Some(r) = &res {
            to = r.pos();
        }

        let search = b.bb.expand(b.xd, b.yd, b.zd).grow(1.0, 1.0, 1.0);
        let hit_entity = crate::level::with_entity_query(|objects| {
            level.get_entities_into(Some(b.id), &search, objects);
            let mut hit = None;
            let mut nearest = 0.0;
            for &id in objects.iter() {
                let Some(e) = level.entities.get(id) else { continue };
                if e.is_pickable() && (Some(id) != self.owner || self.flight_time >= 5) {
                    let rr = 0.3f32 as f64;
                    if let Some(p) = e.base().bb.grow(rr, rr, rr).clip(l, to) {
                        let dist = l.distance_to(p.pos());
                        if dist < nearest || nearest == 0.0 {
                            hit = Some(id);
                            nearest = dist;
                        }
                    }
                }
            }
            hit
        });
        if let Some(id) = hit_entity {
            let pos = level.entities.get(id).map_or(l, |e| Vec3::new(e.base().x, e.base().y, e.base().z));
            res = Some(HitResult::Entity { entity: id, pos });
        }

        match res {
            Some(HitResult::Entity { entity: target, .. }) => {
                if hurt_by(level, target, self.owner, 4) {
                    let pitch = 1.2 / (self.random.next_float() * 0.2 + 0.9);
                    play_sound(level, self, "random.drr", 1.0, pitch);
                    self.remove(level);
                } else {
                    let b = &mut self.entity;
                    b.xd *= -0.1f32 as f64;
                    b.yd *= -0.1f32 as f64;
                    b.zd *= -0.1f32 as f64;
                    b.y_rot += 180.0;
                    b.y_rot_o += 180.0;
                    self.flight_time = 0;
                }
            }
            Some(HitResult::Tile { x, y, z, pos, .. }) => {
                self.x_tile = x;
                self.y_tile = y;
                self.z_tile = z;
                self.last_tile = level.get_tile(x, y, z);
                self.last_data = level.get_data(x, y, z);
                let b = &mut self.entity;
                b.xd = (pos.x - b.x) as f32 as f64;
                b.yd = (pos.y - b.y) as f32 as f64;
                b.zd = (pos.z - b.z) as f32 as f64;
                let dd = mth::sqrt_f64(b.xd * b.xd + b.yd * b.yd + b.zd * b.zd) as f64;
                b.x -= b.xd / dd * 0.05f32 as f64;
                b.y -= b.yd / dd * 0.05f32 as f64;
                b.z -= b.zd / dd * 0.05f32 as f64;
                let pitch = 1.2 / (b.random.next_float() * 0.2 + 0.9);
                play_sound(level, b, "random.drr", 1.0, pitch);
                self.in_ground = true;
                self.shake_time = 7;
            }
            None => {}
        }

        let b = &mut self.entity;
        b.x += b.xd;
        b.y += b.yd;
        b.z += b.zd;
        let sd = mth::sqrt_f64(b.xd * b.xd + b.zd * b.zd);
        b.y_rot = degrees(b.xd, b.zd);
        b.x_rot = degrees(b.yd, sd as f64);
        rotate_toward_old(b);
        let mut inertia = 0.99f32;
        let gravity = 0.03f32;
        if self.is_was_in_water(level) {
            let b = &self.entity;
            for _ in 0..4 {
                let s = 0.25f32 as f64;
                level.add_particle("bubble", b.x - b.xd * s, b.y - b.yd * s, b.z - b.zd * s, b.xd, b.yd, b.zd);
            }
            inertia = 0.8;
        }
        let b = &mut self.entity;
        b.xd *= inertia as f64;
        b.yd *= inertia as f64;
        b.zd *= inertia as f64;
        b.yd -= gravity as f64;
        let (x, y, z) = (b.x, b.y, b.z);
        b.set_pos(x, y, z);
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        tag.put_short("xTile", self.x_tile as i16);
        tag.put_short("yTile", self.y_tile as i16);
        tag.put_short("zTile", self.z_tile as i16);
        tag.put_byte("inTile", self.last_tile as i8);
        tag.put_byte("inData", self.last_data as i8);
        tag.put_byte("shake", self.shake_time as i8);
        tag.put_byte("inGround", if self.in_ground { 1 } else { 0 });
        tag.put_boolean("player", self.player_arrow);
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        self.x_tile = tag.get_short("xTile") as i32;
        self.y_tile = tag.get_short("yTile") as i32;
        self.z_tile = tag.get_short("zTile") as i32;
        self.last_tile = tag.get_byte("inTile") as i32 & 255;
        self.last_data = tag.get_byte("inData") as i32 & 255;
        self.shake_time = tag.get_byte("shake") as i32 & 255;
        self.in_ground = tag.get_byte("inGround") == 1;
        self.player_arrow = tag.get_boolean("player");
    }

    /// A player's arrow stuck in the ground and done shaking goes back into their inventory.
    fn player_touch(&mut self, level: &mut Level, player: &mut dyn Player) {
        if level.is_online {
            return;
        }
        if self.in_ground
            && self.player_arrow
            && self.shake_time <= 0
            && player.player_mut().inventory.add(&mut ItemStack::new(item::ARROW, 1, 0))
        {
            let pitch = ((self.random.next_float() - self.random.next_float()) * 0.7 + 1.0) * 2.0;
            play_sound(level, self, "random.pop", 0.2, pitch);
            player.take(level, self.id, 1);
            self.remove(level);
        }
    }
}

/// Turns the old rotation within 180 degrees of the new, then moves the new a fifth of the way from the old: how
/// projectiles ease their facing in flight.
pub(crate) fn rotate_toward_old(b: &mut EntityBase) {
    while b.x_rot - b.x_rot_o < -180.0 {
        b.x_rot_o -= 360.0;
    }
    while b.x_rot - b.x_rot_o >= 180.0 {
        b.x_rot_o += 360.0;
    }
    while b.y_rot - b.y_rot_o < -180.0 {
        b.y_rot_o -= 360.0;
    }
    while b.y_rot - b.y_rot_o >= 180.0 {
        b.y_rot_o += 360.0;
    }
    b.x_rot = b.x_rot_o + (b.x_rot - b.x_rot_o) * 0.2;
    b.y_rot = b.y_rot_o + (b.y_rot - b.y_rot_o) * 0.2;
}
