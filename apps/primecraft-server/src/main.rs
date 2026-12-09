//! `primecraft-server`: the dedicated server. Its settings are in `server.properties`, in the folder it runs in; the
//! flags set some of them over the file. Type `help` for the console's commands, `stop` to stop it. It logs to the
//! console and to `server.log` in that folder.
//!
//! ```text
//! primecraft-server [--dir FOLDER] [--world NAME] [--seed SEED] [--ip ADDRESS] [--port PORT] [--exact]
//! ```

use anyhow::{Context, Result, bail};
use mimalloc::MiMalloc;
use pc_server::dedicated::DedicatedArgs;

mod log;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn main() -> Result<()> {
    let mut args = DedicatedArgs { dir: ".".into(), ..Default::default() };
    let mut exact = false;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--dir" => args.dir = it.next().context("--dir needs a folder")?.into(),
            "--world" => args.level_name = Some(it.next().context("--world needs a name")?),
            "--seed" => args.level_seed = Some(it.next().context("--seed needs a value")?),
            "--ip" => args.server_ip = Some(it.next().context("--ip needs an address")?),
            "--port" => {
                args.server_port =
                    Some(it.next().context("--port needs a number")?.parse().context("--port needs a number")?)
            }
            "--exact" => exact = true,
            // b1.7.3's server took `nogui`; this one never has a window.
            "nogui" => {}
            other => bail!("unknown argument {other}"),
        }
    }

    std::fs::create_dir_all(&args.dir).with_context(|| format!("could not make {}", args.dir.display()))?;
    log::init(&args.dir);
    pc_core::randoms::set_exact(exact || std::env::var_os("PRIMECRAFT_EXACT").is_some());
    pc_core::mth::init();
    pc_server::run_dedicated(args)?;
    Ok(())
}
