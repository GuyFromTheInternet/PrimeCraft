//! pc-audio against the Java PrimeCraft's sound code. `tests/data/sound_ref.txt` comes from
//! `tools/java-ref/SoundRef.java`, which runs the game's own SoundRepository, SoundEngine and AudioFiles with OpenAL
//! stubbed out; the commands to regenerate it are at the top of that file. Floats are compared bit for bit.

use pc_audio::audio_files::{self, url_file_name};
use pc_audio::mixer::{Placement, SOURCES, SourcePool};
use pc_audio::sound_folder::{self, compare_names};
use pc_audio::sound_repository::{BadSoundName, is_java_digit, sound_name};
use pc_audio::{Command, ListenerPose, SoundEngine, SoundOptions, SoundRandoms, SoundRepository};
use pc_core::JavaRandom;
use pc_core::java::string_hash;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn reference() -> Vec<Vec<&'static str>> {
    include_str!("data/sound_ref.txt").lines().filter(|l| !l.is_empty()).map(|l| l.split(' ').collect()).collect()
}

fn lines(key: &str) -> Vec<Vec<&'static str>> {
    let found: Vec<_> = reference().into_iter().filter(|w| w[0] == key).map(|w| w[1..].to_vec()).collect();
    assert!(!found.is_empty(), "no `{key}` lines in sound_ref.txt");
    found
}

fn unhex_bytes(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn unhex(s: &str) -> String {
    String::from_utf8(unhex_bytes(s)).unwrap()
}

fn f(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s, 16).unwrap())
}

fn d(s: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(s, 16).unwrap())
}

