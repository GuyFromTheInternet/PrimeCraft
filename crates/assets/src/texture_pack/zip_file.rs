//! A zip file read as `java.util.zip.ZipFile` reads one: the central directory at open, an entry's bytes when they
//! are asked for, from the file kept open. Enough of the format for texture packs: stored and deflated entries,
//! without zip64.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Mutex;

const END_SIG: u32 = 0x0605_4B50;
const CEN_SIG: u32 = 0x0201_4B50;
const LOC_SIG: u32 = 0x0403_4B50;
const END_HDR: usize = 22;
const CEN_HDR: usize = 46;
const LOC_HDR: usize = 30;

/// An open zip file.
pub struct ZipFile {
    file: Mutex<File>,
    entries: HashMap<String, Entry>,
}

impl std::fmt::Debug for ZipFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ZipFile").field("entries", &self.entries.len()).finish()
    }
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    deflated: bool,
    compressed: u64,
    size: u64,
    /// Where its local header is, from the start of the file.
    local_header: u64,
}

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

impl ZipFile {
    /// Opens the zip at `path` and reads its central directory. It fails as Java's `ZipFile` constructor fails: no end
    /// header, a bad central directory, an encrypted entry, a compression other than stored or deflated, or a name that
    /// is not UTF-8.
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        // The end header is within the last 64 KiB (its comment) and 22 bytes.
        let tail_len = len.min(0xFFFF + END_HDR as u64) as usize;
        let mut tail = vec![0; tail_len];
        file.seek(SeekFrom::Start(len - tail_len as u64))?;
        file.read_exact(&mut tail)?;
        let tail_start = len - tail_len as u64;
        let mut found = None;
        for i in (0..tail_len.saturating_sub(END_HDR - 1)).rev() {
            if u32_at(&tail, i) != END_SIG {
                continue;
            }
            let end_pos = tail_start + i as u64;
            let cen_len = u32_at(&tail, i + 12) as u64;
            let cen_off = u32_at(&tail, i + 16) as u64;
            let comment = u16_at(&tail, i + 20) as u64;
            if end_pos + END_HDR as u64 + comment != len {
                // Java accepts an end header whose comment does not reach the end only if the central directory and
                // the first local header are where it says.
                let Some(cen_pos) = end_pos.checked_sub(cen_len) else { continue };
                let Some(loc_pos) = cen_pos.checked_sub(cen_off) else { continue };
                if sig_at(&mut file, cen_pos)? != Some(CEN_SIG) || sig_at(&mut file, loc_pos)? != Some(LOC_SIG) {
                    continue;
                }
            }
            found = Some((end_pos, u16_at(&tail, i + 10) as usize, cen_len, cen_off));
            break;
        }
        let Some((end_pos, total, cen_len, cen_off)) = found else { return Err(invalid("zip END header not found")) };
        if total == 0xFFFF || cen_len == 0xFFFF_FFFF || cen_off == 0xFFFF_FFFF {
            return Err(invalid("zip64 is not read"));
        }
        // Java finds the central directory just before the end header, and takes every offset from where the first
        // local header then is, so a zip with something before it still reads.
        let cen_pos =
            end_pos.checked_sub(cen_len).ok_or_else(|| invalid("invalid END header (bad central directory size)"))?;
        let loc_base =
            cen_pos.checked_sub(cen_off).ok_or_else(|| invalid("invalid END header (bad central directory offset)"))?;
        let mut cen = vec![0; cen_len as usize];
        file.seek(SeekFrom::Start(cen_pos))?;
        file.read_exact(&mut cen)?;
        let mut entries = HashMap::with_capacity(total);
        let mut at = 0;
        for _ in 0..total {
            if at + CEN_HDR > cen.len() || u32_at(&cen, at) != CEN_SIG {
                return Err(invalid("invalid CEN header (bad signature)"));
            }
            let flags = u16_at(&cen, at + 8);
            let method = u16_at(&cen, at + 10);
            if flags & 1 != 0 {
                return Err(invalid("invalid CEN header (encrypted entry)"));
            }
            if method != 0 && method != 8 {
                return Err(invalid("invalid CEN header (bad compression method)"));
            }
            let name_len = u16_at(&cen, at + 28) as usize;
            let extra_len = u16_at(&cen, at + 30) as usize;
            let comment_len = u16_at(&cen, at + 32) as usize;
            let next = at + CEN_HDR + name_len + extra_len + comment_len;
            if next > cen.len() {
                return Err(invalid("invalid CEN header (bad header size)"));
            }
            let name = std::str::from_utf8(&cen[at + CEN_HDR..at + CEN_HDR + name_len])
                .map_err(|_| invalid("invalid CEN header (bad entry name)"))?;
            let entry = Entry {
                deflated: method == 8,
                compressed: u32_at(&cen, at + 20) as u64,
                size: u32_at(&cen, at + 24) as u64,
                local_header: loc_base + u32_at(&cen, at + 42) as u64,
            };
            // Of two entries with one name, Java finds the later.
            entries.insert(name.to_owned(), entry);
            at = next;
        }
        Ok(Self { file: Mutex::new(file), entries })
    }

    /// The name of the entry `name` finds, as `getEntry` finds it: `name` itself, or else the folder `name/`.
    pub fn get_entry(&self, name: &str) -> Option<&str> {
        if let Some((key, _)) = self.entries.get_key_value(name) {
            return Some(key);
        }
        if name.ends_with('/') {
            return None;
        }
        self.entries.get_key_value(&format!("{name}/")).map(|(key, _)| key.as_str())
    }

    /// Whether `getEntry(name)` finds anything.
    pub fn contains(&self, name: &str) -> bool {
        self.get_entry(name).is_some()
    }

    /// The bytes of the entry `getEntry(name)` finds, read as `getInputStream` reads them; `Ok(None)` if there is none.
    pub fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        let Some(found) = self.get_entry(name) else { return Ok(None) };
        let entry = self.entries[found];
        let mut file = self.file.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut header = [0; LOC_HDR];
        file.seek(SeekFrom::Start(entry.local_header))?;
        file.read_exact(&mut header)?;
        if u32_at(&header, 0) != LOC_SIG {
            return Err(invalid("ZipFile invalid LOC header (bad signature)"));
        }
        let data = entry.local_header + LOC_HDR as u64 + u16_at(&header, 26) as u64 + u16_at(&header, 28) as u64;
        file.seek(SeekFrom::Start(data))?;
        let mut raw = vec![0; entry.compressed as usize];
        file.read_exact(&mut raw)?;
        if !entry.deflated {
            return Ok(Some(raw));
        }
        let mut out = Vec::with_capacity(entry.size as usize);
        flate2::read::DeflateDecoder::new(raw.as_slice()).read_to_end(&mut out)?;
        Ok(Some(out))
    }
}

fn sig_at(file: &mut File, pos: u64) -> io::Result<Option<u32>> {
    let mut sig = [0; 4];
    file.seek(SeekFrom::Start(pos))?;
    match file.read_exact(&mut sig) {
        Ok(()) => Ok(Some(u32::from_le_bytes(sig))),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(e),
    }
}
