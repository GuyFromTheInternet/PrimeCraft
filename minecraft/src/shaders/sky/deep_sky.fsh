#version 460 core
// A deep sky object's picture on the sky (deep_sky.vsh), worked out like the Milky Way's glow at the middle of each of
// the sky's pixels, so it is made of the same whole pixels, from the picture's level of detail at which its pixels
// are as wide as the sky's: a pixel shows the mean light of the part of the object it covers, and as the sky turns,
// the light passes smoothly from pixel to pixel. Near the horizon the air dims and reddens it; it is hidden behind
// the moon; and light pollution hides its faint parts first, its bright core last.
#include "frame.glsl"
#include "pollution.glsl"
#include "anaglyph.glsl"

layout(binding = 0) uniform sampler2DArray uPictures;
uniform mat4 uInverseViewProjection;
uniform mat3 uDay;
uniform vec4 uSky;
uniform float uPixel;
uniform int uAnaglyph;

flat in vec3 vCentre;
flat in vec3 vEast;
flat in vec3 vNorth;
flat in vec4 vLook;
flat in float vFaint;
flat in float vSeen;

layout(location = 0) out vec4 fragColor;
layout(location = 1) out vec4 fragGlow;

void main() {
    vec2 window = (floor(gl_FragCoord.xy / uPixel) + 0.5) * uPixel;
    vec2 ndc = window * uViewport.zw * 2.0 - 1.0;
    vec4 near = uInverseViewProjection * vec4(ndc, -1.0, 1.0);
    vec4 far = uInverseViewProjection * vec4(ndc, 1.0, 1.0);
    vec3 world = normalize(far.xyz / far.w - near.xyz / near.w);
    float along = dot(world, vCentre);
    if (along <= 0.0) {
        discard;
    }

    // On the plane touching the sky at its middle, east to the left and north up, as the picture is.
    vec3 onPlane = world / along;
    vec2 uv = 0.5 - vec2(dot(onPlane, vEast), dot(onPlane, vNorth)) / (2.0 * vLook.x);
    if (any(lessThan(uv, vec2(-0.05))) || any(greaterThan(uv, vec2(1.05)))) {
        discard;
    }

    vec3 turned = transpose(uDay) * world;
    bool behindMoon = turned.y < 0.0 && max(abs(turned.x), abs(turned.z)) < uSky.z;
    float air = smoothstep(-0.02, 0.1 + 0.22 * vFaint, world.y);
    if (behindMoon || air <= 0.0) {
        discard;
    }

    vec3 c = textureLod(uPictures, vec3(uv, vLook.z), max(vLook.w, 0.0)).rgb * vLook.y;
    c *= pollutionContrast(dot(c, vec3(0.2126, 0.7152, 0.0722)), world);
    float low = 1.0 - smoothstep(0.0, 0.5, world.y);
    c *= vSeen * air * mix(vec3(1.0), vec3(1.0, 0.76, 0.52), low * low);
    if (dot(c, vec3(1.0)) <= 0.0) {
        discard;
    }

    fragColor = vec4(uAnaglyph != 0 ? anaglyph(c) : c, 1.0);
    fragGlow = vec4(0.0);
}
