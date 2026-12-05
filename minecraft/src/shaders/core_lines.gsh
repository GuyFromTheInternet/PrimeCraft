#version 460 core
// Lines as thin quads facing the screen. Core profile OpenGL draws no line wider than a pixel, and the game wants wider
// ones (the outline round the block in sight is two pixels), so each line becomes a quad its width across, with half
// its width added at each end so that the corners of an outline close up.

layout(lines) in;
layout(triangle_strip, max_vertices = 4) out;

uniform vec3 uLine; // width in pixels, then the viewport's width and height

in VertexData {
    vec4 color;
    vec2 uv;
    vec3 eye;
    vec3 normal;
    vec4 light;
    vec4 shadow;
} v[];

out VertexData {
    vec4 color;
    vec2 uv;
    vec3 eye;
    vec3 normal;
    vec4 light;
    vec4 shadow;
} o;

// Emits a corner at fraction t of the way from the first end of the line to the second, moved by an offset in
// normalised device coordinates.
void corner(float t, vec4 position, vec2 offset) {
    o.color = mix(v[0].color, v[1].color, t);
    o.uv = mix(v[0].uv, v[1].uv, t);
    o.eye = mix(v[0].eye, v[1].eye, t);
    o.normal = mix(v[0].normal, v[1].normal, t);
    o.light = mix(v[0].light, v[1].light, t);
    o.shadow = mix(v[0].shadow, v[1].shadow, t);
    gl_Position = vec4(position.xy + offset * position.w, position.zw);
    EmitVertex();
}

void main() {
    vec4 p0 = gl_in[0].gl_Position;
    vec4 p1 = gl_in[1].gl_Position;
    // Cut the line where it crosses the near plane, so that both ends are in front of the camera.
    float d0 = p0.z + p0.w;
    float d1 = p1.z + p1.w;
    if (d0 < 0.0 && d1 < 0.0) {
        return;
    }

    float t0 = 0.0;
    float t1 = 1.0;
    if (d0 < 0.0) {
        t0 = d0 / (d0 - d1);
    } else if (d1 < 0.0) {
        t1 = d0 / (d0 - d1);
    }

    vec4 a = mix(gl_in[0].gl_Position, gl_in[1].gl_Position, t0);
    vec4 b = mix(gl_in[0].gl_Position, gl_in[1].gl_Position, t1);
    vec2 half_size = uLine.yz * 0.5;
    vec2 dir = b.xy / b.w * half_size - a.xy / a.w * half_size;
    float len = length(dir);
    dir = len > 1.0e-5 ? dir / len : vec2(1.0, 0.0);
    float w = uLine.x * 0.5;
    vec2 across = vec2(-dir.y, dir.x) * w / half_size;
    vec2 along = dir * w / half_size;
    corner(t0, a, across - along);
    corner(t0, a, -across - along);
    corner(t1, b, across + along);
    corner(t1, b, -across + along);
    EndPrimitive();
}
