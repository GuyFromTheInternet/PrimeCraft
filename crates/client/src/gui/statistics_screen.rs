//! `StatisticsScreen`: the player's statistics in three scrolling lists: the general ones, the blocks (crafted, used,
//! mined) and the items (broken, crafted, used), the last two sortable by a column (Java:
//! `net.minecraft.client.gui.StatisticsScreen`).
//!
//! Java's lists were inner classes reading the screen's fields. Here each list's state is a [`StatList`] and, for a
//! frame, a [`ListItems`] that borrows it with the stats and the language.

use super::achievement_screen::{StatsView, player_stats};
use super::button::Button;
use super::screen::{self, Screen, ScreenBase};
use super::scrolled_selection_list::{ListItems, ScrolledSelectionList};
use super::{GuiGraphics, chat_screen};
use crate::game::play::{Play, SoundCall};
use pc_world::item::registry::items;
use pc_world::locale::I18n;
use pc_world::stats::{Stat, stats};
use std::cmp::Ordering;

/// Which of the two sortable lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Blocks,
    Items,
}

/// A sortable list's rows and how they are sorted (Java: `StatList`'s fields); its scrolling is a
/// [`ScrolledSelectionList`] beside it.
#[derive(Debug)]
pub struct StatList {
    kind: Kind,
    pub pressed_column: i32,
    /// The stats shown, by id: a block's mined stat or an item's used stat.
    pub stats: Vec<&'static Stat>,
    pub sort_column: i32,
    pub sort_order: i32,
}

impl StatList {
    /// The list and its scrolling, `width` by `height`, with the rows that have something counted.
    fn new(kind: Kind, width: i32, height: i32, ps: StatsView<'_>) -> (Self, ScrolledSelectionList) {
        let mut list = ScrolledSelectionList::new(width, height, 32, height - 64, 20);
        list.set_render_selection(false);
        list.set_render_header(true, 20);
        let all = stats();
        let value = |s: Option<&Stat>| s.map_or(0, |s| ps.get_value(s));
        let shown: Vec<&'static Stat> = match kind {
            Kind::Blocks => all
                .block_stats()
                .filter(|stat| {
                    let id = stat.get_item_id().unwrap_or(0);
                    ps.get_value(stat) > 0 || value(all.item_used(id)) > 0 || value(all.item_crafted(id)) > 0
                })
                .collect(),
            Kind::Items => all
                .item_stats()
                .filter(|stat| {
                    let id = stat.get_item_id().unwrap_or(0);
                    ps.get_value(stat) > 0 || value(all.item_broken(id)) > 0 || value(all.item_crafted(id)) > 0
                })
                .collect(),
        };
        (StatList { kind, pressed_column: -1, stats: shown, sort_column: -1, sort_order: 0 }, list)
    }

    /// The column's stat for an item id: the comparator's and the rows' columns.
    fn column_stat(&self, column: i32, id: i32) -> Option<&'static Stat> {
        let all = stats();
        match (self.kind, column) {
            (Kind::Blocks, 0) | (Kind::Items, 1) => all.item_crafted(id),
            (Kind::Blocks, 1) | (Kind::Items, 2) => all.item_used(id),
            (Kind::Blocks, 2) => all.block_mined(id),
            (Kind::Items, 0) => all.item_broken(id),
            _ => None,
        }
    }

    /// `getColumnName(face)`.
    fn get_column_name(&self, face: i32) -> &'static str {
        match (self.kind, face) {
            (Kind::Blocks, 0) | (Kind::Items, 1) => "stat.crafted",
            (Kind::Blocks, 1) | (Kind::Items, 2) => "stat.used",
            (Kind::Blocks, _) => "stat.mined",
            (Kind::Items, _) => "stat.depleted",
        }
    }

    /// The header's three sprites.
    fn header_sprites(&self) -> [&'static str; 3] {
        match self.kind {
            Kind::Blocks => ["statistics/item_crafted", "statistics/item_used", "statistics/block_mined"],
            Kind::Items => ["statistics/item_broken", "statistics/item_crafted", "statistics/item_used"],
        }
    }

    /// `sortBy(sortColumn)`: by a column, most first; again, fewest first; a third time, by id.
    pub fn sort_by(&mut self, sort_column: i32, ps: StatsView<'_>) {
        if sort_column != self.sort_column {
            self.sort_column = sort_column;
            self.sort_order = -1;
        } else if self.sort_order == -1 {
            self.sort_order = 1;
        } else {
            self.sort_column = -1;
            self.sort_order = 0;
        }
        let mut stats = std::mem::take(&mut self.stats);
        stats.sort_by(|s0, s1| self.compare(s0, s1, ps));
        self.stats = stats;
    }

    /// The comparator: by the sort column's count times the order, where both rows have that stat; else by id.
    fn compare(&self, s0: &Stat, s1: &Stat, ps: StatsView<'_>) -> Ordering {
        let id0 = s0.get_item_id().unwrap_or(0);
        let id1 = s1.get_item_id().unwrap_or(0);
        let stat0 = self.column_stat(self.sort_column, id0);
        let stat1 = self.column_stat(self.sort_column, id1);
        if stat0.is_some() || stat1.is_some() {
            let (Some(stat0), Some(stat1)) = (stat0, stat1) else {
                return if stat0.is_none() { Ordering::Greater } else { Ordering::Less };
            };
            let (v0, v1) = (ps.get_value(stat0), ps.get_value(stat1));
            if v0 != v1 {
                return (v0.wrapping_sub(v1).wrapping_mul(self.sort_order)).cmp(&0);
            }
        }
        (id0 - id1).cmp(&0)
    }
}

