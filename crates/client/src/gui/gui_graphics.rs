//! What the interface draws with: the render system, the textures, the tesselator, the font and the item renderer.
//! Java's GUI classes reached them through statics (`Tesselator.instance`, `minecraft.textures`, `minecraft.font`,
//! a static `ItemRenderer`); here they come in one [`GuiGraphics`], handed to every `render`.
//!
//! The primitives are [`crate::gui::gui_component::GuiComponent`]'s (`fill`, `fillGradient`, `blitImage`, `blit`,
//! `blitIcon`), the font's (`draw`, `drawShadow`) and the item renderer's (`renderGuiItem`,
//! `renderGuiItemDecorations`), with the render system's state calls the GUI makes round them. Each is drawn on the
//! GPU when there is one ([`GuiGpu`]) and written down when a log is kept ([`GuiCall`]): tests lay screens out and
//! draw them with no GPU, and compare what they drew with what the Java game's classes drew.

use super::placeholders::GuiTextures;
use pc_render::block_entity::BlockEntityRenderDispatcher;
use pc_render::entity::item::ItemRenderer;
use pc_render::entity::{EntityRenderDispatcher, item_icon_rect};
use pc_render::font::Font;
use pc_render::gpu::RenderSystem;
use pc_render::terrain::block_icons::BlockIcons;
use pc_render::terrain::block_renderer::MeshSettings;
use pc_render::tesselator::Tesselator;
use pc_render::textures::Textures;
use pc_world::block::Icon;
use pc_world::item::ItemStack;

/// One primitive the interface drew, as the Java method was called.
#[derive(Clone, Debug, PartialEq)]
pub enum GuiCall {
    /// `fill(x0, y0, x1, y1, col)`, before its corners are put in order.
    Fill { x0: i32, y0: i32, x1: i32, y1: i32, col: i32 },
    /// `fillGradient(x0, y0, x1, y1, col1, col2)`.
    FillGradient { x0: i32, y0: i32, x1: i32, y1: i32, col1: i32, col2: i32 },
    /// `blitImage(textures, path, imageW, imageH, u, v, x, y, w, h)`, which `blitSprite` calls.
    BlitImage { path: String, image_w: i32, image_h: i32, u: i32, v: i32, x: i32, y: i32, w: i32, h: i32 },
    /// `blit(x, y, sx, sy, w, h)` from the texture bound before.
    Blit { x: i32, y: i32, sx: i32, sy: i32, w: i32, h: i32 },
    /// `bindTexture(loadTexture(path))`.
    Bind { path: String },
    /// `font.draw` (`shadow` false) or `font.drawShadow` (true).
    Text { text: String, x: i32, y: i32, color: i32, shadow: bool },
    /// `itemRenderer.renderGuiItem(font, textures, item, x, y)`.
    Item { id: i32, aux: i32, count: i32, x: i32, y: i32 },
    /// `itemRenderer.renderGuiItemDecorations(font, textures, item, x, y)`.
    ItemDecorations { id: i32, count: i32, damage: i32, x: i32, y: i32 },
    /// `RenderSystem.color(r, g, b, a)`.
    Color { r: f32, g: f32, b: f32, a: f32 },
    /// `RenderSystem.translate(x, y, z)`.
    Translate { x: f32, y: f32, z: f32 },
    /// `RenderSystem.scale(x, y, z)`.
    Scale { x: f32, y: f32, z: f32 },
}

/// The GPU's half: what the primitives draw with.
pub struct GuiGpu<'a> {
    pub rs: &'a mut RenderSystem,
    pub textures: &'a mut Textures,
    pub t: &'a mut Tesselator,
    /// The entities' renderers: the block atlas's coordinates, and the player in the inventory.
    pub entities: &'a mut EntityRenderDispatcher,
    /// The interface's item renderer (the GUI classes each had one of their own).
    pub items: &'a mut ItemRenderer,
    /// The block entities' renderers: the sign in the sign editor.
    pub block_entities: &'a mut BlockEntityRenderDispatcher,
    /// How blocks are drawn in slots.
    pub mesh: MeshSettings,
    /// The interface's textures, with placeholders of their own shape where there are no files.
    pub gui_textures: &'a mut GuiTextures,
}

