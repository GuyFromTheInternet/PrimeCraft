//! Benchmarks and checks for the world simulation itself, apart from drawing (Java: `TickBenchCommands`).
//!
//! `tickbench` runs the server's level ticks back to back on the game thread, as b1.7.3's single-player game ran them
//! (entities, then the level's own tick), with the light after each, and reports the time per tick. `worldhash` hashes
//! what the simulation computed, byte for byte as the Java harness hashed it (WP11's `world_hash`): the same script
//! from the same seed in exact runs gives the same hash in both games.

use crate::args::parse_java_int;
use crate::command_registry::CommandRegistry;
use crate::fmt_fixed;
use crate::harness_command::done;
use crate::harness_exception::{HResult, HarnessException};
use crate::test_harness::TestHarness;
use std::time::Instant;

pub fn register(r: &mut CommandRegistry) {
    r.group("benchmark");
    r.add(
        "tickbench",
        "[name] [ticks=<n>] [warmup=<n>] [light=frame|drain|none]",
        "Run world ticks back to back with nothing drawn and report the milliseconds per tick (mean, p50, p99, max) and \
         per part: entities, the level's tick (weather, spawner, block ticks, random ticks) and light. 'warmup' ticks \
         (default 100) run first, unmeasured; then 'ticks' (default 600) are measured. 'light' after each tick: frame \
         (one call, as the client does once a frame; default), drain (until nothing is queued, as a server does) or \
         none. Runs whether or not the world is frozen; mob spawning follows 'spawning'. The last line, starting \
         TICKBENCH, is meant for scripts.",
        |h, a, out| {
            let ticks = a.option_int("ticks", 600)?;
            let warmup = a.option_int("warmup", 100)?;
            let light = a.option("light").unwrap_or_else(|| "frame".into());
            let name = if a.has_next() { a.next("name")? } else { "run".into() };
            a.end()?;
            if !(1..=1_000_000).contains(&ticks) || warmup < 0 {
                return Err(a.bad("ticks (1 to 1000000) and warmup (0 or more)", &format!("{ticks}/{warmup}")));
            }
            if !matches!(light.as_str(), "frame" | "drain" | "none") {
                return Err(a.bad("light=frame|drain|none", &light));
            }
            if h.client.play.level.is_none() || !h.server.is_running() {
                return Err(HarnessException::new("No world loaded"));
            }
            for line in tick_bench(h, &name, ticks as usize, warmup as usize, &light)? {
                out.line(line);
            }
            h.exchange();
            done()
        },
    );
    r.add(
        "genbench",
        "[name] <x> <z> [radius=<chunks>]",
        "Load or generate every chunk within 'radius' chunks (default 10) of block x z, nearest first, in one go, then \
         drain the light queue, and report the time of each. Chunks already loaded cost nothing, so use a fresh area. \
         The last line, starting GENBENCH, is meant for scripts.",
        |h, a, out| {
            let mut name = "run".to_string();
            let mut first = a.next("name or x")?;
            let is_int = |s: &str| {
                let d = s.strip_prefix('-').unwrap_or(s);
                !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())
            };
            if !is_int(&first) {
                name = first;
                first = a.next("x")?;
            }
            let bx =
                parse_java_int(&first).ok_or_else(|| HarnessException(format!("For input string: \"{first}\"")))?;
            let bz = a.next_int("z")?;
            let radius = a.option_int("radius", 10)?;
            a.end()?;
            if h.client.play.level.is_none() || !h.server.is_running() {
                return Err(HarnessException::new("No world loaded"));
            }
            let line = gen_bench(h, &name, bx, bz, radius)?;
            out.line(line);
            h.exchange();
            done()
        },
    );
    r.add(
        "worldhash",
        "[radius=<chunks>]",
        "Hash what the simulation computed: every loaded chunk within 'radius' chunks of the origin (default 12): \
         blocks, data, light, heightmap, tile entities; then every entity's saved data in list order, the clock and the \
         level's random generator. The same script from the same seed must give the same hash on two builds when a \
         change is exact.",
        |h, a, out| {
            let radius = a.option_int("radius", 12)?;
            a.end()?;
            if h.client.play.level.is_none() || !h.server.is_running() {
                return Err(HarnessException::new("No world loaded"));
            }
            out.line(world_hash(h, radius)?);
            done()
        },
    );
}

