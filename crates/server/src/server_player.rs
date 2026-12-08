//! The player as the server keeps it (Java: `server.ServerPlayer`): a `Player` whose physics run when its client
//! reports a move ([`ServerPlayer::player_tick`]), whose level tick only times digging and sends what changed, and
//! which tells its client and the players who see it what happens to it.
//!
//! b1.7.3 reached the player's connection and the server from inside the player's methods. Here the player holds its
//! link and the [`Hub`](crate::hub::Hub); what needs the whole server (a change of dimension) is left as a flag for
//! the server to act on after the tick.
//!
//! Sleeping and riding started from inside `pc_world` (a bed's use, a minecart's interact) call the free functions,
//! not methods of this player, so the packets b1.7.3's overrides sent are sent when the server sees the state change
//! ([`ServerPlayer::sync_state`]), right after the packet or tick that changed it.
//!
//! The integrated server's player (singleplayer) differs where b1.7.3's singleplayer game did:
//! - it is placed as singleplayer placed it (at the spawn, pushed up out of blocks), not at a random place near it;
//! - nothing protects it for its first three seconds;
//! - its position in `level.dat` is at its eyes, as the single-player client saved it.

use crate::hub::{HubRef, dim_index};
use crate::player_view_map::tile_entity_packets_in;
use crate::server_game_mode::ServerGameMode;
use parking_lot::Mutex;
use pc_core::pos::ChunkPos;
use pc_core::{EntityId, mth};
use pc_nbt::CompoundTag;
use pc_protocol::packet::{Animation, ClientboundPacket, ContainerKind, NetItem, PlayerPosition, Rotation};
use pc_protocol::{BlockRegion, ServerLink};
use pc_world::block::blocks;
use pc_world::entity::entity::{Source, entity_check_fall_damage, entity_reset_pos, entity_ride};
use pc_world::entity::player::player::{player_drop, player_hurt, player_tick, with_open_menu};
use pc_world::entity::player::{Player, PlayerBase, PlayerStat};
use pc_world::entity::projectile::arrow::Arrow;
use pc_world::entity::{Entity, EntityKind, Mob};
use pc_world::inventory::abstract_container_menu::AbstractContainerMenu;
use pc_world::inventory::container::ContainerRef;
use pc_world::inventory::container_listener::ContainerListener;
use pc_world::inventory::container_menu::ContainerMenu;
use pc_world::inventory::crafting_menu::CraftingMenu;
use pc_world::inventory::furnace_menu::FurnaceMenu;
use pc_world::inventory::slot::SlotKind;
use pc_world::inventory::trap_menu::TrapMenu;
use pc_world::item::ItemStack;
use pc_world::item::map::MapItem;
use pc_world::level::Level;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// b1.7.3's eye height, `1.62F`, as the server added it.
pub const EYE_HEIGHT: f64 = 1.62f32 as f64;

/// How many chunks the integrated server sends a player each tick, at most: a view of 21 by 21 chunks in a second
/// and a half.
pub const INTEGRATED_CHUNKS_PER_TICK: usize = 16;

/// What the server's settings say about players.
#[derive(Clone, Copy, Debug)]
pub struct PlayerRules {
    /// The integrated server's player (singleplayer).
    pub integrated: bool,
    /// `pvp`: players may hurt each other.
    pub pvp: bool,
    /// `allow-nether`.
    pub allow_nether: bool,
    /// `allow-flight`.
    pub allow_flight: bool,
}

impl PlayerRules {
    /// Singleplayer's: a lone player who may go anywhere.
    pub fn integrated() -> Self {
        PlayerRules { integrated: true, pvp: true, allow_nether: true, allow_flight: true }
    }
}

/// What b1.7.3's `PlayerPacketListener` kept about the player's moves and clicks. It outlives a respawn, as the
/// listener did.
#[derive(Debug, Clone)]
pub struct MoveState {
    /// `positionAccepted`: false from a teleport until the client answers from the place it was sent to.
    pub position_accepted: bool,
    pub x_last: f64,
    pub y_last: f64,
    pub z_last: f64,
    /// `floatingTicks`.
    pub floating_ticks: i32,
    /// `rejectedClicks`: the last refused click of each container.
    pub rejected_clicks: HashMap<i32, i16>,
}

