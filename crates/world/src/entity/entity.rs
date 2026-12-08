//! `world.entity.Entity`: what every entity is and does. [`EntityBase`] holds `Entity`'s fields, the [`Entity`] trait
//! its overridable methods, and the `entity_*` functions are its bodies, for the classes below to call as `super`.
//!
//! The trait's provided methods dispatch to the class in between that overrode them (`Mob`, `Monster`, `Player`),
//! through [`Entity::as_mob_mut`] and its siblings, so a concrete class overrides only what its Java class did.

use super::kind::EntityKind;
use super::mob::{self, Mob};
use super::monster::monster::{self, Monster};
use super::pathfinder_mob::PathfinderMob;
use super::player::player::{self, Player};
use super::synched_entity_data::SynchedEntityData;
use super::{entity_io, item::item_entity::ItemEntity};
use crate::block::{blocks, liquid};
use crate::ids::block as tile;
use crate::item::ItemStack;
use crate::level::Level;
use crate::level::LevelSource;
use crate::material::{self, Material};
use pc_core::{Aabb, EntityId, JavaRandom, Vec3, mth, randoms};
use pc_nbt::{CompoundTag, ListTag};
use std::any::Any;
use std::cell::Cell;

/// `Entity`'s fields.
#[derive(Clone, Debug)]
pub struct EntityBase {
    /// `entityId`.
    pub id: EntityId,
    pub view_scale: f64,
    /// Whether it keeps blocks from being placed where it is.
    pub blocks_building: bool,
    pub rider: Option<EntityId>,
    pub riding: Option<EntityId>,
    /// `xo`, `yo`, `zo`: the place at the start of `baseTick`.
    pub xo: f64,
    pub yo: f64,
    pub zo: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub xd: f64,
    pub yd: f64,
    pub zd: f64,
    pub y_rot: f32,
    pub x_rot: f32,
    pub y_rot_o: f32,
    pub x_rot_o: f32,
    pub bb: Aabb,
    pub on_ground: bool,
    pub horizontal_collision: bool,
    pub vertical_collision: bool,
    pub collision: bool,
    pub hurt_marked: bool,
    pub hovered: bool,
    pub slide: bool,
    pub removed: bool,
    pub height_offset: f32,
    pub bb_width: f32,
    pub bb_height: f32,
    pub walk_dist_o: f32,
    pub walk_dist: f32,
    pub fall_distance: f32,
    pub next_step: i32,
    /// `xOld` and the rest: the place at the start of the level's tick of it.
    pub x_old: f64,
    pub y_old: f64,
    pub z_old: f64,
    pub y_slide_offset: f32,
    pub foot_size: f32,
    pub no_physics: bool,
    pub pushthrough: f32,
    pub random: JavaRandom,
    pub tick_count: i32,
    pub flame_time: i32,
    pub on_fire: i32,
    pub air_capacity: i32,
    pub was_in_water: bool,
    pub invulnerable_time: i32,
    pub air_supply: i32,
    pub first_tick: bool,
    pub custom_texture_url: Option<String>,
    pub custom_texture_url2: Option<String>,
    pub fire_immune: bool,
    pub entity_data: SynchedEntityData,
    pub min_brightness: f32,
    pub x_ride_rot_a: f64,
    pub y_ride_rot_a: f64,
    /// `inChunk`, `xChunk`, `yChunk`, `zChunk`: the chunk section it is listed in.
    pub in_chunk: bool,
    pub x_chunk: i32,
    pub y_chunk: i32,
    pub z_chunk: i32,
    /// `xp`, `yp`, `zp`: the place the server last sent, in 1/32 blocks.
    pub xp: i32,
    pub yp: i32,
    pub zp: i32,
    pub always_visible: bool,
}

/// The salt of an entity's random: `0x454E544954590000L + entityId` ("ENTITY").
const RANDOM_SALT: i64 = 0x454E_5449_5459_0000;

impl EntityBase {
    /// `new Entity(level)` up to `defineSynchedData`: its random from its id, `setPos(0, 0, 0)` with the default
    /// 0.6 x 1.8 box, and the shared flags (data 0). The subclass defines the rest of its data.
    pub fn new(id: EntityId) -> Self {
        let mut entity_data = SynchedEntityData::new();
        entity_data.define_byte(0, 0);
        let mut b = EntityBase {
            id,
            view_scale: 1.0,
            blocks_building: false,
            rider: None,
            riding: None,
            xo: 0.0,
            yo: 0.0,
            zo: 0.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            xd: 0.0,
            yd: 0.0,
            zd: 0.0,
            y_rot: 0.0,
            x_rot: 0.0,
            y_rot_o: 0.0,
            x_rot_o: 0.0,
            bb: Aabb::default(),
            on_ground: false,
            horizontal_collision: false,
            vertical_collision: false,
            collision: false,
            hurt_marked: false,
            hovered: false,
            slide: true,
            removed: false,
            height_offset: 0.0,
            bb_width: 0.6,
            bb_height: 1.8,
            walk_dist_o: 0.0,
            walk_dist: 0.0,
            fall_distance: 0.0,
            next_step: 1,
            x_old: 0.0,
            y_old: 0.0,
            z_old: 0.0,
            y_slide_offset: 0.0,
            foot_size: 0.0,
            no_physics: false,
            pushthrough: 0.0,
            random: randoms::create(RANDOM_SALT.wrapping_add(id.0 as i64)),
            tick_count: 0,
            flame_time: 1,
            on_fire: 0,
            air_capacity: 300,
            was_in_water: false,
            invulnerable_time: 0,
            air_supply: 300,
            first_tick: true,
            custom_texture_url: None,
            custom_texture_url2: None,
            fire_immune: false,
            entity_data,
            min_brightness: 0.0,
            x_ride_rot_a: 0.0,
            y_ride_rot_a: 0.0,
            in_chunk: false,
            x_chunk: 0,
            y_chunk: 0,
            z_chunk: 0,
            xp: 0,
            yp: 0,
            zp: 0,
            always_visible: false,
        };
        b.set_pos(0.0, 0.0, 0.0);
        b
    }

    /// `getFallDistance`.
    pub fn get_fall_distance(&self) -> f32 {
        self.fall_distance
    }

    /// `resetFallDistance`.
    pub fn reset_fall_distance(&mut self) {
        self.fall_distance = 0.0;
    }

    /// `setSize`.
    pub fn set_size(&mut self, w: f32, h: f32) {
        self.bb_width = w;
        self.bb_height = h;
    }

    /// `setRot`.
    pub fn set_rot(&mut self, y_rot: f32, x_rot: f32) {
        self.y_rot = y_rot % 360.0;
        self.x_rot = x_rot % 360.0;
    }

    /// `setPos`: the place, and the box round it.
    pub fn set_pos(&mut self, x: f64, y: f64, z: f64) {
        self.x = x;
        self.y = y;
        self.z = z;
        let w = self.bb_width / 2.0;
        let h = self.bb_height;
        let y0 = y - self.height_offset as f64 + self.y_slide_offset as f64;
        self.bb = Aabb::new(x - w as f64, y0, z - w as f64, x + w as f64, y0 + h as f64, z + w as f64);
    }

    /// `turn`: the mouse's turn of the head, in steps of 0.15 degrees.
    pub fn turn(&mut self, xo: f32, yo: f32) {
        let x_rot_old = self.x_rot;
        let y_rot_old = self.y_rot;
        self.y_rot = (self.y_rot as f64 + xo as f64 * 0.15) as f32;
        self.x_rot = (self.x_rot as f64 - yo as f64 * 0.15) as f32;
        if self.x_rot < -90.0 {
            self.x_rot = -90.0;
        }
        if self.x_rot > 90.0 {
            self.x_rot = 90.0;
        }
        self.x_rot_o += self.x_rot - x_rot_old;
        self.y_rot_o += self.y_rot - y_rot_old;
    }

