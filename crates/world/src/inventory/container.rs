//! `world.Container`: numbered item slots a menu can show, and [`ContainerRef`], how a menu names a container it does
//! not own (Java: `net.minecraft.world.Container`).
//!
//! Java's menus held references to their containers. Here a menu owns its crafting grid and result, reaches the
//! player's inventory through the player, and names any other container with a [`ContainerRef`]: a block entity by
//! its place, an entity by its id, two of those as one (the double chest), or a container the menu holds itself (the
//! client's stand-ins for the server's). The reference is resolved against the level each time it is used.

use super::compound_container::CompoundContainer;
use crate::block_entity::BlockEntity;
use crate::block_entity::chest::ChestBlockEntity;
use crate::block_entity::dispenser::DispenserBlockEntity;
use crate::block_entity::furnace::FurnaceBlockEntity;
use crate::entity::Entity;
use crate::entity::item::minecart::Minecart;
use crate::item::ItemStack;
use crate::level::{Level, LevelSource};
use pc_core::EntityId;
use std::fmt;

/// `Container`. Java's interface, with three additions:
/// - [`Container::get_item_mut`]: Java changed stacks in place through the reference `getItem` returned;
/// - `still_valid` takes the level, because a chest checks it is still the block entity in its place;
/// - [`Container::get_data`] and [`Container::set_data`]: the furnace's progress, which `FurnaceMenu` reads and the
///   client's furnace menu writes (Java read the furnace's fields).
pub trait Container: Send + Sync {
    /// `getContainerSize`.
    fn get_container_size(&self) -> i32;

    /// `getItem(slot)`.
    fn get_item(&self, slot: i32) -> Option<&ItemStack>;

    /// The stack in a slot, to change in place.
    fn get_item_mut(&mut self, slot: i32) -> Option<&mut ItemStack>;

    /// `removeItem(slot, count)`: up to `count` from the slot.
    fn remove_item(&mut self, slot: i32, count: i32) -> Option<ItemStack>;

    /// `setItem(slot, item)`.
    fn set_item(&mut self, slot: i32, item: Option<ItemStack>);

    /// `getName`.
    fn get_name(&self) -> &str;

    /// `getMaxStackSize`.
    fn get_max_stack_size(&self) -> i32;

    /// `setChanged`.
    fn set_changed(&mut self);

    /// `stillValid(player)`: whether a menu on it may stay open for this player.
    fn still_valid(&self, level: &Level, player: &dyn Entity) -> bool;

    /// The furnace's progress: 0 `tickCount`, 1 `litTime`, 2 `litDuration`. Other containers have none.
    fn get_data(&self, id: i32) -> i32 {
        let _ = id;
        0
    }

    /// Sets what [`Container::get_data`] reads.
    fn set_data(&mut self, id: i32, value: i32) {
        let _ = (id, value);
    }
}

impl fmt::Debug for dyn Container + '_ {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Container({:?}, {})", self.get_name(), self.get_container_size())
    }
}

/// The body every array container's `removeItem` shares: the whole stack when it has `count` or fewer, otherwise
/// `count` split off (and the slot emptied if that left none). Whether it took anything.
pub fn remove_from_slot(slot: &mut Option<ItemStack>, count: i32) -> Option<ItemStack> {
    let stack = slot.as_mut()?;
    if stack.count <= count {
        return slot.take();
    }
    let taken = stack.remove(count);
    if stack.count == 0 {
        *slot = None;
    }
    Some(taken)
}

/// The container side of a block entity: the chest, the furnace and the dispenser.
pub fn block_entity_container(e: &dyn BlockEntity) -> Option<&dyn Container> {
    if let Some(chest) = e.downcast_ref::<ChestBlockEntity>() {
        return Some(chest);
    }
    if let Some(furnace) = e.downcast_ref::<FurnaceBlockEntity>() {
        return Some(furnace);
    }
    e.downcast_ref::<DispenserBlockEntity>().map(|d| d as &dyn Container)
}

/// [`block_entity_container`], to change.
pub fn block_entity_container_mut(e: &mut dyn BlockEntity) -> Option<&mut dyn Container> {
    if e.downcast_ref::<ChestBlockEntity>().is_some() {
        return e.downcast_mut::<ChestBlockEntity>().map(|c| c as &mut dyn Container);
    }
    if e.downcast_ref::<FurnaceBlockEntity>().is_some() {
        return e.downcast_mut::<FurnaceBlockEntity>().map(|f| f as &mut dyn Container);
    }
    e.downcast_mut::<DispenserBlockEntity>().map(|d| d as &mut dyn Container)
}

/// The container side of an entity: the chest minecart.
pub fn entity_container(e: &dyn Entity) -> Option<&dyn Container> {
    e.downcast_ref::<Minecart>().map(|m| m as &dyn Container)
}

/// [`entity_container`], to change.
pub fn entity_container_mut(e: &mut dyn Entity) -> Option<&mut dyn Container> {
    e.downcast_mut::<Minecart>().map(|m| m as &mut dyn Container)
}

/// A container a menu shows that the menu does not own. See the module docs.
///
/// A reference that no longer finds its container (the chest was broken, the minecart left) reads as empty, with no
/// slots, and ignores writes; Java's menu still held the removed object until the next tick closed it
/// (`stillValid`), and what it put there was lost with it.
#[derive(Debug)]
pub enum ContainerRef {
    /// A block entity's container: a chest, a furnace or a dispenser on the server.
    Block { x: i32, y: i32, z: i32 },
    /// An entity's container: a chest minecart.
    Entity(EntityId),
    /// Two containers as one: the double chest (`CompoundContainer`).
    Compound(Box<CompoundContainer>),
    /// A container the menu holds: the client's stand-ins for the server's (a `SimpleContainer` for a chest, a
    /// furnace or dispenser block entity of its own).
    Owned(Box<dyn Container>),
}

