// Everything the game draws through the core pipeline: blocks, entities, particles, the interface (Java: core.vsh,
// core_lines.gsh and core.fsh). The vertex stage does what OpenGL's fixed pipeline did for the old code (matrices, the
// texture matrix, item lighting) and hands the world's light on to the fragment stage, which colours it: the texture,
// the alpha test, the world's light, the fog with the far edge of the world fading into the sky behind it, fading in
// what is new to the view, and the glow that light sources leave in the second colour target for the bloom, where their
// textures' emission maps let them.
//
// Programs made from this file (pc_render::gpu::pipelines::Program):
// - core: vs_main, with fs_main for the scene target (colour and glow) or fs_single for one colour target;
// - core lines: vs_lines, which does core_lines.gsh's work in the vertex stage, since WGSL has no geometry shaders;
// - terrain, built with TERRAIN: vs_main reading each vertex relative to its section's corner.
//
// Bindings (pc_render::gpu::bindings documents them): group 0 the frame, group 1 the draw (a dynamic offset into a
// buffer of Draw), group 2 the material (texture, emission map, sampler). The vertex layout is
// pc_render::gpu::vertex_layout's. Positions are worked out in OpenGL's clip space, as the Java renderer had them, and
// handed to wgpu as OpenGL's window took them (toWgpuClip) as each vertex leaves the stage.
//
// Built with GL_DEPTH where the device can clamp depth and clip by clip distances (pc_render::gpu::gl_depth): the
// depth is then OpenGL's to the bit.
#ifdef GL_DEPTH
enable clip_distances;
#endif
#include "frame.wgsl"
#include "world_inputs.wgsl"
#include "atmosphere.wgsl"
#include "lighting.wgsl"

// The state of one draw: RenderSystem's uniforms (Java's uModelView ... uFade) and the values of the attributes a
// draw's vertices do not carry, which OpenGL took from its current vertex attributes. Must match
// pc_render::gpu::state::DrawUniforms.
struct Draw {
    modelView: mat4x4<f32>,
    projection: mat4x4<f32>,
    textureMatrix: mat4x4<f32>,
    normalMatrix: mat3x3<f32>,
    // x start, y end, z density, w mode: see applyFog in atmosphere.wgsl.
    fog: vec4<f32>,
    fogColor: vec4<f32>,
    itemLight0: vec4<f32>,
    itemLight1: vec4<f32>,
    // Where to read the world's light for all of a draw, relative to the camera, if w is 1, rather than at each vertex:
    // the hand in first person reads it at the eyes, which are never inside a wall the hand may reach into
    // (RenderSystem.setLightPoint).
    lightPoint: vec4<f32>,
    // Lines: width in pixels, then the viewport's width and height.
    line: vec4<f32>,
    color: vec4<f32>,
    normal: vec4<f32>,
    // The light's two shorts as OpenGL's current attribute had them: light & 0xFFFF, light >>> 16.
    light: vec4<f32>,
    flags: i32,
    alphaThreshold: f32,
    // How far what is drawn has faded in, 0 to 1 (RenderSystem.setFade); the terrain's sections each bring their own too.
    fade: f32,
    // Which of the optional attributes the vertices carry: VertexLayout's HAS_ bits.
    attributes: u32,
};

@group(1) @binding(0) var<uniform> draw: Draw;

@group(2) @binding(0) var texture: texture_2d<f32>;
// How strongly each pixel of the texture shines by itself, when the surface does (RenderSystem.EMISSION_UNIT).
@group(2) @binding(1) var emission: texture_2d<f32>;
@group(2) @binding(2) var textureSampler: sampler;

const HAS_UV: u32 = 2u;
const HAS_COLOR: u32 = 4u;
const HAS_NORMAL: u32 = 8u;
const HAS_LIGHT: u32 = 16u;

struct VertexIn {
#ifdef TERRAIN
    // The world's terrain is drawn many sections to a multi-draw: each vertex is relative to its section's corner, and
    // the corner, relative to the camera, comes one to a draw (an instance attribute), with how far the section has
    // faded in as w. The rest reads the sum as the position.
    @location(0) sectionPosition: vec3<f32>,
    @location(5) sectionOffset: vec4<f32>,
#else
    @location(0) position: vec3<f32>,
#endif
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) normal: vec4<f32>,
    @location(4) light: vec2<i32>,
};

