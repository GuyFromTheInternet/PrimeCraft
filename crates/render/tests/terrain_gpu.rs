//! The terrain on a real device: generated chunks built on the builder threads, drawn through the frame's order with
//! wgpu's validation watching, and the picture checked to be the same to the bit every way of drawing it (as the Java
//! harness's `faceculling` and `chunkfade` suites check). Skipped where there is no adapter.

use pc_assets::{Assets, RgbaImage};
use pc_render::colormap;
use pc_render::gpu::frame_profiler;
use pc_render::gpu::{Gpu, OffscreenTarget, RenderSystem, RenderTarget, SceneTarget};
use pc_render::level_renderer::{LevelRenderer, TerrainCamera, TerrainOptions};
use pc_render::sky::frame::{SkyFrame, SkyView};
use pc_render::sky::{NeutralLight, SkyCamera, SkyLevelState, SkyOptions};
use pc_render::textures::Textures;
use pc_world::chunk::LevelChunk;
use pc_world::dimension::{Dimension, DimensionKind};
use pc_world::level::{Level, LevelInfo};
use std::path::Path;
use std::time::{Duration, Instant};

const SIZE: (u32, u32) = (192, 108);
const EYE: [f64; 3] = [8.5, 84.0, 8.5];

fn gpu() -> Option<Gpu> {
    match Gpu::headless() {
        Ok(gpu) => Some(gpu),
        Err(e) => {
            eprintln!("no GPU, skipped: {e}");
            None
        }
    }
}

/// Seed 42's terrain round the origin, before population, lit down each column.
fn level() -> Level {
    let mut level = Level::new(LevelInfo::new(42, "terrain"), DimensionKind::Normal);
    let dimension = Dimension::get_new(0, 42).unwrap();
    let source = pc_worldgen::level_source_for(&dimension, 42);
    for x in -6..=6 {
        for z in -6..=6 {
            let mut chunk = LevelChunk::from_blocks(x, z, &source.generate(x, z)[..]);
            chunk.recalc_heightmap_columns(false);
            level.insert_chunk(Box::new(chunk));
        }
    }
    level
}

struct Scene {
    gpu: Gpu,
    rs: RenderSystem,
    scene: SceneTarget,
    textures: Textures,
    frame: SkyFrame,
    renderer: LevelRenderer,
    level: Level,
    out: OffscreenTarget,
    sky_level: SkyLevelState,
    view: SkyView,
}

impl Scene {
    fn new(gpu: Gpu, chunk_fade: f32) -> Self {
        let assets = Assets::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"));
        let mut rs = RenderSystem::new(&gpu, &assets).unwrap();
        let scene = SceneTarget::new(&gpu, &assets).unwrap();
        let mut textures = Textures::new(&rs, assets.clone());
        let frame = SkyFrame::new(&mut rs, &assets).unwrap();
        let options = TerrainOptions { view_distance: 2, chunk_fade, ..TerrainOptions::default() };
        let mut renderer = LevelRenderer::with_threads(&mut textures, options, 2);
        textures.reload_atlases().unwrap();
        colormap::load(&mut textures);
        let level = level();
        renderer.set_level(&rs, &textures, Some(&level), Some(EYE));
        let out = OffscreenTarget::new(&gpu, SIZE.0, SIZE.1);
        let mut sky_level = SkyLevelState::new(Dimension::get_new(0, 42).unwrap(), 42);
        sky_level.time = 6000;
        sky_level.fixed_day_time = 6000;
        let view = SkyView { y_rot: 30.0, x_rot: 25.0, fov: 70.0 };
        let mut s = Self { gpu, rs, scene, textures, frame, renderer, level, out, sky_level, view };
        s.build_all();
        s
    }

    fn camera() -> TerrainCamera {
        TerrainCamera::still(EYE[0], EYE[1], EYE[2])
    }

