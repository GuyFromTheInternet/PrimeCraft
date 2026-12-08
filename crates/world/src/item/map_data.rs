//! `world.level.storage.MapSavedData`: one map's picture (128 × 128 colour bytes), where it is centred, its scale,
//! and who is carrying it.
//!
//! A colour byte is a [`crate::material::material_tint`] id times 4 plus a brightness (0 dark, 1 plain, 2 light).
//! The server sends each viewer the columns that changed and the markers (WP12); the client writes them in with
//! [`MapSavedData::handle_data`].
//!
//! Java's viewers held their players. Here they hold the player's id, and the level finds the player.

use crate::entity::player::Player;
use crate::item::ItemStack;
use crate::level::Level;
use crate::saved_data::{SavedData, SavedDataBase};
use pc_core::EntityId;
use pc_nbt::CompoundTag;
use std::any::Any;

/// `MapSavedData.MapMarker`: a player's arrow on the map. `x` and `z` are in half pixels from the centre; `rotation`
/// in sixteenths of a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapMarker {
    pub type_: i8,
    pub x: i8,
    pub z: i8,
    pub rotation: i8,
}

/// `MapSavedData.MapViewer`: a player carrying the map, and which columns it has yet to be sent (`-1` when sent).
#[derive(Clone, Debug)]
pub struct MapViewer {
    pub player: EntityId,
    pub y_min: [i32; 128],
    pub y_max: [i32; 128],
    column: i32,
    marker_delay: i32,
    sent_markers: Option<Vec<u8>>,
}

impl MapViewer {
    /// `new MapViewer(player)`: every column to be sent, whole.
    pub fn new(player: EntityId) -> Self {
        MapViewer { player, y_min: [0; 128], y_max: [127; 128], column: 0, marker_delay: 0, sent_markers: None }
    }

    /// `getData(item)` (the server's): every fifth call the markers if they changed (`[1, type + rot * 16, x, z, ...]`),
    /// otherwise one column that changed (`[0, x, y0, colours...]`), trying 10 columns in the order `column * 11 % 128`;
    /// `None` when there is nothing to send.
    fn get_data(&mut self, markers: &[MapMarker], colors: &[u8]) -> Option<Vec<u8>> {
        self.marker_delay -= 1;
        if self.marker_delay < 0 {
            self.marker_delay = 4;
            let mut sent = vec![0u8; markers.len() * 3 + 1];
            sent[0] = 1;
            for (i, m) in markers.iter().enumerate() {
                sent[i * 3 + 1] = (m.type_ as i32 + (m.rotation as i32 & 15) * 16) as u8;
                sent[i * 3 + 2] = m.x as u8;
                sent[i * 3 + 3] = m.z as u8;
            }
            if self.sent_markers.as_ref() != Some(&sent) {
                self.sent_markers = Some(sent.clone());
                return Some(sent);
            }
        }
        for _ in 0..10 {
            let x = (self.column.wrapping_mul(11) % 128) as usize;
            self.column = self.column.wrapping_add(1);
            if self.y_min[x] >= 0 {
                let ys = self.y_max[x] - self.y_min[x] + 1;
                let y0 = self.y_min[x];
                let mut data = vec![0u8; (ys + 3) as usize];
                data[0] = 0;
                data[1] = x as u8;
                data[2] = y0 as u8;
                for j in 0..data.len() - 3 {
                    data[j + 3] = colors[(j as i32 + y0) as usize * 128 + x];
                }
                self.y_max[x] = -1;
                self.y_min[x] = -1;
                return Some(data);
            }
        }
        None
    }
}

/// See the module docs.
#[derive(Clone, Debug)]
pub struct MapSavedData {
    pub base: SavedDataBase,
    pub x_center: i32,
    pub z_center: i32,
    pub dimension: i8,
    /// 0-4: each pixel is `1 << scale` blocks across.
    pub scale: i8,
    /// The pixels, row by row (`x + z * 128`). 16384 of them, unless a file held another count with a size of
    /// 128 × 128, which Java took as it was.
    pub colors: Vec<u8>,
    pub tick_count: i32,
    pub viewers: Vec<MapViewer>,
    pub markers: Vec<MapMarker>,
}

impl MapSavedData {
    /// `new MapSavedData(id)`: blank, centred on 0, 0.
    pub fn new(id: &str) -> Self {
        MapSavedData {
            base: SavedDataBase::new(id),
            x_center: 0,
            z_center: 0,
            dimension: 0,
            scale: 0,
            colors: vec![0; 16384],
            tick_count: 0,
            viewers: Vec::new(),
            markers: Vec::new(),
        }
    }

    /// A new map's data, for the store to read a file into.
    pub fn boxed(id: &str) -> Box<dyn SavedData> {
        Box::new(Self::new(id))
    }

    /// `setDirty()`.
    pub fn set_dirty(&mut self) {
        (self as &mut dyn SavedData).set_dirty();
    }

