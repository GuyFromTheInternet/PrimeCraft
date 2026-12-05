#version 460 core
// A snowflake (snow.vsh): a soft round speck, full in the middle and fading to nothing at its edge, its glow with it.

in SnowData {
    vec4 color;
    vec4 glow;
    vec2 corner;
} v;

layout(location = 0) out vec4 fragColor;
layout(location = 1) out vec4 fragGlow;

void main() {
    float shape = 1.0 - smoothstep(0.3, 1.0, length(v.corner));
    if (shape <= 0.0) {
        discard;
    }

    fragColor = v.color * shape;
    fragGlow = v.glow * shape;
}
