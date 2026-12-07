//! Packs sprites of any size into the smallest power-of-two atlas they fit in (Java: `texture.Stitcher`).
//!
//! Sprites are inserted largest first into a guillotine tree: each placed sprite splits the free rectangle it was put in
//! into the space to its right and the space below it. If they do not all fit, the atlas grows along its shorter side
//! and packing starts over, until it fits or the device's largest texture size is passed.
//!
//! Each sprite takes a slot with room round it (padding, which the atlas fills with its edge texels repeated outward),
//! so that a lookup a hair outside a sprite reads its own edge. With mipmaps the padding is wider, and each slot is a
//! whole number of times `align` in size, the texels of its smallest copy, so that every copy of a sprite starts on a
//! whole texel of its level and nothing of one sprite runs into another's, as Minecraft 26.1's Stitcher lays them out.

use super::atlas_sprite::AtlasSprite;
use super::icon::Icon;
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct StitcherError(pub String);

pub struct Stitcher {
    max_size: i32,
    padding: i32,
    align: i32,
    sprites: Vec<Arc<AtlasSprite>>,
    width: i32,
    height: i32,
}

/// A free or used rectangle of the guillotine tree; `right` and `below` index the arena once it is used.
struct Slot {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    right: usize,
    below: usize,
    used: bool,
}

impl Stitcher {
    pub fn new(max_size: i32, padding: i32, align: i32) -> Self {
        Self { max_size, padding, align, sprites: Vec::new(), width: 0, height: 0 }
    }

    /// The width of a sprite's slot: it and its padding, made up to a whole number of times the alignment.
    fn slot_width(&self, sprite: &AtlasSprite) -> i32 {
        round_up(sprite.get_width() + self.padding * 2, self.align)
    }

    fn slot_height(&self, sprite: &AtlasSprite) -> i32 {
        round_up(sprite.get_height() + self.padding * 2, self.align)
    }

    pub fn add(&mut self, sprite: Arc<AtlasSprite>) {
        self.sprites.push(sprite);
    }

    pub fn get_width(&self) -> i32 {
        self.width
    }

    pub fn get_height(&self) -> i32 {
        self.height
    }

    /// Lays out every added sprite and records its position and UVs on the sprite.
    pub fn stitch(&mut self) -> Result<(), StitcherError> {
        let mut sprites = std::mem::take(&mut self.sprites);
        // Tallest first, then widest, then by name; a stable sort, as Collections.sort is.
        sprites.sort_by(|a, b| {
            self.slot_height(b)
                .cmp(&self.slot_height(a))
                .then(self.slot_width(b).cmp(&self.slot_width(a)))
                .then_with(|| java_compare(a.get_name(), b.get_name()))
        });
        self.sprites = sprites;
        let mut area = 0i64;
        let mut widest = 1;
        let mut tallest = 1;
        for sprite in &self.sprites {
            area += self.slot_width(sprite) as i64 * self.slot_height(sprite) as i64;
            widest = widest.max(self.slot_width(sprite));
            tallest = tallest.max(self.slot_height(sprite));
        }
        if widest > self.max_size || tallest > self.max_size {
            return Err(StitcherError(format!(
                "A {widest}x{tallest} texture does not fit in the maximum texture size of {}",
                self.max_size
            )));
        }
        self.width = next_power_of_two(widest);
        self.height = next_power_of_two(tallest);
        while (self.width as i64) * (self.height as i64) < area {
            self.grow()?;
        }
        while !self.try_pack() {
            self.grow()?;
        }
        Ok(())
    }

    fn grow(&mut self) -> Result<(), StitcherError> {
        if self.width <= self.height {
            self.width *= 2;
        } else {
            self.height *= 2;
        }
        if self.width > self.max_size || self.height > self.max_size {
            return Err(StitcherError(format!(
                "Unable to fit {} textures into a {}x{} atlas",
                self.sprites.len(),
                self.max_size,
                self.max_size
            )));
        }
        Ok(())
    }

    fn try_pack(&self) -> bool {
        let mut slots =
            vec![Slot { x: 0, y: 0, width: self.width, height: self.height, right: 0, below: 0, used: false }];
        let mut positions = Vec::with_capacity(self.sprites.len());
        for sprite in &self.sprites {
            match insert(&mut slots, 0, self.slot_width(sprite), self.slot_height(sprite)) {
                Some(slot) => positions.push((slots[slot].x, slots[slot].y)),
                None => return false,
            }
        }
        for (sprite, (x, y)) in self.sprites.iter().zip(positions) {
            sprite.place(x + self.padding, y + self.padding, self.width, self.height, self.padding);
        }
        true
    }
}

/// `Slot.insert`: the first free slot, right before below, that takes a w by h rectangle, splitting it.
fn insert(slots: &mut Vec<Slot>, at: usize, w: i32, h: i32) -> Option<usize> {
    if slots[at].used {
        let (right, below) = (slots[at].right, slots[at].below);
        return insert(slots, right, w, h).or_else(|| insert(slots, below, w, h));
    }
    let s = &slots[at];
    if w <= s.width && h <= s.height {
        let right = Slot { x: s.x + w, y: s.y, width: s.width - w, height: h, right: 0, below: 0, used: false };
        let below = Slot { x: s.x, y: s.y + h, width: s.width, height: s.height - h, right: 0, below: 0, used: false };
        let n = slots.len();
        slots.push(right);
        slots.push(below);
        let s = &mut slots[at];
        s.used = true;
        s.right = n;
        s.below = n + 1;
        Some(at)
    } else {
        None
    }
}

fn round_up(value: i32, multiple: i32) -> i32 {
    (value + multiple - 1) / multiple * multiple
}

fn next_power_of_two(value: i32) -> i32 {
    let mut result = 1;
    while result < value {
        result <<= 1;
    }
    result
}

/// `String.compareTo`: by UTF-16 code units.
fn java_compare(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}
