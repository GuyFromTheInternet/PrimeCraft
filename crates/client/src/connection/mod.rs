//! `client.multiplayer.ClientConnection`: what each packet from the server does on arrival.
//!
//! The connection reads at most 101 packets a tick, as b1.7.3's `Connection.tick` did, and hands each to its handler.
//! The handlers act on the play half of the client ([`Play`]): its level, its local player, its game mode, its screen
//! and its chat. Positions and angles come whole (docs/reports/WP12.md); where b1.7.3 divided by 32 or 256, the value
//! is already in blocks and degrees.
//!
//! Where b1.7.3's singleplayer and multiplayer clients differed, the player sees singleplayer's:
//! - **rain** fades in and out with the server's `Weather` levels; a rain notice only sets the flag, where b1.7.3's
//!   multiplayer client set the rain to full or nothing at once;
//! - **the clock** keeps PrimeCraft's fast and held time from `SetTime`;
//! - **new entities** face the way the server says, where b1.7.3's `AddEntityPacket` carried no rotation and set 0.
//!
//! What waits for other packages is marked: containers and maps (WP06), block entity data and signs (WP05), the
//! explosion (WP11), particles (WP18), statistics (WP22), screens and the chat (WP19).

use crate::game::play::{Play, Screen};
use crate::level::ClientLevel;
use crate::player::RemotePlayer;
use pc_core::java::JavaRandom;
use pc_core::pos::BlockPos;
use pc_core::{EntityId, mth, randoms};
use pc_protocol::chunk_data::{BlockRegion, ChunkSnapshot};
use pc_protocol::packet::{
    Animation, BlockChange, EntityData, LIGHTNING, LevelNotice, NetItem, PlayerPosition, Rotation, object,
};
use pc_protocol::{ClientLink, ClientboundPacket, LinkError, ServerboundPacket};
use pc_world::block::blocks;
use pc_world::entity::entity::entity_ride;
use pc_world::entity::item::{Boat, FallingBlock, ItemEntity, Minecart, PrimedTnt};
use pc_world::entity::lightning::Lightning;
use pc_world::entity::painting::Painting;
use pc_world::entity::player::player::{player_start_sleep_in_bed, player_stop_sleep_in_bed};
use pc_world::entity::projectile::{Arrow, Fireball, FishingHook, Snowball, ThrownEgg};
use pc_world::entity::{Entity, entity_io};
use pc_world::ids::block as tile;
use pc_world::level::Level;
use std::sync::Arc;

/// The most packets read in one tick (b1.7.3's `Connection.tick`: 100, and one more by its `>=`).
pub const PACKETS_PER_TICK: usize = 101;

/// `LevelNoticePacket.messages`: the line each notice shows, if any.
fn notice_message(notice: LevelNotice) -> Option<&'static str> {
    match notice {
        LevelNotice::BedNotValid => Some("tile.bed.notValid"),
        LevelNotice::StartRaining | LevelNotice::StopRaining => None,
    }
}

/// See the module docs.
pub struct ClientConnection {
    link: Arc<ClientLink>,
    /// `done`: the connection is over; nothing more is read or sent.
    done: bool,
    /// `started`: the server has placed the player in this level once.
    started: bool,
    /// `random`: b1.7.3's `new Random()`, for the pitch of picking up.
    random: JavaRandom,
}

impl ClientConnection {
    pub fn new(link: Arc<ClientLink>) -> Self {
        ClientConnection { link, done: false, started: false, random: randoms::create(0x434F_4E4E) }
    }

    /// The link, for the local player and the game mode to send on.
    pub fn link(&self) -> &Arc<ClientLink> {
        &self.link
    }

    /// Whether the connection is over.
    pub fn is_done(&self) -> bool {
        self.done
    }

    /// `send(packet)`: dropped once the connection is over.
    pub fn send(&self, packet: ServerboundPacket) {
        if !self.done {
            let _ = self.link.send(packet);
        }
    }

    /// `sendAndQuit(packet)`: the last packet, then the link closes once it is written.
    pub fn send_and_quit(&mut self, packet: ServerboundPacket) {
        if !self.done {
            let _ = self.link.send(packet);
            self.link.close_after_flush();
        }
    }

