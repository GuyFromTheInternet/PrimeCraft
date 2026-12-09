//! Accepts harness commands on 127.0.0.1 only (Java: `HarnessServer`).
//!
//! The protocol is line based: the client sends one command per line; the harness answers with any number of output
//! lines, then a terminator line `<<< ok`, `<<< fail: reason` or `<<< error: reason`. Output lines are streamed as
//! the command produces them.

use crate::test_harness::HarnessHandle;
use parking_lot::Mutex;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

struct Connection {
    stream: TcpStream,
    busy: Arc<AtomicBool>,
}

pub struct HarnessServer {
    closed: Arc<AtomicBool>,
    connections: Arc<Mutex<Vec<Connection>>>,
    thread: Option<JoinHandle<()>>,
}

impl HarnessServer {
    /// Listens on 127.0.0.1:`port`.
    pub fn start(handle: HarnessHandle, port: u16) -> std::io::Result<HarnessServer> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        listener.set_nonblocking(true)?;
        let closed = Arc::new(AtomicBool::new(false));
        let connections: Arc<Mutex<Vec<Connection>>> = Arc::new(Mutex::new(Vec::new()));
        let (thread_closed, thread_connections) = (closed.clone(), connections.clone());
        let thread = std::thread::Builder::new().name("Harness server".into()).spawn(move || {
            while !thread_closed.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((stream, address)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_nodelay(true);
                        let busy = Arc::new(AtomicBool::new(false));
                        if let Ok(copy) = stream.try_clone() {
                            thread_connections.lock().push(Connection { stream: copy, busy: busy.clone() });
                        }
                        let handle = handle.clone();
                        let _ = std::thread::Builder::new()
                            .name(format!("Harness connection {}", address.port()))
                            .spawn(move || serve(handle, stream, busy));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(20))
                    }
                    Err(e) => {
                        if !thread_closed.load(Ordering::Acquire) {
                            println!("[harness] accept failed: {e}");
                        }
                    }
                }
            }
        })?;
        Ok(HarnessServer { closed, connections, thread: Some(thread) })
    }

    /// Stops accepting, waits up to `timeout` for replies in flight to be sent, then closes everything.
    pub fn close(&mut self, timeout: Duration) {
        self.closed.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let deadline = Instant::now() + timeout;
        for c in self.connections.lock().drain(..) {
            while c.busy.load(Ordering::Acquire) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            let _ = c.stream.shutdown(Shutdown::Both);
        }
    }
}

/// One client: each line it sends is a command, answered in full before the next is read.
fn serve(handle: HarnessHandle, stream: TcpStream, busy: Arc<AtomicBool>) {
    let Ok(write) = stream.try_clone() else { return };
    let out = Arc::new(Mutex::new(write));
    let reader = BufReader::new(stream);
    for line in reader.split(b'\n') {
        let Ok(bytes) = line else { break };
        let text = String::from_utf8_lossy(&bytes);
        let line = text.trim_matches(|c: char| c <= ' ');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        busy.store(true, Ordering::Release);
        let sink_out = out.clone();
        let reply = handle.submit(
            line,
            Some(Box::new(move |text: &str| {
                let mut w = sink_out.lock();
                let _ = writeln!(w, "{text}");
                let _ = w.flush();
            })),
        );
        {
            let mut w = out.lock();
            let _ = writeln!(w, "{}", reply.terminator());
            let _ = w.flush();
        }
        busy.store(false, Ordering::Release);
    }
    let _ = out.lock().shutdown(Shutdown::Both);
}
