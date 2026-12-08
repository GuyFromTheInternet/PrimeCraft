//! The wind in the open two metres up (Java: `client.renderer.Wind`).
//!
//! It is the weather's mean wind (see the atmosphere: half a metre a second in fair weather, a light breeze of two in
//! the rain, a fresh one of four and a half in a storm, blowing within about 50 degrees of east) with gusts and lulls
//! in it, the gusts up to twice it. The gusts are a pattern of stronger and weaker air, tens of blocks across, carried
//! along with the wind as it blows, so that a gust sweeps through a wood and on rather than everywhere at once; with
//! the up and down draughts in them. The snow and the rain take their drift from here; particles and falling leaves
//! from the wind as the ground and the blocks round them leave it (the client's `LocalWind`).
//!
//! The waves are `Math.sin` of doubles: [`pc_core::java::sin`], so the gusts are the JVM's to the bit.

use pc_core::{java, mth};
use std::f64::consts::PI;

/// How fast the air moves at the weather's full strength of 1 (a storm), in blocks a tick: about 4.4 metres a second.
pub const SPEED: f32 = 0.22;
const TAU: f64 = PI * 2.0;
/// The gusts: waves over the ground, each its wave numbers along x and z (radians a block), its phase and its weight.
/// The longest are some 50 blocks from crest to crest, and lie across the wind more than along it.
const GUSTS: [[f64; 4]; 4] = [
    [TAU / 53.0, TAU / 170.0, 0.0, 0.45],
    [-TAU / 140.0, TAU / 41.0, 1.3, 0.3],
    [TAU / 23.0, -TAU / 31.0, 4.1, 0.2],
    [TAU / 13.0, TAU / 19.0, 2.6, 0.12],
];
/// The up and down draughts, smaller, in the same way.
const DRAUGHTS: [[f64; 4]; 2] = [[TAU / 17.0, TAU / 29.0, 0.7, 0.6], [-TAU / 11.0, TAU / 23.0, 3.3, 0.4]];

/// See the module documentation.
#[derive(Clone, Debug, PartialEq)]
pub struct Wind {
    strength: f32,
    dir_x: f32,
    dir_z: f32,
    /// How far the air has moved since the world was loaded, in blocks: the gusts are carried along with it.
    air_x: f64,
    air_z: f64,
    o_air_x: f64,
    o_air_z: f64,
}

impl Default for Wind {
    fn default() -> Self {
        Self::new()
    }
}

impl Wind {
    /// Still air, blowing toward +x.
    pub fn new() -> Self {
        Self { strength: 0.0, dir_x: 1.0, dir_z: 0.0, air_x: 0.0, air_z: 0.0, o_air_x: 0.0, o_air_z: 0.0 }
    }

    /// Moves the air on by a tick of the weather's wind: strength 0.12 (calm) to 1 (a storm), angle in radians from
    /// +x. The atmosphere calls it each tick.
    pub fn tick(&mut self, strength: f32, angle: f32) {
        self.strength = strength;
        self.dir_x = mth::cos(angle);
        self.dir_z = mth::sin(angle);
        self.o_air_x = self.air_x;
        self.o_air_z = self.air_z;
        self.air_x += (self.dir_x * strength * SPEED) as f64;
        self.air_z += (self.dir_z * strength * SPEED) as f64;
    }

    /// The weather's wind: 0.12 (calm) to 1 (a storm).
    pub fn strength(&self) -> f32 {
        self.strength
    }

    /// The way the wind blows, a unit vector: x.
    pub fn dir_x(&self) -> f32 {
        self.dir_x
    }

    /// The way the wind blows, a unit vector: z.
    pub fn dir_z(&self) -> f32 {
        self.dir_z
    }

    /// The share by which the gusts take the wind above its mean and the lulls below it: more in a storm.
    fn gustiness(&self) -> f32 {
        0.3 + 0.35 * 0.0f32.max(((self.strength - 0.12) / 0.88).min(1.0))
    }

    /// How strongly the wind blows at x, z against its mean: from a fifth of it in a lull to twice it in a strong
    /// gust. `a`: how far into the tick, for what is drawn each frame.
    pub fn gust_at(&self, x: f64, z: f64, a: f32) -> f32 {
        let px = x - (self.o_air_x + (self.air_x - self.o_air_x) * a as f64);
        let pz = z - (self.o_air_z + (self.air_z - self.o_air_z) * a as f64);
        let mut g = 0.0;
        for w in &GUSTS {
            g += w[3] * java::sin(px * w[0] + pz * w[1] + w[2]);
        }
        0.2f64.max(1.0 + self.gustiness() as f64 * g * 1.6) as f32
    }

    /// The wind at x, y, z in blocks a tick, as x, y, z: the mean wind, gusting, and the draughts in the gusts, up and
    /// down at up to a sixth of its speed.
    pub fn velocity_at(&self, x: f64, y: f64, z: f64) -> [f32; 3] {
        let speed = self.strength * SPEED * self.gust_at(x, z, 1.0);
        let px = x - self.air_x;
        let pz = z - self.air_z;
        let mut d = 0.0;
        for w in &DRAUGHTS {
            d += w[3] * java::sin(px * w[0] + pz * w[1] + y * 0.3 + w[2]);
        }
        [self.dir_x * speed, (d * speed as f64 / 6.0) as f32, self.dir_z * speed]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn still_air_does_not_move() {
        let wind = Wind::new();
        assert_eq!(wind.velocity_at(3.5, 70.0, -2.0), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn gusts_stay_between_a_fifth_and_more_than_the_mean() {
        let mut wind = Wind::new();
        for _ in 0..200 {
            wind.tick(1.0, 0.3);
        }
        for i in 0..400 {
            let g = wind.gust_at(i as f64 * 3.7, i as f64 * -1.3, 0.5);
            assert!((0.2..=2.2).contains(&g), "{g}");
        }
    }
}
