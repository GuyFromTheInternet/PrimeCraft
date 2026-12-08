//! `AchievementScreen`: the map of achievements over a ground of blocks, dragged with the mouse, each achievement
//! lit if taken, blinking if it can be taken next, dark if not yet; the hovered one's description beside it (Java:
//! `net.minecraft.client.gui.AchievementScreen`).
//!
//! It reads the player's stats ([`crate::stats::PlayStats`]); with none kept (a run with no game folder) every
//! achievement shows as not taken.

use super::GuiGraphics;
use super::screen::{self, Screen, ScreenBase};
use super::small_button::small_button_sized;
use crate::game::play::Play;
use crate::stats::PlayerStats;
use pc_core::{JavaRandom, mth};
use pc_world::block::blocks;
use pc_world::ids::block as tile;
use pc_world::stats::{Stat, achievements, stats};
use std::time::{SystemTime, UNIX_EPOCH};

/// The map's scroll limits, from the achievements' bounds.
fn min_x() -> i32 {
    stats().min_x * 24 - 112
}

fn min_y() -> i32 {
    stats().min_y * 24 - 112
}

fn max_x() -> i32 {
    stats().max_x * 24 - 77
}

fn max_y() -> i32 {
    stats().max_y * 24 - 77
}

/// The player's stats as the screens read them; with none kept, nothing counted.
#[derive(Clone, Copy, Default)]
pub struct StatsView<'a>(Option<&'a PlayerStats>);

impl StatsView<'_> {
    /// `getValue(stat)`.
    pub fn get_value(&self, stat: &Stat) -> i32 {
        self.0.map_or(0, |s| s.get_value(stat))
    }

    /// `hasAchievement(achievement)`.
    pub fn has_achievement(&self, stat: &Stat) -> bool {
        self.0.is_some_and(|s| s.has_achievement(stat))
    }

    /// `hasParent(achievement)`: it has none, or its parent is taken.
    pub fn has_parent(&self, stat: &Stat) -> bool {
        match self.0 {
            Some(s) => s.has_parent(stat),
            None => stats().get_parent(stat).is_none(),
        }
    }
}

/// The player's stats.
pub fn player_stats(mc: &Play) -> StatsView<'_> {
    StatsView(mc.stats.player_stats.as_ref())
}

/// `System.currentTimeMillis()`.
pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// See the module docs.
#[derive(Debug)]
pub struct AchievementScreen {
    base: ScreenBase,
    pub image_width: i32,
    pub image_height: i32,
    x_last_mouse: i32,
    y_last_mouse: i32,
    pub x_scroll_o: f64,
    pub y_scroll_o: f64,
    pub x_scroll: f64,
    pub y_scroll: f64,
    pub x_scroll_goal: f64,
    pub y_scroll_goal: f64,
    drag_state: i32,
}

impl Default for AchievementScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl AchievementScreen {
    /// `new AchievementScreen(stats)`: centred on "Taking Inventory".
    pub fn new() -> Self {
        let (w, h) = (141, 141);
        let open = stats().get_stat(achievements::OPEN_INVENTORY).and_then(Stat::as_achievement);
        let (ax, ay) = open.map_or((0, 0), |a| (a.x, a.y));
        let x = (ax * 24 - w / 2 - 12) as f64;
        let y = (ay * 24 - h / 2) as f64;
        AchievementScreen {
            base: ScreenBase::default(),
            image_width: 256,
            image_height: 202,
            x_last_mouse: 0,
            y_last_mouse: 0,
            x_scroll_o: x,
            y_scroll_o: y,
            x_scroll: x,
            y_scroll: y,
            x_scroll_goal: x,
            y_scroll_goal: y,
            drag_state: 0,
        }
    }

