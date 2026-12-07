//! The game's bitmap font: its metrics, its colour codes and its word wrapping, and drawing text with it (Java:
//! `client.gui.Font`).
//!
//! Glyphs are 8 x 8 cells on one texture: b1.7.3's 16 x 16 sheet (`font/default`) on top, and under it PrimeCraft's
//! extra page of Cyrillic letters and punctuation (`font/cyrillic`), 16 to a row. A glyph is as wide as its rightmost
//! column with a pixel in it, plus two, worked out from the texture as the Java worked it out, so text lays out the
//! same with any font texture.
//!
//! The textures are the player's (or, for comparing pictures, the Java game's). Without them the font draws with
//! glyphs of this port's own ([`placeholder_glyphs.txt`](placeholder_glyphs.txt)), each as wide as b1.7.3's: text
//! is laid out exactly as with the real font, and a parity test holds them to the JVM's widths.

use pc_assets::{Assets, RgbaImage};

use crate::gpu::pipelines::RenderSystem;
use crate::tesselator::Tesselator;
use crate::textures::{TextureId, Textures};

/// The characters of b1.7.3's `/font.txt`, which the main sheet draws from its 33rd glyph on (Java:
/// `SharedConstants.fontLetters`). The 65th is an apostrophe where the sheet has a backtick, as in the Java file: the
/// apostrophe draws with that glyph, and the backtick has none.
pub const FONT_LETTERS: &str = concat!(
    " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_'abcdefghijklmnopqrstuvwxyz{|}~",
    "\u{2302}\u{c7}\u{fc}\u{e9}\u{e2}\u{e4}\u{e0}\u{e5}\u{e7}\u{ea}\u{eb}\u{e8}\u{ef}\u{ee}\u{ec}\u{c4}\u{c5}",
    "\u{c9}\u{e6}\u{c6}\u{f4}\u{f6}\u{f2}\u{fb}\u{f9}\u{ff}\u{d6}\u{dc}\u{f8}\u{a3}\u{d8}\u{d7}\u{192}\u{e1}",
    "\u{ed}\u{f3}\u{fa}\u{f1}\u{d1}\u{aa}\u{ba}\u{bf}\u{ae}\u{ac}\u{bd}\u{bc}\u{a1}\u{ab}\u{bb}",
);

/// The characters of PrimeCraft's extra page, `/font/cyrillic.txt`, in its order (Java:
/// `SharedConstants.extraLetters`).
pub const EXTRA_LETTERS: &str = "АБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдежзийклмнопрстуфхцчшщъыьэюяЁё№—–„“”…";

/// The texture names of the main sheet and of the extra page.
pub const SHEET: &str = "font/default";
pub const EXTRA_PAGE: &str = "font/cyrillic";

/// Glyphs of the main sheet come first; the extra page's start at this index.
const EXTRA_FIRST: usize = 256;

/// The colour code character, `§`.
const CODE: u16 = 167;

/// The font: which glyph draws each character, how wide each glyph is and where it is on the texture.
pub struct Font {
    char_widths: Vec<i32>,
    /// For every UTF-16 unit, the glyph that draws it, or -1.
    glyph_of: Box<[i16]>,
    glyph_x: Vec<i32>,
    glyph_y: Vec<i32>,
    texel_u: f32,
    texel_v: f32,
    /// The colours of the sixteen colour codes, then the same darkened for shadows, as 0xRRGGBB.
    code_colors: [i32; 32],
    image: RgbaImage,
    texture: Option<TextureId>,
}

impl Font {
    /// The font from the asset folder's (or the reference) textures, else from the placeholder glyphs, with the
    /// colour codes' colours for anaglyph 3D if it is on. [`Font::upload`] makes its texture.
    pub fn load(assets: &Assets, anaglyph3d: bool) -> Self {
        let sheet = assets.find_texture(SHEET).map(|(image, _)| image).unwrap_or_else(placeholder::sheet);
        let extra = assets.find_texture(EXTRA_PAGE).map(|(image, _)| image).unwrap_or_else(placeholder::extra_page);
        Self::from_pages(&sheet, Some(&extra), anaglyph3d)
    }

    /// The font drawn with the placeholder glyphs only.
    pub fn placeholder(anaglyph3d: bool) -> Self {
        Self::from_pages(&placeholder::sheet(), Some(&placeholder::extra_page()), anaglyph3d)
    }