    /// `moveRelative`: accelerates by `speed` toward the input `(xa, za)`, turned by the body's yaw.
    pub fn move_relative(&mut self, xa: f32, za: f32, speed: f32) {
        let mut dist = mth::sqrt(xa * xa + za * za);
        if dist < 0.01 {
            return;
        }
        if dist < 1.0 {
            dist = 1.0;
        }
        dist = speed / dist;
        let xa = xa * dist;
        let za = za * dist;
        let sin = mth::sin(self.y_rot * std::f32::consts::PI / 180.0);
        let cos = mth::cos(self.y_rot * std::f32::consts::PI / 180.0);
        self.xd += (xa * cos - za * sin) as f64;
        self.zd += (za * cos + xa * sin) as f64;
    }

    /// `absMoveTo`.
    pub fn abs_move_to(&mut self, x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32) {
        self.x = x;
        self.xo = x;
        self.y = y;
        self.yo = y;
        self.z = z;
        self.zo = z;
        self.y_rot = y_rot;
        self.y_rot_o = y_rot;
        self.x_rot = x_rot;
        self.x_rot_o = x_rot;
        self.y_slide_offset = 0.0;
        let y_rot_diff = (self.y_rot_o - y_rot) as f64;
        if y_rot_diff < -180.0 {
            self.y_rot_o += 360.0;
        }
        if y_rot_diff >= 180.0 {
            self.y_rot_o -= 360.0;
        }
        self.set_pos(self.x, self.y, self.z);
        self.set_rot(y_rot, x_rot);
    }

    /// `moveTo`: places it with its feet at `y` (its eyes, for a player, are `heightOffset` higher).
    pub fn move_to(&mut self, x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32) {
        self.x = x;
        self.xo = x;
        self.x_old = x;
        self.y = y + self.height_offset as f64;
        self.yo = self.y;
        self.y_old = self.y;
        self.z = z;
        self.zo = z;
        self.z_old = z;
        self.y_rot = y_rot;
        self.x_rot = x_rot;
        self.set_pos(self.x, self.y, self.z);
    }

    /// `distanceTo(Entity)`: in floats.
    pub fn distance_to(&self, e: &EntityBase) -> f32 {
        let xd = (self.x - e.x) as f32;
        let yd = (self.y - e.y) as f32;
        let zd = (self.z - e.z) as f32;
        mth::sqrt(xd * xd + yd * yd + zd * zd)
    }

    /// `distanceToSqr(x, y, z)`.
    pub fn distance_to_sqr_xyz(&self, x2: f64, y2: f64, z2: f64) -> f64 {
        let xd = self.x - x2;
        let yd = self.y - y2;
        let zd = self.z - z2;
        xd * xd + yd * yd + zd * zd
    }

    /// `distanceTo(x, y, z)`: through `Mth.sqrt`, so a float widened again.
    pub fn distance_to_xyz(&self, x2: f64, y2: f64, z2: f64) -> f64 {
        mth::sqrt_f64(self.distance_to_sqr_xyz(x2, y2, z2)) as f64
    }

    /// `distanceToSqr(Entity)`.
    pub fn distance_to_sqr(&self, e: &EntityBase) -> f64 {
        self.distance_to_sqr_xyz(e.x, e.y, e.z)
    }

    /// `markHurt`.
    pub fn mark_hurt(&mut self) {
        self.hurt_marked = true;
    }

    /// `getSharedFlag`: 0 on fire, 1 sneaking, 2 riding.
    pub fn get_shared_flag(&self, flag: i32) -> bool {
        (self.entity_data.get_byte(0) as i32 & 1 << flag) != 0
    }

    /// `setSharedFlag`.
    pub fn set_shared_flag(&mut self, flag: i32, value: bool) {
        let current = self.entity_data.get_byte(0) as i32;
        let v = if value { current | 1 << flag } else { current & !(1 << flag) };
        self.entity_data.set_byte(0, v as i8);
    }

    /// `isOnFire`.
    pub fn is_on_fire(&self) -> bool {
        self.on_fire > 0 || self.get_shared_flag(0)
    }

    /// `isRiding`.
    pub fn is_riding(&self) -> bool {
        self.riding.is_some() || self.get_shared_flag(2)
    }

    /// `setSneaking`.
    pub fn set_sneaking(&mut self, sneaking: bool) {
        self.set_shared_flag(1, sneaking);
    }

    /// `isWasInWater`.
    pub fn is_was_in_water(&self) -> bool {
        self.was_in_water
    }

    /// `shouldRender(c)`.
    pub fn should_render_distance(&self, c: Vec3) -> f64 {
        let xd = self.x - c.x;
        let yd = self.y - c.y;
        let zd = self.z - c.z;
        xd * xd + yd * yd + zd * zd
    }

    /// `newDoubleList`.
    pub fn new_double_list(values: &[f64]) -> ListTag {
        ListTag::from(values.to_vec())
    }

    /// `newFloatList`.
    pub fn new_float_list(values: &[f32]) -> ListTag {
        ListTag::from(values.to_vec())
    }
}

/// Who caused damage (Java's `Entity source`, which may be null). An entity acting is out of the arena, so it comes
/// as a reference. [`Source::Itself`] is the entity being hurt, as when an arrow comes back to its shooter.
pub enum Source<'a> {
    None,
    Entity(&'a mut dyn Entity),
    Itself,
}

impl Source<'_> {
    /// A shorter-lived copy, to pass on.
    pub fn reborrow(&mut self) -> Source<'_> {
        match self {
            Source::None => Source::None,
            Source::Entity(e) => Source::Entity(&mut **e),
            Source::Itself => Source::Itself,
        }
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Source::None)
    }

    /// Its id; `me` is the entity being hurt.
    pub fn id(&self, me: EntityId) -> Option<EntityId> {
        match self {
            Source::None => None,
            Source::Entity(e) => Some(e.base().id),
            Source::Itself => Some(me),
        }
    }

    /// Its kind; `me` is the entity being hurt.
    pub fn kind(&self, me: EntityKind) -> Option<EntityKind> {
        match self {
            Source::None => None,
            Source::Entity(e) => Some(e.kind()),
            Source::Itself => Some(me),
        }
    }

    /// Its place, or `me`'s.
    pub fn xz(&self, me: &EntityBase) -> Option<(f64, f64)> {
        match self {
            Source::None => None,
            Source::Entity(e) => Some((e.base().x, e.base().z)),
            Source::Itself => Some((me.x, me.z)),
        }
    }
}

/// What every entity can do. See the module docs.
pub trait Entity: Any + Send + Sync {
    fn base(&self) -> &EntityBase;

    fn base_mut(&mut self) -> &mut EntityBase;

    fn as_any(&self) -> &dyn Any;

    fn as_any_mut(&mut self) -> &mut dyn Any;

    /// Itself as an entity, for code that holds it through a narrower trait.
    fn as_entity(&self) -> &dyn Entity;

    fn as_entity_mut(&mut self) -> &mut dyn Entity;

    /// Its class (`getClass()`).
    fn kind(&self) -> EntityKind {
        EntityKind::Other
    }

    fn as_mob(&self) -> Option<&dyn Mob> {
        None
    }

    fn as_mob_mut(&mut self) -> Option<&mut dyn Mob> {
        None
    }

    fn as_pathfinder_mob(&self) -> Option<&dyn PathfinderMob> {
        None
    }

    fn as_pathfinder_mob_mut(&mut self) -> Option<&mut dyn PathfinderMob> {
        None
    }

    fn as_monster_mut(&mut self) -> Option<&mut dyn Monster> {
        None
    }

    fn as_player(&self) -> Option<&dyn Player> {
        None
    }

    fn as_player_mut(&mut self) -> Option<&mut dyn Player> {
        None
    }

