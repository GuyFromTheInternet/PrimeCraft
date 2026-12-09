//! Decoding sound files: WAVE tones written here, and two short Vorbis tones in `tests/data` (sine waves made with
//! `ffmpeg -f lavfi -i "sine=frequency=440:sample_rate=22050:duration=0.5" -ac 1 -c:a libvorbis -q:a 0
//! tone_440hz_mono.ogg`, and a 330 Hz stereo one with the right channel at half volume). No game sounds.

use pc_audio::audio_files::{self, AudioError};
use pc_audio::audio_stream::{FRAMES, StreamDecoder};
use std::path::{Path, PathBuf};

const MONO_OGG: &[u8] = include_bytes!("data/tone_440hz_mono.ogg");
const STEREO_OGG: &[u8] = include_bytes!("data/tone_330hz_stereo.ogg");

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pc-audio-decode-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_wav<S: hound::Sample + Copy>(path: &Path, spec: hound::WavSpec, samples: &[S]) {
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for &s in samples {
        w.write_sample(s).unwrap();
    }
    w.finalize().unwrap();
}

fn spec(channels: u16, bits: u16, format: hound::SampleFormat) -> hound::WavSpec {
    hound::WavSpec { channels, sample_rate: 22050, bits_per_sample: bits, sample_format: format }
}

