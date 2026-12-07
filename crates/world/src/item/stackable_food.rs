//! `world.item.StackableFoodItem`: food that stacks (the cookie). Eating is WP06's.

use super::food::food_props;
use super::{Item, ItemProps, item_props};

pub struct StackableFoodItem {
    props: ItemProps,
    nutrition: i32,
    is_meat: bool,
}

impl StackableFoodItem {
    pub fn new(n: i32, nutrition: i32, is_meat: bool, max_stack_size: i32) -> Self {
        StackableFoodItem { props: food_props(n).set_max_stack_size(max_stack_size), nutrition, is_meat }
    }

    pub fn get_nutrition(&self) -> i32 {
        self.nutrition
    }

    pub fn is_meat(&self) -> bool {
        self.is_meat
    }
}

impl Item for StackableFoodItem {
    item_props!();
}