    /// `close()`: the player left.
    pub fn close(&mut self) {
        self.done = true;
        self.link.close("disconnect.closed");
    }

    /// `tick()`: the packets that came, at most [`PACKETS_PER_TICK`]; a link the server closed ends the connection
    /// once they are read (`onDisconnect`).
    pub fn tick(&mut self, play: &mut Play) {
        if self.done {
            return;
        }
        for _ in 0..PACKETS_PER_TICK {
            match self.link.try_recv() {
                Ok(Some(packet)) => {
                    self.handle(play, packet);
                    if self.done {
                        return;
                    }
                }
                Ok(None) => return,
                Err(LinkError::Closed) => {
                    let reason = self.link.close_reason().unwrap_or_default();
                    self.on_disconnect(play, "disconnect.lost", reason);
                    return;
                }
            }
        }
    }

    /// One packet's handler.
    pub fn handle(&mut self, play: &mut Play, packet: ClientboundPacket) {
        use ClientboundPacket as P;
        match packet {
            P::Disconnect { reason } => self.handle_disconnect(play, reason),
            P::Welcome { entity, seed, dimension, level_time, spawn } => {
                self.handle_login(play, entity, seed, dimension);
                // b1.7.3's server followed the login with the spawn point and the time.
                Self::handle_set_spawn(play, spawn.x, spawn.y, spawn.z);
                if let Some(cl) = &mut play.level {
                    cl.level.set_time(level_time);
                }
            }
            P::KeepAlive { id } => self.send(ServerboundPacket::KeepAlive { id }),
            // WP19: the GUI's chat shows it (`gui.addMessage`).
            P::Chat { message } => play.chat.push(message),
            P::SetTime { time, tick_time, day_time_speed, fixed_day_time } => {
                if let Some(cl) = &mut play.level {
                    cl.set_time(time, tick_time, day_time_speed, fixed_day_time);
                }
            }
            P::SetSpawnPosition { x, y, z } => Self::handle_set_spawn(play, x, y, z),
            P::LevelNotice { notice } => Self::handle_level_notice(play, notice),
            P::Weather { rain_level, thunder_level } => {
                if let Some(cl) = &mut play.level {
                    cl.set_weather(rain_level, thunder_level);
                }
            }
            P::SetHealth { health } => {
                play.with_player(|p, cl| p.hurt_to(&mut cl.level, health));
            }
            P::Respawn { dimension } => self.handle_respawn(play, dimension),
            P::MovePlayer { pos, rot, on_ground } => self.handle_move_player(play, pos, rot, on_ground),
            P::UseBed { entity, x, y, z } => {
                play.with_entity(entity, |e, level| {
                    if let Some(p) = e.as_player_mut() {
                        player_start_sleep_in_bed(p, level, x, y, z);
                    }
                });
            }
            // `awardServerStat(Stats.getStat(stat), amount)`.
            P::IncreaseStat { stat, amount } => play.stats.award_from_server(stat, amount),
            P::ChunkVisibility { x, z, visible } => {
                if let Some(cl) = &mut play.level {
                    cl.set_chunk_visible(x, z, visible);
                }
            }
            P::ChunkData(snapshot) => Self::handle_chunk_data(play, &snapshot),
            P::BlockRegion(region) => Self::handle_block_region(play, &region),
            P::ChunkBlocksUpdate { chunk_x, chunk_z, changes } => {
                Self::handle_chunk_blocks_update(play, chunk_x, chunk_z, &changes)
            }
            P::BlockUpdate { x, y, z, block, data } => {
                if let Some(cl) = &mut play.level {
                    cl.do_set_tile_and_data(x, y, z, block, data);
                }
            }
            P::BlockEvent { x, y, z, b0, b1 } => {
                if let Some(cl) = &mut play.level {
                    cl.level.tile_event(x, y, z, b0, b1);
                }
            }
            // WP05: the block entity at x, y, z reads the tag (a spawner's mob, a sign's lines).
            P::BlockEntityData { x, y, z, tag } => {
                let _ = (x, y, z, tag);
            }
            // WP05: `handleSignUpdate`: where the chunk is there and a sign stands, its four lines and `setChanged`.
            P::SignUpdate { x, y, z, lines } => {
                let _ = (x, y, z, lines);
            }
            P::LevelEvent { event, x, y, z, data } => {
                if let Some(cl) = &mut play.level {
                    cl.level.level_event(None, event, x, y, z, data);
                }
            }
            P::Explode { x, y, z, radius, to_blow } => {
                if let Some(cl) = &mut play.level {
                    explode(&mut cl.level, x, y, z, radius, &to_blow);
                }
            }
            P::AddPlayer { entity, name, x, y, z, y_rot, x_rot, carried_item } => {
                Self::handle_add_player(play, entity, &name, [x, y, z], y_rot, x_rot, carried_item)
            }
            P::AddMob { entity, kind, x, y, z, y_rot, x_rot, data } => {
                Self::handle_add_mob(play, entity, kind, [x, y, z], y_rot, x_rot, &data)
            }
            P::AddItemEntity { entity, item, x, y, z, xd, yd, zd } => {
                let Some(cl) = &mut play.level else { return };
                let mut e = ItemEntity::new(&cl.level, x, y, z, item.to_stack());
                e.xd = xd;
                e.yd = yd;
                e.zd = zd;
                cl.set_server_pos(entity, [x, y, z]);
                cl.put_entity(Box::new(e), entity);
            }
            P::AddEntity { entity, kind, x, y, z, y_rot, x_rot, data, xd, yd, zd } => {
                Self::handle_add_entity(play, entity, kind, [x, y, z], y_rot, x_rot, data, [xd, yd, zd])
            }
            P::AddPainting { entity, x, y, z, dir, motive } => {
                let Some(cl) = &mut play.level else { return };
                let painting = Painting::new_named(&cl.level, x, y, z, dir, &motive);
                // b1.7.3 left a painting's `xp`, `yp` and `zp` at 0.
                cl.set_server_pos(entity, [0.0; 3]);
                cl.put_entity(Box::new(painting), entity);
            }
            P::AddLevelEntity { entity, kind, x, y, z } => {
                let Some(cl) = &mut play.level else { return };
                if kind == LIGHTNING {
                    let mut bolt = Lightning::new(&mut cl.level, x, y, z);
                    bolt.y_rot = 0.0;
                    bolt.x_rot = 0.0;
                    bolt.id = entity;
                    // `addLevelEntity`: the bolt ticks with the level, outside the chunks and the arena.
                    cl.level.level_entities.push(Box::new(bolt));
                }
            }
            P::RemoveEntity { entity } => {
                if let Some(cl) = &mut play.level {
                    cl.remove_entity_by_id(entity);
                }
            }
            P::MoveEntity { entity, delta, rot } => Self::handle_move_entity(play, entity, delta, rot),
            P::TeleportEntity { entity, x, y, z, y_rot, x_rot } => {
                if !play.has_entity(entity) {
                    return;
                }
                let Some(cl) = &mut play.level else { return };
                cl.set_server_pos(entity, [x, y, z]);
                cl.level.with_entity(entity, |e, level| e.lerp_to(level, x, y + 0.015625, z, y_rot, x_rot, 3));
            }
            P::SetEntityMotion { entity, xd, yd, zd } => {
                play.with_entity(entity, |e, _| e.lerp_motion(xd, yd, zd));
            }
            P::SetRiding { rider, ridden } => Self::handle_set_riding(play, rider, ridden),
            P::EntityEvent { entity, event } => {
                play.with_entity(entity, |e, level| e.handle_entity_event(level, event));
            }
            P::SetEntityData { entity, data } => {
                if !data.0.is_empty() {
                    play.with_entity(entity, |e, _| e.base_mut().entity_data.assign_values(&data.0));
                }
            }
            P::SetEquippedItem { entity, slot, item } => {
                let (id, aux) = item.map_or((-1, 0), |i| (i.id, i.aux));
                play.with_entity(entity, |e, _| e.set_equipped_slot(slot, id, aux));
            }
            P::Animate { entity, action } => Self::handle_animate(play, entity, action),
            P::TakeItemEntity { item, player } => self.handle_take_item_entity(play, item, player),
            // WP06: `handleContainerOpen`: a chest, a furnace, a dispenser or a crafting table opens its menu under
            // the server's container id.
            P::ContainerOpen { container, kind, title, size } => {
                let _ = (container, kind, title, size);
            }
            P::ContainerClose { .. } => {
                play.with_player(|p, cl| pc_world::entity::player::Player::close_container(p, &mut cl.level));
            }
            P::ContainerSetSlot { container, slot, item } => {
                Self::handle_container_set_slot(play, container, slot, item)
            }
            P::ContainerSetContent { container, items } => {
                // WP06: `inventoryMenu.setAll`, or the open menu's when its id matches.
                if container == 0 {
                    for (slot, item) in items.into_iter().enumerate() {
                        Self::set_inventory_menu_item(play, slot as i32, item, false);
                    }
                }
            }
            // WP06: `containerMenu.setData(id, value)` when the open menu's id matches (a furnace's progress).
            P::ContainerSetData { container, id, value } => {
                let _ = (container, id, value);
            }
            // WP06: the menu's backup is dropped, or rolled back and the refusal acknowledged
            // (`ContainerAck { accepted: true }`).
            P::ContainerAck { container, uid, accepted } => {
                let _ = (container, uid, accepted);
            }
            // WP06: a map's colours or decorations (`MapItem.getSavedData(aux, level).handleData(data)`).
            P::ItemData { item, aux, data } => {
                let _ = (item, aux, data);
            }
        }
    }

