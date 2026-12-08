//! The Java PrimeCraft's textures, read where they lie, so that pictures from this port can be compared pixel for
//! pixel with the Java game's. **Temporary**: it stays until the user has compared the port's pictures with the Java
//! game themselves and says to remove it.
//!
//! `PRIMECRAFT_REFERENCE_TEXTURES` names the Java project's folder (`D:/Downoloads/MinecraftMod`). A texture is then
//! found where the Java game finds it on its class path:
//! - `minecraft/bin/<name>.png` holds PrimeCraft's split textures and its font page;
//! - then `minecraft/jars/deobfuscated.jar` holds b1.7.3's own: mobs, armour, the font, the environment, the GUI.
//!
//! Nothing is copied: files are read in place and the jar's entries are read from memory. These textures never go
//! into this repository, its tests or its builds.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The variable that switches reference textures on.
pub const ENV: &str = "PRIMECRAFT_REFERENCE_TEXTURES";

/// The Java PrimeCraft's textures (see the module documentation).
pub struct ReferenceTextures {
    root: PathBuf,
    bin: PathBuf,
    jar: Option<Jar>,
}

impl std::fmt::Debug for ReferenceTextures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReferenceTextures")
            .field("root", &self.root)
            .field("jar_entries", &self.jar.as_ref().map(|j| j.entries.len()))
            .finish()
    }
}

impl ReferenceTextures {
    /// The textures of the Java project in `root`, or `None` if `root` is not one (no `minecraft/bin`).
    pub fn open(root: &Path) -> Option<Self> {
        let bin = root.join("minecraft/bin");
        if !bin.is_dir() {
            return None;
        }
        let jar_path = root.join("minecraft/jars/deobfuscated.jar");
        let jar = std::fs::read(&jar_path).ok().and_then(Jar::parse);
        if jar.is_none() {
            tracing::warn!("cannot read {}; b1.7.3's own textures will be placeholders", jar_path.display());
        }
        Some(Self { root: root.to_owned(), bin, jar })
    }

