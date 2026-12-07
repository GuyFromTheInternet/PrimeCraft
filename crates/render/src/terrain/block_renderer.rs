//! `client.renderer.TileRenderer`: how each block is drawn, as quads in a [`Tesselator`]. Ported statement by
//! statement, so the positions, texture coordinates, colours, normals and lights come out as Java's, float for float.
//!
//! Java kept a block's shape in fields of the block (`xx0` to `zz1`), which `updateShape` and this renderer's own
//! `setShape` calls changed. Blocks here return their shapes, so the renderer keeps the shape it is drawing with in
//! [`BlockRenderer::shape`], set where Java set the block's.
//!
//! Java read three settings from statics: `TileRenderer.fancyGraphics`, `Minecraft.useAmbientOcclusion()` (smooth
//! lighting) and `GameRenderer.anaglyph3d`. They come in [`MeshSettings`]. Fancy graphics also changed the leaves
//! (`LeafTile.setFancy`): the renderer asks the leaves for their fancy forms itself, and the world it reads from
//! answers whether leaves hide their neighbours' faces (see `section_snapshot`).
//!
//! Java's face methods have b1.7.3's names, which are the wrong way up: `renderFaceUp` draws the bottom face (face 0)
//! and `renderFaceDown` the top (face 1). The names are kept.

use pc_core::direction::{DIRECTION_FACING, DIRECTION_OPPOSITE};
use pc_core::{Aabb, Vec3, mth};
use pc_world::block::bed::BedBlock;
use pc_world::block::diode::TORCH_OFFSETS;
use pc_world::block::fire::FireBlock;
use pc_world::block::grass::GrassBlock;
use pc_world::block::leaf::LeafBlock;
use pc_world::block::piston_arm::PistonArmBlock;
use pc_world::block::piston_base::PistonBaseBlock;
use pc_world::block::red_stone_dust::{self, RedStoneDustBlock};
use pc_world::block::scaffold::{self, ScaffoldBlock};
use pc_world::block::{self as tile, Block, Icon, blocks, liquid};
use pc_world::ids::block as ids;
use pc_world::level::LevelSource;
use pc_world::light::light_color;
use pc_world::material::Material;

use super::block_icons::{BlockIcons, Tex};
use crate::tesselator::Tesselator;

/// The settings that change how blocks look, which Java read from statics as it drew.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct MeshSettings {
    /// `TileRenderer.fancyGraphics`: grass sides take the biome's colour along their top, and leaves are cut out.
    pub fancy: bool,
    /// `Minecraft.useAmbientOcclusion()`: each corner of a face is lit by the places around it.
    pub smooth: bool,
    /// `GameRenderer.anaglyph3d`: colours mixed for red and cyan glasses.
    pub anaglyph: bool,
}

impl Default for MeshSettings {
    /// The game's defaults: fancy graphics and smooth lighting on, anaglyph off.
    fn default() -> Self {
        Self { fancy: true, smooth: true, anaglyph: false }
    }
}

/// `LightVolume.fallingLightAt`, for [`BlockRenderer::render_falling`]: the light at a place with the falling blocks of
/// this frame counted as blocks where they are. WP16 supplies it.
pub trait FallingCover {
    fn falling_light_at(&self, x: i32, y: i32, z: i32, light: i32) -> i32;
}

/// What [`BlockRenderer::render_tile`] leaves its caller to do around drawing what it built: Java's `RenderSystem`
/// calls, which set the colour and moved the drawing half a block.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TileDraw {
    /// `RenderSystem.color(r, g, b, 1)` before drawing, when `use_color` is set.
    pub color: Option<[f32; 3]>,
    /// Whether to draw moved by -0.5 on each axis (`RenderSystem.translate`), and move back after.
    pub translate: bool,
    /// Whether the tesselator was begun and holds the block: the caller ends it.
    pub begun: bool,
}

/// The way each face of a block looks: bottom, top, north, south, west, east.
pub const FACE_NORMAL: [[i32; 3]; 6] = [[0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]];
/// The two directions across each face, U and V, which its corners lie along.
const FACE_U: [[i32; 3]; 6] = [[1, 0, 0], [1, 0, 0], [1, 0, 0], [1, 0, 0], [0, 0, 1], [0, 0, 1]];
const FACE_V: [[i32; 3]; 6] = [[0, 0, 1], [0, 0, 1], [0, 1, 0], [0, 1, 0], [0, 1, 0], [0, 1, 0]];
/// For each face, the corners the face methods colour as `light1` to `light4`, as the signs of U and V.
const FACE_CORNERS: [[i32; 8]; 6] = [
    [-1, 1, -1, -1, 1, -1, 1, 1],
    [1, 1, 1, -1, -1, -1, -1, 1],
    [-1, 1, 1, 1, 1, -1, -1, -1],
    [-1, 1, -1, -1, 1, -1, 1, 1],
    [1, 1, -1, 1, -1, -1, 1, -1],
    [1, -1, -1, -1, -1, 1, 1, 1],
];
/// The flowing liquid texture covers this many blocks in each direction.
const LIQUID_FLOW_SPAN: f32 = 2.0;
/// `15.99F` widened, the far edge of a texture most draws use.
const F15_99: f64 = 15.99f32 as f64;
/// The block render shape of a scaffold tube.
const SCAFFOLD: i32 = scaffold::RENDER_SHAPE;

/// The full cube, `setShape(0, 0, 0, 1, 1, 1)`.
const FULL: Aabb = tile::FULL_CUBE;

/// `TileRenderer`: see the module docs. One draws from one world into one tesselator; a section's mesher makes one for
/// each section it builds.
pub struct BlockRenderer<'a> {
    level: &'a dyn LevelSource,
    icons: &'a BlockIcons,
    /// What this draws into.
    pub t: &'a mut Tesselator,
    settings: MeshSettings,
    /// A texture every face is drawn with instead of its own: the cracks of a block being broken.
    fixed_texture: Option<Tex>,
    no_culling: bool,
    /// `useColor`: whether [`BlockRenderer::render_tile`] asks for the item's colour.
    pub use_color: bool,
    /// While `render_tile` draws a block that gives off light, in the world: the light it is drawn in; otherwise -1.
    item_light: i32,
    north_rotation: i32,
    south_rotation: i32,
    east_rotation: i32,
    west_rotation: i32,
    down_rotation: i32,
    up_rotation: i32,
    /// Whether the face methods draw each corner in its own light, `light1` to `light4`: see `light_corners`.
    apply_ao: bool,
    light1: i32,
    light2: i32,
    light3: i32,
    light4: i32,
    /// For `render_falling`: the falling blocks where they are, which take light from the places round them.
    cover: Option<&'a dyn FallingCover>,
    edge_light: [i32; 4],
    edge_hidden: [i32; 4],
    edge_open: [bool; 4],
    /// For `render_falling`: the sums of the parts of the light of each corner of each face, four parts a corner.
    falling_light: [f32; 6 * 4 * 4],
    /// The shape being drawn: Java's `tt.xx0` to `tt.zz1`.
    pub shape: Aabb,
    /// `PistonArmTile.headIcon`: the front of every piston arm drawn while it is set. The moving-piston renderer
    /// (WP17) sets it to the piston's own top while it draws a retracting piston's arm, as Java set it on the block.
    pub arm_head: Option<Icon>,
}

impl<'a> BlockRenderer<'a> {
    pub fn new(
        level: &'a dyn LevelSource,
        icons: &'a BlockIcons,
        settings: MeshSettings,
        t: &'a mut Tesselator,
    ) -> Self {
        Self {
            level,
            icons,
            t,
            settings,
            fixed_texture: None,
            no_culling: false,
            use_color: true,
            item_light: -1,
            north_rotation: 0,
            south_rotation: 0,
            east_rotation: 0,
            west_rotation: 0,
            down_rotation: 0,
            up_rotation: 0,
            apply_ao: false,
            light1: 0,
            light2: 0,
            light3: 0,
            light4: 0,
            cover: None,
            edge_light: [0; 4],
            edge_hidden: [0; 4],
            edge_open: [false; 4],
            falling_light: [0.0; 6 * 4 * 4],
            shape: FULL,
            arm_head: None,
        }
    }

    pub fn settings(&self) -> MeshSettings {
        self.settings
    }

    // ---- What Java asked the block, with fancy leaves ----------------------------------------------------------

    fn leaf(&self, tt: &dyn Block) -> Option<&'static LeafBlock> {
        if self.settings.fancy && tt.id() == ids::LEAVES {
            blocks().block(ids::LEAVES).downcast_ref::<LeafBlock>()
        } else {
            None
        }
    }

    /// [`BlockRenderer::arm_head`], for the face of a piston arm it covers: the one the arm faces.
    fn arm_head(&self, tt: &dyn Block, face: i32, data: i32) -> Option<Icon> {
        self.arm_head.filter(|_| tt.id() == ids::PISTON_ARM && face == data & 7)
    }

    /// `tt.getTexture(level, x, y, z, face)`.
    fn texture_at(&self, tt: &dyn Block, x: i32, y: i32, z: i32, face: i32) -> Icon {
        if let Some(head) = self.arm_head(tt, face, self.level.get_data(x, y, z)) {
            return head;
        }
        match self.leaf(tt) {
            Some(leaf) => leaf.get_texture_fancy(self.level.get_data(x, y, z)),
            None => tt.get_texture_at(self.level, x, y, z, face),
        }
    }

    /// `tt.getTexture(face, data)`.
    fn texture_data(&self, tt: &dyn Block, face: i32, data: i32) -> Icon {
        if let Some(head) = self.arm_head(tt, face, data) {
            return head;
        }
        match self.leaf(tt) {
            Some(leaf) => leaf.get_texture_fancy(data),
            None => tt.get_texture_data(face, data),
        }
    }

    /// `tt.shouldRenderFace(level, x, y, z, face)` with the shape being drawn.
    fn should_render_face(&self, tt: &dyn Block, x: i32, y: i32, z: i32, face: i32) -> bool {
        match self.leaf(tt) {
            Some(leaf) => leaf.should_render_face_fancy(self.level, x, y, z, face, &self.shape),
            None => tt.should_render_face(self.level, x, y, z, face, &self.shape),
        }
    }

    /// `tt.isSolidRender()`.
    pub fn is_solid_render(&self, tt: &dyn Block) -> bool {
        match self.leaf(tt) {
            Some(leaf) => leaf.is_solid_render_fancy(),
            None => tt.is_solid_render(),
        }
    }

    #[inline]
    fn tex(&self, icon: Icon) -> Tex {
        self.icons.resolve(icon)
    }

    /// The colour `col` (0xRRGGBB) as floats, mixed for anaglyph glasses when they are on.
    fn rgb(&self, col: i32) -> (f32, f32, f32) {
        let mut r = (col >> 16 & 0xFF) as f32 / 255.0;
        let mut g = (col >> 8 & 0xFF) as f32 / 255.0;
        let mut b = (col & 0xFF) as f32 / 255.0;
        if self.settings.anaglyph {
            let rr = (r * 30.0 + g * 59.0 + b * 11.0) / 100.0;
            let gg = (r * 30.0 + g * 70.0) / 100.0;
            let bb = (r * 30.0 + b * 70.0) / 100.0;
            r = rr;
            g = gg;
            b = bb;
        }
        (r, g, b)
    }

    // ---- Entry points --------------------------------------------------------------------------------------------

    /// `tesselateInWorld(tile, x, y, z, fixedTexture)`: draws a block with one texture on every face (its cracks).
    pub fn tesselate_in_world_fixed(&mut self, tile: &dyn Block, x: i32, y: i32, z: i32, fixed: Icon) {
        self.fixed_texture = Some(self.tex(fixed));
        self.tesselate_in_world(tile, x, y, z);
        self.fixed_texture = None;
    }

    /// `tesselateInWorldNoCulling`: every face, whatever stands beside it.
    pub fn tesselate_in_world_no_culling(&mut self, tile: &dyn Block, x: i32, y: i32, z: i32) {
        self.no_culling = true;
        self.tesselate_in_world(tile, x, y, z);
        self.no_culling = false;
    }

    /// `tesselateWhole`: draws a block whole, every face of it: as [`BlockRenderer::tesselate_in_world`] draws it, or,
    /// for one the world's mesh does not draw (a sign), as the box of its shape with its own textures. For what the
    /// block is made of to the eye, where it breaks into chips.
    pub fn tesselate_whole(&mut self, tile: &dyn Block, x: i32, y: i32, z: i32) {
        let before = self.t.vertex_count();
        self.no_culling = true;
        self.tesselate_in_world(tile, x, y, z);
        if self.t.vertex_count() == before {
            self.shape = tile.get_shape(self.level, x, y, z);
            self.tesselate_block_in_world(tile, x, y, z);
        }
        self.no_culling = false;
    }

    /// `tesselateInWorld`: adds a block to the mesh being built, lit by the light around it. Faces carry the way they
    /// look, for the sun to light them by; what has no faces of its own (a plant, a torch, fire) is lit from all round.
    /// Whether it drew anything.
    pub fn tesselate_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let shape = tt.get_render_shape();
        self.shape = tt.get_shape(self.level, x, y, z);
        self.t.normal(0.0, 0.0, 0.0);
        match shape {
            0 => self.tesselate_block_in_world(tt, x, y, z),
            4 => self.tesselate_water_in_world(tt, x, y, z),
            13 => self.tesselate_cactus_in_world(tt, x, y, z),
            1 => self.tesselate_cross_in_world(tt, x, y, z),
            6 => self.tesselate_row_in_world(tt, x, y, z),
            2 => self.tesselate_torch_in_world(tt, x, y, z),
            3 => self.tesselate_fire_in_world(tt, x, y, z),
            5 => self.tesselate_dust_in_world(tt, x, y, z),
            8 => self.tesselate_ladder_in_world(tt, x, y, z),
            7 => self.tesselate_door_in_world(tt, x, y, z),
            9 => self.tesselate_rail_in_world(tt, x, y, z),
            10 => self.tesselate_stairs_in_world(tt, x, y, z),
            11 => self.tesselate_fence_in_world(tt, x, y, z),
            12 => self.tesselate_lever_in_world(tt, x, y, z),
            14 => self.tesselate_bed_in_world(tt, x, y, z),
            15 => self.tesselate_diode_in_world(tt, x, y, z),
            16 => self.tesselate_piston_base_in_world(tt, x, y, z, false),
            17 => self.tesselate_piston_arm_in_world(tt, x, y, z, true),
            SCAFFOLD => self.tesselate_scaffold_in_world(tt, x, y, z),
            _ => false,
        }
    }

    /// `canRender`: whether [`BlockRenderer::render_tile`] draws a block of this render shape as a box.
    pub fn can_render(render_shape: i32) -> bool {
        matches!(render_shape, 0 | 13 | 10 | 11 | 16)
    }

    // ---- Lighting --------------------------------------------------------------------------------------------------

    /// `useLight`: draws the next vertices in a light, a `LightColor`.
    #[inline]
    fn use_light(&mut self, light: i32) {
        self.t.tex2(light);
    }

    /// `faceNormal`: the normal of the next vertices, the way a face of a block looks.
    fn face_normal(&mut self, face: i32) {
        if (0..6).contains(&face) {
            let n = FACE_NORMAL[face as usize];
            self.t.normal(n[0] as f32, n[1] as f32, n[2] as f32);
        } else {
            self.t.normal(0.0, 0.0, 0.0);
        }
    }

    /// `quadNormal`: the normal of the next vertices, that of a flat quad whose first three corners, anticlockwise,
    /// are a, b, c.
    #[allow(clippy::too_many_arguments)]
    fn quad_normal(&mut self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64, cx: f64, cy: f64, cz: f64) {
        let ux = bx - ax;
        let uy = by - ay;
        let uz = bz - az;
        let vx = cx - ax;
        let vy = cy - ay;
        let vz = cz - az;
        let nx = uy * vz - uz * vy;
        let ny = uz * vx - ux * vz;
        let nz = ux * vy - uy * vx;
        let length = (nx * nx + ny * ny + nz * nz).sqrt();
        if length > 1.0E-9 {
            self.t.normal((nx / length) as f32, (ny / length) as f32, (nz / length) as f32);
        }
    }

    /// `onEdge`: whether a face of the shape being drawn lies on the edge of its place, so it looks into the next one.
    fn on_edge(&self, face: i32) -> bool {
        let s = &self.shape;
        match face {
            0 => s.y0 <= 0.0,
            1 => s.y1 >= 1.0,
            2 => s.z0 <= 0.0,
            3 => s.z1 >= 1.0,
            4 => s.x0 <= 0.0,
            _ => s.x1 >= 1.0,
        }
    }

    /// `hides`: whether a block hides the corners beside it from the light all round: 1 if it fills its place and
    /// gives off no light.
    #[inline]
    fn hides(tile: i32) -> i32 {
        let reg = blocks();
        let t = tile as usize & 255;
        if reg.solid[t] && reg.light_emission[t] == 0 { 1 } else { 0 }
    }

    /// `lightAt`: the light a block is drawn with where it faces the place at x, y, z; for a falling block, with the
    /// falling blocks as blocks where they are.
    fn light_at(&self, tt: &dyn Block, x: i32, y: i32, z: i32) -> i32 {
        let light = tt.get_light_color(self.level, x, y, z);
        match self.cover {
            None => light,
            Some(cover) => cover.falling_light_at(x, y, z, light),
        }
    }

    /// `lightCorners`: works out the light of the four corners of a face, for the face methods to draw. Each corner
    /// takes the light of the space in front of the face and of the three places around the corner, sky and block light
    /// each on their own, and counts how many of those four are filled by a block that hides the corner from the light
    /// all round; the shader darkens it for them (ambient occlusion).
    fn light_corners(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32, face: i32) {
        let f = face as usize;
        let n = FACE_NORMAL[f];
        let u = FACE_U[f];
        let v = FACE_V[f];
        let edge = self.on_edge(face);
        let fx = if edge { x + n[0] } else { x };
        let fy = if edge { y + n[1] } else { y };
        let fz = if edge { z + n[2] } else { z };
        let center = self.light_at(tt, fx, fy, fz);
        let center_hidden = Self::hides(self.level.get_tile(fx, fy, fz));
        let glow = tt.get_glow(self.level, x, y, z, face);

        // The four places beside the front one: along -U, +U, -V and +V.
        for e in 0..4 {
            let d = if e < 2 { u } else { v };
            let sign = if (e & 1) == 0 { -1 } else { 1 };
            let ex = fx + d[0] * sign;
            let ey = fy + d[1] * sign;
            let ez = fz + d[2] * sign;
            let tile = self.level.get_tile(ex, ey, ez);
            self.edge_light[e] = self.light_at(tt, ex, ey, ez);
            self.edge_hidden[e] = Self::hides(tile);
            self.edge_open[e] = blocks().translucent[tile as usize & 255];
        }

        for corner in 0..4 {
            let su = FACE_CORNERS[f][corner * 2];
            let sv = FACE_CORNERS[f][corner * 2 + 1];
            let eu = if su < 0 { 0 } else { 1 };
            let ev = if sv < 0 { 2 } else { 3 };
            let (corner_light, corner_hidden);
            if !self.edge_open[eu] && !self.edge_open[ev] {
                // Walled off on both sides: the corner block cannot be seen, so the U side stands in for it.
                corner_light = self.edge_light[eu];
                corner_hidden = self.edge_hidden[eu];
            } else {
                let cx = fx + u[0] * su + v[0] * sv;
                let cy = fy + u[1] * su + v[1] * sv;
                let cz = fz + u[2] * su + v[2] * sv;
                corner_light = self.light_at(tt, cx, cy, cz);
                corner_hidden = Self::hides(self.level.get_tile(cx, cy, cz));
            }

            let mut light = light_color::blend(self.edge_light[eu], self.edge_light[ev], corner_light, center);
            let hidden = self.edge_hidden[eu] + self.edge_hidden[ev] + corner_hidden + center_hidden;
            light = light_color::glowing(light_color::occluded(light, hidden), glow);
            if edge {
                light = light_color::placed(light, front_of(face, su, sv, true));
            }
            match corner {
                0 => self.light1 = light,
                1 => self.light2 = light,
                2 => self.light3 = light,
                _ => self.light4 = light,
            }
        }
    }

    /// `lightFlat`: lights a face flat, all its corners alike; on the edge of its place, each corner tells the shaders
    /// which way the place in front of the face lies from it, as `light_corners` does.
    fn light_flat(&mut self, light: i32, face: i32, edge: bool) {
        let c = FACE_CORNERS[face as usize];
        let at =
            |i: usize| if edge { light_color::placed(light, front_of(face, c[i], c[i + 1], false)) } else { light };
        self.light1 = at(0);
        self.light2 = at(2);
        self.light3 = at(4);
        self.light4 = at(6);
    }
}

