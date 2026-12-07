// The Milky Way's glow (Java: sky/milky_way.fsh; StarField): the light of its countless stars too faint to see one by
// one, with the dust lanes, star clouds and nebulae among them, from its map in galactic coordinates
// (sky/milky_way.png). It is worked out at the middle of each of the sky's pixels, so it is made of the same whole
// pixels as the stars, and it turns with them. Like the faintest stars it only comes out once the sky is fully dark,
// fades and reddens towards the horizon, is hidden behind the moon and is washed out by its light.
//
// With it come the other faint glows of a dark night: the zodiacal light, sunlight thrown back by the dust between the
// planets, a broad cone leaning up from where the sun has set (or will rise) along its path round the sky, fading out
// into a faint band right round the sky that brightens again opposite the sun (the gegenschein); and the airglow, the
// air's own faint green light, low over the horizon. Light pollution hides them all, the faintest parts first.
//
// sky.inverse takes the screen back to directions round the camera, as the stars are drawn; sky.galactic takes those to
// galactic ones (x towards the middle of the galaxy, y towards longitude 90, z its north pole); sky.day back into the
// frame where the moon stands straight below. sky.params.y is how bright the glow is drawn.
#include "frame.wgsl"
#include "pollution.wgsl"
#include "anaglyph.wgsl"
#include "sky_uniforms.wgsl"
#include "fullscreen.wgsl"

@group(2) @binding(0) var map: texture_2d<f32>;
@group(2) @binding(1) var mapSampler: sampler;

const MAP_LATITUDE: f32 = 60.0;
// The darkest night sky's brightness as the screen shows it (LightPollution's NIGHT_SKY): the faint glows are reckoned
// against it, and grow as the square root of their light, as light pollution's glow does.
const NIGHT_SKY: f32 = 0.016;

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// The zodiacal light along a direction. The sun goes round the sky across x, so its path is the circle x = 0, and the
// light lies along it. Against the darkest sky's own light it is sixteen times as bright 35 degrees from the sun, and
// fades as the square of the distance; it is some twenty-five degrees wide near the sun and wider further off; the band
// it fades into is a quarter as bright as the darkest sky, and the gegenschein, a patch some fifteen degrees across
// opposite the sun, half as bright again.
fn zodiacalLight(d: vec3<f32>) -> vec3<f32> {
    let elongation = degrees(acos(clamp(dot(d, frame.sunDir.xyz), -1.0, 1.0)));
    let latitude = degrees(asin(clamp(d.x, -1.0, 1.0)));
    let e = max(elongation, 15.0);
    let width = 6.0 + 0.2 * e;
    let t = latitude / width;
    let opposite = (180.0 - elongation) / 8.0;
    let near = 35.0 / e;
    let light = (16.0 * near * near + 0.25) * exp(-t * t) + 0.45 * exp(-opposite * opposite);
    return vec3<f32>(1.0, 0.94, 0.82) * NIGHT_SKY * (sqrt(1.0 + light) - 1.0);
}

// The airglow: brightest a little above the horizon, where we look through the most of the air that gives it off and
// the air below has not yet dimmed it; green, with a fainter red higher up.
fn airglow(d: vec3<f32>) -> vec3<f32> {
    let elevation = degrees(asin(clamp(d.y, -1.0, 1.0)));
    let low = exp(-elevation / 12.0) * smoothstep(-1.0, 5.0, elevation);
    let high = exp(-abs(elevation - 22.0) / 14.0);
    return vec3<f32>(0.4, 1.0, 0.5) * (0.0035 * low) + vec3<f32>(1.0, 0.3, 0.25) * (0.0012 * high);
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> FullscreenOut {
    return fullscreen_vertex(index);
}

@fragment
fn fs_main(in: FullscreenOut) -> SkyOut {
    let dark = smoothstep(0.6, 0.9, sky.sky.x);
    if (dark <= 0.0) {
        discard;
    }

    let world = skyPixelDirection(in.position);
    if (behindMoon(world) || world.y < -0.02) {
        discard;
    }

    let air = smoothstep(-0.02, 0.32, world.y);
    let moon = clamp(1.0 - 2.5 * sky.sky.y, 0.0, 1.0);
    var c = vec3<f32>(0.0);
    let g = sky.galactic * world;
    let latitude = degrees(asin(clamp(g.z, -1.0, 1.0)));
    if (abs(latitude) < MAP_LATITUDE) {
        let longitude = degrees(atan2(g.y, g.x));
        let at = vec2<f32>(0.5 - longitude / 360.0, (MAP_LATITUDE - latitude) / (2.0 * MAP_LATITUDE));
        let milkyWay = textureSampleLevel(map, mapSampler, at, 0.0).rgb * sky.params.y;
        c += milkyWay * (pollutionContrast(luminance(milkyWay), world) * moon * air);
    }

    // The zodiacal light is fainter for its size than the Milky Way, and the moon washes it out sooner.
    let zodiacal = zodiacalLight(world);
    let low = 1.0 - smoothstep(0.0, 0.5, world.y);
    c += zodiacal * (pollutionContrast(luminance(zodiacal), world) * clamp(1.0 - 4.0 * sky.sky.y, 0.0, 1.0)
        * smoothstep(-0.02, 0.15, world.y));
    let glow = airglow(world);
    c += glow * (pollutionContrast(luminance(glow), world) * moon * smoothstep(-0.02, 0.04, world.y));
    c *= dark * mix(vec3<f32>(1.0), vec3<f32>(1.0, 0.76, 0.52), low * low);
    if (sky.params.z != 0.0) {
        c = anaglyph(c);
    }
    return SkyOut(vec4<f32>(c, 1.0), vec4<f32>(0.0));
}
