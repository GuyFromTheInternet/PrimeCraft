//! The interface against the Java PrimeCraft's (`tools/java-ref/GuiRef.java`, run on the JVM with GL stubbed): the
//! GUI's scale for many windows; every screen's buttons (place, size, whether active, label) and every container
//! screen's picture at seven window sizes and four GUI scales; the statistics' lists; which slot each pixel of three
//! container screens means to a click; and what the HUD draws (sprites, fills, text, items) for the hearts with their
//! flashing and shaking, the armour, the air, items popping, the sleep fade, the chat fading and open, and a record's
//! name in its colours.
//!
//! Data: `tests/data/gui.txt.gz`; make it again as `tools/java-ref/GuiRef.java`'s header says. The test never runs
//! Java.

mod common;

use common::{read_gz, terrain_chunk};
use pc_client::game::play::{Play, Screen as Kind};
use pc_client::gui::gui::HudFrame;
use pc_client::gui::inventory::abstract_container_screen::AbstractContainerScreen;
use pc_client::gui::screen::{Screen, init_screen};
use pc_client::gui::screen_size_calculator::ScreenSizeCalculator;
use pc_client::gui::statistics_screen::StatisticsScreen;
use pc_client::gui::{self, GuiCall, GuiGraphics, screen_for};
use pc_client::level::ClientLevel;
use pc_client::player::LocalPlayer;
use pc_client::user::User;
use pc_core::EntityId;
use pc_world::block_entity::furnace::FurnaceBlockEntity;
use pc_world::inventory::abstract_container_menu::AbstractContainerMenu;
use pc_world::inventory::container::ContainerRef;
use pc_world::inventory::container_menu::ContainerMenu;
use pc_world::inventory::furnace_menu::FurnaceMenu;
use pc_world::inventory::inventory_menu::InventoryMenu;
use pc_world::inventory::simple_container::SimpleContainer;
use pc_world::item::ItemStack;

