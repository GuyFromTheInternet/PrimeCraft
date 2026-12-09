//! `server.properties`: the dedicated server's settings, read once at the start, with every setting the server asks
//! for and does not find written back at its default (Java: `net.minecraft.server.ServerProperties`, over
//! `java.util.Properties`).
//!
//! The file is a Java properties file, read and written as `Properties.load` and `Properties.store` do: Latin-1, the
//! `key=value`, `key:value` and `key value` forms, `#` and `!` comments, backslash escapes and continued lines. JDK 18
//! and later write the keys in their natural order, as here. The second comment line is the time of writing, which
//! Java wrote with its zone's short name and this writes with the zone's offset.

use std::collections::BTreeMap;
use std::path::PathBuf;

/// See the module docs.
pub struct ServerProperties {
    properties: BTreeMap<String, String>,
    file: PathBuf,
}

impl ServerProperties {
    /// `new ServerProperties(file)`: reads the file, or makes it if it is missing or cannot be read.
    pub fn load(file: PathBuf) -> Self {
        let mut p = ServerProperties { properties: BTreeMap::new(), file };
        if p.file.exists() {
            match std::fs::read(&p.file) {
                Ok(bytes) => p.properties = parse(&bytes).into_iter().collect(),
                Err(e) => {
                    tracing::warn!("Failed to load {}: {e}", p.file.display());
                    p.generate();
                }
            }
        } else {
            tracing::warn!("{} does not exist", p.file.display());
            p.generate();
        }
        p
    }

    /// `generate()`.
    pub fn generate(&mut self) {
        tracing::info!("Generating new properties file");
        self.save();
    }

    /// `save()`. Java answered a failed save by generating the file again, which saved again, without end; this
    /// says so once.
    pub fn save(&mut self) {
        let now = chrono::Local::now().format("%a %b %d %H:%M:%S %:z %Y");
        let text = store(&self.properties, "Minecraft server properties", &now.to_string());
        if let Err(e) = std::fs::write(&self.file, text) {
            tracing::warn!("Failed to save {}: {e}", self.file.display());
        }
    }

    /// `getString(key, default)`: a missing key is set to its default and the file saved.
    pub fn get_string(&mut self, key: &str, default: &str) -> String {
        if !self.properties.contains_key(key) {
            self.properties.insert(key.to_owned(), default.to_owned());
            self.save();
        }
        self.properties.get(key).cloned().unwrap_or_else(|| default.to_owned())
    }

    /// `getInt(key, default)`: a value Java's `Integer.parseInt` refuses is replaced by the default, which is kept
    /// in memory and written with the next save.
    pub fn get_int(&mut self, key: &str, default: i32) -> i32 {
        let text = self.get_string(key, &default.to_string());
        match pc_core::java::parse_int(&text) {
            Some(v) => v,
            None => {
                self.properties.insert(key.to_owned(), default.to_string());
                default
            }
        }
    }

    /// `getBoolean(key, default)`: `Boolean.parseBoolean`, so anything but "true" in any case is false.
    pub fn get_boolean(&mut self, key: &str, default: bool) -> bool {
        self.get_string(key, &default.to_string()).eq_ignore_ascii_case("true")
    }

    /// `setBoolean(key, value)`, saved at once.
    pub fn set_boolean(&mut self, key: &str, value: bool) {
        self.properties.insert(key.to_owned(), value.to_string());
        self.save();
    }
}

/// `Properties.load(InputStream)`: the pairs in the file's order, later ones winning when read into a map.
pub fn parse(bytes: &[u8]) -> Vec<(String, String)> {
    // ISO 8859-1: each byte is the character of that number.
    let chars: Vec<char> = bytes.iter().map(|&b| b as char).collect();
    let mut pairs = Vec::new();
    for line in logical_lines(&chars) {
        let (key, value) = split_pair(&line);
        pairs.push((unescape(key), unescape(value)));
    }
    pairs
}

