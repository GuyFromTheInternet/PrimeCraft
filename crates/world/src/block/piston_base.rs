//! `world.level.tile.PistonBaseTile`: the piston and the sticky piston, facing data & 7, extended while data bit 8 is
//! set. A signal from any side but the front (or at the block above, the b1.7.3 quirk) pushes out up to twelve blocks
//! as moving pieces; losing it pulls the arm back, and a sticky piston pulls the block in front with it. `moving`
//! lives in the level's [`crate::level::BlockRuntime`].
//!
//! Java chose the front texture by reading the shape fields too: the plain face only while the shape was the full
//! cube. The renderer sets the shape for the place before drawing, and that shape is the full cube exactly when the
//! arm is in, so here the front shows the plain face when the arm is in and the inner face when it is out.

use super::entity::placer_quarter;
use super::piston_piece::new_tile_entity;
use super::{Block, BlockProps, FULL_CUBE, Icon, at, blocks, shape, sound_type};
use crate::block_entity::PistonPieceBlockEntity;
use crate::block_entity::piston_piece::finish_move;
use crate::entity::Entity;
use crate::ids::block as tile;
use crate::level::{Level, LevelSource};
use crate::material;
use pc_core::Aabb;
use pc_core::direction::{OPPOSITE_FACING, STEP_X, STEP_Y, STEP_Z};

pub struct PistonBaseBlock {
    props: BlockProps,
    sticky: bool,
}

impl PistonBaseBlock {
    pub fn new(id: i32, sticky: bool) -> Self {
        PistonBaseBlock {
            props: BlockProps::new(id, &material::PISTON, false)
                .set_sound_type(&sound_type::STONE)
                .set_destroy_time(0.5),
            sticky,
        }
    }

    pub fn is_sticky(&self) -> bool {
        self.sticky
    }

    fn top(&self) -> Icon {
        if self.sticky { Icon::new("piston_top_sticky") } else { Icon::new("piston_top_normal") }
    }

    pub fn get_facing_from_data(data: i32) -> i32 {
        data & 7
    }

    pub fn is_arm_out(data: i32) -> bool {
        (data & 8) != 0
    }

    /// Where `moving` is kept in the level: the sticky piston's first.
    fn moving_slot(&self) -> usize {
        if self.sticky { 0 } else { 1 }
    }

    fn set_moving(&self, level: &mut Level, moving: bool) {
        level.block_runtime.piston_moving[self.moving_slot()] = moving;
    }

    /// `checkSignal`: starts a push or a pull when the signal and the arm disagree. Data 7 never moves. Facings 6 and 7
    /// otherwise threw in Java (`Facing.STEP_X[facing]` out of bounds); here they never move either.
    fn check_signal(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        let data = level.get_data(x, y, z);
        let facing = Self::get_facing_from_data(data);
        let signal = has_signal(level, x, y, z, facing);
        if data != 7 && facing < 6 {
            if signal && !Self::is_arm_out(data) {
                if can_push_line(level, x, y, z, facing) {
                    level.set_data_no_update(x, y, z, facing | 8);
                    level.tile_event(x, y, z, 0, facing);
                }
            } else if !signal && Self::is_arm_out(data) {
                level.set_data_no_update(x, y, z, facing);
                level.tile_event(x, y, z, 1, facing);
            }
        }
    }

