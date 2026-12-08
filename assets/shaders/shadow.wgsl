// The sun's shadow map (SunShadow.java; Java: shadow.vsh and shadow.fsh): what the world and what moves in it hide
// from the sun, drawn from the sun's side with the same matrices and vertices as anything else. Only depth is kept;
// core.wgsl reads it, blurred (shadow/moments.wgsl, shadow/blur.wgsl).
//
// Programs made from this file (pc_render::gpu::pipelines::Program): shadow, and shadow terrain built with TERRAIN,
// each with vs_shadow and fs_shadow, drawing into a target of depth alone.
//
// Bindings as core.wgsl's: group 0 the frame (of which only the cut-outs' sampler is read here), group 1 the draw,
// group 2 the material. The map is drawn upside down in clip space, so that its rows lie in memory as OpenGL laid
// them: core.wgsl reads it at the place SunShadow's matrix gives, as core.fsh did, and the dither below falls on the
// same texels.
#include "frame.wgsl"

// The state of one draw: core.wgsl's Draw, field for field (pc_render::gpu::state::DrawUniforms).
struct Draw {
    modelView: mat4x4<f32>,
    projection: mat4x4<f32>,
    textureMatrix: mat4x4<f32>,
    normalMatrix: mat3x3<f32>,
    fog: vec4<f32>,
    fogColor: vec4<f32>,
    itemLight0: vec4<f32>,
    itemLight1: vec4<f32>,
    lightPoint: vec4<f32>,
    line: vec4<f32>,
    color: vec4<f32>,
    normal: vec4<f32>,
    light: vec4<f32>,
    flags: i32,
    alphaThreshold: f32,
    // How far what is drawn has faded in, 0 to 1 (RenderSystem.setFade); the terrain's sections each bring their own too.
    fade: f32,
    attributes: u32,
};

@group(1) @binding(0) var<uniform> draw: Draw;
@group(2) @binding(0) var texture: texture_2d<f32>;
// Java bound a sampler of its own over the texture's in this pass (SunShadow's): read smoothly, so that what is cut
// out of a texture has smooth edges.
@group(0) @binding(11) var cutoutSampler: sampler;

const HAS_UV: u32 = 2u;
const HAS_COLOR: u32 = 4u;
const HAS_NORMAL: u32 = 8u;

struct VertexIn {
#ifdef TERRAIN
    // The world's terrain, many sections to a multi-draw: relative to each section's corner, which comes one to a
    // draw, with how far the section has faded in as w.
    @location(0) sectionPosition: vec3<f32>,
    @location(5) sectionOffset: vec4<f32>,
#else
    @location(0) position: vec3<f32>,
#endif
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) normal: vec4<f32>,
};

struct ShadowVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) alpha: f32,
#ifdef TERRAIN
    @location(2) @interpolate(flat) sectionFade: f32,
#endif
};

@vertex
fn vs_shadow(in: VertexIn) -> ShadowVertex {
#ifdef TERRAIN
    let position = in.sectionPosition + in.sectionOffset.xyz;
#else
    let position = in.position;
#endif
    // The attributes a draw does not carry take the current values, as OpenGL's current attributes gave them.
    let uv = select(vec2<f32>(0.0), in.uv, (draw.attributes & HAS_UV) != 0u);
    let color = select(draw.color, in.color, (draw.attributes & HAS_COLOR) != 0u);
    let normal = select(draw.normal.xyz, in.normal.xyz, (draw.attributes & HAS_NORMAL) != 0u);
    var v: ShadowVertex;
#ifdef TERRAIN
    v.sectionFade = in.sectionOffset.w;
#endif
    // What of the world's blocks is lit from all round (plants, torches, fire; see RenderSystem.setTerrain) is put
    // outside the map, so that it casts no shadow: all the corners of its faces are.
    if ((draw.flags & FLAG_TERRAIN) != 0 && dot(normal, normal) < 0.25) {
        v.position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        v.uv = vec2<f32>(0.0);
        v.alpha = 0.0;
        return v;
    }

    let p = draw.projection * draw.modelView * vec4<f32>(position, 1.0);
    // OpenGL's clip space to wgpu's (depth from -w..w to 0..w, as core.wgsl's toWgpuClip), and upside down: OpenGL's
    // first row was its bottom one, wgpu's is its top one.
    v.position = vec4<f32>(p.x, -p.y, (p.z + p.w) * 0.5, p.w);
    v.uv = (draw.textureMatrix * vec4<f32>(uv, 0.0, 1.0)).xy;
    v.alpha = color.a;
    return v;
}

// A threshold for each texel of the map, 0 to 1, from Bayer's 8 by 8 ordered dither: every 64th once, each level
// spread evenly over the pattern. Built a 2 by 2 step at a time, (0 2 / 3 1), the finest step weighing the most.
fn bayer8(p: vec2<i32>) -> f32 {
    var v = 0;
    for (var k = 0; k < 3; k++) {
        let bx = (p.x >> u32(k)) & 1;
        let by = (p.y >> u32(k)) & 1;
        v |= (((bx ^ by) << 1u) | by) << u32(2 * (2 - k));
    }

    return (f32(v) + 0.5) / 64.0;
}

// Whether a point of what is drawn is in the light's way. Leaves, plants and anything else cut out of its texture are
// in it where they are more there than not: the texture is read smoothly in this pass, so that the edges of what is
// cut out are smooth curves through its texels rather than their square edges, and move smoothly over the map's
// texels as the sun goes over.
@fragment
fn fs_shadow(v: ShadowVertex) {
    if ((draw.flags & FLAG_ALPHA_TEST) != 0 && (draw.flags & FLAG_TEXTURE) != 0
        && textureSampleLevel(texture, cutoutSampler, v.uv, 0.0).a * v.alpha <= 0.5) {
        discard;
    }

    // Something fading in casts as much of its shadow as it has faded in: it stands in the light's way in that share
    // of the map's texels, spread evenly, and the map is read blurred over a block, where every texel of the pattern
    // is taken in, so its shadow comes in smoothly with it.
    var fade = draw.fade;
#ifdef TERRAIN
    fade *= v.sectionFade;
#endif
    if (fade < 1.0 && bayer8(vec2<i32>(v.position.xy)) > fade) {
        discard;
    }
}
