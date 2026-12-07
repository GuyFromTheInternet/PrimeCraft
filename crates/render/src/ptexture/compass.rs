//! The compass's face (Java: `ptexture.CompassTexture`): the item texture with a needle drawn over it, pointing at the
//! spawn, swinging after it with a little lag.

use super::clock::swing;
use super::dynamic::{AnimationContext, DynamicBase, DynamicTexture, TargetAtlas, read_image16};
use pc_assets::Assets;
use std::f64::consts::PI;

pub struct CompassTexture {
    base: DynamicBase,
    raw: [i32; 256],
    rot: f64,
    rota: f64,
}

impl CompassTexture {
    /// The compass, over the item texture `textures/items/compass`.
    pub fn new(assets: &Assets) -> Self {
        Self::with_image(read_image16(assets, "textures/items/compass"))
    }

    /// The compass over this 16 by 16 ARGB image.
    pub fn with_image(raw: [i32; 256]) -> Self {
        Self { base: DynamicBase::new(TargetAtlas::Items), raw, rot: 0.0, rota: 0.0 }
    }
}

impl DynamicTexture for CompassTexture {
    fn base(&self) -> &DynamicBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DynamicBase {
        &mut self.base
    }

    fn target(&self) -> &str {
        "compass"
    }

    fn restart(&mut self, seed: i64) {
        self.base.random.set_seed(seed);
        self.rot = 0.0;
        self.rota = 0.0;
    }

    fn tick(&mut self, context: &AnimationContext) {
        for i in 0..256 {
            let c = self.raw[i];
            self.base.put(i, c >> 16 & 0xFF, c >> 8 & 0xFF, c & 0xFF, c >> 24 & 0xFF);
        }
        let mut rott = 0.0f64;
        if let Some(world) = &context.world {
            let xa = world.spawn_x as f64 - world.player_x;
            let za = world.spawn_z as f64 - world.player_z;
            rott = (world.player_y_rot - 90.0) as f64 * PI / 180.0 - za.atan2(xa);
            if world.foggy {
                rott = self.base.random.next_double() * std::f32::consts::PI as f64 * 2.0;
            }
        }
        swing(&mut self.rot, &mut self.rota, rott);
        let sin = self.rot.sin();
        let cos = self.rot.cos();
        for d in -4..=4 {
            let x = (8.5 + cos * d as f64 * 0.3) as i32;
            let y = (7.5 - sin * d as f64 * 0.3 * 0.5) as i32;
            self.base.put((y * 16 + x) as usize, 100, 100, 100, 255);
        }
        for d in -8..=16 {
            let x = (8.5 + sin * d as f64 * 0.3) as i32;
            let y = (7.5 + cos * d as f64 * 0.3 * 0.5) as i32;
            let (r, g, b) = if d >= 0 { (255, 20, 20) } else { (100, 100, 100) };
            self.base.put((y * 16 + x) as usize, r, g, b, 255);
        }
    }
}
