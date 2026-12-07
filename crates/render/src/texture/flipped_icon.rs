//! A mirror image of another icon (Java: `texture.FlippedIcon`): where a block shows a texture mirrored, such as a door
//! that opens the other way, the mirroring is a property of the icon rather than a special case in the renderer.

use super::icon::{Icon, IconRef};

#[derive(Debug)]
pub struct FlippedIcon {
    icon: IconRef,
    flip_u: bool,
    flip_v: bool,
}

impl FlippedIcon {
    pub fn new(icon: IconRef, flip_u: bool, flip_v: bool) -> Self {
        Self { icon, flip_u, flip_v }
    }
}

impl Icon for FlippedIcon {
    fn get_name(&self) -> &str {
        self.icon.get_name()
    }

    fn get_width(&self) -> i32 {
        self.icon.get_width()
    }

    fn get_height(&self) -> i32 {
        self.icon.get_height()
    }

    fn get_u0(&self) -> f32 {
        if self.flip_u { self.icon.get_u1() } else { self.icon.get_u0() }
    }

    fn get_u1(&self) -> f32 {
        if self.flip_u { self.icon.get_u0() } else { self.icon.get_u1() }
    }

    fn get_v0(&self) -> f32 {
        if self.flip_v { self.icon.get_v1() } else { self.icon.get_v0() }
    }

    fn get_v1(&self) -> f32 {
        if self.flip_v { self.icon.get_v0() } else { self.icon.get_v1() }
    }

    fn get_u(&self, offset: f64) -> f32 {
        self.icon.get_u(if self.flip_u { 16.0 - offset } else { offset })
    }

    fn get_v(&self, offset: f64) -> f32 {
        self.icon.get_v(if self.flip_v { 16.0 - offset } else { offset })
    }
}
