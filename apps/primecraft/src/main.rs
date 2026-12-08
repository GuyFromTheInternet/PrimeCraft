//! `primecraft`: the client, with its integrated server for singleplayer.
//!
//! ```text
//! primecraft [--username NAME] [--world NAME] [--seed SEED] [--size WxH] [--time TICKS] [--no-vsync] [--exact]
//!            [--connect HOST[:PORT]] [--offscreen PNG [--seconds S]] [--game-dir DIR]
//! ```
//!
//! The game's folder (worlds, stats, options) is `run/` in the folder the game is started from, so `cargo run` in
//! the project folder keeps it in the project's `run/` (`pc_client::game_dir`); `--game-dir` chooses another. An
//! `--offscreen` run keeps no files unless `--game-dir` is given: the agents' and the checks' smoke runs then never
//! share a world or write into the player's folder.

use anyhow::{Context, Result, bail};
use mimalloc::MiMalloc;
use pc_client::ClientConfig;
use pc_protocol::{LocalServer, ServerLauncher};
use std::path::PathBuf;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

struct Args {
    config: ClientConfig,
    /// `--game-dir`, as the Java harness's `Minecraft.setWorkingDirectory`.
    game_dir: Option<PathBuf>,
    exact: bool,
    offscreen: Option<PathBuf>,
    seconds: f32,
}

fn parse_args() -> Result<Args> {
    let mut args =
        Args { config: ClientConfig::default(), game_dir: None, exact: false, offscreen: None, seconds: 1.0 };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--username" => args.config.world.username = value()?,
            "--world" => args.config.world.name = value()?,
            "--seed" => args.config.world.seed = parse_seed(&value()?),
            "--time" => args.config.world.start_time = value()?.parse().context("--time takes ticks")?,
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').context("--size takes WxH, such as 1280x720")?;
                args.config.width = w.parse().context("--size width")?;
                args.config.height = h.parse().context("--size height")?;
            }
            "--no-vsync" => args.config.vsync = false,
            "--exact" => args.exact = true,
            "--connect" => args.config.connect = Some(value()?),
            "--offscreen" => args.offscreen = Some(value()?.into()),
            "--seconds" => args.seconds = value()?.parse().context("--seconds takes a number")?,
            "--game-dir" => args.game_dir = Some(value()?.into()),
            "--help" | "-h" => {
                for line in include_str!("main.rs").lines().skip(3).take(2) {
                    println!("{}", line.trim_start_matches("//! "));
                }
                std::process::exit(0);
            }
            other => bail!("unknown argument {other} (try --help)"),
        }
    }
    if args.offscreen.is_none() || args.game_dir.is_some() {
        let dir = pc_client::game_dir::game_dir(args.game_dir.as_deref()).context("the game's folder")?;
        args.config.game_dir = Some(dir);
    }
    Ok(args)
}

/// b1.7.3's seed rule: a number is the seed; any other text is its `String.hashCode`.
fn parse_seed(text: &str) -> i64 {
    text.trim().parse().unwrap_or_else(|_| pc_core::java::string_hash(text) as i64)
}

fn main() -> Result<()> {
    let args = parse_args()?;
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,wgpu_core=warn,wgpu_hal=warn,naga=warn".into()),
        )
        .init();
    std::panic::set_hook(Box::new(|info| {
        // The crash report port replaces this; until then, say what crashed and what it was drawing with.
        let gpu = pc_render::gpu::describe().unwrap_or("no GPU in use yet");
        tracing::error!(
            "PrimeCraft crashed: {info}\n  graphics: {gpu}\n{}",
            std::backtrace::Backtrace::force_capture()
        );
    }));

    pc_core::randoms::set_exact(args.exact || std::env::var_os("PRIMECRAFT_EXACT").is_some());
    pc_core::mth::init();

    // The world's folder is `<game dir>/saves/<world>`; with no game folder (an offscreen run) the world lives in
    // memory only.
    let saves = args.config.game_dir.as_ref().map(|dir| dir.join("saves"));
    let launcher: ServerLauncher = Box::new(move |settings| {
        let world_dir = saves.as_ref().map(|saves| saves.join(&settings.name));
        let (server, link) = pc_server::start_integrated(settings, world_dir).map_err(|e| e.to_string())?;
        Ok((Box::new(server) as Box<dyn LocalServer>, link))
    });

    match args.offscreen {
        Some(png) => pc_client::run_offscreen(args.config, launcher, args.seconds, &png)?,
        None => pc_client::run_windowed(args.config, launcher)?,
    }
    Ok(())
}
