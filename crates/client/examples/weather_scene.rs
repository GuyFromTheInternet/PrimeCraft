//! Draws particles and weather offscreen into a PNG, in a flat world like the Java harness's, as the game's frame draws
//! them: the sky, the terrain, the particles at their places, the rain and the snow, the clouds. For comparing with the
//! Java harness's pictures of the same scenes, and for timing the particle engine.
//!
//! ```sh
//! cargo run -p pc-client --example weather_scene -- target/compare/rain.png --scene rain
//! cargo run -p pc-client --example weather_scene -- target/compare/snow.png --scene snow --terrain normal --seed 42 //!     --pos 1500.5,100,8.5 --pitch 25
//! cargo run -p pc-client --example weather_scene -- target/compare/leaves.png --scene leaves --ticks 12
//! cargo run -p pc-client --example weather_scene -- target/compare/burst.png --scene burst --ticks 3
//! cargo run -p pc-client --example weather_scene -- target/compare/chips.png --scene chips --ticks 4
//! cargo run -p pc-client --release --example weather_scene -- --bench 4000 --ticks 400
//! ```
//!
//! The world is flat, as the harness makes it (bedrock, 59 of stone, 3 of dirt, grass at y 63, one plains biome), or
//! with `--terrain normal` the seed's terrain before population (`--seed`, 0), lit by the light engine. Each scene puts its blocks in it, makes its particles, runs `--ticks` ticks of the world
//! (the wind, the rain's splashes, the particles) and draws a frame at the camera: `--pos x,y,z` (the eyes, 0.5,65.62,
//! 0.5), `--yaw`, `--pitch` and `--fov` in degrees as the harness's camera has them; the scene stands round `--at x,y,z`
//! (0,64,0, the harness's origin). `--time` (noon), `--size WxH`
//! (854x480), `--fast`, `--no-clouds`. The frame is lit by the world's light (WP16's `WorldLight`, the light volume
//! and the sun's shadow), as the game lights it; `--no-shadows` leaves the shadow out, and `--neutral-light` lights
//! it with `NeutralLight` instead. `--bench <n>` keeps n particles of every kind ticking in a gusting wind and times
//! the ticks, as `ParticleRef.java bench` does.
//!
//! With `PRIMECRAFT_REFERENCE_TEXTURES=D:/Downoloads/MinecraftMod` the blocks and the particles wear the Java game's
//! textures; keep such pictures under `target/`, never in git.

use pc_assets::{Assets, encode_png};
use pc_client::particle::particle_engine::ParticleName;
use pc_client::particle::{ParticleCamera, ParticleContext, ParticleEngine};
use pc_client::weather::Weather;
use pc_core::JavaRandom;
use pc_render::colormap;
use pc_render::gpu::{Gpu, OffscreenTarget, RenderSystem, RenderTarget, SceneTarget};
use pc_render::level_renderer::{LevelRenderer, TerrainCamera, TerrainOptions};
use pc_render::light::{SunShadow, WorldLight};
use pc_render::ptexture::AnimationContext;
use pc_render::sky::frame::{SkyFrame, SkyView};
use pc_render::sky::{NeutralLight, SkyCamera, SkyLevelState, SkyOptions};
use pc_render::terrain::block_renderer::MeshSettings;
use pc_render::textures::Textures;
use pc_render::weather::weather_renderer::{WeatherCamera, WeatherRenderer};
use pc_world::chunk::LevelChunk;
use pc_world::dimension::{DimensionKind, FlatLayers};
use pc_world::level::{Level, LevelInfo};
use std::path::Path;
use std::time::{Duration, Instant};

