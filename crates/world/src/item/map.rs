//! `world.item.MapItem`: the map, whose aux value is its saved data's number (`map_<n>`). Held in the hotbar's
//! selected slot it draws the land around its holder into its data; carried anywhere it marks its holder.

use super::data::data_item_props;
use super::item::block;
use super::map_data::MapSavedData;
use super::{Item, ItemProps, ItemStack, item_props};
use crate::chunk::LevelChunk;
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::Level;
use crate::material::material_tint;
use crate::saved_data::{MemorySavedData, SavedData};
use pc_core::mth;

pub struct MapItem {
    props: ItemProps,
}

impl MapItem {
    /// Stacks of one.
    pub fn new(n: i32) -> Self {
        MapItem { props: data_item_props(n).set_max_stack_size(1) }
    }

    /// `getSavedData(mapId, level)` (the client's): the id of the map's data, made blank under the next free number
    /// if the level has none for it.
    pub fn get_saved_data_by_id(map_id: i16, level: &mut Level) -> String {
        let id = format!("map_{map_id}");
        if level.get_saved_data(&id, &MapSavedData::boxed).is_some() {
            return id;
        }
        let next_id = level.get_next_saved_data_id("map");
        let id = format!("map_{next_id}");
        level.set_saved_data(&id, MapSavedData::boxed(&id));
        id
    }

    /// `getSavedData(item, level)`: the id of the stack's map data. A stack whose data the level does not have gets
    /// the next free number and new data, centred on the spawn, at scale 3.
    pub fn get_saved_data(stack: &mut ItemStack, level: &mut Level) -> String {
        let id = format!("map_{}", stack.get_aux_value());
        if level.get_saved_data(&id, &MapSavedData::boxed).is_some() {
            return id;
        }
        stack.set_aux_value(level.get_next_saved_data_id("map"));
        let id = format!("map_{}", stack.get_aux_value());
        let mut data = MapSavedData::new(&id);
        data.x_center = level.info.x_spawn;
        data.z_center = level.info.z_spawn;
        data.scale = 3;
        data.dimension = level.dimension.id as i8;
        data.set_dirty();
        level.set_saved_data(&id, Box::new(data));
        id
    }

    /// Runs `f` on the map data under `id`, with the level free to read: the level's store is taken out for the
    /// call. `None` if the level has no map data under `id`.
    pub fn with_saved_data<R>(
        level: &mut Level,
        id: &str,
        f: impl FnOnce(&mut MapSavedData, &mut Level) -> R,
    ) -> Option<R> {
        let mut store = std::mem::replace(&mut level.saved_data, Box::new(MemorySavedData::default()));
        let data = store.get_saved_data(id, &MapSavedData::boxed).and_then(|d| d.downcast_mut::<MapSavedData>());
        let r = data.map(|data| f(data, level));
        level.saved_data = store;
        r
    }

    /// `getDataPacket(item, level, player)` (the server's): what to send the player about the stack's map next.
    /// WP12 wraps it in an `ItemDataPacket` (the map's item id, the aux value, these bytes).
    pub fn get_data(stack: &mut ItemStack, level: &mut Level, player: &dyn Entity) -> Option<Vec<u8>> {
        let id = Self::get_saved_data(stack, level);
        let player = player.base().id;
        Self::with_saved_data(level, &id, |data, _| data.get_data(player)).flatten()
    }

