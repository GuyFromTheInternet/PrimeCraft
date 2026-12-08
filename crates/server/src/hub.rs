//! What the server's players and their connections share with the levels (Java: the parts of `ServerPlayers`,
//! `PlayerViewMap` and `EntityViewMap` that code inside a level reached through `MinecraftServer`).
//!
//! In b1.7.3 a block change, an entity added or a level event inside a level's tick reached the players at once,
//! through the server object every part of the game held. Here the levels own their entities and run on the server's
//! thread; the [`Hub`] is what they reach instead, behind one lock ([`HubRef`]):
//! - the players in join order, each with its link and what its client has been sent;
//! - the view maps ([`PlayerViewMap`]), which chunks each player sees;
//! - the entity trackers ([`EntityViewMap`]), which entities each player sees.
//!
//! The level's listener ([`crate::server_level_listener::ServerLevelListener`]) and the server's players lock it for
//! a moment to send. Nothing that holds the lock calls into a level's listeners, so the lock is never taken twice.

use crate::player_view_map::PlayerViewMap;
use crate::tracker::EntityViewMap;
use parking_lot::Mutex;
use pc_core::EntityId;
use pc_core::pos::ChunkPos;
use pc_protocol::{ClientboundPacket, ServerLink};
use std::collections::HashSet;
use std::sync::Arc;

/// The hub, shared by the server, its levels' listeners and its players.
pub type HubRef = Arc<Mutex<Hub>>;

/// Index of a dimension's view map and tracker: 0 the overworld (and the sky), 1 the Nether.
pub fn dim_index(dimension: i32) -> usize {
    if dimension == -1 { 1 } else { 0 }
}

/// A player as the hub sees it: its link and what its client knows.
pub struct HubPlayer {
    pub id: EntityId,
    pub name: String,
    pub dimension: i32,
    pub link: Arc<ServerLink>,
    /// Where the player is, as of its last move or tick.
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// `xView`, `zView`: where the view map last placed the player.
    pub x_view: f64,
    pub z_view: f64,
    /// `unsentChunks`: chunks to send, first first.
    pub unsent_chunks: Vec<ChunkPos>,
    /// `visibleChunks`: every chunk this player was told to make room for. b1.7.3 never took one out.
    pub visible_chunks: HashSet<ChunkPos>,
    /// Whether the player is an operator.
    pub op: bool,
}

impl HubPlayer {
    pub fn send(&self, packet: ClientboundPacket) {
        let _ = self.link.send(packet);
    }
}

/// See the module docs.
pub struct Hub {
    /// `ServerPlayers.players`, in the order they joined.
    pub players: Vec<HubPlayer>,
    pub view_maps: [PlayerViewMap; 2],
    pub trackers: [EntityViewMap; 2],
}

impl Hub {
    /// A hub whose view maps see `view_radius` chunks round each player.
    pub fn new(view_radius: i32) -> Self {
        let view_maps = [PlayerViewMap::new(0, view_radius), PlayerViewMap::new(-1, view_radius)];
        let max_range = view_maps[0].get_view_range();
        Hub {
            players: Vec::new(),
            view_maps,
            trackers: [EntityViewMap::new(0, max_range), EntityViewMap::new(-1, max_range)],
        }
    }

    pub fn shared(self) -> HubRef {
        Arc::new(Mutex::new(self))
    }

    pub fn player(&self, id: EntityId) -> Option<&HubPlayer> {
        self.players.iter().find(|p| p.id == id)
    }

    pub fn player_mut(&mut self, id: EntityId) -> Option<&mut HubPlayer> {
        self.players.iter_mut().find(|p| p.id == id)
    }

    pub fn player_index(&self, id: EntityId) -> Option<usize> {
        self.players.iter().position(|p| p.id == id)
    }

    /// The players in a dimension, in the order they joined (the level's `players` for the tracker).
    pub fn player_ids_in(&self, dimension: i32) -> Vec<EntityId> {
        self.players.iter().filter(|p| p.dimension == dimension).map(|p| p.id).collect()
    }

    /// `sendToAll(packet)`.
    pub fn send_to_all(&self, packet: ClientboundPacket) {
        for p in &self.players {
            p.send(packet.clone());
        }
    }

    /// `sendToAll(packet, dimension)`.
    pub fn send_to_all_in(&self, dimension: i32, packet: ClientboundPacket) {
        for p in self.players.iter().filter(|p| p.dimension == dimension) {
            p.send(packet.clone());
        }
    }

    /// `sendToNearby(except, x, y, z, range, dimension, packet)`: every player in the dimension closer than `range`,
    /// but `except`.
    pub fn send_to_nearby(
        &self,
        except: Option<EntityId>,
        x: f64,
        y: f64,
        z: f64,
        range: f64,
        dimension: i32,
        packet: ClientboundPacket,
    ) {
        for p in &self.players {
            if Some(p.id) != except && p.dimension == dimension {
                let (xd, yd, zd) = (x - p.x, y - p.y, z - p.z);
                if xd * xd + yd * yd + zd * zd < range * range {
                    p.send(packet.clone());
                }
            }
        }
    }

    /// `sendTo(name, packet)`: false if no such player is on.
    pub fn send_to(&self, name: &str, packet: ClientboundPacket) -> bool {
        match self.players.iter().find(|p| p.name.eq_ignore_ascii_case(name)) {
            Some(p) => {
                p.send(packet);
                true
            }
            None => false,
        }
    }

    /// `sendToOps(message)`.
    pub fn send_to_ops(&self, message: &str) {
        for p in self.players.iter().filter(|p| p.op) {
            p.send(ClientboundPacket::Chat { message: message.to_owned() });
        }
    }

    /// Sends to one player.
    pub fn send_to_player(&self, id: EntityId, packet: ClientboundPacket) {
        if let Some(p) = self.player(id) {
            p.send(packet);
        }
    }

    /// `tileChanged(x, y, z, dimension)`: the view map notes the change for the end of the tick.
    pub fn tile_changed(&mut self, x: i32, y: i32, z: i32, dimension: i32) {
        self.view_maps[dim_index(dimension)].tile_changed(x, y, z);
    }

    /// The tracker of a dimension, with the players, for code that sends to an entity's viewers.
    pub fn tracker_and_players(&mut self, dimension: i32) -> (&mut EntityViewMap, &mut [HubPlayer]) {
        (&mut self.trackers[dim_index(dimension)], &mut self.players)
    }

    /// `getEntityViewMap(dimension).sendToViewers(entity, packet)`.
    pub fn send_to_viewers(&self, dimension: i32, entity: EntityId, packet: ClientboundPacket) {
        self.trackers[dim_index(dimension)].send_to_viewers(&self.players, entity, packet);
    }

    /// `getEntityViewMap(dimension).sendToViewersAndSelf(entity, packet)`.
    pub fn send_to_viewers_and_self(&self, dimension: i32, entity: EntityId, packet: ClientboundPacket) {
        self.trackers[dim_index(dimension)].send_to_viewers_and_self(&self.players, entity, packet);
    }
}
