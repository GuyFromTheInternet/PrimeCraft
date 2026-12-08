//! The world's light on a real device: the sun's shadow map drawn and blurred, the light volume sent, the frame lit by
//! the world light, all with wgpu's validation watching, and the pictures checked where the light must show (as the Java
//! harness's `atmosphere` suite checks them). Skipped where there is no adapter.

use pc_assets::{Assets, RgbaImage};
use pc_render::colormap;
use pc_render::gpu::{FrameUniforms, Gpu, OffscreenTarget, RenderSystem, RenderTarget, SceneTarget};
use pc_render::level_renderer::{LevelRenderer, TerrainCamera, TerrainOptions};
use pc_render::light::{SunShadow, WorldLight};
use pc_render::sky::frame::{SkyFrame, SkyView};
use pc_render::sky::{NeutralLight, SkyCamera, SkyLevelState, SkyOptions};
use pc_render::textures::Textures;
use pc_world::chunk::{FlatChunk, LevelChunk};
use pc_world::dimension::{Dimension, DimensionKind};
use pc_world::entity::item::ItemEntity;
use pc_world::item::ItemStack;
use pc_world::level::{Level, LevelInfo};
use std::path::Path;
use std::time::{Duration, Instant};

const SIZE: (u32, u32) = (160, 96);

fn gpu() -> Option<Gpu> {
    match Gpu::headless() {
        Ok(gpu) => Some(gpu),
        Err(e) => {
            eprintln!("no GPU, skipped: {e}");
            None
        }
    }
}

/// A flat field, grass on top at 63, with a stone wall along x from -8 to 8 at z 0, six high: in the morning the sun
/// is in the north (-z), and the wall's shadow falls on the ground south of it.
fn level(kind: DimensionKind) -> Level {
    let mut level = Level::new(LevelInfo::new(0, "light"), kind);
    for cx in -4..4 {
        for cz in -4..4 {
            let mut flat = FlatChunk::zeroed();
            for x in 0..16 {
                for z in 0..16 {
                    let (wx, wz) = (cx * 16 + x, cz * 16 + z);
                    for y in 0..128 {
                        let id = match y {
                            0..=59 => 1,
                            60..=62 => 3,
                            63 => 2,
                            64..=69 if wz == 0 && (-8..=8).contains(&wx) => 1,
                            _ => 0,
                        };
                        flat.blocks[(x << 11 | z << 7 | y) as usize] = id;
                    }
                }
            }
            let mut chunk = LevelChunk::from_flat(cx, cz, &flat);
            chunk.recalc_heightmap_only();
            level.insert_chunk(Box::new(chunk));
        }
    }
    level.update_lights();
    level
}

struct Scene {
    gpu: Gpu,
    rs: RenderSystem,
    scene: SceneTarget,
    textures: Textures,
    frame: SkyFrame,
    shadow: SunShadow,
    renderer: LevelRenderer,
    level: Level,
    out: OffscreenTarget,
    sky_level: SkyLevelState,
    eye: [f64; 3],
    view: SkyView,
}

