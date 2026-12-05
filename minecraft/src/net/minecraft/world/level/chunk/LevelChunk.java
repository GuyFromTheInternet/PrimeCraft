package net.minecraft.world.level.chunk;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.TilePos;
import net.minecraft.world.level.tile.EntityTile;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.AABB;
import util.Mth;

public class LevelChunk {
    public static boolean touchedSky;
    public byte[] blocks;
    public boolean loaded;
    public Level level;
    public DataLayer data;
    public DataLayer skyLight;
    public DataLayer blockLight;
    public byte[] heightmap;
    public int minHeight;
    public final int x;
    public final int z;
    public Map<TilePos, TileEntity> tileEntities = new HashMap<>();
    public List<Entity>[] entityBlocks = new List[8];
    public boolean terrainPopulated = false;
    public boolean unsaved = false;
    public boolean dontSave;
    public boolean lastSaveHadEntities = false;
    public long lastSaveTime = 0L;

    public LevelChunk(Level level, int x, int z) {
        this.level = level;
        this.x = x;
        this.z = z;
        this.heightmap = new byte[256];

        for (int i = 0; i < this.entityBlocks.length; i++) {
            this.entityBlocks[i] = new ArrayList<>();
        }
    }

    public LevelChunk(Level level, byte[] blocks, int x, int z) {
        this(level, x, z);
        this.blocks = blocks;
        this.data = new DataLayer(blocks.length);
        this.skyLight = new DataLayer(blocks.length);
        this.blockLight = new DataLayer(blocks.length);
    }

    public boolean isAt(int x, int z) {
        return x == this.x && z == this.z;
    }

    public int getHeightmap(int x, int z) {
        return this.heightmap[z << 4 | x] & 0xFF;
    }

    public void recalcBlockLights() {
    }

