//! A test scene for the GPU layer: blocks textured from the block atlas, drawn through the core pipeline into the scene
//! target and finished with the bloom, as the world will be. It has no Java counterpart; it is what WP04 is checked
//! with before the terrain renderer (WP14) exists.
//!
//! On a floor of grass stand two rows of blocks: opaque ones (stone, brick, a log, a bookshelf), glowing ones
//! (glowstone, a lit furnace, lava) whose light goes into the glow buffer and the bloom, cut-out ones (leaves, glass, a
//! spawner, fire as a cross of two quads), and see-through ones (water, ice, the portal) drawn after the rest with
//! blending. Water, lava, fire and the portal are animated ([`crate::ptexture`]). A black outline is drawn round one
//! block, as the block the player looks at is. Each texture is the player's, the Java game's with the reference
//! textures switched on, or a placeholder.
//!
//! `cargo run -p pc-render --example test_scene -- <png>` draws it into a PNG and times its frames.

use super::frame_profiler;
use super::{BlendFunc, FrameUniforms, Gpu, GpuError, MatrixMode, Mesh, Mode, RenderSystem, RenderTarget, SceneTarget};
use crate::ptexture::AnimationContext;
use crate::tesselator::Tesselator;
use crate::texture::stitcher::StitcherError;
use crate::texture::{Icon, IconRegister};
use crate::textures::{AtlasKind, Textures};
use glam::{Mat3, Mat4, Vec3};
use pc_assets::Assets;

