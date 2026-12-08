//! The local player against b1.7.3's `MultiplayerLocalPlayer`, tick by tick, moved by the same keys and mouse turns on
//! the same test terrain: walking into a wall, jumping onto a step, stepping up slabs, sneaking at a tower's edges,
//! swimming and climbing out of a pool, climbing a ladder, falling from a pillar and looking round. After each tick
//! the player's place, motion, turn and flags must be Java's, and so must every packet it sent in that tick.
//!
//! Regenerate the data with (see tools/java-ref/LocalPlayerRef.java and tools/java-ref/agent/EntityRefAgent.java):
//!
//! ```sh
//! JDK="C:/Program Files/Java/jdk-25/bin"
//! "$JDK/javac" -d target/entityref/agent tools/java-ref/agent/EntityRefAgent.java
//! printf 'Premain-Class: EntityRefAgent\n' > target/entityref/manifest.txt
//! "$JDK/jar" cfm target/entityref/agent.jar target/entityref/manifest.txt -C target/entityref/agent .
//! "$JDK/java.exe" -javaagent:target/entityref/agent.jar \
//!   -cp "D:/Downoloads/MinecraftMod/minecraft/bin;target/entityref/agent.jar" tools/java-ref/LocalPlayerRef.java \
//!   | gzip -9n > crates/client/tests/data/local_player.txt.gz
//! ```
//!
//! The compiled Java game predates `util.Randoms`, so the agent seeds its entity randoms as an exact run does; this
//! test runs exact too. The keys in the data are named by what they do, and each side presses its own binding.

use pc_client::player::keyboard_input::{KeyboardInput, MovementKeys};
use pc_client::player::local_player::LocalPlayer;
use pc_core::randoms;
use pc_protocol::{ServerLink, ServerboundPacket, memory_pair};
use pc_world::chunk::LevelChunk;
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo};
use std::collections::VecDeque;
use std::io::Read;
use std::sync::Arc;

fn read_gz(name: &str) -> String {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).unwrap();
    text
}

// ---- The terrain ------------------------------------------------------------------------------------------------------

const STONE: u8 = 1;
const GRASS: u8 = 2;
const CALM_WATER: u8 = 9;
const SLAB: u8 = 44;
const LADDER: u8 = 65;

/// `LocalPlayerRef.block`: a grass floor at y 63 with a pool, a wall, a tower, a step and slabs, a ladder on a column
/// and a pillar.
fn block(x: i32, y: i32, z: i32) -> u8 {
    if (8..=13).contains(&x) && (-3..=3).contains(&z) && (60..=63).contains(&y) {
        return CALM_WATER;
    }
    if y < 63 {
        return STONE;
    }
    if y == 63 {
        return GRASS;
    }
    if x == 5 && (-3..=3).contains(&z) && y <= 66 {
        return STONE;
    }
    if (-6..=-3).contains(&x) && (-2..=2).contains(&z) && y <= 67 {
        return STONE;
    }
    if z == -6 && (-1..=1).contains(&x) && y == 64 {
        return STONE;
    }
    if z == -6 && (2..=3).contains(&x) && y == 64 {
        return SLAB;
    }
    if x == -2 && z == 8 && y <= 71 {
        return STONE;
    }
    if x == -1 && z == 8 && y <= 71 {
        return LADDER;
    }
    if (0..=1).contains(&x) && (12..=13).contains(&z) && y <= 75 {
        return STONE;
    }
    0
}

