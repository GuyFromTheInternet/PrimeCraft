//! `world.item.crafting.StructureRecipies`: the chest, the furnace, the workbench and sandstone.

use super::recipes::{Recipes, stack, t};
use crate::ids::block as tile;

/// See the module docs.
pub struct StructureRecipes;

impl StructureRecipes {
    /// `addRecipes(r)`.
    pub fn add_recipes(&self, r: &mut Recipes) {
        r.add_shaped_recipe(stack(tile::CHEST, 1, 0), &["###", "# #", "###"], &[('#', t(tile::WOOD))]);
        r.add_shaped_recipe(stack(tile::FURNACE, 1, 0), &["###", "# #", "###"], &[('#', t(tile::STONE_BRICK))]);
        r.add_shaped_recipe(stack(tile::WORK_BENCH, 1, 0), &["##", "##"], &[('#', t(tile::WOOD))]);
        r.add_shaped_recipe(stack(tile::SAND_STONE, 1, 0), &["##", "##"], &[('#', t(tile::SAND))]);
    }
}
