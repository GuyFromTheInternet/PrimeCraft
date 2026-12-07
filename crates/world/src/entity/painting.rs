//! `world.entity.Painting`: a picture hung on a wall. It checks every 100 ticks that its wall is still whole and its
//! space clear, and drops as an item when not, or when hit or moved.

use crate::entity::EntityKind;
use crate::entity::entity::{Entity, EntityBase, Source, no_cubes, with_cubes};
use crate::entity::item::item_entity::ItemEntity;
use crate::ids::item;
use crate::item::ItemStack;
use crate::level::Level;
use pc_core::mth;
use pc_nbt::CompoundTag;

/// `Painting.Motive`: the pictures, in Java's order, with their save names, texture names and sizes in pixels.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Motive {
    pub name: &'static str,
    /// The image is /textures/painting/<texture_name>.png.
    pub texture_name: &'static str,
    pub w: i32,
    pub h: i32,
}

const fn motive(name: &'static str, texture_name: &'static str, w: i32, h: i32) -> Motive {
    Motive { name, texture_name, w, h }
}

/// `Motive.values()`.
pub const MOTIVES: [Motive; 25] = [
    motive("Kebab", "kebab", 16, 16),
    motive("Aztec", "aztec", 16, 16),
    motive("Alban", "alban", 16, 16),
    motive("Aztec2", "aztec2", 16, 16),
    motive("Bomb", "bomb", 16, 16),
    motive("Plant", "plant", 16, 16),
    motive("Wasteland", "wasteland", 16, 16),
    motive("Pool", "pool", 32, 16),
    motive("Courbet", "courbet", 32, 16),
    motive("Sea", "sea", 32, 16),
    motive("Sunset", "sunset", 32, 16),
    motive("Creebet", "creebet", 32, 16),
    motive("Wanderer", "wanderer", 16, 32),
    motive("Graham", "graham", 16, 32),
    motive("Match", "match", 32, 32),
    motive("Bust", "bust", 32, 32),
    motive("Stage", "stage", 32, 32),
    motive("Void", "void", 32, 32),
    motive("SkullAndRoses", "skull_and_roses", 32, 32),
    motive("Fighters", "fighters", 64, 32),
    motive("Pointer", "pointer", 64, 64),
    motive("Pigscene", "pigscene", 64, 64),
    motive("BurningSkull", "burning_skull", 64, 64),
    motive("Skeleton", "skeleton", 64, 48),
    motive("DonkeyKong", "donkey_kong", 64, 48),
];

/// `Motive.MAX_MOTIVE_NAME_LENGTH`.
pub const MAX_MOTIVE_NAME_LENGTH: usize = "SkullAndRoses".len();

/// See the module docs.
#[derive(Clone, Debug)]
pub struct Painting {
    pub entity: EntityBase,
    pub check_interval: i32,
    /// Which way it faces: 0 to 3.
    pub dir: i32,
    pub x_tile: i32,
    pub y_tile: i32,
    pub z_tile: i32,
    /// The picture; none only in a painting made for loading, until it is read.
    pub motive: Option<Motive>,
}

crate::entity_deref!(Painting, entity, EntityBase);

impl Painting {
    /// `new Painting(level)`, for loading.
    pub fn empty(level: &Level) -> Self {
        let mut entity = EntityBase::new(level.next_entity_id());
        entity.height_offset = 0.0;
        entity.set_size(0.5, 0.5);
        Painting { entity, check_interval: 0, dir: 0, x_tile: 0, y_tile: 0, z_tile: 0, motive: None }
    }

    /// `new Painting(level, x, y, z, dir)`: hung on the wall at a block, a random picture of those that fit there.
    pub fn new(level: &Level, x_tile: i32, y_tile: i32, z_tile: i32, dir: i32) -> Self {
        let mut p = Self::empty(level);
        p.x_tile = x_tile;
        p.y_tile = y_tile;
        p.z_tile = z_tile;
        let mut fits = Vec::new();
        for m in MOTIVES {
            p.motive = Some(m);
            p.set_dir(dir);
            if p.survives(level) {
                fits.push(m);
            }
        }
        if !fits.is_empty() {
            let i = p.entity.random.next_int_bounded(fits.len() as i32);
            p.motive = Some(fits[i as usize]);
        }
        p.set_dir(dir);
        p
    }

    /// `new Painting(level, x, y, z, dir, motiveName)`: a given picture, as the server sends it.
    pub fn new_named(level: &Level, x: i32, y: i32, z: i32, dir: i32, motive_name: &str) -> Self {
        let mut p = Self::empty(level);
        p.x_tile = x;
        p.y_tile = y;
        p.z_tile = z;
        p.motive = MOTIVES.iter().copied().find(|m| m.name == motive_name);
        p.set_dir(dir);
        p
    }

    fn motive(&self) -> Motive {
        self.motive.expect("a painting has a motive")
    }

