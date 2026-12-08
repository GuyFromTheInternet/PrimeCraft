//! `world.item.ItemInstance`: a stack of items, with its count, kind and aux value (damage or data).
//!
//! Java passed stacks around by reference and changed them in place; here a stack is an owned value. Where Java kept
//! one object in two places and changed it through one of them, the port keeps it in one place and changes it there.
//! It is deliberately not `Copy`, so a copy is always visible (`copy`, `clone`). Java's nullable stack is
//! `Option<ItemStack>`.

use super::{Item, items};
use crate::block::{Block, Icon};
use crate::entity::Entity;
use crate::level::Level;
use crate::stats::{PlayerStat, award};
use pc_nbt::CompoundTag;
use std::fmt;

/// A stack of items. See the module docs.
#[derive(Clone, Debug)]
pub struct ItemStack {
    pub count: i32,
    /// Ticks left of the bounce a stack makes when picked up.
    pub pop_time: i32,
    pub id: i32,
    aux_value: i32,
}

impl ItemStack {
    /// `new ItemInstance(id, count, damage)`.
    pub const fn new(id: i32, count: i32, aux_value: i32) -> Self {
        ItemStack { count, pop_time: 0, id, aux_value }
    }

    /// `new ItemInstance(Tile, count, auxValue)`.
    pub fn of_block(block: &dyn Block, count: i32, aux_value: i32) -> Self {
        Self::new(block.id(), count, aux_value)
    }

    /// `new ItemInstance(Item, count, auxValue)`.
    pub fn of_item(item: &dyn Item, count: i32, aux_value: i32) -> Self {
        Self::new(item.id(), count, aux_value)
    }

    /// `new ItemInstance(CompoundTag)`.
    pub fn from_tag(tag: &CompoundTag) -> Self {
        let mut stack = Self::new(0, 0, 0);
        stack.load(tag);
        stack
    }

    /// Takes `count` items off this stack into a new one. Like Java, it does not check that there are that many.
    pub fn remove(&mut self, count: i32) -> ItemStack {
        self.count -= count;
        ItemStack::new(self.id, count, self.aux_value)
    }

    /// `getItem()`: `None` where Java's `Item.items[id]` was null.
    pub fn get_item(&self) -> Option<&'static dyn Item> {
        items().get(self.id)
    }

    fn item(&self) -> &'static dyn Item {
        match self.get_item() {
            Some(item) => item,
            None => panic!("no item with id {}", self.id),
        }
    }

    pub fn get_icon(&self) -> Icon {
        self.item().get_icon(self.aux_value)
    }

    /// `useOn`: the item's, counted as a use (`Stats.itemUsed`) when it did something.
    pub fn use_on(&mut self, player: &mut dyn Entity, level: &mut Level, x: i32, y: i32, z: i32, face: i32) -> bool {
        let result = self.item().use_on(self, player, level, x, y, z, face);
        if result {
            award(player, PlayerStat::ItemUsed(self.id), 1);
        }
        result
    }

    pub fn get_destroy_speed(&self, block: &dyn Block) -> f32 {
        self.item().get_destroy_speed(self, block)
    }

    /// `use`: the stack that takes this one's place.
    pub fn use_(self, level: &mut Level, player: &mut dyn Entity) -> ItemStack {
        let item = self.item();
        item.use_(self, level, player)
    }

    /// Writes `id`, `Count` and `Damage`, narrowed to short, byte and short as Java cast them.
    pub fn save<'t>(&self, tag: &'t mut CompoundTag) -> &'t mut CompoundTag {
        tag.put_short("id", self.id as i16);
        tag.put_byte("Count", self.count as i8);
        tag.put_short("Damage", self.aux_value as i16);
        tag
    }

    pub fn load(&mut self, tag: &CompoundTag) {
        self.id = tag.get_short("id") as i32;
        self.count = tag.get_byte("Count") as i32;
        self.aux_value = tag.get_short("Damage") as i32;
    }

    pub fn get_max_stack_size(&self) -> i32 {
        self.item().get_max_stack_size()
    }

    pub fn is_stackable(&self) -> bool {
        self.get_max_stack_size() > 1 && (!self.is_damageable_item() || !self.is_damaged())
    }

    pub fn is_damageable_item(&self) -> bool {
        self.item().get_max_damage() > 0
    }

    pub fn is_stacked_by_data(&self) -> bool {
        self.item().is_stacked_by_data()
    }

    pub fn is_damaged(&self) -> bool {
        self.is_damageable_item() && self.aux_value > 0
    }

    pub fn get_damage_value(&self) -> i32 {
        self.aux_value
    }

    pub fn get_aux_value(&self) -> i32 {
        self.aux_value
    }

    pub fn set_aux_value(&mut self, value: i32) {
        self.aux_value = value;
    }

    pub fn get_max_damage(&self) -> i32 {
        self.item().get_max_damage()
    }

    /// Wears the item by `i`. Past its limit it breaks: a player wearing it counts it (`Stats.itemBroken`), the stack
    /// has one fewer, never below 0, and the damage starts over.
    pub fn hurt(&mut self, i: i32, entity: Option<&mut dyn Entity>) {
        if self.is_damageable_item() {
            self.aux_value += i;
            if self.aux_value > self.get_max_damage() {
                if let Some(entity) = entity {
                    award(entity, PlayerStat::ItemBroken(self.id), 1);
                }
                self.count -= 1;
                if self.count < 0 {
                    self.count = 0;
                }
                self.aux_value = 0;
            }
        }
    }

    /// `hurtEnemy`: the item's, counted as a use (`Stats.itemUsed`) when it did something.
    pub fn hurt_enemy(&mut self, mob: &mut dyn Entity, player: &mut dyn Entity) {
        let item = self.item();
        if item.hurt_enemy(self, mob, player) {
            award(player, PlayerStat::ItemUsed(self.id), 1);
        }
    }

    /// `mineBlock`: the item's, counted as a use (`Stats.itemUsed`) when it did something.
    pub fn mine_block(&mut self, tile: i32, x: i32, y: i32, z: i32, player: &mut dyn Entity) {
        let item = self.item();
        if item.mine_block(self, tile, x, y, z, player) {
            award(player, PlayerStat::ItemUsed(self.id), 1);
        }
    }

    pub fn get_attack_damage(&self, entity: Option<&dyn Entity>) -> i32 {
        self.item().get_attack_damage(entity)
    }

    pub fn can_destroy_special(&self, block: &dyn Block) -> bool {
        self.item().can_destroy_special(block)
    }

    pub fn interact_enemy(&mut self, mob: &mut dyn Entity) {
        let item = self.item();
        item.interact_enemy(self, mob);
    }

    /// A new stack of the same kind and count (without the pop time).
    pub fn copy(&self) -> ItemStack {
        ItemStack::new(self.id, self.count, self.aux_value)
    }

    /// `ItemInstance.matches(a, b)`: both empty, or the same count, kind and aux value.
    pub fn matches(a: Option<&ItemStack>, b: Option<&ItemStack>) -> bool {
        match (a, b) {
            (None, None) => true,
            (Some(a), Some(b)) => a.matches_stack(b),
            _ => false,
        }
    }

    /// The private `matches(ItemInstance)`.
    fn matches_stack(&self, b: &ItemStack) -> bool {
        self.count == b.count && self.id == b.id && self.aux_value == b.aux_value
    }

    /// The same kind and aux value, whatever the count.
    pub fn same_item(&self, b: &ItemStack) -> bool {
        self.id == b.id && self.aux_value == b.aux_value
    }

    pub fn get_description_id(&self) -> Option<String> {
        self.item().get_description_id_for(self)
    }

    /// `ItemInstance.clone(item)`: a copy, or nothing for nothing.
    pub fn clone_of(item: Option<&ItemStack>) -> Option<ItemStack> {
        item.map(ItemStack::copy)
    }

    /// Counts down the pop time and lets the item tick.
    pub fn tick_in_inventory(&mut self, level: &mut Level, entity: &mut dyn Entity, slot: i32, selected: bool) {
        if self.pop_time > 0 {
            self.pop_time -= 1;
        }
        let item = self.item();
        item.tick_in_inventory(self, level, entity, slot, selected);
    }

    /// `crafted`: counted by the stack's count (`Stats.itemCrafted`), then the item's own.
    pub fn crafted(&mut self, level: &mut Level, player: &mut dyn Entity) {
        award(player, PlayerStat::ItemCrafted(self.id), self.count);
        let item = self.item();
        item.crafted(self, level, player);
    }

    pub fn matches_this(&self, b: &ItemStack) -> bool {
        self.id == b.id && self.count == b.count && self.aux_value == b.aux_value
    }
}

