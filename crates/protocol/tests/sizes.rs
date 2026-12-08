//! What each packet costs on the wire next to what b1.7.3 paid for the same thing.
//!
//! b1.7.3's sizes are its `write` methods' bytes plus the id byte. Ours include the frame's length prefix, which
//! b1.7.3 did not need. The values are what b1.7.3's server sent: positions on its 32nds, motions on its 8000ths,
//! angles on its 256ths. Run with `--nocapture` for the table.
//!
//! ```sh
//! cargo test -p pc-protocol --test sizes -- --nocapture
//! ```

mod common;

use pc_core::EntityId;
use pc_core::pos::BlockPos;
use pc_protocol::codec::{Encode, framed_len};
use pc_protocol::packet::{Animation, BlockChange, Delta, EntityData, NetItem, PlayerAction, PlayerPosition, Rotation};
use pc_protocol::{ClientboundPacket as C, ServerboundPacket as S};
use pc_world::entity::synched_entity_data::{DataItem, DataValue};
use std::sync::Arc;

struct Row {
    name: &'static str,
    b173: usize,
    ours: usize,
    /// Whether ours must be no bigger.
    hot: bool,
}

fn row<P: Encode>(name: &'static str, b173: usize, packet: &P, hot: bool) -> Row {
    Row { name, b173, ours: framed_len(packet), hot }
}

const ENTITY: EntityId = EntityId(1234);
const X: f64 = 1_032.531_25;
const Y: f64 = 64.0;
const Z: f64 = -2040.25;

fn byte_angle(b: i32) -> f32 {
    (b * 360) as f32 / 256.0
}

