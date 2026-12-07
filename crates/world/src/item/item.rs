//! `world.item.Item`: the [`Item`] trait, [`ItemProps`] and the tool [`Tier`]s.
//!
//! The same split as blocks (see [`crate::block`]): every overridable `Item` method is a trait method with `Item`'s
//! body as its default; an item class is a struct that embeds [`ItemProps`] and overrides what its Java class
//! overrode. Overloads get distinct names (`get_description_id`, `get_description_id_for`). Items hold no changing
//! state: `Item.random` is the level's `item_random`.
//!
//! The behaviour methods (`use_on`, `use_`, `hurt_enemy`, `mine_block` and the rest) are declared with `Item`'s base
//! bodies; each item class overrides its own.

use super::ItemStack;
use crate::block::{Block, Icon, blocks};
use crate::entity::Entity;
use crate::level::Level;
use std::any::Any;

/// What an `Item` constructor and the static chain in `Item` set.
#[derive(Debug, Clone)]
pub struct ItemProps {
    /// `256 + n` for `new Item(n)`; block items have their block's id.
    pub id: i32,
    pub max_stack_size: i32,
    pub max_damage: i32,
    pub hand_equipped: bool,
    pub is_stacked_by_data: bool,
    /// The id of `craftingRemainingItem`, what stays in the grid after crafting (the bucket of a milk bucket).
    pub crafting_remaining_item: Option<i32>,
    pub texture_name: Option<&'static str>,
    /// `"item." + name`, or `None` where Java left it null.
    pub description_id: Option<String>,
}

impl ItemProps {
    /// `new Item(n)`: id `256 + n`, stacks of 64, no damage.
    pub fn new(n: i32) -> Self {
        ItemProps {
            id: 256 + n,
            max_stack_size: 64,
            max_damage: 0,
            hand_equipped: false,
            is_stacked_by_data: false,
            crafting_remaining_item: None,
            texture_name: None,
            description_id: None,
        }
    }

    pub fn set_max_stack_size(mut self, max: i32) -> Self {
        self.max_stack_size = max;
        self
    }

    pub fn set_texture_name(mut self, name: &'static str) -> Self {
        self.texture_name = Some(name);
        self
    }

    pub fn set_stacked_by_data(mut self, is_stacked_by_data: bool) -> Self {
        self.is_stacked_by_data = is_stacked_by_data;
        self
    }

    pub fn set_max_damage(mut self, max_damage: i32) -> Self {
        self.max_damage = max_damage;
        self
    }

    pub fn hand_equipped(mut self) -> Self {
        self.hand_equipped = true;
        self
    }

    pub fn set_description_id(mut self, id: &str) -> Self {
        self.description_id = Some(format!("item.{id}"));
        self
    }

    /// Java threw an `IllegalArgumentException` for an item that stacks; so does this, as a panic at start-up.
    pub fn set_crafting_remaining_item(mut self, id: i32) -> Self {
        assert!(self.max_stack_size <= 1, "Max stack size must be 1 for items with crafting results");
        self.crafting_remaining_item = Some(id);
        self
    }

    /// `this.icon` after `registerIcons`: the texture name, or the missing icon.
    pub fn icon(&self) -> Icon {
        match self.texture_name {
            Some(name) => Icon::new(name),
            None => Icon::MISSING,
        }
    }
}

/// `Item.Tier`: the material of a tool.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Tier {
    Wood,
    Stone,
    Iron,
    Emerald,
    Gold,
}

impl Tier {
    /// `getLevel()`: what it can harvest, 0 (wood, gold) to 3 (diamond).
    pub const fn get_level(self) -> i32 {
        match self {
            Tier::Wood | Tier::Gold => 0,
            Tier::Stone => 1,
            Tier::Iron => 2,
            Tier::Emerald => 3,
        }
    }

    pub const fn get_uses(self) -> i32 {
        match self {
            Tier::Wood => 59,
            Tier::Stone => 131,
            Tier::Iron => 250,
            Tier::Emerald => 1561,
            Tier::Gold => 32,
        }
    }

    pub const fn get_speed(self) -> f32 {
        match self {
            Tier::Wood => 2.0,
            Tier::Stone => 4.0,
            Tier::Iron => 6.0,
            Tier::Emerald => 8.0,
            Tier::Gold => 12.0,
        }
    }

    pub const fn get_attack_damage_bonus(self) -> i32 {
        match self {
            Tier::Wood | Tier::Gold => 0,
            Tier::Stone => 1,
            Tier::Iron => 2,
            Tier::Emerald => 3,
        }
    }
}

/// `Item`'s virtual methods. See the module docs.
pub trait Item: Any + Send + Sync {
    fn props(&self) -> &ItemProps;

    /// For the registry's builders only.
    fn props_mut(&mut self) -> &mut ItemProps;

    fn as_any(&self) -> &dyn Any;

    // ---- Properties ---------------------------------------------------------------------------------------------

