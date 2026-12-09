// Falling snow, flake by flake (Java: shaders/weather/snow.vsh and snow.fsh, drawn by SnowFall.java; here by
// pc_render::weather::snow_fall). Each instance is one flake, made up here from its number alone: its place in a box
// round the camera, which wraps round as the camera moves so that the flakes lie still in the world as it walks through
// them, its size, how fast it falls and how it flutters. The flakes drift with the wind and its gusts, sway together in
// the air's eddies and each go round in a little spiral as they fall. They are lit by the light where they are, the
// torches' and the moving lights' as well as the sky's; and as real snow does under a street lamp, a flake between the
// eye and a light shines with the light coming through it. They show only where snow falls, over snowy ground with the
// sky open above, and fade out just above where they land, toward the edge of the box and right at the eyes. A flake
// too small for a pixel and a half is drawn that big, and as much fainter, so that the distant ones neither flicker nor
// vanish.
//
// Bindings: group 0 the frame and its inputs (as core.wgsl: the light volume is uWorldLight, uDynamic and uFalling);
// group 1 the snow's uniforms (Snow, each GLSL uniform uX its field x; the float arrays as vec4s); group 2 the map of
// columns (uColumns). Positions are worked out in OpenGL's clip space and handed to wgpu as core.wgsl hands them
// (toWgpuClip, leave), with OpenGL's depth where the device has GL_DEPTH.
#ifdef GL_DEPTH
enable clip_distances;
#endif
#include "frame.wgsl"
#include "world_inputs.wgsl"
#include "atmosphere.wgsl"
#include "lighting.wgsl"

struct Snow {
    modelView: mat4x4<f32>,
    projection: mat4x4<f32>,
    fog: vec4<f32>,
    // xyz.
    fogColor: vec4<f32>,
    // xyz: the box the flakes wrap round in, in blocks; w: the share of them that fall, 0 to 1, as much as it snows.
    box_: vec4<f32>,
    // xyz: where the camera is in the box (its place in the world modulo the box); w: the number of this box's first
    // flake.
    boxCamera: vec4<f32>,
    // xy: how far the wind has carried the snow (modulo the box) in x and z, in blocks.
    carried: vec4<f32>,
    // How far each of the 16 kinds of flake has fallen (modulo the box), in blocks, and how far round it has gone in
    // its flutter, in radians: four to a vec4.
    fallen: array<vec4<f32>, 4>,
    turned: array<vec4<f32>, 4>,
    // xyz: how far on the air's eddies are, in radians; w: how far they move the flakes, in blocks.
    eddies: vec4<f32>,
    // xy: the camera's block column, x and z & 63.
    column: vec4<i32>,
    // xyz: where in its column the camera is: x and z from its corner, 0 to 1, y its height.
    cameraAt: vec4<f32>,
    // xy: the light at the camera (sky and block, 0 to 15), for while the light volume does not hold the world.
    lightHere: vec4<f32>,
};

@group(1) @binding(0) var<uniform> snow: Snow;
// The 64 by 64 columns round the camera, by x and z & 63: r how high the snow falls to there (getTopSolidBlock, out of
// 255), g whether it snows there (1) or not (0).
@group(2) @binding(0) var columns: texture_2d<f32>;

struct SnowData {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,   // premultiplied by its alpha
    @location(1) glow: vec4<f32>,    // likewise
    @location(2) corner: vec2<f32>,  // -1 to 1 across the quad
};

const VOLUME_SIZE = vec3<f32>(256.0, 128.0, 256.0);
const SNOW = vec3<f32>(0.94, 0.96, 1.0);

fn hash(v: u32) -> u32 {
    var x = v;
    x ^= x >> 16u;
    x *= 0x7FEB352Du;
    x ^= x >> 15u;
    x *= 0x846CA68Bu;
    x ^= x >> 16u;
    return x;
}

// The next of a flake's random numbers, 0 to 1.
fn random(seed: ptr<function, u32>) -> f32 {
    *seed = hash(*seed);
    return f32(*seed >> 8u) / 16777216.0;
}

fn fallenOf(kind: i32) -> f32 {
    return snow.fallen[kind / 4][kind % 4];
}

