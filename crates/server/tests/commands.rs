//! The dedicated server's lists and commands, end to end on a server in memory driven tick by tick: the white-list
//! keeps a stranger out until the console adds it; a player's command runs only once it is an operator, and the
//! operators see each command; `give`, `time`, `kick`, `ban` and `stop` do what b1.7.3's did.

use crossbeam_channel::Sender;
use pc_protocol::packet::PlayerPosition;
use pc_protocol::{ClientLink, ClientboundPacket, PROTOCOL_VERSION, ServerLink, ServerboundPacket, WorldSettings};
use pc_server::command::CommandIssuer;
use pc_server::server_players::PlayerLists;
use pc_server::server_properties::ServerProperties;
use pc_server::stats::Stats;
use pc_server::{MinecraftServer, ServerOptions};
use pc_world::dimension::DimensionKind;
use pc_world::dimension::flat::FlatLayers;
use std::path::PathBuf;
use std::sync::Arc;

struct Test {
    server: MinecraftServer,
    incoming: Sender<ServerLink>,
    dir: PathBuf,
}

/// What a client heard: chat lines, items that came into view, and why it was let go.
#[derive(Default)]
struct Heard {
    chat: Vec<String>,
    items: Vec<(i32, i32)>,
    disconnect: Option<String>,
}

impl Test {
    fn start(name: &str) -> Test {
        let dir = std::env::temp_dir().join(format!("pc-server-commands-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (incoming, rx) = crossbeam_channel::unbounded();
        let settings = WorldSettings {
            name: "commands".into(),
            level_name: None,
            seed: 4,
            username: String::new(),
            start_time: 0,
        };
        let mut options = ServerOptions::dedicated(settings, PathBuf::new());
        options.world_dir = None;
        options.overworld = DimensionKind::Flat(FlatLayers::parse("7,2*3,2").unwrap());
        options.view_distance = 3;
        // These clients never fall, so they hang in the air where they are put.
        options.rules.allow_flight = true;
        let mut server = MinecraftServer::new(options, rx, Arc::new(Stats::default())).unwrap();
        let properties = ServerProperties::load(dir.join("server.properties"));
        server.set_files(properties, PlayerLists::load(&dir, true));
        Test { server, incoming, dir }
    }

    fn connect(&self, name: &str) -> ClientLink {
        let (client, server_end) = pc_protocol::memory_pair();
        self.incoming.send(server_end).unwrap();
        client.send(ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: name.into() }).unwrap();
        client
    }

    fn console(&self, command: &str) {
        self.server.queue_command(command, CommandIssuer::Console);
    }

    /// Ticks, with each client answering as b1.7.3's did, and gathers what they heard.
    fn ticks(&mut self, n: usize, clients: &[&ClientLink]) -> Vec<Heard> {
        let mut heard: Vec<Heard> = clients.iter().map(|_| Heard::default()).collect();
        for _ in 0..n {
            self.server.tick();
            for (c, h) in clients.iter().zip(&mut heard) {
                let mut placed = false;
                while let Ok(Some(packet)) = c.try_recv() {
                    match packet {
                        ClientboundPacket::Chat { message } => h.chat.push(message),
                        ClientboundPacket::Disconnect { reason } => h.disconnect = Some(reason),
                        ClientboundPacket::AddItemEntity { item, .. } => h.items.push((item.id, item.count)),
                        ClientboundPacket::MovePlayer { pos: Some(p), rot, .. } => {
                            let pos = Some(PlayerPosition { x: p.x, y: p.y_view, y_view: p.y, z: p.z });
                            let _ = c.send(ServerboundPacket::MovePlayer { pos, rot, on_ground: false });
                            placed = true;
                        }
                        _ => {}
                    }
                }
                if !placed && h.disconnect.is_none() {
                    let _ = c.send(ServerboundPacket::MovePlayer { pos: None, rot: None, on_ground: true });
                }
            }
        }
        heard
    }
}

impl Drop for Test {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn lists_and_commands() {
    let mut t = Test::start("lists");
    std::fs::write(t.dir.join("ops.txt"), "Admin\n").unwrap();
    t.server.lists = Some(PlayerLists::load(&t.dir, true));

    // The white-list is on: a stranger is refused, an operator let in.
    let steve = t.connect("Steve");
    let heard = t.ticks(3, &[&steve]);
    assert_eq!(heard[0].disconnect.as_deref(), Some("You are not white-listed on this server!"));
    let admin = t.connect("Admin");
    t.ticks(5, &[&admin]);
    assert_eq!(t.server.player_count(), 1, "the operator is in");

    // The console white-lists Steve; the operator sees it done.
    t.console("whitelist add Steve");
    let heard = t.ticks(1, &[&admin]);
    assert!(heard[0].chat.contains(&"§7(CONSOLE: Added steve to white-list)".to_owned()), "{:?}", heard[0].chat);
    let steve = t.connect("Steve");
    t.ticks(5, &[&admin, &steve]);
    assert_eq!(t.server.player_count(), 2, "Steve is in");

    // Steve's command is not run until he is an operator.
    steve.send(ServerboundPacket::Chat { message: "/time set 1000".into() }).unwrap();
    t.ticks(2, &[&admin, &steve]);
    assert_ne!(t.server.levels[0].level.get_time(), 1000);
    t.console("op steve");
    let heard = t.ticks(1, &[&admin, &steve]);
    assert!(heard[1].chat.contains(&"§eYou are now op!".to_owned()), "{:?}", heard[1].chat);
    steve.send(ServerboundPacket::Chat { message: "/time set 1000".into() }).unwrap();
    let heard = t.ticks(1, &[&admin, &steve]);
    assert!(heard[0].chat.contains(&"§7(Steve: Set time to 1000)".to_owned()), "{:?}", heard[0].chat);
    assert!((1000..1003).contains(&t.server.levels[0].level.get_time()));
    assert!((1000..1003).contains(&t.server.levels[1].level.get_time()), "every level's clock is set");

    // `give`: an item Steve drops at his feet, which he sees.
    t.console("give steve 264 70");
    let heard = t.ticks(3, &[&admin, &steve]);
    assert!(heard[1].items.contains(&(264, 64)), "64 diamonds, not 70: {:?}", heard[1].items);
    // An unknown id is said, one outside the item table fails as Java's threw, and the queue goes on next tick.
    t.console("give steve 255");
    t.console("give steve 99999");
    t.console("list");
    t.ticks(1, &[&admin, &steve]);

    // A player's `list` comes back to it, grey.
    steve.send(ServerboundPacket::Chat { message: "/list".into() }).unwrap();
    let heard = t.ticks(1, &[&admin, &steve]);
    assert!(heard[1].chat.contains(&"§7Connected players: Admin, Steve".to_owned()), "{:?}", heard[1].chat);

    // Kicked, then banned: the ban keeps him out.
    t.console("kick STEVE");
    let heard = t.ticks(2, &[&admin, &steve]);
    assert_eq!(heard[1].disconnect.as_deref(), Some("Kicked by admin"));
    t.console("ban Steve");
    t.ticks(1, &[&admin]);
    let steve = t.connect("Steve");
    let heard = t.ticks(3, &[&steve]);
    assert_eq!(heard[0].disconnect.as_deref(), Some("You are banned from this server!"));
    let bans = std::fs::read_to_string(t.dir.join("banned-players.txt")).unwrap();
    assert_eq!(bans.trim(), "steve");

    t.console("stop");
    t.ticks(1, &[&admin]);
    assert!(t.server.stop_requested());
}