type Error = Box<dyn std::error::Error>;

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let has = |name: &str| args.iter().any(|a| a == name);
    let number =
        |name: &str, default: f32| -> Result<f32, Error> { Ok(flag(name).map_or(Ok(default), |s| s.parse())?) };
    let out_path =
        args.first().filter(|a| !a.starts_with("--")).cloned().unwrap_or("target/compare/weather.png".into());
    let (width, height) = flag("--size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or((854u32, 480u32));
    let seed: i64 = flag("--seed").map_or(Ok(0), |s| s.parse())?;
    let pos: Vec<f64> =
        flag("--pos").unwrap_or("0.5,65.62,0.5".into()).split(',').map(str::parse).collect::<Result<_, _>>()?;
    let [x, y, z] = pos[..] else { return Err("--pos takes x,y,z".into()) };
    let scene = flag("--scene").unwrap_or("rain".into());
    let ticks: i32 = flag("--ticks").map_or(Ok(40), |s| s.parse())?;
    let fancy = !has("--fast");
    let view = SkyView { y_rot: number("--yaw", 180.0)?, x_rot: number("--pitch", 10.0)?, fov: number("--fov", 70.0)? };

    // The world, lit: the harness's flat world (FlatDimension: one plains biome), or the seed's terrain.
    let normal = flag("--terrain").is_some_and(|t| t == "normal");
    let kind = if normal { DimensionKind::Normal } else { DimensionKind::Flat(FlatLayers::default_layers()) };
    let mut level = Level::new(LevelInfo::new(seed, "weather"), kind);
    let (cx, cz) = ((x.floor() as i32) >> 4, (z.floor() as i32) >> 4);
    let radius = 10;
    let source = pc_worldgen::level_source_for(&level.dimension, seed);
    let positions: Vec<pc_core::pos::ChunkPos> = (cx - radius..=cx + radius)
        .flat_map(|x| (cz - radius..=cz + radius).map(move |z| pc_core::pos::ChunkPos { x, z }))
        .collect();
    let made = if normal { source.generate_parallel(&positions) } else { Vec::new() };
    for (k, pos) in positions.iter().enumerate() {
        let mut chunk = match made.get(k) {
            Some(blocks) => LevelChunk::from_blocks(pos.x, pos.z, &blocks[..]),
            None => LevelChunk::from_blocks(pos.x, pos.z, &flat()),
        };
        chunk.recalc_heightmap_only();
        level.insert_chunk(Box::new(chunk));
    }
    // Where the scene stands: the harness's origin, `~` in its scripts (the player's feet in a new world).
    let at: Vec<i32> = flag("--at").unwrap_or("0,64,0".into()).split(',').map(str::parse).collect::<Result<_, _>>()?;
    let [bx, by, bz] = at[..] else { return Err("--at takes x,y,z".into()) };
    build(&mut level, &scene, bx, by, bz);
    level.update_lights();
    let (rain, thunder) = match scene.as_str() {
        "rain" | "snow" => (1.0, 0.0),
        "leaves" => (1.0, 1.0),
        _ => (0.0, 0.0),
    };
    level.set_rain_level(rain);
    level.set_thunder_level(thunder);

    // The renderer.
    let gpu = Gpu::headless()?;
    let assets = Assets::locate()?;
    let mut rs = RenderSystem::new(&gpu, &assets)?;
    let mut scene_target = SceneTarget::new(&gpu, &assets)?;
    let mut textures = Textures::new(&rs, assets.clone());
    let mut frame = SkyFrame::new(&mut rs, &assets)?;
    let world_lit = !has("--neutral-light");
    if world_lit {
        frame.world_light = Some(WorldLight::new());
    }
    let shadows = world_lit && !has("--no-shadows");
    let mut shadow = SunShadow::new(&rs, &assets)?;
    let options = TerrainOptions { fancy_graphics: fancy, chunk_fade: 0.0, ..TerrainOptions::default() };
    let mut renderer = LevelRenderer::new(&mut textures, options);
    let mut engine = ParticleEngine::new(Some(&mut textures));
    level.add_listener(Box::new(engine.sink()));
    textures.reload_atlases()?;
    textures.add_game_animations();
    textures.reset_animations(0, &AnimationContext::default());
    colormap::load(&mut textures);
    let mut weather_renderer = WeatherRenderer::new();
    let mut weather = Weather::new();
    let mesh = MeshSettings { fancy, smooth: true, anaglyph: false };

    let mut sky_level = SkyLevelState::new(level.dimension.clone(), seed);
    let day_time = flag("--time").map_or(Ok(6000), |s| s.parse())?;
    sky_level.time = day_time;
    sky_level.fixed_day_time = day_time;
    sky_level.set_weather(rain, thunder);
    let sky_options = SkyOptions { fancy_graphics: fancy, ..SkyOptions::default() };
    let sky_camera = SkyCamera::at(x, y, z, 1.62);
    frame.atmosphere.settle(&sky_level, &sky_camera, &sky_options);

    let benching = flag("--bench");
    let camera = [x, y, z];
    if let Some(count) = &benching {
        bench(&mut level, &mut engine, &mut frame, &textures, mesh, count.parse()?, ticks)?;
    } else {
        // The scene's particles, then the world's ticks: the weather and the wind, the rain, the particles.
        make_particles(&mut engine, &level, &textures, mesh, &scene, camera, bx, by, bz);
    }
    if scene == "chips" {
        // Broken as the harness's `break` breaks them: the chips, then the block gone.
        for i in 0..8 {
            level.set_tile(bx - 7 + i * 2, by, bz - 5, 0);
        }
        level.update_lights();
    }
    for _ in 0..if benching.is_some() { 0 } else { ticks } {
        sky_level.time += 1;
        level.set_time(level.get_time() + 1);
        weather.tick(&mut level, &mut weather_renderer.snow_fall, &mut engine, camera, fancy, true);
        frame.atmosphere.tick(&sky_level, &sky_camera, &sky_options);
        let ctx = ParticleContext {
            wind: Some(&frame.atmosphere.air),
            camera: Some(camera),
            block_atlas: Some(textures.get_block_atlas()),
            mesh,
        };
        engine.tick(&mut level, &ctx);
    }
    println!("{} particles after {ticks} ticks", engine.particles().count());
    for line in engine.describe() {
        println!("{line}");
    }

    // Building the view, then the frame.
    let terrain_camera = TerrainCamera::still(x, y, z);
    renderer.set_level(&rs, &textures, Some(&level), Some(terrain_camera.pos));
    let t = Instant::now();
    while renderer.count_dirty_chunks(false) > 0 {
        rs.begin_frame();
        renderer.prepare_frame(&rs, &textures, &level, &terrain_camera);
        renderer.update_dirty_chunks(&level, &terrain_camera);
        rs.end_frame();
        std::thread::sleep(Duration::from_micros(200));
        if t.elapsed() > Duration::from_secs(120) {
            return Err("the view took too long to build".into());
        }
    }
    let out = OffscreenTarget::new(&gpu, width, height);
    let outer = RenderTarget::new((out.view.clone(), OffscreenTarget::FORMAT), None, None, width, height);
    let a = 0.0;
    let particle_camera = ParticleCamera::still(x, y, z, view.y_rot, view.x_rot);
    let weather_camera = WeatherCamera::still(x, y, z);
    let clouds = !has("--no-clouds");
    let sky = !level.dimension.has_ceiling;
    // The light volume read whole at once, as the harness's screenshot waits for the view to settle.
    renderer.light_volume_mut().set_fill_budget(None);
    let mut cpu = Vec::new();
    let frames = if benching.is_some() { 200 } else { 3 };
    for _ in 0..frames {
        let started = Instant::now();
        rs.begin_frame();
        rs.bind_target(&outer);
        rs.viewport(0, 0, width, height);
        renderer.prepare_frame(&rs, &textures, &level, &terrain_camera);
        let size = (width, height);
        frame.begin(
            &mut rs,
            &mut scene_target,
            &mut textures,
            &sky_level,
            &sky_camera,
            &view,
            &sky_options,
            &NeutralLight,
            a,
            size,
        );
        if world_lit {
            // The light round the camera and the sun's shadow, then the frame's uniforms sent again with them, as
            // WP16's light_scene draws them.
            renderer.light_volume_mut().update(&mut rs, &level, x, y, z, a);
            if shadows {
                shadow.render(&mut rs, &mut renderer, &mut textures, &frame.atmosphere, sky, x, y, z, a, None)?;
            }
            rs.upload_frame();
        }
        let mut layers = engine.frame(particle_camera, a);
        renderer.render_level_with(
            &mut rs,
            &mut scene_target,
            &mut textures,
            &level,
            &terrain_camera,
            0,
            &mut layers,
        )?;
        weather_renderer.render_weather(
            &mut rs,
            &mut textures,
            &level,
            &frame.atmosphere,
            &weather_camera,
            weather.tick,
            a,
            fancy,
        )?;
        frame.finish(&mut rs, &mut scene_target, &mut textures, &sky_level, &sky_camera, &sky_options, a, true, clouds);
        rs.end_frame();
        cpu.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    if benching.is_some() {
        let mut sorted = cpu[20..].to_vec();
        sorted.sort_by(f64::total_cmp);
        println!(
            "drawing {} particles: a frame records and submits in {:.3} ms (median of {}), {:.3} ms at the 95th percentile",
            engine.particles().count(),
            sorted[sorted.len() / 2],
            sorted.len(),
            sorted[sorted.len() * 95 / 100]
        );
    }
    let image = out.read(&gpu);
    if let Some(dir) = Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&out_path, encode_png(&image))?;
    println!("wrote {out_path} ({width}x{height}); frames took {cpu:.2?} ms to record and submit");
    if let Some(other) = flag("--compare") {
        compare(&image, &pc_assets::decode_png(&other, &std::fs::read(&other)?)?);
    }
    Ok(())
}