/// `Properties.LineReader`: the lines with their leading blanks gone, comments and blank lines left out, and a line
/// that ends in an odd number of backslashes joined to the next (whose leading blanks also go).
fn logical_lines(chars: &[char]) -> Vec<Vec<char>> {
    let is_blank = |c: char| c == ' ' || c == '\t' || c == '\x0c';
    let mut lines = Vec::new();
    let mut i = 0;
    let mut line: Vec<char> = Vec::new();
    let mut continuing = false;
    while i < chars.len() {
        // One natural line, from i to its terminator.
        let start = i;
        while i < chars.len() && chars[i] != '\n' && chars[i] != '\r' {
            i += 1;
        }
        let natural = &chars[start..i];
        if i < chars.len() {
            if chars[i] == '\r' && chars.get(i + 1) == Some(&'\n') {
                i += 1;
            }
            i += 1;
        }
        let text: &[char] = {
            let skip = natural.iter().take_while(|&&c| is_blank(c)).count();
            &natural[skip..]
        };
        if !continuing && (text.is_empty() || text[0] == '#' || text[0] == '!') {
            continue;
        }
        let backslashes = text.iter().rev().take_while(|&&c| c == '\\').count();
        if backslashes % 2 == 1 {
            line.extend_from_slice(&text[..text.len() - 1]);
            continuing = true;
            if i >= chars.len() {
                lines.push(std::mem::take(&mut line));
            }
            continue;
        }
        line.extend_from_slice(text);
        lines.push(std::mem::take(&mut line));
        continuing = false;
    }
    lines
}

/// `Properties.load0`: the key ends at the first unescaped `=`, `:` or blank; blanks and one `=` or `:` after it
/// go, and the rest is the value.
fn split_pair(line: &[char]) -> (&[char], &[char]) {
    let is_blank = |c: char| c == ' ' || c == '\t' || c == '\x0c';
    let mut key_len = 0;
    let mut value_start = line.len();
    let mut has_sep = false;
    let mut preceding_backslash = false;
    while key_len < line.len() {
        let c = line[key_len];
        if (c == '=' || c == ':') && !preceding_backslash {
            value_start = key_len + 1;
            has_sep = true;
            break;
        } else if is_blank(c) && !preceding_backslash {
            value_start = key_len + 1;
            break;
        }
        preceding_backslash = c == '\\' && !preceding_backslash;
        key_len += 1;
    }
    while value_start < line.len() {
        let c = line[value_start];
        if !is_blank(c) {
            if !has_sep && (c == '=' || c == ':') {
                has_sep = true;
            } else {
                break;
            }
        }
        value_start += 1;
    }
    (&line[..key_len], &line[value_start.min(line.len())..])
}

/// `Properties.loadConvert`: `\t`, `\n`, `\r`, `\f`, `\uXXXX`, and a backslash before anything else is dropped.
fn unescape(chars: &[char]) -> String {
    let mut units: Vec<u16> = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        if c != '\\' || i >= chars.len() {
            if c != '\\' {
                units.push(c as u16);
            }
            continue;
        }
        let e = chars[i];
        i += 1;
        match e {
            'u' => {
                let mut v: u32 = 0;
                for _ in 0..4 {
                    let digit = chars.get(i).and_then(|d| d.to_digit(16));
                    match digit {
                        Some(d) => v = (v << 4) + d,
                        // Java threw "Malformed \uxxxx encoding"; the value is cut there instead.
                        None => break,
                    }
                    i += 1;
                }
                units.push(v as u16);
            }
            't' => units.push('\t' as u16),
            'r' => units.push('\r' as u16),
            'n' => units.push('\n' as u16),
            'f' => units.push(0x0c),
            other => units.push(other as u16),
        }
    }
    String::from_utf16_lossy(&units)
}

