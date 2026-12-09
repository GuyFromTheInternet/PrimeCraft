//! `client.renderer.GameRenderer`: how a frame of the level is seen: the camera at the eyes of the mob it follows,
//! with its bobbing, its hurt shake and its field of view; the fog and the colour behind the world, the liquid's murk
//! when the eyes are in water or lava; the two eyes of the 3D Anaglyph option; the sky at the start of the frame, the
//! clouds at its end; and the hand in front of it all.
//!
//! Java read the camera's mob, the level and the options from `Minecraft`. Here what it reads of the mob comes as a
//! [`CameraView`], made from the mob ([`CameraView::of_entity`]) or, with no mob yet, from a place and a way to look
//! ([`CameraView::still`]); what it read of the rest of `Minecraft` (the level and its renderer, the entities'
//! renderers, the particles, the weather, the hit result) comes as a [`LevelScene`].
//!
//! [`GameRenderer::render_level`] is `renderLevel`, the game's frame. Its steps are public for scenes that draw part
//! of one:
//! 1. [`GameRenderer::begin_frame`] once: the atmosphere and the world's light for the frame; given the world
//!    ([`FrameWorld`]), the light round the camera and the sun's shadow map; and the scene target begun;
//! 2. for each eye, [`GameRenderer::begin_eye`] (the camera and the sky); the world, its entities, particles and
//!    weather (LevelRenderer); [`GameRenderer::render_clouds`]; [`GameRenderer::render_hand`];
//! 3. [`GameRenderer::finish_frame`]: the picture laid onto the target, with its bloom.
//!
//! What the mouse does to the camera, picking what is looked at (`pick`), and the frame rate's limits are the
//! client's, with the player (WP13).

use crate::block_entity::BlockEntityRenderDispatcher;
use crate::culling::{Culler, Frustum, FrustumCuller};
use crate::entity::{EntityOptions, EntityRenderDispatcher, Frame};
use crate::font::Font;
use crate::gpu::frame_profiler::{CLOUDS, ENTITIES, HAND, OVERLAY, POST, SKY};
use crate::gpu::{FrameUniforms, GpuError, MatrixMode, RenderSystem, SceneTarget, matrix};
use crate::item_in_hand_renderer::ItemInHandRenderer;
use crate::level_renderer::{LevelRenderer, ShadowCasters, TerrainCamera};
use crate::light::{SunShadow, WorldLight, item_lighting};
use crate::map_drawer::MapView;
use crate::particle::{EntityPainter, ParticleLayers};
use crate::sky::atmosphere::Atmosphere;
use crate::sky::cloud_renderer::CloudRenderer;
use crate::sky::sky_renderer::{SkyRenderer, anaglyph_color};
use crate::sky::{SkyCamera, SkyLevel, SkyOptions, WorldLightColor};
use crate::tesselator::Tesselator;
use crate::textures::Textures;
use crate::weather::weather_renderer::{WeatherCamera, WeatherRenderer};
use pc_assets::Assets;
use pc_core::phys::HitResult;
use pc_core::{Vec3, mth};
use pc_world::entity::Entity;
use pc_world::entity::entity::entity_is_under_liquid;
use pc_world::ids::block as block_ids;
use pc_world::level::Level;
use pc_world::material;
use std::f32::consts::PI;

/// Where the far edge of the world starts to fade into the sky, as a share of the terrain's reach.
const EDGE_FADE_START: f32 = 0.6;

/// Which way a still camera looks: its turn in degrees, and the field of view.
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
        view_vector(self.y_rot, self.x_rot)
    }
}

/// `getViewVector`'s arithmetic, for a turn in degrees.
fn view_vector(y_rot: f32, x_rot: f32) -> [f32; 3] {
    let y_cos = mth::cos(-y_rot * 0.017_453_292 - PI);
    let y_sin = mth::sin(-y_rot * 0.017_453_292 - PI);
    let x_cos = -mth::cos(-x_rot * 0.017_453_292);
    let x_sin = mth::sin(-x_rot * 0.017_453_292);
    [y_sin * x_cos, x_sin, y_cos * x_cos]
}

/// How far the terrain reaches at a view distance (WP14's `TerrainRenderer.getTerrainReach`, for the grid it builds:
/// `64 << 3 - viewDistance` blocks, at most 400, in sections of 16, and one more).
pub fn terrain_reach(view_distance: i32) -> f32 {
    let dist = (64 << (3 - view_distance.clamp(0, 3))).min(400);
    let view_sections = dist / 16 + 1;
    (view_sections * 8 - 12).max(16) as f32
}

/// A player's walk, which the camera bobs with (`Player`'s `walkDist`, `bob` and `Mob`'s `tilt`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WalkBob {
    pub walk_dist: f32,
    pub walk_dist_o: f32,
    pub bob: f32,
    pub o_bob: f32,
    pub tilt: f32,
    pub o_tilt: f32,
}

/// What `GameRenderer` reads of the mob the camera follows (`cameraTargetPlayer`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraView {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Its place last tick (`xo`), which the camera moves from.
    pub xo: f64,
    pub yo: f64,
    pub zo: f64,
    /// `xOld`: the place the world is drawn round.
    pub x_old: f64,
    pub y_old: f64,
    pub z_old: f64,
    pub y_rot: f32,
    pub y_rot_o: f32,
    pub x_rot: f32,
    pub x_rot_o: f32,
    /// `heightOffset`: how far its place (`y`) is above its feet; the camera is 1.62 below a mob's place.
    pub height_offset: f32,
    /// `getHeadHeight()`, for the sky.
    pub head_height: f32,
    /// Its eyes in water, in lava (`isUnderLiquid`).
    pub under_water: bool,
    pub under_lava: bool,
    pub health: i32,
    pub death_time: i32,
    pub hurt_time: i32,
    pub hurt_duration: i32,
    pub hurt_dir: f32,
    /// A player's walk; none for another mob, which does not bob.
    pub walk: Option<WalkBob>,
    pub sleeping: bool,
    /// While sleeping in a bed: the bed's direction (its data & 3).
    pub bed_direction: Option<i32>,
    /// `portalTime`: how far into a portal the local player is.
    pub portal_time: f32,
    pub o_portal_time: f32,
    /// Whether it is the local player, whose hand and screen effects are drawn.
    pub is_local_player: bool,
}

