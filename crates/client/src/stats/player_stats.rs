//! `stats.PlayerStats`: the player's counts and unlocked achievements on this machine, and the stats files' format
//! (Java: `net.minecraft.stats.PlayerStats`, with `LocalPlayer.awardStat` and `MultiplayerLocalPlayer`'s two award
//! methods).
//!
//! Two maps, as in Java:
//! - `unsent` holds every count this game has made: b1.7.3 meant to send it to Mojang's server, which it never did,
//!   so it only grows. It is saved to `stats/stats_<name>_unsent.dat` every 5 seconds once anything has been counted.
//! - `totals` is `unsent` plus what the stats file `stats_<name>.dat` held (b1.7.3's server's counts, read once at
//!   start; nothing writes that file any more).
//!
//! A map keeps the order its stats were first counted in, and a file is written in that order. Java's maps were
//! `HashMap`s keyed by identity, so its order was arbitrary. Reading a file and writing it again gives the same
//! bytes.

use super::json::{self, JsonError, JsonNode};
use super::salted_md5::SaltedMd5;
use super::stats_syncher::StatsSyncher;
use pc_world::stats::{PlayerStat, Stat, stats};
use std::collections::HashMap;
use std::path::Path;

/// Counts by stat, in the order each stat was first counted (Java: a `HashMap<Stat, Integer>`).
#[derive(Clone, Debug, Default)]
pub struct StatMap {
    entries: Vec<(&'static Stat, i32)>,
    index: HashMap<i32, usize>,
}

impl PartialEq for StatMap {
    fn eq(&self, other: &Self) -> bool {
        self.entries.len() == other.entries.len() && self.entries.iter().all(|(stat, v)| other.get(stat) == Some(*v))
    }
}

impl StatMap {
    pub fn new() -> Self {
        Self::default()
    }

    /// `map.get(stat)`.
    pub fn get(&self, stat: &Stat) -> Option<i32> {
        self.index.get(&stat.id).map(|&i| self.entries[i].1)
    }

    pub fn contains(&self, stat: &Stat) -> bool {
        self.index.contains_key(&stat.id)
    }

    /// `map.put(stat, value)`: a stat already there keeps its place.
    pub fn put(&mut self, stat: &'static Stat, value: i32) {
        match self.index.get(&stat.id) {
            Some(&i) => self.entries[i].1 = value,
            None => {
                self.index.insert(stat.id, self.entries.len());
                self.entries.push((stat, value));
            }
        }
    }

    /// `PlayerStats.add(map, stat, count)`: the old count (0 if none) plus `count`, wrapping as Java's int did.
    pub fn add(&mut self, stat: &'static Stat, count: i32) {
        let old = self.get(stat).unwrap_or(0);
        self.put(stat, old.wrapping_add(count));
    }

    /// The stats and their counts, in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&'static Stat, i32)> + '_ {
        self.entries.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Why `PlayerStats.parse` threw (a missing or misshapen field, a number that is not an int). `StatsSyncher.load`
/// caught it and read the file as nothing.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct StatsFileError(pub &'static str);

/// See the module docs.
pub struct PlayerStats {
    totals: StatMap,
    unsent: StatMap,
    changed: bool,
    syncher: StatsSyncher,
}

impl PlayerStats {
    /// `new PlayerStats(user, workDir)`: makes `stats/` in the game's folder, moves any `stats_*.dat` from the folder
    /// into it, and loads the player's files (the unsent counts now, the stats file in the background).
    pub fn new(user_name: &str, work_dir: &Path) -> Self {
        let dir = work_dir.join("stats");
        if !dir.exists() {
            let _ = std::fs::create_dir(&dir);
        }
        if let Ok(entries) = std::fs::read_dir(work_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(name) = name.to_str() else { continue };
                if name.starts_with("stats_") && name.ends_with(".dat") {
                    let file = dir.join(name);
                    if !file.exists() {
                        tracing::info!("Relocating {name}");
                        let _ = std::fs::rename(entry.path(), file);
                    }
                }
            }
        }
        let (syncher, unsent) = StatsSyncher::new(user_name, &dir);
        let mut player_stats = PlayerStats { totals: StatMap::new(), unsent: StatMap::new(), changed: false, syncher };
        player_stats.add_all(unsent);
        player_stats
    }

