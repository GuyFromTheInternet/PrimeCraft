//! The server's player files, `players/<name>.dat` (Java: the server's `world.level.storage.PlayerIO`, which its
//! `FileLevelStorage` implements).
//!
//! Java's `save(player)` and `load(player)` take the player; here they take its name and tag, which the caller makes
//! with `save_without_id` and reads with `load` (pc_world's `dyn Entity`).

use crate::io_thread::{IoHandle, write_via_temp};
use pc_nbt::CompoundTag;
use std::path::PathBuf;

/// `PlayerIO`: reads and writes one world's player files on its IO thread.
#[derive(Clone, Debug)]
pub struct PlayerIo {
    players_dir: PathBuf,
    io: IoHandle,
}

impl PlayerIo {
    pub(crate) fn new(players_dir: PathBuf, io: IoHandle) -> Self {
        PlayerIo { players_dir, io }
    }

    /// The player's file.
    pub fn path(&self, name: &str) -> PathBuf {
        self.players_dir.join(format!("{name}.dat"))
    }

    /// `save(player)`, in the background: the tag gzipped into `_tmp_.dat`, then swapped in for `<name>.dat`. A
    /// failure is logged as Java's was.
    pub fn save(&self, name: &str, tag: CompoundTag) {
        let (name, tmp, file) = (name.to_owned(), self.players_dir.join("_tmp_.dat"), self.path(name));
        self.io.submit(move |_| {
            let written = pc_nbt::write_compressed("", &tag)
                .map_err(std::io::Error::other)
                .and_then(|bytes| write_via_temp(&tmp, &file, &bytes));
            if written.is_err() {
                tracing::warn!("Failed to save player data for {name}");
            }
        });
    }

    /// `loadPlayerTag(name)`: the player's saved tag, after any queued save of it, or `None` if there is none or it
    /// cannot be read (logged as Java's was).
    pub fn load_player_tag(&self, name: &str) -> Option<CompoundTag> {
        let (owned, file) = (name.to_owned(), self.path(name));
        let read = self.io.call(move |_| {
            if !file.exists() {
                return None;
            }
            let read = std::fs::read(&file).map_err(pc_nbt::NbtError::from).and_then(|b| pc_nbt::read_compressed(&b));
            match read {
                Ok((_, tag)) => Some(tag),
                Err(_) => {
                    tracing::warn!("Failed to load player data for {owned}");
                    None
                }
            }
        });
        read.ok().flatten()
    }

    /// Waits until every queued save is done.
    pub fn flush(&self) {
        self.io.flush();
    }
}
