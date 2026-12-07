//! `world.item.BowlFoodItem`: mushroom stew, which leaves its bowl. Eating is WP06's.

use super::food::food_props;
use super::{Item, ItemProps, item_props};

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
}
