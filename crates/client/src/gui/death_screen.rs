//! `DeathScreen`: "You died!", the score, and the buttons to respawn or go to the title screen (Java:
//! `net.minecraft.client.gui.DeathScreen`). It does not pause the world.

use super::GuiGraphics;
use super::button::Button;
use super::screen::{self, Screen, ScreenBase};
use crate::game::play::{self, Play};
use pc_world::entity::player::Player;

/// See the module docs.
#[derive(Debug, Default)]
pub struct DeathScreen {
    base: ScreenBase,
}

impl Screen for DeathScreen {
    crate::screen_base!();

    fn kind(&self) -> Option<play::Screen> {
        Some(play::Screen::Death)
    }

    fn init(&mut self, mc: &mut Play) {
        let (w, h) = (self.base.width, self.base.height);
        let b = &mut self.base.buttons;
        b.clear();
        b.push(Button::new(1, w / 2 - 100, h / 4 + 72, mc.i18n.get("deathScreen.respawn")));
        b.push(Button::new(2, w / 2 - 100, h / 4 + 96, mc.i18n.get("deathScreen.titleScreen")));
        // b1.7.3 greyed the second out with no user; there is always one.
    }

    fn key_pressed(&mut self, _mc: &mut Play, _ch: char, _key: i32) {}

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        let id = self.base.buttons[button].id;
        if id == 1 {
            mc.with_player(|p, cl| Player::respawn(p, &mut cl.level));
            mc.open_screen(None);
        }
        if id == 2 {
            mc.leave_level(false);
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        let (w, h) = (self.base.width, self.base.height);
        self.base.gc.fill_gradient(g, 0, 0, w, h, 1615855616, -1602211792);
        g.push_matrix();
        g.scale(2.0, 2.0, 2.0);
        self.base.gc.draw_centered_string(g, mc.i18n.get("deathScreen.title"), w / 2 / 2, 30, 16777215);
        g.pop_matrix();
        let score = mc.player_ref().map_or(0, |p| p.get_score());
        let text = mc.i18n.get_with("deathScreen.score", &[&score.to_string()]);
        self.base.gc.draw_centered_string(g, &text, w / 2, 100, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }

    fn is_pause_screen(&self) -> bool {
        false
    }
}
