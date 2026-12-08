//! `ScreenParticle`: a speck that flies over a screen and fades (Java: `net.minecraft.client.gui.ScreenParticle`).
//! b1.7.3 made none; the engine and its drawing are kept for whoever adds them.

/// See the module docs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScreenParticle {
    pub x: f64,
    pub y: f64,
    pub xo: f64,
    pub yo: f64,
    pub xa: f64,
    pub ya: f64,
    pub friction: f64,
    pub removed: bool,
    pub age: i32,
    pub lifetime: i32,
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
    pub ro: f64,
    pub go: f64,
    pub bo: f64,
    pub ao: f64,
}

impl ScreenParticle {
    /// `tick(engine)`: it moves, slows, falls, ages, and fades in its second half.
    pub fn tick(&mut self) {
        self.x += self.xa;
        self.y += self.ya;
        self.xa *= self.friction;
        self.ya *= self.friction;
        self.ya += 0.1;
        self.age += 1;
        if self.age > self.lifetime {
            self.remove();
        }
        self.a = 2.0 - self.age as f64 / self.lifetime as f64 * 2.0;
        if self.a > 1.0 {
            self.a = 1.0;
        }
        self.a *= self.a;
        self.a *= 0.5;
    }

    /// `saveOld()`: where it was, for drawing between ticks.
    pub fn save_old(&mut self) {
        self.ro = self.r;
        self.go = self.g;
        self.bo = self.b;
        self.ao = self.a;
        self.xo = self.x;
        self.yo = self.y;
    }

    pub fn remove(&mut self) {
        self.removed = true;
    }
}