    /// Runs frames without drawing until every section in the view is built.
    fn build_all(&mut self) {
        let start = Instant::now();
        while self.renderer.count_dirty_chunks(false) > 0 {
            assert!(start.elapsed() < Duration::from_secs(120), "the view never finished building");
            self.rs.begin_frame();
            self.renderer.prepare_frame(&self.rs, &self.textures, &self.level, &Self::camera());
            self.renderer.update_dirty_chunks(&self.level, &Self::camera());
            self.rs.end_frame();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Draws a frame and reads it back; fails on any validation error. Returns the picture and the sections drawn.
    fn draw(&mut self) -> (RgbaImage, usize) {
        let scope = self.gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let (width, height) = SIZE;
        let outer = RenderTarget::new((self.out.view.clone(), OffscreenTarget::FORMAT), None, None, width, height);
        let options = SkyOptions { view_distance: 2, ..SkyOptions::default() };
        let camera = SkyCamera::at(EYE[0], EYE[1], EYE[2], 1.62);
        let rs = &mut self.rs;
        rs.begin_frame();
        rs.bind_target(&outer);
        rs.viewport(0, 0, width, height);
        self.renderer.prepare_frame(rs, &self.textures, &self.level, &Self::camera());
        let (scene, textures, level) = (&mut self.scene, &mut self.textures, &self.sky_level);
        self.frame.begin(rs, scene, textures, level, &camera, &self.view, &options, &NeutralLight, 0.0, SIZE);
        let drawn = self.renderer.render_level(rs, scene, textures, &self.level, &Self::camera(), 0).unwrap();
        self.frame.finish(rs, scene, textures, level, &camera, &options, 0.0, true, false);
        rs.end_frame();
        let image = self.out.read(&self.gpu);
        if let Some(error) = pollster::block_on(scope.pop()) {
            panic!("wgpu validation: {error}");
        }
        (image, drawn)
    }

    /// The vertices the last frame drew, by the profiler's count.
    fn vertices(&self) -> u64 {
        self.rs.profiler.counter(self.rs.profiler.current_frame() - 1, frame_profiler::DRAW_VERTICES)
    }
}

#[test]
fn the_terrain_draws_the_same_every_way() {
    let Some(gpu) = gpu() else { return };
    let mut s = Scene::new(gpu, 0.0);
    s.rs.profiler.set_enabled(true, false);
    let (first, drawn) = s.draw();
    let vertices = s.vertices();
    assert!(drawn > 20, "only {drawn} sections drawn");
    let stats = s.renderer.gather_stats1();
    assert!(stats.starts_with("C: "), "{stats}");
    // Not all sky: the ground fills the lower half of the picture.
    let row = (SIZE.1 - 4) as usize * SIZE.0 as usize * 4;
    let ground = &first.pixels[row..row + SIZE.0 as usize * 4];
    assert!(ground.chunks(4).any(|p| p[2] < p[1]), "no ground drawn: {:?}", &ground[..16]);

    let (again, _) = s.draw();
    assert!(first.pixels == again.pixels, "two frames of a still view differ");

    // A call per section where the device draws many at once.
    let multi = s.renderer.terrain().buffer().unwrap().multi_draw();
    s.renderer.terrain_mut().buffer_mut().unwrap().set_multi_draw(false);
    let (single, _) = s.draw();
    assert!(first.pixels == single.pixels, "drawing a section a call changes the picture (multi-draw was {multi})");
    s.renderer.terrain_mut().buffer_mut().unwrap().set_multi_draw(true);

    // Every face, not only those that can face the eye.
    s.renderer.terrain_mut().face_culling = false;
    let (faces, _) = s.draw();
    assert!(first.pixels == faces.pixels, "leaving out the faces turned away changes the picture");
    let all_faces = s.vertices();
    assert!(vertices * 10 < all_faces * 9, "face culling left {vertices} vertices of {all_faces}");
    s.renderer.terrain_mut().face_culling = true;

    // The frustum alone, without the search for what can be seen.
    s.renderer.terrain_mut().occlusion_culling = false;
    let (frustum, drawn_all) = s.draw();
    assert!(first.pixels == frustum.pixels, "occlusion culling changes the picture");
    assert!(drawn_all > drawn, "occlusion culling drew {drawn} sections, the frustum alone {drawn_all}");
    eprintln!("{drawn} sections of {drawn_all} in the frustum; {vertices} vertices of {all_faces} with every face");
}

#[test]
fn a_changed_block_shows_in_the_next_frame_and_fades_settle() {
    let Some(gpu) = gpu() else { return };
    let mut s = Scene::new(gpu, 2.0);
    s.renderer.settle_fades();
    let (settled, _) = s.draw();

    // Glowstone in the middle of the view, just below the eyes: built at once, as it is near.
    let (x, y, z) = (12, 80, 14);
    s.level.set_tile_and_data_raw(x, y, z, 89, 0);
    s.renderer.tile_changed(x, y, z);
    let (changed, _) = s.draw();
    assert_eq!(s.renderer.count_dirty_chunks(false), 0, "the change waits to be built");
    assert!(settled.pixels != changed.pixels, "the new block does not show");

    // Every section fading in from halfway, the clock held: the picture differs; settled, it is the same again.
    s.level.set_tile_and_data_raw(x, y, z, 0, 0);
    s.renderer.tile_changed(x, y, z);
    s.draw();
    s.renderer.terrain_mut().hold_fades(true);
    let fading = s.renderer.terrain_mut().restart_fades(0.5, false, 0, 0, 0);
    assert!(fading > 20, "{fading} sections fading");
    let (half, _) = s.draw();
    assert!(s.renderer.is_fading());
    assert!(half.pixels != settled.pixels, "sections halfway faded in look settled");
    s.renderer.terrain_mut().hold_fades(false);
    s.renderer.settle_fades();
    let (after, _) = s.draw();
    assert!(after.pixels == settled.pixels, "the settled picture differs after a fade");
}
