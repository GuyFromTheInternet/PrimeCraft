//! The client against a scripted server over an in-memory link: a login, chunks, blocks set one at a time, in a chunk
//! and in a box, another player, a pig, an item and a boat that come, move, turn, teleport, swing, flinch and go, the
//! time and the player's health. Then a sign and a spawner the server fills, the inventory, a chest, a furnace, a
//! dispenser and a workbench the server opens and fills and the player clicks in, and a map's colours and markers.
//! After each tick the client must stand where b1.7.3's `ClientConnection` left its client: every entity's place,
//! motion, turn and flags, the server's place for it, the level's time, the player's health, the block entities, the
//! menus' slots, the stack on the cursor, the furnace's progress, the maps, and the packets the client sent. The
//! blocks at the end.
//!
//! b1.7.3's multiplayer had no packet for a spawner's state; the Java side loads the server's tag into it, as the
//! port's `BlockEntityData` does (see ClientPlayRef.java). Maps keep their data under their own number here, where
//! b1.7.3's client filed a map it had not seen under its own next number; the script's map is map 0, where the two
//! agree, and the test ends by checking a map 3.
//!
//! Regenerate the data with (see tools/java-ref/ClientPlayRef.java and tools/java-ref/agent/EntityRefAgent.java):
//!
//! ```sh
//! JDK="C:/Program Files/Java/jdk-25/bin"
//! "$JDK/javac" -d target/entityref/agent tools/java-ref/agent/EntityRefAgent.java
//! printf 'Premain-Class: EntityRefAgent\n' > target/entityref/manifest.txt
//! "$JDK/jar" cfm target/entityref/agent.jar target/entityref/manifest.txt -C target/entityref/agent .
//! "$JDK/java.exe" -javaagent:target/entityref/agent.jar \
//!   -cp "D:/Downoloads/MinecraftMod/minecraft/bin;target/entityref/agent.jar" tools/java-ref/ClientPlayRef.java \
//!   | gzip -9n > crates/client/tests/data/client_play.txt.gz
//! ```
//!
//! The Java side runs b1.7.3's own handlers on a `MultiPlayerLevel`, fed b1.7.3's packets; this side turns each into
//! the port's packet as a server would (places from 32nds, turns from 256ths, motion from 8000ths) and sends it over
//! the link to [`Play`], which ticks with no window and no keys.

mod common;

use common::{V, java_double, java_float, read_gz, send_line, terrain_chunk};
use pc_client::game::play::{NoFrame, Play};
use pc_client::player::local_player::LocalPlayer;
use pc_client::user::User;
use pc_core::pos::BlockPos;
use pc_core::{EntityId, randoms};
use pc_nbt::CompoundTag;
use pc_protocol::packet::{
    Animation, BlockChange, ContainerKind, Delta, EntityData, NetItem, PlayerPosition, Rotation,
};
use pc_protocol::{BlockRegion, ChunkSnapshot, ClientboundPacket, ServerLink, memory_pair};
use pc_world::block_entity::{MobSpawnerBlockEntity, SignBlockEntity};
use pc_world::entity::player::Player;
use pc_world::inventory::{AbstractContainerMenu, MenuKind};
use pc_world::item::ItemStack;
use pc_world::item::map::MapItem;
use pc_world::level::{Level, LevelSource};
use std::sync::Arc;

/// b1.7.3's turn from a byte: `b * 360 / 256.0F`.
fn rot(t: &str) -> f32 {
    (t.parse::<i8>().unwrap() as i32 * 360) as f32 / 256.0
}

fn int(t: &str) -> i32 {
    t.parse().unwrap()
}

/// A place in 32nds of a block, as the client's `xp / 32.0` reads it.
fn at(t: &str) -> f64 {
    int(t) as f64 / 32.0
}

/// A stack as `ID:COUNT:AUX`, or `-`.
fn net_item(t: &str) -> Option<NetItem> {
    (t != "-").then(|| {
        let v: Vec<i32> = t.split(':').map(int).collect();
        NetItem { id: v[0], count: v[1], aux: v[2] }
    })
}

