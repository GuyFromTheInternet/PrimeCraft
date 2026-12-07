//! The engine's rules beyond the parity trace: silence without files, the folder layout, when music waits, records,
//! settings, and one run through the real sound thread with a tone written here.

use pc_audio::mixer::Placement;
use pc_audio::sound_folder;
use pc_audio::{Command, ListenerPose, SoundEngine, SoundOptions, SoundRandoms, in_hearing_range};
use pc_core::JavaRandom;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pc-audio-engine-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn touch(root: &Path, relpath: &str) {
    let path = root.join(relpath);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"").unwrap();
}

fn randoms(seed: i64) -> SoundRandoms {
    SoundRandoms {
        engine: JavaRandom::new(seed),
        songs: JavaRandom::new(seed + 1),
        sounds: JavaRandom::new(seed + 2),
        streaming: JavaRandom::new(seed + 3),
    }
}

fn pose() -> ListenerPose {
    ListenerPose { xo: 0.0, yo: 64.0, zo: 0.0, x: 10.0, y: 64.0, z: -4.0, y_rot_o: 0.0, y_rot: 90.0 }
}

/// Every game call, many times over.
fn exercise(engine: &mut SoundEngine) {
    for t in 0..30_000 {
        engine.play_music_tick();
        if t % 100 == 0 {
            engine.update(Some(&pose()), 0.5);
            engine.play("step.grass", 1.0, 64.0, 1.0, 1.0, 1.0);
            engine.play("random.explode", 1.0, 64.0, 1.0, 4.0, 1.0);
            engine.play_ui("random.click", 1.0, 1.0);
            engine.play_streaming(Some("13"), 0.0, 64.0, 0.0, 1.0, 1.0);
            engine.play_streaming(None, 0.0, 64.0, 0.0, 0.0, 0.0);
        }
    }
}