/// What a list reads for a frame: its state, the stats, the language, and the screen.
struct Rows<'a> {
    list: Option<&'a mut StatList>,
    ps: StatsView<'a>,
    i18n: &'a I18n,
    has_level: bool,
    screen: &'a ScreenBase,
    mouse_down: bool,
    sounds: &'a mut Vec<SoundCall>,
}

impl Rows<'_> {
    /// `renderSlot(x, y, sprite)`: an 18 x 18 sprite.
    fn render_slot(&self, g: &mut GuiGraphics<'_>, x: i32, y: i32, sprite: &str) {
        g.color(1.0, 1.0, 1.0, 1.0);
        self.screen.gc.blit_sprite(g, sprite, x, y, 18, 18);
    }

    /// `renderSlotItem(x, y, id)`: the slot and the item in it.
    fn render_slot_item(&self, g: &mut GuiGraphics<'_>, x: i32, y: i32, id: i32) {
        self.render_slot(g, x + 1, y + 1, "statistics/slot");
        g.push_matrix();
        g.rotate(180.0, 1.0, 0.0, 0.0);
        g.lighting_on();
        g.pop_matrix();
        let icon = items().get(id).map(|i| i.get_icon(0));
        g.render_gui_item_id(id, 0, icon, x + 2, y + 2);
        g.lighting_off();
    }

    /// `renderValue(stat, x, y, bright)`: a count, right-aligned at x, or "-" for a stat the item does not have.
    fn render_value(&self, g: &mut GuiGraphics<'_>, stat: Option<&Stat>, x: i32, y: i32, bright: bool) {
        let s = match stat {
            Some(stat) => stat.format_value(self.ps.get_value(stat), self.i18n),
            None => "-".to_string(),
        };
        let w = g.font.width(&s);
        self.screen.gc.draw_string(g, &s, x - w, y + 5, if bright { 16777215 } else { 9474192 });
    }

    /// A name beside the mouse on a dark box.
    fn tooltip(&self, g: &mut GuiGraphics<'_>, name: &str, mouse_x: i32, mouse_y: i32) {
        let name = chat_screen::java_trim(name);
        if name.is_empty() {
            return;
        }
        let (x, y) = (mouse_x + 12, mouse_y - 12);
        let w = g.font.width(&name);
        self.screen.gc.fill_gradient(g, x - 3, y - 3, x + w + 3, y + 8 + 3, -1073741824, -1073741824);
        g.draw_shadow(&name, x, y, -1);
    }
}

