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

    /// A shaped recipe's width and height; `None` for a shapeless one.
    fn shape(&self) -> Option<(i32, i32)>;

    /// What it takes: a shaped recipe's `recipeItems` row by row (`None` for an empty cell), or a shapeless one's
    /// `ingredients`.
    fn ingredients(&self) -> Vec<Option<&ItemStack>>;
}
