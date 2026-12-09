//! The sky (Java: `SkyRenderer`).
//!
//! - A dome worked out for every pixel by the shaders (`sky/dome.wgsl`, from the colours in `atmosphere.wgsl`): deep
//!   blue overhead and pale at the horizon, golden and pink at sunrise and sunset, violet at dusk, black-blue at night.
//! - The sun, made in code rather than from a texture (`sky/sun.wgsl`): a square glowing with light that spreads
//!   smoothly out from it, the same all round, warm as it sinks.
//! - The moon going through its eight phases, made by the same shader from its picture, with a faint glow of its own.
//!   Both leave their light to the bloom.
//! - The stars and the Milky Way where they really are ([`StarField`]).
//! - Shooting stars, the aurora over cold lands on clear nights, and a rainbow opposite the sun after rain.
//!
//! Directions are relative to the camera, with the world's axes. The sun and the moon move round the x axis, rising
//! towards -z and setting towards +z, as in b1.7.3, and the stars turn the same way, slowly in the night.
//!
//! The moon's picture (`terrain/moon`) is b1.7.3's, so it is only drawn from the player's own pack or the reference
//! textures; otherwise a placeholder of its own is drawn in its place ([`placeholder_moon`]).

use super::atmosphere::Atmosphere;
use super::sky_math::{mix, smooth};
use super::sky_pass::{SkyPass, SkyProgram, SkyUniforms};
use super::star_field::StarField;
use super::{SkyLevel, SkyOptions};
use crate::gpu::{GpuError, Mode, RenderSystem, matrix};
use crate::tesselator::Tesselator;
use crate::textures::{TextureId, Textures};
use pc_assets::{Assets, RgbaImage};
use pc_core::mth;
use std::f32::consts::PI;

/// Half the width of the sun's square at 100 blocks: as big as the white of b1.7.3's sun.
const SUN_FACE: f32 = 7.5;
/// How far the sun's light spreads from its square, with the sun high; further as it sinks.
const SUN_REACH: f32 = 50.0;
/// Half the width of the moon's face, which is 8 of the 32 pixels of b1.7.3's 40-wide moon, at 100 blocks.
const MOON_FACE: f32 = 5.0;
const MOON_REACH: f32 = 22.0;
/// How much of the sun's light, and of the moon's at night, goes to the bloom.
const SUN_BLOOM: f32 = 1.5;
const MOON_BLOOM: f32 = 0.8;
// The aurora's curtains: where each is centred (radians round from -x), how far it reaches either way, how high its
// foot is (radians above the horizon) and how bright it is. Each is drawn in AURORA_STEPS columns.
const AURORA_CENTRES: [f32; 3] = [-0.55, 0.05, 0.62];
const AURORA_SPANS: [f32; 3] = [0.7, 0.85, 0.6];
const AURORA_FEET: [f32; 3] = [0.15, 0.11, 0.18];
const AURORA_STRENGTHS: [f32; 3] = [0.75, 1.0, 0.55];
const AURORA_STEPS: i32 = 120;
/// Up a curtain: where its colours change, as fractions of its height, and the colour there with its brightness.
const AURORA_HEIGHTS: [f32; 4] = [0.0, 0.15, 0.5, 1.0];
const AURORA_COLORS: [[f32; 4]; 4] =
    [[0.1, 0.55, 0.3, 0.0], [0.25, 1.0, 0.5, 1.0], [0.22, 0.8, 0.7, 0.5], [0.55, 0.2, 0.85, 0.0]];
/// A rainbow's colours from violet to red: violet, blue, green, yellow, orange, red.
const RAINBOW: [[f32; 3]; 6] =
    [[0.45, 0.25, 0.8], [0.25, 0.4, 1.0], [0.3, 0.85, 0.45], [1.0, 0.9, 0.35], [1.0, 0.55, 0.2], [1.0, 0.2, 0.15]];

// OpenGL's blend factors, as the Java passed them.
const GL_ONE: i32 = 1;
const GL_SRC_ALPHA: i32 = 770;
const GL_ONE_MINUS_SRC_ALPHA: i32 = 771;
const GL_ONE_MINUS_DST_COLOR: i32 = 775;

/// The moon's picture.
const MOON: &str = "terrain/moon";

pub struct SkyRenderer {
    pass: SkyPass,
    stars: StarField,
    tesselator: Tesselator,
    uniforms: SkyUniforms,
    moon: Option<TextureId>,
}

