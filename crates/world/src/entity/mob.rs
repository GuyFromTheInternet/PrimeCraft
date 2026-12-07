//! `world.entity.Mob`: a living entity, with health, hurt and death, walking with friction, looking about, and the
//! fields its model is drawn from. [`MobBase`] holds the fields, [`Mob`] the methods its subclasses override, and the
//! `mob_*` functions are `Mob`'s bodies.

use super::entity::{
    self, Entity, EntityBase, Source, entity_is_free, entity_is_in_lava, entity_is_under_liquid, play_sound,
    spawn_at_location, with_cubes,
};
use super::flying_mob;
use super::kind::EntityKind;
use super::monster::monster;
use super::pathfinder_mob;
use super::player::player;
use crate::block::blocks;
use crate::ids::block as tile;
use crate::item::ItemStack;
use crate::level::Level;
use crate::material;
use pc_core::java::atan2;
use pc_core::{EntityId, HitResult, Vec3, mth, randoms};
use pc_nbt::CompoundTag;
use std::f32::consts::PI;
use std::ops::{Deref, DerefMut};

/// `Mob`'s fields.
#[derive(Clone, Debug)]
pub struct MobBase {
    pub entity: EntityBase,
    pub invulnerable_duration: i32,
    pub time_offs: f32,
    pub rot_a: f32,
    pub y_body_rot: f32,
    pub y_body_rot_o: f32,
    pub o_run: f32,
    pub run: f32,
    pub anim_step: f32,
    pub anim_step_o: f32,
    pub has_hair: bool,
    /// `textureName`: the texture it is drawn with.
    pub texture_name: &'static str,
    pub allow_alpha: bool,
    pub rot_offs: f32,
    pub model_name: Option<&'static str>,
    pub bob_strength: f32,
    pub death_score: i32,
    pub render_offset: f32,
    pub interpolate_only: bool,
    pub o_attack_anim: f32,
    pub attack_anim: f32,
    pub health: i32,
    /// PrimeCraft: never despawns for being far from players. Not saved.
    pub persistent: bool,
    pub last_health: i32,
    pub ambient_sound_time: i32,
    pub hurt_time: i32,
    pub hurt_duration: i32,
    pub hurt_dir: f32,
    pub death_time: i32,
    pub attack_time: i32,
    pub o_tilt: f32,
    pub tilt: f32,
    pub dead: bool,
    pub model_num: i32,
    pub anim_speed: f32,
    pub walk_anim_speed_o: f32,
    pub walk_anim_speed: f32,
    pub walk_anim_pos: f32,
    pub l_steps: i32,
    pub lx: f64,
    pub ly: f64,
    pub lz: f64,
    pub lyr: f64,
    pub lxr: f64,
    pub fall_time: f32,
    pub last_hurt: i32,
    pub no_action_time: i32,
    pub xxa: f32,
    pub yya: f32,
    pub y_rot_a: f32,
    pub jumping: bool,
    pub default_look_angle: f32,
    pub run_speed: f32,
    /// `lookingAt`: the entity it is looking at.
    pub looking_at: Option<EntityId>,
    pub look_time: i32,
}

impl MobBase {
    /// `new Mob(level)` after `Entity`'s constructor, with its draws from `Math.random()` in Java's order:
    /// `animSpeed` (a field initialiser), then `rotA`, `timeOffs` and `yRot` in the constructor.
    pub fn new(entity: EntityBase) -> Self {
        let anim_speed = (randoms::random() * 0.9f32 as f64 + 0.1f32 as f64) as f32;
        let mut m = MobBase {
            entity,
            invulnerable_duration: 20,
            time_offs: 0.0,
            rot_a: 0.0,
            y_body_rot: 0.0,
            y_body_rot_o: 0.0,
            o_run: 0.0,
            run: 0.0,
            anim_step: 0.0,
            anim_step_o: 0.0,
            has_hair: true,
            texture_name: "/mob/char.png",
            allow_alpha: true,
            rot_offs: 0.0,
            model_name: None,
            bob_strength: 1.0,
            death_score: 0,
            render_offset: 0.0,
            interpolate_only: false,
            o_attack_anim: 0.0,
            attack_anim: 0.0,
            health: 0,
            persistent: false,
            last_health: 0,
            ambient_sound_time: 0,
            hurt_time: 0,
            hurt_duration: 0,
            hurt_dir: 0.0,
            death_time: 0,
            attack_time: 0,
            o_tilt: 0.0,
            tilt: 0.0,
            dead: false,
            model_num: -1,
            anim_speed,
            walk_anim_speed_o: 0.0,
            walk_anim_speed: 0.0,
            walk_anim_pos: 0.0,
            l_steps: 0,
            lx: 0.0,
            ly: 0.0,
            lz: 0.0,
            lyr: 0.0,
            lxr: 0.0,
            fall_time: 0.0,
            last_hurt: 0,
            no_action_time: 0,
            xxa: 0.0,
            yya: 0.0,
            y_rot_a: 0.0,
            jumping: false,
            default_look_angle: 0.0,
            run_speed: 0.7,
            looking_at: None,
            look_time: 0,
        };
        m.health = 10;
        m.entity.blocks_building = true;
        m.rot_a = (randoms::random() + 1.0) as f32 * 0.01;
        let (x, y, z) = (m.entity.x, m.entity.y, m.entity.z);
        m.entity.set_pos(x, y, z);
        m.time_offs = randoms::random() as f32 * 12398.0;
        m.entity.y_rot = (randoms::random() * PI as f64 * 2.0) as f32;
        m.entity.foot_size = 0.5;
        m
    }

