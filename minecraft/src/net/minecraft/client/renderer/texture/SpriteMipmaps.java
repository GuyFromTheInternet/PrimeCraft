package net.minecraft.client.renderer.texture;

import java.util.Arrays;

/**
 * The smaller copies of a sprite (mipmaps) the block atlas is read from at a distance with Anisotropic Filtering on, made
 * as Minecraft 26.1 makes them (its MipmapGenerator):
 * <ul>
 * <li>Each texel is the mean of the four under it, taken in linear light rather than in the sRGB numbers, so a copy is
 * as bright as the texture it stands for.
 * <li>A sprite with holes in it (leaves, flowers, a torch) is cut out by the alpha test, at half (see
 * {@link #CUTOUT}): the colour of its holes is that of the nearest texel that is not one (solidified), so the colours
 * round them do not run dark or white as they are averaged in; and the alpha of each copy is scaled until as much of
 * it passes the test as of the sprite itself, so a leafy tree does not thin out and vanish, nor fill in, with
 * distance. Flowers and mushrooms keep as much as passes a lower test, so they stay as slender as they are (26.1's
 * strict_cutout); the cactus a little more, so its spines do not wear away (its alpha_cutoff_bias).
 * <li>Leaves fill their holes with a darkened shade of their darkest colour instead, and their holes darken the copies
 * as they are averaged in, so a distant canopy reads as dense and shaded, as 26.1 does (its dark_cutout).
 * <li>Glass and redstone dust are averaged, holes and all, as 26.1 averages them, so they fade with distance rather
 * than break up into specks.
 * </ul>
 * Each copy is padded round by its sprite's edge texels repeated outward, so that reading near an edge, smoothly and
 * along a slant, takes in nothing of the sprites beside it in the atlas.
 */
public final class SpriteMipmaps {
    /**
     * The alpha test the world's cut-out blocks are drawn with when they are read smoothly, as 26.1 draws them: a texel
     * shows if its alpha is at least a half, so that its edge lies where it does read texel for texel.
     */
    public static final float CUTOUT = 0.5F;
    /** The lower test the coverage of flowers and mushrooms is kept for (26.1's strict_cutout). */
    private static final float STRICT_CUTOUT = 0.3F;

    /** How a sprite's copies are made: see the class comment. */
    enum Strategy {
        MEAN,
        CUTOUT,
        STRICT_CUTOUT,
        DARK_CUTOUT
    }

    /** sRGB 0-255 to linear 0-1023, and back, as 26.1's ARGB keeps them. */
    private static final short[] SRGB_TO_LINEAR = new short[256];
    private static final byte[] LINEAR_TO_SRGB = new byte[1024];

    static {
        for (int i = 0; i < 256; i++) {
            double c = i / 255.0;
            double linear = c >= 0.04045 ? Math.pow((c + 0.055) / 1.055, 2.4) : c / 12.92;
            SRGB_TO_LINEAR[i] = (short)Math.round(linear * 1023.0);
        }

        for (int i = 0; i < 1024; i++) {
            double c = i / 1023.0;
            double srgb = c >= 0.0031308 ? 1.055 * Math.pow(c, 1.0 / 2.4) - 0.055 : 12.92 * c;
            LINEAR_TO_SRGB[i] = (byte)Math.round(srgb * 255.0);
        }
    }

    private SpriteMipmaps() {
    }

    /** How the copies of the sprite called name, with these ARGB pixels, are made. */
    static Strategy strategyFor(String name, int[] pixels) {
        if (name.equals("glass") || name.startsWith("redstone_dust")) {
            return Strategy.MEAN;
        }

        boolean holes = false;
        for (int pixel : pixels) {
            if (pixel >>> 24 == 0) {
                holes = true;
                break;
            }
        }

        if (!holes) {
            return Strategy.MEAN;
        }

        if (name.startsWith("leaves")) {
            return Strategy.DARK_CUTOUT;
        }

        return name.startsWith("flower_") || name.startsWith("mushroom_") ? Strategy.STRICT_CUTOUT : Strategy.CUTOUT;
    }

