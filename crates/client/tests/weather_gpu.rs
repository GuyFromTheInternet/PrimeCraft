//! Particles and weather on a real device: a small flat world with every kind of particle in it, rain falling and,
//! in a snowy world, snow, drawn through the game's frame (the sky, the terrain with the particles at their marks, the
//! weather, the clouds), lit by the world's light (WP16's `WorldLight`, the light volume and the sun's shadow), with
//! wgpu's validation watching, and the pictures checked for what each must show. Skipped where there is no adapter.
//! Drawn without the reference textures: the particles wear generated placeholders.

use pc_assets::{Assets, RgbaImage};
use pc_client::particle::particle_engine::ParticleName;
use pc_client::particle::{ParticleCamera, ParticleContext, ParticleEngine};
use pc_client::weather::Weather;
use pc_render::colormap;
use pc_render::gpu::{Gpu, OffscreenTarget, RenderSystem, RenderTarget, SceneTarget};
use pc_render::level_renderer::{LevelRenderer, TerrainCamera, TerrainOptions};
use pc_render::light::{SunShadow, WorldLight};
use pc_render::sky::frame::{SkyFrame, SkyView};
use pc_render::sky::{NeutralLight, SkyCamera, SkyLevelState, SkyOptions};
use pc_render::terrain::block_renderer::MeshSettings;
use pc_render::textures::Textures;
use pc_render::weather::weather_renderer::{WeatherCamera, WeatherRenderer};
use pc_world::biome::{self, BiomeSource};
use pc_world::chunk::LevelChunk;
use pc_world::dimension::{DimensionKind, FlatLayers};
use pc_world::level::{Level, LevelInfo};
use std::path::Path;
use std::time::{Duration, Instant};

const W: u32 = 192;
const H: u32 = 108;
const EYE: [f64; 3] = [0.5, 65.62, 0.5];

/// A flat world of 7 x 7 chunks round the origin, lit; snowy all over if asked, else plains.
fn world(snowy: bool) -> Level {
    let mut level = Level::new(LevelInfo::new(0, "weather"), DimensionKind::Flat(FlatLayers::default_layers()));
    if snowy {
        level.dimension.biome_source = BiomeSource::fixed(&biome::TUNDRA, 0.0, 0.5);
    }
    let mut blocks = vec![0u8; 32768];
    for x in 0..16 {
        for z in 0..16 {
            for y in 0..64 {
                blocks[x << 11 | z << 7 | y] = if y == 63 { 2 } else { 1 };
            }
        }
    }
    for cx in -3..=3 {
        for cz in -3..=3 {
            let mut chunk = LevelChunk::from_blocks(cx, cz, &blocks);
            chunk.recalc_heightmap_only();
            level.insert_chunk(Box::new(chunk));
        }
    }
    level.update_lights();
    level
}

struct Rig {
    gpu: Gpu,
    rs: RenderSystem,
    scene: SceneTarget,
    textures: Textures,
    frame: SkyFrame,
    renderer: LevelRenderer,
    shadow: SunShadow,
    engine: ParticleEngine,
    weather: WeatherRenderer,
    out: OffscreenTarget,
    outer: RenderTarget,
}

impl Rig {
    fn new() -> Option<Self> {
        let gpu = match Gpu::headless() {
            Ok(gpu) => gpu,
            Err(e) => {
                eprintln!("no GPU, skipped: {e}");
                return None;
            }
        };
        let assets = Assets::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"));
        let mut rs = RenderSystem::new(&gpu, &assets).unwrap();
        let scene = SceneTarget::new(&gpu, &assets).unwrap();
        let mut textures = Textures::new(&rs, assets.clone());
        let mut frame = SkyFrame::new(&mut rs, &assets).unwrap();
        frame.world_light = Some(WorldLight::new());
        let shadow = SunShadow::new(&rs, &assets).unwrap();
        let options = TerrainOptions { view_distance: 3, chunk_fade: 0.0, ..TerrainOptions::default() };
        let mut renderer = LevelRenderer::with_threads(&mut textures, options, 2);
        renderer.light_volume_mut().set_fill_budget(None);
        let engine = ParticleEngine::new(Some(&mut textures));
        textures.reload_atlases().unwrap();
        colormap::load(&mut textures);
        let out = OffscreenTarget::new(&gpu, W, H);
        let outer = RenderTarget::new((out.view.clone(), OffscreenTarget::FORMAT), None, None, W, H);
        let weather = WeatherRenderer::new();
        Some(Self { gpu, rs, scene, textures, frame, renderer, shadow, engine, weather, out, outer })
    }

