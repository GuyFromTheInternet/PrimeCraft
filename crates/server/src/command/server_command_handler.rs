//! Runs one command (Java: `net.minecraft.server.ServerCommandHandler`).
//!
//! The words, the answers and the order of the checks are b1.7.3's: a command is known by how it starts, in any
//! case, so "listen" lists the players and "stopwatch" stops the server. Operators see each command run, in grey.
//! One addition: `tps` says how the server keeps up.

use super::{CommandIssuer, QueuedCommand};
use crate::server::MinecraftServer;
use crate::server_player::ServerPlayer;
use pc_core::java::parse_int;
use pc_protocol::ClientboundPacket;
use pc_world::entity::player::player::player_drop;
use pc_world::item::{ItemStack, items};

/// What Java threw out of a command and the server's tick caught: the commands after it wait for the next tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnexpectedException(pub String);

/// `handle(queuedCommand)`.
pub fn handle(server: &mut MinecraftServer, queued: QueuedCommand) -> Result<(), UnexpectedException> {
    let QueuedCommand { command: message, issuer } = queued;
    let name = issuer.name().to_owned();
    let lower = message.to_lowercase();
    let after_space = || message[message.find(' ').unwrap_or(0)..].trim_matches(|c: char| c <= ' ').to_owned();
    if lower.starts_with("help") || lower.starts_with('?') {
        send_help(server, &issuer);
    } else if lower.starts_with("list") {
        let names = server.hub.lock().players.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(", ");
        tell(server, &issuer, &format!("Connected players: {names}"));
    } else if lower.starts_with("stop") {
        log_command(server, &name, "Stopping the server..");
        server.request_stop();
    } else if lower.starts_with("save-all") {
        log_command(server, &name, "Forcing save..");
        server.save_players();
        server.save_all_levels();
        log_command(server, &name, "Save complete.");
    } else if lower.starts_with("save-off") {
        log_command(server, &name, "Disabling level saving..");
        server.levels.iter_mut().for_each(|l| l.cache.saving_off = true);
    } else if lower.starts_with("save-on") {
        log_command(server, &name, "Enabling level saving..");
        server.levels.iter_mut().for_each(|l| l.cache.saving_off = false);
    } else if lower.starts_with("op ") {
        let target = after_space();
        if let Some(lists) = &mut server.lists {
            lists.op(&target);
        }
        server.refresh_ops();
        log_command(server, &name, &format!("Opping {target}"));
        send_message(server, &target, "§eYou are now op!");
    } else if lower.starts_with("deop ") {
        let target = after_space();
        if let Some(lists) = &mut server.lists {
            lists.deop(&target);
        }
        server.refresh_ops();
        send_message(server, &target, "§eYou are no longer op!");
        log_command(server, &name, &format!("De-opping {target}"));
    } else if lower.starts_with("ban-ip ") {
        let ip = after_space();
        if let Some(lists) = &mut server.lists {
            lists.ban_ip(&ip);
        }
        log_command(server, &name, &format!("Banning ip {ip}"));
    } else if lower.starts_with("pardon-ip ") {
        let ip = after_space();
        if let Some(lists) = &mut server.lists {
            lists.pardon_ip(&ip);
        }
        log_command(server, &name, &format!("Pardoning ip {ip}"));
    } else if lower.starts_with("ban ") {
        let target = after_space();
        if let Some(lists) = &mut server.lists {
            lists.ban(&target);
        }
        log_command(server, &name, &format!("Banning {target}"));
        if let Some(i) = server.connection_named(&target, false) {
            server.disconnect(i, "Banned by admin");
        }
    } else if lower.starts_with("pardon ") {
        let target = after_space();
        if let Some(lists) = &mut server.lists {
            lists.pardon(&target);
        }
        log_command(server, &name, &format!("Pardoning {target}"));
    } else if lower.starts_with("kick ") {
        let target = after_space();
        // b1.7.3 looked through every player and kicked the last of that name.
        match server.connection_named(&target, true) {
            Some(i) => {
                let kicked = server.connections[i].name.clone();
                server.disconnect(i, "Kicked by admin");
                log_command(server, &name, &format!("Kicking {kicked}"));
            }
            None => tell(server, &issuer, &format!("Can't find user {target}. No kick.")),
        }
    } else if lower.starts_with("tp ") {
        teleport(server, &issuer, &name, &java_split(&message));
    } else if lower.starts_with("give ") {
        return give(server, &issuer, &name, &java_split(&message));
    } else if lower.starts_with("time ") {
        set_time(server, &issuer, &name, &java_split(&message));
    } else if lower.starts_with("say ") {
        let said = after_space();
        tracing::info!("[{name}] {said}");
        server.hub.lock().send_to_all(ClientboundPacket::Chat { message: format!("§d[Server] {said}") });
    } else if lower.starts_with("tell ") {
        let parts = java_split(&message);
        if parts.len() >= 3 {
            let rest = after_space();
            let rest = rest[rest.find(' ').unwrap_or(0)..].trim_matches(|c: char| c <= ' ');
            tracing::info!("[{name}->{}] {rest}", parts[1]);
            let line = format!("§7{name} whispers {rest}");
            tracing::info!("{line}");
            if !server.hub.lock().send_to(parts[1], ClientboundPacket::Chat { message: line }) {
                tell(server, &issuer, "There's no player by that name online.");
            }
        }
    } else if lower.starts_with("whitelist ") {
        white_list(server, &issuer, &name, &message);
    } else if lower.starts_with("tps") {
        let s = server.stats().snapshot();
        tell(server, &issuer, &format!("{:.1} TPS, {:.2} ms per tick, {} ticks", s.tps, s.mspt, s.ticks));
    } else {
        tracing::info!("Unknown console command. Type \"help\" for help.");
    }
    Ok(())
}

