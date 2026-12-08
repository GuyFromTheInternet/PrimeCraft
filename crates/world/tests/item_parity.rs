//! Items against the Java game: every recipe and thousands of crafting grids, scripted and random clicks in every
//! menu, items used on a test terrain, and maps drawn, ticked and saved.
//!
//! Regenerate the data with (see tools/java-ref/ItemRef.java, and tools/java-ref/agent/EntityRefAgent.java for the
//! agent):
//!
//! ```sh
//! JDK="C:/Program Files/Java/jdk-25/bin"
//! "$JDK/javac" -d target/entityref/agent tools/java-ref/agent/EntityRefAgent.java
//! printf 'Premain-Class: EntityRefAgent\n' > target/entityref/manifest.txt
//! "$JDK/jar" cfm target/entityref/agent.jar target/entityref/manifest.txt -C target/entityref/agent .
//! RUN=("$JDK/java.exe" -javaagent:target/entityref/agent.jar
//!      -cp "D:/Downoloads/MinecraftMod/minecraft/bin;target/entityref/agent.jar" tools/java-ref/ItemRef.java)
//! "${RUN[@]}" recipes | gzip -9n > crates/world/tests/data/item_recipes.txt.gz
//! "${RUN[@]}" clicks | gzip -9n > crates/world/tests/data/item_clicks.txt.gz
//! "${RUN[@]}" uses | gzip -9n > crates/world/tests/data/item_uses.txt.gz
//! "${RUN[@]}" maps | gzip -9n > crates/world/tests/data/item_maps.txt.gz
//! ```
//!
//! A stack is `id:count:aux`, and `-` is none. The files:
//! - recipes: each recipe in order (`shaped w h items = result size` or `shapeless items = result size`), the furnace
//!   recipes, then grids (`grid w h cells = first-matching-index result`).
//! - clicks: per menu, `put` (a slot filled), `click slot button shift = returned`, `removed` (the menu closed), each
//!   followed by `state` (the carried stack, then every slot) and a `drop` line for each item entity it made.
//! - uses: actions (`give`, `at`, `set`, `health`, `useon ... = used`, `use = returned`, `mob`, `interact`, `hurt`;
//!   a word after an action's own only names it),
//!   each followed by the blocks it changed in the play area (`b`), the entities it made (`e`), the target mob's
//!   saved NBT (`nbt`) and the player's health, fishing hook and inventory (`player`).
//! - maps: per map, how it was made (`map`), the markers after each player's copy ticks (`t tick player ...`), then
//!   its colours, its viewers' dirty columns and its saved tag; then tags of odd sizes loaded and saved again
//!   (`load`).
//!
//! The randoms are process-wide, so clicks, uses and maps run in one test, one after the other, each from a fresh
//! exact start, as ItemRef does.
//!
//! After the clicks and after the uses, the stats the player was awarded are compared with Java's
//! (`stats_awards.txt.gz`, from tools/java-ref/AwardsRef.java).

mod common;
#[path = "common/entity_terrain.rs"]
mod entity_terrain;

use common::*;
use pc_core::{EntityId, randoms};
use pc_nbt::CompoundTag;
use pc_world::block_entity::{DispenserBlockEntity, FurnaceBlockEntity};
use pc_world::chunk::LevelChunk;
use pc_world::dimension::DimensionKind;
use pc_world::entity::animal::{Pig, Sheep};
use pc_world::entity::item::ItemEntity;
use pc_world::entity::{Entity, EntityKind, Mob, Player, PlayerBase};
use pc_world::inventory::{
    AbstractContainerMenu, CompoundContainer, ContainerMenu, ContainerRef, CraftingContainer, CraftingMenu,
    FurnaceMenu, SimpleContainer, TrapMenu,
};
use pc_world::item::ItemStack;
use pc_world::item::crafting::FurnaceRecipes;
use pc_world::item::crafting::recipes::Recipes;
use pc_world::item::map::MapItem;
use pc_world::item::map_data::MapSavedData;
use pc_world::level::{Level, LevelInfo};
use pc_world::saved_data::SavedData;
use std::collections::VecDeque;

