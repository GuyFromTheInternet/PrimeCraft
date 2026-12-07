//! Java's `Math` where the sky needs it to the last bit, and the colour helpers `Atmosphere` shares with the rest of
//! the sky (`Atmosphere.mix`, `smooth` and the like).
//!
//! HotSpot computes `Math.sin`, `cos`, `exp` and `pow` with its own routines, accurate to within an ulp like the
//! platform's; nearly every result here is narrowed to a float, which hides that last bit, and the parity tests
//! check it. `Math.IEEEremainder` has no Rust equivalent and is fdlibm's here, as `StrictMath`'s is.

/// `Math.IEEEremainder(x, p)`: x less the multiple of p nearest to x (ties to the even multiple). fdlibm's
/// `__ieee754_remainder`.
pub fn ieee_remainder(x: f64, p: f64) -> f64 {
    if p == 0.0 || x.is_infinite() || x.is_nan() || p.is_nan() {
        return f64::NAN;
    }
    if p.is_infinite() {
        return x;
    }
    let negative = x.is_sign_negative();
    let p = p.abs();
    let mut x = x;
    if p <= f64::MAX / 2.0 {
        x %= p + p;
    }
    if x.abs() == p {
        return 0.0 * x;
    }
    x = x.abs();
    if p < f64::from_bits(0x0020_0000_0000_0000) {
        if x + x > p {
            x -= p;
            if x + x >= p {
                x -= p;
            }
        }
    } else {
        let p_half = 0.5 * p;
        if x > p_half {
            x -= p;
            if x >= p_half {
                x -= p;
            }
        }
    }
    if negative { -x } else { x }
}

/// `Atmosphere.luminance`.
#[inline]
pub fn luminance(c: &[f32; 3]) -> f32 {
    c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11
}

/// `Atmosphere.clamp`: to 0 to 1.
#[inline]
pub fn clamp(v: f32) -> f32 {
    if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

/// `Atmosphere.mix`.
#[inline]
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Atmosphere.smooth`: smoothly 0 at `edge0` to 1 at `edge1`; the edges may run either way.
#[inline]
pub fn smooth(edge0: f32, edge1: f32, v: f32) -> f32 {
    let t = clamp((v - edge0) / (edge1 - edge0));
    t * t * (3.0 - 2.0 * t)
}

/// `Atmosphere.set`.
#[inline]
pub fn set(c: &mut [f32; 3], r: f32, g: f32, b: f32) {
    *c = [r, g, b];
}

/// `Atmosphere.lerp`.
#[inline]
pub fn lerp(c: &mut [f32; 3], r: f32, g: f32, b: f32, t: f32) {
    c[0] = mix(c[0], r, t);
    c[1] = mix(c[1], g, t);
    c[2] = mix(c[2], b, t);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remainder_rounds_the_quotient_to_even() {
        let two_pi = std::f64::consts::PI * 2.0;
        assert_eq!(ieee_remainder(5.0, 2.0), 1.0);
        assert_eq!(ieee_remainder(3.0, 2.0), -1.0);
        assert_eq!(ieee_remainder(-3.0, 2.0), 1.0);
        assert_eq!(ieee_remainder(1.0, 2.0), 1.0);
        assert!((ieee_remainder(4.0, two_pi) - (4.0 - two_pi)).abs() < 1e-15);
        assert!((ieee_remainder(-4.0, two_pi) - (two_pi - 4.0)).abs() < 1e-15);
        assert!(ieee_remainder(1.0, 0.0).is_nan());
    }
}