    /// The font from its two pages, as the Java's constructor built it.
    pub fn from_pages(sheet: &RgbaImage, extra: Option<&RgbaImage>, anaglyph3d: bool) -> Self {
        // Both pages go into one texture, the extra page under the main sheet; its height is kept a power of two.
        let extra_letters: Vec<u16> = EXTRA_LETTERS.encode_utf16().collect();
        let extra_rows = extra.map_or(0, |e| (e.height as usize / 8).min(extra_letters.len() / 16 + 1));
        let glyph_count = EXTRA_FIRST + extra_rows * 16;
        let mut tex_height = 128;
        while tex_height < 128 + extra_rows * 8 {
            tex_height *= 2;
        }

        let mut img = RgbaImage { width: 128, height: tex_height as u32, pixels: vec![0; 128 * tex_height * 4] };
        draw_image(&mut img, sheet, 0, Some((128, 128)));
        if let Some(extra) = extra {
            draw_image(&mut img, extra, 128, None);
        }

        let mut glyph_of = vec![-1i16; 65536].into_boxed_slice();
        for (i, c) in FONT_LETTERS.encode_utf16().enumerate() {
            glyph_of[c as usize] = (i + 32) as i16;
        }
        for (i, &c) in extra_letters.iter().enumerate().take(extra_rows * 16) {
            if glyph_of[c as usize] < 0 {
                glyph_of[c as usize] = (EXTRA_FIRST + i) as i16;
            }
        }

        let w = img.width as usize;
        // ARGB's low byte, as the Java read it: blue, where a pixel was drawn at all.
        let blue = |x: usize, y: usize| {
            let p = &img.pixels[(y * w + x) * 4..][..4];
            if p[3] == 0 { 0 } else { p[2] }
        };
        let mut char_widths = vec![0; glyph_count];
        for (i, width) in char_widths.iter_mut().enumerate() {
            let page = if i < EXTRA_FIRST { 0 } else { 128 };
            let cell = if i < EXTRA_FIRST { i } else { i - EXTRA_FIRST };
            let (xt, yt) = (cell % 16, cell / 16);
            let mut x = 7i32;
            while x >= 0 {
                let x_pixel = xt * 8 + x as usize;
                if (0..8).any(|y| blue(x_pixel, page + yt * 8 + y) > 0) {
                    break;
                }
                x -= 1;
            }
            if i == 32 {
                x = 2;
            }
            *width = x + 2;
        }

        let cell = |i: usize| if i < EXTRA_FIRST { i } else { i - EXTRA_FIRST };
        let glyph_x = (0..glyph_count).map(|i| (cell(i) % 16 * 8) as i32);
        let glyph_y = (0..glyph_count).map(|i| (cell(i) / 16 * 8 + if i < EXTRA_FIRST { 0 } else { 128 }) as i32);

        let mut code_colors = [0; 32];
        for (i, out) in code_colors.iter_mut().enumerate() {
            let i = i as i32;
            let br = (i >> 3 & 1) * 85;
            let mut r = (i >> 2 & 1) * 170 + br;
            let mut g = (i >> 1 & 1) * 170 + br;
            let mut b = (i & 1) * 170 + br;
            if i == 6 {
                r += 85;
            }
            if anaglyph3d {
                let cr = (r * 30 + g * 59 + b * 11) / 100;
                let cg = (r * 30 + g * 70) / 100;
                let cb = (r * 30 + b * 70) / 100;
                (r, g, b) = (cr, cg, cb);
            }
            if i >= 16 {
                r /= 4;
                g /= 4;
                b /= 4;
            }
            *out = r << 16 | g << 8 | b;
        }

        Self {
            char_widths,
            glyph_of,
            glyph_x: glyph_x.collect(),
            glyph_y: glyph_y.collect(),
            texel_u: 1.0 / 128.0,
            texel_v: 1.0 / tex_height as f32,
            code_colors,
            image: img,
            texture: None,
        }
    }

    /// Makes the font's texture, once.
    pub fn upload(&mut self, textures: &mut Textures) {
        if self.texture.is_none() {
            self.texture = Some(textures.get_texture(self.image.clone()));
        }
    }

    /// The texture the glyphs are on, as uploaded.
    pub fn texture(&self) -> Option<TextureId> {
        self.texture
    }

    /// Both pages as one picture, as the texture holds them.
    pub fn image(&self) -> &RgbaImage {
        &self.image
    }

    /// How many glyphs there are: the main sheet's 256 and the extra page's.
    pub fn glyph_count(&self) -> usize {
        self.char_widths.len()
    }

    /// A glyph's width in pixels.
    pub fn glyph_width(&self, glyph: usize) -> i32 {
        self.char_widths[glyph]
    }

