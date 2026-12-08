//! `tools/java-ref/BlockRef.java`'s scenes, run on pc-world: the same level, the same commands, the same tick, and
//! what each command did as the Java program prints it. Shared by `tests/block_parity.rs` and `benches/block_tick.rs`,
//! which include it by path.

#![allow(dead_code)]

use pc_core::{JavaRandom, randoms};
use pc_nbt::CompoundTag;
use pc_world::block::blocks;
use pc_world::block_entity::{
    self, ChestBlockEntity, DispenserBlockEntity, FurnaceBlockEntity, MobSpawnerBlockEntity, MusicBlockEntity,
    PistonPieceBlockEntity, RecordPlayerBlockEntity, SignBlockEntity,
};
use pc_world::chunk::LevelChunk;
use pc_world::dimension::DimensionKind;
use pc_world::entity::animal::Pig;
use pc_world::entity::item::{ItemEntity, Minecart};
use pc_world::entity::projectile::Fireball;
use pc_world::entity::{Entity, EntityId, EntityKind, Mob, Player, PlayerBase, entity_io};
use pc_world::item::ItemStack;
use pc_world::level::{Level, LevelInfo, LevelListener, PortalForcer};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// One token of a result line: text, or a double compared by its bits.
#[derive(Clone, Debug)]
pub enum Tok {
    S(String),
    D(f64),
}

impl Tok {
    pub fn matches(&self, java: &str) -> bool {
        match self {
            Tok::S(s) => s == java,
            Tok::D(d) => java.parse::<f64>().is_ok_and(|j| j.to_bits() == d.to_bits()),
        }
    }
}

impl std::fmt::Display for Tok {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Tok::S(s) => f.write_str(s),
            Tok::D(d) => write!(f, "{d:?}"),
        }
    }
}

fn s(v: impl std::fmt::Display) -> Tok {
    Tok::S(v.to_string())
}

fn d(v: f64) -> Tok {
    Tok::D(v)
}

/// A float as Java's `Integer.toHexString(Float.floatToRawIntBits(v))`.
fn f(v: f32) -> Tok {
    Tok::S(format!("{:x}", v.to_bits()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2).map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap()).collect()
}

/// What every scene's reference player was awarded, by stat id (Java: `BlockRef.RefPlayer.AWARDS`).
static AWARDS: Mutex<BTreeMap<i32, i32>> = Mutex::new(BTreeMap::new());

/// The stats awarded since the last call, as "id=count ..." by id, as `tools/java-ref/AwardsRef.java` prints them.
pub fn take_awards() -> String {
    let awards = std::mem::take(&mut *AWARDS.lock().unwrap());
    awards.iter().map(|(id, count)| format!("{id}={count}")).collect::<Vec<_>>().join(" ")
}

/// `BlockRef.RefPlayer`: stands where it is put. The scene's own is not in the level; `player` adds others.
pub struct RefPlayer {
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

    /// Counts it, as `BlockRef.RefPlayer` does; a stat Java had as null is passed over.
    fn award_stat(&mut self, stat: pc_world::stats::PlayerStat, count: i32) {
        if let Some(stat) = stat.stat() {
            let mut awards = AWARDS.lock().unwrap();
            let total = awards.entry(stat.id).or_insert(0);
            *total = total.wrapping_add(count);
        }
    }
}

/// `BlockRef.Ear`: the sounds and level events, the particles while `particles` is on and the block changes while
/// `changes` is, as result lines.
struct Ear {
    heard: Arc<Mutex<Vec<Vec<Tok>>>>,
    particles: Arc<AtomicBool>,
    changes: Arc<AtomicBool>,
}

impl LevelListener for Ear {
    fn tile_changed(&mut self, x: i32, y: i32, z: i32) {
        if self.changes.load(Ordering::Relaxed) {
            self.heard.lock().unwrap().push(vec![s("=c"), s(x), s(y), s(z)]);
        }
    }

    fn play_sound(&mut self, name: &str, x: f64, y: f64, z: f64, volume: f32, pitch: f32) {
        self.heard.lock().unwrap().push(vec![s("=s"), s(name), d(x), d(y), d(z), f(volume), f(pitch)]);
    }

    fn level_event(&mut self, _source: Option<EntityId>, type_: i32, x: i32, y: i32, z: i32, data: i32) {
        self.heard.lock().unwrap().push(vec![s("=v"), s(type_), s(x), s(y), s(z), s(data)]);
    }