fn turnedOf(kind: i32) -> f32 {
    return snow.turned[kind / 4][kind % 4];
}

// GLSL's mod for vectors.
fn glModV(x: vec3<f32>, y: vec3<f32>) -> vec3<f32> {
    return x - y * floor(x / y);
}

// The sky light and block light where a flake is (0 to 15), as core.wgsl reads them for a particle: blended over the
// open cells round it, the moving lights' too.
fn lightAt(rel: vec3<f32>) -> vec2<f32> {
    if (frame.volume.w < 0.5) {
        return snow.lightHere.xy;
    }

    let p = (frame.volume.xyz + rel) / VOLUME_SIZE;
    let world = textureSampleLevel(worldLightVolume, volumeSampler, p, 0.0);
    let fall = textureSampleLevel(falling, volumeSampler, p, 0.0);
    let open = world.b - fall.b;
    if (open <= 0.02) {
        return vec2<f32>(0.0);
    }

    var light = max(world.rg - fall.rg, vec2<f32>(0.0)) / open * 15.0;
    light.y = max(light.y, textureSampleLevel(dynamicLight, volumeSampler, p, 0.0).r / open * (255.0 / 16.0));
    return light;
}

// The block light at a point, torches and moving lights both, 0 to 15.
fn torchLevel(rel: vec3<f32>) -> f32 {
    let p = (frame.volume.xyz + rel) / VOLUME_SIZE;
    let world = textureSampleLevel(worldLightVolume, volumeSampler, p, 0.0);
    return max(world.g, textureSampleLevel(dynamicLight, volumeSampler, p, 0.0).r * (255.0 / 240.0)) / max(world.b, 0.02) * 15.0;
}

// How much more of a light in the direction toward (a unit vector) comes through a flake to an eye looking along view
// than it would from all round: snow sends light on mostly the way it was going (a Henyey-Greenstein lobe of strength
// g), so a flake between the eye and a lamp shines and one beside it less.
fn onward(view: vec3<f32>, toward: vec3<f32>, g: f32) -> f32 {
    let gg = g * g;
    return (1.0 - gg) / pow(1.0 + gg - 2.0 * g * dot(view, toward), 1.5);
}

// How much a flake at rel shows for where it is: where the sky is open above it over snowy ground, fading out over the
// last bit above where the snow lands, and blended between the columns round it so that it fades rather than vanishes
// as it drifts in under a roof or off the edge of the snow.
fn openSky(rel: vec3<f32>) -> f32 {
    let at = snow.cameraAt.xz + rel.xz - 0.5;
    let base = floor(at);
    let f = at - base;
    let c = snow.column.xy + vec2<i32>(base);
    let y = snow.cameraAt.y + rel.y;
    var shown = 0.0;
    for (var dz = 0; dz < 2; dz++) {
        for (var dx = 0; dx < 2; dx++) {
            let column = textureLoad(columns, (c + vec2<i32>(dx, dz)) & vec2<i32>(63), 0).rg;
            let top = column.r * 255.0;
            var w = select(f.x, 1.0 - f.x, dx == 0);
            w *= select(f.y, 1.0 - f.y, dz == 0);
            shown += w * column.g * smoothstep(top, top + 0.4, y);
        }
    }

    return shown;
}

// Set where the pipeline draws into the scene target, which is drawn upside down (core.wgsl's toWgpuClip).
override glWindow: bool = false;

// An OpenGL clip position as wgpu takes it: core.wgsl's toWgpuClip.
fn toWgpuClip(p: vec4<f32>) -> vec4<f32> {
    let y = select(p.y, -p.y, glWindow);
#ifdef GL_DEPTH
    return vec4<f32>(p.x, y, p.z, p.w);
#else
    return vec4<f32>(p.x, y, (p.z + p.w) * 0.5, p.w);
#endif
}

// What the vertex stage hands on: SnowData, and with GL_DEPTH how far the corner is inside OpenGL's near and far planes
// (core.wgsl's VertexOut).
#ifdef GL_DEPTH
struct SnowVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) glow: vec4<f32>,
    @location(2) corner: vec2<f32>,
    @builtin(clip_distances) planes: array<f32, 2>,
};
#else
alias SnowVertex = SnowData;
#endif

