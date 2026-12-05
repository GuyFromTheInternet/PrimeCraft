#version 460 core
// A square straight above the middle of the sky (the sun) or straight below it (the moon), in the frame that turns
// with them, made from the vertex number as a strip of two triangles (FullscreenPass.drawGenerated). vLocal is the
// place on it, in blocks of the sky, which is 100 blocks away.
uniform mat4 uMatrix;
// x: the height the square is at (100 for the sun, -100 for the moon), y: its half-width.
uniform vec2 uPlace;

out vec2 vLocal;

void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 2.0 - 1.0;
    vLocal = corner * uPlace.y;
    gl_Position = uMatrix * vec4(vLocal.x, uPlace.x, vLocal.y, 1.0);
}