    /// `handleLogin`: the game mode, a new level, the player in it under the server's id, and the screen that waits
    /// for the world.
    fn handle_login(&mut self, play: &mut Play, entity: EntityId, seed: i64, dimension: i32) {
        play.game_mode = Some(crate::gamemode::MultiPlayerGameMode::new(play.creative));
        // `stats.award(Stats.joinMultiplayer, 1)`, or singleplayer's world and game (`PlayStats::joined`).
        play.stats.joined(play.singleplayer);
        let Some(level) = ClientLevel::new(seed, dimension) else {
            tracing::warn!("the server sent dimension {dimension}, which does not exist");
            return;
        };
        play.set_level(Some(level), Some(entity), Some(self.link.clone()));
        play.with_player(|p, _| p.dimension = dimension);
        play.set_screen(Some(Screen::ReceivingLevel { tick_count: 0 }));
    }

    /// `handleSetSpawn`: where the player respawns and the compass points.
    fn handle_set_spawn(play: &mut Play, x: i32, y: i32, z: i32) {
        play.with_player(|p, _| p.set_respawn_position(Some(BlockPos::new(x, y, z))));
        if let Some(cl) = &mut play.level {
            cl.level.set_spawn_pos(BlockPos::new(x, y, z));
        }
    }

    /// `handleLevelNotice`: a message, or the rain's flag. The rain itself fades with the server's `Weather`.
    fn handle_level_notice(play: &mut Play, notice: LevelNotice) {
        if let Some(message) = notice_message(notice) {
            play.with_player(|p, _| pc_world::entity::player::Player::display_client_message(p, message));
        }
        if let Some(cl) = &mut play.level {
            match notice {
                LevelNotice::StartRaining => cl.level.info.raining = true,
                LevelNotice::StopRaining => cl.level.info.raining = false,
                LevelNotice::BedNotValid => {}
            }
        }
    }