impl Default for MoveState {
    fn default() -> Self {
        MoveState {
            position_accepted: true,
            x_last: 0.0,
            y_last: 0.0,
            z_last: 0.0,
            floating_ticks: 0,
            rejected_clicks: HashMap::new(),
        }
    }
}

/// See the module docs.
pub struct ServerPlayer {
    pub player: PlayerBase,
    pub hub: HubRef,
    pub link: Arc<ServerLink>,
    pub game_mode: ServerGameMode,
    pub rules: PlayerRules,
    /// `sentHealth`.
    sent_health: i32,
    /// `joinProtection`: ticks left in which nothing hurts it.
    join_protection: i32,
    /// `sentEquipment`: what its viewers were told it holds (0) and wears (1 to 4).
    pub sent_equipment: [Option<ItemStack>; 5],
    container_counter: i32,
    /// `noSlotUpdates`: shared with its menus' listener.
    pub no_slot_updates: Arc<AtomicBool>,
    /// The cursor's stack, as its menus' listener reads it when a menu is first sent.
    carried_mirror: Arc<Mutex<Option<ItemStack>>>,
    pub moves: MoveState,
    /// Set when it stood in a portal long enough; the server moves it (`ServerPlayers.toggleDimension`).
    pub toggle_dimension_due: bool,
    /// What its client was last told of its sleep and its ride ([`Self::sync_state`]).
    seen_sleeping: bool,
    seen_riding: Option<EntityId>,
}

pc_world::entity_deref!(ServerPlayer, player, PlayerBase);

impl ServerPlayer {
    /// `new ServerPlayer(server, level, name, gameMode)`: placed near the spawn. The level's chunks round the spawn
    /// must be there (the server prepared them).
    pub fn new(level: &mut Level, name: &str, hub: HubRef, link: Arc<ServerLink>, rules: PlayerRules) -> Self {
        let mut player = PlayerBase::new(level, name);
        let mut sp = if rules.integrated {
            // Singleplayer: `new Player(level)` put it at the spawn, and `resetPos` pushed it up out of blocks, with
            // its place at its eyes. Its feet are where the server keeps it.
            player.height_offset = 1.62;
            let mut sp = Self::with_base(player, hub, link, rules);
            entity_reset_pos(&mut sp, level);
            sp.height_offset = 0.0;
            sp.foot_size = 0.0;
            let (x, y, z) = (sp.x, sp.bb.y0, sp.z);
            sp.set_pos(x, y, z);
            sp.join_protection = 0;
            sp
        } else {
            let spawn = level.get_shared_spawn_pos();
            let (mut x, mut y, mut z) = (spawn.x, spawn.y, spawn.z);
            if !level.dimension.has_ceiling {
                x += player.random.next_int_bounded(20) - 10;
                y = get_top_motion_block(level, x, z);
                z += player.random.next_int_bounded(20) - 10;
            }
            player.move_to(x as f64 + 0.5, y as f64, z as f64 + 0.5, 0.0, 0.0);
            player.foot_size = 0.0;
            player.height_offset = 0.0;
            Self::with_base(player, hub, link, rules)
        };
        sp.health = 20;
        sp
    }

    fn with_base(player: PlayerBase, hub: HubRef, link: Arc<ServerLink>, rules: PlayerRules) -> Self {
        ServerPlayer {
            player,
            hub,
            link,
            game_mode: ServerGameMode::new(),
            rules,
            sent_health: -99999999,
            join_protection: 60,
            sent_equipment: Default::default(),
            container_counter: 0,
            no_slot_updates: Arc::new(AtomicBool::new(false)),
            carried_mirror: Arc::new(Mutex::new(None)),
            moves: MoveState::default(),
            toggle_dimension_due: false,
            seen_sleeping: false,
            seen_riding: None,
        }
    }

    /// The player that respawns in this one's place (`ServerPlayers.respawn`): a new player with the same id, link
    /// and move state.
    pub fn respawned(old: &ServerPlayer, level: &mut Level) -> Self {
        let mut sp = ServerPlayer::new(level, &old.name, old.hub.clone(), old.link.clone(), old.rules);
        sp.player.mob.entity.id = old.id;
        sp.moves = old.moves.clone();
        sp
    }

    /// Sends a packet to its client.
    pub fn send(&self, packet: ClientboundPacket) {
        let _ = self.link.send(packet);
    }

