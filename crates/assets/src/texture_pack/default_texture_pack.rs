//! The game's own look, first in the texture pack list (Java: `client.skins.DefaultTexturePack`).

use crate::{Assets, RgbaImage};

/// The game's own textures, as the asset lookup finds them without a pack.
#[derive(Debug)]
pub struct DefaultTexturePack {
    pub name: String,
    pub desc1: Option<String>,
    /// `pack.png` among the game's own files. Without it the list draws `gui/unknown_pack`, as Java did when the
    /// pack had no icon.
    pub icon: Option<RgbaImage>,
}

impl DefaultTexturePack {
    /// The pack's name and description are Java's. The texture pack screen shows the language's
    /// `texturePack.default.name` and `.desc` in their place, as PrimeCraft's did.
    pub fn new(assets: &Assets) -> Self {
        Self {
            name: "Default".to_owned(),
            desc1: Some("The default look of Minecraft".to_owned()),
            icon: assets.find_texture("pack").map(|(image, _)| image),
        }
    }
}
