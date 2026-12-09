//! `primecraft-harness`: the game under the test harness, run by scripts and a local socket, or (`client ...`) the
//! client that sends a running harness commands. `primecraft-harness --help` lists the options; the game's `help`
//! command lists its commands.

use mimalloc::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_none_or(|a| a != "client") {
        tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "warn,wgpu_core=error,wgpu_hal=error,naga=error".into()),
            )
            .init();
    }
    std::process::exit(pc_harness::harness_main::main(&args));
}