    /// `updateViewers(player, item)`: the player ticking the map becomes a viewer, and the markers are made again,
    /// one for each viewer still carrying it in the map's dimension and within its edges. Viewers that left, or no
    /// longer carry it, stop being viewers.
    ///
    /// Two b1.7.3 quirks are kept: every marker turns the way the ticking player faces (Java used `player`, not the
    /// viewer's), and the viewer after one that is dropped is skipped that tick (the list shrinks under its index).
    /// A viewer the level no longer has counts as gone. The ticking player's map is out of its slot while it ticks
    /// (see `Inventory.tick`), so that player counts as carrying it, as in Java.
    pub fn update_viewers(&mut self, player: &dyn Player, item: &ItemStack, level: &Level) {
        let ticking = player.base().id;
        if !self.viewers.iter().any(|v| v.player == ticking) {
            self.viewers.push(MapViewer::new(ticking));
        }
        self.markers.clear();
        let mut i = 0;
        while i < self.viewers.len() {
            let id = self.viewers[i].player;
            let viewer = if id == ticking {
                Some((player, true))
            } else {
                level.entities.get(id).and_then(|e| e.as_player()).map(|p| (p, p.player().inventory.contains(item)))
            };
            match viewer {
                Some((viewer, carries)) if !viewer.base().removed && carries => {
                    let b = viewer.base();
                    let size = (1 << self.scale) as f32;
                    let xd = (b.x - self.x_center as f64) as f32 / size;
                    let zd = (b.z - self.z_center as f64) as f32 / size;
                    let rw = 64i8;
                    let rh = 64i8;
                    if xd >= -rw as f32 && zd >= -rh as f32 && xd <= rw as f32 && zd <= rh as f32 {
                        let type_ = 0;
                        let x = ((xd * 2.0) as f64 + 0.5) as i32 as i8;
                        let z = ((zd * 2.0) as f64 + 0.5) as i32 as i8;
                        let mut rot = ((player.base().y_rot * 16.0 / 360.0) as f64 + 0.5) as i32 as i8;
                        if self.dimension < 0 {
                            let tt = self.tick_count / 10;
                            rot = ((tt.wrapping_mul(tt).wrapping_mul(34187121).wrapping_add(tt.wrapping_mul(121))
                                >> 15)
                                & 15) as i8;
                        }
                        if viewer.player().dimension == self.dimension as i32 {
                            self.markers.push(MapMarker { type_, x, z, rotation: rot });
                        }
                    }
                }
                _ => {
                    self.viewers.remove(i);
                }
            }
            i += 1;
        }
    }

    /// `setColumnDirty(x, y0, y1)`: the column changed from `y0` to `y1`; each viewer is to be sent at least that.
    pub fn set_column_dirty(&mut self, x: i32, y0: i32, y1: i32) {
        self.set_dirty();
        let x = x as usize;
        for viewer in &mut self.viewers {
            if viewer.y_min[x] < 0 || viewer.y_min[x] > y0 {
                viewer.y_min[x] = y0;
            }
            if viewer.y_max[x] < 0 || viewer.y_max[x] < y1 {
                viewer.y_max[x] = y1;
            }
        }
    }

    /// `getData(item, level, player)` (the server's): what to send this player next, if it is a viewer.
    pub fn get_data(&mut self, player: EntityId) -> Option<Vec<u8>> {
        let viewer = self.viewers.iter_mut().find(|v| v.player == player)?;
        viewer.get_data(&self.markers, &self.colors)
    }

    /// `handleData(data)` (the client's): a column of colours (`[0, x, y0, ...]`) or the markers (`[1, ...]`).
    pub fn handle_data(&mut self, data: &[u8]) {
        if data[0] == 0 {
            let x = data[1] as usize;
            let y = data[2] as usize;
            for i in 0..data.len() - 3 {
                self.colors[(i + y) * 128 + x] = data[i + 3];
            }
            self.set_dirty();
        } else if data[0] == 1 {
            self.markers.clear();
            for i in 0..(data.len() - 1) / 3 {
                let b = data[i * 3 + 1] as i8;
                self.markers.push(MapMarker {
                    type_: b % 16,
                    x: data[i * 3 + 2] as i8,
                    z: data[i * 3 + 3] as i8,
                    rotation: b / 16,
                });
            }
        }
    }
}

impl SavedData for MapSavedData {
    fn base(&self) -> &SavedDataBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut SavedDataBase {
        &mut self.base
    }

    /// `load(tag)`: the scale is kept to 0-4. A picture that is not 128 × 128 is copied in centred; Java's bounds test
    /// (`yt >= 0 || yt < 128`) is always true, so one larger than 128 runs off the array (Java threw there; here it
    /// panics).
    fn load(&mut self, tag: &CompoundTag) {
        self.dimension = tag.get_byte("dimension");
        self.x_center = tag.get_int("xCenter");
        self.z_center = tag.get_int("zCenter");
        self.scale = tag.get_byte("scale");
        if self.scale < 0 {
            self.scale = 0;
        }
        if self.scale > 4 {
            self.scale = 4;
        }
        let w = tag.get_short("width") as i32;
        let h = tag.get_short("height") as i32;
        if w == 128 && h == 128 {
            self.colors = tag.get_byte_array("colors").to_vec();
        } else {
            let colors = tag.get_byte_array("colors");
            self.colors = vec![0; 16384];
            let xo = (128 - w) / 2;
            let yo = (128 - h) / 2;
            for i in 0..h {
                let yt = i + yo;
                for j in 0..w {
                    let xt = j + xo;
                    self.colors[(xt + yt * 128) as usize] = colors[(j + i * w) as usize];
                }
            }
        }
    }

    /// `save(tag)`: always 128 × 128.
    fn save(&self, tag: &mut CompoundTag) {
        tag.put_byte("dimension", self.dimension);
        tag.put_int("xCenter", self.x_center);
        tag.put_int("zCenter", self.z_center);
        tag.put_byte("scale", self.scale);
        tag.put_short("width", 128);
        tag.put_short("height", 128);
        tag.put_byte_array("colors", self.colors.clone());
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
