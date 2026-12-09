//! Screenshots of what the game draws, and comparing pictures (Java: `CaptureCommands`).
//!
//! Before a picture the server's changes are let through to the client and every chunk the server has made for the
//! player's view is sent, so the picture shows everything the commands before it did.

use crate::args::{Args, parse_java_int};
use crate::command_registry::CommandRegistry;
use crate::harness_command::{CommandResult, Pending, done};
use crate::harness_exception::{HResult, HarnessException};
use crate::reply::Reply;
use crate::test_harness::TestHarness;
use crate::{fmt_fixed, images, out};
use pc_assets::RgbaImage;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long one frame may spend catching up on chunk rebuilds while settling.
const SETTLE_BUDGET: Duration = Duration::from_millis(40);
/// Settled means this many frames in a row with no queued lighting and no unbuilt chunk in view.
const CLEAN_FRAMES: u32 = 2;
/// For the picture to count as steady, frames `STEADY_GAP` apart must come out the same, to the pixel,
/// `STEADY_FRAMES` times in a row: what eases slowly shows between frames that far apart.
const STEADY_FRAMES: u32 = 3;
const STEADY_GAP: u32 = 8;

/// Waits, frame by frame, until the view is complete: every chunk sent, the light drained and every chunk in view
/// built (helping both along instead of waiting for the game's trickle). Gives up after a number of frames.
pub struct Settle {
    max_frames: u32,
    /// Whether to wait for every chunk to be built, in view or not, rather than only those in view.
    everything: bool,
    /// Whether to wait as well until the picture stops changing.
    pub steady: bool,
    /// Whether to take the next frame without settling.
    pub no_settle: bool,
    frames: u32,
    clean_frames: u32,
    previous: Option<RgbaImage>,
    same_frames: u32,
    since_sample: u32,
    pub timed_out: bool,
}

impl Settle {
    pub fn new(max_frames: u32, everything: bool) -> Self {
        Settle {
            max_frames,
            everything,
            steady: false,
            no_settle: false,
            frames: 0,
            clean_frames: 0,
            previous: None,
            same_frames: 0,
            since_sample: 0,
            timed_out: false,
        }
    }

    /// True once settled or given up; the frame drawn just before this call is then the one to keep.
    pub fn step(&mut self, h: &mut TestHarness) -> bool {
        if self.no_settle {
            return true;
        }
        if h.client.play.level.is_none() {
            // A menu without a world has nothing to wait for beyond being drawn once.
            self.frames += 1;
            return self.frames >= 1;
        }
        self.frames += 1;
        h.client.settle_view();
        let missing = h.server.send_all_chunks();
        h.exchange();
        // b1.7.3's single-player level was the server's and the client's in one: both drain here (WP24).
        let _ = h.with_server_level(|l| while l.update_lights() {});
        let lights = h.client.play.level.as_mut().map_or(0, |cl| {
            while cl.level.update_lights() {}
            cl.level.get_pending_light_updates()
        });
        h.client.play.take_level_changes();
        let deadline = Instant::now() + SETTLE_BUDGET;
        let dirty = h.client.rebuild_dirty_chunks(deadline, !self.everything);
        if lights == 0 && dirty == 0 && missing == 0 {
            self.clean_frames += 1;
            if self.clean_frames >= CLEAN_FRAMES && (!self.steady || self.same_as_before(h)) {
                return true;
            }
        } else {
            self.clean_frames = 0;
        }
        if self.frames >= self.max_frames {
            self.timed_out = true;
            return true;
        }
        false
    }

    /// Whether the frame just drawn is the same as those `STEADY_GAP`, twice `STEADY_GAP`... before it,
    /// `STEADY_FRAMES` in all.
    fn same_as_before(&mut self, h: &mut TestHarness) -> bool {
        self.since_sample += 1;
        if self.since_sample < STEADY_GAP && self.previous.is_some() {
            return false;
        }
        self.since_sample = 0;
        let Ok(frame) = h.peek_frame() else { return true };
        let same =
            self.previous.as_ref().is_some_and(|p| images::compare(&frame, p, 0).is_ok_and(|d| d.differing == 0));
        self.previous = Some(frame);
        self.same_frames = if same { self.same_frames + 1 } else { 1 };
        self.same_frames >= STEADY_FRAMES
    }

