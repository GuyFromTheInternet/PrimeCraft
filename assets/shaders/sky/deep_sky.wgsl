// The deep sky's galaxies, clusters and nebulae (Java: sky/deep_sky.vsh and sky/deep_sky.fsh; StarField,
// DeepSkyCatalogue).
//
// Each one is a square on the plane touching the sky at its middle, as its picture is (a gnomonic projection), a sky
// pixel or two bigger all round so that every pixel of the sky its picture reaches is drawn whole: an instance of four
// corners. The fragments work out what each pixel shows like the Milky Way's glow, at the middle of each of the sky's
// pixels, so it is made of the same whole pixels, from the picture's level of detail at which its pixels are as wide as
// the sky's: a pixel shows the mean light of the part of the object it covers, and as the sky turns, the light passes
// smoothly from pixel to pixel. Near the horizon the air dims and reddens it; it is hidden behind the moon; and light
// pollution hides its faint parts first, its bright core last. sky.params.y is the pictures' size in pixels.
#include "frame.wgsl"
#include "pollution.wgsl"
#include "anaglyph.wgsl"
#include "sky_uniforms.wgsl"

@group(2) @binding(0) var pictures: texture_2d_array<f32>;
@group(2) @binding(1) var picturesSampler: sampler;

struct Instance {
    // Its middle, with the picture's half-width on that plane; east, with its gain; north, with its layer in the texture
    // array; and how faint it is (as a star's, 0 for magnitude -1.5 to 1 for 6.5 and fainter).
    @location(0) centre: vec4<f32>,
    @location(1) east: vec4<f32>,
    @location(2) north: vec4<f32>,
    @location(3) look: vec4<f32>,
};

struct DeepOut {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) centre: vec3<f32>,
    @location(1) @interpolate(flat) east: vec3<f32>,
    @location(2) @interpolate(flat) north: vec3<f32>,
    // x: the picture's half-width; y: its gain; z: its layer; w: the level of detail to read it at.
    @location(3) @interpolate(flat) look: vec4<f32>,
    @location(4) @interpolate(flat) faint: f32,
    @location(5) @interpolate(flat) seen: f32,
};

const CORNERS = array<vec2<f32>, 4>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, 1.0));

@vertex
fn vs_main(@builtin(vertex_index) index: u32, instance: Instance) -> DeepOut {
    let turn = sky.stars * sky.year;
    let centre = turn * instance.centre.xyz;
    let east = turn * instance.east.xyz;
    let north = turn * instance.north.xyz;
    let halfWidth = instance.centre.w;
    let faint = instance.look.x;
    // How wide one of the sky's pixels is, in the middle of the screen, in radians.
    let skyPixel = length(cross(skyDirectionAt(vec2<f32>(0.0)), skyDirectionAt(vec2<f32>(0.0, 2.0 * sky.params.x * frame.viewport.w))));
    // Like the stars, the faint ones come out last as the sky darkens, and the moon's light washes them out.
    let seen = smoothstep(faint * 0.6, faint * 0.6 + 0.3, sky.sky.x) * clamp(1.0 - 2.5 * sky.sky.y * max(faint, 0.4), 0.0, 1.0);
    var out: DeepOut;
    out.centre = centre;
    out.east = east;
    out.north = north;
    out.faint = faint;
    out.seen = seen;
    // The level of detail at which one of the picture's pixels is as wide as one of the sky's.
    out.look = vec4<f32>(halfWidth, instance.east.w, instance.north.w, log2(max(skyPixel * sky.params.y / (2.0 * halfWidth), 1.0e-3)));
    if (seen <= 0.0) {
        out.position = vec4<f32>(0.0, 0.0, 2.0, 1.0);
        return out;
    }

    let k = CORNERS[index];
    let reach = halfWidth + 2.0 * skyPixel;
    let corner = centre + (k.x * east + k.y * north) * reach;
    out.position = skyClip(sky.matrix * vec4<f32>(corner * 100.0, 1.0));
    return out;
}

@fragment
fn fs_main(in: DeepOut) -> SkyOut {
    let world = skyPixelDirection(in.position);
    let along = dot(world, in.centre);
    if (along <= 0.0) {
        discard;
    }

    // On the plane touching the sky at its middle, east to the left and north up, as the picture is.
    let onPlane = world / along;
    let uv = 0.5 - vec2<f32>(dot(onPlane, in.east), dot(onPlane, in.north)) / (2.0 * in.look.x);
    if (any(uv < vec2<f32>(-0.05)) || any(uv > vec2<f32>(1.05))) {
        discard;
    }

    let air = smoothstep(-0.02, 0.1 + 0.22 * in.faint, world.y);
    if (behindMoon(world) || air <= 0.0) {
        discard;
    }

    var c = textureSampleLevel(pictures, picturesSampler, uv, i32(in.look.z + 0.5), max(in.look.w, 0.0)).rgb * in.look.y;
    c *= pollutionContrast(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), world);
    let low = 1.0 - smoothstep(0.0, 0.5, world.y);
    c *= in.seen * air * mix(vec3<f32>(1.0), vec3<f32>(1.0, 0.76, 0.52), low * low);
    if (dot(c, vec3<f32>(1.0)) <= 0.0) {
        discard;
    }

    if (sky.params.z != 0.0) {
        c = anaglyph(c);
    }
    return SkyOut(vec4<f32>(c, 1.0), vec4<f32>(0.0));
}
