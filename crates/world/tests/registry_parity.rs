//! The block, item and material registries against the Java game's, field by field.
//!
//! Regenerate the data with (see tools/java-ref/WorldRef.java):
//!
//! ```sh
//! "C:/Program Files/Java/jdk-25/bin/java.exe" -cp D:/Downoloads/MinecraftMod/minecraft/bin \
//!   tools/java-ref/WorldRef.java registry | gzip -9n > crates/world/tests/data/world_registry.txt.gz.new
//! mv crates/world/tests/data/world_registry.txt.gz.new crates/world/tests/data/world_registry.txt.gz
//! ```
//!
//! `lone` lines put each block with each data alone in a loaded chunk at (8, 64, 8), with air round it, and ask what
//! needs a level: its shape there, its boxes, its solid sides, its faces' textures, whether its faces are drawn
//! against air, and where four rays hit it. Java kept a block's last shape in the block; the reference sets the shape
//! back to the constructor's before each question, which is the shape pc-world's blocks return.
//!
//! `drop` lines break each block with each data under four seeded randoms: `spawnResources` draws the count first,
//! then the kind of each item, from one random. `spawnaux` lines give the data of what drops.
//!
//! One kind of value is left out, listed below with its reason: the few blocks whose Java shape was only ever set by
//! some other call, where pc-world returns the shape the placed block has.

mod common;

use common::*;
use pc_core::{JavaRandom, Vec3};
use pc_world::block::blocks;
use pc_world::chunk::LevelChunk;
use pc_world::dimension::DimensionKind;
use pc_world::item::{ItemStack, items};
use pc_world::level::{Level, LevelInfo};
use pc_world::material;
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// `lone` values where Java's answer is the shape some other call left in the block, not the block's own.
///
/// - Torches (50) and redstone torches (75, 76) set their shape only in `clip`, and ladders (65) only in `getAABB`
///   and `getTileAABB`; their `updateShape` leaves whatever shape the last call set. pc-world returns the placed
///   block's own shape (what the player sees picked and outlined).
/// - The piston arm (34) sets its plate shape in `updateShape`, but its `addAABBs`, which collision calls every tick,
///   ends by setting the full cube, so on the game thread `getAABB` mostly saw the full cube. pc-world answers that.
const STATEFUL_SHAPES: &[(i32, &str)] = &[
    (34, "aabb"),
    (50, "shape"),
    (50, "tileaabb"),
    (65, "shape"),
    (65, "clip"),
    (75, "shape"),
    (75, "tileaabb"),
    (76, "shape"),
    (76, "tileaabb"),
];

fn data() -> &'static str {
    static DATA: OnceLock<String> = OnceLock::new();
    DATA.get_or_init(|| read_gz("world_registry.txt.gz"))
}

fn lines(key: &str) -> impl Iterator<Item = Vec<&'static str>> {
    data().lines().map(|l| l.split(' ').collect::<Vec<_>>()).filter(move |t| t[0] == key)
}

#[test]
fn materials_match_java() {
    let mut m = Mismatches::default();
    let mut names = BTreeSet::new();
    for t in lines("material") {
        let name = t[1];
        names.insert(name);
        let Some(mat) = material::ALL.iter().find(|m| m.name == name) else {
            m.note(format!("material {name} is missing"));
            continue;
        };
        let rust = [
            b(mat.is_liquid()),
            b(mat.is_solid()),
            b(mat.blocks_light()),
            b(mat.blocks_motion()),
            b(mat.is_flammable()),
            b(mat.is_replaceable()),
            b(mat.is_solid_blocking()),
            b(mat.is_always_destroyable()),
            s(mat.get_piston_reaction()),
            s(mat.tint.id),
            s(mat.tint.rgb),
        ];
        m.whole(format!("material {name}"), &t[2..], &rust);
    }
    assert_eq!(names.len(), material::ALL.len(), "Java and Rust have different materials");
    m.finish("materials");
}

