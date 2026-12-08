//! `world.item.FishingRodItem`: the fishing rod, drawn mirrored in the hand, with `<name>_uncast` and `<name>_cast`
//! textures. Used, it casts its hook or reels it in.

use super::{Item, ItemProps, ItemStack, item_props};
use crate::block::Icon;
use crate::entity::Entity;
use crate::entity::projectile::fishing_hook::FishingHook;
use crate::level::Level;

pub struct FishingRodItem {
    props: ItemProps,
    /// `registerIcons`: `<texture name>_uncast`. Filled by the registry once the texture name is set.
    pub(crate) icon: Icon,
    /// `<texture name>_cast`, drawn while the line is out.
    pub(crate) icon_cast: Icon,
}

impl FishingRodItem {
    /// Stacks of one, 64 uses.
    pub fn new(n: i32) -> Self {
        FishingRodItem {
            props: ItemProps::new(n).set_max_damage(64).set_max_stack_size(1),
            icon: Icon::MISSING,
            icon_cast: Icon::MISSING,
        }
    }

    pub fn get_cast_icon(&self) -> Icon {
        self.icon_cast
    }
}

impl Item for FishingRodItem {
    item_props!();

    fn get_icon(&self, aux_value: i32) -> Icon {
        let _ = aux_value;
        self.icon
    }

    fn is_hand_equipped(&self) -> bool {
        true
    }

    fn is_mirrored_art(&self) -> bool {
        true
    }

    /// `use`: with the hook out, reels it in and wears by what that cost; otherwise casts a hook. The arm swings
    /// either way.
    ///
    /// A hook the level no longer has (Java's player kept the object) is let go, and costs nothing.
    fn use_(&self, stack: ItemStack, level: &mut Level, player: &mut dyn Entity) -> ItemStack {
        let mut stack = stack;
        let Some(p) = player.as_player_mut() else { return stack };
        if let Some(hook) = p.player().fishing {
            let dmg = level
                .with_entity(hook, |e, level| e.downcast_mut::<FishingHook>().map(|h| h.retrieve(level, &mut *p)))
                .flatten();
            let dmg = dmg.unwrap_or_else(|| {
                p.player_mut().fishing = None;
                0
            });
            stack.hurt(dmg, Some(p.as_entity_mut()));
            p.player_mut().swing();
        } else {
            let pitch = 0.4 / (level.item_random.next_float() * 0.4 + 0.8);
            level.play_sound_at(p.as_entity(), "random.bow", 0.5, pitch);
            if !level.is_online {
                let hook = FishingHook::new_cast(level, p);
                level.add_entity(Box::new(hook));
            }
            p.player_mut().swing();
        }
        stack
    }
}
