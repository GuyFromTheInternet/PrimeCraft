//! `world.item.DiggerItem`: the base of shovels, pickaxes and hatchets. A digger is fast on its own blocks, wears
//! by one per block mined and two per hit, and hits by its base damage plus its tier's bonus.

use super::{ItemProps, ItemStack, Tier};
use crate::block::Block;
use crate::entity::Entity;

/// What `DiggerItem` adds to an item: its tier, its blocks, its speed on them and its attack damage.
#[derive(Debug, Clone)]
pub struct DiggerItem {
    pub tier: Tier,
    /// The block ids it is fast on (Java compared the `Tile` objects; one object per id).
    pub tiles: &'static [i32],
    pub speed: f32,
    pub attack_damage: i32,
}

impl DiggerItem {
    /// The `DiggerItem` constructor: the item's properties and the digger's own fields.
    pub fn new(n: i32, attack_damage: i32, tier: Tier, tiles: &'static [i32]) -> (ItemProps, DiggerItem) {
        let props = ItemProps::new(n).set_max_stack_size(1).set_max_damage(tier.get_uses());
        let digger = DiggerItem {
            tier,
            tiles,
            speed: tier.get_speed(),
            attack_damage: attack_damage + tier.get_attack_damage_bonus(),
        };
        (props, digger)
    }

    pub fn get_destroy_speed(&self, block: &dyn Block) -> f32 {
        if self.tiles.contains(&block.id()) { self.speed } else { 1.0 }
    }

    pub fn hurt_enemy(&self, stack: &mut ItemStack, attacker: &mut dyn Entity) -> bool {
        stack.hurt(2, Some(attacker));
        true
    }

    pub fn mine_block(&self, stack: &mut ItemStack, attacker: &mut dyn Entity) -> bool {
        stack.hurt(1, Some(attacker));
        true
    }
}

/// Implements `DiggerItem`'s overrides for a struct with a `digger: DiggerItem` field.
macro_rules! digger_methods {
    () => {
        fn get_destroy_speed(&self, stack: &$crate::item::ItemStack, block: &dyn $crate::block::Block) -> f32 {
            let _ = stack;
            self.digger.get_destroy_speed(block)
        }

        fn hurt_enemy(
            &self,
            stack: &mut $crate::item::ItemStack,
            mob: &mut dyn $crate::entity::Entity,
            attacker: &mut dyn $crate::entity::Entity,
        ) -> bool {
            let _ = mob;
            self.digger.hurt_enemy(stack, attacker)
        }

        fn mine_block(
            &self,
            stack: &mut $crate::item::ItemStack,
            tile: i32,
            x: i32,
            y: i32,
            z: i32,
            attacker: &mut dyn $crate::entity::Entity,
        ) -> bool {
            let _ = (tile, x, y, z);
            self.digger.mine_block(stack, attacker)
        }

        fn get_attack_damage(&self, entity: Option<&dyn $crate::entity::Entity>) -> i32 {
            let _ = entity;
            self.digger.attack_damage
        }

        fn is_hand_equipped(&self) -> bool {
            true
        }
    };
}
pub(crate) use digger_methods;
