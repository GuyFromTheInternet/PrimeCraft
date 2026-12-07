//! `world.entity.item.Minecart`: a cart that runs on rails. Type 0 carries a rider, type 1 is a chest of 27 slots,
//! type 2 burns coal and pushes itself. Off rails it slides and stops. The chest cart is a `Container`, which a
//! player opens with `Player::open_container`.

use crate::entity::EntityKind;
use crate::entity::entity::{Entity, EntityBase, Source, entity_ride, spawn_at_location};
use crate::entity::item::boat::throw_rider_off;
use crate::entity::item::item_entity::ItemEntity;
use crate::entity::player::Player;
use crate::ids::{block as tile, item};
use crate::inventory::{Container, ContainerRef};
use crate::item::ItemStack;
use crate::level::{Level, LevelSource};
use pc_core::{Aabb, Vec3, mth};
use pc_nbt::{CompoundTag, ListTag};

/// `EXITS`: for each rail shape, the two neighbours (x, y, z) it leads to.
const EXITS: [[[i32; 3]; 2]; 10] = [
    [[0, 0, -1], [0, 0, 1]],
    [[-1, 0, 0], [1, 0, 0]],
    [[-1, -1, 0], [1, 0, 0]],
    [[-1, 0, 0], [1, -1, 0]],
    [[0, 0, -1], [0, -1, 1]],
    [[0, -1, -1], [0, 0, 1]],
    [[0, 0, 1], [1, 0, 0]],
    [[0, 0, 1], [-1, 0, 0]],
    [[0, 0, -1], [-1, 0, 0]],
    [[0, 0, -1], [1, 0, 0]],
];

/// `RailTile.isRailTile(tile)`.
pub fn is_rail_tile(t: i32) -> bool {
    t == tile::RAIL || t == tile::GOLDEN_RAIL || t == tile::DETECTOR_RAIL
}

/// `RailTile.isRailTile(level, x, y, z)`.
pub fn is_rail_at(level: &Level, x: i32, y: i32, z: i32) -> bool {
    is_rail_tile(level.get_tile(x, y, z))
}

/// `RailTile.isStraightOnly` for a rail tile: the powered and detector rails do not curve.
fn is_straight_only(t: i32) -> bool {
    t != tile::RAIL
}

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Minecart {
    pub entity: EntityBase,
    /// The chest's slots: 36 in a new cart, 27 in a loaded one, as in Java.
    pub items: Vec<Option<ItemStack>>,
    pub damage: i32,
    pub hurt_time: i32,
    pub hurt_dir: i32,
    pub flipped: bool,
    /// 0 plain, 1 chest, 2 furnace.
    pub type_: i32,
    pub fuel: i32,
    pub x_push: f64,
    pub z_push: f64,
    pub l_steps: i32,
    pub lx: f64,
    pub ly: f64,
    pub lz: f64,
    pub lyr: f64,
    pub lxr: f64,
    pub lxd: f64,
    pub lyd: f64,
    pub lzd: f64,
}

crate::entity_deref!(Minecart, entity, EntityBase);

impl Minecart {
    /// `new Minecart(level)`, for loading.
    pub fn empty(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.blocks_building = true;
        entity.set_size(0.98, 0.7);
        entity.height_offset = entity.bb_height / 2.0;
        Minecart {
            entity,
            items: vec![None; 36],
            damage: 0,
            hurt_time: 0,
            hurt_dir: 1,
            flipped: false,
            type_: 0,
            fuel: 0,
            x_push: 0.0,
            z_push: 0.0,
            l_steps: 0,
            lx: 0.0,
            ly: 0.0,
            lz: 0.0,
            lyr: 0.0,
            lxr: 0.0,
            lxd: 0.0,
            lyd: 0.0,
            lzd: 0.0,
        }
    }

