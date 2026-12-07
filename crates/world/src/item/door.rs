//! `world.item.DoorItem`: places a wooden or iron door, by its material. Placing it is WP06's.

use super::{Item, ItemProps, item_props};
use crate::material::Material;

pub struct DoorItem {
    props: ItemProps,
    pub material: &'static Material,
}

impl DoorItem {
    /// Stacks of one.
    pub fn new(n: i32, material: &'static Material) -> Self {
        DoorItem { props: ItemProps::new(n).set_max_stack_size(1), material }
    }
}

impl Item for DoorItem {
    item_props!();
}