// ---- Shared -----------------------------------------------------------------------------------------------------------

/// What the reference players were awarded.
static AWARDS: Awards = Awards::new();

/// `EntityRef.RefPlayer`: a player that only stands there, with no input.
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

fn ref_player(level: &Level) -> RefPlayer {
    RefPlayer { player: PlayerBase::new(level, "ref") }
}

/// `ItemRef.st`.
fn st(item: Option<&ItemStack>) -> String {
    match item {
        Some(i) => format!("{}:{}:{}", i.id, i.count, i.get_aux_value()),
        None => "-".to_owned(),
    }
}

fn parse_stack(t: &str) -> Option<ItemStack> {
    if t == "-" {
        return None;
    }
    let v: Vec<i32> = t.split(':').map(|x| x.parse().unwrap()).collect();
    Some(ItemStack::new(v[0], v[1], v[2]))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2).map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap()).collect()
}

fn nbt(tag: &CompoundTag) -> String {
    hex(&pc_nbt::io::write("", tag).unwrap())
}

fn int(t: &str) -> i32 {
    t.parse().unwrap()
}

fn class_name(kind: EntityKind) -> String {
    match kind {
        EntityKind::Item => "ItemEntity".to_owned(),
        EntityKind::FallingBlock => "FallingTile".to_owned(),
        other => format!("{other:?}"),
    }
}

/// The entities added to the level since it had `before`, in the order of its list.
fn added_since(level: &Level, before: usize) -> VecDeque<EntityId> {
    level.entities.order[before..].iter().copied().collect()
}

// ---- Recipes ----------------------------------------------------------------------------------------------------------

/// Every recipe, in order, with its ingredients and result; the furnace's; and every sampled grid's first matching
/// recipe and `getItemFor` result.
#[test]
fn recipes_match_java() {
    let data = read_gz("item_recipes.txt.gz");
    let mut m = Mismatches::default();
    let recipes = Recipes::get_instance().get_recipes();
    let furnace = FurnaceRecipes::get_instance();
    let (mut index, mut furnace_seen, mut grids, mut matched) = (0, 0, 0, 0);
    for line in data.lines() {
        let t: Vec<&str> = line.split(' ').collect();
        match t[0] {
            "recipes" => m.whole("the number of recipes", &t[1..], &[s(recipes.len())]),
            "shaped" | "shapeless" => {
                let Some(r) = recipes.get(index) else {
                    m.note(format!("recipe {index}: java has {line}, rust has none"));
                    continue;
                };
                let mut rust = match r.shape() {
                    Some((w, h)) => vec![s("shaped"), s(w), s(h)],
                    None => vec![s("shapeless")],
                };
                rust.extend(r.ingredients().into_iter().map(|i| s(st(i))));
                rust.extend([s("="), s(st(Some(r.get_result()))), s(r.size())]);
                m.whole(format!("recipe {index}"), &t, &rust);
                index += 1;
            }
            "furnace" => {
                furnace_seen += 1;
                m.whole(line, &t[2..], &[s(st(furnace.get_result(int(t[1]))))]);
            }
            "grid" => {
                let (w, h) = (int(t[1]), int(t[2]));
                let n = (w * h) as usize;
                let grid = CraftingContainer::of(w, h, t[3..3 + n].iter().map(|c| parse_stack(c)));
                let first = recipes.iter().position(|r| r.matches(&grid)).map_or(-1, |i| i as i32);
                let result = Recipes::get_instance().get_item_for(&grid);
                m.whole(format!("grid {}", t[1..3 + n].join(" ")), &t[4 + n..], &[s(first), s(st(result.as_ref()))]);
                grids += 1;
                matched += usize::from(first >= 0);
            }
            other => panic!("line {other}"),
        }
    }
    assert_eq!(index, recipes.len(), "every recipe was compared");
    assert_eq!(furnace_seen, furnace.get_recipes().len(), "every furnace recipe was compared");
    assert!(grids > 3000 && matched > 500, "{grids} grids, {matched} matching");
    m.finish("recipes");
}

