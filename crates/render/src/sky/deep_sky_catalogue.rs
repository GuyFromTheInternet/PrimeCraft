//! The deep sky: the galaxies, star clusters and nebulae the eye can find, or that have names, where they are among
//! the stars, as big as they are and drawn from photographs of them (Java: `DeepSkyCatalogue`).
//!
//! Three files in `assets/sky/`, made from public sources (credited in `CREDITS.txt`):
//! - `deep_sky.dat`: every object, with its names (Messier's and Caldwell's numbers, NGC and IC, its common name),
//!   kind, place, size, magnitude, and its picture and how bright to draw it. Objects within a bigger one are in its
//!   picture and have none of their own.
//! - `deep_sky_small.png` and `deep_sky_large.png`: the pictures, 64 and 256 pixels across, 32 and 8 to a row, each
//!   object in the middle of its own, north up and east to the left as the sky shows it, its stars taken out and the
//!   sky round it made black. A picture spans [`Thing::tile`] degrees of the sky through its middle (a gnomonic
//!   projection on the plane touching the sky there), and is multiplied by [`Thing::gain`] to be drawn.

use super::star_catalogue::{SkyDataError, read_rgb};
use pc_assets::Assets;

pub const SMALL: usize = 64;
pub const LARGE: usize = 256;
const SMALL_ROW: usize = 32;
const LARGE_ROW: usize = 8;
/// Kinds, as the tool that made the file numbers them.
pub const KINDS: [&str; 8] = [
    "galaxy",
    "globular cluster",
    "open cluster",
    "nebula",
    "planetary nebula",
    "supernova remnant",
    "group of galaxies",
    "star cloud",
];

/// One object of the deep sky.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub id: String,
    pub label: String,
    pub aliases: Vec<String>,
    pub kind: i32,
    /// Right ascension and declination, in degrees.
    pub right_ascension: f32,
    pub declination: f32,
    /// Its length and width, in degrees, and the angle of its length from north through east.
    pub major: f32,
    pub minor: f32,
    pub angle: f32,
    pub magnitude: f32,
    /// 0 for a small picture, 1 for a large one, -1 for none.
    pub sheet: i32,
    pub index: i32,
    pub tile: f32,
    pub gain: f32,
}

#[derive(Clone, Debug, Default)]
pub struct DeepSkyCatalogue {
    pub things: Vec<Thing>,
    /// The pictures, each [`SMALL`] or [`LARGE`] pixels square, one after another, red, green and blue bytes on the
    /// sRGB curve.
    pub small: Vec<u8>,
    pub large: Vec<u8>,
    pub small_count: usize,
    pub large_count: usize,
}

/// Reads big-endian values as Java's `DataInputStream` does.
struct DataInput<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> DataInput<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], SkyDataError> {
        let end = self.at + N;
        let slice = self.bytes.get(self.at..end).ok_or(SkyDataError::Truncated)?;
        self.at = end;
        Ok(slice.try_into().expect("N bytes"))
    }

    fn read_byte(&mut self) -> Result<i8, SkyDataError> {
        Ok(self.take::<1>()?[0] as i8)
    }

    fn read_short(&mut self) -> Result<i16, SkyDataError> {
        Ok(i16::from_be_bytes(self.take()?))
    }

    fn read_int(&mut self) -> Result<i32, SkyDataError> {
        Ok(i32::from_be_bytes(self.take()?))
    }

    fn read_float(&mut self) -> Result<f32, SkyDataError> {
        Ok(f32::from_be_bytes(self.take()?))
    }

    /// `readUTF`: a length, then Java's modified UTF-8.
    fn read_utf(&mut self) -> Result<String, SkyDataError> {
        let length = u16::from_be_bytes(self.take()?) as usize;
        let bytes = self.bytes.get(self.at..self.at + length).ok_or(SkyDataError::Truncated)?;
        self.at += length;
        let mut units = Vec::with_capacity(length);
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i] as u16;
            let (unit, used) = if b < 0x80 {
                (b, 1)
            } else if b & 0xE0 == 0xC0 && i + 1 < bytes.len() {
                ((b & 0x1F) << 6 | (bytes[i + 1] as u16 & 0x3F), 2)
            } else if b & 0xF0 == 0xE0 && i + 2 < bytes.len() {
                ((b & 0x0F) << 12 | (bytes[i + 1] as u16 & 0x3F) << 6 | (bytes[i + 2] as u16 & 0x3F), 3)
            } else {
                return Err(SkyDataError::Format("bad modified UTF-8 in deep_sky.dat".into()));
            };
            units.push(unit);
            i += used;
        }
        Ok(String::from_utf16_lossy(&units))
    }
}

impl DeepSkyCatalogue {
    /// Reads the catalogue, and the pictures too if asked.
    pub fn read(assets: &Assets, pictures: bool) -> Result<Self, SkyDataError> {
        let bytes = assets.read_bytes("sky/deep_sky.dat")?;
        let mut catalogue = Self::parse(&bytes)?;
        if pictures {
            catalogue.small = read_sheet(assets, "sky/deep_sky_small.png", SMALL, SMALL_ROW, catalogue.small_count)?;
            catalogue.large = read_sheet(assets, "sky/deep_sky_large.png", LARGE, LARGE_ROW, catalogue.large_count)?;
        }
        Ok(catalogue)
    }

