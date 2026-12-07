use super::{HitResult, Vec3};
use std::fmt;

/// `world.phys.AABB`: an axis-aligned box, `(x0, y0, z0)` to `(x1, y1, z1)`.
///
/// Every method that returned a new (pooled) box in Java returns a value here; `move_by` is the one that changed the
/// box in place in Java, and it still does.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Aabb {
    pub x0: f64,
    pub y0: f64,
    pub z0: f64,
    pub x1: f64,
    pub y1: f64,
    pub z1: f64,
}

impl Aabb {
    #[inline]
    pub const fn new(x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> Self {
        Self { x0, y0, z0, x1, y1, z1 }
    }

    /// `expand`: stretched by the movement `(xa, ya, za)`, on the side it moves toward.
    pub fn expand(&self, xa: f64, ya: f64, za: f64) -> Aabb {
        let mut b = *self;
        if xa < 0.0 {
            b.x0 += xa;
        }
        if xa > 0.0 {
            b.x1 += xa;
        }
        if ya < 0.0 {
            b.y0 += ya;
        }
        if ya > 0.0 {
            b.y1 += ya;
        }
        if za < 0.0 {
            b.z0 += za;
        }
        if za > 0.0 {
            b.z1 += za;
        }
        b
    }

    /// `grow`: larger by the amounts on every side.
    #[inline]
    pub fn grow(&self, xa: f64, ya: f64, za: f64) -> Aabb {
        Aabb::new(self.x0 - xa, self.y0 - ya, self.z0 - za, self.x1 + xa, self.y1 + ya, self.z1 + za)
    }

    /// `cloneMove`: a moved copy.
    #[inline]
    pub fn moved(&self, xa: f64, ya: f64, za: f64) -> Aabb {
        Aabb::new(self.x0 + xa, self.y0 + ya, self.z0 + za, self.x1 + xa, self.y1 + ya, self.z1 + za)
    }

    /// `clipXCollide`: how far `c` may move by `xa` along x before it meets this box.
    pub fn clip_x_collide(&self, c: &Aabb, mut xa: f64) -> f64 {
        if c.y1 <= self.y0 || c.y0 >= self.y1 {
            return xa;
        }
        if !(c.z1 <= self.z0) && !(c.z0 >= self.z1) {
            if xa > 0.0 && c.x1 <= self.x0 {
                let max = self.x0 - c.x1;
                if max < xa {
                    xa = max;
                }
            }
            if xa < 0.0 && c.x0 >= self.x1 {
                let max = self.x1 - c.x0;
                if max > xa {
                    xa = max;
                }
            }
        }
        xa
    }

    /// `clipYCollide`.
    pub fn clip_y_collide(&self, c: &Aabb, mut ya: f64) -> f64 {
        if c.x1 <= self.x0 || c.x0 >= self.x1 {
            return ya;
        }
        if !(c.z1 <= self.z0) && !(c.z0 >= self.z1) {
            if ya > 0.0 && c.y1 <= self.y0 {
                let max = self.y0 - c.y1;
                if max < ya {
                    ya = max;
                }
            }
            if ya < 0.0 && c.y0 >= self.y1 {
                let max = self.y1 - c.y0;
                if max > ya {
                    ya = max;
                }
            }
        }
        ya
    }

    /// `clipZCollide`.
    pub fn clip_z_collide(&self, c: &Aabb, mut za: f64) -> f64 {
        if c.x1 <= self.x0 || c.x0 >= self.x1 {
            return za;
        }
        if !(c.y1 <= self.y0) && !(c.y0 >= self.y1) {
            if za > 0.0 && c.z1 <= self.z0 {
                let max = self.z0 - c.z1;
                if max < za {
                    za = max;
                }
            }
            if za < 0.0 && c.z0 >= self.z1 {
                let max = self.z1 - c.z0;
                if max > za {
                    za = max;
                }
            }
        }
        za
    }

    /// `intersects`: the boxes overlap (touching faces do not count).
    #[inline]
    pub fn intersects(&self, c: &Aabb) -> bool {
        if c.x1 <= self.x0 || c.x0 >= self.x1 || c.y1 <= self.y0 || c.y0 >= self.y1 {
            return false;
        }
        !(c.z1 <= self.z0) && !(c.z0 >= self.z1)
    }

    /// `move`: moves this box in place.
    #[inline]
    pub fn move_by(&mut self, xa: f64, ya: f64, za: f64) -> &mut Self {
        self.x0 += xa;
        self.y0 += ya;
        self.z0 += za;
        self.x1 += xa;
        self.y1 += ya;
        self.z1 += za;
        self
    }

    /// `contains`: `p` is strictly inside.
    #[inline]
    pub fn contains(&self, p: Vec3) -> bool {
        if p.x <= self.x0 || p.x >= self.x1 || p.y <= self.y0 || p.y >= self.y1 {
            return false;
        }
        !(p.z <= self.z0) && !(p.z >= self.z1)
    }

    /// `getSize`: the mean of the three side lengths.
    #[inline]
    pub fn get_size(&self) -> f64 {
        let xs = self.x1 - self.x0;
        let ys = self.y1 - self.y0;
        let zs = self.z1 - self.z0;
        (xs + ys + zs) / 3.0
    }

    /// `shrink`: smaller by the amounts on every side.
    #[inline]
    pub fn shrink(&self, xa: f64, ya: f64, za: f64) -> Aabb {
        Aabb::new(self.x0 + xa, self.y0 + ya, self.z0 + za, self.x1 - xa, self.y1 - ya, self.z1 - za)
    }

    /// `clip`: where the segment from `a` to `b` first enters this box, as a tile hit whose block position is left at
    /// 0 for the caller to fill in, as in Java. `None` if it misses.
    pub fn clip(&self, a: Vec3, b: Vec3) -> Option<HitResult> {
        // In Java's order: x0, x1, y0, y1, z0, z1, with the facing each one means.
        let candidates = [
            (a.clip_x(b, self.x0).filter(|v| self.contains_x(*v)), 4),
            (a.clip_x(b, self.x1).filter(|v| self.contains_x(*v)), 5),
            (a.clip_y(b, self.y0).filter(|v| self.contains_y(*v)), 0),
            (a.clip_y(b, self.y1).filter(|v| self.contains_y(*v)), 1),
            (a.clip_z(b, self.z0).filter(|v| self.contains_z(*v)), 2),
            (a.clip_z(b, self.z1).filter(|v| self.contains_z(*v)), 3),
        ];
        // The first strictly nearest wins, as Java's chain of `<` comparisons picks it.
        let mut closest: Option<(Vec3, i32)> = None;
        for (hit, face) in candidates {
            if let Some(hit) = hit {
                if closest.is_none_or(|(c, _)| a.distance_to_sqr(hit) < a.distance_to_sqr(c)) {
                    closest = Some((hit, face));
                }
            }
        }
        closest.map(|(pos, face)| HitResult::Tile { x: 0, y: 0, z: 0, face, pos })
    }

    #[inline]
    fn contains_x(&self, v: Vec3) -> bool {
        v.y >= self.y0 && v.y <= self.y1 && v.z >= self.z0 && v.z <= self.z1
    }

    #[inline]
    fn contains_y(&self, v: Vec3) -> bool {
        v.x >= self.x0 && v.x <= self.x1 && v.z >= self.z0 && v.z <= self.z1
    }

    #[inline]
    fn contains_z(&self, v: Vec3) -> bool {
        v.x >= self.x0 && v.x <= self.x1 && v.y >= self.y0 && v.y <= self.y1
    }
}

impl fmt::Display for Aabb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "box[{:?}, {:?}, {:?} -> {:?}, {:?}, {:?}]", self.x0, self.y0, self.z0, self.x1, self.y1, self.z1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_hits_the_near_face() {
        let unit = Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let hit = unit.clip(Vec3::new(0.5, 3.0, 0.5), Vec3::new(0.5, -3.0, 0.5)).unwrap();
        assert!(matches!(hit, HitResult::Tile { face: 1, .. }));
        assert_eq!(hit.pos(), Vec3::new(0.5, 1.0, 0.5));
        assert!(unit.clip(Vec3::new(2.0, 3.0, 0.5), Vec3::new(2.0, -3.0, 0.5)).is_none());
    }

    #[test]
    fn collide_stops_at_the_face() {
        let wall = Aabb::new(1.0, 0.0, 0.0, 2.0, 1.0, 1.0);
        let mover = Aabb::new(0.0, 0.0, 0.0, 0.6, 1.0, 1.0);
        assert_eq!(wall.clip_x_collide(&mover, 1.0), 0.4);
        assert_eq!(wall.clip_x_collide(&mover, -1.0), -1.0);
    }
}
