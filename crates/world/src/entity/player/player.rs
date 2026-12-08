//! `world.entity.player.Player`: what the local player, the server's players and the other players a client draws
//! share. Its inventory, digging and attacking, dropping items, beds and sleep, armour, and the stats it counts.
//!
//! [`PlayerBase`] holds the fields and [`Player`] what the subclasses (the client's local and remote players, the
//! server's player) override. The `player_*` functions are `Player`'s bodies. The menus (`inventoryMenu`,
//! `containerMenu`, `openContainer` and the rest) are WP06's; stats are counted through [`Player::award_stat`], which
//! WP22 fills in.

use super::{BedSleepingResult, Inventory};
use crate::block::bed::BedBlock;
use crate::entity::animal::wolf::Wolf;
use crate::entity::entity::{self, Entity, EntityBase, Source, entity_is_under_liquid};
use crate::entity::item::item_entity::ItemEntity;
use crate::entity::kind::EntityKind;
use crate::entity::mob::{self, Mob, MobBase};
use crate::entity::projectile::arrow::Arrow;
use crate::ids::{block as tile, item as item_id};
use crate::inventory::{AbstractContainerMenu, ContainerRef, InventoryMenu};
use crate::item::ItemStack;
use crate::level::Level;
use crate::material;
use pc_core::pos::BlockPos;
use pc_core::{Aabb, EntityId, mth};
use pc_nbt::CompoundTag;
use std::f32::consts::PI;
use std::ops::{Deref, DerefMut};

/// The stats `Player` counts (Java: fields of `Stats` and `Achievements`). WP22 maps them to its stat ids.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PlayerStat {
    PlayOneMinute,
    Deaths,
    PlayerKills,
    MobKills,
    Drop,
    DamageTaken,
    DamageDealt,
    Jump,
    DiveOneCm,
    SwimOneCm,
    ClimbOneCm,
    WalkOneCm,
    FlyOneCm,
    MinecartOneCm,
    BoatOneCm,
    PigOneCm,
    FallOneCm,
    FishCaught,
    /// `Achievements.onARail`.
    OnARail,
    /// `Achievements.killEnemy`.
    KillEnemy,
    /// `Achievements.flyPig`.
    FlyPig,
    /// `Achievements.mineWood`.
    MineWood,
    /// `Achievements.killCow`.
    KillCow,
    /// `Achievements.buildWorkBench`.
    BuildWorkBench,
    /// `Achievements.buildPickaxe`.
    BuildPickaxe,
    /// `Achievements.buildFurnace`.
    BuildFurnace,
    /// `Achievements.buildHoe`.
    BuildHoe,
    /// `Achievements.makeBread`.
    MakeBread,
    /// `Achievements.bakeCake`.
    BakeCake,
    /// `Achievements.buildBetterPickaxe`.
    BuildBetterPickaxe,
    /// `Achievements.buildSword`.
    BuildSword,
    /// `Achievements.acquireIron`.
    AcquireIron,
    /// `Achievements.cookFish`.
    CookFish,
}

/// `Player`'s fields.
#[derive(Debug)]
pub struct PlayerBase {
    pub mob: MobBase,
    pub inventory: Inventory,
    /// `inventoryMenu`: the player's own menu. `None` only while it is taken out to act on (see
    /// [`with_open_menu`]).
    pub inventory_menu: Option<Box<AbstractContainerMenu>>,
    /// `containerMenu` when it is not the inventory menu: a chest's, a workbench's, a furnace's, a dispenser's.
    /// `None` when the inventory menu is the open one.
    pub container_menu: Option<Box<AbstractContainerMenu>>,
    pub user_type: i8,
    pub score: i32,
    pub o_bob: f32,
    pub bob: f32,
    pub swinging: bool,
    pub swing_time: i32,
    pub name: String,
    pub dimension: i32,
    pub cloak_texture: Option<String>,
    pub x_cloak_o: f64,
    pub y_cloak_o: f64,
    pub z_cloak_o: f64,
    pub x_cloak: f64,
    pub y_cloak: f64,
    pub z_cloak: f64,
    pub player_is_sleeping: bool,
    pub bed_position: Option<BlockPos>,
    pub sleep_counter: i32,
    pub bed_offset_x: f32,
    pub bed_offset_y: f32,
    pub bed_offset_z: f32,
    pub respawn_position: Option<BlockPos>,
    pub minecart_start: Option<BlockPos>,
    pub changing_dimension_delay: i32,
    pub is_inside_portal: bool,
    pub portal_time: f32,
    pub o_portal_time: f32,
    /// Damage below a whole point that armour held back, carried to the next hit.
    pub dmg_spill: i32,
    /// `fishing`: its fishing hook in the water.
    pub fishing: Option<EntityId>,
}

