//! Something icons can be asked for by name: a texture atlas while it collects its sprites (Java:
//! `texture.IconRegister`).

use super::icon::IconRef;

pub trait IconRegister {
    /// The icon of the texture called `name`. Registering the same name twice gives the same icon, so blocks that
    /// share a texture (every planks-textured block) share one sprite in the atlas. An empty name is a bug.
    fn register_icon(&mut self, name: &str) -> IconRef;

    /// The placeholder icon of anything that has no texture of its own.
    fn get_missing_icon(&self) -> IconRef;
}
