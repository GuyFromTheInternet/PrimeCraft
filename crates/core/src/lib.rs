//! `pc-core`: what every other crate stands on.
//!
//! - [`java`]: Java's exact numeric behaviour where Rust differs ([`java::JavaRandom`], `>>>`, `Math.round`,
//!   `String.hashCode`, `StrictMath.log`). Gameplay that must match b1.7.3 bit for bit goes through here.
//! - [`randoms`]: PrimeCraft's exact-run switch: clock-seeded randomness, or seeded from what it is for reproducible
//!   test runs.
//! - [`mth`]: `util.Mth`, the game's table sine and its float helpers.
//! - [`direction`], [`pos`], [`phys`]: facing tables, block/chunk positions, `AABB`, `Vec3`, `HitResult`.
//!
//! Nothing in here knows about blocks, entities, rendering or files.

pub mod direction;
pub mod ids;
pub mod java;
mod java_digits;
mod java_math;
mod java_num;
mod java_text;
pub mod mth;
pub mod phys;
pub mod pos;
pub mod randoms;

pub use ids::EntityId;
pub use java::JavaRandom;
pub use phys::{Aabb, HitResult, Vec3};
