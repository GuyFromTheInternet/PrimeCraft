package net.minecraft.world.level.storage;

import java.util.List;
import util.ProgressListener;

public interface LevelStorageSource {
    String getName();

    LevelStorage selectLevel(String levelId, boolean createPlayerDir);

    List<LevelSummary> getLevelList();

    void clearAll();

    LevelData getDataTagFor(String levelId);

    void deleteLevel(String levelId);

    void renameLevel(String levelId, String newLevelName);

    boolean requiresConversion(String levelId);

    boolean convertLevel(String levelId, ProgressListener progress);
}