    /// `new Minecart(level, x, y, z, type)`: placed with its bottom at `y`.
    pub fn new(level: &Level, xo: f64, yo: f64, zo: f64, type_: i32) -> Self {
        let mut cart = Self::empty(level);
        let b = &mut cart.entity;
        let ho = b.height_offset as f64;
        b.set_pos(xo, yo + ho, zo);
        b.xd = 0.0;
        b.yd = 0.0;
        b.zd = 0.0;
        b.xo = xo;
        b.yo = yo;
        b.zo = zo;
        cart.type_ = type_;
        cart
    }

    /// Spills the chest: each stack in random handfuls of 10 to 30 with a random toss. The stacks are left empty, not
    /// cleared, as in Java.
    fn spill_items(&mut self, level: &mut Level) {
        for i in 0..self.get_container_size() {
            let Some(item) = &mut self.items[i as usize] else { continue };
            let b = &mut self.entity;
            let xo = b.random.next_float() * 0.8 + 0.1;
            let yo = b.random.next_float() * 0.8 + 0.1;
            let zo = b.random.next_float() * 0.8 + 0.1;
            while item.count > 0 {
                let mut count = b.random.next_int_bounded(21) + 10;
                if count > item.count {
                    count = item.count;
                }
                item.count -= count;
                let stack = ItemStack::new(item.id, count, item.get_aux_value());
                let mut ie = ItemEntity::new(level, b.x + xo as f64, b.y + yo as f64, b.z + zo as f64, stack);
                let pow = 0.05f32;
                ie.xd = (b.random.next_gaussian() as f32 * pow) as f64;
                ie.yd = (b.random.next_gaussian() as f32 * pow + 0.2) as f64;
                ie.zd = (b.random.next_gaussian() as f32 * pow) as f64;
                level.add_entity(Box::new(ie));
            }
        }
    }

    /// `getPosOffs(x, y, z, offs)`: the point on the rail here `offs` along it, for drawing.
    pub fn get_pos_offs(&self, level: &Level, x: f64, y: f64, z: f64, offs: f64) -> Option<Vec3> {
        let (mut x, mut y, mut z) = (x, y, z);
        let xt = mth::floor_f64(x);
        let mut yt = mth::floor_f64(y);
        let zt = mth::floor_f64(z);
        if is_rail_at(level, xt, yt - 1, zt) {
            yt -= 1;
        }
        let t = level.get_tile(xt, yt, zt);
        if !is_rail_tile(t) {
            return None;
        }
        let mut data = level.get_data(xt, yt, zt);
        if is_straight_only(t) {
            data &= 7;
        }
        y = yt as f64;
        if (2..=5).contains(&data) {
            y = (yt + 1) as f64;
        }
        let exits = EXITS[data as usize];
        let mut x_d = (exits[1][0] - exits[0][0]) as f64;
        let mut z_d = (exits[1][2] - exits[0][2]) as f64;
        let dd = (x_d * x_d + z_d * z_d).sqrt();
        x_d /= dd;
        z_d /= dd;
        x += x_d * offs;
        z += z_d * offs;
        if exits[0][1] != 0 && mth::floor_f64(x) - xt == exits[0][0] && mth::floor_f64(z) - zt == exits[0][2] {
            y += exits[0][1] as f64;
        } else if exits[1][1] != 0 && mth::floor_f64(x) - xt == exits[1][0] && mth::floor_f64(z) - zt == exits[1][2] {
            y += exits[1][1] as f64;
        }
        self.get_pos(level, x, y, z)
    }

