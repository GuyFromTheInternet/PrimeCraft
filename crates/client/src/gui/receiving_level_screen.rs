//! `ReceivingLevelScreen`: "Downloading terrain" over the dirt until the server puts the player down (Java:
//! `net.minecraft.client.multiplayer.ReceivingLevelScreen`). Its tick reads the connection.
//!
//! b1.7.3 sent a keep-alive every second from here; the server sends its own, so that is left out. It does not pause
//! the world: b1.7.3's singleplayer had no such screen, and its multiplayer never paused.

use super::screen::{self, Screen, ScreenBase};
use super::{GuiGraphics, tr};
use crate::game::play::{self, Play};

/// See the module docs.
#[derive(Debug, Default)]
pub struct ReceivingLevelScreen {
    base: ScreenBase,
    tick_count: i32,
}

impl ReceivingLevelScreen {
    pub fn new(tick_count: i32) -> Self {
        ReceivingLevelScreen { base: ScreenBase::default(), tick_count }
    }
}

impl Screen for ReceivingLevelScreen {
    crate::screen_base!();

    fn kind(&self) -> Option<play::Screen> {
        Some(play::Screen::ReceivingLevel { tick_count: self.tick_count })
    }

    fn key_pressed(&mut self, _mc: &mut Play, _ch: char, _key: i32) {}

    fn init(&mut self, _mc: &mut Play) {
        self.base.buttons.clear();
    }

    fn tick(&mut self, mc: &mut Play) {
        self.tick_count += 1;
        mc.tick_connection();
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_dirt_background(&self.base, g, 0);
        let text = tr(mc, "multiplayer.downloadingTerrain");
        self.base.gc.draw_centered_string(g, &text, self.base.width / 2, self.base.height / 2 - 50, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }

    fn is_pause_screen(&self) -> bool {
        false
    }
}
