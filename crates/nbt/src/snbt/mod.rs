//! NBT as text, the harness's `{Key:value,...}` form (Java: `net.minecraft.client.harness.Snbt`).
//!
//! `1b 2s 3 4L 5.0f 6.0d`, `"strings"`, `[lists]` and `[B;1b,2b]` byte arrays. A number without a suffix is an int,
//! a long if it does not fit, or a double when it has a point or an exponent. Anything else bare is a string.
//!
//! Parsing and printing match Snbt.java character for character, error messages included: the parser walks UTF-16
//! units, asks Java's character classes ([`java_chars`]) and parses numbers as Java does (`pc_core::java`). Kept quirks:
//! `true` and `false` ignore case Java's way, so `falſe` is false; `300b` wraps to 44; `NaN` and `Infinity` are
//! strings; a list's elements must share one type.

mod java_chars;

/// Java's number text, which pc-core has (moved there for `options.txt`).
pub use pc_core::java::{double_to_string, float_to_string};

use crate::compound::CompoundTag;
use crate::java_map::compare_keys;
use crate::tag::{ListTag, Tag, TagRef, id};

/// How deep lists and compounds may nest. Java has no limit but its stack; this stops a hostile text from
/// overflowing Rust's (docs/reports/WP01.md).
pub const MAX_DEPTH: usize = 512;

/// What Snbt.java throws.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SnbtError {
    /// `HarnessException`: bad text, or a value that is not what was asked for.
    #[error("{0}")]
    Harness(String),
    /// `NumberFormatException` from a path's list index (`Integer.parseInt`).
    #[error("For input string: \"{0}\"")]
    NumberFormat(String),
}

/// `Snbt.parse(text)`: any tag.
pub fn parse(text: &str) -> Result<Tag, SnbtError> {
    let mut p = Parser::new(text);
    let tag = p.value()?;
    p.skip_space();
    if p.pos != p.s.len() {
        return Err(p.error("unexpected text after the end"));
    }
    Ok(tag)
}

/// `Snbt.parseCompound(text)`: a compound, or an error for any other tag.
pub fn parse_compound(text: &str) -> Result<CompoundTag, SnbtError> {
    match parse(text)? {
        Tag::Compound(c) => Ok(c),
        _ => Err(SnbtError::Harness(format!("Expected {{...}} NBT, got {text}"))),
    }
}

/// `Snbt.write(tag)`: compounds with their keys sorted, numbers with their suffixes, strings quoted.
pub fn write<'a>(tag: impl Into<TagRef<'a>>) -> String {
    let mut out = String::new();
    write_to(tag.into(), &mut out);
    out
}

fn write_to(tag: TagRef<'_>, out: &mut String) {
    match tag {
        TagRef::Compound(c) => {
            let mut children: Vec<(&str, &Tag)> = c.iter().collect();
            children.sort_by(|a, b| compare_keys(a.0, b.0));
            out.push('{');
            for (i, (key, child)) in children.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if is_bare_key(key) {
                    out.push_str(key);
                } else {
                    quote(key, out);
                }
                out.push(':');
                write_to(child.as_ref(), out);
            }
            out.push('}');
        }
        TagRef::List(list) => {
            out.push('[');
            for (i, element) in list.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_to(element, out);
            }
            out.push(']');
        }
        TagRef::ByteArray(data) => {
            out.push_str("[B;");
            for (i, &b) in data.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&(b as i8).to_string());
                out.push('b');
            }
            out.push(']');
        }
        TagRef::Byte(v) => {
            out.push_str(&v.to_string());
            out.push('b');
        }
        TagRef::Short(v) => {
            out.push_str(&v.to_string());
            out.push('s');
        }
        TagRef::Int(v) => out.push_str(&v.to_string()),
        TagRef::Long(v) => {
            out.push_str(&v.to_string());
            out.push('L');
        }
        TagRef::Float(v) => {
            out.push_str(&float_to_string(v));
            out.push('f');
        }
        TagRef::Double(v) => {
            out.push_str(&double_to_string(v));
            out.push('d');
        }
        TagRef::String(s) => quote(s, out),
        // The class name Java prints for a tag it has no form for.
        TagRef::End => out.push_str("<?EndTag>"),
    }
}

