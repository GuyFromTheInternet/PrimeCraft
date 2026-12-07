//! The colour maps' pictures (Java: `Minecraft.init` loading `/misc/grasscolor.png`, `/misc/foliagecolor.png` and
//! `/misc/watercolor.png` into `GrassColor`, `FoliageColor` and `WaterColor`): read through the textures and handed to
//! `pc_world::level::colormap`, where the level and the renderer's copies of the world look colours up.
//!
//! A map is 256 x 256. Without the file it is a placeholder of that size (CLAUDE.md rule 1), so grass takes made-up
//! colours rather than none. A map of another size, from a texture pack, is handed over as it is, as Java did: colours
//! looked up beyond it read as black, where Java threw.

use crate::textures::Textures;
use pc_world::level::colormap::{self, ColorMap};
use std::sync::Arc;

/// The maps and the pictures they come from.
const MAPS: [(&str, &ColorMap); 3] = [
    ("/misc/grasscolor.png", &colormap::GRASS),
    ("/misc/foliagecolor.png", &colormap::FOLIAGE),
    ("/misc/watercolor.png", &colormap::WATER),
];

/// Loads the colour maps: at start, and again after the texture pack changes (the terrain is then built again).
pub fn load(textures: &mut Textures) {
    for (name, map) in MAPS {
        let pixels = textures.load_pixels_sized(name, 256);
        map.init(Arc::from(pixels.argb.as_slice()));
    }
}