    /// `getPos(x, y, z)`: the point on the rail here nearest the place, or none off rails.
    pub fn get_pos(&self, level: &Level, x: f64, y: f64, z: f64) -> Option<Vec3> {
        let xt = mth::floor_f64(x);
        let mut yt = mth::floor_f64(y);
        let zt = mth::floor_f64(z);
        if is_rail_at(level, xt, yt - 1, zt) {
            yt -= 1;
        }
        let t = level.get_tile(xt, yt, zt);
        if !is_rail_tile(t) {
            return None;
        }
        let mut data = level.get_data(xt, yt, zt);
        if is_straight_only(t) {
            data &= 7;
        }
        let exits = EXITS[data as usize];
        let x0 = xt as f64 + 0.5 + exits[0][0] as f64 * 0.5;
        let y0 = yt as f64 + 0.5 + exits[0][1] as f64 * 0.5;
        let z0 = zt as f64 + 0.5 + exits[0][2] as f64 * 0.5;
        let x1 = xt as f64 + 0.5 + exits[1][0] as f64 * 0.5;
        let y1 = yt as f64 + 0.5 + exits[1][1] as f64 * 0.5;
        let z1 = zt as f64 + 0.5 + exits[1][2] as f64 * 0.5;
        let x_d = x1 - x0;
        let y_d = (y1 - y0) * 2.0;
        let z_d = z1 - z0;
        // Java set x (or z) to the rail's middle here too, then overwrote it.
        let progress = if x_d == 0.0 {
            z - zt as f64
        } else if z_d == 0.0 {
            x - xt as f64
        } else {
            let xx = x - x0;
            let zz = z - z0;
            (xx * x_d + zz * z_d) * 2.0
        };
        let x = x0 + x_d * progress;
        let mut y = y0 + y_d * progress;
        let z = z0 + z_d * progress;
        if y_d < 0.0 {
            y += 1.0;
        }
        if y_d > 0.0 {
            y += 0.5;
        }
        Some(Vec3::new(x, y, z))
    }

    /// `getContainerSize`.
    pub fn get_container_size(&self) -> i32 {
        27
    }

    /// `getItem(slot)`.
    pub fn get_item(&self, slot: i32) -> Option<&ItemStack> {
        self.items[slot as usize].as_ref()
    }

    /// `removeItem(slot, count)`: takes up to `count` from a slot.
    pub fn remove_item(&mut self, slot: i32, count: i32) -> Option<ItemStack> {
        let s = &mut self.items[slot as usize];
        let stack = s.as_mut()?;
        if stack.count <= count {
            return s.take();
        }
        let taken = stack.remove(count);
        if stack.count == 0 {
            *s = None;
        }
        Some(taken)
    }

    /// `setItem(slot, item)`.
    pub fn set_item(&mut self, slot: i32, item: Option<ItemStack>) {
        let max = self.get_max_stack_size();
        self.items[slot as usize] = item.map(|mut i| {
            if i.count > max {
                i.count = max;
            }
            i
        });
    }

    /// `getName`.
    pub fn get_name(&self) -> &'static str {
        "Minecart"
    }

    /// `getMaxStackSize`.
    pub fn get_max_stack_size(&self) -> i32 {
        64
    }

    /// `setChanged`: nothing to do.
    pub fn set_changed(&mut self) {}

    /// `stillValid(player)`: within 8 blocks and not gone.
    pub fn still_valid(&self, player: &EntityBase) -> bool {
        !self.removed && !(player.distance_to_sqr(&self.entity) > 64.0)
    }
}

impl Entity for Minecart {
    crate::entity_common!(EntityKind::Minecart);

    fn make_step_sound(&self) -> bool {
        false
    }

    fn get_collide_against_box(&self, other: &dyn Entity) -> Option<Aabb> {
        Some(other.base().bb)
    }

    fn get_collide_box(&self) -> Option<Aabb> {
        None
    }

    fn is_pushable(&self) -> bool {
        true
    }

    fn get_ride_height(&self) -> f64 {
        self.bb_height as f64 * 0.0 - 0.3f32 as f64
    }

    fn hurt(&mut self, level: &mut Level, source: Source<'_>, dmg: i32) -> bool {
        let _ = source;
        if level.is_online || self.removed {
            return true;
        }
        self.hurt_dir = -self.hurt_dir;
        self.hurt_time = 10;
        self.mark_hurt();
        self.damage += dmg * 10;
        if self.damage > 40 {
            throw_rider_off(self, level);
            self.remove(level);
            spawn_at_location(level, self, item::MINECART, 1, 0.0);
            if self.type_ == 1 {
                // remove() has spilled the chest already; this goes over the emptied stacks again, drawing the same
                // three randoms for each, as Java did.
                self.spill_items(level);
                spawn_at_location(level, self, tile::CHEST, 1, 0.0);
            } else if self.type_ == 2 {
                spawn_at_location(level, self, tile::FURNACE, 1, 0.0);
            }
        }
        true
    }

