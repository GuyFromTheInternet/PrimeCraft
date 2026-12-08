//! Entities against the Java game on a test terrain: every entity's place, motion, rotation and flags after each of
//! 300 ticks, their saved NBT and synched data before and after, the block a falling tile leaves, and paths. Also
//! Java's `Math.atan`, `Math.atan2`, `Math.sin` and `Math.cos`, which entity code calls.
//!
//! Regenerate the data with (see tools/java-ref/EntityRef.java and tools/java-ref/agent/EntityRefAgent.java):
//!
//! ```sh
//! JDK="C:/Program Files/Java/jdk-25/bin"
//! "$JDK/javac" -d target/entityref/agent tools/java-ref/agent/EntityRefAgent.java
//! printf 'Premain-Class: EntityRefAgent\n' > target/entityref/manifest.txt
//! "$JDK/jar" cfm target/entityref/agent.jar target/entityref/manifest.txt -C target/entityref/agent .
//! RUN=("$JDK/java.exe" -javaagent:target/entityref/agent.jar
//!      -cp "D:/Downoloads/MinecraftMod/minecraft/bin;target/entityref/agent.jar" tools/java-ref/EntityRef.java)
//! "${RUN[@]}" scene | gzip -9n > crates/world/tests/data/entity_scene.txt.gz
//! "${RUN[@]}" math | gzip -9n > crates/world/tests/data/entity_math.txt.gz
//! ```
//!
//! The compiled Java game predates `util.Randoms`, so the agent rewrites its entity classes as they load to draw
//! their randoms as an exact run does; this test runs exact too. The scene file is read in order:
//! - `skydarken`: the level's sky darkness, which Java worked out when it made the level.
//! - `spawn` and `added`: an entity made from the line's words, and whether `addEntity` took it.
//! - `data0` and `nbt0`: each entity's packed synched data and saved NBT, in hex, before the first tick.
//! - `tick` and `e`: after each `tickEntities`, every entity in the level's list, in its order.
//! - `data`, `nbt`, `tile`: the same at the end, and the block the falling sand became.
//! - `path`: a zombie at a place asks for a path to a block; the nodes Java found, or `none`.
//! - `reload`: each `nbt0` and `nbt` tag loaded back (`EntityIO.loadStatic`) and saved again.
//!
//! The fight file is the same without paths: monsters round a player who stands still (`RefPlayer`) see it, chase it,
//! hit it, shoot at it and swell next to it, for 600 ticks. Explosions do nothing on either side; they are WP11's.
//!
//! After each scene the stats its players were awarded are compared with Java's (`stats_awards.txt.gz`, from
//! tools/java-ref/AwardsRef.java): the fight's player counts its time, its knocked-back walk and flight, the damage
//! it takes, its death and the items it drops.

mod common;
#[path = "common/entity_terrain.rs"]
mod entity_terrain;

use common::*;
use entity_terrain::build_level;
use pc_core::{java, randoms};
use pc_nbt::CompoundTag;
use pc_world::dimension::DimensionKind;
use pc_world::entity::animal::{Chicken, Cow, Pig, Sheep, Squid, Wolf};
use pc_world::entity::item::{Boat, FallingBlock, ItemEntity, Minecart, PrimedTnt};
use pc_world::entity::monster::{Creeper, Ghast, Giant, PigZombie, Skeleton, Slime, Spider, Zombie};
use pc_world::entity::painting::Painting;
use pc_world::entity::projectile::{Arrow, Snowball, ThrownEgg};
use pc_world::entity::{Entity, EntityKind, Mob, Player, PlayerBase, entity_io};
use pc_world::item::ItemStack;
use pc_world::level::{Level, LevelInfo};

// ---- The scene -------------------------------------------------------------------------------------------------------

/// What the reference players were awarded.
static AWARDS: Awards = Awards::new();

/// `EntityRef.RefPlayer`: a player that only stands there, with no input and nothing in its hands.
struct RefPlayer {
    player: PlayerBase,
}

pc_world::entity_deref!(RefPlayer, player, PlayerBase);

