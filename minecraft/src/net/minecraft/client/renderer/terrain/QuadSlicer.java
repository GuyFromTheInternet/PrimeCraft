package net.minecraft.client.renderer.terrain;

import java.nio.ByteBuffer;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.gpu.RenderSystem;
import net.minecraft.client.renderer.gpu.VertexLayout;
import org.lwjgl.system.MemoryUtil;

/**
 * Sorts the quads of a section's solid layer into groups by the way they face, so that a pass can leave out whole
 * groups that cannot show in it, a range of the layer each, instead of having the graphics card throw them away one
 * triangle at a time after working out where their corners go.
 *
 * <p>A quad faces one of the six ways along the axes when its corners lie exactly on a plane across that axis and both
 * its triangles plainly face the same way along it (worked out from their corners, as the graphics card works out which
 * side of a triangle it sees, so the two always agree); any other quad faces no one way, and is always drawn. The groups ({@link #SLOTS} of them):
 * <ul>
 * <li>{@link #NO_SHADOW}: quads lit from all round (plants, torches, fire: their normals are nought), which cast no
 * shadow (shadow.vsh puts them outside the map);
 * <li>for each of the six ways, the faces of solid blocks (whole opaque cubes, closed with their neighbours, with
 * nothing cut out of them), and apart from them those of anything else;
 * <li>{@link #UNALIGNED}: quads that face no one way.
 * </ul>
 *
 * <p>Who leaves out what:
 * <ul>
 * <li>The world's pass, with the graphics card dropping triangles that face away: the six ways' groups that face away
 * from the camera all through the section (the camera behind the plane of the nearest of them).
 * <li>The shadow map's, which draws both sides of everything: what faces along the light's way (edge on, it covers
 * nothing), the solid blocks' faces turned away from the light (a ray from the light always reaches a face turned
 * toward it first, which is nearer the light and wins the depth test), and what casts no shadow. Faces turned away
 * from the light of anything else stay: leaves and the like have holes cut in them, and the light through a hole on
 * one side is stopped by the other side.
 * </ul>
 *
 * <p>The groups lie in an order that keeps each pass's few ranges together:
 * NO_SHADOW, solid +x, other +x, other -x, solid -x, solid -y, other -y, other +y, solid +y, UNALIGNED, solid +z,
 * other +z, other -z, solid -z. The shadow map's are then one or two runs, and the world's two to four. Within a group
 * the quads keep the order they were built in, which is what decides between two in the same place (the grass side's
 * tint over the grass side): a pass draws the same picture with or without the groups left out.
 *
 * <p>Each quad is 4 vertices of {@link VertexLayout}. One slicer is used by one thread at a time.
 */
public final class QuadSlicer {
    // The six ways along the axes, and none.
    public static final int POS_X = 0;
    public static final int NEG_X = 1;
    public static final int POS_Y = 2;
    public static final int NEG_Y = 3;
    public static final int POS_Z = 4;
    public static final int NEG_Z = 5;
    public static final int NO_FACING = 6;

    // The groups, in the order they lie in.
    public static final int NO_SHADOW = 0;
    public static final int SOLID_POS_X = 1;
    public static final int OTHER_POS_X = 2;
    public static final int OTHER_NEG_X = 3;
    public static final int SOLID_NEG_X = 4;
    public static final int SOLID_NEG_Y = 5;
    public static final int OTHER_NEG_Y = 6;
    public static final int OTHER_POS_Y = 7;
    public static final int SOLID_POS_Y = 8;
    public static final int UNALIGNED = 9;
    public static final int SOLID_POS_Z = 10;
    public static final int OTHER_POS_Z = 11;
    public static final int OTHER_NEG_Z = 12;
    public static final int SOLID_NEG_Z = 13;
    public static final int SLOTS = 14;
    /** Every group. */
    public static final int ALL = (1 << SLOTS) - 1;

    /** The group of a solid block's faces, and of anything else's, for each of the six ways. */
    public static final int[] SOLID_SLOT = {SOLID_POS_X, SOLID_NEG_X, SOLID_POS_Y, SOLID_NEG_Y, SOLID_POS_Z, SOLID_NEG_Z};
    public static final int[] OTHER_SLOT = {OTHER_POS_X, OTHER_NEG_X, OTHER_POS_Y, OTHER_NEG_Y, OTHER_POS_Z, OTHER_NEG_Z};
    /** Each way's unit normal. */
    public static final int[][] NORMAL = {{1, 0, 0}, {-1, 0, 0}, {0, 1, 0}, {0, -1, 0}, {0, 0, 1}, {0, 0, -1}};

