//! `client.gamemode.SurvivalMode`, the client's half. Its rules (what a block drops, whether the tool harvests it)
//! are the server's (`pc_server::ServerGameMode`, WP11); the client keeps what the player sees at once, which
//! [`super::MultiPlayerGameMode`] does with singleplayer's choices where the two differed.

use super::game_mode;
use crate::player::LocalPlayer;
use pc_world::level::Level;

/// `getPickRange`: survival's reach.
pub const PICK_RANGE: f32 = 4.0;

/// `initPlayer`: a new player faces north.
pub fn init_player(player: &mut LocalPlayer) {
    player.y_rot = -180.0;
}

/// `destroyBlock`'s client half: the block breaks, and the held tool wears for it. When it wears out it is gone from
/// the hand. (Singleplayer's survival mode also dropped the block's items here; the server does that.)
pub fn destroy_block(level: &mut Level, player: &mut LocalPlayer, x: i32, y: i32, z: i32) -> bool {
    let t = level.get_tile(x, y, z);
    let changed = game_mode::destroy_block(level, x, y, z);
    let selected = player.inventory.selected;
    if (0..9).contains(&selected) {
        let slot = selected as usize;
        if let Some(mut item) = player.inventory.items[slot].take() {
            item.mine_block(t, x, y, z, player);
            if item.count == 0 {
                // Java's `item.snap(player)` here did nothing; `hurt` counted the broken item.
                player.remove_selected_item();
            } else if player.inventory.items[slot].is_none() {
                player.inventory.items[slot] = Some(item);
            }
        }
    }
    changed
}
