//! `pc-assets`: finding and reading the game's files.
//!
//! The asset folder holds what PrimeCraft ships: WGSL shaders, language files, the night sky's data and PrimeCraft's
//! own textures. It never holds Mojang's textures or sounds.
//!
//! A texture's name is its path in the Java game's resources, without the leading `/` and `.png`:
//! `textures/blocks/stone` for PrimeCraft's split textures, `mob/pig` or `font/default` for b1.7.3's own. A texture is
//! looked for, in order:
//! 1. in the Java PrimeCraft itself, when `PRIMECRAFT_REFERENCE_TEXTURES` names its folder ([`reference`]). This is
//!    temporary, for comparing pictures with the Java game;
//! 2. in the player's own pack, unzipped into `pack/` in the asset folder (`pack/textures/blocks/stone.png`);
//! 3. as a placeholder generated from its name ([`placeholder`]), so the game runs complete without any.
//!
//! The folder is found in this order: `$PRIMECRAFT_ASSETS`; `assets/` beside the executable; `assets/` in the
//! current directory or any parent; the source tree's `assets/` (for `cargo run`).

mod placeholder;
pub mod reference;
pub mod shader_source;

pub use placeholder::placeholder;
pub use reference::ReferenceTextures;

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

/// The asset folder, and the reference textures if they are switched on.
#[derive(Clone, Debug)]
pub struct Assets {
    root: PathBuf,
    reference: Option<Arc<ReferenceTextures>>,
}

impl Assets {
    /// Finds the asset folder (see the crate documentation for where it looks).
    pub fn locate() -> Result<Self, AssetError> {
        let is_root = |p: &Path| p.join("shaders").is_dir();
        if let Some(dir) = std::env::var_os("PRIMECRAFT_ASSETS").map(PathBuf::from) {
            return if is_root(&dir) { Ok(Self::at(dir).with_reference_from_env()) } else { Err(AssetError::NoRoot) };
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
            .map(|root| Self::at(root).with_reference_from_env())
            .ok_or(AssetError::NoRoot)
    }

    /// The asset folder at `root`, without searching, and without reference textures.
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), reference: None }
    }

    /// Draws with the Java PrimeCraft's textures if `PRIMECRAFT_REFERENCE_TEXTURES` asks for them ([`reference`]).
    pub fn with_reference_from_env(mut self) -> Self {
        self.reference = ReferenceTextures::from_env().map(Arc::new);
        self
    }

    /// Draws with the Java PrimeCraft's textures from the Java project in `java_root` ([`reference`]).
    pub fn with_reference(mut self, textures: ReferenceTextures) -> Self {
        self.reference = Some(Arc::new(textures));
        self
    }

    /// The reference textures, when switched on.
    pub fn reference(&self) -> Option<&ReferenceTextures> {
        self.reference.as_deref()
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
        if let Some(bytes) = self.reference.as_ref().and_then(|r| r.read(name)) {
            match decode_png(name, &bytes) {
                Ok(image) => return Some((image, TextureOrigin::Reference)),
                Err(e) => tracing::warn!("{e} (reference textures)"),
            }
        }
        let relative = format!("pack/{name}.png");
        match self.read_bytes(&relative).and_then(|bytes| decode_png(&relative, &bytes)) {
            Ok(image) => Some((image, TextureOrigin::Pack)),
            Err(AssetError::Missing(_)) => None,
            Err(e) => {
                tracing::warn!("{e}");
                None
            }
        }
    }

    /// Where the texture `name` would be read from, without reading it; `None` if it would be a placeholder.
    pub fn texture_origin(&self, name: &str) -> Option<TextureOrigin> {
        if self.reference.as_ref().is_some_and(|r| r.contains(name)) {
            Some(TextureOrigin::Reference)
        } else if self.exists(&format!("pack/{name}.png")) {
            Some(TextureOrigin::Pack)
        } else {
            None
        }
    }
}

/// Where a texture was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureOrigin {
    /// The Java PrimeCraft's own ([`reference`]): the game's textures, as its default texture pack has them.
    Reference,
    /// The player's own pack, in `pack/` in the asset folder: in place of the game's, as a Java texture pack is.
    Pack,
}

/// Decodes a PNG of any colour type into RGBA.
pub fn decode_png(name: &str, bytes: &[u8]) -> Result<RgbaImage, AssetError> {
    let fail = |reason: String| AssetError::Image { path: name.to_owned(), reason };
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| fail(e.to_string()))?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| fail(e.to_string()))?;
    buf.truncate(info.buffer_size());
    let pixels = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err(fail("indexed colour left after expansion".into())),
    };
    Ok(RgbaImage { width: info.width, height: info.height, pixels })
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
