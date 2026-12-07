//! `world.item.StackableFoodItem`: food that stacks (the cookie), eaten one at a time.

use super::food::{food_item_use, food_props};
use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::level::Level;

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

    /// `FoodItem.use`.
    fn use_(&self, stack: ItemStack, level: &mut Level, player: &mut dyn Entity) -> ItemStack {
        let _ = level;
        food_item_use(self.nutrition, stack, player)
    }
}
