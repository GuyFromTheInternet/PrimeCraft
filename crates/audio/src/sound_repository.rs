//! `SoundRepository`: sound names and their files, with the random choice among a name's variants (Java:
//! `net.minecraft.client.sound.SoundRepository`).
//!
//! A file's name loses its extension and, for effects and music, its trailing digits: `step/grass1.ogg`,
//! `step/grass2.ogg` and the rest all become variants of `step.grass`. Records keep their digits, so that `13.ogg` is
//! `13`. Variants are kept in the order they were added, and [`SoundRepository::get`] picks one with the repository's
//! own `java.util.Random`, so the same seed and the same files give the same picks as the Java game.

use crate::sound::Sound;
use pc_core::JavaRandom;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Why a file could not be added. The Java game threw `StringIndexOutOfBoundsException` for both, and its loader
/// caught that, printed "Failed to add" and went on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BadSoundName {
    /// The name has no `.` in it.
    #[error("the file name has no extension")]
    NoExtension,
    /// Trimming digits left nothing: `13.ogg` among effects.
    #[error("the name is only digits")]
    OnlyDigits,
}

/// A set of sounds by name.
#[derive(Debug)]
pub struct SoundRepository {
    random: JavaRandom,
    urls: HashMap<String, Vec<Sound>>,
    all: Vec<Sound>,
    /// How many files were added.
    pub count: i32,
    /// Whether trailing digits are taken off names (variants). True except for records.
    pub trim_digits: bool,
}

impl SoundRepository {
    /// An empty repository that picks variants with `random`. The Java game seeded it from the clock.
    pub fn new(random: JavaRandom) -> Self {
        Self { random, urls: HashMap::new(), all: Vec::new(), count: 0, trim_digits: true }
    }

    /// `add`: files `path` under the sound name made from `name` (a path such as `step/grass1.ogg`).
    pub fn add(&mut self, name: &str, path: impl Into<Arc<Path>>) -> Result<Sound, BadSoundName> {
        let key = sound_name(name, self.trim_digits)?;
        let sound = Sound::new(name, path);
        self.urls.entry(key).or_default().push(sound.clone());
        self.all.push(sound.clone());
        self.count += 1;
        Ok(sound)
    }

    /// `get`: one of the name's variants, picked at random; `None` for a name with no files. An unknown name uses no
    /// random number.
    pub fn get(&mut self, name: &str) -> Option<&Sound> {
        let values = self.urls.get(name)?;
        Some(&values[self.random.next_int_bounded(values.len() as i32) as usize])
    }

    /// `any`: any sound at all, picked at random; `None` when there are none. Music uses this.
    pub fn any(&mut self) -> Option<&Sound> {
        if self.all.is_empty() {
            return None;
        }
        Some(&self.all[self.random.next_int_bounded(self.all.len() as i32) as usize])
    }

    /// Whether the repository holds no sounds.
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
}

/// The sound name `add` files a path under: everything before the first `.`, then trailing digits taken off if
/// `trim_digits`, then `/` turned to `.`.
///
/// Quirks kept from b1.7.3: the cut is at the *first* dot, even one in a folder name (`a.b/c1.ogg` is `a`); digits
/// are Java's (`Character.isDigit`, so `٣` and `９` count, `²` does not), tested one UTF-16 unit at a time.
pub fn sound_name(name: &str, trim_digits: bool) -> Result<String, BadSoundName> {
    let dot = name.find('.').ok_or(BadSoundName::NoExtension)?;
    let mut name = &name[..dot];
    if trim_digits {
        loop {
            // Java reads charAt(length - 1) before checking for an empty string, and throws there.
            let last = name.chars().next_back().ok_or(BadSoundName::OnlyDigits)?;
            // A character outside the BMP ends in a low surrogate, which is never a digit.
            if (last as u32) < 0x10000 && is_java_digit(last as u16) {
                name = &name[..name.len() - last.len_utf8()];
            } else {
                break;
            }
        }
    }
    Ok(name.replace('/', "."))
}

/// `Character.isDigit(char)`: Unicode's decimal digits in the BMP, as JDK 25 has them (Unicode 16).
pub fn is_java_digit(c: u16) -> bool {
    // tests/java_parity.rs checks this table against the JVM's, every unit of the BMP.
    const RANGES: [(u16, u16); 37] = [
        (0x30, 0x39),
        (0x660, 0x669),
        (0x6F0, 0x6F9),
        (0x7C0, 0x7C9),
        (0x966, 0x96F),
        (0x9E6, 0x9EF),
        (0xA66, 0xA6F),
        (0xAE6, 0xAEF),
        (0xB66, 0xB6F),
        (0xBE6, 0xBEF),
        (0xC66, 0xC6F),
        (0xCE6, 0xCEF),
        (0xD66, 0xD6F),
        (0xDE6, 0xDEF),
        (0xE50, 0xE59),
        (0xED0, 0xED9),
        (0xF20, 0xF29),
        (0x1040, 0x1049),
        (0x1090, 0x1099),
        (0x17E0, 0x17E9),
        (0x1810, 0x1819),
        (0x1946, 0x194F),
        (0x19D0, 0x19D9),
        (0x1A80, 0x1A89),
        (0x1A90, 0x1A99),
        (0x1B50, 0x1B59),
        (0x1BB0, 0x1BB9),
        (0x1C40, 0x1C49),
        (0x1C50, 0x1C59),
        (0xA620, 0xA629),
        (0xA8D0, 0xA8D9),
        (0xA900, 0xA909),
        (0xA9D0, 0xA9D9),
        (0xA9F0, 0xA9F9),
        (0xAA50, 0xAA59),
        (0xABF0, 0xABF9),
        (0xFF10, 0xFF19),
    ];
    if c < 0x80 {
        return (c as u8).is_ascii_digit();
    }
    RANGES.iter().any(|&(first, last)| c >= first && c <= last)
}
