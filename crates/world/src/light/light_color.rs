//! `world.level.LightColor` (PrimeCraft): the light a surface is drawn with, packed in one int that the renderer hands
//! to the shaders as two shorts (see `pc_render::gpu::vertex_layout`).
//!
//! - bits 4-7: block light, 0-15, with bits 0-3 a fraction below it;
//! - bits 8-11: how strongly the surface shines by itself, 0-15 ([`glowing`]);
//! - bits 12-15: at a corner of a block's face, which way from it the place in front of the face lies ([`placed`]);
//! - bits 20-23: sky light, 0-15, with bits 16-19 a fraction below it;
//! - bits 24-30: ambient occlusion, 0-4 in sixteenths, 0-64 ([`occluded`]).
//!
//! Averages of four lights keep two bits of fraction, so smooth lighting blends between levels. [`average`] blends any
//! number of lights, ambient occlusion and all (a falling block between the places it would be lit as).

use crate::ids::block as ids;
use pc_core::java::round_f32;

/// `pack(sky, block)`: sky light in bits 20-23, block light in bits 4-7.
#[inline]
pub const fn pack(sky: i32, block: i32) -> i32 {
    sky << 20 | block << 4
}

/// `FULL_BRIGHT`: full sky and block light.
pub const FULL_BRIGHT: i32 = pack(15, 15);

/// `glowing`: a light that also makes what is drawn in it shine by itself, at a glow of 0 to 15. It is drawn fully lit,
/// whatever the light, and blooms. Only faces drawn in it glow; the light around them is unchanged. As in Java, it
/// also clears the place ([`placed`]).
#[inline]
pub const fn glowing(light: i32, glow: i32) -> i32 {
    light & 0xFFFF00FFu32 as i32 | glow << 8
}

/// `placed`: a light at a corner of a face of a block, which also tells the shaders which way from the corner the
/// place in front of the face lies, so they can find the places round the corner again and shade it for the falling
/// blocks in them. The place: 1 for a corner lit smoothly, and then 8 if the renderer's U is the second of the face's
/// two axes; 8 for a corner lit flat; and 2 and 4 if the place lies up the first and the second of the face's axes from
/// the corner rather than down them. A face's two axes are two of x, y and z in that order, less the one it looks
/// along. 0: none.
#[inline]
pub const fn placed(light: i32, place: i32) -> i32 {
    light & !0xF000 | place << 12
}

/// `less`: a light with less sky light and block light, each by sixteenths of a level, and none less than none.
#[inline]
pub fn less(light: i32, sky_sixteenths: i32, block_sixteenths: i32) -> i32 {
    let sky = ((light >> 16 & 0xFF) - sky_sixteenths.max(0)).max(0);
    let block = ((light & 0xFF) - block_sixteenths.max(0)).max(0);
    light & !0xFF00FF | sky << 16 | block
}

/// `occluded`: a light at a corner of a face with smooth lighting, hidden from the light all round by blocks filling
/// some of the four places around the corner, 0 to 4 of them. The shaders darken it accordingly.
#[inline]
pub const fn occluded(light: i32, hidden: i32) -> i32 {
    light & 0xFFFFFF | hidden << 28
}

/// `addTo`: adds a light, weighed `w`, to `sums[at..at + 4]`: its sky and block light (in sixteenths of a level), its
/// glow and its ambient occlusion (in sixteenths), for [`average`].
#[inline]
pub fn add_to(sums: &mut [f32], at: usize, light: i32, w: f32) {
    sums[at] += w * (light >> 16 & 0xFF) as f32;
    sums[at + 1] += w * (light & 0xFF) as f32;
    sums[at + 2] += w * (light >> 8 & 15) as f32;
    sums[at + 3] += w * ((light as u32 >> 24) & 0x7F) as f32;
}

/// `average`: the light whose every part is the sum [`add_to`] made of it, divided by the total weight.
#[inline]
pub fn average(sums: &[f32], at: usize, total: f32) -> i32 {
    let sky = round_f32(sums[at] / total);
    let block = round_f32(sums[at + 1] / total);
    let glow = round_f32(sums[at + 2] / total);
    let hidden = round_f32(sums[at + 3] / total);
    hidden << 24 | sky << 16 | glow << 8 | block
}

/// `sky`: the sky light level, rounded down.
#[inline]
pub const fn sky(light: i32) -> i32 {
    light >> 20 & 15
}

/// `block`: the block light level, rounded down.
#[inline]
pub const fn block(light: i32) -> i32 {
    light >> 4 & 15
}

/// `max`: the brighter of two lights, sky and block light each on their own.
#[inline]
pub fn max(a: i32, b: i32) -> i32 {
    let sky = (a & 0xFF0000).max(b & 0xFF0000);
    let block = (a & 0xFF).max(b & 0xFF);
    sky | block
}

/// `blend`: the light at a corner of a face, the average of the open space in front of the face and the three blocks
/// around the corner. A block with no light at all (a solid one) counts as the open space, so solid blocks shade a
/// corner through ambient occlusion only, not by pulling its light down.
#[inline]
pub fn blend(mut a: i32, mut b: i32, mut c: i32, center: i32) -> i32 {
    if a == 0 {
        a = center;
    }
    if b == 0 {
        b = center;
    }
    if c == 0 {
        c = center;
    }
    // Java's `a + b + c + center >> 2 & 0xFF00FF`: the sum wraps like Java's int, then shifts, then masks.
    a.wrapping_add(b).wrapping_add(c).wrapping_add(center) >> 2 & 0xFF00FF
}

/// `takesNeighbourLight`: half slabs, farmland and stairs, which are not full blocks but are lit as if they were,
/// take the brightest light above and beside them.
#[inline]
pub const fn takes_neighbour_light(tile_id: i32) -> bool {
    tile_id == ids::STONE_SLAB_HALF
        || tile_id == ids::FARMLAND
        || tile_id == ids::STAIRS_WOOD
        || tile_id == ids::STAIRS_STONE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_round_trip() {
        // `glowing` clears bits 8-15, the place with them, so the place goes on after.
        let l = placed(glowing(occluded(pack(13, 7), 3), 11), 9);
        assert_eq!(sky(l), 13);
        assert_eq!(block(l), 7);
        assert_eq!(l >> 8 & 15, 11);
        assert_eq!(l >> 12 & 15, 9);
        assert_eq!(l as u32 >> 28, 3);
    }

    #[test]
    fn average_of_one_is_itself() {
        let l = occluded(pack(9, 4), 2) | 3 << 16 | 1;
        let mut sums = [0.0f32; 4];
        add_to(&mut sums, 0, l, 2.5);
        // `average` keeps the low byte of the AO bits as hidden << 24, glow, sky and block sixteenths.
        assert_eq!(average(&sums, 0, 2.5), l & 0x7FFF0FFF);
    }

    #[test]
    fn blend_counts_dark_as_center() {
        let c = pack(12, 0);
        assert_eq!(blend(0, 0, 0, c), c & 0xFF00FF);
        assert_eq!(blend(pack(8, 0), 0, 0, c), (pack(8, 0) + 3 * c) >> 2 & 0xFF00FF);
    }
}
