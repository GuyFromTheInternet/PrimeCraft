//! Each clientbound packet's layout. The ids are b1.7.3's, with 56, 57 and 72 new.

use super::wire::{ITEM_MOTION_SCALE, MOTION_SCALE, POSITION_SCALE, Reader, WireWrite};
use super::{Decode, DecodeError, Encode, MAX_CLIENTBOUND_FRAME};
use crate::chunk_data::{BlockRegion, ChunkSnapshot};
use crate::packet::{
    Animation, BlockChange, ClientboundPacket, ContainerKind, Delta, EntityData, LevelNotice, PlayerPosition, Rotation,
    limits,
};
use pc_core::pos::BlockPos;
use pc_world::entity::synched_entity_data::SynchedEntityData;
use std::sync::Arc;

mod id {
    pub const KEEP_ALIVE: u8 = 0;
    pub const WELCOME: u8 = 1;
    pub const CHAT: u8 = 3;
    pub const SET_TIME: u8 = 4;
    pub const SET_EQUIPPED_ITEM: u8 = 5;
    pub const SET_SPAWN_POSITION: u8 = 6;
    pub const SET_HEALTH: u8 = 8;
    pub const RESPAWN: u8 = 9;
    pub const MOVE_PLAYER: u8 = 10;
    pub const USE_BED: u8 = 17;
    pub const ANIMATE: u8 = 18;
    pub const ADD_PLAYER: u8 = 20;
    pub const ADD_ITEM_ENTITY: u8 = 21;
    pub const TAKE_ITEM_ENTITY: u8 = 22;
    pub const ADD_ENTITY: u8 = 23;
    pub const ADD_MOB: u8 = 24;
    pub const ADD_PAINTING: u8 = 25;
    pub const SET_ENTITY_MOTION: u8 = 28;
    pub const REMOVE_ENTITY: u8 = 29;
    pub const MOVE_ENTITY: u8 = 30;
    pub const TELEPORT_ENTITY: u8 = 34;
    pub const ENTITY_EVENT: u8 = 38;
    pub const SET_RIDING: u8 = 39;
    pub const SET_ENTITY_DATA: u8 = 40;
    pub const CHUNK_VISIBILITY: u8 = 50;
    pub const CHUNK_DATA: u8 = 51;
    pub const CHUNK_BLOCKS_UPDATE: u8 = 52;
    pub const BLOCK_UPDATE: u8 = 53;
    pub const BLOCK_EVENT: u8 = 54;
    pub const BLOCK_REGION: u8 = 56;
    pub const BLOCK_ENTITY_DATA: u8 = 57;
    pub const EXPLODE: u8 = 60;
    pub const LEVEL_EVENT: u8 = 61;
    pub const LEVEL_NOTICE: u8 = 70;
    pub const ADD_LEVEL_ENTITY: u8 = 71;
    pub const WEATHER: u8 = 72;
    pub const CONTAINER_OPEN: u8 = 100;
    pub const CONTAINER_CLOSE: u8 = 101;
    pub const CONTAINER_SET_SLOT: u8 = 103;
    pub const CONTAINER_SET_CONTENT: u8 = 104;
    pub const CONTAINER_SET_DATA: u8 = 105;
    pub const CONTAINER_ACK: u8 = 106;
    pub const SIGN_UPDATE: u8 = 130;
    pub const ITEM_DATA: u8 = 131;
    pub const INCREASE_STAT: u8 = 200;
    pub const DISCONNECT: u8 = 255;
}

/// The flags byte of `MovePlayer` (both ways) and `MoveEntity`.
pub(super) const HAS_POS: u8 = 1;
pub(super) const HAS_ROT: u8 = 2;
pub(super) const ON_GROUND: u8 = 4;

/// The most a frame of entity data may hold.
const MAX_ENTITY_DATA: usize = 4096;
/// The most an NBT tag of a block entity may take.
const MAX_BLOCK_ENTITY_TAG: usize = 256 << 10;

