// The shell's placeholder sky: b1.7.3's sky and fog colours for the time of day, as a gradient, with the sun crossing
// it. It stands in for the port of PrimeCraft's sky (sky/*.fsh in the Java sources) and goes away with it.

#include "fullscreen.wgsl"

struct Shell {
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    // xy: the sun's place on screen, in units of the screen's height from its centre; z: its brightness;
    // w: the screen's width over its height.
    sun: vec4<f32>,
};

@group(0) @binding(0) var<uniform> shell: Shell;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> FullscreenOut {
    return fullscreen_vertex(index);
}

@fragment
fn fs_main(in: FullscreenOut) -> @location(0) vec4<f32> {
    // The horizon sits a third of the way up the screen.
    let up = (0.66 - in.uv.y) * 1.6;
    let t = smoothstep(-0.05, 0.9, up);
    var colour = mix(shell.horizon.rgb, shell.zenith.rgb, t);
    if (up < 0.0) {
        // Below the horizon: the fog colour, a little darker, as far land would be.
        colour = shell.horizon.rgb * 0.82;
    }
    let p = vec2<f32>((in.uv.x - 0.5) * shell.sun.w, 0.5 - in.uv.y);
    let d = abs(p - shell.sun.xy);
    // A square sun with an even glow, as PrimeCraft draws it.
    let core = step(max(d.x, d.y), 0.035);
    let glow = exp(-length(p - shell.sun.xy) * 9.0) * 0.35;
    colour = colour + vec3<f32>(1.0, 0.95, 0.8) * (core + glow) * shell.sun.z * step(-0.02, shell.sun.y);
    return vec4<f32>(colour, 1.0);
}
