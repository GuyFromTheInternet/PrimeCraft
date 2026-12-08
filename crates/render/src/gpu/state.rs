//! The drawing state (Java: the state half of `gpu.RenderSystem`): three matrix stacks, the current colour, normal and
//! light, the shader's switches, and the switches OpenGL still had (blending, depth, culling, polygon offset, colour
//! masks). [`super::RenderSystem`] derefs to a [`DrawState`], so ported code calls `rs.enable_blend()`,
//! `rs.translate(..)` and the rest by the Java's names.
//!
//! The state is the game's own and nothing reads it but the next draw. A draw takes from it a [`PipelineState`] (the
//! part fixed in a wgpu pipeline: blending, depth, culling, masks) and its [`DrawUniforms`] (the rest: matrices, fog,
//! colour, flags), which go to the shader by a dynamic offset into one buffer.
//!
//! Blend factors and depth functions keep OpenGL's numbers where ported code passes them ([`BlendFunc::from_gl`],
//! [`depth_func_from_gl`]), so `glBlendFunc(770, 771)` becomes `rs.blend_func_gl(770, 771)`.

use super::matrix::{self, MatrixStack};
use bytemuck::{Pod, Zeroable};
use glam::Mat4;

// Shader switches; frame.wgsl has the same numbers.
pub const FLAG_TEXTURE: i32 = 1;
pub const FLAG_ALPHA_TEST: i32 = 2;
pub const FLAG_FOG: i32 = 4;
pub const FLAG_ITEM_LIGHT: i32 = 8;
pub const FLAG_WORLD_LIGHT: i32 = 16;
pub const FLAG_SMOOTH_LIGHT: i32 = 32;
pub const FLAG_TERRAIN: i32 = 64;
/// Set while blending is on, kept so by `enable_blend` and `disable_blend`: what fades in fades by it.
pub const FLAG_BLEND: i32 = 128;

/// Sky and block light 15, no glow: what something without a light of its own is drawn with.
pub const FULL_BRIGHT: i32 = 15 << 20 | 15 << 4;

/// Which matrix stack the matrix calls change (glMatrixMode).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatrixMode {
    ModelView,
    Projection,
    Texture,
}

impl MatrixMode {
    /// From OpenGL's numbers: 5888 model-view, 5889 projection, 5890 texture.
    pub fn from_gl(mode: i32) -> Self {
        match mode {
            5889 => Self::Projection,
            5890 => Self::Texture,
            _ => Self::ModelView,
        }
    }
}

/// The state of one draw as the core shader reads it: `Draw` in core.wgsl, field for field.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct DrawUniforms {
    pub model_view: [[f32; 4]; 4],
    pub projection: [[f32; 4]; 4],
    pub texture_matrix: [[f32; 4]; 4],
    /// The inverse transpose of the model-view's 3x3 part, by columns, each padded to four floats.
    pub normal_matrix: [[f32; 4]; 3],
    /// Start, end, density and mode (0 linear sky fog, 1 exponential, 2 flat).
    pub fog: [f32; 4],
    pub fog_color: [f32; 4],
    pub item_light0: [f32; 4],
    pub item_light1: [f32; 4],
    pub light_point: [f32; 4],
    /// Line width in pixels, then the viewport's width and height.
    pub line: [f32; 4],
    pub color: [f32; 4],
    pub normal: [f32; 4],
    /// The current light's two shorts, `light & 0xFFFF` and `light >>> 16`.
    pub light: [f32; 4],
    pub flags: i32,
    pub alpha_threshold: f32,
    pub fade: f32,
    /// The `HAS_` bits of the attributes the vertices carry.
    pub attributes: u32,
}

const _: () = assert!(std::mem::size_of::<DrawUniforms>() == 400);

/// A blend function, the same for colour and alpha, as glBlendFunc set it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlendFunc {
    pub src: wgpu::BlendFactor,
    pub dst: wgpu::BlendFactor,
}

