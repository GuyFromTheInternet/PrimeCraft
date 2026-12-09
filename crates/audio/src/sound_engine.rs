//! `SoundEngine`: the game's sound (Java: `net.minecraft.client.sound.SoundEngine`).
//!
//! This part runs on the game thread and is ported statement by statement: which file a name plays, with which random
//! numbers; volumes, pitches and ranges; the listener; when music starts; records; interface sounds. What the Java
//! game then asked of OpenAL goes to the sound thread as a [`Command`], and the [`crate::mixer`] does what OpenAL did.
//!
//! The engine needs no sound files. With none, nothing is ever played, so the sound thread never starts and the device
//! is never opened: the game is silent and idle. That is the one change from the Java game, which opened the device at
//! start whatever it held. Nothing a player can hear differs, and no random number is drawn differently.

use crate::audio_stream::{StreamHandle, StreamState};
use crate::mixer::Placement;
use crate::sound::Sound;
use crate::sound_folder::{self, Category};
use crate::sound_repository::{BadSoundName, SoundRepository};
use crate::sound_thread::SoundThread;
use crossbeam_channel::{Receiver, Sender};
use pc_core::{JavaRandom, mth};
use std::path::Path;
use std::sync::Arc;

/// The sound settings (`Options.sound` and `Options.music`), each 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundOptions {
    pub sound: f32,
    pub music: f32,
}

impl SoundOptions {
    /// Both off, as the harness runs.
    pub const OFF: Self = Self { sound: 0.0, music: 0.0 };
}

impl Default for SoundOptions {
    /// `Options`' defaults: both full.
    fn default() -> Self {
        Self { sound: 1.0, music: 1.0 }
    }
}

/// What `update` reads of the player: its position and turn now and a tick ago.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ListenerPose {
    pub xo: f64,
    pub yo: f64,
    pub zo: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub y_rot_o: f32,
    pub y_rot: f32,
}

/// The engine's four `java.util.Random`s. The Java game seeded each from the clock.
#[derive(Clone, Debug)]
pub struct SoundRandoms {
    /// `SoundEngine.random`: music delays.
    pub engine: JavaRandom,
    /// The effects' repository's.
    pub sounds: JavaRandom,
    /// The records' repository's.
    pub streaming: JavaRandom,
    /// The music's repository's.
    pub songs: JavaRandom,
}

impl SoundRandoms {
    /// Seeded from the clock, or in exact runs from what each is (`pc_core::randoms`).
    pub fn from_clock() -> Self {
        use pc_core::randoms::create;
        Self {
            engine: create(0x534E_4400_0001),
            sounds: create(0x534E_4400_0002),
            streaming: create(0x534E_4400_0003),
            songs: create(0x534E_4400_0004),
        }
    }
}

/// What the engine asks of the sound thread: the OpenAL calls the Java game made, grouped as it made them.
#[derive(Debug)]
pub enum Command {
    /// `alListener3f(AL_POSITION)` and `alListenerfv(AL_ORIENTATION)`: "at" then "up".
    Listener { position: [f32; 3], orientation: [f32; 6] },
    /// `takeSource` and the calls after it: play this file on a source from the pool.
    Play { sound: Arc<Path>, important: bool, placement: Placement, pitch: f32, gain: f32 },
    /// `AudioStream.open`, the placement and gain calls, then `play`.
    OpenStream { id: u64, path: Arc<Path>, placement: Placement, gain: f32, state: Arc<StreamState> },
    /// `alSourcef(music, AL_GAIN)`.
    StreamGain { id: u64, gain: f32 },
    /// `AudioStream.close`.
    CloseStream { id: u64 },
}

/// Where commands go.
enum Output {
    /// Nothing played yet: no thread, no device.
    Idle,
    Running(SoundThread),
    /// Destroyed, or the device failed: silent for good, as the Java game was without a context.
    Off,
    /// Tests: commands are handed over instead of played.
    Capture(Sender<Command>),
}

/// Range in blocks of a record: `playStreaming`'s `placeInWorld(..., 64.0F)`.
const RECORD_RANGE: f32 = 64.0;

pub struct SoundEngine {
    sounds: SoundRepository,
    streaming_sounds: SoundRepository,
    songs: SoundRepository,
    options: SoundOptions,
    loaded: bool,
    output: Output,
    /// The background music, not placed in the world.
    music: Option<StreamHandle>,
    /// A record playing in a jukebox, placed where the jukebox is.
    record: Option<StreamHandle>,
    random: JavaRandom,
    no_music_delay: i32,
    next_stream_id: u64,
    /// The listener as last sent, so an unchanged one is not sent again; held back while no thread runs.
    listener: Option<([f32; 3], [f32; 6])>,
    listener_sent: bool,
}

