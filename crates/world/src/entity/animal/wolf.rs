//! `world.entity.animal.Wolf`: tamed with bones, it follows and defends its owner, sits on command, and eats meat.
//! Wild ones hunt sheep and turn on a player who hits them, with their pack. Data 16 holds sitting (1), angry (2) and
//! tame (4); data 17 the owner's name; data 18 its health, for the client's tail.

use super::animal::animal_base;
use crate::entity::entity::{Source, play_sound};
use crate::entity::mob;
use crate::entity::pathfinder_mob::PathfinderMobBase;
use crate::entity::player::Player;
use crate::entity::projectile::arrow::Arrow;
use crate::entity::{Entity, EntityBase, EntityClass, EntityKind, Mob, PathfinderMob};
use crate::ids::item;
use crate::item::food::FoodItem;
use crate::level::{Level, LevelSource};
use pc_core::{Aabb, EntityId, mth};
use pc_nbt::CompoundTag;
use std::f32::consts::PI;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Wolf {
    pub pathfinder: PathfinderMobBase,
    pub wants_item: bool,
    pub head_tilt: f32,
    pub head_tilt_o: f32,
    pub fur_wet: bool,
    pub shaking: bool,
    pub shake_time: f32,
    pub shake_time_o: f32,
}

crate::entity_deref!(Wolf, pathfinder, PathfinderMobBase);

/// `String.equalsIgnoreCase`, char by char as Java compares UTF-16 units of names.
fn equals_ignore_case(a: &str, b: &str) -> bool {
    a.chars().count() == b.chars().count()
        && a.chars().zip(b.chars()).all(|(x, y)| {
            x == y || {
                let (ux, uy) = (x.to_uppercase().next(), y.to_uppercase().next());
                ux == uy || ux.and_then(|c| c.to_lowercase().next()) == uy.and_then(|c| c.to_lowercase().next())
            }
        })
}

impl Wolf {
    /// `new Wolf(level)`. Data 18 starts at 0: Java defined it from `health` before `Mob` had set it.
    pub fn new(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.entity_data.define_byte(16, 0);
        entity.entity_data.define_string(17, "");
        entity.entity_data.define_int(18, 0);
        let mut p = animal_base(entity);
        p.texture_name = "/mob/wolf.png";
        p.set_size(0.8, 0.8);
        p.run_speed = 1.1;
        p.health = 8;
        Wolf {
            pathfinder: p,
            wants_item: false,
            head_tilt: 0.0,
            head_tilt_o: 0.0,
            fur_wet: false,
            shaking: false,
            shake_time: 0.0,
            shake_time_o: 0.0,
        }
    }

    /// `getOwner`.
    pub fn get_owner(&self) -> &str {
        self.entity_data.get_string(17)
    }

    /// `setOwner`.
    pub fn set_owner(&mut self, name: &str) {
        self.entity_data.set_string(17, name);
    }

    fn set_flag(&mut self, bit: i8, value: bool) {
        let current = self.entity_data.get_byte(16);
        self.entity_data.set_byte(16, if value { current | bit } else { current & !bit });
    }

    /// `isSitting`.
    pub fn is_sitting(&self) -> bool {
        (self.entity_data.get_byte(16) & 1) != 0
    }

    /// `setSitting`.
    pub fn set_sitting(&mut self, value: bool) {
        self.set_flag(1, value);
    }

    /// `isAngry`.
    pub fn is_angry(&self) -> bool {
        (self.entity_data.get_byte(16) & 2) != 0
    }

    /// `setAngry`.
    pub fn set_angry(&mut self, value: bool) {
        self.set_flag(2, value);
    }

    /// `isTame`.
    pub fn is_tame(&self) -> bool {
        (self.entity_data.get_byte(16) & 4) != 0
    }

    /// `setTame`.
    pub fn set_tame(&mut self, value: bool) {
        self.set_flag(4, value);
    }

    /// `getAttackTarget`.
    pub fn get_attack_target(&self) -> Option<EntityId> {
        self.attack_target
    }

    /// `setAttackTarget`.
    pub fn set_attack_target(&mut self, target: Option<EntityId>) {
        self.attack_target = target;
    }

    /// `isFurWet`.
    pub fn is_fur_wet(&self) -> bool {
        self.fur_wet
    }

