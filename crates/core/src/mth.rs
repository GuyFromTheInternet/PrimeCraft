//! `util.Mth`: the game's table sine and cosine, and its float helpers.
//!
//! b1.7.3 takes sine from a 65536-entry table, not from `Math.sin`. Everything that turns (mobs' heads, the camera,
//! arrows, item drops) goes through it, so ported code must call [`sin`] and [`cos`] wherever Java called `Mth.sin`
//! and `Mth.cos`, and [`crate::java::sin`] where Java called `Math.sin`.

use std::sync::LazyLock;

/// Built with Java's `Math.sin`, as `Mth` built it, so every entry is the JVM's on every platform.
static SIN: LazyLock<Box<[f32]>> = LazyLock::new(|| {
    (0..65536).map(|i| crate::java::sin(i as f64 * std::f64::consts::PI * 2.0 / 65536.0) as f32).collect()
});

/// Forces the table to be built now rather than on the first call, so no frame or tick pays for it.
pub fn init() {
    LazyLock::force(&SIN);
}

/// The whole sine table, for parity tests.
#[doc(hidden)]
pub fn sin_table() -> &'static [f32] {
    &SIN
}

/// `Mth.sin(float)`.
#[inline]
pub fn sin(i: f32) -> f32 {
    SIN[((i * 10430.378) as i32 & 65535) as usize]
}

/// `Mth.cos(float)`.
#[inline]
pub fn cos(i: f32) -> f32 {
    SIN[((i * 10430.378 + 16384.0) as i32 & 65535) as usize]
}

/// `Mth.sqrt(float)`: computed in double, as Java's `Math.sqrt`, then narrowed.
#[inline]
pub fn sqrt(x: f32) -> f32 {
    (x as f64).sqrt() as f32
}

/// `Mth.sqrt(double)`: note it returns a float, and callers then widen it again. Keep that round trip.
#[inline]
pub fn sqrt_f64(x: f64) -> f32 {
    x.sqrt() as f32
}

/// `Mth.floor(float)`.
#[inline]
pub fn floor(v: f32) -> i32 {
    let i = v as i32;
    if v < i as f32 { i - 1 } else { i }
}

/// `Mth.floor(double)`.
#[inline]
pub fn floor_f64(v: f64) -> i32 {
    let i = v as i32;
    if v < i as f64 { i - 1 } else { i }
}

/// `Mth.abs(float)`: unlike `f32::abs`, gives `-0.0` for `-0.0` (it tests `>= 0`).
#[inline]
pub fn abs(v: f32) -> f32 {
    if v >= 0.0 { v } else { -v }
}

/// `Mth.asbMax(double, double)`: the larger magnitude.
#[inline]
pub fn abs_max(a: f64, b: f64) -> f64 {
    let a = if a < 0.0 { -a } else { a };
    let b = if b < 0.0 { -b } else { b };
    if a > b { a } else { b }
}

/// `Mth.intFloorDiv(int, int)`.
#[inline]
pub fn int_floor_div(a: i32, b: i32) -> i32 {
    if a < 0 { -((-a - 1) / b) - 1 } else { a / b }
}

/// `Mth.isEmpty(String)`; Java's null is `None`.
#[inline]
pub fn is_empty(s: Option<&str>) -> bool {
    s.is_none_or(str::is_empty)
}

/// `util.SmoothFloat`: the eased mouse look of the "smooth camera" option.
#[derive(Clone, Debug, Default)]
pub struct SmoothFloat {
    target_value: f32,
    remaining_value: f32,
    last_amount: f32,
}

impl SmoothFloat {
    pub fn get_new_delta_value(&mut self, delta_value: f32, acceleration_amount: f32) -> f32 {
        self.target_value += delta_value;
        let mut delta_value = (self.target_value - self.remaining_value) * acceleration_amount;
        self.last_amount += (delta_value - self.last_amount) * 0.5;
        if delta_value > 0.0 && delta_value > self.last_amount || delta_value < 0.0 && delta_value < self.last_amount {
            delta_value = self.last_amount;
        }
        self.remaining_value += delta_value;
        delta_value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_rounds_down() {
        assert_eq!(floor(-0.5), -1);
        assert_eq!(floor(2.0), 2);
        assert_eq!(floor_f64(-3.0), -3);
        assert_eq!(int_floor_div(-1, 16), -1);
        assert_eq!(int_floor_div(-16, 16), -1);
        assert_eq!(int_floor_div(-17, 16), -2);
    }
}
