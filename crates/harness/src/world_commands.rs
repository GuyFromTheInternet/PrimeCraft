//! The world itself: creating and saving it, dimension, time, weather, ticking and spawning (Java: `WorldCommands`).

use crate::args::{Args, parse_java_long};
use crate::command_registry::CommandRegistry;
use crate::harness_command::{CommandResult, done, pending};
use crate::harness_exception::{HResult, HarnessException};
use crate::reply::Reply;
use crate::test_harness::TestHarness;
use crate::{fmt2, out};
use pc_world::dimension::DimensionKind;

const DIFFICULTIES: [&str; 4] = ["peaceful", "easy", "normal", "hard"];

/// A value of the atmosphere for `atmosphere info`: as it stands, and whether the harness is holding it.
fn forced(forced: f32, value: f32) -> String {
    if forced >= 0.0 { format!("{} (held)", fmt2(forced as f64)) } else { fmt2(value as f64) }
}

/// Ticks into the day for a named time of day.
pub fn time_of_day(a: &Args, name: &str) -> HResult<i64> {
    Ok(match name.to_lowercase().as_str() {
        "sunrise" | "dawn" => 23000,
        "day" | "morning" => 1000,
        "noon" => 6000,
        "sunset" | "dusk" => 12000,
        "night" => 14000,
        "midnight" => 18000,
        _ => return Err(a.bad("time of day (sunrise, day, noon, sunset, night, midnight) or a number of ticks", name)),
    })
}

/// The first clock time at or after `now` that is `time_of_day` ticks into a day.
pub fn next_time(now: i64, time_of_day: i64) -> i64 {
    let time = now - now % 24000 + time_of_day;
    if time < now { time + 24000 } else { time }
}

pub fn describe_time_of_day(t: i64) -> &'static str {
    if !(1000..23000).contains(&t) {
        "sunrise"
    } else if t < 5000 {
        "morning"
    } else if t < 7000 {
        "noon"
    } else if t < 11500 {
        "afternoon"
    } else if t < 13500 {
        "sunset"
    } else if t < 16000 {
        "evening"
    } else if t < 20000 {
        "midnight"
    } else {
        "late night"
    }
}

/// The dimension's class name, as Java printed it.
fn dimension_class(kind: &DimensionKind) -> &'static str {
    match kind {
        DimensionKind::Normal => "NormalDimension",
        DimensionKind::Hell => "HellDimension",
        DimensionKind::Sky => "SkyDimension",
        DimensionKind::Flat(_) => "FlatDimension",
    }
}

