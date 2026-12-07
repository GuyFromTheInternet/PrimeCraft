//! `world.item.FoodItem`: food eaten in one bite, healing by its nutrition. Eating is WP06's.

use super::{Item, ItemProps, item_props};

pub struct FoodItem {
    props: ItemProps,
    nutrition: i32,
    is_meat: bool,
}

impl FoodItem {
    /// Stacks of one.
    pub fn new(n: i32, nutrition: i32, is_meat: bool) -> Self {
        FoodItem { props: food_props(n), nutrition, is_meat }
    }

    pub fn get_nutrition(&self) -> i32 {
        self.nutrition
    }

    /// Whether wolves eat it.
    pub fn is_meat(&self) -> bool {
        self.is_meat
    }
}

/// The `FoodItem` constructor's properties: stacks of one.
pub fn food_props(n: i32) -> ItemProps {
    ItemProps::new(n).set_max_stack_size(1)
}

impl Item for FoodItem {
    item_props!();
}
