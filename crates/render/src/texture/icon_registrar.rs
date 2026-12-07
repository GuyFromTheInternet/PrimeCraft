//! Supplies a texture atlas with the icons it needs (Java: `texture.IconRegistrar`). An atlas asks every registrar
//! each time it is built; a closure taking the register is one.

use super::icon_register::IconRegister;

pub trait IconRegistrar: Send + Sync {
    fn register_icons(&self, register: &mut dyn IconRegister);
}

impl<F: Fn(&mut dyn IconRegister) + Send + Sync> IconRegistrar for F {
    fn register_icons(&self, register: &mut dyn IconRegister) {
        self(register)
    }
}
