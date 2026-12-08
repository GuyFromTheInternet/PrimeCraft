//! The game's folder: the worlds (`saves/`), the stats (`stats/`), the options and the player's pack (Java:
//! `Minecraft.getWorkingDirectory` and the harness's `setWorkingDirectory`).
//!
//! It is found as Java found its own, with the name `primecraft` in place of `minecraft`, so this game never writes into
//! the Java game's `.minecraft`:
//! - Windows: `%APPDATA%\.primecraft`, or `<home>\.primecraft` without `APPDATA`;
//! - Linux and other Unixes: `~/.primecraft`;
//! - macOS: `~/Library/Application Support/primecraft`.
//!
//! The game's `--game-dir` flag chooses another, as the harness's `setWorkingDirectory` did.

use std::path::{Path, PathBuf};

/// The folder's name: `getWorkingDirectory("primecraft")`.
pub const NAME: &str = "primecraft";

/// `getWorkingDirectory(name)`: the platform's place for the game's folder. It does not make it.
pub fn working_directory(name: &str) -> PathBuf {
    // `System.getProperty("user.home", ".")`.
    let home = std::env::home_dir().unwrap_or_else(|| PathBuf::from("."));
    if cfg!(windows) {
        match std::env::var_os("APPDATA") {
            Some(app_data) => PathBuf::from(app_data).join(format!(".{name}")),
            None => home.join(format!(".{name}")),
        }
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support").join(name)
    } else {
        // b1.7.3 used `.name` on Linux and Solaris, and `name` on a system it did not know; every Unix Rust builds for
        // is one of the first.
        home.join(format!(".{name}"))
    }
}

/// The game's folder: `chosen` (the `--game-dir` flag) if given, else the platform's place for `primecraft`. It is
/// made, with its parents, if it is not there; Java made only the platform's and threw "The working directory could
/// not be created" when it could not.
pub fn game_dir(chosen: Option<&Path>) -> std::io::Result<PathBuf> {
    let dir = match chosen {
        Some(dir) => dir.to_path_buf(),
        None => working_directory(NAME),
    };
    if !dir.exists() {
        std::fs::create_dir_all(&dir).map_err(|e| {
            std::io::Error::new(e.kind(), format!("The working directory could not be created: {}: {e}", dir.display()))
        })?;
    }
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_platform_folder_is_named_for_primecraft() {
        let dir = working_directory(NAME);
        let last = dir.file_name().unwrap().to_string_lossy().into_owned();
        if cfg!(target_os = "macos") {
            assert_eq!(last, "primecraft");
        } else {
            assert_eq!(last, ".primecraft");
        }
    }

    #[test]
    fn a_chosen_folder_is_made() {
        let dir = std::env::temp_dir().join(format!("pc_client_game_dir_{}", std::process::id())).join("a").join("b");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
        assert_eq!(game_dir(Some(&dir)).unwrap(), dir);
        assert!(dir.is_dir());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap().parent().unwrap());
    }
}
