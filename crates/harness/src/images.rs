//! Saving, loading, cropping and comparing pictures (Java: `Images`). Pictures are RGB: the frame's alpha is dropped,
//! as Java's `TYPE_INT_RGB` images dropped it.

use crate::harness_exception::{HResult, HarnessException};
use pc_assets::RgbaImage;
use std::path::Path;

/// The colour at (x, y) as 0xRRGGBB.
pub fn rgb(image: &RgbaImage, x: u32, y: u32) -> u32 {
    let i = ((y * image.width + x) * 4) as usize;
    let p = &image.pixels[i..i + 3];
    (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32
}

fn set_rgb(image: &mut RgbaImage, x: u32, y: u32, rgb: u32) {
    let i = ((y * image.width + x) * 4) as usize;
    image.pixels[i..i + 4].copy_from_slice(&[(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255]);
}

fn blank(width: u32, height: u32) -> RgbaImage {
    RgbaImage { width, height, pixels: vec![255; (width * height * 4) as usize] }
}

/// The frame as an opaque picture.
pub fn opaque(mut image: RgbaImage) -> RgbaImage {
    for p in image.pixels.chunks_exact_mut(4) {
        p[3] = 255;
    }
    image
}

pub fn save(image: &RgbaImage, file: &Path) -> HResult<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| HarnessException(format!("java.io.IOException: Cannot create {}: {e}", parent.display())))?;
    }
    std::fs::write(file, pc_assets::encode_png(image))
        .map_err(|e| HarnessException(format!("java.io.IOException: {}: {e}", file.display())))
}

pub fn load(file: &Path) -> HResult<RgbaImage> {
    let bytes =
        std::fs::read(file).map_err(|e| HarnessException(format!("java.io.IOException: {}: {e}", file.display())))?;
    let image = pc_assets::image_io::read_png(&bytes)
        .map_err(|_| HarnessException(format!("java.io.IOException: Not an image: {}", file.display())))?;
    Ok(opaque(image))
}

/// A part of the picture, kept inside it.
pub fn crop(image: &RgbaImage, x: i32, y: i32, w: i32, h: i32) -> RgbaImage {
    let (iw, ih) = (image.width as i32, image.height as i32);
    let x = x.min(iw - 1).max(0);
    let y = y.min(ih - 1).max(0);
    let w = w.min(iw - x).max(1);
    let h = h.min(ih - y).max(1);
    let mut out = blank(w as u32, h as u32);
    for row in 0..h {
        for col in 0..w {
            set_rgb(&mut out, col as u32, row as u32, rgb(image, (x + col) as u32, (y + row) as u32));
        }
    }
    out
}

/// Enlarges by a whole factor without smoothing, so single texels stay sharp.
pub fn scale(image: RgbaImage, factor: u32) -> RgbaImage {
    if factor <= 1 {
        return image;
    }
    let (w, h) = (image.width, image.height);
    let mut out = blank(w * factor, h * factor);
    for y in 0..h * factor {
        for x in 0..w * factor {
            set_rgb(&mut out, x, y, rgb(&image, x / factor, y / factor));
        }
    }
    out
}

/// How bright the picture is on average in a box (x, y, width, height, kept inside the picture), or all over with
/// none: the mean of each pixel's luma, 0.2126 red + 0.7152 green + 0.0722 blue, from 0 to 255.
pub fn brightness(image: &RgbaImage, b: Option<[i32; 4]>) -> f64 {
    let (iw, ih) = (image.width as i32, image.height as i32);
    let (mut x0, mut y0, mut x1, mut y1) = (0, 0, iw, ih);
    if let Some(b) = b {
        x0 = b[0].min(iw - 1).max(0);
        y0 = b[1].min(ih - 1).max(0);
        x1 = (b[0] + b[2]).min(iw).max(x0 + 1);
        y1 = (b[1] + b[3]).min(ih).max(y0 + 1);
    }
    let mut sum = 0.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let c = rgb(image, x as u32, y as u32);
            sum += 0.2126 * (c >> 16 & 0xFF) as f64 + 0.7152 * (c >> 8 & 0xFF) as f64 + 0.0722 * (c & 0xFF) as f64;
        }
    }
    sum / ((x1 - x0) as f64 * (y1 - y0) as f64)
}

/// How two pictures differ.
pub struct Difference {
    pub differing: u32,
    pub total: u32,
    pub max_delta: u32,
    /// The biggest patch of differing pixels that touch (sides or corners), in pixels, and one pixel of it: a missing
    /// face or a wrong light shows as a patch, while two ways of drawing the same thing differ in scattered pixels.
    pub largest_patch: u32,
    pub patch_x: i32,
    pub patch_y: i32,
    pub diff_image: RgbaImage,
}