impl BlendFunc {
    /// OpenGL's default, ONE and ZERO: what is drawn replaces what was there.
    pub const REPLACE: Self = Self { src: wgpu::BlendFactor::One, dst: wgpu::BlendFactor::Zero };
    /// SRC_ALPHA and ONE_MINUS_SRC_ALPHA (770, 771), the usual see-through blending.
    pub const ALPHA: Self = Self { src: wgpu::BlendFactor::SrcAlpha, dst: wgpu::BlendFactor::OneMinusSrcAlpha };
    /// ONE and ONE: adding light.
    pub const ADD: Self = Self { src: wgpu::BlendFactor::One, dst: wgpu::BlendFactor::One };

    /// From OpenGL's numbers, as b1.7.3's code passes them. An unknown number is a bug in the caller.
    pub fn from_gl(src: i32, dst: i32) -> Self {
        Self { src: blend_factor_from_gl(src), dst: blend_factor_from_gl(dst) }
    }

    pub fn state(self) -> wgpu::BlendState {
        let component =
            wgpu::BlendComponent { src_factor: self.src, dst_factor: self.dst, operation: wgpu::BlendOperation::Add };
        wgpu::BlendState { color: component, alpha: component }
    }
}

fn blend_factor_from_gl(factor: i32) -> wgpu::BlendFactor {
    use wgpu::BlendFactor as F;
    match factor {
        0 => F::Zero,
        1 => F::One,
        0x300 => F::Src,
        0x301 => F::OneMinusSrc,
        0x302 => F::SrcAlpha,
        0x303 => F::OneMinusSrcAlpha,
        0x304 => F::DstAlpha,
        0x305 => F::OneMinusDstAlpha,
        0x306 => F::Dst,
        0x307 => F::OneMinusDst,
        0x308 => F::SrcAlphaSaturated,
        0x8001 | 0x8003 => F::Constant,
        0x8002 | 0x8004 => F::OneMinusConstant,
        _ => panic!("no OpenGL blend factor {factor:#x}"),
    }
}

/// A depth function from OpenGL's numbers (512 NEVER to 519 ALWAYS). Depths are in the same range as OpenGL's window
/// depths, so the comparisons mean the same.
pub fn depth_func_from_gl(func: i32) -> wgpu::CompareFunction {
    use wgpu::CompareFunction as C;
    match func {
        512 => C::Never,
        513 => C::Less,
        514 => C::Equal,
        515 => C::LessEqual,
        516 => C::Greater,
        517 => C::NotEqual,
        518 => C::GreaterEqual,
        519 => C::Always,
        _ => panic!("no OpenGL depth function {func}"),
    }
}

/// What of a draw's state is fixed in its pipeline, normalised so that switches that do nothing do not make another
/// pipeline: the blend function only while blending, the depth function only while testing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PipelineState {
    pub blend: Option<BlendFunc>,
    /// The comparison, `None` with the depth test off (which, as in OpenGL, writes no depth either).
    pub depth_test: Option<wgpu::CompareFunction>,
    pub depth_write: bool,
    pub cull: bool,
    /// Polygon offset: the factor's bits and the units, while it is on.
    pub polygon_offset: Option<(u32, i32)>,
    pub color_mask: wgpu::ColorWrites,
    pub glow_mask: bool,
}