#[test]
fn sizes_against_b173() {
    let rot = Rotation { y_rot: byte_angle(37), x_rot: byte_angle(-12) };
    let delta = Delta { xa: 0.156_25, ya: 0.0, za: -0.25 };
    let flags = EntityData(vec![DataItem::new(0, DataValue::Byte(0))]);
    let changes: Vec<BlockChange> =
        (0..10).map(|i| BlockChange { x: i, y: 60 + i, z: 15 - i, block: 4, data: 0 }).collect();
    let slots: Vec<Option<NetItem>> = (0..45).map(|i| (i % 2 == 0).then(|| NetItem::new(4, 64, 0))).collect();
    let to_blow: Vec<BlockPos> = (0..30).map(|i| BlockPos::new(1032 + i % 5, 63 - i / 10, -2040 + i % 3)).collect();
    let pos = PlayerPosition { x: 1_032.312_345_6, y: 64.0, y_view: 65.62, z: -2_040.987_654_3 };
    let look = Rotation { y_rot: 123.456_79, x_rot: -12.5 };

    let mut rows = vec![
        row("KeepAlive", 1, &C::KeepAlive { id: 24_000 }, false),
        row(
            "SetTime",
            9,
            &C::SetTime { time: 123_456, tick_time: 123_456, day_time_speed: 1, fixed_day_time: None },
            true,
        ),
        row("Chat, 19 characters", 41, &C::Chat { message: "<Steve> hello there".into() }, true),
        row(
            "Welcome (b1.7.3: Login + SetSpawnPosition)",
            16 + 13,
            &C::Welcome {
                entity: ENTITY,
                seed: -6_134_220_198_754_163_427,
                dimension: 0,
                level_time: 123_456,
                spawn: BlockPos::new(12, 64, -40),
            },
            true,
        ),
        row(
            "MoveEntity, position and rotation",
            10,
            &C::MoveEntity { entity: ENTITY, delta: Some(delta), rot: Some(rot) },
            true,
        ),
        row("MoveEntity, position", 8, &C::MoveEntity { entity: ENTITY, delta: Some(delta), rot: None }, true),
        row("MoveEntity, rotation", 7, &C::MoveEntity { entity: ENTITY, delta: None, rot: Some(rot) }, true),
        row(
            "TeleportEntity",
            19,
            &C::TeleportEntity { entity: ENTITY, x: X, y: Y, z: Z, y_rot: rot.y_rot, x_rot: rot.x_rot },
            true,
        ),
        row(
            "SetEntityMotion",
            11,
            &C::SetEntityMotion { entity: ENTITY, xd: 0.0125, yd: -627.0 / 8000.0, zd: 0.0 },
            true,
        ),
        row("SetEntityData, one byte", 8, &C::SetEntityData { entity: ENTITY, data: flags.clone() }, true),
        row(
            "AddMob, a zombie",
            23,
            &C::AddMob { entity: ENTITY, kind: 54, x: X, y: Y, z: Z, y_rot: rot.y_rot, x_rot: 0.0, data: flags },
            true,
        ),
        row(
            "AddPlayer, holding a sword",
            33,
            &C::AddPlayer {
                entity: ENTITY,
                name: "Steve".into(),
                x: X,
                y: Y,
                z: Z,
                y_rot: rot.y_rot,
                x_rot: rot.x_rot,
                carried_item: Some(NetItem::new(276, 1, 0)),
            },
            true,
        ),
        row(
            "AddItemEntity",
            25,
            &C::AddItemEntity {
                entity: ENTITY,
                item: NetItem::new(4, 1, 0),
                x: X,
                y: Y,
                z: Z,
                xd: 0.078_125,
                yd: 0.203_125,
                zd: -0.046_875,
            },
            true,
        ),
        row(
            "AddEntity, an arrow",
            28,
            &C::AddEntity {
                entity: ENTITY,
                kind: 60,
                x: X,
                y: Y + 1.5,
                z: Z,
                y_rot: rot.y_rot,
                x_rot: rot.x_rot,
                data: 1200,
                xd: 1.2,
                yd: 0.35,
                zd: -0.8,
            },
            true,
        ),
        row("RemoveEntity", 5, &C::RemoveEntity { entity: ENTITY }, true),
        row("EntityEvent", 6, &C::EntityEvent { entity: ENTITY, event: 2 }, true),
        row("Animate", 6, &C::Animate { entity: ENTITY, action: Animation::SwingArm }, true),
        row("BlockUpdate", 12, &C::BlockUpdate { x: 1032, y: 64, z: -2040, block: 4, data: 0 }, true),
        row(
            "ChunkBlocksUpdate, 10 blocks",
            11 + 40,
            &C::ChunkBlocksUpdate { chunk_x: 64, chunk_z: -128, changes },
            true,
        ),
        row("LevelEvent", 18, &C::LevelEvent { event: 1001, x: 1032, y: 64, z: -2040, data: 0 }, true),
        row("Explode, 30 blocks", 33 + 90, &C::Explode { x: X, y: Y, z: Z, radius: 4.0, to_blow }, true),
        row(
            "ContainerSetSlot",
            9,
            &C::ContainerSetSlot { container: 1, slot: 36, item: Some(NetItem::new(4, 64, 0)) },
            true,
        ),
        row(
            "ContainerSetContent, 45 slots",
            4 + 23 * 5 + 22 * 2,
            &C::ContainerSetContent { container: 0, items: slots },
            true,
        ),
        row(
            "MovePlayer, position and rotation (up)",
            42,
            &S::MovePlayer { pos: Some(pos), rot: Some(look), on_ground: true },
            false,
        ),
        row("MovePlayer, position (up)", 34, &S::MovePlayer { pos: Some(pos), rot: None, on_ground: true }, false),
        row("MovePlayer, rotation (up)", 10, &S::MovePlayer { pos: None, rot: Some(look), on_ground: true }, false),
        row("MovePlayer, on the ground (up)", 2, &S::MovePlayer { pos: None, rot: None, on_ground: true }, false),
        row(
            "PlayerAction (up)",
            12,
            &S::PlayerAction { action: PlayerAction::StartDestroy, x: 1032, y: 63, z: -2040, face: 1 },
            true,
        ),
        row(
            "UseItem, with an item (up)",
            16,
            &S::UseItem { x: 1032, y: 63, z: -2040, face: 1, item: Some(NetItem::new(4, 63, 0)) },
            true,
        ),
    ];

    // Whole chunks of real terrain, the bulk of what a server sends.
    let chunks = common::terrain(42, &[(0, 0), (1, 0), (-3, 2), (5, -7)]);
    let b173: usize = chunks.iter().map(|(_, b)| b).sum();
    let ours: usize = chunks.into_iter().map(|(c, _)| framed_len(&C::ChunkData(Arc::new(c)))).sum();
    rows.push(Row { name: "ChunkData, real terrain (mean of 4)", b173: b173 / 4, ours: ours / 4, hot: true });

    println!("| Packet | b1.7.3 | PrimeCraft | |");
    println!("|---|---:|---:|---:|");
    for r in &rows {
        let change = (r.ours as f64 / r.b173 as f64 - 1.0) * 100.0;
        println!("| {} | {} | {} | {:+.0}% |", r.name, r.b173, r.ours, change);
    }
    for r in &rows {
        if r.hot {
            assert!(r.ours <= r.b173, "{} takes {} bytes, b1.7.3 took {}", r.name, r.ours, r.b173);
        } else {
            assert!(r.ours <= r.b173 + 5, "{} takes {} bytes, b1.7.3 took {}", r.name, r.ours, r.b173);
        }
    }
}
