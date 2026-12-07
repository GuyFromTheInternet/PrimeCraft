//! `world.item.RecordingItem`: a music disc, with the name of its recording. Playing it is WP06's.

use super::{Item, ItemProps, item_props};

pub struct RecordingItem {
    props: ItemProps,
    pub recording: &'static str,
}

impl RecordingItem {
    /// Stacks of one.
    pub fn new(n: i32, recording: &'static str) -> Self {
        RecordingItem { props: ItemProps::new(n).set_max_stack_size(1), recording }
    }
}

impl Item for RecordingItem {
    item_props!();
}
