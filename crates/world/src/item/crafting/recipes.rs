//! `world.item.crafting.Recipes`: every crafting recipe, in the order a grid is tried against them.

use super::armor_recipes::ArmorRecipes;
use super::cloth_dye_recipes::ClothDyeRecipes;
use super::food_recipes::FoodRecipes;
use super::ore_recipes::OreRecipes;
use super::recipe::Recipe;
use super::shaped_recipe::ShapedRecipe;
use super::shapeless_recipe::ShapelessRecipe;
use super::structure_recipes::StructureRecipes;
use super::tool_recipes::ToolRecipes;
use super::weapon_recipes::WeaponRecipes;
use crate::ids::{block as tile, item};
use crate::inventory::CraftingContainer;
use crate::item::ItemStack;
use std::sync::LazyLock;

/// An ingredient as Java's `addShapedRecipy` and `addShapelessRecipy` took it: an `Item`, a `Tile` or an
/// `ItemInstance`.
#[derive(Clone, Debug)]
pub enum Ingredient {
    /// `Item`: a stack of it with aux value 0.
    Item(i32),
    /// `Tile`: in a shaped recipe any aux value (-1); in a shapeless one aux value 0.
    Tile(i32),
    /// `ItemInstance`: this stack.
    Stack(ItemStack),
}

impl Ingredient {
    fn shaped(&self) -> ItemStack {
        match self {
            Ingredient::Item(id) => ItemStack::new(*id, 1, 0),
            Ingredient::Tile(id) => ItemStack::new(*id, 1, -1),
            Ingredient::Stack(s) => s.clone(),
        }
    }

    fn shapeless(&self) -> ItemStack {
        match self {
            Ingredient::Item(id) | Ingredient::Tile(id) => ItemStack::new(*id, 1, 0),
            Ingredient::Stack(s) => s.copy(),
        }
    }
}

/// An `Item` ingredient.
pub(crate) const fn i(id: i32) -> Ingredient {
    Ingredient::Item(id)
}

/// A `Tile` ingredient.
pub(crate) const fn t(id: i32) -> Ingredient {
    Ingredient::Tile(id)
}

/// An `ItemInstance` ingredient.
pub(crate) const fn s(id: i32, count: i32, aux: i32) -> Ingredient {
    Ingredient::Stack(ItemStack::new(id, count, aux))
}

/// `new ItemInstance(id, count, aux)`, for a result.
pub(crate) const fn stack(id: i32, count: i32, aux: i32) -> ItemStack {
    ItemStack::new(id, count, aux)
}

static INSTANCE: LazyLock<Recipes> = LazyLock::new(Recipes::new);

/// See the module docs.
pub struct Recipes {
    recipes: Vec<Box<dyn Recipe>>,
    /// How many stacks each recipe takes: its ingredients that are not empty cells.
    stacks: Vec<usize>,
}

