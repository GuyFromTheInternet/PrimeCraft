//! Builds one texture out of many image files (Java: `texture.TextureAtlas`).
//!
//! Every texture is its own image under the atlas's base path, such as [`BLOCKS`], [`ITEMS`] or [`PARTICLES`]
//! (`textures/blocks/stone`). Blocks, items and particles ask for their textures by name through
//! [`IconRegister::register_icon`]; when the atlas is built it loads each requested image, packs them into one and
//! tells every icon where it ended up. Rendering binds a single texture per chunk, yet no code depends on where a
//! texture sits, and any texture can be replaced, resized or added on its own.
//!
//! A texture can have an emission map beside it, named with [`EMISSION_SUFFIX`] (`glowstone_e` for `glowstone`),
//! saying which of its pixels shine by themselves when the block they are on gives off light: the light inside a
//! jack-o'-lantern's cuts but not its rind, a torch's flame but not its stick. A pixel's emission is its alpha times its
//! brightest channel. A texture without a map shines all over wherever it shines at all. The atlas lays the maps out
//! like the textures, in [`TextureAtlas::get_emission_levels`].
//!
//! With mipmaps (for the Anisotropic Filtering option), every sprite has its own copies and room round it in which its
//! edges are repeated ([`super::sprite_mipmaps`], [`super::stitcher`]).
//!
//! This is the CPU side, loading and layout. Uploading is [`crate::textures::Textures`]' work. Pixels are ARGB ints,
//! row by row from the top, as the Java's `BufferedImage.getRGB` gave them.
//!
//! Names here have no leading `/` and no `.png`, as `pc-assets` names textures; the Java's were
//! `/textures/blocks/stone.png`. Where the Java drew its magenta and black square for a texture missing from the
//! texture pack, [`AssetSource`] gives `pc-assets`' generated placeholder, since every texture is missing without
//! the reference textures (CLAUDE.md rule 1); a source that has nothing still gets the square.

use super::atlas_sprite::AtlasSprite;
use super::icon::{Icon, IconRef};
use super::icon_register::IconRegister;
use super::icon_registrar::IconRegistrar;
use super::sprite_mipmaps::{self, Strategy};
use super::stitcher::{Stitcher, StitcherError};
use pc_assets::{Assets, RgbaImage, TextureOrigin};
use pc_core::java::ushr;
use std::collections::HashMap;
use std::sync::Arc;

pub const BLOCKS: &str = "textures/blocks/";
pub const ITEMS: &str = "textures/items/";
pub const PARTICLES: &str = "textures/particle/";
/// What a texture's emission map is called: the texture's name followed by this.
pub const EMISSION_SUFFIX: &str = "_e";
const MISSING: &str = "missingno";

/// Where an atlas reads its images from, normally the selected texture pack. Paths are texture names, such as
/// `textures/blocks/stone`.
pub trait ResourceSource {
    /// The image at `path`, or `None` if there is none.
    fn texture(&self, path: &str) -> Option<RgbaImage>;

    /// The image at `path` only if a file holds it: never a stand-in, for what is drawn only where it is there (an
    /// emission map).
    fn optional(&self, path: &str) -> Option<RgbaImage> {
        self.texture(path)
    }

    /// Whether the file at `path` is the source's own, in place of the game's that it otherwise falls back on.
    fn replaces(&self, _path: &str) -> bool {
        false
    }
}

/// The game's textures through `pc-assets`: the reference textures when switched on, then the player's pack, then a
/// generated placeholder. The pack's files are its own, in place of the game's.
pub struct AssetSource<'a>(pub &'a Assets);

impl ResourceSource for AssetSource<'_> {
    fn texture(&self, path: &str) -> Option<RgbaImage> {
        Some(self.0.texture(path, 16))
    }

    fn optional(&self, path: &str) -> Option<RgbaImage> {
        self.0.find_texture(path).map(|(image, _)| image)
    }

    fn replaces(&self, path: &str) -> bool {
        self.0.texture_origin(path) == Some(TextureOrigin::Pack)
    }
}

/// The pixels of an image as ARGB ints, as `BufferedImage.getRGB` gives them.
pub fn argb_of(image: &RgbaImage) -> Vec<i32> {
    image
        .pixels
        .chunks_exact(4)
        .map(|p| (p[3] as i32) << 24 | (p[0] as i32) << 16 | (p[1] as i32) << 8 | p[2] as i32)
        .collect()
}

