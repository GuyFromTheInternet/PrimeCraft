#version 460 core
// The deep sky's galaxies, clusters and nebulae (StarField.java, DeepSkyCatalogue.java): each one a square on the
// plane touching the sky at its middle, as its picture is (a gnomonic projection), a sky pixel or two bigger all round
// so that every pixel of the sky its picture reaches is drawn whole. deep_sky.fsh works out what each pixel shows.
#include "frame.glsl"

// Its middle, with the picture's half-width on that plane; east, with its gain; north, with its layer in the texture
// array; and how faint it is (as a star's, 0 for magnitude -1.5 to 1 for 6.5 and fainter).
layout(location = 0) in vec4 aCentre;
layout(location = 1) in vec4 aEast;
layout(location = 2) in vec4 aNorth;
layout(location = 3) in vec4 aLook;

uniform mat4 uViewProjection;
uniform mat4 uInverseViewProjection;
uniform mat3 uYear;
uniform mat3 uStars;
// As for the stars (stars.vsh).
uniform vec4 uSky;
uniform float uPixel;
// The pictures' size in pixels.
uniform float uSize;

flat out vec3 vCentre;
flat out vec3 vEast;
flat out vec3 vNorth;
// x: the picture's half-width; y: its gain; z: its layer; w: the level of detail to read it at.
flat out vec4 vLook;
flat out float vFaint;
flat out float vSeen;

const vec2 CORNERS[4] = vec2[4](vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0), vec2(1.0, 1.0));

vec3 directionAt(vec2 ndc) {
    vec4 near = uInverseViewProjection * vec4(ndc, -1.0, 1.0);
    vec4 far = uInverseViewProjection * vec4(ndc, 1.0, 1.0);
    return normalize(far.xyz / far.w - near.xyz / near.w);
}

void main() {
    mat3 turn = uStars * uYear;
    vec3 centre = turn * aCentre.xyz;
    vec3 east = turn * aEast.xyz;
    vec3 north = turn * aNorth.xyz;
    float halfWidth = aCentre.w;
    float faint = aLook.x;
    // How wide one of the sky's pixels is, in the middle of the screen, in radians.
    float skyPixel = length(cross(directionAt(vec2(0.0)), directionAt(vec2(0.0, 2.0 * uPixel * uViewport.w))));
    // Like the stars, the faint ones come out last as the sky darkens, and the moon's light washes them out.
    float seen = smoothstep(faint * 0.6, faint * 0.6 + 0.3, uSky.x) * clamp(1.0 - 2.5 * uSky.y * max(faint, 0.4), 0.0, 1.0);
    vCentre = centre;
    vEast = east;
    vNorth = north;
    vFaint = faint;
    vSeen = seen;
    // The level of detail at which one of the picture's pixels is as wide as one of the sky's.
    vLook = vec4(halfWidth, aEast.w, aNorth.w, log2(max(skyPixel * uSize / (2.0 * halfWidth), 1.0e-3)));
    if (seen <= 0.0) {
        gl_Position = vec4(0.0, 0.0, 2.0, 1.0);
        return;
    }

    vec2 k = CORNERS[gl_VertexID];
    float reach = halfWidth + 2.0 * skyPixel;
    vec3 corner = centre + (k.x * east + k.y * north) * reach;
    gl_Position = uViewProjection * vec4(corner * 100.0, 1.0);
}
