// Light pollution (LightPollution.java, which works out the same on the CPU): the glow of towns over the night sky, and
// how it hides the faint things in it. Needs frame.glsl.

// The domes of light over towns beyond the horizon: the way each lies (radians round from +x towards +z), how wide
// it is and how bright; the glow between them; and what makes their mean round the horizon 1.
const vec3 DOME_WAYS = vec3(3.58, 1.4, 5.58);
const vec3 DOME_WIDTHS = vec3(0.45, 0.32, 0.28);
const vec3 DOME_STRENGTHS = vec3(1.6, 0.9, 0.5);
const float DOME_FLOOR = 0.35;
const float DOME_SCALE = 1.0 / (DOME_FLOOR + (1.6 * 0.45 + 0.9 * 0.32 + 0.5 * 0.28) * 0.2820948);
// A faint glow (the Milky Way, a galaxy, a nebula, the zodiacal light) has half faded where its light as drawn is this
// share of the light pollution's, reckoned against the darkest sky's; it is a fifth gone at twice that, nearly all
// gone at a third of it.
const float POLLUTION_CONTRAST = 0.015;

// How much brighter than overhead light pollution is along a unit direction: more towards the horizon, most under a
// town's dome, and below the horizon as at it.
float pollutionProfile(vec3 d) {
    if (uPollution.z <= 0.0) {
        return 1.0;
    }

    float way = atan(d.z, d.x);
    vec3 off = mod(way - DOME_WAYS + 3.14159265, 6.2831853) - 3.14159265;
    vec3 t = off / DOME_WIDTHS;
    float dome = DOME_FLOOR + dot(DOME_STRENGTHS, exp(-t * t));
    float k = mix(1.0, dome * DOME_SCALE, uPollution.w);
    float elevation = degrees(asin(clamp(d.y, 0.0, 1.0)));
    return 1.0 + uPollution.z * k * exp(-elevation / (5.0 + 6.0 * k));
}

// How much brighter than the darkest sky light pollution makes it along a direction (0 for none).
float pollutionExcess(vec3 d) {
    return uPollution.x <= 0.0 ? 0.0 : uPollution.x * pollutionProfile(d);
}

// The glow of light pollution along a direction, to add to the sky's colour. On the screen's scale it grows as the
// square root of the light: a sky a hundred times brighter looks about ten times as bright.
vec3 pollutionGlow(vec3 d) {
    float g = pollutionExcess(d);
    return g <= 0.0 ? vec3(0.0) : uPollutionGlow.rgb * (sqrt(1.0 + g) - 1.0);
}

// How much of a faint glow, of a brightness as drawn, still shows against light pollution along a direction.
float pollutionContrast(float brightness, vec3 d) {
    float g = pollutionExcess(d);
    if (g <= 0.0) {
        return 1.0;
    }

    float x = brightness / (POLLUTION_CONTRAST * g);
    return x * x / (x * x + 1.0);
}

// How much of a star of a magnitude still shows along a direction: the faintest the eye finds against the glow
// overhead is uPollution.y, and a brighter glow lower down hides more, by two magnitudes for each ten times the light.
float pollutionStar(float magnitude, vec3 d) {
    if (uPollution.x <= 0.0) {
        return 1.0;
    }

    float limit = uPollution.y - 2.0 * log((1.0 + pollutionExcess(d)) / (1.0 + uPollution.x)) / log(10.0);
    return 1.0 - smoothstep(limit - 0.4, limit + 0.4, magnitude);
}
