//! Who gave a command, and where its answers go (Java: `net.minecraft.server.CommandIssuer`, which
//! `MinecraftServer` and `PlayerPacketListener` implemented).

use crate::hub::Hub;
use pc_core::EntityId;
use pc_protocol::ClientboundPacket;

/// See the module docs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandIssuer {
    /// The server's console: answers go to the log.
    Console,
    /// An operator, by its player's id and name: answers go to its chat, grey.
    Player { id: EntityId, name: String },
}

impl CommandIssuer {
    /// `getName()`.
    pub fn name(&self) -> &str {
        match self {
            CommandIssuer::Console => "CONSOLE",
            CommandIssuer::Player { name, .. } => name,
        }
    }

    /// `sendMessage(message)`: the console logs it; a player's client is sent it in grey, if the player is still on.
    pub fn send_message(&self, hub: &Hub, message: &str) {
        match self {
            CommandIssuer::Console => tracing::info!("{message}"),
            CommandIssuer::Player { id, .. } => {
                hub.send_to_player(*id, ClientboundPacket::Chat { message: format!("§7{message}") });
            }
        }
    }
}