impl ListItems for Rows<'_> {
    fn get_number_of_items(&self) -> i32 {
        match &self.list {
            Some(l) => l.stats.len() as i32,
            None => stats().general().len() as i32,
        }
    }

    fn select_item(&mut self, _item: i32, _double_click: bool) {}

    fn is_selected_item(&self, _item: i32) -> bool {
        false
    }

    fn get_max_position(&self, list: &ScrolledSelectionList) -> i32 {
        match &self.list {
            Some(_) => self.get_number_of_items() * list.item_height + list.header_height,
            None => self.get_number_of_items() * 10,
        }
    }

    fn render_background(&mut self, g: &mut GuiGraphics<'_>) {
        if self.has_level {
            self.screen.gc.fill_gradient(g, 0, 0, self.screen.width, self.screen.height, -1072689136, -804253680);
        } else {
            screen::render_dirt_background(self.screen, g, 0);
        }
    }

    fn render_item(&mut self, g: &mut GuiGraphics<'_>, i: i32, x: i32, y: i32, _h: i32) {
        let bright = i % 2 == 0;
        let Some(l) = &self.list else {
            let Some(stat) = stats().general().nth(i as usize) else { return };
            let color = if bright { 16777215 } else { 9474192 };
            self.screen.gc.draw_string(g, &stat.get_name(self.i18n), x + 2, y + 1, color);
            let s = stat.format_value(self.ps.get_value(stat), self.i18n);
            let w = g.font.width(&s);
            self.screen.gc.draw_string(g, &s, x + 2 + 213 - w, y + 1, color);
            return;
        };
        let stat = l.stats[i as usize];
        let id = stat.get_item_id().unwrap_or(0);
        let columns = [l.column_stat(0, id), l.column_stat(1, id), Some(stat)];
        self.render_slot_item(g, x + 40, y, id);
        for (c, column) in columns.into_iter().enumerate() {
            self.render_value(g, column, x + 115 + c as i32 * 50, y, bright);
        }
    }

    fn render_header(&mut self, g: &mut GuiGraphics<'_>, x: i32, y: i32) {
        let mouse_down = self.mouse_down;
        let Some(l) = &mut self.list else { return };
        if !mouse_down {
            l.pressed_column = -1;
        }
        let (pressed, sort_column, sort_order, sprites) =
            (l.pressed_column, l.sort_column, l.sort_order, l.header_sprites());
        for c in 0..3 {
            let sprite = if pressed == c { "statistics/slot" } else { "statistics/header" };
            self.render_slot(g, x + 115 + c * 50 - 18, y + 1, sprite);
        }
        if sort_column != -1 {
            let xo = 79 + sort_column * 50;
            let sprite = if sort_order == 1 { "statistics/sort_up" } else { "statistics/sort_down" };
            self.render_slot(g, x + xo, y + 1, sprite);
        }
        for (c, sprite) in sprites.into_iter().enumerate() {
            let c = c as i32;
            let pressed = (pressed == c) as i32;
            self.render_slot(g, x + 115 + c * 50 - 18 + pressed, y + 1 + pressed, sprite);
        }
    }

    fn clicked_header(&mut self, header_mouse_x: i32, _header_mouse_y: i32) {
        let ps = self.ps;
        let Some(l) = &mut self.list else { return };
        l.pressed_column = -1;
        for c in 0..3 {
            if header_mouse_x >= 79 + c * 50 && header_mouse_x < 115 + c * 50 {
                l.pressed_column = c;
                break;
            }
        }
        if l.pressed_column >= 0 {
            l.sort_by(l.pressed_column, ps);
            self.sounds.push(SoundCall::Ui { name: "random.click".into(), volume: 1.0, pitch: 1.0 });
        }
    }

    fn render_decorations(
        &mut self,
        g: &mut GuiGraphics<'_>,
        list: &ScrolledSelectionList,
        mouse_x: i32,
        mouse_y: i32,
    ) {
        if self.list.is_none() || !(mouse_y >= list.y0 && mouse_y <= list.y1) {
            return;
        }
        let i = list.get_item_at_position(self, mouse_x, mouse_y);
        let Some(l) = &self.list else { return };
        let x0 = self.screen.width / 2 - 92 - 16;
        if i >= 0 {
            if mouse_x < x0 + 40 || mouse_x > x0 + 40 + 20 {
                return;
            }
            let id = l.stats[i as usize].get_item_id().unwrap_or(0);
            let key = items().get(id).and_then(|item| item.get_description_id()).unwrap_or_default();
            self.tooltip(g, self.i18n.get_element_name(&key), mouse_x, mouse_y);
        } else {
            let face = (0..3).find(|c| mouse_x >= x0 + 115 + c * 50 - 18 && mouse_x <= x0 + 115 + c * 50);
            let Some(face) = face else { return };
            let name = self.i18n.get(l.get_column_name(face));
            self.tooltip(g, name, mouse_x, mouse_y);
        }
    }
}

/// Which list is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Current {
    General,
    Blocks,
    Items,
}