impl SoundEngine {
    /// `new SoundEngine()`, with randoms from the clock.
    pub fn new() -> Self {
        Self::with_randoms(SoundRandoms::from_clock())
    }

    /// `new SoundEngine()` with the given randoms. `noMusicDelay` starts as the engine random's first number, as its
    /// field initialiser has it.
    pub fn with_randoms(randoms: SoundRandoms) -> Self {
        let mut random = randoms.engine;
        let no_music_delay = random.next_int_bounded(12000);
        let mut streaming_sounds = SoundRepository::new(randoms.streaming);
        // `init` set this; nothing is added before `init` here either way.
        streaming_sounds.trim_digits = false;
        Self {
            sounds: SoundRepository::new(randoms.sounds),
            streaming_sounds,
            songs: SoundRepository::new(randoms.songs),
            options: SoundOptions::default(),
            loaded: false,
            output: Output::Idle,
            music: None,
            record: None,
            random,
            no_music_delay,
            next_stream_id: 1,
            listener: None,
            listener_sent: false,
        }
    }

    /// An engine that hands its commands to the returned receiver instead of playing them, for tests.
    #[doc(hidden)]
    pub fn capturing(randoms: SoundRandoms) -> (Self, Receiver<Command>) {
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut engine = Self::with_randoms(randoms);
        engine.output = Output::Capture(tx);
        (engine, rx)
    }

    /// `init`: takes the settings, and opens unless both are off.
    pub fn init(&mut self, options: SoundOptions) {
        self.options = options;
        if !self.loaded && (options.sound != 0.0 || options.music != 0.0) {
            self.open();
        }
    }

    /// `open`. The device itself opens on the sound thread when the first sound plays.
    fn open(&mut self) {
        self.loaded = true;
    }

    /// `ready`: opened, and neither destroyed nor without a device.
    fn ready(&self) -> bool {
        self.loaded
            && match &self.output {
                Output::Idle | Output::Capture(_) => true,
                Output::Running(thread) => !thread.failed(),
                Output::Off => false,
            }
    }

    /// `updateOptions`: call whenever the settings change. Turning either on opens the engine; turning music off stops
    /// the song; a new music volume applies to the song playing.
    pub fn update_options(&mut self, options: SoundOptions) {
        self.options = options;
        if !self.loaded && (options.sound != 0.0 || options.music != 0.0) {
            self.open();
        }
        if self.ready() {
            if let Some(music) = &self.music {
                if options.music == 0.0 {
                    self.stop_music();
                } else {
                    let id = music.id;
                    self.send(Command::StreamGain { id, gain: options.music });
                }
            }
        }
    }

    /// `destroy`: stops everything and closes the device. The engine stays silent after.
    pub fn destroy(&mut self) {
        if !self.ready() {
            return;
        }
        self.stop_music();
        self.stop_record();
        if let Output::Running(mut thread) = std::mem::replace(&mut self.output, Output::Off) {
            thread.shutdown();
        } else {
            self.output = Output::Off;
        }
    }

    /// `add`: an effect, named by its path below its category folder, such as `step/grass1.ogg`.
    pub fn add(&mut self, name: &str, path: impl Into<Arc<Path>>) -> Result<Sound, BadSoundName> {
        self.sounds.add(name, path)
    }

    /// `addStreaming`: a record, such as `13.ogg`.
    pub fn add_streaming(&mut self, name: &str, path: impl Into<Arc<Path>>) -> Result<Sound, BadSoundName> {
        self.streaming_sounds.add(name, path)
    }

    /// `addMusic`: a song, such as `calm1.ogg`.
    pub fn add_music(&mut self, name: &str, path: impl Into<Arc<Path>>) -> Result<Sound, BadSoundName> {
        self.songs.add(name, path)
    }

    /// `Minecraft.fileDownloaded`: adds a file named by its path in the sound folder, such as
    /// `newsound/step/grass1.ogg`, to the effects, the records or the music by its first folder. False for a file
    /// the game does not play, or whose name it cannot use.
    pub fn file_downloaded(&mut self, name: &str, path: impl Into<Arc<Path>>) -> bool {
        let Some((category, name)) = sound_folder::category(name) else {
            // The Java game threw on a file at the top, and ignored any other folder.
            if !name.contains('/') {
                tracing::debug!("failed to add {name}");
            }
            return false;
        };
        let result = match category {
            Category::Sound => self.add(name, path),
            Category::Streaming => self.add_streaming(name, path),
            Category::Music => self.add_music(name, path),
        };
        if let Err(e) = &result {
            tracing::debug!("failed to add {name}: {e}");
        }
        result.is_ok()
    }

