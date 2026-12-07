//! The smaller copies of a sprite (mipmaps) the block atlas is read from at a distance with Anisotropic Filtering on,
//! made as Minecraft 26.1 makes them (Java: `texture.SpriteMipmaps`, after 26.1's MipmapGenerator):
//!
//! - Each texel is the mean of the four under it, taken in linear light rather than in the sRGB numbers, so a copy is
//!   as bright as the texture it stands for.
//! - A sprite with holes in it (leaves, flowers, a torch) is cut out by the alpha test, at half ([`CUTOUT`]): the
//!   colour of its holes is that of the nearest texel that is not one (solidified), so the colours round them do not
//!   run dark or white as they are averaged in; and the alpha of each copy is scaled until as much of it passes the
//!   test as of the sprite itself, so a leafy tree neither thins out nor fills in with distance. Flowers and mushrooms
//!   keep as much as passes a lower test, so they stay slender (26.1's strict_cutout); the cactus a little more, so
//!   its spines do not wear away (its alpha_cutoff_bias).
//! - Leaves fill their holes with a darkened shade of their darkest colour instead, and their holes darken the copies
//!   as they are averaged in, so a distant canopy reads as dense and shaded (26.1's dark_cutout).
//! - Glass and redstone dust are averaged, holes and all, so they fade with distance rather than break into specks.
//!
//! Each copy is padded round by its sprite's edge texels repeated outward, so that reading near an edge, smoothly and
//! along a slant, takes in nothing of the sprites beside it in the atlas.
//!
//! Pixels are ARGB ints, as the Java's `BufferedImage.getRGB` gave them; every step is the Java's, so the copies are
//! the same values.

use pc_core::java::{round_f32, round_f64, ushr};
use std::sync::LazyLock;

/// The alpha test the world's cut-out blocks are drawn with when they are read smoothly, as 26.1 draws them: a texel
/// shows if its alpha is at least a half, so that its edge lies where it does read texel for texel.
pub const CUTOUT: f32 = 0.5;
/// The lower test the coverage of flowers and mushrooms is kept for (26.1's strict_cutout).
const STRICT_CUTOUT: f32 = 0.3;

/// How a sprite's copies are made: see the module documentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Strategy {
    Mean,
    Cutout,
    StrictCutout,
    DarkCutout,
}

impl Strategy {
    pub(crate) fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Cutout,
            2 => Self::StrictCutout,
            3 => Self::DarkCutout,
            _ => Self::Mean,
        }
    }
}

/// sRGB 0 to 255 to linear 0 to 1023, and back, as 26.1's ARGB keeps them.
static SRGB_TO_LINEAR: LazyLock<[i16; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let c = i as f64 / 255.0;
        let linear = if c >= 0.04045 { ((c + 0.055) / 1.055).powf(2.4) } else { c / 12.92 };
        round_f64(linear * 1023.0) as i16
    })
});

static LINEAR_TO_SRGB: LazyLock<[u8; 1024]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let c = i as f64 / 1023.0;
        let srgb = if c >= 0.0031308 { 1.055 * c.powf(1.0 / 2.4) - 0.055 } else { 12.92 * c };
        round_f64(srgb * 255.0) as u8
    })
});

/// Both conversion tables, for the parity test.
#[doc(hidden)]
pub fn tables() -> (&'static [i16; 256], &'static [u8; 1024]) {
    (&SRGB_TO_LINEAR, &LINEAR_TO_SRGB)
}

fn alpha(c: i32) -> i32 {
    ushr(c, 24)
}

/// How the copies of the sprite called `name`, with these ARGB pixels, are made.
pub fn strategy_for(name: &str, pixels: &[i32]) -> Strategy {
    if name == "glass" || name.starts_with("redstone_dust") {
        return Strategy::Mean;
    }
    if !pixels.iter().any(|&p| alpha(p) == 0) {
        return Strategy::Mean;
    }
    if name.starts_with("leaves") {
        return Strategy::DarkCutout;
    }
    if name.starts_with("flower_") || name.starts_with("mushroom_") { Strategy::StrictCutout } else { Strategy::Cutout }
}

