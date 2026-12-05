#version 460 core
// The pixels of a star's sprite (stars.vsh), in the sky's pixels (uPixel screen pixels across). The faint ones, and
// the Milky Way's grain, are a single pixel; the brighter ones a cross whose arms sparkle as the star twinkles, the
// very brightest two pixels long with the corners between them lit dimly. The sprite stands where the star is, between
// the screen's pixels as often as not, and each screen pixel takes the light of the part of it that falls on it: as the
// sky turns, the light passes smoothly from pixel to pixel, and every star moves with the rest.
in vec3 vColor;
flat in uint vKind;
flat in float vSparkle;
flat in vec2 vCenter;

uniform float uPixel;

layout(location = 0) out vec4 fragColor;
layout(location = 1) out vec4 fragGlow;

const float SIZES[5] = float[5](5.0, 3.0, 3.0, 1.0, 1.0);

// How bright the sprite's pixel (x, y) from its middle is.
float sprite(int x, int y, int reach) {
    int ax = abs(x);
    int ay = abs(y);
    if (ax > reach || ay > reach) {
        return 0.0;
    }

    if (ax + ay == 0) {
        return 1.0;
    } else if (ax == 0 || ay == 0) {
        int along = ax + ay;
        if (vKind == 0u) {
            return (along == 1 ? 0.78 : 0.3) * vSparkle;
        } else if (vKind == 1u) {
            return 0.52 * vSparkle;
        } else {
            return 0.26 * vSparkle;
        }
    } else if (ax == 1 && ay == 1) {
        return vKind == 0u ? 0.24 : (vKind == 1u ? 0.1 : 0.0);
    }

    return 0.0;
}

// How much of the span from lo to hi lies in the sprite's pixel i along one axis, all in the sky's pixels.
float overlap(float lo, float hi, int i) {
    return max(0.0, min(hi, float(i) + 0.5) - max(lo, float(i) - 0.5));
}

void main() {
    int reach = int(SIZES[vKind]) / 2;
    // This screen pixel, in the sky's pixels from the middle of the sprite.
    vec2 lo = (gl_FragCoord.xy - 0.5 - vCenter) / uPixel;
    vec2 hi = lo + 1.0 / uPixel;
    ivec2 first = ivec2(floor(lo + 0.5));
    ivec2 last = ivec2(floor(hi + 0.5));
    float k = 0.0;
    for (int y = first.y; y <= last.y; y++) {
        float oy = overlap(lo.y, hi.y, y);
        for (int x = first.x; x <= last.x; x++) {
            k += sprite(x, y, reach) * overlap(lo.x, hi.x, x) * oy;
        }
    }

    // As a share of the screen pixel, a sky pixel being uPixel screen pixels across.
    k *= uPixel * uPixel;
    if (k <= 0.0) {
        discard;
    }

    fragColor = vec4(vColor * k, 1.0);
    fragGlow = vec4(0.0);
}