// ---- Clicks -----------------------------------------------------------------------------------------------------------

fn new_menu(name: &str, p: &mut RefPlayer, level: &Level) -> Box<AbstractContainerMenu> {
    let simple = |name: &str, size| ContainerRef::Owned(Box::new(SimpleContainer::new(name, size)));
    match name {
        "inventory" => p.player.inventory_menu.take().expect("the inventory menu"),
        "crafting" => Box::new(CraftingMenu::new(0, 64, 0)),
        "chest" => Box::new(ContainerMenu::new(simple("Chest", 27), level)),
        "large" => {
            let both = CompoundContainer::new("Large chest", simple("Chest", 27), simple("Chest", 27));
            Box::new(ContainerMenu::new(ContainerRef::Compound(Box::new(both)), level))
        }
        // The furnace and the dispenser are block entities, as in ItemRef; Java's chests there were SimpleContainers.
        "furnace" => Box::new(FurnaceMenu::new(ContainerRef::Owned(Box::new(FurnaceBlockEntity::new())))),
        "trap" => Box::new(TrapMenu::new(ContainerRef::Owned(Box::new(DispenserBlockEntity::new())))),
        other => panic!("menu {other}"),
    }
}

/// Each menu filled, clicked and closed, against `item_clicks.txt.gz`. Once a menu differs, its later lines are not
/// compared: one cause, one report.
fn run_clicks(m: &mut Mismatches) {
    randoms::set_exact(true);
    let mut level = Level::new(LevelInfo::new(42, "ref"), DimensionKind::Normal);
    // An empty chunk under the player: a level takes no item entity where it has no chunk.
    level.insert_chunk(Box::new(LevelChunk::from_blocks(0, 0, &[0; 32768])));
    randoms::set_exact(true);
    let mut p = ref_player(&level);
    p.base_mut().move_to(0.5, 64.0, 0.5, 0.0, 0.0);
    let mut menu: Option<Box<AbstractContainerMenu>> = None;
    let (mut name, mut ctx) = (String::new(), String::new());
    let mut drops = VecDeque::new();
    let mut diverged = false;
    AWARDS.take();
    for line in read_gz("item_clicks.txt.gz").lines() {
        let t: Vec<&str> = line.split(' ').collect();
        let before = m.count;
        if t[0] != "drop" && t[0] != "state" {
            if !drops.is_empty() && !diverged {
                m.note(format!("{ctx}: rust also dropped {drops:?}"));
            }
            drops.clear();
        }
        match t[0] {
            "menu" => {
                p.player.inventory.items = std::array::from_fn(|_| None);
                p.player.inventory.armor = Default::default();
                p.player.inventory.carried = None;
                name = t[1].to_owned();
                ctx = format!("menu {name}");
                diverged = false;
                let made = new_menu(&name, &mut p, &level);
                m.whole(line, &t[2..], &[s(made.slots.len())]);
                menu = Some(made);
            }
            "put" => {
                let menu = menu.as_mut().unwrap();
                menu.slot_set(int(t[1]), parse_stack(t[2]), &mut p, &mut level);
            }
            "click" | "removed" => {
                let menu = menu.as_mut().unwrap();
                let count = level.entities.order.len();
                ctx = format!("{name}: {line}");
                if t[0] == "click" {
                    let (slot, button, shift) = (int(t[1]), int(t[2]), t[3] == "1");
                    let returned = menu.clicked(slot, button, shift, &mut p, &mut level);
                    if !diverged {
                        m.whole(&ctx, &t[5..], &[s(st(returned.as_ref()))]);
                    }
                } else {
                    menu.removed(&mut p, &mut level);
                }
                drops = added_since(&level, count);
            }
            "state" if !diverged => {
                let menu = menu.as_ref().unwrap();
                let mut rust = vec![s(st(p.player.inventory.carried.as_ref()))];
                rust.extend((0..menu.slots.len() as i32).map(|i| s(st(menu.slot_get(i, &p, &level)))));
                m.whole(format!("{ctx}: state"), &t[1..], &rust);
            }
            "drop" if !diverged => match drops.pop_front() {
                Some(id) => {
                    let e = level.entities.get(id).unwrap();
                    let b = e.base();
                    let item = e.downcast_ref::<ItemEntity>().map(|i| st(Some(&i.item)));
                    let rust =
                        [s(id.0), d(b.x), d(b.y), d(b.z), d(b.xd), d(b.yd), d(b.zd), s(item.unwrap_or_default())];
                    m.whole(format!("{ctx}: drop"), &t[1..], &rust);
                }
                None => m.note(format!("{ctx}: java dropped {line}, rust did not")),
            },
            "state" | "drop" => {}
            "saveddata" => m.whole(line, &t[2..], &[s(level.get_next_saved_data_id(t[1]))]),
            other => panic!("line {other}"),
        }
        if m.count > before {
            diverged = true;
        }
    }
    m.whole("the stats awarded in the clicks", &[&java_awards("ItemRef clicks")], &[s(AWARDS.take())]);
}