impl Scene {
    fn new(gpu: Gpu, kind: DimensionKind, dimension: Dimension, eye: [f64; 3], view: SkyView) -> Self {
        let assets = Assets::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"));
        let mut rs = RenderSystem::new(&gpu, &assets).unwrap();
        let scene = SceneTarget::new(&gpu, &assets).unwrap();
        let mut textures = Textures::new(&rs, assets.clone());
        let mut frame = SkyFrame::new(&mut rs, &assets).unwrap();
        frame.world_light = Some(WorldLight::new());
        let shadow = SunShadow::new(&rs, &assets).unwrap();
        let options = TerrainOptions { view_distance: 2, chunk_fade: 0.0, ..TerrainOptions::default() };
        let mut renderer = LevelRenderer::with_threads(&mut textures, options, 2);
        textures.reload_atlases().unwrap();
        colormap::load(&mut textures);
        let level = level(kind);
        renderer.set_level(&rs, &textures, Some(&level), Some(eye));
        renderer.light_volume_mut().set_fill_budget(None);
        let out = OffscreenTarget::new(&gpu, SIZE.0, SIZE.1);
        let sky_level = SkyLevelState::new(dimension, 0);
        let mut s = Self { gpu, rs, scene, textures, frame, shadow, renderer, level, out, sky_level, eye, view };
        let start = Instant::now();
        let camera = s.camera();
        while s.renderer.count_dirty_chunks(false) > 0 {
            assert!(start.elapsed() < Duration::from_secs(120), "the view never finished building");
            s.rs.begin_frame();
            s.renderer.prepare_frame(&s.rs, &s.textures, &s.level, &camera);
            s.renderer.update_dirty_chunks(&s.level, &camera);
            s.rs.end_frame();
            std::thread::sleep(Duration::from_millis(1));
        }
        s
    }

    fn camera(&self) -> TerrainCamera {
        TerrainCamera::still(self.eye[0], self.eye[1], self.eye[2])
    }

    /// Draws a frame at a time of day, with or without the sun's shadow, and reads it back; fails on any validation
    /// error.
    fn draw(&mut self, time: i64, shadows: bool) -> RgbaImage {
        let scope = self.gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        self.sky_level.time = time;
        self.sky_level.fixed_day_time = time;
        self.level.set_time(time);
        let (width, height) = SIZE;
        let outer = RenderTarget::new((self.out.view.clone(), OffscreenTarget::FORMAT), None, None, width, height);
        let options = SkyOptions { view_distance: 2, ..SkyOptions::default() };
        let [x, y, z] = self.eye;
        let camera = SkyCamera::at(x, y, z, 1.62);
        self.frame.atmosphere.settle(&self.sky_level, &camera, &options);
        let terrain_camera = self.camera();
        let rs = &mut self.rs;
        rs.begin_frame();
        rs.bind_target(&outer);
        rs.viewport(0, 0, width, height);
        self.renderer.prepare_frame(rs, &self.textures, &self.level, &terrain_camera);
        let (scene, textures, level) = (&mut self.scene, &mut self.textures, &self.sky_level);
        self.frame.begin(rs, scene, textures, level, &camera, &self.view, &options, &NeutralLight, 0.0, SIZE);
        self.renderer.light_volume_mut().update(rs, &self.level, x, y, z, 0.0);
        let sky = !self.level.dimension.has_ceiling;
        if shadows {
            self.shadow
                .render(rs, &mut self.renderer, textures, &self.frame.atmosphere, sky, x, y, z, 0.0, None)
                .unwrap();
        } else {
            rs.frame.set(FrameUniforms::SHADOW_INFO, 1.0, 0.0, 0.0, 1.0);
        }
        rs.upload_frame();
        self.renderer.render_level(rs, scene, textures, &self.level, &terrain_camera, 0).unwrap();
        self.frame.finish(rs, scene, textures, level, &camera, &options, 0.0, false, false);
        rs.end_frame();
        let image = self.out.read(&self.gpu);
        if let Some(error) = pollster::block_on(scope.pop()) {
            panic!("wgpu validation: {error}");
        }
        image
    }
}

/// The mean brightness of a band of rows, in the middle third of the picture across, 0 to 255.
fn brightness(image: &RgbaImage, rows: std::ops::Range<u32>) -> f64 {
    let mut sum = 0.0;
    let mut n = 0.0;
    for y in rows {
        for x in image.width / 3..image.width * 2 / 3 {
            let i = ((y * image.width + x) * 4) as usize;
            let p = &image.pixels[i..i + 3];
            sum += (p[0] as f64 * 0.3 + p[1] as f64 * 0.59 + p[2] as f64 * 0.11).round();
            n += 1.0;
        }
    }
    sum / n
}

