//! The entity tests' terrain, made as `EntityRef.java`'s `block` makes it: a grass floor at y 63 with a pond, a wall,
//! a rail line, slabs and stairs, and pillars and pits from a seeded random. Shared by `tests/entity_parity.rs` and
//! `benches/entity_tick.rs`, which include it by path.

use pc_core::JavaRandom;
use pc_world::chunk::LevelChunk;
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo};

/// 0: none, 1 to 3: a pillar that high, -1: a pit.
pub fn obstacles() -> Vec<[i32; 49]> {
    let mut obstacles = vec![[0; 49]; 49];
    let mut r = JavaRandom::new(777);
    for x in -24..=24i32 {
        for z in -24..=24i32 {
            let roll = r.next_int_bounded(40);
            let o = if roll < 3 {
                1 + r.next_int_bounded(3)
            } else if roll == 3 {
                -1
            } else {
                0
            };
            obstacles[(x + 24) as usize][(z + 24) as usize] = o;
        }
    }
    obstacles
}

fn in_pond(x: i32, z: i32) -> bool {
    (-14..=-4).contains(&x) && (-14..=-4).contains(&z)
}

fn special(x: i32, z: i32) -> bool {
    let wall = x == 4 && (-6..=6).contains(&z);
    let rail = x == 10 && (-12..=12).contains(&z);
    let steps = z == -8 && (6..=12).contains(&x);
    let clear = x.abs() <= 2 && z.abs() <= 2;
    in_pond(x, z) || wall || rail || steps || clear
}

pub fn block(obstacles: &[[i32; 49]], x: i32, y: i32, z: i32) -> u8 {
    let obstacle = || {
        if !special(x, z) && x.abs() <= 24 && z.abs() <= 24 {
            obstacles[(x + 24) as usize][(z + 24) as usize]
        } else {
            0
        }
    };
    if in_pond(x, z) && (59..=63).contains(&y) {
        return 9;
    }
    if y < 63 {
        return 1;
    }
    if y == 63 {
        return if obstacle() == -1 { 0 } else { 2 };
    }
    if x == 4 && (-6..=6).contains(&z) && y <= 65 {
        return 1;
    }
    if x == 10 && (-12..=12).contains(&z) && y == 64 {
        return 66;
    }
    if z == -8 && (6..=12).contains(&x) && y == 64 {
        return if x & 1 == 0 { 44 } else { 53 };
    }
    let o = obstacle();
    if o > 0 && y < 64 + o {
        return 1;
    }
    0
}

pub fn terrain(obstacles: &[[i32; 49]], cx: i32, cz: i32) -> Vec<u8> {
    let mut blocks = vec![0u8; 32768];
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..128 {
                blocks[(x << 11 | z << 7 | y) as usize] = block(obstacles, cx * 16 + x, y, cz * 16 + z);
            }
        }
    }
    blocks
}

/// `EntityRef.buildLevel`: 7 × 7 chunks of the terrain, difficulty 2, the level random at a known seed.
pub fn build_level() -> Level {
    let obstacles = obstacles();
    let mut level = Level::new(LevelInfo::new(42, "ref"), DimensionKind::Normal);
    for cx in -3..=3 {
        for cz in -3..=3 {
            level.insert_chunk(Box::new(LevelChunk::from_blocks(cx, cz, &terrain(&obstacles, cx, cz))));
            level.recalc_heightmap(cx, cz);
        }
    }
    level.difficulty = 2;
    level.random.set_seed(4242);
    level
}