// ---- Uses -------------------------------------------------------------------------------------------------------------

/// Actions whose result rests on another package's work: where these differ, the test says so and does not fail.
/// Each names what Java did that the port does not do yet. None is left: bone meal on a sapling grew the last one,
/// through WP09's tree hook.
const LEFT_TO_OTHERS: &[(&str, &str)] = &[];

/// The play area's blocks and data, as `ItemRef.snapshot` reads them.
fn snapshot(level: &Level) -> Vec<(i32, i32)> {
    let mut out = Vec::with_capacity(33 * 33 * 15);
    for x in -16..=16 {
        for z in -16..=16 {
            for y in 58..73 {
                out.push((level.get_tile(x, y, z), level.get_data(x, y, z)));
            }
        }
    }
    out
}

fn changed_blocks(before: &[(i32, i32)], after: &[(i32, i32)]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    for x in -16..=16 {
        for z in -16..=16 {
            for y in 58..73 {
                if before[i] != after[i] {
                    out.push(format!("b {x} {y} {z} {} {}", after[i].0, after[i].1));
                }
                i += 1;
            }
        }
    }
    out
}

/// What Rust printed for one action, in ItemRef's form: the result, then the `b`, `e`, `nbt` and `player` lines.
struct Outcome {
    result: Option<String>,
    blocks: Vec<String>,
    entities: Vec<Vec<V>>,
    mob: Option<String>,
    player: String,
}

fn items(p: &mut RefPlayer) -> &mut [Option<ItemStack>; 36] {
    &mut p.player.inventory.items
}