pub fn register(r: &mut CommandRegistry) {
    r.group("world");
    r.add(
        "world",
        "[info | new [name] [seed] [flat|normal] [layers=<spec>] [keep] | save | dimension [nether|overworld]]",
        "Show the world, or start a new one (deleted first unless 'keep'): flat by default, layers like \
         1*7,59*1,3*3,1*2 meaning count*block id from the bottom (bedrock, stone, dirt, grass). 'dimension' travels to \
         the Nether and back.",
        world,
    );
    r.add(
        "time",
        "[set <ticks|sunrise|day|noon|sunset|night|midnight> | add <ticks> | freeze <on|off>]",
        "Show or change the time of day. It is frozen by default: the sun, sky and daylight hold still so shots match, \
         while the world clock that block updates, growth and redstone run on keeps going. Unfrozen, 'set' moves the \
         clock (named times forward to the next one), and turning the freeze off moves the clock forward to the time \
         shown.",
        time,
    );
    r.add(
        "clouds",
        "[on|off]",
        "Show whether clouds are drawn, or turn them on or off; 'reset' turns them back on.",
        |h, a, out| {
            if a.has_next() {
                h.clouds_hidden = !a.next_bool("on or off")?;
                a.end()?;
            }
            out!(out, "clouds {}", if h.clouds_hidden { "off" } else { "on" });
            done()
        },
    );
    r.add("weather", "[clear|rain|thunder]", "Show or set the weather; it then stays that way.", |h, a, out| {
        h.require_level()?;
        if a.has_next() {
            let w = a.next("weather")?.to_lowercase();
            a.end()?;
            match w.as_str() {
                "clear" => h.set_weather(false, false),
                "rain" | "snow" => h.set_weather(true, false),
                "thunder" | "storm" => h.set_weather(true, true),
                _ => return Err(a.bad("weather (clear, rain or thunder)", &w)),
            }
        }
        let (thunder, rain) = h.with_server_level(|l| (l.is_thundering(), l.is_raining()))?;
        out!(
            out,
            "weather {}",
            if thunder {
                "thunder"
            } else if rain {
                "rain"
            } else {
                "clear"
            }
        );
        done()
    });
    r.add(
        "atmosphere",
        "[mist|aurora|wetness <0-1|auto> | meteor [seed] [progress] | reset]",
        "Show the weather and the sky, or hold part of it still for pictures: the morning mist, the aurora, how wet the \
         world still is after rain (the rainbow comes out as it dries), or a shooting star stopped part of its way \
         across the night sky (seed picks which, progress 0 to 1 how far along). 'reset' leaves them all to the \
         weather.",
        atmosphere,
    );
    r.add(
        "freeze",
        "<on|off>",
        "Stop the world: no entity movement or AI, block ticks, fluids, fire or particles. Rendering, commands and \
         'step' still work. Freezing starts the animated textures (water, lava, fire, portals) over from the same frame \
         and settles the weather and light at once, so frozen pictures match between runs however long the world ran \
         before.",
        |h, a, out| {
            let on = a.next_bool("on/off")?;
            a.end()?;
            if on && !h.world_frozen {
                // What a frozen world shows must not hang on when it froze: the animated textures start over from
                // the same frame, and the weather and light settle now, as every frozen tick settles them.
                h.restart_animations();
                h.client.settle_atmosphere();
            }
            h.world_frozen = on;
            h.step_ticks = 0;
            out!(out, "world {}", if h.world_frozen { "frozen" } else { "running" });
            done()
        },
    );
    r.add(
        "step",
        "[ticks]",
        "Run a frozen world for a number of ticks (default 1), then freeze it again. In a running world, just waits.",
        |h, a, _| {
            let n = if a.has_next() { a.next_int("ticks")? } else { 1 };
            a.end()?;
            if n < 1 {
                return Err(HarnessException::new("Step at least one tick"));
            }
            if h.world_frozen {
                h.step_ticks = n;
                return pending(|hh: &mut TestHarness, _: &mut Reply| Ok(hh.step_ticks <= 0 || !hh.world_frozen));
            }
            let until = h.ticks + n as u64;
            pending(move |hh: &mut TestHarness, _: &mut Reply| Ok(hh.ticks >= until))
        },
    );
    r.add(
        "spawning",
        "<on|off>",
        "Natural mob spawning (off by default, so only what tests spawn is there).",
        |h, a, _| {
            h.mob_spawning = a.next_bool("on/off")?;
            a.end()?;
            done()
        },
    );
    r.add(
        "difficulty",
        "[peaceful|easy|normal|hard|0-3]",
        "Show or set the difficulty. Peaceful removes hostile mobs as soon as they tick.",
        |h, a, out| {
            if a.has_next() {
                let v = a.next("difficulty")?.to_lowercase();
                a.end()?;
                let d =
                    DIFFICULTIES.iter().enumerate().rev().find(|(i, n)| **n == v || i.to_string() == v).map(|(i, _)| i);
                let Some(d) = d else { return Err(a.bad("difficulty", &v)) };
                h.client.play.options.difficulty = d as i32;
                h.client.play.options.save();
                h.set_difficulty(d as i32);
            }
            let d = h.client.play.options.difficulty.clamp(0, 3) as usize;
            out!(out, "difficulty {}", DIFFICULTIES[d]);
            done()
        },
    );
    r.add("toasts", "<on|off>", "Show achievement pop-ups (off by default so they never cover a shot).", |h, a, _| {
        h.toasts = a.next_bool("on/off")?;
        a.end()?;
        done()
    });
}

