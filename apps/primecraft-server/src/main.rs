//! `primecraft-server`: the dedicated server. Type `stop` to stop it, `tps` to see how it keeps up.
//!
//! ```text
//! primecraft-server [--world NAME] [--seed SEED] [--ip ADDRESS] [--port PORT] [--exact]
//! ```

use anyhow::{Context, Result, bail};
use mimalloc::MiMalloc;
use pc_protocol::WorldSettings;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let mut settings =
        WorldSettings { name: "world".into(), level_name: None, seed: 0, username: String::new(), start_time: 0 };
    let mut exact = false;
    // b1.7.3's server.properties: server-ip (every interface when empty) and server-port.
    let mut ip: std::net::IpAddr = std::net::Ipv4Addr::UNSPECIFIED.into();
    let mut port = pc_protocol::DEFAULT_PORT;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--world" => settings.name = it.next().context("--world needs a name")?,
            "--seed" => {
                let text = it.next().context("--seed needs a value")?;
                settings.seed = text.trim().parse().unwrap_or_else(|_| pc_core::java::string_hash(&text) as i64);
            }
            "--ip" => ip = it.next().context("--ip needs an address")?.parse().context("--ip needs an IP address")?,
            "--port" => port = it.next().context("--port needs a number")?.parse().context("--port needs a number")?,
            "--exact" => exact = true,
            other => bail!("unknown argument {other}"),
        }
    }

    pc_core::randoms::set_exact(exact || std::env::var_os("PRIMECRAFT_EXACT").is_some());
    pc_core::mth::init();
    let address = std::net::SocketAddr::new(ip, port);
    pc_server::run_dedicated(settings, address).with_context(|| format!("could not listen on {address}"))
}
