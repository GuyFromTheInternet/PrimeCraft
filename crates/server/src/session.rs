//! One player's connection to the server (b1.7.3: `PendingConnection` until login, then `PlayerPacketListener`).

use pc_core::EntityId;
use pc_core::pos::BlockPos;
use pc_protocol::{ClientboundPacket, LinkError, PROTOCOL_VERSION, ServerLink, ServerboundPacket};

enum State {
    /// Connected, not yet said hello.
    Pending,
    Playing {
        username: String,
        entity: EntityId,
    },
    Gone,
}

pub struct Session {
    link: ServerLink,
    state: State,
}

impl Session {
    pub fn new(link: ServerLink) -> Self {
        Self { link, state: State::Pending }
    }

    pub fn is_connected(&self) -> bool {
        !matches!(self.state, State::Gone)
    }

    pub fn is_playing(&self) -> bool {
        matches!(self.state, State::Playing { .. })
    }

    /// The player's entity, once they are in.
    pub fn entity(&self) -> Option<EntityId> {
        match self.state {
            State::Playing { entity, .. } => Some(entity),
            _ => None,
        }
    }

    /// Reads every packet that arrived since the last tick.
    pub fn handle_packets(&mut self, next_entity_id: &mut i32, level_time: i64) {
        loop {
            let packet = match self.link.try_recv() {
                Ok(Some(packet)) => packet,
                Ok(None) => return,
                Err(LinkError::Closed) => {
                    self.leave("connection closed");
                    return;
                }
            };
            match (&self.state, packet) {
                (State::Pending, ServerboundPacket::Hello { protocol, username }) => {
                    if protocol != PROTOCOL_VERSION {
                        let side = if protocol < PROTOCOL_VERSION { "client" } else { "server" };
                        self.disconnect(&format!("Outdated {side}!"));
                        return;
                    }
                    let entity = EntityId(*next_entity_id);
                    *next_entity_id += 1;
                    tracing::info!("{username} joined as entity {}", entity.0);
                    self.send(ClientboundPacket::Welcome { entity, level_time, spawn: BlockPos::new(0, 64, 0) });
                    self.state = State::Playing { username, entity };
                }
                (_, ServerboundPacket::Disconnect { reason }) => {
                    self.leave(&reason);
                    return;
                }
                (State::Playing { .. }, ServerboundPacket::KeepAlive { .. }) => {}
                (_, packet) => {
                    tracing::warn!("unexpected packet {packet:?}; disconnecting");
                    self.disconnect("Protocol error");
                    return;
                }
            }
        }
    }

    pub fn send(&mut self, packet: ClientboundPacket) {
        if self.link.send(packet).is_err() {
            self.leave("connection closed");
        }
    }

    pub fn keep_alive(&mut self, id: i64) {
        self.send(ClientboundPacket::KeepAlive { id });
    }

    /// Tells the player why, and closes the session.
    pub fn disconnect(&mut self, reason: &str) {
        if self.is_connected() {
            let _ = self.link.send(ClientboundPacket::Disconnect { reason: reason.to_owned() });
        }
        self.leave(reason);
    }

    fn leave(&mut self, reason: &str) {
        if let State::Playing { username, .. } = &self.state {
            tracing::info!("{username} left: {reason}");
        }
        self.state = State::Gone;
    }
}