    /// `getWetBrightness(a)`: darker while wet.
    pub fn get_wet_brightness(&self, a: f32) -> f32 {
        0.75 + (self.shake_time_o + (self.shake_time - self.shake_time_o) * a) / 2.0 * 0.25
    }

    /// `getShakeAngle(a, offs)`.
    pub fn get_shake_angle(&self, a: f32, offs: f32) -> f32 {
        let mut progress = (self.shake_time_o + (self.shake_time - self.shake_time_o) * a + offs) / 1.8;
        if progress < 0.0 {
            progress = 0.0;
        } else if progress > 1.0 {
            progress = 1.0;
        }
        mth::sin(progress * PI) * mth::sin(progress * PI * 11.0) * 0.15 * PI
    }

    /// `getHeadTilt(a)`.
    pub fn get_head_tilt(&self, a: f32) -> f32 {
        (self.head_tilt_o + (self.head_tilt - self.head_tilt_o) * a) * 0.15 * PI
    }

    /// `getTailXRot`: up when angry, by health when tame.
    pub fn get_tail_x_rot(&self) -> f32 {
        if self.is_angry() {
            1.5393804
        } else if self.is_tame() {
            (0.55 - (20 - self.entity_data.get_integer(18)) as f32 * 0.02) * PI
        } else {
            (std::f64::consts::PI / 5.0) as f32
        }
    }

    /// `addTamingParticles(tamed)`: hearts, or smoke.
    fn add_taming_particles(&mut self, level: &mut Level, tamed: bool) {
        let id = if tamed { "heart" } else { "smoke" };
        for _ in 0..7 {
            let xd = self.random.next_gaussian() * 0.02;
            let yd = self.random.next_gaussian() * 0.02;
            let zd = self.random.next_gaussian() * 0.02;
            let (w, h) = (self.bb_width, self.bb_height);
            let x = self.x + (self.random.next_float() * w * 2.0) as f64 - w as f64;
            let y = self.y + 0.5 + (self.random.next_float() * h) as f64;
            let z = self.z + (self.random.next_float() * w * 2.0) as f64 - w as f64;
            level.add_particle(id, x, y, z, xd, yd, zd);
        }
    }

    /// `goToOwner(owner, dist)`: a path to its owner, or, more than 12 blocks away with no path, straight to a
    /// standing place beside them.
    fn go_to_owner(&mut self, level: &Level, owner: EntityId, dist: f32) {
        let path = level.find_path_to_entity(self, owner, 16.0);
        if path.is_none() && dist > 12.0 {
            let Some(e) = level.entities.get(owner) else { return };
            let x0 = mth::floor_f64(e.base().x) - 2;
            let z0 = mth::floor_f64(e.base().z) - 2;
            let y = mth::floor_f64(e.base().bb.y0);
            for i in 0..=4 {
                for j in 0..=4 {
                    if (i < 1 || j < 1 || i > 3 || j > 3)
                        && level.is_solid_tile(x0 + i, y - 1, z0 + j)
                        && !level.is_solid_tile(x0 + i, y, z0 + j)
                        && !level.is_solid_tile(x0 + i, y + 1, z0 + j)
                    {
                        let (y_rot, x_rot) = (self.y_rot, self.x_rot);
                        let x = ((x0 + i) as f32 + 0.5) as f64;
                        let z = ((z0 + j) as f32 + 0.5) as f64;
                        self.move_to(x, y as f64, z, y_rot, x_rot);
                        return;
                    }
                }
            }
        } else {
            self.path = path;
        }
    }
}

/// Its tame wolves' and pack's box: 16 blocks round, 4 up and down, from the block at its feet.
fn pack_box(b: &EntityBase) -> Aabb {
    Aabb::new(b.x, b.y, b.z, b.x + 1.0, b.y + 1.0, b.z + 1.0).grow(16.0, 4.0, 16.0)
}

impl Entity for Wolf {
    crate::entity_common!(EntityKind::Wolf);
    crate::entity_as_pathfinder_mob!();

    fn make_step_sound(&self) -> bool {
        false
    }

