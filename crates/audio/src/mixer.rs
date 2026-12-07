//! The mixer: what OpenAL did for the Java game (Java: the OpenAL half of `SoundEngine` and `AudioStream`).
//!
//! The Java game set OpenAL sources' parameters and let OpenAL Soft mix. This keeps the same model, so the numbers the
//! game computes mean the same thing:
//! - a fixed pool of [`SOURCES`] sources for effects, a new sound taking an idle one or else the one playing longest
//!   that is not loud ([`SourcePool`], `SoundEngine.takeSource`);
//! - each source's gain, pitch, position, reference and maximum distance and roll-off, as OpenAL keeps them, a value
//!   OpenAL would refuse leaving the old one ([`SourceParams`]);
//! - OpenAL's `AL_LINEAR_DISTANCE_CLAMPED` model, the one the game chose ([`linear_distance_clamped`]);
//! - the listener's position and facing ([`Listener`]);
//! - pitch as playback speed, resampled linearly to the device's rate;
//! - music and records as their own sources, fed decoded audio a chunk at a time.
//!
//! Panning is simpler than OpenAL Soft's: mono sounds pan with constant power along the listener's left-right axis,
//! and stereo sounds play their channels as they are, as OpenAL plays stereo. The gains themselves are OpenAL's.
//!
//! The mixer runs on the device's audio thread. It never blocks and never allocates once running, except to grow its
//! buffer if the device asks for more frames than before.

use crate::audio_files::Pcm;
use crate::audio_stream::{Chunk, StreamState};
use crossbeam_channel::{Receiver, TryRecvError};
use std::sync::Arc;

/// Sources for effects: `SoundEngine.SOURCES`.
pub const SOURCES: usize = 28;

/// Where a source plays: the two ways the Java game placed one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Placement {
    /// `placeInWorld`: at a point in the world, fading linearly to silence `range` blocks away.
    World { x: f32, y: f32, z: f32, range: f32 },
    /// On the listener at full volume, wherever it is: relative to the listener, at its origin, with no roll-off.
    /// Interface sounds and music.
    Listener,
}

/// The OpenAL source parameters the game sets. A source keeps them from one sound to the next, as OpenAL's did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceParams {
    pub relative: bool,
    pub position: [f32; 3],
    pub reference_distance: f32,
    pub max_distance: f32,
    pub rolloff: f32,
    pub pitch: f32,
    pub gain: f32,
}

impl Default for SourceParams {
    /// OpenAL's defaults for a new source.
    fn default() -> Self {
        Self {
            relative: false,
            position: [0.0; 3],
            reference_distance: 1.0,
            max_distance: f32::MAX,
            rolloff: 1.0,
            pitch: 1.0,
            gain: 1.0,
        }
    }
}

/// OpenAL Soft's test for distances, gains, pitch and roll-off: not negative, and finite. A refused value raised
/// `AL_INVALID_VALUE` and left the source as it was.
fn al_valid(v: f32) -> bool {
    v >= 0.0 && v.is_finite()
}

impl SourceParams {
    /// The calls the Java game made for `placement`: `placeInWorld`'s five, or the three for a sound on the listener.
    pub fn place(&mut self, placement: Placement) {
        match placement {
            Placement::World { x, y, z, range } => {
                self.relative = false;
                self.set_position([x, y, z]);
                self.set_reference_distance(0.0);
                self.set_max_distance(range);
                self.set_rolloff(1.0);
            }
            Placement::Listener => {
                self.relative = true;
                self.set_position([0.0; 3]);
                self.set_rolloff(0.0);
            }
        }
    }

    pub fn set_position(&mut self, p: [f32; 3]) {
        if p.iter().all(|v| v.is_finite()) {
            self.position = p;
        }
    }

    pub fn set_reference_distance(&mut self, v: f32) {
        if al_valid(v) {
            self.reference_distance = v;
        }
    }

    pub fn set_max_distance(&mut self, v: f32) {
        if al_valid(v) {
            self.max_distance = v;
        }
    }

    pub fn set_rolloff(&mut self, v: f32) {
        if al_valid(v) {
            self.rolloff = v;
        }
    }

    pub fn set_pitch(&mut self, v: f32) {
        if al_valid(v) {
            self.pitch = v;
        }
    }

    pub fn set_gain(&mut self, v: f32) {
        if al_valid(v) {
            self.gain = v;
        }
    }
}

/// The listener: where the player's head is and which way it faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    pub position: [f32; 3],
    /// The "at" vector: where the listener faces.
    pub at: [f32; 3],
    pub up: [f32; 3],
}

impl Default for Listener {
    /// OpenAL's default listener: at the origin, facing -z, up +y.
    fn default() -> Self {
        Self { position: [0.0; 3], at: [0.0, 0.0, -1.0], up: [0.0, 1.0, 0.0] }
    }
}

