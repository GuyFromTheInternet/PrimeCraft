//! The client's own frame, offscreen, of a level a scripted server sent: the login, 7 × 7 chunks of the test terrain
//! lit down each column, the player put down by the server. The picture must show terrain under the sky, and a block
//! the server sets afterwards must change it. Skipped where there is no GPU. The pictures are left in Cargo's
//! temporary folder for a person to look at; with `PRIMECRAFT_REFERENCE_TEXTURES` set they use the Java game's
//! textures (never commit those).

mod common;

use common::terrain_chunk;
use pc_assets::RgbaImage;
use pc_client::config::ClientConfig;
use pc_client::game::{Client, ClientError};
use pc_core::EntityId;
use pc_core::pos::BlockPos;
use pc_protocol::packet::{PlayerPosition, Rotation};
use pc_protocol::{
    ChunkSnapshot, ClientboundPacket, LocalServer, ServerLauncher, ServerStatus, ServerboundPacket, memory_pair,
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