/// `frontOf`: which way the place in front of a face lies from its corner su, sv (the signs along the face's U and V),
/// as `LightColor.placed` keeps it, for a corner lit smoothly or flat.
fn front_of(face: i32, su: i32, sv: i32, smooth: bool) -> i32 {
    let f = face as usize;
    let n = FACE_NORMAL[f];
    let u = FACE_U[f];
    let v = FACE_V[f];
    // The face's two axes: x and z for one that looks up or down, x and y for one that looks along z, y and z for one
    // that looks along x.
    let first = if n[0] != 0 { 1 } else { 0 };
    let second = if n[2] != 0 { 1 } else { 2 };
    // The place's middle is half a block from the corner against su along U and against sv along V.
    let along1 = -(su * u[first] + sv * v[first]);
    let along2 = -(su * u[second] + sv * v[second]);
    let place = (if along1 > 0 { 2 } else { 0 }) | (if along2 > 0 { 4 } else { 0 });
    if smooth { place | 1 | (if u[second] != 0 { 8 } else { 0 }) } else { place | 8 }
}

/// `Tile.fire.canBurn(level, x, y, z)`: whether fire catches on the block there.
fn can_burn(level: &dyn LevelSource, x: i32, y: i32, z: i32) -> bool {
    match blocks().block(ids::FIRE).downcast_ref::<FireBlock>() {
        Some(fire) => fire.flame_odds(level.get_tile(x, y, z)) > 0,
        None => false,
    }
}

