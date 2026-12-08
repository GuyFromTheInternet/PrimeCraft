//! Which entities each player sees, and their moves sent to them (Java: `server.EntityViewMap` and `ViewedEntity`).
//!
//! Each tracked entity has a range and an interval, by its class. Every `interval` ticks its move since the last one
//! sent goes to the players that see it, on b1.7.3's grid: 32nds of a block, 256ths of a turn, 8000ths of a block a
//! tick for motion. A move of 4 blocks or more, and every 400 ticks, is sent whole, and then the entity itself is
//! moved onto the grid, as b1.7.3 did; so is a dropped item each time it is sent to a new viewer. Those two writes
//! change the world, so they are kept.
//!
//! Kept from b1.7.3, on purpose:
//! - a move is sent when the entity's place on the grid, not the move, is 8 or more from 0 (`pos` tests `x`, not
//!   `xa`), so almost every interval sends one;
//! - a viewer's distance is measured to `xSent / 32` in whole blocks, rounded toward zero.
//!
//! The entities iterate in the order Java's `HashSet<ViewedEntity>` gave (hashed by entity id), which decides the
//! order of the packets of one tick. Each entity's viewers iterate in the order they came; b1.7.3 hashed them by
//! identity, an order no port can follow.

use crate::hub::HubPlayer;
use crate::server_player::ServerPlayer;
use pc_core::{EntityId, java::f2b, mth};
use pc_protocol::packet::{Animation, ClientboundPacket, Delta, EntityData, NetItem, Rotation, object};
use pc_world::entity::item::falling_block::FallingBlock;
use pc_world::entity::item::item_entity::ItemEntity;
use pc_world::entity::item::minecart::Minecart;
use pc_world::entity::painting::Painting;
use pc_world::entity::projectile::arrow::Arrow;
use pc_world::entity::projectile::fireball::Fireball;
use pc_world::entity::{Entity, EntityKind, entity_io};
use pc_world::ids::block;
use pc_world::level::JavaHashSet;
use std::collections::HashMap;

/// How b1.7.3 tracked a class of entity: range in blocks, ticks between moves, and whether motion is sent.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TrackParams {
    pub range: i32,
    pub interval: i32,
    pub send_motion: bool,
}

/// `EntityViewMap.addEntity(e)`'s table, or `None` for entities b1.7.3 never tracked (lightning, which goes as a
/// level entity, and plain mobs).
pub fn track_params(kind: EntityKind) -> Option<TrackParams> {
    let p = |range, interval, send_motion| Some(TrackParams { range, interval, send_motion });
    match kind {
        EntityKind::Player => p(512, 2, false),
        EntityKind::FishingHook => p(64, 5, true),
        EntityKind::Arrow => p(64, 20, false),
        EntityKind::Fireball => p(64, 10, false),
        EntityKind::Snowball => p(64, 10, true),
        EntityKind::ThrownEgg => p(64, 10, true),
        EntityKind::Item => p(64, 20, true),
        EntityKind::Minecart => p(160, 5, true),
        EntityKind::Boat => p(160, 5, true),
        EntityKind::Squid => p(160, 3, true),
        k if k.is_animal() || k.is_water_animal() || k.is_enemy() => p(160, 3, false),
        EntityKind::PrimedTnt => p(160, 10, true),
        EntityKind::FallingBlock => p(160, 20, true),
        EntityKind::Painting => p(160, i32::MAX, false),
        _ => None,
    }
}

/// An angle as b1.7.3 sent it: `floor(rot * 256 / 360)` as a byte, back in degrees.
pub fn grid_angle(packed: i32) -> f32 {
    (packed as i8) as f32 * 360.0 / 256.0
}

/// `Mth.floor(rot * 256 / 360)`.
pub fn pack_angle(rot: f32) -> i32 {
    mth::floor(rot * 256.0 / 360.0)
}

/// `Mth.floor(v * 32)`.
pub fn pack_pos(v: f64) -> i32 {
    mth::floor_f64(v * 32.0)
}

/// A motion as `SetEntityMotionPacket` sent it: clamped to ±3.9, in 8000ths.
pub fn grid_motion(v: f64) -> f64 {
    let m = 3.9;
    let v = v.clamp(-m, m);
    ((v * 8000.0) as i32) as f64 / 8000.0
}

