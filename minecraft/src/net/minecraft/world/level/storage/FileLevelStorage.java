package net.minecraft.world.level.storage;

import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.NbtIo;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.util.List;
import java.util.logging.Logger;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.LevelConflictException;
import net.minecraft.world.level.chunk.storage.ChunkStorage;
import net.minecraft.world.level.chunk.storage.OldChunkStorage;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.dimension.HellDimension;

public class FileLevelStorage implements LevelStorage {
    private static final Logger logger = Logger.getLogger("Minecraft");
    private final File dir;
    private final File playersDir;
    private final File dataDir;
    private final long sessionId = System.currentTimeMillis();

    public FileLevelStorage(File workDir, String levelId, boolean createPlayerDir) {
        this.dir = new File(workDir, levelId);
        this.dir.mkdirs();
        this.playersDir = new File(this.dir, "players");
        this.dataDir = new File(this.dir, "data");
        this.dataDir.mkdirs();
        if (createPlayerDir) {
            this.playersDir.mkdirs();
        }

        this.writeSessionLock();
    }

    private void writeSessionLock() {
        try {
            File file = new File(this.dir, "session.lock");
            DataOutputStream dos = new DataOutputStream(new FileOutputStream(file));

            try {
                dos.writeLong(this.sessionId);
            } finally {
                dos.close();
            }
        } catch (IOException e) {
            e.printStackTrace();
            throw new RuntimeException("Failed to check session lock, aborting");
        }
    }

    protected File getDir() {
        return this.dir;
    }

    public void checkSession() {
        try {
            File file = new File(this.dir, "session.lock");
            DataInputStream dis = new DataInputStream(new FileInputStream(file));

            try {
                if (dis.readLong() != this.sessionId) {
                    throw new LevelConflictException("The save is being accessed from another location, aborting");
                }
            } finally {
                dis.close();
            }
        } catch (IOException e) {
            throw new LevelConflictException("Failed to check session lock, aborting");
        }
    }

    public ChunkStorage createChunkStorage(Dimension dimension) {
        if (dimension instanceof HellDimension) {
            File file = new File(this.dir, "DIM-1");
            file.mkdirs();
            return new OldChunkStorage(file, true);
        } else {
            return new OldChunkStorage(this.dir, true);
        }
    }

    public LevelData prepareLevel() {
        File file = new File(this.dir, "level.dat");
        if (file.exists()) {
            try {
                CompoundTag tag = NbtIo.readCompressed(new FileInputStream(file));
                CompoundTag data = tag.getCompound("Data");
                return new LevelData(data);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }

        file = new File(this.dir, "level.dat_old");
        if (file.exists()) {
            try {
                CompoundTag tag = NbtIo.readCompressed(new FileInputStream(file));
                CompoundTag data = tag.getCompound("Data");
                return new LevelData(data);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }

        return null;
    }

    public void saveLevelData(LevelData levelData, List<Player> players) {
        CompoundTag data = levelData.createTag(players);
        CompoundTag tag = new CompoundTag();
        tag.put("Data", data);

        try {
            File file2 = new File(this.dir, "level.dat_new");
            File oldFile = new File(this.dir, "level.dat_old");
            File file = new File(this.dir, "level.dat");
            NbtIo.writeCompressed(tag, new FileOutputStream(file2));
            if (oldFile.exists()) {
                oldFile.delete();
            }

            file.renameTo(oldFile);
            if (file.exists()) {
                file.delete();
            }

            file2.renameTo(file);
            if (file2.exists()) {
                file2.delete();
            }
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    public void saveLevelData(LevelData levelData) {
        CompoundTag data = levelData.createTag();
        CompoundTag tag = new CompoundTag();
        tag.put("Data", data);

        try {
            File file2 = new File(this.dir, "level.dat_new");
            File oldFile = new File(this.dir, "level.dat_old");
            File file = new File(this.dir, "level.dat");
            NbtIo.writeCompressed(tag, new FileOutputStream(file2));
            if (oldFile.exists()) {
                oldFile.delete();
            }

            file.renameTo(oldFile);
            if (file.exists()) {
                file.delete();
            }

            file2.renameTo(file);
            if (file2.exists()) {
                file2.delete();
            }
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    public File getDataFile(String id) {
        return new File(this.dataDir, id + ".dat");
    }
}
