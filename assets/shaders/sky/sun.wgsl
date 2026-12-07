// The sun or the moon (Java: sky/sun.vsh and sky/sun.fsh; SkyRenderer), made here rather than drawn from quads, so it
// is as sharp as the screen at any size: a square face (the sun's colour, or the moon's picture lit in its phase) with
// light glowing round it. The glow is the square blurred, the way light spreads from anything bright: three blurs,
// narrow to wide, each worked out exactly (a square blurred is a blurred band across times a blurred band up) and tinted
// from the colour close to the square out to the colour of the haze. So it is the same all the way round: it hugs the
// sides, is gentler by the corners, where less of the square is near, and further out it is round, with no corner
// reaching further than a side. Laid onto the sky as light (SkyRenderer screens the sun on and adds the moon), and the
// face leaves its light in the glow buffer for the bloom.
//
// The square stands straight above the middle of the sky (the sun) or straight below it (the moon), in the frame that
// turns with them, and is made from the vertex number as a strip of two triangles. sky.face: rgb the face's colour (for
// the moon, the tint of its picture), a its half-width. sky.glow: rgb the glow's colour far out, a how far it reaches.
// sky.glowNear: rgb the glow's colour close to the square, a how bright it is beside it. sky.moon: x 1 for the moon,
// y and z the sine and cosine of the angle of its phase. sky.place: x the height of the square (100 for the sun, -100
// for the moon), y its half-width, z how much of the face's light goes to the bloom.
#include "frame.wgsl"
#include "sky_uniforms.wgsl"

// The moon's picture, its face the middle 8 by 8 of 32 by 32 (a material: texture, emission, sampler).
@group(2) @binding(0) var picture: texture_2d<f32>;
@group(2) @binding(2) var pictureSampler: sampler;

struct BodyOut {
    @builtin(position) position: vec4<f32>,
    // The place on the square, in blocks of the sky, which is 100 blocks away.
    @location(0) local: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> BodyOut {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u)) * 2.0 - 1.0;
    var out: BodyOut;
    out.local = corner * sky.place.y;
    out.position = skyClip(sky.matrix * vec4<f32>(out.local.x, sky.place.x, out.local.y, 1.0));
    return out;
}

// Each blur: how wide it is, as a share of the glow's reach, how bright it is beside the middle of a side, and how
// much of it has the colour close to the square rather than the haze's.
const SPREAD = vec3<f32>(0.065, 0.17, 0.38);
const WEIGHT = vec3<f32>(0.327, 0.129, 0.132);
const NEAR = vec3<f32>(1.0, 0.5, 0.0);

// erfc, to within 1.5e-7 (Abramowitz and Stegun 7.1.26).
fn erfcApprox(x: f32) -> f32 {
    let z = abs(x);
    let t = 1.0 / (1.0 + 0.3275911 * z);
    let tail = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429)))) * exp(-z * z);
    if (x < 0.0) {
        return 2.0 - tail;
    }
    return tail;
}

// How much of a band from -h to h reaches x once blurred by a bell curve s wide: 1 deep inside it, a half at its edge.
fn blurredBand(x: f32, h: f32, s: f32) -> f32 {
    let k = 0.70710678 / s;
    let ax = abs(x);
    return 0.5 * (erfcApprox((ax - h) * k) - erfcApprox((ax + h) * k));
}

@fragment
fn fs_main(in: BodyOut) -> SkyOut {
    let local = in.local;
    let h = sky.face.a;
    let q = abs(local) - vec2<f32>(h);
    // How far outside the square this is (less than nothing inside it), for an edge as sharp as the screen.
    let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
    let face = clamp(0.5 - d / max(fwidth(d), 1.0e-5), 0.0, 1.0);

    var faceColor: vec3<f32>;
    if (sky.moon.x > 0.5) {
        // The moon's eight by eight pixels, each lit or in shadow as on a ball lit from the side by the turning of the
        // month. Where the pixel's middle is on the ball, seen from below: up it (x) and along the moon's path (y).
        let cell = clamp(floor(vec2<f32>(h - local.x, local.y + h) / (h * 0.25)), vec2<f32>(0.0), vec2<f32>(7.0));
        let ball = ((cell + 0.5) * 0.25 - 1.0) * 0.70710678;
        let depth = sqrt(max(0.0, 1.0 - dot(ball, ball)));
        let lit = clamp((ball.y * sky.moon.y + depth * sky.moon.z) * 2.5 + 0.5, 0.0, 1.0);
        let texel = textureSampleLevel(picture, pictureSampler, 0.5 + vec2<f32>(-local.x, local.y) / (8.0 * h), 0.0);
        faceColor = texel.rgb * texel.a * sky.face.rgb * (0.05 + 0.95 * lit);
    } else {
        // The sun's face is a touch hotter towards its middle, the same all the way round.
        faceColor = sky.face.rgb * (1.0 - 0.08 * smoothstep(0.3, 1.0, length(local) / (h * 1.41421356)));
    }

    var glow = vec3<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        let s = SPREAD[i] * sky.glow.a;
        let beside = blurredBand(h, h, s) * blurredBand(0.0, h, s);
        let blur = blurredBand(local.x, h, s) * blurredBand(local.y, h, s) / beside;
        glow += mix(sky.glow.rgb, sky.glowNear.rgb, NEAR[i]) * (WEIGHT[i] * blur);
    }

    // Faded out, round the middle, before the edge of the square it is drawn on.
    glow *= sky.glowNear.a * (1.0 - smoothstep(0.6, 1.0, (length(local) - h) / sky.glow.a));
    return SkyOut(vec4<f32>(faceColor * face + glow * (1.0 - face), 1.0), vec4<f32>(faceColor * (face * sky.place.z), 1.0));
}