    /// `getIcon(auxValue)`: the texture the item is drawn with, in the item atlas unless [`Item::has_block_icon`].
    fn get_icon(&self, aux_value: i32) -> Icon {
        let _ = aux_value;
        self.props().icon()
    }

    /// Whether [`Item::get_icon`] names a block texture.
    fn has_block_icon(&self) -> bool {
        false
    }

    /// The data a block placed from this item gets.
    fn get_level_data_for_aux_value(&self, aux_value: i32) -> i32 {
        let _ = aux_value;
        0
    }

    /// `getDescriptionId()`.
    fn get_description_id(&self) -> Option<String> {
        self.props().description_id.clone()
    }

    /// `getDescriptionId(ItemInstance)`. `Item`'s returns the field, not `getDescriptionId()`.
    fn get_description_id_for(&self, stack: &ItemStack) -> Option<String> {
        let _ = stack;
        self.props().description_id.clone()
    }

    fn is_hand_equipped(&self) -> bool {
        self.props().hand_equipped
    }

    /// Drawn mirrored in the hand (the fishing rod).
    fn is_mirrored_art(&self) -> bool {
        false
    }

    fn get_color(&self, data: i32) -> i32 {
        let _ = data;
        16777215
    }

    fn get_destroy_speed(&self, stack: &ItemStack, block: &dyn Block) -> f32 {
        let _ = (stack, block);
        1.0
    }

    /// Whether it harvests blocks a hand cannot.
    fn can_destroy_special(&self, block: &dyn Block) -> bool {
        let _ = block;
        false
    }

    fn get_attack_damage(&self, entity: Option<&dyn Entity>) -> i32 {
        let _ = entity;
        1
    }

    // ---- Behaviour: each item class overrides its own --------------------------------------------------------------

    /// `useOn`: used on a block face. Returns whether it did something.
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
        let _ = (stack, player, level, x, y, z, face);
        false
    }

    /// `use`: used in the air. Returns the stack that takes its place (Java returned the same object, or a new one).
    fn use_(&self, stack: ItemStack, level: &mut Level, player: &mut dyn Entity) -> ItemStack {
        let _ = (level, player);
        stack
    }

    fn hurt_enemy(&self, stack: &mut ItemStack, mob: &mut dyn Entity, attacker: &mut dyn Entity) -> bool {
        let _ = (stack, mob, attacker);
        false
    }

    fn mine_block(&self, stack: &mut ItemStack, tile: i32, x: i32, y: i32, z: i32, attacker: &mut dyn Entity) -> bool {
        let _ = (stack, tile, x, y, z, attacker);
        false
    }

    fn interact_enemy(&self, stack: &mut ItemStack, mob: &mut dyn Entity) {
        let _ = (stack, mob);
    }

    fn tick_in_inventory(
        &self,
        stack: &mut ItemStack,
        level: &mut Level,
        entity: &mut dyn Entity,
        slot: i32,
        selected: bool,
    ) {
        let _ = (stack, level, entity, slot, selected);
    }

    fn crafted(&self, stack: &mut ItemStack, level: &mut Level, player: &mut dyn Entity) {
        let _ = (stack, level, player);
    }
}

impl dyn Item {
    #[inline]
    pub fn id(&self) -> i32 {
        self.props().id
    }

    pub fn get_max_stack_size(&self) -> i32 {
        self.props().max_stack_size
    }

    pub fn get_max_damage(&self) -> i32 {
        self.props().max_damage
    }

    pub fn is_stacked_by_data(&self) -> bool {
        self.props().is_stacked_by_data
    }

    /// Whether it wears out: it has a damage limit and its data is not a kind.
    pub fn can_be_depleted(&self) -> bool {
        self.props().max_damage > 0 && !self.props().is_stacked_by_data
    }

    pub fn get_crafting_remaining_item(&self) -> Option<&'static dyn Item> {
        self.props().crafting_remaining_item.and_then(|id| super::items().get(id))
    }

    pub fn has_crafting_remaining_item(&self) -> bool {
        self.props().crafting_remaining_item.is_some()
    }

    pub fn get_texture_name(&self) -> Option<&'static str> {
        self.props().texture_name
    }

    pub fn downcast_ref<T: Item>(&self) -> Option<&T> {
        self.as_any().downcast_ref::<T>()
    }
}

/// The block with this id, for items that name blocks.
pub(crate) fn block(id: i32) -> &'static dyn Block {
    blocks().block(id)
}

/// Implements [`Item::props`], [`Item::props_mut`] and [`Item::as_any`] for a struct with a `props` field.
macro_rules! item_props {
    () => {
        fn props(&self) -> &$crate::item::ItemProps {
            &self.props
        }

        fn props_mut(&mut self) -> &mut $crate::item::ItemProps {
            &mut self.props
        }

        fn as_any(&self) -> &dyn ::std::any::Any {
            self
        }
    };
}
pub(crate) use item_props;
