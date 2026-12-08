//! A level as the server runs it (Java: `server.ServerLevel`, and the whole-level half of `Level`: its tick, the
//! weather, sleeping through the night, the random ticks, the spawn, and saving).
//!
//! Two flavours, as the chunk cache's ([`CacheKind`]):
//! - **integrated** follows PrimeCraft's single-player `Level.tick`: the clock runs at the effects screen's speed
//!   (`dayTimeSpeed`), and the level saves every 40 ticks (`ticksSinceSave`);
//! - **dedicated** follows b1.7.3's server tree: one tick a tick, and a save when the time is a multiple of 40.
//!
//! Mob spawning (`MobSpawner`) is WP11b's; its calls are marked.

use crate::chunk_cache::{CacheKind, FindingSpawn, ServerChunkCache, ensure_at};
use crate::hub::HubRef;
use crate::server_level_listener::ServerLevelListener;
use crate::server_player::ServerPlayer;
use pc_core::pos::ChunkPos;
use pc_core::{EntityId, mth};
use pc_nbt::CompoundTag;
use pc_protocol::packet::{ClientboundPacket, LevelNotice};
use pc_storage::level_data::LevelData;
use pc_storage::level_info::store_level_info;
use pc_storage::level_storage::LevelStorage;
use pc_world::block::blocks;
use pc_world::entity::Entity;
use pc_world::entity::lightning::Lightning;
use pc_world::ids::block as tile;
use pc_world::level::JavaHashSet;
use pc_world::level::mob_spawner::{self, MobSpawner};
use pc_world::level::{InteractRule, Level};
use pc_world::light::light_layer::LightLayer;
use std::sync::Arc;

/// See the module docs.
pub struct ServerLevel {
    pub level: Level,
    pub cache: ServerChunkCache,
    /// The level's `levelData`, written to `level.dat` as it saves; `None` for a world kept only in memory.
    pub level_data: Option<LevelData>,
    pub hub: HubRef,
    /// `chunksToPoll`, kept so its table keeps its size between ticks, as Java's did.
    chunks_to_poll: JavaHashSet<ChunkPos>,
    /// The rain and thunder last sent (`Weather`), so they go out when they change.
    sent_weather: (f32, f32),
    /// A save found `session.lock` taken by another game (Java's `LevelConflictException`): the world is no longer
    /// this server's to write.
    pub conflict: bool,
}

impl ServerLevel {
    /// A level run by the server: its listener tells the hub, saplings grow trees through WP09's features, and the
    /// server's rules for ticking entities apply.
    pub fn new(mut level: Level, cache: ServerChunkCache, level_data: Option<LevelData>, hub: HubRef) -> Self {
        level.server_tick_rules = true;
        level.tree_grower = Some(pc_worldgen::feature::grow_tree);
        if cache.kind() == CacheKind::Dedicated {
            // `ServerLevel.explode` passed `addParticles(false)`: the smoke's numbers are not drawn.
            level.explosion_particles = false;
            level.interact_rule = Some(spawn_protection(hub.clone()));
        }
        let dimension = level.dimension.id;
        level.add_listener(Box::new(ServerLevelListener::new(hub.clone(), dimension)));
        let mut sl = ServerLevel {
            level,
            cache,
            level_data,
            hub,
            chunks_to_poll: JavaHashSet::new(),
            sent_weather: (-1.0, -1.0),
            conflict: false,
        };
        sl.reset_weather();
        sl
    }

    /// The rest of `new Level(...)`, for the level's data as it now is: `updateSkyBrightness()`, then
    /// `initWeather()`.
    pub fn reset_weather(&mut self) {
        let level = &mut self.level;
        level.sky_darken = sky_darken(level, 1.0);
        (level.rain_level, level.thunder_level) = (0.0, 0.0);
        if level.info.raining {
            level.rain_level = 1.0;
            if level.info.thundering {
                level.thunder_level = 1.0;
            }
        }
    }

    /// The dimension's id: 0 the overworld, -1 the Nether.
    pub fn dimension(&self) -> i32 {
        self.level.dimension.id
    }

