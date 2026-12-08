//! What the server does with a logged-in player's packets (Java: `server.PlayerPacketListener`).
//!
//! The player lives in its level's entity arena; each handler takes it out, acts, and puts it back. The state b1.7.3's
//! listener kept (whether the last teleport was answered, the last good place, floating ticks, refused clicks) is
//! [`MoveState`](crate::server_player::MoveState), on the player.
//!
//! Singleplayer ([`ServerKind::Integrated`](crate::server::ServerKind)) checks nothing of the player's moves, as the
//! single-player game had no server to check them: no kicks, no putting the player back. The spawn is not protected.

use crate::command::CommandIssuer;
use crate::player_view_map::tile_update;
use crate::server::MinecraftServer;
use crate::server_level::ServerLevel;
use crate::server_player::{EYE_HEIGHT, ServerPlayer};
use pc_core::{EntityId, mth};
use pc_protocol::LinkError;
use pc_protocol::packet::{
    Animation, ClientboundPacket, InteractAction, NetItem, PlayerAction, PlayerCommand, PlayerPosition, Rotation,
    ServerboundPacket,
};
use pc_world::block_entity::sign::SignBlockEntity;
use pc_world::entity::Entity;
use pc_world::entity::entity::entity_ride;
use pc_world::entity::mob::mob_can_see;
use pc_world::entity::player::player::{player_attack, player_drop_selected, player_interact, with_open_menu};
use pc_world::inventory::slot::SlotContainer;
use std::sync::atomic::Ordering;

/// The most packets a player's connection handles in one tick (b1.7.3's `Connection.tick`: 100, and one more by its
/// `>=`).
pub const PACKETS_PER_TICK: usize = 101;

/// Reads what arrived from player `i` since the last tick, up to [`PACKETS_PER_TICK`].
pub fn handle_packets(server: &mut MinecraftServer, i: usize) {
    for _ in 0..PACKETS_PER_TICK {
        if server.connections[i].gone {
            return;
        }
        let packet = match server.connections[i].link.try_recv() {
            Ok(Some(packet)) => packet,
            Ok(None) => return,
            Err(LinkError::Closed) => {
                let reason = server.connections[i].link.close_reason().unwrap_or_default();
                server.player_left(i, &reason);
                return;
            }
        };
        handle(server, i, packet);
    }
}

/// Runs `f` on player `i`, taken out of its level. `None` if it is not there.
fn with_player<R>(
    server: &mut MinecraftServer,
    i: usize,
    f: impl FnOnce(&mut ServerPlayer, &mut ServerLevel) -> R,
) -> Option<R> {
    let (id, dimension) = (server.connections[i].id, server.connections[i].dimension);
    let li = server.level_index(dimension);
    server.share_with(li);
    let sl = &mut server.levels[li];
    let mut e = sl.level.entities.take(id)?;
    let r = e.downcast_mut::<ServerPlayer>().map(|sp| f(sp, sl));
    sl.level.entities.put_back(e);
    r
}