impl Difference {
    pub fn percent(&self) -> f64 {
        if self.total == 0 { 0.0 } else { self.differing as f64 * 100.0 / self.total as f64 }
    }
}

/// Compares two pictures of the same size. A pixel differs when any channel differs by more than `tolerance`. The
/// diff picture shows matching pixels as dim grey and differing ones in red.
pub fn compare(a: &RgbaImage, b: &RgbaImage, tolerance: i32) -> HResult<Difference> {
    if a.width != b.width || a.height != b.height {
        return Err(HarnessException(format!(
            "Images differ in size: {}x{} vs {}x{}",
            a.width, a.height, b.width, b.height
        )));
    }
    let (w, h) = (a.width, a.height);
    let mut d = Difference {
        differing: 0,
        total: w * h,
        max_delta: 0,
        largest_patch: 0,
        patch_x: -1,
        patch_y: -1,
        diff_image: blank(w, h),
    };
    let mut differs = vec![false; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let (pa, pb) = (rgb(a, x, y), rgb(b, x, y));
            let channel = |shift: u32| ((pa >> shift & 0xFF) as i32 - (pb >> shift & 0xFF) as i32).unsigned_abs();
            let delta = channel(16).max(channel(8)).max(channel(0));
            d.max_delta = d.max_delta.max(delta);
            if delta as i64 > tolerance as i64 {
                d.differing += 1;
                differs[(y * w + x) as usize] = true;
                set_rgb(&mut d.diff_image, x, y, 0xFF2020);
            } else {
                let grey = ((pa >> 16 & 0xFF) + (pa >> 8 & 0xFF) + (pa & 0xFF)) / 3 / 3 + 20;
                set_rgb(&mut d.diff_image, x, y, grey << 16 | grey << 8 | grey);
            }
        }
    }
    find_largest_patch(&mut d, differs, w as i32, h as i32);
    Ok(d)
}

/// Measures the biggest patch of differing pixels, touching by sides or corners.
fn find_largest_patch(d: &mut Difference, mut differs: Vec<bool>, w: i32, h: i32) {
    if d.differing == 0 {
        return;
    }
    let mut stack = Vec::new();
    for start in 0..(w * h) as usize {
        if !differs[start] {
            continue;
        }
        let mut size = 0;
        stack.push(start);
        differs[start] = false;
        while let Some(p) = stack.pop() {
            size += 1;
            let (px, py) = ((p as i32) % w, (p as i32) / w);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (px + dx, py + dy);
                    if nx >= 0 && ny >= 0 && nx < w && ny < h && differs[(ny * w + nx) as usize] {
                        differs[(ny * w + nx) as usize] = false;
                        stack.push((ny * w + nx) as usize);
                    }
                }
            }
        }
        if size > d.largest_patch {
            d.largest_patch = size;
            d.patch_x = start as i32 % w;
            d.patch_y = start as i32 / w;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(w: u32, h: u32, f: impl Fn(u32, u32) -> u32) -> RgbaImage {
        let mut i = blank(w, h);
        for y in 0..h {
            for x in 0..w {
                set_rgb(&mut i, x, y, f(x, y));
            }
        }
        i
    }

    #[test]
    fn compare_counts_patches_by_corners() {
        let a = image(8, 8, |_, _| 0x808080);
        let b = image(
            8,
            8,
            |x, y| if (x, y) == (1, 1) || (x, y) == (2, 2) || (x, y) == (6, 6) { 0x80FF80 } else { 0x808080 },
        );
        let d = compare(&a, &b, 8).unwrap();
        assert_eq!((d.differing, d.total, d.max_delta, d.largest_patch), (3, 64, 127, 2));
        assert_eq!((d.patch_x, d.patch_y), (1, 1));
        assert!((d.percent() - 4.6875).abs() < 1e-9);
        assert_eq!(compare(&a, &b, 127).unwrap().differing, 0);
        assert!(compare(&a, &image(4, 4, |_, _| 0), 0).is_err());
    }

    #[test]
    fn crop_scale_and_brightness() {
        let i = image(4, 4, |x, y| if x >= 2 && y >= 2 { 0xFFFFFF } else { 0 });
        let c = crop(&i, 2, 2, 10, 10);
        assert_eq!((c.width, c.height), (2, 2));
        assert!((brightness(&c, None) - 255.0).abs() < 1e-9);
        assert_eq!(brightness(&i, Some([0, 0, 2, 2])), 0.0);
        assert!((brightness(&i, None) - 63.75).abs() < 1e-9);
        let s = scale(c, 3);
        assert_eq!((s.width, s.height, rgb(&s, 5, 5)), (6, 6, 0xFFFFFF));
    }
}
