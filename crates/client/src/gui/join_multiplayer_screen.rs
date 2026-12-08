//! `JoinMultiplayerScreen`: a server's address to join (Java: `net.minecraft.client.gui.JoinMultiplayerScreen`).
//!
//! The address is kept in the options as `lastServer` with its colons as underscores, as b1.7.3 kept it. It is
//! `host`, `host:port` or `[v6 address]:port`; the port is 25565 when missing or not a number.

use super::button::Button;
use super::connect_screen::ConnectScreen;
use super::create_world_screen::java_trim;
use super::screen::{self, Screen, ScreenBase};
use super::text_box::TextBox;
use super::{GuiGraphics, tr};
use crate::game::play::{Play, WindowRequest};

/// See the module docs.
#[derive(Debug)]
pub struct JoinMultiplayerScreen {
    base: ScreenBase,
    last_screen: Option<Box<dyn Screen>>,
    address_box: TextBox,
}

impl JoinMultiplayerScreen {
    /// `new JoinMultiplayerScreen(lastScreen)`.
    pub fn new(last_screen: Option<Box<dyn Screen>>) -> Self {
        JoinMultiplayerScreen { base: ScreenBase::default(), last_screen, address_box: TextBox::new(0, 0, 200, 20, "") }
    }

    /// The address box, as init made it.
    pub fn text_boxes(&self) -> [&TextBox; 1] {
        [&self.address_box]
    }
}

/// The host and port of an address typed in the box, as `buttonClicked` split it.
pub fn parse_address(s: &str) -> (String, i32) {
    let mut parts: Vec<String> = java_split_colon(s);
    if s.starts_with('[') {
        if let Some(index) = s.find(']').filter(|&i| i > 0) {
            let s2 = &s[1..index];
            let mut port = java_trim(&s[index + 1..]).to_string();
            if port.starts_with(':') && !port.is_empty() {
                port = port[1..].to_string();
                parts = vec![s2.to_string(), port];
            } else {
                parts = vec![s2.to_string()];
            }
        }
    }
    if parts.len() > 2 {
        parts = vec![s.to_string()];
    }
    let port = if parts.len() > 1 { parse_int(&parts[1], 25565) } else { 25565 };
    (parts.into_iter().next().unwrap_or_default(), port)
}

/// `s.split(":")`: the pieces between colons, the empty ones at the end dropped (and nothing but colons is one empty
/// piece... of none: Java gives an empty array for ":", and one empty string for "").
fn java_split_colon(s: &str) -> Vec<String> {
    let mut parts: Vec<String> = s.split(':').map(str::to_string).collect();
    if s.is_empty() {
        return parts;
    }
    while parts.last().is_some_and(String::is_empty) {
        parts.pop();
    }
    parts
}

/// `parseInt(str, def)`: `Integer.parseInt(str.trim())`, or `def`.
fn parse_int(str: &str, def: i32) -> i32 {
    pc_core::java::parse_int(java_trim(str)).unwrap_or(def)
}

impl Screen for JoinMultiplayerScreen {
    crate::screen_base!();

    fn tick(&mut self, _mc: &mut Play) {
        self.address_box.tick();
    }

    fn init(&mut self, mc: &mut Play) {
        mc.window_requests.push(WindowRequest::KeyRepeat(true));
        let (w, h) = (self.base.width, self.base.height);
        self.base.buttons.clear();
        self.base.buttons.push(Button::new(0, w / 2 - 100, h / 4 + 96 + 12, tr(mc, "multiplayer.connect")));
        self.base.buttons.push(Button::new(1, w / 2 - 100, h / 4 + 120 + 12, tr(mc, "gui.cancel")));
        let msg = mc.options.last_mp_ip.replace('_', ":");
        self.base.buttons[0].active = !msg.is_empty();
        self.address_box = TextBox::new(w / 2 - 100, h / 4 - 10 + 50 + 18, 200, 20, msg);
        self.address_box.focused = true;
        self.address_box.set_max_length(128);
    }

    fn removed(&mut self, mc: &mut Play) {
        mc.window_requests.push(WindowRequest::KeyRepeat(false));
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        if !self.base.buttons[button].active {
            return;
        }
        match self.base.buttons[button].id {
            1 => mc.open_screen(self.last_screen.take()),
            0 => {
                let s = java_trim(self.address_box.get_text()).to_string();
                mc.options.last_mp_ip = s.replace(':', "_");
                mc.options.save();
                let (host, port) = parse_address(&s);
                let screen = ConnectScreen::new(mc, &host, port);
                mc.open_screen(Some(Box::new(screen)));
            }
            _ => {}
        }
    }

    fn key_pressed(&mut self, mc: &mut Play, ch: char, key: i32) {
        // Tab has no other box to go to.
        self.address_box.key_pressed(ch, key);
        if ch == '\r' {
            self.button_clicked(mc, 0);
        }
        self.base.buttons[0].active = !self.address_box.get_text().is_empty();
    }

    fn mouse_clicked(&mut self, mc: &mut Play, x: i32, y: i32, button_num: i32) {
        for i in screen::screen_mouse_clicked(&mut self.base, mc, x, y, button_num) {
            self.button_clicked(mc, i);
        }
        self.address_box.mouse_clicked(x, y, button_num);
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        let (w, h) = (self.base.width, self.base.height);
        let gc = &self.base.gc;
        gc.draw_centered_string(g, &tr(mc, "multiplayer.title"), w / 2, h / 4 - 60 + 20, 16777215);
        gc.draw_string(g, &tr(mc, "multiplayer.info1"), w / 2 - 140, h / 4 - 60 + 60, 10526880);
        gc.draw_string(g, &tr(mc, "multiplayer.info2"), w / 2 - 140, h / 4 - 60 + 60 + 9, 10526880);
        gc.draw_string(g, &tr(mc, "multiplayer.ipinfo"), w / 2 - 140, h / 4 - 60 + 60 + 36, 10526880);
        self.address_box.render(g);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_split_as_java_split_them() {
        assert_eq!(parse_address("example.org"), ("example.org".into(), 25565));
        assert_eq!(parse_address("example.org:25612"), ("example.org".into(), 25612));
        assert_eq!(parse_address("example.org: 7 "), ("example.org".into(), 7));
        assert_eq!(parse_address("example.org:x"), ("example.org".into(), 25565));
        assert_eq!(parse_address("example.org:"), ("example.org".into(), 25565));
        assert_eq!(parse_address("[::1]:7"), ("::1".into(), 7));
        assert_eq!(parse_address("[::1]"), ("::1".into(), 25565));
        // Too many colons and no brackets: the whole text is the host.
        assert_eq!(parse_address("::1"), ("::1".into(), 25565));
        assert_eq!(parse_address(""), ("".into(), 25565));
    }
}