fn mean(v: &[u128]) -> f64 {
    v.iter().sum::<u128>() as f64 / v.len() as f64 / 1.0e6
}

fn percentile(sorted: &[u128], p: f64) -> f64 {
    let i = (p * sorted.len() as f64).ceil() as i64 - 1;
    sorted[i.clamp(0, sorted.len() as i64 - 1) as usize] as f64 / 1.0e6
}

/// `tickbench`'s lines: the server's level the player is in, ticked as the single-player game ticked its level. With
/// `light=frame` that is the integrated server's own tick (WP11), whose parts are not timed apart: its whole time is
/// counted as the level's. With `drain` or `none` the level is ticked here, in its parts. The player's client stands
/// still meanwhile and says so each tick, and the server takes that move after the level's tick, as its own tick does:
/// the player's physics, b1.7.3's part of `tickEntities`, and what it picks up.
fn tick_bench(h: &mut TestHarness, name: &str, ticks: usize, warmup: usize, light: &str) -> HResult<Vec<String>> {
    let (mut total, mut entities, mut level_tick, mut lights) =
        (vec![0u128; ticks], vec![0u128; ticks], vec![0u128; ticks], vec![0u128; ticks]);
    let mut light_calls = 0u64;
    let mut measured_from = Instant::now();
    // Natural spawning follows the harness's `spawning` from the first tick, as Java's `setSpawnSettings` here did;
    // a frame would only set it at its tick.
    if let Some(mut s) = h.server.get() {
        s.options.spawn_monsters = h.mob_spawning;
        s.options.spawn_animals = h.mob_spawning;
    }
    for i in 0..warmup + ticks {
        if i == warmup {
            measured_from = Instant::now();
        }
        h.stand_player();
        if light == "frame" {
            // The integrated server's tick is `tickbench light=frame`'s (WP11): the lightning, the entities, the
            // level's tick and one pass of the light, then the player's move, the changes and the trackers.
            let t0 = Instant::now();
            h.server.tick_running();
            let t1 = Instant::now();
            h.client.play.tick_connection();
            if i >= warmup {
                let j = i - warmup;
                total[j] = (t1 - t0).as_nanos();
                level_tick[j] = total[j];
                light_calls += 1;
            }
            continue;
        }
        let (t0, t1, t2, t3, calls) = {
            let mut s = h.server.get().ok_or_else(|| HarnessException::new("No world loaded"))?;
            let li = h.level_index_of(&s);
            let s = &mut *s;
            s.share_with(li);
            let (difficulty, monsters, animals) =
                (s.options.difficulty, s.options.spawn_monsters, s.options.spawn_animals);
            let storage = s.storage.as_deref_mut();
            let spawner = &mut s.spawner;
            let sl = &mut s.levels[li];
            let t0 = Instant::now();
            if sl.level.lightning_flash > 0 {
                sl.level.lightning_flash -= 1;
            }
            sl.level.tick_entities();
            let t1 = Instant::now();
            // `setSpawnSettings`, as the integrated server sets it (mob spawning follows `spawning`).
            sl.level.spawn_enemies = difficulty > 0 && monsters;
            sl.level.spawn_friendlies = animals;
            sl.tick(storage, spawner);
            // As the integrated server: the settings reach the spawner only (b1.7.3's single-player level removed no
            // animals with spawning off).
            sl.level.spawn_friendlies = true;
            let t2 = Instant::now();
            let mut calls = 0;
            match light {
                "frame" => {
                    sl.level.update_lights();
                    calls = 1;
                }
                "drain" => loop {
                    calls += 1;
                    if !sl.level.update_lights() {
                        break;
                    }
                },
                _ => {}
            }
            (t0, t1, t2, Instant::now(), calls)
        };
        // The player's move, after the level's tick; what the server sends is read and let go.
        h.server.exchange();
        h.client.play.tick_connection();
        if i >= warmup {
            let j = i - warmup;
            total[j] = (t3 - t0).as_nanos();
            entities[j] = (t1 - t0).as_nanos();
            level_tick[j] = (t2 - t1).as_nanos();
            lights[j] = (t3 - t2).as_nanos();
            light_calls += calls;
        }
    }
    // The game thread's own time per tick; Rust has no per-thread CPU clock in std, so this is its wall time.
    let cpu = measured_from.elapsed().as_nanos() as f64 / 1.0e6 / ticks as f64;
    let mut sorted = total.clone();
    sorted.sort_unstable();
    let s = h.server.get().ok_or_else(|| HarnessException::new("No world loaded"))?;
    let li = h.level_index_of(&s);
    let sl = &s.levels[li];
    let chunks = strip_labels(&sl.cache.gather_stats(&sl.level));
    Ok(vec![
        format!(
            "ms/tick: entities {} level {} light {} ({light_calls} light calls)",
            fmt_fixed(mean(&entities), 3),
            fmt_fixed(mean(&level_tick), 3),
            fmt_fixed(mean(&lights), 3)
        ),
        format!(
            "TICKBENCH {name} ticks={ticks} mean={} cpu={} p50={} p99={} max={} entities={} chunks={chunks} lightQueued={}",
            fmt_fixed(mean(&total), 3),
            fmt_fixed(cpu, 3),
            fmt_fixed(percentile(&sorted, 0.50), 3),
            fmt_fixed(percentile(&sorted, 0.99), 3),
            fmt_fixed(*sorted.last().unwrap_or(&0) as f64 / 1.0e6, 3),
            sl.level.entities.order.len(),
            sl.level.get_pending_light_updates()
        ),
    ])
}

