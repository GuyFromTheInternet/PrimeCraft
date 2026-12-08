//! A level's saved data, each in its own gzipped file under `data/`, and the id counters in `data/idcounts.dat`
//! (Java: `world.level.storage.SavedDataStorage`).
//!
//! Maps are the only saved data in b1.7.3 (`map_<n>`, with `map` counted in `idcounts`). A data file's root holds
//! the data in a `data` compound. `idcounts.dat` is the odd one: plain NBT, not gzipped, holding one short per id.

use crate::level_storage::{DataFiles, LevelStorage};
use pc_nbt::{CompoundTag, Tag};
use pc_world::saved_data::{SavedData, SavedDataFactory, SavedDataStore};
use std::collections::HashMap;

/// `SavedDataStorage`.
pub struct SavedDataStorage {
    /// `levelStorage`'s data files, or `None` for a storage without files.
    files: Option<DataFiles>,
    /// `dataMap`.
    data_map: HashMap<String, Box<dyn SavedData>>,
    /// `dataList`: the ids in the order the data came, which is the order it is saved in.
    data_list: Vec<String>,
    /// `idCounts`: Java's `HashMap<String, Short>`, kept as a compound of shorts, which iterates in the same order.
    id_counts: CompoundTag,
}

impl SavedDataStorage {
    /// `new SavedDataStorage(levelStorage)`: reads the id counters.
    pub fn new(files: Option<DataFiles>) -> Self {
        let mut storage =
            SavedDataStorage { files, data_map: HashMap::new(), data_list: Vec::new(), id_counts: CompoundTag::new() };
        storage.load_id_counts();
        storage
    }

    /// The saved data of a level storage.
    pub fn for_storage(storage: &dyn LevelStorage) -> Self {
        Self::new(storage.data_files())
    }

    /// `get(clazz, id)`: the data under `id`; read from `data/<id>.dat` with an empty one `make` gives the first time,
    /// or `None` if it is neither held nor in a file. As in Java, data whose file fails to read is kept as `make`
    /// gave it (or as far as `load` got), and the failure is logged.
    pub fn get(&mut self, id: &str, make: SavedDataFactory<'_>) -> Option<&mut dyn SavedData> {
        if !self.data_map.contains_key(id) {
            let data = self.read(id, make)?;
            self.data_map.insert(id.to_owned(), data);
            self.data_list.push(id.to_owned());
        }
        self.data_map.get_mut(id).map(|data| &mut **data as &mut dyn SavedData)
    }

    fn read(&self, id: &str, make: SavedDataFactory<'_>) -> Option<Box<dyn SavedData>> {
        let files = self.files.as_ref()?;
        let bytes = match files.read(id) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return None,
            Err(e) => {
                tracing::error!("{}: {e}", files.path(id).display());
                return None;
            }
        };
        let mut data = make(id);
        let loaded = pc_nbt::read_compressed(&bytes).and_then(|(_, root)| {
            data.load(root.try_get_compound("data")?);
            Ok(())
        });
        if let Err(e) = loaded {
            tracing::error!("{}: {e}", files.path(id).display());
        }
        Some(data)
    }

    /// `set(id, data)`: holds `data` under `id`, in place of what was there, at the end of the save order.
    pub fn set(&mut self, id: &str, data: Box<dyn SavedData>) {
        if self.data_map.remove(id).is_some() {
            self.data_list.retain(|held| held != id);
        }
        self.data_map.insert(id.to_owned(), data);
        self.data_list.push(id.to_owned());
    }

    /// `save()`: writes each dirty data, in the order they came, and marks it clean.
    pub fn save(&mut self) {
        for id in &self.data_list {
            let Some(data) = self.data_map.get_mut(id) else { continue };
            if data.is_dirty() {
                Self::save_one(self.files.as_ref(), &**data);
                data.set_dirty_to(false);
            }
        }
    }

    /// `save(savedData)`: `data/<its id>.dat`, its root holding `data`, gzipped. Written in the background.
    fn save_one(files: Option<&DataFiles>, data: &dyn SavedData) {
        let Some(files) = files else { return };
        let mut tag = CompoundTag::new();
        data.save(&mut tag);
        let mut root = CompoundTag::new();
        root.put_compound("data", tag);
        match pc_nbt::write_compressed("", &root) {
            Ok(bytes) => files.write(&data.base().id, bytes),
            Err(e) => tracing::error!("{}: {e}", files.path(&data.base().id).display()),
        }
    }

    /// `loadIdCounts()`: the shorts in `idcounts.dat`, in the file's order; other tags are ignored.
    fn load_id_counts(&mut self) {
        self.id_counts = CompoundTag::new();
        let Some(files) = &self.files else { return };
        let read = files.read("idcounts").map(|bytes| bytes.map(|b| pc_nbt::read(&b)));
        match read {
            Ok(None) => {}
            Ok(Some(Ok((_, tag)))) => {
                for (name, value) in tag.iter() {
                    if let Tag::Short(count) = value {
                        self.id_counts.put_short(name.to_owned(), *count);
                    }
                }
            }
            Ok(Some(Err(e))) => tracing::error!("{}: {e}", files.path("idcounts").display()),
            Err(e) => tracing::error!("{}: {e}", files.path("idcounts").display()),
        }
    }

    /// Every counter, in the order `idcounts.dat` is written in.
    pub fn id_counts(&self) -> Vec<(&str, i16)> {
        self.id_counts
            .iter()
            .filter_map(|(name, value)| match value {
                Tag::Short(count) => Some((name, *count)),
                _ => None,
            })
            .collect()
    }

    /// The counter for `id`, if it has one.
    pub fn id_count(&self, id: &str) -> Option<i16> {
        match self.id_counts.get(id) {
            Some(Tag::Short(count)) => Some(*count),
            _ => None,
        }
    }

    /// `getNextId(id)`: 0 the first time, then one more each time (a short, so it wraps), written to `idcounts.dat`
    /// at once.
    pub fn get_next_id(&mut self, id: &str) -> i32 {
        let count = self.id_count(id).map_or(0, |count| count.wrapping_add(1));
        self.id_counts.put_short(id.to_owned(), count);
        let Some(files) = &self.files else { return count as i32 };
        let mut tag = CompoundTag::new();
        for (name, value) in self.id_counts.iter() {
            if let Tag::Short(value) = value {
                tag.put_short(name.to_owned(), *value);
            }
        }
        match pc_nbt::write("", &tag) {
            Ok(bytes) => files.write("idcounts", bytes),
            Err(e) => tracing::error!("{}: {e}", files.path("idcounts").display()),
        }
        count as i32
    }

    /// Waits until every queued write is done.
    pub fn flush(&self) {
        if let Some(files) = &self.files {
            files.flush();
        }
    }
}

impl SavedDataStore for SavedDataStorage {
    fn get_saved_data(&mut self, id: &str, make: SavedDataFactory<'_>) -> Option<&mut dyn SavedData> {
        self.get(id, make)
    }

    fn set_saved_data(&mut self, id: &str, data: Box<dyn SavedData>) {
        self.set(id, data);
    }

    fn get_next_saved_data_id(&mut self, id: &str) -> i32 {
        self.get_next_id(id)
    }

    fn save_all(&mut self) {
        self.save();
    }
}
