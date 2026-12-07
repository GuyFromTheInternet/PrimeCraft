//! Path finding (Java: `net.minecraft.world.level.pathfinder`): how monsters and animals find their way, by A* over
//! blocks. [`crate::level::Level::find_path_to_entity`] and [`crate::level::Level::find_path_to_block`] are
//! `Level.findPath`.
//!
//! Work package WP07 (docs/WORK_PACKAGES.md).

pub mod binary_heap;
pub mod node;
pub mod path;
pub mod path_finder;

pub use binary_heap::BinaryHeap;
pub use node::Node;
pub use path::Path;
pub use path_finder::{PathEntity, PathRegion, find_path};