    /// Adds every sound file in `dir`, laid out as the Java game's `resources` folder (`newsound/`, `sound/`,
    /// `streaming/`, `music/`, `newmusic/`), in the order the Java game added them (`loadAll`). Returns how many were
    /// added.
    pub fn load_folder(&mut self, dir: &Path) -> usize {
        let mut added = 0;
        for (name, path) in sound_folder::list(dir) {
            if self.file_downloaded(&name, path) {
                added += 1;
            }
        }
        if added == 0 {
            tracing::info!("no sound files in {}: the game is silent", dir.display());
        } else {
            tracing::info!("{added} sound files in {}", dir.display());
        }
        added
    }

    /// `playMusicTick`: once a tick while in a level. When no music or record plays, counts down the delay, then
    /// starts a random song and sets the next delay to 10 to 20 minutes.
    pub fn play_music_tick(&mut self) {
        if !self.ready() || self.options.music == 0.0 {
            return;
        }
        let music_playing = self.music.as_ref().is_some_and(StreamHandle::is_playing);
        let record_playing = self.record.as_ref().is_some_and(StreamHandle::is_playing);
        if music_playing || record_playing {
            return;
        }
        if self.no_music_delay > 0 {
            self.no_music_delay -= 1;
            return;
        }
        let Some(song) = self.songs.any() else { return };
        let path = song.path.clone();
        self.no_music_delay = self.random.next_int_bounded(12000) + 12000;
        self.stop_music();
        let gain = self.options.music;
        self.music = self.open_stream(path, Placement::Listener, gain);
    }

    /// `update`: once a frame, puts the listener at the player's eyes, between ticks by `a`.
    pub fn update(&mut self, player: Option<&ListenerPose>, a: f32) {
        if !self.ready() || self.options.sound == 0.0 {
            return;
        }
        let Some(p) = player else { return };
        let y_rot = p.y_rot_o + (p.y_rot - p.y_rot_o) * a;
        let x = p.xo + (p.x - p.xo) * a as f64;
        let y = p.yo + (p.y - p.yo) * a as f64;
        let z = p.zo + (p.z - p.zo) * a as f64;
        let angle = -y_rot * (std::f64::consts::PI / 180.0) as f32 - std::f64::consts::PI as f32;
        let y_cos = mth::cos(angle);
        let y_sin = mth::sin(angle);
        let listener = ([x as f32, y as f32, z as f32], [-y_sin, 0.0, -y_cos, 0.0, 1.0, 0.0]);
        if self.listener == Some(listener) && self.listener_sent {
            return;
        }
        self.listener = Some(listener);
        self.listener_sent = false;
        self.send_listener();
    }

    /// `playStreaming`: starts a record at a jukebox, stopping the one before; `None` only stops it. Music stops
    /// while a record plays.
    /// The pitch is not used, as in the Java game.
    pub fn play_streaming(&mut self, name: Option<&str>, x: f32, y: f32, z: f32, volume: f32, _pitch: f32) {
        if !self.ready() || self.options.sound == 0.0 {
            return;
        }
        self.stop_record();
        let Some(name) = name else { return };
        let Some(sound) = self.streaming_sounds.get(name) else { return };
        if !(volume > 0.0) {
            return;
        }
        let path = sound.path.clone();
        self.stop_music();
        let gain = 0.5 * self.options.sound;
        self.record = self.open_stream(path, Placement::World { x, y, z, range: RECORD_RANGE }, gain);
    }

    /// `play`: an effect at a point in the world. It fades to silence 16 blocks away, or `16 * volume` for a loud
    /// one; a loud one (volume above 1) is never cut off by another, but plays no louder than full.
    pub fn play(&mut self, name: &str, x: f32, y: f32, z: f32, volume: f32, pitch: f32) {
        if !self.ready() || self.options.sound == 0.0 {
            return;
        }
        let Some(sound) = self.sounds.get(name) else { return };
        if !(volume > 0.0) {
            return;
        }
        let sound = sound.path.clone();
        let mut dist = 16.0f32;
        if volume > 1.0 {
            dist *= volume;
        }
        let gain = java_min(volume, 1.0) * self.options.sound;
        let placement = Placement::World { x, y, z, range: dist };
        self.send(Command::Play { sound, important: volume > 1.0, placement, pitch, gain });
    }

