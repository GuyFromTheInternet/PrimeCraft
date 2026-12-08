//! `world.entity.player.Inventory`: a player's 36 slots and 4 armour slots, and which hotbar slot is selected.
//!
//! It is a [`Container`] of 40 slots for the menus: the 36 of `items`, then the 4 of `armor`. The stack the mouse
//! carries in a menu is here too ([`set_carried`] tells the player it changed). What needs the player as well
//! (`tick`, `hurtArmor`, `dropAll`) is in [`crate::entity::player::player`].

use crate::block::Block;
use crate::entity::Entity;
use crate::entity::player::Player;
use crate::inventory::Container;
use crate::item::ItemStack;
use crate::item::armor::ArmorItem;
use pc_nbt::{CompoundTag, ListTag};

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Inventory {
    pub items: [Option<ItemStack>; 36],
    pub armor: [Option<ItemStack>; 4],
    pub selected: i32,
    pub carried: Option<ItemStack>,
    pub changed: bool,
}

impl Default for Inventory {
    fn default() -> Self {
        Self::new()
    }
}

impl Inventory {
    pub fn new() -> Self {
        Inventory {
            items: std::array::from_fn(|_| None),
            armor: Default::default(),
            selected: 0,
            carried: None,
            changed: false,
        }
    }

    /// `getSelected`: the stack in the selected hotbar slot.
    pub fn get_selected(&self) -> Option<&ItemStack> {
        if (0..9).contains(&self.selected) { self.items[self.selected as usize].as_ref() } else { None }
    }

    fn get_slot(&self, tile_id: i32) -> i32 {
        self.items.iter().position(|i| i.as_ref().is_some_and(|i| i.id == tile_id)).map_or(-1, |i| i as i32)
    }

    fn get_slot_with_remaining_space(&self, item: &ItemStack) -> i32 {
        for (i, slot) in self.items.iter().enumerate() {
            if let Some(s) = slot {
                if s.id == item.id
                    && s.is_stackable()
                    && s.count < s.get_max_stack_size()
                    && s.count < self.get_max_stack_size()
                    && (!s.is_stacked_by_data() || s.get_aux_value() == item.get_aux_value())
                {
                    return i as i32;
                }
            }
        }
        -1
    }

    fn get_free_slot(&self) -> i32 {
        self.items.iter().position(Option::is_none).map_or(-1, |i| i as i32)
    }

    /// `grabTexture`: selects the hotbar slot holding the block.
    pub fn grab_texture(&mut self, tile_id: i32) {
        let slot = self.get_slot(tile_id);
        if (0..9).contains(&slot) {
            self.selected = slot;
        }
    }

    /// `swapPaint`: the mouse wheel moves the selection.
    pub fn swap_paint(&mut self, wheel: i32) {
        let wheel = wheel.signum();
        self.selected -= wheel;
        while self.selected < 0 {
            self.selected += 9;
        }
        while self.selected >= 9 {
            self.selected -= 9;
        }
    }

    /// `addResource`: puts as much of the stack as fits in one slot; what is left over.
    fn add_resource(&mut self, item: &ItemStack) -> i32 {
        let type_ = item.id;
        let mut count = item.count;
        let mut slot = self.get_slot_with_remaining_space(item);
        if slot < 0 {
            slot = self.get_free_slot();
        }
        if slot < 0 {
            return count;
        }
        let max = self.get_max_stack_size();
        let s = self.items[slot as usize].get_or_insert_with(|| ItemStack::new(type_, 0, item.get_aux_value()));
        let mut to_add = count;
        if to_add > s.get_max_stack_size() - s.count {
            to_add = s.get_max_stack_size() - s.count;
        }
        if to_add > max - s.count {
            to_add = max - s.count;
        }
        if to_add == 0 {
            return count;
        }
        count -= to_add;
        s.count += to_add;
        s.pop_time = 5;
        count
    }