impl BlockRenderer<'_> {
    // ---- Plain blocks and their faces --------------------------------------------------------------------------

    /// `tesselateBlockInWorld(tt, x, y, z)`: the block's faces in its own colour.
    pub fn tesselate_block_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let (r, g, b) = self.rgb(tt.get_color_at(self.level, x, y, z));
        self.tesselate_block_in_world_rgb(tt, x, y, z, r, g, b)
    }

    /// `tesselateBlockInWorld(tt, x, y, z, r, g, b)`: draws the faces of the shape that can be seen, coloured r, g, b.
    /// Each face is lit by the space it looks into (the next place for a face on the edge of the block, its own for
    /// one inside it, such as the top of a slab) and glows as much as it shines by itself. With smooth lighting each
    /// corner of a face takes the light of the places around it instead, and how many of them are filled by blocks
    /// that hide it (ambient occlusion).
    #[allow(clippy::too_many_arguments)]
    pub fn tesselate_block_in_world_rgb(
        &mut self,
        tt: &dyn Block,
        x: i32,
        y: i32,
        z: i32,
        r: f32,
        g: f32,
        b: f32,
    ) -> bool {
        let smooth = self.settings.smooth;
        // Each corner in its own light, even lit flat: the light tells the shaders where the corner's places are.
        self.apply_ao = true;
        let mut changed = false;
        let grass = tt.as_any().downcast_ref::<GrassBlock>();
        let center_light = if smooth { 0 } else { tt.get_light_color(self.level, x, y, z) };

        for face in 0..6 {
            let n = FACE_NORMAL[face as usize];
            let nx = x + n[0];
            let ny = y + n[1];
            let nz = z + n[2];
            if self.no_culling || self.should_render_face(tt, nx, ny, nz, face) {
                if smooth {
                    self.light_corners(tt, x, y, z, face);
                } else {
                    let edge = self.on_edge(face);
                    let light = light_color::glowing(
                        if edge { tt.get_light_color(self.level, nx, ny, nz) } else { center_light },
                        tt.get_glow(self.level, x, y, z, face),
                    );
                    self.light_flat(light, face, edge);
                }

                // As in b1.7.3, grass and a block drawn with a texture of its own (a crack) take their colour on top
                // only.
                let tint = face == 1 || grass.is_none() && self.fixed_texture.is_none();
                self.t.color_f(if tint { r } else { 1.0 }, if tint { g } else { 1.0 }, if tint { b } else { 1.0 });
                let icon = self.texture_at(tt, x, y, z, face);
                self.render_face(face, x as f64, y as f64, z as f64, self.tex(icon));
                if let Some(grass) = grass
                    && face >= 2
                    && self.settings.fancy
                    && self.fixed_texture.is_none()
                    && icon == grass.get_side_icon()
                {
                    self.t.color_f(r, g, b);
                    let overlay = self.tex(grass.get_side_overlay_icon());
                    self.render_face(face, x as f64, y as f64, z as f64, overlay);
                }
                changed = true;
            }
        }

        self.apply_ao = false;
        changed
    }

    /// `renderFace`: one face of the shape, by number.
    fn render_face(&mut self, face: i32, x: f64, y: f64, z: f64, tex: Tex) {
        match face {
            0 => self.render_face_up(x, y, z, tex),
            1 => self.render_face_down(x, y, z, tex),
            2 => self.render_north(x, y, z, tex),
            3 => self.render_south(x, y, z, tex),
            4 => self.render_west(x, y, z, tex),
            _ => self.render_east(x, y, z, tex),
        }
    }

    /// Four corners, each in its own light when `apply_ao` is set.
    #[inline]
    fn corners(&mut self, v: [[f64; 5]; 4]) {
        let lights = [self.light1, self.light2, self.light3, self.light4];
        for (i, c) in v.iter().enumerate() {
            if self.apply_ao {
                self.t.tex2(lights[i]);
            }
            self.t.vertex_uv(c[0], c[1], c[2], c[3], c[4]);
        }
    }

    /// `renderFaceUp`: the bottom face (face 0).
    pub fn render_face_up(&mut self, x: f64, y: f64, z: f64, tex: Tex) {
        self.t.normal(0.0, -1.0, 0.0);
        let tex = self.fixed_texture.unwrap_or(tex);
        let s = self.shape;
        let mut u0 = tex.get_u(s.x0 * 16.0) as f64;
        let mut u1 = tex.get_u(s.x1 * 16.0 - 0.01) as f64;
        let mut v0 = tex.get_v(s.z0 * 16.0) as f64;
        let mut v1 = tex.get_v(s.z1 * 16.0 - 0.01) as f64;
        if s.x0 < 0.0 || s.x1 > 1.0 {
            u0 = tex.get_u(0.0) as f64;
            u1 = tex.get_u(F15_99) as f64;
        }
        if s.z0 < 0.0 || s.z1 > 1.0 {
            v0 = tex.get_v(0.0) as f64;
            v1 = tex.get_v(F15_99) as f64;
        }
        let mut u = u1;
        let mut u2 = u0;
        let mut v = v0;
        let mut v2 = v1;
        if self.up_rotation == 2 {
            u0 = tex.get_u(s.z0 * 16.0) as f64;
            v0 = tex.get_v(16.0 - s.x1 * 16.0) as f64;
            u1 = tex.get_u(s.z1 * 16.0) as f64;
            v1 = tex.get_v(16.0 - s.x0 * 16.0) as f64;
            v = v0;
            v2 = v1;
            u = u0;
            u2 = u1;
            v0 = v1;
            v1 = v;
        } else if self.up_rotation == 1 {
            u0 = tex.get_u(16.0 - s.z1 * 16.0) as f64;
            v0 = tex.get_v(s.x0 * 16.0) as f64;
            u1 = tex.get_u(16.0 - s.z0 * 16.0) as f64;
            v1 = tex.get_v(s.x1 * 16.0) as f64;
            u = u1;
            u2 = u0;
            u0 = u;
            u1 = u2;
            v = v1;
            v2 = v0;
        } else if self.up_rotation == 3 {
            u0 = tex.get_u(16.0 - s.x0 * 16.0) as f64;
            u1 = tex.get_u(16.0 - s.x1 * 16.0 - 0.01) as f64;
            v0 = tex.get_v(16.0 - s.z0 * 16.0) as f64;
            v1 = tex.get_v(16.0 - s.z1 * 16.0 - 0.01) as f64;
            u = u1;
            u2 = u0;
            v = v0;
            v2 = v1;
        }
        let x0 = x + s.x0;
        let x1 = x + s.x1;
        let y0 = y + s.y0;
        let z0 = z + s.z0;
        let z1 = z + s.z1;
        self.corners([[x0, y0, z1, u2, v2], [x0, y0, z0, u0, v0], [x1, y0, z0, u, v], [x1, y0, z1, u1, v1]]);
    }

    /// `renderFaceDown`: the top face (face 1).
    pub fn render_face_down(&mut self, x: f64, y: f64, z: f64, tex: Tex) {
        self.t.normal(0.0, 1.0, 0.0);
        let tex = self.fixed_texture.unwrap_or(tex);
        let s = self.shape;
        let mut u0 = tex.get_u(s.x0 * 16.0) as f64;
        let mut u1 = tex.get_u(s.x1 * 16.0 - 0.01) as f64;
        let mut v0 = tex.get_v(s.z0 * 16.0) as f64;
        let mut v1 = tex.get_v(s.z1 * 16.0 - 0.01) as f64;
        if s.x0 < 0.0 || s.x1 > 1.0 {
            u0 = tex.get_u(0.0) as f64;
            u1 = tex.get_u(F15_99) as f64;
        }
        if s.z0 < 0.0 || s.z1 > 1.0 {
            v0 = tex.get_v(0.0) as f64;
            v1 = tex.get_v(F15_99) as f64;
        }
        let mut u = u1;
        let mut u2 = u0;
        let mut v = v0;
        let mut v2 = v1;
        if self.down_rotation == 1 {
            u0 = tex.get_u(s.z0 * 16.0) as f64;
            v0 = tex.get_v(16.0 - s.x1 * 16.0) as f64;
            u1 = tex.get_u(s.z1 * 16.0) as f64;
            v1 = tex.get_v(16.0 - s.x0 * 16.0) as f64;
            v = v0;
            v2 = v1;
            u = u0;
            u2 = u1;
            v0 = v1;
            v1 = v;
        } else if self.down_rotation == 2 {
            u0 = tex.get_u(16.0 - s.z1 * 16.0) as f64;
            v0 = tex.get_v(s.x0 * 16.0) as f64;
            u1 = tex.get_u(16.0 - s.z0 * 16.0) as f64;
            v1 = tex.get_v(s.x1 * 16.0) as f64;
            u = u1;
            u2 = u0;
            u0 = u;
            u1 = u2;
            v = v1;
            v2 = v0;
        } else if self.down_rotation == 3 {
            u0 = tex.get_u(16.0 - s.x0 * 16.0) as f64;
            u1 = tex.get_u(16.0 - s.x1 * 16.0 - 0.01) as f64;
            v0 = tex.get_v(16.0 - s.z0 * 16.0) as f64;
            v1 = tex.get_v(16.0 - s.z1 * 16.0 - 0.01) as f64;
            u = u1;
            u2 = u0;
            v = v0;
            v2 = v1;
        }
        let x0 = x + s.x0;
        let x1 = x + s.x1;
        let y1 = y + s.y1;
        let z0 = z + s.z0;
        let z1 = z + s.z1;
        self.corners([[x1, y1, z1, u1, v1], [x1, y1, z0, u, v], [x0, y1, z0, u0, v0], [x0, y1, z1, u2, v2]]);
    }

    /// `renderNorth`: the face toward -z (face 2).
    pub fn render_north(&mut self, x: f64, y: f64, z: f64, tex: Tex) {
        self.t.normal(0.0, 0.0, -1.0);
        let tex = self.fixed_texture.unwrap_or(tex);
        let s = self.shape;
        let mut u0 = tex.get_u(s.x0 * 16.0) as f64;
        let mut u1 = tex.get_u(s.x1 * 16.0 - 0.01) as f64;
        let mut v0 = tex.get_v(16.0 - s.y1 * 16.0) as f64;
        let mut v1 = tex.get_v(16.0 - s.y0 * 16.0 - 0.01) as f64;
        if s.x0 < 0.0 || s.x1 > 1.0 {
            u0 = tex.get_u(0.0) as f64;
            u1 = tex.get_u(F15_99) as f64;
        }
        if s.y0 < 0.0 || s.y1 > 1.0 {
            v0 = tex.get_v(0.0) as f64;
            v1 = tex.get_v(F15_99) as f64;
        }
        let mut u = u1;
        let mut u2 = u0;
        let mut v = v0;
        let mut v2 = v1;
        if self.north_rotation == 2 {
            u0 = tex.get_u(s.y0 * 16.0) as f64;
            v0 = tex.get_v(16.0 - s.x0 * 16.0) as f64;
            u1 = tex.get_u(s.y1 * 16.0) as f64;
            v1 = tex.get_v(16.0 - s.x1 * 16.0) as f64;
            v = v0;
            v2 = v1;
            u = u0;
            u2 = u1;
            v0 = v1;
            v1 = v;
        } else if self.north_rotation == 1 {
            u0 = tex.get_u(16.0 - s.y1 * 16.0) as f64;
            v0 = tex.get_v(s.x1 * 16.0) as f64;
            u1 = tex.get_u(16.0 - s.y0 * 16.0) as f64;
            v1 = tex.get_v(s.x0 * 16.0) as f64;
            u = u1;
            u2 = u0;
            u0 = u;
            u1 = u2;
            v = v1;
            v2 = v0;
        } else if self.north_rotation == 3 {
            u0 = tex.get_u(16.0 - s.x0 * 16.0) as f64;
            u1 = tex.get_u(16.0 - s.x1 * 16.0 - 0.01) as f64;
            v0 = tex.get_v(s.y1 * 16.0) as f64;
            v1 = tex.get_v(s.y0 * 16.0 - 0.01) as f64;
            u = u1;
            u2 = u0;
            v = v0;
            v2 = v1;
        }
        let x0 = x + s.x0;
        let x1 = x + s.x1;
        let y0 = y + s.y0;
        let y1 = y + s.y1;
        let z0 = z + s.z0;
        self.corners([[x0, y1, z0, u, v], [x1, y1, z0, u0, v0], [x1, y0, z0, u2, v2], [x0, y0, z0, u1, v1]]);
    }

    /// `renderSouth`: the face toward +z (face 3).
    pub fn render_south(&mut self, x: f64, y: f64, z: f64, tex: Tex) {
        self.t.normal(0.0, 0.0, 1.0);
        let tex = self.fixed_texture.unwrap_or(tex);
        let s = self.shape;
        let mut u0 = tex.get_u(s.x0 * 16.0) as f64;
        let mut u1 = tex.get_u(s.x1 * 16.0 - 0.01) as f64;
        let mut v0 = tex.get_v(16.0 - s.y1 * 16.0) as f64;
        let mut v1 = tex.get_v(16.0 - s.y0 * 16.0 - 0.01) as f64;
        if s.x0 < 0.0 || s.x1 > 1.0 {
            u0 = tex.get_u(0.0) as f64;
            u1 = tex.get_u(F15_99) as f64;
        }
        if s.y0 < 0.0 || s.y1 > 1.0 {
            v0 = tex.get_v(0.0) as f64;
            v1 = tex.get_v(F15_99) as f64;
        }
        let mut u = u1;
        let mut u2 = u0;
        let mut v = v0;
        let mut v2 = v1;
        if self.south_rotation == 1 {
            u0 = tex.get_u(s.y0 * 16.0) as f64;
            v1 = tex.get_v(16.0 - s.x0 * 16.0) as f64;
            u1 = tex.get_u(s.y1 * 16.0) as f64;
            v0 = tex.get_v(16.0 - s.x1 * 16.0) as f64;
            v = v0;
            v2 = v1;
            u = u0;
            u2 = u1;
            v0 = v1;
            v1 = v;
        } else if self.south_rotation == 2 {
            u0 = tex.get_u(16.0 - s.y1 * 16.0) as f64;
            v0 = tex.get_v(s.x0 * 16.0) as f64;
            u1 = tex.get_u(16.0 - s.y0 * 16.0) as f64;
            v1 = tex.get_v(s.x1 * 16.0) as f64;
            u = u1;
            u2 = u0;
            u0 = u;
            u1 = u2;
            v = v1;
            v2 = v0;
        } else if self.south_rotation == 3 {
            u0 = tex.get_u(16.0 - s.x0 * 16.0) as f64;
            u1 = tex.get_u(16.0 - s.x1 * 16.0 - 0.01) as f64;
            v0 = tex.get_v(s.y1 * 16.0) as f64;
            v1 = tex.get_v(s.y0 * 16.0 - 0.01) as f64;
            u = u1;
            u2 = u0;
            v = v0;
            v2 = v1;
        }
        let x0 = x + s.x0;
        let x1 = x + s.x1;
        let y0 = y + s.y0;
        let y1 = y + s.y1;
        let z1 = z + s.z1;
        self.corners([[x0, y1, z1, u0, v0], [x0, y0, z1, u2, v2], [x1, y0, z1, u1, v1], [x1, y1, z1, u, v]]);
    }

    /// `renderWest`: the face toward -x (face 4).
    pub fn render_west(&mut self, x: f64, y: f64, z: f64, tex: Tex) {
        self.t.normal(-1.0, 0.0, 0.0);
        let tex = self.fixed_texture.unwrap_or(tex);
        let s = self.shape;
        let mut u0 = tex.get_u(s.z0 * 16.0) as f64;
        let mut u1 = tex.get_u(s.z1 * 16.0 - 0.01) as f64;
        let mut v0 = tex.get_v(16.0 - s.y1 * 16.0) as f64;
        let mut v1 = tex.get_v(16.0 - s.y0 * 16.0 - 0.01) as f64;
        if s.z0 < 0.0 || s.z1 > 1.0 {
            u0 = tex.get_u(0.0) as f64;
            u1 = tex.get_u(F15_99) as f64;
        }
        if s.y0 < 0.0 || s.y1 > 1.0 {
            v0 = tex.get_v(0.0) as f64;
            v1 = tex.get_v(F15_99) as f64;
        }
        let mut u = u1;
        let mut u2 = u0;
        let mut v = v0;
        let mut v2 = v1;
        if self.west_rotation == 1 {
            u0 = tex.get_u(s.y0 * 16.0) as f64;
            v0 = tex.get_v(16.0 - s.z1 * 16.0) as f64;
            u1 = tex.get_u(s.y1 * 16.0) as f64;
            v1 = tex.get_v(16.0 - s.z0 * 16.0) as f64;
            v = v0;
            v2 = v1;
            u = u0;
            u2 = u1;
            v0 = v1;
            v1 = v;
        } else if self.west_rotation == 2 {
            u0 = tex.get_u(16.0 - s.y1 * 16.0) as f64;
            v0 = tex.get_v(s.z0 * 16.0) as f64;
            u1 = tex.get_u(16.0 - s.y0 * 16.0) as f64;
            v1 = tex.get_v(s.z1 * 16.0) as f64;
            u = u1;
            u2 = u0;
            u0 = u;
            u1 = u2;
            v = v1;
            v2 = v0;
        } else if self.west_rotation == 3 {
            u0 = tex.get_u(16.0 - s.z0 * 16.0) as f64;
            u1 = tex.get_u(16.0 - s.z1 * 16.0 - 0.01) as f64;
            v0 = tex.get_v(s.y1 * 16.0) as f64;
            v1 = tex.get_v(s.y0 * 16.0 - 0.01) as f64;
            u = u1;
            u2 = u0;
            v = v0;
            v2 = v1;
        }
        let x0 = x + s.x0;
        let y0 = y + s.y0;
        let y1 = y + s.y1;
        let z0 = z + s.z0;
        let z1 = z + s.z1;
        self.corners([[x0, y1, z1, u, v], [x0, y1, z0, u0, v0], [x0, y0, z0, u2, v2], [x0, y0, z1, u1, v1]]);
    }

    /// `renderEast`: the face toward +x (face 5).
    pub fn render_east(&mut self, x: f64, y: f64, z: f64, tex: Tex) {
        self.t.normal(1.0, 0.0, 0.0);
        let tex = self.fixed_texture.unwrap_or(tex);
        let s = self.shape;
        let mut u0 = tex.get_u(s.z0 * 16.0) as f64;
        let mut u1 = tex.get_u(s.z1 * 16.0 - 0.01) as f64;
        let mut v0 = tex.get_v(16.0 - s.y1 * 16.0) as f64;
        let mut v1 = tex.get_v(16.0 - s.y0 * 16.0 - 0.01) as f64;
        if s.z0 < 0.0 || s.z1 > 1.0 {
            u0 = tex.get_u(0.0) as f64;
            u1 = tex.get_u(F15_99) as f64;
        }
        if s.y0 < 0.0 || s.y1 > 1.0 {
            v0 = tex.get_v(0.0) as f64;
            v1 = tex.get_v(F15_99) as f64;
        }
        let mut u = u1;
        let mut u2 = u0;
        let mut v = v0;
        let mut v2 = v1;
        if self.east_rotation == 2 {
            u0 = tex.get_u(s.y0 * 16.0) as f64;
            v0 = tex.get_v(16.0 - s.z0 * 16.0) as f64;
            u1 = tex.get_u(s.y1 * 16.0) as f64;
            v1 = tex.get_v(16.0 - s.z1 * 16.0) as f64;
            v = v0;
            v2 = v1;
            u = u0;
            u2 = u1;
            v0 = v1;
            v1 = v;
        } else if self.east_rotation == 1 {
            u0 = tex.get_u(16.0 - s.y1 * 16.0) as f64;
            v0 = tex.get_v(s.z1 * 16.0) as f64;
            u1 = tex.get_u(16.0 - s.y0 * 16.0) as f64;
            v1 = tex.get_v(s.z0 * 16.0) as f64;
            u = u1;
            u2 = u0;
            u0 = u;
            u1 = u2;
            v = v1;
            v2 = v0;
        } else if self.east_rotation == 3 {
            u0 = tex.get_u(16.0 - s.z0 * 16.0) as f64;
            u1 = tex.get_u(16.0 - s.z1 * 16.0 - 0.01) as f64;
            v0 = tex.get_v(s.y1 * 16.0) as f64;
            v1 = tex.get_v(s.y0 * 16.0 - 0.01) as f64;
            u = u1;
            u2 = u0;
            v = v0;
            v2 = v1;
        }
        let x1 = x + s.x1;
        let y0 = y + s.y0;
        let y1 = y + s.y1;
        let z0 = z + s.z0;
        let z1 = z + s.z1;
        self.corners([[x1, y0, z1, u2, v2], [x1, y0, z0, u1, v1], [x1, y1, z0, u, v], [x1, y1, z1, u0, v0]]);
    }
}

/// `setShape` with float arguments, widened as Java's fields widened them.
#[inline]
fn shape(x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32) -> Aabb {
    tile::shape(x0, y0, z0, x1, y1, z1)
}

/// Java's `int + float`: the int made a float first.
#[inline]
fn fl(i: i32) -> f32 {
    i as f32
}