    fn animate_hurt(&mut self) {
        self.hurt_dir = -self.hurt_dir;
        self.hurt_time = 10;
        self.damage += self.damage * 10;
    }

    fn is_pickable(&self) -> bool {
        !self.removed
    }

    /// Spills the chest, then goes.
    fn remove(&mut self, level: &mut Level) {
        self.spill_items(level);
        self.entity.removed = true;
    }

    fn tick(&mut self, level: &mut Level) {
        if self.hurt_time > 0 {
            self.hurt_time -= 1;
        }
        if self.damage > 0 {
            self.damage -= 1;
        }
        if level.is_online && self.l_steps > 0 {
            let b = &mut self.entity;
            let steps = self.l_steps as f64;
            let x = b.x + (self.lx - b.x) / steps;
            let y = b.y + (self.ly - b.y) / steps;
            let z = b.z + (self.lz - b.z) / steps;
            let mut yrd = self.lyr - b.y_rot as f64;
            while yrd < -180.0 {
                yrd += 360.0;
            }
            while yrd >= 180.0 {
                yrd -= 360.0;
            }
            b.y_rot = (b.y_rot as f64 + yrd / steps) as f32;
            b.x_rot = (b.x_rot as f64 + (self.lxr - b.x_rot as f64) / steps) as f32;
            self.l_steps -= 1;
            b.set_pos(x, y, z);
            let (yr, xr) = (b.y_rot, b.x_rot);
            b.set_rot(yr, xr);
            return;
        }

        let b = &mut self.entity;
        b.xo = b.x;
        b.yo = b.y;
        b.zo = b.z;
        b.yd -= 0.04f32 as f64;
        let xt = mth::floor_f64(b.x);
        let mut yt = mth::floor_f64(b.y);
        let zt = mth::floor_f64(b.z);
        if is_rail_at(level, xt, yt - 1, zt) {
            yt -= 1;
        }
        let max = 0.4;
        let mut pushing = false;
        let slide = 0.0078125;
        let t = level.get_tile(xt, yt, zt);
        if is_rail_tile(t) {
            self.tick_on_rail(level, xt, yt, zt, t, max, slide, &mut pushing);
        } else {
            let b = &mut self.entity;
            b.xd = b.xd.clamp(-max, max);
            b.zd = b.zd.clamp(-max, max);
            if b.on_ground {
                b.xd *= 0.5;
                b.yd *= 0.5;
                b.zd *= 0.5;
            }
            let (xd, yd, zd) = (b.xd, b.yd, b.zd);
            self.move_(level, xd, yd, zd);
            let b = &mut self.entity;
            if !b.on_ground {
                b.xd *= 0.95f32 as f64;
                b.yd *= 0.95f32 as f64;
                b.zd *= 0.95f32 as f64;
            }
        }

        let b = &mut self.entity;
        b.x_rot = 0.0;
        let x_diff = b.xo - b.x;
        let z_diff = b.zo - b.z;
        if x_diff * x_diff + z_diff * z_diff > 0.001 {
            b.y_rot = (pc_core::java::atan2(z_diff, x_diff) * 180.0 / std::f64::consts::PI) as f32;
            if self.flipped {
                b.y_rot += 180.0;
            }
        }
        let mut y_rot_diff = (b.y_rot - b.y_rot_o) as f64;
        while y_rot_diff >= 180.0 {
            y_rot_diff -= 360.0;
        }
        while y_rot_diff < -180.0 {
            y_rot_diff += 360.0;
        }
        if y_rot_diff < -170.0 || y_rot_diff >= 170.0 {
            b.y_rot += 180.0;
            self.flipped = !self.flipped;
        }
        let (yr, xr) = (b.y_rot, b.x_rot);
        b.set_rot(yr, xr);

        let search = b.bb.grow(0.2f32 as f64, 0.0, 0.2f32 as f64);
        let (me, rider) = (b.id, b.rider);
        crate::level::with_entity_query(|entities| {
            level.get_entities_into(Some(me), &search, entities);
            for &id in entities.iter() {
                let pushable =
                    level.entities.get(id).is_some_and(|e| e.is_pushable() && e.kind() == EntityKind::Minecart);
                if Some(id) != rider && pushable {
                    level.with_entity(id, |e, level| e.push_entity(level, self));
                }
            }
        });

        if self.rider.is_some_and(|r| crate::entity::entity::is_removed(level, r)) {
            self.entity.rider = None;
        }

        if pushing && self.entity.random.next_int_bounded(4) == 0 {
            self.fuel -= 1;
            if self.fuel < 0 {
                self.x_push = 0.0;
                self.z_push = 0.0;
            }
            level.add_particle("largesmoke", self.x, self.y + 0.8, self.z, 0.0, 0.0, 0.0);
        }
    }