impl PlayerBase {
    /// `new Player(level)`: data 16 (a byte), eyes 1.62 up, at the level's spawn, 20 health. Its id comes from the
    /// level's counter.
    pub fn new(level: &Level, name: impl Into<String>) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.entity_data.define_byte(16, 0);
        let mut mob = MobBase::new(entity);
        mob.entity.height_offset = 1.62;
        let spawn = level.get_shared_spawn_pos();
        mob.entity.move_to(spawn.x as f64 + 0.5, (spawn.y + 1) as f64, spawn.z as f64 + 0.5, 0.0, 0.0);
        mob.health = 20;
        mob.model_name = Some("humanoid");
        mob.rot_offs = 180.0;
        mob.entity.flame_time = 20;
        mob.texture_name = "/mob/char.png";
        PlayerBase {
            mob,
            inventory: Inventory::new(),
            inventory_menu: Some(Box::new(InventoryMenu::new(!level.is_online))),
            container_menu: None,
            user_type: 0,
            score: 0,
            o_bob: 0.0,
            bob: 0.0,
            swinging: false,
            swing_time: 0,
            name: name.into(),
            dimension: 0,
            cloak_texture: None,
            x_cloak_o: 0.0,
            y_cloak_o: 0.0,
            z_cloak_o: 0.0,
            x_cloak: 0.0,
            y_cloak: 0.0,
            z_cloak: 0.0,
            player_is_sleeping: false,
            bed_position: None,
            sleep_counter: 0,
            bed_offset_x: 0.0,
            bed_offset_y: 0.0,
            bed_offset_z: 0.0,
            respawn_position: None,
            minecart_start: None,
            changing_dimension_delay: 20,
            is_inside_portal: false,
            portal_time: 0.0,
            o_portal_time: 0.0,
            dmg_spill: 0,
            fishing: None,
        }
    }

    /// `getScore`.
    pub fn get_score(&self) -> i32 {
        self.score
    }

    /// `getSelectedItem`.
    pub fn get_selected_item(&self) -> Option<&ItemStack> {
        self.inventory.get_selected()
    }

    /// `removeSelectedItem`.
    pub fn remove_selected_item(&mut self) {
        let selected = self.inventory.selected;
        self.inventory.set_item(selected, None);
    }

    /// `swing`: starts the arm's swing.
    pub fn swing(&mut self) {
        self.swing_time = -1;
        self.swinging = true;
    }

    /// `prepareCustomTextures`: the cloak, by name.
    pub fn prepare_custom_textures(&mut self) {
        let cloak = format!("http://s3.amazonaws.com/MinecraftCloaks/{}.png", self.name);
        self.mob.entity.custom_texture_url2 = Some(cloak.clone());
        self.cloak_texture = Some(cloak);
    }

    /// `isSleeping`.
    pub fn is_sleeping(&self) -> bool {
        self.player_is_sleeping
    }

    /// `isSleepingLongEnough`.
    pub fn is_sleeping_long_enough(&self) -> bool {
        self.player_is_sleeping && self.sleep_counter >= 100
    }

    /// `getSleepTimer`.
    pub fn get_sleep_timer(&self) -> i32 {
        self.sleep_counter
    }

    /// `getRespawnPosition`.
    pub fn get_respawn_position(&self) -> Option<BlockPos> {
        self.respawn_position
    }

    /// `setRespawnPosition`.
    pub fn set_respawn_position(&mut self, pos: Option<BlockPos>) {
        self.respawn_position = pos;
    }

    /// `setDefaultHeadHeight`.
    pub fn set_default_head_height(&mut self) {
        self.mob.entity.height_offset = 1.62;
    }

    /// `setBedOffset(direction)`: where the head lies, from the bed's middle.
    fn set_bed_offset(&mut self, bed_direction: i32) {
        self.bed_offset_x = 0.0;
        self.bed_offset_z = 0.0;
        match bed_direction {
            0 => self.bed_offset_z = -1.8,
            1 => self.bed_offset_x = 1.8,
            2 => self.bed_offset_z = 1.8,
            3 => self.bed_offset_x = -1.8,
            _ => {}
        }
    }

    /// `getSleepRotation`: which way it lies.
    pub fn get_sleep_rotation(&self, level: &Level) -> f32 {
        if let Some(bed) = self.bed_position {
            let data = level.get_data(bed.x, bed.y, bed.z);
            match BedBlock::get_direction(data) {
                0 => return 90.0,
                1 => return 0.0,
                2 => return 270.0,
                3 => return 180.0,
                _ => {}
            }
        }
        0.0
    }
}

impl Deref for PlayerBase {
    type Target = MobBase;

    fn deref(&self) -> &MobBase {
        &self.mob
    }
}

impl DerefMut for PlayerBase {
    fn deref_mut(&mut self) -> &mut MobBase {
        &mut self.mob
    }
}

/// What `Player`'s subclasses override.
pub trait Player: Mob {
    fn player(&self) -> &PlayerBase;

    fn player_mut(&mut self) -> &mut PlayerBase;

    /// `prepareForTick`: reads its input before the level ticks it.
    fn prepare_for_tick(&mut self, level: &mut Level);

    /// `closeContainer`: back to the inventory menu. The server's player also tells its client and lets the menu
    /// hear it closed (`removed`).
    fn close_container(&mut self, level: &mut Level) {
        let _ = level;
        self.player_mut().container_menu = None;
    }

    /// `openContainer(container)`: a chest's menu (one chest, a double chest or a chest minecart). `name` and `size`
    /// are the container's as it opens (a minecart being interacted with is out of the level); `container` is how the
    /// menu finds it after (`ContainerMenu::with_size` makes the menu from these). `Player` itself opens nothing; the
    /// server's player and the client's do.
    fn open_container(&mut self, level: &mut Level, name: &str, size: i32, container: ContainerRef) {
        let _ = (level, name, size, container);
    }

    /// `startCrafting(x, y, z)`: the workbench's menu.
    fn start_crafting(&mut self, level: &mut Level, x: i32, y: i32, z: i32) {
        let _ = (level, x, y, z);
    }

    /// `openFurnace(furnace)`: the furnace's menu.
    fn open_furnace(&mut self, level: &mut Level, furnace: ContainerRef) {
        let _ = (level, furnace);
    }

    /// `openTrap(trap)`: the dispenser's menu.
    fn open_trap(&mut self, level: &mut Level, trap: ContainerRef) {
        let _ = (level, trap);
    }

