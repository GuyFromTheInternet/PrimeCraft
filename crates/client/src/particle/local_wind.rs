//! The wind at a place, as the ground and the blocks round it leave it (Java: `client.particle.LocalWind`).
//!
//! It is the weather's wind ([`Wind`], as it blows in the open two metres up), slowed near the ground, sheltered by
//! what stands upwind, stopped by what stands in its way, and kept out of rooms and caves but for what their openings
//! let in:
//! - **Near the ground.** The ground drags on the air, which slows toward it by the log of the height over the
//!   ground's roughness (a tenth of a metre: grass, crops and the like).
//! - **Behind what stands upwind.** How sheltered a place is goes by how steeply the tops of what stands upwind rise
//!   from it, as measured behind windbreaks; close behind a wall, near the ground, the air eddies back toward it.
//!   Three lines a block apart look for what stands upwind.
//! - **How much a block holds back:** the share of its square, seen from the wind, that its solid shape fills. Leaves,
//!   fences and construction netting let half the air through, a scaffold's tubes most of it.
//! - **Indoors.** Under a roof no wind comes down from above; a wall joined to the roof keeps the air out altogether.
//!   A window or a door to the wind lets a draught in; with no way out on the far side, a third as strong.
//! - **Before a wall in the way.** The air slows from about the wall's height in front of it and parts at the face:
//!   above two thirds of its height up and over, below it down to the ground.
//!
//! What is worked out for a place is kept for a second. The gusts and lulls sweep through as the weather's wind
//! carries them. Java's `Math.log` and `Math.exp` are narrowed to floats here, so the platform's give the same floats.

use super::{max_d, max_f, min_d, min_f};
use pc_core::{java, mth};
use pc_render::weather::wind::Wind;
use pc_world::block::{Block, blocks, liquid};
use pc_world::ids::block as tile;
use pc_world::level::Level;
use pc_world::material;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::LazyLock;
use std::time::Instant;

/// How rough the ground is for the air, in metres (blocks): grass, crops and the like.
const ROUGHNESS: f32 = 0.1;
/// The height above the ground the weather's wind is given for.
const REFERENCE_HEIGHT: f32 = 2.0;
static PROFILE_NORM: LazyLock<f32> =
    LazyLock::new(|| java::strict_log(1.0 + (REFERENCE_HEIGHT / ROUGHNESS) as f64) as f32);
/// The most the wind high over the ground comes to, against the wind two metres up: some fifteen metres up.
const PROFILE_MAX: f32 = 1.6;
/// How far upwind what shelters a place is looked for, a block at a time; the farthest count less over the last
/// [`UPWIND_FADE`], so that a shelter does not end at a line.
const UPWIND: i32 = 64;
const UPWIND_FADE: i32 = 16;
/// The slope of what stands upwind behind which the wind is a third gone: its top ten times as far off as it is high.
const LEE_SLOPE: f32 = 0.1;
/// How far downwind a wall in the way, or a way out from under a roof, is looked for.
const AHEAD: i32 = 12;
/// How high above a place a roof is looked for, and how high a wall's top.
const UP: i32 = 12;
/// How far below a place the ground is looked for.
const DOWN: i32 = 16;
/// How many ticks what is worked out for a place is kept: a second.
const KEEP: i32 = 20;
/// Deep behind a wall with no roof over it, the share of the wind that the air coming over its top still stirs up.
const STIRRED: f32 = 0.1;
/// Close behind a wall, near the ground: the share of the wind it takes that eddies back toward it.
const EDDY: f32 = 0.2;
/// Under a roof with no way out downwind: the share of the draught that still gets in.
const DEAD_END: f32 = 0.35;
/// Of the air a wall in the way stops, the share that goes up or down its face.
const ALONG_THE_FACE: f32 = 0.5;
/// How high up a wall the air that meets it parts, up or down, as a share of its height.
const PARTING: f32 = 0.65;