    /** How much alpha the copies of the sprite called name get over what keeps their coverage (26.1's alpha_cutoff_bias). */
    static float cutoffBias(String name) {
        return name.equals("cactus_side") || name.equals("cactus_top") ? 0.1F : 0.0F;
    }

    /**
     * The sprite (w by h ARGB pixels) and its copies, each half the size of the one before, levels of them: the first is
     * the sprite itself, its holes solidified for a cut-out one. bias: see {@link #cutoffBias}. The sprite's own array is
     * left as it is.
     */
    static int[][] generate(int[] pixels, int w, int h, int levels, Strategy strategy, float bias) {
        int[][] result = new int[levels + 1][];
        int[] base = pixels.clone();
        if (strategy == Strategy.CUTOUT || strategy == Strategy.STRICT_CUTOUT) {
            solidify(base, w, h);
        } else if (strategy == Strategy.DARK_CUTOUT) {
            fillHolesDark(base);
        }

        result[0] = base;
        boolean cutout = strategy != Strategy.MEAN;
        float ref = strategy == Strategy.STRICT_CUTOUT ? STRICT_CUTOUT : CUTOUT;
        float coverage = cutout ? coverage(base, w, h, ref, 1.0F) : 0.0F;
        for (int level = 1; level <= levels; level++) {
            int pw = w >> level - 1;
            int lw = Math.max(w >> level, 1);
            int lh = Math.max(h >> level, 1);
            int[] last = result[level - 1];
            int[] data = new int[lw * lh];
            for (int y = 0; y < lh; y++) {
                for (int x = 0; x < lw; x++) {
                    int x0 = Math.min(x * 2, pw - 1);
                    int x1 = Math.min(x * 2 + 1, pw - 1);
                    int y0 = Math.min(y * 2, (h >> level - 1) - 1);
                    int y1 = Math.min(y * 2 + 1, (h >> level - 1) - 1);
                    int c1 = last[x0 + y0 * pw];
                    int c2 = last[x1 + y0 * pw];
                    int c3 = last[x0 + y1 * pw];
                    int c4 = last[x1 + y1 * pw];
                    data[x + y * lw] = strategy == Strategy.DARK_CUTOUT ? darkenedMean(c1, c2, c3, c4) : meanLinear(c1, c2, c3, c4);
                }
            }

            if (cutout) {
                scaleAlphaToCoverage(data, lw, lh, coverage, ref, bias);
            }

            result[level] = data;
        }

        return result;
    }

    /** An emission map (w by h, 0 to 255 a texel) and its copies, each the plain mean of the four under it. */
    static byte[][] generateEmission(byte[] emission, int w, int h, int levels) {
        byte[][] result = new byte[levels + 1][];
        result[0] = emission;
        for (int level = 1; level <= levels; level++) {
            int pw = w >> level - 1;
            int ph = h >> level - 1;
            int lw = Math.max(w >> level, 1);
            int lh = Math.max(h >> level, 1);
            byte[] last = result[level - 1];
            byte[] data = new byte[lw * lh];
            for (int y = 0; y < lh; y++) {
                for (int x = 0; x < lw; x++) {
                    int x0 = Math.min(x * 2, pw - 1);
                    int x1 = Math.min(x * 2 + 1, pw - 1);
                    int y0 = Math.min(y * 2, ph - 1);
                    int y1 = Math.min(y * 2 + 1, ph - 1);
                    int sum = (last[x0 + y0 * pw] & 0xFF) + (last[x1 + y0 * pw] & 0xFF) + (last[x0 + y1 * pw] & 0xFF) + (last[x1 + y1 * pw] & 0xFF);
                    data[x + y * lw] = (byte)(sum + 2 >> 2);
                }
            }

            result[level] = data;
        }

        return result;
    }

    /** The pixels (w by h) with pad texels round them, each the nearest edge texel: what reading clamped to the edge gives. */
    static int[] pad(int[] pixels, int w, int h, int pad) {
        int pw = w + pad * 2;
        int ph = h + pad * 2;
        int[] out = new int[pw * ph];
        for (int y = 0; y < ph; y++) {
            int sy = Math.min(Math.max(y - pad, 0), h - 1) * w;
            for (int x = 0; x < pw; x++) {
                out[x + y * pw] = pixels[sy + Math.min(Math.max(x - pad, 0), w - 1)];
            }
        }

        return out;
    }

