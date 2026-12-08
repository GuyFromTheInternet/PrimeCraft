//! The texture manager (Java: `renderer.Textures`): the block, item and particle atlases, single textures by name,
//! and the animated textures played into the atlases each tick.
//!
//! - **Atlases.** [`Textures::reload_atlases`] stitches each ([`crate::texture::TextureAtlas`]) and uploads it with
//!   its mipmaps and its emission maps. The block atlas has mipmaps with the Anisotropic Filtering option on
//!   ([`Textures::set_anisotropy`]), read smoothly and along a slant; items and particles are read texel for texel.
//! - **Single textures**, by name ([`Textures::load_texture`]): `mob/pig`, or the Java's `/mob/pig.png`. A name may
//!   start with `%clamp%` (clamped at the edges, not repeated), `%blur%` (read smoothly) or `##` (a strip: the image's
//!   16-pixel columns stacked one under another).
//! - **Animations** ([`crate::ptexture`]): [`Textures::tick`] makes each one's next frame and copies it into its
//!   sprite, tiled and scaled to the sprite's size, with the sprite's mipmaps and padding.
//!
//! Every texture comes through `pc-assets`: the reference textures when switched on, the player's pack, or a generated
//! placeholder (CLAUDE.md rule 1). Each is drawn through a [`Material`]: its texture, its emission map (full where it
//! has none) and its sampler, bound together with [`Textures::bind`].
//!
//! Left out: downloaded skins and capes (`HttpTexture`: nothing is downloaded); the `MIPMAP` switch, never on; and a
//! dynamic texture's `copyTo`, never set. A GL texture id is a [`TextureId`]. `loadPixels` hands out a copy:
//! after [`Textures::reload_all`] ask for it again, where the Java changed the array it had handed out.
//! Uploads go through the queue, which runs them before the next submitted frame's commands: tick between frames.

use crate::gpu::bindings::{Material, texture_sampler};
use crate::gpu::pipelines::RenderSystem;
use crate::ptexture::{AnimationContext, DynamicTexture, TargetAtlas};
use crate::texture::stitcher::StitcherError;
use crate::texture::texture_atlas::{self, AssetSource, TextureAtlas};
use crate::texture::{Icon, sprite_mipmaps};
use pc_assets::{Assets, RgbaImage};
use std::collections::HashMap;
use std::sync::Arc;

/// How many smaller copies of itself the block atlas has with Anisotropic Filtering on: as many as 26.1 makes.
const MIP_LEVELS: i32 = 4;
/// How many ticks [`Textures::reset_animations`] plays at once. Lava is the slowest to come to look as it does in
/// play: a hot spot rises and dies away over about 50 ticks. This is several times that.
const ANIMATION_WARMUP: i32 = 256;
/// The size of the placeholder of a single texture that has no file.
const PLACEHOLDER_SIZE: u32 = 64;

/// A texture loaded by name or from pixels: what the Java's GL texture ids were.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureId(u32);

/// The atlases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtlasKind {
    Blocks,
    Items,
    Particles,
}

/// An image's pixels as ARGB ints, row by row from the top (`loadPixels`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub width: i32,
    pub height: i32,
    pub argb: Vec<i32>,
}

/// A single texture on the graphics card.
struct Loaded {
    texture: wgpu::Texture,
    material: Material,
    /// The image it was made from, for [`Textures::get_texture`]'s, which [`Textures::reload_all`] uploads again.
    image: Option<RgbaImage>,
}

/// An atlas and what it is uploaded to, once it has been.
struct Stitched {
    atlas: TextureAtlas,
    gpu: Option<StitchedGpu>,
}

struct StitchedGpu {
    texture: wgpu::Texture,
    /// The emission maps' texture, while some texture in the atlas has one.
    _emission: Option<wgpu::Texture>,
    material: Material,
}

impl Stitched {
    fn new(base_path: &str) -> Self {
        Self { atlas: TextureAtlas::new(base_path), gpu: None }
    }
}

