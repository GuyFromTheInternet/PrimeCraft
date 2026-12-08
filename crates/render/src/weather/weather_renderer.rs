//! Rain and snow in a frame (Java: `GameRenderer.renderWeather` and `nearFade`).
//!
//! The snow falls flake by flake ([`SnowFall`]), each flake lit by the light where it is and drifting in the wind. The
//! rain falls in columns round the camera, each lit by the light where it falls (a torch lights the rain around it,
//! lightning all of it), driven slanting by the wind and its gusts: two crossed sheets a column, from where the rain
//! lands up past the camera, their texture scrolling down with the ticks.
//!
//! `GameRenderer` is WP17's; this is its weather, which the frame calls after the world and its overlay and before the
//! clouds ([`WeatherRenderer::render_weather`]). The ticks the rain scrolls with are the client's
//! (`pc_client::weather::Weather::tick`).

use super::snow_fall::SnowFall;
use crate::gpu::frame_profiler::WEATHER;
use crate::gpu::{BlendFunc, GpuError, RenderSystem};
use crate::sky::atmosphere::Atmosphere;
use crate::tesselator::Tesselator;
use crate::textures::{TextureId, Textures};
use pc_core::{JavaRandom, mth};
use pc_world::biome::BiomeBlock;
use pc_world::level::{Level, LevelSource};

/// The camera entity, for the weather round it: its place now and a tick ago.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeatherCamera {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub x_old: f64,
    pub y_old: f64,
    pub z_old: f64,
}

impl WeatherCamera {
    /// A camera standing still at x, y, z.
    pub fn still(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z, x_old: x, y_old: y, z_old: z }
    }
}

/// See the module documentation.
pub struct WeatherRenderer {
    pub snow_fall: SnowFall,
    /// `GameRenderer.random`, seeded afresh for each column of rain.
    random: JavaRandom,
    rain_texture: Option<TextureId>,
    biomes: BiomeBlock,
    tesselator: Tesselator,
}

impl Default for WeatherRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl WeatherRenderer {
    pub fn new() -> Self {
        Self {
            snow_fall: SnowFall::new(),
            random: JavaRandom::new(0),
            rain_texture: None,
            biomes: BiomeBlock::new(),
            tesselator: Tesselator::with_capacity(21 * 21 * 8),
        }
    }

    /// Another world (see [`SnowFall::set_level`]).
    pub fn set_level(&mut self) {
        self.snow_fall.set_level();
    }

    /// `renderWeather`: the snow, then the rain, round the camera at the partial tick `a`. `tick` is the client's
    /// count of ticks the world has moved (`GameRenderer.tick`).
    #[allow(clippy::too_many_arguments)]
    pub fn render_weather(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
        atmosphere: &Atmosphere,
        camera: &WeatherCamera,
        tick: i32,
        a: f32,
        fancy: bool,
    ) -> Result<(), GpuError> {
        rs.glow_mask(true);
        rs.set_smooth_light(true);
        rs.begin_section(WEATHER);
        let drawn = self.render_weather_inner(rs, textures, level, atmosphere, camera, tick, a, fancy);
        rs.end_section(WEATHER);
        rs.set_smooth_light(false);
        drawn
    }

    #[allow(clippy::too_many_arguments)]
    fn render_weather_inner(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &Level,
        atmosphere: &Atmosphere,
        camera: &WeatherCamera,
        tick: i32,
        a: f32,
        fancy: bool,
    ) -> Result<(), GpuError> {
        let rain_level = level.get_rain_level(a);
        if rain_level <= 0.0 {
            return Ok(());
        }
        rs.disable_cull();
        rs.normal(0.0, 0.0, 0.0);
        let ad = a as f64;
        let xo = camera.x_old + (camera.x - camera.x_old) * ad;
        let yo = camera.y_old + (camera.y - camera.y_old) * ad;
        let zo = camera.z_old + (camera.z - camera.z_old) * ad;
        let assets = textures.assets().clone();
        self.snow_fall.render(rs, &assets, level, atmosphere, xo, yo, zo, a, rain_level, fancy)?;
        rs.enable_blend();
        rs.blend_func(BlendFunc::ALPHA);
        rs.alpha_threshold(0.01);
        // WP16: worldLight.turnOn().
        rs.set_world_lighting(true);
        let texture = *self.rain_texture.get_or_insert_with(|| textures.load_texture("environment/rain"));
        textures.bind(rs, texture);
        let t = &mut self.tesselator;
        t.begin();
        self.rain_streaks(level, atmosphere, camera, tick, a, fancy);
        self.tesselator.end(rs);
        rs.enable_cull();
        rs.disable_blend();
        rs.alpha_threshold(0.1);
        Ok(())
    }

