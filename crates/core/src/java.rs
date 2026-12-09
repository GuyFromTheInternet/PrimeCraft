//! Java's numeric behaviour, where Rust's differs or Rust has no equivalent.
//!
//! Gameplay that must match b1.7.3 (world generation, block and entity behaviour) uses these instead of the Rust
//! built-ins they resemble. `tests/java_parity.rs` checks every function here against values printed by a real JVM
//! (`tools/java-ref/JavaRef.java`).
//!
//! What Rust already does the Java way, and needs nothing here: `f32 as i32` / `f64 as i32` (truncates toward zero,
//! saturates, NaN is 0), `i32 as i8` / `as i16` (keeps the low bits), integer `/` and `%` (truncating), float `%`
//! (fmod), `f64::sqrt` (correctly rounded), and wrapping arithmetic in release builds. See docs/PORTING.md.

/// `Math.sin` and `Math.cos`, bit for bit as HotSpot computes them on x86-64 (JDK 25.0.1), which is not fdlibm's
/// `StrictMath`: a port of HotSpot's stubs, GPL-2.0-only like them (`java_math.rs`; tested by `java_math_parity.rs`).
pub use crate::java_math::{cos, sin};

/// Java's number text: `Float.toString`, `Double.toString`, `Character.digit(c, 10)`, `Integer.parseInt` and
/// `Float.parseFloat` (`java_num.rs`).
pub use crate::java_num::{
    digit, double_to_string, float_to_string, parse_float, parse_int, parse_int_utf16, parse_long,
};

/// Java's UTF-8 decoding, malformed input replaced as `InputStreamReader` replaces it (`java_text.rs`).
pub use crate::java_text::decode_utf8;

/// `java.util.Random`, exactly: the same 48-bit linear congruential generator and the same algorithm in every method,
/// so the same seed gives the same numbers as b1.7.3.
#[derive(Clone, Debug)]
pub struct JavaRandom {
    seed: i64,
    next_next_gaussian: f64,
    have_next_next_gaussian: bool,
}

const MULTIPLIER: i64 = 0x5DEE_CE66D;
const ADDEND: i64 = 0xB;
const MASK: i64 = (1 << 48) - 1;

impl JavaRandom {
    /// `new Random(seed)`.
    pub fn new(seed: i64) -> Self {
        Self { seed: (seed ^ MULTIPLIER) & MASK, next_next_gaussian: 0.0, have_next_next_gaussian: false }
    }

