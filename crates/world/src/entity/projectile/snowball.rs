//! `world.entity.projectile.Snowball` and `ThrownEgg`: thrown things that fly with gravity and burst on the first
//! block or pickable entity they meet, hurting it by 0 for the thrower. An egg sometimes hatches chickens. Java had two
//! copies of the same class; here they share [`Throwable`].

use crate::entity::EntityKind;
use crate::entity::animal::chicken::Chicken;
use crate::entity::entity::{self, Entity, EntityBase, hurt_by, play_sound};
use crate::entity::mob::Mob;
use crate::entity::player::Player;
use crate::entity::projectile::arrow::{degrees, rotate_toward_old};
use crate::ids::item;
use crate::item::ItemStack;
use crate::level::Level;
use pc_core::{EntityId, HitResult, Vec3, mth};
use pc_nbt::CompoundTag;
use std::f32::consts::PI;

/// What a snowball and an egg share: Java's `Snowball` fields.
#[derive(Clone, Debug)]
pub struct Throwable {
    pub entity: EntityBase,
    pub x_tile: i32,
    pub y_tile: i32,
    pub z_tile: i32,
    pub last_tile: i32,
    pub in_ground: bool,
    pub shake_time: i32,
    /// The mob that threw it.
    pub owner: Option<EntityId>,
    pub life: i32,
    pub flight_time: i32,
}

crate::entity_deref!(Throwable, entity, EntityBase);

impl Throwable {
    /// `new Snowball(level)`, for loading.
    pub fn new(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.set_size(0.25, 0.25);
        Throwable {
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
        }
    }

    /// `new Snowball(level, x, y, z)`: still, at a place (the dispenser's).
    pub fn new_at(level: &Level, x: f64, y: f64, z: f64) -> Self {
        let mut t = Self::new(level);
        t.life = 0;
        t.entity.set_pos(x, y, z);
        t.entity.height_offset = 0.0;
        t
    }

    /// `new Snowball(level, mob)`: thrown from the mob's eyes the way it faces, at speed 1.5.
    pub fn new_thrown(level: &Level, mob: &dyn Mob) -> Self {
        let mut t = Self::new(level);
        t.owner = Some(mob.base().id);
        let m = mob.base();
        let b = &mut t.entity;
        b.move_to(m.x, m.y + mob.get_head_height() as f64, m.z, m.y_rot, m.x_rot);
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
        t.shoot(xd, yd, zd, 1.5, 1.0);
        t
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
        }
    }

    fn add_save_data(&self, tag: &mut CompoundTag) {
        tag.put_short("xTile", self.x_tile as i16);
        tag.put_short("yTile", self.y_tile as i16);
        tag.put_short("zTile", self.z_tile as i16);
        tag.put_byte("inTile", self.last_tile as i8);
        tag.put_byte("shake", self.shake_time as i8);
        tag.put_byte("inGround", if self.in_ground { 1 } else { 0 });
    }

    fn read_save_data(&mut self, tag: &CompoundTag) {
        self.x_tile = tag.get_short("xTile") as i32;
        self.y_tile = tag.get_short("yTile") as i32;
        self.z_tile = tag.get_short("zTile") as i32;
        self.last_tile = tag.get_byte("inTile") as i32 & 255;
        self.shake_time = tag.get_byte("shake") as i32 & 255;
        self.in_ground = tag.get_byte("inGround") == 1;
    }
}

/// `shouldRenderAtSqrDistance`: four times as far as Entity's rule.
fn should_render(b: &EntityBase, distance: f64) -> bool {
    let size = b.bb.get_size() * 4.0 * 64.0;
    distance < size * size
}