/// `new SetEntityMotionPacket(id, xd, yd, zd)`.
pub fn motion_packet(entity: EntityId, xd: f64, yd: f64, zd: f64) -> ClientboundPacket {
    ClientboundPacket::SetEntityMotion { entity, xd: grid_motion(xd), yd: grid_motion(yd), zd: grid_motion(zd) }
}

/// `ViewedEntity`.
pub struct ViewedEntity {
    pub id: EntityId,
    pub range: i32,
    pub packet_interval: i32,
    pub x_sent: i32,
    pub y_sent: i32,
    pub z_sent: i32,
    pub y_rot_sent: i32,
    pub x_rot_sent: i32,
    pub xd_sent: f64,
    pub yd_sent: f64,
    pub zd_sent: f64,
    pub tick_count: i32,
    x_scan: f64,
    y_scan: f64,
    z_scan: f64,
    scanned: bool,
    send_motion: bool,
    ticks_since_teleport: i32,
    pub moved_far: bool,
    is_player: bool,
    /// Whether sending moves the entity onto the grid it was sent on, as b1.7.3's server did with a teleport and a
    /// dropped item. Singleplayer had no tracker, so its entities stay where they are.
    snaps: bool,
    /// `viewers`, in the order they came.
    pub viewers: Vec<EntityId>,
}

impl ViewedEntity {
    pub fn new(e: &dyn Entity, params: TrackParams) -> Self {
        let b = e.base();
        ViewedEntity {
            id: b.id,
            range: params.range,
            packet_interval: params.interval,
            x_sent: pack_pos(b.x),
            y_sent: pack_pos(b.y),
            z_sent: pack_pos(b.z),
            y_rot_sent: pack_angle(b.y_rot),
            x_rot_sent: pack_angle(b.x_rot),
            xd_sent: 0.0,
            yd_sent: 0.0,
            zd_sent: 0.0,
            tick_count: 0,
            x_scan: 0.0,
            y_scan: 0.0,
            z_scan: 0.0,
            scanned: false,
            send_motion: params.send_motion,
            ticks_since_teleport: 0,
            moved_far: false,
            is_player: e.is_player(),
            snaps: true,
            viewers: Vec::new(),
        }
    }

    fn player(players: &[HubPlayer], id: EntityId) -> Option<&HubPlayer> {
        players.iter().find(|p| p.id == id)
    }

    /// `sendToViewers`.
    pub fn send_to_viewers(&self, players: &[HubPlayer], packet: &ClientboundPacket) {
        for &v in &self.viewers {
            if let Some(p) = Self::player(players, v) {
                p.send(packet.clone());
            }
        }
    }

    /// `sendToViewersAndSelf`.
    pub fn send_to_viewers_and_self(&self, players: &[HubPlayer], packet: &ClientboundPacket) {
        self.send_to_viewers(players, packet);
        if self.is_player
            && let Some(p) = Self::player(players, self.id)
        {
            p.send(packet.clone());
        }
    }

