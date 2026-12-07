//! PrimeCraft's weather and light (Java: `Atmosphere`).
//!
//! It keeps what changes from tick to tick (torch flicker, wind and cloud drift, how wet the world still is after
//! rain, morning mist, the aurora, flashes inside storm clouds, shooting stars, the biome's tint on the fog, how much
//! sky the camera sees) and works out each frame the colours that follow from it and from the time of day: the sky,
//! the sun's glow, the fog, the clouds and the light that falls on the world. The sky and the fog are drawn by the
//! shaders from what [`Atmosphere::write_frame`] hands them.
//!
//! The Java read the level, the camera and the options from `Minecraft`; here they come in as arguments (see the
//! [`super`] module). Thunder, which the Java played through `level.playSound`, waits in [`Atmosphere::take_sounds`].

use super::light_pollution::LightPollution;
use super::sky_math::{clamp, lerp, luminance, mix, set, smooth};
use super::star_field::YEAR_DAYS;
use super::{SkyCamera, SkyLevel, SkyOptions, SkySound, WorldLightColor};
use crate::gpu::frame_uniforms::FrameUniforms;
use pc_core::{JavaRandom, mth};
use pc_world::biome::{Biome, BiomeId};
use std::f32::consts::PI;

/// The fraction of daylight a fully grown storm takes away, as in b1.7.3: rain and thunder each take 5/16.
const WEATHER_DARKEN: f32 = 5.0 / 16.0;
/// How many ticks the ground takes to dry after the rain has stopped.
const DRYING_TICKS: f32 = 4800.0;

/// `LightColor.sky`: the sky light packed in a light colour.
fn light_sky(light: i32) -> i32 {
    light >> 20 & 15
}

/// `LightColor.block`: the block light packed in a light colour.
fn light_block(light: i32) -> i32 {
    light >> 4 & 15
}

/// A meteor crossing part of the night sky, in directions fixed to the world (it does not turn with the stars).
#[derive(Clone, Debug, PartialEq)]
pub struct ShootingStar {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub dx: f32,
    pub dy: f32,
    pub dz: f32,
    pub brightness: f32,
    pub life: i32,
    pub age: i32,
}

impl ShootingStar {
    pub fn new(random: &mut JavaRandom) -> Self {
        let azimuth = random.next_float() * PI * 2.0;
        let elevation = 0.45 + random.next_float() * 0.75;
        let ce = mth::cos(elevation);
        let x = mth::cos(azimuth) * ce;
        let y = mth::sin(elevation);
        let z = mth::sin(azimuth) * ce;
        // Its path: across the sky, mostly downwards.
        let tx = -z;
        let tz = x;
        let side = if random.next_boolean() { 1.0 } else { -1.0 };
        let down = 0.4 + random.next_float() * 0.5;
        let vx = tx * side - x * y * down;
        let vy = -down * ce;
        let vz = tz * side - z * y * down;
        let len = mth::sqrt(vx * vx + vy * vy + vz * vz);
        let speed = 0.012 + random.next_float() * 0.012;
        let brightness = 0.6 + random.next_float() * 0.4;
        let life = 14 + random.next_int_bounded(12);
        Self { x, y, z, dx: vx / len * speed, dy: vy / len * speed, dz: vz / len * speed, brightness, life, age: 0 }
    }
}

#[derive(Clone, Debug)]
pub struct Atmosphere {
    random: JavaRandom,
    /// Which level the atmosphere was last ticked with ([`SkyLevel::identity`]).
    level: Option<u64>,

    flicker: f32,
    flicker_speed: f32,
    wind: f32,
    o_wind: f32,
    cloud_x: f64,
    cloud_z: f64,
    o_cloud_x: f64,
    o_cloud_z: f64,
    wetness: f32,
    o_wetness: f32,
    mist_level: f32,
    o_mist_level: f32,
    aurora_level: f32,
    o_aurora_level: f32,
    sheet_flash: f32,
    o_sheet_flash: f32,
    sheet_flash_ticks: i32,
    thunder_delay: i32,
    tint_r: f32,
    tint_g: f32,
    tint_b: f32,
    tint_weight: f32,
    camera_sky: f32,
    camera_block: f32,
    luck_day: i64,
    misty_morning: bool,
    aurora_chance: f32,
    shooting_stars: Vec<ShootingStar>,
    /// Whether the camera's biome is snowy, from the last [`Self::prepare`]: the Java looked the biome up again in
    /// `fogColor` and `writeFrame`, the same frame, for the same answer.
    snow_covered: bool,
    sounds: Vec<SkySound>,

    /// Set by the test harness to hold a value still, for pictures; negative leaves it to the weather.
    pub forced_mist: f32,
    pub forced_aurora: f32,
    pub forced_wetness: f32,

