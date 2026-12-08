//! Java's `String.format(pattern, args)` where every argument is a string, as the language's formatted texts call it
//! (Java: `java.util.Formatter`, JDK 25).
//!
//! Every formatted text in the game passes strings (a number is turned into text first), and every pattern in the
//! language files uses `%s` or `%1$s`. This takes Java's whole specifier syntax,
//! `%[index$][flags][width][.precision]conversion`, and does what Java does with a string argument:
//! - `%s` and `%S` give the text (upper-cased for `S`), cut to the precision and padded to the width, on the left or,
//!   with `-`, on the right; widths and precisions count UTF-16 units;
//! - `%b` and `%B` give "true" (a string is not null), `%h` and `%H` the string's hash in hex;
//! - `%%` gives `%` and `%n` the line separator;
//! - every other conversion, and every flag those conversions do not take, is an error, as Java threw
//!   (`IllegalFormatConversionException` and the like). So is a missing argument.
//!
//! As Java's, it reads and checks the whole pattern before it formats anything, so a bad specifier late in the pattern
//! is reported before a missing argument early in it. Indexes work as Java's: `%2$s` names an argument, `%<s` reuses
//! the last one, and plain `%s` takes the next one, counted apart from the named ones. Arguments left over are ignored.

use pc_core::java::string_hash;

/// Why a pattern could not be formatted: the exception Java threw ([`FormatError::java_name`]).
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FormatError {
    #[error("Conversion = '{0}'")]
    UnknownConversion(String),
    #[error("{0} != java.lang.String")]
    IllegalConversion(char),
    #[error("Conversion = {conversion}, Flags = {flag}")]
    FlagMismatch { conversion: char, flag: char },
    #[error("Flags = '{0}'")]
    IllegalFlags(String),
    #[error("%{0}")]
    MissingWidth(String),
    #[error("{0}")]
    IllegalPrecision(usize),
    #[error("{0}")]
    IllegalWidth(usize),
    #[error("Format specifier '%{0}'")]
    MissingArgument(String),
    #[error("Illegal format argument index = {0}")]
    BadIndex(String),
}

impl FormatError {
    /// The simple name of the exception Java threw.
    pub fn java_name(&self) -> &'static str {
        match self {
            FormatError::UnknownConversion(_) => "UnknownFormatConversionException",
            FormatError::IllegalConversion(_) => "IllegalFormatConversionException",
            FormatError::FlagMismatch { .. } => "FormatFlagsConversionMismatchException",
            FormatError::IllegalFlags(_) => "IllegalFormatFlagsException",
            FormatError::MissingWidth(_) => "MissingFormatWidthException",
            FormatError::IllegalPrecision(_) => "IllegalFormatPrecisionException",
            FormatError::IllegalWidth(_) => "IllegalFormatWidthException",
            FormatError::MissingArgument(_) => "MissingFormatArgumentException",
            FormatError::BadIndex(_) => "IllegalFormatArgumentIndexException",
        }
    }
}