impl CameraView {
    /// A camera standing still at a place, looking as `view` says: no mob, so no bobbing, shaking or liquid.
    pub fn still(camera: &SkyCamera, view: &SkyView) -> Self {
        Self {
            x: camera.x,
            y: camera.y,
            z: camera.z,
            xo: camera.xo,
            yo: camera.y_old,
            zo: camera.zo,
            x_old: camera.xo,
            y_old: camera.y_old,
            z_old: camera.zo,
            y_rot: view.y_rot,
            y_rot_o: view.y_rot,
            x_rot: view.x_rot,
            x_rot_o: view.x_rot,
            height_offset: 1.62,
            head_height: camera.head_height,
            health: 20,
            ..Self::default()
        }
    }

    /// What the camera reads of `e`, the mob it follows, in `level`; `local_player` is the client's own player.
    pub fn of_entity(e: &dyn Entity, level: &Level, local_player: bool) -> Self {
        let b = e.base();
        let mut view = Self {
            x: b.x,
            y: b.y,
            z: b.z,
            xo: b.xo,
            yo: b.yo,
            zo: b.zo,
            x_old: b.x_old,
            y_old: b.y_old,
            z_old: b.z_old,
            y_rot: b.y_rot,
            y_rot_o: b.y_rot_o,
            x_rot: b.x_rot,
            x_rot_o: b.x_rot_o,
            height_offset: b.height_offset,
            head_height: e.get_head_height(),
            under_water: entity_is_under_liquid(e, level, &material::WATER),
            under_lava: entity_is_under_liquid(e, level, &material::LAVA),
            health: 20,
            is_local_player: local_player,
            ..Self::default()
        };
        if let Some(m) = e.as_mob() {
            let mb = m.mob();
            view.health = mb.health;
            view.death_time = mb.death_time;
            view.hurt_time = mb.hurt_time;
            view.hurt_duration = mb.hurt_duration;
            view.hurt_dir = mb.hurt_dir;
            view.sleeping = m.is_sleeping();
            if let Some(p) = e.as_player() {
                let pb = p.player();
                view.walk = Some(WalkBob {
                    walk_dist: b.walk_dist,
                    walk_dist_o: b.walk_dist_o,
                    bob: pb.bob,
                    o_bob: pb.o_bob,
                    tilt: mb.tilt,
                    o_tilt: mb.o_tilt,
                });
                view.portal_time = pb.portal_time;
                view.o_portal_time = pb.o_portal_time;
            }
            if view.sleeping {
                let (x, y, z) = (mth::floor_f64(b.x), mth::floor_f64(b.y), mth::floor_f64(b.z));
                if level.get_tile(x, y, z) == block_ids::BED {
                    view.bed_direction = Some(level.get_data(x, y, z) & 3);
                }
            }
        }
        view
    }

    /// Where the sky is seen from.
    pub fn sky_camera(&self) -> SkyCamera {
        SkyCamera {
            x: self.x,
            y: self.y,
            z: self.z,
            xo: self.x_old,
            zo: self.z_old,
            y_old: self.y_old,
            head_height: self.head_height,
        }
    }

    /// `getViewVector(a)`.
    pub fn view_vector(&self, a: f32) -> [f32; 3] {
        if a == 1.0 {
            return view_vector(self.y_rot, self.x_rot);
        }
        view_vector(self.y_rot_o + (self.y_rot - self.y_rot_o) * a, self.x_rot_o + (self.x_rot - self.x_rot_o) * a)
    }

    /// `xOld + (x - xOld) * a` and the rest: where the world is drawn round.
    pub fn offset(&self, a: f32) -> [f64; 3] {
        let a = a as f64;
        [
            self.x_old + (self.x - self.x_old) * a,
            self.y_old + (self.y - self.y_old) * a,
            self.z_old + (self.z - self.z_old) * a,
        ]
    }
}

/// The options the camera reads (`Options` fields of the same names).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CameraOptions {
    pub bob_view: bool,
    pub third_person_view: bool,
    /// `fixedCamera`: the debug camera, turned by its own keys rather than the mob.
    pub fixed_camera: bool,
    pub hide_gui: bool,
}

impl Default for CameraOptions {
    /// The Java options' defaults.
    fn default() -> Self {
        Self { bob_view: true, third_person_view: false, fixed_camera: false, hide_gui: false }
    }
}

/// The world a frame shows, for what `renderLevel` makes of it before the sky: the light round the camera
/// (`levelRenderer.lightVolume.update`) and the sun's shadow map (`levelRenderer.sunShadow.render`).
pub struct FrameWorld<'a> {
    pub level: &'a Level,
    pub level_renderer: &'a mut LevelRenderer,
    pub textures: &'a mut Textures,
    /// The sun's shadow, if it is drawn. The Java kept it in the level renderer.
    pub sun_shadow: Option<&'a mut SunShadow>,
    /// The entities and block entities that cast shadows besides the terrain, if they are drawn. Their light is the
    /// frame's: the world's light, while there is one.
    pub casters: Option<ShadowCasters<'a>>,
}