/// How much alpha the copies of the sprite called `name` get over what keeps their coverage (26.1's
/// alpha_cutoff_bias).
pub fn cutoff_bias(name: &str) -> f32 {
    if name == "cactus_side" || name == "cactus_top" { 0.1 } else { 0.0 }
}

/// The sprite (w by h ARGB pixels) and its copies, each half the size of the one before, `levels` of them: the first
/// is the sprite itself, its holes solidified for a cut-out one. `bias`: see [`cutoff_bias`].
pub fn generate(pixels: &[i32], w: i32, h: i32, levels: i32, strategy: Strategy, bias: f32) -> Vec<Vec<i32>> {
    let mut result: Vec<Vec<i32>> = Vec::with_capacity(levels as usize + 1);
    let mut base = pixels.to_vec();
    match strategy {
        Strategy::Cutout | Strategy::StrictCutout => solidify(&mut base, w, h),
        Strategy::DarkCutout => fill_holes_dark(&mut base),
        Strategy::Mean => {}
    }
    result.push(base);
    let cutout = strategy != Strategy::Mean;
    let reference = if strategy == Strategy::StrictCutout { STRICT_CUTOUT } else { CUTOUT };
    let coverage_wanted = if cutout { coverage(&result[0], w, h, reference, 1.0) } else { 0.0 };
    for level in 1..=levels {
        let pw = w >> (level - 1);
        let lw = (w >> level).max(1);
        let lh = (h >> level).max(1);
        let last = &result[level as usize - 1];
        let mut data = vec![0i32; (lw * lh) as usize];
        for y in 0..lh {
            for x in 0..lw {
                let x0 = (x * 2).min(pw - 1);
                let x1 = (x * 2 + 1).min(pw - 1);
                let y0 = (y * 2).min((h >> (level - 1)) - 1);
                let y1 = (y * 2 + 1).min((h >> (level - 1)) - 1);
                let c1 = last[(x0 + y0 * pw) as usize];
                let c2 = last[(x1 + y0 * pw) as usize];
                let c3 = last[(x0 + y1 * pw) as usize];
                let c4 = last[(x1 + y1 * pw) as usize];
                data[(x + y * lw) as usize] = if strategy == Strategy::DarkCutout {
                    darkened_mean(c1, c2, c3, c4)
                } else {
                    mean_linear(c1, c2, c3, c4)
                };
            }
        }
        if cutout {
            scale_alpha_to_coverage(&mut data, lw, lh, coverage_wanted, reference, bias);
        }
        result.push(data);
    }
    result
}

/// An emission map (w by h, 0 to 255 a texel) and its copies, each the plain mean of the four under it.
pub fn generate_emission(emission: &[u8], w: i32, h: i32, levels: i32) -> Vec<Vec<u8>> {
    let mut result: Vec<Vec<u8>> = vec![emission.to_vec()];
    for level in 1..=levels {
        let pw = w >> (level - 1);
        let ph = h >> (level - 1);
        let lw = (w >> level).max(1);
        let lh = (h >> level).max(1);
        let last = &result[level as usize - 1];
        let mut data = vec![0u8; (lw * lh) as usize];
        for y in 0..lh {
            for x in 0..lw {
                let x0 = (x * 2).min(pw - 1);
                let x1 = (x * 2 + 1).min(pw - 1);
                let y0 = (y * 2).min(ph - 1);
                let y1 = (y * 2 + 1).min(ph - 1);
                let sum = last[(x0 + y0 * pw) as usize] as i32
                    + last[(x1 + y0 * pw) as usize] as i32
                    + last[(x0 + y1 * pw) as usize] as i32
                    + last[(x1 + y1 * pw) as usize] as i32;
                data[(x + y * lw) as usize] = ((sum + 2) >> 2) as u8;
            }
        }
        result.push(data);
    }
    result
}

