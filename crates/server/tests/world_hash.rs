//! WP11's acceptance check for exact runs: singleplayer on seed 42, driven tick by tick, gives the Java game's
//! `worldhash`.
//!
//! The Java side is PrimeCraft's harness in exact mode (`-Dprimecraft.exact=true`), built by
//! `tools/java-ref/exact_harness.py`, started at the title screen (`--no-world`), with this script:
//!
//! ```text
//! freeze on
//! option renderdistance 3
//! world new hash 42 normal
//! genbench -4 -59 radius=14        (the second scene only)
//! worldhash radius=8
//! tickbench a ticks=1 warmup=0
//! waitframes 2
//! worldhash radius=8
//! tickbench b ticks=99 warmup=0
//! waitframes 2
//! worldhash radius=8
//! tickbench c ticks=900 warmup=0
//! waitframes 2
//! worldhash radius=8
//! ```
//!
//! - `freeze on` before the world keeps the frames from ticking it, so only `tickbench` does. Each of its ticks is the
//!   lightning flash, `tickEntities()`, `tick()` and one `updateLights()`: the integrated server's exact tick.
//! - A frozen world's frames still drain the light, once each. `waitframes 2` puts two between each `tickbench` and
//!   the next command; the test drains there too.
//! - The tiny render distance keeps the renderer from making chunks.
//! - The harness's new world is noon with the sky held there, clear weather that lasts, no mob spawning, and the player
//!   stood on the ground at its spawn.
//!
//! **Why the ticks need `genbench`.** b1.7.3's single-player game made a missing chunk whenever anything read it. A
//! water block ticked at the edge of the 19 × 19 chunks of random ticks reads into the next ring and makes that chunk,
//! with its population, in the middle of the tick. pc-world's level reads a missing chunk as air instead. So on a
//! fresh world the two games part in the first tick, at the first such read. `genbench` loads 14 chunks round the
//! player first, ring by ring, as its Java command does, so that no tick reads past what is loaded: the Java game made
//! no other chunk in these 1000 ticks.
//!
//! **Why the Java build is patched.** On Java 8 and later, b1.7.3's set of waiting block ticks can miss an entry it
//! holds (`exact_harness.py` explains how), and then schedules a block twice. b1.7.3 ran on Java 6, where it never
//! missed; the port keeps that. With the 333,458 ticks waiting after `genbench`, the unpatched Java game first misses
//! in tick 1, which moves a gravel fall by a tick at tick 337: it gives `99e679dd357b1280` after 1000 ticks. Ticks 0,
//! 1 and 100 are the same either way.

use pc_core::EntityId;
use pc_protocol::{ClientLink, ClientboundPacket, PROTOCOL_VERSION, ServerboundPacket, WorldSettings, memory_pair};
use pc_server::server_player::ServerPlayer;
use pc_server::stats::Stats;
use pc_server::world_hash::world_hash;
use pc_server::{MinecraftServer, ServerOptions};
use std::sync::Arc;

