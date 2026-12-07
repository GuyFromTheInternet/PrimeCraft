//! `world.item.FishingRodItem`: the fishing rod, drawn mirrored in the hand, with `<name>_uncast` and `<name>_cast`
//! textures. Casting and reeling in are WP06's.

use super::{Item, ItemProps, item_props};
use crate::block::Icon;

pub struct FishingRodItem {
    props: ItemProps,
    /// `registerIcons`: `<texture name>_uncast`. Filled by the registry once the texture name is set.
    pub(crate) icon: Icon,
    /// `<texture name>_cast`, drawn while the line is out.
    pub(crate) icon_cast: Icon,
}

impl FishingRodItem {
    /// Stacks of one, 64 uses.
    pub fn new(n: i32) -> Self {
        FishingRodItem {
            props: ItemProps::new(n).set_max_damage(64).set_max_stack_size(1),
            icon: Icon::MISSING,
            icon_cast: Icon::MISSING,
        }
    }

    pub fn get_cast_icon(&self) -> Icon {
        self.icon_cast
    }
}

impl Item for FishingRodItem {
    item_props!();

    fn get_icon(&self, aux_value: i32) -> Icon {
        let _ = aux_value;
        self.icon
    }

    fn is_hand_equipped(&self) -> bool {
        true
    }

    fn is_mirrored_art(&self) -> bool {
        true
    }
}