impl Encode for ClientboundPacket {
    fn encode(&self, out: &mut Vec<u8>) {
        use ClientboundPacket as P;
        match self {
            P::Disconnect { reason } => {
                out.put_u8(id::DISCONNECT);
                out.put_str(reason);
            }
            P::Welcome { entity, seed, dimension, level_time, spawn } => {
                out.put_u8(id::WELCOME);
                out.put_entity(*entity);
                out.put_var_i64(*seed);
                out.put_var_i32(*dimension);
                out.put_var_i64(*level_time);
                put_block_pos(out, *spawn);
            }
            P::KeepAlive { id } => {
                out.put_u8(id::KEEP_ALIVE);
                out.put_var_i64(*id);
            }
            P::Chat { message } => {
                out.put_u8(id::CHAT);
                out.put_str(message);
            }
            P::SetTime { time, tick_time, day_time_speed, fixed_day_time } => {
                out.put_u8(id::SET_TIME);
                out.put_var_i64(*time);
                // The tick time as what fast time skipped: 0 unless the clock ran fast.
                out.put_var_i64(time.wrapping_sub(*tick_time));
                out.put_var_i32(*day_time_speed);
                match fixed_day_time {
                    None => out.put_bool(false),
                    Some(t) => {
                        out.put_bool(true);
                        out.put_var_i64(*t);
                    }
                }
            }
            P::SetSpawnPosition { x, y, z } => {
                out.put_u8(id::SET_SPAWN_POSITION);
                put_xyz(out, *x, *y, *z);
            }
            P::LevelNotice { notice } => {
                out.put_u8(id::LEVEL_NOTICE);
                out.put_u8(notice.id());
            }
            P::Weather { rain_level, thunder_level } => {
                out.put_u8(id::WEATHER);
                out.put_f32(*rain_level);
                out.put_f32(*thunder_level);
            }
            P::SetHealth { health } => {
                out.put_u8(id::SET_HEALTH);
                out.put_var_i32(*health);
            }
            P::Respawn { dimension } => {
                out.put_u8(id::RESPAWN);
                out.put_var_i32(*dimension);
            }
            P::MovePlayer { pos, rot, on_ground } => {
                out.put_u8(id::MOVE_PLAYER);
                put_move_player(out, pos, rot, *on_ground);
            }
            P::UseBed { entity, x, y, z } => {
                out.put_u8(id::USE_BED);
                out.put_entity(*entity);
                put_xyz(out, *x, *y, *z);
            }
            P::IncreaseStat { stat, amount } => {
                out.put_u8(id::INCREASE_STAT);
                out.put_var_i32(*stat);
                out.put_var_i32(*amount);
            }
            P::ChunkVisibility { x, z, visible } => {
                out.put_u8(id::CHUNK_VISIBILITY);
                out.put_var_i32(*x);
                out.put_var_i32(*z);
                out.put_bool(*visible);
            }
            P::ChunkData(chunk) => {
                out.put_u8(id::CHUNK_DATA);
                out.put_var_i32(chunk.x);
                out.put_var_i32(chunk.z);
                out.put_bytes(chunk.compressed());
            }
            P::BlockRegion(region) => {
                out.put_u8(id::BLOCK_REGION);
                put_xyz(out, region.x, region.y, region.z);
                put_xyz(out, region.xs, region.ys, region.zs);
                out.put_bytes(region.compressed());
            }
            P::ChunkBlocksUpdate { chunk_x, chunk_z, changes } => {
                out.put_u8(id::CHUNK_BLOCKS_UPDATE);
                out.put_var_i32(*chunk_x);
                out.put_var_i32(*chunk_z);
                out.put_len(changes.len());
                for c in changes {
                    debug_assert!(c.x < 16 && c.z < 16, "a block change outside its chunk: {c:?}");
                    out.put_u8(c.x << 4 | c.z & 15);
                    out.put_u8(c.y);
                    out.put_u8(c.block);
                    out.put_u8(c.data);
                }
            }
            P::BlockUpdate { x, y, z, block, data } => {
                out.put_u8(id::BLOCK_UPDATE);
                put_xyz(out, *x, *y, *z);
                out.put_var_i32(*block);
                out.put_var_i32(*data);
            }
            P::BlockEvent { x, y, z, b0, b1 } => {
                out.put_u8(id::BLOCK_EVENT);
                put_xyz(out, *x, *y, *z);
                out.put_var_i32(*b0);
                out.put_var_i32(*b1);
            }
            P::BlockEntityData { x, y, z, tag } => {
                out.put_u8(id::BLOCK_ENTITY_DATA);
                put_xyz(out, *x, *y, *z);
                let mut nbt = Vec::new();
                pc_nbt::write_to("", tag, &mut nbt).expect("a compound tag writes to memory");
                out.put_bytes(&nbt);
            }
            P::SignUpdate { x, y, z, lines } => {
                out.put_u8(id::SIGN_UPDATE);
                put_xyz(out, *x, *y, *z);
                for line in lines {
                    out.put_str(line);
                }
            }
            P::LevelEvent { event, x, y, z, data } => {
                out.put_u8(id::LEVEL_EVENT);
                out.put_var_i32(*event);
                put_xyz(out, *x, *y, *z);
                out.put_var_i32(*data);
            }
            P::Explode { x, y, z, radius, to_blow } => {
                out.put_u8(id::EXPLODE);
                out.put_f64(*x);
                out.put_f64(*y);
                out.put_f64(*z);
                out.put_f32(*radius);
                out.put_len(to_blow.len());
                // Each block as its offset from the centre's block, as b1.7.3 wrote it ((int) truncates).
                let (xp, yp, zp) = (*x as i32, *y as i32, *z as i32);
                for pos in to_blow {
                    out.put_var_i32(pos.x.wrapping_sub(xp));
                    out.put_var_i32(pos.y.wrapping_sub(yp));
                    out.put_var_i32(pos.z.wrapping_sub(zp));
                }
            }
            P::AddPlayer { entity, name, x, y, z, y_rot, x_rot, carried_item } => {
                out.put_u8(id::ADD_PLAYER);
                out.put_entity(*entity);
                out.put_str(name);
                put_position(out, *x, *y, *z);
                out.put_angle(*y_rot);
                out.put_angle(*x_rot);
                out.put_opt_item(*carried_item);
            }
            P::AddMob { entity, kind, x, y, z, y_rot, x_rot, data } => {
                out.put_u8(id::ADD_MOB);
                out.put_entity(*entity);
                out.put_var_i32(*kind);
                put_position(out, *x, *y, *z);
                out.put_angle(*y_rot);
                out.put_angle(*x_rot);
                data.to_wire(out);
            }
            P::AddItemEntity { entity, item, x, y, z, xd, yd, zd } => {
                out.put_u8(id::ADD_ITEM_ENTITY);
                out.put_entity(*entity);
                out.put_item(*item);
                put_position(out, *x, *y, *z);
                out.put_grid(*xd, ITEM_MOTION_SCALE);
                out.put_grid(*yd, ITEM_MOTION_SCALE);
                out.put_grid(*zd, ITEM_MOTION_SCALE);
            }
            P::AddEntity { entity, kind, x, y, z, y_rot, x_rot, data, xd, yd, zd } => {
                out.put_u8(id::ADD_ENTITY);
                out.put_entity(*entity);
                out.put_var_i32(*kind);
                put_position(out, *x, *y, *z);
                out.put_angle(*y_rot);
                out.put_angle(*x_rot);
                out.put_var_i32(*data);
                put_motion(out, *xd, *yd, *zd);
            }
            P::AddPainting { entity, x, y, z, dir, motive } => {
                out.put_u8(id::ADD_PAINTING);
                out.put_entity(*entity);
                put_xyz(out, *x, *y, *z);
                out.put_var_i32(*dir);
                out.put_str(motive);
            }
            P::AddLevelEntity { entity, kind, x, y, z } => {
                out.put_u8(id::ADD_LEVEL_ENTITY);
                out.put_entity(*entity);
                out.put_var_i32(*kind);
                put_position(out, *x, *y, *z);
            }
            P::RemoveEntity { entity } => {
                out.put_u8(id::REMOVE_ENTITY);
                out.put_entity(*entity);
            }
            P::MoveEntity { entity, delta, rot } => {
                out.put_u8(id::MOVE_ENTITY);
                out.put_entity(*entity);
                out.put_u8(if delta.is_some() { HAS_POS } else { 0 } | if rot.is_some() { HAS_ROT } else { 0 });
                if let Some(d) = delta {
                    put_position(out, d.xa, d.ya, d.za);
                }
                if let Some(r) = rot {
                    out.put_angle(r.y_rot);
                    out.put_angle(r.x_rot);
                }
            }
            P::TeleportEntity { entity, x, y, z, y_rot, x_rot } => {
                out.put_u8(id::TELEPORT_ENTITY);
                out.put_entity(*entity);
                put_position(out, *x, *y, *z);
                out.put_angle(*y_rot);
                out.put_angle(*x_rot);
            }
            P::SetEntityMotion { entity, xd, yd, zd } => {
                out.put_u8(id::SET_ENTITY_MOTION);
                out.put_entity(*entity);
                put_motion(out, *xd, *yd, *zd);
            }
            P::SetRiding { rider, ridden } => {
                out.put_u8(id::SET_RIDING);
                out.put_entity(*rider);
                out.put_opt_entity(*ridden);
            }
            P::EntityEvent { entity, event } => {
                out.put_u8(id::ENTITY_EVENT);
                out.put_entity(*entity);
                out.put_u8(*event as u8);
            }
            P::SetEntityData { entity, data } => {
                out.put_u8(id::SET_ENTITY_DATA);
                out.put_entity(*entity);
                data.to_wire(out);
            }
            P::SetEquippedItem { entity, slot, item } => {
                out.put_u8(id::SET_EQUIPPED_ITEM);
                out.put_entity(*entity);
                out.put_var_i32(*slot);
                out.put_opt_item(*item);
            }
            P::Animate { entity, action } => {
                out.put_u8(id::ANIMATE);
                out.put_entity(*entity);
                out.put_u8(action.id());
            }
            P::TakeItemEntity { item, player } => {
                out.put_u8(id::TAKE_ITEM_ENTITY);
                out.put_entity(*item);
                out.put_entity(*player);
            }
            P::ContainerOpen { container, kind, title, size } => {
                out.put_u8(id::CONTAINER_OPEN);
                out.put_var_i32(*container);
                out.put_u8(kind.id());
                out.put_str(title);
                out.put_var_i32(*size);
            }
            P::ContainerClose { container } => {
                out.put_u8(id::CONTAINER_CLOSE);
                out.put_var_i32(*container);
            }
            P::ContainerSetSlot { container, slot, item } => {
                out.put_u8(id::CONTAINER_SET_SLOT);
                out.put_var_i32(*container);
                out.put_var_i32(*slot);
                out.put_opt_item(*item);
            }
            P::ContainerSetContent { container, items } => {
                out.put_u8(id::CONTAINER_SET_CONTENT);
                out.put_var_i32(*container);
                out.put_len(items.len());
                for item in items {
                    out.put_opt_item(*item);
                }
            }
            P::ContainerSetData { container, id, value } => {
                out.put_u8(id::CONTAINER_SET_DATA);
                out.put_var_i32(*container);
                out.put_var_i32(*id);
                out.put_var_i32(*value);
            }
            P::ContainerAck { container, uid, accepted } => {
                out.put_u8(id::CONTAINER_ACK);
                out.put_var_i32(*container);
                out.put_var_i32(*uid as i32);
                out.put_bool(*accepted);
            }
            P::ItemData { item, aux, data } => {
                out.put_u8(id::ITEM_DATA);
                out.put_var_i32(*item);
                out.put_var_i32(*aux);
                out.put_bytes(data);
            }
        }
    }

