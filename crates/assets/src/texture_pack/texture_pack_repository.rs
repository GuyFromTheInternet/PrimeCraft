//! The texture packs in the game folder's `texturepacks/`, and which is selected (Java:
//! `client.skins.TexturePackRepository`).
//!
//! The list is the game's own look first, then every file whose name ends in `.zip` (any case), in the order the
//! folder lists them (`File.listFiles`, which on Windows is the order `std::fs::read_dir` gives). A zip is read once per
//! `name:length:lastModified`: one that changes is read again as a new pack, which is not selected (Java made the new
//! object the selected one without opening it, so the textures then fell back on the game's own until it was chosen
//! again; that is kept). The selected pack is the one whose name is the options' `skin`.

use super::{DefaultTexturePack, FileTexturePack, TexturePack};
use crate::Assets;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// A pack in the list: the game's own, or a zip by its id.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Key {
    Default,
    File(String),
}

#[derive(Debug)]
pub struct TexturePackRepository {
    texture_packs: Vec<Key>,
    default_texture_pack: TexturePack,
    selected: Key,
    skin_cache: HashMap<String, TexturePack>,
    /// `texturepacks/` in the game folder; `None` without a game folder, when only the game's own look is listed.
    work_dir: Option<PathBuf>,
    chosen_skin_name: String,
}

impl TexturePackRepository {
    /// The packs in `game_dir`'s `texturepacks/`, made if it is missing, with the pack named `chosen_skin` (the
    /// options' `skin`) selected and opened. The game's own look is read through `assets`, which should have no pack
    /// set.
    pub fn new(game_dir: Option<&Path>, chosen_skin: &str, assets: &Assets) -> Self {
        let work_dir = game_dir.map(|dir| dir.join("texturepacks"));
        if let Some(dir) = &work_dir
            && !dir.exists()
            && let Err(e) = std::fs::create_dir_all(dir)
        {
            tracing::warn!("cannot make {}: {e}", dir.display());
        }
        let mut repository = Self {
            texture_packs: Vec::new(),
            default_texture_pack: TexturePack::Default(DefaultTexturePack::new(assets)),
            selected: Key::Default,
            skin_cache: HashMap::new(),
            work_dir,
            chosen_skin_name: chosen_skin.to_owned(),
        };
        repository.update_list();
        let selected = repository.selected.clone();
        repository.pack_mut(&selected).select();
        repository
    }

    /// The folder the packs are in, which the screen's "Open texture pack folder" opens.
    pub fn folder(&self) -> Option<&Path> {
        self.work_dir.as_deref()
    }

    /// Makes the pack at `index` in [`Self::get_all`] the selected one. False if it already was. When it changes, the
    /// caller saves its name as the options' `skin` ([`Self::chosen_skin_name`]) and reads the textures again.
    pub fn select_skin(&mut self, index: usize) -> bool {
        let Some(skin) = self.texture_packs.get(index).cloned() else { return false };
        if skin == self.selected {
            return false;
        }
        let old = self.selected.clone();
        self.pack_mut(&old).deselect();
        self.chosen_skin_name = self.pack(&skin).name().to_owned();
        self.selected = skin.clone();
        self.pack_mut(&skin).select();
        true
    }

    /// The name of the pack chosen last: the options' `skin`.
    pub fn chosen_skin_name(&self) -> &str {
        &self.chosen_skin_name
    }

    /// Lists the folder again: new zips are read, zips that are gone are let go, and the selection follows the chosen
    /// name (the game's own look if no pack has it).
    pub fn update_list(&mut self) {
        let mut near_chunks = vec![Key::Default];
        let mut selected = None;
        if let Some(dir) = self.work_dir.clone().filter(|d| d.is_dir()) {
            let files = match std::fs::read_dir(&dir) {
                Ok(files) => files.flatten().map(|f| f.path()).collect::<Vec<_>>(),
                Err(e) => {
                    tracing::warn!("cannot list {}: {e}", dir.display());
                    Vec::new()
                }
            };
            for file in files {
                let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let Ok(meta) = std::fs::metadata(&file) else { continue };
                if !meta.is_file() || !name.to_lowercase().ends_with(".zip") {
                    continue;
                }
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_millis() as i64);
                let id = format!("{name}:{}:{modified}", meta.len());
                if !self.skin_cache.contains_key(&id) {
                    let mut pack = FileTexturePack::new(&file);
                    pack.id = Some(id.clone());
                    pack.load();
                    self.skin_cache.insert(id.clone(), TexturePack::File(pack));
                }
                if self.skin_cache[&id].name() == self.chosen_skin_name {
                    selected = Some(Key::File(id.clone()));
                }
                near_chunks.push(Key::File(id));
            }
        }
        self.selected = selected.unwrap_or(Key::Default);
        let old = std::mem::take(&mut self.texture_packs);
        for gone in old.into_iter().filter(|k| !near_chunks.contains(k)) {
            if let Key::File(id) = &gone
                && let Some(mut pack) = self.skin_cache.remove(id)
            {
                pack.unload();
            }
        }
        self.texture_packs = near_chunks;
    }

    /// The packs, the game's own first.
    pub fn get_all(&self) -> Vec<&TexturePack> {
        self.texture_packs.iter().map(|k| self.pack(k)).collect()
    }

    pub fn len(&self) -> usize {
        self.texture_packs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.texture_packs.is_empty()
    }

    /// The selected pack, whose files the textures are read from.
    pub fn selected(&self) -> &TexturePack {
        self.pack(&self.selected)
    }

    /// Whether the pack at `index` in [`Self::get_all`] is the selected one.
    pub fn is_selected(&self, index: usize) -> bool {
        self.texture_packs.get(index) == Some(&self.selected)
    }

    fn pack(&self, key: &Key) -> &TexturePack {
        match key {
            Key::Default => &self.default_texture_pack,
            Key::File(id) => &self.skin_cache[id],
        }
    }

    fn pack_mut(&mut self, key: &Key) -> &mut TexturePack {
        match key {
            Key::Default => &mut self.default_texture_pack,
            Key::File(id) => self.skin_cache.get_mut(id).expect("a listed pack is cached"),
        }
    }
}
