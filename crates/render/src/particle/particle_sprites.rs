//! The particle textures, each its own file under `textures/particle/`, stitched into the particle atlas (Java:
//! `client.particle.ParticleSprites`).
//!
//! Java kept the icons in static fields, filled when the atlas was first built. Here a particle names its sprite with a
//! [`ParticleSprite`], plain data, and the drawing looks it up in a [`ParticleSprites`] taken from the atlas. A
//! sprite stays the same object when the atlas is stitched again (after a texture pack change), so the lookup holds
//! across rebuilds, as the Java's fields did.

use crate::texture::atlas_sprite::AtlasSprite;
use crate::texture::icon_register::IconRegister;
use crate::texture::texture_atlas::TextureAtlas;
use std::sync::Arc;

/// How many frames the generic puff has, from smallest (`generic_0`) to largest.
pub const GENERIC_FRAMES: usize = 8;
/// How many water drop frames there are. Splash particles show the frame after the one a drop picked, so they can
/// reach `splash_4`, which is blank in the default textures.
pub const SPLASH_FRAMES: usize = 5;
/// The falling leaves, grey to be tinted as the leaves are: two broad ones, a round one, a sprig of needles.
pub const LEAF_FRAMES: usize = 4;

/// One sprite of the particle atlas, by what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParticleSprite {
    /// `GENERIC[n]`: the puff shared by smoke, explosions, portals and redstone dust, 0 to 7.
    Generic(u8),
    /// `SPLASH[n]`: a water drop, 0 to 4.
    Splash(u8),
    Bubble,
    Flame,
    Lava,
    Note,
    Heart,
    FishingHook,
    /// `LEAF[n]`: a falling leaf, 0 to 3.
    Leaf(u8),
}

impl ParticleSprite {
    /// `ParticleSprites.generic(frame)`: the generic sprite for an animation frame, or none outside 0 to 7. Particles
    /// that count down through the frames by age reach frame -1 on their last tick; that frame was an empty cell of
    /// the old sheet, so it stays invisible: a particle without a sprite is not drawn.
    pub fn generic(frame: i32) -> Option<ParticleSprite> {
        (0..GENERIC_FRAMES as i32).contains(&frame).then_some(ParticleSprite::Generic(frame as u8))
    }

    /// Its texture's name under `textures/particle/`.
    pub fn name(self) -> String {
        match self {
            Self::Generic(i) => format!("generic_{i}"),
            Self::Splash(i) => format!("splash_{i}"),
            Self::Bubble => "bubble".into(),
            Self::Flame => "flame".into(),
            Self::Lava => "lava".into(),
            Self::Note => "note".into(),
            Self::Heart => "heart".into(),
            Self::FishingHook => "fishing_hook".into(),
            Self::Leaf(i) => format!("leaf_{i}"),
        }
    }

    /// Every sprite, in the order `registerIcons` registers them.
    pub fn all() -> impl Iterator<Item = ParticleSprite> {
        (0..GENERIC_FRAMES as u8)
            .map(Self::Generic)
            .chain((0..SPLASH_FRAMES as u8).map(Self::Splash))
            .chain([Self::Bubble, Self::Flame, Self::Lava, Self::Note, Self::Heart, Self::FishingHook])
            .chain((0..LEAF_FRAMES as u8).map(Self::Leaf))
    }

    /// Its place in [`ParticleSprites`]' list, which follows [`ParticleSprite::all`].
    fn index(self) -> usize {
        match self {
            Self::Generic(i) => (i as usize).min(GENERIC_FRAMES - 1),
            Self::Splash(i) => GENERIC_FRAMES + (i as usize).min(SPLASH_FRAMES - 1),
            Self::Bubble => 13,
            Self::Flame => 14,
            Self::Lava => 15,
            Self::Note => 16,
            Self::Heart => 17,
            Self::FishingHook => 18,
            Self::Leaf(i) => 19 + (i as usize).min(LEAF_FRAMES - 1),
        }
    }
}

/// How many sprites there are.
const COUNT: usize = GENERIC_FRAMES + SPLASH_FRAMES + 6 + LEAF_FRAMES;

/// `registerIcons`: the particle atlas's registrar ([`crate::textures::Textures`] adds it, as the Java's did).
pub fn register_icons(register: &mut dyn IconRegister) {
    for sprite in ParticleSprite::all() {
        register.register_icon(&sprite.name());
    }
}

/// The particle atlas's sprites, looked up once: see the module documentation.
#[derive(Clone, Debug)]
pub struct ParticleSprites {
    sprites: Vec<Arc<AtlasSprite>>,
}

impl ParticleSprites {
    /// The sprites of the particle atlas (the missing sprite for any it does not hold).
    pub fn from_atlas(atlas: &TextureAtlas) -> Self {
        Self { sprites: ParticleSprite::all().map(|s| atlas.sprite(&s.name())).collect() }
    }

    /// Sprites placed nowhere, each the whole of a 16 x 16 image: for what runs without an atlas, such as tests.
    pub fn unplaced() -> Self {
        Self { sprites: ParticleSprite::all().map(|s| Arc::new(AtlasSprite::new(&s.name()))).collect() }
    }

    /// The sprite of a particle.
    pub fn get(&self, sprite: ParticleSprite) -> &Arc<AtlasSprite> {
        &self.sprites[sprite.index()]
    }
}

const _: () = assert!(COUNT == 23);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texture::icon::Icon;

    #[test]
    fn every_sprite_has_its_own_place() {
        let sprites = ParticleSprites::unplaced();
        let names: Vec<String> = ParticleSprite::all().map(|s| sprites.get(s).get_name().to_owned()).collect();
        assert_eq!(names.len(), COUNT);
        for (sprite, name) in ParticleSprite::all().zip(&names) {
            assert_eq!(&sprite.name(), name);
        }
        assert_eq!(ParticleSprite::generic(-1), None);
        assert_eq!(ParticleSprite::generic(8), None);
        assert_eq!(ParticleSprite::generic(7), Some(ParticleSprite::Generic(7)));
    }
}