/// `BARE_KEY`: `[A-Za-z0-9_.+\-]+`.
fn is_bare_key(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'+' | b'-'))
}

/// `quote`: in double quotes, with `"` and `\` escaped.
fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
}

/// `Snbt.merge(target, patch)`: every tag of `patch` into `target`. Compounds merge recursively; anything else
/// replaces what was there, taking the old value's number type, and a list of numbers takes the old list's element
/// type, so the game reads back the types it expects.
pub fn merge(target: &mut CompoundTag, patch: &CompoundTag) {
    for (name, tag) in patch.iter() {
        let replacement = match (target.get_mut(name), tag) {
            (Some(Tag::Compound(existing)), Tag::Compound(p)) => {
                merge(existing, p);
                continue;
            }
            (Some(existing), _) => coerce(tag, existing),
            (None, _) => tag.clone(),
        };
        target.put(name.to_owned(), replacement);
    }
}

/// `coerce(value, like)`.
fn coerce(value: &Tag, like: &Tag) -> Tag {
    if is_number(value.id()) && is_number(like.id()) && value.id() != like.id() {
        let v = value.as_ref();
        return number(like.id(), number_value(v), to_long(v));
    }
    if let (Tag::List(list), Tag::List(like)) = (value, like) {
        let t = like.element_type();
        if !list.is_empty() && (id::BYTE..=id::DOUBLE).contains(&t) {
            if !is_number(list.element_type()) {
                return value.clone();
            }
            let mut out = ListTag::new();
            for element in list.iter() {
                // Every element becomes type t, so the push cannot fail.
                let _ = out.try_push(number(t, number_value(element), to_long(element)));
            }
            return Tag::List(out);
        }
    }
    value.clone()
}

fn is_number(type_id: u8) -> bool {
    (id::BYTE..=id::DOUBLE).contains(&type_id)
}

/// `toDouble(t)`: a number tag's value as a double.
pub fn to_double(t: TagRef<'_>) -> Result<f64, SnbtError> {
    if is_number(t.id()) { Ok(number_value(t)) } else { Err(SnbtError::Harness(format!("Not a number: {}", write(t)))) }
}

/// `toDouble` for a tag known to be a number.
fn number_value(t: TagRef<'_>) -> f64 {
    match t {
        TagRef::Byte(v) => f64::from(v),
        TagRef::Short(v) => f64::from(v),
        TagRef::Int(v) => f64::from(v),
        TagRef::Long(v) => v as f64,
        TagRef::Float(v) => f64::from(v),
        TagRef::Double(v) => v,
        _ => 0.0,
    }
}

/// `toLong(t)`: a long as itself, anything else through a double, with Java's saturating cast.
fn to_long(t: TagRef<'_>) -> i64 {
    match t {
        TagRef::Long(v) => v,
        _ => number_value(t) as i64,
    }
}

/// `number(type, d, l)`: the integer types narrow `l` as Java's casts do; float and double take `d`.
fn number(type_id: u8, d: f64, l: i64) -> Tag {
    match type_id {
        id::BYTE => Tag::Byte(l as i8),
        id::SHORT => Tag::Short(l as i16),
        id::INT => Tag::Int(l as i32),
        id::LONG => Tag::Long(l),
        id::FLOAT => Tag::Float(d as f32),
        _ => Tag::Double(d),
    }
}

/// `Snbt.path(root, path)`: follows `Items[0].id` or `Pos[1]` from a compound; `None` if a step is missing. A list
/// index that is not a number fails as `Integer.parseInt` does.
pub fn path<'a>(root: &'a CompoundTag, path: &str) -> Result<Option<TagRef<'a>>, SnbtError> {
    let p: Vec<u16> = path.encode_utf16().collect();
    let mut current = Some(TagRef::Compound(root));
    let mut i = 0;
    while i < p.len() {
        let Some(here) = current else { break };
        let c = p[i];
        if c == u16::from(b'.') {
            i += 1;
        } else if c == u16::from(b'[') {
            let end = p[i..].iter().position(|&x| x == u16::from(b']')).map(|o| i + o);
            let (Some(end), TagRef::List(list)) = (end, here) else {
                return Ok(None);
            };
            let text = java_trim(&p[i + 1..end]);
            let index = pc_core::java::parse_int_utf16(text)
                .ok_or_else(|| SnbtError::NumberFormat(String::from_utf16_lossy(text)))?;
            current = usize::try_from(index).ok().and_then(|index| list.get(index));
            i = end + 1;
        } else {
            let mut end = i;
            while end < p.len() && p[end] != u16::from(b'.') && p[end] != u16::from(b'[') {
                end += 1;
            }
            let TagRef::Compound(compound) = here else {
                return Ok(None);
            };
            current = compound.get(&String::from_utf16_lossy(&p[i..end])).map(Tag::as_ref);
            i = end;
        }
    }
    Ok(current)
}

