//! Every packet survives its encoding unchanged, and no input makes decoding panic.

mod common;

use common::{CLIENTBOUND_KINDS, Rng, SERVERBOUND_KINDS, clientbound, clientbound_kind, serverbound, serverbound_kind};
use pc_core::EntityId;
use pc_protocol::codec::{Decode, DecodeError, Encode, encode_to_vec};
use pc_protocol::packet::{EntityData, NetItem, Rotation, limits};
use pc_protocol::{ClientboundPacket, ServerboundPacket};
use pc_world::entity::synched_entity_data::{DataItem, DataValue};
use pc_world::item::ItemStack;
use std::fmt::Debug;

const CASES: usize = 300;

fn round_trip<P: Encode + Decode + PartialEq + Debug>(packet: &P) -> Vec<u8> {
    let bytes = encode_to_vec(packet);
    match P::decode(&bytes) {
        Ok(back) => {
            assert_eq!(&back, packet, "decoded differently from {bytes:02x?}");
            // And the same bytes again: nothing is lost even where `==` cannot see it (NaN, -0.0).
            assert_eq!(encode_to_vec(&back), bytes);
        }
        Err(e) => panic!("{packet:?} did not decode: {e}"),
    }
    bytes
}

/// Every strict prefix and a byte too many are refused, without a panic.
fn refuses_damage<P: Decode + Debug>(bytes: &[u8]) {
    for n in 0..bytes.len() {
        if let Ok(p) = P::decode(&bytes[..n]) {
            panic!("{n} of {} bytes decoded as {p:?}", bytes.len());
        }
    }
    let mut longer = bytes.to_vec();
    longer.push(0);
    assert!(P::decode(&longer).is_err());
}

#[test]
fn every_clientbound_kind_is_generated() {
    let mut rng = Rng::new(1);
    for kind in (0..CLIENTBOUND_KINDS).filter(|k| !matches!(k, 46 | 47)) {
        assert_eq!(clientbound_kind(&clientbound(&mut rng, kind)), kind);
    }
}

#[test]
fn every_serverbound_kind_is_generated() {
    let mut rng = Rng::new(1);
    for kind in 0..SERVERBOUND_KINDS {
        assert_eq!(serverbound_kind(&serverbound(&mut rng, kind)), kind);
    }
}

#[test]
fn clientbound_packets_round_trip() {
    let mut rng = Rng::new(0x5EED);
    for kind in 0..CLIENTBOUND_KINDS {
        // Chunks are slow to compress in a debug build; fewer of those.
        let cases = if matches!(kind, 14 | 15 | 47) { CASES / 10 } else { CASES };
        for _ in 0..cases {
            let packet = clientbound(&mut rng, kind);
            let bytes = round_trip(&packet);
            if rng.one_in(10) {
                refuses_damage::<ClientboundPacket>(&bytes);
            }
        }
    }
}

#[test]
fn serverbound_packets_round_trip() {
    let mut rng = Rng::new(0xC0FFEE);
    for kind in 0..SERVERBOUND_KINDS {
        for _ in 0..CASES {
            let packet = serverbound(&mut rng, kind);
            let bytes = round_trip(&packet);
            if rng.one_in(5) {
                refuses_damage::<ServerboundPacket>(&bytes);
            }
        }
    }
}

#[test]
fn nan_and_negative_zero_cross_bit_for_bit() {
    let values = [f64::NAN, -f64::NAN, f64::from_bits(0x7FF0_0000_0000_0001), -0.0, f64::NEG_INFINITY];
    for v in values {
        let packet = ClientboundPacket::TeleportEntity {
            entity: EntityId(1),
            x: v,
            y: v,
            z: v,
            y_rot: v as f32,
            x_rot: f32::from_bits(0xFFC0_0001),
        };
        let bytes = encode_to_vec(&packet);
        let back = ClientboundPacket::decode(&bytes).unwrap();
        assert_eq!(encode_to_vec(&back), bytes);
        let ClientboundPacket::TeleportEntity { x, x_rot, .. } = back else { unreachable!() };
        assert_eq!(x.to_bits(), v.to_bits());
        assert_eq!(x_rot.to_bits(), 0xFFC0_0001);
    }
    let packet = ServerboundPacket::MovePlayer {
        pos: None,
        rot: Some(Rotation { y_rot: f32::NAN, x_rot: -0.0 }),
        on_ground: true,
    };
    let bytes = encode_to_vec(&packet);
    assert_eq!(encode_to_vec(&ServerboundPacket::decode(&bytes).unwrap()), bytes);
}