fn act(w: &[&str], p: &mut RefPlayer, level: &mut Level, target: &mut Option<EntityId>) -> Option<String> {
    let f64_at = |i: usize| w[i].parse::<f64>().unwrap();
    let f32_at = |i: usize| w[i].parse::<f32>().unwrap();
    match w[0] {
        "give" => {
            let id = int(w[2]);
            items(p)[int(w[1]) as usize] = (id != 0).then(|| ItemStack::new(id, int(w[3]), int(w[4])));
            None
        }
        "at" => {
            p.base_mut().move_to(f64_at(1), f64_at(2), f64_at(3), f32_at(4), f32_at(5));
            None
        }
        "set" => {
            level.set_tile_and_data_no_update(int(w[1]), int(w[2]), int(w[3]), int(w[4]), int(w[5]));
            None
        }
        "health" => {
            p.mob_mut().health = int(w[1]);
            None
        }
        "useon" => {
            let Some(mut held) = items(p)[0].take() else { return Some("ERR".to_owned()) };
            let used = held.use_on(p, level, int(w[1]), int(w[2]), int(w[3]), int(w[4]));
            items(p)[0] = (held.count != 0).then_some(held);
            Some(if used { "1" } else { "0" }.to_owned())
        }
        "use" => {
            let Some(held) = items(p)[0].take() else { return Some("ERR".to_owned()) };
            let returned = held.use_(level, p);
            let text = st(Some(&returned));
            items(p)[0] = (returned.count != 0).then_some(returned);
            Some(text)
        }
        "mob" => {
            let mut mob: Box<dyn Entity> =
                if w[1] == "Pig" { Box::new(Pig::new(level)) } else { Box::new(Sheep::new(level)) };
            mob.base_mut().move_to(f64_at(2), f64_at(3), f64_at(4), 0.0, 0.0);
            *target = Some(mob.base().id);
            level.add_entity(mob);
            None
        }
        "interact" | "hurt" => {
            let Some(mut held) = items(p)[0].take() else { return Some("ERR".to_owned()) };
            level.with_entity(target.unwrap(), |mob, _| {
                if w[0] == "interact" {
                    held.interact_enemy(mob);
                } else {
                    held.hurt_enemy(mob, p);
                }
            });
            items(p)[0] = (held.count > 0).then_some(held);
            None
        }
        other => panic!("action {other}"),
    }
}

fn outcome(
    result: Option<String>,
    w: &[&str],
    before: (&[(i32, i32)], usize),
    p: &RefPlayer,
    level: &Level,
    target: Option<EntityId>,
) -> Outcome {
    let entities = added_since(level, before.1)
        .into_iter()
        .map(|id| {
            let e = level.entities.get(id).unwrap();
            let b = e.base();
            let item = e.downcast_ref::<ItemEntity>().map_or("-".to_owned(), |i| st(Some(&i.item)));
            vec![
                s(id.0),
                s(class_name(e.kind())),
                d(b.x),
                d(b.y),
                d(b.z),
                d(b.xd),
                d(b.yd),
                d(b.zd),
                f(b.y_rot),
                f(b.x_rot),
                s(item),
            ]
        })
        .collect();
    let mob = (w[0] == "interact" || w[0] == "hurt").then(|| {
        let mut tag = CompoundTag::new();
        level.entities.get(target.unwrap()).unwrap().save(&mut tag);
        nbt(&tag)
    });
    let pb = &p.player;
    let mut player = format!("{} {}", pb.mob.health, pb.fishing.map_or("-".to_owned(), |id| id.0.to_string()));
    for (i, item) in pb.inventory.items.iter().enumerate() {
        if let Some(item) = item {
            player.push_str(&format!(" {i}={}", st(Some(item))));
        }
    }
    Outcome { result, blocks: changed_blocks(before.0, &snapshot(level)), entities, mob, player }
}

/// Java's lines for one action.
#[derive(Default)]
struct Expected<'a> {
    action: &'a str,
    result: Option<&'a str>,
    blocks: Vec<&'a str>,
    entities: Vec<Vec<&'a str>>,
    mob: Option<&'a str>,
    player: &'a str,
}

fn compare(e: &Expected, r: &Outcome, m: &mut Mismatches) {
    let ctx = e.action;
    m.whole(format!("{ctx}: result"), &[e.result.unwrap_or("none")], &[s(r.result.as_deref().unwrap_or("none"))]);
    m.whole(format!("{ctx}: blocks"), &e.blocks, &r.blocks.iter().map(s).collect::<Vec<_>>());
    if e.entities.len() != r.entities.len() {
        m.note(format!("{ctx}: java made {} entities, rust {}", e.entities.len(), r.entities.len()));
    }
    for (je, re) in e.entities.iter().zip(&r.entities) {
        m.whole(format!("{ctx}: entity"), je, re);
    }
    m.whole(format!("{ctx}: mob"), &[e.mob.unwrap_or("none")], &[s(r.mob.as_deref().unwrap_or("none"))]);
    m.whole(format!("{ctx}: player"), &[e.player], &[s(&r.player)]);
}

