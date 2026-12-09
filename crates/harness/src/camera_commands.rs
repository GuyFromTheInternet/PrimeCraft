//! Where the view is, how it looks, and what it points at (Java: `CameraCommands`).

use crate::args::{Args, NoContext, parse_java_double, parse_java_int};
use crate::command_registry::CommandRegistry;
use crate::entity_commands::look_angles;
use crate::harness_command::{CommandResult, done};
use crate::harness_exception::{HResult, HarnessException};
use crate::reply::Reply;
use crate::test_harness::TestHarness;
use crate::{fmt_fixed, fmt2, out, registries};
use pc_client::options::{GameOption, Options};

/// The direction yaw and pitch look along, as the game computes it.
pub fn view_vector(yaw: f32, pitch: f32) -> [f64; 3] {
    let yr = (yaw as f64).to_radians();
    let xr = (pitch as f64).to_radians();
    [-yr.sin() * xr.cos(), -xr.sin(), yr.cos() * xr.cos()]
}

pub fn register(r: &mut CommandRegistry) {
    r.group("camera and view");
    r.add(
        "camera",
        "[info | player | set <x> <y> <z> <yaw> <pitch> | lookat <x> <y> <z> <tx> <ty> <tz> | orbit <cx> <cy> <cz> \
         <distance> <yaw> <pitch> | move <dx> <dy> <dz> | turn <dyaw> <dpitch>]",
        "Free camera, independent of the player (who then shows up in shots). Positions are the eye itself. yaw 0 looks \
         south (+z), 90 west, 180 north, 270 east; pitch 90 looks straight down. 'orbit' circles a point looking at it. \
         'player' returns to the player's eyes.",
        camera,
    );
    r.add(
        "fov",
        "<degrees>|default",
        "Set the vertical field of view (the game uses 70). The first-person hand is drawn with the same projection, so \
         it grows and shrinks with the view, as it does in the game under water.",
        |h, a, out| {
            let v = a.next("degrees")?;
            a.end()?;
            let gr = &mut h.client.drawing_mut().game_renderer;
            if v.eq_ignore_ascii_case("default") {
                gr.fov_override = 0.0;
            } else {
                let fov = parse_java_double(&v).ok_or_else(|| a.bad("field of view", &v))? as f32;
                if !(1.0..=170.0).contains(&fov) {
                    return Err(HarnessException::new("The field of view must be between 1 and 170 degrees"));
                }
                gr.fov_override = fov;
            }
            let fov = gr.fov_override;
            out!(out, "fov {}", if fov > 0.0 { fmt2(fov as f64) } else { "default".into() });
            done()
        },
    );
    r.add("thirdperson", "<on|off>", "Third-person view (F5) of whatever the camera follows.", |h, a, _| {
        h.client.play.options.third_person_view = a.next_bool("on/off")?;
        a.end()?;
        done()
    });
    r.add("hud", "<on|off>", "Show or hide the HUD and hand (F1).", |h, a, _| {
        h.client.play.options.hide_gui = !a.next_bool("on/off")?;
        a.end()?;
        done()
    });
    r.add("debug", "<on|off>", "The F3 debug overlay.", |h, a, _| {
        h.client.play.options.render_debug = a.next_bool("on/off")?;
        a.end()?;
        done()
    });
    r.add(
        "resolution",
        "[<width> <height>]",
        "Show or change the render size in pixels (and so the screenshot size and GUI scale).",
        |h, a, out| {
            if a.has_next() {
                let w = a.next_int("width")?;
                let ht = a.next_int("height")?;
                a.end()?;
                h.set_resolution(w, ht)?;
                if !h.is_offscreen() {
                    out.line("resizing the window; it takes effect over the next frames");
                }
            }
            out!(out, "resolution {}x{}", h.client.play.width, h.client.play.height);
            done()
        },
    );
    r.add(
        "option",
        "[<name> <value>]",
        "List the video/game options, or set one by name: music, sound, sensitivity, invertmouse, renderdistance (0 far \
         .. 3 tiny), viewbobbing, anaglyph, framerate (0 max, 1 balanced, 2 power saver), vsync, difficulty (0-3), \
         graphics (fancy/fast), ao (smooth lighting), brightness (0 to 1), bloom, anisotropy (0 off, 2, 4 or 8), \
         guiscale (0 auto, 1-3), smoothcamera, lightpollution (1 none .. 9 city centre, the Bortle scale; eased in), \
         chunkfade (seconds a section of the world takes to fade in where it first shows, 0 to 2 in steps of 0.05, 0 \
         none), language (en_US, ru_RU).",
        |h, a, out| {
            if a.has_next() {
                let name = a.next("name")?;
                let value = a.next("value")?;
                a.end()?;
                set_option(h, a, &name, &value)?;
            }
            let o = &h.client.play.options;
            out!(
                out,
                "music {}, sound {}, sensitivity {}, invertmouse {}, renderdistance {}, viewbobbing {}, anaglyph {}",
                fmt2(o.music as f64),
                fmt2(o.sound as f64),
                fmt2(o.sensitivity as f64),
                o.invert_y_mouse,
                o.view_distance,
                o.bob_view,
                o.anaglyph3d
            );
            out!(
                out,
                "framerate {}, vsync {}, difficulty {}, graphics {}, ao {}, brightness {}, bloom {}, anisotropy {}, guiscale \
                 {}, smoothcamera {}",
                o.fps_limit,
                o.vsync,
                o.difficulty,
                if o.fancy_graphics { "fancy" } else { "fast" },
                o.ambient_occlusion,
                fmt2(o.gamma as f64),
                o.bloom,
                if o.anisotropy == 0 { 0 } else { 1 << o.anisotropy },
                o.gui_scale,
                o.smooth_camera
            );
            out!(out, "lightpollution {}, chunkfade {}", o.light_pollution, fmt2(o.chunk_fade as f64));
            done()
        },
    );
    r.add(
        "chunkfade",
        "[hold | release | restart [<progress> [<x y z>]]]",
        "How the world's sections fade in where they first show (the chunkfade option sets how long that takes): how \
         many in the view are fading and how far in they have got. 'hold' stops the clock fades go by, every fade where \
         it is (screenshots then keep them as they are, rather than showing them done); 'release' lets it run on; \
         'restart' starts every section built in the view fading in again, as far on as progress (0 to 1 of the fade's \
         time, default 0) says, as if just built there; or, given a block, only the section holding it.",
        chunk_fade,
    );
    r.add(
        "target",
        "",
        "What the crosshair is on: a block (with the face) or an entity, as the game's own picking sees it.",
        |h, a, out| {
            a.end()?;
            h.require_level()?;
            h.client.play.pick(1.0);
            out.line(crate::player_commands::describe_target(h, "")?);
            done()
        },
    );
}