/// What `renderLevel` draws of the world besides the sky, as Java read it from `Minecraft`: the level and its renderer,
/// the entities' renderers, the particles and the weather, the mob the camera follows and what it looks at.
pub struct LevelScene<'a> {
    pub level: &'a Level,
    pub level_renderer: &'a mut LevelRenderer,
    pub textures: &'a mut Textures,
    pub t: &'a mut Tesselator,
    pub font: &'a Font,
    pub entities: &'a mut EntityRenderDispatcher,
    pub block_entities: &'a mut BlockEntityRenderDispatcher,
    /// The sun's shadow, if it is drawn. The Java kept it in the level renderer.
    pub sun_shadow: Option<&'a mut SunShadow>,
    /// The particle engine's frame (`mc.particleEngine`).
    pub particles: &'a mut dyn ParticleLayers,
    /// The rain and the snow, and the ticks the rain's streaks scroll by (`GameRenderer.tick`), if they are drawn.
    pub weather: Option<(&'a mut WeatherRenderer, i32)>,
    /// `cameraTargetPlayer`: the mob the camera follows, which [`CameraView`] was made from.
    pub camera: &'a dyn Entity,
    /// The local player, whose hand is drawn; none, and no hand is.
    pub player: Option<&'a dyn Entity>,
    /// `mc.hitResult`: what the crosshair is on. A block is outlined, with its cracks.
    pub hit_result: Option<HitResult>,
    /// The map in the hand, if one is held.
    pub map: Option<MapView<'a>>,
    /// The clock the cracks pulse by (`System.currentTimeMillis()`).
    pub now_ms: i64,
}

/// The options a frame of the world reads (`mc.options`).
#[derive(Clone, Copy)]
pub struct FrameOptions {
    pub camera: CameraOptions,
    pub sky: SkyOptions,
    pub entities: EntityOptions,
    /// Whether the clouds are drawn.
    pub clouds: bool,
    pub bloom: bool,
}

/// What the camera's eyes are in, for a camera standing still: water or lava fill the view with their murk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMedium {
    #[default]
    Air,
    Water,
    Lava,
}

/// See the module docs.
pub struct GameRenderer {
    pub atmosphere: Atmosphere,
    pub sky: SkyRenderer,
    pub clouds: CloudRenderer,
    /// `itemInHandRenderer`, made with the first hand drawn (it keeps a texture for the map).
    pub item_in_hand: Option<ItemInHandRenderer>,
    /// `worldLight` (WP16's). While it is set, [`Self::begin_frame`] brings it up to date with the atmosphere, and the
    /// frame is lit and fogged by it in place of the light passed in.
    pub world_light: Option<WorldLight>,
    /// What the eyes of a camera standing still are in ([`Self::begin`]). A camera that follows a mob reads it from the
    /// mob ([`CameraView::of_entity`]).
    pub camera_in: CameraMedium,
    /// `fr`, `fg` and `fb`: the fog's colour this frame, after the anaglyph's mixing.
    fog: [f32; 3],
    tick: i32,
    third_distance: f32,
    third_distance_o: f32,
    third_rotation: f32,
    third_rotation_o: f32,
    third_tilt: f32,
    third_tilt_o: f32,
    fov_offset: f32,
    fov_offset_o: f32,
    camera_roll: f32,
    camera_roll_o: f32,
    zoom: f64,
    zoom_x: f64,
    zoom_y: f64,
    /// `fovOverride`: when positive, the field of view in degrees, in place of 70 and its water and death effects.
    pub fov_override: f32,
}

impl GameRenderer {
    pub fn new(rs: &mut RenderSystem, assets: &Assets) -> Result<Self, GpuError> {
        Ok(Self {
            atmosphere: Atmosphere::new(),
            sky: SkyRenderer::new(rs, assets)?,
            clouds: CloudRenderer::new(),
            item_in_hand: None,
            world_light: None,
            camera_in: CameraMedium::Air,
            fog: [0.0; 3],
            tick: 0,
            third_distance: 4.0,
            third_distance_o: 4.0,
            third_rotation: 0.0,
            third_rotation_o: 0.0,
            third_tilt: 0.0,
            third_tilt_o: 0.0,
            fov_offset: 0.0,
            fov_offset_o: 0.0,
            camera_roll: 0.0,
            camera_roll_o: 0.0,
            zoom: 1.0,
            zoom_x: 0.0,
            zoom_y: 0.0,
            fov_override: 0.0,
        })
    }

    /// The fog's colour this frame (`fr`, `fg` and `fb`).
    pub fn fog_color(&self) -> [f32; 3] {
        self.fog
    }

    /// `tick()`'s camera part: the third-person camera's and the roll's last values, the tick count, and the hand.
    /// The atmosphere ticks on its own (`atmosphere.tick()`), as does WP18's rain. `player` is the local player.
    pub fn tick(&mut self, player: Option<&dyn Entity>, world_moving: bool) {
        self.third_distance_o = self.third_distance;
        self.third_rotation_o = self.third_rotation;
        self.third_tilt_o = self.third_tilt;
        self.fov_offset_o = self.fov_offset;
        self.camera_roll_o = self.camera_roll;
        if world_moving {
            self.tick += 1;
        }
        if let (Some(hand), Some(player)) = (self.item_in_hand.as_mut(), player) {
            hand.tick(player);
        }
    }

    /// `settleView()`'s hand: the held item fully raised.
    pub fn settle_view(&mut self, player: &dyn Entity) {
        if let Some(hand) = self.item_in_hand.as_mut() {
            hand.settle(player);
        }
    }

    // ------------------------------------------------------------------------------------------------ the camera

    /// `getFov(a)`: 70 degrees, 60 under water, closing in as the mob dies.
    pub fn get_fov(&self, cam: &CameraView, a: f32) -> f32 {
        if self.fov_override > 0.0 {
            return self.fov_override;
        }
        let mut fov = 70.0f32;
        if cam.under_water {
            fov = 60.0;
        }
        if cam.health <= 0 {
            let duration = cam.death_time as f32 + a;
            fov /= (1.0 - 500.0 / (duration + 500.0)) * 2.0 + 1.0;
        }
        fov + self.fov_offset_o + (self.fov_offset - self.fov_offset_o) * a
    }