/// Java's `gatherStats().replaceAll("[^0-9 ].*?: ", "").trim()`: the stats line with each label up to its colon and
/// space taken out.
pub fn strip_labels(stats: &str) -> String {
    let chars: Vec<char> = stats.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if !c.is_ascii_digit() && c != ' ' {
            // A label: up to the first ": " after it, lazily.
            let mut j = i + 1;
            let mut found = None;
            while j + 1 < chars.len() {
                if chars[j] == ':' && chars[j + 1] == ' ' {
                    found = Some(j + 2);
                    break;
                }
                j += 1;
            }
            if let Some(end) = found {
                i = end;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out.trim().to_string()
}

/// `genbench`'s line: the chunks round block (bx, bz), ring by ring, made or read on the server's level.
fn gen_bench(h: &mut TestHarness, name: &str, bx: i32, bz: i32, radius: i32) -> HResult<String> {
    let mut s = h.server.get().ok_or_else(|| HarnessException::new("No world loaded"))?;
    let li = h.level_index_of(&s);
    let sl = &mut s.levels[li];
    let (cx, cz) = (bx >> 4, bz >> 4);
    let mut fresh = 0;
    let t0 = Instant::now();
    for ring in 0..=radius {
        for x in cx - ring..=cx + ring {
            for z in cz - ring..=cz + ring {
                if (x - cx).abs().max((z - cz).abs()) == ring {
                    if !sl.level.has_chunk(x, z) {
                        fresh += 1;
                    }
                    if !sl.level.has_chunk(x, z) {
                        sl.cache.create(&mut sl.level, x, z);
                    }
                }
            }
        }
    }
    let t1 = Instant::now();
    let queued = sl.level.get_pending_light_updates();
    let mut calls = 0;
    loop {
        calls += 1;
        if !sl.level.update_lights() {
            break;
        }
    }
    let t2 = Instant::now();
    let gen_ms = (t1 - t0).as_nanos() as f64 / 1.0e6;
    Ok(format!(
        "GENBENCH {name} chunks={} fresh={fresh} gen={}ms ({} ms/chunk) light={}ms ({queued} queued, {calls} calls)",
        (2 * radius + 1) * (2 * radius + 1),
        fmt_fixed(gen_ms, 1),
        fmt_fixed(if fresh > 0 { gen_ms / fresh as f64 } else { 0.0 }, 3),
        fmt_fixed((t2 - t1).as_nanos() as f64 / 1.0e6, 1)
    ))
}

/// `worldhash`'s line: the server's level the player is in, hashed as the Java harness hashed b1.7.3's level
/// (WP11's [`pc_server::world_hash`]; the player is written as the single-player `LocalPlayer`).
fn world_hash(h: &mut TestHarness, radius: i32) -> HResult<String> {
    let o = h.origin();
    let s = h.server.get().ok_or_else(|| HarnessException::new("No world loaded"))?;
    let li = h.level_index_of(&s);
    Ok(pc_server::world_hash::world_hash(&s.levels[li].level, o[0], o[2], radius).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_stats_lose_their_labels_as_java_did() {
        assert_eq!(strip_labels("ServerChunkCache: 441 Drop: 0"), "441 0");
        assert_eq!(strip_labels("12"), "12");
    }
}
