//! Screens and the GUI: what is open, opening and closing screens, clicks and keys (Java: `GuiCommands`).

use crate::args::equals_ignore_case;
use pc_client::game::play::Play;
use pc_client::gui::Screen;
use std::any::Any;

pub const SCREENS: &str = "inventory, chat, pause, options, video, controls, achievements, stats, death, sleep, title, \
selectworld, createworld, multiplayer; or crafting|chest|furnace|dispenser|sign <x> <y> <z>";

/// The game's class for each screen `screen open` opens, then the names it goes by there (the first is the main one).
/// `assert screen` accepts the same names, so a test can check for the screen it opened by the name it opened it with.
const SCREEN_NAMES: &[&[&str]] = &[
    &["InventoryScreen", "inventory"],
    &["EffectsScreen", "effects"],
    &["ChatScreen", "chat"],
    &["PauseScreen", "pause", "menu"],
    &["OptionsScreen", "options"],
    &["VideoSettingsScreen", "video", "videosettings"],
    &["ControlsScreen", "controls"],
    &["AchievementScreen", "achievements"],
    &["StatisticsScreen", "stats", "statistics"],
    &["DeathScreen", "death"],
    &["InBedScreen", "sleep", "bed", "inbed"],
    &["TitleScreen", "title"],
    &["SelectWorldScreen", "selectworld", "worlds"],
    &["CreateWorldScreen", "createworld"],
    &["JoinMultiplayerScreen", "multiplayer"],
    &["CraftingScreen", "crafting", "workbench"],
    &["ContainerScreen", "chest"],
    &["FurnaceScreen", "furnace"],
    &["TrapScreen", "dispenser"],
    &["TextEditScreen", "sign"],
];

/// The class name Java gave the screen (`getClass().getSimpleName()`).
pub fn screen_class(screen: &dyn Screen) -> &'static str {
    use pc_client::gui::*;
    let any: &dyn Any = screen;
    macro_rules! classes {
        ($($t:ty => $name:literal),* $(,)?) => {
            $(if any.is::<$t>() { return $name; })*
        };
    }
    classes! {
        achievement_screen::AchievementScreen => "AchievementScreen",
        chat_screen::ChatScreen => "ChatScreen",
        confirm_screen::ConfirmScreen => "ConfirmScreen",
        connect_screen::ConnectScreen => "ConnectScreen",
        controls_screen::ControlsScreen => "ControlsScreen",
        create_world_screen::CreateWorldScreen => "CreateWorldScreen",
        death_screen::DeathScreen => "DeathScreen",
        disconnected_screen::DisconnectedScreen => "DisconnectedScreen",
        effects_screen::EffectsScreen => "EffectsScreen",
        error_screen::ErrorScreen => "ErrorScreen",
        inventory::container_screen::ContainerScreen => "ContainerScreen",
        inventory::crafting_screen::CraftingScreen => "CraftingScreen",
        inventory::furnace_screen::FurnaceScreen => "FurnaceScreen",
        inventory::inventory_screen::InventoryScreen => "InventoryScreen",
        inventory::text_edit_screen::TextEditScreen => "TextEditScreen",
        inventory::trap_screen::TrapScreen => "TrapScreen",
        in_bed_screen::InBedScreen => "InBedScreen",
        join_multiplayer_screen::JoinMultiplayerScreen => "JoinMultiplayerScreen",
        language_select_screen::LanguageSelectScreen => "LanguageSelectScreen",
        level_conflict_screen::LevelConflictScreen => "LevelConflictScreen",
        options_screen::OptionsScreen => "OptionsScreen",
        out_of_memory_screen::OutOfMemoryScreen => "OutOfMemoryScreen",
        pause_screen::PauseScreen => "PauseScreen",
        receiving_level_screen::ReceivingLevelScreen => "ReceivingLevelScreen",
        rename_world_screen::RenameWorldScreen => "RenameWorldScreen",
        select_world_screen::SelectWorldScreen => "SelectWorldScreen",
        statistics_screen::StatisticsScreen => "StatisticsScreen",
        texture_pack_select_screen::TexturePackSelectScreen => "TexturePackSelectScreen",
        title_screen::TitleScreen => "TitleScreen",
        video_settings_screen::VideoSettingsScreen => "VideoSettingsScreen",
    }
    "Screen"
}

/// The harness's name for a screen, if it has one.
pub fn screen_name(screen: Option<&dyn Screen>) -> Option<&'static str> {
    let class = screen_class(screen?);
    SCREEN_NAMES.iter().find(|names| names[0] == class).map(|names| names[1])
}

/// A screen as output shows it: "none", "chest (ContainerScreen)", or just the class name when it has no harness name.
pub fn describe_screen(play: &Play) -> String {
    let Some(screen) = play.screen.as_deref() else { return "none".into() };
    let class = screen_class(screen);
    match screen_name(Some(screen)) {
        Some(name) => format!("{name} ({class})"),
        None => class.to_string(),
    }
}

/// Whether the open screen is the one named: by any name `screen open` takes for it, or by its class name ("none" for
/// no screen).
pub fn is_screen(play: &Play, name: &str) -> bool {
    let Some(screen) = play.screen.as_deref() else { return equals_ignore_case(name, "none") };
    let class = screen_class(screen);
    if equals_ignore_case(class, name) || equals_ignore_case(class, &format!("{name}Screen")) {
        return true;
    }
    SCREEN_NAMES.iter().any(|names| names[0] == class && names[1..].iter().any(|n| equals_ignore_case(n, name)))
}