    fn prepare(&self) {
        // Compress chunk data on the worker pool now, so the link's writer finds it done.
        match self {
            ClientboundPacket::ChunkData(chunk) if !chunk.is_compressed() => {
                let chunk = chunk.clone();
                rayon::spawn(move || {
                    chunk.compressed();
                });
            }
            ClientboundPacket::BlockRegion(region) if !region.is_compressed() => {
                let region = region.clone();
                rayon::spawn(move || {
                    region.compressed();
                });
            }
            _ => {}
        }
    }
}

impl Decode for ClientboundPacket {
    const MAX_FRAME: usize = MAX_CLIENTBOUND_FRAME;

    fn decode(payload: &[u8]) -> Result<Self, DecodeError> {
        use ClientboundPacket as P;
        let mut r = Reader::new(payload);
        let packet = match r.u8()? {
            id::DISCONNECT => P::Disconnect { reason: r.str(limits::REASON)? },
            id::WELCOME => P::Welcome {
                entity: r.entity()?,
                seed: r.var_i64()?,
                dimension: r.var_i32()?,
                level_time: r.var_i64()?,
                spawn: read_block_pos(&mut r)?,
            },
            id::KEEP_ALIVE => P::KeepAlive { id: r.var_i64()? },
            id::CHAT => P::Chat { message: r.str(limits::CHAT)? },
            id::SET_TIME => {
                let time = r.var_i64()?;
                let skipped = r.var_i64()?;
                let day_time_speed = r.var_i32()?;
                let fixed_day_time = if r.bool()? { Some(r.var_i64()?) } else { None };
                P::SetTime { time, tick_time: time.wrapping_sub(skipped), day_time_speed, fixed_day_time }
            }
            id::SET_SPAWN_POSITION => {
                let (x, y, z) = read_xyz(&mut r)?;
                P::SetSpawnPosition { x, y, z }
            }
            id::LEVEL_NOTICE => P::LevelNotice {
                notice: LevelNotice::from_id(r.u8()?).ok_or(DecodeError::Invalid("an unknown level notice"))?,
            },
            id::WEATHER => P::Weather { rain_level: r.f32()?, thunder_level: r.f32()? },
            id::SET_HEALTH => P::SetHealth { health: r.var_i32()? },
            id::RESPAWN => P::Respawn { dimension: r.var_i32()? },
            id::MOVE_PLAYER => {
                let (pos, rot, on_ground) = read_move_player(&mut r)?;
                P::MovePlayer { pos, rot, on_ground }
            }
            id::USE_BED => {
                let entity = r.entity()?;
                let (x, y, z) = read_xyz(&mut r)?;
                P::UseBed { entity, x, y, z }
            }
            id::INCREASE_STAT => P::IncreaseStat { stat: r.var_i32()?, amount: r.var_i32()? },
            id::CHUNK_VISIBILITY => P::ChunkVisibility { x: r.var_i32()?, z: r.var_i32()?, visible: r.bool()? },
            id::CHUNK_DATA => {
                let x = r.var_i32()?;
                let z = r.var_i32()?;
                let bytes = r.bytes(MAX_CLIENTBOUND_FRAME)?;
                P::ChunkData(Arc::new(ChunkSnapshot::decompress(x, z, bytes)?))
            }
            id::BLOCK_REGION => {
                let (x, y, z) = read_xyz(&mut r)?;
                let (xs, ys, zs) = read_xyz(&mut r)?;
                let bytes = r.bytes(MAX_CLIENTBOUND_FRAME)?;
                P::BlockRegion(Arc::new(BlockRegion::decompress(x, y, z, xs, ys, zs, bytes)?))
            }
            id::CHUNK_BLOCKS_UPDATE => {
                let chunk_x = r.var_i32()?;
                let chunk_z = r.var_i32()?;
                let n = r.count(limits::BLOCK_CHANGES)?;
                let bytes = r.take(n.checked_mul(4).ok_or(DecodeError::Truncated)?)?;
                let changes = bytes
                    .chunks_exact(4)
                    .map(|c| BlockChange { x: c[0] >> 4, z: c[0] & 15, y: c[1], block: c[2], data: c[3] })
                    .collect();
                P::ChunkBlocksUpdate { chunk_x, chunk_z, changes }
            }
            id::BLOCK_UPDATE => {
                let (x, y, z) = read_xyz(&mut r)?;
                P::BlockUpdate { x, y, z, block: r.var_i32()?, data: r.var_i32()? }
            }
            id::BLOCK_EVENT => {
                let (x, y, z) = read_xyz(&mut r)?;
                P::BlockEvent { x, y, z, b0: r.var_i32()?, b1: r.var_i32()? }
            }
            id::BLOCK_ENTITY_DATA => {
                let (x, y, z) = read_xyz(&mut r)?;
                let bytes = r.bytes(MAX_BLOCK_ENTITY_TAG)?;
                let (_, tag) = pc_nbt::read(bytes).map_err(|e| DecodeError::Nbt(e.to_string()))?;
                P::BlockEntityData { x, y, z, tag: Box::new(tag) }
            }
            id::SIGN_UPDATE => {
                let (x, y, z) = read_xyz(&mut r)?;
                P::SignUpdate { x, y, z, lines: read_sign_lines(&mut r)? }
            }
            id::LEVEL_EVENT => {
                let event = r.var_i32()?;
                let (x, y, z) = read_xyz(&mut r)?;
                P::LevelEvent { event, x, y, z, data: r.var_i32()? }
            }
            id::EXPLODE => {
                let (x, y, z) = (r.f64()?, r.f64()?, r.f64()?);
                let radius = r.f32()?;
                let n = r.count(limits::EXPLOSION_BLOCKS)?;
                let (xp, yp, zp) = (x as i32, y as i32, z as i32);
                let mut to_blow = Vec::with_capacity(n.min(r.remaining()));
                for _ in 0..n {
                    let (dx, dy, dz) = read_xyz(&mut r)?;
                    to_blow.push(BlockPos::new(xp.wrapping_add(dx), yp.wrapping_add(dy), zp.wrapping_add(dz)));
                }
                P::Explode { x, y, z, radius, to_blow }
            }
            id::ADD_PLAYER => {
                let entity = r.entity()?;
                let name = r.str(limits::USERNAME)?;
                let (x, y, z) = read_position(&mut r)?;
                P::AddPlayer {
                    entity,
                    name,
                    x,
                    y,
                    z,
                    y_rot: r.angle()?,
                    x_rot: r.angle()?,
                    carried_item: r.opt_item()?,
                }
            }
            id::ADD_MOB => {
                let entity = r.entity()?;
                let kind = r.var_i32()?;
                let (x, y, z) = read_position(&mut r)?;
                let (y_rot, x_rot) = (r.angle()?, r.angle()?);
                P::AddMob { entity, kind, x, y, z, y_rot, x_rot, data: read_entity_data(&mut r)? }
            }
            id::ADD_ITEM_ENTITY => {
                let entity = r.entity()?;
                let item = r.item()?;
                let (x, y, z) = read_position(&mut r)?;
                let xd = r.grid(ITEM_MOTION_SCALE)?;
                let yd = r.grid(ITEM_MOTION_SCALE)?;
                let zd = r.grid(ITEM_MOTION_SCALE)?;
                P::AddItemEntity { entity, item, x, y, z, xd, yd, zd }
            }
            id::ADD_ENTITY => {
                let entity = r.entity()?;
                let kind = r.var_i32()?;
                let (x, y, z) = read_position(&mut r)?;
                let (y_rot, x_rot) = (r.angle()?, r.angle()?);
                let data = r.var_i32()?;
                let (xd, yd, zd) = read_motion(&mut r)?;
                P::AddEntity { entity, kind, x, y, z, y_rot, x_rot, data, xd, yd, zd }
            }
            id::ADD_PAINTING => {
                let entity = r.entity()?;
                let (x, y, z) = read_xyz(&mut r)?;
                P::AddPainting { entity, x, y, z, dir: r.var_i32()?, motive: r.str(limits::MOTIVE)? }
            }
            id::ADD_LEVEL_ENTITY => {
                let entity = r.entity()?;
                let kind = r.var_i32()?;
                let (x, y, z) = read_position(&mut r)?;
                P::AddLevelEntity { entity, kind, x, y, z }
            }
            id::REMOVE_ENTITY => P::RemoveEntity { entity: r.entity()? },
            id::MOVE_ENTITY => {
                let entity = r.entity()?;
                let flags = r.u8()?;
                if flags & !(HAS_POS | HAS_ROT) != 0 {
                    return Err(DecodeError::Invalid("unknown move flags"));
                }
                let delta = if flags & HAS_POS != 0 {
                    let (xa, ya, za) = read_position(&mut r)?;
                    Some(Delta { xa, ya, za })
                } else {
                    None
                };
                let rot =
                    if flags & HAS_ROT != 0 { Some(Rotation { y_rot: r.angle()?, x_rot: r.angle()? }) } else { None };
                P::MoveEntity { entity, delta, rot }
            }
            id::TELEPORT_ENTITY => {
                let entity = r.entity()?;
                let (x, y, z) = read_position(&mut r)?;
                P::TeleportEntity { entity, x, y, z, y_rot: r.angle()?, x_rot: r.angle()? }
            }
            id::SET_ENTITY_MOTION => {
                let entity = r.entity()?;
                let (xd, yd, zd) = read_motion(&mut r)?;
                P::SetEntityMotion { entity, xd, yd, zd }
            }
            id::SET_RIDING => P::SetRiding { rider: r.entity()?, ridden: r.opt_entity()? },
            id::ENTITY_EVENT => P::EntityEvent { entity: r.entity()?, event: r.u8()? as i8 },
            id::SET_ENTITY_DATA => P::SetEntityData { entity: r.entity()?, data: read_entity_data(&mut r)? },
            id::SET_EQUIPPED_ITEM => {
                P::SetEquippedItem { entity: r.entity()?, slot: r.var_i32()?, item: r.opt_item()? }
            }
            id::ANIMATE => P::Animate {
                entity: r.entity()?,
                action: Animation::from_id(r.u8()?).ok_or(DecodeError::Invalid("an unknown animation"))?,
            },
            id::TAKE_ITEM_ENTITY => P::TakeItemEntity { item: r.entity()?, player: r.entity()? },
            id::CONTAINER_OPEN => P::ContainerOpen {
                container: r.var_i32()?,
                kind: ContainerKind::from_id(r.u8()?).ok_or(DecodeError::Invalid("an unknown container"))?,
                title: r.str(limits::TITLE)?,
                size: r.var_i32()?,
            },
            id::CONTAINER_CLOSE => P::ContainerClose { container: r.var_i32()? },
            id::CONTAINER_SET_SLOT => {
                P::ContainerSetSlot { container: r.var_i32()?, slot: r.var_i32()?, item: r.opt_item()? }
            }
            id::CONTAINER_SET_CONTENT => {
                let container = r.var_i32()?;
                let n = r.count(limits::SLOTS)?;
                let items = (0..n).map(|_| r.opt_item()).collect::<Result<_, _>>()?;
                P::ContainerSetContent { container, items }
            }
            id::CONTAINER_SET_DATA => {
                P::ContainerSetData { container: r.var_i32()?, id: r.var_i32()?, value: r.var_i32()? }
            }
            id::CONTAINER_ACK => P::ContainerAck { container: r.var_i32()?, uid: r.var_i16()?, accepted: r.bool()? },
            id::ITEM_DATA => {
                P::ItemData { item: r.var_i32()?, aux: r.var_i32()?, data: r.bytes(limits::ITEM_DATA)?.to_vec() }
            }
            other => return Err(DecodeError::UnknownPacket(other)),
        };
        r.finish()?;
        Ok(packet)
    }
}