/// The values (w by h) with `pad` texels round them, each the nearest edge texel: what reading clamped to the edge
/// gives.
pub fn pad<T: Copy + Default>(values: &[T], w: i32, h: i32, pad: i32) -> Vec<T> {
    let pw = w + pad * 2;
    let ph = h + pad * 2;
    let mut out = vec![T::default(); (pw * ph) as usize];
    for y in 0..ph {
        let sy = (y - pad).clamp(0, h - 1) * w;
        for x in 0..pw {
            out[(x + y * pw) as usize] = values[(sy + (x - pad).clamp(0, w - 1)) as usize];
        }
    }
    out
}

fn mean_linear(c1: i32, c2: i32, c3: i32, c4: i32) -> i32 {
    let a = (alpha(c1) + alpha(c2) + alpha(c3) + alpha(c4)) / 4;
    let r = channel_mean(c1 >> 16 & 0xFF, c2 >> 16 & 0xFF, c3 >> 16 & 0xFF, c4 >> 16 & 0xFF);
    let g = channel_mean(c1 >> 8 & 0xFF, c2 >> 8 & 0xFF, c3 >> 8 & 0xFF, c4 >> 8 & 0xFF);
    let b = channel_mean(c1 & 0xFF, c2 & 0xFF, c3 & 0xFF, c4 & 0xFF);
    a << 24 | r << 16 | g << 8 | b
}

fn channel_mean(c1: i32, c2: i32, c3: i32, c4: i32) -> i32 {
    let t = &*SRGB_TO_LINEAR;
    let linear = (t[c1 as usize] as i32 + t[c2 as usize] as i32 + t[c3 as usize] as i32 + t[c4 as usize] as i32) / 4;
    LINEAR_TO_SRGB[linear as usize] as i32
}

/// The mean of the texels that are not holes, in linear light, over all four: holes count as black and clear.
fn darkened_mean(c1: i32, c2: i32, c3: i32, c4: i32) -> i32 {
    let t = &*SRGB_TO_LINEAR;
    let (mut a, mut r, mut g, mut b) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for c in [c1, c2, c3, c4] {
        if alpha(c) != 0 {
            a += t[alpha(c) as usize] as f32 / 1023.0;
            r += t[(c >> 16 & 0xFF) as usize] as f32 / 1023.0;
            g += t[(c >> 8 & 0xFF) as usize] as f32 / 1023.0;
            b += t[(c & 0xFF) as usize] as f32 / 1023.0;
        }
    }
    to_srgb(a / 4.0) << 24 | to_srgb(r / 4.0) << 16 | to_srgb(g / 4.0) << 8 | to_srgb(b / 4.0)
}

fn to_srgb(linear: f32) -> i32 {
    LINEAR_TO_SRGB[((linear * 1023.0) as i32).clamp(0, 1023) as usize] as i32
}

/// Gives every hole the colour of the nearest texel that is not one, keeping it a hole (26.1's TextureUtil.solidify).
fn solidify(pixels: &mut [i32], w: i32, h: i32) {
    let n = pixels.len();
    let mut nearest = vec![0i32; n];
    let mut distance = vec![i32::MAX; n];
    let mut queue = vec![0usize; n];
    let (mut head, mut tail) = (0, 0);
    for i in 0..n {
        if alpha(pixels[i]) != 0 {
            distance[i] = 0;
            nearest[i] = pixels[i];
            queue[tail] = i;
            tail += 1;
        }
    }
    if tail == 0 {
        return;
    }
    while head < tail {
        let i = queue[head];
        head += 1;
        let x = i as i32 % w;
        let y = i as i32 / w;
        for side in 0..4 {
            let nx = x + if side == 0 {
                1
            } else if side == 1 {
                -1
            } else {
                0
            };
            let ny = y + if side == 2 {
                1
            } else if side == 3 {
                -1
            } else {
                0
            };
            if nx < 0 || ny < 0 || nx >= w || ny >= h {
                continue;
            }
            let m = (nx + ny * w) as usize;
            if distance[m] > distance[i] + 1 {
                distance[m] = distance[i] + 1;
                nearest[m] = nearest[i];
                queue[tail] = m;
                tail += 1;
            }
        }
    }
    for i in 0..n {
        if alpha(pixels[i]) == 0 {
            pixels[i] = nearest[i] & 0xFFFFFF;
        }
    }
}