    /// `tick`.
    fn tick(&mut self, level: &mut Level) {
        if let Some(m) = self.as_monster_mut() {
            monster::monster_tick(m, level);
        } else if let Some(p) = self.as_player_mut() {
            player::player_tick(p, level);
        } else if let Some(m) = self.as_mob_mut() {
            mob::mob_tick(m, level);
        } else {
            entity_tick(self.as_entity_mut(), level);
        }
    }

    /// `baseTick`.
    fn base_tick(&mut self, level: &mut Level) {
        if let Some(m) = self.as_mob_mut() {
            mob::mob_base_tick(m, level);
        } else {
            entity_base_tick(self.as_entity_mut(), level);
        }
    }

    /// `rideTick`: a tick while riding.
    fn ride_tick(&mut self, level: &mut Level) {
        if let Some(p) = self.as_player_mut() {
            player::player_ride_tick(p, level);
        } else if let Some(m) = self.as_mob_mut() {
            mob::mob_ride_tick(m, level);
        } else {
            entity_ride_tick(self.as_entity_mut(), level);
        }
    }

    /// `remove()`.
    fn remove(&mut self, level: &mut Level) {
        if let Some(p) = self.as_player_mut() {
            player::player_remove(p, level);
        } else {
            self.base_mut().removed = true;
        }
    }

    /// `outOfWorld`: it fell below y = -64.
    fn out_of_world(&mut self, level: &mut Level) {
        if self.as_mob().is_some() {
            self.hurt(level, Source::None, 4);
        } else {
            self.remove(level);
        }
    }

    /// `move`.
    fn move_(&mut self, level: &mut Level, xa: f64, ya: f64, za: f64) {
        entity_move(self.as_entity_mut(), level, xa, ya, za);
    }

    /// `makeStepSound`: whether walking makes step sounds and steps on blocks.
    fn make_step_sound(&self) -> bool {
        true
    }

    /// `getCollideBox`: the box others collide with (boats, minecarts), or none.
    fn get_collide_box(&self) -> Option<Aabb> {
        None
    }

    /// `getCollideAgainstBox(other)`: the box this entity collides with when moving into `other`, or none.
    fn get_collide_against_box(&self, other: &dyn Entity) -> Option<Aabb> {
        let _ = other;
        None
    }

    /// `burn`.
    fn burn(&mut self, level: &mut Level, dmg: i32) {
        if !self.base().fire_immune {
            self.hurt(level, Source::None, dmg);
        }
    }

    /// `causeFallDamage`.
    fn cause_fall_damage(&mut self, level: &mut Level, distance: f32) {
        if let Some(p) = self.as_player_mut() {
            player::player_cause_fall_damage(p, level, distance);
        } else if self.kind().is_flying_mob() {
        } else if let Some(m) = self.as_mob_mut() {
            mob::mob_cause_fall_damage(m, level, distance);
        } else {
            entity_cause_fall_damage(self.as_entity_mut(), level, distance);
        }
    }

    /// `isInWater`: in water, which pushes it with its flow.
    fn is_in_water(&mut self, level: &mut Level) -> bool {
        entity_is_in_water(self.as_entity_mut(), level)
    }

    /// `isWasInWater`: whether it was in water at its last base tick. The squid looks again, and is pushed again.
    fn is_was_in_water(&mut self, level: &mut Level) -> bool {
        let _ = level;
        self.base().was_in_water
    }

    /// `getHeadHeight`.
    fn get_head_height(&self) -> f32 {
        if let Some(p) = self.as_player() {
            player::player_get_head_height(p)
        } else if self.as_mob().is_some() {
            self.base().bb_height * 0.85
        } else {
            0.0
        }
    }

    /// `playerTouch`: a player's box met its own.
    fn player_touch(&mut self, level: &mut Level, player: &mut dyn Player) {
        let _ = (level, player);
    }

    /// `push(Entity)`: pushes it and `e` apart.
    fn push_entity(&mut self, level: &mut Level, e: &mut dyn Entity) {
        entity_push_entity(self.as_entity_mut(), level, e);
    }

    /// `push(xa, ya, za)`.
    fn push(&mut self, level: &mut Level, xa: f64, ya: f64, za: f64) {
        let _ = level;
        let b = self.base_mut();
        b.xd += xa;
        b.yd += ya;
        b.zd += za;
    }

    /// `checkFallDamage(ya, onGround)`, called by `move`: counts the fall, and hurts on landing. The server's player
    /// does nothing here; it takes its falls from its client's moves (WP11).
    fn check_fall_damage(&mut self, level: &mut Level, ya: f64, on_ground: bool) {
        entity_check_fall_damage(self.as_entity_mut(), level, ya, on_ground);
    }

    /// `hurt(source, damage)`: whether it took the damage.
    fn hurt(&mut self, level: &mut Level, source: Source<'_>, damage: i32) -> bool {
        if let Some(p) = self.as_player_mut() {
            player::player_hurt(p, level, source, damage)
        } else if let Some(m) = self.as_monster_mut() {
            monster::monster_hurt(m, level, source, damage)
        } else if let Some(m) = self.as_mob_mut() {
            mob::mob_hurt(m, level, source, damage)
        } else {
            let _ = (level, source, damage);
            self.base_mut().mark_hurt();
            false
        }
    }

    /// `isPickable`: a player's crosshair can pick it.
    fn is_pickable(&self) -> bool {
        if self.as_mob().is_some() { !self.base().removed } else { false }
    }

    /// `isPushable`: other entities push it.
    fn is_pushable(&self) -> bool {
        if self.as_mob().is_some() { !self.base().removed } else { false }
    }

    /// `awardKillScore(victim, score)`.
    fn award_kill_score(&mut self, level: &mut Level, victim: EntityKind, score: i32) {
        if let Some(p) = self.as_player_mut() {
            player::player_award_kill_score(p, level, victim, score);
        }
    }

    /// `mobKilled(mob)`.
    fn mob_killed(&mut self, level: &mut Level, victim: EntityKind) {
        if let Some(p) = self.as_player_mut() {
            player::player_mob_killed(p, level, victim);
        }
    }

    /// `shouldRenderAtSqrDistance`.
    fn should_render_at_sqr_distance(&self, distance: f64) -> bool {
        let size = self.base().bb.get_size() * 64.0 * self.base().view_scale;
        distance < size * size
    }

    /// `getTexture`: the texture it is drawn with.
    fn get_texture(&self) -> Option<&str> {
        self.as_mob().map(|m| m.mob().texture_name)
    }

