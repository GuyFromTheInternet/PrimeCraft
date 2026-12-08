//! `CreateWorldScreen`: a new world's name and seed (Java: `net.minecraft.client.gui.CreateWorldScreen`).
//!
//! The world's folder is its name with the characters a file name may not hold made `_`, "World" for no name, and
//! `-` added until no world has that folder. The seed is the number typed (0 counts as none), the text's
//! `String.hashCode` for anything else, or a random one for nothing.

use super::button::Button;
use super::screen::{self, Screen, ScreenBase};
use super::text_box::TextBox;
use super::title_screen::clock_seed;
use super::{GuiGraphics, tr};
use crate::game::play::{Play, WindowRequest};
use pc_core::JavaRandom;
use pc_storage::LevelStorageSource;
use pc_world::shared_constants;

/// See the module docs.
#[derive(Debug)]
pub struct CreateWorldScreen {
    base: ScreenBase,
    last_screen: Option<Box<dyn Screen>>,
    name_box: TextBox,
    seed_box: TextBox,
    result_folder: String,
    /// `done`: the world was made; a second click does nothing.
    done: bool,
}

impl CreateWorldScreen {
    /// `new CreateWorldScreen(lastScreen)`.
    pub fn new(last_screen: Option<Box<dyn Screen>>) -> Self {
        CreateWorldScreen {
            base: ScreenBase::default(),
            last_screen,
            name_box: TextBox::new(0, 0, 200, 20, ""),
            seed_box: TextBox::new(0, 0, 200, 20, ""),
            result_folder: String::new(),
            done: false,
        }
    }

    /// The name and seed boxes, as init made them.
    pub fn text_boxes(&self) -> [&TextBox; 2] {
        [&self.name_box, &self.seed_box]
    }

    /// The folder the world will be made in.
    pub fn result_folder(&self) -> &str {
        &self.result_folder
    }

    /// `updateResultFolder()`.
    fn update_result_folder(&mut self, mc: &Play) {
        self.result_folder = java_trim(self.name_box.get_text()).to_string();
        for ch in shared_constants::ILLEGAL_FILE_CHARACTERS {
            self.result_folder = self.result_folder.replace(ch, "_");
        }
        if self.result_folder.is_empty() {
            self.result_folder = "World".into();
        }
        self.result_folder = get_unique_level_name(mc.level_source.as_ref(), &self.result_folder);
    }
}

/// `getUniqueLevelName(levelStorageSource, levelId)`: `level_id` with `-` added until no world has that folder.
/// Without a game folder there are no worlds, and the name stays.
pub fn get_unique_level_name(source: Option<&impl LevelStorageSource>, level_id: &str) -> String {
    let mut level_id = level_id.to_string();
    let Some(source) = source else { return level_id };
    while source.get_data_tag_for(&level_id).is_some() {
        level_id.push('-');
    }
    level_id
}

/// `String.trim()`: the characters up to a space off both ends.
pub fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// The seed for the text typed in the seed box: a random one for none, the number typed (0 counts as none), or the
/// text's `String.hashCode`.
pub fn seed_for(text: &str, random_seed: i64) -> i64 {
    let mut seed = random_seed;
    if !text.is_empty() {
        match pc_core::java::parse_long(text) {
            Some(parse_long) => {
                if parse_long != 0 {
                    seed = parse_long;
                }
            }
            None => seed = i64::from(pc_core::java::string_hash(text)),
        }
    }
    seed
}

impl Screen for CreateWorldScreen {
    crate::screen_base!();

    fn tick(&mut self, _mc: &mut Play) {
        self.name_box.tick();
        self.seed_box.tick();
    }

