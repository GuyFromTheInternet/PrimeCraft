//! `world.phys`: boxes, vectors and ray hits.
//!
//! b1.7.3 pooled `AABB` and `Vec3` objects per tick (`newTemp`, `resetPool`) to spare its garbage collector. Here they
//! are plain `Copy` values on the stack, so the pools, `newTemp` and `resetPool` are gone: `Aabb::new` and
//! `Vec3::new` replace both `newTemp` and `newPermanent` (but see [`Vec3::new_permanent`]).

mod aabb;
mod hit_result;
mod vec3;

pub use aabb::Aabb;
pub use hit_result::HitResult;
pub use vec3::Vec3;