impl Listener {
    /// `alListener3f(AL_POSITION)`; refused if not finite.
    pub fn set_position(&mut self, p: [f32; 3]) {
        if p.iter().all(|v| v.is_finite()) {
            self.position = p;
        }
    }

    /// `alListenerfv(AL_ORIENTATION)`: "at" then "up"; refused if not finite.
    pub fn set_orientation(&mut self, o: [f32; 6]) {
        if o.iter().all(|v| v.is_finite()) {
            self.at = [o[0], o[1], o[2]];
            self.up = [o[3], o[4], o[5]];
        }
    }
}

/// `AL_LINEAR_DISTANCE_CLAMPED` (OpenAL 1.1, 3.4.4): full gain up to the reference distance, falling linearly to
/// `1 - rolloff` at the maximum distance and staying there. With the game's reference 0 and roll-off 1, a sound fades
/// from full at its source to silence `max` blocks away.
pub fn linear_distance_clamped(distance: f32, reference: f32, max: f32, rolloff: f32) -> f32 {
    // OpenAL Soft applies no attenuation when the maximum is below the reference.
    if max < reference {
        return 1.0;
    }
    let d = distance.max(reference).min(max);
    if max == reference {
        return 1.0;
    }
    (1.0 - rolloff * (d - reference) / (max - reference)).max(0.0)
}

/// What a source sounds like from where the listener is: its gain after distance (clamped to OpenAL's 0 to 1), and
/// its direction across the listener, -1 full left to 1 full right.
pub fn source_gain(params: &SourceParams, listener: &Listener) -> (f32, f32) {
    let p = params.position;
    // A relative source's position is already in the listener's space; another's is in the world's.
    let (offset, right) = if params.relative {
        (p, [1.0, 0.0, 0.0])
    } else {
        let l = listener.position;
        ([p[0] - l[0], p[1] - l[1], p[2] - l[2]], normalize(cross(listener.at, listener.up)))
    };
    let distance = dot(offset, offset).sqrt();
    let attenuation = linear_distance_clamped(distance, params.reference_distance, params.max_distance, params.rolloff);
    let gain = (params.gain * attenuation).clamp(0.0, 1.0);
    let pan = if distance > 1e-4 { (dot(offset, right) / distance).clamp(-1.0, 1.0) } else { 0.0 };
    (gain, pan)
}

/// Constant-power panning: the left and right gains for `pan` from -1 (left) to 1 (right). Centre is 1/sqrt(2) in
/// each, so a sound is as loud wherever it is.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    (((1.0 - pan) * 0.5).sqrt(), ((1.0 + pan) * 0.5).sqrt())
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = dot(v, v).sqrt();
    if len > 0.0 { [v[0] / len, v[1] / len, v[2] / len] } else { [1.0, 0.0, 0.0] }
}

/// `SoundEngine.takeSource`'s choice of source, apart from the OpenAL calls: an idle source if there is one, else the
/// one playing longest that is not important. Sounds louder than full volume are important and never cut off.
#[derive(Clone, Debug)]
pub struct SourcePool {
    important: [bool; SOURCES],
    started_at: [i64; SOURCES],
    play_count: i64,
}

impl Default for SourcePool {
    fn default() -> Self {
        Self { important: [false; SOURCES], started_at: [0; SOURCES], play_count: 0 }
    }
}

impl SourcePool {
    /// The source for a new sound, given which sources are playing; `None` if every one is busy with an important
    /// sound.
    pub fn take(&mut self, important: bool, is_playing: impl Fn(usize) -> bool) -> Option<usize> {
        let mut chosen = (0..SOURCES).find(|&i| !is_playing(i));
        if chosen.is_none() {
            for i in 0..SOURCES {
                if !self.important[i] && chosen.is_none_or(|c| self.started_at[i] < self.started_at[c]) {
                    chosen = Some(i);
                }
            }
        }
        let chosen = chosen?;
        self.important[chosen] = important;
        self.play_count += 1;
        self.started_at[chosen] = self.play_count;
        Some(chosen)
    }
}

/// What the mixer is told, in order, by the sound thread.
pub enum MixerCommand {
    Listener {
        position: [f32; 3],
        orientation: [f32; 6],
    },
    /// Start a decoded sound on a source from the pool.
    Play {
        pcm: Arc<Pcm>,
        important: bool,
        placement: Placement,
        pitch: f32,
        gain: f32,
    },
    /// Start a stream, fed chunk by chunk through `chunks` until its sender is dropped.
    OpenStream {
        id: u64,
        chunks: Receiver<Chunk>,
        channels: u16,
        sample_rate: u32,
        placement: Placement,
        gain: f32,
        state: Arc<StreamState>,
    },
    StreamGain {
        id: u64,
        gain: f32,
    },
    CloseStream {
        id: u64,
    },
}