    /** As {@link #pad(int[], int, int, int)}, for an emission map. */
    static byte[] pad(byte[] values, int w, int h, int pad) {
        int pw = w + pad * 2;
        int ph = h + pad * 2;
        byte[] out = new byte[pw * ph];
        for (int y = 0; y < ph; y++) {
            int sy = Math.min(Math.max(y - pad, 0), h - 1) * w;
            for (int x = 0; x < pw; x++) {
                out[x + y * pw] = values[sy + Math.min(Math.max(x - pad, 0), w - 1)];
            }
        }

        return out;
    }

    private static int meanLinear(int c1, int c2, int c3, int c4) {
        int a = ((c1 >>> 24) + (c2 >>> 24) + (c3 >>> 24) + (c4 >>> 24)) / 4;
        int r = channelMean(c1 >> 16 & 0xFF, c2 >> 16 & 0xFF, c3 >> 16 & 0xFF, c4 >> 16 & 0xFF);
        int g = channelMean(c1 >> 8 & 0xFF, c2 >> 8 & 0xFF, c3 >> 8 & 0xFF, c4 >> 8 & 0xFF);
        int b = channelMean(c1 & 0xFF, c2 & 0xFF, c3 & 0xFF, c4 & 0xFF);
        return a << 24 | r << 16 | g << 8 | b;
    }

    private static int channelMean(int c1, int c2, int c3, int c4) {
        int linear = (SRGB_TO_LINEAR[c1] + SRGB_TO_LINEAR[c2] + SRGB_TO_LINEAR[c3] + SRGB_TO_LINEAR[c4]) / 4;
        return LINEAR_TO_SRGB[linear] & 0xFF;
    }

    /** The mean of the texels that are not holes, in linear light, over all four: holes count as black and clear. */
    private static int darkenedMean(int c1, int c2, int c3, int c4) {
        float a = 0.0F;
        float r = 0.0F;
        float g = 0.0F;
        float b = 0.0F;
        for (int c : new int[]{c1, c2, c3, c4}) {
            if (c >>> 24 != 0) {
                a += SRGB_TO_LINEAR[c >>> 24] / 1023.0F;
                r += SRGB_TO_LINEAR[c >> 16 & 0xFF] / 1023.0F;
                g += SRGB_TO_LINEAR[c >> 8 & 0xFF] / 1023.0F;
                b += SRGB_TO_LINEAR[c & 0xFF] / 1023.0F;
            }
        }

        return toSrgb(a / 4.0F) << 24 | toSrgb(r / 4.0F) << 16 | toSrgb(g / 4.0F) << 8 | toSrgb(b / 4.0F);
    }

    private static int toSrgb(float linear) {
        return LINEAR_TO_SRGB[Math.min(Math.max((int)(linear * 1023.0F), 0), 1023)] & 0xFF;
    }

    /** Gives every hole the colour of the nearest texel that is not one, keeping it a hole (26.1's TextureUtil.solidify). */
    private static void solidify(int[] pixels, int w, int h) {
        int[] nearest = new int[w * h];
        int[] distance = new int[w * h];
        Arrays.fill(distance, Integer.MAX_VALUE);
        int[] queue = new int[w * h];
        int head = 0;
        int tail = 0;
        for (int i = 0; i < pixels.length; i++) {
            if (pixels[i] >>> 24 != 0) {
                distance[i] = 0;
                nearest[i] = pixels[i];
                queue[tail++] = i;
            }
        }

        if (tail == 0) {
            return;
        }

        while (head < tail) {
            int i = queue[head++];
            int x = i % w;
            int y = i / w;
            for (int side = 0; side < 4; side++) {
                int nx = x + (side == 0 ? 1 : side == 1 ? -1 : 0);
                int ny = y + (side == 2 ? 1 : side == 3 ? -1 : 0);
                if (nx < 0 || ny < 0 || nx >= w || ny >= h) {
                    continue;
                }

                int n = nx + ny * w;
                if (distance[n] > distance[i] + 1) {
                    distance[n] = distance[i] + 1;
                    nearest[n] = nearest[i];
                    queue[tail++] = n;
                }
            }
        }

        for (int i = 0; i < pixels.length; i++) {
            if (pixels[i] >>> 24 == 0) {
                pixels[i] = nearest[i] & 0xFFFFFF;
            }
        }
    }