    /// `listenToInventoryMenu`: the client gets the inventory, and its changes from now on.
    pub fn listen_to_inventory_menu(&mut self, level: &mut Level) {
        let listener = self.menu_listener();
        *self.carried_mirror.lock() = self.inventory.carried.clone();
        if let Some(mut menu) = self.player.inventory_menu.take() {
            menu.add_slot_listener(listener, self, level);
            self.player.inventory_menu = Some(menu);
        }
    }

    fn menu_listener(&self) -> Box<dyn ContainerListener> {
        Box::new(MenuListener {
            link: self.link.clone(),
            no_slot_updates: self.no_slot_updates.clone(),
            carried: self.carried_mirror.clone(),
        })
    }

    /// `getEquipment(slot)`: what it holds (0) or wears (1 to 4).
    pub fn get_equipment(&self, slot: usize) -> Option<&ItemStack> {
        if slot == 0 { self.inventory.get_selected() } else { self.inventory.armor[slot - 1].as_ref() }
    }

    /// The open menu's id: the container's, or the inventory's 0.
    pub fn container_id(&self) -> i32 {
        self.container_menu.as_ref().map_or(0, |m| m.container_id)
    }

    /// `containerMenu.broadcastChanges()`.
    pub fn broadcast_menu_changes(&mut self, level: &mut Level) {
        with_open_menu(self, level, |menu, p, level| menu.broadcast_changes(p, level));
    }

    /// `playerTick(sendChunks)`: the player's physics (b1.7.3's `Player.tick`), map data, one chunk if the link is
    /// not behind, the portal, and its health if it changed.
    pub fn player_tick(&mut self, level: &mut Level, send_chunks: bool) {
        player_tick(self, level);

        for slot in 0..40 {
            if self.link.delayed_count() > 2 {
                break;
            }
            let Some(mut item) = self.inventory_slot(slot).cloned() else { continue };
            if !pc_world::item::registry::items().get(item.id).is_some_and(|i| i.is_mirrored_art()) {
                continue;
            }
            if let Some(data) = MapItem::get_data(&mut item, level, self) {
                self.send(ClientboundPacket::ItemData { item: item.id, aux: item.get_aux_value(), data });
            }
            // `getSavedData` may have given the map its number.
            self.set_inventory_slot(slot, Some(item));
        }

        // b1.7.3 sent `unsentChunks[0]`, one a tick while fewer than 4 slow packets waited: its view map made every
        // chunk the moment it was seen. Here a chunk may still be on its way from the background, so the first one
        // that is there goes, and the others wait their turn. Singleplayer's world was all there at once: the
        // integrated server sends up to `INTEGRATED_CHUNKS_PER_TICK` a tick, while the client keeps up.
        let (per_tick, waiting) = if self.rules.integrated { (INTEGRATED_CHUNKS_PER_TICK, 16) } else { (1, 4) };
        for _ in 0..per_tick {
            if !send_chunks || self.link.delayed_count() >= waiting {
                break;
            }
            let next = {
                let mut hub = self.hub.lock();
                hub.player_mut(self.id).and_then(|p| {
                    let i = p.unsent_chunks.iter().position(|c| level.has_chunk(c.x, c.z))?;
                    Some(p.unsent_chunks.remove(i))
                })
            };
            let Some(pos) = next else { break };
            send_chunk(&self.link, level, pos);
        }

        if self.is_inside_portal {
            if self.rules.allow_nether {
                if self.container_menu.is_some() {
                    self.close_container(level);
                }
                if self.riding.is_some() {
                    // `ride(riding)`: getting on what it rides gets it off.
                    entity_ride(level, self, None);
                } else {
                    self.portal_time += 0.0125;
                    if self.portal_time >= 1.0 {
                        self.portal_time = 1.0;
                        self.changing_dimension_delay = 10;
                        self.toggle_dimension_due = true;
                    }
                }
                self.is_inside_portal = false;
            }
        } else {
            if self.portal_time > 0.0 {
                self.portal_time -= 0.05;
            }
            if self.portal_time < 0.0 {
                self.portal_time = 0.0;
            }
        }
        if self.changing_dimension_delay > 0 {
            self.changing_dimension_delay -= 1;
        }

        if self.health != self.sent_health {
            self.send(ClientboundPacket::SetHealth { health: self.health });
            self.sent_health = self.health;
        }
        self.sync_state(level);
    }

