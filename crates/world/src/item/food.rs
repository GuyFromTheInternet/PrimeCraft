//! `world.item.FoodItem`: food eaten in one bite, healing by its nutrition.

use super::{Item, ItemProps, ItemStack, item_props};
use crate::entity::Entity;
use crate::level::Level;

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

/// `FoodItem.use`: one is eaten and the player heals by the nutrition.
pub fn food_item_use(nutrition: i32, mut stack: ItemStack, player: &mut dyn Entity) -> ItemStack {
    stack.count -= 1;
    if let Some(mob) = player.as_mob_mut() {
        mob.mob_mut().heal(nutrition);
    }
    stack
}

impl Item for FoodItem {
    item_props!();

    fn use_(&self, stack: ItemStack, level: &mut Level, player: &mut dyn Entity) -> ItemStack {
        let _ = level;
        food_item_use(self.nutrition, stack, player)
    }
}
