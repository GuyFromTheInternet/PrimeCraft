//! Mob and object models: boxes on a skin, posed each frame (Java: `net.minecraft.client.model`).
//!
//! A model is a set of [`Cube`]s (parts) with a pose worked out from the mob's walk, its head's turn and its own
//! state ([`Model::setup_anim`]), exactly as the Java worked it out. Drawing differs in one way: the Java drew each part
//! as its own draw, under its own matrix, and here [`Model::render`] puts every part's quads, already moved into place,
//! into a [`ModelBuffer`], which [`ModelBuffer::draw`] then draws at once under the model's matrix. The parts are moved
//! with the same float operations the Java's matrix stack used, so the geometry is the Java's; a mob costs one draw
//! instead of six to eleven.

pub mod boat;
pub mod chicken;
pub mod cow;
pub mod creeper;
pub mod cube;
pub mod ghast;
pub mod humanoid;
pub mod minecart;
pub mod pig;
pub mod polygon;
pub mod quadruped;
pub mod sheep;
pub mod sheep_fur;
pub mod sign;
pub mod skeleton;
pub mod slime;
pub mod spider;
pub mod squid;
pub mod vertex;
pub mod wolf;
pub mod zombie;

pub use boat::BoatModel;
pub use chicken::ChickenModel;
pub use cow::CowModel;
pub use creeper::CreeperModel;
pub use cube::Cube;
pub use ghast::GhastModel;
pub use humanoid::HumanoidModel;
pub use minecart::MinecartModel;
pub use quadruped::QuadrupedModel;
pub use sign::SignModel;
pub use slime::SlimeModel;
pub use spider::SpiderModel;
pub use squid::SquidModel;
pub use wolf::WolfModel;

use glam::Mat4;
use pc_world::entity::Entity;

use crate::gpu::draw_list::Mode;
use crate::gpu::matrix;
use crate::gpu::pipelines::RenderSystem;
use crate::gpu::vertex_layout::{self, Vertex};

/// What a model is posed from, as the Java passed it to `render` and `setupAnim`: the walk's distance (`time`) and
/// speed (`r`), the mob's own animation (`bob`: age, a chicken's wings, a squid's tentacles), the head's turn from the
/// body and its pitch in degrees, and the size of a skin pixel in blocks (`scale`, nearly always 1/16).
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Pose {
    pub time: f32,
    pub r: f32,
    pub bob: f32,
    pub y_rot: f32,
    pub x_rot: f32,
    pub scale: f32,
}

/// The fields every model has (Java: `Model`'s own): how far through a swing the mob is (below -9990 for none) and
/// whether it is riding something.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct ModelBase {
    pub attack_time: f32,
    pub riding: bool,
}

/// A mob's model (Java: `client.model.Model`).
pub trait Model: Send {
    fn base(&self) -> &ModelBase;
    fn base_mut(&mut self) -> &mut ModelBase;

    /// Poses the model and puts its parts' quads in `out`.
    fn render(&mut self, _out: &mut ModelBuffer, _pose: &Pose) {}

    /// Poses the parts.
    fn setup_anim(&mut self, _pose: &Pose) {}

    /// Poses the parts from the mob itself, before [`Model::render`]: only the wolf's model does (sitting, angry,
    /// its head's tilt and its shaking). The Java also set the wet wolf's darker colour here; the wolf's renderer does.
    fn prepare_mob_model(&mut self, _mob: &dyn Entity, _time: f32, _r: f32, _a: f32) {}

    /// The model as a humanoid, for renderers that hold an item in its hand or pose its arms.
    fn as_humanoid_mut(&mut self) -> Option<&mut HumanoidModel> {
        None
    }
}

/// One part as a model drew it: the transform it was moved by and its quads before moving. Kept only by a
/// [`ModelBuffer::traced`] buffer, for parity tests.
#[derive(Clone, Debug, PartialEq)]
pub struct PartDraw {
    pub matrix: Mat4,
    pub vertices: Vec<Vertex>,
}

