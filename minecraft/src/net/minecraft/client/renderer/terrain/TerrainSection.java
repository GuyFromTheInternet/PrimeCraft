package net.minecraft.client.renderer.terrain;

import java.util.ArrayList;
import java.util.List;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.AABB;

/**
 * One section of the terrain renderer's grid: 16 blocks cubed of the world round the camera, where its meshes are on
 * the graphics card, and how up to date they are. The grid moves with the camera, and a section with it, to whatever
 * place it now covers ({@link #moveTo}), which throws away its meshes and makes it dirty.
 *
 * <p>A section is dirty while its meshes are older than the world: every change makes it so and moves its
 * {@link #version} on. A build copies the world and takes the version it saw ({@link #building}); when it comes back its
 * meshes replace whatever was drawn, and if the section was changed again meanwhile it is still dirty and builds again.
 *
 * <p>Only the game thread touches a section.
 */
final class TerrainSection {
    /** How much bigger than the section its box for culling is, as the game always had it. */
    private static final float MARGIN = 6.0F;

    final int index;
    /** Its least corner in the world, in blocks; Integer.MIN_VALUE before it is first placed. */
    int x = Integer.MIN_VALUE;
    int y;
    int z;
    AABB bb;
    // Each layer's vertices on the card: where they start (-1 for none) and how many.
    final long[] start = {-1L, -1L};
    final int[] count = new int[SectionMesh.LAYERS];
    /** Whether each layer drew anything, as the block renderer said: only such layers are drawn. */
    final boolean[] rendered = new boolean[SectionMesh.LAYERS];
    /**
     * The solid layer's groups of quads by the way they face ({@link QuadSlicer}), where each starts in the layer, and
     * the plane nearest each way's group can be seen from; null when it is not sorted into groups (drawn whole).
     */
    int[] slots;
    float[] bounds;
    /** Whether it has meshes for the place it covers (empty ones count), so has been built there once. */
    boolean built;
    boolean dirty;
    /** Whether to build it before the next frame wherever it is, once dirty (a falling block's neighbours). */
    boolean urgent;
    int version;
    /** The version a build in flight saw, or -1 if none is in flight. */
    int building = -1;
    /** The version the meshes drawn were built from, or -1: a build older than that is thrown away when it comes back. */
    int applied = -1;
    /** Whether it is in view this frame (or was when last culled). */
    boolean visible;
    /** Which of its faces can be seen from which through it, as its last build found (see {@link SectionVisibility}). */
    long visibility = SectionVisibility.ALL;
    // The occlusion search's state (TerrainRenderer.cull): the search it was last reached in, whether it was in the
    // frustum then, and the faces lines of sight came in by.
    int searched = -1;
    boolean inFrustum;
    int entries;
    /**
     * Whether it is within the view distance: the grid keeps a margin of sections beyond it (see TerrainRenderer), which
     * keep their meshes but are not drawn, built or waited for.
     */
    boolean inRange;
    boolean skyLit;
    /** Its block entities that have renderers, as its last build found them. */
    List<TileEntity> tileEntities = new ArrayList<>();
    /** For sorting by distance from the camera. */
    float distance;

    TerrainSection(int index) {
        this.index = index;
    }

    /** Whether it covers the place with least corner x, y, z. */
    boolean isAt(int x, int y, int z) {
        return this.x == x && this.y == y && this.z == z;
    }

    /**
     * Moves it to cover another place: its meshes no longer apply (the caller gives them back first), it is not in view
     * until culled again, and it is dirty. Returns false if it was there already.
     */
    boolean moveTo(int x, int y, int z) {
        if (this.isAt(x, y, z)) {
            return false;
        }

        this.x = x;
        this.y = y;
        this.z = z;
        this.bb = AABB.newPermanent(x - MARGIN, y - MARGIN, z - MARGIN, x + 16 + MARGIN, y + 16 + MARGIN, z + 16 + MARGIN);
        this.built = false;
        this.visible = false;
        // A build in flight was for the place it left: it comes back to nothing, and building here can start at once.
        this.building = -1;
        this.applied = -1;
        for (int l = 0; l < SectionMesh.LAYERS; l++) {
            this.rendered[l] = false;
        }

        this.markDirty();
        return true;
    }

    /** The world changed in it: its meshes are out of date. */
    void markDirty() {
        this.dirty = true;
        this.version++;
    }

    /** Whether it has nothing to draw in any layer, once built. */
    boolean isEmpty() {
        return this.built && !this.rendered[0] && !this.rendered[1];
    }

    /** Whether it is waiting to be built or being built. */
    boolean isPending() {
        return this.dirty || this.building >= 0;
    }

    float distanceToSqr(double x, double y, double z) {
        double dx = x - (this.x + 8);
        double dy = y - (this.y + 8);
        double dz = z - (this.z + 8);
        return (float)(dx * dx + dy * dy + dz * dz);
    }
}