fn camera(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    let action = a.next_or("info").to_lowercase();
    match action.as_str() {
        "info" => a.end()?,
        "player" => {
            a.end()?;
            h.camera_to_player();
        }
        "set" => {
            let p = a.next_pos()?;
            let yaw = a.next_float("yaw")?;
            let pitch = a.next_float("pitch")?;
            a.end()?;
            h.place_camera(p[0], p[1], p[2], yaw, pitch)?;
        }
        "lookat" => {
            let p = a.next_pos()?;
            let t = a.next_pos()?;
            a.end()?;
            let [yaw, pitch] = look_angles(p[0], p[1], p[2], t[0], t[1], t[2]);
            h.place_camera(p[0], p[1], p[2], yaw, pitch)?;
        }
        "orbit" => {
            let c = a.next_pos()?;
            let distance = a.next_double("distance")?;
            let yaw = a.next_float("yaw")?;
            let pitch = a.next_float("pitch")?;
            a.end()?;
            let v = view_vector(yaw, pitch);
            h.place_camera(c[0] - v[0] * distance, c[1] - v[1] * distance, c[2] - v[2] * distance, yaw, pitch)?;
        }
        "move" | "turn" => {
            let [mut x, mut y, mut z, yaw, pitch] = h.view_pose()?;
            let (mut yaw, mut pitch) = (yaw as f32, pitch as f32);
            if action == "move" {
                x += a.next_double("dx")?;
                y += a.next_double("dy")?;
                z += a.next_double("dz")?;
            } else {
                yaw += a.next_float("dyaw")?;
                pitch += a.next_float("dpitch")?;
            }
            a.end()?;
            h.place_camera(x, y, z, yaw, pitch)?;
        }
        _ => return Err(a.bad("camera action", &action)),
    }
    let Ok([x, y, z, yaw, pitch]) = h.view_pose() else {
        out.line("no camera (no world)");
        return done();
    };
    let fov = h.client.drawing().game_renderer.fov_override;
    out!(
        out,
        "camera {}: eye {} {} {}, yaw {}, pitch {}, fov {}{}",
        if h.is_camera_detached() { "free" } else { "player" },
        fmt2(x),
        fmt2(y),
        fmt2(z),
        fmt_fixed(yaw, 1),
        fmt_fixed(pitch, 1),
        if fov > 0.0 { fmt2(fov as f64) } else { "default (70)".into() },
        if h.client.play.options.third_person_view { ", third person" } else { "" }
    );
    if h.is_camera_detached()
        && let Some(p) = h.client.play.player_ref()
    {
        let (dx, dz) = (x - p.x, z - p.z);
        if dx * dx + dz * dz > 160.0 * 160.0 {
            out.line("warning: more than 160 blocks from the player; chunks there may not be loaded or ticking");
        }
    }
    done()
}