    /// `openTextEdit(sign)`: the screen for writing on the sign at this place. WP19: the client's player opens it.
    fn open_text_edit(&mut self, level: &mut Level, x: i32, y: i32, z: i32) {
        let _ = (level, x, y, z);
    }

    /// `take(entity, count)`: it picked up `entity` (an item or an arrow); the client animates it.
    fn take(&mut self, level: &mut Level, e: EntityId, org_count: i32) {
        let _ = (level, e, org_count);
    }

    /// `respawn`.
    fn respawn(&mut self, level: &mut Level) {
        let _ = level;
    }

    /// `carriedChanged(item)`.
    fn carried_changed(&mut self, item: Option<&ItemStack>) {
        let _ = item;
    }

    /// `displayClientMessage(id)`: a line of the language file for the player to read.
    fn display_client_message(&mut self, message_id: &str) {
        let _ = message_id;
    }

    /// `awardStat(stat, count)`. WP22 counts them.
    fn award_stat(&mut self, stat: PlayerStat, count: i32) {
        let _ = (stat, count);
    }

    /// `reallyDrop(item)`: puts a dropped item in the level. The client's player leaves that to the server.
    fn really_drop(&mut self, level: &mut Level, item: ItemEntity) {
        level.add_entity(Box::new(item));
    }

    /// `isPvpOn`: whether players may hurt each other, so its wolves go for players too.
    fn is_pvp_on(&self) -> bool {
        false
    }

    /// `setDefaultHeadHeight`: the eyes back at their height when it gets up. The client's remote players keep theirs
    /// at their feet (WP13).
    fn set_default_head_height(&mut self) {
        self.player_mut().set_default_head_height();
    }
}

/// Implements [`Entity::as_mob`], [`Entity::as_player`] and their `_mut`s for a player class.
#[macro_export]
macro_rules! entity_as_player {
    () => {
        $crate::entity_as_mob!();

        fn as_player(&self) -> Option<&dyn $crate::entity::player::Player> {
            Some(self)
        }

        fn as_player_mut(&mut self) -> Option<&mut dyn $crate::entity::player::Player> {
            Some(self)
        }
    };
}

/// `Player.tick`: sleep, then the mob's tick, then the cloak's swing.
pub fn player_tick(p: &mut dyn Player, level: &mut Level) {
    if p.player().player_is_sleeping {
        let pb = p.player_mut();
        pb.sleep_counter += 1;
        if pb.sleep_counter > 100 {
            pb.sleep_counter = 100;
        }
        if !level.is_online {
            if !check_bed(p.player(), level) {
                player_stop_sleep_in_bed(p, level, true, true, false);
            } else if level.is_day() {
                player_stop_sleep_in_bed(p, level, false, true, true);
            }
        }
    } else if p.player().sleep_counter > 0 {
        let pb = p.player_mut();
        pb.sleep_counter += 1;
        if pb.sleep_counter >= 110 {
            pb.sleep_counter = 0;
        }
    }

    mob::mob_tick(p, level);
    if !level.is_online && p.player().container_menu.as_ref().is_some_and(|menu| !menu.still_valid(&*p, level)) {
        p.close_container(level);
        p.player_mut().container_menu = None;
    }

    let pb = p.player_mut();
    pb.x_cloak_o = pb.x_cloak;
    pb.y_cloak_o = pb.y_cloak;
    pb.z_cloak_o = pb.z_cloak;
    let xca = pb.x - pb.x_cloak;
    let yca = pb.y - pb.y_cloak;
    let zca = pb.z - pb.z_cloak;
    let m = 10.0;
    if xca > m {
        pb.x_cloak = pb.x;
        pb.x_cloak_o = pb.x_cloak;
    }
    if zca > m {
        pb.z_cloak = pb.z;
        pb.z_cloak_o = pb.z_cloak;
    }
    if yca > m {
        pb.y_cloak = pb.y;
        pb.y_cloak_o = pb.y_cloak;
    }
    if xca < -m {
        pb.x_cloak = pb.x;
        pb.x_cloak_o = pb.x_cloak;
    }
    if zca < -m {
        pb.z_cloak = pb.z;
        pb.z_cloak_o = pb.z_cloak;
    }
    if yca < -m {
        pb.y_cloak = pb.y;
        pb.y_cloak_o = pb.y_cloak;
    }
    pb.x_cloak += xca * 0.25;
    pb.z_cloak += zca * 0.25;
    pb.y_cloak += yca * 0.25;
    p.award_stat(PlayerStat::PlayOneMinute, 1);
    if p.base().riding.is_none() {
        p.player_mut().minecart_start = None;
    }
}

/// `Player.rideTick`: the bob stops, and the ride is counted.
pub fn player_ride_tick(p: &mut dyn Player, level: &mut Level) {
    let (x0, y0, z0) = (p.base().x, p.base().y, p.base().z);
    mob::mob_ride_tick(p, level);
    let pb = p.player_mut();
    pb.o_bob = pb.bob;
    pb.bob = 0.0;
    let (xd, yd, zd) = (pb.x - x0, pb.y - y0, pb.z - z0);
    count_riding(p, level, xd, yd, zd);
}

/// `Player.resetPos`: standing size and full health again, lifted clear of blocks.
pub fn player_reset_pos(p: &mut dyn Player, level: &Level) {
    p.base_mut().height_offset = 1.62;
    p.base_mut().set_size(0.6, 1.8);
    entity::entity_reset_pos(p, level);
    let pb = p.player_mut();
    pb.health = 20;
    pb.death_time = 0;
}

