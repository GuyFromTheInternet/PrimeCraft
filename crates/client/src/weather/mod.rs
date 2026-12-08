//! The weather's part of the client's tick (Java: `GameRenderer.tick`'s weather and `GameRenderer.tickRain`).
//!
//! While it rains, drops splash up off the ground round the camera, the rain hisses on lava as smoke, and now and then
//! the rain is heard where a drop fell: muffled when the camera is under cover and the drop above it. The snow's map of
//! columns ([`SnowFall::tick`]) is brought up to date round the camera every tick. `GameRenderer` is WP17's; its
//! weather lives here, with the count of ticks the rain's streaks scroll by.

use crate::particle::ParticleEngine;
use crate::particle::smoke::SmokeParticle;
use crate::particle::water_drop::WaterDropParticle;
use pc_core::{JavaRandom, mth};
use pc_render::weather::snow_fall::SnowFall;
use pc_world::block::blocks;
use pc_world::level::Level;
use pc_world::material;

/// See the module documentation.
pub struct Weather {
    /// `GameRenderer.tick`: the ticks the world has moved. The rain's streaks scroll with it.
    pub tick: i32,
    /// `GameRenderer.random`, seeded afresh each tick it rains.
    random: JavaRandom,
    rain_sound_ticks: i32,
}

impl Default for Weather {
    fn default() -> Self {
        Self::new()
    }
}

impl Weather {
    pub fn new() -> Self {
        Self { tick: 0, random: JavaRandom::new(0), rain_sound_ticks: 0 }
    }

    /// The weather's part of `GameRenderer.tick`, for the camera entity at `camera`: the clock moves on while the
    /// world does (the test harness can hold it still, and the drops hang where they are); the snow's map of columns
    /// is looked at round the camera whether it does or not; then, while it moves, the rain splashes. The atmosphere
    /// ticks after, as `GameRenderer.tick` has it; its owner ticks it.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        level: &mut Level,
        snow: &mut SnowFall,
        particles: &mut ParticleEngine,
        camera: [f64; 3],
        fancy: bool,
        world_moving: bool,
    ) {
        if world_moving {
            self.tick = self.tick.wrapping_add(1);
        }
        snow.tick(level, camera[0], camera[2]);
        if world_moving {
            self.tick_rain(level, particles, camera, fancy);
        }
    }

    /// `tickRain`: up to a hundred drops a tick land round the camera, in a storm, as many fewer as the rain is
    /// lighter (half as many with Fast graphics): each splashes up off the block it lands on, or hisses into smoke on
    /// lava. One drop in all is heard, now and then.
    pub fn tick_rain(&mut self, level: &mut Level, particles: &mut ParticleEngine, camera: [f64; 3], fancy: bool) {
        let mut rain_level = level.get_rain_level(1.0);
        if !fancy {
            rain_level /= 2.0;
        }
        if rain_level == 0.0 {
            return;
        }
        self.random.set_seed((self.tick as i64).wrapping_mul(312987231));
        let [mx, my, mz] = camera;
        let x0 = mth::floor_f64(mx);
        let y0 = mth::floor_f64(my);
        let z0 = mth::floor_f64(mz);
        let r = 10;
        let (mut x, mut y, mut z) = (0.0f64, 0.0f64, 0.0f64);
        let mut count = 0;
        let drops = (100.0 * rain_level * rain_level) as i32;
        for _ in 0..drops {
            let xt = x0 + self.random.next_int_bounded(r) - self.random.next_int_bounded(r);
            let zt = z0 + self.random.next_int_bounded(r) - self.random.next_int_bounded(r);
            let yt = level.get_top_solid_block(xt, zt);
            let tile = level.get_tile(xt, yt - 1, zt);
            if yt <= y0 + r && yt >= y0 - r && level.get_biome_source().get_biome(xt, zt).can_rain() {
                let xa = self.random.next_float();
                let za = self.random.next_float();
                if tile > 0 {
                    let Some(block) = blocks().get(tile) else { continue };
                    // `Tile.tiles[tile].yy0`: the block's shape there (Java read whatever shape it was last set to).
                    let yy0 = block.get_shape(level, xt, yt - 1, zt).y0;
                    let px = (xt as f32 + xa) as f64;
                    let py = (yt as f32 + 0.1) as f64 - yy0;
                    let pz = (zt as f32 + za) as f64;
                    if *block.material() == material::LAVA {
                        let id = particles.next_id();
                        particles.add(Box::new(SmokeParticle::new(id, px, py, pz, 0.0, 0.0, 0.0, 1.0)));
                    } else {
                        count += 1;
                        if self.random.next_int_bounded(count) == 0 {
                            x = px;
                            y = py;
                            z = pz;
                        }
                        let id = particles.next_id();
                        particles.add(Box::new(WaterDropParticle::new(id, px, py, pz)));
                    }
                }
            }
        }
        if count > 0 {
            let ticks = self.rain_sound_ticks;
            self.rain_sound_ticks += 1;
            if self.random.next_int_bounded(3) < ticks {
                self.rain_sound_ticks = 0;
                let covered = level.get_top_solid_block(x0, z0) > y0;
                if y > my + 1.0 && covered {
                    level.play_sound(x, y, z, "ambient.weather.rain", 0.1, 0.5);
                } else {
                    level.play_sound(x, y, z, "ambient.weather.rain", 0.2, 1.0);
                }
            }
        }
    }
}
