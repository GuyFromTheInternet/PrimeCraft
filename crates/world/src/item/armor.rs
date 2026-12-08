//! `world.item.ArmorItem`: helmets, chestplates, leggings and boots. The inventory menu's armour slots take them
//! (`crate::inventory::SlotKind::Armor`), and the player wears them (`Inventory.getArmorValue`).

use super::{Item, ItemProps, item_props};

/// How much each slot protects: helmet, chestplate, leggings, boots.
pub const DEFENSE_PER_SLOT: [i32; 4] = [3, 8, 6, 3];
/// Each slot's durability before the tier's shift.
pub const HEALTH_PER_SLOT: [i32; 4] = [11, 16, 15, 13];

pub struct ArmorItem {
    props: ItemProps,
    /// 0 leather, 1 chain and gold, 2 iron, 3 diamond: the durability shift.
    pub tier: i32,
    /// 0 helmet, 1 chestplate, 2 leggings, 3 boots.
    pub slot: i32,
    pub defense: i32,
    /// Which armour model texture it is drawn with when worn.
    pub render_index: i32,
}

impl ArmorItem {
    /// The durability is `health * 3 << tier`: the multiplication binds first, as in Java.
    pub fn new(n: i32, tier: i32, render_index: i32, slot: i32) -> Self {
        let props =
            ItemProps::new(n).set_max_damage((HEALTH_PER_SLOT[slot as usize] * 3) << tier).set_max_stack_size(1);
        ArmorItem { props, tier, slot, defense: DEFENSE_PER_SLOT[slot as usize], render_index }
    }
}

impl Item for ArmorItem {
    item_props!();
}