/// `--compare <png>`: how this frame and another of the same size differ, over the whole and its top and bottom halves
/// (sky and ground): the mean brightness of each, the mean difference of a channel, and the share of pixels with a
/// channel off by more than 24 of 255.
fn compare(a: &pc_assets::RgbaImage, b: &pc_assets::RgbaImage) {
    if (a.width, a.height) != (b.width, b.height) {
        println!("compare: sizes differ");
        return;
    }
    let w = a.width as usize;
    let h = a.height as usize;
    for (name, rows) in [("all", 0..h), ("top", 0..h / 2), ("bottom", h / 2..h)] {
        let (mut sa, mut sb, mut diff, mut off, mut n) = (0.0, 0.0, 0.0, 0usize, 0usize);
        for y in rows {
            for x in 0..w {
                let i = (y * w + x) * 4;
                let pa = &a.pixels[i..i + 3];
                let pb = &b.pixels[i..i + 3];
                sa += pa.iter().map(|&c| c as f64).sum::<f64>() / 3.0;
                sb += pb.iter().map(|&c| c as f64).sum::<f64>() / 3.0;
                let d: Vec<i32> = pa.iter().zip(pb).map(|(&p, &q)| (p as i32 - q as i32).abs()).collect();
                diff += d.iter().sum::<i32>() as f64 / 3.0;
                off += d.iter().any(|&v| v > 24) as usize;
                n += 1;
            }
        }
        let n = n as f64;
        println!(
            "compare {name}: brightness {:.1} against {:.1}, mean difference {:.1}, {:.1}% of pixels off by more than 24",
            sa / n,
            sb / n,
            diff / n,
            off as f64 * 100.0 / n
        );
    }
}

