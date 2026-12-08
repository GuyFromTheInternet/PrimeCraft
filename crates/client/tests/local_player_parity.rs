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

mod common;

use common::{V, build_level, java_bool, java_double, java_float, read_gz, send_line};
use pc_client::player::keyboard_input::{KeyboardInput, MovementKeys};
use pc_client::player::local_player::LocalPlayer;
use pc_core::randoms;
use pc_protocol::{ServerLink, ServerboundPacket, memory_pair};
use pc_world::level::Level;
use std::collections::VecDeque;
use std::sync::Arc;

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