    pub fn report(&self, h: &mut TestHarness, out: &mut Reply) {
        if self.timed_out && self.steady && self.clean_frames >= CLEAN_FRAMES {
            out!(out, "warning: the picture was still changing after {} frames; continuing anyway", self.frames);
        } else if self.timed_out {
            let lights = h.client.play.level.as_ref().map_or(0, |cl| cl.level.get_pending_light_updates());
            out!(
                out,
                "warning: still not settled after {} frames ({lights} light updates queued, {} chunks {}unbuilt); \
                 continuing anyway",
                self.frames,
                h.client.drawing().renderer.count_dirty_chunks(!self.everything),
                if self.everything { "" } else { "in view " }
            );
        }
    }
}

impl Pending for Settle {
    fn poll(&mut self, h: &mut TestHarness, out: &mut Reply) -> HResult<bool> {
        if !self.step(h) {
            return Ok(false);
        }
        self.report(h, out);
        Ok(true)
    }

    fn busy(&self) -> bool {
        true
    }
}

/// A screenshot on its way: the view settling, with the world held still meanwhile.
struct Shot {
    settle: Settle,
    file: PathBuf,
    crop: Option<[i32; 4]>,
    factor: u32,
    no_hud: bool,
    hud_was_hidden: bool,
    was_frozen: bool,
}

impl Pending for Shot {
    fn poll(&mut self, h: &mut TestHarness, o: &mut Reply) -> HResult<bool> {
        if !self.settle.step(h) {
            return Ok(false);
        }
        let result = self.take(h, o);
        if self.no_hud {
            h.client.play.options.hide_gui = self.hud_was_hidden;
        }
        h.world_frozen = self.was_frozen;
        result.map(|_| true)
    }

    fn busy(&self) -> bool {
        true
    }
}

impl Shot {
    fn take(&mut self, h: &mut TestHarness, o: &mut Reply) -> HResult<()> {
        self.settle.report(h, o);
        let mut image = h.read_frame()?;
        if let Some(b) = self.crop {
            image = images::crop(&image, b[0], b[1], b[2], b[3]);
        }
        let image = images::scale(image, self.factor);
        images::save(&image, &self.file)?;
        let path = crate::meta_commands::absolute(&self.file);
        out!(o, "saved {} ({}x{})", path.display(), image.width, image.height);
        h.last_image = Some(image);
        h.last_image_file = Some(self.file.clone());
        h.screenshots += 1;
        h.set_variable("shot", &path.display().to_string());
        Ok(())
    }
}

pub fn register(r: &mut CommandRegistry) {
    r.group("capture");
    r.add(
        "screenshot|shot",
        "[name] [nohud] [nosettle] [steady] [crop=<x>,<y>,<w>,<h>] [scale=<n>] [frames=<max>]",
        "Save what the game draws as <out>/<name>.png (default shot-NNN). The world holds still while the view settles \
         (lighting and every chunk in view built), so the picture is complete and shows the moment it was asked for. \
         'nohud' hides the HUD and hand for this shot; crop= is in pixels; scale= enlarges without smoothing. 'steady' \
         waits as well until the picture stops changing (frames 8 apart the same to the pixel 3 times in a row: \
         whatever catches up with the view over some frames has). The path goes into $shot.",
        screenshot,
    );
    r.add(
        "settle",
        "[max-frames] [all] [steady]",
        "Wait until lighting is done and every chunk in view is built (as 'screenshot' does first), e.g. before reading \
         'pixel @frame'. 'all' waits for every chunk round the camera, in view or not (which generates them all); \
         'steady' until the picture stops changing as well.",
        |_, a, _| {
            let all = a.flag("all");
            let steady = a.flag("steady");
            let max_frames = if a.has_next() { a.next_int("max-frames")? } else { 600 };
            a.end()?;
            let mut settle = Settle::new(max_frames.max(0) as u32, all);
            settle.steady = steady;
            Ok(Some(Box::new(settle)))
        },
    );
    r.add(
        "compare",
        "<image> <reference> [tolerance=<0-255>] [diff=<name>]",
        "Compare two images pixel by pixel and report how much differs. Images are names in the output folder or \
         paths; @last is the last screenshot and @frame the frame just drawn. diff= saves a picture with the \
         differences in red.",
        |h, a, out| {
            let tolerance = a.option_int("tolerance", 0)?;
            let diff_name = a.option("diff");
            let first = image(h, &a.next("image")?)?;
            let second = image(h, &a.next("reference")?)?;
            a.end()?;
            let d = images::compare(&first, &second, tolerance)?;
            report_difference(h, &d, diff_name.as_deref(), out)?;
            done()
        },
    );
    r.add(
        "pixel",
        "<x> <y> [image]",
        "The colour of one pixel (in pixels from the top left) of the last screenshot, or of @frame or another image.",
        |h, a, out| {
            let x = a.next_int("x")?;
            let y = a.next_int("y")?;
            let name = if a.has_next() { a.next("image")? } else { "@last".into() };
            let image = image(h, &name)?;
            a.end()?;
            let c = pixel(&image, x, y)?;
            out!(out, "pixel {x} {y}: #{c:06X} (red {}, green {}, blue {})", c >> 16 & 0xFF, c >> 8 & 0xFF, c & 0xFF);
            done()
        },
    );
}

