//! The glow of towns over the night sky, as much of it as the Light Pollution option asks for, on the Bortle scale
//! (Java: `LightPollution`).
//!
//! Class 1 is the darkest sky on Earth (the sky as the game always had it), class 9 the middle of a big city. For each
//! class the brightness of the sky overhead (in magnitudes a square second of arc) and the faintest star the eye finds
//! there come from Bortle's descriptions; the rest follows from those:
//! - the sky's own glow, warm, brighter towards the horizon and most of all in domes over towns in a few directions;
//! - the stars fainter than the eye can find against it fade out, sooner low down;
//! - the Milky Way, the deep sky and the zodiacal light fade where their light sinks below a share of the glow;
//! - the clouds are lit from below, and the night is a little brighter and warmer.
//!
//! The shaders work out the same from what [`LightPollution::write_frame`] hands them
//! (`assets/shaders/include/pollution.wgsl`). A change of the option is eased in over half a second or so.

use super::sky_math::{ieee_remainder, mix};
use crate::gpu::frame_uniforms::FrameUniforms;
use pc_core::mth;

/// The brightness of the sky overhead, class by class, in magnitudes a square second of arc.
const SKY: [f32; 9] = [21.95, 21.75, 21.45, 21.05, 20.0, 19.0, 18.3, 17.7, 17.0];
/// The faintest star that still shows overhead, class by class: the eye's limit a third of a magnitude fainter, it
/// being where the star has half faded. Class 1 lets every star of the catalogue be.
const LIMIT: [f32; 9] = [9.5, 7.6, 7.1, 6.7, 6.1, 5.6, 5.1, 4.6, 4.1];
/// How much brighter the glow is at the horizon than overhead, in the mean round it.
const HORIZON: [f32; 9] = [0.0, 6.0, 12.0, 12.0, 9.0, 6.0, 4.0, 3.0, 2.2];
/// How much of that comes in domes over towns in a few directions, rather than all round.
const DOMES: [f32; 9] = [0.0, 0.9, 0.85, 0.7, 0.5, 0.35, 0.22, 0.14, 0.1];
/// The darkest sky's brightness as the screen shows it, which the glow is reckoned against.
pub const NIGHT_SKY: f32 = 0.016;
/// The domes: the way each lies (radians round from +x towards +z), how wide it is (radians), and how bright.
pub const DOME_WAYS: [f32; 3] = [3.58, 1.4, 5.58];
pub const DOME_WIDTHS: [f32; 3] = [0.45, 0.32, 0.28];
pub const DOME_STRENGTHS: [f32; 3] = [1.6, 0.9, 0.5];
/// The glow between the domes, and what makes the domes' mean round the horizon 1.
pub const DOME_FLOOR: f32 = 0.35;
pub const DOME_SCALE: f32 = 1.0 / (DOME_FLOOR + (1.6 * 0.45 + 0.9 * 0.32 + 0.5 * 0.28) * 0.2820948);

#[derive(Clone, Debug)]
pub struct LightPollution {
    bortle: f32,
    o_bortle: f32,
    /// For the frame: how much brighter than the darkest sky the sky overhead is, 0 for none (linear).
    pub excess: f32,
    /// For the frame: the magnitude of the faintest star that shows overhead.
    pub limit: f32,
    /// For the frame: as `HORIZON` and `DOMES`.
    pub horizon: f32,
    pub domes: f32,
    /// For the frame: the glow's colour times how much of it shows (none by day), on the screen's scale.
    pub glow: [f32; 3],
    /// For the frame: 0 (none) to 1 (class 9), a rough measure for what follows it loosely.
    pub strength: f32,
}

impl Default for LightPollution {
    fn default() -> Self {
        Self::new()
    }
}

impl LightPollution {
    pub fn new() -> Self {
        Self {
            bortle: 1.0,
            o_bortle: 1.0,
            excess: 0.0,
            limit: LIMIT[0],
            horizon: 0.0,
            domes: 0.0,
            glow: [0.0; 3],
            strength: 0.0,
        }
    }

    /// Eases towards the option's class, a tick at a time.
    pub fn tick(&mut self, target: i32) {
        self.o_bortle = self.bortle;
        self.bortle += (target as f32 - self.bortle) * 0.25;
        if (target as f32 - self.bortle).abs() < 0.002 {
            self.bortle = target as f32;
        }
    }