    /// `tick(players)`: rescans viewers after a move of 4 blocks, then every interval sends the move, the motion and
    /// the synched data; and the motion a hit gave, at once.
    pub fn tick(&mut self, e: &mut dyn Entity, level_players: &[EntityId], players: &[HubPlayer]) {
        self.moved_far = false;
        let dist = {
            let b = e.base();
            let (xd, yd, zd) = (b.x - self.x_scan, b.y - self.y_scan, b.z - self.z_scan);
            xd * xd + yd * yd + zd * zd
        };
        if !self.scanned || dist > 16.0 {
            let b = e.base();
            (self.x_scan, self.y_scan, self.z_scan) = (b.x, b.y, b.z);
            self.scanned = true;
            self.moved_far = true;
            self.update_viewers(e, level_players, players);
        }
        self.ticks_since_teleport += 1;
        self.tick_count += 1;
        if self.tick_count % self.packet_interval == 0 {
            let b = e.base();
            let x = pack_pos(b.x);
            let y = pack_pos(b.y);
            let z = pack_pos(b.z);
            let y_rotn = pack_angle(b.y_rot);
            let x_rotn = pack_angle(b.x_rot);
            let xa = x - self.x_sent;
            let ya = y - self.y_sent;
            let za = z - self.z_sent;
            let pos = x.abs() >= 8 || y.abs() >= 8 || z.abs() >= 8;
            let rot = (y_rotn - self.y_rot_sent).abs() >= 8 || (x_rotn - self.x_rot_sent).abs() >= 8;
            let rotation = Rotation { y_rot: grid_angle(y_rotn), x_rot: grid_angle(x_rotn) };
            let delta =
                Delta { xa: (xa as i8) as f64 / 32.0, ya: (ya as i8) as f64 / 32.0, za: (za as i8) as f64 / 32.0 };
            let mut packet = None;
            if !(-128..128).contains(&xa)
                || !(-128..128).contains(&ya)
                || !(-128..128).contains(&za)
                || self.ticks_since_teleport > 400
            {
                self.ticks_since_teleport = 0;
                if self.snaps {
                    let b = e.base_mut();
                    b.x = x as f64 / 32.0;
                    b.y = y as f64 / 32.0;
                    b.z = z as f64 / 32.0;
                }
                packet = Some(ClientboundPacket::TeleportEntity {
                    entity: self.id,
                    x: x as f64 / 32.0,
                    y: y as f64 / 32.0,
                    z: z as f64 / 32.0,
                    y_rot: rotation.y_rot,
                    x_rot: rotation.x_rot,
                });
            } else if pos && rot {
                packet =
                    Some(ClientboundPacket::MoveEntity { entity: self.id, delta: Some(delta), rot: Some(rotation) });
            } else if pos {
                packet = Some(ClientboundPacket::MoveEntity { entity: self.id, delta: Some(delta), rot: None });
            } else if rot {
                packet = Some(ClientboundPacket::MoveEntity { entity: self.id, delta: None, rot: Some(rotation) });
            }
            if self.send_motion {
                let b = e.base();
                let xd = b.xd - self.xd_sent;
                let yd = b.yd - self.yd_sent;
                let zd = b.zd - self.zd_sent;
                let tolerance = 0.02;
                let dd = xd * xd + yd * yd + zd * zd;
                if dd > tolerance * tolerance || dd > 0.0 && b.xd == 0.0 && b.yd == 0.0 && b.zd == 0.0 {
                    (self.xd_sent, self.yd_sent, self.zd_sent) = (b.xd, b.yd, b.zd);
                    let m = motion_packet(self.id, self.xd_sent, self.yd_sent, self.zd_sent);
                    self.send_to_viewers(players, &m);
                }
            }
            if let Some(packet) = packet {
                self.send_to_viewers(players, &packet);
            }
            let data = &mut e.base_mut().entity_data;
            if data.is_dirty() {
                let packet = ClientboundPacket::SetEntityData {
                    entity: self.id,
                    data: EntityData::from_packed(data.pack_dirty()),
                };
                self.send_to_viewers_and_self(players, &packet);
            }
            if pos {
                (self.x_sent, self.y_sent, self.z_sent) = (x, y, z);
            }
            if rot {
                (self.y_rot_sent, self.x_rot_sent) = (y_rotn, x_rotn);
            }
        }
        if e.base().hurt_marked {
            let b = e.base();
            let packet = motion_packet(self.id, b.xd, b.yd, b.zd);
            self.send_to_viewers_and_self(players, &packet);
            e.base_mut().hurt_marked = false;
        }
    }

    /// `updateViewer(player)`: a player in range starts seeing the entity, with its add packet, motion, equipment and
    /// bed; one out of range stops.
    pub fn update_viewer(&mut self, e: &mut dyn Entity, viewer: &HubPlayer) {
        if viewer.id == self.id {
            return;
        }
        // b1.7.3 divided the grid place by 32 in ints, rounding toward zero.
        let xd = viewer.x - (self.x_sent / 32) as f64;
        let zd = viewer.z - (self.z_sent / 32) as f64;
        let range = self.range as f64;
        if xd >= -range && xd <= range && zd >= -range && zd <= range {
            if !self.viewers.contains(&viewer.id) {
                self.viewers.push(viewer.id);
                if let Some(packet) = get_add_packet(e, self.snaps) {
                    viewer.send(packet);
                }
                let b = e.base();
                if self.send_motion {
                    viewer.send(motion_packet(self.id, b.xd, b.yd, b.zd));
                }
                if let Some(sp) = e.as_any().downcast_ref::<ServerPlayer>() {
                    for (slot, item) in sp.sent_equipment.iter().enumerate() {
                        viewer.send(ClientboundPacket::SetEquippedItem {
                            entity: self.id,
                            slot: slot as i32,
                            item: NetItem::of(item.as_ref()),
                        });
                    }
                }
                if let Some(p) = e.as_player()
                    && p.player().is_sleeping()
                {
                    let b = e.base();
                    viewer.send(ClientboundPacket::UseBed {
                        entity: self.id,
                        x: mth::floor_f64(b.x),
                        y: mth::floor_f64(b.y),
                        z: mth::floor_f64(b.z),
                    });
                }
            }
        } else if let Some(i) = self.viewers.iter().position(|&v| v == viewer.id) {
            self.viewers.remove(i);
            viewer.send(ClientboundPacket::RemoveEntity { entity: self.id });
        }
    }

