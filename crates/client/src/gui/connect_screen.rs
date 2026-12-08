//! `ConnectScreen`: "Connecting to the server..." while a thread opens the connection, then "Logging in..." until the
//! server sends the level (Java: `net.minecraft.client.multiplayer.ConnectScreen`).
//!
//! The thread resolves the address and connects over TCP; the screen's tick takes the link it made, says hello with
//! the player's name, and hands the link to play, whose tick reads it until the level comes. A host that does not
//! resolve, or a connection refused, opens the disconnected screen with the reason, as Java's did.

use super::button::Button;
use super::screen::{self, Screen, ScreenBase};
use super::{GuiGraphics, tr, tr_with};
use crate::game::play::{self, Play};
use crossbeam_channel::{Receiver, TryRecvError};
use pc_protocol::{ClientLink, PROTOCOL_VERSION, ServerboundPacket};
use std::net::ToSocketAddrs;
use std::sync::Arc;

/// What the connecting thread found: a link, or why there is none.
enum Connected {
    Link(ClientLink),
    /// `UnknownHostException`: the host's name.
    UnknownHost,
    /// Any other failure, as Java's message for it.
    Failed(String),
}

impl std::fmt::Debug for Connected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Connected::Link(_) => write!(f, "Link"),
            Connected::UnknownHost => write!(f, "UnknownHost"),
            Connected::Failed(e) => write!(f, "Failed({e})"),
        }
    }
}

/// See the module docs.
#[derive(Debug)]
pub struct ConnectScreen {
    base: ScreenBase,
    ip: String,
    /// The connecting thread's answer, until it comes.
    connecting: Option<Receiver<Connected>>,
    /// `connection != null`: the link is play's now.
    connected: bool,
    aborted: bool,
}

impl ConnectScreen {
    /// `new ConnectScreen(minecraft, ip, port)`: leaves the level, if any, and starts connecting.
    pub fn new(mc: &mut Play, ip: &str, port: i32) -> Self {
        tracing::info!("Connecting to {ip}, {port}");
        if mc.level.is_some() {
            mc.set_level(None, None, None);
        }
        let (tx, rx) = crossbeam_channel::bounded(1);
        let (host, port) = (ip.to_string(), port);
        let spawned = std::thread::Builder::new().name("Server connector".into()).spawn(move || {
            let _ = tx.send(connect(&host, port));
        });
        let connecting = match spawned {
            Ok(_) => Some(rx),
            Err(e) => {
                tracing::error!("cannot start the connecting thread: {e}");
                None
            }
        };
        ConnectScreen { base: ScreenBase::default(), ip: ip.to_string(), connecting, connected: false, aborted: false }
    }
}

/// Resolves `host` and connects to it on `port` (`new ClientConnection(minecraft, ip, port)`'s socket).
fn connect(host: &str, port: i32) -> Connected {
    let Ok(port) = u16::try_from(port) else {
        return Connected::Failed(format!("java.lang.IllegalArgumentException: port out of range:{port}"));
    };
    let addresses: Vec<_> = match (host, port).to_socket_addrs() {
        Ok(addresses) => addresses.collect(),
        Err(_) => return Connected::UnknownHost,
    };
    match pc_protocol::tcp::connect(addresses.as_slice()) {
        Ok(link) => Connected::Link(link),
        Err(e) => Connected::Failed(e.to_string()),
    }
}

impl Screen for ConnectScreen {
    crate::screen_base!();

    /// Takes the connecting thread's answer when it comes. (Java's tick read the connection; play's tick does that
    /// here, until the level comes.)
    fn tick(&mut self, mc: &mut Play) {
        let Some(rx) = &self.connecting else { return };
        let connected = match rx.try_recv() {
            Ok(connected) => connected,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Connected::Failed("the connecting thread stopped".into()),
        };
        self.connecting = None;
        if self.aborted {
            return;
        }
        let detail = match connected {
            Connected::Link(link) => {
                let link = Arc::new(link);
                // `connection.send(new PreLoginPacket(minecraft.user.name))`.
                let hello = ServerboundPacket::Hello { protocol: PROTOCOL_VERSION, username: mc.user.name.clone() };
                if let Err(e) = link.send(hello) {
                    tracing::warn!("the server closed at once: {e}");
                }
                mc.singleplayer = false;
                mc.connect(link);
                self.connected = true;
                return;
            }
            Connected::UnknownHost => tr_with(mc, "connect.unknownHost", &[&self.ip]),
            Connected::Failed(message) => message,
        };
        mc.set_screen(Some(play::Screen::Disconnected {
            title: "connect.failed",
            reason: "disconnect.genericReason".into(),
            detail,
        }));
    }

    fn key_pressed(&mut self, _mc: &mut Play, _ch: char, _key: i32) {}

    fn init(&mut self, mc: &mut Play) {
        let (w, h) = (self.base.width, self.base.height);
        self.base.buttons.clear();
        self.base.buttons.push(Button::new(0, w / 2 - 100, h / 4 + 120 + 12, tr(mc, "gui.cancel")));
    }

    fn button_clicked(&mut self, mc: &mut Play, button: usize) {
        if self.base.buttons[button].id == 0 {
            self.aborted = true;
            if self.connected
                && let Some(mut connection) = mc.connection.take()
            {
                connection.close();
            }
            mc.open_title_screen();
        }
    }

    fn render(&mut self, mc: &mut Play, g: &mut GuiGraphics<'_>, xm: i32, ym: i32, _a: f32) {
        screen::render_background(&self.base, mc, g, 0);
        let (w, h) = (self.base.width, self.base.height);
        let (title, message) = if !self.connected { ("connect.connecting", "") } else { ("connect.authorizing", "") };
        // b1.7.3's connection had a message of its own for the second line, which it never set.
        self.base.gc.draw_centered_string(g, &tr(mc, title), w / 2, h / 2 - 50, 16777215);
        self.base.gc.draw_centered_string(g, message, w / 2, h / 2 - 10, 16777215);
        screen::screen_render(&mut self.base, mc, g, xm, ym);
    }
}