impl GuiGpu<'_> {
    /// `textures.bind(textures.loadTexture(path))`, with the interface's placeholders.
    pub fn bind(&mut self, path: &str) {
        let id = self.gui_textures.load(self.textures, path);
        self.textures.bind(self.rs, id);
    }

    /// The block atlas's coordinates.
    pub fn icons(&self) -> &BlockIcons {
        self.entities.icons()
    }
}

/// See the module docs.
pub struct GuiGraphics<'a> {
    pub font: &'a Font,
    /// What draws, if anything.
    pub gpu: Option<GuiGpu<'a>>,
    /// What was drawn, if a log is kept.
    pub log: Option<&'a mut Vec<GuiCall>>,
}

impl<'a> GuiGraphics<'a> {
    /// Draws on the GPU.
    pub fn new(font: &'a Font, gpu: GuiGpu<'a>) -> Self {
        GuiGraphics { font, gpu: Some(gpu), log: None }
    }

    /// Draws nothing, and writes down every primitive in `log`.
    pub fn logging(font: &'a Font, log: &'a mut Vec<GuiCall>) -> Self {
        GuiGraphics { font, gpu: None, log: Some(log) }
    }

    fn note(&mut self, call: impl FnOnce() -> GuiCall) {
        if let Some(log) = &mut self.log {
            log.push(call());
        }
    }

    // ---- GuiComponent's primitives -----------------------------------------------------------------------------------