/// Each action on the test terrain, against `item_uses.txt.gz`. Actions in [`LEFT_TO_OTHERS`] are compared on their
/// own and reported, but do not fail the test.
fn run_uses(m: &mut Mismatches) {
    randoms::set_exact(true);
    let mut level = entity_terrain::build_level();
    // Bone meal grows a sapling through the level's tree hook, as the Java game's Sapling.growTree did.
    level.tree_grower = Some(pc_worldgen::feature::grow_tree);
    randoms::set_exact(true);
    let mut p = ref_player(&level);
    p.base_mut().move_to(0.5, 64.0, 0.5, 0.0, 0.0);
    let mut target = None;
    AWARDS.take();
    let data = read_gz("item_uses.txt.gz");
    let mut expected: Vec<Expected> = Vec::new();
    for line in data.lines() {
        let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
        let e = expected.last_mut();
        match (head, e) {
            ("b", Some(e)) => e.blocks.push(line),
            ("e", Some(e)) => e.entities.push(rest.split(' ').collect()),
            ("nbt", Some(e)) => e.mob = Some(rest),
            ("player", Some(e)) => e.player = line.split_once(' ').unwrap().1,
            _ => {
                let (action, result) = match line.split_once(" = ") {
                    Some((a, r)) => (a, Some(r)),
                    None => (line, None),
                };
                expected.push(Expected { action, result, ..Default::default() });
            }
        }
    }
    let mut left = Vec::new();
    for e in &expected {
        let w: Vec<&str> = e.action.split(' ').collect();
        let before = (snapshot(&level), level.entities.order.len());
        let result = act(&w, &mut p, &mut level, &mut target);
        let r = outcome(result, &w, (&before.0, before.1), &p, &level, target);
        match LEFT_TO_OTHERS.iter().find(|(a, _)| *a == e.action) {
            Some((_, why)) => {
                let mut own = Mismatches::default();
                compare(e, &r, &mut own);
                if own.count > 0 {
                    left.push(format!("{} ({why}):\n{}", e.action, own.list.join("\n")));
                }
            }
            None => compare(e, &r, m),
        }
    }
    if !left.is_empty() {
        eprintln!("left to other packages, {} actions differ:\n{}", left.len(), left.join("\n"));
    }
    m.whole("the stats awarded in the uses", &[&java_awards("ItemRef uses")], &[s(AWARDS.take())]);
}

// ---- Maps -------------------------------------------------------------------------------------------------------------

/// `ItemRef.mapHash`.
fn map_hash(x: i32, z: i32) -> i32 {
    let mut h = x.wrapping_mul(73428767) ^ z.wrapping_mul(912931);
    h = h.wrapping_mul(h).wrapping_mul(31).wrapping_add(h.wrapping_mul(7));
    ((h as u32) >> 8) as i32
}

/// `ItemRef.mapBlock`: patches of water (some under ice), sand, grass, stone, snow, floating leaves, glass with a
/// torch on it and lava, on bedrock, with a stone pillar to the top of the world at 20, 20.
fn map_block(x: i32, y: i32, z: i32) -> u8 {
    if y == 0 {
        return 7;
    }
    if x == 20 && z == 20 {
        return 1;
    }
    let h = map_hash(x >> 2, z >> 2);
    let ground = 56 + (h & 15);
    let pick = |below: u8, top: u8| {
        if y < ground {
            below
        } else if y == ground {
            top
        } else {
            0
        }
    };
    match h >> 4 & 7 {
        0 => {
            let floor = 61 - (h >> 7 & 7);
            if y <= floor {
                12
            } else if y == 62 && (h >> 11 & 1) == 1 {
                79
            } else if y <= 62 {
                9
            } else {
                0
            }
        }
        1 => pick(24, 12),
        2 => pick(3, 2),
        3 => pick(1, 1),
        4 => {
            if y == ground + 1 {
                78
            } else {
                pick(3, 2)
            }
        }
        5 => {
            if y == ground + 3 || y == ground + 4 {
                18
            } else {
                pick(3, 2)
            }
        }
        6 => match y - ground {
            1 => 20,
            2 => 50,
            _ => pick(3, 2),
        },
        _ => {
            if y < ground - 1 {
                1
            } else if y <= ground {
                11
            } else {
                0
            }
        }
    }
}

