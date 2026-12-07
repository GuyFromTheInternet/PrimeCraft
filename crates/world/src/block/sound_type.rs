//! `Tile.SoundType`: the sounds of breaking, stepping on and placing a block.

/// A block's sounds. `SOUND_GLASS` and `SOUND_SAND` overrode their break sound; that is a field here.
#[derive(Debug, PartialEq)]
pub struct SoundType {
    pub name: &'static str,
    pub volume: f32,
    pub pitch: f32,
    break_sound: &'static str,
    step_sound: &'static str,
}

impl SoundType {
    pub const fn get_volume(&self) -> f32 {
        self.volume
    }

    pub const fn get_pitch(&self) -> f32 {
        self.pitch
    }

    /// `"step." + name`, but `"random.glass"` for glass and `"step.gravel"` for sand.
    pub const fn get_break_sound(&self) -> &'static str {
        self.break_sound
    }

    /// `"step." + name`.
    pub const fn get_step_sound(&self) -> &'static str {
        self.step_sound
    }
}

const fn sound(name: &'static str, step: &'static str, volume: f32, pitch: f32) -> SoundType {
    SoundType { name, volume, pitch, break_sound: step, step_sound: step }
}

pub static NORMAL: SoundType = sound("stone", "step.stone", 1.0, 1.0);
pub static WOOD: SoundType = sound("wood", "step.wood", 1.0, 1.0);
pub static GRAVEL: SoundType = sound("gravel", "step.gravel", 1.0, 1.0);
pub static GRASS: SoundType = sound("grass", "step.grass", 1.0, 1.0);
pub static STONE: SoundType = sound("stone", "step.stone", 1.0, 1.0);
pub static METAL: SoundType = sound("stone", "step.stone", 1.0, 1.5);
pub static GLASS: SoundType = SoundType { break_sound: "random.glass", ..sound("stone", "step.stone", 1.0, 1.0) };
pub static CLOTH: SoundType = sound("cloth", "step.cloth", 1.0, 1.0);
pub static SAND: SoundType = SoundType { break_sound: "step.gravel", ..sound("sand", "step.sand", 1.0, 1.0) };
