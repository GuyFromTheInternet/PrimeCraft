//! The interface over a level a scripted server sent, offscreen: the HUD with items, health and armour, the chat, and
//! every screen play opens (the pause menu, the inventory with an item's name under the mouse, the chest, the large
//! chest, the workbench, the furnace burning, the dispenser, death, the debug screen). Each must change the picture
//! where it draws. Skipped where there is no GPU. The pictures are left in Cargo's temporary folder (`gui_*.png`) for
//! a person to look at; with `PRIMECRAFT_REFERENCE_TEXTURES` set they use the Java game's textures (never commit
//! those).

mod common;

use common::terrain_chunk;
use pc_assets::RgbaImage;
use pc_client::config::ClientConfig;
use pc_client::game::play::Screen;
use pc_client::game::{Client, ClientError};
use pc_core::EntityId;
use pc_core::pos::BlockPos;
use pc_protocol::packet::{ContainerKind, NetItem, PlayerPosition, Rotation};
use pc_protocol::{
    ChunkSnapshot, ClientboundPacket, LocalServer, ServerLauncher, ServerLink, ServerStatus, memory_pair,
};
use std::path::PathBuf;
use std::sync::Arc;

/// The scripted server's stand-in for a running server: nothing to stop.
struct Scripted;

impl LocalServer for Scripted {
    fn status(&self) -> ServerStatus {
        ServerStatus::default()
    }

    fn stop(self: Box<Self>) {}
}

fn save(image: &RgbaImage, name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, pc_assets::encode_png(image)).unwrap();
    path
}

fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * image.width + x) * 4) as usize;
    image.pixels[i..i + 4].try_into().unwrap()
}