impl SkyRenderer {
    /// Builds the sky's programs and starts reading the star catalogue on another thread.
    pub fn new(rs: &mut RenderSystem, assets: &Assets) -> Result<Self, GpuError> {
        Ok(Self {
            pass: SkyPass::new(rs, assets)?,
            stars: StarField::new(assets),
            tesselator: Tesselator::new(),
            uniforms: SkyUniforms::new(),
            moon: None,
        })
    }

    /// Waits for the star catalogue, for pictures that must show the stars from the first frame. False if it could
    /// not be read.
    pub fn wait_for_stars(&mut self) -> bool {
        self.stars.wait(&self.pass)
    }

    pub fn stars_ready(&self) -> bool {
        self.stars.is_ready()
    }

    /// Draws the sky into the bound target at partial tick `a`, for a screen `screen_height` pixels high.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        atm: &Atmosphere,
        level: &dyn SkyLevel,
        options: &SkyOptions,
        a: f32,
        screen_height: u32,
    ) {
        if level.dimension().foggy {
            return;
        }

        let anaglyph = options.anaglyph3d;
        rs.depth_mask(false);
        rs.disable_depth_test();
        rs.disable_cull();
        rs.disable_fog();
        rs.disable_texture();
        rs.disable_alpha_test();
        rs.disable_blend();
        rs.disable_lighting();
        self.render_dome(rs, false, anaglyph);
        // Everything else here is far away, so only directions matter: shrink it to fit within the far plane, which
        // the two shortest view distances bring closer than the sky's 100 blocks.
        let far = (256 >> options.view_distance) as f32 * 2.0;
        let fit = (far * 0.85 / 110.0).min(1.0);
        rs.push_matrix();
        rs.scale(fit, fit, fit);
        rs.enable_blend();
        rs.blend_func_gl(GL_SRC_ALPHA, GL_ONE);
        let clear = 1.0 - atm.rain;
        if atm.rainbow > 0.01 {
            self.render_rainbow(rs, atm, anaglyph);
        }

        if atm.aurora > 0.01 && clear > 0.0 {
            self.render_aurora(rs, atm, clear, anaglyph);
        }

        if !atm.get_shooting_stars().is_empty() {
            self.render_shooting_stars(rs, atm, a, anaglyph, screen_height);
        }

        let turn = level.get_time_of_day(a) * 360.0;
        if atm.stars > 0.0 {
            let matrix = *rs.get_projection() * *rs.get_model_view();
            let moon_reach = (MOON_FACE + 0.3) / 100.0;
            self.stars.render(rs, &mut self.pass, &matrix, turn, atm, moon_reach, anaglyph, screen_height);
        }

        rs.push_matrix();
        rs.rotate(turn, 1.0, 0.0, 0.0);
        self.render_moon(rs, textures, atm, clear, anaglyph);
        self.render_sun(rs, atm, clear, anaglyph);
        rs.pop_matrix();
        rs.pop_matrix();
        rs.blend_func_gl(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
        self.render_dome(rs, true, anaglyph);
        rs.color(1.0, 1.0, 1.0, 1.0);
        rs.disable_blend();
        rs.enable_alpha_test();
        rs.enable_texture();
        rs.enable_fog();
        rs.enable_cull();
        rs.enable_depth_test();
        rs.depth_mask(true);
    }

    /// The sky's dome over the whole screen; or, as the cover, once more over what of the sun, the moon and the stars
    /// has gone below the horizon, blended on by its alpha.
    fn render_dome(&mut self, rs: &mut RenderSystem, cover: bool, anaglyph: bool) {
        let u = &mut self.uniforms;
        let mut inverse = *rs.get_projection();
        matrix::invert(&mut inverse);
        u.inverse = inverse.to_cols_array();
        u.params = [0.0, 0.0, flag(anaglyph), flag(cover)];
        self.pass.draw(rs, SkyProgram::Dome, u, None, 3, None);
    }

    /// The sun: a square glowing with its colour (white high up, golden and then orange as it sinks), its light
    /// spreading smoothly out from it into the haze round it, further as it sinks, and blooming. Laid on as light falls
    /// on things (a screen blend), so the glow brightens the sky without washing the square's edges out. Rain clouds
    /// hide it nearly all.
    fn render_sun(&mut self, rs: &mut RenderSystem, atm: &Atmosphere, clear: f32, anaglyph: bool) {
        let through = 0.15 + 0.85 * clear;
        let low = 1.0 - smooth(0.0, 0.5, atm.sun_height);
        let reach = SUN_REACH * (1.0 + low * 0.4);
        let sun = atm.sun_color;
        let halo = atm.halo;
        let strength = atm.halo_strength * through * (1.0 + low * 0.3);
        self.use_body(rs, 100.0, SUN_FACE + reach);
        let u = &mut self.uniforms;
        u.face = uniform_color(sun[0] * through, sun[1] * through, sun[2] * through, SUN_FACE, anaglyph);
        u.glow = uniform_color(halo[0], halo[1], halo[2], reach, anaglyph);
        u.glow_near = uniform_color(
            mix(sun[0], halo[0], 0.4),
            mix(sun[1], halo[1], 0.4),
            mix(sun[2], halo[2], 0.4),
            strength,
            anaglyph,
        );
        u.moon = [0.0; 4];
        u.place[2] = SUN_BLOOM;
        rs.blend_func_gl(GL_ONE_MINUS_DST_COLOR, GL_ONE);
        let picture = rs.white().bind_group.clone();
        self.pass.draw(rs, SkyProgram::Sun, &self.uniforms, Some(&picture), 4, None);
        rs.blend_func_gl(GL_SRC_ALPHA, GL_ONE);
    }

    /// The moon in its phase: each of the eight by eight pixels of its picture lit or in shadow, as on a ball lit from
    /// the side by the turning of the month, with a faint glow round it and, at night, a bloom. Added onto the sky, as
    /// b1.7.3 drew it: the glow only shows at night, against a dark sky. The shadowed part still hides the stars behind
    /// it (StarField).
    fn render_moon(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        atm: &Atmosphere,
        clear: f32,
        anaglyph: bool,
    ) {
        let through = 0.1 + 0.9 * clear;
        let angle = atm.moon_phase as f32 * PI / 4.0;
        self.use_body(rs, -100.0, MOON_FACE + MOON_REACH);
        let moon = *self.moon.get_or_insert_with(|| {
            if textures.assets().texture_origin(MOON).is_some() {
                textures.load_texture("/terrain/moon.png")
            } else {
                textures.get_texture(placeholder_moon())
            }
        });
        let picture = match textures.material(moon) {
            Some(material) => material.bind_group.clone(),
            None => rs.white().bind_group.clone(),
        };
        let u = &mut self.uniforms;
        u.face = uniform_color(through, through, through, MOON_FACE, anaglyph);
        u.glow = uniform_color(0.5, 0.62, 1.0, MOON_REACH, anaglyph);
        u.glow_near = uniform_color(0.75, 0.82, 1.0, 0.35 * atm.moon_light * atm.night * through, anaglyph);
        u.moon = [1.0, mth::sin(angle), mth::cos(angle), 0.0];
        u.place[2] = MOON_BLOOM * atm.night;
        self.pass.draw(rs, SkyProgram::Sun, &self.uniforms, Some(&picture), 4, None);
    }

    /// Readies the uniforms the sun and the moon are made by (`sky/sun.wgsl`), to draw a square straight above the
    /// middle of the sky (or below it, at a negative height) in the frame that turns with them, as wide as its glow
    /// reaches.
    fn use_body(&mut self, rs: &RenderSystem, height: f32, half_width: f32) {
        let u = &mut self.uniforms;
        u.matrix = (*rs.get_projection() * *rs.get_model_view()).to_cols_array();
        u.place = [height, half_width, 0.0, 0.0];
        u.params[3] = 0.0;
    }

    fn render_shooting_stars(
        &mut self,
        rs: &mut RenderSystem,
        atm: &Atmosphere,
        a: f32,
        anaglyph: bool,
        screen_height: u32,
    ) {
        let clear = (1.0 - atm.rain) * atm.night;
        // About as wide on any screen: two pixels at 480 lines.
        rs.line_width(1.5f32.max(screen_height as f32 / 240.0));
        let t = &mut self.tesselator;
        t.begin_mode(Mode::Lines);

        for star in atm.get_shooting_stars() {
            let age = star.age as f32 + a;
            let fade = mth::sin((age / star.life as f32).min(1.0) * PI) * star.brightness * clear;
            let hx = star.x + star.dx * age;
            let hy = star.y + star.dy * age;
            let hz = star.z + star.dz * age;
            let tail = age.min(10.0);
            color(t, fade, fade, fade * 0.95, 1.0, anaglyph);
            t.vertex((hx * 100.0) as f64, (hy * 100.0) as f64, (hz * 100.0) as f64);
            color(t, 0.0, 0.0, 0.0, 1.0, anaglyph);
            t.vertex(
                ((hx - star.dx * tail) * 100.0) as f64,
                ((hy - star.dy * tail) * 100.0) as f64,
                ((hz - star.dz * tail) * 100.0) as f64,
            );
        }

        t.end(rs);
        rs.line_width(1.0);
    }

    /// Curtains of the aurora low in the northern sky, towards -x, the pole the stars turn about: rays of green light
    /// rising from a bright foot and fading to violet above, swaying and shimmering slowly.
    fn render_aurora(&mut self, rs: &mut RenderSystem, atm: &Atmosphere, clear: f32, anaglyph: bool) {
        let strength = atm.aurora * clear * atm.night;
        let time = atm.time;
        let t = &mut self.tesselator;

        for k in 0..AURORA_CENTRES.len() {
            let seed = k as f32 * 2.1;
            t.begin();

            for i in 0..AURORA_STEPS {
                let from = aurora_point(i as f32 / AURORA_STEPS as f32, k, seed, time, strength);
                let to = aurora_point((i + 1) as f32 / AURORA_STEPS as f32, k, seed, time, strength);

                for band in 0..AURORA_HEIGHTS.len() - 1 {
                    aurora_vertex(t, &from, AURORA_HEIGHTS[band], &AURORA_COLORS[band], anaglyph);
                    aurora_vertex(t, &from, AURORA_HEIGHTS[band + 1], &AURORA_COLORS[band + 1], anaglyph);
                    aurora_vertex(t, &to, AURORA_HEIGHTS[band + 1], &AURORA_COLORS[band + 1], anaglyph);
                    aurora_vertex(t, &to, AURORA_HEIGHTS[band], &AURORA_COLORS[band], anaglyph);
                }
            }

            t.end(rs);
        }
    }

    /// A rainbow round the point opposite the sun, as faint as a real one against a clear sky: the main bow, red
    /// outside and violet inside, its colours running into each other and its inner edge fading into a sky a little
    /// brighter inside it, and beyond it a much fainter second bow, its colours the other way round. Some stretches of
    /// it are stronger than others, as the rain it shines in is thicker in some places, and they drift slowly along it.
    fn render_rainbow(&mut self, rs: &mut RenderSystem, atm: &Atmosphere, anaglyph: bool) {
        let anti = [-atm.sun_x, -atm.sun_y, -atm.sun_z];
        // Two directions across the antisolar point: x, and the one at right angles to both.
        let across = [0.0, anti[2], -anti[1]];
        let bow = Bow { anti, across, anaglyph };
        let strength = atm.rainbow * 0.12;
        // How far along the bow its stronger stretches have drifted.
        let drift = atm.time / 9000.0;
        // Its colours over the sky's rather than only added to them, a little of the sky's light taken where it is,
        // so that they show faintly against a bright sky as they do in a real one, rather than as a pale arc.
        rs.blend_func_gl(GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
        let t = &mut self.tesselator;
        t.begin();
        // The main bow: violet at 40.6 degrees from the antisolar point, red at 42.4.
        bow.bow(t, 40.6, 1.8, strength, drift);
        // The second bow: red at 50.4 degrees, violet at 53.5, a third as bright.
        bow.bow(t, 53.5, -3.1, strength * 0.3, drift + 1.7);
        // The sky inside the main bow, lit a little by the light the drops throw back at every angle up to the bow's.
        let white = [1.0, 1.0, 1.0];
        let rings = 12;
        for i in 0..rings {
            let r0 = 40.2 * i as f32 / rings as f32;
            let r1 = 40.2 * (i + 1) as f32 / rings as f32;
            let b0 = inside_glow(r0) * strength * 0.14;
            let b1 = inside_glow(r1) * strength * 0.14;
            bow.ring(t, r0, r1, &white, &white, b0, b1, drift);
        }

        t.end(rs);
        rs.blend_func_gl(GL_SRC_ALPHA, GL_ONE);
    }
}

fn flag(on: bool) -> f32 {
    if on { 1.0 } else { 0.0 }
}

/// A point along the foot of curtain k, s from 0 to 1 along it: its direction, foot, height and brightness.
#[doc(hidden)]
pub fn aurora_point(s: f32, k: usize, seed: f32, time: f32, strength: f32) -> [f32; 4] {
    // Rays: two waves across the curtain that drift against each other, so the bright streaks come and go.
    let rays = (0.5 + 0.5 * mth::sin(s * 97.0 + time * 0.09 + seed * 3.0))
        * (0.5 + 0.5 * mth::sin(s * 41.0 - time * 0.05 + seed * 5.0));
    let ripple = 0.5 + 0.5 * mth::sin(s * 23.0 + time * 0.06 + seed);
    let ends = mth::sqrt(mth::sin(s * PI));
    [
        AURORA_CENTRES[k] + (s * 2.0 - 1.0) * AURORA_SPANS[k] + 0.1 * mth::sin(s * 7.0 + time * 0.011 + seed),
        AURORA_FEET[k] + 0.035 * mth::sin(s * 5.0 + seed + time * 0.004),
        (0.24 + 0.08 * mth::sin(s * 9.0 + time * 0.017 + seed * 1.7)) * (0.8 + 0.45 * rays),
        strength * AURORA_STRENGTHS[k] * ends * (0.2 + 0.45 * ripple * ripple + 0.6 * rays),
    ]
}

fn aurora_vertex(t: &mut Tesselator, p: &[f32; 4], h: f32, c: &[f32; 4], anaglyph: bool) {
    let br = p[3] * c[3];
    color(t, c[0] * br, c[1] * br, c[2] * br, 1.0, anaglyph);
    let e = p[1] + p[2] * h;
    let ce = mth::cos(e);
    t.vertex((-mth::cos(p[0]) * ce * 99.0) as f64, (mth::sin(e) * 99.0) as f64, (mth::sin(p[0]) * ce * 99.0) as f64);
}

/// How bright the sky inside the main bow is lit, 0 to 1, at a distance in degrees from the antisolar point.
fn inside_glow(degrees: f32) -> f32 {
    let f = degrees / 40.2;
    f * f * f * f
}

/// How bright a bow is across it, from 0 at its violet edge to 1 at its red: soft on the violet side, sharp on the red.
fn bow_shape(u: f32) -> f32 {
    smooth(-0.4, 0.35, u) * smooth(1.2, 0.85, u)
}

/// A bow's colour across it, from 0 at its violet edge to 1 at its red, blended smoothly between its colours and a
/// touch paler than pure ones, as the colours of a real bow overlap.
#[doc(hidden)]
pub fn bow_color(u: f32) -> [f32; 3] {
    let f = 0.0f32.max(u.min(1.0)) * (RAINBOW.len() - 1) as f32;
    let i = (f as i32).min(RAINBOW.len() as i32 - 2) as usize;
    let mut s = f - i as f32;
    s = s * s * (3.0 - 2.0 * s);
    let a = RAINBOW[i];
    let b = RAINBOW[i + 1];
    let r = a[0] + (b[0] - a[0]) * s;
    let g = a[1] + (b[1] - a[1]) * s;
    let bl = a[2] + (b[2] - a[2]) * s;
    let grey = (r + g + bl) / 3.0;
    [r + (grey - r) * 0.12, g + (grey - g) * 0.12, bl + (grey - bl) * 0.12]
}

/// How strong a bow is at an angle round the antisolar point: stronger in some stretches than others, 0.35 to 1.
#[doc(hidden)]
pub fn stretch(around: f32, drift: f32) -> f32 {
    let a = 0.5 + 0.5 * mth::sin(around * 2.0 + drift);
    let b = 0.5 + 0.5 * mth::sin(around * 3.0 - drift * 1.3 + 2.1);
    0.35 + 0.65 * (a * 0.65 + b * 0.35)
}

/// The rainbow's frame: the antisolar point, and the direction across it.
struct Bow {
    anti: [f32; 3],
    across: [f32; 3],
    anaglyph: bool,
}

impl Bow {
    /// One bow: from violet at `violet` degrees from the antisolar point to red `width` degrees on (less for a bow
    /// whose red is inside), its colours blended smoothly, the red edge sharper than the violet one, as in a real bow.
    fn bow(&self, t: &mut Tesselator, violet: f32, width: f32, strength: f32, drift: f32) {
        let bands = 20;
        // Past the colours at either edge, the bow fades out: further on the violet side.
        let from = -0.4f32;
        let to = 1.2f32;
        for b in 0..bands {
            let u0 = from + (to - from) * b as f32 / bands as f32;
            let u1 = from + (to - from) * (b + 1) as f32 / bands as f32;
            let c0 = bow_color(u0);
            let c1 = bow_color(u1);
            self.ring(
                t,
                violet + width * u0,
                violet + width * u1,
                &c0,
                &c1,
                bow_shape(u0) * strength,
                bow_shape(u1) * strength,
                drift,
            );
        }
    }

    /// A ring round the antisolar point, from r0 to r1 degrees from it, in colour c0 at r0 and c1 at r1, as bright as
    /// b0 and b1 there, stronger in some stretches round it than others.
    #[allow(clippy::too_many_arguments)]
    fn ring(&self, t: &mut Tesselator, r0: f32, r1: f32, c0: &[f32; 3], c1: &[f32; 3], b0: f32, b1: f32, drift: f32) {
        if b0 <= 0.0 && b1 <= 0.0 {
            return;
        }

        let steps = 96;
        let rad0 = r0 * PI / 180.0;
        let rad1 = r1 * PI / 180.0;
        for i in 0..steps {
            let p0 = i as f32 * PI * 2.0 / steps as f32;
            let p1 = (i + 1) as f32 * PI * 2.0 / steps as f32;
            let s0 = stretch(p0, drift);
            let s1 = stretch(p1, drift);
            self.vertex(t, rad0, p0, c0, b0 * s0);
            self.vertex(t, rad1, p0, c1, b1 * s0);
            self.vertex(t, rad1, p1, c1, b1 * s1);
            self.vertex(t, rad0, p1, c0, b0 * s1);
        }
    }

    fn vertex(&self, t: &mut Tesselator, radius: f32, around: f32, c: &[f32; 3], strength: f32) {
        let [ax, ay, az] = self.anti;
        let e2 = &self.across;
        let cr = mth::cos(radius);
        let sr = mth::sin(radius);
        let ca = mth::cos(around);
        let sa = mth::sin(around);
        let x = ax * cr + (ca + e2[0] * sa) * sr;
        let y = ay * cr + e2[1] * sa * sr;
        let z = az * cr + e2[2] * sa * sr;
        // Only above the ground, fading out towards the horizon. It takes three quarters as much of the sky's light as
        // it gives (the inside glow, being white, adds to it only).
        let br = strength * smooth(-0.02, 0.15, y);
        let takes = if c[0] + c[1] + c[2] >= 2.99 { 0.0 } else { br * 0.75 };
        color(t, c[0] * br, c[1] * br, c[2] * br, takes, self.anaglyph);
        t.vertex((x * 98.0) as f64, (y * 98.0) as f64, (z * 98.0) as f64);
    }
}

/// A colour uniform with a fourth number, mixed for the 3D Anaglyph option if it is on.
fn uniform_color(r: f32, g: f32, b: f32, w: f32, anaglyph: bool) -> [f32; 4] {
    let [r, g, b] = if anaglyph { anaglyph_color(r, g, b) } else { [r, g, b] };
    [r, g, b, w]
}

fn color(t: &mut Tesselator, r: f32, g: f32, b: f32, alpha: f32, anaglyph: bool) {
    let [r, g, b] = if anaglyph { anaglyph_color(r, g, b) } else { [r, g, b] };
    t.color_fa(r.min(1.0), g.min(1.0), b.min(1.0), alpha.min(1.0));
}

/// A colour as the 3D Anaglyph option mixes it.
pub(crate) fn anaglyph_color(r: f32, g: f32, b: f32) -> [f32; 3] {
    [(r * 30.0 + g * 59.0 + b * 11.0) / 100.0, (r * 30.0 + g * 70.0) / 100.0, (r * 30.0 + b * 70.0) / 100.0]
}

/// A moon of the game's own for when b1.7.3's picture is not there: a grey face, eight pixels square in the middle of
/// 32 (where `sky/sun.wgsl` reads the face), with a few darker seas and a bright crater.
pub fn placeholder_moon() -> RgbaImage {
    #[rustfmt::skip]
    const FACE: [&str; 8] = [
        "..+##+..",
        ".+#--#+.",
        "+##--###",
        "#-###+##",
        "##-##--#",
        "+###--#+",
        ".+####+.",
        "..+##+..",
    ];
    let mut pixels = vec![0u8; 32 * 32 * 4];
    for (y, row) in FACE.iter().enumerate() {
        for (x, cell) in row.bytes().enumerate() {
            let grey = match cell {
                b'#' => 214,
                b'+' => 186,
                b'-' => 150,
                _ => 120,
            };
            let at = ((12 + y) * 32 + 12 + x) * 4;
            pixels[at..at + 4].copy_from_slice(&[grey, grey, (grey as u32 * 96 / 100) as u8, 255]);
        }
    }
    RgbaImage { width: 32, height: 32, pixels }
}
