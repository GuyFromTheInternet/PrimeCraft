//! Reading sound files (Java: `net.minecraft.client.sound.AudioFiles`): Ogg Vorbis (`.ogg`), the same in b1.7.3's
//! lightly scrambled form (`.mus`), and PCM WAVE (anything else). Effects decode whole into a [`Pcm`]; music and
//! records stream through [`crate::audio_stream`].
//!
//! The Java game decoded Vorbis with stb_vorbis and WAVE with `javax.sound`; here lewton and hound do it. Both
//! decoders give 16-bit samples, as OpenAL took them.

use std::io::Cursor;
use std::path::Path;

/// Why a sound could not be used. The Java game printed these and stayed silent for that sound.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("cannot read sound {path}: {source}")]
    Read { path: String, source: std::io::Error },
    #[error("cannot decode sound {path}: {reason}")]
    Decode { path: String, reason: String },
    #[error("cannot stream {path}: only Ogg Vorbis streams")]
    NotVorbis { path: String },
}

/// Decoded sound: interleaved 16-bit samples, mono or stereo, as an OpenAL buffer held them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pcm {
    /// 1 or 2.
    pub channels: u16,
    pub sample_rate: u32,
    /// `frames * channels` samples, interleaved.
    pub samples: Box<[i16]>,
}

impl Pcm {
    /// Sample frames: one sample per channel.
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1) as usize
    }
}

/// `read`: the file's bytes, unscrambled if it is a `.mus` file.
///
/// The key is the hash of the file's name. The Java game hashed the name as its URL spelled it ([`url_file_name`]).
/// That differs from the plain name when the name has a space or another character URLs encode. Mojang scrambled the
/// files with the plain name, so the Java game could not decode such a file. Its folder has one:
/// `streaming/where are we now.mus`, which no record plays. Here the plain name is hashed, so every file decodes. For
/// every other name the two spellings are the same.
pub fn read(path: &Path) -> Result<Vec<u8>, AudioError> {
    let mut bytes =
        std::fs::read(path).map_err(|source| AudioError::Read { path: path.display().to_string(), source })?;
    let name = file_name(path);
    if name.to_lowercase().ends_with(".mus") {
        unscramble(&mut bytes, pc_core::java::string_hash(&name));
    }
    Ok(bytes)
}

/// `unscramble`: undoes the scrambling of b1.7.3's `.mus` music. Each byte is XORed with a running key seeded from
/// the file name's hash, and the key then advances by the byte it produced.
pub fn unscramble(bytes: &mut [u8], mut seed: i32) {
    for b in bytes {
        // Java: (byte)(bytes[i] ^ seed >> 8), the byte sign-extended first.
        let value = ((*b as i8 as i32) ^ (seed >> 8)) as i8;
        *b = value as u8;
        seed = seed.wrapping_mul(498_729_871).wrapping_add(85731_i32.wrapping_mul(value as i32));
    }
}

/// `isVorbis`: whether the file is Ogg Vorbis by its name, `.ogg` or `.mus` in any case.
pub fn is_vorbis(path: &Path) -> bool {
    let name = file_name(path).to_lowercase();
    name.ends_with(".ogg") || name.ends_with(".mus")
}

/// `loadBuffer`: decodes a whole file. The Java game made an OpenAL buffer of it, or buffer 0 on failure.
pub fn load(path: &Path) -> Result<Pcm, AudioError> {
    let bytes = read(path)?;
    if is_vorbis(path) { decode_vorbis(bytes, path) } else { decode_wave(bytes, path) }
}

