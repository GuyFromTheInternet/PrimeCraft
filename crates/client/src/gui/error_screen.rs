//! `ErrorScreen`: a title and a message on a red gradient, which nothing can leave (Java:
//! `net.minecraft.client.gui.ErrorScreen`).
//!
//! b1.7.3 never opened it, and gave it no way to set its two lines. It is ported for completeness, with a constructor
//! for them. Play keeps it open once it is open, as `Minecraft.setScreen` refused to replace it
//! ([`Screen::is_error_screen`]).

use super::GuiGraphics;
use super::screen::{self, Screen, ScreenBase};
use crate::game::play::Play;

/// See the module docs.
#[derive(Debug, Default)]
pub struct ErrorScreen {
    base: ScreenBase,
    title: String,
    message: String,
}

impl ErrorScreen {
    pub fn new(title: impl Into<String>, message: impl Into<String>) -> Self {
        ErrorScreen { base: ScreenBase::default(), title: title.into(), message: message.into() }
    }
}

impl Screen for ErrorScreen {
    crate::screen_base!();

    fn init(&mut self, _mc: &mut Play) {}

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        let (w, h) = (self.base.width, self.base.height);
        self.base.gc.fill_gradient(g, 0, 0, w, h, -12574688, -11530224);
        self.base.gc.draw_centered_string(g, &self.title, w / 2, 90, 16777215);
        self.base.gc.draw_centered_string(g, &self.message, w / 2, 110, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }

    fn key_pressed(&mut self, _mc: &mut Play, _ch: char, _key: i32) {}

    fn is_error_screen(&self) -> bool {
        true
    }
}
