package net.minecraft.client.renderer.terrain;

import net.minecraft.world.level.tile.Tile;

/**
 * Copies of every block for a thread that builds meshes (see {@link Tile#copyForThread()}): drawing a block sets its
 * shape, so each such thread draws with copies of its own, never the game thread's blocks.
 *
 * <p>Copies share the blocks' textures and settings as they were when copied. Whenever those change (the textures are
 * stitched again, fancy graphics turned on or off) the game thread moves the {@link #generation()} on, after the change;
 * a thread copies again before its next build, and what was built with older copies is thrown away.
 */
public final class TileCopies {
    private static volatile int generation;

    private TileCopies() {
    }

    /** The current generation of the blocks' textures and settings. */
    public static int generation() {
        return generation;
    }

    /** Marks the blocks as changed; on the game thread, after the change. */
    public static void invalidate() {
        generation = generation + 1;
    }

    /** Fresh copies of every block there is, by id. */
    public static Tile[] copyAll() {
        Tile[] copies = new Tile[Tile.tiles.length];
        for (int id = 0; id < copies.length; id++) {
            Tile tile = Tile.tiles[id];
            if (tile != null) {
                copies[id] = tile.copyForThread();
            }
        }

        return copies;
    }
}
