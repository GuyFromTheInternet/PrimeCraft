//! The night sky ([`StarCatalogue`]) on the graphics card (Java: `StarField`).
//!
//! First the Milky Way's glow, worked out over the screen from its map (`sky/milky_way.wgsl`), with the zodiacal light
//! and the airglow; then the deep sky's galaxies, clusters and nebulae, each a picture laid on the sky where it is
//! (`sky/deep_sky.wgsl`); then the stars and the Milky Way's grain, one sprite each (`sky/stars.wgsl`), of whole
//! pixels: the faint ones a single pixel, the bright ones a sparkling cross. The pixels are the sky's own, as big on
//! every screen as on one 540 lines high, so the sky looks alike at any resolution. A star's pixels are spread over the
//! screen pixels they cover, so the field glides as one as it turns.
//!
//! The sky turns round once a day, as the sun does, but not at the sun's even pace: it turns [`NIGHT_PACE`] as fast
//! in the dark, and makes up the rest by day, when no star is out ([`star_turn`]), so the stars drift slowly over a
//! night of the same length. A little further each day, it comes round to the same place at the same hour after a
//! year of [`YEAR_DAYS`] days. The moon keeps to the sun's pace, and so passes across the stars in the night. The
//! catalogue takes a moment to read and work out, so that is done on another thread as the game starts; until it is
//! ready no stars are drawn.

use super::deep_sky_catalogue::{DeepSkyCatalogue, KINDS, Thing};
use super::star_catalogue::{east_and_north, equatorial};
use std::sync::LazyLock;

/// The days the stars take to come round to the same place at the same time of night: twelve of the moon's months.
pub const YEAR_DAYS: i32 = 96;
/// How fast the stars turn while they are out, against the sun.
pub const NIGHT_PACE: f64 = 0.25;
/// The steps of the day [`turn_table`] is worked out at.
const STEPS: usize = 1024;
/// How far round the stars are, in whole turns, at each step through the day from noon: see [`star_turn`].
static TURN: LazyLock<[f32; STEPS + 1]> = LazyLock::new(turn_through_the_day);
/// Floats per deep sky object: its middle, east and north in the catalogue's frame, with the picture's half-width (on
/// the plane touching the sky there), its gain and layer, and how faint it is (as a star's).
pub const DEEP_FLOATS: usize = 16;

/// The table of [`star_turn`], for parity tests.
#[doc(hidden)]
pub fn turn_table() -> &'static [f32] {
    &*TURN
}

/// How far the stars have turned, in degrees, when the sun has turned so far with the time of day (0 at noon, 180 at
/// midnight). Both go once round a day, and are level at noon and at midnight, but the stars go at [`NIGHT_PACE`] of
/// the sun's pace while the sky is dark enough for them, which they make up while it is light.
pub fn star_turn(sun_turn: f32) -> f32 {
    let turn = &*TURN;
    let mut td = sun_turn / 360.0;
    td -= (td as f64).floor() as f32;
    let at = td * STEPS as f32;
    let i = (at as i32).min(STEPS as i32 - 1) as usize;
    let f = at - i as f32;
    (turn[i] + (turn[i + 1] - turn[i]) * f) * 360.0
}

/// Works out the turn table: the stars' pace through the day against the sun's, `NIGHT_PACE` while the sun is low
/// enough for the first stars to be out (the atmosphere lets them out below a height of 0.125), quicker by day, going
/// over smoothly in the afternoon and the morning while the sky is still bright, and as much quicker as it takes for
/// the stars to go once round in the day.
fn turn_through_the_day() -> [f32; STEPS + 1] {
    let mut light = [0.0f64; STEPS + 1];
    let mut sum = 0.0;
    for i in 0..=STEPS {
        let height = (i as f64 * std::f64::consts::PI * 2.0 / STEPS as f64).cos();
        let t = 0.0f64.max(1.0f64.min((height - 0.15) / 0.35));
        light[i] = t * t * (3.0 - 2.0 * t);
        sum += if i == 0 || i == STEPS { light[i] * 0.5 } else { light[i] };
    }
    let day_pace = (1.0 - NIGHT_PACE) / (sum / STEPS as f64);
    let mut turn = [0.0f32; STEPS + 1];
    let mut done = 0.0;
    for i in 1..=STEPS {
        let before = NIGHT_PACE + day_pace * light[i - 1];
        let after = NIGHT_PACE + day_pace * light[i];
        done += (before + after) * 0.5 / STEPS as f64;
        turn[i] = done as f32;
    }
    // Exactly once round, whatever the sums came to.
    for i in 1..=STEPS {
        turn[i] /= done as f32;
    }
    turn
}

