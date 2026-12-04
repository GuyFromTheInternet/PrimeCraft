package net.minecraft.world.level.storage;

import com.mojang.nbt.CompoundTag;
import java.util.List;
import net.minecraft.world.entity.player.Player;

public class LevelData {
    private long seed;
    private int xSpawn;
    private int ySpawn;
    private int zSpawn;
    private long time;
    private long lastPlayed;
    private long sizeOnDisk;
    private CompoundTag loadedPlayerTag;
    private int dimension;
    private String levelName;
    private int storageVersion;
    private boolean raining;
    private int rainTime;
    private boolean thundering;
    private int thunderTime;

    public LevelData(CompoundTag tag) {
        this.seed = tag.getLong("RandomSeed");
        this.xSpawn = tag.getInt("SpawnX");
        this.ySpawn = tag.getInt("SpawnY");
        this.zSpawn = tag.getInt("SpawnZ");
        this.time = tag.getLong("Time");
        this.lastPlayed = tag.getLong("LastPlayed");
        this.sizeOnDisk = tag.getLong("SizeOnDisk");
        this.levelName = tag.getString("LevelName");
        this.storageVersion = tag.getInt("version");
        this.rainTime = tag.getInt("rainTime");
        this.raining = tag.getBoolean("raining");
        this.thunderTime = tag.getInt("thunderTime");
        this.thundering = tag.getBoolean("thundering");
        if (tag.contains("Player")) {
            this.loadedPlayerTag = tag.getCompound("Player");
            this.dimension = this.loadedPlayerTag.getInt("Dimension");
        }
    }

    public LevelData(long seed, String levelName) {
        this.seed = seed;
        this.levelName = levelName;
    }

    public LevelData(LevelData rhs) {
        this.seed = rhs.seed;
        this.xSpawn = rhs.xSpawn;
        this.ySpawn = rhs.ySpawn;
        this.zSpawn = rhs.zSpawn;
        this.time = rhs.time;
        this.lastPlayed = rhs.lastPlayed;
        this.sizeOnDisk = rhs.sizeOnDisk;
        this.loadedPlayerTag = rhs.loadedPlayerTag;
        this.dimension = rhs.dimension;
        this.levelName = rhs.levelName;
        this.storageVersion = rhs.storageVersion;
        this.rainTime = rhs.rainTime;
        this.raining = rhs.raining;
        this.thunderTime = rhs.thunderTime;
        this.thundering = rhs.thundering;
    }

    public CompoundTag createTag() {
        CompoundTag tag = new CompoundTag();
        this.setTagData(tag, this.loadedPlayerTag);
        return tag;
    }

    public CompoundTag createTag(List<Player> players) {
        CompoundTag tag = new CompoundTag();
        Player player = null;
        CompoundTag playerTag = null;
        if (players.size() > 0) {
            player = players.get(0);
        }

        if (player != null) {
            playerTag = new CompoundTag();
            player.saveWithoutId(playerTag);
        }

        this.setTagData(tag, playerTag);
        return tag;
    }

    private void setTagData(CompoundTag tag, CompoundTag playerTag) {
        tag.putLong("RandomSeed", this.seed);
        tag.putInt("SpawnX", this.xSpawn);
        tag.putInt("SpawnY", this.ySpawn);
        tag.putInt("SpawnZ", this.zSpawn);
        tag.putLong("Time", this.time);
        tag.putLong("SizeOnDisk", this.sizeOnDisk);
        tag.putLong("LastPlayed", System.currentTimeMillis());
        tag.putString("LevelName", this.levelName);
        tag.putInt("version", this.storageVersion);
        tag.putInt("rainTime", this.rainTime);
        tag.putBoolean("raining", this.raining);
        tag.putInt("thunderTime", this.thunderTime);
        tag.putBoolean("thundering", this.thundering);
        if (playerTag != null) {
            tag.putCompound("Player", playerTag);
        }
    }

    public long getSeed() {
        return this.seed;
    }

    public int getXSpawn() {
        return this.xSpawn;
    }

    public int getYSpawn() {
        return this.ySpawn;
    }

    public int getZSpawn() {
        return this.zSpawn;
    }

    public long getTime() {
        return this.time;
    }

    public long getSizeOnDisk() {
        return this.sizeOnDisk;
    }

    public CompoundTag getLoadedPlayerTag() {
        return this.loadedPlayerTag;
    }

    public int getDimension() {
        return this.dimension;
    }

    public void setXSpawn(int xSpawn) {
        this.xSpawn = xSpawn;
    }

    public void setYSpawn(int ySpawn) {
        this.ySpawn = ySpawn;
    }

    public void setZSpawn(int zSpawn) {
        this.zSpawn = zSpawn;
    }

    public void setTime(long time) {
        this.time = time;
    }

    public void setSizeOnDisk(long sizeOnDisk) {
        this.sizeOnDisk = sizeOnDisk;
    }

    public void setLoadedPlayerTag(CompoundTag playerTag) {
        this.loadedPlayerTag = playerTag;
    }

    public void setSpawn(int xSpawn, int ySpawn, int zSpawn) {
        this.xSpawn = xSpawn;
        this.ySpawn = ySpawn;
        this.zSpawn = zSpawn;
    }

    public String getLevelName() {
        return this.levelName;
    }

    public void setLevelName(String levelName) {
        this.levelName = levelName;
    }

    public int getStorageVersion() {
        return this.storageVersion;
    }

    public void setStorageVersion(int version) {
        this.storageVersion = version;
    }

    public long getLastPlayed() {
        return this.lastPlayed;
    }

    public boolean isThundering() {
        return this.thundering;
    }

    public void setThundering(boolean thundering) {
        this.thundering = thundering;
    }

    public int getThunderTime() {
        return this.thunderTime;
    }

    public void setThunderTime(int thunderTime) {
        this.thunderTime = thunderTime;
    }

    public boolean isRaining() {
        return this.raining;
    }

    public void setRaining(boolean raining) {
        this.raining = raining;
    }

    public int getRainTime() {
        return this.rainTime;
    }

    public void setRainTime(int rainTime) {
        this.rainTime = rainTime;
    }
}