/// Gives every hole three quarters of the darkest colour that is not one, keeping it a hole (26.1's dark_cutout).
fn fill_holes_dark(pixels: &mut [i32]) {
    let mut darkest = -1;
    let mut least = i32::MAX;
    for &pixel in pixels.iter() {
        if alpha(pixel) != 0 {
            let brightness = (pixel >> 16 & 0xFF) + (pixel >> 8 & 0xFF) + (pixel & 0xFF);
            if brightness < least {
                least = brightness;
                darkest = pixel;
            }
        }
    }
    let dark =
        (3 * (darkest >> 16 & 0xFF) / 4) << 16 | (3 * (darkest >> 8 & 0xFF) / 4) << 8 | (3 * (darkest & 0xFF) / 4);
    for p in pixels.iter_mut() {
        if alpha(*p) == 0 {
            *p = dark;
        }
    }
}

/// How much of the image (w by h) passes an alpha test at `reference` when read smoothly, its alpha scaled by
/// `alpha_scale`: each square between four texel centres taken at 16 points.
fn coverage(pixels: &[i32], w: i32, h: i32, reference: f32, alpha_scale: f32) -> f32 {
    if w < 2 || h < 2 {
        return f32::NAN;
    }
    let a = |i: i32| (alpha(pixels[i as usize]) as f32 / 255.0 * alpha_scale).min(1.0);
    let mut coverage = 0.0f32;
    for y in 0..h - 1 {
        for x in 0..w - 1 {
            let a00 = a(x + y * w);
            let a10 = a(x + 1 + y * w);
            let a01 = a(x + (y + 1) * w);
            let a11 = a(x + 1 + (y + 1) * w);
            let mut covered = 0;
            for sy in 0..4 {
                let fy = (sy as f32 + 0.5) / 4.0;
                for sx in 0..4 {
                    let fx = (sx as f32 + 0.5) / 4.0;
                    let alpha =
                        a00 * (1.0 - fx) * (1.0 - fy) + a10 * fx * (1.0 - fy) + a01 * (1.0 - fx) * fy + a11 * fx * fy;
                    if alpha > reference {
                        covered += 1;
                    }
                }
            }
            coverage += covered as f32 / 16.0;
        }
    }
    coverage / ((w - 1) * (h - 1)) as f32
}

/// Scales the image's alpha until as much of it passes an alpha test at `reference` as wanted, then adds `bias` and a
/// little more (26.1's scaleAlphaToCoverage).
fn scale_alpha_to_coverage(pixels: &mut [i32], w: i32, h: i32, wanted: f32, reference: f32, bias: f32) {
    let mut best = 1.0f32;
    if !wanted.is_nan() && w >= 2 && h >= 2 {
        let (mut min, mut max) = (0.0f32, 4.0f32);
        let mut scale = 1.0f32;
        let mut best_error = f32::MAX;
        for _ in 0..5 {
            let current = coverage(pixels, w, h, reference, scale);
            let error = (current - wanted).abs();
            if error < best_error {
                best_error = error;
                best = scale;
            }
            if current < wanted {
                min = scale;
            } else if current > wanted {
                max = scale;
            } else {
                break;
            }
            scale = (min + max) * 0.5;
        }
    }
    for p in pixels.iter_mut() {
        let alpha = alpha(*p) as f32 / 255.0 * best + bias + 0.025;
        let a = round_f32(alpha * 255.0).clamp(0, 255);
        *p = a << 24 | *p & 0xFFFFFF;
    }
}
