//! The languages against the Java game: every key of every language file, read in every language the way `I18n`
//! reads it (its text, whether the language has it, its `.name`, and the text formatted with four arguments), with
//! keys no file has; the containers' names; the list of languages; and Java's `String.format` on patterns that work
//! and patterns that throw.
//!
//! Regenerate the data with (see tools/java-ref/LangRef.java):
//!
//! ```sh
//! JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
//! CP="D:/Downoloads/MinecraftMod/minecraft/bin;D:/Downoloads/MinecraftMod/minecraft/jars/deobfuscated.jar"
//! "$JAVA" -Duser.language=en -Duser.country=US -cp "$CP" tools/java-ref/LangRef.java | gzip -9n > crates/world/tests/data/locale.txt.gz.new
//! ```
//!
//! then rename the `.new` file over the old one. The data was made on Windows, so `%n` is "\r\n" in it.

use pc_world::locale::format::format_with_separator;
use pc_world::locale::{I18n, Language};
use std::io::Read;

fn data() -> String {
    let file = std::fs::File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/locale.txt.gz")).unwrap();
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

#[test]
fn every_key_in_every_language_matches_java() {
    let text = data();
    let mut i18n = I18n::new();
    let mut languages = Vec::new();
    let (mut keys, mut formats, mut containers) = (0, 0, 0);
    let mut has_in_language = 0;
    for line in text.lines() {
        let f: Vec<String> = line.split('\t').map(unescape).collect();
        match f[0].as_str() {
            "languages" => languages.push((f[1].clone(), f[2].clone())),
            "language" => {
                if has_in_language > 0 {
                    // Every key the Rust language has was among the keys Java had.
                    assert_eq!(i18n.keys().count(), has_in_language, "keys in {}", i18n.get_language());
                }
                has_in_language = 0;
                i18n.set_language(&f[1]);
                assert_eq!(i18n.get_language(), f[2], "setLanguage({})", f[1]);
            }
            "key" => {
                let key = &f[1];
                assert_eq!(i18n.get(key), f[2], "get({key:?}) in {}", i18n.get_language());
                assert_eq!(i18n.has(key).to_string(), f[3], "has({key:?}) in {}", i18n.get_language());
                assert_eq!(i18n.get_element_name(key), f[4], "getElementName({key:?}) in {}", i18n.get_language());
                let formatted = match i18n.try_get_element_with(key, &["A", "B", "C", "D"]) {
                    Ok(s) => s,
                    Err(e) => format!("!{}", e.java_name()),
                };
                assert_eq!(formatted, f[5], "get({key:?}, A, B, C, D) in {}", i18n.get_language());
                has_in_language += usize::from(f[3] == "true");
                keys += 1;
            }
            "container" => {
                assert_eq!(i18n.container_name(&f[1]), f[2], "containerName({:?})", f[1]);
                containers += 1;
            }
            "format" => {
                let ours = match format_with_separator(&f[1], &["x", "yy"], "\r\n") {
                    Ok(s) => s,
                    Err(e) => format!("!{}", e.java_name()),
                };
                assert_eq!(ours, f[2], "String.format({:?}, x, yy)", f[1]);
                formats += 1;
            }
            "language-set" => {
                i18n.set_language(&f[1]);
                assert_eq!(i18n.get_language(), f[2]);
            }
            other => panic!("unknown line {other}"),
        }
    }
    assert_eq!(Language::new().get_languages(), languages.as_slice());
    assert_eq!(keys, 1516);
    assert_eq!(containers, 18);
    assert_eq!(formats, 38);
}