/// `Player.updateAi`: only the arm's swing.
pub fn player_update_ai(p: &mut dyn Player, level: &mut Level) {
    let _ = level;
    let pb = p.player_mut();
    if pb.swinging {
        pb.swing_time += 1;
        if pb.swing_time >= 8 {
            pb.swing_time = 0;
            pb.swinging = false;
        }
    } else {
        pb.swing_time = 0;
    }
    pb.mob.attack_anim = pb.swing_time as f32 / 8.0;
}

/// `Player.aiStep`: healing on peaceful, the inventory's tick, the mob's step, the view bob, and touching what is near.
pub fn player_ai_step(p: &mut dyn Player, level: &mut Level) {
    // `tickCount % 20 * 12` is `(tickCount % 20) * 12`: every 20 ticks, kept as Java wrote it.
    if level.difficulty == 0 && p.player().health < 20 && p.base().tick_count % 20 * 12 == 0 {
        p.player_mut().heal(1);
    }
    inventory_tick(p, level);
    let pb = p.player_mut();
    pb.o_bob = pb.bob;
    mob::mob_ai_step(p, level);
    let pb = p.player_mut();
    let mut t_bob = mth::sqrt_f64(pb.xd * pb.xd + pb.zd * pb.zd);
    let mut t_tilt = (pc_core::java::atan(-pb.yd * 0.2f32 as f64) as f32) * 15.0;
    if t_bob > 0.1 {
        t_bob = 0.1;
    }
    if !pb.on_ground || pb.health <= 0 {
        t_bob = 0.0;
    }
    if pb.on_ground || pb.health <= 0 {
        t_tilt = 0.0;
    }
    pb.bob += (t_bob - pb.bob) * 0.4;
    pb.mob.tilt += (t_tilt - pb.tilt) * 0.8;
    if pb.health > 0 {
        let bb = pb.bb.grow(1.0, 0.0, 1.0);
        let me = pb.id;
        crate::level::with_entity_query(|near| {
            level.get_entities_into(Some(me), &bb, near);
            for &id in near.iter() {
                level.with_entity(id, |e, level| {
                    if !e.base().removed {
                        e.player_touch(level, p);
                    }
                });
            }
        });
    }
}

/// `Inventory.tick`: each stack's `inventoryTick`, taken out of its slot while it runs.
fn inventory_tick(p: &mut dyn Player, level: &mut Level) {
    for i in 0..36 {
        let Some(mut stack) = p.player_mut().inventory.items[i].take() else { continue };
        let selected = p.player().inventory.selected == i as i32;
        stack.tick_in_inventory(level, p.as_entity_mut(), i as i32, selected);
        let slot = &mut p.player_mut().inventory.items[i];
        if slot.is_none() {
            *slot = Some(stack);
        }
    }
}

/// `Player.die`: drops everything, falls flat, and is knocked away from what killed it.
pub fn player_die(p: &mut dyn Player, level: &mut Level, source: Source<'_>) {
    let has_source = !source.is_none();
    mob::mob_die(p, level, source);
    let b = p.base_mut();
    b.set_size(0.2, 0.2);
    let (x, y, z) = (b.x, b.y, b.z);
    b.set_pos(x, y, z);
    b.yd = 0.1f32 as f64;
    if p.player().name == "Notch" {
        player_drop(p, level, Some(ItemStack::new(item_id::APPLE, 1, 0)), true);
    }
    inventory_drop_all(p, level);
    let pb = p.player_mut();
    if has_source {
        let a = (pb.hurt_dir + pb.y_rot) * PI / 180.0;
        pb.mob.entity.xd = (-mth::cos(a) * 0.1) as f64;
        pb.mob.entity.zd = (-mth::sin(a) * 0.1) as f64;
    } else {
        pb.mob.entity.xd = 0.0;
        pb.mob.entity.zd = 0.0;
    }
    pb.mob.entity.height_offset = 0.1;
    p.award_stat(PlayerStat::Deaths, 1);
}

/// `Inventory.dropAll`: every stack thrown at random, then the armour.
fn inventory_drop_all(p: &mut dyn Player, level: &mut Level) {
    for i in 0..36 {
        if let Some(item) = p.player_mut().inventory.items[i].take() {
            player_drop(p, level, Some(item), true);
        }
    }
    for i in 0..4 {
        if let Some(item) = p.player_mut().inventory.armor[i].take() {
            player_drop(p, level, Some(item), true);
        }
    }
}

/// `Player.awardKillScore`.
pub fn player_award_kill_score(p: &mut dyn Player, level: &mut Level, victim: EntityKind, score: i32) {
    let _ = level;
    p.player_mut().score += score;
    if victim.is_player() {
        p.award_stat(PlayerStat::PlayerKills, 1);
    } else {
        p.award_stat(PlayerStat::MobKills, 1);
    }
}

/// `Player.drop()`: one of the selected stack, thrown ahead.
pub fn player_drop_selected(p: &mut dyn Player, level: &mut Level) {
    let selected = p.player().inventory.selected;
    let item = p.player_mut().inventory.remove_item(selected, 1);
    player_drop(p, level, item, false);
}