struct VertexData {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) eye: vec3<f32>,
    @location(3) normal: vec3<f32>,
    @location(4) light: vec4<f32>,
    @location(5) shadow: vec4<f32>,
#ifdef TERRAIN
    @location(6) @interpolate(flat) sectionFade: f32,
#endif
};

// A vertex's attributes, with those the draw does not carry taken from its current values, as OpenGL did for vertex
// arrays left off.
struct Attributes {
    position: vec3<f32>,
    uv: vec2<f32>,
    color: vec4<f32>,
    normal: vec3<f32>,
    light: vec2<f32>,
};

fn attributes(position: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, normal: vec4<f32>, light: vec2<i32>) -> Attributes {
    var a: Attributes;
    a.position = position;
    a.uv = select(vec2<f32>(0.0), uv, (draw.attributes & HAS_UV) != 0u);
    a.color = select(draw.color, color, (draw.attributes & HAS_COLOR) != 0u);
    a.normal = select(draw.normal.xyz, normal.xyz, (draw.attributes & HAS_NORMAL) != 0u);
    a.light = select(draw.light.xy, vec2<f32>(light), (draw.attributes & HAS_LIGHT) != 0u);
    return a;
}

const VOLUME_SIZE = vec3<f32>(256.0, 128.0, 256.0);
// How far out from a surface its light is read, in blocks: half a block out is the middle of the cells in front of a
// block's face, so that at a corner the reading takes in the four blocks round it, as smooth lighting does.
const OUT: f32 = 0.5;

// Where a point reads the sun's shadow map, in blocks out from it: toward the light for what is lit from all round (a
// plant, a particle, a drop of rain), clear of whatever it is part of so that it does not shade itself; along the
// normal for a face, a little for one facing up or down, so that shadows on the ground start where what casts them
// stands, and further for a side, so that the reading round it, a block across, does not take in its own block.
const LIFT: f32 = 0.6;
const FLAT_OUT: f32 = 0.15;
const SIDE_OUT: f32 = 0.5;

// One of the places round a corner of a face of the world's blocks, from the light volume, for the corner to be lit
// again as TileRenderer.lightCorners lit it, but with the falling blocks as blocks where they are.
struct Place {
    light: vec2<f32>,   // its sky light and block light, 0 to 15 (none in a closed place)
    lit: vec2<f32>,     // the same with the falling blocks as blocks where they are, in the part of it they leave open
    hides: f32,         // 1 if its block hides the corner from the light all round (ambient occlusion)
    walls: f32,         // 1 if its block walls off the place between it and the other place beside the front one
    filled: f32,        // how much of it the falling blocks fill, 0 to 1
};

fn volumeCell(cell: vec3<i32>) -> vec3<i32> {
    return vec3<i32>(cell.x & 255, clamp(cell.y, 0, 127), cell.z & 255);
}

// The light of the part of a cell the falling blocks leave open, with them as blocks: what they leave of its light (the
// world's, rg 0 to 1), over the share of it they leave open, an eighth at least: a cell they all but fill is all but
// hidden. Never more than it has without them.
fn openLight(world: vec2<f32>, fallingCell: vec4<f32>) -> vec2<f32> {
    return min(max(world - fallingCell.rg, vec2<f32>(0.0)) * 15.0 / max(1.0 - fallingCell.b, 0.125), world * 15.0);
}

fn readPlace(cell: vec3<i32>) -> Place {
    let at = volumeCell(cell);
    let world = textureLoad(worldLightVolume, at, 0);
    let fallingCell = textureLoad(falling, at, 0);
    let flags = i32(world.a * 255.0 + 0.5);
    return Place(world.rg * 15.0, openLight(world.rg, fallingCell), f32(flags & 1), f32((flags >> 1u) & 1), fallingCell.b);
}

// A place's light as a corner takes it: its own, or the front place's if it has none (a solid block).
fn blendLight(own: vec2<f32>, front: vec2<f32>) -> vec2<f32> {
    return mix(own, front, clamp(1.0 - (own.x + own.y) * 16.0, 0.0, 1.0));
}