    /// `heal`.
    pub fn heal(&mut self, heal: i32) {
        if self.health > 0 {
            self.health += heal;
            if self.health > 20 {
                self.health = 20;
            }
            self.entity.invulnerable_time = self.invulnerable_duration / 2;
        }
    }

    /// `getAttackAnim(a)`.
    pub fn get_attack_anim(&self, a: f32) -> f32 {
        let mut diff = self.attack_anim - self.o_attack_anim;
        if diff < 0.0 {
            diff += 1.0;
        }
        self.o_attack_anim + diff * a
    }

    /// `isLookingAtAnEntity`.
    pub fn is_looking_at_an_entity(&self) -> bool {
        self.looking_at.is_some()
    }

    /// `getPos(a)`.
    pub fn get_pos(&self, a: f32) -> Vec3 {
        let b = &self.entity;
        if a == 1.0 {
            return Vec3::new(b.x, b.y, b.z);
        }
        let a = a as f64;
        Vec3::new(b.xo + (b.x - b.xo) * a, b.yo + (b.y - b.yo) * a, b.zo + (b.z - b.zo) * a)
    }
}

impl Deref for MobBase {
    type Target = EntityBase;

    fn deref(&self) -> &EntityBase {
        &self.entity
    }
}

impl DerefMut for MobBase {
    fn deref_mut(&mut self) -> &mut EntityBase {
        &mut self.entity
    }
}

/// What `Mob`'s subclasses override. The provided methods dispatch to `Player`, `PathfinderMob`, `Monster`,
/// `Animal`, `WaterAnimal` and `FlyingMob`'s versions, as [`Entity`]'s do.
pub trait Mob: Entity {
    fn mob(&self) -> &MobBase;

    fn mob_mut(&mut self) -> &mut MobBase;

    /// `getAmbientSoundInterval`.
    fn get_ambient_sound_interval(&self) -> i32 {
        let kind = self.kind();
        if kind.is_animal() || kind.is_water_animal() { 120 } else { 80 }
    }

    /// `actuallyHurt`.
    fn actually_hurt(&mut self, level: &mut Level, dmg: i32) {
        if let Some(p) = self.as_player_mut() {
            player::player_actually_hurt(p, level, dmg);
        } else {
            self.mob_mut().health -= dmg;
        }
    }

    /// `getSoundVolume`.
    fn get_sound_volume(&self) -> f32 {
        1.0
    }

    /// `getAmbientSound`.
    fn get_ambient_sound(&mut self) -> Option<&'static str> {
        None
    }

    /// `getHurtSound`.
    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("random.hurt")
    }

    /// `getDeathSound`.
    fn get_death_sound(&self) -> Option<&'static str> {
        Some("random.hurt")
    }

    /// `die(source)`.
    fn die(&mut self, level: &mut Level, source: Source<'_>) {
        if let Some(p) = self.as_player_mut() {
            player::player_die(p, level, source);
        } else {
            mob_die(self.as_mob_mut().expect("a mob"), level, source);
        }
    }

    /// `dropDeathLoot`.
    fn drop_death_loot(&mut self, level: &mut Level) {
        mob_drop_death_loot(self.as_mob_mut().expect("a mob"), level);
    }

    /// `getDeathLoot`: the item it drops, or 0.
    fn get_death_loot(&self) -> i32 {
        0
    }

    /// `travel(xa, ya)`: moves for the tick, with the input `(xa, ya)`.
    fn travel(&mut self, level: &mut Level, xa: f32, ya: f32) {
        if let Some(p) = self.as_player_mut() {
            player::player_travel(p, level, xa, ya);
        } else if self.kind().is_flying_mob() {
            flying_mob::flying_mob_travel(self.as_mob_mut().expect("a mob"), level, xa, ya);
        } else {
            mob_travel(self.as_mob_mut().expect("a mob"), level, xa, ya);
        }
    }

    /// `onLadder`.
    fn on_ladder(&self, level: &Level) -> bool {
        if self.kind().is_flying_mob() { false } else { mob_on_ladder(self.base(), level) }
    }

    /// `isWaterMob`.
    fn is_water_mob(&self) -> bool {
        self.kind().is_water_animal()
    }

    /// `aiStep`.
    fn ai_step(&mut self, level: &mut Level) {
        if let Some(p) = self.as_player_mut() {
            player::player_ai_step(p, level);
        } else if let Some(m) = self.as_monster_mut() {
            monster::monster_ai_step(m, level);
        } else {
            mob_ai_step(self.as_mob_mut().expect("a mob"), level);
        }
    }

    /// `isImmobile`.
    fn is_immobile(&self) -> bool {
        self.mob().health <= 0 || self.as_player().is_some_and(|p| p.player().player_is_sleeping)
    }

    /// `jumpFromGround`.
    fn jump_from_ground(&mut self, level: &mut Level) {
        if let Some(p) = self.as_player_mut() {
            player::player_jump_from_ground(p, level);
        } else {
            self.base_mut().yd = 0.42f32 as f64;
        }
    }

    /// `isShootable`: whether it may despawn.
    fn is_shootable(&self) -> bool {
        true
    }

    /// `updateAi`.
    fn update_ai(&mut self, level: &mut Level) {
        if let Some(p) = self.as_player_mut() {
            player::player_update_ai(p, level);
        } else if let Some(p) = self.as_pathfinder_mob_mut() {
            pathfinder_mob::pathfinder_mob_update_ai(p, level);
        } else {
            mob_update_ai(self.as_mob_mut().expect("a mob"), level);
        }
    }

    /// `getMaxHeadXRot`.
    fn get_max_head_x_rot(&self) -> i32 {
        40
    }

    /// `beforeRemove`.
    fn before_remove(&mut self, level: &mut Level) {
        let _ = level;
    }

    /// `canSpawn`: whether a spawner may put it where it is.
    fn can_spawn(&mut self, level: &mut Level) -> bool {
        let kind = self.kind();
        if kind.is_water_animal() {
            level.is_unobstructed(&self.base().bb)
        } else if let Some(m) = self.as_monster_mut() {
            monster::monster_can_spawn(m, level)
        } else if kind.is_animal() {
            super::animal::animal::animal_can_spawn(self.as_pathfinder_mob_mut().expect("a pathfinder mob"), level)
        } else if let Some(p) = self.as_pathfinder_mob_mut() {
            pathfinder_mob::pathfinder_mob_can_spawn(p, level)
        } else {
            mob_can_spawn(self.as_mob_mut().expect("a mob"), level)
        }
    }

    /// `getMaxSpawnClusterSize`.
    fn get_max_spawn_cluster_size(&self) -> i32 {
        4
    }

    /// `getCarriedItem`: what it holds, to draw.
    fn get_carried_item(&self) -> Option<ItemStack> {
        self.as_player().and_then(player::player_get_selected_item)
    }

    /// `isSleeping`.
    fn is_sleeping(&self) -> bool {
        self.as_player().is_some_and(|p| p.player().player_is_sleeping)
    }
}

