//! The interface: the HUD drawn over the level, the screens, and what they are built from (Java:
//! `net.minecraft.client.gui` and `gui.inventory`, with `GuiMessage` and `ProgressRenderer`).
//!
//! - **The framework:** [`gui_component::GuiComponent`] (images, fills, text), [`screen::Screen`] and its
//!   [`screen::ScreenBase`], [`button::Button`] with [`small_button`] and [`slide_button`], [`text_box::TextBox`],
//!   [`scrolled_selection_list::ScrolledSelectionList`], and the GUI's scale
//!   ([`screen_size_calculator::ScreenSizeCalculator`]). Everything draws through a
//!   [`gui_graphics::GuiGraphics`], which can also draw nothing and write down what it would have drawn, for tests.
//! - **The HUD:** [`gui::Gui`], and [`progress_renderer::ProgressRenderer`] for the screens between levels.
//! - **The screens** play opens ([`crate::game::play::Screen`] names them): the pause menu, death, the bed, chat, the
//!   effects screen, the waiting screen, and the container screens in [`inventory`]. [`screen_for`] makes one.
//! - **The menus:** the title screen ([`title_screen`]) and what it leads to: the world list and the screens to make,
//!   rename and delete a world; joining a server and the screens while connecting or after a disconnection; the
//!   options, the video settings, the controls and the language; the texture packs.
//!
//! The game ([`crate::game::play::Play`]) holds the open screen, the HUD and the popup; the client's frame draws them
//! over the level ([`crate::game`]).
//!
//! Text is looked up in the game's language, [`crate::game::play::Play::i18n`] (WP19b's `I18n`); [`tr`] and [`tr_with`]
//! say so shortly.

pub mod button;
pub mod chat_screen;
pub mod confirm_screen;
pub mod connect_screen;
pub mod controls_screen;
pub mod create_world_screen;
pub mod death_screen;
pub mod disconnected_screen;
pub mod error_screen;
pub mod gui;
pub mod gui_component;
pub mod gui_graphics;
pub mod gui_message;
pub mod in_bed_screen;
pub mod inventory;
pub mod join_multiplayer_screen;
pub mod language_select_screen;
pub mod level_conflict_screen;
pub mod options_screen;
pub mod out_of_memory_screen;
pub mod pause_screen;
pub mod receiving_level_screen;
pub mod rename_world_screen;
pub mod screen;
pub mod screen_particle;
pub mod screen_particle_engine;
pub mod screen_size_calculator;
pub mod scrolled_selection_list;
pub mod select_world_screen;
pub mod slide_button;
pub mod small_button;
pub mod text_box;
pub mod texture_pack_select_screen;
pub mod title_screen;
pub mod video_settings_screen;

pub use gui_graphics::{GuiCall, GuiGpu, GuiGraphics};
pub use screen::{Screen, ScreenBase};

use crate::game::play;

/// `I18n.get(key)`: the key's text in the game's language ([`Play::i18n`](play::Play::i18n)), or the key itself
/// where the language has none.
pub fn tr(mc: &play::Play, key: &str) -> String {
    mc.i18n.get(key).to_string()
}

/// `I18n.get(key, args...)`: the key's text in the game's language with `String.format`'s `%s` and `%1$s` filled in.
pub fn tr_with(mc: &play::Play, key: &str, args: &[&str]) -> String {
    mc.i18n.get_with(key, args)
}

/// The screen play asks for by name ([`play::Screen`]), made new.
pub fn screen_for(kind: play::Screen) -> Box<dyn Screen> {
    match kind {
        play::Screen::ReceivingLevel { tick_count } => {
            Box::new(receiving_level_screen::ReceivingLevelScreen::new(tick_count))
        }
        play::Screen::Pause => Box::new(pause_screen::PauseScreen::default()),
        play::Screen::Death => Box::new(death_screen::DeathScreen::default()),
        play::Screen::InBed => Box::new(in_bed_screen::InBedScreen::default()),
        play::Screen::Chat => Box::new(chat_screen::ChatScreen::default()),
        play::Screen::Inventory => Box::new(inventory::inventory_screen::InventoryScreen::default()),
        play::Screen::Container => Box::new(inventory::container_screen::ContainerScreen::default()),
        play::Screen::Crafting => Box::new(inventory::crafting_screen::CraftingScreen::default()),
        play::Screen::Furnace => Box::new(inventory::furnace_screen::FurnaceScreen::default()),
        play::Screen::Trap => Box::new(inventory::trap_screen::TrapScreen::default()),
        play::Screen::Disconnected { title, reason, detail } => {
            Box::new(disconnected_screen::DisconnectedScreen::new(title, reason, detail))
        }
        other => Box::new(PlaceholderScreen::new(Some(other.clone()), format!("{other:?}"), None)),
    }
}

/// `new TitleScreen()`, with the game's splashes.
pub fn title_screen(mc: &play::Play) -> Box<dyn Screen> {
    Box::new(title_screen::TitleScreen::new(&mc.splashes))
}

/// `new OptionsScreen(parent, options)`.
pub const OPTIONS_SCREEN: Option<screen::MakeWithParent> = Some(options_screen::OptionsScreen::with_parent);

/// `new LevelConflictScreen()`: the world's session lock was taken by another game.
pub fn level_conflict_screen() -> Box<dyn Screen> {
    Box::new(level_conflict_screen::LevelConflictScreen::default())
}

/// `new OutOfMemoryScreen()`.
pub fn out_of_memory_screen() -> Box<dyn Screen> {
    Box::new(out_of_memory_screen::OutOfMemoryScreen::default())
}

/// `new AchievementScreen(stats)`.
pub fn achievement_screen() -> Box<dyn Screen> {
    Box::new(PlaceholderScreen::new(None, "gui.achievements".into(), None))
}

/// `new StatisticsScreen(parent, stats)`.
pub fn statistics_screen(parent: Box<dyn Screen>) -> Box<dyn Screen> {
    Box::new(PlaceholderScreen::new(None, "gui.stats".into(), Some(parent)))
}

/// A screen not drawn yet: its name (a language key), and Escape goes back.
struct PlaceholderScreen {
    base: ScreenBase,
    kind: Option<play::Screen>,
    title: String,
    parent: Option<Box<dyn Screen>>,
}

impl PlaceholderScreen {
    fn new(kind: Option<play::Screen>, title: String, parent: Option<Box<dyn Screen>>) -> Self {
        PlaceholderScreen { base: ScreenBase::default(), kind, title, parent }
    }
}

impl Screen for PlaceholderScreen {
    crate::screen_base!();

    fn kind(&self) -> Option<play::Screen> {
        self.kind.clone()
    }

    fn render(&mut self, mc: &mut play::Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        let title = mc.i18n.get(&self.title);
        self.base.gc.draw_centered_string(g, title, self.base.width / 2, self.base.height / 2, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }

    fn key_pressed(&mut self, mc: &mut play::Play, ch: char, key: i32) {
        if key != pc_platform::keys::KEY_ESCAPE {
            return;
        }
        if let Some(parent) = self.parent.take() {
            mc.open_screen(Some(parent));
        } else if self.kind.is_some() && mc.player.is_some() {
            mc.close_container();
            screen::screen_key_pressed(mc, ch, key);
        } else {
            screen::screen_key_pressed(mc, ch, key);
        }
    }

    fn is_pause_screen(&self) -> bool {
        self.kind.is_none()
    }
}
