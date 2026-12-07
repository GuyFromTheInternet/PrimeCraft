//! `client.renderer.terrain.TerrainSection`: one section of the terrain renderer's grid: 16 blocks cubed of the world
//! round the camera, where its meshes are on the graphics card, and how up to date they are. The grid moves with the
//! camera, and a section with it, to whatever place it now covers ([`TerrainSection::move_to`]), which throws away its
//! meshes and makes it dirty.
//!
//! A section is dirty while its meshes are older than the world: every change makes it so and moves its
//! [`TerrainSection::version`] on. A build copies the world and takes the version it saw (`building`); when it comes
//! back its meshes replace whatever was drawn, and if the section was changed again meanwhile it is still dirty and
//! builds again.
//!
//! Only the game thread touches a section.

use super::quad_slicer::Slots;
use super::section_mesh::LAYERS;
use super::section_visibility;
use super::terrain_buffer::Handle;
use pc_core::Aabb;

/// How much bigger than the section its box for culling is, as the game always had it.
const MARGIN: f64 = 6.0;

/// See the module docs.
#[derive(Debug)]
pub struct TerrainSection {
    pub index: usize,
    /// Its least corner in the world, in blocks; `i32::MIN` before it is first placed.
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub bb: Aabb,
    /// Each layer's vertices on the card, if any, and how many.
    pub start: [Option<Handle>; LAYERS],
    pub count: [u32; LAYERS],
    /// Whether each layer drew anything, as the block renderer said: only such layers are drawn.
    pub rendered: [bool; LAYERS],
    /// The solid layer's groups of quads by the way they face, where each starts in the layer, and the plane nearest
    /// each way's group can be seen from; `None` when it is not sorted into groups (drawn whole).
    pub slots: Option<Slots>,
    pub bounds: [f32; 6],
    /// Whether it has meshes for the place it covers (empty ones count), so has been built there once.
    pub built: bool,
    /// When it started fading in, on the renderer's fade clock, or `None` when it is not fading.
    pub fade_start: Option<i64>,
    pub dirty: bool,
    /// Whether to build it before the next frame wherever it is, once dirty (a falling block's neighbours).
    pub urgent: bool,
    pub version: i32,
    /// The version a build in flight saw, or -1 if none is in flight.
    pub building: i32,
    /// The version the meshes drawn were built from, or -1: a build older than that is thrown away when it comes back.
    pub applied: i32,
    /// Whether it is in view this frame (or was when last culled).
    pub visible: bool,
    /// Which of its faces can be seen from which through it, as its last build found.
    pub visibility: u64,
    // The occlusion search's state: the search it was last reached in, whether it was in the frustum then, and the
    // faces lines of sight came in by.
    pub searched: i32,
    pub in_frustum: bool,
    pub entries: u32,
    /// Whether it is within the view distance: the grid keeps a margin of sections beyond it, which keep their meshes
    /// but are not drawn, built or waited for.
    pub in_range: bool,
    pub sky_lit: bool,
    /// Where its blocks with block entities are, as its last build found them (for the block entities' renderers,
    /// WP17's).
    pub block_entities: Vec<[i32; 3]>,
    /// Its distance from the camera, squared, for sorting.
    pub distance: f32,
}

impl TerrainSection {
    pub fn new(index: usize) -> Self {
        Self {
            index,
            x: i32::MIN,
            y: 0,
            z: 0,
            bb: Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            start: [None; LAYERS],
            count: [0; LAYERS],
            rendered: [false; LAYERS],
            slots: None,
            bounds: [0.0; 6],
            built: false,
            fade_start: None,
            dirty: false,
            urgent: false,
            version: 0,
            building: -1,
            applied: -1,
            visible: false,
            visibility: section_visibility::ALL,
            searched: -1,
            in_frustum: false,
            entries: 0,
            in_range: false,
            sky_lit: false,
            block_entities: Vec::new(),
            distance: 0.0,
        }
    }

    /// Whether it covers the place with least corner x, y, z.
    pub fn is_at(&self, x: i32, y: i32, z: i32) -> bool {
        self.x == x && self.y == y && self.z == z
    }

    /// Moves it to cover another place: its meshes no longer apply (the caller gives them back first), it is not in
    /// view until culled again, and it is dirty. Returns false if it was there already.
    pub fn move_to(&mut self, x: i32, y: i32, z: i32) -> bool {
        if self.is_at(x, y, z) {
            return false;
        }
        self.x = x;
        self.y = y;
        self.z = z;
        let (fx, fy, fz) = (x as f64, y as f64, z as f64);
        self.bb = Aabb::new(
            fx - MARGIN,
            fy - MARGIN,
            fz - MARGIN,
            fx + 16.0 + MARGIN,
            fy + 16.0 + MARGIN,
            fz + 16.0 + MARGIN,
        );
        self.built = false;
        self.fade_start = None;
        self.visible = false;
        // A build in flight was for the place it left: it comes back to nothing, and building here can start at once.
        self.building = -1;
        self.applied = -1;
        self.rendered = [false; LAYERS];
        self.mark_dirty();
        true
    }

    /// The world changed in it: its meshes are out of date.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.version += 1;
    }

    /// Whether it has nothing to draw in any layer, once built.
    pub fn is_empty(&self) -> bool {
        self.built && !self.rendered[0] && !self.rendered[1]
    }

    /// Whether it is waiting to be built or being built.
    pub fn is_pending(&self) -> bool {
        self.dirty || self.building >= 0
    }

    pub fn distance_to_sqr(&self, x: f64, y: f64, z: f64) -> f32 {
        let dx = x - (self.x + 8) as f64;
        let dy = y - (self.y + 8) as f64;
        let dz = z - (self.z + 8) as f64;
        (dx * dx + dy * dy + dz * dz) as f32
    }
}