/// `String.trim()`: drops the chars up to U+0020 from both ends.
fn java_trim(s: &[u16]) -> &[u16] {
    let start = s.iter().position(|&c| c > 0x20).unwrap_or(s.len());
    let end = s.iter().rposition(|&c| c > 0x20).map_or(start, |e| e + 1);
    &s[start..end]
}

/// `Snbt.matches(actual, expected)`: whether a tag matches a value written as SNBT. Numbers compare by value within
/// a millionth, whatever their types; a string matches its text with or without quotes; anything else compares
/// written forms, and bad text there is an error.
pub fn matches(actual: Option<TagRef<'_>>, expected: &str) -> Result<bool, SnbtError> {
    let Some(actual) = actual else {
        return Ok(false);
    };
    if is_number(actual.id()) {
        match parse(expected) {
            Ok(want) if is_number(want.id()) => {
                let w = number_value(want.as_ref());
                let a = number_value(actual);
                return Ok((w - a).abs() < 1.0e-6 * java_max(1.0, w.abs()));
            }
            Ok(_) => {}
            Err(SnbtError::Harness(_)) => return Ok(false),
            Err(e) => return Err(e),
        }
    }
    if let TagRef::String(data) = actual {
        let quoted = expected.len() >= 2
            && ((expected.starts_with('"') && expected.ends_with('"'))
                || (expected.starts_with('\'') && expected.ends_with('\'')));
        let s = if quoted { &expected[1..expected.len() - 1] } else { expected };
        return Ok(data == s);
    }
    Ok(write(actual) == write(&parse(expected)?))
}

/// `Math.max(a, b)`: NaN if either is.
fn java_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// `Snbt.Parser`, over the text's UTF-16 units so positions in messages are Java's.
struct Parser<'t> {
    text: &'t str,
    s: Vec<u16>,
    pos: usize,
    depth: usize,
}

const fn unit(c: u8) -> u16 {
    c as u16
}

impl<'t> Parser<'t> {
    fn new(text: &'t str) -> Self {
        Self { text, s: text.encode_utf16().collect(), pos: 0, depth: 0 }
    }

    fn error(&self, problem: &str) -> SnbtError {
        SnbtError::Harness(format!("Bad NBT at character {} ({problem}): {}", self.pos + 1, self.text))
    }