/// `Player.drop(item, randomly)`: throws the stack from its eyes, ahead or (`randomly`) any way.
pub fn player_drop(p: &mut dyn Player, level: &mut Level, item: Option<ItemStack>, randomly: bool) {
    let Some(item) = item else { return };
    let b = p.base();
    let y = b.y - 0.3f32 as f64 + p.get_head_height() as f64;
    let mut thrown = ItemEntity::new(level, b.x, y, b.z, item);
    thrown.throw_time = 40;
    let b = p.base_mut();
    if randomly {
        let pow2 = b.random.next_float() * 0.5;
        let dir = b.random.next_float() * PI * 2.0;
        thrown.xd = (-mth::sin(dir) * pow2) as f64;
        thrown.zd = (mth::cos(dir) * pow2) as f64;
        thrown.yd = 0.2f32 as f64;
    } else {
        let pow = 0.3f32;
        let y_rot = b.y_rot / 180.0 * PI;
        let x_rot = b.x_rot / 180.0 * PI;
        thrown.xd = (-mth::sin(y_rot) * mth::cos(x_rot) * pow) as f64;
        thrown.zd = (mth::cos(y_rot) * mth::cos(x_rot) * pow) as f64;
        thrown.yd = (-mth::sin(x_rot) * pow + 0.1) as f64;
        let mut pow = 0.02f32;
        let dir2 = b.random.next_float() * PI * 2.0;
        pow *= b.random.next_float();
        thrown.xd += pc_core::java::cos(dir2 as f64) * pow as f64;
        thrown.yd += ((b.random.next_float() - b.random.next_float()) * 0.1) as f64;
        thrown.zd += pc_core::java::sin(dir2 as f64) * pow as f64;
    }
    p.really_drop(level, thrown);
    p.award_stat(PlayerStat::Drop, 1);
}

/// `Player.getDestroySpeed(tile)`: its tool's speed, a fifth under water and a fifth again off the ground.
pub fn player_get_destroy_speed(p: &dyn Player, level: &Level, tile: i32) -> f32 {
    let Some(block) = crate::block::blocks().get(tile) else { return 1.0 };
    let mut speed = p.player().inventory.get_destroy_speed(block);
    if entity_is_under_liquid(p.as_entity(), level, &material::WATER) {
        speed /= 5.0;
    }
    if !p.base().on_ground {
        speed /= 5.0;
    }
    speed
}

/// `Player.canDestroy(tile)`.
pub fn player_can_destroy(p: &dyn Player, tile: i32) -> bool {
    match crate::block::blocks().get(tile) {
        Some(block) => p.player().inventory.can_destroy(block),
        None => true,
    }
}

/// `Player.readAdditionalSaveData`. A player saved asleep wakes in its bed's place.
pub fn player_read_additional_save_data(p: &mut dyn Player, tag: &CompoundTag) {
    mob::mob_read_additional_save_data(p, tag);
    let pb = p.player_mut();
    pb.inventory.load(tag.get_list("Inventory"));
    pb.dimension = tag.get_int("Dimension");
    pb.player_is_sleeping = tag.get_boolean("Sleeping");
    pb.sleep_counter = tag.get_short("SleepTimer") as i32;
    if pb.player_is_sleeping {
        pb.bed_position = Some(BlockPos::new(mth::floor_f64(pb.x), mth::floor_f64(pb.y), mth::floor_f64(pb.z)));
        // Java's stopSleepInBed(true, true, false) reads the level here; a loaded player has none yet. What it does
        // without one: stands up, and wakes forcefully.
        player_stop_sleep_detached(pb);
    }
    if tag.contains("SpawnX") && tag.contains("SpawnY") && tag.contains("SpawnZ") {
        pb.respawn_position = Some(BlockPos::new(tag.get_int("SpawnX"), tag.get_int("SpawnY"), tag.get_int("SpawnZ")));
    }
}

/// `stopSleepInBed(true, _, false)` for a player that is not in a level: the size and eyes of a standing player, not
/// asleep, the sleep counter reset. The bed is not freed, and the level's sleeping list is not updated.
fn player_stop_sleep_detached(pb: &mut PlayerBase) {
    pb.mob.entity.set_size(0.6, 1.8);
    pb.set_default_head_height();
    pb.player_is_sleeping = false;
    pb.sleep_counter = 0;
}

/// `Player.addAdditonalSaveData`.
pub fn player_add_additional_save_data(p: &dyn Player, tag: &mut CompoundTag) {
    mob::mob_add_additional_save_data(p, tag);
    let pb = p.player();
    tag.put_list("Inventory", pb.inventory.save());
    tag.put_int("Dimension", pb.dimension);
    tag.put_boolean("Sleeping", pb.player_is_sleeping);
    tag.put_short("SleepTimer", pb.sleep_counter as i16);
    if let Some(pos) = pb.respawn_position {
        tag.put_int("SpawnX", pos.x);
        tag.put_int("SpawnY", pos.y);
        tag.put_int("SpawnZ", pos.z);
    }
}

/// `Player.getHeadHeight`.
pub fn player_get_head_height(p: &dyn Player) -> f32 {
    let _ = p;
    0.12
}

/// `Player.hurt`: wakes it; monsters and arrows hurt by difficulty; its wolves go for a mob that hurt it.
pub fn player_hurt(p: &mut dyn Player, level: &mut Level, mut source: Source<'_>, mut dmg: i32) -> bool {
    p.player_mut().no_action_time = 0;
    if p.player().health <= 0 {
        return false;
    }
    if p.player().player_is_sleeping && !level.is_online {
        player_stop_sleep_in_bed(p, level, true, true, false);
    }
    let kind = source.kind(p.kind());
    if kind.is_some_and(|k| k.is_monster() || k == EntityKind::Arrow) {
        if level.difficulty == 0 {
            dmg = 0;
        }
        if level.difficulty == 1 {
            dmg = dmg / 3 + 1;
        }
        if level.difficulty == 3 {
            dmg = dmg * 3 / 2;
        }
    }
    if dmg == 0 {
        return false;
    }

    // `e` is the source, or the arrow's owner.
    let attacker = match &source {
        Source::Entity(e) => match e.downcast_ref::<Arrow>().and_then(|a| a.owner) {
            Some(owner) => level.entities.get(owner).map(Attacker::of),
            None => Some(Attacker::of(&**e)),
        },
        Source::Itself => None,
        Source::None => None,
    };
    if let Some(attacker) = attacker.filter(|a| a.kind.is_mob()) {
        player_send_wolves_against(p, level, &attacker, false);
    }
    p.award_stat(PlayerStat::DamageTaken, dmg);
    mob::mob_hurt(p, level, source.reborrow(), dmg)
}

