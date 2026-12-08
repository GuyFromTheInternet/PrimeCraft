//! Java's `.properties` text, as `Properties.load(Reader)` reads it (Java: `java.util.Properties.load0` and its
//! `LineReader`, JDK 25). The language files are read this way.
//!
//! The reader works on UTF-16 units, as Java's does, so a `\uXXXX` escape may give half of a surrogate pair and the
//! next escape the other half.
//!
//! - A logical line ends at `\n`, `\r` or `\r\n`. A line that ends in an odd number of backslashes goes on to the next
//!   line, whose leading spaces, tabs and form feeds are skipped.
//! - Leading spaces, tabs and form feeds are skipped, and so are blank lines. A line whose first other character is `#`
//!   or `!` is a comment, and a backslash at its end does not continue it.
//! - The key ends at the first `=`, `:`, space, tab or form feed not escaped by a backslash. Spaces after it are
//!   skipped, then one `=` or `:` if the key did not end with one, then spaces again. The rest of the line is the
//!   value.
//! - In keys and values, `\t`, `\r`, `\n` and `\f` are those characters, `\uXXXX` is the character with that code, and a
//!   backslash before any other character stands for that character.
//! - A later line with the same key replaces the earlier one.

use std::collections::HashMap;

/// `IllegalArgumentException("Malformed \\uxxxx encoding.")`, which `Properties.load` throws on a bad `\u` escape.
/// The lines before it have been read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("Malformed \\uxxxx encoding.")]
pub struct MalformedEscape;

/// `Properties.load(reader)` into `into`: each key and value of `text`, in the file's order. A malformed `\u` escape
/// stops the reading there, with what came before it kept, as Java's exception left it.
pub fn load(into: &mut HashMap<String, String>, text: &str) -> Result<(), MalformedEscape> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut reader = LineReader { input: &units, off: 0, line: Vec::new() };
    while let Some(limit) = reader.read_line() {
        let line = &reader.line;
        let mut key_len = 0;
        let mut value_start = limit;
        let mut has_sep = false;
        let mut preceding_backslash = false;
        while key_len < limit {
            let c = line[key_len];
            if (c == u16::from(b'=') || c == u16::from(b':')) && !preceding_backslash {
                value_start = key_len + 1;
                has_sep = true;
                break;
            } else if is_blank(c) && !preceding_backslash {
                value_start = key_len + 1;
                break;
            }
            preceding_backslash = c == u16::from(b'\\') && !preceding_backslash;
            key_len += 1;
        }
        while value_start < limit {
            let c = line[value_start];
            if !is_blank(c) {
                if !has_sep && (c == u16::from(b'=') || c == u16::from(b':')) {
                    has_sep = true;
                } else {
                    break;
                }
            }
            value_start += 1;
        }
        let key = load_convert(&line[..key_len])?;
        let value = load_convert(&line[value_start..limit])?;
        into.insert(key, value);
    }
    Ok(())
}

/// Space, tab or form feed: what separates a key from its value, and what a line may start with.
fn is_blank(c: u16) -> bool {
    c == u16::from(b' ') || c == u16::from(b'\t') || c == 0x0C
}

/// Java's `Properties.LineReader`: reads one logical line at a time into `line`, without its comments, its leading
/// blanks or the backslashes and line breaks that join natural lines.
struct LineReader<'a> {
    input: &'a [u16],
    off: usize,
    line: Vec<u16>,
}