/// `Mob.tick`.
pub fn mob_tick(m: &mut dyn Mob, level: &mut Level) {
    entity::entity_tick(m, level);
    m.ai_step(level);
    let mb = m.mob_mut();
    let xd = mb.x - mb.xo;
    let zd = mb.z - mb.zo;
    let side_dist = mth::sqrt_f64(xd * xd + zd * zd);
    let mut y_body_rot_t = mb.y_body_rot;
    let mut walk_speed = 0.0f32;
    mb.o_run = mb.run;
    let mut t_run = 0.0f32;
    if side_dist > 0.05 {
        t_run = 1.0;
        walk_speed = side_dist * 3.0;
        y_body_rot_t = atan2(zd, xd) as f32 * 180.0 / PI - 90.0;
    }
    if mb.attack_anim > 0.0 {
        y_body_rot_t = mb.y_rot;
    }
    if !mb.on_ground {
        t_run = 0.0;
    }
    mb.run += (t_run - mb.run) * 0.3;
    let mut y_body_rot_d = y_body_rot_t - mb.y_body_rot;
    while y_body_rot_d < -180.0 {
        y_body_rot_d += 360.0;
    }
    while y_body_rot_d >= 180.0 {
        y_body_rot_d -= 360.0;
    }
    mb.y_body_rot += y_body_rot_d * 0.3;
    let mut head_diff = mb.y_rot - mb.y_body_rot;
    while head_diff < -180.0 {
        head_diff += 360.0;
    }
    while head_diff >= 180.0 {
        head_diff -= 360.0;
    }
    let behind = head_diff < -90.0 || head_diff >= 90.0;
    if head_diff < -75.0 {
        head_diff = -75.0;
    }
    if head_diff >= 75.0 {
        head_diff = 75.0;
    }
    mb.y_body_rot = mb.y_rot - head_diff;
    if head_diff * head_diff > 2500.0 {
        mb.y_body_rot += head_diff * 0.2;
    }
    if behind {
        walk_speed *= -1.0;
    }
    while mb.y_rot - mb.y_rot_o < -180.0 {
        mb.y_rot_o -= 360.0;
    }
    while mb.y_rot - mb.y_rot_o >= 180.0 {
        mb.y_rot_o += 360.0;
    }
    while mb.y_body_rot - mb.y_body_rot_o < -180.0 {
        mb.y_body_rot_o -= 360.0;
    }
    while mb.y_body_rot - mb.y_body_rot_o >= 180.0 {
        mb.y_body_rot_o += 360.0;
    }
    while mb.x_rot - mb.x_rot_o < -180.0 {
        mb.x_rot_o -= 360.0;
    }
    while mb.x_rot - mb.x_rot_o >= 180.0 {
        mb.x_rot_o += 360.0;
    }
    mb.anim_step += walk_speed;
}

/// `playAmbientSound`.
pub fn mob_play_ambient_sound(m: &mut dyn Mob, level: &mut Level) {
    if let Some(name) = m.get_ambient_sound() {
        let volume = m.get_sound_volume();
        let b = m.base_mut();
        let pitch = (b.random.next_float() - b.random.next_float()) * 0.2 + 1.0;
        play_sound(level, b, name, volume, pitch);
    }
}

