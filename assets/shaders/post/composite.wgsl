// Puts the frame together (Java: post/composite.fsh, SceneTarget.java): the world's picture as it was drawn, with the
// bloom laid over it the way light falls on things, brightening the dark far more than the bright and never going past
// white; and a dither of less than one step of the screen's 256, so the smooth gradients of the sky and the fog do not
// break into bands. The scene and its bloom are drawn upside down, as OpenGL's window had them (core.wgsl's
// toWgpuClip); this turns them the right way up.
#include "fullscreen.wgsl"

struct Composite {
    // x: how strongly the bloom is added (Java: uBloomStrength); y: the target's height in pixels, to count rows from
    // the bottom as OpenGL's gl_FragCoord did, so the dither falls on the same pixels; zw unused.
    params: vec4<f32>,
};

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var bloom: texture_2d<f32>;
@group(0) @binding(2) var bloomSampler: sampler;
@group(0) @binding(3) var<uniform> composite: Composite;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> FullscreenOut {
    return fullscreen_vertex(index);
}

@fragment
fn fs_main(in: FullscreenOut) -> @location(0) vec4<f32> {
    let row = i32(composite.params.y) - 1 - i32(in.position.y);
    var c = clamp(textureLoad(scene, vec2<i32>(i32(in.position.x), row), 0).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let strength = composite.params.x;
    if (strength > 0.0) {
        let glow = textureSampleLevel(bloom, bloomSampler, vec2<f32>(in.uv.x, 1.0 - in.uv.y), 0.0).rgb * strength;
        c = 1.0 - (1.0 - c) * exp(-glow);
    }

    // Interleaved gradient noise (Jimenez, 2014): an even dither with no pattern to see. The dot product is written
    // out as the Java's GPU worked it (NVIDIA's GLSL compiler made y's term an FMA onto x's), so that the dither is
    // the same to the bit; summed as two rounded products, it rounded the other way in a few pixels.
    let fragCoord = vec2<f32>(in.position.x, composite.params.y - in.position.y);
    let noise = fract(52.9829189 * fract(fma(fragCoord.y, 0.00583715, fragCoord.x * 0.06711056)));
    return vec4<f32>(c + (noise - 0.5) / 255.0, 1.0);
}