    fn add_particle(&mut self, name: &str, x: f64, y: f64, z: f64, xa: f64, ya: f64, za: f64) {
        if self.particles.load(Ordering::Relaxed) {
            self.heard.lock().unwrap().push(vec![s("=p"), s(name), d(x), d(y), d(z), d(xa), d(ya), d(za)]);
        }
    }
}

/// `baseBlock`: bedrock, stone to y 62, grass at 63.
fn base_block(y: usize) -> u8 {
    match y {
        0 => 7,
        1..=62 => 1,
        63 => 2,
        _ => 0,
    }
}

/// Java's `getClass().getSimpleName()` for the entities the scenes make.
fn class_name(kind: EntityKind) -> String {
    match kind {
        EntityKind::Item => "ItemEntity".to_owned(),
        EntityKind::FallingBlock => "FallingTile".to_owned(),
        other => format!("{other:?}"),
    }
}

/// One scene's level and state, as `BlockRef`'s statics hold them.
pub struct Scene {
    pub level: Level,
    player: Box<dyn Entity>,
    heard: Arc<Mutex<Vec<Vec<Tok>>>>,
    particles: Arc<AtomicBool>,
    changes: Arc<AtomicBool>,
    bbox: Option<[i32; 6]>,
    snap: Vec<i32>,
    rbox: Option<[i32; 6]>,
    rcount: i32,
    rv: i32,
    /// Whether results are kept (the benchmark turns them off, as Java's `print`).
    pub print: bool,
}

impl Scene {
    /// `newScene`.
    pub fn new() -> Scene {
        randoms::set_exact(true);
        let mut level = Level::new(LevelInfo::new(42, "ref"), DimensionKind::Normal);
        let blocks: Vec<u8> = (0..32768).map(|i| base_block(i & 127)).collect();
        for cx in -4..=3 {
            for cz in -4..=3 {
                level.insert_chunk(Box::new(LevelChunk::from_blocks(cx, cz, &blocks)));
                level.recalc_heightmap(cx, cz);
            }
        }
        while level.update_lights() {}
        level.random.set_seed(4242);
        level.block_runtime.chest_random = JavaRandom::new(101);
        level.block_runtime.dispenser_random = JavaRandom::new(102);
        level.block_runtime.furnace_randoms = [JavaRandom::new(103), JavaRandom::new(104)];
        level.block_runtime.not_gate_recent_toggles.clear();
        let player: Box<dyn Entity> = Box::new(RefPlayer { player: PlayerBase::new(&level, "ref") });
        let heard = Arc::new(Mutex::new(Vec::new()));
        let particles = Arc::new(AtomicBool::new(false));
        let changes = Arc::new(AtomicBool::new(false));
        level.add_listener(Box::new(Ear {
            heard: heard.clone(),
            particles: particles.clone(),
            changes: changes.clone(),
        }));
        Scene {
            level,
            player,
            heard,
            particles,
            changes,
            bbox: None,
            snap: Vec::new(),
            rbox: None,
            rcount: 0,
            rv: 12345,
            print: true,
        }
    }

    fn take_snap(&self) -> Vec<i32> {
        let Some(b) = self.bbox else { return Vec::new() };
        let mut snap = Vec::with_capacity(((b[3] - b[0] + 1) * (b[4] - b[1] + 1) * (b[5] - b[2] + 1)) as usize);
        for x in b[0]..=b[3] {
            for y in b[1]..=b[4] {
                for z in b[2]..=b[5] {
                    snap.push(self.level.get_tile(x, y, z) << 4 | self.level.get_data(x, y, z));
                }
            }
        }
        snap
    }

    /// `results`: the box's changes, the entities after a tick, and what was heard.
    fn results(&mut self, entities: bool, out: &mut Vec<Vec<Tok>>) {
        if let Some(b) = self.bbox {
            let now = self.take_snap();
            if self.print {
                let mut i = 0;
                for x in b[0]..=b[3] {
                    for y in b[1]..=b[4] {
                        for z in b[2]..=b[5] {
                            if now[i] != self.snap[i] {
                                out.push(vec![s("=b"), s(x), s(y), s(z), s(now[i] >> 4), s(now[i] & 15)]);
                            }
                            i += 1;
                        }
                    }
                }
            }
            self.snap = now;
        }
        if entities && self.print {
            for &id in &self.level.entities.order {
                let Some(e) = self.level.entities.get(id) else { continue };
                let b = e.base();
                let mut line = vec![s("=e"), s(id.0), s(class_name(e.kind())), d(b.x), d(b.y), d(b.z)];
                if let Some(item) = e.as_any().downcast_ref::<ItemEntity>() {
                    line.extend([s(item.item.id), s(item.item.count), s(item.item.get_aux_value())]);
                }
                out.push(line);
            }
        }
        let heard = std::mem::take(&mut *self.heard.lock().unwrap());
        if self.print {
            out.extend(heard);
        }
    }