    fn init(&mut self, mc: &mut Play) {
        mc.window_requests.push(WindowRequest::KeyRepeat(true));
        let (w, h) = (self.base.width, self.base.height);
        self.base.buttons.clear();
        self.base.buttons.push(Button::new(0, w / 2 - 100, h / 4 + 96 + 12, tr(mc, "selectWorld.create")));
        self.base.buttons.push(Button::new(1, w / 2 - 100, h / 4 + 120 + 12, tr(mc, "gui.cancel")));
        self.name_box = TextBox::new(w / 2 - 100, 60, 200, 20, tr(mc, "selectWorld.newWorld"));
        self.name_box.focused = true;
        self.name_box.set_max_length(32);
        self.seed_box = TextBox::new(w / 2 - 100, 116, 200, 20, "");
        self.update_result_folder(mc);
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
                mc.open_screen(None);
                if self.done {
                    return;
                }
                self.done = true;
                let seed = seed_for(self.seed_box.get_text(), JavaRandom::new(clock_seed()).next_long());
                // `gameMode = new SurvivalMode(minecraft)`: the server says which game mode the player has.
                mc.select_level(&self.result_folder, self.name_box.get_text(), seed);
                mc.open_screen(None);
            }
            _ => {}
        }
    }

    fn key_pressed(&mut self, mc: &mut Play, ch: char, key: i32) {
        let tab =
            if self.name_box.focused { self.name_box.key_pressed(ch, key) } else { self.seed_box.key_pressed(ch, key) };
        if tab {
            self.focus_next_box();
        }
        if ch == '\r' {
            self.button_clicked(mc, 0);
        }
        self.base.buttons[0].active = !self.name_box.get_text().is_empty();
        self.update_result_folder(mc);
    }

    fn mouse_clicked(&mut self, mc: &mut Play, x: i32, y: i32, button_num: i32) {
        for i in screen::screen_mouse_clicked(&mut self.base, mc, x, y, button_num) {
            self.button_clicked(mc, i);
        }
        self.name_box.mouse_clicked(x, y, button_num);
        self.seed_box.mouse_clicked(x, y, button_num);
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        let (w, h) = (self.base.width, self.base.height);
        let gc = &self.base.gc;
        gc.draw_centered_string(g, &tr(mc, "selectWorld.create"), w / 2, h / 4 - 60 + 20, 16777215);
        gc.draw_string(g, &tr(mc, "selectWorld.enterName"), w / 2 - 100, 47, 10526880);
        let folder = format!("{} {}", tr(mc, "selectWorld.resultFolder"), self.result_folder);
        gc.draw_string(g, &folder, w / 2 - 100, 85, 10526880);
        gc.draw_string(g, &tr(mc, "selectWorld.enterSeed"), w / 2 - 100, 104, 10526880);
        gc.draw_string(g, &tr(mc, "selectWorld.seedInfo"), w / 2 - 100, 140, 10526880);
        self.name_box.render(g);
        self.seed_box.render(g);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }

    fn focus_next_box(&mut self) {
        if self.name_box.focused {
            self.name_box.set_focus(false);
            self.seed_box.set_focus(true);
        } else {
            self.name_box.set_focus(true);
            self.seed_box.set_focus(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_as_java_read_them() {
        assert_eq!(seed_for("", 99), 99);
        assert_eq!(seed_for("0", 99), 99);
        assert_eq!(seed_for("-5", 99), -5);
        assert_eq!(seed_for("glacier", 99), i64::from(pc_core::java::string_hash("glacier")));
        assert_eq!(seed_for(" 5", 99), i64::from(pc_core::java::string_hash(" 5")));
    }

    #[test]
    fn folders_lose_what_a_file_name_may_not_hold() {
        let mut screen = CreateWorldScreen::new(None);
        let mc = Play::new(crate::user::User::new("Tester"), true);
        screen.name_box.set_text("  My: <World>?  ");
        screen.update_result_folder(&mc);
        assert_eq!(screen.result_folder(), "My_ _World__");
        screen.name_box.set_text("   ");
        screen.update_result_folder(&mc);
        assert_eq!(screen.result_folder(), "World");
    }
}
