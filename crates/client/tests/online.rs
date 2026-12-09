//! When the client counts as online: b1.7.3's `Minecraft.isOnline`, which opened the chat with T only on another
//! server. In a file of its own, as the parity tests share exact runs' `Math.random` within their process.

use pc_client::game::play::{NoFrame, Play};
use pc_client::user::User;
use pc_core::EntityId;
use pc_core::pos::BlockPos;
use pc_protocol::{ClientboundPacket, ServerLink, memory_pair};
use std::sync::Arc;

/// `isOnline` was b1.7.3's `level.isClientSide`: true on another server only. Singleplayer's level, here the
/// integrated server's, is the player's own, so T opens no chat there (`Minecraft.java`, the chat key).
#[test]
fn only_another_servers_level_is_online() {
    for singleplayer in [true, false] {
        let (client, server): (_, ServerLink) = memory_pair();
        let mut play = Play::new(User::new("tester"), singleplayer);
        play.connect(Arc::new(client));
        assert!(!play.is_online(), "no level yet");
        let spawn = BlockPos::new(0, 64, 0);
        let welcome = ClientboundPacket::Welcome { entity: EntityId(1), seed: 0, dimension: 0, level_time: 0, spawn };
        server.send(welcome).unwrap();
        play.tick(None, &mut NoFrame);
        assert!(play.level.is_some(), "the welcome opens the level");
        assert_eq!(play.is_online(), !singleplayer, "singleplayer: {singleplayer}");
    }
}
