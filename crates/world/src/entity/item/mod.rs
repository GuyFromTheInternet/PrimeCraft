//! `world.entity.item`: items lying in the world, boats, minecarts, lit TNT and falling blocks.

pub mod boat;
pub mod falling_tile;
pub mod item_entity;
pub mod minecart;
pub mod primed_tnt;

pub use boat::Boat;
pub use falling_tile::FallingTile;
pub use item_entity::ItemEntity;
pub use minecart::Minecart;
pub use primed_tnt::PrimedTnt;
