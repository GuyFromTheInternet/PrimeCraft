package net.minecraft.world.level;

import net.minecraft.world.level.tile.Tile;

/**
 * The light a surface is drawn with, as one int that the renderer hands to the shaders as two shorts (see
 * {@code VertexLayout}):
 * <ul>
 * <li>bits 4-7: block light, 0-15, with bits 0-3 a fraction below it;
 * <li>bits 8-11: how strongly the surface shines by itself, 0-15 (see {@link #glowing});
 * <li>bits 12-15: at a corner of a block's face, which way from it the place in front of the face lies (see
 * {@link #placed});
 * <li>bits 20-23: sky light, 0-15, with bits 16-19 a fraction below it;
 * <li>bits 24-30: ambient occlusion, 0-4 in sixteenths, 0-64 (see {@link #occluded}).
 * </ul>
 * Averages of four lights keep two bits of fraction, so smooth lighting blends between levels; {@link #average} blends
 * any number of lights, ambient occlusion and all (a falling block between the places it would be lit as).
 */
public final class LightColor {
    /** Full sky light and full block light: as bright as the world's light gets. */
    public static final int FULL_BRIGHT = pack(15, 15);

    private LightColor() {
    }

    public static int pack(int sky, int block) {
        return sky << 20 | block << 4;
    }

    /**
     * A light that also makes what is drawn in it shine by itself, at a glow of 0 to 15: it is drawn fully lit, whatever
     * the light, and blooms. Only faces drawn in it glow; the light around them is unchanged.
     */
    public static int glowing(int light, int glow) {
        return light & 0xFFFF00FF | glow << 8;
    }

    /**
     * A light at a corner of a face of a block in the world, which also tells the shaders which way from the corner the
     * place in front of the face lies, so that they can find the places round the corner again and shade it for the
     * falling blocks in them (core.vsh). The place: 1 for a corner lit smoothly, and then 8 if TileRenderer's U is the
     * second of the face's two axes; 8 for a corner lit flat; and 2 and 4 if the place lies up the first and the second
     * of the face's axes from the corner rather than down them. A face's two axes are two of x, y and z in that order,
     * less the one it looks along. 0: none.
     */
    public static int placed(int light, int place) {
        return light & ~0xF000 | place << 12;
    }

    /**
     * A light with less sky light and block light, each by sixteenths of a level, and none less than none: as a place
     * that blocks keep light from has.
     */
    public static int less(int light, int skySixteenths, int blockSixteenths) {
        int sky = Math.max((light >> 16 & 0xFF) - Math.max(skySixteenths, 0), 0);
        int block = Math.max((light & 0xFF) - Math.max(blockSixteenths, 0), 0);
        return light & ~0xFF00FF | sky << 16 | block;
    }

    /**
     * A light at a corner of a face with smooth lighting, hidden from the light all round by blocks filling some of the
     * four places around the corner (the space in front of the face, the two beside it and the one between them), 0 to
     * 4 of them: the shaders darken it accordingly.
     */
    public static int occluded(int light, int hidden) {
        return light & 0xFFFFFF | hidden << 28;
    }

    /**
     * Adds a light, weighed w, to the sums at sums[at] to sums[at + 3]: its sky light and block light (in sixteenths of
     * a level), its glow and its ambient occlusion (in sixteenths), for {@link #average}.
     */
    public static void addTo(float[] sums, int at, int light, float w) {
        sums[at] += w * (light >> 16 & 0xFF);
        sums[at + 1] += w * (light & 0xFF);
        sums[at + 2] += w * (light >> 8 & 15);
        sums[at + 3] += w * (light >>> 24 & 0x7F);
    }

    /** The light whose every part is the sum {@link #addTo} made of it, divided by the total weight. */
    public static int average(float[] sums, int at, float total) {
        int sky = Math.round(sums[at] / total);
        int block = Math.round(sums[at + 1] / total);
        int glow = Math.round(sums[at + 2] / total);
        int hidden = Math.round(sums[at + 3] / total);
        return hidden << 24 | sky << 16 | glow << 8 | block;
    }

    /** The sky light level, rounded down. */
    public static int sky(int light) {
        return light >> 20 & 15;
    }

    /** The block light level, rounded down. */
    public static int block(int light) {
        return light >> 4 & 15;
    }

    /** The brighter of two lights, sky and block light each on their own. */
    public static int max(int a, int b) {
        int sky = Math.max(a & 0xFF0000, b & 0xFF0000);
        int block = Math.max(a & 0xFF, b & 0xFF);
        return sky | block;
    }

    /**
     * The light at a corner of a face: the average of the open space in front of the face and the three blocks around
     * the corner. A block with no light at all (a solid one) counts as the open space, so solid blocks shade a corner
     * through ambient occlusion only, not by pulling its light down.
     */
    public static int blend(int a, int b, int c, int center) {
        if (a == 0) {
            a = center;
        }

        if (b == 0) {
            b = center;
        }

        if (c == 0) {
            c = center;
        }

        return a + b + c + center >> 2 & 0xFF00FF;
    }

    /** Whether light does not enter this block, so it is lit by the brightest block beside or above it. */
    public static boolean takesNeighbourLight(int tileId) {
        return tileId == Tile.stoneSlabHalf.id
            || tileId == Tile.farmland.id
            || tileId == Tile.stairs_wood.id
            || tileId == Tile.stairs_stone.id;
    }
}
