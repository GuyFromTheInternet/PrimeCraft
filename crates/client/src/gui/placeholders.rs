//! Placeholders for the interface's textures: what the GUI draws where no texture file was supplied.
//!
//! `pc_assets::placeholder` makes a square of grain in a colour from the name, which serves blocks and mobs but makes
//! the interface unreadable: a crosshair that is a square, hearts that are one bar, a button with no edge. These are
//! drawn here instead, as plain shapes of this port's own (nothing of Mojang's): a button with a bevel, a heart, a
//! window with frames where its menu's slots are. They are used only where neither the reference textures nor the
//! player's pack have the file ([`GuiTextures::load`]).

use pc_assets::RgbaImage;
use pc_render::textures::{TextureId, Textures};
use std::collections::HashMap;

/// The interface's textures by name, with the placeholders made here for those that have no file.
#[derive(Debug, Default)]
pub struct GuiTextures {
    ids: HashMap<String, TextureId>,
}

impl GuiTextures {
    /// The texture `path` (`/gui/gui.png`, `%blur%/misc/vignette.png`): its file if there is one, else this module's
    /// placeholder if it has one, else the generic placeholder.
    pub fn load(&mut self, textures: &mut Textures, path: &str) -> TextureId {
        if let Some(&id) = self.ids.get(path) {
            return id;
        }
        let name = resource_name(path);
        let id = match textures.assets().texture_origin(name) {
            None => match placeholder(name) {
                Some(image) => textures.get_texture(image),
                None => textures.load_texture(path),
            },
            Some(_) => textures.load_texture(path),
        };
        self.ids.insert(path.to_string(), id);
        id
    }

    /// Forgets the textures, after the texture pack changed.
    pub fn clear(&mut self) {
        self.ids.clear();
    }
}

/// A texture's name as the assets know it: no `%blur%` or `%clamp%`, no leading `/`, no `.png`.
fn resource_name(path: &str) -> &str {
    let path = path.strip_prefix("%blur%").or_else(|| path.strip_prefix("%clamp%")).unwrap_or(path);
    let path = path.strip_prefix('/').unwrap_or(path);
    path.strip_suffix(".png").unwrap_or(path)
}

/// The placeholder for the GUI texture `name`, if this module draws one.
pub fn placeholder(name: &str) -> Option<RgbaImage> {
    let sprite = name.strip_prefix("textures/gui/sprites/");
    Some(match (sprite, name) {
        (Some("widget/button"), _) => button(200, 20, [111, 111, 111], [170, 170, 170], [60, 60, 60], [0, 0, 0]),
        (Some("widget/button_highlighted"), _) => {
            button(200, 20, [126, 136, 191], [188, 198, 255], [70, 78, 120], [255, 255, 255])
        }
        (Some("widget/button_disabled"), _) => button(200, 20, [44, 44, 44], [60, 60, 60], [30, 30, 30], [0, 0, 0]),
        (Some("hud/hotbar"), _) => hotbar(),
        (Some("hud/hotbar_selection"), _) => hotbar_selection(),
        (Some("hud/crosshair"), _) => crosshair(),
        (Some(s), _) if s.starts_with("hud/heart/") => heart(&s["hud/heart/".len()..]),
        (Some("hud/armor_full"), _) => armor(2),
        (Some("hud/armor_half"), _) => armor(1),
        (Some("hud/armor_empty"), _) => armor(0),
        (Some("hud/air"), _) => bubble(false),
        (Some("hud/air_bursting"), _) => bubble(true),
        (Some("container/furnace/lit_progress"), _) => flame(14, 14, [255, 160, 30, 255]),
        (Some("container/furnace/burn_progress"), _) => arrow(24, 16, [255, 255, 255, 255]),
        (Some("screen_particle"), _) => filled(8, 8, [255, 255, 255, 255]),
        (Some("achievement/frame"), _) => frame(26, [198, 198, 198], [255, 255, 255], [85, 85, 85]),
        (Some("achievement/frame_special"), _) => frame(26, [230, 200, 80], [255, 240, 150], [140, 100, 20]),
        (Some("achievement/toast"), _) => button(160, 32, [30, 30, 30], [90, 90, 90], [10, 10, 10], [0, 0, 0]),
        (Some("statistics/slot"), _) => frame(18, [139, 139, 139], [55, 55, 55], [255, 255, 255]),
        (Some("statistics/header"), _) => frame(18, [198, 198, 198], [255, 255, 255], [85, 85, 85]),
        (Some("statistics/sort_up"), _) => sort_arrow(true),
        (Some("statistics/sort_down"), _) => sort_arrow(false),
        (Some(s), _) if s.starts_with("statistics/") => stat_icon(&s["statistics/".len()..]),
        (_, "textures/gui/achievement/window") => achievement_window(),
        (_, "gui/background") => background(),
        (_, "gui/inventory") => inventory_sheet(),
        (_, "gui/container") => container_sheet(),
        (_, "gui/crafting") => crafting_sheet(),
        (_, "gui/trap") => trap_sheet(),
        (_, "textures/gui/container/furnace") => furnace_image(),
        (_, "misc/vignette") => vignette(),
        (_, "misc/pumpkinblur") => pumpkin_blur(),
        _ => return None,
    })
}

