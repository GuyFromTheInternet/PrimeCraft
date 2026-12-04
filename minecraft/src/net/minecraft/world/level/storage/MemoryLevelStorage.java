package net.minecraft.world.level.storage;

import java.io.File;
import java.util.List;
import net.minecraft.world.level.chunk.storage.ChunkStorage;
import net.minecraft.world.level.dimension.Dimension;

public class MemoryLevelStorage implements LevelStorage {
    public LevelData prepareLevel() {
        return null;
    }

    public void checkSession() {
    }

    public ChunkStorage createChunkStorage(Dimension dimension) {
        return null;
    }

    public void saveLevelData(LevelData levelData, List players) {
    }

    public void saveLevelData(LevelData levelData) {
    }

    public File getDataFile(String id) {
        return null;
    }
}
