//! Which chunks each player sees, and the block changes sent to them (Java: `server.PlayerViewMap` and its
//! `ViewedChunk`).
//!
//! Each player sees the square of chunks `view_radius` round the chunk it stands in. A chunk joins a player's view in
//! b1.7.3's order: a spiral out from the player's chunk when it joins, rows west to east when it walks. The client is
//! told to make room for it at once (`ChunkVisibility`), and the chunk itself is sent later, one a tick
//! ([`crate::server_player`]). Block changes in a chunk are gathered during the tick and sent at its end: one block
//! alone, up to nine as a list, ten or more as the box round them.
//!
//! b1.7.3 made each chunk as it joined a view. The view map cannot reach the level's chunk cache while the hub is
//! locked, so it hands back the chunks to make, in the same order ([`ChunkWork`]), and the server makes them after.
//! Changes to blocks made meanwhile reach only views that already held the chunk, as in Java.

use crate::hub::HubPlayer;
use pc_core::EntityId;
use pc_core::pos::ChunkPos;
use pc_protocol::BlockRegion;
use pc_protocol::packet::{BlockChange, ClientboundPacket};
use pc_world::block::blocks;
use pc_world::block_entity::mob_spawner::MobSpawnerBlockEntity;
use pc_world::block_entity::sign::SignBlockEntity;
use pc_world::level::Level;
use std::collections::HashMap;
use std::sync::Arc;

/// `spiralSteps`.
const SPIRAL_STEPS: [[i32; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];

/// What a change to the views asks of the level's chunk cache, in order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ChunkWork {
    /// Chunks that joined a view: `chunkCache.create`.
    pub create: Vec<ChunkPos>,
    /// Chunks no one sees any more: `chunkCache.unloadLater`.
    pub unload: Vec<ChunkPos>,
}

/// `ViewedChunk`.
struct ViewedChunk {
    players: Vec<EntityId>,
    changed_tiles: [i16; 10],
    changed_count: usize,
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
    z0: i32,
    z1: i32,
}

impl ViewedChunk {
    fn new() -> Self {
        ViewedChunk {
            players: Vec::new(),
            changed_tiles: [0; 10],
            changed_count: 0,
            x0: 0,
            x1: 0,
            y0: 0,
            y1: 0,
            z0: 0,
            z1: 0,
        }
    }
}

/// See the module docs.
pub struct PlayerViewMap {
    dimension: i32,
    view_radius: i32,
    chunks: HashMap<ChunkPos, ViewedChunk>,
    /// `changedChunks`, in the order they first changed.
    changed_chunks: Vec<ChunkPos>,
    /// `players`.
    pub players: Vec<EntityId>,
}

/// `(int)x >> 4`: Java cast to int first, rounding toward zero, then shifted.
pub fn view_chunk(x: f64) -> i32 {
    (x as i32) >> 4
}

impl PlayerViewMap {
    /// A view map for a dimension; b1.7.3 allowed radii 3 to 15 and failed to start otherwise. Radii outside are
    /// clamped here, and the server's properties report it.
    pub fn new(dimension: i32, view_radius: i32) -> Self {
        PlayerViewMap {
            dimension,
            view_radius: view_radius.clamp(3, 15),
            chunks: HashMap::new(),
            changed_chunks: Vec::new(),
            players: Vec::new(),
        }
    }

    pub fn dimension(&self) -> i32 {
        self.dimension
    }

    pub fn view_radius(&self) -> i32 {
        self.view_radius
    }

    /// `getViewRange`: how far, in blocks, entities are tracked at most.
    pub fn get_view_range(&self) -> i32 {
        self.view_radius * 16 - 16
    }

