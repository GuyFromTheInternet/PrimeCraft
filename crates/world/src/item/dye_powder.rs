//! `world.item.DyePowderItem`: the sixteen dyes, chosen by aux value (0 ink sac to 15 bone meal). Using them on
//! sheep and plants is WP06's.

use super::{Item, ItemProps, ItemStack, item_props};
use crate::block::Icon;

/// The colours' names in description ids, by aux value. Wool uses them too.
pub const COLOR_DESCS: [&str; 16] = [
    "black",
    "red",
    "green",
    "brown",
    "blue",
    "purple",
    "cyan",
    "silver",
    "gray",
    "pink",
    "lime",
    "yellow",
    "lightBlue",
    "magenta",
    "orange",
    "white",
];

/// The colours as RGB, by aux value. Cyan and silver share a value in b1.7.3.
pub const COLOR_RGB: [i32; 16] = [
    1973019, 11743532, 3887386, 5320730, 2437522, 8073150, 2651799, 2651799, 4408131, 14188952, 4312372, 14602026,
    6719955, 12801229, 15435844, 15790320,
];

/// The texture name suffixes, by aux value.
pub const TEXTURE_COLORS: [&str; 16] = [
    "black",
    "red",
    "green",
    "brown",
    "blue",
    "purple",
    "cyan",
    "silver",
    "gray",
    "pink",
    "lime",
    "yellow",
    "light_blue",
    "magenta",
    "orange",
    "white",
];

pub struct DyePowderItem {
    props: ItemProps,
    /// `registerIcons`: `<texture name>_<colour>` for each aux value. Filled by the registry once the texture name
    /// is set.
    pub(crate) icons: [Icon; 16],
}

impl DyePowderItem {
    /// Stacked by data, no damage.
    pub fn new(n: i32) -> Self {
        DyePowderItem {
            props: ItemProps::new(n).set_stacked_by_data(true).set_max_damage(0),
            icons: [Icon::MISSING; 16],
        }
    }
}

impl Item for DyePowderItem {
    item_props!();

    /// Only the low four bits choose: aux 16 is the ink sac again.
    fn get_icon(&self, aux_value: i32) -> Icon {
        self.icons[(aux_value & 15) as usize]
    }

    /// Java indexed with the whole aux value, and threw past 15; this panics there.
    fn get_description_id_for(&self, stack: &ItemStack) -> Option<String> {
        let base = self.get_description_id();
        Some(format!("{}.{}", base.as_deref().unwrap_or("null"), COLOR_DESCS[stack.get_aux_value() as usize]))
    }
}