/// Pitch below which OpenAL Soft stops slowing a sound (its smallest resampling step).
const MIN_STEP: f64 = 1.0 / 16384.0;
/// OpenAL Soft's highest pitch.
const MAX_PITCH: f64 = 255.0;

/// A sound playing on a pool source.
struct Voice {
    pcm: Arc<Pcm>,
    /// Position in source frames.
    pos: f64,
    gains: [f32; 2],
}

/// One of the pool's sources: its parameters, kept between sounds, and what it is playing.
#[derive(Default)]
struct Source {
    params: SourceParams,
    voice: Option<Voice>,
}

/// Music or a record.
struct StreamVoice {
    id: u64,
    chunks: Receiver<Chunk>,
    channels: usize,
    sample_rate: u32,
    params: SourceParams,
    state: Arc<StreamState>,
    /// The chunk playing and the one after it, for interpolating across the join.
    cur: Chunk,
    ahead: Option<Chunk>,
    /// The sender has gone: nothing more will come.
    ended: bool,
    pos: f64,
    gains: [f32; 2],
}

impl StreamVoice {
    fn frames(chunk: &[i16], channels: usize) -> usize {
        chunk.len() / channels
    }

    /// Fetches the next chunk into `ahead` if it is free. False if none is ready (an underrun) or none will come.
    fn fetch(&mut self) -> bool {
        if self.ahead.is_some() {
            return true;
        }
        match self.chunks.try_recv() {
            Ok(chunk) => {
                self.ahead = Some(chunk);
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.ended = true;
                false
            }
        }
    }

    fn frame(&self, i: usize) -> [f32; 2] {
        let cur_frames = Self::frames(&self.cur, self.channels);
        let (chunk, i) = if i < cur_frames {
            (&self.cur[..], i)
        } else {
            match &self.ahead {
                Some(a) if i - cur_frames < Self::frames(a, self.channels) => (&a[..], i - cur_frames),
                _ => return [0.0; 2],
            }
        };
        sample_frame(chunk, self.channels, i)
    }
}

fn sample_frame(samples: &[i16], channels: usize, i: usize) -> [f32; 2] {
    const SCALE: f32 = 1.0 / 32768.0;
    if channels == 1 {
        let s = samples[i] as f32 * SCALE;
        [s, s]
    } else {
        [samples[i * 2] as f32 * SCALE, samples[i * 2 + 1] as f32 * SCALE]
    }
}

/// The left and right gains a source ends with this block: mono pans, stereo plays straight.
fn target_gains(params: &SourceParams, listener: &Listener, channels: usize) -> [f32; 2] {
    let (gain, pan) = source_gain(params, listener);
    if channels == 1 {
        let (l, r) = pan_gains(pan);
        [gain * l, gain * r]
    } else {
        [gain, gain]
    }
}

fn step(pitch: f32, sample_rate: u32, output_rate: u32) -> f64 {
    let pitch = (pitch as f64).min(MAX_PITCH);
    (pitch * sample_rate as f64 / output_rate as f64).max(MIN_STEP)
}

/// The mixer. [`Mixer::render`] fills interleaved stereo frames.
pub struct Mixer {
    output_rate: u32,
    listener: Listener,
    pool: SourcePool,
    sources: Vec<Source>,
    streams: Vec<StreamVoice>,
}

impl Mixer {
    pub fn new(output_rate: u32) -> Self {
        Self {
            output_rate: output_rate.max(1),
            listener: Listener::default(),
            pool: SourcePool::default(),
            sources: (0..SOURCES).map(|_| Source::default()).collect(),
            streams: Vec::with_capacity(2),
        }
    }

    /// Whether pool source `i` is playing (`AL_PLAYING`).
    pub fn is_playing(&self, i: usize) -> bool {
        self.sources[i].voice.is_some()
    }

    /// How many streams are playing.
    pub fn streams(&self) -> usize {
        self.streams.len()
    }

    pub fn listener(&self) -> &Listener {
        &self.listener
    }

    /// The parameters of pool source `i`.
    pub fn source_params(&self, i: usize) -> &SourceParams {
        &self.sources[i].params
    }

