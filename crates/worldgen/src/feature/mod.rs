//! Population's features (Java: `net.minecraft.world.level.levelgen.feature`): what a level source's `postProcess`
//! places into a level after the terrain, and what a sapling grows into.
//!
//! Each is ported statement by statement, with every random draw in b1.7.3's order. A feature draws from the random
//! it is given: population's own, or the level's for a sapling ([`grow_tree`]).
//!
//! Features touch only the chunks b1.7.3's population rule had loaded: a feature placed for chunk (x, z) stays within
//! the 2 × 2 chunks from (x, z), with neighbour reads one block further. So it never reaches a chunk that is not
//! there, and reads of a missing chunk (air) never happen in practice. The Konsent's crane truck is the one exception
//! ([`crate::structure::KonsentBuilding`]).

pub mod basic_tree;
pub mod birch;
pub mod cactus;
pub mod clay;
pub mod dead_bush;
pub mod flower;
pub mod hell_fire;
pub mod hell_portal;
pub mod hell_spring;
pub mod lake;
pub mod light_gem;
pub mod monster_room;
pub mod ore;
pub mod pine;
pub mod pumpkin;
pub mod reeds;
pub mod spring;
pub mod spruce;
pub mod tallgrass;
pub mod tree;

pub use basic_tree::BasicTree;
pub use birch::BirchFeature;
pub use cactus::CactusFeature;
pub use clay::ClayFeature;
pub use dead_bush::DeadBushFeature;
pub use flower::FlowerFeature;
pub use hell_fire::HellFireFeature;
pub use hell_portal::HellPortalFeature;
pub use hell_spring::HellSpringFeature;
pub use lake::LakeFeature;
pub use light_gem::LightGemFeature;
pub use monster_room::MonsterRoomFeature;
pub use ore::OreFeature;
pub use pine::PineFeature;
pub use pumpkin::PumpkinFeature;
pub use reeds::ReedsFeature;
pub use spring::SpringFeature;
pub use spruce::SpruceFeature;
pub use tallgrass::TallgrassFeature;
pub use tree::TreeFeature;

use pc_core::JavaRandom;
use pc_world::biome::TreeKind;
use pc_world::level::Level;

/// `Feature`: something population places at a spot.
pub trait Feature {
    /// `place(level, random, x, y, z)`: tries to place the feature at or round `(x, y, z)`, drawing from `random`.
    /// Whether it placed it (the value only saplings look at).
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool;

    /// `init(v1, v2, v3)`: settings before placing. Only [`BasicTree`] has any.
    fn init(&mut self, v1: f64, v2: f64, v3: f64) {
        let _ = (v1, v2, v3);
    }
}

/// One of the five trees, made from a [`TreeKind`] (Java made the `Feature` object itself; `Biome.getTreeFeature`
/// and `Sapling.growTree` chose which).
#[derive(Clone, Debug)]
pub enum AnyTree {
    Basic(BasicTree),
    Tree(TreeFeature),
    Birch(BirchFeature),
    Pine(PineFeature),
    Spruce(SpruceFeature),
}

impl AnyTree {
    /// A new tree feature of this kind, as `new BasicTree()` and the rest made one.
    pub fn new(kind: TreeKind) -> Self {
        match kind {
            TreeKind::BasicTree => AnyTree::Basic(BasicTree::new()),
            TreeKind::Tree => AnyTree::Tree(TreeFeature),
            TreeKind::Birch => AnyTree::Birch(BirchFeature),
            TreeKind::Pine => AnyTree::Pine(PineFeature),
            TreeKind::Spruce => AnyTree::Spruce(SpruceFeature),
        }
    }
}

impl Feature for AnyTree {
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        match self {
            AnyTree::Basic(f) => f.place(level, random, x, y, z),
            AnyTree::Tree(f) => f.place(level, random, x, y, z),
            AnyTree::Birch(f) => f.place(level, random, x, y, z),
            AnyTree::Pine(f) => f.place(level, random, x, y, z),
            AnyTree::Spruce(f) => f.place(level, random, x, y, z),
        }
    }

    fn init(&mut self, v1: f64, v2: f64, v3: f64) {
        if let AnyTree::Basic(f) = self {
            f.init(v1, v2, v3);
        }
    }
}

/// The sapling hook (`pc_world::block::sapling::TreeGrower`): `feature.place(level, level.random, x, y, z)` with a
/// new feature of `kind`, as `Sapling.growTree` did after its own draws. The tree draws from `level.random`.
///
/// Java passed the level's random as the feature's: one object, read through two names. Here the random is taken out
/// of the level while the tree is placed and put back after. Nothing a tree does draws from the level's random by the
/// other name (its blocks go in with `setTileNoUpdate`, and logs, leaves and dirt draw nothing as they are placed),
/// so the draws are the same. Java's sapling never called `init`, so its big tree keeps a foliage height of 4.
///
/// The server installs it on each level: `level.tree_grower = Some(pc_worldgen::feature::grow_tree)`.
pub fn grow_tree(level: &mut Level, kind: TreeKind, x: i32, y: i32, z: i32) -> bool {
    let mut random = std::mem::replace(&mut level.random, JavaRandom::new(0));
    let placed = AnyTree::new(kind).place(level, &mut random, x, y, z);
    level.random = random;
    placed
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_world::block::sapling::TreeGrower;

    #[test]
    fn grow_tree_is_a_tree_grower() {
        let hook: TreeGrower = grow_tree;
        let _ = hook;
    }
}
