//! Benchmarks: how fast the game draws a view, and how fast it builds one (Java: `BenchCommands`).
//!
//! `bench` settles the view (light drained, every chunk round the camera built), warms up, then draws a number of
//! frames as fast as it can while the camera follows a path, and reports where the time went: each frame's wall time,
//! each section of it on the game thread and on the graphics card (the render system's frame profiler), and what it
//! drew. `bench-remesh` throws every section's mesh away and times how long the game takes to build the whole view
//! again by itself. Each run writes `bench-<name>.txt` (the summary, also printed) and `bench-<name>.csv` (every frame)
//! to the output folder. The summary's last line, starting `BENCH`, is meant for scripts that compare runs.

use crate::args::Args;
use crate::camera_commands::view_vector;
use crate::capture_commands::Settle;
use crate::command_registry::CommandRegistry;
use crate::harness_command::Pending;
use crate::harness_exception::{HResult, HarnessException};
use crate::reply::Reply;
use crate::test_harness::TestHarness;
use crate::{fmt_fixed, out};
use pc_render::gpu::frame_profiler::{
    CHUNK_BUILD_NANOS, CHUNKS_BUILT, COUNTER_NAMES, COUNTERS, DRAW_CALLS, DRAW_VERTICES, NAMES, SECTIONS, SWAP,
    UPLOAD_BYTES,
};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

/// How the camera moves during a run.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Path {
    Still,
    Spin,
    Orbit,
    Fly,
}

impl Path {
    fn of(s: &str, a: &Args) -> HResult<Path> {
        Ok(match s.to_lowercase().as_str() {
            "still" => Path::Still,
            "spin" => Path::Spin,
            "orbit" => Path::Orbit,
            "fly" => Path::Fly,
            _ => return Err(a.bad("path (still, spin, orbit or fly)", s)),
        })
    }
}

/// The frames of one run, as the profiler recorded them.
struct Samples {
    capacity: usize,
    frame_numbers: Vec<u64>,
    wall: Vec<u64>,
    cpu: Vec<Vec<u64>>,
    gpu: Vec<Vec<u64>>,
    counters: Vec<Vec<u64>>,
    gpu_in: Vec<bool>,
}

impl Samples {
    fn new(capacity: usize) -> Self {
        Samples {
            capacity,
            frame_numbers: Vec::new(),
            wall: Vec::new(),
            cpu: vec![Vec::new(); SECTIONS],
            gpu: vec![Vec::new(); SECTIONS],
            counters: vec![Vec::new(); COUNTERS],
            gpu_in: Vec::new(),
        }
    }

    fn count(&self) -> usize {
        self.frame_numbers.len()
    }

    fn full(&self) -> bool {
        self.count() >= self.capacity
    }

    /// Takes in the frame that just ended.
    fn take(&mut self, h: &TestHarness, frame: u64) {
        let p = &h.client.drawing().rs.profiler;
        self.frame_numbers.push(frame);
        self.wall.push(p.wall_nanos(frame));
        for s in 0..SECTIONS {
            self.cpu[s].push(p.cpu_nanos(frame, s));
            self.gpu[s].push(0);
        }
        for c in 0..COUNTERS {
            self.counters[c].push(p.counter(frame, c));
        }
        self.gpu_in.push(false);
    }

    /// Copies in the graphics card's times that have come in since; true when all have.
    fn collect_gpu(&mut self, h: &mut TestHarness) -> bool {
        let p = &mut h.client.drawing_mut().rs.profiler;
        let mut all = true;
        for i in 0..self.count() {
            if self.gpu_in[i] {
                continue;
            }
            let f = self.frame_numbers[i];
            if p.has_gpu_record(f) {
                for s in 0..SECTIONS {
                    self.gpu[s][i] = p.gpu_nanos(f, s);
                }
                self.gpu_in[i] = true;
            } else if !p.has_record(f) {
                // Fell out of the profiler's history before its answers came: counted as missing.
                self.gpu_in[i] = true;
            } else {
                all = false;
            }
        }
        all
    }
}

/// One run of `bench`.
struct Run {
    name: String,
    warmup: usize,
    path: Path,
    turns: f64,
    radius: f64,
    distance: f64,
    gpu: bool,
    settle: Settle,
    samples: Samples,
    was_frozen: bool,
    start: [f64; 5],
    stage: u32,
    step: usize,
    drain_frames: u32,
}

