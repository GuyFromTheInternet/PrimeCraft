// Blurs the sun's shadow map over a block (see moments.wgsl), along its rows or along its columns: a block's width, as
// many whole texels as fit in it, and part of one at each end (SunShadow.java; Java: shadow/blur.csh).
//
// Bindings (pc_render::light::sun_shadow): the moments read, the moments written, and the parameters.

struct Params {
    range: f32,
    // How many texels a block takes this way (uBlock), and which way: 1 along the rows, 0 along the columns
    // (uAlongRows).
    block: f32,
    alongRows: i32,
    unused: f32,
};

@group(0) @binding(0) var input: texture_2d<f32>;
@group(0) @binding(1) var output: texture_storage_2d<rg32float, write>;
@group(0) @binding(2) var<uniform> params: Params;

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<i32>(textureDimensions(output));
    let o = vec2<i32>(id.xy);
    if (o.x >= size.x || o.y >= size.y) {
        return;
    }

    let dir = select(vec2<i32>(0, 1), vec2<i32>(1, 0), params.alongRows != 0);
    let halfWidth = params.block * 0.5;
    let reach = i32(ceil(halfWidth - 0.5));
    var sum = vec2<f32>(0.0);
    var weights = 0.0;
    for (var k = -reach; k <= reach; k++) {
        let w = clamp(halfWidth + 0.5 - f32(abs(k)), 0.0, 1.0);
        sum += w * textureLoad(input, clamp(o + dir * k, vec2<i32>(0), size - 1), 0).rg;
        weights += w;
    }

    textureStore(output, o, vec4<f32>(sum / weights, 0.0, 0.0));
}
