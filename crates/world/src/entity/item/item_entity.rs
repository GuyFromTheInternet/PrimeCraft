//! `world.entity.item.ItemEntity`: a stack of items lying in the world, picked up by a player who touches it once its
//! throw delay is over. It despawns after 6000 ticks and burns in fire and lava.

use crate::block::blocks;
use crate::entity::EntityKind;
use crate::entity::entity::{self, Entity, EntityBase, Source, entity_check_in_tile, play_sound};
use crate::entity::player::{Player, PlayerStat};
use crate::ids::{block as tile, item as item_id};
use crate::item::ItemStack;
use crate::level::Level;
use crate::material;
use pc_core::{mth, randoms};
use pc_nbt::CompoundTag;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct ItemEntity {
    pub entity: EntityBase,
    pub item: ItemStack,
    /// Its own `tickCount`, which hid `Entity`'s in Java; both count.
    pub item_tick_count: i32,
    pub age: i32,
    /// Ticks before a player may pick it up.
    pub throw_time: i32,
    pub health: i32,
    pub bob_offs: f32,
}

crate::entity_deref!(ItemEntity, entity, EntityBase);

impl ItemEntity {
    /// `new ItemEntity(level, x, y, z, item)`: a quarter-block box, a random spin, and a small random hop.
    pub fn new(level: &Level, x: f64, y: f64, z: f64, item: ItemStack) -> Self {
        let mut e = Self::empty(level);
        e.entity.set_pos(x, y, z);
        e.item = item;
        e.entity.y_rot = (randoms::random() * 360.0) as f32;
        e.entity.xd = (randoms::random() * 0.2f32 as f64 - 0.1f32 as f64) as f32 as f64;
        e.entity.yd = 0.2f32 as f64;
        e.entity.zd = (randoms::random() * 0.2f32 as f64 - 0.1f32 as f64) as f32 as f64;
        e
    }

    /// `new ItemEntity(level)`, for loading: no item until its data is read.
    pub fn empty(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        let bob_offs = (randoms::random() * std::f64::consts::PI * 2.0) as f32;
        entity.set_size(0.25, 0.25);
        entity.height_offset = entity.bb_height / 2.0;
        ItemEntity {
            entity,
            item: ItemStack::new(0, 0, 0),
            item_tick_count: 0,
            age: 0,
            throw_time: 0,
            health: 5,
            bob_offs,
        }
    }
}

impl Entity for ItemEntity {
    crate::entity_common!(EntityKind::Item);

    fn tick(&mut self, level: &mut Level) {
        entity::entity_tick(self, level);
        if self.throw_time > 0 {
            self.throw_time -= 1;
        }
        let b = &mut self.entity;
        b.xo = b.x;
        b.yo = b.y;
        b.zo = b.z;
        b.yd -= 0.04f32 as f64;
        let here = level.get_material(mth::floor_f64(b.x), mth::floor_f64(b.y), mth::floor_f64(b.z));
        if here == &material::LAVA {
            b.yd = 0.2f32 as f64;
            b.xd = ((b.random.next_float() - b.random.next_float()) * 0.2) as f64;
            b.zd = ((b.random.next_float() - b.random.next_float()) * 0.2) as f64;
            let pitch = 2.0 + b.random.next_float() * 0.4;
            play_sound(level, b, "random.fizz", 0.4, pitch);
        }
        let (x, y, z) = (b.x, (b.bb.y0 + b.bb.y1) / 2.0, b.z);
        entity_check_in_tile(b, level, x, y, z);
        let (xd, yd, zd) = (b.xd, b.yd, b.zd);
        self.move_(level, xd, yd, zd);
        let b = &mut self.entity;
        let mut friction = 0.98f32;
        if b.on_ground {
            friction = 0.58800006;
            let t = level.get_tile(mth::floor_f64(b.x), mth::floor_f64(b.bb.y0) - 1, mth::floor_f64(b.z));
            if t > 0 {
                friction = blocks().block(t).props().friction * 0.98;
            }
        }
        b.xd *= friction as f64;
        b.yd *= 0.98f32 as f64;
        b.zd *= friction as f64;
        if b.on_ground {
            b.yd *= -0.5;
        }
        self.item_tick_count += 1;
        self.age += 1;
        if self.age >= 6000 {
            self.remove(level);
        }
    }

    fn make_step_sound(&self) -> bool {
        false
    }

    /// Its whole box, not shrunk as other entities' is.
    fn is_in_water(&mut self, level: &mut Level) -> bool {
        let bb = self.bb;
        level.check_and_handle_water(&bb, &material::WATER, self)
    }

    /// Fire hurts it even if it is fire-immune.
    fn burn(&mut self, level: &mut Level, dmg: i32) {
        self.hurt(level, Source::None, dmg);
    }

    fn hurt(&mut self, level: &mut Level, source: Source<'_>, damage: i32) -> bool {
        let _ = source;
        self.mark_hurt();
        self.health -= damage;
        if self.health <= 0 {
            self.remove(level);
        }
        false
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        tag.put_short("Health", self.health as i8 as i16);
        tag.put_short("Age", self.age as i16);
        let mut item = CompoundTag::new();
        self.item.save(&mut item);
        tag.put_compound("Item", item);
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        self.health = tag.get_short("Health") as i32 & 255;
        self.age = tag.get_short("Age") as i32;
        self.item = ItemStack::from_tag(tag.get_compound("Item"));
    }

    /// A player picks up what fits once the throw delay is over.
    fn player_touch(&mut self, level: &mut Level, player: &mut dyn Player) {
        if level.is_online {
            return;
        }
        let org_count = self.item.count;
        if self.throw_time == 0 && player.player_mut().inventory.add(&mut self.item) {
            if self.item.id == tile::TREE_TRUNK {
                player.award_stat(PlayerStat::MineWood, 1);
            }
            if self.item.id == item_id::LEATHER {
                player.award_stat(PlayerStat::KillCow, 1);
            }
            let pitch = ((self.random.next_float() - self.random.next_float()) * 0.7 + 1.0) * 2.0;
            play_sound(level, self, "random.pop", 0.2, pitch);
            player.take(level, self.id, org_count);
            if self.item.count <= 0 {
                self.remove(level);
            }
        }
    }
}
