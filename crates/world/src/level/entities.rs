//! `Level`'s entity side (WP07): acting on an entity in the arena, the searches (`getNearestPlayer`,
//! `getEntitiesOfClass`, `isUnobstructed`), the liquid and fire checks entities move by, the sleeping players, paths,
//! and the seams to explosions (WP11) and entity events (WP12).

use super::Level;
use crate::block::{blocks, liquid};
use crate::chunk::LevelChunk;
use crate::entity::entity::entity_ride;
use crate::entity::{Entity, EntityBase, EntityClass};
use crate::ids::block as tile;
use crate::material::Material;
use crate::pathfinder::{Path, PathEntity, PathRegion, find_path};
use pc_core::{Aabb, EntityId, Vec3, mth};
use std::cell::RefCell;

// Id lists for searches, reused so a search allocates nothing once warm. A stack, so searches can nest. The lint
// misfires on a `const` initialiser.
thread_local! {
    #[allow(clippy::missing_const_for_thread_local)]
    static QUERY_BUFFERS: RefCell<Vec<Vec<EntityId>>> = const { RefCell::new(Vec::new()) };
}

/// Runs `f` with an empty id list to search into, reused between calls on the thread.
pub fn with_entity_query<R>(f: impl FnOnce(&mut Vec<EntityId>) -> R) -> R {
    let mut buffer = QUERY_BUFFERS.with(|b| b.borrow_mut().pop()).unwrap_or_default();
    buffer.clear();
    let r = f(&mut buffer);
    QUERY_BUFFERS.with(|b| b.borrow_mut().push(buffer));
    r
}

impl Level {
    /// The next `Entity.entityCounter` value: the id for an entity being made.
    pub fn next_entity_id(&self) -> EntityId {
        self.entities.next_id()
    }

    /// Takes the entity `id` out of the arena, runs `f` on it with the level, and puts it back. `None` if it is not in
    /// the arena (gone, or acting already).
    pub fn with_entity<R>(&mut self, id: EntityId, f: impl FnOnce(&mut dyn Entity, &mut Level) -> R) -> Option<R> {
        let mut e = self.entities.take(id)?;
        let r = f(&mut *e, self);
        self.entities.put_back(e);
        Some(r)
    }

    /// `removeEntity(e)` for an entity in the arena: its rider gets off, it gets off what it rides, it is removed, and
    /// a player leaves the player list. The next entity tick drops it.
    pub fn remove_entity(&mut self, id: EntityId) {
        if let Some(rider) = self.entities.get(id).and_then(|e| e.base().rider) {
            self.with_entity(rider, |r, level| entity_ride(level, r, None));
        }
        if self.entities.get(id).is_some_and(|e| e.base().riding.is_some()) {
            self.with_entity(id, |e, level| entity_ride(level, e, None));
        }
        let is_player = self.with_entity(id, |e, level| {
            e.remove(level);
            e.is_player()
        });
        if is_player == Some(true) {
            self.players.retain(|&p| p != id);
            self.update_sleeping_player_list(None);
        }
    }

    /// `getNearestPlayer(e, maxDist)`.
    pub fn get_nearest_player(&self, from: &EntityBase, max_dist: f64) -> Option<EntityId> {
        self.get_nearest_player_xyz(from.x, from.y, from.z, max_dist)
    }

    /// `getNearestPlayer(x, y, z, maxDist)`: the nearest player within `max_dist` (any distance if negative). A
    /// player out of the arena is not found.
    pub fn get_nearest_player_xyz(&self, x: f64, y: f64, z: f64, max_dist: f64) -> Option<EntityId> {
        let mut best = -1.0;
        let mut result = None;
        for &id in &self.players {
            let Some(p) = self.entities.get(id) else { continue };
            let dist = p.base().distance_to_sqr_xyz(x, y, z);
            if (max_dist < 0.0 || dist < max_dist * max_dist) && (best == -1.0 || dist < best) {
                best = dist;
                result = Some(id);
            }
        }
        result
    }

    /// `getPlayer(name)`: the first player with that name.
    pub fn get_player_by_name(&self, name: &str) -> Option<EntityId> {
        self.players
            .iter()
            .copied()
            .find(|&id| self.entities.get(id).and_then(|e| e.as_player()).is_some_and(|p| p.player().name == name))
    }

    /// `getEntitiesOfClass(class, bb)`: the entities of a class in the chunks round `bb` whose boxes meet it, into
    /// `out` (cleared first).
    pub fn get_entities_of_class_into(&self, class: EntityClass, bb: &Aabb, out: &mut Vec<EntityId>) {
        out.clear();
        let xc0 = mth::floor_f64((bb.x0 - 2.0) / 16.0);
        let xc1 = mth::floor_f64((bb.x1 + 2.0) / 16.0);
        let zc0 = mth::floor_f64((bb.z0 - 2.0) / 16.0);
        let zc1 = mth::floor_f64((bb.z1 + 2.0) / 16.0);
        for xc in xc0..=xc1 {
            for zc in zc0..=zc1 {
                let Some(chunk) = self.get_chunk(xc, zc) else { continue };
                for yc in LevelChunk::entity_sections_for(bb.y0, bb.y1) {
                    for &id in &chunk.entity_blocks[yc] {
                        if let Some(e) = self.entities.get(id)
                            && class.matches(e.kind())
                            && e.base().bb.intersects(bb)
                        {
                            out.push(id);
                        }
                    }
                }
            }
        }
    }

