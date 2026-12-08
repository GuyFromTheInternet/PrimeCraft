//! Java's UTF-8 decoding (`sun.nio.cs.UTF_8`'s decoder, as `InputStreamReader` and `FileReader` use it): each
//! malformed sequence becomes one U+FFFD, and Java decides how many bytes a malformed sequence spans differently from
//! Rust's `String::from_utf8_lossy`. An encoded surrogate (`ED A0 80`) is one replacement in Java and three in Rust.

/// The text of `bytes` as Java reads UTF-8 with malformed input replaced: the same characters and the same U+FFFDs.
/// Java's decoder never makes a lone surrogate, so the result is always a valid `String`.
pub fn decode_utf8(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut sp = 0;
    let sl = bytes.len();
    while sp < sl {
        // The byte as Java's `byte`, signed, for the lead-byte tests the decoder makes.
        let b1 = bytes[sp] as i8 as i32;
        if b1 >= 0 {
            out.push(b1 as u8 as char);
            sp += 1;
        } else if (b1 >> 5) == -2 && (b1 & 0x1e) != 0 {
            if sl - sp < 2 {
                return end_of_input(out);
            }
            let b2 = bytes[sp + 1] as i8 as i32;
            if is_not_continuation(b2) {
                sp += replace(&mut out, 1);
                continue;
            }
            let c = ((b1 << 6) ^ b2) ^ (((0xC0u8 as i8 as i32) << 6) ^ (0x80u8 as i8 as i32));
            out.push(char::from_u32((c & 0xffff) as u32).unwrap_or('\u{fffd}'));
            sp += 2;
        } else if (b1 >> 4) == -2 {
            let remaining = sl - sp;
            if remaining < 3 {
                if remaining > 1 && is_malformed3_2(b1, bytes[sp + 1] as i8 as i32) {
                    sp += replace(&mut out, 1);
                    continue;
                }
                return end_of_input(out);
            }
            let (b2, b3) = (bytes[sp + 1] as i8 as i32, bytes[sp + 2] as i8 as i32);
            if is_malformed3(b1, b2, b3) {
                sp += replace(&mut out, malformed_n(&bytes[sp..], 3));
                continue;
            }
            let c = ((b1 << 12)
                ^ (b2 << 6)
                ^ (b3 ^ (((0xE0u8 as i8 as i32) << 12) ^ ((0x80u8 as i8 as i32) << 6) ^ (0x80u8 as i8 as i32))))
                & 0xffff;
            match char::from_u32(c as u32) {
                Some(ch) => {
                    out.push(ch);
                    sp += 3;
                }
                // A surrogate: one malformed sequence of all three bytes.
                None => sp += replace(&mut out, 3),
            }
        } else if (b1 >> 3) == -2 {
            let remaining = sl - sp;
            if remaining < 4 {
                let b1 = b1 & 0xff;
                if b1 > 0xf4 || remaining > 1 && is_malformed4_2(b1, bytes[sp + 1] as i32) {
                    sp += replace(&mut out, 1);
                    continue;
                }
                if remaining > 2 && is_not_continuation(bytes[sp + 2] as i8 as i32) {
                    sp += replace(&mut out, 2);
                    continue;
                }
                return end_of_input(out);
            }
            let (b2, b3, b4) = (bytes[sp + 1] as i8 as i32, bytes[sp + 2] as i8 as i32, bytes[sp + 3] as i8 as i32);
            let uc = (b1 << 18)
                ^ (b2 << 12)
                ^ (b3 << 6)
                ^ (b4
                    ^ (((0xF0u8 as i8 as i32) << 18)
                        ^ ((0x80u8 as i8 as i32) << 12)
                        ^ ((0x80u8 as i8 as i32) << 6)
                        ^ (0x80u8 as i8 as i32)));
            let supplementary = (0x10000..=0x10FFFF).contains(&uc);
            if is_not_continuation(b2) || is_not_continuation(b3) || is_not_continuation(b4) || !supplementary {
                sp += replace(&mut out, malformed_n(&bytes[sp..], 4));
                continue;
            }
            out.push(char::from_u32(uc as u32).unwrap_or('\u{fffd}'));
            sp += 4;
        } else {
            sp += replace(&mut out, 1);
        }
    }
    out
}