    /// `pushLine`: breaks the first block that breaks when pushed (or stops at air), then turns the line, from its far
    /// end back to the piston, into moving pieces one place on, the arm in front of the piston.
    fn push_line(&self, level: &mut Level, x: i32, y: i32, z: i32, facing: i32) -> bool {
        let f = facing as usize;
        let (mut xx, mut yy, mut zz) = (x + STEP_X[f], y + STEP_Y[f], z + STEP_Z[f]);
        let mut count = 0;
        while count < 13 {
            if yy <= 0 || yy >= 127 {
                return false;
            }
            let t = level.get_tile(xx, yy, zz);
            if t == 0 {
                break;
            }
            if !is_pushable_tile(t, level, xx, yy, zz, true) {
                return false;
            }
            let b = blocks().block(t);
            if b.get_piston_reaction() != 1 {
                if count == 12 {
                    return false;
                }
                xx += STEP_X[f];
                yy += STEP_Y[f];
                zz += STEP_Z[f];
                count += 1;
            } else {
                let data = level.get_data(xx, yy, zz);
                b.spawn_resources(level, xx, yy, zz, data);
                level.set_tile(xx, yy, zz, 0);
                break;
            }
        }
        let arm_data = facing | if self.sticky { 8 } else { 0 };
        while xx != x || yy != y || zz != z {
            let (xo, yo, zo) = (xx - STEP_X[f], yy - STEP_Y[f], zz - STEP_Z[f]);
            let block_id = level.get_tile(xo, yo, zo);
            let data = level.get_data(xo, yo, zo);
            if block_id == self.props.id && xo == x && yo == y && zo == z {
                level.set_tile_and_data_no_update(xx, yy, zz, tile::PISTON_PIECE, arm_data);
                level.set_tile_entity(xx, yy, zz, new_tile_entity(tile::PISTON_ARM, arm_data, facing, true, false));
            } else {
                level.set_tile_and_data_no_update(xx, yy, zz, tile::PISTON_PIECE, data);
                level.set_tile_entity(xx, yy, zz, new_tile_entity(block_id, data, facing, true, false));
            }
            xx = xo;
            yy = yo;
            zz = zo;
        }
        true
    }
}

/// `hasSignal`: a signal from any side but the front, or into the block above it from any side but below.
fn has_signal(level: &Level, x: i32, y: i32, z: i32, facing: i32) -> bool {
    facing != 0 && level.get_signal(x, y - 1, z, 0)
        || facing != 1 && level.get_signal(x, y + 1, z, 1)
        || facing != 2 && level.get_signal(x, y, z - 1, 2)
        || facing != 3 && level.get_signal(x, y, z + 1, 3)
        || facing != 5 && level.get_signal(x + 1, y, z, 5)
        || facing != 4 && level.get_signal(x - 1, y, z, 4)
        || level.get_signal(x, y, z, 0)
        || level.get_signal(x, y + 2, z, 1)
        || level.get_signal(x, y + 1, z - 1, 2)
        || level.get_signal(x, y + 1, z + 1, 3)
        || level.get_signal(x - 1, y + 1, z, 4)
        || level.get_signal(x + 1, y + 1, z, 5)
}

/// `getFacingFor`: up or down when the player stands within two blocks and their head is more than two above it or
/// below it, otherwise toward the player. Java cast the placer to `Player`.
fn get_facing_for(x: i32, y: i32, z: i32, player: &dyn Entity) -> i32 {
    let b = player.base();
    if (b.x as f32 - x as f32).abs() < 2.0 && (b.z as f32 - z as f32).abs() < 2.0 {
        let y_head = b.y + 1.82 - b.height_offset as f64;
        if y_head - y as f64 > 2.0 {
            return 1;
        }
        if y as f64 - y_head > 0.0 {
            return 0;
        }
    }
    match placer_quarter(b.y_rot) {
        0 => 2,
        1 => 5,
        2 => 3,
        3 => 4,
        _ => 0,
    }
}

/// `isPushableTile`: not obsidian, unbreakable blocks, blocks that stay put, blocks that break (unless `may_break`),
/// extended pistons or blocks with a block entity. Java's `getTileEntity` made a missing block entity, and so does
/// this.
fn is_pushable_tile(t: i32, level: &mut Level, x: i32, y: i32, z: i32, may_break: bool) -> bool {
    if t == tile::OBSIDIAN {
        return false;
    }
    if t != tile::PISTON_BASE && t != tile::PISTON_STICKY_BASE {
        let Some(b) = blocks().get(t) else { return false };
        if b.get_destroy_speed() == -1.0 {
            return false;
        }
        if b.get_piston_reaction() == 2 {
            return false;
        }
        if !may_break && b.get_piston_reaction() == 1 {
            return false;
        }
    } else if PistonBaseBlock::is_arm_out(level.get_data(x, y, z)) {
        return false;
    }
    level.get_tile_entity_mut(x, y, z).is_none()
}

