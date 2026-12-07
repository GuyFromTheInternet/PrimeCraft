//! `world.level.material.PortalMaterial`: neither solid, nor blocking light or motion: the portal.

use super::{Material, MaterialTint};

/// `new PortalMaterial(tint)`.
pub(crate) const fn new(id: u8, name: &'static str, tint: &'static MaterialTint) -> Material {
    let mut m = Material::new(id, name, tint);
    m.is_solid = false;
    m.blocks_light = false;
    m.blocks_motion = false;
    m
}
