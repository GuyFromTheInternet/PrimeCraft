#version 460 core
// Everything the game draws through RenderSystem: blocks, entities, particles, the interface. Does what OpenGL's fixed
// pipeline did for the old code (matrices, the texture matrix, item lighting) and hands the world's light on to
// core.fsh; for lines, core_lines.gsh comes in between.
#include "frame.glsl"

#ifdef TERRAIN
// The world's terrain is drawn many sections to a multi-draw: each vertex is relative to its section's corner, and the
// corner, relative to the camera, comes one to a draw (RenderSystem.drawTerrain). The rest reads the sum as aPosition.
layout(location = 0) in vec3 aSectionPosition;
layout(location = 5) in vec3 aSectionOffset;
#define aPosition (aSectionPosition + aSectionOffset)
#else
layout(location = 0) in vec3 aPosition;
#endif
layout(location = 1) in vec2 aUV;
layout(location = 2) in vec4 aColor;
layout(location = 3) in vec3 aNormal;
layout(location = 4) in vec2 aLight;

uniform mat4 uModelView;
uniform mat4 uProjection;
uniform mat3 uNormalMatrix;
uniform mat4 uTextureMatrix;
uniform int uFlags;
uniform vec3 uItemLight0;
uniform vec3 uItemLight1;
// Where to read the world's light for all of a draw, relative to the camera, if w is 1, rather than at each vertex: the
// hand in first person reads it at the eyes, which are never inside a wall the hand may reach into (RenderSystem.setLightPoint).
uniform vec4 uLightPoint;
// The light volume round the camera (LightVolume.java), a cell a block. The world's light: its sky and block light (0
// to 1 for levels 0 to 15) times whether the cell is open, then whether it is open, then, out of 255, 1 if its block
// hides the corners round it and 2 if it walls off a corner's place (see Place). The moving lights (a torch in a hand,
// a burning zombie): their level times 16, out of 255, in open cells only. Both are read blended over the cells round
// a point and divided by the share of open cells in the blend, so that only open cells count, as smooth lighting
// counts only the open blocks round a corner: a wall neither darkens what is beside it nor lets light through. The
// falling blocks where they are this frame, as blocks there (LightVolume.moveFallingBlocks): how much less sky light and
// block light each cell has with them (0 to 1 for levels 0 to 15, of the cell as a whole), and how much of it they fill.
layout(binding = 3) uniform sampler3D uWorldLight;
layout(binding = 4) uniform sampler3D uDynamic;
layout(binding = 6) uniform sampler3D uFalling;
out VertexData {
    vec4 color;
    vec2 uv;
    vec3 eye;
    vec3 normal;
    vec4 light;
    vec4 shadow;
} v;

const vec3 VOLUME_SIZE = vec3(256.0, 128.0, 256.0);
// How far out from a surface its light is read, in blocks: half a block out is the middle of the cells in front of a
// block's face, so that at a corner the reading takes in the four blocks round it, as smooth lighting does.
const float OUT = 0.5;

// Where a point reads the sun's shadow map, in blocks out from it: toward the light for what is lit from all round (a
// plant, a particle, a drop of rain), clear of whatever it is part of so that it does not shade itself; along the
// normal for a face, a little for one facing up or down, so that shadows on the ground start where what casts them
// stands, and further for a side, so that the reading round it, a block across, does not take in its own block.
const float LIFT = 0.6;
const float FLAT_OUT = 0.15;
const float SIDE_OUT = 0.5;

// One of the places round a corner of a face of the world's blocks, from the light volume, for the corner to be lit
// again as TileRenderer.lightCorners lit it, but with the falling blocks as blocks where they are.
struct Place {
    vec2 light;    // its sky light and block light, 0 to 15 (none in a closed place)
    vec2 lit;      // the same with the falling blocks as blocks where they are, in the part of it they leave open
    float hides;   // 1 if its block hides the corner from the light all round (ambient occlusion)
    float walls;   // 1 if its block walls off the place between it and the other place beside the front one
    float filled;  // how much of it the falling blocks fill, 0 to 1
};

ivec3 volumeCell(ivec3 cell) {
    return ivec3(cell.x & 255, clamp(cell.y, 0, 127), cell.z & 255);
}

