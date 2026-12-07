//! What each block does to light, as `LightUpdate` reads it from `Tile`'s static arrays (`lightBlock`,
//! `ownEmission`, `facedLight` and `getGlow`), in tables the light engine can read without a level.
//!
//! The rule b1.7.3's `LightUpdate` applies at a place, and which every light value here satisfies once the engine has
//! run ([`rule_value`] for one place):
//!
//! - **emit** is the place's own light: for sky light 15 where the place is at or above its column's height
//!   (`isSkyLit`), else 0; for block light the block's [`own_emission`](LightRules::own_emission).
//! - A block that takes away 15 or more (`lightBlock`, 255 for every solid cube) and emits nothing is dark: 0.
//! - Otherwise the light is the brightest of the six neighbours, less the block's attenuation (`lightBlock`, but at
//!   least 1), never below 0, and never below emit.
//! - For block light, a neighbour whose light comes out of its glowing faces only (PrimeCraft's `facedLight`: the lit
//!   furnace and the jack-o'-lantern) counts as at least the glow of its face that looks this way.
//!
//! Every step loses at least 1, so this rule has exactly one fixed point for a given set of blocks and loaded chunks:
//! the light b1.7.3 converges to wherever it converges at all.

use crate::block::blocks;
use crate::block_entity::BlockEntity;
use crate::level::LevelSource;
use std::sync::LazyLock;

/// The six faces in `Facing` order (down, up, north, south, west, east) as offsets: face `f` of a block looks towards
/// the neighbour at `FACE_OFFSETS[f]`.
pub const FACE_OFFSETS: [(i32, i32, i32); 6] = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)];

/// The face opposite `f`: the face of a neighbour that looks back.
#[inline]
pub const fn opposite(face: usize) -> usize {
    face ^ 1
}

/// Per-block light tables, built once from the block registry.
pub struct LightRules {
    /// What light loses going into the block: `lightBlock`, at least 1, at most 15.
    pub attenuation: [u8; 256],
    /// `lightBlock >= 15`: the block is dark unless it emits.
    pub opaque: [bool; 256],
    /// `Tile.ownEmission`: the block light a block gives off in its own place; none for faced-light blocks.
    pub own_emission: [u8; 256],
    /// `Tile.facedLight`: the block's light comes out of some of its faces only.
    pub faced: [bool; 256],
    /// For faced-light blocks, `getGlow` by data and face; zero for every other block.
    glow: Box<[[[u8; 6]; 16]; 256]>,
}

impl LightRules {
    fn build() -> LightRules {
        let r = blocks();
        let mut rules = LightRules {
            attenuation: [1; 256],
            opaque: [false; 256],
            own_emission: [0; 256],
            faced: [false; 256],
            glow: Box::new([[[0; 6]; 16]; 256]),
        };
        for id in 0..256 {
            let light_block = r.light_block[id];
            rules.attenuation[id] = light_block.clamp(1, 15) as u8;
            rules.opaque[id] = light_block >= 15;
            rules.faced[id] = r.faced_light[id];
            rules.own_emission[id] = if r.faced_light[id] { 0 } else { r.light_emission[id].clamp(0, 15) as u8 };
            if r.faced_light[id] {
                if let Some(block) = r.get(id as i32) {
                    for data in 0..16 {
                        let one = OneBlock { tile: id as i32, data };
                        for face in 0..6 {
                            rules.glow[id][data as usize][face] =
                                block.get_glow(&one, 0, 0, 0, face as i32).clamp(0, 15) as u8;
                        }
                    }
                }
            }
        }
        rules
    }

    /// `getGlow` of a faced-light block with this data, through `face`: 0 for any other block.
    #[inline]
    pub fn glow(&self, tile: i32, data: i32, face: usize) -> i32 {
        self.glow[tile as usize & 255][data as usize & 15][face] as i32
    }

    /// Whether a block is dark whatever its neighbours: it takes away 15 or more and emits nothing of its own.
    #[inline]
    pub fn dark_block(&self, tile: i32) -> bool {
        let t = tile as usize & 255;
        self.opaque[t] && self.own_emission[t] == 0
    }
}

static RULES: LazyLock<LightRules> = LazyLock::new(LightRules::build);

/// The light tables, built on first use.
#[inline]
pub fn rules() -> &'static LightRules {
    &RULES
}

/// A level holding one block at the origin, to ask a block its glow by data.
struct OneBlock {
    tile: i32,
    data: i32,
}

