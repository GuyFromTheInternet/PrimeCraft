package net.minecraft.world.level.storage;

import java.io.File;
import java.util.List;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.chunk.storage.ChunkStorage;
import net.minecraft.world.level.dimension.Dimension;

public interface LevelStorage {
    LevelData prepareLevel();

    void checkSession();

    ChunkStorage createChunkStorage(Dimension dimension);

    void saveLevelData(LevelData levelData, List<Player> players);

    void saveLevelData(LevelData levelData);

    File getDataFile(String id);
}
