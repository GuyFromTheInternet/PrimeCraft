// The sky's dome, worked out for every pixel (Java: sky/sky.fsh; SkyRenderer): the sky's colour in the pixel's
// direction, turning into the fog's colour towards the horizon, and darker below it (atmosphere.wgsl's skyDome). The
// far edge of the world fades into the picture this leaves (SceneTarget.copy_sky), so it has no seam against it. Drawn
// twice: first behind everything, then (the cover, sky.params.w) once more over whatever of the sun, the moon and the
// stars has gone below the horizon, fading in over the last few degrees so they sink out of sight rather than being cut
// off at a line.
#include "frame.wgsl"
#include "atmosphere.wgsl"
#include "anaglyph.wgsl"
#include "sky_uniforms.wgsl"
#include "fullscreen.wgsl"

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> FullscreenOut {
    return fullscreen_vertex(index);
}

@fragment
fn fs_main(in: FullscreenOut) -> SkyOut {
    // The Java's vUV ran up the screen. This uv runs down the target, which is up the screen in the scene, drawn upside
    // down (glWindow), and down it elsewhere.
    let ndc = vec2<f32>(in.uv.x * 2.0 - 1.0, select(1.0 - in.uv.y * 2.0, in.uv.y * 2.0 - 1.0, glWindow));
    let far = sky.inverse * vec4<f32>(ndc, 1.0, 1.0);
    let dir = normalize(mat3Of(frame.viewInverse) * (far.xyz / far.w));
    let elevation = degrees(asin(clamp(dir.y, -1.0, 1.0)));
    var alpha = 1.0;
    if (sky.params.w != 0.0) {
        alpha = smoothRange(0.0, -3.0, elevation);
        if (alpha <= 0.0) {
            discard;
        }
    }

    var c = skyDome(dir);
    if (sky.params.z != 0.0) {
        c = anaglyph(c);
    }

    return SkyOut(vec4<f32>(c, alpha), vec4<f32>(0.0));
}
