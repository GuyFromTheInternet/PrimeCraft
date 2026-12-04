package net.minecraft.world.level.storage;

import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.NbtIo;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.util.ArrayList;
import java.util.List;
import util.ProgressListener;

public class FileLevelStorageSource implements LevelStorageSource {
    protected final File baseDir;

    public FileLevelStorageSource(File baseDir) {
        if (!baseDir.exists()) {
            baseDir.mkdirs();
        }

        this.baseDir = baseDir;
    }

    public String getName() {
        return "Old Format";
    }

    public List getLevelList() {
        ArrayList nearChunks = new ArrayList();

        for (int i = 0; i < 5; i++) {
            String levelId = "World" + (i + 1);
            LevelData levelData = this.getDataTagFor(levelId);
            if (levelData != null) {
                nearChunks.add(new LevelSummary(levelId, "", levelData.getLastPlayed(), levelData.getSizeOnDisk(), false));
            }
        }

        return nearChunks;
    }

    public void clearAll() {
    }

    public LevelData getDataTagFor(String levelId) {
        File file = new File(this.baseDir, levelId);
        if (!file.exists()) {
            return null;
        }

        File file2 = new File(file, "level.dat");
        if (file2.exists()) {
            try {
                CompoundTag tag = NbtIo.readCompressed(new FileInputStream(file2));
                CompoundTag data = tag.getCompound("Data");
                return new LevelData(data);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }

        file2 = new File(file, "level.dat_old");
        if (file2.exists()) {
            try {
                CompoundTag tag = NbtIo.readCompressed(new FileInputStream(file2));
                CompoundTag data = tag.getCompound("Data");
                return new LevelData(data);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }

        return null;
    }

    public void renameLevel(String levelId, String newLevelName) {
        File file = new File(this.baseDir, levelId);
        if (file.exists()) {
            File file2 = new File(file, "level.dat");
            if (file2.exists()) {
                try {
                    CompoundTag tag = NbtIo.readCompressed(new FileInputStream(file2));
                    CompoundTag data = tag.getCompound("Data");
                    data.putString("LevelName", newLevelName);
                    NbtIo.writeCompressed(tag, new FileOutputStream(file2));
                } catch (Exception e) {
                    e.printStackTrace();
                }
            }
        }
    }

    public void deleteLevel(String levelId) {
        File file = new File(this.baseDir, levelId);
        if (file.exists()) {
            deleteFiles(file.listFiles());
            file.delete();
        }
    }

    protected static void deleteFiles(File[] files) {
        for (int i = 0; i < files.length; i++) {
            if (files[i].isDirectory()) {
                deleteFiles(files[i].listFiles());
            }

            files[i].delete();
        }
    }

    public LevelStorage selectLevel(String levelId, boolean createPlayerDir) {
        return new FileLevelStorage(this.baseDir, levelId, createPlayerDir);
    }

    public boolean requiresConversion(String levelId) {
        return false;
    }

    public boolean convertLevel(String levelId, ProgressListener progress) {
        return false;
    }
}