    /// `setDir(dir)`: faces it and places its box against the wall.
    pub fn set_dir(&mut self, dir: i32) {
        let m = self.motive();
        self.dir = dir;
        let b = &mut self.entity;
        b.y_rot = (dir * 90) as f32;
        b.y_rot_o = b.y_rot;
        let mut w = m.w as f32;
        let mut h = m.h as f32;
        let mut d = m.w as f32;
        if dir != 0 && dir != 2 {
            w = 0.5;
        } else {
            d = 0.5;
        }
        w /= 32.0;
        h /= 32.0;
        d /= 32.0;
        let mut x = self.x_tile as f32 + 0.5;
        let mut y = self.y_tile as f32 + 0.5;
        let mut z = self.z_tile as f32 + 0.5;
        let offset = 0.5625f32;
        match dir {
            0 => z -= offset,
            1 => x -= offset,
            2 => z += offset,
            3 => x += offset,
            _ => {}
        }
        match dir {
            0 => x -= offs(m.w),
            1 => z += offs(m.w),
            2 => x += offs(m.w),
            3 => z -= offs(m.w),
            _ => {}
        }
        y += offs(m.h);
        b.set_pos(x as f64, y as f64, z as f64);
        let ss = -0.00625f32;
        b.bb = pc_core::Aabb::new(
            (x - w - ss) as f64,
            (y - h - ss) as f64,
            (z - d - ss) as f64,
            (x + w + ss) as f64,
            (y + h + ss) as f64,
            (z + d + ss) as f64,
        );
    }

    /// `survives()`: its space is clear of blocks and other paintings, and the wall behind is solid all over.
    pub fn survives(&self, level: &Level) -> bool {
        let bb = self.bb;
        if !with_cubes(|boxes| no_cubes(level, self, &bb, boxes)) {
            return false;
        }
        let m = self.motive();
        let ws = m.w / 16;
        let hs = m.h / 16;
        let mut xt = self.x_tile;
        let mut zt = self.z_tile;
        let half_w = (m.w as f32 / 32.0) as f64;
        if self.dir == 0 || self.dir == 2 {
            xt = mth::floor_f64(self.x - half_w);
        }
        if self.dir == 1 || self.dir == 3 {
            zt = mth::floor_f64(self.z - half_w);
        }
        let yt = mth::floor_f64(self.y - (m.h as f32 / 32.0) as f64);
        for i in 0..ws {
            for j in 0..hs {
                let material = if self.dir != 0 && self.dir != 2 {
                    level.get_material(self.x_tile, yt + j, zt + i)
                } else {
                    level.get_material(xt + i, yt + j, self.z_tile)
                };
                if !material.is_solid() {
                    return false;
                }
            }
        }
        crate::level::with_entity_query(|entities| {
            level.get_entities_into(Some(self.id), &bb, entities);
            !entities.iter().any(|&id| level.entities.get(id).is_some_and(|e| e.kind() == EntityKind::Painting))
        })
    }

    /// Takes it down as an item.
    fn drop_as_item(&mut self, level: &mut Level) {
        self.remove(level);
        let ie = ItemEntity::new(level, self.x, self.y, self.z, ItemStack::new(item::PAINTING, 1, 0));
        level.add_entity(Box::new(ie));
    }
}

/// `offs(size)`: half a block for pictures 32 or 64 pixels across.
fn offs(size: i32) -> f32 {
    if size == 32 || size == 64 { 0.5 } else { 0.0 }
}

impl Entity for Painting {
    crate::entity_common!(EntityKind::Painting);

    fn tick(&mut self, level: &mut Level) {
        let check = self.check_interval;
        self.check_interval += 1;
        if check == 100 && !level.is_online {
            self.check_interval = 0;
            if !self.survives(level) {
                self.drop_as_item(level);
            }
        }
    }

    fn is_pickable(&self) -> bool {
        true
    }

    fn hurt(&mut self, level: &mut Level, source: Source<'_>, dmg: i32) -> bool {
        let _ = (source, dmg);
        if !self.removed && !level.is_online {
            self.remove(level);
            self.mark_hurt();
            let ie = ItemEntity::new(level, self.x, self.y, self.z, ItemStack::new(item::PAINTING, 1, 0));
            level.add_entity(Box::new(ie));
        }
        true
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        tag.put_byte("Dir", self.dir as i8);
        tag.put_string("Motive", self.motive().name);
        tag.put_int("TileX", self.x_tile);
        tag.put_int("TileY", self.y_tile);
        tag.put_int("TileZ", self.z_tile);
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        self.dir = tag.get_byte("Dir") as i32;
        self.x_tile = tag.get_int("TileX");
        self.y_tile = tag.get_int("TileY");
        self.z_tile = tag.get_int("TileZ");
        let name = tag.get_string("Motive");
        if let Some(m) = MOTIVES.iter().copied().find(|m| m.name == name) {
            self.motive = Some(m);
        }
        if self.motive.is_none() {
            self.motive = Some(MOTIVES[0]);
        }
        self.set_dir(self.dir);
    }

    /// Any movement knocks it down.
    fn move_(&mut self, level: &mut Level, xa: f64, ya: f64, za: f64) {
        if !level.is_online && xa * xa + ya * ya + za * za > 0.0 {
            self.drop_as_item(level);
        }
    }

    /// Any push knocks it down.
    fn push(&mut self, level: &mut Level, xa: f64, ya: f64, za: f64) {
        if !level.is_online && xa * xa + ya * ya + za * za > 0.0 {
            self.drop_as_item(level);
        }
    }
}
