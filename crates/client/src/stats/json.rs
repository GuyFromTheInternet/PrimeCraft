//! The JSON reader the stats files are read with: argo 2's `SajParser` and `JdomParser`, as far as the files need
//! (Java: `argo.saj.SajParser`, `argo.jdom.JdomParser` and the node classes). The rest of argo is dropped.
//!
//! It accepts and refuses what argo did, because that decides what happens to a damaged file: a syntax error left
//! Java with an empty set of stats, while any other failure (a missing field, a number that is not an int) left it
//! with none. argo's quirks are kept:
//! - the text must start with `{` or `[` at once: leading white space is a syntax error;
//! - an exponent starts with `E` or `.`, never `e` (`5.1.2` reads as `5.1E2`);
//! - an object's fields are a `HashMap`: a repeated name keeps its last value, and "the first field" is the first
//!   in the map's order ([`first_field`]).
//!
//! One is not: a string left open at the end of the text made argo loop for ever; here it is a syntax error.
//!
//! Strings are Java's: UTF-16 units.

/// A parsed value (argo's `JsonNode`).
#[derive(Clone, Debug, PartialEq)]
pub enum JsonNode {
    /// The fields in the order they were written; [`JsonNode::field`] and [`first_field`] read them as argo's
    /// `HashMap` did.
    Object(Vec<(Vec<u16>, JsonNode)>),
    Array(Vec<JsonNode>),
    String(Vec<u16>),
    /// The number's text, as argo kept it.
    Number(String),
    True,
    False,
    Null,
}

/// Why parsing failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JsonError {
    /// argo's `InvalidSyntaxException`.
    Syntax(String),
    /// Anything else Java threw: here only `"\u"` at the very end, where argo asked for the chars it had not read.
    Other(&'static str),
}

impl JsonNode {
    /// The value of the field `name`: the last one written, as a `HashMap` keeps it.
    pub fn field(&self, name: &str) -> Option<&JsonNode> {
        let JsonNode::Object(fields) = self else { return None };
        let name: Vec<u16> = name.encode_utf16().collect();
        fields.iter().rev().find(|(k, _)| *k == name).map(|(_, v)| v)
    }

    /// `getText()`: a string's or a number's text. argo threw `IllegalStateException` for the others.
    pub fn text(&self) -> Option<String> {
        match self {
            JsonNode::String(s) => Some(String::from_utf16_lossy(s)),
            JsonNode::Number(n) => Some(n.clone()),
            _ => None,
        }
    }
}

/// `JdomParser.parse(json)`.
pub fn parse(json: &[u16]) -> Result<JsonNode, JsonError> {
    let mut r = Reader { text: json, pos: 0, pushed: None };
    let root = match r.read() {
        c if c == '[' as i32 => {
            r.unread(c);
            r.array()?
        }
        c if c == '{' as i32 => {
            r.unread(c);
            r.object()?
        }
        c => return Err(syntax(format!("Expected either [ or {{ but got [{}].", show(c)))),
    };
    let trailing = r.read_non_whitespace();
    if trailing != -1 {
        return Err(syntax(format!("Got unexpected trailing character [{}].", show(trailing))));
    }
    Ok(root)
}

