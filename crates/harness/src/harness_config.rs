//! How the harness was launched (Java: `HarnessConfig`).

use crate::args::{parse_java_int, parse_java_long};
use std::path::PathBuf;

/// The flat world's default layers, bottom up (`FlatLevelSource.DEFAULT_LAYERS`).
pub const DEFAULT_FLAT_LAYERS: &str = "1*7,59*1,3*3,1*2";

pub const USAGE: &str = "\
Usage: primecraft-harness [options]

  --dir <path>          game directory: saves, options.txt, screenshots (default: harness-run)
  --out <path>          where screenshots and reports go (default: <dir>/screenshots)
  --port <n>            listen for commands on 127.0.0.1:<n>, 0 for none (default: 25599)
  --script <file>       run a command script; may be given more than once
  --keep-open           stay running after the scripts (default: exit with their result)
  --fail-fast           stop a script at its first failed command
  --size <w>x<h>        render size in pixels (default: 854x480)
  --window <mode>       hidden (default; offscreen rendering, no window) or visible
  --world <name>        world to create at startup (default: harness)
  --seed <n>            world seed (default: 0)
  --terrain <kind>      flat (default) or normal
  --flat-layers <spec>  flat layers bottom-up, e.g. 1*7,59*1,3*3,1*2 (the default)
  --keep-world          load the world if it exists instead of starting it fresh
  --keep-options        keep options.txt from the last run (default: start from the game's defaults, so runs look alike)
  --no-world            start at the title screen
  --fps <n>             frame rate while idle (default: 60)
  --timeout <seconds>   kill the game if it runs longer (default: none)
  --user <name>         player name (default: Tester)
  --exact               exact runs: every random seeded as PrimeCraft's -Dprimecraft.exact=true seeded it";

#[derive(Clone, Debug, PartialEq)]
pub struct HarnessConfig {
    pub game_dir: PathBuf,
    pub out_dir: PathBuf,
    pub port: i32,
    pub scripts: Vec<PathBuf>,
    pub keep_open: bool,
    pub fail_fast: bool,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
    pub world_name: String,
    pub seed: i64,
    pub flat: bool,
    pub flat_layers: String,
    pub keep_world: bool,
    pub keep_options: bool,
    pub create_world: bool,
    pub idle_fps: i32,
    pub timeout_seconds: i32,
    pub user_name: String,
    /// PrimeCraft's exact switch, which the Java harness took as `-Dprimecraft.exact=true`.
    pub exact: bool,
}

impl Default for HarnessConfig {
    fn default() -> Self {
        HarnessConfig {
            game_dir: PathBuf::from("harness-run"),
            out_dir: PathBuf::from("harness-run").join("screenshots"),
            port: 25599,
            scripts: Vec::new(),
            keep_open: false,
            fail_fast: false,
            width: 854,
            height: 480,
            visible: false,
            world_name: "harness".into(),
            seed: 0,
            flat: true,
            flat_layers: DEFAULT_FLAT_LAYERS.into(),
            keep_world: false,
            keep_options: false,
            create_world: true,
            idle_fps: 60,
            timeout_seconds: 0,
            user_name: "Tester".into(),
            exact: false,
        }
    }
}

/// Why the options could not be read: an empty message asks for the usage alone (`--help`).
#[derive(Debug, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl HarnessConfig {
    pub fn parse(args: &[String]) -> Result<HarnessConfig, ConfigError> {
        let mut c = HarnessConfig::default();
        let mut out_dir = None;
        let mut i = 0;
        let bad = |m: String| Err(ConfigError(m));
        while i < args.len() {
            let a = args[i].as_str();
            let value = |i: &mut usize| -> Result<String, ConfigError> {
                *i += 1;
                args.get(*i).cloned().ok_or_else(|| ConfigError(format!("{a} needs a value")))
            };
            let int_value = |v: String| -> Result<i32, ConfigError> {
                parse_java_int(&v).ok_or_else(|| ConfigError(format!("{a} needs a whole number, not {v}")))
            };
            match a {
                "--dir" => c.game_dir = PathBuf::from(value(&mut i)?),
                "--out" => out_dir = Some(PathBuf::from(value(&mut i)?)),
                "--port" => c.port = int_value(value(&mut i)?)?,
                "--script" => c.scripts.push(PathBuf::from(value(&mut i)?)),
                "--keep-open" => c.keep_open = true,
                "--fail-fast" => c.fail_fast = true,
                "--size" => {
                    let size = value(&mut i)?;
                    let lower = size.to_lowercase();
                    let parts: Vec<&str> = lower.split('x').collect();
                    if parts.len() != 2 {
                        return bad(format!("--size wants <w>x<h>, not {size}"));
                    }
                    let parse =
                        |s: &str| parse_java_int(s).ok_or_else(|| ConfigError(format!("For input string: \"{s}\"")));
                    c.width = parse(parts[0])?;
                    c.height = parse(parts[1])?;
                    if c.width < 16 || c.height < 16 || c.width > 8192 || c.height > 8192 {
                        return bad("--size must be between 16 and 8192 on each side".into());
                    }
                }
                "--window" => match value(&mut i)?.as_str() {
                    "hidden" => c.visible = false,
                    "visible" => c.visible = true,
                    mode => return bad(format!("--window is hidden or visible, not {mode}")),
                },
                "--world" => c.world_name = value(&mut i)?,
                "--seed" => {
                    let v = value(&mut i)?;
                    c.seed = parse_java_long(&v).ok_or_else(|| ConfigError(format!("For input string: \"{v}\"")))?;
                }
                "--terrain" => match value(&mut i)?.as_str() {
                    "flat" => c.flat = true,
                    "normal" => c.flat = false,
                    kind => return bad(format!("--terrain is flat or normal, not {kind}")),
                },
                "--flat-layers" => c.flat_layers = value(&mut i)?,
                "--keep-world" => c.keep_world = true,
                "--keep-options" => c.keep_options = true,
                "--no-world" => c.create_world = false,
                "--fps" => c.idle_fps = int_value(value(&mut i)?)?.max(1),
                "--timeout" => c.timeout_seconds = int_value(value(&mut i)?)?,
                "--user" => c.user_name = value(&mut i)?,
                "--exact" => c.exact = true,
                "--help" | "-h" => return bad(String::new()),
                other => return bad(format!("Unknown option {other}")),
            }
            i += 1;
        }
        c.out_dir = out_dir.unwrap_or_else(|| c.game_dir.join("screenshots"));
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<HarnessConfig, ConfigError> {
        HarnessConfig::parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn defaults_and_options() {
        let c = parse(&[]).unwrap();
        assert_eq!(c.out_dir, PathBuf::from("harness-run/screenshots"));
        assert_eq!((c.port, c.width, c.height, c.idle_fps), (25599, 854, 480, 60));
        let c = parse(&[
            "--dir",
            "d",
            "--script",
            "a.txt",
            "--script",
            "b.txt",
            "--size",
            "1280X720",
            "--terrain",
            "normal",
            "--seed",
            "-42",
            "--fps",
            "0",
            "--no-world",
            "--window",
            "visible",
        ])
        .unwrap();
        assert_eq!(c.out_dir, PathBuf::from("d/screenshots"));
        assert_eq!(c.scripts.len(), 2);
        assert_eq!((c.width, c.height, c.flat, c.seed, c.idle_fps), (1280, 720, false, -42, 1));
        assert!(!c.create_world && c.visible);
    }

    #[test]
    fn errors_read_as_java_wrote_them() {
        assert_eq!(parse(&["--port"]).unwrap_err().0, "--port needs a value");
        assert_eq!(parse(&["--port", "x"]).unwrap_err().0, "--port needs a whole number, not x");
        assert_eq!(parse(&["--size", "10x10"]).unwrap_err().0, "--size must be between 16 and 8192 on each side");
        assert_eq!(parse(&["--size", "100"]).unwrap_err().0, "--size wants <w>x<h>, not 100");
        assert_eq!(parse(&["--window", "big"]).unwrap_err().0, "--window is hidden or visible, not big");
        assert_eq!(parse(&["--terrain", "hilly"]).unwrap_err().0, "--terrain is flat or normal, not hilly");
        assert_eq!(parse(&["--bogus"]).unwrap_err().0, "Unknown option --bogus");
        assert_eq!(parse(&["-h"]).unwrap_err().0, "");
    }
}
