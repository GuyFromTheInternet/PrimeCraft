//! What a block looks like, for breaking it into chips (Java: `client.particle.TileSurface`).
//!
//! Every face the game draws the block with, as the world's mesh draws it but whatever stands beside it; where each
//! lies in the block's place, the texture on it and how that lies across it, the tint it is drawn in, how strongly it
//! glows, and which sixteenths of the texture on it can be seen, where the texture is not see-through.
//!
//! A block breaks into chips of what can be seen of it. A whole block breaks into 64, as it always has, and any other
//! into as many as the surface it shows is of a whole block's six square blocks: a slab into about 43, a torch into 3
//! or 4, a rose into 6 or 7, a rail into 12. The chips come from places spread evenly over that surface, from within
//! the stuff behind it, and each shows the square of the texture where it came from, in the tint of the face there. A
//! chip is a piece of what the block is made of, with no holes in it, as wide as that is where it came from, a quarter
//! of the texture each way at most ([`square`]). It takes in the solid texels there, and the gaps between them that
//! are too small for a whole chip, where the block goes deep enough behind the face to fill them; never what is open.
//! A chip of a glowing face glows where its square does: a torch's from its flame, not its stick.
//!
//! The faces come from WP14's block renderer drawing the block into a tesselator of its own, read back vertex by
//! vertex, as the Java read its tesselator's memory.

use super::{max_f, min_f};
use pc_core::mth;
use pc_render::gpu::Mode;
use pc_render::terrain::block_icons::BlockIcons;
use pc_render::terrain::block_renderer::{BlockRenderer, MeshSettings};
use pc_render::tesselator::Tesselator;
use pc_render::texture::{AtlasSprite, Icon, TextureAtlas};
use pc_world::block::{Block, blocks};
use pc_world::block_entity::BlockEntity;
use pc_world::level::{Level, LevelSource};
use pc_world::material::Material;
use std::sync::Arc;

/// How many chips a whole block breaks into: as many as it always has, one for each of its 64 quarter-block cubes.
pub const WHOLE_BLOCK_CHIPS: i32 = 64;
/// A whole block's surface, in square blocks: six faces.
const WHOLE_BLOCK_SURFACE: f32 = 6.0;
/// How much of its texture a whole chip shows each way: a quarter, 4 of its 16 sixteenths.
pub const SQUARE: i32 = 4;
/// The least alpha (of 255) a texel is drawn with in the world's cutout, a tenth: any less and it cannot be seen.
pub const SEEN_ALPHA: i32 = 26;
/// The way each of a block's six faces looks: bottom, top, north, south, west, east.
const FACE_NORMAL: [[i32; 3]; 6] = [[0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]];

/// See the module documentation.
pub struct BlockSurface {
    tile: &'static dyn Block,
    /// Which stitching of the block atlas the block was looked at in: once it is stitched again, the textures have
    /// moved (Java compared the atlas's pixel arrays).
    generation: u64,
    faces: Vec<Face>,
    /// The sixteenths of the faces' textures that can be seen, face by face, each covering a little of the block's
    /// surface: which face, which sixteenth across and down its texture, its middle in the block's place, and the
    /// surface up to and with it, by which the chips are spread over all of it.
    seen: Vec<Seen>,
    up_to: Vec<f32>,
    /// How much of the block's surface can be seen, in square blocks.
    area: f32,
    /// The middle of what can be seen of the block, in its place: where its chips fly out from.
    mid_x: f32,
    mid_y: f32,
    mid_z: f32,
}

#[derive(Clone, Copy, Debug)]
struct Seen {
    face: usize,
    s: i32,
    t: i32,
    x: f32,
    y: f32,
    z: f32,
}

/// What a chip shows and, for one the block breaks into, where it is in the block's place (`TileSurface.Piece`).
#[derive(Clone, Debug)]
pub struct Piece {
    /// Where the chip is, in the block's place, 0 to 1 each way across it.
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// The texture the chip shows, and the square of it: its corner's sixteenths across and down, and how many
    /// sixteenths it is each way, [`SQUARE`] for a whole chip; for each sixteenth of the square, row by row, the one it
    /// shows, `s | t << 4`, where some show another; none where each shows itself.
    pub sprite: Arc<AtlasSprite>,
    pub square_s: i32,
    pub square_t: i32,
    pub side: i32,
    pub texels: Option<Vec<u8>>,
    /// The tint of the face it is from, 0xRRGGBB; and the normal it is drawn with.
    pub tint: i32,
    pub lit_x: f32,
    pub lit_y: f32,
    pub lit_z: f32,
    /// What is drawn over that texture there (the grass's fringe), the same square of it, and its tint.
    pub over: Option<Arc<AtlasSprite>>,
    pub over_s: i32,
    pub over_t: i32,
    pub over_tint: i32,
    /// How strongly the chip glows, 0 to 15: as its face does, where its square shines by itself.
    pub glow: i32,
}

impl Piece {
    /// `shown(k)`: the sixteenth of the texture the k-th of the square shows, row by row, as `s | t << 4`.
    pub fn shown(&self, k: i32) -> i32 {
        match &self.texels {
            Some(t) => t[k as usize] as i32,
            None => (self.square_s + k % self.side) | ((self.square_t + k / self.side) << 4),
        }
    }
}

