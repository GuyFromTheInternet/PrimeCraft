//! The sounds in `assets/sounds`: the layout the game reads, the names it plays, and that every file decodes. The
//! records' `.mus` files decode only if they are unscrambled with the right key, so this also checks that.

use pc_audio::audio_files;
use pc_audio::audio_stream::StreamDecoder;
use pc_audio::sound_folder::{self, Category};
use pc_audio::{Command, SoundEngine, SoundOptions, SoundRandoms};
use pc_core::JavaRandom;
use std::path::{Path, PathBuf};

fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/sounds")
}

fn files(category: Category) -> Vec<(String, PathBuf)> {
    sound_folder::list(&shipped())
        .into_iter()
        .filter(|(name, _)| sound_folder::category(name).is_some_and(|(c, _)| c == category))
        .collect()
}

#[test]
fn the_folder_holds_what_the_java_game_played() {
    let all = sound_folder::list(&shipped());
    assert_eq!(all.len(), 326);
    assert!(all.iter().all(|(name, _)| sound_folder::category(name).is_some()), "only the five folders");
    assert_eq!(files(Category::Sound).len(), 16 + 283);
    assert_eq!(files(Category::Streaming).len(), 15);
    assert_eq!(files(Category::Music).len(), 3 + 9);

    let mut engine = SoundEngine::new();
    assert_eq!(engine.load_folder(&shipped()), 326);
}

#[test]
fn the_games_names_play() {
    let randoms = SoundRandoms {
        engine: JavaRandom::new(1),
        sounds: JavaRandom::new(2),
        streaming: JavaRandom::new(3),
        songs: JavaRandom::new(4),
    };
    let (mut engine, commands) = SoundEngine::capturing(randoms);
    engine.load_folder(&shipped());
    engine.init(SoundOptions::default());
    // A few of each kind the game asks for: steps, blocks, mobs, the interface, weather, liquids, portals.
    for name in [
        "step.grass",
        "step.stone",
        "step.wood",
        "step.gravel",
        "step.sand",
        "step.cloth",
        "random.click",
        "random.pop",
        "random.explode",
        "random.bow",
        "random.door_open",
        "random.hurt",
        "random.fizz",
        "random.splash",
        "random.glass",
        "mob.pig",
        "mob.cow",
        "mob.zombie",
        "mob.skeleton",
        "mob.creeper",
        "mob.spider",
        "mob.ghast.moan",
        "mob.slime",
        "mob.chicken",
        "mob.sheep",
        "mob.wolf.bark",
        "ambient.weather.rain",
        "ambient.weather.thunder",
        "ambient.cave.cave",
        "liquid.water",
        "liquid.lava",
        "fire.fire",
        "portal.portal",
        "portal.trigger",
        "portal.travel",
        "damage.hurtflesh",
        "note.harp",
        "note.bd",
        "tile.piston.out",
    ] {
        engine.play_ui(name, 1.0, 1.0);
        assert!(matches!(commands.try_recv(), Ok(Command::Play { .. })), "no sound named {name}");
    }
    // Every record the jukebox plays.
    for record in ["13", "cat", "blocks", "chirp", "far", "mall", "mellohi", "stal", "strad", "ward", "11", "wait"] {
        engine.play_streaming(Some(record), 0.0, 64.0, 0.0, 1.0, 1.0);
        let opened = commands.try_iter().any(|c| matches!(c, Command::OpenStream { .. }));
        assert!(opened, "no record named {record}");
    }
    engine.play_streaming(None, 0.0, 0.0, 0.0, 0.0, 0.0);
    // And the music starts once its delay has run out.
    let mut started = false;
    for _ in 0..12_001 {
        engine.play_music_tick();
        if commands.try_iter().any(|c| matches!(c, Command::OpenStream { .. })) {
            started = true;
            break;
        }
    }
    assert!(started, "no music");
}

#[test]
fn every_effect_decodes() {
    for (name, path) in files(Category::Sound) {
        let pcm = audio_files::load(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(pcm.frames() > 0, "{name} is empty");
    }
}

#[test]
fn every_record_and_song_streams() {
    for (name, path) in files(Category::Streaming).into_iter().chain(files(Category::Music)) {
        let mut stream = StreamDecoder::open(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(stream.sample_rate() > 0, "{name}");
        let chunk = stream.next_chunk().unwrap_or_else(|| panic!("{name} gives no sound"));
        assert!(chunk.iter().any(|&s| s != 0) || stream.next_chunk().is_some(), "{name}");
    }
}

/// A scrambled record decodes from its first chunk to its last: the unscrambling key holds through the whole file.
#[test]
fn a_record_streams_to_its_end() {
    let path = shipped().join("streaming/13.mus");
    let mut stream = StreamDecoder::open(&path).unwrap();
    let channels = stream.channels() as usize;
    let rate = stream.sample_rate() as f64;
    let mut frames = 0usize;
    while let Some(chunk) = stream.next_chunk() {
        frames += chunk.len() / channels;
    }
    let seconds = frames as f64 / rate;
    // C418's "13" runs a little under three minutes.
    assert!((170.0..185.0).contains(&seconds), "13 runs {seconds} s");
}

/// A record and a song stream through the real sound thread and device, far too quietly to hear: the thread decodes
/// them chunk by chunk and the mixer plays them, and neither has finished a few seconds in. Without a sound device
/// the engine goes quiet instead, and there is nothing to check.
#[test]
fn a_record_and_a_song_play_through_the_sound_thread() {
    let mut engine = SoundEngine::with_randoms(SoundRandoms {
        engine: JavaRandom::new(5),
        sounds: JavaRandom::new(6),
        streaming: JavaRandom::new(7),
        songs: JavaRandom::new(8),
    });
    engine.load_folder(&shipped());
    engine.init(SoundOptions { sound: 1e-4, music: 1e-4 });
    engine.play_streaming(Some("cat"), 0.0, 64.0, 0.0, 1.0, 1.0);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while engine.frames_mixed() == 0 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    if engine.frames_mixed() == 0 {
        eprintln!("no sound device: nothing mixed");
        return;
    }
    std::thread::sleep(std::time::Duration::from_secs(2));
    let mixed = engine.frames_mixed();
    assert!(engine.streams().1.is_some_and(|r| r.is_playing()), "the record stopped early");
    // The record stops; then the music starts once its delay runs out.
    engine.play_streaming(None, 0.0, 0.0, 0.0, 0.0, 0.0);
    for _ in 0..=12_000 {
        if engine.streams().0.is_some() {
            break;
        }
        engine.play_music_tick();
    }
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert!(engine.streams().0.is_some_and(|m| m.is_playing()), "the song stopped early");
    assert!(engine.frames_mixed() > mixed);
    eprintln!("frames mixed: {}", engine.frames_mixed());
    engine.destroy();
}