impl BlockRenderer<'_> {
    // ---- Shapes of their own -------------------------------------------------------------------------------------

    /// `tesselateScaffoldInWorld`: a scaffold tube, a thin post where the tube runs on up or down, and a thin rail to
    /// each tube beside it.
    fn tesselate_scaffold_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let a = scaffold::LO;
        let b = scaffold::HI;
        let id = tt.id();
        let w = self.level.get_tile(x - 1, y, z) == id;
        let e = self.level.get_tile(x + 1, y, z) == id;
        let n = self.level.get_tile(x, y, z - 1) == id;
        let s = self.level.get_tile(x, y, z + 1) == id;
        let post = tt.as_any().downcast_ref::<ScaffoldBlock>().is_some_and(|sc| sc.has_post(self.level, x, y, z));
        if post {
            self.shape = shape(a, 0.0, a, b, 1.0, b);
            self.tesselate_block_in_world(tt, x, y, z);
        }
        if w || e {
            self.shape = shape(if w { 0.0 } else { a }, a, a, if e { 1.0 } else { b }, b, b);
            self.tesselate_block_in_world(tt, x, y, z);
        }
        if n || s {
            self.shape = shape(a, a, if n { 0.0 } else { a }, b, b, if s { 1.0 } else { b });
            self.tesselate_block_in_world(tt, x, y, z);
        }
        self.shape = FULL;
        true
    }

    /// `tesselateBedInWorld`.
    fn tesselate_bed_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let data = self.level.get_data(x, y, z);
        let direction = BedBlock::get_direction(data);
        let is_head = BedBlock::is_head_piece(data);
        let center_light = tt.get_light_color(self.level, x, y, z);
        self.t.color_f(1.0, 1.0, 1.0);
        self.use_light(center_light);
        self.t.normal(0.0, -1.0, 0.0);
        let s = self.shape;
        let bottom = self.tex(tt.get_texture_at(self.level, x, y, z, 0));
        let u2 = bottom.get_u(0.0) as f64;
        let u = bottom.get_u(16.0 - 0.01) as f64;
        let v2 = bottom.get_v(0.0) as f64;
        let v = bottom.get_v(16.0 - 0.01) as f64;
        let x0 = x as f64 + s.x0;
        let x1 = x as f64 + s.x1;
        let y0 = y as f64 + s.y0 + 0.1875;
        let z0 = z as f64 + s.z0;
        let z1 = z as f64 + s.z1;
        self.t.vertex_uv(x0, y0, z1, u2, v);
        self.t.vertex_uv(x0, y0, z0, u2, v2);
        self.t.vertex_uv(x1, y0, z0, u, v2);
        self.t.vertex_uv(x1, y0, z1, u, v);
        self.use_light(tt.get_light_color(self.level, x, y + 1, z));
        self.t.normal(0.0, 1.0, 0.0);
        let top = self.tex(tt.get_texture_at(self.level, x, y, z, 1));
        let u0 = top.get_u(0.0) as f64;
        let u1 = top.get_u(16.0 - 0.01) as f64;
        let v0 = top.get_v(0.0) as f64;
        let v1 = top.get_v(16.0 - 0.01) as f64;
        let mut top_left_u = u0;
        let mut top_right_u = u1;
        let mut top_left_v = v0;
        let mut top_right_v = v0;
        let mut bottom_left_u = u0;
        let mut bottom_right_u = u1;
        let mut bottom_left_v = v1;
        let mut bottom_right_v = v1;
        if direction == 0 {
            top_right_u = u0;
            top_left_v = v1;
            bottom_left_u = u1;
            bottom_right_v = v0;
        } else if direction == 2 {
            top_left_u = u1;
            top_right_v = v1;
            bottom_right_u = u0;
            bottom_left_v = v0;
        } else if direction == 3 {
            top_left_u = u1;
            top_right_v = v1;
            bottom_right_u = u0;
            bottom_left_v = v0;
            top_right_u = u0;
            top_left_v = v1;
            bottom_left_u = u1;
            bottom_right_v = v0;
        }
        let x2 = x as f64 + s.x0;
        let x3 = x as f64 + s.x1;
        let y1 = y as f64 + s.y1;
        let z2 = z as f64 + s.z0;
        let z3 = z as f64 + s.z1;
        self.t.vertex_uv(x3, y1, z3, bottom_left_u, bottom_left_v);
        self.t.vertex_uv(x3, y1, z2, top_left_u, top_left_v);
        self.t.vertex_uv(x2, y1, z2, top_right_u, top_right_v);
        self.t.vertex_uv(x2, y1, z3, bottom_right_u, bottom_right_v);
        let mut skip_edge = DIRECTION_FACING[direction as usize];
        if is_head {
            skip_edge = DIRECTION_FACING[DIRECTION_OPPOSITE[direction as usize] as usize];
        }
        // Java's switch falls through from 1 into 2, which does nothing.
        let flip_edge = match direction {
            0 => 5,
            1 => 3,
            3 => 2,
            _ => 4,
        };

        if skip_edge != 2 && (self.no_culling || self.should_render_face(tt, x, y, z - 1, 2)) {
            let mut light = tt.get_light_color(self.level, x, y, z - 1);
            if s.z0 > 0.0 {
                light = center_light;
            }
            self.use_light(light);
            let tex = self.tex(tt.get_texture_at(self.level, x, y, z, 2)).flip_u(flip_edge == 2);
            self.render_north(x as f64, y as f64, z as f64, tex);
        }
        if skip_edge != 3 && (self.no_culling || self.should_render_face(tt, x, y, z + 1, 3)) {
            let mut light = tt.get_light_color(self.level, x, y, z + 1);
            if s.z1 < 1.0 {
                light = center_light;
            }
            self.use_light(light);
            let tex = self.tex(tt.get_texture_at(self.level, x, y, z, 3)).flip_u(flip_edge == 3);
            self.render_south(x as f64, y as f64, z as f64, tex);
        }
        if skip_edge != 4 && (self.no_culling || self.should_render_face(tt, x - 1, y, z, 4)) {
            let mut light = tt.get_light_color(self.level, x - 1, y, z);
            if s.x0 > 0.0 {
                light = center_light;
            }
            self.use_light(light);
            let tex = self.tex(tt.get_texture_at(self.level, x, y, z, 4)).flip_u(flip_edge == 4);
            self.render_west(x as f64, y as f64, z as f64, tex);
        }
        if skip_edge != 5 && (self.no_culling || self.should_render_face(tt, x + 1, y, z, 5)) {
            let mut light = tt.get_light_color(self.level, x + 1, y, z);
            if s.x1 < 1.0 {
                light = center_light;
            }
            self.use_light(light);
            let tex = self.tex(tt.get_texture_at(self.level, x, y, z, 5)).flip_u(flip_edge == 5);
            self.render_east(x as f64, y as f64, z as f64, tex);
        }
        true
    }

    /// `tesselateTorchInWorld`: a torch standing or on a wall. A burning torch's flame shines by itself.
    fn tesselate_torch_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let dir = self.level.get_data(x, y, z);
        let light = tt.get_light_color(self.level, x, y, z);
        self.use_light(light_color::glowing(light, tt.props().light_emission));
        self.t.color_f(1.0, 1.0, 1.0);
        let r = 0.4f32 as f64;
        let r2 = 0.5 - r;
        let h = 0.2f32 as f64;
        let (xd, yd, zd) = (x as f64, y as f64, z as f64);
        if dir == 1 {
            self.tesselate_torch(tt, xd - r2, yd + h, zd, -r, 0.0);
        } else if dir == 2 {
            self.tesselate_torch(tt, xd + r2, yd + h, zd, r, 0.0);
        } else if dir == 3 {
            self.tesselate_torch(tt, xd, yd + h, zd - r2, 0.0, -r);
        } else if dir == 4 {
            self.tesselate_torch(tt, xd, yd + h, zd + r2, 0.0, r);
        } else {
            self.tesselate_torch(tt, xd, yd, zd, 0.0, 0.0);
        }
        true
    }

    /// `tesselateDiodeInWorld`: a repeater, its two torches and its top. The torches of a powered repeater shine by
    /// themselves; they are lit from all round.
    fn tesselate_diode_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let data = self.level.get_data(x, y, z);
        let dir = data & 3;
        let delay = (data & 12) >> 2;
        self.tesselate_block_in_world(tt, x, y, z);
        let light = tt.get_light_color(self.level, x, y, z);
        self.t.color_f(1.0, 1.0, 1.0);
        self.use_light(light_color::glowing(light, tt.props().light_emission));
        self.t.normal(0.0, 0.0, 0.0);
        let yo = -0.1875;
        let mut xo0 = 0.0;
        let mut zo0 = 0.0;
        let mut xo1 = 0.0;
        let mut zo1 = 0.0;
        match dir {
            0 => {
                zo1 = -0.3125;
                zo0 = TORCH_OFFSETS[delay as usize];
            }
            1 => {
                xo1 = 0.3125;
                xo0 = -TORCH_OFFSETS[delay as usize];
            }
            2 => {
                zo1 = 0.3125;
                zo0 = -TORCH_OFFSETS[delay as usize];
            }
            _ => {
                xo1 = -0.3125;
                xo0 = TORCH_OFFSETS[delay as usize];
            }
        }
        let (xd, yd, zd) = (x as f64, y as f64, z as f64);
        self.tesselate_torch(tt, xd + xo0, yd + yo, zd + zo0, 0.0, 0.0);
        self.tesselate_torch(tt, xd + xo1, yd + yo, zd + zo1, 0.0, 0.0);
        self.use_light(light);
        self.t.normal(0.0, 1.0, 0.0);
        let tex = self.tex(tt.get_texture(1));
        let u0 = tex.get_u(0.0) as f64;
        let u1 = tex.get_u(F15_99) as f64;
        let v0 = tex.get_v(0.0) as f64;
        let v1 = tex.get_v(F15_99) as f64;
        let r = 0.125f32;
        let mut x0 = fl(x + 1);
        let mut x1 = fl(x + 1);
        let mut x2 = fl(x);
        let mut x3 = fl(x);
        let mut z0 = fl(z);
        let mut z1 = fl(z + 1);
        let mut z2 = fl(z + 1);
        let mut z3 = fl(z);
        let y0 = fl(y) + r;
        if dir == 2 {
            x0 = fl(x);
            x1 = x0;
            x2 = fl(x + 1);
            x3 = x2;
            z0 = fl(z + 1);
            z3 = z0;
            z1 = fl(z);
            z2 = z1;
        } else if dir == 3 {
            x0 = fl(x);
            x3 = x0;
            x1 = fl(x + 1);
            x2 = x1;
            z0 = fl(z);
            z1 = z0;
            z2 = fl(z + 1);
            z3 = z2;
        } else if dir == 1 {
            x0 = fl(x + 1);
            x3 = x0;
            x1 = fl(x);
            x2 = x1;
            z0 = fl(z + 1);
            z1 = z0;
            z2 = fl(z);
            z3 = z2;
        }
        let y0 = y0 as f64;
        self.t.vertex_uv(x3 as f64, y0, z3 as f64, u0, v0);
        self.t.vertex_uv(x2 as f64, y0, z2 as f64, u0, v1);
        self.t.vertex_uv(x1 as f64, y0, z1 as f64, u1, v1);
        self.t.vertex_uv(x0 as f64, y0, z0 as f64, u1, v0);
        true
    }

    /// `tesselatePistonBaseInWorldNoCulling`: a piston drawn whole, as extended (a moving one's base).
    pub fn tesselate_piston_base_in_world_no_culling(&mut self, tile: &dyn Block, x: i32, y: i32, z: i32) {
        self.no_culling = true;
        self.tesselate_piston_base_in_world(tile, x, y, z, true);
        self.no_culling = false;
    }

    fn reset_rotations(&mut self) {
        self.north_rotation = 0;
        self.south_rotation = 0;
        self.east_rotation = 0;
        self.west_rotation = 0;
        self.down_rotation = 0;
        self.up_rotation = 0;
    }

    /// The face rotations that turn a piston to face `facing`.
    fn piston_rotations(&mut self, facing: i32) {
        match facing {
            0 => {
                self.north_rotation = 3;
                self.south_rotation = 3;
                self.east_rotation = 3;
                self.west_rotation = 3;
            }
            2 => {
                self.east_rotation = 1;
                self.west_rotation = 2;
            }
            3 => {
                self.east_rotation = 2;
                self.west_rotation = 1;
                self.down_rotation = 3;
                self.up_rotation = 3;
            }
            4 => {
                self.north_rotation = 1;
                self.south_rotation = 2;
                self.down_rotation = 2;
                self.up_rotation = 1;
            }
            5 => {
                self.north_rotation = 2;
                self.south_rotation = 1;
                self.down_rotation = 1;
                self.up_rotation = 2;
            }
            _ => {}
        }
    }

    /// `tesselatePistonBaseInWorld`: a piston's base, cut short on the side its arm is out of.
    fn tesselate_piston_base_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32, extended: bool) -> bool {
        let data = self.level.get_data(x, y, z);
        let is_extended = extended || (data & 8) != 0;
        let facing = PistonBaseBlock::get_facing_from_data(data);
        self.piston_rotations(facing);
        if is_extended {
            match facing {
                0 => self.shape = shape(0.0, 0.25, 0.0, 1.0, 1.0, 1.0),
                1 => self.shape = shape(0.0, 0.0, 0.0, 1.0, 0.75, 1.0),
                2 => self.shape = shape(0.0, 0.0, 0.25, 1.0, 1.0, 1.0),
                3 => self.shape = shape(0.0, 0.0, 0.0, 1.0, 1.0, 0.75),
                4 => self.shape = shape(0.25, 0.0, 0.0, 1.0, 1.0, 1.0),
                5 => self.shape = shape(0.0, 0.0, 0.0, 0.75, 1.0, 1.0),
                _ => {}
            }
            self.tesselate_block_in_world(tt, x, y, z);
            self.reset_rotations();
            self.shape = FULL;
        } else {
            self.tesselate_block_in_world(tt, x, y, z);
            self.reset_rotations();
        }
        true
    }

    /// The piston arm's side texture, or the block's cracks.
    fn piston_side(&self) -> Tex {
        match self.fixed_texture {
            Some(t) => t,
            None => {
                let arm = blocks().block(ids::PISTON_ARM).downcast_ref::<PistonArmBlock>();
                self.tex(arm.map_or(Icon::new("piston_side"), |a| a.get_side_icon()))
            }
        }
    }

    /// `renderPistonSideY`, `renderPistonSideZ` and `renderPistonSideX`: one side of the arm's rod. `order` picks the
    /// corners each used.
    #[allow(clippy::too_many_arguments)]
    fn render_piston_side(&mut self, axis: u8, c: [f32; 6], light: i32, face: i32, w: f64) {
        let tex = self.piston_side();
        let [x0, x1, y0, y1, z0, z1] = c.map(|v| v as f64);
        let u = tex.get_u(0.0) as f64;
        let v = tex.get_v(0.0) as f64;
        let u1 = tex.get_u(w - 0.01) as f64;
        let v1 = tex.get_v(4.0f32 as f64 - 0.01) as f64;
        self.t.tex2(light);
        self.face_normal(face);
        match axis {
            b'y' => {
                self.t.vertex_uv(x0, y1, z0, u1, v);
                self.t.vertex_uv(x0, y0, z0, u, v);
                self.t.vertex_uv(x1, y0, z1, u, v1);
                self.t.vertex_uv(x1, y1, z1, u1, v1);
            }
            b'z' => {
                self.t.vertex_uv(x0, y0, z1, u1, v);
                self.t.vertex_uv(x0, y0, z0, u, v);
                self.t.vertex_uv(x1, y1, z0, u, v1);
                self.t.vertex_uv(x1, y1, z1, u1, v1);
            }
            _ => {
                self.t.vertex_uv(x1, y0, z0, u1, v);
                self.t.vertex_uv(x0, y0, z0, u, v);
                self.t.vertex_uv(x0, y1, z1, u, v1);
                self.t.vertex_uv(x1, y1, z1, u1, v1);
            }
        }
    }

    /// `tesselatePistonArmInWorldNoCulling`: an arm drawn whole (a moving one, `extended` once it is out).
    pub fn tesselate_piston_arm_in_world_no_culling(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32, extended: bool) {
        self.no_culling = true;
        self.tesselate_piston_arm_in_world(tt, x, y, z, extended);
        self.no_culling = false;
    }

    /// `tesselatePistonArmInWorld`: the arm's plate as a block, and its rod's four sides.
    fn tesselate_piston_arm_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32, extended: bool) -> bool {
        let data = self.level.get_data(x, y, z);
        let facing = data & 7;
        let light = tt.get_light_color(self.level, x, y, z);
        self.t.color_f(1.0, 1.0, 1.0);
        let length = if extended { 1.0f32 } else { 0.5f32 };
        let w = if extended { 16.0 } else { 8.0 };
        let (x, y, z) = (x, y, z);
        let (xf, yf, zf) = (fl(x), fl(y), fl(z));
        self.piston_rotations(facing);
        match facing {
            0 => {
                self.shape = shape(0.0, 0.0, 0.0, 1.0, 0.25, 1.0);
                self.tesselate_block_in_world(tt, x, y, z);
                let (ya, yb) = (yf + 0.25, yf + 0.25 + length);
                self.render_piston_side(b'y', [xf + 0.375, xf + 0.625, ya, yb, zf + 0.625, zf + 0.625], light, 3, w);
                self.render_piston_side(b'y', [xf + 0.625, xf + 0.375, ya, yb, zf + 0.375, zf + 0.375], light, 2, w);
                self.render_piston_side(b'y', [xf + 0.375, xf + 0.375, ya, yb, zf + 0.375, zf + 0.625], light, 4, w);
                self.render_piston_side(b'y', [xf + 0.625, xf + 0.625, ya, yb, zf + 0.625, zf + 0.375], light, 5, w);
            }
            1 => {
                self.shape = shape(0.0, 0.75, 0.0, 1.0, 1.0, 1.0);
                self.tesselate_block_in_world(tt, x, y, z);
                let (ya, yb) = (yf - 0.25 + 1.0 - length, yf - 0.25 + 1.0);
                self.render_piston_side(b'y', [xf + 0.375, xf + 0.625, ya, yb, zf + 0.625, zf + 0.625], light, 3, w);
                self.render_piston_side(b'y', [xf + 0.625, xf + 0.375, ya, yb, zf + 0.375, zf + 0.375], light, 2, w);
                self.render_piston_side(b'y', [xf + 0.375, xf + 0.375, ya, yb, zf + 0.375, zf + 0.625], light, 4, w);
                self.render_piston_side(b'y', [xf + 0.625, xf + 0.625, ya, yb, zf + 0.625, zf + 0.375], light, 5, w);
            }
            2 => {
                self.shape = shape(0.0, 0.0, 0.0, 1.0, 1.0, 0.25);
                self.tesselate_block_in_world(tt, x, y, z);
                let (za, zb) = (zf + 0.25, zf + 0.25 + length);
                self.render_piston_side(b'z', [xf + 0.375, xf + 0.375, yf + 0.625, yf + 0.375, za, zb], light, 4, w);
                self.render_piston_side(b'z', [xf + 0.625, xf + 0.625, yf + 0.375, yf + 0.625, za, zb], light, 5, w);
                self.render_piston_side(b'z', [xf + 0.375, xf + 0.625, yf + 0.375, yf + 0.375, za, zb], light, 0, w);
                self.render_piston_side(b'z', [xf + 0.625, xf + 0.375, yf + 0.625, yf + 0.625, za, zb], light, 1, w);
            }
            3 => {
                self.shape = shape(0.0, 0.0, 0.75, 1.0, 1.0, 1.0);
                self.tesselate_block_in_world(tt, x, y, z);
                let (za, zb) = (zf - 0.25 + 1.0 - length, zf - 0.25 + 1.0);
                self.render_piston_side(b'z', [xf + 0.375, xf + 0.375, yf + 0.625, yf + 0.375, za, zb], light, 4, w);
                self.render_piston_side(b'z', [xf + 0.625, xf + 0.625, yf + 0.375, yf + 0.625, za, zb], light, 5, w);
                self.render_piston_side(b'z', [xf + 0.375, xf + 0.625, yf + 0.375, yf + 0.375, za, zb], light, 0, w);
                self.render_piston_side(b'z', [xf + 0.625, xf + 0.375, yf + 0.625, yf + 0.625, za, zb], light, 1, w);
            }
            4 => {
                self.shape = shape(0.0, 0.0, 0.0, 0.25, 1.0, 1.0);
                self.tesselate_block_in_world(tt, x, y, z);
                let (xa, xb) = (xf + 0.25, xf + 0.25 + length);
                self.render_piston_side(b'x', [xa, xb, yf + 0.375, yf + 0.375, zf + 0.625, zf + 0.375], light, 0, w);
                self.render_piston_side(b'x', [xa, xb, yf + 0.625, yf + 0.625, zf + 0.375, zf + 0.625], light, 1, w);
                self.render_piston_side(b'x', [xa, xb, yf + 0.375, yf + 0.625, zf + 0.375, zf + 0.375], light, 2, w);
                self.render_piston_side(b'x', [xa, xb, yf + 0.625, yf + 0.375, zf + 0.625, zf + 0.625], light, 3, w);
            }
            5 => {
                self.shape = shape(0.75, 0.0, 0.0, 1.0, 1.0, 1.0);
                self.tesselate_block_in_world(tt, x, y, z);
                let (xa, xb) = (xf - 0.25 + 1.0 - length, xf - 0.25 + 1.0);
                self.render_piston_side(b'x', [xa, xb, yf + 0.375, yf + 0.375, zf + 0.625, zf + 0.375], light, 0, w);
                self.render_piston_side(b'x', [xa, xb, yf + 0.625, yf + 0.625, zf + 0.375, zf + 0.625], light, 1, w);
                self.render_piston_side(b'x', [xa, xb, yf + 0.375, yf + 0.625, zf + 0.375, zf + 0.375], light, 2, w);
                self.render_piston_side(b'x', [xa, xb, yf + 0.625, yf + 0.375, zf + 0.625, zf + 0.625], light, 3, w);
            }
            _ => {}
        }
        self.reset_rotations();
        self.shape = FULL;
        true
    }
}

