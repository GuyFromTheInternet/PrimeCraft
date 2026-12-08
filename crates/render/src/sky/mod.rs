//! The sky and the air: the weather's colours, the sun and the moon, the stars and the Milky Way, the clouds and the
//! glow of towns (Java: `Atmosphere`, `SkyRenderer`, `StarField`, `StarCatalogue`, `DeepSkyCatalogue`,
//! `CloudRenderer` and `LightPollution` in `net.minecraft.client.renderer`).
//!
//! The Java classes reached into `Minecraft` for the level, the camera and the options. Here they take them as
//! arguments, through the narrow inputs in this module, which the client fills:
//! - [`SkyLevel`]: what the sky reads from the level (time, weather, seed, dimension, light at the camera);
//! - [`SkyCamera`]: where the camera entity is;
//! - [`SkyOptions`]: the options that change the sky;
//! - [`WorldLightColor`]: the colour of the light at a light level, from WP16's `WorldLight`.
//!
//! What the Java did to the world from here (thunder through `level.playSound`) comes out as [`SkySound`]s, which the
//! client plays.

pub mod atmosphere;
pub mod cloud_renderer;
pub mod deep_sky_catalogue;
pub mod frame;
pub mod light_pollution;
pub(crate) mod sky_math;
pub mod sky_pass;
pub mod sky_renderer;
pub mod star_catalogue;
pub mod star_field;

pub use atmosphere::{Atmosphere, ShootingStar};
pub use cloud_renderer::CloudRenderer;
pub use deep_sky_catalogue::DeepSkyCatalogue;
pub use light_pollution::LightPollution;
pub use sky_renderer::SkyRenderer;
pub use star_catalogue::StarCatalogue;
pub use star_field::StarField;

use pc_world::dimension::Dimension;

/// What the sky reads from the level: `Level`'s fields and methods of the same names.
pub trait SkyLevel {
    /// Changes when the level is replaced by another (a new world, another dimension). The Java compared `Level`
    /// objects; a new identity clears the shooting stars and settles the atmosphere.
    fn identity(&self) -> u64;
    fn get_seed(&self) -> i64;
    /// The clock, which fast time runs on (`levelData.getTime()`).
    fn get_time(&self) -> i64;
    /// The clock less what fast time put on it: for what goes at the pace of the ticks.
    fn get_tick_time(&self) -> i64;
    /// The time of day the test harness holds the sky at, or -1.
    fn fixed_day_time(&self) -> i64;
    /// How many ticks of the clock a tick runs: 1 unless fast time is on.
    fn day_time_speed(&self) -> i32;
    /// The ticks left of a lightning bolt's flash, 0 for none.
    fn lightning_flash(&self) -> i32;
    fn get_rain_level(&self, a: f32) -> f32;
    /// Already multiplied by the rain, as `Level.getThunderLevel` is.
    fn get_thunder_level(&self, a: f32) -> f32;
    fn dimension(&self) -> &Dimension;
    /// `getLightColor(x, y, z, minBlock)`: the light at a block as `LightColor` packs it (sky light in bits 20 to 23,
    /// block light in bits 4 to 7).
    fn get_light_color(&self, x: i32, y: i32, z: i32, min_block: i32) -> i32;

    /// `Level.getTimeOfDay(a)`: where the sun is, 0 to 1 from noon.
    fn get_time_of_day(&self, a: f32) -> f32 {
        let fixed = self.fixed_day_time();
        if fixed >= 0 {
            self.dimension().get_time_of_day(fixed, 0.0)
        } else {
            self.dimension().get_time_of_day(self.get_time(), a * self.day_time_speed() as f32)
        }
    }
}

/// A level as plain values: what the client has of the level until WP13 brings the client's `Level`, and what tests
/// and examples set up. Light is full sky everywhere unless `light_color` says otherwise.
#[derive(Clone, Debug)]
pub struct SkyLevelState {
    pub identity: u64,
    pub seed: i64,
    pub time: i64,
    pub skipped_ticks: i64,
    pub fixed_day_time: i64,
    pub day_time_speed: i32,
    pub lightning_flash: i32,
    pub rain_level: f32,
    pub o_rain_level: f32,
    pub thunder_level: f32,
    pub o_thunder_level: f32,
    pub dimension: Dimension,
    /// What `get_light_color` answers everywhere.
    pub light_color: i32,
}