/// Draws until two frames in a row are the same: the level's renderer builds its sections on its own threads, and new
/// ones fade in.
fn settled(client: &mut Client) -> RgbaImage {
    let mut last = None;
    for _ in 0..400 {
        client.render(0.0);
        let frame = client.read_frame().unwrap();
        if last.as_ref().is_some_and(|l: &RgbaImage| l.pixels == frame.pixels) {
            return frame;
        }
        last = Some(frame);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the picture never settled");
}

/// How many pixels of a box differ between two pictures.
fn changed(a: &RgbaImage, b: &RgbaImage, x0: u32, y0: u32, x1: u32, y1: u32) -> usize {
    (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| pixel(a, x, y) != pixel(b, x, y)).count()
}

/// Starts a client of `width` × `height` against a scripted server, and lets it join the test terrain at noon, standing
/// south-east of the tower and looking north-west at it, slightly down. `None` where there is no GPU.
fn join(width: u32, height: u32, fixed_time: bool) -> Option<(Client, ServerLink)> {
    let (link, server) = memory_pair();
    let mut link = Some(link);
    let launcher: ServerLauncher = Box::new(move |_| {
        let link = link.take().ok_or("one client only")?;
        Ok((Box::new(Scripted) as Box<dyn LocalServer>, link))
    });
    let config = ClientConfig { width, height, vsync: false, ..ClientConfig::default() };
    let mut client = match Client::start_offscreen(&config, launcher) {
        Ok(client) => client,
        Err(ClientError::Gpu(e)) => {
            eprintln!("no GPU, skipped: {e}");
            return None;
        }
        Err(e) => panic!("the client did not start: {e}"),
    };
    let send = |p| server.send(p).unwrap();
    send(ClientboundPacket::Welcome {
        entity: EntityId(1234),
        seed: 42,
        dimension: 0,
        level_time: 6000,
        spawn: BlockPos::new(0, 64, 0),
    });
    if fixed_time {
        // The sun held at noon, so ticks change nothing but what moves.
        send(ClientboundPacket::SetTime { time: 6000, tick_time: 6000, day_time_speed: 1, fixed_day_time: Some(6000) });
    }
    for cx in -3..=3 {
        for cz in -3..=3 {
            let mut chunk = terrain_chunk(cx, cz);
            chunk.recalc_heightmap_columns(false);
            send(ClientboundPacket::ChunkVisibility { x: cx, z: cz, visible: true });
            send(ClientboundPacket::ChunkData(Arc::new(ChunkSnapshot::capture(&chunk))));
        }
    }
    send(ClientboundPacket::MovePlayer {
        pos: Some(PlayerPosition { x: 4.5, y: 64.0 + 1.62f32 as f64, y_view: 64.0, z: 4.5 }),
        rot: Some(Rotation { y_rot: 135.0, x_rot: 15.0 }),
        on_ground: true,
    });
    for _ in 0..5 {
        client.tick();
    }
    assert!(client.is_joined(), "the server let the player in");
    Some((client, server))
}

/// Draws the frame `name` and checks that it differs from `before` in at least `least` pixels of the box.
#[allow(clippy::too_many_arguments)]
fn shows(client: &mut Client, before: &RgbaImage, name: &str, least: usize, b: [u32; 4]) -> RgbaImage {
    let frame = settled(client);
    let path = save(&frame, &format!("gui_{name}.png"));
    let n = changed(before, &frame, b[0], b[1], b[2], b[3]);
    assert!(n >= least, "{name}: {n} pixels changed in {b:?} ({path:?})");
    frame
}

#[test]
fn gui_draws_the_hud_and_every_screen() {
    let (w, h) = (854u32, 480u32);
    let Some((mut client, server)) = join(w, h, true) else { return };
    let send = |p| server.send(p).unwrap();
    let full = [0, 0, w, h];

    // The HUD with an empty hotbar, then with items, health and armour.
    let bare = settled(&mut client);
    save(&bare, "gui_hud_bare.png");
    let items = [(1, 1, 0), (3, 64, 0), (276, 1, 400), (260, 5, 0), (50, 33, 0), (17, 12, 2), (325, 1, 0), (35, 7, 14)];
    for (i, &(id, count, aux)) in items.iter().enumerate() {
        send(ClientboundPacket::ContainerSetSlot {
            container: 0,
            slot: 36 + i as i32,
            item: Some(NetItem::new(id, count, aux)),
        });
    }
    for (slot, id) in [(5, 306), (6, 307), (7, 308)] {
        send(ClientboundPacket::ContainerSetSlot { container: 0, slot, item: Some(NetItem::new(id, 1, 0)) });
    }
    send(ClientboundPacket::SetHealth { health: 20 });
    send(ClientboundPacket::SetHealth { health: 13 });
    for _ in 0..12 {
        client.tick();
    }
    let hud = shows(&mut client, &bare, "hud", 1000, [w / 2 - 182, h - 80, w / 2 + 182, h]);

    // Chat: lines over the hotbar, then the chat screen with a message typed.
    for line in [
        "Hello",
        "PrimeCraft speaks Russian too: Привет, мир!",
        "A line long enough that the chat has to cut it into two lines, as b1.7.3's did at 320 pixels across",
    ] {
        send(ClientboundPacket::Chat { message: line.into() });
    }
    client.tick();
    let chat = shows(&mut client, &hud, "chat_lines", 500, [0, h / 2, w / 2, h]);
    client.play.set_screen(Some(Screen::Chat));
    for ch in "hi there".chars() {
        client.play.with_screen(|s, mc| s.key_pressed(mc, ch, 0));
    }
    shows(&mut client, &chat, "chat_screen", 300, [0, h - 40, w / 2, h]);
    client.play.set_screen(None);

    // The pause menu.
    client.play.set_screen(Some(Screen::Pause));
    assert_eq!(client.play.screen.as_ref().map(|s| s.base().buttons.len()), Some(5));
    shows(&mut client, &hud, "pause", 20000, full);
    client.play.set_screen(None);

    // The inventory, the mouse over the sword in the hotbar: its name shows.
    client.play.set_screen(Some(Screen::Inventory));
    let (gw, gh) = client.play.gui_size();
    let scale = (w as i32) / gw;
    let (left, top) = ((gw - 176) / 2, (gh - 166) / 2);
    client.play.mouse_x = (left + 8 + 2 * 18 + 8) * scale;
    client.play.mouse_y = (top + 142 + 8) * scale;
    shows(&mut client, &hud, "inventory", 20000, full);
    client.play.close_container();

    // The containers the server opens: a chest, a large chest, a workbench, a burning furnace, a dispenser.
    let open =
        |kind, size, title: &str| ClientboundPacket::ContainerOpen { container: 1, kind, title: title.into(), size };
    send(open(ContainerKind::Chest, 27, "Chest"));
    send(ClientboundPacket::ContainerSetSlot { container: 1, slot: 4, item: Some(NetItem::new(264, 3, 0)) });
    client.tick();
    assert_eq!(client.play.screen_kind(), Some(Screen::Container));
    shows(&mut client, &hud, "chest", 20000, full);
    client.play.close_container();
    send(open(ContainerKind::Chest, 54, "Large chest"));
    client.tick();
    shows(&mut client, &hud, "large_chest", 20000, full);
    client.play.close_container();
    send(open(ContainerKind::Workbench, 9, "Crafting"));
    client.tick();
    shows(&mut client, &hud, "workbench", 20000, full);
    client.play.close_container();
    send(open(ContainerKind::Furnace, 3, "Furnace"));
    send(ClientboundPacket::ContainerSetSlot { container: 1, slot: 0, item: Some(NetItem::new(15, 4, 0)) });
    send(ClientboundPacket::ContainerSetSlot { container: 1, slot: 1, item: Some(NetItem::new(263, 7, 0)) });
    for (id, value) in [(0, 120), (1, 900), (2, 1600)] {
        send(ClientboundPacket::ContainerSetData { container: 1, id, value });
    }
    client.tick();
    shows(&mut client, &hud, "furnace", 20000, full);
    client.play.close_container();
    send(open(ContainerKind::Dispenser, 9, "Trap"));
    client.tick();
    shows(&mut client, &hud, "dispenser", 20000, full);
    client.play.close_container();

    // The debug screen.
    client.play.options.render_debug = true;
    shows(&mut client, &hud, "debug", 2000, [0, 0, w / 2, h / 3]);
    client.play.options.render_debug = false;

    // The effects screen, both pages.
    client.play.set_screen(Some(Screen::Effects));
    let effects = shows(&mut client, &hud, "effects", 20000, full);
    client.play.with_screen(|s, mc| s.button_clicked(mc, 1));
    shows(&mut client, &effects, "effects_items", 20000, full);
    client.play.with_screen(|s, mc| s.button_clicked(mc, 0));
    client.play.set_screen(None);

    // The achievements' map and the statistics, from the pause menu.
    client.play.open_screen(Some(pc_client::gui::achievement_screen()));
    for _ in 0..3 {
        client.tick();
    }
    shows(&mut client, &hud, "achievements", 20000, full);
    client.play.set_screen(Some(Screen::Pause));
    client.play.open_screen_with_parent(pc_client::gui::statistics_screen);
    shows(&mut client, &hud, "statistics", 20000, full);
    client.play.with_screen(|s, mc| s.button_clicked(mc, 0));
    assert_eq!(client.play.screen_kind(), Some(Screen::Pause), "Done goes back to the pause menu");
    client.play.set_screen(None);

    // A sign the server put up, written on.
    send(ClientboundPacket::BlockUpdate { x: 3, y: 64, z: 2, block: 63, data: 4 });
    send(ClientboundPacket::SignUpdate {
        x: 3,
        y: 64,
        z: 2,
        lines: ["Hello".into(), "".into(), "PrimeCraft".into(), "".into()],
    });
    client.tick();
    client.play.set_screen(Some(Screen::TextEdit { x: 3, y: 64, z: 2 }));
    for ch in "Hi!".chars() {
        client.play.with_screen(|s, mc| s.key_pressed(mc, ch, 0));
    }
    shows(&mut client, &hud, "sign", 20000, full);
    client.play.set_screen(None);

    // The waiting screen, the bed's and the disconnected screen.
    client.play.set_screen(Some(Screen::InBed));
    shows(&mut client, &hud, "in_bed", 3000, full);
    client.play.set_screen(Some(Screen::ReceivingLevel { tick_count: 0 }));
    shows(&mut client, &hud, "receiving", 20000, full);
    client.play.set_screen(Some(Screen::Disconnected {
        title: "disconnect.lost",
        reason: "disconnect.genericReason".into(),
        detail: "Server closed".into(),
    }));
    shows(&mut client, &hud, "disconnected", 20000, full);
    client.play.set_screen(None);

    // Death.
    send(ClientboundPacket::SetHealth { health: 0 });
    for _ in 0..3 {
        client.tick();
    }
    assert_eq!(client.play.screen_kind(), Some(Screen::Death));
    shows(&mut client, &hud, "death", 20000, full);
    client.shutdown();
}
