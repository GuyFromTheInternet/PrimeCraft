//! b1.7.3's own light, for exact runs (Java: `Level.updateLights` and `LightUpdate.update`, faithful).
//!
//! The game's light is the engine's ([`super::engine`]): it settles every place to `LightUpdate`'s rule, so it is
//! right where b1.7.3 left light stale. Exact runs compare world hashes with the Java game (WP11's acceptance, WP21's
//! A/B runs), and stale light changes what they compare: monsters spawn in the dark beside cave lava that b1.7.3 never
//! lit, crops, grass, ice and snow read light, and the light itself is saved. So a level in [`LightMode::B173`] keeps
//! b1.7.3's light, wrong places and all:
//!
//! - **The drain is b1.7.3's.** [`update_lights`] takes up to 499 boxes a call from the end of the queue, and
//!   [`light_update`] relights each one place by place, asking for the neighbours that change as b1.7.3 asked for
//!   them. The queue, its joining into the last five boxes and its 1,000,000 cap are WP08's port
//!   ([`super::light_update::LightQueue`]).
//! - **Nothing else touches light.** A chunk that comes in is not lit and not joined to its neighbours, and
//!   `recalcHeight`'s sky writes are not tracked: the engine ([`super::LightEngine`]) only holds the queue. A new chunk
//!   keeps the light b1.7.3 gave it: sky light straight down each column (`recalcHeightmap`), no block light (b1.7.3's
//!   `lightLava` is empty), and only the requests b1.7.3 kept.
//! - **Listeners hear b1.7.3's calls.** Each light value the drain sets calls `tile_changed`, as `setBrightness` did;
//!   `section_light_changed` is the engine's and is not called.
//!
//! The level picks its mode when it is made ([`LightMode::for_this_run`]); a test can pick either for each level
//! ([`crate::level::Level::set_light_mode`]).

use super::{LightLayer, LightUpdate};
use crate::block::blocks;
use crate::level::Level;
use pc_core::randoms;

/// Which light a level keeps.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum LightMode {
    /// The breadth-first engine (WP08): every place settled to the rule at each
    /// [`Level::update_lights`](crate::level::Level::update_lights), which answers false. The game's light.
    #[default]
    Engine,
    /// b1.7.3's drain (this module): the light b1.7.3 leaves, stale places included, 499 boxes a call. For exact runs.
    B173,
}

impl LightMode {
    /// The mode a new level takes: b1.7.3's light in exact runs ([`randoms::is_exact`]), the engine's otherwise.
    pub fn for_this_run() -> LightMode {
        if randoms::is_exact() { LightMode::B173 } else { LightMode::Engine }
    }
}

/// `Level.updateLights()`: relights up to 499 boxes, each taken from the end of the queue, and answers whether any are
/// left. Its callers loop on the answer where b1.7.3's did (the server, the start of a world) or call once (the client,
/// once a frame).
///
/// b1.7.3 counted down from 500 and stopped when the count reached 0 before taking a box (`--max <= 0`), so a call
/// takes 499: kept. Its guard against being called again from inside a box (`maxRecurse`, 50 deep) is kept too,
/// though nothing a box does can call back here.
pub fn update_lights(level: &mut Level) -> bool {
    if level.light_engine_mut().max_recurse >= 50 {
        return false;
    }
    level.light_engine_mut().max_recurse += 1;
    let mut max = 500;
    let left = loop {
        if level.get_pending_light_updates() == 0 {
            break false;
        }
        max -= 1;
        if max <= 0 {
            break true;
        }
        let Some(update) = level.light_engine_mut().pop_request() else { break false };
        light_update(level, update);
    };
    level.light_engine_mut().max_recurse -= 1;
    left
}

