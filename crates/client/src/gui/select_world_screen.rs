//! `SelectWorldScreen`: the worlds in the game folder's `saves/`, the last played first, and the buttons to play,
//! rename, delete and make one (Java: `net.minecraft.client.gui.SelectWorldScreen`).
//!
//! The list comes from [`Play::level_source`]; without a game folder it is empty. Playing a world asks the client to
//! open it ([`Play::select_level`]). Deleting asks first ([`ConfirmScreen`]).
//!
//! Each row shows the world's name, its folder, when it was last played and its size. Java wrote the date with the
//! machine's locale (`new SimpleDateFormat()`); here it follows the game's language, as the numbers do: Russian
//! writes "06.12.2025, 08:46" and English "12/6/25, 8:46 AM", as JDK 25 writes them for those locales.

use super::button::Button;
use super::confirm_screen::ConfirmScreen;
use super::create_world_screen::CreateWorldScreen;
use super::gui_component::GuiComponent;
use super::rename_world_screen::RenameWorldScreen;
use super::screen::{self, Screen, ScreenBase};
use super::scrolled_selection_list::{ListItems, ScrolledSelectionList};
use super::{GuiGraphics, tr};
use crate::game::play::Play;
use chrono::{Local, TimeZone};
use pc_storage::{LevelStorageSource, LevelSummary};
use pc_world::locale::I18n;

/// The buttons' places in `buttons`: `bSelect`, `bRename` and `bDelete`.
const B_SELECT: usize = 0;
const B_RENAME: usize = 1;
const B_DELETE: usize = 2;

/// See the module docs.
#[derive(Debug)]
pub struct SelectWorldScreen {
    base: ScreenBase,
    last_screen: Option<Box<dyn Screen>>,
    title: String,
    /// `done`: a world was chosen; a second click does nothing.
    done: bool,
    selected_world: i32,
    levels: Vec<LevelSummary>,
    worlds_list: ScrolledSelectionList,
    world_text: String,
    conversion_text: String,
    /// `deleting`: the confirmation open is for a deletion.
    deleting: bool,
}

impl SelectWorldScreen {
    /// `new SelectWorldScreen(lastScreen)`.
    pub fn new(last_screen: Option<Box<dyn Screen>>) -> Self {
        SelectWorldScreen {
            base: ScreenBase::default(),
            last_screen,
            title: "Select world".into(),
            done: false,
            selected_world: 0,
            levels: Vec::new(),
            worlds_list: ScrolledSelectionList::new(0, 0, 32, 0, 36),
            world_text: String::new(),
            conversion_text: String::new(),
            deleting: false,
        }
    }

    /// The list of worlds, as init made it.
    pub fn list(&self) -> &ScrolledSelectionList {
        &self.worlds_list
    }

    /// `loadLevelSource()`: the worlds, sorted, none selected.
    fn load_level_source(&mut self, mc: &Play) {
        self.levels = mc.level_source.as_ref().map(|s| s.get_level_list()).unwrap_or_default();
        LevelSummary::sort(&mut self.levels);
        self.selected_world = -1;
    }

    /// `getWorldId(i)`: the world's folder.
    fn get_world_id(&self, i: i32) -> Option<&str> {
        self.levels.get(usize::try_from(i).ok()?).map(|l| l.id.as_str())
    }

    /// `getWorldName(i)`: the world's name, or "World 3" for one without.
    fn get_world_name(&self, mc: &Play, i: i32) -> String {
        let name = usize::try_from(i).ok().and_then(|i| self.levels.get(i)).map_or("", |l| l.name.as_str());
        if name.is_empty() { format!("{} {}", tr(mc, "selectWorld.world"), i + 1) } else { name.to_string() }
    }

    /// `postInit()`: the buttons, those that need a world greyed out.
    fn post_init(&mut self, mc: &Play) {
        let (w, h) = (self.base.width, self.base.height);
        let b = &mut self.base.buttons;
        b.push(Button::sized(1, w / 2 - 154, h - 52, 150, 20, tr(mc, "selectWorld.select")));
        b.push(Button::sized(6, w / 2 - 154, h - 28, 70, 20, tr(mc, "selectWorld.rename")));
        b.push(Button::sized(2, w / 2 - 74, h - 28, 70, 20, tr(mc, "selectWorld.delete")));
        b.push(Button::sized(3, w / 2 + 4, h - 52, 150, 20, tr(mc, "selectWorld.create")));
        b.push(Button::sized(0, w / 2 + 4, h - 28, 150, 20, tr(mc, "gui.cancel")));
        for i in [B_SELECT, B_RENAME, B_DELETE] {
            b[i].active = false;
        }
    }