/// See the module docs.
pub struct StatisticsScreen {
    base: ScreenBase,
    last_screen: Option<Box<dyn Screen>>,
    title: String,
    general_list: ScrolledSelectionList,
    blocks: StatList,
    blocks_list: ScrolledSelectionList,
    items: StatList,
    items_list: ScrolledSelectionList,
    current: Current,
}

impl StatisticsScreen {
    /// `new StatisticsScreen(lastScreen, stats)`.
    pub fn new(last_screen: Box<dyn Screen>) -> Self {
        let (blocks, blocks_list) = StatList::new(Kind::Blocks, 0, 0, StatsView::default());
        let (items, items_list) = StatList::new(Kind::Items, 0, 0, StatsView::default());
        StatisticsScreen {
            base: ScreenBase::default(),
            last_screen: Some(last_screen),
            title: "Select world".into(),
            general_list: ScrolledSelectionList::new(0, 0, 32, -64, 10),
            blocks,
            blocks_list,
            items,
            items_list,
            current: Current::General,
        }
    }

    /// The general list's scrolling, and the blocks' and the items' rows and scrolling: for the harness and tests.
    pub fn lists(&self) -> [(&ScrolledSelectionList, Option<&StatList>); 3] {
        [(&self.general_list, None), (&self.blocks_list, Some(&self.blocks)), (&self.items_list, Some(&self.items))]
    }

    /// `addButtons()`: Done, and the three lists' buttons, those with nothing to show greyed out.
    fn add_buttons(&mut self, mc: &Play) {
        let (w, h) = (self.base.width, self.base.height);
        let b = &mut self.base.buttons;
        b.push(Button::sized(0, w / 2 + 4, h - 28, 150, 20, mc.i18n.get("gui.done")));
        b.push(Button::sized(1, w / 2 - 154, h - 52, 100, 20, mc.i18n.get("stat.generalButton")));
        let mut blocks = Button::sized(2, w / 2 - 46, h - 52, 100, 20, mc.i18n.get("stat.blocksButton"));
        let mut items = Button::sized(3, w / 2 + 62, h - 52, 100, 20, mc.i18n.get("stat.itemsButton"));
        if self.blocks.stats.is_empty() {
            blocks.active = false;
        }
        if self.items.stats.is_empty() {
            items.active = false;
        }
        b.push(blocks);
        b.push(items);
    }
}

impl Screen for StatisticsScreen {
    crate::screen_base!();

    fn init(&mut self, mc: &mut Play) {
        self.title = mc.i18n.get("gui.stats").to_string();
        let (w, h) = (self.base.width, self.base.height);
        let ps = player_stats(mc);
        self.general_list = ScrolledSelectionList::new(w, h, 32, h - 64, 10);
        self.general_list.set_render_selection(false);
        self.general_list.init(&self.base.buttons, 1, 1);
        (self.items, self.items_list) = StatList::new(Kind::Items, w, h, ps);
        self.items_list.init(&self.base.buttons, 1, 1);
        (self.blocks, self.blocks_list) = StatList::new(Kind::Blocks, w, h, ps);
        self.blocks_list.init(&self.base.buttons, 1, 1);
        self.current = Current::General;
        self.add_buttons(mc);
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        let b = &self.base.buttons[button];
        if !b.active {
            return;
        }
        match b.id {
            0 => mc.open_screen(self.last_screen.take()),
            1 => self.current = Current::General,
            3 => self.current = Current::Items,
            2 => self.current = Current::Blocks,
            _ => {}
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        let mouse_down = mc.mouse_down[0];
        let now = super::achievement_screen::now_ms();
        let mut sounds = Vec::new();
        {
            let (scroll, list) = match self.current {
                Current::General => (&mut self.general_list, None),
                Current::Blocks => (&mut self.blocks_list, Some(&mut self.blocks)),
                Current::Items => (&mut self.items_list, Some(&mut self.items)),
            };
            let mut rows = Rows {
                list,
                ps: player_stats(mc),
                i18n: &mc.i18n,
                has_level: mc.level.is_some(),
                screen: &self.base,
                mouse_down,
                sounds: &mut sounds,
            };
            scroll.render(&mut rows, g, mouse_down, xm, ym, now);
        }
        mc.sounds.append(&mut sounds);
        self.base.gc.draw_centered_string(g, &self.title, self.base.width / 2, 20, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
