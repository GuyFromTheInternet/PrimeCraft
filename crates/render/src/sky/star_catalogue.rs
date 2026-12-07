//! The night sky as it really is, worked out once when the game starts (Java: `StarCatalogue`).
//!
//! From two files in `assets/sky/`, made from public sources (credited in `CREDITS.txt`):
//! - `stars.dat`: every star of the Hipparcos Catalogue to magnitude 8, forty-one thousand of them, each where it is
//!   with its real brightness and colour, so that all the constellations are there to find.
//! - `milky_way.png`: the Milky Way from ESO's photograph of the whole sky, with its dust lanes, star clouds and pink
//!   nebulae, the Magellanic Clouds and the Andromeda galaxy. Most of its light is drawn as a glow over the sky's
//!   pixels (`assets/shaders/sky/milky_way.wgsl`); the rest as a hundred thousand or so single pixels scattered by the
//!   same map, thick where it is bright, which give it the grain of a cloud of stars.
//!
//! And the deep sky ([`DeepSkyCatalogue`]): six hundred and more galaxies, clusters and nebulae, each drawn from its
//! own photograph.
//!
//! Directions are in the frame that turns with the sun (see `SkyRenderer`): the pole the sky turns about is -x (north)
//! and the sun stands at +y. The sun is put among the stars where it stands in late June, so the night sky starts as a
//! summer one with the bright middle of the Milky Way high at midnight; `StarField` turns it on through the year.

use super::deep_sky_catalogue::DeepSkyCatalogue;
use pc_assets::{AssetError, Assets, decode_png};
use pc_core::JavaRandom;
use pc_core::java::round_f32;
use std::sync::LazyLock;

/// Why the sky's data could not be read.
#[derive(Debug, thiserror::Error)]
pub enum SkyDataError {
    #[error(transparent)]
    Asset(#[from] AssetError),
    #[error("the sky's data ends too soon")]
    Truncated,
    #[error("{0}")]
    Format(String),
}

/// Sprite kinds, as the star shaders draw them: a big sparkle, a cross with dim corners, a cross, one pixel, and one
/// steady pixel of the Milky Way's grain.
pub const GREAT: u8 = 0;
pub const BRIGHT: u8 = 1;
pub const SHINING: u8 = 2;
pub const POINT: u8 = 3;
pub const GLOW: u8 = 4;
/// The Milky Way's map: a quarter of a degree a pixel, the top row 60 degrees north of the galaxy's plane, the middle
/// column towards its centre.
pub const MAP_WIDTH: usize = 1440;
pub const MAP_HEIGHT: usize = 480;
pub const MAP_LATITUDE: f32 = 60.0;
/// How bright the Milky Way is drawn, against the photo its map is from.
pub const MILKY_WAY: f32 = 0.75;
/// The share of the Milky Way's light drawn as single pixels; the rest is its glow.
pub const GRAIN: f32 = 0.3;
/// Where the sun stands among the stars, in degrees of right ascension.
const SUN_RIGHT_ASCENSION: f64 = 86.4;
/// The faintest stars drawn.
const FAINTEST: f32 = 8.0;
/// The sky's pixels to a degree at the normal field of view, 540 of them over 70 degrees: how many a cell of the map
/// covers.
const PIXELS_PER_DEGREE: f32 = 540.0 / 70.0;
/// Colour indexes, and the colour of a star of each: blue-white through white and yellow to orange and red.
const COLOR_INDEXES: [f32; 14] = [-0.33, -0.15, 0.0, 0.15, 0.3, 0.45, 0.6, 0.8, 1.0, 1.2, 1.4, 1.6, 1.85, 2.05];
#[rustfmt::skip]
const COLORS: [f32; 42] = [
    0.61, 0.69, 1.0, 0.7, 0.77, 1.0, 0.8, 0.85, 1.0, 0.9, 0.92, 1.0, 0.97, 0.97, 1.0, 1.0, 0.97, 0.92, 1.0, 0.94, 0.84,
    1.0, 0.89, 0.75, 1.0, 0.85, 0.66, 1.0, 0.8, 0.58, 1.0, 0.76, 0.51, 1.0, 0.71, 0.44, 1.0, 0.65, 0.37, 1.0, 0.61, 0.33,
];

/// From the sRGB curve the map is stored with to its values.
pub(crate) static FROM_SRGB: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let e = i as f64 / 255.0;
        (if e <= 0.04045 { e / 12.92 } else { ((e + 0.055) / 1.055).powf(2.4) }) as f32
    })
});

