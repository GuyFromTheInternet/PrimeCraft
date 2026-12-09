//! The resource download thread (`BackgroundDownloader`) against a stand-in for Mojang's asset store: the listing's
//! order and passes, what is fetched and what is found, the folder without a listing, bad downloads and stopping. The
//! last test, ignored unless asked for, downloads every sound from Mojang and checks it against `assets/sounds`.

use pc_audio::background_downloader::{BackgroundDownloader, DownloadError, Entry, Source, parse_index, pass};
use pc_audio::{SoundEngine, sound_folder};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pc-audio-download-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(root: &Path, name: &str, bytes: &[u8]) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// An asset index listing `files` as (name, hash, size), in the order given.
fn index_json(files: &[(&str, String, u64)]) -> Vec<u8> {
    let objects: Vec<String> = files
        .iter()
        .map(|(name, hash, size)| format!("{name:?}: {{\"hash\": \"{hash}\", \"size\": {size}}}"))
        .collect();
    format!("{{\"map_to_resources\": true, \"objects\": {{{}}}}}", objects.join(", ")).into_bytes()
}

fn hash(i: usize) -> String {
    format!("{i:040x}")
}

/// A stand-in store: an index, the files by hash, and the names of the files opened, in order.
struct Store {
    index: Option<Vec<u8>>,
    files: HashMap<String, Vec<u8>>,
    opened: Arc<Mutex<Vec<String>>>,
}

impl Store {
    /// A store whose index lists `files` with their real sizes, in the order given.
    fn new(files: &[(&str, &[u8])]) -> Self {
        let listed: Vec<(&str, String, u64)> =
            files.iter().enumerate().map(|(i, (name, bytes))| (*name, hash(i), bytes.len() as u64)).collect();
        Self {
            index: Some(index_json(&listed)),
            files: files.iter().enumerate().map(|(i, (_, bytes))| (hash(i), bytes.to_vec())).collect(),
            opened: Arc::default(),
        }
    }
}

impl Source for Store {
    fn index(&mut self) -> Result<Vec<u8>, DownloadError> {
        self.index.clone().ok_or_else(|| DownloadError::Http("no network".into()))
    }

    fn open(&mut self, entry: &Entry) -> Result<Box<dyn Read + Send>, DownloadError> {
        self.opened.lock().unwrap().push(entry.key.clone());
        let bytes = self.files.get(&entry.hash).cloned().ok_or_else(|| DownloadError::Http("404".into()))?;
        Ok(Box::new(std::io::Cursor::new(bytes)))
    }
}

fn names(files: &[(String, PathBuf)]) -> Vec<&str> {
    files.iter().map(|(name, _)| name.as_str()).collect()
}

