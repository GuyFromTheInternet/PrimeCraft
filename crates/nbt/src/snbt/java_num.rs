//! Java's number text, as the harness's SNBT uses it: `Float.toString`, `Double.toString` and `Integer.parseInt`
//! (Java: `jdk.internal.math.FloatToDecimal`, `DoubleToDecimal`, `java.lang.Integer`, JDK 25).
//!
//! Since JDK 19, `toString` picks the shortest decimal that rounds back to the value, the closest of those if there are
//! several. Rust's `{:e}` picks the same digits, with one exception the Java spec makes on purpose: when one digit is
//! enough, Java also weighs the two-digit decimals and takes the closest. That only matters for the smallest
//! subnormals (`Double.MIN_VALUE` is "4.9E-324", where Rust says 5e-324); [`closest_short`] redoes the choice for them
//! with exact arithmetic. Then [`java_chars`] lays the digits out as Java's `toChars` does.

use super::java_chars::DIGITS;
use std::cmp::Ordering;

/// `Float.toString(v)`.
pub fn float_to_string(v: f32) -> String {
    if let Some(s) = special(v.is_nan(), v.is_infinite(), v == 0.0, v.is_sign_negative()) {
        return s.into();
    }
    let a = v.abs();
    let bits = a.to_bits();
    let (m, q) = if bits < 0x0080_0000 {
        (u64::from(bits), -149)
    } else {
        (u64::from(bits & 0x007F_FFFF | 0x0080_0000), (bits >> 23) as i32 - 150)
    };
    let (digits, exp) = java_digits(
        &format!("{a:e}"),
        m,
        q,
        (bits < 0x0080_0000).then_some(149),
        |prec| format!("{a:.prec$}"),
        |s| s.parse::<f32>().is_ok_and(|p| p == a),
    );
    java_chars(v < 0.0, &digits, exp)
}

/// `Double.toString(v)`.
pub fn double_to_string(v: f64) -> String {
    if let Some(s) = special(v.is_nan(), v.is_infinite(), v == 0.0, v.is_sign_negative()) {
        return s.into();
    }
    let a = v.abs();
    let bits = a.to_bits();
    let subnormal = bits < 0x0010_0000_0000_0000;
    let (m, q) = if subnormal {
        (bits, -1074)
    } else {
        (bits & 0x000F_FFFF_FFFF_FFFF | 0x0010_0000_0000_0000, (bits >> 52) as i32 - 1075)
    };
    let (digits, exp) = java_digits(
        &format!("{a:e}"),
        m,
        q,
        subnormal.then_some(1074),
        |prec| format!("{a:.prec$}"),
        |s| s.parse::<f64>().is_ok_and(|p| p == a),
    );
    java_chars(v < 0.0, &digits, exp)
}

/// NaN, the infinities and the zeros, which Java spells out.
fn special(nan: bool, infinite: bool, zero: bool, negative: bool) -> Option<&'static str> {
    match (nan, infinite, zero, negative) {
        (true, ..) => Some("NaN"),
        (_, true, _, false) => Some("Infinity"),
        (_, true, _, true) => Some("-Infinity"),
        (_, _, true, false) => Some("0.0"),
        (_, _, true, true) => Some("-0.0"),
        _ => None,
    }
}