impl Run {
    fn describe(&self) -> String {
        match self.path {
            Path::Spin => format!("spin {} turns", fmt_fixed(self.turns, 2)),
            Path::Orbit => format!("orbit at {} blocks", fmt_fixed(self.radius, 1)),
            Path::Fly => format!("fly {} blocks and back", fmt_fixed(self.distance, 1)),
            Path::Still => "still".into(),
        }
    }

    /// Puts the camera where the path has it at t, from 0 at the start to 1 at the end.
    fn place(&self, h: &mut TestHarness, t: f64) -> HResult<()> {
        let [x0, y0, z0, yaw0, pitch0] = self.start;
        let (yaw0, pitch0) = (yaw0 as f32, pitch0 as f32);
        let (mut x, mut y, mut z, mut yaw, pitch) = (x0, y0, z0, yaw0, pitch0);
        match self.path {
            Path::Spin => yaw = (yaw0 as f64 + 360.0 * self.turns * t) as f32,
            Path::Orbit => {
                // The point looked at, radius ahead of the start, circled once.
                let v = view_vector(yaw0, pitch0);
                let c = [x0 + v[0] * self.radius, y0 + v[1] * self.radius, z0 + v[2] * self.radius];
                yaw = (yaw0 as f64 + 360.0 * t) as f32;
                let w = view_vector(yaw, pitch0);
                (x, y, z) = (c[0] - w[0] * self.radius, c[1] - w[1] * self.radius, c[2] - w[2] * self.radius);
            }
            Path::Fly => {
                let v = view_vector(yaw0, 0.0);
                let along = self.distance * (1.0 - (1.0 - 2.0 * t).abs());
                x = x0 + v[0] * along;
                z = z0 + v[2] * along;
            }
            Path::Still => {}
        }
        h.place_camera(x, y, z, yaw, pitch)
    }
}

impl Pending for Run {
    fn poll(&mut self, h: &mut TestHarness, out: &mut Reply) -> HResult<bool> {
        match self.stage {
            0 => {
                // Settle, then remember where the camera is and start the warm-up.
                if !self.settle.step(h) {
                    return Ok(false);
                }
                self.settle.report(h, out);
                self.start = h.view_pose().map_err(|_| HarnessException::new("No world to benchmark"))?;
                self.stage = 1;
                self.step = 0;
                self.place(h, 0.0)?;
                Ok(false)
            }
            1 => {
                // Warm-up: the same path, unmeasured.
                if self.step < self.warmup {
                    self.step += 1;
                    let t = if self.warmup == 0 { 0.0 } else { self.step as f64 / self.warmup as f64 };
                    self.place(h, t)?;
                    return Ok(false);
                }
                let gpu = self.gpu;
                let d = h.client.drawing_mut();
                d.rs.profiler.set_enabled(true, gpu);
                d.rs.profiler.restart_wall_clock();
                d.renderer.terrain_mut().take_build_times(1);
                self.stage = 2;
                self.step = 0;
                self.place(h, 0.0)?;
                Ok(false)
            }
            2 => {
                let current = h.client.drawing().rs.profiler.current_frame();
                if current > 0 {
                    self.samples.take(h, current - 1);
                }
                if !self.samples.full() {
                    self.step += 1;
                    self.place(h, self.step as f64 / self.samples.capacity as f64)?;
                    return Ok(false);
                }
                self.stage = 3;
                Ok(false)
            }
            _ => {
                // Wait for the graphics card's last answers, then report.
                let all = self.samples.collect_gpu(h);
                if !all && self.drain_frames < 30 {
                    self.drain_frames += 1;
                    return Ok(false);
                }
                let p = &mut h.client.drawing_mut().rs.profiler;
                p.set_enabled(false, false);
                p.set_sync(false);
                h.world_frozen = self.was_frozen;
                self.place(h, 0.0)?;
                let what = self.describe();
                report(h, out, &self.name, &what, &self.samples, self.gpu, None)?;
                Ok(true)
            }
        }
    }

    fn busy(&self) -> bool {
        true
    }
}

