//! `pc-render`: everything the game draws (Java: `net.minecraft.client.renderer` and `client.model`).
//!
//! It draws with wgpu, on Vulkan, DirectX 12 or Metal. The Java renderer's OpenGL state machine (`RenderSystem`'s
//! switches and matrix stacks) does not carry over: each kind of draw has its own pipeline, made once and kept, and
//! state that changes per draw goes in uniforms. docs/ARCHITECTURE.md ("Rendering") has the plan; the GLSL in the
//! Java sources is the reference for each WGSL shader.

pub mod block_entity;
pub mod colormap;
pub mod culling;
pub mod entity;
pub mod font;
pub mod game_renderer;
pub mod gpu;
pub mod item_in_hand_renderer;
pub mod level_renderer;
pub mod light;
pub mod map_drawer;
pub mod model;
pub mod particle;
pub mod ptexture;
pub mod sky;
pub mod terrain;
pub mod tesselator;
pub mod texture;
pub mod textures;
pub mod weather;

pub use gpu::{Gpu, GpuError, OffscreenTarget, WindowSurface};