// ---- Drawing ---------------------------------------------------------------------------------------------------------

struct Canvas {
    image: RgbaImage,
}

impl Canvas {
    fn new(w: u32, h: u32) -> Self {
        Canvas { image: RgbaImage { width: w, height: h, pixels: vec![0; (w * h * 4) as usize] } }
    }

    fn set(&mut self, x: i32, y: i32, c: [u8; 4]) {
        if x >= 0 && y >= 0 && (x as u32) < self.image.width && (y as u32) < self.image.height {
            let i = ((y as u32 * self.image.width + x as u32) * 4) as usize;
            self.image.pixels[i..i + 4].copy_from_slice(&c);
        }
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 4]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }

    /// A box with a light top-left edge and a dark bottom-right one, `w` by `h`.
    fn bevel(&mut self, x: i32, y: i32, w: i32, h: i32, fill: [u8; 3], light: [u8; 3], dark: [u8; 3]) {
        self.rect(x, y, w, h, rgb(fill));
        self.rect(x, y, w, 1, rgb(light));
        self.rect(x, y, 1, h, rgb(light));
        self.rect(x, y + h - 1, w, 1, rgb(dark));
        self.rect(x + w - 1, y, 1, h, rgb(dark));
    }

    /// An 18 x 18 slot frame round a slot at (x, y), sunk into the window.
    fn slot(&mut self, x: i32, y: i32) {
        self.bevel(x - 1, y - 1, 18, 18, [139, 139, 139], [55, 55, 55], [255, 255, 255]);
    }

    /// The menu window, 176 wide and `h` high, at the top of the sheet at y `y0`.
    fn window(&mut self, y0: i32, h: i32) {
        let w = 176;
        self.rect(1, y0, w - 2, h, rgb([0, 0, 0]));
        self.rect(0, y0 + 1, w, h - 2, rgb([0, 0, 0]));
        self.rect(1, y0 + 1, w - 2, h - 2, rgb([198, 198, 198]));
        self.rect(1, y0 + 1, w - 3, 2, rgb([255, 255, 255]));
        self.rect(1, y0 + 1, 2, h - 3, rgb([255, 255, 255]));
        self.rect(3, y0 + h - 3, w - 4, 2, rgb([85, 85, 85]));
        self.rect(w - 3, y0 + 3, 2, h - 4, rgb([85, 85, 85]));
    }

    /// The player's inventory and hotbar, their top row at y `y`.
    fn inventory(&mut self, y: i32, hotbar_y: i32) {
        for r in 0..3 {
            for c in 0..9 {
                self.slot(8 + c * 18, y + r * 18);
            }
        }
        for c in 0..9 {
            self.slot(8 + c * 18, hotbar_y);
        }
    }

    /// A shape from rows of characters: `X` in `a`, `o` in `b`, anything else clear.
    fn shape(&mut self, rows: &[&str], a: [u8; 4], b: [u8; 4]) {
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                match ch {
                    'X' => self.set(x as i32, y as i32, a),
                    'o' => self.set(x as i32, y as i32, b),
                    _ => {}
                }
            }
        }
    }

    fn done(self) -> RgbaImage {
        self.image
    }
}

fn rgb(c: [u8; 3]) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}