    /// `handleRespawn`: a new level for a new dimension, then the player made again in it.
    fn handle_respawn(&mut self, play: &mut Play, dimension: i32) {
        let old_dimension = play.player_ref().map(|p| p.dimension);
        if old_dimension != Some(dimension) {
            self.started = false;
            let seed = play.level.as_ref().map_or(0, |cl| cl.level.get_seed());
            let Some(level) = ClientLevel::new(seed, dimension) else {
                tracing::warn!("the server sent dimension {dimension}, which does not exist");
                return;
            };
            play.set_level(Some(level), None, Some(self.link.clone()));
            play.with_player(|p, _| p.dimension = dimension);
            play.set_screen(Some(Screen::ReceivingLevel { tick_count: 0 }));
        }
        play.respawn_player(true, dimension);
    }

    /// `handleMovePlayer`: the server puts the player there, still; the client answers from where it now is. The
    /// first time, the player stops being drawn between two places and the waiting screen closes.
    fn handle_move_player(
        &mut self,
        play: &mut Play,
        pos: Option<PlayerPosition>,
        rot: Option<Rotation>,
        on_ground: bool,
    ) {
        let answer = play.with_player(|p, _| {
            let (mut x, mut y, mut z) = (p.x, p.y, p.z);
            let (mut y_rot, mut x_rot) = (p.y_rot, p.x_rot);
            if let Some(pos) = pos {
                x = pos.x;
                y = pos.y;
                z = pos.z;
            }
            if let Some(rot) = rot {
                y_rot = rot.y_rot;
                x_rot = rot.x_rot;
            }
            p.y_slide_offset = 0.0;
            p.xd = 0.0;
            p.yd = 0.0;
            p.zd = 0.0;
            p.abs_move_to(x, y, z, y_rot, x_rot);
            PlayerPosition { x: p.x, y: p.bb.y0, y_view: p.y, z: p.z }
        });
        let Some(answer) = answer else { return };
        // b1.7.3 sent the same packet back with the player's place in it: its turn and `onGround` stay the server's.
        self.send(ServerboundPacket::MovePlayer { pos: pos.map(|_| answer), rot, on_ground });
        if !self.started {
            play.with_player(|p, _| {
                p.xo = p.x;
                p.yo = p.y;
                p.zo = p.z;
            });
            self.started = true;
            play.set_screen(None);
        }
    }

