//! `world.level.tile.FurnaceTile`: the furnace, unlit and lit, facing its data. A lit furnace's light comes out of
//! its fire only (PrimeCraft's faced light). Its random and `noDrop` live in the level's
//! [`crate::level::BlockRuntime`]; the smelting is its block entity's ([`crate::block_entity::FurnaceBlockEntity`]).

use super::entity::{
    drop_container_items, entity_tile_methods, entity_tile_on_place, entity_tile_on_remove, entity_tile_props,
    placer_quarter,
};
use super::{Block, BlockProps, Icon, blocks};
use crate::block_entity::FurnaceBlockEntity;
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::inventory::ContainerRef;
use crate::level::{Level, LevelSource};
use crate::material;
use pc_core::JavaRandom;

pub struct FurnaceBlock {
    props: BlockProps,
    lit: bool,
}

const TOP: Icon = Icon::new("furnace_top");
const SIDE: Icon = Icon::new("furnace_side");
const FRONT_OFF: Icon = Icon::new("furnace_front_off");

impl FurnaceBlock {
    pub fn new(id: i32, lit: bool) -> Self {
        FurnaceBlock { props: entity_tile_props(id, &material::STONE, true).faced_light(lit), lit }
    }

    pub fn is_lit(&self) -> bool {
        self.lit
    }

    /// `iconFront`.
    fn icon_front(&self) -> Icon {
        if self.lit { Icon::new("furnace_front_on") } else { FRONT_OFF }
    }

    /// `this.random`: the unlit and the lit furnace each had their own.
    fn random(lit: bool) -> fn(&mut crate::level::BlockRuntime) -> &mut JavaRandom {
        if lit { |r| &mut r.furnace_randoms[1] } else { |r| &mut r.furnace_randoms[0] }
    }
}

/// `recalcLockDir` of the furnace and the dispenser: face away from a solid block on one side, toward the open side,
/// south by default; west and east win over north and south.
pub(crate) fn recalc_lock_dir(level: &mut Level, x: i32, y: i32, z: i32) {
    if level.is_online {
        return;
    }
    let solid = |t: i32| blocks().solid[t as usize];
    let n = level.get_tile(x, y, z - 1);
    let s = level.get_tile(x, y, z + 1);
    let w = level.get_tile(x - 1, y, z);
    let e = level.get_tile(x + 1, y, z);
    let mut lock_dir = 3;
    if solid(n) && !solid(s) {
        lock_dir = 3;
    }
    if solid(s) && !solid(n) {
        lock_dir = 2;
    }
    if solid(w) && !solid(e) {
        lock_dir = 5;
    }
    if solid(e) && !solid(w) {
        lock_dir = 4;
    }
    level.set_data(x, y, z, lock_dir);
}

/// `setPlacedBy` of the furnace and the dispenser: the front faces the placer.
pub(crate) fn face_placer(level: &mut Level, x: i32, y: i32, z: i32, by: &dyn Entity) {
    let dir = placer_quarter(by.base().y_rot);
    if dir == 0 {
        level.set_data(x, y, z, 2);
    }
    if dir == 1 {
        level.set_data(x, y, z, 5);
    }
    if dir == 2 {
        level.set_data(x, y, z, 3);
    }
    if dir == 3 {
        level.set_data(x, y, z, 4);
    }
}

/// `FurnaceTile.setLit`: swaps the block between the lit and the unlit furnace, keeping its data and its block entity.
///
/// The furnace's own tick calls it, so its block entity is the one ticking: the level puts it back after its tick,
/// over the fresh one the new block made, as Java's pending list did ([`Level::set_ticking_tile_entity_again`]).
/// Called otherwise, it puts back the block entity the old block let go of.
pub fn set_lit(lit: bool, level: &mut Level, x: i32, y: i32, z: i32) {
    let data = level.get_data(x, y, z);
    level.block_runtime.furnace_no_drop = true;
    level.set_tile(x, y, z, if lit { tile::FURNACE_LIT } else { tile::FURNACE });
    level.block_runtime.furnace_no_drop = false;
    level.set_data(x, y, z, data);
    let kept = level.block_runtime.furnace_kept.take();
    if !level.set_ticking_tile_entity_again(x, y, z) {
        if let Some(mut te) = kept {
            te.clear_removed();
            level.set_tile_entity(x, y, z, te);
        }
    }
}

impl Block for FurnaceBlock {
    block_props!();
    entity_tile_methods!("Furnace", new_only);

    fn get_resource(&self, _data: i32, _random: &mut JavaRandom) -> i32 {
        tile::FURNACE
    }

    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        entity_tile_on_place(self, level, x, y, z);
        recalc_lock_dir(level, x, y, z);
    }

    /// Spills the contents, unless `setLit` is swapping the block; then the block entity is kept for it.
    fn on_remove(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if !level.block_runtime.furnace_no_drop {
            let items: Vec<_> = level
                .get_tile_entity_mut(x, y, z)
                .and_then(|e| e.downcast_mut::<FurnaceBlockEntity>())
                .map(|f| (0..f.get_container_size()).filter_map(|i| f.get_item(i).cloned()).collect())
                .unwrap_or_default();
            drop_container_items(level, Self::random(self.lit), x, y, z, items);
            entity_tile_on_remove(self, level, x, y, z);
        } else {
            // EntityTile.onRemove, keeping what comes out for setLit.
            let kept = level.remove_tile_entity(x, y, z);
            level.block_runtime.furnace_kept = kept;
        }
    }

    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, player: &mut dyn Entity) -> bool {
        if level.is_online {
            return true;
        }
        let _ = level.get_tile_entity_mut(x, y, z);
        if let Some(p) = player.as_player_mut() {
            p.open_furnace(level, ContainerRef::Block { x, y, z });
        }
        true
    }

    fn set_placed_by(&self, level: &mut Level, x: i32, y: i32, z: i32, by: &mut dyn Entity) {
        face_placer(level, x, y, z, by);
    }

    /// Smoke and flame at the front of a lit furnace.
    fn animate_tick(&self, level: &mut Level, xt: i32, yt: i32, zt: i32, random: &mut JavaRandom) {
        if !self.lit {
            return;
        }
        let dir = level.get_data(xt, yt, zt);
        let x = xt as f32 + 0.5;
        let y = yt as f32 + 0.0 + random.next_float() * 6.0 / 16.0;
        let z = zt as f32 + 0.5;
        let r = 0.52f32;
        let ss = random.next_float() * 0.6 - 0.3;
        let (px, pz) = match dir {
            4 => (x - r, z + ss),
            5 => (x + r, z + ss),
            2 => (x + ss, z - r),
            3 => (x + ss, z + r),
            _ => return,
        };
        level.add_particle("smoke", px as f64, y as f64, pz as f64, 0.0, 0.0, 0.0);
        level.add_particle("flame", px as f64, y as f64, pz as f64, 0.0, 0.0, 0.0);
    }

    fn get_texture_at(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> Icon {
        if face == 1 || face == 0 {
            TOP
        } else {
            let lock_dir = level.get_data(x, y, z);
            if face != lock_dir { SIDE } else { self.icon_front() }
        }
    }

    fn get_glow(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32, face: i32) -> i32 {
        if self.lit && self.get_texture_at(level, x, y, z, face) == self.icon_front() {
            self.props.light_emission
        } else {
            0
        }
    }

    fn get_item_glow(&self, _face: i32, _data: i32) -> i32 {
        0
    }

    fn get_texture(&self, face: i32) -> Icon {
        if face == 1 || face == 0 {
            TOP
        } else if face == 3 {
            FRONT_OFF
        } else {
            SIDE
        }
    }
}
