//! Seeded random packets of every kind, for the round-trip, TCP and size tests and the benchmark.

#![allow(dead_code)]

use pc_core::EntityId;
use pc_core::pos::BlockPos;
use pc_nbt::CompoundTag;
use pc_protocol::chunk_data::{BlockRegion, ChunkSnapshot};
use pc_protocol::packet::{
    Animation, BlockChange, ContainerKind, Delta, Effect, EntityData, InteractAction, LevelNotice, NetItem,
    PlayerAction, PlayerCommand, PlayerPosition, Rotation, limits,
};
use pc_protocol::{ClientboundPacket, ServerboundPacket};
use pc_world::chunk::Section;
use pc_world::chunk::data_layer::{SECTION_BYTES, SECTION_NIBBLES};
use pc_world::chunk::level_chunk::SECTIONS;
use pc_world::entity::synched_entity_data::{DataItem, DataValue};
use pc_world::item::ItemStack;
use std::sync::Arc;

/// SplitMix64: small, seeded, and the same everywhere.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// 0..n.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    pub fn bool(&mut self) -> bool {
        self.next_u64() & 1 == 1
    }

    /// One time in `n`.
    pub fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    pub fn u8(&mut self) -> u8 {
        self.next_u64() as u8
    }

    /// Any int, small ones most often, the extremes now and then.
    pub fn i32(&mut self) -> i32 {
        match self.below(6) {
            0 => [0, 1, -1, i32::MAX, i32::MIN, 127, -128][self.below(7)],
            1 => self.next_u64() as i32,
            2 => (self.next_u64() % 100_000) as i32 - 50_000,
            _ => (self.next_u64() % 200) as i32 - 100,
        }
    }

    pub fn i64(&mut self) -> i64 {
        match self.below(4) {
            0 => [0, 1, -1, i64::MAX, i64::MIN][self.below(5)],
            1 => self.next_u64() as i64,
            _ => (self.next_u64() % 10_000_000) as i64,
        }
    }

    /// A position: on b1.7.3's grid of 32nds mostly, off it often, now and then a value no grid holds.
    pub fn position(&mut self) -> f64 {
        match self.below(8) {
            0 => [0.0, -0.0, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, f64::MIN_POSITIVE, 5e-324][self.below(7)],
            1 | 2 => (self.next_u64() as i64 >> 12) as f64 / 32.0,
            3 | 4 => self.below(60_000_001) as f64 - 30_000_000.0 + self.below(1000) as f64 * 0.001,
            _ => ((self.next_u64() % 64_000_000) as i64 - 32_000_000) as f64 / 32.0,
        }
    }

    /// A motion: mostly what b1.7.3's `(int)(xd * 8000.0)` leaves, sometimes not.
    pub fn motion(&mut self, scale: f64) -> f64 {
        let raw = (self.next_u64() % 8_000_000) as f64 / 1_000_000.0 - 4.0;
        match self.below(4) {
            0 => raw,
            1 => [0.0, -0.0, 3.9, -3.9][self.below(4)],
            _ => (raw * scale) as i32 as f64 / scale,
        }
    }

    /// An angle in degrees: on b1.7.3's 256ths of a turn mostly.
    pub fn angle(&mut self) -> f32 {
        match self.below(4) {
            0 => (self.next_u64() % 1_000_000) as f32 / 1000.0 - 500.0,
            1 => [0.0, -0.0, -180.0, 180.0, 360.0, f32::INFINITY][self.below(6)],
            _ => ((self.below(255) as i32 - 127) * 360) as f32 / 256.0,
        }
    }

    /// Any float but NaN (which no `==` finds equal to itself).
    pub fn f32(&mut self) -> f32 {
        loop {
            let v = match self.below(3) {
                0 => f32::from_bits(self.next_u64() as u32),
                1 => self.below(2001) as f32 / 1000.0 - 1.0,
                _ => [0.0, -0.0, 1.0, f32::INFINITY, f32::MIN_POSITIVE][self.below(5)],
            };
            if !v.is_nan() {
                return v;
            }
        }
    }

    pub fn f64(&mut self) -> f64 {
        loop {
            let v = match self.below(3) {
                0 => f64::from_bits(self.next_u64()),
                1 => self.position(),
                _ => (self.next_u64() % 1_000_000) as f64 / 7.0,
            };
            if !v.is_nan() {
                return v;
            }
        }
    }

    /// A string of at most `max_units` UTF-16 units: ASCII, Cyrillic, CJK and astral characters (two units each).
    pub fn string(&mut self, max_units: usize) -> String {
        let target = match self.below(4) {
            0 => 0,
            1 => max_units,
            _ => self.below(max_units + 1),
        };
        let mut s = String::new();
        let mut units = 0;
        while units < target {
            let c = match self.below(5) {
                0 => char::from_u32(0x0410 + self.below(64) as u32).unwrap(),
                1 => char::from_u32(0x4E00 + self.below(1000) as u32).unwrap(),
                2 if units + 2 <= target => char::from_u32(0x1F600 + self.below(64) as u32).unwrap(),
                _ => char::from(b' ' + self.below(95) as u8),
            };
            units += c.len_utf16();
            s.push(c);
        }
        s
    }

    pub fn entity(&mut self) -> EntityId {
        EntityId(self.i32())
    }

    pub fn opt_entity(&mut self) -> Option<EntityId> {
        self.bool().then(|| self.entity())
    }

    pub fn item(&mut self) -> NetItem {
        NetItem::new(self.i32(), self.i32(), self.i32())
    }

    pub fn opt_item(&mut self) -> Option<NetItem> {
        self.bool().then(|| self.item())
    }

    pub fn block_pos(&mut self) -> BlockPos {
        BlockPos::new(self.i32(), self.i32(), self.i32())
    }

    pub fn bytes(&mut self, max: usize) -> Vec<u8> {
        let n = self.below(max + 1);
        (0..n).map(|_| self.u8()).collect()
    }

    /// Synched entity data with values of every kind, in the ranges b1.7.3's wire form holds.
    pub fn entity_data(&mut self) -> EntityData {
        let n = self.below(8);
        EntityData(
            (0..n)
                .map(|_| {
                    let (id, kind) = (self.below(32) as i32, self.below(7));
                    DataItem::new(id, self.data_value(kind))
                })
                .collect(),
        )
    }

    pub fn data_value(&mut self, kind: usize) -> DataValue {
        match kind {
            0 => DataValue::Byte(self.u8() as i8),
            1 => DataValue::Short(self.next_u64() as i16),
            2 => DataValue::Int(self.i32()),
            3 => DataValue::Float(self.f32()),
            4 => DataValue::String(self.string(64)),
            5 => DataValue::ItemStack(ItemStack::new(
                self.next_u64() as i16 as i32,
                self.next_u64() as i8 as i32,
                self.next_u64() as i16 as i32,
            )),
            _ => DataValue::Pos(self.block_pos()),
        }
    }

    /// A section in one of the shapes a chunk's can take: air or not, each layer uniform or not.
    pub fn section(&mut self) -> Section {
        let mut blocks = [0u8; SECTION_NIBBLES];
        match self.below(4) {
            0 => {}
            1 => blocks.fill(1 + self.below(90) as u8),
            2 => {
                for _ in 0..self.below(64) {
                    blocks[self.below(SECTION_NIBBLES)] = self.u8();
                }
            }
            _ => blocks.iter_mut().for_each(|b| *b = self.u8()),
        }
        let data = self.layer();
        let sky = self.layer();
        let block = self.layer();
        Section::from_arrays(&blocks, &data, &sky, &block)
    }

    fn layer(&mut self) -> [u8; SECTION_BYTES] {
        let mut layer = [0u8; SECTION_BYTES];
        match self.below(3) {
            0 => {
                let v = self.below(16) as u8;
                layer.fill(v | v << 4);
            }
            1 => {
                // A gradient, as sky light has.
                for (i, b) in layer.iter_mut().enumerate() {
                    let v = (15 - (i / 128) as u8).min(15);
                    *b = v | v << 4;
                }
            }
            _ => layer.iter_mut().for_each(|b| *b = self.u8()),
        }
        layer
    }

    pub fn chunk(&mut self) -> ChunkSnapshot {
        let mut sections: [Option<Section>; SECTIONS] = Default::default();
        let full = self.one_in(4);
        for s in &mut sections {
            if full || self.bool() {
                *s = Some(self.section());
            }
        }
        ChunkSnapshot::from_sections(self.i32() >> 4, self.i32() >> 4, sections)
    }

    pub fn region(&mut self) -> BlockRegion {
        let (xs, ys, zs) = (1 + self.below(16) as i32, 1 + self.below(32) as i32, 1 + self.below(16) as i32);
        let data = (0..BlockRegion::len_for(xs, ys, zs)).map(|_| self.u8()).collect();
        BlockRegion::new(self.i32(), self.below(128) as i32, self.i32(), xs, ys, zs, data)
    }

    pub fn compound(&mut self, depth: u32) -> CompoundTag {
        let mut tag = CompoundTag::new();
        for i in 0..self.below(6) {
            let name = format!("k{i}{}", self.string(4));
            match self.below(5) {
                0 => tag.put_int(name, self.i32()),
                1 => tag.put_string(name, self.string(30)),
                2 => tag.put_byte_array(name, self.bytes(40)),
                3 if depth < 3 => tag.put_compound(name, self.compound(depth + 1)),
                _ => tag.put_double(name, self.f64()),
            }
        }
        tag
    }

    fn pick<T>(&mut self, mut f: impl FnMut(u8) -> Option<T>) -> T {
        loop {
            if let Some(v) = f(self.below(32) as u8) {
                return v;
            }
        }
    }

    fn rotation(&mut self) -> Rotation {
        Rotation { y_rot: self.angle(), x_rot: self.angle() }
    }

    fn player_position(&mut self) -> PlayerPosition {
        PlayerPosition { x: self.f64(), y: self.f64(), y_view: self.f64(), z: self.f64() }
    }

    fn sign_lines(&mut self) -> [String; 4] {
        std::array::from_fn(|_| self.string(limits::SIGN_LINE))
    }
}

