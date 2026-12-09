//! How each kind of entity is drawn (Java: `net.minecraft.client.renderer.entity`), chosen by
//! [`EntityRenderDispatcher`].
//!
//! Java kept one renderer object per entity class, found by walking up the class tree, and each reached the game
//! through the dispatcher's fields and statics. Here:
//! - the dispatcher picks a renderer by [`EntityKind`](pc_world::entity::EntityKind), the class tree walked once
//!   ([`entity_render_dispatcher`]);
//! - what a renderer draws with comes in an [`EntityContext`]: the render system, the textures, the tesselator, the
//!   level, the font, the block atlas's coordinates and the camera ([`EntityCamera`], the dispatcher's fields);
//! - the mob renderers are one [`mob::MobRenderer`] whose [`mob::MobKind`] stands for the Java subclass, each
//!   subclass's overrides in a module named after it ([`creeper`], [`spider`], ...);
//! - the calls entities make to `WorldLight` are in [`world_light`] (WP16's class);
//! - models are drawn through a [`ModelBuffer`](crate::model::ModelBuffer): each part under its own matrix, as in the
//!   Java, and parts one after another under the same matrix in one draw.
//!
//! What Java fetched over HTTP (players' skins and cloaks) is left out: players wear the default skin, and no cloak or
//! ears are drawn, as the Java game drew them when the download failed.

pub mod arrow;
pub mod boat;
pub mod chicken;
pub mod cow;
pub mod creeper;
pub mod default;
pub mod entity;
pub mod entity_render_dispatcher;
pub mod falling_block;
pub mod fireball;
pub mod fishing_hook;
pub mod ghast;
pub mod giant_mob;
pub mod humanoid_mob;
pub mod item;
pub mod item_sprite;
pub mod lightning;
pub mod minecart;
pub mod mob;
pub mod painting;
pub mod pig;
pub mod player;
pub mod sheep;
pub mod slime;
pub mod spider;
pub mod squid;
pub mod tnt;
pub mod wolf;
pub mod world_light;

pub use entity_render_dispatcher::{EntityCamera, EntityOptions, EntityRenderDispatcher};

use crate::font::Font;
use crate::gpu::RenderSystem;
use crate::sky::WorldLightColor;
use crate::terrain::block_icons::BlockIcons;
use crate::terrain::block_renderer::{BlockRenderer, FallingCover, MeshSettings};
use crate::tesselator::Tesselator;
use crate::texture::Icon as _;
use crate::textures::{AtlasKind, Textures};
use pc_world::block::{Block, Icon};
use pc_world::block_entity::BlockEntity;
use pc_world::level::{Level, LevelSource};

/// What the caller draws entities with, each frame: the parts of the game Java's renderers reached through statics.
pub struct Frame<'a> {
    pub rs: &'a mut RenderSystem,
    pub textures: &'a mut Textures,
    pub t: &'a mut Tesselator,
    pub level: &'a Level,
    pub font: &'a Font,
    /// The colour of the world's light (WP16's `WorldLight.colorOf`).
    pub light: &'a dyn WorldLightColor,
    /// The light round this frame's falling blocks (the light volume, `entityRenderDispatcher.lightVolume`), if there
    /// is one. [`crate::level_renderer::LevelRenderer::render_entities`] sets its own.
    pub cover: Option<&'a dyn FallingCover>,
}

impl Frame<'_> {
    /// The same frame, for a while, with `cover` round the falling blocks.
    pub fn with_cover<'b>(&'b mut self, cover: Option<&'b dyn FallingCover>) -> Frame<'b> {
        Frame {
            rs: &mut *self.rs,
            textures: &mut *self.textures,
            t: &mut *self.t,
            level: self.level,
            font: self.font,
            light: self.light,
            cover,
        }
    }
}

/// What a renderer draws with: a [`Frame`], the block atlas's coordinates and where the camera is.
pub struct EntityContext<'a> {
    pub rs: &'a mut RenderSystem,
    pub textures: &'a mut Textures,
    pub t: &'a mut Tesselator,
    pub level: &'a Level,
    pub font: &'a Font,
    pub light: &'a dyn WorldLightColor,
    pub cover: Option<&'a dyn FallingCover>,
    pub icons: &'a BlockIcons,
    pub camera: &'a EntityCamera,
}

impl<'a> EntityContext<'a> {
    /// The context for drawing a frame's entities.
    pub fn new(frame: &'a mut Frame<'_>, icons: &'a BlockIcons, camera: &'a EntityCamera) -> Self {
        EntityContext {
            rs: &mut *frame.rs,
            textures: &mut *frame.textures,
            t: &mut *frame.t,
            level: frame.level,
            font: frame.font,
            light: frame.light,
            cover: frame.cover,
            icons,
            camera,
        }
    }