impl LineReader<'_> {
    /// The next logical line's length in `line`, or `None` at the end of the text.
    fn read_line(&mut self) -> Option<usize> {
        const CR: u16 = b'\r' as u16;
        const LF: u16 = b'\n' as u16;
        self.line.clear();
        let mut skip_white_space = true;
        let mut appended_line_begin = false;
        let mut preceding_backslash = false;
        loop {
            let Some(&c) = self.input.get(self.off) else {
                if self.line.is_empty() {
                    return None;
                }
                return Some(if preceding_backslash { self.line.len() - 1 } else { self.line.len() });
            };
            self.off += 1;
            if skip_white_space {
                if is_blank(c) {
                    continue;
                }
                if !appended_line_begin && (c == CR || c == LF) {
                    continue;
                }
                skip_white_space = false;
                appended_line_begin = false;
            }
            if self.line.is_empty() && (c == u16::from(b'#') || c == u16::from(b'!')) {
                // A comment: the rest of the natural line goes, whatever it ends with.
                while let Some(&c) = self.input.get(self.off) {
                    self.off += 1;
                    if c == CR || c == LF {
                        break;
                    }
                }
                skip_white_space = true;
                continue;
            }
            if c != LF && c != CR {
                self.line.push(c);
                preceding_backslash = c == u16::from(b'\\') && !preceding_backslash;
                continue;
            }
            if self.line.is_empty() {
                skip_white_space = true;
                continue;
            }
            if self.off >= self.input.len() {
                return Some(if preceding_backslash { self.line.len() - 1 } else { self.line.len() });
            }
            if !preceding_backslash {
                return Some(self.line.len());
            }
            // The backslash at the end joins the next natural line, whose leading blanks are skipped.
            self.line.pop();
            skip_white_space = true;
            appended_line_begin = true;
            preceding_backslash = false;
            if c == CR && self.input.get(self.off) == Some(&LF) {
                self.off += 1;
            }
        }
    }
}

/// `Properties.loadConvert`: the escapes of a key or a value undone.
fn load_convert(units: &[u16]) -> Result<String, MalformedEscape> {
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let mut off = 0;
    while off < units.len() {
        let c = units[off];
        off += 1;
        if c != u16::from(b'\\') {
            out.push(c);
            continue;
        }
        // The line reader leaves no unescaped backslash at the end, so one more unit is there.
        let c = units[off];
        off += 1;
        if c == u16::from(b'u') {
            if off + 4 > units.len() {
                return Err(MalformedEscape);
            }
            let mut value: u16 = 0;
            for _ in 0..4 {
                // ASCII hex digits only, as Java's switch takes.
                let digit = char::from_u32(u32::from(units[off])).and_then(|d| d.to_digit(16));
                let Some(digit) = digit else { return Err(MalformedEscape) };
                value = (value << 4) + digit as u16;
                off += 1;
            }
            out.push(value);
        } else {
            out.push(match c {
                0x74 => u16::from(b'\t'),
                0x72 => u16::from(b'\r'),
                0x6E => u16::from(b'\n'),
                0x66 => 0x0C,
                other => other,
            });
        }
    }
    Ok(String::from_utf16_lossy(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> HashMap<String, String> {
        let mut map = HashMap::new();
        load(&mut map, text).unwrap();
        map
    }

    #[test]
    fn keys_and_values() {
        let map = read("a=1\r\n  b : 2\n c 3\rd\te\n# x=y\n! z=w\nf=\ng\n=h\n");
        assert_eq!(map["a"], "1");
        assert_eq!(map["b"], "2");
        assert_eq!(map["c"], "3");
        assert_eq!(map["d"], "e");
        assert_eq!(map["f"], "");
        assert_eq!(map["g"], "");
        assert_eq!(map[""], "h");
        assert_eq!(map.len(), 7);
    }

    #[test]
    fn escapes_and_continuations() {
        let map = read("k\\=x=v\\tw\\u0041\\\\\nlong=one \\\n    two\\\r\n three\n#comment \\\nafter=1\nend=x\\");
        assert_eq!(map["k=x"], "v\tw\u{41}\\");
        assert_eq!(map["long"], "one twothree");
        assert_eq!(map["after"], "1");
        assert_eq!(map["end"], "x");
    }

    #[test]
    fn a_later_key_wins_and_a_bad_escape_stops() {
        let mut map = HashMap::new();
        assert_eq!(load(&mut map, "a=1\na=2\nb=\\u12x4\nc=3\n"), Err(MalformedEscape));
        assert_eq!(map["a"], "2");
        assert!(!map.contains_key("b") && !map.contains_key("c"));
    }

    #[test]
    fn surrogate_pairs_from_escapes() {
        assert_eq!(read("s=\\uD83D\\uDE00")["s"], "\u{1F600}");
    }
}
