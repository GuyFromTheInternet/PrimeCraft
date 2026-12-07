//! The core pipeline on a real device: draws through the render system into the scene target, finishes the frame onto
//! an offscreen target and reads it back, with wgpu's validation watching. Skipped where there is no adapter.

use pc_assets::Assets;
use pc_render::gpu::{Gpu, Mode, OffscreenTarget, RenderSystem, RenderTarget, SceneTarget};
use pc_render::tesselator::Tesselator;
use std::path::Path;

fn assets() -> Assets {
    Assets::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"))
}

fn gpu() -> Option<Gpu> {
    match Gpu::headless() {
        Ok(gpu) => Some(gpu),
        Err(e) => {
            eprintln!("no GPU, skipped: {e}");
            None
        }
    }
}

#[test]
fn quads_lines_and_fans_draw_without_validation_errors() {
    let Some(gpu) = gpu() else { return };
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let assets = assets();
    let mut rs = RenderSystem::new(&gpu, &assets).unwrap();
    let mut scene = SceneTarget::new(&gpu, &assets).unwrap();
    let out = OffscreenTarget::new(&gpu, 64, 48);
    let outer = RenderTarget::new((out.view.clone(), OffscreenTarget::FORMAT), None, None, 64, 48);

    rs.begin_frame();
    rs.bind_target(&outer);
    rs.viewport(0, 0, 64, 48);
    scene.begin(&mut rs, 64, 48);
    rs.clear_color(0.0, 0.0, 1.0, 1.0);
    rs.clear(true, true);
    rs.clear_glow();
    rs.matrix_mode(pc_render::gpu::MatrixMode::Projection);
    rs.load_identity();
    rs.ortho(0.0, 64.0, 48.0, 0.0, -10.0, 10.0);
    rs.matrix_mode(pc_render::gpu::MatrixMode::ModelView);
    rs.load_identity();
    rs.disable_cull();

    let mut t = Tesselator::new();
    // A red quad on the left half.
    t.begin();
    t.color_f(1.0, 0.0, 0.0);
    t.vertex(0.0, 0.0, 0.0);
    t.vertex(0.0, 48.0, 0.0);
    t.vertex(32.0, 48.0, 0.0);
    t.vertex(32.0, 0.0, 0.0);
    t.end(&mut rs);
    // A green fan in the right half's top.
    t.begin_mode(Mode::TriangleFan);
    t.color_f(0.0, 1.0, 0.0);
    t.vertex(32.0, 0.0, 0.0);
    t.vertex(32.0, 16.0, 0.0);
    t.vertex(64.0, 16.0, 0.0);
    t.vertex(64.0, 0.0, 0.0);
    t.end(&mut rs);
    // A white line strip, four pixels wide, along the bottom right.
    rs.line_width(4.0);
    t.begin_mode(Mode::LineStrip);
    t.vertex(36.0, 40.0, 0.0);
    t.vertex(60.0, 40.0, 0.0);
    t.vertex(60.0, 30.0, 0.0);
    t.end(&mut rs);

    scene.copy_sky(&mut rs);
    scene.copy_behind(&mut rs);
    scene.finish(&mut rs, true);
    rs.end_frame();
    let image = out.read(&gpu);
    let error = pollster::block_on(scope.pop());
    assert!(error.is_none(), "wgpu validation: {error:?}");

    let at = |x: u32, y: u32| {
        let i = ((y * 64 + x) * 4) as usize;
        [image.pixels[i], image.pixels[i + 1], image.pixels[i + 2]]
    };
    let near = |c: [u8; 3], e: [u8; 3]| c.iter().zip(e).all(|(a, b)| a.abs_diff(b) <= 2);
    assert!(near(at(10, 24), [255, 0, 0]), "red quad: {:?}", at(10, 24));
    assert!(near(at(48, 8), [0, 255, 0]), "green fan: {:?}", at(48, 8));
    assert!(near(at(48, 40), [255, 255, 255]), "white line: {:?}", at(48, 40));
    assert!(near(at(48, 24), [0, 0, 255]), "cleared blue: {:?}", at(48, 24));
}

/// The test scene, with mipmaps and with none: textures stitched, uploaded and animated, the blocks drawn through the
/// core pipeline, blended and finished with the bloom, without a word from wgpu's validation.
#[test]
fn the_test_scene_draws_without_validation_errors() {
    use pc_render::gpu::test_scene::TestScene;
    let Some(gpu) = gpu() else { return };
    for anisotropy in [0, 3] {
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut rs = RenderSystem::new(&gpu, &assets()).unwrap();
        let mut scene = TestScene::new(&mut rs, &gpu, assets(), anisotropy).unwrap();
        let mips = scene.textures().get_block_atlas().get_mip_levels();
        assert_eq!(mips, if anisotropy > 0 { 4 } else { 0 });
        let (w, h) = (160, 90);
        let out = OffscreenTarget::new(&gpu, w, h);
        let outer = RenderTarget::new((out.view.clone(), OffscreenTarget::FORMAT), None, None, w, h);
        for frame in 0..3 {
            rs.begin_frame();
            scene.tick();
            scene.draw(&mut rs, &outer, frame as f32 * 10.0).unwrap();
            rs.end_frame();
        }
        let image = out.read(&gpu);
        let error = pollster::block_on(scope.pop());
        assert!(error.is_none(), "wgpu validation with anisotropy {anisotropy}: {error:?}");
        let at = |x: u32, y: u32| {
            let i = ((y * w + x) * 4) as usize;
            [image.pixels[i], image.pixels[i + 1], image.pixels[i + 2]]
        };
        // The sky's clear colour at the top; the blocks and the floor below it are not.
        assert_eq!(at(80, 2), [135, 173, 242], "sky");
        assert_ne!(at(80, 50), [135, 173, 242], "a block in the middle");
        assert_ne!(at(80, 80), [135, 173, 242], "the floor");
    }
}
