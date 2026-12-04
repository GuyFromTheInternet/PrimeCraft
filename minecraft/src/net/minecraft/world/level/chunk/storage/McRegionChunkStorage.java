package net.minecraft.world.level.chunk.storage;

import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.NbtIo;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.IOException;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.storage.LevelData;
import net.minecraft.world.level.storage.RegionFiles;

public class McRegionChunkStorage implements ChunkStorage {
    private final File baseDir;

    public McRegionChunkStorage(File baseDir) {
        this.baseDir = baseDir;
    }

    public LevelChunk load(Level level, int x, int z) throws IOException {
        DataInputStream dis = RegionFiles.getChunkInput(this.baseDir, x, z);
        if (dis != null) {
            CompoundTag tag = NbtIo.read(dis);
            if (!tag.contains("Level")) {
                System.out.println("Chunk file at " + x + "," + z + " is missing level data, skipping");
                return null;
            }

            if (!tag.getCompound("Level").contains("Blocks")) {
                System.out.println("Chunk file at " + x + "," + z + " is missing block data, skipping");
                return null;
            }

            LevelChunk chunk = OldChunkStorage.load(level, tag.getCompound("Level"));
            if (!chunk.isAt(x, z)) {
                System.out
                    .println(
                        "Chunk file at "
                            + x
                            + ","
                            + z
                            + " is in the wrong location; relocating. (Expected "
                            + x
                            + ", "
                            + z
                            + ", got "
                            + chunk.x
                            + ", "
                            + chunk.z
                            + ")"
                    );
                tag.putInt("xPos", x);
                tag.putInt("zPos", z);
                chunk = OldChunkStorage.load(level, tag.getCompound("Level"));
            }

            chunk.fixTiles();
            return chunk;
        } else {
            return null;
        }
    }

    public void save(Level level, LevelChunk levelChunk) {
        level.checkSession();

        try {
            DataOutputStream fos = RegionFiles.getChunkOutput(this.baseDir, levelChunk.x, levelChunk.z);
            CompoundTag tag = new CompoundTag();
            CompoundTag levelTag = new CompoundTag();
            tag.put("Level", levelTag);
            OldChunkStorage.save(levelChunk, level, levelTag);
            NbtIo.write(tag, fos);
            fos.close();
            LevelData levelData = level.getLevelData();
            levelData.setSizeOnDisk(levelData.getSizeOnDisk() + RegionFiles.takeAddedBytes(this.baseDir, levelChunk.x, levelChunk.z));
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    public void saveEntities(Level level, LevelChunk levelChunk) {
    }

    public void tick() {
    }

    public void flush() {
    }
}