    /// `new Random()`: seeded from the clock and a per-process counter, as Java does. Never use this in code whose
    /// results must reproduce; use [`crate::randoms`], which honours exact runs.
    pub fn from_entropy() -> Self {
        use std::sync::atomic::{AtomicI64, Ordering};
        static UNIQUIFIER: AtomicI64 = AtomicI64::new(8_682_522_807_148_012);
        let unique = UNIQUIFIER
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |u| Some(u.wrapping_mul(1_181_783_497_276_652_981)))
            .unwrap_or(0)
            .wrapping_mul(1_181_783_497_276_652_981);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as i64)
            .unwrap_or(0);
        Self::new(unique ^ nanos)
    }

    /// The fields Java serializes (`seed`, scrambled, `nextNextGaussian`, `haveNextNextGaussian`): the test harness's
    /// world hash writes them as `ObjectOutputStream` did.
    pub fn state(&self) -> (i64, f64, bool) {
        (self.seed, self.next_next_gaussian, self.have_next_next_gaussian)
    }

    /// `setSeed(seed)`.
    pub fn set_seed(&mut self, seed: i64) {
        self.seed = (seed ^ MULTIPLIER) & MASK;
        self.have_next_next_gaussian = false;
    }

    /// `next(bits)`: the next `bits` random bits, as an int.
    #[inline]
    pub fn next(&mut self, bits: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(MULTIPLIER).wrapping_add(ADDEND) & MASK;
        ((self.seed as u64) >> (48 - bits)) as i32
    }

    /// `nextInt()`.
    #[inline]
    pub fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    /// `nextInt(bound)`, with Java's rejection loop. Panics where Java throws: `bound <= 0`.
    #[inline]
    pub fn next_int_bounded(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive (Java throws IllegalArgumentException), got {bound}");
        let mut r = self.next(31);
        let m = bound - 1;
        if bound & m == 0 {
            return ((bound as i64 * r as i64) >> 31) as i32;
        }
        let mut u = r;
        loop {
            r = u % bound;
            if u.wrapping_sub(r).wrapping_add(m) >= 0 {
                return r;
            }
            u = self.next(31);
        }
    }

    /// `nextLong()`. Note Java adds the low half as a signed int.
    #[inline]
    pub fn next_long(&mut self) -> i64 {
        let hi = (self.next(32) as i64) << 32;
        hi.wrapping_add(self.next(32) as i64)
    }

    /// `nextBoolean()`.
    #[inline]
    pub fn next_boolean(&mut self) -> bool {
        self.next(1) != 0
    }

    /// `nextFloat()`.
    #[inline]
    pub fn next_float(&mut self) -> f32 {
        self.next(24) as f32 / (1 << 24) as f32
    }

    /// `nextDouble()`.
    #[inline]
    pub fn next_double(&mut self) -> f64 {
        let hi = (self.next(26) as i64) << 27;
        (hi + self.next(27) as i64) as f64 * (1.0 / (1i64 << 53) as f64)
    }

    /// `nextGaussian()`: the polar method with `StrictMath.log` and `StrictMath.sqrt`, caching the second value.
    pub fn next_gaussian(&mut self) -> f64 {
        if self.have_next_next_gaussian {
            self.have_next_next_gaussian = false;
            return self.next_next_gaussian;
        }
        loop {
            let v1 = 2.0 * self.next_double() - 1.0;
            let v2 = 2.0 * self.next_double() - 1.0;
            let s = v1 * v1 + v2 * v2;
            if s < 1.0 && s != 0.0 {
                let multiplier = (-2.0 * strict_log(s) / s).sqrt();
                self.next_next_gaussian = v2 * multiplier;
                self.have_next_next_gaussian = true;
                return v1 * multiplier;
            }
        }
    }
}

/// Java's `>>>` on an int: a logical right shift. Like Java, only the low 5 bits of `n` count.
#[inline]
pub const fn ushr(x: i32, n: u32) -> i32 {
    ((x as u32) >> (n & 31)) as i32
}

/// Java's `>>>` on a long. Like Java, only the low 6 bits of `n` count.
#[inline]
pub const fn ushr_long(x: i64, n: u32) -> i64 {
    ((x as u64) >> (n & 63)) as i64
}

/// `Math.round(float)`: the nearest int, halves up (toward positive infinity), NaN 0, saturating. Rust's `round` sends
/// halves away from zero instead, so `-2.5` gives `-3` there and `-2` here.
pub fn round_f32(a: f32) -> i32 {
    let bits = a.to_bits() as i32;
    let biased_exp = (bits & 0x7F80_0000) >> 23;
    let shift = (24 - 2 + 127) - biased_exp;
    if shift & -32 == 0 {
        let mut r = (bits & 0x007F_FFFF) | 0x0080_0000;
        if bits < 0 {
            r = -r;
        }
        ((r >> shift) + 1) >> 1
    } else {
        a as i32
    }
}

/// `Math.round(double)`: as [`round_f32`], to a long.
pub fn round_f64(a: f64) -> i64 {
    let bits = a.to_bits() as i64;
    let biased_exp = (bits & 0x7FF0_0000_0000_0000) >> 52;
    let shift = (53 - 2 + 1023) - biased_exp;
    if shift & -64 == 0 {
        let mut r = (bits & 0x000F_FFFF_FFFF_FFFF) | 0x0010_0000_0000_0000;
        if bits < 0 {
            r = -r;
        }
        ((r >> shift) + 1) >> 1
    } else {
        a as i64
    }
}

/// `String.hashCode()`: over UTF-16 code units, as Java strings are. A world seed typed as text that is not a number
/// becomes this.
pub fn string_hash(s: &str) -> i32 {
    s.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32))
}