    /// The same context, borrowed again for a call that takes it.
    pub fn reborrow(&mut self) -> EntityContext<'_> {
        EntityContext {
            rs: &mut *self.rs,
            textures: &mut *self.textures,
            t: &mut *self.t,
            level: self.level,
            font: self.font,
            light: self.light,
            cover: self.cover,
            icons: self.icons,
            camera: self.camera,
        }
    }

    /// `bindTexture(resourceName)`.
    pub fn bind_texture(&mut self, name: &str) {
        let id = self.textures.load_texture(name);
        self.textures.bind(self.rs, id);
    }

    /// `bindBlockAtlas()`. An atlas that fails to stitch leaves what was bound.
    pub fn bind_block_atlas(&mut self) {
        if let Err(e) = self.textures.bind_block_atlas(self.rs) {
            tracing::warn!("cannot bind the block atlas: {e}");
        }
    }

    pub fn bind_item_atlas(&mut self) {
        if let Err(e) = self.textures.bind_item_atlas(self.rs) {
            tracing::warn!("cannot bind the item atlas: {e}");
        }
    }

    pub fn bind_particle_atlas(&mut self) {
        if let Err(e) = self.textures.bind_particle_atlas(self.rs) {
            tracing::warn!("cannot bind the particle atlas: {e}");
        }
    }

    /// `textures.bindIconAtlas(item)`: the block atlas for an item with a block's icon, else the item atlas.
    pub fn bind_icon_atlas(&mut self, has_block_icon: bool) {
        if let Err(e) = self.textures.bind_icon_atlas(self.rs, has_block_icon) {
            tracing::warn!("cannot bind an icon atlas: {e}");
        }
    }

    /// `new TileRenderer().renderTile(tile, data)`, with the settings the world is drawn with.
    pub fn render_tile(&mut self, tile: &dyn Block, data: i32) {
        render_tile(self.rs, self.t, self.level, self.icons, self.camera.options.mesh, tile, data, true);
    }
}

/// An icon's corners in an atlas, mirrored as a `FlippedIcon` was (`getU0` and the rest), and its size in pixels.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct IconRect {
    pub u0: f32,
    pub u1: f32,
    pub v0: f32,
    pub v1: f32,
    pub width: i32,
    pub height: i32,
    pub flip_u: bool,
    pub flip_v: bool,
}

impl IconRect {
    /// `getU(offset)`: `offset` sixteenths across, mirrored as `FlippedIcon.getU` mirrored it, in the sprite's own
    /// arithmetic (`AtlasSprite.getU`).
    pub fn get_u(&self, offset: f64) -> f32 {
        let (u0, u1) = if self.flip_u { (self.u1, self.u0) } else { (self.u0, self.u1) };
        let offset = if self.flip_u { 16.0 - offset } else { offset };
        u0 + ((u1 - u0) as f64 * offset / 16.0) as f32
    }

    pub fn get_v(&self, offset: f64) -> f32 {
        let (v0, v1) = if self.flip_v { (self.v1, self.v0) } else { (self.v0, self.v1) };
        let offset = if self.flip_v { 16.0 - offset } else { offset };
        v0 + ((v1 - v0) as f64 * offset / 16.0) as f32
    }
}

/// Where a texture is in an atlas as last stitched: the missing texture for a name it does not hold.
pub fn icon_rect(textures: &Textures, kind: AtlasKind, icon: Icon) -> IconRect {
    let atlas = textures.atlas(kind);
    let sprite = atlas.find_sprite(icon.name).unwrap_or_else(|| atlas.missing().clone());
    let (u0, u1) = if icon.flip_u { (sprite.get_u1(), sprite.get_u0()) } else { (sprite.get_u0(), sprite.get_u1()) };
    let (v0, v1) = if icon.flip_v { (sprite.get_v1(), sprite.get_v0()) } else { (sprite.get_v0(), sprite.get_v1()) };
    IconRect {
        u0,
        u1,
        v0,
        v1,
        width: sprite.get_width(),
        height: sprite.get_height(),
        flip_u: icon.flip_u,
        flip_v: icon.flip_v,
    }
}

/// Where an item's icon is: in the block atlas if the item has a block's icon, else in the item atlas.
pub fn item_icon_rect(textures: &Textures, icon: Icon, has_block_icon: bool) -> IconRect {
    icon_rect(textures, if has_block_icon { AtlasKind::Blocks } else { AtlasKind::Items }, icon)
}

/// `TileRenderer.renderTile(tile, data)` with the render system calls Java made round it: the block's colour (when
/// `use_color`), the move by half a block, and the draw. The block shines on the faces that do while the world's light
/// is on.
#[allow(clippy::too_many_arguments)]
pub fn render_tile(
    rs: &mut RenderSystem,
    t: &mut Tesselator,
    level: &dyn LevelSource,
    icons: &BlockIcons,
    settings: MeshSettings,
    tile: &dyn Block,
    data: i32,
    use_color: bool,
) {
    let world_light = if rs.is_world_lighting() { Some(rs.get_light()) } else { None };
    let mut renderer = BlockRenderer::new(level, icons, settings, t);
    renderer.use_color = use_color;
    let draw = renderer.render_tile(tile, data, world_light);
    if let Some([r, g, b]) = draw.color {
        rs.color(r, g, b, 1.0);
    }
    if draw.translate {
        rs.translate(-0.5, -0.5, -0.5);
    }
    if draw.begun {
        t.end(rs);
    }
    if draw.translate {
        rs.translate(0.5, 0.5, 0.5);
    }
}

/// A level with nothing in it, lit by nothing: what a block drawn with no level round it (in a menu) reads.
pub struct NoLevel;

impl LevelSource for NoLevel {
    fn get_tile(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        0
    }

    fn get_tile_entity(&self, _x: i32, _y: i32, _z: i32) -> Option<&dyn BlockEntity> {
        None
    }

    fn get_brightness_min(&self, _x: i32, _y: i32, _z: i32, _min: i32) -> f32 {
        1.0
    }

    fn get_brightness(&self, _x: i32, _y: i32, _z: i32) -> f32 {
        1.0
    }

    fn get_light_color(&self, _x: i32, _y: i32, _z: i32, _min_block: i32) -> i32 {
        0
    }

    fn get_data(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        0
    }
}
