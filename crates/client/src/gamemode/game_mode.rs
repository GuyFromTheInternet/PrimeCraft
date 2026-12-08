//! `client.gamemode.GameMode`, the client's half: what the client does at once when the player breaks a block, uses an
//! item or hits an entity, before the server's answer. The server's half (who may, what drops) is
//! `pc_server::ServerGameMode` (WP11).

use crate::player::LocalPlayer;
use pc_core::EntityId;
use pc_world::block::blocks;
use pc_world::entity::player::player::{player_attack, player_interact};
use pc_world::ids::block as tile;
use pc_world::level::Level;

/// `getPickRange`: how far the player reaches.
pub const PICK_RANGE: f32 = 5.0;

/// `extinguishFire(player, x, y, z, face)` (b1.7.3's `Level`): fire on that face of the block goes out, with a fizz.
pub fn extinguish_fire(level: &mut Level, player: Option<EntityId>, mut x: i32, mut y: i32, mut z: i32, face: i32) {
    match face {
        0 => y -= 1,
        1 => y += 1,
        2 => z -= 1,
        3 => z += 1,
        4 => x -= 1,
        5 => x += 1,
        _ => {}
    }
    if level.get_tile(x, y, z) == tile::FIRE {
        level.level_event(player, 1004, x, y, z, 0);
        level.set_tile(x, y, z, 0);
    }
}

/// `destroyBlock(x, y, z, face)`: the block breaks (its particles and sound, as level event 2001) and becomes air;
/// the block hears it went. Returns whether it changed.
pub fn destroy_block(level: &mut Level, x: i32, y: i32, z: i32) -> bool {
    let old = level.get_tile(x, y, z);
    level.level_event(None, 2001, x, y, z, old + level.get_data(x, y, z) * 256);
    let data = level.get_data(x, y, z);
    let changed = level.set_tile(x, y, z, 0);
    if changed && let Some(block) = blocks().get(old) {
        block.destroy(level, x, y, z, data);
    }
    changed
}

/// `useItem(player, level, item)`: the held item used in the air. True if it gave a stack in its place or its count
/// changed. Java asked whether `use` returned another object; a stack is a value here, so another stack is one that
/// differs in item, count or damage, which every b1.7.3 item that replaced itself did.
pub fn use_item(player: &mut LocalPlayer, level: &mut Level) -> bool {
    let selected = player.inventory.selected;
    if !(0..9).contains(&selected) {
        return false;
    }
    let slot = selected as usize;
    let Some(item) = player.inventory.items[slot].take() else { return false };
    let before = (item.id, item.count, item.get_aux_value());
    let after = item.use_(level, player);
    if (after.id, after.count, after.get_aux_value()) != before {
        player.inventory.items[slot] = (after.count != 0).then_some(after);
        true
    } else {
        player.inventory.items[slot] = Some(after);
        false
    }
}

/// `useItemOn(player, level, item, x, y, z, face)`: the block's own use (a door, a chest), else the held item used
/// on the block's face. The stack stays in its slot even when used up: the caller empties it, as `handleMouseClick`
/// did.
pub fn use_item_on(player: &mut LocalPlayer, level: &mut Level, x: i32, y: i32, z: i32, face: i32) -> bool {
    let t = level.get_tile(x, y, z);
    if t > 0 && blocks().get(t).is_some_and(|b| b.use_(level, x, y, z, player)) {
        return true;
    }
    let selected = player.inventory.selected;
    if !(0..9).contains(&selected) {
        return false;
    }
    let slot = selected as usize;
    let Some(mut item) = player.inventory.items[slot].take() else { return false };
    let used = item.use_on(player, level, x, y, z, face);
    if player.inventory.items[slot].is_none() {
        player.inventory.items[slot] = Some(item);
    }
    used
}

/// `attack(player, entity)`.
pub fn attack(player: &mut LocalPlayer, level: &mut Level, target: EntityId) {
    level.with_entity(target, |e, level| player_attack(player, level, e));
}

/// `interact(player, entity)`.
pub fn interact(player: &mut LocalPlayer, level: &mut Level, target: EntityId) {
    level.with_entity(target, |e, level| player_interact(player, level, e));
}