    fn get_texture(&self) -> Option<&str> {
        if self.is_tame() {
            Some("/mob/wolf_tame.png")
        } else if self.is_angry() {
            Some("/mob/wolf_angry.png")
        } else {
            Some(self.texture_name)
        }
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        mob::mob_add_additional_save_data(self, tag);
        tag.put_boolean("Angry", self.is_angry());
        tag.put_boolean("Sitting", self.is_sitting());
        tag.put_string("Owner", self.get_owner());
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        mob::mob_read_additional_save_data(self, tag);
        self.set_angry(tag.get_boolean("Angry"));
        self.set_sitting(tag.get_boolean("Sitting"));
        let owner = tag.get_string("Owner").to_owned();
        if !owner.is_empty() {
            self.set_owner(&owner);
            self.set_tame(true);
        }
    }

    fn tick(&mut self, level: &mut Level) {
        mob::mob_tick(self, level);
        self.head_tilt_o = self.head_tilt;
        if self.wants_item {
            self.head_tilt += (1.0 - self.head_tilt) * 0.4;
        } else {
            self.head_tilt += (0.0 - self.head_tilt) * 0.4;
        }
        if self.wants_item {
            self.look_time = 10;
        }
        if crate::entity::entity::entity_is_in_water_or_rained_on(self, level) {
            self.fur_wet = true;
            self.shaking = false;
            self.shake_time = 0.0;
            self.shake_time_o = 0.0;
        } else if self.shaking {
            // Java's test was `(furWet || shaking) && shaking`.
            if self.shake_time == 0.0 {
                let pitch = (self.random.next_float() - self.random.next_float()) * 0.2 + 1.0;
                play_sound(level, self, "mob.wolf.shake", self.get_sound_volume(), pitch);
            }
            self.shake_time_o = self.shake_time;
            self.shake_time += 0.05;
            if self.shake_time_o >= 2.0 {
                self.fur_wet = false;
                self.shaking = false;
                self.shake_time_o = 0.0;
                self.shake_time = 0.0;
            }
            if self.shake_time > 0.4 {
                let y0 = self.bb.y0 as f32;
                let count = (mth::sin((self.shake_time - 0.4) * PI) * 7.0) as i32;
                for _ in 0..count {
                    let w = self.bb_width;
                    let xo = (self.random.next_float() * 2.0 - 1.0) * w * 0.5;
                    let zo = (self.random.next_float() * 2.0 - 1.0) * w * 0.5;
                    let (x, z, xd, yd, zd) = (self.x, self.z, self.xd, self.yd, self.zd);
                    level.add_particle("splash", x + xo as f64, (y0 + 0.8) as f64, z + zo as f64, xd, yd, zd);
                }
            }
        }
    }

    fn get_head_height(&self) -> f32 {
        self.bb_height * 0.8
    }

    /// Halved damage from anything but players and arrows; a wild wolf hit by a player turns on them with its pack.
    fn hurt(&mut self, level: &mut Level, source: Source<'_>, dmg: i32) -> bool {
        let mut dmg = dmg;
        self.set_sitting(false);
        let me = self.id;
        let kind = source.kind(EntityKind::Wolf);
        let id = source.id(me);
        if kind.is_some_and(|k| !k.is_player() && k != EntityKind::Arrow) {
            dmg = (dmg + 1) / 2;
        }
        let arrow_owner = match &source {
            Source::Entity(e) => e.downcast_ref::<Arrow>().and_then(|a| a.owner),
            _ => None,
        };
        let player_name = match &source {
            Source::Entity(e) => e.as_player().map(|p| p.player().name.clone()),
            _ => None,
        };
        if !mob::mob_hurt(self, level, source, dmg) {
            return false;
        }

        let source_is_player = kind.is_some_and(|k| k.is_player());
        if !self.is_tame() && !self.is_angry() {
            if source_is_player {
                self.set_angry(true);
                self.attack_target = id;
            }
            // An arrow stands for its owner.
            let (id, kind) = match arrow_owner {
                Some(owner) if kind == Some(EntityKind::Arrow) => {
                    (Some(owner), level.entities.get(owner).map(|e| e.kind()))
                }
                _ => (id, kind),
            };
            if kind.is_some_and(|k| k.is_mob()) {
                let angry = kind.is_some_and(|k| k.is_player());
                let bb = pack_box(self);
                crate::level::with_entity_query(|wolves| {
                    level.get_entities_of_class_into(EntityClass::Kind(EntityKind::Wolf), &bb, wolves);
                    for &w in wolves.iter() {
                        let Some(wolf) = level.entities.get_mut(w).and_then(|e| e.downcast_mut::<Wolf>()) else {
                            continue;
                        };
                        if !wolf.is_tame() && wolf.attack_target.is_none() {
                            wolf.attack_target = id;
                            if angry {
                                wolf.set_angry(true);
                            }
                        }
                    }
                });
                // It is out of the level while hurt, so the search above missed it; Java's found it too.
                if self.bb.intersects(&bb) && !self.is_tame() && self.attack_target.is_none() {
                    self.attack_target = id;
                    if angry {
                        self.set_angry(true);
                    }
                }
            }
        } else if id != Some(me) && id.is_some() {
            if self.is_tame() && player_name.is_some_and(|name| equals_ignore_case(&name, self.get_owner())) {
                return true;
            }
            self.attack_target = id;
        }
        true
    }

