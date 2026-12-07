//! `world.inventory.AbstractContainerMenu`: the slots a screen shows, what clicking them does, and how the server
//! keeps a client's copy in step.
//!
//! Java's menu classes are [`MenuKind`]s here, each with its own module ([`InventoryMenu`], [`CraftingMenu`],
//! [`ContainerMenu`], [`FurnaceMenu`], [`TrapMenu`]); this type holds what they share and dispatches what they
//! override.
//!
//! A menu does not hold its player. The player keeps its menus (`inventoryMenu`, `containerMenu`) and takes one out to
//! act on it, so every method that touches a slot takes the player and the level. A slot names its container
//! ([`SlotContainer`]): the player's inventory, the menu's crafting grid or result, or the menu's other container, a
//! [`ContainerRef`] resolved against the level.
//!
//! Java's crafting grid called `menu.slotsChanged` from `setItem` and `removeItem`. Here every slot write that reaches
//! the grid looks the result up again before it returns, so the result is never stale where Java's was not.
//!
//! The server's half (`addSlotListener`, `getItems`, `getSlotFor`, `isSynched`, `setSynched`) and the client's
//! (`setItem`, `setAll`, `setData`, `backup` and the rest) are both here.

use super::container::{Container, ContainerRef};
use super::container_listener::ContainerListener;
use super::container_menu::ContainerMenu;
use super::crafting_container::CraftingContainer;
use super::crafting_menu::CraftingMenu;
use super::furnace_menu::FurnaceMenu;
use super::inventory_menu::InventoryMenu;
use super::result_container::ResultContainer;
use super::slot::{Slot, SlotContainer, SlotKind};
use super::trap_menu::TrapMenu;
use super::{furnace_result_slot, result_slot};
use crate::entity::player::Player;
use crate::entity::player::inventory::set_carried;
use crate::entity::player::player::player_drop;
use crate::item::ItemStack;
use crate::item::crafting::Recipes;
use crate::level::Level;
use pc_core::EntityId;
use std::collections::HashSet;
use std::fmt;

/// Which menu it is, with the fields of its Java class.
#[derive(Debug)]
pub enum MenuKind {
    Inventory(InventoryMenu),
    Crafting(CraftingMenu),
    Container(ContainerMenu),
    Furnace(FurnaceMenu),
    Trap(TrapMenu),
}

impl MenuKind {
    fn craft(&self) -> Option<&CraftingContainer> {
        match self {
            MenuKind::Inventory(m) => Some(&m.craft_slots),
            MenuKind::Crafting(m) => Some(&m.craft_slots),
            _ => None,
        }
    }

    fn craft_mut(&mut self) -> Option<&mut CraftingContainer> {
        match self {
            MenuKind::Inventory(m) => Some(&mut m.craft_slots),
            MenuKind::Crafting(m) => Some(&mut m.craft_slots),
            _ => None,
        }
    }

    fn result(&self) -> Option<&ResultContainer> {
        match self {
            MenuKind::Inventory(m) => Some(&m.result_slots),
            MenuKind::Crafting(m) => Some(&m.result_slots),
            _ => None,
        }
    }

    fn result_mut(&mut self) -> Option<&mut ResultContainer> {
        match self {
            MenuKind::Inventory(m) => Some(&mut m.result_slots),
            MenuKind::Crafting(m) => Some(&mut m.result_slots),
            _ => None,
        }
    }

    /// The menu's container that is neither the inventory nor a crafting grid.
    pub fn container(&self) -> Option<&ContainerRef> {
        match self {
            MenuKind::Container(m) => Some(&m.container),
            MenuKind::Furnace(m) => Some(&m.furnace),
            MenuKind::Trap(m) => Some(&m.trap),
            _ => None,
        }
    }

    /// [`MenuKind::container`], to change.
    pub fn container_mut(&mut self) -> Option<&mut ContainerRef> {
        match self {
            MenuKind::Container(m) => Some(&mut m.container),
            MenuKind::Furnace(m) => Some(&mut m.furnace),
            MenuKind::Trap(m) => Some(&mut m.trap),
            _ => None,
        }
    }
}

