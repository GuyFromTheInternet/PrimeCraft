//! A connection that has not logged in yet (Java: `net.minecraft.server.PendingConnection`).
//!
//! The server ticks it until the client says hello. It checks the protocol version and the name, asks the server's
//! [`LoginCheck`] (bans, the white-list, a full server: b1.7.3's `ServerPlayers.login`), and hands back a
//! [`LoggedIn`] for the server to make a player of. b1.7.3's online mode (asking minecraft.net to vouch for the name)
//! is gone with minecraft.net's endpoint, so the login is b1.7.3's offline one.

use pc_protocol::{ClientboundPacket, LinkError, PROTOCOL_VERSION, ServerLink, ServerboundPacket};
use std::net::SocketAddr;

/// What a server is asked about each client that says hello.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginRequest {
    pub username: String,
    /// `None` for the singleplayer client in the same process.
    pub address: Option<SocketAddr>,
}

/// A server's answer to a [`LoginRequest`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoginVerdict {
    Accept,
    /// Refused, with the reason the player sees (b1.7.3: "You are banned from this server!", "The server is full!", ...).
    Refuse(String),
}

/// Decides who may log in, beyond the dedicated server's lists of bans and its white-list
/// (`server_players::PlayerLists`), which the server asks first. It runs on the server's thread, in the tick that the
/// hello is read in.
pub trait LoginCheck: Send {
    fn check(&mut self, request: &LoginRequest) -> LoginVerdict;
}

/// Lets everyone in: the default, which leaves the decision to the lists.
#[derive(Clone, Copy, Debug, Default)]
pub struct AcceptAll;

impl LoginCheck for AcceptAll {
    fn check(&mut self, _: &LoginRequest) -> LoginVerdict {
        LoginVerdict::Accept
    }
}

impl<F: FnMut(&LoginRequest) -> LoginVerdict + Send> LoginCheck for F {
    fn check(&mut self, request: &LoginRequest) -> LoginVerdict {
        self(request)
    }
}

/// A client that has logged in, for the server to make a player of.
#[derive(Debug)]
pub struct LoggedIn {
    pub link: ServerLink,
    pub username: String,
}

/// A connection waiting to log in.
pub struct PendingConnection {
    link: ServerLink,
    username: Option<String>,
    tick_count: u32,
    timeout: u32,
    done: bool,
}

impl PendingConnection {
    /// The ticks a client has to say hello: b1.7.3's 600, half a minute.
    pub const LOGIN_TIMEOUT: u32 = 600;

    pub fn new(link: ServerLink) -> Self {
        Self::with_timeout(link, Self::LOGIN_TIMEOUT)
    }

    /// With a time-out other than b1.7.3's, for tests.
    pub fn with_timeout(link: ServerLink, timeout: u32) -> Self {
        PendingConnection { link, username: None, tick_count: 0, timeout, done: false }
    }

    /// Done: logged in, refused, or gone. The server drops it then.
    pub fn is_done(&self) -> bool {
        self.done
    }

    /// One tick: time out, or read what arrived. Returns the logged-in client once the hello is accepted.
    pub fn tick(&mut self, check: &mut dyn LoginCheck) -> Option<LoggedIn> {
        if self.done {
            return None;
        }
        let tick = self.tick_count;
        self.tick_count += 1;
        if tick == self.timeout {
            self.disconnect("Took too long to log in");
            return None;
        }
        loop {
            let packet = match self.link.try_recv() {
                Ok(Some(packet)) => packet,
                Ok(None) => return None,
                Err(LinkError::Closed) => {
                    tracing::info!("{} lost connection", self.description());
                    self.done = true;
                    return None;
                }
            };
            match packet {
                ServerboundPacket::Hello { protocol, username } => return self.handle_hello(protocol, username, check),
                // b1.7.3's client sent keep-alives while it waited.
                ServerboundPacket::KeepAlive { .. } => {}
                ServerboundPacket::Disconnect { reason } => {
                    tracing::info!("{} lost connection: {reason}", self.description());
                    self.done = true;
                    return None;
                }
                other => {
                    tracing::debug!("{} sent {other:?} before logging in", self.description());
                    self.disconnect("Protocol error");
                    return None;
                }
            }
        }
    }

    /// `handleLogin`: b1.7.3's version check, then the server's say.
    fn handle_hello(&mut self, protocol: i32, username: String, check: &mut dyn LoginCheck) -> Option<LoggedIn> {
        self.username = Some(username.clone());
        if protocol != PROTOCOL_VERSION {
            self.disconnect(if protocol > PROTOCOL_VERSION { "Outdated server!" } else { "Outdated client!" });
            return None;
        }
        if !valid_username(&username) {
            self.disconnect("Invalid username!");
            return None;
        }
        let request = LoginRequest { username, address: self.link.remote_address() };
        match check.check(&request) {
            LoginVerdict::Refuse(reason) => {
                self.disconnect(&reason);
                None
            }
            LoginVerdict::Accept => {
                tracing::info!("{} logged in", self.description());
                self.done = true;
                // The link moves on to the player. A closed stand-in takes its place until the server drops this.
                let (_, stand_in) = pc_protocol::memory_pair();
                let link = std::mem::replace(&mut self.link, stand_in);
                Some(LoggedIn { link, username: request.username })
            }
        }
    }

