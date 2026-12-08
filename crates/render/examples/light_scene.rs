//! Draws a world offscreen into a PNG in PrimeCraft's light (WP16): the world's light for the time of day and the
//! weather, the light round the camera with its moving lights, and the sun's shadows; and times the light's passes.
//!
//! ```sh
//! cargo run -p pc-render --example light_scene -- target/compare/light.png --time 6000
//! cargo run -p pc-render --example light_scene -- target/compare/night.png --save target/java-harness/saves/harness \
//!     --flat --pos 0.5,70,0.5 --pitch 25 --time 18000
//! cargo run -p pc-render --release --example light_scene -- target/compare/light.png --frames 600
//! ```
//!
//! The world is read from a b1.7.3 save (`--save <world folder>`, such as one the Java harness wrote with
//! `world save`), with the light it was saved with, or else built here: a flat field with a hut lit by torches, a lava
//! pool, glowstone, fire, a jack-o'-lantern, a tree and a wall to cast shadows, and a cave, lit by the game's light
//! engine. `--flat` gives the level and the sky the harness's flat dimension (one plains biome); `--seed` sets the
//! seed (0, as the harness's).
//!
//! Flags: `--size WxH` (854x480); `--pos x,y,z` (the eyes, 0.5,70,0.5); `--yaw`, `--pitch` and `--fov` in degrees, as the
//! Java harness's camera has them (0, 25, 70); `--time` (6000, noon); `--rain` and `--thunder` (0 to 1); `--torches n`
//! scatters n torches lying on the ground as moving lights, and `--sand` drops a few falling blocks; `--no-shadows`;
//! `--no-clouds`; `--view-distance 0..3`; `--frames <n>` to time that many frames, turning `--spin` degrees a frame.
//!
//! With `PRIMECRAFT_REFERENCE_TEXTURES=D:/Downoloads/MinecraftMod` the blocks wear the Java game's textures; keep such
//! pictures under `target/`, never in git.

use pc_assets::{Assets, encode_png};
use pc_render::colormap;
use pc_render::gpu::frame_profiler::{self, FrameProfiler};
use pc_render::gpu::{FrameUniforms, Gpu, OffscreenTarget, RenderSystem, RenderTarget, SceneTarget};
use pc_render::level_renderer::{LevelRenderer, TerrainCamera, TerrainOptions};
use pc_render::light::{SunShadow, WorldLight};
use pc_render::ptexture::AnimationContext;
use pc_render::sky::frame::{SkyFrame, SkyView, terrain_reach};
use pc_render::sky::{NeutralLight, SkyCamera, SkyLevelState, SkyOptions};
use pc_render::textures::Textures;
use pc_storage::RegionFile;
use pc_world::chunk::{FlatChunk, LevelChunk};
use pc_world::dimension::{Dimension, DimensionKind};
use pc_world::entity::item::{FallingBlock, ItemEntity};
use pc_world::item::ItemStack;
use pc_world::level::{Level, LevelInfo};
use pc_world::light::LightState;
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

type Error = Box<dyn std::error::Error>;

