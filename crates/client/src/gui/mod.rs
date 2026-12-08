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
//!
//! The game ([`crate::game::play::Play`]) holds the open screen, the HUD and the popup; the client's frame draws them
//! over the level ([`crate::game`]).
//!
//! Text is looked up in the game's language, [`crate::game::play::Play::i18n`] (WP19b's `I18n`).

pub mod achievement_popup;
pub mod achievement_screen;
pub mod button;
pub mod chat_screen;
pub mod death_screen;
pub mod disconnected_screen;
pub mod effects_screen;
pub mod gui;
pub mod gui_component;
pub mod gui_graphics;
pub mod gui_message;
pub mod in_bed_screen;
pub mod inventory;
pub mod pause_screen;
pub mod placeholders;
pub mod progress_renderer;
pub mod receiving_level_screen;
pub mod screen;
pub mod screen_particle;
pub mod screen_particle_engine;
pub mod screen_size_calculator;
pub mod scrolled_selection_list;
pub mod slide_button;
pub mod small_button;
pub mod statistics_screen;
pub mod text_box;

pub use gui_graphics::{GuiCall, GuiGpu, GuiGraphics};
pub use screen::{Screen, ScreenBase};

use crate::game::play;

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
        play::Screen::Effects => Box::new(effects_screen::EffectsScreen::default()),
        play::Screen::TextEdit { x, y, z } => Box::new(inventory::text_edit_screen::TextEditScreen::new(x, y, z)),
        play::Screen::Disconnected { title, reason, detail } => {
            Box::new(disconnected_screen::DisconnectedScreen::new(title, reason, detail))
        }
    }
}

/// `new TitleScreen()`. WP19b: its title screen, returned here; until then none, and the game stops where it would
/// open.
pub fn title_screen() -> Option<Box<dyn Screen>> {
    None
}

/// `new OptionsScreen(parent, options)`. WP19b: its options screen, set here; until then the pause menu's Options
/// button does nothing.
pub const OPTIONS_SCREEN: Option<screen::MakeWithParent> = None;

/// `new AchievementScreen(stats)`.
pub fn achievement_screen() -> Box<dyn Screen> {
    Box::new(achievement_screen::AchievementScreen::new())
}

/// `new StatisticsScreen(parent, stats)`.
pub fn statistics_screen(parent: Box<dyn Screen>) -> Box<dyn Screen> {
    Box::new(statistics_screen::StatisticsScreen::new(parent))
}
