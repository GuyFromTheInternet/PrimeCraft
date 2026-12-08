//! The spruce (Java: `net.minecraft.world.level.levelgen.feature.SpruceFeature`): a short trunk under rings of spruce
//! leaves (data 1) that widen and narrow down the tree, of the taiga and spruce saplings.

use super::Feature;
use pc_core::JavaRandom;
use pc_world::block::blocks;
use pc_world::ids::block;
use pc_world::level::Level;

/// `SpruceFeature`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SpruceFeature;

impl Feature for SpruceFeature {
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        let tree_height = random.next_int_bounded(4) + 6;
        let trunk_height = 1 + random.next_int_bounded(2);
        let top_height = tree_height - trunk_height;
        let leaf_radius = 2 + random.next_int_bounded(2);
        let mut free = true;
        if y >= 1 && y + tree_height < 128 {
            let mut yy = y;
            while yy <= y + 1 + tree_height && free {
                let r = if yy - y < trunk_height { 0 } else { leaf_radius };
                let mut xx = x - r;
                while xx <= x + r && free {
                    let mut zz = z - r;
                    while zz <= z + r && free {
                        if (0..128).contains(&yy) {
                            let tt = level.get_tile(xx, yy, zz);
                            if tt != 0 && tt != block::LEAVES {
                                free = false;
                            }
                        } else {
                            free = false;
                        }
                        zz += 1;
                    }
                    xx += 1;
                }
                yy += 1;
            }
            if !free {
                return false;
            }
            let below_tile = level.get_tile(x, y - 1, z);
            if (below_tile == block::GRASS || below_tile == block::DIRT) && y < 128 - tree_height - 1 {
                level.set_tile_no_update(x, y - 1, z, block::DIRT);
                let mut current_radius = random.next_int_bounded(2);
                let mut max_radius = 1;
                let mut min_radius = 0;
                for height_pos in 0..=top_height {
                    let yo = y + tree_height - height_pos;
                    for xx in x - current_radius..=x + current_radius {
                        let xo = xx - x;
                        for zz in z - current_radius..=z + current_radius {
                            let zo = zz - z;
                            if (xo.abs() != current_radius || zo.abs() != current_radius || current_radius <= 0)
                                && !blocks().solid[level.get_tile(xx, yo, zz) as usize]
                            {
                                level.set_tile_and_data_no_update(xx, yo, zz, block::LEAVES, 1);
                            }
                        }
                    }
                    if current_radius >= max_radius {
                        current_radius = min_radius;
                        min_radius = 1;
                        max_radius += 1;
                        if max_radius > leaf_radius {
                            max_radius = leaf_radius;
                        }
                    } else {
                        current_radius += 1;
                    }
                }
                let top_offset = random.next_int_bounded(3);
                for hh in 0..tree_height - top_offset {
                    let t = level.get_tile(x, y + hh, z);
                    if t == 0 || t == block::LEAVES {
                        level.set_tile_and_data_no_update(x, y + hh, z, block::TREE_TRUNK, 1);
                    }
                }
                true
            } else {
                false
            }
        } else {
            false
        }
    }
}