// core.vsh's main, in OpenGL's clip space: everything but the terrain's section fade.
fn coreVertex(a: Attributes) -> VertexData {
    var v: VertexData;
    let eye = draw.modelView * vec4<f32>(a.position, 1.0);
    v.position = draw.projection * eye;
    v.eye = eye.xyz;
    v.uv = (draw.textureMatrix * vec4<f32>(a.uv, 0.0, 1.0)).xy;
    var color = a.color;
    var n = vec3<f32>(0.0);
    if ((draw.flags & (FLAG_ITEM_LIGHT | FLAG_WORLD_LIGHT)) != 0 && dot(a.normal, a.normal) > 1.0e-4) {
        let eyeNormal = normalize(draw.normalMatrix * a.normal);
        if ((draw.flags & FLAG_WORLD_LIGHT) != 0) {
            // As long as it came: a shorter one is lit partly from all round (see facedBy in frame.wgsl).
            n = mat3Of(frame.viewInverse) * eyeNormal * min(length(a.normal), 1.0);
        } else {
            // Two white lights, as Lighting.turnOn() set them up: 0.4 from all round and 0.6 from each.
            let d = 0.4 + 0.6 * max(dot(eyeNormal, draw.itemLight0.xyz), 0.0)
                + 0.6 * max(dot(eyeNormal, draw.itemLight1.xyz), 0.0);
            color = vec4<f32>(min(color.rgb * d, vec3<f32>(1.0)), color.a);
        }
    }

    v.color = color;
    v.normal = n;
    // Sky light and block light (0 to 15), how strongly the surface glows by itself (0 to 15), and how much of the
    // corner the blocks around it hide (0 to 1, from sixteenths of the four places round it): see LightColor. The first
    // short is read unsigned: its top bits say where a corner's places are.
    var lightLow = a.light.x;
    if (a.light.x < 0.0) {
        lightLow = a.light.x + 65536.0;
    }
    var light = vec4<f32>(
        glMod(a.light.y, 256.0) / 16.0,
        glMod(lightLow, 256.0) / 16.0,
        glMod(floor(lightLow / 256.0), 16.0),
        floor(a.light.y / 256.0) / 64.0,
    );
    let place = (i32(lightLow) >> 12u) & 15;
    v.shadow = vec4<f32>(0.0);
    if ((draw.flags & FLAG_WORLD_LIGHT) != 0) {
        let rel = (frame.viewInverse * eye).xyz;
        let atPoint = draw.lightPoint.w > 0.5;
        // The light volume, read half a block out from the surface: at a block's corner, the middle of the four cells
        // in front of the face round the corner. Trusted out to where the camera is sure to be well inside it.
        let faced = facedBy(n);
        var nn = vec3<f32>(0.0);
        if (faced > 0.0) {
            nn = normalize(n);
        }
        var reading = rel + nn * (OUT * faced);
        if (atPoint) {
            reading = draw.lightPoint.xyz;
        }
        let trust = frame.volume.w * (1.0 - smoothstep(96.0, 112.0, max(abs(reading.x), abs(reading.z))));
        if (trust > 0.0) {
            let p = (frame.volume.xyz + reading) / VOLUME_SIZE;
            let world = textureSampleLevel(worldLightVolume, volumeSampler, p, 0.0);
            // The falling blocks count as blocks: what they fill is left out of the blend, as a block's place is, and
            // the cells round them have the light they leave them.
            let fallingHere = textureSampleLevel(falling, volumeSampler, p, 0.0);
            if (world.b - fallingHere.b > 0.02) {
                let open = 1.0 / (world.b - fallingHere.b);
                if ((draw.flags & FLAG_SMOOTH_LIGHT) != 0) {
                    // An entity, a particle, the rain: lit by the light round each of its corners, which changes
                    // smoothly as it moves, rather than by the one block it is in.
                    let smoothed = max(world.rg - fallingHere.rg, vec2<f32>(0.0)) * open * 15.0;
                    light = vec4<f32>(mix(light.xy, smoothed, trust), light.zw);
                }

                // The moving lights brighten the block light as a light placed where they are would.
                light.y = max(light.y, textureSampleLevel(dynamicLight, volumeSampler, p, 0.0).r * open * (255.0 / 16.0));
            }

            if ((draw.flags & FLAG_TERRAIN) != 0 && place != 0 && !atPoint && dot(n, n) > 0.25) {
                // A corner of a face of the world's blocks, shaded by the falling blocks round it as by the blocks they
                // were and will be. Its light says which way from it the place in front of the face lies, along the
                // face's two axes, and for one lit smoothly which of those is lightCorners' U (LightColor.placed).
                let face = abs(round(n));
                let axis1 = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), face.x > 0.5);
                let axis2 = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 1.0, 0.0), face.z > 0.5);
                let step1 = select(-axis1, axis1, (place & 2) != 0);
                let step2 = select(-axis2, axis2, (place & 4) != 0);
                let front = vec3<i32>(floor(frame.volume.xyz + rel + n * 0.5 + (step1 + step2) * 0.25));
                if ((place & 1) == 0) {
                    // Lit flat, by the place in front of the face alone: as it is with the falling blocks as blocks.
                    if (dot(textureLoad(falling, volumeCell(front), 0).rgb, vec3<f32>(1.0)) > 0.0) {
                        let pf = readPlace(front);
                        light = vec4<f32>(max(light.xy + (pf.lit - pf.light) * trust, vec2<f32>(0.0)), light.zw);
                    }
                } else if (dot(
                    textureSampleLevel(falling, volumeSampler, (vec3<f32>(front) + 0.5 - (step1 + step2) * 0.5) / VOLUME_SIZE, 0.0).rgb,
                    vec3<f32>(1.0),
                ) > 0.0) {
                    // Lit smoothly, and falling blocks in or over the four places round the corner (read all at once).
                    let pf = readPlace(front);
                    let p1 = readPlace(front - vec3<i32>(step1));
                    let p2 = readPlace(front - vec3<i32>(step2));
                    let pd = readPlace(front - vec3<i32>(step1) - vec3<i32>(step2));
                    var pu = p1;
                    var pv = p2;
                    if ((place & 8) != 0) {
                        pu = p2;
                        pv = p1;
                    }

                    // The corner as the mesh has it, from the places as they are: two walled off on both sides of the
                    // front one stand the U side for the place between them...
                    let lf = pf.light;
                    let lu = blendLight(pu.light, lf);
                    let walled = pu.walls * pv.walls;
                    let before = lu + blendLight(pv.light, lf) + mix(blendLight(pd.light, lf), lu, walled) + lf;
                    let hiddenBefore = pu.hides + pv.hides + mix(pd.hides, pu.hides, walled) + pf.hides;
                    // ...and as it would be with the falling blocks as blocks: where they fill a place it hides the
                    // corner, walls it off and takes the front place's light, as a block does, and the rest of every
                    // place has the light they leave it.
                    let kf = pf.lit;
                    let ku = mix(blendLight(pu.lit, kf), kf, pu.filled);
                    let kv = mix(blendLight(pv.lit, kf), kf, pv.filled);
                    let kd = mix(blendLight(pd.lit, kf), kf, pd.filled);
                    let hu = max(pu.hides, pu.filled);
                    let walledAfter = max(pu.walls, pu.filled) * max(pv.walls, pv.filled);
                    let after = ku + kv + mix(kd, ku, walledAfter) + kf;
                    let hiddenAfter = hu + max(pv.hides, pv.filled) + mix(max(pd.hides, pd.filled), hu, walledAfter)
                        + max(pf.hides, pf.filled);
                    light = vec4<f32>(max(light.xy + (after - before) * (0.25 * trust), vec2<f32>(0.0)), light.zw);
                    light.w = clamp(light.w + (hiddenAfter - hiddenBefore) * (0.25 * trust), 0.0, 1.0);
                }
            }
        }

        // Where on the sun's shadow map the point is, read for each pixel in the fragment stage, so that shadows glide
        // over the faces they fall on rather than going over from corner to corner. Faces are flat and the map is drawn
        // straight down the light's way, so this is exact between the corners.
        if (frame.shadowInfo.y > 0.0) {
            let away = mix(
                vec3<f32>(0.0, frame.shadowInfo.z, frame.shadowInfo.w) * LIFT,
                nn * mix(FLAT_OUT, SIDE_OUT, 1.0 - abs(nn.y)),
                faced,
            );
            var at = rel + away;
            if (atPoint) {
                at = draw.lightPoint.xyz;
            }
            v.shadow = vec4<f32>((frame.shadow * vec4<f32>(at, 1.0)).xyz, 1.0);
        }
    }

    v.light = light;
    return v;
}

