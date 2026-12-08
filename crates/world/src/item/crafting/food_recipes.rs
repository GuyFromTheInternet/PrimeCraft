//! `world.item.crafting.FoodRecipies`: mushroom stew (either mushroom on top) and cookies.

use super::recipes::{Recipes, i, s, stack, t};
use crate::ids::{block as tile, item};

/// See the module docs.
pub struct FoodRecipes;

impl FoodRecipes {
    /// `addRecipes(r)`.
    pub fn add_recipes(&self, r: &mut Recipes) {
        r.add_shaped_recipe(
            stack(item::MUSHROOM_STEW, 1, 0),
            &["Y", "X", "#"],
            &[('X', t(tile::MUSHROOM1)), ('Y', t(tile::MUSHROOM2)), ('#', i(item::BOWL))],
        );
        r.add_shaped_recipe(
            stack(item::MUSHROOM_STEW, 1, 0),
            &["Y", "X", "#"],
            &[('X', t(tile::MUSHROOM2)), ('Y', t(tile::MUSHROOM1)), ('#', i(item::BOWL))],
        );
        r.add_shaped_recipe(
            stack(item::COOKIE, 8, 0),
            &["#X#"],
            &[('X', s(item::DYE_POWDER, 1, 3)), ('#', i(item::WHEAT))],
        );
    }
}
