//! The world's blocks as meshes (Java: `client.renderer.terrain` and `TileRenderer`): drawing each block into quads,
//! building a section's meshes from a copy of the world round it on worker threads, sorting the quads for culling,
//! keeping the meshes in a few big buffers on the graphics card, and choosing which sections to draw.

pub mod biome_cache;
pub mod block_icons;
pub mod block_renderer;
pub mod buffer_arena;
pub mod quad_slicer;
pub mod section_mesh;
pub mod section_mesher;
pub mod section_snapshot;
pub mod section_visibility;
pub mod terrain_buffer;
pub mod terrain_builder;
pub mod terrain_renderer;
pub mod terrain_section;
