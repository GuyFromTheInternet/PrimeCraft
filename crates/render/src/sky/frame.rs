//! The sky's part of a frame (Java: from `GameRenderer`: `renderLevel`'s start and its clouds, `setupClearColor`,
//! `setupCamera`, `writeCamera` and `setupFog`).
//!
//! Until WP17 ports `GameRenderer`, this is what draws a frame of the level: the atmosphere written into the frame's
//! uniforms, the scene target begun and cleared to the fog's colour, the camera set up, the sky drawn and copied for
//! the far edge of the world to fade into ([`SkyFrame::begin`]); then, once the world is drawn (WP14), the clouds and
//! the finished picture laid onto the target ([`SkyFrame::finish`]). It takes the camera entity's place and turn rather
//! than an entity, and what its eyes are in ([`SkyFrame::camera_in`]); it draws through one eye (the 3D Anaglyph
//! option's two eyes are `GameRenderer`'s loop), and leaves out the camera's bobbing and hurt shake (WP17).

use super::atmosphere::Atmosphere;
use super::cloud_renderer::CloudRenderer;
use super::sky_renderer::{SkyRenderer, anaglyph_color};
use super::{SkyCamera, SkyLevel, SkyOptions, WorldLightColor};
use crate::gpu::frame_profiler::{CLOUDS, POST, SKY};
use crate::gpu::{FrameUniforms, GpuError, MatrixMode, RenderSystem, SceneTarget};
use crate::light::WorldLight;
use crate::textures::Textures;
use pc_assets::Assets;
use pc_core::mth;
use std::f32::consts::PI;

/// Where the far edge of the world starts to fade into the sky, as a share of the terrain's reach.
const EDGE_FADE_START: f32 = 0.6;

/// Which way the camera looks: the camera entity's turn at the partial tick, in degrees, and the field of view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyView {
    /// Round to the left from looking along +z (`yRot`).
    pub y_rot: f32,
    /// Down from level (`xRot`).
    pub x_rot: f32,
    pub fov: f32,
}

impl Default for SkyView {
    fn default() -> Self {
        Self { y_rot: 0.0, x_rot: 0.0, fov: 70.0 }
    }
}

impl SkyView {
    /// `Entity.getViewVector`: the direction the camera looks in.
    pub fn view_vector(&self) -> [f32; 3] {
        let y_cos = mth::cos(-self.y_rot * 0.017_453_292 - PI);
        let y_sin = mth::sin(-self.y_rot * 0.017_453_292 - PI);
        let x_cos = -mth::cos(-self.x_rot * 0.017_453_292);
        let x_sin = mth::sin(-self.x_rot * 0.017_453_292);
        [y_sin * x_cos, x_sin, y_cos * x_cos]
    }
}

/// How far the terrain reaches at a view distance (WP14's `TerrainRenderer.getTerrainReach`, for the grid it builds:
/// `64 << 3 - viewDistance` blocks, at most 400, in sections of 16, and one more).
pub fn terrain_reach(view_distance: i32) -> f32 {
    let dist = (64 << (3 - view_distance.clamp(0, 3))).min(400);
    let view_sections = dist / 16 + 1;
    (view_sections * 8 - 12).max(16) as f32
}

/// The atmosphere and what draws it: see the module documentation.
pub struct SkyFrame {
    pub atmosphere: Atmosphere,
    pub sky: SkyRenderer,
    pub clouds: CloudRenderer,
    /// WP16: the world's light (`GameRenderer.worldLight`). While it is set, [`Self::begin`] brings it up to date with
    /// the atmosphere and the frame is lit and fogged by it, in place of the light passed in.
    pub world_light: Option<WorldLight>,
    /// What the camera's eyes are in, this frame (`isUnderLiquid`): water or lava fill the view with their murk. The
    /// client sets it from its player (WP13).
    pub camera_in: CameraMedium,
    /// The fog's colour this frame, as `setupClearColor` left it.
    fog: [f32; 3],
}

/// What the camera's eyes are in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMedium {
    #[default]
    Air,
    Water,
    Lava,
}

