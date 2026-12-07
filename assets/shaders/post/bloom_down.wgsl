// One step down the bloom's chain of ever smaller pictures (Java: post/bloom_down.fsh, Bloom.java): each pixel is a
// weighted average of 13 taps round it in the picture twice its size, which blurs as it shrinks without the blockiness
// of a plain average. The first step, from the glow buffer itself, built with KARIS, weighs groups of taps down by their
// brightness, so that one very bright pixel does not swell into a flickering blotch.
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

#ifdef KARIS
struct Group {
    sum: vec3<f32>,
    total: f32,
};

fn group(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>, share: f32, into: Group) -> Group {
    let average = (a + b + c + d) * 0.25;
    let w = share / (1.0 + max(average.r, max(average.g, average.b)));
    return Group(into.sum + average * w, into.total + w);
}
#endif

@fragment
fn fs_main(in: FullscreenOut) -> @location(0) vec4<f32> {
    // The taps are mirrored top to bottom from the GLSL's, as the picture is; the weights are symmetric, so the sum is
    // the same.
    let a = tap(in.uv, -2.0, 2.0);
    let b = tap(in.uv, 0.0, 2.0);
    let c = tap(in.uv, 2.0, 2.0);
    let d = tap(in.uv, -2.0, 0.0);
    let e = tap(in.uv, 0.0, 0.0);
    let f = tap(in.uv, 2.0, 0.0);
    let g = tap(in.uv, -2.0, -2.0);
    let h = tap(in.uv, 0.0, -2.0);
    let i = tap(in.uv, 2.0, -2.0);
    let j = tap(in.uv, -1.0, 1.0);
    let k = tap(in.uv, 1.0, 1.0);
    let l = tap(in.uv, -1.0, -1.0);
    let m = tap(in.uv, 1.0, -1.0);
#ifdef KARIS
    var sum = group(j, k, l, m, 0.5, Group(vec3<f32>(0.0), 0.0));
    sum = group(a, b, d, e, 0.125, sum);
    sum = group(b, c, e, f, 0.125, sum);
    sum = group(d, e, g, h, 0.125, sum);
    sum = group(e, f, h, i, 0.125, sum);
    return vec4<f32>(sum.sum / sum.total, 1.0);
#else
    let sum = e * 0.125 + (a + c + g + i) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
    return vec4<f32>(sum, 1.0);
#endif
}