    /// `removeResource`: one of the item, if it has one.
    pub fn remove_resource(&mut self, type_: i32) -> bool {
        let slot = self.get_slot(type_);
        if slot < 0 {
            return false;
        }
        let s = self.items[slot as usize].as_mut().expect("found above");
        s.count -= 1;
        if s.count <= 0 {
            self.items[slot as usize] = None;
        }
        true
    }

    /// `add(item)`: takes what fits of the stack, leaving the rest in it. Whether it took any.
    pub fn add(&mut self, item: &mut ItemStack) -> bool {
        if item.is_damaged() {
            let free_slot = self.get_free_slot();
            if free_slot >= 0 {
                let mut copy = item.copy();
                copy.pop_time = 5;
                self.items[free_slot as usize] = Some(copy);
                item.count = 0;
                true
            } else {
                false
            }
        } else {
            let mut count;
            loop {
                count = item.count;
                item.count = self.add_resource(item);
                if !(item.count > 0 && item.count < count) {
                    break;
                }
            }
            item.count < count
        }
    }

    fn pile(&mut self, slot: i32) -> (&mut [Option<ItemStack>], usize) {
        if slot >= self.items.len() as i32 {
            (&mut self.armor, (slot - 36) as usize)
        } else {
            (&mut self.items, slot as usize)
        }
    }

    /// `removeItem(slot, count)`: up to `count` from the slot (armour from 36 on).
    pub fn remove_item(&mut self, slot: i32, count: i32) -> Option<ItemStack> {
        let (pile, slot) = self.pile(slot);
        let s = pile[slot].as_mut()?;
        if s.count <= count {
            return pile[slot].take();
        }
        let i = s.remove(count);
        if s.count == 0 {
            pile[slot] = None;
        }
        Some(i)
    }

    /// The stack in a slot, to change in place.
    pub fn get_item_mut(&mut self, slot: i32) -> Option<&mut ItemStack> {
        let (pile, slot) = self.pile(slot);
        pile[slot].as_mut()
    }

    /// `setItem(slot, item)`.
    pub fn set_item(&mut self, slot: i32, item: Option<ItemStack>) {
        let (pile, slot) = self.pile(slot);
        pile[slot] = item;
    }

    /// `getItem(slot)`.
    pub fn get_item(&self, slot: i32) -> Option<&ItemStack> {
        if slot >= self.items.len() as i32 {
            self.armor[(slot - 36) as usize].as_ref()
        } else {
            self.items[slot as usize].as_ref()
        }
    }

    /// `getDestroySpeed(tile)`: the selected item's speed on the block.
    pub fn get_destroy_speed(&self, tile: &dyn Block) -> f32 {
        let mut speed = 1.0;
        if let Some(s) = &self.items[self.selected as usize] {
            speed *= s.get_destroy_speed(tile);
        }
        speed
    }

    /// `save(listTag)`: the slots that hold something, with armour as slots 100-103.
    pub fn save(&self) -> ListTag {
        let mut tags = Vec::new();
        for (i, s) in self.items.iter().enumerate() {
            if let Some(s) = s {
                let mut tag = CompoundTag::new();
                tag.put_byte("Slot", i as i8);
                s.save(&mut tag);
                tags.push(tag);
            }
        }
        for (i, s) in self.armor.iter().enumerate() {
            if let Some(s) = s {
                let mut tag = CompoundTag::new();
                tag.put_byte("Slot", (i + 100) as i8);
                s.save(&mut tag);
                tags.push(tag);
            }
        }
        ListTag::from(tags)
    }

    /// `load(list)`: an item whose id has no item is dropped.
    pub fn load(&mut self, list: &ListTag) {
        self.items = std::array::from_fn(|_| None);
        self.armor = Default::default();
        for tag in list.compounds() {
            let slot = (tag.get_byte("Slot") as i32) & 255;
            let item = ItemStack::from_tag(tag);
            if item.get_item().is_some() {
                if (0..36).contains(&slot) {
                    self.items[slot as usize] = Some(item.clone());
                }
                if (100..104).contains(&slot) {
                    self.armor[(slot - 100) as usize] = Some(item);
                }
            }
        }
    }

