#version 460 core
// The Milky Way's glow (StarField.java): the light of its countless stars too faint to see one by one, with the dust
// lanes, star clouds and nebulae among them, from its map in galactic coordinates (sky/milky_way.png). It is worked
// out at the middle of each of the sky's pixels, so it is made of the same whole pixels as the stars, and it turns
// with them. Like the faintest stars it only comes out once the sky is fully dark, fades and reddens towards the
// horizon, is hidden behind the moon and is washed out by its light.
//
// With it come the other faint glows of a dark night: the zodiacal light, sunlight thrown back by the dust between the
// planets, a broad cone leaning up from where the sun has set (or will rise) along its path round the sky, fading out
// into a faint band right round the sky that brightens again opposite the sun (the gegenschein); and the airglow, the
// air's own faint green light, low over the horizon. Light pollution hides them all, the faintest parts first.
#include "frame.glsl"
#include "pollution.glsl"
#include "anaglyph.glsl"

layout(binding = 0) uniform sampler2D uMap;
// From the screen (normalised device coordinates) back to directions round the camera, as the stars are drawn.
uniform mat4 uInverseViewProjection;
// From those directions to galactic ones (x towards the middle of the galaxy, y towards longitude 90, z its north
// pole), and back into the frame where the moon stands straight below.
uniform mat3 uGalactic;
uniform mat3 uDay;
// As for the stars (stars.vsh): how dark the sky is, how much the moon pales faint things, the moon's half-width.
uniform vec4 uSky;
uniform float uPixel;
uniform float uStrength;
uniform int uAnaglyph;

layout(location = 0) out vec4 fragColor;
layout(location = 1) out vec4 fragGlow;

const float MAP_LATITUDE = 60.0;
// The darkest night sky's brightness as the screen shows it (LightPollution.NIGHT_SKY): the faint glows are reckoned
// against it, and grow as the square root of their light, as light pollution's glow does.
const float NIGHT_SKY = 0.016;

float luminance(vec3 c) {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

// The zodiacal light along a direction. The sun goes round the sky across x, so its path is the circle x = 0, and
// the light lies along it. Against the darkest sky's own light it is sixteen times as bright 35 degrees from the sun,
// and fades as the square of the distance; it is some twenty-five degrees wide near the sun and wider further off;
// the band it fades into is a quarter as bright as the darkest sky, and the gegenschein, a patch some fifteen degrees
// across opposite the sun, half as bright again.
vec3 zodiacalLight(vec3 d) {
    float elongation = degrees(acos(clamp(dot(d, uSunDir.xyz), -1.0, 1.0)));
    float latitude = degrees(asin(clamp(d.x, -1.0, 1.0)));
    float e = max(elongation, 15.0);
    float width = 6.0 + 0.2 * e;
    float t = latitude / width;
    float opposite = (180.0 - elongation) / 8.0;
    float light = (16.0 * pow(35.0 / e, 2.0) + 0.25) * exp(-t * t) + 0.45 * exp(-opposite * opposite);
    return vec3(1.0, 0.94, 0.82) * NIGHT_SKY * (sqrt(1.0 + light) - 1.0);
}

// The airglow: brightest a little above the horizon, where we look through the most of the air that gives it off and
// the air below has not yet dimmed it; green, with a fainter red higher up.
vec3 airglow(vec3 d) {
    float elevation = degrees(asin(clamp(d.y, -1.0, 1.0)));
    float low = exp(-elevation / 12.0) * smoothstep(-1.0, 5.0, elevation);
    float high = exp(-abs(elevation - 22.0) / 14.0);
    return vec3(0.4, 1.0, 0.5) * (0.0035 * low) + vec3(1.0, 0.3, 0.25) * (0.0012 * high);
}

void main() {
    float dark = smoothstep(0.6, 0.9, uSky.x);
    if (dark <= 0.0) {
        discard;
    }

    vec2 window = (floor(gl_FragCoord.xy / uPixel) + 0.5) * uPixel;
    vec2 ndc = window * uViewport.zw * 2.0 - 1.0;
    vec4 near = uInverseViewProjection * vec4(ndc, -1.0, 1.0);
    vec4 far = uInverseViewProjection * vec4(ndc, 1.0, 1.0);
    vec3 world = normalize(far.xyz / far.w - near.xyz / near.w);
    vec3 turned = transpose(uDay) * world;
    bool behindMoon = turned.y < 0.0 && max(abs(turned.x), abs(turned.z)) < uSky.z;
    if (behindMoon || world.y < -0.02) {
        discard;
    }

    float air = smoothstep(-0.02, 0.32, world.y);
    float moon = clamp(1.0 - 2.5 * uSky.y, 0.0, 1.0);
    vec3 c = vec3(0.0);
    vec3 g = uGalactic * world;
    float latitude = degrees(asin(clamp(g.z, -1.0, 1.0)));
    if (abs(latitude) < MAP_LATITUDE) {
        float longitude = degrees(atan(g.y, g.x));
        vec3 milkyWay = texture(uMap, vec2(0.5 - longitude / 360.0, (MAP_LATITUDE - latitude) / (2.0 * MAP_LATITUDE))).rgb * uStrength;
        c += milkyWay * (pollutionContrast(luminance(milkyWay), world) * moon * air);
    }

    // The zodiacal light is fainter for its size than the Milky Way, and the moon washes it out sooner.
    vec3 zodiacal = zodiacalLight(world);
    float low = 1.0 - smoothstep(0.0, 0.5, world.y);
    c += zodiacal * (pollutionContrast(luminance(zodiacal), world) * clamp(1.0 - 4.0 * uSky.y, 0.0, 1.0) * smoothstep(-0.02, 0.15, world.y));
    vec3 glow = airglow(world);
    c += glow * (pollutionContrast(luminance(glow), world) * moon * smoothstep(-0.02, 0.04, world.y));
    c *= dark * mix(vec3(1.0), vec3(1.0, 0.76, 0.52), low * low);
    fragColor = vec4(uAnaglyph != 0 ? anaglyph(c) : c, 1.0);
    fragGlow = vec4(0.0);
}
