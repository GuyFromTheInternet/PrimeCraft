//! The server's half of breaking blocks and using items (Java: `server.ServerGameMode`).
//!
//! The client says when it starts and stops digging; the server times it. A block breaks when the client stops after
//! at least 70 % of the time the block takes (b1.7.3's allowance for lag), or later on its own, once the whole time has
//! passed (`finishing`). Breaking sends level event 2001 to the players near (not the one who broke it, whose client
//! drew it already), drops what the block drops if the held tool may take it, and tells the breaker's client the
//! block now there.
//!
//! The integrated server uses this too: the single-player game timed digging on the client (`SurvivalMode`), but the
//! client here is b1.7.3's multiplayer client, which sends the start and the stop.

use crate::player_view_map::tile_update;
use crate::server_player::ServerPlayer;
use pc_world::block::blocks;
use pc_world::entity::Entity;
use pc_world::entity::player::player::player_can_destroy;
use pc_world::ids::block as tile;
use pc_world::item::ItemStack;
use pc_world::level::Level;

/// See the module docs.
#[derive(Debug, Default, Clone)]
pub struct ServerGameMode {
    destroy_progress: f32,
    destroy_start: i32,
    x_destroy_block: i32,
    y_destroy_block: i32,
    z_destroy_block: i32,
    tick_count: i32,
    finishing: bool,
    x_finish: i32,
    y_finish: i32,
    z_finish: i32,
    finish_start: i32,
}

impl ServerGameMode {
    pub fn new() -> Self {
        Self::default()
    }

    /// `tick()`: a block left `finishing` breaks once its whole time has passed.
    pub fn tick(&mut self, player: &mut ServerPlayer, level: &mut Level) {
        self.tick_count += 1;
        if self.finishing {
            let ticks_spent = self.tick_count - self.finish_start;
            let t = level.get_tile(self.x_finish, self.y_finish, self.z_finish);
            if t != 0 {
                let progress = blocks().block(t).get_destroy_progress(level, player) * (ticks_spent + 1) as f32;
                if progress >= 1.0 {
                    self.finishing = false;
                    self.destroy_block(player, level, self.x_finish, self.y_finish, self.z_finish);
                }
            } else {
                self.finishing = false;
            }
        }
    }

    /// `startDestroyBlock(x, y, z, face)`: puts out fire on that face, hits the block, and breaks it at once if one
    /// hit is enough.
    pub fn start_destroy_block(
        &mut self,
        player: &mut ServerPlayer,
        level: &mut Level,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
    ) {
        extinguish_fire(level, None, x, y, z, face);
        self.destroy_start = self.tick_count;
        let t = level.get_tile(x, y, z);
        if t > 0 {
            blocks().block(t).attack(level, x, y, z, player);
        }
        if t > 0 && blocks().block(t).get_destroy_progress(level, player) >= 1.0 {
            self.destroy_block(player, level, x, y, z);
        } else {
            self.x_destroy_block = x;
            self.y_destroy_block = y;
            self.z_destroy_block = z;
        }
    }

    /// `stopDestroyBlock(x, y, z)`.
    pub fn stop_destroy_block(&mut self, player: &mut ServerPlayer, level: &mut Level, x: i32, y: i32, z: i32) {
        if x == self.x_destroy_block && y == self.y_destroy_block && z == self.z_destroy_block {
            let ticks_spent = self.tick_count - self.destroy_start;
            let t = level.get_tile(x, y, z);
            if t != 0 {
                let progress = blocks().block(t).get_destroy_progress(level, player) * (ticks_spent + 1) as f32;
                if progress >= 0.7 {
                    self.destroy_block(player, level, x, y, z);
                } else if !self.finishing {
                    self.finishing = true;
                    self.x_finish = x;
                    self.y_finish = y;
                    self.z_finish = z;
                    self.finish_start = self.destroy_start;
                }
            }
        }
        self.destroy_progress = 0.0;
    }

