//! `world.item.crafting.ShapedRecipy`: a recipe laid out in a shape, anywhere on the grid and either way round.

use super::recipe::Recipe;
use crate::inventory::CraftingContainer;
use crate::item::ItemStack;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct ShapedRecipe {
    width: i32,
    height: i32,
    /// `recipeItems`, row by row. An ingredient with aux value -1 takes any.
    recipe_items: Vec<Option<ItemStack>>,
    result: ItemStack,
    pub result_id: i32,
}

impl ShapedRecipe {
    /// `new ShapedRecipy(width, height, recipeItems, result)`.
    pub fn new(width: i32, height: i32, recipe_items: Vec<Option<ItemStack>>, result: ItemStack) -> Self {
        ShapedRecipe { width, height, recipe_items, result_id: result.id, result }
    }

    /// `matches(craftSlots, xOffs, yOffs, xFlip)`: the shape at this offset, mirrored or not, and nothing else on the
    /// grid. The grid is always read as 3 × 3; a 2 × 2 grid has nothing past its edge.
    fn matches_at(&self, craft_slots: &CraftingContainer, x_offs: i32, y_offs: i32, x_flip: bool) -> bool {
        for x in 0..3 {
            for y in 0..3 {
                let xs = x - x_offs;
                let ys = y - y_offs;
                let mut expected = None;
                if xs >= 0 && ys >= 0 && xs < self.width && ys < self.height {
                    expected = if x_flip {
                        self.recipe_items[(self.width - xs - 1 + ys * self.width) as usize].as_ref()
                    } else {
                        self.recipe_items[(xs + ys * self.width) as usize].as_ref()
                    };
                }
                let item = craft_slots.get_item_at(x, y);
                match (item, expected) {
                    (None, None) => {}
                    (Some(item), Some(expected)) => {
                        if expected.id != item.id {
                            return false;
                        }
                        if expected.get_aux_value() != -1 && expected.get_aux_value() != item.get_aux_value() {
                            return false;
                        }
                    }
                    _ => return false,
                }
            }
        }
        true
    }
}

impl Recipe for ShapedRecipe {
    /// `matches(craftSlots)`: every place the shape fits, mirrored first.
    fn matches(&self, craft_slots: &CraftingContainer) -> bool {
        for x_offs in 0..=3 - self.width {
            for y_offs in 0..=3 - self.height {
                if self.matches_at(craft_slots, x_offs, y_offs, true) {
                    return true;
                }
                if self.matches_at(craft_slots, x_offs, y_offs, false) {
                    return true;
                }
            }
        }
        false
    }

    fn assemble(&self, craft_slots: &CraftingContainer) -> ItemStack {
        let _ = craft_slots;
        ItemStack::new(self.result.id, self.result.count, self.result.get_aux_value())
    }

    fn size(&self) -> i32 {
        self.width * self.height
    }

    fn get_result(&self) -> &ItemStack {
        &self.result
    }

    fn is_shapeless(&self) -> bool {
        false
    }

    fn shape(&self) -> Option<(i32, i32)> {
        Some((self.width, self.height))
    }

    fn ingredients(&self) -> Vec<Option<&ItemStack>> {
        self.recipe_items.iter().map(Option::as_ref).collect()
    }
}
