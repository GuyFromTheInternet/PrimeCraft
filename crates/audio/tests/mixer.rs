//! The mixer: OpenAL's distance model and source parameters, panning, pitch, resampling, the source pool and streams.
//! Everything here runs without a sound device.

use pc_audio::audio_files::Pcm;
use pc_audio::audio_stream::StreamState;
use pc_audio::mixer::{
    Listener, Mixer, MixerCommand, Placement, SOURCES, SourceParams, SourcePool, linear_distance_clamped, pan_gains,
    source_gain,
};
use std::f32::consts::FRAC_1_SQRT_2;
use std::sync::Arc;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

/// A sound of `frames` frames, every sample `value`.
fn pcm(channels: u16, sample_rate: u32, frames: usize, value: i16) -> Arc<Pcm> {
    Arc::new(Pcm { channels, sample_rate, samples: vec![value; frames * channels as usize].into_boxed_slice() })
}

fn play(mixer: &mut Mixer, pcm: Arc<Pcm>, placement: Placement, pitch: f32, gain: f32, important: bool) {
    mixer.apply(MixerCommand::Play { pcm, important, placement, pitch, gain });
}

/// Facing +z (south, the player's yaw 0), at `position`: the listener SoundEngine.update sets for yaw 0.
fn facing_south(position: [f32; 3]) -> Listener {
    Listener { position, at: [0.0, 0.0, 1.0], up: [0.0, 1.0, 0.0] }
}

#[test]
fn attenuation_is_openal_linear_clamped() {
    // The game's effects: reference 0, maximum 16, roll-off 1. Full at the source, silent 16 blocks away and beyond.
    for (distance, gain) in [(0.0, 1.0), (4.0, 0.75), (8.0, 0.5), (12.0, 0.25), (16.0, 0.0), (40.0, 0.0)] {
        assert_eq!(linear_distance_clamped(distance, 0.0, 16.0, 1.0), gain, "distance {distance}");
    }
    // A loud sound (volume 2) reaches 32 blocks; a record 64.
    assert_eq!(linear_distance_clamped(8.0, 0.0, 32.0, 1.0), 0.75);
    assert_eq!(linear_distance_clamped(16.0, 0.0, 64.0, 1.0), 0.75);
    // Inside the reference distance the gain is full.
    assert_eq!(linear_distance_clamped(0.5, 1.0, 11.0, 1.0), 1.0);
    assert_eq!(linear_distance_clamped(6.0, 1.0, 11.0, 1.0), 0.5);
    // No roll-off: interface sounds and music, wherever they are.
    assert_eq!(linear_distance_clamped(100.0, 0.0, 16.0, 0.0), 1.0);
    // More roll-off reaches silence sooner, and never goes below it.
    assert_eq!(linear_distance_clamped(4.0, 0.0, 16.0, 2.0), 0.5);
    assert_eq!(linear_distance_clamped(12.0, 0.0, 16.0, 2.0), 0.0);
    // A maximum below the reference turns attenuation off, as in OpenAL Soft.
    assert_eq!(linear_distance_clamped(50.0, 10.0, 5.0, 1.0), 1.0);
}