fn filled(w: u32, h: u32, c: [u8; 4]) -> RgbaImage {
    let mut canvas = Canvas::new(w, h);
    canvas.rect(0, 0, w as i32, h as i32, c);
    canvas.done()
}

// ---- The pictures ----------------------------------------------------------------------------------------------------

fn button(w: u32, h: u32, fill: [u8; 3], light: [u8; 3], dark: [u8; 3], edge: [u8; 3]) -> RgbaImage {
    let mut c = Canvas::new(w, h);
    let (w, h) = (w as i32, h as i32);
    c.rect(0, 0, w, h, rgb(edge));
    c.bevel(1, 1, w - 2, h - 2, fill, light, dark);
    c.done()
}

fn hotbar() -> RgbaImage {
    let mut c = Canvas::new(182, 22);
    c.rect(0, 0, 182, 22, [20, 20, 20, 150]);
    c.rect(0, 0, 182, 1, [110, 110, 110, 255]);
    c.rect(0, 21, 182, 1, [110, 110, 110, 255]);
    for i in 0..=9 {
        c.rect(i * 20, 0, 2, 22, [110, 110, 110, 255]);
    }
    c.done()
}

fn hotbar_selection() -> RgbaImage {
    let mut c = Canvas::new(24, 24);
    c.rect(0, 0, 24, 2, [255, 255, 255, 255]);
    c.rect(0, 20, 24, 2, [255, 255, 255, 255]);
    c.rect(0, 0, 2, 22, [255, 255, 255, 255]);
    c.rect(22, 0, 2, 22, [255, 255, 255, 255]);
    c.done()
}

/// A plus centred 7 pixels in. The HUD inverts what is under its white and leaves what is under black alone.
fn crosshair() -> RgbaImage {
    let mut c = Canvas::new(16, 16);
    c.rect(7, 3, 1, 9, [255, 255, 255, 255]);
    c.rect(3, 7, 9, 1, [255, 255, 255, 255]);
    c.done()
}

const HEART: [&str; 9] = [
    ".XX...XX.",
    "XooX.XooX",
    "XoooXoooX",
    "XoooooooX",
    "XoooooooX",
    ".XoooooX.",
    "..XoooX..",
    "...XoX...",
    "....X....",
];

fn heart(kind: &str) -> RgbaImage {
    let mut c = Canvas::new(9, 9);
    let blinking = kind.ends_with("_blinking");
    let red = if blinking { [255, 200, 200, 255] } else { [210, 20, 20, 255] };
    match kind.trim_end_matches("_blinking") {
        "container" => {
            let edge = if blinking { [255, 255, 255, 255] } else { [0, 0, 0, 255] };
            c.shape(&HEART, edge, [50, 10, 10, 255]);
        }
        "full" => c.shape(&HEART, [0, 0, 0, 0], red),
        _ => {
            let half: Vec<String> = HEART.iter().map(|r| r.chars().take(5).collect()).collect();
            let rows: Vec<&str> = half.iter().map(String::as_str).collect();
            c.shape(&rows, [0, 0, 0, 0], red);
        }
    }
    c.done()
}

