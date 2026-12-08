//! `PauseScreen`: the game menu Escape opens, which stops a singleplayer world (Java:
//! `net.minecraft.client.gui.PauseScreen`).
//!
//! "Save and quit to title" (or "Disconnect" on another's server) leaves the level ([`Play::leave_level`]).
//! b1.7.3's singleplayer showed "Saving level..." while the paused level saved its chunks a few at a time
//! (`level.pauseSave`); the integrated server saves its own world, so the notice shows for the first second only, as
//! it did when nothing was left to save.

use super::GuiGraphics;
use super::button::Button;
use super::screen::{self, Screen, ScreenBase};
use crate::game::play::{self, Play};
use pc_core::mth;

/// See the module docs.
#[derive(Debug, Default)]
pub struct PauseScreen {
    base: ScreenBase,
    save_step: i32,
    visible_time: i32,
}

impl Screen for PauseScreen {
    crate::screen_base!();

    fn kind(&self) -> Option<play::Screen> {
        Some(play::Screen::Pause)
    }

    fn init(&mut self, mc: &mut Play) {
        self.save_step = 0;
        let (w, h) = (self.base.width, self.base.height);
        let b = &mut self.base.buttons;
        b.clear();
        let yo = -16;
        b.push(Button::new(1, w / 2 - 100, h / 4 + 120 + yo, mc.i18n.get("menu.returnToMenu")));
        // b1.7.3 asked `isOnline()`: a level of another's server. The client's own server is singleplayer's world.
        if !mc.singleplayer {
            b[0].msg = mc.i18n.get("menu.disconnect").to_string();
        }
        b.push(Button::new(4, w / 2 - 100, h / 4 + 24 + yo, mc.i18n.get("menu.returnToGame")));
        b.push(Button::new(0, w / 2 - 100, h / 4 + 96 + yo, mc.i18n.get("menu.options")));
        b.push(Button::sized(5, w / 2 - 100, h / 4 + 48 + yo, 98, 20, mc.i18n.get("gui.achievements")));
        b.push(Button::sized(6, w / 2 + 2, h / 4 + 48 + yo, 98, 20, mc.i18n.get("gui.stats")));
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        let id = self.base.buttons[button].id;
        if id == 0 {
            // `new OptionsScreen(this, options)`: WP19b's.
            if let Some(make) = super::OPTIONS_SCREEN {
                mc.open_screen_with_parent(make);
            }
        }
        if id == 1 {
            mc.leave_level(true);
        }
        if id == 4 {
            mc.open_screen(None);
            mc.grab_mouse();
        }
        if id == 5 {
            mc.open_screen(Some(super::achievement_screen()));
        }
        if id == 6 {
            mc.open_screen_with_parent(super::statistics_screen);
        }
    }

    fn tick(&mut self, _mc: &mut Play) {
        self.visible_time += 1;
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        // `!level.pauseSave(saveStep++)`: the integrated server saves its own world.
        self.save_step += 1;
        let is_saving = false;
        if is_saving || self.visible_time < 20 {
            let mut col = (self.visible_time % 10) as f32 + a;
            col /= 10.0;
            col = mth::sin(col * std::f32::consts::PI * 2.0) * 0.2 + 0.8;
            let br = (255.0 * col) as i32;
            let notice = mc.i18n.get("menu.savingLevelNotice");
            self.base.gc.draw_string(g, notice, 8, self.base.height - 16, br << 16 | br << 8 | br);
        }
        self.base.gc.draw_centered_string(g, mc.i18n.get("menu.game"), self.base.width / 2, 40, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