impl SkyLevelState {
    /// A clear level of a dimension at time 0, lit by the full sky.
    pub fn new(dimension: Dimension, seed: i64) -> Self {
        Self {
            identity: 1,
            seed,
            time: 0,
            skipped_ticks: 0,
            fixed_day_time: -1,
            day_time_speed: 1,
            lightning_flash: 0,
            rain_level: 0.0,
            o_rain_level: 0.0,
            thunder_level: 0.0,
            o_thunder_level: 0.0,
            dimension,
            light_color: 15 << 20,
        }
    }

    /// Sets the rain and thunder levels, now and the tick before alike.
    pub fn set_weather(&mut self, rain: f32, thunder: f32) {
        self.rain_level = rain;
        self.o_rain_level = rain;
        self.thunder_level = thunder;
        self.o_thunder_level = thunder;
    }
}

impl SkyLevel for SkyLevelState {
    fn identity(&self) -> u64 {
        self.identity
    }
    fn get_seed(&self) -> i64 {
        self.seed
    }
    fn get_time(&self) -> i64 {
        self.time
    }
    fn get_tick_time(&self) -> i64 {
        self.time - self.skipped_ticks
    }
    fn fixed_day_time(&self) -> i64 {
        self.fixed_day_time
    }
    fn day_time_speed(&self) -> i32 {
        self.day_time_speed
    }
    fn lightning_flash(&self) -> i32 {
        self.lightning_flash
    }
    fn get_rain_level(&self, a: f32) -> f32 {
        self.o_rain_level + (self.rain_level - self.o_rain_level) * a
    }
    fn get_thunder_level(&self, a: f32) -> f32 {
        (self.o_thunder_level + (self.thunder_level - self.o_thunder_level) * a) * self.get_rain_level(a)
    }
    fn dimension(&self) -> &Dimension {
        &self.dimension
    }
    fn get_light_color(&self, _x: i32, _y: i32, _z: i32, _min_block: i32) -> i32 {
        self.light_color
    }
}

/// The camera entity (`mc.cameraTargetPlayer`): its position this tick and the tick before, as `Entity` keeps them.
/// The clouds follow `xo`/`zo` across and `y_old` up, as the Java did.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct SkyCamera {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub xo: f64,
    pub zo: f64,
    pub y_old: f64,
    /// `Mob.getHeadHeight()`: the eyes above the feet.
    pub head_height: f32,
}

impl SkyCamera {
    /// A camera standing still at a place.
    pub fn at(x: f64, y: f64, z: f64, head_height: f32) -> Self {
        Self { x, y, z, xo: x, zo: z, y_old: y, head_height }
    }
}

/// The options the sky reads (`Options` fields of the same names).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SkyOptions {
    /// 1 (the darkest sky) to 9 (a city centre), on the Bortle scale.
    pub light_pollution: i32,
    /// 0 (far) to 3 (tiny).
    pub view_distance: i32,
    pub anaglyph3d: bool,
    pub fancy_graphics: bool,
}

impl Default for SkyOptions {
    /// The Java options' defaults.
    fn default() -> Self {
        Self { light_pollution: 1, view_distance: 0, anaglyph3d: false, fancy_graphics: true }
    }
}

/// `WorldLight.colorAt(sky, block)`: the colour of light at a sky and block light level (0 to 15, with fractions), on
/// something lit from all round. WP16 implements it for `WorldLight`.
pub trait WorldLightColor {
    fn color_at(&self, sky: f32, block: f32) -> [f32; 3];
}

/// A stand-in for WP16's world light: grey, as bright as the brighter of the two levels.
#[derive(Copy, Clone, Debug, Default)]
pub struct NeutralLight;

impl WorldLightColor for NeutralLight {
    fn color_at(&self, sky: f32, block: f32) -> [f32; 3] {
        let v = (sky.max(block) / 15.0).clamp(0.0, 1.0);
        [v; 3]
    }
}

/// A sound the sky makes in the world (`level.playSound(x, y, z, name, volume, pitch)`), for the client to play.
#[derive(Clone, Debug, PartialEq)]
pub struct SkySound {
    pub name: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub volume: f32,
    pub pitch: f32,
}