/// A `WORLDHASH` line of the Java game: ticks run, the hash, the blocks and things digests, and the entities.
type JavaHash = (i32, &'static str, &'static str, &'static str, usize);

/// The new world, before any tick.
const NEW_WORLD: [JavaHash; 1] = [(0, "fce55e20e03989a8", "f0b108a8271958d6", "75dd4573bae04c74", 2)];

/// After `genbench -4 -59 radius=14`.
const LOADED_WORLD: [JavaHash; 4] = [
    (0, "044d3e86cf6c74b1", "f321c514a9159400", "ffb6dab0b9e1b55c", 2),
    (1, "d61b04e46cf9d32d", "915b5338d936d07e", "9e84f8a67cd34545", 15),
    (100, "eff4fa33baf8a483", "1c6f28b4e3a8d7fc", "74e0926fd69a658e", 171),
    (1000, "8ed7bf6f64c22037", "08f98cd3c14525a2", "2c1af472921d9404", 271),
];

/// What the client heard: the player's entity, once it is in.
fn heard(client: &ClientLink) -> Option<EntityId> {
    let mut welcome = None;
    while let Ok(Some(packet)) = client.try_recv() {
        if let ClientboundPacket::Welcome { entity, .. } = packet {
            welcome = Some(entity);
        }
    }
    welcome
}

/// The client's part of a tick: a still `LocalPlayer` says where it stands. Put down with no motion, it has not landed
/// after its first move; every move after that lands it.
fn stand(client: &ClientLink, first: bool) {
    client.send(ServerboundPacket::MovePlayer { pos: None, rot: None, on_ground: !first }).unwrap();
}

fn player(server: &mut MinecraftServer, id: EntityId) -> &mut ServerPlayer {
    server.levels[0].level.entities.get_mut(id).and_then(|e| e.downcast_mut::<ServerPlayer>()).expect("the player")
}

/// The harness's `genbench <x> <z> radius=<radius>`: every chunk within `radius` of block `(x, z)`'s chunk, ring by
/// ring, `x` outer and `z` inner, then the light drained.
fn genbench(server: &mut MinecraftServer, x: i32, z: i32, radius: i32) {
    let (cx, cz) = (x >> 4, z >> 4);
    let sl = &mut server.levels[0];
    for ring in 0..=radius {
        for x in cx - ring..=cx + ring {
            for z in cz - ring..=cz + ring {
                if (x - cx).abs().max((z - cz).abs()) == ring {
                    sl.cache.create(&mut sl.level, x, z);
                }
            }
        }
    }
    while sl.level.update_lights() {}
}

/// Runs the script on an exact singleplayer server and checks each hash against the Java game's.
fn run_script(genbench_radius: Option<i32>, java: &[JavaHash]) {
    pc_core::randoms::set_exact(true);
    let (client, server_end) = memory_pair();
    let (incoming_tx, incoming) = crossbeam_channel::unbounded();
    incoming_tx.send(server_end).unwrap();
    let settings =
        WorldSettings { name: "hash".into(), level_name: None, seed: 42, username: "Tester".into(), start_time: 0 };
    let options = ServerOptions {
        spawn_monsters: false,
        spawn_animals: false,
        ..ServerOptions::integrated(settings.clone(), None)
    };
    let mut server = MinecraftServer::new(options, incoming, Arc::new(Stats::default())).unwrap();
    client.send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: settings.username }).unwrap();
    // The player logs in; the level waits for it, as the single-player game made its player before any tick.
    server.tick();
    let id = heard(&client).expect("logged in");

    // The harness's new world.
    let level = &mut server.levels[0].level;
    level.set_time(6000);
    level.fixed_day_time = 6000;
    level.info.raining = false;
    level.info.thundering = false;
    level.info.rain_time = 1_000_000_000;
    level.info.thunder_time = 1_000_000_000;
    level.set_rain_level(0.0);
    level.set_thunder_level(0.0);
    let (x, z) = {
        let p = player(&mut server, id);
        (p.x, p.z)
    };
    assert_eq!((x, z), (-3.5, -58.5), "the player starts where the Java game's did");
    let ground = server.levels[0].level.get_top_solid_block(x.floor() as i32, z.floor() as i32);
    // `TestHarness.teleport`, turned to -180 as `GameMode.initPlayer` turned a new single-player player.
    let p = player(&mut server, id);
    p.move_to(x, ground as f64, z, -180.0, 0.0);
    p.y_rot_o = -180.0;
    p.x_rot_o = 0.0;
    (p.xd, p.yd, p.zd) = (0.0, 0.0, 0.0);
    p.reset_fall_distance();
    p.y_body_rot = -180.0;
    p.y_body_rot_o = -180.0;
    p.on_ground = true;
    p.moves.position_accepted = true;
    (p.moves.x_last, p.moves.y_last, p.moves.z_last) = (p.x, p.y, p.z);
    let (ox, oz) = (p.x.floor() as i32, p.z.floor() as i32);

    if let Some(radius) = genbench_radius {
        genbench(&mut server, ox, oz, radius);
    }

    let mut ran = 0;
    for &(ticks, all, blocks, things, entities) in java {
        while ran < ticks {
            stand(&client, ran == 0);
            server.tick();
            heard(&client);
            ran += 1;
        }
        // The harness's frames between two commands each drain the light once more; `waitframes 2` makes sure of two.
        // Fewer than 500 boxes are left after each `tickbench` here, so they empty the queue.
        let level = &mut server.levels[0].level;
        while level.update_lights() {}
        let hash = world_hash(level, ox, oz, 8);
        println!("after {ticks:4} ticks: {hash}");
        assert_eq!(
            (hash.blocks.as_str(), hash.things.as_str(), hash.entities),
            (blocks, things, entities),
            "after {ticks} ticks"
        );
        assert_eq!(hash.all, all);
    }
}

/// Both scenes, one after the other: each starts the process's exact randoms afresh, which tests on parallel threads
/// would share.
/// - The new world, before any tick: generation, population, the start area's light, the items dropped while
///   populating, and the level's random.
/// - The loaded world over 1000 ticks: random ticks, block ticks, light, entities and the level's random.
#[test]
fn exact_singleplayer_hashes_as_the_java_game() {
    run_script(None, &NEW_WORLD);
    run_script(Some(14), &LOADED_WORLD);
}
