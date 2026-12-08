//! `LevelConflictScreen`: another copy of the game took the world's session lock, and this one quit the world (Java:
//! `net.minecraft.client.gui.LevelConflictScreen`).
//!
//! b1.7.3 opened it when saving found the session lock changed under it. The port's world belongs to its server,
//! which checks the lock and stops saving on a conflict, but does not tell the client yet (a seam between WP11's server
//! and the connection). Once it does, the client opens this screen through [`crate::gui::level_conflict_screen`].

use super::button::Button;
use super::screen::{self, Screen, ScreenBase};
use super::{GuiGraphics, tr};
use crate::game::play::Play;

/// See the module docs.
#[derive(Debug, Default)]
pub struct LevelConflictScreen {
    base: ScreenBase,
    frame: i32,
}

impl Screen for LevelConflictScreen {
    crate::screen_base!();

    fn tick(&mut self, _mc: &mut Play) {
        self.frame += 1;
    }

    fn init(&mut self, mc: &mut Play) {
        let (w, h) = (self.base.width, self.base.height);
        self.base.buttons.clear();
        self.base.buttons.push(Button::new(0, w / 2 - 100, h / 4 + 120 + 12, tr(mc, "gui.toMenu")));
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        let button = &self.base.buttons[button];
        if button.active && button.id == 0 {
            mc.open_title_screen();
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        let (w, h) = (self.base.width, self.base.height);
        let gc = &self.base.gc;
        gc.draw_centered_string(g, &tr(mc, "levelConflict.title"), w / 2, h / 4 - 60 + 20, 16777215);
        for (key, dy) in [("levelConflict.line1", 0), ("levelConflict.line2", 18), ("levelConflict.line3", 27)] {
            gc.draw_string(g, &tr(mc, key), w / 2 - 140, h / 4 - 60 + 60 + dy, 10526880);
        }
        gc.draw_string(g, &tr(mc, "levelConflict.line4"), w / 2 - 140, h / 4 - 60 + 60 + 45, 10526880);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
