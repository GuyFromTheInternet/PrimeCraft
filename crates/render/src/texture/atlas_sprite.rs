//! One texture stitched into a [`super::TextureAtlas`] (Java: `texture.AtlasSprite`).
//!
//! A sprite lives as long as its atlas: rebuilding the atlas (after a texture pack change, or the Anisotropic Filtering
//! option) only moves and resizes it, so anything holding it as an [`Icon`] keeps seeing the current texture. Its place
//! is kept in atomics, so mesh builders on other threads read it while the render thread rebuilds.

use super::icon::Icon;
use super::sprite_mipmaps::Strategy;
use std::sync::atomic::{AtomicI32, AtomicU8, AtomicU32, Ordering::Relaxed};

#[derive(Debug)]
pub struct AtlasSprite {
    name: String,
    x: AtomicI32,
    y: AtomicI32,
    width: AtomicI32,
    height: AtomicI32,
    u0: AtomicU32,
    u1: AtomicU32,
    v0: AtomicU32,
    v1: AtomicU32,
    /// The texels round it in the atlas that repeat its edges: 1 in an atlas without mipmaps, more in one with them.
    padding: AtomicI32,
    /// How its mipmaps are made, for an atlas with them: the same for each frame of an animated one.
    strategy: AtomicU8,
}

impl AtlasSprite {
    /// A sprite of 16 by 16 at the atlas's top left, until a stitcher places it. Atlases make their own; this is for
    /// laying out sprites with a [`super::stitcher::Stitcher`] alone.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            x: AtomicI32::new(0),
            y: AtomicI32::new(0),
            width: AtomicI32::new(16),
            height: AtomicI32::new(16),
            u0: AtomicU32::new(0.0f32.to_bits()),
            u1: AtomicU32::new(1.0f32.to_bits()),
            v0: AtomicU32::new(0.0f32.to_bits()),
            v1: AtomicU32::new(1.0f32.to_bits()),
            padding: AtomicI32::new(0),
            strategy: AtomicU8::new(Strategy::Mean as u8),
        }
    }

    /// Sets the size of the sprite's image, before it is stitched.
    pub fn set_size(&self, width: i32, height: i32) {
        self.width.store(width, Relaxed);
        self.height.store(height, Relaxed);
    }

    pub(crate) fn place(&self, x: i32, y: i32, atlas_width: i32, atlas_height: i32, padding: i32) {
        let (w, h) = (self.get_width(), self.get_height());
        self.x.store(x, Relaxed);
        self.y.store(y, Relaxed);
        self.padding.store(padding, Relaxed);
        self.u0.store((x as f32 / atlas_width as f32).to_bits(), Relaxed);
        self.u1.store(((x + w) as f32 / atlas_width as f32).to_bits(), Relaxed);
        self.v0.store((y as f32 / atlas_height as f32).to_bits(), Relaxed);
        self.v1.store(((y + h) as f32 / atlas_height as f32).to_bits(), Relaxed);
    }

    /// Left edge of the sprite in atlas pixels.
    pub fn get_x(&self) -> i32 {
        self.x.load(Relaxed)
    }

    /// Top edge of the sprite in atlas pixels.
    pub fn get_y(&self) -> i32 {
        self.y.load(Relaxed)
    }

    /// How many texels round the sprite in the atlas repeat its edges (see [`super::stitcher`]).
    pub fn get_padding(&self) -> i32 {
        self.padding.load(Relaxed)
    }

    /// How the sprite's mipmaps are made ([`super::sprite_mipmaps`]).
    pub fn get_strategy(&self) -> Strategy {
        Strategy::from_u8(self.strategy.load(Relaxed))
    }

    pub(crate) fn set_strategy(&self, strategy: Strategy) {
        self.strategy.store(strategy as u8, Relaxed);
    }
}

impl Icon for AtlasSprite {
    fn get_name(&self) -> &str {
        &self.name
    }

    fn get_width(&self) -> i32 {
        self.width.load(Relaxed)
    }

    fn get_height(&self) -> i32 {
        self.height.load(Relaxed)
    }

    fn get_u0(&self) -> f32 {
        f32::from_bits(self.u0.load(Relaxed))
    }

    fn get_u1(&self) -> f32 {
        f32::from_bits(self.u1.load(Relaxed))
    }

    fn get_v0(&self) -> f32 {
        f32::from_bits(self.v0.load(Relaxed))
    }

    fn get_v1(&self) -> f32 {
        f32::from_bits(self.v1.load(Relaxed))
    }

    fn get_u(&self, offset: f64) -> f32 {
        let (u0, u1) = (self.get_u0(), self.get_u1());
        u0 + ((u1 - u0) as f64 * offset / 16.0) as f32
    }

    fn get_v(&self, offset: f64) -> f32 {
        let (v0, v1) = (self.get_v0(), self.get_v1());
        v0 + ((v1 - v0) as f64 * offset / 16.0) as f32
    }
}

impl std::fmt::Display for AtlasSprite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "AtlasSprite{{{} @ {},{} {}x{}}}",
            self.name,
            self.get_x(),
            self.get_y(),
            self.get_width(),
            self.get_height()
        )
    }
}