impl BlockRenderer<'_> {
    /// `tesselateLeverInWorld`: the lever's base as a block in cobblestone, and its handle, turned with the table sine.
    fn tesselate_lever_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let data = self.level.get_data(x, y, z);
        let dir = data & 7;
        let flipped = (data & 8) > 0;
        let had_fixed = self.fixed_texture.is_some();
        if !had_fixed {
            self.fixed_texture = Some(self.tex(blocks().block(ids::STONE_BRICK).get_texture(0)));
        }
        let w1 = 0.25f32;
        let w2 = 0.1875f32;
        let h = 0.1875f32;
        if dir == 5 {
            self.shape = shape(0.5 - w2, 0.0, 0.5 - w1, 0.5 + w2, h, 0.5 + w1);
        } else if dir == 6 {
            self.shape = shape(0.5 - w1, 0.0, 0.5 - w2, 0.5 + w1, h, 0.5 + w2);
        } else if dir == 4 {
            self.shape = shape(0.5 - w2, 0.5 - w1, 1.0 - h, 0.5 + w2, 0.5 + w1, 1.0);
        } else if dir == 3 {
            self.shape = shape(0.5 - w2, 0.5 - w1, 0.0, 0.5 + w2, 0.5 + w1, h);
        } else if dir == 2 {
            self.shape = shape(1.0 - h, 0.5 - w1, 0.5 - w2, 1.0, 0.5 + w1, 0.5 + w2);
        } else if dir == 1 {
            self.shape = shape(0.0, 0.5 - w1, 0.5 - w2, h, 0.5 + w1, 0.5 + w2);
        }
        self.tesselate_block_in_world(tt, x, y, z);
        if !had_fixed {
            self.fixed_texture = None;
        }

        self.use_light(tt.get_light_color(self.level, x, y, z));
        self.t.color_f(1.0, 1.0, 1.0);
        let tex = self.fixed_texture.unwrap_or_else(|| self.tex(tt.get_texture(0)));
        let mut u0 = tex.get_u(0.0);
        let mut u1 = tex.get_u(F15_99);
        let mut v0 = tex.get_v(0.0);
        let mut v1 = tex.get_v(F15_99);
        let xv = 0.0625f32 as f64;
        let zv = 0.0625f32 as f64;
        let yv = 0.625f32 as f64;
        let mut corners = [
            Vec3::new_permanent(-xv, 0.0, -zv),
            Vec3::new_permanent(xv, 0.0, -zv),
            Vec3::new_permanent(xv, 0.0, zv),
            Vec3::new_permanent(-xv, 0.0, zv),
            Vec3::new_permanent(-xv, yv, -zv),
            Vec3::new_permanent(xv, yv, -zv),
            Vec3::new_permanent(xv, yv, zv),
            Vec3::new_permanent(-xv, yv, zv),
        ];
        let pi = std::f64::consts::PI;
        for c in &mut corners {
            if flipped {
                c.z -= 0.0625;
                c.x_rot(pi as f32 * 2.0 / 9.0);
            } else {
                c.z += 0.0625;
                c.x_rot((-pi) as f32 * 2.0 / 9.0);
            }
            if dir == 6 {
                c.y_rot((pi / 2.0) as f32);
            }
            if dir < 5 {
                c.y -= 0.375;
                c.x_rot((pi / 2.0) as f32);
                if dir == 4 {
                    c.y_rot(0.0);
                }
                if dir == 3 {
                    c.y_rot(pi as f32);
                }
                if dir == 2 {
                    c.y_rot((pi / 2.0) as f32);
                }
                if dir == 1 {
                    c.y_rot((-pi / 2.0) as f32);
                }
                c.x += x as f64 + 0.5;
                c.y += (fl(y) + 0.5) as f64;
                c.z += z as f64 + 0.5;
            } else {
                c.x += x as f64 + 0.5;
                c.y += (fl(y) + 0.125) as f64;
                c.z += z as f64 + 0.5;
            }
        }

        const QUADS: [[usize; 4]; 6] =
            [[0, 1, 2, 3], [7, 6, 5, 4], [1, 0, 4, 5], [2, 1, 5, 6], [3, 2, 6, 7], [0, 3, 7, 4]];
        for (i, q) in QUADS.iter().enumerate() {
            if i == 0 {
                u0 = tex.get_u(7.0);
                u1 = tex.get_u((9.0f32 - 0.01) as f64);
                v0 = tex.get_v(6.0);
                v1 = tex.get_v((8.0f32 - 0.01) as f64);
            } else if i == 2 {
                u0 = tex.get_u(7.0);
                u1 = tex.get_u((9.0f32 - 0.01) as f64);
                v0 = tex.get_v(6.0);
                v1 = tex.get_v((16.0f32 - 0.01) as f64);
            }
            let [c0, c1, c2, c3] = q.map(|i| corners[i]);
            self.quad_normal(c0.x, c0.y, c0.z, c1.x, c1.y, c1.z, c2.x, c2.y, c2.z);
            let (u0, u1, v0, v1) = (u0 as f64, u1 as f64, v0 as f64, v1 as f64);
            self.t.vertex_uv(c0.x, c0.y, c0.z, u0, v1);
            self.t.vertex_uv(c1.x, c1.y, c1.z, u1, v1);
            self.t.vertex_uv(c2.x, c2.y, c2.z, u1, v0);
            self.t.vertex_uv(c3.x, c3.y, c3.z, u0, v0);
        }
        true
    }

    /// `tesselateFireInWorld`: flames up the sides of the blocks that burn round it, or a ring of them on the ground.
    /// Fire shines by itself.
    fn tesselate_fire_in_world(&mut self, tt: &dyn Block, x: i32, mut y: i32, z: i32) -> bool {
        let mut tex = self.tex(Icon::new(FireBlock::LAYERS[0]));
        let mut tex2 = self.tex(Icon::new(FireBlock::LAYERS[1]));
        if let Some(fixed) = self.fixed_texture {
            tex = fixed;
            tex2 = fixed;
        }
        let light = tt.get_light_color(self.level, x, y, z);
        self.use_light(light_color::glowing(light, tt.props().light_emission));
        self.t.color_f(1.0, 1.0, 1.0);
        let mut u0 = tex.get_u(0.0) as f64;
        let mut u1 = tex.get_u(F15_99) as f64;
        let mut v0 = tex.get_v(0.0) as f64;
        let mut v1 = tex.get_v(F15_99) as f64;
        let mut h = 1.4f32;
        let level = self.level;
        let t = &mut *self.t;
        let d = |v: f32| v as f64;
        let (xd, zd) = (x as f64, z as f64);
        let (x1d, z1d) = ((x + 1) as f64, (z + 1) as f64);
        if !level.is_solid_tile(x, y - 1, z) && !can_burn(level, x, y - 1, z) {
            let r = 0.2f32;
            let yo = 0.0625f32;
            if ((x + y + z) & 1) == 1 {
                u0 = tex2.get_u(0.0) as f64;
                u1 = tex2.get_u(F15_99) as f64;
                v0 = tex2.get_v(0.0) as f64;
                v1 = tex2.get_v(F15_99) as f64;
            }
            if ((x / 2 + y / 2 + z / 2) & 1) == 1 {
                std::mem::swap(&mut u0, &mut u1);
            }
            let top = d(fl(y) + h + yo);
            let bottom = d(fl(y) + yo);
            if can_burn(level, x - 1, y, z) {
                let xr = d(fl(x) + r);
                t.vertex_uv(xr, top, z1d, u1, v0);
                t.vertex_uv(xd, bottom, z1d, u1, v1);
                t.vertex_uv(xd, bottom, zd, u0, v1);
                t.vertex_uv(xr, top, zd, u0, v0);
                t.vertex_uv(xr, top, zd, u0, v0);
                t.vertex_uv(xd, bottom, zd, u0, v1);
                t.vertex_uv(xd, bottom, z1d, u1, v1);
                t.vertex_uv(xr, top, z1d, u1, v0);
            }
            if can_burn(level, x + 1, y, z) {
                let xr = d(fl(x + 1) - r);
                t.vertex_uv(xr, top, zd, u0, v0);
                t.vertex_uv(x1d, bottom, zd, u0, v1);
                t.vertex_uv(x1d, bottom, z1d, u1, v1);
                t.vertex_uv(xr, top, z1d, u1, v0);
                t.vertex_uv(xr, top, z1d, u1, v0);
                t.vertex_uv(x1d, bottom, z1d, u1, v1);
                t.vertex_uv(x1d, bottom, zd, u0, v1);
                t.vertex_uv(xr, top, zd, u0, v0);
            }
            if can_burn(level, x, y, z - 1) {
                let zr = d(fl(z) + r);
                t.vertex_uv(xd, top, zr, u1, v0);
                t.vertex_uv(xd, bottom, zd, u1, v1);
                t.vertex_uv(x1d, bottom, zd, u0, v1);
                t.vertex_uv(x1d, top, zr, u0, v0);
                t.vertex_uv(x1d, top, zr, u0, v0);
                t.vertex_uv(x1d, bottom, zd, u0, v1);
                t.vertex_uv(xd, bottom, zd, u1, v1);
                t.vertex_uv(xd, top, zr, u1, v0);
            }
            if can_burn(level, x, y, z + 1) {
                let zr = d(fl(z + 1) - r);
                t.vertex_uv(x1d, top, zr, u0, v0);
                t.vertex_uv(x1d, bottom, z1d, u0, v1);
                t.vertex_uv(xd, bottom, z1d, u1, v1);
                t.vertex_uv(xd, top, zr, u1, v0);
                t.vertex_uv(xd, top, zr, u1, v0);
                t.vertex_uv(xd, bottom, z1d, u1, v1);
                t.vertex_uv(x1d, bottom, z1d, u0, v1);
                t.vertex_uv(x1d, top, zr, u0, v0);
            }
            if can_burn(level, x, y + 1, z) {
                let x0 = xd + 0.5 + 0.5;
                let x1 = xd + 0.5 - 0.5;
                let z0 = zd + 0.5 + 0.5;
                let z1 = zd + 0.5 - 0.5;
                let x0_ = xd + 0.5 - 0.5;
                let x1_ = xd + 0.5 + 0.5;
                let z0_ = zd + 0.5 - 0.5;
                let z1_ = zd + 0.5 + 0.5;
                u0 = tex.get_u(0.0) as f64;
                u1 = tex.get_u(F15_99) as f64;
                v0 = tex.get_v(0.0) as f64;
                v1 = tex.get_v(F15_99) as f64;
                y += 1;
                h = -0.2;
                let yh = d(fl(y) + h);
                let yd = y as f64;
                if ((x + y + z) & 1) == 0 {
                    t.vertex_uv(x0_, yh, zd, u1, v0);
                    t.vertex_uv(x0, yd, zd, u1, v1);
                    t.vertex_uv(x0, yd, z1d, u0, v1);
                    t.vertex_uv(x0_, yh, z1d, u0, v0);
                    u0 = tex2.get_u(0.0) as f64;
                    u1 = tex2.get_u(F15_99) as f64;
                    v0 = tex2.get_v(0.0) as f64;
                    v1 = tex2.get_v(F15_99) as f64;
                    t.vertex_uv(x1_, yh, z1d, u1, v0);
                    t.vertex_uv(x1, yd, z1d, u1, v1);
                    t.vertex_uv(x1, yd, zd, u0, v1);
                    t.vertex_uv(x1_, yh, zd, u0, v0);
                } else {
                    t.vertex_uv(xd, yh, z1_, u1, v0);
                    t.vertex_uv(xd, yd, z1, u1, v1);
                    t.vertex_uv(x1d, yd, z1, u0, v1);
                    t.vertex_uv(x1d, yh, z1_, u0, v0);
                    u0 = tex2.get_u(0.0) as f64;
                    u1 = tex2.get_u(F15_99) as f64;
                    v0 = tex2.get_v(0.0) as f64;
                    v1 = tex2.get_v(F15_99) as f64;
                    t.vertex_uv(x1d, yh, z0_, u1, v0);
                    t.vertex_uv(x1d, yd, z0, u1, v1);
                    t.vertex_uv(xd, yd, z0, u0, v1);
                    t.vertex_uv(xd, yh, z0_, u0, v0);
                }
            }
        } else {
            let yh = d(fl(y) + h);
            let yd = y as f64;
            let mut x0 = xd + 0.5 + 0.2;
            let mut x1 = xd + 0.5 - 0.2;
            let mut z0 = zd + 0.5 + 0.2;
            let mut z1 = zd + 0.5 - 0.2;
            let mut x0_ = xd + 0.5 - 0.3;
            let mut x1_ = xd + 0.5 + 0.3;
            let mut z0_ = zd + 0.5 - 0.3;
            let mut z1_ = zd + 0.5 + 0.3;
            t.vertex_uv(x0_, yh, z1d, u1, v0);
            t.vertex_uv(x0, yd, z1d, u1, v1);
            t.vertex_uv(x0, yd, zd, u0, v1);
            t.vertex_uv(x0_, yh, zd, u0, v0);
            t.vertex_uv(x1_, yh, zd, u1, v0);
            t.vertex_uv(x1, yd, zd, u1, v1);
            t.vertex_uv(x1, yd, z1d, u0, v1);
            t.vertex_uv(x1_, yh, z1d, u0, v0);
            u0 = tex2.get_u(0.0) as f64;
            u1 = tex2.get_u(F15_99) as f64;
            v0 = tex2.get_v(0.0) as f64;
            v1 = tex2.get_v(F15_99) as f64;
            t.vertex_uv(x1d, yh, z1_, u1, v0);
            t.vertex_uv(x1d, yd, z1, u1, v1);
            t.vertex_uv(xd, yd, z1, u0, v1);
            t.vertex_uv(xd, yh, z1_, u0, v0);
            t.vertex_uv(xd, yh, z0_, u1, v0);
            t.vertex_uv(xd, yd, z0, u1, v1);
            t.vertex_uv(x1d, yd, z0, u0, v1);
            t.vertex_uv(x1d, yh, z0_, u0, v0);
            x0 = xd + 0.5 - 0.5;
            x1 = xd + 0.5 + 0.5;
            z0 = zd + 0.5 - 0.5;
            z1 = zd + 0.5 + 0.5;
            x0_ = xd + 0.5 - 0.4;
            x1_ = xd + 0.5 + 0.4;
            z0_ = zd + 0.5 - 0.4;
            z1_ = zd + 0.5 + 0.4;
            t.vertex_uv(x0_, yh, zd, u0, v0);
            t.vertex_uv(x0, yd, zd, u0, v1);
            t.vertex_uv(x0, yd, z1d, u1, v1);
            t.vertex_uv(x0_, yh, z1d, u1, v0);
            t.vertex_uv(x1_, yh, z1d, u0, v0);
            t.vertex_uv(x1, yd, z1d, u0, v1);
            t.vertex_uv(x1, yd, zd, u1, v1);
            t.vertex_uv(x1_, yh, zd, u1, v0);
            u0 = tex.get_u(0.0) as f64;
            u1 = tex.get_u(F15_99) as f64;
            v0 = tex.get_v(0.0) as f64;
            v1 = tex.get_v(F15_99) as f64;
            t.vertex_uv(xd, yh, z1_, u0, v0);
            t.vertex_uv(xd, yd, z1, u0, v1);
            t.vertex_uv(x1d, yd, z1, u1, v1);
            t.vertex_uv(x1d, yh, z1_, u1, v0);
            t.vertex_uv(x1d, yh, z0_, u0, v0);
            t.vertex_uv(x1d, yd, z0, u0, v1);
            t.vertex_uv(xd, yd, z0, u1, v1);
            t.vertex_uv(xd, yh, z0_, u1, v0);
        }
        true
    }

    /// `tesselateDustInWorld`: redstone dust, its colour by its power, joined to what it connects to, and up the sides
    /// of the blocks it climbs.
    fn tesselate_dust_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let level = self.level;
        let data = level.get_data(x, y, z);
        let dust = tt.as_any().downcast_ref::<RedStoneDustBlock>();
        let mut cross = self.tex(tt.get_texture_data(1, data));
        let mut line = self.tex(dust.map_or(Icon::MISSING, |d| d.icon_line()));
        let mut cross_overlay = self.tex(dust.map_or(Icon::MISSING, |d| d.icon_cross_overlay()));
        let mut line_overlay = self.tex(dust.map_or(Icon::MISSING, |d| d.icon_line_overlay()));
        if let Some(fixed) = self.fixed_texture {
            cross = fixed;
            line = fixed;
            cross_overlay = fixed;
            line_overlay = fixed;
        }

        // Powered dust gives a faint light of its own, and glows a little.
        let light = light_color::max(tt.get_light_color(level, x, y, z), light_color::pack(0, data / 2));
        self.use_light(light_color::glowing(light, data / 3));
        let t = &mut *self.t;
        t.normal(0.0, 1.0, 0.0);
        let pow = data as f32 / 15.0;
        let mut red = pow * 0.6 + 0.4;
        if data == 0 {
            red = 0.3;
        }
        let mut green = pow * pow * 0.7 - 0.5;
        let mut blue = pow * pow * 0.6 - 0.7;
        if green < 0.0 {
            green = 0.0;
        }
        if blue < 0.0 {
            blue = 0.0;
        }
        t.color_f(red, green, blue);
        let connect = red_stone_dust::should_connect_to;
        let mut w =
            connect(level, x - 1, y, z, 1) || !level.is_solid_tile(x - 1, y, z) && connect(level, x - 1, y - 1, z, -1);
        let mut e =
            connect(level, x + 1, y, z, 3) || !level.is_solid_tile(x + 1, y, z) && connect(level, x + 1, y - 1, z, -1);
        let mut n =
            connect(level, x, y, z - 1, 2) || !level.is_solid_tile(x, y, z - 1) && connect(level, x, y - 1, z - 1, -1);
        let mut s =
            connect(level, x, y, z + 1, 0) || !level.is_solid_tile(x, y, z + 1) && connect(level, x, y - 1, z + 1, -1);
        if !level.is_solid_tile(x, y + 1, z) {
            if level.is_solid_tile(x - 1, y, z) && connect(level, x - 1, y + 1, z, -1) {
                w = true;
            }
            if level.is_solid_tile(x + 1, y, z) && connect(level, x + 1, y + 1, z, -1) {
                e = true;
            }
            if level.is_solid_tile(x, y, z - 1) && connect(level, x, y + 1, z - 1, -1) {
                n = true;
            }
            if level.is_solid_tile(x, y, z + 1) && connect(level, x, y + 1, z + 1, -1) {
                s = true;
            }
        }

        let mut x0 = fl(x);
        let mut x1 = fl(x + 1);
        let mut o = fl(z);
        let mut z1 = fl(z + 1);
        let mut pic = 0;
        if (w || e) && !n && !s {
            pic = 1;
        }
        if (n || s) && !e && !w {
            pic = 2;
        }

        // Texel bounds of the part of the texture to draw; a crossing is cut back by 5 texels on unconnected sides.
        let mut u_lo = 0.0;
        let mut u_hi = F15_99;
        let mut v_lo = 0.0;
        let mut v_hi = F15_99;
        if pic == 0 && (e || n || s || w) {
            if !w {
                x0 += 0.3125;
                u_lo += 5.0;
            }
            if !e {
                x1 -= 0.3125;
                u_hi -= 5.0;
            }
            if !n {
                o += 0.3125;
                v_lo += 5.0;
            }
            if !s {
                z1 -= 0.3125;
                v_hi -= 5.0;
            }
        }

        let tex = if pic == 0 { cross } else { line };
        let overlay = if pic == 0 { cross_overlay } else { line_overlay };
        let mut u0 = tex.get_u(u_lo) as f64;
        let mut u1 = tex.get_u(u_hi) as f64;
        let mut v0 = tex.get_v(v_lo) as f64;
        let mut v1 = tex.get_v(v_hi) as f64;
        let mut ou0 = overlay.get_u(u_lo) as f64;
        let mut ou1 = overlay.get_u(u_hi) as f64;
        let mut ov0 = overlay.get_v(v_lo) as f64;
        let mut ov1 = overlay.get_v(v_hi) as f64;
        let (x0, x1, o, z1) = (x0 as f64, x1 as f64, o as f64, z1 as f64);
        let yd = (fl(y) + 0.015625) as f64;
        if pic != 2 {
            t.vertex_uv(x1, yd, z1, u1, v1);
            t.vertex_uv(x1, yd, o, u1, v0);
            t.vertex_uv(x0, yd, o, u0, v0);
            t.vertex_uv(x0, yd, z1, u0, v1);
            t.color_f(1.0, 1.0, 1.0);
            t.vertex_uv(x1, yd, z1, ou1, ov1);
            t.vertex_uv(x1, yd, o, ou1, ov0);
            t.vertex_uv(x0, yd, o, ou0, ov0);
            t.vertex_uv(x0, yd, z1, ou0, ov1);
        } else {
            t.vertex_uv(x1, yd, z1, u1, v1);
            t.vertex_uv(x1, yd, o, u0, v1);
            t.vertex_uv(x0, yd, o, u0, v0);
            t.vertex_uv(x0, yd, z1, u1, v0);
            t.color_f(1.0, 1.0, 1.0);
            t.vertex_uv(x1, yd, z1, ou1, ov1);
            t.vertex_uv(x1, yd, o, ou0, ov1);
            t.vertex_uv(x0, yd, o, ou0, ov0);
            t.vertex_uv(x0, yd, z1, ou1, ov0);
        }

        if !level.is_solid_tile(x, y + 1, z) {
            u0 = line.get_u(0.0) as f64;
            u1 = line.get_u(F15_99) as f64;
            v0 = line.get_v(0.0) as f64;
            v1 = line.get_v(F15_99) as f64;
            ou0 = line_overlay.get_u(0.0) as f64;
            ou1 = line_overlay.get_u(F15_99) as f64;
            ov0 = line_overlay.get_v(0.0) as f64;
            ov1 = line_overlay.get_v(F15_99) as f64;
            let top = (fl(y + 1) + 0.021875) as f64;
            let yd = y as f64;
            let (xd, zd) = (x as f64, z as f64);
            let (x1d, z1d) = ((x + 1) as f64, (z + 1) as f64);
            let dust_id = ids::RED_STONE_DUST;
            if level.is_solid_tile(x - 1, y, z) && level.get_tile(x - 1, y + 1, z) == dust_id {
                let xs = (fl(x) + 0.015625) as f64;
                t.normal(1.0, 0.0, 0.0);
                t.color_f(red, green, blue);
                t.vertex_uv(xs, top, z1d, u1, v0);
                t.vertex_uv(xs, yd, z1d, u0, v0);
                t.vertex_uv(xs, yd, zd, u0, v1);
                t.vertex_uv(xs, top, zd, u1, v1);
                t.color_f(1.0, 1.0, 1.0);
                t.vertex_uv(xs, top, z1d, ou1, ov0);
                t.vertex_uv(xs, yd, z1d, ou0, ov0);
                t.vertex_uv(xs, yd, zd, ou0, ov1);
                t.vertex_uv(xs, top, zd, ou1, ov1);
            }
            if level.is_solid_tile(x + 1, y, z) && level.get_tile(x + 1, y + 1, z) == dust_id {
                let xs = (fl(x + 1) - 0.015625) as f64;
                t.normal(-1.0, 0.0, 0.0);
                t.color_f(red, green, blue);
                t.vertex_uv(xs, yd, z1d, u0, v1);
                t.vertex_uv(xs, top, z1d, u1, v1);
                t.vertex_uv(xs, top, zd, u1, v0);
                t.vertex_uv(xs, yd, zd, u0, v0);
                t.color_f(1.0, 1.0, 1.0);
                t.vertex_uv(xs, yd, z1d, ou0, ov1);
                t.vertex_uv(xs, top, z1d, ou1, ov1);
                t.vertex_uv(xs, top, zd, ou1, ov0);
                t.vertex_uv(xs, yd, zd, ou0, ov0);
            }
            if level.is_solid_tile(x, y, z - 1) && level.get_tile(x, y + 1, z - 1) == dust_id {
                let zs = (fl(z) + 0.015625) as f64;
                t.normal(0.0, 0.0, 1.0);
                t.color_f(red, green, blue);
                t.vertex_uv(x1d, yd, zs, u0, v1);
                t.vertex_uv(x1d, top, zs, u1, v1);
                t.vertex_uv(xd, top, zs, u1, v0);
                t.vertex_uv(xd, yd, zs, u0, v0);
                t.color_f(1.0, 1.0, 1.0);
                t.vertex_uv(x1d, yd, zs, ou0, ov1);
                t.vertex_uv(x1d, top, zs, ou1, ov1);
                t.vertex_uv(xd, top, zs, ou1, ov0);
                t.vertex_uv(xd, yd, zs, ou0, ov0);
            }
            if level.is_solid_tile(x, y, z + 1) && level.get_tile(x, y + 1, z + 1) == dust_id {
                let zs = (fl(z + 1) - 0.015625) as f64;
                t.normal(0.0, 0.0, -1.0);
                t.color_f(red, green, blue);
                t.vertex_uv(x1d, top, zs, u1, v0);
                t.vertex_uv(x1d, yd, zs, u0, v0);
                t.vertex_uv(xd, yd, zs, u0, v1);
                t.vertex_uv(xd, top, zs, u1, v1);
                t.color_f(1.0, 1.0, 1.0);
                t.vertex_uv(x1d, top, zs, ou1, ov0);
                t.vertex_uv(x1d, yd, zs, ou0, ov0);
                t.vertex_uv(xd, yd, zs, ou0, ov1);
                t.vertex_uv(xd, top, zs, ou1, ov1);
            }
        }
        true
    }
}