// The light of the part of a cell the falling blocks leave open, with them as blocks: what they leave of its light (the
// world's, rg 0 to 1), over the share of it they leave open, an eighth at least: a cell they all but fill is all but
// hidden. Never more than it has without them.
vec2 openLight(vec2 world, vec4 falling) {
    return min(max(world - falling.rg, 0.0) * 15.0 / max(1.0 - falling.b, 0.125), world * 15.0);
}

Place readPlace(ivec3 cell) {
    ivec3 at = volumeCell(cell);
    vec4 world = texelFetch(uWorldLight, at, 0);
    vec4 falling = texelFetch(uFalling, at, 0);
    int flags = int(world.a * 255.0 + 0.5);
    return Place(world.rg * 15.0, openLight(world.rg, falling), float(flags & 1), float(flags >> 1 & 1), falling.b);
}

// A place's light as a corner takes it: its own, or the front place's if it has none (a solid block).
vec2 blendLight(vec2 own, vec2 front) {
    return mix(own, front, clamp(1.0 - (own.x + own.y) * 16.0, 0.0, 1.0));
}

void main() {
    vec4 eye = uModelView * vec4(aPosition, 1.0);
    gl_Position = uProjection * eye;
    v.eye = eye.xyz;
    v.uv = (uTextureMatrix * vec4(aUV, 0.0, 1.0)).xy;
    vec4 color = aColor;
    vec3 n = vec3(0.0);
    if ((uFlags & (FLAG_ITEM_LIGHT | FLAG_WORLD_LIGHT)) != 0 && dot(aNormal, aNormal) > 1.0e-4) {
        vec3 eyeNormal = normalize(uNormalMatrix * aNormal);
        if ((uFlags & FLAG_WORLD_LIGHT) != 0) {
            n = mat3(uViewInverse) * eyeNormal;
        } else {
            // Two white lights, as Lighting.turnOn() set them up: 0.4 from all round and 0.6 from each.
            float d = 0.4 + 0.6 * max(dot(eyeNormal, uItemLight0), 0.0) + 0.6 * max(dot(eyeNormal, uItemLight1), 0.0);
            color.rgb = min(color.rgb * d, vec3(1.0));
        }
    }

    v.color = color;
    v.normal = n;
    // Sky light and block light (0 to 15), how strongly the surface glows by itself (0 to 15), and how much of the
    // corner the blocks around it hide (0 to 1, from sixteenths of the four places round it): see LightColor. The first
    // short is read unsigned: its top bits say where a corner's places are.
    float lightLow = aLight.x < 0.0 ? aLight.x + 65536.0 : aLight.x;
    vec4 light = vec4(mod(aLight.y, 256.0) / 16.0, mod(lightLow, 256.0) / 16.0, mod(floor(lightLow / 256.0), 16.0), floor(aLight.y / 256.0) / 64.0);
    int place = int(lightLow) >> 12 & 15;
    v.shadow = vec4(0.0);
    if ((uFlags & FLAG_WORLD_LIGHT) != 0) {
        vec3 rel = (uViewInverse * eye).xyz;
        bool atPoint = uLightPoint.w > 0.5;
        // The light volume, read half a block out from the surface: at a block's corner, the middle of the four cells
        // in front of the face round the corner. Trusted out to where the camera is sure to be well inside it.
        vec3 reading = atPoint ? uLightPoint.xyz : rel + n * OUT;
        float trust = uVolume.w * (1.0 - smoothstep(96.0, 112.0, max(abs(reading.x), abs(reading.z))));
        if (trust > 0.0) {
            vec3 p = (uVolume.xyz + reading) / VOLUME_SIZE;
            vec4 world = textureLod(uWorldLight, p, 0.0);
            // The falling blocks count as blocks: what they fill is left out of the blend, as a block's place is, and
            // the cells round them have the light they leave them.
            vec4 falling = textureLod(uFalling, p, 0.0);
            if (world.b - falling.b > 0.02) {
                float open = 1.0 / (world.b - falling.b);
                if ((uFlags & FLAG_SMOOTH_LIGHT) != 0) {
                    // An entity, a particle, the rain: lit by the light round each of its corners, which changes
                    // smoothly as it moves, rather than by the one block it is in.
                    light.xy = mix(light.xy, max(world.rg - falling.rg, 0.0) * open * 15.0, trust);
                }

                // The moving lights brighten the block light as a light placed where they are would.
                light.y = max(light.y, textureLod(uDynamic, p, 0.0).r * open * (255.0 / 16.0));
            }

            if ((uFlags & FLAG_TERRAIN) != 0 && place != 0 && !atPoint && dot(n, n) > 0.25) {
                // A corner of a face of the world's blocks, shaded by the falling blocks round it as by the blocks they
                // were and will be. Its light says which way from it the place in front of the face lies, along the
                // face's two axes, and for one lit smoothly which of those is lightCorners' U (LightColor.placed).
                vec3 face = abs(round(n));
                vec3 axis1 = face.x > 0.5 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);
                vec3 axis2 = face.z > 0.5 ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0);
                vec3 step1 = (place & 2) != 0 ? axis1 : -axis1;
                vec3 step2 = (place & 4) != 0 ? axis2 : -axis2;
                ivec3 front = ivec3(floor(uVolume.xyz + rel + n * 0.5 + (step1 + step2) * 0.25));
                if ((place & 1) == 0) {
                    // Lit flat, by the place in front of the face alone: as it is with the falling blocks as blocks.
                    if (dot(texelFetch(uFalling, volumeCell(front), 0).rgb, vec3(1.0)) > 0.0) {
                        Place pf = readPlace(front);
                        light.xy = max(light.xy + (pf.lit - pf.light) * trust, vec2(0.0));
                    }
                } else if (dot(textureLod(uFalling, (vec3(front) + 0.5 - (step1 + step2) * 0.5) / VOLUME_SIZE, 0.0).rgb, vec3(1.0)) > 0.0) {
                    // Lit smoothly, and falling blocks in or over the four places round the corner (read all at once).
                    Place pf = readPlace(front);
                    Place p1 = readPlace(front - ivec3(step1));
                    Place p2 = readPlace(front - ivec3(step2));
                    Place pd = readPlace(front - ivec3(step1) - ivec3(step2));
                    Place pu = p1;
                    Place pv = p2;
                    if ((place & 8) != 0) {
                        pu = p2;
                        pv = p1;
                    }

                    // The corner as the mesh has it, from the places as they are: two walled off on both sides of the
                    // front one stand the U side for the place between them...
                    vec2 lf = pf.light;
                    vec2 lu = blendLight(pu.light, lf);
                    float walled = pu.walls * pv.walls;
                    vec2 before = lu + blendLight(pv.light, lf) + mix(blendLight(pd.light, lf), lu, walled) + lf;
                    float hiddenBefore = pu.hides + pv.hides + mix(pd.hides, pu.hides, walled) + pf.hides;
                    // ...and as it would be with the falling blocks as blocks: where they fill a place it hides the
                    // corner, walls it off and takes the front place's light, as a block does, and the rest of every
                    // place has the light they leave it.
                    vec2 kf = pf.lit;
                    vec2 ku = mix(blendLight(pu.lit, kf), kf, pu.filled);
                    vec2 kv = mix(blendLight(pv.lit, kf), kf, pv.filled);
                    vec2 kd = mix(blendLight(pd.lit, kf), kf, pd.filled);
                    float hu = max(pu.hides, pu.filled);
                    float walledAfter = max(pu.walls, pu.filled) * max(pv.walls, pv.filled);
                    vec2 after = ku + kv + mix(kd, ku, walledAfter) + kf;
                    float hiddenAfter = hu + max(pv.hides, pv.filled) + mix(max(pd.hides, pd.filled), hu, walledAfter) + max(pf.hides, pf.filled);
                    light.xy = max(light.xy + (after - before) * (0.25 * trust), vec2(0.0));
                    light.w = clamp(light.w + (hiddenAfter - hiddenBefore) * (0.25 * trust), 0.0, 1.0);
                }
            }
        }

        // Where on the sun's shadow map the point is, read for each pixel in core.fsh, so that shadows glide over the
        // faces they fall on rather than going over from corner to corner. Faces are flat and the map is drawn
        // straight down the light's way, so this is exact between the corners.
        if (uShadowInfo.y > 0.0) {
            vec3 away = dot(n, n) < 0.25 ? vec3(0.0, uShadowInfo.z, uShadowInfo.w) * LIFT : n * mix(FLAT_OUT, SIDE_OUT, 1.0 - abs(n.y));
            v.shadow = vec4((uShadow * vec4(atPoint ? uLightPoint.xyz : rel + away, 1.0)).xyz, 1.0);
        }
    }

    v.light = light;
}
