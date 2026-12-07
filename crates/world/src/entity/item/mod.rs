//! `world.entity.item`: items lying in the world, boats, minecarts, lit TNT and falling blocks.

pub mod boat;
pub mod falling_block;
pub mod item_entity;
pub mod minecart;
pub mod primed_tnt;

pub use boat::Boat;
pub use falling_block::FallingBlock;
pub use item_entity::ItemEntity;
pub use minecart::Minecart;
pub use primed_tnt::PrimedTnt;
