//! Through a portal and back, on a server driven tick by tick: a player held in a portal for b1.7.3's 80 ticks goes to
//! the Nether, at an eighth of its place, into a portal the forcer builds there, and stands in it. It stays there while
//! it stands still, and goes back through that portal once its delay is over. Singleplayer makes the Nether on the way
//! in; the dedicated server has it from the start.

use pc_core::EntityId;
use pc_protocol::packet::PlayerPosition;
use pc_protocol::{ClientLink, ClientboundPacket, PROTOCOL_VERSION, ServerboundPacket, WorldSettings, memory_pair};
use pc_server::server_player::ServerPlayer;
use pc_server::stats::Stats;
use pc_server::{MinecraftServer, ServerOptions};
use pc_world::dimension::DimensionKind;
use pc_world::dimension::flat::FlatLayers;
use pc_world::ids::block;
use std::sync::Arc;

/// A server on a flat world in memory, with its client's end.
fn start(dedicated: bool) -> (MinecraftServer, ClientLink) {
    let (client, server_end) = memory_pair();
    let (incoming_tx, incoming) = crossbeam_channel::unbounded();
    incoming_tx.send(server_end).unwrap();
    let settings =
        WorldSettings { name: "nether".into(), level_name: None, seed: 4, username: "Tester".into(), start_time: 0 };
    let base = if dedicated {
        let mut base = ServerOptions::dedicated(settings.clone(), Default::default());
        base.world_dir = None;
        // This client never falls, so it hangs in the air where it is put.
        base.rules.allow_flight = true;
        base
    } else {
        ServerOptions::integrated(settings.clone(), None)
    };
    let options = ServerOptions {
        overworld: DimensionKind::Flat(FlatLayers::parse("7,2*3,2").unwrap()),
        view_distance: 3,
        ..base
    };
    let server = MinecraftServer::new(options, incoming, Arc::new(Stats::default())).unwrap();
    client.send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: settings.username }).unwrap();
    (server, client)
}

/// What the client heard this tick. It answers a placing as b1.7.3's client did, with the place sent back, and
/// otherwise says it is still there.
fn answer(client: &ClientLink, dimensions: &mut Vec<i32>) -> Option<EntityId> {
    let mut welcome = None;
    let mut placed = false;
    while let Ok(Some(packet)) = client.try_recv() {
        match packet {
            ClientboundPacket::Welcome { entity, .. } => welcome = Some(entity),
            ClientboundPacket::Respawn { dimension } => dimensions.push(dimension),
            ClientboundPacket::Disconnect { reason } => panic!("the server let the player go: {reason}"),
            ClientboundPacket::MovePlayer { pos: Some(p), rot, .. } => {
                let pos = Some(PlayerPosition { x: p.x, y: p.y_view, y_view: p.y, z: p.z });
                client.send(ServerboundPacket::MovePlayer { pos, rot, on_ground: false }).unwrap();
                placed = true;
            }
            _ => {}
        }
    }
    if !placed {
        client.send(ServerboundPacket::MovePlayer { pos: None, rot: None, on_ground: true }).unwrap();
    }
    welcome
}

fn with_player<R>(server: &mut MinecraftServer, id: EntityId, f: impl FnOnce(&mut ServerPlayer) -> R) -> Option<R> {
    let p = server.levels.iter_mut().find_map(|l| l.level.entities.get_mut(id)?.downcast_mut::<ServerPlayer>())?;
    Some(f(p))
}

#[test]
fn through_a_portal_and_back_in_singleplayer() {
    through_a_portal_and_back(false);
}

#[test]
fn through_a_portal_and_back_on_a_dedicated_server() {
    through_a_portal_and_back(true);
}

fn through_a_portal_and_back(dedicated: bool) {
    let (mut server, client) = start(dedicated);
    assert_eq!(server.levels.len(), if dedicated { 2 } else { 1 });
    let mut dimensions = Vec::new();
    let mut id = None;
    for _ in 0..20 {
        server.tick();
        id = id.or(answer(&client, &mut dimensions));
    }
    let id = id.expect("the player was let in");
    let (x0, z0) = with_player(&mut server, id, |p| (p.x, p.z)).unwrap();

    // Held in a portal: 80 ticks of 0.0125 each take it through.
    let mut ticks = 0;
    while dimensions.is_empty() {
        assert!(ticks < 200, "still in the overworld after {ticks} ticks in a portal");
        with_player(&mut server, id, |p| p.is_inside_portal = true);
        server.tick();
        answer(&client, &mut dimensions);
        ticks += 1;
    }
    assert_eq!(dimensions, [-1]);
    assert!((79..=82).contains(&ticks), "went through after {ticks} ticks");
    assert_eq!(server.levels.len(), 2, "the Nether is there");
    let nether = &server.levels[1].level;
    let p = nether.entities.get(id).expect("the player is in the Nether");
    let (x, y, z) = (p.base().x, p.base().y, p.base().z);
    assert!(
        (x - x0 / 8.0).abs() < 64.0 && (z - z0 / 8.0).abs() < 64.0,
        "({x}, {z}) is far from an eighth of ({x0}, {z0})"
    );
    let (bx, by, bz) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
    assert_eq!(nether.get_tile(bx, by, bz), block::PORTAL_TILE, "the player stands in a portal at ({x}, {y}, {z})");
    assert!(server.levels[0].level.entities.get(id).is_none(), "the overworld let the player go");

    // Standing in the portal it never goes back: every move inside sets its delay to 10 again (b1.7.3's
    // `handleInsidePortal`), so the portal's 80 ticks never start. The player's tick moves it, finds it in the portal,
    // and then counts one off; the dedicated server then moves it where the client says, inside again, while
    // singleplayer puts it there without a move, so the delay ends the tick at 10 or 9.
    for _ in 0..200 {
        server.tick();
        answer(&client, &mut dimensions);
    }
    assert_eq!(dimensions, [-1], "a player standing in the portal it came out of stays");
    assert_eq!(with_player(&mut server, id, |p| p.changing_dimension_delay), Some(if dedicated { 10 } else { 9 }));

    // As if it had stepped out for ten ticks and back in: the delay is over, and 80 ticks take it home.
    with_player(&mut server, id, |p| p.changing_dimension_delay = 0);
    let mut ticks = 0;
    while dimensions.len() < 2 {
        assert!(ticks < 200, "still in the Nether after {ticks} ticks in its portal");
        server.tick();
        answer(&client, &mut dimensions);
        ticks += 1;
    }
    assert!((79..=82).contains(&ticks), "went back after {ticks} ticks");
    assert_eq!(dimensions, [-1, 0], "came back through the portal it stood in");
    let back = with_player(&mut server, id, |p| (p.dimension, p.x, p.z)).unwrap();
    assert_eq!(back.0, 0);
    assert!(server.levels[0].level.entities.get(id).is_some(), "the player is home");
}