/// The file's name as the last segment of the URL the Java game made of its path (`File.toURI().toURL()`), the name
/// the Java game hashed a `.mus` file's key from ([`read`] says why this port does not).
///
/// `java.net.URI` percent-encodes, as UTF-8, every ASCII character outside letters, digits and `-_.!~*'();:@&=+$,/`,
/// and every non-ASCII space or control character; other non-ASCII characters stay as they are. So
/// `where are we now.mus` is hashed as `where%20are%20we%20now.mus`.
pub fn url_file_name(name: &str) -> String {
    const ALLOWED: &[u8] = b"-_.!~*'();:@&=+$,/";
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        let keep = if c.is_ascii() {
            c.is_ascii_alphanumeric() || ALLOWED.contains(&(c as u8))
        } else {
            !(is_java_space_char(c) || ('\u{80}'..='\u{9F}').contains(&c))
        };
        if keep {
            out.push(c);
        } else {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

/// `Character.isSpaceChar` beyond ASCII: Unicode's space, line and paragraph separators.
fn is_java_space_char(c: char) -> bool {
    matches!(
        c,
        '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn decode_error(path: &Path, reason: impl ToString) -> AudioError {
    AudioError::Decode { path: path.display().to_string(), reason: reason.to_string() }
}

fn decode_vorbis(bytes: Vec<u8>, path: &Path) -> Result<Pcm, AudioError> {
    let mut reader = lewton::inside_ogg::OggStreamReader::new(Cursor::new(bytes)).map_err(|e| decode_error(path, e))?;
    let channels = reader.ident_hdr.audio_channels as usize;
    let sample_rate = reader.ident_hdr.audio_sample_rate;
    let mut samples = Vec::new();
    loop {
        match reader.read_dec_packet_itl() {
            Ok(Some(packet)) => samples.extend(packet),
            Ok(None) => break,
            // stb_vorbis_decode_memory gave up on a damaged file; keep what decoded, as a stream would have played it.
            Err(e) if !samples.is_empty() => {
                tracing::debug!("sound {} is damaged after {} samples: {e}", path.display(), samples.len());
                break;
            }
            Err(e) => return Err(decode_error(path, e)),
        }
    }
    Ok(to_mono_or_stereo(samples, channels, sample_rate))
}

fn decode_wave(bytes: Vec<u8>, path: &Path) -> Result<Pcm, AudioError> {
    let mut reader = hound::WavReader::new(Cursor::new(bytes)).map_err(|e| decode_error(path, e))?;
    let spec = reader.spec();
    // javax.sound converts every PCM format to signed 16-bit: wider samples keep their top 16 bits, 8-bit ones are
    // shifted up, floats are scaled and clipped.
    let samples: Result<Vec<i16>, hound::Error> = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Int, 8) => reader.samples::<i8>().map(|s| s.map(|v| (v as i16) << 8)).collect(),
        (hound::SampleFormat::Int, 16) => reader.samples::<i16>().collect(),
        (hound::SampleFormat::Int, bits @ 17..=32) => {
            reader.samples::<i32>().map(|s| s.map(|v| (v >> (bits - 16)) as i16)).collect()
        }
        (hound::SampleFormat::Float, 32) => {
            reader.samples::<f32>().map(|s| s.map(|v| (v * 32767.0).clamp(-32768.0, 32767.0) as i16)).collect()
        }
        (format, bits) => return Err(decode_error(path, format!("unsupported WAVE format {format:?} {bits}-bit"))),
    };
    let samples = samples.map_err(|e| decode_error(path, e))?;
    Ok(to_mono_or_stereo(samples, spec.channels as usize, spec.sample_rate))
}

/// OpenAL took mono or stereo. The Java game called anything that was not mono stereo; here a file with more channels
/// keeps its first two rather than playing garbled.
fn to_mono_or_stereo(samples: Vec<i16>, channels: usize, sample_rate: u32) -> Pcm {
    let channels = channels.max(1);
    let samples: Box<[i16]> = if channels <= 2 {
        samples.into_boxed_slice()
    } else {
        samples.chunks_exact(channels).flat_map(|frame| [frame[0], frame[1]]).collect()
    };
    Pcm { channels: channels.min(2) as u16, sample_rate, samples }
}
