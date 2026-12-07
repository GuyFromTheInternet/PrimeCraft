//! Crafting (Java: `net.minecraft.world.item.crafting`): what a crafting grid makes ([`Recipes`]) and what a furnace
//! makes ([`FurnaceRecipes`]).

pub mod armor_recipes;
pub mod cloth_dye_recipes;
pub mod food_recipes;
pub mod furnace_recipes;
pub mod ore_recipes;
pub mod recipe;
pub mod recipes;
pub mod shaped_recipe;
pub mod shapeless_recipe;
pub mod structure_recipes;
pub mod tool_recipes;
pub mod weapon_recipes;

pub use furnace_recipes::FurnaceRecipes;
pub use recipe::Recipe;
pub use recipes::{Ingredient, Recipes};
pub use shaped_recipe::ShapedRecipe;
pub use shapeless_recipe::ShapelessRecipe;
