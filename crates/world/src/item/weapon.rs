//! `world.item.WeaponItem`: swords. A sword cuts webs fast, wears by one per hit and two per block mined, and hits
//! for `4 + 2 * bonus`.

use super::{Item, ItemProps, ItemStack, Tier, item_props};
use crate::block::Block;
use crate::entity::Entity;
use crate::ids::block as ids;

pub struct WeaponItem {
    props: ItemProps,
    damage: i32,
}

impl WeaponItem {
    /// Stacks of one, with the tier's uses.
    pub fn new(n: i32, tier: Tier) -> Self {
        WeaponItem {
            props: ItemProps::new(n).set_max_stack_size(1).set_max_damage(tier.get_uses()),
            damage: 4 + tier.get_attack_damage_bonus() * 2,
        }
    }
}

impl Item for WeaponItem {
    item_props!();

    fn get_destroy_speed(&self, stack: &ItemStack, block: &dyn Block) -> f32 {
        let _ = stack;
        if block.id() == ids::WEB { 15.0 } else { 1.5 }
    }

    fn hurt_enemy(&self, stack: &mut ItemStack, mob: &mut dyn Entity, attacker: &mut dyn Entity) -> bool {
        let _ = mob;
        stack.hurt(1, Some(attacker));
        true
    }

    fn mine_block(&self, stack: &mut ItemStack, tile: i32, x: i32, y: i32, z: i32, attacker: &mut dyn Entity) -> bool {
        let _ = (tile, x, y, z);
        stack.hurt(2, Some(attacker));
        true
    }

    fn get_attack_damage(&self, entity: Option<&dyn Entity>) -> i32 {
        let _ = entity;
        self.damage
    }

    fn is_hand_equipped(&self) -> bool {
        true
    }

    fn can_destroy_special(&self, block: &dyn Block) -> bool {
        block.id() == ids::WEB
    }
}
