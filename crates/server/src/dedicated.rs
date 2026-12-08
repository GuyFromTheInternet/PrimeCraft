//! The dedicated server's start: its settings from `server.properties`, its lists of names, the listener, the level,
//! then the loop on this thread and a console on another (Java: `MinecraftServer.init`, `run` and `main`).
//!
//! The console's lines are queued as commands, as b1.7.3's were, and run at the end of a tick ([`crate::command`]);
//! `stop` ends the loop, and the world is saved. As in b1.7.3, the end of the console's input does not stop the
//! server. There is no window: b1.7.3's server window, with its list of players (`PlayerNameList`), is the `list`
//! command here.

use crate::command::{CommandIssuer, QueuedCommand};
use crate::net::{AcceptorConfig, ConnectionAcceptor};
use crate::server::{MinecraftServer, ServerOptions};
use crate::server_player::PlayerRules;
use crate::server_players::PlayerLists;
use crate::server_properties::ServerProperties;
use crate::stats::Stats;
use pc_protocol::WorldSettings;
use std::io::BufRead;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

/// What the command line sets over `server.properties` (PrimeCraft's flags; b1.7.3 had none).
#[derive(Clone, Debug, Default)]
pub struct DedicatedArgs {
    /// The server's folder: `server.properties`, the lists and the world are in it. b1.7.3 used the one it was
    /// started in.
    pub dir: PathBuf,
    /// `level-name`.
    pub level_name: Option<String>,
    /// `level-seed`: a number, or any text, whose hash is the seed.
    pub level_seed: Option<String>,
    /// `server-ip`: an address or a host name; empty for every interface.
    pub server_ip: Option<String>,
    /// `server-port`.
    pub server_port: Option<u16>,
}

/// The server could not start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("could not listen on {address}: {source}")]
    Bind { address: String, source: std::io::Error },
    #[error("unknown host {0}")]
    UnknownHost(String),
    #[error("the world could not be opened: {0}")]
    World(String),
}

/// Starts the dedicated server in `args.dir` and runs it until the `stop` command.
pub fn run_dedicated(args: DedicatedArgs) -> Result<(), StartError> {
    tracing::info!("Starting PrimeCraft server version {} (Beta 1.7.3)", env!("CARGO_PKG_VERSION"));
    tracing::info!("Loading properties");
    let mut properties = ServerProperties::load(args.dir.join("server.properties"));
    let server_ip = properties.get_string("server-ip", "");
    let online_mode = properties.get_boolean("online-mode", true);
    let spawn_animals = properties.get_boolean("spawn-animals", true);
    let pvp = properties.get_boolean("pvp", true);
    let allow_flight = properties.get_boolean("allow-flight", false);
    let server_ip = args.server_ip.unwrap_or(server_ip);
    let ip = resolve(&server_ip)?;
    let port = properties.get_int("server-port", pc_protocol::DEFAULT_PORT as i32);
    let port = args.server_port.unwrap_or(port as u16);
    tracing::info!("Starting Minecraft server on {}:{port}", if server_ip.is_empty() { "*" } else { &server_ip });
    let (incoming_tx, incoming) = crossbeam_channel::unbounded();
    let address = SocketAddr::new(ip, port);
    let mut acceptor = match ConnectionAcceptor::bind(address, AcceptorConfig::default(), incoming_tx) {
        Ok(a) => a,
        Err(e) => {
            tracing::warn!("**** FAILED TO BIND TO PORT!");
            tracing::warn!("The exception was: {e}");
            tracing::warn!("Perhaps a server is already running on that port?");
            return Err(StartError::Bind { address: address.to_string(), source: e });
        }
    };
    if online_mode {
        tracing::warn!("online-mode is on, but minecraft.net's check of names is gone, so the server cannot do it.");
    }
    tracing::warn!("**** SERVER IS RUNNING IN OFFLINE/INSECURE MODE!");
    tracing::warn!("The server will make no attempt to authenticate usernames. Beware.");
    tracing::warn!(
        "While this makes the game possible to play without internet access, it also opens up the ability for hackers to connect with any username they choose."
    );

    // `new ServerPlayers(server)`.
    let view_distance = properties.get_int("view-distance", 10);
    let max_players = properties.get_int("max-players", 20);
    let white_list = properties.get_boolean("white-list", false);
    let lists = PlayerLists::load(&args.dir, white_list);

    let started = Instant::now();
    let level_name = properties.get_string("level-name", "world");
    let level_seed = properties.get_string("level-seed", "");
    let level_name = args.level_name.unwrap_or(level_name);
    let level_seed = args.level_seed.unwrap_or(level_seed);
    let seed = parse_seed(&level_seed);
    tracing::info!("Preparing level \"{level_name}\"");
    let spawn_monsters = properties.get_boolean("spawn-monsters", true);
    let allow_nether = properties.get_boolean("allow-nether", true);
    let settings =
        WorldSettings { name: level_name.clone(), level_name: None, seed, username: String::new(), start_time: 0 };
    let options = ServerOptions {
        view_distance,
        max_players: max_players.max(0) as usize,
        rules: PlayerRules { integrated: false, pvp, allow_nether, allow_flight },
        spawn_monsters,
        spawn_animals,
        difficulty: if spawn_monsters { 1 } else { 0 },
        ..ServerOptions::dedicated(settings, args.dir.join(&level_name))
    };
    let stats = Arc::new(Stats::default());
    let mut server = match MinecraftServer::new(options, incoming, stats) {
        Ok(s) => s,
        Err(e) => {
            acceptor.stop();
            return Err(StartError::World(e));
        }
    };
    server.set_files(properties, lists);
    tracing::info!("Done ({}ns)! For help, type \"help\" or \"?\"", started.elapsed().as_nanos());

    let commands = server.command_sender();
    let _ = std::thread::Builder::new().name("Server console handler".into()).spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if commands.send(QueuedCommand::new(line, CommandIssuer::Console)).is_err() {
                break;
            }
        }
    });

    server.run(&AtomicBool::new(false));
    acceptor.stop();
    Ok(())
}