/// `java.awt.Color.HSBtoRGB`: hue, saturation and brightness to opaque `0xAARRGGBB`. b1.7.3's biome sky colours
/// come from it.
pub fn hsb_to_rgb(hue: f32, saturation: f32, brightness: f32) -> i32 {
    let channel = |v: f32| (v * 255.0 + 0.5) as i32;
    let (r, g, b) = if saturation == 0.0 {
        let v = channel(brightness);
        (v, v, v)
    } else {
        let h = (hue - hue.floor()) * 6.0;
        let f = h - h.floor();
        let p = brightness * (1.0 - saturation);
        let q = brightness * (1.0 - saturation * f);
        let t = brightness * (1.0 - saturation * (1.0 - f));
        match h as i32 {
            0 => (channel(brightness), channel(t), channel(p)),
            1 => (channel(q), channel(brightness), channel(p)),
            2 => (channel(p), channel(brightness), channel(t)),
            3 => (channel(p), channel(q), channel(brightness)),
            4 => (channel(t), channel(p), channel(brightness)),
            5 => (channel(brightness), channel(p), channel(q)),
            _ => (0, 0, 0),
        }
    };
    (0xff00_0000_u32 as i32) | (r << 16) | (g << 8) | b
}

/// `(byte)` of a float: Java goes through int first, so out-of-range values wrap; `f as i8` would saturate.
#[inline]
pub fn f2b(f: f32) -> i8 {
    f as i32 as i8
}

/// `(byte)` of a double, through int as Java does.
#[inline]
pub fn d2b(d: f64) -> i8 {
    d as i32 as i8
}

/// `(short)` of a float, through int as Java does.
#[inline]
pub fn f2s(f: f32) -> i16 {
    f as i32 as i16
}

/// `(short)` of a double, through int as Java does.
#[inline]
pub fn d2s(d: f64) -> i16 {
    d as i32 as i16
}