#[derive(Clone, Debug)]
pub struct StarCatalogue {
    /// Each point's direction, a unit vector.
    pub directions: Vec<[f32; 3]>,
    /// Each point's colour and brightness, as bytes.
    pub colors: Vec<[u8; 4]>,
    /// Each point's look: sprite kind, faintness, and the phase and speed of its twinkling.
    pub looks: Vec<[u8; 4]>,
    /// The Milky Way's map as it is stored: red, green and blue bytes on the sRGB curve, the top row first.
    pub milky_way: Vec<u8>,
    /// The galaxy's frame: towards its centre, towards longitude 90 degrees (Cygnus), and its north pole.
    pub centre: [f64; 3],
    pub side: [f64; 3],
    pub pole: [f64; 3],
    pub deep_sky: DeepSkyCatalogue,
    random: JavaRandom,
    color: [f32; 3],
}

impl StarCatalogue {
    /// Reads and works out the whole sky: a moment's work, best done on another thread.
    pub fn read(assets: &Assets) -> Result<Self, SkyDataError> {
        // The middle of the galaxy and its north pole, as the IAU defines them (J2000).
        let centre = equatorial(17.7603, -28.936);
        let pole = equatorial(12.8573, 27.128);
        let side = [
            pole[1] * centre[2] - pole[2] * centre[1],
            pole[2] * centre[0] - pole[0] * centre[2],
            pole[0] * centre[1] - pole[1] * centre[0],
        ];
        let mut catalogue = Self {
            directions: Vec::with_capacity(300_000),
            colors: Vec::with_capacity(300_000),
            looks: Vec::with_capacity(300_000),
            milky_way: Vec::new(),
            centre,
            side,
            pole,
            deep_sky: DeepSkyCatalogue::default(),
            random: JavaRandom::new(1572),
            color: [0.0; 3],
        };
        catalogue.read_stars(&assets.read_bytes("sky/stars.dat")?)?;
        catalogue.read_milky_way(assets)?;
        catalogue.deep_sky = DeepSkyCatalogue::read(assets, true)?;
        catalogue.milky_way_grain();
        Ok(catalogue)
    }

    /// How many points there are: the stars, then the Milky Way's grain.
    pub fn count(&self) -> usize {
        self.directions.len()
    }

    /// The direction of a galactic longitude and latitude given by their cosines and sines.
    fn galactic(&self, cl: f64, sl: f64, cb: f64, sb: f64) -> [f64; 3] {
        std::array::from_fn(|i| cb * (cl * self.centre[i] + sl * self.side[i]) + sb * self.pole[i])
    }

    /// The stars, brightest first: right ascension and declination in degrees, magnitude V times 100, and colour index
    /// B-V times 1000 (or none).
    fn read_stars(&mut self, bytes: &[u8]) -> Result<(), SkyDataError> {
        let mut at = 0;
        let mut take = |n: usize| -> Result<&[u8], SkyDataError> {
            let slice = bytes.get(at..at + n).ok_or(SkyDataError::Truncated)?;
            at += n;
            Ok(slice)
        };
        let stars = i32::from_be_bytes(take(4)?.try_into().expect("4 bytes"));
        for _ in 0..stars {
            let right_ascension = f32::from_be_bytes(take(4)?.try_into().expect("4 bytes"));
            let declination = f32::from_be_bytes(take(4)?.try_into().expect("4 bytes"));
            let magnitude = i16::from_be_bytes(take(2)?.try_into().expect("2 bytes")) as f32 / 100.0;
            let index = i16::from_be_bytes(take(2)?.try_into().expect("2 bytes"));
            if magnitude > FAINTEST {
                break;
            }
            let v = equatorial(right_ascension as f64 / 15.0, declination as f64);
            // Faint stars show less of their colour, as they do to the eye.
            let pale = 0.1 + 0.35 * clamp((magnitude - 2.0) / 5.0);
            let color_index = if index == i16::MIN { 0.6 } else { index as f32 / 1000.0 };
            self.add_star(&v, magnitude, color_index, pale);
        }
        Ok(())
    }