    /// Reference textures if `PRIMECRAFT_REFERENCE_TEXTURES` is set and names a Java PrimeCraft folder.
    pub fn from_env() -> Option<Self> {
        let root = PathBuf::from(std::env::var_os(ENV)?);
        match Self::open(&root) {
            Some(textures) => {
                tracing::info!(
                    "drawing with the Java PrimeCraft's textures from {} ({ENV}), for comparing pictures only",
                    root.display()
                );
                Some(textures)
            }
            None => {
                tracing::warn!("{ENV} is set, but {} has no minecraft/bin; using placeholders", root.display());
                None
            }
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The PNG bytes of the texture `name` (a resource path without the leading `/` and `.png`), if the Java game
    /// has it.
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        if name.split('/').any(|part| part.is_empty() || part == "..") {
            return None;
        }
        let file = format!("{name}.png");
        std::fs::read(self.bin.join(&file)).ok().or_else(|| self.jar.as_ref()?.read(&file))
    }

    /// Another file on the Java game's class path, such as `title/splashes.txt`, if it has it.
    pub fn read_resource(&self, file: &str) -> Option<Vec<u8>> {
        if file.split('/').any(|part| part.is_empty() || part == "..") {
            return None;
        }
        std::fs::read(self.bin.join(file)).ok().or_else(|| self.jar.as_ref()?.read(file))
    }

    /// Whether the Java game has the texture `name`, without reading it.
    pub fn contains(&self, name: &str) -> bool {
        if name.split('/').any(|part| part.is_empty() || part == "..") {
            return false;
        }
        let file = format!("{name}.png");
        self.bin.join(&file).is_file() || self.jar.as_ref().is_some_and(|j| j.entries.contains_key(&file))
    }
}

/// A zip file's entries, enough of the format to read a jar: stored and deflated entries, no zip64.
struct Jar {
    bytes: Vec<u8>,
    entries: HashMap<String, Entry>,
}

#[derive(Clone, Copy)]
struct Entry {
    method: u16,
    compressed: u32,
    size: u32,
    local_header: u32,
}

impl Jar {
    fn parse(bytes: Vec<u8>) -> Option<Self> {
        // The end-of-central-directory record is the last thing in the file, before a comment of up to 64 KiB.
        let last = bytes.len().checked_sub(22)?;
        let eocd = (last.saturating_sub(0xFFFF)..=last).rev().find(|&i| u32_at(&bytes, i) == Some(0x0605_4B50))?;
        let count = u16_at(&bytes, eocd + 10)? as usize;
        let mut at = u32_at(&bytes, eocd + 16)? as usize;
        let mut entries = HashMap::with_capacity(count);
        for _ in 0..count {
            if u32_at(&bytes, at)? != 0x0201_4B50 {
                return None;
            }
            let method = u16_at(&bytes, at + 10)?;
            let compressed = u32_at(&bytes, at + 20)?;
            let size = u32_at(&bytes, at + 24)?;
            let name_len = u16_at(&bytes, at + 28)? as usize;
            let extra_len = u16_at(&bytes, at + 30)? as usize;
            let comment_len = u16_at(&bytes, at + 32)? as usize;
            let local_header = u32_at(&bytes, at + 42)?;
            let name = std::str::from_utf8(bytes.get(at + 46..at + 46 + name_len)?).ok()?.to_owned();
            entries.insert(name, Entry { method, compressed, size, local_header });
            at += 46 + name_len + extra_len + comment_len;
        }
        Some(Self { bytes, entries })
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        let entry = *self.entries.get(name)?;
        let header = entry.local_header as usize;
        if u32_at(&self.bytes, header)? != 0x0403_4B50 {
            return None;
        }
        let start =
            header + 30 + u16_at(&self.bytes, header + 26)? as usize + u16_at(&self.bytes, header + 28)? as usize;
        let data = self.bytes.get(start..start + entry.compressed as usize)?;
        match entry.method {
            0 => Some(data.to_vec()),
            8 => {
                let mut out = Vec::with_capacity(entry.size as usize);
                flate2::read::DeflateDecoder::new(data).read_to_end(&mut out).ok()?;
                Some(out)
            }
            _ => None,
        }
    }
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A zip as Java's jar tool writes one: local headers and data, the central directory, the end record.
    fn zip(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for &(name, data, deflate) in files {
            let stored = if deflate {
                let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                e.write_all(data).unwrap();
                e.finish().unwrap()
            } else {
                data.to_vec()
            };
            let method: u16 = if deflate { 8 } else { 0 };
            let offset = out.len() as u32;
            out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
            out.extend_from_slice(&[20, 0, 0, 0]);
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&[0; 8]); // time, date, crc (not checked)
            out.extend_from_slice(&(stored.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&3u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&[1, 2, 3]); // an extra field, as some writers add
            out.extend_from_slice(&stored);

            central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
            central.extend_from_slice(&[20, 0, 20, 0, 0, 0]);
            central.extend_from_slice(&method.to_le_bytes());
            central.extend_from_slice(&[0; 8]);
            central.extend_from_slice(&(stored.len() as u32).to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&[0; 12]); // extra and comment lengths, disk, attributes
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let cd_offset = out.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&(central.len() as u32).to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(b"note");
        out
    }

    #[test]
    fn reads_stored_and_deflated_entries() {
        let pig = b"not really a pig, but a lot of bytes of one ".repeat(20);
        let jar = Jar::parse(zip(&[("mob/pig.png", &pig, true), ("font/default.png", b"glyphs", false)])).unwrap();
        assert_eq!(jar.read("mob/pig.png").unwrap(), pig);
        assert_eq!(jar.read("font/default.png").unwrap(), b"glyphs");
        assert!(jar.read("mob/cow.png").is_none());
    }

    #[test]
    fn rejects_paths_out_of_the_folder() {
        let dir = std::env::temp_dir().join(format!("pc-reference-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("minecraft/bin/textures/blocks")).unwrap();
        std::fs::write(dir.join("minecraft/bin/textures/blocks/stone.png"), b"stone").unwrap();
        let textures = ReferenceTextures::open(&dir).unwrap();
        assert_eq!(textures.read("textures/blocks/stone").unwrap(), b"stone");
        assert!(textures.read("textures/../textures/blocks/stone").is_none());
        assert!(textures.read("/textures/blocks/stone").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
