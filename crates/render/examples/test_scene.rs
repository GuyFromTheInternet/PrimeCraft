//! Draws the GPU layer's test scene ([`pc_render::gpu::test_scene`]) offscreen into a PNG, and times its frames.
//!
//! ```sh
//! cargo run -p pc-render --example test_scene -- target/compare/scene.png [--size 854x480] [--aniso 3] [--frames 200]
//! ```
//!
//! With `PRIMECRAFT_REFERENCE_TEXTURES=D:/Downoloads/MinecraftMod` the blocks wear the Java game's textures; keep such
//! pictures under `target/`, never in git.

use pc_assets::{Assets, encode_png};
use pc_render::gpu::frame_profiler::{self, FrameProfiler};
use pc_render::gpu::test_scene::TestScene;
use pc_render::gpu::{Gpu, OffscreenTarget, RenderSystem, RenderTarget};
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let out_path = args.first().filter(|a| !a.starts_with("--")).cloned().unwrap_or("target/test_scene.png".into());
    let (width, height) = flag("--size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or((854u32, 480u32));
    let anisotropy: i32 = flag("--aniso").map_or(Ok(0), |s| s.parse())?;
    let frames: u32 = flag("--frames").map_or(Ok(120), |s| s.parse())?;
    let profile = !args.iter().any(|a| a == "--no-profiler");
    let tick_every = flag("--tick-every").map_or(Ok(1u32), |s| s.parse())?;

    let gpu = Gpu::headless()?;
    println!("adapter: {}", pc_render::gpu::describe().unwrap_or("?"));
    let assets = Assets::locate()?;
    let started = Instant::now();
    let mut rs = RenderSystem::new(&gpu, &assets)?;
    let mut scene = TestScene::new(&mut rs, &gpu, assets, anisotropy)?;
    let atlas = scene.textures().get_block_atlas();
    println!(
        "set up in {:.1} ms: block atlas {}x{}, {} mip levels, {} sprites",
        started.elapsed().as_secs_f64() * 1000.0,
        atlas.get_width(),
        atlas.get_height(),
        atlas.get_mip_levels(),
        atlas.sprites().len()
    );
    let out = OffscreenTarget::new(&gpu, width, height);
    let outer = RenderTarget::new((out.view.clone(), OffscreenTarget::FORMAT), None, None, width, height);

    // Timed frames: the camera turning, the animations ticking every frame, the profiler on unless asked otherwise.
    rs.profiler.set_enabled(profile, profile);
    let mut cpu = Vec::new();
    let first = rs.profiler.current_frame();
    let all = Instant::now();
    for frame in 0..frames {
        let t = Instant::now();
        rs.begin_frame();
        if tick_every > 0 && frame % tick_every == 0 {
            scene.tick();
        }
        let ticked = t.elapsed();
        scene.draw(&mut rs, &outer, frame as f32 * 0.5)?;
        let drawn = t.elapsed();
        rs.end_frame();
        cpu.push(t.elapsed().as_secs_f64() * 1000.0);
        if std::env::var_os("TEST_SCENE_TRACE").is_some() {
            println!(
                "frame {frame}: begin+tick {:.3} ms, draw {:.3} ms, end {:.3} ms",
                ticked.as_secs_f64() * 1000.0,
                (drawn - ticked).as_secs_f64() * 1000.0,
                (t.elapsed() - drawn).as_secs_f64() * 1000.0
            );
        }
    }
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    let wall = all.elapsed().as_secs_f64() * 1000.0 / frames.max(1) as f64;
    report(&rs.profiler, first, frames, &mut cpu, wall);

    // The picture: the camera straight on.
    rs.profiler.set_enabled(false, false);
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    rs.begin_frame();
    scene.draw(&mut rs, &outer, 0.0)?;
    rs.end_frame();
    let image = out.read(&gpu);
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(format!("wgpu validation: {error}").into());
    }
    if let Some(dir) = std::path::Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&out_path, encode_png(&image))?;
    println!("wrote {out_path} ({width}x{height})");
    Ok(())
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
    let mut gpu = [0u64; 3];
    let mut counted = 0;
    for frame in first..first + frames as u64 {
        if profiler.has_gpu_record(frame) {
            for (i, section) in
                [frame_profiler::TERRAIN, frame_profiler::TRANSLUCENT, frame_profiler::POST].iter().enumerate()
            {
                gpu[i] += profiler.gpu_nanos(frame, *section);
            }
            counted += 1;
        }
    }
    if counted > 0 && profiler.gpu_available() {
        let ms = |n: u64| n as f64 / counted as f64 / 1.0e6;
        println!(
            "on the GPU, over {counted} frames: opaque {:.3} ms, translucent and lines {:.3} ms, bloom and composite \
             {:.3} ms",
            ms(gpu[0]),
            ms(gpu[1]),
            ms(gpu[2])
        );
    } else if !profiler.gpu_available() {
        println!("no GPU timings (the device has no timestamp queries inside encoders)");
    } else {
        println!("no GPU timings (the profiler was off)");
    }
}
