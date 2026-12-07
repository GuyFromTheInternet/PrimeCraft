//! `world.level.tile.LeafTile`: leaves of oak, spruce and birch, drawn opaque (fast graphics) or cut out (fancy).
//!
//! Java switched every leaf block in the game between the two with `setFancy`, a static change seen by the
//! integrated server too. Here the block always answers as fast graphics, the server's view ([`Block::get_texture_data`]
//! gives the `_opaque` textures and [`Block::is_solid_render`] is `true`), and the renderer asks for the fancy forms
//! explicitly ([`LeafBlock::get_texture_fancy`], [`LeafBlock::is_solid_render_fancy`]).
//!
//! Leaf decay's scratch (`seen`, `queue`, `stamp`) and `lastConnected` are WP05's, kept by the level.

use super::transparent::transparent_should_render_face;
use super::{Block, BlockProps, Icon};
use crate::level::LevelSource;
use crate::material;
use pc_core::Aabb;

/// `LeafTile.TYPE_NAMES`.
pub const TYPE_NAMES: [&str; 3] = ["oak", "spruce", "birch"];

const FANCY: [&str; 3] = ["leaves_oak", "leaves_spruce", "leaves_birch"];
const FAST: [&str; 3] = ["leaves_oak_opaque", "leaves_spruce_opaque", "leaves_birch_opaque"];

/// `FoliageColor.getEvergreenColor()`, `getBirchColor()` and `getDefaultColor()`: fixed colours, not from the
/// colour map (which is WP14's, `pc_render::colormap`).
pub const FOLIAGE_EVERGREEN: i32 = 6396257;
pub const FOLIAGE_BIRCH: i32 = 8431445;
pub const FOLIAGE_DEFAULT: i32 = 4764952;

pub struct LeafBlock {
    props: BlockProps,
}

impl LeafBlock {
    /// `super(id, Material.leaves, false)` and ticking. `TransparentTile`'s `allowSame` is `false` while the `Tile`
    /// constructor runs, so `isSolidRender()` is `true` there: `Tile.solid[18]` is `true`.
    pub fn new(id: i32) -> Self {
        LeafBlock { props: BlockProps::new(id, &material::LEAVES, true).set_ticking(true) }
    }

    fn type_of(data: i32) -> usize {
        let type_ = (data & 3) as usize;
        if type_ >= TYPE_NAMES.len() { 0 } else { type_ }
    }

    /// `getTexture(face, data)` with fancy graphics.
    pub fn get_texture_fancy(&self, data: i32) -> Icon {
        Icon::new(FANCY[Self::type_of(data)])
    }

    /// `isSolidRender()` with fancy graphics.
    pub fn is_solid_render_fancy(&self) -> bool {
        false
    }

    /// `shouldRenderFace` with fancy graphics (`allowSame` true): faces between leaves are drawn.
    pub fn should_render_face_fancy(
        &self,
        level: &dyn LevelSource,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
        shape: &Aabb,
    ) -> bool {
        transparent_should_render_face(self, true, level, x, y, z, face, shape)
    }
}

impl Block for LeafBlock {
    block_props!();

    fn is_solid_render(&self) -> bool {
        true
    }

    fn should_render_face(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32, shape: &Aabb) -> bool {
        transparent_should_render_face(self, false, level, x, y, z, face, shape)
    }

    fn get_texture(&self, _face: i32) -> Icon {
        Icon::new(FAST[0])
    }

    fn get_texture_data(&self, _face: i32, data: i32) -> Icon {
        Icon::new(FAST[Self::type_of(data)])
    }

    fn get_color(&self, data: i32) -> i32 {
        if (data & 1) == 1 {
            FOLIAGE_EVERGREEN
        } else if (data & 2) == 2 {
            FOLIAGE_BIRCH
        } else {
            FOLIAGE_DEFAULT
        }
    }

    fn get_color_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> i32 {
        let data = level.get_data(x, y, z);
        if (data & 1) == 1 {
            return FOLIAGE_EVERGREEN;
        }
        if (data & 2) == 2 {
            return FOLIAGE_BIRCH;
        }
        level.get_foliage_color(x, z)
    }
}