/// What `sendWolvesAgainst` needs of the mob that attacked.
#[derive(Clone, Debug)]
pub struct Attacker {
    pub id: EntityId,
    pub kind: EntityKind,
    /// For a wolf: whether it is tame, and its owner's name.
    pub wolf: Option<(bool, String)>,
}

impl Attacker {
    pub fn of(e: &dyn Entity) -> Self {
        Attacker {
            id: e.base().id,
            kind: e.kind(),
            wolf: e.downcast_ref::<Wolf>().map(|w| (w.is_tame(), w.get_owner().to_owned())),
        }
    }
}

/// `sendWolvesAgainst(attacker, skipSitting)`: its tame wolves within 16 blocks that have no target go for the
/// attacker (not a creeper or a ghast, nor its own wolf, nor a player unless PvP is on).
pub fn player_send_wolves_against(p: &mut dyn Player, level: &mut Level, attacker: &Attacker, skip_sitting: bool) {
    if attacker.kind == EntityKind::Creeper || attacker.kind == EntityKind::Ghast {
        return;
    }
    if let Some((tame, owner)) = &attacker.wolf {
        if *tame && p.player().name == *owner {
            return;
        }
    }
    if attacker.kind.is_player() && !p.is_pvp_on() {
        return;
    }
    let b = p.base();
    let bb = Aabb::new(b.x, b.y, b.z, b.x + 1.0, b.y + 1.0, b.z + 1.0).grow(16.0, 4.0, 16.0);
    let name = p.player().name.clone();
    crate::level::with_entity_query(|wolves| {
        level.get_entities_of_class_into(crate::entity::EntityClass::Kind(EntityKind::Wolf), &bb, wolves);
        for &id in wolves.iter() {
            let Some(wolf) = level.entities.get_mut(id).and_then(|e| e.downcast_mut::<Wolf>()) else { continue };
            if wolf.is_tame()
                && wolf.get_attack_target().is_none()
                && name == wolf.get_owner()
                && (!skip_sitting || !wolf.is_sitting())
            {
                wolf.set_sitting(false);
                wolf.set_attack_target(Some(attacker.id));
            }
        }
    });
}

/// `Player.actuallyHurt`: armour takes its share, and the rest carries over in hundredths.
pub fn player_actually_hurt(p: &mut dyn Player, level: &mut Level, dmg: i32) {
    let absorb = 25 - p.player().inventory.get_armor_value();
    let v = dmg * absorb + p.player().dmg_spill;
    inventory_hurt_armor(p, dmg);
    let dmg = v / 25;
    p.player_mut().dmg_spill = v % 25;
    let _ = level;
    p.player_mut().health -= dmg;
}

/// `Inventory.hurtArmor(i)`: each armour piece wears by `i`, and a worn-out one breaks.
fn inventory_hurt_armor(p: &mut dyn Player, i: i32) {
    for j in 0..4 {
        let is_armor = p.player().inventory.armor[j]
            .as_ref()
            .and_then(|a| a.get_item())
            .is_some_and(|item| item.downcast_ref::<crate::item::armor::ArmorItem>().is_some());
        if !is_armor {
            continue;
        }
        let mut stack = p.player_mut().inventory.armor[j].take().expect("checked above");
        stack.hurt(i, Some(p.as_entity_mut()));
        // WP22: `snap(player)` counts the broken item.
        if stack.count != 0 {
            p.player_mut().inventory.armor[j] = Some(stack);
        }
    }
}

/// `Player.interact(entity)`: the entity's own interaction, or else the selected item's on a mob.
pub fn player_interact(p: &mut dyn Player, level: &mut Level, target: &mut dyn Entity) {
    if target.interact(level, p) {
        return;
    }
    if target.as_mob().is_none() {
        return;
    }
    let selected = p.player().inventory.selected;
    if !(0..9).contains(&selected) {
        return;
    }
    let Some(mut item) = p.player_mut().inventory.items[selected as usize].take() else { return };
    item.interact_enemy(target);
    // WP22: `snap(player)` when it is used up.
    if item.count > 0 {
        p.player_mut().inventory.items[selected as usize] = Some(item);
    }
}

/// `Player.attack(entity)`: hurts it with the selected item (one more when falling), and wears the item.
pub fn player_attack(p: &mut dyn Player, level: &mut Level, target: &mut dyn Entity) {
    let mut dmg = p.player().inventory.get_attack_damage(Some(&*target));
    if dmg <= 0 {
        return;
    }
    if p.base().yd < 0.0 {
        dmg += 1;
    }
    target.hurt(level, Source::Entity(p.as_entity_mut()), dmg);
    let selected = p.player().inventory.selected;
    if target.as_mob().is_some() && (0..9).contains(&selected) {
        if let Some(mut item) = p.player_mut().inventory.items[selected as usize].take() {
            item.hurt_enemy(target, p.as_entity_mut());
            // WP22: `snap(player)` when it breaks.
            if item.count > 0 {
                p.player_mut().inventory.items[selected as usize] = Some(item);
            }
        }
    }
    if target.as_mob().is_some() {
        if target.is_alive() {
            let attacker = Attacker::of(target);
            player_send_wolves_against(p, level, &attacker, true);
        }
        p.award_stat(PlayerStat::DamageDealt, dmg);
    }
}