    /// Pushes another entity off, or a cart on; a moving plain cart picks up a mob it meets.
    fn push_entity(&mut self, level: &mut Level, e: &mut dyn Entity) {
        if level.is_online || Some(e.base().id) == self.rider {
            return;
        }
        if e.as_mob().is_some()
            && !e.is_player()
            && self.type_ == 0
            && self.xd * self.xd + self.zd * self.zd > 0.01
            && self.rider.is_none()
            && e.base().riding.is_none()
        {
            entity_ride(level, e, Some(self.as_entity_mut()));
        }
        let eb = e.base();
        let mut xa = eb.x - self.x;
        let mut za = eb.z - self.z;
        let mut dd = xa * xa + za * za;
        if !(dd >= 1.0e-4f32 as f64) {
            return;
        }
        dd = mth::sqrt_f64(dd) as f64;
        xa /= dd;
        za /= dd;
        let mut pow = 1.0 / dd;
        if pow > 1.0 {
            pow = 1.0;
        }
        xa *= pow;
        za *= pow;
        xa *= 0.1f32 as f64;
        za *= 0.1f32 as f64;
        xa *= (1.0 - self.pushthrough) as f64;
        za *= (1.0 - self.pushthrough) as f64;
        xa *= 0.5;
        za *= 0.5;
        if let Some(other_type) = e.downcast_ref::<Minecart>().map(|m| m.type_) {
            let eb = e.base();
            let xo = eb.x - self.x;
            let zo = eb.z - self.z;
            // Java's own slip: the other cart's old x where its x motion belongs.
            let mut dot = xo * eb.zd + zo * eb.xo;
            dot *= dot;
            if dot > 5.0 {
                return;
            }
            let mut xdd = eb.xd + self.xd;
            let mut zdd = eb.zd + self.zd;
            if other_type == 2 && self.type_ != 2 {
                self.entity.xd *= 0.2f32 as f64;
                self.entity.zd *= 0.2f32 as f64;
                let (exd, ezd) = (e.base().xd, e.base().zd);
                self.push(level, exd - xa, 0.0, ezd - za);
                e.base_mut().xd *= 0.7f32 as f64;
                e.base_mut().zd *= 0.7f32 as f64;
            } else if other_type != 2 && self.type_ == 2 {
                e.base_mut().xd *= 0.2f32 as f64;
                e.base_mut().zd *= 0.2f32 as f64;
                let (sxd, szd) = (self.xd, self.zd);
                e.push(level, sxd + xa, 0.0, szd + za);
                self.entity.xd *= 0.7f32 as f64;
                self.entity.zd *= 0.7f32 as f64;
            } else {
                xdd /= 2.0;
                zdd /= 2.0;
                self.entity.xd *= 0.2f32 as f64;
                self.entity.zd *= 0.2f32 as f64;
                self.push(level, xdd - xa, 0.0, zdd - za);
                e.base_mut().xd *= 0.2f32 as f64;
                e.base_mut().zd *= 0.2f32 as f64;
                e.push(level, xdd + xa, 0.0, zdd + za);
            }
        } else {
            self.push(level, -xa, 0.0, -za);
            e.push(level, xa / 4.0, 0.0, za / 4.0);
        }
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        tag.put_int("Type", self.type_);
        if self.type_ == 2 {
            tag.put_double("PushX", self.x_push);
            tag.put_double("PushZ", self.z_push);
            tag.put_short("Fuel", self.fuel as i16);
        } else if self.type_ == 1 {
            let mut list = Vec::new();
            for (i, item) in self.items.iter().enumerate() {
                if let Some(item) = item {
                    let mut t = CompoundTag::new();
                    t.put_byte("Slot", i as i8);
                    item.save(&mut t);
                    list.push(t);
                }
            }
            tag.put_list("Items", ListTag::from(list));
        }
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        self.type_ = tag.get_int("Type");
        if self.type_ == 2 {
            self.x_push = tag.get_double("PushX");
            self.z_push = tag.get_double("PushZ");
            self.fuel = tag.get_short("Fuel") as i32;
        } else if self.type_ == 1 {
            self.items = vec![None; self.get_container_size() as usize];
            for t in tag.get_list("Items").compounds() {
                let slot = t.get_byte("Slot") as i32 & 255;
                if slot >= 0 && (slot as usize) < self.items.len() {
                    self.items[slot as usize] = Some(ItemStack::from_tag(t));
                }
            }
        }
    }