/// `Mob.baseTick`: ambient sounds, suffocation, drowning, the hurt and attack timers, and dying.
pub fn mob_base_tick(m: &mut dyn Mob, level: &mut Level) {
    {
        let mb = m.mob_mut();
        mb.o_attack_anim = mb.attack_anim;
    }
    entity::entity_base_tick(m, level);
    let roll = m.base_mut().random.next_int_bounded(1000);
    let ast = m.mob().ambient_sound_time;
    m.mob_mut().ambient_sound_time = ast.wrapping_add(1);
    if roll < ast {
        m.mob_mut().ambient_sound_time = -m.get_ambient_sound_interval();
        mob_play_ambient_sound(m, level);
    }
    if m.is_alive() && m.is_in_wall(level) {
        m.hurt(level, Source::None, 1);
    }
    if m.base().fire_immune || level.is_online {
        m.base_mut().on_fire = 0;
    }
    if m.is_alive() && entity_is_under_liquid(m, level, &material::WATER) && !m.is_water_mob() {
        m.base_mut().air_supply -= 1;
        if m.base().air_supply == -20 {
            let b = m.base_mut();
            b.air_supply = 0;
            for _ in 0..8 {
                let xo = b.random.next_float() - b.random.next_float();
                let yo = b.random.next_float() - b.random.next_float();
                let zo = b.random.next_float() - b.random.next_float();
                level.add_particle("bubble", b.x + xo as f64, b.y + yo as f64, b.z + zo as f64, b.xd, b.yd, b.zd);
            }
            m.hurt(level, Source::None, 2);
        }
        m.base_mut().on_fire = 0;
    } else {
        let b = m.base_mut();
        b.air_supply = b.air_capacity;
    }
    let mb = m.mob_mut();
    mb.o_tilt = mb.tilt;
    if mb.attack_time > 0 {
        mb.attack_time -= 1;
    }
    if mb.hurt_time > 0 {
        mb.hurt_time -= 1;
    }
    if mb.invulnerable_time > 0 {
        mb.invulnerable_time -= 1;
    }
    if mb.health <= 0 {
        mb.death_time += 1;
        if mb.death_time > 20 {
            m.before_remove(level);
            m.remove(level);
            let mb = m.mob_mut();
            for _ in 0..20 {
                let xa = mb.random.next_gaussian() * 0.02;
                let ya = mb.random.next_gaussian() * 0.02;
                let za = mb.random.next_gaussian() * 0.02;
                let x = mb.x + (mb.random.next_float() * mb.bb_width * 2.0) as f64 - mb.bb_width as f64;
                let y = mb.y + (mb.random.next_float() * mb.bb_height) as f64;
                let z = mb.z + (mb.random.next_float() * mb.bb_width * 2.0) as f64 - mb.bb_width as f64;
                level.add_particle("explode", x, y, z, xa, ya, za);
            }
        }
    }
    let mb = m.mob_mut();
    mb.anim_step_o = mb.anim_step;
    mb.y_body_rot_o = mb.y_body_rot;
    mb.y_rot_o = mb.y_rot;
    mb.x_rot_o = mb.x_rot;
}

/// `spawnAnim`: the puff of smoke a spawned mob appears in.
pub fn mob_spawn_anim(mb: &mut MobBase, level: &mut Level) {
    for _ in 0..20 {
        let xd = mb.random.next_gaussian() * 0.02;
        let yd = mb.random.next_gaussian() * 0.02;
        let zd = mb.random.next_gaussian() * 0.02;
        let dd = 10.0;
        let x = mb.x + (mb.random.next_float() * mb.bb_width * 2.0) as f64 - mb.bb_width as f64 - xd * dd;
        let y = mb.y + (mb.random.next_float() * mb.bb_height) as f64 - yd * dd;
        let z = mb.z + (mb.random.next_float() * mb.bb_width * 2.0) as f64 - mb.bb_width as f64 - zd * dd;
        level.add_particle("explode", x, y, z, xd, yd, zd);
    }
}

/// `Mob.rideTick`.
pub fn mob_ride_tick(m: &mut dyn Mob, level: &mut Level) {
    entity::entity_ride_tick(m, level);
    let mb = m.mob_mut();
    mb.o_run = mb.run;
    mb.run = 0.0;
}

/// `Mob.lerpTo`.
pub fn mob_lerp_to(m: &mut dyn Mob, x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32, steps: i32) {
    let mb = m.mob_mut();
    mb.height_offset = 0.0;
    mb.lx = x;
    mb.ly = y;
    mb.lz = z;
    mb.lyr = y_rot as f64;
    mb.lxr = x_rot as f64;
    mb.l_steps = steps;
}

/// `Mob.hurt`.
pub fn mob_hurt(m: &mut dyn Mob, level: &mut Level, mut source: Source<'_>, dmg: i32) -> bool {
    if level.is_online {
        return false;
    }
    m.mob_mut().no_action_time = 0;
    if m.mob().health <= 0 {
        return false;
    }
    m.mob_mut().walk_anim_speed = 1.5;
    let mut sound = true;
    if m.base().invulnerable_time as f32 > m.mob().invulnerable_duration as f32 / 2.0 {
        if dmg <= m.mob().last_hurt {
            return false;
        }
        let last = m.mob().last_hurt;
        m.actually_hurt(level, dmg - last);
        m.mob_mut().last_hurt = dmg;
        sound = false;
    } else {
        let mb = m.mob_mut();
        mb.last_hurt = dmg;
        mb.last_health = mb.health;
        mb.entity.invulnerable_time = mb.invulnerable_duration;
        m.actually_hurt(level, dmg);
        let mb = m.mob_mut();
        mb.hurt_time = 10;
        mb.hurt_duration = 10;
    }
    m.mob_mut().hurt_dir = 0.0;
    if sound {
        level.broadcast_entity_event(m.base().id, 2);
        m.base_mut().mark_hurt();
        if let Some((sx, sz)) = source.xz(m.base()) {
            let b = m.base();
            let mut xd = sx - b.x;
            let mut zd = sz - b.z;
            while xd * xd + zd * zd < 1.0e-4 {
                xd = (randoms::random() - randoms::random()) * 0.01;
                zd = (randoms::random() - randoms::random()) * 0.01;
            }
            let y_rot = m.base().y_rot;
            m.mob_mut().hurt_dir = (atan2(zd, xd) * 180.0 / PI as f64) as f32 - y_rot;
            mob_knockback(m.mob_mut(), dmg, xd, zd);
        } else {
            m.mob_mut().hurt_dir = ((randoms::random() * 2.0) as i32 * 180) as f32;
        }
    }
    if m.mob().health <= 0 {
        if sound {
            let name = m.get_death_sound();
            let volume = m.get_sound_volume();
            let b = m.base_mut();
            let pitch = (b.random.next_float() - b.random.next_float()) * 0.2 + 1.0;
            if let Some(name) = name {
                play_sound(level, b, name, volume, pitch);
            }
        }
        m.die(level, source.reborrow());
    } else if sound {
        let name = m.get_hurt_sound();
        let volume = m.get_sound_volume();
        let b = m.base_mut();
        let pitch = (b.random.next_float() - b.random.next_float()) * 0.2 + 1.0;
        if let Some(name) = name {
            play_sound(level, b, name, volume, pitch);
        }
    }
    true
}

