#version 460 core
// Blurs the sun's shadow map over a block (see moments.csh), along its rows or along its columns: a block's width, as
// many whole texels as fit in it, and part of one at each end.
layout(local_size_x = 16, local_size_y = 16) in;

layout(binding = 6) uniform sampler2D uIn;
layout(rg32f, binding = 0) uniform writeonly image2D uOut;
// How many texels a block takes this way, and which way: 1 along the rows, 0 along the columns.
uniform float uBlock;
uniform int uAlongRows;

void main() {
    ivec2 size = imageSize(uOut);
    ivec2 o = ivec2(gl_GlobalInvocationID.xy);
    if (o.x >= size.x || o.y >= size.y) {
        return;
    }

    ivec2 dir = uAlongRows != 0 ? ivec2(1, 0) : ivec2(0, 1);
    float halfWidth = uBlock * 0.5;
    int reach = int(ceil(halfWidth - 0.5));
    vec2 sum = vec2(0.0);
    float weights = 0.0;
    for (int k = -reach; k <= reach; k++) {
        float w = clamp(halfWidth + 0.5 - float(abs(k)), 0.0, 1.0);
        sum += w * texelFetch(uIn, clamp(o + dir * k, ivec2(0), size - 1), 0).rg;
        weights += w;
    }

    imageStore(uOut, o, vec4(sum / weights, 0.0, 0.0));
}
