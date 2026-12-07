//! Draws the world's terrain offscreen into a PNG, as the game's frame draws it (the sky, the terrain, the clouds), and
//! times building the view and drawing it.
//!
//! ```sh
//! cargo run -p pc-render --example terrain_scene -- target/compare/terrain.png --pos 0.5,80,0.5 --yaw 30 --pitch 20
//! cargo run -p pc-render --example terrain_scene -- target/compare/saved.png --save target/java-harness/saves/terrain
//! cargo run -p pc-render --release --example terrain_scene -- target/compare/terrain.png --frames 600
//! ```
//!
//! The world is either generated (`--seed`, 42; the terrain's shape, its surfaces and caves, without trees, ores or
//! anything else population adds) or read from a b1.7.3 save (`--save <world folder>`, such as one the Java harness
//! wrote with `world save`), the chunks within `--radius` chunks of the camera (the view's reach and two more). A
//! generated world is lit here as the game's light engine would leave it once settled (WP08 brings that engine): sky
//! light down every column, then both layers spread out, a block's light less what each block takes; a saved world
//! keeps the light it was saved with. `--gallery x,y,z` lays out every kind of block on a stone floor there, in rows of
//! 16, two blocks apart.
//!
//! Flags: `--size WxH` (854x480); `--pos x,y,z` (the eyes); `--yaw`, `--pitch` and `--fov` in degrees, as the Java
//! harness's camera has them; `--time` (noon); `--view-distance 0..3`; `--fast`; `--no-smooth`; `--no-clouds`;
//! `--threads <n>`; `--frames <n>` to time that many frames, turning `--spin` degrees a frame (0).
//!
//! With `PRIMECRAFT_REFERENCE_TEXTURES=D:/Downoloads/MinecraftMod` the blocks wear the Java game's textures; keep such
//! pictures under `target/`, never in git.

use pc_assets::{Assets, encode_png};
use pc_render::colormap;
use pc_render::gpu::frame_profiler::{self, FrameProfiler};
use pc_render::gpu::{Gpu, OffscreenTarget, RenderSystem, RenderTarget, SceneTarget};
use pc_render::level_renderer::{LevelRenderer, TerrainCamera, TerrainOptions};
use pc_render::ptexture::AnimationContext;
use pc_render::sky::frame::{SkyFrame, SkyView, terrain_reach};
use pc_render::sky::{NeutralLight, SkyCamera, SkyLevelState, SkyOptions};
use pc_render::textures::Textures;
use pc_storage::RegionFile;
use pc_world::block::blocks;
use pc_world::chunk::{FlatChunk, LevelChunk};
use pc_world::dimension::{Dimension, DimensionKind};
use pc_world::level::{Level, LevelInfo};
use pc_world::light::LightLayer;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant};