    /// The rain's streaks round the camera, into the tesselator begun: two crossed sheets a column, as
    /// `renderWeather` builds them, at their places from the camera.
    pub fn rain_streaks(
        &mut self,
        level: &Level,
        atmosphere: &Atmosphere,
        camera: &WeatherCamera,
        tick: i32,
        a: f32,
        fancy: bool,
    ) {
        let rain_level = level.get_rain_level(a);
        let x0 = mth::floor_f64(camera.x);
        let y0 = mth::floor_f64(camera.y);
        let z0 = mth::floor_f64(camera.z);
        let ad = a as f64;
        let xo = camera.x_old + (camera.x - camera.x_old) * ad;
        let yo = camera.y_old + (camera.y - camera.y_old) * ad;
        let zo = camera.z_old + (camera.z - camera.z_old) * ad;
        let y_min = mth::floor_f64(yo);
        let r = if fancy { 10 } else { 5 };
        level.get_biome_source().get_biome_block(&mut self.biomes, x0 - r, z0 - r, r * 2 + 1, r * 2 + 1);
        let wind_x = atmosphere.wind_x;
        let wind_z = atmosphere.wind_z;
        let air = &atmosphere.air;
        let t = &mut self.tesselator;
        t.offset(-xo, -yo, -zo);
        let mut p = 0;
        for xx in x0 - r..=x0 + r {
            for zz in z0 - r..=z0 + r {
                let biome = self.biomes.biomes[p];
                p += 1;
                if !biome.can_rain() {
                    continue;
                }
                let y_top = level.get_top_solid_block(xx, zz).max(0);
                let yy0 = (y0 - r).max(y_top);
                let yy1 = (y0 + r).max(y_top);
                if yy0 == yy1 {
                    continue;
                }
                let seed = column_seed(xx, zz);
                self.random.set_seed(seed as i64);
                let xd = (xx as f32 + 0.5) as f64 - camera.x;
                let zd = (zz as f32 + 0.5) as f64 - camera.z;
                let dd = mth::sqrt_f64(xd * xd + zd * zd) / r as f32;
                let scroll = (tick.wrapping_add(seed) & 31) as f32;
                let vo = (scroll + a) / 32.0 * (3.0 + self.random.next_float());
                let alpha = ((1.0 - dd * dd) * 0.5 + 0.5) * rain_level;
                // Lit by the light where it falls past the camera, or where it lands if that is higher.
                t.tex2(level.get_light_color(xx, y_top.max(y_min), zz, 0));
                // The wind carries the drops downwind as they fall, more in a gust: the top of a streak lies upwind of
                // its foot.
                let slant = 0.45 * air.gust_at(xx as f64 + 0.5, zz as f64 + 0.5, a);
                let sx = (-wind_x * slant * (yy1 - yy0) as f32) as f64;
                let sz = (-wind_z * slant * (yy1 - yy0) as f32) as f64;
                let v0 = (yy0 as f32 / 4.0 + vo) as f64;
                let v1 = (yy1 as f32 / 4.0 + vo) as f64;
                let (x, y0f, y1f, z) = (xx as f64, yy0 as f64, yy1 as f64, zz as f64);
                let h = (yy1 - yy0) as f64;
                // A slanting sheet may pass right by the eye, where its few texels, cut by the near plane, would veil
                // the whole view: each fades out as it comes within a block and a half of the eye, as smoothly as it
                // moves.
                t.color_fa(1.0, 1.0, 1.0, alpha * near_fade(xo - x, yo - y0f, zo - z - 0.5, 1.0, 0.0, sx, h, sz));
                t.vertex_uv(x, y0f, z + 0.5, 0.0, v0);
                t.vertex_uv(x + 1.0, y0f, z + 0.5, 1.0, v0);
                t.vertex_uv(x + 1.0 + sx, y1f, z + 0.5 + sz, 1.0, v1);
                t.vertex_uv(x + sx, y1f, z + 0.5 + sz, 0.0, v1);
                t.color_fa(1.0, 1.0, 1.0, alpha * near_fade(xo - x - 0.5, yo - y0f, zo - z, 0.0, 1.0, sx, h, sz));
                t.vertex_uv(x + 0.5, y0f, z, 0.0, v0);
                t.vertex_uv(x + 0.5, y0f, z + 1.0, 1.0, v0);
                t.vertex_uv(x + 0.5 + sx, y1f, z + 1.0 + sz, 1.0, v1);
                t.vertex_uv(x + 0.5 + sx, y1f, z + sz, 0.0, v1);
            }
        }
        t.offset(0.0, 0.0, 0.0);
    }