impl Entity for RefPlayer {
    pc_world::entity_common!(EntityKind::Player);
    pc_world::entity_as_player!();
}

impl Mob for RefPlayer {
    pc_world::mob_common!();
}

impl Player for RefPlayer {
    fn player(&self) -> &PlayerBase {
        &self.player
    }

    fn player_mut(&mut self) -> &mut PlayerBase {
        &mut self.player
    }

    fn prepare_for_tick(&mut self, _level: &mut Level) {}

    fn award_stat(&mut self, stat: pc_world::stats::PlayerStat, count: i32) {
        AWARDS.record(stat, count);
    }
}

/// `EntityRef.spawn`: an entity from a spawn line's words.
fn spawn(level: &Level, w: &[&str]) -> Box<dyn Entity> {
    let p = |i: usize| w[i].parse::<f64>().unwrap();
    let int = |i: usize| w[i].parse::<i32>().unwrap();
    let (x, y, z) = (p(2), p(3), p(4));
    let y_rot = w[5].parse::<f32>().unwrap();
    let mut e: Box<dyn Entity> = match w[1] {
        "Zombie" => Box::new(Zombie::new(level)),
        "Skeleton" => Box::new(Skeleton::new(level)),
        "Creeper" => Box::new(Creeper::new(level)),
        "Spider" => Box::new(Spider::new(level)),
        "Slime" => Box::new(Slime::new(level)),
        "Ghast" => Box::new(Ghast::new(level)),
        "PigZombie" => Box::new(PigZombie::new(level)),
        "Giant" => Box::new(Giant::new(level)),
        "Pig" => Box::new(Pig::new(level)),
        "Sheep" => Box::new(Sheep::new(level)),
        "Cow" => Box::new(Cow::new(level)),
        "Chicken" => Box::new(Chicken::new(level)),
        "Wolf" => Box::new(Wolf::new(level)),
        "Squid" => Box::new(Squid::new(level)),
        "Player" => Box::new(RefPlayer { player: PlayerBase::new(level, "ref") }),
        "Item" => return Box::new(ItemEntity::new(level, x, y, z, ItemStack::new(int(6), int(7), 0))),
        "Arrow" => {
            let mut a = Arrow::new_at(level, x, y, z);
            a.shoot(p(6), p(7), p(8), 1.5, 1.0);
            return Box::new(a);
        }
        "Snowball" => {
            let mut s = Snowball::new_at(level, x, y, z);
            s.throwable.shoot(p(6), p(7), p(8), 1.5, 1.0);
            return Box::new(s);
        }
        "ThrownEgg" => {
            let mut t = ThrownEgg::new_at(level, x, y, z);
            t.throwable.shoot(p(6), p(7), p(8), 1.5, 1.0);
            return Box::new(t);
        }
        "PrimedTnt" => {
            let mut t = PrimedTnt::new(level, x, y, z);
            t.life = 1000;
            return Box::new(t);
        }
        "FallingTile" => return Box::new(FallingBlock::new(level, x, y, z, int(6))),
        "Boat" => return Box::new(Boat::new(level, x, y, z)),
        "Minecart" => {
            let mut m = Minecart::new(level, x, y, z, int(6));
            m.zd = p(7);
            return Box::new(m);
        }
        "Painting" => return Box::new(Painting::new(level, x as i32, y as i32, z as i32, int(6))),
        other => panic!("spawn {other}"),
    };
    e.base_mut().move_to(x, y, z, y_rot, 0.0);
    e
}

/// Java's `getClass().getSimpleName()`; any player is "Player". The names that differ are Java's.
fn class_name(kind: EntityKind) -> String {
    match kind {
        EntityKind::Item => "ItemEntity".to_owned(),
        EntityKind::FallingBlock => "FallingTile".to_owned(),
        other => format!("{other:?}"),
    }
}

