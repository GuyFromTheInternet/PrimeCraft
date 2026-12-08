//! `world.level.tile.entity.SignTileEntity`: a sign's four lines of text (Java: `SignTileEntity`).

use super::{BlockEntity, BlockEntityBase, block_entity_load, block_entity_save};
use pc_nbt::CompoundTag;
use std::any::Any;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct SignBlockEntity {
    pub base: BlockEntityBase,
    /// `messages`: the four lines, top first. The renderer (WP17) draws them.
    pub messages: [String; 4],
    /// `selectedLine`: the line the edit screen's cursor is on, -1 when not editing. The renderer reads it.
    pub selected_line: i32,
    /// `editable`: false once loaded from a save. Java never read it.
    pub editable: bool,
}

impl Default for SignBlockEntity {
    fn default() -> Self {
        Self::new()
    }
}

/// `s.substring(0, 15)` when `s.length() > 15`: Java measured and cut in UTF-16 units. A cut through a surrogate pair
/// leaves Java a lone surrogate, which a Rust string cannot hold; it becomes U+FFFD.
fn cut_to_15(s: &str) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    if units.len() > 15 { String::from_utf16_lossy(&units[..15]) } else { s.to_owned() }
}

impl SignBlockEntity {
    pub fn new() -> Self {
        SignBlockEntity {
            base: BlockEntityBase::default(),
            messages: Default::default(),
            selected_line: -1,
            editable: true,
        }
    }
}

impl BlockEntity for SignBlockEntity {
    fn base(&self) -> &BlockEntityBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut BlockEntityBase {
        &mut self.base
    }

    fn save_id(&self) -> &'static str {
        "Sign"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    /// Reads the lines, each cut to 15 characters.
    fn load(&mut self, tag: &CompoundTag) {
        self.editable = false;
        block_entity_load(&mut self.base, tag);
        for i in 0..4 {
            self.messages[i] = cut_to_15(tag.get_string(&format!("Text{}", i + 1)));
        }
    }

    fn save(&self, tag: &mut CompoundTag) {
        block_entity_save(self.save_id(), &self.base, tag);
        tag.put_string("Text1", self.messages[0].clone());
        tag.put_string("Text2", self.messages[1].clone());
        tag.put_string("Text3", self.messages[2].clone());
        tag.put_string("Text4", self.messages[3].clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_cut_to_15_utf16_units() {
        assert_eq!(cut_to_15("0123456789abcdefgh"), "0123456789abcde");
        assert_eq!(cut_to_15("Привет, мир! Как дела?"), "Привет, мир! Ка");
        assert_eq!(cut_to_15("short"), "short");
    }
}