    /// The tesselator the streaks are built in, for tests that read them back.
    pub fn tesselator(&mut self) -> &mut Tesselator {
        &mut self.tesselator
    }
}

/// The seed of a column's random: `xx * xx * 3121 + xx * 45238971 + zz * zz * 418711 + zz * 13761`, in ints.
fn column_seed(xx: i32, zz: i32) -> i32 {
    xx.wrapping_mul(xx)
        .wrapping_mul(3121)
        .wrapping_add(xx.wrapping_mul(45238971))
        .wrapping_add(zz.wrapping_mul(zz).wrapping_mul(418711))
        .wrapping_add(zz.wrapping_mul(13761))
}

/// `nearFade`: how much of a sheet of rain is drawn by how near it comes to the eye: none within 0.4 blocks, all of it
/// from 1.6. The sheet runs from its foot corner along (ux, 0, uz), a block, and up the streak along (vx, vy, vz);
/// (dx, dy, dz) is the eye from that corner. The nearest point is found by turns along each edge, as the sheet is flat.
#[allow(clippy::too_many_arguments)]
pub fn near_fade(dx: f64, dy: f64, dz: f64, ux: f64, uz: f64, vx: f64, vy: f64, vz: f64) -> f32 {
    let uu = ux * ux + uz * uz;
    let vv = vx * vx + vy * vy + vz * vz;
    let uv = ux * vx + uz * vz;
    let du = dx * ux + dz * uz;
    let dv = dx * vx + dy * vy + dz * vz;
    let mut s = 0.5;
    let mut t = 0.5;
    for _ in 0..3 {
        s = clamp01((du - t * uv) / uu);
        t = clamp01((dv - s * uv) / vv);
    }
    let ex = dx - s * ux - t * vx;
    let ey = dy - t * vy;
    let ez = dz - s * uz - t * vz;
    let f = clamp01(((ex * ex + ey * ey + ez * ez).sqrt() - 0.4) / 1.2);
    (f * f * (3.0 - 2.0 * f)) as f32
}

/// `Math.max(0.0, Math.min(v, 1.0))`, as Java's: NaN stays NaN, and -0 comes out 0.
fn clamp01(v: f64) -> f64 {
    let m = if v.is_nan() || v <= 1.0 { v } else { 1.0 };
    if m.is_nan() || (m >= 0.0 && !(m == 0.0 && m.is_sign_negative())) { m } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_sheets_fade_and_far_ones_do_not() {
        assert_eq!(near_fade(0.5, 1.0, 0.0, 1.0, 0.0, 0.0, 10.0, 0.0), 0.0);
        assert_eq!(near_fade(0.5, 1.0, 5.0, 1.0, 0.0, 0.0, 10.0, 0.0), 1.0);
    }

    #[test]
    fn column_seeds_wrap_as_ints() {
        assert_eq!(column_seed(0, 0), 0);
        assert_eq!(column_seed(1, 0), 3121 + 45238971);
        assert_eq!(
            column_seed(100000, 0),
            100000i32.wrapping_mul(100000).wrapping_mul(3121).wrapping_add(100000i32.wrapping_mul(45238971))
        );
    }
}