    /// Goes straight to the option's class.
    pub fn settle(&mut self, target: i32) {
        self.bortle = target as f32;
        self.o_bortle = target as f32;
    }

    /// Works out the glow for the frame: `a` is the part of the tick gone, `night` how dark it is (0 by day), `rain`
    /// the rain.
    pub fn prepare(&mut self, a: f32, night: f32, rain: f32) {
        let b = 1.0f32.max(9.0f32.min(self.o_bortle + (self.bortle - self.o_bortle) * a)) - 1.0;
        let i = (b as i32).min(7) as usize;
        let f = b - i as f32;
        let sky = SKY[i] + (SKY[i + 1] - SKY[i]) * f;
        self.excess = 10.0f64.powf(-0.4 * (sky - SKY[0]) as f64) as f32 - 1.0;
        self.limit = LIMIT[i] + (LIMIT[i + 1] - LIMIT[i]) * f;
        self.horizon = HORIZON[i] + (HORIZON[i + 1] - HORIZON[i]) * f;
        self.domes = DOMES[i] + (DOMES[i + 1] - DOMES[i]) * f;
        self.strength = b / 8.0;
        // Distant towns' light is the orange of sodium lamps; a city's own is a little whiter, with its LEDs. Clouds
        // throw it back down, so an overcast sky over a town glows far brighter than a clear one.
        let shows = night * night * (1.0 + 0.6 * rain) * NIGHT_SKY;
        let white = self.strength;
        self.glow[0] = mix(1.4, 1.3, white) * shows;
        self.glow[1] = mix(0.88, 0.95, white) * shows;
        self.glow[2] = mix(0.45, 0.65, white) * shows;
    }

    /// How much brighter than overhead the glow is along a direction (a unit vector): more towards the horizon, most
    /// where a dome of a town's light rises over it, and the same below the horizon as at it. As `pollutionProfile`
    /// in pollution.wgsl.
    pub fn profile(&self, dx: f32, dy: f32, dz: f32) -> f32 {
        if self.horizon <= 0.0 {
            return 1.0;
        }
        let way = (dz as f64).atan2(dx as f64) as f32;
        let mut dome = DOME_FLOOR;
        for k in 0..DOME_WAYS.len() {
            let d = ieee_remainder((way - DOME_WAYS[k]) as f64, std::f64::consts::PI * 2.0) as f32;
            let t = d / DOME_WIDTHS[k];
            dome += DOME_STRENGTHS[k] * ((-t * t) as f64).exp() as f32;
        }
        let k = mix(1.0, dome * DOME_SCALE, self.domes);
        let elevation = (0.0f32.max(1.0f32.min(dy)) as f64).asin().to_degrees() as f32;
        1.0 + self.horizon * k * ((-elevation / (5.0 + 6.0 * k)) as f64).exp() as f32
    }

    /// How much of [`Self::glow`] there is along a direction, as `pollutionGlow` in pollution.wgsl. On the screen's
    /// scale the glow grows as the square root of the light: a sky a hundred times brighter looks about ten times as
    /// bright.
    pub fn glow_along(&self, dx: f32, dy: f32, dz: f32) -> f32 {
        if self.excess <= 0.0 { 0.0 } else { mth::sqrt(1.0 + self.excess * self.profile(dx, dy, dz)) - 1.0 }
    }

    /// Hands the shaders what they need to work out the same (see `assets/shaders/include/frame.wgsl`).
    pub fn write_frame(&self, frame: &mut FrameUniforms) {
        frame.set(FrameUniforms::POLLUTION, self.excess, self.limit, self.horizon, self.domes);
        frame.set_rgb(FrameUniforms::POLLUTION_GLOW, self.glow, self.strength);
    }

    /// The glow overhead on the screen's scale, for the clouds and the light on the world.
    pub fn zenith_glow(&self) -> f32 {
        mth::sqrt(1.0 + self.excess) - 1.0
    }

    /// The class the option is being eased towards, and the class a tick ago: for parity tests.
    #[doc(hidden)]
    pub fn bortle(&self) -> (f32, f32) {
        (self.bortle, self.o_bortle)
    }
}