/// `Snowball.tick` and `ThrownEgg.tick`; `egg` adds the hatching. `me` is the throwable itself, for its virtual calls.
fn throwable_tick(me: &mut dyn Entity, level: &mut Level, egg: bool) {
    {
        let b = me.base_mut();
        b.x_old = b.x;
        b.y_old = b.y;
        b.z_old = b.z;
    }
    entity::entity_tick(me, level);
    let t = throwable_mut(me);
    if t.shake_time > 0 {
        t.shake_time -= 1;
    }

    if t.in_ground {
        let tile = level.get_tile(t.x_tile, t.y_tile, t.z_tile);
        if tile == t.last_tile {
            t.life += 1;
            if t.life == 1200 {
                me.remove(level);
            }
            return;
        }
        t.in_ground = false;
        let b = &mut t.entity;
        b.xd *= (b.random.next_float() * 0.2) as f64;
        b.yd *= (b.random.next_float() * 0.2) as f64;
        b.zd *= (b.random.next_float() * 0.2) as f64;
        t.life = 0;
        t.flight_time = 0;
    } else {
        t.flight_time += 1;
    }

    let b = &t.entity;
    let from = Vec3::new(b.x, b.y, b.z);
    let mut to = Vec3::new(b.x + b.xd, b.y + b.yd, b.z + b.zd);
    let mut res = level.clip(from, to, false, false);
    let from = Vec3::new(b.x, b.y, b.z);
    to = Vec3::new(b.x + b.xd, b.y + b.yd, b.z + b.zd);
    if let Some(r) = &res {
        to = r.pos();
    }

    if !level.is_online {
        let search = b.bb.expand(b.xd, b.yd, b.zd).grow(1.0, 1.0, 1.0);
        let (owner, flight_time) = (t.owner, t.flight_time);
        let hit_entity = crate::level::with_entity_query(|objects| {
            level.get_entities_into(Some(b.id), &search, objects);
            nearest_pickable(level, objects, from, to, owner, flight_time >= 5)
        });
        if let Some((id, pos)) = hit_entity {
            res = Some(HitResult::Entity { entity: id, pos });
        }
    }

    if let Some(res) = res {
        let owner = t.owner;
        if let HitResult::Entity { entity: target, .. } = res {
            hurt_by(level, target, owner, 0);
        }
        let t = throwable_mut(me);
        if egg && !level.is_online && t.random.next_int_bounded(8) == 0 {
            let count = if t.random.next_int_bounded(32) == 0 { 4 } else { 1 };
            for _ in 0..count {
                let mut chicken = Chicken::new(level);
                let t = throwable_mut(me);
                chicken.move_to(t.x, t.y, t.z, t.y_rot, 0.0);
                level.add_entity(Box::new(chicken));
            }
        }
        let t = throwable_mut(me);
        for _ in 0..8 {
            level.add_particle("snowballpoof", t.x, t.y, t.z, 0.0, 0.0, 0.0);
        }
        me.remove(level);
    }

    let b = &mut throwable_mut(me).entity;
    b.x += b.xd;
    b.y += b.yd;
    b.z += b.zd;
    let sd = mth::sqrt_f64(b.xd * b.xd + b.zd * b.zd);
    b.y_rot = degrees(b.xd, b.zd);
    b.x_rot = degrees(b.yd, sd as f64);
    rotate_toward_old(b);
    let mut inertia = 0.99f32;
    let gravity = 0.03f32;
    if me.is_was_in_water(level) {
        let b = me.base();
        for _ in 0..4 {
            let s = 0.25f32 as f64;
            level.add_particle("bubble", b.x - b.xd * s, b.y - b.yd * s, b.z - b.zd * s, b.xd, b.yd, b.zd);
        }
        inertia = 0.8;
    }
    let b = me.base_mut();
    b.xd *= inertia as f64;
    b.yd *= inertia as f64;
    b.zd *= inertia as f64;
    b.yd -= gravity as f64;
    let (x, y, z) = (b.x, b.y, b.z);
    b.set_pos(x, y, z);
}

