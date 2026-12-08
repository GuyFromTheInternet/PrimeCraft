//! `ControlsScreen`: the keys, two to a row, each with what it does beside it (Java:
//! `net.minecraft.client.gui.ControlsScreen`).
//!
//! A click on a key's button marks it ("> W <"); the next key pressed takes its place, Escape too, as in b1.7.3. The
//! player's movement takes the new keys at once ([`Play::update_key_mappings`]).

use super::button::Button;
use super::screen::{self, Screen, ScreenBase};
use super::small_button::small_button_sized;
use super::{GuiGraphics, tr};
use crate::game::play::Play;
use pc_platform::keys;

/// See the module docs.
#[derive(Debug)]
pub struct ControlsScreen {
    base: ScreenBase,
    last_screen: Option<Box<dyn Screen>>,
    title: String,
    /// `selectedKey`: the binding waiting for a key, or -1.
    selected_key: i32,
}

impl ControlsScreen {
    /// `new ControlsScreen(lastScreen, options)`.
    pub fn new(last_screen: Option<Box<dyn Screen>>) -> Self {
        ControlsScreen { base: ScreenBase::default(), last_screen, title: "Controls".into(), selected_key: -1 }
    }

    /// `getLeftScreenPosition()`.
    fn get_left_screen_position(&self) -> i32 {
        self.base.width / 2 - 155
    }
}

impl Screen for ControlsScreen {
    crate::screen_base!();

    fn init(&mut self, mc: &mut Play) {
        let left_pos = self.get_left_screen_position();
        let h = self.base.height;
        for i in 0..mc.options.key_mappings.len() {
            let (x, y) = (left_pos + i as i32 % 2 * 160, h / 6 + 24 * (i as i32 >> 1));
            let msg = mc.options.get_key_message(i, &mc.i18n);
            self.base.buttons.push(small_button_sized(i as i32, x, y, 70, 20, msg));
        }
        self.base.buttons.push(Button::new(200, self.base.width / 2 - 100, h / 6 + 168, tr(mc, "gui.done")));
        self.title = tr(mc, "controls.title");
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        for i in 0..mc.options.key_mappings.len() {
            self.base.buttons[i].msg = mc.options.get_key_message(i, &mc.i18n);
        }
        let id = self.base.buttons[button].id;
        if id == 200 {
            mc.open_screen(self.last_screen.take());
        } else {
            self.selected_key = id;
            self.base.buttons[button].msg = format!("> {} <", mc.options.get_key_message(id as usize, &mc.i18n));
        }
    }

    fn key_pressed(&mut self, mc: &mut Play, ch: char, key: i32) {
        if self.selected_key >= 0 && key != keys::KEY_NONE {
            let selected = self.selected_key as usize;
            mc.options.set_key(selected, key);
            self.base.buttons[selected].msg = mc.options.get_key_message(selected, &mc.i18n);
            self.selected_key = -1;
            mc.update_key_mappings();
        } else {
            screen::screen_key_pressed(mc, ch, key);
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        self.base.gc.draw_centered_string(g, &self.title, self.base.width / 2, 20, 16777215);
        let left_pos = self.get_left_screen_position();
        for i in 0..mc.options.key_mappings.len() {
            let description = mc.options.get_key_description(i, &mc.i18n);
            let (x, y) = (left_pos + i as i32 % 2 * 160 + 70 + 6, self.base.height / 6 + 24 * (i as i32 >> 1) + 7);
            self.base.gc.draw_string(g, &description, x, y, -1);
        }
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
