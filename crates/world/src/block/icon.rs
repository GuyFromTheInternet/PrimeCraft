//! `client.renderer.texture.Icon` as blocks and items use it: a texture by name, perhaps mirrored (`FlippedIcon`).
//!
//! Java looked each name up in the atlas while the atlas was built (`registerIcons`) and handed out the sprite.
//! Gameplay code only ever chose which texture a face shows, so here an icon is that choice: the texture's name
//! (its file under `textures/blocks/` or `textures/items/`) and whether it is mirrored. The renderer (WP14) maps
//! names to sprites when it builds its atlases.

/// A texture by name. Two icons are the same texture when their names and flips are equal.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Icon {
    /// The texture's name, such as `"stone"`; [`Icon::MISSING_NAME`] for the missing texture.
    pub name: &'static str,
    /// `FlippedIcon`'s `flipU`: mirrored left to right.
    pub flip_u: bool,
    /// `FlippedIcon`'s `flipV`: mirrored top to bottom.
    pub flip_v: bool,
}

impl Icon {
    /// The name [`Icon::MISSING`] carries. No texture file has it.
    pub const MISSING_NAME: &'static str = "<missing>";

    /// `IconRegister.getMissingIcon()`: what a block or item without a texture name is drawn with.
    pub const MISSING: Icon = Icon::new(Self::MISSING_NAME);

    pub const fn new(name: &'static str) -> Self {
        Icon { name, flip_u: false, flip_v: false }
    }

    /// `new FlippedIcon(icon, flipU, flipV)`.
    pub const fn flipped(self, flip_u: bool, flip_v: bool) -> Self {
        Icon { name: self.name, flip_u, flip_v }
    }

    pub const fn is_missing(&self) -> bool {
        self.name.len() == Self::MISSING_NAME.len() && self.name.as_bytes()[0] == b'<'
    }
}