/// The pickable entity among `objects` whose box, grown by 0.3, the segment `from`-`to` meets nearest `from`, with
/// where it is. The owner counts only once `owner_ok`. Arrows, throwables and fireballs all search this way.
pub(crate) fn nearest_pickable(
    level: &Level,
    objects: &[EntityId],
    from: Vec3,
    to: Vec3,
    owner: Option<EntityId>,
    owner_ok: bool,
) -> Option<(EntityId, Vec3)> {
    let mut hit = None;
    let mut nearest = 0.0;
    for &id in objects {
        let Some(e) = level.entities.get(id) else { continue };
        if e.is_pickable() && (Some(id) != owner || owner_ok) {
            let rr = 0.3f32 as f64;
            if let Some(p) = e.base().bb.grow(rr, rr, rr).clip(from, to) {
                let dist = from.distance_to(p.pos());
                if dist < nearest || nearest == 0.0 {
                    let b = e.base();
                    hit = Some((id, Vec3::new(b.x, b.y, b.z)));
                    nearest = dist;
                }
            }
        }
    }
    hit
}

fn throwable_mut(me: &mut dyn Entity) -> &mut Throwable {
    if me.downcast_ref::<Snowball>().is_some() {
        return &mut me.downcast_mut::<Snowball>().expect("a snowball").throwable;
    }
    &mut me.downcast_mut::<ThrownEgg>().expect("a throwable").throwable
}

/// A snowball stuck in the ground gives its thrower an arrow back, a b1.7.3 quirk copied from the arrow. A thrown
/// snowball never sticks, so this does not happen in play.
fn throwable_player_touch(t: &mut Throwable, level: &mut Level, player: &mut dyn Player) -> bool {
    if t.in_ground
        && t.owner == Some(player.base().id)
        && t.shake_time <= 0
        && player.player_mut().inventory.add(&mut ItemStack::new(item::ARROW, 1, 0))
    {
        let pitch = ((t.random.next_float() - t.random.next_float()) * 0.7 + 1.0) * 2.0;
        play_sound(level, &t.entity, "random.pop", 0.2, pitch);
        player.take(level, t.id, 1);
        return true;
    }
    false
}

macro_rules! throwable_entity {
    ($ty:ident, $kind:expr, $egg:expr) => {
        /// See the module docs.
        #[derive(Clone, Debug)]
        pub struct $ty {
            pub throwable: Throwable,
        }

        crate::entity_deref!($ty, throwable, Throwable);

        impl $ty {
            /// `new (level)`, for loading.
            pub fn new(level: &Level) -> Self {
                $ty { throwable: Throwable::new(level) }
            }

            /// `new (level, x, y, z)`: still, at a place.
            pub fn new_at(level: &Level, x: f64, y: f64, z: f64) -> Self {
                $ty { throwable: Throwable::new_at(level, x, y, z) }
            }

            /// `new (level, mob)`: thrown by the mob.
            pub fn new_thrown(level: &Level, mob: &dyn Mob) -> Self {
                $ty { throwable: Throwable::new_thrown(level, mob) }
            }
        }

        impl Entity for $ty {
            crate::entity_common!($kind);

            fn should_render_at_sqr_distance(&self, distance: f64) -> bool {
                should_render(self, distance)
            }

            fn lerp_motion(&mut self, xd: f64, yd: f64, zd: f64) {
                self.throwable.lerp_motion(xd, yd, zd);
            }

            fn tick(&mut self, level: &mut Level) {
                throwable_tick(self, level, $egg);
            }

            fn add_additional_save_data(&self, tag: &mut CompoundTag) {
                self.throwable.add_save_data(tag);
            }

            fn read_additional_save_data(&mut self, tag: &CompoundTag) {
                self.throwable.read_save_data(tag);
            }

            fn player_touch(&mut self, level: &mut Level, player: &mut dyn Player) {
                if throwable_player_touch(&mut self.throwable, level, player) {
                    self.remove(level);
                }
            }
        }
    };
}

throwable_entity!(Snowball, EntityKind::Snowball, false);
throwable_entity!(ThrownEgg, EntityKind::ThrownEgg, true);
