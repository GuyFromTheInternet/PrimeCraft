//! The clouds (Java: `CloudRenderer`): b1.7.3's clouds, coloured by the time of day (gold and pink underneath at
//! sunrise and sunset, grey-blue by moonlight), lit from inside by lightning, carried by the wind, and with a lower,
//! darker deck of storm cloud drifting faster beneath them while it rains.
//!
//! Their picture (`environment/clouds`) is b1.7.3's, so it is only drawn from the player's own pack or the reference
//! textures; otherwise a placeholder of the game's own is drawn in its place ([`placeholder_clouds`]).

use super::atmosphere::Atmosphere;
use super::sky_math::mix;
use super::sky_renderer::anaglyph_color;
use super::{SkyCamera, SkyLevel, SkyOptions};
use crate::gpu::RenderSystem;
use crate::tesselator::Tesselator;
use crate::textures::{TextureId, Textures};
use pc_assets::RgbaImage;
use pc_core::{JavaRandom, mth};

/// How far below the clouds the storm deck drifts: low enough to read as a second layer, above most hills.
const STORM_DECK_BELOW: f32 = 8.0;

/// The clouds' picture.
const CLOUDS: &str = "environment/clouds";

pub struct CloudRenderer {
    tesselator: Tesselator,
    clouds: Option<TextureId>,
    side: [f32; 3],
    end: [f32; 3],
}

impl Default for CloudRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl CloudRenderer {
    pub fn new() -> Self {
        Self { tesselator: Tesselator::new(), clouds: None, side: [0.0; 3], end: [0.0; 3] }
    }