type ReloadListener = Box<dyn FnMut() + Send>;

pub struct TextureAtlas {
    base_path: String,
    /// In the order they were first registered, as the Java's LinkedHashMap kept them.
    sprites: Vec<Arc<AtlasSprite>>,
    by_name: HashMap<String, usize>,
    missing: Arc<AtlasSprite>,
    registrars: Vec<Box<dyn IconRegistrar>>,
    reload_listeners: Vec<ReloadListener>,
    width: i32,
    height: i32,
    /// The atlas and its copies, each half the size of the one before: ARGB, row by row from the top.
    levels: Option<Vec<Vec<i32>>>,
    emission_levels: Option<Vec<Vec<u8>>>,
}

impl std::fmt::Debug for TextureAtlas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextureAtlas")
            .field("base_path", &self.base_path)
            .field("sprites", &self.sprites.len())
            .field("width", &self.width)
            .field("height", &self.height)
            .field("mip_levels", &self.get_mip_levels())
            .finish()
    }
}

impl TextureAtlas {
    pub fn new(base_path: &str) -> Self {
        Self {
            base_path: base_path.to_owned(),
            sprites: Vec::new(),
            by_name: HashMap::new(),
            missing: Arc::new(AtlasSprite::new(MISSING)),
            registrars: Vec::new(),
            reload_listeners: Vec::new(),
            width: 0,
            height: 0,
            levels: None,
            emission_levels: None,
        }
    }

    pub fn base_path(&self) -> &str {
        &self.base_path
    }

    /// Adds something that registers icons; it is asked again every time the atlas is rebuilt.
    pub fn add_registrar(&mut self, registrar: impl IconRegistrar + 'static) {
        self.registrars.push(Box::new(registrar));
    }

    /// Runs `listener` after each rebuild, once icons have their new coordinates.
    pub fn add_reload_listener(&mut self, listener: impl FnMut() + Send + 'static) {
        self.reload_listeners.push(Box::new(listener));
    }

    /// The registered sprite called `name`, or the missing one if nothing registered that name.
    pub fn get_icon(&self, name: &str) -> IconRef {
        self.sprite(name)
    }

    /// As [`TextureAtlas::get_icon`], as the sprite itself.
    pub fn sprite(&self, name: &str) -> Arc<AtlasSprite> {
        match self.by_name.get(name) {
            Some(&i) => self.sprites[i].clone(),
            None => self.missing.clone(),
        }
    }

    /// The registered sprite called `name`, if something registered it.
    pub fn find_sprite(&self, name: &str) -> Option<Arc<AtlasSprite>> {
        self.by_name.get(name).map(|&i| self.sprites[i].clone())
    }

    /// The missing texture's sprite.
    pub fn missing(&self) -> &Arc<AtlasSprite> {
        &self.missing
    }

    /// Every registered sprite, in the order they were first registered.
    pub fn sprites(&self) -> &[Arc<AtlasSprite>] {
        &self.sprites
    }

    pub fn get_width(&self) -> i32 {
        self.width
    }

    pub fn get_height(&self) -> i32 {
        self.height
    }

    /// How many smaller copies of itself the atlas has (0 for none).
    pub fn get_mip_levels(&self) -> i32 {
        self.levels.as_ref().map_or(0, |l| l.len() as i32 - 1)
    }

    /// The last stitched atlas and its smaller copies, each half the size of the one before (the first the atlas
    /// itself, width by height): ARGB, row by row from the top.
    pub fn get_levels(&self) -> Option<&[Vec<i32>]> {
        self.levels.as_deref()
    }

    /// How strongly each pixel of the last stitched atlas shines by itself, 0 to 255, laid out and copied like
    /// [`TextureAtlas::get_levels`]; or `None` if no texture in it has an emission map, so that all of it does.
    pub fn get_emission_levels(&self) -> Option<&[Vec<u8>]> {
        self.emission_levels.as_deref()
    }