/// Where a stack that was just taken is, for `Slot.onTake(carried)`: Java passed the object.
pub(crate) enum Taken<'s> {
    /// The player's carried stack.
    Carried,
    /// The stack still in this slot (a shift-click that moved part of it).
    InSlot(i32),
    /// A stack in no container any more (a shift-click that moved all of it).
    Detached(&'s mut ItemStack),
}

/// What a shift-click on a slot does: Java's `shiftClicked` overrides.
enum ShiftMove {
    /// `AbstractContainerMenu.shiftClicked`: nothing moves, and the slot's stack is returned.
    None,
    /// Moves the stack into slots `start..end`. `takes`: the slot is told it was taken from, and a move of nothing
    /// returns nothing (every menu but the chest's).
    Move { start: i32, end: i32, backwards: bool, takes: bool },
}

/// See the module docs.
pub struct AbstractContainerMenu {
    /// `lastSlots`: what the listeners were last told each slot held.
    pub last_slots: Vec<Option<ItemStack>>,
    pub slots: Vec<Slot>,
    /// `containerId`: 0 for the inventory menu; the server numbers the others it opens.
    pub container_id: i32,
    change_uid: i16,
    /// `containerListeners` (the server's players watching it).
    pub container_listeners: Vec<Box<dyn ContainerListener>>,
    un_synched_players: HashSet<EntityId>,
    pub kind: MenuKind,
}

impl fmt::Debug for AbstractContainerMenu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AbstractContainerMenu")
            .field("container_id", &self.container_id)
            .field("slots", &self.slots.len())
            .field("listeners", &self.container_listeners.len())
            .field("kind", &self.kind)
            .finish()
    }
}

impl AbstractContainerMenu {
    /// A menu with no slots yet; each kind's constructor adds them.
    pub(crate) fn new(kind: MenuKind) -> Self {
        AbstractContainerMenu {
            last_slots: Vec::new(),
            slots: Vec::new(),
            container_id: 0,
            change_uid: 0,
            container_listeners: Vec::new(),
            un_synched_players: HashSet::new(),
            kind,
        }
    }

    /// `addSlot(slot)`.
    pub(crate) fn add_slot(&mut self, mut slot: Slot) {
        slot.index = self.slots.len() as i32;
        self.slots.push(slot);
        self.last_slots.push(None);
    }

    /// `addSlotListener(listener)` (the server's): tells it every slot, then what changed. Java threw when the same
    /// listener was added twice; a boxed listener cannot be compared, so that is the caller's to avoid.
    pub fn add_slot_listener(&mut self, mut listener: Box<dyn ContainerListener>, p: &dyn Player, level: &Level) {
        let items = self.get_items(p, level);
        listener.refresh_container(self, &items);
        self.container_listeners.push(listener);
        self.broadcast_changes(p, level);
        if let MenuKind::Furnace(_) = self.kind {
            let data: [i32; 3] = std::array::from_fn(|id| self.container_data(level, id as i32));
            let mut listeners = std::mem::take(&mut self.container_listeners);
            if let Some(listener) = listeners.last_mut() {
                for (id, value) in data.into_iter().enumerate() {
                    listener.set_container_data(self, id as i32, value);
                }
            }
            self.container_listeners = listeners;
        }
    }

    /// `getItems()` (the server's): every slot's stack.
    pub fn get_items(&self, p: &dyn Player, level: &Level) -> Vec<Option<ItemStack>> {
        (0..self.slots.len() as i32).map(|i| self.slot_get(i, p, level).cloned()).collect()
    }

    /// `broadcastChanges()`: tells the listeners of each slot that changed since they were last told, and (the
    /// furnace's menu) of its progress.
    pub fn broadcast_changes(&mut self, p: &dyn Player, level: &Level) {
        let mut listeners = std::mem::take(&mut self.container_listeners);
        for slot_index in 0..self.slots.len() {
            let current = self.slot_get(slot_index as i32, p, level).cloned();
            if !ItemStack::matches(self.last_slots[slot_index].as_ref(), current.as_ref()) {
                let expected = current.as_ref().map(ItemStack::copy);
                self.last_slots[slot_index] = expected.clone();
                for listener in &mut listeners {
                    listener.slot_changed(self, slot_index as i32, expected.as_ref());
                }
            }
        }
        if let MenuKind::Furnace(_) = self.kind {
            let data: [i32; 3] = std::array::from_fn(|id| self.container_data(level, id as i32));
            let MenuKind::Furnace(m) = &self.kind else { unreachable!() };
            let last = [m.tc, m.lt, m.ld];
            for listener in &mut listeners {
                for id in 0..3 {
                    if last[id] != data[id] {
                        listener.set_container_data(self, id as i32, data[id]);
                    }
                }
            }
            if let MenuKind::Furnace(m) = &mut self.kind {
                [m.tc, m.lt, m.ld] = data;
            }
        }
        self.container_listeners = listeners;
    }

