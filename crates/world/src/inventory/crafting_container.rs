//! `world.inventory.CraftingContainer`: the crafting grid, 2 × 2 in the inventory and 3 × 3 at a workbench.
//!
//! Java's grid told its menu at once when a slot was set or emptied (`menu.slotsChanged`), and the menu worked out
//! the result. The menu owns the grid here, so the grid keeps a flag instead, and the menu works out the result as soon
//! as the call that set it returns (see `AbstractContainerMenu`), before anything else can read the result.

use super::container::{Container, remove_from_slot};
use crate::entity::Entity;
use crate::item::ItemStack;
use crate::level::Level;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct CraftingContainer {
    items: Vec<Option<ItemStack>>,
    width: i32,
    /// Set where Java called `menu.slotsChanged(this)`; the menu clears it.
    pub(crate) slots_changed: bool,
}

impl CraftingContainer {
    /// `new CraftingContainer(menu, w, h)`.
    pub fn new(w: i32, h: i32) -> Self {
        CraftingContainer { items: vec![None; (w * h) as usize], width: w, slots_changed: false }
    }

    /// A grid of stacks, row by row, for looking up recipes without a menu.
    pub fn of(w: i32, h: i32, items: impl IntoIterator<Item = Option<ItemStack>>) -> Self {
        let mut grid = Self::new(w, h);
        for (slot, item) in grid.items.iter_mut().zip(items) {
            *slot = item;
        }
        grid
    }

    /// `getItem(x, y)`: `None` outside the grid's width. Only `x` is checked; a `y` past the last row lands past the
    /// end of the slots, which `getItem(slot)` answers with nothing.
    pub fn get_item_at(&self, x: i32, y: i32) -> Option<&ItemStack> {
        if x >= 0 && x < self.width {
            let pos = x + y * self.width;
            self.get_item(pos)
        } else {
            None
        }
    }

    /// The grid's width.
    pub fn width(&self) -> i32 {
        self.width
    }

    /// How many slots hold a stack.
    pub fn stack_count(&self) -> usize {
        self.items.iter().filter(|item| item.is_some()).count()
    }
}

impl Container for CraftingContainer {
    fn get_container_size(&self) -> i32 {
        self.items.len() as i32
    }

    /// `getItem(slot)`: nothing past the end.
    fn get_item(&self, slot: i32) -> Option<&ItemStack> {
        if slot >= self.get_container_size() { None } else { self.items[slot as usize].as_ref() }
    }

    fn get_item_mut(&mut self, slot: i32) -> Option<&mut ItemStack> {
        if slot >= self.get_container_size() { None } else { self.items[slot as usize].as_mut() }
    }

    fn remove_item(&mut self, slot: i32, count: i32) -> Option<ItemStack> {
        let taken = remove_from_slot(&mut self.items[slot as usize], count)?;
        self.slots_changed = true;
        Some(taken)
    }

    fn set_item(&mut self, slot: i32, item: Option<ItemStack>) {
        self.items[slot as usize] = item;
        self.slots_changed = true;
    }

    fn get_name(&self) -> &str {
        "Crafting"
    }

    fn get_max_stack_size(&self) -> i32 {
        64
    }

    fn set_changed(&mut self) {}

    fn still_valid(&self, level: &Level, player: &dyn Entity) -> bool {
        let _ = (level, player);
        true
    }
}