    /// `removeTile(x, y, z)`: air in its place, and the block told.
    pub fn remove_tile(&mut self, level: &mut Level, x: i32, y: i32, z: i32) -> bool {
        let t = level.get_tile(x, y, z);
        let data = level.get_data(x, y, z);
        let changed = level.set_tile(x, y, z, 0);
        if changed && let Some(block) = blocks().get(t) {
            block.destroy(level, x, y, z, data);
        }
        changed
    }

    /// `destroyBlock(x, y, z)`.
    pub fn destroy_block(&mut self, player: &mut ServerPlayer, level: &mut Level, x: i32, y: i32, z: i32) -> bool {
        let t = level.get_tile(x, y, z);
        let data = level.get_data(x, y, z);
        let id = player.base().id;
        level.level_event(Some(id), 2001, x, y, z, t + level.get_data(x, y, z) * 256);
        let changed = self.remove_tile(level, x, y, z);
        let slot = player.player.inventory.selected;
        if (0..9).contains(&slot)
            && let Some(mut item) = player.player.inventory.items[slot as usize].take()
        {
            item.mine_block(t, x, y, z, player);
            let slot = slot as usize;
            if item.count == 0 {
                // `snap(player)` did nothing; the stack goes.
                player.player.inventory.items[slot] = None;
            } else if player.player.inventory.items[slot].is_none() {
                player.player.inventory.items[slot] = Some(item);
            }
        }
        if changed && player_can_destroy(player, t) {
            if let Some(block) = blocks().get(t) {
                block.player_destroy(level, player, x, y, z, data);
            }
            player.send(tile_update(level, x, y, z));
        }
        changed
    }

    /// `useItem(player, level, item)`: the held item used in the air; true if the stack changed. A stack is a value
    /// here, so "another stack" is one that differs in item, count or damage.
    pub fn use_item(&mut self, player: &mut ServerPlayer, level: &mut Level) -> bool {
        let slot = player.player.inventory.selected;
        if !(0..9).contains(&slot) {
            return false;
        }
        let slot = slot as usize;
        let Some(item) = player.player.inventory.items[slot].take() else { return false };
        let before = (item.id, item.count, item.get_aux_value());
        let after = item.use_(level, player);
        if (after.id, after.count, after.get_aux_value()) != before {
            player.player.inventory.items[slot] = (after.count != 0).then_some(after);
            true
        } else {
            if player.player.inventory.items[slot].is_none() {
                player.player.inventory.items[slot] = Some(after);
            }
            false
        }
    }

    /// `useItemOn(player, level, item, x, y, z, face)`: the block's own use (a door, a chest), else the held item on
    /// the block's face. A used-up stack stays in its slot, at 0, for the caller to clear.
    pub fn use_item_on(
        &mut self,
        player: &mut ServerPlayer,
        level: &mut Level,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
    ) -> bool {
        let t = level.get_tile(x, y, z);
        if t > 0 && blocks().block(t).use_(level, x, y, z, player) {
            return true;
        }
        let slot = player.player.inventory.selected;
        if !(0..9).contains(&slot) {
            return false;
        }
        let slot = slot as usize;
        let Some(mut item) = player.player.inventory.items[slot].take() else { return false };
        let used = item.use_on(player, level, x, y, z, face);
        if player.player.inventory.items[slot].is_none() {
            player.player.inventory.items[slot] = Some(item);
        }
        used
    }
}

/// The stack in the selected slot, cloned.
pub fn selected(player: &ServerPlayer) -> Option<ItemStack> {
    player.player.inventory.get_selected().cloned()
}

/// `extinguishFire(player, x, y, z, face)` (b1.7.3's `Level`): fire on that face of the block goes out, with a fizz.
pub fn extinguish_fire(
    level: &mut Level,
    player: Option<pc_core::EntityId>,
    mut x: i32,
    mut y: i32,
    mut z: i32,
    face: i32,
) {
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