    private static final int QUAD_BYTES = 4 * VertexLayout.STRIDE;

    private ByteBuffer scratch;
    private int[] slotOf = new int[1024];
    private final float[] corners = new float[12];

    /**
     * Sorts the solid layer of a mesh into groups in place, if it has one, setting the mesh's {@link SectionMesh#slots}
     * and {@link SectionMesh#bounds}; which of its quads are solid blocks' faces the mesh's {@link SectionMesh#solid}
     * says.
     */
    public void slice(SectionMesh mesh) {
        Tesselator.Built layer = mesh.layers[0];
        if (layer == null || layer.vertexCount == 0 || layer.mode != RenderSystem.QUADS || layer.vertexCount % 4 != 0) {
            return;
        }

        int quads = layer.vertexCount / 4;
        int[] slots = new int[SLOTS + 1];
        float[] bounds = emptyBounds();
        if (this.slotOf.length < quads) {
            this.slotOf = new int[Math.max(quads, this.slotOf.length * 2)];
        }

        long base = MemoryUtil.memAddress0(layer.data);
        boolean[] solid = mesh.solid;
        // Each quad's group, counted; the counts become where each group starts.
        int[] count = new int[SLOTS];
        for (int q = 0; q < quads; q++) {
            long at = base + (long)q * QUAD_BYTES;
            int slot = this.slotOf(at, solid != null && q < solid.length && solid[q]);
            this.slotOf[q] = slot;
            count[slot]++;
            int facing = facingOfSlot(slot);
            if (facing != NO_FACING) {
                bound(bounds, facing, at);
            }
        }

        for (int s = 0; s < SLOTS; s++) {
            slots[s + 1] = slots[s] + count[s];
        }

        long bytes = (long)quads * QUAD_BYTES;
        if (this.scratch == null || this.scratch.capacity() < bytes) {
            if (this.scratch != null) {
                MemoryUtil.memFree(this.scratch);
            }

            this.scratch = MemoryUtil.memAlloc((int)Math.max(bytes, this.scratch == null ? 65536L : this.scratch.capacity() * 2L));
        }

        // Each quad to the next place of its group: in the order built within each.
        long out = MemoryUtil.memAddress0(this.scratch);
        int[] next = new int[SLOTS];
        System.arraycopy(slots, 0, next, 0, SLOTS);
        for (int q = 0; q < quads; q++) {
            int to = next[this.slotOf[q]]++;
            MemoryUtil.memCopy(base + (long)q * QUAD_BYTES, out + (long)to * QUAD_BYTES, QUAD_BYTES);
        }

        MemoryUtil.memCopy(out, base, bytes);
        mesh.slots = slots;
        mesh.bounds = bounds;
    }

    /** Bounds for no quads at all: no way's group can be seen. */
    static float[] emptyBounds() {
        float[] bounds = new float[6];
        for (int f = 0; f < 6; f++) {
            // The least plane of +x, the greatest of -x, and so on.
            bounds[f] = (f & 1) == 0 ? Float.POSITIVE_INFINITY : Float.NEGATIVE_INFINITY;
        }

        return bounds;
    }

    /** Takes a quad facing one of the six ways into that way's bound: its plane's place along the way's axis. */
    private static void bound(float[] bounds, int facing, long at) {
        float plane = MemoryUtil.memGetFloat(at + (facing >> 1) * 4L);
        if ((facing & 1) == 0) {
            bounds[facing] = Math.min(bounds[facing], plane);
        } else {
            bounds[facing] = Math.max(bounds[facing], plane);
        }
    }

    /** The way a group's quads face, or NO_FACING. */
    static int facingOfSlot(int slot) {
        for (int f = 0; f < 6; f++) {
            if (SOLID_SLOT[f] == slot || OTHER_SLOT[f] == slot) {
                return f;
            }
        }

        return NO_FACING;
    }