/// RenderSystem's state: see the module documentation. Starts as `Minecraft.startGame` left it: texturing on, the
/// depth test on with LEQUAL, the alpha test on at 0.1, everything else as OpenGL starts.
#[derive(Clone, Debug)]
pub struct DrawState {
    pub model_view: MatrixStack,
    pub projection: MatrixStack,
    pub texture_matrix: MatrixStack,
    mode: MatrixMode,
    flags: i32,
    alpha_threshold: f32,
    fog: [f32; 4],
    fog_color: [f32; 3],
    item_light0: [f32; 3],
    item_light1: [f32; 3],
    light_point: [f32; 4],
    fade: f32,
    line_width: f32,
    color: [f32; 4],
    normal: [f32; 3],
    light: i32,
    blend: bool,
    blend_func: BlendFunc,
    depth_test: bool,
    depth_func: wgpu::CompareFunction,
    depth_mask: bool,
    cull: bool,
    polygon_offset: bool,
    offset_factor: f32,
    offset_units: f32,
    color_mask: wgpu::ColorWrites,
    glow_mask: bool,
    viewport: [u32; 4],
    /// WP19: the scissor box, in pixels from the target's top left, while one is set (`glScissor` with
    /// `GL_SCISSOR_TEST`).
    scissor: Option<[u32; 4]>,
    /// The normal matrix of the model-view at a version, worked out again only when it changes.
    normal_matrix: [[f32; 4]; 3],
    normal_version: u64,
    /// WP16: the state as it was when the sun's shadow pass began, while it lasts ([`DrawState::begin_shadow_pass`]).
    shadow_pass: Option<ShadowSaved>,
}

/// What `RenderSystem.beginShadowPass` kept, to put back at its end.
#[derive(Clone, Copy, Debug)]
struct ShadowSaved {
    flags: i32,
    alpha_threshold: f32,
    blend: bool,
    cull: bool,
    depth_test: bool,
    depth_mask: bool,
    depth_func: wgpu::CompareFunction,
    viewport: [u32; 4],
}

impl Default for DrawState {
    fn default() -> Self {
        Self::new()
    }
}

impl DrawState {
    pub fn new() -> Self {
        let model_view = MatrixStack::new("model-view", 64);
        let normal_version = model_view.version();
        Self {
            model_view,
            projection: MatrixStack::new("projection", 16),
            texture_matrix: MatrixStack::new("texture", 8),
            mode: MatrixMode::ModelView,
            flags: FLAG_TEXTURE | FLAG_ALPHA_TEST,
            alpha_threshold: 0.1,
            fog: [0.0, 1.0, 0.0, 0.0],
            fog_color: [0.0; 3],
            item_light0: [0.0, 1.0, 0.0],
            item_light1: [0.0, 1.0, 0.0],
            light_point: [0.0; 4],
            fade: 1.0,
            line_width: 1.0,
            color: [1.0; 4],
            normal: [0.0, 0.0, 1.0],
            light: FULL_BRIGHT,
            blend: false,
            blend_func: BlendFunc::REPLACE,
            depth_test: true,
            depth_func: wgpu::CompareFunction::LessEqual,
            depth_mask: true,
            cull: false,
            polygon_offset: false,
            offset_factor: 0.0,
            offset_units: 0.0,
            color_mask: wgpu::ColorWrites::ALL,
            glow_mask: true,
            viewport: [0, 0, 1, 1],
            scissor: None,
            normal_matrix: matrix::normal_matrix(&Mat4::IDENTITY),
            normal_version,
            shadow_pass: None,
        }
    }

    // ------------------------------------------------------------------------------------------------ WP16: shadows

    /// Draws only depth from now until [`Self::end_shadow_pass`], into the bound target, a square of `size` texels
    /// (`RenderSystem.beginShadowPass`): everything drawn casts its shadow into the sun's shadow map, both its sides,
    /// and none where its texture is cut out; the world's plants, torches and fire cast none (see
    /// [`Self::set_terrain`]). Lines are not drawn. The state the pass changes is put back when it ends.
    pub fn begin_shadow_pass(&mut self, size: u32) {
        self.shadow_pass = Some(ShadowSaved {
            flags: self.flags,
            alpha_threshold: self.alpha_threshold,
            blend: self.blend,
            cull: self.cull,
            depth_test: self.depth_test,
            depth_mask: self.depth_mask,
            depth_func: self.depth_func,
            viewport: self.viewport,
        });
        self.viewport(0, 0, size, size);
        self.enable_depth_test();
        self.depth_mask(true);
        self.depth_func(wgpu::CompareFunction::LessEqual);
        self.disable_cull();
        self.disable_blend();
        self.enable_texture();
        self.enable_alpha_test();
        self.alpha_threshold(0.1);
    }