    fn interact(&mut self, level: &mut Level, player: &mut dyn Player) -> bool {
        if self.type_ == 0 {
            if let Some(r) = self.rider
                && r != player.base().id
                && level.entities.get(r).is_some_and(|e| e.is_player())
            {
                return true;
            }
            if !level.is_online {
                entity_ride(level, player.as_entity_mut(), Some(self.as_entity_mut()));
            }
        } else if self.type_ == 1 {
            if !level.is_online {
                let at = ContainerRef::Entity(self.entity.id);
                player.open_container(level, self.get_name(), self.get_container_size(), at);
            }
        } else if self.type_ == 2 {
            let inv = &mut player.player_mut().inventory;
            let selected = inv.selected;
            if let Some(item) = inv.items[selected as usize].as_mut()
                && item.id == item::COAL
            {
                item.count -= 1;
                if item.count == 0 {
                    inv.set_item(selected, None);
                }
                self.fuel += 1200;
            }
            let p = player.base();
            self.x_push = self.x - p.x;
            self.z_push = self.z - p.z;
        }
        true
    }

    fn lerp_to(&mut self, level: &Level, x: f64, y: f64, z: f64, y_rot: f32, x_rot: f32, steps: i32) {
        let _ = level;
        self.lx = x;
        self.ly = y;
        self.lz = z;
        self.lyr = y_rot as f64;
        self.lxr = x_rot as f64;
        self.l_steps = steps + 2;
        self.entity.xd = self.lxd;
        self.entity.yd = self.lyd;
        self.entity.zd = self.lzd;
    }

    fn lerp_motion(&mut self, xd: f64, yd: f64, zd: f64) {
        self.lxd = xd;
        self.lyd = yd;
        self.lzd = zd;
        self.entity.xd = xd;
        self.entity.yd = yd;
        self.entity.zd = zd;
    }
}

