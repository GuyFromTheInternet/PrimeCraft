//! Data a level keeps in its own file under `data/`, such as each map (Java:
//! `net.minecraft.world.level.storage.SavedData`).
//!
//! [`SavedData`] is the class a kind of saved data extends: maps (`MapSavedData`, WP06) implement it. The store that
//! reads and writes their files is pc_storage's `SavedDataStorage` (WP10), which the level reaches through
//! [`SavedDataStore`]: Java's `Level.getSavedData`, `setSavedData` and `getNextSavedDataId`. This crate knows nothing
//! of files, so the store is a trait here.

use pc_nbt::CompoundTag;
use std::any::Any;
use std::collections::HashMap;

/// `SavedData`'s fields: its id, which names its file (`data/<id>.dat`), and whether it changed since it was saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedDataBase {
    pub id: String,
    dirty: bool,
}

impl SavedDataBase {
    /// `new SavedData(id)`: not dirty.
    pub fn new(id: impl Into<String>) -> Self {
        SavedDataBase { id: id.into(), dirty: false }
    }
}

/// `SavedData`. Each kind reads and writes its own fields; the store wraps them in the file's `data` compound.
pub trait SavedData: Any + Send + Sync {
    fn base(&self) -> &SavedDataBase;

    fn base_mut(&mut self) -> &mut SavedDataBase;

    /// `load`: reads the fields from the `data` compound of its file.
    fn load(&mut self, tag: &CompoundTag);

    /// `save`: writes the fields into the `data` compound of its file.
    fn save(&self, tag: &mut CompoundTag);

    fn as_any(&self) -> &dyn Any;

    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl dyn SavedData + '_ {
    /// `id`.
    pub fn id(&self) -> &str {
        &self.base().id
    }

    /// `setDirty()`: it changed, and the next save writes it.
    pub fn set_dirty(&mut self) {
        self.set_dirty_to(true);
    }

    /// `setDirty(dirty)`.
    pub fn set_dirty_to(&mut self, dirty: bool) {
        self.base_mut().dirty = dirty;
    }

    /// `isDirty()`.
    pub fn is_dirty(&self) -> bool {
        self.base().dirty
    }

    pub fn downcast_ref<T: SavedData>(&self) -> Option<&T> {
        self.as_any().downcast_ref::<T>()
    }

    pub fn downcast_mut<T: SavedData>(&mut self) -> Option<&mut T> {
        self.as_any_mut().downcast_mut::<T>()
    }
}

/// Makes an empty saved data of one kind for an id: Java's `clazz.getConstructor(String.class).newInstance(id)`.
pub type SavedDataFactory<'a> = &'a dyn Fn(&str) -> Box<dyn SavedData>;

/// What the level asks of its saved data: `Level.getSavedData`, `setSavedData` and `getNextSavedDataId`, which Java
/// passed on to the level's `SavedDataStorage`.
pub trait SavedDataStore: Send {
    /// `getSavedData(clazz, id)`: the data under `id`, read from its file with `make` the first time it is asked for,
    /// or `None` if there is neither.
    fn get_saved_data(&mut self, id: &str, make: SavedDataFactory<'_>) -> Option<&mut dyn SavedData>;

    /// `setSavedData(id, data)`: keeps `data` under `id`, in place of what was there.
    fn set_saved_data(&mut self, id: &str, data: Box<dyn SavedData>);

    /// `getNextSavedDataId(id)`: the next number for `id` (0 first), counted in `data/idcounts.dat`.
    fn get_next_saved_data_id(&mut self, id: &str) -> i32;

    /// `save()`: writes the data that changed (the level's save, `saveLevelData`). A store without files keeps it.
    fn save_all(&mut self) {}
}

/// A store that only holds its data, with no files: Java's `SavedDataStorage` made without a level storage (the
/// client's levels, and a level before the server gives it its own). Nothing is ever read, and the counters start at
/// 0 and wrap as shorts.
#[derive(Default)]
pub struct MemorySavedData {
    data: HashMap<String, Box<dyn SavedData>>,
    id_counts: HashMap<String, i16>,
}

impl SavedDataStore for MemorySavedData {
    fn get_saved_data(&mut self, id: &str, make: SavedDataFactory<'_>) -> Option<&mut dyn SavedData> {
        let _ = make;
        self.data.get_mut(id).map(|data| &mut **data as &mut dyn SavedData)
    }

    fn set_saved_data(&mut self, id: &str, data: Box<dyn SavedData>) {
        self.data.insert(id.to_owned(), data);
    }

    fn get_next_saved_data_id(&mut self, id: &str) -> i32 {
        let count = self.id_counts.get(id).map_or(0, |count| count.wrapping_add(1));
        self.id_counts.insert(id.to_owned(), count);
        count as i32
    }
}
