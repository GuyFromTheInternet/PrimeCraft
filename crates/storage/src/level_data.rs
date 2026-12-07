//! A level's saved state, `level.dat`'s `Data` compound (Java: `net.minecraft.world.level.storage.LevelData`).
//!
//! b1.7.3 and PrimeCraft keep the same fields; PrimeCraft's client adds only accessors (both are here). The time
//! `createTag` stamps into `LastPlayed` is the clock's, as in Java; the `_at` variants take it as an argument for
//! tests and exact runs.

use pc_nbt::{CompoundTag, NbtError};
use std::time::{SystemTime, UNIX_EPOCH};

/// `System.currentTimeMillis()`.
pub fn now_millis() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// `LevelData`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LevelData {
    seed: i64,
    x_spawn: i32,
    y_spawn: i32,
    z_spawn: i32,
    time: i64,
    last_played: i64,
    size_on_disk: i64,
    loaded_player_tag: Option<CompoundTag>,
    dimension: i32,
    level_name: String,
    storage_version: i32,
    raining: bool,
    rain_time: i32,
    thundering: bool,
    thunder_time: i32,
}

impl LevelData {
    /// `new LevelData(tag)`: from the `Data` compound. Missing fields are Java's defaults.
    pub fn from_tag(tag: &CompoundTag) -> Self {
        let mut d = Self {
            seed: tag.get_long("RandomSeed"),
            x_spawn: tag.get_int("SpawnX"),
            y_spawn: tag.get_int("SpawnY"),
            z_spawn: tag.get_int("SpawnZ"),
            time: tag.get_long("Time"),
            last_played: tag.get_long("LastPlayed"),
            size_on_disk: tag.get_long("SizeOnDisk"),
            level_name: tag.get_string("LevelName").to_owned(),
            storage_version: tag.get_int("version"),
            rain_time: tag.get_int("rainTime"),
            raining: tag.get_boolean("raining"),
            thunder_time: tag.get_int("thunderTime"),
            thundering: tag.get_boolean("thundering"),
            ..Self::default()
        };
        if tag.contains("Player") {
            let player = tag.get_compound("Player").clone();
            d.dimension = player.get_int("Dimension");
            d.loaded_player_tag = Some(player);
        }
        d
    }

    /// As [`LevelData::from_tag`], failing where Java's getters would throw `ClassCastException` on a field of the
    /// wrong type. `FileLevelStorage.prepareLevel` catches that and falls back to `level.dat_old`.
    pub fn try_from_tag(tag: &CompoundTag) -> Result<Self, NbtError> {
        let mut d = Self {
            seed: tag.try_get_long("RandomSeed")?,
            x_spawn: tag.try_get_int("SpawnX")?,
            y_spawn: tag.try_get_int("SpawnY")?,
            z_spawn: tag.try_get_int("SpawnZ")?,
            time: tag.try_get_long("Time")?,
            last_played: tag.try_get_long("LastPlayed")?,
            size_on_disk: tag.try_get_long("SizeOnDisk")?,
            level_name: tag.try_get_string("LevelName")?.to_owned(),
            storage_version: tag.try_get_int("version")?,
            rain_time: tag.try_get_int("rainTime")?,
            raining: tag.try_get_boolean("raining")?,
            thunder_time: tag.try_get_int("thunderTime")?,
            thundering: tag.try_get_boolean("thundering")?,
            ..Self::default()
        };
        if tag.contains("Player") {
            let player = tag.try_get_compound("Player")?.clone();
            d.dimension = player.try_get_int("Dimension")?;
            d.loaded_player_tag = Some(player);
        }
        Ok(d)
    }

    /// `new LevelData(seed, levelName)`: a new level; everything else 0, false or absent.
    pub fn new(seed: i64, level_name: impl Into<String>) -> Self {
        Self { seed, level_name: level_name.into(), ..Self::default() }
    }

    /// `createTag()`: the `Data` compound, with the player tag that was loaded, if any.
    pub fn create_tag(&self) -> CompoundTag {
        self.create_tag_at(now_millis())
    }

    /// As [`LevelData::create_tag`], stamping `LastPlayed` with `now_millis`.
    pub fn create_tag_at(&self, now_millis: i64) -> CompoundTag {
        let mut tag = CompoundTag::new();
        self.set_tag_data(&mut tag, self.loaded_player_tag.clone(), now_millis);
        tag
    }

    /// `createTag(players)`: the `Data` compound with the first player's tag, which the caller makes with
    /// `saveWithoutId`. With no player there is no `Player` tag, even if one was loaded.
    pub fn create_tag_for_player(&self, player_tag: Option<CompoundTag>) -> CompoundTag {
        self.create_tag_for_player_at(player_tag, now_millis())
    }

    /// As [`LevelData::create_tag_for_player`], stamping `LastPlayed` with `now_millis`.
    pub fn create_tag_for_player_at(&self, player_tag: Option<CompoundTag>, now_millis: i64) -> CompoundTag {
        let mut tag = CompoundTag::new();
        self.set_tag_data(&mut tag, player_tag, now_millis);
        tag
    }

