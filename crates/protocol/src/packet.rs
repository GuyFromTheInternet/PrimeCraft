//! The packets (Java: `network.packet`, the 53 classes `Packet.map` registers, and `PacketListener`). Each names the
//! b1.7.3 packet or packets it stands for, with b1.7.3's id.
//!
//! b1.7.3's packets are the reference for what state crosses and when, not for how it is encoded. A listener is a
//! `match` on [`ClientboundPacket`] or [`ServerboundPacket`].
//!
//! **Precision.** Values cross at full precision: positions and motion as `f64`, rotations as `f32`, counts and ids as
//! `i32`, item stacks whole. b1.7.3 rounded them on the way (positions to 32nds of a block, angles to 256ths of a turn,
//! motion to 8000ths, item counts to a byte); a server that wants b1.7.3's multiplayer rounding puts the rounded values
//! in. The TCP encoding ([`crate::codec`]) packs values that lie on b1.7.3's grids as compactly as b1.7.3 did and sends
//! any other value whole, so a packet arrives exactly as it was sent, over TCP as in memory.
//!
//! **Additions.** A few packets carry what b1.7.3's multiplayer never sent but its singleplayer client read straight
//! from the shared level: [`ClientboundPacket::Weather`], [`ClientboundPacket::BlockEntityData`], the clock in
//! [`ClientboundPacket::SetTime`], and the integrated server's [`ClientboundPacket::LevelConflict`],
//! [`ServerboundPacket::Pause`], [`ServerboundPacket::Effect`] and [`ServerboundPacket::GiveItem`].

use crate::chunk_data::{BlockRegion, ChunkSnapshot};
use pc_core::EntityId;
use pc_core::pos::BlockPos;
use pc_nbt::CompoundTag;
use pc_world::entity::synched_entity_data::{DataItem, DataValue, SynchedEntityData};
use pc_world::item::ItemStack;
use std::sync::Arc;

/// Server to client.
#[derive(Clone, Debug, PartialEq)]
pub enum ClientboundPacket {
    // ---- The connection ----------------------------------------------------------------------------------------------
    /// The server is closing the link, and why. (b1.7.3: `DisconnectPacket`, 255.)
    Disconnect { reason: String },
    /// Singleplayer: another copy of the game took the world (its `session.lock`), so the server stopped without
    /// saving it again, and the client leaves the level for `LevelConflictScreen`. (Not in b1.7.3, whose
    /// single-player game caught `LevelConflictException` itself.)
    LevelConflict,
    /// The answer to [`ServerboundPacket::Hello`]: the player is in, as this entity, in this world and dimension, with
    /// the level's clock and the spawn point. (b1.7.3: `LoginPacket`, 1, server to client, which carried the entity
    /// id, the seed and the dimension; the first `SetSpawnPositionPacket` and `SetTimePacket` followed it.)
    Welcome { entity: EntityId, seed: i64, dimension: i32, level_time: i64, spawn: BlockPos },
    /// Answer with the same id. (b1.7.3: `KeepAlivePacket`, 0, which had no id.)
    KeepAlive { id: i64 },
    /// A line for the chat. (b1.7.3: `ChatPacket`, 3; at most [`limits::CHAT`] characters.)
    Chat { message: String },

    // ---- The level -------------------------------------------------------------------------------------------------
    /// The level's clock, sent every second; the client counts ticks in between. (b1.7.3: `SetTimePacket`, 4, which
    /// carried `time` alone.) PrimeCraft's clock also has fast and held time (`Level.dayTimeSpeed`,
    /// `Level.fixedDayTime`), and a tick time that fast time does not move (`Level.getTickTime`), which its sky and
    /// wind read.
    SetTime { time: i64, tick_time: i64, day_time_speed: i32, fixed_day_time: Option<i64> },
    /// The world's spawn point, which the compass points at. (b1.7.3: `SetSpawnPositionPacket`, 6.)
    SetSpawnPosition { x: i32, y: i32, z: i32 },
    /// A message, or rain starting or stopping. (b1.7.3: `LevelNoticePacket`, 70.)
    LevelNotice { notice: LevelNotice },
    /// The rain and thunder levels the sky and the weather draw with, each tick they change. (Not in b1.7.3, whose
    /// multiplayer client set the rain to full or nothing on a notice, while its singleplayer client read the levels
    /// from the shared level as they faded.)
    Weather { rain_level: f32, thunder_level: f32 },