type Error = Box<dyn std::error::Error>;

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let has = |name: &str| args.iter().any(|a| a == name);
    let number =
        |name: &str, default: f32| -> Result<f32, Error> { Ok(flag(name).map_or(Ok(default), |s| s.parse())?) };
    let triple = |name: &str, default: &str| -> Result<[f64; 3], Error> {
        let v: Vec<f64> = flag(name).unwrap_or(default.into()).split(',').map(str::parse).collect::<Result<_, _>>()?;
        let [x, y, z] = v[..] else { return Err(format!("{name} takes x,y,z").into()) };
        Ok([x, y, z])
    };
    let out_path =
        args.first().filter(|a| !a.starts_with("--")).cloned().unwrap_or("target/compare/terrain.png".into());
    let (width, height) = flag("--size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or((854u32, 480u32));
    let seed: i64 = flag("--seed").map_or(Ok(42), |s| s.parse())?;
    let [x, y, z] = triple("--pos", "0.5,80,0.5")?;
    let options = TerrainOptions {
        view_distance: flag("--view-distance").map_or(Ok(0), |s| s.parse())?,
        fancy_graphics: !has("--fast"),
        ambient_occlusion: !has("--no-smooth"),
        anaglyph_3d: false,
        chunk_fade: 0.0,
    };
    let sky_options = SkyOptions {
        view_distance: options.view_distance,
        fancy_graphics: options.fancy_graphics,
        ..SkyOptions::default()
    };
    let mut view =
        SkyView { y_rot: number("--yaw", 0.0)?, x_rot: number("--pitch", 15.0)?, fov: number("--fov", 70.0)? };
    let spin = number("--spin", 0.0)?;
    let frames: u32 = flag("--frames").map_or(Ok(0), |s| s.parse())?;
    let threads: usize =
        flag("--threads").map_or(Ok(pc_render::terrain::terrain_builder::default_threads()), |s| s.parse())?;
    let radius: i32 =
        flag("--radius").map_or(Ok(terrain_reach(options.view_distance) as i32 / 16 + 3), |s| s.parse())?;

    // The world.
    let started = Instant::now();
    let (cx, cz) = ((x.floor() as i32) >> 4, (z.floor() as i32) >> 4);
    let mut level = Level::new(LevelInfo::new(seed, "terrain"), DimensionKind::Normal);
    let lit = match flag("--save") {
        Some(dir) => {
            let n = load_save(&mut level, Path::new(&dir), cx, cz, radius)?;
            println!("read {n} chunks from {dir} in {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
            true
        }
        None => {
            generate(&mut level, seed, cx, cz, radius);
            println!(
                "generated {} chunks of seed {seed} in {:.0} ms",
                (2 * radius + 1) * (2 * radius + 1),
                started.elapsed().as_secs_f64() * 1000.0
            );
            false
        }
    };
    if let Some(at) = flag("--gallery") {
        let v: Vec<i32> = at.split(',').map(str::parse).collect::<Result<_, _>>()?;
        let [gx, gy, gz] = v[..] else { return Err("--gallery takes x,y,z".into()) };
        gallery(&mut level, gx, gy, gz);
    }
    if !lit || has("--gallery") {
        let t = Instant::now();
        light(&mut level, cx, cz, radius);
        println!("lit in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    }

    // The renderer.
    let gpu = Gpu::headless()?;
    println!("adapter: {}", pc_render::gpu::describe().unwrap_or("?"));
    let assets = Assets::locate()?;
    let mut rs = RenderSystem::new(&gpu, &assets)?;
    let mut scene = SceneTarget::new(&gpu, &assets)?;
    let mut textures = Textures::new(&rs, assets.clone());
    let mut frame = SkyFrame::new(&mut rs, &assets)?;
    let mut renderer = LevelRenderer::with_threads(&mut textures, options, threads);
    textures.reload_atlases()?;
    textures.add_game_animations();
    textures.reset_animations(0, &AnimationContext::default());
    colormap::load(&mut textures);

    let mut sky_level = SkyLevelState::new(Dimension::get_new(0, seed).ok_or("no overworld")?, seed);
    sky_level.time = flag("--time").map_or(Ok(6000), |s| s.parse())?;
    sky_level.fixed_day_time = sky_level.time;
    let sky_camera = SkyCamera::at(x, y, z, 1.62);
    let camera = TerrainCamera::still(x, y, z);
    frame.atmosphere.settle(&sky_level, &sky_camera, &sky_options);
    frame.atmosphere.apply_forced();

    // Building the view: on the builder threads, the game thread taking copies of the world and putting what comes
    // back on the card, as the game's frames would, but without drawing.
    let t = Instant::now();
    renderer.set_level(&rs, &textures, Some(&level), Some(camera.pos));
    let mut rounds = 0;
    while renderer.count_dirty_chunks(false) > 0 {
        rs.begin_frame();
        renderer.prepare_frame(&rs, &textures, &level, &camera);
        renderer.update_dirty_chunks(&level, &camera);
        rs.end_frame();
        rounds += 1;
        std::thread::sleep(Duration::from_micros(200));
        if t.elapsed() > Duration::from_secs(300) {
            return Err("the view took more than five minutes to build".into());
        }
    }
    let built = t.elapsed().as_secs_f64();
    let sections = renderer.terrain_mut().take_updates();
    println!(
        "built the view on {threads} threads in {:.0} ms ({rounds} rounds): {sections} sections, {:.0} a second",
        built * 1000.0,
        sections as f64 / built
    );
    println!("{}", renderer.terrain_mut().take_build_times(rounds.max(1)));

    let out = OffscreenTarget::new(&gpu, width, height);
    let outer = RenderTarget::new((out.view.clone(), OffscreenTarget::FORMAT), None, None, width, height);
    let clouds = !has("--no-clouds");
    let mut draw = |rs: &mut RenderSystem, frame: &mut SkyFrame, view: &SkyView| -> Result<usize, Error> {
        rs.begin_frame();
        rs.bind_target(&outer);
        rs.viewport(0, 0, width, height);
        renderer.prepare_frame(rs, &textures, &level, &camera);
        let size = (width, height);
        frame.begin(
            rs,
            &mut scene,
            &mut textures,
            &sky_level,
            &sky_camera,
            view,
            &sky_options,
            &NeutralLight,
            0.0,
            size,
        );
        let drawn = renderer.render_level(rs, &mut scene, &mut textures, &level, &camera, 0)?;
        frame.finish(rs, &mut scene, &mut textures, &sky_level, &sky_camera, &sky_options, 0.0, true, clouds);
        rs.end_frame();
        Ok(drawn)
    };

    if frames > 0 {
        rs.profiler.set_enabled(true, true);
        let first = rs.profiler.current_frame();
        let mut cpu = Vec::new();
        let all = Instant::now();
        let mut v = view;
        for _ in 0..frames {
            let t = Instant::now();
            draw(&mut rs, &mut frame, &v)?;
            cpu.push(t.elapsed().as_secs_f64() * 1000.0);
            v.y_rot += spin;
        }
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        report(&rs.profiler, first, frames, &mut cpu, all.elapsed().as_secs_f64() * 1000.0 / frames as f64);
        rs.profiler.set_enabled(false, false);
    }

    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    view.y_rot = number("--yaw", 0.0)?;
    let drawn = draw(&mut rs, &mut frame, &view)?;
    let image = out.read(&gpu);
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(format!("wgpu validation: {error}").into());
    }
    if let Some(dir) = Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&out_path, encode_png(&image))?;
    println!("wrote {out_path} ({width}x{height}): {drawn} sections drawn");
    println!("{}", renderer.gather_stats1());
    println!("{}", renderer.gather_terrain_stats());
    Ok(())
}

/// The terrain of the chunks within `radius` of chunk cx, cz, as the level source makes it before population.
fn generate(level: &mut Level, seed: i64, cx: i32, cz: i32, radius: i32) {
    let dimension = Dimension::get_new(0, seed).expect("the overworld");
    let source = pc_worldgen::level_source_for(&dimension, seed);
    let positions: Vec<pc_core::pos::ChunkPos> = (cx - radius..=cx + radius)
        .flat_map(|x| (cz - radius..=cz + radius).map(move |z| pc_core::pos::ChunkPos { x, z }))
        .collect();
    for (pos, made) in positions.iter().zip(source.generate_parallel(&positions)) {
        let mut chunk = LevelChunk::from_blocks(pos.x, pos.z, &made[..]);
        chunk.recalc_heightmap_only();
        level.insert_chunk(Box::new(chunk));
    }
}

/// Reads the chunks within `radius` of chunk cx, cz from a b1.7.3 world folder's region files: their blocks, data and
/// light as saved. Returns how many it read.
fn load_save(level: &mut Level, dir: &Path, cx: i32, cz: i32, radius: i32) -> Result<usize, Error> {
    let mut regions: HashMap<(i32, i32), Option<RegionFile>> = HashMap::new();
    let mut count = 0;
    for x in cx - radius..=cx + radius {
        for z in cz - radius..=cz + radius {
            let region = regions.entry((x >> 5, z >> 5)).or_insert_with(|| {
                let path = dir.join("region").join(format!("r.{}.{}.mcr", x >> 5, z >> 5));
                path.exists().then(|| RegionFile::open(path).ok()).flatten()
            });
            let Some(region) = region else { continue };
            let Some(raw) = region.read_chunk(x & 31, z & 31)? else { continue };
            let (_, root) = raw.read_nbt()?;
            let tag = root.get_compound("Level");
            let flat = FlatChunk {
                blocks: tag.get_byte_array("Blocks").to_vec(),
                data: tag.get_byte_array("Data").to_vec(),
                sky_light: tag.get_byte_array("SkyLight").to_vec(),
                block_light: tag.get_byte_array("BlockLight").to_vec(),
            };
            if flat.blocks.len() != 32768 || flat.data.len() != 16384 {
                return Err(format!("chunk {x} {z} is not a b1.7.3 chunk").into());
            }
            let mut chunk = LevelChunk::from_flat(x, z, &flat);
            chunk.recalc_heightmap_only();
            level.insert_chunk(Box::new(chunk));
            count += 1;
        }
    }
    Ok(count)
}

/// Every kind of block, data 0, on a floor of stone with air above, in rows of 16 two blocks apart from x, y, z.
fn gallery(level: &mut Level, x0: i32, y0: i32, z0: i32) {
    let ids: Vec<i32> = (1..256).filter(|&id| blocks().get(id).is_some()).collect();
    let rows = ids.len().div_ceil(16) as i32;
    for x in x0 - 2..x0 + 33 {
        for z in z0 - 2..z0 + rows * 2 + 1 {
            level.set_tile_and_data_raw(x, y0 - 1, z, 1, 0);
            for y in y0..y0 + 6 {
                level.set_tile_and_data_raw(x, y, z, 0, 0);
            }
        }
    }
    for (i, id) in ids.into_iter().enumerate() {
        let (x, z) = (x0 + (i as i32 % 16) * 2, z0 + (i as i32 / 16) * 2);
        level.set_tile_and_data_raw(x, y0, z, id, 0);
    }
}

/// Lights the chunks within `radius` of chunk cx, cz as the light engine leaves them once settled: sky light 15 at and
/// above each column's height, block light at what each block gives off, and from there each layer spreads to the six
/// neighbours, less what the block it spreads into takes (at least 1). Nothing comes in from beyond the chunks.
fn light(level: &mut Level, cx: i32, cz: i32, radius: i32) {
    let w = ((2 * radius + 1) * 16) as usize;
    let (x0, z0) = ((cx - radius) * 16, (cz - radius) * 16);
    let at = |x: usize, y: usize, z: usize| (x * w + z) * 128 + y;
    let mut tiles = vec![0u8; w * w * 128];
    for x in 0..w {
        for z in 0..w {
            for y in 0..128 {
                tiles[at(x, y, z)] = level.get_tile(x0 + x as i32, y as i32, z0 + z as i32) as u8;
            }
        }
    }
    let light_block = &blocks().light_block;
    let emission = &blocks().light_emission;
    let heights: Vec<usize> = (0..w * w)
        .map(|c| {
            let (x, z) = (c / w, c % w);
            (0..128).rev().find(|&y| light_block[tiles[at(x, y, z)] as usize] != 0).map_or(0, |y| y + 1)
        })
        .collect();
    let spread = |values: &mut Vec<u8>, queue: &mut VecDeque<usize>| {
        while let Some(i) = queue.pop_front() {
            let (x, y, z) = (i / 128 / w, i % 128, i / 128 % w);
            let l = values[i] as i32;
            let neighbours = [
                (x > 0).then(|| i - w * 128),
                (x + 1 < w).then_some(i + w * 128),
                (z > 0).then(|| i - 128),
                (z + 1 < w).then_some(i + 128),
                (y > 0).then(|| i - 1),
                (y < 127).then_some(i + 1),
            ];
            for n in neighbours.into_iter().flatten() {
                let to = l - light_block[tiles[n] as usize].max(1);
                if to > values[n] as i32 {
                    values[n] = to as u8;
                    queue.push_back(n);
                }
            }
        }
    };
    let mut sky = vec![0u8; tiles.len()];
    let mut queue = VecDeque::new();
    for x in 0..w {
        for z in 0..w {
            let h = heights[x * w + z];
            let mut top = h;
            for (nx, nz) in [(x.wrapping_sub(1), z), (x + 1, z), (x, z.wrapping_sub(1)), (x, z + 1)] {
                if nx < w && nz < w {
                    top = top.max(heights[nx * w + nz]);
                }
            }
            for y in h..128 {
                sky[at(x, y, z)] = 15;
                if y <= top {
                    queue.push_back(at(x, y, z));
                }
            }
        }
    }
    spread(&mut sky, &mut queue);
    let mut block = vec![0u8; tiles.len()];
    for (i, &t) in tiles.iter().enumerate() {
        if emission[t as usize] > 0 {
            block[i] = emission[t as usize] as u8;
            queue.push_back(i);
        }
    }
    spread(&mut block, &mut queue);
    for x in 0..w {
        for z in 0..w {
            let (wx, wz) = (x0 + x as i32, z0 + z as i32);
            let Some(chunk) = level.get_chunk_mut(wx >> 4, wz >> 4) else { continue };
            for y in 0..128 {
                chunk.set_brightness_raw(LightLayer::Sky, wx & 15, y as i32, wz & 15, sky[at(x, y, z)] as i32);
                chunk.set_brightness_raw(LightLayer::Block, wx & 15, y as i32, wz & 15, block[at(x, y, z)] as i32);
            }
        }
    }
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
    let sections = [
        ("sky", frame_profiler::SKY),
        ("cull", frame_profiler::CULL),
        ("chunk update", frame_profiler::CHUNK_UPDATE),
        ("terrain", frame_profiler::TERRAIN),
        ("translucent", frame_profiler::TRANSLUCENT),
        ("clouds", frame_profiler::CLOUDS),
        ("post", frame_profiler::POST),
    ];
    // The profiler keeps the last 128 frames.
    let kept = frames.min(120);
    let first = first + (frames - kept) as u64;
    let mut gpu = [0u64; 7];
    let mut cpu_ns = [0u64; 7];
    let mut calls = 0;
    let mut vertices = 0;
    let mut counted = 0;
    for frame in first..first + kept as u64 {
        for (i, (_, section)) in sections.iter().enumerate() {
            cpu_ns[i] += profiler.cpu_nanos(frame, *section);
        }
        calls += profiler.counter(frame, frame_profiler::DRAW_CALLS);
        vertices += profiler.counter(frame, frame_profiler::DRAW_VERTICES);
        if profiler.has_gpu_record(frame) {
            for (i, (_, section)) in sections.iter().enumerate() {
                gpu[i] += profiler.gpu_nanos(frame, *section);
            }
            counted += 1;
        }
    }
    for (i, (name, _)) in sections.iter().enumerate() {
        let cpu_ms = cpu_ns[i] as f64 / kept as f64 / 1.0e6;
        if counted > 0 {
            let gpu_ms = gpu[i] as f64 / counted as f64 / 1.0e6;
            println!("{name}: CPU {cpu_ms:.3} ms, GPU {gpu_ms:.3} ms a frame");
        } else {
            println!("{name}: CPU {cpu_ms:.3} ms a frame (no GPU timings)");
        }
    }
    println!("{} draw calls and {} vertices a frame", calls / kept as u64, vertices / kept as u64);
}