// Set where the pipeline draws into the scene target (pc_render::gpu::pipelines): the scene is drawn upside down.
override glWindow: bool = false;

// An OpenGL clip position as wgpu takes it.
// - In the scene, upside down. OpenGL's window counted its rows from the bottom and wgpu's counts them from the top,
//   and the GPU rounds what it interpolates across a triangle by where the triangle lies in the window. Drawn the
//   other way up, the varyings came out a last bit off here and there, and with them a pixel's colour, a level (a uv
//   on a texel's edge, the fog's edge). The composite turns the picture the right way up.
// - Depth as OpenGL made it. With GL_DEPTH, z stays OpenGL's: the viewport's depth range, 0.5 to 1, makes
//   z / w * 0.5 + 0.5 of it, as glDepthRange(0, 1) did, to the bit; depth clamping stands in for wgpu's clipping at
//   z = 0, and the clip distances (leave) clip at OpenGL's near and far planes. Without GL_DEPTH, z goes from -w..w to
//   0..w here: the same depth but for its last bit, which decides between two faces at one depth (where the two
//   planes of a plant cross, or where a cloud's faces meet).
fn toWgpuClip(p: vec4<f32>) -> vec4<f32> {
    let y = select(p.y, -p.y, glWindow);
#ifdef GL_DEPTH
    return vec4<f32>(p.x, y, p.z, p.w);
#else
    return vec4<f32>(p.x, y, (p.z + p.w) * 0.5, p.w);
#endif
}