/// One run of `bench-remesh`.
struct Remesh {
    name: String,
    timeout: Duration,
    gpu: bool,
    was_frozen: bool,
    settle: Settle,
    samples: Samples,
    started: Instant,
    stage: u32,
    sections: usize,
    clean_frames: u32,
    drain_frames: u32,
    finished: Duration,
}

impl Pending for Remesh {
    fn poll(&mut self, h: &mut TestHarness, out: &mut Reply) -> HResult<bool> {
        match self.stage {
            0 => {
                if !self.settle.step(h) {
                    return Ok(false);
                }
                self.settle.report(h, out);
                // `levelRenderer.allChanged()`.
                let at = h.client.play.camera(1.0).map(|pose| [pose.x, pose.y, pose.z]);
                let d = h.client.drawing_mut();
                d.renderer.all_changed(&d.rs, &d.textures, at);
                self.sections = h.client.drawing().renderer.count_dirty_chunks(false);
                let gpu = self.gpu;
                let d = h.client.drawing_mut();
                d.rs.profiler.set_enabled(true, gpu);
                d.rs.profiler.restart_wall_clock();
                d.renderer.terrain_mut().take_build_times(1);
                self.started = Instant::now();
                self.stage = 1;
                Ok(false)
            }
            1 => {
                let current = h.client.drawing().rs.profiler.current_frame();
                if current > 0 && !self.samples.full() {
                    self.samples.take(h, current - 1);
                }
                // Done when two frames in a row have nothing in view left to build.
                let dirty = h.client.drawing().renderer.count_dirty_chunks(true);
                self.clean_frames = if dirty == 0 { self.clean_frames + 1 } else { 0 };
                let elapsed = self.started.elapsed();
                if self.clean_frames < 2 && elapsed < self.timeout {
                    return Ok(false);
                }
                self.finished = elapsed;
                if self.clean_frames < 2 {
                    out!(
                        out,
                        "warning: {dirty} chunks in view still unbuilt after {} s",
                        fmt_fixed(elapsed.as_secs_f64(), 1)
                    );
                }
                self.stage = 2;
                Ok(false)
            }
            _ => {
                let all = self.samples.collect_gpu(h);
                if !all && self.drain_frames < 30 {
                    self.drain_frames += 1;
                    return Ok(false);
                }
                h.client.drawing_mut().rs.profiler.set_enabled(false, false);
                h.world_frozen = self.was_frozen;
                let extra = format!(
                    "rebuilt the view ({} sections marked) in {} s over {} frames",
                    self.sections,
                    fmt_fixed(self.finished.as_secs_f64(), 3),
                    self.samples.count()
                );
                report(h, out, &self.name, "remesh", &self.samples, self.gpu, Some(&extra))?;
                Ok(true)
            }
        }
    }

    fn busy(&self) -> bool {
        true
    }
}