/// The device side: what uploading needs, apart from the textures themselves so that both can be borrowed at once.
struct Uploader {
    device: wgpu::Device,
    queue: wgpu::Queue,
    material_layout: wgpu::BindGroupLayout,
    full_emission: wgpu::TextureView,
    samplers: HashMap<(bool, bool, Option<u16>), wgpu::Sampler>,
    max_size: i32,
}

pub struct Textures {
    up: Uploader,
    assets: Assets,
    anisotropy: i32,
    anaglyph3d: bool,
    block_atlas: Stitched,
    item_atlas: Stitched,
    particle_atlas: Stitched,
    id_map: HashMap<String, TextureId>,
    loaded: Vec<Option<Loaded>>,
    pixels_map: HashMap<String, Arc<Pixels>>,
    dynamic_textures: Vec<Box<dyn DynamicTexture>>,
}

impl Textures {
    /// A texture manager drawing on the render system's device, reading through `assets`. The particle atlas has its
    /// sprites' registrar; blocks and items add theirs ([`Textures::atlas_mut`]).
    pub fn new(rs: &RenderSystem, assets: Assets) -> Self {
        let max_size = rs.device.limits().max_texture_dimension_2d.min(i32::MAX as u32) as i32;
        let mut particle_atlas = Stitched::new(texture_atlas::PARTICLES);
        // The particles' sprites, as the Java's constructor added them (WP18).
        particle_atlas.atlas.add_registrar(crate::particle::particle_sprites::register_icons);
        Self {
            up: Uploader {
                device: rs.device.clone(),
                queue: rs.queue.clone(),
                material_layout: rs.layouts.material.clone(),
                full_emission: rs.full_emission().clone(),
                samplers: HashMap::new(),
                max_size,
            },
            assets,
            anisotropy: 0,
            anaglyph3d: false,
            block_atlas: Stitched::new(texture_atlas::BLOCKS),
            item_atlas: Stitched::new(texture_atlas::ITEMS),
            particle_atlas,
            id_map: HashMap::new(),
            loaded: Vec::new(),
            pixels_map: HashMap::new(),
            dynamic_textures: Vec::new(),
        }
    }

    /// The Anisotropic Filtering option: 0 for off, else the power of two of it (1 for 2x, 3 for 8x). It takes hold
    /// when the block atlas is next built ([`Textures::reload_block_atlas`]).
    pub fn set_anisotropy(&mut self, anisotropy: i32) {
        self.anisotropy = anisotropy;
    }

    /// The 3D Anaglyph option. It takes hold as textures are next uploaded ([`Textures::reload_all`]).
    pub fn set_anaglyph(&mut self, anaglyph3d: bool) {
        self.anaglyph3d = anaglyph3d;
    }

    pub fn assets(&self) -> &Assets {
        &self.assets
    }

    /// The lookup the textures are read through, to set the selected texture pack on before
    /// [`Textures::reload_all`] (WP19b).
    pub fn assets_mut(&mut self) -> &mut Assets {
        &mut self.assets
    }

    fn stitched(&self, kind: AtlasKind) -> &Stitched {
        match kind {
            AtlasKind::Blocks => &self.block_atlas,
            AtlasKind::Items => &self.item_atlas,
            AtlasKind::Particles => &self.particle_atlas,
        }
    }

    fn stitched_mut(&mut self, kind: AtlasKind) -> &mut Stitched {
        match kind {
            AtlasKind::Blocks => &mut self.block_atlas,
            AtlasKind::Items => &mut self.item_atlas,
            AtlasKind::Particles => &mut self.particle_atlas,
        }
    }

    /// An atlas, for its icons.
    pub fn atlas(&self, kind: AtlasKind) -> &TextureAtlas {
        &self.stitched(kind).atlas
    }

    /// An atlas, to add registrars and reload listeners to.
    pub fn atlas_mut(&mut self, kind: AtlasKind) -> &mut TextureAtlas {
        &mut self.stitched_mut(kind).atlas
    }

