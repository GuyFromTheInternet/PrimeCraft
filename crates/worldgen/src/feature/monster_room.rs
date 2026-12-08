//! The dungeon (Java: `net.minecraft.world.level.levelgen.feature.MonsterRoomFeature`): a room of cobblestone and
//! mossy cobblestone with a mob spawner and up to two chests of loot.

use super::Feature;
use pc_core::JavaRandom;
use pc_world::block_entity::chest::ChestBlockEntity;
use pc_world::block_entity::mob_spawner::MobSpawnerBlockEntity;
use pc_world::ids::{block, item};
use pc_world::item::ItemStack;
use pc_world::level::Level;

/// `MonsterRoomFeature`.
#[derive(Clone, Copy, Debug, Default)]
pub struct MonsterRoomFeature;

impl Feature for MonsterRoomFeature {
    /// A room 5 or 7 across each way and 4 high inside, where the floor and roof are solid all over and the walls have
    /// 1 to 5 openings two high. Blocks go in with `setTile`, so they update their neighbours.
    fn place(&mut self, level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        let hr = 3;
        let xr = random.next_int_bounded(2) + 2;
        let zr = random.next_int_bounded(2) + 2;
        let mut hole_count = 0;
        for xx in x - xr - 1..=x + xr + 1 {
            for yy in y - 1..=y + hr + 1 {
                for zz in z - zr - 1..=z + zr + 1 {
                    let m = level.get_material(xx, yy, zz);
                    if yy == y - 1 && !m.is_solid() {
                        return false;
                    }
                    if yy == y + hr + 1 && !m.is_solid() {
                        return false;
                    }
                    if (xx == x - xr - 1 || xx == x + xr + 1 || zz == z - zr - 1 || zz == z + zr + 1)
                        && yy == y
                        && level.is_empty_tile(xx, yy, zz)
                        && level.is_empty_tile(xx, yy + 1, zz)
                    {
                        hole_count += 1;
                    }
                }
            }
        }
        if !(1..=5).contains(&hole_count) {
            return false;
        }
        for xx in x - xr - 1..=x + xr + 1 {
            let mut yy = y + hr;
            while yy >= y - 1 {
                for zz in z - zr - 1..=z + zr + 1 {
                    // Inside, or a wall or floor block with nothing solid under it: air. (Java's two branches.)
                    if xx != x - xr - 1
                        && yy != y - 1
                        && zz != z - zr - 1
                        && xx != x + xr + 1
                        && yy != y + hr + 1
                        && zz != z + zr + 1
                        || yy >= 0 && !level.get_material(xx, yy - 1, zz).is_solid()
                    {
                        level.set_tile(xx, yy, zz, 0);
                    } else if level.get_material(xx, yy, zz).is_solid() {
                        if yy == y - 1 && random.next_int_bounded(4) != 0 {
                            level.set_tile(xx, yy, zz, block::MOSS_STONE);
                        } else {
                            level.set_tile(xx, yy, zz, block::STONE_BRICK);
                        }
                    }
                }
                yy -= 1;
            }
        }
        for _ in 0..2 {
            for _ in 0..3 {
                let xc = x + random.next_int_bounded(xr * 2 + 1) - xr;
                let yc = y;
                let zc = z + random.next_int_bounded(zr * 2 + 1) - zr;
                if level.is_empty_tile(xc, yc, zc) {
                    let mut count = 0;
                    if level.get_material(xc - 1, yc, zc).is_solid() {
                        count += 1;
                    }
                    if level.get_material(xc + 1, yc, zc).is_solid() {
                        count += 1;
                    }
                    if level.get_material(xc, yc, zc - 1).is_solid() {
                        count += 1;
                    }
                    if level.get_material(xc, yc, zc + 1).is_solid() {
                        count += 1;
                    }
                    if count == 1 {
                        level.set_tile(xc, yc, zc, block::CHEST);
                        for _ in 0..8 {
                            if let Some(stack) = random_item(random) {
                                put_in_chest(level, random, xc, yc, zc, stack);
                            }
                        }
                        break;
                    }
                }
            }
        }
        level.set_tile(x, y, z, block::MOB_SPAWNER);
        let entity_id = random_entity_id(random);
        if let Some(spawner) =
            level.get_tile_entity_mut(x, y, z).and_then(|e| e.downcast_mut::<MobSpawnerBlockEntity>())
        {
            spawner.set_entity_id(entity_id);
        }
        true
    }
}

/// `chest.setItem(random.nextInt(chest.getContainerSize()), item)`: the slot is drawn after the item. Java's chest
/// told the level it changed at once; here the level hears of it after the stack is in.
fn put_in_chest(level: &mut Level, random: &mut JavaRandom, x: i32, y: i32, z: i32, stack: ItemStack) {
    let Some(chest) = level.get_tile_entity_mut(x, y, z).and_then(|e| e.downcast_mut::<ChestBlockEntity>()) else {
        return;
    };
    let slot = random.next_int_bounded(chest.get_container_size());
    chest.set_item(slot, Some(stack));
    level.tile_entity_changed_at(x, y, z);
}

/// `randomItem(random)`: one of eleven kinds, some of them rare; `None` for an empty draw.
fn random_item(random: &mut JavaRandom) -> Option<ItemStack> {
    let type_ = random.next_int_bounded(11);
    if type_ == 0 {
        Some(ItemStack::new(item::SADDLE, 1, 0))
    } else if type_ == 1 {
        Some(ItemStack::new(item::IRON_INGOT, random.next_int_bounded(4) + 1, 0))
    } else if type_ == 2 {
        Some(ItemStack::new(item::BREAD, 1, 0))
    } else if type_ == 3 {
        Some(ItemStack::new(item::WHEAT, random.next_int_bounded(4) + 1, 0))
    } else if type_ == 4 {
        Some(ItemStack::new(item::SULPHUR, random.next_int_bounded(4) + 1, 0))
    } else if type_ == 5 {
        Some(ItemStack::new(item::STRING, random.next_int_bounded(4) + 1, 0))
    } else if type_ == 6 {
        Some(ItemStack::new(item::BUCKET_EMPTY, 1, 0))
    } else if type_ == 7 && random.next_int_bounded(100) == 0 {
        Some(ItemStack::new(item::APPLE_GOLD, 1, 0))
    } else if type_ == 8 && random.next_int_bounded(2) == 0 {
        Some(ItemStack::new(item::RED_STONE, random.next_int_bounded(4) + 1, 0))
    } else if type_ == 9 && random.next_int_bounded(10) == 0 {
        Some(ItemStack::new(item::RECORD_01 + random.next_int_bounded(2), 1, 0))
    } else if type_ == 10 {
        Some(ItemStack::new(item::DYE_POWDER, 1, 3))
    } else {
        None
    }
}

/// `randomEntityId(random)`: a skeleton, a zombie (twice as likely) or a spider.
fn random_entity_id(random: &mut JavaRandom) -> &'static str {
    match random.next_int_bounded(4) {
        0 => "Skeleton",
        1 | 2 => "Zombie",
        3 => "Spider",
        _ => "",
    }
}