/// A chestplate: 0 its outline, 1 its left half filled, 2 filled.
fn armor(fill: i32) -> RgbaImage {
    const SHAPE: [&str; 9] =
        ["XXX.XXX..", "XoooooX..", "XoooooX..", ".XoooX...", ".XoooX...", ".XoooX...", ".XXXXX...", "", ""];
    let mut c = Canvas::new(9, 9);
    let grey = [200, 200, 210, 255];
    let rows: Vec<String> = SHAPE
        .iter()
        .map(|r| match fill {
            0 => r.replace('o', "."),
            1 => r.chars().enumerate().map(|(x, ch)| if ch == 'o' && x > 3 { '.' } else { ch }).collect(),
            _ => r.to_string(),
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    c.shape(&rows, [40, 40, 40, 255], grey);
    c.done()
}

fn bubble(bursting: bool) -> RgbaImage {
    let rows: &[&str] = if bursting {
        &["", "", ".X...X..", "..X.X...", "........", "..X.X...", ".X...X..", ""]
    } else {
        &["", "..XXX...", ".XooOX..", ".XoooX..", ".XoooX..", "..XXX...", "", ""]
    };
    let mut c = Canvas::new(9, 9);
    c.shape(rows, [40, 90, 220, 255], [170, 210, 255, 255]);
    c.done()
}

fn flame(w: u32, h: u32, col: [u8; 4]) -> RgbaImage {
    let mut c = Canvas::new(w, h);
    for y in 0..h as i32 {
        let half = (y * 6 / h as i32).min(6);
        c.rect(7 - half, y, half * 2, 1, col);
    }
    c.done()
}

fn arrow(w: u32, h: u32, col: [u8; 4]) -> RgbaImage {
    let mut c = Canvas::new(w, h);
    c.rect(0, 6, 16, 4, col);
    for i in 0..8 {
        c.rect(16 + i, i, 1, h as i32 - i * 2, col);
    }
    c.done()
}

fn background() -> RgbaImage {
    let mut c = Canvas::new(16, 16);
    for y in 0..16 {
        for x in 0..16 {
            let n = ((x * 7 + y * 13 + x * y * 3) % 9) as u8;
            c.set(x, y, [100 + n * 4, 72 + n * 3, 50 + n * 2, 255]);
        }
    }
    c.done()
}

fn inventory_sheet() -> RgbaImage {
    let mut c = Canvas::new(256, 256);
    c.window(0, 166);
    for i in 0..4 {
        c.slot(8, 8 + i * 18);
    }
    c.rect(26, 8, 52, 70, rgb([0, 0, 0]));
    for r in 0..2 {
        for col in 0..2 {
            c.slot(88 + col * 18, 26 + r * 18);
        }
    }
    arrow_outline(&mut c, 125, 36);
    c.slot(144, 36);
    c.inventory(84, 142);
    c.done()
}

fn container_sheet() -> RgbaImage {
    let mut c = Canvas::new(256, 256);
    // One tall window: the top part, as many rows of slots as a large chest has (6), of which a chest draws as many
    // rows as it has and no bottom edge; and the bottom part from y 126, the player's inventory, with no top edge.
    c.window(0, 222);
    for r in 0..6 {
        for col in 0..9 {
            c.slot(8 + col * 18, 18 + r * 18);
        }
    }
    c.inventory(140, 198);
    c.done()
}

fn crafting_sheet() -> RgbaImage {
    let mut c = Canvas::new(256, 256);
    c.window(0, 166);
    for r in 0..3 {
        for col in 0..3 {
            c.slot(30 + col * 18, 17 + r * 18);
        }
    }
    arrow_outline(&mut c, 90, 35);
    c.bevel(119, 30, 26, 26, [139, 139, 139], [55, 55, 55], [255, 255, 255]);
    c.inventory(84, 142);
    c.done()
}

fn trap_sheet() -> RgbaImage {
    let mut c = Canvas::new(256, 256);
    c.window(0, 166);
    for r in 0..3 {
        for col in 0..3 {
            c.slot(62 + col * 18, 17 + r * 18);
        }
    }
    c.inventory(84, 142);
    c.done()
}

fn furnace_image() -> RgbaImage {
    let mut c = Canvas::new(176, 166);
    c.window(0, 166);
    c.slot(56, 17);
    c.slot(56, 53);
    c.bevel(111, 30, 26, 26, [139, 139, 139], [55, 55, 55], [255, 255, 255]);
    c.slot(116, 35);
    let flame = flame(14, 14, [139, 139, 139, 255]);
    paste(&mut c, &flame, 56, 36);
    arrow_outline(&mut c, 79, 34);
    c.inventory(84, 142);
    c.done()
}

/// The empty arrow a furnace or a grid points to its result with.
fn arrow_outline(c: &mut Canvas, x: i32, y: i32) {
    let a = arrow(24, 16, [139, 139, 139, 255]);
    paste(c, &a, x, y);
}

fn paste(c: &mut Canvas, image: &RgbaImage, x: i32, y: i32) {
    for yy in 0..image.height as i32 {
        for xx in 0..image.width as i32 {
            let i = ((yy as u32 * image.width + xx as u32) * 4) as usize;
            let p = &image.pixels[i..i + 4];
            if p[3] > 0 {
                c.set(x + xx, y + yy, [p[0], p[1], p[2], p[3]]);
            }
        }
    }
}

/// A square with a bevel, `size` across.
fn frame(size: u32, fill: [u8; 3], light: [u8; 3], dark: [u8; 3]) -> RgbaImage {
    let mut c = Canvas::new(size, size);
    let s = size as i32;
    c.rect(0, 0, s, s, rgb([0, 0, 0]));
    c.bevel(1, 1, s - 2, s - 2, fill, light, dark);
    c.done()
}

/// The statistics' sort mark: a small triangle up or down, in an 18 x 18 square.
fn sort_arrow(up: bool) -> RgbaImage {
    let mut c = Canvas::new(18, 18);
    for i in 0..5 {
        let y = if up { 6 + i } else { 10 - i };
        c.rect(9 - i, y, i * 2 + 1, 1, [255, 255, 255, 255]);
    }
    c.done()
}

/// A column's mark in the statistics' header: a plus for crafted, a dot for used, a cross for broken, a pick for
/// mined.
fn stat_icon(name: &str) -> RgbaImage {
    let mut c = Canvas::new(18, 18);
    let ink = [40, 40, 40, 255];
    match name {
        "item_crafted" => {
            c.rect(8, 4, 2, 10, ink);
            c.rect(4, 8, 10, 2, ink);
        }
        "item_broken" => {
            for i in 0..9 {
                c.rect(4 + i, 4 + i, 2, 1, ink);
                c.rect(12 - i, 4 + i, 2, 1, ink);
            }
        }
        "block_mined" => {
            c.rect(4, 4, 10, 2, ink);
            for i in 0..8 {
                c.rect(8, 6 + i, 2, 1, ink);
            }
        }
        _ => c.rect(6, 6, 6, 6, ink),
    }
    c.done()
}

/// The achievements' window: a frame round the map's view, which is left clear (224 x 155 at 16, 17).
fn achievement_window() -> RgbaImage {
    let mut c = Canvas::new(256, 202);
    let (w, h) = (256, 202);
    c.rect(1, 0, w - 2, h, rgb([0, 0, 0]));
    c.rect(0, 1, w, h - 2, rgb([0, 0, 0]));
    c.rect(1, 1, w - 2, h - 2, rgb([198, 198, 198]));
    c.rect(1, 1, w - 3, 2, rgb([255, 255, 255]));
    c.rect(1, 1, 2, h - 3, rgb([255, 255, 255]));
    c.rect(3, h - 3, w - 4, 2, rgb([85, 85, 85]));
    c.rect(w - 3, 3, 2, h - 4, rgb([85, 85, 85]));
    c.rect(15, 16, 226, 157, rgb([55, 55, 55]));
    c.rect(16, 17, 224, 155, [0, 0, 0, 0]);
    c.done()
}

/// Black in the middle, greying towards the corners: the HUD darkens by it.
fn vignette() -> RgbaImage {
    // Large, as it is read texel for texel.
    let size = 256;
    let mut c = Canvas::new(size, size);
    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let dx = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let dy = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let d = ((dx * dx + dy * dy).sqrt() - 0.6).clamp(0.0, 1.0) / 0.8;
            let v = (d * d * 160.0).min(255.0) as u8;
            c.set(x, y, [v, v, v, 255]);
        }
    }
    c.done()
}

/// Orange round a clear window: the inside of a pumpkin.
fn pumpkin_blur() -> RgbaImage {
    let size = 256;
    let mut c = Canvas::new(size, size);
    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let dx = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let dy = ((y as f32 + 0.5) / size as f32 * 2.0 - 1.0) * 1.6;
            let a = (((dx * dx + dy * dy).sqrt() - 0.5) * 4.0).clamp(0.0, 1.0);
            c.set(x, y, [200, 110, 20, (a * 255.0) as u8]);
        }
    }
    c.done()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_the_resources() {
        assert_eq!(resource_name("%blur%/misc/vignette.png"), "misc/vignette");
        assert_eq!(resource_name("/textures/gui/sprites/hud/hotbar.png"), "textures/gui/sprites/hud/hotbar");
        for name in [
            "textures/gui/sprites/widget/button",
            "textures/gui/sprites/hud/heart/half_blinking",
            "gui/container",
            "misc/vignette",
        ] {
            assert!(placeholder(name).is_some(), "{name}");
        }
        assert!(placeholder("mob/pig").is_none());
    }
}