    fn inventory_slot(&self, slot: usize) -> Option<&ItemStack> {
        if slot < 36 { self.inventory.items[slot].as_ref() } else { self.inventory.armor[slot - 36].as_ref() }
    }

    fn set_inventory_slot(&mut self, slot: usize, item: Option<ItemStack>) {
        if slot < 36 {
            self.inventory.items[slot] = item;
        } else {
            self.inventory.armor[slot - 36] = item;
        }
    }

    /// `resetSentHealth`.
    pub fn reset_sent_health(&mut self) {
        self.sent_health = -99999999;
    }

    /// `PlayerPacketListener.setPosition(x, y, z, yRot, xRot)`: puts the player there and tells its client, whose
    /// moves count again once it answers from there.
    pub fn set_position(&mut self, x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32) {
        self.moves.position_accepted = false;
        self.moves.x_last = x;
        self.moves.y_last = y;
        self.moves.z_last = z;
        self.abs_move_to(x, y, z, y_rot, x_rot);
        self.send(ClientboundPacket::MovePlayer {
            pos: Some(PlayerPosition { x, y: y + EYE_HEIGHT, y_view: y, z }),
            rot: Some(Rotation { y_rot, x_rot }),
            on_ground: false,
        });
    }

    /// Teleports the player where it is now (`setPosition(x, y, z, yRot, xRot)`).
    pub fn set_position_here(&mut self) {
        let (x, y, z, y_rot, x_rot) = (self.x, self.y, self.z, self.y_rot, self.x_rot);
        self.set_position(x, y, z, y_rot, x_rot);
    }

    /// The packets b1.7.3's `startSleepInBed`, `stopSleepInBed` and `ride` overrides sent, for changes made by code
    /// that called the free functions.
    pub fn sync_state(&mut self, level: &mut Level) {
        let _ = level;
        let sleeping = self.player_is_sleeping;
        if sleeping != self.seen_sleeping {
            self.seen_sleeping = sleeping;
            if sleeping {
                // `startSleepInBed` gave OK.
                let bed = self.bed_position.unwrap_or_else(|| {
                    pc_core::pos::BlockPos::new(mth::floor_f64(self.x), mth::floor_f64(self.y), mth::floor_f64(self.z))
                });
                let packet = ClientboundPacket::UseBed { entity: self.id, x: bed.x, y: bed.y, z: bed.z };
                self.hub.lock().send_to_viewers(self.dimension, self.id, packet.clone());
                self.set_position_here();
                self.send(packet);
            } else {
                self.woke_up();
            }
        }
        let riding = self.riding;
        if riding != self.seen_riding {
            self.seen_riding = riding;
            self.send(ClientboundPacket::SetRiding { rider: self.id, ridden: riding });
            self.set_position_here();
        }
    }

    /// The end of `stopSleepInBed`: the wake-up to viewers and self (sent before the wake in b1.7.3, while the
    /// player still lay; the packet carries no place), and the teleport.
    fn woke_up(&mut self) {
        self.hub.lock().send_to_viewers_and_self(
            self.dimension,
            self.id,
            ClientboundPacket::Animate { entity: self.id, action: Animation::WakeUp },
        );
        self.set_position_here();
    }

    /// `stopSleepInBed(forcefulWakeUp, updateLevelList, saveRespawnPoint)`.
    pub fn stop_sleep_in_bed(
        &mut self,
        level: &mut Level,
        forceful_wake_up: bool,
        update_level_list: bool,
        save_respawn_point: bool,
    ) {
        let was_sleeping = self.player_is_sleeping;
        pc_world::entity::player::player::player_stop_sleep_in_bed(
            self,
            level,
            forceful_wake_up,
            update_level_list,
            save_respawn_point,
        );
        if was_sleeping {
            self.seen_sleeping = false;
            self.woke_up();
        } else {
            self.set_position_here();
        }
    }

    /// `swing()`: the arm's swing, shown to the viewers.
    pub fn swing(&mut self) {
        if !self.swinging {
            self.swing_time = -1;
            self.swinging = true;
            self.hub.lock().send_to_viewers(
                self.dimension,
                self.id,
                ClientboundPacket::Animate { entity: self.id, action: Animation::SwingArm },
            );
        }
    }

