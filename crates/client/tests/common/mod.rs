//! What pc-client's parity tests share: reading the gzipped Java data, comparing numbers bit for bit, and the test
//! terrain of `tools/java-ref/LocalPlayerRef.java`.

#![allow(dead_code, reason = "each test uses its own part")]

use pc_protocol::ServerboundPacket;
use pc_world::chunk::LevelChunk;
use pc_world::dimension::DimensionKind;
use pc_world::level::{Level, LevelInfo};
use std::io::Read;

pub fn read_gz(name: &str) -> String {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).unwrap();
    text
}

// ---- The terrain ------------------------------------------------------------------------------------------------------

pub const STONE: u8 = 1;
pub const GRASS: u8 = 2;
pub const CALM_WATER: u8 = 9;
pub const SLAB: u8 = 44;
pub const LADDER: u8 = 65;

/// `LocalPlayerRef.block`: a grass floor at y 63 with a pool, a wall, a tower, a step and slabs, a ladder on a column
/// and a pillar.
pub fn block(x: i32, y: i32, z: i32) -> u8 {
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

/// One chunk of the terrain, unlit; the ladder hangs on the block to its west (data 5).
pub fn terrain_chunk(cx: i32, cz: i32) -> LevelChunk {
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
                if block(cx * 16 + x, y, cz * 16 + z) == LADDER {
                    chunk.set_data_raw(x, y, z, 5);
                }
            }
        }
    }
    chunk
}

/// `LocalPlayerRef.buildLevel`: 7 × 7 chunks, online and at difficulty 3 as a client's level is.
pub fn build_level() -> Level {
    let mut level = Level::new(LevelInfo::new(42, "ref"), DimensionKind::Normal);
    for cx in -3..=3 {
        for cz in -3..=3 {
            level.insert_chunk(Box::new(terrain_chunk(cx, cz)));
            level.recalc_heightmap(cx, cz);
        }
    }
    level.is_online = true;
    level.difficulty = 3;
    level.random.set_seed(4242);
    level
}

// ---- Comparing ----------------------------------------------------------------------------------------------------------

pub fn java_double(t: &str) -> f64 {
    t.parse().unwrap_or_else(|_| panic!("not a double: {t}"))
}

pub fn java_float(t: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(t, 16).unwrap_or_else(|_| panic!("not float bits: {t}")))
}

pub fn java_bool(t: &str) -> bool {
    t == "1"
}

/// One value against Java's: doubles and floats bit for bit.
#[derive(Clone, Copy, Debug)]
pub enum V {
    D(f64),
    F(f32),
    B(bool),
}

impl V {
    pub fn matches(self, java: &str) -> bool {
        match self {
            V::D(v) => v.to_bits() == java_double(java).to_bits(),
            V::F(v) => v.to_bits() == java_float(java).to_bits(),
            V::B(v) => v == java_bool(java),
        }
    }
}

/// A sent packet as Java's line has it: what MovePlayerPacket's fields held (zero where a part was not sent), the
/// player's command, or a container's click, ack or close.
pub fn send_line(packet: &ServerboundPacket) -> Option<(&'static str, Vec<V>)> {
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
        ServerboundPacket::ContainerClick { container, slot, button, uid, shift_down, item } => {
            let (id, count, aux) = item.map_or((-1, 0, 0), |i| (i.id, i.count, i.aux));
            let mut v: Vec<V> = [*container, *slot, *button, *uid as i32].map(|n| V::D(n as f64)).to_vec();
            v.push(V::B(*shift_down));
            v.extend([id, count, aux].map(|n| V::D(n as f64)));
            Some(("click", v))
        }
        ServerboundPacket::ContainerAck { container, uid, accepted } => {
            Some(("ack", vec![V::D(*container as f64), V::D(*uid as f64), V::B(*accepted)]))
        }
        ServerboundPacket::ContainerClose { container } => Some(("close", vec![V::D(*container as f64)])),
        _ => None,
    }
}