    // Worked out by prepare() for the frame being drawn.
    pub sun_x: f32,
    pub sun_y: f32,
    pub sun_z: f32,
    /// 1 at noon, 0 with the sun on the horizon, -1 at midnight.
    pub sun_height: f32,
    /// How much the sky lights the world, 0 at night to 1 by day, as b1.7.3 works it out.
    pub daylight: f32,
    /// 1 with the sun on the horizon, fading as it climbs or sinks.
    pub twilight: f32,
    /// 0 by day, 1 in the depth of the night.
    pub night: f32,
    /// 0 to 7, full moon first.
    pub moon_phase: i32,
    /// How much of the moon is lit: 1 full, 0 new.
    pub moon_light: f32,
    pub rain: f32,
    pub thunder: f32,
    /// A lightning bolt lighting up the world, 0 to 1.
    pub bolt_flash: f32,
    /// Lightning flickering inside the storm clouds, 0 to 1.
    pub cloud_flash: f32,
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
    /// The glow along the horizon on the sun's side at sunrise and sunset.
    pub glow: [f32; 3],
    pub glow_strength: f32,
    /// The haze around the sun.
    pub halo: [f32; 3],
    pub halo_strength: f32,
    pub sun_color: [f32; 3],
    pub cloud_top: [f32; 3],
    pub cloud_bottom: [f32; 3],
    pub cloud_alpha: f32,
    pub storm_top: [f32; 3],
    pub storm_bottom: [f32; 3],
    pub storm_alpha: f32,
    /// The colour of sunlight or moonlight on the world, and how many levels the sky light is lowered by.
    pub sky_light: [f32; 3],
    pub sky_darken: f32,
    pub stars: f32,
    pub rainbow: f32,
    pub aurora: f32,
    pub mist: f32,
    pub wind_x: f32,
    pub wind_z: f32,
    pub wind_strength: f32,
    // WP18: `Wind air`, the wind near the ground that particles, leaves, snow and rain drift in. Until it is ported
    // these hold what the Java handed `air.tick(wind, angle)` each tick; WP18 replaces them with the `Wind` itself.
    /// The wind's strength handed to the near-ground wind this tick.
    pub air_wind: f32,
    /// The wind's way, in radians from +x, handed to the near-ground wind this tick.
    pub air_angle: f32,
    pub cloud_offset_x: f64,
    pub cloud_offset_z: f64,
    /// The game time in ticks, with the fraction of the frame: for anything that moves on its own.
    pub time: f32,
    /// How far the stars have turned beyond the sun through the year, in degrees: they come round a little earlier
    /// every night, back to the same place at the same hour after [`YEAR_DAYS`] days.
    pub star_drift: f32,
    /// The glow of towns over the night sky, as the Light Pollution option has it.
    pub pollution: LightPollution,
}

impl Default for Atmosphere {
    fn default() -> Self {
        Self::new()
    }
}

impl Atmosphere {
    pub fn new() -> Self {
        Self {
            random: JavaRandom::new(0x5EED),
            level: None,
            flicker: 0.0,
            flicker_speed: 0.0,
            wind: 0.0,
            o_wind: 0.0,
            cloud_x: 0.0,
            cloud_z: 0.0,
            o_cloud_x: 0.0,
            o_cloud_z: 0.0,
            wetness: 0.0,
            o_wetness: 0.0,
            mist_level: 0.0,
            o_mist_level: 0.0,
            aurora_level: 0.0,
            o_aurora_level: 0.0,
            sheet_flash: 0.0,
            o_sheet_flash: 0.0,
            sheet_flash_ticks: 0,
            thunder_delay: -1,
            tint_r: 1.0,
            tint_g: 1.0,
            tint_b: 1.0,
            tint_weight: 0.0,
            camera_sky: 15.0,
            camera_block: 0.0,
            luck_day: i64::MIN,
            misty_morning: false,
            aurora_chance: 0.0,
            shooting_stars: Vec::new(),
            snow_covered: false,
            sounds: Vec::new(),
            forced_mist: -1.0,
            forced_aurora: -1.0,
            forced_wetness: -1.0,
            sun_x: 0.0,
            sun_y: 0.0,
            sun_z: 0.0,
            sun_height: 0.0,
            daylight: 0.0,
            twilight: 0.0,
            night: 0.0,
            moon_phase: 0,
            moon_light: 0.0,
            rain: 0.0,
            thunder: 0.0,
            bolt_flash: 0.0,
            cloud_flash: 0.0,
            zenith: [0.0; 3],
            horizon: [0.0; 3],
            glow: [0.0; 3],
            glow_strength: 0.0,
            halo: [0.0; 3],
            halo_strength: 0.0,
            sun_color: [0.0; 3],
            cloud_top: [0.0; 3],
            cloud_bottom: [0.0; 3],
            cloud_alpha: 0.0,
            storm_top: [0.0; 3],
            storm_bottom: [0.0; 3],
            storm_alpha: 0.0,
            sky_light: [0.0; 3],
            sky_darken: 0.0,
            stars: 0.0,
            rainbow: 0.0,
            aurora: 0.0,
            mist: 0.0,
            wind_x: 0.0,
            wind_z: 0.0,
            wind_strength: 0.0,
            air_wind: 0.0,
            air_angle: 0.0,
            cloud_offset_x: 0.0,
            cloud_offset_z: 0.0,
            time: 0.0,
            star_drift: 0.0,
            pollution: LightPollution::new(),
        }
    }

    /// Torch flicker: a small random wander around 0.
    pub fn get_flicker(&self) -> f32 {
        self.flicker
    }

    pub fn get_shooting_stars(&self) -> &[ShootingStar] {
        &self.shooting_stars
    }

    /// Puts the clouds back where a newly started game has them.
    pub fn reset_cloud_drift(&mut self) {
        self.cloud_x = 0.0;
        self.o_cloud_x = 0.0;
        self.cloud_z = 0.0;
        self.o_cloud_z = 0.0;
    }

    /// How wet the world still is from rain, 0 to 1: the rainbow comes out as it dries.
    pub fn get_wetness(&self) -> f32 {
        self.wetness
    }

    /// Brings the mist, the aurora and the wetness the test harness holds straight to the values it holds them at.
    pub fn apply_forced(&mut self) {
        if self.forced_mist >= 0.0 {
            self.mist_level = self.forced_mist;
            self.o_mist_level = self.forced_mist;
        }
        if self.forced_aurora >= 0.0 {
            self.aurora_level = self.forced_aurora;
            self.o_aurora_level = self.forced_aurora;
        }
        if self.forced_wetness >= 0.0 {
            self.wetness = self.forced_wetness;
            self.o_wetness = self.forced_wetness;
        }
    }

    /// Leaves mist, the aurora and the wetness to the weather again, and clears the sky of shooting stars.
    pub fn clear_forced(&mut self) {
        self.forced_mist = -1.0;
        self.forced_aurora = -1.0;
        self.forced_wetness = -1.0;
        self.shooting_stars.clear();
    }

