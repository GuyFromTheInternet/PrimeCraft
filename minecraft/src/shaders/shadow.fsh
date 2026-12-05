#version 460 core
// Whether a point of what is drawn into the sun's shadow map (SunShadow.java) is in the light's way. Leaves, plants
// and anything else cut out of its texture are in it where they are more there than not: the texture is read smoothly
// in this pass (SunShadow's sampler), so that the edges of what is cut out are smooth curves through its texels rather
// than their square edges, and move smoothly over the map's texels as the sun goes over.
#include "frame.glsl"

layout(binding = 0) uniform sampler2D uTexture;
uniform int uFlags;

in vec2 vUV;
in float vAlpha;

void main() {
    if ((uFlags & FLAG_ALPHA_TEST) != 0 && (uFlags & FLAG_TEXTURE) != 0 && texture(uTexture, vUV).a * vAlpha <= 0.5) {
        discard;
    }
}