/// `StrictMath.log`: fdlibm's `__ieee754_log`, so the result is bit-identical to Java's on every platform. The
/// platform `ln` is usually but not always the same in the last bit.
pub fn strict_log(x: f64) -> f64 {
    const LN2_HI: f64 = f64::from_bits(0x3fe6_2e42_fee0_0000);
    const LN2_LO: f64 = f64::from_bits(0x3dea_39ef_3579_3c76);
    const TWO54: f64 = f64::from_bits(0x4350_0000_0000_0000);
    const LG1: f64 = f64::from_bits(0x3FE5_5555_5555_5593);
    const LG2: f64 = f64::from_bits(0x3FD9_9999_9997_FA04);
    const LG3: f64 = f64::from_bits(0x3FD2_4924_9422_9359);
    const LG4: f64 = f64::from_bits(0x3FCC_71C5_1D8E_78AF);
    const LG5: f64 = f64::from_bits(0x3FC7_4664_96CB_03DE);
    const LG6: f64 = f64::from_bits(0x3FC3_9A09_D078_C69F);
    const LG7: f64 = f64::from_bits(0x3FC2_F112_DF3E_5244);

    fn hi(x: f64) -> i32 {
        (x.to_bits() >> 32) as i32
    }
    fn lo(x: f64) -> u32 {
        x.to_bits() as u32
    }
    fn with_hi(x: f64, hi: i32) -> f64 {
        f64::from_bits(((hi as u32 as u64) << 32) | (x.to_bits() & 0xFFFF_FFFF))
    }

    let mut x = x;
    let mut hx = hi(x);
    let lx = lo(x);
    let mut k: i32 = 0;
    if hx < 0x0010_0000 {
        if ((hx & 0x7fff_ffff) as u32 | lx) == 0 {
            return f64::NEG_INFINITY;
        }
        if hx < 0 {
            return f64::NAN;
        }
        k -= 54;
        x *= TWO54;
        hx = hi(x);
    }
    if hx >= 0x7ff0_0000 {
        return x + x;
    }
    k += (hx >> 20) - 1023;
    hx &= 0x000f_ffff;
    let i = (hx + 0x95f64) & 0x10_0000;
    x = with_hi(x, hx | (i ^ 0x3ff0_0000));
    k += i >> 20;
    let f = x - 1.0;
    if (0x000f_ffff & (2 + hx)) < 3 {
        if f == 0.0 {
            if k == 0 {
                return 0.0;
            }
            let dk = k as f64;
            return dk * LN2_HI + dk * LN2_LO;
        }
        let r = f * f * (0.5 - 0.333_333_333_333_333_33 * f);
        if k == 0 {
            return f - r;
        }
        let dk = k as f64;
        return dk * LN2_HI - ((r - dk * LN2_LO) - f);
    }
    let s = f / (2.0 + f);
    let dk = k as f64;
    let z = s * s;
    let mut i = hx - 0x6147a;
    let w = z * z;
    let j = 0x6b851 - hx;
    let t1 = w * (LG2 + w * (LG4 + w * LG6));
    let t2 = z * (LG1 + w * (LG3 + w * (LG5 + w * LG7)));
    i |= j;
    let r = t2 + t1;
    if i > 0 {
        let hfsq = 0.5 * f * f;
        if k == 0 { f - (hfsq - s * (hfsq + r)) } else { dk * LN2_HI - ((hfsq - (s * (hfsq + r) + dk * LN2_LO)) - f) }
    } else if k == 0 {
        f - s * (f - r)
    } else {
        dk * LN2_HI - ((s * (f - r) - dk * LN2_LO) - f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_halves_go_up() {
        assert_eq!(round_f32(2.5), 3);
        assert_eq!(round_f32(-2.5), -2);
        assert_eq!(round_f32(0.499_999_97), 0);
        assert_eq!(round_f32(f32::NAN), 0);
        assert_eq!(round_f32(1e20), i32::MAX);
        assert_eq!(round_f64(-0.5), 0);
        assert_eq!(round_f64(0.499_999_999_999_999_94), 0);
    }

    #[test]
    fn ushr_masks_like_java() {
        assert_eq!(ushr(-1, 28), 15);
        assert_eq!(ushr(-1, 32), -1);
        assert_eq!(ushr_long(-1, 60), 15);
    }

    #[test]
    fn narrowing_goes_through_int() {
        assert_eq!(f2b(300.0), 44);
        assert_eq!(d2s(70000.7), 4464);
    }
}

/// fdlibm's `atan` coefficients and tables, by their bits.
mod fdlibm {
    pub const ATAN_HI: [u64; 4] = [0x3FDDAC670561BB4F, 0x3FE921FB54442D18, 0x3FEF730BD281F69B, 0x3FF921FB54442D18];
    pub const ATAN_LO: [u64; 4] = [0x3C7A2B7F222F65E2, 0x3C81A62633145C07, 0x3C7007887AF0CBBD, 0x3C91A62633145C07];
    pub const AT: [u64; 11] = [
        0x3FD555555555550D,
        0xBFC999999998EBC4,
        0x3FC24924920083FF,
        0xBFBC71C6FE231671,
        0x3FB745CDC54C206E,
        0xBFB3B0F2AF749A6D,
        0x3FB10D66A0D03D51,
        0xBFADDE2D52DEFD9A,
        0x3FA97B4B24760DEB,
        0xBFA2B4442C6A6C2F,
        0x3F90AD3AE322DA11,
    ];
    pub const PI_O_4: u64 = 0x3FE921FB54442D18;
    pub const PI_O_2: u64 = 0x3FF921FB54442D18;
    pub const PI: u64 = 0x400921FB54442D18;
    pub const PI_LO: u64 = 0x3CA1A62633145C07;
}

fn hi(x: f64) -> i32 {
    (x.to_bits() >> 32) as i32
}

fn lo(x: f64) -> u32 {
    x.to_bits() as u32
}

/// `Math.atan` (`StrictMath.atan`, fdlibm's `s_atan.c`): bit for bit what Java returns.
pub fn atan(x: f64) -> f64 {
    let at = |i: usize| f64::from_bits(fdlibm::AT[i]);
    let hx = hi(x);
    let ix = hx & 0x7fffffff;
    let mut x = x;
    let id: i32;
    if ix >= 0x44100000 {
        // |x| >= 2^66
        if ix > 0x7ff00000 || (ix == 0x7ff00000 && lo(x) != 0) {
            return x + x;
        }
        let v = f64::from_bits(fdlibm::ATAN_HI[3]) + f64::from_bits(fdlibm::ATAN_LO[3]);
        return if hx > 0 { v } else { -f64::from_bits(fdlibm::ATAN_HI[3]) - f64::from_bits(fdlibm::ATAN_LO[3]) };
    }
    if ix < 0x3fdc0000 {
        // |x| < 0.4375
        if ix < 0x3e200000 {
            // |x| < 2^-29
            return x;
        }
        id = -1;
    } else {
        x = x.abs();
        if ix < 0x3ff30000 {
            if ix < 0x3fe60000 {
                id = 0;
                x = (2.0 * x - 1.0) / (2.0 + x);
            } else {
                id = 1;
                x = (x - 1.0) / (x + 1.0);
            }
        } else if ix < 0x40038000 {
            id = 2;
            x = (x - 1.5) / (1.0 + 1.5 * x);
        } else {
            id = 3;
            x = -1.0 / x;
        }
    }
    let z = x * x;
    let w = z * z;
    let s1 = z * (at(0) + w * (at(2) + w * (at(4) + w * (at(6) + w * (at(8) + w * at(10))))));
    let s2 = w * (at(1) + w * (at(3) + w * (at(5) + w * (at(7) + w * at(9)))));
    if id < 0 {
        return x - x * (s1 + s2);
    }
    let id = id as usize;
    let z = f64::from_bits(fdlibm::ATAN_HI[id]) - ((x * (s1 + s2) - f64::from_bits(fdlibm::ATAN_LO[id])) - x);
    if hx < 0 { -z } else { z }
}

/// `Math.atan2` (`StrictMath.atan2`, fdlibm's `e_atan2.c`): bit for bit what Java returns.
pub fn atan2(y: f64, x: f64) -> f64 {
    let tiny = 1.0e-300;
    let pi_o_4 = f64::from_bits(fdlibm::PI_O_4);
    let pi_o_2 = f64::from_bits(fdlibm::PI_O_2);
    let pi = f64::from_bits(fdlibm::PI);
    let pi_lo = f64::from_bits(fdlibm::PI_LO);
    if x.is_nan() || y.is_nan() {
        return x + y;
    }
    let (hx, lx) = (hi(x), lo(x));
    let (hy, ly) = (hi(y), lo(y));
    let ix = hx & 0x7fffffff;
    let iy = hy & 0x7fffffff;
    if x == 1.0 {
        return atan(y);
    }
    let m = ((hy >> 31) & 1) | ((hx >> 30) & 2);
    if (iy as u32 | ly) == 0 {
        return match m {
            0 | 1 => y,
            2 => pi + tiny,
            _ => -pi - tiny,
        };
    }
    if (ix as u32 | lx) == 0 {
        return if hy < 0 { -pi_o_2 - tiny } else { pi_o_2 + tiny };
    }
    if ix == 0x7ff00000 {
        if iy == 0x7ff00000 {
            return match m {
                0 => pi_o_4 + tiny,
                1 => -pi_o_4 - tiny,
                2 => 3.0 * pi_o_4 + tiny,
                _ => -3.0 * pi_o_4 - tiny,
            };
        }
        return match m {
            0 => 0.0,
            1 => -0.0,
            2 => pi + tiny,
            _ => -pi - tiny,
        };
    }
    if iy == 0x7ff00000 {
        return if hy < 0 { -pi_o_2 - tiny } else { pi_o_2 + tiny };
    }
    let k = (iy - ix) >> 20;
    let z = if k > 60 {
        pi_o_2 + 0.5 * pi_lo
    } else if hx < 0 && k < -60 {
        0.0
    } else {
        atan((y / x).abs())
    };
    match m {
        0 => z,
        1 => -z,
        2 => pi - (z - pi_lo),
        _ => (z - pi_lo) - pi,
    }
}
