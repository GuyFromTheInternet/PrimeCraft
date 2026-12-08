//! `world.item.crafting.OreRecipies`: the blocks of gold, iron, diamond and lapis, made of nine and back.

use super::recipes::{Ingredient, Recipes, stack, t};
use crate::ids::{block as tile, item};
use crate::item::ItemStack;

/// Each block and the stack of nine it is made of. The stack is the shaped recipe's ingredient as it is (so its count
/// of 9 is kept, though matching ignores counts) and the result of the way back.
const MAP: [(i32, ItemStack); 4] = [
    (tile::GOLD_BLOCK, ItemStack::new(item::GOLD_INGOT, 9, 0)),
    (tile::IRON_BLOCK, ItemStack::new(item::IRON_INGOT, 9, 0)),
    (tile::EMERALD_BLOCK, ItemStack::new(item::EMERALD, 9, 0)),
    (tile::LAPIS_BLOCK, ItemStack::new(item::DYE_POWDER, 9, 4)),
];

/// See the module docs.
pub struct OreRecipes;

impl OreRecipes {
    /// `addRecipes(r)`.
    pub fn add_recipes(&self, r: &mut Recipes) {
        for (tt, material) in MAP {
            r.add_shaped_recipe(stack(tt, 1, 0), &["###", "###", "###"], &[('#', Ingredient::Stack(material.clone()))]);
            r.add_shaped_recipe(material, &["#"], &[('#', t(tt))]);
        }
    }
}