fn map_terrain(cx: i32, cz: i32) -> Vec<u8> {
    let mut blocks = vec![0u8; 32768];
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..128 {
                blocks[(x << 11 | z << 7 | y) as usize] = map_block(cx * 16 + x, y, cz * 16 + z);
            }
        }
    }
    blocks
}

fn inventory(level: &mut Level, id: EntityId) -> &mut [Option<ItemStack>; 36] {
    let e = level.entities.get_mut(id).unwrap();
    &mut e.as_player_mut().unwrap().player_mut().inventory.items
}

/// `ItemRef.walk`: a map made by `p1` and ticked in its hand for `ticks` ticks as it walks, while `others` carry
/// copies that tick too (halfway the first drops its copy; at three quarters the second goes far off the map);
/// compared after each player's tick, then at the end.
fn walk<'a>(
    level: &mut Level,
    p1: EntityId,
    others: Option<(EntityId, EntityId)>,
    scale: i8,
    ticks: i32,
    lines: &mut impl Iterator<Item = &'a str>,
    m: &mut Mismatches,
) {
    let mut map = ItemStack::new(358, 1, 0);
    level.with_entity(p1, |e, level| map.crafted(level, e));
    let id = MapItem::get_saved_data(&mut map, level);
    let made = MapItem::with_saved_data(level, &id, |d, _| {
        d.scale = scale;
        [s(st(Some(&map))), s(d.x_center), s(d.z_center), s(d.dimension), s(d.scale)]
    })
    .unwrap();
    let line = lines.next().unwrap();
    let t: Vec<&str> = line.split(' ').collect();
    m.whole(line, &t[1..], &made);
    inventory(level, p1)[0] = Some(map.copy());
    if let Some((p2, p3)) = others {
        inventory(level, p2)[3] = Some(map.copy());
        inventory(level, p3)[8] = Some(map.copy());
    }
    for tick in 0..ticks {
        level.with_entity(p1, |e, _| {
            let b = e.base();
            let (x, z, y_rot) = (b.x + 0.7, b.z - 0.3, b.y_rot + 13.0);
            e.base_mut().move_to(x, 64.0, z, y_rot, 0.0);
        });
        if let Some((p2, p3)) = others {
            if tick == ticks / 2 {
                inventory(level, p2)[3] = None;
            }
            if tick == ticks * 3 / 4 {
                let e = level.entities.get_mut(p3).unwrap();
                let (x, z) = (e.base().x + 2000.0, e.base().z);
                e.base_mut().move_to(x, 64.0, z, 0.0, 0.0);
            }
        }
        let mut tickers = vec![(p1, 0, true)];
        if let Some((p2, p3)) = others {
            if inventory(level, p2)[3].is_some() {
                tickers.push((p2, 3, false));
            }
            tickers.push((p3, 8, false));
        }
        for (who, slot, selected) in tickers {
            level.with_entity(who, |e, level| {
                let mut stack = e.as_player_mut().unwrap().player_mut().inventory.items[slot].take().unwrap();
                stack.tick_in_inventory(level, e, slot as i32, selected);
                e.as_player_mut().unwrap().player_mut().inventory.items[slot] = Some(stack);
            });
            let rust = MapItem::with_saved_data(level, &id, |d, _| {
                let mut v = vec![s(tick), s(who.0), s(d.tick_count), s(d.viewers.len())];
                v.extend(d.markers.iter().map(|k| s(format!("{},{},{},{}", k.type_, k.x, k.z, k.rotation))));
                v
            })
            .unwrap();
            let line = lines.next().unwrap();
            let t: Vec<&str> = line.split(' ').collect();
            m.whole(format!("{id} tick {tick}"), &t[1..], &rust);
        }
    }
    MapItem::with_saved_data(level, &id, |d, _| {
        let line = lines.next().unwrap();
        m.whole(format!("{id} colours"), &line.split(' ').collect::<Vec<_>>()[1..], &[s(hex(&d.colors))]);
        for v in &d.viewers {
            let line = lines.next().unwrap();
            let t: Vec<&str> = line.split(' ').collect();
            let mut rust = vec![s(v.player.0)];
            rust.extend((0..128).map(|i| s(format!("{},{}", v.y_min[i], v.y_max[i]))));
            m.whole(format!("{id} viewer"), &t[1..], &rust);
        }
        let line = lines.next().unwrap();
        let mut tag = CompoundTag::new();
        SavedData::save(&*d, &mut tag);
        m.whole(format!("{id} saved"), &line.split(' ').collect::<Vec<_>>()[1..], &[s(nbt(&tag))]);
    });
}

