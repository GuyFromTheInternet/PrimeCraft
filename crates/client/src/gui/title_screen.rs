//! `TitleScreen`: the screen the game opens on, with the logo, a splash, and the ways to the worlds, the servers, the
//! texture packs and the options (Java: `net.minecraft.client.title.TitleScreen`).
//!
//! The splashes are the lines of `/title/splashes.txt`. That file is Mojang's and is not in this repository: the
//! client reads it only where the reference textures are switched on ([`Play::splashes`]), and without it the screen
//! says "missingno", as Java's did when it could not read the file. The date's splashes (Notch's birthday, Christmas)
//! come in place of the file's, as in Java.

use super::button::Button;
use super::screen::{self, Screen, ScreenBase};
use super::tr;
use super::{GuiGraphics, join_multiplayer_screen, options_screen, select_world_screen, texture_pack_select_screen};
use crate::game::play::Play;
use chrono::Datelike;
use pc_core::{JavaRandom, mth};

/// The logo's width, which centres it (`logoWidth`); its image is 310 wide.
const LOGO_WIDTH: i32 = 274;

/// See the module docs.
#[derive(Debug, Default)]
pub struct TitleScreen {
    base: ScreenBase,
    /// `vo`: the ticks it has been open.
    vo: f32,
    splash: String,
}

impl TitleScreen {
    /// `new TitleScreen()`: a splash drawn from `splashes` by a random seeded from the clock, as Java's static
    /// `new Random()` was; "missingno" when there are none.
    pub fn new(splashes: &[String]) -> Self {
        let mut splash = "missingno".to_string();
        if !splashes.is_empty() {
            let mut random = JavaRandom::new(clock_seed());
            splash = splashes[random.next_int_bounded(splashes.len() as i32) as usize].clone();
        }
        TitleScreen { base: ScreenBase::default(), vo: 0.0, splash }
    }

    /// The splash on show.
    pub fn splash(&self) -> &str {
        &self.splash
    }
}

/// A seed from the clock, for the randoms Java made with `new Random()`, which only the look of the menus reads.
pub fn clock_seed() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64)
}

/// The lines of a splashes file as `TitleScreen` read them: UTF-8 (as Java's reader decoded it), each line trimmed,
/// the empty ones left out.
pub fn read_splashes(bytes: &[u8]) -> Vec<String> {
    let text = pc_core::java::decode_utf8(bytes);
    let mut lines = Vec::new();
    // `BufferedReader.readLine`: a line ends at "\n", "\r" or "\r\n".
    for line in text.split('\n').flat_map(|l| l.split('\r')) {
        let s = line.trim_matches(|c: char| c <= ' ');
        if !s.is_empty() {
            lines.push(s.to_string());
        }
    }
    lines
}

impl Screen for TitleScreen {
    crate::screen_base!();

    fn tick(&mut self, _mc: &mut Play) {
        self.vo += 1.0;
    }

    fn key_pressed(&mut self, _mc: &mut Play, _ch: char, _key: i32) {}

    fn init(&mut self, mc: &mut Play) {
        let today = chrono::Local::now();
        let (month, day) = (today.month(), today.day());
        if month == 11 && day == 9 {
            self.splash = "Happy birthday, ez!".into();
        } else if month == 6 && day == 1 {
            self.splash = "Happy birthday, Notch!".into();
        } else if month == 12 && day == 24 {
            self.splash = "Merry X-mas!".into();
        } else if month == 1 && day == 1 {
            self.splash = "Happy new year!".into();
        }
        let (w, h) = (self.base.width, self.base.height);
        let y = h / 4 + 48;
        let b = &mut self.base.buttons;
        b.push(Button::new(1, w / 2 - 100, y, tr(mc, "menu.singleplayer")));
        b.push(Button::new(2, w / 2 - 100, y + 24, tr(mc, "menu.multiplayer")));
        b.push(Button::new(3, w / 2 - 100, y + 48, tr(mc, "menu.mods")));
        b.push(Button::sized(0, w / 2 - 100, y + 72 + 12, 98, 20, tr(mc, "menu.options")));
        b.push(Button::sized(4, w / 2 + 2, y + 72 + 12, 98, 20, tr(mc, "menu.quit")));
        // b1.7.3 greyed out Multiplayer with no user; there is always one.
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        match self.base.buttons[button].id {
            0 => mc.open_screen_with_parent(options_screen::OptionsScreen::with_parent),
            1 => mc.open_screen_with_parent(|p| Box::new(select_world_screen::SelectWorldScreen::new(Some(p)))),
            2 => mc.open_screen_with_parent(|p| Box::new(join_multiplayer_screen::JoinMultiplayerScreen::new(Some(p)))),
            3 => mc.open_screen_with_parent(|p| {
                Box::new(texture_pack_select_screen::TexturePackSelectScreen::new(Some(p)))
            }),
            4 => mc.stop_requested = true,
            _ => {}
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        let (w, h) = (self.base.width, self.base.height);
        let xo = w / 2 - LOGO_WIDTH / 2;
        let yo = 30;
        g.color(1.0, 1.0, 1.0, 1.0);
        self.base.gc.blit_image(g, "/textures/gui/title/minecraft.png", 310, 44, 0, 0, xo, yo, 310, 44);
        g.push_matrix();
        g.translate((w / 2 + 90) as f32, 70.0, 0.0);
        g.rotate(-20.0, 0.0, 0.0, 1.0);
        let millis = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let turn = (millis % 1000) as f32 / 1000.0 * std::f32::consts::PI * 2.0;
        let mut ss = 1.8 - (mth::sin(turn) * 0.1).abs();
        ss = ss * 100.0 / (g.font.width(&self.splash) + 32) as f32;
        g.scale(ss, ss, ss);
        self.base.gc.draw_centered_string(g, &self.splash, 0, -8, 16776960);
        g.pop_matrix();
        self.base.gc.draw_string(g, "Minecraft Beta 1.7.3", 2, 2, 5263440);
        let str = "Copyright Mojang AB. Do not distribute.";
        self.base.gc.draw_string(g, str, w - g.font.width(str) - 2, h - 10, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }

    fn is_title_screen(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splashes_are_trimmed_lines() {
        let lines = read_splashes(b"  One \r\nTwo\n\n\rThree\t\n \n");
        assert_eq!(lines, ["One", "Two", "Three"]);
        assert_eq!(TitleScreen::new(&[]).splash(), "missingno");
        assert_eq!(TitleScreen::new(&["Only".to_string()]).splash(), "Only");
    }
}
