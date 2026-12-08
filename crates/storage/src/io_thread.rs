//! The storage's IO thread: one per open world, doing its disk work off the tick thread (RESEARCH.md E7). Not a Java
//! class: b1.7.3 read and wrote every file on the tick thread.
//!
//! The tick thread hands over jobs, closures that get the thread's [`IoState`]; the thread runs them one at a time, in
//! the order they came. That order is what keeps the files right: a read queued after a write of the same file or
//! chunk sees what was written, and the last write wins as in Java. Saving a chunk costs the tick thread only a copy
//! of its sections and its entities' NBT; the NBT encoding, the deflate and the write happen here.
//!
//! The thread owns the open region files (Java's static `RegionFiles` cache) and checks `session.lock` before it
//! writes a chunk or `level.dat`, once for each batch of jobs it finds queued, where Java checked before every chunk.
//! A conflict stops every later chunk and `level.dat` write, and the next save on the tick thread fails with
//! [`StorageError::LevelConflict`], as Java's `checkSession` threw there.
//!
//! Errors in a job are logged and the thread carries on, as b1.7.3 printed them and carried on. When the last handle
//! goes, the thread finishes every queued job and stops.
//!
//! [`IoMode::Inline`] runs each job at once on the caller's thread instead, checking the session for each write, as
//! b1.7.3 did. It is for measuring what the thread saves, and for tools that want no thread.

use crate::error::{CONFLICT_MESSAGE, SESSION_LOCK_MESSAGE, StorageError};
use crate::region::RegionFiles;
use crossbeam_channel::{Sender, unbounded};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Where the storage's disk work runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IoMode {
    /// On the storage's own thread, off the tick thread.
    #[default]
    Thread,
    /// On the caller's thread, as b1.7.3 did it.
    Inline,
}

/// A world's `session.lock`, and the id this game wrote into it.
#[derive(Clone, Debug)]
pub(crate) struct SessionLock {
    pub path: PathBuf,
    pub id: i64,
}

impl SessionLock {
    /// `checkSession`: the lock still holds this game's id.
    pub fn check(&self) -> Result<(), StorageError> {
        let bytes = std::fs::read(&self.path).map_err(|_| StorageError::LevelConflict(SESSION_LOCK_MESSAGE))?;
        let Some(first) = bytes.first_chunk::<8>() else {
            // DataInputStream.readLong at the end of the file: an EOFException, so an IOException.
            return Err(StorageError::LevelConflict(SESSION_LOCK_MESSAGE));
        };
        if i64::from_be_bytes(*first) != self.id {
            return Err(StorageError::LevelConflict(CONFLICT_MESSAGE));
        }
        Ok(())
    }
}

/// What the tick thread reads of the IO thread's work.
#[derive(Debug, Default)]
struct Stats {
    /// 0 while the session is ours; 1 after a conflict; 2 after the lock could not be read.
    conflict: AtomicU8,
    /// The bytes the world's files have grown by since the storage opened: Java's `setSizeOnDisk` additions.
    added_bytes: AtomicI64,
}

/// The IO thread's own state, which each job gets.
pub struct IoState {
    /// The open region files.
    pub(crate) regions: RegionFiles,
    session: Option<SessionLock>,
    /// Whether the lock was read since the thread last found its queue empty.
    session_checked: bool,
    stats: Arc<Stats>,
}

impl IoState {
    /// `checkSession` before a chunk or `level.dat` write: whether the write may go ahead. Reads the lock once for
    /// each batch of jobs; after a conflict, never again.
    pub(crate) fn may_write(&mut self) -> bool {
        if self.stats.conflict.load(Ordering::Acquire) != 0 {
            return false;
        }
        if self.session_checked {
            return true;
        }
        self.session_checked = true;
        let Some(session) = &self.session else { return true };
        match session.check() {
            Ok(()) => true,
            Err(e) => {
                tracing::error!("{}: {e}; no more chunks or level data are written", session.path.display());
                let code = if matches!(e, StorageError::LevelConflict(CONFLICT_MESSAGE)) { 1 } else { 2 };
                self.stats.conflict.store(code, Ordering::Release);
                false
            }
        }
    }

    /// Adds to the size on disk (Java: `levelData.setSizeOnDisk(levelData.getSizeOnDisk() + n)`).
    pub(crate) fn add_size(&self, n: i64) {
        self.stats.added_bytes.fetch_add(n, Ordering::AcqRel);
    }

    /// The bytes added so far.
    pub(crate) fn added_bytes(&self) -> i64 {
        self.stats.added_bytes.load(Ordering::Acquire)
    }
}

type Job = Box<dyn FnOnce(&mut IoState) + Send>;

enum Runner {
    Thread { tx: Option<Sender<Job>>, join: Option<JoinHandle<()>> },
    Inline(Mutex<IoState>),
}

struct Owner {
    runner: Runner,
    stats: Arc<Stats>,
}

impl Drop for Owner {
    fn drop(&mut self) {
        if let Runner::Thread { tx, join } = &mut self.runner {
            // Closing the channel lets the thread run what is queued and stop.
            drop(tx.take());
            if let Some(join) = join.take() {
                let _ = join.join();
            }
        }
    }
}

/// A handle on a world's IO thread. Clones share the thread; it stops after the last one goes.
#[derive(Clone)]
pub struct IoHandle(Arc<Owner>);

impl std::fmt::Debug for IoHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IoHandle").field("inline", &matches!(self.0.runner, Runner::Inline(_))).finish()
    }
}