/// The first field of an object as argo's `getFields()` gave it: the first entry of a `HashMap` of the fields, which
/// was copied twice on the way (`new HashMap<>(fields)` in `JsonObject`, and again in `getFields`). Its value is the
/// last one written under that name.
pub fn first_field(fields: &[(Vec<u16>, JsonNode)]) -> Option<(&[u16], &JsonNode)> {
    // The names in the order they were first put, each with its last value.
    let mut names: Vec<(&[u16], &JsonNode)> = Vec::new();
    for (name, value) in fields {
        match names.iter_mut().find(|(n, _)| *n == name.as_slice()) {
            Some(entry) => entry.1 = value,
            None => names.push((name, value)),
        }
    }
    let size = names.len();
    if size == 0 {
        return None;
    }
    // The builder's map: 16 buckets, doubled past three quarters full.
    let mut built = 16usize;
    for put in 1..=size {
        if put > built * 3 / 4 {
            built *= 2;
        }
    }
    // A copy is sized for its entries at once: tableSizeFor(ceil(size / 0.75)) since JDK 19 (JDK-8281631).
    let copied = ((size as f64 / 0.75).ceil() as usize).next_power_of_two();
    let bucket = |name: &[u16], n: usize| {
        let h = name.iter().fold(0i32, |h, &c| h.wrapping_mul(31).wrapping_add(c as i32));
        (h ^ ((h as u32) >> 16) as i32) as usize & (n - 1)
    };
    // Each copy iterates its source in order and keeps that order within a bucket.
    names.sort_by_key(|(name, _)| bucket(name, built));
    names.sort_by_key(|(name, _)| bucket(name, copied));
    names.first().copied()
}

fn syntax(message: String) -> JsonError {
    JsonError::Syntax(message)
}

/// A char as Java's `(char)` cast of `read()` shows it.
fn show(c: i32) -> String {
    char::from_u32(c as u16 as u32).map_or_else(|| format!("\\u{:04x}", c as u16), String::from)
}

/// argo's `PositionTrackingPushbackReader` over a `StringReader`: one char of push-back, and -1 at the end.
struct Reader<'a> {
    text: &'a [u16],
    pos: usize,
    /// The char pushed back. argo pushed back what it had read as a char, so the end (-1) came back as `￿`.
    pushed: Option<u16>,
}