/// How many kinds of clientbound packet there are; [`clientbound_kind`] numbers them.
pub const CLIENTBOUND_KINDS: usize = 49;
/// How many kinds of serverbound packet there are; [`serverbound_kind`] numbers them.
pub const SERVERBOUND_KINDS: usize = 20;

/// A packet's kind, by number. Written without a catch-all, so a new packet does not compile until it is generated
/// here too.
pub fn clientbound_kind(p: &ClientboundPacket) -> usize {
    use ClientboundPacket as P;
    match p {
        P::Disconnect { .. } => 0,
        P::Welcome { .. } => 1,
        P::KeepAlive { .. } => 2,
        P::Chat { .. } => 3,
        P::SetTime { .. } => 4,
        P::SetSpawnPosition { .. } => 5,
        P::LevelNotice { .. } => 6,
        P::Weather { .. } => 7,
        P::SetHealth { .. } => 8,
        P::Respawn { .. } => 9,
        P::MovePlayer { .. } => 10,
        P::UseBed { .. } => 11,
        P::IncreaseStat { .. } => 12,
        P::ChunkVisibility { .. } => 13,
        P::ChunkData(_) => 14,
        P::BlockRegion(_) => 15,
        P::ChunkBlocksUpdate { .. } => 16,
        P::BlockUpdate { .. } => 17,
        P::BlockEvent { .. } => 18,
        P::BlockEntityData { .. } => 19,
        P::SignUpdate { .. } => 20,
        P::LevelEvent { .. } => 21,
        P::Explode { .. } => 22,
        P::AddPlayer { .. } => 23,
        P::AddMob { .. } => 24,
        P::AddItemEntity { .. } => 25,
        P::AddEntity { .. } => 26,
        P::AddPainting { .. } => 27,
        P::AddLevelEntity { .. } => 28,
        P::RemoveEntity { .. } => 29,
        P::MoveEntity { .. } => 30,
        P::TeleportEntity { .. } => 31,
        P::SetEntityMotion { .. } => 32,
        P::SetRiding { .. } => 33,
        P::EntityEvent { .. } => 34,
        P::SetEntityData { .. } => 35,
        P::SetEquippedItem { .. } => 36,
        P::Animate { .. } => 37,
        P::TakeItemEntity { .. } => 38,
        P::ContainerOpen { .. } => 39,
        P::ContainerClose { .. } => 40,
        P::ContainerSetSlot { .. } => 41,
        P::ContainerSetContent { .. } => 42,
        P::ContainerSetData { .. } => 43,
        P::ContainerAck { .. } => 44,
        P::ItemData { .. } => 45,
        // Two numbers spare for the shapes of MoveEntity that the generator makes separately.
        P::LevelConflict => 48,
    }
}