    /// The glyph that draws a UTF-16 unit, if any.
    pub fn glyph_of(&self, unit: u16) -> Option<usize> {
        let g = self.glyph_of[unit as usize];
        (g >= 0).then_some(g as usize)
    }

    /// The colour of colour code `i` (0 to 15; 16 to 31 for the darkened shadow colours), 0xRRGGBB.
    pub fn code_color(&self, i: usize) -> i32 {
        self.code_colors[i]
    }

    /// Draws text with a shadow one pixel down and right.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_shadow(
        &self,
        rs: &mut RenderSystem,
        textures: &Textures,
        t: &mut Tesselator,
        s: &str,
        x: i32,
        y: i32,
        color: i32,
    ) {
        self.draw_darkened(rs, textures, t, s, x + 1, y + 1, color, true);
        self.draw(rs, textures, t, s, x, y, color);
    }

    /// Draws text at (x, y) in a colour, 0xAARRGGBB (no alpha is full alpha). Colour codes change the colour as they
    /// come, and the colour the text ends in stays current afterwards.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        rs: &mut RenderSystem,
        textures: &Textures,
        t: &mut Tesselator,
        s: &str,
        x: i32,
        y: i32,
        color: i32,
    ) {
        self.draw_darkened(rs, textures, t, s, x, y, color, false);
    }

    /// [`Font::draw`], darkened to a quarter for a shadow if `darken`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_darkened(
        &self,
        rs: &mut RenderSystem,
        textures: &Textures,
        t: &mut Tesselator,
        s: &str,
        x: i32,
        y: i32,
        color: i32,
        darken: bool,
    ) {
        if let Some(id) = self.texture {
            textures.bind(rs, id);
        }
        let (r, g, b, a) = self.build(t, s, x, y, color, darken);
        t.end(rs);
        rs.color(r, g, b, a);
    }

    /// Builds the quads of a line of text in `t` (begun here; ended by the caller) and returns the colour it ends
    /// in: [`Font::draw`] without the drawing, for tests and for whoever draws text into a mesh of its own.
    pub fn build(&self, t: &mut Tesselator, s: &str, x: i32, y: i32, color: i32, darken: bool) -> (f32, f32, f32, f32) {
        let mut color = color;
        if darken {
            let old_alpha = color & 0xFF000000u32 as i32;
            color = (color & 16579836) >> 2;
            color += old_alpha;
        }
        let mut r = (color >> 16 & 0xFF) as f32 / 255.0;
        let mut g = (color >> 8 & 0xFF) as f32 / 255.0;
        let mut b = (color & 0xFF) as f32 / 255.0;
        let mut a = (color >> 24 & 0xFF) as f32 / 255.0;
        if a == 0.0 {
            a = 1.0;
        }
        t.begin();
        t.color_fa(r, g, b, a);
        let mut cx = x as f32;
        // Each glyph is a quad a hair under 8 pixels square, so it never picks up its neighbour on the sheet.
        let sz = 7.99f32;
        let units: Vec<u16> = s.encode_utf16().collect();
        let mut i = 0;
        while i < units.len() {
            while units.len() > i + 1 && units[i] == CODE {
                let mut cc = code_index(units[i + 1]);
                if !(0..=15).contains(&cc) {
                    cc = 15;
                }
                let code = self.code_colors[(cc + if darken { 16 } else { 0 }) as usize];
                r = (code >> 16 & 0xFF) as f32 / 255.0;
                g = (code >> 8 & 0xFF) as f32 / 255.0;
                b = (code & 0xFF) as f32 / 255.0;
                t.color_fa(r, g, b, a);
                i += 2;
            }
            if i < units.len()
                && let Some(ch) = self.glyph_of(units[i])
            {
                let u0 = self.glyph_x[ch] as f32 * self.texel_u;
                let v0 = self.glyph_y[ch] as f32 * self.texel_v;
                let u1 = (self.glyph_x[ch] as f32 + sz) * self.texel_u;
                let v1 = (self.glyph_y[ch] as f32 + sz) * self.texel_v;
                let (yf, ys) = (y as f32, y as f32 + sz);
                t.vertex_uv(cx as f64, ys as f64, 0.0, u0 as f64, v1 as f64);
                t.vertex_uv((cx + sz) as f64, ys as f64, 0.0, u1 as f64, v1 as f64);
                t.vertex_uv((cx + sz) as f64, yf as f64, 0.0, u1 as f64, v0 as f64);
                t.vertex_uv(cx as f64, yf as f64, 0.0, u0 as f64, v0 as f64);
                cx += self.char_widths[ch] as f32;
            }
            i += 1;
        }
        (r, g, b, a)
    }

    /// The width of text in pixels; a colour code and the character after it take none.
    pub fn width(&self, s: &str) -> i32 {
        let units: Vec<u16> = s.encode_utf16().collect();
        self.width_units(&units)
    }

    fn width_units(&self, s: &[u16]) -> i32 {
        let mut len = 0;
        let mut i = 0;
        while i < s.len() {
            if s[i] == CODE {
                i += 1;
            } else if let Some(ch) = self.glyph_of(s[i]) {
                len += self.char_widths[ch];
            }
            i += 1;
        }
        len
    }

    /// Draws text wrapped to lines `w` pixels wide, 8 pixels apart, from (x, y): at line breaks, between words, and
    /// inside a word too long for a line.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_word_wrap(
        &self,
        rs: &mut RenderSystem,
        textures: &Textures,
        t: &mut Tesselator,
        s: &str,
        x: i32,
        y: i32,
        w: i32,
        color: i32,
    ) {
        for (line, ly) in self.word_wrap(s, y, w) {
            self.draw(rs, textures, t, &line, x, ly, color);
        }
    }

    /// The lines [`Font::draw_word_wrap`] draws and the height of each: the Java's wrapping, kept exactly.
    pub fn word_wrap(&self, s: &str, y: i32, w: i32) -> Vec<(String, i32)> {
        let units: Vec<u16> = s.encode_utf16().collect();
        let mut out = Vec::new();
        self.wrap(&units, y, w, &mut |line, ly| out.push((String::from_utf16_lossy(line), ly)));
        out
    }

    fn wrap(&self, s: &[u16], mut h: i32, w: i32, draw: &mut dyn FnMut(&[u16], i32)) {
        let lines = java_split(s, b'\n' as u16);
        if lines.len() > 1 {
            for line in lines {
                self.wrap(line, h, w, draw);
                h += self.wrap_height(line, w);
            }
            return;
        }
        self.wrap_words(s, w, &mut |line| {
            draw(line, h);
            h += 8;
        });
    }

    /// The height text takes wrapped to `w` pixels, at least one line.
    pub fn get_word_wrap_height(&self, s: &str, w: i32) -> i32 {
        let units: Vec<u16> = s.encode_utf16().collect();
        self.wrap_height(&units, w)
    }

    fn wrap_height(&self, s: &[u16], w: i32) -> i32 {
        let lines = java_split(s, b'\n' as u16);
        if lines.len() > 1 {
            return lines.iter().map(|line| self.wrap_height(line, w)).sum();
        }
        let mut h = 0;
        self.wrap_words(s, w, &mut |_| h += 8);
        if h < 8 {
            h += 8;
        }
        h
    }

    /// Breaks one line of text into the pieces drawn on lines of their own. A piece is as many words as fit (each
    /// with its space after it); a piece still too wide is cut where the next character would no longer fit. Pieces
    /// that are only spaces are dropped.
    ///
    /// The Java looped forever when not even a piece's first character fit; here such a piece is let through whole.
    fn wrap_words(&self, s: &[u16], w: i32, line: &mut dyn FnMut(&[u16])) {
        let space = b' ' as u16;
        let words = java_split(s, space);
        let mut pos = 0;
        while pos < words.len() {
            let mut str: Vec<u16> = words[pos].to_vec();
            str.push(space);
            pos += 1;
            while pos < words.len() && self.width_units(&[str.as_slice(), words[pos]].concat()) < w {
                str.extend_from_slice(words[pos]);
                str.push(space);
                pos += 1;
            }
            while self.width_units(&str) > w {
                let mut n = 0;
                while self.width_units(&str[..n + 1]) <= w {
                    n += 1;
                }
                if n == 0 {
                    break;
                }
                if !java_trim(&str[..n]).is_empty() {
                    line(&str[..n]);
                }
                str.drain(..n);
            }
            if !java_trim(&str).is_empty() {
                line(&str);
            }
        }
    }
}

