package net.minecraft.client.renderer.terrain;

import net.minecraft.client.renderer.Tesselator;

/**
 * What building one section gave: for each of its two layers (the solid blocks, then those drawn over them: water and
 * ice) the vertices built, if any, and whether anything was drawn; and what the build noticed of the world. It owns the
 * vertices' native memory until {@link #free()}.
 */
public final class SectionMesh {
    public static final int LAYERS = 2;

    /** The section's least corner, in blocks. */
    public final int x;
    public final int y;
    public final int z;
    /** The tile generation the section was built with (see {@link TileCopies}): stale once that has moved on. */
    public final int generation;
    public final Tesselator.Built[] layers = new Tesselator.Built[LAYERS];
    /** Whether a layer drew anything, as the block renderer said: a layer that drew nothing is not drawn. */
    public final boolean[] rendered = new boolean[LAYERS];
    /**
     * For the solid layer, which of its quads (in the order built) are faces of solid blocks: whole opaque cubes, closed
     * with their neighbours, with nothing cut out of them (see {@link QuadSlicer}).
     */
    public boolean[] solid;
    /**
     * For the solid layer once {@link QuadSlicer} has sorted it into groups: where each group starts, in quads, the last
     * entry where the last ends; null if it was not sorted (it is then drawn whole).
     */
    public int[] slots;
    /** For the solid layer once sorted: the plane nearest each way's group can be seen from (see QuadSlicer.bounds). */
    public float[] bounds;
    /** Which of the section's faces can be seen from which through it (see {@link SectionVisibility}). */
    public long visibility = SectionVisibility.ALL;
    /** Whether the build read any sky light. */
    public boolean touchedSky;
    /** How many times the build asked for something beyond the copy of the world it was given: should be none. */
    public int misses;
    /** How long building took, in nanoseconds. */
    public long buildNanos;

    public SectionMesh(int x, int y, int z, int generation) {
        this.x = x;
        this.y = y;
        this.z = z;
        this.generation = generation;
    }

    /** Whether no layer has anything to draw. */
    public boolean isEmpty() {
        for (int l = 0; l < LAYERS; l++) {
            if (this.rendered[l]) {
                return false;
            }
        }

        return true;
    }

    /** Gives back the vertices' memory; safe to call more than once. */
    public void free() {
        for (int l = 0; l < LAYERS; l++) {
            if (this.layers[l] != null) {
                this.layers[l].free();
                this.layers[l] = null;
            }
        }
    }
}