/// `toString()`: `"<count>x<description id>@<aux>"`, with Java's `null` for an item without a description.
impl fmt::Display for ItemStack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let description = self.item().get_description_id();
        write!(f, "{}x{}@{}", self.count, description.as_deref().unwrap_or("null"), self.aux_value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::item as ids;
    use pc_nbt::CompoundTag;

    #[test]
    fn nbt_round_trip_narrows_like_java() {
        let stack = ItemStack::new(ids::SHOVEL_IRON, 300, 70000);
        let mut tag = CompoundTag::new();
        stack.save(&mut tag);
        let back = ItemStack::from_tag(&tag);
        assert_eq!(back.id, ids::SHOVEL_IRON);
        assert_eq!(back.count, 300i32 as i8 as i32);
        assert_eq!(back.get_aux_value(), 70000i32 as i16 as i32);
    }

    #[test]
    fn hurt_breaks_past_the_limit() {
        let mut stack = ItemStack::new(ids::SHOVEL_WOOD, 1, 58);
        stack.hurt(1, None);
        assert_eq!((stack.count, stack.get_aux_value()), (1, 59));
        stack.hurt(1, None);
        assert_eq!((stack.count, stack.get_aux_value()), (0, 0));
        stack.hurt(100, None);
        assert_eq!((stack.count, stack.get_aux_value()), (0, 0));
    }

    #[test]
    fn display_is_java_to_string() {
        assert_eq!(ItemStack::new(ids::APPLE, 3, 0).to_string(), "3xitem.apple@0");
        assert_eq!(ItemStack::new(crate::ids::block::ROCK, 1, 0).to_string(), "1xtile.stone@0");
        assert_eq!(ItemStack::new(crate::ids::block::PISTON_ARM, 1, 0).to_string(), "1xnull@0");
    }

    #[test]
    fn matching() {
        let a = ItemStack::new(ids::APPLE, 3, 0);
        let b = ItemStack::new(ids::APPLE, 2, 0);
        assert!(ItemStack::matches(None, None));
        assert!(!ItemStack::matches(Some(&a), None));
        assert!(!ItemStack::matches(Some(&a), Some(&b)));
        assert!(a.same_item(&b));
        let mut c = a.copy();
        let d = c.remove(2);
        assert_eq!((c.count, d.count), (1, 2));
    }
}