#[test]
fn wave_files_of_every_pcm_kind() {
    let dir = temp_dir("wave");
    let int = hound::SampleFormat::Int;

    let path = dir.join("mono16.wav");
    write_wav(&path, spec(1, 16, int), &[0i16, 1000, -1000, 32767, -32768]);
    let pcm = audio_files::load(&path).unwrap();
    assert_eq!((pcm.channels, pcm.sample_rate), (1, 22050));
    assert_eq!(&*pcm.samples, &[0, 1000, -1000, 32767, -32768]);

    let path = dir.join("stereo16.wav");
    write_wav(&path, spec(2, 16, int), &[1i16, 2, 3, 4]);
    let pcm = audio_files::load(&path).unwrap();
    assert_eq!((pcm.channels, pcm.frames()), (2, 2));
    assert_eq!(&*pcm.samples, &[1, 2, 3, 4]);

    // 8-bit is shifted up; 24-bit keeps its top 16 bits; float is scaled.
    let path = dir.join("mono8.wav");
    write_wav(&path, spec(1, 8, int), &[-128i8, 0, 127]);
    assert_eq!(&*audio_files::load(&path).unwrap().samples, &[-32768, 0, 32512]);
    let path = dir.join("mono24.wav");
    write_wav(&path, spec(1, 24, int), &[8_388_607i32, -8_388_608, 256]);
    assert_eq!(&*audio_files::load(&path).unwrap().samples, &[32767, -32768, 1]);
    let path = dir.join("float.wav");
    write_wav(&path, spec(1, 32, hound::SampleFormat::Float), &[1.0f32, -1.0, 0.5, 2.0]);
    assert_eq!(&*audio_files::load(&path).unwrap().samples, &[32767, -32767, 16383, 32767]);

    // More than two channels: the first two.
    let path = dir.join("quad.wav");
    write_wav(&path, spec(4, 16, int), &[1i16, 2, 3, 4, 5, 6, 7, 8]);
    let pcm = audio_files::load(&path).unwrap();
    assert_eq!(pcm.channels, 2);
    assert_eq!(&*pcm.samples, &[1, 2, 5, 6]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn unusable_files_are_errors_not_panics() {
    let dir = temp_dir("bad");
    assert!(matches!(audio_files::load(&dir.join("missing.ogg")), Err(AudioError::Read { .. })));
    for (name, bytes) in
        [("junk.ogg", &b"not a vorbis file"[..]), ("junk.wav", b"RIFF"), ("empty.mus", b""), ("readme.txt", b"hello")]
    {
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        assert!(matches!(audio_files::load(&path), Err(AudioError::Decode { .. })), "{name}");
    }
    let path = dir.join("tone.wav");
    write_wav(&path, spec(1, 16, hound::SampleFormat::Int), &[0i16; 10]);
    assert!(matches!(StreamDecoder::open(&path), Err(AudioError::NotVorbis { .. })));
    let _ = std::fs::remove_dir_all(dir);
}

/// Sign changes per second: twice the frequency of a sine.
fn zero_crossings(samples: impl Iterator<Item = i16>) -> usize {
    let mut last = 0i16;
    let mut n = 0;
    for s in samples {
        if s != 0 {
            if (s > 0) != (last > 0) && last != 0 {
                n += 1;
            }
            last = s;
        }
    }
    n
}

#[test]
fn vorbis_decodes_to_the_tone() {
    let dir = temp_dir("vorbis");
    let path = dir.join("tone.ogg");
    std::fs::write(&path, MONO_OGG).unwrap();
    let pcm = audio_files::load(&path).unwrap();
    assert_eq!((pcm.channels, pcm.sample_rate), (1, 22050));
    // Half a second, plus the encoder's padding, which lewton keeps as ffmpeg's own decoder does.
    assert!((11025..=12100).contains(&pcm.frames()), "{} frames", pcm.frames());
    let crossings = zero_crossings(pcm.samples.iter().copied());
    assert!((430..=450).contains(&crossings), "{crossings} crossings for 440 Hz over half a second");
    // ffmpeg's sine is an eighth of full scale.
    let peak = pcm.samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
    assert!((3500..=4700).contains(&peak), "peak {peak}");
    let _ = std::fs::remove_dir_all(dir);
}

/// What b1.7.3's tools did to make a .mus file: the inverse of `unscramble`.
fn scramble(bytes: &mut [u8], mut seed: i32) {
    for b in bytes {
        let plain = *b as i8;
        *b = ((plain as i32) ^ (seed >> 8)) as u8;
        seed = seed.wrapping_mul(498_729_871).wrapping_add(85731_i32.wrapping_mul(plain as i32));
    }
}

#[test]
fn mus_files_decode_as_the_vorbis_inside() {
    let dir = temp_dir("mus");
    let ogg = dir.join("tone.ogg");
    std::fs::write(&ogg, MONO_OGG).unwrap();
    // The key is the hash of the plain name, space and all, as Mojang scrambled `where are we now.mus`.
    let mus = dir.join("my tone.MUS");
    let mut bytes = MONO_OGG.to_vec();
    scramble(&mut bytes, pc_core::java::string_hash("my tone.MUS"));
    assert_ne!(bytes, MONO_OGG);
    std::fs::write(&mus, &bytes).unwrap();
    assert!(audio_files::is_vorbis(&mus));
    assert_eq!(audio_files::load(&mus).unwrap(), audio_files::load(&ogg).unwrap());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn streams_decode_in_chunks() {
    let dir = temp_dir("stream");
    let path = dir.join("song.ogg");
    std::fs::write(&path, STEREO_OGG).unwrap();
    let mut decoder = StreamDecoder::open(&path).unwrap();
    assert_eq!((decoder.channels(), decoder.sample_rate()), (2, 44100));
    let mut chunks = Vec::new();
    while let Some(chunk) = decoder.next_chunk() {
        chunks.push(chunk);
    }
    assert!(decoder.next_chunk().is_none());
    // A quarter second at 44.1 kHz: one full chunk, then the rest.
    assert_eq!(chunks[0].len(), FRAMES * 2);
    let frames: usize = chunks.iter().map(|c| c.len() / 2).sum();
    assert!((11025..=12100).contains(&frames), "{frames} frames");
    // The same audio as decoding it whole.
    let whole = audio_files::load(&path).unwrap();
    assert_eq!(chunks.concat(), whole.samples.to_vec());
    // The right channel is at half volume.
    let rms = |ch: usize| {
        let s: f64 = whole.samples.iter().skip(ch).step_by(2).map(|&v| (v as f64).powi(2)).sum();
        (s / frames as f64).sqrt()
    };
    let ratio = rms(1) / rms(0);
    assert!((0.45..=0.55).contains(&ratio), "right/left {ratio}");
    let _ = std::fs::remove_dir_all(dir);
}