/// `knockback(source, dmg, xd, zd)`: pushed away from `(xd, zd)` and up.
pub fn mob_knockback(mb: &mut MobBase, dmg: i32, xd: f64, zd: f64) {
    let _ = dmg;
    let dd = mth::sqrt_f64(xd * xd + zd * zd);
    let pow = 0.4f32;
    mb.xd /= 2.0;
    mb.yd /= 2.0;
    mb.zd /= 2.0;
    mb.xd -= xd / dd as f64 * pow as f64;
    mb.yd += 0.4f32 as f64;
    mb.zd -= zd / dd as f64 * pow as f64;
    if mb.yd > 0.4f32 as f64 {
        mb.yd = 0.4f32 as f64;
    }
}

/// `Mob.die`: the killer scores, it drops its loot, and the level hears it died.
pub fn mob_die(m: &mut dyn Mob, level: &mut Level, mut source: Source<'_>) {
    let kind = m.kind();
    let score = m.mob().death_score;
    if score >= 0 {
        match &mut source {
            Source::None => {}
            Source::Entity(e) => e.award_kill_score(level, kind, score),
            Source::Itself => m.award_kill_score(level, kind, score),
        }
    }
    match &mut source {
        Source::None => {}
        Source::Entity(e) => e.mob_killed(level, kind),
        Source::Itself => m.mob_killed(level, kind),
    }
    m.mob_mut().dead = true;
    if !level.is_online {
        m.drop_death_loot(level);
    }
    level.broadcast_entity_event(m.base().id, 3);
}

/// `Mob.dropDeathLoot`: 0 to 2 of its loot.
pub fn mob_drop_death_loot(m: &mut dyn Mob, level: &mut Level) {
    let loot = m.get_death_loot();
    if loot > 0 {
        let count = m.base_mut().random.next_int_bounded(3);
        for _ in 0..count {
            spawn_at_location(level, m.base(), loot, 1, 0.0);
        }
    }
}

/// `Mob.causeFallDamage`: hurt for each block past three, with the sound of the block landed on.
pub fn mob_cause_fall_damage(m: &mut dyn Mob, level: &mut Level, distance: f32) {
    entity::entity_cause_fall_damage(m, level, distance);
    let dmg = ((distance - 3.0) as f64).ceil() as i32;
    if dmg > 0 {
        m.hurt(level, Source::None, dmg);
        let b = m.base();
        let t = level.get_tile(
            mth::floor_f64(b.x),
            mth::floor_f64(b.y - 0.2f32 as f64 - b.height_offset as f64),
            mth::floor_f64(b.z),
        );
        if t > 0 {
            if let Some(block) = blocks().get(t) {
                let sound = block.props().sound_type;
                play_sound(level, m.base(), sound.get_step_sound(), sound.get_volume() * 0.5, sound.get_pitch() * 0.75);
            }
        }
    }
}

/// The friction of the block under it: `Tile.friction * 0.91`, or 0.546 for none.
fn ground_friction(b: &EntityBase, level: &Level) -> f32 {
    let mut friction = 0.54600006;
    let t = level.get_tile(mth::floor_f64(b.x), mth::floor_f64(b.bb.y0) - 1, mth::floor_f64(b.z));
    if t > 0 {
        if let Some(block) = blocks().get(t) {
            friction = block.props().friction * 0.91;
        }
    }
    friction
}

