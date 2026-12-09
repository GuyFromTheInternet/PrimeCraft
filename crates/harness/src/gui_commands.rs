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

// ---------------------------------------------------------------- the commands

use crate::args::{Args, parse_java_int};
use crate::block_commands::describe_short;
use crate::command_registry::CommandRegistry;
use crate::harness_command::{CommandResult, done};
use crate::harness_exception::{HResult, HarnessException};
use crate::reply::Reply;
use crate::test_harness::TestHarness;
use crate::{out, registries};
use pc_client::gui::screen_size_calculator::ScreenSizeCalculator;
use pc_platform::keys;

fn gui_size(h: &TestHarness) -> ScreenSizeCalculator {
    let play = &h.client.play;
    ScreenSizeCalculator::new(play.gui_scale(), play.width, play.height)
}

fn require_screen(h: &TestHarness) -> HResult<()> {
    if h.client.play.screen.is_none() {
        return Err(HarnessException::new("No screen is open"));
    }
    Ok(())
}

/// Reads x y in GUI coordinates, or in screenshot pixels with the `px` flag.
fn gui_point(h: &TestHarness, a: &mut Args, pixels: bool) -> HResult<(i32, i32)> {
    let mut x = a.next_int("x")?;
    let mut y = a.next_int("y")?;
    if pixels {
        let size = gui_size(h);
        x = x * size.get_width() / h.client.play.width.max(1);
        y = y * size.get_height() / h.client.play.height.max(1);
    }
    Ok((x, y))
}

fn mouse_button(a: &Args, s: &str) -> HResult<i32> {
    match s.to_lowercase().as_str() {
        "left" | "0" => Ok(0),
        "right" | "1" => Ok(1),
        _ => Err(a.bad("mouse button (left or right)", s)),
    }
}

fn next_button(a: &mut Args) -> HResult<i32> {
    let s = a.next("button")?;
    mouse_button(a, &s)
}

/// The character a key types, for keys that type one.
fn key_char(code: i32, name: &str) -> char {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return c;
    }
    match code {
        keys::KEY_ENTER => '\r',
        keys::KEY_BACKSPACE => '\u{8}',
        keys::KEY_TAB => '\t',
        keys::KEY_SPACE => ' ',
        _ => '\0',
    }
}

/// The key that types a character on a US keyboard, or 0 when none matters.
fn key_for_char(c: char) -> i32 {
    if c == ' ' {
        return keys::KEY_SPACE;
    }
    if c.is_ascii_alphanumeric() {
        return keys::key_index(&c.to_ascii_uppercase().to_string());
    }
    0
}

pub fn register(r: &mut CommandRegistry) {
    r.group("screens and gui");
    r.add(
        "screen",
        "[info [all] | open <name> [x y z] | close]",
        "Show the open screen (its buttons, slots, positions in GUI coordinates), open one (inventory, chat, pause, \
         options, video, controls, achievements, stats, death, sleep, title, selectworld, createworld, multiplayer; or \
         crafting|chest|furnace|dispenser|sign <x> <y> <z>), or close it.",
        screen,
    );
    r.add(
        "gui",
        "click <x> <y> [left|right] [px] | release <x> <y> [left|right] [px] | button <id|label> | slot \
         <index>|outside [left|right] [shift] | key <key> | type <text>",
        "Operate the open screen like a player. Coordinates are GUI units as 'screen' prints them, or screenshot pixels \
         with 'px'. 'button' clicks a button by id or label; 'slot' clicks an inventory slot by index ('outside' drops \
         what the cursor holds); 'key' presses one key (ESCAPE, RETURN, BACK, E, ...); 'type' types text into chat, \
         signs and text boxes.",
        gui,
    );
    r.add(
        "mouse",
        "<x> <y> [px] | off",
        "Put the GUI mouse pointer somewhere without clicking, for hover highlights and item tooltips; 'off' gives it \
         back to the real mouse.",
        |h, a, out| {
            if a.accept("off") {
                a.end()?;
                h.mouse_override = false;
                return done();
            }
            let px = a.flag("px");
            let (x, y) = gui_point(h, a, px)?;
            a.end()?;
            h.mouse_override = true;
            (h.mouse_x, h.mouse_y) = (x, y);
            out!(out, "mouse at {x} {y} (GUI)");
            done()
        },
    );
    r.add(
        "say",
        "<text>",
        "Show a line in the chat area, as a message from the game would (single-player chat sends nothing).",
        |h, a, _| {
            let text = a.rest();
            h.require_level()?;
            h.client.play.add_message(&text);
            done()
        },
    );
}

