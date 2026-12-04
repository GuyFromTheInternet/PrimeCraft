package net.minecraft.world.level.chunk.storage;

import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.ListTag;
import com.mojang.nbt.NbtIo;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntityIO;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.DataLayer;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.storage.LevelData;
import net.minecraft.world.level.tile.entity.TileEntity;

public class OldChunkStorage implements ChunkStorage {
    private File dir;
    private boolean create;

    public OldChunkStorage(File dir, boolean create) {
        this.dir = dir;
        this.create = create;
    }

    private File getFile(int x, int z) {
        String name = "c." + Integer.toString(x, 36) + "." + Integer.toString(z, 36) + ".dat";
        String xDir = Integer.toString(x & 63, 36);
        String zDir = Integer.toString(z & 63, 36);
        File file = new File(this.dir, xDir);
        if (!file.exists()) {
            if (!this.create) {
                return null;
            }

            file.mkdir();
        }

        file = new File(file, zDir);
        if (!file.exists()) {
            if (!this.create) {
                return null;
            }

            file.mkdir();
        }

        file = new File(file, name);
        return !file.exists() && !this.create ? null : file;
    }

    public LevelChunk load(Level level, int x, int z) {
        File file = this.getFile(x, z);
        if (file != null && file.exists()) {
            try {
                FileInputStream fis = new FileInputStream(file);
                CompoundTag tag = NbtIo.readCompressed(fis);
                if (!tag.contains("Level")) {
                    System.out.println("Chunk file at " + x + "," + z + " is missing level data, skipping");
                    return null;
                }

                if (!tag.getCompound("Level").contains("Blocks")) {
                    System.out.println("Chunk file at " + x + "," + z + " is missing block data, skipping");
                    return null;
                }

                LevelChunk chunk = load(level, tag.getCompound("Level"));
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
                    chunk = load(level, tag.getCompound("Level"));
                }

                chunk.fixTiles();
                return chunk;
            } catch (Exception e) {
                e.printStackTrace();
            }
        }

        return null;
    }

    public void save(Level level, LevelChunk levelChunk) {
        level.checkSession();
        File file = this.getFile(levelChunk.x, levelChunk.z);
        if (file.exists()) {
            LevelData levelData = level.getLevelData();
            levelData.setSizeOnDisk(levelData.getSizeOnDisk() - file.length());
        }

        try {
            File file2 = new File(this.dir, "tmp_chunk.dat");
            FileOutputStream fos = new FileOutputStream(file2);
            CompoundTag tag = new CompoundTag();
            CompoundTag levelTag = new CompoundTag();
            tag.put("Level", levelTag);
            save(levelChunk, level, levelTag);
            NbtIo.writeCompressed(tag, fos);
            fos.close();
            if (file.exists()) {
                file.delete();
            }

            file2.renameTo(file);
            LevelData levelData = level.getLevelData();
            levelData.setSizeOnDisk(levelData.getSizeOnDisk() + file.length());
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    public static void save(LevelChunk chunk, Level level, CompoundTag tag) {
        level.checkSession();
        tag.putInt("xPos", chunk.x);
        tag.putInt("zPos", chunk.z);
        tag.putLong("LastUpdate", level.getTime());
        tag.putByteArray("Blocks", chunk.blocks);
        tag.putByteArray("Data", chunk.data.data);
        tag.putByteArray("SkyLight", chunk.skyLight.data);
        tag.putByteArray("BlockLight", chunk.blockLight.data);
        tag.putByteArray("HeightMap", chunk.heightmap);
        tag.putBoolean("TerrainPopulated", chunk.terrainPopulated);
        chunk.lastSaveHadEntities = false;
        ListTag listTag = new ListTag();

        for (int i = 0; i < chunk.entityBlocks.length; i++) {
            for (Entity e : chunk.entityBlocks[i]) {
                chunk.lastSaveHadEntities = true;
                CompoundTag tag2 = new CompoundTag();
                if (e.save(tag2)) {
                    listTag.add(tag2);
                }
            }
        }

        tag.put("Entities", listTag);
        ListTag tag2 = new ListTag();

        for (TileEntity te : chunk.tileEntities.values()) {
            CompoundTag teTag = new CompoundTag();
            te.save(teTag);
            tag2.add(teTag);
        }

        tag.put("TileEntities", tag2);
    }

    public static LevelChunk load(Level level, CompoundTag tag) {
        int x = tag.getInt("xPos");
        int z = tag.getInt("zPos");
        LevelChunk chunk = new LevelChunk(level, x, z);
        chunk.blocks = tag.getByteArray("Blocks");
        chunk.data = new DataLayer(tag.getByteArray("Data"));
        chunk.skyLight = new DataLayer(tag.getByteArray("SkyLight"));
        chunk.blockLight = new DataLayer(tag.getByteArray("BlockLight"));
        chunk.heightmap = tag.getByteArray("HeightMap");
        chunk.terrainPopulated = tag.getBoolean("TerrainPopulated");
        if (!chunk.data.isValid()) {
            chunk.data = new DataLayer(chunk.blocks.length);
        }

        if (chunk.heightmap == null || !chunk.skyLight.isValid()) {
            chunk.heightmap = new byte[256];
            chunk.skyLight = new DataLayer(chunk.blocks.length);
            chunk.recalcHeightmap();
        }

        if (!chunk.blockLight.isValid()) {
            chunk.blockLight = new DataLayer(chunk.blocks.length);
            chunk.recalcBlockLights();
        }

        ListTag entityTags = tag.getList("Entities");
        if (entityTags != null) {
            for (int index = 0; index < entityTags.size(); index++) {
                CompoundTag tag2 = (CompoundTag)entityTags.get(index);
                Entity e = EntityIO.loadStatic(tag2, level);
                chunk.lastSaveHadEntities = true;
                if (e != null) {
                    chunk.addEntity(e);
                }
            }
        }

        ListTag tileEntityTags = tag.getList("TileEntities");
        if (tileEntityTags != null) {
            for (int index = 0; index < tileEntityTags.size(); index++) {
                CompoundTag tag2 = (CompoundTag)tileEntityTags.get(index);
                TileEntity te = TileEntity.loadStatic(tag2);
                if (te != null) {
                    chunk.addTileEntity(te);
                }
            }
        }

        return chunk;
    }

    public void tick() {
    }

    public void flush() {
    }

    public void saveEntities(Level level, LevelChunk levelChunk) {
    }
}