impl SkyFrame {
    pub fn new(rs: &mut RenderSystem, assets: &Assets) -> Result<Self, GpuError> {
        Ok(Self {
            atmosphere: Atmosphere::new(),
            sky: SkyRenderer::new(rs, assets)?,
            clouds: CloudRenderer::new(),
            world_light: None,
            camera_in: CameraMedium::Air,
            fog: [0.0; 3],
        })
    }

    /// The fog's colour this frame (`GameRenderer`'s `fr`, `fg` and `fb`).
    pub fn fog_color(&self) -> [f32; 3] {
        self.fog
    }

    /// Readies the frame and draws the sky: the start of `renderLevel`, up to the world. Binds the scene target, whose
    /// picture [`Self::finish`] lays onto the target bound now.
    #[allow(clippy::too_many_arguments)]
    pub fn begin(
        &mut self,
        rs: &mut RenderSystem,
        scene: &mut SceneTarget,
        textures: &mut Textures,
        level: &dyn SkyLevel,
        camera: &SkyCamera,
        view: &SkyView,
        options: &SkyOptions,
        light: &dyn WorldLightColor,
        a: f32,
        size: (u32, u32),
    ) {
        let (width, height) = (size.0.max(1), size.1.max(1));
        rs.enable_cull();
        rs.enable_depth_test();
        self.atmosphere.prepare(a, level, camera);
        // WP16: the world's light follows the atmosphere here (worldLight.update), and lights the frame.
        let mut world_light = self.world_light.take();
        if let Some(world_light) = &mut world_light {
            world_light.update(&self.atmosphere, level.dimension().has_ceiling, &mut rs.frame);
        }
        let light: &dyn WorldLightColor = match &world_light {
            Some(world_light) => world_light,
            None => light,
        };
        self.atmosphere.write_frame(&mut rs.frame, light);
        rs.begin_section(SKY);
        scene.begin(rs, width, height);
        rs.viewport(0, 0, width, height);
        self.setup_clear_color(rs, level, view, options, light);
        rs.clear(true, true);
        rs.clear_glow();
        rs.enable_cull();
        setup_camera(rs, view, options, width, height);
        self.write_camera(rs, camera, options, a, width, height);
        self.setup_fog(rs, -1, level, options);
        self.sky.render(rs, textures, &self.atmosphere, level, options, a, height);
        scene.copy_sky(rs);
        rs.enable_fog();
        self.setup_fog(rs, 1, level, options);
        rs.end_section(SKY);
        self.world_light = world_light;
    }

    /// Draws the clouds and lays the finished picture, with its bloom if wanted, onto the target that was bound when
    /// the frame began: the end of `renderLevel`, after the world.
    #[allow(clippy::too_many_arguments)]
    pub fn finish(
        &mut self,
        rs: &mut RenderSystem,
        scene: &mut SceneTarget,
        textures: &mut Textures,
        level: &dyn SkyLevel,
        camera: &SkyCamera,
        options: &SkyOptions,
        a: f32,
        bloom: bool,
        clouds: bool,
    ) {
        rs.glow_mask(true);
        rs.begin_section(CLOUDS);
        rs.disable_fog();
        self.setup_fog(rs, 0, level, options);
        rs.enable_fog();
        if clouds && !level.dimension().foggy {
            self.clouds.render(rs, textures, &self.atmosphere, level, camera, options, 0, a);
        }
        rs.disable_fog();
        self.setup_fog(rs, 1, level, options);
        rs.end_section(CLOUDS);
        rs.begin_section(POST);
        scene.finish(rs, bloom);
        rs.end_section(POST);
    }

    /// The colour of the fog looking ahead, and of the empty space behind the world it is cleared to: the sky along
    /// the horizon the way the camera looks, the murk under water or in lava, or the Nether's slow glow.
    fn setup_clear_color(
        &mut self,
        rs: &mut RenderSystem,
        level: &dyn SkyLevel,
        view: &SkyView,
        options: &SkyOptions,
        light: &dyn WorldLightColor,
    ) {
        let c = if self.camera_in == CameraMedium::Water {
            self.atmosphere.liquid_color(false, light)
        } else if self.camera_in == CameraMedium::Lava {
            self.atmosphere.liquid_color(true, light)
        } else if level.dimension().foggy {
            self.atmosphere.nether_fog_color()
        } else {
            let look = view.view_vector();
            self.atmosphere.fog_color(look[0], look[1], look[2], light)
        };
        self.fog = if options.anaglyph3d { anaglyph_color(c[0], c[1], c[2]) } else { c };
        rs.clear_color(self.fog[0], self.fog[1], self.fog[2], 0.0);
    }