fn world(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    let action = a.next_or("info").to_lowercase();
    match action.as_str() {
        "info" => a.end()?,
        "new" => {
            let mut flat = h.config.flat;
            if a.flag("flat") {
                flat = true;
            }
            if a.flag("normal") {
                flat = false;
            }
            let keep = a.flag("keep");
            let layers = a.option("layers");
            let name = if a.has_next() { a.next("name")? } else { h.config.world_name.clone() };
            let mut seed = h.config.seed;
            if a.has_next() {
                let s = a.next("seed")?;
                // Text seeds work the way the create-world screen treats them.
                seed = parse_java_long(&s).unwrap_or_else(|| pc_core::java::string_hash(&s) as i64);
            }
            a.end()?;
            let layers = layers.unwrap_or_else(|| h.config.flat_layers.clone());
            h.create_world(&name, seed, flat, &layers, !keep)?;
        }
        "save" => {
            a.end()?;
            h.require_level()?;
            if let Some(mut s) = h.server.get() {
                s.save_levels(true);
            }
            out.line("saved");
        }
        "dimension" => {
            let where_ = a.next_or("toggle").to_lowercase();
            a.end()?;
            let current = h.player_dimension()?;
            let wanted = match where_.as_str() {
                "toggle" => {
                    if current == -1 {
                        0
                    } else {
                        -1
                    }
                }
                "nether" | "hell" | "-1" => -1,
                "overworld" | "0" => 0,
                _ => return Err(a.bad("dimension (nether or overworld)", &where_)),
            };
            if wanted != current {
                h.unpin_all();
                h.camera_to_player();
                h.toggle_dimension()?;
                h.apply_day_time();
                h.set_origin_to_player();
            }
        }
        _ => return Err(a.bad("world action", &action)),
    }
    info(h, out)?;
    done()
}

fn time(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    h.require_level()?;
    let clock = h.with_server_level(|l| l.get_time())?;
    let action = a.next_or("info").to_lowercase();
    match action.as_str() {
        "info" => a.end()?,
        "set" => {
            let v = a.next("time")?;
            a.end()?;
            let ticks = parse_java_long(&v);
            if h.time_frozen {
                h.frozen_day_time = match ticks {
                    Some(t) => t,
                    None => time_of_day(a, &v)?,
                };
            } else {
                let t = match ticks {
                    Some(t) => t,
                    None => next_time(clock, time_of_day(a, &v)?),
                };
                h.set_time(t);
            }
        }
        "add" => {
            let ticks = a.next_int("ticks")? as i64;
            a.end()?;
            if h.time_frozen {
                h.frozen_day_time += ticks;
            } else {
                h.set_time(clock + ticks);
            }
        }
        "freeze" => {
            let on = a.next_bool("on/off")?;
            a.end()?;
            if on && !h.time_frozen {
                h.frozen_day_time = clock;
            } else if !on && h.time_frozen {
                // Carry on from the time shown; the clock only ever moves forward, so pending block updates stay in
                // order.
                h.set_time(next_time(clock, h.frozen_day_time % 24000));
            }
            h.time_frozen = on;
        }
        _ => return Err(a.bad("time action", &action)),
    }
    h.apply_day_time();
    let (darken, clock) = h.with_server_level(|l| {
        l.sky_darken = pc_server::server_level::sky_darken(l, 1.0);
        (l.sky_darken, l.get_time())
    })?;
    let shown = h.get_day_time();
    out!(
        out,
        "time of day {} ({}){}, sky darkness {darken}; world clock {clock} (day {})",
        shown % 24000,
        describe_time_of_day(shown % 24000),
        if h.time_frozen { ", frozen" } else { "" },
        clock / 24000
    );
    done()
}

