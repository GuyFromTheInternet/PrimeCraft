// The sky's colour in any direction and the fog that fades the world into it. Needs frame.glsl.
// skyColor follows Atmosphere.skyColor in the game's code, which the CPU still uses for the clouds and the light.
#include "pollution.glsl"

float smoothRange(float edge0, float edge1, float v) {
    float t = clamp((v - edge0) / (edge1 - edge0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// The colour of the sky along a unit direction: horizon to zenith, the sunset glow on the sun's side with the pink
// belt opposite it, the broad brightening around the sun, the haze around the moon, and light pollution's glow.
vec3 skyColor(vec3 d) {
    vec3 c;
    if (d.y >= 0.0) {
        c = mix(uHorizon.rgb, uZenith.rgb, sqrt(d.y));
    } else {
        c = mix(uHorizon.rgb, uHorizon.rgb * 0.35 + uZenith.rgb * 0.1, smoothRange(0.0, -0.3, d.y));
    }

    float glowStrength = uGlow.a;
    if (glowStrength > 0.0) {
        float hl = length(d.xz);
        float sl = length(uSunDir.xz);
        float toward = hl > 1.0e-4 && sl > 1.0e-4 ? dot(d.xz, uSunDir.xz) / (hl * sl) : 0.0;
        float side = (toward + 1.0) * 0.5;
        float band = d.y >= 0.0 ? exp(-d.y * 4.5) : exp(d.y * 10.0);
        float w = min(glowStrength * side * side * side * band, 0.9);
        c = mix(c, uGlow.rgb, w);
        float away = (1.0 - toward) * 0.5;
        float belt = glowStrength * away * away * exp(-abs(d.y - 0.1) * 10.0) * 0.3;
        c = mix(c, vec3(0.75, 0.52, 0.64) * max(uZenith.a, 0.3), belt);
    }

    float toSun = dot(d, uSunDir.xyz);
    if (toSun > 0.0 && uHalo.a > 0.0) {
        float t2 = toSun * toSun;
        c += uHalo.rgb * ((t2 * t2 * 0.1 + t2 * 0.05) * uHalo.a);
    } else if (toSun < 0.0 && uHorizon.a > 0.0) {
        float t2 = toSun * toSun;
        float t4 = t2 * t2;
        c += vec3(0.05, 0.07, 0.11) * (t4 * t4 * uHorizon.a);
    }

    c += pollutionGlow(d);
    return min(c, vec3(1.0));
}

// The fog's colour looking along a direction: the sky just above the horizon that way, tinted by the biome, paled by
// mist and falling snow, and darkened where the camera is shut away from the sky.
vec3 fogColorToward(vec3 d) {
    float hl = length(d.xz);
    vec2 h = hl < 1.0e-4 ? vec2(1.0, 0.0) : d.xz / hl;
    float ey = clamp(d.y * 0.3, 0.0, 1.0) * 0.15 + 0.03;
    float s = sqrt(1.0 - ey * ey);
    vec3 c = skyColor(vec3(h.x * s, ey, h.y * s)) * uFogTint.rgb;
    c = mix(c, uMist.rgb, uMist.a);
    c = mix(c, uSnow.rgb, uSnow.a);
    return mix(c, uCave.rgb, uCave.a);
}

// How much ground mist lies along a ray from the camera: mist thins out exponentially above uHaze.z.
float groundMist(float distance, vec3 dir) {
    if (uHaze.y <= 0.0) {
        return 0.0;
    }

    const float falloff = 0.09;
    float start = uHaze.y * exp(-falloff * (uCamera.y - uHaze.z));
    float k = falloff * dir.y * distance;
    float amount = abs(k) < 1.0e-3 ? start * distance : start * distance * (1.0 - exp(-k)) / k;
    return 1.0 - exp(-amount);
}

// Fades a colour seen at an eye-space position into the fog. fog: x start, y end, z density, w mode (0 the sky's
// fog, 1 exponential toward flatColor, 2 linear toward flatColor). visibility is how much of the colour survives.
vec3 applyFog(vec3 color, vec3 eye, vec4 fog, vec3 flatColor, out float visibility) {
    float distance = length(eye);
    int mode = int(fog.w + 0.5);
    if (mode == 1) {
        visibility = exp(-fog.z * distance);
        return mix(flatColor, color, visibility);
    }

    float t = clamp((distance - fog.x) / (fog.y - fog.x), 0.0, 1.0);
    if (mode == 2) {
        visibility = 1.0 - t;
        return mix(flatColor, color, visibility);
    }

    vec3 dir = normalize(mat3(uViewInverse) * eye);
    // Air: haze builds up with distance, and the far edge of the world always fades fully into the sky behind it.
    float haze = 1.0 - exp(-uHaze.x * distance);
    float edge = t * t * (3.0 - 2.0 * t);
    float mist = groundMist(distance, dir);
    float amount = 1.0 - (1.0 - haze) * (1.0 - edge) * (1.0 - mist);
    vec3 fogColor = fogColorToward(dir);
    // Haze between the camera and the sun lights up.
    float sun = max(dot(dir, uSunDir.xyz), 0.0);
    fogColor += uScatter.rgb * (sun * sun * sun * sun * sun * sun * uHaze.w * (0.4 + 0.6 * mist));
    visibility = 1.0 - amount;
    return mix(color, min(fogColor, vec3(1.0)), amount);
}