    /// `render`'s part that reads the mouse: dragging the map with the left button.
    pub fn drag(&mut self, mouse_down: bool, xm: i32, ym: i32) {
        if !mouse_down {
            self.drag_state = 0;
            return;
        }
        let xo = (self.base.width - self.image_width) / 2;
        let yo = (self.base.height - self.image_height) / 2;
        let (x0, y0) = (xo + 8, yo + 17);
        if (self.drag_state == 0 || self.drag_state == 1) && xm >= x0 && xm < x0 + 224 && ym >= y0 && ym < y0 + 155 {
            if self.drag_state == 0 {
                self.drag_state = 1;
            } else {
                self.x_scroll -= (xm - self.x_last_mouse) as f64;
                self.y_scroll -= (ym - self.y_last_mouse) as f64;
                self.x_scroll_o = self.x_scroll;
                self.x_scroll_goal = self.x_scroll;
                self.y_scroll_o = self.y_scroll;
                self.y_scroll_goal = self.y_scroll;
            }
            self.x_last_mouse = xm;
            self.y_last_mouse = ym;
        }
        if self.x_scroll_goal < min_x() as f64 {
            self.x_scroll_goal = min_x() as f64;
        }
        if self.y_scroll_goal < min_y() as f64 {
            self.y_scroll_goal = min_y() as f64;
        }
        if self.x_scroll_goal >= max_x() as f64 {
            self.x_scroll_goal = (max_x() - 1) as f64;
        }
        if self.y_scroll_goal >= max_y() as f64 {
            self.y_scroll_goal = (max_y() - 1) as f64;
        }
    }

    /// `renderLabels()`.
    fn render_labels(&self, mc: &Play, g: &mut GuiGraphics<'_>) {
        let xo = (self.base.width - self.image_width) / 2;
        let yo = (self.base.height - self.image_height) / 2;
        g.draw(mc.i18n.get("gui.achievements"), xo + 15, yo + 5, 4210752);
    }

    /// The block at row `row` (counted from the top of the map's ground) of column `column`: sand on top, then dirt,
    /// stone with ores, and bedrock.
    pub fn ground_tile(column: i32, row: i32) -> i32 {
        let mut random = JavaRandom::new(0);
        random.set_seed((1234 + column) as i64);
        random.next_int();
        let depth = random.next_int_bounded(1 + row) + row / 2;
        if depth > 37 || row == 35 {
            tile::UNBREAKABLE
        } else if depth == 22 {
            if random.next_int_bounded(2) == 0 { tile::EMERALD_ORE } else { tile::RED_STONE_ORE }
        } else if depth == 10 {
            tile::IRON_ORE
        } else if depth == 8 {
            tile::COAL_ORE
        } else if depth > 4 {
            tile::ROCK
        } else if depth > 0 {
            tile::DIRT
        } else {
            tile::SAND
        }
    }