    /// Draws the clouds round `camera` at partial tick `a`. `anaglyph_eye` is the eye being drawn for the 3D Anaglyph
    /// option (`GameRenderer.anaglyphEye`): 0 the left (red), 1 the right (cyan).
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        atm: &Atmosphere,
        level: &dyn SkyLevel,
        camera: &SkyCamera,
        options: &SkyOptions,
        anaglyph_eye: i32,
        a: f32,
    ) {
        let height = level.dimension().get_cloud_height();
        let clouds = *self.clouds.get_or_insert_with(|| {
            if textures.assets().texture_origin(CLOUDS).is_some() {
                textures.load_texture("/environment/clouds.png")
            } else {
                textures.get_texture(placeholder_clouds())
            }
        });
        textures.bind(rs, clouds);
        rs.enable_blend();
        rs.blend_func_gl(770, 771);
        rs.disable_cull();
        let fancy = options.fancy_graphics;
        let view = View { camera, options, anaglyph_eye, a };
        if atm.storm_alpha > 0.01 {
            // The storm deck is further from the sky's light: drawn first, beneath the clouds above it.
            let dx = atm.cloud_offset_x * 1.6 + 517.0;
            let dz = atm.cloud_offset_z * 1.6 + 1231.0;
            if fancy {
                let (top, bottom) = (atm.storm_top, atm.storm_bottom);
                self.render_fancy(rs, &view, height - STORM_DECK_BELOW, dx, dz, &top, &bottom, atm.storm_alpha);
            } else {
                self.render_flat(rs, &view, height - STORM_DECK_BELOW, dx, dz, &atm.storm_bottom, atm.storm_alpha);
            }
        }

        if fancy {
            let (top, bottom) = (atm.cloud_top, atm.cloud_bottom);
            self.render_fancy(
                rs,
                &view,
                height,
                atm.cloud_offset_x,
                atm.cloud_offset_z,
                &top,
                &bottom,
                atm.cloud_alpha,
            );
        } else {
            let c: [f32; 3] = std::array::from_fn(|i| mix(atm.cloud_bottom[i], atm.cloud_top[i], 0.6));
            self.render_flat(rs, &view, height, atm.cloud_offset_x, atm.cloud_offset_z, &c, atm.cloud_alpha);
        }

        rs.color(1.0, 1.0, 1.0, 1.0);
        rs.disable_blend();
        rs.enable_cull();
    }

    /// Fast graphics: the clouds as one flat layer, as b1.7.3 draws them.
    #[allow(clippy::too_many_arguments)]
    fn render_flat(
        &mut self,
        rs: &mut RenderSystem,
        view: &View<'_>,
        height: f32,
        drift_x: f64,
        drift_z: f64,
        c: &[f32; 3],
        alpha: f32,
    ) {
        let (camera, a) = (view.camera, view.a as f64);
        let y_offs = (camera.y_old + (camera.y - camera.y_old) * a) as f32;
        let s = 32i32;
        let d = 256 / s;
        let t = &mut self.tesselator;
        let scale = 4.882_812_5E-4_f32;
        let mut xo = camera.xo + (camera.x - camera.xo) * a + drift_x;
        let mut zo = camera.zo + (camera.z - camera.zo) * a + drift_z;
        let x_offs = mth::floor_f64(xo / 2048.0);
        let z_offs = mth::floor_f64(zo / 2048.0);
        xo -= (x_offs * 2048) as f64;
        zo -= (z_offs * 2048) as f64;
        let yy = height - y_offs + 0.33;
        let uo = (xo * scale as f64) as f32;
        let vo = (zo * scale as f64) as f32;
        t.begin();
        view.color(t, c, 1.0, alpha);

        let mut xx = -s * d;
        while xx < s * d {
            let mut zz = -s * d;
            while zz < s * d {
                let u = |x: i32| (x as f32 * scale + uo) as f64;
                let v = |z: i32| (z as f32 * scale + vo) as f64;
                t.vertex_uv(xx as f64, yy as f64, (zz + s) as f64, u(xx), v(zz + s));
                t.vertex_uv((xx + s) as f64, yy as f64, (zz + s) as f64, u(xx + s), v(zz + s));
                t.vertex_uv((xx + s) as f64, yy as f64, zz as f64, u(xx + s), v(zz));
                t.vertex_uv(xx as f64, yy as f64, zz as f64, u(xx), v(zz));
                zz += s;
            }
            xx += s;
        }

        t.end(rs);
    }

    /// Fancy graphics: the clouds as blocks, as b1.7.3 draws them, with their tops and undersides coloured apart.
    #[allow(clippy::too_many_arguments)]
    fn render_fancy(
        &mut self,
        rs: &mut RenderSystem,
        view: &View<'_>,
        height: f32,
        drift_x: f64,
        drift_z: f64,
        top: &[f32; 3],
        bottom: &[f32; 3],
        alpha: f32,
    ) {
        let (camera, a) = (view.camera, view.a as f64);
        let y_offs = (camera.y_old + (camera.y - camera.y_old) * a) as f32;
        let ss = 12.0f32;
        let h = 4.0f32;
        let mut xo = (camera.xo + (camera.x - camera.xo) * a + drift_x) / ss as f64;
        // b1.7.3 added a float here: 0.33 as a float, widened.
        let mut zo = (camera.zo + (camera.z - camera.zo) * a + drift_z) / ss as f64 + 0.33f32 as f64;
        let yy = height - y_offs + 0.33;
        let x_offs = mth::floor_f64(xo / 2048.0);
        let z_offs = mth::floor_f64(zo / 2048.0);
        xo -= (x_offs * 2048) as f64;
        zo -= (z_offs * 2048) as f64;
        let scale = 0.003_906_25_f32;
        let uo = mth::floor_f64(xo) as f32 * scale;
        let vo = mth::floor_f64(zo) as f32 * scale;
        let xoffs = (xo - mth::floor_f64(xo) as f64) as f32;
        let zoffs = (zo - mth::floor_f64(zo) as f64) as f32;
        let d = 8i32;
        let df = d as f32;
        let radius = 3i32;
        let e = 9.765_625E-4_f32;
        for i in 0..3 {
            self.side[i] = mix(bottom[i], top[i], 0.75);
            self.end[i] = mix(bottom[i], top[i], 0.55);
        }
        let (side, end) = (self.side, self.end);

        rs.push_matrix();
        rs.scale(ss, 1.0, ss);

        let t = &mut self.tesselator;
        // A vertex, with the picture's coordinates scaled and offset as all of them are.
        let uv = |t: &mut Tesselator, x: f32, y: f32, z: f32, u: f32, v: f32| {
            t.vertex_uv(x as f64, y as f64, z as f64, (u * scale + uo) as f64, (v * scale + vo) as f64);
        };
        for pass in 0..2 {
            if pass == 0 {
                rs.color_mask(false, false, false, false);
            } else if view.options.anaglyph3d {
                if view.anaglyph_eye == 0 {
                    rs.color_mask(false, true, true, true);
                } else {
                    rs.color_mask(true, false, false, true);
                }
            } else {
                rs.color_mask(true, true, true, true);
            }

            for x_pos in -radius + 1..=radius {
                for z_pos in -radius + 1..=radius {
                    t.begin();
                    let xx = (x_pos * d) as f32;
                    let zz = (z_pos * d) as f32;
                    let xp = xx - xoffs;
                    let zp = zz - zoffs;
                    if yy > -h - 1.0 {
                        view.color(t, bottom, 1.0, alpha);
                        t.normal(0.0, -1.0, 0.0);
                        uv(t, xp + 0.0, yy + 0.0, zp + df, xx + 0.0, zz + df);
                        uv(t, xp + df, yy + 0.0, zp + df, xx + df, zz + df);
                        uv(t, xp + df, yy + 0.0, zp + 0.0, xx + df, zz + 0.0);
                        uv(t, xp + 0.0, yy + 0.0, zp + 0.0, xx + 0.0, zz + 0.0);
                    }

                    if yy <= h + 1.0 {
                        view.color(t, top, 1.0, alpha);
                        t.normal(0.0, 1.0, 0.0);
                        uv(t, xp + 0.0, yy + h - e, zp + df, xx + 0.0, zz + df);
                        uv(t, xp + df, yy + h - e, zp + df, xx + df, zz + df);
                        uv(t, xp + df, yy + h - e, zp + 0.0, xx + df, zz + 0.0);
                        uv(t, xp + 0.0, yy + h - e, zp + 0.0, xx + 0.0, zz + 0.0);
                    }

                    view.color(t, &side, 1.0, alpha);
                    if x_pos > -1 {
                        t.normal(-1.0, 0.0, 0.0);

                        for i in 0..d {
                            let fi = i as f32;
                            uv(t, xp + fi + 0.0, yy + 0.0, zp + df, xx + fi + 0.5, zz + df);
                            uv(t, xp + fi + 0.0, yy + h, zp + df, xx + fi + 0.5, zz + df);
                            uv(t, xp + fi + 0.0, yy + h, zp + 0.0, xx + fi + 0.5, zz + 0.0);
                            uv(t, xp + fi + 0.0, yy + 0.0, zp + 0.0, xx + fi + 0.5, zz + 0.0);
                        }
                    }

                    if x_pos <= 1 {
                        t.normal(1.0, 0.0, 0.0);

                        for i in 0..d {
                            let fi = i as f32;
                            uv(t, xp + fi + 1.0 - e, yy + 0.0, zp + df, xx + fi + 0.5, zz + df);
                            uv(t, xp + fi + 1.0 - e, yy + h, zp + df, xx + fi + 0.5, zz + df);
                            uv(t, xp + fi + 1.0 - e, yy + h, zp + 0.0, xx + fi + 0.5, zz + 0.0);
                            uv(t, xp + fi + 1.0 - e, yy + 0.0, zp + 0.0, xx + fi + 0.5, zz + 0.0);
                        }
                    }

                    view.color(t, &end, 1.0, alpha);
                    if z_pos > -1 {
                        t.normal(0.0, 0.0, -1.0);

                        for i in 0..d {
                            let fi = i as f32;
                            uv(t, xp + 0.0, yy + h, zp + fi + 0.0, xx + 0.0, zz + fi + 0.5);
                            uv(t, xp + df, yy + h, zp + fi + 0.0, xx + df, zz + fi + 0.5);
                            uv(t, xp + df, yy + 0.0, zp + fi + 0.0, xx + df, zz + fi + 0.5);
                            uv(t, xp + 0.0, yy + 0.0, zp + fi + 0.0, xx + 0.0, zz + fi + 0.5);
                        }
                    }

                    if z_pos <= 1 {
                        t.normal(0.0, 0.0, 1.0);

                        for i in 0..d {
                            let fi = i as f32;
                            uv(t, xp + 0.0, yy + h, zp + fi + 1.0 - e, xx + 0.0, zz + fi + 0.5);
                            uv(t, xp + df, yy + h, zp + fi + 1.0 - e, xx + df, zz + fi + 0.5);
                            uv(t, xp + df, yy + 0.0, zp + fi + 1.0 - e, xx + df, zz + fi + 0.5);
                            uv(t, xp + 0.0, yy + 0.0, zp + fi + 1.0 - e, xx + 0.0, zz + fi + 0.5);
                        }
                    }

                    t.end(rs);
                }
            }
        }

        rs.pop_matrix();
    }
}

