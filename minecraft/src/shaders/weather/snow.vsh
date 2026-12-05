#version 460 core
// Falling snow, flake by flake (SnowFall.java). Each instance is one flake, made up here from its number alone: its place
// in a box round the camera, which wraps round as the camera moves so that the flakes lie still in the world as it
// walks through them, its size, how fast it falls and how it flutters. The flakes drift with the wind and its gusts,
// sway together in the air's eddies and each go round in a little spiral as they fall. They are lit by the light where
// they are, the torches' and the moving lights' as well as the sky's; and as real snow does under a street lamp, a
// flake between the eye and a light shines with the light coming through it. They show only where snow falls, over
// snowy ground with the sky open above, and fade out just above where they land, toward the edge of the box and right
// at the eyes. A flake too small for a pixel and a half is drawn that big, and as much fainter, so that the distant
// ones neither flicker nor vanish.
#include "frame.glsl"
#include "atmosphere.glsl"
#include "lighting.glsl"

// The light volume round the camera, as core.vsh reads it (see there).
layout(binding = 3) uniform sampler3D uWorldLight;
layout(binding = 4) uniform sampler3D uDynamic;
layout(binding = 6) uniform sampler3D uFalling;
// The 64 by 64 columns round the camera, by x and z & 63: r how high the snow falls to there (Level.getTopSolidBlock,
// out of 255), g whether it snows there (1) or not (0).
layout(binding = 7) uniform sampler2D uColumns;

uniform mat4 uModelView;
uniform mat4 uProjection;
uniform vec4 uFog;
uniform vec3 uFogColor;
// xyz: the box the flakes wrap round in, in blocks; w: the share of them that fall, 0 to 1, as much as it snows.
uniform vec4 uBox;
// xyz: where the camera is in the box (its place in the world modulo the box); w: the number of this box's first flake.
uniform vec4 uBoxCamera;
// How far the wind has carried the snow (modulo the box) in x and z, in blocks.
uniform vec2 uCarried;
// How far each of the 16 kinds of flake has fallen (modulo the box), in blocks, and how far round it has gone in its
// flutter, in radians.
uniform float uFallen[16];
uniform float uTurned[16];
// xyz: how far on the air's eddies are, in radians; w: how far they move the flakes, in blocks.
uniform vec4 uEddies;
// The camera's block column, x and z & 63; and where in it the camera is: x and z from its corner, 0 to 1, y its height.
uniform ivec2 uColumn;
uniform vec3 uCameraAt;
// The light at the camera (sky and block, 0 to 15), for while the light volume does not hold the world.
uniform vec2 uLightHere;

out SnowData {
    vec4 color;    // premultiplied by its alpha
    vec4 glow;     // likewise
    vec2 corner;   // -1 to 1 across the quad
} v;

const vec3 VOLUME_SIZE = vec3(256.0, 128.0, 256.0);
const vec3 SNOW = vec3(0.94, 0.96, 1.0);

uint hash(uint x) {
    x ^= x >> 16;
    x *= 0x7FEB352Du;
    x ^= x >> 15;
    x *= 0x846CA68Bu;
    x ^= x >> 16;
    return x;
}

// The next of a flake's random numbers, 0 to 1.
float random(inout uint seed) {
    seed = hash(seed);
    return float(seed >> 8) / 16777216.0;
}

// The sky light and block light where a flake is (0 to 15), as core.vsh reads them for a particle: blended over the
// open cells round it, the moving lights' too.
vec2 lightAt(vec3 rel) {
    if (uVolume.w < 0.5) {
        return uLightHere;
    }

    vec3 p = (uVolume.xyz + rel) / VOLUME_SIZE;
    vec4 world = textureLod(uWorldLight, p, 0.0);
    vec4 falling = textureLod(uFalling, p, 0.0);
    float open = world.b - falling.b;
    if (open <= 0.02) {
        return vec2(0.0);
    }

    vec2 light = max(world.rg - falling.rg, 0.0) / open * 15.0;
    light.y = max(light.y, textureLod(uDynamic, p, 0.0).r / open * (255.0 / 16.0));
    return light;
}

