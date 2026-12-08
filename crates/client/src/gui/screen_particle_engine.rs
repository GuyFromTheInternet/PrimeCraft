//! `ScreenParticleEngine`: a screen's particles, ticked and drawn over it (Java:
//! `net.minecraft.client.gui.ScreenParticleEngine`).

use super::gui_component::GuiComponent;
use super::gui_graphics::GuiGraphics;
use super::screen_particle::ScreenParticle;

/// See the module docs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScreenParticleEngine {
    pub gc: GuiComponent,
    pub particles: Vec<ScreenParticle>,
}

impl ScreenParticleEngine {
    /// `add(particle)`.
    pub fn add(&mut self, p: ScreenParticle) {
        self.particles.push(p);
    }

    /// `tick()`: each particle moves on; those that died go.
    pub fn tick(&mut self) {
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.save_old();
            p.tick();
            if p.removed {
                self.particles.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// `render(a)`: each particle as the 8 x 8 `screen_particle` sprite in its colour, between its last two places.
    pub fn render(&self, g: &mut GuiGraphics<'_>, a: f32) {
        let a = a as f64;
        for p in &self.particles {
            let x = (p.xo + (p.x - p.xo) * a - 4.0) as i32;
            let y = (p.yo + (p.y - p.yo) * a - 4.0) as i32;
            let alpha = (p.ao + (p.a - p.ao) * a) as f32;
            let r = (p.ro + (p.r - p.ro) * a) as f32;
            let gr = (p.go + (p.g - p.go) * a) as f32;
            let b = (p.bo + (p.b - p.bo) * a) as f32;
            g.color(r, gr, b, alpha);
            self.gc.blit_sprite(g, "screen_particle", x, y, 8, 8);
        }
    }
}