    public void recalcHeightmapOnly() {
        int min = 127;

        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                int y = 127;
                int p = x << 11 | z << 7;

                while (y > 0 && Tile.lightBlock[this.blocks[p + y - 1] & 0xFF] == 0) {
                    y--;
                }

                this.heightmap[z << 4 | x] = (byte)y;
                if (y < min) {
                    min = y;
                }
            }
        }

        this.minHeight = min;
        this.unsaved = true;
    }

    public void recalcHeightmap() {
        int min = 127;

        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                int y = 127;
                int p = x << 11 | z << 7;

                while (y > 0 && Tile.lightBlock[this.blocks[p + y - 1] & 0xFF] == 0) {
                    y--;
                }

                this.heightmap[z << 4 | x] = (byte)y;
                if (y < min) {
                    min = y;
                }

                if (!this.level.dimension.hasCeiling) {
                    int br = 15;
                    int yy = 127;

                    while (true) {
                        br -= Tile.lightBlock[this.blocks[p + yy] & 0xFF];
                        if (br > 0) {
                            this.skyLight.set(x, yy, z, br);
                        }

                        if (--yy <= 0 || br <= 0) {
                            break;
                        }
                    }
                }
            }
        }

        this.minHeight = min;

        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                this.lightGaps(x, z);
            }
        }

        this.unsaved = true;
    }

    public void lightLava() {
    }

    private void lightGaps(int x, int z) {
        int height = this.getHeightmap(x, z);
        int xOffs = this.x * 16 + x;
        int zOffs = this.z * 16 + z;
        this.lightGap(xOffs - 1, zOffs, height);
        this.lightGap(xOffs + 1, zOffs, height);
        this.lightGap(xOffs, zOffs - 1, height);
        this.lightGap(xOffs, zOffs + 1, height);
    }

    private void lightGap(int x, int z, int source) {
        int height = this.level.getHeightmap(x, z);
        if (height > source) {
            this.level.updateLight(LightLayer.Sky, x, source, z, x, height, z);
            this.unsaved = true;
        } else if (height < source) {
            this.level.updateLight(LightLayer.Sky, x, height, z, x, source, z);
            this.unsaved = true;
        }
    }

    private void recalcHeight(int x, int yStart, int z) {
        int yOld = this.heightmap[z << 4 | x] & 255;
        int y = yOld;
        if (yStart > yOld) {
            y = yStart;
        }

        int p = x << 11 | z << 7;

        while (y > 0 && Tile.lightBlock[this.blocks[p + y - 1] & 0xFF] == 0) {
            y--;
        }

        if (y != yOld) {
            this.level.lightColumnChanged(x, z, y, yOld);
            this.heightmap[z << 4 | x] = (byte)y;
            if (y < this.minHeight) {
                this.minHeight = y;
            } else {
                int min = 127;

                for (int i = 0; i < 16; i++) {
                    for (int j = 0; j < 16; j++) {
                        if ((this.heightmap[j << 4 | i] & 255) < min) {
                            min = this.heightmap[j << 4 | i] & 255;
                        }
                    }
                }

                this.minHeight = min;
            }

            int xOffs = this.x * 16 + x;
            int zOffs = this.z * 16 + z;
            if (y < yOld) {
                for (int yy = y; yy < yOld; yy++) {
                    this.skyLight.set(x, yy, z, 15);
                }
            } else {
                this.level.updateLight(LightLayer.Sky, xOffs, yOld, zOffs, xOffs, y, zOffs);

                for (int i = yOld; i < y; i++) {
                    this.skyLight.set(x, i, z, 0);
                }
            }

            int br = 15;
            int y0 = y;

            while (y > 0 && br > 0) {
                int block = Tile.lightBlock[this.getTile(x, --y, z)];
                if (block == 0) {
                    block = 1;
                }

                br -= block;
                if (br < 0) {
                    br = 0;
                }

                this.skyLight.set(x, y, z, br);
            }

            while (y > 0 && Tile.lightBlock[this.getTile(x, y - 1, z)] == 0) {
                y--;
            }

            if (y != y0) {
                this.level.updateLight(LightLayer.Sky, xOffs - 1, y, zOffs - 1, xOffs + 1, y0, zOffs + 1);
            }

            this.unsaved = true;
        }
    }

    public int getTile(int x, int y, int z) {
        return this.blocks[x << 11 | z << 7 | y] & 0xFF;
    }

    public boolean setTileAndData(int x, int y, int z, int tile, int data) {
        return this.setTileAndData(x, y, z, tile, data, true);
    }

    /**
     * Sets a block and its data. With react false neither block is told: the old one does not react to being removed
     * (no drops) and the new one does not react to being placed (no survival check, no turning to face a wall), though
     * a block entity is still swapped for one of the new block's kind. Height and light are kept right either way.
     */
    public boolean setTileAndData(int x, int y, int z, int tile, int data, boolean react) {
        byte tile2 = (byte)tile;
        int oldHeight = this.heightmap[z << 4 | x] & 255;
        int old = this.blocks[x << 11 | z << 7 | y] & 255;
        if (old == tile && this.data.get(x, y, z) == data) {
            return false;
        }

        int xOffs = this.x * 16 + x;
        int zOffs = this.z * 16 + z;
        this.blocks[x << 11 | z << 7 | y] = (byte)(tile2 & 0xFF);
        if (old != 0 && !this.level.isOnline) {
            if (react) {
                Tile.tiles[old].onRemove(this.level, xOffs, y, zOffs);
            } else if (old != tile && Tile.isEntityTile[old]) {
                this.level.removeTileEntity(xOffs, y, zOffs);
            }
        }

        this.data.set(x, y, z, data);
        if (!this.level.dimension.hasCeiling) {
            if (Tile.lightBlock[tile2 & 0xFF] != 0) {
                if (y >= oldHeight) {
                    this.recalcHeight(x, y + 1, z);
                }
            } else if (y == oldHeight - 1) {
                this.recalcHeight(x, y, z);
            }

            this.level.updateLight(LightLayer.Sky, xOffs, y, zOffs, xOffs, y, zOffs);
        }

        this.level.updateLight(LightLayer.Block, xOffs, y, zOffs, xOffs, y, zOffs);
        this.relightFacedLight(old, tile2 & 0xFF, xOffs, y, zOffs);
        this.lightGaps(x, z);
        this.data.set(x, y, z, data);
        if (tile != 0) {
            if (react) {
                Tile.tiles[tile].onPlace(this.level, xOffs, y, zOffs);
            } else if (old != tile && Tile.isEntityTile[tile]) {
                TileEntity tileEntity = ((EntityTile)Tile.tiles[tile]).createTileEntity();
                if (tileEntity != null) {
                    this.level.setTileEntity(xOffs, y, zOffs, tileEntity);
                }
            }
        }

        this.unsaved = true;
        return true;
    }

    public boolean setTile(int x, int y, int z, int tile) {
        byte tile2 = (byte)tile;
        int oldHeight = this.heightmap[z << 4 | x] & 255;
        int old = this.blocks[x << 11 | z << 7 | y] & 255;
        if (old == tile) {
            return false;
        }

        int xOffs = this.x * 16 + x;
        int zOffs = this.z * 16 + z;
        this.blocks[x << 11 | z << 7 | y] = (byte)(tile2 & 0xFF);
        if (old != 0) {
            Tile.tiles[old].onRemove(this.level, xOffs, y, zOffs);
        }

        this.data.set(x, y, z, 0);
        if (Tile.lightBlock[tile2 & 0xFF] != 0) {
            if (y >= oldHeight) {
                this.recalcHeight(x, y + 1, z);
            }
        } else if (y == oldHeight - 1) {
            this.recalcHeight(x, y, z);
        }

        this.level.updateLight(LightLayer.Sky, xOffs, y, zOffs, xOffs, y, zOffs);
        this.level.updateLight(LightLayer.Block, xOffs, y, zOffs, xOffs, y, zOffs);
        this.relightFacedLight(old, tile2 & 0xFF, xOffs, y, zOffs);
        this.lightGaps(x, z);
        if (tile != 0 && !this.level.isOnline) {
            Tile.tiles[tile].onPlace(this.level, xOffs, y, zOffs);
        }

        this.unsaved = true;
        return true;
    }

    public int getData(int x, int y, int z) {
        return this.data.get(x, y, z);
    }

    public void setData(int x, int y, int z, int val) {
        this.unsaved = true;
        int old = this.data.get(x, y, z);
        this.data.set(x, y, z, val);
        int tile = this.blocks[x << 11 | z << 7 | y] & 255;
        if (old != val && Tile.facedLight[tile]) {
            // Turned to face another way: its light comes out somewhere else.
            this.relightFacedLight(tile, tile, this.x * 16 + x, y, this.z * 16 + z);
        }
    }

    /**
     * Lights the places round a block again when a block whose light comes out of a face only (Tile.facedLight) has
     * come, gone or turned there: its light starts in the place in front of its glowing face, not in its own, so the
     * block's own place being lit again does not reach it.
     */
    private void relightFacedLight(int oldTile, int newTile, int x, int y, int z) {
        if (Tile.facedLight[oldTile] || Tile.facedLight[newTile]) {
            this.level.updateLight(LightLayer.Block, x - 1, y - 1, z - 1, x + 1, y + 1, z + 1);
        }
    }

    /**
     * Lights the places round each block in this chunk whose light comes out of a face only (Tile.facedLight), as the
     * chunk is read in: a world saved before such blocks lit only through their glowing faces has them lighting all
     * round, and this puts that right. Where it is right already, nothing changes.
     */
    public void relightFacedLights() {
        if (this.isEmpty()) {
            return;
        }

        for (int i = 0; i < this.blocks.length; i++) {
            if (Tile.facedLight[this.blocks[i] & 255]) {
                int x = i >> 11;
                int z = i >> 7 & 15;
                int y = i & 127;
                int wx = this.x * 16 + x;
                int wz = this.z * 16 + z;
                this.level.updateLight(LightLayer.Block, wx - 1, y - 1, wz - 1, wx + 1, y + 1, wz + 1);
            }
        }
    }

    public int getBrightness(LightLayer layer, int x, int y, int z) {
        if (layer == LightLayer.Sky) {
            return this.skyLight.get(x, y, z);
        } else {
            return layer == LightLayer.Block ? this.blockLight.get(x, y, z) : 0;
        }
    }

    public void setBrightness(LightLayer layer, int x, int y, int z, int brightness) {
        this.unsaved = true;
        if (layer == LightLayer.Sky) {
            this.skyLight.set(x, y, z, brightness);
        } else {
            if (layer != LightLayer.Block) {
                return;
            }

            this.blockLight.set(x, y, z, brightness);
        }
    }

    public int getRawBrightness(int x, int y, int z, int skyDampen) {
        int light = this.skyLight.get(x, y, z);
        if (light > 0) {
            touchedSky = true;
        }

        light -= skyDampen;
        int block = this.blockLight.get(x, y, z);
        if (block > light) {
            light = block;
        }

        return light;
    }

    public void addEntity(Entity e) {
        this.lastSaveHadEntities = true;
        int xc = Mth.floor(e.x / 16.0);
        int zc = Mth.floor(e.z / 16.0);
        if (xc != this.x || zc != this.z) {
            System.out.println("Wrong location! " + e);
            Thread.dumpStack();
        }

        int yc = Mth.floor(e.y / 16.0);
        if (yc < 0) {
            yc = 0;
        }

        if (yc >= this.entityBlocks.length) {
            yc = this.entityBlocks.length - 1;
        }

        e.inChunk = true;
        e.xChunk = this.x;
        e.yChunk = yc;
        e.zChunk = this.z;
        this.entityBlocks[yc].add(e);
    }

    public void removeEntity(Entity e) {
        this.removeEntity(e, e.yChunk);
    }

    public void removeEntity(Entity e, int yc) {
        if (yc < 0) {
            yc = 0;
        }

        if (yc >= this.entityBlocks.length) {
            yc = this.entityBlocks.length - 1;
        }

        this.entityBlocks[yc].remove(e);
    }

    public boolean isSkyLit(int x, int y, int z) {
        return y >= (this.heightmap[z << 4 | x] & 255);
    }

    public TileEntity getTileEntity(int x, int y, int z) {
        TilePos pos = new TilePos(x, y, z);
        TileEntity cit = this.tileEntities.get(pos);
        if (cit == null) {
            int t = this.getTile(x, y, z);
            if (!Tile.isEntityTile[t]) {
                return null;
            }

            EntityTile tileEntity = (EntityTile)Tile.tiles[t];
            tileEntity.onPlace(this.level, this.x * 16 + x, y, this.z * 16 + z);
            cit = this.tileEntities.get(pos);
        }

        if (cit != null && cit.isRemoved()) {
            this.tileEntities.remove(pos);
            return null;
        } else {
            return cit;
        }
    }

    public void addTileEntity(TileEntity te) {
        int xx = te.x - this.x * 16;
        int yy = te.y;
        int zz = te.z - this.z * 16;
        this.setTileEntity(xx, yy, zz, te);
        if (this.loaded) {
            this.level.tileEntityList.add(te);
        }
    }

    public void setTileEntity(int x, int y, int z, TileEntity tileEntity) {
        TilePos tilePos = new TilePos(x, y, z);
        tileEntity.level = this.level;
        tileEntity.x = this.x * 16 + x;
        tileEntity.y = y;
        tileEntity.z = this.z * 16 + z;
        if (this.getTile(x, y, z) != 0 && Tile.tiles[this.getTile(x, y, z)] instanceof EntityTile) {
            tileEntity.clearRemoved();
            this.tileEntities.put(tilePos, tileEntity);
        } else {
            System.out.println("Attempted to place a tile entity where there was no entity tile!");
        }
    }

    public void removeTileEntity(int x, int y, int z) {
        TilePos pos = new TilePos(x, y, z);
        if (this.loaded) {
            TileEntity cit = this.tileEntities.remove(pos);
            if (cit != null) {
                cit.setRemoved();
            }
        }
    }

    public void load() {
        this.loaded = true;
        this.level.addTileEntities(this.tileEntities.values());

        for (int i = 0; i < this.entityBlocks.length; i++) {
            this.level.addEntities(this.entityBlocks[i]);
        }
    }

    public void unload() {
        this.loaded = false;

        for (TileEntity te : this.tileEntities.values()) {
            te.setRemoved();
        }

        for (int i = 0; i < this.entityBlocks.length; i++) {
            this.level.removeEntities(this.entityBlocks[i]);
        }
    }

    public void markUnsaved() {
        this.unsaved = true;
    }

    public void getEntities(Entity except, AABB bb, List<Entity> es) {
        int yc0 = Mth.floor((bb.y0 - 2.0) / 16.0);
        int yc1 = Mth.floor((bb.y1 + 2.0) / 16.0);
        if (yc0 < 0) {
            yc0 = 0;
        }

        if (yc1 >= this.entityBlocks.length) {
            yc1 = this.entityBlocks.length - 1;
        }

        for (int yc = yc0; yc <= yc1; yc++) {
            List entities = this.entityBlocks[yc];

            for (int i = 0; i < entities.size(); i++) {
                Entity e = (Entity)entities.get(i);
                if (e != except && e.bb.intersects(bb)) {
                    es.add(e);
                }
            }
        }
    }

    public void getEntitiesOfClass(Class<? extends Entity> except, AABB bb, List<Entity> list) {
        int yc0 = Mth.floor((bb.y0 - 2.0) / 16.0);
        int yc1 = Mth.floor((bb.y1 + 2.0) / 16.0);
        if (yc0 < 0) {
            yc0 = 0;
        }

        if (yc1 >= this.entityBlocks.length) {
            yc1 = this.entityBlocks.length - 1;
        }

        for (int yc = yc0; yc <= yc1; yc++) {
            List entities = this.entityBlocks[yc];

            for (int i = 0; i < entities.size(); i++) {
                Entity e = (Entity)entities.get(i);
                if (except.isAssignableFrom(e.getClass()) && e.bb.intersects(bb)) {
                    list.add(e);
                }
            }
        }
    }

    public boolean shouldSave(boolean force) {
        if (this.dontSave) {
            return false;
        }

        if (force) {
            if (this.lastSaveHadEntities && this.level.getTickTime() != this.lastSaveTime) {
                return true;
            }
        } else if (this.lastSaveHadEntities && this.level.getTickTime() >= this.lastSaveTime + 600L) {
            return true;
        }

        return this.unsaved;
    }

    public int setBlocksAndData(byte[] data, int x0, int y0, int z0, int x1, int y1, int z1, int p) {
        for (int x = x0; x < x1; x++) {
            for (int z = z0; z < z1; z++) {
                int slot = x << 11 | z << 7 | y0;
                int len = y1 - y0;
                System.arraycopy(data, p, this.blocks, slot, len);
                p += len;
            }
        }

        this.recalcHeightmapOnly();

        for (int x = x0; x < x1; x++) {
            for (int z = z0; z < z1; z++) {
                int slot = (x << 11 | z << 7 | y0) >> 1;
                int len = (y1 - y0) / 2;
                System.arraycopy(data, p, this.data.data, slot, len);
                p += len;
            }
        }

        for (int x = x0; x < x1; x++) {
            for (int z = z0; z < z1; z++) {
                int slot = (x << 11 | z << 7 | y0) >> 1;
                int len = (y1 - y0) / 2;
                System.arraycopy(data, p, this.blockLight.data, slot, len);
                p += len;
            }
        }

        for (int x = x0; x < x1; x++) {
            for (int z = z0; z < z1; z++) {
                int slot = (x << 11 | z << 7 | y0) >> 1;
                int len = (y1 - y0) / 2;
                System.arraycopy(data, p, this.skyLight.data, slot, len);
                p += len;
            }
        }

        return p;
    }

    public Random getRandom(long l) {
        return new Random(this.level.getSeed() + this.x * this.x * 4987142 + this.x * 5947611 + this.z * this.z * 4392871L + this.z * 389711 ^ l);
    }

    public boolean isEmpty() {
        return false;
    }

    public void fixTiles() {
        ChunkTileFixer.fix(this.blocks);
    }
}
