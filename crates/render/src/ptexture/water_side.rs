//! Flowing water (Java: `ptexture.WaterSideTexture`): the frame runs down the sprite a texel a tick, tiled twice
//! across it.

use super::dynamic::{AnimationContext, DynamicBase, DynamicTexture, TargetAtlas};

pub struct WaterSideTexture {
    base: DynamicBase,
    current: [f32; 256],
    next: [f32; 256],
    heat: [f32; 256],
    heata: [f32; 256],
    tick_count: i32,
}

impl Default for WaterSideTexture {
    fn default() -> Self {
        Self::new()
    }
}

impl WaterSideTexture {
    pub fn new() -> Self {
        let mut base = DynamicBase::new(TargetAtlas::Blocks);
        base.replicate = 2;
        Self { base, current: [0.0; 256], next: [0.0; 256], heat: [0.0; 256], heata: [0.0; 256], tick_count: 0 }
    }
}

impl DynamicTexture for WaterSideTexture {
    fn base(&self) -> &DynamicBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DynamicBase {
        &mut self.base
    }

    fn target(&self) -> &str {
        "water_flow"
    }

    fn restart(&mut self, seed: i64) {
        self.base.random.set_seed(seed);
        for array in [&mut self.current, &mut self.next, &mut self.heat, &mut self.heata] {
            array.fill(0.0);
        }
        self.tick_count = 0;
    }

    fn tick(&mut self, _context: &AnimationContext) {
        self.tick_count += 1;
        for x in 0..16i32 {
            for y in 0..16i32 {
                let mut pow = 0.0f32;
                for yy in y - 2..=y {
                    let xi = x & 15;
                    let yi = yy & 15;
                    pow += self.current[(xi + yi * 16) as usize];
                }
                let i = (x + y * 16) as usize;
                self.next[i] = pow / 3.2 + self.heat[i] * 0.8;
            }
        }
        for x in 0..16 {
            for y in 0..16 {
                let i = x + y * 16;
                self.heat[i] += self.heata[i] * 0.05;
                if self.heat[i] < 0.0 {
                    self.heat[i] = 0.0;
                }
                self.heata[i] -= 0.3;
                if self.base.random.next_double() < 0.2 {
                    self.heata[i] = 0.5;
                }
            }
        }
        std::mem::swap(&mut self.next, &mut self.current);
        for i in 0..256i32 {
            let pow = self.current[((i - self.tick_count * 16) & 0xFF) as usize].clamp(0.0, 1.0);
            let pp = pow * pow;
            let r = (32.0 + pp * 32.0) as i32;
            let g = (50.0 + pp * 64.0) as i32;
            let b = 255;
            let a = (146.0 + pp * 50.0) as i32;
            self.base.put(i as usize, r, g, b, a);
        }
    }
}