    /// Ends the shadow pass, putting back the state it changed (`RenderSystem.endShadowPass`).
    pub fn end_shadow_pass(&mut self) {
        let Some(saved) = self.shadow_pass.take() else { return };
        self.flags = saved.flags;
        self.alpha_threshold = saved.alpha_threshold;
        if saved.blend {
            self.enable_blend();
        } else {
            self.disable_blend();
        }
        self.cull = saved.cull;
        self.depth_test = saved.depth_test;
        self.depth_mask = saved.depth_mask;
        self.depth_func = saved.depth_func;
        self.viewport = saved.viewport;
    }

    /// Whether the shadow pass is on (`RenderSystem.isShadowPass`).
    pub fn is_shadow_pass(&self) -> bool {
        self.shadow_pass.is_some()
    }

    // ------------------------------------------------------------------------------------------------ matrices

    pub fn matrix_mode(&mut self, mode: MatrixMode) {
        self.mode = mode;
    }

    fn current(&mut self) -> &mut MatrixStack {
        match self.mode {
            MatrixMode::ModelView => &mut self.model_view,
            MatrixMode::Projection => &mut self.projection,
            MatrixMode::Texture => &mut self.texture_matrix,
        }
    }

    pub fn push_matrix(&mut self) {
        self.current().push();
    }

    pub fn pop_matrix(&mut self) {
        self.current().pop();
    }

    pub fn load_identity(&mut self) {
        self.current().load_identity();
    }

    pub fn translate(&mut self, x: f32, y: f32, z: f32) {
        self.current().translate(x, y, z);
    }

    /// `translate` with doubles, each made a float first, as the Java's overload did.
    pub fn translate_d(&mut self, x: f64, y: f64, z: f64) {
        self.translate(x as f32, y as f32, z as f32);
    }

    /// Rotates by an angle in degrees about an axis, as glRotatef did.
    pub fn rotate(&mut self, degrees: f32, x: f32, y: f32, z: f32) {
        self.current().rotate(degrees, x, y, z);
    }

    pub fn scale(&mut self, x: f32, y: f32, z: f32) {
        self.current().scale(x, y, z);
    }

    pub fn scale_d(&mut self, x: f64, y: f64, z: f64) {
        self.scale(x as f32, y as f32, z as f32);
    }

    pub fn ortho(&mut self, left: f64, right: f64, bottom: f64, top: f64, near: f64, far: f64) {
        self.current().ortho(left, right, bottom, top, near, far);
    }

    pub fn perspective(&mut self, fov_y: f32, aspect: f32, near: f32, far: f32) {
        self.current().perspective(fov_y, aspect, near, far);
    }

    pub fn mult_matrix(&mut self, m: &Mat4) {
        self.current().multiply(m);
    }

    /// The current model-view matrix.
    pub fn get_model_view(&self) -> &Mat4 {
        self.model_view.top()
    }

    pub fn get_projection(&self) -> &Mat4 {
        self.projection.top()
    }

    // ------------------------------------------------------------------------------------------------ shader switches

    fn set_flag(&mut self, flag: i32, on: bool) {
        self.flags = if on { self.flags | flag } else { self.flags & !flag };
    }

    pub fn flags(&self) -> i32 {
        self.flags
    }

    pub fn enable_texture(&mut self) {
        self.set_flag(FLAG_TEXTURE, true);
    }

    pub fn disable_texture(&mut self) {
        self.set_flag(FLAG_TEXTURE, false);
    }

    /// Drops fragments whose alpha is not above the threshold, as the old alpha test did.
    pub fn enable_alpha_test(&mut self) {
        self.set_flag(FLAG_ALPHA_TEST, true);
    }

    pub fn disable_alpha_test(&mut self) {
        self.set_flag(FLAG_ALPHA_TEST, false);
    }

    pub fn alpha_threshold(&mut self, threshold: f32) {
        self.alpha_threshold = threshold;
    }