    /// `updateViewers(level.players)`.
    pub fn update_viewers(&mut self, e: &mut dyn Entity, level_players: &[EntityId], players: &[HubPlayer]) {
        for id in level_players {
            if let Some(p) = Self::player(players, *id) {
                self.update_viewer(e, p);
            }
        }
    }

    /// `removeViewer(player)`: silently.
    pub fn remove_viewer(&mut self, viewer: EntityId) {
        self.viewers.retain(|&v| v != viewer);
    }

    /// `stopViewing(player)`: with a `RemoveEntity` to it.
    pub fn stop_viewing(&mut self, viewer: &HubPlayer) {
        if let Some(i) = self.viewers.iter().position(|&v| v == viewer.id) {
            self.viewers.remove(i);
            viewer.send(ClientboundPacket::RemoveEntity { entity: self.id });
        }
    }
}

/// `getAddPacket()`: the packet that brings the entity into a client's view. A dropped item is moved onto the grid it
/// was sent on, if `snap`.
pub fn get_add_packet(e: &mut dyn Entity, snap: bool) -> Option<ClientboundPacket> {
    let id = e.base().id;
    if let Some(item) = e.as_any_mut().downcast_mut::<ItemEntity>() {
        let b = &mut item.entity;
        let (x, y, z) = (pack_pos(b.x), pack_pos(b.y), pack_pos(b.z));
        let packet = ClientboundPacket::AddItemEntity {
            entity: id,
            item: NetItem::from(&item.item),
            x: x as f64 / 32.0,
            y: y as f64 / 32.0,
            z: z as f64 / 32.0,
            xd: pc_core::java::d2b(b.xd * 128.0) as f64 / 128.0,
            yd: pc_core::java::d2b(b.yd * 128.0) as f64 / 128.0,
            zd: pc_core::java::d2b(b.zd * 128.0) as f64 / 128.0,
        };
        if snap {
            b.x = x as f64 / 32.0;
            b.y = y as f64 / 32.0;
            b.z = z as f64 / 32.0;
        }
        return Some(packet);
    }
    let kind = e.kind();
    let b = e.base();
    let (x, y, z) = (pack_pos(b.x) as f64 / 32.0, pack_pos(b.y) as f64 / 32.0, pack_pos(b.z) as f64 / 32.0);
    if let Some(p) = e.as_player() {
        let carried = p.player().inventory.get_selected();
        return Some(ClientboundPacket::AddPlayer {
            entity: id,
            name: p.player().name.clone(),
            x,
            y,
            z,
            y_rot: f2b(b.y_rot * 256.0 / 360.0) as f32 * 360.0 / 256.0,
            x_rot: f2b(b.x_rot * 256.0 / 360.0) as f32 * 360.0 / 256.0,
            carried_item: carried.map(|i| NetItem { id: i.id, count: 1, aux: 0 }),
        });
    }
    let entity = |kind: i32, data: i32| {
        let (mut xd, mut yd, mut zd) = (0.0, 0.0, 0.0);
        if data > 0 {
            xd = grid_motion(b.xd);
            yd = grid_motion(b.yd);
            zd = grid_motion(b.zd);
        }
        ClientboundPacket::AddEntity {
            entity: id,
            kind,
            x,
            y,
            z,
            y_rot: grid_angle(pack_angle(b.y_rot)),
            x_rot: grid_angle(pack_angle(b.x_rot)),
            data,
            xd,
            yd,
            zd,
        }
    };
    if let Some(cart) = e.as_any().downcast_ref::<Minecart>() {
        return match cart.type_ {
            0 => Some(entity(object::MINECART, 0)),
            1 => Some(entity(object::MINECART_CHEST, 0)),
            2 => Some(entity(object::MINECART_FURNACE, 0)),
            _ => None,
        };
    }
    match kind {
        EntityKind::Boat => return Some(entity(object::BOAT, 0)),
        k if k.is_animal() || k.is_water_animal() || k.is_enemy() => {
            return Some(ClientboundPacket::AddMob {
                entity: id,
                kind: entity_io::get_id(kind).unwrap_or(0),
                x,
                y,
                z,
                y_rot: f2b(b.y_rot * 256.0 / 360.0) as f32 * 360.0 / 256.0,
                x_rot: f2b(b.x_rot * 256.0 / 360.0) as f32 * 360.0 / 256.0,
                data: EntityData::all(&b.entity_data),
            });
        }
        EntityKind::FishingHook => return Some(entity(object::FISHING_HOOK, 0)),
        EntityKind::Arrow => {
            let owner = e.as_any().downcast_ref::<Arrow>().and_then(|a| a.owner).unwrap_or(id);
            return Some(entity(object::ARROW, owner.0));
        }
        EntityKind::Snowball => return Some(entity(object::SNOWBALL, 0)),
        EntityKind::Fireball => {
            let fireball = e.as_any().downcast_ref::<Fireball>()?;
            let owner = fireball.owner.map_or(0, |o| o.0);
            let mut packet = entity(object::FIREBALL, owner);
            if let ClientboundPacket::AddEntity { xd, yd, zd, .. } = &mut packet {
                *xd = ((fireball.x_power * 8000.0) as i32) as f64 / 8000.0;
                *yd = ((fireball.y_power * 8000.0) as i32) as f64 / 8000.0;
                *zd = ((fireball.z_power * 8000.0) as i32) as f64 / 8000.0;
            }
            return Some(packet);
        }
        EntityKind::ThrownEgg => return Some(entity(object::EGG, 0)),
        EntityKind::PrimedTnt => return Some(entity(object::PRIMED_TNT, 0)),
        EntityKind::FallingBlock => {
            let tile = e.as_any().downcast_ref::<FallingBlock>().map_or(0, |f| f.tile);
            if tile == block::SAND {
                return Some(entity(object::FALLING_SAND, 0));
            }
            if tile == block::GRAVEL {
                return Some(entity(object::FALLING_GRAVEL, 0));
            }
        }
        _ => {}
    }
    if let Some(painting) = e.as_any().downcast_ref::<Painting>() {
        return Some(ClientboundPacket::AddPainting {
            entity: id,
            x: painting.x_tile,
            y: painting.y_tile,
            z: painting.z_tile,
            dir: painting.dir,
            motive: painting.motive.map_or_else(String::new, |m| m.name.to_owned()),
        });
    }
    tracing::error!("Don't know how to add {:?}!", kind);
    None
}