/// A random clientbound packet of kind `kind` (see [`clientbound_kind`]; 46 and 47 are more `MoveEntity`s and
/// `ChunkData`s, the commonest packets).
pub fn clientbound(rng: &mut Rng, kind: usize) -> ClientboundPacket {
    use ClientboundPacket as P;
    match kind {
        0 => P::Disconnect { reason: rng.string(limits::REASON) },
        1 => P::Welcome {
            entity: rng.entity(),
            seed: rng.i64(),
            dimension: rng.i32(),
            level_time: rng.i64(),
            spawn: rng.block_pos(),
        },
        2 => P::KeepAlive { id: rng.i64() },
        3 => P::Chat { message: rng.string(limits::CHAT) },
        4 => P::SetTime {
            time: rng.i64(),
            tick_time: rng.i64(),
            day_time_speed: rng.i32(),
            fixed_day_time: rng.bool().then(|| rng.i64()),
        },
        5 => P::SetSpawnPosition { x: rng.i32(), y: rng.i32(), z: rng.i32() },
        6 => P::LevelNotice { notice: rng.pick(LevelNotice::from_id) },
        7 => P::Weather { rain_level: rng.f32(), thunder_level: rng.f32() },
        8 => P::SetHealth { health: rng.i32() },
        9 => P::Respawn { dimension: rng.i32() },
        10 => P::MovePlayer {
            pos: rng.bool().then(|| rng.player_position()),
            rot: rng.bool().then(|| Rotation { y_rot: rng.f32(), x_rot: rng.f32() }),
            on_ground: rng.bool(),
        },
        11 => P::UseBed { entity: rng.entity(), x: rng.i32(), y: rng.i32(), z: rng.i32() },
        12 => P::IncreaseStat { stat: rng.i32(), amount: rng.i32() },
        13 => P::ChunkVisibility { x: rng.i32(), z: rng.i32(), visible: rng.bool() },
        14 | 47 => P::ChunkData(Arc::new(rng.chunk())),
        15 => P::BlockRegion(Arc::new(rng.region())),
        16 => P::ChunkBlocksUpdate {
            chunk_x: rng.i32(),
            chunk_z: rng.i32(),
            changes: (0..rng.below(300))
                .map(|_| BlockChange {
                    x: rng.below(16) as u8,
                    y: rng.u8(),
                    z: rng.below(16) as u8,
                    block: rng.u8(),
                    data: rng.u8(),
                })
                .collect(),
        },
        17 => P::BlockUpdate { x: rng.i32(), y: rng.i32(), z: rng.i32(), block: rng.i32(), data: rng.i32() },
        18 => P::BlockEvent { x: rng.i32(), y: rng.i32(), z: rng.i32(), b0: rng.i32(), b1: rng.i32() },
        19 => P::BlockEntityData { x: rng.i32(), y: rng.i32(), z: rng.i32(), tag: Box::new(rng.compound(0)) },
        20 => P::SignUpdate { x: rng.i32(), y: rng.i32(), z: rng.i32(), lines: rng.sign_lines() },
        21 => P::LevelEvent { event: rng.i32(), x: rng.i32(), y: rng.i32(), z: rng.i32(), data: rng.i32() },
        22 => {
            let (x, y, z) = (rng.position(), rng.position(), rng.position());
            let x = if x.is_finite() { x } else { 0.5 };
            let to_blow = (0..rng.below(200))
                .map(|_| {
                    BlockPos::new(
                        (x as i32).wrapping_add(rng.below(17) as i32 - 8),
                        rng.i32(),
                        (z as i32).wrapping_add(rng.below(17) as i32 - 8),
                    )
                })
                .collect();
            P::Explode { x, y, z, radius: rng.f32(), to_blow }
        }
        23 => P::AddPlayer {
            entity: rng.entity(),
            name: rng.string(limits::USERNAME),
            x: rng.position(),
            y: rng.position(),
            z: rng.position(),
            y_rot: rng.angle(),
            x_rot: rng.angle(),
            carried_item: rng.opt_item(),
        },
        24 => P::AddMob {
            entity: rng.entity(),
            kind: rng.i32(),
            x: rng.position(),
            y: rng.position(),
            z: rng.position(),
            y_rot: rng.angle(),
            x_rot: rng.angle(),
            data: rng.entity_data(),
        },
        25 => P::AddItemEntity {
            entity: rng.entity(),
            item: rng.item(),
            x: rng.position(),
            y: rng.position(),
            z: rng.position(),
            xd: rng.motion(128.0),
            yd: rng.motion(128.0),
            zd: rng.motion(128.0),
        },
        26 => P::AddEntity {
            entity: rng.entity(),
            kind: rng.i32(),
            x: rng.position(),
            y: rng.position(),
            z: rng.position(),
            y_rot: rng.angle(),
            x_rot: rng.angle(),
            data: rng.i32(),
            xd: rng.motion(8000.0),
            yd: rng.motion(8000.0),
            zd: rng.motion(8000.0),
        },
        27 => P::AddPainting {
            entity: rng.entity(),
            x: rng.i32(),
            y: rng.i32(),
            z: rng.i32(),
            dir: rng.i32(),
            motive: rng.string(limits::MOTIVE),
        },
        28 => P::AddLevelEntity {
            entity: rng.entity(),
            kind: rng.i32(),
            x: rng.position(),
            y: rng.position(),
            z: rng.position(),
        },
        29 => P::RemoveEntity { entity: rng.entity() },
        30 | 46 => P::MoveEntity {
            entity: rng.entity(),
            delta: rng.bool().then(|| Delta {
                xa: rng.below(255) as f64 / 32.0 - 4.0,
                ya: rng.motion(32.0),
                za: rng.position(),
            }),
            rot: rng.bool().then(|| rng.rotation()),
        },
        31 => P::TeleportEntity {
            entity: rng.entity(),
            x: rng.position(),
            y: rng.position(),
            z: rng.position(),
            y_rot: rng.angle(),
            x_rot: rng.angle(),
        },
        32 => P::SetEntityMotion {
            entity: rng.entity(),
            xd: rng.motion(8000.0),
            yd: rng.motion(8000.0),
            zd: rng.motion(8000.0),
        },
        33 => P::SetRiding { rider: rng.entity(), ridden: rng.opt_entity() },
        34 => P::EntityEvent { entity: rng.entity(), event: rng.u8() as i8 },
        35 => P::SetEntityData { entity: rng.entity(), data: rng.entity_data() },
        36 => P::SetEquippedItem { entity: rng.entity(), slot: rng.i32(), item: rng.opt_item() },
        37 => P::Animate { entity: rng.entity(), action: rng.pick(Animation::from_id) },
        38 => P::TakeItemEntity { item: rng.entity(), player: rng.entity() },
        39 => P::ContainerOpen {
            container: rng.i32(),
            kind: rng.pick(ContainerKind::from_id),
            title: rng.string(limits::TITLE),
            size: rng.i32(),
        },
        40 => P::ContainerClose { container: rng.i32() },
        41 => P::ContainerSetSlot { container: rng.i32(), slot: rng.i32(), item: rng.opt_item() },
        42 => P::ContainerSetContent {
            container: rng.i32(),
            items: (0..rng.below(100)).map(|_| rng.opt_item()).collect(),
        },
        43 => P::ContainerSetData { container: rng.i32(), id: rng.i32(), value: rng.i32() },
        44 => P::ContainerAck { container: rng.i32(), uid: rng.next_u64() as i16, accepted: rng.bool() },
        45 => P::ItemData { item: rng.i32(), aux: rng.i32(), data: rng.bytes(limits::ITEM_DATA) },
        48 => P::LevelConflict,
        _ => unreachable!("no clientbound kind {kind}"),
    }
}

