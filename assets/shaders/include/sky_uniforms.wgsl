// The sky programs' own uniforms (Java: what SkyRenderer and StarField set on sky.fsh, sun.vsh and sun.fsh,
// milky_way.fsh, deep_sky.vsh and stars.vsh), in bind group 1 at a dynamic offset: one block for all of them, filled
// for each draw (pc_render::sky::sky_pass::SkyUniforms). Group 0 holds the frame's uniforms alone. Needs frame.wgsl.

struct Sky {
    matrix: mat4x4<f32>,     // uViewProjection (the stars, the deep sky), uMatrix (the sun and the moon)
    inverse: mat4x4<f32>,    // uInverseViewProjection (the Milky Way, the deep sky), uInverseProjection (the dome)
    year: mat3x3<f32>,       // uYear: the stars' turn through the year
    stars: mat3x3<f32>,      // uStars: their turn through the day
    day: mat3x3<f32>,        // uDay: the sun's turn through the day
    galactic: mat3x3<f32>,   // uGalactic: directions round the camera to galactic ones
    sky: vec4<f32>,          // uSky: how dark the sky is, how much the moon pales faint things, the moon's half-width, the time
    face: vec4<f32>,         // uFace (the sun and the moon)
    glow: vec4<f32>,         // uGlow
    glowNear: vec4<f32>,     // uGlowNear
    moon: vec4<f32>,         // uMoon
    place: vec4<f32>,        // xy: uPlace; z: uBloom
    params: vec4<f32>,       // x: uPixel; y: uStrength (the Milky Way) or uSize (the deep sky); z: uAnaglyph; w: uCover
};

@group(1) @binding(0) var<uniform> sky: Sky;

// What the sky programs draw: the colour, and the glow beside it for the bloom.
struct SkyOut {
    @location(0) color: vec4<f32>,
    @location(1) glow: vec4<f32>,
};

// The direction round the camera seen through a point of the screen, in normalised device coordinates (y up, depth 0
// at the near plane and 1 at the far one).
fn skyDirectionAt(ndc: vec2<f32>) -> vec3<f32> {
    let near = sky.inverse * vec4<f32>(ndc, 0.0, 1.0);
    let far = sky.inverse * vec4<f32>(ndc, 1.0, 1.0);
    return normalize(far.xyz / far.w - near.xyz / near.w);
}

// The direction at the middle of the sky's pixel that a fragment is in: the sky's pixels are sky.params.x screen pixels
// across, so the faint glows are made of the same whole pixels as the stars.
fn skyPixelDirection(position: vec4<f32>) -> vec3<f32> {
    let pixel = sky.params.x;
    let window = (floor(position.xy / pixel) + 0.5) * pixel * frame.viewport.zw;
    return skyDirectionAt(vec2<f32>(window.x * 2.0 - 1.0, 1.0 - window.y * 2.0));
}

// Whether a direction is behind the moon's face: the moon stands straight below in the frame that turns with the sun.
fn behindMoon(world: vec3<f32>) -> bool {
    let turned = transpose(sky.day) * world;
    return turned.y < 0.0 && max(abs(turned.x), abs(turned.z)) < sky.sky.z;
}