/// `Mob.travel`: swimming, wading through lava, or walking with the friction of the ground, climbing ladders.
pub fn mob_travel(m: &mut dyn Mob, level: &mut Level, xa: f32, ya: f32) {
    if m.is_was_in_water(level) {
        let yo = m.base().y;
        m.base_mut().move_relative(xa, ya, 0.02);
        let (xd, yd, zd) = (m.base().xd, m.base().yd, m.base().zd);
        m.move_(level, xd, yd, zd);
        let b = m.base_mut();
        b.xd *= 0.8f32 as f64;
        b.yd *= 0.8f32 as f64;
        b.zd *= 0.8f32 as f64;
        b.yd -= 0.02;
        if b.horizontal_collision {
            let (xd, yd, zd, y) = (b.xd, b.yd, b.zd, b.y);
            if entity_is_free(m, level, xd, yd + 0.6f32 as f64 - y + yo, zd) {
                m.base_mut().yd = 0.3f32 as f64;
            }
        }
    } else if entity_is_in_lava(m.base(), level) {
        let yo = m.base().y;
        m.base_mut().move_relative(xa, ya, 0.02);
        let (xd, yd, zd) = (m.base().xd, m.base().yd, m.base().zd);
        m.move_(level, xd, yd, zd);
        let b = m.base_mut();
        b.xd *= 0.5;
        b.yd *= 0.5;
        b.zd *= 0.5;
        b.yd -= 0.02;
        if b.horizontal_collision {
            let (xd, yd, zd, y) = (b.xd, b.yd, b.zd, b.y);
            if entity_is_free(m, level, xd, yd + 0.6f32 as f64 - y + yo, zd) {
                m.base_mut().yd = 0.3f32 as f64;
            }
        }
    } else {
        let mut friction = 0.91f32;
        if m.base().on_ground {
            friction = ground_friction(m.base(), level);
        }
        let friction2 = 0.16277136 / (friction * friction * friction);
        let speed = if m.base().on_ground { 0.1 * friction2 } else { 0.02 };
        m.base_mut().move_relative(xa, ya, speed);
        friction = 0.91;
        if m.base().on_ground {
            friction = ground_friction(m.base(), level);
        }
        if m.on_ladder(level) {
            let max = 0.15f32 as f64;
            let sneaking = m.is_sneaking();
            let b = m.base_mut();
            if b.xd < -max {
                b.xd = -max;
            }
            if b.xd > max {
                b.xd = max;
            }
            if b.zd < -max {
                b.zd = -max;
            }
            if b.zd > max {
                b.zd = max;
            }
            b.fall_distance = 0.0;
            if b.yd < -0.15 {
                b.yd = -0.15;
            }
            if sneaking && b.yd < 0.0 {
                b.yd = 0.0;
            }
        }
        let (xd, yd, zd) = (m.base().xd, m.base().yd, m.base().zd);
        m.move_(level, xd, yd, zd);
        if m.base().horizontal_collision && m.on_ladder(level) {
            m.base_mut().yd = 0.2;
        }
        let b = m.base_mut();
        b.yd -= 0.08;
        b.yd *= 0.98f32 as f64;
        b.xd *= friction as f64;
        b.zd *= friction as f64;
    }
    mob_walk_anim(m.mob_mut());
}

/// The end of `travel`: the walking animation follows how far it went.
pub fn mob_walk_anim(mb: &mut MobBase) {
    mb.walk_anim_speed_o = mb.walk_anim_speed;
    let xxd = mb.x - mb.xo;
    let zzd = mb.z - mb.zo;
    let mut wst = mth::sqrt_f64(xxd * xxd + zzd * zzd) * 4.0;
    if wst > 1.0 {
        wst = 1.0;
    }
    mb.walk_anim_speed += (wst - mb.walk_anim_speed) * 0.4;
    mb.walk_anim_pos += mb.walk_anim_speed;
}

/// `Mob.onLadder`: standing in a ladder block.
pub fn mob_on_ladder(b: &EntityBase, level: &Level) -> bool {
    let xt = mth::floor_f64(b.x);
    let yt = mth::floor_f64(b.bb.y0);
    let zt = mth::floor_f64(b.z);
    level.get_tile(xt, yt, zt) == tile::LADDER
}

/// `Mob.addAdditonalSaveData`.
pub fn mob_add_additional_save_data(m: &dyn Mob, tag: &mut CompoundTag) {
    let mb = m.mob();
    tag.put_short("Health", mb.health as i16);
    tag.put_short("HurtTime", mb.hurt_time as i16);
    tag.put_short("DeathTime", mb.death_time as i16);
    tag.put_short("AttackTime", mb.attack_time as i16);
}

/// `Mob.readAdditionalSaveData`.
pub fn mob_read_additional_save_data(m: &mut dyn Mob, tag: &CompoundTag) {
    let mb = m.mob_mut();
    mb.health = tag.get_short("Health") as i32;
    if !tag.contains("Health") {
        mb.health = 10;
    }
    mb.hurt_time = tag.get_short("HurtTime") as i32;
    mb.death_time = tag.get_short("DeathTime") as i32;
    mb.attack_time = tag.get_short("AttackTime") as i32;
}

/// `Mob.aiStep`: the server's place reached step by step, the AI, jumping, travel, and pushing what it touches.
pub fn mob_ai_step(m: &mut dyn Mob, level: &mut Level) {
    if m.mob().l_steps > 0 {
        let mb = m.mob_mut();
        let steps = mb.l_steps as f64;
        let x = mb.x + (mb.lx - mb.x) / steps;
        let mut y = mb.y + (mb.ly - mb.y) / steps;
        let z = mb.z + (mb.lz - mb.z) / steps;
        let mut yrd = mb.lyr - mb.y_rot as f64;
        while yrd < -180.0 {
            yrd += 360.0;
        }
        while yrd >= 180.0 {
            yrd -= 360.0;
        }
        mb.entity.y_rot = (mb.y_rot as f64 + yrd / steps) as f32;
        mb.entity.x_rot = (mb.x_rot as f64 + (mb.lxr - mb.x_rot as f64) / steps) as f32;
        mb.l_steps -= 1;
        mb.entity.set_pos(x, y, z);
        let (yr, xr) = (mb.y_rot, mb.x_rot);
        mb.entity.set_rot(yr, xr);
        let bb = m.base().bb.shrink(0.03125, 0.0, 0.03125);
        let y1 = with_cubes(|boxes| {
            level.get_cubes_into(m.as_entity(), &bb, boxes);
            if boxes.is_empty() {
                None
            } else {
                Some(boxes.iter().fold(0.0, |y1: f64, c| if c.y1 > y1 { c.y1 } else { y1 }))
            }
        });
        if let Some(y1) = y1 {
            y += y1 - m.base().bb.y0;
            m.base_mut().set_pos(x, y, z);
        }
    }
    if m.is_immobile() {
        let mb = m.mob_mut();
        mb.jumping = false;
        mb.xxa = 0.0;
        mb.yya = 0.0;
        mb.y_rot_a = 0.0;
    } else if !m.mob().interpolate_only {
        m.update_ai(level);
    }
    let in_water = m.is_was_in_water(level);
    let in_lava = entity_is_in_lava(m.base(), level);
    if m.mob().jumping {
        if in_water || in_lava {
            m.base_mut().yd += 0.04f32 as f64;
        } else if m.base().on_ground {
            m.jump_from_ground(level);
        }
    }
    let mb = m.mob_mut();
    mb.xxa *= 0.98;
    mb.yya *= 0.98;
    mb.y_rot_a *= 0.9;
    let (xxa, yya) = (mb.xxa, mb.yya);
    m.travel(level, xxa, yya);
    mob_push_entities(m, level);
}

