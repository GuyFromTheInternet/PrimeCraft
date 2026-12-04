package net.minecraft.world.level.chunk.storage;

import java.io.IOException;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.LevelChunk;

public interface ChunkStorage {
    LevelChunk load(Level level, int x, int z) throws IOException;

    void save(Level level, LevelChunk levelChunk) throws IOException;

    void saveEntities(Level level, LevelChunk levelChunk) throws IOException;

    void tick();

    void flush();
}