pub fn register(r: &mut CommandRegistry) {
    r.group("benchmark");
    r.add(
        "bench",
        "[name] [frames=<n>] [warmup=<n>] [path=still|spin|orbit|fly] [turns=<n>] [radius=<blocks>] \
         [distance=<blocks>] [settle=<frames>] [live] [nogpu] [sync]",
        "Draw frames as fast as possible and report where the time goes. The view settles first, then 'warmup' frames \
         (default 120) run unmeasured, then 'frames' (default 600) are measured. The camera starts where it is and \
         follows 'path': still, spin (turns round on the spot, 'turns' times, default 1), orbit (circles the point it \
         looks at from 'radius' blocks, default 48) or fly (flies 'distance' blocks ahead, default 64, and back). The \
         world is held still unless 'live'. 'nogpu' skips the graphics card's timers. Writes bench-<name>.txt and .csv \
         to the output folder.",
        |h, a, _| {
            let frames = a.option_int("frames", 600)?;
            let warmup = a.option_int("warmup", 120)?;
            let path = a.option("path");
            let turns = a.option_double("turns", 1.0)?;
            let radius = a.option_double("radius", 48.0)?;
            let distance = a.option_double("distance", 64.0)?;
            let settle_frames = a.option_int("settle", 600)?;
            let live = a.flag("live");
            let no_gpu = a.flag("nogpu");
            let sync = a.flag("sync");
            h.client.drawing_mut().rs.profiler.set_sync(sync);
            let name = if a.has_next() { a.next("name")? } else { "run".into() };
            a.end()?;
            if !(1..=100_000).contains(&frames) || warmup < 0 {
                return Err(a.bad("frames (1 to 100000) and warmup (0 or more)", &format!("{frames}/{warmup}")));
            }
            let path = Path::of(path.as_deref().unwrap_or("still"), a)?;
            let was_frozen = h.world_frozen;
            h.world_frozen = !live;
            Ok(Some(Box::new(Run {
                name,
                warmup: warmup as usize,
                path,
                turns,
                radius,
                distance,
                gpu: !no_gpu,
                // Every chunk built, not only those in view: the camera turns and moves, and what it turns to must be
                // ready, or the run measures the game catching up rather than drawing.
                settle: Settle::new(settle_frames.max(0) as u32, true),
                samples: Samples::new(frames as usize),
                was_frozen,
                start: [0.0; 5],
                stage: 0,
                step: 0,
                drain_frames: 0,
            })))
        },
    );
    r.add(
        "bench-remesh",
        "[name] [timeout=<seconds>] [live] [nogpu]",
        "Throw away every chunk's mesh and time how long the game takes to build the whole view again by itself (no \
         help from the harness), with the frame times meanwhile. The world is held still unless 'live'. Writes \
         bench-<name>.txt and .csv.",
        |h, a, _| {
            let timeout = a.option_double("timeout", 300.0)?;
            let live = a.flag("live");
            let no_gpu = a.flag("nogpu");
            let name = if a.has_next() { a.next("name")? } else { "remesh".into() };
            a.end()?;
            let was_frozen = h.world_frozen;
            h.world_frozen = !live;
            Ok(Some(Box::new(Remesh {
                name,
                timeout: Duration::from_secs_f64(timeout.max(0.0)),
                gpu: !no_gpu,
                was_frozen,
                settle: Settle::new(6000, true),
                samples: Samples::new(200_000),
                started: Instant::now(),
                stage: 0,
                sections: 0,
                clean_frames: 0,
                drain_frames: 0,
                finished: Duration::ZERO,
            })))
        },
    );
}

fn ms(nanos: f64) -> f64 {
    nanos / 1.0e6
}

fn mean(values: &[u64]) -> f64 {
    if values.is_empty() { 0.0 } else { values.iter().sum::<u64>() as f64 / values.len() as f64 }
}

fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let at = (p / 100.0 * sorted.len() as f64).ceil() as i64 - 1;
    sorted[at.clamp(0, sorted.len() as i64 - 1) as usize]
}

