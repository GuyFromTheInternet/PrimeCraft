package net.minecraft.client.renderer.terrain;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.client.renderer.TileRenderer;
import net.minecraft.world.level.tile.Tile;

/**
 * Builds a section's meshes from a copy of the world round it ({@link SectionSnapshot}), on whatever thread it is
 * given: everything it draws with is its own (a tesselator, a block renderer, copies of the blocks), so several build at
 * once, beside the game thread.
 *
 * <p>It builds exactly what the game always built for a section (Chunk.rebuild): each layer from the blocks that draw
 * in it, bottom to top, row by row, positions relative to the section's corner. A layer counts as drawn when the block
 * renderer says it drew something; the second layer is only built when some block draws in it.
 *
 * <p>One mesher is used by one thread at a time; {@link #free()} gives back its memory.
 */
public final class SectionMesher {
    private final Tesselator tesselator = new Tesselator();
    private final TileRenderer renderer = new TileRenderer(null, this.tesselator);
    private Tile[] tiles;
    private int generation = -1;
    /** Which of the solid layer's quads, built so far, a solid block built. */
    private boolean[] solid = new boolean[4096];
    private final SectionVisibility visibility = new SectionVisibility();
    /** When set, told of every block handed to the block renderer: for tests that look for where two builds part. */
    public Trace trace;

    /** What a {@link #trace} is told: a block, its layer, and the vertices built before and after it. */
    public interface Trace {
        void block(int x, int y, int z, int id, int layer, int before, int after);
    }

    /**
     * Builds the section whose least corner is at x, y, z (blocks) from a snapshot of it taken with blocks of the given
     * {@link TileCopies#generation()}. Returns what it built; the caller owns it.
     */
    public SectionMesh build(SectionSnapshot snapshot, int x, int y, int z, int generation) {
        long start = System.nanoTime();
        if (this.tiles == null || generation != this.generation) {
            this.tiles = TileCopies.copyAll();
            this.generation = generation;
        }

        SectionMesh mesh = new SectionMesh(x, y, z, generation);
        Tesselator t = this.tesselator;
        this.renderer.setLevel(snapshot);
        int x1 = x + 16;
        int y1 = y + 16;
        int z1 = z + 16;
        try {
            for (int l = 0; l < SectionMesh.LAYERS; l++) {
                boolean nextLayer = false;
                boolean rendered = false;
                boolean started = false;
                for (int yy = y; yy < y1; yy++) {
                    for (int zz = z; zz < z1; zz++) {
                        for (int xx = x; xx < x1; xx++) {
                            int id = snapshot.getTile(xx, yy, zz);
                            if (id <= 0) {
                                continue;
                            }

                            if (!started) {
                                started = true;
                                t.begin();
                                t.offset(-x, -y, -z);
                            }

                            Tile tile = this.tiles[id];
                            if (tile == null) {
                                continue;
                            }

                            int layer = tile.getRenderLayer();
                            if (layer != l) {
                                nextLayer = true;
                            } else if (tile.getRenderShape() != -1) {
                                // A block with no shape of its own (a sign, a moving piston) is drawn by its block
                                // entity's renderer and builds nothing here.
                                int before = t.vertexCount();
                                rendered |= this.renderer.tesselateInWorld(tile, xx, yy, zz);
                                int after = t.vertexCount();
                                if (l == 0 && after > before) {
                                    this.markSolid(before / 4, after / 4, isSolidCube(tile));
                                }

                                if (this.trace != null) {
                                    this.trace.block(xx, yy, zz, id, l, before, after);
                                }
                            }
                        }
                    }
                }

                if (started) {
                    mesh.layers[l] = t.endBuilt();
                    t.offset(0.0, 0.0, 0.0);
                    if (l == 0 && mesh.layers[0] != null) {
                        mesh.solid = java.util.Arrays.copyOf(this.solid, mesh.layers[0].vertexCount / 4);
                    }
                } else {
                    rendered = false;
                }

                mesh.rendered[l] = rendered;
                if (!nextLayer) {
                    break;
                }
            }
        } catch (RuntimeException e) {
            t.abandon();
            mesh.free();
            throw e;
        } finally {
            this.renderer.setLevel(null);
        }

        mesh.visibility = this.visibility.compute(snapshot, this.tiles, x, y, z);
        mesh.touchedSky = snapshot.touchedSky();
        mesh.misses = snapshot.misses();
        mesh.buildNanos = System.nanoTime() - start;
        return mesh;
    }

    /**
     * Whether a block is a whole opaque cube, closed with its neighbours and with nothing cut out of it: one whose faces
     * hide the faces of the blocks beside them (b1.7.3's "solid render") drawn as a plain cube.
     */
    static boolean isSolidCube(Tile tile) {
        return tile.getRenderShape() == 0 && tile.isSolidRender();
    }

    private void markSolid(int from, int to, boolean solid) {
        if (to > this.solid.length) {
            this.solid = java.util.Arrays.copyOf(this.solid, Math.max(to, this.solid.length * 2));
        }

        java.util.Arrays.fill(this.solid, from, to, solid);
    }

    /** Gives back the mesher's memory; it cannot be used afterwards. */
    public void free() {
        this.tesselator.free();
    }
}