/// One face the block is drawn with: a flat piece of it with four corners, its opposite sides alike (`Face`).
#[derive(Clone, Debug)]
struct Face {
    /// Its first corner, in the block's place, and its sides from there to its second and its fourth.
    ox: f32,
    oy: f32,
    oz: f32,
    ax: f32,
    ay: f32,
    az: f32,
    bx: f32,
    by: f32,
    bz: f32,
    /// The way it looks, as its corners go round anticlockwise seen from in front: a unit vector.
    nx: f32,
    ny: f32,
    nz: f32,
    /// The normal it is drawn with, which the world's light on it follows; none for a plant.
    lit_x: f32,
    lit_y: f32,
    lit_z: f32,
    /// Its surface, in square blocks; and how much of it can be seen.
    area: f32,
    seen_area: f32,
    sprite: Arc<AtlasSprite>,
    /// How its texture lies across it, in sixteenths: at the first corner, and along each side.
    s0: f32,
    t0: f32,
    sa: f32,
    ta: f32,
    sb: f32,
    tb: f32,
    det: f32,
    /// The sixteenths of its texture it covers each way: from the least to short of the most.
    s_min: i32,
    s_max: i32,
    t_min: i32,
    t_max: i32,
    /// How much of the block's surface a sixteenth of its texture each way covers, in square blocks.
    cell: f32,
    /// How deep the block goes behind it, in blocks.
    depth: f32,
    tint: i32,
    glow: i32,
    /// The face drawn over it, corner for corner, with a texture of its own (the grass's tinted fringe), by index.
    over: Option<usize>,
    /// Whether it is drawn over another face, corner for corner.
    overlay: bool,
    /// Which sixteenths of its texture it covers, at `s + 16 t`.
    on: [bool; 256],
    /// Which of those can be seen on it.
    seen: [bool; 256],
    /// Which of those that can be seen are wholly solid: what a chip may show.
    solid: [bool; 256],
    /// Which of those it covers are see-through.
    clear: [bool; 256],
    /// Which of the see-through ones are open: in a see-through part a whole chip would fit in.
    open: [bool; 256],
}

impl BlockSurface {
    /// `of`: looks at a block of the given id and data standing at x, y, z, drawn as the game draws it with its
    /// textures in the atlas, beside the blocks that are round it in the world. The block need no longer be there:
    /// one broken by another player may be gone before its chips are made. `generation` is the atlas's stitching.
    #[allow(clippy::too_many_arguments)]
    pub fn of(
        level: &Level,
        atlas: &TextureAtlas,
        generation: u64,
        icons: &BlockIcons,
        settings: MeshSettings,
        t: &mut Tesselator,
        x: i32,
        y: i32,
        z: i32,
        tile: &'static dyn Block,
        data: i32,
    ) -> Self {
        let mut surface = BlockSurface {
            tile,
            generation,
            faces: Vec::new(),
            seen: Vec::with_capacity(256),
            up_to: Vec::with_capacity(256),
            area: 0.0,
            mid_x: 0.5,
            mid_y: 0.5,
            mid_z: 0.5,
        };
        let standing = Standing { level, x, y, z, id: tile.props().id, data };
        t.begin();
        // In the block's place, its corner at nought, so that far out in the world nothing is lost to rounding.
        t.offset(-x as f64, -y as f64, -z as f64);
        {
            let mut renderer = BlockRenderer::new(&standing, icons, settings, t);
            renderer.tesselate_whole(tile, x, y, z);
        }
        t.offset(0.0, 0.0, 0.0);
        if let Some(built) = t.end_built() {
            if built.mode == Mode::Quads {
                surface.read(atlas, &built.vertices);
            }
        }
        surface.look(atlas);
        surface
    }

    /// `isCurrent`: whether this is still how the block looks with the atlas as it is.
    pub fn is_current(&self, generation: u64) -> bool {
        generation == self.generation
    }

    /// `read`: takes in the faces drawn, four corners each; one drawn again over another, corner for corner, is drawn
    /// over it.
    fn read(&mut self, atlas: &TextureAtlas, vertices: &[pc_render::gpu::Vertex]) {
        let mut corners = [0.0f32; 12];
        let mut uv = [0.0f32; 8];
        let mut q = 0;
        while q + 4 <= vertices.len() {
            for v in 0..4 {
                let vertex = &vertices[q + v];
                corners[v * 3] = vertex.position[0];
                corners[v * 3 + 1] = vertex.position[1];
                corners[v * 3 + 2] = vertex.position[2];
                uv[v * 2] = vertex.uv[0];
                uv[v * 2 + 1] = vertex.uv[1];
            }
            let first = &vertices[q];
            q += 4;
            let [red, green, blue, _] = first.color;
            let light = (first.light[0] as u16 as i32) | (first.light[1] as i32) << 16;
            let u = (uv[0] + uv[2] + uv[4] + uv[6]) * 0.25;
            let v = (uv[1] + uv[3] + uv[5] + uv[7]) * 0.25;
            let Some(sprite) = atlas.sprite_at(u, v) else { continue };
            let tint = (red as i32) << 16 | (green as i32) << 8 | blue as i32;
            let Some(mut face) = Face::of(&corners, &uv, sprite, tint, light >> 8 & 0xF) else { continue };
            // The normal it is drawn with, which its light follows: none for a plant, lit from all round.
            face.lit_x = first.normal[0] as f32 / 127.0;
            face.lit_y = first.normal[1] as f32 / 127.0;
            face.lit_z = first.normal[2] as f32 / 127.0;
            let index = self.faces.len();
            for under in &mut self.faces {
                if under.over.is_none() && !under.overlay && under.same_corners(&face) {
                    under.over = Some(index);
                    face.overlay = true;
                    break;
                }
            }
            self.faces.push(face);
        }
    }