/// `EntityRef.line`, without its key and id.
fn line(e: &dyn Entity) -> Vec<V> {
    let b = e.base();
    vec![
        s(class_name(e.kind())),
        d(b.x),
        d(b.y),
        d(b.z),
        d(b.xd),
        d(b.yd),
        d(b.zd),
        f(b.y_rot),
        f(b.x_rot),
        common::b(b.on_ground),
        common::b(b.horizontal_collision),
        common::b(b.removed),
        match e.as_mob() {
            Some(m) => s(m.mob().health),
            None => s("-"),
        },
    ]
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `EntityRef.saved`: the saved NBT in hex, or nothing for an entity with no save id.
fn saved(e: &dyn Entity) -> Option<String> {
    entity_io::get_encode_id(e.kind())?;
    let mut tag = CompoundTag::new();
    e.save(&mut tag);
    Some(hex(&pc_nbt::io::write("", &tag).unwrap()))
}

fn data(e: &dyn Entity) -> String {
    let mut out = Vec::new();
    e.base().entity_data.pack_all_into(&mut out);
    hex(&out)
}

fn entity<'a>(level: &'a Level, id: &str) -> &'a dyn Entity {
    let id = pc_core::EntityId(id.parse().unwrap());
    level.entities.get(id).unwrap_or_else(|| panic!("no entity {id:?}"))
}

/// The randoms are process-wide, so both scenes run in one test, one after the other.
#[test]
fn entities_match_java() {
    let mut m = Mismatches::default();
    AWARDS.take();
    run_scene("entity_scene.txt.gz", 300, 60, &mut m);
    m.whole("the stats awarded in the scene", &[&java_awards("EntityRef scene")], &[s(AWARDS.take())]);
    run_scene("entity_fight.txt.gz", 600, 0, &mut m);
    m.whole("the stats awarded in the fight", &[&java_awards("EntityRef fight")], &[s(AWARDS.take())]);
    m.finish("entities");
}

