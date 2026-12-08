//! `stats.StatsSyncher`: reads and writes the player's stats files (Java: `net.minecraft.stats.StatsSyncher`).
//!
//! The files are in the game's `stats/` folder, named by the player's name in lower case:
//! - `stats_<name>_unsent.dat`: every count this game made. Written through `.tmp`, with the last one kept as `.old`;
//!   read from whichever of the three is there, in that order.
//! - `stats_<name>.dat`: b1.7.3's server's counts, which a game could download once. Read at start, in the
//!   background; never written in practice.
//!
//! Java started a thread for each background read or write and refused another while one ran (`busy`). Here one
//! thread of the syncher's own (`stats-io`) runs them, in the order given, as the storage's IO thread does for a
//! world; `busy` still says whether one is running. Java's `failed` map was never set, and its send delay never
//! started: they are left out.

use super::player_stats::{PlayerStats, StatMap};
use crossbeam_channel::{Sender, unbounded};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

/// The player's six files.
#[derive(Clone, Debug)]
struct Files {
    user_name: String,
    unsent: PathBuf,
    stats: PathBuf,
    unsent_tmp: PathBuf,
    stats_tmp: PathBuf,
    unsent_old: PathBuf,
    stats_old: PathBuf,
}

/// What the background thread shares with the game.
#[derive(Debug, Default)]
struct Shared {
    busy: AtomicBool,
    /// `received`: the stats file's counts, once read.
    received: Mutex<Option<StatMap>>,
}

impl Shared {
    fn received(&self) -> MutexGuard<'_, Option<StatMap>> {
        self.received.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

type Job = Box<dyn FnOnce() + Send>;

/// See the module docs.
pub struct StatsSyncher {
    files: Arc<Files>,
    shared: Arc<Shared>,
    jobs: Option<Sender<Job>>,
    worker: Option<JoinHandle<()>>,
    /// Ticks until the next background save may start.
    save_delay: i32,
}

impl StatsSyncher {
    /// `new StatsSyncher(user, playerStats, dir)`. Returns the syncher and what the unsent file held, which Java
    /// handed to `playerStats.addAll` here; the stats file is read in the background.
    pub fn new(user_name: &str, dir: &Path) -> (Self, Option<StatMap>) {
        let lower = user_name.to_lowercase();
        let file = |suffix: &str| dir.join(format!("stats_{lower}{suffix}"));
        let files = Files {
            user_name: user_name.to_owned(),
            unsent: file("_unsent.dat"),
            stats: file(".dat"),
            unsent_old: file("_unsent.old"),
            stats_old: file(".old"),
            unsent_tmp: file("_unsent.tmp"),
            stats_tmp: file(".tmp"),
        };
        if lower != user_name {
            // Files from before names were lower-cased. On a case-blind file system the new name already finds them.
            for (suffix, to) in [
                ("_unsent.dat", &files.unsent),
                (".dat", &files.stats),
                ("_unsent.old", &files.unsent_old),
                (".old", &files.stats_old),
                ("_unsent.tmp", &files.unsent_tmp),
                (".tmp", &files.stats_tmp),
            ] {
                let old = dir.join(format!("stats_{user_name}{suffix}"));
                if old.exists() && !old.is_dir() && !to.exists() {
                    let _ = std::fs::rename(&old, to);
                }
            }
        }
        let (tx, rx) = unbounded::<Job>();
        let worker = std::thread::Builder::new()
            .name("stats-io".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    job();
                }
            })
            .map_err(|e| tracing::error!("could not start the stats thread: {e}"))
            .ok();
        let mut syncher = StatsSyncher {
            files: Arc::new(files),
            shared: Arc::new(Shared::default()),
            jobs: worker.is_some().then_some(tx),
            worker,
            save_delay: 0,
        };
        let unsent = if syncher.files.unsent.exists() {
            let f = &syncher.files;
            load_any(&f.unsent, &f.unsent_tmp, &f.unsent_old)
        } else {
            None
        };
        syncher.get_stats();
        (syncher, unsent)
    }

    /// Runs a job on the stats thread, or here if there is none.
    fn submit(&self, job: impl FnOnce() + Send + 'static) {
        let job: Job = Box::new(job);
        let job = match &self.jobs {
            Some(jobs) => match jobs.send(job) {
                Ok(()) => return,
                Err(failed) => failed.0,
            },
            None => job,
        };
        tracing::warn!("the stats thread is gone; saving on the game's thread");
        job();
    }

    /// `getStats()`: in the background, writes the stats file if counts were received, or else reads it if it is
    /// there.
    fn get_stats(&mut self) {
        assert!(!self.shared.busy.load(Ordering::Acquire), "Can't get stats from server while StatsSyncher is busy!");
        self.save_delay = 100;
        self.shared.busy.store(true, Ordering::Release);
        let (files, shared) = (self.files.clone(), self.shared.clone());
        self.submit(move || {
            let received = shared.received().take();
            match received {
                Some(received) => {
                    if let Err(e) = save(&files.user_name, &received, &files.stats, &files.stats_tmp, &files.stats_old)
                    {
                        tracing::warn!("{}: {e}", files.stats.display());
                    }
                    *shared.received() = Some(received);
                }
                None if files.stats.exists() => {
                    *shared.received() = load_any(&files.stats, &files.stats_tmp, &files.stats_old);
                }
                None => {}
            }
            shared.busy.store(false, Ordering::Release);
        });
    }

    /// `saveStats(map)`: writes the unsent file in the background. Call it only when [`Self::can_save`].
    pub fn save_stats(&mut self, map: StatMap) {
        assert!(!self.shared.busy.load(Ordering::Acquire), "Can't save stats while StatsSyncher is busy!");
        self.save_delay = 100;
        self.shared.busy.store(true, Ordering::Release);
        let (files, shared) = (self.files.clone(), self.shared.clone());
        self.submit(move || {
            if let Err(e) = save(&files.user_name, &map, &files.unsent, &files.unsent_tmp, &files.unsent_old) {
                tracing::warn!("{}: {e}", files.unsent.display());
            }
            shared.busy.store(false, Ordering::Release);
        });
    }

    /// `saveNow(map)`: writes the unsent file on this thread, after waiting up to 3 seconds for the background to
    /// finish (and then going ahead regardless, as Java did).
    pub fn save_now(&mut self, map: &StatMap) {
        let mut tries = 30;
        while self.shared.busy.load(Ordering::Acquire) {
            tries -= 1;
            if tries <= 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.shared.busy.store(true, Ordering::Release);
        let f = &self.files;
        if let Err(e) = save(&f.user_name, map, &f.unsent, &f.unsent_tmp, &f.unsent_old) {
            tracing::warn!("{}: {e}", f.unsent.display());
        }
        self.shared.busy.store(false, Ordering::Release);
    }

    /// `canSave()`: 100 ticks since the last background start, and nothing running.
    pub fn can_save(&self) -> bool {
        self.save_delay <= 0 && !self.shared.busy.load(Ordering::Acquire)
    }

    /// `tick()`: counts the delay down, and hands over the stats file's counts once (`mergeTotals`).
    pub fn tick(&mut self) -> Option<StatMap> {
        if self.save_delay > 0 {
            self.save_delay -= 1;
        }
        self.shared.received().take()
    }

    /// Whether a background read or write is running.
    pub fn is_busy(&self) -> bool {
        self.shared.busy.load(Ordering::Acquire)
    }
}