/// `String.split(" ")`: the pieces between single spaces, with the empty ones at the end left off.
fn java_split(s: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = s.split(' ').collect();
    while parts.last() == Some(&"") {
        parts.pop();
    }
    parts
}

/// `issuer.sendMessage(message)`.
fn tell(server: &MinecraftServer, issuer: &CommandIssuer, message: &str) {
    issuer.send_message(&server.hub.lock(), message);
}

/// `players.sendMessage(name, message)`: to the first player of that name, if one is on.
fn send_message(server: &MinecraftServer, name: &str, message: &str) {
    let hub = server.hub.lock();
    if let Some(p) = hub.players.iter().find(|p| p.name.eq_ignore_ascii_case(name)) {
        p.send(ClientboundPacket::Chat { message: message.to_owned() });
    }
}

/// `logCommand(name, message)`: to the operators, grey and in brackets, and to the log.
fn log_command(server: &MinecraftServer, name: &str, message: &str) {
    let line = format!("{name}: {message}");
    server.hub.lock().send_to_ops(&format!("§7({line})"));
    tracing::info!("{line}");
}

/// `tp <player1> <player2>`.
fn teleport(server: &mut MinecraftServer, issuer: &CommandIssuer, name: &str, parts: &[&str]) {
    if parts.len() != 3 {
        tell(server, issuer, "Syntax error, please provice a source and a target.");
        return;
    }
    let (Some(from), Some(to)) = (server.connection_named(parts[1], false), server.connection_named(parts[2], false))
    else {
        let missing = if server.connection_named(parts[1], false).is_none() { parts[1] } else { parts[2] };
        tell(server, issuer, &format!("Can't find user {missing}. No tp."));
        return;
    };
    let (from_dim, to_dim) = (server.connections[from].dimension, server.connections[to].dimension);
    if from_dim != to_dim {
        tell(server, issuer, &format!("User {} and {} are in different dimensions. No tp.", parts[1], parts[2]));
        return;
    }
    let (from_id, to_id) = (server.connections[from].id, server.connections[to].id);
    let li = server.level_index(from_dim);
    let level = &mut server.levels[li].level;
    let Some(target) = level.entities.get(to_id).map(|e| {
        let b = e.base();
        (b.x, b.y, b.z, b.y_rot, b.x_rot)
    }) else {
        return;
    };
    level.with_entity(from_id, |e, _| {
        if let Some(sp) = e.downcast_mut::<ServerPlayer>() {
            sp.set_position(target.0, target.1, target.2, target.3, target.4);
        }
    });
    log_command(server, name, &format!("Teleporting {} to {}.", parts[1], parts[2]));
}

/// `give <player> <id> [num]`. An id outside `Item.items` threw in Java, past the command's own catch.
fn give(
    server: &mut MinecraftServer,
    issuer: &CommandIssuer,
    name: &str,
    parts: &[&str],
) -> Result<(), UnexpectedException> {
    if parts.len() != 3 && parts.len() != 4 {
        return Ok(());
    }
    let target = parts[1];
    let Some(i) = server.connection_named(target, false) else {
        tell(server, issuer, &format!("Can't find user {target}"));
        return Ok(());
    };
    let Some(id) = parse_int(parts[2]) else {
        tell(server, issuer, &format!("There's no item with id {}", parts[2]));
        return Ok(());
    };
    if !(0..32000).contains(&id) {
        return Err(UnexpectedException(format!("java.lang.ArrayIndexOutOfBoundsException: Index {id} out of bounds")));
    }
    if items().get(id).is_none() {
        tell(server, issuer, &format!("There's no item with id {id}"));
        return Ok(());
    }
    let (player_id, player_name, dimension) =
        (server.connections[i].id, server.connections[i].name.clone(), server.connections[i].dimension);
    log_command(server, name, &format!("Giving {player_name} some {id}"));
    let count = if parts.len() > 3 { parse_int(parts[3]).unwrap_or(1) } else { 1 }.clamp(1, 64);
    let li = server.level_index(dimension);
    server.share_with(li);
    server.levels[li].level.with_entity(player_id, |e, level| {
        if let Some(sp) = e.downcast_mut::<ServerPlayer>() {
            player_drop(sp, level, Some(ItemStack::new(id, count, 0)), false);
        }
    });
    Ok(())
}