    pub fn is_integrated(&self) -> bool {
        self.cache.kind() == CacheKind::Integrated
    }

    /// `setInitialSpawn()`: from (0, 0), a random walk of up to 63 blocks a step until the dimension takes the
    /// column. Chunks are made as they are looked at (`isFindingSpawn`).
    pub fn set_initial_spawn(&mut self) {
        self.level.is_finding_spawn = true;
        let dimension = self.level.dimension.clone();
        let (mut x, mut z) = (0, 0);
        loop {
            let valid =
                dimension.is_valid_spawn(&mut FindingSpawn { level: &mut self.level, cache: &mut self.cache }, x, z);
            if valid {
                break;
            }
            x += self.level.random.next_int_bounded(64) - self.level.random.next_int_bounded(64);
            z += self.level.random.next_int_bounded(64) - self.level.random.next_int_bounded(64);
        }
        self.level.info.x_spawn = x;
        self.level.info.y_spawn = 64;
        self.level.info.z_spawn = z;
        self.level.is_finding_spawn = false;
    }

    /// `validateSpawn()`: a spawn at y 0 or below goes to 64, and one over an empty column walks till it finds ground.
    pub fn validate_spawn(&mut self) {
        if self.level.info.y_spawn <= 0 {
            self.level.info.y_spawn = 64;
        }
        let (mut x, mut z) = (self.level.info.x_spawn, self.level.info.z_spawn);
        while crate::chunk_cache::get_top_tile(&mut self.level, &mut self.cache, x, z) == 0 {
            x += self.level.random.next_int_bounded(8) - self.level.random.next_int_bounded(8);
            z += self.level.random.next_int_bounded(8) - self.level.random.next_int_bounded(8);
        }
        self.level.info.x_spawn = x;
        self.level.info.z_spawn = z;
    }

    /// The start area round the spawn, each chunk lit before the next: singleplayer's `prepareLevel` (17 × 17 chunks
    /// from 128 blocks out) and `level.prepare()`, or the dedicated server's `loadLevel` (25 × 25 from 196 out).
    /// `progress` hears the percentage done.
    pub fn prepare_spawn_area(&mut self, progress: &mut dyn FnMut(i32)) {
        let spawn = self.level.get_shared_spawn_pos();
        self.prepare_area(spawn.x, spawn.z, progress);
    }

    /// The spawn area's loop round `(x, z)`: singleplayer's `prepareLevel` ran it round the player on respawning and
    /// on changing dimension.
    pub fn prepare_area(&mut self, x: i32, z: i32, progress: &mut dyn FnMut(i32)) {
        let r = if self.is_integrated() { 128 } else { 196 };
        let spawn = pc_core::pos::BlockPos::new(x, 64, z);
        let per_side = r * 2 / 16 + 1;
        let max = per_side * per_side;
        let mut places = Vec::with_capacity(max as usize);
        let mut i = -r;
        while i <= r {
            let mut j = -r;
            while j <= r {
                places.push((spawn.x + i, spawn.z + j));
                j += 16;
            }
            i += 16;
        }
        let drain_lights = |level: &mut Level| while level.update_lights() {};
        if self.cache.is_background() {
            for &(x, z) in &places {
                if (-32_000_000..32_000_000).contains(&x) && (-32_000_000..=32_000_000).contains(&z) {
                    self.cache.request(&mut self.level, x >> 4, z >> 4);
                }
            }
            self.cache.pump_all_with(&mut self.level, &mut |level| drain_lights(level));
            progress(100);
        } else {
            for (n, &(x, z)) in places.iter().enumerate() {
                progress(n as i32 * 100 / max);
                ensure_at(&mut self.level, &mut self.cache, x, z);
                drain_lights(&mut self.level);
            }
        }
        if self.is_integrated() {
            // `level.prepare()`: the chunk source's tick, until it says it is done (once).
            self.tick_chunk_cache();
        }
    }

