//! Java's modified UTF-8, as `DataInput.readUTF` reads it and `DataOutput.writeUTF` writes it (JDK 25), for tag names
//! and string tags.
//!
//! It differs from UTF-8 in three ways: NUL is two bytes (`C0 80`), a character outside the BMP is its two UTF-16
//! surrogates at three bytes each, and the reader accepts overlong forms that UTF-8 forbids. The writer never makes
//! them, so a string Java wrote reads back and writes again to the same bytes.

use crate::error::{NbtError, Result};

/// `readUTF`'s decoding of `bytes` (the length prefix already read).
///
/// A lone surrogate, which Java keeps in its string, becomes U+FFFD here: a Rust string cannot hold one. Java's writer
/// would have written it back unchanged; this is the one place a round trip can differ (docs/reports/WP01.md).
pub fn decode(bytes: &[u8]) -> Result<String> {
    // Valid UTF-8 without four-byte sequences decodes the same way in both. Java rejects four-byte lead bytes.
    if let Ok(s) = std::str::from_utf8(bytes) {
        if !bytes.iter().any(|&b| b >= 0xF0) {
            return Ok(s.to_owned());
        }
    }
    decode_java(bytes)
}

/// The byte-by-byte decoder, statement for statement as `DataInputStream.readUTF`.
fn decode_java(bytes: &[u8]) -> Result<String> {
    let utflen = bytes.len();
    let mut chars: Vec<u16> = Vec::with_capacity(utflen);
    let mut count = 0;
    while count < utflen {
        let c = bytes[count] as u32;
        match c >> 4 {
            0..=7 => {
                count += 1;
                chars.push(c as u16);
            }
            12 | 13 => {
                count += 2;
                if count > utflen {
                    return Err(NbtError::Utf("malformed input: partial character at end".into()));
                }
                let char2 = bytes[count - 1] as u32;
                if char2 & 0xC0 != 0x80 {
                    return Err(NbtError::Utf(format!("malformed input around byte {count}")));
                }
                chars.push((((c & 0x1F) << 6) | (char2 & 0x3F)) as u16);
            }
            14 => {
                count += 3;
                if count > utflen {
                    return Err(NbtError::Utf("malformed input: partial character at end".into()));
                }
                let char2 = bytes[count - 2] as u32;
                let char3 = bytes[count - 1] as u32;
                if char2 & 0xC0 != 0x80 || char3 & 0xC0 != 0x80 {
                    return Err(NbtError::Utf(format!("malformed input around byte {}", count - 1)));
                }
                chars.push((((c & 0x0F) << 12) | ((char2 & 0x3F) << 6) | (char3 & 0x3F)) as u16);
            }
            _ => return Err(NbtError::Utf(format!("malformed input around byte {count}"))),
        }
    }
    Ok(String::from_utf16_lossy(&chars))
}

/// The number of bytes `writeUTF` writes for `s`, without the two-byte length.
pub fn encoded_len(s: &str) -> usize {
    let mut len = s.len();
    for &b in s.as_bytes() {
        if b == 0 {
            len += 1; // NUL is C0 80
        } else if b >= 0xF0 {
            len += 2; // a four-byte sequence becomes two three-byte surrogates
        }
    }
    len
}

/// `writeUTF(s)`: the length as an unsigned short, then the bytes. Fails as Java does past 65535 bytes.
pub fn encode(s: &str, out: &mut Vec<u8>) -> Result<()> {
    let utflen = encoded_len(s);
    if utflen > 65535 {
        return Err(too_long(s, utflen));
    }
    out.extend_from_slice(&(utflen as u16).to_be_bytes());
    if utflen == s.len() {
        out.extend_from_slice(s.as_bytes());
        return Ok(());
    }
    out.reserve(utflen);
    for c in s.encode_utf16() {
        let c = c as u32;
        if (0x0001..=0x007F).contains(&c) {
            out.push(c as u8);
        } else if c > 0x07FF {
            out.push((0xE0 | ((c >> 12) & 0x0F)) as u8);
            out.push((0x80 | ((c >> 6) & 0x3F)) as u8);
            out.push((0x80 | (c & 0x3F)) as u8);
        } else {
            out.push((0xC0 | ((c >> 6) & 0x1F)) as u8);
            out.push((0x80 | (c & 0x3F)) as u8);
        }
    }
    Ok(())
}

/// `DataOutputStream.tooLongMsg`'s parts: the first and last eight UTF-16 units.
fn too_long(s: &str, utflen: usize) -> NbtError {
    let units: Vec<u16> = s.encode_utf16().collect();
    let head = String::from_utf16_lossy(&units[..8.min(units.len())]);
    let tail = String::from_utf16_lossy(&units[units.len().saturating_sub(8)..]);
    NbtError::StringTooLong { head, tail, len: utflen as u64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc(s: &str) -> Vec<u8> {
        let mut v = Vec::new();
        encode(s, &mut v).unwrap();
        v
    }

    #[test]
    fn nul_and_supplementary() {
        assert_eq!(enc("a\0b"), [0, 4, b'a', 0xC0, 0x80, b'b']);
        // U+1F600 is D83D DE00.
        assert_eq!(enc("\u{1F600}"), [0, 6, 0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80]);
        assert_eq!(decode(&[0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80]).unwrap(), "\u{1F600}");
        assert_eq!(decode(&[b'a', 0xC0, 0x80]).unwrap(), "a\0");
        assert_eq!(enc("\u{44F}\u{20AC}"), [0, 5, 0xD1, 0x8F, 0xE2, 0x82, 0xAC]);
    }

    #[test]
    fn lenient_like_java() {
        // A raw NUL byte and an overlong '/' both decode, as in Java.
        assert_eq!(decode(&[0, 0xC0, 0xAF]).unwrap(), "\0/");
        // A lone surrogate becomes U+FFFD.
        assert_eq!(decode(&[0xED, 0xA0, 0x80]).unwrap(), "\u{FFFD}");
    }

    #[test]
    fn errors_like_java() {
        let msg = |b: &[u8]| decode(b).unwrap_err().to_string();
        assert_eq!(msg(&[b'a', 0xC3]), "malformed input: partial character at end");
        assert_eq!(msg(&[b'a', 0xC3, 0x41]), "malformed input around byte 3");
        assert_eq!(msg(&[0xE2, 0x82, 0x41]), "malformed input around byte 2");
        assert_eq!(msg(&[b'x', 0xF0, 0x9F, 0x98, 0x80]), "malformed input around byte 1");
        assert_eq!(msg(&[0x80]), "malformed input around byte 0");
    }

    #[test]
    fn length_limit() {
        let ok = "a".repeat(65535);
        assert_eq!(enc(&ok).len(), 65537);
        let long = "\u{44F}".repeat(32768);
        let err = encode(&long, &mut Vec::new()).unwrap_err();
        assert_eq!(
            err.to_string(),
            format!("encoded string ({}...{}) too long: 65536 bytes", "я".repeat(8), "я".repeat(8))
        );
    }
}
