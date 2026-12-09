//! Mob and object models: boxes on a skin, posed each frame (Java: `net.minecraft.client.model`).
//!
//! A model is a set of [`Cube`]s (parts) with a pose worked out from the mob's walk, its head's turn and its own
//! state ([`Model::setup_anim`]), exactly as the Java worked it out. [`Model::render`] puts the parts' quads and the
//! steps that move them into a [`ModelBuffer`], and [`ModelBuffer::draw`] draws each part under its own matrix, as the
//! Java did, but in one draw for parts one after another under the same matrix.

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
use std::ops::Range;

use crate::gpu::draw_list::Mode;
use crate::gpu::matrix::{self, MatrixStack};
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

/// A step in drawing a model, as the Java took it on the matrix stack round each part's `mesh.draw()`
/// (`Cube.render`).
#[derive(Clone, Debug, PartialEq)]
enum Step {
    Push,
    Pop,
    Translate(f32, f32, f32),
    Rotate(f32, f32, f32, f32),
    /// Quads of the buffer's, drawn under the matrix the steps before them made.
    Quads(Range<usize>),
}

/// Where a model's parts put their quads: each part's own quads, as its mesh held them in the Java, and the steps that
/// move it to its pivot and turn it there (the push, translate, rotate and pop round each `mesh.draw()`).
/// [`ModelBuffer::draw`] takes the same steps on the render system's matrix stack and draws each part under the matrix
/// they make, so the graphics card has the Java's matrices and normals. Parts drawn one after another under the same
/// matrix share a draw: a mob costs one draw for each part that is moved or turned.
///
/// Moving the quads here instead, for one draw a mob, turned the normals here too, and packing them back into bytes
/// tilted a turned face's normal by up to half a 127th: a few of its pixels came out a level darker or lighter than
/// the Java's (the arm in first person, turned by its sway).
#[derive(Clone, Debug)]
pub struct ModelBuffer {
    vertices: Vec<Vertex>,
    steps: Vec<Step>,
    /// The transform as the steps so far left it, from none for each model: kept only for the trace.
    stack: Vec<Mat4>,
    trace: Option<Vec<PartDraw>>,
}

impl Default for ModelBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelBuffer {
    pub fn new() -> Self {
        Self {
            vertices: Vec::with_capacity(1024),
            steps: Vec::with_capacity(64),
            stack: vec![Mat4::IDENTITY],
            trace: None,
        }
    }

    /// A buffer that also keeps each part's transform and quads, for comparing with the Java's.
    pub fn traced() -> Self {
        Self { trace: Some(Vec::new()), ..Self::new() }
    }

    pub(crate) fn push(&mut self) {
        self.steps.push(Step::Push);
        if self.trace.is_some() {
            let top = *self.top();
            self.stack.push(top);
        }
    }

    pub(crate) fn pop(&mut self) {
        self.steps.push(Step::Pop);
        if self.trace.is_some() {
            assert!(self.stack.len() > 1, "ModelBuffer: popped more than pushed");
            self.stack.pop();
        }
    }

    fn top(&self) -> &Mat4 {
        self.stack.last().expect("the stack keeps its base")
    }

    pub(crate) fn translate(&mut self, x: f32, y: f32, z: f32) {
        self.steps.push(Step::Translate(x, y, z));
        if self.trace.is_some() {
            matrix::translate(self.stack.last_mut().expect("the stack keeps its base"), x, y, z);
        }
    }

    pub(crate) fn rotate(&mut self, degrees: f32, x: f32, y: f32, z: f32) {
        self.steps.push(Step::Rotate(degrees, x, y, z));
        if self.trace.is_some() {
            matrix::rotate(self.stack.last_mut().expect("the stack keeps its base"), degrees, x, y, z);
        }
    }

    /// Adds a part's quads, to be drawn under the matrix the steps so far make.
    pub(crate) fn add(&mut self, quads: &[Vertex]) {
        if let Some(trace) = &mut self.trace {
            let matrix = *self.stack.last().expect("the stack keeps its base");
            trace.push(PartDraw { matrix, vertices: quads.to_vec() });
        }
        if quads.is_empty() {
            return;
        }
        let start = self.vertices.len();
        self.vertices.extend_from_slice(quads);
        let end = self.vertices.len();
        match self.steps.last_mut() {
            Some(Step::Quads(r)) => r.end = end,
            _ => self.steps.push(Step::Quads(start..end)),
        }
    }

    /// The parts' quads put in so far, each as its own mesh held it (not moved).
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
        self.steps.clear();
        self.stack.truncate(1);
        self.stack[0] = Mat4::IDENTITY;
        if let Some(trace) = &mut self.trace {
            trace.clear();
        }
    }

    /// Takes the steps on `stack` and hands each draw to `draw` with the matrix it is drawn under: what
    /// [`ModelBuffer::draw`] does on the render system's model-view.
    pub fn replay(&self, stack: &mut MatrixStack, mut draw: impl FnMut(&Mat4, &[Vertex])) {
        for step in &self.steps {
            match step {
                Step::Push => stack.push(),
                Step::Pop => stack.pop(),
                &Step::Translate(x, y, z) => stack.translate(x, y, z),
                &Step::Rotate(degrees, x, y, z) => stack.rotate(degrees, x, y, z),
                Step::Quads(r) => draw(stack.top(), &self.vertices[r.clone()]),
            }
        }
    }

    /// Draws what was put in with the current state (texture, colour, light), each part under the model-view the
    /// steps make of the current one, then forgets it.
    pub fn draw(&mut self, rs: &mut RenderSystem) {
        for step in &self.steps {
            match step {
                Step::Push => rs.push_matrix(),
                Step::Pop => rs.pop_matrix(),
                &Step::Translate(x, y, z) => rs.translate(x, y, z),
                &Step::Rotate(degrees, x, y, z) => rs.rotate(degrees, x, y, z),
                Step::Quads(r) => {
                    let quads = &self.vertices[r.clone()];
                    rs.draw(Mode::Quads, quads, vertex_layout::HAS_UV | vertex_layout::HAS_NORMAL);
                }
            }
        }
        self.clear();
    }
}