pub fn serverbound_kind(p: &ServerboundPacket) -> usize {
    use ServerboundPacket as P;
    match p {
        P::Hello { .. } => 0,
        P::KeepAlive { .. } => 1,
        P::Disconnect { .. } => 2,
        P::Chat { .. } => 3,
        P::MovePlayer { .. } => 4,
        P::Input { .. } => 5,
        P::PlayerAction { .. } => 6,
        P::UseItem { .. } => 7,
        P::SetCarriedItem { .. } => 8,
        P::Interact { .. } => 9,
        P::Animate { .. } => 10,
        P::PlayerCommand { .. } => 11,
        P::Respawn { .. } => 12,
        P::ContainerClick { .. } => 13,
        P::ContainerClose { .. } => 14,
        P::ContainerAck { .. } => 15,
        P::SignUpdate { .. } => 16,
        P::Pause { .. } => 17,
        P::Effect { .. } => 18,
        P::GiveItem { .. } => 19,
    }
}

pub fn serverbound(rng: &mut Rng, kind: usize) -> ServerboundPacket {
    use ServerboundPacket as P;
    match kind {
        0 => P::Hello { protocol: rng.i32(), username: rng.string(limits::USERNAME) },
        1 => P::KeepAlive { id: rng.i64() },
        2 => P::Disconnect { reason: rng.string(limits::REASON) },
        3 => P::Chat { message: rng.string(limits::CHAT) },
        4 => P::MovePlayer {
            pos: rng.bool().then(|| rng.player_position()),
            rot: rng.bool().then(|| Rotation { y_rot: rng.f32(), x_rot: rng.f32() }),
            on_ground: rng.bool(),
        },
        5 => P::Input {
            xa: rng.f32(),
            ya: rng.f32(),
            jumping: rng.bool(),
            sneaking: rng.bool(),
            x_rot: rng.f32(),
            y_rot: rng.f32(),
        },
        6 => P::PlayerAction {
            action: rng.pick(PlayerAction::from_id),
            x: rng.i32(),
            y: rng.i32(),
            z: rng.i32(),
            face: rng.i32(),
        },
        7 => P::UseItem { x: rng.i32(), y: rng.i32(), z: rng.i32(), face: rng.i32(), item: rng.opt_item() },
        8 => P::SetCarriedItem { slot: rng.i32() },
        9 => P::Interact { source: rng.entity(), target: rng.entity(), action: rng.pick(InteractAction::from_id) },
        10 => P::Animate { entity: rng.entity(), action: rng.pick(Animation::from_id) },
        11 => P::PlayerCommand { entity: rng.entity(), action: rng.pick(PlayerCommand::from_id) },
        12 => P::Respawn { dimension: rng.i32() },
        13 => P::ContainerClick {
            container: rng.i32(),
            slot: rng.i32(),
            button: rng.i32(),
            uid: rng.next_u64() as i16,
            shift_down: rng.bool(),
            item: rng.opt_item(),
        },
        14 => P::ContainerClose { container: rng.i32() },
        15 => P::ContainerAck { container: rng.i32(), uid: rng.next_u64() as i16, accepted: rng.bool() },
        16 => P::SignUpdate { x: rng.i32(), y: rng.i32(), z: rng.i32(), lines: rng.sign_lines() },
        17 => P::Pause { paused: rng.bool() },
        18 => P::Effect { effect: rng.pick(Effect::from_id) },
        19 => P::GiveItem { item: rng.item() },
        _ => unreachable!("no serverbound kind {kind}"),
    }
}