/// What the ground and the blocks round a place do to the weather's wind there.
#[derive(Clone, Copy, Debug, Default)]
struct Place {
    /// The share of the weather's wind blowing on its way here; less than 0 where it eddies back.
    along: f32,
    /// The share of the wind's speed turned up (or down, less than 0) before a wall in the way.
    up: f32,
    /// The share of the wind that reaches here at all, for its gusts' up and down draughts.
    open: f32,
    /// The height of the ground below.
    ground: f32,
    /// Whether a block over the place keeps the wind from coming down.
    roofed: bool,
    /// Whether the air that gets in under a roof here has a way out downwind.
    way_out: bool,
    /// When it was worked out.
    tick: i32,
}

/// A hash of a place's key: one multiply, for keys that are packed block places.
#[derive(Default)]
struct KeyHasher(u64);

impl Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 29
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ *b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }

    fn write_i64(&mut self, v: i64) {
        self.0 = (v as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

/// See the module documentation.
#[derive(Clone, Debug, Default)]
pub struct LocalWind {
    wind: Wind,
    /// What is worked out for each place, by block ([`key`]).
    places: HashMap<i64, Place, BuildHasherDefault<KeyHasher>>,
    ticks: i32,
    /// For the test harness: how many places have been worked out, and in how many nanoseconds, since
    /// [`LocalWind::cost`] last told.
    worked: i32,
    nanos: u64,
    since: i32,
}

impl LocalWind {
    pub fn new() -> Self {
        Self::default()
    }

    /// `new LocalWind(wind)`: working from the weather's wind as it blows now.
    pub fn with(wind: &Wind) -> Self {
        Self { wind: wind.clone(), ..Self::default() }
    }

    /// `weather()`: the weather's wind this works from.
    pub fn weather(&self) -> &Wind {
        &self.wind
    }

    /// `tick(level)`: takes the weather's wind as it blows this tick (Java's held the atmosphere's own), counts a tick
    /// and forgets what was worked out too long ago. A new world forgets everything ([`LocalWind::clear`]).
    pub fn tick(&mut self, wind: &Wind) {
        self.wind.clone_from(wind);
        self.ticks += 1;
        if self.ticks % KEEP == 0 {
            let ticks = self.ticks;
            self.places.retain(|_, p| ticks - p.tick < KEEP);
        }
    }

    /// Forgets what was worked out: for another world.
    pub fn clear(&mut self) {
        self.places.clear();
    }

    /// `velocityAt`: the air's velocity at x, y, z in blocks a tick.
    pub fn velocity_at(&mut self, level: &Level, x: f64, y: f64, z: f64) -> [f32; 3] {
        let mut out = self.wind.velocity_at(x, y, z);
        let place = self.place(level, mth::floor_f64(x), mth::floor_f64(y), mth::floor_f64(z));
        let profile = profile((y - place.ground as f64) as f32);
        let speed = mth::sqrt(out[0] * out[0] + out[2] * out[2]);
        out[0] *= place.along * profile;
        out[2] *= place.along * profile;
        out[1] = (out[1] * place.open + speed * place.up) * profile;
        out
    }

    /// `share`: the wind's speed on its way at x, y, z (or up, if `up`), in percent of the weather's wind there in the
    /// open two metres up; worked out afresh.
    pub fn share(&mut self, level: &Level, x: f64, y: f64, z: f64, up: bool) -> f32 {
        self.places.remove(&key(mth::floor_f64(x), mth::floor_f64(y), mth::floor_f64(z)));
        let free = self.wind.velocity_at(x, y, z);
        let here = self.velocity_at(level, x, y, z);
        let speed = mth::sqrt(free[0] * free[0] + free[2] * free[2]);
        if speed <= 0.0 {
            return 0.0;
        }
        if up {
            let place = self.place(level, mth::floor_f64(x), mth::floor_f64(y), mth::floor_f64(z));
            return (here[1] - free[1] * place.open * profile((y - place.ground as f64) as f32)) / speed * 100.0;
        }
        (here[0] * self.wind.dir_x() + here[2] * self.wind.dir_z()) / speed * 100.0
    }

    /// `cost`: how many places are kept, and how many were worked out a tick, taking how long, since it last told.
    pub fn cost(&mut self) -> String {
        let ticks = (self.ticks - self.since).max(1);
        let text = format!(
            "wind kept for {} places; worked out for {:.1} a tick over the last {} ticks, {:.3} ms a tick",
            self.places.len(),
            self.worked as f64 / ticks as f64,
            ticks,
            self.nanos as f64 / 1.0e6 / ticks as f64
        );
        self.worked = 0;
        self.nanos = 0;
        self.since = self.ticks;
        text
    }

    /// How many places are kept.
    pub fn kept(&self) -> usize {
        self.places.len()
    }

    /// `place`: what is worked out for the place x, y, z, kept for [`KEEP`] ticks.
    fn place(&mut self, level: &Level, x: i32, y: i32, z: i32) -> Place {
        let key = key(x, y, z);
        match self.places.get(&key) {
            Some(place) if self.ticks - place.tick < KEEP => *place,
            _ => {
                let start = Instant::now();
                let mut place = self.work_out(level, x, y, z);
                self.nanos += start.elapsed().as_nanos() as u64;
                self.worked += 1;
                place.tick = self.ticks;
                self.places.insert(key, place);
                place
            }
        }
    }

    /// `workOut`: what the ground and the blocks round the place x, y, z do to the wind there.
    fn work_out(&self, level: &Level, x: i32, y: i32, z: i32) -> Place {
        let mut place = Place::default();
        let dx = self.wind.dir_x();
        let dz = self.wind.dir_z();
        let middle = y as f32 + 0.5;
        place.ground = ground(level, x, y, z);
        place.roofed = roofed(level, x, y, z);
        // Upwind, along three lines a block apart: the most that what stands upwind takes from the wind here.
        let mut open = 0.0f32;
        let mut lee_distance = 0.0f32;
        let mut lee_height = 0.0f32;
        for lane in -1..=1 {
            let ox = x as f32 + 0.5 - dz * lane as f32;
            let oz = z as f32 + 0.5 + dx * lane as f32;
            // Whether the line has run under a roof all the way from here, so that no wind comes down onto it; and
            // the share of the air that comes through the blocks it has passed.
            let mut covered = place.roofed;
            let mut through = 1.0f32;
            let mut taken = 0.0f32;
            let mut distance = 0.0f32;
            let mut height = 0.0f32;
            for i in 1..=UPWIND {
                let cx = mth::floor(ox - dx * i as f32);
                let cz = mth::floor(oz - dz * i as f32);
                let hold = hold(level, cx, y, cz, dx, dz);
                if hold <= 0.0 {
                    covered = covered && roofed(level, cx, y, cz);
                    continue;
                }
                through *= 1.0 - hold;
                if covered && through < 0.01 {
                    // A wall joined to the roof over this side of it: no air comes this way.
                    taken = 1.0;
                    break;
                }
                let h = top(level, cx, y, cz, dx, dz) - middle;
                let d = i as f32 - 0.5;
                let fade = min_f((UPWIND - i + 1) as f32 / UPWIND_FADE as f32, 1.0);
                let t = (1.0 - through) * (1.0 - lee(h / d, covered)) * fade;
                if t > taken {
                    taken = t;
                    distance = d;
                    height = h;
                }
                if through < 0.01 && h / d > 2.0 {
                    // Nothing farther off shows over it.
                    break;
                }
            }
            open += (1.0 - taken) / 3.0;
            if lane == 0 {
                lee_distance = distance;
                lee_height = height;
            }
        }

        // Downwind, along the three lines: the first block in the air's way along each stops it before it and turns
        // it along its face, a third of it for each line; and under a roof, the air that gets in needs a way out.
        let mut along = 0.0f32;
        let mut up = 0.0f32;
        place.way_out = !place.roofed;
        for lane in -1..=1 {
            let ox = x as f32 + 0.5 - dz * lane as f32;
            let oz = z as f32 + 0.5 + dx * lane as f32;
            let mut lane_along = 1.0f32;
            let mut lane_up = 0.0f32;
            let mut met = false;
            let mut blocked = false;
            for i in 1..=AHEAD {
                let cx = mth::floor(ox + dx * i as f32);
                let cz = mth::floor(oz + dz * i as f32);
                let hold = hold(level, cx, y, cz, dx, dz);
                if !met && hold > 0.0 {
                    met = true;
                    let h = max_f(top(level, cx, y, cz, dx, dz) - place.ground, 0.5);
                    let reach = 0.5 + min_f(h, 6.0);
                    let g = min_f((i as f32 - 0.5) / reach, 1.0);
                    let g = 1.0 - hold * (1.0 - g * g * (3.0 - 2.0 * g));
                    let parting = max_f(-1.0, min_f(((middle - place.ground) / h - PARTING) / (1.0 - PARTING), 1.0));
                    lane_along = g;
                    lane_up = (1.0 - g) * ALONG_THE_FACE * parting;
                    if place.way_out {
                        break;
                    }
                }
                if hold >= 1.0 {
                    blocked = true;
                    break;
                }
                if !place.way_out && !roofed(level, cx, y, cz) {
                    // Out from under the roof: the air can go up and away.
                    place.way_out = true;
                    if met {
                        break;
                    }
                }
            }
            if !blocked {
                // Nothing in the way along the whole line: the air goes on through.
                place.way_out = true;
            }
            along += lane_along / 3.0;
            up += lane_up / 3.0;
        }
        if !place.way_out {
            along *= DEAD_END;
        }

        let mut eddy = 0.0f32;
        if !place.roofed
            && lee_height > 0.0
            && lee_distance <= 3.0 * lee_height
            && middle - place.ground <= min_f(1.5, lee_height)
        {
            eddy = EDDY * (1.0 - open);
        }
        place.open = open;
        place.along = open * along - eddy;
        place.up = open * up;
        place
    }

    /// For the test harness: the wind at x, y, z, and what the ground and the blocks round it do to it.
    pub fn describe(&mut self, level: &Level, x: f64, y: f64, z: f64) -> String {
        self.places.remove(&key(mth::floor_f64(x), mth::floor_f64(y), mth::floor_f64(z)));
        let free = self.wind.velocity_at(x, y, z);
        let here = self.velocity_at(level, x, y, z);
        let place = self.place(level, mth::floor_f64(x), mth::floor_f64(y), mth::floor_f64(z));
        let height = (y - place.ground as f64) as f32;
        let on_way = self.share(level, x, y, z, false);
        let up = self.share(level, x, y, z, true);
        let roof = match (place.roofed, place.way_out) {
            (true, true) => "; under a roof, with a way out downwind",
            (true, false) => "; under a roof, no way out downwind",
            _ => "",
        };
        format!(
            "wind at {x:.2} {y:.2} {z:.2}: {:.4} {:.4} {:.4} blocks a tick, against {:.4} {:.4} {:.4} in the open 2 m up; \
             on its way {on_way:.0}%, up {up:.0}%. Reaching here {:.2}, on its way {:.2}, up {:.2}; {height:.2} over the \
             ground ({:.2} of the wind 2 m up){roof}",
            here[0],
            here[1],
            here[2],
            free[0],
            free[1],
            free[2],
            place.open,
            place.along,
            place.up,
            profile(height)
        )
    }
}

/// `key`: a place packed in a long.
fn key(x: i32, y: i32, z: i32) -> i64 {
    ((x as i64) & 0x3FF_FFFF) << 38 | ((z as i64) & 0x3FF_FFFF) << 12 | (y & 0xFFF) as i64
}

/// `profile`: how strong the wind is at a height over the ground, against the wind two metres up.
fn profile(height: f32) -> f32 {
    let h = max_f(height, ROUGHNESS);
    min_f(java::strict_log(1.0 + (h / ROUGHNESS) as f64) as f32 / *PROFILE_NORM, PROFILE_MAX)
}

/// `lee`: behind something whose top rises from a place at the slope given, the share of the wind that reaches it:
/// a bell curve in the slope, a third gone at [`LEE_SLOPE`]; deep behind it only the air stirred up coming over its
/// top, and under a roof none.
fn lee(slope: f32, covered: bool) -> f32 {
    if slope <= 0.0 {
        return 1.0;
    }
    let stirred = if covered { 0.0 } else { STIRRED };
    let q = slope / LEE_SLOPE;
    stirred + (1.0 - stirred) * ((-q * q) as f64).exp() as f32
}

/// `hold`: how much of the wind going the way dx, dz the block at x, y, z holds back: the share of its square, seen
/// from the wind, that its solid shape fills; for a block the air goes through, its own share ([`porous`]).
pub fn hold(level: &Level, x: i32, y: i32, z: i32, dx: f32, dz: f32) -> f32 {
    let id = level.get_tile(x, y, z);
    let Some(tile) = (if id > 0 { blocks().get(id) } else { None }) else { return 0.0 };
    let porous = porous(tile);
    if porous >= 0.0 {
        return porous;
    }
    if tile.is_cube_shaped() && tile.material().blocks_motion() {
        return 1.0;
    }
    let Some(b) = tile.get_aabb(level, x, y, z) else { return 0.0 };
    let wx = inside(b.x0, b.x1, x);
    let wz = inside(b.z0, b.z1, z);
    let across = (dz.abs() * wx + dx.abs() * wz) / max_f(dx.abs() + dz.abs(), 1.0E-4);
    across * inside(b.y0, b.y1, y)
}

/// `porous`: for a block the wind goes through rather than round, the share of it the air does not get through:
/// leaves, a fence, construction netting half, a scaffold a fifth; -1 for the rest.
fn porous(tile: &dyn Block) -> f32 {
    let id = tile.props().id;
    if *tile.material() == material::LEAVES || id == tile::FENCE || id == tile::NETTING {
        return 0.5;
    }
    if id == tile::SCAFFOLD { 0.2 } else { -1.0 }
}

/// `inside`: how much of the block from `at` to `at` + 1 the span from `from` to `to` fills.
fn inside(from: f64, to: f64, at: i32) -> f32 {
    max_d(0.0, min_d(to, at as f64 + 1.0) - max_d(from, at as f64)) as f32
}

/// `top`: the height of the top of what holds back the wind at x, y, z and over it, up to [`UP`] blocks.
fn top(level: &Level, x: i32, y: i32, z: i32, dx: f32, dz: f32) -> f32 {
    let mut i = 1;
    while i < UP && hold(level, x, y + i, z, dx, dz) > 0.0 {
        i += 1;
    }
    let yy = y + i - 1;
    if let Some(tile) = blocks().get(level.get_tile(x, yy, z)) {
        if porous(tile) < 0.0 && !tile.is_cube_shaped() {
            if let Some(b) = tile.get_aabb(level, x, yy, z) {
                return min_d(b.y1, yy as f64 + 1.0) as f32;
            }
        }
    }
    yy as f32 + 1.0
}

/// `roofed`: whether a block over x, y, z, within [`UP`] blocks, keeps the wind from coming down: one whose solid
/// shape spans the whole block across; not leaves or netting.
fn roofed(level: &Level, x: i32, y: i32, z: i32) -> bool {
    for i in 1..=UP {
        let id = level.get_tile(x, y + i, z);
        let Some(tile) = (if id > 0 { blocks().get(id) } else { None }) else { continue };
        if porous(tile) >= 0.0 {
            continue;
        }
        if tile.is_cube_shaped() && tile.material().blocks_motion() {
            return true;
        }
        if let Some(b) = tile.get_aabb(level, x, y + i, z) {
            if inside(b.x0, b.x1, x) > 0.9 && inside(b.z0, b.z1, z) > 0.9 {
                return true;
            }
        }
    }
    false
}

/// `ground`: the height of the ground under x, y, z, from the place's own block down: the top of the first block
/// there the air cannot go into (leaves count), or of water; [`DOWN`] blocks below if none.
fn ground(level: &Level, x: i32, y: i32, z: i32) -> f32 {
    for i in 0..=DOWN {
        let yy = y - i;
        if yy < 0 {
            break;
        }
        let m = level.get_material(x, yy, z);
        if m.is_liquid() {
            return if level.get_material(x, yy + 1, z) == m {
                yy as f32 + 1.0
            } else {
                yy as f32 + 1.0 - liquid::get_height(level.get_data(x, yy, z))
            };
        }
        let id = level.get_tile(x, yy, z);
        let Some(tile) = (if id > 0 { blocks().get(id) } else { None }) else { continue };
        if tile.is_cube_shaped() && tile.material().blocks_motion() || porous(tile) > 0.0 {
            return yy as f32 + 1.0;
        }
        if let Some(b) = tile.get_aabb(level, x, yy, z) {
            return min_d(b.y1, yy as f64 + 1.0) as f32;
        }
    }
    (y - DOWN) as f32
}