// The block light at a point, torches and moving lights both, 0 to 15.
float torchLevel(vec3 rel) {
    vec3 p = (uVolume.xyz + rel) / VOLUME_SIZE;
    vec4 world = textureLod(uWorldLight, p, 0.0);
    return max(world.g, textureLod(uDynamic, p, 0.0).r * (255.0 / 240.0)) / max(world.b, 0.02) * 15.0;
}

// How much more of a light in the direction toward (a unit vector) comes through a flake to an eye looking along view
// (likewise) than it would from all round: snow sends light on mostly the way it was going (a Henyey-Greenstein lobe of
// strength g), so a flake between the eye and a lamp shines and one beside it less.
float onward(vec3 view, vec3 toward, float g) {
    float gg = g * g;
    return (1.0 - gg) / pow(1.0 + gg - 2.0 * g * dot(view, toward), 1.5);
}

// How much a flake at rel shows for where it is: where the sky is open above it over snowy ground, fading out over the
// last bit above where the snow lands, and blended between the columns round it so that it fades rather than vanishes
// as it drifts in under a roof or off the edge of the snow.
float openSky(vec3 rel) {
    vec2 at = uCameraAt.xz + rel.xz - 0.5;
    vec2 base = floor(at);
    vec2 f = at - base;
    ivec2 c = uColumn + ivec2(base);
    float y = uCameraAt.y + rel.y;
    float shown = 0.0;
    for (int dz = 0; dz < 2; dz++) {
        for (int dx = 0; dx < 2; dx++) {
            vec2 column = texelFetch(uColumns, (c + ivec2(dx, dz)) & 63, 0).rg;
            float top = column.r * 255.0;
            float w = (dx == 0 ? 1.0 - f.x : f.x) * (dz == 0 ? 1.0 - f.y : f.y);
            shown += w * column.g * smoothstep(top, top + 0.4, y);
        }
    }

    return shown;
}

