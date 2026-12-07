// What every shader may read about the frame being drawn (Java: shaders/include/frame.glsl). The layout must match
// pc_render::gpu::frame_uniforms::FrameUniforms, which keeps the offsets of the Java FrameUniforms. Each GLSL uniform
// uX is the field x here: uViewInverse is frame.viewInverse.

struct Frame {
    viewInverse: mat4x4<f32>,   // eye space to world directions relative to the camera
    camera: vec4<f32>,          // camera position in the world; w: time in ticks
    viewport: vec4<f32>,        // width, height, 1 / width, 1 / height of the world's view
    zenith: vec4<f32>,          // sky colour overhead; w: daylight 0 to 1
    horizon: vec4<f32>,         // sky colour at the horizon; w: strength of the haze around the moon
    glow: vec4<f32>,            // sunset glow colour; w: its strength
    halo: vec4<f32>,            // colour of the broad brightening around the sun; w: its strength
    sunDir: vec4<f32>,          // direction to the sun, a unit vector; w: the sun's height
    fogTint: vec4<f32>,         // fog colour multiplier for the biome
    mist: vec4<f32>,            // mist colour; w: how much the fog takes it
    snow: vec4<f32>,            // falling snow's colour; w: how much the fog takes it
    cave: vec4<f32>,            // the fog's colour where the sky cannot reach; w: how much it takes it
    haze: vec4<f32>,            // x: aerial haze per block, y: ground mist density, z: ground mist height, w: sun scattering
    scatter: vec4<f32>,         // colour of the haze lit by the sun
    skyAmbient: vec4<f32>,      // light from the whole sky; w: how far the sky light is dimmed, in light levels
    sunLight: vec4<f32>,        // direct light from the sun or the moon; w: torch flicker
    lightDir: vec4<f32>,        // direction to the sun or the moon, whichever lights the world; w: 1 in the Nether
    ambientFloor: vec4<f32>,    // the least light anywhere; w: the Brightness option
    tint: vec4<f32>,            // colour of everything when the camera is in water or lava
    volume: vec4<f32>,          // the camera's place in the light volume (x and z wrap at 256); w: 1 where the volume holds the world
    shadow: mat4x4<f32>,        // world (relative to the camera) to the sun's shadow map: x, y on the map and depth, 0 to 1
    shadowInfo: vec4<f32>,      // x: how deep the shadow map's box is, in blocks; y: 1 if the light casts shadows; z, w: toward it, y and z
    pollution: vec4<f32>,       // light pollution (LightPollution.java): x how much brighter than the darkest sky it is overhead, y the
                                // faintest star's magnitude there, z how much brighter still at the horizon, w how much of that is domes
    pollutionGlow: vec4<f32>,   // its glow's colour, times how much of it shows (none by day); w: 0 none to 1 a city centre
    worldEdge: vec4<f32>,       // x: how far from the camera the far edge of the world starts to fade into the sky behind it,
                                // y: how far the terrain surely reaches, where it has faded away (atmosphere.wgsl's worldEdge)
};

@group(0) @binding(0) var<uniform> frame: Frame;

// Switches in a draw's flags; pc_render::gpu::state has the same numbers, as RenderSystem.java did.
const FLAG_TEXTURE: i32 = 1;
const FLAG_ALPHA_TEST: i32 = 2;
const FLAG_FOG: i32 = 4;
const FLAG_ITEM_LIGHT: i32 = 8;
const FLAG_WORLD_LIGHT: i32 = 16;
const FLAG_SMOOTH_LIGHT: i32 = 32;
const FLAG_TERRAIN: i32 = 64;
const FLAG_BLEND: i32 = 128;

// GLSL's mod: x - y * floor(x / y), which differs from WGSL's % for negative x.
fn glMod(x: f32, y: f32) -> f32 {
    return x - y * floor(x / y);
}

fn glMod3(x: vec3<f32>, y: f32) -> vec3<f32> {
    return x - y * floor(x / y);
}

// The upper-left 3x3 of a matrix, as GLSL's mat3(m).
fn mat3Of(m: mat4x4<f32>) -> mat3x3<f32> {
    return mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz);
}

// How much a surface is lit as a face, along its normal, rather than from all round: 1 for a whole normal, 0 for one half
// as long or shorter (none at all: a plant, a particle, the rain), between them a little of each (a chip of a block as it
// starts to tumble, see TerrainParticle). Normals a hair short of whole, as bytes hold them, count as whole.
fn facedBy(n: vec3<f32>) -> f32 {
    return clamp((length(n) - 0.5) / 0.45, 0.0, 1.0);
}