    // ---- The player --------------------------------------------------------------------------------------------------
    /// The player's health. (b1.7.3: `SetHealthPacket`, 8, a short.)
    SetHealth { health: i32 },
    /// The player respawns, in this dimension; a new dimension means a new level. (b1.7.3: `RespawnPacket`, 9.)
    Respawn { dimension: i32 },
    /// The server puts the player here. (b1.7.3: `MovePlayerPacket`, 10, and its `Pos`, `Rot` and `PosRot`, 11 to
    /// 13.) The client answers with the same packet, from its own position.
    MovePlayer { pos: Option<PlayerPosition>, rot: Option<Rotation>, on_ground: bool },
    /// A player lies down in the bed at this block. (b1.7.3: `UseBedPacket`, 17, whose action was always 0.)
    UseBed { entity: EntityId, x: i32, y: i32, z: i32 },
    /// A statistic goes up. (b1.7.3: `IncreaseStatPacket`, 200, with the amount in a byte.)
    IncreaseStat { stat: i32, amount: i32 },

    // ---- Chunks and blocks -------------------------------------------------------------------------------------------
    /// The client makes room for a chunk (`visible`), or forgets it. (b1.7.3: `ChunkVisibilityPacket`, 50.)
    ChunkVisibility { x: i32, z: i32, visible: bool },
    /// A whole chunk: blocks, data, block light and sky light. One snapshot is shared by every player it goes to.
    /// (b1.7.3: `BlockRegionUpdatePacket`, 51, of 16 × 128 × 16.)
    ChunkData(Arc<ChunkSnapshot>),
    /// A box of blocks, in b1.7.3's region layout. (b1.7.3: `BlockRegionUpdatePacket`, 51, of other sizes: the box
    /// round ten or more changes in a chunk in one tick.)
    BlockRegion(Arc<BlockRegion>),
    /// A few changed blocks of one chunk. (b1.7.3: `ChunkTilesUpdatePacket`, 52.)
    ChunkBlocksUpdate { chunk_x: i32, chunk_z: i32, changes: Vec<BlockChange> },
    /// One changed block. (b1.7.3: `TileUpdatePacket`, 53.)
    BlockUpdate { x: i32, y: i32, z: i32, block: i32, data: i32 },
    /// A block's event: a note played, a piston moving, a chest... (b1.7.3: `TileEventPacket`, 54.)
    BlockEvent { x: i32, y: i32, z: i32, b0: i32, b1: i32 },
    /// A block entity's saved tag, for what the client draws of it: a mob spawner's mob, a sign's text. (Not in
    /// b1.7.3, whose multiplayer client knew only signs, through `SignUpdatePacket`; its singleplayer client saw every
    /// block entity in the shared level.)
    BlockEntityData { x: i32, y: i32, z: i32, tag: Box<CompoundTag> },
    /// A sign's four lines. (b1.7.3: `SignUpdatePacket`, 130; each line at most [`limits::SIGN_LINE`] characters.)
    SignUpdate { x: i32, y: i32, z: i32, lines: [String; 4] },
    /// A level event: a door's sound, smoke, a record... (b1.7.3: `LevelEventPacket`, 61.)
    LevelEvent { event: i32, x: i32, y: i32, z: i32, data: i32 },
    /// An explosion and the blocks it blew, in the order the server's `Explosion.toBlow` gives, which decides the
    /// particles the client makes. (b1.7.3: `ExplodePacket`, 60.)
    Explode { x: f64, y: f64, z: f64, radius: f32, to_blow: Vec<BlockPos> },

