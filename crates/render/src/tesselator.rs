//! Builds geometry a vertex at a time, then draws it or keeps it in a mesh (Java: `net.minecraft.client.renderer.Tesselator`).
//!
//! Vertices are written in PrimeCraft's packed layout ([`crate::gpu::vertex_layout`]); a texture coordinate, colour,
//! normal or light holds for the vertices after it until another is given, and one never given at all during a
//! `begin` leaves that attribute to the draw's current state in the [`RenderSystem`]. The packing is the Java's, byte
//! for byte: positions are `(float)(x + xo)`, colours are clamped bytes red first, normals are `(int)(n * 127) & 0xFF`,
//! and the light is the int split into its two shorts.
//!
//! The Java had one shared tesselator, `Tesselator.instance`, for the game thread. Here there is no global: whoever
//! draws owns a tesselator (the renderer keeps one to hand out), and mesh builders on other threads have their own and
//! only ever [`Tesselator::end_built`]. Overloads of `color` are named by what they take.

use crate::gpu::draw_list::Mode;
use crate::gpu::mesh::Mesh;
use crate::gpu::pipelines::RenderSystem;
use crate::gpu::state::FULL_BRIGHT;
use crate::gpu::vertex_layout::{self, Vertex};

/// Geometry built by [`Tesselator::end_built`]: vertices, how they are drawn and which of the optional attributes they
/// carry (the `HAS_` bits).
#[derive(Clone, Debug)]
pub struct Built {
    pub vertices: Vec<Vertex>,
    pub mode: Mode,
    pub attributes: u32,
}

#[derive(Clone, Debug)]
pub struct Tesselator {
    vertices: Vec<Vertex>,
    u: f32,
    v: f32,
    col: [u8; 4],
    has_color: bool,
    has_texture: bool,
    has_normal: bool,
    /// Whether vertices carry their own light: see [`Tesselator::tex2`].
    has_tex2: bool,
    tex2: i32,
    no_color: bool,
    mode: Mode,
    xo: f64,
    yo: f64,
    zo: f64,
    normal: [i8; 4],
    tesselating: bool,
}

impl Default for Tesselator {
    fn default() -> Self {
        Self::new()
    }
}

impl Tesselator {
    /// A tesselator with room for 16384 vertices to begin with, as the Java's own were; it grows as it needs to, so a
    /// whole section of the world fits in one mesh.
    pub fn new() -> Self {
        Self::with_capacity(16384)
    }