/// Where a model's parts put their quads: each part's quads moved by the transform its pivot and rotation make (the
/// top of a small matrix stack, starting from no transform for each model), ready to draw as one under the model's
/// matrix.
#[derive(Clone, Debug)]
pub struct ModelBuffer {
    stack: Vec<Mat4>,
    vertices: Vec<Vertex>,
    trace: Option<Vec<PartDraw>>,
}

impl Default for ModelBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelBuffer {
    pub fn new() -> Self {
        Self { stack: vec![Mat4::IDENTITY], vertices: Vec::with_capacity(1024), trace: None }
    }

    /// A buffer that also keeps each part's transform and quads, for comparing with the Java's.
    pub fn traced() -> Self {
        Self { trace: Some(Vec::new()), ..Self::new() }
    }

    pub(crate) fn push(&mut self) {
        let top = *self.top();
        self.stack.push(top);
    }

    pub(crate) fn pop(&mut self) {
        assert!(self.stack.len() > 1, "ModelBuffer: popped more than pushed");
        self.stack.pop();
    }

    fn top(&self) -> &Mat4 {
        self.stack.last().expect("the stack keeps its base")
    }

    fn top_mut(&mut self) -> &mut Mat4 {
        self.stack.last_mut().expect("the stack keeps its base")
    }

    pub(crate) fn translate(&mut self, x: f32, y: f32, z: f32) {
        matrix::translate(self.top_mut(), x, y, z);
    }

    pub(crate) fn rotate(&mut self, degrees: f32, x: f32, y: f32, z: f32) {
        matrix::rotate(self.top_mut(), degrees, x, y, z);
    }

    /// Adds quads moved by the current transform. Positions are transformed as the graphics card would have, and
    /// normals turned with them (a part is only ever moved and turned, never scaled, so they stay unit length).
    pub(crate) fn add(&mut self, quads: &[Vertex]) {
        let m = *self.top();
        if let Some(trace) = &mut self.trace {
            trace.push(PartDraw { matrix: m, vertices: quads.to_vec() });
        }
        if m == Mat4::IDENTITY {
            self.vertices.extend_from_slice(quads);
            return;
        }
        let a = m.to_cols_array();
        self.vertices.extend(quads.iter().map(|v| {
            let [x, y, z] = v.position;
            let n = [v.normal[0] as f32 / 127.0, v.normal[1] as f32 / 127.0, v.normal[2] as f32 / 127.0];
            let pack = |c: f32| (c * 127.0).round().clamp(-127.0, 127.0) as i8;
            Vertex {
                position: [
                    a[0] * x + a[4] * y + a[8] * z + a[12],
                    a[1] * x + a[5] * y + a[9] * z + a[13],
                    a[2] * x + a[6] * y + a[10] * z + a[14],
                ],
                normal: [
                    pack(a[0] * n[0] + a[4] * n[1] + a[8] * n[2]),
                    pack(a[1] * n[0] + a[5] * n[1] + a[9] * n[2]),
                    pack(a[2] * n[0] + a[6] * n[1] + a[10] * n[2]),
                    0,
                ],
                ..*v
            }
        }));
    }

    /// The quads put in so far.
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    /// The parts put in so far, for a traced buffer; empty otherwise.
    pub fn trace(&self) -> &[PartDraw] {
        self.trace.as_deref().unwrap_or_default()
    }

    /// Forgets what was put in.
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.stack.truncate(1);
        self.stack[0] = Mat4::IDENTITY;
        if let Some(trace) = &mut self.trace {
            trace.clear();
        }
    }

    /// Draws what was put in with the current state (texture, colour, light, model-view), then forgets it.
    pub fn draw(&mut self, rs: &mut RenderSystem) {
        rs.draw(Mode::Quads, &self.vertices, vertex_layout::HAS_UV | vertex_layout::HAS_NORMAL);
        self.clear();
    }
}