    /// `renderMap(xm, ym, a)`: the ground, the lines from each achievement to the one it needs, the achievements,
    /// the window over them, the buttons, and the hovered achievement's description.
    fn render_map(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, a: f32) {
        let ad = a as f64;
        let mut xs = mth::floor_f64(self.x_scroll_o + (self.x_scroll - self.x_scroll_o) * ad);
        let mut ys = mth::floor_f64(self.y_scroll_o + (self.y_scroll - self.y_scroll_o) * ad);
        xs = xs.max(min_x());
        ys = ys.max(min_y());
        if xs >= max_x() {
            xs = max_x() - 1;
        }
        if ys >= max_y() {
            ys = max_y() - 1;
        }
        let x = (self.base.width - self.image_width) / 2;
        let y = (self.base.height - self.image_height) / 2;
        let (x_map, y_map) = (x + 16, y + 17);
        self.base.gc.blit_offset = 0.0;
        g.state(|rs| rs.depth_func_gl(518));
        g.push_matrix();
        g.translate(0.0, 0.0, -200.0);
        g.state(|rs| rs.enable_texture());
        g.disable_lighting();
        g.bind_block_atlas();
        let x_tile = (xs + 288) >> 4;
        let y_tile = (ys + 288) >> 4;
        let x_tile_offs = (xs + 288) % 16;
        let y_tile_offs = (ys + 288) % 16;
        let mut i = 0;
        while i * 16 - y_tile_offs < 155 {
            let br = 0.6 - (y_tile + i) as f32 / 25.0 * 0.3;
            g.color(br, br, br, 1.0);
            let mut j = 0;
            while j * 16 - x_tile_offs < 224 {
                let id = Self::ground_tile(x_tile + j, y_tile + i);
                if let Some(block) = blocks().get(id) {
                    let (bx, by) = (x_map + j * 16 - x_tile_offs, y_map + i * 16 - y_tile_offs);
                    g.blit_block_icon(bx, by, block.get_texture(0), 16, 16, self.base.gc.blit_offset);
                }
                j += 1;
            }
            i += 1;
        }
        g.enable_depth_test();
        g.state(|rs| rs.depth_func_gl(515));
        g.state(|rs| rs.disable_texture());
        let ps = player_stats(mc);
        let now = now_ms();
        let blink = ((now % 600) as f64 / 600.0 * std::f64::consts::PI * 2.0).sin();
        for stat in stats().achievements() {
            let (Some(ach), Some(parent)) = (stat.as_achievement(), stats().get_parent(stat)) else { continue };
            let Some(pa) = parent.as_achievement() else { continue };
            let x1 = ach.x * 24 - xs + 11 + x_map;
            let y1 = ach.y * 24 - ys + 11 + y_map;
            let x2 = pa.x * 24 - xs + 11 + x_map;
            let y2 = pa.y * 24 - ys + 11 + y_map;
            let alpha = if blink > 0.6 { 255 } else { 130 };
            let color = if ps.has_achievement(stat) {
                -9408400
            } else if ps.has_parent(stat) {
                65280 + (alpha << 24)
            } else {
                -16777216
            };
            self.base.gc.fill_row(g, x1, x2, y1, color);
            self.base.gc.fill_column(g, x2, y1, y2, color);
        }
        let mut hovered = None;
        g.push_matrix();
        g.rotate(180.0, 1.0, 0.0, 0.0);
        g.lighting_on();
        g.pop_matrix();
        g.disable_lighting();
        for stat in stats().achievements() {
            let Some(ach) = stat.as_achievement() else { continue };
            let xx = ach.x * 24 - xs;
            let yy = ach.y * 24 - ys;
            if !(xx >= -24 && yy >= -24 && xx <= 224 && yy <= 155) {
                continue;
            }
            let br = if ps.has_achievement(stat) {
                1.0
            } else if ps.has_parent(stat) {
                if blink < 0.6 { 0.6 } else { 0.8 }
            } else {
                0.3
            };
            g.color(br, br, br, 1.0);
            let (x_icon, y_icon) = (x_map + xx, y_map + yy);
            let frame = if ach.has_other_frame() { "achievement/frame_special" } else { "achievement/frame" };
            self.base.gc.blit_sprite(g, frame, x_icon - 2, y_icon - 2, 26, 26);
            if !ps.has_parent(stat) {
                g.color(0.1, 0.1, 0.1, 1.0);
                g.set_item_use_color(false);
            }
            g.enable_lighting();
            g.state(|rs| rs.enable_cull());
            g.render_gui_item(Some(&ach.icon), x_icon + 3, y_icon + 3);
            g.disable_lighting();
            if !ps.has_parent(stat) {
                g.set_item_use_color(true);
            }
            g.color(1.0, 1.0, 1.0, 1.0);
            if xm >= x_map
                && ym >= y_map
                && xm < x_map + 224
                && ym < y_map + 155
                && xm >= x_icon
                && xm <= x_icon + 22
                && ym >= y_icon
                && ym <= y_icon + 22
            {
                hovered = Some(stat);
            }
        }
        g.disable_depth_test();
        g.enable_blend();
        g.color(1.0, 1.0, 1.0, 1.0);
        let (iw, ih) = (self.image_width, self.image_height);
        self.base.gc.blit_image(g, "/textures/gui/achievement/window.png", iw, ih, 0, 0, x, y, iw, ih);
        g.pop_matrix();
        self.base.gc.blit_offset = 0.0;
        g.state(|rs| rs.depth_func_gl(515));
        g.disable_depth_test();
        g.state(|rs| rs.enable_texture());
        screen::screen_render(&mut self.base, mc, g, xm, ym);
        if let Some(stat) = hovered {
            self.render_tooltip(mc, g, stat, xm, ym);
        }
        g.enable_depth_test();
        g.enable_lighting();
        g.lighting_off();
    }

