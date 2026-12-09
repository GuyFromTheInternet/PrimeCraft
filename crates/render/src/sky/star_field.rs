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

use super::atmosphere::Atmosphere;
use super::deep_sky_catalogue::{DeepSkyCatalogue, KINDS, LARGE, SMALL, Thing};
use super::sky_pass::{DEEP_STRIDE, STAR_STRIDE, SkyPass, SkyProgram, SkyUniforms, mat3, picture_sampler};
use super::star_catalogue::{
    FROM_SRGB, GRAIN, MAP_HEIGHT, MAP_WIDTH, MILKY_WAY, SkyDataError, StarCatalogue, east_and_north, equatorial,
};
use crate::gpu::{RenderSystem, matrix};
use glam::Mat4;
use pc_assets::Assets;
use std::sync::LazyLock;
use std::thread::JoinHandle;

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

/// The sky made ready for the graphics card on the catalogue's thread.
struct Prepared {
    count: u32,
    /// [`STAR_STRIDE`] bytes a star: its direction, colour and brightness, and look.
    stars: Vec<u8>,
    /// The Milky Way's map, RGBA on the sRGB curve.
    map: Vec<u8>,
    galaxy: [f32; 9],
    deep: Vec<f32>,
    small_drawn: u32,
    large_drawn: u32,
    small: Pictures,
    large: Pictures,
}

/// A texture array's pictures, RGBA on the sRGB curve, every level of detail down to one pixel.
struct Pictures {
    size: u32,
    count: u32,
    levels: Vec<Vec<u8>>,
}

/// The sky on the graphics card.
struct Uploaded {
    stars: wgpu::Buffer,
    count: u32,
    map: wgpu::BindGroup,
    galaxy: [f32; 9],
    deep: wgpu::Buffer,
    small_drawn: u32,
    large_drawn: u32,
    small: Option<wgpu::BindGroup>,
    large: Option<wgpu::BindGroup>,
}

enum State {
    Reading(JoinHandle<Result<Prepared, SkyDataError>>),
    Ready(Box<Uploaded>),
    Failed,
}

/// The stars, the Milky Way and the deep sky on the graphics card; see the module documentation.
pub struct StarField {
    state: State,
    uniforms: SkyUniforms,
}

impl StarField {
    /// Starts reading the catalogue on another thread; nothing is drawn until it is ready.
    pub fn new(assets: &Assets) -> Self {
        let assets = assets.clone();
        let state = match std::thread::Builder::new().name("star catalogue".into()).spawn(move || prepare(&assets)) {
            Ok(handle) => State::Reading(handle),
            Err(e) => {
                tracing::error!("could not start reading the star catalogue: {e}");
                State::Failed
            }
        };
        Self { state, uniforms: SkyUniforms::new() }
    }

    /// Whether the catalogue is on the graphics card.
    pub fn is_ready(&self) -> bool {
        matches!(self.state, State::Ready(_))
    }

    /// Waits for the catalogue and uploads it, for pictures that must show the stars from the first frame. False if
    /// it could not be read.
    pub fn wait(&mut self, pass: &SkyPass) -> bool {
        self.take_catalogue(pass, true);
        self.is_ready()
    }

    /// Uploads the catalogue once its thread is done (or, waiting, at once).
    fn take_catalogue(&mut self, pass: &SkyPass, wait: bool) {
        let State::Reading(handle) = &self.state else { return };
        if !wait && !handle.is_finished() {
            return;
        }
        let State::Reading(handle) = std::mem::replace(&mut self.state, State::Failed) else { unreachable!() };
        match handle.join() {
            Ok(Ok(prepared)) => self.state = State::Ready(Box::new(upload(pass, prepared))),
            Ok(Err(e)) => tracing::error!("could not read the night sky's data: {e}"),
            Err(_) => tracing::error!("reading the night sky's data failed"),
        }
    }

