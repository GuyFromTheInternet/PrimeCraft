#version 460 core
// One triangle over the whole viewport, made from the vertex number (FullscreenPass.java). vUV runs from 0 to 1
// across the viewport, as texture coordinates of a picture the size of it.
out vec2 vUV;

void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    vUV = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