    /// `addAdditonalSaveData`: what its class saves.
    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        if let Some(p) = self.as_player() {
            player::player_add_additional_save_data(p, tag);
        } else if let Some(m) = self.as_mob() {
            mob::mob_add_additional_save_data(m, tag);
        }
    }

    /// `readAdditionalSaveData`.
    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        if let Some(p) = self.as_player_mut() {
            player::player_read_additional_save_data(p, tag);
        } else if let Some(m) = self.as_mob_mut() {
            mob::mob_read_additional_save_data(m, tag);
        }
    }

    /// `isAlive`.
    fn is_alive(&self) -> bool {
        match self.as_mob() {
            Some(m) => !self.base().removed && m.mob().health > 0,
            None => !self.base().removed,
        }
    }

    /// `isInWall`: its head is in a solid block.
    fn is_in_wall(&self, level: &Level) -> bool {
        if self.as_player().is_some_and(|p| p.player().player_is_sleeping) {
            return false;
        }
        entity_is_in_wall(self.as_entity(), level)
    }

    /// `interact(player)`: a player's right click. Whether it did something.
    fn interact(&mut self, level: &mut Level, player: &mut dyn Player) -> bool {
        let _ = (level, player);
        false
    }

    /// `positionRider`: puts its rider in place.
    fn position_rider(&self, rider: &mut dyn Entity) {
        entity_position_rider(self.as_entity(), rider);
    }

    /// `getRidingHeight`: how far above its seat a rider's place is.
    fn get_riding_height(&self) -> f64 {
        match self.as_player() {
            Some(_) => (self.base().height_offset - 0.5) as f64,
            None => self.base().height_offset as f64,
        }
    }

    /// `getRideHeight`: the height of its seat.
    fn get_ride_height(&self) -> f64 {
        self.base().bb_height as f64 * 0.75
    }

    /// `lerpTo`: a place the server sent, reached over `steps` ticks.
    fn lerp_to(&mut self, level: &Level, x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32, steps: i32) {
        if let Some(m) = self.as_mob_mut() {
            mob::mob_lerp_to(m, x, y, z, y_rot, x_rot, steps);
        } else {
            entity_lerp_to(self.as_entity_mut(), level, x, y, z, y_rot, x_rot);
        }
    }

    /// `getPickRadius`.
    fn get_pick_radius(&self) -> f32 {
        0.1
    }

    /// `getLookAngle`.
    fn get_look_angle(&self) -> Option<Vec3> {
        self.as_mob().map(|m| mob::mob_get_view_vector(m, 1.0))
    }

    /// `handleInsidePortal`.
    fn handle_inside_portal(&mut self, level: &mut Level) {
        if let Some(p) = self.as_player_mut() {
            player::player_handle_inside_portal(p, level);
        }
    }

    /// `lerpMotion`: a motion the server sent.
    fn lerp_motion(&mut self, xd: f64, yd: f64, zd: f64) {
        let b = self.base_mut();
        b.xd = xd;
        b.yd = yd;
        b.zd = zd;
    }

    /// `handleEntityEvent`: an event the server broadcast (2 hurt, 3 died, ...).
    fn handle_entity_event(&mut self, level: &mut Level, event: i8) {
        if let Some(m) = self.as_mob_mut() {
            mob::mob_handle_entity_event(m, level, event);
        }
    }

    /// `animateHurt`.
    fn animate_hurt(&mut self) {
        if let Some(m) = self.as_mob_mut() {
            let mb = m.mob_mut();
            mb.hurt_time = 10;
            mb.hurt_duration = 10;
            mb.hurt_dir = 0.0;
        }
    }

    /// `setEquippedSlot`: what the server says it holds or wears. The client's remote player overrides it.
    fn set_equipped_slot(&mut self, slot: i32, item: i32, aux_value: i32) {
        let _ = (slot, item, aux_value);
    }

    /// `isSneaking`.
    fn is_sneaking(&self) -> bool {
        self.base().get_shared_flag(1)
    }

    /// `lightningHit`.
    fn lightning_hit(&mut self, level: &mut Level) {
        entity_lightning_hit(self.as_entity_mut(), level);
    }

    /// `instanceof Player`.
    fn is_player(&self) -> bool {
        self.kind().is_player()
    }

    /// `Player.canDestroy(tile)`: whether its tool harvests the block.
    fn can_destroy(&self, tile: i32) -> bool {
        match self.as_player() {
            Some(p) => player::player_can_destroy(p, tile),
            None => true,
        }
    }

    /// `Player.getDestroySpeed(tile)`: how fast it digs the block. It needs the level to know if it is under water.
    fn get_destroy_speed(&self, level: &Level, tile: i32) -> f32 {
        match self.as_player() {
            Some(p) => player::player_get_destroy_speed(p, level, tile),
            None => 1.0,
        }
    }
}

impl dyn Entity {
    #[inline]
    pub fn id(&self) -> EntityId {
        self.base().id
    }

    pub fn downcast_ref<T: Entity>(&self) -> Option<&T> {
        self.as_any().downcast_ref::<T>()
    }

    pub fn downcast_mut<T: Entity>(&mut self) -> Option<&mut T> {
        self.as_any_mut().downcast_mut::<T>()
    }

    /// `save(tag)`: its id and data, unless it is removed or has no save id. Whether it saved.
    pub fn save(&self, tag: &mut CompoundTag) -> bool {
        match entity_io::get_encode_id(self.kind()) {
            Some(id) if !self.base().removed => {
                tag.put_string("id", id);
                self.save_without_id(tag);
                true
            }
            _ => false,
        }
    }

    /// `saveWithoutId`.
    pub fn save_without_id(&self, tag: &mut CompoundTag) {
        let b = self.base();
        tag.put_list("Pos", EntityBase::new_double_list(&[b.x, b.y + b.y_slide_offset as f64, b.z]));
        tag.put_list("Motion", EntityBase::new_double_list(&[b.xd, b.yd, b.zd]));
        tag.put_list("Rotation", EntityBase::new_float_list(&[b.y_rot, b.x_rot]));
        tag.put_float("FallDistance", b.fall_distance);
        tag.put_short("Fire", b.on_fire as i16);
        tag.put_short("Air", b.air_supply as i16);
        tag.put_boolean("OnGround", b.on_ground);
        self.add_additional_save_data(tag);
    }

    /// `load(tag)`. A list too short throws in Java; it reads as zero here.
    pub fn load(&mut self, tag: &CompoundTag) {
        let pos = tag.get_list("Pos");
        let motion = tag.get_list("Motion");
        let rotation = tag.get_list("Rotation");
        let b = self.base_mut();
        b.xd = motion.get_double(0);
        b.yd = motion.get_double(1);
        b.zd = motion.get_double(2);
        if b.xd.abs() > 10.0 {
            b.xd = 0.0;
        }
        if b.yd.abs() > 10.0 {
            b.yd = 0.0;
        }
        if b.zd.abs() > 10.0 {
            b.zd = 0.0;
        }
        b.x = pos.get_double(0);
        b.xo = b.x;
        b.x_old = b.x;
        b.y = pos.get_double(1);
        b.yo = b.y;
        b.y_old = b.y;
        b.z = pos.get_double(2);
        b.zo = b.z;
        b.z_old = b.z;
        b.y_rot = rotation.get_float(0);
        b.y_rot_o = b.y_rot;
        b.x_rot = rotation.get_float(1);
        b.x_rot_o = b.x_rot;
        b.fall_distance = tag.get_float("FallDistance");
        b.on_fire = tag.get_short("Fire") as i32;
        b.air_supply = tag.get_short("Air") as i32;
        b.on_ground = tag.get_boolean("OnGround");
        b.set_pos(b.x, b.y, b.z);
        b.set_rot(b.y_rot, b.x_rot);
        self.read_additional_save_data(tag);
    }
}

/// Implements [`Entity`]'s required methods for a struct that derefs, through its class's base structs, to
/// [`EntityBase`].
#[macro_export]
macro_rules! entity_common {
    ($kind:expr) => {
        fn base(&self) -> &$crate::entity::EntityBase {
            self
        }

        fn base_mut(&mut self) -> &mut $crate::entity::EntityBase {
            self
        }

        fn as_any(&self) -> &dyn ::std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn ::std::any::Any {
            self
        }

        fn as_entity(&self) -> &dyn $crate::entity::Entity {
            self
        }

        fn as_entity_mut(&mut self) -> &mut dyn $crate::entity::Entity {
            self
        }

        fn kind(&self) -> $crate::entity::EntityKind {
            $kind
        }
    };
}

/// Implements [`Entity::as_mob`] and [`Entity::as_mob_mut`].
#[macro_export]
macro_rules! entity_as_mob {
    () => {
        fn as_mob(&self) -> Option<&dyn $crate::entity::Mob> {
            Some(self)
        }

        fn as_mob_mut(&mut self) -> Option<&mut dyn $crate::entity::Mob> {
            Some(self)
        }
    };
}