    /// `BlockRef.blockHash`: the blocks of x and z from -64 to 63 and y from 58 to 80.
    pub fn block_hash(&self) -> i32 {
        let mut h = 1i32;
        for x in -64..64 {
            for y in 58..=80 {
                for z in -64..64 {
                    let v = self.level.get_tile(x, y, z) << 4 | self.level.get_data(x, y, z);
                    h = h.wrapping_mul(31).wrapping_add(v);
                }
            }
        }
        h
    }

    /// `tick`.
    pub fn tick(&mut self) {
        let level = &mut self.level;
        level.set_time(level.get_time() + 1);
        level.tick_pending_ticks(false);
        if let Some(b) = self.rbox {
            let (w, h, dd) = (b[3] - b[0] + 1, b[4] - b[1] + 1, b[5] - b[2] + 1);
            for _ in 0..self.rcount {
                self.rv = self.rv.wrapping_mul(3).wrapping_add(1013904223);
                let r = self.rv >> 2;
                let x = b[0] + r.rem_euclid(w);
                let z = b[2] + (r >> 8).rem_euclid(dd);
                let y = b[1] + (r >> 16).rem_euclid(h);
                let t = level.get_tile(x, y, z);
                if blocks().should_tick[t as usize] {
                    blocks().block(t).tick(level, x, y, z);
                }
            }
        }
        level.tick_entities();
        while level.update_lights() {}
    }

    fn container_set(&mut self, x: i32, y: i32, z: i32, slot: i32, item: ItemStack) {
        let be = self.level.get_tile_entity_mut(x, y, z).expect("a container");
        if let Some(c) = be.downcast_mut::<ChestBlockEntity>() {
            c.set_item(slot, Some(item));
        } else if let Some(c) = be.downcast_mut::<FurnaceBlockEntity>() {
            c.set_item(slot, Some(item));
        } else if let Some(c) = be.downcast_mut::<DispenserBlockEntity>() {
            c.set_item(slot, Some(item));
        } else {
            panic!("no container at {x} {y} {z}");
        }
    }

    fn block_entity<T: block_entity::BlockEntity>(&mut self, x: i32, y: i32, z: i32) -> &mut T {
        self.level.get_tile_entity_mut(x, y, z).and_then(|e| e.downcast_mut::<T>()).expect("the block entity")
    }

