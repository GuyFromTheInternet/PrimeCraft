// The light on the world: the whole sky, the sun or the moon in its direction, and the warm light of torches, lava and
// fire (Java: shaders/include/lighting.glsl). Needs frame.wgsl. WorldLight.java works out the same thing on the CPU (lit
// from all round, nothing hidden), for the fog, the murk under water and the shadows of entities.
#include "frame.wgsl"

// How bright a light level looks, 0 to 1 for levels 0 to 15: the shape of b1.7.3's light, without its floor.
fn lightCurve(f: f32) -> f32 {
    return f / ((1.0 - f) * 3.0 + 1.0);
}

// The Brightness option: 0 leaves a colour as it is, 1 lifts the dark as far as it goes.
fn brightnessLift(c: vec3<f32>, g: f32) -> vec3<f32> {
    var inv = 1.0 - min(c, vec3<f32>(1.0));
    inv *= inv;
    return c * (1.0 - g) + (1.0 - inv * inv) * g;
}

// How much of the light from all round falls on a face: most from above, least from below, and a little more on north
// and south faces than on east and west ones, the way Minecraft has always shaded its blocks.
fn faceShade(n: vec3<f32>) -> f32 {
    return 0.75 + 0.25 * n.y + 0.05 * abs(n.z) - 0.1 * abs(n.x);
}

// The colour of the light on a surface at a sky and block light level (0 to 15 each, fractions blending between them),
// facing a world-space normal (see facedBy in frame.wgsl: a zero normal means lit from all round, like a plant, a
// particle or the rain), with a share of it hidden by the blocks around it, 0 to 1 (ambient occlusion, at the corners of
// smoothly lit faces). sun is how much of the sun (or the moon) the surface sees, 0 to 1, from the sun's shadow map (see
// core.wgsl), and how far to trust that, 0 to 1: where it is not trusted, past the shadow map, how open the sky is above
// says.
fn worldLight(sky: f32, block: f32, n: vec3<f32>, hidden: f32, sun: vec2<f32>) -> vec3<f32> {
    let faced = facedBy(n);
    var nn = vec3<f32>(0.0);
    if (faced > 0.0) {
        nn = normalize(n);
    }
    let l = frame.lightDir.xyz;
    let shade = mix(1.0, faceShade(nn), faced);
    // A hidden corner gets less of the light from all round (as much less as b1.7.3's smooth lighting gave it), less of
    // the torches', and only a little less of the sun's, which comes from one way and is only partly blocked.
    let aoAround = 1.0 - 0.8 * hidden;
    let aoSun = 1.0 - 0.45 * hidden;
    let aoBlock = 1.0 - 0.6 * hidden;

    // The sky: light from the whole dome, as much as the sky light level lets in, and the sun's or the moon's own light
    // where it is seen, wrapped a little round the edge of a face so that nothing turns hard black. Where the sun is
    // seen it shines in full, the sky light level notwithstanding: through a window, into the mouth of a cave. Past the
    // shadow map the sun is taken to be seen where the sky is open enough. Where no sky light gets at all, no sun does
    // either, whatever the map says: it may be missing what shades a cave, as chunks are still being built.
    let skyBr = lightCurve(clamp((sky - frame.skyAmbient.a) / 15.0, 0.0, 1.0));
    let openBr = lightCurve(clamp((15.0 - frame.skyAmbient.a) / 15.0, 0.0, 1.0));
    let direct = mix(0.5 + 0.5 * max(l.y, 0.0), max(dot(nn, l) * 0.8 + 0.2, 0.0), faced);
    let sunSeen = mix(smoothstep(11.5, 15.0, sky), sun.x, sun.y) * smoothstep(0.0, 4.0, sky);
    let sunBr = mix(skyBr, openBr, sun.y);
    let skyLight = min(
        skyBr * frame.skyAmbient.rgb * (shade * aoAround) + sunBr * frame.sunLight.rgb * (direct * sunSeen * aoSun),
        vec3<f32>(1.0),
    );

    // Torches, fire and lava: warm, whiter close to the source, a deeper orange in the Nether.
    let b = clamp(block / 15.0, 0.0, 1.0);
    let near = b * b;
    let blockBr = lightCurve(b) * frame.sunLight.a * mix(0.82, 1.0, shade) * aoBlock;
    var blockLight: vec3<f32>;
    if (frame.lightDir.w > 0.5) {
        blockLight = blockBr * vec3<f32>(1.05, 0.62 + 0.28 * near, 0.36 + 0.36 * near);
    } else {
        blockLight = blockBr * vec3<f32>(1.0, 0.7 + 0.22 * near, 0.42 + 0.38 * near);
    }
    blockLight = min(blockLight, vec3<f32>(1.0));

    // The two add up like lights on a screen, neither taking the other past white; nowhere is ever quite black.
    var c = 1.0 - (1.0 - skyLight) * (1.0 - blockLight);
    c += frame.ambientFloor.rgb * (1.0 - c) * aoAround;
    c *= frame.tint.rgb;
    if (frame.ambientFloor.a > 0.0) {
        c = brightnessLift(c, frame.ambientFloor.a);
    }

    return c;
}
