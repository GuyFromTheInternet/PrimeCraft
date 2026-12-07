//! The things that shine as they move, for [`super::LightVolume`] (Java: `client.renderer.LightSources`): a torch,
//! glowstone or a jack-o'-lantern in a hand or lying on the ground, anything on fire, a ghast's fireball, a lit TNT
//! block, a creeper about to go off, a minecart's burning furnace, a stroke of lightning. Each lights the world round
//! it as a block giving off the same light would.
//!
//! A light comes on and goes off quickly rather than at once (a torch taken in hand, a mob catching fire), and the
//! light of a thing that is gone (an item picked up, a burning mob that died) dies down where it was; only lightning
//! strikes at once.
//!
//! The Java kept the lights coming on and going off in a `HashMap<Integer, Glow>` and listed those of things gone in
//! its iteration order, which decides the order of the lights handed out, and so which of two equally near ones is
//! kept when there are too many. [`Glows`] keeps that order.

use pc_world::block::blocks;
use pc_world::entity::item::{ItemEntity, Minecart, PrimedTnt};
use pc_world::entity::lightning::Lightning;
use pc_world::entity::monster::Creeper;
use pc_world::entity::player::player::player_get_selected_item;
use pc_world::entity::{Entity, EntityKind};
use pc_world::ids::item;
use pc_world::item::ItemStack;
use pc_world::level::Level;
use std::collections::HashMap;

/// Floats a light takes in the list [`LightSources::collect`] fills: x, y, z in the world, then its level, 0 to 15.
pub const STRIDE: usize = 4;
/// How fast a light comes on or goes off, in levels a tick: all the way in three ticks.
const RAMP: f32 = 5.0;

/// An entity's light on its way to how bright it should be.
#[derive(Clone, Copy, Debug, Default)]
struct Glow {
    /// How bright it is now, 0 to 15.
    shown: f32,
    /// The game time it was last brought up to, in ticks.
    time: f64,
    /// Where it was last, for a light dying down after the entity is gone.
    x: f64,
    y: f64,
    z: f64,
    seen: bool,
    /// When it was put in the map, for the map's order.
    put: u64,
}

/// The glows by entity id, listed in the order Java's `HashMap<Integer, Glow>` iterated them: by bucket, the low bits
/// of the spread hash, and within a bucket in the order they were put. The table's capacity grows as Java's did (16,
/// doubled when more than three quarters full) and never shrinks.
#[derive(Debug, Default)]
struct Glows {
    map: HashMap<i32, Glow>,
    capacity: usize,
    puts: u64,
    order: Vec<i32>,
}

impl Glows {
    fn get_mut(&mut self, id: i32) -> Option<&mut Glow> {
        self.map.get_mut(&id)
    }

    fn put(&mut self, id: i32, mut glow: Glow) {
        glow.put = self.puts;
        self.puts += 1;
        if self.capacity == 0 {
            self.capacity = 16;
        }
        if self.map.insert(id, glow).is_none() && self.map.len() > self.capacity * 3 / 4 {
            self.capacity *= 2;
        }
    }

    fn remove(&mut self, id: i32) {
        self.map.remove(&id);
    }

    fn clear(&mut self) {
        self.map.clear();
    }

    /// The ids in Java's iteration order, into `self.order`.
    fn sort(&mut self) {
        self.order.clear();
        self.order.extend(self.map.keys().copied());
        let mask = self.capacity.max(1) as u32 - 1;
        let map = &self.map;
        self.order.sort_by_key(|&id| {
            let h = id as u32;
            ((h ^ (h >> 16)) & mask, map[&id].put)
        });
    }
}

/// See the module documentation.
#[derive(Debug, Default)]
pub struct LightSources {
    found: Vec<f32>,
    order: Vec<i64>,
    glows: Glows,
}

