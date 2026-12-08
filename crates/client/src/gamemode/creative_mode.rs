//! `client.gamemode.CreativeMode`, the client's half: b1.7.3's developer mode. Blocks break at a click
//! (`instaBuild`), the hotbar is filled with building blocks, and the player cannot be hurt (the server's half).

use crate::player::LocalPlayer;
use crate::user::ALLOWED_TILES;
use pc_world::item::ItemStack;

/// `adjustPlayer`: every empty hotbar slot gets the next of [`ALLOWED_TILES`]; full ones are cut to one.
pub fn adjust_player(player: &mut LocalPlayer) {
    for (i, &tile) in ALLOWED_TILES.iter().enumerate().take(9) {
        match &mut player.inventory.items[i] {
            None => player.inventory.items[i] = Some(ItemStack::new(tile, 1, 0)),
            Some(item) => item.count = 1,
        }
    }
}