/// `Player.remove`: the menus hear that it is gone, the inventory menu first. With no other menu open the inventory
/// menu hears it twice, as in Java (where `containerMenu` was then the inventory menu); the second time finds nothing
/// to throw out.
pub fn player_remove(p: &mut dyn Player, level: &mut Level) {
    p.base_mut().removed = true;
    if let Some(mut menu) = p.player_mut().inventory_menu.take() {
        menu.removed(p, level);
        p.player_mut().inventory_menu = Some(menu);
    }
    with_open_menu(p, level, |menu, p, level| menu.removed(p, level));
}

/// Acts on the open menu (`containerMenu`): the container menu if one is open, else the inventory menu. The menu is
/// taken out of the player for the call, so that it can act on the player; it goes back after, unless the call
/// opened another in its place.
pub fn with_open_menu<R>(
    p: &mut dyn Player,
    level: &mut Level,
    f: impl FnOnce(&mut AbstractContainerMenu, &mut dyn Player, &mut Level) -> R,
) -> Option<R> {
    if let Some(mut menu) = p.player_mut().container_menu.take() {
        let r = f(&mut menu, p, level);
        let pb = p.player_mut();
        if pb.container_menu.is_none() {
            pb.container_menu = Some(menu);
        }
        Some(r)
    } else {
        let mut menu = p.player_mut().inventory_menu.take()?;
        let r = f(&mut menu, p, level);
        p.player_mut().inventory_menu = Some(menu);
        Some(r)
    }
}

/// `startSleepInBed(x, y, z)`: lies down in the bed, or says why not.
pub fn player_start_sleep_in_bed(p: &mut dyn Player, level: &mut Level, x: i32, y: i32, z: i32) -> BedSleepingResult {
    if !level.is_online {
        if p.player().player_is_sleeping || !p.is_alive() {
            return BedSleepingResult::OtherProblem;
        }
        if level.dimension.foggy {
            return BedSleepingResult::NotPossibleHere;
        }
        if level.is_day() {
            return BedSleepingResult::NotPossibleNow;
        }
        let b = p.base();
        if (b.x - x as f64).abs() > 3.0 || (b.y - y as f64).abs() > 2.0 || (b.z - z as f64).abs() > 3.0 {
            return BedSleepingResult::TooFarAway;
        }
    }
    p.base_mut().set_size(0.2, 0.2);
    p.base_mut().height_offset = 0.2;
    if level.has_chunk_at(x, y, z) {
        let data = level.get_data(x, y, z);
        let direction = BedBlock::get_direction(data);
        let mut xo = 0.5f32;
        let mut zo = 0.5f32;
        match direction {
            0 => zo = 0.9,
            1 => xo = 0.1,
            2 => zo = 0.1,
            3 => xo = 0.9,
            _ => {}
        }
        p.player_mut().set_bed_offset(direction);
        p.base_mut().set_pos((x as f32 + xo) as f64, (y as f32 + 0.9375) as f64, (z as f32 + zo) as f64);
    } else {
        p.base_mut().set_pos((x as f32 + 0.5) as f64, (y as f32 + 0.9375) as f64, (z as f32 + 0.5) as f64);
    }
    let pb = p.player_mut();
    pb.player_is_sleeping = true;
    pb.sleep_counter = 0;
    pb.bed_position = Some(BlockPos::new(x, y, z));
    pb.mob.entity.xd = 0.0;
    pb.mob.entity.yd = 0.0;
    pb.mob.entity.zd = 0.0;
    if !level.is_online {
        level.update_sleeping_player_list(Some(p.as_entity()));
    }
    BedSleepingResult::Ok
}

/// `stopSleepInBed(forcefulWakeUp, updateLevelList, saveRespawnPoint)`: gets up beside the bed and frees it.
pub fn player_stop_sleep_in_bed(
    p: &mut dyn Player,
    level: &mut Level,
    forceful_wake_up: bool,
    update_level_list: bool,
    save_respawn_point: bool,
) {
    p.base_mut().set_size(0.6, 1.8);
    p.set_default_head_height();
    let bed_position = p.player().bed_position;
    if let Some(bed) = bed_position {
        if level.get_tile(bed.x, bed.y, bed.z) == tile::BED {
            BedBlock::set_occupied(level, bed.x, bed.y, bed.z, false);
            let stand_up = BedBlock::find_stand_up_position(level, bed.x, bed.y, bed.z, 0).unwrap_or(BlockPos::new(
                bed.x,
                bed.y + 1,
                bed.z,
            ));
            let height_offset = p.base().height_offset;
            p.base_mut().set_pos(
                (stand_up.x as f32 + 0.5) as f64,
                (stand_up.y as f32 + height_offset + 0.1) as f64,
                (stand_up.z as f32 + 0.5) as f64,
            );
        }
    }
    p.player_mut().player_is_sleeping = false;
    if !level.is_online && update_level_list {
        level.update_sleeping_player_list(Some(p.as_entity()));
    }
    p.player_mut().sleep_counter = if forceful_wake_up { 0 } else { 100 };
    if save_respawn_point {
        p.player_mut().set_respawn_position(bed_position);
    }
}