/// Implements [`Entity::as_mob`], [`Entity::as_pathfinder_mob`] and their `_mut`s.
#[macro_export]
macro_rules! entity_as_pathfinder_mob {
    () => {
        $crate::entity_as_mob!();

        fn as_pathfinder_mob(&self) -> Option<&dyn $crate::entity::PathfinderMob> {
            Some(self)
        }

        fn as_pathfinder_mob_mut(&mut self) -> Option<&mut dyn $crate::entity::PathfinderMob> {
            Some(self)
        }
    };
}

/// As [`entity_as_pathfinder_mob`], and [`Entity::as_monster_mut`].
#[macro_export]
macro_rules! entity_as_monster {
    () => {
        $crate::entity_as_pathfinder_mob!();

        fn as_monster_mut(&mut self) -> Option<&mut dyn $crate::entity::Monster> {
            Some(self)
        }
    };
}

/// Whether the entity with this id is gone: removed, or not found at all (it left the level so long ago that its grave
/// is empty; Java's object was marked removed before it left the level's lists).
pub fn is_removed(level: &Level, id: EntityId) -> bool {
    level.entities.get(id).is_none_or(|e| e.base().removed)
}

/// `target.hurt(source, dmg)` for an entity acting on another's behalf (an arrow for its owner): both are looked up
/// in the level, or in the graves of those that left it. A source that is not found (acting right now, or long gone)
/// counts as none; the target hurt by itself gets [`Source::Itself`]. Whether it took the damage; false if the
/// target is not found.
pub fn hurt_by(level: &mut Level, target: EntityId, source: Option<EntityId>, dmg: i32) -> bool {
    match source {
        Some(s) if s == target => level.with_entity(target, |t, level| t.hurt(level, Source::Itself, dmg)),
        Some(s) if level.entities.contains(s) => level
            .with_entity(s, |s, level| level.with_entity(target, |t, level| t.hurt(level, Source::Entity(s), dmg)))
            .flatten(),
        _ => level.with_entity(target, |t, level| t.hurt(level, Source::None, dmg)),
    }
    .unwrap_or(false)
}

/// `level.playSound(entity, ...)`: at its feet.
pub fn play_sound(level: &mut Level, b: &EntityBase, name: &str, volume: f32, pitch: f32) {
    level.play_sound(b.x, b.y - b.height_offset as f64, b.z, name, volume, pitch);
}

// The collision list `move` reuses, as Java's level reused its `boxes`. The lint misfires on a `const` initialiser.
thread_local! {
    #[allow(clippy::missing_const_for_thread_local)]
    static CUBES: Cell<Vec<Aabb>> = const { Cell::new(Vec::new()) };
}

/// Runs `f` with the reusable collision list.
pub fn with_cubes<R>(f: impl FnOnce(&mut Vec<Aabb>) -> R) -> R {
    let mut boxes = CUBES.with(|c| c.take());
    let r = f(&mut boxes);
    CUBES.with(|c| c.set(boxes));
    r
}

/// `getCubes(this, box).size() == 0`.
pub(crate) fn no_cubes(level: &Level, e: &dyn Entity, bb: &Aabb, boxes: &mut Vec<Aabb>) -> bool {
    level.get_cubes_into(e, bb, boxes);
    boxes.is_empty()
}

/// `Entity.tick`.
pub fn entity_tick(e: &mut dyn Entity, level: &mut Level) {
    e.base_tick(level);
}

/// `Entity.baseTick`.
pub fn entity_base_tick(e: &mut dyn Entity, level: &mut Level) {
    if let Some(v) = e.base().riding {
        if is_removed(level, v) {
            e.base_mut().riding = None;
        }
    }
    {
        let b = e.base_mut();
        b.tick_count = b.tick_count.wrapping_add(1);
        b.walk_dist_o = b.walk_dist;
        b.xo = b.x;
        b.yo = b.y;
        b.zo = b.z;
        b.x_rot_o = b.x_rot;
        b.y_rot_o = b.y_rot;
    }
    if e.is_in_water(level) {
        let b = e.base_mut();
        if !b.was_in_water && !b.first_tick {
            let mut speed =
                mth::sqrt_f64(b.xd * b.xd * 0.2f32 as f64 + b.yd * b.yd + b.zd * b.zd * 0.2f32 as f64) * 0.2;
            if speed > 1.0 {
                speed = 1.0;
            }
            let pitch = 1.0 + (b.random.next_float() - b.random.next_float()) * 0.4;
            play_sound(level, b, "random.splash", speed, pitch);
            let yt = mth::floor_f64(b.bb.y0) as f32;
            let mut i = 0;
            while (i as f32) < 1.0 + b.bb_width * 20.0 {
                let xo = (b.random.next_float() * 2.0 - 1.0) * b.bb_width;
                let zo = (b.random.next_float() * 2.0 - 1.0) * b.bb_width;
                let yd = b.yd - (b.random.next_float() * 0.2) as f64;
                level.add_particle("bubble", b.x + xo as f64, (yt + 1.0) as f64, b.z + zo as f64, b.xd, yd, b.zd);
                i += 1;
            }
            let mut i = 0;
            while (i as f32) < 1.0 + b.bb_width * 20.0 {
                let xo = (b.random.next_float() * 2.0 - 1.0) * b.bb_width;
                let zo = (b.random.next_float() * 2.0 - 1.0) * b.bb_width;
                level.add_particle("splash", b.x + xo as f64, (yt + 1.0) as f64, b.z + zo as f64, b.xd, b.yd, b.zd);
                i += 1;
            }
        }
        b.fall_distance = 0.0;
        b.was_in_water = true;
        b.on_fire = 0;
    } else {
        e.base_mut().was_in_water = false;
    }

    if level.is_online {
        e.base_mut().on_fire = 0;
    } else if e.base().on_fire > 0 {
        if e.base().fire_immune {
            let b = e.base_mut();
            b.on_fire -= 4;
            if b.on_fire < 0 {
                b.on_fire = 0;
            }
        } else {
            if e.base().on_fire % 20 == 0 {
                e.hurt(level, Source::None, 1);
            }
            e.base_mut().on_fire -= 1;
        }
    }

    if entity_is_in_lava(e.base(), level) {
        entity_lava_hurt(e, level);
    }
    if e.base().y < -64.0 {
        e.out_of_world(level);
    }
    if !level.is_online {
        let b = e.base_mut();
        let on_fire = b.on_fire > 0;
        b.set_shared_flag(0, on_fire);
        let riding = b.riding.is_some();
        b.set_shared_flag(2, riding);
    }
    e.base_mut().first_tick = false;
}

/// `lavaHurt`.
pub fn entity_lava_hurt(e: &mut dyn Entity, level: &mut Level) {
    if !e.base().fire_immune {
        e.hurt(level, Source::None, 4);
        e.base_mut().on_fire = 600;
    }
}

/// `isFree(xa, ya, za)`: no collision box and no liquid where it would be.
pub fn entity_is_free(e: &dyn Entity, level: &Level, xa: f64, ya: f64, za: f64) -> bool {
    let bb = e.base().bb.moved(xa, ya, za);
    with_cubes(|boxes| no_cubes(level, e, &bb, boxes)) && !level.contains_any_liquid(&bb)
}

/// `Entity.move`: moves by `(xa, ya, za)` against the collision boxes, y first, then x, then z; steps up by
/// `footSize`; keeps a sneaking player from walking off an edge; then steps on, and is inside, the blocks it meets.
pub fn entity_move(e: &mut dyn Entity, level: &mut Level, xa: f64, ya: f64, za: f64) {
    with_cubes(|boxes| entity_move_with(e, level, xa, ya, za, boxes));
}