    /// `handleChunkTilesUpdate`: each block set on its chunk, confirmed, and redrawn.
    fn handle_chunk_blocks_update(play: &mut Play, xc: i32, zc: i32, changes: &[BlockChange]) {
        let Some(cl) = &mut play.level else { return };
        let (xo, zo) = (xc * 16, zc * 16);
        for c in changes {
            let (x, y, z) = (c.x as i32, c.y as i32, c.z as i32);
            // The chunk's own `setTileAndData`: on a level the server runs, the blocks are not told.
            cl.level.chunk_set_tile_and_data(xc, zc, x, y, z, c.block as i32, c.data as i32, false);
            cl.clear_reset_region(x + xo, y, z + zo, x + xo, y, z + zo);
            cl.level.set_tiles_dirty(x + xo, y, z + zo, x + xo, y, z + zo);
        }
    }

    /// `handleBlockRegionUpdate` for a whole chunk: b1.7.3 sent it as a region of 16 × 128 × 16, written into the
    /// chunk `ChunkVisibility` made (`setBlocksAndData`), which kept its entities and block entities. Without that
    /// chunk nothing is written, as b1.7.3's empty chunk took nothing.
    fn handle_chunk_data(play: &mut Play, snapshot: &ChunkSnapshot) {
        let Some(cl) = &mut play.level else { return };
        let (x0, z0) = (snapshot.x * 16, snapshot.z * 16);
        cl.clear_reset_region(x0, 0, z0, x0 + 15, 127, z0 + 15);
        if let Some(mut old) = cl.level.remove_chunk(snapshot.x, snapshot.z) {
            let mut chunk = snapshot.to_level_chunk();
            chunk.entity_blocks = std::mem::take(&mut old.entity_blocks);
            chunk.block_entities = std::mem::take(&mut old.block_entities);
            chunk.loaded = old.loaded;
            cl.level.insert_chunk(Box::new(chunk));
        }
        cl.level.set_tiles_dirty(x0, 0, z0, x0 + 16, 128, z0 + 16);
    }

    /// `handleBlockRegionUpdate`: the server has spoken for the box; its blocks are written.
    fn handle_block_region(play: &mut Play, region: &BlockRegion) {
        let Some(cl) = &mut play.level else { return };
        let (x1, y1, z1) = (region.x + region.xs - 1, region.y + region.ys - 1, region.z + region.zs - 1);
        cl.clear_reset_region(region.x, region.y, region.z, x1, y1, z1);
        region.apply(&mut cl.level);
    }

    /// `handleDisconnect`: the server sent the player away.
    fn handle_disconnect(&mut self, play: &mut Play, reason: String) {
        self.link.close("disconnect.kicked");
        self.done = true;
        play.set_level(None, None, None);
        play.set_screen(Some(Screen::Disconnected {
            title: "disconnect.disconnected",
            reason: "disconnect.genericReason".into(),
            detail: reason,
        }));
    }

