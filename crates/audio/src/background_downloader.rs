//! The resource download thread (Java: `net.minecraft.client.BackgroundDownloader`).
//!
//! At start the Java game fetched the sounds, records and music its sound folder lacked, on a thread of its own, and
//! handed each file to the game as soon as it was there (`Minecraft.fileDownloaded`). It listed them from Mojang's
//! resource bucket, `http://s3.amazonaws.com/MinecraftResources/`, which no longer exists. The same files, under the
//! same names, are in Mojang's asset store, listed by the `pre-1.6` asset index that b1.7.3's launcher profile names.
//! This thread reads that index ([`INDEX_URL`]) in the bucket's place and walks it as the Java thread walked the
//! bucket:
//! - two passes over the listing: the effects (`sound/` and `newsound/`) first, so that they play soon, then the
//!   records and the music;
//! - each pass in the listing's order: names sorted by their bytes, as the bucket listed its keys;
//! - a file already in the folder with the listed size is not fetched again;
//! - each file, fetched or found, goes to the game as soon as it is ready ([`BackgroundDownloader::downloaded`]);
//! - when the listing cannot be read, as with no network, every file already in the folder goes to the game instead
//!   (`loadAll`), in the order [`sound_folder::list`] gives.
//!
//! What differs from the Java thread:
//! - only the folders the game plays are fetched ([`sound_folder::category`]). The bucket also held later versions'
//!   `sound3/`, which b1.7.3 fetched and never played;
//! - a file is written under a temporary name first and renamed into place once whole, and a download of the wrong
//!   length is dropped, so a stopped or broken download never leaves half a sound where the game reads it.

use crate::sound_folder;
use crossbeam_channel::{Receiver, Sender, TryIter};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The asset index b1.7.3's launcher profile names (`assetIndex` of `b1.7.3.json`): every file the resource bucket held,
/// with its size and its SHA-1 in the asset store.
pub const INDEX_URL: &str =
    "https://piston-meta.mojang.com/v1/packages/3d8e55480977e32acd9844e545177e69a52f594b/pre-1.6.json";

/// Where the asset store keeps its files, each at `<first two digits of its hash>/<hash>`.
pub const OBJECTS_URL: &str = "https://resources.download.minecraft.net/";

/// The thread's name, as Java named it.
const THREAD_NAME: &str = "Resource download thread";

/// The largest index accepted: the real one is 74 KB.
const INDEX_LIMIT: u64 = 16 << 20;

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("{0}")]
    Http(String),
    #[error("the asset index cannot be read: {0}")]
    Index(String),
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("{key}: {got} bytes where the index lists {expected}")]
    Length { key: String, expected: u64, got: u64 },
    #[error("stopped")]
    Stopped,
}

/// One file of the listing: its name in the sound folder (`newsound/step/grass1.ogg`), its hash in the asset store
/// and its size in bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub hash: String,
    pub size: u64,
}

/// Where the listing and the files come from: Mojang's asset store ([`MojangAssets`]), or a stand-in in tests.
pub trait Source: Send + 'static {
    /// The asset index, as JSON.
    fn index(&mut self) -> Result<Vec<u8>, DownloadError>;
    /// The file `entry`, to read.
    fn open(&mut self, entry: &Entry) -> Result<Box<dyn Read + Send>, DownloadError>;
}

/// Mojang's asset store, over HTTPS.
pub struct MojangAssets {
    agent: ureq::Agent,
}

impl MojangAssets {
    pub fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_per_read(Some(Duration::from_secs(30)))
            .build()
            .into();
        Self { agent }
    }
}

impl Default for MojangAssets {
    fn default() -> Self {
        Self::new()
    }
}

impl Source for MojangAssets {
    fn index(&mut self) -> Result<Vec<u8>, DownloadError> {
        let mut response = self.agent.get(INDEX_URL).call().map_err(|e| DownloadError::Http(e.to_string()))?;
        response
            .body_mut()
            .with_config()
            .limit(INDEX_LIMIT)
            .read_to_vec()
            .map_err(|e| DownloadError::Http(e.to_string()))
    }