pub(super) fn put_xyz(out: &mut Vec<u8>, x: i32, y: i32, z: i32) {
    out.put_var_i32(x);
    out.put_var_i32(y);
    out.put_var_i32(z);
}

pub(super) fn read_xyz(r: &mut Reader) -> Result<(i32, i32, i32), DecodeError> {
    Ok((r.var_i32()?, r.var_i32()?, r.var_i32()?))
}

fn put_block_pos(out: &mut Vec<u8>, pos: BlockPos) {
    put_xyz(out, pos.x, pos.y, pos.z);
}

fn read_block_pos(r: &mut Reader) -> Result<BlockPos, DecodeError> {
    let (x, y, z) = read_xyz(r)?;
    Ok(BlockPos::new(x, y, z))
}

fn put_position(out: &mut Vec<u8>, x: f64, y: f64, z: f64) {
    out.put_grid(x, POSITION_SCALE);
    out.put_grid(y, POSITION_SCALE);
    out.put_grid(z, POSITION_SCALE);
}

fn read_position(r: &mut Reader) -> Result<(f64, f64, f64), DecodeError> {
    Ok((r.grid(POSITION_SCALE)?, r.grid(POSITION_SCALE)?, r.grid(POSITION_SCALE)?))
}

fn put_motion(out: &mut Vec<u8>, xd: f64, yd: f64, zd: f64) {
    out.put_grid(xd, MOTION_SCALE);
    out.put_grid(yd, MOTION_SCALE);
    out.put_grid(zd, MOTION_SCALE);
}