fn screen(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    let action = a.next_or("info").to_lowercase();
    match action.as_str() {
        "info" => {
            let all = a.flag("all");
            a.end()?;
            info(h, out, all);
        }
        "open" => {
            open(h, a)?;
            h.exchange();
            info(h, out, false);
        }
        "close" => {
            a.end()?;
            if h.client.play.screen.as_deref().is_some_and(|s| s.container().is_some())
                && h.client.play.player.is_some()
            {
                h.client.play.close_container();
            } else {
                h.client.play.open_screen(None);
            }
            h.exchange();
            h.mouse_override = false;
            out!(out, "screen: {}", describe_screen(&h.client.play));
        }
        _ => return Err(a.bad("screen action", &action)),
    }
    done()
}

fn gui(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    let action = a.next("action")?.to_lowercase();
    require_screen(h)?;
    match action.as_str() {
        "click" | "release" => {
            let px = a.flag("px");
            let (x, y) = gui_point(h, a, px)?;
            let button = if a.has_next() { next_button(a)? } else { 0 };
            a.end()?;
            h.mouse_override = true;
            (h.mouse_x, h.mouse_y) = (x, y);
            click_and_release(h, x, y, button, action == "click");
            out!(out, "{action} at {x} {y} (GUI)");
        }
        "button" => {
            let which = a.rest();
            let (id, msg, cx, cy, active) = find_button(&h.client.play, &which)?;
            h.mouse_override = true;
            (h.mouse_x, h.mouse_y) = (cx, cy);
            if !active {
                out.line("warning: the button is disabled, so the click does nothing");
            }
            click_and_release(h, cx, cy, 0, true);
            out!(out, "clicked button {id} \"{msg}\" at {cx} {cy}");
        }
        "slot" => {
            let shift = a.flag("shift");
            let which = a.next("slot")?;
            let button = if a.has_next() { next_button(a)? } else { 0 };
            a.end()?;
            let Some((left, top)) = h
                .client
                .play
                .screen
                .as_deref()
                .and_then(|s| s.container())
                .map(|c| (c.get_left_pos(), c.get_top_pos()))
            else {
                return Err(HarnessException::new("The open screen has no slots"));
            };
            let slots = menu_slots(h);
            let slot = if which.eq_ignore_ascii_case("outside") {
                -999
            } else {
                let slot = parse_java_int(&which).ok_or_else(|| a.bad("slot index", &which))?;
                if slot < 0 || slot as usize >= slots.len() {
                    return Err(HarnessException(format!(
                        "Slot {slot} does not exist; this screen has slots 0-{}",
                        slots.len() as i32 - 1
                    )));
                }
                let (_, sx, sy, _) = &slots[slot as usize];
                h.mouse_override = true;
                (h.mouse_x, h.mouse_y) = (left + sx + 8, top + sy + 8);
                slot
            };
            h.player_id()?;
            h.client.play.click_slot(slot, button, shift && slot != -999);
            h.exchange();
            if slot >= 0 {
                let item = menu_slots(h).get(slot as usize).and_then(|s| s.3.clone());
                out!(out, "slot {slot} now holds {}", registries::item_name(item.as_ref()));
            }
            let carried = h.client.play.player_ref().and_then(|p| {
                use pc_world::entity::player::Player;
                p.player().inventory.carried.clone()
            });
            out!(out, "cursor holds {}", registries::item_name(carried.as_ref()));
        }
        "key" => {
            let name = a.next("key")?;
            a.end()?;
            let code = crate::player_commands::key_code(h, &name)?;
            let ch = key_char(code, &name);
            h.client.play.with_screen(|s, mc| s.key_pressed(mc, ch, code));
            h.exchange();
            out!(out, "pressed {name} (key code {code})");
        }
        "type" => {
            let text = a.rest();
            for c in text.chars() {
                if h.client.play.screen.is_none() {
                    break;
                }
                h.client.play.with_screen(|s, mc| s.key_pressed(mc, c, key_for_char(c)));
            }
            h.exchange();
            out!(out, "typed \"{text}\"");
        }
        _ => return Err(a.bad("gui action", &action)),
    }
    out!(out, "screen: {}", describe_screen(&h.client.play));
    done()
}