    /// The sprite whose place in the last stitched atlas holds the point u, v of it (0 to 1 across and down it); or
    /// `None` if no sprite's place does.
    pub fn sprite_at(&self, u: f32, v: f32) -> Option<Arc<AtlasSprite>> {
        let px = (u * self.width as f32).floor() as i32;
        let py = (v * self.height as f32).floor() as i32;
        if holds(&self.missing, px, py) {
            return Some(self.missing.clone());
        }
        self.sprites.iter().find(|s| holds(s, px, py)).cloned()
    }

    /// How opaque a sprite of this atlas is, 0 to 255, at so many sixteenths across and down it, in the atlas as last
    /// stitched; 255 if it has not been.
    pub fn alpha_at(&self, sprite: &AtlasSprite, s: f64, t: f64) -> i32 {
        match &self.levels {
            None => 255,
            Some(levels) => ushr(levels[0][self.pixel_of(sprite, s, t)], 24),
        }
    }

    /// How opaque a sprite of this atlas is at its least, 0 to 255, over the stretch from s0, t0 to s1, t1 sixteenths
    /// across and down it: every texel there, in the atlas as last stitched; 255 if it has not been.
    pub fn least_alpha_in(&self, sprite: &AtlasSprite, s0: f64, t0: f64, s1: f64, t1: f64) -> i32 {
        let Some(levels) = &self.levels else { return 255 };
        let w = sprite.get_width();
        let h = sprite.get_height();
        let x0 = ((s0 / 16.0 * w as f64 + 1.0E-4).floor() as i32).max(0);
        let x1 = ((s1 / 16.0 * w as f64 - 1.0E-4).ceil() as i32).min(w);
        let y0 = ((t0 / 16.0 * h as f64 + 1.0E-4).floor() as i32).max(0);
        let y1 = ((t1 / 16.0 * h as f64 - 1.0E-4).ceil() as i32).min(h);
        let mut least = 255;
        for py in y0..y1 {
            let row = (sprite.get_y() + py) * self.width + sprite.get_x();
            for px in x0..x1 {
                least = least.min(ushr(levels[0][(row + px) as usize], 24));
            }
        }
        least
    }

    /// How strongly a sprite of this atlas shines by itself where the block it is on gives off light, 0 to 255, at so
    /// many sixteenths across and down it; 255 if no texture in the atlas has a map, as then all of every one shines.
    pub fn emission_at(&self, sprite: &AtlasSprite, s: f64, t: f64) -> i32 {
        match (&self.levels, &self.emission_levels) {
            (Some(_), Some(emission)) => emission[0][self.pixel_of(sprite, s, t)] as i32,
            _ => 255,
        }
    }

    /// The pixel of the atlas, as an index into its first level, at so many sixteenths across and down a sprite.
    fn pixel_of(&self, sprite: &AtlasSprite, s: f64, t: f64) -> usize {
        let px = ((s / 16.0 * sprite.get_width() as f64).floor() as i32).clamp(0, sprite.get_width() - 1);
        let py = ((t / 16.0 * sprite.get_height() as f64).floor() as i32).clamp(0, sprite.get_height() - 1);
        ((sprite.get_y() + py) * self.width + sprite.get_x() + px) as usize
    }