/// The end of `aiStep`: pushes each pushable entity within 0.2 blocks.
pub fn mob_push_entities(m: &mut dyn Mob, level: &mut Level) {
    let bb = m.base().bb.grow(0.2f32 as f64, 0.0, 0.2f32 as f64);
    crate::level::with_entity_query(|near| {
        level.get_entities_into(Some(m.base().id), &bb, near);
        for &id in near.iter() {
            level.with_entity(id, |e, level| {
                if e.is_pushable() {
                    e.push_entity(level, m.as_entity_mut());
                }
            });
        }
    });
}

/// `isImmobile` for a plain mob: dead.
pub fn mob_is_immobile(mb: &MobBase) -> bool {
    mb.health <= 0
}

/// `checkDespawn`: gone when far from every player, or now and then when idle and not close.
pub fn mob_check_despawn(m: &mut dyn Mob, level: &mut Level) {
    let nearest = level.get_nearest_player(m.base(), -1.0);
    if m.is_shootable() && !m.mob().persistent {
        let Some(p) = nearest.and_then(|id| level.entities.get(id)) else { return };
        let (px, py, pz) = (p.base().x, p.base().y, p.base().z);
        let b = m.base();
        let xd = px - b.x;
        let yd = py - b.y;
        let zd = pz - b.z;
        let sd = xd * xd + yd * yd + zd * zd;
        if sd > 16384.0 {
            m.remove(level);
        }
        if m.mob().no_action_time > 600 && m.base_mut().random.next_int_bounded(800) == 0 {
            if sd < 1024.0 {
                m.mob_mut().no_action_time = 0;
            } else {
                m.remove(level);
            }
        }
    }
}

/// `Mob.updateAi`: despawning, then looking at a near player or about at random, and swimming up.
pub fn mob_update_ai(m: &mut dyn Mob, level: &mut Level) {
    m.mob_mut().no_action_time += 1;
    mob_check_despawn(m, level);
    let mb = m.mob_mut();
    mb.xxa = 0.0;
    mb.yya = 0.0;
    let look_distance = 8.0f32;
    if mb.random.next_float() < 0.02 {
        let player = level.get_nearest_player(m.base(), look_distance as f64);
        let mb = m.mob_mut();
        if let Some(player) = player {
            mb.looking_at = Some(player);
            mb.look_time = 10 + mb.random.next_int_bounded(20);
        } else {
            mb.y_rot_a = (mb.random.next_float() - 0.5) * 20.0;
        }
    }
    if let Some(target) = m.mob().looking_at {
        let max = m.get_max_head_x_rot() as f32;
        mob_look_at(m, level, target, 10.0, max);
        let mb = m.mob_mut();
        let look_time = mb.look_time;
        mb.look_time -= 1;
        let gone = match level.entities.get(target) {
            Some(t) => {
                look_time <= 0
                    || t.base().removed
                    || t.base().distance_to_sqr(&mb.entity) > (look_distance * look_distance) as f64
            }
            None => true,
        };
        if gone {
            mb.looking_at = None;
        }
    } else {
        let mb = m.mob_mut();
        if mb.random.next_float() < 0.05 {
            mb.y_rot_a = (mb.random.next_float() - 0.5) * 20.0;
        }
        mb.entity.y_rot += mb.y_rot_a;
        mb.entity.x_rot = mb.default_look_angle;
    }
    let in_water = m.is_was_in_water(level);
    let in_lava = entity_is_in_lava(m.base(), level);
    if in_water || in_lava {
        let mb = m.mob_mut();
        mb.jumping = mb.random.next_float() < 0.8;
    }
}

/// `lookAt(e, yMax, xMax)`: turns toward the entity with this id, by at most `y_max` and `x_max` degrees. An entity
/// not in the level (taken out to act) is not looked at.
pub fn mob_look_at(m: &mut dyn Mob, level: &Level, target: EntityId, y_max: f32, x_max: f32) {
    let Some(e) = level.entities.get(target) else { return };
    mob_look_at_entity(m, e, y_max, x_max);
}