// What the vertex stage hands on: VertexData, and with GL_DEPTH how far each vertex is inside OpenGL's near and far
// planes. Clip distances leave the vertex stage alone, so the fragment stage takes VertexData.
#ifdef GL_DEPTH
struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) eye: vec3<f32>,
    @location(3) normal: vec3<f32>,
    @location(4) light: vec4<f32>,
    @location(5) shadow: vec4<f32>,
#ifdef TERRAIN
    @location(6) @interpolate(flat) sectionFade: f32,
#endif
    @builtin(clip_distances) planes: array<f32, 2>,
};
#else
alias VertexOut = VertexData;
#endif

// A vertex as it leaves the stage, from one whose position is OpenGL's clip position.
fn leave(v: VertexData) -> VertexOut {
#ifdef GL_DEPTH
    let p = v.position;
    var o: VertexOut;
    o.position = toWgpuClip(p);
    o.color = v.color;
    o.uv = v.uv;
    o.eye = v.eye;
    o.normal = v.normal;
    o.light = v.light;
    o.shadow = v.shadow;
#ifdef TERRAIN
    o.sectionFade = v.sectionFade;
#endif
    o.planes = array<f32, 2>(p.z + p.w, p.w - p.z);
    return o;
#else
    var o = v;
    o.position = toWgpuClip(v.position);
    return o;
#endif
}

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
#ifdef TERRAIN
    let position = in.sectionPosition + in.sectionOffset.xyz;
#else
    let position = in.position;
#endif
    var v = coreVertex(attributes(position, in.uv, in.color, in.normal, in.light));
#ifdef TERRAIN
    v.sectionFade = in.sectionOffset.w;
#endif
    return leave(v);
}

#ifndef TERRAIN
// Lines as thin quads facing the screen (core_lines.gsh). wgpu draws no line wider than a pixel either, and the game
// wants wider ones (the outline round the block in sight is two pixels), so each line becomes a quad its width across,
// with half its width added at each end so that the corners of an outline close up. Each line is an instance; its two
// ends come from two instance-rate views of the same vertices, and the vertex number picks the quad's corner, a strip
// of four.
struct LineStart {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) normal: vec4<f32>,
    @location(4) light: vec2<i32>,
};

struct LineEnd {
    @location(5) position: vec3<f32>,
    @location(6) uv: vec2<f32>,
    @location(7) color: vec4<f32>,
    @location(8) normal: vec4<f32>,
    @location(9) light: vec2<i32>,
};