    /// `worldSelected(i)`: the world is opened, once.
    pub fn world_selected(&mut self, mc: &mut Play, i: i32) {
        mc.open_screen(None);
        if !self.done {
            self.done = true;
            // `gameMode = new SurvivalMode(minecraft)`: the server says which game mode the player has.
            let level_id = self.get_world_id(i).map_or_else(|| format!("World{i}"), str::to_string);
            let name = self.get_world_name(mc, i);
            mc.select_level(&level_id, &name, 0);
            mc.open_screen(None);
        }
    }

    fn items<'a>(&'a mut self, mc: &'a Play) -> WorldItems<'a> {
        WorldItems {
            levels: &self.levels,
            selected_world: &mut self.selected_world,
            buttons: &mut self.base.buttons,
            world_text: &self.world_text,
            conversion_text: &self.conversion_text,
            i18n: &mc.i18n,
            width: self.base.width,
            height: self.base.height,
            has_level: mc.level.is_some(),
            double_clicked: None,
        }
    }
}

/// The list's rows: the worlds (`WorldSelectionList`).
struct WorldItems<'a> {
    levels: &'a [LevelSummary],
    selected_world: &'a mut i32,
    buttons: &'a mut [Button],
    world_text: &'a str,
    conversion_text: &'a str,
    i18n: &'a I18n,
    width: i32,
    height: i32,
    has_level: bool,
    /// A row double-clicked: the screen opens it once the list is drawn.
    double_clicked: Option<i32>,
}

impl ListItems for WorldItems<'_> {
    fn get_number_of_items(&self) -> i32 {
        self.levels.len() as i32
    }

    fn select_item(&mut self, item: i32, double_click: bool) {
        *self.selected_world = item;
        let active = *self.selected_world >= 0 && *self.selected_world < self.get_number_of_items();
        for i in [B_SELECT, B_RENAME, B_DELETE] {
            self.buttons[i].active = active;
        }
        if double_click && active {
            self.double_clicked = Some(item);
        }
    }

    fn is_selected_item(&self, item: i32) -> bool {
        item == *self.selected_world
    }

    fn get_max_position(&self, _list: &ScrolledSelectionList) -> i32 {
        self.levels.len() as i32 * 36
    }

    fn render_background(&mut self, g: &mut GuiGraphics<'_>) {
        render_list_background(g, self.width, self.height, self.has_level);
    }

    fn render_item(&mut self, g: &mut GuiGraphics<'_>, i: i32, x: i32, y: i32, _h: i32) {
        let level_summary = &self.levels[i as usize];
        let mut name = level_summary.name.clone();
        if name.is_empty() {
            name = format!("{} {}", self.world_text, i + 1);
        }
        let mut str = level_summary.id.clone();
        str += &format!(" ({}", short_date_time(self.i18n.get_language(), level_summary.last_played));
        let size = level_summary.size_on_disk;
        let mb = (size / 1024 * 100 / 1024) as f32 / 100.0;
        str += &format!(", {})", self.i18n.get_with("selectWorld.sizeMB", &[&pc_core::java::float_to_string(mb)]));
        let mut info = String::new();
        if level_summary.requires_conversion {
            info = format!("{} {info}", self.conversion_text);
        }
        let gc = GuiComponent::default();
        gc.draw_string(g, &name, x + 2, y + 1, 16777215);
        gc.draw_string(g, &str, x + 2, y + 12, 8421504);
        gc.draw_string(g, &info, x + 2, y + 12 + 10, 8421504);
    }
}

/// A list's `renderBackground()`: the screen's background (the dark veil over a level, or the dirt) behind the rows.
pub(crate) fn render_list_background(g: &mut GuiGraphics<'_>, width: i32, height: i32, has_level: bool) {
    let mut base = ScreenBase::default();
    base.width = width;
    base.height = height;
    if has_level {
        base.gc.fill_gradient(g, 0, 0, width, height, -1072689136, -804253680);
    } else {
        screen::render_dirt_background(&base, g, 0);
    }
}