    /// `GuiComponent.fill`: a rectangle of one colour, 0xAARRGGBB, blended over what is there.
    pub fn fill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: i32) {
        self.note(|| GuiCall::Fill { x0, y0, x1, y1, col });
        let Some(g) = &mut self.gpu else { return };
        let (mut x0, mut y0, mut x1, mut y1) = (x0, y0, x1, y1);
        if x0 < x1 {
            std::mem::swap(&mut x0, &mut x1);
        }
        if y0 < y1 {
            std::mem::swap(&mut y0, &mut y1);
        }
        let a = (col >> 24 & 0xFF) as f32 / 255.0;
        let r = (col >> 16 & 0xFF) as f32 / 255.0;
        let gr = (col >> 8 & 0xFF) as f32 / 255.0;
        let b = (col & 0xFF) as f32 / 255.0;
        let (rs, t) = (&mut *g.rs, &mut *g.t);
        rs.enable_blend();
        rs.disable_texture();
        rs.blend_func_gl(770, 771);
        rs.color(r, gr, b, a);
        t.begin();
        t.vertex(x0 as f64, y1 as f64, 0.0);
        t.vertex(x1 as f64, y1 as f64, 0.0);
        t.vertex(x1 as f64, y0 as f64, 0.0);
        t.vertex(x0 as f64, y0 as f64, 0.0);
        t.end(rs);
        rs.enable_texture();
        rs.disable_blend();
    }

    /// `GuiComponent.fillGradient`: a rectangle shading from `col1` at the top to `col2` at the bottom.
    pub fn fill_gradient(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col1: i32, col2: i32) {
        self.note(|| GuiCall::FillGradient { x0, y0, x1, y1, col1, col2 });
        let Some(g) = &mut self.gpu else { return };
        let a1 = (col1 >> 24 & 0xFF) as f32 / 255.0;
        let r1 = (col1 >> 16 & 0xFF) as f32 / 255.0;
        let g1 = (col1 >> 8 & 0xFF) as f32 / 255.0;
        let b1 = (col1 & 0xFF) as f32 / 255.0;
        let a2 = (col2 >> 24 & 0xFF) as f32 / 255.0;
        let r2 = (col2 >> 16 & 0xFF) as f32 / 255.0;
        let g2 = (col2 >> 8 & 0xFF) as f32 / 255.0;
        let b2 = (col2 & 0xFF) as f32 / 255.0;
        let (rs, t) = (&mut *g.rs, &mut *g.t);
        rs.disable_texture();
        rs.enable_blend();
        rs.disable_alpha_test();
        rs.blend_func_gl(770, 771);
        t.begin();
        t.color_fa(r1, g1, b1, a1);
        t.vertex(x1 as f64, y0 as f64, 0.0);
        t.vertex(x0 as f64, y0 as f64, 0.0);
        t.color_fa(r2, g2, b2, a2);
        t.vertex(x0 as f64, y1 as f64, 0.0);
        t.vertex(x1 as f64, y1 as f64, 0.0);
        t.end(rs);
        rs.disable_blend();
        rs.enable_alpha_test();
        rs.enable_texture();
    }

    /// `GuiComponent.blitImage`: the part (u, v, w, h) of the image `path`, taken as `image_w` by `image_h` GUI pixels
    /// whatever its real size, at (x, y), at depth `blit_offset`.
    #[allow(clippy::too_many_arguments)]
    pub fn blit_image(
        &mut self,
        path: &str,
        image_w: i32,
        image_h: i32,
        u: i32,
        v: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        blit_offset: f32,
    ) {
        self.note(|| GuiCall::BlitImage { path: path.to_string(), image_w, image_h, u, v, x, y, w, h });
        let Some(g) = &mut self.gpu else { return };
        g.bind(path);
        let u0 = u as f32 / image_w as f32;
        let u1 = (u + w) as f32 / image_w as f32;
        let v0 = v as f32 / image_h as f32;
        let v1 = (v + h) as f32 / image_h as f32;
        quad_uv(g, x, y, w, h, blit_offset, [u0, u1, v0, v1]);
    }

    /// `textures.bind(textures.loadTexture(path))`: what [`GuiGraphics::blit`] draws from.
    pub fn bind_texture(&mut self, path: &str) {
        self.note(|| GuiCall::Bind { path: path.to_string() });
        let Some(g) = &mut self.gpu else { return };
        g.bind(path);
    }

    /// `GuiComponent.blit`: the part (sx, sy, w, h) of the bound texture, taken as 256 by 256, at (x, y).
    #[allow(clippy::too_many_arguments)]
    pub fn blit(&mut self, x: i32, y: i32, sx: i32, sy: i32, w: i32, h: i32, blit_offset: f32) {
        self.note(|| GuiCall::Blit { x, y, sx, sy, w, h });
        let Some(g) = &mut self.gpu else { return };
        let us = 0.00390625f32;
        let vs = 0.00390625f32;
        let uv = [(sx as f32) * us, (sx + w) as f32 * us, (sy as f32) * vs, (sy + h) as f32 * vs];
        quad_uv(g, x, y, w, h, blit_offset, uv);
    }

    /// `GuiComponent.blitIcon`: all of an item atlas `icon` as a `w` by `h` rectangle, the atlas bound first.
    pub fn blit_icon(&mut self, x: i32, y: i32, icon: Icon, w: i32, h: i32, blit_offset: f32) {
        let Some(g) = &mut self.gpu else { return };
        if let Err(e) = g.textures.bind_item_atlas(g.rs) {
            tracing::warn!("cannot bind the item atlas: {e}");
        }
        let rect = item_icon_rect(g.textures, icon, false);
        quad_uv(g, x, y, w, h, blit_offset, [rect.u0, rect.u1, rect.v0, rect.v1]);
    }

    /// The texture `path` over `[x0, y0, x1, y1]` at depth `z`, from `[u0, v0, u1, v1]` (repeating past 1), tinted
    /// `rgb` with `alpha`, with the lighting and fog off: the dirt backgrounds' tesselator quad.
    pub fn textured_quad(&mut self, path: &str, rect: [f64; 4], z: f64, uv: [f64; 4], rgb: i32, alpha: i32) {
        let Some(g) = &mut self.gpu else { return };
        let (rs, t) = (&mut *g.rs, &mut *g.t);
        rs.disable_lighting();
        rs.disable_fog();
        let id = g.gui_textures.load(g.textures, path);
        g.textures.bind(rs, id);
        rs.color(1.0, 1.0, 1.0, 1.0);
        let [x0, y0, x1, y1] = rect;
        let [u0, v0, u1, v1] = uv;
        t.begin();
        t.color_rgb_a(rgb, alpha);
        t.vertex_uv(x0, y1, z, u0, v1);
        t.vertex_uv(x1, y1, z, u1, v1);
        t.vertex_uv(x1, y0, z, u1, v0);
        t.vertex_uv(x0, y0, z, u0, v0);
        t.end(rs);
    }

    /// The GPU's parts, for drawing that is not a primitive here (a tesselator of its own, the player's model).
    pub fn gpu(&mut self) -> Option<&mut GuiGpu<'a>> {
        self.gpu.as_mut()
    }

    // ---- The font ----------------------------------------------------------------------------------------------------

    /// `font.draw(text, x, y, color)`.
    pub fn draw(&mut self, text: &str, x: i32, y: i32, color: i32) {
        self.note(|| GuiCall::Text { text: text.to_string(), x, y, color, shadow: false });
        let font = self.font;
        if let Some(g) = &mut self.gpu {
            font.draw(g.rs, g.textures, g.t, text, x, y, color);
        }
    }

    /// `font.drawShadow(text, x, y, color)`.
    pub fn draw_shadow(&mut self, text: &str, x: i32, y: i32, color: i32) {
        self.note(|| GuiCall::Text { text: text.to_string(), x, y, color, shadow: true });
        let font = self.font;
        if let Some(g) = &mut self.gpu {
            font.draw_shadow(g.rs, g.textures, g.t, text, x, y, color);
        }
    }

    /// `font.drawWordWrap(text, x, y, w, color)`: lines `w` pixels wide, 8 apart.
    pub fn draw_word_wrap(&mut self, text: &str, x: i32, y: i32, w: i32, color: i32) {
        for (line, ly) in self.font.word_wrap(text, y, w) {
            self.draw(&line, x, ly, color);
        }
    }

    // ---- Items -------------------------------------------------------------------------------------------------------

    /// `itemRenderer.renderGuiItem(font, textures, item, x, y)`: the item, a small block or its icon.
    pub fn render_gui_item(&mut self, item: Option<&ItemStack>, x: i32, y: i32) {
        let Some(item) = item else { return };
        self.note(|| GuiCall::Item { id: item.id, aux: item.get_aux_value(), count: item.count, x, y });
        let Some(g) = &mut self.gpu else { return };
        let icons = &**g.entities.icons();
        g.items.render_gui_item(g.rs, g.textures, g.t, icons, g.mesh, Some(item), x, y);
    }

    /// `itemRenderer.renderGuiItem(font, textures, id, data, icon, x, y)`.
    pub fn render_gui_item_id(&mut self, id: i32, data: i32, icon: Option<Icon>, x: i32, y: i32) {
        self.note(|| GuiCall::Item { id, aux: data, count: 1, x, y });
        let Some(g) = &mut self.gpu else { return };
        let icons = &**g.entities.icons();
        g.items.render_gui_item_id(g.rs, g.textures, g.t, icons, g.mesh, id, data, icon, x, y);
    }

    /// `itemRenderer.renderGuiItemDecorations(font, textures, item, x, y)`: the count and the wear bar.
    pub fn render_gui_item_decorations(&mut self, item: Option<&ItemStack>, x: i32, y: i32) {
        let Some(item) = item else { return };
        self.note(|| GuiCall::ItemDecorations {
            id: item.id,
            count: item.count,
            damage: item.get_damage_value(),
            x,
            y,
        });
        let font = self.font;
        let Some(g) = &mut self.gpu else { return };
        g.items.render_gui_item_decorations(g.rs, g.textures, g.t, font, Some(item), x, y);
    }

    /// `itemRenderer.useColor`: whether items are tinted their colour.
    pub fn set_item_use_color(&mut self, use_color: bool) {
        if let Some(g) = &mut self.gpu {
            g.items.use_color = use_color;
        }
    }

    /// `blitIcon` of a block's icon with the block atlas bound.
    pub fn blit_block_icon(&mut self, x: i32, y: i32, icon: Icon, w: i32, h: i32, blit_offset: f32) {
        let Some(g) = &mut self.gpu else { return };
        let rect = item_icon_rect(g.textures, icon, true);
        quad_uv(g, x, y, w, h, blit_offset, [rect.u0, rect.u1, rect.v0, rect.v1]);
    }

    /// `textures.bindBlockAtlas()`.
    pub fn bind_block_atlas(&mut self) {
        let Some(g) = &mut self.gpu else { return };
        if let Err(e) = g.textures.bind_block_atlas(g.rs) {
            tracing::warn!("cannot bind the block atlas: {e}");
        }
    }

    // ---- The render system's state -----------------------------------------------------------------------------------

    /// `RenderSystem.color(r, g, b, a)`.
    pub fn color(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.note(|| GuiCall::Color { r, g, b, a });
        if let Some(gpu) = &mut self.gpu {
            gpu.rs.color(r, g, b, a);
        }
    }

    pub fn push_matrix(&mut self) {
        if let Some(g) = &mut self.gpu {
            g.rs.push_matrix();
        }
    }

    pub fn pop_matrix(&mut self) {
        if let Some(g) = &mut self.gpu {
            g.rs.pop_matrix();
        }
    }

    pub fn translate(&mut self, x: f32, y: f32, z: f32) {
        self.note(|| GuiCall::Translate { x, y, z });
        if let Some(g) = &mut self.gpu {
            g.rs.translate(x, y, z);
        }
    }

    pub fn scale(&mut self, x: f32, y: f32, z: f32) {
        self.note(|| GuiCall::Scale { x, y, z });
        if let Some(g) = &mut self.gpu {
            g.rs.scale(x, y, z);
        }
    }

    pub fn rotate(&mut self, degrees: f32, x: f32, y: f32, z: f32) {
        if let Some(g) = &mut self.gpu {
            g.rs.rotate(degrees, x, y, z);
        }
    }

    /// Runs `f` on the render system, if there is one: the state switches that only the picture shows.
    pub fn state(&mut self, f: impl FnOnce(&mut RenderSystem)) {
        if let Some(g) = &mut self.gpu {
            f(g.rs);
        }
    }

    pub fn enable_blend(&mut self) {
        self.state(|rs| rs.enable_blend());
    }

    pub fn disable_blend(&mut self) {
        self.state(|rs| rs.disable_blend());
    }

    pub fn blend_func(&mut self, src: i32, dst: i32) {
        self.state(|rs| rs.blend_func_gl(src, dst));
    }

    pub fn enable_depth_test(&mut self) {
        self.state(|rs| rs.enable_depth_test());
    }

    pub fn disable_depth_test(&mut self) {
        self.state(|rs| rs.disable_depth_test());
    }

    pub fn enable_alpha_test(&mut self) {
        self.state(|rs| rs.enable_alpha_test());
    }

    pub fn disable_alpha_test(&mut self) {
        self.state(|rs| rs.disable_alpha_test());
    }

    pub fn enable_lighting(&mut self) {
        self.state(|rs| rs.enable_lighting());
    }

    pub fn disable_lighting(&mut self) {
        self.state(|rs| rs.disable_lighting());
    }

    pub fn depth_mask(&mut self, mask: bool) {
        self.state(|rs| rs.depth_mask(mask));
    }

    /// `Lighting.turnOn()`: the two item lights, as the GUI turns them on for blocks in slots.
    pub fn lighting_on(&mut self) {
        self.state(|rs| pc_render::light::item_lighting::turn_on(rs));
    }

    /// `Lighting.turnOff()`.
    pub fn lighting_off(&mut self) {
        self.state(|rs| pc_render::light::item_lighting::turn_off(rs));
    }

    /// `RenderSystem.clear(256)`: the depth cleared, so what comes next draws over everything.
    pub fn clear_depth(&mut self) {
        self.state(|rs| rs.clear(false, true));
    }
}

/// A textured quad at (x, y), `w` by `h`, at depth `z`, with `[u0, u1, v0, v1]`, as `blit` drew it.
fn quad_uv(g: &mut GuiGpu<'_>, x: i32, y: i32, w: i32, h: i32, z: f32, uv: [f32; 4]) {
    let [u0, u1, v0, v1] = uv.map(f64::from);
    let (x0, y0, x1, y1, z) = (x as f64, y as f64, (x + w) as f64, (y + h) as f64, z as f64);
    let t = &mut *g.t;
    t.begin();
    t.vertex_uv(x0, y1, z, u0, v1);
    t.vertex_uv(x1, y1, z, u1, v1);
    t.vertex_uv(x1, y0, z, u1, v0);
    t.vertex_uv(x0, y0, z, u0, v0);
    t.end(g.rs);
}
