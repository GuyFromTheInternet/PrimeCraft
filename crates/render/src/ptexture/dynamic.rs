//! What every animated texture has (Java: `ptexture.DynamicTexture`).
//!
//! The Java's base class held the frame, the 3D Anaglyph switch, how often the frame is tiled across its sprite and
//! the random it draws on; here that is [`DynamicBase`], and the class's methods are the [`DynamicTexture`] trait.
//! The Java's `getTargetIcon` reached into the block and item registries for the sprite; here a texture names its
//! sprite, and the texture manager looks it up in the atlas. The clock and compass read the level and the player
//! straight off `Minecraft`; here they are handed what they read, in an [`AnimationContext`].

use pc_assets::Assets;
use pc_core::java::JavaRandom;

/// The atlas a texture's sprite is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetAtlas {
    Blocks,
    Items,
}

/// What the clock and compass read of the world each tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct AnimationContext {
    /// The level and the player, or `None` while there are not both (the title screen).
    pub world: Option<WorldView>,
}

#[derive(Clone, Copy, Debug)]
pub struct WorldView {
    /// `level.getTimeOfDay(1.0F)`.
    pub time_of_day: f32,
    /// Whether the dimension is foggy (the Nether), where the needles spin.
    pub foggy: bool,
    /// The level's shared spawn position, x and z.
    pub spawn_x: i32,
    pub spawn_z: i32,
    pub player_x: f64,
    pub player_z: f64,
    /// The player's yaw, in degrees.
    pub player_y_rot: f32,
}

/// The state every animated texture has.
#[derive(Clone, Debug)]
pub struct DynamicBase {
    /// The frame, 16 by 16 RGBA, row by row from the top.
    pub pixels: [u8; 1024],
    /// Whether the frame is mixed for the 3D Anaglyph option.
    pub anaglyph3d: bool,
    /// How many times the frame is tiled across its sprite in each direction.
    pub replicate: i32,
    /// The atlas its sprite is in.
    pub atlas: TargetAtlas,
    /// The randoms the animation draws on: seeded from the clock, and by [`DynamicTexture::restart`].
    pub random: JavaRandom,
}

impl DynamicBase {
    pub fn new(atlas: TargetAtlas) -> Self {
        Self { pixels: [0; 1024], anaglyph3d: false, replicate: 1, atlas, random: JavaRandom::from_entropy() }
    }

    /// Writes one pixel of the frame, mixed for the 3D Anaglyph option if it is on; each channel kept to its low byte,
    /// as Java's `(byte)` cast keeps it.
    #[inline]
    pub fn put(&mut self, i: usize, r: i32, g: i32, b: i32, a: i32) {
        let (r, g, b) = if self.anaglyph3d { anaglyph(r, g, b) } else { (r, g, b) };
        self.pixels[i * 4] = r as u8;
        self.pixels[i * 4 + 1] = g as u8;
        self.pixels[i * 4 + 2] = b as u8;
        self.pixels[i * 4 + 3] = a as u8;
    }
}

/// A colour as the 3D Anaglyph option shows it.
#[inline]
pub fn anaglyph(r: i32, g: i32, b: i32) -> (i32, i32, i32) {
    ((r * 30 + g * 59 + b * 11) / 100, (r * 30 + g * 70) / 100, (r * 30 + b * 70) / 100)
}

/// A procedurally animated 16 by 16 texture, made again every tick and copied into the sprite named by
/// [`DynamicTexture::target`].
pub trait DynamicTexture: Send {
    fn base(&self) -> &DynamicBase;
    fn base_mut(&mut self) -> &mut DynamicBase;

    /// The name of the sprite this animation draws into, in the atlas [`DynamicBase::atlas`] names.
    fn target(&self) -> &str;

    /// Makes the next frame.
    fn tick(&mut self, context: &AnimationContext);

    /// Starts the animation over from its first state, drawing from then on on randoms seeded with `seed`, so that it
    /// plays the same frames every time, as the test harness wants. An animation with state of its own clears that as
    /// well.
    fn restart(&mut self, seed: i64) {
        self.base_mut().random.set_seed(seed);
    }
}

/// The 16 by 16 image `name` as ARGB, resampled if it has another size (`readImage16`). The Java read it off the class
/// path; here it comes through `pc-assets`, a placeholder if there is none.
pub fn read_image16(assets: &Assets, name: &str) -> [i32; 256] {
    let image = assets.texture(name, 16);
    let (w, h) = (image.width as usize, image.height as usize);
    let mut argb = [0; 256];
    for y in 0..16 {
        for x in 0..16 {
            let p = &image.pixels[(x * w / 16 + y * h / 16 * w) * 4..][..4];
            argb[x + y * 16] = (p[3] as i32) << 24 | (p[0] as i32) << 16 | (p[1] as i32) << 8 | p[2] as i32;
        }
    }
    argb
}