    /** The group of the quad whose first vertex is at that address, solid if a solid block built it. */
    int slotOf(long at, boolean solid) {
        if (castsNoShadow(at)) {
            return NO_SHADOW;
        }

        int facing = this.facing(at);
        if (facing == NO_FACING) {
            return UNALIGNED;
        }

        return solid ? SOLID_SLOT[facing] : OTHER_SLOT[facing];
    }

    /** Whether all four corners of a quad have the nought normal that shadow.vsh keeps out of the shadow map. */
    static boolean castsNoShadow(long at) {
        for (int v = 0; v < 4; v++) {
            long n = at + (long)v * VertexLayout.STRIDE + 24L;
            // As the graphics card reads a signed normalised byte, and as shadow.vsh tests it.
            float x = Math.max(MemoryUtil.memGetByte(n) / 127.0F, -1.0F);
            float y = Math.max(MemoryUtil.memGetByte(n + 1L) / 127.0F, -1.0F);
            float z = Math.max(MemoryUtil.memGetByte(n + 2L) / 127.0F, -1.0F);
            if (!(x * x + y * y + z * z < 0.25F)) {
                return false;
            }
        }

        return true;
    }

    /**
     * The way a quad faces: one of the six when all four of its corners lie exactly on one plane across an axis (the
     * same float along it) and both its triangles (corners 0 1 2 and 2 3 0, as {@code QuadIndexBuffer} draws them)
     * plainly face the same way along it, or one of them has two corners in the same place and so no area at all;
     * NO_FACING for anything else, which is then always drawn.
     */
    int facing(long at) {
        float[] c = this.corners;
        for (int v = 0; v < 4; v++) {
            long p = at + (long)v * VertexLayout.STRIDE;
            c[v * 3] = MemoryUtil.memGetFloat(p);
            c[v * 3 + 1] = MemoryUtil.memGetFloat(p + 4L);
            c[v * 3 + 2] = MemoryUtil.memGetFloat(p + 8L);
        }

        return facing(c);
    }

    /** The same, from the corners' places: x, y, z of corner 0, then of 1, 2 and 3. */
    static int facing(float[] c) {
        for (int axis = 0; axis < 3; axis++) {
            if (c[axis] != c[3 + axis] || c[axis] != c[6 + axis] || c[axis] != c[9 + axis]) {
                continue;
            }

            // Across the axis, in the order that makes the normal along it come out positive for counter-clockwise
            // corners: y z across x, z x across y, x y across z.
            int u = (axis + 1) % 3;
            int w = (axis + 2) % 3;
            int first = side(c, 0, 1, 2, u, w);
            int second = side(c, 2, 3, 0, u, w);
            if (first == UNCLEAR || second == UNCLEAR || first == 0 && second == 0) {
                return NO_FACING;
            }

            int sign = first != 0 ? first : second;
            if (second != 0 && second != sign) {
                return NO_FACING;
            }

            return axis * 2 + (sign > 0 ? 0 : 1);
        }

        return NO_FACING;
    }

    private static final int UNCLEAR = 2;

    /**
     * Which way a triangle faces across the plane of u and w: 1 or -1; 0 when two of its corners are in the same
     * place, so that it has no area and draws nothing; UNCLEAR when it is so thin that rounding could turn it either
     * way. Worked out in doubles, in which the floats' differences and their products are exact for anything a block is
     * made of.
     */
    private static int side(float[] c, int a, int b, int d, int u, int w) {
        if (same(c, a, b) || same(c, b, d) || same(c, d, a)) {
            return 0;
        }

        double au = (double)c[b * 3 + u] - c[a * 3 + u];
        double aw = (double)c[b * 3 + w] - c[a * 3 + w];
        double bu = (double)c[d * 3 + u] - c[a * 3 + u];
        double bw = (double)c[d * 3 + w] - c[a * 3 + w];
        double area = au * bw - aw * bu;
        if (Math.abs(area) < 1.0E-6) {
            return UNCLEAR;
        }

        return area > 0.0 ? 1 : -1;
    }

    private static boolean same(float[] c, int a, int b) {
        return c[a * 3] == c[b * 3] && c[a * 3 + 1] == c[b * 3 + 1] && c[a * 3 + 2] == c[b * 3 + 2];
    }

    /** Gives back the slicer's memory. */
    public void free() {
        if (this.scratch != null) {
            MemoryUtil.memFree(this.scratch);
            this.scratch = null;
        }
    }
}
