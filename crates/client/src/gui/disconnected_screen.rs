//! `DisconnectedScreen`: why the server is gone, and a button back to the title screen (Java:
//! `net.minecraft.client.multiplayer.DisconnectedScreen`).

use super::button::Button;
use super::screen::{self, Screen, ScreenBase};
use super::{GuiGraphics, tr, tr_with};
use crate::game::play::{self, Play};

/// See the module docs.
#[derive(Debug, Default)]
pub struct DisconnectedScreen {
    base: ScreenBase,
    /// The language keys and the server's words it was made with.
    keys: (&'static str, String, String),
    title: String,
    reason: String,
}

impl DisconnectedScreen {
    /// `new DisconnectedScreen(title, reason, reasonObjects...)`: `title` and `reason` are language keys (a reason
    /// the language does not know shows as it is); `detail`, if any, fills in the reason's `%s`. The texts are looked
    /// up as the screen opens ([`Screen::init`]), where Java's constructor read the language.
    pub fn new(title: &'static str, reason: String, detail: String) -> Self {
        DisconnectedScreen {
            base: ScreenBase::default(),
            keys: (title, reason, detail),
            title: String::new(),
            reason: String::new(),
        }
    }
}

impl Screen for DisconnectedScreen {
    crate::screen_base!();

    fn kind(&self) -> Option<play::Screen> {
        let (title, reason, detail) = self.keys.clone();
        Some(play::Screen::Disconnected { title, reason, detail })
    }

    fn key_pressed(&mut self, _mc: &mut Play, _ch: char, _key: i32) {}

    fn init(&mut self, mc: &mut Play) {
        let (title, reason, detail) = &self.keys;
        self.title = tr(mc, title);
        // `reasonObjects` is never null in Java: the server's words, or none.
        let args: &[&str] = if detail.is_empty() { &[] } else { &[detail] };
        self.reason = tr_with(mc, reason, args);
        let (w, h) = (self.base.width, self.base.height);
        self.base.buttons.clear();
        self.base.buttons.push(Button::new(0, w / 2 - 100, h / 4 + 120 + 12, tr(mc, "gui.toMenu")));
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        if self.base.buttons[button].id == 0 {
            mc.open_title_screen();
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        let (w, h) = (self.base.width, self.base.height);
        self.base.gc.draw_centered_string(g, &self.title, w / 2, h / 2 - 50, 16777215);
        self.base.gc.draw_centered_string(g, &self.reason, w / 2, h / 2 - 10, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