    pub fn enable_fog(&mut self) {
        self.set_flag(FLAG_FOG, true);
    }

    pub fn disable_fog(&mut self) {
        self.set_flag(FLAG_FOG, false);
    }

    /// Lights by the two item lights ([`Self::set_item_lights`]) and each vertex's normal, as items in menus are lit.
    pub fn enable_lighting(&mut self) {
        self.set_flag(FLAG_ITEM_LIGHT, true);
    }

    pub fn disable_lighting(&mut self) {
        self.set_flag(FLAG_ITEM_LIGHT, false);
    }

    /// Lights by the world's light: each vertex's sky and block light (or the current light), the sun's direction
    /// against its normal, and the colours of the frame's light. Takes precedence over item lighting.
    pub fn set_world_lighting(&mut self, on: bool) {
        self.set_flag(FLAG_WORLD_LIGHT, on);
    }

    pub fn is_world_lighting(&self) -> bool {
        self.flags & FLAG_WORLD_LIGHT != 0
    }

    /// With world lighting, takes each vertex's light from the light volume where the vertex is: for what moves.
    pub fn set_smooth_light(&mut self, on: bool) {
        self.set_flag(FLAG_SMOOTH_LIGHT, on);
    }

    pub fn is_smooth_light(&self) -> bool {
        self.flags & FLAG_SMOOTH_LIGHT != 0
    }

    /// With world lighting, reads the world's light for all that is drawn at one point, relative to the camera: for
    /// the hand in first person, which reaches into walls.
    pub fn set_light_point(&mut self, x: f32, y: f32, z: f32) {
        self.light_point = [x, y, z, 1.0];
    }

    pub fn clear_light_point(&mut self) {
        self.light_point[3] = 0.0;
    }

    /// How far what is drawn from now on has faded in, 0 to 1 (clamped).
    pub fn set_fade(&mut self, value: f32) {
        self.fade = value.max(0.0).min(1.0);
    }

    /// Whether what is drawn is the world's own blocks, whose corners the falling blocks shade too.
    pub fn set_terrain(&mut self, on: bool) {
        self.set_flag(FLAG_TERRAIN, on);
    }

    /// The directions the two item lights shine from, turned by the current model-view matrix the way glLight placed
    /// its lights.
    pub fn set_item_lights(&mut self, x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32) {
        self.item_light0 = matrix::eye_direction(self.model_view.top(), x0, y0, z0);
        self.item_light1 = matrix::eye_direction(self.model_view.top(), x1, y1, z1);
    }

    /// The fog of the open air: see `RenderSystem.setFogLinear`.
    pub fn set_fog_linear(&mut self, start: f32, end: f32, amount: f32) {
        self.fog = [start, end.max(start + 0.01), amount, 0.0];
    }

    /// Fog that thickens exponentially toward a flat colour, as inside water and lava.
    pub fn set_fog_exp(&mut self, density: f32, r: f32, g: f32, b: f32) {
        self.fog[2] = density;
        self.fog[3] = 1.0;
        self.fog_color = [r, g, b];
    }

    /// Fog that rises linearly toward a flat colour, ignoring the sky (the clouds, the Nether).
    pub fn set_fog_flat(&mut self, start: f32, end: f32, r: f32, g: f32, b: f32) {
        self.fog[0] = start;
        self.fog[1] = end.max(start + 0.01);
        self.fog[3] = 2.0;
        self.fog_color = [r, g, b];
    }

    /// The fog as set now: start, end, density, mode, then the flat colour (`RenderSystem.getFog`).
    pub fn get_fog(&self) -> [f32; 7] {
        let [s, e, d, m] = self.fog;
        [s, e, d, m, self.fog_color[0], self.fog_color[1], self.fog_color[2]]
    }

    pub fn line_width(&mut self, width: f32) {
        self.line_width = width;
    }

    // ------------------------------------------------------------------------------------------------ current attributes

    pub fn color(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.color = [r, g, b, a];
    }