impl Reader<'_> {
    fn read(&mut self) -> i32 {
        if let Some(c) = self.pushed.take() {
            return c as i32;
        }
        match self.text.get(self.pos) {
            Some(&c) => {
                self.pos += 1;
                c as i32
            }
            None => -1,
        }
    }

    /// `unread((char)c)`.
    fn unread(&mut self, c: i32) {
        debug_assert!(self.pushed.is_none(), "argo never pushes back two chars");
        self.pushed = Some(c as u16);
    }

    /// `read(char[n])`: the chars read (the rest of the buffer stays `\0`), and how many: -1 if none were left.
    fn read_chars<const N: usize>(&mut self) -> ([u16; N], i32) {
        let mut buf = [0u16; N];
        let mut n = 0;
        if let Some(c) = self.pushed.take() {
            buf[0] = c;
            n = 1;
        }
        while n < N && self.pos < self.text.len() {
            buf[n] = self.text[self.pos];
            self.pos += 1;
            n += 1;
        }
        (buf, if n == 0 { -1 } else { n as i32 })
    }

    fn read_non_whitespace(&mut self) -> i32 {
        loop {
            let c = self.read();
            if !matches!(c, 9 | 10 | 13 | 32) {
                return c;
            }
        }
    }

    fn array(&mut self) -> Result<JsonNode, JsonError> {
        let first = self.read_non_whitespace();
        if first != '[' as i32 {
            return Err(syntax(format!("Expected object to start with [ but got [{}].", show(first))));
        }
        let mut elements = Vec::new();
        let second = self.read_non_whitespace();
        self.unread(second);
        if second as u16 != b']' as u16 {
            elements.push(self.value()?);
        }
        loop {
            let c = self.read_non_whitespace() as u16;
            match c {
                c if c == b',' as u16 => elements.push(self.value()?),
                c if c == b']' as u16 => return Ok(JsonNode::Array(elements)),
                c => return Err(syntax(format!("Expected either , or ] but got [{}].", show(c as i32)))),
            }
        }
    }

    fn object(&mut self) -> Result<JsonNode, JsonError> {
        let first = self.read_non_whitespace();
        if first != '{' as i32 {
            return Err(syntax(format!("Expected object to start with {{ but got [{}].", show(first))));
        }
        let mut fields = Vec::new();
        let second = self.read_non_whitespace();
        self.unread(second);
        if second as u16 != b'}' as u16 {
            fields.push(self.field()?);
        }
        loop {
            let c = self.read_non_whitespace() as u16;
            match c {
                c if c == b',' as u16 => fields.push(self.field()?),
                c if c == b'}' as u16 => return Ok(JsonNode::Object(fields)),
                c => return Err(syntax(format!("Expected either , or }} but got [{}].", show(c as i32)))),
            }
        }
    }

    /// `aFieldToken`.
    fn field(&mut self) -> Result<(Vec<u16>, JsonNode), JsonError> {
        let c = self.read_non_whitespace();
        if c as u16 != b'"' as u16 {
            return Err(syntax(format!("Expected object identifier to begin with [\"] but got [{}].", show(c))));
        }
        self.unread(c);
        let name = self.string()?;
        let separator = self.read_non_whitespace();
        if separator as u16 != b':' as u16 {
            return Err(syntax(format!(
                "Expected object identifier to be followed by : but got [{}].",
                show(separator)
            )));
        }
        let value = self.value()?;
        Ok((name, value))
    }

    /// `aJsonValue`.
    fn value(&mut self) -> Result<JsonNode, JsonError> {
        let c = self.read_non_whitespace();
        match c as u16 as u8 as char {
            _ if c as u16 > 0x7f => Err(syntax(format!("Invalid character at start of value [{}].", show(c)))),
            '"' => {
                self.unread(c);
                Ok(JsonNode::String(self.string()?))
            }
            '-' | '0'..='9' => {
                self.unread(c);
                Ok(JsonNode::Number(self.number()?))
            }
            '[' => {
                self.unread(c);
                self.array()
            }
            '{' => {
                self.unread(c);
                self.object()
            }
            'f' => self.word("alse").map(|()| JsonNode::False),
            'n' => self.word("ull").map(|()| JsonNode::Null),
            't' => self.word("rue").map(|()| JsonNode::True),
            _ => Err(syntax(format!("Invalid character at start of value [{}].", show(c)))),
        }
    }

    /// The rest of `false`, `null` or `true`, read in one go as argo did.
    fn word(&mut self, rest: &str) -> Result<(), JsonError> {
        let want: Vec<u16> = rest.encode_utf16().collect();
        let ok = match want.len() {
            3 => {
                let (buf, n) = self.read_chars::<3>();
                n == 3 && buf[..] == want[..]
            }
            _ => {
                let (buf, n) = self.read_chars::<4>();
                n == 4 && buf[..] == want[..]
            }
        };
        if ok { Ok(()) } else { Err(syntax(format!("Expected the rest of a constant, [{rest}]."))) }
    }

    /// `numberToken`.
    fn number(&mut self) -> Result<String, JsonError> {
        let mut out = String::new();
        let first = self.read();
        if first as u16 == b'-' as u16 {
            out.push('-');
        } else {
            self.unread(first);
        }
        let first = self.read();
        if first as u16 == b'0' as u16 {
            out.push('0');
        } else {
            self.unread(first);
            let c = self.read() as u16;
            if !(b'1' as u16..=b'9' as u16).contains(&c) {
                return Err(syntax(format!("Expected a digit 1 - 9 but got [{}].", show(c as i32))));
            }
            out.push(c as u8 as char);
            self.digits(&mut out);
        }
        // possibleFractionalComponent
        let c = self.read();
        if c as u16 == b'.' as u16 {
            out.push('.');
            self.digit(&mut out)?;
            self.digits(&mut out);
        } else {
            self.unread(c);
        }
        // possibleExponent: argo took '.' as well as 'E', and never 'e'.
        let c = self.read();
        if c as u16 != b'.' as u16 && c as u16 != b'E' as u16 {
            self.unread(c);
        } else {
            out.push('E');
            let sign = self.read();
            if sign as u16 == b'+' as u16 || sign as u16 == b'-' as u16 {
                out.push(sign as u8 as char);
            } else {
                self.unread(sign);
            }
            self.digit(&mut out)?;
            self.digits(&mut out);
        }
        Ok(out)
    }

    /// `digitToken`: one digit, or a syntax error.
    fn digit(&mut self, out: &mut String) -> Result<(), JsonError> {
        let c = self.read() as u16;
        if !(b'0' as u16..=b'9' as u16).contains(&c) {
            return Err(syntax(format!("Expected a digit 1 - 9 but got [{}].", show(c as i32))));
        }
        out.push(c as u8 as char);
        Ok(())
    }

    /// `digitString`: any digits, then the first other char pushed back.
    fn digits(&mut self, out: &mut String) {
        loop {
            let c = self.read();
            if (b'0' as i32..=b'9' as i32).contains(&c) {
                out.push(c as u8 as char);
            } else {
                self.unread(c);
                return;
            }
        }
    }

    /// `stringToken`.
    fn string(&mut self) -> Result<Vec<u16>, JsonError> {
        let first = self.read();
        if first as u16 != b'"' as u16 {
            return Err(syntax(format!("Expected [\"] but got [{}].", show(first))));
        }
        let mut out = Vec::new();
        loop {
            let c = self.read();
            if c == -1 {
                // argo appended '￿' here for ever.
                return Err(syntax("Got to the end of the text in a string.".to_owned()));
            }
            match c as u16 {
                c if c == b'"' as u16 => return Ok(out),
                c if c == b'\\' as u16 => out.push(self.escaped()?),
                c => out.push(c),
            }
        }
    }

    /// `escapedStringChar`.
    fn escaped(&mut self) -> Result<u16, JsonError> {
        let c = self.read() as u16;
        Ok(match c as u8 as char {
            _ if c > 0x7f => return Err(syntax(format!("Unrecognised escape character [{}].", show(c as i32)))),
            '"' => b'"' as u16,
            '/' => b'/' as u16,
            '\\' => b'\\' as u16,
            'b' => 8,
            'f' => 12,
            'n' => 10,
            'r' => 13,
            't' => 9,
            'u' => {
                let (buf, n) = self.read_chars::<4>();
                if n == -1 {
                    // String.valueOf(chars, 0, -1) threw StringIndexOutOfBoundsException.
                    return Err(JsonError::Other("StringIndexOutOfBoundsException"));
                }
                if n != 4 {
                    return Err(syntax(format!("Expected a 4 digit hexidecimal number but got only [{n}].")));
                }
                // Integer.parseInt(text, 16): a sign may lead. Java also took digits of other scripts.
                let text = String::from_utf16_lossy(&buf);
                match i32::from_str_radix(&text, 16) {
                    Ok(v) => v as u16,
                    Err(_) => return Err(syntax(format!("Unable to parse [{text}] as a hexidecimal number."))),
                }
            }
            _ => return Err(syntax(format!("Unrecognised escape character [{}].", show(c as i32)))),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Result<JsonNode, JsonError> {
        parse(&s.encode_utf16().collect::<Vec<_>>())
    }

    #[test]
    fn reads_what_argo_reads() {
        assert_eq!(p("[]"), Ok(JsonNode::Array(vec![])));
        assert_eq!(p("[5.1.2]"), Ok(JsonNode::Array(vec![JsonNode::Number("5.1E2".into())])));
        assert!(matches!(p(" []"), Err(JsonError::Syntax(_))));
        assert!(matches!(p("[5e1]"), Err(JsonError::Syntax(_))));
        assert!(matches!(p("[05]"), Err(JsonError::Syntax(_))));
        assert!(matches!(p("[\"abc"), Err(JsonError::Syntax(_))));
        assert_eq!(p("[\"\\u"), Err(JsonError::Other("StringIndexOutOfBoundsException")));
        assert!(matches!(p("[1] x"), Err(JsonError::Syntax(_))));
        assert_eq!(p("{\"a\":1,\"a\":2}").unwrap().field("a"), Some(&JsonNode::Number("2".into())));
    }
}