/// What the clouds are drawn for: the camera, the options and the partial tick.
struct View<'a> {
    camera: &'a SkyCamera,
    options: &'a SkyOptions,
    anaglyph_eye: i32,
    a: f32,
}

impl View<'_> {
    fn color(&self, t: &mut Tesselator, c: &[f32; 3], scale: f32, alpha: f32) {
        let (r, g, b) = (c[0] * scale, c[1] * scale, c[2] * scale);
        let [r, g, b] = if self.options.anaglyph3d { anaglyph_color(r, g, b) } else { [r, g, b] };
        t.color_fa(r.min(1.0), g.min(1.0), b.min(1.0), alpha);
    }
}

/// Clouds of the game's own for when b1.7.3's picture is not there: 256 pixels square, a pixel a cloud cell (twelve
/// blocks across in fancy graphics), white where there is cloud and clear elsewhere; patches of smoothed noise that
/// wrap round at the edges, as the picture repeats across the sky.
pub fn placeholder_clouds() -> RgbaImage {
    const SIZE: usize = 256;
    let mut random = JavaRandom::new(0xC10D5);
    let coarse: Vec<f32> = (0..16 * 16).map(|_| random.next_float()).collect();
    let fine: Vec<f32> = (0..32 * 32).map(|_| random.next_float()).collect();
    let mut pixels = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let v = 0.72 * lattice_noise(&coarse, 16, x, y, SIZE) + 0.28 * lattice_noise(&fine, 32, x, y, SIZE);
            let alpha = if v > 0.56 { 255 } else { 0 };
            pixels.extend_from_slice(&[255, 255, 255, alpha]);
        }
    }
    RgbaImage { width: SIZE as u32, height: SIZE as u32, pixels }
}

/// Smoothed value noise over a lattice of `n` by `n` values spread over `size` pixels, wrapping round.
fn lattice_noise(lattice: &[f32], n: usize, x: usize, y: usize, size: usize) -> f32 {
    let cell = (size / n) as f32;
    let (fx, fy) = (x as f32 / cell, y as f32 / cell);
    let (ix, iy) = (fx as usize, fy as usize);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(fx - ix as f32), ease(fy - iy as f32));
    let at = |i: usize, j: usize| lattice[(j % n) * n + (i % n)];
    let top = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * tx;
    let bottom = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * tx;
    top + (bottom - top) * ty
}
