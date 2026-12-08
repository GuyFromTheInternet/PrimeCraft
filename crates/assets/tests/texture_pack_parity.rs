//! Texture packs and image reading against the Java game: the pixels `ImageIO.read` and `getRGB` give for PNGs of
//! every colour type, bit depth and transparency (with Java's linear-gray tables and 16-bit rounding over all 65536
//! samples), and `TexturePackRepository` over a folder of zips: the list's order, names, descriptions, ids and icons,
//! which pack is selected, and what the selected pack's `replaces` and `getResource` give.
//!
//! Regenerate the data with (see tools/java-ref/TexturePackRef.java):
//!
//! ```sh
//! JAVA="C:/Program Files/Java/jdk-25/bin/java.exe"
//! L=D:/Downoloads/MinecraftMod/libraries/org/lwjgl
//! CP="D:/Downoloads/MinecraftMod/minecraft/bin;D:/Downoloads/MinecraftMod/minecraft/jars/deobfuscated.jar;$L/lwjgl/3.4.3/lwjgl-3.4.3.jar;$L/lwjgl-glfw/3.4.3/lwjgl-glfw-3.4.3.jar"
//! "$JAVA" -Duser.language=en -Duser.country=US -cp "$CP" tools/java-ref/TexturePackRef.java | gzip -9n > crates/assets/tests/data/texture_packs.txt.gz.new
//! ```
//!
//! then rename the `.new` file over the old one. The data was made on Windows, whose folder order the list keeps; on
//! other systems the list is compared without its order.

use pc_assets::texture_pack::TexturePackRepository;
use pc_assets::{Assets, RgbaImage, decode_png, image_io};
use std::io::Read;
use std::path::PathBuf;

fn data() -> String {
    let file = std::fs::File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/texture_packs.txt.gz")).unwrap();
    let mut text = String::new();
    flate2::read::GzDecoder::new(file).read_to_string(&mut text).unwrap();
    text
}

fn base64(s: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("not base64: {c}"),
    };
    let digits: Vec<u8> = s.bytes().filter(|&c| c != b'=').map(value).collect();
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.chunks(4) {
        let mut n = 0u32;
        for (i, &d) in chunk.iter().enumerate() {
            n |= (d as u32) << (18 - 6 * i);
        }
        out.extend_from_slice(&n.to_be_bytes()[1..chunk.len()]);
    }
    out
}

/// A string as the Java side quoted it (`"..."` with `\\`, `\"` and `\uXXXX`, or `-` for null), as Rust text: half a
/// surrogate pair is dropped, as the port drops it.
fn unquote(s: &str) -> Option<String> {
    if s == "-" {
        return None;
    }
    let inner = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or_else(|| panic!("not quoted: {s}"));
    let mut units = Vec::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            let mut buf = [0; 2];
            units.extend_from_slice(c.encode_utf16(&mut buf));
            continue;
        }
        match chars.next().unwrap() {
            'u' => units.push(u16::from_str_radix(&chars.by_ref().take(4).collect::<String>(), 16).unwrap()),
            other => units.push(other as u16),
        }
    }
    Some(char::decode_utf16(units).filter_map(Result::ok).collect())
}

/// Splits a line at spaces outside quotes.
fn tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let (mut quoted, mut escaped) = (false, false);
    for c in line.chars() {
        if escaped {
            escaped = false;
        } else if c == '\\' && quoted {
            escaped = true;
        } else if c == '"' {
            quoted = !quoted;
        } else if c == ' ' && !quoted {
            out.push(std::mem::take(&mut current));
            continue;
        }
        current.push(c);
    }
    out.push(current);
    out
}

fn argb(image: &RgbaImage) -> Vec<u32> {
    image.pixels.chunks_exact(4).map(|p| u32::from_be_bytes([p[3], p[0], p[1], p[2]])).collect()
}

fn hex_pixels(parts: &[String]) -> Vec<u32> {
    parts.iter().map(|p| u32::from_str_radix(p, 16).unwrap()).collect()
}