/// `simulateMouseClick` and then, if the same screen is still open, `simulateMouseRelease`.
fn click_and_release(h: &mut TestHarness, x: i32, y: i32, button: i32, click: bool) {
    let dead = h.player_dead();
    let play = &mut h.client.play;
    let before = play.screen.as_deref().map(|s| s as *const dyn Screen as *const u8);
    if click {
        play.with_screen(|s, mc| s.mouse_clicked(mc, x, y, button));
    }
    let same = play.screen.as_deref().map(|s| s as *const dyn Screen as *const u8) == before;
    if same {
        play.with_screen(|s, mc| s.mouse_released(mc, x, y, button));
    }
    h.exchange();
    // The death screen's Respawn asks the server, which sends the player back after a few round trips; the
    // single-player game respawned at once. (Another click leaves the player dead, and these pass quickly.)
    for _ in 0..20 {
        if !dead || !h.player_dead() || h.client.play.level.is_none() {
            break;
        }
        h.exchange();
    }
}

/// A button by id, by label (any case), or by a piece of its label that only one button has.
fn find_button(play: &Play, which: &str) -> HResult<(i32, String, i32, i32, bool)> {
    let screen = play.screen.as_deref().ok_or_else(|| HarnessException::new("No screen is open"))?;
    let buttons = &screen.base().buttons;
    let mut by_label = None;
    for b in buttons {
        if b.id.to_string() == which {
            return Ok((b.id, b.msg.clone(), b.x + b.get_width() / 2, b.y + b.get_height() / 2, b.active));
        }
        if equals_ignore_case(&b.msg, which) {
            by_label = Some(b);
        }
    }
    if by_label.is_none() {
        let lower = which.to_lowercase();
        for b in buttons {
            if b.msg.to_lowercase().contains(&lower) {
                if by_label.is_some() {
                    return Err(HarnessException(format!(
                        "More than one button matches '{which}'; use its id ('screen' lists them)"
                    )));
                }
                by_label = Some(b);
            }
        }
    }
    let Some(b) = by_label else {
        return Err(HarnessException(format!(
            "No button '{which}' on {} ('screen' lists them)",
            describe_screen(play)
        )));
    };
    Ok((b.id, b.msg.clone(), b.x + b.get_width() / 2, b.y + b.get_height() / 2, b.active))
}

/// The open menu's slots: index, place in the screen's image, and what it holds.
fn menu_slots(h: &TestHarness) -> Vec<(i32, i32, i32, Option<pc_world::item::ItemStack>)> {
    let play = &h.client.play;
    let (Some(cl), Some(p)) = (&play.level, play.player_ref()) else { return Vec::new() };
    let Some(menu) = pc_client::gui::inventory::abstract_container_screen::open_menu(p) else { return Vec::new() };
    menu.slots.iter().map(|s| (s.index, s.x, s.y, menu.slot_get(s.index, p, &cl.level).cloned())).collect()
}

