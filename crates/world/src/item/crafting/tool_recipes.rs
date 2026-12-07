//! `world.item.crafting.ToolRecipies`: pickaxes, shovels, hatchets and hoes of each material, and shears.

use super::recipes::{Ingredient, Recipes, i, stack, t};
use crate::ids::{block as tile, item};

/// The tools' shapes: pickaxe, shovel, hatchet, hoe.
const SHAPES: [&[&str]; 4] = [&["XXX", " # ", " # "], &["X", "#", "#"], &["XX", "X#", " #"], &["XX", " #", " #"]];

/// The materials (planks, cobblestone, iron, diamond, gold), then each tool's item for each.
const MATERIALS: [Ingredient; 5] =
    [t(tile::WOOD), t(tile::STONE_BRICK), i(item::IRON_INGOT), i(item::EMERALD), i(item::GOLD_INGOT)];
const TARGETS: [[i32; 5]; 4] = [
    [item::PICK_AXE_WOOD, item::PICK_AXE_STONE, item::PICK_AXE_IRON, item::PICK_AXE_EMERALD, item::PICK_AXE_GOLD],
    [item::SHOVEL_WOOD, item::SHOVEL_STONE, item::SHOVEL_IRON, item::SHOVEL_EMERALD, item::SHOVEL_GOLD],
    [item::HATCHET_WOOD, item::HATCHET_STONE, item::HATCHET_IRON, item::HATCHET_EMERALD, item::HATCHET_GOLD],
    [item::HOE_WOOD, item::HOE_STONE, item::HOE_IRON, item::HOE_EMERALD, item::HOE_GOLD],
];

/// See the module docs.
pub struct ToolRecipes;

impl ToolRecipes {
    /// `addRecipes(r)`: material by material, each tool in turn.
    pub fn add_recipes(&self, r: &mut Recipes) {
        for (m, material) in MATERIALS.iter().enumerate() {
            for (t, shape) in SHAPES.iter().enumerate() {
                let target = TARGETS[t][m];
                r.add_shaped_recipe(stack(target, 1, 0), shape, &[('#', i(item::STICK)), ('X', material.clone())]);
            }
        }
        r.add_shaped_recipe(stack(item::SHEARS, 1, 0), &[" #", "# "], &[('#', i(item::IRON_INGOT))]);
    }
}