@vertex
fn vs_lines(@builtin(vertex_index) corner: u32, s: LineStart, e: LineEnd) -> VertexOut {
    let v0 = coreVertex(attributes(s.position, s.uv, s.color, s.normal, s.light));
    let v1 = coreVertex(attributes(e.position, e.uv, e.color, e.normal, e.light));
    let p0 = v0.position;
    let p1 = v1.position;
    // Cut the line where it crosses the near plane, so that both ends are in front of the camera.
    let d0 = p0.z + p0.w;
    let d1 = p1.z + p1.w;
    var o: VertexData;
    if (d0 < 0.0 && d1 < 0.0) {
        // Nothing to draw: every corner at one point outside the view.
        o.position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return leave(o);
    }

    var t0 = 0.0;
    var t1 = 1.0;
    if (d0 < 0.0) {
        t0 = d0 / (d0 - d1);
    } else if (d1 < 0.0) {
        t1 = d0 / (d0 - d1);
    }

    let a = mix(p0, p1, t0);
    let b = mix(p0, p1, t1);
    let halfSize = draw.line.yz * 0.5;
    var dir = b.xy / b.w * halfSize - a.xy / a.w * halfSize;
    let len = length(dir);
    if (len > 1.0e-5) {
        dir = dir / len;
    } else {
        dir = vec2<f32>(1.0, 0.0);
    }
    let w = draw.line.x * 0.5;
    let across = vec2<f32>(-dir.y, dir.x) * w / halfSize;
    let along = dir * w / halfSize;

    // The corners in the order the geometry shader emitted them, a strip.
    var t = t0;
    var position = a;
    var offset = across - along;
    if (corner == 1u) {
        offset = -across - along;
    } else if (corner == 2u) {
        t = t1;
        position = b;
        offset = across + along;
    } else if (corner == 3u) {
        t = t1;
        position = b;
        offset = -across + along;
    }

    o.color = mix(v0.color, v1.color, t);
    o.uv = mix(v0.uv, v1.uv, t);
    o.eye = mix(v0.eye, v1.eye, t);
    o.normal = mix(v0.normal, v1.normal, t);
    o.light = mix(v0.light, v1.light, t);
    o.shadow = mix(v0.shadow, v1.shadow, t);
    o.position = vec4<f32>(position.xy + offset * position.w, position.zw);
    return leave(o);
}
#endif

// The least spread of depths a reading is taken to have, in blocks squared, against rounding; and the share of the
// light taken as none, so that where things far apart in depth overlap in a reading no light comes through falsely.
const MIN_VARIANCE: f32 = 0.02;
const BLEED: f32 = 0.2;

// How much of the sun (or the moon) the point seen by this pixel sees, 0 to 1, and how far that is to be trusted, 0 to
// 1: not at all with no sun to cast shadows, off the shadow map, or past its edge. The map is blurred over a block, so
// this is the share of the light the block round the point gets (at most: where depths far apart overlap it errs
// toward light), and it changes smoothly as the sun goes over and as things move.
fn sunSeen(s: vec4<f32>) -> vec2<f32> {
    if (s.w < 0.5) {
        return vec2<f32>(1.0, 0.0);
    }

    let edge = max(abs(s.x - 0.5), abs(s.y - 0.5)) * 2.0;
    let trust = 1.0 - smoothstep(0.86, 0.97, edge);
    if (trust <= 0.0 || s.z >= 1.0) {
        return vec2<f32>(1.0, 0.0);
    }

    // How far the light gets round the point, and how far the point is: lit if it is nearer the light than the mean,
    // and otherwise lit at most as Chebyshev's inequality allows for the spread of depths round it.
    let m = textureSampleLevel(shadowMoments, shadowSampler, s.xy, 0.0).rg;
    let t = (max(s.z, 0.0) - 0.5) * frame.shadowInfo.x;
    if (t <= m.x) {
        return vec2<f32>(1.0, trust);
    }

    let variance = max(m.y - m.x * m.x, MIN_VARIANCE);
    let beyond = t - m.x;
    let seen = variance / (variance + beyond * beyond);
    return vec2<f32>(clamp((seen - BLEED) / (1.0 - BLEED), 0.0, 1.0), trust);
}

