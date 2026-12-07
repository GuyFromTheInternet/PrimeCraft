// The first step in blurring the sun's shadow map (SunShadow.java; Java: shadow/moments.csh). For each texel of the
// blurred map, which is smaller: how far the light gets there, a block being a unit, and its square, each the mean
// over the square of texels of the shadow map it covers. blur.wgsl then blurs that over a block, along the rows and
// then along the columns. What blurs so is not a shadow but what a shadow can be worked out from at any depth
// (core.wgsl's sunSeen), so each point reads once and gets the shadow over the block round it, and each texel of the
// shadow map that an edge or a leaf goes over changes it by a sliver.
//
// Bindings (pc_render::light::sun_shadow): the shadow map's depth, the map of moments written, and the parameters.

struct Params {
    // How deep the shadow map's box is, in blocks (uRange).
    range: f32,
    block: f32,
    alongRows: i32,
    unused: f32,
};

@group(0) @binding(0) var depth: texture_depth_2d;
@group(0) @binding(1) var moments: texture_storage_2d<rg32float, write>;
@group(0) @binding(2) var<uniform> params: Params;

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<i32>(textureDimensions(moments));
    let o = vec2<i32>(id.xy);
    if (o.x >= size.x || o.y >= size.y) {
        return;
    }

    let step = vec2<i32>(textureDimensions(depth, 0)) / size;
    var sum = vec2<f32>(0.0);
    for (var j = 0; j < step.y; j++) {
        for (var i = 0; i < step.x; i++) {
            // From the middle of the box rather than its near side, so that the squares lose less to rounding.
            let t = (textureLoad(depth, o * step + vec2<i32>(i, j), 0) - 0.5) * params.range;
            sum += vec2<f32>(t, t * t);
        }
    }

    textureStore(moments, o, vec4<f32>(sum / f32(step.x * step.y), 0.0, 0.0));
}