    /// `onDisconnect`: the link closed.
    fn on_disconnect(&mut self, play: &mut Play, reason: &'static str, detail: String) {
        if !self.done {
            self.done = true;
            play.set_level(None, None, None);
            play.set_screen(Some(Screen::Disconnected { title: reason, reason: detail, detail: String::new() }));
        }
    }

    /// `handleAddPlayer`: another player, holding its item. b1.7.3 set `xOld` to the place in 32nds, not in blocks;
    /// the level's next tick sets it right.
    fn handle_add_player(
        play: &mut Play,
        entity: EntityId,
        name: &str,
        [x, y, z]: [f64; 3],
        y_rot: f32,
        x_rot: f32,
        carried_item: Option<NetItem>,
    ) {
        let Some(cl) = &mut play.level else { return };
        let mut player = RemotePlayer::new(&cl.level, name);
        player.xo = x * 32.0;
        player.x_old = x * 32.0;
        player.yo = y * 32.0;
        player.y_old = y * 32.0;
        player.zo = z * 32.0;
        player.z_old = z * 32.0;
        let selected = player.inventory.selected as usize;
        player.inventory.items[selected] = match carried_item {
            Some(item) if item.id != 0 => Some(pc_world::item::ItemStack::new(item.id, 1, 0)),
            _ => None,
        };
        player.abs_move_to(x, y, z, y_rot, x_rot);
        cl.set_server_pos(entity, [x, y, z]);
        cl.put_entity(Box::new(player), entity);
    }

    /// `handleAddMob`: a mob of its kind, drawn between the server's places and steered by nothing else.
    fn handle_add_mob(
        play: &mut Play,
        entity: EntityId,
        kind: i32,
        [x, y, z]: [f64; 3],
        y_rot: f32,
        x_rot: f32,
        data: &EntityData,
    ) {
        let Some(cl) = &mut play.level else { return };
        let Some(mut mob) = entity_io::new_by_id(kind, &cl.level) else {
            tracing::warn!("the server sent a mob of kind {kind}, which does not exist");
            return;
        };
        let Some(m) = mob.as_mob_mut() else {
            tracing::warn!("the server sent kind {kind} as a mob");
            return;
        };
        m.base_mut().id = entity;
        m.base_mut().abs_move_to(x, y, z, y_rot, x_rot);
        m.mob_mut().interpolate_only = true;
        cl.set_server_pos(entity, [x, y, z]);
        cl.put_entity(mob, entity);
        if !data.0.is_empty() {
            cl.level.with_entity(entity, |e, _| e.base_mut().entity_data.assign_values(&data.0));
        }
    }

    /// `handleAddEntity`: a vehicle, a projectile, TNT or a falling block. An arrow learns its shooter; the motion
    /// counts only when `data` is above 0 (a fireball's never: its motion is its push).
    #[allow(clippy::too_many_arguments, reason = "the packet's fields")]
    fn handle_add_entity(
        play: &mut Play,
        entity: EntityId,
        kind: i32,
        [x, y, z]: [f64; 3],
        y_rot: f32,
        x_rot: f32,
        mut data: i32,
        [xd, yd, zd]: [f64; 3],
    ) {
        let owner = (kind == object::ARROW && data > 0)
            .then(|| play.entity_ref(EntityId(data)).filter(|e| e.as_mob().is_some()).map(|e| e.id()))
            .flatten();
        let Some(cl) = &mut play.level else { return };
        let level = &cl.level;
        let e: Option<Box<dyn Entity>> = match kind {
            object::MINECART => Some(Box::new(Minecart::new(level, x, y, z, 0))),
            object::MINECART_CHEST => Some(Box::new(Minecart::new(level, x, y, z, 1))),
            object::MINECART_FURNACE => Some(Box::new(Minecart::new(level, x, y, z, 2))),
            object::FISHING_HOOK => Some(Box::new(FishingHook::new_at(level, x, y, z))),
            object::ARROW => {
                let mut arrow = Arrow::new_at(level, x, y, z);
                arrow.owner = owner;
                Some(Box::new(arrow))
            }
            object::SNOWBALL => Some(Box::new(Snowball::new_at(level, x, y, z))),
            object::FIREBALL => {
                data = 0;
                Some(Box::new(Fireball::new_at(level, x, y, z, xd, yd, zd)))
            }
            object::EGG => Some(Box::new(ThrownEgg::new_at(level, x, y, z))),
            object::BOAT => Some(Box::new(Boat::new(level, x, y, z))),
            object::PRIMED_TNT => Some(Box::new(PrimedTnt::new(level, x, y, z))),
            object::FALLING_SAND => Some(Box::new(FallingBlock::new(level, x, y, z, tile::SAND))),
            object::FALLING_GRAVEL => Some(Box::new(FallingBlock::new(level, x, y, z, tile::GRAVEL))),
            _ => None,
        };
        let Some(mut e) = e else {
            tracing::warn!("the server sent an entity of kind {kind}, which does not exist");
            return;
        };
        let b = e.base_mut();
        b.y_rot = y_rot;
        b.x_rot = x_rot;
        b.id = entity;
        cl.set_server_pos(entity, [x, y, z]);
        cl.put_entity(e, entity);
        if data > 0 {
            cl.level.with_entity(entity, |e, _| e.lerp_motion(xd, yd, zd));
        }
    }