impl BlockRenderer<'_> {
    /// `tesselateRailInWorld`: a rail, a sheet on the ground or up a slope, drawn from both sides.
    fn tesselate_rail_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let mut data = self.level.get_data(x, y, z);
        let tex = self.fixed_texture.unwrap_or_else(|| self.tex(tt.get_texture_data(0, data)));
        // `isStraightOnly`: the powered and detector rails.
        if tt.id() != ids::RAIL {
            data &= 7;
        }
        self.use_light(tt.get_light_color(self.level, x, y, z));
        self.t.color_f(1.0, 1.0, 1.0);
        let u0 = tex.get_u(0.0) as f64;
        let u1 = tex.get_u(F15_99) as f64;
        let v0 = tex.get_v(0.0) as f64;
        let v1 = tex.get_v(F15_99) as f64;
        let r = 0.0625f32;
        let mut x0 = fl(x + 1);
        let mut x1 = fl(x + 1);
        let mut x2 = fl(x);
        let mut x3 = fl(x);
        let mut z0 = fl(z);
        let mut z1 = fl(z + 1);
        let mut z2 = fl(z + 1);
        let mut z3 = fl(z);
        let mut y0 = fl(y) + r;
        let mut y1 = fl(y) + r;
        let mut y2 = fl(y) + r;
        let mut y3 = fl(y) + r;
        if data == 1 || data == 2 || data == 3 || data == 7 {
            x0 = fl(x + 1);
            x3 = x0;
            x1 = fl(x);
            x2 = x1;
            z0 = fl(z + 1);
            z1 = z0;
            z2 = fl(z);
            z3 = z2;
        } else if data == 8 {
            x0 = fl(x);
            x1 = x0;
            x2 = fl(x + 1);
            x3 = x2;
            z0 = fl(z + 1);
            z3 = z0;
            z1 = fl(z);
            z2 = z1;
        } else if data == 9 {
            x0 = fl(x);
            x3 = x0;
            x1 = fl(x + 1);
            x2 = x1;
            z0 = fl(z);
            z1 = z0;
            z2 = fl(z + 1);
            z3 = z2;
        }
        if data == 2 || data == 4 {
            y0 += 1.0;
            y3 += 1.0;
        } else if data == 3 || data == 5 {
            y1 += 1.0;
            y2 += 1.0;
        }

        let p = |a: f32, b: f32, c: f32| [a as f64, b as f64, c as f64];
        let (c0, c1, c2, c3) = (p(x0, y0, z0), p(x1, y1, z1), p(x2, y2, z2), p(x3, y3, z3));
        // Both sides of the sheet are lit as its upper side.
        self.quad_normal(c3[0], c3[1], c3[2], c2[0], c2[1], c2[2], c1[0], c1[1], c1[2]);
        let t = &mut *self.t;
        t.vertex_uv(c0[0], c0[1], c0[2], u1, v0);
        t.vertex_uv(c1[0], c1[1], c1[2], u1, v1);
        t.vertex_uv(c2[0], c2[1], c2[2], u0, v1);
        t.vertex_uv(c3[0], c3[1], c3[2], u0, v0);
        t.vertex_uv(c3[0], c3[1], c3[2], u0, v0);
        t.vertex_uv(c2[0], c2[1], c2[2], u0, v1);
        t.vertex_uv(c1[0], c1[1], c1[2], u1, v1);
        t.vertex_uv(c0[0], c0[1], c0[2], u1, v0);
        true
    }

    /// `tesselateLadderInWorld`: a ladder flat against the wall it hangs on.
    fn tesselate_ladder_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let tex = self.fixed_texture.unwrap_or_else(|| self.tex(tt.get_texture(0)));
        self.use_light(tt.get_light_color(self.level, x, y, z));
        self.t.color_f(1.0, 1.0, 1.0);
        let u0 = tex.get_u(0.0) as f64;
        let u1 = tex.get_u(F15_99) as f64;
        let v0 = tex.get_v(0.0) as f64;
        let v1 = tex.get_v(F15_99) as f64;
        let face = self.level.get_data(x, y, z);
        self.face_normal(face);
        let o = 0.0f32;
        let r = 0.05f32;
        let d = |v: f32| v as f64;
        let t = &mut *self.t;
        if face == 5 {
            let xr = d(fl(x) + r);
            t.vertex_uv(xr, d(fl(y + 1) + o), d(fl(z + 1) + o), u0, v0);
            t.vertex_uv(xr, d(fl(y) - o), d(fl(z + 1) + o), u0, v1);
            t.vertex_uv(xr, d(fl(y) - o), d(fl(z) - o), u1, v1);
            t.vertex_uv(xr, d(fl(y + 1) + o), d(fl(z) - o), u1, v0);
        }
        if face == 4 {
            let xr = d(fl(x + 1) - r);
            t.vertex_uv(xr, d(fl(y) - o), d(fl(z + 1) + o), u1, v1);
            t.vertex_uv(xr, d(fl(y + 1) + o), d(fl(z + 1) + o), u1, v0);
            t.vertex_uv(xr, d(fl(y + 1) + o), d(fl(z) - o), u0, v0);
            t.vertex_uv(xr, d(fl(y) - o), d(fl(z) - o), u0, v1);
        }
        if face == 3 {
            let zr = d(fl(z) + r);
            t.vertex_uv(d(fl(x + 1) + o), d(fl(y) - o), zr, u1, v1);
            t.vertex_uv(d(fl(x + 1) + o), d(fl(y + 1) + o), zr, u1, v0);
            t.vertex_uv(d(fl(x) - o), d(fl(y + 1) + o), zr, u0, v0);
            t.vertex_uv(d(fl(x) - o), d(fl(y) - o), zr, u0, v1);
        }
        if face == 2 {
            let zr = d(fl(z + 1) - r);
            t.vertex_uv(d(fl(x + 1) + o), d(fl(y + 1) + o), zr, u0, v0);
            t.vertex_uv(d(fl(x + 1) + o), d(fl(y) - o), zr, u0, v1);
            t.vertex_uv(d(fl(x) - o), d(fl(y) - o), zr, u1, v1);
            t.vertex_uv(d(fl(x) - o), d(fl(y + 1) + o), zr, u1, v0);
        }
        true
    }

    /// `tesselateCrossInWorld`: a plant, two crossed sheets; tall grass moved about its place by a hash of where it is.
    fn tesselate_cross_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let light = tt.get_light_color(self.level, x, y, z);
        self.use_light(light_color::glowing(light, tt.props().light_emission));
        let (r, g, b) = self.rgb(tt.get_color_at(self.level, x, y, z));
        self.t.color_f(r, g, b);
        let mut xt = x as f64;
        let mut yt = y as f64;
        let mut zt = z as f64;
        // By id, as Java did: a chunk built on another thread drew with a copy of the block.
        if tt.id() == ids::TALLGRASS {
            let mut seed = (x.wrapping_mul(3129871) as i64) ^ (z as i64).wrapping_mul(116129781) ^ y as i64;
            seed = seed.wrapping_mul(seed).wrapping_mul(42317861).wrapping_add(seed.wrapping_mul(11));
            xt += (((seed >> 16 & 15) as f32 / 15.0) as f64 - 0.5) * 0.5;
            yt += (((seed >> 20 & 15) as f32 / 15.0) as f64 - 1.0) * 0.2;
            zt += (((seed >> 24 & 15) as f32 / 15.0) as f64 - 0.5) * 0.5;
        }
        let data = self.level.get_data(x, y, z);
        self.tesselate_cross_texture(tt, data, xt, yt, zt);
        true
    }

    /// `tesselateRowInWorld`: crops, four sheets in a hash sign, a little sunk.
    fn tesselate_row_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        self.use_light(tt.get_light_color(self.level, x, y, z));
        self.t.color_f(1.0, 1.0, 1.0);
        let data = self.level.get_data(x, y, z);
        self.tesselate_row_texture(tt, data, x as f64, (fl(y) - 0.0625) as f64, z as f64);
        true
    }

    /// `tesselateTorch`: a torch leaning by `xxa`, `zza`: its flame's top and four sides.
    pub fn tesselate_torch(&mut self, tt: &dyn Block, mut x: f64, y: f64, mut z: f64, xxa: f64, zza: f64) {
        let tex = self.fixed_texture.unwrap_or_else(|| self.tex(tt.get_texture(0)));
        let u0 = tex.get_u(0.0) as f64;
        let u1 = tex.get_u(F15_99) as f64;
        let v0 = tex.get_v(0.0) as f64;
        let v1 = tex.get_v(F15_99) as f64;
        let uc0 = tex.get_u(7.0) as f64;
        let vc0 = tex.get_v(6.0) as f64;
        let uc1 = tex.get_u(9.0) as f64;
        let vc1 = tex.get_v(8.0) as f64;
        x += 0.5;
        z += 0.5;
        let x0 = x - 0.5;
        let x1 = x + 0.5;
        let z0 = z - 0.5;
        let z1 = z + 0.5;
        let r = 0.0625;
        let h = 0.625;
        let t = &mut *self.t;
        t.vertex_uv(x + xxa * (1.0 - h) - r, y + h, z + zza * (1.0 - h) - r, uc0, vc0);
        t.vertex_uv(x + xxa * (1.0 - h) - r, y + h, z + zza * (1.0 - h) + r, uc0, vc1);
        t.vertex_uv(x + xxa * (1.0 - h) + r, y + h, z + zza * (1.0 - h) + r, uc1, vc1);
        t.vertex_uv(x + xxa * (1.0 - h) + r, y + h, z + zza * (1.0 - h) - r, uc1, vc0);
        t.vertex_uv(x - r, y + 1.0, z0, u0, v0);
        t.vertex_uv(x - r + xxa, y + 0.0, z0 + zza, u0, v1);
        t.vertex_uv(x - r + xxa, y + 0.0, z1 + zza, u1, v1);
        t.vertex_uv(x - r, y + 1.0, z1, u1, v0);
        t.vertex_uv(x + r, y + 1.0, z1, u0, v0);
        t.vertex_uv(x + xxa + r, y + 0.0, z1 + zza, u0, v1);
        t.vertex_uv(x + xxa + r, y + 0.0, z0 + zza, u1, v1);
        t.vertex_uv(x + r, y + 1.0, z0, u1, v0);
        t.vertex_uv(x0, y + 1.0, z + r, u0, v0);
        t.vertex_uv(x0 + xxa, y + 0.0, z + r + zza, u0, v1);
        t.vertex_uv(x1 + xxa, y + 0.0, z + r + zza, u1, v1);
        t.vertex_uv(x1, y + 1.0, z + r, u1, v0);
        t.vertex_uv(x1, y + 1.0, z - r, u0, v0);
        t.vertex_uv(x1 + xxa, y + 0.0, z - r + zza, u0, v1);
        t.vertex_uv(x0 + xxa, y + 0.0, z - r + zza, u1, v1);
        t.vertex_uv(x0, y + 1.0, z - r, u1, v0);
    }

    /// `tesselateCrossTexture`: two sheets crossed corner to corner, each drawn from both sides.
    pub fn tesselate_cross_texture(&mut self, tt: &dyn Block, data: i32, x: f64, y: f64, z: f64) {
        let tex = self.fixed_texture.unwrap_or_else(|| self.tex(self.texture_data(tt, 0, data)));
        let u0 = tex.get_u(0.0) as f64;
        let u1 = tex.get_u(F15_99) as f64;
        let v0 = tex.get_v(0.0) as f64;
        let v1 = tex.get_v(F15_99) as f64;
        let k = 0.45f32 as f64;
        let x0 = x + 0.5 - k;
        let x1 = x + 0.5 + k;
        let z0 = z + 0.5 - k;
        let z1 = z + 0.5 + k;
        let t = &mut *self.t;
        t.vertex_uv(x0, y + 1.0, z0, u0, v0);
        t.vertex_uv(x0, y + 0.0, z0, u0, v1);
        t.vertex_uv(x1, y + 0.0, z1, u1, v1);
        t.vertex_uv(x1, y + 1.0, z1, u1, v0);
        t.vertex_uv(x1, y + 1.0, z1, u0, v0);
        t.vertex_uv(x1, y + 0.0, z1, u0, v1);
        t.vertex_uv(x0, y + 0.0, z0, u1, v1);
        t.vertex_uv(x0, y + 1.0, z0, u1, v0);
        t.vertex_uv(x0, y + 1.0, z1, u0, v0);
        t.vertex_uv(x0, y + 0.0, z1, u0, v1);
        t.vertex_uv(x1, y + 0.0, z0, u1, v1);
        t.vertex_uv(x1, y + 1.0, z0, u1, v0);
        t.vertex_uv(x1, y + 1.0, z0, u0, v0);
        t.vertex_uv(x1, y + 0.0, z0, u0, v1);
        t.vertex_uv(x0, y + 0.0, z1, u1, v1);
        t.vertex_uv(x0, y + 1.0, z1, u1, v0);
    }

    /// `tesselateRowTexture`: four sheets in a hash sign, each drawn from both sides.
    pub fn tesselate_row_texture(&mut self, tt: &dyn Block, data: i32, x: f64, y: f64, z: f64) {
        let tex = self.fixed_texture.unwrap_or_else(|| self.tex(self.texture_data(tt, 0, data)));
        let u0 = tex.get_u(0.0) as f64;
        let u1 = tex.get_u(F15_99) as f64;
        let v0 = tex.get_v(0.0) as f64;
        let v1 = tex.get_v(F15_99) as f64;
        let mut x0 = x + 0.5 - 0.25;
        let mut x1 = x + 0.5 + 0.25;
        let mut z0 = z + 0.5 - 0.5;
        let mut z1 = z + 0.5 + 0.5;
        let t = &mut *self.t;
        t.vertex_uv(x0, y + 1.0, z0, u0, v0);
        t.vertex_uv(x0, y + 0.0, z0, u0, v1);
        t.vertex_uv(x0, y + 0.0, z1, u1, v1);
        t.vertex_uv(x0, y + 1.0, z1, u1, v0);
        t.vertex_uv(x0, y + 1.0, z1, u0, v0);
        t.vertex_uv(x0, y + 0.0, z1, u0, v1);
        t.vertex_uv(x0, y + 0.0, z0, u1, v1);
        t.vertex_uv(x0, y + 1.0, z0, u1, v0);
        t.vertex_uv(x1, y + 1.0, z1, u0, v0);
        t.vertex_uv(x1, y + 0.0, z1, u0, v1);
        t.vertex_uv(x1, y + 0.0, z0, u1, v1);
        t.vertex_uv(x1, y + 1.0, z0, u1, v0);
        t.vertex_uv(x1, y + 1.0, z0, u0, v0);
        t.vertex_uv(x1, y + 0.0, z0, u0, v1);
        t.vertex_uv(x1, y + 0.0, z1, u1, v1);
        t.vertex_uv(x1, y + 1.0, z1, u1, v0);
        x0 = x + 0.5 - 0.5;
        x1 = x + 0.5 + 0.5;
        z0 = z + 0.5 - 0.25;
        z1 = z + 0.5 + 0.25;
        t.vertex_uv(x0, y + 1.0, z0, u0, v0);
        t.vertex_uv(x0, y + 0.0, z0, u0, v1);
        t.vertex_uv(x1, y + 0.0, z0, u1, v1);
        t.vertex_uv(x1, y + 1.0, z0, u1, v0);
        t.vertex_uv(x1, y + 1.0, z0, u0, v0);
        t.vertex_uv(x1, y + 0.0, z0, u0, v1);
        t.vertex_uv(x0, y + 0.0, z0, u1, v1);
        t.vertex_uv(x0, y + 1.0, z0, u1, v0);
        t.vertex_uv(x1, y + 1.0, z1, u0, v0);
        t.vertex_uv(x1, y + 0.0, z1, u0, v1);
        t.vertex_uv(x0, y + 0.0, z1, u1, v1);
        t.vertex_uv(x0, y + 1.0, z1, u1, v0);
        t.vertex_uv(x0, y + 1.0, z1, u0, v0);
        t.vertex_uv(x0, y + 0.0, z1, u0, v1);
        t.vertex_uv(x1, y + 0.0, z1, u1, v1);
        t.vertex_uv(x1, y + 1.0, z1, u1, v0);
    }
}

