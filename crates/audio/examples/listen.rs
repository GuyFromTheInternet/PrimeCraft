//! Plays the game's sounds through the sound engine, outside the game, to listen to them:
//!
//! ```text
//! cargo run -p pc-audio --example listen -- record 13 [SECONDS]    a record, streamed as the jukebox plays it
//! cargo run -p pc-audio --example listen -- music [SECONDS]        a random song, streamed as the game's music
//! cargo run -p pc-audio --example listen -- sound step.grass [N]   an effect, N times a second apart
//! ```
//!
//! The sounds are those of `assets/sounds/`, or of `$PRIMECRAFT_SOUNDS`. Each run prints how many frames the device
//! mixed and whether the stream was still playing at the end.

use pc_audio::{ListenerPose, SoundEngine, SoundOptions, sound_folder};
use std::path::Path;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let kind = args.first().map(String::as_str).unwrap_or("record");
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let Some(dir) = sound_folder::locate(Some(&assets)) else {
        eprintln!("no sound folder");
        std::process::exit(1);
    };
    let mut engine = SoundEngine::new();
    println!("{} sound files in {}", engine.load_folder(&dir), dir.display());
    engine.init(SoundOptions::default());
    // The listener at a jukebox's height, facing south; the record plays at the listener's feet.
    let listener = ListenerPose { yo: 64.0, y: 64.0, ..Default::default() };
    engine.update(Some(&listener), 1.0);
    let number = |i: usize, default: f32| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(default);
    let seconds = match kind {
        "record" => {
            let name = args.get(1).map(String::as_str).unwrap_or("13");
            engine.play_streaming(Some(name), 0.0, 64.0, 0.0, 1.0, 1.0);
            number(2, 10.0)
        }
        "music" => {
            // The music waits up to 12000 ticks at start; run them out.
            for _ in 0..=12_000 {
                if engine.streams().0.is_some() {
                    break;
                }
                engine.play_music_tick();
            }
            number(1, 10.0)
        }
        "sound" => {
            let name = args.get(1).map(String::as_str).unwrap_or("step.grass");
            let times = number(2, 5.0) as usize;
            for _ in 0..times {
                engine.play_ui(name, 1.0, 1.0);
                std::thread::sleep(Duration::from_secs(1));
            }
            0.5
        }
        other => {
            eprintln!("unknown kind {other}: record, music or sound");
            std::process::exit(2);
        }
    };
    let started = Instant::now();
    while started.elapsed().as_secs_f32() < seconds {
        std::thread::sleep(Duration::from_millis(250));
    }
    let (music, record) = engine.streams();
    let playing = |s: Option<&pc_audio::audio_stream::StreamHandle>| s.map(|s| s.is_playing());
    println!(
        "{} frames mixed; music playing: {:?}; record playing: {:?}",
        engine.frames_mixed(),
        playing(music),
        playing(record)
    );
    engine.destroy();
}