#[test]
fn gain_and_direction_from_the_listener() {
    let listener = facing_south([0.0, 64.0, 0.0]);
    let mut params = SourceParams::default();
    let mut at = |x: f32, y: f32, z: f32, range: f32, gain: f32| {
        params.place(Placement::World { x, y, z, range });
        params.set_gain(gain);
        source_gain(&params, &listener)
    };
    // Facing south, east (+x) is on the left.
    let (gain, pan) = at(5.0, 64.0, 0.0, 16.0, 1.0);
    assert!(close(gain, 0.6875) && close(pan, -1.0), "{gain} {pan}");
    let (gain, pan) = at(-3.0, 64.0, 0.0, 16.0, 1.0);
    assert!(close(gain, 0.8125) && close(pan, 1.0), "{gain} {pan}");
    // Straight ahead or above: centred.
    let (gain, pan) = at(0.0, 64.0, 8.0, 16.0, 0.5);
    assert!(close(gain, 0.25) && close(pan, 0.0), "{gain} {pan}");
    let (gain, pan) = at(0.0, 72.0, 0.0, 32.0, 1.0);
    assert!(close(gain, 0.75) && close(pan, 0.0), "{gain} {pan}");
    // Half way between ahead and to the left.
    let (_, pan) = at(4.0, 64.0, 4.0, 16.0, 1.0);
    assert!(close(pan, -FRAC_1_SQRT_2), "{pan}");
    // Out of range.
    assert_eq!(at(0.0, 64.0, -20.0, 16.0, 1.0).0, 0.0);
    // Gain is clamped to OpenAL's maximum of 1.
    assert_eq!(at(0.0, 64.0, 0.0, 16.0, 3.0).0, 1.0);

    // On the listener: full gain, centred, however far the listener is from the origin.
    params.place(Placement::Listener);
    params.set_gain(0.25);
    let far = facing_south([1e6, 64.0, -1e6]);
    assert_eq!(source_gain(&params, &far), (0.25, 0.0));
}

#[test]
fn panning_keeps_power() {
    let (l, r) = pan_gains(0.0);
    assert!(close(l, FRAC_1_SQRT_2) && close(r, FRAC_1_SQRT_2));
    assert_eq!(pan_gains(-1.0), (1.0, 0.0));
    assert_eq!(pan_gains(1.0), (0.0, 1.0));
    for i in -10..=10 {
        let (l, r) = pan_gains(i as f32 / 10.0);
        assert!(close(l * l + r * r, 1.0));
    }
}

#[test]
fn refused_values_leave_the_old_ones() {
    let mut p = SourceParams::default();
    p.set_gain(0.5);
    for bad in [-1.0, f32::NAN, f32::INFINITY] {
        p.set_gain(bad);
        p.set_pitch(bad);
        p.set_max_distance(bad);
        p.set_reference_distance(bad);
        p.set_rolloff(bad);
    }
    assert_eq!(p.gain, 0.5);
    assert_eq!(p.pitch, 1.0);
    assert_eq!(p.max_distance, f32::MAX);
    assert_eq!(p.reference_distance, 1.0);
    assert_eq!(p.rolloff, 1.0);
    p.set_position([1.0, f32::NAN, 0.0]);
    assert_eq!(p.position, [0.0; 3]);
    // Zero is allowed for all of them.
    p.set_pitch(0.0);
    assert_eq!(p.pitch, 0.0);
}

#[test]
fn a_mono_sound_plays_centred_on_the_listener() {
    let mut mixer = Mixer::new(48000);
    play(&mut mixer, pcm(1, 48000, 1000, 16384), Placement::Listener, 1.0, 1.0, false);
    assert!(mixer.is_playing(0));
    let mut out = vec![0.0; 2 * 256];
    mixer.render(&mut out);
    assert!(out.iter().all(|&v| close(v, 0.5 * FRAC_1_SQRT_2)), "{:?}", &out[..4]);
    // 1000 frames: three more blocks of 256 play it out.
    for _ in 0..3 {
        mixer.render(&mut out);
    }
    assert!(!mixer.is_playing(0));
    let sounding = out.chunks(2).filter(|f| f[0] != 0.0).count();
    assert_eq!(sounding, 1000 - 3 * 256);
}

#[test]
fn stereo_plays_its_channels_as_they_are() {
    let mut mixer = Mixer::new(44100);
    let stereo =
        Arc::new(Pcm { channels: 2, sample_rate: 44100, samples: [16384i16, -8192].repeat(100).into_boxed_slice() });
    play(&mut mixer, stereo, Placement::Listener, 1.0, 1.0, false);
    let mut out = vec![0.0; 2 * 50];
    mixer.render(&mut out);
    assert!(out.chunks(2).all(|f| close(f[0], 0.5) && close(f[1], -0.25)));
}