    fn container_data(&self, level: &Level, id: i32) -> i32 {
        self.kind.container().map_or(0, |c| c.get_data(level, id))
    }

    /// `getSlotFor(container, index)` (the server's): the slot showing that slot of that container.
    pub fn get_slot_for(&self, container: SlotContainer, index: i32) -> Option<&Slot> {
        self.slots.iter().find(|s| s.is_at(container, index))
    }

    /// `getSlot(index)`.
    pub fn get_slot(&self, index: i32) -> Option<&Slot> {
        usize::try_from(index).ok().and_then(|i| self.slots.get(i))
    }

    fn shift_move(&self, slot_index: i32) -> ShiftMove {
        let (start, end, backwards) = match &self.kind {
            MenuKind::Inventory(_) => InventoryMenu::shift_range(slot_index),
            MenuKind::Crafting(_) => CraftingMenu::shift_range(slot_index),
            MenuKind::Furnace(_) => FurnaceMenu::shift_range(slot_index),
            MenuKind::Container(m) => {
                let (start, end, backwards) = m.shift_range(slot_index, self.slots.len() as i32);
                return ShiftMove::Move { start, end, backwards, takes: false };
            }
            MenuKind::Trap(_) => return ShiftMove::None,
        };
        ShiftMove::Move { start, end, backwards, takes: true }
    }

    /// `shiftClicked(slotIndex)`: moves the slot's stack to the other part of the menu. A copy of what the slot held,
    /// or nothing when nothing moved.
    ///
    /// When it all moved, Java told the slot it was taken from with the emptied stack (count 0), which no container
    /// holds any more. A crafted map's `crafted` then numbers that dead stack and makes its data, while the copy that
    /// reached the inventory keeps number 0; and taking from the crafting result looks the result up again, so what
    /// stayed in the result slot after a partial move is replaced. Both are b1.7.3's, kept.
    pub fn shift_clicked(&mut self, slot_index: i32, p: &mut dyn Player, level: &mut Level) -> Option<ItemStack> {
        let item = self.slot_get(slot_index, p, level)?.clone();
        let ShiftMove::Move { start, end, backwards, takes } = self.shift_move(slot_index) else {
            return Some(item);
        };
        let copy = item.copy();
        let mut item = item;
        self.move_item_to(&mut item, start, end, backwards, p, level);
        if item.count == 0 {
            self.slot_set(slot_index, None, p, level);
        } else {
            if let Some(stack) = self.slot_get_mut(slot_index, p, level) {
                stack.count = item.count;
            }
            self.slot_set_changed(slot_index, p, level);
        }
        if takes {
            if item.count == copy.count {
                return None;
            }
            let taken = if item.count == 0 { Taken::Detached(&mut item) } else { Taken::InSlot(slot_index) };
            self.slot_on_take(slot_index, taken, p, level);
        }
        Some(copy)
    }