    fn open(&mut self, entry: &Entry) -> Result<Box<dyn Read + Send>, DownloadError> {
        let url = format!("{OBJECTS_URL}{}/{}", &entry.hash[..2], entry.hash);
        let response = self.agent.get(&url).call().map_err(|e| DownloadError::Http(format!("{}: {e}", entry.key)))?;
        Ok(Box::new(response.into_body().into_reader()))
    }
}

/// Reads an asset index (`{"objects": {"<name>": {"hash": "<sha1>", "size": <bytes>}, ...}}`) into its files, sorted
/// by the bytes of their names as the resource bucket listed them. Names that would leave the sound folder and
/// hashes that are not 40 hexadecimal digits are left out.
pub fn parse_index(json: &[u8]) -> Result<Vec<Entry>, DownloadError> {
    let index: serde_json::Value = serde_json::from_slice(json).map_err(|e| DownloadError::Index(e.to_string()))?;
    let objects = index
        .get("objects")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| DownloadError::Index("no \"objects\"".into()))?;
    let mut entries = Vec::with_capacity(objects.len());
    for (key, object) in objects {
        let hash = object.get("hash").and_then(serde_json::Value::as_str).unwrap_or_default();
        let size = object.get("size").and_then(serde_json::Value::as_u64);
        let (Some(size), true, true) = (size, is_sha1(hash), is_safe_name(key)) else {
            tracing::debug!("the asset index's entry {key:?} is not usable");
            continue;
        };
        entries.push(Entry { key: key.clone(), hash: hash.to_ascii_lowercase(), size });
    }
    entries.sort_by(|a, b| a.key.as_bytes().cmp(b.key.as_bytes()));
    Ok(entries)
}

fn is_sha1(hash: &str) -> bool {
    hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A relative path of plain names joined by `/`: nothing that could reach outside the folder it is joined to.
fn is_safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['\\', ':', '\0'])
        && name.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

/// The pass a file is fetched in: 0 for the effects, whose folder is `sound` or `newsound` exactly (Java's `equals`),
/// 1 for the rest. `None` for a file the game does not play, which is not fetched.
pub fn pass(key: &str) -> Option<u8> {
    sound_folder::category(key)?;
    let (folder, _) = key.split_once('/')?;
    Some(if folder == "sound" || folder == "newsound" { 0 } else { 1 })
}

/// The resource download thread, and the files it has ready for the game.
pub struct BackgroundDownloader {
    folder: PathBuf,
    stopped: Arc<AtomicBool>,
    files: Receiver<(String, PathBuf)>,
}

impl BackgroundDownloader {
    /// Creates the sound folder if it is missing and starts the thread on Mojang's asset store.
    pub fn start(folder: impl Into<PathBuf>) -> io::Result<Self> {
        Self::start_with(folder, MojangAssets::new())
    }

    /// Creates the sound folder if it is missing and starts the thread on `source`.
    pub fn start_with(folder: impl Into<PathBuf>, source: impl Source) -> io::Result<Self> {
        let folder = folder.into();
        std::fs::create_dir_all(&folder)?;
        let stopped = Arc::new(AtomicBool::new(false));
        let (tx, files) = crossbeam_channel::unbounded();
        let worker = Worker { folder: folder.clone(), stopped: stopped.clone(), files: tx };
        std::thread::Builder::new().name(THREAD_NAME.into()).spawn(move || worker.run(source))?;
        Ok(Self { folder, stopped, files })
    }