/// `checkBed`: its bed is still there.
fn check_bed(pb: &PlayerBase, level: &Level) -> bool {
    match pb.bed_position {
        Some(bed) => level.get_tile(bed.x, bed.y, bed.z) == tile::BED,
        // Java dereferenced a null bed here; a player sleeping has a bed.
        None => false,
    }
}

/// `Player.getBedRespawnPosition(level, pos)`: where to stand up beside the bed at `pos`, if it is still a bed. WP11:
/// the server makes the four chunks round it first (`chunkSource.create`).
pub fn get_bed_respawn_position(level: &Level, pos: BlockPos) -> Option<BlockPos> {
    if level.get_tile(pos.x, pos.y, pos.z) != tile::BED {
        return None;
    }
    BedBlock::find_stand_up_position(level, pos.x, pos.y, pos.z, 0)
}

/// `Player.jumpFromGround`.
pub fn player_jump_from_ground(p: &mut dyn Player, level: &mut Level) {
    let _ = level;
    p.base_mut().yd = 0.42f32 as f64;
    p.award_stat(PlayerStat::Jump, 1);
}

/// `Player.travel`: the mob's, and the distance counted.
pub fn player_travel(p: &mut dyn Player, level: &mut Level, xa: f32, ya: f32) {
    let (x0, y0, z0) = (p.base().x, p.base().y, p.base().z);
    mob::mob_travel(p, level, xa, ya);
    let b = p.base();
    let (xd, yd, zd) = (b.x - x0, b.y - y0, b.z - z0);
    count_movement(p, level, xd, yd, zd);
}

/// `countMovement`: the stats for diving, swimming, climbing, walking and flying, in centimetres.
fn count_movement(p: &mut dyn Player, level: &Level, xd: f64, yd: f64, zd: f64) {
    if p.base().riding.is_some() {
        return;
    }
    if entity_is_under_liquid(p.as_entity(), level, &material::WATER) {
        let round = pc_core::java::round_f32(mth::sqrt_f64(xd * xd + yd * yd + zd * zd) * 100.0);
        if round > 0 {
            p.award_stat(PlayerStat::DiveOneCm, round);
        }
    } else if p.base().is_was_in_water() {
        let round = pc_core::java::round_f32(mth::sqrt_f64(xd * xd + zd * zd) * 100.0);
        if round > 0 {
            p.award_stat(PlayerStat::SwimOneCm, round);
        }
    } else if p.on_ladder(level) {
        if yd > 0.0 {
            p.award_stat(PlayerStat::ClimbOneCm, pc_core::java::round_f64(yd * 100.0) as i32);
        }
    } else if p.base().on_ground {
        let round = pc_core::java::round_f32(mth::sqrt_f64(xd * xd + zd * zd) * 100.0);
        if round > 0 {
            p.award_stat(PlayerStat::WalkOneCm, round);
        }
    } else {
        let round = pc_core::java::round_f32(mth::sqrt_f64(xd * xd + zd * zd) * 100.0);
        if round > 25 {
            p.award_stat(PlayerStat::FlyOneCm, round);
        }
    }
}

/// `countRiding`: the stats for riding a minecart, a boat or a pig.
fn count_riding(p: &mut dyn Player, level: &Level, xd: f64, yd: f64, zd: f64) {
    let Some(vehicle) = p.base().riding else { return };
    let round = pc_core::java::round_f32(mth::sqrt_f64(xd * xd + yd * yd + zd * zd) * 100.0);
    if round <= 0 {
        return;
    }
    let kind = level.entities.get(vehicle).map(|v| v.kind());
    match kind {
        Some(EntityKind::Minecart) => {
            p.award_stat(PlayerStat::MinecartOneCm, round);
            let b = p.base();
            let here = BlockPos::new(mth::floor_f64(b.x), mth::floor_f64(b.y), mth::floor_f64(b.z));
            match p.player().minecart_start {
                None => p.player_mut().minecart_start = Some(here),
                Some(start) => {
                    if start.distance_to(here.x, here.y, here.z) >= 1000.0 {
                        p.award_stat(PlayerStat::OnARail, 1);
                    }
                }
            }
        }
        Some(EntityKind::Boat) => p.award_stat(PlayerStat::BoatOneCm, round),
        Some(EntityKind::Pig) => p.award_stat(PlayerStat::PigOneCm, round),
        _ => {}
    }
}

/// `Player.causeFallDamage`: counted, then the mob's.
pub fn player_cause_fall_damage(p: &mut dyn Player, level: &mut Level, distance: f32) {
    if distance >= 2.0 {
        p.award_stat(PlayerStat::FallOneCm, pc_core::java::round_f64(distance as f64 * 100.0) as i32);
    }
    mob::mob_cause_fall_damage(p, level, distance);
}

/// `Player.mobKilled`.
pub fn player_mob_killed(p: &mut dyn Player, level: &mut Level, victim: EntityKind) {
    let _ = level;
    if victim.is_monster() {
        p.award_stat(PlayerStat::KillEnemy, 1);
    }
}

/// `Player.handleInsidePortal`.
pub fn player_handle_inside_portal(p: &mut dyn Player, level: &mut Level) {
    let _ = level;
    let pb = p.player_mut();
    if pb.changing_dimension_delay > 0 {
        pb.changing_dimension_delay = 10;
    } else {
        pb.is_inside_portal = true;
    }
}

/// `getSelectedItem`, as a copy, for [`Mob::get_carried_item`].
pub fn player_get_selected_item(p: &dyn Player) -> Option<ItemStack> {
    p.player().get_selected_item().cloned()
}