fn chunk_fade(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    h.require_level()?;
    if a.has_next() {
        let what = a.next("what")?;
        let seconds = h.client.play.options.chunk_fade;
        let terrain = h.client.drawing_mut().renderer.terrain_mut();
        match what.as_str() {
            "hold" => {
                a.end()?;
                terrain.hold_fades(true);
            }
            "release" => {
                a.end()?;
                terrain.hold_fades(false);
            }
            "restart" => {
                let progress = if a.has_next() { a.next_float("progress")? } else { 0.0 };
                let at = if a.has_next() { Some(a.next_block_pos()?) } else { None };
                a.end()?;
                if !(0.0..=1.0).contains(&progress) {
                    return Err(a.bad("progress (0 to 1)", &pc_core::java::float_to_string(progress)));
                }
                // The fade's time as the option has it now, in case no frame has read it since it changed.
                let terrain = h.client.drawing_mut().renderer.terrain_mut();
                terrain.advance_fades(seconds);
                let count = match at {
                    Some(p) => terrain.restart_fades(progress, true, p[0], p[1], p[2]),
                    None => terrain.restart_fades(progress, false, 0, 0, 0),
                };
                out!(out, "{count} sections fading in again");
            }
            _ => return Err(a.bad("hold, release or restart", &what)),
        }
    } else {
        a.end()?;
    }
    out.line(h.client.drawing().renderer.terrain().describe_fades());
    done()
}

/// `toggleTo`: a two-way option turned to `value`.
fn toggle_to(o: &mut Options, option: GameOption, value: bool) {
    if o.get_boolean_value(option) != value {
        o.toggle(option, 1);
    }
}

fn unit(a: &Args, name: &str, value: &str) -> HResult<f32> {
    let v = parse_java_double(value).ok_or_else(|| a.bad(&format!("{name} (0 to 1)"), value))? as f32;
    Ok(v.min(1.0).max(0.0))
}

fn range(a: &Args, name: &str, value: &str, min: i32, max: i32) -> HResult<i32> {
    match parse_java_int(value) {
        Some(v) if (min..=max).contains(&v) => Ok(v),
        _ => Err(a.bad(&format!("{name} ({min} to {max})"), value)),
    }
}

