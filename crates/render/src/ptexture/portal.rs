//! The Nether portal (Java: `ptexture.PortalTexture`): 32 frames of two swirls, made once from `new Random(100)`, and
//! played one a tick.

use super::dynamic::{AnimationContext, DynamicBase, DynamicTexture, TargetAtlas};
use pc_core::java::JavaRandom;
use pc_core::mth;

pub struct PortalTexture {
    base: DynamicBase,
    time: i32,
    frames: Box<[[u8; 1024]; 32]>,
}

impl Default for PortalTexture {
    fn default() -> Self {
        Self::new()
    }
}

impl PortalTexture {
    pub fn new() -> Self {
        let mut random = JavaRandom::new(100);
        let mut frames = Box::new([[0u8; 1024]; 32]);
        let pi = std::f32::consts::PI;
        for (time, frame) in frames.iter_mut().enumerate() {
            for x in 0..16 {
                for y in 0..16 {
                    let mut pow = 0.0f32;
                    for i in 0..2 {
                        let xo = (i * 8) as f32;
                        let yo = (i * 8) as f32;
                        let mut xd = (x as f32 - xo) / 16.0 * 2.0;
                        let mut yd = (y as f32 - yo) / 16.0 * 2.0;
                        if xd < -1.0 {
                            xd += 2.0;
                        }
                        if xd >= 1.0 {
                            xd -= 2.0;
                        }
                        if yd < -1.0 {
                            yd += 2.0;
                        }
                        if yd >= 1.0 {
                            yd -= 2.0;
                        }
                        let dd = xd * xd + yd * yd;
                        let mut pp = (yd as f64).atan2(xd as f64) as f32
                            + (time as f32 / 32.0 * pi * 2.0 - dd * 10.0 + (i * 2) as f32) * (i * 2 - 1) as f32;
                        pp = (mth::sin(pp) + 1.0) / 2.0;
                        pp /= dd + 1.0;
                        pow += pp * 0.5;
                    }
                    pow += random.next_float() * 0.1;
                    let b = (pow * 100.0 + 155.0) as i32;
                    let r = (pow * pow * 200.0 + 55.0) as i32;
                    let g = (pow * pow * pow * pow * 255.0) as i32;
                    let a = (pow * 100.0 + 155.0) as i32;
                    let i = y * 16 + x;
                    frame[i * 4] = r as u8;
                    frame[i * 4 + 1] = g as u8;
                    frame[i * 4 + 2] = b as u8;
                    frame[i * 4 + 3] = a as u8;
                }
            }
        }
        Self { base: DynamicBase::new(TargetAtlas::Blocks), time: 0, frames }
    }
}

impl DynamicTexture for PortalTexture {
    fn base(&self) -> &DynamicBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DynamicBase {
        &mut self.base
    }

    fn target(&self) -> &str {
        "portal"
    }

    fn restart(&mut self, seed: i64) {
        self.base.random.set_seed(seed);
        self.time = 0;
    }

    fn tick(&mut self, _context: &AnimationContext) {
        self.time += 1;
        let source = &self.frames[(self.time & 31) as usize];
        for i in 0..256 {
            let [r, g, b, a] = [source[i * 4], source[i * 4 + 1], source[i * 4 + 2], source[i * 4 + 3]].map(i32::from);
            self.base.put(i, r, g, b, a);
        }
    }
}