/// Each string at its limit (counted in UTF-16 units, astral characters two each), empty, and one over.
#[test]
fn strings_at_their_limits() {
    fn text(units: usize) -> String {
        // Astral characters where they fit, so that bytes, chars and units all differ.
        let mut s = "\u{1F600}".repeat(units / 2);
        if units % 2 == 1 {
            s.push('\u{0416}');
        }
        s
    }
    type Make<P> = fn(String) -> P;
    let clientbound: [(usize, Make<ClientboundPacket>); 6] = [
        (limits::REASON, |s| ClientboundPacket::Disconnect { reason: s }),
        (limits::CHAT, |s| ClientboundPacket::Chat { message: s }),
        (limits::USERNAME, |s| ClientboundPacket::AddPlayer {
            entity: EntityId(1),
            name: s,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            y_rot: 0.0,
            x_rot: 0.0,
            carried_item: None,
        }),
        (limits::MOTIVE, |s| ClientboundPacket::AddPainting {
            entity: EntityId(1),
            x: 0,
            y: 0,
            z: 0,
            dir: 0,
            motive: s,
        }),
        (limits::TITLE, |s| ClientboundPacket::ContainerOpen {
            container: 1,
            kind: pc_protocol::packet::ContainerKind::Chest,
            title: s,
            size: 27,
        }),
        (limits::SIGN_LINE, |s| ClientboundPacket::SignUpdate {
            x: 0,
            y: 0,
            z: 0,
            lines: [String::new(), String::new(), String::new(), s],
        }),
    ];
    for (limit, make) in clientbound {
        round_trip(&make(String::new()));
        round_trip(&make(text(limit)));
        let over = encode_to_vec(&make(text(limit + 1)));
        assert!(
            matches!(ClientboundPacket::decode(&over), Err(DecodeError::TooLong { .. })),
            "{limit} + 1 units were let through"
        );
    }
    let serverbound: [(usize, Make<ServerboundPacket>); 4] = [
        (limits::USERNAME, |s| ServerboundPacket::Hello { protocol: 2, username: s }),
        (limits::REASON, |s| ServerboundPacket::Disconnect { reason: s }),
        (limits::CHAT, |s| ServerboundPacket::Chat { message: s }),
        (limits::SIGN_LINE, |s| ServerboundPacket::SignUpdate {
            x: 0,
            y: 0,
            z: 0,
            lines: [s, String::new(), String::new(), String::new()],
        }),
    ];
    for (limit, make) in serverbound {
        round_trip(&make(String::new()));
        round_trip(&make(text(limit)));
        let over = encode_to_vec(&make(text(limit + 1)));
        assert!(matches!(ServerboundPacket::decode(&over), Err(DecodeError::TooLong { .. })));
    }
}

#[test]
fn lists_at_their_limits() {
    let items = vec![Some(NetItem::new(1, 64, 0)); limits::SLOTS];
    round_trip(&ClientboundPacket::ContainerSetContent { container: 0, items: items.clone() });
    let mut over = items;
    over.push(None);
    assert!(
        ClientboundPacket::decode(&encode_to_vec(&ClientboundPacket::ContainerSetContent {
            container: 0,
            items: over
        }))
        .is_err()
    );

    round_trip(&ClientboundPacket::ItemData { item: 358, aux: 0, data: vec![7; limits::ITEM_DATA] });
    let over = ClientboundPacket::ItemData { item: 358, aux: 0, data: vec![7; limits::ITEM_DATA + 1] };
    assert!(ClientboundPacket::decode(&encode_to_vec(&over)).is_err());

    round_trip(&ClientboundPacket::ContainerSetContent { container: 0, items: Vec::new() });
    round_trip(&ClientboundPacket::ChunkBlocksUpdate { chunk_x: 0, chunk_z: 0, changes: Vec::new() });
    round_trip(&ClientboundPacket::Explode { x: 0.5, y: 64.0, z: 0.5, radius: 4.0, to_blow: Vec::new() });
    round_trip(&ClientboundPacket::ItemData { item: 358, aux: 0, data: Vec::new() });
}