fn unhex(s: &str) -> String {
    if s == "-" {
        return String::new();
    }
    let bytes: Vec<u8> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

/// A game with no level, as the reference's screens had (singleplayer, with nothing to try effects on).
fn bare_play() -> Play {
    Play::new(User::new("ref"), true)
}

/// A game with `LocalPlayerRef`'s level and a player on its grass, its game mode survival's.
fn play_with_player() -> Play {
    let mut play = bare_play();
    let mut cl = ClientLevel::new(42, 0).unwrap();
    for cx in -3..=3 {
        for cz in -3..=3 {
            cl.level.insert_chunk(Box::new(terrain_chunk(cx, cz)));
            cl.level.recalc_heightmap(cx, cz);
        }
    }
    let mut player = LocalPlayer::new(&cl.level, "ref", None);
    player.id = EntityId(1);
    player.move_to(0.5, 64.0 + 1.62f32 as f64, 0.5, 0.0, 0.0);
    let id = player.id;
    assert!(cl.add_entity(Box::new(player)));
    play.level = Some(cl);
    play.player = Some(id);
    play.game_mode = Some(pc_client::gamemode::MultiPlayerGameMode::new(false));
    play
}

#[test]
fn gui_scale_matches_java() {
    let data = read_gz("gui.txt.gz");
    let mut n = 0;
    for line in data.lines().filter(|l| l.starts_with("scale ")) {
        let t: Vec<&str> = line.split(' ').collect();
        let s = ScreenSizeCalculator::new(int(t[3]), int(t[1]), int(t[2]));
        let got = (s.scale, s.get_width(), s.get_height(), s.exact_width, s.exact_height);
        let want = (int(t[4]), int(t[5]), int(t[6]), t[7].parse::<f64>().unwrap(), t[8].parse::<f64>().unwrap());
        assert_eq!(got, want, "{line}");
        n += 1;
    }
    assert_eq!(n, 70);
}

/// The screen the reference called `name`, made for `play`.
fn make(name: &str, play: &mut Play) -> Box<dyn Screen> {
    let chest = |play: &mut Play, title: &str, size: i32| {
        play.with_player(|p, _| {
            let container = ContainerRef::Owned(Box::new(SimpleContainer::new(title, size)));
            p.container_menu = Some(Box::new(ContainerMenu::with_size(container, size)));
        });
    };
    match name {
        "pause" => screen_for(Kind::Pause),
        "death" => screen_for(Kind::Death),
        "in_bed" => screen_for(Kind::InBed),
        "chat" => screen_for(Kind::Chat),
        "receiving" => screen_for(Kind::ReceivingLevel { tick_count: 0 }),
        "disconnected" => screen_for(Kind::Disconnected {
            title: "disconnect.lost",
            reason: "disconnect.genericReason".into(),
            detail: "Server closed".into(),
        }),
        "effects" => {
            play.effects_tabs.tab = 0;
            screen_for(Kind::Effects)
        }
        "effects_items" => {
            play.effects_tabs.tab = 1;
            play.effects_tabs.item_page = 0;
            screen_for(Kind::Effects)
        }
        "achievements" => gui::achievement_screen(),
        "statistics" => gui::statistics_screen(screen_for(Kind::Pause)),
        "sign" => screen_for(Kind::TextEdit { x: 0, y: 64, z: 0 }),
        "inventory" => screen_for(Kind::Inventory),
        "chest" => {
            chest(play, "Chest", 27);
            screen_for(Kind::Container)
        }
        "large_chest" => {
            chest(play, "Large chest", 54);
            screen_for(Kind::Container)
        }
        "crafting" => screen_for(Kind::Crafting),
        "furnace" => screen_for(Kind::Furnace),
        "dispenser" => screen_for(Kind::Trap),
        _ => panic!("no screen {name}"),
    }
}

#[test]
fn screens_lay_out_as_java() {
    let data = read_gz("gui.txt.gz");
    let mut bare = bare_play();
    let mut with_player = play_with_player();
    let mut screen: Option<(String, Box<dyn Screen>)> = None;
    let (mut buttons, mut lists, mut values) = (0, 0, 0);
    let mut next_button = 0;
    let mut next_list = 0;
    let mut screens = 0;
    let finish = |screen: &Option<(String, Box<dyn Screen>)>, next_button: usize| {
        if let Some((name, s)) = screen {
            assert_eq!(s.base().buttons.len(), next_button, "{name}: the number of buttons");
        }
    };
    for line in data.lines() {
        let t: Vec<&str> = line.split(' ').collect();
        match t[0] {
            "screen" => {
                finish(&screen, next_button);
                let (name, w, h, gs) = (t[1], int(t[2]), int(t[3]), int(t[4]));
                let container =
                    matches!(name, "inventory" | "chest" | "large_chest" | "crafting" | "furnace" | "dispenser");
                let play = if container { &mut with_player } else { &mut bare };
                play.width = w;
                play.height = h;
                play.options.gui_scale = gs;
                let mut s = make(name, play);
                let (gw, gh) = play.gui_size();
                init_screen(&mut *s, play, gw, gh);
                screen = Some((format!("{name} {w}x{h} scale {gs}"), s));
                next_button = 0;
                next_list = 0;
                screens += 1;
            }
            "button" => {
                let (name, s) = screen.as_ref().unwrap();
                let b = s.base().buttons.get(next_button).unwrap_or_else(|| panic!("{name}: no button {next_button}"));
                let got = (b.id, b.x, b.y, b.get_width(), b.get_height(), b.active, b.msg.clone());
                let want = (int(t[1]), int(t[2]), int(t[3]), int(t[4]), int(t[5]), t[6] == "1", unhex(t[7]));
                assert_eq!(got, want, "{name}: button {next_button}");
                next_button += 1;
                buttons += 1;
                values += 7;
            }
            "picture" => {
                let (name, s) = screen.as_ref().unwrap();
                let c: &AbstractContainerScreen = s.container().unwrap_or_else(|| panic!("{name} has a picture"));
                let got = (c.get_left_pos(), c.get_top_pos(), c.image_width, c.image_height);
                assert_eq!(got, (int(t[1]), int(t[2]), int(t[3]), int(t[4])), "{name}: the picture");
                values += 4;
            }
            "list" => {
                let (name, s) = screen.as_ref().unwrap();
                let stats = s.as_any().downcast_ref::<StatisticsScreen>().expect("the statistics screen");
                let (list, _) = stats.lists()[next_list];
                assert_eq!(
                    (list.y0, list.y1, list.item_height),
                    (int(t[1]), int(t[2]), int(t[3])),
                    "{name}: list {next_list}"
                );
                next_list += 1;
                lists += 1;
                values += 3;
            }
            _ => {}
        }
    }
    finish(&screen, next_button);
    eprintln!("{screens} screen layouts: {buttons} buttons, {lists} lists, {values} values match");
    assert!(screens == 17 * 28 && buttons > 1000 && lists == 84);
}

/// The menu the reference's screen showed, as the Rust player holds it.
fn menu(name: &str) -> AbstractContainerMenu {
    match name {
        "inventory" => InventoryMenu::new(true),
        "large_chest" => {
            ContainerMenu::with_size(ContainerRef::Owned(Box::new(SimpleContainer::new("Large chest", 54))), 54)
        }
        "furnace" => FurnaceMenu::new(ContainerRef::Owned(Box::new(FurnaceBlockEntity::new()))),
        _ => panic!("no menu {name}"),
    }
}

#[test]
fn container_clicks_match_java() {
    let data = read_gz("gui.txt.gz");
    let mut play = play_with_player();
    let mut clicks = 0;
    for line in data.lines().filter(|l| l.starts_with("crow ")) {
        let t: Vec<&str> = line.split(' ').collect();
        let (name, w, h, gs, y) = (t[1], int(t[2]), int(t[3]), int(t[4]), int(t[5]));
        play.width = w;
        play.height = h;
        play.options.gui_scale = gs;
        if name == "large_chest" {
            play.with_player(|p, _| p.container_menu = Some(Box::new(menu(name))));
        } else if name == "furnace" {
            play.with_player(|p, _| p.container_menu = Some(Box::new(menu(name))));
        } else {
            play.with_player(|p, _| p.container_menu = None);
        }
        let kind = match name {
            "inventory" => Kind::Inventory,
            "large_chest" => Kind::Container,
            _ => Kind::Furnace,
        };
        let mut s = screen_for(kind);
        let (gw, gh) = play.gui_size();
        init_screen(&mut *s, &mut play, gw, gh);
        let c = s.container().unwrap();
        let m = menu(name);
        let runs: Vec<(i32, i32)> = t[6..].chunks(2).map(|p| (int(p[0]), int(p[1]))).collect();
        let (x0, x1) = (c.get_left_pos() - 3, c.get_left_pos() + c.image_width + 3);
        assert_eq!(runs[0].0, x0, "{line}");
        for x in x0..x1 {
            let want = runs.iter().rev().find(|(rx, _)| *rx <= x).unwrap().1;
            let got = c.clicked_slot(&m, x, y);
            assert_eq!(got, want, "{name} {w}x{h} scale {gs}: a click at {x}, {y}");
            clicks += 1;
        }
    }
    eprintln!("{clicks} clicks match");
    assert!(clicks > 50000);
}

/// One HUD case's state, set on the game as the reference set it.
fn set_case(play: &mut Play, name: &str) {
    let p = |play: &mut Play, f: &mut dyn FnMut(&mut LocalPlayer)| {
        play.with_player(|p, _| f(p));
    };
    if let Some(rest) = name.strip_prefix('h') {
        let v: Vec<i32> = rest.split('_').map(int).collect();
        play.gui.tick_count = v[3];
        p(play, &mut |pl| {
            pl.health = v[0];
            pl.last_health = v[1];
            pl.invulnerable_time = v[2];
        });
    } else if let Some(rest) = name.strip_prefix("armour") {
        let v: Vec<i32> = rest.split('_').map(int).collect();
        const ARMOUR: [[i32; 4]; 5] = [
            [298, 299, 300, 301],
            [302, 303, 304, 305],
            [306, 307, 308, 309],
            [310, 311, 312, 313],
            [314, 315, 316, 317],
        ];
        let (k, worn) = (v[0], v[1]);
        p(play, &mut |pl| {
            pl.health = 20;
            pl.invulnerable_time = 0;
            for i in 0..4 {
                pl.inventory.armor[3 - i] =
                    (i < worn as usize).then(|| ItemStack::new(ARMOUR[k as usize][i], 1, k * 7 + i as i32 * 3));
            }
        });
    } else if let Some(rest) = name.strip_prefix("air") {
        let air = int(rest);
        p(play, &mut |pl| {
            pl.inventory.armor = Default::default();
            pl.move_to(10.5, 60.0 + 1.62f32 as f64, 0.5, 0.0, 0.0);
            pl.air_supply = air;
        });
    } else if let Some(rest) = name.strip_prefix("pop") {
        let _ = rest;
        p(play, &mut |pl| {
            pl.air_supply = 300;
            pl.move_to(0.5, 64.0 + 1.62f32 as f64, 0.5, 0.0, 0.0);
            pl.inventory.items[1].as_mut().unwrap().pop_time = 5;
            pl.inventory.items[4].as_mut().unwrap().pop_time = 2;
        });
    } else if let Some(rest) = name.strip_prefix("sleep") {
        let sleep = int(rest);
        p(play, &mut |pl| {
            pl.inventory.items[1].as_mut().unwrap().pop_time = 0;
            pl.inventory.items[4].as_mut().unwrap().pop_time = 0;
            pl.sleep_counter = sleep;
        });
    }
}

#[test]
fn hud_draws_as_java() {
    let data = read_gz("gui.txt.gz");
    let mut play = play_with_player();
    let hotbar = [
        (1, 1, 0),
        (3, 64, 0),
        (276, 1, 400),
        (260, 5, 0),
        (50, 33, 0),
        (0, 0, 0),
        (35, 7, 14),
        (0, 0, 0),
        (325, 1, 0),
    ];
    play.with_player(|p, _| {
        for (i, &(id, count, aux)) in hotbar.iter().enumerate() {
            p.inventory.items[i] = (id != 0).then(|| ItemStack::new(id, count, aux));
        }
    });
    let font = play.font.clone();
    let mut cases = Vec::new();
    for line in data.lines() {
        if line.starts_with("hud ") {
            cases.push((line.to_string(), Vec::new()));
        } else if let Some((_, calls)) = cases.last_mut()
            && ["blit ", "fill ", "text ", "item ", "deco "].iter().any(|k| line.starts_with(k))
        {
            calls.push(line.to_string());
        }
    }
    let mut n = 0;
    let mut values = 0;
    let mut chat_done = false;
    let mut record_started = false;
    for (index, (head, want)) in cases.iter().enumerate() {
        let t: Vec<&str> = head.split(' ').collect();
        let (name, w, h, gs) = (t[1], int(t[2]), int(t[3]), int(t[4]));
        let a = f32::from_bits(t[5].parse::<u32>().unwrap());
        play.width = w;
        play.height = h;
        play.options.gui_scale = gs;
        if name.starts_with('h') {
            play.with_player(|p, _| p.inventory.selected = index as i32 % 9);
        }
        set_case(&mut play, name);
        if name.starts_with("chat") && !chat_done {
            chat_done = true;
            play.with_player(|p, _| p.sleep_counter = 0);
            let lines = [
                "Hello",
                "The second line",
                "\u{a7}eA yellow line",
                "A line long enough that the chat has to cut it into two lines, as b1.7.3's did",
                "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{43c}\u{438}\u{440}!",
            ];
            for i in 0..12 {
                play.gui.add_message(&font, &format!("{} {i}", lines[i % lines.len()]));
                for _ in 0..17 {
                    play.gui.tick();
                }
            }
        }
        if name == "chat_faded" {
            for _ in 0..300 {
                play.gui.tick();
            }
        }
        if name == "chat_open" {
            play.screen = Some(screen_for(Kind::Chat));
        }
        if name.starts_with("record") && !record_started {
            record_started = true;
            play.screen = None;
            let i18n = std::mem::take(&mut play.i18n);
            play.gui.set_now_playing(&i18n, "C418 - 13");
            play.i18n = i18n;
        }
        let mut log = Vec::new();
        let mut gui = std::mem::take(&mut play.gui);
        {
            let mut g = GuiGraphics::logging(&font, &mut log);
            gui.render(&play, &mut g, &HudFrame::default(), a, false);
        }
        play.gui = gui;
        let got: Vec<String> = log.iter().filter_map(java_line).collect();
        assert_eq!(&got, want, "{head}");
        values += want.len();
        n += 1;
        if name.starts_with("chat") && name != "chat_faded" && name != "chat_open" {
            for _ in 0..7 {
                play.gui.tick();
            }
        }
        if name.starts_with("record") {
            for _ in 0..3 {
                play.gui.tick();
            }
        }
    }
    eprintln!("{n} HUDs, {values} draws match");
    assert!(n > 300);
}

/// A logged call as the reference wrote it, for those it wrote.
fn java_line(c: &GuiCall) -> Option<String> {
    let hex = |s: &str| {
        if s.is_empty() { "-".to_string() } else { s.bytes().map(|b| format!("{b:02x}")).collect() }
    };
    Some(match c {
        GuiCall::BlitImage { path, image_w, image_h, u, v, x, y, w, h } => {
            format!("blit {path} {image_w} {image_h} {u} {v} {x} {y} {w} {h}")
        }
        GuiCall::Fill { x0, y0, x1, y1, col } => format!("fill {x0} {y0} {x1} {y1} {col}"),
        GuiCall::Text { text, x, y, color, shadow } => format!("text {} {x} {y} {color} {}", *shadow as i32, hex(text)),
        GuiCall::Item { id, aux, count, x, y } => format!("item {id} {aux} {count} {x} {y}"),
        GuiCall::ItemDecorations { id, count, damage, x, y } => format!("deco {id} {count} {damage} {x} {y}"),
        _ => return None,
    })
}
