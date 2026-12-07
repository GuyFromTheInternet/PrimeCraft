// One step back up the bloom's chain (Java: post/bloom_up.fsh, Bloom.java): the smaller picture blurred once more with
// a 3 by 3 tent, to be added onto the next bigger one, so that the top of the chain holds every size of blur at once.
#include "fullscreen.wgsl"

struct Step {
    // The size of one texel of the source picture (Java: uTexel); zw unused.
    texel: vec4<f32>,
};

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var sourceSampler: sampler;
@group(0) @binding(2) var<uniform> params: Step;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> FullscreenOut {
    return fullscreen_vertex(index);
}

fn tap(uv: vec2<f32>, x: f32, y: f32) -> vec3<f32> {
    return textureSampleLevel(source, sourceSampler, uv + vec2<f32>(x, y) * params.texel.xy, 0.0).rgb;
}

@fragment
fn fs_main(in: FullscreenOut) -> @location(0) vec4<f32> {
    var sum = tap(in.uv, 0.0, 0.0) * 4.0;
    sum += (tap(in.uv, -1.0, 0.0) + tap(in.uv, 1.0, 0.0) + tap(in.uv, 0.0, -1.0) + tap(in.uv, 0.0, 1.0)) * 2.0;
    sum += tap(in.uv, -1.0, -1.0) + tap(in.uv, 1.0, -1.0) + tap(in.uv, -1.0, 1.0) + tap(in.uv, 1.0, 1.0);
    return vec4<f32>(sum / 16.0, 1.0);
}
