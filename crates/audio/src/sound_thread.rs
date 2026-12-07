//! The sound thread (Java: `SoundEngine.open` and its "Sound streaming" feeder thread).
//!
//! Started the first time the game asks for a sound to play, never before, so a game with no sound files never starts
//! it. On the thread:
//! - the device opens, with a cpal stream whose callback runs the [`Mixer`];
//! - effects are decoded on first use and kept (`SoundEngine.buffers`), so neither decoding nor mixing runs on the
//!   game thread;
//! - music and records are decoded a chunk at a time and fed to the mixer, a few times a second while one plays.
//!
//! It sleeps on its command channel when nothing streams, and ends when the engine drops its sender.

use crate::audio_files::{self, Pcm};
use crate::audio_stream::{BUFFERS, Chunk, StreamDecoder};
use crate::mixer::{Mixer, MixerCommand};
use crate::sound_engine::Command;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, TrySendError};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

/// How often streams are refilled while one plays: `SoundEngine.feed`'s sleep.
const FEED_INTERVAL: Duration = Duration::from_millis(50);

/// What the thread tells the engine.
#[derive(Debug, Default)]
pub(crate) struct ThreadShared {
    /// The device could not be opened: the game is silent from now on.
    pub failed: AtomicBool,
    /// Frames the device has asked the mixer for, for tests and diagnostics.
    pub frames: AtomicU64,
}

/// The engine's hold on the sound thread.
pub(crate) struct SoundThread {
    commands: Option<Sender<Command>>,
    shared: Arc<ThreadShared>,
    handle: Option<JoinHandle<()>>,
    done: Receiver<()>,
}

impl SoundThread {
    pub fn spawn() -> Self {
        let (commands, receiver) = crossbeam_channel::unbounded();
        let (done_tx, done) = crossbeam_channel::bounded(1);
        let shared = Arc::new(ThreadShared::default());
        let thread_shared = shared.clone();
        let handle = std::thread::Builder::new()
            .name("Sound".into())
            .spawn(move || {
                run(receiver, &thread_shared);
                let _ = done_tx.send(());
            })
            .map_err(|e| {
                tracing::warn!("cannot start the sound thread: {e}; the game will be silent");
                shared.failed.store(true, Ordering::Release);
            })
            .ok();
        Self { commands: Some(commands), shared, handle, done }
    }

    /// Sends a command; gives it back if the thread has gone.
    pub fn send(&self, command: Command) -> Result<(), Command> {
        match &self.commands {
            Some(commands) => commands.send(command).map_err(|e| e.0),
            None => Err(command),
        }
    }

    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Acquire)
    }

    pub fn frames_rendered(&self) -> u64 {
        self.shared.frames.load(Ordering::Relaxed)
    }

    /// Stops the thread and waits for it, up to a second as the Java game waited for its feeder.
    pub fn shutdown(&mut self) {
        self.commands = None;
        if let Some(handle) = self.handle.take() {
            if self.done.recv_timeout(Duration::from_secs(1)).is_ok() {
                let _ = handle.join();
            } else {
                tracing::warn!("the sound thread did not stop within a second; leaving it");
            }
        }
    }
}