    /// A star of a magnitude and colour index, its colour paled towards white by a share.
    fn add_star(&mut self, dir: &[f64; 3], magnitude: f32, color_index: f32, pale: f32) {
        let kind = if magnitude < 0.5 {
            GREAT
        } else if magnitude < 1.5 {
            BRIGHT
        } else if magnitude < 2.5 {
            SHINING
        } else {
            POINT
        };
        let brightness = if kind == POINT { brightness_of(magnitude).min(0.95) } else { 1.0 };
        self.color_of(color_index, pale);
        let [r, g, b] = self.color;
        self.add(dir, r, g, b, brightness, kind, clamp((magnitude + 1.5) / 8.0));
    }

    /// Puts the colour of a star of a colour index into `color`, paled towards white by a share.
    fn color_of(&mut self, color_index: f32, pale: f32) {
        let x = &COLOR_INDEXES;
        let mut i = 0;
        while i < x.len() - 2 && color_index > x[i + 1] {
            i += 1;
        }
        let t = clamp((color_index - x[i]) / (x[i + 1] - x[i]));
        for k in 0..3 {
            let value = COLORS[i * 3 + k] + (COLORS[i * 3 + 3 + k] - COLORS[i * 3 + k]) * t;
            self.color[k] = value + (1.0 - value) * pale;
        }
    }

    /// Adds one point: its direction (made a unit vector), colour, brightness (0 to 1 as a pixel), sprite kind, and how
    /// faint it is (0 for the brightest, 1 for the faintest), which sets how dark the sky must be for it to come out.
    fn add(&mut self, dir: &[f64; 3], r: f32, g: f32, b: f32, brightness: f32, kind: u8, faint: f32) {
        let length = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        self.directions.push([(dir[0] / length) as f32, (dir[1] / length) as f32, (dir[2] / length) as f32]);
        self.colors.push([to_byte(r), to_byte(g), to_byte(b), to_byte(brightness)]);
        // Kind, faintness, and the phase and speed of its twinkling.
        let phase = self.random.next_int_bounded(256) as u8;
        let speed = self.random.next_int_bounded(256) as u8;
        self.looks.push([kind, to_byte(faint), phase, speed]);
    }

    fn read_milky_way(&mut self, assets: &Assets) -> Result<(), SkyDataError> {
        let (width, height, rgb) = read_rgb(assets, "sky/milky_way.png")?;
        if width != MAP_WIDTH || height != MAP_HEIGHT {
            return Err(SkyDataError::Format(format!(
                "sky/milky_way.png is not a {MAP_WIDTH} by {MAP_HEIGHT} picture"
            )));
        }
        self.milky_way = rgb;
        Ok(())
    }