/// A stack as the Java writes it: `ID:COUNT:AUX:POPTIME`, or `-`.
fn item_text(i: Option<&ItemStack>) -> String {
    i.map_or("-".to_owned(), |i| format!("{}:{}:{}:{}", i.id, i.count, i.get_aux_value(), i.pop_time))
}

/// A menu's slots that hold something, each as ` SLOT:ITEM`.
fn slots_text(menu: &AbstractContainerMenu, p: &dyn Player, level: &Level) -> String {
    (0..menu.slots.len() as i32)
        .filter_map(|i| menu.slot_get(i, p, level).map(|s| format!(" {i}:{}", item_text(Some(s)))))
        .collect()
}

/// The Java class of a menu.
fn menu_class(menu: &AbstractContainerMenu) -> &'static str {
    match menu.kind {
        MenuKind::Inventory(_) => "InventoryMenu",
        MenuKind::Crafting(_) => "CraftingMenu",
        MenuKind::Container(_) => "ContainerMenu",
        MenuKind::Furnace(_) => "FurnaceMenu",
        MenuKind::Trap(_) => "TrapMenu",
    }
}

/// The level's block entities in its list, as the Java's `be` lines: the words, and a spawner's two spins.
fn block_entity_lines(level: &Level) -> std::collections::VecDeque<(String, Vec<f64>)> {
    level
        .tile_entity_list
        .iter()
        .filter_map(|&(pos, _)| LevelSource::get_tile_entity(level, pos.x, pos.y, pos.z))
        .map(|e| {
            let b = e.base();
            let mut text = format!("{} {} {} {}", b.x, b.y, b.z, e.save_id());
            let mut doubles = Vec::new();
            if let Some(m) = e.downcast_ref::<MobSpawnerBlockEntity>() {
                text += &format!(" {} {}", m.entity_id, m.spawn_delay);
                doubles = vec![m.spin, m.o_spin];
            } else if let Some(sign) = e.downcast_ref::<SignBlockEntity>() {
                text += &format!(" {}", sign.messages.join("|"));
            }
            (text, doubles)
        })
        .collect()
}

/// `Arrays.hashCode(byte[])`.
fn java_hash(bytes: &[u8]) -> i32 {
    bytes.iter().fold(1i32, |h, &b| h.wrapping_mul(31).wrapping_add(b as i8 as i32))
}

/// A map's data as the Java's `map` line has it, after the number: the colours' hash and the markers, or `-`.
fn map_text(level: &mut Level, aux: i32) -> String {
    let id = format!("map_{aux}");
    MapItem::with_saved_data(level, &id, |data, _| {
        let markers: String =
            data.markers.iter().map(|m| format!(" {},{},{},{}", m.type_, m.x, m.z, m.rotation)).collect();
        format!("{}{markers}", java_hash(&data.colors))
    })
    .unwrap_or_else(|| "-".to_owned())
}