/// Java's digits for a positive finite `x = m × 2^q`, from Rust's shortest form `sci`. Two cases need Java's rules:
///
/// - One digit, for a subnormal (`subnormal_p` is the `p` of `x = m × 2^-p`): Java also weighs two digits.
/// - A tie: `x` exactly halfway between the two closest shortest decimals. Rust takes the upper one, Java the one
///   whose last digit is even. That needs `x`'s last nonzero decimal digit (always a 5 for a binary fraction) right
///   below the shortest form's last digit, which the binary exponent tells cheaply; then `x`'s exact digits decide.
///
/// `fixed(prec)` formats `x` with `prec` digits after the point; `rounds_to_x` parses a decimal and compares.
fn java_digits(
    sci: &str,
    m: u64,
    q: i32,
    subnormal_p: Option<u32>,
    fixed: impl Fn(usize) -> String,
    rounds_to_x: impl Fn(&str) -> bool,
) -> (Vec<u8>, i32) {
    let (digits, exp) = rust_shortest(sci);
    if let (1, Some(p)) = (digits.len(), subnormal_p) {
        return closest_short(m, p, exp, rounds_to_x);
    }
    // The exponent of the last digit, and of the digit below it.
    let k = exp - (digits.len() as i32 - 1);
    let below = k - 1;
    let odd = digits.last().is_some_and(|d| d % 2 == 1);
    if !odd || q + m.trailing_zeros() as i32 != below {
        return (digits, exp);
    }
    // x = (10a + 5) × 10^below exactly, halfway between a and a + 1 (in units of 10^k); Rust gave one of them.
    let exact: Vec<u8> = fixed(below.min(0).unsigned_abs() as usize).bytes().filter(u8::is_ascii_digit).collect();
    let zeros = below.max(0) as usize;
    if exact.len() <= zeros
        || exact[exact.len() - zeros - 1] != b'5'
        || exact[exact.len() - zeros..].iter().any(|&d| d != b'0')
    {
        return (digits, exp);
    }
    let a = strip_leading_zeros(&exact[..exact.len() - zeros - 1]);
    let other = if a == digits {
        increment(&digits)
    } else if increment(&a) == digits {
        decrement(&digits)
    } else {
        return (digits, exp);
    };
    let text = format!("{}e{k}", String::from_utf8_lossy(&other));
    if other.iter().any(|&d| d != b'0') && rounds_to_x(&text) {
        // Same length: a shorter decimal in range would have been Rust's answer.
        let other_exp = exp + other.len() as i32 - digits.len() as i32;
        let mut other = other;
        while other.len() > 1 && other.last() == Some(&b'0') {
            other.pop();
        }
        return (other, other_exp);
    }
    (digits, exp)
}

fn strip_leading_zeros(d: &[u8]) -> Vec<u8> {
    let start = d.iter().position(|&c| c != b'0').unwrap_or(d.len());
    if start == d.len() { vec![b'0'] } else { d[start..].to_vec() }
}

/// A decimal digit string plus one.
fn increment(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    for c in out.iter_mut().rev() {
        if *c == b'9' {
            *c = b'0';
        } else {
            *c += 1;
            return out;
        }
    }
    out.insert(0, b'1');
    out
}

/// A positive decimal digit string minus one, without a leading zero.
fn decrement(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    for c in out.iter_mut().rev() {
        if *c == b'0' {
            *c = b'9';
        } else {
            *c -= 1;
            break;
        }
    }
    strip_leading_zeros(&out)
}

/// The digits and exponent of Rust's shortest form `d.ddde±x`, without trailing zeros: the value is `d.ddd × 10^exp`.
fn rust_shortest(sci: &str) -> (Vec<u8>, i32) {
    let (mant, exp) = sci.split_once('e').unwrap_or((sci, "0"));
    let mut digits: Vec<u8> = mant.bytes().filter(u8::is_ascii_digit).collect();
    while digits.len() > 1 && digits.last() == Some(&b'0') {
        digits.pop();
    }
    (digits, exp.parse().unwrap_or(0))
}