/// Replays one scene file against pc-world: `ticks` ticks and `want_paths` paths.
fn run_scene(file: &str, ticks: i32, want_paths: usize, m: &mut Mismatches) {
    randoms::set_exact(true);
    let data_text = read_gz(file);
    let mut level = build_level();
    let scratch = Level::new(LevelInfo::new(42, "scratch"), DimensionKind::Normal);
    randoms::set_exact(true);
    let mut tick = 0;
    let mut pending: Option<Box<dyn Entity>> = None;
    // Rust's entities still to be met in this tick's `e` lines, last first.
    let mut rust_left: Vec<String> = Vec::new();
    let mut paths = 0;
    let mut path_zombie: Option<Zombie> = None;
    // Once an entity's line differs, its later lines are not compared: one cause, one report.
    let mut diverged: Vec<String> = Vec::new();
    // Each `nbt0` and `nbt` line's tag, as Java wrote it.
    let mut saves: Vec<(String, &str)> = Vec::new();
    let mut reloads = 0;

    for line_text in data_text.lines() {
        let t: Vec<&str> = line_text.split(' ').collect();
        match t[0] {
            "skydarken" => level.sky_darken = t[1].parse().unwrap(),
            "spawn" => pending = Some(spawn(&level, &t)),
            "added" => {
                let e = pending.take().unwrap();
                let added = level.add_entity(e);
                m.whole(format!("{line_text}: added"), &t[1..], &[common::b(added)]);
            }
            "data0" | "data" => {
                let e = entity(&level, t[1]);
                m.whole(format!("{} {} {:?}", t[0], t[1], e.kind()), &t[2..], &[s(data(e))]);
            }
            "nbt0" | "nbt" => {
                let e = entity(&level, t[1]);
                let rust = saved(e).unwrap_or_else(|| "none".to_owned());
                m.whole(format!("{} {} {:?}", t[0], t[1], e.kind()), &t[2..], &[s(rust)]);
                saves.push((format!("{} {}", t[0], t[1]), t[2]));
            }
            "tick" => {
                level.tick_entities();
                if !rust_left.is_empty() {
                    m.note(format!("{file} tick {tick}: rust's list also has {rust_left:?}"));
                }
                tick = t[1].parse().unwrap();
                rust_left = level.entities.order.iter().rev().map(|id| id.0.to_string()).collect();
            }
            "e" => {
                let id = t[1];
                match rust_left.pop() {
                    Some(r) if r == id => {}
                    other => {
                        m.note(format!("{file} tick {tick}: java's next entity is {id}, rust's {other:?}"));
                        rust_left.extend(other);
                        continue;
                    }
                }
                if diverged.iter().any(|d| d == id) {
                    continue;
                }
                let before = m.count;
                m.whole(format!("{file} tick {tick} e {id}"), &t[2..], &line(entity(&level, id)));
                if m.count > before {
                    diverged.push(id.to_owned());
                }
            }
            "tile" => {
                let (x, y, z) = (t[1].parse().unwrap(), t[2].parse().unwrap(), t[3].parse().unwrap());
                m.whole(line_text, &t[4..], &[s(level.get_tile(x, y, z))]);
            }
            "path" => {
                if paths == 0 {
                    randoms::set_exact(true);
                    path_zombie = Some(Zombie::new(&level));
                }
                paths += 1;
                let z = path_zombie.as_mut().unwrap();
                let p = |i: usize| t[i].parse::<f64>().unwrap();
                let int = |i: usize| t[i].parse::<i32>().unwrap();
                let max_dist = f32::from_bits(u32::from_str_radix(t[7], 16).unwrap());
                z.base_mut().move_to(p(1), p(2), p(3), 0.0, 0.0);
                let rust = match level.find_path_to_block(z.base(), int(4), int(5), int(6), max_dist) {
                    None => vec![s("none")],
                    Some(path) => {
                        let mut v = vec![s(path.nodes().len())];
                        v.extend(path.nodes().iter().map(|(x, y, z)| s(format!("{x},{y},{z}"))));
                        v
                    }
                };
                m.whole(format!("path {}", t[1..8].join(" ")), &t[8..], &rust);
            }
            "reload" => {
                // Java's tag loaded back (`EntityIO.loadStatic`) and saved again. Loading makes entities, which take
                // ids and randoms, so Java does this last, and this does it on a level of its own.
                let (what, java) = &saves[reloads];
                assert_eq!(what, &format!("{} {}", t[1], t[2]), "reloads come in the order of the saves");
                reloads += 1;
                let bytes: Vec<u8> =
                    (0..java.len() / 2).map(|i| u8::from_str_radix(&java[i * 2..i * 2 + 2], 16).unwrap()).collect();
                let (_, tag) = pc_nbt::io::read(&bytes).unwrap();
                let loaded = entity_io::load_static(&tag, &scratch).expect("load_static");
                m.whole(format!("{what} reloaded"), &t[3..], &[s(saved(&*loaded).unwrap())]);
            }
            other => panic!("line {other}"),
        }
    }
    if !rust_left.is_empty() {
        m.note(format!("{file} tick {tick}: rust's list also has {rust_left:?}"));
    }
    assert_eq!(tick, ticks, "{file}: the ticks");
    assert_eq!(paths, want_paths, "{file}: the paths");
    assert_eq!(reloads, saves.len(), "{file}: every saved tag was loaded back");
}

// ---- Java's maths --------------------------------------------------------------------------------------------------

/// `Math.atan` and `Math.atan2` (fdlibm, as `StrictMath`) and `Math.sin` and `Math.cos` (HotSpot's own) are
/// `pc_core::java`'s, bit for bit.
#[test]
fn java_math_matches() {
    let data = read_gz("entity_math.txt.gz");
    let mut m = Mismatches::default();
    for line in data.lines() {
        let t: Vec<&str> = line.split(' ').collect();
        let p = |i: usize| t[i].parse::<f64>().unwrap();
        match t[0] {
            "atan" => m.whole(line, &t[2..], &[d(java::atan(p(1)))]),
            "atan2" => m.whole(line, &t[3..], &[d(java::atan2(p(1), p(2)))]),
            "sincos" => m.whole(line, &t[2..], &[d(java::sin(p(1))), d(java::cos(p(1)))]),
            other => panic!("line {other}"),
        }
    }
    m.finish("atan, atan2, sin and cos");
}