impl Drop for SoundThread {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// A stream being decoded and fed.
struct Feeder {
    id: u64,
    decoder: StreamDecoder,
    chunks: Sender<Chunk>,
}

impl Feeder {
    /// `AudioStream.pump`: tops up the mixer's queue. False once the file is played out or the stream was closed.
    fn pump(&mut self) -> bool {
        while !self.chunks.is_full() {
            let Some(chunk) = self.decoder.next_chunk() else { return false };
            match self.chunks.try_send(chunk) {
                Ok(()) => {}
                Err(TrySendError::Full(_)) => unreachable!("only this thread sends"),
                Err(TrySendError::Disconnected(_)) => return false,
            }
        }
        true
    }
}

fn run(commands: Receiver<Command>, shared: &Arc<ThreadShared>) {
    let (mixer_tx, mixer_rx) = crossbeam_channel::unbounded();
    let _device = match open_device(mixer_rx, shared) {
        Ok(device) => device,
        Err(e) => {
            tracing::warn!("no sound: {e}; the game will be silent");
            shared.failed.store(true, Ordering::Release);
            // Say no more is coming to every stream the game opens until it notices.
            for command in commands {
                if let Command::OpenStream { state, .. } = command {
                    state.finish();
                }
            }
            return;
        }
    };
    let mut buffers: HashMap<Arc<Path>, Option<Arc<Pcm>>> = HashMap::new();
    let mut feeders: Vec<Feeder> = Vec::new();
    loop {
        let first = if feeders.is_empty() {
            match commands.recv() {
                Ok(c) => Some(c),
                Err(_) => break,
            }
        } else {
            match commands.recv_timeout(FEED_INTERVAL) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        };
        for command in first.into_iter().chain(commands.try_iter()) {
            handle(command, &mixer_tx, &mut buffers, &mut feeders);
        }
        feeders.retain_mut(Feeder::pump);
    }
}

fn handle(
    command: Command,
    mixer: &Sender<MixerCommand>,
    buffers: &mut HashMap<Arc<Path>, Option<Arc<Pcm>>>,
    feeders: &mut Vec<Feeder>,
) {
    let message = match command {
        Command::Listener { position, orientation } => MixerCommand::Listener { position, orientation },
        Command::Play { sound, important, placement, pitch, gain } => {
            // The Java game remembered a file that failed as buffer 0 and never tried it again.
            let pcm = buffers.entry(sound.clone()).or_insert_with(|| match audio_files::load(&sound) {
                Ok(pcm) => Some(Arc::new(pcm)),
                Err(e) => {
                    tracing::warn!("{e}");
                    None
                }
            });
            let Some(pcm) = pcm.clone() else { return };
            MixerCommand::Play { pcm, important, placement, pitch, gain }
        }
        Command::OpenStream { id, path, placement, gain, state } => match StreamDecoder::open(&path) {
            Ok(decoder) => {
                let (chunks, receiver) = crossbeam_channel::bounded(BUFFERS);
                let (channels, sample_rate) = (decoder.channels(), decoder.sample_rate());
                let mut feeder = Feeder { id, decoder, chunks };
                // `AudioStream.play`: fill the buffers before starting.
                if feeder.pump() {
                    feeders.push(feeder);
                }
                MixerCommand::OpenStream { id, chunks: receiver, channels, sample_rate, placement, gain, state }
            }
            Err(e) => {
                tracing::warn!("{e}");
                state.finish();
                return;
            }
        },
        Command::StreamGain { id, gain } => MixerCommand::StreamGain { id, gain },
        Command::CloseStream { id } => {
            feeders.retain(|f| f.id != id);
            MixerCommand::CloseStream { id }
        }
    };
    let _ = mixer.send(message);
}

/// Opens the default output device with a stream that runs the mixer. The stream plays until dropped.
fn open_device(mixer_rx: Receiver<MixerCommand>, shared: &Arc<ThreadShared>) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("no audio output device")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    tracing::info!("sound: {} Hz, {} channels, {format}", config.sample_rate, config.channels);
    let shared = shared.clone();
    use cpal::SampleFormat as F;
    let stream = match format {
        F::F32 => build::<f32>(&device, config, mixer_rx, shared),
        F::F64 => build::<f64>(&device, config, mixer_rx, shared),
        F::I16 => build::<i16>(&device, config, mixer_rx, shared),
        F::I32 => build::<i32>(&device, config, mixer_rx, shared),
        F::I8 => build::<i8>(&device, config, mixer_rx, shared),
        F::U8 => build::<u8>(&device, config, mixer_rx, shared),
        F::U16 => build::<u16>(&device, config, mixer_rx, shared),
        F::U32 => build::<u32>(&device, config, mixer_rx, shared),
        other => return Err(format!("unsupported sample format {other}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

/// The device's callback: apply what the sound thread sent, mix in stereo, spread over the device's channels.
fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    commands: Receiver<MixerCommand>,
    shared: Arc<ThreadShared>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: cpal::SizedSample + cpal::FromSample<f32> + Send + 'static,
{
    let channels = (config.channels as usize).max(1);
    let mut mixer = Mixer::new(config.sample_rate);
    // Room for a large device buffer, so the callback does not allocate.
    let mut stereo: Vec<f32> = Vec::with_capacity(16384);
    let data = move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
        for command in commands.try_iter() {
            mixer.apply(command);
        }
        let frames = data.len() / channels;
        stereo.resize(frames * 2, 0.0);
        mixer.render(&mut stereo);
        for (frame, lr) in data.chunks_exact_mut(channels).zip(stereo.chunks_exact(2)) {
            if channels == 1 {
                frame[0] = T::from_sample((lr[0] + lr[1]) * 0.5);
            } else {
                frame[0] = T::from_sample(lr[0]);
                frame[1] = T::from_sample(lr[1]);
                for s in &mut frame[2..] {
                    *s = T::from_sample(0.0f32);
                }
            }
        }
        shared.frames.fetch_add(frames as u64, Ordering::Relaxed);
    };
    let error = |e: cpal::Error| tracing::warn!("sound device: {e}");
    device.build_output_stream::<T, _, _>(config, data, error, None)
}
