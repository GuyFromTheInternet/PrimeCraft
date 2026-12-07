//! `world.entity.projectile.FishingHook`: the float a fishing rod casts. It flies like a snowball, bobs in water, and
//! now and then a fish nibbles. Reeling in pulls a hooked entity, lands a fish during a nibble, or does nothing.

use crate::entity::EntityKind;
use crate::entity::entity::{self, Entity, EntityBase, hurt_by, play_sound};
use crate::entity::item::item_entity::ItemEntity;
use crate::entity::player::{Player, PlayerStat};
use crate::entity::projectile::arrow::{degrees, rotate_toward_old};
use crate::entity::projectile::snowball::nearest_pickable;
use crate::ids::item;
use crate::item::ItemStack;
use crate::level::Level;
use crate::material;
use pc_core::{Aabb, EntityId, HitResult, Vec3, mth};
use pc_nbt::CompoundTag;
use std::f32::consts::PI;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct FishingHook {
    pub entity: EntityBase,
    pub x_tile: i32,
    pub y_tile: i32,
    pub z_tile: i32,
    pub last_tile: i32,
    pub in_ground: bool,
    pub shake_time: i32,
    /// The player fishing. Java's hook always had one where it ticked offline.
    pub owner: Option<EntityId>,
    pub life: i32,
    pub flight_time: i32,
    /// Ticks a fish keeps nibbling.
    pub nibble: i32,
    pub hooked_in: Option<EntityId>,
    pub l_steps: i32,
    pub lx: f64,
    pub ly: f64,
    pub lz: f64,
    pub lyr: f64,
    pub lxr: f64,
    pub lxd: f64,
    pub lyd: f64,
    pub lzd: f64,
}

crate::entity_deref!(FishingHook, entity, EntityBase);

impl FishingHook {
    /// `new FishingHook(level)`: a hook the server sent, with no owner here.
    pub fn new(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.set_size(0.25, 0.25);
        entity.always_visible = true;
        FishingHook {
            entity,
            x_tile: -1,
            y_tile: -1,
            z_tile: -1,
            last_tile: 0,
            in_ground: false,
            shake_time: 0,
            owner: None,
            life: 0,
            flight_time: 0,
            nibble: 0,
            hooked_in: None,
            l_steps: 0,
            lx: 0.0,
            ly: 0.0,
            lz: 0.0,
            lyr: 0.0,
            lxr: 0.0,
            lxd: 0.0,
            lyd: 0.0,
            lzd: 0.0,
        }
    }

    /// `new FishingHook(level, x, y, z)`.
    pub fn new_at(level: &Level, x: f64, y: f64, z: f64) -> Self {
        let mut h = Self::new(level);
        h.entity.set_pos(x, y, z);
        h
    }

    /// `new FishingHook(level, owner)`: cast from the player's eyes the way they face. The player's `fishing` is set
    /// to it.
    pub fn new_cast(level: &Level, owner: &mut dyn Player) -> Self {
        let mut h = Self::new(level);
        h.owner = Some(owner.base().id);
        owner.player_mut().fishing = Some(h.id);
        let o = owner.base();
        let b = &mut h.entity;
        b.move_to(o.x, o.y + 1.62 - o.height_offset as f64, o.z, o.y_rot, o.x_rot);
        b.x -= (mth::cos(b.y_rot / 180.0 * PI) * 0.16) as f64;
        b.y -= 0.1f32 as f64;
        b.z -= (mth::sin(b.y_rot / 180.0 * PI) * 0.16) as f64;
        let (x, y, z) = (b.x, b.y, b.z);
        b.set_pos(x, y, z);
        b.height_offset = 0.0;
        let pow = 0.4f32;
        b.xd = (-mth::sin(b.y_rot / 180.0 * PI) * mth::cos(b.x_rot / 180.0 * PI) * pow) as f64;
        b.zd = (mth::cos(b.y_rot / 180.0 * PI) * mth::cos(b.x_rot / 180.0 * PI) * pow) as f64;
        b.yd = (-mth::sin(b.x_rot / 180.0 * PI) * pow) as f64;
        let (xd, yd, zd) = (b.xd, b.yd, b.zd);
        h.shoot(xd, yd, zd, 1.5, 1.0);
        h
    }