/// `LocalPlayerRef.buildLevel`: 7 × 7 chunks, online and at difficulty 3 as a client's level is.
fn build_level() -> Level {
    let mut level = Level::new(LevelInfo::new(42, "ref"), DimensionKind::Normal);
    for cx in -3..=3 {
        for cz in -3..=3 {
            let mut blocks = vec![0u8; 32768];
            for x in 0..16 {
                for z in 0..16 {
                    for y in 0..128 {
                        blocks[(x << 11 | z << 7 | y) as usize] = block(cx * 16 + x, y, cz * 16 + z);
                    }
                }
            }
            let mut chunk = LevelChunk::from_blocks(cx, cz, &blocks);
            for x in 0..16 {
                for z in 0..16 {
                    for y in 0..128 {
                        // The ladder hangs on the block to its west.
                        if block(cx * 16 + x, y, cz * 16 + z) == LADDER {
                            chunk.set_data_raw(x, y, z, 5);
                        }
                    }
                }
            }
            level.insert_chunk(Box::new(chunk));
            level.recalc_heightmap(cx, cz);
        }
    }
    level.is_online = true;
    level.difficulty = 3;
    level.random.set_seed(4242);
    level
}

// ---- Comparing ----------------------------------------------------------------------------------------------------------

fn java_double(t: &str) -> f64 {
    t.parse().unwrap_or_else(|_| panic!("not a double: {t}"))
}

fn java_float(t: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(t, 16).unwrap_or_else(|_| panic!("not float bits: {t}")))
}

fn java_bool(t: &str) -> bool {
    t == "1"
}

/// One value against Java's: doubles and floats bit for bit.
#[derive(Clone, Copy, Debug)]
enum V {
    D(f64),
    F(f32),
    B(bool),
}

impl V {
    fn matches(self, java: &str) -> bool {
        match self {
            V::D(v) => v.to_bits() == java_double(java).to_bits(),
            V::F(v) => v.to_bits() == java_float(java).to_bits(),
            V::B(v) => v == java_bool(java),
        }
    }
}

const P_NAMES: [&str; 15] = [
    "x",
    "y",
    "z",
    "xd",
    "yd",
    "zd",
    "y_rot",
    "x_rot",
    "on_ground",
    "horizontal_collision",
    "fall_distance",
    "y_slide_offset",
    "walk_dist",
    "bob",
    "was_in_water",
];

fn p_line(p: &LocalPlayer) -> [V; 15] {
    [
        V::D(p.x),
        V::D(p.y),
        V::D(p.z),
        V::D(p.xd),
        V::D(p.yd),
        V::D(p.zd),
        V::F(p.y_rot),
        V::F(p.x_rot),
        V::B(p.on_ground),
        V::B(p.horizontal_collision),
        V::F(p.fall_distance),
        V::F(p.y_slide_offset),
        V::F(p.walk_dist),
        V::F(p.bob),
        V::B(p.was_in_water),
    ]
}

/// A sent packet as Java's line has it: what MovePlayerPacket's fields held (zero where a part was not sent).
fn send_line(packet: &ServerboundPacket) -> Option<(&'static str, Vec<V>)> {
    match packet {
        ServerboundPacket::MovePlayer { pos, rot, on_ground } => {
            let (x, y, y_view, z) = pos.map_or((0.0, 0.0, 0.0, 0.0), |p| (p.x, p.y, p.y_view, p.z));
            let (y_rot, x_rot) = rot.map_or((0.0, 0.0), |r| (r.y_rot, r.x_rot));
            let v = vec![
                V::B(pos.is_some()),
                V::B(rot.is_some()),
                V::D(x),
                V::D(y),
                V::D(y_view),
                V::D(z),
                V::F(y_rot),
                V::F(x_rot),
                V::B(*on_ground),
            ];
            Some(("move", v))
        }
        ServerboundPacket::PlayerCommand { action, .. } => Some(("cmd", vec![V::D(action.id() as f64)])),
        _ => None,
    }
}

struct Run {
    level: Level,
    server: ServerLink,
    player: pc_core::EntityId,
    sent: VecDeque<ServerboundPacket>,
}

impl Run {
    fn player(&mut self) -> &mut LocalPlayer {
        self.level.entities.get_mut(self.player).and_then(|e| e.downcast_mut::<LocalPlayer>()).expect("the player")
    }
}