#[test]
fn a_world_sound_fades_and_pans() {
    let mut mixer = Mixer::new(48000);
    mixer.apply(MixerCommand::Listener { position: [0.0, 64.0, 0.0], orientation: [0.0, 0.0, 1.0, 0.0, 1.0, 0.0] });
    // 8 blocks east of a listener facing south: half volume, all on the left.
    play(
        &mut mixer,
        pcm(1, 48000, 4800, 16384),
        Placement::World { x: 8.0, y: 64.0, z: 0.0, range: 16.0 },
        1.0,
        1.0,
        false,
    );
    let mut out = vec![0.0; 2 * 64];
    mixer.render(&mut out);
    assert!(out.chunks(2).all(|f| close(f[0], 0.25) && close(f[1], 0.0)), "{:?}", &out[..4]);
    // The listener turns to face north: now it is on the right. The gain slides there over one block.
    mixer.apply(MixerCommand::Listener { position: [0.0, 64.0, 0.0], orientation: [0.0, 0.0, -1.0, 0.0, 1.0, 0.0] });
    mixer.render(&mut out);
    let last = &out[out.len() - 2..];
    assert!(close(last[0], 0.0) && close(last[1], 0.25), "{last:?}");
    assert!(out[0] > 0.0 && out[0] < 0.25, "the turn should slide, not jump: {}", out[0]);
}

#[test]
fn pitch_is_playback_speed() {
    let mut mixer = Mixer::new(48000);
    play(&mut mixer, pcm(1, 48000, 1000, 1000), Placement::Listener, 2.0, 1.0, false);
    play(&mut mixer, pcm(1, 48000, 1000, 1000), Placement::Listener, 1.0, 1.0, false);
    let mut out = vec![0.0; 2 * 500];
    mixer.render(&mut out);
    assert!(!mixer.is_playing(0), "pitch 2 plays 1000 frames in 500");
    assert!(mixer.is_playing(1));
}

#[test]
fn sounds_are_resampled_to_the_device_rate() {
    let mut mixer = Mixer::new(44100);
    play(&mut mixer, pcm(1, 22050, 1000, 1000), Placement::Listener, 1.0, 1.0, false);
    let mut out = vec![0.0; 2 * 1999];
    mixer.render(&mut out);
    assert!(mixer.is_playing(0), "22050 Hz at 44100 Hz lasts twice as many frames");
    let mut out = vec![0.0; 2];
    mixer.render(&mut out);
    assert!(!mixer.is_playing(0));
}

#[test]
fn the_pool_takes_idle_sources_then_the_oldest_quiet_one() {
    let mut pool = SourcePool::default();
    let mut playing = [false; SOURCES];
    for i in 0..SOURCES {
        let s = pool.take(i % 2 == 0, |s| playing[s]).unwrap();
        assert_eq!(s, i, "idle sources go first, in order");
        playing[s] = true;
    }
    // All busy: the oldest quiet one, 1, then 3, then 5.
    assert_eq!(pool.take(false, |s| playing[s]), Some(1));
    assert_eq!(pool.take(false, |s| playing[s]), Some(3));
    assert_eq!(pool.take(true, |s| playing[s]), Some(5));
    // A source that stops is idle again, and goes first.
    playing[20] = false;
    assert_eq!(pool.take(false, |s| playing[s]), Some(20));
}

#[test]
fn loud_sounds_are_never_cut_off() {
    let mut mixer = Mixer::new(48000);
    for _ in 0..SOURCES {
        play(&mut mixer, pcm(1, 48000, 48000, 100), Placement::Listener, 1.0, 1.0, true);
    }
    play(&mut mixer, pcm(1, 48000, 48000, 100), Placement::Listener, 1.0, 0.125, false);
    assert!((0..SOURCES).all(|i| mixer.is_playing(i) && mixer.source_params(i).gain == 1.0));
}

