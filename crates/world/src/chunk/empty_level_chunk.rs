//! `world.level.chunk.EmptyLevelChunk`: what the level answers where it holds no chunk.
//!
//! b1.7.3 handed out an `EmptyLevelChunk` for chunks the client had not received (and the server for chunks it would
//! not load). Here the level simply has no chunk there, and each [`crate::level::Level`] method gives the empty
//! chunk's answer:
//!
//! - blocks, data and light read 0, the heightmap 0, `isSkyLit` false, and there are no entities or block entities;
//! - `setTile` and `setTileAndData` change nothing but answer **true**, so the level still tells its listeners and
//!   the neighbours, as b1.7.3 did; `setData` and `setBrightness` change nothing;
//! - it never needs saving.
//!
//! Where b1.7.3's server would have loaded or generated a missing chunk on the spot (`ServerChunkCache.getChunk`), the
//! chunk cache (WP11) loads it into the level before the level is asked.

/// `setTileAndData` and `setTile` on the empty chunk: true, though nothing changes.
pub const SET_TILE_RESULT: bool = true;

/// `EmptyLevelChunk.setBlocksAndData`: skips the box's blocks and its three nibble layers in `data` without reading
/// them, and returns how many bytes that is.
pub const fn set_blocks_and_data_len(x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) -> i32 {
    let xs = x1 - x0;
    let ys = y1 - y0;
    let zs = z1 - z0;
    let s = xs * ys * zs;
    s + s / 2 * 3
}
