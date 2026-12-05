#version 460 core
// Puts the frame together (SceneTarget.java): the world's picture as it was drawn, with the bloom laid over it the way
// light falls on things, brightening the dark far more than the bright and never going past white; and a dither of
// less than one step of the screen's 256, so the smooth gradients of the sky and the fog do not break into bands.
layout(binding = 0) uniform sampler2D uScene;
layout(binding = 1) uniform sampler2D uBloom;
uniform float uBloomStrength;

in vec2 vUV;

layout(location = 0) out vec4 fragColor;

void main() {
    vec3 c = clamp(texelFetch(uScene, ivec2(gl_FragCoord.xy), 0).rgb, 0.0, 1.0);
    if (uBloomStrength > 0.0) {
        vec3 bloom = texture(uBloom, vUV).rgb * uBloomStrength;
        c = 1.0 - (1.0 - c) * exp(-bloom);
    }

    // Interleaved gradient noise (Jimenez, 2014): an even dither with no pattern to see.
    float noise = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
    fragColor = vec4(c + (noise - 0.5) / 255.0, 1.0);
}
