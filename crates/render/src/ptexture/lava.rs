//! Still lava (Java: `ptexture.LavaTexture`).

use super::dynamic::{AnimationContext, DynamicBase, DynamicTexture, TargetAtlas};
use pc_core::mth;

pub struct LavaTexture {
    base: DynamicBase,
    current: [f32; 256],
    next: [f32; 256],
    heat: [f32; 256],
    heata: [f32; 256],
}

impl Default for LavaTexture {
    fn default() -> Self {
        Self::new()
    }
}

impl LavaTexture {
    pub fn new() -> Self {
        Self {
            base: DynamicBase::new(TargetAtlas::Blocks),
            current: [0.0; 256],
            next: [0.0; 256],
            heat: [0.0; 256],
            heata: [0.0; 256],
        }
    }
}

/// One tick of the lava's heat, shared with [`super::lava_side`]: the next values, then the heat itself, a texel at a
/// time, so that a texel reads its neighbours' heat partly from this tick and partly from the last, as the Java did.
pub(super) fn step(
    random: &mut pc_core::java::JavaRandom,
    current: &mut [f32; 256],
    next: &mut [f32; 256],
    heat: &mut [f32; 256],
    heata: &mut [f32; 256],
) {
    let pi = std::f32::consts::PI;
    for x in 0..16i32 {
        for y in 0..16i32 {
            let mut pow = 0.0f32;
            let xxo = (mth::sin(y as f32 * pi * 2.0 / 16.0) * 1.2) as i32;
            let yyo = (mth::sin(x as f32 * pi * 2.0 / 16.0) * 1.2) as i32;
            for xx in x - 1..=x + 1 {
                for yy in y - 1..=y + 1 {
                    let xi = (xx + xxo) & 15;
                    let yi = (yy + yyo) & 15;
                    pow += current[(xi + yi * 16) as usize];
                }
            }
            let i = (x + y * 16) as usize;
            let at = |dx: i32, dy: i32| heat[(((x + dx) & 15) + ((y + dy) & 15) * 16) as usize];
            next[i] = pow / 10.0 + (at(0, 0) + at(1, 0) + at(1, 1) + at(0, 1)) / 4.0 * 0.8;
            heat[i] += heata[i] * 0.01;
            if heat[i] < 0.0 {
                heat[i] = 0.0;
            }
            heata[i] -= 0.06;
            if random.next_double() < 0.005 {
                heata[i] = 1.5;
            }
        }
    }
    std::mem::swap(next, current);
}

/// The colour of lava at a heat of `pow`, 0 to 1 after doubling.
pub(super) fn colour(base: &mut DynamicBase, i: usize, value: f32) {
    let pp = (value * 2.0).clamp(0.0, 1.0);
    let r = (pp * 100.0 + 155.0) as i32;
    let g = (pp * pp * 255.0) as i32;
    let b = (pp * pp * pp * pp * 128.0) as i32;
    base.put(i, r, g, b, 255);
}

impl DynamicTexture for LavaTexture {
    fn base(&self) -> &DynamicBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DynamicBase {
        &mut self.base
    }

    fn target(&self) -> &str {
        "lava_still"
    }

    fn restart(&mut self, seed: i64) {
        self.base.random.set_seed(seed);
        for array in [&mut self.current, &mut self.next, &mut self.heat, &mut self.heata] {
            array.fill(0.0);
        }
    }

    fn tick(&mut self, _context: &AnimationContext) {
        step(&mut self.base.random, &mut self.current, &mut self.next, &mut self.heat, &mut self.heata);
        for i in 0..256 {
            colour(&mut self.base, i, self.current[i]);
        }
    }
}
