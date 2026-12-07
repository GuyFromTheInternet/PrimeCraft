//! `world.entity.animal.Cow`: milked with a bucket, drops leather.

use super::animal::animal_base;
use crate::entity::pathfinder_mob::PathfinderMobBase;
use crate::entity::player::Player;
use crate::entity::{Entity, EntityBase, EntityKind, Mob, PathfinderMob};
use crate::ids::item;
use crate::item::ItemStack;
use crate::level::Level;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Cow {
    pub pathfinder: PathfinderMobBase,
}

crate::entity_deref!(Cow, pathfinder, PathfinderMobBase);

impl Cow {
    /// `new Cow(level)`.
    pub fn new(level: &Level) -> Self {
        let mut p = animal_base(EntityBase::new(level.next_entity_id()));
        p.texture_name = "/mob/cow.png";
        p.set_size(0.9, 1.3);
        Cow { pathfinder: p }
    }
}

impl Entity for Cow {
    crate::entity_common!(EntityKind::Cow);
    crate::entity_as_pathfinder_mob!();

    /// An empty bucket becomes a bucket of milk.
    fn interact(&mut self, level: &mut Level, player: &mut dyn Player) -> bool {
        let _ = level;
        let inv = &mut player.player_mut().inventory;
        if inv.get_selected().is_some_and(|item| item.id == item::BUCKET_EMPTY) {
            let selected = inv.selected;
            inv.set_item(selected, Some(ItemStack::new(item::MILK, 1, 0)));
            true
        } else {
            false
        }
    }
}

impl Mob for Cow {
    crate::mob_common!();

    fn get_ambient_sound(&mut self) -> Option<&'static str> {
        Some("mob.cow")
    }

    fn get_hurt_sound(&self) -> Option<&'static str> {
        Some("mob.cowhurt")
    }

    fn get_death_sound(&self) -> Option<&'static str> {
        Some("mob.cowhurt")
    }

    fn get_sound_volume(&self) -> f32 {
        0.4
    }

    fn get_death_loot(&self) -> i32 {
        item::LEATHER
    }
}

impl PathfinderMob for Cow {
    crate::pathfinder_mob_common!();
}
