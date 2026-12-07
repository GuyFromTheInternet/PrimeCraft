//! The sky on a real device: every part of it drawn through `SkyFrame` into the scene target and read back, with
//! wgpu's validation watching, and the pictures looked at for what each must show. Skipped where there is no adapter.
//! Drawn without the reference textures, so the moon and the clouds are the game's own placeholders.

use pc_assets::{Assets, RgbaImage};
use pc_render::gpu::{Gpu, OffscreenTarget, RenderSystem, RenderTarget, SceneTarget};
use pc_render::sky::frame::{SkyFrame, SkyView};
use pc_render::sky::{NeutralLight, SkyCamera, SkyLevelState, SkyOptions};
use pc_render::textures::Textures;
use pc_world::dimension::Dimension;
use std::path::Path;

const W: u32 = 160;
const H: u32 = 96;

fn assets() -> Assets {
    Assets::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"))
}

struct Rig {
    gpu: Gpu,
    rs: RenderSystem,
    scene: SceneTarget,
    textures: Textures,
    frame: SkyFrame,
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
        let assets = assets();
        let mut rs = RenderSystem::new(&gpu, &assets).unwrap();
        let scene = SceneTarget::new(&gpu, &assets).unwrap();
        let textures = Textures::new(&rs, assets.clone());
        let mut frame = SkyFrame::new(&mut rs, &assets).unwrap();
        assert!(frame.sky.wait_for_stars(), "the night sky's data could not be read");
        let out = OffscreenTarget::new(&gpu, W, H);
        let outer = RenderTarget::new((out.view.clone(), OffscreenTarget::FORMAT), None, None, W, H);
        Some(Self { gpu, rs, scene, textures, frame, out, outer })
    }

    /// Draws one frame of the sky, and the clouds unless asked not to, and reads it back.
    fn draw(&mut self, level: &SkyLevelState, view: SkyView, options: &SkyOptions) -> RgbaImage {
        self.draw_with(level, view, options, true)
    }

    fn draw_with(&mut self, level: &SkyLevelState, view: SkyView, options: &SkyOptions, clouds: bool) -> RgbaImage {
        let camera = SkyCamera::at(0.5, 65.62, 0.5, 1.62);
        // Held still as the harness holds the world: the weather settled, what is forced kept.
        self.frame.atmosphere.settle(level, &camera, options);
        self.frame.atmosphere.apply_forced();
        self.rs.begin_frame();
        self.rs.bind_target(&self.outer);
        self.rs.viewport(0, 0, W, H);
        let (rs, scene, textures) = (&mut self.rs, &mut self.scene, &mut self.textures);
        self.frame.begin(rs, scene, textures, level, &camera, &view, options, &NeutralLight, 0.0, (W, H));
        self.frame.finish(rs, scene, textures, level, &camera, options, 0.0, true, clouds);
        self.rs.end_frame();
        self.out.read(&self.gpu)
    }
}

fn level(dimension: i32, time: i64) -> SkyLevelState {
    let mut level = SkyLevelState::new(Dimension::get_new(dimension, 42).unwrap(), 42);
    level.time = time;
    level.fixed_day_time = time;
    level
}

fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 3] {
    let at = ((y * image.width + x) * 4) as usize;
    [image.pixels[at], image.pixels[at + 1], image.pixels[at + 2]]
}

/// The brightest pixel of the top half against its median: stars stand out of the night.
fn standout(image: &RgbaImage) -> (u32, u32) {
    let mut lums: Vec<u32> = (0..H / 2)
        .flat_map(|y| (0..W).map(move |x| (x, y)))
        .map(|(x, y)| pixel(image, x, y).iter().map(|&c| c as u32).sum())
        .collect();
    lums.sort();
    (lums[lums.len() / 2], *lums.last().unwrap())
}

#[test]
fn every_part_of_the_sky_draws_without_validation_errors() {
    let Some(mut rig) = Rig::new() else { return };
    let scope = rig.gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let options = SkyOptions::default();
    let up = SkyView { y_rot: 0.0, x_rot: -30.0, fov: 70.0 };

    // Noon: a blue sky, bluer overhead, with the clouds.
    let noon = rig.draw(&level(0, 6000), up, &options);
    let top = pixel(&noon, W / 2, 2);
    assert!(top[2] > 200 && top[2] > top[0] + 60, "noon's sky is blue: {top:?}");

    // Midnight: dark, with stars, the Milky Way and the moon (straight up).
    let mut midnight = level(0, 18000);
    let night = rig.draw(&midnight, SkyView { y_rot: 0.0, x_rot: -45.0, fov: 70.0 }, &options);
    let (median, brightest) = standout(&night);
    assert!(median < 80, "midnight is dark: {median}");
    assert!(brightest > median + 30, "stars stand out: {brightest} against {median}");
    let moon = rig.draw_with(&midnight, SkyView { y_rot: 0.0, x_rot: -90.0, fov: 40.0 }, &options, false);
    let face = pixel(&moon, W / 2, H / 2);
    assert!(face.iter().all(|&c| c > 150), "the full moon is overhead at midnight: {face:?}");

    // The shooting star, the aurora, the mist and the rainbow, forced on; thunder; fast clouds; light pollution.
    let atm = &mut rig.frame.atmosphere;
    atm.add_shooting_star(1, 0.5);
    atm.forced_aurora = 1.0;
    atm.apply_forced();
    rig.draw(&midnight, SkyView { y_rot: 90.0, x_rot: -10.0, fov: 70.0 }, &options);
    let atm = &mut rig.frame.atmosphere;
    atm.clear_forced();
    atm.forced_mist = 1.0;
    atm.forced_wetness = 1.0;
    atm.apply_forced();
    rig.draw(&level(0, 1000), SkyView { y_rot: 0.0, x_rot: -10.0, fov: 70.0 }, &options);
    rig.frame.atmosphere.clear_forced();
    midnight.set_weather(1.0, 1.0);
    let fast = SkyOptions { fancy_graphics: false, light_pollution: 7, view_distance: 3, ..options };
    rig.draw(&midnight, up, &fast);

    // The Nether: no sky, its fog's colour all over.
    let nether = rig.draw(&level(-1, 6000), up, &options);
    let fog = pixel(&nether, W / 2, H / 2);
    assert!(fog[0] > fog[1] + 20 && fog[0] > fog[2] + 20, "the Nether is red: {fog:?}");

    if let Some(error) = pollster::block_on(scope.pop()) {
        panic!("wgpu validation: {error}");
    }
}
