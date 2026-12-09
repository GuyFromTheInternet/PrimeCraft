//! PrimeCraft's effects screen through singleplayer's server: the clock, held and fast time, the weather, what it
//! puts down ahead of the player, the cleared inventory, and its items, with what does not fit dropped. A dedicated
//! server does none of it, as the screen opened only offline.

use pc_protocol::packet::{Effect, NetItem, PlayerPosition, object};
use pc_protocol::{ClientLink, ClientboundPacket, PROTOCOL_VERSION, ServerboundPacket, WorldSettings, memory_pair};
use pc_server::server_player::ServerPlayer;
use pc_server::stats::Stats;
use pc_server::{MinecraftServer, ServerOptions};
use pc_world::dimension::DimensionKind;
use pc_world::dimension::flat::FlatLayers;
use std::sync::Arc;

/// What the client was sent: the clock, things that came into view, inventory slots.
#[derive(Default, Debug)]
struct Heard {
    time: Option<(i64, i32, Option<i64>)>,
    mobs: Vec<i32>,
    objects: Vec<i32>,
    items: Vec<NetItem>,
    lightning: usize,
    slots_emptied: usize,
}

fn start(dedicated: bool) -> (MinecraftServer, ClientLink) {
    let (client, server_end) = memory_pair();
    let (incoming_tx, incoming) = crossbeam_channel::unbounded();
    incoming_tx.send(server_end).unwrap();
    let settings =
        WorldSettings { name: "effects".into(), level_name: None, seed: 4, username: "Tester".into(), start_time: 0 };
    let mut options = if dedicated {
        let mut o = ServerOptions::dedicated(settings.clone(), Default::default());
        o.world_dir = None;
        o.rules.allow_flight = true;
        o
    } else {
        ServerOptions::integrated(settings.clone(), None)
    };
    options.overworld = DimensionKind::Flat(FlatLayers::parse("7,2*3,2").unwrap());
    options.view_distance = 3;
    // No natural spawning: the flat world is low enough for slimes, which would come into view with what the effects
    // put down.
    options.spawn_animals = false;
    options.spawn_monsters = false;
    let server = MinecraftServer::new(options, incoming, Arc::new(Stats::default())).unwrap();
    client.send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: settings.username }).unwrap();
    (server, client)
}

/// Ticks, the client answering as b1.7.3's did, and gathers what it heard.
fn ticks(server: &mut MinecraftServer, client: &ClientLink, n: usize) -> Heard {
    let mut heard = Heard::default();
    for _ in 0..n {
        server.tick();
        let mut placed = false;
        while let Ok(Some(packet)) = client.try_recv() {
            match packet {
                ClientboundPacket::SetTime { time, day_time_speed, fixed_day_time, .. } => {
                    heard.time = Some((time, day_time_speed, fixed_day_time))
                }
                ClientboundPacket::AddMob { kind, .. } => heard.mobs.push(kind),
                ClientboundPacket::AddEntity { kind, .. } => heard.objects.push(kind),
                ClientboundPacket::AddItemEntity { item, .. } => heard.items.push(item),
                ClientboundPacket::AddLevelEntity { .. } => heard.lightning += 1,
                ClientboundPacket::ContainerSetSlot { item: None, .. } => heard.slots_emptied += 1,
                ClientboundPacket::MovePlayer { pos: Some(p), rot, .. } => {
                    let pos = Some(PlayerPosition { x: p.x, y: p.y_view, y_view: p.y, z: p.z });
                    client.send(ServerboundPacket::MovePlayer { pos, rot, on_ground: true }).unwrap();
                    placed = true;
                }
                _ => {}
            }
        }
        if !placed {
            client.send(ServerboundPacket::MovePlayer { pos: None, rot: None, on_ground: true }).unwrap();
        }
    }
    heard
}

fn effect(server: &mut MinecraftServer, client: &ClientLink, effect: Effect) -> Heard {
    client.send(ServerboundPacket::Effect { effect }).unwrap();
    ticks(server, client, 3)
}

fn give(client: &ClientLink, id: i32, count: i32) {
    client.send(ServerboundPacket::GiveItem { item: NetItem { id, count, aux: 0 } }).unwrap();
}

