//! `world.entity.projectile.Fireball`: a ghast's fireball. It flies straight, pushed on by its power, burning, and
//! explodes with fire on the first block or pickable entity it meets. Hitting it turns it the way the hitter looks.

use crate::entity::EntityKind;
use crate::entity::entity::{self, Entity, EntityBase, Source, hurt_by};
use crate::entity::mob::Mob;
use crate::entity::projectile::arrow::{degrees, rotate_toward_old};
use crate::entity::projectile::snowball::nearest_pickable;
use crate::level::Level;
use pc_core::{EntityId, HitResult, Vec3, mth};
use pc_nbt::CompoundTag;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Fireball {
    pub entity: EntityBase,
    pub x_tile: i32,
    pub y_tile: i32,
    pub z_tile: i32,
    pub last_tile: i32,
    pub in_ground: bool,
    pub shake_time: i32,
    /// The mob that shot it.
    pub owner: Option<EntityId>,
    pub life: i32,
    pub flight_time: i32,
    pub x_power: f64,
    pub y_power: f64,
    pub z_power: f64,
}

crate::entity_deref!(Fireball, entity, EntityBase);

impl Fireball {
    /// `new Fireball(level)`, for loading.
    pub fn empty(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.set_size(1.0, 1.0);
        Fireball {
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
            x_power: 0.0,
            y_power: 0.0,
            z_power: 0.0,
        }
    }

    /// `new Fireball(level, x, y, z, xa, ya, za)`: at a place, pushed in a direction.
    pub fn new_at(level: &Level, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64) -> Self {
        let mut f = Self::empty(level);
        let b = &mut f.entity;
        let (y_rot, x_rot) = (b.y_rot, b.x_rot);
        b.move_to(x, y, z, y_rot, x_rot);
        b.set_pos(x, y, z);
        f.set_power(xa, ya, za);
        f
    }

    /// `new Fireball(level, owner, xa, ya, za)`: from the owner's feet, pushed in a direction a little off by chance.
    /// The ghast moves it to its mouth afterwards.
    pub fn new(level: &Level, owner: &dyn Mob, xa: f64, ya: f64, za: f64) -> Self {
        let mut f = Self::empty(level);
        f.owner = Some(owner.base().id);
        let o = owner.base();
        let b = &mut f.entity;
        b.move_to(o.x, o.y, o.z, o.y_rot, o.x_rot);
        let (x, y, z) = (b.x, b.y, b.z);
        b.set_pos(x, y, z);
        b.height_offset = 0.0;
        b.xd = 0.0;
        b.yd = 0.0;
        b.zd = 0.0;
        let xa = xa + b.random.next_gaussian() * 0.4;
        let ya = ya + b.random.next_gaussian() * 0.4;
        let za = za + b.random.next_gaussian() * 0.4;
        f.set_power(xa, ya, za);
        f
    }

    fn set_power(&mut self, xa: f64, ya: f64, za: f64) {
        let dd = mth::sqrt_f64(xa * xa + ya * ya + za * za) as f64;
        self.x_power = xa / dd * 0.1;
        self.y_power = ya / dd * 0.1;
        self.z_power = za / dd * 0.1;
    }
}

impl Entity for Fireball {
    crate::entity_common!(EntityKind::Fireball);

    fn should_render_at_sqr_distance(&self, distance: f64) -> bool {
        let size = self.bb.get_size() * 4.0 * 64.0;
        distance < size * size
    }

    fn tick(&mut self, level: &mut Level) {
        entity::entity_tick(self, level);
        self.on_fire = 10;
        if self.shake_time > 0 {
            self.shake_time -= 1;
        }

        if self.in_ground {
            let t = level.get_tile(self.x_tile, self.y_tile, self.z_tile);
            if t == self.last_tile {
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
        let mut to = Vec3::new(b.x + b.xd, b.y + b.yd, b.z + b.zd);
        let mut res = level.clip(from, to, false, false);
        let from = Vec3::new(b.x, b.y, b.z);
        to = Vec3::new(b.x + b.xd, b.y + b.yd, b.z + b.zd);
        if let Some(r) = &res {
            to = r.pos();
        }

        let search = b.bb.expand(b.xd, b.yd, b.zd).grow(1.0, 1.0, 1.0);
        let (owner, flight_time) = (self.owner, self.flight_time);
        let hit_entity = crate::level::with_entity_query(|objects| {
            level.get_entities_into(Some(b.id), &search, objects);
            nearest_pickable(level, objects, from, to, owner, flight_time >= 25)
        });
        if let Some((id, pos)) = hit_entity {
            res = Some(HitResult::Entity { entity: id, pos });
        }

        if let Some(res) = res {
            if !level.is_online {
                if let HitResult::Entity { entity: target, .. } = res {
                    hurt_by(level, target, self.owner, 0);
                }
                let (x, y, z) = (self.x, self.y, self.z);
                level.explode(None, x, y, z, 1.0, true);
            }
            self.remove(level);
        }

        let b = &mut self.entity;
        b.x += b.xd;
        b.y += b.yd;
        b.z += b.zd;
        let sd = mth::sqrt_f64(b.xd * b.xd + b.zd * b.zd);
        b.y_rot = degrees(b.xd, b.zd);
        b.x_rot = degrees(b.yd, sd as f64);
        rotate_toward_old(b);
        let mut inertia = 0.95f32;
        if self.is_was_in_water(level) {
            let b = &self.entity;
            for _ in 0..4 {
                let s = 0.25f32 as f64;
                level.add_particle("bubble", b.x - b.xd * s, b.y - b.yd * s, b.z - b.zd * s, b.xd, b.yd, b.zd);
            }
            inertia = 0.8;
        }
        let (xp, yp, zp) = (self.x_power, self.y_power, self.z_power);
        let b = &mut self.entity;
        b.xd += xp;
        b.yd += yp;
        b.zd += zp;
        b.xd *= inertia as f64;
        b.yd *= inertia as f64;
        b.zd *= inertia as f64;
        level.add_particle("smoke", b.x, b.y + 0.5, b.z, 0.0, 0.0, 0.0);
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

    fn is_pickable(&self) -> bool {
        true
    }

    fn get_pick_radius(&self) -> f32 {
        1.0
    }

    /// A hit sends it the way the hitter looks: how a player bats a fireball back at the ghast.
    fn hurt(&mut self, level: &mut Level, source: Source<'_>, damage: i32) -> bool {
        let _ = (level, damage);
        self.mark_hurt();
        let look = match source {
            Source::None => return false,
            Source::Entity(e) => e.get_look_angle(),
            Source::Itself => self.get_look_angle(),
        };
        if let Some(p) = look {
            let b = &mut self.entity;
            b.xd = p.x;
            b.yd = p.y;
            b.zd = p.z;
            self.x_power = b.xd * 0.1;
            self.y_power = b.yd * 0.1;
            self.z_power = b.zd * 0.1;
        }
        true
    }
}
