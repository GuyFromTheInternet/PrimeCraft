#version 460 core
// The sky's dome, worked out for every pixel (SkyRenderer.java): the sky's colour in the pixel's direction
// (atmosphere.glsl), turning into the fog's colour towards the horizon so the far edge of the world fades into it
// without a seam, and darker below the horizon. Drawn twice: first behind everything, then (uCover) once more over
// whatever of the sun, the moon and the stars has gone below the horizon, fading in over the last few degrees so they
// sink out of sight rather than being cut off at a line.
#include "frame.glsl"
#include "atmosphere.glsl"
#include "anaglyph.glsl"

uniform mat4 uInverseProjection;
uniform int uCover;
uniform int uAnaglyph;

in vec2 vUV;

layout(location = 0) out vec4 fragColor;
layout(location = 1) out vec4 fragGlow;

void main() {
    vec4 far = uInverseProjection * vec4(vUV * 2.0 - 1.0, 1.0, 1.0);
    vec3 dir = normalize(mat3(uViewInverse) * (far.xyz / far.w));
    float elevation = degrees(asin(clamp(dir.y, -1.0, 1.0)));
    float alpha = 1.0;
    if (uCover != 0) {
        alpha = smoothRange(0.0, -3.0, elevation);
        if (alpha <= 0.0) {
            discard;
        }
    }

    vec3 c = skyColor(dir);
    float toFog = smoothRange(12.0, -4.0, elevation) * 0.7 + smoothRange(0.0, -6.0, elevation) * 0.3;
    c = mix(c, fogColorToward(dir), toFog);
    c *= 1.0 - smoothRange(-6.0, -60.0, elevation) * 0.55;
    if (uAnaglyph != 0) {
        c = anaglyph(c);
    }

    fragColor = vec4(c, alpha);
    fragGlow = vec4(0.0);
}