    /// The atlas all block textures are stitched into.
    pub fn get_block_atlas(&self) -> &TextureAtlas {
        &self.block_atlas.atlas
    }

    /// The atlas the item textures (other than block items', which are block textures) are stitched into.
    pub fn get_item_atlas(&self) -> &TextureAtlas {
        &self.item_atlas.atlas
    }

    /// The atlas the particle sprites are stitched into.
    pub fn get_particle_atlas(&self) -> &TextureAtlas {
        &self.particle_atlas.atlas
    }

    /// Binds an atlas, building it first if it has not been; geometry textured with its icons is drawn with it bound.
    pub fn bind_atlas(&mut self, rs: &mut RenderSystem, kind: AtlasKind) -> Result<(), StitcherError> {
        let material = self.atlas_material(kind)?.clone();
        rs.bind_texture(&material);
        Ok(())
    }

    /// The material an atlas is drawn with, building it first if it has not been.
    pub fn atlas_material(&mut self, kind: AtlasKind) -> Result<&Material, StitcherError> {
        if self.stitched(kind).gpu.is_none() {
            self.stitch(kind)?;
        }
        Ok(&self.stitched(kind).gpu.as_ref().expect("stitched above").material)
    }

    pub fn bind_block_atlas(&mut self, rs: &mut RenderSystem) -> Result<(), StitcherError> {
        self.bind_atlas(rs, AtlasKind::Blocks)
    }

    pub fn bind_item_atlas(&mut self, rs: &mut RenderSystem) -> Result<(), StitcherError> {
        self.bind_atlas(rs, AtlasKind::Items)
    }

    pub fn bind_particle_atlas(&mut self, rs: &mut RenderSystem) -> Result<(), StitcherError> {
        self.bind_atlas(rs, AtlasKind::Particles)
    }

    /// Binds the atlas an item's icons are in: the block atlas for an item with a block's icon (`bindIconAtlas`).
    pub fn bind_icon_atlas(&mut self, rs: &mut RenderSystem, has_block_icon: bool) -> Result<(), StitcherError> {
        self.bind_atlas(rs, if has_block_icon { AtlasKind::Blocks } else { AtlasKind::Items })
    }

    /// (Re)builds every atlas and uploads it. Every texture is read from its own file, so a texture pack only needs
    /// the textures it changes.
    pub fn reload_atlases(&mut self) -> Result<(), StitcherError> {
        self.stitch(AtlasKind::Blocks)?;
        self.stitch(AtlasKind::Items)?;
        self.stitch(AtlasKind::Particles)
    }

    /// Rebuilds the block atlas for the Anisotropic Filtering option as it is now set, if it has been built.
    pub fn reload_block_atlas(&mut self) -> Result<(), StitcherError> {
        if self.block_atlas.gpu.is_some() {
            self.stitch(AtlasKind::Blocks)?;
        }
        Ok(())
    }

    /// The alpha test the world's cut-out blocks (leaves, flowers, torches) are drawn with: as they always were, read
    /// texel for texel; at a half when the block atlas is read smoothly, as 26.1 draws them.
    pub fn block_cutout(&self) -> f32 {
        if self.block_atlas.atlas.get_mip_levels() > 0 { sprite_mipmaps::CUTOUT } else { 0.1 }
    }

