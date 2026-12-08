//! The small oak (Java: `net.minecraft.world.level.levelgen.feature.TreeFeature`): a trunk of 4 to 6 and a round
//! crown of leaves, the crown's corners left out at random.

use super::Feature;
use pc_core::JavaRandom;
use pc_world::block::blocks;
use pc_world::ids::block;
use pc_world::level::Level;

/// `TreeFeature`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TreeFeature;

impl Feature for TreeFeature {
    /// Needs air or leaves round the trunk and crown, and grass or dirt under the trunk, which becomes dirt.
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        let tree_height = random.next_int_bounded(3) + 4;
        let mut free = true;
        if y >= 1 && y + tree_height < 128 {
            for yy in y..=y + 1 + tree_height {
                let mut r = 1;
                if yy == y {
                    r = 0;
                }
                if yy >= y + 1 + tree_height - 2 {
                    r = 2;
                }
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
            }
            if !free {
                return false;
            }
            let below_tile = level.get_tile(x, y - 1, z);
            if (below_tile == block::GRASS || below_tile == block::DIRT) && y < 128 - tree_height - 1 {
                level.set_tile_no_update(x, y - 1, z, block::DIRT);
                for height_pos in y - 3 + tree_height..=y + tree_height {
                    let yo = height_pos - (y + tree_height);
                    let offs = 1 - yo / 2;
                    for xx in x - offs..=x + offs {
                        let xo = xx - x;
                        for zz in z - offs..=z + offs {
                            let zo = zz - z;
                            if (xo.abs() != offs || zo.abs() != offs || random.next_int_bounded(2) != 0 && yo != 0)
                                && !blocks().solid[level.get_tile(xx, height_pos, zz) as usize]
                            {
                                level.set_tile_no_update(xx, height_pos, zz, block::LEAVES);
                            }
                        }
                    }
                }
                for hh in 0..tree_height {
                    let t = level.get_tile(x, y + hh, z);
                    if t == 0 || t == block::LEAVES {
                        level.set_tile_no_update(x, y + hh, z, block::TREE_TRUNK);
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