/// `canPushLine`: whether at most twelve blocks stand in front, ending in air, a block that breaks, or the world's
/// top or bottom (which fails).
fn can_push_line(level: &mut Level, x: i32, y: i32, z: i32, facing: i32) -> bool {
    let f = facing as usize;
    let (mut xx, mut yy, mut zz) = (x + STEP_X[f], y + STEP_Y[f], z + STEP_Z[f]);
    for i in 0..13 {
        if yy <= 0 || yy >= 127 {
            return false;
        }
        let t = level.get_tile(xx, yy, zz);
        if t != 0 {
            if !is_pushable_tile(t, level, xx, yy, zz, true) {
                return false;
            }
            if blocks().block(t).get_piston_reaction() != 1 {
                if i == 12 {
                    return false;
                }
                xx += STEP_X[f];
                yy += STEP_Y[f];
                zz += STEP_Z[f];
                continue;
            }
        }
        break;
    }
    true
}

impl Block for PistonBaseBlock {
    block_props!();

    /// `this.icon`: the top, plain or sticky.
    fn get_texture(&self, _face: i32) -> Icon {
        self.top()
    }

    fn get_texture_data(&self, face: i32, data: i32) -> Icon {
        let facing = Self::get_facing_from_data(data);
        let top = self.top();
        if facing > 5 {
            top
        } else if face == facing {
            if !Self::is_arm_out(data) { top } else { Icon::new("piston_inner") }
        } else if face == OPPOSITE_FACING[facing as usize] {
            Icon::new("piston_bottom")
        } else {
            Icon::new("piston_side")
        }
    }

    fn get_render_shape(&self) -> i32 {
        16
    }

    fn use_(&self, _level: &mut Level, _x: i32, _y: i32, _z: i32, _player: &mut dyn Entity) -> bool {
        false
    }