impl LightSources {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts over for another level: no light is coming on or dying down. (The Java did this when `collect` saw
    /// another level; here the light volume does it when it starts over for one.)
    pub fn set_level(&mut self) {
        self.glows.clear();
    }

    /// Finds the lights within reach of the camera and puts the nearest of them, at most `max`, into `out`
    /// ([`STRIDE`] floats each), their levels fading out over the last stretch of the reach so that none comes or goes
    /// at once. Returns how many it put in (`collect`).
    #[allow(clippy::too_many_arguments)]
    pub fn collect(
        &mut self,
        level: &Level,
        a: f32,
        cx: f64,
        cy: f64,
        cz: f64,
        reach: f32,
        fade: f32,
        max: usize,
        out: &mut [f32],
    ) -> usize {
        // b1.7.3's long plus a float is a float.
        let now = (level.get_tick_time() as f32 + a) as f64;
        for glow in self.glows.map.values_mut() {
            glow.seen = false;
        }

        let mut count = 0;
        for &id in &level.entities.order {
            if let Some(e) = level.entities.get(id) {
                count = self.gather(e, a, now, cx, cy, cz, reach, fade, count);
            }
        }
        for e in &level.level_entities {
            count = self.gather(&**e, a, now, cx, cy, cz, reach, fade, count);
        }

        // The lights of what is gone die down where they were.
        self.glows.sort();
        for i in 0..self.glows.order.len() {
            let id = self.glows.order[i];
            let glow = self.glows.get_mut(id).expect("listed just now");
            if glow.seen {
                continue;
            }
            ramp(glow, 0.0, now);
            if glow.shown <= 0.0 {
                self.glows.remove(id);
            } else {
                let (x, y, z, shown) = (glow.x, glow.y, glow.z, glow.shown);
                count = self.add(x, y, z, shown, cx, cy, cz, reach, fade, count);
            }
        }

        if count <= max {
            out[..count * STRIDE].copy_from_slice(&self.found[..count * STRIDE]);
            return count;
        }

        // Too many: keep the nearest.
        self.order.clear();
        for i in 0..count {
            let dx = self.found[i * STRIDE] as f64 - cx;
            let dy = self.found[i * STRIDE + 1] as f64 - cy;
            let dz = self.found[i * STRIDE + 2] as f64 - cz;
            self.order.push(((dx * dx + dy * dy + dz * dz) as i64) << 20 | i as i64);
        }
        self.order.sort_unstable();
        for i in 0..max {
            let which = (self.order[i] & 0xFFFFF) as usize;
            out[i * STRIDE..i * STRIDE + STRIDE].copy_from_slice(&self.found[which * STRIDE..which * STRIDE + STRIDE]);
        }
        max
    }

    #[allow(clippy::too_many_arguments)]
    fn gather(
        &mut self,
        e: &dyn Entity,
        a: f32,
        now: f64,
        cx: f64,
        cy: f64,
        cz: f64,
        reach: f32,
        fade: f32,
        count: usize,
    ) -> usize {
        let target = emission(e, a);
        let id = e.base().id.0;
        if self.glows.get_mut(id).is_none() {
            if target < 1.0 {
                return count;
            }
            self.glows.put(id, Glow { time: now, ..Glow::default() });
        }

        // Where it shines from: a hand's height on a mob or a player, the middle of anything else.
        let b = e.base();
        let x = b.x_old + (b.x - b.x_old) * a as f64;
        let height = if e.kind().is_mob() { 0.6 } else { 0.5 };
        let y = b.y_old + (b.y - b.y_old) * a as f64 - b.height_offset as f64 + b.bb_height as f64 * height;
        let z = b.z_old + (b.z - b.z_old) * a as f64;
        let glow = self.glows.get_mut(id).expect("put above");
        glow.seen = true;
        glow.x = x;
        glow.y = y;
        glow.z = z;
        if e.kind() == EntityKind::Lightning {
            glow.shown = target;
            glow.time = now;
        } else {
            ramp(glow, target, now);
        }

        if glow.shown <= 0.0 && target <= 0.0 {
            self.glows.remove(id);
            return count;
        }

        let shown = glow.shown;
        self.add(x, y, z, shown, cx, cy, cz, reach, fade, count)
    }

    /// Puts a light into the list, if it is within reach, fading over the last stretch of the reach.
    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        x: f64,
        y: f64,
        z: f64,
        level: f32,
        cx: f64,
        cy: f64,
        cz: f64,
        reach: f32,
        fade: f32,
        count: usize,
    ) -> usize {
        let dx = x - cx;
        let dy = y - cy;
        let dz = z - cz;
        let distance = (dx * dx + dy * dy + dz * dz).sqrt();
        if level <= 0.0 || distance >= reach as f64 || y < 0.0 || y >= 128.0 {
            return count;
        }

        let mut level = level;
        if distance > fade as f64 {
            level *= ((reach as f64 - distance) / (reach - fade) as f64) as f32;
        }

        if (count + 1) * STRIDE > self.found.len() {
            let grown = 64.max(self.found.len() * 2);
            self.found.resize(grown, 0.0);
        }

        self.found[count * STRIDE] = x as f32;
        self.found[count * STRIDE + 1] = y as f32;
        self.found[count * STRIDE + 2] = z as f32;
        self.found[count * STRIDE + 3] = level;
        count + 1
    }
}

