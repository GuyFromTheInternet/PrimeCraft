//! `world.entity.projectile`: arrows, snowballs, eggs, fireballs and the fishing hook.

pub mod arrow;
pub mod fireball;
pub mod fishing_hook;
pub mod snowball;

pub use arrow::Arrow;
pub use fireball::Fireball;
pub use fishing_hook::FishingHook;
pub use snowball::{Snowball, Throwable, ThrownEgg};