    /// `bobHurt(a)`: the camera tips over as the mob dies, and jolts away from the blow when it is hurt.
    pub fn bob_hurt(&self, rs: &mut RenderSystem, cam: &CameraView, a: f32) {
        bob_hurt(rs, cam, a);
    }

    /// `bobView(a)`: a player's camera sways with its steps, and tips with its fall.
    pub fn bob_view(&self, rs: &mut RenderSystem, cam: &CameraView, a: f32) {
        bob_view(rs, cam, a);
    }

    /// `moveCameraToPlayer(a)`: the camera at the mob's eyes, turned as it looks; lying in its bed while it sleeps;
    /// behind it, short of any block in the way, in the third-person view. `level` is what the third-person camera
    /// stops short of, if there is one.
    pub fn move_camera_to_player(
        &self,
        rs: &mut RenderSystem,
        cam: &CameraView,
        options: &CameraOptions,
        level: Option<&Level>,
        a: f32,
    ) {
        let mut height_offset = cam.height_offset - 1.62;
        let ad = a as f64;
        let x = cam.xo + (cam.x - cam.xo) * ad;
        let y = cam.yo + (cam.y - cam.yo) * ad - height_offset as f64;
        let z = cam.zo + (cam.z - cam.zo) * ad;
        rs.rotate(self.camera_roll_o + (self.camera_roll - self.camera_roll_o) * a, 0.0, 0.0, 1.0);
        if cam.sleeping {
            height_offset = (height_offset as f64 + 1.0) as f32;
            rs.translate(0.0, 0.3, 0.0);
            if !options.fixed_camera {
                if let Some(direction) = cam.bed_direction {
                    rs.rotate((direction * 90) as f32, 0.0, 1.0, 0.0);
                }
                rs.rotate(cam.y_rot_o + (cam.y_rot - cam.y_rot_o) * a + 180.0, 0.0, -1.0, 0.0);
                rs.rotate(cam.x_rot_o + (cam.x_rot - cam.x_rot_o) * a, -1.0, 0.0, 0.0);
            }
        } else if options.third_person_view {
            let mut camera_dist = (self.third_distance_o + (self.third_distance - self.third_distance_o) * a) as f64;
            if options.fixed_camera {
                let rotation_y = self.third_rotation_o + (self.third_rotation - self.third_rotation_o) * a;
                let tilt = self.third_tilt_o + (self.third_tilt - self.third_tilt_o) * a;
                rs.translate(0.0, 0.0, -camera_dist as f32);
                rs.rotate(tilt, 1.0, 0.0, 0.0);
                rs.rotate(rotation_y, 0.0, 1.0, 0.0);
            } else {
                let y_rot = cam.y_rot;
                let x_rot = cam.x_rot;
                let xd = (-mth::sin(y_rot / 180.0 * PI) * mth::cos(x_rot / 180.0 * PI)) as f64 * camera_dist;
                let zd = (mth::cos(y_rot / 180.0 * PI) * mth::cos(x_rot / 180.0 * PI)) as f64 * camera_dist;
                let yd = (-mth::sin(x_rot / 180.0 * PI)) as f64 * camera_dist;
                if let Some(level) = level {
                    for i in 0..8 {
                        let xo = (((i & 1) * 2 - 1) as f32 * 0.1) as f64;
                        let yo = (((i >> 1 & 1) * 2 - 1) as f32 * 0.1) as f64;
                        let zo = (((i >> 2 & 1) * 2 - 1) as f32 * 0.1) as f64;
                        let from = Vec3::new(x + xo, y + yo, z + zo);
                        let to = Vec3::new(x - xd + xo + zo, y - yd + yo, z - zd + zo);
                        if let Some(hr) = level.clip(from, to, false, false) {
                            let dist = hr.pos().distance_to(Vec3::new(x, y, z));
                            if dist < camera_dist {
                                camera_dist = dist;
                            }
                        }
                    }
                }
                rs.rotate(cam.x_rot - x_rot, 1.0, 0.0, 0.0);
                rs.rotate(cam.y_rot - y_rot, 0.0, 1.0, 0.0);
                rs.translate(0.0, 0.0, -camera_dist as f32);
                rs.rotate(y_rot - cam.y_rot, 0.0, 1.0, 0.0);
                rs.rotate(x_rot - cam.x_rot, 1.0, 0.0, 0.0);
            }
        } else {
            rs.translate(0.0, 0.0, -0.1);
        }
        if !options.fixed_camera {
            rs.rotate(cam.x_rot_o + (cam.x_rot - cam.x_rot_o) * a, 1.0, 0.0, 0.0);
            rs.rotate(cam.y_rot_o + (cam.y_rot - cam.y_rot_o) * a + 180.0, 0.0, 1.0, 0.0);
        }
        rs.translate(0.0, height_offset, 0.0);
    }