#[test]
fn without_sound_files_the_engine_is_silent_and_starts_no_thread() {
    let dir = temp_dir("empty");
    let mut engine = SoundEngine::new();
    assert_eq!(engine.load_folder(&dir), 0);
    assert_eq!(engine.load_folder(&dir.join("not there")), 0);
    engine.init(SoundOptions::default());
    exercise(&mut engine);
    engine.update_options(SoundOptions { sound: 0.5, music: 0.5 });
    exercise(&mut engine);
    assert!(!engine.is_thread_started());
    assert_eq!(engine.frames_mixed(), 0);
    engine.destroy();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_sound_folder_is_found_in_the_assets() {
    if std::env::var_os(sound_folder::ENV).is_some() {
        return; // The variable wins; nothing to test here.
    }
    let root = temp_dir("assets");
    assert_eq!(sound_folder::locate(Some(&root)), None);
    assert_eq!(sound_folder::locate(None), None);
    std::fs::create_dir(root.join("sounds")).unwrap();
    assert_eq!(sound_folder::locate(Some(&root)), Some(root.join("sounds")));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_folder_is_read_as_the_java_resources_folder() {
    let dir = temp_dir("layout");
    for f in [
        "newsound/step/grass1.ogg",
        "newsound/step/grass2.ogg",
        "sound/step/grass3.ogg",
        "Sound/random/click.ogg",
        "streaming/13.ogg",
        "music/calm1.ogg",
        "newmusic/hal1.ogg",
        "other/ignored1.ogg",
        "top.ogg",
        "newsound/noextension",
        "newsound/1.ogg",
    ] {
        touch(&dir, f);
    }
    let (mut engine, commands) = SoundEngine::capturing(randoms(9));
    // Effects (4: the bad names fail), a record and two songs.
    assert_eq!(engine.load_folder(&dir), 7);
    engine.init(SoundOptions::default());

    let mut grass = std::collections::BTreeSet::new();
    for _ in 0..64 {
        engine.play("step.grass", 0.0, 64.0, 0.0, 1.0, 1.0);
        match commands.try_recv().unwrap() {
            Command::Play { sound, .. } => grass.insert(sound.file_name().unwrap().to_str().unwrap().to_owned()),
            other => panic!("{other:?}"),
        };
    }
    assert_eq!(grass.into_iter().collect::<Vec<_>>(), ["grass1.ogg", "grass2.ogg", "grass3.ogg"]);
    engine.play_ui("random.click", 1.0, 1.0);
    assert!(matches!(commands.try_recv(), Ok(Command::Play { placement: Placement::Listener, .. })));
    engine.play("other.ignored", 0.0, 0.0, 0.0, 1.0, 1.0);
    engine.play("top", 0.0, 0.0, 0.0, 1.0, 1.0);
    assert!(commands.try_recv().is_err());

    engine.play_streaming(Some("13"), 4.0, 64.0, 5.0, 1.0, 1.0);
    match commands.try_recv().unwrap() {
        Command::OpenStream { path, placement, gain, .. } => {
            assert!(path.ends_with("streaming/13.ogg"));
            assert_eq!(placement, Placement::World { x: 4.0, y: 64.0, z: 5.0, range: 64.0 });
            assert_eq!(gain, 0.5);
        }
        other => panic!("{other:?}"),
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Ticks until a song starts, and returns its command.
fn tick_to_song(engine: &mut SoundEngine, commands: &crossbeam_channel::Receiver<Command>) -> Command {
    for _ in 0..30_000 {
        engine.play_music_tick();
        for command in commands.try_iter() {
            if let Command::OpenStream { .. } = command {
                return command;
            }
        }
    }
    panic!("no song started");
}

#[test]
fn music_waits_while_a_song_or_a_record_plays() {
    let (mut engine, commands) = SoundEngine::capturing(randoms(3));
    engine.init(SoundOptions { sound: 1.0, music: 0.75 });
    engine.add_music("calm1.ogg", PathBuf::from("music/calm1.ogg")).unwrap();
    engine.add_streaming("cat.ogg", PathBuf::from("streaming/cat.ogg")).unwrap();
    let Command::OpenStream { placement, gain, state, .. } = tick_to_song(&mut engine, &commands) else {
        unreachable!()
    };
    assert_eq!((placement, gain), (Placement::Listener, 0.75));
    let delay = engine.no_music_delay();
    assert!((12000..24000).contains(&delay));
    // While the song plays, the delay does not run down.
    for _ in 0..50_000 {
        engine.play_music_tick();
    }
    assert_eq!(engine.no_music_delay(), delay);
    // It ends: the countdown starts.
    state.finish();
    engine.play_music_tick();
    assert_eq!(engine.no_music_delay(), delay - 1);

    // A record holds the music back too.
    engine.play_streaming(Some("cat"), 0.0, 64.0, 0.0, 1.0, 1.0);
    let record = commands.try_iter().find_map(|c| match c {
        Command::OpenStream { state, .. } => Some(state),
        _ => None,
    });
    for _ in 0..10 {
        engine.play_music_tick();
    }
    assert_eq!(engine.no_music_delay(), delay - 1);
    record.unwrap().finish();
    engine.play_music_tick();
    assert_eq!(engine.no_music_delay(), delay - 2);
}

#[test]
fn a_record_stops_the_music_and_the_record_before() {
    let (mut engine, commands) = SoundEngine::capturing(randoms(4));
    engine.init(SoundOptions::default());
    engine.add_music("calm1.ogg", PathBuf::from("music/calm1.ogg")).unwrap();
    engine.add_streaming("13.ogg", PathBuf::from("streaming/13.ogg")).unwrap();
    let Command::OpenStream { id: music, .. } = tick_to_song(&mut engine, &commands) else { unreachable!() };

    engine.play_streaming(Some("13"), 0.0, 64.0, 0.0, 1.0, 1.0);
    let sent: Vec<Command> = commands.try_iter().collect();
    assert!(matches!(sent[0], Command::CloseStream { id } if id == music), "{sent:?}");
    let Command::OpenStream { id: record, .. } = sent[1] else { panic!("{sent:?}") };
    let (music_now, record_now) = engine.streams();
    assert!(music_now.is_none() && record_now.is_some_and(|r| r.id == record && r.is_playing()));

    // A record with no volume only stops the one playing; so does none.
    engine.play_streaming(Some("13"), 0.0, 64.0, 0.0, 0.0, 1.0);
    let sent: Vec<Command> = commands.try_iter().collect();
    assert!(matches!(sent[..], [Command::CloseStream { id }] if id == record), "{sent:?}");
    engine.play_streaming(None, 0.0, 0.0, 0.0, 0.0, 0.0);
    assert!(commands.try_recv().is_err());
}

#[test]
fn settings_change_what_plays() {
    let (mut engine, commands) = SoundEngine::capturing(randoms(5));
    engine.add("random/click.ogg", PathBuf::from("newsound/random/click.ogg")).unwrap();
    engine.add_music("calm1.ogg", PathBuf::from("music/calm1.ogg")).unwrap();
    // Both off: the engine never opens, and plays nothing.
    engine.init(SoundOptions::OFF);
    engine.play_ui("random.click", 1.0, 1.0);
    for _ in 0..30_000 {
        engine.play_music_tick();
    }
    assert!(commands.try_recv().is_err());
    // Turning them on opens it.
    engine.update_options(SoundOptions::default());
    engine.play_ui("random.click", 0.5, 1.5);
    match commands.try_recv().unwrap() {
        Command::Play { gain, pitch, important, .. } => assert_eq!((gain, pitch, important), (0.125, 1.5, false)),
        other => panic!("{other:?}"),
    }
    let Command::OpenStream { id, .. } = tick_to_song(&mut engine, &commands) else { unreachable!() };
    // A new music volume goes to the song playing; none stops it.
    engine.update_options(SoundOptions { sound: 1.0, music: 0.5 });
    assert!(matches!(commands.try_recv(), Ok(Command::StreamGain { id: i, gain: 0.5 }) if i == id));
    engine.update_options(SoundOptions { sound: 1.0, music: 0.0 });
    assert!(matches!(commands.try_recv(), Ok(Command::CloseStream { id: i }) if i == id));
    // Sound off: effects and the listener stop, without drawing a random number.
    engine.update_options(SoundOptions { sound: 0.0, music: 0.0 });
    engine.play("random.click", 0.0, 0.0, 0.0, 1.0, 1.0);
    engine.update(Some(&pose()), 1.0);
    assert!(commands.try_recv().is_err());
}

#[test]
fn effects_get_their_range_and_importance_from_volume() {
    let (mut engine, commands) = SoundEngine::capturing(randoms(6));
    engine.init(SoundOptions { sound: 0.5, music: 1.0 });
    engine.add("random/explode.ogg", PathBuf::from("newsound/random/explode.ogg")).unwrap();
    let mut sent = |volume: f32| {
        engine.play("random.explode", 1.0, 2.0, 3.0, volume, 0.75);
        commands.try_recv().ok()
    };
    match sent(4.0).unwrap() {
        Command::Play { important, placement, gain, pitch, .. } => {
            assert!(important);
            assert_eq!(placement, Placement::World { x: 1.0, y: 2.0, z: 3.0, range: 64.0 });
            assert_eq!((gain, pitch), (0.5, 0.75));
        }
        other => panic!("{other:?}"),
    }
    match sent(0.5).unwrap() {
        Command::Play { important, placement, gain, .. } => {
            assert!(!important);
            assert_eq!(placement, Placement::World { x: 1.0, y: 2.0, z: 3.0, range: 16.0 });
            assert_eq!(gain, 0.25);
        }
        other => panic!("{other:?}"),
    }
    assert!(sent(0.0).is_none());
    assert!(sent(-1.0).is_none());
    assert!(sent(f32::NAN).is_none());
}

#[test]
fn the_listener_follows_the_player_between_ticks() {
    let (mut engine, commands) = SoundEngine::capturing(randoms(7));
    engine.init(SoundOptions::default());
    engine.update(None, 0.5);
    assert!(commands.try_recv().is_err());
    engine.update(Some(&pose()), 0.5);
    match commands.try_recv().unwrap() {
        Command::Listener { position, orientation } => {
            assert_eq!(position, [5.0, 64.0, -2.0]);
            // Yaw 45 degrees, halfway from 0 (south) to 90 (west): facing south-west.
            let at = [orientation[0], orientation[1], orientation[2]];
            assert!((at[0] + std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3, "{at:?}");
            assert!((at[2] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3, "{at:?}");
            assert_eq!(&orientation[3..], &[0.0, 1.0, 0.0]);
        }
        other => panic!("{other:?}"),
    }
    // The same pose again is not sent again.
    engine.update(Some(&pose()), 0.5);
    assert!(commands.try_recv().is_err());
}

#[test]
fn destroyed_engines_are_silent() {
    let (mut engine, commands) = SoundEngine::capturing(randoms(8));
    engine.init(SoundOptions::default());
    engine.add("random/click.ogg", PathBuf::from("newsound/random/click.ogg")).unwrap();
    engine.destroy();
    engine.play_ui("random.click", 1.0, 1.0);
    engine.update_options(SoundOptions::default());
    engine.play_ui("random.click", 1.0, 1.0);
    assert!(commands.try_recv().is_err());
}

#[test]
fn hearing_range_as_level_renderer_tests_it() {
    assert!(in_hearing_range(255.9, 1.0));
    assert!(!in_hearing_range(256.0, 1.0));
    assert!(in_hearing_range(255.9, 0.25));
    assert!(in_hearing_range(1023.9, 2.0));
    assert!(!in_hearing_range(1024.0, 2.0));
}

/// A short sine, quiet, as a 16-bit mono WAVE file.
fn write_tone(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 22050,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..4410 {
        let t = i as f32 / 22050.0;
        w.write_sample(((t * 440.0 * std::f32::consts::TAU).sin() * 1000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

#[test]
fn a_tone_plays_through_the_sound_thread() {
    let dir = temp_dir("device");
    write_tone(&dir.join("newsound/test/beep1.wav"));
    let mut engine = SoundEngine::with_randoms(randoms(10));
    assert_eq!(engine.load_folder(&dir), 1);
    // Far too quiet to hear: this checks the thread and the device, not anyone's ears.
    engine.init(SoundOptions { sound: 1e-4, music: 0.0 });
    assert!(!engine.is_thread_started());
    engine.update(Some(&pose()), 1.0);
    assert!(!engine.is_thread_started(), "the listener alone does not start the thread");
    engine.play_ui("test.beep", 1.0, 1.0);
    engine.play("test.beep", 10.0, 64.0, -4.0, 1.0, 1.2);
    assert!(engine.is_thread_started());
    // On a machine with a sound device the mixer runs; without one, the engine goes quiet instead of failing.
    let deadline = Instant::now() + Duration::from_secs(3);
    while engine.frames_mixed() == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    eprintln!("frames mixed: {}", engine.frames_mixed());
    let started = Instant::now();
    engine.destroy();
    assert!(started.elapsed() < Duration::from_millis(1500));
    let _ = std::fs::remove_dir_all(dir);
}