fn entity_move_with(
    e: &mut dyn Entity,
    level: &mut Level,
    mut xa: f64,
    mut ya: f64,
    mut za: f64,
    boxes: &mut Vec<Aabb>,
) {
    if e.base().no_physics {
        let b = e.base_mut();
        b.bb.move_by(xa, ya, za);
        b.x = (b.bb.x0 + b.bb.x1) / 2.0;
        b.y = b.bb.y0 + b.height_offset as f64 - b.y_slide_offset as f64;
        b.z = (b.bb.z0 + b.bb.z1) / 2.0;
        return;
    }
    let b = e.base_mut();
    b.y_slide_offset *= 0.4;
    let xo = b.x;
    let zo = b.z;
    if b.hovered {
        b.hovered = false;
        xa *= 0.25;
        ya *= 0.05f32 as f64;
        za *= 0.25;
        b.xd = 0.0;
        b.yd = 0.0;
        b.zd = 0.0;
    }
    let mut xa_org = xa;
    let ya_org = ya;
    let mut za_org = za;
    let bb_org = b.bb;
    let sneaking = e.base().on_ground && e.is_sneaking();
    if sneaking {
        let d = 0.05;
        while xa != 0.0 && no_cubes(level, e, &e.base().bb.moved(xa, -1.0, 0.0), boxes) {
            if xa < d && xa >= -d {
                xa = 0.0;
            } else if xa > 0.0 {
                xa -= d;
            } else {
                xa += d;
            }
            xa_org = xa;
        }
        while za != 0.0 && no_cubes(level, e, &e.base().bb.moved(0.0, -1.0, za), boxes) {
            if za < d && za >= -d {
                za = 0.0;
            } else if za > 0.0 {
                za -= d;
            } else {
                za += d;
            }
            za_org = za;
        }
    }

    let expanded = e.base().bb.expand(xa, ya, za);
    level.get_cubes_into(e.as_entity(), &expanded, boxes);
    let b = e.base_mut();
    for c in boxes.iter() {
        ya = c.clip_y_collide(&b.bb, ya);
    }
    b.bb.move_by(0.0, ya, 0.0);
    if !b.slide && ya_org != ya {
        za = 0.0;
        ya = 0.0;
        xa = 0.0;
    }
    let og = b.on_ground || ya_org != ya && ya_org < 0.0;
    for c in boxes.iter() {
        xa = c.clip_x_collide(&b.bb, xa);
    }
    b.bb.move_by(xa, 0.0, 0.0);
    if !b.slide && xa_org != xa {
        za = 0.0;
        ya = 0.0;
        xa = 0.0;
    }
    for c in boxes.iter() {
        za = c.clip_z_collide(&b.bb, za);
    }
    b.bb.move_by(0.0, 0.0, za);
    if !b.slide && za_org != za {
        za = 0.0;
        ya = 0.0;
        xa = 0.0;
    }

    if b.foot_size > 0.0 && og && (sneaking || b.y_slide_offset < 0.05) && (xa_org != xa || za_org != za) {
        let xa_n = xa;
        let ya_n = ya;
        let za_n = za;
        xa = xa_org;
        ya = b.foot_size as f64;
        za = za_org;
        let normal = b.bb;
        b.bb = bb_org;
        let expanded = b.bb.expand(xa, ya, za);
        level.get_cubes_into(e.as_entity(), &expanded, boxes);
        let b = e.base_mut();
        for c in boxes.iter() {
            ya = c.clip_y_collide(&b.bb, ya);
        }
        b.bb.move_by(0.0, ya, 0.0);
        if !b.slide && ya_org != ya {
            za = 0.0;
            ya = 0.0;
            xa = 0.0;
        }
        for c in boxes.iter() {
            xa = c.clip_x_collide(&b.bb, xa);
        }
        b.bb.move_by(xa, 0.0, 0.0);
        if !b.slide && xa_org != xa {
            za = 0.0;
            ya = 0.0;
            xa = 0.0;
        }
        for c in boxes.iter() {
            za = c.clip_z_collide(&b.bb, za);
        }
        b.bb.move_by(0.0, 0.0, za);
        if !b.slide && za_org != za {
            za = 0.0;
            ya = 0.0;
            xa = 0.0;
        }
        if !b.slide && ya_org != ya {
            za = 0.0;
            ya = 0.0;
            xa = 0.0;
        } else {
            ya = -b.foot_size as f64;
            for c in boxes.iter() {
                ya = c.clip_y_collide(&b.bb, ya);
            }
            b.bb.move_by(0.0, ya, 0.0);
        }
        if xa_n * xa_n + za_n * za_n >= xa * xa + za * za {
            xa = xa_n;
            ya = ya_n;
            za = za_n;
            b.bb = normal;
        } else {
            // (int) of the double truncates toward zero, as Java's cast did.
            let offs = b.bb.y0 - (b.bb.y0 as i32) as f64;
            if offs > 0.0 {
                b.y_slide_offset = (b.y_slide_offset as f64 + (offs + 0.01)) as f32;
            }
        }
    }

    let b = e.base_mut();
    b.x = (b.bb.x0 + b.bb.x1) / 2.0;
    b.y = b.bb.y0 + b.height_offset as f64 - b.y_slide_offset as f64;
    b.z = (b.bb.z0 + b.bb.z1) / 2.0;
    b.horizontal_collision = xa_org != xa || za_org != za;
    b.vertical_collision = ya_org != ya;
    b.on_ground = ya_org != ya && ya_org < 0.0;
    b.collision = b.horizontal_collision || b.vertical_collision;
    let on_ground = b.on_ground;
    e.check_fall_damage(level, ya, on_ground);
    let b = e.base_mut();
    if xa_org != xa {
        b.xd = 0.0;
    }
    if ya_org != ya {
        b.yd = 0.0;
    }
    if za_org != za {
        b.zd = 0.0;
    }

    let xm = b.x - xo;
    let zm = b.z - zo;
    if e.make_step_sound() && !sneaking && e.base().riding.is_none() {
        let b = e.base_mut();
        b.walk_dist = (b.walk_dist as f64 + mth::sqrt_f64(xm * xm + zm * zm) as f64 * 0.6) as f32;
        let xt = mth::floor_f64(b.x);
        let yt = mth::floor_f64(b.y - 0.2f32 as f64 - b.height_offset as f64);
        let zt = mth::floor_f64(b.z);
        let mut under = level.get_tile(xt, yt, zt);
        if level.get_tile(xt, yt - 1, zt) == tile::FENCE {
            under = level.get_tile(xt, yt - 1, zt);
        }
        if b.walk_dist > b.next_step as f32 && under > 0 {
            b.next_step += 1;
            if let Some(block) = blocks().get(under) {
                if level.get_tile(xt, yt + 1, zt) == tile::TOP_SNOW {
                    let sound = blocks().block(tile::TOP_SNOW).props().sound_type;
                    play_sound(level, b, sound.get_step_sound(), sound.get_volume() * 0.15, sound.get_pitch());
                } else if !block.material().is_liquid() {
                    let sound = block.props().sound_type;
                    play_sound(level, b, sound.get_step_sound(), sound.get_volume() * 0.15, sound.get_pitch());
                }
                block.step_on(level, xt, yt, zt, e.as_entity_mut());
            }
        }
    }

    let bb = e.base().bb;
    let x0 = mth::floor_f64(bb.x0 + 0.001);
    let y0 = mth::floor_f64(bb.y0 + 0.001);
    let z0 = mth::floor_f64(bb.z0 + 0.001);
    let x1 = mth::floor_f64(bb.x1 - 0.001);
    let y1 = mth::floor_f64(bb.y1 - 0.001);
    let z1 = mth::floor_f64(bb.z1 - 0.001);
    if level.has_chunks_at(x0, y0, z0, x1, y1, z1) {
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    let t = level.get_tile(x, y, z);
                    if t > 0 {
                        if let Some(block) = blocks().get(t) {
                            block.entity_inside(level, x, y, z, e.as_entity_mut());
                        }
                    }
                }
            }
        }
    }

    let water = entity_is_in_water_or_rained_on(e.base(), level);
    if level.contains_fire_tile(&e.base().bb.shrink(0.001, 0.001, 0.001)) {
        e.burn(level, 1);
        if !water {
            let b = e.base_mut();
            b.on_fire += 1;
            if b.on_fire == 0 {
                b.on_fire = 300;
            }
        }
    } else if e.base().on_fire <= 0 {
        let b = e.base_mut();
        b.on_fire = -b.flame_time;
    }
    if water && e.base().on_fire > 0 {
        let b = e.base_mut();
        let pitch = 1.6 + (b.random.next_float() - b.random.next_float()) * 0.4;
        play_sound(level, b, "random.fizz", 0.7, pitch);
        b.on_fire = -b.flame_time;
    }
}

