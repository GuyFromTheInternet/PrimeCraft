//! `world.item.BowlFoodItem`: mushroom stew, which leaves its bowl.

use super::food::{food_item_use, food_props};
use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::ids::item;
use crate::level::Level;

pub struct BowlFoodItem {
    props: ItemProps,
    nutrition: i32,
}

impl BowlFoodItem {
    /// A `FoodItem` that is not meat.
    pub fn new(n: i32, nutrition: i32) -> Self {
        BowlFoodItem { props: food_props(n), nutrition }
    }

    pub fn get_nutrition(&self) -> i32 {
        self.nutrition
    }

    pub fn is_meat(&self) -> bool {
        false
    }
}

impl Item for BowlFoodItem {
    item_props!();

    /// `use`: eaten as food, leaving a bowl in its place.
    fn use_(&self, stack: ItemStack, level: &mut Level, player: &mut dyn Entity) -> ItemStack {
        let _ = level;
        food_item_use(self.nutrition, stack, player);
        ItemStack::new(item::BOWL, 1, 0)
    }
}