impl Minecart {
    /// The on-rail half of `tick`.
    #[allow(clippy::too_many_arguments)]
    fn tick_on_rail(
        &mut self,
        level: &mut Level,
        xt: i32,
        yt: i32,
        zt: i32,
        t: i32,
        max: f64,
        slide: f64,
        pushing: &mut bool,
    ) {
        let pos = self.get_pos(level, self.x, self.y, self.z);
        let mut data = level.get_data(xt, yt, zt);
        let b = &mut self.entity;
        b.y = yt as f64;
        let mut powered = false;
        let mut braked = false;
        if t == tile::GOLDEN_RAIL {
            powered = (data & 8) != 0;
            braked = !powered;
        }
        if is_straight_only(t) {
            data &= 7;
        }
        if (2..=5).contains(&data) {
            b.y = (yt + 1) as f64;
        }
        match data {
            2 => b.xd -= slide,
            3 => b.xd += slide,
            4 => b.zd += slide,
            5 => b.zd -= slide,
            _ => {}
        }
        let exits = EXITS[data as usize];
        let mut x_d = (exits[1][0] - exits[0][0]) as f64;
        let mut z_d = (exits[1][2] - exits[0][2]) as f64;
        let dd = (x_d * x_d + z_d * z_d).sqrt();
        let flip = b.xd * x_d + b.zd * z_d;
        if flip < 0.0 {
            x_d = -x_d;
            z_d = -z_d;
        }
        let mut pow = (b.xd * b.xd + b.zd * b.zd).sqrt();
        b.xd = pow * x_d / dd;
        b.zd = pow * z_d / dd;
        if braked {
            let speed = (b.xd * b.xd + b.zd * b.zd).sqrt();
            if speed < 0.03 {
                b.xd *= 0.0;
                b.yd *= 0.0;
                b.zd *= 0.0;
            } else {
                b.xd *= 0.5;
                b.yd *= 0.0;
                b.zd *= 0.5;
            }
        }
        let x0 = xt as f64 + 0.5 + exits[0][0] as f64 * 0.5;
        let z0 = zt as f64 + 0.5 + exits[0][2] as f64 * 0.5;
        let x1 = xt as f64 + 0.5 + exits[1][0] as f64 * 0.5;
        let z1 = zt as f64 + 0.5 + exits[1][2] as f64 * 0.5;
        x_d = x1 - x0;
        z_d = z1 - z0;
        let progress;
        if x_d == 0.0 {
            b.x = xt as f64 + 0.5;
            progress = b.z - zt as f64;
        } else if z_d == 0.0 {
            b.z = zt as f64 + 0.5;
            progress = b.x - xt as f64;
        } else {
            let xx = b.x - x0;
            let zz = b.z - z0;
            progress = (xx * x_d + zz * z_d) * 2.0;
        }
        b.x = x0 + x_d * progress;
        b.z = z0 + z_d * progress;
        let (x, y, z) = (b.x, b.y + b.height_offset as f64, b.z);
        b.set_pos(x, y, z);
        let mut xa = b.xd;
        let mut za = b.zd;
        if b.rider.is_some() {
            xa *= 0.75;
            za *= 0.75;
        }
        xa = xa.clamp(-max, max);
        za = za.clamp(-max, max);
        self.move_(level, xa, 0.0, za);
        let b = &mut self.entity;
        if exits[0][1] != 0 && mth::floor_f64(b.x) - xt == exits[0][0] && mth::floor_f64(b.z) - zt == exits[0][2] {
            let (x, y, z) = (b.x, b.y + exits[0][1] as f64, b.z);
            b.set_pos(x, y, z);
        } else if exits[1][1] != 0 && mth::floor_f64(b.x) - xt == exits[1][0] && mth::floor_f64(b.z) - zt == exits[1][2]
        {
            let (x, y, z) = (b.x, b.y + exits[1][1] as f64, b.z);
            b.set_pos(x, y, z);
        }

        if b.rider.is_some() {
            b.xd *= 0.997f32 as f64;
            b.yd *= 0.0;
            b.zd *= 0.997f32 as f64;
        } else {
            if self.type_ == 2 {
                let sd = mth::sqrt_f64(self.x_push * self.x_push + self.z_push * self.z_push) as f64;
                if sd > 0.01 {
                    *pushing = true;
                    self.x_push /= sd;
                    self.z_push /= sd;
                    let acc = 0.04;
                    b.xd *= 0.8f32 as f64;
                    b.yd *= 0.0;
                    b.zd *= 0.8f32 as f64;
                    b.xd += self.x_push * acc;
                    b.zd += self.z_push * acc;
                } else {
                    b.xd *= 0.9f32 as f64;
                    b.yd *= 0.0;
                    b.zd *= 0.9f32 as f64;
                }
            }
            b.xd *= 0.96f32 as f64;
            b.yd *= 0.0;
            b.zd *= 0.96f32 as f64;
        }

        let new_pos = self.get_pos(level, self.x, self.y, self.z);
        let b = &mut self.entity;
        if let (Some(new_pos), Some(pos)) = (new_pos, pos) {
            let speed = (pos.y - new_pos.y) * 0.05;
            pow = (b.xd * b.xd + b.zd * b.zd).sqrt();
            if pow > 0.0 {
                b.xd = b.xd / pow * (pow + speed);
                b.zd = b.zd / pow * (pow + speed);
            }
            let (x, z) = (b.x, b.z);
            b.set_pos(x, new_pos.y, z);
        }
        let xn = mth::floor_f64(b.x);
        let zn = mth::floor_f64(b.z);
        if xn != xt || zn != zt {
            pow = (b.xd * b.xd + b.zd * b.zd).sqrt();
            b.xd = pow * (xn - xt) as f64;
            b.zd = pow * (zn - zt) as f64;
        }
        if self.type_ == 2 {
            let sd = mth::sqrt_f64(self.x_push * self.x_push + self.z_push * self.z_push) as f64;
            if sd > 0.01 && b.xd * b.xd + b.zd * b.zd > 0.001 {
                self.x_push /= sd;
                self.z_push /= sd;
                if self.x_push * b.xd + self.z_push * b.zd < 0.0 {
                    self.x_push = 0.0;
                    self.z_push = 0.0;
                } else {
                    self.x_push = b.xd;
                    self.z_push = b.zd;
                }
            }
        }
        if powered {
            let speed = (b.xd * b.xd + b.zd * b.zd).sqrt();
            if speed > 0.01 {
                let acc = 0.06;
                b.xd += b.xd / speed * acc;
                b.zd += b.zd / speed * acc;
            } else if data == 1 {
                if level.is_solid_tile(xt - 1, yt, zt) {
                    b.xd = 0.02;
                } else if level.is_solid_tile(xt + 1, yt, zt) {
                    b.xd = -0.02;
                }
            } else if data == 0 {
                if level.is_solid_tile(xt, yt, zt - 1) {
                    b.zd = 0.02;
                } else if level.is_solid_tile(xt, yt, zt + 1) {
                    b.zd = -0.02;
                }
            }
        }
    }
}

/// The chest minecart's `Container` side, through the methods above.
impl Container for Minecart {
    fn get_container_size(&self) -> i32 {
        Minecart::get_container_size(self)
    }

    fn get_item(&self, slot: i32) -> Option<&ItemStack> {
        Minecart::get_item(self, slot)
    }

    fn get_item_mut(&mut self, slot: i32) -> Option<&mut ItemStack> {
        self.items[slot as usize].as_mut()
    }

    fn remove_item(&mut self, slot: i32, count: i32) -> Option<ItemStack> {
        Minecart::remove_item(self, slot, count)
    }

    fn set_item(&mut self, slot: i32, item: Option<ItemStack>) {
        Minecart::set_item(self, slot, item)
    }

    fn get_name(&self) -> &str {
        Minecart::get_name(self)
    }

    fn get_max_stack_size(&self) -> i32 {
        Minecart::get_max_stack_size(self)
    }

    fn set_changed(&mut self) {
        Minecart::set_changed(self)
    }

    fn still_valid(&self, level: &Level, player: &dyn Entity) -> bool {
        let _ = level;
        Minecart::still_valid(self, player.base())
    }
}