/// A flat chunk as the Java harness makes its world: bedrock, 59 of stone, 3 of dirt, grass at y 63.
fn flat() -> Vec<u8> {
    let mut blocks = vec![0u8; 32768];
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..64 {
                let id = match y {
                    0 => 7,
                    1..=59 => 1,
                    60..=62 => 3,
                    _ => 2,
                };
                blocks[x << 11 | z << 7 | y] = id;
            }
        }
    }
    blocks
}

/// The scene's blocks, round the block x, y, z the camera stands in (the harness's `~` is that block's feet).
fn build(level: &mut Level, scene: &str, x: i32, y: i32, z: i32) {
    let mut set = |dx: i32, dy: i32, dz: i32, id: i32, data: i32| {
        level.set_tile_and_data_raw(x + dx, y + dy, z + dz, id, data);
    };
    match scene {
        "leaves" => {
            // An oak five blocks before the camera, its crown 3 blocks deep.
            for dy in 0..6 {
                set(0, dy, -6, 17, 0);
            }
            for dx in -2..=2 {
                for dz in -8..=-4 {
                    for dy in 3..=5 {
                        if !(dx == 0 && dz == -6 && dy < 6) {
                            set(dx, dy, dz, 18, 0);
                        }
                    }
                }
            }
        }
        "burst" => {
            // A pool of water and one of lava for the bubbles, the splashes and the lava.
            for dx in -3..=-1 {
                for dz in -6..=-4 {
                    set(dx, -1, dz, 9, 0);
                }
            }
            for dx in 1..=3 {
                for dz in -6..=-4 {
                    set(dx, -1, dz, 11, 0);
                }
            }
        }
        "chips" => {
            for (i, id) in [1, 2, 18, 20, 50, 38, 44, 89].into_iter().enumerate() {
                let data = if id == 50 { 5 } else { 0 };
                set(-7 + i as i32 * 2, 0, -5, id, data);
            }
        }
        _ => {}
    }
    for cx in (x - 10) >> 4..=(x + 10) >> 4 {
        for cz in (z - 10) >> 4..=(z + 10) >> 4 {
            level.recalc_heightmap(cx, cz);
        }
    }
}

