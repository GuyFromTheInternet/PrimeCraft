package net.minecraft.world.level.chunk;

import java.util.List;
import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.AABB;

public class EmptyLevelChunk extends LevelChunk {
    public EmptyLevelChunk(Level level, int x, int z) {
        super(level, x, z);
        this.dontSave = true;
    }

    public EmptyLevelChunk(Level level, byte[] blocks, int x, int z) {
        super(level, blocks, x, z);
        this.dontSave = true;
    }

    public boolean isAt(int x, int z) {
        return x == this.x && z == this.z;
    }

    public int getHeightmap(int x, int z) {
        return 0;
    }

    public void recalcBlockLights() {
    }

    public void recalcHeightmapOnly() {
    }

    public void recalcHeightmap() {
    }

    public void lightLava() {
    }

    public int getTile(int x, int y, int z) {
        return 0;
    }

    public boolean setTileAndData(int x, int y, int z, int tile, int data) {
        return true;
    }

    public boolean setTile(int x, int y, int z, int tile) {
        return true;
    }

    public int getData(int x, int y, int z) {
        return 0;
    }

    public void setData(int x, int y, int z, int val) {
    }

    public int getBrightness(LightLayer layer, int x, int y, int z) {
        return 0;
    }

    public void setBrightness(LightLayer layer, int x, int y, int z, int brightness) {
    }

    public int getRawBrightness(int x, int y, int z, int skyDampen) {
        return 0;
    }

    public void addEntity(Entity e) {
    }

    public void removeEntity(Entity e) {
    }

    public void removeEntity(Entity e, int yc) {
    }

    public boolean isSkyLit(int x, int y, int z) {
        return false;
    }

    public TileEntity getTileEntity(int x, int y, int z) {
        return null;
    }

    public void addTileEntity(TileEntity te) {
    }

    public void setTileEntity(int x, int y, int z, TileEntity tileEntity) {
    }

    public void removeTileEntity(int x, int y, int z) {
    }

    public void load() {
    }

    public void unload() {
    }

    public void markUnsaved() {
    }

    public void getEntities(Entity except, AABB bb, List<Entity> es) {
    }

    public void getEntitiesOfClass(Class<? extends Entity> except, AABB bb, List<Entity> list) {
    }

    public boolean shouldSave(boolean force) {
        return false;
    }

    public int setBlocksAndData(byte[] data, int x0, int y0, int z0, int x1, int y1, int z1, int p) {
        int xs = x1 - x0;
        int ys = y1 - y0;
        int zs = z1 - z0;
        int s = xs * ys * zs;
        return s + s / 2 * 3;
    }

    public Random getRandom(long l) {
        return new Random(this.level.getSeed() + this.x * this.x * 4987142 + this.x * 5947611 + this.z * this.z * 4392871L + this.z * 389711 ^ l);
    }

    public boolean isEmpty() {
        return true;
    }
}
