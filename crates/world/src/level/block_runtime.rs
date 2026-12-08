//! What b1.7.3's blocks kept in fields and statics and changed while playing. Blocks are shared and hold no changing
//! state here (see [`crate::block`]), so each level keeps it: blocks reach it as `level.block_runtime`.
//!
//! In Java these belonged to the block objects, shared by every level of the process (the overworld and the Nether
//! drew from the same chest random). Here each level has its own. WP05 uses them as it ports the behaviour.

use crate::block_entity::BlockEntity;
use crate::chunk::TilePosMap;
use pc_core::{JavaRandom, randoms};

/// `NotGateTile.Toggle`: when a redstone torch at a place last turned off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotGateToggle {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub when: i64,
}

/// See the module docs.
pub struct BlockRuntime {
    /// `ChestTile.random`.
    pub chest_random: JavaRandom,
    /// `DispenserTile.random`.
    pub dispenser_random: JavaRandom,
    /// `FurnaceTile.random` of the unlit and the lit furnace, in that order.
    pub furnace_randoms: [JavaRandom; 2],
    /// `FurnaceTile.noDrop`: set while a furnace swaps lit and unlit, so its contents stay.
    pub furnace_no_drop: bool,
    /// The block entity a furnace let go of while `furnace_no_drop` was set, for `setLit` to put back (Java's `setLit`
    /// held it in a local variable).
    pub furnace_kept: Option<Box<dyn BlockEntity>>,
    /// `NotGateTile.recentToggles`: torches that burn out when toggled too often.
    pub not_gate_recent_toggles: Vec<NotGateToggle>,
    /// `PistonBaseTile.moving` of the sticky and the normal piston, in that order.
    pub piston_moving: [bool; 2],
    /// `RedStoneDustTile.shouldSignal`: off while dust works out its own power.
    pub dust_should_signal: bool,
    /// `RedStoneDustTile.toUpdate`: a `HashSet<TilePos>`, in Java's order.
    pub dust_to_update: TilePosMap<()>,
    /// `SandTile.instaFall`: sand falls at once instead of as an entity (set while populating chunks).
    pub sand_insta_fall: bool,
    /// `LeafTile.lastConnected`.
    pub leaf_last_connected: bool,
}

impl Default for BlockRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockRuntime {
    /// The randoms come from `util.Randoms` with the Java salts; the furnaces' from its counter, unlit first.
    pub fn new() -> Self {
        BlockRuntime {
            chest_random: randoms::create(0x4348455354),
            dispenser_random: randoms::create(0x4449535054),
            furnace_randoms: [randoms::next(0x46), randoms::next(0x46)],
            furnace_no_drop: false,
            furnace_kept: None,
            not_gate_recent_toggles: Vec::new(),
            piston_moving: [false; 2],
            dust_should_signal: true,
            dust_to_update: TilePosMap::new(),
            sand_insta_fall: false,
            leaf_last_connected: true,
        }
    }
}