// A corner as it leaves the stage, from one whose position is OpenGL's clip position.
fn leave(v: SnowData) -> SnowVertex {
#ifdef GL_DEPTH
    let p = v.position;
    return SnowVertex(toWgpuClip(p), v.color, v.glow, v.corner, array<f32, 2>(p.z + p.w, p.w - p.z));
#else
    var o = v;
    o.position = toWgpuClip(v.position);
    return o;
#endif
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> SnowVertex {
    var v: SnowData;
    var seed = hash(instance + u32(snow.boxCamera.w) * 0x9E3779B9u);
    let rx = random(&seed);
    let ry = random(&seed);
    let rz = random(&seed);
    let start = vec3<f32>(rx, ry, rz);
    let kind = i32(hash(seed) & 15u);
    var size = random(&seed);
    size = mix(0.035, 0.085, size * size);
    if (random(&seed) > 0.96) {
        // Now and then a clump of flakes stuck together.
        size *= 1.6;
    }

    let share = random(&seed);
    let spiral = mix(0.04, 0.2, random(&seed));
    let spiralAt = random(&seed) * 6.2831853;
    let glint = random(&seed) * 6.2831853;

    // Where it is in the box: where it started, carried by the wind and fallen as far as its kind has.
    let box_ = snow.box_.xyz;
    var q = start * box_;
    q.y -= fallenOf(kind);
    q = vec3<f32>(q.x + snow.carried.x, q.y, q.z + snow.carried.y);
    // The air's eddies move the flakes near each other together, this way and that; they repeat with the box, so that
    // a flake wrapping round goes on swaying as it did.
    let k = 6.2831853 / box_;
    let e = snow.eddies.xyz;
    let sway = vec3<f32>(
        sin(q.y * k.y * 2.0 + q.z * k.z + e.x) + 0.5 * sin(q.x * k.x * 3.0 - q.y * k.y + e.z),
        0.3 * sin(q.x * k.x * 2.0 + q.z * k.z * 2.0 + e.y),
        sin(q.y * k.y * 2.0 - q.x * k.x + e.y) + 0.5 * sin(q.z * k.z * 3.0 + q.y * k.y + e.x)
    ) * snow.eddies.w;
    // And it goes round in its own little spiral as it falls.
    let turn = turnedOf(kind) + spiralAt;
    let flutter = vec3<f32>(cos(turn), 0.0, sin(turn)) * spiral;
    let rel = glModV(q - snow.boxCamera.xyz + box_ * 0.5, box_) - box_ * 0.5 + sway + flutter;

    // How much of it shows: only so much of the snow falls as the weather says; it fades out toward the edge of the
    // box, where it wraps round, and right at the eyes; and it shows only where snow falls.
    var shown = clamp((snow.box_.w * 1.08 - share) * 12.0, 0.0, 1.0);
    shown *= 1.0 - smoothstep(0.7, 0.92, length(rel.xz) / (box_.x * 0.5));
    shown *= 1.0 - smoothstep(0.75, 0.95, abs(rel.y) / (box_.y * 0.5));
    let dist = length(rel);
    shown *= smoothstep(0.15, 0.6, dist);
    if (shown > 0.002) {
        shown *= openSky(rel);
    }

    if (shown <= 0.002) {
        // Nothing to draw: all four corners in one place, outside the view.
        v.position = vec4<f32>(0.0, 0.0, 2.0, 1.0);
        v.color = vec4<f32>(0.0);
        v.glow = vec4<f32>(0.0);
        v.corner = vec2<f32>(0.0);
        return leave(v);
    }

    // Its light: the sky's, the sun's or the moon's, and the torches'; light behind it comes through it toward the eye.
    let light = lightAt(rel);
    let view = rel / dist;
    // A flake falls only where the sky is open above it, so it sees the sun (or the moon) as the open ground does.
    let sun = vec2<f32>(smoothstep(11.5, 15.0, light.x), 1.0);
    var sky = worldLight(light.x, 0.0, vec3<f32>(0.0), 0.0, sun);
    let torch = max(worldLight(light.x, light.y, vec3<f32>(0.0), 0.0, sun) - sky, vec3<f32>(0.0));
    // Snow is whiter than anything round it, lit from the snowy ground below as well as from above: in the open a flake
    // is nearly as light as the falling snow the fog is paled with far off (frame.snow), so the flakes near the eye are
    // of a piece with the haze of them further away.
    sky = max(sky * 1.15, frame.snow.rgb * (0.85 * sun.x));
    var through = 1.0;
    if (light.y > 0.5 && frame.volume.w > 0.5) {
        // The way to the light the block light comes from: the way it rises fastest.
        let D = 0.5;
        let slope = vec3<f32>(
            torchLevel(rel + vec3<f32>(D, 0.0, 0.0)) - torchLevel(rel - vec3<f32>(D, 0.0, 0.0)),
            torchLevel(rel + vec3<f32>(0.0, D, 0.0)) - torchLevel(rel - vec3<f32>(0.0, D, 0.0)),
            torchLevel(rel + vec3<f32>(0.0, 0.0, D)) - torchLevel(rel - vec3<f32>(0.0, 0.0, D))
        ) / (2.0 * D);
        let steep = length(slope);
        if (steep > 0.01) {
            through = mix(1.0, onward(view, slope / steep, 0.5), 0.6 * min(steep, 1.0));
        }
    }

    let sunThrough = mix(1.0, onward(view, frame.lightDir.xyz, 0.6), 0.3 * smoothstep(11.5, 15.0, light.x));
    // A flake turning over as it falls catches the light now and then: a glint, brief, from the sun where it is out and
    // from a light nearby.
    let glinting = pow(max(sin(turnedOf(kind) * 2.3 + glint), 0.0), 24.0);
    let sunOut = smoothstep(11.5, 15.0, light.x) * dot(frame.sunLight.rgb, vec3<f32>(0.3333));
    // And it sends a torch's light on brightly.
    var color = SNOW * (sky * sunThrough * (1.0 + 0.8 * glinting * sunOut) + torch * through * (1.8 + 1.2 * glinting));
    var glow = torch * through * (smoothstep(0.3, 0.9, max(torch.r, max(torch.g, torch.b))) * 0.45 + glinting * 0.5);
    color = min(color, vec3<f32>(1.0));

    var eye = snow.modelView * vec4<f32>(rel, 1.0);
    let fogged = applyFog(color, eye.xyz, snow.fog, snow.fogColor.xyz);
    color = fogged.color;
    if (fogged.edge > 0.0) {
        color = mix(color, skyDome(normalize(rel)), fogged.edge);
    }

    glow *= fogged.visibility;

    // A quad facing the eye, a flake across; never less than a pixel and a half, and as much fainter for it. Pixels
    // across something a block wide a block from the eye.
    let focal = snow.projection[1][1] * frame.viewport.y * 0.5;
    let depth = max(-eye.z, 0.05);
    let pixels = size * focal / depth;
    let drawn = max(pixels, 1.5);
    let cover = pixels / drawn;
    let corner = vec2<f32>(f32(vertex & 1u), f32(vertex >> 1u)) * 2.0 - 1.0;
    eye = vec4<f32>(eye.xy + corner * (0.5 * drawn * depth / focal), eye.zw);
    v.position = snow.projection * eye;
    // Right at the eye a flake is a large soft blur, as out of focus, and as much fainter as it is larger.
    let alpha = shown * cover * cover * 0.95 * clamp(24.0 / pixels, 0.3, 1.0);
    v.color = vec4<f32>(color * alpha, alpha);
    v.glow = vec4<f32>(glow * alpha, alpha);
    v.corner = corner;
    return leave(v);
}

struct SnowOut {
    @location(0) color: vec4<f32>,
    @location(1) glow: vec4<f32>,
};

// A snowflake: a soft round speck, full in the middle and fading to nothing at its edge, its glow with it.
@fragment
fn fs_main(v: SnowData) -> SnowOut {
    let shape = 1.0 - smoothstep(0.3, 1.0, length(v.corner));
    if (shape <= 0.0) {
        discard;
    }

    var o: SnowOut;
    o.color = v.color * shape;
    o.glow = v.glow * shape;
    return o;
}