    // ---- Entities ----------------------------------------------------------------------------------------------------
    /// Another player comes into view, holding this item. (b1.7.3: `AddPlayerPacket`, 20, which sent the item's id.)
    AddPlayer {
        entity: EntityId,
        name: String,
        x: f64,
        y: f64,
        z: f64,
        y_rot: f32,
        x_rot: f32,
        carried_item: Option<NetItem>,
    },
    /// A mob comes into view: its `EntityIO` id, place, rotation and synched data. (b1.7.3: `AddMobPacket`, 24.)
    AddMob { entity: EntityId, kind: i32, x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32, data: EntityData },
    /// A dropped item comes into view. (b1.7.3: `AddItemEntityPacket`, 21, motion in 128ths.)
    AddItemEntity { entity: EntityId, item: NetItem, x: f64, y: f64, z: f64, xd: f64, yd: f64, zd: f64 },
    /// Another entity comes into view: a boat, a minecart, TNT, a projectile, a falling block; `kind` is one of
    /// [`object`]. `data` is b1.7.3's: the owner of an arrow or fireball, and b1.7.3's client used the motion only
    /// when it was above 0. (b1.7.3: `AddEntityPacket`, 23, which sent no rotation.)
    AddEntity {
        entity: EntityId,
        kind: i32,
        x: f64,
        y: f64,
        z: f64,
        y_rot: f32,
        x_rot: f32,
        data: i32,
        xd: f64,
        yd: f64,
        zd: f64,
    },
    /// A painting comes into view, hung on the block at `x, y, z` facing `dir`. (b1.7.3: `AddPaintingPacket`, 25.)
    AddPainting { entity: EntityId, x: i32, y: i32, z: i32, dir: i32, motive: String },
    /// An entity of the whole level comes: `kind` 1 is lightning ([`LIGHTNING`]). (b1.7.3: `AddLevelEntityPacket`,
    /// 71.)
    AddLevelEntity { entity: EntityId, kind: i32, x: f64, y: f64, z: f64 },
    /// An entity leaves the client's view. (b1.7.3: `RemoveEntityPacket`, 29.)
    RemoveEntity { entity: EntityId },
    /// An entity moves by `delta` and turns to `rot`; either may be absent. (b1.7.3: `MoveEntityPacket`, 30, and its
    /// `Pos`, `Rot` and `PosRot`, 31 to 33, which moved in 32nds of a block, at most 4 blocks.)
    MoveEntity { entity: EntityId, delta: Option<Delta>, rot: Option<Rotation> },
    /// An entity jumps to a place. (b1.7.3: `TeleportEntityPacket`, 34. b1.7.3's client added 1/64 to `y`.)
    TeleportEntity { entity: EntityId, x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32 },
    /// An entity's motion. (b1.7.3: `SetEntityMotionPacket`, 28, in 8000ths, clamped to ±3.9 by the sender.)
    SetEntityMotion { entity: EntityId, xd: f64, yd: f64, zd: f64 },
    /// An entity gets on another, or off. (b1.7.3: `SetRidingPacket`, 39, with -1 for none.)
    SetRiding { rider: EntityId, ridden: Option<EntityId> },
    /// An entity's event: hurt, dead, a wolf's hearts... (b1.7.3: `EntityEventPacket`, 38.)
    EntityEvent { entity: EntityId, event: i8 },
    /// Synched data that changed. (b1.7.3: `SetEntityDataPacket`, 40.)
    SetEntityData { entity: EntityId, data: EntityData },
    /// What an entity holds (slot 0) or wears (1 to 4). (b1.7.3: `SetEquippedItemPacket`, 5: id and aux value.)
    SetEquippedItem { entity: EntityId, slot: i32, item: Option<NetItem> },
    /// An entity's animation. (b1.7.3: `AnimatePacket`, 18.)
    Animate { entity: EntityId, action: Animation },
    /// A player picks up an item entity. (b1.7.3: `TakeItemEntityPacket`, 22.)
    TakeItemEntity { item: EntityId, player: EntityId },

    // ---- Containers and items ----------------------------------------------------------------------------------------
    /// A container opens. (b1.7.3: `ContainerOpenPacket`, 100.)
    ContainerOpen { container: i32, kind: ContainerKind, title: String, size: i32 },
    /// The open container closes. (b1.7.3: `ContainerClosePacket`, 101.)
    ContainerClose { container: i32 },
    /// One slot; container -1 is the stack on the cursor. (b1.7.3: `ContainerSetSlotPacket`, 103.)
    ContainerSetSlot { container: i32, slot: i32, item: Option<NetItem> },
    /// Every slot. (b1.7.3: `ContainerSetContentPacket`, 104.)
    ContainerSetContent { container: i32, items: Vec<Option<NetItem>> },
    /// A furnace's progress and fuel. (b1.7.3: `ContainerSetDataPacket`, 105, with shorts.)
    ContainerSetData { container: i32, id: i32, value: i32 },
    /// Whether a click was taken. (b1.7.3: `ContainerAckPacket`, 106.)
    ContainerAck { container: i32, uid: i16, accepted: bool },
    /// An item's data: a map's colours or decorations. (b1.7.3: `ItemDataPacket`, 131, at most 255 bytes.)
    ItemData { item: i32, aux: i32, data: Vec<u8> },
}