    /// Draws the Milky Way and the stars, added onto the sky. `view_projection` takes directions from the camera
    /// (times 100) to the screen; `turn` is how far the sky has turned with the time of day, in degrees; `moon_reach`
    /// is the moon's half-width as a direction, inside which the sky is hidden behind it.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        rs: &mut RenderSystem,
        pass: &mut SkyPass,
        view_projection: &Mat4,
        turn: f32,
        atm: &Atmosphere,
        moon_reach: f32,
        anaglyph: bool,
        screen_height: u32,
    ) {
        self.take_catalogue(pass, false);
        let State::Ready(field) = &self.state else { return };

        let year = rotation_x(atm.star_drift);
        let day = rotation_x(turn);
        let star_day = rotation_x(star_turn(turn));
        let pixel = 1.0f32.max(pc_core::java::round_f32(screen_height as f32 / 540.0) as f32);
        let moon_wash = 0.35 * atm.moon_light * atm.night;
        let anaglyph = if anaglyph { 1.0 } else { 0.0 };

        let u = &mut self.uniforms;
        let mut inverse = *view_projection;
        matrix::invert(&mut inverse);
        u.inverse = inverse.to_cols_array();
        u.galactic = mat3(&galactic_from_world(&field.galaxy, &star_day, &year));
        u.day = mat3(&day);
        u.sky = [atm.stars, moon_wash, moon_reach, atm.time];
        u.params = [pixel, MILKY_WAY * (1.0 - GRAIN), anaglyph, 0.0];
        pass.draw(rs, SkyProgram::MilkyWay, u, Some(&field.map), 3, None);

        u.matrix = view_projection.to_cols_array();
        u.year = mat3(&year);
        u.stars = mat3(&star_day);
        if let (Some(small), true) = (&field.small, field.small_drawn > 0) {
            u.params[1] = SMALL as f32;
            pass.draw(rs, SkyProgram::DeepSky, u, Some(small), 4, Some((&field.deep, 0..field.small_drawn)));
        }
        if let (Some(large), true) = (&field.large, field.large_drawn > 0) {
            u.params[1] = LARGE as f32;
            let range = field.small_drawn..field.small_drawn + field.large_drawn;
            pass.draw(rs, SkyProgram::DeepSky, u, Some(large), 4, Some((&field.deep, range)));
        }

        if field.count > 0 {
            pass.draw(rs, SkyProgram::Stars, u, None, 4, Some((&field.stars, 0..field.count)));
        }
    }
}

/// Reads the catalogue and lays it out for the graphics card: on the catalogue's thread.
fn prepare(assets: &Assets) -> Result<Prepared, SkyDataError> {
    let started = std::time::Instant::now();
    let catalogue = StarCatalogue::read(assets)?;
    let count = catalogue.count();
    let mut stars = Vec::with_capacity(count * STAR_STRIDE as usize);
    for i in 0..count {
        stars.extend_from_slice(bytemuck::bytes_of(&catalogue.directions[i]));
        stars.extend_from_slice(&catalogue.colors[i]);
        stars.extend_from_slice(&catalogue.looks[i]);
    }
    let map = catalogue.milky_way.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    let mut galaxy = [0.0f32; 9];
    for k in 0..3 {
        galaxy[k] = catalogue.centre[k] as f32;
        galaxy[3 + k] = catalogue.side[k] as f32;
        galaxy[6 + k] = catalogue.pole[k] as f32;
    }
    let deep_sky = &catalogue.deep_sky;
    let (deep, small_drawn) = deep_sky_instances(deep_sky);
    let drawn = deep.len() / DEEP_FLOATS;
    let prepared = Prepared {
        count: count as u32,
        stars,
        map,
        galaxy,
        small_drawn: small_drawn as u32,
        large_drawn: (drawn - small_drawn) as u32,
        deep,
        small: pictures(&deep_sky.small, SMALL, deep_sky.small_count),
        large: pictures(&deep_sky.large, LARGE, deep_sky.large_count),
    };
    tracing::info!("the night sky: {count} points, {drawn} deep sky pictures, ready in {:?}", started.elapsed());
    Ok(prepared)
}

