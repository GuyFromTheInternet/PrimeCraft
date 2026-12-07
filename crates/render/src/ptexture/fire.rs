//! One of the two layers of fire (Java: `ptexture.FireTexture`): heat rising from a random bottom row, 16 by 20, of
//! which the top 16 rows are drawn.

use super::dynamic::{AnimationContext, DynamicBase, DynamicTexture, TargetAtlas};

pub struct FireTexture {
    base: DynamicBase,
    current: [f32; 320],
    next: [f32; 320],
    layer: i32,
}

impl FireTexture {
    pub fn new(layer: i32) -> Self {
        Self { base: DynamicBase::new(TargetAtlas::Blocks), current: [0.0; 320], next: [0.0; 320], layer }
    }
}

impl DynamicTexture for FireTexture {
    fn base(&self) -> &DynamicBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DynamicBase {
        &mut self.base
    }

    fn target(&self) -> &str {
        if self.layer == 0 { "fire_layer_0" } else { "fire_layer_1" }
    }

    fn restart(&mut self, seed: i64) {
        self.base.random.set_seed(seed);
        self.current.fill(0.0);
        self.next.fill(0.0);
    }

    fn tick(&mut self, _context: &AnimationContext) {
        for x in 0..16i32 {
            for y in 0..20i32 {
                let mut count = 18;
                let mut pow = self.current[(x + (y + 1) % 20 * 16) as usize] * count as f32;
                for xi in x - 1..=x + 1 {
                    for yi in y..=y + 1 {
                        if xi >= 0 && yi >= 0 && xi < 16 && yi < 20 {
                            pow += self.current[(xi + yi * 16) as usize];
                        }
                        count += 1;
                    }
                }
                let i = (x + y * 16) as usize;
                self.next[i] = pow / (count as f32 * 1.06);
                if y >= 19 {
                    let r = &mut self.base.random;
                    // The float constants widen to double, as in the Java: 0.1F is 0.10000000149011612.
                    let value = r.next_double() * r.next_double() * r.next_double() * 4.0
                        + r.next_double() * 0.1f32 as f64
                        + 0.2f32 as f64;
                    self.next[i] = value as f32;
                }
            }
        }
        std::mem::swap(&mut self.next, &mut self.current);
        for i in 0..256 {
            let pp = (self.current[i] * 1.8).clamp(0.0, 1.0);
            let r = (pp * 155.0 + 100.0) as i32;
            let g = (pp * pp * 255.0) as i32;
            let b = (pp * pp * pp * pp * pp * pp * pp * pp * pp * pp * 255.0) as i32;
            let a = if pp < 0.5 { 0 } else { 255 };
            self.base.put(i, r, g, b, a);
        }
    }
}
