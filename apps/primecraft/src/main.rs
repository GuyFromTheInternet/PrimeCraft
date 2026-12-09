//! `primecraft`: the client, with its integrated server for singleplayer.
//!
//! ```text
//! primecraft [--username NAME] [--world NAME] [--seed SEED] [--size WxH] [--time TICKS] [--no-vsync] [--exact]
//!            [--connect HOST[:PORT]] [--title-screen] [--offscreen PNG [--seconds S]] [--game-dir DIR]
//! ```
//!
//! The game opens at the title screen. `--world` or `--seed` open a world at once instead (`World1` with seed 0 for
//! what is not given), and `--connect` joins a server, as b1.7.3's `--server` did. An `--offscreen` run opens a world
//! unless `--title-screen` asks for the title screen.
//!
//! `--time` sets a new world's clock. An `--offscreen` run draws for `--seconds`, then holds the world still for its
//! picture as the Java harness held its screenshots (`freeze on`), with the sky at `--time` when that is given (the
//! harness's `time set`), so the Java game can draw the same picture (CLAUDE.md, "Comparing with the Java game").
//!
//! The game's folder (worlds, stats, options) is `run/` in the folder the game is started from, so `cargo run` in
//! the project folder keeps it in the project's `run/` (`pc_client::game_dir`); `--game-dir` chooses another. An
//! `--offscreen` run keeps no files unless `--game-dir` is given: the agents' and the checks' smoke runs then never
//! share a world or write into the player's folder.
//!
//! A game in a window starts the resource download thread, as b1.7.3 did: it fetches the sounds, records and music
//! the sound folder (`assets/sounds/`, or `$PRIMECRAFT_SOUNDS`) lacks from Mojang's asset store, and the game plays each
//! as it arrives (`pc_audio::BackgroundDownloader`). Without a network it plays what the folder holds.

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
    /// `--world` or `--seed` named a world to open.
    world_named: bool,
    title_screen: bool,
}

fn parse_args() -> Result<Args> {
    let mut args = Args {
        config: ClientConfig::default(),
        game_dir: None,
        exact: false,
        offscreen: None,
        seconds: 1.0,
        world_named: false,
        title_screen: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--username" => args.config.world.username = value()?,
            "--world" => {
                args.config.world.name = value()?;
                args.world_named = true;
            }
            "--seed" => {
                args.config.world.seed = parse_seed(&value()?);
                args.world_named = true;
            }
            "--title-screen" => args.title_screen = true,
            "--time" => {
                let time = value()?.parse().context("--time takes ticks")?;
                args.config.world.start_time = time;
                args.config.hold_day_time = Some(time);
            }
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
    // The windowed game fetches the sounds its sound folder lacks, as b1.7.3 did at start.
    args.config.download_resources = args.offscreen.is_none();
    // A window starts at the title screen unless a world or a server is named; an offscreen run opens a world.
    args.config.title_screen = args.title_screen || (args.offscreen.is_none() && !args.world_named);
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
    // A panic anywhere is reported as Java's crash report was, in the log and in the game folder's `crash-reports/`.
    pc_client::crash_report::install_panic_hook(args.config.game_dir.clone());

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

    let game_dir = args.config.game_dir.clone();
    let result = match args.offscreen {
        Some(png) => pc_client::run_offscreen(args.config, launcher, args.seconds, &png),
        None => pc_client::run_windowed(args.config, launcher),
    };
    if let Err(e) = &result {
        // `new CrashReport("Failed to start game", e)`.
        pc_client::crash_report::CrashReport::new("Failed to start game", format!("{e:?}\n{e}"))
            .report(game_dir.as_deref());
    }
    result?;
    Ok(())
}