    /// The Milky Way's grain: its share of the light of each cell of the map, as single pixels scattered over the
    /// cell. They are brighter where it is bright, and thicker yet, so that its bright clouds are crowded with them
    /// while its faint edges hold only a few; their colour is the cell's, with a little of a star's own.
    fn milky_way_grain(&mut self) {
        let cell_pixels = (0.25 * PIXELS_PER_DEGREE) * (0.25 * PIXELS_PER_DEGREE);
        let from_srgb = &*FROM_SRGB;
        for y in 0..MAP_HEIGHT {
            let north = (MAP_LATITUDE as f64 - y as f64 * 0.25).to_radians();
            let south = (MAP_LATITUDE as f64 - (y + 1) as f64 * 0.25).to_radians();
            let area = cell_pixels * ((north + south) * 0.5).cos() as f32;
            for x in 0..MAP_WIDTH {
                let i = (y * MAP_WIDTH + x) * 3;
                let r = from_srgb[self.milky_way[i] as usize];
                let g = from_srgb[self.milky_way[i + 1] as usize];
                let b = from_srgb[self.milky_way[i + 2] as usize];
                let light = (0.2126 * r + 0.7152 * g + 0.0722 * b) * MILKY_WAY;
                if light < 0.001 {
                    continue;
                }
                let each = 0.05 + 0.5 * (light as f64).sqrt() as f32;
                let points = GRAIN * light * area / each;
                let whole = points as i32;
                let n = whole + if self.random.next_float() < points - whole as f32 { 1 } else { 0 };
                let most = r.max(g.max(b));
                // Faint cells' colours are mostly noise, so their grain is near white.
                let hue = clamp(light / 0.03);
                for _ in 0..n {
                    let l = (180.0 - (x as f64 + self.random.next_double()) * 0.25).to_radians();
                    let sb = south.sin() + (north.sin() - south.sin()) * self.random.next_double();
                    let v = self.galactic(l.cos(), l.sin(), (1.0 - sb * sb).sqrt(), sb);
                    let color_index = (0.6 + self.random.next_gaussian() * 0.3) as f32;
                    self.color_of(color_index, 0.7);
                    let brightness = each * (0.6 + 0.8 * self.random.next_float());
                    let [cr, cg, cb] = self.color;
                    self.add(
                        &v,
                        cr * lerp(1.0, r / most, hue),
                        cg * lerp(1.0, g / most, hue),
                        cb * lerp(1.0, b / most, hue),
                        brightness,
                        GLOW,
                        1.0,
                    );
                }
            }
        }
    }
}

/// The direction of a right ascension (hours) and declination (degrees), in the frame that turns with the sun.
pub fn equatorial(right_ascension: f64, declination: f64) -> [f64; 3] {
    let a = (right_ascension * 15.0 - SUN_RIGHT_ASCENSION).to_radians();
    let d = declination.to_radians();
    [-d.sin(), d.cos() * a.cos(), -d.cos() * a.sin()]
}

/// The directions east (of increasing right ascension) and north from a right ascension (hours) and declination
/// (degrees), along the sky, in the frame that turns with the sun: six numbers, east then north.
pub fn east_and_north(right_ascension: f64, declination: f64) -> [f64; 6] {
    let a = (right_ascension * 15.0 - SUN_RIGHT_ASCENSION).to_radians();
    let d = declination.to_radians();
    [0.0, -a.sin(), -a.cos(), -d.cos(), -d.sin() * a.cos(), d.sin() * a.sin()]
}

/// How bright a star of a magnitude is as one pixel: full at magnitude 2.5, and only a little more than half as bright
/// for each magnitude on, where the light is two and a half times less. The eye sees the faint stars so, brighter than
/// their light would make them, and the screen has few shades for them besides.
fn brightness_of(magnitude: f32) -> f32 {
    10.0f64.powf(-0.2 * (magnitude as f64 - 2.5)) as f32
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn clamp(v: f32) -> f32 {
    if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

/// `(byte)Math.round(clamp(v) * 255.0F)`.
fn to_byte(v: f32) -> u8 {
    round_f32(clamp(v) * 255.0) as u8
}

/// A PNG of the sky's data as red, green and blue bytes, the top row first: its width, height and pixels.
pub(crate) fn read_rgb(assets: &Assets, path: &str) -> Result<(usize, usize, Vec<u8>), SkyDataError> {
    let image = decode_png(path, &assets.read_bytes(path)?)?;
    let rgb = image.pixels.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    Ok((image.width as usize, image.height as usize, rgb))
}