    pub fn color3(&mut self, r: f32, g: f32, b: f32) {
        self.color(r, g, b, 1.0);
    }

    pub fn get_color(&self) -> [f32; 4] {
        self.color
    }

    /// The normal of vertices that carry none, as glNormal3f set it.
    pub fn normal(&mut self, x: f32, y: f32, z: f32) {
        self.normal = [x, y, z];
    }

    /// The light of vertices that carry none: a `LightColor`, plus 256 times a glow of 0 to 15.
    pub fn set_light(&mut self, packed: i32) {
        self.light = packed;
    }

    pub fn get_light(&self) -> i32 {
        self.light
    }

    // ------------------------------------------------------------------------------------------------ pipeline switches

    pub fn is_blend(&self) -> bool {
        self.blend
    }

    pub fn enable_blend(&mut self) {
        self.blend = true;
        self.set_flag(FLAG_BLEND, true);
    }

    pub fn disable_blend(&mut self) {
        self.blend = false;
        self.set_flag(FLAG_BLEND, false);
    }

    pub fn blend_func(&mut self, func: BlendFunc) {
        self.blend_func = func;
    }

    /// `glBlendFunc` with OpenGL's numbers.
    pub fn blend_func_gl(&mut self, src: i32, dst: i32) {
        self.blend_func = BlendFunc::from_gl(src, dst);
    }

    pub fn enable_depth_test(&mut self) {
        self.depth_test = true;
    }

    pub fn disable_depth_test(&mut self) {
        self.depth_test = false;
    }

    pub fn depth_func(&mut self, func: wgpu::CompareFunction) {
        self.depth_func = func;
    }

    /// `glDepthFunc` with OpenGL's numbers.
    pub fn depth_func_gl(&mut self, func: i32) {
        self.depth_func = depth_func_from_gl(func);
    }

    pub fn depth_mask(&mut self, mask: bool) {
        self.depth_mask = mask;
    }

    /// Whether faces turned away are dropped (the back ones, counter-clockwise in front, as always here).
    pub fn is_cull_enabled(&self) -> bool {
        self.cull
    }

    pub fn enable_cull(&mut self) {
        self.cull = true;
    }

    pub fn disable_cull(&mut self) {
        self.cull = false;
    }

    pub fn enable_polygon_offset(&mut self) {
        self.polygon_offset = true;
    }

    pub fn disable_polygon_offset(&mut self) {
        self.polygon_offset = false;
    }

    pub fn polygon_offset(&mut self, factor: f32, units: f32) {
        self.offset_factor = factor;
        self.offset_units = units;
    }

    pub fn color_mask(&mut self, r: bool, g: bool, b: bool, a: bool) {
        let mut mask = wgpu::ColorWrites::empty();
        mask.set(wgpu::ColorWrites::RED, r);
        mask.set(wgpu::ColorWrites::GREEN, g);
        mask.set(wgpu::ColorWrites::BLUE, b);
        mask.set(wgpu::ColorWrites::ALPHA, a);
        self.color_mask = mask;
    }

    /// Whether what is drawn next leaves its glow in the scene's glow buffer: off for what is laid over the world
    /// without being part of it (the cracks of a block being broken).
    pub fn glow_mask(&mut self, write: bool) {
        self.glow_mask = write;
    }

    /// The part of the target drawn into, in pixels from its top left (OpenGL's went from the bottom left: callers
    /// passing whole targets, as the game does, see no difference).
    pub fn viewport(&mut self, x: u32, y: u32, width: u32, height: u32) {
        self.viewport = [x, y, width, height];
    }

    pub fn get_viewport(&self) -> [u32; 4] {
        self.viewport
    }

    /// WP19: draws from now on reach only the box (x, y, width, height), in pixels from the target's top left, until
    /// [`Self::disable_scissor`] (`glScissor` and `glEnable(GL_SCISSOR_TEST)`; OpenGL's box went from the bottom left).
    pub fn enable_scissor(&mut self, x: u32, y: u32, width: u32, height: u32) {
        self.scissor = Some([x, y, width, height]);
    }