    /// `clicked(slotIndex, buttonNum, shiftDown, player)`: a click on a slot (or with `-999` outside the window) with
    /// the left (0) or right (1) button. A copy of what the slot held before, if anything.
    ///
    /// Java threw on a slot number the menu does not have; here such a click does nothing.
    pub fn clicked(
        &mut self,
        slot_index: i32,
        button_num: i32,
        shift_down: bool,
        p: &mut dyn Player,
        level: &mut Level,
    ) -> Option<ItemStack> {
        let mut copy = None;
        if button_num != 0 && button_num != 1 {
            return copy;
        }
        if slot_index == -999 {
            if p.player().inventory.carried.is_some() {
                if button_num == 0 {
                    let carried = p.player_mut().inventory.carried.take();
                    player_drop(p, level, carried, false);
                    set_carried(p, None);
                }
                if button_num == 1 {
                    let one = p.player_mut().inventory.carried.as_mut().map(|c| c.remove(1));
                    player_drop(p, level, one, false);
                    if p.player().inventory.carried.as_ref().is_some_and(|c| c.count == 0) {
                        set_carried(p, None);
                    }
                }
            }
        } else if shift_down {
            if let Some(item) = self.shift_clicked(slot_index, p, level) {
                let count = item.count;
                copy = Some(item.copy());
                if let Some(new_count) = self.slot_get(slot_index, p, level).map(|s| s.count) {
                    if new_count < count {
                        self.clicked(slot_index, button_num, shift_down, p, level);
                    }
                }
            }
        } else if self.get_slot(slot_index).is_some() {
            self.slot_set_changed(slot_index, p, level);
            let item = self.slot_get(slot_index, p, level).cloned();
            let carried = p.player().inventory.carried.clone();
            if let Some(item) = &item {
                copy = Some(item.copy());
            }

            match (item, carried) {
                (None, Some(carried)) => {
                    if self.slot_may_place(slot_index, &carried) {
                        let mut count = if button_num == 0 { carried.count } else { 1 };
                        let max = self.slot_max_stack_size(slot_index, p, level);
                        if count > max {
                            count = max;
                        }
                        let put = carried_mut(p).remove(count);
                        self.slot_set(slot_index, Some(put), p, level);
                        if carried_mut(p).count == 0 {
                            set_carried(p, None);
                        }
                    }
                }
                (None, None) => {}
                (Some(item), None) => {
                    let taken = if button_num == 0 { item.count } else { (item.count + 1) / 2 };
                    let remove = self.slot_remove(slot_index, taken, p, level);
                    set_carried(p, remove);
                    // Java's `item` is the slot's stack: still in the slot after a split, or now the carried stack when
                    // the slot gave it all.
                    let item_count = match self.slot_get(slot_index, p, level) {
                        Some(left) => left.count,
                        None => p.player().inventory.carried.as_ref().map_or(0, |c| c.count),
                    };
                    if item_count == 0 {
                        self.slot_set(slot_index, None, p, level);
                    }
                    self.slot_on_take(slot_index, Taken::Carried, p, level);
                }
                (Some(item), Some(carried)) => {
                    if self.slot_may_place(slot_index, &carried) {
                        if item.id != carried.id
                            || item.is_stacked_by_data() && item.get_aux_value() != carried.get_aux_value()
                        {
                            if carried.count <= self.slot_max_stack_size(slot_index, p, level) {
                                let tmp = self.slot_get(slot_index, p, level).cloned();
                                let carried = p.player_mut().inventory.carried.take();
                                self.slot_set(slot_index, carried, p, level);
                                set_carried(p, tmp);
                            }
                        } else {
                            let mut count = if button_num == 0 { carried.count } else { 1 };
                            let max = self.slot_max_stack_size(slot_index, p, level);
                            if count > max - item.count {
                                count = max - item.count;
                            }
                            if count > carried.get_max_stack_size() - item.count {
                                count = carried.get_max_stack_size() - item.count;
                            }
                            carried_mut(p).remove(count);
                            if carried_mut(p).count == 0 {
                                set_carried(p, None);
                            }
                            if let Some(item) = self.slot_get_mut(slot_index, p, level) {
                                item.count += count;
                            }
                        }
                    } else if item.id == carried.id
                        && carried.get_max_stack_size() > 1
                        && (!item.is_stacked_by_data() || item.get_aux_value() == carried.get_aux_value())
                    {
                        let count = item.count;
                        if count > 0 && count + carried.count <= carried.get_max_stack_size() {
                            carried_mut(p).count += count;
                            let mut left = 0;
                            if let Some(item) = self.slot_get_mut(slot_index, p, level) {
                                item.remove(count);
                                left = item.count;
                            }
                            if left == 0 {
                                self.slot_set(slot_index, None, p, level);
                            }
                            self.slot_on_take(slot_index, Taken::Carried, p, level);
                        }
                    }
                }
            }
        }
        copy
    }