    /** Gives every hole three quarters of the darkest colour that is not one, keeping it a hole (26.1's dark_cutout). */
    private static void fillHolesDark(int[] pixels) {
        int darkest = -1;
        int least = Integer.MAX_VALUE;
        for (int pixel : pixels) {
            if (pixel >>> 24 != 0) {
                int brightness = (pixel >> 16 & 0xFF) + (pixel >> 8 & 0xFF) + (pixel & 0xFF);
                if (brightness < least) {
                    least = brightness;
                    darkest = pixel;
                }
            }
        }

        int dark = 3 * (darkest >> 16 & 0xFF) / 4 << 16 | 3 * (darkest >> 8 & 0xFF) / 4 << 8 | 3 * (darkest & 0xFF) / 4;
        for (int i = 0; i < pixels.length; i++) {
            if (pixels[i] >>> 24 == 0) {
                pixels[i] = dark;
            }
        }
    }

    /**
     * How much of the image (w by h) passes an alpha test at ref when read smoothly, its alpha scaled by alphaScale:
     * each square between four texel centres taken at 16 points.
     */
    private static float coverage(int[] pixels, int w, int h, float ref, float alphaScale) {
        if (w < 2 || h < 2) {
            return Float.NaN;
        }

        float coverage = 0.0F;
        for (int y = 0; y < h - 1; y++) {
            for (int x = 0; x < w - 1; x++) {
                float a00 = Math.min((pixels[x + y * w] >>> 24) / 255.0F * alphaScale, 1.0F);
                float a10 = Math.min((pixels[x + 1 + y * w] >>> 24) / 255.0F * alphaScale, 1.0F);
                float a01 = Math.min((pixels[x + (y + 1) * w] >>> 24) / 255.0F * alphaScale, 1.0F);
                float a11 = Math.min((pixels[x + 1 + (y + 1) * w] >>> 24) / 255.0F * alphaScale, 1.0F);
                int covered = 0;
                for (int sy = 0; sy < 4; sy++) {
                    float fy = (sy + 0.5F) / 4.0F;
                    for (int sx = 0; sx < 4; sx++) {
                        float fx = (sx + 0.5F) / 4.0F;
                        float alpha = a00 * (1.0F - fx) * (1.0F - fy) + a10 * fx * (1.0F - fy) + a01 * (1.0F - fx) * fy + a11 * fx * fy;
                        if (alpha > ref) {
                            covered++;
                        }
                    }
                }

                coverage += covered / 16.0F;
            }
        }

        return coverage / ((w - 1) * (h - 1));
    }

    /**
     * Scales the image's alpha until as much of it passes an alpha test at ref as wanted, then adds bias and a little
     * more (26.1's scaleAlphaToCoverage).
     */
    private static void scaleAlphaToCoverage(int[] pixels, int w, int h, float wanted, float ref, float bias) {
        float best = 1.0F;
        if (!Float.isNaN(wanted) && w >= 2 && h >= 2) {
            float min = 0.0F;
            float max = 4.0F;
            float scale = 1.0F;
            float bestError = Float.MAX_VALUE;
            for (int i = 0; i < 5; i++) {
                float current = coverage(pixels, w, h, ref, scale);
                float error = Math.abs(current - wanted);
                if (error < bestError) {
                    bestError = error;
                    best = scale;
                }

                if (current < wanted) {
                    min = scale;
                } else if (current > wanted) {
                    max = scale;
                } else {
                    break;
                }

                scale = (min + max) * 0.5F;
            }
        }

        for (int i = 0; i < pixels.length; i++) {
            float alpha = (pixels[i] >>> 24) / 255.0F * best + bias + 0.025F;
            int a = Math.min(Math.max(Math.round(alpha * 255.0F), 0), 255);
            pixels[i] = a << 24 | pixels[i] & 0xFFFFFF;
        }
    }
}
