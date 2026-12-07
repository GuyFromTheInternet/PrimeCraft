//! Music and records, played while they decode (Java: `net.minecraft.client.sound.AudioStream`).
//!
//! The Java class kept the compressed file in memory and refilled four OpenAL buffers of 8192 frames from it, on a
//! feeder thread. Here the same happens in three parts:
//! - [`StreamDecoder`] keeps the file in memory and decodes it a chunk of [`FRAMES`] frames at a time, on the sound
//!   thread;
//! - the chunks pass to the mixer through a channel that holds [`BUFFERS`] of them;
//! - [`StreamHandle`] is what the game holds: it can ask whether the stream is still playing, and close it.

use crate::audio_files::{self, AudioError};
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Chunks queued ahead of the mixer: `AudioStream.BUFFERS`.
pub const BUFFERS: usize = 4;
/// Sample frames per chunk: about a fifth of a second at 44.1 kHz (`AudioStream.FRAMES`).
pub const FRAMES: usize = 8192;

/// Decoded samples on their way to the mixer, interleaved.
pub type Chunk = Box<[i16]>;

/// A stream's state, shared by the game, the sound thread and the mixer.
#[derive(Debug, Default)]
pub struct StreamState {
    closed: AtomicBool,
    finished: AtomicBool,
}

impl StreamState {
    /// No more sound will come: the file has played out, or could not be opened, or there is no sound device.
    pub fn finish(&self) {
        self.finished.store(true, Ordering::Release);
    }

    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Acquire)
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }
}

/// The game's hold on a playing stream (what `SoundEngine.music` and `.record` were).
#[derive(Debug)]
pub struct StreamHandle {
    pub id: u64,
    pub state: Arc<StreamState>,
}

impl StreamHandle {
    pub fn new(id: u64) -> Self {
        Self { id, state: Arc::new(StreamState::default()) }
    }

    /// `isPlaying`: whether sound is still coming. False once the file has played out or the stream was closed.
    pub fn is_playing(&self) -> bool {
        !self.state.is_closed() && !self.state.is_finished()
    }

    /// Marks the stream closed. The engine also tells the sound thread to stop it.
    pub fn close(&self) {
        self.state.closed.store(true, Ordering::Release);
    }
}

/// An Ogg Vorbis file decoding a chunk at a time.
pub struct StreamDecoder {
    reader: lewton::inside_ogg::OggStreamReader<Cursor<Vec<u8>>>,
    channels: usize,
    sample_rate: u32,
    /// Decoded samples not yet sent: Vorbis packets do not line up with chunks.
    pending: Vec<i16>,
    ended: bool,
}

impl StreamDecoder {
    /// `AudioStream.open`: only Ogg Vorbis streams (`.ogg` or `.mus`); the whole file is read into memory first.
    pub fn open(path: &Path) -> Result<Self, AudioError> {
        if !audio_files::is_vorbis(path) {
            return Err(AudioError::NotVorbis { path: path.display().to_string() });
        }
        let bytes = audio_files::read(path)?;
        let reader = lewton::inside_ogg::OggStreamReader::new(Cursor::new(bytes))
            .map_err(|e| AudioError::Decode { path: path.display().to_string(), reason: e.to_string() })?;
        let channels = (reader.ident_hdr.audio_channels as usize).max(1);
        let sample_rate = reader.ident_hdr.audio_sample_rate;
        Ok(Self { reader, channels, sample_rate, pending: Vec::with_capacity(FRAMES * 2), ended: false })
    }

    /// 1 or 2: a file with more channels plays its first two.
    pub fn channels(&self) -> u16 {
        self.channels.min(2) as u16
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// The next chunk of up to [`FRAMES`] frames, or `None` once the file is played out. A decoding error ends the
    /// stream, as it did for stb_vorbis.
    pub fn next_chunk(&mut self) -> Option<Chunk> {
        while !self.ended && self.pending.len() < FRAMES * self.channels {
            match self.reader.read_dec_packet_itl() {
                Ok(Some(packet)) => self.pending.extend(packet),
                Ok(None) => self.ended = true,
                Err(e) => {
                    tracing::debug!("a sound stream stopped decoding: {e}");
                    self.ended = true;
                }
            }
        }
        let take = self.pending.len().min(FRAMES * self.channels);
        let take = take - take % self.channels;
        if take == 0 {
            return None;
        }
        let chunk: Chunk = if self.channels <= 2 {
            self.pending.drain(..take).collect()
        } else {
            let c = self.channels;
            let chunk = self.pending[..take].chunks_exact(c).flat_map(|f| [f[0], f[1]]).collect();
            self.pending.drain(..take);
            chunk
        };
        Some(chunk)
    }
}
