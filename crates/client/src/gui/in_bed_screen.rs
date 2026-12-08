//! `InBedScreen`: the chat line with a "Leave bed" button while the player sleeps (Java:
//! `net.minecraft.client.gui.InBedScreen`, which extends `ChatScreen`).

use super::button::Button;
use super::chat_screen::{ChatScreen, java_trim};
use super::screen::{Screen, ScreenBase};
use super::{GuiGraphics, tr};
use crate::game::play::{self, Play, WindowRequest};
use pc_platform::keys;
use pc_protocol::ServerboundPacket;
use pc_protocol::packet::PlayerCommand;

/// See the module docs.
#[derive(Debug, Default)]
pub struct InBedScreen {
    chat: ChatScreen,
}

impl InBedScreen {
    /// `sendWakeUp()`: the server is asked to get the player up.
    fn send_wake_up(&self, mc: &mut Play) {
        if let (Some(c), Some(entity)) = (&mc.connection, mc.player) {
            c.send(ServerboundPacket::PlayerCommand { entity, action: PlayerCommand::StopSleeping });
        }
    }
}

impl Screen for InBedScreen {
    fn base(&self) -> &ScreenBase {
        &self.chat.base
    }

    fn base_mut(&mut self) -> &mut ScreenBase {
        &mut self.chat.base
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn kind(&self) -> Option<play::Screen> {
        Some(play::Screen::InBed)
    }

    fn init(&mut self, mc: &mut Play) {
        mc.window_requests.push(WindowRequest::KeyRepeat(true));
        let (w, h) = (self.chat.base.width, self.chat.base.height);
        self.chat.base.buttons.push(Button::new(1, w / 2 - 100, h - 40, tr(mc, "multiplayer.stopSleeping")));
    }

    fn removed(&mut self, mc: &mut Play) {
        mc.window_requests.push(WindowRequest::KeyRepeat(false));
    }

    fn tick(&mut self, mc: &mut Play) {
        self.chat.tick(mc);
    }

    fn key_pressed(&mut self, mc: &mut Play, ch: char, key: i32) {
        if key == keys::KEY_ESCAPE {
            self.send_wake_up(mc);
        } else if key == keys::KEY_ENTER || key == keys::KEY_KP_ENTER {
            let s = java_trim(&self.chat.message);
            if !s.is_empty() {
                mc.with_player(|p, _| p.chat(&s));
            }
            self.chat.message.clear();
        } else {
            self.chat.chat_key_pressed(mc, ch, key);
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        self.chat.chat_render(mc, g, xm, ym);
    }

    fn mouse_clicked(&mut self, mc: &mut Play, x: i32, y: i32, button_num: i32) {
        if button_num != 0 {
            return;
        }
        if mc.gui.selected_name.is_some() {
            self.chat.mouse_clicked(mc, x, y, button_num);
            return;
        }
        for i in super::screen::screen_mouse_clicked(&mut self.chat.base, mc, x, y, button_num) {
            self.button_clicked(mc, i);
        }
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        if self.chat.base.buttons[button].id == 1 {
            self.send_wake_up(mc);
        }
    }

    fn is_pause_screen(&self) -> bool {
        false
    }
}