/// `time <add|set> <amount>`, on every level.
fn set_time(server: &mut MinecraftServer, issuer: &CommandIssuer, name: &str, parts: &[&str]) {
    if parts.len() != 3 {
        return;
    }
    let method = parts[1];
    let Some(amount) = parse_int(parts[2]) else {
        tell(server, issuer, &format!("Unable to convert time value, {}", parts[2]));
        return;
    };
    if method.eq_ignore_ascii_case("add") {
        for l in &mut server.levels {
            let time = l.level.get_time() + amount as i64;
            l.level.set_time_and_move_ticks(time);
        }
        log_command(server, name, &format!("Added {amount} to time"));
    } else if method.eq_ignore_ascii_case("set") {
        for l in &mut server.levels {
            l.level.set_time_and_move_ticks(amount as i64);
        }
        log_command(server, name, &format!("Set time to {amount}"));
    } else {
        tell(server, issuer, "Unknown method, use either \"add\" or \"set\"");
    }
}

/// `handleWhiteList(name, message, issuer)`.
fn white_list(server: &mut MinecraftServer, issuer: &CommandIssuer, name: &str, message: &str) {
    let parts = java_split(message);
    if parts.len() < 2 {
        return;
    }
    let action = parts[1].to_lowercase();
    match action.as_str() {
        "on" | "off" => {
            let on = action == "on";
            log_command(server, name, if on { "Turned on white-listing" } else { "Turned off white-listing" });
            if let Some(p) = &mut server.properties {
                p.set_boolean("white-list", on);
            }
        }
        "list" => {
            let names: String = server
                .lists
                .as_ref()
                .map(|l| l.white_list.iter().map(|n| format!("{n} ")).collect())
                .unwrap_or_default();
            tell(server, issuer, &format!("White-listed players: {names}"));
        }
        "add" if parts.len() == 3 => {
            let player = parts[2].to_lowercase();
            if let Some(lists) = &mut server.lists {
                lists.add_to_white_list(&player);
            }
            log_command(server, name, &format!("Added {player} to white-list"));
        }
        "remove" if parts.len() == 3 => {
            let player = parts[2].to_lowercase();
            if let Some(lists) = &mut server.lists {
                lists.remove_from_white_list(&player);
            }
            log_command(server, name, &format!("Removed {player} from white-list"));
        }
        "reload" => {
            if let Some(lists) = &mut server.lists {
                lists.reload_white_list();
            }
            log_command(server, name, "Reloaded white-list from file");
        }
        _ => {}
    }
}

/// `sendHelp(issuer)`. The first two lines are b1.7.3's, about its own jar.
fn send_help(server: &MinecraftServer, issuer: &CommandIssuer) {
    const HELP: [&str; 21] = [
        "To run the server without a gui, start it like this:",
        "   java -Xmx1024M -Xms1024M -jar minecraft_server.jar nogui",
        "Console commands:",
        "   help  or  ?               shows this message",
        "   kick <player>             removes a player from the server",
        "   ban <player>              bans a player from the server",
        "   pardon <player>           pardons a banned player so that they can connect again",
        "   ban-ip <ip>               bans an IP address from the server",
        "   pardon-ip <ip>            pardons a banned IP address so that they can connect again",
        "   op <player>               turns a player into an op",
        "   deop <player>             removes op status from a player",
        "   tp <player1> <player2>    moves one player to the same location as another player",
        "   give <player> <id> [num]  gives a player a resource",
        "   tell <player> <message>   sends a private message to a player",
        "   stop                      gracefully stops the server",
        "   save-all                  forces a server-wide level save",
        "   save-off                  disables terrain saving (useful for backup scripts)",
        "   save-on                   re-enables terrain saving",
        "   list                      lists all currently connected players",
        "   say <message>             broadcasts a message to all players",
        "   time <add|set> <amount>   adds to or sets the world time (0-24000)",
    ];
    for line in HELP {
        tell(server, issuer, line);
    }
}

#[cfg(test)]
mod tests {
    use super::java_split;

    #[test]
    fn splits_as_java_splits() {
        assert_eq!(java_split("tp a b"), ["tp", "a", "b"]);
        assert_eq!(java_split("tp a  b "), ["tp", "a", "", "b"]);
        assert_eq!(java_split("give  "), ["give"]);
    }
}