fn fx(v: f32) -> String {
    format!("{:x}", v.to_bits())
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pc-audio-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The name the game gives a file: its path below the category folder.
fn name_of(relpath: &str) -> &str {
    &relpath[relpath.find('/').unwrap() + 1..]
}

#[test]
fn digits_are_javas() {
    let ranges: Vec<(u32, u32)> = lines("digit")
        .iter()
        .map(|w| (u32::from_str_radix(w[0], 16).unwrap(), u32::from_str_radix(w[1], 16).unwrap()))
        .collect();
    for c in 0..=0xFFFFu32 {
        let want = ranges.iter().any(|&(a, b)| c >= a && c <= b);
        assert_eq!(is_java_digit(c as u16), want, "U+{c:04X}");
    }
}

#[test]
fn files_are_listed_in_the_order_java_lists_them() {
    let java: Vec<String> = lines("listorder")[0].iter().map(|h| unhex(h)).collect();
    let mut sorted = java.clone();
    sorted.reverse();
    sorted.sort_by(|a, b| compare_names(a, b));
    assert_eq!(sorted, java);

    // The same names as files and folders on disk: list() walks them in that order. The folders are empty, so only
    // files come back.
    let dir = temp_dir("order");
    let folders = ["newsound", "sound", "Music", "streaming", "newmusic", "zz"];
    for name in &java {
        if folders.contains(&name.as_str()) {
            std::fs::create_dir(dir.join(name)).unwrap();
        } else {
            std::fs::write(dir.join(name), b"").unwrap();
        }
    }
    let listed: Vec<String> = sound_folder::list(&dir).into_iter().map(|(name, _)| name).collect();
    let files: Vec<String> = java.iter().filter(|n| !folders.contains(&n.as_str())).cloned().collect();
    assert_eq!(listed, files);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn url_file_names_and_their_hashes() {
    for w in lines("uri") {
        let name = unhex(w[0]);
        let segment = url_file_name(&name);
        assert_eq!(segment, unhex(w[1]), "{name:?}");
        assert_eq!(string_hash(&segment), w[2].parse::<i32>().unwrap(), "{name:?}");
    }
}

#[test]
fn mus_files_unscramble_as_java_reads_them() {
    let dir = temp_dir("mus");
    let cases = lines("mus");
    let mut plain_keys = Vec::new();
    for w in &cases {
        let name = unhex(w[0]);
        let path = dir.join(&name);
        let (input, java) = (unhex_bytes(w[1]), unhex_bytes(w[2]));
        std::fs::write(&path, &input).unwrap();
        let ours = audio_files::read(&path).unwrap();
        let encoded = url_file_name(&name);
        if encoded == name || !name.to_lowercase().ends_with(".mus") {
            assert_eq!(ours, java, "{name:?}");
            continue;
        }
        // Java keyed the file by its name as its URL spelled it; the port keys it by the plain name, as Mojang
        // scrambled it (`audio_files::read`). That key is the only difference.
        let unscrambled = |key: &str| {
            let mut bytes = input.clone();
            audio_files::unscramble(&mut bytes, string_hash(key));
            bytes
        };
        assert_eq!(java, unscrambled(&encoded), "Java keyed {name:?} by {encoded:?}");
        assert_eq!(ours, unscrambled(&name), "{name:?}");
        plain_keys.push(name);
    }
    assert_eq!(cases.len(), 7);
    assert_eq!(plain_keys, ["where are we now.mus", "a#b.mus"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn sound_names_from_file_names() {
    let cases = lines("name");
    for w in &cases {
        let trim = w[0] == "1";
        let input = unhex(w[1]);
        let got = sound_name(&input, trim);
        match w[2] {
            "!StringIndexOutOfBoundsException" => {
                assert!(
                    matches!(got, Err(BadSoundName::NoExtension | BadSoundName::OnlyDigits)),
                    "{input:?} trim {trim}: Java threw, Rust gave {got:?}"
                )
            }
            key => assert_eq!(got, Ok(unhex(key)), "{input:?} trim {trim}"),
        }
    }
    assert_eq!(cases.len(), 60);
}

#[test]
fn variant_choice_matches_java() {
    let files: Vec<&str> = lines("add").iter().map(|w| w[0]).collect();
    let mut repo: Option<SoundRepository> = None;
    let mut calls = 0;
    for w in reference() {
        match w[0] {
            "seed" => {
                let mut r = SoundRepository::new(JavaRandom::new(w[1].parse().unwrap()));
                for file in &files {
                    r.add(name_of(file), PathBuf::from(file)).unwrap();
                }
                repo = Some(r);
            }
            "get" => {
                let got = repo.as_mut().unwrap().get(w[1]).map(|s| s.path.to_str().unwrap().to_owned());
                assert_eq!(got.as_deref().unwrap_or("null"), w[2], "call {calls}: get {}", w[1]);
                calls += 1;
            }
            "any" => {
                let got = repo.as_mut().unwrap().any().map(|s| s.path.to_str().unwrap().to_owned());
                assert_eq!(got.as_deref().unwrap_or("null"), w[1], "call {calls}: any");
                calls += 1;
            }
            _ => {}
        }
    }
    assert_eq!(calls, 6 * 240);
}

/// The engine's randoms as SoundRef seeds them.
fn randoms(seed: i64) -> SoundRandoms {
    SoundRandoms {
        engine: JavaRandom::new(seed),
        songs: JavaRandom::new(seed + 1),
        sounds: JavaRandom::new(seed + 2),
        streaming: JavaRandom::new(seed + 3),
    }
}

#[test]
fn music_starts_when_java_starts_it() {
    let songs: Vec<&str> = lines("song").iter().map(|w| w[0]).collect();
    let all = reference();
    let runs: Vec<usize> = all.iter().enumerate().filter(|(_, w)| w[0] == "music").map(|(i, _)| i).collect();
    let mut picks = 0;
    for &start in &runs {
        let seed: i64 = all[start][1].parse().unwrap();
        let (mut engine, commands) = SoundEngine::capturing(randoms(seed));
        engine.init(SoundOptions { sound: 1.0, music: 1.0 });
        assert_eq!(engine.no_music_delay(), all[start][2].parse::<i32>().unwrap(), "seed {seed}");
        // Java's events for this run, by tick.
        let mut adds = HashMap::new();
        let mut options = HashMap::new();
        let mut java_picks = HashMap::new();
        let mut delays = HashMap::new();
        let mut end = None;
        for w in &all[start + 1..] {
            match w[0] {
                "addsongs" => {
                    adds.insert(w[1].parse::<i32>().unwrap(), ());
                }
                "options" => {
                    options.insert(w[1].parse::<i32>().unwrap(), (f(w[2]), f(w[3])));
                }
                "pick" => {
                    java_picks.insert(w[1].parse::<i32>().unwrap(), (w[2], w[3].parse::<i32>().unwrap()));
                }
                "delay" => {
                    delays.insert(w[1].parse::<i32>().unwrap(), w[2].parse::<i32>().unwrap());
                }
                "musicend" => {
                    end = Some((w[1].parse::<i32>().unwrap(), w[2].parse::<i32>().unwrap()));
                    break;
                }
                _ => {}
            }
        }
        let (ticks, final_delay) = end.unwrap();
        for t in 0..ticks {
            if adds.contains_key(&t) {
                for song in &songs {
                    engine.add_music(name_of(song), PathBuf::from(song)).unwrap();
                }
            }
            if let Some(&(sound, music)) = options.get(&t) {
                engine.update_options(SoundOptions { sound, music });
            }
            let before = engine.no_music_delay();
            engine.play_music_tick();
            let mut opened = None;
            for command in commands.try_iter() {
                if let Command::OpenStream { path, state, .. } = command {
                    opened = Some(path.to_str().unwrap().to_owned());
                    // The song is missing, as in the Java run: it ends at once.
                    state.finish();
                }
            }
            let after = engine.no_music_delay();
            let picked = opened.is_some() || after > before;
            match java_picks.get(&t) {
                Some(&(file, delay)) => {
                    assert!(picked, "seed {seed} tick {t}: Java started {file}, Rust started nothing");
                    match &opened {
                        Some(path) => assert_eq!(path, file, "seed {seed} tick {t}"),
                        // Not Ogg Vorbis: refused before anything was sent, as Java refused it.
                        None => assert!(!audio_files::is_vorbis(Path::new(file)), "seed {seed} tick {t}: {file}"),
                    }
                    assert_eq!(after, delay, "seed {seed} tick {t}");
                    picks += 1;
                }
                None => assert!(!picked, "seed {seed} tick {t}: Rust started {opened:?}, Java nothing"),
            }
            if let Some(&delay) = delays.get(&t) {
                assert_eq!(after, delay, "seed {seed} tick {t}");
            }
        }
        assert_eq!(engine.no_music_delay(), final_delay, "seed {seed}");
    }
    assert_eq!(runs.len(), 4);
    assert_eq!(picks, 25);
}

/// What the Java game's calls to OpenAL were for a command, given the source it got; as the stub printed them.
fn al_calls(source: i32, buffer: i32, placement: Placement, pitch: f32, gain: f32) -> Vec<String> {
    let mut out = vec![format!("al stop {source}"), format!("al sourcei {source} buffer {buffer}")];
    match placement {
        Placement::World { x, y, z, range } => {
            out.push(format!("al sourcei {source} relative 0"));
            out.push(format!("al source3f {source} position {} {} {}", fx(x), fx(y), fx(z)));
            out.push(format!("al sourcef {source} reference {}", fx(0.0)));
            out.push(format!("al sourcef {source} max {}", fx(range)));
            out.push(format!("al sourcef {source} rolloff {}", fx(1.0)));
        }
        Placement::Listener => {
            out.push(format!("al sourcei {source} relative 1"));
            out.push(format!("al source3f {source} position 0 0 0"));
            out.push(format!("al sourcef {source} rolloff {}", fx(0.0)));
        }
    }
    out.push(format!("al sourcef {source} pitch {}", fx(pitch)));
    out.push(format!("al sourcef {source} gain {}", fx(gain)));
    out.push(format!("al play {source}"));
    out
}

fn listener_calls(position: [f32; 3], orientation: [f32; 6]) -> Vec<String> {
    let o: Vec<String> = orientation.iter().map(|&v| fx(v)).collect();
    vec![
        format!("al listener3f position {} {} {}", fx(position[0]), fx(position[1]), fx(position[2])),
        format!("al listenerfv orientation {}", o.join(" ")),
    ]
}

#[test]
fn openal_calls_match_java() {
    let all = reference();
    let files: Vec<&str> = lines("add").iter().map(|w| w[0]).collect();
    let records: Vec<String> = lines("record").iter().map(|w| unhex(w[0])).collect();
    let header = &lines("trace")[0];
    let seed: i64 = header[0].parse().unwrap();
    let first_source: i32 = header[1].parse().unwrap();

    let (mut engine, commands) = SoundEngine::capturing(randoms(seed));
    engine.init(SoundOptions { sound: 1.0, music: 1.0 });
    let mut buffers: HashMap<String, i32> = HashMap::new();
    for (i, file) in files.iter().enumerate() {
        engine.add(name_of(file), PathBuf::from(file)).unwrap();
        if !file.ends_with("broken.ogg") {
            buffers.insert(file.to_string(), 1000 + i as i32);
        }
    }
    for record in &records {
        engine.add_streaming(name_of(record), PathBuf::from(record)).unwrap();
    }

    // The Java run, op by op: the op, then the lines it printed.
    let start = all.iter().position(|w| w[0] == "trace").unwrap();
    let mut ops: Vec<(Vec<&str>, Vec<String>)> = Vec::new();
    for w in &all[start + 1..] {
        match w[0] {
            "op" => ops.push((w[1..].to_vec(), Vec::new())),
            "al" | "opened" => ops.last_mut().unwrap().1.push(w.join(" ")),
            "traceend" => break,
            _ => {}
        }
    }

    let mut pool = SourcePool::default();
    let mut playing = [false; SOURCES];
    let mut broken_reported = false;
    let mut last_listener = None;
    let mut plays = 0;
    for (n, (op, java)) in ops.iter().enumerate() {
        match op[0] {
            "play" => engine.play(op[1], f(op[2]), f(op[3]), f(op[4]), f(op[5]), f(op[6])),
            "ui" => engine.play_ui(op[1], f(op[2]), f(op[3])),
            "stop" => playing[op[1].parse::<usize>().unwrap()] = false,
            "listener" => {
                let pose = ListenerPose {
                    xo: d(op[1]),
                    yo: d(op[2]),
                    zo: d(op[3]),
                    x: d(op[4]),
                    y: d(op[5]),
                    z: d(op[6]),
                    y_rot_o: f(op[7]),
                    y_rot: f(op[8]),
                };
                engine.update(Some(&pose), f(op[9]));
            }
            "options" => engine.update_options(SoundOptions { sound: f(op[1]), music: f(op[2]) }),
            "stream" => {
                let name = (op[1] != "null").then(|| unhex(op[1]));
                engine.play_streaming(name.as_deref(), f(op[2]), f(op[3]), f(op[4]), f(op[5]), 1.0);
            }
            other => panic!("unknown op {other}"),
        }
        let mut rust: Vec<String> = Vec::new();
        for command in commands.try_iter() {
            match command {
                Command::Listener { position, orientation } => {
                    last_listener = Some((position, orientation));
                    rust.extend(listener_calls(position, orientation));
                }
                Command::Play { sound, important, placement, pitch, gain } => {
                    let path = sound.to_str().unwrap();
                    let Some(&buffer) = buffers.get(path) else {
                        // Unreadable: Java printed so the first time and remembered buffer 0 after.
                        if !broken_reported {
                            rust.push(format!("opened {}", hex(path)));
                            broken_reported = true;
                        }
                        continue;
                    };
                    let Some(slot) = pool.take(important, |i| playing[i]) else { continue };
                    playing[slot] = true;
                    plays += 1;
                    rust.extend(al_calls(first_source + slot as i32, buffer, placement, pitch, gain));
                }
                Command::OpenStream { path, state, .. } => {
                    rust.push(format!("opened {}", hex(path.to_str().unwrap())));
                    // Missing, as in the Java run.
                    state.finish();
                }
                Command::StreamGain { .. } | Command::CloseStream { .. } => {}
            }
        }
        // An unchanged listener is not sent again; Java set it again to the same values.
        if op[0] == "listener" && rust.is_empty() && !java.is_empty() {
            let (position, orientation) = last_listener.unwrap();
            rust = listener_calls(position, orientation);
        }
        assert_eq!(&rust, java, "op {n}: {}", op.join(" "));
    }
    assert_eq!(ops.len(), 961);
    let java_plays = ops.iter().flat_map(|(_, java)| java).filter(|l| l.starts_with("al play ")).count();
    assert_eq!(plays, java_plays);
    assert!(plays > 200, "only {plays} sounds played");
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn engine_files_are_shared_paths() {
    // Commands carry the repository's own path, not a copy.
    let (mut engine, commands) = SoundEngine::capturing(randoms(5));
    engine.init(SoundOptions::default());
    let path: Arc<Path> = Arc::from(Path::new("newsound/random/click.ogg"));
    engine.add("random/click.ogg", path.clone()).unwrap();
    engine.play_ui("random.click", 1.0, 1.0);
    match commands.try_recv().unwrap() {
        Command::Play { sound, .. } => assert!(Arc::ptr_eq(&sound, &path)),
        other => panic!("{other:?}"),
    }
}
