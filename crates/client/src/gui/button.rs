//! `Button`: a labelled button a screen lays out, and what clicking it does to itself (Java:
//! `net.minecraft.client.gui.Button`). [`super::small_button`] and [`super::slide_button`] are the two kinds that
//! extend it; here they are a [`ButtonKind`] of one struct.

use super::gui_component::GuiComponent;
use super::gui_graphics::GuiGraphics;
use super::screen_size_calculator::ScreenSizeCalculator;
use super::slide_button;
use crate::game::play::Play;
use std::sync::LazyLock;
use std::time::Instant;

/// The 200 x 20 button sprites, by [`Button::get_y_image`]: disabled, normal, hovered.
const SPRITES_BY_Y_IMAGE: [&str; 3] = ["widget/button_disabled", "widget/button", "widget/button_highlighted"];

/// What kind of button it is: Java's subclasses.
#[derive(Clone, Debug, PartialEq)]
pub enum ButtonKind {
    /// `Button`.
    Plain,
    /// `SmallButton`, with the option it toggles, if any (the option's ordinal in WP19b's `Options.Option`).
    Small { option: Option<i32> },
    /// `SlideButton`: the option it sets, where the handle is (0 to 1), and whether it is held.
    Slide { option: i32, value: f32, sliding: bool },
}

/// See the module docs.
#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub gc: GuiComponent,
    pub w: i32,
    pub h: i32,
    pub x: i32,
    pub y: i32,
    pub msg: String,
    pub id: i32,
    pub active: bool,
    pub visible: bool,
    pub kind: ButtonKind,
}

impl Button {
    /// `new Button(id, x, y, msg)`: 200 x 20.
    pub fn new(id: i32, x: i32, y: i32, msg: impl Into<String>) -> Self {
        Self::sized(id, x, y, 200, 20, msg)
    }

    /// `new Button(id, x, y, w, h, msg)`.
    pub fn sized(id: i32, x: i32, y: i32, w: i32, h: i32, msg: impl Into<String>) -> Self {
        Button {
            gc: GuiComponent::default(),
            w,
            h,
            x,
            y,
            msg: msg.into(),
            id,
            active: true,
            visible: true,
            kind: ButtonKind::Plain,
        }
    }

    pub fn get_width(&self) -> i32 {
        self.w
    }

    pub fn get_height(&self) -> i32 {
        self.h
    }

    /// `getYImage(hovered)`: which sprite: 0 disabled, 1 normal, 2 hovered. A slider's track is always the first.
    pub fn get_y_image(&self, hovered: bool) -> usize {
        if matches!(self.kind, ButtonKind::Slide { .. }) {
            return 0;
        }
        if !self.active {
            0
        } else if hovered {
            2
        } else {
            1
        }
    }

    /// `render(minecraft, xm, ym)`: the button's two halves, a slider's handle, and its label.
    pub fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32) {
        if !self.visible {
            return;
        }
        g.color(1.0, 1.0, 1.0, 1.0);
        let hovered = xm >= self.x && ym >= self.y && xm < self.x + self.w && ym < self.y + self.h;
        let sprite = SPRITES_BY_Y_IMAGE[self.get_y_image(hovered)];
        // The left half of the button comes from the sprite's left edge and the right half from its right edge.
        self.gc.blit_sprite_part(g, sprite, 200, 20, 0, 0, self.x, self.y, self.w / 2, self.h);
        self.gc.blit_sprite_part(
            g,
            sprite,
            200,
            20,
            200 - self.w / 2,
            0,
            self.x + self.w / 2,
            self.y,
            self.w / 2,
            self.h,
        );
        self.render_bg(mc, g, xm, ym);
        let color = if !self.active {
            -6250336
        } else if hovered {
            16777120
        } else {
            14737632
        };
        self.draw_label(mc, g, color);
    }

    /// The label, centred on the button. One too wide for it (a long name in Russian) is cut off at the button's edges
    /// and slides slowly from its end to its start and back, resting a moment at each, so that all of it can be read,
    /// as Minecraft 26.1 shows a long label. It slides a screen pixel at a time, so the letters keep their shape.
    fn draw_label(&self, mc: &Play, g: &mut GuiGraphics<'_>, color: i32) {
        let text_y = self.y + (self.h - 8) / 2;
        let left = self.x + 2;
        let right = self.x + self.w - 2;
        let width = g.font.width(&self.msg);
        if width <= right - left {
            self.gc.draw_centered_string(g, &self.msg, self.x + self.w / 2, text_y, color);
            return;
        }
        let max_move = width - (right - left);
        let time = nano_time();
        let period = (max_move as f64 * 0.5).max(3.0);
        let along = (std::f64::consts::PI / 2.0 * (std::f64::consts::PI * 2.0 * (time % period) / period).cos()).sin()
            / 2.0
            + 0.5;
        let scale = ScreenSizeCalculator::new(mc.gui_scale(), mc.width, mc.height).scale;
        let shift = pc_core::java::round_f64(along * max_move as f64 * scale as f64) as f32 / scale as f32;
        // OpenGL's box went up from the bottom left; this one goes down from the top left.
        let (sx, sy) = ((left * scale).max(0) as u32, (self.y * scale).max(0) as u32);
        let (sw, sh) = (((right - left) * scale).max(0) as u32, (self.h * scale).max(0) as u32);
        g.state(|rs| rs.enable_scissor(sx, sy, sw, sh));
        g.push_matrix();
        g.translate(-shift, 0.0, 0.0);
        self.gc.draw_string(g, &self.msg, left, text_y, color);
        g.pop_matrix();
        g.state(|rs| rs.disable_scissor());
    }

    /// `renderBg(minecraft, xm, ym)`: a slider's handle, which follows the mouse while held.
    fn render_bg(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, _ym: i32) {
        if let ButtonKind::Slide { .. } = self.kind {
            slide_button::render_bg(self, &mut mc.slider_options(), g, xm);
        }
    }

    /// `released(mx, my)`: a slider lets go.
    pub fn released(&mut self, _mx: i32, _my: i32) {
        if let ButtonKind::Slide { sliding, .. } = &mut self.kind {
            *sliding = false;
        }
    }

    /// `clicked(minecraft, mx, my)`: whether the click is on the button and it is active. A slider moves its handle
    /// there and is held.
    pub fn clicked(&mut self, mc: &mut Play, mx: i32, my: i32) -> bool {
        let on = self.active && mx >= self.x && my >= self.y && mx < self.x + self.w && my < self.y + self.h;
        if on && matches!(self.kind, ButtonKind::Slide { .. }) {
            slide_button::clicked(self, &mut mc.slider_options(), mx);
        }
        on
    }

    /// `getOption()` of a small button or a slider: the option's ordinal.
    pub fn get_option(&self) -> Option<i32> {
        match self.kind {
            ButtonKind::Plain => None,
            ButtonKind::Small { option } => option,
            ButtonKind::Slide { option, .. } => Some(option),
        }
    }
}

/// `System.nanoTime() / 1.0E9`: seconds on a clock that only goes forward.
fn nano_time() -> f64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_secs_f64()
}
