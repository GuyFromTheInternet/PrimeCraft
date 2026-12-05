#version 460 core
// Colours what core.vsh (and core_lines.gsh) hands on: the texture, the alpha test, the world's light, the fog, and the
// glow that light sources leave in the second colour buffer for the bloom, where their textures' emission maps let them.
#include "frame.glsl"
#include "atmosphere.glsl"
#include "lighting.glsl"

layout(binding = 0) uniform sampler2D uTexture;
// How strongly each pixel of the texture shines by itself, when the surface does (RenderSystem.EMISSION_UNIT).
layout(binding = 2) uniform sampler2D uEmission;
// The sun's shadow map (SunShadow.java), blurred over a block: the mean of how far the light gets, in blocks from the
// middle of the map's box, and the mean of its square.
layout(binding = 5) uniform sampler2D uShadowMoments;
uniform int uFlags;
uniform float uAlphaThreshold;
uniform vec4 uFog;
uniform vec3 uFogColor;

in VertexData {
    vec4 color;
    vec2 uv;
    vec3 eye;
    vec3 normal;
    vec4 light;
    vec4 shadow;
} v;

layout(location = 0) out vec4 fragColor;
layout(location = 1) out vec4 fragGlow;

// The least spread of depths a reading is taken to have, in blocks squared, against rounding; and the share of the
// light taken as none, so that where things far apart in depth overlap in a reading no light comes through falsely.
const float MIN_VARIANCE = 0.02;
const float BLEED = 0.2;

// How much of the sun (or the moon) the point seen by this pixel sees, 0 to 1, and how far that is to be trusted, 0 to
// 1: not at all with no sun to cast shadows, off the shadow map, or past its edge. The map is blurred over a block, so
// this is the share of the light the block round the point gets (at most: where depths far apart overlap it errs
// toward light), and it changes smoothly as the sun goes over and as things move.
vec2 sunSeen(vec4 s) {
    if (s.w < 0.5) {
        return vec2(1.0, 0.0);
    }

    float edge = max(abs(s.x - 0.5), abs(s.y - 0.5)) * 2.0;
    float trust = 1.0 - smoothstep(0.86, 0.97, edge);
    if (trust <= 0.0 || s.z >= 1.0) {
        return vec2(1.0, 0.0);
    }

    // How far the light gets round the point, and how far the point is: lit if it is nearer the light than the mean,
    // and otherwise lit at most as Chebyshev's inequality allows for the spread of depths round it.
    vec2 m = textureLod(uShadowMoments, s.xy, 0.0).rg;
    float t = (max(s.z, 0.0) - 0.5) * uShadowInfo.x;
    if (t <= m.x) {
        return vec2(1.0, trust);
    }

    float variance = max(m.y - m.x * m.x, MIN_VARIANCE);
    float beyond = t - m.x;
    float seen = variance / (variance + beyond * beyond);
    return vec2(clamp((seen - BLEED) / (1.0 - BLEED), 0.0, 1.0), trust);
}

// Where to read a texture for this pixel. One without mipmaps is read texel for texel, as the game always drew it. One
// with them (the block atlas with Anisotropic Filtering on) is read smoothly, so it is still sharp up close: as
// Minecraft 26.1 reads its blocks (sampleNearest), the point is moved to the middle of its texel unless it is within half
// a pixel of the texel's edge, where it goes over to the next texel within that pixel; so a texel's edges are smooth but
// it is no blurrier, and from far off, where texels are smaller than pixels, the mipmaps and anisotropic filtering
// take over as the reading's footprint (du, dv) says.
vec2 texelPoint(vec2 uv, vec2 du, vec2 dv) {
    if (textureQueryLevels(uTexture) <= 1) {
        return uv;
    }

    vec2 pixelSize = 1.0 / vec2(textureSize(uTexture, 0));
    vec2 texelScreenSize = max(sqrt(du * du + dv * dv), vec2(1.0e-9));
    vec2 texel = uv / pixelSize;
    vec2 center = round(texel) - 0.5;
    vec2 offset = clamp((texel - center - 0.5) * pixelSize / texelScreenSize + 0.5, 0.0, 1.0);
    return (center + offset) * pixelSize;
}

void main() {
    vec4 color = v.color;
    // The texture's footprint, taken while every fragment of the quad is still running, for reading the texture and the
    // emission map further down only where something glows.
    vec2 uvDx = dFdx(v.uv);
    vec2 uvDy = dFdy(v.uv);
    vec2 uv = v.uv;
    if ((uFlags & FLAG_TEXTURE) != 0) {
        uv = texelPoint(v.uv, uvDx, uvDy);
        color *= textureGrad(uTexture, uv, uvDx, uvDy);
    }

    if ((uFlags & FLAG_ALPHA_TEST) != 0 && color.a <= uAlphaThreshold) {
        discard;
    }

    vec3 glow = vec3(0.0);
    if ((uFlags & FLAG_WORLD_LIGHT) != 0) {
        // A glowing surface lights itself, and leaves its colour in the glow buffer, brightest where it is brightest:
        // as much of it as its texture's emission map says glows (a torch's flame, not its stick).
        float emission = v.light.z / 15.0;
        if (emission > 0.0 && (uFlags & FLAG_TEXTURE) != 0) {
            emission *= textureGrad(uEmission, uv, uvDx, uvDy).r;
        }

        color.rgb *= mix(worldLight(v.light.x, v.light.y, v.normal, v.light.w, sunSeen(v.shadow)), vec3(1.0), emission);
        float peak = max(color.r, max(color.g, color.b));
        glow = color.rgb * (emission * smoothstep(0.25, 0.9, peak));
    }

    if ((uFlags & FLAG_FOG) != 0) {
        float visibility;
        color.rgb = applyFog(color.rgb, v.eye, uFog, uFogColor, visibility);
        glow *= visibility;
    }

    fragColor = color;
    fragGlow = vec4(glow, color.a);
}