    /// `look`: finds which sixteenths of each face's texture can be seen on it, how much surface they make, and the
    /// middle of it; and of those, which are wholly solid, for the chips to show.
    fn look(&mut self, atlas: &TextureAtlas) {
        for i in 0..self.faces.len() {
            let depth = if self.faces[i].overlay { 0.0 } else { self.depth_behind(i) };
            self.faces[i].depth = depth;
        }
        let mut sum_x = 0.0f64;
        let mut sum_y = 0.0f64;
        let mut sum_z = 0.0f64;
        for i in 0..self.faces.len() {
            if self.faces[i].overlay {
                continue;
            }
            let (t_min, t_max, s_min, s_max) =
                (self.faces[i].t_min, self.faces[i].t_max, self.faces[i].s_min, self.faces[i].s_max);
            let mut covered = 0;
            for t in t_min..t_max {
                for s in s_min..s_max {
                    if self.faces[i].covers(s, t) {
                        covered += 1;
                    }
                }
            }
            if covered == 0 {
                continue;
            }
            self.faces[i].cell = self.faces[i].area / covered as f32;
            for t in t_min..t_max {
                for s in s_min..s_max {
                    let f = &self.faces[i];
                    if !f.covers(s, t) {
                        continue;
                    }
                    let k = (s + 16 * t) as usize;
                    let a = f.along_a(s as f32 + 0.5, t as f32 + 0.5);
                    let b = f.along_b(s as f32 + 0.5, t as f32 + 0.5);
                    let mut seen =
                        atlas.alpha_at(&f.sprite, (s as f32 + 0.5) as f64, (t as f32 + 0.5) as f64) >= SEEN_ALPHA;
                    if !seen {
                        if let Some(o) = f.over {
                            let over = &self.faces[o];
                            seen = atlas.alpha_at(&over.sprite, over.s(a, b) as f64, over.t(a, b) as f64) >= SEEN_ALPHA;
                        }
                    }
                    self.faces[i].on[k] = true;
                    if !seen {
                        self.faces[i].clear[k] = true;
                        continue;
                    }
                    let f = &self.faces[i];
                    let (px, py, pz) = (f.x(a, b), f.y(a, b), f.z(a, b));
                    if self.hidden(atlas, i, px, py, pz) {
                        continue;
                    }
                    let solid = self.solid(atlas, i, s, t, a, b);
                    let f = &mut self.faces[i];
                    f.seen[k] = true;
                    f.solid[k] = solid;
                    f.seen_area += f.cell;
                    let cell = f.cell;
                    self.seen.push(Seen { face: i, s, t, x: px, y: py, z: pz });
                    self.area += cell;
                    self.up_to.push(self.area);
                    sum_x += (px * cell) as f64;
                    sum_y += (py * cell) as f64;
                    sum_z += (pz * cell) as f64;
                }
            }
            self.faces[i].find_open();
        }
        if self.area > 0.0 {
            self.mid_x = (sum_x / self.area as f64) as f32;
            self.mid_y = (sum_y / self.area as f64) as f32;
            self.mid_z = (sum_z / self.area as f64) as f32;
        }
    }

    /// `solid`: whether the sixteenth s, t of a face's texture is wholly solid: every texel of it opaque enough to be
    /// drawn; or every texel of what is drawn over it there (a, b along the face).
    fn solid(&self, atlas: &TextureAtlas, i: usize, s: i32, t: i32, a: f32, b: f32) -> bool {
        let f = &self.faces[i];
        if atlas.least_alpha_in(&f.sprite, s as f64, t as f64, (s + 1) as f64, (t + 1) as f64) >= SEEN_ALPHA {
            return true;
        }
        let Some(o) = f.over else { return false };
        let over = &self.faces[o];
        let os = (over.s(a, b) as f64).floor() as i32;
        let ot = (over.t(a, b) as f64).floor() as i32;
        atlas.least_alpha_in(&over.sprite, os as f64, ot as f64, (os + 1) as f64, (ot + 1) as f64) >= SEEN_ALPHA
    }

    /// `hidden`: whether a point on a face is hidden inside the block, where another face lies against it back to
    /// back and cannot be seen there either; not where the other is the same face drawn the other way round.
    fn hidden(&self, atlas: &TextureAtlas, fi: usize, px: f32, py: f32, pz: f32) -> bool {
        let f = &self.faces[fi];
        for (gi, g) in self.faces.iter().enumerate() {
            if gi == fi || g.overlay || f.nx * g.nx + f.ny * g.ny + f.nz * g.nz > -0.99 {
                continue;
            }
            if ((px - g.ox) * g.nx + (py - g.oy) * g.ny + (pz - g.oz) * g.nz).abs() > 0.001 || g.same_square(f) {
                continue;
            }
            if let Some([a, b]) = g.along(px, py, pz) {
                if atlas.alpha_at(&g.sprite, g.s(a, b) as f64, g.t(a, b) as f64) >= SEEN_ALPHA {
                    return true;
                }
            }
        }
        false
    }

    /// `chipsFor`: how many chips the block breaks into, as many as the surface it shows is of a whole block's.
    pub fn chips_for(&self) -> f32 {
        min_f(WHOLE_BLOCK_CHIPS as f32 * self.area / WHOLE_BLOCK_SURFACE, WHOLE_BLOCK_CHIPS as f32)
    }

    /// `chips`: as many chips as [`BlockSurface::chips_for`], a whole number: the fraction is the chance of one more.
    pub fn chips(&self, random: &mut pc_core::JavaRandom) -> i32 {
        let n = self.chips_for();
        let whole = n as i32;
        whole + if random.next_float() < n - whole as f32 { 1 } else { 0 }
    }

    /// The middle of what can be seen of the block, in its place (0 to 1 each way across it).
    pub fn mid_x(&self) -> f32 {
        self.mid_x
    }

    pub fn mid_y(&self) -> f32 {
        self.mid_y
    }

    pub fn mid_z(&self) -> f32 {
        self.mid_z
    }

