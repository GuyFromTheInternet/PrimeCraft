#version 460 core
// One step down the bloom's chain of ever smaller pictures (Bloom.java): each pixel is a weighted average of 13 taps
// round it in the picture twice its size, which blurs as it shrinks without the blockiness of a plain average. The
// first step, from the glow buffer itself, weighs groups of taps down by their brightness (KARIS), so that one very
// bright pixel does not swell into a flickering blotch.
layout(binding = 0) uniform sampler2D uSource;
uniform vec2 uTexel;

in vec2 vUV;

layout(location = 0) out vec4 fragColor;

vec3 tap(float x, float y) {
    return texture(uSource, vUV + vec2(x, y) * uTexel).rgb;
}

#ifdef KARIS
vec3 group(vec3 a, vec3 b, vec3 c, vec3 d, float share, inout float total) {
    vec3 average = (a + b + c + d) * 0.25;
    float w = share / (1.0 + max(average.r, max(average.g, average.b)));
    total += w;
    return average * w;
}
#endif

void main() {
    vec3 a = tap(-2.0, 2.0);
    vec3 b = tap(0.0, 2.0);
    vec3 c = tap(2.0, 2.0);
    vec3 d = tap(-2.0, 0.0);
    vec3 e = tap(0.0, 0.0);
    vec3 f = tap(2.0, 0.0);
    vec3 g = tap(-2.0, -2.0);
    vec3 h = tap(0.0, -2.0);
    vec3 i = tap(2.0, -2.0);
    vec3 j = tap(-1.0, 1.0);
    vec3 k = tap(1.0, 1.0);
    vec3 l = tap(-1.0, -1.0);
    vec3 m = tap(1.0, -1.0);
#ifdef KARIS
    float total = 0.0;
    vec3 sum = group(j, k, l, m, 0.5, total);
    sum += group(a, b, d, e, 0.125, total);
    sum += group(b, c, e, f, 0.125, total);
    sum += group(d, e, g, h, 0.125, total);
    sum += group(e, f, h, i, 0.125, total);
    fragColor = vec4(sum / total, 1.0);
#else
    vec3 sum = e * 0.125 + (a + c + g + i) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
    fragColor = vec4(sum, 1.0);
#endif
}
