package net.minecraft.world.level.chunk;

import net.minecraft.world.level.tile.Tile;

public class ChunkTileFixer {
    private static byte[] fixedIds = new byte[256];

    public static void fix(byte[] blocks) {
        for (int i = 0; i < blocks.length; i++) {
            blocks[i] = fixedIds[blocks[i] & 0xFF];
        }
    }

    static {
        try {
            for (int i = 0; i < 256; i++) {
                byte id = (byte)i;
                if (id != 0 && Tile.tiles[id & 0xFF] == null) {
                    id = 0;
                }

                fixedIds[i] = id;
            }
        } catch (Exception e) {
            e.printStackTrace();
        }
    }
}