impl BlockRenderer<'_> {
    /// `tesselateWaterInWorld`: water and lava, their surface sloped to the heights at its corners and its texture
    /// turned downstream, and the sides that can be seen.
    fn tesselate_water_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let col = tt.get_color_at(self.level, x, y, z);
        let r = (col >> 16 & 0xFF) as f32 / 255.0;
        let g = (col >> 8 & 0xFF) as f32 / 255.0;
        let b = (col & 0xFF) as f32 / 255.0;
        let up = self.should_render_face(tt, x, y + 1, z, 1);
        let down = self.should_render_face(tt, x, y - 1, z, 0);
        let dirs = [
            self.should_render_face(tt, x, y, z - 1, 2),
            self.should_render_face(tt, x, y, z + 1, 3),
            self.should_render_face(tt, x - 1, y, z, 4),
            self.should_render_face(tt, x + 1, y, z, 5),
        ];
        if !up && !down && !dirs[0] && !dirs[1] && !dirs[2] && !dirs[3] {
            return false;
        }

        let mut changed = false;
        // Lava shines by itself.
        let glow = tt.props().light_emission;
        let m = tt.material();
        let data = self.level.get_data(x, y, z);
        let h0 = self.get_water_height(x, y, z, m);
        let h1 = self.get_water_height(x, y, z + 1, m);
        let h2 = self.get_water_height(x + 1, y, z + 1, m);
        let h3 = self.get_water_height(x + 1, y, z, m);
        if self.no_culling || up {
            changed = true;
            let mut tex = self.tex(tt.get_texture_data(1, data));
            let mut angle = liquid::get_slope_angle(self.level, x, y, z, m) as f32;
            let mut radius = 8.0f32;
            if angle > -999.0 {
                // The flowing texture spans two blocks: show a one-block window at its centre, turned downstream.
                tex = self.tex(tt.get_texture_data(2, data));
                radius = 8.0 / LIQUID_FLOW_SPAN;
            }
            if angle < -999.0 {
                angle = 0.0;
            }
            let s = (mth::sin(angle) * radius) as f64;
            let c = (mth::cos(angle) * radius) as f64;
            let light = tt.get_light_color(self.level, x, y, z);
            self.use_light(light_color::glowing(light, glow));
            self.t.color_f(r, g, b);
            // The surface leans with the flow: its normal follows the heights at its corners.
            let dx = (h2 + h3 - h0 - h1) * 0.5;
            let dz = (h1 + h2 - h0 - h3) * 0.5;
            let len = mth::sqrt(dx * dx + 1.0 + dz * dz);
            self.t.normal(-dx / len, 1.0 / len, -dz / len);
            let yd = |h: f32| (fl(y) + h) as f64;
            let (xd, zd, x1d, z1d) = (x as f64, z as f64, (x + 1) as f64, (z + 1) as f64);
            let t = &mut *self.t;
            t.vertex_uv(xd, yd(h0), zd, tex.get_u(8.0 - c - s) as f64, tex.get_v(8.0 - c + s) as f64);
            t.vertex_uv(xd, yd(h1), z1d, tex.get_u(8.0 - c + s) as f64, tex.get_v(8.0 + c + s) as f64);
            t.vertex_uv(x1d, yd(h2), z1d, tex.get_u(8.0 + c + s) as f64, tex.get_v(8.0 + c - s) as f64);
            t.vertex_uv(x1d, yd(h3), zd, tex.get_u(8.0 + c - s) as f64, tex.get_v(8.0 - c - s) as f64);
        }

        if self.no_culling || down {
            let light = tt.get_light_color(self.level, x, y - 1, z);
            self.use_light(light_color::glowing(light, glow));
            self.t.color_f(1.0, 1.0, 1.0);
            let tex = self.tex(tt.get_texture(0));
            self.render_face_up(x as f64, y as f64, z as f64, tex);
            changed = true;
        }

        for face in 0..4 {
            let mut xt = x;
            let yt = y;
            let mut zt = z;
            if face == 0 {
                zt -= 1;
            }
            if face == 1 {
                zt += 1;
            }
            if face == 2 {
                xt -= 1;
            }
            if face == 3 {
                xt += 1;
            }
            let tex = self.tex(tt.get_texture_data(face + 2, data));
            if self.no_culling || dirs[face as usize] {
                let (hh0, hh1, x0, x1, z0, z1) = match face {
                    0 => (h0, h3, fl(x), fl(x + 1), fl(z), fl(z)),
                    1 => (h2, h1, fl(x + 1), fl(x), fl(z + 1), fl(z + 1)),
                    2 => (h1, h0, fl(x), fl(x), fl(z + 1), fl(z)),
                    _ => (h3, h2, fl(x + 1), fl(x + 1), fl(z), fl(z + 1)),
                };
                changed = true;
                // Sides show one block's worth (the top left corner) of the two-block flowing texture.
                let scale = 1.0 / LIQUID_FLOW_SPAN as f64;
                let u0 = tex.get_u(0.0) as f64;
                let u1 = tex.get_u((16.0 - 0.01) * scale) as f64;
                let v01 = tex.get_v(((1.0 - hh0) * 16.0) as f64 * scale) as f64;
                let v02 = tex.get_v(((1.0 - hh1) * 16.0) as f64 * scale) as f64;
                let v1 = tex.get_v((16.0 - 0.01) * scale) as f64;
                let light = tt.get_light_color(self.level, xt, yt, zt);
                self.use_light(light_color::glowing(light, glow));
                self.face_normal(face + 2);
                let t = &mut *self.t;
                t.color_f(r, g, b);
                let (x0, x1, z0, z1) = (x0 as f64, x1 as f64, z0 as f64, z1 as f64);
                t.vertex_uv(x0, (fl(y) + hh0) as f64, z0, u0, v01);
                t.vertex_uv(x1, (fl(y) + hh1) as f64, z1, u1, v02);
                t.vertex_uv(x1, y as f64, z1, u1, v1);
                t.vertex_uv(x0, y as f64, z0, u0, v1);
            }
        }
        changed
    }

    /// `getWaterHeight`: how high a liquid's surface stands at a corner of its place, from the four places that meet
    /// there.
    fn get_water_height(&self, x: i32, y: i32, z: i32, m: &Material) -> f32 {
        let mut count = 0;
        let mut h = 0.0f32;
        for i in 0..4 {
            let xx = x - (i & 1);
            let zz = z - (i >> 1 & 1);
            if std::ptr::eq(self.level.get_material(xx, y + 1, zz), m) {
                return 1.0;
            }
            let tm = self.level.get_material(xx, y, zz);
            if std::ptr::eq(tm, m) {
                let d = self.level.get_data(xx, y, zz);
                if d >= 8 || d == 0 {
                    h += liquid::get_height(d) * 10.0;
                    count += 10;
                }
                h += liquid::get_height(d);
                count += 1;
            } else if !tm.is_solid() {
                h += 1.0;
                count += 1;
            }
        }
        1.0 - h / count as f32
    }

    /// `tesselateCactusInWorld`: a cactus, its sides set in from the edge of its place.
    fn tesselate_cactus_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let (r, g, b) = self.rgb(tt.get_color_at(self.level, x, y, z));
        self.tesselate_cactus_in_world_rgb(tt, x, y, z, r, g, b)
    }

    #[allow(clippy::too_many_arguments)]
    fn tesselate_cactus_in_world_rgb(
        &mut self,
        tt: &dyn Block,
        x: i32,
        y: i32,
        z: i32,
        r: f32,
        g: f32,
        b: f32,
    ) -> bool {
        let mut changed = false;
        self.t.color_f(r, g, b);
        let s = 0.0625f32;
        let center_light = tt.get_light_color(self.level, x, y, z);
        let (xd, yd, zd) = (x as f64, y as f64, z as f64);
        if self.no_culling || self.should_render_face(tt, x, y - 1, z, 0) {
            self.use_light(tt.get_light_color(self.level, x, y - 1, z));
            let tex = self.tex(self.texture_at(tt, x, y, z, 0));
            self.render_face_up(xd, yd, zd, tex);
            changed = true;
        }
        if self.no_culling || self.should_render_face(tt, x, y + 1, z, 1) {
            let mut light = tt.get_light_color(self.level, x, y + 1, z);
            if self.shape.y1 != 1.0 && !tt.material().is_liquid() {
                light = center_light;
            }
            self.use_light(light);
            let tex = self.tex(self.texture_at(tt, x, y, z, 1));
            self.render_face_down(xd, yd, zd, tex);
            changed = true;
        }
        if self.no_culling || self.should_render_face(tt, x, y, z - 1, 2) {
            let mut light = tt.get_light_color(self.level, x, y, z - 1);
            if self.shape.z0 > 0.0 {
                light = center_light;
            }
            self.use_light(light);
            self.t.add_offset(0.0, 0.0, s);
            let tex = self.tex(self.texture_at(tt, x, y, z, 2));
            self.render_north(xd, yd, zd, tex);
            self.t.add_offset(0.0, 0.0, -s);
            changed = true;
        }
        if self.no_culling || self.should_render_face(tt, x, y, z + 1, 3) {
            let mut light = tt.get_light_color(self.level, x, y, z + 1);
            if self.shape.z1 < 1.0 {
                light = center_light;
            }
            self.use_light(light);
            self.t.add_offset(0.0, 0.0, -s);
            let tex = self.tex(self.texture_at(tt, x, y, z, 3));
            self.render_south(xd, yd, zd, tex);
            self.t.add_offset(0.0, 0.0, s);
            changed = true;
        }
        if self.no_culling || self.should_render_face(tt, x - 1, y, z, 4) {
            let mut light = tt.get_light_color(self.level, x - 1, y, z);
            if self.shape.x0 > 0.0 {
                light = center_light;
            }
            self.use_light(light);
            self.t.add_offset(s, 0.0, 0.0);
            let tex = self.tex(self.texture_at(tt, x, y, z, 4));
            self.render_west(xd, yd, zd, tex);
            self.t.add_offset(-s, 0.0, 0.0);
            changed = true;
        }
        if self.no_culling || self.should_render_face(tt, x + 1, y, z, 5) {
            let mut light = tt.get_light_color(self.level, x + 1, y, z);
            if self.shape.x1 < 1.0 {
                light = center_light;
            }
            self.use_light(light);
            self.t.add_offset(-s, 0.0, 0.0);
            let tex = self.tex(self.texture_at(tt, x, y, z, 5));
            self.render_east(xd, yd, zd, tex);
            self.t.add_offset(s, 0.0, 0.0);
            changed = true;
        }
        changed
    }

    /// `tesselateFenceInWorld`: a post, and two rails toward each fence beside it.
    fn tesselate_fence_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let mut a = 0.375f32;
        let mut b = 0.625f32;
        self.shape = shape(a, 0.0, a, b, 1.0, b);
        self.tesselate_block_in_world(tt, x, y, z);
        let id = tt.id();
        let mut vertical = false;
        let mut horizontal = false;
        if self.level.get_tile(x - 1, y, z) == id || self.level.get_tile(x + 1, y, z) == id {
            vertical = true;
        }
        if self.level.get_tile(x, y, z - 1) == id || self.level.get_tile(x, y, z + 1) == id {
            horizontal = true;
        }
        let l = self.level.get_tile(x - 1, y, z) == id;
        let r = self.level.get_tile(x + 1, y, z) == id;
        let u = self.level.get_tile(x, y, z - 1) == id;
        let d = self.level.get_tile(x, y, z + 1) == id;
        if !vertical && !horizontal {
            vertical = true;
        }
        a = 0.4375;
        b = 0.5625;
        let mut h0 = 0.75f32;
        let mut h1 = 0.9375f32;
        let x0 = if l { 0.0 } else { a };
        let x1 = if r { 1.0 } else { b };
        let z0 = if u { 0.0 } else { a };
        let z1 = if d { 1.0 } else { b };
        for _ in 0..2 {
            if vertical {
                self.shape = shape(x0, h0, a, x1, h1, b);
                self.tesselate_block_in_world(tt, x, y, z);
            }
            if horizontal {
                self.shape = shape(a, h0, z0, b, h1, z1);
                self.tesselate_block_in_world(tt, x, y, z);
            }
            h0 = 0.375;
            h1 = 0.5625;
        }
        self.shape = FULL;
        true
    }

    /// `tesselateStairsInWorld`: two boxes, a slab and the step on it.
    fn tesselate_stairs_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let mut changed = false;
        let dir = self.level.get_data(x, y, z);
        let parts = match dir {
            0 => Some((shape(0.0, 0.0, 0.0, 0.5, 0.5, 1.0), shape(0.5, 0.0, 0.0, 1.0, 1.0, 1.0))),
            1 => Some((shape(0.0, 0.0, 0.0, 0.5, 1.0, 1.0), shape(0.5, 0.0, 0.0, 1.0, 0.5, 1.0))),
            2 => Some((shape(0.0, 0.0, 0.0, 1.0, 0.5, 0.5), shape(0.0, 0.0, 0.5, 1.0, 1.0, 1.0))),
            3 => Some((shape(0.0, 0.0, 0.0, 1.0, 1.0, 0.5), shape(0.0, 0.0, 0.5, 1.0, 0.5, 1.0))),
            _ => None,
        };
        if let Some((first, second)) = parts {
            self.shape = first;
            self.tesselate_block_in_world(tt, x, y, z);
            self.shape = second;
            self.tesselate_block_in_world(tt, x, y, z);
            changed = true;
        }
        self.shape = FULL;
        changed
    }

    /// `tesselateDoorInWorld`: every face of the door's shape, each in the light it faces.
    fn tesselate_door_in_world(&mut self, tt: &dyn Block, x: i32, y: i32, z: i32) -> bool {
        let center_light = tt.get_light_color(self.level, x, y, z);
        self.t.color_f(1.0, 1.0, 1.0);
        for face in 0..6 {
            let n = FACE_NORMAL[face as usize];
            let light = if self.on_edge(face) {
                tt.get_light_color(self.level, x + n[0], y + n[1], z + n[2])
            } else {
                center_light
            };
            self.use_light(light);
            let tex = self.tex(self.texture_at(tt, x, y, z, face));
            self.render_face(face, x as f64, y as f64, z as f64, tex);
        }
        true
    }
}