fn menu_class(h: &TestHarness) -> (String, i32) {
    let play = &h.client.play;
    let Some(p) = play.player_ref() else { return ("Menu".into(), 0) };
    let Some(menu) = pc_client::gui::inventory::abstract_container_screen::open_menu(p) else {
        return ("Menu".into(), 0);
    };
    use pc_world::inventory::abstract_container_menu::MenuKind;
    let class = match menu.kind {
        MenuKind::Inventory(_) => "InventoryMenu",
        MenuKind::Crafting(_) => "CraftingMenu",
        MenuKind::Container(_) => "ContainerMenu",
        MenuKind::Furnace(_) => "FurnaceMenu",
        MenuKind::Trap(_) => "TrapMenu",
    };
    (class.into(), menu.container_id)
}

/// `screen info`'s lines.
pub fn info(h: &TestHarness, out: &mut Reply, all_slots: bool) {
    let size = gui_size(h);
    let play = &h.client.play;
    let Some(screen) = play.screen.as_deref() else {
        out!(out, "screen: none (GUI {}x{} at scale {})", size.get_width(), size.get_height(), size.scale);
        return;
    };
    let base = screen.base();
    out!(
        out,
        "screen: {}, GUI {}x{} at scale {} (1 GUI unit = {} pixels), pauses game {}",
        describe_screen(play),
        base.width,
        base.height,
        size.scale,
        size.scale,
        screen.is_pause_screen()
    );
    if h.mouse_override {
        out!(out, "  mouse at {} {}", h.mouse_x, h.mouse_y);
    }
    for b in &base.buttons {
        out!(
            out,
            "  button {} \"{}\" at {} {} size {}x{} (centre {} {}){}{}",
            b.id,
            b.msg,
            b.x,
            b.y,
            b.get_width(),
            b.get_height(),
            b.x + b.get_width() / 2,
            b.y + b.get_height() / 2,
            if b.active { "" } else { " disabled" },
            if b.visible { "" } else { " hidden" }
        );
    }
    let any: &dyn Any = screen;
    if let Some(chat) = any.downcast_ref::<pc_client::gui::chat_screen::ChatScreen>() {
        out!(out, "  text \"{}\"", chat.get_message());
    }
    if let Some(cs) = screen.container() {
        let (left, top) = (cs.get_left_pos(), cs.get_top_pos());
        let (class, id) = menu_class(h);
        out!(out, "  container {class} #{id}, image at {left} {top}");
        let mut empty = 0;
        for (index, x, y, item) in menu_slots(h) {
            if item.is_none() && !all_slots {
                empty += 1;
                continue;
            }
            out!(
                out,
                "  slot {index} at {} {} (centre {} {}): {}",
                left + x,
                top + y,
                left + x + 8,
                top + y + 8,
                registries::item_name(item.as_ref())
            );
        }
        if empty > 0 {
            out!(out, "  ({empty} empty slots not shown; 'screen info all' lists them)");
        }
        let carried = play.player_ref().and_then(|p| {
            use pc_world::entity::player::Player;
            p.player().inventory.carried.clone()
        });
        if let Some(c) = carried {
            out!(out, "  cursor holds {}", registries::item_name(Some(&c)));
        }
    }
}

/// A screen made with the one to go back to.
type MakeScreen = fn(Option<Box<dyn Screen>>) -> Box<dyn Screen>;