/// The scene's particles, made as the harness's `particle` command makes them (by name, at the camera), or as a break.
#[allow(clippy::too_many_arguments)]
fn make_particles(
    engine: &mut ParticleEngine,
    level: &Level,
    textures: &Textures,
    mesh: MeshSettings,
    scene: &str,
    camera: [f64; 3],
    x: i32,
    y: i32,
    z: i32,
) {
    let (x, y, z) = (x as f64, y as f64, z as f64);
    let mut by_name = |name: &str, dx: f64, dy: f64, dz: f64, v: [f64; 3], count: i32| {
        let name = ParticleName::of(name).expect("a particle's name");
        for _ in 0..count {
            engine.add_particle(level, Some(camera), name, x + dx, y + dy, z + dz, v[0], v[1], v[2]);
        }
    };
    match scene {
        "burst" => {
            by_name("smoke", -3.0, 0.5, -3.0, [0.0, 0.0, 0.0], 8);
            by_name("largesmoke", -1.5, 0.5, -3.0, [0.0, 0.0, 0.0], 4);
            by_name("flame", 0.0, 0.5, -3.0, [0.0, 0.0, 0.0], 6);
            by_name("explode", 1.5, 0.8, -3.0, [0.0, 0.0, 0.0], 8);
            by_name("reddust", 3.0, 0.3, -3.0, [0.0, 0.0, 0.0], 10);
            by_name("note", -3.0, 1.5, -5.0, [0.3, 0.0, 0.0], 3);
            by_name("heart", -1.5, 1.5, -5.0, [0.0, 0.0, 0.0], 3);
            by_name("portal", 0.0, 1.0, -5.0, [0.5, 0.5, 0.0], 12);
            by_name("snowballpoof", 1.5, 1.2, -5.0, [0.0, 0.0, 0.0], 6);
            by_name("slime", 3.0, 1.2, -5.0, [0.0, 0.0, 0.0], 6);
            by_name("snowshovel", -2.5, 0.3, -2.0, [0.0, 0.0, 0.0], 8);
            by_name("splash", -2.0, 0.0, -5.0, [0.0, 0.0, 0.0], 10);
            by_name("bubble", -2.0, -0.5, -5.0, [0.0, 0.0, 0.0], 8);
            by_name("lava", 2.0, 0.0, -5.0, [0.0, 0.0, 0.0], 4);
            by_name("footstep", 0.0, 0.01, -2.0, [0.0, 0.0, 0.0], 1);
        }
        "leaves" => by_name("leaf", 2.5, 2.9, -5.5, [0.0, 0.0, 0.0], 30),
        "chips" => {
            let atlas = textures.get_block_atlas();
            for (i, id) in [1, 2, 18, 20, 50, 38, 44, 89].into_iter().enumerate() {
                let data = if id == 50 { 5 } else { 0 };
                let mut added = Vec::new();
                let bx = x as i32 - 7 + i as i32 * 2;
                engine.destroy(level, atlas, mesh, bx, y as i32, z as i32 - 5, id, data, &mut added);
            }
        }
        _ => {}
    }
}