/// `option <name> <value>`.
pub fn set_option(h: &mut TestHarness, a: &Args, name: &str, value: &str) -> HResult<()> {
    let play = &mut h.client.play;
    let o = &mut play.options;
    match registries::key(name).as_str() {
        "music" => o.set(GameOption::Music, unit(a, name, value)?),
        "sound" => o.set(GameOption::Sound, unit(a, name, value)?),
        "sensitivity" => o.set(GameOption::Sensitivity, unit(a, name, value)?),
        "invertmouse" => toggle_to(o, GameOption::InvertMouse, a.parse_bool(value, name)?),
        "viewbobbing" | "bobview" => toggle_to(o, GameOption::ViewBobbing, a.parse_bool(value, name)?),
        "anaglyph" => toggle_to(o, GameOption::Anaglyph, a.parse_bool(value, name)?),
        "ao" | "ambientocclusion" | "smoothlighting" => {
            toggle_to(o, GameOption::AmbientOcclusion, a.parse_bool(value, name)?)
        }
        "brightness" | "gamma" => o.set(GameOption::Gamma, unit(a, name, value)?),
        "bloom" => toggle_to(o, GameOption::Bloom, a.parse_bool(value, name)?),
        "vsync" => toggle_to(o, GameOption::Vsync, a.parse_bool(value, name)?),
        "anisotropy" | "anisotropicfiltering" => {
            let bit = match value {
                "0" | "off" => 0,
                "2" => 1,
                "4" => 2,
                "8" => 3,
                _ => return Err(a.bad("anisotropy (0 or off, 2, 4 or 8)", value)),
            };
            if o.anisotropy != bit {
                o.toggle(GameOption::Anisotropy, (bit - o.anisotropy + 4) % 4);
            }
        }
        "graphics" => {
            let fancy = if value.eq_ignore_ascii_case("fancy") {
                true
            } else if value.eq_ignore_ascii_case("fast") {
                false
            } else {
                return Err(a.bad("graphics (fancy or fast)", value));
            };
            if o.fancy_graphics != fancy {
                o.toggle(GameOption::Graphics, 1);
            }
        }
        "renderdistance" | "viewdistance" => {
            let v = range(a, name, value, 0, 3)?;
            let step = v - o.view_distance;
            o.toggle(GameOption::RenderDistance, step);
        }
        "guiscale" => {
            let v = range(a, name, value, 0, 3)?;
            let step = v - o.gui_scale;
            o.toggle(GameOption::GuiScale, step);
            if play.screen.is_some() {
                let (w, ht) = (play.width, play.height);
                play.resize(w, ht);
            }
        }
        "framerate" | "fpslimit" => {
            o.fps_limit = range(a, name, value, 0, 2)?;
            o.save();
        }
        "difficulty" => {
            let v = range(a, name, value, 0, 3)?;
            let step = v - o.difficulty;
            o.toggle(GameOption::Difficulty, step);
            let d = o.difficulty;
            h.set_difficulty(d);
        }
        "smoothcamera" => o.smooth_camera = a.parse_bool(value, name)?,
        "lightpollution" | "bortle" => {
            let v = range(a, name, value, 1, 9)?;
            o.set(GameOption::LightPollution, (v - 1) as f32 / 8.0);
            o.save();
        }
        "chunkfade" => {
            let seconds = parse_java_double(value).map(|v| v as f32);
            let Some(seconds) = seconds.filter(|s| (0.0..=2.0).contains(s)) else {
                return Err(a.bad("chunkfade (0 to 2 seconds)", value));
            };
            o.set(GameOption::ChunkFade, seconds / 2.0);
            o.save();
        }
        "language" => {
            // As the language screen does it; the open screen is laid out again in the new language.
            if !play.i18n.language.has_language(value) {
                let codes: Vec<&str> = play.i18n.language.get_languages().iter().map(|(c, _)| c.as_str()).collect();
                return Err(HarnessException(format!("Unknown language '{value}'; there are [{}]", codes.join(", "))));
            }
            play.i18n.language.set_language(value);
            play.options.language = play.i18n.language.get_language().to_string();
            play.options.save();
            if play.screen.is_some() {
                let (w, ht) = (play.width, play.height);
                play.resize(w, ht);
            }
        }
        _ => return Err(HarnessException(format!("Unknown option '{name}'; 'help option' lists them"))),
    }
    Ok(())
}

/// The current value of every option that `option` sets, by the names and in the form it takes them back.
pub fn option_values(o: &Options) -> Vec<(&'static str, String)> {
    use pc_core::java::float_to_string as f;
    vec![
        ("music", f(o.music)),
        ("sound", f(o.sound)),
        ("sensitivity", f(o.sensitivity)),
        ("invertmouse", o.invert_y_mouse.to_string()),
        ("renderdistance", o.view_distance.to_string()),
        ("viewbobbing", o.bob_view.to_string()),
        ("anaglyph", o.anaglyph3d.to_string()),
        ("framerate", o.fps_limit.to_string()),
        ("vsync", o.vsync.to_string()),
        ("difficulty", o.difficulty.to_string()),
        ("graphics", if o.fancy_graphics { "fancy" } else { "fast" }.to_string()),
        ("ao", o.ambient_occlusion.to_string()),
        ("brightness", f(o.gamma)),
        ("bloom", o.bloom.to_string()),
        ("anisotropy", (if o.anisotropy == 0 { 0 } else { 1 << o.anisotropy }).to_string()),
        ("guiscale", o.gui_scale.to_string()),
        ("smoothcamera", o.smooth_camera.to_string()),
        ("lightpollution", o.light_pollution.to_string()),
        ("chunkfade", f(o.chunk_fade)),
        ("language", o.language.clone()),
    ]
}

/// Sets options back to values taken by [`option_values`], the same way the `option` command sets them.
pub fn restore_options(h: &mut TestHarness, values: &[(&'static str, String)]) -> HResult<()> {
    let a = Args::parse("", &NoContext)?;
    for (name, value) in values {
        set_option(h, &a, name, value)?;
    }
    Ok(())
}
