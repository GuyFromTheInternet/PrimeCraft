#version 460 core
// The sun or the moon, made here rather than drawn from quads, so it is as sharp as the screen at any size: a square
// face (the sun's colour, or the moon's picture lit in its phase) with light glowing round it. The glow is the square
// blurred, the way light spreads from anything bright: three blurs, narrow to wide, each worked out exactly (a square
// blurred is a blurred band across times a blurred band up) and tinted from the colour close to the square out to the
// colour of the haze. So it is the same all the way round: it hugs the sides, is gentler by the corners, where less of
// the square is near, and further out it is round, with no corner reaching further than a side. Laid onto the sky as
// light (SkyRenderer screens the sun on and adds the moon), and the face leaves its light in the glow buffer for the
// bloom.
uniform vec4 uFace;      // rgb: the face's colour (for the moon, the tint of its picture); a: its half-width
uniform vec4 uGlow;      // rgb: the glow's colour far out; a: how far the glow reaches from the square
uniform vec4 uGlowNear;  // rgb: the glow's colour close to the square; a: how bright the glow is beside it
uniform vec4 uMoon;      // x: 1 for the moon; y, z: the sine and the cosine of the angle of its phase
uniform float uBloom;    // how much of the face's light goes to the bloom
layout(binding = 0) uniform sampler2D uPicture;  // the moon's picture, its face the middle 8 by 8 of 32 by 32

in vec2 vLocal;

layout(location = 0) out vec4 fragColor;
layout(location = 1) out vec4 fragGlow;

// Each blur: how wide it is, as a share of the glow's reach, how bright it is beside the middle of a side, and how
// much of it has the colour close to the square rather than the haze's.
const vec3 SPREAD = vec3(0.065, 0.17, 0.38);
const vec3 WEIGHT = vec3(0.327, 0.129, 0.132);
const vec3 NEAR = vec3(1.0, 0.5, 0.0);

// erfc, to within 1.5e-7 (Abramowitz and Stegun 7.1.26).
float erfcApprox(float x) {
    float z = abs(x);
    float t = 1.0 / (1.0 + 0.3275911 * z);
    float tail = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429)))) * exp(-z * z);
    return x < 0.0 ? 2.0 - tail : tail;
}

// How much of a band from -h to h reaches x once blurred by a bell curve s wide: 1 deep inside it, a half at its edge.
float blurredBand(float x, float h, float s) {
    float k = 0.70710678 / s;
    x = abs(x);
    return 0.5 * (erfcApprox((x - h) * k) - erfcApprox((x + h) * k));
}

void main() {
    float h = uFace.a;
    vec2 q = abs(vLocal) - vec2(h);
    // How far outside the square this is (less than nothing inside it), for an edge as sharp as the screen.
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0);
    float face = clamp(0.5 - d / max(fwidth(d), 1.0e-5), 0.0, 1.0);

    vec3 faceColor;
    if (uMoon.x > 0.5) {
        // The moon's eight by eight pixels, each lit or in shadow as on a ball lit from the side by the turning of the
        // month. Where the pixel's middle is on the ball, seen from below: up it (x) and along the moon's path (y).
        vec2 cell = clamp(floor(vec2(h - vLocal.x, vLocal.y + h) / (h * 0.25)), 0.0, 7.0);
        vec2 ball = ((cell + 0.5) * 0.25 - 1.0) * 0.70710678;
        float depth = sqrt(max(0.0, 1.0 - dot(ball, ball)));
        float lit = clamp((ball.y * uMoon.y + depth * uMoon.z) * 2.5 + 0.5, 0.0, 1.0);
        vec4 texel = texture(uPicture, 0.5 + vec2(-vLocal.x, vLocal.y) / (8.0 * h));
        faceColor = texel.rgb * texel.a * uFace.rgb * (0.05 + 0.95 * lit);
    } else {
        // The sun's face is a touch hotter towards its middle, the same all the way round.
        faceColor = uFace.rgb * (1.0 - 0.08 * smoothstep(0.3, 1.0, length(vLocal) / (h * 1.41421356)));
    }

    vec3 glow = vec3(0.0);
    for (int i = 0; i < 3; i++) {
        float s = SPREAD[i] * uGlow.a;
        float beside = blurredBand(h, h, s) * blurredBand(0.0, h, s);
        float blur = blurredBand(vLocal.x, h, s) * blurredBand(vLocal.y, h, s) / beside;
        glow += mix(uGlow.rgb, uGlowNear.rgb, NEAR[i]) * (WEIGHT[i] * blur);
    }

    // Faded out, round the middle, before the edge of the square it is drawn on.
    glow *= uGlowNear.a * (1.0 - smoothstep(0.6, 1.0, (length(vLocal) - h) / uGlow.a));
    fragColor = vec4(faceColor * face + glow * (1.0 - face), 1.0);
    fragGlow = vec4(faceColor * (face * uBloom), 1.0);
}