fn encode(width: u32, height: u32, color: png::ColorType, depth: png::BitDepth, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(color);
    encoder.set_depth(depth);
    encoder.write_header().unwrap().write_image_data(data).unwrap();
    out
}

/// Every 16-bit sample in a 256 x 256 image, as the Java side made it, and the first sample that reads as each 8-bit
/// value.
fn starts(kind: &str) -> Vec<i32> {
    let (color, channels) = match kind {
        "gray" => (png::ColorType::Grayscale, 1),
        "color" => (png::ColorType::Rgb, 3),
        _ => (png::ColorType::Rgba, 4),
    };
    let mut data = Vec::new();
    for v in 0..=0xffffu32 {
        for c in 0..channels {
            let s = if kind == "alpha" && c < 3 { 0xffff } else { v as u16 };
            data.extend_from_slice(&s.to_be_bytes());
        }
    }
    let image = decode_png("all16", &encode(256, 256, color, png::BitDepth::Sixteen, &data)).unwrap();
    let mut starts = vec![-1; 256];
    let mut last = -1;
    for (v, p) in image.pixels.chunks_exact(4).enumerate() {
        let got = if kind == "alpha" { p[3] } else { p[0] } as i32;
        if got != last {
            starts[got as usize] = v as i32;
            last = got;
        }
    }
    starts
}