    /// WP19: `glDisable(GL_SCISSOR_TEST)`.
    pub fn disable_scissor(&mut self) {
        self.scissor = None;
    }

    /// WP19: the scissor box while one is set.
    pub fn get_scissor(&self) -> Option<[u32; 4]> {
        self.scissor
    }

    pub fn get_viewport_width(&self) -> u32 {
        self.viewport[2]
    }

    pub fn get_viewport_height(&self) -> u32 {
        self.viewport[3]
    }

    // ------------------------------------------------------------------------------------------------ for a draw

    /// The part of the state a pipeline fixes.
    pub fn pipeline_state(&self) -> PipelineState {
        PipelineState {
            blend: self.blend.then_some(self.blend_func),
            depth_test: self.depth_test.then_some(self.depth_func),
            depth_write: self.depth_test && self.depth_mask,
            cull: self.cull,
            polygon_offset: self.polygon_offset.then(|| (self.offset_factor.to_bits(), self.offset_units as i32)),
            color_mask: self.color_mask,
            glow_mask: self.glow_mask,
        }
    }

    /// The uniforms of a draw whose vertices carry the attributes given (the `HAS_` bits).
    pub fn uniforms(&mut self, attributes: u32) -> DrawUniforms {
        if self.normal_version != self.model_view.version() {
            self.normal_version = self.model_view.version();
            self.normal_matrix = matrix::normal_matrix(self.model_view.top());
        }
        let v4 = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
        DrawUniforms {
            model_view: self.model_view.top().to_cols_array_2d(),
            projection: self.projection.top().to_cols_array_2d(),
            texture_matrix: self.texture_matrix.top().to_cols_array_2d(),
            normal_matrix: self.normal_matrix,
            fog: self.fog,
            fog_color: v4(self.fog_color, 1.0),
            item_light0: v4(self.item_light0, 0.0),
            item_light1: v4(self.item_light1, 0.0),
            light_point: self.light_point,
            line: [self.line_width, self.viewport[2] as f32, self.viewport[3] as f32, 0.0],
            color: self.color,
            normal: v4(self.normal, 0.0),
            light: [(self.light & 0xFFFF) as f32, ((self.light as u32) >> 16) as f32, 0.0, 0.0],
            flags: self.flags,
            alpha_threshold: self.alpha_threshold,
            fade: self.fade,
            attributes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_that_do_nothing_make_no_new_pipeline() {
        let mut s = DrawState::new();
        let before = s.pipeline_state();
        s.blend_func(BlendFunc::ALPHA);
        s.depth_func(wgpu::CompareFunction::Always);
        s.disable_depth_test();
        s.depth_func(wgpu::CompareFunction::LessEqual);
        s.enable_depth_test();
        assert_eq!(s.pipeline_state(), before);
        s.enable_blend();
        assert_eq!(s.pipeline_state().blend, Some(BlendFunc::ALPHA));
        assert_eq!(s.flags() & FLAG_BLEND, FLAG_BLEND);
    }

    #[test]
    fn current_light_is_split_as_opengl_had_it() {
        let mut s = DrawState::new();
        s.set_light(-0x0001_0000 | 0x00F0);
        let u = s.uniforms(0);
        assert_eq!(u.light[0], 240.0);
        assert_eq!(u.light[1], 65535.0);
        assert_eq!(BlendFunc::from_gl(770, 771), BlendFunc::ALPHA);
        assert_eq!(depth_func_from_gl(515), wgpu::CompareFunction::LessEqual);
    }

    #[test]
    fn normal_matrix_follows_the_model_view() {
        let mut s = DrawState::new();
        s.scale(2.0, 2.0, 2.0);
        assert_eq!(s.uniforms(0).normal_matrix[0][0], 0.5);
        s.load_identity();
        assert_eq!(s.uniforms(0).normal_matrix[0][0], 1.0);
    }
}