/// Chunks of real terrain, made and lit from above as a new chunk is, each with the bytes b1.7.3's chunk packet
/// (`BlockRegionUpdatePacket` of the whole chunk: 18 bytes and its zlib-deflated region at Java's default level) took.
pub fn terrain(seed: i64, chunks: &[(i32, i32)]) -> Vec<(ChunkSnapshot, usize)> {
    use pc_world::chunk::LevelChunk;
    use pc_world::dimension::{Dimension, DimensionKind};
    use pc_world::level::{Level, LevelInfo};
    use std::io::Write;
    let generator = pc_worldgen::level_source_for(&Dimension::new(DimensionKind::Normal, seed), seed);
    chunks
        .iter()
        .map(|&(x, z)| {
            let blocks = generator.generate(x, z);
            let mut chunk = LevelChunk::from_blocks(x, z, &blocks[..]);
            chunk.recalc_heightmap_columns(false);
            let snapshot = ChunkSnapshot::capture(&chunk);
            let mut level = Level::new(LevelInfo::new(seed, "terrain"), DimensionKind::Normal);
            level.insert_chunk(Box::new(chunk));
            let region = BlockRegion::capture(&level, x * 16, 0, z * 16, 16, 128, 16);
            let mut zlib = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
            zlib.write_all(region.data()).unwrap();
            let b173 = 18 + zlib.finish().unwrap().len();
            (snapshot, b173)
        })
        .collect()
}
