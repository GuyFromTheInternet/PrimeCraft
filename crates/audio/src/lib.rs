//! `pc-audio`: sound (Java: `net.minecraft.client.sound`). It plays the sound files it finds in the sound folder,
//! and is silent when there are none. Missing sounds are never an error.
//!
//! - [`SoundEngine`] is what the game calls: `play`, `play_ui`, `play_streaming`, `play_music_tick`, `update`. It is
//!   ported from the Java game statement by statement, random numbers included.
//! - [`SoundRepository`] maps sound names to files and picks variants.
//! - [`sound_folder`] finds the sound files: `$PRIMECRAFT_SOUNDS`, or `assets/sounds/`, laid out as the Java game's
//!   `resources` folder (`newsound/`, `sound/`, `streaming/`, `music/`, `newmusic/`).
//! - [`BackgroundDownloader`] is the resource download thread: it fetches what the sound folder lacks from Mojang's
//!   asset store and hands each file to the game as it comes.
//! - The sound thread (`sound_thread`) opens the device, decodes ([`audio_files`], [`audio_stream`]) and mixes
//!   ([`mixer`]) off the game thread. It starts only when the first sound plays.
//!
//! Work package WP20 (docs/WORK_PACKAGES.md).

pub mod audio_files;
pub mod audio_stream;
pub mod background_downloader;
pub mod mixer;
pub mod sound;
pub mod sound_engine;
pub mod sound_folder;
pub mod sound_repository;
mod sound_thread;

pub use background_downloader::BackgroundDownloader;
pub use sound::Sound;
pub use sound_engine::{Command, ListenerPose, SoundEngine, SoundOptions, SoundRandoms, in_hearing_range};
pub use sound_repository::SoundRepository;
