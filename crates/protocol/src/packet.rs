//! The packets. Each names the b1.7.3 packet it stands for, where there is one.
//!
//! This is the shell's first handful: enough to join, keep the link alive, follow the clock and leave. The rest
//! (chunks, blocks, entities, inventories...) are designed in their work package from b1.7.3's 53 packet classes.

use pc_core::EntityId;
use pc_core::pos::BlockPos;

/// Server to client.
#[derive(Clone, Debug, PartialEq)]
pub enum ClientboundPacket {
    /// The answer to [`ServerboundPacket::Hello`]: the player is in. (b1.7.3: `LoginPacket`, server to client.)
    Welcome { entity: EntityId, level_time: i64, spawn: BlockPos },
    /// Answer with the same id. (b1.7.3: `KeepAlivePacket`.)
    KeepAlive { id: i64 },
    /// The level's clock, sent every second; the client counts ticks in between. (b1.7.3: `SetTimePacket`.)
    SetTime { time: i64 },
    /// The server is closing the link, and why. (b1.7.3: `DisconnectPacket`.)
    Disconnect { reason: String },
}

/// Client to server.
#[derive(Clone, Debug, PartialEq)]
pub enum ServerboundPacket {
    /// The first packet: who is joining, speaking which protocol. (b1.7.3: `PreLoginPacket` and `LoginPacket`.)
    Hello { protocol: i32, username: String },
    /// The answer to [`ClientboundPacket::KeepAlive`].
    KeepAlive { id: i64 },
    /// The player is leaving. (b1.7.3: `DisconnectPacket`.)
    Disconnect { reason: String },
}
