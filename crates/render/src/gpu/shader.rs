//! Shader modules from the WGSL under `assets/shaders` (Java: `gpu.Shader`, which built GLSL programs the same way).
//!
//! The preprocessor is pc-assets' ([`pc_assets::shader_source`]): `#include`, `#ifdef` and `#define`, so one file makes
//! several programs, as the Java's defines did. Uniform locations, `use()` and the setters do not carry over: uniforms
//! are buffers bound to groups (see [`super::bindings`]).

use super::{Gpu, GpuError};
use pc_assets::Assets;
use pc_assets::shader_source::ShaderSource;

/// Every WGSL program the game builds: a file under `shaders/` and the flags it is built with. The shader test
/// (`tests/shaders.rs`) validates each one with naga, so a broken shader is caught without a GPU. A package that adds a
/// program adds it here.
pub const PROGRAMS: &[(&str, &[&str])] = &[
    ("core.wgsl", &[]),
    ("core.wgsl", &["TERRAIN"]),
    // With OpenGL's depth, where the device has it (GL_DEPTH).
    ("core.wgsl", &["GL_DEPTH"]),
    ("core.wgsl", &["TERRAIN", "GL_DEPTH"]),
    ("post/bloom_down.wgsl", &["KARIS"]),
    ("post/bloom_down.wgsl", &[]),
    ("post/bloom_up.wgsl", &[]),
    ("post/composite.wgsl", &[]),
    ("sky/dome.wgsl", &[]),
    ("sky/sun.wgsl", &[]),
    ("sky/milky_way.wgsl", &[]),
    ("sky/deep_sky.wgsl", &[]),
    ("sky/stars.wgsl", &[]),
    // WP16: the sun's shadow map, and the compute passes that blur it.
    ("shadow.wgsl", &[]),
    ("shadow.wgsl", &["TERRAIN"]),
    ("shadow/moments.wgsl", &[]),
    ("shadow/blur.wgsl", &[]),
    ("weather/snow.wgsl", &[]),
    ("weather/snow.wgsl", &["GL_DEPTH"]),
];

/// Compiles `shaders/<file>` (with its includes, and the lines `flags` select) into a shader module. A compile error
/// comes back naming the file and line it is really in, not the line of the assembled source.
pub fn create_shader_module(
    gpu: &Gpu,
    assets: &Assets,
    file: &str,
    flags: &[&str],
) -> Result<wgpu::ShaderModule, GpuError> {
    let source = ShaderSource::load(assets, file, flags)?;
    let label = if flags.is_empty() { file.to_owned() } else { format!("{file} [{}]", flags.join(" ")) };
    compile(&gpu.device, &label, &source)
}

pub(crate) fn compile(
    device: &wgpu::Device,
    label: &str,
    source: &ShaderSource,
) -> Result<wgpu::ShaderModule, GpuError> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.text.as_str().into()),
    });
    let info = pollster::block_on(module.get_compilation_info());
    let error = pollster::block_on(scope.pop());
    let messages: Vec<String> = info
        .messages
        .iter()
        .filter(|m| m.message_type == wgpu::CompilationMessageType::Error)
        .map(|m| match m.location.and_then(|l| source.locate(l.line_number)) {
            Some((file, line)) => format!("{file}:{line}: {}", m.message),
            None => m.message.clone(),
        })
        .collect();
    if !messages.is_empty() {
        return Err(GpuError::Shader(format!("shader {label} did not compile:\n  {}", messages.join("\n  "))));
    }
    if let Some(error) = error {
        return Err(GpuError::Shader(format!("shader {label} was rejected: {error}")));
    }
    Ok(module)
}