impl<'a> BlockRenderer<'a> {
    /// `renderFalling`: draws a falling block (sand, gravel) round the origin, its lowest corner at x, y, z in the
    /// world, as the mesh draws the block placed in the world: every corner of every face in the light the mesh gives
    /// it there, with its ambient occlusion. Between places, the light of each corner is the light it would have in each
    /// place the block overlaps, weighed by how much of the block is in it. The places round it are lit as they would be
    /// with the falling blocks as blocks where they are (`cover`). Java began and ended the tesselator itself; this
    /// begins it, and the caller draws what it holds.
    pub fn render_falling(&mut self, tt: &dyn Block, x: f64, y: f64, z: f64, cover: Option<&'a dyn FallingCover>) {
        self.cover = cover;
        // Java drew with the shape the block was last given, which for a falling block is always its own.
        self.shape = tt.get_default_shape();
        let smooth = self.settings.smooth;
        let bx = mth::floor_f64(x);
        let by = mth::floor_f64(y);
        let bz = mth::floor_f64(z);
        let fx = (x - bx as f64) as f32;
        let fy = (y - by as f64) as f32;
        let fz = (z - bz as f64) as f32;
        self.falling_light = [0.0; 6 * 4 * 4];
        let mut total = 0.0f32;

        for place in 0..8 {
            let w = (if (place & 1) == 0 { 1.0 - fx } else { fx })
                * (if (place & 2) == 0 { 1.0 - fy } else { fy })
                * (if (place & 4) == 0 { 1.0 - fz } else { fz });
            if w <= 1.0E-4 {
                continue;
            }
            let px = bx + (place & 1);
            let py = by + (place >> 1 & 1);
            let pz = bz + (place >> 2 & 1);
            total += w;
            for face in 0..6 {
                if smooth {
                    self.light_corners(tt, px, py, pz, face);
                } else {
                    // Flat lighting, as the mesh draws it without smooth lighting: the face in the light in front of it.
                    let n = FACE_NORMAL[face as usize];
                    let light = if self.on_edge(face) {
                        self.light_at(tt, px + n[0], py + n[1], pz + n[2])
                    } else {
                        self.light_at(tt, px, py, pz)
                    };
                    let light = light_color::glowing(light, tt.get_glow(self.level, px, py, pz, face));
                    self.light1 = light;
                    self.light2 = light;
                    self.light3 = light;
                    self.light4 = light;
                }
                let at = face as usize * 16;
                light_color::add_to(&mut self.falling_light, at, self.light1, w);
                light_color::add_to(&mut self.falling_light, at + 4, self.light2, w);
                light_color::add_to(&mut self.falling_light, at + 8, self.light3, w);
                light_color::add_to(&mut self.falling_light, at + 12, self.light4, w);
            }
        }

        self.cover = None;
        let (r, g, b) = self.rgb(tt.get_color_at(self.level, bx, by, bz));
        self.t.begin();
        self.t.color_f(r, g, b);
        self.apply_ao = true;
        for face in 0..6 {
            let at = face as usize * 16;
            self.light1 = light_color::average(&self.falling_light, at, total);
            self.light2 = light_color::average(&self.falling_light, at + 4, total);
            self.light3 = light_color::average(&self.falling_light, at + 8, total);
            self.light4 = light_color::average(&self.falling_light, at + 12, total);
            let tex = self.tex(tt.get_texture(face));
            self.render_face(face, -0.5, -0.5, -0.5, tex);
        }
        self.apply_ao = false;
    }

    /// `renderTile`: draws a block as an item (in a menu, in the hand, dropped, in a minecart), centred on the origin.
    /// `world_light` is `WorldLight.getLight()` while `WorldLight` is on: in the world a block that gives off light
    /// shines by itself, on the faces that do. Begins the tesselator when it draws; the caller then draws what it holds,
    /// as [`TileDraw`] says.
    pub fn render_tile(&mut self, tile: &dyn Block, data: i32, world_light: Option<i32>) -> TileDraw {
        let color = if self.use_color {
            let col = tile.get_color(data);
            Some([(col >> 16 & 0xFF) as f32 / 255.0, (col >> 8 & 0xFF) as f32 / 255.0, (col & 0xFF) as f32 / 255.0])
        } else {
            None
        };
        self.item_light = match world_light {
            Some(light) if tile.props().light_emission > 0 => light,
            _ => -1,
        };
        let shape_kind = tile.get_render_shape();
        if shape_kind == 1 || shape_kind == 6 || shape_kind == 2 {
            // Plants, crops and torches are lit from all round, as in the world.
            self.t.begin();
            self.t.normal(0.0, 0.0, 0.0);
            if self.item_light != -1 {
                self.t.tex2(light_color::glowing(self.item_light, tile.get_item_glow(0, data)));
            }
            if shape_kind == 1 {
                self.tesselate_cross_texture(tile, data, -0.5, -0.5, -0.5);
            } else if shape_kind == 6 {
                self.tesselate_row_texture(tile, data, -0.5, -0.5, -0.5);
            } else {
                self.tesselate_torch(tile, -0.5, -0.5, -0.5, 0.0, 0.0);
            }
            TileDraw { color, translate: false, begun: true }
        } else if Self::can_render(shape_kind) {
            self.t.begin();
            if shape_kind == 13 {
                // The cactus's sides are set in from the edge of its place.
                self.shape = tile.get_default_shape();
                let s = 0.0625f32;
                let tex = |r: &Self, face| r.tex(r.texture_data(tile, face, data));
                let t0 = tex(self, 0);
                self.render_face_up(0.0, 0.0, 0.0, t0);
                let t1 = tex(self, 1);
                self.render_face_down(0.0, 0.0, 0.0, t1);
                self.t.add_offset(0.0, 0.0, s);
                let t2 = tex(self, 2);
                self.render_north(0.0, 0.0, 0.0, t2);
                self.t.add_offset(0.0, 0.0, -s * 2.0);
                let t3 = tex(self, 3);
                self.render_south(0.0, 0.0, 0.0, t3);
                self.t.add_offset(s, 0.0, s);
                let t4 = tex(self, 4);
                self.render_west(0.0, 0.0, 0.0, t4);
                self.t.add_offset(-s * 2.0, 0.0, 0.0);
                let t5 = tex(self, 5);
                self.render_east(0.0, 0.0, 0.0, t5);
                self.t.add_offset(s, 0.0, 0.0);
            } else if shape_kind == 10 {
                // Stairs: a full-width slab and the step on it.
                self.shape = shape(0.0, 0.0, 0.0, 1.0, 1.0, 0.5);
                self.render_item_faces(tile, data);
                self.shape = shape(0.0, 0.0, 0.5, 1.0, 0.5, 1.0);
                self.render_item_faces(tile, data);
                self.shape = FULL;
            } else if shape_kind == 11 {
                // A fence: two posts and the two rails between them.
                let mut w = 0.125f32;
                self.shape = shape(0.5 - w, 0.0, 0.0, 0.5 + w, 1.0, w * 2.0);
                self.render_item_faces(tile, data);
                self.shape = shape(0.5 - w, 0.0, 1.0 - w * 2.0, 0.5 + w, 1.0, 1.0);
                self.render_item_faces(tile, data);
                w = 0.0625;
                self.shape = shape(0.5 - w, 1.0 - w * 3.0, -w * 2.0, 0.5 + w, 1.0 - w, 1.0 + w * 2.0);
                self.render_item_faces(tile, data);
                self.shape = shape(0.5 - w, 0.5 - w * 3.0, -w * 2.0, 0.5 + w, 0.5 - w, 1.0 + w * 2.0);
                self.render_item_faces(tile, data);
                self.shape = FULL;
            } else {
                // A piston is shown facing up.
                self.shape = tile.get_default_shape();
                self.render_item_faces(tile, if shape_kind == 16 { 1 } else { data });
            }
            TileDraw { color, translate: true, begun: true }
        } else {
            TileDraw { color, translate: false, begun: false }
        }
    }

    /// `renderItemFaces`: the six faces of the shape with the textures of an item of this data.
    fn render_item_faces(&mut self, tile: &dyn Block, data: i32) {
        for face in 0..6 {
            if self.item_light != -1 {
                self.t.tex2(light_color::glowing(self.item_light, tile.get_item_glow(face, data)));
            }
            let tex = self.tex(self.texture_data(tile, face, data));
            self.render_face(face, 0.0, 0.0, 0.0, tex);
        }
    }
}