/// Client to server.
#[derive(Clone, Debug, PartialEq)]
pub enum ServerboundPacket {
    /// The first packet: who is joining, speaking which protocol. (b1.7.3: `PreLoginPacket`, 2, and `LoginPacket`, 1.
    /// There is no online-mode check: that asked Mojang's servers.)
    Hello { protocol: i32, username: String },
    /// The answer to [`ClientboundPacket::KeepAlive`]. (b1.7.3: `KeepAlivePacket`, 0.)
    KeepAlive { id: i64 },
    /// The player is leaving. (b1.7.3: `DisconnectPacket`, 255.)
    Disconnect { reason: String },
    /// A chat line, or a command when it starts with `/`. (b1.7.3: `ChatPacket`, 3.)
    Chat { message: String },
    /// Where the player is and how it faces. (b1.7.3: `MovePlayerPacket`, 10, and `Pos`, `Rot`, `PosRot`, 11 to 13.)
    MovePlayer { pos: Option<PlayerPosition>, rot: Option<Rotation>, on_ground: bool },
    /// Steering what the player rides. (b1.7.3: `InputPacket`, 27.)
    Input { xa: f32, ya: f32, jumping: bool, sneaking: bool, x_rot: f32, y_rot: f32 },
    /// Digging at a block, or dropping the held item. (b1.7.3: `PlayerActionPacket`, 14.)
    PlayerAction { action: PlayerAction, x: i32, y: i32, z: i32, face: i32 },
    /// Using the held item on a block's face, or in the air when `face` is 255 (and `x, y, z` are -1). (b1.7.3:
    /// `UseItemPacket`, 15.)
    UseItem { x: i32, y: i32, z: i32, face: i32, item: Option<NetItem> },
    /// The hotbar slot held. (b1.7.3: `SetCarriedItemPacket`, 16.)
    SetCarriedItem { slot: i32 },
    /// Using or attacking an entity. (b1.7.3: `InteractPacket`, 7.)
    Interact { source: EntityId, target: EntityId, action: InteractAction },
    /// The player swings its arm. (b1.7.3: `AnimatePacket`, 18.)
    Animate { entity: EntityId, action: Animation },
    /// Sneaking, or leaving a bed. (b1.7.3: `PlayerCommandPacket`, 19.)
    PlayerCommand { entity: EntityId, action: PlayerCommand },
    /// The dead player asks to respawn. (b1.7.3: `RespawnPacket`, 9.)
    Respawn { dimension: i32 },
    /// A click in a container, with the stack the client expects to result. (b1.7.3: `ContainerClickPacket`, 102.)
    ContainerClick { container: i32, slot: i32, button: i32, uid: i16, shift_down: bool, item: Option<NetItem> },
    /// The player closes the container. (b1.7.3: `ContainerClosePacket`, 101.)
    ContainerClose { container: i32 },
    /// The client took back a refused click. (b1.7.3: `ContainerAckPacket`, 106.)
    ContainerAck { container: i32, uid: i16, accepted: bool },
    /// The text of a sign the player wrote. (b1.7.3: `SignUpdatePacket`, 130.)
    SignUpdate { x: i32, y: i32, z: i32, lines: [String; 4] },
    /// The pause menu opened or closed. b1.7.3's singleplayer stopped the world while a pausing screen was open; the
    /// integrated server does the same, and a dedicated server ignores it. (Not in b1.7.3.)
    Pause { paused: bool },
    /// An effect from PrimeCraft's effects screen that changes the world. (Not in b1.7.3: the screen changed the
    /// singleplayer level itself.)
    Effect { effect: Effect },
    /// An item from the effects screen's catalogue, for the player's inventory. (Not in b1.7.3.)
    GiveItem { item: NetItem },
}

/// Most characters in a string field, counted in UTF-16 units as Java counted them. A receiver refuses a longer one.
pub mod limits {
    /// The player's name (b1.7.3's `LoginPacket`).
    pub const USERNAME: usize = 16;
    /// A chat line (b1.7.3's `ChatPacket`; its server kicked for more than 100).
    pub const CHAT: usize = 119;
    /// A disconnect's reason (b1.7.3's `DisconnectPacket`).
    pub const REASON: usize = 100;
    /// A line of a sign (b1.7.3's `SignUpdatePacket`).
    pub const SIGN_LINE: usize = 15;
    /// A painting's motive (`Painting.Motive.MAX_MOTIVE_NAME_LENGTH`).
    pub const MOTIVE: usize = 13;
    /// A container's title (b1.7.3 wrote it with `writeUTF`).
    pub const TITLE: usize = 255;
    /// The bytes of an item's data (b1.7.3 sent the length in a byte).
    pub const ITEM_DATA: usize = 255;
    /// Slots in a container's content.
    pub const SLOTS: usize = 1024;
    /// Changes in one `ChunkBlocksUpdate` (b1.7.3's count was an unsigned short).
    pub const BLOCK_CHANGES: usize = 65535;
    /// Blocks in one explosion.
    pub const EXPLOSION_BLOCKS: usize = 65536;
}

/// `AddEntity`'s kinds, b1.7.3's numbers (`ViewedEntity.getAddPacket`).
pub mod object {
    pub const BOAT: i32 = 1;
    pub const MINECART: i32 = 10;
    pub const MINECART_CHEST: i32 = 11;
    pub const MINECART_FURNACE: i32 = 12;
    pub const PRIMED_TNT: i32 = 50;
    pub const ARROW: i32 = 60;
    pub const SNOWBALL: i32 = 61;
    pub const EGG: i32 = 62;
    pub const FIREBALL: i32 = 63;
    pub const FALLING_SAND: i32 = 70;
    pub const FALLING_GRAVEL: i32 = 71;
    pub const FISHING_HOOK: i32 = 90;
}

/// `AddLevelEntity`'s one kind: lightning.
pub const LIGHTNING: i32 = 1;

