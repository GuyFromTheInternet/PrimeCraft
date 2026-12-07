//! `world.level.GrassColor`, `FoliageColor` and `WaterColor`: the colour maps that tint grass, leaves and water by a
//! column's temperature and downfall. Each is a 256 x 256 picture the client loads from the texture pack
//! (`misc/grasscolor.png` and the others, see `pc_render::colormap`) and hands in here, where the level and the
//! renderer's copies of it both reach it.
//!
//! As in Java, a map is shared by the whole process and reads as black until it is given its pixels. A
//! dedicated server never draws anything, so it never gives them.

use std::sync::{Arc, RwLock};

/// One colour map: 256 x 256 ARGB pixels, row `y` = `(1 - downfall * temperature) * 255`, column `x` =
/// `(1 - temperature) * 255`.
pub struct ColorMap {
    pixels: RwLock<Option<Arc<[i32]>>>,
}

/// `GrassColor`: grass and tall grass.
pub static GRASS: ColorMap = ColorMap::new();
/// `FoliageColor`: leaves (but for spruce and birch, which have fixed colours, see `block::leaf`).
pub static FOLIAGE: ColorMap = ColorMap::new();
/// `WaterColor`: loaded as in Java, and used by nothing in b1.7.3.
pub static WATER: ColorMap = ColorMap::new();

impl ColorMap {
    const fn new() -> Self {
        Self { pixels: RwLock::new(None) }
    }

    /// `init(pixels)`: the map's new pixels, 65536 of them, row by row.
    pub fn init(&self, pixels: Arc<[i32]>) {
        *self.pixels.write().unwrap_or_else(|e| e.into_inner()) = Some(pixels);
    }

    /// The map's pixels as they are now, to look colours up in without asking again (see [`lookup`]). Empty until
    /// [`ColorMap::init`].
    pub fn pixels(&self) -> Arc<[i32]> {
        match &*self.pixels.read().unwrap_or_else(|e| e.into_inner()) {
            Some(p) => p.clone(),
            None => Arc::from(&[][..]),
        }
    }

    /// `get(temperature, downfall)`: the colour at a climate.
    pub fn get(&self, temperature: f64, downfall: f64) -> i32 {
        match &*self.pixels.read().unwrap_or_else(|e| e.into_inner()) {
            Some(p) => lookup(p, temperature, downfall),
            None => 0,
        }
    }
}

/// The body of `get` on pixels in hand: the downfall is scaled by the temperature, so hot dry places are at the top
/// left and cold ones down the right. A pixel beyond the map (a map smaller than 256 x 256, which made Java throw) and
/// a map not yet loaded read as black, as Java's empty map did.
#[inline]
pub fn lookup(pixels: &[i32], temperature: f64, mut downfall: f64) -> i32 {
    downfall *= temperature;
    let x = ((1.0 - temperature) * 255.0) as i32;
    let y = ((1.0 - downfall) * 255.0) as i32;
    pixels.get((y << 8 | x) as usize).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_up_by_climate() {
        let pixels: Vec<i32> = (0..65536).collect();
        // Temperature 1 and downfall 1: x 0, y 0. Temperature 0.5 and downfall 1: x 127, y 127.
        assert_eq!(lookup(&pixels, 1.0, 1.0), 0);
        assert_eq!(lookup(&pixels, 0.5, 1.0), 127 << 8 | 127);
        assert_eq!(lookup(&pixels, 0.0, 0.0), 255 << 8 | 255);
        assert_eq!(lookup(&[], 0.5, 0.5), 0);
    }
}
