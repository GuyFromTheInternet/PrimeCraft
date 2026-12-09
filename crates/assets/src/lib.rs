//! `pc-assets`: finding and reading the game's files.
//!
//! The asset folder holds what PrimeCraft ships: WGSL shaders, language files, the night sky's data, and in
//! `resources/` the files the Java game read from its class path: textures, the font's character lists, the splashes
//! and the achievement map. `resources/` is laid out as that class path: b1.7.3's files where its jar had them
//! (`mob/pig.png`, `font/default.png`), PrimeCraft's where its `bin/` had them (`textures/blocks/stone.png`).
//!
//! A texture's name is its path in the Java game's resources, without the leading `/` and `.png`:
//! `textures/blocks/stone` for PrimeCraft's split textures, `mob/pig` or `font/default` for b1.7.3's own. A texture is
//! looked for, in order:
//! 1. in the selected texture pack, a zip in the game folder's `texturepacks/` ([`texture_pack`]), when one is set
//!    ([`Assets::set_texture_pack`]). Only the textures' lookup has it set: the font, the sky's data and the clock's
//!    and compass's faces are read from the game's own files, as the Java game read them from its class path;
//! 2. in `resources/` in the asset folder (`resources/textures/blocks/stone.png`);
//! 3. as a placeholder generated from its name ([`placeholder`]), so a missing texture never stops the game.
//!
//! The folder is found in this order: `$PRIMECRAFT_ASSETS`; `assets/` beside the executable; `assets/` in the
//! current directory or any parent; the source tree's `assets/` (for `cargo run`).

pub mod image_io;
mod placeholder;
pub mod shader_source;
pub mod texture_pack;

pub use placeholder::placeholder;

use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error("no asset folder found (set PRIMECRAFT_ASSETS, or put `assets/` beside the executable)")]
    NoRoot,
    #[error("missing asset `{0}`")]
    Missing(String),
    #[error("cannot read asset `{path}`: {source}")]
    Io { path: String, source: std::io::Error },
    #[error("cannot decode image `{path}`: {reason}")]
    Image { path: String, reason: String },
    #[error("in shader `{file}`: {reason}")]
    Shader { file: String, reason: String },
}

/// An image as 8-bit RGBA rows, top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// The asset folder, and the selected texture pack's files if set.
#[derive(Clone, Debug)]
pub struct Assets {
    root: PathBuf,
    texture_pack: Option<Arc<texture_pack::ZipFile>>,
}