    /// Faces the placer, then moves if it has a signal already.
    fn set_placed_by(&self, level: &mut Level, x: i32, y: i32, z: i32, by: &mut dyn Entity) {
        let data = get_facing_for(x, y, z, &*by);
        level.set_data(x, y, z, data);
        if !level.is_online {
            self.check_signal(level, x, y, z);
        }
    }

    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, _type: i32) {
        if !level.is_online && !level.block_runtime.piston_moving[self.moving_slot()] {
            self.check_signal(level, x, y, z);
        }
    }

    /// A piston landing from a move (its piece's block entity still there) waits for a neighbour change.
    fn on_place(&self, level: &mut Level, x: i32, y: i32, z: i32) {
        if !level.is_online && level.get_tile_entity_mut(x, y, z).is_none() {
            self.check_signal(level, x, y, z);
        }
    }

    /// Event 0 pushes the line out; event 1 pulls the arm in. The piston turns into a moving piece of itself, and a
    /// sticky piston pulls the block two in front unless that block was still landing from a push (it lands, and
    /// stays). The `in` sound plays at the pulled block's new place when one moved, as in Java.
    fn trigger_event(&self, level: &mut Level, x: i32, y: i32, z: i32, b0: i32, b1: i32) {
        if !(0..6).contains(&b1) {
            return;
        }
        self.set_moving(level, true);
        let facing = b1;
        let f = facing as usize;
        if b0 == 0 {
            if self.push_line(level, x, y, z, facing) {
                level.set_data(x, y, z, facing | 8);
                let pitch = level.random.next_float() * 0.25 + 0.6;
                level.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, "tile.piston.out", 0.5, pitch);
            }
        } else if b0 == 1 {
            let (mut x, mut y, mut z) = (x, y, z);
            finish_move(level, x + STEP_X[f], y + STEP_Y[f], z + STEP_Z[f]);
            level.set_tile_and_data_no_update(x, y, z, tile::PISTON_PIECE, facing);
            level.set_tile_entity(x, y, z, new_tile_entity(self.props.id, facing, facing, false, true));
            if self.sticky {
                let (xx, yy, zz) = (x + STEP_X[f] * 2, y + STEP_Y[f] * 2, z + STEP_Z[f] * 2);
                let mut t = level.get_tile(xx, yy, zz);
                let mut data = level.get_data(xx, yy, zz);
                let mut pulled = false;
                if t == tile::PISTON_PIECE {
                    let piece = level
                        .get_tile_entity_mut(xx, yy, zz)
                        .and_then(|e| e.downcast_ref::<PistonPieceBlockEntity>())
                        .map(|p| (p.get_facing(), p.is_extending(), p.get_block_id(), p.get_data()));
                    if let Some((piece_facing, extending, block_id, block_data)) = piece {
                        if piece_facing == facing && extending {
                            finish_move(level, xx, yy, zz);
                            t = block_id;
                            data = block_data;
                            pulled = true;
                        }
                    }
                }
                let stays = pulled
                    || t <= 0
                    || !is_pushable_tile(t, level, xx, yy, zz, false)
                    || blocks().get(t).is_some_and(|b| b.get_piston_reaction() != 0)
                        && t != tile::PISTON_BASE
                        && t != tile::PISTON_STICKY_BASE;
                if stays {
                    if !pulled {
                        self.set_moving(level, false);
                        level.set_tile(x + STEP_X[f], y + STEP_Y[f], z + STEP_Z[f], 0);
                        self.set_moving(level, true);
                    }
                } else {
                    self.set_moving(level, false);
                    level.set_tile(xx, yy, zz, 0);
                    self.set_moving(level, true);
                    x += STEP_X[f];
                    y += STEP_Y[f];
                    z += STEP_Z[f];
                    level.set_tile_and_data_no_update(x, y, z, tile::PISTON_PIECE, data);
                    level.set_tile_entity(x, y, z, new_tile_entity(t, data, facing, false, false));
                }
            } else {
                self.set_moving(level, false);
                level.set_tile(x + STEP_X[f], y + STEP_Y[f], z + STEP_Z[f], 0);
                self.set_moving(level, true);
            }
            let pitch = level.random.next_float() * 0.15 + 0.6;
            level.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, "tile.piston.in", 0.5, pitch);
        }
        self.set_moving(level, false);
    }

    fn is_solid_render(&self) -> bool {
        false
    }

    /// Shortened by a quarter on the facing side while the arm is out.
    fn get_shape(&self, level: &dyn LevelSource, x: i32, y: i32, z: i32) -> Aabb {
        let data = level.get_data(x, y, z);
        if Self::is_arm_out(data) {
            match Self::get_facing_from_data(data) {
                0 => shape(0.0, 0.25, 0.0, 1.0, 1.0, 1.0),
                1 => shape(0.0, 0.0, 0.0, 1.0, 0.75, 1.0),
                2 => shape(0.0, 0.0, 0.25, 1.0, 1.0, 1.0),
                3 => shape(0.0, 0.0, 0.0, 1.0, 1.0, 0.75),
                4 => shape(0.25, 0.0, 0.0, 1.0, 1.0, 1.0),
                5 => shape(0.0, 0.0, 0.0, 0.75, 1.0, 1.0),
                _ => self.props.shape,
            }
        } else {
            FULL_CUBE
        }
    }

    fn get_default_shape(&self) -> Aabb {
        FULL_CUBE
    }

    /// Entities collide with the whole block, arm out or not.
    fn add_aabbs(&self, _level: &dyn LevelSource, x: i32, y: i32, z: i32, bb: &Aabb, boxes: &mut Vec<Aabb>) {
        let aabb = at(FULL_CUBE, x, y, z);
        if bb.intersects(&aabb) {
            boxes.push(aabb);
        }
    }

    fn is_cube_shaped(&self) -> bool {
        false
    }
}
