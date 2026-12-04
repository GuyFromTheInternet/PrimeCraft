package net.minecraft.world.level.storage;

import java.io.File;
import java.util.List;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.chunk.storage.ChunkStorage;
import net.minecraft.world.level.chunk.storage.McRegionChunkStorage;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.dimension.HellDimension;

public class McRegionLevelStorage extends FileLevelStorage {
    public McRegionLevelStorage(File workDir, String levelId, boolean createPlayerDir) {
        super(workDir, levelId, createPlayerDir);
    }

    public ChunkStorage createChunkStorage(Dimension dimension) {
        File file = this.getDir();
        if (dimension instanceof HellDimension) {
            File file2 = new File(file, "DIM-1");
            file2.mkdirs();
            return new McRegionChunkStorage(file2);
        } else {
            return new McRegionChunkStorage(file);
        }
    }

    public void saveLevelData(LevelData levelData, List<Player> players) {
        levelData.setStorageVersion(19132);
        super.saveLevelData(levelData, players);
    }
}
