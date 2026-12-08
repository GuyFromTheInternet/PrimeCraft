//! Where each block texture is in the block atlas, as the block renderer reads it: a texture name's corners in the
//! atlas, and the arithmetic of `AtlasSprite.getU` and `FlippedIcon` on them. Blocks name their textures
//! (`pc_world::block::Icon`); this turns a name into coordinates without touching the atlas, so meshes are built on
//! other threads from a copy taken when the atlas was last stitched. The names every block may use are
//! [`BLOCK_TEXTURES`], registered on the block atlas in Java's order.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use pc_world::block::Icon;

use crate::texture::Icon as _;
use crate::texture::{IconRegister, TextureAtlas};

/// The textures blocks draw with, in the order `Tile.registerAllIcons` registered them on the block atlas (by block
/// id, then as each block's `registerIcons` asked). The order decides where each lands in the atlas.
pub const BLOCK_TEXTURES: &[&str] = &include!("block_textures.in");

/// Registers [`BLOCK_TEXTURES`] on an atlas: the block atlas's registrar.
pub fn register_block_icons(register: &mut dyn IconRegister) {
    for name in BLOCK_TEXTURES {
        register.register_icon(name);
    }
}

/// An icon's corners in the atlas.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct IconUv {
    pub u0: f32,
    pub u1: f32,
    pub v0: f32,
    pub v1: f32,
}

impl IconUv {
    /// `AtlasSprite.getU(offset)`: `offset` sixteenths across.
    #[inline]
    pub fn get_u(&self, offset: f64) -> f32 {
        self.u0 + ((self.u1 - self.u0) as f64 * offset / 16.0) as f32
    }

    /// `AtlasSprite.getV(offset)`.
    #[inline]
    pub fn get_v(&self, offset: f64) -> f32 {
        self.v0 + ((self.v1 - self.v0) as f64 * offset / 16.0) as f32
    }
}

/// An icon ready to draw: its corners, mirrored as the block asked (`FlippedIcon`), and perhaps mirrored left to right
/// once more by the renderer itself (the bed's sides). Each mirroring takes its offset from 16 in turn, as nested
/// `FlippedIcon`s did, so the sums come out as Java's.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Tex {
    pub uv: IconUv,
    pub flip_u: bool,
    pub flip_v: bool,
    /// The renderer's own `new FlippedIcon(icon, true, false)` round the block's icon.
    pub outer_flip_u: bool,
}

impl Tex {
    #[inline]
    pub fn get_u(&self, offset: f64) -> f32 {
        let offset = if self.outer_flip_u { 16.0 - offset } else { offset };
        self.uv.get_u(if self.flip_u { 16.0 - offset } else { offset })
    }

    #[inline]
    pub fn get_v(&self, offset: f64) -> f32 {
        self.uv.get_v(if self.flip_v { 16.0 - offset } else { offset })
    }

    /// `TileRenderer.flipU(flip, icon)`.
    #[inline]
    pub fn flip_u(mut self, flip: bool) -> Self {
        if flip {
            self.outer_flip_u = true;
        }
        self
    }
}

/// FNV-1a over the name's bytes: texture names are short, and std's SipHash is several times slower for them.
#[derive(Default)]
pub struct NameHasher(u64);

impl Hasher for NameHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut h = if self.0 == 0 { 0xcbf29ce484222325 } else { self.0 };
        for &b in bytes {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
        self.0 = h;
    }
}

type NameMap<V> = HashMap<&'static str, V, BuildHasherDefault<NameHasher>>;

/// The corners of every block texture by name, and of the missing texture for any other name.
#[derive(Clone, Debug)]
pub struct BlockIcons {
    by_name: NameMap<IconUv>,
    missing: IconUv,
}

impl BlockIcons {
    /// The corners of the block textures as `atlas` was last stitched.
    pub fn from_atlas(atlas: &TextureAtlas) -> Self {
        let uv =
            |s: &crate::texture::AtlasSprite| IconUv { u0: s.get_u0(), u1: s.get_u1(), v0: s.get_v0(), v1: s.get_v1() };
        let mut by_name = NameMap::default();
        for name in BLOCK_TEXTURES.iter().chain(&crate::level_renderer::DESTROY_STAGES) {
            if let Some(sprite) = atlas.find_sprite(name) {
                by_name.insert(*name, uv(&sprite));
            }
        }
        Self { by_name, missing: uv(atlas.missing()) }
    }

    /// Made-up corners, one cell of a 32 x 32 grid for each of [`BLOCK_TEXTURES`] in order and the last cell for the
    /// missing texture: what the parity tests and the Java reference both draw with, so coordinates tell textures
    /// apart without an atlas.
    pub fn grid() -> Self {
        let cell = |i: usize| {
            let (cx, cy) = ((i % 32) as f32, (i / 32) as f32);
            IconUv { u0: cx / 32.0, u1: (cx + 1.0) / 32.0, v0: cy / 32.0, v1: (cy + 1.0) / 32.0 }
        };
        let by_name = BLOCK_TEXTURES.iter().enumerate().map(|(i, name)| (*name, cell(i))).collect();
        Self { by_name, missing: cell(32 * 32 - 1) }
    }

    /// The corners of the texture called `name`.
    #[inline]
    pub fn uv(&self, name: &str) -> IconUv {
        self.by_name.get(name).copied().unwrap_or(self.missing)
    }

    /// An icon ready to draw.
    #[inline]
    pub fn resolve(&self, icon: Icon) -> Tex {
        Tex { uv: self.uv(icon.name), flip_u: icon.flip_u, flip_v: icon.flip_v, outer_flip_u: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flips_take_offsets_from_sixteen() {
        let uv = IconUv { u0: 0.25, u1: 0.5, v0: 0.0, v1: 0.125 };
        let t = Tex { uv, flip_u: false, flip_v: true, outer_flip_u: false };
        assert_eq!(t.get_u(4.0), uv.get_u(4.0));
        assert_eq!(t.get_v(4.0), uv.get_v(12.0));
        assert_eq!(t.flip_u(true).get_u(4.0), uv.get_u(12.0));
    }

    #[test]
    fn names_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for name in BLOCK_TEXTURES {
            assert!(seen.insert(name), "{name} twice");
        }
    }
}
