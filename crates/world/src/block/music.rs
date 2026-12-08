//! `world.level.tile.MusicTile`: the note block. A rising redstone edge, a right click or a punch plays its note,
//! tuned by right clicks; the note's block event sounds it.

use super::entity::{entity_tile_methods, entity_tile_props};
use super::{Block, BlockProps, blocks};
use crate::block_entity::MusicBlockEntity;
use crate::entity::Entity;
use crate::level::Level;
use crate::material;

pub struct MusicBlock {
    props: BlockProps,
}

impl MusicBlock {
    pub fn new(id: i32) -> Self {
        MusicBlock { props: entity_tile_props(id, &material::WOOD, true) }
    }
}

/// The note block's block entity there, for a moment.
fn music_at(level: &mut Level, x: i32, y: i32, z: i32) -> Option<&mut MusicBlockEntity> {
    level.get_tile_entity_mut(x, y, z)?.downcast_mut::<MusicBlockEntity>()
}

impl Block for MusicBlock {
    block_props!();
    entity_tile_methods!("Music");

    /// A change from a signal source plays the note on a rising edge of direct power.
    fn neighbor_changed(&self, level: &mut Level, x: i32, y: i32, z: i32, type_: i32) {
        if type_ > 0 && blocks().block(type_).is_signal_source() {
            let signal = level.has_direct_signal(x, y, z);
            let Some(mte) = music_at(level, x, y, z) else { return };
            if mte.on != signal {
                if signal {
                    let mte = mte.clone();
                    mte.play_note(level, x, y, z);
                }
                if let Some(mte) = music_at(level, x, y, z) {
                    mte.on = signal;
                }
            }
        }
    }

    /// Tunes up one step and plays.
    fn use_(&self, level: &mut Level, x: i32, y: i32, z: i32, _player: &mut dyn Entity) -> bool {
        if level.is_online {
            return true;
        }
        let Some(mte) = music_at(level, x, y, z) else { return true };
        mte.tune();
        let mte = mte.clone();
        level.tile_entity_changed_at(x, y, z);
        mte.play_note(level, x, y, z);
        true
    }

    fn attack(&self, level: &mut Level, x: i32, y: i32, z: i32, _player: &mut dyn Entity) {
        if !level.is_online {
            if let Some(mte) = music_at(level, x, y, z) {
                let mte = mte.clone();
                mte.play_note(level, x, y, z);
            }
        }
    }

    /// The note: instrument `b0`, pitch `b1`, as a sound and a particle.
    fn trigger_event(&self, level: &mut Level, x: i32, y: i32, z: i32, b0: i32, b1: i32) {
        // Math.pow, for a sound's pitch only (PORTING.md).
        let pitch = 2.0f64.powf((b1 - 12) as f64 / 12.0) as f32;
        let ss = match b0 {
            1 => "bd",
            2 => "snare",
            3 => "hat",
            4 => "bassattack",
            _ => "harp",
        };
        level.play_sound(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, &format!("note.{ss}"), 3.0, pitch);
        level.add_particle("note", x as f64 + 0.5, y as f64 + 1.2, z as f64 + 0.5, b1 as f64 / 24.0, 0.0, 0.0);
    }
}