fn atmosphere(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    let action = a.next_or("info").to_lowercase();
    match action.as_str() {
        "info" => a.end()?,
        "mist" | "aurora" | "wetness" => {
            let what = format!("{action} (0 to 1, or auto)");
            let v = a.next(&what)?;
            a.end()?;
            let value = if v.eq_ignore_ascii_case("auto") {
                -1.0
            } else {
                let value = crate::args::parse_java_double(&v).map(|d| d as f32).ok_or_else(|| a.bad(&what, &v))?;
                if !(0.0..=1.0).contains(&value) {
                    return Err(a.bad(&what, &v));
                }
                value
            };
            let atm = &mut h.client.drawing_mut().game_renderer.atmosphere;
            match action.as_str() {
                "mist" => atm.forced_mist = value,
                "aurora" => atm.forced_aurora = value,
                _ => atm.forced_wetness = value,
            }
            atm.apply_forced();
        }
        "meteor" => {
            let seed = if a.has_next() { a.next_int("seed")? as i64 } else { 1 };
            let progress = if a.has_next() { a.next_float("progress")? } else { 0.5 };
            a.end()?;
            if !(0.0..=1.0).contains(&progress) {
                return Err(HarnessException::new("Progress runs from 0 to 1"));
            }
            let star = h.client.drawing_mut().game_renderer.atmosphere.add_shooting_star(seed, progress);
            // Where its head is, as a camera yaw and pitch, to point a picture at it.
            let age = star.age as f32;
            let (x, y, z) = (star.x + star.dx * age, star.y + star.dy * age, star.z + star.dz * age);
            let yaw = (-(x as f64)).atan2(z as f64).to_degrees();
            let pitch = -(y as f64).atan2(((x * x + z * z) as f64).sqrt()).to_degrees();
            out!(out, "shooting star at yaw {}, pitch {}", crate::fmt_fixed(yaw, 1), crate::fmt_fixed(pitch, 1));
        }
        "reset" => {
            a.end()?;
            h.client.drawing_mut().game_renderer.atmosphere.clear_forced();
        }
        _ => return Err(a.bad("atmosphere action (info, mist, aurora, wetness, meteor or reset)", &action)),
    }
    let atm = &h.client.drawing().game_renderer.atmosphere;
    out!(
        out,
        "mist {}, aurora {}, wetness {}, rainbow {}, moon phase {}, wind {}, sky darkness {}, shooting stars {}",
        forced(atm.forced_mist, atm.mist),
        forced(atm.forced_aurora, atm.aurora),
        forced(atm.forced_wetness, atm.get_wetness()),
        fmt2(atm.rainbow as f64),
        atm.moon_phase,
        fmt2(atm.wind_strength as f64),
        crate::fmt_fixed(atm.sky_darken as f64, 1),
        atm.get_shooting_stars().len()
    );
    done()
}

/// `world info`'s lines.
pub fn info(h: &mut TestHarness, out: &mut Reply) -> HResult<()> {
    h.require_level()?;
    let (flat, _) = h.world_flat();
    let s = h.server.get().ok_or_else(|| HarnessException::new("No world is loaded; use 'world new'"))?;
    let li = h.level_index_of(&s);
    let sl = &s.levels[li];
    let level = &sl.level;
    let info = &level.info;
    out!(
        out,
        "world {}, seed {}, {}, dimension {}",
        info.level_name,
        level.get_seed(),
        if flat { "flat overworld" } else { "normal overworld" },
        dimension_class(&level.dimension.kind)
    );
    out!(
        out,
        "time of day {}{}, clock {}, weather {}, difficulty {}, ticking {}, mob spawning {}",
        h.get_day_time() % 24000,
        if h.time_frozen { " (frozen)" } else { "" },
        level.get_time(),
        if level.is_thundering() {
            "thunder"
        } else if level.is_raining() {
            "rain"
        } else {
            "clear"
        },
        DIFFICULTIES[h.client.play.options.difficulty.clamp(0, 3) as usize],
        if h.world_frozen { "frozen" } else { "on" },
        if h.mob_spawning { "on" } else { "off" }
    );
    out!(
        out,
        "spawn point {} {} {}, {} entities, {} tile entities, {} light updates queued",
        info.x_spawn,
        info.y_spawn,
        info.z_spawn,
        level.entities.order.len(),
        level.tile_entity_list.len(),
        level.get_pending_light_updates()
    );
    out!(out, "chunks: {}", sl.cache.gather_stats(level));
    drop(s);
    let o = h.origin();
    out!(out, "origin {} {} {}", o[0], o[1], o[2]);
    Ok(())
}