    /// `setupCamera(a, eye)`: the projection, moved apart for each eye with anaglyph, and the camera's view with its
    /// shake, its bobbing and the portal's swirl. With no `eye`, one view from between the eyes.
    #[allow(clippy::too_many_arguments)]
    pub fn setup_camera(
        &self,
        rs: &mut RenderSystem,
        cam: &CameraView,
        options: &CameraOptions,
        sky: &SkyOptions,
        level: Option<&Level>,
        a: f32,
        eye: Option<usize>,
        (width, height): (u32, u32),
    ) {
        let render_distance = 256 >> sky.view_distance;
        let stereo = sky.anaglyph3d && eye.is_some();
        let eye = eye.unwrap_or(0) as i32;
        rs.matrix_mode(MatrixMode::Projection);
        rs.load_identity();
        let stereo_scale = 0.07f32;
        if stereo {
            rs.translate(-(eye * 2 - 1) as f32 * stereo_scale, 0.0, 0.0);
        }
        let aspect = width as f32 / height as f32;
        if self.zoom != 1.0 {
            rs.translate(self.zoom_x as f32, -self.zoom_y as f32, 0.0);
            rs.scale(self.zoom as f32, self.zoom as f32, 1.0);
        }
        rs.perspective(self.get_fov(cam, a), aspect, 0.05, render_distance as f32 * 2.0);
        rs.matrix_mode(MatrixMode::ModelView);
        rs.load_identity();
        if stereo {
            rs.translate((eye * 2 - 1) as f32 * 0.1, 0.0, 0.0);
        }
        self.bob_hurt(rs, cam, a);
        if options.bob_view {
            self.bob_view(rs, cam, a);
        }
        let pt = cam.o_portal_time + (cam.portal_time - cam.o_portal_time) * a;
        if pt > 0.0 && cam.is_local_player {
            let mut ss = 5.0 / (pt * pt + 5.0) - pt * 0.04;
            ss *= ss;
            rs.rotate((self.tick as f32 + a) * 20.0, 0.0, 1.0, 1.0);
            rs.scale(1.0 / ss, 1.0, 1.0);
            rs.rotate(-(self.tick as f32 + a) * 20.0, 0.0, 1.0, 1.0);
        }
        self.move_camera_to_player(rs, cam, options, level, a);
    }

    // ------------------------------------------------------------------------------------------------ the frame

    /// The start of `renderLevel`, once a frame: the atmosphere at the partial tick, written into the frame's uniforms
    /// with the world's light; given the `world`, the light round the camera brought up to date and the sun's shadow
    /// map drawn; and the scene target begun. Leaves the scene target bound.
    #[allow(clippy::too_many_arguments)]
    pub fn begin_frame(
        &mut self,
        rs: &mut RenderSystem,
        scene: &mut SceneTarget,
        level: &dyn SkyLevel,
        cam: &CameraView,
        light: &dyn WorldLightColor,
        world: Option<FrameWorld<'_>>,
        a: f32,
        (width, height): (u32, u32),
    ) {
        rs.enable_cull();
        rs.enable_depth_test();
        self.atmosphere.prepare(a, level, &cam.sky_camera());
        let mut world_light = self.world_light.take();
        if let Some(world_light) = &mut world_light {
            world_light.update(&self.atmosphere, level.dimension().has_ceiling, &mut rs.frame);
        }
        let light: &dyn WorldLightColor = match &world_light {
            Some(world_light) => world_light,
            None => light,
        };
        self.atmosphere.write_frame(&mut rs.frame, light);
        if let Some(world) = world {
            let FrameWorld { level: world_level, level_renderer, textures, sun_shadow, casters } = world;
            let [x, y, z] = cam.offset(a);
            level_renderer.light_volume_mut().update(rs, world_level, x, y, z, a);
            if let Some(sun_shadow) = sun_shadow {
                let mut casters = casters.map(|c| ShadowCasters { light, ..c });
                let sky = !level.dimension().has_ceiling;
                let drawn = sun_shadow.render(
                    rs,
                    level_renderer,
                    textures,
                    &self.atmosphere,
                    sky,
                    x,
                    y,
                    z,
                    a,
                    casters.as_mut(),
                );
                if let Err(e) = drawn {
                    tracing::warn!("cannot draw the sun's shadow map: {e}");
                }
            }
        }
        self.world_light = world_light;
        rs.begin_section(SKY);
        scene.begin(rs, width.max(1), height.max(1));
        rs.end_section(SKY);
    }

    /// Each eye's start (the body of `renderLevel`'s loop up to the world): that eye's colours with anaglyph, the
    /// colour behind the world, the camera, the sky drawn and copied for the world's edge to fade into, and the fog
    /// for the world. `level` is what the third-person camera stops short of. With no `eye`, one view from between
    /// the eyes, in the anaglyph's colours if it is on.
    #[allow(clippy::too_many_arguments)]
    pub fn begin_eye(
        &mut self,
        rs: &mut RenderSystem,
        scene: &mut SceneTarget,
        textures: &mut Textures,
        sky_level: &dyn SkyLevel,
        level: Option<&Level>,
        cam: &CameraView,
        options: &CameraOptions,
        sky: &SkyOptions,
        light: &dyn WorldLightColor,
        a: f32,
        eye: Option<usize>,
        size: (u32, u32),
    ) {
        let (width, height) = (size.0.max(1), size.1.max(1));
        let world_light = self.world_light.take();
        let light: &dyn WorldLightColor = match &world_light {
            Some(world_light) => world_light,
            None => light,
        };
        rs.begin_section(SKY);
        if let Some(eye) = eye.filter(|_| sky.anaglyph3d) {
            if eye == 0 {
                rs.color_mask(false, true, true, false);
            } else {
                rs.color_mask(true, false, false, false);
            }
        }
        rs.viewport(0, 0, width, height);
        self.setup_clear_color(rs, sky_level, cam, sky, light, a);
        rs.clear(true, true);
        rs.clear_glow();
        rs.enable_cull();
        self.setup_camera(rs, cam, options, sky, level, a, eye, (width, height));
        self.write_camera(rs, cam, sky, a, width, height);
        self.setup_fog(rs, -1, sky_level, cam, sky);
        self.sky.render(rs, textures, &self.atmosphere, sky_level, sky, a, height);
        scene.copy_sky(rs);
        rs.enable_fog();
        self.setup_fog(rs, 1, sky_level, cam, sky);
        rs.end_section(SKY);
        self.world_light = world_light;
    }

    /// The clouds, at the end of each eye's world, with the fog for them and then for what follows.
    #[allow(clippy::too_many_arguments)]
    pub fn render_clouds(
        &mut self,
        rs: &mut RenderSystem,
        textures: &mut Textures,
        level: &dyn SkyLevel,
        cam: &CameraView,
        sky: &SkyOptions,
        a: f32,
        clouds: bool,
    ) {
        rs.glow_mask(true);
        rs.begin_section(CLOUDS);
        rs.disable_fog();
        self.setup_fog(rs, 0, level, cam, sky);
        rs.enable_fog();
        if clouds && !level.dimension().foggy {
            self.clouds.render(rs, textures, &self.atmosphere, level, &cam.sky_camera(), sky, 0, a);
        }
        rs.disable_fog();
        self.setup_fog(rs, 1, level, cam, sky);
        rs.end_section(CLOUDS);
    }