    /// One with room for so many vertices to begin with (the Java's shared one had 65536).
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            vertices: Vec::with_capacity(capacity),
            u: 0.0,
            v: 0.0,
            col: [255; 4],
            has_color: false,
            has_texture: false,
            has_normal: false,
            has_tex2: false,
            tex2: FULL_BRIGHT,
            no_color: false,
            mode: Mode::Quads,
            xo: 0.0,
            yo: 0.0,
            zo: 0.0,
            normal: [0; 4],
            tesselating: false,
        }
    }

    /// Ends building without drawing, and hands over what was built; `None` if nothing was. Touches no GPU state, so
    /// any thread may call it on a tesselator of its own.
    pub fn end_built(&mut self) -> Option<Built> {
        self.finish();
        let built = (!self.vertices.is_empty()).then(|| Built {
            vertices: self.vertices.clone(),
            mode: self.mode,
            attributes: self.attributes(),
        });
        self.vertices.clear();
        built
    }

    /// Ends building without drawing, and hands what was built over in `out` (emptied first; left empty if nothing
    /// was), taking `out`'s memory to build in next: a builder that hands the vectors back never allocates.
    pub fn end_into(&mut self, out: &mut Vec<Vertex>) {
        self.finish();
        out.clear();
        std::mem::swap(out, &mut self.vertices);
    }

    /// How many vertices have been built since `begin`.
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// The vertices built since `begin`.
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    /// Throws away whatever was begun, after building failed part of the way, so that the next `begin` starts clean;
    /// does nothing if nothing was begun.
    pub fn abandon(&mut self) {
        self.tesselating = false;
        self.vertices.clear();
        self.offset(0.0, 0.0, 0.0);
    }

    /// Draws what was built with the current state, and starts afresh.
    pub fn end(&mut self, rs: &mut RenderSystem) {
        self.finish();
        if !self.vertices.is_empty() {
            rs.draw(self.mode, &self.vertices, self.attributes());
        }
        self.vertices.clear();
    }

    /// Puts what was built into a mesh in place of what it held (nothing, if nothing was built), and starts afresh.
    /// Returns the bytes sent to the graphics card.
    pub fn end_mesh(&mut self, mesh: &mut Mesh, device: &wgpu::Device) -> u64 {
        self.finish();
        let sent = mesh.upload(device, self.mode, &self.vertices, self.attributes());
        self.vertices.clear();
        sent
    }

    fn finish(&mut self) {
        assert!(self.tesselating, "Not tesselating!");
        self.tesselating = false;
    }

    fn attributes(&self) -> u32 {
        let mut attributes = 0;
        if self.has_texture {
            attributes |= vertex_layout::HAS_UV;
        }
        if self.has_color {
            attributes |= vertex_layout::HAS_COLOR;
        }
        if self.has_normal {
            attributes |= vertex_layout::HAS_NORMAL;
        }
        if self.has_tex2 {
            attributes |= vertex_layout::HAS_LIGHT;
        }
        attributes
    }

    /// Starts building quads.
    pub fn begin(&mut self) {
        self.begin_mode(Mode::Quads);
    }

    /// Starts building in a drawing mode: quads, triangles, lines and strips and fans of them.
    pub fn begin_mode(&mut self, mode: Mode) {
        assert!(!self.tesselating, "Already tesselating!");
        self.tesselating = true;
        self.vertices.clear();
        self.mode = mode;
        self.has_normal = false;
        self.has_color = false;
        self.has_texture = false;
        self.has_tex2 = false;
        self.no_color = false;
        self.col = [255; 4];
        self.u = 0.0;
        self.v = 0.0;
        self.normal = [0; 4];
        self.tex2 = FULL_BRIGHT;
    }

    /// The light the next vertices are drawn with, a `LightColor` plus 256 times a glow of 0 to 15. Without it they
    /// take the light set for the whole draw (`RenderSystem::set_light`).
    pub fn tex2(&mut self, light: i32) {
        self.has_tex2 = true;
        self.tex2 = light;
    }

    pub fn tex(&mut self, u: f64, v: f64) {
        self.has_texture = true;
        self.u = u as f32;
        self.v = v as f32;
    }

    /// `color(float, float, float)`.
    pub fn color_f(&mut self, r: f32, g: f32, b: f32) {
        self.color_i((r * 255.0) as i32, (g * 255.0) as i32, (b * 255.0) as i32);
    }

    /// `color(float, float, float, float)`.
    pub fn color_fa(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.color_ia((r * 255.0) as i32, (g * 255.0) as i32, (b * 255.0) as i32, (a * 255.0) as i32);
    }

    /// `color(int, int, int)`.
    pub fn color_i(&mut self, r: i32, g: i32, b: i32) {
        self.color_ia(r, g, b, 255);
    }

    /// `color(int, int, int, int)`: each clamped to 0 to 255.
    pub fn color_ia(&mut self, r: i32, g: i32, b: i32, a: i32) {
        if !self.no_color {
            self.has_color = true;
            self.col = [r, g, b, a].map(|c| c.clamp(0, 255) as u8);
        }
    }

    pub fn vertex_uv(&mut self, x: f64, y: f64, z: f64, u: f64, v: f64) {
        self.tex(u, v);
        self.vertex(x, y, z);
    }

    pub fn vertex(&mut self, x: f64, y: f64, z: f64) {
        self.vertices.push(Vertex {
            position: [(x + self.xo) as f32, (y + self.yo) as f32, (z + self.zo) as f32],
            uv: [self.u, self.v],
            color: self.col,
            normal: self.normal,
            light: [self.tex2 as i16, (self.tex2 >> 16) as i16],
        });
    }

    /// `color(int c)`: 0xRRGGBB.
    pub fn color_rgb(&mut self, c: i32) {
        self.color_i(c >> 16 & 0xFF, c >> 8 & 0xFF, c & 0xFF);
    }

    /// `color(int c, int alpha)`.
    pub fn color_rgb_a(&mut self, c: i32, alpha: i32) {
        self.color_ia(c >> 16 & 0xFF, c >> 8 & 0xFF, c & 0xFF, alpha);
    }

    /// Ignores colours given until the next `begin`: the draw's current colour holds.
    pub fn no_color(&mut self) {
        self.no_color = true;
    }

    /// The normal of the next vertices, a unit vector; zero means lit from all round.
    pub fn normal(&mut self, x: f32, y: f32, z: f32) {
        self.has_normal = true;
        self.normal = [(x * 127.0) as i32 as i8, (y * 127.0) as i32 as i8, (z * 127.0) as i32 as i8, 0];
    }

    pub fn offset(&mut self, xo: f64, yo: f64, zo: f64) {
        self.xo = xo;
        self.yo = yo;
        self.zo = zo;
    }

    pub fn add_offset(&mut self, x: f32, y: f32, z: f32) {
        self.xo += x as f64;
        self.yo += y as f64;
        self.zo += z as f64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes of a vertex as the Java wrote them on a little-endian machine.
    fn java_bytes(x: f32, y: f32, z: f32, u: f32, v: f32, col: i32, normal: i32, tex2: i32) -> Vec<u8> {
        let mut out = Vec::new();
        for f in [x, y, z, u, v] {
            out.extend_from_slice(&f.to_le_bytes());
        }
        for i in [col, normal, tex2] {
            out.extend_from_slice(&i.to_le_bytes());
        }
        out
    }

    #[test]
    fn vertices_are_packed_as_the_java_packed_them() {
        let mut t = Tesselator::new();
        t.begin();
        t.offset(0.25, -1.0, 1.0e9);
        t.color_ia(300, 128, -4, 77);
        t.normal(0.0, -1.0, 0.70710677);
        t.tex2(15 << 20 | 9 << 4 | 7 << 8 | 0xA << 12);
        t.vertex_uv(1.5, 2.0, 3.0, 0.0625, 0.125);
        let built = t.end_built().unwrap();
        assert_eq!(built.mode, Mode::Quads);
        assert_eq!(
            built.attributes,
            vertex_layout::HAS_UV | vertex_layout::HAS_COLOR | vertex_layout::HAS_NORMAL | vertex_layout::HAS_LIGHT
        );
        let col = 77 << 24 | 128 << 8 | 255;
        let normal = (0x81 << 8) | (89 << 16);
        let tex2 = 15 << 20 | 9 << 4 | 7 << 8 | 0xA << 12;
        let expected = java_bytes(1.75, 1.0, (3.0f64 + 1.0e9) as f32, 0.0625, 0.125, col, normal, tex2);
        assert_eq!(bytemuck::cast_slice::<Vertex, u8>(&built.vertices), expected.as_slice());
    }

    #[test]
    fn unset_attributes_are_left_to_the_draw() {
        let mut t = Tesselator::new();
        t.begin_mode(Mode::Lines);
        t.no_color();
        t.color_rgb(0x123456);
        t.vertex(0.0, 0.0, 0.0);
        let built = t.end_built().unwrap();
        assert_eq!(built.attributes, 0);
        assert_eq!(built.vertices[0].color, [255; 4]);
        assert_eq!(built.vertices[0].light, [(FULL_BRIGHT & 0xFFFF) as i16, (FULL_BRIGHT >> 16) as i16]);
    }

    #[test]
    #[should_panic(expected = "Already tesselating!")]
    fn begin_twice_is_a_bug() {
        let mut t = Tesselator::new();
        t.begin();
        t.begin();
    }
}