/// The harness's flat world: bedrock, 59 of stone, 3 of dirt, grass on top at 63.
const FLAT_LAYERS: &str = "1*7,59*1,3*3,1*2";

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
    let out_path = args.first().filter(|a| !a.starts_with("--")).cloned().unwrap_or("target/compare/light.png".into());
    let (width, height) = flag("--size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or((854u32, 480u32));
    let seed: i64 = flag("--seed").map_or(Ok(0), |s| s.parse())?;
    let [x, y, z] = triple("--pos", "0.5,70,0.5")?;
    let options = TerrainOptions {
        view_distance: flag("--view-distance").map_or(Ok(0), |s| s.parse())?,
        chunk_fade: 0.0,
        ..TerrainOptions::default()
    };
    let sky_options = SkyOptions { view_distance: options.view_distance, ..SkyOptions::default() };
    let view = SkyView { y_rot: number("--yaw", 0.0)?, x_rot: number("--pitch", 25.0)?, fov: number("--fov", 70.0)? };
    let spin = number("--spin", 0.0)?;
    let frames: u32 = flag("--frames").map_or(Ok(0), |s| s.parse())?;
    let shadows = !has("--no-shadows");
    let radius = terrain_reach(options.view_distance) as i32 / 16 + 3;

    // The world.
    let dimension =
        if has("--flat") { Dimension::flat(FLAT_LAYERS, seed)? } else { Dimension::new(DimensionKind::Normal, seed) };
    let mut level = Level::new(LevelInfo::new(seed, "light"), dimension.kind.clone());
    let (cx, cz) = ((x.floor() as i32) >> 4, (z.floor() as i32) >> 4);
    match flag("--save") {
        Some(dir) => {
            let n = load_save(&mut level, Path::new(&dir), cx, cz, radius)?;
            println!("read {n} chunks from {dir}");
        }
        None => {
            build_scene(&mut level, cx, cz, radius);
            let t = Instant::now();
            level.update_lights();
            println!("built and lit the scene in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let torches: usize = flag("--torches").map_or(Ok(0), |s| s.parse())?;
    add_entities(&mut level, torches, has("--sand"), x, z);

    // The renderer.
    let gpu = Gpu::headless()?;
    println!("adapter: {}", pc_render::gpu::describe().unwrap_or("?"));
    let assets = Assets::locate()?;
    let mut rs = RenderSystem::new(&gpu, &assets)?;
    let mut scene = SceneTarget::new(&gpu, &assets)?;
    let mut textures = Textures::new(&rs, assets.clone());
    let mut frame = SkyFrame::new(&mut rs, &assets)?;
    frame.world_light = Some(WorldLight::new());
    let mut shadow = SunShadow::new(&rs, &assets)?;
    let mut renderer = LevelRenderer::new(&mut textures, options);
    textures.reload_atlases()?;
    textures.add_game_animations();
    textures.reset_animations(0, &AnimationContext::default());
    colormap::load(&mut textures);

    let mut sky_level = SkyLevelState::new(dimension.clone(), seed);
    sky_level.time = flag("--time").map_or(Ok(6000), |s| s.parse())?;
    sky_level.fixed_day_time = sky_level.time;
    sky_level.set_weather(number("--rain", 0.0)?, number("--thunder", 0.0)?);
    level.set_time(sky_level.time);
    let sky_camera = SkyCamera::at(x, y, z, 1.62);
    let camera = TerrainCamera::still(x, y, z);
    frame.atmosphere.settle(&sky_level, &sky_camera, &sky_options);
    frame.atmosphere.apply_forced();

    // The view built, as the harness's screenshot waits for it.
    renderer.set_level(&rs, &textures, Some(&level), Some(camera.pos));
    let t = Instant::now();
    while renderer.count_dirty_chunks(false) > 0 {
        rs.begin_frame();
        renderer.prepare_frame(&rs, &textures, &level, &camera);
        renderer.update_dirty_chunks(&level, &camera);
        rs.end_frame();
        std::thread::sleep(Duration::from_micros(200));
        if t.elapsed() > Duration::from_secs(300) {
            return Err("the view took more than five minutes to build".into());
        }
    }
    println!("built the view in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);

    let out = OffscreenTarget::new(&gpu, width, height);
    let outer = RenderTarget::new((out.view.clone(), OffscreenTarget::FORMAT), None, None, width, height);
    let clouds = !has("--no-clouds");
    let sky = !level.dimension.has_ceiling;
    // The world's clock runs a tick a frame while the view settles, so that the moving lights come on (over three
    // ticks); the sky stays at its time of day.
    let start_time = sky_level.time;
    let mut tick = 0;
    let mut draw = |rs: &mut RenderSystem,
                    frame: &mut SkyFrame,
                    renderer: &mut LevelRenderer,
                    level: &mut Level,
                    view: &SkyView,
                    advance: bool|
     -> Result<usize, Error> {
        if advance {
            tick += 1;
            level.set_time(start_time + tick);
        }
        let level = &*level;
        rs.begin_frame();
        rs.bind_target(&outer);
        rs.viewport(0, 0, width, height);
        renderer.prepare_frame(rs, &textures, level, &camera);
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
            (width, height),
        );
        // The light round the camera and the sun's shadow. The Java drew them before the sky, once the atmosphere was
        // prepared, which SkyFrame::begin does here; drawn after it they come out the same, and the frame's uniforms
        // go up again with them.
        renderer.light_volume_mut().update(rs, level, x, y, z, 0.0);
        if shadows {
            shadow.render(rs, renderer, &mut textures, &frame.atmosphere, sky, x, y, z, 0.0, None)?;
        }
        rs.upload_frame();
        let drawn = renderer.render_level(rs, &mut scene, &mut textures, level, &camera, 0)?;
        frame.finish(rs, &mut scene, &mut textures, &sky_level, &sky_camera, &sky_options, 0.0, true, clouds);
        rs.end_frame();
        Ok(drawn)
    };

    if frames > 0 {
        // Warm: every chunk read into the light volume at the game's pace.
        for _ in 0..60 {
            draw(&mut rs, &mut frame, &mut renderer, &mut level, &view, true)?;
        }
        rs.profiler.set_enabled(true, true);
        let first = rs.profiler.current_frame();
        let mut cpu = Vec::new();
        let mut uploads = 0u64;
        let all = Instant::now();
        let mut v = view;
        for _ in 0..frames {
            let t = Instant::now();
            draw(&mut rs, &mut frame, &mut renderer, &mut level, &v, false)?;
            cpu.push(t.elapsed().as_secs_f64() * 1000.0);
            uploads += renderer.light_volume().last_update().1;
            v.y_rot += spin;
        }
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        report(&rs.profiler, first, frames, &mut cpu, all.elapsed().as_secs_f64() * 1000.0 / frames as f64);
        println!("light volume: {} bytes sent a frame on average", uploads / frames as u64);
        rs.profiler.set_enabled(false, false);
    }

    // The picture: the volume read whole first, as the harness's screenshot waits for the view to settle, and the
    // moving lights come on.
    renderer.light_volume_mut().set_fill_budget(None);
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    for _ in 0..4 {
        draw(&mut rs, &mut frame, &mut renderer, &mut level, &view, true)?;
    }
    let drawn = draw(&mut rs, &mut frame, &mut renderer, &mut level, &view, false)?;
    let image = out.read(&gpu);
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(format!("wgpu validation: {error}").into());
    }
    if let Some(dir) = Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&out_path, encode_png(&image))?;
    println!("wrote {out_path} ({width}x{height}): {drawn} sections drawn");
    println!("{}", renderer.light_volume().gather_stats());
    println!("{}", shadow.gather_stats());
    let info = rs.frame.get(FrameUniforms::SHADOW_INFO);
    println!(
        "shadow info: depth {:.1} blocks, on {}, toward the light {:.3} {:.3}",
        info[0], info[1], info[2], info[3]
    );
    Ok(())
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
            chunk.light_state = LightState::Joined;
            level.insert_chunk(Box::new(chunk));
            count += 1;
        }
    }
    Ok(count)
}

