package net.minecraft.world.level.chunk;

import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.storage.ChunkStorage;
import util.ProgressListener;

public class ServerChunkCache implements ChunkSource {
    private Set<Integer> chunksToUnload = new HashSet<>();
    private LevelChunk emptyChunk;
    private ChunkSource source;
    private ChunkStorage storage;
    private Map<Integer, LevelChunk> chunkMap = new HashMap<>();
    private List<LevelChunk> chunks = new ArrayList<>();
    private Level level;

    public ServerChunkCache(Level level, ChunkStorage storage, ChunkSource source) {
        this.emptyChunk = new EmptyLevelChunk(level, new byte[32768], 0, 0);
        this.level = level;
        this.storage = storage;
        this.source = source;
    }

    public boolean hasChunk(int x, int z) {
        return this.chunkMap.containsKey(ChunkPos.hashCode(x, z));
    }

    public LevelChunk create(int x, int z) {
        int hashCode = ChunkPos.hashCode(x, z);
        this.chunksToUnload.remove(hashCode);
        LevelChunk newChunk = this.chunkMap.get(hashCode);
        if (newChunk == null) {
            newChunk = this.load(x, z);
            if (newChunk == null) {
                if (this.source == null) {
                    newChunk = this.emptyChunk;
                } else {
                    newChunk = this.source.getChunk(x, z);
                }
            }

            this.chunkMap.put(hashCode, newChunk);
            this.chunks.add(newChunk);
            if (newChunk != null) {
                newChunk.lightLava();
                newChunk.relightFacedLights();
                newChunk.load();
            }

            if (!newChunk.terrainPopulated && this.hasChunk(x + 1, z + 1) && this.hasChunk(x, z + 1) && this.hasChunk(x + 1, z)) {
                this.postProcess(this, x, z);
            }

            if (this.hasChunk(x - 1, z)
                && !this.getChunk(x - 1, z).terrainPopulated
                && this.hasChunk(x - 1, z + 1)
                && this.hasChunk(x, z + 1)
                && this.hasChunk(x - 1, z)) {
                this.postProcess(this, x - 1, z);
            }

            if (this.hasChunk(x, z - 1)
                && !this.getChunk(x, z - 1).terrainPopulated
                && this.hasChunk(x + 1, z - 1)
                && this.hasChunk(x, z - 1)
                && this.hasChunk(x + 1, z)) {
                this.postProcess(this, x, z - 1);
            }

            if (this.hasChunk(x - 1, z - 1)
                && !this.getChunk(x - 1, z - 1).terrainPopulated
                && this.hasChunk(x - 1, z - 1)
                && this.hasChunk(x, z - 1)
                && this.hasChunk(x - 1, z)) {
                this.postProcess(this, x - 1, z - 1);
            }
        }

        return newChunk;
    }

    public LevelChunk getChunk(int x, int z) {
        LevelChunk chunk = this.chunkMap.get(ChunkPos.hashCode(x, z));
        return chunk == null ? this.create(x, z) : chunk;
    }

    private LevelChunk load(int x, int z) {
        if (this.storage == null) {
            return null;
        }

        try {
            LevelChunk levelChunk = this.storage.load(this.level, x, z);
            if (levelChunk != null) {
                levelChunk.lastSaveTime = this.level.getTickTime();
            }

            return levelChunk;
        } catch (Exception e) {
            e.printStackTrace();
            return null;
        }
    }

    private void saveEntities(LevelChunk levelChunk) {
        if (this.storage != null) {
            try {
                this.storage.saveEntities(this.level, levelChunk);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
    }

    private void save(LevelChunk levelChunk) {
        if (this.storage != null) {
            try {
                levelChunk.lastSaveTime = this.level.getTickTime();
                this.storage.save(this.level, levelChunk);
            } catch (IOException saves) {
                saves.printStackTrace();
            }
        }
    }

    public void postProcess(ChunkSource parent, int x, int z) {
        LevelChunk chunk = this.getChunk(x, z);
        if (!chunk.terrainPopulated) {
            chunk.terrainPopulated = true;
            if (this.source != null) {
                this.source.postProcess(parent, x, z);
                chunk.markUnsaved();
            }
        }
    }

    public boolean save(boolean force, ProgressListener progressListener) {
        int saves = 0;

        for (int i = 0; i < this.chunks.size(); i++) {
            LevelChunk chunk = this.chunks.get(i);
            if (force && !chunk.dontSave) {
                this.saveEntities(chunk);
            }

            if (chunk.shouldSave(force)) {
                this.save(chunk);
                chunk.unsaved = false;
                if (++saves == 24 && !force) {
                    return false;
                }
            }
        }

        if (force) {
            if (this.storage == null) {
                return true;
            }

            this.storage.flush();
        }

        return true;
    }

    public boolean tick() {
        for (int i = 0; i < 100; i++) {
            if (!this.chunksToUnload.isEmpty()) {
                Integer hash = this.chunksToUnload.iterator().next();
                LevelChunk chunk = this.chunkMap.get(hash);
                chunk.unload();
                this.save(chunk);
                this.saveEntities(chunk);
                this.chunksToUnload.remove(hash);
                this.chunkMap.remove(hash);
                this.chunks.remove(chunk);
            }
        }

        if (this.storage != null) {
            this.storage.tick();
        }

        return this.source.tick();
    }

    public boolean shouldSave() {
        return true;
    }

    public String gatherStats() {
        return "ServerChunkCache: " + this.chunkMap.size() + " Drop: " + this.chunksToUnload.size();
    }
}
