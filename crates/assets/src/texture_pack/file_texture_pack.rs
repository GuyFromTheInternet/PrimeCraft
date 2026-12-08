//! A texture pack in a zip in `texturepacks/` (Java: `client.skins.FileTexturePack`).
//!
//! Its description is `pack.txt`'s first two lines, read as Java's `BufferedReader.readLine` read them (a line ends at
//! `\n`, `\r` or `\r\n`) from UTF-8 decoded as Java decodes it, each cut to 34 UTF-16 units. Rust text cannot hold
//! half of a surrogate pair, so a cut through one drops that half; the Java game drew nothing for it either.

use super::ZipFile;
use crate::{RgbaImage, decode_png};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The longest a description line is kept, in UTF-16 units.
const MAX_LINE: usize = 34;

#[derive(Debug)]
pub struct FileTexturePack {
    /// The zip's file name.
    pub name: String,
    pub desc1: Option<String>,
    pub desc2: Option<String>,
    /// `name:length:lastModified`, set by the repository.
    pub id: Option<String>,
    pub icon: Option<RgbaImage>,
    file: PathBuf,
    /// The zip, open while the pack is the selected one.
    zf: Option<Arc<ZipFile>>,
}

impl FileTexturePack {
    pub fn new(file: &Path) -> Self {
        Self {
            name: file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            desc1: None,
            desc2: None,
            id: None,
            icon: None,
            file: file.to_owned(),
            zf: None,
        }
    }

    /// Reads the description and the icon. A zip that cannot be opened keeps neither, as Java's printed its stack
    /// trace and went on; a missing or unreadable `pack.txt` or `pack.png` leaves its part empty.
    pub fn load(&mut self) {
        let zf = match ZipFile::open(&self.file) {
            Ok(zf) => zf,
            Err(e) => {
                tracing::warn!("cannot read texture pack {}: {e}", self.file.display());
                return;
            }
        };
        if let Ok(Some(bytes)) = zf.read("pack.txt") {
            let text = pc_core::java::decode_utf8(&bytes);
            let mut rest = text.as_str();
            self.desc1 = trim(read_line(&mut rest));
            self.desc2 = trim(read_line(&mut rest));
        }
        if let Ok(Some(bytes)) = zf.read("pack.png") {
            self.icon = decode_png("pack.png", &bytes).ok();
        }
    }

    pub fn unload(&mut self) {
        self.deselect();
    }

    pub fn select(&mut self) {
        self.zf = ZipFile::open(&self.file).ok().map(Arc::new);
    }

    pub fn deselect(&mut self) {
        self.zf = None;
    }

    /// The zip's own entry for the resource path `name` (its first character, the `/`, left off), or `None` where the
    /// game's own is read instead: not selected, no such entry, or an entry that cannot be read.
    pub fn get_resource(&self, name: &str) -> Option<Vec<u8>> {
        self.zf.as_ref()?.read(entry_name(name)).ok().flatten()
    }

    pub fn replaces(&self, name: &str) -> bool {
        self.zf.as_ref().is_some_and(|zf| zf.contains(entry_name(name)))
    }

    pub fn files(&self) -> Option<Arc<ZipFile>> {
        self.zf.clone()
    }
}

/// `name.substring(1)`.
fn entry_name(name: &str) -> &str {
    let mut chars = name.chars();
    chars.next();
    chars.as_str()
}

/// `BufferedReader.readLine`: the next line without its end, or `None` at the end of the text.
fn read_line(rest: &mut &str) -> Option<String> {
    if rest.is_empty() {
        return None;
    }
    match rest.find(['\n', '\r']) {
        Some(i) => {
            let line = rest[..i].to_owned();
            let skip = if rest[i..].starts_with("\r\n") { 2 } else { 1 };
            *rest = &rest[i + skip..];
            Some(line)
        }
        None => {
            let line = (*rest).to_owned();
            *rest = "";
            Some(line)
        }
    }
}

/// The first 34 UTF-16 units of a line, without the half of a surrogate pair the cut may leave.
fn trim(line: Option<String>) -> Option<String> {
    let line = line?;
    let units: Vec<u16> = line.encode_utf16().collect();
    if units.len() <= MAX_LINE {
        return Some(line);
    }
    Some(char::decode_utf16(units[..MAX_LINE].iter().copied()).filter_map(Result::ok).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_end_as_buffered_reader_ends_them() {
        let mut rest = "a\r\nb\rc\n\nd";
        let lines: Vec<_> = std::iter::from_fn(|| read_line(&mut rest)).collect();
        assert_eq!(lines, ["a", "b", "c", "", "d"]);
        assert_eq!(read_line(&mut ""), None);
    }

    #[test]
    fn long_lines_are_cut_to_34_units() {
        assert_eq!(trim(Some("x".repeat(40))).unwrap().len(), 34);
        let emoji = format!("{}😀z", "1".repeat(33));
        assert_eq!(trim(Some(emoji)).unwrap(), "1".repeat(33));
        assert_eq!(trim(None), None);
    }
}
