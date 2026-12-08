//! `AchievementPopup`: the toast that slides down at the top right when an achievement is taken, or that stays open
//! with how to take "Taking Inventory" (Java: `net.minecraft.client.gui.AchievementPopup`).
//!
//! What it shows comes from the stats ([`crate::stats::PlayStats`]): each achievement unlocked (`popup`), and while
//! "Taking Inventory" is not taken, its hint (`popupDescription`); play hands them over each tick
//! ([`AchievementPopup::take_from`]).

use super::achievement_screen::now_ms;
use super::gui_component::GuiComponent;
use super::gui_graphics::GuiGraphics;
use super::screen_size_calculator::ScreenSizeCalculator;
use crate::game::play::Play;
use crate::stats::PlayStats;
use pc_world::locale::I18n;
use pc_world::stats::{Stat, achievement};

/// See the module docs.
#[derive(Debug, Default)]
pub struct AchievementPopup {
    pub gc: GuiComponent,
    width: i32,
    height: i32,
    title: String,
    text: String,
    achievement: Option<&'static Stat>,
    /// `startTime`: when it opened, in milliseconds; 0 when closed.
    start_time: i64,
    stays_open: bool,
}

impl AchievementPopup {
    /// `popup(achievement)`: "Achievement get!" over its name, for three seconds.
    pub fn popup(&mut self, i18n: &I18n, achievement: &'static Stat) {
        self.title = i18n.get(achievement::GET_KEY).to_string();
        self.text = achievement.get_name(i18n);
        self.start_time = now_ms();
        self.achievement = Some(achievement);
        self.stays_open = false;
    }

    /// `popupDescription(achievement)`: its description, held open.
    pub fn popup_description(&mut self, i18n: &I18n, achievement: &'static Stat, inventory_key: &str) {
        self.title = achievement.get_name(i18n);
        self.text = achievement.as_achievement().map(|a| a.get_description(i18n, inventory_key)).unwrap_or_default();
        self.start_time = now_ms() - 2500;
        self.achievement = Some(achievement);
        self.stays_open = true;
    }

    /// The achievements just unlocked, each popped up in turn (the last stays, as Java's calls overwrote each other),
    /// then the inventory's hint while it is wanted.
    pub fn take_from(&mut self, stats: &mut PlayStats, i18n: &I18n, inventory_key: &str) {
        while let Some(a) = stats.unlocked.pop_front() {
            self.popup(i18n, a);
        }
        if let Some(hint) = stats.hint {
            self.popup_description(i18n, hint, inventory_key);
        }
    }

    /// Whether it shows, and what: its title and text.
    pub fn showing(&self) -> Option<(&str, &str)> {
        (self.achievement.is_some() && self.start_time != 0).then_some((&self.title, &self.text))
    }

    /// `render()`: sliding in for the first sixth of its three seconds and out in the last, or held open.
    pub fn render(&mut self, mc: &Play, g: &mut GuiGraphics<'_>) {
        let Some(achievement) = self.achievement else { return };
        if self.start_time == 0 {
            return;
        }
        let time = (now_ms() - self.start_time) as f64 / 3000.0;
        if !self.stays_open && (time < 0.0 || time > 1.0) {
            self.start_time = 0;
            return;
        }
        let ssc = ScreenSizeCalculator::new(mc.gui_scale(), mc.width, mc.height);
        self.width = ssc.get_width();
        self.height = ssc.get_height();
        g.clear_depth();
        g.disable_depth_test();
        g.depth_mask(false);
        let mut offs = time * 2.0;
        if offs > 1.0 {
            offs = 2.0 - offs;
        }
        offs *= 4.0;
        offs = 1.0 - offs;
        if offs < 0.0 {
            offs = 0.0;
        }
        offs *= offs;
        offs *= offs;
        let x = self.width - 160;
        let y = -((offs * 36.0) as i32);
        g.color(1.0, 1.0, 1.0, 1.0);
        g.state(|rs| rs.enable_texture());
        g.disable_lighting();
        self.gc.blit_sprite(g, "achievement/toast", x, y, 160, 32);
        if self.stays_open {
            g.draw_word_wrap(&self.text, x + 30, y + 7, 120, -1);
        } else {
            g.draw(&self.title, x + 30, y + 7, -256);
            g.draw(&self.text, x + 30, y + 18, -1);
        }
        g.push_matrix();
        g.rotate(180.0, 1.0, 0.0, 0.0);
        g.lighting_on();
        g.pop_matrix();
        g.disable_lighting();
        g.enable_lighting();
        if let Some(a) = achievement.as_achievement() {
            g.render_gui_item(Some(&a.icon), x + 8, y + 8);
        }
        g.disable_lighting();
        g.depth_mask(true);
        g.enable_depth_test();
    }
}
