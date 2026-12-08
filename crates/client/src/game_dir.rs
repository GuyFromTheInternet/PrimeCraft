//! The game's folder: the worlds (`saves/`), the stats (`stats/`), the options and the player's pack (Java:
//! `Minecraft.getWorkingDirectory` and the harness's `setWorkingDirectory`).
//!
//! It is `run/` in the folder the game is started from. `cargo run` in the project folder keeps everything in the
//! project's own `run/`, which git ignores, as mod development keeps its test game. b1.7.3's dedicated server kept its
//! world in its working directory the same way. Java's client used a folder per user (`.minecraft` under `APPDATA`);
//! this game does not, so nothing it writes lands outside the folder it runs in, or among the Java game's saves.
//!
//! The game's `--game-dir` flag chooses another, as the harness's `setWorkingDirectory` did.

use std::path::{Path, PathBuf};

/// The folder's name, in the working directory.
pub const NAME: &str = "run";

/// The game's folder: `chosen` (the `--game-dir` flag) if given, else `run/` in the working directory. It is made, with
/// its parents, if it is not there, and given as a full path; Java threw "The working directory could not be created"
/// when it could not make its own.
pub fn game_dir(chosen: Option<&Path>) -> std::io::Result<PathBuf> {
    let dir = match chosen {
        Some(dir) => dir.to_path_buf(),
        None => PathBuf::from(NAME),
    };
    let dir = if dir.is_absolute() { dir } else { std::env::current_dir()?.join(dir) };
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
    fn a_chosen_folder_is_made() {
        let dir = std::env::temp_dir().join(format!("pc_client_game_dir_{}", std::process::id())).join("a").join("b");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
        assert_eq!(game_dir(Some(&dir)).unwrap(), dir);
        assert!(dir.is_dir());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap().parent().unwrap());
    }
}