    /// `checkPlayerFallDamage(ya, onGround)`: the fall the client reported.
    pub fn check_player_fall_damage(&mut self, level: &mut Level, ya: f64, on_ground: bool) {
        entity_check_fall_damage(self, level, ya, on_ground);
    }

    /// `leaveAll()`: off what it rides, its rider off it, out of bed.
    pub fn leave_all(&mut self, level: &mut Level) {
        if self.riding.is_some() {
            entity_ride(level, self, None);
        }
        if let Some(rider) = self.rider {
            level.with_entity(rider, |r, level| entity_ride(level, r, None));
            self.rider = None;
        }
        if self.player_is_sleeping {
            self.stop_sleep_in_bed(level, true, false, false);
        }
        self.sync_state(level);
    }

    /// `sendCarried()`.
    pub fn send_carried(&self) {
        if !self.no_slot_updates.load(Ordering::Relaxed) {
            self.send(ClientboundPacket::ContainerSetSlot {
                container: -1,
                slot: -1,
                item: NetItem::of(self.inventory.carried.as_ref()),
            });
        }
    }

    /// `refreshContainer(menu, items)`: every slot of the open menu, then the cursor.
    pub fn refresh_container(&self, container: i32, items: &[Option<ItemStack>]) {
        self.send(ClientboundPacket::ContainerSetContent {
            container,
            items: items.iter().map(|i| NetItem::of(i.as_ref())).collect(),
        });
        self.send(ClientboundPacket::ContainerSetSlot {
            container: -1,
            slot: -1,
            item: NetItem::of(self.inventory.carried.as_ref()),
        });
    }

    /// `doCloseContainer()`: the open menu hears it closed, and the inventory's is open again.
    pub fn do_close_container(&mut self, level: &mut Level) {
        if let Some(mut menu) = self.player.container_menu.take() {
            menu.removed(self, level);
        } else if let Some(mut menu) = self.player.inventory_menu.take() {
            menu.removed(self, level);
            self.player.inventory_menu = Some(menu);
        }
    }

    fn next_container_counter(&mut self) {
        self.container_counter = self.container_counter % 100 + 1;
    }

    /// Opens a menu: the client is told (`ContainerOpen`), and the menu sends it every slot.
    fn open_menu(
        &mut self,
        level: &mut Level,
        kind: ContainerKind,
        title: String,
        size: i32,
        mut menu: AbstractContainerMenu,
    ) {
        self.next_container_counter();
        self.send(ClientboundPacket::ContainerOpen { container: self.container_counter, kind, title, size });
        menu.container_id = self.container_counter;
        let listener = self.menu_listener();
        *self.carried_mirror.lock() = self.inventory.carried.clone();
        menu.add_slot_listener(listener, self, level);
        self.player.container_menu = Some(Box::new(menu));
    }

    /// `displayClientMessage(id)` as b1.7.3's server sent it: the English line, in chat.
    fn client_message(id: &str) -> String {
        match id {
            "tile.bed.occupied" => "This bed is occupied".to_owned(),
            "tile.bed.noSleep" => "You can only sleep at night".to_owned(),
            "tile.bed.notSafe" => "You may not rest now, there are monsters nearby".to_owned(),
            "tile.bed.notValid" => "Your home bed was missing or obstructed".to_owned(),
            other => other.to_owned(),
        }
    }

    /// The player's tag for `level.dat` (singleplayer's), with its place at its eyes as the single-player client
    /// kept it.
    pub fn save_for_level_dat(&self) -> CompoundTag {
        let mut tag = CompoundTag::new();
        self.as_entity().save_without_id(&mut tag);
        tag.put_list(
            "Pos",
            pc_world::entity::EntityBase::new_double_list(&[
                self.x,
                self.y + EYE_HEIGHT + self.y_slide_offset as f64,
                self.z,
            ]),
        );
        tag
    }

    /// Loads the player from `level.dat`'s tag (singleplayer's, its place at its eyes).
    pub fn load_from_level_dat(&mut self, tag: &CompoundTag) {
        self.as_entity_mut().load(tag);
        let (x, y, z) = (self.x, self.y - EYE_HEIGHT, self.z);
        self.yo = y;
        self.y_old = y;
        self.set_pos(x, y, z);
    }
}