/// An item stack as it crosses. b1.7.3 wrote a stack as a short id, a byte count and a short aux value (damage); the
/// three cross whole here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NetItem {
    pub id: i32,
    pub count: i32,
    pub aux: i32,
}

impl NetItem {
    pub const fn new(id: i32, count: i32, aux: i32) -> Self {
        NetItem { id, count, aux }
    }

    /// The stack this stands for (`new ItemInstance(id, count, damage)`).
    pub fn to_stack(self) -> ItemStack {
        ItemStack::new(self.id, self.count, self.aux)
    }

    /// `Option<NetItem>` from an optional stack, as b1.7.3 wrote a null slot.
    pub fn of(stack: Option<&ItemStack>) -> Option<NetItem> {
        stack.map(NetItem::from)
    }
}

impl From<&ItemStack> for NetItem {
    fn from(stack: &ItemStack) -> Self {
        NetItem { id: stack.id, count: stack.count, aux: stack.get_aux_value() }
    }
}

impl From<NetItem> for ItemStack {
    fn from(item: NetItem) -> Self {
        item.to_stack()
    }
}

/// Which way an entity faces, in degrees: `y_rot` round the vertical (yaw), `x_rot` up and down (pitch).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rotation {
    pub y_rot: f32,
    pub x_rot: f32,
}

/// The position in `MovePlayer`. b1.7.3 filled `y` and `y_view` differently each way, and WP11 and WP13 keep that:
/// - the client sends its box's bottom as `y` and its own `y` (the eyes) as `y_view`;
/// - the server sends its player's `y` + 1.62 as `y` and its `y` as `y_view`;
/// - a riding client sends its motion in `x` and `z`, with -999 in `y` and `y_view`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerPosition {
    pub x: f64,
    pub y: f64,
    pub y_view: f64,
    pub z: f64,
}

/// A relative move: what to add to an entity's position, in blocks. On b1.7.3's grid of 32nds the sums are exact.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Delta {
    pub xa: f64,
    pub ya: f64,
    pub za: f64,
}

/// One block of a `ChunkBlocksUpdate`, at chunk-local `x` and `z` (0-15) and `y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockChange {
    pub x: u8,
    pub y: u8,
    pub z: u8,
    pub block: u8,
    pub data: u8,
}

/// Synched entity data as it crosses: the values in Java's order, as `SynchedEntityData.packAll` and `packDirty`
/// list them. An empty list is b1.7.3's null. Two lists are equal when their wire forms are (floats by their bits, as
/// `Float.equals`).
#[derive(Clone, Debug, Default)]
pub struct EntityData(pub Vec<DataItem>);

/// The most values one list may hold on the wire: b1.7.3's ids went up to 31, and a list held each id once.
pub const MAX_ENTITY_DATA: usize = 32;
/// The longest string value, in UTF-16 units (b1.7.3's `readString(dis, 64)`).
pub const MAX_ENTITY_DATA_STRING: usize = 64;

impl EntityData {
    /// What `pack_dirty` or `unpack` gave: `None` is the empty list.
    pub fn from_packed(items: Option<Vec<DataItem>>) -> Self {
        EntityData(items.unwrap_or_default())
    }

    /// Every value of an entity's data (`packAll`).
    pub fn all(data: &SynchedEntityData) -> Self {
        EntityData(data.pack_all())
    }

    pub fn items(&self) -> &[DataItem] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The wire form: a count, then each value as b1.7.3's header byte (`type << 5 | id`) and the value, its integers
    /// as varints. b1.7.3 ended its list with 127 instead of counting it, which left a float numbered 31 unsendable
    /// (its header is 127), and narrowed an item's id and aux value to shorts; neither happens here.
    pub fn to_wire(&self, out: &mut Vec<u8>) {
        use crate::codec::WireWrite;
        out.put_len(self.0.len());
        for item in &self.0 {
            out.put_u8(((item.get_type() << 5 | item.get_id() & 31) & 0xFF) as u8);
            match &item.value {
                DataValue::Byte(v) => out.put_u8(*v as u8),
                DataValue::Short(v) => out.put_var_i32(*v as i32),
                DataValue::Int(v) => out.put_var_i32(*v),
                DataValue::Float(v) => out.put_f32(*v),
                DataValue::String(v) => out.put_str(v),
                DataValue::ItemStack(v) => out.put_item(NetItem::from(v)),
                DataValue::Pos(v) => {
                    out.put_var_i32(v.x);
                    out.put_var_i32(v.y);
                    out.put_var_i32(v.z);
                }
            }
        }
    }

