//! `options.txt` and the options screens' texts against the Java game: files Java wrote (its defaults, odd values,
//! extreme floats, the Java game's own old file with LWJGL 2 key codes) read and written back byte for byte;
//! hand-edited files with every kind of bad line read as Java read them (the values, the language, the lines
//! skipped); `set` and `toggle` on every option from the defaults, with the file and every button's text in English
//! and Russian after each; the key bindings' names; and `Float.parseFloat` on edge cases.
//!
//! Regenerate the data with (see tools/java-ref/OptionsRef.java):
//!
//! ```sh
//! JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
//! L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl
//! CP="D:/Downoloads/MinecraftMod/minecraft/bin;D:/Downoloads/MinecraftMod/minecraft/jars/deobfuscated.jar;$L/lwjgl/3.4.3/lwjgl-3.4.3.jar;$L/lwjgl-glfw/3.4.3/lwjgl-glfw-3.4.3.jar"
//! "$JAVA" -Duser.language=en -Duser.country=US -cp "$CP" tools/java-ref/OptionsRef.java target/optionsref | gzip -9n > crates/client/tests/data/options.txt.gz.new
//! ```
//!
//! then rename the `.new` file over the old one. The data was made on Windows: Java ended each line with "\r\n".

use pc_client::options::{GameOption, Options};
use pc_world::locale::Language;
use std::io::Read;

const NL: &str = "\r\n";

fn data() -> String {
    let file = std::fs::File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/options.txt.gz")).unwrap();
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).unwrap();
    text
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => panic!("a lone backslash in {s:?}"),
        }
    }
    out
}

fn option_named(name: &str) -> GameOption {
    let names = [
        "MUSIC",
        "SOUND",
        "INVERT_MOUSE",
        "SENSITIVITY",
        "RENDER_DISTANCE",
        "VIEW_BOBBING",
        "ANAGLYPH",
        "FRAMERATE_LIMIT",
        "DIFFICULTY",
        "GRAPHICS",
        "AMBIENT_OCCLUSION",
        "GUI_SCALE",
        "GAMMA",
        "BLOOM",
        "ANISOTROPY",
        "LIGHT_POLLUTION",
        "VSYNC",
        "CHUNK_FADE",
    ];
    GameOption::ALL[names.iter().position(|n| *n == name).unwrap_or_else(|| panic!("no option {name}"))]
}

fn messages(o: &Options, language: &Language) -> String {
    GameOption::ALL.iter().map(|&item| o.get_message(item, language)).collect::<Vec<_>>().join("\n")
}

/// A scratch game folder for one case.
fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pc_options_parity_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn options_match_java() {
    let text = data();
    let (mut english, mut russian) = (Language::new(), Language::new());
    russian.set_language("ru_RU");
    let mut steps = Options::new();
    let (mut loads, mut step_count, mut keys, mut floats) = (0, 0, 0, 0);
    for line in text.lines() {
        let f: Vec<String> = line.split('\t').map(unescape).collect();
        match f[0].as_str() {
            "load" => {
                let (name, input, written, language_after, skipped) = (&f[1], &f[2], &f[3], &f[4], &f[5]);
                // Through the file, as the game reads it.
                let dir = folder(name);
                std::fs::write(dir.join("options.txt"), input).unwrap();
                let mut language = Language::new();
                let options = Options::open(Some(&dir), &mut language);
                assert_eq!(options.to_text(NL), *written, "{name}: the file written back");
                assert_eq!(language.get_language(), language_after, "{name}: the language");
                assert_eq!(options.language, *language_after, "{name}: options.language");
                // And line by line, for the lines Java skipped.
                let mut again = Options::new();
                assert_eq!(again.load_text(input).join("\n"), *skipped, "{name}: the lines skipped");
                // The files Java wrote from in-range values read and write back unchanged, in both games.
                if name == "defaults" || name == "odd" {
                    assert_eq!(options.to_text(NL), *input, "{name}: Java's file written back");
                }
                // Saving writes the file with the machine's line separator, as Java's println did.
                options.save();
                let saved = std::fs::read_to_string(dir.join("options.txt")).unwrap();
                assert_eq!(saved.replace(pc_client::options::options::LINE_SEPARATOR, NL), *written, "{name}: saved");
                let _ = std::fs::remove_dir_all(&dir);
                loads += 1;
            }
            "step" => {
                let (op, option, value) = (&f[1], &f[2], &f[3]);
                match op.as_str() {
                    "set" => steps.set(option_named(option), f32::from_bits(value.parse::<i32>().unwrap() as u32)),
                    "toggle" => steps.toggle(option_named(option), value.parse().unwrap()),
                    _ => {}
                }
                let at = format!("{op} {option} {value}");
                assert_eq!(steps.to_text(NL), f[4], "after {at}: the file");
                assert_eq!(messages(&steps, &english), f[5], "after {at}: the English texts");
                assert_eq!(messages(&steps, &russian), f[6], "after {at}: the Russian texts");
                step_count += 1;
            }
            "key" => {
                let i: usize = f[1].parse().unwrap();
                steps.key_mappings[i].key = f[2].parse().unwrap();
                assert_eq!(steps.get_key_description(i, &english), f[3], "key {i}");
                assert_eq!(steps.get_key_message(i, &english), f[4], "key {i}");
                assert_eq!(steps.get_key_description(i, &russian), f[5], "key {i}");
                assert_eq!(steps.get_key_message(i, &russian), f[6], "key {i}");
                keys += 1;
            }
            "float" => {
                let ours =
                    pc_core::java::parse_float(&f[1]).map_or("!".to_string(), |v| (v.to_bits() as i32).to_string());
                assert_eq!(ours, f[2], "Float.parseFloat({:?})", f[1]);
                floats += 1;
            }
            other => panic!("unknown line {other}"),
        }
    }
    english.set_language("en_US");
    assert_eq!((loads, step_count, keys, floats), (8, 125, 11, 47));
}