    fn skip_space(&mut self) {
        while self.pos < self.s.len() && is_whitespace(self.s[self.pos]) {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Result<u16, SnbtError> {
        self.skip_space();
        self.s.get(self.pos).copied().ok_or_else(|| self.error("unexpected end"))
    }

    fn expect(&mut self, c: u8) -> Result<(), SnbtError> {
        if self.peek()? != unit(c) {
            return Err(self.error(&format!("expected '{}'", c as char)));
        }
        self.pos += 1;
        Ok(())
    }

    fn value(&mut self) -> Result<Tag, SnbtError> {
        let c = self.peek()?;
        if c == unit(b'{') {
            self.nested(|p| p.compound().map(Tag::Compound))
        } else if c == unit(b'[') {
            self.nested(Parser::list)
        } else if c == unit(b'"') || c == unit(b'\'') {
            Ok(Tag::String(self.quoted()?))
        } else {
            let (start, end) = self.bare();
            self.scalar(start, end)
        }
    }

    fn nested(&mut self, f: impl FnOnce(&mut Self) -> Result<Tag, SnbtError>) -> Result<Tag, SnbtError> {
        if self.depth >= MAX_DEPTH {
            return Err(self.error("nested too deeply"));
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    fn compound(&mut self) -> Result<CompoundTag, SnbtError> {
        self.expect(b'{')?;
        let mut tag = CompoundTag::new();
        if self.peek()? == unit(b'}') {
            self.pos += 1;
            return Ok(tag);
        }
        loop {
            let c = self.peek()?;
            let key = if c == unit(b'"') || c == unit(b'\'') {
                self.quoted()?
            } else {
                let (start, end) = self.bare();
                String::from_utf16_lossy(&self.s[start..end])
            };
            if key.is_empty() {
                return Err(self.error("expected a key"));
            }
            self.expect(b':')?;
            let value = self.value()?;
            tag.put(key, value);
            let next = self.peek()?;
            self.pos += 1;
            if next == unit(b'}') {
                return Ok(tag);
            }
            if next != unit(b',') {
                self.pos -= 1;
                return Err(self.error("expected ',' or '}'"));
            }
        }
    }

    fn list(&mut self) -> Result<Tag, SnbtError> {
        self.expect(b'[')?;
        if self.s[self.pos..].starts_with(&[unit(b'B'), unit(b';')]) {
            self.pos += 2;
            let mut bytes = Vec::new();
            if self.peek()? != unit(b']') {
                loop {
                    let (start, mut end) = self.bare();
                    if end > start && (self.s[end - 1] == unit(b'b') || self.s[end - 1] == unit(b'B')) {
                        end -= 1;
                    }
                    let b = &self.s[start..end];
                    match pc_core::java::parse_int_utf16(b) {
                        Some(v) => bytes.push(v as u8),
                        None => {
                            let msg = format!("bad byte {}", String::from_utf16_lossy(b));
                            return Err(self.error(&msg));
                        }
                    }
                    if self.peek()? == unit(b',') {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
            }
            self.expect(b']')?;
            return Ok(Tag::ByteArray(bytes));
        }

        let mut list = ListTag::new();
        if self.peek()? == unit(b']') {
            self.pos += 1;
            return Ok(Tag::List(list));
        }
        loop {
            let element = self.value()?;
            if list.try_push(element).is_err() {
                return Err(self.error("list elements must all be the same type"));
            }
            let next = self.peek()?;
            self.pos += 1;
            if next == unit(b']') {
                return Ok(Tag::List(list));
            }
            if next != unit(b',') {
                self.pos -= 1;
                return Err(self.error("expected ',' or ']'"));
            }
        }
    }

    /// A string in `"` or `'`; a backslash takes the next char as it is.
    fn quoted(&mut self) -> Result<String, SnbtError> {
        let q = self.s[self.pos];
        self.pos += 1;
        let mut out: Vec<u16> = Vec::new();
        while self.pos < self.s.len() {
            let c = self.s[self.pos];
            self.pos += 1;
            if c == unit(b'\\') && self.pos < self.s.len() {
                out.push(self.s[self.pos]);
                self.pos += 1;
            } else if c == q {
                return Ok(String::from_utf16_lossy(&out));
            } else {
                out.push(c);
            }
        }
        Err(self.error("unterminated string"))
    }

    /// A bare token: letters and digits of any script, and `_-.+`. Its range in `s`.
    fn bare(&mut self) -> (usize, usize) {
        self.skip_space();
        let start = self.pos;
        while self.pos < self.s.len() {
            let c = self.s[self.pos];
            if is_letter_or_digit(c) || c == unit(b'_') || c == unit(b'-') || c == unit(b'.') || c == unit(b'+') {
                self.pos += 1;
            } else {
                break;
            }
        }
        (start, self.pos)
    }

    fn scalar(&self, start: usize, end: usize) -> Result<Tag, SnbtError> {
        let text = &self.s[start..end];
        if text.is_empty() {
            return Err(self.error("expected a value"));
        }
        if equals_ignore_case(text, b"true") {
            return Ok(Tag::Byte(1));
        }
        if equals_ignore_case(text, b"false") {
            return Ok(Tag::Byte(0));
        }
        if is_number_text(text) {
            // The pattern only lets ASCII through.
            let text: String = text.iter().map(|&c| c as u8 as char).collect();
            let suffix = text.as_bytes()[text.len() - 1].to_ascii_lowercase();
            let digits = if suffix.is_ascii_alphabetic() { &text[..text.len() - 1] } else { &text[..] };
            let bad = || self.error(&format!("bad number {text}"));
            return Ok(match suffix {
                b'b' => Tag::Byte(digits.parse::<i64>().map_err(|_| bad())? as i8),
                b's' => Tag::Short(digits.parse::<i64>().map_err(|_| bad())? as i16),
                b'l' => Tag::Long(digits.parse::<i64>().map_err(|_| bad())?),
                b'f' => Tag::Float(digits.parse::<f32>().map_err(|_| bad())?),
                b'd' => Tag::Double(digits.parse::<f64>().map_err(|_| bad())?),
                _ if digits.contains(['.', 'e', 'E']) => Tag::Double(digits.parse::<f64>().map_err(|_| bad())?),
                _ => {
                    let l = digits.parse::<i64>().map_err(|_| bad())?;
                    if l == i64::from(l as i32) { Tag::Int(l as i32) } else { Tag::Long(l) }
                }
            });
        }
        Ok(Tag::String(String::from_utf16_lossy(text)))
    }
}

/// `NUMBER.matcher(text).matches()`: `[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?[bBsSlLfFdD]?`, where `\d` is ASCII.
fn is_number_text(t: &[u16]) -> bool {
    let at = |i: usize| t.get(i).copied().unwrap_or(0);
    let digit = |c: u16| (unit(b'0')..=unit(b'9')).contains(&c);
    let mut i = 0;
    if at(i) == unit(b'-') || at(i) == unit(b'+') {
        i += 1;
    }
    if digit(at(i)) {
        while digit(at(i)) {
            i += 1;
        }
        if at(i) == unit(b'.') {
            i += 1;
        }
        while digit(at(i)) {
            i += 1;
        }
    } else if at(i) == unit(b'.') && digit(at(i + 1)) {
        i += 1;
        while digit(at(i)) {
            i += 1;
        }
    } else {
        return false;
    }
    if at(i) == unit(b'e') || at(i) == unit(b'E') {
        i += 1;
        if at(i) == unit(b'-') || at(i) == unit(b'+') {
            i += 1;
        }
        if !digit(at(i)) {
            return false;
        }
        while digit(at(i)) {
            i += 1;
        }
    }
    if i < t.len() && b"bBsSlLfFdD".iter().any(|&s| unit(s) == t[i]) {
        i += 1;
    }
    i == t.len()
}

/// `text.equalsIgnoreCase(word)` for an ASCII word. Of the chars outside ASCII, only `ſ` (U+017F) equals one of
/// `true` and `false`'s letters this way: it upper-cases to `S` (checked against JDK 25).
fn equals_ignore_case(text: &[u16], word: &[u8]) -> bool {
    text.len() == word.len()
        && text.iter().zip(word).all(|(&c, &w)| {
            (c < 0x80 && (c as u8).eq_ignore_ascii_case(&w)) || (c == 0x017F && w.eq_ignore_ascii_case(&b's'))
        })
}

fn in_ranges(ranges: &[(u16, u16)], c: u16) -> bool {
    let i = ranges.partition_point(|&(_, hi)| hi < c);
    ranges.get(i).is_some_and(|&(lo, _)| lo <= c)
}

/// `Character.isLetterOrDigit(char)`.
fn is_letter_or_digit(c: u16) -> bool {
    in_ranges(java_chars::LETTER_OR_DIGIT, c)
}

/// `Character.isWhitespace(char)`.
fn is_whitespace(c: u16) -> bool {
    in_ranges(java_chars::WHITESPACE, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let t = parse_compound("{b:[1b,2b],a:{x:\"q\\\"\"},'odd key':[B;1,-2b],d:1.5,f:2.0f}").unwrap();
        assert_eq!(write(&t), "{a:{x:\"q\\\"\"},b:[1b,2b],d:1.5d,f:2.0f,\"odd key\":[B;1b,-2b]}");
    }

    #[test]
    fn errors() {
        assert_eq!(
            parse("{a:1 b:2}").unwrap_err().to_string(),
            "Bad NBT at character 6 (expected ',' or '}'): {a:1 b:2}"
        );
        assert!(parse(&"[".repeat(100_000)).is_err());
    }
}
