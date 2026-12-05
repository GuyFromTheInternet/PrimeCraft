#version 460 core
// One step back up the bloom's chain (Bloom.java): the smaller picture blurred once more with a 3 by 3 tent, to be
// added onto the next bigger one, so that the top of the chain holds every size of blur at once.
layout(binding = 0) uniform sampler2D uSource;
uniform vec2 uTexel;

in vec2 vUV;

layout(location = 0) out vec4 fragColor;

vec3 tap(float x, float y) {
    return texture(uSource, vUV + vec2(x, y) * uTexel).rgb;
}

void main() {
    vec3 sum = tap(0.0, 0.0) * 4.0;
    sum += (tap(-1.0, 0.0) + tap(1.0, 0.0) + tap(0.0, -1.0) + tap(0.0, 1.0)) * 2.0;
    sum += tap(-1.0, -1.0) + tap(1.0, -1.0) + tap(-1.0, 1.0) + tap(1.0, 1.0);
    fragColor = vec4(sum / 16.0, 1.0);
}