/// One `%` specifier, parsed.
#[derive(Debug, Default)]
struct Spec {
    index: Index,
    flags: String,
    width: Option<usize>,
    precision: Option<usize>,
    /// The conversion, lower case; `t` for every date and time.
    conversion: char,
    upper: bool,
    /// The specifier's text after the `%`, for the messages.
    text: String,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Index {
    /// The next ordinary argument.
    #[default]
    Ordinary,
    /// `%n$`: the n-th argument, counted from 1.
    Explicit(usize),
    /// `%<`: the argument the last specifier used.
    Previous,
}

/// A piece of the pattern: text as it is, or a specifier.
enum Piece {
    Text(String),
    Spec(Spec),
}

/// `String.format(pattern, args)`, with the line separator of the machine (`%n`) as Java's.
pub fn format(pattern: &str, args: &[&str]) -> Result<String, FormatError> {
    format_with_separator(pattern, args, if cfg!(windows) { "\r\n" } else { "\n" })
}

/// [`format`] with a chosen line separator for `%n`.
pub fn format_with_separator(pattern: &str, args: &[&str], line_separator: &str) -> Result<String, FormatError> {
    let pieces = parse_all(pattern)?;
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut ordinary = 0usize;
    let mut last: Option<usize> = None;
    for piece in pieces {
        let spec = match piece {
            Piece::Text(text) => {
                out.push_str(&text);
                continue;
            }
            Piece::Spec(spec) => spec,
        };
        match spec.conversion {
            '%' => justify(&spec, "%", &mut out),
            'n' => out.push_str(line_separator),
            _ => {
                let missing = || FormatError::MissingArgument(spec.text.clone());
                let at = match spec.index {
                    Index::Ordinary => {
                        ordinary += 1;
                        ordinary - 1
                    }
                    Index::Explicit(n) => n - 1,
                    Index::Previous => last.ok_or_else(missing)?,
                };
                last = Some(at);
                let arg = *args.get(at).ok_or_else(missing)?;
                general(&spec, arg, &mut out)?;
            }
        }
    }
    Ok(out)
}

/// `Formatter.parse`: the pattern's pieces, each specifier checked as Java's constructor checked it.
fn parse_all(pattern: &str) -> Result<Vec<Piece>, FormatError> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '%' {
            text.push(chars[i]);
            i += 1;
            continue;
        }
        i += 1;
        let Some(&first) = chars.get(i) else { return Err(FormatError::UnknownConversion("%".into())) };
        let spec = parse(&chars, &mut i).ok_or_else(|| FormatError::UnknownConversion(first.to_string()))?;
        check(&spec)?;
        if !text.is_empty() {
            pieces.push(Piece::Text(std::mem::take(&mut text)));
        }
        pieces.push(Piece::Spec(spec));
    }
    if !text.is_empty() {
        pieces.push(Piece::Text(text));
    }
    Ok(pieces)
}

/// Java's specifier parser: after the `%`, an index (digits and `$`, or `<` among the flags), flags from `-#+ 0,(`,
/// a width, a `.` and a precision, an optional `t`/`T`, and the conversion. `None` where Java threw
/// `UnknownFormatConversionException`.
fn parse(chars: &[char], i: &mut usize) -> Option<Spec> {
    let start = *i;
    let mut spec = Spec::default();
    let digits = |i: &mut usize| {
        let from = *i;
        while chars.get(*i).is_some_and(|c| c.is_ascii_digit()) {
            *i += 1;
        }
        (from != *i).then(|| chars[from..*i].iter().collect::<String>())
    };
    if chars[*i].is_ascii_digit() {
        let at = *i;
        let n = digits(i);
        if chars.get(*i) == Some(&'$') {
            *i += 1;
            spec.index = match n?.parse::<usize>() {
                Ok(n) if n > 0 => Index::Explicit(n),
                // Java threw for an index of 0 or one too large for an int.
                _ => Index::Explicit(0),
            };
        } else {
            // Not an index: read the digits again as flags and a width.
            *i = at;
        }
    }
    while let Some(&c) = chars.get(*i) {
        if !"-#+ 0,(<".contains(c) {
            break;
        }
        if c == '<' {
            spec.index = Index::Previous;
        } else {
            spec.flags.push(c);
        }
        *i += 1;
    }
    if let Some(w) = digits(i) {
        spec.width = Some(w.parse().ok()?);
    }
    if chars.get(*i) == Some(&'.') {
        *i += 1;
        spec.precision = Some(digits(i)?.parse().ok()?);
    }
    if matches!(chars.get(*i), Some('t' | 'T')) {
        // Dates and times, whose own letter follows: never with a string argument.
        spec.upper = chars[*i] == 'T';
        chars.get(*i + 1)?;
        *i += 2;
        spec.conversion = 't';
    } else {
        let c = *chars.get(*i)?;
        if !"bBhHsScCdoxXeEfgGaA%n".contains(c) {
            return None;
        }
        *i += 1;
        spec.upper = c.is_ascii_uppercase();
        spec.conversion = c.to_ascii_lowercase();
    }
    spec.text = chars[start..*i].iter().collect();
    Some(spec)
}