    /// Sends a shooting star across the sky, the same one for the same seed, already a part of its way along.
    pub fn add_shooting_star(&mut self, seed: i64, progress: f32) -> &ShootingStar {
        let mut star = ShootingStar::new(&mut JavaRandom::new(seed));
        star.age = ((star.life as f32 * progress) as i32).min(star.life);
        self.shooting_stars.push(star);
        self.shooting_stars.last().expect("just pushed")
    }

    /// The sounds the sky made since the last call (thunder), for the client to play.
    pub fn take_sounds(&mut self) -> std::vec::Drain<'_, SkySound> {
        self.sounds.drain(..)
    }

    pub fn tick(&mut self, level: &dyn SkyLevel, camera: &SkyCamera, options: &SkyOptions) {
        if self.level != Some(level.identity()) {
            self.level = Some(level.identity());
            self.shooting_stars.clear();
            self.update_luck(level, true);
            self.settle(level, camera, options);
        }

        self.pollution.tick(options.light_pollution);
        let r = &mut self.random;
        let a = r.next_float();
        let b = r.next_float();
        let c = r.next_float();
        let d = r.next_float();
        self.flicker_speed += (a - b) * c * d;
        self.flicker_speed *= 0.9;
        self.flicker = self.flicker_speed;

        self.o_wind = self.wind;
        self.wind += (Self::wind_target(level) - self.wind) * 0.01;
        self.o_cloud_x = self.cloud_x;
        self.o_cloud_z = self.cloud_z;
        let angle = Self::wind_angle(level, 1.0);
        let speed = 0.03 * (1.0 + self.wind * 4.0);
        self.cloud_x += (mth::cos(angle) * speed) as f64;
        self.cloud_z += (mth::sin(angle) * speed) as f64;
        // WP18: self.air.tick(self.wind, angle);
        self.air_wind = self.wind;
        self.air_angle = angle;

        self.o_wetness = self.wetness;
        self.wetness = self.wetness_target(level, self.wetness);
        self.update_luck(level, false);
        self.o_mist_level = self.mist_level;
        self.mist_level += (self.mist_target(level, camera) - self.mist_level) * 0.02;
        self.o_aurora_level = self.aurora_level;
        self.aurora_level += (self.aurora_target(level, camera) - self.aurora_level) * 0.01;
        self.tick_tint(level, camera, 0.03);
        self.tick_camera_light(level, camera, 0.1);
        self.tick_sheet_lightning(level, camera);
        self.tick_shooting_stars(level);
    }

    /// Brings everything that eases towards the weather straight to where it is heading, as if it had been that way
    /// for a while. A new world starts settled, and the test harness settles for each picture.
    pub fn settle(&mut self, level: &dyn SkyLevel, camera: &SkyCamera, options: &SkyOptions) {
        self.wind = Self::wind_target(level);
        self.o_wind = self.wind;
        self.pollution.settle(options.light_pollution);
        self.wetness = if self.forced_wetness >= 0.0 { self.forced_wetness } else { level.get_rain_level(1.0) };
        self.o_wetness = self.wetness;
        self.update_luck(level, false);
        self.mist_level = self.mist_target(level, camera);
        self.o_mist_level = self.mist_level;
        self.aurora_level = self.aurora_target(level, camera);
        self.o_aurora_level = self.aurora_level;
        self.tick_tint(level, camera, 1.0);
        self.tick_camera_light(level, camera, 1.0);
        self.sheet_flash = 0.0;
        self.o_sheet_flash = 0.0;
        self.sheet_flash_ticks = 0;
        self.flicker = 0.0;
        self.flicker_speed = 0.0;
        self.reset_cloud_drift();
    }

    fn wind_target(level: &dyn SkyLevel) -> f32 {
        0.12 + level.get_rain_level(1.0) * 0.38 + level.get_thunder_level(1.0) * 0.5
    }

    /// The way the wind blows, in radians from +x: it wanders slowly within about 50 degrees of east.
    fn wind_angle(level: &dyn SkyLevel, a: f32) -> f32 {
        // `level.getTickTime() + a` adds a long to a float, in float: kept, for the same angle.
        let t = (level.get_tick_time() as f32 + a) as f64;
        ((t * 7.0E-4).sin() * 0.55 + (t * 0.0023 + 1.3).sin() * 0.3) as f32
    }

    fn wetness_target(&self, level: &dyn SkyLevel, wet: f32) -> f32 {
        if self.forced_wetness >= 0.0 {
            return self.forced_wetness;
        }
        let rain = level.get_rain_level(1.0);
        if rain > wet { wet + (rain - wet) * 0.02 } else { rain.max(wet - 1.0 / DRYING_TICKS) }
    }

    /// The day count, read the way the sky shows it (the harness can hold the time of day).
    fn day_time(level: &dyn SkyLevel) -> i64 {
        let fixed = level.fixed_day_time();
        if fixed >= 0 { fixed } else { level.get_time() }
    }

    /// Which mornings are misty and which nights have an aurora: fixed for each world and day.
    fn update_luck(&mut self, level: &dyn SkyLevel, force: bool) {
        let day = (Self::day_time(level) + 6000) / 24000;
        if force || day != self.luck_day {
            self.luck_day = day;
            let mut luck = JavaRandom::new(
                level.get_seed().wrapping_mul(341873128712).wrapping_add(day.wrapping_mul(132897987541)),
            );
            self.misty_morning = luck.next_int_bounded(100) < 35;
            self.aurora_chance = if luck.next_int_bounded(100) < 70 { 0.55 + luck.next_float() * 0.45 } else { 0.0 };
        }
    }

    fn mist_target(&self, level: &dyn SkyLevel, camera: &SkyCamera) -> f32 {
        if self.forced_mist >= 0.0 {
            return self.forced_mist;
        }
        if level.dimension().foggy {
            return 0.0;
        }
        let tod = Self::day_time(level) % 24000;
        let mut morning = if tod >= 21500 {
            (tod - 21500) as f32 / 2000.0
        } else if tod < 1500 {
            1.0
        } else if tod < 3500 {
            1.0 - (tod - 1500) as f32 / 2000.0
        } else {
            0.0
        };
        morning = morning.min(1.0);
        let mut target = morning * if self.misty_morning { 0.85 } else { 0.15 };
        if Self::biome_at(level, camera).id == BiomeId::Swampland {
            target = target.max(0.35);
        }
        target += level.get_rain_level(1.0) * 0.2;
        // Mist lies in the low ground: it thins out above the hills.
        let low = clamp((96.0 - camera.y as f32) / 32.0);
        (target * low).min(1.0)
    }

    fn aurora_target(&self, level: &dyn SkyLevel, camera: &SkyCamera) -> f32 {
        if self.forced_aurora >= 0.0 {
            return self.forced_aurora;
        }
        if level.dimension().has_ceiling {
            return 0.0;
        }
        let temp =
            level.dimension().biome_source.get_temperature(mth::floor_f64(camera.x), mth::floor_f64(camera.z)) as f32;
        let cold = clamp((0.45 - temp) / 0.25);
        let sun_height = mth::cos(level.get_time_of_day(1.0) * PI * 2.0);
        let dark = smooth(-0.1, -0.4, sun_height);
        cold * dark * self.aurora_chance * (1.0 - level.get_rain_level(1.0))
    }

    fn biome_at(level: &dyn SkyLevel, camera: &SkyCamera) -> &'static Biome {
        level.dimension().biome_source.get_biome(mth::floor_f64(camera.x), mth::floor_f64(camera.z))
    }

    /// Eases the fog's tint towards the biome the camera is in.
    fn tick_tint(&mut self, level: &dyn SkyLevel, camera: &SkyCamera, rate: f32) {
        let (mut r, mut g, mut b, mut w) = (1.0, 1.0, 1.0, 0.0);
        if !level.dimension().foggy {
            match Self::biome_at(level, camera).id {
                BiomeId::Desert => (r, g, b, w) = (1.0, 0.86, 0.64, 0.25),
                BiomeId::Savanna | BiomeId::Shrubland => (r, g, b, w) = (1.0, 0.92, 0.74, 0.14),
                BiomeId::Swampland => (r, g, b, w) = (0.6, 0.72, 0.52, 0.4),
                BiomeId::RainForest => (r, g, b, w) = (0.78, 0.94, 0.82, 0.16),
                BiomeId::Taiga | BiomeId::Tundra | BiomeId::IceDesert => (r, g, b, w) = (0.84, 0.92, 1.0, 0.3),
                BiomeId::Forest | BiomeId::SeasonalForest => (r, g, b, w) = (0.86, 0.96, 0.86, 0.1),
                _ => {}
            }
        }
        self.tint_r += (r - self.tint_r) * rate;
        self.tint_g += (g - self.tint_g) * rate;
        self.tint_b += (b - self.tint_b) * rate;
        self.tint_weight += (w - self.tint_weight) * rate;
    }

    /// Eases how much sky and block light reach the camera, which decides how dark the fog is in caves.
    fn tick_camera_light(&mut self, level: &dyn SkyLevel, camera: &SkyCamera, rate: f32) {
        let light = level.get_light_color(
            mth::floor_f64(camera.x),
            mth::floor_f64(camera.y + camera.head_height as f64),
            mth::floor_f64(camera.z),
            0,
        );
        self.camera_sky += (light_sky(light) as f32 - self.camera_sky) * rate;
        self.camera_block += (light_block(light) as f32 - self.camera_block) * rate;
    }

    /// In a thunderstorm the clouds light up from inside now and then, with thunder rolling in a little later.
    fn tick_sheet_lightning(&mut self, level: &dyn SkyLevel, camera: &SkyCamera) {
        self.o_sheet_flash = self.sheet_flash;
        if self.sheet_flash_ticks > 0 {
            self.sheet_flash_ticks -= 1;
            self.sheet_flash = if self.random.next_int_bounded(3) == 0 {
                self.sheet_flash * 0.3
            } else {
                0.35 + self.random.next_float() * 0.65
            };
        } else {
            self.sheet_flash *= 0.4;
            if level.get_thunder_level(1.0) > 0.4
                && !level.dimension().has_ceiling
                && self.random.next_int_bounded(220) == 0
            {
                self.sheet_flash_ticks = 2 + self.random.next_int_bounded(6);
                self.thunder_delay = 30 + self.random.next_int_bounded(60);
            }
        }

        if self.thunder_delay >= 0 {
            let due = self.thunder_delay == 0;
            self.thunder_delay -= 1;
            if due {
                let angle = self.random.next_double() * std::f64::consts::PI * 2.0;
                let volume = 0.5 + self.random.next_float() * 0.4;
                let pitch = 0.55 + self.random.next_float() * 0.2;
                self.sounds.push(SkySound {
                    name: "ambient.weather.thunder",
                    x: camera.x + angle.cos() * 6.0,
                    y: camera.y + 4.0,
                    z: camera.z + angle.sin() * 6.0,
                    volume,
                    pitch,
                });
            }
        }
    }

    fn tick_shooting_stars(&mut self, level: &dyn SkyLevel) {
        for i in (0..self.shooting_stars.len()).rev() {
            let star = &mut self.shooting_stars[i];
            star.age += 1;
            if star.age > star.life {
                self.shooting_stars.remove(i);
            }
        }
        let sun_height = mth::cos(level.get_time_of_day(1.0) * PI * 2.0);
        if !level.dimension().has_ceiling
            && sun_height < -0.3
            && level.get_rain_level(1.0) < 0.2
            && self.random.next_int_bounded(260) == 0
        {
            let star = ShootingStar::new(&mut self.random);
            self.shooting_stars.push(star);
        }
    }

    /// Works out the colours and strengths for the frame about to be drawn.
    pub fn prepare(&mut self, a: f32, level: &dyn SkyLevel, camera: &SkyCamera) {
        // From the clock the sky goes by, so a sky the test harness holds still twinkles the same way every time.
        // Waves, twinkling and the like keep the ticks' pace when fast time runs the day by; held still with the time.
        let fixed = level.fixed_day_time();
        let ticks = if fixed >= 0 { fixed } else { level.get_tick_time() };
        self.time = (ticks % 240000) as f32 + a;
        let year = YEAR_DAYS as i64 * 24000;
        let day_a = if fixed >= 0 { 0.0 } else { a * level.day_time_speed() as f32 };
        self.star_drift = ((Self::day_time(level) % year) as f32 + day_a) / year as f32 * 360.0;
        let td = level.get_time_of_day(a);
        let angle = td * PI * 2.0;
        self.sun_x = 0.0;
        self.sun_y = mth::cos(angle);
        self.sun_z = mth::sin(angle);
        let h = self.sun_y;
        self.sun_height = h;
        self.daylight = clamp(h * 2.0 + 0.5);
        self.twilight = smooth(0.42, 0.0, h.abs());
        self.night = smooth(0.05, -0.35, h);
        self.moon_phase = (Self::day_time(level) / 24000 % 8) as i32;
        self.moon_light = 0.5 + 0.5 * mth::cos(self.moon_phase as f32 * PI / 4.0);
        self.rain = level.get_rain_level(a);
        self.thunder = level.get_thunder_level(a);
        let flash = level.lightning_flash();
        self.bolt_flash = if flash > 0 { (flash as f32 - a).min(1.0) } else { 0.0 };
        self.cloud_flash = (self.o_sheet_flash + (self.sheet_flash - self.o_sheet_flash) * a).max(self.bolt_flash);
        self.wind_strength = self.o_wind + (self.wind - self.o_wind) * a;
        let wind_angle = Self::wind_angle(level, a);
        self.wind_x = mth::cos(wind_angle) * self.wind_strength;
        self.wind_z = mth::sin(wind_angle) * self.wind_strength;
        self.cloud_offset_x = self.o_cloud_x + (self.cloud_x - self.o_cloud_x) * a as f64;
        self.cloud_offset_z = self.o_cloud_z + (self.cloud_z - self.o_cloud_z) * a as f64;
        let wet = self.o_wetness + (self.wetness - self.o_wetness) * a;
        self.mist = self.o_mist_level + (self.mist_level - self.o_mist_level) * a;
        self.aurora = self.o_aurora_level + (self.aurora_level - self.o_aurora_level) * a;
        self.rainbow = clamp(wet * 1.6 - self.rain * 4.0) * smooth(-0.05, 0.1, h);
        let star_shape = clamp(1.0 - (h * 2.0 + 0.75));
        self.stars = star_shape * star_shape * (1.0 - self.rain);
        self.pollution.prepare(a, self.night, self.rain);
        self.prepare_sky(level, camera);
        self.prepare_clouds();
        self.prepare_sky_light();
    }

    fn prepare_sky(&mut self, level: &dyn SkyLevel, camera: &SkyCamera) {
        let h = self.sun_height;
        let x = mth::floor_f64(camera.x);
        let z = mth::floor_f64(camera.z);
        let source = &level.dimension().biome_source;
        let temp = source.get_temperature(x, z) as f32;
        let biome = source.get_biome(x, z);
        self.snow_covered = biome.is_snow_covered();
        let sc = biome.get_sky_color(temp);
        let sr = (sc >> 16 & 0xFF) as f32 / 255.0;
        let sg = (sc >> 8 & 0xFF) as f32 / 255.0;
        let sb = (sc & 0xFF) as f32 / 255.0;
        let m = self.moon_light;
        let d = self.daylight;
        // The zenith is a deeper blue than the biome's sky colour, the horizon a paler one.
        set(
            &mut self.zenith,
            mix(0.008 + m * 0.01, (sr as f64).powf(1.35) as f32 * 0.92, d),
            mix(0.012 + m * 0.016, (sg as f64).powf(1.2) as f32 * 0.95, d),
            mix(0.035 + m * 0.04, sb, d),
        );
        set(
            &mut self.horizon,
            mix(0.025 + m * 0.025, mix(sr, 0.8, 0.62), d),
            mix(0.035 + m * 0.035, mix(sg, 0.87, 0.62), d),
            mix(0.075 + m * 0.06, mix(sb, 1.0, 0.62), d),
        );
        // At twilight the sky turns violet overhead and warm along the whole horizon.
        let tw = self.twilight;
        let lift = d.max(0.3);
        lerp(&mut self.zenith, 0.22 * lift, 0.24 * lift, 0.46 * lift, tw * 0.35);
        lerp(&mut self.horizon, 0.95 * lift, 0.64 * lift, 0.5 * lift, tw * 0.3);
        let up = smooth(-0.05, 0.2, h);
        set(&mut self.glow, 1.0, mix(0.4, 0.72, up), mix(0.12, 0.38, up));
        self.glow_strength = tw * smooth(-0.35, -0.1, h) * (1.0 - self.rain * 0.9);
        set(&mut self.halo, 1.0, mix(0.55, 0.95, smooth(0.0, 0.4, h)), mix(0.25, 0.82, smooth(0.0, 0.4, h)));
        self.halo_strength = smooth(-0.2, 0.05, h) * (1.0 - self.rain * 0.95);
        set(&mut self.sun_color, 1.0, mix(0.62, 1.0, smooth(-0.02, 0.3, h)), mix(0.35, 1.0, smooth(-0.02, 0.35, h)));
        let (rain, thunder) = (self.rain, self.thunder);
        weather(&mut self.zenith, rain, thunder, 0.75, 0.75);
        weather(&mut self.horizon, rain, thunder, 0.75, 0.75);
        weather(&mut self.glow, rain, thunder, 0.75, 0.75);
        lerp(&mut self.zenith, 0.72, 0.76, 0.95, self.cloud_flash * 0.45);
        lerp(&mut self.horizon, 0.72, 0.76, 0.95, self.cloud_flash * 0.45);
    }

    fn prepare_clouds(&mut self) {
        let dc = self.daylight;
        let m = self.moon_light;
        set(
            &mut self.cloud_top,
            mix(0.09 + m * 0.07, 1.0, dc),
            mix(0.1 + m * 0.08, 1.0, dc),
            mix(0.16 + m * 0.11, 1.0, dc),
        );
        set(
            &mut self.cloud_bottom,
            mix(0.05 + m * 0.03, 0.8, dc),
            mix(0.06 + m * 0.04, 0.82, dc),
            mix(0.1 + m * 0.06, 0.88, dc),
        );
        let warm = self.twilight * (1.0 - self.night * 0.6);
        let lift = dc.max(0.4);
        lerp(&mut self.cloud_top, 1.0 * lift, 0.7 * lift, 0.48 * lift, warm * 0.75);
        lerp(&mut self.cloud_bottom, 0.92 * lift, 0.5 * lift, 0.46 * lift, warm * 0.7);
        let (rain, thunder) = (self.rain, self.thunder);
        weather(&mut self.cloud_top, rain, thunder, 0.8, 0.85);
        weather(&mut self.cloud_bottom, rain, thunder, 0.8, 0.85);
        lerp(&mut self.cloud_top, 0.85, 0.88, 1.0, self.cloud_flash * 0.6);
        lerp(&mut self.cloud_bottom, 0.85, 0.88, 1.0, self.cloud_flash * 0.7);
        self.cloud_alpha = 0.8 + self.rain * 0.12;
        // Over a town, the clouds are lit from below by its light, their undersides most.
        let town = self.pollution.zenith_glow();
        let glow = self.pollution.glow;
        for k in 0..3 {
            self.cloud_bottom[k] = (self.cloud_bottom[k] + glow[k] * town * 1.6).min(1.0);
            self.cloud_top[k] = (self.cloud_top[k] + glow[k] * town * 0.8).min(1.0);
        }

        // And lose the blue of the night.
        let warmth = self.pollution.strength * self.night * 0.6;
        let top_lum = luminance(&self.cloud_top);
        let bottom_lum = luminance(&self.cloud_bottom);
        lerp(&mut self.cloud_top, top_lum * 1.15, top_lum * 0.98, top_lum * 0.82, warmth);
        lerp(&mut self.cloud_bottom, bottom_lum * 1.15, bottom_lum * 0.98, bottom_lum * 0.82, warmth);

        let dim = dc * 0.85 + 0.15;
        let dark = 1.0 - self.thunder * 0.4;
        set(&mut self.storm_top, 0.42 * dim * dark, 0.43 * dim * dark, 0.47 * dim * dark);
        set(&mut self.storm_bottom, 0.24 * dim * dark, 0.25 * dim * dark, 0.28 * dim * dark);
        for k in 0..3 {
            self.storm_bottom[k] = (self.storm_bottom[k] + glow[k] * town * 1.6).min(1.0);
            self.storm_top[k] = (self.storm_top[k] + glow[k] * town * 0.8).min(1.0);
        }
        lerp(&mut self.storm_top, 0.8, 0.82, 0.95, self.cloud_flash * 0.7);
        lerp(&mut self.storm_bottom, 0.75, 0.78, 0.92, self.cloud_flash * 0.8);
        self.storm_alpha = self.rain * 0.9;
    }

    fn prepare_sky_light(&mut self) {
        let h = self.sun_height;
        set(&mut self.sky_light, 1.0, 1.0, 1.0);
        let golden = smooth(0.6, 0.1, h) * smooth(-0.1, 0.05, h);
        lerp(&mut self.sky_light, 1.0, 0.88, 0.72, golden * 0.8);
        lerp(&mut self.sky_light, 1.0, 0.68, 0.5, self.twilight * (1.0 - self.night) * 0.75);
        lerp(&mut self.sky_light, 0.58, 0.7, 1.25, self.night);
        let mut lum = luminance(&self.sky_light);
        lerp(&mut self.sky_light, lum * 0.92, lum * 0.96, lum * 1.05, self.rain * 0.6);
        // A town's light, thrown back down by the air and the clouds, warms the night.
        let town = self.pollution.strength * self.night;
        lum = luminance(&self.sky_light);
        lerp(&mut self.sky_light, lum * 1.2, lum * 0.95, lum * 0.7, town * 0.6);
        let flash = self.bolt_flash.max(self.cloud_flash * 0.3);
        lerp(&mut self.sky_light, 0.88, 0.92, 1.15, flash);
        let clear = (1.0 - self.rain * WEATHER_DARKEN) * (1.0 - self.thunder * WEATHER_DARKEN);
        let mut night_darken = 11.0 + (0.5 - self.moon_light) * 2.4;
        // And lightens it: by up to two and a half levels under a city centre's sky, more when clouds throw it back.
        night_darken -= 2.5 * (self.pollution.strength as f64).powf(1.3) as f32 * (1.0 + self.rain * 0.4);
        self.sky_darken = (1.0 - self.daylight * clear) * night_darken * (1.0 - flash * 0.85);
    }

    /// The colour of the sky in a direction (a unit vector): from the horizon up to the zenith, the sunset glow along
    /// the horizon on the sun's side and a pink band opposite it, haze around the sun and the moon, and the glow of
    /// towns ([`LightPollution`]).
    pub fn sky_color(&self, dx: f32, dy: f32, dz: f32) -> [f32; 3] {
        let (mut r, mut g, mut b);
        if dy >= 0.0 {
            let t = (dy as f64).sqrt() as f32;
            r = mix(self.horizon[0], self.zenith[0], t);
            g = mix(self.horizon[1], self.zenith[1], t);
            b = mix(self.horizon[2], self.zenith[2], t);
        } else {
            let t = smooth(0.0, -0.3, dy);
            r = mix(self.horizon[0], self.horizon[0] * 0.35 + self.zenith[0] * 0.1, t);
            g = mix(self.horizon[1], self.horizon[1] * 0.35 + self.zenith[1] * 0.1, t);
            b = mix(self.horizon[2], self.horizon[2] * 0.35 + self.zenith[2] * 0.1, t);
        }

        if self.glow_strength > 0.0 {
            let hl = mth::sqrt(dx * dx + dz * dz);
            let sl = mth::sqrt(self.sun_x * self.sun_x + self.sun_z * self.sun_z);
            let toward = if hl > 1.0E-4 && sl > 1.0E-4 { (dx * self.sun_x + dz * self.sun_z) / (hl * sl) } else { 0.0 };
            let side = (toward + 1.0) * 0.5;
            let band = if dy >= 0.0 { ((-dy * 4.5) as f64).exp() as f32 } else { ((dy * 10.0) as f64).exp() as f32 };
            let w = (self.glow_strength * side * side * side * band).min(0.9);
            r = mix(r, self.glow[0], w);
            g = mix(g, self.glow[1], w);
            b = mix(b, self.glow[2], w);
            let away = (1.0 - toward) * 0.5;
            let venus = self.glow_strength * away * away * ((-(dy - 0.1).abs() * 10.0) as f64).exp() as f32 * 0.3;
            r = mix(r, 0.75 * self.daylight.max(0.3), venus);
            g = mix(g, 0.52 * self.daylight.max(0.3), venus);
            b = mix(b, 0.64 * self.daylight.max(0.3), venus);
        }

        let to_sun = dx * self.sun_x + dy * self.sun_y + dz * self.sun_z;
        if to_sun > 0.0 && self.halo_strength > 0.0 {
            // Only a broad brightening here: the bright haze close around the sun is drawn as a glow with it.
            let t2 = to_sun * to_sun;
            let hz = (t2 * t2 * 0.1 + t2 * 0.05) * self.halo_strength;
            r += self.halo[0] * hz;
            g += self.halo[1] * hz;
            b += self.halo[2] * hz;
        } else if to_sun < 0.0 && self.night > 0.0 {
            let t2 = to_sun * to_sun;
            let hz = t2 * t2 * t2 * t2 * self.night * self.moon_light * (1.0 - self.rain);
            r += 0.05 * hz;
            g += 0.07 * hz;
            b += 0.11 * hz;
        }

        let town = self.pollution.glow_along(dx, dy, dz);
        r += self.pollution.glow[0] * town;
        g += self.pollution.glow[1] * town;
        b += self.pollution.glow[2] * town;
        [r.min(1.0), g.min(1.0), b.min(1.0)]
    }

    /// The fog's colour looking along a direction: the sky just above the horizon that way, tinted by the biome,
    /// paled by mist and by falling snow, and darkened as the camera goes where the sky cannot reach.
    pub fn fog_color(&self, dx: f32, dy: f32, dz: f32, light: &dyn WorldLightColor) -> [f32; 3] {
        let (mut dx, mut dz) = (dx, dz);
        let mut hl = mth::sqrt(dx * dx + dz * dz);
        let ey = clamp(dy * 0.3) * 0.15 + 0.03;
        if hl < 1.0E-4 {
            dx = 1.0;
            dz = 0.0;
            hl = 1.0;
        }
        let s = mth::sqrt(1.0 - ey * ey) / hl;
        let mut out = self.sky_color(dx * s, ey, dz * s);
        let w = self.tint_weight;
        out[0] *= 1.0 - w + w * self.tint_r;
        out[1] *= 1.0 - w + w * self.tint_g;
        out[2] *= 1.0 - w + w * self.tint_b;
        if self.mist > 0.0 {
            let bright = self.daylight * 0.85 + 0.15;
            let mw = self.mist * 0.6;
            out[0] = mix(out[0], mix(self.horizon[0], 0.86 * bright, 0.7), mw);
            out[1] = mix(out[1], mix(self.horizon[1], 0.88 * bright, 0.7), mw);
            out[2] = mix(out[2], mix(self.horizon[2], 0.92 * bright, 0.7), mw);
        }
        if self.rain > 0.0 && self.snow_covered {
            let bright = self.daylight * 0.8 + 0.2;
            lerp(&mut out, 0.84 * bright, 0.87 * bright, 0.94 * bright, self.rain * 0.45);
        }
        // Where the sky cannot reach, the fog takes the colour of the light there, much darker.
        let open = self.camera_sky / 15.0;
        if open < 1.0 {
            let cave = light.color_at(0.0, self.camera_block);
            let closed = 1.0 - open * open;
            out[0] = mix(out[0], cave[0] * 0.45, closed);
            out[1] = mix(out[1], cave[1] * 0.45, closed);
            out[2] = mix(out[2], cave[2] * 0.45, closed);
        }
        out
    }

    /// How much the fog closes in, 0 to about 0.8: with rain, thunder and mist.
    pub fn get_fog_closing(&self) -> f32 {
        (self.rain * 0.35 + self.thunder * 0.15 + self.mist * 0.6).min(0.8)
    }

    /// The colour of water or lava seen from inside it: water by the light where the camera is, lava by its own
    /// glow. The Java took the liquid's `Material`.
    pub fn liquid_color(&self, lava: bool, world_light: &dyn WorldLightColor) -> [f32; 3] {
        if lava {
            [0.62, 0.16, 0.02]
        } else {
            let light = world_light.color_at(self.camera_sky, self.camera_block);
            let lum = (luminance(&light) * 1.2 + 0.08).min(1.0);
            let mut out = [0.04 * lum, 0.2 * lum, 0.34 * lum];
            // Torchlight under water warms the murk a little.
            out[0] += (light[0] - light[2]) * 0.05;
            out
        }
    }

    /// Hands the shaders the sky and the fog for the frame about to be drawn (see
    /// `assets/shaders/include/frame.wgsl`): the colours [`Self::sky_color`] and [`Self::fog_color`] are made of, so
    /// the shaders work out the same colours for every pixel, and the haze, the ground mist and the sunlight in them.
    pub fn write_frame(&self, frame: &mut FrameUniforms, light: &dyn WorldLightColor) {
        frame.set_rgb(FrameUniforms::ZENITH, self.zenith, self.daylight);
        frame.set_rgb(FrameUniforms::HORIZON, self.horizon, self.night * self.moon_light * (1.0 - self.rain));
        frame.set_rgb(FrameUniforms::GLOW, self.glow, self.glow_strength);
        frame.set_rgb(FrameUniforms::HALO, self.halo, self.halo_strength);
        frame.set(FrameUniforms::SUN_DIR, self.sun_x, self.sun_y, self.sun_z, self.sun_height);
        let w = self.tint_weight;
        frame.set(
            FrameUniforms::FOG_TINT,
            1.0 - w + w * self.tint_r,
            1.0 - w + w * self.tint_g,
            1.0 - w + w * self.tint_b,
            0.0,
        );
        let bright = self.daylight * 0.85 + 0.15;
        frame.set(
            FrameUniforms::MIST,
            mix(self.horizon[0], 0.86 * bright, 0.7),
            mix(self.horizon[1], 0.88 * bright, 0.7),
            mix(self.horizon[2], 0.92 * bright, 0.7),
            self.mist * 0.6,
        );
        let snowing = self.rain > 0.0 && self.snow_covered;
        let snow_bright = self.daylight * 0.8 + 0.2;
        frame.set(
            FrameUniforms::SNOW,
            0.84 * snow_bright,
            0.87 * snow_bright,
            0.94 * snow_bright,
            if snowing { self.rain * 0.45 } else { 0.0 },
        );
        let open = self.camera_sky / 15.0;
        let cave = light.color_at(0.0, self.camera_block);
        frame.set(
            FrameUniforms::CAVE,
            cave[0] * 0.45,
            cave[1] * 0.45,
            cave[2] * 0.45,
            if open < 1.0 { 1.0 - open * open } else { 0.0 },
        );
        // Clear air hazes the far distance a little, rain more; morning mist lies in the low ground; and haze between
        // the camera and the sun lights up with it.
        let haze = (0.0007 + self.rain * 0.0035 + self.mist * 0.002) * (0.35 + 0.65 * self.daylight);
        let ground_mist = self.mist * 0.045;
        let scatter = self.halo_strength * (1.0 - self.rain) * 0.55;
        frame.set(FrameUniforms::HAZE, haze, ground_mist, 68.0, scatter);
        frame.set_rgb(FrameUniforms::SCATTER, self.halo, 0.0);
        self.pollution.write_frame(frame);
    }

    /// The Nether's fog, glowing slowly between deep red and orange.
    pub fn nether_fog_color(&self) -> [f32; 3] {
        let pulse = 0.5 + 0.5 * mth::sin(self.time * 0.021) * mth::sin(self.time * 0.0067 + 1.0);
        [mix(0.2, 0.3, pulse), mix(0.035, 0.09, pulse), mix(0.03, 0.035, pulse)]
    }

    /// The state that eases from tick to tick, for parity tests: wind, cloud drift, wetness, mist, aurora, sheet
    /// flash, tint, camera light, luck and flicker, in the Java's field order.
    #[doc(hidden)]
    pub fn tick_state(&self) -> Vec<f64> {
        vec![
            self.flicker as f64,
            self.flicker_speed as f64,
            self.wind as f64,
            self.o_wind as f64,
            self.cloud_x,
            self.cloud_z,
            self.o_cloud_x,
            self.o_cloud_z,
            self.wetness as f64,
            self.o_wetness as f64,
            self.mist_level as f64,
            self.o_mist_level as f64,
            self.aurora_level as f64,
            self.o_aurora_level as f64,
            self.sheet_flash as f64,
            self.o_sheet_flash as f64,
            self.sheet_flash_ticks as f64,
            self.thunder_delay as f64,
            self.tint_r as f64,
            self.tint_g as f64,
            self.tint_b as f64,
            self.tint_weight as f64,
            self.camera_sky as f64,
            self.camera_block as f64,
            self.luck_day as f64,
            if self.misty_morning { 1.0 } else { 0.0 },
            self.aurora_chance as f64,
        ]
    }
}

/// `Atmosphere.weather`: greys and darkens a colour for rain and thunder, as b1.7.3 does to its sky (by how much for
/// each).
fn weather(c: &mut [f32; 3], rain: f32, thunder: f32, rain_weight: f32, thunder_weight: f32) {
    if rain > 0.0 {
        let mid = luminance(c) * 0.6;
        let w = rain * rain_weight;
        c[0] = mix(c[0], mid, w);
        c[1] = mix(c[1], mid, w);
        c[2] = mix(c[2], mid, w);
    }
    if thunder > 0.0 {
        let mid = luminance(c) * 0.2;
        let w = thunder * thunder_weight;
        c[0] = mix(c[0], mid, w);
        c[1] = mix(c[1], mid, w);
        c[2] = mix(c[2], mid, w);
    }
}