    /// Reads what [`EntityData::to_wire`] wrote.
    pub fn from_wire(r: &mut crate::codec::Reader) -> Result<Self, crate::codec::DecodeError> {
        let n = r.count(MAX_ENTITY_DATA)?;
        let mut items = Vec::with_capacity(n);
        for _ in 0..n {
            let header = r.u8()?;
            let id = (header & 31) as i32;
            let value = match header >> 5 {
                0 => DataValue::Byte(r.u8()? as i8),
                1 => DataValue::Short(r.var_i16()?),
                2 => DataValue::Int(r.var_i32()?),
                3 => DataValue::Float(r.f32()?),
                4 => DataValue::String(r.str(MAX_ENTITY_DATA_STRING)?),
                5 => DataValue::ItemStack(r.item()?.to_stack()),
                6 => DataValue::Pos(BlockPos::new(r.var_i32()?, r.var_i32()?, r.var_i32()?)),
                _ => return Err(crate::codec::DecodeError::Invalid("an unknown synched data type")),
            };
            items.push(DataItem::new(id, value));
        }
        Ok(EntityData(items))
    }
}

impl PartialEq for EntityData {
    fn eq(&self, other: &Self) -> bool {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        self.to_wire(&mut a);
        other.to_wire(&mut b);
        a == b
    }
}

/// `AnimatePacket`'s actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Animation {
    /// 1: `swing()`, sent both ways.
    SwingArm,
    /// 2: `animateHurt()`.
    Hurt,
    /// 3: the player gets out of bed (`stopSleepInBed`).
    WakeUp,
    /// 4: `prepareForTick()`.
    PrepareForTick,
}

impl Animation {
    /// b1.7.3's number.
    pub const fn id(self) -> u8 {
        match self {
            Animation::SwingArm => 1,
            Animation::Hurt => 2,
            Animation::WakeUp => 3,
            Animation::PrepareForTick => 4,
        }
    }

    pub const fn from_id(id: u8) -> Option<Self> {
        Some(match id {
            1 => Animation::SwingArm,
            2 => Animation::Hurt,
            3 => Animation::WakeUp,
            4 => Animation::PrepareForTick,
            _ => return None,
        })
    }
}

/// `PlayerCommandPacket`'s actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlayerCommand {
    /// 1.
    StartSneaking,
    /// 2.
    StopSneaking,
    /// 3: the "Leave bed" button.
    StopSleeping,
}

impl PlayerCommand {
    pub const fn id(self) -> u8 {
        match self {
            PlayerCommand::StartSneaking => 1,
            PlayerCommand::StopSneaking => 2,
            PlayerCommand::StopSleeping => 3,
        }
    }

    pub const fn from_id(id: u8) -> Option<Self> {
        Some(match id {
            1 => PlayerCommand::StartSneaking,
            2 => PlayerCommand::StopSneaking,
            3 => PlayerCommand::StopSleeping,
            _ => return None,
        })
    }
}

/// `PlayerActionPacket`'s actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlayerAction {
    /// 0: digging starts.
    StartDestroy,
    /// 1: b1.7.3's server ignored it, and its client never sent it.
    ContinueDestroy,
    /// 2: digging stops (the block broke, or the player let go).
    StopDestroy,
    /// 3: the server sends the block back if it is near.
    CheckBlock,
    /// 4: the held item is dropped.
    DropItem,
}

impl PlayerAction {
    pub const fn id(self) -> u8 {
        match self {
            PlayerAction::StartDestroy => 0,
            PlayerAction::ContinueDestroy => 1,
            PlayerAction::StopDestroy => 2,
            PlayerAction::CheckBlock => 3,
            PlayerAction::DropItem => 4,
        }
    }

    pub const fn from_id(id: u8) -> Option<Self> {
        Some(match id {
            0 => PlayerAction::StartDestroy,
            1 => PlayerAction::ContinueDestroy,
            2 => PlayerAction::StopDestroy,
            3 => PlayerAction::CheckBlock,
            4 => PlayerAction::DropItem,
            _ => return None,
        })
    }
}

/// `InteractPacket`'s actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InteractAction {
    /// 0: `player.interact(entity)`.
    Use,
    /// 1: `player.attack(entity)`.
    Attack,
}

impl InteractAction {
    pub const fn id(self) -> u8 {
        match self {
            InteractAction::Use => 0,
            InteractAction::Attack => 1,
        }
    }

    pub const fn from_id(id: u8) -> Option<Self> {
        Some(match id {
            0 => InteractAction::Use,
            1 => InteractAction::Attack,
            _ => return None,
        })
    }
}

/// `ContainerOpenPacket`'s types.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContainerKind {
    /// 0: a chest, or a chest minecart (a `SimpleContainer` of `size` slots).
    Chest,
    /// 1: a crafting table.
    Workbench,
    /// 2.
    Furnace,
    /// 3: b1.7.3's `openTrap`.
    Dispenser,
}