/// `EntityViewMap`: the tracked entities of one dimension.
pub struct EntityViewMap {
    dimension: i32,
    max_range: i32,
    /// `entities`, as Java's `HashSet<ViewedEntity>` ordered them.
    order: JavaHashSet<i32>,
    entities: HashMap<EntityId, ViewedEntity>,
    /// Whether sending moves entities onto the grid ([`ViewedEntity`]): the dedicated server's, not singleplayer's.
    pub snaps: bool,
}

impl EntityViewMap {
    pub fn new(dimension: i32, max_range: i32) -> Self {
        EntityViewMap { dimension, max_range, order: JavaHashSet::new(), entities: HashMap::new(), snaps: true }
    }

    pub fn dimension(&self) -> i32 {
        self.dimension
    }

    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    pub fn get(&self, id: EntityId) -> Option<&ViewedEntity> {
        self.entities.get(&id)
    }

    /// The tracked entities in Java's order.
    pub fn ids(&self) -> Vec<EntityId> {
        self.order.iter().map(EntityId).collect()
    }

    /// `addEntity(e)`: tracked by its class, and shown to the players in range. A player added here still has to be
    /// shown the other entities ([`Self::show_all_to`]), which the server does once the level has it.
    pub fn add_entity(&mut self, e: &mut dyn Entity, level_players: &[EntityId], players: &[HubPlayer]) {
        let Some(mut params) = track_params(e.kind()) else { return };
        params.range = params.range.min(self.max_range);
        let id = e.base().id;
        if self.entities.contains_key(&id) {
            tracing::error!("Entity is already tracked!");
            return;
        }
        let mut viewed = ViewedEntity::new(e, params);
        viewed.snaps = self.snaps;
        viewed.update_viewers(e, level_players, players);
        self.order.insert(id.0);
        self.entities.insert(id, viewed);
    }