    /// The hand at the end of each eye (`renderItemInHand(a, eye)` after clearing the depth): the held item or the
    /// arm, lit by the light at the eyes, and what covers the view (fire, a block the head is in, the water), only
    /// while the camera is the local player's eyes. `player` is the local player.
    #[allow(clippy::too_many_arguments)]
    pub fn render_hand(
        &mut self,
        frame: &mut Frame<'_>,
        entities: &mut EntityRenderDispatcher,
        player: &dyn Entity,
        map: Option<&MapView<'_>>,
        cam: &CameraView,
        options: &CameraOptions,
        anaglyph3d: bool,
        a: f32,
        eye: usize,
    ) {
        frame.rs.begin_section(HAND);
        if self.zoom == 1.0 {
            frame.rs.clear(false, true);
            let hand = self.item_in_hand.get_or_insert_with(|| ItemInHandRenderer::new(frame.textures));
            // The hand and the water over the view take the world's light's colour, while there is one.
            let light: &dyn WorldLightColor = match &self.world_light {
                Some(world_light) => world_light,
                None => frame.light,
            };
            let cover = frame.cover;
            let frame = &mut Frame { light, ..frame.with_cover(cover) };
            let rs = &mut *frame.rs;
            rs.load_identity();
            if anaglyph3d {
                rs.translate((eye as i32 * 2 - 1) as f32 * 0.1, 0.0, 0.0);
            }
            rs.push_matrix();
            bob_hurt(rs, cam, a);
            if options.bob_view {
                bob_view(rs, cam, a);
            }
            let viewing_as_player = cam.is_local_player;
            if viewing_as_player && !options.third_person_view && !cam.sleeping && !options.hide_gui {
                WorldLight::turn_on(frame.rs);
                // Lit by the light where the player's eyes are: the hand reaches into a wall the player stands against.
                frame.rs.set_light_point(0.0, 0.0, 0.0);
                hand.render(frame, entities, player, map, a);
                frame.rs.clear_light_point();
                WorldLight::turn_off(frame.rs);
            }
            frame.rs.pop_matrix();
            if viewing_as_player && !options.third_person_view && !cam.sleeping {
                hand.render_screen_effect(frame, player, a);
                bob_hurt(frame.rs, cam, a);
            }
            if options.bob_view {
                bob_view(frame.rs, cam, a);
            }
        }
        frame.rs.set_smooth_light(false);
        frame.rs.end_section(HAND);
    }

    /// The end of `renderLevel`: the picture laid onto the target that was bound when the frame began, with its bloom
    /// if wanted, and all the colours written again after anaglyph.
    pub fn finish_frame(&mut self, rs: &mut RenderSystem, scene: &mut SceneTarget, sky: &SkyOptions, bloom: bool) {
        rs.begin_section(POST);
        scene.finish(rs, bloom);
        if sky.anaglyph3d {
            rs.color_mask(true, true, true, false);
        }
        rs.end_section(POST);
    }