    /// `award(stat, count)`: counts it, to be saved.
    pub fn award(&mut self, stat: &'static Stat, count: i32) {
        self.unsent.add(stat, count);
        self.totals.add(stat, count);
        self.changed = true;
    }

    /// `getUnsent()`: a copy.
    pub fn get_unsent(&self) -> StatMap {
        self.unsent.clone()
    }

    /// `addAll(map)`: counts loaded from the unsent file. Java's map was null when nothing loaded; any map, even an
    /// empty one, marks the stats changed.
    pub fn add_all(&mut self, map: Option<StatMap>) {
        let Some(map) = map else { return };
        self.changed = true;
        for (stat, value) in map.iter() {
            self.unsent.add(stat, value);
            self.totals.add(stat, value);
        }
    }

    /// `mergeTotals(map)`: the stats file's counts, each added to this game's own.
    pub fn merge_totals(&mut self, map: Option<StatMap>) {
        let Some(map) = map else { return };
        for (stat, value) in map.iter() {
            let old = self.unsent.get(stat).unwrap_or(0);
            self.totals.put(stat, value.wrapping_add(old));
        }
    }

    /// `hasAchievement(achievement)`: whether it was ever counted, even by 0.
    pub fn has_achievement(&self, achievement: &Stat) -> bool {
        self.totals.contains(achievement)
    }

    /// `hasParent(achievement)`: whether the achievement it needs is unlocked, or it needs none.
    pub fn has_parent(&self, achievement: &Stat) -> bool {
        match stats().get_parent(achievement) {
            Some(parent) => self.has_achievement(parent),
            None => true,
        }
    }

    /// `getValue(stat)`.
    pub fn get_value(&self, stat: &Stat) -> i32 {
        self.totals.get(stat).unwrap_or(0)
    }

    /// The counts this player sees: the unsent ones plus the stats file's.
    pub fn totals(&self) -> &StatMap {
        &self.totals
    }

    /// Whether the stats thread is reading or writing a file.
    pub fn is_busy(&self) -> bool {
        self.syncher.is_busy()
    }

    /// `saveNow()`: writes the unsent file now, on this thread (after waiting up to 3 seconds for a save in the
    /// background). b1.7.3 called it on every change of screen, when a world opens or closes, and when the game
    /// stops.
    pub fn save_now(&mut self) {
        self.syncher.save_now(&self.unsent);
    }

    /// `tick()`, each client tick: saves the unsent file in the background every 100 ticks once anything was
    /// counted, and adds in the stats file once it is read.
    pub fn tick(&mut self) {
        if self.changed && self.syncher.can_save() {
            self.syncher.save_stats(self.get_unsent());
        }
        let received = self.syncher.tick();
        self.merge_totals(received);
    }

    /// `LocalPlayer.awardStat(stat, count)`: an achievement counts only once the one it needs is unlocked. Returns
    /// the achievement if this unlocked it, for the popup to show (`AchievementPopup.popup`).
    pub fn award_and_unlock(&mut self, stat: &'static Stat, count: i32) -> Option<&'static Stat> {
        if !stat.is_achievement() {
            self.award(stat, count);
            return None;
        }
        if !self.has_parent(stat) {
            return None;
        }
        let unlocked = (!self.has_achievement(stat)).then_some(stat);
        self.award(stat, count);
        unlocked
    }

    /// The client's own player's `awardStat` (b1.7.3: `MultiplayerLocalPlayer.awardStat`): it counts the stats its
    /// server does not (`Stat::counted_by_server`), as [`Self::award_and_unlock`] does. Returns the achievement to
    /// pop up.
    pub fn award_from_player(&mut self, stat: PlayerStat, count: i32) -> Option<&'static Stat> {
        let stat = stat.stat()?;
        if stat.counted_by_server() {
            return None;
        }
        self.award_and_unlock(stat, count)
    }