#[test]
fn texture_packs_and_images_read_as_java_reads_them() {
    let text = data();
    let mut lines = text.lines().peekable();
    let (mut pngs, mut tables) = (0, 0);

    // A folder for the packs, which the repository reads as Java's read its own.
    let work = std::env::temp_dir().join(format!("pc_assets_texture_packs_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let packs = work.join("texturepacks");
    std::fs::create_dir_all(&packs).unwrap();
    let mut repo: Option<TexturePackRepository> = None;
    let mut java_order = Vec::new();
    let (mut listed, mut selections, mut resources) = (0, 0, 0);

    while let Some(line) = lines.next() {
        let parts = tokens(line);
        match parts[0].as_str() {
            "lut8" => {
                let row: Vec<u8> = (0..=255).collect();
                let image = decode_png("lut8", &encode(256, 1, png::ColorType::Grayscale, png::BitDepth::Eight, &row));
                let got: Vec<i32> = image.unwrap().pixels.chunks_exact(4).map(|p| p[0] as i32).collect();
                let want: Vec<i32> = parts[1..].iter().map(|p| p.parse().unwrap()).collect();
                assert_eq!(got, want, "8-bit gray");
                assert!((0..=255u8).all(|v| image_io::gray8(v) as i32 == want[v as usize]));
                tables += 1;
            }
            "starts" => {
                let want: Vec<i32> = parts[2..].iter().map(|p| p.parse().unwrap()).collect();
                assert_eq!(starts(&parts[1]), want, "16-bit {}", parts[1]);
                tables += 1;
            }
            "png" => {
                let name = &parts[1];
                let bytes = base64(&parts[2]);
                let expected = lines.next().unwrap();
                let got = decode_png(name, &bytes);
                if expected == "unreadable" {
                    assert!(got.is_err(), "{name}: Java could not read it, but it read as {got:?}");
                } else {
                    let e = tokens(expected);
                    let image = got.unwrap_or_else(|err| panic!("{name}: {err}"));
                    assert_eq!(
                        (image.width.to_string(), image.height.to_string()),
                        (e[1].clone(), e[2].clone()),
                        "{name}"
                    );
                    let want = hex_pixels(&e[3..]);
                    assert_eq!(argb(&image), want, "{name}: pixels as ARGB");
                }
                pngs += 1;
            }
            // File names may have spaces: the data is the last word.
            "file" => {
                let name = parts[1..parts.len() - 1].join(" ");
                std::fs::write(packs.join(name), base64(&parts[parts.len() - 1])).unwrap();
            }
            "dir" => std::fs::create_dir_all(packs.join(parts[1..].join(" "))).unwrap(),
            "pack" => {
                let repo = repo.get_or_insert_with(|| {
                    TexturePackRepository::new(Some(&work), "selected.zip", &Assets::at(work.join("no-assets")))
                });
                let (index, kind, name) = (parts[1].parse::<usize>().unwrap(), &parts[2], unquote(&parts[3]).unwrap());
                java_order.push(name.clone());
                let all = repo.get_all();
                let pack = all.iter().find(|p| p.name() == name).unwrap_or_else(|| panic!("{name} is not listed"));
                assert_eq!(pack.is_default(), kind == "default", "{name}");
                assert_eq!(pack.desc1().map(str::to_owned), unquote(&parts[4]), "{name}: first line");
                assert_eq!(pack.desc2().map(str::to_owned), unquote(&parts[5]), "{name}: second line");
                if parts[6] == "name:length:modified" {
                    let meta = std::fs::metadata(packs.join(&name)).unwrap();
                    let modified = meta.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
                    assert_eq!(pack.id(), Some(format!("{name}:{}:{modified}", meta.len()).as_str()), "{name}: id");
                } else {
                    assert_eq!(pack.id(), None);
                }
                let icon = tokens(lines.next().unwrap());
                assert_eq!(icon[1].parse::<usize>().unwrap(), index);
                match icon[2].as_str() {
                    "none" => assert!(pack.icon().is_none(), "{name}: Java had no icon"),
                    // The game's own `pack.png` is Mojang's: here it is whatever the asset lookup has.
                    "default" => {}
                    w => {
                        let image = pack.icon().unwrap_or_else(|| panic!("{name}: no icon"));
                        assert_eq!(
                            (image.width.to_string(), image.height.to_string()),
                            (w.to_owned(), icon[3].clone())
                        );
                        assert_eq!(argb(image), hex_pixels(&icon[4..]), "{name}: icon");
                    }
                }
                listed += 1;
            }
            "selected" => {
                let repo = repo.as_ref().unwrap();
                assert_eq!(Some(repo.selected().name().to_owned()), unquote(&parts[1]), "the selected pack");
            }
            "select" => {
                let repo = repo.as_mut().unwrap();
                let name = &java_order[parts[1].parse::<usize>().unwrap()];
                let index = repo.get_all().iter().position(|p| p.name() == name).unwrap();
                assert_eq!(repo.select_skin(index).to_string(), parts[2], "selecting {name}");
                assert_eq!(Some(repo.chosen_skin_name().to_owned()), unquote(&parts[3]), "options.skin after {name}");
                selections += 1;
            }
            "replaces" => {
                let repo = repo.as_ref().unwrap();
                let path = &parts[1];
                assert_eq!(
                    repo.selected().replaces(path).to_string(),
                    parts[2],
                    "{}: replaces {path}",
                    repo.selected().name()
                );
                let resource = tokens(lines.next().unwrap());
                assert_eq!(&resource[1], path);
                let want = (resource[2] != "-").then(|| base64(&resource[2]));
                assert_eq!(repo.selected().get_resource(path), want, "{}: getResource {path}", repo.selected().name());
                resources += 1;
            }
            other => panic!("unknown line {other}"),
        }
    }

    let repo = repo.unwrap();
    let names: Vec<String> = repo.get_all().iter().map(|p| p.name().to_owned()).collect();
    if cfg!(windows) {
        assert_eq!(names, java_order, "the list's order");
    } else {
        let (mut a, mut b) = (names.clone(), java_order.clone());
        a.sort();
        b.sort();
        assert_eq!(a, b, "the list");
    }
    drop(repo);
    let _ = std::fs::remove_dir_all(&work);
    assert_eq!((tables, pngs, listed, selections, resources), (4, 41, 22, 5, 60));
}

#[test]
fn a_game_without_a_folder_lists_only_its_own_look() {
    let assets = Assets::at(PathBuf::from("no-such-folder"));
    let repo = TexturePackRepository::new(None, "anything.zip", &assets);
    assert_eq!(repo.len(), 1);
    assert!(repo.selected().is_default());
    assert_eq!(repo.selected().name(), "Default");
    assert_eq!(repo.folder(), None);
}