    /// `renderLevel(a)`: a frame of the world seen by `cam`, the view of `scene.camera`, drawn into the scene target
    /// and laid onto the target bound now. In Java's order: the world's light, the light round the camera and the sun's
    /// shadow; then for each eye the sky, the terrain, the entities with the particles drawn as they are, the
    /// particles, the water with the soft particles over it, the cracks and the outline, the rain and the snow, the
    /// clouds, and the hand. `sky_level` is what the sky reads of the level; `light` lights the frame while there is
    /// no world's light ([`Self::world_light`]).
    #[allow(clippy::too_many_arguments)]
    pub fn render_level(
        &mut self,
        rs: &mut RenderSystem,
        target: &mut SceneTarget,
        scene: LevelScene<'_>,
        sky_level: &dyn SkyLevel,
        cam: &CameraView,
        light: &dyn WorldLightColor,
        options: &FrameOptions,
        a: f32,
        size: (u32, u32),
    ) {
        let LevelScene {
            level,
            level_renderer,
            textures,
            t,
            font,
            entities,
            block_entities,
            sun_shadow,
            particles,
            mut weather,
            camera,
            player,
            hit_result,
            map,
            now_ms,
        } = scene;
        let [x, y, z] = cam.offset(a);
        let terrain_camera = TerrainCamera { pos: [cam.x, cam.y, cam.z], at: [x, y, z] };
        // The sections follow the camera, and fade in, before the shadow map draws them.
        level_renderer.prepare_frame(rs, textures, level, &terrain_camera);
        let casters = ShadowCasters {
            t: &mut *t,
            level,
            font,
            light,
            entities: &mut *entities,
            block_entities: &mut *block_entities,
            camera,
            options: options.entities,
        };
        let world = FrameWorld {
            level,
            level_renderer: &mut *level_renderer,
            textures: &mut *textures,
            sun_shadow,
            casters: Some(casters),
        };
        self.begin_frame(rs, target, sky_level, cam, light, Some(world), a, size);
        // The cracks and the outline mark what a player looks at.
        let hit = hit_result.as_ref().filter(|_| camera.as_player().is_some());
        let eyes = if options.sky.anaglyph3d { 2 } else { 1 };
        for eye in 0..eyes {
            let (camera_options, sky) = (&options.camera, &options.sky);
            self.begin_eye(
                rs,
                target,
                textures,
                sky_level,
                Some(level),
                cam,
                camera_options,
                sky,
                light,
                a,
                Some(eye),
                size,
            );
            if let Err(e) = level_renderer.render_solid(rs, target, textures, level, &terrain_camera, eye) {
                tracing::warn!("cannot draw the terrain: {e}");
            }
            // Whatever moves is lit by the light round each of its corners; the world's blocks carry theirs already.
            rs.begin_section(ENTITIES);
            let mut culler = FrustumCuller::new(Frustum::of(rs));
            culler.prepare(x, y, z);
            rs.set_smooth_light(true);
            item_lighting::turn_on(rs);
            let world_light = self.world_light.take();
            let frame_light: &dyn WorldLightColor = match &world_light {
                Some(world_light) => world_light,
                None => light,
            };
            {
                let frame = &mut Frame {
                    rs: &mut *rs,
                    textures: &mut *textures,
                    t: &mut *t,
                    level,
                    font,
                    light: frame_light,
                    cover: None,
                };
                level_renderer.render_entities(
                    frame,
                    entities,
                    block_entities,
                    camera,
                    options.entities,
                    &culler as &dyn Culler,
                    a,
                );
            }
            let painter = &mut EntityPainter { entities: &mut *entities, font, light: frame_light };
            if let Err(e) = particles.render_lit_with(rs, textures, level, painter) {
                tracing::warn!("cannot draw the particles: {e}");
            }
            item_lighting::turn_off(rs);
            rs.end_section(ENTITIES);
            self.setup_fog(rs, 0, sky_level, cam, sky);
            if let Err(e) = level_renderer.render_particles(rs, textures, level, particles) {
                tracing::warn!("cannot draw the particles: {e}");
            }
            if let Some(hit) = hit
                && cam.under_water
            {
                rs.disable_alpha_test();
                WorldLight::turn_off(rs);
                rs.glow_mask(false);
                let frame = &mut Frame {
                    rs: &mut *rs,
                    textures: &mut *textures,
                    t: &mut *t,
                    level,
                    font,
                    light: frame_light,
                    cover: None,
                };
                level_renderer.render_hit(frame, camera, hit, now_ms, a);
                level_renderer.render_hit_outline(frame, camera, hit, a);
                rs.glow_mask(true);
                WorldLight::turn_on(rs);
                rs.enable_alpha_test();
            }
            rs.set_smooth_light(false);
            self.setup_fog(rs, 0, sky_level, cam, sky);
            if let Err(e) = level_renderer.render_translucent(rs, textures, level, &terrain_camera, eye, particles) {
                tracing::warn!("cannot draw the water: {e}");
            }
            // The crack and the outline are drawn over the world as they are, not lit (render_translucent turned the
            // world's light off), and leave the glow under them.
            rs.begin_section(OVERLAY);
            rs.glow_mask(false);
            if let Some(hit) = hit
                && self.zoom == 1.0
                && !cam.under_water
            {
                rs.disable_alpha_test();
                let frame = &mut Frame {
                    rs: &mut *rs,
                    textures: &mut *textures,
                    t: &mut *t,
                    level,
                    font,
                    light: frame_light,
                    cover: None,
                };
                level_renderer.render_hit(frame, camera, hit, now_ms, a);
                level_renderer.render_hit_outline(frame, camera, hit, a);
                rs.enable_alpha_test();
            }
            rs.glow_mask(true);
            rs.end_section(OVERLAY);
            self.world_light = world_light;
            rs.set_smooth_light(true);
            if let Some((weather, tick)) = &mut weather {
                let b = camera.base();
                let weather_camera =
                    WeatherCamera { x: b.x, y: b.y, z: b.z, x_old: b.x_old, y_old: b.y_old, z_old: b.z_old };
                let drawn = weather.render_weather(
                    rs,
                    textures,
                    level,
                    &self.atmosphere,
                    &weather_camera,
                    *tick,
                    a,
                    sky.fancy_graphics,
                );
                if let Err(e) = drawn {
                    tracing::warn!("cannot draw the weather: {e}");
                }
            }
            self.render_clouds(rs, textures, sky_level, cam, sky, a, options.clouds);
            match player {
                Some(player) => {
                    let frame = &mut Frame {
                        rs: &mut *rs,
                        textures: &mut *textures,
                        t: &mut *t,
                        level,
                        font,
                        light,
                        cover: None,
                    };
                    self.render_hand(
                        frame,
                        entities,
                        player,
                        map.as_ref(),
                        cam,
                        camera_options,
                        sky.anaglyph3d,
                        a,
                        eye,
                    );
                }
                None => rs.set_smooth_light(false),
            }
        }
        self.finish_frame(rs, target, &options.sky, options.bloom);
    }