/// `checkFallDamage`.
pub fn entity_check_fall_damage(e: &mut dyn Entity, level: &mut Level, ya: f64, on_ground: bool) {
    if on_ground {
        let fall = e.base().fall_distance;
        if fall > 0.0 {
            e.cause_fall_damage(level, fall);
            e.base_mut().fall_distance = 0.0;
        }
    } else if ya < 0.0 {
        let b = e.base_mut();
        b.fall_distance = (b.fall_distance as f64 - ya) as f32;
    }
}

/// `Entity.causeFallDamage`: passes the fall to its rider.
pub fn entity_cause_fall_damage(e: &mut dyn Entity, level: &mut Level, distance: f32) {
    if let Some(rider) = e.base().rider {
        level.with_entity(rider, |r, level| r.cause_fall_damage(level, distance));
    }
}

/// `isInWaterOrRainedOn`.
pub fn entity_is_in_water_or_rained_on(b: &EntityBase, level: &Level) -> bool {
    b.was_in_water || level.is_raining_on(mth::floor_f64(b.x), mth::floor_f64(b.y), mth::floor_f64(b.z))
}

/// `Entity.isInWater`.
pub fn entity_is_in_water(e: &mut dyn Entity, level: &mut Level) -> bool {
    let bb = e.base().bb.grow(0.0, -0.4f32 as f64, 0.0).shrink(0.001, 0.001, 0.001);
    level.check_and_handle_water(&bb, &material::WATER, e)
}

/// `isUnderLiquid(material)`: its eyes are below the liquid's surface.
pub fn entity_is_under_liquid(e: &dyn Entity, level: &Level, material: &Material) -> bool {
    let b = e.base();
    let yp = b.y + e.get_head_height() as f64;
    let xt = mth::floor_f64(b.x);
    let yt = mth::floor_f64(mth::floor_f64(yp) as f64);
    let zt = mth::floor_f64(b.z);
    let t = level.get_tile(xt, yt, zt);
    if t != 0 && blocks().get(t).is_some_and(|block| block.material() == material) {
        let hh = liquid::get_height(level.get_data(xt, yt, zt)) - 0.11111111;
        let h = (yt + 1) as f32 - hh;
        yp < h as f64
    } else {
        false
    }
}

/// `isInLava`.
pub fn entity_is_in_lava(b: &EntityBase, level: &Level) -> bool {
    level.contains_material(&b.bb.grow(-0.1f32 as f64, -0.4f32 as f64, -0.1f32 as f64), &material::LAVA)
}

/// `getBrightness(a)`: the light where its head roughly is, at least its own minimum.
pub fn entity_get_brightness(b: &EntityBase, level: &Level) -> f32 {
    let x_tile = mth::floor_f64(b.x);
    let hh = (b.bb.y1 - b.bb.y0) * 0.66;
    let y_tile = mth::floor_f64(b.y - b.height_offset as f64 + hh);
    let z_tile = mth::floor_f64(b.z);
    if level.has_chunks_at(
        mth::floor_f64(b.bb.x0),
        mth::floor_f64(b.bb.y0),
        mth::floor_f64(b.bb.z0),
        mth::floor_f64(b.bb.x1),
        mth::floor_f64(b.bb.y1),
        mth::floor_f64(b.bb.z1),
    ) {
        let br = level.get_brightness(x_tile, y_tile, z_tile);
        if br < b.min_brightness { b.min_brightness } else { br }
    } else {
        b.min_brightness
    }
}

/// PrimeCraft's `getLightColor(a)`: the light it is drawn with, taken where `getBrightness` takes it.
pub fn entity_get_light_color(b: &EntityBase, level: &Level) -> i32 {
    let x_tile = mth::floor_f64(b.x);
    let hh = (b.bb.y1 - b.bb.y0) * 0.66;
    let y_tile = mth::floor_f64(b.y - b.height_offset as f64 + hh);
    let z_tile = mth::floor_f64(b.z);
    if b.min_brightness > 0.0 {
        crate::light::light_color::FULL_BRIGHT
    } else if level.has_chunks_at(
        mth::floor_f64(b.bb.x0),
        mth::floor_f64(b.bb.y0),
        mth::floor_f64(b.bb.z0),
        mth::floor_f64(b.bb.x1),
        mth::floor_f64(b.bb.y1),
        mth::floor_f64(b.bb.z1),
    ) {
        level.get_light_color(x_tile, y_tile, z_tile, 0)
    } else {
        0
    }
}

/// `Entity.push(Entity)`: pushes `this` and `e` apart, unless one rides the other.
pub fn entity_push_entity(this: &mut dyn Entity, level: &mut Level, e: &mut dyn Entity) {
    let (tb, eb) = (this.base(), e.base());
    if eb.rider == Some(tb.id) || eb.riding == Some(tb.id) {
        return;
    }
    let mut xa = eb.x - tb.x;
    let mut za = eb.z - tb.z;
    let mut dd = mth::abs_max(xa, za);
    if dd >= 0.01f32 as f64 {
        dd = mth::sqrt_f64(dd) as f64;
        xa /= dd;
        za /= dd;
        let mut pow = 1.0 / dd;
        if pow > 1.0 {
            pow = 1.0;
        }
        xa *= pow;
        za *= pow;
        xa *= 0.05f32 as f64;
        za *= 0.05f32 as f64;
        xa *= (1.0 - tb.pushthrough) as f64;
        za *= (1.0 - tb.pushthrough) as f64;
        this.push(level, -xa, 0.0, -za);
        e.push(level, xa, 0.0, za);
    }
}

/// `spawnAtLocation(resource, count, yOffs)`.
pub fn spawn_at_location(
    level: &mut Level,
    b: &EntityBase,
    resource: i32,
    count: i32,
    y_offs: f32,
) -> Option<EntityId> {
    spawn_stack_at_location(level, b, ItemStack::new(resource, count, 0), y_offs)
}

/// `spawnAtLocation(item, yOffs)`: drops the item where it is, with a pickup delay. The item entity's id, if its
/// chunk was loaded.
pub fn spawn_stack_at_location(level: &mut Level, b: &EntityBase, item: ItemStack, y_offs: f32) -> Option<EntityId> {
    let mut ie = ItemEntity::new(level, b.x, b.y + y_offs as f64, b.z, item);
    ie.throw_time = 10;
    let id = ie.id;
    level.add_entity(Box::new(ie)).then_some(id)
}

/// `Entity.isInWall`: any of eight points round its head is in a solid block.
pub fn entity_is_in_wall(e: &dyn Entity, level: &Level) -> bool {
    let b = e.base();
    for i in 0..8 {
        let xo = ((i % 2) as f32 - 0.5) * b.bb_width * 0.9;
        let yo = (((i >> 1) % 2) as f32 - 0.5) * 0.1;
        let zo = (((i >> 2) % 2) as f32 - 0.5) * b.bb_width * 0.9;
        let xt = mth::floor_f64(b.x + xo as f64);
        let yt = mth::floor_f64(b.y + e.get_head_height() as f64 + yo as f64);
        let zt = mth::floor_f64(b.z + zo as f64);
        if level.is_solid_tile(xt, yt, zt) {
            return true;
        }
    }
    false
}