impl ContainerRef {
    /// The container, to read.
    fn resolve<'a>(&'a self, level: &'a Level) -> Resolved<'a> {
        match self {
            ContainerRef::Block { x, y, z } => match LevelSource::get_tile_entity(level, *x, *y, *z) {
                Some(e) => block_entity_container(e).map_or(Resolved::Missing, Resolved::One),
                None => Resolved::Missing,
            },
            ContainerRef::Entity(id) => match level.entities.get(*id) {
                Some(e) => entity_container(e).map_or(Resolved::Missing, Resolved::One),
                None => Resolved::Missing,
            },
            ContainerRef::Compound(c) => Resolved::Compound(c),
            ContainerRef::Owned(c) => Resolved::One(&**c),
        }
    }

    /// The container, to change.
    fn resolve_mut<'a>(&'a mut self, level: &'a mut Level) -> ResolvedMut<'a> {
        match self {
            ContainerRef::Block { x, y, z } => match level.get_tile_entity_mut(*x, *y, *z) {
                Some(e) => block_entity_container_mut(e).map_or(ResolvedMut::Missing, ResolvedMut::One),
                None => ResolvedMut::Missing,
            },
            ContainerRef::Entity(id) => match level.entities.get_mut(*id) {
                Some(e) => entity_container_mut(e).map_or(ResolvedMut::Missing, ResolvedMut::One),
                None => ResolvedMut::Missing,
            },
            ContainerRef::Compound(c) => ResolvedMut::Compound(c, level),
            ContainerRef::Owned(c) => ResolvedMut::One(&mut **c),
        }
    }

    /// `getContainerSize`.
    pub fn get_container_size(&self, level: &Level) -> i32 {
        match self.resolve(level) {
            Resolved::One(c) => c.get_container_size(),
            Resolved::Compound(c) => c.get_container_size(level),
            Resolved::Missing => 0,
        }
    }

    /// `getItem(slot)`.
    pub fn get_item<'a>(&'a self, level: &'a Level, slot: i32) -> Option<&'a ItemStack> {
        match self.resolve(level) {
            Resolved::One(c) => c.get_item(slot),
            Resolved::Compound(c) => c.get_item(level, slot),
            Resolved::Missing => None,
        }
    }

    /// The stack in a slot, to change in place.
    pub fn get_item_mut<'a>(&'a mut self, level: &'a mut Level, slot: i32) -> Option<&'a mut ItemStack> {
        match self.resolve_mut(level) {
            ResolvedMut::One(c) => c.get_item_mut(slot),
            ResolvedMut::Compound(c, level) => c.get_item_mut(level, slot),
            ResolvedMut::Missing => None,
        }
    }

    /// `removeItem(slot, count)`.
    pub fn remove_item(&mut self, level: &mut Level, slot: i32, count: i32) -> Option<ItemStack> {
        match self.resolve_mut(level) {
            ResolvedMut::One(c) => c.remove_item(slot, count),
            ResolvedMut::Compound(c, level) => c.remove_item(level, slot, count),
            ResolvedMut::Missing => None,
        }
    }

    /// `setItem(slot, item)`.
    pub fn set_item(&mut self, level: &mut Level, slot: i32, item: Option<ItemStack>) {
        match self.resolve_mut(level) {
            ResolvedMut::One(c) => c.set_item(slot, item),
            ResolvedMut::Compound(c, level) => c.set_item(level, slot, item),
            ResolvedMut::Missing => {}
        }
    }

    /// `getName`. A container that is gone has the empty name.
    pub fn get_name(&self, level: &Level) -> String {
        match self.resolve(level) {
            Resolved::One(c) => c.get_name().to_owned(),
            Resolved::Compound(c) => c.get_name().to_owned(),
            Resolved::Missing => String::new(),
        }
    }

    /// `getMaxStackSize`.
    pub fn get_max_stack_size(&self, level: &Level) -> i32 {
        match self.resolve(level) {
            Resolved::One(c) => c.get_max_stack_size(),
            Resolved::Compound(c) => c.get_max_stack_size(level),
            Resolved::Missing => 64,
        }
    }

    /// `setChanged`.
    pub fn set_changed(&mut self, level: &mut Level) {
        match self.resolve_mut(level) {
            ResolvedMut::One(c) => c.set_changed(),
            ResolvedMut::Compound(c, level) => c.set_changed(level),
            ResolvedMut::Missing => {}
        }
    }

    /// `stillValid(player)`. A container that is gone is not valid, as Java's chest was not once another block entity
    /// (or none) stood in its place.
    pub fn still_valid(&self, level: &Level, player: &dyn Entity) -> bool {
        match self.resolve(level) {
            Resolved::One(c) => c.still_valid(level, player),
            Resolved::Compound(c) => c.still_valid(level, player),
            Resolved::Missing => false,
        }
    }

    /// [`Container::get_data`].
    pub fn get_data(&self, level: &Level, id: i32) -> i32 {
        match self.resolve(level) {
            Resolved::One(c) => c.get_data(id),
            Resolved::Compound(_) | Resolved::Missing => 0,
        }
    }

    /// [`Container::set_data`].
    pub fn set_data(&mut self, level: &mut Level, id: i32, value: i32) {
        if let ResolvedMut::One(c) = self.resolve_mut(level) {
            c.set_data(id, value);
        }
    }
}

enum Resolved<'a> {
    One(&'a dyn Container),
    Compound(&'a CompoundContainer),
    Missing,
}

enum ResolvedMut<'a> {
    One(&'a mut dyn Container),
    Compound(&'a mut CompoundContainer, &'a mut Level),
    Missing,
}