impl Recipes {
    /// `getInstance()`.
    pub fn get_instance() -> &'static Recipes {
        &INSTANCE
    }

    /// `new Recipes()`: the lists by kind, then the rest, then sorted: shaped before shapeless, then the larger
    /// first. The sort is stable, as Java's `Collections.sort` is, so equal recipes keep the order they were added in.
    fn new() -> Self {
        let mut r = Recipes { recipes: Vec::new(), stacks: Vec::new() };
        ToolRecipes.add_recipes(&mut r);
        WeaponRecipes.add_recipes(&mut r);
        OreRecipes.add_recipes(&mut r);
        FoodRecipes.add_recipes(&mut r);
        StructureRecipes.add_recipes(&mut r);
        ArmorRecipes.add_recipes(&mut r);
        ClothDyeRecipes.add_recipes(&mut r);
        r.add_shaped_recipe(stack(item::PAPER, 3, 0), &["###"], &[('#', i(item::REEDS))]);
        r.add_shaped_recipe(stack(item::BOOK, 1, 0), &["#", "#", "#"], &[('#', i(item::PAPER))]);
        r.add_shaped_recipe(stack(tile::FENCE, 2, 0), &["###", "###"], &[('#', i(item::STICK))]);
        r.add_shaped_recipe(
            stack(tile::RECORD_PLAYER, 1, 0),
            &["###", "#X#", "###"],
            &[('#', t(tile::WOOD)), ('X', i(item::EMERALD))],
        );
        r.add_shaped_recipe(
            stack(tile::MUSIC_BLOCK, 1, 0),
            &["###", "#X#", "###"],
            &[('#', t(tile::WOOD)), ('X', i(item::RED_STONE))],
        );
        r.add_shaped_recipe(
            stack(tile::BOOKSHELF, 1, 0),
            &["###", "XXX", "###"],
            &[('#', t(tile::WOOD)), ('X', i(item::BOOK))],
        );
        r.add_shaped_recipe(stack(tile::SNOW, 1, 0), &["##", "##"], &[('#', i(item::SNOW_BALL))]);
        r.add_shaped_recipe(stack(tile::CLAY, 1, 0), &["##", "##"], &[('#', i(item::CLAY))]);
        r.add_shaped_recipe(stack(tile::RED_BRICK, 1, 0), &["##", "##"], &[('#', i(item::BRICK))]);
        r.add_shaped_recipe(stack(tile::LIGHT_GEM, 1, 0), &["##", "##"], &[('#', i(item::YELLOW_DUST))]);
        r.add_shaped_recipe(stack(tile::CLOTH, 1, 0), &["##", "##"], &[('#', i(item::STRING))]);
        r.add_shaped_recipe(
            stack(tile::TNT, 1, 0),
            &["X#X", "#X#", "X#X"],
            &[('X', i(item::SULPHUR)), ('#', t(tile::SAND))],
        );
        r.add_shaped_recipe(stack(tile::STONE_SLAB_HALF, 3, 3), &["###"], &[('#', t(tile::STONE_BRICK))]);
        r.add_shaped_recipe(stack(tile::STONE_SLAB_HALF, 3, 0), &["###"], &[('#', t(tile::ROCK))]);
        r.add_shaped_recipe(stack(tile::STONE_SLAB_HALF, 3, 1), &["###"], &[('#', t(tile::SAND_STONE))]);
        r.add_shaped_recipe(stack(tile::STONE_SLAB_HALF, 3, 2), &["###"], &[('#', t(tile::WOOD))]);
        r.add_shaped_recipe(stack(tile::LADDER, 2, 0), &["# #", "###", "# #"], &[('#', i(item::STICK))]);
        r.add_shaped_recipe(stack(item::DOOR_WOOD, 1, 0), &["##", "##", "##"], &[('#', t(tile::WOOD))]);
        r.add_shaped_recipe(stack(tile::TRAPDOOR, 2, 0), &["###", "###"], &[('#', t(tile::WOOD))]);
        r.add_shaped_recipe(stack(item::DOOR_IRON, 1, 0), &["##", "##", "##"], &[('#', i(item::IRON_INGOT))]);
        r.add_shaped_recipe(
            stack(item::SIGN, 1, 0),
            &["###", "###", " X "],
            &[('#', t(tile::WOOD)), ('X', i(item::STICK))],
        );
        r.add_shaped_recipe(
            stack(item::CAKE, 1, 0),
            &["AAA", "BEB", "CCC"],
            &[('A', i(item::MILK)), ('B', i(item::SUGAR)), ('C', i(item::WHEAT)), ('E', i(item::EGG))],
        );
        r.add_shaped_recipe(stack(item::SUGAR, 1, 0), &["#"], &[('#', i(item::REEDS))]);
        r.add_shaped_recipe(stack(tile::WOOD, 4, 0), &["#"], &[('#', t(tile::TREE_TRUNK))]);
        r.add_shaped_recipe(stack(item::STICK, 4, 0), &["#", "#"], &[('#', t(tile::WOOD))]);
        r.add_shaped_recipe(stack(tile::TORCH, 4, 0), &["X", "#"], &[('X', i(item::COAL)), ('#', i(item::STICK))]);
        r.add_shaped_recipe(
            stack(tile::TORCH, 4, 0),
            &["X", "#"],
            &[('X', s(item::COAL, 1, 1)), ('#', i(item::STICK))],
        );
        r.add_shaped_recipe(stack(item::BOWL, 4, 0), &["# #", " # "], &[('#', t(tile::WOOD))]);
        r.add_shaped_recipe(
            stack(tile::RAIL, 16, 0),
            &["X X", "X#X", "X X"],
            &[('X', i(item::IRON_INGOT)), ('#', i(item::STICK))],
        );
        r.add_shaped_recipe(
            stack(tile::GOLDEN_RAIL, 6, 0),
            &["X X", "X#X", "XRX"],
            &[('X', i(item::GOLD_INGOT)), ('R', i(item::RED_STONE)), ('#', i(item::STICK))],
        );
        r.add_shaped_recipe(
            stack(tile::DETECTOR_RAIL, 6, 0),
            &["X X", "X#X", "XRX"],
            &[('X', i(item::IRON_INGOT)), ('R', i(item::RED_STONE)), ('#', t(tile::PRESSURE_PLATE_STONE))],
        );
        r.add_shaped_recipe(stack(item::MINECART, 1, 0), &["# #", "###"], &[('#', i(item::IRON_INGOT))]);
        r.add_shaped_recipe(
            stack(tile::LIT_PUMPKIN, 1, 0),
            &["A", "B"],
            &[('A', t(tile::PUMPKIN)), ('B', t(tile::TORCH))],
        );
        r.add_shaped_recipe(
            stack(item::MINECART_CHEST, 1, 0),
            &["A", "B"],
            &[('A', t(tile::CHEST)), ('B', i(item::MINECART))],
        );
        r.add_shaped_recipe(
            stack(item::MINECART_FURNACE, 1, 0),
            &["A", "B"],
            &[('A', t(tile::FURNACE)), ('B', i(item::MINECART))],
        );
        r.add_shaped_recipe(stack(item::BOAT, 1, 0), &["# #", "###"], &[('#', t(tile::WOOD))]);
        r.add_shaped_recipe(stack(item::BUCKET_EMPTY, 1, 0), &["# #", " # "], &[('#', i(item::IRON_INGOT))]);
        r.add_shaped_recipe(
            stack(item::FLINT_AND_STEEL, 1, 0),
            &["A ", " B"],
            &[('A', i(item::IRON_INGOT)), ('B', i(item::FLINT))],
        );
        r.add_shaped_recipe(stack(item::BREAD, 1, 0), &["###"], &[('#', i(item::WHEAT))]);
        r.add_shaped_recipe(stack(tile::STAIRS_WOOD, 4, 0), &["#  ", "## ", "###"], &[('#', t(tile::WOOD))]);
        r.add_shaped_recipe(
            stack(item::FISHING_ROD, 1, 0),
            &["  #", " #X", "# X"],
            &[('#', i(item::STICK)), ('X', i(item::STRING))],
        );
        r.add_shaped_recipe(stack(tile::STAIRS_STONE, 4, 0), &["#  ", "## ", "###"], &[('#', t(tile::STONE_BRICK))]);
        r.add_shaped_recipe(
            stack(item::PAINTING, 1, 0),
            &["###", "#X#", "###"],
            &[('#', i(item::STICK)), ('X', t(tile::CLOTH))],
        );
        r.add_shaped_recipe(
            stack(item::APPLE_GOLD, 1, 0),
            &["###", "#X#", "###"],
            &[('#', t(tile::GOLD_BLOCK)), ('X', i(item::APPLE))],
        );
        r.add_shaped_recipe(
            stack(tile::LEVER, 1, 0),
            &["X", "#"],
            &[('#', t(tile::STONE_BRICK)), ('X', i(item::STICK))],
        );
        r.add_shaped_recipe(
            stack(tile::NOT_GATE_ON, 1, 0),
            &["X", "#"],
            &[('#', i(item::STICK)), ('X', i(item::RED_STONE))],
        );
        r.add_shaped_recipe(
            stack(item::DIODE, 1, 0),
            &["#X#", "III"],
            &[('#', t(tile::NOT_GATE_ON)), ('X', i(item::RED_STONE)), ('I', t(tile::ROCK))],
        );
        r.add_shaped_recipe(
            stack(item::CLOCK, 1, 0),
            &[" # ", "#X#", " # "],
            &[('#', i(item::GOLD_INGOT)), ('X', i(item::RED_STONE))],
        );
        r.add_shaped_recipe(
            stack(item::COMPASS, 1, 0),
            &[" # ", "#X#", " # "],
            &[('#', i(item::IRON_INGOT)), ('X', i(item::RED_STONE))],
        );
        r.add_shaped_recipe(
            stack(item::MAP, 1, 0),
            &["###", "#X#", "###"],
            &[('#', i(item::PAPER)), ('X', i(item::COMPASS))],
        );
        r.add_shaped_recipe(stack(tile::BUTTON, 1, 0), &["#", "#"], &[('#', t(tile::ROCK))]);
        r.add_shaped_recipe(stack(tile::PRESSURE_PLATE_STONE, 1, 0), &["##"], &[('#', t(tile::ROCK))]);
        r.add_shaped_recipe(stack(tile::PRESSURE_PLATE_WOOD, 1, 0), &["##"], &[('#', t(tile::WOOD))]);
        r.add_shaped_recipe(
            stack(tile::DISPENSER, 1, 0),
            &["###", "#X#", "#R#"],
            &[('#', t(tile::STONE_BRICK)), ('X', i(item::BOW)), ('R', i(item::RED_STONE))],
        );
        r.add_shaped_recipe(
            stack(tile::PISTON_BASE, 1, 0),
            &["TTT", "#X#", "#R#"],
            &[('#', t(tile::STONE_BRICK)), ('X', i(item::IRON_INGOT)), ('R', i(item::RED_STONE)), ('T', t(tile::WOOD))],
        );
        r.add_shaped_recipe(
            stack(tile::PISTON_STICKY_BASE, 1, 0),
            &["S", "P"],
            &[('S', i(item::SLIME_BALL)), ('P', t(tile::PISTON_BASE))],
        );
        r.add_shaped_recipe(stack(item::BED, 1, 0), &["###", "XXX"], &[('#', t(tile::CLOTH)), ('X', t(tile::WOOD))]);
        r.recipes.sort_by_key(|r| (r.is_shapeless(), -r.size()));
        r.stacks = r.recipes.iter().map(|recipe| recipe.ingredients().iter().flatten().count()).collect();
        tracing::debug!("{} recipes", r.recipes.len());
        r
    }

    /// `addShapedRecipy(item, rows..., key...)`: the rows make the shape, as wide as the last row; each key character
    /// stands for an ingredient, and any other character (a space) for an empty slot.
    pub(crate) fn add_shaped_recipe(&mut self, item: ItemStack, rows: &[&str], key: &[(char, Ingredient)]) {
        let height = rows.len() as i32;
        let width = rows.last().map_or(0, |row| row.chars().count() as i32);
        let pattern: Vec<char> = rows.iter().flat_map(|row| row.chars()).collect();
        let ingredients = (0..(width * height) as usize)
            .map(|i| {
                let ch = pattern[i];
                key.iter().rev().find(|(c, _)| *c == ch).map(|(_, ingredient)| ingredient.shaped().copy())
            })
            .collect();
        self.recipes.push(Box::new(ShapedRecipe::new(width, height, ingredients, item)));
    }

    /// `addShapelessRecipy(item, ingredients...)`.
    pub(crate) fn add_shapeless_recipe(&mut self, item: ItemStack, ingredients: &[Ingredient]) {
        let ingredients = ingredients.iter().map(Ingredient::shapeless).collect();
        self.recipes.push(Box::new(ShapelessRecipe::new(item, ingredients)));
    }

    /// `getItemFor(craftSlots)`: what the first recipe the grid holds makes, if any.
    ///
    /// A recipe matches only a grid with as many stacks on it as it has ingredients (each stack must be one of its
    /// cells, or use up one of its ingredients, and none may be left over), so recipes of another count are passed
    /// over without being asked. Which recipe matches first is the same. On a full 3 × 3 grid that matches nothing,
    /// this makes the lookup 15 times faster (`benches/recipe_lookup.rs`).
    pub fn get_item_for(&self, craft_slots: &CraftingContainer) -> Option<ItemStack> {
        let stacks = craft_slots.stack_count();
        self.recipes
            .iter()
            .zip(&self.stacks)
            .find(|(r, n)| **n == stacks && r.matches(craft_slots))
            .map(|(r, _)| r.assemble(craft_slots))
    }

    /// `getRecipes()`.
    pub fn get_recipes(&self) -> &[Box<dyn Recipe>] {
        &self.recipes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(w: i32, cells: &[Option<(i32, i32)>]) -> CraftingContainer {
        CraftingContainer::of(w, w, cells.iter().map(|c| c.map(|(id, aux)| ItemStack::new(id, 1, aux))))
    }

    #[test]
    fn the_recipes_and_their_order() {
        let recipes = Recipes::get_instance().get_recipes();
        assert_eq!(recipes.len(), 151);
        // Shaped first, the larger first; the shapeless after.
        let first_shapeless = recipes.iter().position(|r| r.is_shapeless()).unwrap();
        assert!(recipes[first_shapeless..].iter().all(|r| r.is_shapeless()));
        assert!(recipes[..first_shapeless].windows(2).all(|w| w[0].size() >= w[1].size()));
    }

    #[test]
    fn lookups() {
        let recipes = Recipes::get_instance();
        let log = Some((tile::TREE_TRUNK, 2));
        let planks = recipes.get_item_for(&grid(2, &[None, None, None, log])).unwrap();
        assert_eq!((planks.id, planks.count, planks.get_aux_value()), (tile::WOOD, 4, 0));
        // A stone hoe, and the same mirrored; with one more stack it is nothing.
        let (c, s) = (Some((tile::STONE_BRICK, 0)), Some((item::STICK, 0)));
        let hoe = [c, c, None, None, s, None, None, s, None];
        let mirrored = [None, c, c, None, s, None, None, s, None];
        assert_eq!(recipes.get_item_for(&grid(3, &hoe)).unwrap().id, item::HOE_STONE);
        assert_eq!(recipes.get_item_for(&grid(3, &mirrored)).unwrap().id, item::HOE_STONE);
        let mut more = hoe;
        more[8] = s;
        assert!(recipes.get_item_for(&grid(3, &more)).is_none());
        assert!(recipes.get_item_for(&grid(3, &[None; 9])).is_none());
    }
}
