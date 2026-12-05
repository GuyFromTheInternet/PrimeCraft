#version 460 core
// The sun's shadow map (SunShadow.java): what the world and what moves in it hide from the sun, drawn from the sun's
// side with the same matrices and vertices as anything else. Only depth is kept; core.fsh reads it,
// blurred.
#include "frame.glsl"

#ifdef TERRAIN
// The world's terrain, many sections to a multi-draw: relative to each section's corner, which comes one to a draw.
layout(location = 0) in vec3 aSectionPosition;
layout(location = 5) in vec3 aSectionOffset;
#define aPosition (aSectionPosition + aSectionOffset)
#else
layout(location = 0) in vec3 aPosition;
#endif
layout(location = 1) in vec2 aUV;
layout(location = 2) in vec4 aColor;
layout(location = 3) in vec3 aNormal;

uniform mat4 uModelView;
uniform mat4 uProjection;
uniform mat4 uTextureMatrix;
uniform int uFlags;

out vec2 vUV;
out float vAlpha;

void main() {
    // What of the world's blocks is lit from all round (plants, torches, fire; see RenderSystem.setTerrain) is put
    // outside the map, so that it casts no shadow: all the corners of its faces are.
    if ((uFlags & FLAG_TERRAIN) != 0 && dot(aNormal, aNormal) < 0.25) {
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        vUV = vec2(0.0);
        vAlpha = 0.0;
        return;
    }

    gl_Position = uProjection * uModelView * vec4(aPosition, 1.0);
    vUV = (uTextureMatrix * vec4(aUV, 0.0, 1.0)).xy;
    vAlpha = aColor.a;
}
