//! Crash reports: what crashed and what the game ran on, in the text the Java game showed (Java: `client.CrashReport`
//! and `client.CrashInfoPanel`).
//!
//! Java showed the report in a window of its own when the game's was gone. This port writes it to the error log and
//! to `crash-reports/crash-<time>-client.txt` in the game folder (when there is one), and leaves it at that: the
//! window's text is the file's. The report's lines about Java (its version, its VM, LWJGL and OpenGL) are about Rust,
//! wgpu and the graphics adapter here, and a game that found no adapter says so in place of b1.7.3's "Bad video card
//! drivers!". Java's report asked to mail it to Mojang's support; this one asks to send it to PrimeCraft's author.

use chrono::{DateTime, Local};
use std::path::{Path, PathBuf};

/// The folder crash reports go in, in the game folder.
pub const FOLDER: &str = "crash-reports";

/// What `GpuError::NoAdapter` says, which the report recognises as a computer that cannot run the game.
const NEEDS_GPU: &str = "found no graphics adapter it can draw with";

/// A crash: what the game was doing ("Failed to start game", "Unexpected error") and the error with its backtrace.
#[derive(Clone, Debug)]
pub struct CrashReport {
    pub title: String,
    pub error: String,
}

impl CrashReport {
    pub fn new(title: impl Into<String>, error: impl Into<String>) -> Self {
        Self { title: title.into(), error: error.into() }
    }

    /// The report's text, as `CrashInfoPanel` laid it out, made at `now` with the graphics adapter `gpu`.
    pub fn text(&self, now: DateTime<Local>, gpu: Option<&str>) -> String {
        let stacktrace = format!("{}\n", self.error.trim_end());
        let mut msg = String::new();
        msg += &format!("Generated {}\n", now.format("%-m/%-d/%y %-I:%M %p"));
        msg += "\n";
        msg += "Minecraft: Minecraft Beta 1.7.3\n";
        msg += &format!("OS: {} ({})\n", std::env::consts::OS, std::env::consts::ARCH);
        msg += &format!("PrimeCraft: {} ({})\n", env!("CARGO_PKG_VERSION"), self.title);
        msg += "wgpu: 31\n";
        msg += &format!("Graphics: {}\n", gpu.unwrap_or("none, no device was made"));
        msg += "\n";
        msg += &stacktrace;
        let mut text = String::new();
        text += "\n";
        text += "\n";
        if stacktrace.contains(NEEDS_GPU) {
            text += "      This computer cannot run PrimeCraft      \n";
            text += "      -----------------------------------      \n";
            text += "\n";
            text += "PrimeCraft draws with Vulkan, DirectX 12 or Metal, and it could not get any of them here (see the error below).\n";
            text += "Updating the video card drivers may fix this, if the card supports one of them.\n";
        } else {
            text += "      Minecraft has crashed!      \n";
            text += "      ----------------------      \n";
            text += "\n";
            text += "Minecraft has stopped running because it encountered a problem.\n";
            text += "\n";
            text += "If you wish to report this, please copy this entire text and send it to PrimeCraft's author.\n";
            text += "Please include a description of what you did when the error occured.\n";
        }
        text += "\n";
        text += "\n";
        text += "\n";
        text += &format!("--- BEGIN ERROR REPORT {:x} --------\n", pc_core::java::string_hash(&text));
        text += &msg;
        text += &format!("--- END ERROR REPORT {:x} ----------\n", pc_core::java::string_hash(&text));
        text += "\n";
        text += "\n";
        text
    }

    /// Shows the report: the error log, and a file in `game_dir`'s `crash-reports/`. The file, if it was written.
    pub fn report(&self, game_dir: Option<&Path>) -> Option<PathBuf> {
        let now = Local::now();
        let text = self.text(now, pc_render::gpu::describe());
        tracing::error!("{}: the game has crashed\n{text}", self.title);
        let dir = game_dir?.join(FOLDER);
        let file = dir.join(format!("crash-{}-client.txt", now.format("%Y-%m-%d_%H.%M.%S")));
        match std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&file, &text)) {
            Ok(()) => {
                tracing::error!("the crash report is in {}", file.display());
                Some(file)
            }
            Err(e) => {
                tracing::error!("the crash report could not be written to {}: {e}", file.display());
                None
            }
        }
    }
}

/// Reports every panic as an "Unexpected error" ([`CrashReport::report`]), with its backtrace, then lets it go on as
/// a panic does. Install it once the game folder is known.
pub fn install_panic_hook(game_dir: Option<PathBuf>) {
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current().name().unwrap_or("unnamed").to_owned();
        let error = format!("thread '{thread}' {info}\n{}", std::backtrace::Backtrace::force_capture());
        CrashReport::new("Unexpected error", error).report(game_dir.as_deref());
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn the_report_reads_as_the_java_panel_did() {
        let now = Local.with_ymd_and_hms(2026, 12, 8, 15, 4, 0).unwrap();
        let text = CrashReport::new("Unexpected error", "boom\n  at somewhere").text(now, Some("a GPU"));
        assert!(text.starts_with("\n\n      Minecraft has crashed!      \n"));
        assert!(text.contains("Generated 12/8/26 3:04 PM\n\nMinecraft: Minecraft Beta 1.7.3\n"));
        assert!(text.contains("Graphics: a GPU\n\nboom\n  at somewhere\n--- END ERROR REPORT "));
        // The two hashes are Java's String.hashCode of the text so far, in hex.
        let begin = text.find("--- BEGIN ERROR REPORT ").unwrap();
        let hash = &text[begin + 23..text[begin..].find(" --------").unwrap() + begin];
        assert_eq!(hash, format!("{:x}", pc_core::java::string_hash(&text[..begin])));
        let no_gpu = CrashReport::new("Failed to start game", NEEDS_GPU).text(now, None);
        assert!(no_gpu.contains("This computer cannot run PrimeCraft") && no_gpu.contains("Graphics: none"));
    }
}