/// `InetAddress.getByName(ip)`, or every interface for an empty one.
fn resolve(ip: &str) -> Result<IpAddr, StartError> {
    if ip.is_empty() {
        return Ok(Ipv4Addr::UNSPECIFIED.into());
    }
    if let Ok(addr) = ip.parse() {
        return Ok(addr);
    }
    (ip, 0)
        .to_socket_addrs()
        .ok()
        .and_then(|mut a| a.next())
        .map(|a| a.ip())
        .ok_or_else(|| StartError::UnknownHost(ip.to_owned()))
}

/// `level-seed`: `Long.parseLong`, or the text's `hashCode()`; empty, `new Random().nextLong()`.
pub fn parse_seed(text: &str) -> i64 {
    if text.is_empty() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        return pc_core::JavaRandom::new(nanos as i64).next_long();
    }
    parse_long(text).unwrap_or_else(|| pc_core::java::string_hash(text) as i64)
}

/// `Long.parseLong(s)`: an optional sign, then decimal digits of any script, in range; `None` where Java throws.
fn parse_long(s: &str) -> Option<i64> {
    let units: Vec<u16> = s.encode_utf16().collect();
    let (negative, digits) = match units.first()? {
        0x2d => (true, &units[1..]),
        0x2b => (false, &units[1..]),
        _ => (false, &units[..]),
    };
    if digits.is_empty() {
        return None;
    }
    // Counted negative, as Java does, so that the least long fits.
    let mut result: i64 = 0;
    for &u in digits {
        let d = pc_core::java::digit(u);
        if d < 0 {
            return None;
        }
        result = result.checked_mul(10)?.checked_sub(d as i64)?;
    }
    if negative { Some(result) } else { result.checked_neg() }
}

#[cfg(test)]
mod tests {
    use super::parse_seed;

    #[test]
    fn seeds_as_java_reads_them() {
        assert_eq!(parse_seed("42"), 42);
        assert_eq!(parse_seed("-9223372036854775808"), i64::MIN);
        assert_eq!(parse_seed("+7"), 7);
        // Not a number: the text's hash. A space is not trimmed.
        assert_eq!(parse_seed(" 42"), pc_core::java::string_hash(" 42") as i64);
        assert_eq!(parse_seed("9223372036854775808"), pc_core::java::string_hash("9223372036854775808") as i64);
        assert_eq!(parse_seed("Glacier"), pc_core::java::string_hash("Glacier") as i64);
    }
}