impl LevelSource for OneBlock {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        if (x, y, z) == (0, 0, 0) { self.tile } else { 0 }
    }

    fn get_tile_entity(&self, _x: i32, _y: i32, _z: i32) -> Option<&dyn BlockEntity> {
        None
    }

    fn get_brightness_min(&self, _x: i32, _y: i32, _z: i32, _min: i32) -> f32 {
        1.0
    }

    fn get_brightness(&self, _x: i32, _y: i32, _z: i32) -> f32 {
        1.0
    }

    fn get_light_color(&self, _x: i32, _y: i32, _z: i32, _min_block: i32) -> i32 {
        0
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        if (x, y, z) == (0, 0, 0) { self.data } else { 0 }
    }
}

/// What [`rule_value`] reads: blocks, data, light and heights by world position. Places in chunks that are not loaded
/// read as air with no light, as `Level` reads them; `y` is always 0-127.
pub trait LightView {
    /// Whether the chunk holding `(x, z)` is loaded.
    fn loaded(&self, x: i32, z: i32) -> bool;
    fn tile(&self, x: i32, y: i32, z: i32) -> i32;
    fn data(&self, x: i32, y: i32, z: i32) -> i32;
    /// The stored light, 0 where no chunk is loaded.
    fn light(&self, sky: bool, x: i32, y: i32, z: i32) -> i32;
    /// `isSkyLit`: at or above the column's height.
    fn sky_lit(&self, x: i32, y: i32, z: i32) -> bool;
}

/// LightUpdate's rule at `(x, y, z)` (see the module docs): the light b1.7.3 would set there given its neighbours.
/// Neighbours above and below the world are left out; Java read the place itself there, which never changes the
/// answer.
pub fn rule_value(view: &impl LightView, sky: bool, x: i32, y: i32, z: i32) -> i32 {
    let r = rules();
    let tile = view.tile(x, y, z) as usize & 255;
    let emit = if sky { if view.sky_lit(x, y, z) { 15 } else { 0 } } else { r.own_emission[tile] as i32 };
    if r.opaque[tile] && emit == 0 {
        return 0;
    }
    let mut target = 0;
    for (face, &(dx, dy, dz)) in FACE_OFFSETS.iter().enumerate() {
        let (nx, ny, nz) = (x + dx, y + dy, z + dz);
        if !(0..128).contains(&ny) || !view.loaded(nx, nz) {
            continue;
        }
        let mut light = view.light(sky, nx, ny, nz);
        if !sky && light < 15 {
            let t = view.tile(nx, ny, nz);
            if r.faced[t as usize & 255] {
                light = light.max(r.glow(t, view.data(nx, ny, nz), opposite(face)));
            }
        }
        target = target.max(light);
    }
    (target - r.attenuation[tile] as i32).max(0).max(emit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::block as ids;

    #[test]
    fn tables_follow_the_registry() {
        let r = rules();
        assert_eq!(r.attenuation[0], 1);
        assert_eq!(r.attenuation[ids::GLASS as usize], 1);
        assert_eq!(r.attenuation[ids::LEAVES as usize], 1);
        assert_eq!(r.attenuation[ids::WATER as usize], 3);
        assert_eq!(r.attenuation[ids::ICE as usize], 3);
        assert_eq!(r.attenuation[ids::ROCK as usize], 15);
        assert!(r.opaque[ids::ROCK as usize] && !r.opaque[ids::WATER as usize]);
        assert_eq!(r.own_emission[ids::TORCH as usize], 14);
        assert_eq!(r.own_emission[ids::LIGHT_GEM as usize], 15);
        assert!(r.faced[ids::FURNACE_LIT as usize] && r.faced[ids::LIT_PUMPKIN as usize]);
        assert_eq!(r.own_emission[ids::FURNACE_LIT as usize], 0);
        assert!(!r.dark_block(ids::LIGHT_GEM) && r.dark_block(ids::ROCK));
    }

    #[test]
    fn faced_blocks_glow_from_their_fronts_only() {
        let r = rules();
        // A furnace's front is the face its data names; a lantern's carved face follows its data round.
        for data in 2..6 {
            for face in 0..6 {
                let expect = if face == data as usize { 13 } else { 0 };
                assert_eq!(r.glow(ids::FURNACE_LIT, data, face), expect, "furnace data {data} face {face}");
            }
        }
        let lantern_front = [3, 4, 2, 5];
        for data in 0..4 {
            for face in 0..6 {
                let expect = if face == lantern_front[data as usize] { 15 } else { 0 };
                assert_eq!(r.glow(ids::LIT_PUMPKIN, data, face), expect, "lantern data {data} face {face}");
            }
        }
        assert_eq!(r.glow(ids::FURNACE, 3, 3), 0);
        assert_eq!(r.glow(ids::TORCH, 0, 1), 0);
    }
}
