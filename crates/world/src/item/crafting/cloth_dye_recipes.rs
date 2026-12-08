//! `world.item.crafting.ClothDyeRecipes`: dyeing white wool, and the dyes made from flowers, bones and other dyes.

use super::recipes::{Recipes, i, s, stack, t};
use crate::block::cloth::ClothBlock;
use crate::ids::{block as tile, item};

/// See the module docs.
pub struct ClothDyeRecipes;

impl ClothDyeRecipes {
    /// `addRecipes(r)`. Only white wool (aux 0) takes a dye.
    pub fn add_recipes(&self, r: &mut Recipes) {
        for d in 0..16 {
            r.add_shapeless_recipe(
                stack(tile::CLOTH, 1, ClothBlock::get_item_aux_value_for_tile_data(d)),
                &[s(item::DYE_POWDER, 1, d), s(tile::CLOTH, 1, 0)],
            );
        }
        let dye = item::DYE_POWDER;
        r.add_shapeless_recipe(stack(dye, 2, 11), &[t(tile::FLOWER)]);
        r.add_shapeless_recipe(stack(dye, 2, 1), &[t(tile::ROSE)]);
        r.add_shapeless_recipe(stack(dye, 3, 15), &[i(item::BONE)]);
        r.add_shapeless_recipe(stack(dye, 2, 9), &[s(dye, 1, 1), s(dye, 1, 15)]);
        r.add_shapeless_recipe(stack(dye, 2, 14), &[s(dye, 1, 1), s(dye, 1, 11)]);
        r.add_shapeless_recipe(stack(dye, 2, 10), &[s(dye, 1, 2), s(dye, 1, 15)]);
        r.add_shapeless_recipe(stack(dye, 2, 8), &[s(dye, 1, 0), s(dye, 1, 15)]);
        r.add_shapeless_recipe(stack(dye, 2, 7), &[s(dye, 1, 8), s(dye, 1, 15)]);
        r.add_shapeless_recipe(stack(dye, 3, 7), &[s(dye, 1, 0), s(dye, 1, 15), s(dye, 1, 15)]);
        r.add_shapeless_recipe(stack(dye, 2, 12), &[s(dye, 1, 4), s(dye, 1, 15)]);
        r.add_shapeless_recipe(stack(dye, 2, 6), &[s(dye, 1, 4), s(dye, 1, 2)]);
        r.add_shapeless_recipe(stack(dye, 2, 5), &[s(dye, 1, 4), s(dye, 1, 1)]);
        r.add_shapeless_recipe(stack(dye, 2, 13), &[s(dye, 1, 5), s(dye, 1, 9)]);
        r.add_shapeless_recipe(stack(dye, 3, 13), &[s(dye, 1, 4), s(dye, 1, 1), s(dye, 1, 9)]);
        r.add_shapeless_recipe(stack(dye, 4, 13), &[s(dye, 1, 4), s(dye, 1, 1), s(dye, 1, 1), s(dye, 1, 15)]);
    }
}