    /// The catalogue from the bytes of `deep_sky.dat`, without pictures.
    pub fn parse(bytes: &[u8]) -> Result<Self, SkyDataError> {
        let mut input = DataInput::new(bytes);
        if input.read_int()? != 1 {
            return Err(SkyDataError::Format("sky/deep_sky.dat is not version 1".into()));
        }
        let count = input.read_int()?;
        let mut catalogue = Self::default();
        for _ in 0..count {
            let id = input.read_utf()?;
            let label = input.read_utf()?;
            let aliases = input.read_utf()?;
            let thing = Thing {
                id,
                label,
                aliases: if aliases.is_empty() { Vec::new() } else { java_split_commas(&aliases) },
                kind: input.read_byte()? as i32,
                right_ascension: input.read_float()?,
                declination: input.read_float()?,
                major: input.read_float()?,
                minor: input.read_float()?,
                angle: input.read_float()?,
                magnitude: input.read_float()?,
                sheet: input.read_byte()? as i32,
                index: input.read_short()? as i32,
                tile: input.read_float()?,
                gain: input.read_float()?,
            };
            if thing.sheet == 0 {
                catalogue.small_count = catalogue.small_count.max((thing.index + 1) as usize);
            } else if thing.sheet == 1 {
                catalogue.large_count = catalogue.large_count.max((thing.index + 1) as usize);
            }
            catalogue.things.push(thing);
        }
        Ok(catalogue)
    }

    /// Finds an object by any of its names, as written in the catalogue or nearly (case, spaces and leading zeros
    /// aside: "m31", "M 31", "NGC 224", "ngc0224", "Andromeda Galaxy" all find the same); `None` if none.
    pub fn find(&self, name: &str) -> Option<&Thing> {
        let wanted = key(name);
        for t in &self.things {
            if key(&t.id) == wanted || key(&t.label) == wanted {
                return Some(t);
            }
            if t.aliases.iter().any(|alias| key(alias) == wanted) {
                return Some(t);
            }
        }
        // A common name may be given without the number before it in the label.
        self.things.iter().find(|t| key(&t.label).ends_with(&wanted) && wanted.len() >= 4)
    }

    /// The objects of a kind, or all of them (kind -1), brightest first.
    pub fn list(&self, kind: i32) -> Vec<&Thing> {
        let mut out: Vec<&Thing> = self.things.iter().filter(|t| kind < 0 || t.kind == kind).collect();
        out.sort_by(|a, b| java_float_compare(a.magnitude, b.magnitude));
        out
    }
}

/// The name made a key: lower case, letters and digits only, and the zeros that start a number dropped
/// (`"ngc0224"` and `"ngc224"` alike). As the Java's two regular expressions.
fn key(name: &str) -> String {
    let s: Vec<char> = name.to_lowercase().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect();
    // `(?<=[a-z])0+(?=[0-9])`: a run of zeros after a letter goes if a digit follows it; a run that ends the number
    // keeps its last zero, which the lookahead took as that digit.
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c == '0' && i > 0 && s[i - 1].is_ascii_lowercase() {
            let mut end = i;
            while end < s.len() && s[end] == '0' {
                end += 1;
            }
            let followed = end < s.len() && s[end].is_ascii_digit();
            let keep = if followed { 0 } else { 1 };
            for _ in 0..keep {
                out.push('0');
            }
            i = end;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `String.split(",")`: trailing empty strings are dropped.
fn java_split_commas(s: &str) -> Vec<String> {
    let mut parts: Vec<String> = s.split(',').map(str::to_owned).collect();
    while parts.last().is_some_and(String::is_empty) {
        parts.pop();
    }
    parts
}

/// `Float.compare`.
fn java_float_compare(a: f32, b: f32) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    if a < b {
        Ordering::Less
    } else if a > b {
        Ordering::Greater
    } else {
        let bits = |f: f32| if f.is_nan() { 0x7fc0_0000 } else { f.to_bits() as i32 };
        bits(a).cmp(&bits(b))
    }
}

/// The pictures of a sheet, `size` pixels square and `per_row` to a row, as one picture after another.
fn read_sheet(assets: &Assets, path: &str, size: usize, per_row: usize, count: usize) -> Result<Vec<u8>, SkyDataError> {
    let (width, height, rgb) = read_rgb(assets, path)?;
    let rows = count.div_ceil(per_row);
    if width < count.min(per_row) * size || height < rows * size {
        return Err(SkyDataError::Format(format!("{path} is too small for its {count} pictures")));
    }
    let mut out = vec![0; count * size * size * 3];
    for i in 0..count {
        let x0 = i % per_row * size;
        let y0 = i / per_row * size;
        for y in 0..size {
            let from = ((y0 + y) * width + x0) * 3;
            let to = (i * size * size + y * size) * 3;
            out[to..to + size * 3].copy_from_slice(&rgb[from..from + size * 3]);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_drop_case_spaces_and_leading_zeros() {
        assert_eq!(key("NGC 0224"), "ngc224");
        assert_eq!(key("M 31"), "m31");
        assert_eq!(key("ngc00"), "ngc0");
        assert_eq!(key("IC 10"), "ic10");
        assert_eq!(key("Andromeda Galaxy"), "andromedagalaxy");
        assert_eq!(key("m0"), "m0");
        assert_eq!(key("m007b"), "m7b");
    }

    #[test]
    fn split_drops_trailing_empties() {
        assert_eq!(java_split_commas("a,,b,,"), vec!["a", "", "b"]);
    }
}
