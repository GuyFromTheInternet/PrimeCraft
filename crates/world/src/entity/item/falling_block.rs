//! `world.entity.item.FallingTile`: a block of sand or gravel falling. PrimeCraft's version: it takes over from the
//! block in the same tick the block goes, and when it lands it lies a tick where it landed, drawn just where the block
//! will be, before it becomes that block, so the block never shows twice, nor not at all.

use crate::block::sand;
use crate::entity::EntityKind;
use crate::entity::entity::{Entity, EntityBase, spawn_at_location};
use crate::level::Level;
use pc_core::mth;
use pc_nbt::CompoundTag;

/// See the module docs.
#[derive(Clone, Debug)]
pub struct FallingBlock {
    pub entity: EntityBase,
    pub tile: i32,
    pub time: i32,
    /// Ticks it has lain where it landed; -1 while it falls.
    pub resting: i32,
}

crate::entity_deref!(FallingBlock, entity, EntityBase);

impl FallingBlock {
    /// `new FallingTile(level)`, for loading. Java's left it the default size.
    pub fn empty(level: &Level) -> Self {
        FallingBlock { entity: EntityBase::new(level.next_entity_id()), tile: 0, time: 0, resting: -1 }
    }

    /// `new FallingTile(level, x, y, z, tile)`.
    pub fn new(level: &Level, x: f64, y: f64, z: f64, tile: i32) -> Self {
        let mut f = Self::empty(level);
        f.tile = tile;
        let b = &mut f.entity;
        b.blocks_building = true;
        b.set_size(0.98, 0.98);
        b.height_offset = b.bb_height / 2.0;
        b.set_pos(x, y, z);
        b.xd = 0.0;
        b.yd = 0.0;
        b.zd = 0.0;
        // Where it was last tick, which it is drawn from until its first tick: where it is, as moveTo would set it.
        b.x_old = x;
        b.xo = x;
        b.y_old = y;
        b.yo = y;
        b.z_old = z;
        b.zo = z;
        f
    }
}

impl Entity for FallingBlock {
    crate::entity_common!(EntityKind::FallingBlock);

    fn make_step_sound(&self) -> bool {
        false
    }

    fn is_pickable(&self) -> bool {
        !self.removed
    }

    fn tick(&mut self, level: &mut Level) {
        if self.tile == 0 {
            self.remove(level);
        } else if self.resting >= 0 {
            let b = &mut self.entity;
            b.xo = b.x;
            b.yo = b.y;
            b.zo = b.z;
            let xt = mth::floor_f64(b.x);
            let yt = mth::floor_f64(b.y);
            let zt = mth::floor_f64(b.z);
            if sand::is_free(level, xt, yt - 1, zt) {
                // What it landed on went from under it: it falls on.
                self.resting = -1;
                b.on_ground = false;
            } else {
                self.resting += 1;
                if self.resting >= 2 {
                    // It has been drawn at rest for a whole tick: it becomes the block it is drawn as.
                    self.remove(level);
                    if (!level.may_place(self.tile, xt, yt, zt, true, 1) || !level.set_tile(xt, yt, zt, self.tile))
                        && !level.is_online
                    {
                        spawn_at_location(level, self, self.tile, 1, 0.0);
                    }
                }
            }
        } else {
            let b = &mut self.entity;
            b.xo = b.x;
            b.yo = b.y;
            b.zo = b.z;
            self.time += 1;
            b.yd -= 0.04f32 as f64;
            let (xd, yd, zd) = (b.xd, b.yd, b.zd);
            self.move_(level, xd, yd, zd);
            let b = &mut self.entity;
            b.xd *= 0.98f32 as f64;
            b.yd *= 0.98f32 as f64;
            b.zd *= 0.98f32 as f64;
            let xt = mth::floor_f64(b.x);
            let yt = mth::floor_f64(b.y);
            let zt = mth::floor_f64(b.z);
            if level.get_tile(xt, yt, zt) == self.tile {
                level.set_tile(xt, yt, zt, 0);
            }
            let b = &mut self.entity;
            if b.on_ground {
                // Landed: it comes to rest exactly where the block will be (its box, a little smaller than a block,
                // rests on the ground a hundredth lower), and lies there until it is drawn at rest. On something lower
                // than a block (a slab) it stays as it lies, to fall apart into an item.
                b.xd = 0.0;
                b.yd = 0.0;
                b.zd = 0.0;
                if (b.y - (yt as f64 + 0.5)).abs() < 0.02 {
                    let (x, z) = (b.x, b.z);
                    b.set_pos(x, yt as f64 + 0.5, z);
                }
                self.resting = 0;
            } else if self.time > 100 && !level.is_online {
                spawn_at_location(level, self, self.tile, 1, 0.0);
                self.remove(level);
            }
        }
    }

    fn add_additional_save_data(&self, tag: &mut CompoundTag) {
        tag.put_byte("Tile", self.tile as i8);
    }

    fn read_additional_save_data(&mut self, tag: &CompoundTag) {
        self.tile = tag.get_byte("Tile") as i32 & 255;
    }
}