    /// Tells the shaders where the camera is and how it looks, for the fog and the world's light: the view turned back
    /// into the world, the camera's place, the size of the view, and how far it reaches before the world fades away.
    fn write_camera(
        &self,
        rs: &mut RenderSystem,
        camera: &SkyCamera,
        options: &SkyOptions,
        a: f32,
        width: u32,
        height: u32,
    ) {
        let a = a as f64;
        let x = camera.xo + (camera.x - camera.xo) * a;
        let y = camera.y_old + (camera.y - camera.y_old) * a;
        let z = camera.zo + (camera.z - camera.zo) * a;
        let view_inverse = rs.get_model_view().inverse();
        let frame = &mut rs.frame;
        frame.set_matrix(FrameUniforms::VIEW_INVERSE, &view_inverse);
        frame.set(FrameUniforms::CAMERA, x as f32, y as f32, z as f32, self.atmosphere.time);
        let (w, h) = (width as f32, height as f32);
        frame.set(FrameUniforms::VIEWPORT, w, h, 1.0 / w, 1.0 / h);
        let reach = terrain_reach(options.view_distance);
        frame.set(FrameUniforms::WORLD_EDGE, reach * EDGE_FADE_START, reach, 0.0, 0.0);
        rs.upload_frame();
    }

    /// The fog: it fades the world into the sky behind it, closing in with rain, storms and morning mist, and is the
    /// Nether's glow there; inside water or lava, a murk of their colour. Below zero, the fog for the sky.
    fn setup_fog(&self, rs: &mut RenderSystem, i: i32, level: &dyn SkyLevel, options: &SkyOptions) {
        // Things drawn without a normal of their own (particles, the rain) are lit from all round.
        rs.normal(0.0, 0.0, 0.0);
        rs.color(1.0, 1.0, 1.0, 1.0);
        match self.camera_in {
            CameraMedium::Water => return rs.set_fog_exp(0.075, self.fog[0], self.fog[1], self.fog[2]),
            CameraMedium::Lava => return rs.set_fog_exp(2.0, self.fog[0], self.fog[1], self.fog[2]),
            CameraMedium::Air => {}
        }
        // In clear air no fog hides where the terrain ends: the far edge of the world fades into the sky behind it
        // (write_camera's world edge). Rain, storms and morning mist close a fog in from there, toward the colour of
        // the sky along the horizon, fully once they close it in a little.
        let closing = self.atmosphere.get_fog_closing();
        let mut end = terrain_reach(options.view_distance) * (1.0 - closing * 0.55);
        let mut start = end * 0.78 * (1.0 - closing);
        if i < 0 {
            start = 0.0;
            end *= 0.8;
        }

        if level.dimension().foggy {
            rs.set_fog_flat(0.0, end, self.fog[0], self.fog[1], self.fog[2]);
        } else {
            rs.set_fog_linear(start, end, (closing / 0.1).min(1.0));
        }
    }
}

/// The projection and the camera's view: `setupCamera` and `moveCameraToPlayer` for a camera at the eyes of the
/// entity it follows, without bobbing.
pub fn setup_camera(rs: &mut RenderSystem, view: &SkyView, options: &SkyOptions, width: u32, height: u32) {
    let render_distance = 256 >> options.view_distance;
    rs.matrix_mode(MatrixMode::Projection);
    rs.load_identity();
    rs.perspective(view.fov, width as f32 / height as f32, 0.05, render_distance as f32 * 2.0);
    rs.matrix_mode(MatrixMode::ModelView);
    rs.load_identity();
    rs.translate(0.0, 0.0, -0.1);
    rs.rotate(view.x_rot, 1.0, 0.0, 0.0);
    rs.rotate(view.y_rot + 180.0, 0.0, 1.0, 0.0);
}
