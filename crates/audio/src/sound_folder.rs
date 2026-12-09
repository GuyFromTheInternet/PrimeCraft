//! The sound folder, and adding what is in it (Java: `BackgroundDownloader.loadAll` and `Minecraft.fileDownloaded`).
//! The resource download thread that fills it is [`crate::background_downloader`].
//!
//! The folder is laid out as the Java game's `resources` folder: `newsound/` and `sound/` hold effects,
//! `streaming/` records, `music/` and `newmusic/` songs, each file named by its path below that folder
//! (`newsound/step/grass1.ogg` is `step/grass1.ogg`, the sound `step.grass`). Other folders are ignored.
//!
//! The order files are added in decides which number picks which variant, so it is the Java game's: `File.listFiles`
//! on Windows, which lists a folder in NTFS's order (names compared with letters upper-cased), each subfolder taken in
//! turn as it comes. On other systems Java's order was the file system's; here it is Windows' everywhere.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

/// The environment variable that names a sound folder, in place of `assets/sounds`.
pub const ENV: &str = "PRIMECRAFT_SOUNDS";

/// Folders below this deep are not searched, so a link that loops back cannot hang the game.
const MAX_DEPTH: usize = 16;

/// Where the sounds are: `$PRIMECRAFT_SOUNDS` if set, else `sounds/` in the asset folder. `None` if there is no such
/// folder; the game is then silent.
pub fn locate(assets_root: Option<&Path>) -> Option<PathBuf> {
    let dir = target(assets_root)?;
    if dir.is_dir() {
        return Some(dir);
    }
    if std::env::var_os(ENV).is_some() {
        tracing::warn!("{ENV} names {}, which is not a folder; the game will be silent", dir.display());
    }
    None
}

/// The sound folder whether or not it exists yet, as the resource download thread fills it: `$PRIMECRAFT_SOUNDS` if
/// set, else `sounds/` in the asset folder. `None` with neither.
pub fn target(assets_root: Option<&Path>) -> Option<PathBuf> {
    match std::env::var_os(ENV) {
        Some(dir) => Some(PathBuf::from(dir)),
        None => assets_root.map(|root| root.join("sounds")),
    }
}

/// What `fileDownloaded` does with a file, by its first folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    /// `sound/` and `newsound/`: effects.
    Sound,
    /// `streaming/`: records.
    Streaming,
    /// `music/` and `newmusic/`: songs.
    Music,
}

/// Splits `newsound/step/grass1.ogg` into its category and the name below it. `None` for a file at the top (the Java
/// game threw there) or in another folder (it ignored those). The folder name is matched as `equalsIgnoreCase` does.
pub fn category(name: &str) -> Option<(Category, &str)> {
    let (folder, rest) = name.split_once('/')?;
    let category = if java_equals_ignore_case(folder, "sound") || java_equals_ignore_case(folder, "newsound") {
        Category::Sound
    } else if java_equals_ignore_case(folder, "streaming") {
        Category::Streaming
    } else if java_equals_ignore_case(folder, "music") || java_equals_ignore_case(folder, "newmusic") {
        Category::Music
    } else {
        return None;
    };
    Some((category, rest))
}

/// Every file under `dir`, named by its path below it with `/` between folders, in the order the Java game added
/// them. Unreadable folders are skipped.
pub fn list(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    list_into(dir, "", 0, &mut out);
    out
}

fn list_into(dir: &Path, prefix: &str, depth: usize, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<(String, PathBuf)> =
        entries.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect();
    entries.sort_by(|a, b| compare_names(&a.0, &b.0));
    for (name, path) in entries {
        if path.is_dir() {
            if depth < MAX_DEPTH {
                list_into(&path, &format!("{prefix}{name}/"), depth + 1, out);
            }
        } else {
            out.push((format!("{prefix}{name}"), path));
        }
    }
}

/// NTFS's order of names in a folder: UTF-16 units compared after upper-casing each, as Windows lists them.
pub fn compare_names(a: &str, b: &str) -> Ordering {
    a.encode_utf16().map(upcase).cmp(b.encode_utf16().map(upcase))
}

/// One UTF-16 unit upper-cased by Unicode's simple mapping, where that gives one unit; else unchanged.
fn upcase(unit: u16) -> u16 {
    if unit < 0x80 {
        return (unit as u8).to_ascii_uppercase() as u16;
    }
    let Some(c) = char::from_u32(unit as u32) else { return unit };
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(u), None) if (u as u32) < 0x10000 => u as u32 as u16,
        _ => unit,
    }
}

/// `String.equalsIgnoreCase`: the same length in UTF-16 units, and each pair of units equal, or equal upper-cased, or
/// equal upper- then lower-cased.
fn java_equals_ignore_case(a: &str, b: &str) -> bool {
    let (a, b): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
    a.len() == b.len()
        && a.iter().zip(&b).all(|(&x, &y)| {
            if x == y {
                return true;
            }
            let (ux, uy) = (java_upper(x), java_upper(y));
            ux == uy || java_lower(ux) == java_lower(uy)
        })
}

fn java_upper(unit: u16) -> u16 {
    map_unit(unit, |c| c.to_uppercase())
}

fn java_lower(unit: u16) -> u16 {
    map_unit(unit, |c| c.to_lowercase())
}

fn map_unit<I: Iterator<Item = char>>(unit: u16, f: impl Fn(char) -> I) -> u16 {
    let Some(c) = char::from_u32(unit as u32) else { return unit };
    let mut mapped = f(c);
    match (mapped.next(), mapped.next()) {
        (Some(m), None) if (m as u32) < 0x10000 => m as u32 as u16,
        _ => unit,
    }
}
