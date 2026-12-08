//! `ConfirmScreen`: a question of two lines and two buttons, whose answer goes to the screen that asked (Java:
//! `net.minecraft.client.gui.ConfirmScreen`).
//!
//! The screen that asked is held here and hears the answer through [`Screen::confirm_result`]; then it opens again,
//! as b1.7.3's only asker, the world list, opened itself again (`setScreen(this)`) in its `confirmResult`.

use super::GuiGraphics;
use super::screen::{self, Screen, ScreenBase};
use super::small_button::small_button;
use crate::game::play::Play;

/// See the module docs.
#[derive(Debug)]
pub struct ConfirmScreen {
    base: ScreenBase,
    parent: Option<Box<dyn Screen>>,
    title1: String,
    title2: String,
    yes_button_text: String,
    no_button_text: String,
    id: i32,
}

impl ConfirmScreen {
    /// `new ConfirmScreen(parent, title1, title2, yesButton, noButton, id)`.
    pub fn new(
        parent: Box<dyn Screen>,
        title1: String,
        title2: String,
        yes_button: String,
        no_button: String,
        id: i32,
    ) -> Self {
        ConfirmScreen {
            base: ScreenBase::default(),
            parent: Some(parent),
            title1,
            title2,
            yes_button_text: yes_button,
            no_button_text: no_button,
            id,
        }
    }
}

impl Screen for ConfirmScreen {
    crate::screen_base!();

    fn init(&mut self, _mc: &mut Play) {
        let (w, h) = (self.base.width, self.base.height);
        self.base.buttons.push(small_button(0, w / 2 - 155, h / 6 + 96, self.yes_button_text.clone()));
        self.base.buttons.push(small_button(1, w / 2 - 155 + 160, h / 6 + 96, self.no_button_text.clone()));
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        let yes = self.base.buttons[button].id == 0;
        if let Some(mut parent) = self.parent.take() {
            parent.confirm_result(mc, yes, self.id);
            mc.open_screen(Some(parent));
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        let w = self.base.width;
        self.base.gc.draw_centered_string(g, &self.title1, w / 2, 70, 16777215);
        self.base.gc.draw_centered_string(g, &self.title2, w / 2, 90, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