    fn tick_chunk_cache(&mut self) {
        if let Err(e) = self.cache.tick(&mut self.level) {
            tracing::error!("Couldn't save a chunk: {e}");
        }
    }

    /// `Level.tick()`: the weather, sleeping through the night, the mobs (WP11b), the chunk cache, the sky, saving,
    /// the clock, the scheduled ticks and the random ticks.
    pub fn tick(&mut self, storage: Option<&mut (dyn LevelStorage + 'static)>, spawner: &mut MobSpawner) {
        let was_raining = self.level.is_raining();
        self.tick_weather();
        if was_raining != self.level.is_raining() {
            // `ServerLevel.tickWeather`: to every player, of every dimension.
            let notice = if was_raining { LevelNotice::StopRaining } else { LevelNotice::StartRaining };
            self.hub.lock().send_to_all(ClientboundPacket::LevelNotice { notice });
        }
        self.send_weather();

        if self.level.all_players_sleeping() {
            let mut spawned = false;
            if self.level.spawn_enemies && self.level.difficulty >= 1 {
                spawned = mob_spawner::spawn_near_sleepers(&mut self.level);
            }
            if !spawned {
                let time = self.level.info.time + 24000;
                self.level.info.time = time - time % 24000;
                self.awaken_all_players();
            }
        }

        let (enemies, friendlies) = (self.level.spawn_enemies, self.level.spawn_friendlies);
        spawner.tick(&mut self.level, enemies, friendlies);
        self.tick_chunk_cache();
        self.update_sky_darken();

        if self.is_integrated() {
            self.level.ticks_since_save += 1;
            if self.level.ticks_since_save >= self.level.save_interval {
                self.level.ticks_since_save = 0;
                self.save(false, storage);
            }
            self.level.info.time += self.level.day_time_speed as i64;
            self.level.skipped_ticks += self.level.day_time_speed as i64 - 1;
        } else {
            let time = self.level.info.time + 1;
            if time % self.level.save_interval as i64 == 0 {
                self.save(false, storage);
            }
            self.level.info.time = time;
        }
        self.level.tick_pending_ticks(false);
        self.tick_tiles();
    }

    /// `tickWeather()`: the thunder and rain timers, and their levels a hundredth a tick towards on or off.
    fn tick_weather(&mut self) {
        if self.level.dimension.has_ceiling {
            return;
        }
        let level = &mut self.level;
        if level.lightning_time > 0 {
            level.lightning_time -= 1;
        }
        let thunder_time = level.info.thunder_time;
        if thunder_time <= 0 {
            level.info.thunder_time = if level.info.thundering {
                level.random.next_int_bounded(12000) + 3600
            } else {
                level.random.next_int_bounded(168000) + 12000
            };
        } else {
            level.info.thunder_time = thunder_time - 1;
            if thunder_time - 1 <= 0 {
                level.info.thundering = !level.info.thundering;
            }
        }
        let rain_time = level.info.rain_time;
        if rain_time <= 0 {
            level.info.rain_time = if level.info.raining {
                level.random.next_int_bounded(12000) + 12000
            } else {
                level.random.next_int_bounded(168000) + 12000
            };
        } else {
            level.info.rain_time = rain_time - 1;
            if rain_time - 1 <= 0 {
                level.info.raining = !level.info.raining;
            }
        }
        level.o_rain_level = level.rain_level;
        level.rain_level = if level.info.raining {
            (level.rain_level as f64 + 0.01) as f32
        } else {
            (level.rain_level as f64 - 0.01) as f32
        };
        level.rain_level = level.rain_level.clamp(0.0, 1.0);
        level.o_thunder_level = level.thunder_level;
        level.thunder_level = if level.info.thundering {
            (level.thunder_level as f64 + 0.01) as f32
        } else {
            (level.thunder_level as f64 - 0.01) as f32
        };
        level.thunder_level = level.thunder_level.clamp(0.0, 1.0);
    }

    /// The rain and thunder levels to the dimension's players when they change. b1.7.3's client knew only on or off;
    /// PrimeCraft's fades between (docs/reports/WP13.md).
    fn send_weather(&mut self) {
        let now = (self.level.rain_level, self.level.thunder_level);
        if now != self.sent_weather {
            self.sent_weather = now;
            self.hub.lock().send_to_all_in(
                self.dimension(),
                ClientboundPacket::Weather { rain_level: now.0, thunder_level: now.1 },
            );
        }
    }

    /// The weather, for a player who just came in.
    pub fn weather_packet(&self) -> ClientboundPacket {
        ClientboundPacket::Weather { rain_level: self.level.rain_level, thunder_level: self.level.thunder_level }
    }

    /// `awakenAllPlayers()`: every sleeper gets up, keeping its bed as its spawn, and the weather clears.
    fn awaken_all_players(&mut self) {
        self.level.entities.all_players_sleeping = false;
        for id in self.level.players.clone() {
            self.level.with_entity(id, |e, level| {
                if let Some(sp) = e.downcast_mut::<ServerPlayer>()
                    && sp.player_is_sleeping
                {
                    sp.stop_sleep_in_bed(level, false, false, true);
                }
            });
        }
        // `endWeather()`.
        let info = &mut self.level.info;
        info.rain_time = 0;
        info.raining = false;
        info.thunder_time = 0;
        info.thundering = false;
    }

    /// `updateSkyDarken()`: the light the sky takes away now. The server's listener ignored the change.
    pub fn update_sky_darken(&mut self) {
        let dark = sky_darken(&self.level, 1.0);
        if dark != self.level.sky_darken {
            self.level.sky_darken = dark;
        }
    }

    /// `save(force)`: `level.dat` (with the first player) and the saved data, then the chunks. Nothing for a world
    /// without files, or while saving is off.
    pub fn save(&mut self, force: bool, storage: Option<&mut (dyn LevelStorage + 'static)>) {
        let Some(storage) = storage else { return };
        if self.cache.saving_off {
            return;
        }
        if let Err(e) = storage.check_session() {
            if !e.is_level_conflict() {
                tracing::error!("Couldn't save the level: {e}");
            } else if !self.conflict {
                tracing::error!("Couldn't save the level: {e}");
                self.conflict = true;
            }
            return;
        }
        let first = self.first_player_tag();
        let integrated = self.is_integrated();
        if let Some(data) = &mut self.level_data {
            store_level_info(data, &self.level.info);
            // With no player on, singleplayer's `createTag()` wrote the tag it had kept: the player who left.
            let first = first.or_else(|| integrated.then(|| data.get_loaded_player_tag().cloned())?);
            storage.save_level_data_with_players(data, first);
        }
        self.level.saved_data.save_all();
        match self.cache.save(&mut self.level, force) {
            Ok(_) => {}
            Err(e) => tracing::error!("Couldn't save the chunks: {e}"),
        }
    }

    /// Keeps the player's tag for the saves after it has left (b1.7.3's single-player game saved last with the player
    /// in; the integrated server saves again when it stops).
    pub fn keep_player_tag(&mut self, id: EntityId) {
        let tag = self
            .level
            .entities
            .get(id)
            .and_then(|e| e.downcast_ref::<ServerPlayer>())
            .map(|sp| sp.save_for_level_dat());
        if let (Some(data), Some(tag)) = (&mut self.level_data, tag) {
            data.set_loaded_player_tag(Some(tag));
        }
    }

    /// The first player's tag for `level.dat` (`LevelData.createTag(players)`).
    fn first_player_tag(&self) -> Option<CompoundTag> {
        let id = *self.level.players.first()?;
        let sp = self.level.entities.get(id)?.downcast_ref::<ServerPlayer>()?;
        Some(if sp.rules.integrated {
            sp.save_for_level_dat()
        } else {
            let mut tag = CompoundTag::new();
            sp.as_entity().save_without_id(&mut tag);
            tag
        })
    }

    /// `ServerLevel.addLevelEntity(e)`: a lightning bolt, sent to the players within 512 blocks.
    pub fn add_level_entity(&mut self, e: Box<dyn Entity>) {
        let b = e.base();
        let packet = ClientboundPacket::AddLevelEntity {
            entity: b.id,
            kind: pc_protocol::packet::LIGHTNING,
            x: (mth::floor_f64(b.x * 32.0)) as f64 / 32.0,
            y: (mth::floor_f64(b.y * 32.0)) as f64 / 32.0,
            z: (mth::floor_f64(b.z * 32.0)) as f64 / 32.0,
        };
        let (x, y, z) = (b.x, b.y, b.z);
        self.level.level_entities.push(e);
        self.hub.lock().send_to_nearby(None, x, y, z, 512.0, self.dimension(), packet);
    }

    /// `tickTiles()`: round every player, the 19 × 19 chunks in Java's `HashSet` order, each with a chance of a cave
    /// sound, of lightning, of snow or ice, and 80 random picks of a block to tick.
    fn tick_tiles(&mut self) {
        self.chunks_to_poll.clear();
        for &id in &self.level.players {
            let Some(p) = self.level.entities.get(id) else { continue };
            let xx = mth::floor_f64(p.base().x / 16.0);
            let zz = mth::floor_f64(p.base().z / 16.0);
            let r = 9;
            for j in -r..=r {
                for k in -r..=r {
                    self.chunks_to_poll.insert(ChunkPos::new(j + xx, k + zz));
                }
            }
        }
        if self.level.delay_until_next_mood_sound > 0 {
            self.level.delay_until_next_mood_sound -= 1;
        }
        let integrated = self.is_integrated();
        let polled: Vec<ChunkPos> = self.chunks_to_poll.iter().collect();
        for cp in polled {
            let xo = cp.x * 16;
            let zo = cp.z * 16;
            // `getChunk`: singleplayer's cache makes a missing chunk; the server's gives an empty one.
            if integrated || self.cache.create_missing {
                self.cache.create(&mut self.level, cp.x, cp.z);
            }
            let level = &mut self.level;
            let chunk_tile =
                |level: &Level, x: i32, y: i32, z: i32| level.get_chunk(cp.x, cp.z).map_or(0, |c| c.get_tile(x, y, z));

            if level.delay_until_next_mood_sound == 0 {
                level.rand_value = level.rand_value.wrapping_mul(3).wrapping_add(1013904223);
                let val = level.rand_value >> 2;
                let mut x = val & 15;
                let mut z = val >> 8 & 15;
                let y = val >> 16 & 127;
                let t = chunk_tile(level, x, y, z);
                x += xo;
                z += zo;
                if t == 0
                    && level.get_undarkened_raw_brightness(x, y, z) <= level.random.next_int_bounded(8)
                    && level.get_brightness_layer(LightLayer::Sky, x, y, z) <= 0
                {
                    let (px, py, pz) = (x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                    let near = level.get_nearest_player_xyz(px, py, pz, 8.0);
                    if let Some(p) = near.and_then(|id| level.entities.get(id))
                        && p.base().distance_to_sqr_xyz(px, py, pz) > 4.0
                    {
                        let pitch = 0.8 + level.random.next_float() * 0.2;
                        level.play_sound(px, py, pz, "ambient.cave.cave", 0.7, pitch);
                        level.delay_until_next_mood_sound = level.random.next_int_bounded(12000) + 6000;
                    }
                }
            }

            if level.random.next_int_bounded(100000) == 0 && level.is_raining() && level.is_thundering() {
                level.rand_value = level.rand_value.wrapping_mul(3).wrapping_add(1013904223);
                let val = level.rand_value >> 2;
                let x = xo + (val & 15);
                let z = zo + (val >> 8 & 15);
                let yt = level.get_top_solid_block(x, z);
                if level.is_raining_on(x, yt, z) {
                    let bolt = Lightning::new(level, x as f64, yt as f64, z as f64);
                    level.lightning_time = 2;
                    self.add_level_entity(Box::new(bolt));
                }
            }

            let level = &mut self.level;
            if level.random.next_int_bounded(16) == 0 {
                level.rand_value = level.rand_value.wrapping_mul(3).wrapping_add(1013904223);
                let val = level.rand_value >> 2;
                let x = val & 15;
                let z = val >> 8 & 15;
                let y = level.get_top_solid_block(x + xo, z + zo);
                let block_light =
                    || level.get_chunk(cp.x, cp.z).map_or(0, |c| c.get_brightness(LightLayer::Block, x, y, z));
                if level.get_biome_source().get_biome(x + xo, z + zo).is_snow_covered()
                    && (0..128).contains(&y)
                    && block_light() < 10
                {
                    let below = chunk_tile(level, x, y - 1, z);
                    let here = chunk_tile(level, x, y, z);
                    if level.is_raining()
                        && here == 0
                        && blocks().block(tile::TOP_SNOW).may_place(level, x + xo, y, z + zo)
                        && below != 0
                        && below != tile::ICE
                        && blocks().get(below).is_some_and(|b| b.material().blocks_motion())
                    {
                        level.set_tile(x + xo, y, z + zo, tile::TOP_SNOW);
                    }
                    let below_data = level.get_chunk(cp.x, cp.z).map_or(0, |c| c.get_data(x, y - 1, z));
                    if below == tile::CALM_WATER && below_data == 0 {
                        level.set_tile(x + xo, y - 1, z + zo, tile::ICE);
                    }
                }
            }

            // The 80 picks, with b1.7.3's generator, places and order.
            let mut rand = level.rand_value;
            for _ in 0..80 {
                rand = rand.wrapping_mul(3).wrapping_add(1013904223);
                let val = rand >> 2;
                let y = val >> 16 & 127;
                let x = val & 15;
                let z = val >> 8 & 15;
                let t = chunk_tile(level, x, y, z);
                if blocks().should_tick[t as usize] {
                    level.rand_value = rand;
                    blocks().block(t).tick(level, x + xo, y, z + zo);
                    rand = level.rand_value;
                }
            }
            level.rand_value = rand;
        }
    }

    /// The players of this level, as the server's players, in the order they joined it.
    pub fn player_ids(&self) -> Vec<EntityId> {
        self.level.players.clone()
    }
}

/// `getSkyDarken(a)`: how many light levels the sky takes away, from the time of day and the weather.
pub fn sky_darken(level: &Level, a: f32) -> i32 {
    let td = time_of_day(level, a);
    let mut br = 1.0 - (mth::cos(td * std::f32::consts::PI * 2.0) * 2.0 + 0.5);
    br = br.clamp(0.0, 1.0);
    br = 1.0 - br;
    br = (br as f64 * (1.0 - (level.get_rain_level(a) * 5.0) as f64 / 16.0)) as f32;
    br = (br as f64 * (1.0 - (level.get_thunder_level(a) * 5.0) as f64 / 16.0)) as f32;
    br = 1.0 - br;
    (br * 11.0) as i32
}

/// `getTimeOfDay(a)`, with PrimeCraft's held and fast time.
pub fn time_of_day(level: &Level, a: f32) -> f32 {
    if level.fixed_day_time >= 0 {
        level.dimension.get_time_of_day(level.fixed_day_time, 0.0)
    } else {
        level.dimension.get_time_of_day(level.get_time(), a * level.day_time_speed as f32)
    }
}

/// `ServerLevel.mayInteract`: within 16 blocks of the spawn, by the larger of the two distances along x and z, only an
/// operator changes blocks. The Nether reads the overworld's spawn, as its `DerivedLevelData` did.
fn spawn_protection(hub: HubRef) -> InteractRule {
    Arc::new(move |level: &Level, player: &dyn Entity, x: i32, _y: i32, z: i32| {
        let xd = mth::abs((x - level.info.x_spawn) as f32) as i32;
        let mut zd = mth::abs((z - level.info.z_spawn) as f32) as i32;
        if xd > zd {
            zd = xd;
        }
        zd > 16 || hub.lock().player(player.base().id).is_some_and(|p| p.op)
    })
}