    /// How much of the block's surface can be seen, in square blocks.
    pub fn area(&self) -> f32 {
        self.area
    }

    /// The block looked at.
    pub fn tile(&self) -> &'static dyn Block {
        self.tile
    }

    /// `piece`: the chip i of n the block breaks into, of half the width given: from a place on what can be seen of
    /// it, the places spread evenly over all of it, set into the stuff behind it as far as halfway to where that comes
    /// out again, and within the block's place, clear of the blocks beside it. None if nothing can be seen.
    pub fn piece(
        &self,
        atlas: &TextureAtlas,
        i: i32,
        n: i32,
        half_width: f32,
        random: &mut pc_core::JavaRandom,
    ) -> Option<Piece> {
        if self.seen.is_empty() {
            return None;
        }
        let at = (i as f32 + random.next_float()) / n as f32 * self.area;
        let k = binary_search(&self.up_to, at);
        let k = if k < 0 { -k - 1 } else { k };
        let k = (k as usize).min(self.seen.len() - 1);
        let seen = self.seen[k];
        let f = &self.faces[seen.face];
        let at_s = seen.s as f32 + random.next_float();
        let at_t = seen.t as f32 + random.next_float();
        let a = clamp(f.along_a(at_s, at_t), 0.0, 1.0);
        let b = clamp(f.along_b(at_s, at_t), 0.0, 1.0);
        let px = f.x(a, b);
        let py = f.y(a, b);
        let pz = f.z(a, b);
        let into = random.next_float() * 0.5 * self.depth_behind_point(seen.face, px, py, pz);
        let mut piece = self.piece_of(atlas, seen.face, seen.s, seen.t, a, b, random);
        let f = &self.faces[seen.face];
        piece.x = clamp(px - f.nx * into, half_width, 1.0 - half_width);
        piece.y = clamp(py - f.ny * into, half_width, 1.0 - half_width);
        piece.z = clamp(pz - f.nz * into, half_width, 1.0 - half_width);
        Some(piece)
    }

    /// `struck`: a chip knocked off the block where it is struck, at x, y, z in its place on its face that looks the
    /// way given: it shows the square of texture of the place nearest there that can be seen on a face of the block
    /// that looks that way, or on any face if none does. None if nothing of the block can be seen.
    pub fn struck(
        &self,
        atlas: &TextureAtlas,
        face: i32,
        x: f32,
        y: f32,
        z: f32,
        random: &mut pc_core::JavaRandom,
    ) -> Option<Piece> {
        let n = FACE_NORMAL[face as usize];
        let mut nearest: i32 = -1;
        let mut pass = 0;
        while pass < 2 && nearest < 0 {
            let mut best = f32::MAX;
            for (k, seen) in self.seen.iter().enumerate() {
                let f = &self.faces[seen.face];
                if pass == 0 && f.nx * n[0] as f32 + f.ny * n[1] as f32 + f.nz * (n[2] as f32) < 0.5 {
                    continue;
                }
                let dx = seen.x - x;
                let dy = seen.y - y;
                let dz = seen.z - z;
                let d = dx * dx + dy * dy + dz * dz;
                if d < best {
                    best = d;
                    nearest = k as i32;
                }
            }
            pass += 1;
        }
        if nearest < 0 {
            return None;
        }
        let seen = self.seen[nearest as usize];
        let f = &self.faces[seen.face];
        let (s, t) = (seen.s, seen.t);
        let a = f.along_a(s as f32 + 0.5, t as f32 + 0.5);
        let b = f.along_b(s as f32 + 0.5, t as f32 + 0.5);
        Some(self.piece_of(atlas, seen.face, s, t, a, b, random))
    }

    /// `pieceOf`: what a chip from the sixteenth s, t of a face's texture shows, from the point a, b along the face:
    /// the square of the texture round it that is solid, and the same of what is drawn over it; in the face's tint and
    /// lit as the face is; glowing as the face does, where the square shines by itself.
    #[allow(clippy::too_many_arguments)]
    fn piece_of(
        &self,
        atlas: &TextureAtlas,
        fi: usize,
        s: i32,
        t: i32,
        a: f32,
        b: f32,
        random: &mut pc_core::JavaRandom,
    ) -> Piece {
        let f = &self.faces[fi];
        let sq = square(f, s, t, random);
        let square_s = sq & 0xFF;
        let square_t = sq >> 8 & 0xFF;
        let side = sq >> 16;
        let mut piece = Piece {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            sprite: f.sprite.clone(),
            square_s,
            square_t,
            side,
            texels: texels(f, square_s, square_t, side),
            tint: f.tint,
            lit_x: f.lit_x,
            lit_y: f.lit_y,
            lit_z: f.lit_z,
            over: None,
            over_s: 0,
            over_t: 0,
            over_tint: 0,
            glow: 0,
        };
        if let Some(o) = f.over {
            let over = &self.faces[o];
            piece.over = Some(over.sprite.clone());
            piece.over_s = (over.s(a, b) as f64).floor() as i32 + piece.square_s - s;
            piece.over_t = (over.t(a, b) as f64).floor() as i32 + piece.square_t - t;
            piece.over_tint = over.tint;
        }
        // Glowing where its square shines by itself, texel by texel as the face does (its emission map): a torch's
        // flame, not its stick.
        let mut shines = false;
        if f.glow > 0 {
            for k in 0..piece.side * piece.side {
                let from = piece.shown(k);
                let i = from & 15;
                let j = from >> 4;
                if f.seen[(i + 16 * j) as usize]
                    && atlas.emission_at(&f.sprite, (i as f32 + 0.5) as f64, (j as f32 + 0.5) as f64) > 0
                {
                    shines = true;
                }
            }
        }
        piece.glow = if shines { f.glow } else { 0 };
        piece
    }

    /// `depthBehind(face)`: how deep the block goes behind a face, in blocks: to the nearest of its faces behind this
    /// one that looks the other way and lies across it; none for a sheet drawn from both sides.
    fn depth_behind(&self, fi: usize) -> f32 {
        let f = &self.faces[fi];
        let length_a = mth::sqrt(f.ax * f.ax + f.ay * f.ay + f.az * f.az);
        let length_b = mth::sqrt(f.bx * f.bx + f.by * f.by + f.bz * f.bz);
        if length_a <= 0.0 || length_b <= 0.0 {
            return 0.0;
        }
        let mut depth = -1.0f32;
        for (gi, g) in self.faces.iter().enumerate() {
            if gi == fi || g.overlay || f.nx * g.nx + f.ny * g.ny + f.nz * g.nz > -0.99 {
                continue;
            }
            // How far behind this face the other lies, and where it lies across it, along its sides.
            let behind = -((g.ox - f.ox) * f.nx + (g.oy - f.oy) * f.ny + (g.oz - f.oz) * f.nz);
            if behind < -0.001 {
                continue;
            }
            let mut min_a = f32::MAX;
            let mut max_a = -f32::MAX;
            let mut min_b = f32::MAX;
            let mut max_b = -f32::MAX;
            for corner in 0..4 {
                let (cx, cy, cz) = g.corner(corner);
                let x = cx - f.ox;
                let y = cy - f.oy;
                let z = cz - f.oz;
                let along = (x * f.ax + y * f.ay + z * f.az) / length_a;
                let up = (x * f.bx + y * f.by + z * f.bz) / length_b;
                min_a = min_f(min_a, along);
                max_a = max_f(max_a, along);
                min_b = min_f(min_b, up);
                max_b = max_f(max_b, up);
            }
            if min_f(max_a, length_a) - max_f(min_a, 0.0) > 0.001
                && min_f(max_b, length_b) - max_f(min_b, 0.0) > 0.001
                && (depth < 0.0 || behind < depth)
            {
                depth = max_f(behind, 0.0);
            }
        }
        max_f(depth, 0.0)
    }

    /// `depthBehind(from, px, py, pz)`: how far the stuff of the block goes back from a point on a face, the way the
    /// face looks into it: to the nearest face it comes out of again that can be seen there; none if none is found.
    fn depth_behind_point(&self, from: usize, px: f32, py: f32, pz: f32) -> f32 {
        let fr = &self.faces[from];
        let dx = -fr.nx;
        let dy = -fr.ny;
        let dz = -fr.nz;
        let mut best = f32::MAX;
        for (fi, f) in self.faces.iter().enumerate() {
            if fi == from || f.overlay {
                continue;
            }
            let facing = dx * f.nx + dy * f.ny + dz * f.nz;
            if facing < 0.1 {
                continue;
            }
            let d = ((f.ox - px) * f.nx + (f.oy - py) * f.ny + (f.oz - pz) * f.nz) / facing;
            if d < -0.001 || d >= best {
                continue;
            }
            let Some([a, b]) = f.along(px + dx * d, py + dy * d, pz + dz * d) else { continue };
            if d < 0.002 {
                // Drawn back to back with it: a thin sheet, a plant's leaf, no thicker than its face.
                return 0.0;
            }
            if !f.seen_at(a, b) {
                continue;
            }
            best = d;
        }
        if best == f32::MAX { 0.0 } else { best }
    }

    /// For the test harness: the surface the block shows, how many chips it breaks into and where they fly out from;
    /// and each face, the texture on it, how much of it can be seen, which way it looks, its tint and glow.
    pub fn describe(&self) -> Vec<String> {
        let name = match &self.tile.props().description_id {
            Some(n) => n.clone(),
            None => format!("#{}", self.tile.props().id),
        };
        let mut lines = vec![format!(
            "{} shows {:.3} square blocks on {} faces: {:.2} chips, flying out from {:.3} {:.3} {:.3}",
            name,
            self.area,
            self.faces.len(),
            self.chips_for(),
            self.mid_x,
            self.mid_y,
            self.mid_z
        )];
        for f in &self.faces {
            let clear = f.clear.iter().filter(|c| **c).count();
            let open = f.open.iter().filter(|c| **c).count();
            lines.push(format!(
                "  {}{} {:.3} of {:.3} seen, looking {:.2} {:.2} {:.2}, {:.3} deep, sixteenths {}-{} across {}-{} down, \
                 {} see-through ({} open), tint #{:06x}{}{}",
                if f.overlay { "over: " } else { "" },
                f.sprite.get_name(),
                f.seen_area,
                f.area,
                f.nx,
                f.ny,
                f.nz,
                f.depth,
                f.s_min,
                f.s_max,
                f.t_min,
                f.t_max,
                clear,
                open,
                f.tint,
                if f.glow > 0 { format!(", glow {}", f.glow) } else { String::new() },
                match f.over {
                    Some(o) => format!(", under {}", self.faces[o].sprite.get_name()),
                    None => String::new(),
                }
            ));
        }
        lines
    }
}