fn read_motion(r: &mut Reader) -> Result<(f64, f64, f64), DecodeError> {
    Ok((r.grid(MOTION_SCALE)?, r.grid(MOTION_SCALE)?, r.grid(MOTION_SCALE)?))
}

/// `MovePlayer`'s body, the same both ways: flags, then the position as doubles and the rotation as floats, as b1.7.3
/// sent them.
pub(super) fn put_move_player(
    out: &mut Vec<u8>,
    pos: &Option<PlayerPosition>,
    rot: &Option<Rotation>,
    on_ground: bool,
) {
    let flags = if pos.is_some() { HAS_POS } else { 0 }
        | if rot.is_some() { HAS_ROT } else { 0 }
        | if on_ground { ON_GROUND } else { 0 };
    out.put_u8(flags);
    if let Some(p) = pos {
        out.put_f64(p.x);
        out.put_f64(p.y);
        out.put_f64(p.y_view);
        out.put_f64(p.z);
    }
    if let Some(r) = rot {
        out.put_f32(r.y_rot);
        out.put_f32(r.x_rot);
    }
}

pub(super) type MovePlayerBody = (Option<PlayerPosition>, Option<Rotation>, bool);

pub(super) fn read_move_player(r: &mut Reader) -> Result<MovePlayerBody, DecodeError> {
    let flags = r.u8()?;
    if flags & !(HAS_POS | HAS_ROT | ON_GROUND) != 0 {
        return Err(DecodeError::Invalid("unknown move flags"));
    }
    let pos = if flags & HAS_POS != 0 {
        Some(PlayerPosition { x: r.f64()?, y: r.f64()?, y_view: r.f64()?, z: r.f64()? })
    } else {
        None
    };
    let rot = if flags & HAS_ROT != 0 { Some(Rotation { y_rot: r.f32()?, x_rot: r.f32()? }) } else { None };
    Ok((pos, rot, flags & ON_GROUND != 0))
}

pub(super) fn read_sign_lines(r: &mut Reader) -> Result<[String; 4], DecodeError> {
    Ok([r.str(limits::SIGN_LINE)?, r.str(limits::SIGN_LINE)?, r.str(limits::SIGN_LINE)?, r.str(limits::SIGN_LINE)?])
}

/// Synched data in b1.7.3's wire form (`SynchedEntityData.unpack`), which ends itself with 127.
fn read_entity_data(r: &mut Reader) -> Result<EntityData, DecodeError> {
    let rest = r.rest();
    let rest = &rest[..rest.len().min(MAX_ENTITY_DATA)];
    let (items, used) = SynchedEntityData::unpack(rest).map_err(|_| DecodeError::Invalid("bad synched entity data"))?;
    r.take(used)?;
    Ok(EntityData::from_packed(items))
}
