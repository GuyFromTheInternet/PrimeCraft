//! `RenameWorldScreen`: a world's name, to change (Java: `net.minecraft.client.gui.RenameWorldScreen`). The new name
//! goes into the world's `level.dat`; its folder stays.

use super::button::Button;
use super::create_world_screen::java_trim;
use super::screen::{self, Screen, ScreenBase};
use super::text_box::TextBox;
use super::{GuiGraphics, tr};
use crate::game::play::{Play, WindowRequest};
use pc_storage::LevelStorageSource;

/// See the module docs.
#[derive(Debug)]
pub struct RenameWorldScreen {
    base: ScreenBase,
    last_screen: Option<Box<dyn Screen>>,
    name_box: TextBox,
    level_id: String,
}

impl RenameWorldScreen {
    /// `new RenameWorldScreen(lastScreen, levelId)`.
    pub fn new(last_screen: Option<Box<dyn Screen>>, level_id: String) -> Self {
        RenameWorldScreen {
            base: ScreenBase::default(),
            last_screen,
            name_box: TextBox::new(0, 0, 200, 20, ""),
            level_id,
        }
    }

    /// The name box, as init made it.
    pub fn text_boxes(&self) -> [&TextBox; 1] {
        [&self.name_box]
    }
}

impl Screen for RenameWorldScreen {
    crate::screen_base!();

    fn tick(&mut self, _mc: &mut Play) {
        self.name_box.tick();
    }

    fn init(&mut self, mc: &mut Play) {
        mc.window_requests.push(WindowRequest::KeyRepeat(true));
        let (w, h) = (self.base.width, self.base.height);
        self.base.buttons.clear();
        self.base.buttons.push(Button::new(0, w / 2 - 100, h / 4 + 96 + 12, tr(mc, "selectWorld.renameButton")));
        self.base.buttons.push(Button::new(1, w / 2 - 100, h / 4 + 120 + 12, tr(mc, "gui.cancel")));
        // Java failed on a world without a `level.dat`; the box is then empty.
        let level_data = mc.level_source.as_ref().and_then(|s| s.get_data_tag_for(&self.level_id));
        let msg = level_data.map(|d| d.get_level_name().to_string()).unwrap_or_default();
        self.name_box = TextBox::new(w / 2 - 100, 60, 200, 20, msg);
        self.name_box.focused = true;
        self.name_box.set_max_length(32);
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
                if let Some(source) = &mc.level_source {
                    source.rename_level(&self.level_id, java_trim(self.name_box.get_text()));
                }
                mc.open_screen(self.last_screen.take());
            }
            _ => {}
        }
    }

    fn key_pressed(&mut self, mc: &mut Play, ch: char, key: i32) {
        // Tab has no other box to go to.
        self.name_box.key_pressed(ch, key);
        self.base.buttons[0].active = !java_trim(self.name_box.get_text()).is_empty();
        if ch == '\r' {
            self.button_clicked(mc, 0);
        }
    }

    fn mouse_clicked(&mut self, mc: &mut Play, x: i32, y: i32, button_num: i32) {
        for i in screen::screen_mouse_clicked(&mut self.base, mc, x, y, button_num) {
            self.button_clicked(mc, i);
        }
        self.name_box.mouse_clicked(x, y, button_num);
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        let (w, h) = (self.base.width, self.base.height);
        let title = tr(mc, "selectWorld.renameTitle");
        self.base.gc.draw_centered_string(g, &title, w / 2, h / 4 - 60 + 20, 16777215);
        self.base.gc.draw_string(g, &tr(mc, "selectWorld.enterName"), w / 2 - 100, 47, 10526880);
        self.name_box.render(g);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