/// Files at the top of the folder: the download's temporary file must not be left there.
fn top_files(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn the_index_is_read_in_the_buckets_order() {
    let json = index_json(&[
        ("streaming/cat.mus", hash(1), 10),
        ("newsound/step/grass2.ogg", hash(2), 10),
        ("newsound/step/Grass1.ogg", hash(3), 10),
        ("sound3/x.ogg", hash(4), 10),
        ("READ_ME_I_AM_VERY_IMPORTANT", hash(5), 10),
        ("../escape/a.ogg", hash(6), 10),
        ("newsound//a.ogg", hash(7), 10),
        ("newsound\\a.ogg", hash(8), 10),
        ("newsound/badhash.ogg", "not a hash".into(), 10),
        ("music/calm1.ogg", hash(9).to_uppercase(), 10),
        ("newsound/random/click.ogg", hash(10), 0),
    ]);
    let entries = parse_index(&json).unwrap();
    let keys: Vec<&str> = entries.iter().map(|e| e.key.as_str()).collect();
    // By bytes: upper case before lower case, as the bucket listed its keys.
    assert_eq!(
        keys,
        [
            "READ_ME_I_AM_VERY_IMPORTANT",
            "music/calm1.ogg",
            "newsound/random/click.ogg",
            "newsound/step/Grass1.ogg",
            "newsound/step/grass2.ogg",
            "sound3/x.ogg",
            "streaming/cat.mus",
        ]
    );
    assert_eq!(entries[1].hash, hash(9), "hashes are kept in lower case, as the store names its files");
    assert_eq!(entries[2].size, 0);

    // The effects first; then the records and music; never what the game does not play.
    assert_eq!(pass("sound/step/stone1.ogg"), Some(0));
    assert_eq!(pass("newsound/step/grass1.ogg"), Some(0));
    assert_eq!(pass("streaming/13.mus"), Some(1));
    assert_eq!(pass("music/calm1.ogg"), Some(1));
    assert_eq!(pass("newmusic/hal1.ogg"), Some(1));
    assert_eq!(pass("sound3/step/grass1.ogg"), None);
    assert_eq!(pass("READ_ME_I_AM_VERY_IMPORTANT"), None);
    assert_eq!(pass("pack.mcmeta"), None);
    // Java chose the pass with `equals` but the category with `equalsIgnoreCase`.
    assert_eq!(pass("Sound/step/stone1.ogg"), Some(1));

    assert!(parse_index(b"not json").is_err());
    assert!(parse_index(b"{\"no objects\": 1}").is_err());
}

#[test]
fn missing_files_are_fetched_effects_first() {
    let dir = temp_dir("fetch");
    let store = Store::new(&[
        ("music/calm1.ogg", b"calm one"),
        ("newsound/a/b1.ogg", b"b one"),
        ("newsound/a/b2.ogg", b"b two"),
        ("newmusic/hal1.ogg", b"hal one"),
        ("sound/x/y.ogg", b"x y"),
        ("sound3/z.ogg", b"never fetched"),
        ("streaming/where are we now.mus", b"a record"),
        ("newsound/zero.ogg", b""),
    ]);
    let opened = store.opened.clone();
    // Already there with the listed size: found, not fetched.
    write(&dir, "newsound/a/b1.ogg", b"B ONE");
    // There with another size: fetched again.
    write(&dir, "music/calm1.ogg", b"old");

    let downloader = BackgroundDownloader::start_with(&dir, store).unwrap();
    let files = downloader.wait();
    assert_eq!(
        names(&files),
        [
            "newsound/a/b1.ogg",
            "newsound/a/b2.ogg",
            "sound/x/y.ogg",
            "music/calm1.ogg",
            "newmusic/hal1.ogg",
            "streaming/where are we now.mus",
        ]
    );
    assert_eq!(
        *opened.lock().unwrap(),
        [
            "newsound/a/b2.ogg",
            "sound/x/y.ogg",
            "music/calm1.ogg",
            "newmusic/hal1.ogg",
            "streaming/where are we now.mus"
        ]
    );
    for (name, path) in &files {
        assert_eq!(path, &dir.join(name), "{name}");
    }
    assert_eq!(std::fs::read(dir.join("newsound/a/b1.ogg")).unwrap(), b"B ONE");
    assert_eq!(std::fs::read(dir.join("music/calm1.ogg")).unwrap(), b"calm one");
    assert_eq!(std::fs::read(dir.join("streaming/where are we now.mus")).unwrap(), b"a record");
    assert!(!dir.join("sound3").exists());
    assert!(!dir.join("newsound/zero.ogg").exists());
    assert!(top_files(&dir).is_empty(), "left at the top: {:?}", top_files(&dir));

    // The game adds each as `fileDownloaded` did.
    let mut engine = SoundEngine::new();
    assert!(files.into_iter().all(|(name, path)| engine.file_downloaded(&name, path)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn without_a_listing_the_folder_is_used() {
    let dir = temp_dir("offline");
    write(&dir, "newsound/step/grass1.ogg", b"1");
    write(&dir, "streaming/13.mus", b"2");
    write(&dir, "Music/calm1.ogg", b"3");
    write(&dir, "sound3/x.ogg", b"4");
    write(&dir, "stray.ogg", b"5");
    let mut store = Store::new(&[]);
    store.index = None;
    let downloader = BackgroundDownloader::start_with(&dir, store).unwrap();
    let files = downloader.wait();
    // `loadAll`: everything, in the order the Java game listed the folder; `fileDownloaded` then sorts it out.
    assert_eq!(files, sound_folder::list(&dir));
    assert_eq!(downloader.force_reload(), files);
    let mut engine = SoundEngine::new();
    let added: Vec<bool> = files.iter().map(|(name, path)| engine.file_downloaded(name, path.clone())).collect();
    assert_eq!(
        names(&files),
        ["Music/calm1.ogg", "newsound/step/grass1.ogg", "sound3/x.ogg", "stray.ogg", "streaming/13.mus"]
    );
    assert_eq!(added, [true, true, false, false, true]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_download_of_the_wrong_length_is_dropped() {
    let dir = temp_dir("length");
    let mut store = Store::new(&[
        ("newsound/a/short1.ogg", b"12345"),
        ("newsound/a/long1.ogg", b"12"),
        ("newsound/a/ok1.ogg", b"ok"),
    ]);
    // The index promises 6 bytes for the short one, and 1 for the long one.
    store.index = Some(index_json(&[
        ("newsound/a/short1.ogg", hash(0), 6),
        ("newsound/a/long1.ogg", hash(1), 1),
        ("newsound/a/ok1.ogg", hash(2), 2),
        ("newsound/a/gone1.ogg", hash(9), 3),
    ]));
    let files = BackgroundDownloader::start_with(&dir, store).unwrap().wait();
    assert_eq!(names(&files), ["newsound/a/ok1.ogg"]);
    assert!(!dir.join("newsound/a/short1.ogg").exists());
    assert!(!dir.join("newsound/a/long1.ogg").exists());
    assert!(!dir.join("newsound/a/gone1.ogg").exists());
    assert!(top_files(&dir).is_empty(), "left at the top: {:?}", top_files(&dir));
    let _ = std::fs::remove_dir_all(dir);
}

/// A store whose one file arrives a byte at a time, slowly.
struct SlowStore {
    opened: Arc<Mutex<bool>>,
}

impl Source for SlowStore {
    fn index(&mut self) -> Result<Vec<u8>, DownloadError> {
        Ok(index_json(&[("streaming/13.mus", hash(1), 1_000_000), ("streaming/cat.mus", hash(2), 10)]))
    }

    fn open(&mut self, _entry: &Entry) -> Result<Box<dyn Read + Send>, DownloadError> {
        *self.opened.lock().unwrap() = true;
        struct Trickle;
        impl Read for Trickle {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                std::thread::sleep(Duration::from_millis(5));
                buf[0] = 0;
                Ok(1)
            }
        }
        Ok(Box::new(Trickle))
    }
}

#[test]
fn halt_stops_the_thread_mid_file() {
    let dir = temp_dir("halt");
    let opened = Arc::new(Mutex::new(false));
    let downloader = BackgroundDownloader::start_with(&dir, SlowStore { opened: opened.clone() }).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !*opened.lock().unwrap() {
        assert!(Instant::now() < deadline, "the download never started");
        std::thread::sleep(Duration::from_millis(5));
    }
    let halted = Instant::now();
    downloader.halt();
    assert!(downloader.wait().is_empty());
    assert!(halted.elapsed() < Duration::from_secs(2));
    assert!(!dir.join("streaming/13.mus").exists());
    assert!(!dir.join("streaming/cat.mus").exists(), "nothing more is fetched after a halt");
    assert!(top_files(&dir).is_empty(), "left at the top: {:?}", top_files(&dir));
    let _ = std::fs::remove_dir_all(dir);
}

/// The shipped sound folder.
fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/sounds")
}

/// Downloads every sound the game plays from Mojang's asset store into an empty folder, and checks that each is the
/// file in `assets/sounds`, byte for byte, and that the store lists nothing the folder lacks. It needs the network:
/// `cargo test -p pc-audio --test download -- --ignored`.
#[test]
#[ignore = "downloads about 43 MB from Mojang's asset store"]
fn mojang_serves_the_shipped_sounds() {
    let dir = temp_dir("mojang");
    let downloader = BackgroundDownloader::start(&dir).unwrap();
    let files = downloader.wait();
    let shipped_files = sound_folder::list(&shipped());
    assert_eq!(
        files.len(),
        shipped_files.len(),
        "the store lists {} sounds; assets/sounds holds {}",
        files.len(),
        shipped_files.len()
    );
    for (name, path) in &files {
        let ours =
            std::fs::read(shipped().join(name)).unwrap_or_else(|e| panic!("{name} is not in assets/sounds: {e}"));
        assert!(std::fs::read(path).unwrap() == ours, "{name} differs from assets/sounds");
    }
    // A second start finds them all and fetches nothing.
    let started = Instant::now();
    let again = BackgroundDownloader::start(&dir).unwrap().wait();
    assert_eq!(again, files);
    eprintln!("{} sounds checked; the second start took {:?}", files.len(), started.elapsed());
    let _ = std::fs::remove_dir_all(dir);
}