/// The input ends inside a sequence: what is left is one malformed sequence (`CharsetDecoder.decode` at the end of
/// input).
fn end_of_input(mut out: String) -> String {
    out.push('\u{fffd}');
    out
}

fn replace(out: &mut String, length: usize) -> usize {
    out.push('\u{fffd}');
    length
}

fn is_not_continuation(b: i32) -> bool {
    (b & 0xc0) != 0x80
}

fn is_malformed3(b1: i32, b2: i32, b3: i32) -> bool {
    (b1 == 0xE0u8 as i8 as i32 && (b2 & 0xe0) == 0x80) || (b2 & 0xc0) != 0x80 || (b3 & 0xc0) != 0x80
}

fn is_malformed3_2(b1: i32, b2: i32) -> bool {
    (b1 == 0xE0u8 as i8 as i32 && (b2 & 0xe0) == 0x80) || (b2 & 0xc0) != 0x80
}

/// `b1` and `b2` unsigned.
fn is_malformed4_2(b1: i32, b2: i32) -> bool {
    (b1 == 0xf0 && !(0x90..=0xbf).contains(&b2)) || (b1 == 0xf4 && (b2 & 0xf0) != 0x80) || (b2 & 0xc0) != 0x80
}

/// How many bytes a malformed sequence of `nb` bytes at the start of `src` spans (`malformedN`).
fn malformed_n(src: &[u8], nb: usize) -> usize {
    match nb {
        3 => {
            let (b1, b2) = (src[0] as i8 as i32, src[1] as i8 as i32);
            if (b1 == 0xE0u8 as i8 as i32 && (b2 & 0xe0) == 0x80) || is_not_continuation(b2) { 1 } else { 2 }
        }
        4 => {
            let (b1, b2) = (src[0] as i32, src[1] as i32);
            if b1 > 0xf4
                || (b1 == 0xf0 && !(0x90..=0xbf).contains(&b2))
                || (b1 == 0xf4 && (b2 & 0xf0) != 0x80)
                || is_not_continuation(b2)
            {
                1
            } else if is_not_continuation(src[2] as i32) {
                2
            } else {
                3
            }
        }
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::decode_utf8;

    #[test]
    fn valid_text_is_unchanged() {
        for s in ["", "plain", "Текстуры", "€ and 😀", "\u{feff}BOM", "\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}\u{10000}"]
        {
            assert_eq!(decode_utf8(s.as_bytes()), s);
        }
    }

    #[test]
    fn malformed_input_as_java_reads_it() {
        // From a JVM (tools/java-ref/TexturePackRef.java's malformed pack.txt): a lone continuation, a 3-byte sequence
        // cut short, an overlong 2-byte form, an encoded surrogate (one replacement, where Rust gives three), a byte
        // that starts nothing, and a 4-byte sequence the input ends in.
        let bytes = b"a\x80b\xe2\x82c\xc0\xafd\xed\xa0\x80e\xf8f\ng\xf0\x9f\x98";
        assert_eq!(decode_utf8(bytes), "a\u{fffd}b\u{fffd}c\u{fffd}\u{fffd}d\u{fffd}e\u{fffd}f\ng\u{fffd}");
        assert_ne!(decode_utf8(b"\xed\xa0\x80"), String::from_utf8_lossy(b"\xed\xa0\x80"));
        // At the end of input, what is left of a sequence is one replacement.
        assert_eq!(decode_utf8(b"x\xe2\x82"), "x\u{fffd}");
        assert_eq!(decode_utf8(b"x\xc3"), "x\u{fffd}");
        // E0 followed by 80..9F would be overlong: one byte is malformed, then the next.
        assert_eq!(decode_utf8(b"\xe0\x80\x80"), "\u{fffd}\u{fffd}\u{fffd}");
        // F4 90 would be above U+10FFFF; F0 8F would be overlong.
        assert_eq!(decode_utf8(b"\xf4\x90\x80\x80"), "\u{fffd}\u{fffd}\u{fffd}\u{fffd}");
        assert_eq!(decode_utf8(b"\xf0\x9f\x98\x41"), "\u{fffd}A");
    }
}