#[test]
fn blocks_match_java() {
    let r = blocks();
    let mut m = Mismatches::default();
    let mut java_ids = BTreeSet::new();
    for t in lines("tile") {
        let id: i32 = t[1].parse().unwrap();
        java_ids.insert(id);
        let Some(bl) = r.get(id) else {
            m.note(format!("tile {id} is missing"));
            continue;
        };
        let p = bl.props();
        let ctx = format!("tile {id} {}", t[2]);
        let v = &t[3..];
        match t[2] {
            "class" => {}
            "desc" => m.whole(ctx, v, &[opt(bl.get_description_id())]),
            "texname" => m.whole(ctx, v, &[opt(p.texture_name)]),
            "material" => m.whole(ctx, v, &[s(p.material.name)]),
            "num" => m.whole(
                ctx,
                v,
                &[
                    f(p.destroy_speed),
                    f(p.explosion_resistance),
                    f(p.gravity),
                    f(p.friction),
                    f(bl.get_destroy_speed()),
                    f(bl.get_explosion_resistance(None)),
                ],
            ),
            "sound" => {
                let st = p.sound_type;
                m.whole(
                    ctx,
                    v,
                    &[
                        s(st.name),
                        f(st.get_volume()),
                        f(st.get_pitch()),
                        s(st.get_break_sound()),
                        s(st.get_step_sound()),
                    ],
                )
            }
            "arrays" => {
                let i = id as usize;
                m.whole(
                    ctx,
                    v,
                    &[
                        b(r.should_tick[i]),
                        b(r.solid[i]),
                        b(r.is_entity_tile[i]),
                        s(r.light_block[i]),
                        b(r.translucent[i]),
                        s(r.light_emission[i]),
                        b(r.faced_light[i]),
                        b(r.send_tile_data[i]),
                    ],
                )
            }
            "props" => m.whole(
                ctx,
                v,
                &[
                    b(p.mined_stat),
                    b(bl.is_cube_shaped()),
                    s(bl.get_render_shape()),
                    b(bl.is_solid_render()),
                    s(bl.get_render_layer()),
                    b(bl.may_pick()),
                    s(bl.get_tick_delay()),
                    s(bl.get_piston_reaction()),
                    b(bl.is_signal_source()),
                    b(bl.has_mined_stat()),
                ],
            ),
            "shape" => m.whole(ctx, v, &aabb(&p.shape)),
            "defshape" => m.whole(ctx, v, &aabb(&bl.get_default_shape())),
            "tex1" => m.each(ctx, v, |face| icon(bl.get_texture(face as i32))),
            "tex" => {
                let face: i32 = v[0].parse().unwrap();
                m.each(ctx, &v[1..], |data| icon(bl.get_texture_data(face, data as i32)))
            }
            "color" => m.each(ctx, v, |data| s(bl.get_color(data as i32))),
            "pick" => m.each(ctx, v, |i| b(bl.may_pick_data(i as i32 % 16, i >= 16))),
            "itemglow" => m.each(ctx, v, |i| s(bl.get_item_glow(i as i32 / 16, i as i32 % 16))),
            "spawnaux" => m.each(ctx, v, |data| s(bl.get_spawn_resources_aux_value(data as i32))),
            "drop" => m.each(ctx, v, |i| {
                let data = (i / 4) as i32;
                let mut random = JavaRandom::new(1000 * data as i64 + (i % 4) as i64);
                let count = bl.get_resource_count(&mut random);
                s(format!("{count}:{}", bl.get_resource(data, &mut random)))
            }),
            other => panic!("unknown key {other}"),
        }
    }
    let rust_ids: BTreeSet<i32> = r.iter().map(|b| b.id()).collect();
    assert_eq!(java_ids, rust_ids, "Java and Rust register different blocks");
    m.finish("blocks");
}