fn report(
    h: &mut TestHarness,
    out: &mut Reply,
    name: &str,
    what: &str,
    s: &Samples,
    gpu: bool,
    extra: Option<&str>,
) -> HResult<()> {
    let n = s.count();
    let mut sorted = s.wall.clone();
    sorted.sort_unstable();
    let mean_wall = mean(&s.wall);
    let f3 = |v: f64| fmt_fixed(v, 3);
    let mut text = String::new();
    let _ = writeln!(
        text,
        "bench {name}: {what}, {n} frames at {}x{} on {}",
        h.client.play.width,
        h.client.play.height,
        gpu_name()
    );
    if let Some(extra) = extra {
        let _ = writeln!(text, "{extra}");
    }
    let max = sorted.last().copied().unwrap_or(0) as f64;
    let fps = if mean_wall > 0.0 { 1.0e9 / mean_wall } else { 0.0 };
    let _ = writeln!(
        text,
        "frame ms: mean {} ({} fps), p50 {}, p90 {}, p99 {}, max {}",
        f3(ms(mean_wall.trunc())),
        fmt_fixed(fps, 1),
        f3(ms(percentile(&sorted, 50.0) as f64)),
        f3(ms(percentile(&sorted, 90.0) as f64)),
        f3(ms(percentile(&sorted, 99.0) as f64)),
        f3(ms(max))
    );
    let mut cpu_total = 0.0;
    let mut cpu_line = String::from("cpu ms/frame:");
    for sec in 0..SECTIONS {
        let v = mean(&s.cpu[sec]) / 1.0e6;
        cpu_total += v;
        if v >= 0.0005 {
            let _ = write!(cpu_line, " {} {}", NAMES[sec], f3(v));
        }
    }
    let _ = writeln!(text, "{cpu_line} (sections {})", f3(cpu_total));
    let mut gpu_total = 0.0;
    if gpu {
        let mut gpu_line = String::from("gpu ms/frame:");
        for sec in 0..SECTIONS {
            let v = mean(&s.gpu[sec]) / 1.0e6;
            gpu_total += v;
            if v >= 0.0005 {
                let _ = write!(gpu_line, " {} {}", NAMES[sec], f3(v));
            }
        }
        let _ = writeln!(text, "{gpu_line} (sections {})", f3(gpu_total));
    }
    let draws = mean(&s.counters[DRAW_CALLS]);
    let vertices = mean(&s.counters[DRAW_VERTICES]);
    let built: u64 = s.counters[CHUNKS_BUILT].iter().sum();
    let build_nanos: u64 = s.counters[CHUNK_BUILD_NANOS].iter().sum();
    let upload = mean(&s.counters[UPLOAD_BYTES]);
    let each = if built == 0 { 0.0 } else { build_nanos as f64 / 1.0e6 / built as f64 };
    let _ = writeln!(
        text,
        "per frame: {} draw calls, {} vertices, {} MB uploaded; {built} sections built ({} ms each)",
        fmt_fixed(draws, 0),
        fmt_fixed(vertices, 0),
        f3(upload / 1048576.0),
        f3(each)
    );
    let d = h.client.drawing_mut();
    let _ = writeln!(text, "terrain: {}", d.renderer.gather_terrain_stats());
    let _ = writeln!(text, "{}", d.renderer.terrain_mut().take_build_times(n as u32));
    // The frame's own work on this thread: all of it but the swap, where the driver makes it wait to show the
    // picture.
    let work = cpu_total - mean(&s.cpu[SWAP]) / 1.0e6;
    let _ = writeln!(
        text,
        "BENCH {name} fps={} mean={} p50={} p99={} max={} cpu={} work={} gpu={} draws={} verts={} built={built}",
        fmt_fixed(fps, 1),
        f3(ms(mean_wall.trunc())),
        f3(ms(percentile(&sorted, 50.0) as f64)),
        f3(ms(percentile(&sorted, 99.0) as f64)),
        f3(ms(max)),
        f3(cpu_total),
        f3(work),
        f3(gpu_total),
        fmt_fixed(draws, 0),
        fmt_fixed(vertices, 0)
    );
    for line in text.lines() {
        out.line(line);
    }
    let summary = h.output_file(&format!("bench-{name}"), ".txt")?;
    if let Some(parent) = summary.parent() {
        std::fs::create_dir_all(parent).map_err(|e| HarnessException(format!("java.io.IOException: {e}")))?;
    }
    std::fs::write(&summary, &text).map_err(|e| HarnessException(format!("java.io.IOException: {e}")))?;
    let csv = h.output_file(&format!("bench-{name}"), ".csv")?;
    let mut rows = String::from("frame,wall_ms");
    for sec in NAMES {
        let _ = write!(rows, ",cpu_{sec}");
    }
    if gpu {
        for sec in NAMES {
            let _ = write!(rows, ",gpu_{sec}");
        }
    }
    for c in COUNTER_NAMES {
        let _ = write!(rows, ",{c}");
    }
    rows.push('\n');
    for i in 0..n {
        let _ = write!(rows, "{i},{}", fmt_fixed(ms(s.wall[i] as f64), 4));
        for sec in 0..SECTIONS {
            let _ = write!(rows, ",{}", fmt_fixed(ms(s.cpu[sec][i] as f64), 4));
        }
        if gpu {
            for sec in 0..SECTIONS {
                let _ = write!(rows, ",{}", fmt_fixed(ms(s.gpu[sec][i] as f64), 4));
            }
        }
        for c in 0..COUNTERS {
            let _ = write!(rows, ",{}", s.counters[c][i]);
        }
        rows.push('\n');
    }
    std::fs::write(&csv, rows).map_err(|e| HarnessException(format!("java.io.IOException: {e}")))?;
    out!(
        out,
        "wrote {} and {}",
        crate::meta_commands::absolute(&summary).display(),
        crate::meta_commands::absolute(&csv).display()
    );
    Ok(())
}

/// The GPU's name, as `glGetString(GL_RENDERER)` gave it.
fn gpu_name() -> &'static str {
    let description = pc_render::gpu::describe().unwrap_or("unknown GPU");
    description.split(" (").next().unwrap_or(description)
}
