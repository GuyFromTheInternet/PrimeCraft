//! A box that is one part of a model, with its pivot and rotation (Java: `client.model.Cube`, the ModelPart of later
//! versions).

use super::ModelBuffer;
use super::polygon::Polygon;
use super::vertex::Vertex;
use crate::gpu::MatrixStack;
use crate::gpu::vertex_layout::Vertex as GpuVertex;
use crate::tesselator::Tesselator;

/// Radians to degrees, in float as the Java worked it out.
const DEG: f32 = 180.0 / std::f32::consts::PI;

/// One part of a model: a box (or none), placed at a pivot `(x, y, z)` and turned about it by `z_rot`, then
/// `y_rot`, then `x_rot`, in radians.
///
/// Its quads are built the first time it is drawn, at the scale it is drawn with then, and kept, as the Java kept them
/// on the graphics card. Drawing puts them into the [`ModelBuffer`] of the model being drawn, with the steps that move
/// and turn them to the part's place, as the Java took them on the matrix stack.
#[derive(Clone, Debug)]
pub struct Cube {
    polygons: Vec<Polygon>,
    x_tex_offs: i32,
    y_tex_offs: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_rot: f32,
    pub y_rot: f32,
    pub z_rot: f32,
    compiled: Option<Vec<GpuVertex>>,
    pub mirror: bool,
    pub visible: bool,
    pub never_render: bool,
}

impl Cube {
    /// A part whose box takes its skin from the pixels at `(x_tex_offs, y_tex_offs)` on.
    pub fn new(x_tex_offs: i32, y_tex_offs: i32) -> Self {
        Self {
            polygons: Vec::new(),
            x_tex_offs,
            y_tex_offs,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            x_rot: 0.0,
            y_rot: 0.0,
            z_rot: 0.0,
            compiled: None,
            mirror: false,
            visible: true,
            never_render: false,
        }
    }

    /// Gives the part a box from `(x0, y0, z0)`, `w` by `h` by `d` pixels, grown by `g` on every side. A mirrored part
    /// swaps the box's left and right, for the other arm or leg on the same skin.
    #[allow(clippy::too_many_arguments)]
    pub fn add_box(&mut self, x0: f32, y0: f32, z0: f32, w: i32, h: i32, d: i32, g: f32) {
        let mut x1 = x0 + w as f32;
        let mut y1 = y0 + h as f32;
        let mut z1 = z0 + d as f32;
        let mut x0 = x0 - g;
        let y0 = y0 - g;
        let z0 = z0 - g;
        x1 += g;
        y1 += g;
        z1 += g;
        if self.mirror {
            std::mem::swap(&mut x0, &mut x1);
        }

        let u0 = Vertex::new(x0, y0, z0, 0.0, 0.0);
        let u1 = Vertex::new(x1, y0, z0, 0.0, 8.0);
        let u2 = Vertex::new(x1, y1, z0, 8.0, 8.0);
        let u3 = Vertex::new(x0, y1, z0, 8.0, 0.0);
        let l0 = Vertex::new(x0, y0, z1, 0.0, 0.0);
        let l1 = Vertex::new(x1, y0, z1, 0.0, 8.0);
        let l2 = Vertex::new(x1, y1, z1, 8.0, 8.0);
        let l3 = Vertex::new(x0, y1, z1, 8.0, 0.0);
        let (xt, yt) = (self.x_tex_offs, self.y_tex_offs);
        self.polygons = vec![
            Polygon::new([l1, u1, u2, l2], xt + d + w, yt + d, xt + d + w + d, yt + d + h),
            Polygon::new([u0, l0, l3, u3], xt, yt + d, xt + d, yt + d + h),
            Polygon::new([l1, l0, u0, u1], xt + d, yt, xt + d + w, yt + d),
            Polygon::new([u2, u3, l3, l2], xt + d + w, yt, xt + d + w + w, yt + d),
            Polygon::new([u1, u0, u3, u2], xt + d, yt + d, xt + d + w, yt + d + h),
            Polygon::new([l0, l1, l2, l3], xt + d + w + d, yt + d, xt + d + w + d + w, yt + d + h),
        ];
        if self.mirror {
            for p in &mut self.polygons {
                p.mirror();
            }
        }
    }

