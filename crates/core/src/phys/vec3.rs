use crate::mth;
use std::fmt;

/// `world.phys.Vec3`: a point or direction in double precision.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    /// `Vec3.newTemp`: keeps the sign of a zero.
    #[inline]
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// `Vec3.newPermanent`: Java's constructor turns `-0.0` into `0.0` (and `newTemp` does not). Use this where Java
    /// called `newPermanent`, in case the sign of a zero reaches something that tells them apart, such as `atan2`.
    #[inline]
    pub fn new_permanent(x: f64, y: f64, z: f64) -> Self {
        let fix = |v: f64| if v == 0.0 { 0.0 } else { v };
        Self { x: fix(x), y: fix(y), z: fix(z) }
    }

    /// `vectorTo`: from this point to `p`.
    #[inline]
    pub fn vector_to(self, p: Vec3) -> Vec3 {
        Vec3::new(p.x - self.x, p.y - self.y, p.z - self.z)
    }

    /// `normalize`. The length goes through float (`Mth.sqrt(double)` returns float), as in Java.
    pub fn normalize(self) -> Vec3 {
        let dist = mth::sqrt_f64(self.x * self.x + self.y * self.y + self.z * self.z) as f64;
        if dist < 1.0e-4 { Vec3::new(0.0, 0.0, 0.0) } else { Vec3::new(self.x / dist, self.y / dist, self.z / dist) }
    }

    #[inline]
    pub fn cross(self, p: Vec3) -> Vec3 {
        Vec3::new(self.y * p.z - self.z * p.y, self.z * p.x - self.x * p.z, self.x * p.y - self.y * p.x)
    }

    #[inline]
    pub fn add(self, x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(self.x + x, self.y + y, self.z + z)
    }

    /// `distanceTo`, through float as in Java.
    #[inline]
    pub fn distance_to(self, p: Vec3) -> f64 {
        let xd = p.x - self.x;
        let yd = p.y - self.y;
        let zd = p.z - self.z;
        mth::sqrt_f64(xd * xd + yd * yd + zd * zd) as f64
    }

    #[inline]
    pub fn distance_to_sqr(self, p: Vec3) -> f64 {
        self.distance_to_sqr_xyz(p.x, p.y, p.z)
    }

    #[inline]
    pub fn distance_to_sqr_xyz(self, x2: f64, y2: f64, z2: f64) -> f64 {
        let xd = x2 - self.x;
        let yd = y2 - self.y;
        let zd = z2 - self.z;
        xd * xd + yd * yd + zd * zd
    }

    /// `length`, through float as in Java.
    #[inline]
    pub fn length(self) -> f64 {
        mth::sqrt_f64(self.x * self.x + self.y * self.y + self.z * self.z) as f64
    }

    /// `clipX`: where the segment from here to `b` crosses the plane `x = xt`, if it does.
    pub fn clip_x(self, b: Vec3, xt: f64) -> Option<Vec3> {
        let xd = b.x - self.x;
        let yd = b.y - self.y;
        let zd = b.z - self.z;
        if xd * xd < 1.0e-7_f32 as f64 {
            return None;
        }
        let d = (xt - self.x) / xd;
        (!(d < 0.0) && !(d > 1.0)).then(|| Vec3::new(self.x + xd * d, self.y + yd * d, self.z + zd * d))
    }

    /// `clipY`.
    pub fn clip_y(self, b: Vec3, yt: f64) -> Option<Vec3> {
        let xd = b.x - self.x;
        let yd = b.y - self.y;
        let zd = b.z - self.z;
        if yd * yd < 1.0e-7_f32 as f64 {
            return None;
        }
        let d = (yt - self.y) / yd;
        (!(d < 0.0) && !(d > 1.0)).then(|| Vec3::new(self.x + xd * d, self.y + yd * d, self.z + zd * d))
    }

    /// `clipZ`.
    pub fn clip_z(self, b: Vec3, zt: f64) -> Option<Vec3> {
        let xd = b.x - self.x;
        let yd = b.y - self.y;
        let zd = b.z - self.z;
        if zd * zd < 1.0e-7_f32 as f64 {
            return None;
        }
        let d = (zt - self.z) / zd;
        (!(d < 0.0) && !(d > 1.0)).then(|| Vec3::new(self.x + xd * d, self.y + yd * d, self.z + zd * d))
    }

    /// `xRot`: turns this vector in place about the x axis, by the table sine.
    pub fn x_rot(&mut self, degs: f32) {
        let cosv = mth::cos(degs) as f64;
        let sinv = mth::sin(degs) as f64;
        let yy = self.y * cosv + self.z * sinv;
        let zz = self.z * cosv - self.y * sinv;
        self.y = yy;
        self.z = zz;
    }

    /// `yRot`: turns this vector in place about the y axis.
    pub fn y_rot(&mut self, degs: f32) {
        let cosv = mth::cos(degs) as f64;
        let sinv = mth::sin(degs) as f64;
        let xx = self.x * cosv + self.z * sinv;
        let zz = self.z * cosv - self.x * sinv;
        self.x = xx;
        self.z = zz;
    }
}

impl fmt::Display for Vec3 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({:?}, {:?}, {:?})", self.x, self.y, self.z)
    }
}
