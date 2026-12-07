//! `world.level.LightLayer`: sky light and block light.

/// A light layer.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum LightLayer {
    Sky,
    Block,
}

impl LightLayer {
    /// `surrounding`: the light outside the world (beyond its edges, above and below).
    pub const fn surrounding(self) -> i32 {
        match self {
            LightLayer::Sky => 15,
            LightLayer::Block => 0,
        }
    }
}
