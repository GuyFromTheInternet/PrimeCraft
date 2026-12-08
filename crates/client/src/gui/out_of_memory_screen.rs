//! `OutOfMemoryScreen`: the game ran out of memory and quit the world (Java:
//! `net.minecraft.client.gui.OutOfMemoryScreen`).
//!
//! b1.7.3 opened it when the JVM threw `OutOfMemoryError`. A Rust process that cannot allocate stops, so nothing opens
//! it; it is ported for completeness, through [`crate::gui::out_of_memory_screen`].

use super::screen::{self, Screen, ScreenBase};
use super::{GuiGraphics, tr};
use crate::game::play::Play;

/// The lines under the title and how far below the first each one is.
const LINES: [(&str, i32); 7] = [
    ("outOfMemory.line1", 0),
    ("outOfMemory.line2", 18),
    ("outOfMemory.line3", 27),
    ("outOfMemory.line4", 36),
    ("outOfMemory.line5", 45),
    ("outOfMemory.line6", 63),
    ("outOfMemory.line7", 81),
];

/// See the module docs.
#[derive(Debug, Default)]
pub struct OutOfMemoryScreen {
    base: ScreenBase,
    tick_count: i32,
}

impl Screen for OutOfMemoryScreen {
    crate::screen_base!();

    fn tick(&mut self, _mc: &mut Play) {
        self.tick_count += 1;
    }

    fn init(&mut self, _mc: &mut Play) {}

    fn button_clicked(&mut self, _mc: &mut Play, _button: usize) {}

    fn key_pressed(&mut self, _mc: &mut Play, _ch: char, _key: i32) {}

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        let (w, h) = (self.base.width, self.base.height);
        let gc = &self.base.gc;
        gc.draw_centered_string(g, &tr(mc, "outOfMemory.title"), w / 2, h / 4 - 60 + 20, 16777215);
        for (key, dy) in LINES {
            gc.draw_string(g, &tr(mc, key), w / 2 - 140, h / 4 - 60 + 60 + dy, 10526880);
        }
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
