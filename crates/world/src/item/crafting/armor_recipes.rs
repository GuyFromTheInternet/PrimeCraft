//! `world.item.crafting.ArmorRecipes`: helmets, chestplates, leggings and boots of each material.
//!
//! Chain armour's material is the fire block, which no one can hold, so it cannot be crafted.

use super::recipes::{Ingredient, Recipes, i, stack, t};
use crate::ids::{block as tile, item};

const SHAPES: [&[&str]; 4] = [&["XXX", "X X"], &["X X", "XXX", "XXX"], &["XXX", "X X", "X X"], &["X X", "X X"]];
const MATERIALS: [Ingredient; 5] =
    [i(item::LEATHER), t(tile::FIRE), i(item::IRON_INGOT), i(item::EMERALD), i(item::GOLD_INGOT)];
const TARGETS: [[i32; 5]; 4] = [
    [item::HELMET_CLOTH, item::HELMET_CHAIN, item::HELMET_IRON, item::HELMET_DIAMOND, item::HELMET_GOLD],
    [
        item::CHESTPLATE_CLOTH,
        item::CHESTPLATE_CHAIN,
        item::CHESTPLATE_IRON,
        item::CHESTPLATE_DIAMOND,
        item::CHESTPLATE_GOLD,
    ],
    [item::LEGGINGS_CLOTH, item::LEGGINGS_CHAIN, item::LEGGINGS_IRON, item::LEGGINGS_DIAMOND, item::LEGGINGS_GOLD],
    [item::BOOTS_CLOTH, item::BOOTS_CHAIN, item::BOOTS_IRON, item::BOOTS_DIAMOND, item::BOOTS_GOLD],
];

/// See the module docs.
pub struct ArmorRecipes;

impl ArmorRecipes {
    /// `addRecipes(r)`.
    pub fn add_recipes(&self, r: &mut Recipes) {
        for (m, material) in MATERIALS.iter().enumerate() {
            for (t, shape) in SHAPES.iter().enumerate() {
                let target = TARGETS[t][m];
                r.add_shaped_recipe(stack(target, 1, 0), shape, &[('X', material.clone())]);
            }
        }
    }
}
