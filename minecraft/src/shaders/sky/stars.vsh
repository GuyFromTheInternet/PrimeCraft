#version 460 core
// The stars (StarField.java), each one point drawn as a little sprite of the sky's pixels (stars.fsh): put where its
// direction falls on the screen, dimmed and reddened by the air near the horizon, and twinkling. It is not snapped to
// the screen's pixels, which would have each star hop to the next one in its own time as the sky turns: stars.fsh
// spreads it over the pixels it covers, so the whole field glides together. Faint stars only come out once the sky is
// dark, and the moon's light and light pollution wash them out. The Milky Way's grain (kind 4) is drawn the same way,
// but holds steady.
#include "frame.glsl"
#include "pollution.glsl"
#include "anaglyph.glsl"

layout(location = 0) in vec3 aDir;
layout(location = 1) in vec4 aColor;
layout(location = 2) in uvec4 aLook;

uniform mat4 uViewProjection;
// The stars' turn through the year, and through the day (slower than the sun's at night); and the sun's turn.
uniform mat3 uYear;
uniform mat3 uStars;
uniform mat3 uDay;
// x: how dark the sky is for the stars, 0 by day to 1 at night; y: how much the moon pales the faint ones; z: the
// moon's half-width as seen from the middle of the sky; w: the time in ticks.
uniform vec4 uSky;
uniform float uPixel;
uniform int uAnaglyph;

out vec3 vColor;
flat out uint vKind;
flat out float vSparkle;
// The middle of the sprite on the screen, in pixels.
flat out vec2 vCenter;

const float SIZES[5] = float[5](5.0, 3.0, 3.0, 1.0, 1.0);

void main() {
    vec3 world = uStars * (uYear * aDir);
    // In the frame that turns with the sun, where the moon stands straight below.
    vec3 turned = transpose(uDay) * world;
    uint kind = min(aLook.x, 4u);
    float faint = float(aLook.y) / 255.0;
    float phase = float(aLook.z) / 255.0 * 6.2831853;
    float speed = 0.02 + float(aLook.w) / 255.0 * 0.11;
    float t = uSky.w;
    float seen = smoothstep(faint * 0.6, faint * 0.6 + 0.3, uSky.x);
    float low = 1.0 - smoothstep(0.0, 0.5, world.y);
    float air = smoothstep(-0.02, 0.1 + 0.22 * faint, world.y);
    float twinkle = kind == 4u ? 1.0 : 1.0 + (0.07 + 0.25 * low) * (0.6 * sin(t * speed + phase) + 0.4 * sin(t * speed * 2.7 + phase * 3.0));
    // Light pollution hides the stars fainter than the eye can find against its glow, and the Milky Way's grain as it
    // hides the glow it is part of (milky_way.fsh), by the light of the part of it the point stands for.
    float cell = max(aColor.a - 0.05, 0.0) * 2.0;
    float town = kind == 4u ? pollutionContrast(cell * cell * 0.7, world) : pollutionStar(faint * 8.0 - 1.5, world);
    float brightness = aColor.a * seen * air * twinkle * town * clamp(1.0 - 2.5 * uSky.y * faint, 0.0, 1.0);
    bool behindMoon = turned.y < 0.0 && max(abs(turned.x), abs(turned.z)) < uSky.z;
    if (behindMoon || brightness < 0.008) {
        // Outside the view, so dropped.
        gl_Position = vec4(0.0, 0.0, 2.0, 1.0);
        gl_PointSize = 1.0;
        vColor = vec3(0.0);
        vKind = 3u;
        vSparkle = 0.0;
        vCenter = vec2(0.0);
        return;
    }

    vec3 color = aColor.rgb * brightness * mix(vec3(1.0), vec3(1.0, 0.76, 0.52), low * low);
    vColor = uAnaglyph != 0 ? anaglyph(color) : color;
    vKind = kind;
    vSparkle = 0.6 + 0.4 * sin(t * speed * 2.3 + phase * 2.0);
    vec4 clip = uViewProjection * vec4(world * 100.0, 1.0);
    vCenter = (clip.xy / clip.w * 0.5 + 0.5) * uViewport.xy;
    gl_Position = clip;
    // A pixel more all round than the sprite, for the screen pixels it only partly covers.
    gl_PointSize = SIZES[kind] * uPixel + 2.0;
}