    /// A wild wolf with a bone in front of it may be tamed (one in three); a tame one eats meat when hurt, or sits or
    /// stands at its owner's word.
    fn interact(&mut self, level: &mut Level, player: &mut dyn Player) -> bool {
        let selected = player.player().inventory.selected;
        let held = player.player().inventory.get_selected().map(|i| i.id);
        if !self.is_tame() {
            if held == Some(item::BONE) && !self.is_angry() {
                use_up_one(player, selected);
                if !level.is_online {
                    if self.random.next_int_bounded(3) == 0 {
                        self.set_tame(true);
                        self.path = None;
                        self.set_sitting(true);
                        self.health = 20;
                        let name = player.player().name.clone();
                        self.set_owner(&name);
                        self.add_taming_particles(level, true);
                        level.broadcast_entity_event(self.id, 7);
                    } else {
                        self.add_taming_particles(level, false);
                        level.broadcast_entity_event(self.id, 6);
                    }
                }
                return true;
            }
        } else {
            let food = held
                .and_then(|id| crate::item::items().get(id))
                .and_then(|item| item.downcast_ref::<FoodItem>().map(|f| f.is_meat()));
            if food == Some(true) && self.entity_data.get_integer(18) < 20 {
                use_up_one(player, selected);
                let nutrition = crate::item::items()
                    .get(item::PORK_CHOP_RAW)
                    .and_then(|i| i.downcast_ref::<FoodItem>())
                    .map_or(3, |f| f.get_nutrition());
                self.heal(nutrition);
                return true;
            }
            if equals_ignore_case(&player.player().name, self.get_owner()) {
                if !level.is_online {
                    let sitting = self.is_sitting();
                    self.set_sitting(!sitting);
                    self.jumping = false;
                    self.path = None;
                }
                return true;
            }
        }
        false
    }

    fn handle_entity_event(&mut self, level: &mut Level, event: i8) {
        match event {
            7 => self.add_taming_particles(level, true),
            6 => self.add_taming_particles(level, false),
            8 => {
                self.shaking = true;
                self.shake_time = 0.0;
                self.shake_time_o = 0.0;
            }
            _ => mob::mob_handle_entity_event(self, level, event),
        }
    }
}

/// `item.count--`, and the slot emptied when that was the last.
fn use_up_one(player: &mut dyn Player, selected: i32) {
    let slot = &mut player.player_mut().inventory.items[selected as usize];
    if let Some(item) = slot {
        item.count -= 1;
        if item.count <= 0 {
            *slot = None;
        }
    }
}

impl Mob for Wolf {
    crate::mob_common!();

    fn is_shootable(&self) -> bool {
        !self.is_tame()
    }