/// A chunk's blocks, then its block entities, to one client.
pub fn send_chunk(link: &ServerLink, level: &mut Level, pos: ChunkPos) {
    let (x, z) = (pos.x * 16, pos.z * 16);
    let _ = link.send(ClientboundPacket::BlockRegion(Arc::new(BlockRegion::capture(level, x, 0, z, 16, 128, 16))));
    for packet in tile_entity_packets_in(level, x, 0, z, x + 16, 128, z + 16) {
        let _ = link.send(packet);
    }
}

/// `level.getTopMotionBlock(x, z)`: the place above the highest block that stops movement in the column, or -1.
pub fn get_top_motion_block(level: &Level, x: i32, z: i32) -> i32 {
    for y in (1..=127).rev() {
        let t = level.get_tile(x, y, z);
        if t != 0 && blocks().block(t).material().blocks_motion() {
            return y + 1;
        }
    }
    -1
}

/// The player as its open menus' listener (`ServerPlayer implements ContainerListener`).
struct MenuListener {
    link: Arc<ServerLink>,
    no_slot_updates: Arc<AtomicBool>,
    carried: Arc<Mutex<Option<ItemStack>>>,
}

impl ContainerListener for MenuListener {
    fn refresh_container(&mut self, menu: &AbstractContainerMenu, items: &[Option<ItemStack>]) {
        let _ = self.link.send(ClientboundPacket::ContainerSetContent {
            container: menu.container_id,
            items: items.iter().map(|i| NetItem::of(i.as_ref())).collect(),
        });
        let carried = self.carried.lock().clone();
        let _ = self.link.send(ClientboundPacket::ContainerSetSlot {
            container: -1,
            slot: -1,
            item: NetItem::of(carried.as_ref()),
        });
    }

    fn slot_changed(&mut self, menu: &AbstractContainerMenu, slot_index: i32, item: Option<&ItemStack>) {
        if menu.get_slot(slot_index).is_some_and(|s| s.kind == SlotKind::Result) {
            return;
        }
        if !self.no_slot_updates.load(Ordering::Relaxed) {
            let _ = self.link.send(ClientboundPacket::ContainerSetSlot {
                container: menu.container_id,
                slot: slot_index,
                item: NetItem::of(item),
            });
        }
    }

    fn set_container_data(&mut self, menu: &AbstractContainerMenu, id: i32, value: i32) {
        let _ = self.link.send(ClientboundPacket::ContainerSetData { container: menu.container_id, id, value });
    }
}

impl Entity for ServerPlayer {
    pc_world::entity_common!(EntityKind::Player);
    pc_world::entity_as_player!();

    /// `tick()`: the level's tick of the player times its digging and sends what changed; its physics run when its
    /// client reports a move.
    fn tick(&mut self, level: &mut Level) {
        let mut game_mode = std::mem::take(&mut self.game_mode);
        game_mode.tick(self, level);
        self.game_mode = game_mode;
        self.join_protection -= 1;
        self.broadcast_menu_changes(level);
        for slot in 0..5 {
            let item = self.get_equipment(slot).cloned();
            // b1.7.3 compared the stacks' identity; a stack is a value here, so any change in it counts.
            if !same_stack(item.as_ref(), self.sent_equipment[slot].as_ref()) {
                self.hub.lock().send_to_viewers(
                    self.dimension,
                    self.id,
                    ClientboundPacket::SetEquippedItem {
                        entity: self.id,
                        slot: slot as i32,
                        item: NetItem::of(item.as_ref()),
                    },
                );
                self.sent_equipment[slot] = item;
            }
        }
        self.sync_state(level);
    }

    /// `hurt(source, dmg)`: not while it has just joined, and not by players or their arrows without PvP.
    fn hurt(&mut self, level: &mut Level, source: Source<'_>, damage: i32) -> bool {
        if self.join_protection > 0 {
            return false;
        }
        if !self.rules.pvp
            && let Source::Entity(e) = &source
        {
            if e.is_player() {
                return false;
            }
            if let Some(arrow) = e.as_any().downcast_ref::<Arrow>()
                && arrow.owner.is_some_and(|o| level.players.contains(&o))
            {
                return false;
            }
        }
        player_hurt(self, level, source, damage)
    }

    /// The server's player's place is its feet; its eyes are 1.62 up.
    fn get_head_height(&self) -> f32 {
        1.62
    }