    /// Whether any player sees the chunk.
    pub fn is_viewed(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&pos)
    }

    /// The players that see a chunk.
    pub fn viewers(&self, pos: ChunkPos) -> &[EntityId] {
        self.chunks.get(&pos).map_or(&[], |c| &c.players)
    }

    /// `getChunk(x, z, true)` and `ViewedChunk.addPlayer`.
    fn add_to_chunk(&mut self, pos: ChunkPos, player: &mut HubPlayer, work: &mut ChunkWork) {
        let chunk = self.chunks.entry(pos).or_insert_with(|| {
            work.create.push(pos);
            ViewedChunk::new()
        });
        if chunk.players.contains(&player.id) {
            tracing::error!("Failed to add player. {} already is in chunk {}, {}", player.name, pos.x, pos.z);
            return;
        }
        player.visible_chunks.insert(pos);
        player.send(ClientboundPacket::ChunkVisibility { x: pos.x, z: pos.z, visible: true });
        chunk.players.push(player.id);
        player.unsent_chunks.push(pos);
    }

    /// `ViewedChunk.removePlayer`.
    fn remove_from_chunk(&mut self, pos: ChunkPos, player: &mut HubPlayer, work: &mut ChunkWork) {
        let Some(chunk) = self.chunks.get_mut(&pos) else { return };
        let Some(i) = chunk.players.iter().position(|&p| p == player.id) else { return };
        chunk.players.remove(i);
        if chunk.players.is_empty() {
            let changed = chunk.changed_count > 0;
            self.chunks.remove(&pos);
            if changed {
                self.changed_chunks.retain(|&p| p != pos);
            }
            work.unload.push(pos);
        }
        player.unsent_chunks.retain(|&p| p != pos);
        if player.visible_chunks.contains(&pos) {
            player.send(ClientboundPacket::ChunkVisibility { x: pos.x, z: pos.z, visible: false });
        }
    }

    /// `addPlayer`: the player sees the chunks round it, in a spiral out from its own.
    pub fn add_player(&mut self, player: &mut HubPlayer, work: &mut ChunkWork) {
        let x = view_chunk(player.x);
        let z = view_chunk(player.z);
        player.x_view = player.x;
        player.z_view = player.z;
        let mut dir = 0usize;
        let r = self.view_radius;
        let (mut xo, mut zo) = (0, 0);
        self.add_to_chunk(ChunkPos::new(x, z), player, work);
        for i in 1..=r * 2 {
            for _ in 0..2 {
                let step = SPIRAL_STEPS[dir % 4];
                dir += 1;
                for _ in 0..i {
                    xo += step[0];
                    zo += step[1];
                    self.add_to_chunk(ChunkPos::new(x + xo, z + zo), player, work);
                }
            }
        }
        dir %= 4;
        for _ in 0..r * 2 {
            xo += SPIRAL_STEPS[dir][0];
            zo += SPIRAL_STEPS[dir][1];
            self.add_to_chunk(ChunkPos::new(x + xo, z + zo), player, work);
        }
        self.players.push(player.id);
    }

    /// `removePlayer`: the player no longer sees anything here.
    pub fn remove_player(&mut self, player: &mut HubPlayer, work: &mut ChunkWork) {
        let xc = view_chunk(player.x_view);
        let zc = view_chunk(player.z_view);
        for x in xc - self.view_radius..=xc + self.view_radius {
            for z in zc - self.view_radius..=zc + self.view_radius {
                self.remove_from_chunk(ChunkPos::new(x, z), player, work);
            }
        }
        self.players.retain(|&p| p != player.id);
    }

    /// Singleplayer's view, which follows how far its client draws (b1.7.3 had no such change): each player's square
    /// grows ring by ring, nearest first, or shrinks, round where its view is placed.
    pub fn set_view_radius(&mut self, radius: i32, players: &mut [HubPlayer], work: &mut ChunkWork) {
        let old = self.view_radius;
        if radius == old {
            return;
        }
        for id in self.players.clone() {
            let Some(player) = players.iter_mut().find(|p| p.id == id) else { continue };
            let xc = view_chunk(player.x_view);
            let zc = view_chunk(player.z_view);
            if radius > old {
                for d in old + 1..=radius {
                    for x in -d..=d {
                        for z in -d..=d {
                            if x.abs().max(z.abs()) == d {
                                self.add_to_chunk(ChunkPos::new(xc + x, zc + z), player, work);
                            }
                        }
                    }
                }
            } else {
                for x in -old..=old {
                    for z in -old..=old {
                        if x.abs().max(z.abs()) > radius {
                            self.remove_from_chunk(ChunkPos::new(xc + x, zc + z), player, work);
                        }
                    }
                }
            }
        }
        self.view_radius = radius;
    }

    fn is_in_view(&self, x: i32, z: i32, xc: i32, zc: i32) -> bool {
        let xd = x - xc;
        let zd = z - zc;
        if xd < -self.view_radius || xd > self.view_radius {
            false
        } else {
            zd >= -self.view_radius && zd <= self.view_radius
        }
    }

    /// `playerMoved`: once the player is 8 blocks from where its view was last placed and in another chunk, the
    /// chunks that came into view join it and those that left go.
    pub fn player_moved(&mut self, player: &mut HubPlayer, work: &mut ChunkWork) {
        let xc = view_chunk(player.x);
        let zc = view_chunk(player.z);
        let xd = player.x_view - player.x;
        let zd = player.z_view - player.z;
        let dist = xd * xd + zd * zd;
        if dist < 64.0 {
            return;
        }
        let x_old = view_chunk(player.x_view);
        let z_old = view_chunk(player.z_view);
        let xa = xc - x_old;
        let za = zc - z_old;
        if xa != 0 || za != 0 {
            for x in xc - self.view_radius..=xc + self.view_radius {
                for z in zc - self.view_radius..=zc + self.view_radius {
                    if !self.is_in_view(x, z, x_old, z_old) {
                        self.add_to_chunk(ChunkPos::new(x, z), player, work);
                    }
                    if !self.is_in_view(x - xa, z - za, xc, zc) {
                        self.remove_from_chunk(ChunkPos::new(x - xa, z - za), player, work);
                    }
                }
            }
            player.x_view = player.x;
            player.z_view = player.z;
        }
    }

    /// `tileChanged(x, y, z)`: noted if anyone sees the chunk.
    pub fn tile_changed(&mut self, x: i32, y: i32, z: i32) {
        let pos = ChunkPos::new(x >> 4, z >> 4);
        let Some(chunk) = self.chunks.get_mut(&pos) else { return };
        let (x, z) = (x & 15, z & 15);
        if chunk.changed_count == 0 {
            self.changed_chunks.push(pos);
            chunk.x0 = x;
            chunk.x1 = x;
            chunk.y0 = y;
            chunk.y1 = y;
            chunk.z0 = z;
            chunk.z1 = z;
        }
        chunk.x0 = chunk.x0.min(x);
        chunk.x1 = chunk.x1.max(x);
        chunk.y0 = chunk.y0.min(y);
        chunk.y1 = chunk.y1.max(y);
        chunk.z0 = chunk.z0.min(z);
        chunk.z1 = chunk.z1.max(z);
        if chunk.changed_count < 10 {
            let tile = (x << 12 | z << 8 | y) as i16;
            if chunk.changed_tiles[..chunk.changed_count].contains(&tile) {
                return;
            }
            chunk.changed_tiles[chunk.changed_count] = tile;
            chunk.changed_count += 1;
        }
    }

    /// `broadcastChanges`: each changed chunk's changes go to the players that see it.
    pub fn broadcast_changes(&mut self, players: &[HubPlayer], level: &mut Level) {
        let changed = std::mem::take(&mut self.changed_chunks);
        for pos in changed {
            let Some(chunk) = self.chunks.get_mut(&pos) else { continue };
            if chunk.changed_count == 0 {
                continue;
            }
            let send = |packet: ClientboundPacket| {
                for id in &chunk.players {
                    if let Some(p) = players.iter().find(|p| p.id == *id)
                        && p.visible_chunks.contains(&pos)
                    {
                        p.send(packet.clone());
                    }
                }
            };
            let mut tile_packets = Vec::new();
            if chunk.changed_count == 1 {
                let x = pos.x * 16 + chunk.x0;
                let y = chunk.y0;
                let z = pos.z * 16 + chunk.z0;
                send(tile_update(level, x, y, z));
                if blocks().is_entity_tile[level.get_tile(x, y, z) as usize] {
                    tile_packets.extend(tile_entity_packet(level, x, y, z));
                }
            } else if chunk.changed_count == 10 {
                chunk.y0 = chunk.y0 / 2 * 2;
                chunk.y1 = (chunk.y1 / 2 + 1) * 2;
                let x0 = chunk.x0 + pos.x * 16;
                let y0 = chunk.y0;
                let z0 = chunk.z0 + pos.z * 16;
                let xs = chunk.x1 - chunk.x0 + 1;
                let ys = chunk.y1 - chunk.y0 + 2;
                let zs = chunk.z1 - chunk.z0 + 1;
                send(ClientboundPacket::BlockRegion(Arc::new(BlockRegion::capture(level, x0, y0, z0, xs, ys, zs))));
                tile_packets.extend(tile_entity_packets_in(level, x0, y0, z0, x0 + xs, y0 + ys, z0 + zs));
            } else {
                let changes = chunk.changed_tiles[..chunk.changed_count]
                    .iter()
                    .map(|&t| {
                        let (x, z, y) = ((t >> 12 & 15) as i32, (t >> 8 & 15) as i32, (t & 255) as i32);
                        let (wx, wz) = (pos.x * 16 + x, pos.z * 16 + z);
                        BlockChange {
                            x: x as u8,
                            y: y as u8,
                            z: z as u8,
                            block: level.get_tile(wx, y, wz) as u8,
                            data: level.get_data(wx, y, wz) as u8,
                        }
                    })
                    .collect();
                send(ClientboundPacket::ChunkBlocksUpdate { chunk_x: pos.x, chunk_z: pos.z, changes });
                // b1.7.3 looked for block entities at the place made from the count, not from each change: the same
                // place, (0, count, 0) of the chunk, once per change. Kept.
                let count = chunk.changed_count as i32;
                for _ in 0..chunk.changed_count {
                    let x = pos.x * 16 + (count >> 12 & 15);
                    let y = count & 255;
                    let z = pos.z * 16 + (count >> 8 & 15);
                    if blocks().is_entity_tile[level.get_tile(x, y, z) as usize] {
                        tracing::trace!("Sending!");
                        tile_packets.extend(tile_entity_packet(level, x, y, z));
                    }
                }
            }
            for packet in tile_packets {
                send(packet);
            }
            chunk.changed_count = 0;
        }
    }
}