    /// `getMaxStackSize`.
    pub fn get_max_stack_size(&self) -> i32 {
        64
    }

    /// `getAttackDamage(entity)`: the selected item's damage, or 1 by hand.
    pub fn get_attack_damage(&self, entity: Option<&dyn Entity>) -> i32 {
        match self.get_item(self.selected) {
            Some(item) => item.get_attack_damage(entity),
            None => 1,
        }
    }

    /// `canDestroy(tile)`: anything harvests it, or the selected item does.
    pub fn can_destroy(&self, tile: &dyn Block) -> bool {
        if tile.material().is_always_destroyable() {
            return true;
        }
        self.get_item(self.selected).is_some_and(|item| item.can_destroy_special(tile))
    }

    /// `getArmor(layer)`.
    pub fn get_armor(&self, layer: usize) -> Option<&ItemStack> {
        self.armor[layer].as_ref()
    }

    /// `getArmorValue`: the armour's defence, scaled by how worn it is.
    pub fn get_armor_value(&self) -> i32 {
        let mut defense = 0;
        let mut left = 0;
        let mut max = 0;
        for a in self.armor.iter().flatten() {
            if let Some(armor) = a.get_item().and_then(|i| i.downcast_ref::<ArmorItem>()) {
                let item_max = a.get_max_damage();
                let damage = a.get_damage_value();
                let item_left = item_max - damage;
                left += item_left;
                max += item_max;
                defense += armor.defense;
            }
        }
        if max == 0 { 0 } else { (defense - 1) * left / max + 1 }
    }

    /// `setChanged`.
    pub fn set_changed(&mut self) {
        self.changed = true;
    }

    /// `contains(item)`.
    pub fn contains(&self, b: &ItemStack) -> bool {
        self.armor.iter().chain(self.items.iter()).flatten().any(|i| i.matches_this(b))
    }
}

/// `Inventory`'s `Container` side, through the methods above.
impl Container for Inventory {
    /// `getContainerSize`: the 36 slots and the 4 of armour.
    fn get_container_size(&self) -> i32 {
        self.items.len() as i32 + 4
    }

    fn get_item(&self, slot: i32) -> Option<&ItemStack> {
        Inventory::get_item(self, slot)
    }

    fn get_item_mut(&mut self, slot: i32) -> Option<&mut ItemStack> {
        Inventory::get_item_mut(self, slot)
    }

    fn remove_item(&mut self, slot: i32, count: i32) -> Option<ItemStack> {
        Inventory::remove_item(self, slot, count)
    }

    fn set_item(&mut self, slot: i32, item: Option<ItemStack>) {
        Inventory::set_item(self, slot, item)
    }

    /// `getName`.
    fn get_name(&self) -> &str {
        "Inventory"
    }

    fn get_max_stack_size(&self) -> i32 {
        Inventory::get_max_stack_size(self)
    }

    fn set_changed(&mut self) {
        Inventory::set_changed(self)
    }

    /// `stillValid(player)`: Java's inventory knew its player and checked that it was not gone and that the player
    /// asking was within 8 blocks of it. Here it does not know its player, so `player` is taken to be its own. No
    /// b1.7.3 menu asks.
    fn still_valid(&self, level: &crate::level::Level, player: &dyn Entity) -> bool {
        let _ = level;
        !player.base().removed
    }
}

/// `Inventory.setCarried(carried)`: the stack the mouse carries, and the player told of it (`carriedChanged`).
pub fn set_carried(p: &mut dyn Player, carried: Option<ItemStack>) {
    p.player_mut().inventory.carried = carried;
    let carried = p.player().inventory.carried.clone();
    p.carried_changed(carried.as_ref());
}