/// `Arrays.binarySearch(float[], 0, n, key)`, as Java searches: the index of a value equal to the key (by its bits
/// where they compare equal), or `-(insertion point) - 1`.
fn binary_search(a: &[f32], key: f32) -> i32 {
    let mut low: i32 = 0;
    let mut high: i32 = a.len() as i32 - 1;
    while low <= high {
        let mid = ((low + high) as u32 >> 1) as i32;
        let mid_val = a[mid as usize];
        if mid_val < key {
            low = mid + 1;
        } else if mid_val > key {
            high = mid - 1;
        } else {
            let mid_bits = float_to_int_bits(mid_val);
            let key_bits = float_to_int_bits(key);
            if mid_bits == key_bits {
                return mid;
            } else if mid_bits < key_bits {
                low = mid + 1;
            } else {
                high = mid - 1;
            }
        }
    }
    -(low + 1)
}

/// `Float.floatToIntBits`: the bits, every NaN as the one NaN.
fn float_to_int_bits(v: f32) -> i32 {
    if v.is_nan() { 0x7fc0_0000 } else { v.to_bits() as i32 }
}

fn clamp(v: f32, min: f32, max: f32) -> f32 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// `square`: the square of a face's texture that a chip from the sixteenth s, t of it shows, as its corner's
/// sixteenths across, plus 256 times down, plus 65536 times its side: the widest that holds that sixteenth and
/// nothing but the stuff of the block, a quarter of the texture each way at most. Of squares as wide, the one with the
/// most solid sixteenths in it, and of those the one most nearly centred on that sixteenth.
fn square(f: &Face, s: i32, t: i32, random: &mut pc_core::JavaRandom) -> i32 {
    // How wide a chip may reach across the gaps: as deep as the block goes behind the face, in sixteenths of its texture.
    let sixteenth = mth::sqrt(f.cell);
    let deep = if sixteenth > 0.0 { SQUARE.min((f.depth / sixteenth + 0.01) as i32) } else { 0 };
    let mut side = SQUARE;
    while side >= 1 {
        let mut best = -1;
        let mut best_solid = -1;
        let mut best_off = f32::MAX;
        let mut ws = 0.max(s - side + 1);
        while ws <= s.min(16 - side) {
            let mut wt = 0.max(t - side + 1);
            while wt <= t.min(16 - side) {
                let solid = f.fits(ws, wt, side, side <= deep);
                if solid >= 0 {
                    // Off its middle, and a hair at random between squares as far off, so that none is favoured.
                    let off = (ws as f32 + (side - 1) as f32 * 0.5 - s as f32).abs()
                        + (wt as f32 + (side - 1) as f32 * 0.5 - t as f32).abs()
                        + random.next_float() * 0.01;
                    if solid > best_solid || solid == best_solid && off < best_off {
                        best_solid = solid;
                        best_off = off;
                        best = ws | wt << 8;
                    }
                }
                wt += 1;
            }
            ws += 1;
        }
        if best >= 0 {
            return best | side << 16;
        }
        side -= 1;
    }
    // That sixteenth is not wholly solid itself, with nothing behind it to fill it: the nearest one on the face that
    // is; that one, if none is.
    let nearest = nearest_solid(f, s, t);
    (if nearest < 0 { s | t << 8 } else { (nearest & 15) | (nearest >> 4) << 8 }) | 1 << 16
}

