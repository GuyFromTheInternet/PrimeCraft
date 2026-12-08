//! Screenshots: F2 saves the frame to the game folder's `screenshots/`, named for the local time (Java:
//! `client.Screenshot`).
//!
//! The file is an RGB PNG, as Java's `ImageIO.write` of an opaque image made it. Java read the window's back buffer;
//! the client reads back the frame it is about to show ([`crate::game::Client`]), so the picture is that frame.

use crate::game_dir;
use chrono::{DateTime, Local};
use pc_assets::RgbaImage;
use pc_world::locale::I18n;
use std::path::{Path, PathBuf};

/// The folder the screenshots go in, in the game folder.
pub const FOLDER: &str = "screenshots";

/// `Screenshot.grab`: saves `image` in `game_dir`'s `screenshots/` and returns the chat's line about it, in the game's
/// language (`screenshot.success` with the file's name, or `screenshot.failure` with the error). Without a game folder
/// (an offscreen run without `--game-dir`) nothing is written, and the line says so.
pub fn grab(game_dir: Option<&Path>, image: &RgbaImage, i18n: &I18n) -> String {
    let result = game_dir
        .ok_or_else(|| std::io::Error::other(format!("no game folder (`{}`) to save in", game_dir::NAME)))
        .and_then(|dir| {
            let pic_dir = dir.join(FOLDER);
            // `picDir.mkdir()`: the folder, in a game folder that is there.
            if !pic_dir.is_dir() {
                std::fs::create_dir(&pic_dir)?;
            }
            let file = file_for(&pic_dir, Local::now());
            save(image, &file)?;
            Ok(file)
        });
    match result {
        Ok(file) => {
            let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            i18n.get_with("screenshot.success", &[&name])
        }
        Err(e) => {
            tracing::warn!("the screenshot could not be saved: {e}");
            i18n.get_with("screenshot.failure", &[&e.to_string()])
        }
    }
}

/// The file a screenshot taken at `now` goes to: `yyyy-MM-dd_HH.mm.ss.png`, or `..._2.png`, `..._3.png` and on when
/// that is taken.
pub fn file_for(pic_dir: &Path, now: DateTime<Local>) -> PathBuf {
    let pic_name = now.format("%Y-%m-%d_%H.%M.%S").to_string();
    let mut count = 1;
    loop {
        let file = pic_dir.join(if count == 1 { format!("{pic_name}.png") } else { format!("{pic_name}_{count}.png") });
        if !file.exists() {
            return file;
        }
        count += 1;
    }
}

/// Writes `image` as an RGB PNG (its alpha left out), as Java wrote a screenshot. The harness's screenshots use it too.
pub fn save(image: &RgbaImage, file: &Path) -> std::io::Result<()> {
    let rgb: Vec<u8> = image.pixels.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(std::io::Error::other)?;
        writer.write_image_data(&rgb).map_err(std::io::Error::other)?;
    }
    std::fs::write(file, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn names_follow_the_time_and_count_up() {
        let dir = std::env::temp_dir().join(format!("pc_client_screenshots_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let now = Local.with_ymd_and_hms(2026, 3, 4, 5, 6, 7).unwrap();
        let first = file_for(&dir, now);
        assert_eq!(first.file_name().unwrap(), "2026-03-04_05.06.07.png");
        let image = RgbaImage { width: 2, height: 1, pixels: vec![1, 2, 3, 0, 4, 5, 6, 255] };
        save(&image, &first).unwrap();
        assert_eq!(file_for(&dir, now).file_name().unwrap(), "2026-03-04_05.06.07_2.png");
        let read = pc_assets::decode_png("shot", &std::fs::read(&first).unwrap()).unwrap();
        assert_eq!(read.pixels, [1, 2, 3, 255, 4, 5, 6, 255]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_a_game_folder_nothing_is_written() {
        let image = RgbaImage { width: 1, height: 1, pixels: vec![0; 4] };
        let message = grab(None, &image, &I18n::new());
        assert!(message.starts_with("Failed to save: no game folder"), "{message}");
    }
}