    /// `playUI`: an interface sound, on the listener at a quarter of the volume.
    pub fn play_ui(&mut self, name: &str, volume: f32, pitch: f32) {
        if !self.ready() || self.options.sound == 0.0 {
            return;
        }
        let Some(sound) = self.sounds.get(name) else { return };
        let sound = sound.path.clone();
        let gain = java_min(volume, 1.0) * 0.25 * self.options.sound;
        self.send(Command::Play { sound, important: false, placement: Placement::Listener, pitch, gain });
    }

    /// `stopMusic`.
    fn stop_music(&mut self) {
        if let Some(music) = self.music.take() {
            self.close(music);
        }
    }

    /// `stopRecord`.
    fn stop_record(&mut self) {
        if let Some(record) = self.record.take() {
            self.close(record);
        }
    }

    fn close(&mut self, stream: StreamHandle) {
        stream.close();
        self.send(Command::CloseStream { id: stream.id });
    }

    /// `AudioStream.open` and the calls that start the stream. `None` for a file that is not Ogg Vorbis, as the Java
    /// game refused it at once; a file that cannot be read or decoded is found out on the sound thread, and its
    /// stream simply finishes.
    fn open_stream(&mut self, path: Arc<Path>, placement: Placement, gain: f32) -> Option<StreamHandle> {
        if !crate::audio_files::is_vorbis(&path) {
            tracing::warn!("cannot stream {}: only Ogg Vorbis streams", path.display());
            return None;
        }
        let handle = StreamHandle::new(self.next_stream_id);
        self.next_stream_id += 1;
        let state = handle.state.clone();
        self.send(Command::OpenStream { id: handle.id, path, placement, gain, state });
        Some(handle)
    }

    fn send_listener(&mut self) {
        if let Some((position, orientation)) = self.listener {
            match &self.output {
                // Held until a sound starts the thread.
                Output::Idle | Output::Off => {}
                _ => {
                    self.listener_sent = true;
                    self.send(Command::Listener { position, orientation });
                }
            }
        }
    }

    /// Hands a command to the sound thread, starting it for the first sound.
    fn send(&mut self, command: Command) {
        if let Output::Idle = self.output {
            // Only a sound starts the thread. The listener waits in `self.listener`; a stream to change or close
            // cannot exist yet.
            if !matches!(command, Command::Play { .. } | Command::OpenStream { .. }) {
                return;
            }
            self.output = Output::Running(SoundThread::spawn());
            self.send_listener();
        }
        let undelivered = match &self.output {
            Output::Running(thread) => match thread.send(command) {
                Ok(()) => return,
                Err(command) => command,
            },
            Output::Capture(tx) => {
                let _ = tx.send(command);
                return;
            }
            Output::Idle | Output::Off => command,
        };
        // Nothing will play it: a stream must not count as playing.
        if let Command::OpenStream { state, .. } = undelivered {
            state.finish();
        }
    }

    /// Whether the sound thread is running. False until a sound first plays, and always without sound files.
    pub fn is_thread_started(&self) -> bool {
        matches!(self.output, Output::Running(_))
    }

    /// Frames the device has mixed so far: 0 without a device or before the first sound.
    pub fn frames_mixed(&self) -> u64 {
        match &self.output {
            Output::Running(thread) => thread.frames_rendered(),
            _ => 0,
        }
    }

    /// The ticks left before music may start.
    #[doc(hidden)]
    pub fn no_music_delay(&self) -> i32 {
        self.no_music_delay
    }

    /// The music's stream and the record's, for tests.
    #[doc(hidden)]
    pub fn streams(&self) -> (Option<&StreamHandle>, Option<&StreamHandle>) {
        (self.music.as_ref(), self.record.as_ref())
    }
}

impl Default for SoundEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for SoundEngine {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// `Math.min(float, float)`: NaN if either is NaN, where Rust's `f32::min` would return the other.
fn java_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a <= b {
        a
    } else {
        b
    }
}

/// `LevelRenderer.playSound`'s test before it plays a sound: whether a sound `distance_sqr` (squared, in blocks) from
/// the camera is within its range, 16 blocks or `16 * volume` for a loud one.
pub fn in_hearing_range(distance_sqr: f64, volume: f32) -> bool {
    let mut dd = 16.0f32;
    if volume > 1.0 {
        dd *= volume;
    }
    distance_sqr < (dd * dd) as f64
}
