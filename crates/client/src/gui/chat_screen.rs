//! `ChatScreen`: the line the player types a message into, over the chat (Java:
//! `net.minecraft.client.gui.ChatScreen`).
//!
//! b1.7.3 opened it only on another's server, where nothing paused. Here it opens in singleplayer too (the integrated
//! server hears it), so it does not pause the world, as it never did.

use super::GuiGraphics;
use super::screen::{self, Screen, ScreenBase};
use super::text_box::utf16_len;
use crate::game::play::{self, Play, WindowRequest};
use pc_platform::keys;
use pc_world::shared_constants;

/// The longest message, in UTF-16 units.
const MAX_LENGTH: usize = 100;

/// See the module docs.
#[derive(Debug, Default)]
pub struct ChatScreen {
    pub(crate) base: ScreenBase,
    /// `message`: what is typed so far.
    pub message: String,
    frame: i32,
}

impl ChatScreen {
    /// `getMessage()`.
    pub fn get_message(&self) -> &str {
        &self.message
    }

    /// `ChatScreen.keyPressed`: Escape closes it; Enter sends the message (trimmed, if not empty) and closes it;
    /// Backspace deletes; a character the font draws is typed, up to 100.
    pub(crate) fn chat_key_pressed(&mut self, mc: &mut Play, ch: char, key: i32) {
        if key == keys::KEY_ESCAPE {
            mc.open_screen(None);
        } else if key == keys::KEY_ENTER || key == keys::KEY_KP_ENTER {
            let msg = java_trim(&self.message);
            if !msg.is_empty() && !mc.run_chat_command(&msg) {
                mc.with_player(|p, _| p.chat(&msg));
            }
            mc.open_screen(None);
        } else {
            if key == keys::KEY_BACKSPACE {
                self.message.pop();
            }
            if shared_constants::is_acceptable(ch) && utf16_len(&self.message) < MAX_LENGTH {
                self.message.push(ch);
            }
        }
    }

    /// `ChatScreen.render`: the line at the bottom, with a blinking cursor.
    pub(crate) fn chat_render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32) {
        let (w, h) = (self.base.width, self.base.height);
        self.base.gc.fill(g, 2, h - 14, w - 2, h - 2, i32::MIN);
        let cursor = if self.frame / 6 % 2 == 0 { "_" } else { "" };
        self.base.gc.draw_string(g, &format!("> {}{cursor}", self.message), 4, h - 12, 14737632);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}

impl Screen for ChatScreen {
    crate::screen_base!();

    fn kind(&self) -> Option<play::Screen> {
        Some(play::Screen::Chat)
    }

    fn init(&mut self, mc: &mut Play) {
        mc.window_requests.push(WindowRequest::KeyRepeat(true));
    }

    fn removed(&mut self, mc: &mut Play) {
        mc.window_requests.push(WindowRequest::KeyRepeat(false));
    }

    fn tick(&mut self, _mc: &mut Play) {
        self.frame += 1;
    }

    fn key_pressed(&mut self, mc: &mut Play, ch: char, key: i32) {
        self.chat_key_pressed(mc, ch, key);
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        self.chat_render(mc, g, xm, ym);
    }

    fn mouse_clicked(&mut self, mc: &mut Play, x: i32, y: i32, button_num: i32) {
        if button_num != 0 {
            return;
        }
        match mc.gui.selected_name.clone() {
            Some(name) => {
                if !self.message.is_empty() && !self.message.ends_with(' ') {
                    self.message.push(' ');
                }
                self.message.push_str(&name);
                let units: Vec<u16> = self.message.encode_utf16().take(MAX_LENGTH).collect();
                self.message = String::from_utf16_lossy(&units);
            }
            None => {
                for i in screen::screen_mouse_clicked(&mut self.base, mc, x, y, button_num) {
                    self.button_clicked(mc, i);
                }
            }
        }
    }

    fn is_pause_screen(&self) -> bool {
        false
    }
}

/// `String.trim()`: the characters up to a space (U+0020 and every control character below it) taken off both ends.
pub fn java_trim(s: &str) -> String {
    s.trim_matches(|c: char| c <= ' ').to_string()
}