/// `Properties.store(OutputStream, comments)`: the comment, the date, then each pair with Java's escapes, every
/// character outside printable ASCII as `\uXXXX`. Lines end as the platform's do.
pub fn store(properties: &BTreeMap<String, String>, comments: &str, date: &str) -> Vec<u8> {
    let nl = if cfg!(windows) { "\r\n" } else { "\n" };
    let mut out = String::new();
    out.push('#');
    out.push_str(comments);
    out.push_str(nl);
    out.push('#');
    out.push_str(date);
    out.push_str(nl);
    for (key, value) in properties {
        out.push_str(&escape(key, true));
        out.push('=');
        out.push_str(&escape(value, false));
        out.push_str(nl);
    }
    out.into_bytes()
}

/// `Properties.saveConvert(string, escapeSpace, escapeUnicode = true)`.
fn escape(s: &str, escape_space: bool) -> String {
    let mut out = String::new();
    for (x, c) in s.encode_utf16().enumerate() {
        if c > 61 && c < 127 {
            if c == '\\' as u16 {
                out.push_str("\\\\");
            } else {
                out.push(c as u8 as char);
            }
            continue;
        }
        match c {
            0x20 if x == 0 || escape_space => out.push_str("\\ "),
            0x20 => out.push(' '),
            0x09 => out.push_str("\\t"),
            0x0a => out.push_str("\\n"),
            0x0d => out.push_str("\\r"),
            0x0c => out.push_str("\\f"),
            0x3d | 0x3a | 0x23 | 0x21 => {
                out.push('\\');
                out.push(c as u8 as char);
            }
            _ if !(0x20..=0x7e).contains(&c) => out.push_str(&format!("\\u{c:04X}")),
            _ => out.push(c as u8 as char),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_java_reads() {
        let text = b"#Minecraft server properties\r\n#Tue Dec 08 10:00:00 MSK 2026\r\n  level-name = my world\n\
            server-port:25566\nmotd The\\\n    sky\n! comment\nwhite-list=\\u0074rue\nempty\nkey\\=with\\:sep=v\\\\\n";
        let pairs = parse(text);
        let get = |k: &str| pairs.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str());
        assert_eq!(get("level-name"), Some("my world"));
        assert_eq!(get("server-port"), Some("25566"));
        // A continued line loses its leading blanks.
        assert_eq!(get("motd"), Some("Thesky"));
        assert_eq!(get("white-list"), Some("true"));
        assert_eq!(get("empty"), Some(""));
        assert_eq!(get("key=with:sep"), Some("v\\"));
        assert_eq!(pairs.len(), 6);
    }

    #[test]
    fn writes_what_java_writes() {
        let mut map = BTreeMap::new();
        map.insert("server-ip".to_owned(), String::new());
        map.insert("level-name".to_owned(), " my world: #1 é".to_owned());
        map.insert("a key".to_owned(), "x=y".to_owned());
        let text = String::from_utf8(store(&map, "Minecraft server properties", "DATE")).unwrap();
        let nl = if cfg!(windows) { "\r\n" } else { "\n" };
        let expected = [
            "#Minecraft server properties",
            "#DATE",
            "a\\ key=x\\=y",
            "level-name=\\ my world\\: \\#1 \\u00E9",
            "server-ip=",
        ]
        .join(nl)
            + nl;
        assert_eq!(text, expected);
        let back: BTreeMap<String, String> = parse(text.as_bytes()).into_iter().collect();
        assert_eq!(back, map);
    }

    #[test]
    fn asks_and_writes_back_the_defaults() {
        let dir = std::env::temp_dir().join(format!("pc-server-properties-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("server.properties");
        let _ = std::fs::remove_file(&file);
        let mut p = ServerProperties::load(file.clone());
        assert_eq!(p.get_int("view-distance", 10), 10);
        assert!(p.get_boolean("allow-nether", true));
        assert_eq!(p.get_string("level-name", "world"), "world");
        p.set_boolean("white-list", true);
        let mut again = ServerProperties::load(file.clone());
        assert!(again.get_boolean("white-list", false));
        assert_eq!(again.get_string("level-name", "other"), "world");
        std::fs::write(&file, "max-players=lots\n").unwrap();
        let mut bad = ServerProperties::load(file);
        assert_eq!(bad.get_int("max-players", 20), 20);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