fn handle(server: &mut MinecraftServer, i: usize, packet: ServerboundPacket) {
    match packet {
        ServerboundPacket::KeepAlive { .. } => {}
        ServerboundPacket::Disconnect { .. } => {
            // `handleDisconnect`: the connection closes, and `onDisconnect` lets the player go.
            server.connections[i].link.close("disconnect.quitting");
            server.player_left(i, "disconnect.quitting");
        }
        ServerboundPacket::Chat { message } => handle_chat(server, i, &message),
        ServerboundPacket::MovePlayer { pos, rot, on_ground } => {
            handle_move_player(server, i, pos, rot, on_ground);
            // The portal's `toggleDimension`, which Java called from inside the player's tick.
            if with_player(server, i, |sp, _| std::mem::take(&mut sp.toggle_dimension_due)) == Some(true) {
                server.toggle_dimension(i);
            }
        }
        ServerboundPacket::Input { xa, ya, jumping, sneaking, x_rot, y_rot } => {
            with_player(server, i, |sp, _| {
                // `setInput`.
                sp.xxa = xa;
                sp.yya = ya;
                sp.jumping = jumping;
                sp.set_sneaking(sneaking);
                sp.x_rot = x_rot;
                sp.y_rot = y_rot;
            });
        }
        ServerboundPacket::PlayerAction { action, x, y, z, face } => {
            handle_player_action(server, i, action, x, y, z, face)
        }
        ServerboundPacket::UseItem { x, y, z, face, item } => handle_use_item(server, i, x, y, z, face, item),
        ServerboundPacket::SetCarriedItem { slot } => {
            with_player(server, i, |sp, _| {
                // b1.7.3 let slot 9 through (`<= getSelectionSize()`).
                if (0..=9).contains(&slot) {
                    sp.inventory.selected = slot;
                } else {
                    tracing::warn!("{} tried to set an invalid carried item", sp.name);
                }
            });
        }
        ServerboundPacket::Interact { target, action, .. } => handle_interact(server, i, target, action),
        ServerboundPacket::Animate { action, .. } => {
            if action == Animation::SwingArm {
                with_player(server, i, |sp, _| sp.swing());
            }
        }
        ServerboundPacket::PlayerCommand { action, .. } => {
            with_player(server, i, |sp, sl| match action {
                PlayerCommand::StartSneaking => sp.set_sneaking(true),
                PlayerCommand::StopSneaking => sp.set_sneaking(false),
                PlayerCommand::StopSleeping => {
                    sp.stop_sleep_in_bed(&mut sl.level, false, true, true);
                    sp.moves.position_accepted = false;
                }
            });
        }
        ServerboundPacket::Respawn { .. } => {
            let dead = with_player(server, i, |sp, _| sp.health <= 0).unwrap_or(false);
            if dead {
                server.respawn(i, 0);
            }
        }
        ServerboundPacket::ContainerClose { .. } => {
            with_player(server, i, |sp, sl| sp.do_close_container(&mut sl.level));
        }
        ServerboundPacket::ContainerClick { container, slot, button, uid, shift_down, item } => {
            with_player(server, i, |sp, sl| {
                handle_container_click(sp, sl, container, slot, button, uid, shift_down, item)
            });
        }
        ServerboundPacket::ContainerAck { container, uid, .. } => {
            with_player(server, i, |sp, _| {
                let id = sp.container_id();
                if sp.moves.rejected_clicks.get(&id) == Some(&uid) && id == container {
                    let player = sp.id;
                    if let Some(menu) = open_menu_mut(sp)
                        && !menu.is_synched(player)
                    {
                        menu.set_synched(player, true);
                    }
                }
            });
        }
        ServerboundPacket::SignUpdate { x, y, z, lines } => {
            with_player(server, i, |sp, sl| handle_sign_update(sp, sl, x, y, z, lines));
        }
        ServerboundPacket::Pause { paused } => {
            if server.is_integrated() {
                server.paused = paused;
            }
        }
        // The effects screen's world effects and its items: singleplayer's only, as the screen opened only offline.
        ServerboundPacket::Effect { effect } => {
            if server.is_integrated() {
                let mut random = crate::effects::new_random();
                with_player(server, i, |sp, sl| crate::effects::apply(effect, sp, sl, &mut random));
            } else {
                tracing::debug!("{} asked for an effect on a server", server.connections[i].name);
            }
        }
        ServerboundPacket::GiveItem { item } => {
            if server.is_integrated() {
                with_player(server, i, |sp, sl| crate::effects::give(item.to_stack(), sp, sl));
            } else {
                tracing::debug!("{} asked for an item on a server", server.connections[i].name);
            }
        }
        ServerboundPacket::Hello { .. } => {
            tracing::warn!("{} sent a login packet while playing", server.connections[i].name);
            server.disconnect(i, "Protocol error, unexpected packet");
        }
    }
}

/// The open menu: the container's, or the inventory's.
fn open_menu_mut(
    sp: &mut ServerPlayer,
) -> Option<&mut pc_world::inventory::abstract_container_menu::AbstractContainerMenu> {
    if sp.player.container_menu.is_some() {
        sp.player.container_menu.as_deref_mut()
    } else {
        sp.player.inventory_menu.as_deref_mut()
    }
}

