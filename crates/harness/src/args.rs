//! The arguments of one command line (Java: `Args`).
//!
//! Tokens are separated by spaces. "Quoted strings" keep their spaces, and {...} or [...] (SNBT) stay one token however
//! many spaces they contain. `$name` is replaced by a harness variable anywhere in a token (`$$` is a literal `$`).
//! Coordinates may be written `~` or `~n`, relative to the harness origin.

use crate::harness_exception::{HResult, HarnessException};

/// What a command line reads from the harness as it is parsed: the variables and the origin.
pub trait ArgsContext {
    /// A variable's value, or `None` for one that is not set.
    fn variable(&self, name: &str) -> Option<String>;
    /// The point `~` coordinates are relative to.
    fn origin(&self) -> [i32; 3];
}

/// No variables, the origin at 0 0 0: for tests and for lines parsed outside the harness.
pub struct NoContext;

impl ArgsContext for NoContext {
    fn variable(&self, _name: &str) -> Option<String> {
        None
    }

    fn origin(&self) -> [i32; 3] {
        [0, 0, 0]
    }
}

pub struct Args {
    tokens: Vec<String>,
    literal: Vec<bool>,
    pos: usize,
    usage: String,
    origin: [i32; 3],
}

/// Java's `Character.isWhitespace`: the ASCII spaces and controls it names, and Unicode's separators except the
/// non-breaking ones.
pub fn is_java_whitespace(c: char) -> bool {
    match c {
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{1C}'..='\u{1F}' => true,
        '\u{A0}' | '\u{2007}' | '\u{202F}' => false,
        ' ' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{205F}' | '\u{3000}' => true,
        _ => false,
    }
}

/// Java's `Integer.parseInt`: an optional sign and decimal digits, in range.
pub fn parse_java_int(s: &str) -> Option<i32> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Java's `Long.parseLong`.
pub fn parse_java_long(s: &str) -> Option<i64> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Java's `Double.parseDouble`: surrounding control characters and spaces ignored, an optional `d` or `f` suffix,
/// and `NaN` and `Infinity` spelt as Java spells them.
pub fn parse_java_double(s: &str) -> Option<f64> {
    let t = s.trim_matches(|c: char| c <= ' ');
    let unsigned = t.strip_prefix(['+', '-']).unwrap_or(t);
    match unsigned {
        "NaN" => return Some(f64::NAN),
        "Infinity" => return Some(if t.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY }),
        _ => {}
    }
    let body = t.strip_suffix(['d', 'D', 'f', 'F']).unwrap_or(t);
    let b = body.strip_prefix(['+', '-']).unwrap_or(body);
    // Rust also reads "inf", "nan" and "infinity" in any case; Java does not.
    if b.is_empty() || !b.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-')) {
        return None;
    }
    if !b.bytes().any(|c| c.is_ascii_digit()) {
        return None;
    }
    body.parse().ok()
}

impl Args {
    /// Splits a command line into tokens, substituting variables as it goes.
    pub fn parse(line: &str, context: &dyn ArgsContext) -> HResult<Args> {
        let mut args =
            Args { tokens: Vec::new(), literal: Vec::new(), pos: 0, usage: String::new(), origin: context.origin() };
        let chars: Vec<char> = line.chars().collect();
        let n = chars.len();
        let mut i = 0;
        while i < n {
            let c = chars[i];
            if is_java_whitespace(c) {
                i += 1;
                continue;
            }
            let mut sb = String::new();
            if c == '"' || c == '\'' {
                i += 1;
                while i < n {
                    let d = chars[i];
                    i += 1;
                    if d == '\\' && i < n {
                        sb.push(chars[i]);
                        i += 1;
                    } else if d == c {
                        break;
                    } else {
                        sb.push(d);
                    }
                }
                args.add(sb, true, context)?;
                continue;
            }
            let mut depth = 0i32;
            let mut quote = None;
            while i < n {
                let d = chars[i];
                if let Some(q) = quote {
                    sb.push(d);
                    i += 1;
                    if d == '\\' && i < n {
                        sb.push(chars[i]);
                        i += 1;
                    } else if d == q {
                        quote = None;
                    }
                    continue;
                }
                if d == '"' || d == '\'' {
                    quote = Some(d);
                } else if d == '{' || d == '[' {
                    depth += 1;
                } else if d == '}' || d == ']' {
                    depth -= 1;
                } else if is_java_whitespace(d) && depth <= 0 {
                    break;
                }
                sb.push(d);
                i += 1;
            }
            args.add(sb, false, context)?;
        }
        Ok(args)
    }