    /// Collects icons from every registrar, loads their images from `source` and lays them out, into
    /// [`TextureAtlas::get_levels`] and [`TextureAtlas::get_emission_levels`].
    ///
    /// - `max_size`: the largest texture the atlas may become in either direction;
    /// - `mip_levels`: how many smaller copies to make, 0 for none; fewer if a sprite's size does not halve that many
    ///   times;
    /// - `anisotropy_bit`: how far along a slant the atlas is read, as the power of two of the anisotropic filtering (1
    ///   for 2x, 3 for 8x), which sets how far round each sprite its edges are repeated, as 26.1 sets it.
    pub fn stitch(
        &mut self,
        source: &dyn ResourceSource,
        max_size: i32,
        mip_levels: i32,
        anisotropy_bit: i32,
    ) -> Result<(), StitcherError> {
        let registrars = std::mem::take(&mut self.registrars);
        for registrar in &registrars {
            registrar.register_icons(self);
        }
        self.registrars = registrars;

        // The missing sprite first, then every registered one, as the Java's IdentityHashMap held them; the order in
        // which they are drawn into the atlas does not matter, since their places do not overlap.
        let missing_pixels = Arc::new(create_missing_pixels());
        self.missing.set_size(16, 16);
        let mut pixels: Vec<(Arc<AtlasSprite>, Arc<Vec<i32>>)> = vec![(self.missing.clone(), missing_pixels.clone())];
        let mut emissions: Vec<(Arc<AtlasSprite>, Vec<u8>)> = Vec::new();
        for sprite in &self.sprites {
            let path = format!("{}{}", self.base_path, sprite.get_name());
            match source.texture(&path) {
                None => {
                    tracing::warn!("Missing texture: {path}");
                    sprite.set_size(16, 16);
                    pixels.push((sprite.clone(), missing_pixels.clone()));
                }
                Some(image) => {
                    let (w, h) = (image.width as i32, image.height as i32);
                    sprite.set_size(w, h);
                    pixels.push((sprite.clone(), Arc::new(argb_of(&image))));
                    if let Some(emission) = self.load_emission(source, sprite.get_name(), w, h) {
                        emissions.push((sprite.clone(), emission));
                    }
                }
            }
        }

        // As many copies as every sprite's size halves into: a 16 by 16 texture makes four, down to a single texel.
        let mut levels = mip_levels.max(0);
        for (sprite, _) in &pixels {
            levels = levels.min((sprite.get_width() | sprite.get_height()).trailing_zeros() as i32);
        }

        // Every sprite has a border of its own edge texels round it. A face's texture lookups along its edges can land
        // a hair outside its sprite (at an inside corner the rounding puts some there), and would otherwise read the
        // next sprite, or the empty atlas, whose alpha of 0 the cutout test throws away: a line of holes along the
        // corner. A texel is enough for that; mipmaps need a border still a texel wide in their smallest copy, and
        // anisotropic filtering reads further out still.
        let padding = if levels > 0 { 1 << levels << (anisotropy_bit - 1).clamp(0, 4) } else { 1 };
        let mut stitcher = Stitcher::new(max_size, padding, 1 << levels);
        stitcher.add(self.missing.clone());
        for sprite in &self.sprites {
            stitcher.add(sprite.clone());
        }
        stitcher.stitch()?;
        self.width = stitcher.get_width();
        self.height = stitcher.get_height();
        let mut atlas: Vec<Vec<i32>> =
            (0..=levels).map(|level| vec![0; ((self.width >> level) * (self.height >> level)) as usize]).collect();
        // sprite_levels reads the number of copies off the atlas, so that is set before they are made.
        self.levels = Some((0..=levels).map(|_| Vec::new()).collect());
        for (sprite, argb) in &pixels {
            sprite.set_strategy(if levels > 0 {
                sprite_mipmaps::strategy_for(sprite.get_name(), argb)
            } else {
                Strategy::Mean
            });
            let copies = self.sprite_levels(sprite, argb);
            for (level, copy) in copies.iter().enumerate() {
                blit(copy, sprite, level as i32, &mut atlas[level], self.width);
            }
        }
        self.levels = Some(atlas);

        self.emission_levels = None;
        if !emissions.is_empty() {
            // Full everywhere a texture has no map of its own.
            let mut out: Vec<Vec<u8>> = (0..=levels)
                .map(|level| vec![0xFF; ((self.width >> level) * (self.height >> level)) as usize])
                .collect();
            for (sprite, emission) in &emissions {
                let (w, h) = (sprite.get_width(), sprite.get_height());
                let copies = sprite_mipmaps::generate_emission(emission, w, h, levels);
                for (level, copy) in copies.iter().enumerate() {
                    let level = level as i32;
                    let pad = sprite.get_padding() >> level;
                    let padded;
                    let copy = if pad > 0 {
                        padded = sprite_mipmaps::pad(copy, w >> level, h >> level, pad);
                        &padded
                    } else {
                        copy
                    };
                    blit(copy, sprite, level, &mut out[level as usize], self.width);
                }
            }
            self.emission_levels = Some(out);
        }

        for listener in &mut self.reload_listeners {
            listener();
        }
        Ok(())
    }