    /// `checkFallDamage`: the client reports falls ([`ServerPlayer::check_player_fall_damage`]).
    fn check_fall_damage(&mut self, level: &mut Level, ya: f64, on_ground: bool) {
        let _ = (level, ya, on_ground);
    }
}

impl Mob for ServerPlayer {
    pc_world::mob_common!();

    /// `die(source)`: b1.7.3's server only threw out the inventory. The death counts as singleplayer's did
    /// (docs/reports/WP22.md).
    fn die(&mut self, level: &mut Level, source: Source<'_>) {
        let _ = source;
        // `inventory.dropAll()`.
        for i in 0..36 {
            if let Some(item) = self.inventory.items[i].take() {
                player_drop(self, level, Some(item), true);
            }
        }
        for i in 0..4 {
            if let Some(item) = self.inventory.armor[i].take() {
                player_drop(self, level, Some(item), true);
            }
        }
        self.award_stat(PlayerStat::Deaths, 1);
    }
}

impl Player for ServerPlayer {
    fn player(&self) -> &PlayerBase {
        &self.player
    }

    fn player_mut(&mut self) -> &mut PlayerBase {
        &mut self.player
    }

    fn prepare_for_tick(&mut self, level: &mut Level) {
        let _ = level;
    }

    /// `closeContainer()`: the client is told, then the menu closes.
    fn close_container(&mut self, level: &mut Level) {
        self.send(ClientboundPacket::ContainerClose { container: self.container_id() });
        self.do_close_container(level);
    }

    fn open_container(&mut self, level: &mut Level, name: &str, size: i32, container: ContainerRef) {
        self.open_menu(level, ContainerKind::Chest, name.to_owned(), size, ContainerMenu::with_size(container, size));
    }

    fn start_crafting(&mut self, level: &mut Level, x: i32, y: i32, z: i32) {
        self.open_menu(level, ContainerKind::Workbench, "Crafting".to_owned(), 9, CraftingMenu::new(x, y, z));
    }

    fn open_furnace(&mut self, level: &mut Level, furnace: ContainerRef) {
        let size = furnace.get_container_size(level);
        self.open_menu(level, ContainerKind::Furnace, "Furnace".to_owned(), size, FurnaceMenu::new(furnace));
    }

    fn open_trap(&mut self, level: &mut Level, trap: ContainerRef) {
        let size = trap.get_container_size(level);
        self.open_menu(level, ContainerKind::Dispenser, "Trap".to_owned(), size, TrapMenu::new(trap));
    }

    /// `take(entity, count)`: the viewers of an item or arrow see this player pick it up.
    fn take(&mut self, level: &mut Level, e: EntityId, org_count: i32) {
        let _ = org_count;
        if let Some(taken) = level.entities.get(e)
            && !taken.base().removed
            && matches!(taken.kind(), EntityKind::Item | EntityKind::Arrow)
        {
            self.hub.lock().send_to_viewers(
                self.dimension,
                e,
                ClientboundPacket::TakeItemEntity { item: e, player: self.id },
            );
        }
        self.broadcast_menu_changes(level);
    }

    fn respawn(&mut self, level: &mut Level) {
        let _ = level;
    }

    fn display_client_message(&mut self, message_id: &str) {
        self.send(ClientboundPacket::Chat { message: Self::client_message(message_id) });
    }

    /// `awardStat(stat, count)`: the stats the server counts go to the client.
    fn award_stat(&mut self, stat: PlayerStat, count: i32) {
        if let Some((stat, amount)) = pc_world::stats::increase_stat_for(stat, count) {
            self.send(ClientboundPacket::IncreaseStat { stat, amount });
        }
    }

    fn is_pvp_on(&self) -> bool {
        self.rules.pvp
    }

    /// `setDefaultHeadHeight`: its place stays at its feet.
    fn set_default_head_height(&mut self) {
        self.height_offset = 0.0;
    }
}

/// Whether two stacks are the same item, count and damage.
pub fn same_stack(a: Option<&ItemStack>, b: Option<&ItemStack>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.id == b.id && a.count == b.count && a.get_aux_value() == b.get_aux_value(),
        _ => false,
    }
}

/// The index of a dimension's tracker, for code that has only the player.
pub fn tracker_index(p: &ServerPlayer) -> usize {
    dim_index(p.dimension)
}