// Where to read a texture for this pixel. One without mipmaps is read texel for texel, as the game always drew it. One
// with them (the block atlas with Anisotropic Filtering on) is read smoothly, so it is still sharp up close: as
// Minecraft 26.1 reads its blocks (sampleNearest), the point is moved to the middle of its texel unless it is within half
// a pixel of the texel's edge, where it goes over to the next texel within that pixel; so a texel's edges are smooth but
// it is no blurrier, and from far off, where texels are smaller than pixels, the mipmaps and anisotropic filtering
// take over as the reading's footprint (du, dv) says.
fn texelPoint(uv: vec2<f32>, du: vec2<f32>, dv: vec2<f32>) -> vec2<f32> {
    if (textureNumLevels(texture) <= 1u) {
        return uv;
    }

    let pixelSize = 1.0 / vec2<f32>(textureDimensions(texture, 0));
    let texelScreenSize = max(sqrt(du * du + dv * dv), vec2<f32>(1.0e-9));
    let texel = uv / pixelSize;
    let center = round(texel) - 0.5;
    let offset = clamp((texel - center - 0.5) * pixelSize / texelScreenSize + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    return (center + offset) * pixelSize;
}

struct Shaded {
    color: vec4<f32>,
    glow: vec4<f32>,
};

// core.fsh's main.
fn shade(v: VertexData) -> Shaded {
    var color = v.color;
    // The texture's footprint, taken while every fragment of the quad is still running, for reading the texture and the
    // emission map further down only where something glows.
    let uvDx = dpdx(v.uv);
    let uvDy = dpdy(v.uv);
    var uv = v.uv;
    if ((draw.flags & FLAG_TEXTURE) != 0) {
        uv = texelPoint(v.uv, uvDx, uvDy);
        color *= textureSampleGrad(texture, textureSampler, uv, uvDx, uvDy);
    }

    if ((draw.flags & FLAG_ALPHA_TEST) != 0 && color.a <= draw.alphaThreshold) {
        discard;
    }

    var glow = vec3<f32>(0.0);
    if ((draw.flags & FLAG_WORLD_LIGHT) != 0) {
        // A glowing surface lights itself, and leaves its colour in the glow buffer, brightest where it is brightest:
        // as much of it as its texture's emission map says glows (a torch's flame, not its stick).
        var glowing = v.light.z / 15.0;
        if (glowing > 0.0 && (draw.flags & FLAG_TEXTURE) != 0) {
            glowing *= textureSampleGrad(emission, textureSampler, uv, uvDx, uvDy).r;
        }

        let lit = mix(worldLight(v.light.x, v.light.y, v.normal, v.light.w, sunSeen(v.shadow)), vec3<f32>(1.0), glowing);
        color = vec4<f32>(color.rgb * lit, color.a);
        let peak = max(color.r, max(color.g, color.b));
        glow = color.rgb * (glowing * smoothstep(0.25, 0.9, peak));
    }

    if ((draw.flags & FLAG_FOG) != 0) {
        let fogged = applyFog(color.rgb, v.eye, draw.fog, draw.fogColor.rgb);
        color = vec4<f32>(fogged.color, color.a);
        glow *= fogged.visibility;
        if (fogged.edge > 0.0) {
            let pixel = vec2<i32>(v.position.xy);
            color = vec4<f32>(mix(color.rgb, textureLoad(skyBehind, pixel, 0).rgb, fogged.edge), color.a);
            glow += textureLoad(skyGlowBehind, pixel, 0).rgb * fogged.edge;
        }
    }

    // Fading in: what is solid turns from what was behind it into itself, pixel for pixel, so that only its nearest
    // face shows through; what is blended (water, glass, a translucent mob) is as much fainter. The alpha test above
    // goes by the texture alone, so nothing of it is cut away as it fades.
    var fade = draw.fade;
#ifdef TERRAIN
    fade *= v.sectionFade;
#endif
    if (fade < 1.0) {
        if ((draw.flags & FLAG_BLEND) != 0) {
            color.a *= fade;
        } else {
            let pixel = vec2<i32>(v.position.xy);
            color = vec4<f32>(mix(textureLoad(behind, pixel, 0).rgb, color.rgb, fade), color.a);
            glow = mix(textureLoad(glowBehind, pixel, 0).rgb, glow, fade);
        }
    }

    return Shaded(color, vec4<f32>(glow, color.a));
}

struct SceneOut {
    @location(0) color: vec4<f32>,
    @location(1) glow: vec4<f32>,
};

// Into the scene target: the colour, and the glow for the bloom.
@fragment
fn fs_main(v: VertexData) -> SceneOut {
    let shaded = shade(v);
    return SceneOut(shaded.color, shaded.glow);
}

// Into a target of one colour (the window or an offscreen frame, for the interface), as OpenGL dropped the glow
// output where no second buffer was bound.
@fragment
fn fs_single(v: VertexData) -> @location(0) vec4<f32> {
    return shade(v).color;
}