    /// Tells the client why, and hangs up once that is sent.
    pub fn disconnect(&mut self, reason: &str) {
        tracing::info!("Disconnecting {}: {reason}", self.description());
        let _ = self.link.send(ClientboundPacket::Disconnect { reason: reason.to_owned() });
        self.link.close_after_flush();
        self.done = true;
    }

    /// Writes what was queued this tick.
    pub fn flush(&self) {
        self.link.flush();
    }

    /// The name and address, for logs (`getDescription`).
    pub fn description(&self) -> String {
        let address = match self.link.remote_address() {
            Some(address) => address.to_string(),
            None => "local".to_owned(),
        };
        match &self.username {
            Some(name) => format!("{name} [{address}]"),
            None => address,
        }
    }
}

/// A name a player may have. b1.7.3 took any string of up to 16 characters; names that would break the player's save
/// file (`players/<name>.dat`) or the chat are refused here. Any language's letters are fine.
pub fn valid_username(name: &str) -> bool {
    !name.is_empty()
        && name.encode_utf16().count() <= pc_protocol::packet::limits::USERNAME
        && name.trim() == name
        && name != "."
        && name != ".."
        && !name.chars().any(|c| c.is_control() || c == '\u{a7}' || "/\\:*?\"<>|".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pc_core::EntityId;
    use pc_protocol::ClientLink;

    fn pending() -> (ClientLink, PendingConnection) {
        let (client, server) = pc_protocol::memory_pair();
        (client, PendingConnection::with_timeout(server, 5))
    }

    fn hello(client: &ClientLink, protocol: i32, username: &str) {
        client.send(ServerboundPacket::Hello { protocol, username: username.into() }).unwrap();
    }

    fn refused(client: &ClientLink) -> String {
        match client.try_recv() {
            Ok(Some(ClientboundPacket::Disconnect { reason })) => {
                assert_eq!(client.try_recv(), Err(LinkError::Closed));
                reason
            }
            other => panic!("expected a disconnect, got {other:?}"),
        }
    }

    #[test]
    fn a_hello_logs_in() {
        let (client, mut p) = pending();
        assert!(p.tick(&mut AcceptAll).is_none());
        hello(&client, PROTOCOL_VERSION, "Steve");
        let logged_in = p.tick(&mut AcceptAll).expect("logged in");
        assert!(p.is_done());
        assert_eq!(logged_in.username, "Steve");
        // The link moved on, still open.
        logged_in.link.send(ClientboundPacket::RemoveEntity { entity: EntityId(1) }).unwrap();
        assert_eq!(client.try_recv(), Ok(Some(ClientboundPacket::RemoveEntity { entity: EntityId(1) })));
    }

    #[test]
    fn versions_are_checked_as_b173_did() {
        let (client, mut p) = pending();
        hello(&client, PROTOCOL_VERSION + 1, "Steve");
        assert!(p.tick(&mut AcceptAll).is_none());
        assert_eq!(refused(&client), "Outdated server!");
        let (client, mut p) = pending();
        hello(&client, PROTOCOL_VERSION - 1, "Steve");
        assert!(p.tick(&mut AcceptAll).is_none());
        assert_eq!(refused(&client), "Outdated client!");
    }

    #[test]
    fn the_server_may_refuse() {
        let (client, mut p) = pending();
        hello(&client, PROTOCOL_VERSION, "Steve");
        let mut full = |r: &LoginRequest| {
            assert_eq!(r.username, "Steve");
            LoginVerdict::Refuse("The server is full!".into())
        };
        assert!(p.tick(&mut full).is_none());
        assert!(p.is_done());
        assert_eq!(refused(&client), "The server is full!");
    }

    #[test]
    fn silence_times_out() {
        let (client, mut p) = pending();
        for _ in 0..5 {
            assert!(p.tick(&mut AcceptAll).is_none());
            assert!(!p.is_done());
        }
        assert!(p.tick(&mut AcceptAll).is_none());
        assert!(p.is_done());
        assert_eq!(refused(&client), "Took too long to log in");
    }

    #[test]
    fn other_packets_before_hello_are_a_protocol_error() {
        let (client, mut p) = pending();
        client.send(ServerboundPacket::Chat { message: "hi".into() }).unwrap();
        assert!(p.tick(&mut AcceptAll).is_none());
        assert_eq!(refused(&client), "Protocol error");
    }

    #[test]
    fn leaving_before_hello() {
        let (client, mut p) = pending();
        drop(client);
        assert!(p.tick(&mut AcceptAll).is_none());
        assert!(p.is_done());
    }

    #[test]
    fn usernames() {
        for good in ["Steve", "a", "Notch_1", "Игрок", "sixteen_chars_ok"] {
            assert!(valid_username(good), "{good}");
        }
        for bad in ["", " Steve", "a/b", "..", "con\u{7}", "\u{a7}cRed", "seventeen_chars_x"] {
            assert!(!valid_username(bad), "{bad}");
        }
    }
}