/// `texels`: what a chip shows in its square, texel by texel: each sixteenth of the square that is solid on the face
/// shows itself, and one that is not shows the solid one of the face nearest it instead; none if each shows itself,
/// or if the face has nothing solid to take from.
fn texels(f: &Face, ws: i32, wt: i32, side: i32) -> Option<Vec<u8>> {
    let mut texels: Option<Vec<u8>> = None;
    for j in 0..side {
        for i in 0..side {
            let s = ws + i;
            let t = wt + j;
            if f.solid[(s + 16 * t) as usize] {
                continue;
            }
            let from = nearest_solid(f, s, t);
            if from < 0 {
                return None;
            }
            let texels = texels.get_or_insert_with(|| {
                (0..side * side).map(|k| ((ws + k % side) | ((wt + k / side) << 4)) as u8).collect()
            });
            texels[(i + side * j) as usize] = from as u8;
        }
    }
    texels
}

/// `nearestSolid`: the solid sixteenth of a face nearest the sixteenth s, t of its texture, as `s | t << 4`; -1 if
/// none is.
fn nearest_solid(f: &Face, s: i32, t: i32) -> i32 {
    let mut nearest = -1;
    let mut best = i32::MAX;
    for j in 0..16 {
        for i in 0..16 {
            let d = (i - s) * (i - s) + (j - t) * (j - t);
            if f.solid[(i + 16 * j) as usize] && d < best {
                best = d;
                nearest = i | j << 4;
            }
        }
    }
    nearest
}