/// Maps against `item_maps.txt.gz`.
fn run_maps(m: &mut Mismatches) {
    let data = read_gz("item_maps.txt.gz");
    let mut lines = data.lines();
    randoms::set_exact(true);
    let mut level = Level::new(LevelInfo::new(42, "ref"), DimensionKind::Normal);
    for cx in -5..=4 {
        for cz in -5..=4 {
            level.insert_chunk(Box::new(LevelChunk::from_blocks(cx, cz, &map_terrain(cx, cz))));
            level.recalc_heightmap(cx, cz);
        }
    }
    randoms::set_exact(true);
    let mut ids = Vec::new();
    for (x, y, z, y_rot) in [(0.5, 64.0, 0.5, 30.0), (20.5, 70.0, -10.5, 100.0), (-30.5, 64.0, 40.5, 200.0)] {
        let mut p = ref_player(&level);
        p.base_mut().move_to(x, y, z, y_rot, 0.0);
        ids.push(p.base().id);
        level.add_entity(Box::new(p));
    }
    walk(&mut level, ids[0], Some((ids[1], ids[2])), 0, 80, &mut lines, m);
    level.entities.get_mut(ids[0]).unwrap().base_mut().move_to(-20.5, 64.0, 10.5, 300.0, 0.0);
    walk(&mut level, ids[0], None, 1, 40, &mut lines, m);

    randoms::set_exact(true);
    let mut nether = Level::new(LevelInfo::new(42, "ref"), DimensionKind::Hell);
    let mut p = ref_player(&nether);
    p.base_mut().move_to(5.5, 64.0, -7.5, 0.0, 0.0);
    let id = p.base().id;
    nether.add_entity(Box::new(p));
    walk(&mut nether, id, None, 0, 40, &mut lines, m);

    let mut loads = 0;
    for line in lines {
        let t: Vec<&str> = line.split(' ').collect();
        assert_eq!(t[0], "load");
        let (_, tag) = pc_nbt::io::read(&unhex(t[1])).unwrap();
        let mut data = MapSavedData::new("map_9");
        SavedData::load(&mut data, &tag);
        let mut saved = CompoundTag::new();
        SavedData::save(&data, &mut saved);
        m.whole(format!("load {}", loads), &t[2..], &[s(nbt(&saved))]);
        loads += 1;
    }
    assert_eq!(loads, 3, "the odd-sized tags");
}

/// The randoms are process-wide, so the three run in one test.
#[test]
fn clicks_uses_and_maps_match_java() {
    let mut m = Mismatches::default();
    run_clicks(&mut m);
    run_uses(&mut m);
    run_maps(&mut m);
    m.finish("clicks, uses and maps");
}
