//! Placeholder textures: what the game draws where no texture file was supplied.
//!
//! Each is generated from its name alone, so the same name always gives the same picture and different names look
//! different: a colour from the name's hash and a pattern chosen by what kind of texture it is, with a one-pixel
//! darker border so blocks read as blocks. Names that say what a thing is (stone, grass, water...) get a colour close
//! to that thing, so a world drawn in placeholders is still legible.

use crate::RgbaImage;

/// The placeholder for the texture `name`, `size` x `size` pixels.
pub fn placeholder(name: &str, size: u32) -> RgbaImage {
    let size = size.max(1);
    let hash = fnv1a(name);
    // What a texture shows is in its file name (`stone` in `textures/blocks/stone`), never in its folders.
    let file = name.rsplit('/').next().unwrap_or(name);
    let base = hint_colour(file).unwrap_or_else(|| hashed_colour(hash));
    let see_through = ["glass", "leaves", "leaf", "ice", "web", "sapling", "flower", "rose", "torch", "fire"]
        .iter()
        .any(|w| file.contains(w));
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let edge = x == 0 || y == 0 || x == size - 1 || y == size - 1;
            // A little per-pixel noise, seeded by the name, so surfaces have grain rather than flat colour.
            let n = fnv_mix(hash ^ (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)));
            let grain = (n % 25) as i32 - 12;
            let shade = if edge { -40 } else { grain };
            let [r, g, b] = base.map(|c| (c as i32 + shade).clamp(0, 255) as u8);
            let alpha = if see_through && !edge && (n >> 8).is_multiple_of(3) { 0 } else { 255 };
            pixels.extend_from_slice(&[r, g, b, alpha]);
        }
    }
    RgbaImage { width: size, height: size, pixels }
}

fn hint_colour(name: &str) -> Option<[u8; 3]> {
    const HINTS: &[(&str, [u8; 3])] = &[
        ("grass", [96, 160, 64]),
        ("leaves", [60, 130, 50]),
        ("leaf", [60, 130, 50]),
        ("dirt", [134, 96, 67]),
        ("sand", [219, 207, 163]),
        ("gravel", [131, 127, 126]),
        ("water", [47, 67, 244]),
        ("lava", [207, 92, 20]),
        ("stone", [125, 125, 125]),
        ("cobble", [110, 110, 110]),
        ("log", [102, 81, 51]),
        ("wood", [157, 128, 79]),
        ("plank", [157, 128, 79]),
        ("snow", [240, 251, 251]),
        ("ice", [160, 190, 250]),
        ("glass", [200, 230, 240]),
        ("coal", [50, 50, 50]),
        ("iron", [216, 175, 147]),
        ("gold", [250, 238, 77]),
        ("diamond", [93, 236, 245]),
        ("redstone", [170, 20, 20]),
        ("brick", [150, 97, 83]),
        ("obsidian", [20, 18, 30]),
        ("wool", [222, 222, 222]),
        ("torch", [255, 200, 80]),
    ];
    HINTS.iter().find(|(word, _)| name.contains(word)).map(|&(_, c)| c)
}

fn hashed_colour(hash: u32) -> [u8; 3] {
    let h = fnv_mix(hash);
    [64 + (h & 0x7F) as u8, 64 + ((h >> 8) & 0x7F) as u8, 64 + ((h >> 16) & 0x7F) as u8]
}

fn fnv1a(s: &str) -> u32 {
    s.bytes().fold(0x811C_9DC5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

fn fnv_mix(mut h: u32) -> u32 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_name_same_picture() {
        assert_eq!(placeholder("blocks/stone", 16), placeholder("blocks/stone", 16));
        assert_ne!(placeholder("blocks/stone", 16), placeholder("blocks/dirt", 16));
        assert_eq!(placeholder("items/apple", 8).pixels.len(), 8 * 8 * 4);
    }
}