impl ContainerKind {
    pub const fn id(self) -> u8 {
        match self {
            ContainerKind::Chest => 0,
            ContainerKind::Workbench => 1,
            ContainerKind::Furnace => 2,
            ContainerKind::Dispenser => 3,
        }
    }

    pub const fn from_id(id: u8) -> Option<Self> {
        Some(match id {
            0 => ContainerKind::Chest,
            1 => ContainerKind::Workbench,
            2 => ContainerKind::Furnace,
            3 => ContainerKind::Dispenser,
            _ => return None,
        })
    }
}

/// `LevelNoticePacket`'s notices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LevelNotice {
    /// 0: "tile.bed.notValid", when the bed to respawn at is gone.
    BedNotValid,
    /// 1.
    StartRaining,
    /// 2.
    StopRaining,
}

impl LevelNotice {
    pub const fn id(self) -> u8 {
        match self {
            LevelNotice::BedNotValid => 0,
            LevelNotice::StartRaining => 1,
            LevelNotice::StopRaining => 2,
        }
    }

    pub const fn from_id(id: u8) -> Option<Self> {
        Some(match id {
            0 => LevelNotice::BedNotValid,
            1 => LevelNotice::StartRaining,
            2 => LevelNotice::StopRaining,
            _ => return None,
        })
    }
}

/// The effects of PrimeCraft's effects screen (`EffectsScreen.Effect`) that change the world, in the screen's order.
/// The rest (mist, aurora, rainbow, shooting star, particles) are the client's own and never cross.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    Sunrise,
    Noon,
    Sunset,
    Midnight,
    Moon,
    FastTime,
    HoldTime,
    Clear,
    Rain,
    Thunder,
    Lightning,
    Tnt,
    Fireball,
    BurningZombie,
    Creeper,
    Minecart,
    Torch,
    ClearInventory,
}

impl Effect {
    /// Every effect, in order; an effect's number is its place here.
    pub const ALL: [Effect; 18] = [
        Effect::Sunrise,
        Effect::Noon,
        Effect::Sunset,
        Effect::Midnight,
        Effect::Moon,
        Effect::FastTime,
        Effect::HoldTime,
        Effect::Clear,
        Effect::Rain,
        Effect::Thunder,
        Effect::Lightning,
        Effect::Tnt,
        Effect::Fireball,
        Effect::BurningZombie,
        Effect::Creeper,
        Effect::Minecart,
        Effect::Torch,
        Effect::ClearInventory,
    ];

    pub fn id(self) -> u8 {
        Self::ALL.iter().position(|&e| e == self).expect("every effect is in ALL") as u8
    }

    pub fn from_id(id: u8) -> Option<Self> {
        Self::ALL.get(id as usize).copied()
    }
}

/// What a link needs to know of a packet besides its contents.
pub trait PacketInfo {
    /// The packet's name, for logs.
    fn name(&self) -> &'static str;

    /// Whether b1.7.3 sent it through its slower queue (`Packet.shouldDelay`): chunks, block changes, signs and item
    /// data. A link counts how many of these wait to be sent ([`crate::Link::delayed_count`]), and b1.7.3's
    /// `ServerPlayer` sent a chunk only while fewer than 4 waited.
    fn is_delayed(&self) -> bool {
        false
    }

    /// About how many bytes the packet takes encoded, for a TCP link's backlog (b1.7.3's `getEstimatedSize`).
    fn estimated_size(&self) -> usize;
}