impl Face {
    /// `Face.of`: a face with these corners, in order round it, and texture coordinates at them, in the sprite; none
    /// if it has no surface, or its texture none.
    fn of(c: &[f32; 12], uv: &[f32; 8], sprite: Arc<AtlasSprite>, tint: i32, glow: i32) -> Option<Face> {
        let (ox, oy, oz) = (c[0], c[1], c[2]);
        let (ax, ay, az) = (c[3] - c[0], c[4] - c[1], c[5] - c[2]);
        let (bx, by, bz) = (c[9] - c[0], c[10] - c[1], c[11] - c[2]);
        let cx = ay * bz - az * by;
        let cy = az * bx - ax * bz;
        let cz = ax * by - ay * bx;
        let length = ((cx * cx + cy * cy + cz * cz) as f64).sqrt() as f32;
        if length < 1.0E-6 {
            return None;
        }
        let u_span = sprite.get_u1() - sprite.get_u0();
        let v_span = sprite.get_v1() - sprite.get_v0();
        let mut s = [0.0f32; 4];
        let mut t = [0.0f32; 4];
        for i in 0..4 {
            s[i] = (uv[i * 2] - sprite.get_u0()) / u_span * 16.0;
            t[i] = (uv[i * 2 + 1] - sprite.get_v0()) / v_span * 16.0;
        }
        let sa = s[1] - s[0];
        let ta = t[1] - t[0];
        let sb = s[3] - s[0];
        let tb = t[3] - t[0];
        let det = sa * tb - ta * sb;
        if det.abs() < 1.0E-3 {
            // Its texture drawn along a line, or at a point: nothing of it to see.
            return None;
        }
        let lo = |v: &[f32; 4]| min_f(min_f(v[0], v[1]), min_f(v[2], v[3]));
        let hi = |v: &[f32; 4]| max_f(max_f(v[0], v[1]), max_f(v[2], v[3]));
        let bound = |v: f64| clamp(v as f32, 0.0, 16.0) as i32;
        Some(Face {
            ox,
            oy,
            oz,
            ax,
            ay,
            az,
            bx,
            by,
            bz,
            nx: cx / length,
            ny: cy / length,
            nz: cz / length,
            lit_x: 0.0,
            lit_y: 0.0,
            lit_z: 0.0,
            area: length,
            seen_area: 0.0,
            sprite,
            s0: s[0],
            t0: t[0],
            sa,
            ta,
            sb,
            tb,
            det,
            s_min: bound(((lo(&s) + 0.01) as f64).floor()),
            s_max: bound(((hi(&s) - 0.01) as f64).ceil()),
            t_min: bound(((lo(&t) + 0.01) as f64).floor()),
            t_max: bound(((hi(&t) - 0.01) as f64).ceil()),
            cell: 0.0,
            depth: 0.0,
            tint,
            glow,
            over: None,
            overlay: false,
            on: [false; 256],
            seen: [false; 256],
            solid: [false; 256],
            clear: [false; 256],
            open: [false; 256],
        })
    }

    /// `sameCorners`: whether another face has the same corners, in the same order.
    fn same_corners(&self, o: &Face) -> bool {
        near(self.ox, o.ox)
            && near(self.oy, o.oy)
            && near(self.oz, o.oz)
            && near(self.ax, o.ax)
            && near(self.ay, o.ay)
            && near(self.az, o.az)
            && near(self.bx, o.bx)
            && near(self.by, o.by)
            && near(self.bz, o.bz)
    }

    /// The i-th corner, 0 to 3, round it.
    fn corner(&self, i: i32) -> (f32, f32, f32) {
        let first = i == 1 || i == 2;
        let second = i >= 2;
        let (ax, ay, az) = if first { (self.ax, self.ay, self.az) } else { (0.0, 0.0, 0.0) };
        let (bx, by, bz) = if second { (self.bx, self.by, self.bz) } else { (0.0, 0.0, 0.0) };
        // In Java's order: the corner, then its first side, then its second.
        (self.ox + ax + bx, self.oy + ay + by, self.oz + az + bz)
    }

    /// `sameSquare`: whether another face has the same four corners, in whatever order.
    fn same_square(&self, o: &Face) -> bool {
        for i in 0..4 {
            let (x, y, z) = o.corner(i);
            let mut found = false;
            let mut j = 0;
            while j < 4 && !found {
                let (cx, cy, cz) = self.corner(j);
                found = near(x, cx) && near(y, cy) && near(z, cz);
                j += 1;
            }
            if !found {
                return false;
            }
        }
        true
    }

    /// `covers`: whether the middle of the sixteenth s, t of its texture lies on it.
    fn covers(&self, s: i32, t: i32) -> bool {
        let a = self.along_a(s as f32 + 0.5, t as f32 + 0.5);
        let b = self.along_b(s as f32 + 0.5, t as f32 + 0.5);
        (-0.001..=1.001).contains(&a) && (-0.001..=1.001).contains(&b)
    }

    /// `along`: how far along its sides, a and b, a point in its plane lies; none if that is off it.
    fn along(&self, px: f32, py: f32, pz: f32) -> Option<[f32; 2]> {
        let hx = px - self.ox;
        let hy = py - self.oy;
        let hz = pz - self.oz;
        let aa = self.ax * self.ax + self.ay * self.ay + self.az * self.az;
        let bb = self.bx * self.bx + self.by * self.by + self.bz * self.bz;
        let ab = self.ax * self.bx + self.ay * self.by + self.az * self.bz;
        let ha = hx * self.ax + hy * self.ay + hz * self.az;
        let hb = hx * self.bx + hy * self.by + hz * self.bz;
        let det = aa * bb - ab * ab;
        if det < 1.0E-9 {
            return None;
        }
        let a = (ha * bb - hb * ab) / det;
        let b = (hb * aa - ha * ab) / det;
        if a < -0.001 || a > 1.001 || b < -0.001 || b > 1.001 { None } else { Some([a, b]) }
    }

    /// `s` and `t`: the sixteenths of its texture across and down at the point a, b along its sides.
    fn s(&self, a: f32, b: f32) -> f32 {
        self.s0 + self.sa * a + self.sb * b
    }

    fn t(&self, a: f32, b: f32) -> f32 {
        self.t0 + self.ta * a + self.tb * b
    }

    /// `alongA` and `alongB`: how far along its sides the sixteenths s, t of its texture lie.
    fn along_a(&self, s: f32, t: f32) -> f32 {
        ((s - self.s0) * self.tb - (t - self.t0) * self.sb) / self.det
    }

    fn along_b(&self, s: f32, t: f32) -> f32 {
        (self.sa * (t - self.t0) - self.ta * (s - self.s0)) / self.det
    }

    /// `x`, `y`, `z`: the point a, b along its sides, in the block's place.
    fn x(&self, a: f32, b: f32) -> f32 {
        self.ox + self.ax * a + self.bx * b
    }

    fn y(&self, a: f32, b: f32) -> f32 {
        self.oy + self.ay * a + self.by * b
    }