/// Java's choice for a subnormal `x = m × 2^-p` whose shortest decimal has one digit, at exponent `exp`: of the
/// decimals with one or two digits that round to `x`, the closest. `rounds_to_x` parses a decimal and says whether it
/// gives `x` back (Rust's parsing rounds correctly, as Java's does).
///
/// The candidates are `n × 10^k`, `n` in 10..=99, for `k` from `exp - 2` to `exp`: every one- or two-digit decimal
/// near `x`. Two of them are never equally close: `x` has hundreds of significant digits.
fn closest_short(m: u64, p: u32, exp: i32, rounds_to_x: impl Fn(&str) -> bool) -> (Vec<u8>, i32) {
    let kmin = exp - 2;
    // Scaled by 2^p × 10^-kmin, x and the candidates are integers.
    let mut x = Big::from_u64(m);
    x.mul_pow10(kmin.unsigned_abs());
    let mut best: Option<(Big, u64, i32)> = None;
    for k in kmin..=exp {
        for n in 10..=99u64 {
            if !rounds_to_x(&format!("{n}e{k}")) {
                continue;
            }
            let mut c = Big::from_u64(n);
            c.mul_pow10((k - kmin) as u32);
            c.shl(p);
            let d = c.abs_diff(&x);
            if best.as_ref().is_none_or(|(b, _, _)| d.cmp(b) == Ordering::Less) {
                best = Some((d, n, k));
            }
        }
    }
    let Some((_, n, k)) = best else {
        return (vec![b'0'], 0);
    };
    let digits =
        if n % 10 == 0 { vec![b'0' + (n / 10) as u8] } else { vec![b'0' + (n / 10) as u8, b'0' + (n % 10) as u8] };
    (digits, k + 1)
}

/// `toChars`: `digits` (no trailing zeros) times `10^exp`, written plain when `10^-3 <= |v| < 10^7`, otherwise as
/// `d.dddE±x`; either way with at least one digit after the point.
fn java_chars(negative: bool, digits: &[u8], exp: i32) -> String {
    let mut out = String::with_capacity(digits.len() + 8);
    if negative {
        out.push('-');
    }
    // Java's e: the value is 0.ddd × 10^e.
    let e = exp + 1;
    let n = digits.len() as i32;
    let digit = |i: i32| if i < n { digits[i as usize] as char } else { '0' };
    if 0 < e && e <= 7 {
        (0..e).for_each(|i| out.push(digit(i)));
        out.push('.');
        if n > e {
            (e..n).for_each(|i| out.push(digit(i)));
        } else {
            out.push('0');
        }
    } else if -3 < e && e <= 0 {
        out.push_str("0.");
        (0..-e).for_each(|_| out.push('0'));
        (0..n).for_each(|i| out.push(digit(i)));
    } else {
        out.push(digit(0));
        out.push('.');
        if n > 1 {
            (1..n).for_each(|i| out.push(digit(i)));
        } else {
            out.push('0');
        }
        out.push('E');
        out.push_str(&(e - 1).to_string());
    }
    out
}

/// `Character.digit(c, 10)`.
pub(super) fn digit(c: u16) -> i32 {
    let i = DIGITS.partition_point(|&(_, hi, _)| hi < c);
    match DIGITS.get(i) {
        Some(&(lo, _, zero)) if lo <= c => i32::from(c - zero),
        _ => -1,
    }
}

/// `Integer.parseInt(s)`, statement for statement: an optional sign, then decimal digits of any script, in range.
/// `None` where Java throws `NumberFormatException`.
pub(super) fn parse_int(s: &[u16]) -> Option<i32> {
    let len = s.len();
    if len == 0 {
        return None;
    }
    let mut digit_value: i32 = !0xFF;
    let mut i = 0;
    let first = s[i];
    i += 1;
    if first != u16::from(b'-') && first != u16::from(b'+') {
        digit_value = digit(first);
    }
    if digit_value >= 0 || (digit_value == !0xFF && len > 1) {
        let limit = if first != u16::from(b'-') { -i32::MAX } else { i32::MIN };
        let multmin = limit / 10;
        let mut result = -(digit_value & 0xFF);
        let mut in_range = true;
        while i < len {
            digit_value = digit(s[i]);
            i += 1;
            if digit_value < 0 {
                break;
            }
            in_range = result > multmin || (result == multmin && digit_value <= 10 * multmin - limit);
            if !in_range {
                break;
            }
            result = 10 * result - digit_value;
        }
        if in_range && i == len && digit_value >= 0 {
            return Some(if first != u16::from(b'-') { -result } else { result });
        }
    }
    None
}

/// An unsigned integer of any size, little-endian 32-bit limbs: just enough for [`closest_short`].
struct Big(Vec<u32>);