    /// `shoot(xd, yd, zd, pow, uncertainty)`: as the arrow's.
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

    /// `retrieve()`: reeling in. Pulls a hooked entity toward `owner` (3 damage to the rod), lands a fish during a
    /// nibble (1), or comes out of the ground (2). The hook is removed. `owner` is the player fishing, passed in
    /// because it is the one acting.
    pub fn retrieve(&mut self, level: &mut Level, owner: &mut dyn Player) -> i32 {
        let mut dmg = 0;
        let o = owner.base();
        let (ox, oy, oz) = (o.x, o.y, o.z);
        if let Some(hooked) = self.hooked_in {
            let xa = ox - self.x;
            let ya = oy - self.y;
            let za = oz - self.z;
            let dist = mth::sqrt_f64(xa * xa + ya * ya + za * za) as f64;
            let speed = 0.1;
            if let Some(e) = level.entities.get_mut(hooked) {
                let h = e.base_mut();
                h.xd += xa * speed;
                h.yd += ya * speed + mth::sqrt_f64(dist) as f64 * 0.08;
                h.zd += za * speed;
            }
            dmg = 3;
        } else if self.nibble > 0 {
            let mut item_entity = ItemEntity::new(level, self.x, self.y, self.z, ItemStack::new(item::FISH_RAW, 1, 0));
            let xa = ox - self.x;
            let ya = oy - self.y;
            let za = oz - self.z;
            let dist = mth::sqrt_f64(xa * xa + ya * ya + za * za) as f64;
            let speed = 0.1;
            item_entity.xd = xa * speed;
            item_entity.yd = ya * speed + mth::sqrt_f64(dist) as f64 * 0.08;
            item_entity.zd = za * speed;
            level.add_entity(Box::new(item_entity));
            owner.award_stat(PlayerStat::FishCaught, 1);
            dmg = 1;
        }
        if self.in_ground {
            dmg = 2;
        }
        self.remove(level);
        owner.player_mut().fishing = None;
        dmg
    }

    /// Clears the owner's `fishing`, when the owner is in the level.
    fn release_owner(&self, level: &mut Level) {
        if let Some(p) = self.owner.and_then(|id| level.entities.get_mut(id)).and_then(|e| e.as_player_mut()) {
            p.player_mut().fishing = None;
        }
    }
}

impl Entity for FishingHook {
    crate::entity_common!(EntityKind::FishingHook);

    fn should_render_at_sqr_distance(&self, distance: f64) -> bool {
        let size = self.bb.get_size() * 4.0 * 64.0;
        distance < size * size
    }

    fn lerp_to(&mut self, level: &Level, x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32, steps: i32) {
        let _ = level;
        self.lx = x;
        self.ly = y;
        self.lz = z;
        self.lyr = y_rot as f64;
        self.lxr = x_rot as f64;
        self.l_steps = steps;
        self.entity.xd = self.lxd;
        self.entity.yd = self.lyd;
        self.entity.zd = self.lzd;
    }

    fn lerp_motion(&mut self, xd: f64, yd: f64, zd: f64) {
        self.lxd = xd;
        self.lyd = yd;
        self.lzd = zd;
        self.entity.xd = xd;
        self.entity.yd = yd;
        self.entity.zd = zd;
    }

