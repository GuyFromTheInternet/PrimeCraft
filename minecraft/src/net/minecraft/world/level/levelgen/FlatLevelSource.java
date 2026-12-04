package net.minecraft.world.level.levelgen;

import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.tile.Tile;
import util.ProgressListener;

/**
 * Generates every chunk as the same stack of horizontal layers, with no caves, ores, plants or animals.
 * The layers are given bottom-up as "count*block" entries, for example "1*7,59*1,3*3,1*2" for bedrock,
 * stone, dirt and grass with the surface at y=64.
 */
public class FlatLevelSource implements ChunkSource {
    public static final String DEFAULT_LAYERS = "1*7,59*1,3*3,1*2";
    private final Level level;
    private final byte[] column = new byte[128];
    private final int surfaceY;

    public FlatLevelSource(Level level, String layers) {
        this.level = level;
        int y = 0;
        for (String entry : layers.split(",")) {
            entry = entry.trim();
            if (entry.isEmpty()) {
                continue;
            }

            int count = 1;
            String block = entry;
            int star = entry.indexOf('*');
            if (star >= 0) {
                count = Integer.parseInt(entry.substring(0, star).trim());
                block = entry.substring(star + 1).trim();
            }

            int id = Integer.parseInt(block);
            if (id < 0 || id > 255 || id != 0 && Tile.tiles[id] == null) {
                throw new IllegalArgumentException("Unknown block id " + id + " in flat layers \"" + layers + "\"");
            }

            for (int i = 0; i < count && y < 128; i++) {
                this.column[y++] = (byte)id;
            }
        }

        this.surfaceY = y;
    }

    /** The first empty y above the layers: where a mob standing on the surface has its feet. */
    public int getSurfaceY() {
        return this.surfaceY;
    }

    public boolean hasChunk(int x, int z) {
        return true;
    }

    public LevelChunk getChunk(int x, int z) {
        byte[] blocks = new byte[32768];
        for (int xx = 0; xx < 16; xx++) {
            for (int zz = 0; zz < 16; zz++) {
                System.arraycopy(this.column, 0, blocks, xx << 11 | zz << 7, 128);
            }
        }

        LevelChunk chunk = new LevelChunk(this.level, blocks, x, z);
        chunk.recalcHeightmap();
        return chunk;
    }

    public LevelChunk create(int x, int z) {
        return this.getChunk(x, z);
    }

    public void postProcess(ChunkSource parent, int x, int z) {
    }

    public boolean save(boolean force, ProgressListener progressListener) {
        return true;
    }

    public boolean tick() {
        return false;
    }

    public boolean shouldSave() {
        return true;
    }

    public String gatherStats() {
        return "FlatLevelSource";
    }
}