    /// A sprite in the atlas as it is drawn at each level (one for an atlas without mipmaps), from its pixels (as many
    /// as it has, ARGB): each copy with the sprite's padding round it, the edges repeated, for drawing into the atlas
    /// and for the frames of an animated texture.
    pub fn sprite_levels(&self, sprite: &AtlasSprite, argb: &[i32]) -> Vec<Vec<i32>> {
        let levels = self.get_mip_levels();
        let (w, h) = (sprite.get_width(), sprite.get_height());
        let mut copies = if levels == 0 {
            vec![argb.to_vec()]
        } else {
            sprite_mipmaps::generate(
                argb,
                w,
                h,
                levels,
                sprite.get_strategy(),
                sprite_mipmaps::cutoff_bias(sprite.get_name()),
            )
        };
        for (level, copy) in copies.iter_mut().enumerate() {
            let level = level as i32;
            let pad = sprite.get_padding() >> level;
            if pad > 0 {
                *copy = sprite_mipmaps::pad(copy, w >> level, h >> level, pad);
            }
        }
        copies
    }

    /// The emission map of the texture `name`, w by h, as 0 to 255 per pixel, or `None` if it has none. A map belongs
    /// to the texture it was drawn for: a texture pack's own texture does not take the game's map for the texture it
    /// replaces, only a map of its own.
    fn load_emission(&self, source: &dyn ResourceSource, name: &str, w: i32, h: i32) -> Option<Vec<u8>> {
        let path = format!("{}{name}{EMISSION_SUFFIX}", self.base_path);
        if source.replaces(&format!("{}{name}", self.base_path)) && !source.replaces(&path) {
            return None;
        }
        let image = source.optional(&path)?;
        // A map of another size than its texture is stretched over it.
        let (mw, mh) = (image.width as i32, image.height as i32);
        let argb = argb_of(&image);
        let mut emission = vec![0u8; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let c = argb[(x * mw / w + y * mh / h * mw) as usize];
                let brightest = (c >> 16 & 0xFF).max((c >> 8 & 0xFF).max(c & 0xFF));
                emission[(x + y * w) as usize] = (ushr(c, 24) * brightest / 255) as u8;
            }
        }
        Some(emission)
    }
}

impl IconRegister for TextureAtlas {
    fn register_icon(&mut self, name: &str) -> IconRef {
        assert!(!name.is_empty(), "Texture name must not be empty");
        if let Some(&i) = self.by_name.get(name) {
            return self.sprites[i].clone();
        }
        let sprite = Arc::new(AtlasSprite::new(name));
        self.by_name.insert(name.to_owned(), self.sprites.len());
        self.sprites.push(sprite.clone());
        sprite
    }

    fn get_missing_icon(&self) -> IconRef {
        self.missing.clone()
    }
}

fn holds(sprite: &AtlasSprite, px: i32, py: i32) -> bool {
    px >= sprite.get_x()
        && px < sprite.get_x() + sprite.get_width()
        && py >= sprite.get_y()
        && py < sprite.get_y() + sprite.get_height()
}

/// Copies a sprite's copy at a level (see [`TextureAtlas::sprite_levels`]) into its place in that level of the atlas,
/// which is `atlas_width` wide at level 0.
fn blit<T: Copy>(copy: &[T], sprite: &AtlasSprite, level: i32, into: &mut [T], atlas_width: i32) {
    let pad = sprite.get_padding() >> level;
    let pw = (sprite.get_width() >> level) + pad * 2;
    let ph = (sprite.get_height() >> level) + pad * 2;
    let x0 = (sprite.get_x() - sprite.get_padding()) >> level;
    let y0 = (sprite.get_y() - sprite.get_padding()) >> level;
    let stride = atlas_width >> level;
    for y in 0..ph {
        let to = (x0 + (y0 + y) * stride) as usize;
        let from = (y * pw) as usize;
        into[to..to + pw as usize].copy_from_slice(&copy[from..from + pw as usize]);
    }
}

/// The 16 by 16 magenta and black squares of a texture that could not be loaded.
fn create_missing_pixels() -> Vec<i32> {
    let mut pixels = vec![0; 256];
    for y in 0..16 {
        for x in 0..16 {
            pixels[x + y * 16] = if (x < 8) ^ (y < 8) { 0xFFF800F8u32 as i32 } else { 0xFF000000u32 as i32 };
        }
    }
    pixels
}