    pub fn apply(&mut self, command: MixerCommand) {
        match command {
            MixerCommand::Listener { position, orientation } => {
                self.listener.set_position(position);
                self.listener.set_orientation(orientation);
            }
            MixerCommand::Play { pcm, important, placement, pitch, gain } => {
                let sources = &self.sources;
                let Some(i) = self.pool.take(important, |i| sources[i].voice.is_some()) else { return };
                let source = &mut self.sources[i];
                source.params.place(placement);
                source.params.set_pitch(pitch);
                source.params.set_gain(gain);
                let gains = target_gains(&source.params, &self.listener, pcm.channels as usize);
                source.voice = Some(Voice { pcm, pos: 0.0, gains });
            }
            MixerCommand::OpenStream { id, chunks, channels, sample_rate, placement, gain, state } => {
                let mut params = SourceParams::default();
                params.place(placement);
                params.set_gain(gain);
                let channels = channels.clamp(1, 2) as usize;
                let gains = target_gains(&params, &self.listener, channels);
                self.streams.push(StreamVoice {
                    id,
                    chunks,
                    channels,
                    sample_rate,
                    params,
                    state,
                    cur: Box::new([]),
                    ahead: None,
                    ended: false,
                    pos: 0.0,
                    gains,
                });
            }
            MixerCommand::StreamGain { id, gain } => {
                if let Some(s) = self.streams.iter_mut().find(|s| s.id == id) {
                    s.params.set_gain(gain);
                }
            }
            MixerCommand::CloseStream { id } => self.streams.retain(|s| s.id != id),
        }
    }

    /// Mixes the next `out.len() / 2` frames into `out`, interleaved left and right, overwriting it.
    pub fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        let frames = out.len() / 2;
        if frames == 0 {
            return;
        }
        let inv = 1.0 / frames as f32;
        for source in &mut self.sources {
            let Some(voice) = &mut source.voice else { continue };
            let channels = voice.pcm.channels.clamp(1, 2) as usize;
            let target = target_gains(&source.params, &self.listener, channels);
            let step = step(source.params.pitch, voice.pcm.sample_rate, self.output_rate);
            let total = voice.pcm.frames();
            let samples = &voice.pcm.samples;
            let mut done = false;
            for f in 0..frames {
                if voice.pos >= total as f64 {
                    done = true;
                    break;
                }
                let i = voice.pos as usize;
                let t = (voice.pos - i as f64) as f32;
                let a = sample_frame(samples, channels, i);
                let b = if i + 1 < total { sample_frame(samples, channels, i + 1) } else { [0.0; 2] };
                // Gains slide from last block's to this one's, so a moving listener does not click.
                let k = (f + 1) as f32 * inv;
                let gl = voice.gains[0] + (target[0] - voice.gains[0]) * k;
                let gr = voice.gains[1] + (target[1] - voice.gains[1]) * k;
                out[f * 2] += (a[0] + (b[0] - a[0]) * t) * gl;
                out[f * 2 + 1] += (a[1] + (b[1] - a[1]) * t) * gr;
                voice.pos += step;
            }
            voice.gains = target;
            if done || voice.pos >= total as f64 {
                source.voice = None;
            }
        }
        let listener = self.listener;
        let output_rate = self.output_rate;
        self.streams.retain_mut(|stream| {
            let finished = render_stream(stream, &listener, output_rate, out, inv);
            if finished {
                stream.state.finish();
            }
            !finished
        });
        for v in out.iter_mut() {
            *v = v.clamp(-1.0, 1.0);
        }
    }
}

/// Mixes a stream into `out`; true once it has played to its end.
fn render_stream(stream: &mut StreamVoice, listener: &Listener, output_rate: u32, out: &mut [f32], inv: f32) -> bool {
    let frames = out.len() / 2;
    let target = target_gains(&stream.params, listener, stream.channels);
    let step = step(stream.params.pitch, stream.sample_rate, output_rate);
    for f in 0..frames {
        // Move on to the next chunk once this one is played, and keep the one after in reach for interpolation.
        loop {
            let cur_frames = StreamVoice::frames(&stream.cur, stream.channels);
            if (stream.pos as usize) < cur_frames {
                if stream.pos as usize + 1 >= cur_frames {
                    stream.fetch();
                }
                break;
            }
            if !stream.fetch() {
                if stream.ended {
                    return true;
                }
                // An underrun: silence until the feeder catches up, then carry on where it stopped.
                stream.gains = target;
                return false;
            }
            stream.pos -= cur_frames as f64;
            stream.cur = stream.ahead.take().unwrap_or_default();
        }
        let i = stream.pos as usize;
        let t = (stream.pos - i as f64) as f32;
        let a = stream.frame(i);
        let b = stream.frame(i + 1);
        let k = (f + 1) as f32 * inv;
        let gl = stream.gains[0] + (target[0] - stream.gains[0]) * k;
        let gr = stream.gains[1] + (target[1] - stream.gains[1]) * k;
        out[f * 2] += (a[0] + (b[0] - a[0]) * t) * gl;
        out[f * 2 + 1] += (a[1] + (b[1] - a[1]) * t) * gr;
        stream.pos += step;
    }
    stream.gains = target;
    false
}
