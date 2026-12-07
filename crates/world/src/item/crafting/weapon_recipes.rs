//! `world.item.crafting.WeaponRecipies`: swords of each material, the bow and arrows.

use super::recipes::{Ingredient, Recipes, i, stack, t};
use crate::ids::{block as tile, item};

const SHAPES: [&[&str]; 1] = [&["X", "X", "#"]];
const MATERIALS: [Ingredient; 5] =
    [t(tile::WOOD), t(tile::STONE_BRICK), i(item::IRON_INGOT), i(item::EMERALD), i(item::GOLD_INGOT)];
const TARGETS: [[i32; 5]; 1] =
    [[item::SWORD_WOOD, item::SWORD_STONE, item::SWORD_IRON, item::SWORD_EMERALD, item::SWORD_GOLD]];

/// See the module docs.
pub struct WeaponRecipes;

impl WeaponRecipes {
    /// `addRecipes(r)`.
    pub fn add_recipes(&self, r: &mut Recipes) {
        for (m, material) in MATERIALS.iter().enumerate() {
            for (t, shape) in SHAPES.iter().enumerate() {
                let target = TARGETS[t][m];
                r.add_shaped_recipe(stack(target, 1, 0), shape, &[('#', i(item::STICK)), ('X', material.clone())]);
            }
        }
        r.add_shaped_recipe(
            stack(item::BOW, 1, 0),
            &[" #X", "# X", " #X"],
            &[('X', i(item::STRING)), ('#', i(item::STICK))],
        );
        r.add_shaped_recipe(
            stack(item::ARROW, 4, 0),
            &["X", "#", "Y"],
            &[('Y', i(item::FEATHER)), ('X', i(item::FLINT)), ('#', i(item::STICK))],
        );
    }
}