/// `LightUpdate.update`: sets each place in the box to the rule's value from its six neighbours as they are now, and
/// where a place changes, asks for its neighbours to be relit if their light is not what the change would give them.
///
/// The b1.7.3 behaviour kept here, all of which decides the light it leaves:
/// - A box over 32,768 blocks is dropped with a message. Its size is the product of its sides in Java's `int`, which
///   wraps.
/// - A column is relit only if the chunks one block round it are loaded, so the outermost loaded columns never are.
/// - The box's y range is clamped to the world the first time a column is relit, and the clamped ends then decide
///   whether the neighbours above are asked for.
/// - The places are relit in order (x, then z, then y), each reading its neighbours as they are at that moment, so a
///   place can read light set earlier in the same box.
/// - A neighbour below the world or above it reads as the place itself (`getBrightness` clamps y). So at y 0 and 127
///   a place takes at least its own light less what it takes away, and light going out there fades a step at a time.
/// - Below, west and north are always asked for; above, east and south only where the place is on, or one short of,
///   the box's far side (`x + 1 >= x1`).
pub fn light_update(level: &mut Level, mut b: LightUpdate) {
    let r = blocks();
    let xd = b.x1.wrapping_sub(b.x0).wrapping_add(1);
    let yd = b.y1.wrapping_sub(b.y0).wrapping_add(1);
    let zd = b.z1.wrapping_sub(b.z0).wrapping_add(1);
    let size = xd.wrapping_mul(yd).wrapping_mul(zd);
    if size > 32768 {
        tracing::warn!("light too large, skipping: {b:?}");
        return;
    }
    let layer = b.layer;
    for x in b.x0..=b.x1 {
        for z in b.z0..=b.z1 {
            // b1.7.3 kept the last chunk's answer for the next column in its chunk, but never set the flag that would
            // reuse it (`hasLast`), so it asked again for every column. Asking again gives the same answer.
            let ok =
                level.has_chunks_at_r(x, 0, z, 1) && level.get_chunk(x >> 4, z >> 4).is_some_and(|c| !c.is_empty());
            if !ok {
                continue;
            }
            if b.y0 < 0 {
                b.y0 = 0;
            }
            if b.y1 >= 128 {
                b.y1 = 127;
            }
            for y in b.y0..=b.y1 {
                let old = level.get_brightness_layer(layer, x, y, z);
                let tile = level.get_tile(x, y, z);
                let mut block = r.light_block[tile as usize];
                if block == 0 {
                    block = 1;
                }
                let emit = match layer {
                    LightLayer::Sky => {
                        if level.is_sky_lit(x, y, z) {
                            15
                        } else {
                            0
                        }
                    }
                    LightLayer::Block => own_emission(tile),
                };
                let target = if block >= 15 && emit == 0 {
                    0
                } else {
                    // Each neighbour by its face that looks this way: 5 is its east face, 4 its west, 1 its top, 0 its
                    // bottom, 3 its south and 2 its north.
                    let d0 = light_from(level, layer, x - 1, y, z, 5);
                    let d1 = light_from(level, layer, x + 1, y, z, 4);
                    let d2 = light_from(level, layer, x, y - 1, z, 1);
                    let d3 = light_from(level, layer, x, y + 1, z, 0);
                    let d4 = light_from(level, layer, x, y, z - 1, 3);
                    let d5 = light_from(level, layer, x, y, z + 1, 2);
                    let mut target = d0.max(d1).max(d2).max(d3).max(d4).max(d5);
                    target -= block;
                    if target < 0 {
                        target = 0;
                    }
                    if emit > target {
                        target = emit;
                    }
                    target
                };
                if old != target {
                    level.set_brightness_layer(layer, x, y, z, target);
                    let mut t = target - 1;
                    if t < 0 {
                        t = 0;
                    }
                    level.update_light_if_other_than(layer, x - 1, y, z, t);
                    level.update_light_if_other_than(layer, x, y - 1, z, t);
                    level.update_light_if_other_than(layer, x, y, z - 1, t);
                    if x + 1 >= b.x1 {
                        level.update_light_if_other_than(layer, x + 1, y, z, t);
                    }
                    if y + 1 >= b.y1 {
                        level.update_light_if_other_than(layer, x, y + 1, z, t);
                    }
                    if z + 1 >= b.z1 {
                        level.update_light_if_other_than(layer, x, y, z + 1, t);
                    }
                }
            }
        }
    }
}

/// `LightUpdate.lightFrom`: the light that comes into a place from the one at `(x, y, z)` beside it, whose face
/// towards it is `face`: the light there, or for block light at least the glow of that face if the block there gives
/// its light out of some faces only (`Tile.facedLight`).
fn light_from(level: &Level, layer: LightLayer, x: i32, y: i32, z: i32, face: i32) -> i32 {
    let mut light = level.get_brightness_layer(layer, x, y, z);
    if layer == LightLayer::Block && light < 15 {
        let tile = level.get_tile(x, y, z);
        if blocks().faced_light[tile as usize] {
            if let Some(block) = blocks().get(tile) {
                light = light.max(block.get_glow(level, x, y, z, face));
            }
        }
    }
    light
}

/// `Tile.ownEmission(id)`: a block's light from its own place; none for faced-light blocks.
fn own_emission(tile: i32) -> i32 {
    let r = blocks();
    if r.faced_light[tile as usize] { 0 } else { r.light_emission[tile as usize] }
}
