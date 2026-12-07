//! `world.item.DyePowderItem`: the sixteen dyes, chosen by aux value (0 ink sac to 15 bone meal). A dye used on a
//! sheep colours its wool; bone meal grows a sapling or crops at once and scatters grass and flowers over grass.

use super::{Item, ItemProps, ItemStack, item_props};
use crate::block::cloth::ClothBlock;
use crate::block::crop::CropBlock;
use crate::block::sapling::SaplingBlock;
use crate::block::{Icon, blocks};
use crate::entity::Entity;
use crate::entity::animal::sheep::Sheep;
use crate::ids::block as tile;
use crate::level::{Level, LevelSource};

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

    /// `useOn`: bone meal (aux 15) on a sapling grows its tree, on crops ripens them, and on grass scatters tall grass
    /// (and now and then a flower) around: 128 tries, each walking `j / 16` random steps from above the block across
    /// grass with room, drawn from the items' random. In the client's level it only counts as used.
    fn use_on(
        &self,
        stack: &mut ItemStack,
        player: &mut dyn Entity,
        level: &mut Level,
        x: i32,
        y: i32,
        z: i32,
        face: i32,
    ) -> bool {
        let _ = (player, face);
        if stack.get_aux_value() != 15 {
            return false;
        }
        let t = level.get_tile(x, y, z);
        if t == tile::SAPLING {
            if !level.is_online {
                let sapling = blocks().block(tile::SAPLING).downcast_ref::<SaplingBlock>();
                sapling.expect("block 6 is the sapling").grow_tree(level, x, y, z);
                stack.count -= 1;
            }
            return true;
        }
        if t == tile::CROPS {
            if !level.is_online {
                let crops = blocks().block(tile::CROPS).downcast_ref::<CropBlock>();
                crops.expect("block 59 is the crops").grow_crops_to_max(level, x, y, z);
                stack.count -= 1;
            }
            return true;
        }
        if t == tile::GRASS {
            if !level.is_online {
                stack.count -= 1;
                'tries: for j in 0..128 {
                    let mut xx = x;
                    let mut yy = y + 1;
                    let mut zz = z;
                    for _ in 0..j / 16 {
                        let random = &mut level.item_random;
                        xx += random.next_int_bounded(3) - 1;
                        yy += (random.next_int_bounded(3) - 1) * random.next_int_bounded(3) / 2;
                        zz += random.next_int_bounded(3) - 1;
                        if level.get_tile(xx, yy - 1, zz) != tile::GRASS || level.is_solid_tile(xx, yy, zz) {
                            continue 'tries;
                        }
                    }
                    if level.get_tile(xx, yy, zz) == 0 {
                        if level.item_random.next_int_bounded(10) != 0 {
                            level.set_tile_and_data(xx, yy, zz, tile::TALLGRASS, 1);
                        } else if level.item_random.next_int_bounded(3) != 0 {
                            level.set_tile(xx, yy, zz, tile::FLOWER);
                        } else {
                            level.set_tile(xx, yy, zz, tile::ROSE);
                        }
                    }
                }
            }
            return true;
        }
        false
    }

    /// `interactEnemy`: a sheep with its wool takes the dye's colour, if it is another.
    fn interact_enemy(&self, stack: &mut ItemStack, mob: &mut dyn Entity) {
        if let Some(sheep) = mob.downcast_mut::<Sheep>() {
            let new_color = ClothBlock::get_tile_data_for_item_aux_value(stack.get_aux_value());
            if !sheep.is_sheared() && sheep.get_color() != new_color {
                sheep.set_color(new_color);
                stack.count -= 1;
            }
        }
    }
}