fn screenshot(h: &mut TestHarness, a: &mut Args, _: &mut Reply) -> CommandResult {
    let no_hud = a.flag("nohud");
    let no_settle = a.flag("nosettle");
    let steady = a.flag("steady");
    let crop = a.option("crop");
    let scale = a.option_int("scale", 1)?;
    let max_frames = a.option_int("frames", 600)?;
    let name = if a.has_next() { a.next("name")? } else { format!("shot-{:03}", h.screenshots + 1) };
    a.end()?;
    let file = h.output_file(&name, ".png")?;
    let crop = crop.map(|c| parse_box(a, &c)).transpose()?;
    if !(1..=16).contains(&scale) {
        return Err(a.bad("scale (1 to 16)", &scale.to_string()));
    }
    let hud_was_hidden = h.client.play.options.hide_gui;
    if no_hud {
        h.client.play.options.hide_gui = true;
    }
    // Hold the world still while the view settles, so the shot shows the moment it was asked for.
    let was_frozen = h.world_frozen;
    h.world_frozen = true;
    let mut settle = Settle::new(if no_settle { 1 } else { max_frames.max(0) as u32 }, false);
    settle.steady = steady;
    // Without settling, still take the next frame, so the shot shows this command's own effects.
    settle.no_settle = no_settle;
    Ok(Some(Box::new(Shot { settle, file, crop, factor: scale as u32, no_hud, hud_was_hidden, was_frozen })))
}

/// The colour of a pixel, as 0xRRGGBB.
pub fn pixel(image: &RgbaImage, x: i32, y: i32) -> HResult<u32> {
    if x < 0 || y < 0 || x >= image.width as i32 || y >= image.height as i32 {
        return Err(HarnessException(format!("Pixel {x} {y} is outside the {}x{} image", image.width, image.height)));
    }
    Ok(images::rgb(image, x as u32, y as u32))
}

pub fn report_difference(
    h: &mut TestHarness,
    d: &images::Difference,
    diff_name: Option<&str>,
    out: &mut Reply,
) -> HResult<()> {
    let at = if d.largest_patch > 0 { format!(" (at {} {})", d.patch_x, d.patch_y) } else { String::new() };
    out!(
        out,
        "{} of {} pixels differ ({}%), largest channel difference {}, largest patch {} pixels{at}",
        d.differing,
        d.total,
        fmt_fixed(d.percent(), 3),
        d.max_delta,
        d.largest_patch
    );
    if let Some(name) = diff_name {
        let file = h.output_file(name, ".png")?;
        images::save(&d.diff_image, &file)?;
        out!(out, "differences drawn in {}", crate::meta_commands::absolute(&file).display());
    }
    Ok(())
}

/// An image by reference: @last (the last screenshot), @frame (the frame just drawn), or a file.
pub fn image(h: &mut TestHarness, r: &str) -> HResult<RgbaImage> {
    if r.eq_ignore_ascii_case("@last") {
        return h.last_image.clone().ok_or_else(|| HarnessException::new("No screenshot has been taken yet"));
    }
    if r.eq_ignore_ascii_case("@frame") {
        return h.read_frame();
    }
    let file = h.input_file(r);
    if !file.is_file() {
        return Err(HarnessException(format!("No image at {}", crate::meta_commands::absolute(&file).display())));
    }
    images::load(&file)
}

/// A box x,y,width,height in pixels, as crop= and the brightness checks take it.
pub fn parse_box(a: &Args, s: &str) -> HResult<[i32; 4]> {
    let parts: Vec<&str> = s.split(',').collect();
    if parts.len() != 4 {
        return Err(a.bad("crop box x,y,width,height", s));
    }
    let mut b = [0; 4];
    for (i, p) in parts.iter().enumerate() {
        b[i] = parse_java_int(p.trim()).ok_or_else(|| a.bad("crop box x,y,width,height", s))?;
    }
    if b[2] < 1 || b[3] < 1 {
        return Err(a.bad("crop box with a positive width and height", s));
    }
    Ok(b)
}