    /// `countInstanceOf(class)`: how many listed entities are of a class.
    pub fn count_instance_of(&self, class: EntityClass) -> usize {
        self.entities.order.iter().filter(|&&id| self.entities.get(id).is_some_and(|e| class.matches(e.kind()))).count()
    }

    /// `isUnobstructed(bb)`: no entity that blocks building is in the box.
    pub fn is_unobstructed(&self, bb: &Aabb) -> bool {
        with_entity_query(|entities| {
            self.get_entities_into(None, bb, entities);
            !entities
                .iter()
                .any(|&id| self.entities.get(id).is_some_and(|e| !e.base().removed && e.base().blocks_building))
        })
    }

    /// The blocks a box covers, as `containsAnyLiquid` and the rest count them.
    fn covered(bb: &Aabb) -> (i32, i32, i32, i32, i32, i32) {
        (
            mth::floor_f64(bb.x0),
            mth::floor_f64(bb.x1 + 1.0),
            mth::floor_f64(bb.y0),
            mth::floor_f64(bb.y1 + 1.0),
            mth::floor_f64(bb.z0),
            mth::floor_f64(bb.z1 + 1.0),
        )
    }

    /// `containsAnyLiquid(box)`. Below zero it reaches a block further, as Java's did.
    pub fn contains_any_liquid(&self, bb: &Aabb) -> bool {
        let (mut x0, x1, mut y0, y1, mut z0, z1) = Self::covered(bb);
        if bb.x0 < 0.0 {
            x0 -= 1;
        }
        if bb.y0 < 0.0 {
            y0 -= 1;
        }
        if bb.z0 < 0.0 {
            z0 -= 1;
        }
        for x in x0..x1 {
            for y in y0..y1 {
                for z in z0..z1 {
                    let t = self.get_tile(x, y, z);
                    if t > 0 && blocks().block(t).props().material.is_liquid() {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// `containsFireTile(box)`: fire or lava in the box, where its chunks are loaded.
    pub fn contains_fire_tile(&self, bb: &Aabb) -> bool {
        let (x0, x1, y0, y1, z0, z1) = Self::covered(bb);
        if self.has_chunks_at(x0, y0, z0, x1, y1, z1) {
            for x in x0..x1 {
                for y in y0..y1 {
                    for z in z0..z1 {
                        let t = self.get_tile(x, y, z);
                        if t == tile::FIRE || t == tile::LAVA || t == tile::CALM_LAVA {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// `checkAndHandleWater(box, material, e)`: whether the box is in the liquid (counting a block when the box's top
    /// row reaches its surface), and the liquid's flow pushes `e`.
    pub fn check_and_handle_water(&mut self, bb: &Aabb, material: &Material, e: &mut dyn Entity) -> bool {
        let (x0, x1, y0, y1, z0, z1) = Self::covered(bb);
        if !self.has_chunks_at(x0, y0, z0, x1, y1, z1) {
            return false;
        }
        let mut ok = false;
        let mut current = Vec3::new(0.0, 0.0, 0.0);
        for x in x0..x1 {
            for y in y0..y1 {
                for z in z0..z1 {
                    let t = self.get_tile(x, y, z);
                    if t > 0 && blocks().block(t).props().material == material {
                        // `y + 1 - getHeight(data)` is float arithmetic in Java.
                        let yt0 = ((y + 1) as f32 - liquid::get_height(self.get_data(x, y, z))) as f64;
                        if y1 as f64 >= yt0 {
                            ok = true;
                            blocks().block(t).handle_entity_inside(self, x, y, z, e, &mut current);
                        }
                    }
                }
            }
        }
        if current.length() > 0.0 {
            current = current.normalize();
            let pow = 0.014;
            let b = e.base_mut();
            b.xd += current.x * pow;
            b.yd += current.y * pow;
            b.zd += current.z * pow;
        }
        ok
    }

    /// `containsMaterial(box, material)`.
    pub fn contains_material(&self, bb: &Aabb, material: &Material) -> bool {
        let (x0, x1, y0, y1, z0, z1) = Self::covered(bb);
        for x in x0..x1 {
            for y in y0..y1 {
                for z in z0..z1 {
                    let t = self.get_tile(x, y, z);
                    if t > 0 && blocks().block(t).props().material == material {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// `containsLiquid(box, material)`: a block of the liquid whose surface is at or above the box's bottom.
    pub fn contains_liquid(&self, bb: &Aabb, material: &Material) -> bool {
        let (x0, x1, y0, y1, z0, z1) = Self::covered(bb);
        for x in x0..x1 {
            for y in y0..y1 {
                for z in z0..z1 {
                    let t = self.get_tile(x, y, z);
                    if t > 0 && blocks().block(t).props().material == material {
                        let data = self.get_data(x, y, z);
                        let mut yh1 = (y + 1) as f64;
                        if data < 8 {
                            yh1 = (y + 1) as f64 - data as f64 / 8.0;
                        }
                        if yh1 >= bb.y0 {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// `isRainingOn(x, y, z)`: rain falls on the block: it rains, the block sees the sky with nothing solid above,
    /// and the biome rains rather than snows.
    pub fn is_raining_on(&self, x: i32, y: i32, z: i32) -> bool {
        if !self.is_raining() || !self.can_see_sky(x, y, z) || self.get_top_solid_block(x, z) > y {
            return false;
        }
        let biome = self.get_biome_source().get_biome(x, z);
        if biome.is_snow_covered() { false } else { biome.can_rain() }
    }

    /// `broadcastEntityEvent(e, event)`: nothing on a plain level; the server's level sends it to the players who
    /// see the entity (WP12), through its listener.
    pub fn broadcast_entity_event(&mut self, id: EntityId, event: i8) {
        for l in self.listeners_mut() {
            l.entity_event(id, event);
        }
    }

    /// `explode(source, x, y, z, r, fire)`. The explosion is WP11's: until it is ported, nothing happens.
    pub fn explode(&mut self, source: Option<EntityId>, x: f64, y: f64, z: f64, r: f32, fire: bool) {
        let _ = (source, x, y, z, r, fire);
    }

    /// `mayPlace(tile, x, y, z, ignoreEntities, face)`: whether a block may be placed here: the place is free of
    /// building-blocking entities (unless ignored), holds only liquid, fire, snow or air, and the block allows it.
    pub fn may_place(&self, tile_id: i32, x: i32, y: i32, z: i32, ignore_entities: bool, face: i32) -> bool {
        let target = self.get_tile(x, y, z);
        let block = blocks().block(tile_id);
        let aabb = if ignore_entities { None } else { block.get_aabb(self, x, y, z) };
        if let Some(aabb) = aabb
            && !self.is_unobstructed(&aabb)
        {
            return false;
        }
        let replaceable = matches!(
            target,
            0 | tile::WATER | tile::CALM_WATER | tile::LAVA | tile::CALM_LAVA | tile::FIRE | tile::TOP_SNOW
        );
        tile_id > 0 && replaceable && block.may_place_on_face(self, x, y, z, face)
    }

    /// `findPath(from, to, maxDist)`: a path from an entity to another's feet, searching the blocks within
    /// `maxDist + 16`.
    pub fn find_path_to_entity(&self, from: &EntityBase, to: EntityId, max_dist: f32) -> Option<Path> {
        let to = self.entities.get(to)?.base();
        let r = (max_dist + 16.0) as i32;
        let (xt, yt, zt) = (to.x, to.bb.y0, to.z);
        self.find_path_from(from, r, xt, yt, zt, max_dist)
    }

    /// `findPath(from, x, y, z, maxDist)`: a path from an entity to the middle of a block, searching the blocks
    /// within `maxDist + 8`.
    pub fn find_path_to_block(&self, from: &EntityBase, x: i32, y: i32, z: i32, max_dist: f32) -> Option<Path> {
        let r = (max_dist + 8.0) as i32;
        let (xt, yt, zt) = ((x as f32 + 0.5) as f64, (y as f32 + 0.5) as f64, (z as f32 + 0.5) as f64);
        self.find_path_from(from, r, xt, yt, zt, max_dist)
    }

    fn find_path_from(&self, from: &EntityBase, r: i32, xt: f64, yt: f64, zt: f64, max_dist: f32) -> Option<Path> {
        let x = mth::floor_f64(from.x);
        let z = mth::floor_f64(from.z);
        let region = PathRegion::new(self, x - r, z - r, x + r, z + r);
        let e = PathEntity { bb: from.bb, bb_width: from.bb_width, bb_height: from.bb_height };
        find_path(&region, &e, xt, yt, zt, max_dist)
    }

    /// `updateSleepingPlayerList()`: whether every player is in bed. `current` is a player acting outside the arena,
    /// counted in its place in the list.
    pub fn update_sleeping_player_list(&mut self, current: Option<&dyn Entity>) {
        let mut all = !self.players.is_empty();
        for &id in &self.players {
            let p = match current {
                Some(c) if c.base().id == id => Some(c),
                _ => self.entities.get(id),
            };
            if !p.and_then(|p| p.as_player()).is_some_and(|p| p.player().is_sleeping()) {
                all = false;
                break;
            }
        }
        self.entities.all_players_sleeping = all;
    }

    /// `allPlayersSleeping()`: every player is in bed, long enough, on a level that is not the client's.
    pub fn all_players_sleeping(&self) -> bool {
        if self.entities.all_players_sleeping && !self.is_online {
            self.players.iter().all(|&id| {
                self.entities.get(id).and_then(|e| e.as_player()).is_some_and(|p| p.player().is_sleeping_long_enough())
            })
        } else {
            false
        }
    }
}