/// `lookAt(e, yMax, xMax)`, with the entity at hand.
pub fn mob_look_at_entity(m: &mut dyn Mob, e: &dyn Entity, y_max: f32, x_max: f32) {
    let eb = e.base();
    let head = m.get_head_height() as f64;
    let b = m.base();
    let xd = eb.x - b.x;
    let zd = eb.z - b.z;
    let yd = if e.as_mob().is_some() {
        b.y + head - (eb.y + e.get_head_height() as f64)
    } else {
        (eb.bb.y0 + eb.bb.y1) / 2.0 - (b.y + head)
    };
    let sd = mth::sqrt_f64(xd * xd + zd * zd) as f64;
    let y_rot_d = (atan2(zd, xd) * 180.0 / PI as f64) as f32 - 90.0;
    let x_rot_d = (-(atan2(yd, sd) * 180.0 / PI as f64)) as f32;
    let b = m.base_mut();
    b.x_rot = -rotlerp(b.x_rot, x_rot_d, x_max);
    b.y_rot = rotlerp(b.y_rot, y_rot_d, y_max);
}

/// `rotlerp`: from `a` toward `b`, by at most `max` degrees.
pub fn rotlerp(a: f32, b: f32, max: f32) -> f32 {
    let mut diff = b - a;
    while diff < -180.0 {
        diff += 360.0;
    }
    while diff >= 180.0 {
        diff -= 360.0;
    }
    if diff > max {
        diff = max;
    }
    if diff < -max {
        diff = -max;
    }
    a + diff
}

/// `Mob.canSpawn`: nothing blocks building there, it collides with nothing, and it is not in liquid.
pub fn mob_can_spawn(m: &mut dyn Mob, level: &mut Level) -> bool {
    let bb = m.base().bb;
    level.is_unobstructed(&bb)
        && with_cubes(|boxes| {
            level.get_cubes_into(m.as_entity(), &bb, boxes);
            boxes.is_empty()
        })
        && !level.contains_any_liquid(&bb)
}

/// `canSee(target)`: no block between its eyes and the target's.
pub fn mob_can_see(m: &dyn Mob, level: &Level, target: &dyn Entity) -> bool {
    let b = m.base();
    let tb = target.base();
    level
        .clip(
            Vec3::new(b.x, b.y + m.get_head_height() as f64, b.z),
            Vec3::new(tb.x, tb.y + target.get_head_height() as f64, tb.z),
            false,
            false,
        )
        .is_none()
}

/// `canSee(target)` by id. An entity not in the level is not seen.
pub fn mob_can_see_id(m: &dyn Mob, level: &Level, target: EntityId) -> bool {
    level.entities.get(target).is_some_and(|t| mob_can_see(m, level, t))
}

/// `getViewVector(a)`: where it looks.
pub fn mob_get_view_vector(m: &dyn Mob, a: f32) -> Vec3 {
    let b = m.base();
    let (x_rot, y_rot) = if a == 1.0 {
        (b.x_rot, b.y_rot)
    } else {
        (b.x_rot_o + (b.x_rot - b.x_rot_o) * a, b.y_rot_o + (b.y_rot - b.y_rot_o) * a)
    };
    let deg = (std::f64::consts::PI / 180.0) as f32;
    let y_cos = mth::cos(-y_rot * deg - PI);
    let y_sin = mth::sin(-y_rot * deg - PI);
    let x_cos = -mth::cos(-x_rot * deg);
    let x_sin = mth::sin(-x_rot * deg);
    Vec3::new((y_sin * x_cos) as f64, x_sin as f64, (y_cos * x_cos) as f64)
}

/// `pick(range, a)`: the block its view meets within `range`.
pub fn mob_pick(m: &dyn Mob, level: &Level, range: f64, a: f32) -> Option<HitResult> {
    let from = m.mob().get_pos(a);
    let p = mob_get_view_vector(m, a);
    let to = from.add(p.x * range, p.y * range, p.z * range);
    level.clip(from, to, false, false)
}

/// `Mob.handleEntityEvent`: 2 hurt, 3 died.
pub fn mob_handle_entity_event(m: &mut dyn Mob, level: &mut Level, id: i8) {
    if id == 2 {
        let mb = m.mob_mut();
        mb.walk_anim_speed = 1.5;
        mb.entity.invulnerable_time = mb.invulnerable_duration;
        mb.hurt_time = 10;
        mb.hurt_duration = 10;
        mb.hurt_dir = 0.0;
        let name = m.get_hurt_sound();
        let volume = m.get_sound_volume();
        let b = m.base_mut();
        let pitch = (b.random.next_float() - b.random.next_float()) * 0.2 + 1.0;
        if let Some(name) = name {
            play_sound(level, b, name, volume, pitch);
        }
        m.hurt(level, Source::None, 0);
    } else if id == 3 {
        let name = m.get_death_sound();
        let volume = m.get_sound_volume();
        let b = m.base_mut();
        let pitch = (b.random.next_float() - b.random.next_float()) * 0.2 + 1.0;
        if let Some(name) = name {
            play_sound(level, b, name, volume, pitch);
        }
        m.mob_mut().health = 0;
        m.die(level, Source::None);
    }
}

/// What a [`Mob`] kind is called in messages: its save id, or its kind.
pub fn mob_name(kind: EntityKind) -> &'static str {
    super::entity_io::get_encode_id(kind).unwrap_or("Mob")
}

/// `new Mob(level)` itself: b1.7.3 can make one by its save id ("Mob", 48). It looks like a player and wanders its
/// head about.
#[derive(Clone, Debug)]
pub struct PlainMob {
    pub mob: MobBase,
}

crate::entity_deref!(PlainMob, mob, MobBase);

impl PlainMob {
    pub fn new(level: &Level) -> Self {
        PlainMob { mob: MobBase::new(EntityBase::new(level.next_entity_id())) }
    }
}

impl Entity for PlainMob {
    crate::entity_common!(crate::entity::EntityKind::Mob);
    crate::entity_as_mob!();
}

impl Mob for PlainMob {
    crate::mob_common!();
}
