#version 460 core
// The first step in blurring the sun's shadow map (SunShadow.java). For each texel of the blurred map, which is
// smaller: how far the light gets there, a block being a unit, and its square, each the mean over the square of texels
// of the shadow map it covers. blur.csh then blurs that over a block, along the rows and then along the columns. What
// blurs so is not a shadow but what a shadow can be worked out from at any depth (core.fsh), so each point reads once
// and gets the shadow over the block round it, and each texel of the shadow map that an edge or a leaf goes over
// changes it by a sliver.
layout(local_size_x = 16, local_size_y = 16) in;

layout(binding = 6) uniform sampler2D uDepth;
layout(rg32f, binding = 0) uniform writeonly image2D uOut;
// How deep the shadow map's box is, in blocks.
uniform float uRange;

void main() {
    ivec2 size = imageSize(uOut);
    ivec2 o = ivec2(gl_GlobalInvocationID.xy);
    if (o.x >= size.x || o.y >= size.y) {
        return;
    }

    ivec2 step = textureSize(uDepth, 0) / size;
    vec2 sum = vec2(0.0);
    for (int j = 0; j < step.y; j++) {
        for (int i = 0; i < step.x; i++) {
            // From the middle of the box rather than its near side, so that the squares lose less to rounding.
            float t = (texelFetch(uDepth, o * step + ivec2(i, j), 0).r - 0.5) * uRange;
            sum += vec2(t, t * t);
        }
    }

    imageStore(uOut, o, vec4(sum / float(step.x * step.y), 0.0, 0.0));
}