/// The checks Java's `FormatSpecifier` made as it was parsed, before any argument was looked at.
fn check(spec: &Spec) -> Result<(), FormatError> {
    if spec.index == Index::Explicit(0) {
        return Err(FormatError::BadIndex(spec.text.clone()));
    }
    let conversion = if spec.upper { spec.conversion.to_ascii_uppercase() } else { spec.conversion };
    let missing_width = spec.flags.contains('-') && spec.width.is_none();
    match spec.conversion {
        '%' => {
            if let Some(p) = spec.precision {
                return Err(FormatError::IllegalPrecision(p));
            }
            if spec.flags.chars().any(|f| f != '-') {
                return Err(FormatError::IllegalFlags(spec.flags.clone()));
            }
            if missing_width {
                return Err(FormatError::MissingWidth(spec.text.clone()));
            }
        }
        'n' => {
            if let Some(p) = spec.precision {
                return Err(FormatError::IllegalPrecision(p));
            }
            if let Some(w) = spec.width {
                return Err(FormatError::IllegalWidth(w));
            }
            if !spec.flags.is_empty() {
                return Err(FormatError::IllegalFlags(spec.flags.clone()));
            }
        }
        's' | 'b' | 'h' => {
            if spec.conversion != 's' && spec.flags.contains('#') {
                return Err(FormatError::FlagMismatch { conversion, flag: '#' });
            }
            if missing_width {
                return Err(FormatError::MissingWidth(spec.text.clone()));
            }
            if let Some(flag) = spec.flags.chars().find(|f| "+ 0,(".contains(*f)) {
                return Err(FormatError::FlagMismatch { conversion, flag });
            }
        }
        // The numbers', characters' and dates' own checks are left out: with a string argument they all end in
        // `IllegalFormatConversionException` when the argument is reached.
        _ => {}
    }
    Ok(())
}

/// `%s`, `%b` and `%h` of a string, and the error of every other conversion.
fn general(spec: &Spec, arg: &str, out: &mut String) -> Result<(), FormatError> {
    let conversion = if spec.upper { spec.conversion.to_ascii_uppercase() } else { spec.conversion };
    let text = match spec.conversion {
        's' => {
            // `#` needs a `Formattable`, which a string is not.
            if spec.flags.contains('#') {
                return Err(FormatError::FlagMismatch { conversion, flag: '#' });
            }
            arg.to_string()
        }
        'b' => "true".to_string(),
        'h' => format!("{:x}", string_hash(arg) as u32),
        _ => return Err(FormatError::IllegalConversion(conversion)),
    };
    let mut text = match spec.precision {
        Some(p) if p < utf16_len(&text) => {
            let units: Vec<u16> = text.encode_utf16().take(p).collect();
            String::from_utf16_lossy(&units)
        }
        _ => text,
    };
    if spec.upper {
        text = text.to_uppercase();
    }
    justify(spec, &text, out);
    Ok(())
}

/// Pads `text` with spaces to the width, before it or after it with the `-` flag.
fn justify(spec: &Spec, text: &str, out: &mut String) {
    let pad = spec.width.unwrap_or(0).saturating_sub(utf16_len(text));
    let left = spec.flags.contains('-');
    if !left {
        out.extend(std::iter::repeat_n(' ', pad));
    }
    out.push_str(text);
    if left {
        out.extend(std::iter::repeat_n(' ', pad));
    }
}

fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(pattern: &str, args: &[&str]) -> Result<String, &'static str> {
        format_with_separator(pattern, args, "\n").map_err(|e| e.java_name())
    }

    #[test]
    fn strings_and_indexes() {
        assert_eq!(f("%s and %s", &["a", "b"]).unwrap(), "a and b");
        assert_eq!(f("%2$s %1$s %s %<s", &["a", "b"]).unwrap(), "b a a a");
        assert_eq!(f("[%5s|%-5s|%.2s|%S]", &["ab", "cd", "xyz", "ä"]).unwrap(), "[   ab|cd   |xy|Ä]");
        assert_eq!(f("%b %h %% %5% %n", &["x", "hi"]).unwrap(), "true d01 %     % \n");
    }

    #[test]
    fn checks_come_before_arguments() {
        assert_eq!(f("%s %s %-s", &["a"]), Err("MissingFormatWidthException"));
        assert_eq!(f("%s %s %q", &["a"]), Err("UnknownFormatConversionException"));
        assert_eq!(f("%s %s", &["a"]), Err("MissingFormatArgumentException"));
    }
}