/// `--bench`: so many particles of every kind ticking in a gusting wind, the count kept up as they go, timed after a
/// warm-up, as `ParticleRef.java bench` does.
#[allow(clippy::too_many_arguments)]
fn bench(
    level: &mut Level,
    engine: &mut ParticleEngine,
    frame: &mut SkyFrame,
    textures: &Textures,
    mesh: MeshSettings,
    count: usize,
    ticks: i32,
) -> Result<(), Error> {
    let camera = [0.5, 65.62, 0.5];
    let mut r = JavaRandom::new(99);
    let kinds = [
        ParticleName::Smoke,
        ParticleName::Flame,
        ParticleName::Leaf,
        ParticleName::Explode,
        ParticleName::SnowShovel,
        ParticleName::RedDust,
        ParticleName::Splash,
        ParticleName::LargeSmoke,
    ];
    let atlas = textures.get_block_atlas();
    for made in 0..count {
        let k = kinds[made % kinds.len()];
        let (x, yy, z) = (-8.0 + r.next_double() * 16.0, 64.2 + r.next_double() * 6.0, -8.0 + r.next_double() * 16.0);
        engine.add_particle(level, Some(camera), k, x, yy, z, 0.0, 0.0, 0.0);
        if made % 400 == 399 {
            let mut added = Vec::new();
            engine.destroy(level, atlas, mesh, -16 + (made as i32 / 400 % 12) * 2, 64, 14, 1, 0, &mut added);
        }
    }
    let warm = 200;
    let mut timed = Vec::new();
    for t in 0..warm + ticks {
        frame.atmosphere.air.tick(0.6, 0.5 + t as f32 * 0.01);
        let now = engine.particles().count();
        for i in now..count {
            let k = kinds[i % kinds.len()];
            let (x, yy, z) =
                (-8.0 + r.next_double() * 16.0, 64.2 + r.next_double() * 6.0, -8.0 + r.next_double() * 16.0);
            engine.add_particle(level, Some(camera), k, x, yy, z, 0.0, 0.0, 0.0);
        }
        let ctx =
            ParticleContext { wind: Some(&frame.atmosphere.air), camera: Some(camera), block_atlas: Some(atlas), mesh };
        let started = Instant::now();
        engine.tick(level, &ctx);
        if t >= warm {
            timed.push(started.elapsed().as_nanos() as u64);
        }
    }
    timed.sort_unstable();
    let sum: u64 = timed.iter().sum();
    println!(
        "bench {count} {ticks} mean_ms {:.3} median_ms {:.3} ns_per_particle_tick {:.1} (of {} particles at the end)",
        sum as f64 / 1e6 / ticks as f64,
        timed[timed.len() / 2] as f64 / 1e6,
        sum as f64 / ticks as f64 / engine.particles().count() as f64,
        engine.particles().count()
    );
    Ok(())
}