impl Drop for StatsSyncher {
    /// Lets the stats thread finish what it was given, as Java's threads ran on after the game asked to stop.
    fn drop(&mut self) {
        drop(self.jobs.take());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// `loadAny(file, tmp, old)`: the file if it is there, else the old one, else the temporary one.
fn load_any(file: &Path, tmp: &Path, old: &Path) -> Option<StatMap> {
    if file.exists() {
        load(file)
    } else if old.exists() {
        load(old)
    } else if tmp.exists() {
        load(tmp)
    } else {
        None
    }
}

/// `load(file)`: the file's lines joined (`readLine` drops each line end) and parsed. `None` where Java's was null.
fn load(file: &Path) -> Option<StatMap> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::warn!("{}: {e}", file.display());
            return None;
        }
    };
    // FileReader read UTF-8 (JDK 18 and later), putting U+FFFD for bytes that are not.
    let text: String = String::from_utf8_lossy(&bytes).chars().filter(|&c| c != '\r' && c != '\n').collect();
    match PlayerStats::parse(&text) {
        Ok(map) => map,
        Err(e) => {
            tracing::warn!("{}: {e}", file.display());
            None
        }
    }
}

/// `save(map, file, tmp, old)`: writes the temporary file, moves the file to the old one, and the temporary one to
/// the file. A write that fails stops there, before the renames; Java's `PrintWriter` hid the failure and went on.
fn save(user_name: &str, map: &StatMap, file: &Path, tmp: &Path, old: &Path) -> std::io::Result<()> {
    std::fs::write(tmp, PlayerStats::to_json(Some(user_name), Some("local"), map))?;
    if old.exists() {
        let _ = std::fs::remove_file(old);
    }
    if file.exists() {
        let _ = std::fs::rename(file, old);
    }
    std::fs::rename(tmp, file)
}
