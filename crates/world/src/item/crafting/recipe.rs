//! `world.item.crafting.Recipy`: something a crafting grid can make.

use crate::inventory::CraftingContainer;
use crate::item::ItemStack;

/// See the module docs.
pub trait Recipe: Send + Sync {
    /// `matches(craftSlots)`: whether the grid holds this recipe.
    fn matches(&self, craft_slots: &CraftingContainer) -> bool;

    /// `assemble(craftSlots)`: a new stack of what it makes.
    fn assemble(&self, craft_slots: &CraftingContainer) -> ItemStack;

    /// `size()`: how many slots it takes (the shape's area, or the count of ingredients).
    fn size(&self) -> i32;

    /// `getResult()`.
    fn get_result(&self) -> &ItemStack;

    /// Whether it is a `ShapelessRecipy`. `Recipes` sorts those after the shaped ones (Java: `instanceof`).
    fn is_shapeless(&self) -> bool;
}