/// The scene's block at a place: ground 63 high, and the scene south of the origin (`--save` draws the harness's own
/// build of the same, `target/compare/wp16/scene.txt`).
fn scene_block(x: i32, y: i32, z: i32) -> (u8, u8) {
    let mut block = (
        if y == 0 {
            7
        } else if y <= 59 {
            1
        } else if y <= 62 {
            3
        } else if y == 63 {
            2
        } else {
            0
        },
        0,
    );
    let inside = |x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32| {
        (x0..=x1).contains(&x) && (y0..=y1).contains(&y) && (z0..=z1).contains(&z)
    };
    // A hut of cobblestone with a doorway, a window, and torches inside and by the door.
    if inside(2, 64, 12, 8, 68, 18) {
        let wall = x == 2 || x == 8 || z == 12 || z == 18 || y == 68;
        block = (if wall { 4 } else { 0 }, 0);
        if x == 5 && z == 12 && y <= 65 {
            block = (0, 0);
        }
        if x == 2 && z == 15 && y == 66 {
            block = (20, 0);
        }
        if (x, y, z) == (5, 64, 15) {
            block = (50, 5);
        }
    }
    if (x, y, z) == (4, 66, 11) {
        block = (50, 4);
    }
    // Lava, glowstone, fire on netherrack, a jack-o'-lantern.
    if inside(-6, 63, 12, -3, 63, 15) {
        block = (11, 0);
    }
    if inside(-1, 64, 20, -1, 65, 20) {
        block = (89, 0);
    }
    if (x, y, z) == (-4, 63, 20) {
        block = (87, 0);
    }
    if (x, y, z) == (-4, 64, 20) {
        block = (51, 0);
    }
    if (x, y, z) == (0, 64, 22) {
        block = (91, 2);
    }
    // A tree and a wall, to cast shadows; slabs over posts.
    if inside(-10, 67, 8, -6, 70, 12) {
        block = (18, 0);
    }
    if inside(-8, 64, 10, -8, 69, 10) {
        block = (17, 0);
    }
    if inside(10, 64, 20, 16, 68, 20) {
        block = (1, 0);
    }
    if inside(-3, 69, 24, 3, 69, 28) {
        block = (44, 0);
    }
    if (x == -3 || x == 3) && (z == 24 || z == 28) && (64..=68).contains(&y) {
        block = (85, 0);
    }
    block
}

