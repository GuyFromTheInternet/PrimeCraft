//! `stats.Achievement` and `stats.DescriptionFormatter`: a goal on the achievement map, and how one description is
//! filled in (Java: `net.minecraft.stats.Achievement`, `DescriptionFormatter`).
//!
//! An achievement is a [`Stat`](super::Stat) of kind [`StatKind::Achievement`](super::StatKind::Achievement), with
//! this in it. Its name is the stat's; its id is 5242880 plus its number.

use super::stat::Translator;
use crate::item::ItemStack;

/// The key of the popup's title when one is unlocked: "Achievement get!" (`AchievementPopup.popup`).
pub const GET_KEY: &str = "achievement.get";
/// The map's line under an achievement already unlocked: "Taken!".
pub const TAKEN_KEY: &str = "achievement.taken";
/// The map's line under one whose parent is not unlocked: "Requires '%1$s'", with the parent's name.
pub const REQUIRES_KEY: &str = "achievement.requires";

/// What fills in a description (Java: a `DescriptionFormatter`). The game gave one achievement a formatter at start:
/// "Taking Inventory" names the inventory key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DescriptionFormatter {
    /// `String.format(description, Keyboard.getKeyName(options.keyInventory.key))`, set by `Minecraft`'s
    /// constructor.
    InventoryKey,
}

/// An achievement's place on the map and what it needs.
#[derive(Clone, Debug)]
pub struct Achievement {
    /// Its column and row on the map, 24 pixels apart.
    pub x: i32,
    pub y: i32,
    /// The stat id of the achievement it needs first, if any.
    pub parent: Option<i32>,
    /// `"achievement." + name + ".desc"`.
    pub description_key: &'static str,
    pub description_formatter: Option<DescriptionFormatter>,
    /// What the map and the popup draw for it.
    pub icon: ItemStack,
    /// `otherFrame`: the gold frame of the harder ones.
    pub other_frame: bool,
}

impl Achievement {
    /// `getDescription()`. `inventory_key` is the inventory key's name (`Keyboard.getKeyName`), for the one
    /// description that names it.
    pub fn get_description(&self, tr: &dyn Translator, inventory_key: &str) -> String {
        match self.description_formatter {
            // String.format(I18n.get(key), name) is I18n.get(key, name).
            Some(DescriptionFormatter::InventoryKey) => tr.get_with(self.description_key, &[inventory_key]),
            None => tr.get(self.description_key),
        }
    }

    /// `hasOtherFrame()`.
    pub fn has_other_frame(&self) -> bool {
        self.other_frame
    }
}
