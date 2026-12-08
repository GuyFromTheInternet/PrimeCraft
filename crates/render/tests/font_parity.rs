//! Parity with the Java PrimeCraft's font: the placeholder glyphs are as wide as b1.7.3's (and PrimeCraft's Cyrillic
//! page's), every character draws with the same glyph, and text is measured and wrapped the same, Russian included.
//!
//! The reference is written by the JVM from the Java game's compiled classes and its font textures, read where they
//! are (only the widths and the wrapped lines are written):
//!
//! ```sh
//! JDK="C:/Program Files/Java/jdk-25/bin"
//! L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl/lwjgl/3.4.3
//! CP="D:/Downoloads/MinecraftMod/minecraft/bin;$L/lwjgl-3.4.3.jar;$L/lwjgl-3.4.3-natives-windows.jar;target/glstub/agent.jar;D:/Downoloads/MinecraftMod/minecraft/jars/deobfuscated.jar"
//! "$JDK/java" -javaagent:target/glstub/agent.jar -cp "$CP" tools/java-ref/EntityRenderRef.java font \
//!   crates/render/tests/data/font.txt.gz
//! ```

use pc_render::font::Font;
use pc_render::tesselator::Tesselator;
use std::io::Read;

fn reference() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/font.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).expect("reference data"))
        .read_to_string(&mut text)
        .expect("gzip text");
    text
}

fn unhex(s: &str) -> String {
    if s == "-" {
        return String::new();
    }
    let bytes: Vec<u8> =
        s.as_bytes().chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap()).collect();
    String::from_utf8(bytes).expect("utf-8")
}

#[test]
fn placeholder_glyphs_are_as_wide_as_the_java_font() {
    let font = Font::placeholder(false);
    let text = reference();
    let mut widths = vec![0; 0];
    let mut mapped = 0;
    for line in text.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        match f[0] {
            "glyph" => widths.push(f[2].parse::<i32>().unwrap()),
            "char" => {
                let unit: u16 = f[1].parse().unwrap();
                let glyph: usize = f[2].parse().unwrap();
                let c = char::from_u32(unit as u32).unwrap();
                assert_eq!(font.glyph_of(unit), Some(glyph), "glyph of {c:?}");
                assert_eq!(font.glyph_width(glyph), widths[glyph], "width of {c:?} (glyph {glyph})");
                mapped += 1;
            }
            _ => {}
        }
    }
    assert_eq!(font.glyph_count(), widths.len());
    assert_eq!(mapped, 216);
    // Characters the Java font has no glyph for have none here either.
    for unit in 0..=u16::MAX {
        let java = text.contains(&format!("\nchar {unit} "));
        assert_eq!(font.glyph_of(unit).is_some(), java, "U+{unit:04X}");
    }
}

#[test]
fn text_is_measured_and_wrapped_as_the_java_did() {
    let font = Font::placeholder(false);
    let text = reference();
    let mut checked = 0;
    for line in text.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        match f[0] {
            "width" => {
                let s = unhex(f[1]);
                assert_eq!(font.width(&s), f[2].parse::<i32>().unwrap(), "width of {s:?}");
                checked += 1;
            }
            "wrap" => {
                let w: i32 = f[1].parse().unwrap();
                let s = unhex(f[2]);
                let h: i32 = f[3].parse().unwrap();
                let n: usize = f[4].parse().unwrap();
                let java: Vec<(String, i32)> =
                    (0..n).map(|i| (unhex(f[6 + 2 * i]), f[5 + 2 * i].parse().unwrap())).collect();
                assert_eq!(font.get_word_wrap_height(&s, w), h, "height of {s:?} wrapped to {w}");
                assert_eq!(font.word_wrap(&s, 0, w), java, "{s:?} wrapped to {w}");
                checked += 1;
            }
            _ => {}
        }
    }
    assert!(checked > 100, "{checked} checked");
}

#[test]
fn colour_codes_change_the_colour_and_take_no_room() {
    let font = Font::placeholder(false);
    assert_eq!(font.width("§cab"), font.width("ab"));
    let mut t = Tesselator::new();
    let end = font.build(&mut t, "a§cb§zc", 0, 0, 0xFFFFFF, false);
    let built = t.end_built().unwrap();
    assert_eq!(built.vertices.len(), 12);
    // §c is light red; an unknown code is white.
    assert_eq!(built.vertices[4].color, [255, 85, 85, 255]);
    assert_eq!(built.vertices[8].color, [255, 255, 255, 255]);
    assert_eq!(end, (1.0, 1.0, 1.0, 1.0));
    // The shadow's colours are a quarter as bright.
    assert_eq!(font.code_color(16 + 12), 0x3F1515);
}