/// Brings a light up or down toward `target` as far as it goes in the time since it was last, `now` in ticks.
fn ramp(glow: &mut Glow, target: f32, now: f64) {
    let since = now - glow.time;
    glow.time = now;
    if since <= 0.0 {
        return;
    }

    let step = since.min(20.0) as f32 * RAMP;
    glow.shown = if glow.shown < target { target.min(glow.shown + step) } else { target.max(glow.shown - step) };
}

/// How brightly an entity shines, 0 to 15, as a block light level (`emission(Entity, a)`).
pub fn emission(e: &dyn Entity, a: f32) -> f32 {
    let kind = e.kind();
    let mut light: f32 = if e.base().is_on_fire() { 15.0 } else { 0.0 };
    if let Some(player) = e.as_player() {
        light = light.max(item_emission(player_get_selected_item(player).as_ref()));
    } else if let Some(mob) = e.as_mob() {
        light = light.max(item_emission(mob.get_carried_item().as_ref()));
    }

    match kind {
        EntityKind::Item => {
            if let Some(item) = e.as_any().downcast_ref::<ItemEntity>() {
                light = light.max(item_emission(Some(&item.item)));
            }
        }
        EntityKind::Fireball => light = 15.0,
        EntityKind::Lightning => {
            let flashing = e.as_any().downcast_ref::<Lightning>().is_some_and(Lightning::is_flashing);
            light = if flashing { 15.0 } else { 0.0 };
        }
        EntityKind::PrimedTnt => {
            if let Some(tnt) = e.as_any().downcast_ref::<PrimedTnt>() {
                // Brighter as the fuse burns down, and brighter still each time it flashes white.
                let burnt = 1.0 - (tnt.life as f32 - a + 1.0).max(0.0) / 80.0;
                light = light.max(4.0 + 6.0 * burnt + 5.0 * tnt.get_flash(a));
            }
        }
        EntityKind::Creeper => {
            if let Some(creeper) = e.as_any().downcast_ref::<Creeper>() {
                light = light.max(9.0 * creeper.get_swelling(a).min(1.0));
            }
        }
        EntityKind::Minecart => {
            if let Some(cart) = e.as_any().downcast_ref::<Minecart>()
                && cart.type_ == 2
                && cart.fuel > 0
            {
                light = light.max(13.0);
            }
        }
        _ => {}
    }

    light.min(15.0)
}

/// How brightly an item shines, held or dropped: a block by the light it gives off, lava in a bucket fully
/// (`emission(ItemInstance)`).
pub fn item_emission(item: Option<&ItemStack>) -> f32 {
    match item {
        None => 0.0,
        Some(stack) if stack.id < 256 => blocks().light_emission[(stack.id & 255) as usize] as f32,
        Some(stack) if stack.id == item::BUCKET_LAVA => 15.0,
        Some(stack) if stack.id == item::YELLOW_DUST => 8.0,
        Some(_) => 0.0,
    }
}