/// `TileUpdatePacket(x, y, z, level)`: the block there now.
pub fn tile_update(level: &Level, x: i32, y: i32, z: i32) -> ClientboundPacket {
    ClientboundPacket::BlockUpdate { x, y, z, block: level.get_tile(x, y, z), data: level.get_data(x, y, z) }
}

/// `te.getUpdatePacket()`: a sign's lines, as b1.7.3 sent; and a mob spawner's tag, which b1.7.3's multiplayer client
/// never had but its single-player client saw, for the mob turning inside it.
pub fn tile_entity_packet(level: &mut Level, x: i32, y: i32, z: i32) -> Option<ClientboundPacket> {
    let te = level.get_tile_entity_mut(x, y, z)?;
    if let Some(sign) = te.as_any().downcast_ref::<SignBlockEntity>() {
        return Some(ClientboundPacket::SignUpdate { x, y, z, lines: sign.messages.clone() });
    }
    if te.as_any().downcast_ref::<MobSpawnerBlockEntity>().is_some() {
        let mut tag = pc_nbt::CompoundTag::new();
        te.save(&mut tag);
        return Some(ClientboundPacket::BlockEntityData { x, y, z, tag: Box::new(tag) });
    }
    None
}

/// `level.getTileEntities(x0, y0, z0, x1, y1, z1)` and their update packets.
pub fn tile_entity_packets_in(
    level: &mut Level,
    x0: i32,
    y0: i32,
    z0: i32,
    x1: i32,
    y1: i32,
    z1: i32,
) -> Vec<ClientboundPacket> {
    let mut places = Vec::new();
    for cx in (x0 >> 4)..=((x1 - 1) >> 4) {
        for cz in (z0 >> 4)..=((z1 - 1) >> 4) {
            let Some(chunk) = level.get_chunk(cx, cz) else { continue };
            for (pos, _) in chunk.block_entities.iter() {
                let (x, y, z) = (cx * 16 + pos.x, pos.y, cz * 16 + pos.z);
                if x >= x0 && y >= y0 && z >= z0 && x < x1 && y < y1 && z < z1 {
                    places.push((x, y, z));
                }
            }
        }
    }
    places.into_iter().filter_map(|(x, y, z)| tile_entity_packet(level, x, y, z)).collect()
}
