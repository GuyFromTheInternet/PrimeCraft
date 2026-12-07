//! `net.minecraft.Direction` and `net.minecraft.Facing`: b1.7.3's two numberings of directions.
//!
//! *Facing* numbers the six faces of a block: 0 down, 1 up, 2 north (-z), 3 south (+z), 4 west (-x), 5 east (+x).
//! Hit results, block placement and most tile code use it.
//!
//! *Direction* numbers the four horizontal directions a player or bed faces: 0 south, 1 west, 2 north, 3 east.

/// `Facing.OPPOSITE_FACING`.
pub const OPPOSITE_FACING: [i32; 6] = [1, 0, 3, 2, 5, 4];
/// `Facing.STEP_X`.
pub const STEP_X: [i32; 6] = [0, 0, 0, 0, -1, 1];
/// `Facing.STEP_Y`.
pub const STEP_Y: [i32; 6] = [-1, 1, 0, 0, 0, 0];
/// `Facing.STEP_Z`.
pub const STEP_Z: [i32; 6] = [0, 0, -1, 1, 0, 0];

/// `Direction.DIRECTION_FACING`: the facing of each direction.
pub const DIRECTION_FACING: [i32; 4] = [3, 4, 2, 5];
/// `Direction.DIRECTION_OPPOSITE`.
pub const DIRECTION_OPPOSITE: [i32; 4] = [2, 3, 0, 1];
/// `Direction.RELATIVE_DIRECTION_FACING`.
pub const RELATIVE_DIRECTION_FACING: [[i32; 6]; 4] =
    [[1, 0, 3, 2, 5, 4], [1, 0, 5, 4, 2, 3], [1, 0, 2, 3, 4, 5], [1, 0, 4, 5, 3, 2]];

/// Facing numbers by name, for code that is clearer with them. Ported code may keep the bare numbers Java used.
pub mod facing {
    pub const DOWN: i32 = 0;
    pub const UP: i32 = 1;
    pub const NORTH: i32 = 2;
    pub const SOUTH: i32 = 3;
    pub const WEST: i32 = 4;
    pub const EAST: i32 = 5;
}
