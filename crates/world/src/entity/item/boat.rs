//! `world.entity.item.Boat`: floats on water, steered by its rider's motion, and breaks into planks and sticks when hit
//! hard or rammed into a wall fast.

use crate::entity::EntityKind;
use crate::entity::entity::{Entity, EntityBase, Source, entity_ride, spawn_at_location};
use crate::entity::player::Player;
use crate::ids::{block as tile, item};
use crate::level::Level;
use crate::material;
use pc_core::{Aabb, mth};
use pc_nbt::CompoundTag;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Boat {
    pub entity: EntityBase,
    pub damage: i32,
    pub hurt_time: i32,
    pub hurt_dir: i32,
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

crate::entity_deref!(Boat, entity, EntityBase);

impl Boat {
    /// `new Boat(level)`, for loading.
    pub fn empty(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.blocks_building = true;
        entity.set_size(1.5, 0.6);
        entity.height_offset = entity.bb_height / 2.0;
        Boat {
            entity,
            damage: 0,
            hurt_time: 0,
            hurt_dir: 1,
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

    /// `new Boat(level, x, y, z)`: placed with its bottom at `y`.
    pub fn new(level: &Level, xo: f64, yo: f64, zo: f64) -> Self {
        let mut boat = Self::empty(level);
        let b = &mut boat.entity;
        let ho = b.height_offset as f64;
        b.set_pos(xo, yo + ho, zo);
        b.xd = 0.0;
        b.yd = 0.0;
        b.zd = 0.0;
        b.xo = xo;
        b.yo = yo;
        b.zo = zo;
        boat
    }

    /// Drops three planks and two sticks.
    fn break_up(&mut self, level: &mut Level) {
        for _ in 0..3 {
            spawn_at_location(level, self, tile::WOOD, 1, 0.0);
        }
        for _ in 0..2 {
            spawn_at_location(level, self, item::STICK, 1, 0.0);
        }
    }
}

/// `rider.ride(vehicle)` for a rider in the level: it gets off.
pub(crate) fn throw_rider_off(vehicle: &mut dyn Entity, level: &mut Level) {
    if let Some(r) = vehicle.base().rider {
        level.with_entity(r, |r, level| entity_ride(level, r, Some(&mut *vehicle)));
    }
}

/// The water in a vehicle's box, from 0 to 1, by five slices, each `shift` lower.
pub(crate) fn water_in(level: &Level, bb: &Aabb, shift: f64) -> f64 {
    let steps = 5;
    let mut water = 0.0;
    for i in 0..steps {
        let y0 = bb.y0 + (bb.y1 - bb.y0) * i as f64 / steps as f64 - shift;
        let y1 = bb.y0 + (bb.y1 - bb.y0) * (i + 1) as f64 / steps as f64 - shift;
        let slice = Aabb::new(bb.x0, y0, bb.z0, bb.x1, y1, bb.z1);
        if level.contains_liquid(&slice, &material::WATER) {
            water += 1.0 / steps as f64;
        }
    }
    water
}

impl Entity for Boat {
    crate::entity_common!(EntityKind::Boat);

    fn make_step_sound(&self) -> bool {
        false
    }

    fn get_collide_against_box(&self, other: &dyn Entity) -> Option<Aabb> {
        Some(other.base().bb)
    }

    fn get_collide_box(&self) -> Option<Aabb> {
        Some(self.bb)
    }

    fn is_pushable(&self) -> bool {
        true
    }

    fn get_ride_height(&self) -> f64 {
        self.bb_height as f64 * 0.0 - 0.3f32 as f64
    }

    fn hurt(&mut self, level: &mut Level, source: Source<'_>, dmg: i32) -> bool {
        let _ = source;
        if !level.is_online && !self.removed {
            self.hurt_dir = -self.hurt_dir;
            self.hurt_time = 10;
            self.damage += dmg * 10;
            self.mark_hurt();
            if self.damage > 40 {
                throw_rider_off(self, level);
                self.break_up(level);
                self.remove(level);
            }
        }
        true
    }

    fn animate_hurt(&mut self) {
        self.hurt_dir = -self.hurt_dir;
        self.hurt_time = 10;
        self.damage += self.damage * 10;
    }

    fn is_pickable(&self) -> bool {
        !self.removed
    }

    fn lerp_to(&mut self, level: &Level, x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32, steps: i32) {
        let _ = level;
        self.lx = x;
        self.ly = y;
        self.lz = z;
        self.lyr = y_rot as f64;
        self.lxr = x_rot as f64;
        self.l_steps = steps + 4;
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
        crate::entity::entity::entity_tick(self, level);
        if self.hurt_time > 0 {
            self.hurt_time -= 1;
        }
        if self.damage > 0 {
            self.damage -= 1;
        }
        let b = &mut self.entity;
        b.xo = b.x;
        b.yo = b.y;
        b.zo = b.z;
        let water = water_in(level, &b.bb, 0.125);

        if level.is_online {
            if self.l_steps > 0 {
                let steps = self.l_steps as f64;
                let x = b.x + (self.lx - b.x) / steps;
                let y = b.y + (self.ly - b.y) / steps;
                let z = b.z + (self.lz - b.z) / steps;
                let mut yrd = self.lyr - b.y_rot as f64;
                while yrd < -180.0 {
                    yrd += 360.0;
                }
                while yrd >= 180.0 {
                    yrd -= 360.0;
                }
                b.y_rot = (b.y_rot as f64 + yrd / steps) as f32;
                b.x_rot = (b.x_rot as f64 + (self.lxr - b.x_rot as f64) / steps) as f32;
                self.l_steps -= 1;
                b.set_pos(x, y, z);
                let (yr, xr) = (b.y_rot, b.x_rot);
                b.set_rot(yr, xr);
            } else {
                let (x, y, z) = (b.x + b.xd, b.y + b.yd, b.z + b.zd);
                b.set_pos(x, y, z);
                if b.on_ground {
                    b.xd *= 0.5;
                    b.yd *= 0.5;
                    b.zd *= 0.5;
                }
                b.xd *= 0.99f32 as f64;
                b.yd *= 0.95f32 as f64;
                b.zd *= 0.99f32 as f64;
            }
            return;
        }

        if water < 1.0 {
            let bob = water * 2.0 - 1.0;
            b.yd += 0.04f32 as f64 * bob;
        } else {
            if b.yd < 0.0 {
                b.yd /= 2.0;
            }
            b.yd += 0.007f32 as f64;
        }
        if let Some(r) = b.rider.and_then(|r| level.entities.get(r)) {
            let r = r.base();
            b.xd += r.xd * 0.2;
            b.zd += r.zd * 0.2;
        }
        let max = 0.4;
        b.xd = b.xd.clamp(-max, max);
        b.zd = b.zd.clamp(-max, max);
        if b.on_ground {
            b.xd *= 0.5;
            b.yd *= 0.5;
            b.zd *= 0.5;
        }
        let (xd, yd, zd) = (b.xd, b.yd, b.zd);
        self.move_(level, xd, yd, zd);
        let b = &mut self.entity;
        let speed = (b.xd * b.xd + b.zd * b.zd).sqrt();
        if speed > 0.15 {
            let cos = pc_core::java::cos(b.y_rot as f64 * std::f64::consts::PI / 180.0);
            let sin = pc_core::java::sin(b.y_rot as f64 * std::f64::consts::PI / 180.0);
            let mut i = 0;
            while (i as f64) < 1.0 + speed * 60.0 {
                let side = (b.random.next_float() * 2.0 - 1.0) as f64;
                let dir = ((b.random.next_int_bounded(2) * 2 - 1) as f64) * 0.7;
                if b.random.next_boolean() {
                    let x = b.x - cos * side * 0.8 + sin * dir;
                    let z = b.z - sin * side * 0.8 - cos * dir;
                    level.add_particle("splash", x, b.y - 0.125, z, b.xd, b.yd, b.zd);
                } else {
                    let x = b.x + cos + sin * side * 0.7;
                    let z = b.z + sin - cos * side * 0.7;
                    level.add_particle("splash", x, b.y - 0.125, z, b.xd, b.yd, b.zd);
                }
                i += 1;
            }
        }

        if !b.horizontal_collision || !(speed > 0.15) {
            b.xd *= 0.99f32 as f64;
            b.yd *= 0.95f32 as f64;
            b.zd *= 0.99f32 as f64;
        } else if !level.is_online {
            self.remove(level);
            self.break_up(level);
        }

        let b = &mut self.entity;
        b.x_rot = 0.0;
        let mut y_rot = b.y_rot as f64;
        let x_diff = b.xo - b.x;
        let z_diff = b.zo - b.z;
        if x_diff * x_diff + z_diff * z_diff > 0.001 {
            y_rot = (pc_core::java::atan2(z_diff, x_diff) * 180.0 / std::f64::consts::PI) as f32 as f64;
        }
        let mut y_rot_diff = y_rot - b.y_rot as f64;
        while y_rot_diff >= 180.0 {
            y_rot_diff -= 360.0;
        }
        while y_rot_diff < -180.0 {
            y_rot_diff += 360.0;
        }
        y_rot_diff = y_rot_diff.clamp(-20.0, 20.0);
        b.y_rot = (b.y_rot as f64 + y_rot_diff) as f32;
        let (yr, xr) = (b.y_rot, b.x_rot);
        b.set_rot(yr, xr);

        let search = b.bb.grow(0.2f32 as f64, 0.0, 0.2f32 as f64);
        let (me, rider) = (b.id, b.rider);
        crate::level::with_entity_query(|entities| {
            level.get_entities_into(Some(me), &search, entities);
            for &id in entities.iter() {
                if Some(id) != rider
                    && level.entities.get(id).is_some_and(|e| e.is_pushable() && e.kind() == EntityKind::Boat)
                {
                    level.with_entity(id, |e, level| e.push_entity(level, self));
                }
            }
        });

        for i in 0..4 {
            let b = &self.entity;
            let xt = mth::floor_f64(b.x + ((i % 2) as f64 - 0.5) * 0.8);
            let y = mth::floor_f64(b.y);
            let zt = mth::floor_f64(b.z + ((i / 2) as f64 - 0.5) * 0.8);
            if level.get_tile(xt, y, zt) == tile::TOP_SNOW {
                level.set_tile(xt, y, zt, 0);
            }
        }

        if self.rider.is_some_and(|r| crate::entity::entity::is_removed(level, r)) {
            self.entity.rider = None;
        }
    }

    fn position_rider(&self, rider: &mut dyn Entity) {
        let xo = pc_core::java::cos(self.y_rot as f64 * std::f64::consts::PI / 180.0) * 0.4;
        let zo = pc_core::java::sin(self.y_rot as f64 * std::f64::consts::PI / 180.0) * 0.4;
        let y = self.y + self.get_ride_height() + rider.get_riding_height();
        rider.base_mut().set_pos(self.x + xo, y, self.z + zo);
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        let _ = tag;
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        let _ = tag;
    }

    /// A player gets in, unless another player is in it.
    fn interact(&mut self, level: &mut Level, player: &mut dyn Player) -> bool {
        if let Some(r) = self.rider
            && r != player.base().id
            && level.entities.get(r).is_some_and(|e| e.is_player())
        {
            return true;
        }
        if !level.is_online {
            entity_ride(level, player.as_entity_mut(), Some(self.as_entity_mut()));
        }
        true
    }
}