/// The scene's chunks within `radius` of chunk cx, cz, unlit.
fn build_scene(level: &mut Level, cx: i32, cz: i32, radius: i32) {
    for x in cx - radius..=cx + radius {
        for z in cz - radius..=cz + radius {
            let mut flat = FlatChunk::zeroed();
            for lx in 0..16 {
                for lz in 0..16 {
                    for y in 0..128 {
                        let (id, data) = scene_block(x * 16 + lx, y, z * 16 + lz);
                        let i = (lx << 11 | lz << 7 | y) as usize;
                        flat.blocks[i] = id;
                        flat.data[i >> 1] |= data << ((i & 1) * 4);
                    }
                }
            }
            let mut chunk = LevelChunk::from_flat(x, z, &flat);
            chunk.recalc_heightmap_only();
            level.insert_chunk(Box::new(chunk));
        }
    }
}

/// Moving lights for the light volume: torches lying round the camera, and sand falling in front of it.
fn add_entities(level: &mut Level, torches: usize, sand: bool, x: f64, z: f64) {
    let add = |level: &mut Level, e: Box<dyn pc_world::entity::Entity>| {
        let id = e.base().id;
        level.entities.insert(e);
        level.entities.order.push(id);
    };
    for i in 0..torches {
        let a = i as f64 * 2.4;
        let r = 3.0 + i as f64 * 1.3;
        let torch = ItemEntity::new(level, x + a.cos() * r, 64.125, z + 8.0 + a.sin() * r, ItemStack::new(50, 1, 0));
        let mut torch = Box::new(torch);
        let b = &mut torch.entity;
        (b.x_old, b.y_old, b.z_old) = (b.x, b.y, b.z);
        add(level, torch);
    }
    if sand {
        for (i, (dx, h)) in [(-2.0, 66.6), (0.0, 68.3), (2.0, 70.1)].into_iter().enumerate() {
            let mut block = Box::new(FallingBlock::new(level, x + dx, h, z + 6.5 + i as f64, 12));
            let b = &mut block.entity;
            (b.x_old, b.y_old, b.z_old) = (b.x, b.y, b.z);
            add(level, block);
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
        ("light volume", frame_profiler::LIGHT_VOLUME),
        ("shadow", frame_profiler::SHADOW),
        ("sky", frame_profiler::SKY),
        ("terrain", frame_profiler::TERRAIN),
        ("translucent", frame_profiler::TRANSLUCENT),
        ("post", frame_profiler::POST),
    ];
    let kept = frames.min(120);
    let first = first + (frames - kept) as u64;
    let mut gpu = [0u64; 6];
    let mut cpu_ns = [0u64; 6];
    let mut counted = 0;
    for frame in first..first + kept as u64 {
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
        let cpu_ms = cpu_ns[i] as f64 / kept as f64 / 1.0e6;
        if counted > 0 {
            let gpu_ms = gpu[i] as f64 / counted as f64 / 1.0e6;
            println!("{name}: CPU {cpu_ms:.3} ms, GPU {gpu_ms:.3} ms a frame");
        } else {
            println!("{name}: CPU {cpu_ms:.3} ms a frame (no GPU timings)");
        }
    }
}