    /// `drawSurroundings(level, e, data)`: one column in 16 of the circle around the holder, a different one each
    /// tick. Each pixel takes the commonest block at the top of the `scale × scale` columns it covers (looking down
    /// through blocks that do not show on maps), shaded by how its height differs from the pixel north of it, or for
    /// water by its depth. The Nether shows a fixed noise of dirt and stone, out to half the distance.
    ///
    /// A chunk the level does not have reads as empty; Java's server loaded or generated it (WP11). A column of
    /// blocks with nothing that shows down to the bottom of the world stops there; Java read past the chunk's array
    /// and threw.
    pub fn draw_surroundings(level: &Level, e: &dyn Entity, data: &mut MapSavedData) {
        if level.dimension.id != data.dimension as i32 {
            return;
        }
        let w: i32 = 128;
        let h: i32 = 128;
        let scale = 1i32 << data.scale;
        let xo = data.x_center;
        let zo = data.z_center;
        let b = e.base();
        let xc = mth::floor_f64(b.x - xo as f64) / scale + w / 2;
        let zc = mth::floor_f64(b.z - zo as f64) / scale + h / 2;
        let mut r = 128 / scale;
        if level.dimension.has_ceiling {
            r /= 2;
        }
        data.tick_count = data.tick_count.wrapping_add(1);
        let mut count = [0i32; 256];
        for x in xc - r + 1..xc + r {
            if (x & 15) != (data.tick_count & 15) {
                continue;
            }
            let mut y_min = 255;
            let mut y_max = 0;
            let mut ho = 0.0f64;
            for i in zc - r - 1..zc + r {
                if !(x >= 0 && i >= -1 && x < w && i < h) {
                    continue;
                }
                let xd = x - xc;
                let zd = i - zc;
                let edge = xd * xd + zd * zd > (r - 2) * (r - 2);
                let x2 = (xo / scale + x - w / 2).wrapping_mul(scale);
                let z = (zo / scale + i - h / 2).wrapping_mul(scale);
                count.fill(0);
                let chunk = level.get_chunk_at(x2, z);
                let xt = x2 & 15;
                let zt = z & 15;
                let mut water_depth = 0;
                let mut hh = 0.0f64;
                if level.dimension.has_ceiling {
                    let mut ss = x2.wrapping_add(z.wrapping_mul(231871));
                    ss = ss.wrapping_mul(ss).wrapping_mul(31287121).wrapping_add(ss.wrapping_mul(11));
                    if (ss >> 20 & 1) == 0 {
                        count[tile::DIRT as usize] += 10;
                    } else {
                        count[tile::ROCK as usize] += 10;
                    }
                    hh = 100.0;
                } else {
                    for j in 0..scale {
                        for k in 0..scale {
                            let (cx, cz) = (j + xt, k + zt);
                            let mut height = chunk.map_or(0, |c| c.get_heightmap(cx, cz)) + 1;
                            let mut t = 0;
                            if height > 1 {
                                loop {
                                    t = chunk_tile(chunk, cx, height - 1, cz).unwrap_or(0);
                                    let shows = !(t == 0
                                        || height > 0 && t > 0 && block(t).material().tint == &material_tint::AIR);
                                    if shows {
                                        break;
                                    }
                                    height -= 1;
                                    if chunk_tile(chunk, cx, height - 1, cz).is_none() {
                                        t = 0;
                                        break;
                                    }
                                }
                                if t != 0 && block(t).material().is_liquid() {
                                    let mut yt = height - 1;
                                    loop {
                                        let t2 = chunk_tile(chunk, cx, yt, cz).unwrap_or(0);
                                        yt -= 1;
                                        water_depth += 1;
                                        if !(yt > 0 && t2 != 0 && block(t2).material().is_liquid()) {
                                            break;
                                        }
                                    }
                                }
                            }
                            hh += height as f64 / (scale * scale) as f64;
                            count[t as usize] += 1;
                        }
                    }
                }
                water_depth /= scale * scale;
                let mut best = 0;
                let mut best_tile = 0;
                for (j, n) in count.iter().enumerate() {
                    if *n > best {
                        best_tile = j as i32;
                        best = *n;
                    }
                }
                let mut diff = (hh - ho) * 4.0 / (scale + 4) as f64 + (((x + i) & 1) as f64 - 0.5) * 0.4;
                let mut br: i8 = 1;
                if diff > 0.6 {
                    br = 2;
                }
                if diff < -0.6 {
                    br = 0;
                }
                let mut col = 0;
                if best_tile > 0 {
                    let tint = block(best_tile).material().tint;
                    if tint == &material_tint::WATER {
                        diff = water_depth as f64 * 0.1 + ((x + i) & 1) as f64 * 0.2;
                        br = 1;
                        if diff < 0.5 {
                            br = 2;
                        }
                        if diff > 0.9 {
                            br = 0;
                        }
                    }
                    col = tint.id;
                }
                ho = hh;
                if i >= 0 && xd * xd + zd * zd < r * r && (!edge || ((x + i) & 1) != 0) {
                    let index = (x + i * w) as usize;
                    let old = data.colors[index];
                    let color = (col * 4 + br as i32) as u8;
                    if old != color {
                        if y_min > i {
                            y_min = i;
                        }
                        if y_max < i {
                            y_max = i;
                        }
                        data.colors[index] = color;
                    }
                }
            }
            if y_min <= y_max {
                data.set_column_dirty(x, y_min, y_max);
            }
        }
    }
}

/// `chunk.getTile(x, y, z)` as Java read it, from the flat array at `x << 11 | z << 7 | y`: a `y` of 128 or more
/// spills into the next column. `None` where Java's index fell outside the array and threw. A missing chunk is air.
fn chunk_tile(chunk: Option<&LevelChunk>, x: i32, y: i32, z: i32) -> Option<i32> {
    let index = x << 11 | z << 7 | y;
    if !(0..32768).contains(&index) {
        return None;
    }
    Some(chunk.map_or(0, |c| c.get_tile(index >> 11, index & 127, index >> 7 & 15)))
}

impl Item for MapItem {
    item_props!();

    /// `inventoryTick`: in the server's (or a lone player's) level, the holder becomes a viewer and the markers are
    /// renewed; held selected, the map draws.
    fn tick_in_inventory(
        &self,
        stack: &mut ItemStack,
        level: &mut Level,
        entity: &mut dyn Entity,
        slot: i32,
        selected: bool,
    ) {
        let _ = slot;
        if level.is_online {
            return;
        }
        let id = Self::get_saved_data(stack, level);
        let stack = &*stack;
        Self::with_saved_data(level, &id, |data, level| {
            if let Some(player) = entity.as_player() {
                data.update_viewers(player, stack, level);
            }
            if selected {
                Self::draw_surroundings(level, entity, data);
            }
        });
    }

    /// `onCraftedBy`: a new map takes the next number and new data centred where the player stands, at scale 3.
    fn crafted(&self, stack: &mut ItemStack, level: &mut Level, player: &mut dyn Entity) {
        stack.set_aux_value(level.get_next_saved_data_id("map"));
        let id = format!("map_{}", stack.get_aux_value());
        let mut data = MapSavedData::new(&id);
        data.x_center = mth::floor_f64(player.base().x);
        data.z_center = mth::floor_f64(player.base().z);
        data.scale = 3;
        data.dimension = level.dimension.id as i8;
        (&mut data as &mut dyn SavedData).set_dirty();
        level.set_saved_data(&id, Box::new(data));
    }
}