/// `"0123456789abcdef".indexOf(Character.toLowerCase(c))`: only ASCII letters lower-case into that range.
fn code_index(c: u16) -> i32 {
    let c = if (b'A' as u16..=b'Z' as u16).contains(&c) { c + 32 } else { c };
    match c {
        0x30..=0x39 => (c - 0x30) as i32,
        0x61..=0x66 => (c - 0x61 + 10) as i32,
        _ => -1,
    }
}

/// `String.split` on one character: the pieces between separators, with trailing empty ones dropped; a string with
/// no separator is one piece, even when empty.
fn java_split(s: &[u16], sep: u16) -> Vec<&[u16]> {
    if !s.contains(&sep) {
        return vec![s];
    }
    let mut parts: Vec<&[u16]> = s.split(|&c| c == sep).collect();
    while parts.last().is_some_and(|p| p.is_empty()) {
        parts.pop();
    }
    parts
}

/// `String.trim`: without the characters up to and including the space at either end.
fn java_trim(s: &[u16]) -> &[u16] {
    let start = s.iter().position(|&c| c > 32).unwrap_or(s.len());
    let end = s.iter().rposition(|&c| c > 32).map_or(start, |e| e + 1);
    &s[start..end]
}

/// Draws `src` onto `dst` at (0, y) over what is there, scaled to `size` by nearest pixels if given (as
/// `Graphics.drawImage` did), and clipped to `dst`.
fn draw_image(dst: &mut RgbaImage, src: &RgbaImage, y0: usize, size: Option<(usize, usize)>) {
    let (w, h) = size.unwrap_or((src.width as usize, src.height as usize));
    let dw = dst.width as usize;
    for y in 0..h.min(dst.height as usize - y0) {
        for x in 0..w.min(dw) {
            let sx = x * src.width as usize / w;
            let sy = y * src.height as usize / h;
            let s = &src.pixels[(sy * src.width as usize + sx) * 4..][..4];
            let d = &mut dst.pixels[((y0 + y) * dw + x) * 4..][..4];
            let sa = s[3] as u32;
            if sa == 0 {
                continue;
            }
            // Source over: onto a clear pixel, the source as it is.
            let da = d[3] as u32 * (255 - sa) / 255;
            let a = sa + da;
            for k in 0..3 {
                d[k] = ((s[k] as u32 * sa + d[k] as u32 * da) / a) as u8;
            }
            d[3] = a as u8;
        }
    }
}