impl Assets {
    /// Finds the asset folder (see the crate documentation for where it looks).
    pub fn locate() -> Result<Self, AssetError> {
        let is_root = |p: &Path| p.join("shaders").is_dir();
        if let Some(dir) = std::env::var_os("PRIMECRAFT_ASSETS").map(PathBuf::from) {
            return if is_root(&dir) { Ok(Self::at(dir)) } else { Err(AssetError::NoRoot) };
        }
        let beside_exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("assets")));
        let upward = std::env::current_dir()
            .ok()
            .into_iter()
            .flat_map(|d| d.ancestors().map(|a| a.join("assets")).collect::<Vec<_>>());
        let source_tree = Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"));
        beside_exe
            .into_iter()
            .chain(upward)
            .chain(source_tree)
            .find(|p| is_root(p))
            .map(Self::at)
            .ok_or(AssetError::NoRoot)
    }

    /// The asset folder at `root`, without searching.
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), texture_pack: None }
    }

    /// Reads textures from the selected texture pack's files first, or from the game's own alone with `None` (Java:
    /// `skins.selected.getResource`). The textures' lookup sets it from
    /// [`TexturePackRepository::selected`](texture_pack::TexturePackRepository::selected) before reading them all again.
    pub fn set_texture_pack(&mut self, files: Option<Arc<texture_pack::ZipFile>>) {
        self.texture_pack = files;
    }

    /// The selected texture pack's files, when set.
    pub fn texture_pack(&self) -> Option<&Arc<texture_pack::ZipFile>> {
        self.texture_pack.as_ref()
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The path of an asset, relative to the asset folder, with `/` separators.
    pub fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    pub fn exists(&self, relative: &str) -> bool {
        self.path(relative).is_file()
    }

    pub fn read_bytes(&self, relative: &str) -> Result<Vec<u8>, AssetError> {
        let path = self.path(relative);
        std::fs::read(&path).map_err(|source| {
            if source.kind() == std::io::ErrorKind::NotFound {
                AssetError::Missing(relative.to_owned())
            } else {
                AssetError::Io { path: relative.to_owned(), source }
            }
        })
    }

    pub fn read_text(&self, relative: &str) -> Result<String, AssetError> {
        let bytes = self.read_bytes(relative)?;
        String::from_utf8(bytes).map_err(|e| AssetError::Io {
            path: relative.to_owned(),
            source: std::io::Error::new(std::io::ErrorKind::InvalidData, e),
        })
    }

    /// A texture by name, such as `textures/blocks/stone` or `mob/pig` (see the crate documentation for the names and
    /// where they are looked for). A missing texture is a placeholder of `size` x `size` pixels.
    pub fn texture(&self, name: &str, size: u32) -> RgbaImage {
        self.find_texture(name).map(|(image, _)| image).unwrap_or_else(|| placeholder(name, size))
    }

    /// A texture by name if a file holds it, and where that file is: never a placeholder. For what is only drawn
    /// when it is there, such as an emission map.
    pub fn find_texture(&self, name: &str) -> Option<(RgbaImage, TextureOrigin)> {
        if let Some(pack) = &self.texture_pack {
            let entry = format!("{name}.png");
            match pack.read(&entry) {
                Ok(Some(bytes)) => match decode_png(name, &bytes) {
                    Ok(image) => return Some((image, TextureOrigin::Pack)),
                    // Java's textures crashed on an image ImageIO could not read; this falls back on the game's.
                    Err(e) => tracing::warn!("{e} (texture pack)"),
                },
                Ok(None) => {}
                Err(e) => tracing::warn!("cannot read {entry} from the texture pack: {e}"),
            }
        }
        let relative = resource_path(&format!("{name}.png"))?;
        match self.read_bytes(&relative).and_then(|bytes| decode_png(&relative, &bytes)) {
            Ok(image) => Some((image, TextureOrigin::Game)),
            Err(AssetError::Missing(_)) => None,
            Err(e) => {
                tracing::warn!("{e}");
                None
            }
        }
    }

    /// A file of the Java game's class path that is not a texture, such as `title/splashes.txt`, from `resources/`
    /// in the asset folder. Never from a texture pack: Java read these from its class path. `None` where it is missing.
    pub fn find_class_resource(&self, name: &str) -> Option<Vec<u8>> {
        self.read_bytes(&resource_path(name)?).ok()
    }

    /// Where the texture `name` would be read from, without reading it; `None` if it would be a placeholder.
    pub fn texture_origin(&self, name: &str) -> Option<TextureOrigin> {
        if self.texture_pack.as_ref().is_some_and(|pack| pack.contains(&format!("{name}.png"))) {
            Some(TextureOrigin::Pack)
        } else if resource_path(&format!("{name}.png")).is_some_and(|relative| self.exists(&relative)) {
            Some(TextureOrigin::Game)
        } else {
            None
        }
    }
}

/// Where a texture was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureOrigin {
    /// The game's own, from `resources/` in the asset folder, as its default texture pack has them.
    Game,
    /// The selected texture pack's, in place of the game's, as a Java texture pack's files are.
    Pack,
}

/// The path in the asset folder of the class path's file `name` (such as `mob/pig.png`), or `None` for a name that
/// would leave `resources/`.
fn resource_path(name: &str) -> Option<String> {
    if name.split('/').any(|part| part.is_empty() || part == "." || part == "..") || name.contains('\\') {
        return None;
    }
    Some(format!("resources/{name}"))
}

/// Decodes a PNG of any colour type into RGBA, with the pixels Java's `ImageIO.read` and `getRGB` give ([`image_io`]).
pub fn decode_png(name: &str, bytes: &[u8]) -> Result<RgbaImage, AssetError> {
    image_io::read_png(bytes).map_err(|reason| AssetError::Image { path: name.to_owned(), reason })
}

/// Encodes RGBA pixels as a PNG, for screenshots.
pub fn encode_png(image: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("writing to a Vec cannot fail");
        writer.write_image_data(&image.pixels).expect("pixel buffer matches the header");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source_tree() -> Assets {
        Assets::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"))
    }

    #[test]
    fn the_game_s_own_files_are_in_the_asset_folder() {
        let assets = source_tree();
        for name in ["textures/blocks/stone", "mob/pig", "font/default", "font/cyrillic", "terrain/moon"] {
            let (_, origin) = assets.find_texture(name).unwrap_or_else(|| panic!("no {name}"));
            assert_eq!(origin, TextureOrigin::Game, "{name}");
            assert_eq!(assets.texture_origin(name), Some(TextureOrigin::Game), "{name}");
        }
        assert!(assets.find_class_resource("title/splashes.txt").is_some_and(|b| !b.is_empty()));
        assert!(assets.find_texture("mob/no_such_mob").is_none());
    }

    #[test]
    fn names_never_leave_the_resources() {
        let assets = source_tree();
        assert!(assets.find_texture("../resources/mob/pig").is_none());
        assert!(assets.find_texture("mob/../mob/pig").is_none());
        assert!(assets.find_texture("/mob/pig").is_none());
        assert!(assets.find_class_resource("../shaders/include/common.wgsl").is_none());
    }
}
