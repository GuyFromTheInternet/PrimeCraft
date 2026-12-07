//! `client.renderer.terrain.SectionMesher`: builds a section's meshes from a copy of the world round it
//! ([`SectionSnapshot`]), on whatever thread it is given. Everything it draws with is its own (a tesselator and the
//! scratch of the visibility), so several build at once, beside the game thread.
//!
//! It builds exactly what the game always built for a section (b1.7.3's `Chunk.rebuild`): each layer from the blocks
//! that draw in it, bottom to top, row by row, positions relative to the section's corner. A layer counts as drawn when
//! the block renderer says it drew something; the second layer is only built when some block draws in it.
//!
//! Java worked from copies of the blocks (`TileCopies`), since the game thread could change a block's fields while a
//! builder read them. Blocks here never change, so there is nothing to copy: the generation only says which settings
//! a mesh was built with.

use super::block_icons::BlockIcons;
use super::block_renderer::{BlockRenderer, MeshSettings};
use super::section_mesh::{LAYERS, SectionMesh};
use super::section_snapshot::SectionSnapshot;
use super::section_visibility::SectionVisibility;
use crate::tesselator::Tesselator;
use pc_world::block::{Block, blocks};
use pc_world::block_entity::BlockEntity;
use pc_world::ids::block as ids;
use pc_world::level::LevelSource;
use std::sync::OnceLock;
use std::time::Instant;

/// What a [`SectionMesher::trace`] is told of every block handed to the block renderer: its place and id, its layer,
/// and the vertices built before and after it. For tests that look for where two builds part.
pub type Trace = dyn FnMut(i32, i32, i32, i32, usize, usize, usize) + Send;

/// See the module docs. One mesher is used by one thread at a time.
pub struct SectionMesher {
    tesselator: Tesselator,
    /// Which of the solid layer's quads, built so far, a solid block built.
    solid: Vec<bool>,
    visibility: SectionVisibility,
    /// When set, told of every block handed to the block renderer.
    pub trace: Option<Box<Trace>>,
}

impl Default for SectionMesher {
    fn default() -> Self {
        Self::new()
    }
}

/// `isSolidCube`: whether a block is a whole opaque cube, closed with its neighbours and with nothing cut out of it:
/// one whose faces hide the faces of the blocks beside them (b1.7.3's "solid render") drawn as a plain cube. Fancy
/// leaves are cut out.
pub fn is_solid_cube(tile: &dyn Block, settings: MeshSettings) -> bool {
    tile.get_render_shape() == 0 && tile.is_solid_render() && !(settings.fancy && tile.id() == ids::LEAVES)
}

/// A world of one block everywhere, for asking a block's face test what it says when it is walled in.
struct Walled {
    id: i32,
    data: i32,
}

impl LevelSource for Walled {
    fn get_tile(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        self.id
    }

    fn get_tile_entity(&self, _x: i32, _y: i32, _z: i32) -> Option<&dyn BlockEntity> {
        None
    }

    fn get_brightness_min(&self, _x: i32, _y: i32, _z: i32, _min: i32) -> f32 {
        1.0
    }

    fn get_brightness(&self, _x: i32, _y: i32, _z: i32) -> f32 {
        1.0
    }

    fn get_light_color(&self, _x: i32, _y: i32, _z: i32, _min_block: i32) -> i32 {
        0
    }

    fn get_data(&self, _x: i32, _y: i32, _z: i32) -> i32 {
        self.data
    }
}

/// Which blocks draw nothing when every block beside them hides the faces next to it: the opaque cubes (render shape
/// 0, solid render) whose face test says so with any such block all round and any data. Asked of each block's own
/// face test once, so a block whose test is its own (the double slab always draws its top) is never taken for one.
/// Drawn with smooth light, such a block reads nothing but its six neighbours' blocks before it finds it has no faces,
/// so the mesher passes it by after the same six reads (most of the stone underground).
fn walled_in(tile: &dyn Block, hiding: &[i32]) -> bool {
    tile.get_render_shape() == 0
        && tile.is_solid_render()
        && hiding.iter().all(|&wall| {
            (0..16).all(|data| {
                let level = Walled { id: wall, data };
                let shape = tile.get_shape(&level, 0, 64, 0);
                (0..6).all(|face| !tile.should_render_face(&level, 0, 64, 0, face, &shape))
            })
        })
}

/// What the mesher asks of every block, by id, once: its layer, its render shape and whether it is
/// [walled in](walled_in) when every block beside it hides faces. Blocks never change, so neither do the answers.
struct Kinds {
    layer: [i32; 256],
    shape: [i32; 256],
    walled: [bool; 256],
}

fn kinds() -> &'static Kinds {
    static KINDS: OnceLock<Kinds> = OnceLock::new();
    KINDS.get_or_init(|| {
        let registry = blocks();
        let hiding: Vec<i32> = (1..256).filter(|&id| registry.get(id).is_some_and(|b| b.is_solid_render())).collect();
        let tile = |id: usize| registry.get(id as i32);
        Kinds {
            layer: std::array::from_fn(|id| tile(id).map_or(0, |b| b.get_render_layer())),
            shape: std::array::from_fn(|id| tile(id).map_or(-1, |b| b.get_render_shape())),
            walled: std::array::from_fn(|id| tile(id).is_some_and(|b| walled_in(b, &hiding))),
        }
    })
}

