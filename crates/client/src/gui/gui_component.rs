//! `GuiComponent`: the drawing helpers every piece of the interface shares, and the depth it draws its images at
//! (Java: `net.minecraft.client.gui.GuiComponent`).
//!
//! In Java every screen, button and the HUD extended it. Here each holds one and calls its helpers with the frame's
//! [`GuiGraphics`]. PrimeCraft's GUI images are single files under `/textures/gui/sprites/` ([`SPRITES`]), drawn with
//! [`GuiComponent::blit_sprite`]; b1.7.3's are 256 x 256 sheets drawn with [`GuiComponent::blit`].

use super::gui_graphics::GuiGraphics;
use pc_world::block::Icon;

/// `GuiComponent.SPRITES`: where the GUI's sprites are, one image each.
pub const SPRITES: &str = "/textures/gui/sprites/";

/// See the module docs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GuiComponent {
    /// `blitOffset`: the depth images are drawn at. The HUD draws at -90, behind what screens draw.
    pub blit_offset: f32,
}

impl GuiComponent {
    /// `fillRow(x0, x1, y, col)`: a line one pixel high, its ends included.
    pub fn fill_row(&self, g: &mut GuiGraphics<'_>, x0: i32, x1: i32, y: i32, col: i32) {
        let (x0, x1) = if x1 < x0 { (x1, x0) } else { (x0, x1) };
        g.fill(x0, y, x1 + 1, y + 1, col);
    }

    /// `fillColumn(x, y0, y1, col)`: a line one pixel wide, its ends left out.
    pub fn fill_column(&self, g: &mut GuiGraphics<'_>, x: i32, y0: i32, y1: i32, col: i32) {
        let (y0, y1) = if y1 < y0 { (y1, y0) } else { (y0, y1) };
        g.fill(x, y0 + 1, x + 1, y1, col);
    }

    /// `fill(x0, y0, x1, y1, col)`.
    pub fn fill(&self, g: &mut GuiGraphics<'_>, x0: i32, y0: i32, x1: i32, y1: i32, col: i32) {
        g.fill(x0, y0, x1, y1, col);
    }

    /// `fillGradient(x0, y0, x1, y1, col1, col2)`.
    #[allow(clippy::too_many_arguments)]
    pub fn fill_gradient(&self, g: &mut GuiGraphics<'_>, x0: i32, y0: i32, x1: i32, y1: i32, col1: i32, col2: i32) {
        g.fill_gradient(x0, y0, x1, y1, col1, col2);
    }

    /// `drawCenteredString(font, str, x, y, color)`: centred on x, with a shadow.
    pub fn draw_centered_string(&self, g: &mut GuiGraphics<'_>, s: &str, x: i32, y: i32, color: i32) {
        let w = g.font.width(s);
        g.draw_shadow(s, x - w / 2, y, color);
    }

    /// `drawString(font, str, x, y, color)`: with a shadow.
    pub fn draw_string(&self, g: &mut GuiGraphics<'_>, s: &str, x: i32, y: i32, color: i32) {
        g.draw_shadow(s, x, y, color);
    }

    /// `blitSprite(textures, name, x, y, w, h)`: all of the GUI sprite `name` as a `w` by `h` rectangle.
    pub fn blit_sprite(&self, g: &mut GuiGraphics<'_>, name: &str, x: i32, y: i32, w: i32, h: i32) {
        self.blit_image(g, &sprite_path(name), w, h, 0, 0, x, y, w, h);
    }

    /// `blitSprite(textures, name, spriteW, spriteH, u, v, x, y, w, h)`: the part (u, v, w, h) of the sprite `name`,
    /// measured in GUI pixels of a sprite `sprite_w` by `sprite_h`, whatever its image's resolution.
    #[allow(clippy::too_many_arguments)]
    pub fn blit_sprite_part(
        &self,
        g: &mut GuiGraphics<'_>,
        name: &str,
        sprite_w: i32,
        sprite_h: i32,
        u: i32,
        v: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) {
        self.blit_image(g, &sprite_path(name), sprite_w, sprite_h, u, v, x, y, w, h);
    }

    /// `blitImage(textures, path, imageW, imageH, u, v, x, y, w, h)`.
    #[allow(clippy::too_many_arguments)]
    pub fn blit_image(
        &self,
        g: &mut GuiGraphics<'_>,
        path: &str,
        image_w: i32,
        image_h: i32,
        u: i32,
        v: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) {
        g.blit_image(path, image_w, image_h, u, v, x, y, w, h, self.blit_offset);
    }

    /// `blitIcon(x, y, icon, w, h)`: an item atlas icon.
    pub fn blit_icon(&self, g: &mut GuiGraphics<'_>, x: i32, y: i32, icon: Icon, w: i32, h: i32) {
        g.blit_icon(x, y, icon, w, h, self.blit_offset);
    }

    /// `blit(x, y, sx, sy, w, h)`: from the bound 256 x 256 sheet.
    #[allow(clippy::too_many_arguments)]
    pub fn blit(&self, g: &mut GuiGraphics<'_>, x: i32, y: i32, sx: i32, sy: i32, w: i32, h: i32) {
        g.blit(x, y, sx, sy, w, h, self.blit_offset);
    }
}

/// The file of the GUI sprite `name`: `SPRITES + name + ".png"`.
pub fn sprite_path(name: &str) -> String {
    format!("{SPRITES}{name}.png")
}