    pub fn set_pos(&mut self, x: f32, y: f32, z: f32) {
        self.x = x;
        self.y = y;
        self.z = z;
    }

    fn turned(&self) -> bool {
        self.x_rot != 0.0 || self.y_rot != 0.0 || self.z_rot != 0.0
    }

    /// Puts the part's quads in `out`, at its pivot and turned (z, then y, then x).
    pub fn render(&mut self, scale: f32, out: &mut ModelBuffer) {
        if self.never_render || !self.visible {
            return;
        }
        self.compile(scale);
        let quads = self.compiled.as_deref().unwrap_or_default();
        if self.turned() {
            out.push();
            out.translate(self.x * scale, self.y * scale, self.z * scale);
            if self.z_rot != 0.0 {
                out.rotate(self.z_rot * DEG, 0.0, 0.0, 1.0);
            }
            if self.y_rot != 0.0 {
                out.rotate(self.y_rot * DEG, 0.0, 1.0, 0.0);
            }
            if self.x_rot != 0.0 {
                out.rotate(self.x_rot * DEG, 1.0, 0.0, 0.0);
            }
            out.add(quads);
            out.pop();
        } else if self.x == 0.0 && self.y == 0.0 && self.z == 0.0 {
            out.add(quads);
        } else {
            out.push();
            out.translate(self.x * scale, self.y * scale, self.z * scale);
            out.add(quads);
            out.pop();
        }
    }

    /// As [`Cube::render`], but turned y, then x, then z: the wolf's head rolls when it tilts it.
    pub fn render_rollable(&mut self, scale: f32, out: &mut ModelBuffer) {
        if self.never_render || !self.visible {
            return;
        }
        self.compile(scale);
        let quads = self.compiled.as_deref().unwrap_or_default();
        out.push();
        out.translate(self.x * scale, self.y * scale, self.z * scale);
        if self.y_rot != 0.0 {
            out.rotate(self.y_rot * DEG, 0.0, 1.0, 0.0);
        }
        if self.x_rot != 0.0 {
            out.rotate(self.x_rot * DEG, 1.0, 0.0, 0.0);
        }
        if self.z_rot != 0.0 {
            out.rotate(self.z_rot * DEG, 0.0, 0.0, 1.0);
        }
        out.add(quads);
        out.pop();
    }

    /// Moves `m` to the part's pivot and turns it as the part is turned, to draw something held in a hand there.
    pub fn translate_to(&mut self, scale: f32, m: &mut MatrixStack) {
        if self.never_render || !self.visible {
            return;
        }
        self.compile(scale);
        if self.turned() {
            m.translate(self.x * scale, self.y * scale, self.z * scale);
            if self.z_rot != 0.0 {
                m.rotate(self.z_rot * DEG, 0.0, 0.0, 1.0);
            }
            if self.y_rot != 0.0 {
                m.rotate(self.y_rot * DEG, 0.0, 1.0, 0.0);
            }
            if self.x_rot != 0.0 {
                m.rotate(self.x_rot * DEG, 1.0, 0.0, 0.0);
            }
        } else if self.x != 0.0 || self.y != 0.0 || self.z != 0.0 {
            m.translate(self.x * scale, self.y * scale, self.z * scale);
        }
    }

    /// Builds the quads the first time, at this scale. A b1.7.3 quirk kept: they are never rebuilt, so a part drawn
    /// later at another scale keeps the first one.
    fn compile(&mut self, scale: f32) {
        if self.compiled.is_some() {
            return;
        }
        let mut t = Tesselator::with_capacity(self.polygons.len() * 4);
        t.begin();
        for p in &self.polygons {
            p.add_to(&mut t, scale);
        }
        let mut quads = Vec::new();
        t.end_into(&mut quads);
        self.compiled = Some(quads);
    }

    /// The part's quads as built, before they are moved into place; built at `scale` if they have not been.
    pub fn compiled(&mut self, scale: f32) -> &[GpuVertex] {
        self.compile(scale);
        self.compiled.as_deref().unwrap_or_default()
    }
}