impl PacketInfo for ClientboundPacket {
    fn name(&self) -> &'static str {
        use ClientboundPacket as P;
        match self {
            P::Disconnect { .. } => "Disconnect",
            P::LevelConflict => "LevelConflict",
            P::Welcome { .. } => "Welcome",
            P::KeepAlive { .. } => "KeepAlive",
            P::Chat { .. } => "Chat",
            P::SetTime { .. } => "SetTime",
            P::SetSpawnPosition { .. } => "SetSpawnPosition",
            P::LevelNotice { .. } => "LevelNotice",
            P::Weather { .. } => "Weather",
            P::SetHealth { .. } => "SetHealth",
            P::Respawn { .. } => "Respawn",
            P::MovePlayer { .. } => "MovePlayer",
            P::UseBed { .. } => "UseBed",
            P::IncreaseStat { .. } => "IncreaseStat",
            P::ChunkVisibility { .. } => "ChunkVisibility",
            P::ChunkData(_) => "ChunkData",
            P::BlockRegion(_) => "BlockRegion",
            P::ChunkBlocksUpdate { .. } => "ChunkBlocksUpdate",
            P::BlockUpdate { .. } => "BlockUpdate",
            P::BlockEvent { .. } => "BlockEvent",
            P::BlockEntityData { .. } => "BlockEntityData",
            P::SignUpdate { .. } => "SignUpdate",
            P::LevelEvent { .. } => "LevelEvent",
            P::Explode { .. } => "Explode",
            P::AddPlayer { .. } => "AddPlayer",
            P::AddMob { .. } => "AddMob",
            P::AddItemEntity { .. } => "AddItemEntity",
            P::AddEntity { .. } => "AddEntity",
            P::AddPainting { .. } => "AddPainting",
            P::AddLevelEntity { .. } => "AddLevelEntity",
            P::RemoveEntity { .. } => "RemoveEntity",
            P::MoveEntity { .. } => "MoveEntity",
            P::TeleportEntity { .. } => "TeleportEntity",
            P::SetEntityMotion { .. } => "SetEntityMotion",
            P::SetRiding { .. } => "SetRiding",
            P::EntityEvent { .. } => "EntityEvent",
            P::SetEntityData { .. } => "SetEntityData",
            P::SetEquippedItem { .. } => "SetEquippedItem",
            P::Animate { .. } => "Animate",
            P::TakeItemEntity { .. } => "TakeItemEntity",
            P::ContainerOpen { .. } => "ContainerOpen",
            P::ContainerClose { .. } => "ContainerClose",
            P::ContainerSetSlot { .. } => "ContainerSetSlot",
            P::ContainerSetContent { .. } => "ContainerSetContent",
            P::ContainerSetData { .. } => "ContainerSetData",
            P::ContainerAck { .. } => "ContainerAck",
            P::ItemData { .. } => "ItemData",
        }
    }

    fn is_delayed(&self) -> bool {
        use ClientboundPacket as P;
        matches!(
            self,
            P::ChunkData(_)
                | P::BlockRegion(_)
                | P::ChunkBlocksUpdate { .. }
                | P::BlockUpdate { .. }
                | P::SignUpdate { .. }
                | P::BlockEntityData { .. }
                | P::ItemData { .. }
        )
    }

    fn estimated_size(&self) -> usize {
        use ClientboundPacket as P;
        let text = |s: &str| 2 + s.len();
        2 + match self {
            P::Disconnect { reason } => text(reason),
            P::Chat { message } => text(message),
            P::ChunkData(chunk) => chunk.estimated_size(),
            P::BlockRegion(region) => region.estimated_size(),
            P::ChunkBlocksUpdate { changes, .. } => 8 + changes.len() * 4,
            P::BlockEntityData { .. } => 64,
            P::SignUpdate { lines, .. } => 10 + lines.iter().map(|l| text(l)).sum::<usize>(),
            P::Explode { to_blow, .. } => 28 + to_blow.len() * 3,
            P::AddPlayer { name, .. } => 24 + text(name),
            P::AddMob { data, .. } => 20 + data.0.len() * 5,
            P::SetEntityData { data, .. } => 4 + data.0.len() * 5,
            P::AddPainting { motive, .. } => 16 + text(motive),
            P::ContainerOpen { title, .. } => 4 + text(title),
            P::ContainerSetContent { items, .. } => 4 + items.len() * 4,
            P::ItemData { data, .. } => 6 + data.len(),
            _ => 16,
        }
    }
}

impl PacketInfo for ServerboundPacket {
    fn name(&self) -> &'static str {
        use ServerboundPacket as P;
        match self {
            P::Hello { .. } => "Hello",
            P::KeepAlive { .. } => "KeepAlive",
            P::Disconnect { .. } => "Disconnect",
            P::Chat { .. } => "Chat",
            P::MovePlayer { .. } => "MovePlayer",
            P::Input { .. } => "Input",
            P::PlayerAction { .. } => "PlayerAction",
            P::UseItem { .. } => "UseItem",
            P::SetCarriedItem { .. } => "SetCarriedItem",
            P::Interact { .. } => "Interact",
            P::Animate { .. } => "Animate",
            P::PlayerCommand { .. } => "PlayerCommand",
            P::Respawn { .. } => "Respawn",
            P::ContainerClick { .. } => "ContainerClick",
            P::ContainerClose { .. } => "ContainerClose",
            P::ContainerAck { .. } => "ContainerAck",
            P::SignUpdate { .. } => "SignUpdate",
            P::Pause { .. } => "Pause",
            P::Effect { .. } => "Effect",
            P::GiveItem { .. } => "GiveItem",
        }
    }

    fn is_delayed(&self) -> bool {
        matches!(self, ServerboundPacket::SignUpdate { .. })
    }

    fn estimated_size(&self) -> usize {
        use ServerboundPacket as P;
        2 + match self {
            P::Hello { username, .. } => 6 + username.len(),
            P::Disconnect { reason } => 2 + reason.len(),
            P::Chat { message } => 2 + message.len(),
            P::SignUpdate { lines, .. } => 10 + lines.iter().map(|l| 2 + l.len()).sum::<usize>(),
            P::MovePlayer { .. } => 42,
            _ => 16,
        }
    }
}