#[derive(Debug, thiserror::Error)]
pub enum TestSceneError {
    #[error(transparent)]
    Gpu(#[from] GpuError),
    #[error(transparent)]
    Stitch(#[from] StitcherError),
}

/// How a block is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
    Opaque,
    /// Opaque, but with holes the alpha test cuts out.
    Cutout,
    /// Blended over what is behind, after everything else.
    Translucent,
    /// Two quads crossed through the block, seen from both sides, cut out.
    Cross,
}

struct Block {
    top: &'static str,
    side: &'static str,
    bottom: &'static str,
    /// The face towards the camera (north), if it differs from the sides.
    front: Option<&'static str>,
    layer: Layer,
    /// How strongly it glows, 0 to 15.
    glow: i32,
    tint: [f32; 3],
    /// How high it is: water stands a little lower than a block.
    height: f32,
}

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

const fn block(name: &'static str, layer: Layer) -> Block {
    Block { top: name, side: name, bottom: name, front: None, layer, glow: 0, tint: WHITE, height: 1.0 }
}

/// The blocks and where they stand: (x, y, z), the floor at y = -1.
fn layout() -> Vec<(Block, i32, i32, i32)> {
    let mut blocks = Vec::new();
    for x in -5..=5 {
        for z in -3..=6 {
            let grass = Block {
                top: "grass_top",
                side: "grass_side",
                bottom: "dirt",
                tint: [0.55, 0.8, 0.35],
                ..block("grass_top", Layer::Opaque)
            };
            blocks.push((grass, x, -1, z));
        }
    }
    let log = Block { top: "log_oak_top", bottom: "log_oak_top", ..block("log_oak", Layer::Opaque) };
    let bookshelf = Block { top: "planks_oak", bottom: "planks_oak", ..block("bookshelf", Layer::Opaque) };
    let furnace = Block {
        top: "furnace_top",
        bottom: "furnace_top",
        front: Some("furnace_front_on"),
        glow: 13,
        ..block("furnace_side", Layer::Opaque)
    };
    let row1 = [
        block("stone", Layer::Opaque),
        block("cobblestone", Layer::Opaque),
        block("brick", Layer::Opaque),
        log,
        bookshelf,
        block("gold_block", Layer::Opaque),
        block("diamond_ore", Layer::Opaque),
        Block { glow: 15, ..block("glowstone", Layer::Opaque) },
        furnace,
    ];
    for (i, b) in row1.into_iter().enumerate() {
        blocks.push((b, i as i32 - 4, 0, 0));
    }
    let row2 = [
        Block { tint: [0.4, 0.7, 0.3], ..block("leaves_oak", Layer::Cutout) },
        block("glass", Layer::Cutout),
        block("mob_spawner", Layer::Cutout),
        Block { glow: 15, ..block("lava_still", Layer::Opaque) },
        Block { top: "water_still", tint: [0.25, 0.45, 1.0], height: 0.875, ..block("water_flow", Layer::Translucent) },
        block("ice", Layer::Translucent),
        Block { glow: 11, ..block("portal", Layer::Translucent) },
        Block { glow: 15, ..block("fire_layer_0", Layer::Cross) },
        block("tnt_side", Layer::Opaque),
    ];
    for (i, b) in row2.into_iter().enumerate() {
        blocks.push((b, i as i32 - 4, 0, 3));
    }
    blocks.push((block("obsidian", Layer::Opaque), 0, 1, 3));
    blocks
}

/// A face: its normal, and its corners counter-clockwise seen from outside, each with the texture's U and V (0 or 1).
struct Face {
    normal: [f32; 3],
    corners: [([f32; 3], [f32; 2]); 4],
}

const FACES: [Face; 6] = [
    // Down, up, north (-z), south (+z), west (-x), east (+x).
    Face {
        normal: [0.0, -1.0, 0.0],
        corners: [
            ([0.0, 0.0, 1.0], [0.0, 1.0]),
            ([0.0, 0.0, 0.0], [0.0, 0.0]),
            ([1.0, 0.0, 0.0], [1.0, 0.0]),
            ([1.0, 0.0, 1.0], [1.0, 1.0]),
        ],
    },
    Face {
        normal: [0.0, 1.0, 0.0],
        corners: [
            ([0.0, 1.0, 0.0], [0.0, 0.0]),
            ([0.0, 1.0, 1.0], [0.0, 1.0]),
            ([1.0, 1.0, 1.0], [1.0, 1.0]),
            ([1.0, 1.0, 0.0], [1.0, 0.0]),
        ],
    },
    Face {
        normal: [0.0, 0.0, -1.0],
        corners: [
            ([1.0, 1.0, 0.0], [0.0, 0.0]),
            ([1.0, 0.0, 0.0], [0.0, 1.0]),
            ([0.0, 0.0, 0.0], [1.0, 1.0]),
            ([0.0, 1.0, 0.0], [1.0, 0.0]),
        ],
    },
    Face {
        normal: [0.0, 0.0, 1.0],
        corners: [
            ([0.0, 1.0, 1.0], [0.0, 0.0]),
            ([0.0, 0.0, 1.0], [0.0, 1.0]),
            ([1.0, 0.0, 1.0], [1.0, 1.0]),
            ([1.0, 1.0, 1.0], [1.0, 0.0]),
        ],
    },
    Face {
        normal: [-1.0, 0.0, 0.0],
        corners: [
            ([0.0, 1.0, 0.0], [0.0, 0.0]),
            ([0.0, 0.0, 0.0], [0.0, 1.0]),
            ([0.0, 0.0, 1.0], [1.0, 1.0]),
            ([0.0, 1.0, 1.0], [1.0, 0.0]),
        ],
    },
    Face {
        normal: [1.0, 0.0, 0.0],
        corners: [
            ([1.0, 1.0, 1.0], [0.0, 0.0]),
            ([1.0, 0.0, 1.0], [0.0, 1.0]),
            ([1.0, 0.0, 0.0], [1.0, 1.0]),
            ([1.0, 1.0, 0.0], [1.0, 0.0]),
        ],
    },
];

/// The light a vertex carries: full sky light, and a block's own light and glow (see `LightColor`).
fn light(glow: i32) -> i32 {
    15 << 20 | glow << 4 | glow << 8
}

pub struct TestScene {
    textures: Textures,
    scene: SceneTarget,
    opaque: Mesh,
    translucent: Mesh,
    outline: Tesselator,
    ticks: u64,
}

impl TestScene {
    /// Loads the textures, stitches the block atlas (with mipmaps if `anisotropy` is above 0, as the Anisotropic
    /// Filtering option makes them), starts the animations from seed 0 and builds the blocks' meshes.
    pub fn new(rs: &mut RenderSystem, gpu: &Gpu, assets: Assets, anisotropy: i32) -> Result<Self, TestSceneError> {
        let mut textures = Textures::new(rs, assets.clone());
        textures.set_anisotropy(anisotropy);
        let blocks = layout();
        let mut names: Vec<&'static str> = Vec::new();
        for (b, ..) in &blocks {
            names.extend([b.top, b.side, b.bottom]);
            names.extend(b.front);
        }
        // The animations' sprites, whether or not a block shows them.
        names.extend([
            "water_still",
            "water_flow",
            "lava_still",
            "lava_flow",
            "fire_layer_0",
            "fire_layer_1",
            "portal",
        ]);
        textures.atlas_mut(AtlasKind::Blocks).add_registrar(move |register: &mut dyn IconRegister| {
            for name in &names {
                register.register_icon(name);
            }
        });
        textures.reload_atlases()?;
        textures.add_game_animations();
        textures.reset_animations(0, &AnimationContext::default());

        let mut opaque = Tesselator::new();
        let mut translucent = Tesselator::new();
        opaque.begin();
        translucent.begin();
        let atlas = textures.get_block_atlas();
        for (b, x, y, z) in &blocks {
            let t = if b.layer == Layer::Translucent { &mut translucent } else { &mut opaque };
            let (x, y, z) = (*x as f64, *y as f64, *z as f64);
            t.color_f(b.tint[0], b.tint[1], b.tint[2]);
            t.tex2(light(b.glow));
            if b.layer == Layer::Cross {
                let icon = atlas.sprite(b.side);
                for (a, c) in [((0.0, 0.0), (1.0, 1.0)), ((0.0, 1.0), (1.0, 0.0))] {
                    for (p, q) in [(a, c), (c, a)] {
                        t.normal(0.0, 1.0, 0.0);
                        t.vertex_uv(x + p.0, y + 1.0, z + p.1, icon.get_u(0.0) as f64, icon.get_v(0.0) as f64);
                        t.vertex_uv(x + p.0, y, z + p.1, icon.get_u(0.0) as f64, icon.get_v(16.0) as f64);
                        t.vertex_uv(x + q.0, y, z + q.1, icon.get_u(16.0) as f64, icon.get_v(16.0) as f64);
                        t.vertex_uv(x + q.0, y + 1.0, z + q.1, icon.get_u(16.0) as f64, icon.get_v(0.0) as f64);
                    }
                }
                continue;
            }
            for (i, face) in FACES.iter().enumerate() {
                let name = match i {
                    0 => b.bottom,
                    1 => b.top,
                    2 => b.front.unwrap_or(b.side),
                    _ => b.side,
                };
                let icon = atlas.sprite(name);
                // Only grass's top is tinted, as the grass colour tints it; its sides and the dirt are not.
                if b.top == "grass_top" {
                    let tint = if i == 1 { b.tint } else { WHITE };
                    t.color_f(tint[0], tint[1], tint[2]);
                }
                t.normal(face.normal[0], face.normal[1], face.normal[2]);
                for (corner, uv) in &face.corners {
                    let height = b.height as f64;
                    t.vertex_uv(
                        x + corner[0] as f64,
                        y + corner[1] as f64 * height,
                        z + corner[2] as f64,
                        icon.get_u(uv[0] as f64 * 16.0) as f64,
                        icon.get_v(uv[1] as f64 * 16.0) as f64,
                    );
                }
            }
        }
        let mut meshes = [Mesh::new(), Mesh::new()];
        opaque.end_mesh(&mut meshes[0], &rs.device);
        translucent.end_mesh(&mut meshes[1], &rs.device);
        let [opaque, translucent] = meshes;
        Ok(Self {
            textures,
            scene: SceneTarget::new(gpu, &assets)?,
            opaque,
            translucent,
            outline: Tesselator::new(),
            ticks: 0,
        })
    }