    fn get_ambient_sound(&mut self) -> Option<&'static str> {
        if self.is_angry() {
            Some("mob.wolf.growl")
        } else if self.random.next_int_bounded(3) == 0 {
            if self.is_tame() && self.entity_data.get_integer(18) < 10 {
                Some("mob.wolf.whine")
            } else {
                Some("mob.wolf.panting")
            }
        } else {
            Some("mob.wolf.bark")
        }
    }

    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("mob.wolf.hurt")
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        Some("mob.wolf.death")
    }

    fn get_sound_volume(&self) -> f32 {
        0.4
    }

    fn get_death_loot(&self) -> i32 {
        -1
    }

    /// A tame wolf follows its owner, and sits when they are away; a wild one now and then picks a sheep to hunt.
    fn update_ai(&mut self, level: &mut Level) {
        crate::entity::pathfinder_mob::pathfinder_mob_update_ai(self, level);
        if !self.hold_ground && !self.is_path_finding() && self.is_tame() && self.riding.is_none() {
            match level.get_player_by_name(self.get_owner()) {
                Some(owner) => {
                    let dist = level.entities.get(owner).map_or(0.0, |p| p.base().distance_to(self));
                    if dist > 5.0 {
                        self.go_to_owner(level, owner, dist);
                    }
                }
                None => {
                    if !self.is_was_in_water(level) {
                        self.set_sitting(true);
                    }
                }
            }
        } else if self.attack_target.is_none()
            && !self.is_path_finding()
            && !self.is_tame()
            && level.random.next_int_bounded(100) == 0
        {
            let bb = pack_box(self);
            let target = crate::level::with_entity_query(|sheep| {
                level.get_entities_of_class_into(EntityClass::Kind(EntityKind::Sheep), &bb, sheep);
                if sheep.is_empty() {
                    None
                } else {
                    let i = level.random.next_int_bounded(sheep.len() as i32);
                    Some(sheep[i as usize])
                }
            });
            if target.is_some() {
                self.attack_target = target;
            }
        }
        if self.is_was_in_water(level) {
            self.set_sitting(false);
        }
        if !level.is_online {
            let health = self.health;
            self.entity_data.set_int(18, health);
        }
    }

    fn ai_step(&mut self, level: &mut Level) {
        mob::mob_ai_step(self, level);
        self.wants_item = false;
        if self.is_looking_at_an_entity() && !self.is_path_finding() && !self.is_angry() {
            let held = self
                .looking_at
                .and_then(|id| level.entities.get(id))
                .and_then(|e| e.as_player())
                .and_then(|p| p.player().inventory.get_selected().map(|i| i.id));
            if let Some(held) = held {
                if !self.is_tame() && held == item::BONE {
                    self.wants_item = true;
                } else if self.is_tame() {
                    if let Some(food) = crate::item::items().get(held).and_then(|i| i.downcast_ref::<FoodItem>()) {
                        self.wants_item = food.is_meat();
                    }
                }
            }
        }
        if !self.interpolate_only && self.fur_wet && !self.shaking && !self.is_path_finding() && self.on_ground {
            self.shaking = true;
            self.shake_time = 0.0;
            self.shake_time_o = 0.0;
            level.broadcast_entity_event(self.id, 8);
        }
    }

    fn get_max_head_x_rot(&self) -> i32 {
        if self.is_sitting() { 20 } else { 40 }
    }

    fn get_max_spawn_cluster_size(&self) -> i32 {
        8
    }
}

impl PathfinderMob for Wolf {
    crate::pathfinder_mob_common!();

    fn should_hold_ground(&self) -> bool {
        self.is_sitting() || self.shaking
    }

    fn find_attack_target(&mut self, level: &mut Level) -> Option<EntityId> {
        if self.is_angry() { level.get_nearest_player(self, 16.0) } else { None }
    }

    /// Bites within 1.5 blocks (4 when tame, 2 when wild), or leaps from 2 to 6 blocks one time in ten.
    fn check_hurt_target(&mut self, level: &mut Level, target: EntityId, d: f32) {
        let Some(t) = level.entities.get(target) else { return };
        let (tx, tz, ty0, ty1) = (t.base().x, t.base().z, t.base().bb.y0, t.base().bb.y1);
        if !(d > 2.0) || !(d < 6.0) || self.random.next_int_bounded(10) != 0 {
            if (d as f64) < 1.5 && ty1 > self.bb.y0 && ty0 < self.bb.y1 {
                self.attack_time = 20;
                let damage = if self.is_tame() { 4 } else { 2 };
                level.with_entity(target, |t, level| t.hurt(level, Source::Entity(self), damage));
            }
        } else if self.on_ground {
            let xdd = tx - self.x;
            let zdd = tz - self.z;
            let dd = mth::sqrt_f64(xdd * xdd + zdd * zdd);
            self.xd = xdd / dd as f64 * 0.5 * 0.8f32 as f64 + self.xd * 0.2f32 as f64;
            self.zd = zdd / dd as f64 * 0.5 * 0.8f32 as f64 + self.zd * 0.2f32 as f64;
            self.yd = 0.4f32 as f64;
        }
    }
}
