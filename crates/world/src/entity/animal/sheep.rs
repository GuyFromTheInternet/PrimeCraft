//! `world.entity.animal.Sheep`: sheared for 2 to 4 wool of its colour. Data 16 holds the colour (low four bits) and
//! whether it is sheared (bit 16).

use super::animal::animal_base;
use crate::entity::entity::spawn_stack_at_location;
use crate::entity::item::item_entity::ItemEntity;
use crate::entity::mob;
use crate::entity::pathfinder_mob::PathfinderMobBase;
use crate::entity::player::Player;
use crate::entity::{Entity, EntityBase, EntityKind, Mob, PathfinderMob};
use crate::ids::{block as tile, item};
use crate::item::ItemStack;
use crate::level::Level;
use pc_core::JavaRandom;
use pc_nbt::CompoundTag;

/// `Sheep.COLOR`: the wool's tint by colour, for drawing.
pub const COLOR: [[f32; 3]; 16] = [
    [1.0, 1.0, 1.0],
    [0.95, 0.7, 0.2],
    [0.9, 0.5, 0.85],
    [0.6, 0.7, 0.95],
    [0.9, 0.9, 0.2],
    [0.5, 0.8, 0.1],
    [0.95, 0.7, 0.8],
    [0.3, 0.3, 0.3],
    [0.6, 0.6, 0.6],
    [0.3, 0.6, 0.7],
    [0.7, 0.4, 0.9],
    [0.2, 0.4, 0.8],
    [0.5, 0.4, 0.3],
    [0.4, 0.5, 0.2],
    [0.8, 0.3, 0.3],
    [0.1, 0.1, 0.1],
];

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Sheep {
    pub pathfinder: PathfinderMobBase,
}

crate::entity_deref!(Sheep, pathfinder, PathfinderMobBase);

impl Sheep {
    /// `new Sheep(level)`: white and unsheared.
    pub fn new(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.entity_data.define_byte(16, 0);
        let mut p = animal_base(entity);
        p.texture_name = "/mob/sheep.png";
        p.set_size(0.9, 1.3);
        Sheep { pathfinder: p }
    }

    /// `getColor`.
    pub fn get_color(&self) -> i32 {
        self.entity_data.get_byte(16) as i32 & 15
    }

    /// `setColor`.
    pub fn set_color(&mut self, color: i32) {
        let current = self.entity_data.get_byte(16) as i32;
        self.entity_data.set_byte(16, (current & 240 | color & 15) as i8);
    }

    /// `isSheared`.
    pub fn is_sheared(&self) -> bool {
        (self.entity_data.get_byte(16) & 16) != 0
    }

    /// `setSheared`.
    pub fn set_sheared(&mut self, value: bool) {
        let current = self.entity_data.get_byte(16);
        self.entity_data.set_byte(16, if value { current | 16 } else { current & -17 });
    }
}

/// `Sheep.getSheepColor(random)`: the colour a sheep spawns with. Mostly white; black, grey, light grey and brown now
/// and then; pink one time in 500 of the rest.
pub fn get_sheep_color(random: &mut JavaRandom) -> i32 {
    let next_int = random.next_int_bounded(100);
    if next_int < 5 {
        15
    } else if next_int < 10 {
        7
    } else if next_int < 15 {
        8
    } else if next_int < 18 {
        12
    } else if random.next_int_bounded(500) == 0 {
        6
    } else {
        0
    }
}

impl Entity for Sheep {
    crate::entity_common!(EntityKind::Sheep);
    crate::entity_as_pathfinder_mob!();

    /// Shears take 2 to 4 wool off, once; the shears wear. It always returns false, so the player's item acts too.
    fn interact(&mut self, level: &mut Level, player: &mut dyn Player) -> bool {
        let selected = player.player().inventory.selected;
        let holds_shears = player.player().inventory.get_selected().is_some_and(|i| i.id == item::SHEARS);
        if holds_shears && !self.is_sheared() {
            if !level.is_online {
                self.set_sheared(true);
                let count = 2 + self.random.next_int_bounded(3);
                for _ in 0..count {
                    let wool = ItemStack::new(tile::CLOTH, 1, self.get_color());
                    let ie = spawn_stack_at_location(level, self, wool, 1.0);
                    // Java changed the item entity it got back whether or not the level took it.
                    let dy = self.random.next_float() * 0.05;
                    let dx = (self.random.next_float() - self.random.next_float()) * 0.1;
                    let dz = (self.random.next_float() - self.random.next_float()) * 0.1;
                    if let Some(ie) =
                        ie.and_then(|id| level.entities.get_mut(id)).and_then(|e| e.downcast_mut::<ItemEntity>())
                    {
                        ie.yd += dy as f64;
                        ie.xd += dx as f64;
                        ie.zd += dz as f64;
                    }
                }
            }
            // The stack stays in its slot even when worn out; the player's interaction removes it then.
            if let Some(mut shears) = player.player_mut().inventory.items[selected as usize].take() {
                shears.hurt(1, Some(player.as_entity_mut()));
                player.player_mut().inventory.items[selected as usize] = Some(shears);
            }
        }
        false
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        mob::mob_add_additional_save_data(self, tag);
        tag.put_boolean("Sheared", self.is_sheared());
        tag.put_byte("Color", self.get_color() as i8);
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        mob::mob_read_additional_save_data(self, tag);
        self.set_sheared(tag.get_boolean("Sheared"));
        self.set_color(tag.get_byte("Color") as i32);
    }
}

impl Mob for Sheep {
    crate::mob_common!();

    /// One wool of its colour, unless it was sheared.
    fn drop_death_loot(&mut self, level: &mut Level) {
        if !self.is_sheared() {
            let wool = ItemStack::new(tile::CLOTH, 1, self.get_color());
            spawn_stack_at_location(level, self, wool, 0.0);
        }
    }

    fn get_death_loot(&self) -> i32 {
        tile::CLOTH
    }

    fn get_ambient_sound(&mut self) -> Option<&'static str> {
        Some("mob.sheep")
    }

    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("mob.sheep")
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        Some("mob.sheep")
    }
}

impl PathfinderMob for Sheep {
    crate::pathfinder_mob_common!();
}
