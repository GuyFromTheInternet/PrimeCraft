//! One logged-in player's connection (b1.7.3: `PlayerPacketListener`). Until WP13 ports that, it answers the client's
//! keep-alives and notices when the player leaves; logging in is [`crate::net::PendingConnection`]'s.

use crate::net::LoggedIn;
use pc_core::EntityId;
use pc_core::pos::BlockPos;
use pc_protocol::{ClientboundPacket, LinkError, ServerLink, ServerboundPacket};

/// The most packets a session handles in one tick (b1.7.3's `Connection.tick`: 100, and one more by its `>=`).
pub const PACKETS_PER_TICK: usize = 101;

pub struct Session {
    link: ServerLink,
    username: String,
    entity: EntityId,
    gone: bool,
}

impl Session {
    /// Makes a player of a client that logged in, and welcomes it (b1.7.3's `acceptLogin`).
    pub fn join(logged_in: LoggedIn, entity: EntityId, seed: i64, level_time: i64) -> Self {
        let LoggedIn { link, username } = logged_in;
        tracing::info!("{username} joined as entity {}", entity.0);
        let mut session = Session { link, username, entity, gone: false };
        session.send(ClientboundPacket::Welcome {
            entity,
            seed,
            dimension: 0,
            level_time,
            spawn: BlockPos::new(0, 64, 0),
        });
        session
    }

    pub fn is_connected(&self) -> bool {
        !self.gone
    }

    /// True once the link is closed for good, its last packets written.
    pub fn is_closed(&self) -> bool {
        self.link.is_closed()
    }

    /// The player's entity.
    pub fn entity(&self) -> EntityId {
        self.entity
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    /// Reads what arrived since the last tick, up to [`PACKETS_PER_TICK`].
    pub fn handle_packets(&mut self) {
        for _ in 0..PACKETS_PER_TICK {
            let packet = match self.link.try_recv() {
                Ok(Some(packet)) => packet,
                Ok(None) => return,
                Err(LinkError::Closed) => {
                    let reason = self.link.close_reason().unwrap_or_default();
                    self.leave(&reason);
                    return;
                }
            };
            match packet {
                ServerboundPacket::Disconnect { reason } => {
                    self.leave(&reason);
                    return;
                }
                ServerboundPacket::KeepAlive { .. } => {}
                // The rest is the player's, which WP13 ports.
                // WP11: the server's player implements `Player::award_stat` by sending `IncreaseStat { stat, amount }`
                // for what `pc_world::stats::increase_stat_for(stat, count)` gives, and its `die` awards
                // `PlayerStat::Deaths` as singleplayer's `Player.die` did (b1.7.3's `ServerPlayer.die` skipped it, so
                // multiplayer never counted deaths). docs/reports/WP22.md.
                other => tracing::trace!("{} sent {}", self.username, pc_protocol::PacketInfo::name(&other)),
            }
        }
    }

    pub fn send(&mut self, packet: ClientboundPacket) {
        if self.link.send(packet).is_err() {
            let reason = self.link.close_reason().unwrap_or_default();
            self.leave(&reason);
        }
    }

    pub fn keep_alive(&mut self, id: i64) {
        self.send(ClientboundPacket::KeepAlive { id });
    }

    /// Writes what this tick queued (TCP).
    pub fn flush(&self) {
        self.link.flush();
    }

    /// Tells the player why, and hangs up once that is sent.
    pub fn disconnect(&mut self, reason: &str) {
        if !self.gone {
            let _ = self.link.send(ClientboundPacket::Disconnect { reason: reason.to_owned() });
            self.link.close_after_flush();
        }
        self.leave(reason);
    }

    fn leave(&mut self, reason: &str) {
        if !self.gone {
            tracing::info!("{} lost connection: {reason}", self.username);
            self.gone = true;
        }
    }
}