impl SectionMesher {
    pub fn new() -> Self {
        Self {
            tesselator: Tesselator::new(),
            solid: Vec::with_capacity(4096),
            visibility: SectionVisibility::new(),
            trace: None,
        }
    }

    /// Builds the section whose least corner is the snapshot's origin into `mesh` (whose vectors it reuses), drawing
    /// with `icons` and `settings`; `generation` names the two, as the caller counts them.
    pub fn build(
        &mut self,
        snapshot: &SectionSnapshot,
        icons: &BlockIcons,
        settings: MeshSettings,
        generation: u32,
        mesh: &mut SectionMesh,
    ) {
        let start = Instant::now();
        let [x, y, z] = snapshot.origin();
        mesh.reset(x, y, z, generation);
        let registry = blocks();
        let kinds = kinds();
        let (x1, y1, z1) = (x + 16, y + 16, z + 16);
        let t = &mut self.tesselator;
        for l in 0..LAYERS {
            let mut next_layer = false;
            let mut rendered = false;
            let mut started = false;
            self.solid.clear();
            {
                let mut renderer = BlockRenderer::new(snapshot, icons, settings, t);
                for yy in y..y1 {
                    for zz in z..z1 {
                        for xx in x..x1 {
                            let id = snapshot.get_tile(xx, yy, zz);
                            if id <= 0 {
                                continue;
                            }
                            if !started {
                                started = true;
                                renderer.t.begin();
                                renderer.t.offset(-x as f64, -y as f64, -z as f64);
                            }
                            let Some(tile) = registry.get(id) else {
                                continue;
                            };
                            let kind = id as usize & 255;
                            if kinds.layer[kind] as usize != l {
                                next_layer = true;
                            } else if kinds.shape[kind] != -1 {
                                // A block with no shape of its own (a sign, a moving piston) is drawn by its block
                                // entity's renderer and builds nothing here.
                                let before = renderer.t.vertex_count();
                                if settings.smooth
                                    && kinds.walled[kind]
                                    && !(settings.fancy && id == ids::LEAVES)
                                    && enclosed(snapshot, xx, yy, zz)
                                {
                                    if let Some(trace) = &mut self.trace {
                                        trace(xx, yy, zz, id, l, before, before);
                                    }
                                    continue;
                                }
                                rendered |= renderer.tesselate_in_world(tile, xx, yy, zz);
                                let after = renderer.t.vertex_count();
                                if l == 0 && after > before {
                                    let solid = is_solid_cube(tile, settings);
                                    self.solid.resize(before / 4, false);
                                    self.solid.resize(after / 4, solid);
                                }
                                if let Some(trace) = &mut self.trace {
                                    trace(xx, yy, zz, id, l, before, after);
                                }
                            }
                        }
                    }
                }
            }
            if started {
                t.end_into(&mut mesh.layers[l]);
                t.offset(0.0, 0.0, 0.0);
                if l == 0 && !mesh.layers[0].is_empty() {
                    self.solid.resize(mesh.layers[0].len() / 4, false);
                    mesh.solid.extend_from_slice(&self.solid);
                }
            } else {
                rendered = false;
            }
            mesh.rendered[l] = rendered;
            if !next_layer {
                break;
            }
        }

        mesh.visibility = self.visibility.compute(|cx, cy, cz| {
            let id = snapshot.get_tile(x + cx, y + cy, z + cz);
            id > 0 && registry.get(id).is_some_and(|tile| is_solid_cube(tile, settings))
        });
        mesh.touched_sky = snapshot.touched_sky();
        mesh.misses = snapshot.misses();
        mesh.build_nanos = start.elapsed().as_nanos() as u64;
    }
}

/// Whether every block beside a place hides the faces next to it, as the copy says.
#[inline]
fn enclosed(s: &SectionSnapshot, x: i32, y: i32, z: i32) -> bool {
    s.is_solid_render_tile(x, y - 1, z)
        && s.is_solid_render_tile(x, y + 1, z)
        && s.is_solid_render_tile(x, y, z - 1)
        && s.is_solid_render_tile(x, y, z + 1)
        && s.is_solid_render_tile(x - 1, y, z)
        && s.is_solid_render_tile(x + 1, y, z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_cubes_are_walled_in_and_cubes_with_tests_of_their_own_are_not() {
        let walled = &kinds().walled;
        for id in [ids::ROCK, ids::GRASS, ids::DIRT, ids::LEAVES, ids::LIGHT_GEM] {
            assert!(walled[id as usize], "block {id} draws faces when walled in");
        }
        // The double slab always draws its top; glass, ice and the half slab hide nothing.
        for id in [ids::STONE_SLAB, ids::GLASS, ids::ICE, ids::STONE_SLAB_HALF, ids::AIR] {
            assert!(!walled[id as usize], "block {id} taken for walled in");
        }
    }
}