    /// `setTagData`: the puts in b1.7.3's order, which decides the compound's order on disk.
    fn set_tag_data(&self, tag: &mut CompoundTag, player_tag: Option<CompoundTag>, now_millis: i64) {
        tag.put_long("RandomSeed", self.seed);
        tag.put_int("SpawnX", self.x_spawn);
        tag.put_int("SpawnY", self.y_spawn);
        tag.put_int("SpawnZ", self.z_spawn);
        tag.put_long("Time", self.time);
        tag.put_long("SizeOnDisk", self.size_on_disk);
        tag.put_long("LastPlayed", now_millis);
        tag.put_string("LevelName", self.level_name.clone());
        tag.put_int("version", self.storage_version);
        tag.put_int("rainTime", self.rain_time);
        tag.put_boolean("raining", self.raining);
        tag.put_int("thunderTime", self.thunder_time);
        tag.put_boolean("thundering", self.thundering);
        if let Some(player) = player_tag {
            tag.put_compound("Player", player);
        }
    }

    /// Reads a `level.dat` file's bytes: gzipped NBT whose root holds `Data` (`FileLevelStorage.prepareLevel`, for
    /// one file). A missing `Data` gives a level of defaults, as Java's `getCompound` does.
    pub fn read_level_dat(bytes: &[u8]) -> Result<Self, NbtError> {
        let (_, root) = pc_nbt::read_compressed(bytes)?;
        Self::try_from_tag(root.try_get_compound("Data")?)
    }

    /// The bytes of a `level.dat` holding `data` (`FileLevelStorage.saveLevelData`, before the file juggling): an
    /// unnamed root with `Data`, gzipped.
    pub fn level_dat_bytes(data: CompoundTag) -> Result<Vec<u8>, NbtError> {
        let mut root = CompoundTag::new();
        root.put_compound("Data", data);
        pc_nbt::write_compressed("", &root)
    }

    pub fn get_seed(&self) -> i64 {
        self.seed
    }

    pub fn get_x_spawn(&self) -> i32 {
        self.x_spawn
    }

    pub fn get_y_spawn(&self) -> i32 {
        self.y_spawn
    }

    pub fn get_z_spawn(&self) -> i32 {
        self.z_spawn
    }

    pub fn get_time(&self) -> i64 {
        self.time
    }

    pub fn get_size_on_disk(&self) -> i64 {
        self.size_on_disk
    }

    pub fn get_loaded_player_tag(&self) -> Option<&CompoundTag> {
        self.loaded_player_tag.as_ref()
    }

    pub fn get_dimension(&self) -> i32 {
        self.dimension
    }

    pub fn set_x_spawn(&mut self, x_spawn: i32) {
        self.x_spawn = x_spawn;
    }

    pub fn set_y_spawn(&mut self, y_spawn: i32) {
        self.y_spawn = y_spawn;
    }

    pub fn set_z_spawn(&mut self, z_spawn: i32) {
        self.z_spawn = z_spawn;
    }

    pub fn set_time(&mut self, time: i64) {
        self.time = time;
    }

    pub fn set_size_on_disk(&mut self, size_on_disk: i64) {
        self.size_on_disk = size_on_disk;
    }

    pub fn set_loaded_player_tag(&mut self, player_tag: Option<CompoundTag>) {
        self.loaded_player_tag = player_tag;
    }

    pub fn set_spawn(&mut self, x_spawn: i32, y_spawn: i32, z_spawn: i32) {
        self.x_spawn = x_spawn;
        self.y_spawn = y_spawn;
        self.z_spawn = z_spawn;
    }

    pub fn get_level_name(&self) -> &str {
        &self.level_name
    }

    pub fn set_level_name(&mut self, level_name: impl Into<String>) {
        self.level_name = level_name.into();
    }

    pub fn get_storage_version(&self) -> i32 {
        self.storage_version
    }

    pub fn set_storage_version(&mut self, version: i32) {
        self.storage_version = version;
    }

    pub fn get_last_played(&self) -> i64 {
        self.last_played
    }

    pub fn is_thundering(&self) -> bool {
        self.thundering
    }

    pub fn set_thundering(&mut self, thundering: bool) {
        self.thundering = thundering;
    }

    pub fn get_thunder_time(&self) -> i32 {
        self.thunder_time
    }

    pub fn set_thunder_time(&mut self, thunder_time: i32) {
        self.thunder_time = thunder_time;
    }

    pub fn is_raining(&self) -> bool {
        self.raining
    }

    pub fn set_raining(&mut self, raining: bool) {
        self.raining = raining;
    }

    pub fn get_rain_time(&self) -> i32 {
        self.rain_time
    }

    pub fn set_rain_time(&mut self, rain_time: i32) {
        self.rain_time = rain_time;
    }
}
