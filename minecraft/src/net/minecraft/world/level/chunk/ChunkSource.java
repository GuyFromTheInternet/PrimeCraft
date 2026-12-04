package net.minecraft.world.level.chunk;

import util.ProgressListener;

public interface ChunkSource {
    boolean hasChunk(int x, int y);

    LevelChunk getChunk(int x, int z);

    LevelChunk create(int x, int z);

    void postProcess(ChunkSource parent, int x, int z);

    boolean save(boolean force, ProgressListener progressListener);

    boolean tick();

    boolean shouldSave();

    String gatherStats();
}
