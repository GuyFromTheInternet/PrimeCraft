//! The clock's face (Java: `ptexture.ClockTexture`): the dial turned to the time of day, drawn into the magenta
//! pixels of the clock's item texture, its needle swinging after the time with a little lag.

use super::dynamic::{AnimationContext, DynamicBase, DynamicTexture, TargetAtlas, read_image16};
use pc_assets::Assets;
use std::f64::consts::PI;

pub struct ClockTexture {
    base: DynamicBase,
    raw: [i32; 256],
    dial_raw: [i32; 256],
    rot: f64,
    rota: f64,
}

impl ClockTexture {
    /// The clock, over the item texture `textures/items/clock` and the dial `misc/dial`.
    pub fn new(assets: &Assets) -> Self {
        Self::with_images(read_image16(assets, "textures/items/clock"), read_image16(assets, "misc/dial"))
    }

    /// The clock over these 16 by 16 ARGB images: the item and the dial.
    pub fn with_images(raw: [i32; 256], dial_raw: [i32; 256]) -> Self {
        Self { base: DynamicBase::new(TargetAtlas::Items), raw, dial_raw, rot: 0.0, rota: 0.0 }
    }
}

/// How a needle turns towards `rott` from where it is, `rot`, turning at `rota`: the swing of the clock and the
/// compass alike.
pub(super) fn swing(rot: &mut f64, rota: &mut f64, rott: f64) {
    let mut rotd = rott - *rot;
    while rotd < -PI {
        rotd += PI * 2.0;
    }
    while rotd >= PI {
        rotd -= PI * 2.0;
    }
    rotd = rotd.clamp(-1.0, 1.0);
    *rota += rotd * 0.1;
    *rota *= 0.8;
    *rot += *rota;
}

impl DynamicTexture for ClockTexture {
    fn base(&self) -> &DynamicBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DynamicBase {
        &mut self.base
    }

    fn target(&self) -> &str {
        "clock"
    }

    fn restart(&mut self, seed: i64) {
        self.base.random.set_seed(seed);
        self.rot = 0.0;
        self.rota = 0.0;
    }

    fn tick(&mut self, context: &AnimationContext) {
        let pi_f = std::f32::consts::PI;
        let mut rott = 0.0f64;
        if let Some(world) = &context.world {
            rott = (-world.time_of_day * pi_f * 2.0) as f64;
            if world.foggy {
                rott = self.base.random.next_double() * pi_f as f64 * 2.0;
            }
        }
        swing(&mut self.rot, &mut self.rota, rott);
        let sin = self.rot.sin();
        let cos = self.rot.cos();
        for i in 0..256 {
            let c = self.raw[i];
            let (mut a, mut r, mut g, mut b) = (c >> 24 & 0xFF, c >> 16 & 0xFF, c >> 8 & 0xFF, c & 0xFF);
            if r == b && g == 0 && b > 0 {
                let xo = -((i % 16) as f64 / 15.0 - 0.5);
                let yo = (i / 16) as f64 / 15.0 - 0.5;
                let br = r;
                let x = ((xo * cos + yo * sin + 0.5) * 16.0) as i32;
                let y = ((yo * cos - xo * sin + 0.5) * 16.0) as i32;
                let d = self.dial_raw[((x & 15) + (y & 15) * 16) as usize];
                a = d >> 24 & 0xFF;
                r = (d >> 16 & 0xFF) * br / 255;
                g = (d >> 8 & 0xFF) * br / 255;
                b = (d & 0xFF) * br / 255;
            }
            self.base.put(i, r, g, b, a);
        }
    }
}
