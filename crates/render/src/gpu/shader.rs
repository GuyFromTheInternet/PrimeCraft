use super::{Gpu, GpuError};
use pc_assets::Assets;
use pc_assets::shader_source::ShaderSource;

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
    compile(gpu, &label, &source)
}

pub(crate) fn compile(gpu: &Gpu, label: &str, source: &ShaderSource) -> Result<wgpu::ShaderModule, GpuError> {
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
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
