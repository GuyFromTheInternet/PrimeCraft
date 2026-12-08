//! A key bound to an action, named by its language key (Java: `net.minecraft.client.KeyMapping`).

/// One binding: `name` is the action's language key (`key.forward`), `key` the GLFW-numbered key
/// (`pc_platform::keys`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyMapping {
    pub name: &'static str,
    pub key: i32,
}

impl KeyMapping {
    pub const fn new(name: &'static str, key: i32) -> Self {
        Self { name, key }
    }
}
