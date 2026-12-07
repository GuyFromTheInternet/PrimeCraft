//! Flowing lava (Java: `ptexture.LavaSideTexture`): still lava's heat, its frame running down the sprite a texel
//! every three ticks, tiled twice across it.

use super::dynamic::{AnimationContext, DynamicBase, DynamicTexture, TargetAtlas};
use super::lava::{colour, step};

pub struct LavaSideTexture {
    base: DynamicBase,
    current: [f32; 256],
    next: [f32; 256],
    heat: [f32; 256],
    heata: [f32; 256],
    tick_count: i32,
}

impl Default for LavaSideTexture {
    fn default() -> Self {
        Self::new()
    }
}

impl LavaSideTexture {
    pub fn new() -> Self {
        let mut base = DynamicBase::new(TargetAtlas::Blocks);
        base.replicate = 2;
        Self { base, current: [0.0; 256], next: [0.0; 256], heat: [0.0; 256], heata: [0.0; 256], tick_count: 0 }
    }
}

impl DynamicTexture for LavaSideTexture {
    fn base(&self) -> &DynamicBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DynamicBase {
        &mut self.base
    }

    fn target(&self) -> &str {
        "lava_flow"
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
        step(&mut self.base.random, &mut self.current, &mut self.next, &mut self.heat, &mut self.heata);
        for i in 0..256i32 {
            let value = self.current[((i - self.tick_count / 3 * 16) & 0xFF) as usize];
            colour(&mut self.base, i as usize, value);
        }
    }
}
