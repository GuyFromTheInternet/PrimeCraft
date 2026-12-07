//! Draws the sky offscreen into a PNG, at a time of day, in a weather, from a place and a direction, with the effects
//! the Java harness can hold still forced on; and times the sky's frames.
//!
//! ```sh
//! cargo run -p pc-render --example sky_scene -- target/compare/sky.png --time sunset --pitch -10
//! cargo run -p pc-render --example sky_scene -- target/compare/aurora.png --time midnight --aurora 1 --yaw 90
//! cargo run -p pc-render --release --example sky_scene -- target/compare/sky.png --time midnight --frames 600
//! ```
//!
//! Flags: `--size WxH` (854x480); `--time noon|sunrise|day|sunset|night|midnight|<ticks>` (noon), held as the Java
//! harness holds it, on a clock of `--clock <ticks>` (the time given); `--weather clear|rain|thunder`;
//! `--dimension overworld|nether`; `--seed <n>` (42); `--pos x,y,z` (the eyes; 0.5,65.62,0.5); `--yaw`, `--pitch` and
//! `--fov` in degrees, as the Java's camera has them; `--mist`, `--aurora` and `--wetness` 0 to 1; `--meteor
//! seed:progress` (the camera turned to look at it unless `--yaw` is given); `--pollution 1..9`; `--view-distance
//! 0..3`; `--fast` (flat clouds); `--no-clouds`; `--no-bloom`; `--frames <n>` to time that many frames.
//!
//! With `PRIMECRAFT_REFERENCE_TEXTURES=D:/Downoloads/MinecraftMod` the moon and the clouds are the Java game's; keep
//! such pictures under `target/`, never in git.

use pc_assets::{Assets, encode_png};
use pc_render::gpu::frame_profiler::{self, FrameProfiler};
use pc_render::gpu::{Gpu, OffscreenTarget, RenderSystem, RenderTarget, SceneTarget};
use pc_render::sky::frame::{SkyFrame, SkyView};
use pc_render::sky::{NeutralLight, SkyCamera, SkyLevelState, SkyOptions};
use pc_render::textures::Textures;
use pc_world::dimension::Dimension;
use std::time::Instant;

type Error = Box<dyn std::error::Error>;

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let has = |name: &str| args.iter().any(|a| a == name);
    let number =
        |name: &str, default: f32| -> Result<f32, Error> { Ok(flag(name).map_or(Ok(default), |s| s.parse())?) };
    let out_path = args.first().filter(|a| !a.starts_with("--")).cloned().unwrap_or("target/compare/sky.png".into());
    let (width, height) = flag("--size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or((854u32, 480u32));
    let time = time_of_day(flag("--time").as_deref().unwrap_or("noon"))?;
    let clock: i64 = flag("--clock").map_or(Ok(time), |s| s.parse())?;
    let seed: i64 = flag("--seed").map_or(Ok(42), |s| s.parse())?;
    let dimension_id = match flag("--dimension").as_deref() {
        None | Some("overworld") => 0,
        Some("nether") => -1,
        Some(other) => return Err(format!("no dimension {other}").into()),
    };
    let (rain, thunder) = match flag("--weather").as_deref() {
        None | Some("clear") => (0.0, 0.0),
        Some("rain") => (1.0, 0.0),
        Some("thunder") => (1.0, 1.0),
        Some(other) => return Err(format!("no weather {other}").into()),
    };
    let pos: Vec<f64> =
        flag("--pos").unwrap_or("0.5,65.62,0.5".into()).split(',').map(str::parse).collect::<Result<_, _>>()?;
    let [x, y, z] = pos[..] else { return Err("--pos takes x,y,z".into()) };
    let options = SkyOptions {
        light_pollution: flag("--pollution").map_or(Ok(1), |s| s.parse())?,
        view_distance: flag("--view-distance").map_or(Ok(0), |s| s.parse())?,
        anaglyph3d: false,
        fancy_graphics: !has("--fast"),
    };
    let frames: u32 = flag("--frames").map_or(Ok(0), |s| s.parse())?;

    let dimension = Dimension::get_new(dimension_id, seed).ok_or("no such dimension")?;
    let mut level = SkyLevelState::new(dimension, seed);
    level.time = clock;
    level.fixed_day_time = time;
    level.set_weather(rain, thunder);
    let camera = SkyCamera::at(x, y, z, 1.62);

    let gpu = Gpu::headless()?;
    println!("adapter: {}", pc_render::gpu::describe().unwrap_or("?"));
    let assets = Assets::locate()?;
    let started = Instant::now();
    let mut rs = RenderSystem::new(&gpu, &assets)?;
    let mut scene = SceneTarget::new(&gpu, &assets)?;
    let mut textures = Textures::new(&rs, assets.clone());
    let mut frame = SkyFrame::new(&mut rs, &assets)?;
    let made = started.elapsed();
    if !frame.sky.wait_for_stars() {
        return Err("the night sky's data could not be read".into());
    }
    println!(
        "set up in {:.1} ms; the star catalogue ready {:.1} ms after the start",
        made.as_secs_f64() * 1000.0,
        started.elapsed().as_secs_f64() * 1000.0
    );

    // Held still as the harness holds the world: the weather settled, the effects asked for forced.
    let atm = &mut frame.atmosphere;
    atm.settle(&level, &camera, &options);
    atm.forced_mist = flag("--mist").map_or(Ok(-1.0), |s| s.parse())?;
    atm.forced_aurora = flag("--aurora").map_or(Ok(-1.0), |s| s.parse())?;
    atm.forced_wetness = flag("--wetness").map_or(Ok(-1.0), |s| s.parse())?;
    atm.apply_forced();
    let mut view =
        SkyView { y_rot: number("--yaw", 0.0)?, x_rot: number("--pitch", -15.0)?, fov: number("--fov", 70.0)? };
    if let Some(meteor) = flag("--meteor") {
        let (seed, progress) = meteor.split_once(':').unwrap_or((&meteor, "0.5"));
        let star = atm.add_shooting_star(seed.parse()?, progress.parse()?);
        let (hx, hy, hz) = (
            star.x + star.dx * star.age as f32,
            star.y + star.dy * star.age as f32,
            star.z + star.dz * star.age as f32,
        );
        let (yaw, pitch) = (
            (-hx as f64).atan2(hz as f64).to_degrees(),
            -(hy as f64).atan2(((hx * hx + hz * hz) as f64).sqrt()).to_degrees(),
        );
        println!("shooting star at yaw {yaw:.1}, pitch {pitch:.1}");
        if flag("--yaw").is_none() {
            view.y_rot = yaw as f32;
            view.x_rot = pitch as f32;
        }
    }

    let out = OffscreenTarget::new(&gpu, width, height);
    let outer = RenderTarget::new((out.view.clone(), OffscreenTarget::FORMAT), None, None, width, height);
    let clouds = !has("--no-clouds");
    let bloom = !has("--no-bloom");
    let mut draw = |rs: &mut RenderSystem, frame: &mut SkyFrame, a: f32| {
        rs.begin_frame();
        rs.bind_target(&outer);
        rs.viewport(0, 0, width, height);
        frame.begin(rs, &mut scene, &mut textures, &level, &camera, &view, &options, &NeutralLight, a, (width, height));
        frame.finish(rs, &mut scene, &mut textures, &level, &camera, &options, a, bloom, clouds);
        rs.end_frame();
    };

    if frames > 0 {
        rs.profiler.set_enabled(true, true);
        let first = rs.profiler.current_frame();
        let mut cpu = Vec::new();
        let all = Instant::now();
        for i in 0..frames {
            let t = Instant::now();
            draw(&mut rs, &mut frame, (i % 20) as f32 / 20.0);
            cpu.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        report(&rs.profiler, first, frames, &mut cpu, all.elapsed().as_secs_f64() * 1000.0 / frames as f64);
        rs.profiler.set_enabled(false, false);
    }

    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    draw(&mut rs, &mut frame, 0.0);
    let image = out.read(&gpu);
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(format!("wgpu validation: {error}").into());
    }
    if let Some(dir) = std::path::Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&out_path, encode_png(&image))?;
    let atm = &frame.atmosphere;
    println!(
        "wrote {out_path} ({width}x{height}): stars {:.2}, moon phase {}, rainbow {:.2}, aurora {:.2}, mist {:.2}",
        atm.stars, atm.moon_phase, atm.rainbow, atm.aurora, atm.mist
    );
    Ok(())
}