/// `new SimpleDateFormat().format(new Date(millis))` in the language's locale, as JDK 25 writes it: `dd.MM.y, HH:mm`
/// in Russian, `M/d/yy, h:mm a` (with a narrow no-break space before the AM) otherwise.
pub fn short_date_time(language: &str, millis: i64) -> String {
    let Some(time) = Local.timestamp_millis_opt(millis).single() else { return String::new() };
    if language.starts_with("ru") {
        time.format("%d.%m.%Y, %H:%M").to_string()
    } else {
        time.format("%-m/%-d/%y, %-I:%M\u{202f}%p").to_string()
    }
}

impl Screen for SelectWorldScreen {
    crate::screen_base!();

    fn init(&mut self, mc: &mut Play) {
        self.title = tr(mc, "selectWorld.title");
        self.world_text = tr(mc, "selectWorld.world");
        self.conversion_text = tr(mc, "selectWorld.conversion");
        self.load_level_source(mc);
        self.worlds_list = ScrolledSelectionList::new(self.base.width, self.base.height, 32, self.base.height - 64, 36);
        self.worlds_list.init(&self.base.buttons, 4, 5);
        self.post_init(mc);
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        if !self.base.buttons[button].active {
            return;
        }
        match self.base.buttons[button].id {
            2 => {
                let world_name = self.get_world_name(mc, self.selected_world);
                self.deleting = true;
                let title1 = tr(mc, "selectWorld.deleteQuestion");
                let title2 = format!("'{world_name}' {}", tr(mc, "selectWorld.deleteWarning"));
                let yes_button = tr(mc, "selectWorld.deleteButton");
                let no_button = tr(mc, "gui.cancel");
                let id = self.selected_world;
                mc.open_screen_with_parent(move |p| {
                    Box::new(ConfirmScreen::new(p, title1, title2, yes_button, no_button, id))
                });
            }
            1 => self.world_selected(mc, self.selected_world),
            3 => mc.open_screen_with_parent(|p| Box::new(CreateWorldScreen::new(Some(p)))),
            6 => {
                let level_id = self.get_world_id(self.selected_world).unwrap_or_default().to_string();
                mc.open_screen_with_parent(move |p| Box::new(RenameWorldScreen::new(Some(p), level_id)));
            }
            0 => mc.open_screen(self.last_screen.take()),
            _ => {
                let clicked = self.base.buttons[button].clone();
                let mut worlds_list =
                    std::mem::replace(&mut self.worlds_list, ScrolledSelectionList::new(0, 0, 0, 0, 1));
                worlds_list.button_clicked(&self.items(mc), &clicked);
                self.worlds_list = worlds_list;
            }
        }
    }

    /// The deletion was answered: on yes the world's folder goes and the list is read again. The confirmation then
    /// opens this screen again (Java's `setScreen(this)`).
    fn confirm_result(&mut self, mc: &mut Play, result: bool, id: i32) {
        if self.deleting {
            self.deleting = false;
            if result {
                if let (Some(source), Some(level_id)) = (&mc.level_source, self.get_world_id(id)) {
                    source.clear_all();
                    source.delete_level(level_id);
                }
                self.load_level_source(mc);
            }
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let mouse_down = mc.mouse_down[0];
        let mut worlds_list = std::mem::replace(&mut self.worlds_list, ScrolledSelectionList::new(0, 0, 0, 0, 1));
        let double_clicked = {
            let mut items = self.items(mc);
            worlds_list.render(&mut items, g, mouse_down, xm, ym, now_ms as i64);
            items.double_clicked
        };
        self.worlds_list = worlds_list;
        if let Some(i) = double_clicked {
            self.world_selected(mc, i);
        }
        self.base.gc.draw_centered_string(g, &self.title, self.base.width / 2, 20, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_follow_the_language() {
        let millis = Local.with_ymd_and_hms(2025, 12, 6, 8, 46, 0).unwrap().timestamp_millis();
        assert_eq!(short_date_time("ru_RU", millis), "06.12.2025, 08:46");
        assert_eq!(short_date_time("en_US", millis), "12/6/25, 8:46\u{202f}AM");
        let evening = Local.with_ymd_and_hms(2025, 1, 30, 20, 5, 0).unwrap().timestamp_millis();
        assert_eq!(short_date_time("en_US", evening), "1/30/25, 8:05\u{202f}PM");
    }

    #[test]
    fn sizes_are_rounded_down_to_hundredths_of_a_megabyte() {
        let size: i64 = 5_300_000;
        let mb = (size / 1024 * 100 / 1024) as f32 / 100.0;
        assert_eq!(pc_core::java::float_to_string(mb), "5.05");
    }
}
