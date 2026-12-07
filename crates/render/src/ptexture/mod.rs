//! The animated textures the game computes every tick (Java: `net.minecraft.client.renderer.ptexture`): still and
//! flowing water and lava, the two layers of fire and the portal, as b1.7.3 computes them, and the clock and compass
//! drawn over their item textures.
//!
//! Each makes a 16 by 16 RGBA frame per tick, which [`crate::textures::Textures`] copies into the atlas sprite it
//! animates. The frames are the Java's, byte for byte, for the same randoms; `tests/ptexture_parity.rs` checks them
//! against the JVM.

pub mod clock;
pub mod compass;
pub mod dynamic;
pub mod fire;
pub mod lava;
pub mod lava_side;
pub mod portal;
pub mod water;
pub mod water_side;

pub use clock::ClockTexture;
pub use compass::CompassTexture;
pub use dynamic::{AnimationContext, DynamicBase, DynamicTexture, TargetAtlas, WorldView};
pub use fire::FireTexture;
pub use lava::LavaTexture;
pub use lava_side::LavaSideTexture;
pub use portal::PortalTexture;
pub use water::WaterTexture;
pub use water_side::WaterSideTexture;
