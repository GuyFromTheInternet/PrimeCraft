//! The client's own frame, offscreen, of a level a scripted server sent: the login, 7 × 7 chunks of the test terrain
//! lit down each column, the player put down by the server. The picture must show terrain under the sky, and a block
//! the server sets afterwards must change it; the mobs the server adds, the particles of its level events, the item
//! in the hand and an item flying to the player must each show. Skipped where there is no GPU. The pictures are left
//! in Cargo's temporary folder for a person to look at; with `PRIMECRAFT_REFERENCE_TEXTURES` set they use the Java
//! game's textures (never commit those).

mod common;

use common::terrain_chunk;
use pc_assets::RgbaImage;
use pc_client::config::ClientConfig;
use pc_client::game::{Client, ClientError};
use pc_core::EntityId;
use pc_core::phys::HitResult;
use pc_core::pos::BlockPos;
use pc_protocol::packet::{EntityData, NetItem, PlayerPosition, Rotation};
use pc_protocol::{
    ChunkSnapshot, ClientboundPacket, LocalServer, ServerLauncher, ServerLink, ServerStatus, ServerboundPacket,
    memory_pair,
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

#[test]
fn client_draws_the_level_the_server_sent() {
    let (link, server) = memory_pair();
    let mut link = Some(link);
    let launcher: ServerLauncher = Box::new(move |_| {
        let link = link.take().ok_or("one client only")?;
        Ok((Box::new(Scripted) as Box<dyn LocalServer>, link))
    });
    let config = ClientConfig { width: 256, height: 144, vsync: false, ..ClientConfig::default() };
    let mut client = match Client::start_offscreen(&config, launcher) {
        Ok(client) => client,
        Err(ClientError::Gpu(e)) => {
            eprintln!("no GPU, skipped: {e}");
            return;
        }
        Err(e) => panic!("the client did not start: {e}"),
    };
    assert!(matches!(server.try_recv(), Ok(Some(ServerboundPacket::Hello { .. }))), "the client says hello");

    // The sky alone, before the server lets the player in.
    client.render(0.0);
    let waiting = client.read_frame().unwrap();

    let send = |p| server.send(p).unwrap();
    send(ClientboundPacket::Welcome {
        entity: EntityId(1234),
        seed: 42,
        dimension: 0,
        level_time: 6000,
        spawn: BlockPos::new(0, 64, 0),
    });
    for cx in -3..=3 {
        for cz in -3..=3 {
            let mut chunk = terrain_chunk(cx, cz);
            chunk.recalc_heightmap_columns(false);
            send(ClientboundPacket::ChunkVisibility { x: cx, z: cz, visible: true });
            send(ClientboundPacket::ChunkData(Arc::new(ChunkSnapshot::capture(&chunk))));
        }
    }
    // Standing south-east of the tower, looking north-west at it, the ladder's column and the pillar.
    send(ClientboundPacket::MovePlayer {
        pos: Some(PlayerPosition { x: 4.5, y: 64.0 + 1.62f32 as f64, y_view: 64.0, z: 4.5 }),
        rot: Some(Rotation { y_rot: 135.0, x_rot: 15.0 }),
        on_ground: true,
    });
    for _ in 0..5 {
        client.tick();
    }
    assert!(client.is_joined(), "the server let the player in");
    assert!(client.play.screen.is_none(), "the waiting screen closed: {:?}", client.play.screen);
    let joined = settled(&mut client);
    let path = save(&joined, "client_draws_joined.png");

    let (w, h) = (joined.width, joined.height);
    let lower = changed(&waiting, &joined, 0, h / 2, w, h);
    assert!(lower > (w * h / 4) as usize, "terrain below the horizon: {lower} pixels differ from the sky ({path:?})");
    let mut colours: Vec<[u8; 4]> =
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| pixel(&joined, x, y)).collect();
    colours.sort_unstable();
    colours.dedup();
    assert!(colours.len() > 50, "a picture of the level, not a fill: {} colours ({path:?})", colours.len());

    // A wall of gold the server builds in front of the player shows in the next frame.
    for y in 64..70 {
        for d in -2..=2 {
            send(ClientboundPacket::BlockUpdate { x: 2 + d, y, z: 2 - d, block: 41, data: 0 });
        }
    }
    client.tick();
    let built = settled(&mut client);
    let after = save(&built, "client_draws_built.png");
    let wall = changed(&joined, &built, w / 4, h / 4, w * 3 / 4, h * 3 / 4);
    assert!(wall > (w * h / 16) as usize, "the wall shows: {wall} pixels changed ({after:?})");
    eprintln!("client frames: {path:?}, {after:?}");
    client.shutdown();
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

#[test]
fn client_draws_mobs_particles_and_the_hand() {
    let Some((mut client, server)) = join(427, 240, true) else { return };
    let send = |p| server.send(p).unwrap();
    let (w, h) = (427, 240);

    // The hand: the bare arm, gone with the GUI hidden (F1).
    let arm = settled(&mut client);
    client.play.options.hide_gui = true;
    let no_hand = settled(&mut client);
    client.play.options.hide_gui = false;
    let hand = changed(&arm, &no_hand, w / 2, h / 2, w, h);
    let path = save(&arm, "client_draws_arm.png");
    assert!(hand > 1000, "the arm shows at the bottom right: {hand} pixels differ without it ({path:?})");

    // A sword in the hotbar's first slot, raised into the hand over the next ticks.
    send(ClientboundPacket::ContainerSetSlot { container: 0, slot: 36, item: Some(NetItem::new(276, 1, 0)) });
    for _ in 0..12 {
        client.tick();
    }
    let sword = settled(&mut client);
    let path = save(&sword, "client_draws_sword.png");
    let held = changed(&arm, &sword, w / 2, h / 2, w, h);
    assert!(held > 1000, "the sword shows in the hand: {held} pixels differ from the arm ({path:?})");

    // Mobs before the player, to the left of the sword. A few ticks with nothing new change nothing there.
    for _ in 0..3 {
        client.tick();
    }
    let still = settled(&mut client);
    let left = |a: &RgbaImage, b: &RgbaImage| changed(a, b, 0, h / 3, w / 2, h);
    let drift = left(&sword, &still);
    let mobs = [(90, -0.5, 2.5), (91, -1.5, 1.0), (92, 0.5, 0.0), (54, 1.0, 4.5), (50, -2.0, 3.5)];
    for (i, &(kind, x, z)) in mobs.iter().enumerate() {
        let data = EntityData(Vec::new());
        send(ClientboundPacket::AddMob {
            entity: EntityId(500 + i as i32),
            kind,
            x,
            y: 64.0,
            z,
            y_rot: 0.0,
            x_rot: 0.0,
            data,
        });
    }
    for _ in 0..3 {
        client.tick();
    }
    let with_mobs = settled(&mut client);
    let path = save(&with_mobs, "client_draws_mobs.png");
    let shown = left(&still, &with_mobs);
    assert!(drift < 200, "the ticks alone change little: {drift} pixels");
    assert!(shown > 4000, "the mobs show: {shown} pixels changed ({path:?})");

    // A block of grass broken into chips, as the server breaks one (the block gone, then the event), and a
    // dispenser's smoke, in front of the player: drawn, and gone when the particles are cleared.
    send(ClientboundPacket::BlockUpdate { x: 2, y: 63, z: 1, block: 0, data: 0 });
    send(ClientboundPacket::LevelEvent { event: 2001, x: 2, y: 63, z: 1, data: 2 });
    send(ClientboundPacket::LevelEvent { event: 2000, x: 1, y: 64, z: 2, data: 4 });
    client.tick();
    let count = client.play.particles.as_ref().map_or(0, |p| p.count_particles());
    assert!(count > 20, "the events made particles: {count}");
    let with_particles = settled(&mut client);
    let path = save(&with_particles, "client_draws_particles.png");
    client.play.particles.as_mut().unwrap().set_level();
    let cleared = settled(&mut client);
    let particles = changed(&with_particles, &cleared, 0, 0, w, h);
    assert!(particles > 300, "the particles show: {particles} pixels differ without them ({path:?})");

    // An item on the ground the player picks up flies to the player as it goes (TakeAnimationParticle).
    let diamond = NetItem::new(264, 1, 0);
    send(ClientboundPacket::AddItemEntity {
        entity: EntityId(600),
        item: diamond,
        x: 1.5,
        y: 64.2,
        z: 1.5,
        xd: 0.0,
        yd: 0.0,
        zd: 0.0,
    });
    client.tick();
    send(ClientboundPacket::TakeItemEntity { item: EntityId(600), player: EntityId(1234) });
    client.tick();
    client.render(0.5);
    let flying = client.read_frame().unwrap();
    let path = save(&flying, "client_draws_take.png");
    client.play.particles.as_mut().unwrap().set_level();
    client.render(0.5);
    let gone = client.read_frame().unwrap();
    let item = changed(&flying, &gone, 0, 0, w, h);
    assert!(item > 50, "the item flying to the player shows: {item} pixels differ without it ({path:?})");

    // Looking down at the grass within reach, the block under the crosshair is outlined: gone with no hit result. (Not
    // at exactly 135 degrees from x = z: that ray runs through the blocks' corners, where b1.7.3's `clip` goes back and
    // forth between two blocks until it gives up, and finds nothing.)
    client.play.with_player(|p, _| {
        (p.y_rot, p.y_rot_o) = (130.0, 130.0);
        (p.x_rot, p.x_rot_o) = (50.0, 50.0);
    });
    let outlined = settled(&mut client);
    let path = save(&outlined, "client_draws_outline.png");
    assert!(
        matches!(client.play.hit_result, Some(HitResult::Tile { y: 63, .. })),
        "the crosshair is on the grass: {:?}",
        client.play.hit_result
    );
    let game_mode = client.play.game_mode.take();
    client.play.hit_result = None;
    let plain = settled(&mut client);
    client.play.game_mode = game_mode;
    let outline = changed(&outlined, &plain, 0, 0, w, h);
    assert!(outline > 100, "the outline shows: {outline} pixels differ without it ({path:?})");
    eprintln!(
        "pixels changed: arm {hand}, sword {held}, mobs {shown} (drift {drift}), {count} particles {particles}, \
         taken item {item}, outline {outline}; frames: {path:?}"
    );
    client.shutdown();
}