/// Looking straight down at the wall in the morning: the ground just south of it (above it in the picture) is in its
/// shadow and the ground just north of it lit; without the shadow map both are lit alike. Both see the whole sky but for
/// the wall, so only the sun's shadow tells them apart.
#[test]
fn the_sun_casts_the_walls_shadow() {
    let Some(gpu) = gpu() else { return };
    let dimension = Dimension::new(DimensionKind::Normal, 0);
    let mut s = Scene::new(
        gpu,
        DimensionKind::Normal,
        dimension,
        [0.5, 90.0, 0.5],
        SkyView { y_rot: 0.0, x_rot: 90.0, fov: 70.0 },
    );
    if !s.shadow.is_supported() {
        eprintln!("no 32-bit float filtering: no shadows to check");
        return;
    }
    let lit = s.draw(2000, true);
    let unlit = s.draw(2000, false);
    // The wall is 26 blocks below the eye, across the middle of the picture, 16 blocks long: each band is the two to
    // five blocks beside it.
    let (south, north) = (36..44, 52..60);
    let shaded = brightness(&lit, north.clone()) - brightness(&lit, south.clone());
    let plain = brightness(&unlit, north.clone()) - brightness(&unlit, south.clone());
    assert!(
        shaded > 15.0,
        "the wall's shadow: north {:.1}, south {:.1}",
        brightness(&lit, north),
        brightness(&lit, south)
    );
    assert!(
        plain.abs() < 4.0,
        "without shadows: north {:.1}, south {:.1}",
        brightness(&unlit, north),
        brightness(&unlit, south)
    );
    assert!(s.shadow.chunks_drawn() > 0);
    // Again: the shadow holds still from frame to frame.
    let again = s.draw(2000, true);
    assert_eq!(again.pixels, lit.pixels, "the same frame twice");
}

/// At midnight, a torch lying on the ground lights it round it through the light volume, as a torch placed there would.
#[test]
fn a_torch_on_the_ground_lights_it_at_night() {
    let Some(gpu) = gpu() else { return };
    let dimension = Dimension::new(DimensionKind::Normal, 0);
    let mut s = Scene::new(
        gpu,
        DimensionKind::Normal,
        dimension,
        [0.5, 72.0, -12.0],
        SkyView { y_rot: 0.0, x_rot: 90.0, fov: 70.0 },
    );
    let dark = s.draw(18000, true);
    let mut torch = Box::new(ItemEntity::new(&s.level, 0.5, 64.125, -12.0, ItemStack::new(50, 1, 0)));
    let b = &mut torch.entity;
    (b.x_old, b.y_old, b.z_old) = (b.x, b.y, b.z);
    let id = b.id;
    s.level.entities.insert(torch);
    s.level.entities.order.push(id);
    // The light comes on over a few ticks.
    for t in 1..=4 {
        s.draw(18000 + t, true);
    }
    let lit = s.draw(18005, true);
    let middle = 38..58;
    assert!(
        brightness(&lit, middle.clone()) > brightness(&dark, middle.clone()) + 8.0,
        "the torch's light: {:.1} against {:.1} without",
        brightness(&lit, middle.clone()),
        brightness(&dark, middle)
    );
    assert!(
        s.renderer.light_volume().gather_stats().starts_with("L: 1 lights"),
        "{}",
        s.renderer.light_volume().gather_stats()
    );
}

/// Under the Nether's ceiling nothing casts a sun's shadow: the frame says so, and the frame still draws.
#[test]
fn the_nether_has_no_sun_shadow() {
    let Some(gpu) = gpu() else { return };
    let dimension = Dimension::new(DimensionKind::Hell, 0);
    let mut s = Scene::new(
        gpu,
        DimensionKind::Hell,
        dimension,
        [0.5, 90.0, 0.5],
        SkyView { y_rot: 0.0, x_rot: 90.0, fov: 70.0 },
    );
    s.draw(6000, true);
    assert_eq!(s.rs.frame.get(FrameUniforms::SHADOW_INFO), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(s.shadow.chunks_drawn(), 0);
}