/// `LocalPlayerRef.scenario`: a fresh level, the randoms at known states, and the player where the line says.
fn start(t: &[&str]) -> Run {
    let mut level = build_level();
    randoms::set_exact(true);
    let (client, server) = memory_pair();
    let mut player = LocalPlayer::new(&level, "ref", Some(Arc::new(client)));
    player.move_to(java_double(t[2]), java_double(t[3]), java_double(t[4]), java_float(t[5]), java_float(t[6]));
    player.input = Box::new(KeyboardInput::new(MovementKeys::default()));
    let id = player.id;
    assert!(level.add_entity(Box::new(player)));
    Run { level, server, player: id, sent: VecDeque::new() }
}

#[test]
fn local_player_moves_as_java() {
    let data = read_gz("local_player.txt.gz");
    let keys = MovementKeys::default();
    let mut run: Option<Run> = None;
    let mut scenario = String::new();
    let mut tick = 0;
    // Once a scenario differs, the rest of it is not compared: one cause, one report.
    let mut diverged = false;
    let mut reports: Vec<String> = Vec::new();
    let (mut checked, mut ticks, mut scenarios) = (0usize, 0usize, 0usize);

    for line in data.lines() {
        let t: Vec<&str> = line.split(' ').collect();
        match t[0] {
            "#" => {}
            "scenario" => {
                scenario = t[1].to_owned();
                tick = 0;
                diverged = false;
                scenarios += 1;
                run = Some(start(&t));
            }
            "key" => {
                let code = match t[1] {
                    "up" => keys.up,
                    "down" => keys.down,
                    "left" => keys.left,
                    "right" => keys.right,
                    "jump" => keys.jump,
                    "sneak" => keys.sneak,
                    other => panic!("key {other}"),
                };
                run.as_mut().unwrap().player().set_key(code, java_bool(t[2]));
            }
            "turn" => run.as_mut().unwrap().player().turn(java_float(t[1]), java_float(t[2])),
            "tick" => {
                let r = run.as_mut().unwrap();
                r.level.tick_entities();
                while let Ok(Some(packet)) = r.server.try_recv() {
                    r.sent.push_back(packet);
                }
                tick += 1;
                ticks += 1;
            }
            "send" if !diverged => {
                let r = run.as_mut().unwrap();
                let rust = r.sent.pop_front();
                let same = match rust.as_ref().and_then(send_line) {
                    Some((kind, values)) => {
                        checked += values.len();
                        kind == t[1]
                            && values.len() == t.len() - 2
                            && values.iter().zip(&t[2..]).all(|(v, j)| v.matches(j))
                    }
                    None => false,
                };
                if !same {
                    reports.push(format!(
                        "{scenario} tick {tick}: java sent {}\n    rust sent {rust:?}",
                        t[1..].join(" ")
                    ));
                    diverged = true;
                }
            }
            "p" if !diverged => {
                let r = run.as_mut().unwrap();
                if !r.sent.is_empty() {
                    reports.push(format!("{scenario} tick {tick}: rust also sent {:?}", r.sent));
                    diverged = true;
                    continue;
                }
                let rust = p_line(r.player());
                checked += rust.len();
                let wrong: Vec<String> = rust
                    .iter()
                    .zip(&t[1..])
                    .enumerate()
                    .filter(|(_, (v, j))| !v.matches(j))
                    .map(|(i, (v, j))| format!("{} java {j} rust {v:?}", P_NAMES[i]))
                    .collect();
                if !wrong.is_empty() {
                    reports.push(format!("{scenario} tick {tick}: {}", wrong.join(", ")));
                    diverged = true;
                }
            }
            "send" | "p" => {}
            other => panic!("unknown line {other}"),
        }
    }

    assert_eq!(scenarios, 8, "the data's scenarios");
    if !reports.is_empty() {
        panic!("the local player differs from Java in {} scenarios:\n{}", reports.len(), reports.join("\n"));
    }
    eprintln!("local player: {checked} values over {ticks} ticks of {scenarios} scenarios match Java");
}