    /// The second half of adding a player: every other entity tracked here is offered to it.
    pub fn show_all_to(&mut self, level: &mut pc_world::level::Level, viewer: &HubPlayer) {
        for raw in self.order.iter().collect::<Vec<_>>() {
            let id = EntityId(raw);
            if id == viewer.id {
                continue;
            }
            let Some(viewed) = self.entities.get_mut(&id) else { continue };
            if let Some(e) = level.entities.get_mut(id) {
                viewed.update_viewer(e, viewer);
            }
        }
    }

    /// `removeEntity(e)`: a player stops seeing the others; the entity's viewers are told it is gone.
    pub fn remove_entity(&mut self, e: &dyn Entity, players: &[HubPlayer]) {
        let id = e.base().id;
        if e.is_player() {
            for viewed in self.entities.values_mut() {
                viewed.remove_viewer(id);
            }
        }
        if let Some(viewed) = self.entities.remove(&id) {
            self.order.remove(&id.0);
            viewed.send_to_viewers(players, &ClientboundPacket::RemoveEntity { entity: id });
        }
    }

    /// `removeViewer(player)`: the player stops seeing every entity here, each with a `RemoveEntity`.
    pub fn remove_viewer(&mut self, viewer: &HubPlayer) {
        for raw in self.order.iter().collect::<Vec<_>>() {
            if let Some(viewed) = self.entities.get_mut(&EntityId(raw)) {
                viewed.stop_viewing(viewer);
            }
        }
    }

    /// `tick()`: every entity's move goes out; players who moved far are offered every other entity.
    pub fn tick(&mut self, level: &mut pc_world::level::Level, players: &[HubPlayer]) {
        let level_players = level.players.clone();
        let mut moved_far = Vec::new();
        for raw in self.order.iter().collect::<Vec<_>>() {
            let id = EntityId(raw);
            let Some(viewed) = self.entities.get_mut(&id) else { continue };
            let Some(e) = level.entities.get_mut(id) else { continue };
            viewed.tick(e, &level_players, players);
            if viewed.moved_far && viewed.is_player {
                moved_far.push(id);
            }
        }
        for player in moved_far {
            let Some(viewer) = players.iter().find(|p| p.id == player) else { continue };
            for raw in self.order.iter().collect::<Vec<_>>() {
                let id = EntityId(raw);
                if id == player {
                    continue;
                }
                let Some(viewed) = self.entities.get_mut(&id) else { continue };
                if let Some(e) = level.entities.get_mut(id) {
                    viewed.update_viewer(e, viewer);
                }
            }
        }
    }

    /// `sendToViewers(e, packet)`.
    pub fn send_to_viewers(&self, players: &[HubPlayer], entity: EntityId, packet: ClientboundPacket) {
        if let Some(viewed) = self.entities.get(&entity) {
            viewed.send_to_viewers(players, &packet);
        }
    }

    /// `sendToViewersAndSelf(e, packet)`.
    pub fn send_to_viewers_and_self(&self, players: &[HubPlayer], entity: EntityId, packet: ClientboundPacket) {
        if let Some(viewed) = self.entities.get(&entity) {
            viewed.send_to_viewers_and_self(players, &packet);
        }
    }

    /// An animation to an entity's viewers.
    pub fn animate(&self, players: &[HubPlayer], entity: EntityId, action: Animation, and_self: bool) {
        let packet = ClientboundPacket::Animate { entity, action };
        if and_self {
            self.send_to_viewers_and_self(players, entity, packet);
        } else {
            self.send_to_viewers(players, entity, packet);
        }
    }
}
