//! The part of `world.level.LightColor` (PrimeCraft) that the level uses: packing sky and block light into the int
//! that blocks and the renderer pass around, and which blocks take their light from beside and above them. The rest
//! of `LightColor` (glow, corners, occlusion, averages) is the renderer's (WP14) and builds on [`pack`].

use crate::ids::block as ids;

/// `LightColor.pack(sky, block)`: sky light in bits 20-23, block light in bits 4-7.
#[inline]
pub const fn pack(sky: i32, block: i32) -> i32 {
    sky << 20 | block << 4
}

/// `FULL_BRIGHT`: full sky and block light.
pub const FULL_BRIGHT: i32 = pack(15, 15);

/// `takesNeighbourLight`: half slabs, farmland and stairs, which are not full blocks but are lit as if they were,
/// take the brightest light above and beside them.
#[inline]
pub const fn takes_neighbour_light(tile_id: i32) -> bool {
    tile_id == ids::STONE_SLAB_HALF
        || tile_id == ids::FARMLAND
        || tile_id == ids::STAIRS_WOOD
        || tile_id == ids::STAIRS_STONE
}
