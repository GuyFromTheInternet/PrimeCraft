//! What every shader may read about the frame being drawn (Java: `gpu.FrameUniforms`): the camera, the sky's colours,
//! the fog, and the light of the sun, the sky and the torches. The game fills it in once a frame, before drawing the
//! world, and [`super::RenderSystem`] sends it to the graphics card with the frame's first draws.
//!
//! It is the uniform block `Frame` at group 0, binding 0 (`shaders/include/frame.wgsl`), a flat array of floats with
//! each value at the Java's offset: `set(FrameUniforms::SUN_DIR, ...)` reads as `uFrame.set(SUN_DIR, ...)` did. The
//! shader test checks the WGSL struct against these offsets.

use bytemuck::{Pod, Zeroable};
use glam::Mat4;

/// The frame block, as floats.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct FrameUniforms {
    pub data: [f32; FrameUniforms::FLOATS],
}

impl FrameUniforms {
    pub const VIEW_INVERSE: usize = 0;
    pub const CAMERA: usize = 16;
    pub const VIEWPORT: usize = 20;
    pub const ZENITH: usize = 24;
    pub const HORIZON: usize = 28;
    pub const GLOW: usize = 32;
    pub const HALO: usize = 36;
    pub const SUN_DIR: usize = 40;
    pub const FOG_TINT: usize = 44;
    pub const MIST: usize = 48;
    pub const SNOW: usize = 52;
    pub const CAVE: usize = 56;
    pub const HAZE: usize = 60;
    pub const SCATTER: usize = 64;
    pub const SKY_AMBIENT: usize = 68;
    pub const SUN_LIGHT: usize = 72;
    pub const LIGHT_DIR: usize = 76;
    pub const AMBIENT_FLOOR: usize = 80;
    pub const TINT: usize = 84;
    pub const VOLUME: usize = 88;
    pub const SHADOW: usize = 92;
    pub const SHADOW_INFO: usize = 108;
    pub const POLLUTION: usize = 112;
    pub const POLLUTION_GLOW: usize = 116;
    pub const WORLD_EDGE: usize = 120;
    pub const FLOATS: usize = 124;

    /// The block as the Java constructor left it: the identity view, no fog tint, the sky's light white, no sun, light
    /// from straight up, no light volume, no shadows, and the edge of the world too far off to be seen. Everything the
    /// later packages fill in is neutral: drawn with these, the world is fully lit and unfogged.
    pub fn new() -> Self {
        let mut f = Self { data: [0.0; Self::FLOATS] };
        f.set_matrix(Self::VIEW_INVERSE, &Mat4::IDENTITY);
        f.set(Self::FOG_TINT, 1.0, 1.0, 1.0, 0.0);
        f.set(Self::TINT, 1.0, 1.0, 1.0, 0.0);
        f.set(Self::SKY_AMBIENT, 1.0, 1.0, 1.0, 0.0);
        f.set(Self::SUN_LIGHT, 0.0, 0.0, 0.0, 1.0);
        f.set(Self::LIGHT_DIR, 0.0, 1.0, 0.0, 0.0);
        f.set(Self::WORLD_EDGE, 1.0e6, 2.0e6, 0.0, 0.0);
        f
    }

    pub fn set(&mut self, offset: usize, x: f32, y: f32, z: f32, w: f32) {
        self.data[offset..offset + 4].copy_from_slice(&[x, y, z, w]);
    }

    /// Sets the first three of a vec4 from an RGB array, and its fourth.
    pub fn set_rgb(&mut self, offset: usize, rgb: [f32; 3], w: f32) {
        self.set(offset, rgb[0], rgb[1], rgb[2], w);
    }

    pub fn set_matrix(&mut self, offset: usize, matrix: &Mat4) {
        self.data[offset..offset + 16].copy_from_slice(&matrix.to_cols_array());
    }

    /// The vec4 at an offset.
    pub fn get(&self, offset: usize) -> [f32; 4] {
        [self.data[offset], self.data[offset + 1], self.data[offset + 2], self.data[offset + 3]]
    }
}

impl Default for FrameUniforms {
    fn default() -> Self {
        Self::new()
    }
}

const _: () = assert!(std::mem::size_of::<FrameUniforms>() == FrameUniforms::FLOATS * 4);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_javas() {
        let f = FrameUniforms::new();
        assert_eq!(f.get(FrameUniforms::VIEW_INVERSE), [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(f.get(FrameUniforms::VIEW_INVERSE + 12), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(f.get(FrameUniforms::SUN_LIGHT), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(f.get(FrameUniforms::WORLD_EDGE), [1.0e6, 2.0e6, 0.0, 0.0]);
        assert_eq!(f.get(FrameUniforms::VOLUME), [0.0; 4]);
        assert_eq!(f.get(FrameUniforms::SHADOW_INFO), [0.0; 4]);
    }
}
