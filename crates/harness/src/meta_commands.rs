//! Help, variables, waiting, scripts, status and quitting (Java: `MetaCommands`).

use crate::args::Args;
use crate::command_registry::CommandRegistry;
use crate::harness_command::{Busy, CommandResult, done, pending};
use crate::harness_exception::{HResult, HarnessException};
use crate::reply::Reply;
use crate::script_pending::{Line, ScriptPending};
use crate::test_harness::TestHarness;
use crate::{gui_commands, out, registries};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub fn register(r: &mut CommandRegistry) {
    r.group("general");
    r.add("help", "[command]", "List the commands, or show one command's usage and help.", help);
    r.add("echo", "<text...>", "Print text (variables are substituted).", |_, a, out| {
        out.line(a.rest());
        done()
    });
    r.add("set", "<name> <value...>", "Set a variable, used later as $name.", |h, a, _| {
        let name = a.next("name")?;
        let mut chars = name.chars();
        let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            return Err(a.bad("variable name", &name));
        }
        let value = a.rest();
        h.set_variable(&name, &value);
        done()
    });
    r.add("vars", "", "List the variables.", |h, a, out| {
        a.end()?;
        let sorted: BTreeMap<&String, &String> = h.variables().iter().collect();
        for (k, v) in sorted {
            out!(out, "{k} = {v}");
        }
        out.line("(also $px $py $pz: the player's feet block; $ox $oy $oz: the origin)");
        done()
    });
    r.add(
        "origin",
        "[here | <x> <y> <z>]",
        "Show or set the point that ~ coordinates are relative to; 'here' is the player's feet.",
        |h, a, out| {
            if a.accept("here") {
                h.player_id()?;
                h.set_origin_to_player();
            } else if a.has_next() {
                let p = a.next_block_pos()?;
                h.set_origin(p[0], p[1], p[2]);
            }
            a.end()?;
            let o = h.origin();
            out!(out, "origin {} {} {}", o[0], o[1], o[2]);
            done()
        },
    );
    r.add("wait", "<ticks>", "Let the game run for a number of ticks (20 per second).", |h, a, _| {
        let n = a.next_int("ticks")?;
        a.end()?;
        let until = h.ticks as i64 + n as i64;
        pending(move |hh: &mut TestHarness, _: &mut Reply| Ok(hh.ticks as i64 >= until))
    });
    r.add("waitframes", "<frames>", "Let the game render a number of frames.", |h, a, _| {
        let n = a.next_int("frames")?;
        a.end()?;
        let until = h.frames as i64 + n as i64;
        pending(Busy(move |hh: &mut TestHarness, _: &mut Reply| Ok(hh.frames as i64 >= until)))
    });
    r.add("sleep", "<milliseconds>", "Wait for real time to pass, whatever the game is doing.", |_, a, _| {
        let ms = a.next_int("milliseconds")?;
        a.end()?;
        let until = Instant::now() + Duration::from_millis(ms.max(0) as u64);
        pending(move |_: &mut TestHarness, _: &mut Reply| Ok(Instant::now() >= until))
    });
    r.add(
        "run",
        "<script>",
        "Run a script file: one command per line, # comments, 'include <file>' inlines another script. Fails if any \
         line fails.",
        |h, a, _| {
            let path = a.next("script")?;
            a.end()?;
            let mut file = PathBuf::from(&path);
            if !file.is_absolute()
                && let Some(dir) = &h.current_script_dir
            {
                file = dir.join(&path);
            }
            let file = absolute(&file);
            let mut lines = Vec::new();
            load(&file, &mut lines, 0)?;
            pending(ScriptPending::new(file, lines, h.config.fail_fast))
        },
    );
    r.add(
        "reset",
        "",
        "Start over as the harness started: a fresh world, the camera on the player, the default view, options and \
         render size, time of day noon and held, clear weather, nothing frozen, pinned or held down, and only the \
         built-in variables. Begin each suite with it so suites do not depend on each other.",
        |h, a, out| {
            a.end()?;
            h.reset()?;
            let world = if h.client.play.level.is_some() {
                h.get_variable("world").unwrap_or_else(|| "null".into())
            } else {
                "none (title screen)".into()
            };
            let o = h.origin();
            out!(out, "reset: world {world}, origin {} {} {}", o[0], o[1], o[2]);
            done()
        },
    );
    r.add("status", "", "Frame and tick counters, render size, world, screen, camera and pending chunk work.", status);
    r.add(
        "list",
        "<blocks|items|entities|mobs|paintings|screens|commands>",
        "List the names the other commands accept.",
        list,
    );
    r.add(
        "quit|exit",
        "[exit-code]",
        "Stop the game (saving the world) and exit with the code, default 0.",
        |h, a, _| {
            let code = if a.has_next() { a.next_int("exit-code")? } else { 0 };
            a.end()?;
            h.set_exit_code(code);
            h.client.stop();
            done()
        },
    );
}

