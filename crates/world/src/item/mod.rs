//! `world.item`: the [`Item`] trait and its classes, [`ItemStack`] (Java's `ItemInstance`), and the registry of every
//! item in `Item`'s static order ([`items`]).
//!
//! # The design
//!
//! Items follow blocks (see [`crate::block`]). Every overridable `Item` method is a trait method whose default body
//! is `Item`'s. An item class is a struct that embeds [`ItemProps`] (what its constructor and the static chain set)
//! and overrides what its Java class overrode. Items hold no changing state; `Item.random` belongs to the code that
//! draws from it (WP06).
//!
//! Item ids are `256 + n` for `new Item(n)`, and a block's id for its block item (`TileItem`). [`crate::ids::item`]
//! names them. [`ItemRegistry::get`] is `Item.items[id]`.
//!
//! # For WP06
//!
//! The behaviour methods (`use_on`, `use_`, `hurt_enemy`, `mine_block`, `interact_enemy`, `tick_in_inventory`,
//! `crafted`) keep `Item`'s base bodies here, except where they only wear the stack (diggers, swords, shears): WP06
//! overrides them in the class modules that already exist. A Java method that changed the stack it was given takes
//! `&mut ItemStack`; `use_` takes the stack by value and returns the one that takes its place, which is what Java's
//! callers did with its result.

pub mod armor;
pub mod bed;
pub mod block;
pub mod block_planter;
pub mod boat;
pub mod bow;
pub mod bowl_food;
pub mod bucket;
pub mod cloth_block;
pub mod coal;
pub mod crafting;
pub mod data;
pub mod digger;
pub mod door;
pub mod dye_powder;
pub mod egg;
pub mod fishing_rod;
pub mod flint_and_steel;
pub mod food;
pub mod hatchet;
pub mod hoe;
pub mod item;
pub mod item_stack;
pub mod leaf_block;
pub mod map;
pub mod minecart;
pub mod painting;
pub mod pickaxe;
pub mod piston;
pub mod recording;
pub mod red_stone;
pub mod registry;
pub mod saddle;
pub mod sapling_block;
pub mod seed;
pub mod shears;
pub mod shovel;
pub mod sign;
pub mod snowball;
pub mod stackable_food;
pub mod stone_slab_block;
pub mod tree_block;
pub mod weapon;

pub(crate) use item::item_props;
pub use item::{Item, ItemProps, Tier};
pub use item_stack::ItemStack;
pub use registry::{ItemRegistry, items};