    /// An `IncreaseStat` from the server (b1.7.3: `MultiplayerLocalPlayer.awardServerStat`): counted as
    /// [`Self::award_and_unlock`] does, if it is one the server counts. Returns the achievement to pop up.
    pub fn award_from_server(&mut self, stat_id: i32, amount: i32) -> Option<&'static Stat> {
        let stat = stats().get_stat(stat_id)?;
        if !stat.counted_by_server() {
            return None;
        }
        self.award_and_unlock(stat, amount)
    }

    /// `PlayerStats.parse(json)`, the text of a stats file with its line ends taken out:
    /// - `Ok(Some(map))`: the counts, with an unknown stat skipped. A syntax error gives an empty map, as argo's
    ///   `InvalidSyntaxException` was caught there.
    /// - `Ok(None)`: the checksum did not match ("CHECKSUM MISMATCH").
    /// - `Err`: Java threw out of `parse`, and the file read as nothing.
    pub fn parse(json: &str) -> Result<Option<StatMap>, StatsFileError> {
        let units: Vec<u16> = json.encode_utf16().collect();
        let root = match json::parse(&units) {
            Ok(root) => root,
            Err(JsonError::Syntax(message)) => {
                tracing::warn!("a stats file is not JSON: {message}");
                return Ok(Some(StatMap::new()));
            }
            Err(JsonError::Other(what)) => return Err(StatsFileError(what)),
        };
        // getArrayNode("stats-change")
        let Some(JsonNode::Array(changes)) = root.field("stats-change") else {
            return Err(StatsFileError("no \"stats-change\" array"));
        };
        let mut map = StatMap::new();
        let mut data = String::new();
        for change in changes {
            let JsonNode::Object(fields) = change else { return Err(StatsFileError("a change is not an object")) };
            let Some((key, value)) = json::first_field(fields) else {
                return Err(StatsFileError("a change has no field"));
            };
            let id = parse_int(&String::from_utf16_lossy(key))?;
            let value = parse_int(&value.text().ok_or(StatsFileError("a count is not a number or text"))?)?;
            match stats().get_stat(id) {
                None => tracing::info!("{id} is not a valid stat"),
                Some(stat) => {
                    data.push_str(&format!("{},{value},", stat.map_id.unwrap_or("null")));
                    map.put(stat, value);
                }
            }
        }
        // getStringValue("checksum")
        let Some(JsonNode::String(checksum)) = root.field("checksum") else {
            return Err(StatsFileError("no \"checksum\" text"));
        };
        if SaltedMd5::new(Some("local")).hash(&data) != String::from_utf16_lossy(checksum) {
            tracing::warn!("CHECKSUM MISMATCH");
            return Ok(None);
        }
        Ok(Some(map))
    }

    /// `PlayerStats.toJson(name, sessionId, map)`: a stats file, with Windows line ends. The user block is left out
    /// without a name or a session id. The checksum is salted with the session id; the game's is always "local".
    pub fn to_json(name: Option<&str>, session_id: Option<&str>, map: &StatMap) -> String {
        let mut sb = String::from("{\r\n");
        let mut data = String::new();
        if let (Some(name), Some(session_id)) = (name, session_id) {
            sb.push_str("  \"user\":{\r\n");
            sb.push_str(&format!("    \"name\":\"{name}\",\r\n"));
            sb.push_str(&format!("    \"sessionid\":\"{session_id}\"\r\n"));
            sb.push_str("  },\r\n");
        }
        sb.push_str("  \"stats-change\":[");
        let mut first = true;
        for (stat, value) in map.iter() {
            if !first {
                sb.push_str("},");
            } else {
                first = false;
            }
            sb.push_str(&format!("\r\n    {{\"{}\":{value}", stat.id));
            data.push_str(&format!("{},{value},", stat.map_id.unwrap_or("null")));
        }
        if !first {
            sb.push('}');
        }
        sb.push_str("\r\n  ],\r\n");
        sb.push_str(&format!("  \"checksum\":\"{}\"\r\n", SaltedMd5::new(session_id).hash(&data)));
        sb.push('}');
        sb
    }
}

/// `Integer.parseInt(text)`: an optional sign and decimal digits, in range. Java also took digits of other scripts;
/// here only ASCII ones.
fn parse_int(text: &str) -> Result<i32, StatsFileError> {
    text.parse::<i32>().map_err(|_| StatsFileError("NumberFormatException"))
}