    /// `handleMoveEntity`: the server's place moves by the delta; the entity goes there over three ticks, turning to
    /// the rotation sent, or keeping its own.
    fn handle_move_entity(
        play: &mut Play,
        entity: EntityId,
        delta: Option<pc_protocol::packet::Delta>,
        rot: Option<Rotation>,
    ) {
        if !play.has_entity(entity) {
            return;
        }
        let Some(cl) = &mut play.level else { return };
        let [mut x, mut y, mut z] = cl.server_pos(entity).unwrap_or_default();
        if let Some(d) = delta {
            x += d.xa;
            y += d.ya;
            z += d.za;
        }
        cl.set_server_pos(entity, [x, y, z]);
        cl.level.with_entity(entity, |e, level| {
            let (y_rot, x_rot) = rot.map_or((e.base().y_rot, e.base().x_rot), |r| (r.y_rot, r.x_rot));
            e.lerp_to(level, x, y, z, y_rot, x_rot, 3);
        });
    }

    /// `handleRidePacket`: the rider (the local player, if it is the one) gets on, or off when the other is unknown.
    fn handle_set_riding(play: &mut Play, rider: EntityId, ridden: Option<EntityId>) {
        let ridden = ridden.filter(|&r| play.has_entity(r));
        if !play.has_entity(rider) {
            return;
        }
        let Some(cl) = &mut play.level else { return };
        let level = &mut cl.level;
        let Some(mut r) = level.entities.take(rider) else { return };
        match ridden.and_then(|id| level.entities.take(id)) {
            Some(mut vehicle) => {
                entity_ride(level, &mut *r, Some(&mut *vehicle));
                level.entities.put_back(vehicle);
            }
            None => entity_ride(level, &mut *r, None),
        }
        level.entities.put_back(r);
    }

    /// `handleAnimate`: a player swings, any entity flinches, a player wakes or gets ready to tick.
    fn handle_animate(play: &mut Play, entity: EntityId, action: Animation) {
        play.with_entity(entity, |e, level| match action {
            Animation::SwingArm => {
                if let Some(p) = e.as_player_mut() {
                    p.player_mut().swing();
                }
            }
            Animation::Hurt => e.animate_hurt(),
            Animation::WakeUp => {
                if let Some(p) = e.as_player_mut() {
                    player_stop_sleep_in_bed(p, level, false, false, false);
                }
            }
            Animation::PrepareForTick => {
                if let Some(p) = e.as_player_mut() {
                    p.prepare_for_tick(level);
                }
            }
        });
    }

    /// `handleTakeItemEntity`: the pick-up's pop where the item was, and the item gone. WP18: the item flies to its
    /// taker (`TakeAnimationParticle`, from the item to the taker, or the local player when the taker is unknown).
    fn handle_take_item_entity(&mut self, play: &mut Play, item: EntityId, player: EntityId) {
        if !play.has_entity(item) {
            return;
        }
        let _taker =
            if play.entity_ref(player).is_some_and(|e| e.as_mob().is_some()) { Some(player) } else { play.player };
        let pitch = ((self.random.next_float() - self.random.next_float()) * 0.7 + 1.0) * 2.0;
        let Some(cl) = &mut play.level else { return };
        cl.level.with_entity(item, |e, level| level.play_sound_at(e, "random.pop", 0.2, pitch));
        cl.remove_entity_by_id(item);
    }