/// Synched data of each of the seven types b1.7.3 had, alone and together, and none at all.
#[test]
fn every_synched_data_type() {
    let mut rng = Rng::new(7);
    let mut all = Vec::new();
    for kind in 0..7 {
        for i in 0..20 {
            let item = DataItem::new(rng.below(32) as i32, rng.data_value(kind));
            if i < 4 {
                all.push(item.clone());
            }
            round_trip(&ClientboundPacket::SetEntityData { entity: EntityId(3), data: EntityData(vec![item]) });
        }
    }
    round_trip(&ClientboundPacket::SetEntityData { entity: EntityId(3), data: EntityData(all.clone()) });
    round_trip(&ClientboundPacket::AddMob {
        entity: EntityId(3),
        kind: 50,
        x: 0.5,
        y: 64.0,
        z: 0.5,
        y_rot: 0.0,
        x_rot: 0.0,
        data: EntityData(all),
    });
    let empty = round_trip(&ClientboundPacket::SetEntityData { entity: EntityId(3), data: EntityData(Vec::new()) });
    assert_eq!(empty.last(), Some(&0));
    // b1.7.3 could not send these: a float numbered 31 has the header 127, its end marker, and items were shorts.
    round_trip(&ClientboundPacket::SetEntityData {
        entity: EntityId(3),
        data: EntityData(vec![
            DataItem::new(31, DataValue::Float(1.5)),
            DataItem::new(30, DataValue::ItemStack(ItemStack::new(40_000, 300, -70_000))),
        ]),
    });
    // More values than ids is refused.
    let too_many = EntityData(vec![DataItem::new(0, DataValue::Byte(0)); 33]);
    let bytes = encode_to_vec(&ClientboundPacket::SetEntityData { entity: EntityId(3), data: too_many });
    assert!(ClientboundPacket::decode(&bytes).is_err());
}

#[test]
fn garbage_never_panics() {
    let mut rng = Rng::new(99);
    for _ in 0..20_000 {
        let bytes = rng.bytes(64);
        let _ = ClientboundPacket::decode(&bytes);
        let _ = ServerboundPacket::decode(&bytes);
    }
    // Garbage after a real packet's id.
    for id in 0..=255u8 {
        for _ in 0..50 {
            let mut bytes = vec![id];
            bytes.extend(rng.bytes(32));
            let _ = ClientboundPacket::decode(&bytes);
            let _ = ServerboundPacket::decode(&bytes);
        }
    }
}

#[test]
fn unknown_ids_and_bad_values_are_refused() {
    assert_eq!(ClientboundPacket::decode(&[2]), Err(DecodeError::UnknownPacket(2)));
    assert_eq!(ServerboundPacket::decode(&[200]), Err(DecodeError::UnknownPacket(200)));
    assert_eq!(ClientboundPacket::decode(&[]), Err(DecodeError::Truncated));
    // A bool that is neither 0 nor 1.
    assert!(ServerboundPacket::decode(&[140, 2]).is_err());
    // An unknown effect, animation and container.
    assert!(ServerboundPacket::decode(&[141, 18]).is_err());
    assert!(ServerboundPacket::decode(&[18, 2, 9]).is_err());
    assert!(ClientboundPacket::decode(&[100, 0, 9, 0, 0]).is_err());
}

/// `Hello` and `Disconnect` never change, so that any two versions can refuse each other politely.
#[test]
fn hello_and_disconnect_keep_their_layout() {
    let hello = encode_to_vec(&ServerboundPacket::Hello { protocol: 2, username: "Steve".into() });
    assert_eq!(hello, [&[1u8, 4, 5][..], b"Steve"].concat());
    let bye = encode_to_vec(&ClientboundPacket::Disconnect { reason: "Outdated server!".into() });
    assert_eq!(bye, [&[255u8, 16][..], b"Outdated server!"].concat());
    let bye = encode_to_vec(&ServerboundPacket::Disconnect { reason: "Quitting".into() });
    assert_eq!(bye, [&[255u8, 8][..], b"Quitting"].concat());
}