/// Ticks into the day for a named time of day, as the Java harness names them.
fn time_of_day(name: &str) -> Result<i64, Error> {
    Ok(match name {
        "sunrise" | "dawn" => 23000,
        "day" | "morning" => 1000,
        "noon" => 6000,
        "sunset" | "dusk" => 12000,
        "night" => 14000,
        "midnight" => 18000,
        ticks => ticks.parse()?,
    })
}

fn report(profiler: &FrameProfiler, first: u64, frames: u32, cpu: &mut [f64], wall: f64) {
    cpu.sort_by(f64::total_cmp);
    let at = |q: f64| cpu.get(((cpu.len() as f64 - 1.0) * q) as usize).copied().unwrap_or(0.0);
    println!(
        "{frames} frames: {wall:.3} ms each through the GPU; recording and submitting a frame {:.3} ms median, {:.3} \
         ms 95th percentile",
        at(0.5),
        at(0.95)
    );
    let sections = [("sky", frame_profiler::SKY), ("clouds", frame_profiler::CLOUDS), ("post", frame_profiler::POST)];
    // The profiler keeps the last 128 frames.
    let kept = frames.min(120);
    let first = first + (frames - kept) as u64;
    let frames = kept;
    let mut gpu = [0u64; 3];
    let mut cpu_ns = [0u64; 3];
    let mut counted = 0;
    for frame in first..first + frames as u64 {
        for (i, (_, section)) in sections.iter().enumerate() {
            cpu_ns[i] += profiler.cpu_nanos(frame, *section);
        }
        if profiler.has_gpu_record(frame) {
            for (i, (_, section)) in sections.iter().enumerate() {
                gpu[i] += profiler.gpu_nanos(frame, *section);
            }
            counted += 1;
        }
    }
    for (i, (name, _)) in sections.iter().enumerate() {
        let cpu_ms = cpu_ns[i] as f64 / frames as f64 / 1.0e6;
        if counted > 0 {
            let gpu_ms = gpu[i] as f64 / counted as f64 / 1.0e6;
            println!("{name}: CPU {cpu_ms:.3} ms, GPU {gpu_ms:.3} ms a frame (GPU over {counted} frames)");
        } else {
            println!("{name}: CPU {cpu_ms:.3} ms a frame (no GPU timings)");
        }
    }
}