#[test]
fn lone_blocks_match_java() {
    let mut level = Level::new(LevelInfo::new(42, "ref"), DimensionKind::Normal);
    level.insert_chunk(Box::new(LevelChunk::from_blocks(0, 0, &[0; 32768])));
    let (x, y, z) = (8, 64, 8);
    let nb = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)];
    let rays = [
        [0.5, 1.5, 0.5, 0.5, -0.5, 0.5],
        [-0.5, 0.3, 0.6, 1.5, 0.3, 0.6],
        [0.4, 0.6, 1.5, 0.4, 0.6, -0.5],
        [0.9, 0.05, -0.5, 0.1, 0.95, 1.5],
    ];
    let mut m = Mismatches::default();
    let mut placed = None;
    for t in lines("lone") {
        let id: i32 = t[1].parse().unwrap();
        let data: i32 = t[2].parse().unwrap();
        if placed != Some((id, data)) {
            level.set_tile_and_data_raw(x, y, z, 0, 0);
            level.set_tile_and_data_raw(x, y, z, id, data);
            placed = Some((id, data));
        }
        if STATEFUL_SHAPES.contains(&(id, t[3])) {
            continue;
        }
        let bl = blocks().block(id);
        let ctx = format!("lone {id} {data} {}", t[3]);
        let v = &t[4..];
        let shape = bl.get_shape(&level, x, y, z);
        match t[3] {
            "shape" => m.whole(ctx, v, &aabb(&shape)),
            "aabb" => m.whole(ctx, v, &opt_aabb(bl.get_aabb(&level, x, y, z))),
            "tileaabb" => m.whole(ctx, v, &aabb(&bl.get_tile_aabb(&level, x, y, z))),
            "side" => m.each(ctx, v, |face| b(bl.has_solid_side(&level, x, y, z, face as i32))),
            "texat" => m.each(ctx, v, |face| icon(bl.get_texture_at(&level, x, y, z, face as i32))),
            "render" => m.each(ctx, v, |face| {
                let (dx, dy, dz) = nb[face];
                b(bl.should_render_face(&level, x + dx, y + dy, z + dz, face as i32, &shape))
            }),
            "clip" => {
                let ray = rays[v[0].parse::<usize>().unwrap()];
                let (xf, yf, zf) = (x as f64, y as f64, z as f64);
                let a = Vec3::new(xf + ray[0], yf + ray[1], zf + ray[2]);
                let bb = Vec3::new(xf + ray[3], yf + ray[4], zf + ray[5]);
                m.whole(ctx, &v[1..], &hit(bl.clip(&level, x, y, z, a, bb)))
            }
            other => panic!("unknown key {other}"),
        }
    }
    m.finish("lone blocks");
}

#[test]
fn items_match_java() {
    let r = items();
    let mut m = Mismatches::default();
    let mut java_ids = BTreeSet::new();
    for t in lines("item") {
        let id: i32 = t[1].parse().unwrap();
        java_ids.insert(id);
        let Some(it) = r.get(id) else {
            m.note(format!("item {id} is missing"));
            continue;
        };
        let p = it.props();
        let ctx = format!("item {id} {}", t[2]);
        let v = &t[3..];
        match t[2] {
            "class" => {}
            "props" => m.whole(
                ctx,
                v,
                &[
                    s(it.get_max_stack_size()),
                    s(p.max_damage),
                    b(p.hand_equipped),
                    b(it.is_stacked_by_data()),
                    s(p.crafting_remaining_item.unwrap_or(-1)),
                    opt(it.get_texture_name()),
                    opt(it.get_description_id().as_deref()),
                ],
            ),
            "flags" => m.whole(
                ctx,
                v,
                &[
                    b(it.has_block_icon()),
                    b(it.is_hand_equipped()),
                    b(it.is_mirrored_art()),
                    b(it.can_be_depleted()),
                    b(it.has_crafting_remaining_item()),
                    s(it.get_attack_damage(None)),
                ],
            ),
            "icon" => m.each(ctx, v, |aux| icon(it.get_icon(aux as i32))),
            "descfor" => {
                m.each(ctx, v, |aux| opt(it.get_description_id_for(&ItemStack::new(id, 1, aux as i32)).as_deref()))
            }
            "leveldata" => m.each(ctx, v, |aux| s(it.get_level_data_for_aux_value(aux as i32))),
            "color" => m.each(ctx, v, |data| s(it.get_color(data as i32))),
            "speed" => {
                let stack = ItemStack::new(id, 1, 0);
                let rust: Vec<V> = blocks()
                    .iter()
                    .filter_map(|bl| {
                        let sp = it.get_destroy_speed(&stack, bl);
                        (sp != 1.0).then(|| s(format!("{}:{:x}", bl.id(), sp.to_bits())))
                    })
                    .collect();
                m.whole(ctx, v, &rust)
            }
            "special" => {
                let rust: Vec<V> =
                    blocks().iter().filter(|bl| it.can_destroy_special(*bl)).map(|bl| s(bl.id())).collect();
                m.whole(ctx, v, &rust)
            }
            other => panic!("unknown key {other}"),
        }
    }
    let rust_ids: BTreeSet<i32> = r.iter().map(|i| i.id()).collect();
    assert_eq!(java_ids, rust_ids, "Java and Rust register different items");
    m.finish("items");
}