    fn stitch(&mut self, kind: AtlasKind) -> Result<(), StitcherError> {
        // The block atlas has mipmaps with the Anisotropic Filtering option on, to be read smoothly at a distance and
        // along a slant (see core.wgsl); items and particles are always drawn texel for texel.
        let anisotropy = if kind == AtlasKind::Blocks { self.anisotropy } else { 0 };
        let anaglyph = self.anaglyph3d;
        let source = AssetSource(&self.assets);
        let stitched = match kind {
            AtlasKind::Blocks => &mut self.block_atlas,
            AtlasKind::Items => &mut self.item_atlas,
            AtlasKind::Particles => &mut self.particle_atlas,
        };
        let mips = if anisotropy > 0 { MIP_LEVELS } else { 0 };
        stitched.atlas.stitch(&source, self.up.max_size, mips, anisotropy)?;
        let atlas = &stitched.atlas;
        let levels = atlas.get_levels().expect("just stitched");
        let (w, h) = (atlas.get_width() as u32, atlas.get_height() as u32);
        let label = atlas.base_path();
        let texture = self.up.texture(label, w, h, levels.len() as u32, wgpu::TextureFormat::Rgba8Unorm);
        for (level, argb) in levels.iter().enumerate() {
            let bytes = rgba(argb, anaglyph);
            self.up.write(&texture, level as u32, 0, 0, w >> level, h >> level, &bytes, 4);
        }
        let aniso = (levels.len() > 1).then(|| 1u16 << anisotropy.clamp(0, 4));
        let emission = atlas.get_emission_levels().map(|emission| {
            let texture = self.up.texture(label, w, h, emission.len() as u32, wgpu::TextureFormat::R8Unorm);
            for (level, values) in emission.iter().enumerate() {
                self.up.write(&texture, level as u32, 0, 0, w >> level, h >> level, values, 1);
            }
            texture
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let emission_view = emission.as_ref().map(|t| t.create_view(&wgpu::TextureViewDescriptor::default()));
        let sampler = self.up.sampler(false, false, aniso);
        let material = Material::new(
            &self.up.device,
            &self.up.material_layout,
            label,
            &view,
            emission_view.as_ref().unwrap_or(&self.up.full_emission),
            &sampler,
            levels.len() as u32,
        );
        stitched.gpu = Some(StitchedGpu { texture, _emission: emission, material });
        Ok(())
    }

    /// The pixels of the image `name` (see the module documentation for names), read once and kept.
    pub fn load_pixels(&mut self, name: &str) -> Arc<Pixels> {
        self.load_pixels_sized(name, PLACEHOLDER_SIZE)
    }

    /// The same, with a placeholder of `size` x `size` where the image has no file: for images that must be a size
    /// of their own, such as the 256 x 256 colour maps. The first size asked for an image is the one kept.
    pub fn load_pixels_sized(&mut self, name: &str, size: u32) -> Arc<Pixels> {
        if let Some(pixels) = self.pixels_map.get(name) {
            return pixels.clone();
        }
        let (image, _, _) = self.read_sized(name, size);
        let pixels = Arc::new(Pixels {
            width: image.width as i32,
            height: image.height as i32,
            argb: texture_atlas::argb_of(&image),
        });
        self.pixels_map.insert(name.to_owned(), pixels.clone());
        pixels
    }

    /// The texture `name` (see the module documentation for names), uploaded once and kept.
    pub fn load_texture(&mut self, name: &str) -> TextureId {
        if let Some(&id) = self.id_map.get(name) {
            return id;
        }
        let (image, blur, clamp) = self.read(name);
        let loaded = self.upload(name, &image, blur, clamp, None);
        let id = self.add(loaded);
        self.id_map.insert(name.to_owned(), id);
        id
    }

    /// A texture made from an image, kept so that [`Textures::reload_all`] can upload it again (`getTexture`).
    pub fn get_texture(&mut self, image: RgbaImage) -> TextureId {
        let loaded = self.upload("image", &image, false, false, Some(image.clone()));
        self.add(loaded)
    }

    /// Puts new pixels, ARGB, into the top left of a texture, w by h (`loadTexture(int[], int, int, int)`, as the map
    /// item draws itself).
    pub fn update_texture(&mut self, id: TextureId, argb: &[i32], w: u32, h: u32) {
        if let Some(Some(loaded)) = self.loaded.get(id.0 as usize) {
            let bytes = rgba(&argb[..(w * h) as usize], self.anaglyph3d);
            self.up.write(&loaded.texture, 0, 0, 0, w, h, &bytes, 4);
        }
    }

    /// Lets a texture go.
    pub fn release_texture(&mut self, id: TextureId) {
        if let Some(slot) = self.loaded.get_mut(id.0 as usize) {
            *slot = None;
        }
        self.id_map.retain(|_, v| *v != id);
    }

    /// Binds a texture for drawing.
    pub fn bind(&self, rs: &mut RenderSystem, id: TextureId) {
        if let Some(material) = self.material(id) {
            rs.bind_texture(material);
        }
    }

    /// The material a texture is drawn with, while it is loaded.
    pub fn material(&self, id: TextureId) -> Option<&Material> {
        self.loaded.get(id.0 as usize)?.as_ref().map(|l| &l.material)
    }

    fn add(&mut self, loaded: Loaded) -> TextureId {
        let id = TextureId(self.loaded.len() as u32);
        self.loaded.push(Some(loaded));
        id
    }

    /// The image a name stands for, and whether it is read smoothly and clamped.
    fn read(&self, name: &str) -> (RgbaImage, bool, bool) {
        self.read_sized(name, PLACEHOLDER_SIZE)
    }

    fn read_sized(&self, name: &str, size: u32) -> (RgbaImage, bool, bool) {
        let (path, strip, blur, clamp) = if let Some(rest) = name.strip_prefix("##") {
            (rest, true, false, false)
        } else if let Some(rest) = name.strip_prefix("%clamp%") {
            (rest, false, false, true)
        } else if let Some(rest) = name.strip_prefix("%blur%") {
            (rest, false, true, false)
        } else {
            (name, false, false, false)
        };
        let image = self.assets.texture(normalise(path), size);
        (if strip { make_strip(&image) } else { image }, blur, clamp)
    }

    fn upload(&mut self, label: &str, image: &RgbaImage, blur: bool, clamp: bool, keep: Option<RgbaImage>) -> Loaded {
        let (w, h) = (image.width.max(1), image.height.max(1));
        let texture = self.up.texture(label, w, h, 1, wgpu::TextureFormat::Rgba8Unorm);
        self.write_image(&texture, image);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = self.up.sampler(blur, clamp, None);
        let material =
            Material::new(&self.up.device, &self.up.material_layout, label, &view, &self.up.full_emission, &sampler, 1);
        Loaded { texture, material, image: keep }
    }

    fn write_image(&self, texture: &wgpu::Texture, image: &RgbaImage) {
        if image.width == 0 || image.height == 0 {
            return;
        }
        let mut bytes = image.pixels.clone();
        if self.anaglyph3d {
            for p in bytes.chunks_exact_mut(4) {
                let (r, g, b) = crate::ptexture::dynamic::anaglyph(p[0] as i32, p[1] as i32, p[2] as i32);
                p[0] = r as u8;
                p[1] = g as u8;
                p[2] = b as u8;
            }
        }
        self.up.write(texture, 0, 0, 0, image.width, image.height, &bytes, 4);
    }

    /// Reads every texture again (after the texture pack changed) and uploads it, and rebuilds the atlases that have
    /// been built.
    pub fn reload_all(&mut self) -> Result<(), StitcherError> {
        for loaded in self.loaded.iter().flatten() {
            if let Some(image) = &loaded.image {
                self.write_image(&loaded.texture, image);
            }
        }
        let names: Vec<(String, TextureId)> = self.id_map.iter().map(|(n, &id)| (n.clone(), id)).collect();
        for (name, id) in names {
            let (image, blur, clamp) = self.read(&name);
            // A texture whose size changed with the pack gets a texture of the new size.
            let loaded = self.upload(&name, &image, blur, clamp, None);
            self.loaded[id.0 as usize] = Some(loaded);
        }
        self.pixels_map.clear();
        for kind in [AtlasKind::Blocks, AtlasKind::Items, AtlasKind::Particles] {
            if self.stitched(kind).gpu.is_some() {
                self.stitch(kind)?;
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------------------------------------ animations

    /// Adds an animated texture, and makes its first frame.
    pub fn add_dynamic_texture(&mut self, mut texture: Box<dyn DynamicTexture>) {
        texture.tick(&AnimationContext::default());
        self.dynamic_textures.push(texture);
    }

    /// Adds the game's animated textures, in the Java's order: lava, water, the portal, the compass, the clock,
    /// flowing water, flowing lava and the two layers of fire. [`Textures::reset_animations`] seeds each by its place.
    pub fn add_game_animations(&mut self) {
        use crate::ptexture::*;
        let assets = self.assets.clone();
        self.add_dynamic_texture(Box::new(LavaTexture::new()));
        self.add_dynamic_texture(Box::new(WaterTexture::new()));
        self.add_dynamic_texture(Box::new(PortalTexture::new()));
        self.add_dynamic_texture(Box::new(CompassTexture::new(&assets)));
        self.add_dynamic_texture(Box::new(ClockTexture::new(&assets)));
        self.add_dynamic_texture(Box::new(WaterSideTexture::new()));
        self.add_dynamic_texture(Box::new(LavaSideTexture::new()));
        self.add_dynamic_texture(Box::new(FireTexture::new(0)));
        self.add_dynamic_texture(Box::new(FireTexture::new(1)));
    }

    /// The animated textures, in the order they were added.
    pub fn dynamic_textures(&self) -> &[Box<dyn DynamicTexture>] {
        &self.dynamic_textures
    }

    /// Starts every animated texture over from the same state, its randoms seeded from `seed`, and plays its first
    /// [`ANIMATION_WARMUP`] ticks at once: it looks as it does in play, but draws the same frames in every run. The
    /// test harness calls this as it holds the world still.
    pub fn reset_animations(&mut self, seed: i64, context: &AnimationContext) {
        for (i, texture) in self.dynamic_textures.iter_mut().enumerate() {
            texture.base_mut().anaglyph3d = self.anaglyph3d;
            // Randoms of its own for each, so that one playing differently never changes another.
            texture.restart(seed.wrapping_add(((i + 1) as i64).wrapping_mul(0x9E37_79B9_7F4A_7C15u64 as i64)));
            for _ in 1..ANIMATION_WARMUP {
                texture.tick(context);
            }
        }
        // The last tick of each, which puts its frame into the atlas.
        self.tick(context);
    }

    /// Makes every animated texture's next frame and copies it into its sprite.
    pub fn tick(&mut self, context: &AnimationContext) {
        let mut textures = std::mem::take(&mut self.dynamic_textures);
        for texture in &mut textures {
            texture.base_mut().anaglyph3d = self.anaglyph3d;
            texture.tick(context);
            self.upload_animation(texture.as_ref());
        }
        self.dynamic_textures = textures;
    }

    /// Copies an animated 16 by 16 frame into the sprite it animates, tiled `replicate` times in each direction and
    /// scaled to the sprite's size, so animations keep working with larger textures; every copy of it, with the edges
    /// repeated round it as the atlas has them, so that the border is always the frame's own.
    fn upload_animation(&self, texture: &dyn DynamicTexture) {
        let base = texture.base();
        let stitched = match base.atlas {
            TargetAtlas::Items => &self.item_atlas,
            TargetAtlas::Blocks => &self.block_atlas,
        };
        let (Some(gpu), Some(sprite)) = (&stitched.gpu, stitched.atlas.find_sprite(texture.target())) else {
            return;
        };
        let w = sprite.get_width();
        let h = sprite.get_height();
        let cell_w = (w / base.replicate).max(1);
        let cell_h = (h / base.replicate).max(1);
        let mut argb = vec![0i32; (w * h) as usize];
        for y in 0..h {
            let sy = y % cell_h * 16 / cell_h;
            for x in 0..w {
                let sx = x % cell_w * 16 / cell_w;
                let p = &base.pixels[((sx + sy * 16) * 4) as usize..][..4];
                argb[(x + y * w) as usize] =
                    (p[3] as i32) << 24 | (p[0] as i32) << 16 | (p[1] as i32) << 8 | p[2] as i32;
            }
        }
        let copies = stitched.atlas.sprite_levels(&sprite, &argb);
        let pad = sprite.get_padding();
        for (level, copy) in copies.iter().enumerate() {
            let l = level as i32;
            let lw = (w >> l) + (pad >> l) * 2;
            let lh = (h >> l) + (pad >> l) * 2;
            // The frame's colours are mixed for the 3D Anaglyph option already.
            let bytes = rgba(copy, false);
            let x = ((sprite.get_x() - pad) >> l) as u32;
            let y = ((sprite.get_y() - pad) >> l) as u32;
            self.up.write(&gpu.texture, level as u32, x, y, lw as u32, lh as u32, &bytes, 4);
        }
    }
}

impl Uploader {
    fn texture(&self, label: &str, w: u32, h: u32, levels: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn write(&self, texture: &wgpu::Texture, level: u32, x: u32, y: u32, w: u32, h: u32, bytes: &[u8], texel: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: level,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * texel), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }

    fn sampler(&mut self, blur: bool, clamp: bool, anisotropy: Option<u16>) -> wgpu::Sampler {
        let device = &self.device;
        self.samplers
            .entry((blur, clamp, anisotropy))
            .or_insert_with(|| texture_sampler(device, blur, clamp, anisotropy))
            .clone()
    }
}

/// ARGB pixels as RGBA bytes to upload, mixed for the 3D Anaglyph option if it is on.
fn rgba(argb: &[i32], anaglyph: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(argb.len() * 4);
    for &c in argb {
        let (mut r, mut g, mut b) = (c >> 16 & 0xFF, c >> 8 & 0xFF, c & 0xFF);
        if anaglyph {
            (r, g, b) = crate::ptexture::dynamic::anaglyph(r, g, b);
        }
        out.extend_from_slice(&[r as u8, g as u8, b as u8, (c as u32 >> 24) as u8]);
    }
    out
}

/// A texture name as `pc-assets` takes it: the Java's `/mob/pig.png` is `mob/pig`.
fn normalise(name: &str) -> &str {
    let name = name.strip_prefix('/').unwrap_or(name);
    name.strip_suffix(".png").unwrap_or(name)
}

/// The image's 16-pixel columns stacked one under another (`makeStrip`).
fn make_strip(source: &RgbaImage) -> RgbaImage {
    let cols = source.width / 16;
    let (sw, sh) = (source.width as usize, source.height as usize);
    let mut pixels = vec![0u8; 16 * sh * cols as usize * 4];
    for i in 0..cols as usize {
        for y in 0..sh {
            let from = (y * sw + i * 16) * 4;
            let to = ((i * sh + y) * 16) * 4;
            pixels[to..to + 64].copy_from_slice(&source.pixels[from..from + 64]);
        }
    }
    RgbaImage { width: 16, height: source.height * cols, pixels }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_normalised() {
        assert_eq!(normalise("/mob/pig.png"), "mob/pig");
        assert_eq!(normalise("mob/pig"), "mob/pig");
    }

    #[test]
    fn a_strip_stacks_the_columns() {
        let mut pixels = Vec::new();
        for _y in 0..2 {
            for x in 0..32u8 {
                pixels.extend_from_slice(&[x, 0, 0, 255]);
            }
        }
        let strip = make_strip(&RgbaImage { width: 32, height: 2, pixels });
        assert_eq!((strip.width, strip.height), (16, 4));
        assert_eq!(strip.pixels[0], 0);
        assert_eq!(strip.pixels[2 * 16 * 4], 16);
    }

    #[test]
    fn anaglyph_mixes_colours() {
        assert_eq!(rgba(&[0x80FF0000u32 as i32], true), vec![76, 76, 76, 0x80]);
        assert_eq!(rgba(&[0x80FF0000u32 as i32], false), vec![255, 0, 0, 0x80]);
    }
}