/// `Entity.rideTick`.
pub fn entity_ride_tick(e: &mut dyn Entity, level: &mut Level) {
    let Some(vehicle) = e.base().riding else { return };
    if is_removed(level, vehicle) {
        e.base_mut().riding = None;
        return;
    }
    {
        let b = e.base_mut();
        b.xd = 0.0;
        b.yd = 0.0;
        b.zd = 0.0;
    }
    e.tick(level);
    let Some(vehicle) = e.base().riding else { return };
    let Some(v) = level.entities.get(vehicle) else { return };
    v.position_rider(e);
    let (v_y_rot_d, v_x_rot_d) = (v.base().y_rot - v.base().y_rot_o, v.base().x_rot - v.base().x_rot_o);
    let b = e.base_mut();
    b.y_ride_rot_a += v_y_rot_d as f64;
    b.x_ride_rot_a += v_x_rot_d as f64;
    while b.y_ride_rot_a >= 180.0 {
        b.y_ride_rot_a -= 360.0;
    }
    while b.y_ride_rot_a < -180.0 {
        b.y_ride_rot_a += 360.0;
    }
    while b.x_ride_rot_a >= 180.0 {
        b.x_ride_rot_a -= 360.0;
    }
    while b.x_ride_rot_a < -180.0 {
        b.x_ride_rot_a += 360.0;
    }
    let mut yra = b.y_ride_rot_a * 0.5;
    let mut xra = b.x_ride_rot_a * 0.5;
    let max = 10.0f32 as f64;
    if yra > max {
        yra = max;
    }
    if yra < -max {
        yra = -max;
    }
    if xra > max {
        xra = max;
    }
    if xra < -max {
        xra = -max;
    }
    b.y_ride_rot_a -= yra;
    b.x_ride_rot_a -= xra;
    b.y_rot = (b.y_rot as f64 + yra) as f32;
    b.x_rot = (b.x_rot as f64 + xra) as f32;
}

/// `Entity.positionRider`.
pub fn entity_position_rider(this: &dyn Entity, rider: &mut dyn Entity) {
    let b = this.base();
    let y = b.y + this.get_ride_height() + rider.get_riding_height();
    rider.base_mut().set_pos(b.x, y, b.z);
}

/// `ride(riding)`: gets on `riding`, off it if it is what it rides already, or off whatever it rides for `None`.
///
/// Entities it rode or that rode `riding` before are looked up in the level; one taken out of the arena (acting
/// right now) is not found, and keeps its link, which Java would have cleared.
pub fn entity_ride(level: &mut Level, this: &mut dyn Entity, riding: Option<&mut dyn Entity>) {
    let this_id = this.base().id;
    {
        let b = this.base_mut();
        b.x_ride_rot_a = 0.0;
        b.y_ride_rot_a = 0.0;
    }
    match riding {
        None => {
            if let Some(old) = this.base().riding {
                if let Some(v) = level.entities.get_mut(old) {
                    let (x, y, z) = (v.base().x, v.base().bb.y0 + v.base().bb_height as f64, v.base().z);
                    v.base_mut().rider = None;
                    let b = this.base_mut();
                    b.move_to(x, y, z, b.y_rot, b.x_rot);
                }
            }
            this.base_mut().riding = None;
        }
        Some(riding) if this.base().riding == Some(riding.base().id) => {
            riding.base_mut().rider = None;
            this.base_mut().riding = None;
            let rb = riding.base();
            let (x, y, z) = (rb.x, rb.bb.y0 + rb.bb_height as f64, rb.z);
            let b = this.base_mut();
            b.move_to(x, y, z, b.y_rot, b.x_rot);
        }
        Some(riding) => {
            if let Some(old) = this.base().riding {
                if let Some(v) = level.entities.get_mut(old) {
                    v.base_mut().rider = None;
                }
            }
            if let Some(old_rider) = riding.base().rider {
                if old_rider != this_id {
                    if let Some(r) = level.entities.get_mut(old_rider) {
                        r.base_mut().riding = None;
                    }
                }
            }
            this.base_mut().riding = Some(riding.base().id);
            riding.base_mut().rider = Some(this_id);
        }
    }
}

/// `Entity.lerpTo`: goes straight there, lifted out of any block it lands in.
pub fn entity_lerp_to(e: &mut dyn Entity, level: &Level, x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32) {
    let mut y = y;
    e.base_mut().set_pos(x, y, z);
    e.base_mut().set_rot(y_rot, x_rot);
    let bb = e.base().bb.shrink(0.03125, 0.0, 0.03125);
    let y1 = with_cubes(|boxes| {
        level.get_cubes_into(e.as_entity(), &bb, boxes);
        if boxes.is_empty() {
            None
        } else {
            Some(boxes.iter().fold(0.0, |y1: f64, c| if c.y1 > y1 { c.y1 } else { y1 }))
        }
    });
    if let Some(y1) = y1 {
        y += y1 - e.base().bb.y0;
        e.base_mut().set_pos(x, y, z);
    }
}

/// `resetPos`: lifts it until nothing collides, from where it is.
pub fn entity_reset_pos(e: &mut dyn Entity, level: &Level) {
    while e.base().y > 0.0 {
        let (x, y, z) = (e.base().x, e.base().y, e.base().z);
        e.base_mut().set_pos(x, y, z);
        let bb = e.base().bb;
        if with_cubes(|boxes| no_cubes(level, e.as_entity(), &bb, boxes)) {
            break;
        }
        e.base_mut().y += 1.0;
    }
    let b = e.base_mut();
    b.xd = 0.0;
    b.yd = 0.0;
    b.zd = 0.0;
    b.x_rot = 0.0;
}

/// `Entity.lightningHit`.
pub fn entity_lightning_hit(e: &mut dyn Entity, level: &mut Level) {
    e.burn(level, 5);
    let b = e.base_mut();
    b.on_fire += 1;
    if b.on_fire == 0 {
        b.on_fire = 300;
    }
}

/// `checkInTile(x, y, z)`: inside a solid block, pushed toward its nearest open side. Always false, as in Java.
pub fn entity_check_in_tile(b: &mut EntityBase, level: &Level, x: f64, y: f64, z: f64) -> bool {
    let x_tile = mth::floor_f64(x);
    let y_tile = mth::floor_f64(y);
    let z_tile = mth::floor_f64(z);
    let xd = x - x_tile as f64;
    let yd = y - y_tile as f64;
    let zd = z - z_tile as f64;
    if level.is_solid_tile(x_tile, y_tile, z_tile) {
        let west = !level.is_solid_tile(x_tile - 1, y_tile, z_tile);
        let east = !level.is_solid_tile(x_tile + 1, y_tile, z_tile);
        let up = !level.is_solid_tile(x_tile, y_tile - 1, z_tile);
        let down = !level.is_solid_tile(x_tile, y_tile + 1, z_tile);
        let north = !level.is_solid_tile(x_tile, y_tile, z_tile - 1);
        let south = !level.is_solid_tile(x_tile, y_tile, z_tile + 1);
        let mut dir = -1;
        let mut closest = 9999.0;
        if west && xd < closest {
            closest = xd;
            dir = 0;
        }
        if east && 1.0 - xd < closest {
            closest = 1.0 - xd;
            dir = 1;
        }
        if up && yd < closest {
            closest = yd;
            dir = 2;
        }
        if down && 1.0 - yd < closest {
            closest = 1.0 - yd;
            dir = 3;
        }
        if north && zd < closest {
            closest = zd;
            dir = 4;
        }
        if south && 1.0 - zd < closest {
            dir = 5;
        }
        let speed = (b.random.next_float() * 0.2 + 0.1) as f64;
        match dir {
            0 => b.xd = -speed,
            1 => b.xd = speed,
            2 => b.yd = -speed,
            3 => b.yd = speed,
            4 => b.zd = -speed,
            5 => b.zd = speed,
            _ => {}
        }
    }
    false
}