#[test]
fn quiet_sounds_give_way_oldest_first() {
    let mut mixer = Mixer::new(48000);
    for i in 0..SOURCES {
        play(&mut mixer, pcm(1, 48000, 48000, 100), Placement::Listener, 1.0, i as f32 / 100.0, false);
    }
    play(&mut mixer, pcm(1, 48000, 48000, 100), Placement::Listener, 1.0, 0.5, false);
    assert_eq!(mixer.source_params(0).gain, 0.5);
    assert_eq!(mixer.source_params(1).gain, 0.01);
}

/// A stream with its channel and state.
fn stream(mixer: &mut Mixer, id: u64) -> (crossbeam_channel::Sender<Box<[i16]>>, Arc<StreamState>) {
    let (tx, rx) = crossbeam_channel::bounded(4);
    let state = Arc::new(StreamState::default());
    mixer.apply(MixerCommand::OpenStream {
        id,
        chunks: rx,
        channels: 1,
        sample_rate: 48000,
        placement: Placement::Listener,
        gain: 1.0,
        state: state.clone(),
    });
    (tx, state)
}

#[test]
fn a_stream_plays_its_chunks_and_finishes() {
    let mut mixer = Mixer::new(48000);
    let (tx, state) = stream(&mut mixer, 7);
    let mut out = vec![0.0; 2 * 128];
    // Nothing decoded yet: silence, still playing.
    mixer.render(&mut out);
    assert!(out.iter().all(|&v| v == 0.0));
    assert!(!state.is_finished());
    tx.send(vec![16384; 300].into_boxed_slice()).unwrap();
    tx.send(vec![16384; 300].into_boxed_slice()).unwrap();
    drop(tx);
    let mut sounding = 0;
    for _ in 0..8 {
        mixer.render(&mut out);
        sounding += out.chunks(2).filter(|f| close(f[0], 0.5 * FRAC_1_SQRT_2)).count();
    }
    assert_eq!(sounding, 600);
    assert!(state.is_finished());
    assert_eq!(mixer.streams(), 0);
}

#[test]
fn a_stream_waits_out_an_underrun() {
    let mut mixer = Mixer::new(48000);
    let (tx, state) = stream(&mut mixer, 1);
    tx.send(vec![16384; 100].into_boxed_slice()).unwrap();
    let mut out = vec![0.0; 2 * 256];
    mixer.render(&mut out);
    assert_eq!(out.chunks(2).filter(|f| f[0] != 0.0).count(), 100);
    mixer.render(&mut out);
    assert!(out.iter().all(|&v| v == 0.0));
    assert!(!state.is_finished());
    tx.send(vec![16384; 50].into_boxed_slice()).unwrap();
    mixer.render(&mut out);
    assert_eq!(out.chunks(2).filter(|f| f[0] != 0.0).count(), 50);
}

#[test]
fn streams_change_gain_and_close() {
    let mut mixer = Mixer::new(48000);
    let (tx, _state) = stream(&mut mixer, 3);
    tx.send(vec![16384; 1000].into_boxed_slice()).unwrap();
    mixer.apply(MixerCommand::StreamGain { id: 3, gain: 0.5 });
    let mut out = vec![0.0; 2 * 64];
    mixer.render(&mut out);
    // The new gain slides in over the block.
    assert!(close(out[out.len() - 2], 0.25 * FRAC_1_SQRT_2), "{}", out[out.len() - 2]);
    mixer.apply(MixerCommand::CloseStream { id: 3 });
    assert_eq!(mixer.streams(), 0);
    mixer.render(&mut out);
    assert!(out.iter().all(|&v| v == 0.0));
}

#[test]
fn the_output_is_clipped() {
    let mut mixer = Mixer::new(48000);
    for _ in 0..4 {
        play(&mut mixer, pcm(2, 48000, 100, i16::MAX), Placement::Listener, 1.0, 1.0, false);
    }
    let mut out = vec![0.0; 2 * 10];
    mixer.render(&mut out);
    assert!(out.iter().all(|&v| v == 1.0));
}