    /// One game tick: the animations' next frames.
    pub fn tick(&mut self) {
        self.textures.tick(&AnimationContext::default());
        self.ticks += 1;
    }

    pub fn textures(&self) -> &Textures {
        &self.textures
    }

    /// Draws the scene into `outer`, `width` by `height`, the camera turned `angle` degrees round it. Call between
    /// [`RenderSystem::begin_frame`] and [`RenderSystem::end_frame`].
    pub fn draw(&mut self, rs: &mut RenderSystem, outer: &RenderTarget, angle: f32) -> Result<(), TestSceneError> {
        let (width, height) = (outer.width, outer.height);
        rs.bind_target(outer);
        rs.viewport(0, 0, width, height);
        self.scene.begin(rs, width, height);
        rs.color_mask(true, true, true, true);
        rs.depth_mask(true);
        rs.clear_color(0.53, 0.68, 0.95, 1.0);
        rs.clear(true, true);
        rs.clear_glow();

        // The camera, up and to the front of the blocks, looking down at them.
        let centre = Vec3::new(0.0, 0.3, 1.8);
        let turn = angle.to_radians();
        let eye = centre + Vec3::new(turn.sin() * -3.5, 4.2, -turn.cos() * 8.5);
        let view = Mat4::look_at_rh(eye, centre, Vec3::Y);
        rs.frame.set_matrix(FrameUniforms::VIEW_INVERSE, &Mat4::from_mat3(Mat3::from_mat4(view)).inverse());
        rs.frame.set(FrameUniforms::CAMERA, eye.x, eye.y, eye.z, 0.0);
        let sun = Vec3::new(-0.45, 0.8, -0.4).normalize();
        rs.frame.set(FrameUniforms::LIGHT_DIR, sun.x, sun.y, sun.z, 0.0);
        rs.frame.set(FrameUniforms::SUN_LIGHT, 1.0, 0.95, 0.85, 1.0);
        rs.frame.set(FrameUniforms::SKY_AMBIENT, 0.5, 0.56, 0.68, 0.0);
        rs.upload_frame();
        self.scene.copy_sky(rs);

        rs.matrix_mode(MatrixMode::Projection);
        rs.load_identity();
        rs.perspective(70.0, width as f32 / height.max(1) as f32, 0.05, 128.0);
        rs.matrix_mode(MatrixMode::ModelView);
        rs.load_identity();
        rs.mult_matrix(&view);

        // The solid and cut-out blocks.
        rs.begin_section(frame_profiler::TERRAIN);
        rs.enable_texture();
        rs.enable_alpha_test();
        rs.alpha_threshold(self.textures.block_cutout());
        rs.set_world_lighting(true);
        rs.enable_depth_test();
        rs.depth_mask(true);
        rs.enable_cull();
        rs.disable_blend();
        rs.color(1.0, 1.0, 1.0, 1.0);
        self.textures.bind_block_atlas(rs)?;
        rs.draw_mesh(&self.opaque);
        rs.end_section(frame_profiler::TERRAIN);
        self.scene.copy_behind(rs);

        // The see-through blocks, blended over the rest.
        rs.begin_section(frame_profiler::TRANSLUCENT);
        rs.enable_blend();
        rs.blend_func(BlendFunc::ALPHA);
        rs.depth_mask(false);
        rs.draw_mesh(&self.translucent);
        rs.depth_mask(true);

        // The outline round the obsidian on the lava, as LevelRenderer.renderHitOutline draws it.
        rs.set_world_lighting(false);
        rs.disable_texture();
        rs.color(0.0, 0.0, 0.0, 0.4);
        rs.line_width(2.0);
        let (x0, y0, z0, x1, y1, z1) = (-0.002, 0.998, 2.998, 1.002, 2.002, 4.002);
        let t = &mut self.outline;
        for y in [y0, y1] {
            t.begin_mode(Mode::LineStrip);
            for (x, z) in [(x0, z0), (x1, z0), (x1, z1), (x0, z1), (x0, z0)] {
                t.vertex(x, y, z);
            }
            t.end(rs);
        }
        t.begin_mode(Mode::Lines);
        for (x, z) in [(x0, z0), (x1, z0), (x1, z1), (x0, z1)] {
            t.vertex(x, y0, z);
            t.vertex(x, y1, z);
        }
        t.end(rs);
        rs.enable_texture();
        rs.disable_blend();
        rs.color(1.0, 1.0, 1.0, 1.0);
        rs.end_section(frame_profiler::TRANSLUCENT);

        rs.begin_section(frame_profiler::POST);
        self.scene.finish(rs, true);
        rs.end_section(frame_profiler::POST);
        Ok(())
    }
}
