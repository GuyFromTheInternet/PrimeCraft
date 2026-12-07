//! `world.item.crafting.ShapelessRecipy`: a recipe whose ingredients may lie anywhere on the grid.

use super::recipe::Recipe;
use crate::inventory::CraftingContainer;
use crate::item::ItemStack;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct ShapelessRecipe {
    result: ItemStack,
    ingredients: Vec<ItemStack>,
}

impl ShapelessRecipe {
    /// `new ShapelessRecipy(result, ingredients)`.
    pub fn new(result: ItemStack, ingredients: Vec<ItemStack>) -> Self {
        ShapelessRecipe { result, ingredients }
    }
}

impl Recipe for ShapelessRecipe {
    /// `matches(craftSlots)`: each stack on the grid, row by row, uses up the first ingredient left that it is, and
    /// none may be left over.
    ///
    /// Java copied the ingredients to a list and removed each one used; marking them used visits the rest in the same
    /// order. A grid holds at most 9 stacks, so a recipe of more ingredients never matches.
    fn matches(&self, craft_slots: &CraftingContainer) -> bool {
        if self.ingredients.len() > 9 {
            return false;
        }
        let mut used = [false; 9];
        for y in 0..3 {
            for x in 0..3 {
                if let Some(item) = craft_slots.get_item_at(x, y) {
                    let found = self.ingredients.iter().enumerate().find(|(i, ingredient)| {
                        !used[*i]
                            && item.id == ingredient.id
                            && (ingredient.get_aux_value() == -1 || item.get_aux_value() == ingredient.get_aux_value())
                    });
                    match found {
                        Some((i, _)) => used[i] = true,
                        None => return false,
                    }
                }
            }
        }
        used[..self.ingredients.len()].iter().all(|u| *u)
    }

    fn assemble(&self, craft_slots: &CraftingContainer) -> ItemStack {
        let _ = craft_slots;
        self.result.copy()
    }

    fn size(&self) -> i32 {
        self.ingredients.len() as i32
    }

    fn get_result(&self) -> &ItemStack {
        &self.result
    }

    fn is_shapeless(&self) -> bool {
        true
    }

    fn shape(&self) -> Option<(i32, i32)> {
        None
    }

    fn ingredients(&self) -> Vec<Option<&ItemStack>> {
        self.ingredients.iter().map(Some).collect()
    }
}
