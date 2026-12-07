//! Texture atlases and the icons in them (Java: `net.minecraft.client.renderer.texture`).
//!
//! Every block, item and particle texture is its own image, named by its resource path; an atlas collects the icons
//! its registrars ask for, loads their images, packs them into one texture ([`stitcher`]), makes its mipmaps
//! ([`sprite_mipmaps`]) and lays out the emission maps beside it ([`texture_atlas`]). Renderers address an icon in the
//! old 0 to 16 texel space ([`Icon`]), never in atlas pixels, so any texture can be replaced, resized or added on its
//! own. Uploading an atlas is [`crate::textures::Textures`]' work.
//!
//! The port map marks this package `redesign`: icons are shared handles ([`IconRef`]) to sprites whose places are
//! atomics, so mesh builders on other threads read them while the render thread restitches; registrars are trait
//! objects; image sources are a trait ([`texture_atlas::ResourceSource`]). The layout, the mipmaps and the emission maps
//! are the Java's, value for value, and the stitcher's placement is checked against the JVM.

pub mod atlas_sprite;
pub mod flipped_icon;
pub mod icon;
pub mod icon_register;
pub mod icon_registrar;
pub mod sprite_mipmaps;
pub mod stitcher;
pub mod texture_atlas;

pub use atlas_sprite::AtlasSprite;
pub use flipped_icon::FlippedIcon;
pub use icon::{Icon, IconRef};
pub use icon_register::IconRegister;
pub use icon_registrar::IconRegistrar;
pub use texture_atlas::{ResourceSource, TextureAtlas};
