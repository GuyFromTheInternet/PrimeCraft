//! One Alpha-format chunk file found while converting a world (Java: `world.level.storage.OldChunkFile`).

use std::cmp::Ordering;
use std::path::PathBuf;

/// `OldChunkFile`: a `c.<x>.<z>.dat` file and the chunk position its name gives, in base 36.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldChunkFile {
    pub file: PathBuf,
    pub x: i32,
    pub z: i32,
}

/// `ChunkNameFilter.PATTERN`, `c\.(-?[0-9a-z]+)\.(-?[0-9a-z]+)\.dat`: the two numbers, if the name matches.
pub fn parse_chunk_name(name: &str) -> Option<(&str, &str)> {
    let middle = name.strip_prefix("c.")?.strip_suffix(".dat")?;
    let (x, z) = middle.split_once('.')?;
    let number = |s: &str| {
        let digits = s.strip_prefix('-').unwrap_or(s);
        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
    };
    (number(x) && number(z)).then_some((x, z))
}

/// `FolderNameFilter.PATTERN`, `[0-9a-z]|([0-9a-z][0-9a-z])`.
pub fn is_chunk_folder_name(name: &str) -> bool {
    (1..=2).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

impl OldChunkFile {
    /// `new OldChunkFile(file)`. A name that does not match gives chunk 0, 0, as in Java. A number too big for an
    /// int, where Java's `parseInt` threw out of the conversion, gives `None`.
    pub fn new(file: PathBuf) -> Option<Self> {
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let (x, z) = match parse_chunk_name(name) {
            Some((x, z)) => (i32::from_str_radix(x, 36).ok()?, i32::from_str_radix(z, 36).ok()?),
            None => (0, 0),
        };
        Some(OldChunkFile { file, x, z })
    }

    /// `compareTo`: by region x, then region z. Java subtracted the two; the region numbers are small enough that
    /// the difference never overflows.
    pub fn compare_to(&self, that: &OldChunkFile) -> Ordering {
        (self.x >> 5).cmp(&(that.x >> 5)).then((self.z >> 5).cmp(&(that.z >> 5)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_as_the_patterns() {
        assert_eq!(parse_chunk_name("c.-1r.a.dat"), Some(("-1r", "a")));
        assert_eq!(parse_chunk_name("c.0.0.dat"), Some(("0", "0")));
        assert_eq!(parse_chunk_name("c..0.dat"), None);
        assert_eq!(parse_chunk_name("c.A.0.dat"), None);
        assert_eq!(parse_chunk_name("c.0.0.dat_old"), None);
        assert_eq!(parse_chunk_name("c.0.0.0.dat"), None);
        assert!(is_chunk_folder_name("1r"));
        assert!(is_chunk_folder_name("0"));
        assert!(!is_chunk_folder_name("DIM-1"));
        assert!(!is_chunk_folder_name("abc"));
        let f = OldChunkFile::new(PathBuf::from("1r/1r/c.-1r.-zz.dat")).unwrap();
        assert_eq!((f.x, f.z), (-63, -1295));
        assert_eq!(OldChunkFile::new(PathBuf::from("c.zzzzzzz.0.dat")), None);
    }

    #[test]
    fn sorts_by_region() {
        let at = |x, z| OldChunkFile { file: PathBuf::new(), x, z };
        assert_eq!(at(31, 100).compare_to(&at(0, 0)), Ordering::Greater);
        assert_eq!(at(-1, 0).compare_to(&at(0, -100)), Ordering::Less);
        assert_eq!(at(3, 5).compare_to(&at(30, 31)), Ordering::Equal);
    }
}
