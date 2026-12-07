//! `pc-audio`: sound (Java: `net.minecraft.client.sound`). PrimeCraft ships no sounds: this plays the user's own sound
//! files where they put them, and is silent when there are none. Missing sounds are never an error.
//!
//! - [`SoundEngine`] is what the game calls: `play`, `play_ui`, `play_streaming`, `play_music_tick`, `update`. It is
//!   ported from the Java game statement by statement, random numbers included.
//! - [`SoundRepository`] maps sound names to files and picks variants.
//! - [`sound_folder`] finds the player's files: `$PRIMECRAFT_SOUNDS`, or `assets/sounds/`, laid out as the Java game's
//!   `resources` folder (`newsound/`, `sound/`, `streaming/`, `music/`, `newmusic/`).
//! - The sound thread (`sound_thread`) opens the device, decodes ([`audio_files`], [`audio_stream`]) and mixes
//!   ([`mixer`]) off the game thread. It starts only when the first sound plays.
//!
//! Work package WP20 (docs/WORK_PACKAGES.md).

pub mod audio_files;
pub mod audio_stream;
pub mod mixer;
pub mod sound;
pub mod sound_engine;
pub mod sound_folder;
pub mod sound_repository;
mod sound_thread;

pub use sound::Sound;
pub use sound_engine::{Command, ListenerPose, SoundEngine, SoundOptions, SoundRandoms, in_hearing_range};
pub use sound_repository::SoundRepository;
