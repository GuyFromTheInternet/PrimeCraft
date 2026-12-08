//! The listening socket (Java: `net.minecraft.server.ConnectionAcceptor`).
//!
//! A thread accepts connections, makes a TCP link of each, and hands it to the server's `incoming` channel, where the
//! server makes a [`super::PendingConnection`] of it at its next tick. As in b1.7.3, an address that connected less
//! than five seconds ago is hung up on, except the machine's own.

use crossbeam_channel::Sender;
use pc_protocol::ServerLink;
use pc_protocol::tcp::{self, TcpConfig};
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The settings of a listener.
#[derive(Clone, Debug)]
pub struct AcceptorConfig {
    /// The settings of each player's link.
    pub link: TcpConfig,
    /// How soon an address may connect again (b1.7.3: 5 s). Zero lets everyone straight in.
    pub throttle: Duration,
}

impl Default for AcceptorConfig {
    fn default() -> Self {
        AcceptorConfig { link: TcpConfig::server(), throttle: Duration::from_secs(5) }
    }
}

/// A listening socket and its thread. Dropping it stops listening; links already made live on.
pub struct ConnectionAcceptor {
    local_addr: SocketAddr,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ConnectionAcceptor {
    /// Listens on `address` and sends each new link to `incoming`. Port 0 asks the system for a free port; see
    /// [`ConnectionAcceptor::local_addr`].
    pub fn bind(
        address: impl ToSocketAddrs,
        config: AcceptorConfig,
        incoming: Sender<ServerLink>,
    ) -> io::Result<ConnectionAcceptor> {
        let listener = TcpListener::bind(address)?;
        let local_addr = listener.local_addr()?;
        let running = Arc::new(AtomicBool::new(true));
        let thread_running = running.clone();
        let thread = std::thread::Builder::new()
            .name("Listen thread".into())
            .spawn(move || listen(listener, config, incoming, &thread_running))?;
        tracing::info!("listening on {local_addr}");
        Ok(ConnectionAcceptor { local_addr, running, thread: Some(thread) })
    }

    /// The address it listens on, with the port the system gave.
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Stops listening and waits for the thread.
    pub fn stop(&mut self) {
        if !self.running.swap(false, Ordering::AcqRel) {
            return;
        }
        // Wake the blocked accept with a connection of our own.
        let mut wake = self.local_addr;
        if wake.ip().is_unspecified() {
            wake.set_ip(match wake.ip() {
                IpAddr::V4(_) => IpAddr::V4(Ipv4Addr::LOCALHOST),
                IpAddr::V6(_) => IpAddr::V6(Ipv6Addr::LOCALHOST),
            });
        }
        let _ = TcpStream::connect_timeout(&wake, Duration::from_secs(1));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for ConnectionAcceptor {
    fn drop(&mut self) {
        self.stop();
    }
}

fn listen(listener: TcpListener, config: AcceptorConfig, incoming: Sender<ServerLink>, running: &AtomicBool) {
    let mut connect_times: HashMap<IpAddr, Instant> = HashMap::new();
    while running.load(Ordering::Acquire) {
        let (stream, address) = match listener.accept() {
            Ok(accepted) => accepted,
            Err(e) => {
                tracing::warn!("accepting a connection failed: {e}");
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
        };
        if !running.load(Ordering::Acquire) {
            break;
        }
        let ip = address.ip().to_canonical();
        let now = Instant::now();
        // b1.7.3 spares only 127.0.0.1; here every loopback address is the machine's own.
        let throttled =
            !ip.is_loopback() && connect_times.get(&ip).is_some_and(|&t| now.duration_since(t) < config.throttle);
        connect_times.insert(ip, now);
        if throttled {
            tracing::debug!("{address} connected again too soon; hung up");
            continue;
        }
        if connect_times.len() > 4096 {
            connect_times.retain(|_, &mut t| now.duration_since(t) < config.throttle);
        }
        match tcp::accept_link(stream, &config.link) {
            Ok(link) => {
                if incoming.send(link).is_err() {
                    // The server is gone.
                    break;
                }
            }
            Err(e) => tracing::warn!("could not open a link to {address}: {e}"),
        }
    }
}