/// A rotation about x by an angle in degrees, as nine floats by columns: the way the sky turns.
pub fn rotation_x(degrees: f32) -> [f32; 9] {
    let a = (degrees as f64).to_radians();
    let c = a.cos() as f32;
    let s = a.sin() as f32;
    [1.0, 0.0, 0.0, 0.0, c, s, 0.0, -s, c]
}

/// The matrix that takes directions round the camera to galactic ones (by columns). The stars stand at
/// `star_day * year * (their direction in the catalogue)`, so the catalogue's frame is turned back by both, and then
/// the galaxy's frame (by rows: towards its centre, towards longitude 90 degrees, its north pole) is read off it.
pub fn galactic_from_world(galaxy: &[f32; 9], star_day: &[f32; 9], year: &[f32; 9]) -> [f32; 9] {
    let mut galactic = [0.0f32; 9];
    for r in 0..3 {
        for c in 0..3 {
            // (galaxy * (starDay * year)^T)[r][c]: the galaxy's row r against row c of starDay * year.
            let mut sum = 0.0f32;
            for k in 0..3 {
                let mut day_year = 0.0f32;
                for m in 0..3 {
                    day_year += star_day[m * 3 + c] * year[k * 3 + m];
                }
                sum += galaxy[r * 3 + k] * day_year;
            }
            galactic[c * 3 + r] = sum;
        }
    }
    galactic
}

/// Where a place among the stars (right ascension and declination, in degrees) is in the sky round the camera, when
/// the sun has turned so far with the time of day (degrees, 0 at noon) and the stars so far beyond it through the
/// year (`Atmosphere::star_drift`): x, y (up) and z of a unit vector, as the stars are drawn.
pub fn sky_direction(right_ascension: f64, declination: f64, sun_turn: f32, star_drift: f32) -> [f64; 3] {
    let v = equatorial(right_ascension / 15.0, declination);
    // About x by the year's drift, then by the stars' turn through the day (see rotation_x).
    let a = (star_drift as f64).to_radians();
    let y = v[1] * a.cos() - v[2] * a.sin();
    let z = v[1] * a.sin() + v[2] * a.cos();
    let b = (star_turn(sun_turn) as f64).to_radians();
    [v[0], y * b.cos() - z * b.sin(), y * b.sin() + z * b.cos()]
}

/// What [`find_deep_sky`] tells of an object.
#[derive(Clone, Debug, PartialEq)]
pub struct DeepSkyFound {
    pub label: String,
    pub kind: &'static str,
    /// Right ascension and declination, in degrees.
    pub right_ascension: f64,
    pub declination: f64,
    /// Its length, in degrees.
    pub major: f64,
    pub magnitude: f64,
    /// Whether it has a picture of its own.
    pub drawn: bool,
}

/// Finds a deep sky object by any of its names ("M31", "NGC 224", "Andromeda Galaxy"); `None` if there is none of
/// that name. The Java read the names once, when first asked, and kept them; here the caller keeps the catalogue.
pub fn find_deep_sky(names: &DeepSkyCatalogue, name: &str) -> Option<DeepSkyFound> {
    names.find(name).map(|t| DeepSkyFound {
        label: t.label.clone(),
        kind: KINDS[t.kind.max(0) as usize],
        right_ascension: t.right_ascension as f64,
        declination: t.declination as f64,
        major: t.major as f64,
        magnitude: t.magnitude as f64,
        drawn: t.sheet >= 0,
    })
}

/// The deep sky's objects that have pictures, the small pictures' first, as [`DEEP_FLOATS`] floats each for the
/// graphics card; and how many of them have small pictures.
pub fn deep_sky_instances(deep: &DeepSkyCatalogue) -> (Vec<f32>, usize) {
    let small: Vec<&Thing> = deep.things.iter().filter(|t| t.sheet == 0).collect();
    let large = deep.things.iter().filter(|t| t.sheet == 1);
    let small_drawn = small.len();
    let mut data = Vec::with_capacity((deep.things.len()).max(1) * DEEP_FLOATS);
    for t in small.into_iter().chain(large) {
        let centre = equatorial(t.right_ascension as f64 / 15.0, t.declination as f64);
        let ways = east_and_north(t.right_ascension as f64 / 15.0, t.declination as f64);
        data.extend_from_slice(&[centre[0] as f32, centre[1] as f32, centre[2] as f32]);
        data.push((t.tile as f64 * 0.5).to_radians() as f32);
        data.extend_from_slice(&[ways[0] as f32, ways[1] as f32, ways[2] as f32]);
        data.push(t.gain);
        data.extend_from_slice(&[ways[3] as f32, ways[4] as f32, ways[5] as f32]);
        data.push(t.index as f32);
        data.push(0.0f32.max(((t.magnitude + 1.5) / 8.0).min(1.0)));
        data.extend_from_slice(&[0.0, 0.0, 0.0]);
    }
    (data, small_drawn)
}
