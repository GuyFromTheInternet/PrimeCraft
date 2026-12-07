//! What can go wrong in the storage, including Java's `LevelConflictException` (`world.level.LevelConflictException`).
//!
//! b1.7.3 printed most storage errors and carried on; so does this crate, through `tracing`. The errors that reach a
//! caller are the ones Java threw out of the storage: a session conflict, and a chunk that could not be read.

use crate::region::RegionError;
use pc_nbt::NbtError;
use std::io;

/// The message of a conflict found by reading `session.lock`.
pub const CONFLICT_MESSAGE: &str = "The save is being accessed from another location, aborting";

/// The message when `session.lock` cannot be read or written.
pub const SESSION_LOCK_MESSAGE: &str = "Failed to check session lock, aborting";

/// A storage error.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// `LevelConflictException`: another game wrote `session.lock` after this one, or the lock could not be read.
    /// The game stops using the save: the server shuts down, the client shows the conflict screen.
    #[error("{0}")]
    LevelConflict(&'static str),
    /// `session.lock` could not be written when the storage opened (Java: a `RuntimeException` with this message).
    #[error("Failed to check session lock, aborting")]
    SessionLock(#[source] io::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Nbt(#[from] NbtError),
    #[error(transparent)]
    Region(#[from] RegionError),
    /// A chunk whose data this port cannot use, where Java would have failed later, on first access.
    #[error("chunk {x},{z}: {what}")]
    BadChunk { x: i32, z: i32, what: String },
    /// The storage's IO thread is gone (it panicked); nothing more can be read or written.
    #[error("the storage's IO thread has stopped")]
    IoStopped,
}

impl StorageError {
    /// Whether this is a `LevelConflictException`.
    pub fn is_level_conflict(&self) -> bool {
        matches!(self, StorageError::LevelConflict(_))
    }
}
