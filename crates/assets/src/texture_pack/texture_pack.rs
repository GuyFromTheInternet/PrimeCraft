//! A texture pack, the game's own or a zip (Java: `client.skins.TexturePack`, an abstract class with those two kinds).

use super::{DefaultTexturePack, FileTexturePack, ZipFile};
use crate::RgbaImage;
use std::sync::Arc;

/// A texture pack: what the texture pack screen lists, and what the textures are read from.
#[derive(Debug)]
pub enum TexturePack {
    Default(DefaultTexturePack),
    File(FileTexturePack),
}

impl TexturePack {
    /// What the list shows first: "Default", or the zip's file name.
    pub fn name(&self) -> &str {
        match self {
            Self::Default(p) => &p.name,
            Self::File(p) => &p.name,
        }
    }

    /// The first line of the description: `pack.txt`'s first line, cut to 34 characters; `None` where Java's was null.
    pub fn desc1(&self) -> Option<&str> {
        match self {
            Self::Default(p) => p.desc1.as_deref(),
            Self::File(p) => p.desc1.as_deref(),
        }
    }

    /// The second line of the description.
    pub fn desc2(&self) -> Option<&str> {
        match self {
            Self::Default(_) => None,
            Self::File(p) => p.desc2.as_deref(),
        }
    }

    /// A zip's identity, `name:length:lastModified`: a zip that changes is read again as a new pack.
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Default(_) => None,
            Self::File(p) => p.id.as_deref(),
        }
    }

    /// The picture the list shows beside the pack (`pack.png`); `None` draws `gui/unknown_pack` instead.
    pub fn icon(&self) -> Option<&RgbaImage> {
        match self {
            Self::Default(p) => p.icon.as_ref(),
            Self::File(p) => p.icon.as_ref(),
        }
    }

    pub fn is_default(&self) -> bool {
        matches!(self, Self::Default(_))
    }

    /// Opens the pack's files, as it becomes the selected one.
    pub fn select(&mut self) {
        if let Self::File(p) = self {
            p.select();
        }
    }

    /// Closes the pack's files.
    pub fn deselect(&mut self) {
        if let Self::File(p) = self {
            p.deselect();
        }
    }

    /// The pack is gone from the folder.
    pub fn unload(&mut self) {
        if let Self::File(p) = self {
            p.unload();
        }
    }

    /// The pack's own file at the resource path `name` (`/terrain.png`), or `None` where the game's own is read
    /// instead (Java's `getResource` then fell back on the class path).
    pub fn get_resource(&self, name: &str) -> Option<Vec<u8>> {
        match self {
            Self::Default(_) => None,
            Self::File(p) => p.get_resource(name),
        }
    }

    /// Whether the pack has a file of its own at the resource path `name`, rather than leaving it to the game's.
    pub fn replaces(&self, name: &str) -> bool {
        match self {
            Self::Default(_) => false,
            Self::File(p) => p.replaces(name),
        }
    }

    /// The pack's open files, for [`crate::Assets::set_texture_pack`]: `None` for the game's own look, and for a zip
    /// that is not selected or could not be opened.
    pub fn files(&self) -> Option<Arc<ZipFile>> {
        match self {
            Self::Default(_) => None,
            Self::File(p) => p.files(),
        }
    }
}