impl Big {
    fn from_u64(v: u64) -> Big {
        let mut b = Big(vec![v as u32, (v >> 32) as u32]);
        b.trim();
        b
    }

    fn trim(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    fn mul_small(&mut self, m: u32) {
        let mut carry = 0u64;
        for limb in &mut self.0 {
            let p = u64::from(*limb) * u64::from(m) + carry;
            *limb = p as u32;
            carry = p >> 32;
        }
        if carry > 0 {
            self.0.push(carry as u32);
        }
    }

    fn mul_pow10(&mut self, n: u32) {
        (0..n).for_each(|_| self.mul_small(10));
    }

    fn shl(&mut self, bits: u32) {
        let b = bits % 32;
        if b > 0 {
            let mut carry = 0u32;
            for limb in &mut self.0 {
                let v = *limb;
                *limb = (v << b) | carry;
                carry = v >> (32 - b);
            }
            if carry > 0 {
                self.0.push(carry);
            }
        }
        if !self.0.is_empty() {
            self.0.splice(0..0, std::iter::repeat_n(0, (bits / 32) as usize));
        }
    }

    fn cmp(&self, o: &Big) -> Ordering {
        self.0.len().cmp(&o.0.len()).then_with(|| self.0.iter().rev().cmp(o.0.iter().rev()))
    }

    fn abs_diff(&self, o: &Big) -> Big {
        let (a, b) = if self.cmp(o) == Ordering::Less { (o, self) } else { (self, o) };
        let mut out = Vec::with_capacity(a.0.len());
        let mut borrow = 0i64;
        for i in 0..a.0.len() {
            let mut d = i64::from(a.0[i]) - i64::from(b.0.get(i).copied().unwrap_or(0)) - borrow;
            borrow = i64::from(d < 0);
            if d < 0 {
                d += 1 << 32;
            }
            out.push(d as u32);
        }
        let mut r = Big(out);
        r.trim();
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts() {
        assert_eq!(double_to_string(1.0e7), "1.0E7");
        assert_eq!(double_to_string(9999999.0), "9999999.0");
        assert_eq!(double_to_string(0.001), "0.001");
        assert_eq!(double_to_string(1.0e-4), "1.0E-4");
        assert_eq!(double_to_string(-1.25), "-1.25");
        assert_eq!(double_to_string(1.0e23), "1.0E23");
        assert_eq!(double_to_string(123456789012.0), "1.23456789012E11");
        assert_eq!(float_to_string(12345678.9), "1.2345679E7");
        assert_eq!(float_to_string(-0.0), "-0.0");
        assert_eq!(float_to_string(f32::NAN), "NaN");
        assert_eq!(double_to_string(f64::NEG_INFINITY), "-Infinity");
    }

    #[test]
    fn smallest_subnormals_take_two_digits() {
        assert_eq!(double_to_string(f64::from_bits(1)), "4.9E-324");
        assert_eq!(double_to_string(f64::from_bits(2)), "9.9E-324");
        assert_eq!(float_to_string(f32::from_bits(1)), "1.4E-45");
        assert_eq!(float_to_string(f32::from_bits(3)), "4.2E-45");
    }

    #[test]
    fn ties_go_to_the_even_digit() {
        // 3778073.25 is halfway between 3778073.2 and 3778073.3, both shortest.
        assert_eq!(float_to_string(3_778_073.25), "3778073.2");
        assert_eq!(float_to_string(3_778_073.75), "3778073.8");
    }

    #[test]
    fn parse_int_like_java() {
        let p = |s: &str| parse_int(&s.encode_utf16().collect::<Vec<_>>());
        assert_eq!(p("12"), Some(12));
        assert_eq!(p("+12"), Some(12));
        assert_eq!(p("-2147483648"), Some(i32::MIN));
        assert_eq!(p("2147483648"), None);
        assert_eq!(p("\u{661}\u{662}"), Some(12));
        assert_eq!(p("-"), None);
        assert_eq!(p(""), None);
        assert_eq!(p(" 1"), None);
    }
}
