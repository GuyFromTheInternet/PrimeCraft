//! A rectangular region of a texture atlas that one block face (or other piece of geometry) is textured with (Java:
//! `texture.Icon`).
//!
//! Renderers never deal in absolute atlas coordinates. They address an icon in the same 0 to 16 "texel" space the old
//! 16x16 terrain.png tiles used, so `get_u(0.0)` is the left edge of the icon, `get_u(16.0)` its right edge and
//! `get_u(8.0)` its centre, whatever the real pixel size of the texture is (16, 32, 128, ...).

use std::sync::Arc;

pub trait Icon: Send + Sync + std::fmt::Debug {
    /// The texture's name, such as `stone`, which is also its file name under the atlas's base path.
    fn get_name(&self) -> &str;
    /// Width of the icon's image in pixels.
    fn get_width(&self) -> i32;
    /// Height of the icon's image in pixels.
    fn get_height(&self) -> i32;
    fn get_u0(&self) -> f32;
    fn get_u1(&self) -> f32;
    fn get_v0(&self) -> f32;
    fn get_v1(&self) -> f32;
    /// The U coordinate at `offset` sixteenths across the icon (0 the left edge, 16 the right).
    fn get_u(&self, offset: f64) -> f32;
    /// The V coordinate at `offset` sixteenths down the icon (0 the top edge, 16 the bottom).
    fn get_v(&self, offset: f64) -> f32;
}

/// An icon as blocks and items keep it: shared, and always showing where its texture is in the atlas as last built.
pub type IconRef = Arc<dyn Icon>;