fn run(job: Job, state: &mut IoState) {
    if let Err(panic) = catch_unwind(AssertUnwindSafe(|| job(state))) {
        let what = panic
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| panic.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        tracing::error!("storage IO job panicked: {what}");
    }
}

impl IoHandle {
    /// Starts the IO for a world, checking `session` (if any) before writes.
    pub(crate) fn new(mode: IoMode, session: Option<SessionLock>) -> Self {
        let stats = Arc::new(Stats::default());
        let mut state = IoState { regions: RegionFiles::new(), session, session_checked: false, stats: stats.clone() };
        let runner = match mode {
            IoMode::Inline => Runner::Inline(Mutex::new(state)),
            IoMode::Thread => {
                let (tx, rx) = unbounded::<Job>();
                let join = std::thread::Builder::new()
                    .name("storage-io".into())
                    .spawn(move || {
                        while let Ok(job) = rx.recv() {
                            // The queue was empty: a new batch, so the session is read again before a write.
                            state.session_checked = false;
                            run(job, &mut state);
                            while let Ok(job) = rx.try_recv() {
                                run(job, &mut state);
                            }
                        }
                        state.regions.close_all();
                    })
                    .expect("spawn the storage IO thread");
                Runner::Thread { tx: Some(tx), join: Some(join) }
            }
        };
        IoHandle(Arc::new(Owner { runner, stats }))
    }

    /// Queues a job. If the thread is gone, the job is dropped with an error in the log.
    pub(crate) fn submit(&self, job: impl FnOnce(&mut IoState) + Send + 'static) {
        match &self.0.runner {
            Runner::Thread { tx, .. } => {
                if tx.as_ref().is_none_or(|tx| tx.send(Box::new(job)).is_err()) {
                    tracing::error!("storage IO thread has stopped; a write was dropped");
                }
            }
            Runner::Inline(state) => {
                let mut state = state.lock().unwrap_or_else(|p| p.into_inner());
                state.session_checked = false;
                run(Box::new(job), &mut state);
            }
        }
    }

    /// Runs a job after everything queued before it, and waits for its result.
    pub(crate) fn call<R: Send + 'static>(
        &self,
        job: impl FnOnce(&mut IoState) -> R + Send + 'static,
    ) -> Result<R, StorageError> {
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.submit(move |state| {
            let _ = tx.send(job(state));
        });
        rx.recv().map_err(|_| StorageError::IoStopped)
    }

    /// Waits until every job queued so far is done.
    pub fn flush(&self) {
        let _ = self.call(|_| ());
    }

    /// The conflict the IO thread found in `session.lock`, if any.
    pub fn conflict(&self) -> Result<(), StorageError> {
        match self.0.stats.conflict.load(Ordering::Acquire) {
            0 => Ok(()),
            1 => Err(StorageError::LevelConflict(CONFLICT_MESSAGE)),
            _ => Err(StorageError::LevelConflict(SESSION_LOCK_MESSAGE)),
        }
    }

    /// The bytes the world's files have grown by, as far as the IO thread has got.
    pub fn added_bytes(&self) -> i64 {
        self.0.stats.added_bytes.load(Ordering::Acquire)
    }

    /// Closes the open region files, after what is queued (`RegionFiles.closeAll`).
    pub fn close_regions(&self) {
        self.submit(|state| state.regions.close_all());
    }
}

/// Writes a file through a temporary one, then swaps it in, as b1.7.3 wrote player and chunk files: write `tmp`,
/// delete `path` if it exists, rename. The errors are Java's: the caller logs them.
pub(crate) fn write_via_temp(tmp: &Path, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(tmp, bytes)?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    // File.renameTo's result is ignored in Java.
    let _ = std::fs::rename(tmp, path);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_run_in_order_and_flush_waits() {
        for mode in [IoMode::Thread, IoMode::Inline] {
            let io = IoHandle::new(mode, None);
            let seen = Arc::new(Mutex::new(Vec::new()));
            for i in 0..100 {
                let seen = seen.clone();
                io.submit(move |_| seen.lock().unwrap().push(i));
            }
            io.flush();
            assert_eq!(*seen.lock().unwrap(), (0..100).collect::<Vec<_>>());
            assert_eq!(io.call(|s| s.added_bytes()).unwrap(), 0);
        }
    }

    #[test]
    fn a_panicking_job_does_not_stop_the_thread() {
        let io = IoHandle::new(IoMode::Thread, None);
        io.submit(|_| panic!("boom"));
        assert!(io.call(|_| -> i32 { panic!("again") }).is_err());
        assert_eq!(io.call(|_| 7).unwrap(), 7);
    }

    #[test]
    fn a_conflict_stops_writes() {
        let dir = std::env::temp_dir().join(format!("pc-io-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.lock");
        std::fs::write(&path, 5i64.to_be_bytes()).unwrap();
        let io = IoHandle::new(IoMode::Thread, Some(SessionLock { path: path.clone(), id: 5 }));
        // Each check starts a new batch, as when the queue has emptied. Two calls in a row can share one batch when
        // the IO thread is slow to look at its queue again, and then the second would not read the lock.
        let check = |io: &IoHandle| {
            io.call(|s| {
                s.session_checked = false;
                s.may_write()
            })
            .unwrap()
        };
        assert!(check(&io));
        io.conflict().unwrap();
        std::fs::write(&path, 6i64.to_be_bytes()).unwrap();
        assert!(!check(&io));
        assert!(io.conflict().unwrap_err().is_level_conflict());
        std::fs::write(&path, 5i64.to_be_bytes()).unwrap();
        assert!(!check(&io), "a conflict stays");
        drop(io);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