    fn z(&self, a: f32, b: f32) -> f32 {
        self.oz + self.az * a + self.bz * b
    }

    /// `findOpen`: which of the sixteenths of its texture that are see-through are open: in a see-through part, its
    /// sixteenths side by side or corner to corner, that holds a square a whole chip would fit in.
    fn find_open(&mut self) {
        // The corners of the squares of see-through sixteenths a whole chip would fit in.
        let mut wide = [false; 256];
        let mut any = false;
        for t in 0..=16 - SQUARE {
            for s in 0..=16 - SQUARE {
                let mut all = true;
                let mut j = t;
                while j < t + SQUARE && all {
                    let mut i = s;
                    while i < s + SQUARE && all {
                        all = self.clear[(i + 16 * j) as usize];
                        i += 1;
                    }
                    j += 1;
                }
                wide[(s + 16 * t) as usize] = all;
                any |= all;
            }
        }
        if !any {
            return;
        }
        // Each see-through part, its sixteenths side by side or corner to corner, as light gets through it: open, all
        // of it, if it holds one of those squares.
        let mut done = [false; 256];
        let mut part = [0usize; 256];
        let mut next = [0usize; 256];
        for k in 0..256 {
            if !self.clear[k] || done[k] {
                continue;
            }
            let mut size = 0;
            let mut waiting = 0;
            let mut holds = false;
            next[waiting] = k;
            waiting += 1;
            done[k] = true;
            while waiting > 0 {
                waiting -= 1;
                let c = next[waiting];
                part[size] = c;
                size += 1;
                holds |= wide[c];
                for dt in -1..=1i32 {
                    for ds in -1..=1i32 {
                        let ns = (c as i32 & 15) + ds;
                        let nt = (c as i32 >> 4) + dt;
                        let n = ns + 16 * nt;
                        if (0..16).contains(&ns) && (0..16).contains(&nt) && self.clear[n as usize] && !done[n as usize]
                        {
                            done[n as usize] = true;
                            next[waiting] = n as usize;
                            waiting += 1;
                        }
                    }
                }
            }
            if holds {
                for &p in &part[..size] {
                    self.open[p] = true;
                }
            }
        }
    }

    /// `fits`: how many sixteenths of the square side each way from s, t are solid, if a chip may show that square:
    /// if every sixteenth of it is solid or, where gaps may be filled, lies on it and is not open; -1 if not.
    fn fits(&self, s: i32, t: i32, side: i32, gaps: bool) -> i32 {
        let mut solid = 0;
        for j in t..t + side {
            for i in s..s + side {
                let k = (i + 16 * j) as usize;
                if self.solid[k] {
                    solid += 1;
                } else if !gaps || !self.on[k] || self.open[k] {
                    return -1;
                }
            }
        }
        solid
    }

    /// `seenAt`: whether it can be seen at the point a, b along its sides.
    fn seen_at(&self, a: f32, b: f32) -> bool {
        let s = (self.s(a, b) as f64).floor() as i32;
        let t = (self.t(a, b) as f64).floor() as i32;
        (0..16).contains(&s) && (0..16).contains(&t) && self.seen[(s + 16 * t) as usize]
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0E-4
}

/// `Standing`: the world as it is, but with the block that breaks still standing in its place, where it may be gone
/// already: as the game draws it, beside the blocks that are round it.
struct Standing<'a> {
    level: &'a Level,
    x: i32,
    y: i32,
    z: i32,
    id: i32,
    data: i32,
}

impl Standing<'_> {
    fn at(&self, x: i32, y: i32, z: i32) -> bool {
        x == self.x && y == self.y && z == self.z
    }
}

impl LevelSource for Standing<'_> {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> i32 {
        if self.at(x, y, z) { self.id } else { self.level.get_tile(x, y, z) }
    }

    fn get_tile_entity(&self, x: i32, y: i32, z: i32) -> Option<&dyn BlockEntity> {
        LevelSource::get_tile_entity(self.level, x, y, z)
    }

    fn get_brightness_min(&self, x: i32, y: i32, z: i32, min: i32) -> f32 {
        self.level.get_brightness_min(x, y, z, min)
    }

    fn get_brightness(&self, x: i32, y: i32, z: i32) -> f32 {
        LevelSource::get_brightness(self.level, x, y, z)
    }

    fn get_light_color(&self, x: i32, y: i32, z: i32, min_block: i32) -> i32 {
        LevelSource::get_light_color(self.level, x, y, z, min_block)
    }

    fn get_data(&self, x: i32, y: i32, z: i32) -> i32 {
        if self.at(x, y, z) { self.data } else { self.level.get_data(x, y, z) }
    }

    fn get_material(&self, x: i32, y: i32, z: i32) -> &'static Material {
        if self.at(x, y, z) { blocks().block(self.id).material() } else { self.level.get_material(x, y, z) }
    }

    fn is_solid_render_tile(&self, x: i32, y: i32, z: i32) -> bool {
        if self.at(x, y, z) {
            blocks().block(self.id).is_solid_render()
        } else {
            self.level.is_solid_render_tile(x, y, z)
        }
    }

    fn is_solid_tile(&self, x: i32, y: i32, z: i32) -> bool {
        if self.at(x, y, z) {
            let tile = blocks().block(self.id);
            tile.material().is_solid_blocking() && tile.is_cube_shaped()
        } else {
            self.level.is_solid_tile(x, y, z)
        }
    }

    fn get_grass_color(&self, x: i32, z: i32) -> i32 {
        self.level.get_grass_color(x, z)
    }

    fn get_foliage_color(&self, x: i32, z: i32) -> i32 {
        self.level.get_foliage_color(x, z)
    }
}