/// What a move asks of the server once the player is back in its level.
enum AfterMove {
    Nothing,
    /// The player moved: the view map follows.
    Moved,
    /// Riding: the mount ticks, the player is put on it, the view map follows, then the level ticks the player.
    Riding(EntityId),
    /// Sleeping: the level ticks the player.
    Sleeping,
    Kick(&'static str),
}

/// `handleMovePlayer(packet)`.
fn handle_move_player(
    server: &mut MinecraftServer,
    i: usize,
    pos: Option<PlayerPosition>,
    rot: Option<Rotation>,
    on_ground: bool,
) {
    let integrated = server.is_integrated();
    let allow_flight = server.options.rules.allow_flight;
    let after = with_player(server, i, |sp, sl| {
        let level = &mut sl.level;
        if !sp.moves.position_accepted
            && let Some(p) = pos
        {
            let y_diff = p.y - sp.moves.y_last;
            if p.x == sp.moves.x_last && y_diff * y_diff < 0.01 && p.z == sp.moves.z_last {
                sp.moves.position_accepted = true;
            }
        }
        if !sp.moves.position_accepted {
            return AfterMove::Nothing;
        }

        if let Some(mount) = sp.riding {
            let (mut y_rot, mut x_rot) = (sp.y_rot, sp.x_rot);
            if let Some(m) = level.entities.get(mount) {
                m.position_rider(sp);
            }
            let (xp, yp, zp) = (sp.x, sp.y, sp.z);
            let (mut xa, mut za) = (0.0, 0.0);
            if let Some(r) = rot {
                y_rot = r.y_rot;
                x_rot = r.x_rot;
            }
            if let Some(p) = pos
                && p.y_view == -999.0
                && p.y == -999.0
            {
                xa = p.x;
                za = p.z;
            }
            sp.on_ground = on_ground;
            sp.player_tick(level, true);
            sp.move_(level, xa, 0.0, za);
            sp.abs_move_to(xp, yp, zp, y_rot, x_rot);
            sp.xd = xa;
            sp.zd = za;
            return AfterMove::Riding(mount);
        }

        if sp.player_is_sleeping {
            sp.player_tick(level, true);
            let (x, y, z, y_rot, x_rot) = (sp.moves.x_last, sp.moves.y_last, sp.moves.z_last, sp.y_rot, sp.x_rot);
            sp.abs_move_to(x, y, z, y_rot, x_rot);
            return AfterMove::Sleeping;
        }

        let start_y = sp.y;
        sp.moves.x_last = sp.x;
        sp.moves.y_last = sp.y;
        sp.moves.z_last = sp.z;
        let (mut xt, mut yt, mut zt) = (sp.x, sp.y, sp.z);
        let (mut y_rot, mut x_rot) = (sp.y_rot, sp.x_rot);
        // The client sends its feet as `y` and its eyes as `y_view` (`pc_protocol`'s note on the position).
        let pos = pos.filter(|p| !(p.y_view == -999.0 && p.y == -999.0));
        if let Some(p) = pos {
            xt = p.x;
            yt = p.y;
            zt = p.z;
            let stance = p.y_view - p.y;
            if !sp.player_is_sleeping && !(0.1..=1.65).contains(&stance) {
                tracing::warn!("{} had an illegal stance: {stance}", sp.name);
                if !integrated {
                    return AfterMove::Kick("Illegal stance");
                }
            }
            if p.x.abs() > 3.2E7 || p.z.abs() > 3.2E7 {
                return AfterMove::Kick("Illegal position");
            }
        }
        if let Some(r) = rot {
            y_rot = r.y_rot;
            x_rot = r.x_rot;
        }
        sp.player_tick(level, true);
        sp.y_slide_offset = 0.0;
        let (xl, yl, zl) = (sp.moves.x_last, sp.moves.y_last, sp.moves.z_last);
        sp.abs_move_to(xl, yl, zl, y_rot, x_rot);
        if !sp.moves.position_accepted {
            // The tick sent the player somewhere (a bed, a mount).
            return AfterMove::Nothing;
        }

        if integrated {
            // Singleplayer: where the client says.
            sp.abs_move_to(xt, yt, zt, y_rot, x_rot);
            sp.on_ground = on_ground;
            sp.check_player_fall_damage(level, sp.y - start_y, on_ground);
            return AfterMove::Moved;
        }

        let mut xa = xt - sp.x;
        let mut ya = yt - sp.y;
        let mut za = zt - sp.z;
        let dist = xa * xa + ya * ya + za * za;
        if dist > 100.0 {
            tracing::warn!("{} moved too quickly!", sp.name);
            return AfterMove::Kick("You moved too quickly :( (Hacking?)");
        }
        let r = 0.0625f32 as f64;
        let old_ok = level.get_cubes(sp, &sp.bb.shrink(r, r, r)).is_empty();
        sp.move_(level, xa, ya, za);
        xa = xt - sp.x;
        ya = yt - sp.y;
        // b1.7.3's test is always true, so the height never counts as wrong.
        if ya > -0.5 || ya < 0.5 {
            ya = 0.0;
        }
        za = zt - sp.z;
        let dist = xa * xa + ya * ya + za * za;
        let mut fail = false;
        if dist > 0.0625 && !sp.player_is_sleeping {
            fail = true;
            tracing::warn!("{} moved wrongly! Got {xt}, {yt}, {zt}; expected {}, {}, {}", sp.name, sp.x, sp.y, sp.z);
        }
        sp.abs_move_to(xt, yt, zt, y_rot, x_rot);
        let new_ok = level.get_cubes(sp, &sp.bb.shrink(r, r, r)).is_empty();
        if old_ok && (fail || !new_ok) && !sp.player_is_sleeping {
            sp.set_position(xl, yl, zl, y_rot, x_rot);
            return AfterMove::Nothing;
        }
        let bb = sp.bb.grow(r, r, r).expand(0.0, -0.55, 0.0);
        if allow_flight || contains_any_tile(level, &bb) {
            sp.moves.floating_ticks = 0;
        } else if ya >= -0.03125 {
            sp.moves.floating_ticks += 1;
            if sp.moves.floating_ticks > 80 {
                tracing::warn!("{} was kicked for floating too long!", sp.name);
                return AfterMove::Kick("Flying is not enabled on this server");
            }
        }
        sp.on_ground = on_ground;
        let ya = sp.y - start_y;
        sp.check_player_fall_damage(level, ya, on_ground);
        AfterMove::Moved
    });
    let Some(after) = after else { return };
    let (id, dimension) = (server.connections[i].id, server.connections[i].dimension);
    let li = server.level_index(dimension);
    match after {
        AfterMove::Nothing => {}
        AfterMove::Kick(reason) => server.disconnect(i, reason),
        AfterMove::Moved => server.player_moved(li, id),
        AfterMove::Sleeping => server.levels[li].level.tick_entity(id, true),
        AfterMove::Riding(mount) => {
            let level = &mut server.levels[li].level;
            level.tick_entity_always(mount, true);
            if let Some(mut p) = level.entities.take(id) {
                if let Some(m) = level.entities.get(mount) {
                    m.position_rider(&mut *p);
                }
                level.entities.put_back(p);
            }
            server.player_moved(li, id);
            let level = &mut server.levels[li].level;
            level.with_entity(id, |e, _| {
                if let Some(sp) = e.downcast_mut::<ServerPlayer>() {
                    sp.moves.x_last = sp.x;
                    sp.moves.y_last = sp.y;
                    sp.moves.z_last = sp.z;
                }
            });
            level.tick_entity(id, true);
        }
    }
}

/// `Level.containsAnyTile(box)`: whether any block but air is in the box.
fn contains_any_tile(level: &pc_world::level::Level, bb: &pc_core::Aabb) -> bool {
    let mut x0 = mth::floor_f64(bb.x0);
    let x1 = mth::floor_f64(bb.x1 + 1.0);
    let mut y0 = mth::floor_f64(bb.y0);
    let y1 = mth::floor_f64(bb.y1 + 1.0);
    let mut z0 = mth::floor_f64(bb.z0);
    let z1 = mth::floor_f64(bb.z1 + 1.0);
    if bb.x0 < 0.0 {
        x0 -= 1;
    }
    if bb.y0 < 0.0 {
        y0 -= 1;
    }
    if bb.z0 < 0.0 {
        z0 -= 1;
    }
    for x in x0..x1 {
        for y in y0..y1 {
            for z in z0..z1 {
                if pc_world::block::blocks().get(level.get_tile(x, y, z)).is_some() {
                    return true;
                }
            }
        }
    }
    false
}

/// The square distance from the player's feet to the middle of a block.
fn dist_to_block(sp: &ServerPlayer, x: i32, y: i32, z: i32) -> f64 {
    let xd = sp.x - (x as f64 + 0.5);
    let yd = sp.y - (y as f64 + 0.5);
    let zd = sp.z - (z as f64 + 0.5);
    xd * xd + yd * yd + zd * zd
}

/// How far a block is from the spawn: the larger of its distances along x and z.
fn spawn_distance(sl: &ServerLevel, x: i32, z: i32) -> i32 {
    let spawn = sl.level.get_shared_spawn_pos();
    let xd = mth::abs((x - spawn.x) as f32) as i32;
    let zd = mth::abs((z - spawn.z) as f32) as i32;
    xd.max(zd)
}

/// `handlePlayerAction(packet)`: digging and dropping.
fn handle_player_action(
    server: &mut MinecraftServer,
    i: usize,
    action: PlayerAction,
    x: i32,
    y: i32,
    z: i32,
    face: i32,
) {
    let may_edit = server.is_integrated() || server.connections[i].dimension != 0 || is_op(server, i);
    with_player(server, i, |sp, sl| {
        if action == PlayerAction::DropItem {
            player_drop_selected(sp, &mut sl.level);
            return;
        }
        let check_dist = matches!(action, PlayerAction::StartDestroy | PlayerAction::StopDestroy);
        if check_dist && dist_to_block(sp, x, y, z) > 36.0 {
            return;
        }
        let zd = spawn_distance(sl, x, z);
        let mut game_mode = std::mem::take(&mut sp.game_mode);
        match action {
            PlayerAction::StartDestroy => {
                if zd <= 16 && !may_edit {
                    sp.send(tile_update(&sl.level, x, y, z));
                } else {
                    game_mode.start_destroy_block(sp, &mut sl.level, x, y, z, face);
                }
            }
            PlayerAction::StopDestroy => {
                game_mode.stop_destroy_block(sp, &mut sl.level, x, y, z);
                if sl.level.get_tile(x, y, z) != 0 {
                    sp.send(tile_update(&sl.level, x, y, z));
                }
            }
            PlayerAction::CheckBlock => {
                if dist_to_block(sp, x, y, z) < 256.0 {
                    sp.send(tile_update(&sl.level, x, y, z));
                }
            }
            PlayerAction::ContinueDestroy | PlayerAction::DropItem => {}
        }
        sp.game_mode = game_mode;
        sp.sync_state(&mut sl.level);
    });
}

/// `handleUseItem(packet)`: the held item used in the air (face 255) or on a block, then the client's slot put right.
#[allow(clippy::too_many_arguments)]
fn handle_use_item(server: &mut MinecraftServer, i: usize, x: i32, y: i32, z: i32, face: i32, item: Option<NetItem>) {
    let may_edit = server.is_integrated() || server.connections[i].dimension != 0 || is_op(server, i);
    with_player(server, i, |sp, sl| {
        let mut game_mode = std::mem::take(&mut sp.game_mode);
        if face == 255 {
            if sp.inventory.get_selected().is_none() {
                sp.game_mode = game_mode;
                return;
            }
            game_mode.use_item(sp, &mut sl.level);
        } else {
            let zd = spawn_distance(sl, x, z);
            if sp.moves.position_accepted
                && sp.distance_to_sqr_xyz(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5) < 64.0
                && (zd > 16 || may_edit)
            {
                game_mode.use_item_on(sp, &mut sl.level, x, y, z, face);
            }
            sp.send(tile_update(&sl.level, x, y, z));
            let (mut x, mut y, mut z) = (x, y, z);
            match face {
                0 => y -= 1,
                1 => y += 1,
                2 => z -= 1,
                3 => z += 1,
                4 => x -= 1,
                5 => x += 1,
                _ => {}
            }
            sp.send(tile_update(&sl.level, x, y, z));
        }
        sp.game_mode = game_mode;
        let selected = sp.inventory.selected;
        if (0..36).contains(&selected) && sp.inventory.items[selected as usize].as_ref().is_some_and(|s| s.count == 0) {
            sp.inventory.items[selected as usize] = None;
        }
        sp.no_slot_updates.store(true, Ordering::Relaxed);
        let slot_index = open_menu_mut(sp)
            .and_then(|m| m.get_slot_for(SlotContainer::Inventory, selected).map(|s| s.index))
            .unwrap_or(-1);
        sp.broadcast_menu_changes(&mut sl.level);
        sp.no_slot_updates.store(false, Ordering::Relaxed);
        let now = NetItem::of(sp.inventory.get_selected());
        if now != item {
            sp.send(ClientboundPacket::ContainerSetSlot { container: sp.container_id(), slot: slot_index, item: now });
        }
        sp.sync_state(&mut sl.level);
    });
}

/// `handleInteract(packet)`: a use or a blow on an entity the player can see, within 6 blocks.
fn handle_interact(server: &mut MinecraftServer, i: usize, target: EntityId, action: InteractAction) {
    with_player(server, i, |sp, sl| {
        let level = &mut sl.level;
        let Some(e) = level.entities.get(target) else { return };
        if !(mob_can_see(sp, level, e) && sp.distance_to_sqr(e.base()) < 36.0) {
            return;
        }
        level.with_entity(target, |e, level| match action {
            InteractAction::Use => player_interact(sp, level, e),
            InteractAction::Attack => player_attack(sp, level, e),
        });
        if sp.riding.is_none() && action == InteractAction::Use {
            // A mount got off through `ride`; nothing else to do here.
        }
        sp.sync_state(level);
    });
}

/// `handleContainerClick(packet)`: the click is made; if it gives what the client says, it is accepted, else the
/// client gets the whole menu again and the server waits for its answer.
#[allow(clippy::too_many_arguments)]
fn handle_container_click(
    sp: &mut ServerPlayer,
    sl: &mut ServerLevel,
    container: i32,
    slot: i32,
    button: i32,
    uid: i16,
    shift_down: bool,
    item: Option<NetItem>,
) {
    let player = sp.id;
    let synched = open_menu_mut(sp).is_some_and(|m| m.is_synched(player));
    if sp.container_id() != container || !synched {
        return;
    }
    let level = &mut sl.level;
    let clicked =
        with_open_menu(sp, level, |menu, p, level| menu.clicked(slot, button, shift_down, p, level)).flatten();
    if NetItem::of(clicked.as_ref()) == item {
        sp.send(ClientboundPacket::ContainerAck { container, uid, accepted: true });
        sp.no_slot_updates.store(true, Ordering::Relaxed);
        sp.broadcast_menu_changes(level);
        sp.send_carried();
        sp.no_slot_updates.store(false, Ordering::Relaxed);
    } else {
        let id = sp.container_id();
        sp.moves.rejected_clicks.insert(id, uid);
        sp.send(ClientboundPacket::ContainerAck { container, uid, accepted: false });
        if let Some(menu) = open_menu_mut(sp) {
            menu.set_synched(player, false);
        }
        let items = with_open_menu(sp, level, |menu, p, level| menu.get_items(p, level)).unwrap_or_default();
        sp.refresh_container(id, &items);
    }
    sp.sync_state(level);
}

/// `handleSignUpdate(packet)`: a sign being written takes the lines, each up to 15 letters the font has, or "!?".
fn handle_sign_update(sp: &mut ServerPlayer, sl: &mut ServerLevel, x: i32, y: i32, z: i32, mut lines: [String; 4]) {
    let level = &mut sl.level;
    if !level.has_chunk_at(x, y, z) {
        return;
    }
    let editable = level
        .get_tile_entity_mut(x, y, z)
        .and_then(|te| te.as_any().downcast_ref::<SignBlockEntity>().map(|s| s.editable));
    if editable == Some(false) {
        tracing::warn!("Player {} just tried to change non-editable sign", sp.name);
        return;
    }
    for line in &mut lines {
        if line.chars().count() > 15 || !line.chars().all(acceptable_letter) {
            *line = "!?".to_owned();
        }
    }
    if editable.is_some() {
        if let Some(sign) =
            level.get_tile_entity_mut(x, y, z).and_then(|te| te.as_any_mut().downcast_mut::<SignBlockEntity>())
        {
            sign.messages = lines;
            sign.editable = false;
        }
        level.tile_entity_changed_at(x, y, z);
        // `sendTileUpdated`.
        level.send_tile_updated(x, y, z);
    }
}

/// `SharedConstants.acceptableLetters`: the characters the font draws. The list is the font's own file, which is
/// Mojang's and not here; the port takes every printable character but the colour sign `§`.
pub fn acceptable_letter(c: char) -> bool {
    !c.is_control() && c != '§'
}

/// `handleChat(packet)`. Singleplayer's chat went nowhere: b1.7.3's single-player `LocalPlayer.chat` did nothing, so
/// its server neither shows a line nor runs a command.
fn handle_chat(server: &mut MinecraftServer, i: usize, message: &str) {
    if server.is_integrated() {
        return;
    }
    if message.chars().count() > 100 {
        server.disconnect(i, "Chat message too long");
        return;
    }
    let message = message.trim();
    if !message.chars().all(acceptable_letter) {
        server.disconnect(i, "Illegal characters in chat");
        return;
    }
    let name = server.connections[i].name.clone();
    if message.starts_with('/') {
        run_chat_command(server, i, &name, message);
    } else {
        let line = format!("<{name}> {message}");
        tracing::info!("{line}");
        server.hub.lock().send_to_all(ClientboundPacket::Chat { message: line });
    }
}

/// `runChatCommand(message)`: `/me`, `/kill`, `/tell`; an operator's other commands go to the server.
fn run_chat_command(server: &mut MinecraftServer, i: usize, name: &str, message: &str) {
    let lower = message.to_lowercase();
    if lower.starts_with("/me ") {
        let rest = message[message.find(' ').unwrap_or(0)..].trim();
        let line = format!("* {name} {rest}");
        tracing::info!("{line}");
        server.hub.lock().send_to_all(ClientboundPacket::Chat { message: line });
    } else if lower.starts_with("/kill") {
        with_player(server, i, |sp, sl| {
            sp.hurt(&mut sl.level, pc_world::entity::entity::Source::None, 1000);
        });
    } else if lower.starts_with("/tell ") {
        let parts: Vec<&str> = message.split(' ').collect();
        if parts.len() >= 3 {
            let rest = message[message.find(' ').unwrap_or(0)..].trim();
            let rest = rest[rest.find(' ').unwrap_or(0)..].trim();
            let line = format!("§7{name} whispers {rest}");
            tracing::info!("{line} to {}", parts[1]);
            let sent = server.hub.lock().send_to(parts[1], ClientboundPacket::Chat { message: line });
            if !sent {
                let _ = server.connections[i]
                    .link
                    .send(ClientboundPacket::Chat { message: "§cThere's no player by that name online.".into() });
            }
        }
    } else if is_op(server, i) {
        let command = &message[1..];
        tracing::info!("{name} issued server command: {command}");
        let issuer = CommandIssuer::Player { id: server.connections[i].id, name: name.to_owned() };
        server.queue_command(command, issuer);
    } else {
        tracing::info!("{name} tried command: {}", &message[1..]);
    }
}

/// Whether player `i` is an operator.
fn is_op(server: &MinecraftServer, i: usize) -> bool {
    let id = server.connections[i].id;
    server.hub.lock().player(id).is_some_and(|p| p.op)
}

/// The eye height the client adds to the place the server sends.
pub const fn eye_height() -> f64 {
    EYE_HEIGHT
}

/// Gets the player off what it rides (`ride(riding)` with what it rides).
pub fn dismount(sp: &mut ServerPlayer, sl: &mut ServerLevel) {
    entity_ride(&mut sl.level, sp, None);
}
