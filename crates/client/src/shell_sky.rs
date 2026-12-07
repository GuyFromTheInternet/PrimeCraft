//! The colours of the shell's placeholder sky, from b1.7.3's formulas: `Dimension.getTimeOfDay`, `Level.getSkyColor`
//! (for one temperate biome, without weather) and `Dimension.getFogColor`.
//!
//! Placeholder: when `Dimension`, `Level` and `Biome` are ported (pc-world), the client takes these from there and
//! this module goes, with pc-render's `shell` module.

use pc_core::java::hsb_to_rgb;
use pc_core::mth;
use std::f32::consts::PI;

/// `Dimension.getTimeOfDay(time, a)`: 0 at noon, 0.25 at sunset, 0.5 at midnight, 0.75 at sunrise, eased.
pub fn time_of_day(time: i64, a: f32) -> f32 {
    let day_step = (time % 24000) as i32;
    let mut td = (day_step as f32 + a) / 24000.0 - 0.25;
    if td < 0.0 {
        td += 1.0;
    }
    if td > 1.0 {
        td -= 1.0;
    }
    let tdo = td;
    let td = 1.0 - (((td as f64 * std::f64::consts::PI).cos() + 1.0) / 2.0) as f32;
    tdo + (td - tdo) / 3.0
}

fn brightness(td: f32) -> f32 {
    (mth::cos(td * PI * 2.0) * 2.0 + 0.5).clamp(0.0, 1.0)
}

/// `Level.getSkyColor` for a biome of temperature 0.7 (`Biome.getSkyColor`), clear weather.
pub fn sky_colour(td: f32) -> [f32; 3] {
    let temp = (0.7_f32 / 3.0).clamp(-1.0, 1.0);
    let rgb = hsb_to_rgb(0.622_222_24 - temp * 0.05, 0.5 + temp * 0.1, 1.0);
    let br = brightness(td);
    [(rgb >> 16 & 0xFF) as f32 / 255.0 * br, (rgb >> 8 & 0xFF) as f32 / 255.0 * br, (rgb & 0xFF) as f32 / 255.0 * br]
}

/// `Dimension.getFogColor`.
pub fn fog_colour(td: f32) -> [f32; 3] {
    let br = brightness(td);
    [0.752_941_2 * (br * 0.94 + 0.06), 0.847_058_83 * (br * 0.94 + 0.06), 1.0 * (br * 0.91 + 0.09)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noon_and_midnight() {
        // b1.7.3's day: time 6000 is noon, 18000 midnight.
        assert!(time_of_day(6000, 0.0).abs() < 1e-6);
        assert!((time_of_day(18000, 0.0) - 0.5).abs() < 1e-6);
        assert!(sky_colour(0.0)[2] > 0.9);
        assert!(sky_colour(0.5)[2] < 0.01);
    }
}
