// The sky's colour in any direction and the fog that fades the world into it (Java: shaders/include/atmosphere.glsl).
// Needs frame.wgsl. skyColor follows Atmosphere.skyColor in the game's code, which the CPU still uses for the clouds
// and the light.
#include "frame.wgsl"
#include "pollution.wgsl"

fn smoothRange(edge0: f32, edge1: f32, v: f32) -> f32 {
    let t = clamp((v - edge0) / (edge1 - edge0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// The colour of the sky along a unit direction: horizon to zenith, the sunset glow on the sun's side with the pink
// belt opposite it, the broad brightening around the sun, the haze around the moon, and light pollution's glow.
fn skyColor(d: vec3<f32>) -> vec3<f32> {
    var c: vec3<f32>;
    if (d.y >= 0.0) {
        c = mix(frame.horizon.rgb, frame.zenith.rgb, sqrt(d.y));
    } else {
        c = mix(frame.horizon.rgb, frame.horizon.rgb * 0.35 + frame.zenith.rgb * 0.1, smoothRange(0.0, -0.3, d.y));
    }

    let glowStrength = frame.glow.a;
    if (glowStrength > 0.0) {
        let hl = length(d.xz);
        let sl = length(frame.sunDir.xz);
        var toward = 0.0;
        if (hl > 1.0e-4 && sl > 1.0e-4) {
            toward = dot(d.xz, frame.sunDir.xz) / (hl * sl);
        }
        let side = (toward + 1.0) * 0.5;
        var band: f32;
        if (d.y >= 0.0) {
            band = exp(-d.y * 4.5);
        } else {
            band = exp(d.y * 10.0);
        }
        let w = min(glowStrength * side * side * side * band, 0.9);
        c = mix(c, frame.glow.rgb, w);
        let away = (1.0 - toward) * 0.5;
        let belt = glowStrength * away * away * exp(-abs(d.y - 0.1) * 10.0) * 0.3;
        c = mix(c, vec3<f32>(0.75, 0.52, 0.64) * max(frame.zenith.a, 0.3), belt);
    }

    let toSun = dot(d, frame.sunDir.xyz);
    if (toSun > 0.0 && frame.halo.a > 0.0) {
        let t2 = toSun * toSun;
        c += frame.halo.rgb * ((t2 * t2 * 0.1 + t2 * 0.05) * frame.halo.a);
    } else if (toSun < 0.0 && frame.horizon.a > 0.0) {
        let t2 = toSun * toSun;
        let t4 = t2 * t2;
        c += vec3<f32>(0.05, 0.07, 0.11) * (t4 * t4 * frame.horizon.a);
    }

    c += pollutionGlow(d);
    return min(c, vec3<f32>(1.0));
}

// The fog's colour looking along a direction: the sky just above the horizon that way, tinted by the biome, paled by
// mist and falling snow, and darkened where the camera is shut away from the sky.
fn fogColorToward(d: vec3<f32>) -> vec3<f32> {
    let hl = length(d.xz);
    var h = vec2<f32>(1.0, 0.0);
    if (hl >= 1.0e-4) {
        h = d.xz / hl;
    }
    let ey = clamp(d.y * 0.3, 0.0, 1.0) * 0.15 + 0.03;
    let s = sqrt(1.0 - ey * ey);
    var c = skyColor(vec3<f32>(h.x * s, ey, h.y * s)) * frame.fogTint.rgb;
    c = mix(c, frame.mist.rgb, frame.mist.a);
    c = mix(c, frame.snow.rgb, frame.snow.a);
    return mix(c, frame.cave.rgb, frame.cave.a);
}

// How much ground mist lies along a ray from the camera: mist thins out exponentially above frame.haze.z.
fn groundMist(distance: f32, dir: vec3<f32>) -> f32 {
    if (frame.haze.y <= 0.0) {
        return 0.0;
    }

    let falloff = 0.09;
    let start = frame.haze.y * exp(-falloff * (frame.camera.y - frame.haze.z));
    let k = falloff * dir.y * distance;
    var amount: f32;
    if (abs(k) < 1.0e-3) {
        amount = start * distance;
    } else {
        amount = start * distance * (1.0 - exp(-k)) / k;
    }
    return 1.0 - exp(-amount);
}

// The sky's dome as sky.fsh draws it along a unit direction, under the sun, the moon and the stars: the sky's colour,
// turning into the fog's colour towards the horizon, and darker below it.
fn skyDome(dir: vec3<f32>) -> vec3<f32> {
    let elevation = degrees(asin(clamp(dir.y, -1.0, 1.0)));
    var c = skyColor(dir);
    let toFog = smoothRange(12.0, -4.0, elevation) * 0.7 + smoothRange(0.0, -6.0, elevation) * 0.3;
    c = mix(c, fogColorToward(dir), toFog);
    return c * (1.0 - smoothRange(-6.0, -60.0, elevation) * 0.55);
}

// How much of a point this far from the camera has faded into the sky behind it, at the far edge of the world: none
// short of where the fading starts (frame.worldEdge.x), all of it from where the terrain may end (frame.worldEdge.y)
// on, smoothly between. So the world thins away into the sky there rather than stopping at a line.
fn worldEdge(distance: f32) -> f32 {
    return smoothRange(frame.worldEdge.x, frame.worldEdge.y, distance);
}

// What applyFog gives back: GLSL's return value and its two out parameters.
struct Fogged {
    color: vec3<f32>,
    visibility: f32,
    edge: f32,
};

// Fades a colour seen at an eye-space position into the fog. fog: x start, y end, z density, w mode (0 the sky's
// fog, 1 exponential toward flatColor, 2 linear toward flatColor).
// In the sky's fog the air veils what is far toward the fog's colour: its haze, the ground mist, and the weather's own
// fog (rain, storms, morning mist) rising from start to end, as thick as z (0 to 1) at its end. Then, toward the far
// edge of the world, what is seen fades into what is behind it: edge is how much, for the caller to mix in the sky as it
// was drawn behind the pixel (or the sky's dome, skyDome, where that picture is not to hand). In the other modes edge
// is 0. visibility is how much of the colour survives the fog and the edge together.
fn applyFog(color: vec3<f32>, eye: vec3<f32>, fog: vec4<f32>, flatColor: vec3<f32>) -> Fogged {
    let distance = length(eye);
    let mode = i32(fog.w + 0.5);
    var out: Fogged;
    out.edge = 0.0;
    if (mode == 1) {
        out.visibility = exp(-fog.z * distance);
        out.color = mix(flatColor, color, out.visibility);
        return out;
    }

    let t = clamp((distance - fog.x) / (fog.y - fog.x), 0.0, 1.0);
    if (mode == 2) {
        out.visibility = 1.0 - t;
        out.color = mix(flatColor, color, out.visibility);
        return out;
    }

    let dir = normalize(mat3Of(frame.viewInverse) * eye);
    // Air: haze builds up with distance, ground mist lies in the low places, and the weather's fog closes in.
    let haze = 1.0 - exp(-frame.haze.x * distance);
    let weather = fog.z * t * t * (3.0 - 2.0 * t);
    let mist = groundMist(distance, dir);
    let amount = 1.0 - (1.0 - haze) * (1.0 - weather) * (1.0 - mist);
    var fogColor = fogColorToward(dir);
    // Haze between the camera and the sun lights up.
    let sun = max(dot(dir, frame.sunDir.xyz), 0.0);
    fogColor += frame.scatter.rgb * (sun * sun * sun * sun * sun * sun * frame.haze.w * (0.4 + 0.6 * mist));
    out.edge = worldEdge(distance);
    out.visibility = (1.0 - amount) * (1.0 - out.edge);
    out.color = mix(color, min(fogColor, vec3<f32>(1.0)), amount);
    return out;
}