    /// `removed(player)`: the menu closed. The carried stack is thrown out, and so is what is on a crafting grid.
    pub fn removed(&mut self, p: &mut dyn Player, level: &mut Level) {
        if p.player().inventory.carried.is_some() {
            let carried = p.player_mut().inventory.carried.take();
            player_drop(p, level, carried, false);
            set_carried(p, None);
        }
        match &self.kind {
            MenuKind::Inventory(_) => InventoryMenu::removed(self, p, level),
            MenuKind::Crafting(_) => CraftingMenu::removed(self, p, level),
            _ => {}
        }
    }

    /// `slotsChanged(container)`: the crafting grid changed, so the result is looked up again. Only a grid calls it,
    /// so the base class's body (`broadcastChanges`) is never reached.
    pub fn slots_changed(&mut self) {
        if let (Some(craft), Some(_)) = (self.kind.craft(), self.kind.result()) {
            let result = Recipes::get_instance().get_item_for(craft);
            if let Some(result_slots) = self.kind.result_mut() {
                result_slots.set_item(0, result);
            }
        }
    }

    /// Looks the result up again if a write reached the crafting grid.
    pub(crate) fn craft_changed(&mut self) {
        if let Some(craft) = self.kind.craft_mut() {
            if craft.slots_changed {
                craft.slots_changed = false;
                self.slots_changed();
            }
        }
    }

    /// `setItem(index, item)` (the client's): the server says what a slot holds.
    pub fn set_item(&mut self, index: i32, item: Option<ItemStack>, p: &mut dyn Player, level: &mut Level) {
        self.slot_set(index, item, p, level);
    }

    /// `setAll(items)` (the client's).
    pub fn set_all(&mut self, items: &[Option<ItemStack>], p: &mut dyn Player, level: &mut Level) {
        for (index, item) in items.iter().enumerate() {
            self.slot_set(index as i32, item.clone(), p, level);
        }
    }

    /// `setData(id, value)` (the client's): the furnace menu's progress.
    pub fn set_data(&mut self, id: i32, value: i32, level: &mut Level) {
        if let MenuKind::Furnace(m) = &mut self.kind {
            m.furnace.set_data(level, id, value);
        }
    }

    /// `backup(inventory)` (the client's): numbers a click it sends.
    pub fn backup(&mut self) -> i16 {
        self.change_uid = self.change_uid.wrapping_add(1);
        self.change_uid
    }

    /// `deleteBackup(changeUid)`: does nothing in b1.7.3.
    pub fn delete_backup(&mut self, change_uid: i16) {
        let _ = change_uid;
    }

    /// `rollbackToBackup(changeUid)`: does nothing in b1.7.3.
    pub fn rollback_to_backup(&mut self, change_uid: i16) {
        let _ = change_uid;
    }

    /// `isSynched(player)` (the server's).
    pub fn is_synched(&self, player: EntityId) -> bool {
        !self.un_synched_players.contains(&player)
    }

    /// `setSynched(player, synched)` (the server's).
    pub fn set_synched(&mut self, player: EntityId, synched: bool) {
        if synched {
            self.un_synched_players.remove(&player);
        } else {
            self.un_synched_players.insert(player);
        }
    }

    /// `stillValid(player)`: whether it may stay open.
    pub fn still_valid(&self, p: &dyn Player, level: &Level) -> bool {
        match &self.kind {
            MenuKind::Inventory(_) => true,
            MenuKind::Crafting(m) => m.still_valid(p, level),
            MenuKind::Container(m) => m.container.still_valid(level, p.as_entity()),
            MenuKind::Furnace(m) => m.furnace.still_valid(level, p.as_entity()),
            MenuKind::Trap(m) => m.trap.still_valid(level, p.as_entity()),
        }
    }

