//! What PrimeCraft's effects screen does to the world, done by singleplayer's server (Java: `EffectsScreen.apply`,
//! `setDayTime`, `setWeather`, `ground` and `give`, which changed the single-player level and player directly).
//!
//! The screen is the client's ([`pc_protocol::packet::Effect`] lists what crosses); its mist, aurora, rainbow,
//! shooting stars and particles never leave the client. b1.7.3's effects screen opened only offline, so a dedicated
//! server ignores these packets.

use crate::server::time_packet;
use crate::server_level::ServerLevel;
use crate::server_player::ServerPlayer;
use pc_core::{JavaRandom, mth};
use pc_protocol::packet::Effect;
use pc_world::entity::Entity;
use pc_world::entity::item::{ItemEntity, Minecart, PrimedTnt};
use pc_world::entity::lightning::Lightning;
use pc_world::entity::mob::mob_get_view_vector;
use pc_world::entity::monster::{Creeper, Zombie};
use pc_world::entity::player::player::player_drop;
use pc_world::entity::projectile::Fireball;
use pc_world::ids::block;
use pc_world::item::ItemStack;
use pc_world::level::Level;
use pc_world::level::level_source::LevelSource;

/// `EffectsScreen.FAST`: the clock's speed with fast time on.
const FAST: i32 = 20;

/// `apply(effect)`. `random` is the screen's own `new Random()`.
pub fn apply(effect: Effect, player: &mut ServerPlayer, sl: &mut ServerLevel, random: &mut JavaRandom) {
    // Where things are put down: ahead of the player, along the ground.
    let yaw = player.y_rot * std::f32::consts::PI / 180.0;
    let ax = -mth::sin(yaw) as f64;
    let az = mth::cos(yaw) as f64;
    let (px, py, pz) = (player.x, player.y, player.z);
    let level = &mut sl.level;
    match effect {
        Effect::Sunrise => set_day_time(sl, 23000),
        Effect::Noon => set_day_time(sl, 6000),
        Effect::Sunset => set_day_time(sl, 12000),
        Effect::Midnight => set_day_time(sl, 18000),
        Effect::Moon => {
            // The same time of day a day on, with the moon a phase on.
            let time = level.get_time() + 24000;
            level.set_time(time);
        }
        Effect::FastTime => level.day_time_speed = if level.day_time_speed > 1 { 1 } else { FAST },
        Effect::HoldTime => {
            if level.fixed_day_time >= 0 {
                // Let go, the clock goes on from the time shown.
                let now = level.get_time();
                let time = now - now % 24000 + level.fixed_day_time;
                level.set_time(if time < now { time + 24000 } else { time });
                level.fixed_day_time = -1;
            } else {
                level.fixed_day_time = level.get_time() % 24000;
            }
            sl.update_sky_darken();
        }
        Effect::Clear => set_weather(level, false, false, random),
        Effect::Rain => set_weather(level, true, false, random),
        Effect::Thunder => set_weather(level, true, true, random),
        Effect::Lightning => {
            let x = mth::floor_f64(px + ax * 12.0);
            let z = mth::floor_f64(pz + az * 12.0);
            let y = level.get_top_solid_block(x, z) as f64;
            let bolt = Lightning::new(level, x as f64 + 0.5, y, z as f64 + 0.5);
            sl.add_level_entity(Box::new(bolt));
        }
        Effect::Tnt => {
            let (x, z) = (px + ax * 5.0, pz + az * 5.0);
            let y = ground(level, player, x, z);
            let tnt = PrimedTnt::new(level, x, y, z);
            level.add_entity(Box::new(tnt));
        }
        Effect::Fireball => {
            let look = mob_get_view_vector(player, 1.0);
            let (x, y, z) = (px + look.x * 2.0, py + look.y * 2.0, pz + look.z * 2.0);
            let fireball = Fireball::new_at(level, x, y, z, look.x, look.y, look.z);
            level.add_entity(Box::new(fireball));
        }
        Effect::BurningZombie => {
            let (x, z) = (px + ax * 5.0, pz + az * 5.0);
            let mut zombie = Zombie::new(level);
            let y = ground(level, player, x, z);
            zombie.base_mut().move_to(x, y, z, player.y_rot + 180.0, 0.0);
            zombie.base_mut().on_fire = 600;
            level.add_entity(Box::new(zombie));
        }
        Effect::Creeper => {
            let (x, z) = (px + ax * 7.0, pz + az * 7.0);
            let mut creeper = Creeper::new(level);
            let y = ground(level, player, x, z);
            creeper.base_mut().move_to(x, y, z, player.y_rot + 180.0, 0.0);
            level.add_entity(Box::new(creeper));
        }
        Effect::Minecart => {
            let (x, z) = (px + ax * 4.0, pz + az * 4.0);
            let y = ground(level, player, x, z);
            let mut cart = Minecart::new(level, x, y, z, 2);
            cart.fuel = 3600;
            level.add_entity(Box::new(cart));
        }
        Effect::Torch => {
            let (x, z) = (px + ax * 3.0, pz + az * 3.0);
            let y = ground(level, player, x, z) + 0.5;
            let mut torch = ItemEntity::new(level, x, y, z, ItemStack::new(block::TORCH, 1, 0));
            torch.throw_time = 40;
            level.add_entity(Box::new(torch));
        }
        Effect::ClearInventory => {
            player.inventory.items.iter_mut().for_each(|s| *s = None);
            player.inventory.armor.iter_mut().for_each(|s| *s = None);
            player.broadcast_menu_changes(&mut sl.level);
        }
    }
    if matches!(
        effect,
        Effect::Sunrise
            | Effect::Noon
            | Effect::Sunset
            | Effect::Midnight
            | Effect::Moon
            | Effect::FastTime
            | Effect::HoldTime
    ) {
        // The client's clock, which Java's screen set as it set the level's.
        player.send(time_packet(&sl.level));
    }
}