    /// The hovered achievement's name and description, or what it needs first.
    fn render_tooltip(&self, mc: &Play, g: &mut GuiGraphics<'_>, stat: &Stat, xm: i32, ym: i32) {
        let Some(ach) = stat.as_achievement() else { return };
        let ps = player_stats(mc);
        let name = stat.get_name(&mc.i18n);
        let key = pc_platform::keys::key_name(mc.options.key(crate::options::Options::KEY_INVENTORY));
        let desc = ach.get_description(&mc.i18n, &key);
        let (xt, yt) = (xm + 12, ym - 4);
        let gc = self.base.gc;
        if ps.has_parent(stat) {
            let w = g.font.width(&name).max(120);
            let mut h = g.font.get_word_wrap_height(&desc, w);
            if ps.has_achievement(stat) {
                h += 12;
            }
            gc.fill_gradient(g, xt - 3, yt - 3, xt + w + 3, yt + h + 3 + 12, -1073741824, -1073741824);
            g.draw_word_wrap(&desc, xt, yt + 12, w, -6250336);
            if ps.has_achievement(stat) {
                g.draw_shadow(mc.i18n.get("achievement.taken"), xt, yt + h + 4, -7302913);
            }
        } else {
            let w = g.font.width(&name).max(120);
            let parent = stats().get_parent(stat).map(|p| p.get_name(&mc.i18n)).unwrap_or_default();
            let s = mc.i18n.get_with("achievement.requires", &[&parent]);
            let h = g.font.get_word_wrap_height(&s, w);
            gc.fill_gradient(g, xt - 3, yt - 3, xt + w + 3, yt + h + 12 + 3, -1073741824, -1073741824);
            g.draw_word_wrap(&s, xt, yt + 12, w, -9416624);
        }
        let color = match (ps.has_parent(stat), ach.has_other_frame()) {
            (true, true) => -128,
            (true, false) => -1,
            (false, true) => -8355776,
            (false, false) => -8355712,
        };
        g.draw_shadow(&name, xt, yt, color);
    }
}

impl Screen for AchievementScreen {
    crate::screen_base!();

    fn init(&mut self, mc: &mut Play) {
        self.base.buttons.clear();
        let (w, h) = (self.base.width, self.base.height);
        self.base.buttons.push(small_button_sized(1, w / 2 + 24, h / 2 + 74, 80, 20, mc.i18n.get("gui.done")));
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        if self.base.buttons[button].id == 1 {
            mc.open_screen(None);
            mc.grab_mouse();
        }
    }

    fn key_pressed(&mut self, mc: &mut Play, ch: char, key: i32) {
        if key == mc.options.key(crate::options::Options::KEY_INVENTORY) {
            mc.open_screen(None);
            mc.grab_mouse();
        } else {
            screen::screen_key_pressed(mc, ch, key);
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, a: f32) {
        self.drag(mc.mouse_down[0], xm, ym);
        screen::render_background(&self.base, mc, g, 0);
        self.render_map(mc, g, xm, ym, a);
        g.disable_lighting();
        g.disable_depth_test();
        self.render_labels(mc, g);
        g.enable_lighting();
        g.enable_depth_test();
    }

    fn tick(&mut self, _mc: &mut Play) {
        self.x_scroll_o = self.x_scroll;
        self.y_scroll_o = self.y_scroll;
        let xd = self.x_scroll_goal - self.x_scroll;
        let yd = self.y_scroll_goal - self.y_scroll;
        if xd * xd + yd * yd < 4.0 {
            self.x_scroll += xd;
            self.y_scroll += yd;
        } else {
            self.x_scroll += xd * 0.85;
            self.y_scroll += yd * 0.85;
        }
    }

    fn is_pause_screen(&self) -> bool {
        true
    }
}