    /// Runs one command and returns what it did, as `BlockRef.exec` prints it. `java` is Java's result lines, which
    /// `nbt` needs: it loads Java's saved tag and saves it again.
    pub fn exec(&mut self, w: &[&str], java: &[&str]) -> Vec<Vec<Tok>> {
        let n = |i: usize| w[i].parse::<i32>().unwrap_or(0);
        let p = |i: usize| w[i].parse::<f64>().unwrap();
        let mut out = Vec::new();
        let mut entities = false;
        match w[0] {
            "scene" => {
                let print = self.print;
                *self = Scene::new();
                self.print = print;
            }
            "box" => {
                self.bbox = Some([n(1), n(2), n(3), n(4), n(5), n(6)]);
                self.snap = self.take_snap();
            }
            "fill" => {
                for x in n(1)..=n(4) {
                    for y in n(2)..=n(5) {
                        for z in n(3)..=n(6) {
                            self.level.set_tile_and_data_no_update(x, y, z, n(7), n(8));
                        }
                    }
                }
            }
            "set" => {
                self.level.set_tile_and_data(n(1), n(2), n(3), n(4), n(5));
            }
            "face" => {
                let t = self.level.get_tile(n(1), n(2), n(3));
                blocks().block(t).set_placed_on_face(&mut self.level, n(1), n(2), n(3), n(4));
            }
            "by" => {
                self.player.base_mut().move_to(p(4), p(5), p(6), w[7].parse::<f32>().unwrap(), 0.0);
                let t = self.level.get_tile(n(1), n(2), n(3));
                blocks().block(t).set_placed_by(&mut self.level, n(1), n(2), n(3), &mut *self.player);
            }
            "use" => {
                let t = self.level.get_tile(n(1), n(2), n(3));
                if t > 0 {
                    blocks().block(t).use_(&mut self.level, n(1), n(2), n(3), &mut *self.player);
                }
            }
            "attack" => {
                let t = self.level.get_tile(n(1), n(2), n(3));
                if t > 0 {
                    blocks().block(t).attack(&mut self.level, n(1), n(2), n(3), &mut *self.player);
                }
            }
            "break" => {
                let (x, y, z) = (n(1), n(2), n(3));
                let t = self.level.get_tile(x, y, z);
                let data = self.level.get_data(x, y, z);
                if self.level.set_tile(x, y, z, 0) && t > 0 {
                    let b = blocks().block(t);
                    b.destroy(&mut self.level, x, y, z, data);
                    b.player_destroy(&mut self.level, &mut *self.player, x, y, z, data);
                }
            }
            "item" => self.container_set(n(1), n(2), n(3), n(4), ItemStack::new(n(5), n(6), n(7))),
            "drop" => {
                let e = ItemEntity::new(&self.level, p(1), p(2), p(3), ItemStack::new(n(4), n(5), n(6)));
                self.level.add_entity(Box::new(e));
            }
            "cart" => {
                let mut cart = Minecart::new(&self.level, p(1), p(2), p(3), 0);
                cart.xd = p(4);
                cart.zd = p(5);
                self.level.add_entity(Box::new(cart));
            }
            "berandom" => {
                let seed = w[4].parse::<i64>().unwrap();
                self.block_entity::<DispenserBlockEntity>(n(1), n(2), n(3)).random = JavaRandom::new(seed);
            }
            "sign" => {
                let lines: Vec<String> =
                    (0..4).map(|i| if w[4 + i] == "_" { String::new() } else { w[4 + i].replace('~', " ") }).collect();
                let sign = self.block_entity::<SignBlockEntity>(n(1), n(2), n(3));
                for (i, line) in lines.into_iter().enumerate() {
                    sign.messages[i] = line;
                }
            }
            "spawner" => {
                let s = self.block_entity::<MobSpawnerBlockEntity>(n(1), n(2), n(3));
                s.entity_id = w[4].to_owned();
                s.spawn_delay = n(5);
            }
            "note" => self.block_entity::<MusicBlockEntity>(n(1), n(2), n(3)).note = n(4) as i8,
            "record" => self.block_entity::<RecordPlayerBlockEntity>(n(1), n(2), n(3)).record = n(4),
            "furnace" => {
                let fe = self.block_entity::<FurnaceBlockEntity>(n(1), n(2), n(3));
                fe.lit_time = n(4);
                fe.lit_duration = n(5);
                fe.tick_count = n(6);
            }
            "piece" => {
                let mut piece = PistonPieceBlockEntity::new(n(4), n(5), n(6), n(7) != 0, false);
                piece.progress = f32::from_bits(u32::from_str_radix(w[8], 16).unwrap());
                piece.next_progress = piece.progress;
                self.level.set_tile_entity(n(1), n(2), n(3), Box::new(piece));
            }
            "lights" => while self.level.update_lights() {},
            "rtick" => {
                self.rcount = n(7);
                self.rbox = (self.rcount > 0).then(|| [n(1), n(2), n(3), n(4), n(5), n(6)]);
            }
            "tick" => {
                self.tick();
                entities = true;
            }
            "nbt" => {
                let saved = self.level.get_tile_entity_mut(n(1), n(2), n(3)).map(|be| {
                    let mut tag = CompoundTag::new();
                    be.save(&mut tag);
                    hex(&pc_nbt::io::write("", &tag).unwrap())
                });
                if self.print {
                    match saved {
                        None => out.push(vec![s("=nbt"), s("none")]),
                        Some(saved) => {
                            // Java's tag, loaded here and saved again.
                            let again = java
                                .first()
                                .and_then(|l| l.split(' ').nth(1))
                                .filter(|h| *h != "none")
                                .map(|h| {
                                    let (_, tag) = pc_nbt::io::read(&unhex(h)).unwrap();
                                    let loaded = block_entity::load_static(&tag).expect("load_static");
                                    let mut tag = CompoundTag::new();
                                    loaded.save(&mut tag);
                                    hex(&pc_nbt::io::write("", &tag).unwrap())
                                })
                                .unwrap_or_default();
                            out.push(vec![s("=nbt"), s(saved), s(again)]);
                        }
                    }
                }
            }
            "explode" => {
                self.level.explode(None, p(1), p(2), p(3), w[4].parse::<f32>().unwrap(), n(5) != 0);
            }
            "explodeby" => {
                let r = w[2].parse::<f32>().unwrap();
                let fire = n(3) != 0;
                self.level
                    .with_entity(EntityId(n(1)), |e, level| {
                        let (x, y, z) = (e.base().x, e.base().y, e.base().z);
                        level.explode(Some(&mut *e), x, y, z, r, fire);
                        e.remove(level);
                    })
                    .expect("the entity");
            }
            "mob" => {
                let mut e = entity_io::new_entity(w[1], &self.level).expect("an entity id");
                e.base_mut().move_to(p(2), p(3), p(4), w[5].parse::<f32>().unwrap(), 0.0);
                self.level.add_entity(e);
            }
            "player" => {
                let mut pl = RefPlayer { player: PlayerBase::new(&self.level, "ref") };
                pl.move_to(p(1), p(2), p(3), 0.0, 0.0);
                self.level.add_entity(Box::new(pl));
            }
            "fireball" => {
                let fb = Fireball::new_at(&self.level, p(1), p(2), p(3), p(4), p(5), p(6));
                self.level.add_entity(Box::new(fb));
            }
            "difficulty" => self.level.difficulty = n(1),
            "particles" => {
                self.particles.fetch_xor(true, Ordering::Relaxed);
            }
            "changes" => {
                self.changes.fetch_xor(true, Ordering::Relaxed);
            }
            "entities" => {
                if self.print {
                    for &id in &self.level.entities.order {
                        let Some(e) = self.level.entities.get(id) else { continue };
                        let b = e.base();
                        out.push(vec![
                            s("=m"),
                            s(id.0),
                            s(class_name(e.kind())),
                            d(b.x),
                            d(b.y),
                            d(b.z),
                            d(b.xd),
                            d(b.yd),
                            d(b.zd),
                            f(b.y_rot),
                            match e.as_mob() {
                                Some(m) => s(m.mob().health),
                                None => s("-"),
                            },
                            s(if b.removed { 1 } else { 0 }),
                        ]);
                    }
                }
            }
            "rand" => {
                let v = self.level.random.next_long();
                if self.print {
                    out.push(vec![s("=r"), s(v)]);
                }
            }
            "portal" => {
                let mut pig = Pig::new(&self.level);
                pig.move_to(p(1), p(2), p(3), w[4].parse::<f32>().unwrap(), 30.0);
                pig.xd = 0.25;
                pig.yd = -0.5;
                pig.zd = 0.125;
                let mut forcer = PortalForcer::new();
                forcer.force(&mut self.level, pig.base_mut());
                if self.print {
                    let b = pig.base();
                    out.push(vec![s("=t"), d(b.x), d(b.y), d(b.z), f(b.y_rot), f(b.x_rot), d(b.xd), d(b.yd), d(b.zd)]);
                }
            }
            other => panic!("command {other}"),
        }
        self.results(entities, &mut out);
        out
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

/// `BlockRef.expand`: comments and blank lines gone, `ticks n` and `repeat n ... end` written out.
pub fn expand(lines: &[&str]) -> Vec<String> {
    let mut done = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].split('#').next().unwrap().trim();
        i += 1;
        if line.is_empty() {
            continue;
        }
        let w: Vec<&str> = line.split_whitespace().collect();
        match w[0] {
            "ticks" => {
                for _ in 0..w[1].parse::<i32>().unwrap() {
                    done.push("tick".to_owned());
                }
            }
            "repeat" => {
                let mut depth = 1;
                let mut j = i;
                while j < lines.len() {
                    let l = lines[j].trim();
                    if l.starts_with("repeat") {
                        depth += 1;
                    } else if l == "end" {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    j += 1;
                }
                let body = expand(&lines[i..j]);
                for _ in 0..w[1].parse::<i32>().unwrap() {
                    done.extend(body.iter().cloned());
                }
                i = j + 1;
            }
            _ => done.push(w.join(" ")),
        }
    }
    done
}