    /// `moveItemTo(source, startSlot, endSlot, backwards)`: merges `source` into the stacks of the same item in the
    /// slots, then puts what is left in the first empty one.
    fn move_item_to(
        &mut self,
        source: &mut ItemStack,
        start_slot: i32,
        end_slot: i32,
        backwards: bool,
        p: &mut dyn Player,
        level: &mut Level,
    ) {
        let in_range = |dest: i32| !backwards && dest < end_slot || backwards && dest >= start_slot;
        let step = if backwards { -1 } else { 1 };
        let mut dest_slot = if backwards { end_slot - 1 } else { start_slot };
        if source.is_stackable() {
            while source.count > 0 && in_range(dest_slot) {
                let max = source.get_max_stack_size();
                let mut changed = false;
                if let Some(item) = self.slot_get_mut(dest_slot, p, level) {
                    if item.id == source.id
                        && (!source.is_stacked_by_data() || source.get_aux_value() == item.get_aux_value())
                    {
                        let count = item.count + source.count;
                        if count <= max {
                            source.count = 0;
                            item.count = count;
                            changed = true;
                        } else if item.count < max {
                            source.count -= max - item.count;
                            item.count = max;
                            changed = true;
                        }
                    }
                }
                if changed {
                    self.slot_set_changed(dest_slot, p, level);
                }
                dest_slot += step;
            }
        }
        if source.count > 0 {
            dest_slot = if backwards { end_slot - 1 } else { start_slot };
            while in_range(dest_slot) {
                if self.get_slot(dest_slot).is_some() && self.slot_get(dest_slot, p, level).is_none() {
                    self.slot_set(dest_slot, Some(source.copy()), p, level);
                    self.slot_set_changed(dest_slot, p, level);
                    source.count = 0;
                    break;
                }
                dest_slot += step;
            }
        }
    }