    /// Ticks the world (the wind, the rain, the particles), builds the view if the world is `fresh` (its light volume
    /// read whole, which is slow in a test build, so once a world) and draws a frame of it.
    fn draw(&mut self, level: &mut Level, fresh: bool, rain: f32, ticks: i32, particles: bool) -> RgbaImage {
        let mut sky = SkyLevelState::new(level.dimension.clone(), 0);
        sky.time = 6000;
        sky.fixed_day_time = 6000;
        sky.set_weather(rain, 0.0);
        level.set_rain_level(rain);
        let options = SkyOptions::default();
        let camera = SkyCamera::at(EYE[0], EYE[1], EYE[2], 1.62);
        self.frame.atmosphere.settle(&sky, &camera, &options);
        let mut weather = Weather::new();
        let mesh = MeshSettings::default();
        for _ in 0..ticks {
            weather.tick(level, &mut self.weather.snow_fall, &mut self.engine, EYE, true, true);
            self.frame.atmosphere.tick(&sky, &camera, &options);
            let ctx = ParticleContext {
                wind: Some(&self.frame.atmosphere.air),
                camera: Some(EYE),
                block_atlas: Some(self.textures.get_block_atlas()),
                mesh,
            };
            self.engine.tick(level, &ctx);
        }
        if !particles {
            self.engine.set_level();
        }
        let terrain_camera = TerrainCamera::still(EYE[0], EYE[1], EYE[2]);
        if fresh {
            self.renderer.set_level(&self.rs, &self.textures, Some(level), Some(terrain_camera.pos));
        }
        let started = Instant::now();
        while self.renderer.count_dirty_chunks(false) > 0 && started.elapsed() < Duration::from_secs(60) {
            self.rs.begin_frame();
            self.renderer.prepare_frame(&self.rs, &self.textures, level, &terrain_camera);
            self.renderer.update_dirty_chunks(level, &terrain_camera);
            self.rs.end_frame();
            std::thread::sleep(Duration::from_millis(1));
        }
        let view = SkyView { y_rot: 180.0, x_rot: 10.0, fov: 70.0 };
        let (rs, scene, textures) = (&mut self.rs, &mut self.scene, &mut self.textures);
        rs.begin_frame();
        rs.bind_target(&self.outer);
        rs.viewport(0, 0, W, H);
        self.renderer.prepare_frame(rs, textures, level, &terrain_camera);
        self.frame.begin(rs, scene, textures, &sky, &camera, &view, &options, &NeutralLight, 0.0, (W, H));
        // The light round the camera and the sun's shadow, then the frame's uniforms sent again with them.
        let [x, y, z] = EYE;
        self.renderer.light_volume_mut().update(rs, level, x, y, z, 0.0);
        let atmosphere = &self.frame.atmosphere;
        self.shadow.render(rs, &mut self.renderer, textures, atmosphere, true, x, y, z, 0.0, None).unwrap();
        rs.upload_frame();
        let particle_camera = ParticleCamera::still(EYE[0], EYE[1], EYE[2], view.y_rot, view.x_rot);
        let mut layers = self.engine.frame(particle_camera, 0.0);
        self.renderer.render_level_with(rs, scene, textures, level, &terrain_camera, 0, &mut layers).unwrap();
        let weather_camera = WeatherCamera::still(EYE[0], EYE[1], EYE[2]);
        let atmosphere = &self.frame.atmosphere;
        self.weather.render_weather(rs, textures, level, atmosphere, &weather_camera, weather.tick, 0.0, true).unwrap();
        self.frame.finish(rs, scene, textures, &sky, &camera, &options, 0.0, true, false);
        rs.end_frame();
        self.out.read(&self.gpu)
    }
}

/// How many pixels differ between two pictures by more than a little.
fn differing(a: &RgbaImage, b: &RgbaImage) -> usize {
    a.pixels
        .chunks(4)
        .zip(b.pixels.chunks(4))
        .filter(|(p, q)| p.iter().zip(*q).any(|(x, y)| x.abs_diff(*y) > 8))
        .count()
}

#[test]
fn particles_rain_and_snow_draw_without_validation_errors() {
    let Some(mut rig) = Rig::new() else { return };
    let scope = rig.gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);

    // Every kind of particle before the camera, in clear weather, against the same view without them.
    let mut level = world(false);
    let plain = rig.draw(&mut level, true, 0.0, 0, false);
    let names = [
        "smoke",
        "largesmoke",
        "flame",
        "explode",
        "reddust",
        "note",
        "heart",
        "portal",
        "snowballpoof",
        "slime",
        "snowshovel",
        "splash",
        "lava",
        "footstep",
        "leaf",
    ];
    for (i, name) in names.iter().enumerate() {
        let x = -3.0 + (i % 5) as f64 * 1.5;
        let z = -3.0 - (i / 5) as f64 * 1.5;
        let name = ParticleName::of(name).unwrap();
        for _ in 0..4 {
            rig.engine.add_particle(&level, Some(EYE), name, x, 64.6, z, 0.0, 0.0, 0.0);
        }
    }
    let atlas = rig.textures.get_block_atlas();
    let mut added = Vec::new();
    rig.engine.destroy(&level, atlas, MeshSettings::default(), 2, 64, -4, 1, 0, &mut added);
    let with_particles = rig.draw(&mut level, false, 0.0, 2, true);
    let shown = differing(&plain, &with_particles);
    assert!(shown > 200, "the particles changed only {shown} pixels");

    // Rain: the streaks and the splashes.
    rig.engine.set_level();
    let rain = rig.draw(&mut level, false, 1.0, 20, true);
    let wet = differing(&plain, &rain);
    assert!(wet > W as usize * H as usize / 4, "the rain changed only {wet} pixels");

    // Snow, in a snowy world: the flakes, drawn by their own program.
    rig.engine.set_level();
    rig.weather.set_level();
    let mut snowy = world(true);
    let calm = rig.draw(&mut snowy, true, 0.0, 0, false);
    rig.weather.set_level();
    let snow = rig.draw(&mut snowy, false, 1.0, 20, false);
    assert!(rig.weather.snow_fall.snowy_columns() > 0, "no snowy columns round the camera");
    let flakes = differing(&calm, &snow);
    assert!(flakes > 100, "the snow changed only {flakes} pixels");

    if let Some(error) = pollster::block_on(scope.pop()) {
        panic!("wgpu validation: {error}");
    }
}