/// `setDayTime(level, timeOfDay)`: the clock on to the next time it is this time of day, or the held time moved there.
fn set_day_time(sl: &mut ServerLevel, time_of_day: i64) {
    let level = &mut sl.level;
    if level.fixed_day_time >= 0 {
        level.fixed_day_time = time_of_day;
    } else {
        let now = level.get_time();
        let time = now - now % 24000 + time_of_day;
        level.set_time(if time < now { time + 24000 } else { time });
    }
    sl.update_sky_darken();
}

/// `setWeather(level, rain, thunder)`: for some ten to twenty minutes; it comes in and goes out as it does by itself.
fn set_weather(level: &mut Level, rain: bool, thunder: bool, random: &mut JavaRandom) {
    let data = &mut level.info;
    data.raining = rain;
    data.thundering = thunder;
    data.rain_time = 12000 + random.next_int_bounded(12000);
    data.thunder_time = 12000 + random.next_int_bounded(12000);
}

/// `ground(level, x, z)`: the first block down from a little over the player's feet.
fn ground(level: &Level, player: &ServerPlayer, x: f64, z: f64) -> f64 {
    let bx = mth::floor_f64(x);
    let bz = mth::floor_f64(z);
    let mut y = mth::floor_f64(player.bb.y0) + 3;
    let mut i = 0;
    while i < 16 && y > 1 && !level.is_solid_tile(bx, y - 1, bz) {
        y -= 1;
        i += 1;
    }
    y as f64
}

/// `give(kind, one)`: the stack the client chose into the inventory, and what does not fit dropped.
pub fn give(mut stack: ItemStack, player: &mut ServerPlayer, sl: &mut ServerLevel) {
    player.inventory.add(&mut stack);
    if stack.count > 0 {
        player_drop(player, &mut sl.level, Some(stack), false);
    }
    player.broadcast_menu_changes(&mut sl.level);
}

/// Java's `new Random()`: a seed no one chose.
pub fn new_random() -> JavaRandom {
    use std::sync::atomic::{AtomicI64, Ordering};
    static UNIQUIFIER: AtomicI64 = AtomicI64::new(8682522807148012);
    let unique = UNIQUIFIER
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |u| Some(u.wrapping_mul(1181783497276652981)))
        .unwrap_or(0)
        .wrapping_mul(1181783497276652981);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64);
    JavaRandom::new(unique ^ nanos)
}