    /// A frame's start for a camera standing still, through one eye: [`GameRenderer::begin_frame`] and
    /// [`GameRenderer::begin_eye`] (the sky's tests and scenes, and the client until it has a player).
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
        let cam = CameraView {
            under_water: self.camera_in == CameraMedium::Water,
            under_lava: self.camera_in == CameraMedium::Lava,
            ..CameraView::still(camera, view)
        };
        let fov_override = std::mem::replace(&mut self.fov_override, view.fov);
        self.begin_frame(rs, scene, level, &cam, light, None, a, size);
        let camera_options = CameraOptions::default();
        self.begin_eye(rs, scene, textures, level, None, &cam, &camera_options, options, light, a, None, size);
        self.fov_override = fov_override;
    }

    /// A frame's end for a camera standing still: the clouds and [`GameRenderer::finish_frame`].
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
        let cam = CameraView::still(camera, &SkyView::default());
        self.render_clouds(rs, textures, level, &cam, options, a, clouds);
        let sky = SkyOptions { anaglyph3d: false, ..*options };
        self.finish_frame(rs, scene, &sky, bloom);
    }

    // ------------------------------------------------------------------------------------------------ colour and fog

    /// `setupClearColor(a)`: the colour of the fog looking ahead, and of the empty space behind the world it is
    /// cleared to: the murk under water or in lava, the Nether's slow glow, or the sky along the horizon the way the
    /// camera looks.
    fn setup_clear_color(
        &mut self,
        rs: &mut RenderSystem,
        level: &dyn SkyLevel,
        cam: &CameraView,
        options: &SkyOptions,
        light: &dyn WorldLightColor,
        a: f32,
    ) {
        let c = if cam.under_water {
            self.atmosphere.liquid_color(false, light)
        } else if cam.under_lava {
            self.atmosphere.liquid_color(true, light)
        } else if level.dimension().foggy {
            self.atmosphere.nether_fog_color()
        } else {
            let look = cam.view_vector(a);
            self.atmosphere.fog_color(look[0], look[1], look[2], light)
        };
        self.fog = if options.anaglyph3d { anaglyph_color(c[0], c[1], c[2]) } else { c };
        rs.clear_color(self.fog[0], self.fog[1], self.fog[2], 0.0);
    }

    /// `writeCamera(x, y, z)`: tells the shaders where the camera is and how it looks, for the fog and the world's
    /// light: the view turned back into the world, the camera's place, the size of the view, and how far it reaches
    /// before the world fades away.
    fn write_camera(
        &self,
        rs: &mut RenderSystem,
        cam: &CameraView,
        options: &SkyOptions,
        a: f32,
        width: u32,
        height: u32,
    ) {
        let [x, y, z] = cam.offset(a);
        // Inverted as Matrix4f.invert does it, not by glam's own sums: the normals turned back to the world by it
        // light the hand, and glam's last bits put a few of its pixels one level away from Java's.
        let mut view_inverse = *rs.get_model_view();
        matrix::invert(&mut view_inverse);
        let frame = &mut rs.frame;
        frame.set_matrix(FrameUniforms::VIEW_INVERSE, &view_inverse);
        frame.set(FrameUniforms::CAMERA, x as f32, y as f32, z as f32, self.atmosphere.time);
        let (w, h) = (width as f32, height as f32);
        frame.set(FrameUniforms::VIEWPORT, w, h, 1.0 / w, 1.0 / h);
        let reach = terrain_reach(options.view_distance);
        frame.set(FrameUniforms::WORLD_EDGE, reach * EDGE_FADE_START, reach, 0.0, 0.0);
        rs.upload_frame();
    }

    /// `setupFog(i, a)`: it fades the world into the sky behind it, closing in with rain, storms and morning mist; it
    /// is a murk of the water's or the lava's colour inside them, and the Nether's glow there. Below zero, the fog for
    /// the sky.
    pub fn setup_fog(
        &self,
        rs: &mut RenderSystem,
        i: i32,
        level: &dyn SkyLevel,
        cam: &CameraView,
        options: &SkyOptions,
    ) {
        // Things drawn without a normal of their own (particles, the rain) are lit from all round.
        rs.normal(0.0, 0.0, 0.0);
        rs.color(1.0, 1.0, 1.0, 1.0);
        if cam.under_water {
            rs.set_fog_exp(0.075, self.fog[0], self.fog[1], self.fog[2]);
        } else if cam.under_lava {
            rs.set_fog_exp(2.0, self.fog[0], self.fog[1], self.fog[2]);
        } else {
            // In clear air no fog hides where the terrain ends: the far edge of the world fades into the sky behind it
            // (write_camera's world edge). Rain, storms and morning mist close a fog in from there, toward the colour
            // of the sky along the horizon, fully once they close it in a little.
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
}

/// See [`GameRenderer::bob_hurt`].
fn bob_hurt(rs: &mut RenderSystem, cam: &CameraView, a: f32) {
    let mut hurt = cam.hurt_time as f32 - a;
    if cam.health <= 0 {
        let duration = cam.death_time as f32 + a;
        rs.rotate(40.0 - 8000.0 / (duration + 200.0), 0.0, 0.0, 1.0);
    }
    if hurt >= 0.0 {
        hurt /= cam.hurt_duration as f32;
        hurt = mth::sin(hurt * hurt * hurt * hurt * PI);
        let rr = cam.hurt_dir;
        rs.rotate(-rr, 0.0, 1.0, 0.0);
        rs.rotate(-hurt * 14.0, 0.0, 0.0, 1.0);
        rs.rotate(rr, 0.0, 1.0, 0.0);
    }
}

/// See [`GameRenderer::bob_view`].
fn bob_view(rs: &mut RenderSystem, cam: &CameraView, a: f32) {
    let Some(w) = cam.walk else { return };
    let wda = w.walk_dist - w.walk_dist_o;
    let b = -(w.walk_dist + wda * a);
    let bob = w.o_bob + (w.bob - w.o_bob) * a;
    let tilt = w.o_tilt + (w.tilt - w.o_tilt) * a;
    rs.translate(mth::sin(b * PI) * bob * 0.5, -(mth::cos(b * PI) * bob).abs(), 0.0);
    rs.rotate(mth::sin(b * PI) * bob * 3.0, 0.0, 0.0, 1.0);
    rs.rotate((mth::cos(b * PI - 0.2) * bob).abs() * 5.0, 1.0, 0.0, 0.0);
    rs.rotate(tilt, 1.0, 0.0, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_still_camera_looks_as_its_view_says() {
        let cam =
            CameraView::still(&SkyCamera::at(1.0, 70.0, 2.0, 1.62), &SkyView { y_rot: 90.0, x_rot: 0.0, fov: 70.0 });
        assert_eq!(cam.view_vector(0.5), SkyView { y_rot: 90.0, x_rot: 0.0, fov: 70.0 }.view_vector());
        assert_eq!(cam.offset(0.3), [1.0, 70.0, 2.0]);
        assert_eq!(cam.height_offset - 1.62, 0.0);
    }

    #[test]
    fn the_terrain_reaches_as_far_as_its_grid() {
        assert_eq!(terrain_reach(0), 196.0);
        assert_eq!(terrain_reach(3), 28.0);
    }
}