pub mod placeholder {
    //! The placeholder glyphs as the two pages of a font texture: white on clear.

    use super::{EXTRA_LETTERS, FONT_LETTERS};
    use pc_assets::RgbaImage;
    use std::collections::HashMap;

    const GLYPHS: &str = include_str!("placeholder_glyphs.txt");

    /// Each glyph's rows by character, '#' for a pixel.
    pub fn glyphs() -> HashMap<char, Vec<String>> {
        let mut out: HashMap<char, Vec<String>> = HashMap::new();
        let mut lines = GLYPHS.lines().skip_while(|l| l.starts_with("# ") || *l == "#").peekable();
        while let Some(head) = lines.next() {
            if head.is_empty() {
                continue;
            }
            if let Some((c, same)) = head.split_once(" = ") {
                let rows = out[&same.chars().next().expect("a glyph to copy")].clone();
                out.insert(c.chars().next().expect("a character"), rows);
                continue;
            }
            let c = if head == "space" { ' ' } else { head.chars().next().expect("a character") };
            let rows: Vec<String> = (0..8).map(|_| lines.next().expect("8 rows").to_owned()).collect();
            assert!(rows.iter().all(|r| r.chars().all(|c| c == '.' || c == '#')), "glyph {c:?}: rows of . and #");
            out.insert(c, rows);
        }
        out
    }

    fn page(height: u32, cells: impl Iterator<Item = (usize, char)>) -> RgbaImage {
        let glyphs = glyphs();
        let mut img = RgbaImage { width: 128, height, pixels: vec![0; 128 * height as usize * 4] };
        for (cell, c) in cells {
            let Some(rows) = glyphs.get(&c) else { continue };
            let (cx, cy) = (cell % 16 * 8, cell / 16 * 8);
            for (y, row) in rows.iter().enumerate() {
                for (x, p) in row.chars().take(8).enumerate() {
                    if p == '#' {
                        let i = ((cy + y) * 128 + cx + x) * 4;
                        img.pixels[i..i + 4].copy_from_slice(&[255; 4]);
                    }
                }
            }
        }
        img
    }

    /// The main sheet, 128 x 128.
    pub fn sheet() -> RgbaImage {
        page(128, FONT_LETTERS.chars().enumerate().map(|(i, c)| (i + 32, c)))
    }

    /// The extra page, 128 pixels wide and as many rows of 8 as its characters need.
    pub fn extra_page() -> RgbaImage {
        let n = EXTRA_LETTERS.chars().count();
        page((n.div_ceil(16) * 8) as u32, EXTRA_LETTERS.chars().enumerate())
    }
}