    fn tick(&mut self, level: &mut Level) {
        entity::entity_tick(self, level);
        if self.l_steps > 0 {
            let steps = self.l_steps as f64;
            let x = self.x + (self.lx - self.x) / steps;
            let y = self.y + (self.ly - self.y) / steps;
            let z = self.z + (self.lz - self.z) / steps;
            let mut yrd = self.lyr - self.y_rot as f64;
            while yrd < -180.0 {
                yrd += 360.0;
            }
            while yrd >= 180.0 {
                yrd -= 360.0;
            }
            let b = &mut self.entity;
            b.y_rot = (b.y_rot as f64 + yrd / steps) as f32;
            b.x_rot = (b.x_rot as f64 + (self.lxr - b.x_rot as f64) / steps) as f32;
            self.l_steps -= 1;
            b.set_pos(x, y, z);
            let (yr, xr) = (b.y_rot, b.x_rot);
            b.set_rot(yr, xr);
            return;
        }

        if !level.is_online {
            // A hook whose owner left the level goes too.
            let owner_ok =
                self.owner.and_then(|id| level.entities.get(id)).and_then(|e| e.as_player()).is_some_and(|p| {
                    let holds_rod = p.player().inventory.get_selected().is_some_and(|i| i.id == item::FISHING_ROD);
                    !p.base().removed && p.is_alive() && holds_rod && self.entity.distance_to_sqr(p.base()) <= 1024.0
                });
            if !owner_ok {
                self.remove(level);
                self.release_owner(level);
                return;
            }
            if let Some(hooked) = self.hooked_in {
                if let Some(h) = level.entities.get(hooked).map(|e| e.base()).filter(|h| !h.removed) {
                    self.entity.x = h.x;
                    self.entity.y = h.bb.y0 + h.bb_height as f64 * 0.8;
                    self.entity.z = h.z;
                    return;
                }
                self.hooked_in = None;
            }
        }

        if self.shake_time > 0 {
            self.shake_time -= 1;
        }
        if self.in_ground {
            let tile = level.get_tile(self.x_tile, self.y_tile, self.z_tile);
            if tile == self.last_tile {
                self.life += 1;
                if self.life == 1200 {
                    self.remove(level);
                }
                return;
            }
            self.in_ground = false;
            let b = &mut self.entity;
            b.xd *= (b.random.next_float() * 0.2) as f64;
            b.yd *= (b.random.next_float() * 0.2) as f64;
            b.zd *= (b.random.next_float() * 0.2) as f64;
            self.life = 0;
            self.flight_time = 0;
        } else {
            self.flight_time += 1;
        }

        let b = &self.entity;
        let from = Vec3::new(b.x, b.y, b.z);
        let mut l = Vec3::new(b.x + b.xd, b.y + b.yd, b.z + b.zd);
        let mut h = level.clip(from, l, false, false);
        let from = Vec3::new(b.x, b.y, b.z);
        l = Vec3::new(b.x + b.xd, b.y + b.yd, b.z + b.zd);
        if let Some(r) = &h {
            l = r.pos();
        }
        let search = b.bb.expand(b.xd, b.yd, b.zd).grow(1.0, 1.0, 1.0);
        let (owner, flight_time) = (self.owner, self.flight_time);
        let hit_entity = crate::level::with_entity_query(|objects| {
            level.get_entities_into(Some(b.id), &search, objects);
            nearest_pickable(level, objects, from, l, owner, flight_time >= 5)
        });
        if let Some((id, pos)) = hit_entity {
            h = Some(HitResult::Entity { entity: id, pos });
        }
        match h {
            Some(HitResult::Entity { entity: target, .. }) => {
                if hurt_by(level, target, self.owner, 0) {
                    self.hooked_in = Some(target);
                }
            }
            Some(_) => self.in_ground = true,
            None => {}
        }

        if self.in_ground {
            return;
        }
        let (xd, yd, zd) = (self.xd, self.yd, self.zd);
        self.move_(level, xd, yd, zd);
        let b = &mut self.entity;
        let sd = mth::sqrt_f64(b.xd * b.xd + b.zd * b.zd);
        b.y_rot = degrees(b.xd, b.zd);
        b.x_rot = degrees(b.yd, sd as f64);
        rotate_toward_old(b);
        let mut inertia = 0.92f32;
        if b.on_ground || b.horizontal_collision {
            inertia = 0.5;
        }
        let steps = 5;
        let mut water = 0.0;
        for i in 0..steps {
            let y0 = b.bb.y0 + (b.bb.y1 - b.bb.y0) * i as f64 / steps as f64 - 0.125 + 0.125;
            let y1 = b.bb.y0 + (b.bb.y1 - b.bb.y0) * (i + 1) as f64 / steps as f64 - 0.125 + 0.125;
            let bb = Aabb::new(b.bb.x0, y0, b.bb.z0, b.bb.x1, y1, b.bb.z1);
            if level.contains_liquid(&bb, &material::WATER) {
                water += 1.0 / steps as f64;
            }
        }

        if water > 0.0 {
            if self.nibble > 0 {
                self.nibble -= 1;
            } else {
                let b = &self.entity;
                let mut odds = 500;
                if level.is_raining_on(mth::floor_f64(b.x), mth::floor_f64(b.y) + 1, mth::floor_f64(b.z)) {
                    odds = 300;
                }
                if self.entity.random.next_int_bounded(odds) == 0 {
                    let b = &mut self.entity;
                    self.nibble = b.random.next_int_bounded(30) + 10;
                    b.yd -= 0.2f32 as f64;
                    let pitch = 1.0 + (b.random.next_float() - b.random.next_float()) * 0.4;
                    play_sound(level, b, "random.splash", 0.25, pitch);
                    let yt = mth::floor_f64(b.bb.y0) as f32;
                    let count = 1.0 + b.bb_width * 20.0;
                    let mut i = 0;
                    while (i as f32) < count {
                        let xo = (b.random.next_float() * 2.0 - 1.0) * b.bb_width;
                        let zo = (b.random.next_float() * 2.0 - 1.0) * b.bb_width;
                        let yd = b.yd - (b.random.next_float() * 0.2) as f64;
                        level.add_particle(
                            "bubble",
                            b.x + xo as f64,
                            (yt + 1.0) as f64,
                            b.z + zo as f64,
                            b.xd,
                            yd,
                            b.zd,
                        );
                        i += 1;
                    }
                    let mut i = 0;
                    while (i as f32) < count {
                        let xo = (b.random.next_float() * 2.0 - 1.0) * b.bb_width;
                        let zo = (b.random.next_float() * 2.0 - 1.0) * b.bb_width;
                        level.add_particle(
                            "splash",
                            b.x + xo as f64,
                            (yt + 1.0) as f64,
                            b.z + zo as f64,
                            b.xd,
                            b.yd,
                            b.zd,
                        );
                        i += 1;
                    }
                }
            }
        }

        let b = &mut self.entity;
        if self.nibble > 0 {
            let r = b.random.next_float() * b.random.next_float() * b.random.next_float();
            b.yd -= r as f64 * 0.2;
        }
        let bob = water * 2.0 - 1.0;
        b.yd += 0.04f32 as f64 * bob;
        if water > 0.0 {
            inertia = (inertia as f64 * 0.9) as f32;
            b.yd *= 0.8;
        }
        b.xd *= inertia as f64;
        b.yd *= inertia as f64;
        b.zd *= inertia as f64;
        let (x, y, z) = (b.x, b.y, b.z);
        b.set_pos(x, y, z);
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        tag.put_short("xTile", self.x_tile as i16);
        tag.put_short("yTile", self.y_tile as i16);
        tag.put_short("zTile", self.z_tile as i16);
        tag.put_byte("inTile", self.last_tile as i8);
        tag.put_byte("shake", self.shake_time as i8);
        tag.put_byte("inGround", if self.in_ground { 1 } else { 0 });
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        self.x_tile = tag.get_short("xTile") as i32;
        self.y_tile = tag.get_short("yTile") as i32;
        self.z_tile = tag.get_short("zTile") as i32;
        self.last_tile = tag.get_byte("inTile") as i32 & 255;
        self.shake_time = tag.get_byte("shake") as i32 & 255;
        self.in_ground = tag.get_byte("inGround") == 1;
    }
}