    /// The sound folder the thread fills.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The files ready since the last call, each named by its path in the sound folder (`newsound/step/grass1.ogg`),
    /// in the order the thread readied them: give each to `SoundEngine::file_downloaded`.
    pub fn downloaded(&self) -> TryIter<'_, (String, PathBuf)> {
        self.files.try_iter()
    }

    /// Waits for the thread to finish, and returns the files it readied that [`Self::downloaded`] has not taken.
    pub fn wait(&self) -> Vec<(String, PathBuf)> {
        self.files.iter().collect()
    }

    /// `forceReload`: every file now in the sound folder, in the order `loadAll` added them. Java's F3+S gave these
    /// to a new sound engine.
    pub fn force_reload(&self) -> Vec<(String, PathBuf)> {
        sound_folder::list(&self.folder)
    }

    /// `halt`: the thread stops at its next file, or within its next read of one.
    pub fn halt(&self) {
        self.stopped.store(true, Ordering::Release);
    }
}

impl Drop for BackgroundDownloader {
    fn drop(&mut self) {
        // The Java thread was a daemon: nothing waits for it. A read it is blocked in ends at its timeout.
        self.halt();
    }
}

/// The thread's side.
struct Worker {
    folder: PathBuf,
    stopped: Arc<AtomicBool>,
    files: Sender<(String, PathBuf)>,
}

impl Worker {
    fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    /// `run`.
    fn run(self, mut source: impl Source) {
        let entries = match source.index().and_then(|json| parse_index(&json)) {
            Ok(entries) => entries,
            Err(e) => {
                tracing::info!("cannot list the sounds to download ({e}); using those in {}", self.folder.display());
                self.load_all();
                return;
            }
        };
        let (mut fetched, mut found) = (0usize, 0usize);
        for pass in 0..2 {
            for entry in &entries {
                if entry.size == 0 || self::pass(&entry.key) != Some(pass) {
                    continue;
                }
                match self.check_download(&mut source, entry) {
                    Ok(true) => fetched += 1,
                    Ok(false) => found += 1,
                    Err(DownloadError::Stopped) => return,
                    Err(e) => tracing::warn!("cannot download {}: {e}", entry.key),
                }
                if self.stopped() {
                    return;
                }
            }
        }
        tracing::info!("sounds: {fetched} downloaded, {found} already in {}", self.folder.display());
    }

    /// `loadAll`: every file already in the folder.
    fn load_all(&self) {
        for file in sound_folder::list(&self.folder) {
            if self.files.send(file).is_err() {
                return;
            }
        }
    }

    /// `checkDownload`: fetches the file unless it is there with the listed size, then hands it to the game. True if
    /// it was fetched.
    fn check_download(&self, source: &mut impl Source, entry: &Entry) -> Result<bool, DownloadError> {
        let out = entry.key.split('/').fold(self.folder.clone(), |path, part| path.join(part));
        let present = std::fs::metadata(&out).is_ok_and(|m| m.is_file() && m.len() == entry.size);
        if !present {
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            self.download(source, entry, &out)?;
        }
        // The game may have gone; then nobody wants the file.
        let _ = self.files.send((entry.key.clone(), out));
        Ok(!present)
    }

    /// `download`: the file into a temporary file at the top of the folder, which the game never reads (it reads
    /// only the category folders), renamed into place once whole.
    fn download(&self, source: &mut impl Source, entry: &Entry, out: &Path) -> Result<(), DownloadError> {
        let temp = self.folder.join(format!(".download-{}", std::process::id()));
        let result = self.copy(source, entry, &temp).and_then(|()| Ok(std::fs::rename(&temp, out)?));
        if result.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        result
    }

    fn copy(&self, source: &mut impl Source, entry: &Entry, temp: &Path) -> Result<(), DownloadError> {
        let mut input = source.open(entry)?;
        let mut output = io::BufWriter::new(std::fs::File::create(temp)?);
        let mut buffer = vec![0u8; 64 * 1024];
        let mut length = 0u64;
        loop {
            if self.stopped() {
                return Err(DownloadError::Stopped);
            }
            let n = match input.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.into()),
            };
            length += n as u64;
            if length > entry.size {
                break;
            }
            output.write_all(&buffer[..n])?;
        }
        output.into_inner().map_err(io::IntoInnerError::into_error)?.sync_all()?;
        if length != entry.size {
            return Err(DownloadError::Length { key: entry.key.clone(), expected: entry.size, got: length });
        }
        Ok(())
    }
}