/// The port's packet for a `pk` line of b1.7.3's numbers.
fn packet(t: &[&str]) -> Vec<ClientboundPacket> {
    use ClientboundPacket as P;
    let id = || EntityId(int(t[1]));
    vec![match t[0] {
        "visible" => P::ChunkVisibility { x: int(t[1]), z: int(t[2]), visible: true },
        "chunk" => P::ChunkData(Arc::new(ChunkSnapshot::capture(&terrain_chunk(int(t[1]), int(t[2]))))),
        "region" => {
            let (xs, ys, zs) = (int(t[4]), int(t[5]), int(t[6]));
            let mut data = vec![0u8; BlockRegion::len_for(xs, ys, zs)];
            data[..(xs * ys * zs) as usize].fill(int(t[7]) as u8);
            P::BlockRegion(Arc::new(BlockRegion::new(int(t[1]), int(t[2]), int(t[3]), xs, ys, zs, data)))
        }
        "tile" => P::BlockUpdate { x: int(t[1]), y: int(t[2]), z: int(t[3]), block: int(t[4]), data: int(t[5]) },
        "tiles" => {
            let changes = t[3..]
                .iter()
                .map(|c| {
                    let v: Vec<u8> = c.split(',').map(|n| n.parse().unwrap()).collect();
                    BlockChange { x: v[0], y: v[1], z: v[2], block: v[3], data: v[4] }
                })
                .collect();
            P::ChunkBlocksUpdate { chunk_x: int(t[1]), chunk_z: int(t[2]), changes }
        }
        "moveplayer" => P::MovePlayer {
            pos: Some(PlayerPosition {
                x: java_double(t[1]),
                y: java_double(t[2]),
                y_view: java_double(t[3]),
                z: java_double(t[4]),
            }),
            rot: Some(Rotation { y_rot: java_float(t[5]), x_rot: java_float(t[6]) }),
            on_ground: false,
        },
        "addplayer" => P::AddPlayer {
            entity: id(),
            name: t[2].to_owned(),
            x: at(t[3]),
            y: at(t[4]),
            z: at(t[5]),
            y_rot: rot(t[6]),
            x_rot: rot(t[7]),
            carried_item: (int(t[8]) != 0).then(|| NetItem { id: int(t[8]), count: 1, aux: 0 }),
        },
        "addmob" => P::AddMob {
            entity: id(),
            kind: int(t[2]),
            x: at(t[3]),
            y: at(t[4]),
            z: at(t[5]),
            y_rot: rot(t[6]),
            x_rot: rot(t[7]),
            data: EntityData(Vec::new()),
        },
        "additem" => P::AddItemEntity {
            entity: id(),
            item: NetItem { id: int(t[8]), count: int(t[9]), aux: int(t[10]) },
            x: at(t[2]),
            y: at(t[3]),
            z: at(t[4]),
            xd: int(t[5]) as f64 / 128.0,
            yd: int(t[6]) as f64 / 128.0,
            zd: int(t[7]) as f64 / 128.0,
        },
        // b1.7.3 sent no turn here; its client set 0.
        "addentity" => P::AddEntity {
            entity: id(),
            kind: int(t[2]),
            x: at(t[3]),
            y: at(t[4]),
            z: at(t[5]),
            y_rot: 0.0,
            x_rot: 0.0,
            data: int(t[6]),
            xd: int(t[7]) as f64 / 8000.0,
            yd: int(t[8]) as f64 / 8000.0,
            zd: int(t[9]) as f64 / 8000.0,
        },
        "move" | "moverot" => P::MoveEntity {
            entity: id(),
            delta: Some(Delta { xa: at(t[2]), ya: at(t[3]), za: at(t[4]) }),
            rot: (t[0] == "moverot").then(|| Rotation { y_rot: rot(t[5]), x_rot: rot(t[6]) }),
        },
        "teleport" => P::TeleportEntity {
            entity: id(),
            x: at(t[2]),
            y: at(t[3]),
            z: at(t[4]),
            y_rot: rot(t[5]),
            x_rot: rot(t[6]),
        },
        "motion" => P::SetEntityMotion {
            entity: id(),
            xd: int(t[2]) as f64 / 8000.0,
            yd: int(t[3]) as f64 / 8000.0,
            zd: int(t[4]) as f64 / 8000.0,
        },
        "remove" => P::RemoveEntity { entity: id() },
        "time" => {
            let time = t[1].parse().unwrap();
            P::SetTime { time, tick_time: time, day_time_speed: 1, fixed_day_time: None }
        }
        "health" => P::SetHealth { health: int(t[1]) },
        "event" => P::EntityEvent { entity: id(), event: t[2].parse().unwrap() },
        "animate" => {
            assert_eq!(t[2], "1", "the script swings arms only");
            P::Animate { entity: id(), action: Animation::SwingArm }
        }
        "equip" => P::SetEquippedItem {
            entity: id(),
            slot: int(t[2]),
            item: (int(t[3]) >= 0).then(|| NetItem { id: int(t[3]), count: 1, aux: int(t[4]) }),
        },
        "sign" => {
            let lines: Vec<String> = t[4].split('|').map(str::to_owned).collect();
            P::SignUpdate { x: int(t[1]), y: int(t[2]), z: int(t[3]), lines: lines.try_into().unwrap() }
        }
        "spawner" => {
            let (x, y, z) = (int(t[1]), int(t[2]), int(t[3]));
            let mut tag = CompoundTag::new();
            tag.put_string("id", "MobSpawner");
            tag.put_int("x", x);
            tag.put_int("y", y);
            tag.put_int("z", z);
            tag.put_string("EntityId", t[4]);
            tag.put_short("Delay", t[5].parse().unwrap());
            P::BlockEntityData { x, y, z, tag: Box::new(tag) }
        }
        "open" => P::ContainerOpen {
            container: int(t[1]),
            kind: ContainerKind::from_id(t[2].parse().unwrap()).unwrap(),
            title: t[3..t.len() - 1].join(" "),
            size: int(t[t.len() - 1]),
        },
        "slot" => P::ContainerSetSlot { container: int(t[1]), slot: int(t[2]), item: net_item(t[3]) },
        "content" => {
            P::ContainerSetContent { container: int(t[1]), items: t[2..].iter().map(|i| net_item(i)).collect() }
        }
        "data" => P::ContainerSetData { container: int(t[1]), id: int(t[2]), value: int(t[3]) },
        "ack" => P::ContainerAck { container: int(t[1]), uid: t[2].parse().unwrap(), accepted: t[3] == "1" },
        "close" => P::ContainerClose { container: int(t[1]) },
        "map" => P::ItemData {
            item: pc_world::ids::item::MAP,
            aux: int(t[1]),
            data: (0..t[2].len()).step_by(2).map(|i| u8::from_str_radix(&t[2][i..i + 2], 16).unwrap()).collect(),
        },
        other => panic!("unknown packet {other}"),
    }]
}

