package net.minecraft.world.level.chunk;

import java.io.IOException;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.storage.ChunkStorage;
import util.ProgressListener;

public class ChunkCache implements ChunkSource {
    private LevelChunk emptyChunk;
    private ChunkSource source;
    private ChunkStorage storage;
    private LevelChunk[] chunks;
    private Level level;
    int xLast;
    int zLast;
    private LevelChunk last;
    private int xCenter;
    private int yCenter;

    public void centerOn(int xCenter, int yCenter) {
        this.xCenter = xCenter;
        this.yCenter = yCenter;
    }

    public boolean fits(int x, int z) {
        byte r = 15;
        return x >= this.xCenter - r && z >= this.yCenter - r && x <= this.xCenter + r && z <= this.yCenter + r;
    }

    public boolean hasChunk(int x, int z) {
        if (!this.fits(x, z)) {
            return false;
        }

        if (x == this.xLast && z == this.zLast && this.last != null) {
            return true;
        }

        int xs = x & 31;
        int zs = z & 31;
        int slot = xs + zs * 32;
        return this.chunks[slot] != null && (this.chunks[slot] == this.emptyChunk || this.chunks[slot].isAt(x, z));
    }

    public LevelChunk create(int x, int z) {
        return this.getChunk(x, z);
    }

    public LevelChunk getChunk(int x, int z) {
        if (x == this.xLast && z == this.zLast && this.last != null) {
            return this.last;
        }

        if (!this.level.isFindingSpawn && !this.fits(x, z)) {
            return this.emptyChunk;
        }

        int xs = x & 31;
        int zs = z & 31;
        int slot = xs + zs * 32;
        if (!this.hasChunk(x, z)) {
            if (this.chunks[slot] != null) {
                this.chunks[slot].unload();
                this.save(this.chunks[slot]);
                this.saveEntities(this.chunks[slot]);
            }

            LevelChunk newChunk = this.load(x, z);
            if (newChunk == null) {
                if (this.source == null) {
                    newChunk = this.emptyChunk;
                } else {
                    newChunk = this.source.getChunk(x, z);
                    newChunk.fixTiles();
                }
            }

            this.chunks[slot] = newChunk;
            newChunk.lightLava();
            newChunk.relightFacedLights();
            if (this.chunks[slot] != null) {
                this.chunks[slot].load();
            }

            if (!this.chunks[slot].terrainPopulated && this.hasChunk(x + 1, z + 1) && this.hasChunk(x, z + 1) && this.hasChunk(x + 1, z)) {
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

        this.xLast = x;
        this.zLast = z;
        this.last = this.chunks[slot];
        return this.chunks[slot];
    }

    private LevelChunk load(int x, int z) {
        if (this.storage == null) {
            return this.emptyChunk;
        }

        try {
            LevelChunk levelChunk = this.storage.load(this.level, x, z);
            if (levelChunk != null) {
                levelChunk.lastSaveTime = this.level.getTickTime();
            }

            return levelChunk;
        } catch (Exception e) {
            e.printStackTrace();
            return this.emptyChunk;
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
        int max = 0;
        if (progressListener != null) {
            for (int i = 0; i < this.chunks.length; i++) {
                if (this.chunks[i] != null && this.chunks[i].shouldSave(force)) {
                    max++;
                }
            }
        }

        int cc = 0;

        for (int i = 0; i < this.chunks.length; i++) {
            if (this.chunks[i] != null) {
                if (force && !this.chunks[i].dontSave) {
                    this.saveEntities(this.chunks[i]);
                }

                if (this.chunks[i].shouldSave(force)) {
                    this.save(this.chunks[i]);
                    this.chunks[i].unsaved = false;
                    if (++saves == 2 && !force) {
                        return false;
                    }

                    if (progressListener != null) {
                        if (++cc % 10 == 0) {
                            progressListener.progressStagePercentage(cc * 100 / max);
                        }
                    }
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
        if (this.storage != null) {
            this.storage.tick();
        }

        return this.source.tick();
    }

    public boolean shouldSave() {
        return true;
    }

    public String gatherStats() {
        return "ChunkCache: " + this.chunks.length;
    }
}