    /// `getSlot(index).getItem()`: the stack a slot shows.
    pub fn slot_get<'a>(&'a self, index: i32, p: &'a dyn Player, level: &'a Level) -> Option<&'a ItemStack> {
        let slot = self.get_slot(index)?;
        match slot.container {
            SlotContainer::Inventory => p.player().inventory.get_item(slot.slot),
            SlotContainer::Craft => self.kind.craft()?.get_item(slot.slot),
            SlotContainer::Result => self.kind.result()?.get_item(slot.slot),
            SlotContainer::Container => self.kind.container()?.get_item(level, slot.slot),
        }
    }

    /// The stack a slot shows, to change in place (as Java changed the object `getItem` returned).
    pub fn slot_get_mut<'a>(
        &'a mut self,
        index: i32,
        p: &'a mut dyn Player,
        level: &'a mut Level,
    ) -> Option<&'a mut ItemStack> {
        let slot = self.get_slot(index)?.clone();
        match slot.container {
            SlotContainer::Inventory => p.player_mut().inventory.get_item_mut(slot.slot),
            SlotContainer::Craft => self.kind.craft_mut()?.get_item_mut(slot.slot),
            SlotContainer::Result => self.kind.result_mut()?.get_item_mut(slot.slot),
            SlotContainer::Container => self.kind.container_mut()?.get_item_mut(level, slot.slot),
        }
    }

    /// `Slot.set(item)`: sets the container's slot, then `setChanged`.
    pub fn slot_set(&mut self, index: i32, item: Option<ItemStack>, p: &mut dyn Player, level: &mut Level) {
        let Some(slot) = self.get_slot(index).cloned() else { return };
        match slot.container {
            SlotContainer::Inventory => Container::set_item(&mut p.player_mut().inventory, slot.slot, item),
            SlotContainer::Craft => {
                if let Some(craft) = self.kind.craft_mut() {
                    craft.set_item(slot.slot, item);
                }
                self.craft_changed();
            }
            SlotContainer::Result => {
                if let Some(result) = self.kind.result_mut() {
                    result.set_item(slot.slot, item);
                }
            }
            SlotContainer::Container => {
                if let Some(c) = self.kind.container_mut() {
                    c.set_item(level, slot.slot, item);
                }
            }
        }
        self.slot_set_changed(index, p, level);
    }

    /// `Slot.remove(count)`: up to `count` from the container's slot.
    pub fn slot_remove(&mut self, index: i32, count: i32, p: &mut dyn Player, level: &mut Level) -> Option<ItemStack> {
        let slot = self.get_slot(index)?.clone();
        match slot.container {
            SlotContainer::Inventory => Container::remove_item(&mut p.player_mut().inventory, slot.slot, count),
            SlotContainer::Craft => {
                let taken = self.kind.craft_mut()?.remove_item(slot.slot, count);
                self.craft_changed();
                taken
            }
            SlotContainer::Result => self.kind.result_mut()?.remove_item(slot.slot, count),
            SlotContainer::Container => self.kind.container_mut()?.remove_item(level, slot.slot, count),
        }
    }

    /// `Slot.setChanged()`: the container's `setChanged`.
    pub fn slot_set_changed(&mut self, index: i32, p: &mut dyn Player, level: &mut Level) {
        let Some(slot) = self.get_slot(index) else { return };
        match slot.container {
            SlotContainer::Inventory => p.player_mut().inventory.set_changed(),
            SlotContainer::Craft | SlotContainer::Result => {}
            SlotContainer::Container => {
                if let Some(c) = self.kind.container_mut() {
                    c.set_changed(level);
                }
            }
        }
    }

    /// `Slot.getMaxStackSize()`.
    pub fn slot_max_stack_size(&self, index: i32, p: &dyn Player, level: &Level) -> i32 {
        let Some(slot) = self.get_slot(index) else { return 64 };
        if let Some(max) = slot.own_max_stack_size() {
            return max;
        }
        match slot.container {
            SlotContainer::Inventory => p.player().inventory.get_max_stack_size(),
            SlotContainer::Craft => self.kind.craft().map_or(64, |c| c.get_max_stack_size()),
            SlotContainer::Result => self.kind.result().map_or(64, |c| c.get_max_stack_size()),
            SlotContainer::Container => self.kind.container().map_or(64, |c| c.get_max_stack_size(level)),
        }
    }

    /// `Slot.mayPlace(item)`.
    pub fn slot_may_place(&self, index: i32, item: &ItemStack) -> bool {
        self.get_slot(index).is_some_and(|s| s.may_place(item))
    }

    /// `Slot.onTake(carried)`.
    pub(crate) fn slot_on_take(&mut self, index: i32, taken: Taken<'_>, p: &mut dyn Player, level: &mut Level) {
        let Some(slot) = self.get_slot(index) else { return };
        match slot.kind {
            SlotKind::Plain | SlotKind::Armor(_) => self.slot_set_changed(index, p, level),
            SlotKind::Result => result_slot::on_take(self, taken, p, level),
            SlotKind::FurnaceResult => furnace_result_slot::on_take(self, index, taken, p, level),
        }
    }

    /// `carried.crafted(level, player)` on the stack that was taken. Its id, or `None` where Java's stack was null.
    pub(crate) fn crafted(&mut self, taken: Taken<'_>, p: &mut dyn Player, level: &mut Level) -> Option<i32> {
        match taken {
            Taken::Carried => {
                let mut stack = p.player_mut().inventory.carried.take()?;
                stack.crafted(level, p.as_entity_mut());
                let id = stack.id;
                p.player_mut().inventory.carried = Some(stack);
                Some(id)
            }
            Taken::InSlot(index) => {
                let mut stack = self.slot_get(index, p, level)?.clone();
                stack.crafted(level, p.as_entity_mut());
                let id = stack.id;
                if let Some(slot) = self.slot_get_mut(index, p, level) {
                    *slot = stack;
                }
                Some(id)
            }
            Taken::Detached(stack) => {
                stack.crafted(level, p.as_entity_mut());
                Some(stack.id)
            }
        }
    }

    /// `ResultSlot.onTake`'s last part: one of each stack on the grid is used up, and a bucket leaves its empty
    /// bucket behind.
    pub(crate) fn use_up_craft_slots(&mut self) {
        let size = self.kind.craft().map_or(0, |c| c.get_container_size());
        for slot in 0..size {
            let Some(craft) = self.kind.craft_mut() else { return };
            let Some(id) = craft.get_item(slot).map(|i| i.id) else { continue };
            craft.remove_item(slot, 1);
            self.craft_changed();
            if let Some(remaining) = crate::item::items().get(id).and_then(|i| i.get_crafting_remaining_item()) {
                if let Some(craft) = self.kind.craft_mut() {
                    craft.set_item(slot, Some(ItemStack::of_item(remaining, 1, 0)));
                }
                self.craft_changed();
            }
        }
    }
}

/// The carried stack, which the caller knows is there.
fn carried_mut(p: &mut dyn Player) -> &mut ItemStack {
    p.player_mut().inventory.carried.as_mut().expect("the carried stack")
}