/// The pictures as RGBA, with every smaller level of detail worked out down to one pixel, each pixel the mean of the
/// light of the four under it (as OpenGL makes the levels of an sRGB texture: in light, not in its stored values).
fn pictures(rgb: &[u8], size: usize, count: usize) -> Pictures {
    let levels = 1 + size.trailing_zeros() as usize;
    let mut out: Vec<Vec<u8>> = (0..levels).map(|l| Vec::with_capacity((size >> l).pow(2) * 4 * count)).collect();
    let from_srgb = &*FROM_SRGB;
    let mut light = vec![0.0f32; size * size * 3];
    let mut smaller = vec![0.0f32; size * size * 3];
    for picture in rgb.chunks_exact(size * size * 3).take(count) {
        out[0].extend(picture.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]));
        for (l, &b) in light.iter_mut().zip(picture) {
            *l = from_srgb[b as usize];
        }
        let mut width = size;
        for level in out.iter_mut().skip(1) {
            let half = width / 2;
            for y in 0..half {
                for x in 0..half {
                    for c in 0..3 {
                        let at = |xx: usize, yy: usize| light[(yy * width + xx) * 3 + c];
                        smaller[(y * half + x) * 3 + c] =
                            (at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1))
                                * 0.25;
                    }
                }
            }
            let used = half * half * 3;
            light[..used].copy_from_slice(&smaller[..used]);
            level
                .extend(light[..used].chunks_exact(3).flat_map(|p| [to_srgb(p[0]), to_srgb(p[1]), to_srgb(p[2]), 255]));
            width = half;
        }
    }
    Pictures { size: size as u32, count: count as u32, levels: out }
}

/// Light back onto the sRGB curve, as a byte.
fn to_srgb(light: f32) -> u8 {
    let l = light.clamp(0.0, 1.0);
    let v = if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 };
    (v * 255.0 + 0.5) as u8
}

/// Puts the prepared sky on the graphics card.
fn upload(pass: &SkyPass, prepared: Prepared) -> Uploaded {
    let (device, queue) = (pass.device(), pass.queue());
    let buffer = |label: &str, bytes: &[u8], stride: u64| {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: (bytes.len() as u64).max(stride),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !bytes.is_empty() {
            queue.write_buffer(&buffer, 0, bytes);
        }
        buffer
    };
    let stars = buffer("stars", &prepared.stars, STAR_STRIDE);
    let deep = buffer("deep sky", bytemuck::cast_slice(&prepared.deep), DEEP_STRIDE);

    // The map is stored on the sRGB curve, so the graphics card reads it back as the light it holds.
    let map_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("milky way"),
        size: wgpu::Extent3d { width: MAP_WIDTH as u32, height: MAP_HEIGHT as u32, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        map_texture.as_image_copy(),
        &prepared.map,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(MAP_WIDTH as u32 * 4),
            rows_per_image: Some(MAP_HEIGHT as u32),
        },
        map_texture.size(),
    );
    let map_view = map_texture.create_view(&wgpu::TextureViewDescriptor::default());
    let map_sampler = picture_sampler(device, true, false);
    let map = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("milky way"),
        layout: &pass.map_layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&map_view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&map_sampler) },
        ],
    });

    let picture_group = |label: &str, pictures: &Pictures| {
        if pictures.count == 0 {
            return None;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: pictures.size, height: pictures.size, depth_or_array_layers: pictures.count },
            mip_level_count: pictures.levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for (level, bytes) in pictures.levels.iter().enumerate() {
            let size = (pictures.size >> level).max(1);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytes,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size * 4), rows_per_image: Some(size) },
                wgpu::Extent3d { width: size, height: size, depth_or_array_layers: pictures.count },
            );
        }
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        // The Java clamped to a black border; the pictures are black at their edges, so clamping to them is the same.
        let sampler = picture_sampler(device, false, true);
        Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &pass.array_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        }))
    };
    let small = picture_group("deep sky, small pictures", &prepared.small);
    let large = picture_group("deep sky, large pictures", &prepared.large);
    Uploaded {
        stars,
        count: prepared.count,
        map,
        galaxy: prepared.galaxy,
        deep,
        small_drawn: prepared.small_drawn,
        large_drawn: prepared.large_drawn,
        small,
        large,
    }
}