struct Mismatches {
    reports: Vec<String>,
    count: usize,
    checked: usize,
}

impl Mismatches {
    fn note(&mut self, text: String) {
        self.count += 1;
        if self.reports.len() < 60 {
            self.reports.push(text);
        }
    }

    /// Compares values with Java's tokens; returns whether all matched.
    fn values(&mut self, ctx: &str, names: &[&str], rust: &[V], java: &[&str]) -> bool {
        self.checked += rust.len();
        let wrong: Vec<String> = rust
            .iter()
            .zip(java)
            .zip(names)
            .filter(|((v, j), _)| !v.matches(j))
            .map(|((v, j), n)| format!("{n} java {j} rust {v:?}"))
            .collect();
        if wrong.is_empty() && rust.len() == java.len() {
            return true;
        }
        self.note(format!("{ctx}: {}", wrong.join(", ")));
        false
    }
}

const E_NAMES: [&str; 10] = ["x", "y", "z", "xd", "yd", "zd", "y_rot", "x_rot", "on_ground", "removed"];

#[test]
fn client_follows_the_server_as_b173() {
    randoms::set_exact(true);
    let data = read_gz("client_play.txt.gz");
    let (client, server): (_, ServerLink) = memory_pair();
    let mut play = Play::new(User::new("tester"), true);
    play.connect(Arc::new(client));

    let mut m = Mismatches { reports: Vec::new(), count: 0, checked: 0 };
    let mut tick = 0;
    let mut sent = std::collections::VecDeque::new();
    // Rust's entities still to be met in this tick's `e` lines, last first.
    let mut rust_left: Vec<i32> = Vec::new();
    // Once an entity's line differs, its later lines are not compared: one cause, one report.
    let mut diverged: Vec<i32> = Vec::new();
    let mut packets = 0;
    // This tick's block entities, Rust's, still to be met in the `be` lines.
    let mut rust_be = std::collections::VecDeque::new();
    // Whether Java's lines showed an open menu this tick.
    let mut java_menu = false;
    let mut clicked = None;

    for line in data.lines() {
        let t: Vec<&str> = line.split(' ').collect();
        match t[0] {
            "#" => {}
            "login" => {
                let welcome = ClientboundPacket::Welcome {
                    entity: EntityId(int(t[1])),
                    seed: t[2].parse().unwrap(),
                    dimension: 0,
                    level_time: t[3].parse().unwrap(),
                    spawn: BlockPos::new(int(t[4]), int(t[5]), int(t[6])),
                };
                server.send(welcome).unwrap();
                packets += 1;
            }
            "pk" => {
                for p in packet(&t[1..]) {
                    server.send(p).unwrap();
                    packets += 1;
                }
            }
            "tick" => {
                if !rust_left.is_empty() {
                    m.note(format!("tick {tick}: rust's level also has {rust_left:?}"));
                }
                play.tick(None, &mut NoFrame);
                tick += 1;
                while let Ok(Some(p)) = server.try_recv() {
                    sent.push_back(p);
                }
                let cl = play.level.as_ref().expect("the level");
                rust_left = cl.level.entities.order.iter().rev().map(|id| id.0).collect();
                rust_be = block_entity_lines(&cl.level);
                java_menu = false;
            }
            "click" => {
                clicked = play.click_slot(int(t[1]), int(t[2]), t[3] == "1");
                while let Ok(Some(p)) = server.try_recv() {
                    sent.push_back(p);
                }
            }
            "clicked" => {
                m.checked += 1;
                let rust = item_text(clicked.as_ref());
                if rust != t[1] {
                    m.note(format!("tick {tick}: the click gave java {} rust {rust}", t[1]));
                }
            }
            "playerclose" => {
                play.close_container();
                while let Ok(Some(p)) = server.try_recv() {
                    sent.push_back(p);
                }
            }
            "be" => {
                m.checked += 1;
                let (java_text, java_doubles) =
                    if t[4] == "MobSpawner" { (t[1..7].join(" "), &t[7..9]) } else { (t[1..].join(" "), &t[0..0]) };
                match rust_be.pop_front() {
                    Some((text, doubles))
                        if text == java_text
                            && doubles.len() == java_doubles.len()
                            && doubles.iter().zip(java_doubles).all(|(d, j)| V::D(*d).matches(j)) => {}
                    other => m.note(format!("tick {tick}: block entity java {} rust {other:?}", t[1..].join(" "))),
                }
            }
            "inv" | "carried" | "menu" | "furnace" => {
                let level = &play.level.as_ref().unwrap().level;
                let p: &LocalPlayer = play.player_ref().expect("the player");
                let open = p.container_menu.as_deref();
                let rust = match t[0] {
                    "inv" => format!("inv{}", slots_text(p.inventory_menu.as_ref().unwrap(), p, level)),
                    "carried" => format!("carried {}", item_text(p.inventory.carried.as_ref())),
                    "menu" => {
                        java_menu = true;
                        open.map_or("no menu".to_owned(), |menu| {
                            format!("menu {} {}{}", menu.container_id, menu_class(menu), slots_text(menu, p, level))
                        })
                    }
                    _ => match open.map(|menu| &menu.kind) {
                        Some(MenuKind::Furnace(f)) => {
                            let v = [0, 1, 2].map(|id| f.furnace.get_data(level, id).to_string());
                            format!("furnace {}", v.join(" "))
                        }
                        _ => "no furnace".to_owned(),
                    },
                };
                m.checked += 1;
                if rust != line {
                    m.note(format!("tick {tick}: java {line}\n    rust {rust}"));
                }
            }
            "map" => {
                let cl = play.level.as_mut().unwrap();
                let rust = format!("map {} {}", t[1], map_text(&mut cl.level, int(t[1])));
                m.checked += 1;
                if rust != line {
                    m.note(format!("java {line}\n    rust {rust}"));
                }
            }
            "sent" => {
                let rust = sent.pop_front();
                let same = match rust.as_ref().and_then(send_line) {
                    Some((kind, values)) => {
                        m.checked += values.len();
                        kind == t[1] && values.iter().zip(&t[2..]).all(|(v, j)| v.matches(j))
                    }
                    None => false,
                };
                if !same {
                    m.note(format!("tick {tick}: java sent {}\n    rust sent {rust:?}", t[1..].join(" ")));
                }
            }
            "time" => {
                let rust = play.level.as_ref().unwrap().level.get_time();
                m.checked += 1;
                if rust.to_string() != t[1] {
                    m.note(format!("tick {tick}: time java {} rust {rust}", t[1]));
                }
            }
            "e" => {
                let id = int(t[1]);
                match rust_left.pop() {
                    Some(r) if r == id => {}
                    other => {
                        m.note(format!("tick {tick}: java's next entity is {id}, rust's {other:?}"));
                        rust_left.extend(other);
                        continue;
                    }
                }
                if diverged.contains(&id) {
                    continue;
                }
                let cl = play.level.as_ref().unwrap();
                let e = cl.level.entities.get(EntityId(id)).expect("the entity");
                let b = e.base();
                let rust = [
                    V::D(b.x),
                    V::D(b.y),
                    V::D(b.z),
                    V::D(b.xd),
                    V::D(b.yd),
                    V::D(b.zd),
                    V::F(b.y_rot),
                    V::F(b.x_rot),
                    V::B(b.on_ground),
                    V::B(b.removed),
                ];
                let mut same = m.values(&format!("tick {tick} entity {id}"), &E_NAMES, &rust, &t[2..12]);
                // The server's place for it, which the client keeps in blocks and b1.7.3 in 32nds.
                if let Some(pos) = cl.server_pos(EntityId(id)) {
                    let rust: Vec<String> = pos.iter().map(|p| ((p * 32.0) as i32).to_string()).collect();
                    m.checked += 3;
                    if rust != t[12..15] {
                        m.note(format!("tick {tick} entity {id}: server place java {:?} rust {rust:?}", &t[12..15]));
                        same = false;
                    }
                }
                if !same {
                    diverged.push(id);
                }
            }
            "pl" => {
                if let Some(r) = sent.pop_front() {
                    m.note(format!("tick {tick}: rust also sent {r:?}"));
                    sent.clear();
                }
                if !rust_be.is_empty() {
                    m.note(format!("tick {tick}: rust also has block entities {rust_be:?}"));
                    rust_be.clear();
                }
                let open = play.player_ref().and_then(|p| p.container_menu.as_ref().map(|m| m.container_id));
                if open.is_some() && !java_menu {
                    m.note(format!("tick {tick}: rust has menu {open:?} open, java none"));
                }
                let p: &LocalPlayer = play.player_ref().expect("the player");
                let rust = [p.health, p.hurt_time, p.invulnerable_time].map(|v| v.to_string());
                m.checked += 3;
                if rust != t[1..4] {
                    m.note(format!(
                        "tick {tick}: player health, hurt time, invulnerable time java {:?} rust {rust:?}",
                        &t[1..4]
                    ));
                }
            }
            "tile" => {
                let (x, y, z) = (int(t[1]), int(t[2]), int(t[3]));
                let level = &play.level.as_ref().unwrap().level;
                let rust = [level.get_tile(x, y, z), level.get_data(x, y, z)].map(|v| v.to_string());
                m.checked += 2;
                if rust != t[4..6] {
                    m.note(format!("block {x} {y} {z}: java {:?} rust {rust:?}", &t[4..6]));
                }
            }
            other => panic!("unknown line {other}"),
        }
    }

    // The client ended where b1.7.3's would: in the level, with the waiting screen closed.
    assert!(play.screen.is_none(), "the screen: {:?}", play.screen);

    // A map the client has not seen keeps its own number (b1.7.3's client filed it under map_1, its next).
    let column = vec![0, 3, 0, 9, 8, 7];
    server.send(ClientboundPacket::ItemData { item: pc_world::ids::item::MAP, aux: 3, data: column }).unwrap();
    play.tick(None, &mut NoFrame);
    let cl = play.level.as_mut().unwrap();
    let mut expected = vec![0u8; 16384];
    expected[3] = 9;
    expected[128 + 3] = 8;
    expected[256 + 3] = 7;
    assert_eq!(map_text(&mut cl.level, 3), java_hash(&expected).to_string(), "map 3 under its own number");
    assert_eq!(map_text(&mut cl.level, 1), "-", "no map 1");

    if m.count > 0 {
        panic!("the client differs from b1.7.3's in {} of {} values:\n{}", m.count, m.checked, m.reports.join("\n"));
    }
    eprintln!("client play: {} values over {tick} ticks and {packets} packets match b1.7.3", m.checked);
}