fn help(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    if a.has_next() {
        let name = a.next("command")?;
        let Some(e) = h.commands.get(&name) else {
            return Err(HarnessException(format!("Unknown command '{name}'")));
        };
        out.line(&e.usage);
        out!(out, "  {}", e.help);
        return done();
    }
    let mut lines = Vec::new();
    for (group, entries) in h.commands.groups() {
        lines.push(format!("[{group}]"));
        for e in entries {
            lines.push(format!("  {}", e.usage));
            lines.push(format!("      {}", e.help));
        }
    }
    for line in lines {
        out.line(line);
    }
    out.line(
        "Coordinates accept ~ and ~n (relative to the origin). $name inserts a variable; $last is the last spawned \
         entity.",
    );
    done()
}

fn status(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    a.end()?;
    out!(out, "frames {}, ticks {}, {}", h.frames, h.ticks, h.client.drawing().fps_string);
    let where_ = if h.is_offscreen() { "offscreen" } else { "in a window" };
    out!(out, "render {}x{} {where_}", h.client.play.width, h.client.play.height);
    out!(out, "screen {}", gui_commands::describe_screen(&h.client.play));
    if h.client.play.level.is_some() && h.server.is_running() {
        let (name, entities, pending_light) = h.with_server_level(|l| {
            (l.info.level_name.clone(), l.entities.order.len(), l.get_pending_light_updates())
        })?;
        let renderer = &h.client.drawing().renderer;
        out!(
            out,
            "world {name}, time {}{}, {entities} entities, {} dirty chunks ({} in view), {pending_light} light updates \
             queued",
            h.get_day_time(),
            if h.time_frozen { " (frozen)" } else { "" },
            renderer.count_dirty_chunks(false),
            renderer.count_dirty_chunks(true),
        );
        out!(
            out,
            "world ticking {}, mob spawning {}",
            if h.world_frozen { "frozen" } else { "on" },
            if h.mob_spawning { "on" } else { "off" }
        );
        out!(out, "camera {}", if h.is_camera_detached() { "free" } else { "player" });
    } else {
        out.line("no world loaded");
    }
    out!(out, "chunk updates this second: {}", h.chunk_updates_last_second());
    done()
}

fn list(h: &mut TestHarness, a: &mut Args, out: &mut Reply) -> CommandResult {
    let what = a.next("what")?.to_lowercase();
    a.end()?;
    let mut n = 0;
    match what.as_str() {
        "blocks" => {
            for id in 1..256 {
                if pc_world::block::blocks().get(id).is_some() {
                    out!(out, "{id:>3} {}", registries::block_name(id));
                    n += 1;
                }
            }
        }
        "items" => {
            for id in 256..pc_world::item::registry::ItemRegistry::SIZE as i32 {
                if pc_world::item::items().get(id).is_some() {
                    let stack = pc_world::item::ItemStack::new(id, 1, 0);
                    out!(out, "{id:>4} {}", registries::item_type_name(&stack));
                    n += 1;
                }
            }
            out.line("(every block is an item too, by its block name)");
        }
        "entities" => {
            for t in registries::entity_types() {
                out.line(t);
                n += 1;
            }
        }
        "mobs" => {
            for t in registries::mob_types() {
                out.line(t);
                n += 1;
            }
        }
        "paintings" | "motives" => {
            for m in pc_world::entity::painting::MOTIVES.iter() {
                out!(out, "{} ({}x{} blocks)", m.name, m.w / 16, m.h / 16);
                n += 1;
            }
        }
        "screens" => {
            out.line(gui_commands::SCREENS);
            return done();
        }
        "commands" => {
            let names: Vec<String> =
                h.commands.groups().flat_map(|(_, entries)| entries.into_iter().map(|e| e.name.clone())).collect();
            for name in names {
                out.line(name);
                n += 1;
            }
        }
        _ => return Err(a.bad("list (blocks, items, entities, mobs, paintings, screens or commands)", &what)),
    }
    out!(out, "{n} {what}");
    done()
}

/// A path made absolute against the working folder, as Java's `getAbsoluteFile`.
pub fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Reads a script's lines, inlining the scripts it includes.
pub fn load(file: &Path, lines: &mut Vec<Line>, depth: usize) -> HResult<()> {
    if depth > 16 {
        return Err(HarnessException(format!("Scripts include each other too deeply at {}", file.display())));
    }
    if !file.is_file() {
        return Err(HarnessException(format!("No script at {}", file.display())));
    }
    let text = std::fs::read_to_string(file).map_err(|e| HarnessException(format!("java.io.IOException: {e}")))?;
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim_matches(|c: char| c <= ' ');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("include ") {
            let mut path = rest.trim_matches(|c: char| c <= ' ');
            if path.len() >= 2 && path.starts_with('"') && path.ends_with('"') {
                path = &path[1..path.len() - 1];
            }
            let mut included = PathBuf::from(path);
            if !included.is_absolute() {
                included = file.parent().map(|p| p.join(path)).unwrap_or(included);
            }
            load(&absolute(&included), lines, depth + 1)?;
        } else {
            lines.push(Line { file: file.to_path_buf(), number: i + 1, text: line.to_string() });
        }
    }
    Ok(())
}