fn inventory_count(server: &mut MinecraftServer, id: i32) -> i32 {
    let player_id = server.connections[0].id;
    let p = server.levels[0].level.entities.get(player_id).and_then(|e| e.downcast_ref::<ServerPlayer>()).unwrap();
    p.inventory.items.iter().flatten().filter(|s| s.id == id).map(|s| s.count).sum()
}

#[test]
fn the_effects_screen_in_singleplayer() {
    let (mut server, client) = start(false);
    ticks(&mut server, &client, 20);
    let level = |s: &MinecraftServer| s.levels[0].level.get_time();

    // The clock: on to noon, then held there while it runs on, moved while held, and let go from the time shown.
    let heard = effect(&mut server, &client, Effect::Noon);
    assert!(heard.time.is_some_and(|(t, _, _)| (6000..6004).contains(&t)), "{:?}", heard.time);
    let heard = effect(&mut server, &client, Effect::HoldTime);
    let held = heard.time.and_then(|t| t.2).expect("held");
    assert!((6000..6010).contains(&held), "held at {held}");
    let heard = effect(&mut server, &client, Effect::Sunset);
    assert_eq!(heard.time.map(|t| t.2), Some(Some(12000)));
    let heard = effect(&mut server, &client, Effect::HoldTime);
    let (time, _, fixed) = heard.time.unwrap();
    assert_eq!(fixed, None);
    assert!((12000..12004).contains(&(time % 24000)), "the clock goes on from the time shown: {time}");
    let heard = effect(&mut server, &client, Effect::FastTime);
    assert_eq!(heard.time.map(|t| t.1), Some(20));
    let heard = effect(&mut server, &client, Effect::FastTime);
    assert_eq!(heard.time.map(|t| t.1), Some(1));
    let before = level(&server);
    effect(&mut server, &client, Effect::Moon);
    assert!((24000..24004).contains(&(level(&server) - before)), "a day on");

    // The weather, for ten to twenty minutes.
    effect(&mut server, &client, Effect::Thunder);
    let info = &server.levels[0].level.info;
    assert!(info.raining && info.thundering);
    assert!((11990..24000).contains(&info.rain_time) && (11990..24000).contains(&info.thunder_time));
    effect(&mut server, &client, Effect::Clear);
    assert!(!server.levels[0].level.info.raining);

    // What it puts down ahead.
    assert_eq!(effect(&mut server, &client, Effect::Tnt).objects, [object::PRIMED_TNT]);
    assert_eq!(effect(&mut server, &client, Effect::Minecart).objects, [object::MINECART_FURNACE]);
    assert_eq!(effect(&mut server, &client, Effect::Fireball).objects, [object::FIREBALL]);
    assert_eq!(effect(&mut server, &client, Effect::Creeper).mobs, [50]);
    assert_eq!(effect(&mut server, &client, Effect::BurningZombie).mobs, [54]);
    assert_eq!(effect(&mut server, &client, Effect::Torch).items, [NetItem { id: 50, count: 1, aux: 0 }]);
    assert_eq!(effect(&mut server, &client, Effect::Lightning).lightning, 1);

    // Items: a full stack, then more than fits, whose rest is dropped; then the inventory cleared.
    give(&client, 1, 64);
    ticks(&mut server, &client, 2);
    assert_eq!(inventory_count(&mut server, 1), 64);
    for _ in 0..36 {
        give(&client, 4, 64);
    }
    let heard = ticks(&mut server, &client, 3);
    assert_eq!(inventory_count(&mut server, 4), 35 * 64);
    assert_eq!(heard.items, [NetItem { id: 4, count: 64, aux: 0 }], "the stack that did not fit");
    let heard = effect(&mut server, &client, Effect::ClearInventory);
    assert_eq!(inventory_count(&mut server, 1) + inventory_count(&mut server, 4), 0);
    assert_eq!(heard.slots_emptied, 36, "the client is told of each slot emptied");
}

#[test]
fn a_dedicated_server_does_no_effects() {
    let (mut server, client) = start(true);
    ticks(&mut server, &client, 20);
    effect(&mut server, &client, Effect::Thunder);
    assert!(!server.levels[0].level.info.thundering);
    give(&client, 1, 64);
    ticks(&mut server, &client, 2);
    assert_eq!(inventory_count(&mut server, 1), 0);
}