    fn add(&mut self, token: String, literal: bool, context: &dyn ArgsContext) -> HResult<()> {
        self.tokens.push(substitute(&token, context)?);
        self.literal.push(literal);
        Ok(())
    }

    pub fn set_usage(&mut self, usage: &str) {
        self.usage = usage.to_string();
    }

    pub fn usage_error(&self, problem: impl AsRef<str>) -> HarnessException {
        let problem = problem.as_ref();
        if self.usage.is_empty() {
            HarnessException(problem.to_string())
        } else {
            HarnessException(format!("{problem}; usage: {}", self.usage))
        }
    }

    pub fn has_next(&self) -> bool {
        self.pos < self.tokens.len()
    }

    pub fn remaining(&self) -> usize {
        self.tokens.len() - self.pos
    }

    pub fn peek(&self) -> Option<&str> {
        self.tokens.get(self.pos).map(String::as_str)
    }

    pub fn next(&mut self, what: &str) -> HResult<String> {
        if !self.has_next() {
            return Err(self.usage_error(format!("missing {what}")));
        }
        self.pos += 1;
        Ok(self.tokens[self.pos - 1].clone())
    }

    pub fn next_or(&mut self, fallback: &str) -> String {
        if self.has_next() {
            self.pos += 1;
            self.tokens[self.pos - 1].clone()
        } else {
            fallback.to_string()
        }
    }

    /// Consumes the next token if it equals `word` (any case).
    pub fn accept(&mut self, word: &str) -> bool {
        if self.has_next() && equals_ignore_case(&self.tokens[self.pos], word) {
            self.pos += 1;
            return true;
        }
        false
    }

    pub fn next_int(&mut self, what: &str) -> HResult<i32> {
        let s = self.next(what)?;
        parse_java_int(&s).ok_or_else(|| self.usage_error(format!("{what} must be a whole number, not '{s}'")))
    }

    pub fn next_double(&mut self, what: &str) -> HResult<f64> {
        let s = self.next(what)?;
        parse_java_double(&s).ok_or_else(|| self.usage_error(format!("{what} must be a number, not '{s}'")))
    }

    pub fn next_float(&mut self, what: &str) -> HResult<f32> {
        Ok(self.next_double(what)? as f32)
    }

    pub fn next_bool(&mut self, what: &str) -> HResult<bool> {
        let s = self.next(what)?;
        self.parse_bool(&s, what)
    }

    pub fn bad(&self, what: &str, value: &str) -> HarnessException {
        self.usage_error(format!("bad {what} '{value}'"))
    }

    pub fn parse_bool(&self, s: &str, what: &str) -> HResult<bool> {
        match s.to_lowercase().as_str() {
            "on" | "true" | "yes" | "1" => Ok(true),
            "off" | "false" | "no" | "0" => Ok(false),
            _ => Err(self.usage_error(format!("{what} must be on or off, not '{s}'"))),
        }
    }

    /// A coordinate along axis 0 (x), 1 (y) or 2 (z); `~` and `~n` are relative to the harness origin.
    pub fn next_coord(&mut self, axis: usize) -> HResult<f64> {
        let name = ["x", "y", "z"][axis];
        let mut s = self.next(name)?;
        let mut base = 0.0;
        if let Some(rest) = s.strip_prefix('~') {
            base = self.origin[axis] as f64;
            s = rest.to_string();
            if s.is_empty() {
                return Ok(base);
            }
        }
        match parse_java_double(&s) {
            Some(v) => Ok(base + v),
            None => Err(self.usage_error(format!("{name} must be a number or ~offset, not '{s}'"))),
        }
    }

    pub fn next_block_coord(&mut self, axis: usize) -> HResult<i32> {
        Ok(self.next_coord(axis)?.floor() as i32)
    }

    pub fn next_block_pos(&mut self) -> HResult<[i32; 3]> {
        Ok([self.next_block_coord(0)?, self.next_block_coord(1)?, self.next_block_coord(2)?])
    }