    /// `handleContainerSetSlot`: the stack on the cursor, a slot of the inventory, or of the open container. A hotbar
    /// slot that gains items pops.
    fn handle_container_set_slot(play: &mut Play, container: i32, slot: i32, item: Option<NetItem>) {
        if container == -1 {
            play.with_player(|p, _| p.inventory.carried = item.map(NetItem::to_stack));
        } else if container == 0 {
            Self::set_inventory_menu_item(play, slot, item, (36..45).contains(&slot));
        }
        // WP06: the open container's slot, when its id matches.
    }

    /// `inventoryMenu.setItem(slot, item)`, by the inventory menu's slots: 5 to 8 the armour (helmet first), 9 to 35
    /// the inventory, 36 to 44 the hotbar. WP06: the menu itself, with its crafting slots (0 to 4).
    fn set_inventory_menu_item(play: &mut Play, slot: i32, item: Option<NetItem>, pop: bool) {
        play.with_player(|p, _| {
            let inv = &mut p.inventory;
            let place = match slot {
                5..=8 => Some(&mut inv.armor[(8 - slot) as usize]),
                9..=35 => Some(&mut inv.items[slot as usize]),
                36..=44 => Some(&mut inv.items[(slot - 36) as usize]),
                _ => None,
            };
            let Some(place) = place else { return };
            let mut stack = item.map(NetItem::to_stack);
            if pop
                && let Some(s) = &mut stack
                && place.as_ref().is_none_or(|old| old.count < s.count)
            {
                s.pop_time = 5;
            }
            *place = stack;
        });
    }
}

/// `Explosion.addParticles(true)` on the client: the bang, each blown block's smoke from last to first, and the
/// block gone (put back unless the server confirms it). WP11: this is the body of `Explosion::add_particles` for the
/// client, until `pc_world::level::explosion` has it; WP18 draws the particles.
fn explode(level: &mut Level, x: f64, y: f64, z: f64, r: f32, to_blow: &[BlockPos]) {
    let pitch = (1.0 + (level.random.next_float() - level.random.next_float()) * 0.2) * 0.7;
    level.play_sound(x, y, z, "random.explode", 4.0, pitch);
    for tp in to_blow.iter().rev() {
        let (xt, yt, zt) = (tp.x, tp.y, tp.z);
        let t = level.get_tile(xt, yt, zt);
        let xa = xt as f64 + level.random.next_float() as f64;
        let ya = yt as f64 + level.random.next_float() as f64;
        let za = zt as f64 + level.random.next_float() as f64;
        let mut xd = xa - x;
        let mut yd = ya - y;
        let mut zd = za - z;
        let invdd = mth::sqrt_f64(xd * xd + yd * yd + zd * zd) as f64;
        xd /= invdd;
        yd /= invdd;
        zd /= invdd;
        let mut speed = 0.5 / (invdd / r as f64 + 0.1);
        speed *= (level.random.next_float() * level.random.next_float() + 0.3) as f64;
        xd *= speed;
        yd *= speed;
        zd *= speed;
        level.add_particle("explode", (xa + x) / 2.0, (ya + y) / 2.0, (za + z) / 2.0, xd, yd, zd);
        level.add_particle("smoke", xa, ya, za, xd, yd, zd);
        if t > 0
            && let Some(block) = blocks().get(t)
        {
            let data = level.get_data(xt, yt, zt);
            block.spawn_resources_odds(level, xt, yt, zt, data, 0.3);
            level.set_tile(xt, yt, zt, 0);
            block.was_exploded(level, xt, yt, zt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_show_b173s_lines() {
        assert_eq!(notice_message(LevelNotice::BedNotValid), Some("tile.bed.notValid"));
        assert_eq!(notice_message(LevelNotice::StartRaining), None);
        assert_eq!(notice_message(LevelNotice::StopRaining), None);
    }
}