void main() {
    uint seed = hash(uint(gl_InstanceID) + uint(uBoxCamera.w) * 0x9E3779B9u);
    vec3 start = vec3(random(seed), random(seed), random(seed));
    int kind = int(hash(seed) & 15u);
    float size = random(seed);
    size = mix(0.035, 0.085, size * size);
    if (random(seed) > 0.96) {
        // Now and then a clump of flakes stuck together.
        size *= 1.6;
    }

    float share = random(seed);
    float spiral = mix(0.04, 0.2, random(seed));
    float spiralAt = random(seed) * 6.2831853;
    float glint = random(seed) * 6.2831853;

    // Where it is in the box: where it started, carried by the wind and fallen as far as its kind has.
    vec3 box = uBox.xyz;
    vec3 q = start * box;
    q.y -= uFallen[kind];
    q.xz += uCarried;
    // The air's eddies move the flakes near each other together, this way and that; they repeat with the box, so that
    // a flake wrapping round goes on swaying as it did.
    vec3 k = 6.2831853 / box;
    vec3 e = uEddies.xyz;
    vec3 sway = vec3(
        sin(q.y * k.y * 2.0 + q.z * k.z + e.x) + 0.5 * sin(q.x * k.x * 3.0 - q.y * k.y + e.z),
        0.3 * sin(q.x * k.x * 2.0 + q.z * k.z * 2.0 + e.y),
        sin(q.y * k.y * 2.0 - q.x * k.x + e.y) + 0.5 * sin(q.z * k.z * 3.0 + q.y * k.y + e.x)
    ) * uEddies.w;
    // And it goes round in its own little spiral as it falls.
    float turn = uTurned[kind] + spiralAt;
    vec3 flutter = vec3(cos(turn), 0.0, sin(turn)) * spiral;
    vec3 rel = mod(q - uBoxCamera.xyz + box * 0.5, box) - box * 0.5 + sway + flutter;

    // How much of it shows: only so much of the snow falls as the weather says; it fades out toward the edge of the
    // box, where it wraps round, and right at the eyes; and it shows only where snow falls.
    float shown = clamp((uBox.w * 1.08 - share) * 12.0, 0.0, 1.0);
    shown *= 1.0 - smoothstep(0.7, 0.92, length(rel.xz) / (box.x * 0.5));
    shown *= 1.0 - smoothstep(0.75, 0.95, abs(rel.y) / (box.y * 0.5));
    float dist = length(rel);
    shown *= smoothstep(0.15, 0.6, dist);
    if (shown > 0.002) {
        shown *= openSky(rel);
    }

    if (shown <= 0.002) {
        // Nothing to draw: all four corners in one place, outside the view.
        gl_Position = vec4(0.0, 0.0, 2.0, 1.0);
        v.color = vec4(0.0);
        v.glow = vec4(0.0);
        v.corner = vec2(0.0);
        return;
    }

    // Its light: the sky's, the sun's or the moon's, and the torches'; light behind it comes through it toward the eye.
    vec2 light = lightAt(rel);
    vec3 view = rel / dist;
    // A flake falls only where the sky is open above it, so it sees the sun (or the moon) as the open ground does.
    vec2 sun = vec2(smoothstep(11.5, 15.0, light.x), 1.0);
    vec3 sky = worldLight(light.x, 0.0, vec3(0.0), 0.0, sun);
    vec3 torch = max(worldLight(light.x, light.y, vec3(0.0), 0.0, sun) - sky, 0.0);
    // Snow is whiter than anything round it, lit from the snowy ground below as well as from above: in the open a
    // flake is nearly as light as the falling snow the fog is paled with far off (uSnow), so the flakes near the eye
    // are of a piece with the haze of them further away.
    sky = max(sky * 1.15, uSnow.rgb * (0.85 * sun.x));
    float through = 1.0;
    if (light.y > 0.5 && uVolume.w > 0.5) {
        // The way to the light the block light comes from: the way it rises fastest.
        const float D = 0.5;
        vec3 slope = vec3(
            torchLevel(rel + vec3(D, 0.0, 0.0)) - torchLevel(rel - vec3(D, 0.0, 0.0)),
            torchLevel(rel + vec3(0.0, D, 0.0)) - torchLevel(rel - vec3(0.0, D, 0.0)),
            torchLevel(rel + vec3(0.0, 0.0, D)) - torchLevel(rel - vec3(0.0, 0.0, D))
        ) / (2.0 * D);
        float steep = length(slope);
        if (steep > 0.01) {
            through = mix(1.0, onward(view, slope / steep, 0.5), 0.6 * min(steep, 1.0));
        }
    }

    float sunThrough = mix(1.0, onward(view, uLightDir.xyz, 0.6), 0.3 * smoothstep(11.5, 15.0, light.x));
    // A flake turning over as it falls catches the light now and then: a glint, brief, from the sun where it is out
    // and from a light nearby.
    float glinting = pow(max(sin(uTurned[kind] * 2.3 + glint), 0.0), 24.0);
    float sunOut = smoothstep(11.5, 15.0, light.x) * dot(uSunLight.rgb, vec3(0.3333));
    // And it sends a torch's light on brightly.
    vec3 color = SNOW * (sky * sunThrough * (1.0 + 0.8 * glinting * sunOut) + torch * through * (1.8 + 1.2 * glinting));
    vec3 glow = torch * through * (smoothstep(0.3, 0.9, max(torch.r, max(torch.g, torch.b))) * 0.45 + glinting * 0.5);
    color = min(color, vec3(1.0));

    vec4 eye = uModelView * vec4(rel, 1.0);
    float visibility;
    color = applyFog(color, eye.xyz, uFog, uFogColor, visibility);
    glow *= visibility;

    // A quad facing the eye, a flake across; never less than a pixel and a half, and as much fainter for it.
    // Pixels across something a block wide a block from the eye.
    float focal = uProjection[1][1] * uViewport.y * 0.5;
    float depth = max(-eye.z, 0.05);
    float pixels = size * focal / depth;
    float drawn = max(pixels, 1.5);
    float cover = pixels / drawn;
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 2.0 - 1.0;
    eye.xy += corner * (0.5 * drawn * depth / focal);
    gl_Position = uProjection * eye;
    // Right at the eye a flake is a large soft blur, as out of focus, and as much fainter as it is larger.
    float alpha = shown * cover * cover * 0.95 * clamp(24.0 / pixels, 0.3, 1.0);
    v.color = vec4(color * alpha, alpha);
    v.glow = vec4(glow * alpha, alpha);
    v.corner = corner;
}