    pub fn next_pos(&mut self) -> HResult<[f64; 3]> {
        Ok([self.next_coord(0)?, self.next_coord(1)?, self.next_coord(2)?])
    }

    /// Removes a bare word anywhere among the remaining arguments; true if it was there.
    pub fn flag(&mut self, name: &str) -> bool {
        for i in self.pos..self.tokens.len() {
            if !self.literal[i] && equals_ignore_case(&self.tokens[i], name) {
                self.tokens.remove(i);
                self.literal.remove(i);
                return true;
            }
        }
        false
    }

    /// Removes a key=value argument anywhere among the remaining arguments and returns the value, or `None`.
    pub fn option(&mut self, key: &str) -> Option<String> {
        let prefix = format!("{}=", key.to_lowercase());
        for i in self.pos..self.tokens.len() {
            let token = &self.tokens[i];
            if !self.literal[i] && token.to_lowercase().starts_with(&prefix) {
                let token = self.tokens.remove(i);
                self.literal.remove(i);
                let mut value: String = token.chars().skip(prefix.chars().count()).collect();
                let quoted = value.len() >= 2
                    && ((value.starts_with('"') && value.ends_with('"'))
                        || (value.starts_with('\'') && value.ends_with('\'')));
                if quoted {
                    value = value[1..value.len() - 1].to_string();
                }
                return Some(value);
            }
        }
        None
    }

    pub fn option_int(&mut self, key: &str, fallback: i32) -> HResult<i32> {
        match self.option(key) {
            None => Ok(fallback),
            Some(v) => {
                parse_java_int(&v).ok_or_else(|| self.usage_error(format!("{key} must be a whole number, not '{v}'")))
            }
        }
    }

    pub fn option_double(&mut self, key: &str, fallback: f64) -> HResult<f64> {
        match self.option(key) {
            None => Ok(fallback),
            Some(v) => {
                parse_java_double(&v).ok_or_else(|| self.usage_error(format!("{key} must be a number, not '{v}'")))
            }
        }
    }

    /// All remaining arguments joined by single spaces.
    pub fn rest(&mut self) -> String {
        let rest = self.tokens[self.pos..].join(" ");
        self.pos = self.tokens.len();
        rest
    }

    /// Fails if arguments are left over, so typos do not pass silently.
    pub fn end(&self) -> HResult<()> {
        match self.peek() {
            Some(extra) => Err(self.usage_error(format!("unexpected argument '{extra}'"))),
            None => Ok(()),
        }
    }
}

/// Java's `equalsIgnoreCase`.
pub fn equals_ignore_case(a: &str, b: &str) -> bool {
    a.chars().count() == b.chars().count()
        && a.chars()
            .zip(b.chars())
            .all(|(x, y)| x == y || x.to_uppercase().eq(y.to_uppercase()) || x.to_lowercase().eq(y.to_lowercase()))
}

