//! `world.item.crafting.FurnaceRecipes`: what a furnace makes of each item.

use crate::ids::{block as tile, item};
use crate::item::ItemStack;
use std::collections::HashMap;
use std::sync::LazyLock;

static INSTANCE: LazyLock<FurnaceRecipes> = LazyLock::new(FurnaceRecipes::new);

/// See the module docs.
#[derive(Clone, Debug)]
pub struct FurnaceRecipes {
    recipes: HashMap<i32, ItemStack>,
}

impl FurnaceRecipes {
    /// `getInstance()`.
    pub fn get_instance() -> &'static FurnaceRecipes {
        &INSTANCE
    }

    fn new() -> Self {
        let mut r = FurnaceRecipes { recipes: HashMap::new() };
        r.add_furnace_recipe(tile::IRON_ORE, ItemStack::new(item::IRON_INGOT, 1, 0));
        r.add_furnace_recipe(tile::GOLD_ORE, ItemStack::new(item::GOLD_INGOT, 1, 0));
        r.add_furnace_recipe(tile::EMERALD_ORE, ItemStack::new(item::EMERALD, 1, 0));
        r.add_furnace_recipe(tile::SAND, ItemStack::new(tile::GLASS, 1, 0));
        r.add_furnace_recipe(item::PORK_CHOP_RAW, ItemStack::new(item::PORK_CHOP_COOKED, 1, 0));
        r.add_furnace_recipe(item::FISH_RAW, ItemStack::new(item::FISH_COOKED, 1, 0));
        r.add_furnace_recipe(tile::STONE_BRICK, ItemStack::new(tile::ROCK, 1, 0));
        r.add_furnace_recipe(item::CLAY, ItemStack::new(item::BRICK, 1, 0));
        r.add_furnace_recipe(tile::CACTUS, ItemStack::new(item::DYE_POWDER, 1, 2));
        r.add_furnace_recipe(tile::TREE_TRUNK, ItemStack::new(item::COAL, 1, 1));
        r
    }

    /// `addFurnaceRecipy(itemId, item)`.
    pub fn add_furnace_recipe(&mut self, item_id: i32, item: ItemStack) {
        self.recipes.insert(item_id, item);
    }

    /// `getResult(itemId)`: what smelting the item makes, by its id alone (any aux value). Java returned the stored
    /// stack itself, which the furnace copies or counts from.
    pub fn get_result(&self, item_id: i32) -> Option<&ItemStack> {
        self.recipes.get(&item_id)
    }

    /// `getRecipes()`.
    pub fn get_recipes(&self) -> &HashMap<i32, ItemStack> {
        &self.recipes
    }
}
