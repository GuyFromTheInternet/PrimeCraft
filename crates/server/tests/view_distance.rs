//! Singleplayer's view follows how far its client draws: b1.7.3's single-player game made every chunk its renderer
//! asked for, so the client's own server sends one chunk past the drawn square, and lets go of what the client no
//! longer draws when the render distance shrinks.

use pc_core::pos::ChunkPos;
use pc_protocol::packet::PlayerPosition;
use pc_protocol::{ClientLink, ClientboundPacket, PROTOCOL_VERSION, ServerboundPacket, WorldSettings, memory_pair};
use pc_server::stats::Stats;
use pc_server::{MinecraftServer, ServerOptions};
use pc_world::dimension::DimensionKind;
use pc_world::dimension::flat::FlatLayers;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

/// What the client knows: the chunks it was told to make room for, and those it was sent.
#[derive(Default)]
struct Client {
    visible: HashSet<ChunkPos>,
    sent: HashSet<ChunkPos>,
}

impl Client {
    fn hear(&mut self, link: &ClientLink) {
        let mut placed = false;
        while let Ok(Some(packet)) = link.try_recv() {
            match packet {
                ClientboundPacket::ChunkVisibility { x, z, visible } => {
                    let pos = ChunkPos::new(x, z);
                    if visible {
                        self.visible.insert(pos);
                    } else {
                        self.visible.remove(&pos);
                        self.sent.remove(&pos);
                    }
                }
                ClientboundPacket::BlockRegion(r) => {
                    self.sent.insert(ChunkPos::new(r.x >> 4, r.z >> 4));
                }
                ClientboundPacket::MovePlayer { pos: Some(p), rot, .. } => {
                    let pos = Some(PlayerPosition { x: p.x, y: p.y_view, y_view: p.y, z: p.z });
                    link.send(ServerboundPacket::MovePlayer { pos, rot, on_ground: false }).unwrap();
                    placed = true;
                }
                _ => {}
            }
        }
        if !placed {
            link.send(ServerboundPacket::MovePlayer { pos: None, rot: None, on_ground: true }).unwrap();
        }
    }

    /// The radius of the square of chunks the client holds round `c`, if it is a full square.
    fn radius_round(&self, c: ChunkPos, set: &HashSet<ChunkPos>) -> Option<i32> {
        let r = set.iter().map(|p| (p.x - c.x).abs().max((p.z - c.z).abs())).max()?;
        let full = (-r..=r).all(|x| (-r..=r).all(|z| set.contains(&ChunkPos::new(c.x + x, c.z + z))));
        full.then_some(r)
    }
}

#[test]
fn singleplayer_sends_as_far_as_its_client_draws() {
    let (link, server_end) = memory_pair();
    let (incoming_tx, incoming) = crossbeam_channel::unbounded();
    incoming_tx.send(server_end).unwrap();
    let settings =
        WorldSettings { name: "view".into(), level_name: None, seed: 4, username: "Tester".into(), start_time: 0 };
    let options = ServerOptions {
        overworld: DimensionKind::Flat(FlatLayers::parse("7,2*3,2").unwrap()),
        ..ServerOptions::integrated(settings.clone(), None)
    };
    let mut server = MinecraftServer::new(options, incoming, Arc::new(Stats::default())).unwrap();
    // The client draws 13 chunks each way (far) and says so before it logs in.
    let view = Arc::new(AtomicI32::new(13));
    server.follow_client_view(view.clone());
    link.send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: settings.username }).unwrap();

    let mut client = Client::default();
    let run = |server: &mut MinecraftServer, client: &mut Client, ticks: usize| {
        for _ in 0..ticks {
            server.tick();
            client.hear(&link);
        }
    };
    run(&mut server, &mut client, 5);
    let centre = {
        let hub = server.hub.lock();
        let p = &hub.players[0];
        ChunkPos::new(
            pc_server::player_view_map::view_chunk(p.x_view),
            pc_server::player_view_map::view_chunk(p.z_view),
        )
    };
    assert_eq!(client.radius_round(centre, &client.visible), Some(14), "one chunk past the 13 drawn");
    // 29 by 29 chunks at 16 a tick.
    for _ in 0..200 {
        if client.sent.len() == 29 * 29 {
            break;
        }
        run(&mut server, &mut client, 1);
    }
    assert_eq!(client.radius_round(centre, &client.sent), Some(14), "every chunk in view was sent");

    // Tiny: 3 drawn, 4 kept; the rest let go.
    view.store(3, Ordering::Release);
    run(&mut server, &mut client, 1);
    assert_eq!(client.radius_round(centre, &client.visible), Some(4));
    assert_eq!(client.radius_round(centre, &client.sent), Some(4));

    // Normal: 9 drawn, 10 kept, sent again.
    view.store(9, Ordering::Release);
    run(&mut server, &mut client, 60);
    assert_eq!(client.radius_round(centre, &client.visible), Some(10));
    assert_eq!(client.radius_round(centre, &client.sent), Some(10));
}