/// `$name` and `$$` in a token, as Java's `\$(\$|[A-Za-z_][A-Za-z0-9_]*)` found them.
fn substitute(token: &str, context: &dyn ArgsContext) -> HResult<String> {
    if !token.contains('$') {
        return Ok(token.to_string());
    }
    let chars: Vec<char> = token.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '$' && i + 1 < chars.len() {
            let d = chars[i + 1];
            if d == '$' {
                out.push('$');
                i += 2;
                continue;
            }
            if d.is_ascii_alphabetic() || d == '_' {
                let mut j = i + 1;
                while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                let name: String = chars[i + 1..j].iter().collect();
                match context.variable(&name) {
                    Some(value) => out.push_str(&value),
                    None => return Err(HarnessException(format!("Unknown variable ${name}"))),
                }
                i = j;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Vars(HashMap<&'static str, &'static str>, [i32; 3]);

    impl ArgsContext for Vars {
        fn variable(&self, name: &str) -> Option<String> {
            self.0.get(name).map(|v| v.to_string())
        }

        fn origin(&self) -> [i32; 3] {
            self.1
        }
    }

    fn vars() -> Vars {
        Vars(HashMap::from([("a", "1 2"), ("last", "17")]), [10, 64, -5])
    }

    fn tokens(line: &str) -> Vec<String> {
        let mut a = Args::parse(line, &vars()).unwrap();
        let mut out = Vec::new();
        while a.has_next() {
            out.push(a.next("t").unwrap());
        }
        out
    }

    #[test]
    fn splits_on_spaces_and_keeps_quotes_and_snbt_whole() {
        assert_eq!(tokens("  setblock  1 2\t3 "), ["setblock", "1", "2", "3"]);
        assert_eq!(tokens(r#"echo "a b" 'c d' "e\"f""#), ["echo", "a b", "c d", "e\"f"]);
        assert_eq!(
            tokens("summon pig {Health:3s, Motion:[0.0d, 1.0d]} x"),
            ["summon", "pig", "{Health:3s, Motion:[0.0d, 1.0d]}", "x"]
        );
        assert_eq!(tokens(r#"data {Text:"a }b"} z"#), ["data", r#"{Text:"a }b"}"#, "z"]);
        assert_eq!(tokens(r#"name="two words" x"#), [r#"name="two words""#, "x"]);
    }

    #[test]
    fn substitutes_variables() {
        assert_eq!(tokens("echo $a x$last$$ $ $1"), ["echo", "1 2", "x17$", "$", "$1"]);
        let e = Args::parse("echo $nope", &vars()).err().unwrap();
        assert_eq!(e.0, "Unknown variable $nope");
    }

    #[test]
    fn coordinates_relative_to_the_origin() {
        let mut a = Args::parse("~ ~1 ~-2.5 3.7 -0.5", &vars()).unwrap();
        assert_eq!(a.next_pos().unwrap(), [10.0, 65.0, -7.5]);
        assert_eq!(a.next_block_coord(0).unwrap(), 3);
        assert_eq!(a.next_block_coord(1).unwrap(), -1);
        let mut a = Args::parse("~x", &vars()).unwrap();
        a.set_usage("tp <x> <y> <z>");
        assert_eq!(a.next_coord(0).err().unwrap().0, "x must be a number or ~offset, not 'x'; usage: tp <x> <y> <z>");
    }

    #[test]
    fn flags_and_options_anywhere_but_not_quoted() {
        let mut a = Args::parse(r#"a SAVE b Count=3 "save" name="x y""#, &NoContext).unwrap();
        assert!(a.flag("save"));
        assert!(!a.flag("save"));
        assert_eq!(a.option_int("count", 1).unwrap(), 3);
        assert_eq!(a.option("name").as_deref(), Some("x y"));
        assert_eq!(a.option("missing"), None);
        assert_eq!(a.rest(), "a b save");
    }

    #[test]
    fn errors_read_as_java_wrote_them() {
        let mut a = Args::parse("wait x", &NoContext).unwrap();
        a.set_usage("wait <ticks>");
        assert_eq!(a.next("command").unwrap(), "wait");
        assert_eq!(a.next_int("ticks").err().unwrap().0, "ticks must be a whole number, not 'x'; usage: wait <ticks>");
        assert_eq!(a.next("more").err().unwrap().0, "missing more; usage: wait <ticks>");
        let a = Args::parse("x y", &NoContext).unwrap();
        assert_eq!(a.end().err().unwrap().0, "unexpected argument 'x'");
        assert_eq!(a.parse_bool("maybe", "fog").err().unwrap().0, "fog must be on or off, not 'maybe'");
        assert!(a.parse_bool("ON", "fog").unwrap());
    }

    #[test]
    fn numbers_parse_as_java_parses_them() {
        assert_eq!(parse_java_double("1.5d"), Some(1.5));
        assert_eq!(parse_java_double(" -2e3 "), Some(-2000.0));
        assert_eq!(parse_java_double("Infinity"), Some(f64::INFINITY));
        assert!(parse_java_double("NaN").unwrap().is_nan());
        assert_eq!(parse_java_double("inf"), None);
        assert_eq!(parse_java_double("nan"), None);
        assert_eq!(parse_java_double("."), None);
        assert_eq!(parse_java_int("+5"), Some(5));
        assert_eq!(parse_java_int("5.0"), None);
        assert_eq!(parse_java_int("2147483648"), None);
        assert_eq!(parse_java_long("-9223372036854775808"), Some(i64::MIN));
    }
}
