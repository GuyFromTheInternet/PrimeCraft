// The stars (Java: sky/stars.vsh and sky/stars.fsh; StarField), each drawn as a little sprite of the sky's pixels: put
// where its direction falls on the screen, dimmed and reddened by the air near the horizon, and twinkling. It is not
// snapped to the screen's pixels, which would have each star hop to the next one in its own time as the sky turns: the
// fragments spread it over the pixels it covers, so the whole field glides together. Faint stars only come out once
// the sky is dark, and the moon's light and light pollution wash them out. The Milky Way's grain (kind 4) is drawn the
// same way, but holds steady.
//
// The Java drew each star as a point of gl_PointSize pixels. wgpu has no wide points, so each is an instance of a
// square of four corners, as wide and centred where the point was; as OpenGL dropped a point whose middle was outside
// the view, so is the square.
#include "frame.wgsl"
#include "pollution.wgsl"
#include "anaglyph.wgsl"
#include "sky_uniforms.wgsl"

struct Star {
    @location(0) dir: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) look: vec4<u32>,
};

struct StarOut {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) @interpolate(flat) kind: u32,
    @location(2) @interpolate(flat) sparkle: f32,
    // The middle of the sprite on the screen, in pixels from the top left, as the fragment's position counts.
    @location(3) @interpolate(flat) center: vec2<f32>,
};

const SIZES = array<f32, 5>(5.0, 3.0, 3.0, 1.0, 1.0);
const CORNERS = array<vec2<f32>, 4>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, 1.0));

fn dropped() -> StarOut {
    var out: StarOut;
    out.position = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    out.color = vec3<f32>(0.0);
    out.kind = 3u;
    out.sparkle = 0.0;
    out.center = vec2<f32>(0.0);
    return out;
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32, star: Star) -> StarOut {
    let world = sky.stars * (sky.year * star.dir);
    let kind = min(star.look.x, 4u);
    let faint = f32(star.look.y) / 255.0;
    let phase = f32(star.look.z) / 255.0 * 6.2831853;
    let speed = 0.02 + f32(star.look.w) / 255.0 * 0.11;
    let t = sky.sky.w;
    let seen = smoothstep(faint * 0.6, faint * 0.6 + 0.3, sky.sky.x);
    let low = 1.0 - smoothstep(0.0, 0.5, world.y);
    let air = smoothstep(-0.02, 0.1 + 0.22 * faint, world.y);
    var twinkle = 1.0;
    if (kind != 4u) {
        twinkle = 1.0 + (0.07 + 0.25 * low) * (0.6 * sin(t * speed + phase) + 0.4 * sin(t * speed * 2.7 + phase * 3.0));
    }
    // Light pollution hides the stars fainter than the eye can find against its glow, and the Milky Way's grain as it
    // hides the glow it is part of (milky_way.wgsl), by the light of the part of it the point stands for.
    var town: f32;
    if (kind == 4u) {
        let cell = max(star.color.a - 0.05, 0.0) * 2.0;
        town = pollutionContrast(cell * cell * 0.7, world);
    } else {
        town = pollutionStar(faint * 8.0 - 1.5, world);
    }
    let brightness = star.color.a * seen * air * twinkle * town * clamp(1.0 - 2.5 * sky.sky.y * faint, 0.0, 1.0);
    if (behindMoon(world) || brightness < 0.008) {
        // Outside the view, so dropped.
        return dropped();
    }

    let clip = sky.matrix * vec4<f32>(world * 100.0, 1.0);
    if (any(abs(clip.xy) > vec2<f32>(clip.w)) || clip.z < 0.0 || clip.z > clip.w) {
        // Its middle is outside the view: OpenGL dropped such a point whole.
        return dropped();
    }

    var color = star.color.rgb * brightness * mix(vec3<f32>(1.0), vec3<f32>(1.0, 0.76, 0.52), low * low);
    if (sky.params.z != 0.0) {
        color = anaglyph(color);
    }
    var out: StarOut;
    out.color = color;
    out.kind = kind;
    out.sparkle = 0.6 + 0.4 * sin(t * speed * 2.3 + phase * 2.0);
    // Its middle in pixels from the top left, as the fragments' positions count.
    let ndc = clip.xy / clip.w;
    out.center = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * frame.viewport.xy;
    // A pixel more all round than the sprite, for the screen pixels it only partly covers: the point's size.
    let size = SIZES[kind] * sky.params.x + 2.0;
    let corner = CORNERS[index] * size * frame.viewport.zw * clip.w;
    out.position = clip + vec4<f32>(corner, 0.0, 0.0);
    return out;
}

// How bright the sprite's pixel (x, y) from its middle is.
fn sprite(x: i32, y: i32, reach: i32, kind: u32, sparkle: f32) -> f32 {
    let ax = abs(x);
    let ay = abs(y);
    if (ax > reach || ay > reach) {
        return 0.0;
    }

    if (ax + ay == 0) {
        return 1.0;
    } else if (ax == 0 || ay == 0) {
        let along = ax + ay;
        if (kind == 0u) {
            return select(0.3, 0.78, along == 1) * sparkle;
        } else if (kind == 1u) {
            return 0.52 * sparkle;
        }
        return 0.26 * sparkle;
    } else if (ax == 1 && ay == 1) {
        if (kind == 0u) {
            return 0.24;
        } else if (kind == 1u) {
            return 0.1;
        }
        return 0.0;
    }

    return 0.0;
}

// How much of the span from lo to hi lies in the sprite's pixel i along one axis, all in the sky's pixels.
fn overlap(lo: f32, hi: f32, i: i32) -> f32 {
    return max(0.0, min(hi, f32(i) + 0.5) - max(lo, f32(i) - 0.5));
}

@fragment
fn fs_main(in: StarOut) -> SkyOut {
    let pixel = sky.params.x;
    let reach = i32(SIZES[in.kind]) / 2;
    // This screen pixel, in the sky's pixels from the middle of the sprite.
    let lo = (in.position.xy - 0.5 - in.center) / pixel;
    let hi = lo + 1.0 / pixel;
    let first = vec2<i32>(floor(lo + 0.5));
    let last = vec2<i32>(floor(hi + 0.5));
    var k = 0.0;
    for (var y = first.y; y <= last.y; y++) {
        let oy = overlap(lo.y, hi.y, y);
        for (var x = first.x; x <= last.x; x++) {
            k += sprite(x, y, reach, in.kind, in.sparkle) * overlap(lo.x, hi.x, x) * oy;
        }
    }

    // As a share of the screen pixel, a sky pixel being sky.params.x screen pixels across.
    k *= pixel * pixel;
    if (k <= 0.0) {
        discard;
    }

    return SkyOut(vec4<f32>(in.color * k, 1.0), vec4<f32>(0.0));
}