/// `screen open <name>`.
fn open(h: &mut TestHarness, a: &mut Args) -> HResult<()> {
    use pc_client::game::play::Screen as Kind;
    use pc_client::gui::*;
    let name = registries::key(&a.next("screen")?);
    let simple = |h: &mut TestHarness, a: &mut Args, kind: Kind| -> HResult<()> {
        a.end()?;
        h.client.play.set_screen(Some(kind));
        Ok(())
    };
    let with_parent = |h: &mut TestHarness, a: &mut Args, make: MakeScreen| {
        a.end()?;
        let play = &mut h.client.play;
        if play.screen.is_some() {
            play.open_screen_with_parent(move |parent| make(Some(parent)));
        } else {
            play.open_screen(Some(make(None)));
        }
        Ok(())
    };
    match name.as_str() {
        "inventory" => {
            h.player_id()?;
            simple(h, a, Kind::Inventory)
        }
        "chat" => {
            h.require_level()?;
            simple(h, a, Kind::Chat)
        }
        "effects" => {
            h.require_level()?;
            simple(h, a, Kind::Effects)
        }
        "pause" | "menu" => {
            h.require_level()?;
            simple(h, a, Kind::Pause)
        }
        "options" => with_parent(h, a, |p| Box::new(options_screen::OptionsScreen::new(p))),
        "video" | "videosettings" => {
            with_parent(h, a, |p| Box::new(video_settings_screen::VideoSettingsScreen::new(p)))
        }
        "controls" => with_parent(h, a, |p| Box::new(controls_screen::ControlsScreen::new(p))),
        "achievements" => {
            a.end()?;
            h.client.play.open_screen(Some(Box::new(achievement_screen::AchievementScreen::new())));
            Ok(())
        }
        "stats" | "statistics" => {
            a.end()?;
            let play = &mut h.client.play;
            match play.screen.is_some() {
                true => {
                    play.open_screen_with_parent(|parent| Box::new(statistics_screen::StatisticsScreen::new(parent)))
                }
                // Java's had no screen to go back to; here the title screen stands in.
                false => {
                    let title = title_screen(play);
                    play.open_screen(Some(Box::new(statistics_screen::StatisticsScreen::new(title))));
                }
            }
            Ok(())
        }
        "death" => {
            h.player_id()?;
            simple(h, a, Kind::Death)
        }
        "sleep" | "bed" | "inbed" => {
            h.player_id()?;
            simple(h, a, Kind::InBed)
        }
        "title" => {
            a.end()?;
            h.client.play.open_title_screen();
            Ok(())
        }
        "selectworld" | "worlds" => with_parent(h, a, |p| Box::new(select_world_screen::SelectWorldScreen::new(p))),
        "createworld" => with_parent(h, a, |p| Box::new(create_world_screen::CreateWorldScreen::new(p))),
        "multiplayer" => with_parent(h, a, |p| Box::new(join_multiplayer_screen::JoinMultiplayerScreen::new(p))),
        "crafting" | "workbench" | "chest" | "furnace" | "dispenser" | "sign" => {
            let p = a.next_block_pos()?;
            a.end()?;
            open_for_block(h, &name, p[0], p[1], p[2])
        }
        _ => Err(HarnessException(format!("Unknown screen '{name}'; screens: {SCREENS}"))),
    }
}

/// Opens a block's screen the way the game does when the player uses the block: on the server, which tells the
/// client to open it.
fn open_for_block(h: &mut TestHarness, name: &str, x: i32, y: i32, z: i32) -> HResult<()> {
    use pc_world::ids::block as tile;
    h.player_id()?;
    if name == "sign" {
        let is_sign = h.with_server_level(|l| {
            pc_world::level::level_source::LevelSource::get_tile_entity(l, x, y, z)
                .is_some_and(|te| te.as_any().is::<pc_world::block_entity::sign::SignBlockEntity>())
        })?;
        if !is_sign {
            return Err(HarnessException(format!("There is no sign at {x} {y} {z}")));
        }
        h.client.play.set_screen(Some(pc_client::game::play::Screen::TextEdit { x, y, z }));
        return Ok(());
    }
    let id = h.with_server_level(|l| l.get_tile(x, y, z))?;
    let expected = match name {
        "chest" => tile::CHEST,
        "furnace" if id == tile::FURNACE_LIT => tile::FURNACE_LIT,
        "furnace" => tile::FURNACE,
        "dispenser" => tile::DISPENSER,
        _ => tile::WORK_BENCH,
    };
    if id != expected {
        let block = h.with_server_level(|l| describe_short(l, x, y, z))?;
        return Err(HarnessException(format!("The block at {x} {y} {z} is {block}, not a {name}")));
    }
    let used = h.with_server_player(|sp, level| pc_world::block::blocks().block(expected).use_(level, x, y, z, sp))?;
    h.exchange();
    if !used || h.client.play.screen.is_none() {
        return Err(HarnessException(format!("Using the {name} did not open a screen (is it blocked from above?)")));
    }
    Ok(())
}
