package net.minecraft.world.level;

import com.mojang.nbt.CompoundTag;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.Iterator;
import java.util.List;
import java.util.Random;
import java.util.Set;
import java.util.TreeSet;
import net.minecraft.Pos;
import net.minecraft.locale.I18n;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Lightning;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.chunk.ChunkCache;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.chunk.ServerChunkCache;
import net.minecraft.world.level.chunk.storage.ChunkStorage;
import net.minecraft.world.level.dimension.Dimension;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.pathfinder.Path;
import net.minecraft.world.level.pathfinder.PathFinder;
import net.minecraft.world.level.storage.LevelData;
import net.minecraft.world.level.storage.LevelStorage;
import net.minecraft.world.level.storage.SavedData;
import net.minecraft.world.level.storage.SavedDataStorage;
import net.minecraft.world.level.tile.LiquidTile;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import util.Mth;
import util.ProgressListener;

public class Level implements LevelSource {
    public boolean instaTick = false;
    private List<LightUpdate> lightUpdates = new ArrayList<>();
    public List<Entity> entities = new ArrayList<>();
    private List<Entity> entitiesToRemove = new ArrayList<>();
    private TreeSet<TickNextTickData> tickNextTickList = new TreeSet<>();
    private Set<TickNextTickData> tickNextTickSet = new HashSet<>();
    public List<TileEntity> tileEntityList = new ArrayList<>();
    private List<TileEntity> pendingTileEntities = new ArrayList<>();
    public List<Player> players = new ArrayList<>();
    public List<Entity> levelEntities = new ArrayList<>();
    private long cloudColor = 16777215L;
    public int skyDarken = 0;
    protected int randValue = new Random().nextInt();
    protected final int addend = 1013904223;
    protected float oRainLevel;
    protected float rainLevel;
    protected float oThunderLevel;
    protected float thunderLevel;
    protected int lightningTime = 0;
    public int lightningFlash = 0;
    public boolean noNeighborUpdate = false;
    private long sessionId = System.currentTimeMillis();
    protected int saveInterval = 40;
    public int difficulty;
    public Random random = new Random();
    public boolean isNew = false;
    /**
     * When zero or more, the sun, sky and daylight stay at this time while the clock that block ticks, growth and
     * saving run on keeps going; -1 lets the time of day follow the clock as usual.
     */
    public long fixedDayTime = -1L;
    /**
     * How many ticks the clock goes on by each tick: 1, or more to run the day by faster (the effects screen's fast
     * time). The time of day goes on smoothly between ticks all the same, and what keeps the pace of the ticks goes by
     * {@link #getTickTime()}, which fast time leaves alone.
     */
    public int dayTimeSpeed = 1;
    /** How many ticks fast time has put the clock on beyond the ticks that went by. */
    private long skippedTicks;
    /** Ticks since the world last saved itself, counted apart from the clock, which may run faster. */
    private int ticksSinceSave;
    public final Dimension dimension;
    protected List<LevelListener> listeners = new ArrayList<>();
    protected ChunkSource chunkSource;
    protected final LevelStorage levelStorage;
    protected LevelData levelData;
    public boolean isFindingSpawn;
    private boolean allPlayersAreSleeping;
    public SavedDataStorage savedDataStorage;
    private ArrayList<AABB> boxes = new ArrayList<>();
    private boolean updatingTileEntities;
    private int maxRecurse = 0;
    private boolean spawnEnemies = true;
    private boolean spawnFriendlies = true;
    static int maxLoop = 0;
    private Set<ChunkPos> chunksToPoll = new HashSet<>();
    private int delayUntilNextMoodSound = this.random.nextInt(12000);
    private List<Entity> es = new ArrayList<>();
    public boolean isOnline = false;

    public BiomeSource getBiomeSource() {
        return this.dimension.biomeSource;
    }

    public Level(LevelStorage levelStorage, String levelName, Dimension dimension, long seed) {
        this.levelStorage = levelStorage;
        this.levelData = new LevelData(seed, levelName);
        this.dimension = dimension;
        this.savedDataStorage = new SavedDataStorage(levelStorage);
        dimension.init(this);
        this.chunkSource = this.createChunkSource();
        this.updateSkyBrightness();
        this.initWeather();
    }

    public Level(Level levelName, Dimension dimension) {
        this.sessionId = levelName.sessionId;
        this.levelStorage = levelName.levelStorage;
        this.levelData = new LevelData(levelName.levelData);
        this.savedDataStorage = new SavedDataStorage(this.levelStorage);
        this.dimension = dimension;
        dimension.init(this);
        this.chunkSource = this.createChunkSource();
        this.updateSkyBrightness();
        this.initWeather();
    }

    public Level(LevelStorage levelStorage, String levelName, long seed) {
        this(levelStorage, levelName, seed, null);
    }

    public Level(LevelStorage levelStorage, String levelName, long seed, Dimension dimension) {
        this.levelStorage = levelStorage;
        this.savedDataStorage = new SavedDataStorage(levelStorage);
        this.levelData = levelStorage.prepareLevel();
        this.isNew = this.levelData == null;
        if (dimension != null) {
            this.dimension = dimension;
        } else if (this.levelData != null && this.levelData.getDimension() == -1) {
            this.dimension = Dimension.getNew(-1);
        } else {
            this.dimension = Dimension.getNew(0);
        }

        boolean isNew = false;
        if (this.levelData == null) {
            this.levelData = new LevelData(seed, levelName);
            isNew = true;
        } else {
            this.levelData.setLevelName(levelName);
        }

        this.dimension.init(this);
        this.chunkSource = this.createChunkSource();
        if (isNew) {
            this.setInitialSpawn();
        }

        this.updateSkyBrightness();
        this.initWeather();
    }

    protected ChunkSource createChunkSource() {
        ChunkStorage chunkStorage = this.levelStorage.createChunkStorage(this.dimension);
        return new ServerChunkCache(this, chunkStorage, this.dimension.createRandomLevelSource());
    }

    protected void setInitialSpawn() {
        this.isFindingSpawn = true;
        int xSpawn = 0;
        byte ySpawn = 64;

        int zSpawn;
        for (zSpawn = 0; !this.dimension.isValidSpawn(xSpawn, zSpawn); zSpawn += this.random.nextInt(64) - this.random.nextInt(64)) {
            xSpawn += this.random.nextInt(64) - this.random.nextInt(64);
        }

        this.levelData.setSpawn(xSpawn, ySpawn, zSpawn);
        this.isFindingSpawn = false;
    }

    public void validateSpawn() {
        if (this.levelData.getYSpawn() <= 0) {
            this.levelData.setYSpawn(64);
        }

        int xSpawn = this.levelData.getXSpawn();

        int zSpawn;
        for (zSpawn = this.levelData.getZSpawn(); this.getTopTile(xSpawn, zSpawn) == 0; zSpawn += this.random.nextInt(8) - this.random.nextInt(8)) {
            xSpawn += this.random.nextInt(8) - this.random.nextInt(8);
        }

        this.levelData.setXSpawn(xSpawn);
        this.levelData.setZSpawn(zSpawn);
    }

    public int getTopTile(int x, int z) {
        int y = 63;

        while (!this.isEmptyTile(x, y + 1, z)) {
            y++;
        }

        return this.getTile(x, y, z);
    }

    public void clearLoadedPlayerData() {
    }

    public void loadPlayer(Player player) {
        try {
            CompoundTag loadedPlayerTag = this.levelData.getLoadedPlayerTag();
            if (loadedPlayerTag != null) {
                player.load(loadedPlayerTag);
                this.levelData.setLoadedPlayerTag(null);
            }

            if (this.chunkSource instanceof ChunkCache) {
                ChunkCache cache = (ChunkCache)this.chunkSource;
                int xt = Mth.floor((int)player.x) >> 4;
                int zt = Mth.floor((int)player.z) >> 4;
                cache.centerOn(xt, zt);
            }

            this.addEntity(player);
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    public void save(boolean force, ProgressListener progressListener) {
        if (this.chunkSource.shouldSave()) {
            if (progressListener != null) {
                progressListener.progressStartNoAbort(I18n.get("menu.savingLevel"));
            }

            this.saveLevelData();
            if (progressListener != null) {
                progressListener.progressStage(I18n.get("menu.savingChunks"));
            }

            this.chunkSource.save(force, progressListener);
        }
    }

    private void saveLevelData() {
        this.checkSession();
        this.levelStorage.saveLevelData(this.levelData, this.players);
        this.savedDataStorage.save();
    }

    public boolean pauseSave(int step) {
        if (!this.chunkSource.shouldSave()) {
            return true;
        }

        if (step == 0) {
            this.saveLevelData();
        }

        return this.chunkSource.save(false, null);
    }

    public int getTile(int x, int y, int z) {
        if (x < -32000000 || z < -32000000 || x >= 32000000 || z > 32000000) {
            return 0;
        } else if (y < 0) {
            return 0;
        } else {
            return y >= 128 ? 0 : this.getChunk(x >> 4, z >> 4).getTile(x & 15, y, z & 15);
        }
    }

    public boolean isEmptyTile(int x, int y, int z) {
        return this.getTile(x, y, z) == 0;
    }

    public boolean hasChunkAt(int x, int y, int z) {
        return y >= 0 && y < 128 ? this.hasChunk(x >> 4, z >> 4) : false;
    }

    public boolean hasChunksAt(int x, int y, int z, int r) {
        return this.hasChunksAt(x - r, y - r, z - r, x + r, y + r, z + r);
    }

    public boolean hasChunksAt(int x0, int y0, int z0, int x1, int y1, int z1) {
        if (y1 >= 0 && y0 < 128) {
            x0 >>= 4;
            y0 >>= 4;
            z0 >>= 4;
            x1 >>= 4;
            y1 >>= 4;
            z1 >>= 4;

            for (int x = x0; x <= x1; x++) {
                for (int z = z0; z <= z1; z++) {
                    if (!this.hasChunk(x, z)) {
                        return false;
                    }
                }
            }

            return true;
        } else {
            return false;
        }
    }

    private boolean hasChunk(int x, int z) {
        return this.chunkSource.hasChunk(x, z);
    }

    public LevelChunk getChunkAt(int x, int z) {
        return this.getChunk(x >> 4, z >> 4);
    }

    public LevelChunk getChunk(int x, int z) {
        return this.chunkSource.getChunk(x, z);
    }

    /**
     * Sets a block and its data with no reaction at all: the neighbours are not told, and neither are the old and new
     * blocks themselves, so it stays exactly as given even where it could not survive. The test harness's 'raw'.
     */
    public boolean setTileAndDataRaw(int x, int y, int z, int tile, int data) {
        if (x < -32000000 || z < -32000000 || x >= 32000000 || z > 32000000 || y < 0 || y >= 128) {
            return false;
        }

        return this.getChunk(x >> 4, z >> 4).setTileAndData(x & 15, y, z & 15, tile, data, false);
    }

    public boolean setTileAndDataNoUpdate(int x, int y, int z, int tile, int data) {
        if (x < -32000000 || z < -32000000 || x >= 32000000 || z > 32000000) {
            return false;
        }

        if (y < 0) {
            return false;
        }

        if (y >= 128) {
            return false;
        }

        LevelChunk c = this.getChunk(x >> 4, z >> 4);
        return c.setTileAndData(x & 15, y, z & 15, tile, data);
    }

    public boolean setTileNoUpdate(int x, int y, int z, int tile) {
        if (x < -32000000 || z < -32000000 || x >= 32000000 || z > 32000000) {
            return false;
        }

        if (y < 0) {
            return false;
        }

        if (y >= 128) {
            return false;
        }

        LevelChunk c = this.getChunk(x >> 4, z >> 4);
        return c.setTile(x & 15, y, z & 15, tile);
    }

    public Material getMaterial(int x, int y, int z) {
        int t = this.getTile(x, y, z);
        return t == 0 ? Material.air : Tile.tiles[t].material;
    }

    public int getData(int x, int y, int z) {
        if (x < -32000000 || z < -32000000 || x >= 32000000 || z > 32000000) {
            return 0;
        }

        if (y < 0) {
            return 0;
        }

        if (y >= 128) {
            return 0;
        }

        LevelChunk c = this.getChunk(x >> 4, z >> 4);
        x &= 15;
        z &= 15;
        return c.getData(x, y, z);
    }

    public void setData(int x, int y, int z, int data) {
        if (this.setDataNoUpdate(x, y, z, data)) {
            int tile = this.getTile(x, y, z);
            if (Tile.sendTileData[tile & 0xFF]) {
                this.tileUpdated(x, y, z, tile);
            } else {
                this.updateNeighborsAt(x, y, z, tile);
            }
        }
    }

    public boolean setDataNoUpdate(int x, int y, int z, int data) {
        if (x < -32000000 || z < -32000000 || x >= 32000000 || z > 32000000) {
            return false;
        }

        if (y < 0) {
            return false;
        }

        if (y >= 128) {
            return false;
        }

        LevelChunk c = this.getChunk(x >> 4, z >> 4);
        x &= 15;
        z &= 15;
        c.setData(x, y, z, data);
        return true;
    }

    public boolean setTile(int x, int y, int z, int tile) {
        if (this.setTileNoUpdate(x, y, z, tile)) {
            this.tileUpdated(x, y, z, tile);
            return true;
        } else {
            return false;
        }
    }

    public boolean setTileAndData(int x, int y, int z, int tile, int data) {
        if (this.setTileAndDataNoUpdate(x, y, z, tile, data)) {
            this.tileUpdated(x, y, z, tile);
            return true;
        } else {
            return false;
        }
    }

    public void sendTileUpdated(int x, int y, int z) {
        for (int i = 0; i < this.listeners.size(); i++) {
            this.listeners.get(i).tileChanged(x, y, z);
        }
    }

    protected void tileUpdated(int x, int y, int z, int tile) {
        this.sendTileUpdated(x, y, z);
        this.updateNeighborsAt(x, y, z, tile);
    }

    public void lightColumnChanged(int x, int z, int y0, int y1) {
        if (y0 > y1) {
            int tmp = y1;
            y1 = y0;
            y0 = tmp;
        }

        this.setTilesDirty(x, y0, z, x, y1, z);
    }

    public void setTileDirty(int x, int y, int z) {
        for (int i = 0; i < this.listeners.size(); i++) {
            this.listeners.get(i).setTilesDirty(x, y, z, x, y, z);
        }
    }

    public void setTilesDirty(int x0, int y0, int z0, int x1, int y1, int z1) {
        for (int i = 0; i < this.listeners.size(); i++) {
            this.listeners.get(i).setTilesDirty(x0, y0, z0, x1, y1, z1);
        }
    }

    public void updateNeighborsAt(int x, int y, int z, int tile) {
        this.neighborChanged(x - 1, y, z, tile);
        this.neighborChanged(x + 1, y, z, tile);
        this.neighborChanged(x, y - 1, z, tile);
        this.neighborChanged(x, y + 1, z, tile);
        this.neighborChanged(x, y, z - 1, tile);
        this.neighborChanged(x, y, z + 1, tile);
    }

    private void neighborChanged(int x, int y, int z, int type) {
        if (!this.noNeighborUpdate && !this.isOnline) {
            Tile tile = Tile.tiles[this.getTile(x, y, z)];
            if (tile != null) {
                tile.neighborChanged(this, x, y, z, type);
            }
        }
    }

    public boolean canSeeSky(int x, int y, int z) {
        return this.getChunk(x >> 4, z >> 4).isSkyLit(x & 15, y, z & 15);
    }

    public int getUndarkenedRawBrightness(int x, int y, int z) {
        if (y < 0) {
            return 0;
        }

        if (y >= 128) {
            y = 127;
        }

        return this.getChunk(x >> 4, z >> 4).getRawBrightness(x & 15, y, z & 15, 0);
    }

    public int getRawBrightness(int x, int y, int z) {
        return this.getRawBrightness(x, y, z, true);
    }

    public int getRawBrightness(int x, int y, int z, boolean propagate) {
        if (x >= -32000000 && z >= -32000000 && x < 32000000 && z <= 32000000) {
            if (propagate) {
                int id = this.getTile(x, y, z);
                if (id == Tile.stoneSlabHalf.id || id == Tile.farmland.id || id == Tile.stairs_stone.id || id == Tile.stairs_wood.id) {
                    int br = this.getRawBrightness(x, y + 1, z, false);
                    int br1 = this.getRawBrightness(x + 1, y, z, false);
                    int br2 = this.getRawBrightness(x - 1, y, z, false);
                    int br3 = this.getRawBrightness(x, y, z + 1, false);
                    int br4 = this.getRawBrightness(x, y, z - 1, false);
                    if (br1 > br) {
                        br = br1;
                    }

                    if (br2 > br) {
                        br = br2;
                    }

                    if (br3 > br) {
                        br = br3;
                    }

                    if (br4 > br) {
                        br = br4;
                    }

                    return br;
                }
            }

            if (y < 0) {
                return 0;
            }

            if (y >= 128) {
                y = 127;
            }

            LevelChunk c = this.getChunk(x >> 4, z >> 4);
            x &= 15;
            z &= 15;
            return c.getRawBrightness(x, y, z, this.skyDarken);
        } else {
            return 15;
        }
    }

    public boolean isSkyLit(int x, int y, int z) {
        if (x < -32000000 || z < -32000000 || x >= 32000000 || z > 32000000) {
            return false;
        }

        if (y < 0) {
            return false;
        }

        if (y >= 128) {
            return true;
        }

        if (!this.hasChunk(x >> 4, z >> 4)) {
            return false;
        }

        LevelChunk c = this.getChunk(x >> 4, z >> 4);
        x &= 15;
        z &= 15;
        return c.isSkyLit(x, y, z);
    }

    public int getHeightmap(int x, int z) {
        if (x >= -32000000 && z >= -32000000 && x < 32000000 && z <= 32000000) {
            if (!this.hasChunk(x >> 4, z >> 4)) {
                return 0;
            }

            LevelChunk c = this.getChunk(x >> 4, z >> 4);
            return c.getHeightmap(x & 15, z & 15);
        } else {
            return 0;
        }
    }

    public void updateLightIfOtherThan(LightLayer layer, int x, int y, int z, int expected) {
        if (!this.dimension.hasCeiling || layer != LightLayer.Sky) {
            if (this.hasChunkAt(x, y, z)) {
                if (layer == LightLayer.Sky) {
                    if (this.isSkyLit(x, y, z)) {
                        expected = 15;
                    }
                } else if (layer == LightLayer.Block) {
                    int t = this.getTile(x, y, z);
                    if (Tile.ownEmission(t) > expected) {
                        expected = Tile.ownEmission(t);
                    }
                }

                if (this.getBrightness(layer, x, y, z) != expected) {
                    this.updateLight(layer, x, y, z, x, y, z);
                }
            }
        }
    }

    public int getBrightness(LightLayer layer, int x, int y, int z) {
        if (y < 0) {
            y = 0;
        }

        if (y >= 128) {
            y = 127;
        }

        if (y >= 0 && y < 128 && x >= -32000000 && z >= -32000000 && x < 32000000 && z <= 32000000) {
            int xc = x >> 4;
            int zc = z >> 4;
            if (!this.hasChunk(xc, zc)) {
                return 0;
            }

            LevelChunk c = this.getChunk(xc, zc);
            return c.getBrightness(layer, x & 15, y, z & 15);
        } else {
            return layer.surrounding;
        }
    }

    public void setBrightness(LightLayer layer, int x, int y, int z, int brightness) {
        if (x >= -32000000 && z >= -32000000 && x < 32000000 && z <= 32000000) {
            if (y >= 0) {
                if (y < 128) {
                    if (this.hasChunk(x >> 4, z >> 4)) {
                        LevelChunk c = this.getChunk(x >> 4, z >> 4);
                        c.setBrightness(layer, x & 15, y, z & 15, brightness);

                        for (int i = 0; i < this.listeners.size(); i++) {
                            this.listeners.get(i).tileChanged(x, y, z);
                        }
                    }
                }
            }
        }
    }

    public float getBrightness(int x, int y, int z, int min) {
        int br = this.getRawBrightness(x, y, z);
        if (br < min) {
            br = min;
        }

        return this.dimension.brightnessRamp[br];
    }

    public float getBrightness(int x, int y, int z) {
        return this.dimension.brightnessRamp[this.getRawBrightness(x, y, z)];
    }

    public int getLightColor(int x, int y, int z, int minBlock) {
        int sky;
        int block;
        if (x < -32000000 || z < -32000000 || x >= 32000000 || z > 32000000) {
            sky = 15;
            block = 15;
        } else if (LightColor.takesNeighbourLight(this.getTile(x, y, z))) {
            sky = Math.max(this.getRenderLight(LightLayer.Sky, x, y + 1, z), this.getRenderLight(LightLayer.Sky, x + 1, y, z));
            sky = Math.max(sky, Math.max(this.getRenderLight(LightLayer.Sky, x - 1, y, z), this.getRenderLight(LightLayer.Sky, x, y, z + 1)));
            sky = Math.max(sky, this.getRenderLight(LightLayer.Sky, x, y, z - 1));
            block = Math.max(this.getRenderLight(LightLayer.Block, x, y + 1, z), this.getRenderLight(LightLayer.Block, x + 1, y, z));
            block = Math.max(block, Math.max(this.getRenderLight(LightLayer.Block, x - 1, y, z), this.getRenderLight(LightLayer.Block, x, y, z + 1)));
            block = Math.max(block, this.getRenderLight(LightLayer.Block, x, y, z - 1));
        } else {
            sky = this.getRenderLight(LightLayer.Sky, x, y, z);
            block = this.getRenderLight(LightLayer.Block, x, y, z);
        }

        return LightColor.pack(sky, Math.max(block, minBlock));
    }

    /** One layer of light at a block as it is drawn: none below the world, and above it the same as at the top. */
    private int getRenderLight(LightLayer layer, int x, int y, int z) {
        if (y < 0) {
            return 0;
        }

        if (y >= 128) {
            y = 127;
        }

        int light = this.getChunk(x >> 4, z >> 4).getBrightness(layer, x & 15, y, z & 15);
        if (layer == LightLayer.Sky && light > 0) {
            LevelChunk.touchedSky = true;
        }

        return light;
    }

    public boolean isDay() {
        return this.skyDarken < 4;
    }

    public HitResult clip(Vec3 a, Vec3 b) {
        return this.clip(a, b, false, false);
    }

    public HitResult clip(Vec3 a, Vec3 b, boolean liquid) {
        return this.clip(a, b, liquid, false);
    }

    public HitResult clip(Vec3 a, Vec3 b, boolean liquid, boolean solidOnly) {
        if (Double.isNaN(a.x) || Double.isNaN(a.y) || Double.isNaN(a.z)) {
            return null;
        }

        if (!Double.isNaN(b.x) && !Double.isNaN(b.y) && !Double.isNaN(b.z)) {
            int xTile1 = Mth.floor(b.x);
            int yTile1 = Mth.floor(b.y);
            int zTile1 = Mth.floor(b.z);
            int xTile0 = Mth.floor(a.x);
            int yTile0 = Mth.floor(a.y);
            int zTile0 = Mth.floor(a.z);
            int maxIterations = this.getTile(xTile0, yTile0, zTile0);
            int data2 = this.getData(xTile0, yTile0, zTile0);
            Tile tt = Tile.tiles[maxIterations];
            if ((!solidOnly || tt == null || tt.getAABB(this, xTile0, yTile0, zTile0) != null) && maxIterations > 0 && tt.mayPick(data2, liquid)) {
                HitResult h = tt.clip(this, xTile0, yTile0, zTile0, a, b);
                if (h != null) {
                    return h;
                }
            }

            maxIterations = 200;

            while (maxIterations-- >= 0) {
                if (Double.isNaN(a.x) || Double.isNaN(a.y) || Double.isNaN(a.z)) {
                    return null;
                }

                if (xTile0 == xTile1 && yTile0 == yTile1 && zTile0 == zTile1) {
                    return null;
                }

                boolean hasX = true;
                boolean hasY = true;
                boolean hasZ = true;
                double xClip = 999.0;
                double yClip = 999.0;
                double zClip = 999.0;
                if (xTile1 > xTile0) {
                    xClip = xTile0 + 1.0;
                } else if (xTile1 < xTile0) {
                    xClip = xTile0 + 0.0;
                } else {
                    hasX = false;
                }

                if (yTile1 > yTile0) {
                    yClip = yTile0 + 1.0;
                } else if (yTile1 < yTile0) {
                    yClip = yTile0 + 0.0;
                } else {
                    hasY = false;
                }

                if (zTile1 > zTile0) {
                    zClip = zTile0 + 1.0;
                } else if (zTile1 < zTile0) {
                    zClip = zTile0 + 0.0;
                } else {
                    hasZ = false;
                }

                double xDist = 999.0;
                double yDist = 999.0;
                double zDist = 999.0;
                double xd = b.x - a.x;
                double yd = b.y - a.y;
                double zd = b.z - a.z;
                if (hasX) {
                    xDist = (xClip - a.x) / xd;
                }

                if (hasY) {
                    yDist = (yClip - a.y) / yd;
                }

                if (hasZ) {
                    zDist = (zClip - a.z) / zd;
                }

                byte face = 0;
                if (xDist < yDist && xDist < zDist) {
                    if (xTile1 > xTile0) {
                        face = 4;
                    } else {
                        face = 5;
                    }

                    a.x = xClip;
                    a.y += yd * xDist;
                    a.z += zd * xDist;
                } else if (yDist < zDist) {
                    if (yTile1 > yTile0) {
                        face = 0;
                    } else {
                        face = 1;
                    }

                    a.x += xd * yDist;
                    a.y = yClip;
                    a.z += zd * yDist;
                } else {
                    if (zTile1 > zTile0) {
                        face = 2;
                    } else {
                        face = 3;
                    }

                    a.x += xd * zDist;
                    a.y += yd * zDist;
                    a.z = zClip;
                }

                Vec3 tPos = Vec3.newTemp(a.x, a.y, a.z);
                xTile0 = (int)(tPos.x = Mth.floor(a.x));
                if (face == 5) {
                    xTile0--;
                    tPos.x++;
                }

                yTile0 = (int)(tPos.y = Mth.floor(a.y));
                if (face == 1) {
                    yTile0--;
                    tPos.y++;
                }

                zTile0 = (int)(tPos.z = Mth.floor(a.z));
                if (face == 3) {
                    zTile0--;
                    tPos.z++;
                }

                int t = this.getTile(xTile0, yTile0, zTile0);
                int data = this.getData(xTile0, yTile0, zTile0);
                Tile tile = Tile.tiles[t];
                if ((!solidOnly || tile == null || tile.getAABB(this, xTile0, yTile0, zTile0) != null) && t > 0 && tile.mayPick(data, liquid)) {
                    HitResult r = tile.clip(this, xTile0, yTile0, zTile0, a, b);
                    if (r != null) {
                        return r;
                    }
                }
            }

            return null;
        } else {
            return null;
        }
    }

    public void playSound(Entity entity, String name, float volume, float pitch) {
        for (int i = 0; i < this.listeners.size(); i++) {
            this.listeners.get(i).playSound(name, entity.x, entity.y - entity.heightOffset, entity.z, volume, pitch);
        }
    }

    public void playSound(double x, double y, double z, String name, float volume, float pitch) {
        for (int i = 0; i < this.listeners.size(); i++) {
            this.listeners.get(i).playSound(name, x, y, z, volume, pitch);
        }
    }

    public void playStreamingMusic(String name, int x, int y, int z) {
        for (int i = 0; i < this.listeners.size(); i++) {
            this.listeners.get(i).playStreamingMusic(name, x, y, z);
        }
    }

    public void addParticle(String id, double x, double y, double z, double xd, double yd, double zd) {
        for (int i = 0; i < this.listeners.size(); i++) {
            this.listeners.get(i).addParticle(id, x, y, z, xd, yd, zd);
        }
    }

    public boolean addLevelEntity(Entity e) {
        this.levelEntities.add(e);
        return true;
    }

    public boolean addEntity(Entity e) {
        int xc = Mth.floor(e.x / 16.0);
        int zc = Mth.floor(e.z / 16.0);
        boolean forced = false;
        if (e instanceof Player) {
            forced = true;
        }

        if (!forced && !this.hasChunk(xc, zc)) {
            return false;
        }

        if (e instanceof Player) {
            Player player = (Player)e;
            this.players.add(player);
            this.updateSleepingPlayerList();
        }

        this.getChunk(xc, zc).addEntity(e);
        this.entities.add(e);
        this.entityAdded(e);
        return true;
    }

    protected void entityAdded(Entity e) {
        for (int i = 0; i < this.listeners.size(); i++) {
            this.listeners.get(i).entityAdded(e);
        }
    }

    protected void entityRemoved(Entity e) {
        for (int j = 0; j < this.listeners.size(); j++) {
            this.listeners.get(j).entityRemoved(e);
        }
    }

    public void removeEntity(Entity e) {
        if (e.rider != null) {
            e.rider.ride(null);
        }

        if (e.riding != null) {
            e.ride(null);
        }

        e.remove();
        if (e instanceof Player) {
            this.players.remove((Player)e);
            this.updateSleepingPlayerList();
        }
    }

    public void addListener(LevelListener listener) {
        this.listeners.add(listener);
    }

    public void removeListener(LevelListener listener) {
        this.listeners.remove(listener);
    }

    public List<AABB> getCubes(Entity source, AABB box) {
        this.boxes.clear();
        int x0 = Mth.floor(box.x0);
        int x1 = Mth.floor(box.x1 + 1.0);
        int y0 = Mth.floor(box.y0);
        int y1 = Mth.floor(box.y1 + 1.0);
        int z0 = Mth.floor(box.z0);
        int z1 = Mth.floor(box.z1 + 1.0);

        for (int x = x0; x < x1; x++) {
            for (int z = z0; z < z1; z++) {
                if (this.hasChunkAt(x, 64, z)) {
                    for (int y = y0 - 1; y < y1; y++) {
                        Tile tile = Tile.tiles[this.getTile(x, y, z)];
                        if (tile != null) {
                            tile.addAABBs(this, x, y, z, box, this.boxes);
                        }
                    }
                }
            }
        }

        double rr = 0.25;
        List entities = this.getEntities(source, box.grow(rr, rr, rr));

        for (int i = 0; i < entities.size(); i++) {
            AABB bb = ((Entity)entities.get(i)).getCollideBox();
            if (bb != null && bb.intersects(box)) {
                this.boxes.add(bb);
            }

            bb = source.getCollideAgainstBox((Entity)entities.get(i));
            if (bb != null && bb.intersects(box)) {
                this.boxes.add(bb);
            }
        }

        return this.boxes;
    }

    public int getSkyDarken(float a) {
        float td = this.getTimeOfDay(a);
        float br = 1.0F - (Mth.cos(td * (float) Math.PI * 2.0F) * 2.0F + 0.5F);
        if (br < 0.0F) {
            br = 0.0F;
        }

        if (br > 1.0F) {
            br = 1.0F;
        }

        br = 1.0F - br;
        br = (float)(br * (1.0 - this.getRainLevel(a) * 5.0F / 16.0));
        br = (float)(br * (1.0 - this.getThunderLevel(a) * 5.0F / 16.0));
        br = 1.0F - br;
        return (int)(br * 11.0F);
    }

    public Vec3 getSkyColor(Entity source, float a) {
        float td = this.getTimeOfDay(a);
        float br = Mth.cos(td * (float) Math.PI * 2.0F) * 2.0F + 0.5F;
        if (br < 0.0F) {
            br = 0.0F;
        }

        if (br > 1.0F) {
            br = 1.0F;
        }

        int x = Mth.floor(source.x);
        int z = Mth.floor(source.z);
        float temp = (float)this.getBiomeSource().getTemperature(x, z);
        int skyColor = this.getBiomeSource().getBiome(x, z).getSkyColor(temp);
        float r = (skyColor >> 16 & 0xFF) / 255.0F;
        float g = (skyColor >> 8 & 0xFF) / 255.0F;
        float b = (skyColor & 0xFF) / 255.0F;
        r *= br;
        g *= br;
        b *= br;
        float rainLevel = this.getRainLevel(a);
        if (rainLevel > 0.0F) {
            float mid = (r * 0.3F + g * 0.59F + b * 0.11F) * 0.6F;
            float ba = 1.0F - rainLevel * 0.75F;
            r = r * ba + mid * (1.0F - ba);
            g = g * ba + mid * (1.0F - ba);
            b = b * ba + mid * (1.0F - ba);
        }

        float thunderLevel = this.getThunderLevel(a);
        if (thunderLevel > 0.0F) {
            float ba = (r * 0.3F + g * 0.59F + b * 0.11F) * 0.2F;
            float ss = 1.0F - thunderLevel * 0.75F;
            r = r * ss + ba * (1.0F - ss);
            g = g * ss + ba * (1.0F - ss);
            b = b * ss + ba * (1.0F - ss);
        }

        if (this.lightningFlash > 0) {
            float ff = this.lightningFlash - a;
            if (ff > 1.0F) {
                ff = 1.0F;
            }

            ff *= 0.45F;
            r = r * (1.0F - ff) + 0.8F * ff;
            g = g * (1.0F - ff) + 0.8F * ff;
            b = b * (1.0F - ff) + 1.0F * ff;
        }

        return Vec3.newTemp(r, g, b);
    }

    public float getTimeOfDay(float a) {
        if (this.fixedDayTime >= 0L) {
            return this.dimension.getTimeOfDay(this.fixedDayTime, 0.0F);
        }

        return this.dimension.getTimeOfDay(this.levelData.getTime(), a * this.dayTimeSpeed);
    }

    public Vec3 getCloudColor(float a) {
        float td = this.getTimeOfDay(a);
        float br = Mth.cos(td * (float) Math.PI * 2.0F) * 2.0F + 0.5F;
        if (br < 0.0F) {
            br = 0.0F;
        }

        if (br > 1.0F) {
            br = 1.0F;
        }

        float r = (float)(this.cloudColor >> 16 & 255L) / 255.0F;
        float g = (float)(this.cloudColor >> 8 & 255L) / 255.0F;
        float b = (float)(this.cloudColor & 255L) / 255.0F;
        float rainLevel = this.getRainLevel(a);
        if (rainLevel > 0.0F) {
            float mid = (r * 0.3F + g * 0.59F + b * 0.11F) * 0.6F;
            float ba = 1.0F - rainLevel * 0.95F;
            r = r * ba + mid * (1.0F - ba);
            g = g * ba + mid * (1.0F - ba);
            b = b * ba + mid * (1.0F - ba);
        }

        r *= br * 0.9F + 0.1F;
        g *= br * 0.9F + 0.1F;
        b *= br * 0.85F + 0.15F;
        float thunderLevel = this.getThunderLevel(a);
        if (thunderLevel > 0.0F) {
            float ba = (r * 0.3F + g * 0.59F + b * 0.11F) * 0.2F;
            float ss = 1.0F - thunderLevel * 0.95F;
            r = r * ss + ba * (1.0F - ss);
            g = g * ss + ba * (1.0F - ss);
            b = b * ss + ba * (1.0F - ss);
        }

        return Vec3.newTemp(r, g, b);
    }

    public Vec3 getFogColor(float a) {
        float td = this.getTimeOfDay(a);
        return this.dimension.getFogColor(td, a);
    }

    public int getTopSolidBlock(int x, int z) {
        LevelChunk levelChunk = this.getChunkAt(x, z);
        int y = 127;
        x &= 15;
        z &= 15;

        while (y > 0) {
            int t = levelChunk.getTile(x, y, z);
            Material material = t == 0 ? Material.air : Tile.tiles[t].material;
            if (material.blocksMotion() || material.isLiquid()) {
                return y + 1;
            }

            y--;
        }

        return -1;
    }

    public float getStarBrightness(float a) {
        float td = this.getTimeOfDay(a);
        float br = 1.0F - (Mth.cos(td * (float) Math.PI * 2.0F) * 2.0F + 0.75F);
        if (br < 0.0F) {
            br = 0.0F;
        }

        if (br > 1.0F) {
            br = 1.0F;
        }

        return br * br * 0.5F;
    }

    public void addToTickNextTick(int x, int y, int z, int tileId, int tickDelay) {
        TickNextTickData td = new TickNextTickData(x, y, z, tileId);
        byte r = 8;
        if (this.instaTick) {
            if (this.hasChunksAt(td.x - r, td.y - r, td.z - r, td.x + r, td.y + r, td.z + r)) {
                int id = this.getTile(td.x, td.y, td.z);
                if (id == td.tileId && id > 0) {
                    Tile.tiles[id].tick(this, td.x, td.y, td.z, this.random);
                }
            }
        } else {
            if (this.hasChunksAt(x - r, y - r, z - r, x + r, y + r, z + r)) {
                if (tileId > 0) {
                    td.delay(tickDelay + this.getTickTime());
                }

                if (!this.tickNextTickSet.contains(td)) {
                    this.tickNextTickSet.add(td);
                    this.tickNextTickList.add(td);
                }
            }
        }
    }

    public void tickEntities() {
        for (int i = 0; i < this.levelEntities.size(); i++) {
            Entity e = this.levelEntities.get(i);
            e.tick();
            if (e.removed) {
                this.levelEntities.remove(i--);
            }
        }

        this.entities.removeAll(this.entitiesToRemove);

        for (int i = 0; i < this.entitiesToRemove.size(); i++) {
            Entity e = this.entitiesToRemove.get(i);
            int xc = e.xChunk;
            int zc = e.zChunk;
            if (e.inChunk && this.hasChunk(xc, zc)) {
                this.getChunk(xc, zc).removeEntity(e);
            }
        }

        for (int i = 0; i < this.entitiesToRemove.size(); i++) {
            this.entityRemoved(this.entitiesToRemove.get(i));
        }

        this.entitiesToRemove.clear();

        for (int i = 0; i < this.entities.size(); i++) {
            Entity e = this.entities.get(i);
            if (e.riding != null) {
                if (!e.riding.removed && e.riding.rider == e) {
                    continue;
                }

                e.riding.rider = null;
                e.riding = null;
            }

            if (!e.removed) {
                this.tick(e);
            }

            if (e.removed) {
                int x = e.xChunk;
                int z = e.zChunk;
                if (e.inChunk && this.hasChunk(x, z)) {
                    this.getChunk(x, z).removeEntity(e);
                }

                this.entities.remove(i--);
                this.entityRemoved(e);
            }
        }

        this.updatingTileEntities = true;
        Iterator it = this.tileEntityList.iterator();

        while (it.hasNext()) {
            TileEntity te = (TileEntity)it.next();
            if (!te.isRemoved()) {
                te.tick();
            }

            if (te.isRemoved()) {
                it.remove();
                LevelChunk lc = this.getChunk(te.x >> 4, te.z >> 4);
                if (lc != null) {
                    lc.removeTileEntity(te.x & 15, te.y, te.z & 15);
                }
            }
        }

        this.updatingTileEntities = false;
        if (!this.pendingTileEntities.isEmpty()) {
            for (TileEntity te : this.pendingTileEntities) {
                if (!te.isRemoved()) {
                    if (!this.tileEntityList.contains(te)) {
                        this.tileEntityList.add(te);
                    }

                    LevelChunk chunk = this.getChunk(te.x >> 4, te.z >> 4);
                    if (chunk != null) {
                        chunk.setTileEntity(te.x & 15, te.y, te.z & 15, te);
                    }

                    this.sendTileUpdated(te.x, te.y, te.z);
                }
            }

            this.pendingTileEntities.clear();
        }
    }

    public void addTileEntities(Collection collection) {
        if (this.updatingTileEntities) {
            this.pendingTileEntities.addAll(collection);
        } else {
            this.tileEntityList.addAll(collection);
        }
    }

    public void tick(Entity e) {
        this.tick(e, true);
    }

    public void tick(Entity e, boolean actual) {
        int xc = Mth.floor(e.x);
        int zc = Mth.floor(e.z);
        byte r = 32;
        if (!actual || this.hasChunksAt(xc - r, 0, zc - r, xc + r, 128, zc + r)) {
            e.xOld = e.x;
            e.yOld = e.y;
            e.zOld = e.z;
            e.yRotO = e.yRot;
            e.xRotO = e.xRot;
            if (actual && e.inChunk) {
                if (e.riding != null) {
                    e.rideTick();
                } else {
                    e.tick();
                }
            }

            if (Double.isNaN(e.x) || Double.isInfinite(e.x)) {
                e.x = e.xOld;
            }

            if (Double.isNaN(e.y) || Double.isInfinite(e.y)) {
                e.y = e.yOld;
            }

            if (Double.isNaN(e.z) || Double.isInfinite(e.z)) {
                e.z = e.zOld;
            }

            if (Double.isNaN(e.xRot) || Double.isInfinite(e.xRot)) {
                e.xRot = e.xRotO;
            }

            if (Double.isNaN(e.yRot) || Double.isInfinite(e.yRot)) {
                e.yRot = e.yRotO;
            }

            int xcn = Mth.floor(e.x / 16.0);
            int ycn = Mth.floor(e.y / 16.0);
            int zcn = Mth.floor(e.z / 16.0);
            if (!e.inChunk || e.xChunk != xcn || e.yChunk != ycn || e.zChunk != zcn) {
                if (e.inChunk && this.hasChunk(e.xChunk, e.zChunk)) {
                    this.getChunk(e.xChunk, e.zChunk).removeEntity(e, e.yChunk);
                }

                if (this.hasChunk(xcn, zcn)) {
                    e.inChunk = true;
                    this.getChunk(xcn, zcn).addEntity(e);
                } else {
                    e.inChunk = false;
                }
            }

            if (actual && e.inChunk && e.rider != null) {
                if (!e.rider.removed && e.rider.riding == e) {
                    this.tick(e.rider);
                } else {
                    e.rider.riding = null;
                    e.rider = null;
                }
            }
        }
    }

    public boolean isUnobstructed(AABB aabb) {
        List entities = this.getEntities(null, aabb);

        for (int i = 0; i < entities.size(); i++) {
            Entity e = (Entity)entities.get(i);
            if (!e.removed && e.blocksBuilding) {
                return false;
            }
        }

        return true;
    }

    public boolean containsAnyLiquid(AABB box) {
        int x0 = Mth.floor(box.x0);
        int x1 = Mth.floor(box.x1 + 1.0);
        int y0 = Mth.floor(box.y0);
        int y1 = Mth.floor(box.y1 + 1.0);
        int z0 = Mth.floor(box.z0);
        int z1 = Mth.floor(box.z1 + 1.0);
        if (box.x0 < 0.0) {
            x0--;
        }

        if (box.y0 < 0.0) {
            y0--;
        }

        if (box.z0 < 0.0) {
            z0--;
        }

        for (int x = x0; x < x1; x++) {
            for (int y = y0; y < y1; y++) {
                for (int z = z0; z < z1; z++) {
                    Tile tile = Tile.tiles[this.getTile(x, y, z)];
                    if (tile != null && tile.material.isLiquid()) {
                        return true;
                    }
                }
            }
        }

        return false;
    }

    public boolean containsFireTile(AABB box) {
        int x0 = Mth.floor(box.x0);
        int x1 = Mth.floor(box.x1 + 1.0);
        int y0 = Mth.floor(box.y0);
        int y1 = Mth.floor(box.y1 + 1.0);
        int z0 = Mth.floor(box.z0);
        int z1 = Mth.floor(box.z1 + 1.0);
        if (this.hasChunksAt(x0, y0, z0, x1, y1, z1)) {
            for (int x = x0; x < x1; x++) {
                for (int y = y0; y < y1; y++) {
                    for (int z = z0; z < z1; z++) {
                        int t = this.getTile(x, y, z);
                        if (t == Tile.fire.id || t == Tile.lava.id || t == Tile.calmLava.id) {
                            return true;
                        }
                    }
                }
            }
        }

        return false;
    }

    public boolean checkAndHandleWater(AABB box, Material material, Entity e) {
        int x0 = Mth.floor(box.x0);
        int x1 = Mth.floor(box.x1 + 1.0);
        int y0 = Mth.floor(box.y0);
        int y1 = Mth.floor(box.y1 + 1.0);
        int z0 = Mth.floor(box.z0);
        int z1 = Mth.floor(box.z1 + 1.0);
        if (!this.hasChunksAt(x0, y0, z0, x1, y1, z1)) {
            return false;
        }

        boolean ok = false;
        Vec3 current = Vec3.newTemp(0.0, 0.0, 0.0);

        for (int x = x0; x < x1; x++) {
            for (int y = y0; y < y1; y++) {
                for (int z = z0; z < z1; z++) {
                    Tile tile = Tile.tiles[this.getTile(x, y, z)];
                    if (tile != null && tile.material == material) {
                        double yt0 = y + 1 - LiquidTile.getHeight(this.getData(x, y, z));
                        if (y1 >= yt0) {
                            ok = true;
                            tile.handleEntityInside(this, x, y, z, e, current);
                        }
                    }
                }
            }
        }

        if (current.length() > 0.0) {
            current = current.normalize();
            double pow = 0.014;
            e.xd = e.xd + current.x * pow;
            e.yd = e.yd + current.y * pow;
            e.zd = e.zd + current.z * pow;
        }

        return ok;
    }

    public boolean containsMaterial(AABB box, Material material) {
        int x0 = Mth.floor(box.x0);
        int x1 = Mth.floor(box.x1 + 1.0);
        int y0 = Mth.floor(box.y0);
        int y1 = Mth.floor(box.y1 + 1.0);
        int z0 = Mth.floor(box.z0);
        int z1 = Mth.floor(box.z1 + 1.0);

        for (int x = x0; x < x1; x++) {
            for (int y = y0; y < y1; y++) {
                for (int z = z0; z < z1; z++) {
                    Tile tile = Tile.tiles[this.getTile(x, y, z)];
                    if (tile != null && tile.material == material) {
                        return true;
                    }
                }
            }
        }

        return false;
    }

    public boolean containsLiquid(AABB box, Material material) {
        int x0 = Mth.floor(box.x0);
        int x1 = Mth.floor(box.x1 + 1.0);
        int y0 = Mth.floor(box.y0);
        int y1 = Mth.floor(box.y1 + 1.0);
        int z0 = Mth.floor(box.z0);
        int z1 = Mth.floor(box.z1 + 1.0);

        for (int x = x0; x < x1; x++) {
            for (int y = y0; y < y1; y++) {
                for (int z = z0; z < z1; z++) {
                    Tile tile = Tile.tiles[this.getTile(x, y, z)];
                    if (tile != null && tile.material == material) {
                        int data = this.getData(x, y, z);
                        double yh1 = y + 1;
                        if (data < 8) {
                            yh1 = y + 1 - data / 8.0;
                        }

                        if (yh1 >= box.y0) {
                            return true;
                        }
                    }
                }
            }
        }

        return false;
    }

    public Explosion explode(Entity source, double x, double y, double z, float r) {
        return this.explode(source, x, y, z, r, false);
    }

    public Explosion explode(Entity source, double x, double y, double z, float r, boolean fire) {
        Explosion explosion = new Explosion(this, source, x, y, z, r);
        explosion.fire = fire;
        explosion.explode();
        explosion.addParticles(true);
        return explosion;
    }

    public float getSeenPercent(Vec3 center, AABB bb) {
        double xs = 1.0 / ((bb.x1 - bb.x0) * 2.0 + 1.0);
        double ys = 1.0 / ((bb.y1 - bb.y0) * 2.0 + 1.0);
        double zs = 1.0 / ((bb.z1 - bb.z0) * 2.0 + 1.0);
        int hits = 0;
        int count = 0;

        for (float xx = 0.0F; xx <= 1.0F; xx = (float)(xx + xs)) {
            for (float yy = 0.0F; yy <= 1.0F; yy = (float)(yy + ys)) {
                for (float zz = 0.0F; zz <= 1.0F; zz = (float)(zz + zs)) {
                    double x = bb.x0 + (bb.x1 - bb.x0) * xx;
                    double y = bb.y0 + (bb.y1 - bb.y0) * yy;
                    double z = bb.z0 + (bb.z1 - bb.z0) * zz;
                    if (this.clip(Vec3.newTemp(x, y, z), center) == null) {
                        hits++;
                    }

                    count++;
                }
            }
        }

        return (float)hits / count;
    }

    public void extinguishFire(Player source, int x, int y, int z, int face) {
        if (face == 0) {
            y--;
        }

        if (face == 1) {
            y++;
        }

        if (face == 2) {
            z--;
        }

        if (face == 3) {
            z++;
        }

        if (face == 4) {
            x--;
        }

        if (face == 5) {
            x++;
        }

        if (this.getTile(x, y, z) == Tile.fire.id) {
            this.levelEvent(source, 1004, x, y, z, 0);
            this.setTile(x, y, z, 0);
        }
    }

    public Entity findSubclassOf(Class<? extends Entity> e) {
        return null;
    }

    public String gatherStats() {
        return "All: " + this.entities.size();
    }

    public String gatherChunkSourceStats() {
        return this.chunkSource.gatherStats();
    }

    public TileEntity getTileEntity(int x, int y, int z) {
        LevelChunk lc = this.getChunk(x >> 4, z >> 4);
        return lc != null ? lc.getTileEntity(x & 15, y, z & 15) : null;
    }

    public void setTileEntity(int x, int y, int z, TileEntity tileEntity) {
        if (!tileEntity.isRemoved()) {
            if (this.updatingTileEntities) {
                tileEntity.x = x;
                tileEntity.y = y;
                tileEntity.z = z;
                this.pendingTileEntities.add(tileEntity);
            } else {
                this.tileEntityList.add(tileEntity);
                LevelChunk lc = this.getChunk(x >> 4, z >> 4);
                if (lc != null) {
                    lc.setTileEntity(x & 15, y, z & 15, tileEntity);
                }
            }
        }
    }

    public void removeTileEntity(int x, int y, int z) {
        TileEntity te = this.getTileEntity(x, y, z);
        if (te != null && this.updatingTileEntities) {
            te.setRemoved();
        } else {
            if (te != null) {
                this.tileEntityList.remove(te);
            }

            LevelChunk lc = this.getChunk(x >> 4, z >> 4);
            if (lc != null) {
                lc.removeTileEntity(x & 15, y, z & 15);
            }
        }
    }

    public boolean isSolidRenderTile(int x, int y, int z) {
        Tile tile = Tile.tiles[this.getTile(x, y, z)];
        return tile == null ? false : tile.isSolidRender();
    }

    public boolean isSolidTile(int x, int y, int z) {
        Tile tile = Tile.tiles[this.getTile(x, y, z)];
        return tile == null ? false : tile.material.isSolidBlocking() && tile.isCubeShaped();
    }

    public void forceSave(ProgressListener progressListener) {
        this.save(true, progressListener);
    }

    /** Light updates queued but not yet applied. */
    public int getPendingLightUpdates() {
        return this.lightUpdates.size();
    }

    public boolean updateLights() {
        if (this.maxRecurse >= 50) {
            return false;
        }

        this.maxRecurse++;

        try {
            int max = 500;

            while (this.lightUpdates.size() > 0) {
                if (--max <= 0) {
                    return true;
                }

                this.lightUpdates.remove(this.lightUpdates.size() - 1).update(this);
            }

            return false;
        } finally {
            this.maxRecurse--;
        }
    }

    public void updateLight(LightLayer layer, int x0, int y0, int z0, int x1, int y1, int z1) {
        this.updateLight(layer, x0, y0, z0, x1, y1, z1, true);
    }

    public void updateLight(LightLayer layer, int x0, int y0, int z0, int x1, int y1, int z1, boolean join) {
        if (!this.dimension.hasCeiling || layer != LightLayer.Sky) {
            maxLoop++;

            try {
                if (maxLoop != 50) {
                    int xm = (x1 + x0) / 2;
                    int zm = (z1 + z0) / 2;
                    if (this.hasChunkAt(xm, 64, zm)) {
                        if (!this.getChunkAt(xm, zm).isEmpty()) {
                            int count = this.lightUpdates.size();
                            if (join) {
                                int toCheck = 5;
                                if (toCheck > count) {
                                    toCheck = count;
                                }

                                for (int i = 0; i < toCheck; i++) {
                                    LightUpdate last = this.lightUpdates.get(this.lightUpdates.size() - i - 1);
                                    if (last.layer == layer && last.expandToContain(x0, y0, z0, x1, y1, z1)) {
                                        return;
                                    }
                                }
                            }

                            this.lightUpdates.add(new LightUpdate(layer, x0, y0, z0, x1, y1, z1));
                            int max = 1000000;
                            if (this.lightUpdates.size() > 1000000) {
                                System.out.println("More than " + max + " updates, aborting lighting updates");
                                this.lightUpdates.clear();
                            }
                        }
                    }
                }
            } finally {
                maxLoop--;
            }
        }
    }

    public void updateSkyBrightness() {
        int newDark = this.getSkyDarken(1.0F);
        if (newDark != this.skyDarken) {
            this.skyDarken = newDark;
        }
    }

    public void setSpawnSettings(boolean spawnEnemies, boolean spawnFriendlies) {
        this.spawnEnemies = spawnEnemies;
        this.spawnFriendlies = spawnFriendlies;
    }

    public void tick() {
        this.tickWeather();
        if (this.allPlayersSleeping()) {
            boolean spawned = false;
            if (this.spawnEnemies && this.difficulty >= 1) {
                spawned = MobSpawner.spawnNearSleepers(this, this.players);
            }

            if (!spawned) {
                long newTime = this.levelData.getTime() + 24000L;
                this.levelData.setTime(newTime - newTime % 24000L);
                this.awakenAllPlayers();
            }
        }

        MobSpawner.tick(this, this.spawnEnemies, this.spawnFriendlies);
        this.chunkSource.tick();
        this.updateSkyDarken();

        if (++this.ticksSinceSave >= this.saveInterval) {
            this.ticksSinceSave = 0;
            this.save(false, null);
        }

        this.levelData.setTime(this.levelData.getTime() + this.dayTimeSpeed);
        this.skippedTicks += this.dayTimeSpeed - 1;
        this.tickPendingTicks(false);
        this.tickTiles();
    }

    /** Recomputes how dark the sky makes things from the time and weather, re-lighting the view if it changed. */
    public void updateSkyDarken() {
        int newDark = this.getSkyDarken(1.0F);
        if (newDark != this.skyDarken) {
            this.skyDarken = newDark;

            for (int i = 0; i < this.listeners.size(); i++) {
                this.listeners.get(i).skyColorChanged();
            }
        }
    }

    private void initWeather() {
        if (this.levelData.isRaining()) {
            this.rainLevel = 1.0F;
            if (this.levelData.isThundering()) {
                this.thunderLevel = 1.0F;
            }
        }
    }

    protected void tickWeather() {
        if (!this.dimension.hasCeiling) {
            if (this.lightningTime > 0) {
                this.lightningTime--;
            }

            int thunderTime = this.levelData.getThunderTime();
            if (thunderTime <= 0) {
                if (this.levelData.isThundering()) {
                    this.levelData.setThunderTime(this.random.nextInt(12000) + 3600);
                } else {
                    this.levelData.setThunderTime(this.random.nextInt(168000) + 12000);
                }
            } else {
                this.levelData.setThunderTime(--thunderTime);
                if (thunderTime <= 0) {
                    this.levelData.setThundering(!this.levelData.isThundering());
                }
            }

            int rainTime = this.levelData.getRainTime();
            if (rainTime <= 0) {
                if (this.levelData.isRaining()) {
                    this.levelData.setRainTime(this.random.nextInt(12000) + 12000);
                } else {
                    this.levelData.setRainTime(this.random.nextInt(168000) + 12000);
                }
            } else {
                this.levelData.setRainTime(--rainTime);
                if (rainTime <= 0) {
                    this.levelData.setRaining(!this.levelData.isRaining());
                }
            }

            this.oRainLevel = this.rainLevel;
            if (this.levelData.isRaining()) {
                this.rainLevel = (float)(this.rainLevel + 0.01);
            } else {
                this.rainLevel = (float)(this.rainLevel - 0.01);
            }

            if (this.rainLevel < 0.0F) {
                this.rainLevel = 0.0F;
            }

            if (this.rainLevel > 1.0F) {
                this.rainLevel = 1.0F;
            }

            this.oThunderLevel = this.thunderLevel;
            if (this.levelData.isThundering()) {
                this.thunderLevel = (float)(this.thunderLevel + 0.01);
            } else {
                this.thunderLevel = (float)(this.thunderLevel - 0.01);
            }

            if (this.thunderLevel < 0.0F) {
                this.thunderLevel = 0.0F;
            }

            if (this.thunderLevel > 1.0F) {
                this.thunderLevel = 1.0F;
            }
        }
    }

    private void endWeather() {
        this.levelData.setRainTime(0);
        this.levelData.setRaining(false);
        this.levelData.setThunderTime(0);
        this.levelData.setThundering(false);
    }

    protected void tickTiles() {
        this.chunksToPoll.clear();

        for (int i = 0; i < this.players.size(); i++) {
            Player player = this.players.get(i);
            int xx = Mth.floor(player.x / 16.0);
            int zz = Mth.floor(player.z / 16.0);
            byte r = 9;

            for (int j = -r; j <= r; j++) {
                for (int k = -r; k <= r; k++) {
                    this.chunksToPoll.add(new ChunkPos(j + xx, k + zz));
                }
            }
        }

        if (this.delayUntilNextMoodSound > 0) {
            this.delayUntilNextMoodSound--;
        }

        for (ChunkPos cp : this.chunksToPoll) {
            int xo = cp.x * 16;
            int zo = cp.z * 16;
            LevelChunk chunk = this.getChunk(cp.x, cp.z);
            if (this.delayUntilNextMoodSound == 0) {
                this.randValue = this.randValue * 3 + 1013904223;
                int val = this.randValue >> 2;
                int x = val & 15;
                int z = val >> 8 & 15;
                int y = val >> 16 & 127;
                int tile = chunk.getTile(x, y, z);
                x += xo;
                z += zo;
                if (tile == 0 && this.getUndarkenedRawBrightness(x, y, z) <= this.random.nextInt(8) && this.getBrightness(LightLayer.Sky, x, y, z) <= 0) {
                    Player player = this.getNearestPlayer(x + 0.5, y + 0.5, z + 0.5, 8.0);
                    if (player != null && player.distanceToSqr(x + 0.5, y + 0.5, z + 0.5) > 4.0) {
                        this.playSound(x + 0.5, y + 0.5, z + 0.5, "ambient.cave.cave", 0.7F, 0.8F + this.random.nextFloat() * 0.2F);
                        this.delayUntilNextMoodSound = this.random.nextInt(12000) + 6000;
                    }
                }
            }

            if (this.random.nextInt(100000) == 0 && this.isRaining() && this.isThundering()) {
                this.randValue = this.randValue * 3 + 1013904223;
                int val = this.randValue >> 2;
                int x = xo + (val & 15);
                int z = zo + (val >> 8 & 15);
                int yt = this.getTopSolidBlock(x, z);
                if (this.isRainingOn(x, yt, z)) {
                    this.addLevelEntity(new Lightning(this, x, yt, z));
                    this.lightningTime = 2;
                }
            }

            if (this.random.nextInt(16) == 0) {
                this.randValue = this.randValue * 3 + 1013904223;
                int val = this.randValue >> 2;
                int x = val & 15;
                int z = val >> 8 & 15;
                int y = this.getTopSolidBlock(x + xo, z + zo);
                if (this.getBiomeSource().getBiome(x + xo, z + zo).isSnowCovered() && y >= 0 && y < 128 && chunk.getBrightness(LightLayer.Block, x, y, z) < 10) {
                    int tile = chunk.getTile(x, y - 1, z);
                    int tile2 = chunk.getTile(x, y, z);
                    if (this.isRaining()
                        && tile2 == 0
                        && Tile.topSnow.mayPlace(this, x + xo, y, z + zo)
                        && tile != 0
                        && tile != Tile.ice.id
                        && Tile.tiles[tile].material.blocksMotion()) {
                        this.setTile(x + xo, y, z + zo, Tile.topSnow.id);
                    }

                    if (tile == Tile.calmWater.id && chunk.getData(x, y - 1, z) == 0) {
                        this.setTile(x + xo, y - 1, z + zo, Tile.ice.id);
                    }
                }
            }

            for (int i = 0; i < 80; i++) {
                this.randValue = this.randValue * 3 + 1013904223;
                int val = this.randValue >> 2;
                int x = val & 15;
                int z = val >> 8 & 15;
                int y = val >> 16 & 127;
                int tile = chunk.blocks[x << 11 | z << 7 | y] & 255;
                if (Tile.shouldTick[tile]) {
                    Tile.tiles[tile].tick(this, x + xo, y, z + zo, this.random);
                }
            }
        }
    }

    public boolean tickPendingTicks(boolean force) {
        int count = this.tickNextTickList.size();
        if (count != this.tickNextTickSet.size()) {
            throw new IllegalStateException("TickNextTick list out of synch");
        }

        if (count > 1000) {
            count = 1000;
        }

        for (int i = 0; i < count; i++) {
            TickNextTickData td = this.tickNextTickList.first();
            if (!force && td.delay > this.getTickTime()) {
                break;
            }

            this.tickNextTickList.remove(td);
            this.tickNextTickSet.remove(td);
            byte r = 8;
            if (this.hasChunksAt(td.x - r, td.y - r, td.z - r, td.x + r, td.y + r, td.z + r)) {
                int id = this.getTile(td.x, td.y, td.z);
                if (id == td.tileId && id > 0) {
                    Tile.tiles[id].tick(this, td.x, td.y, td.z, this.random);
                }
            }
        }

        return this.tickNextTickList.size() != 0;
    }

    public void animateTick(int xt, int yt, int zt) {
        byte r = 16;
        Random animateRandom = new Random();

        for (int i = 0; i < 1000; i++) {
            int x = xt + this.random.nextInt(r) - this.random.nextInt(r);
            int y = yt + this.random.nextInt(r) - this.random.nextInt(r);
            int z = zt + this.random.nextInt(r) - this.random.nextInt(r);
            int t = this.getTile(x, y, z);
            if (t > 0) {
                Tile.tiles[t].animateTick(this, x, y, z, animateRandom);
            }
        }
    }

    public List<Entity> getEntities(Entity except, AABB bb) {
        this.es.clear();
        int xc0 = Mth.floor((bb.x0 - 2.0) / 16.0);
        int xc1 = Mth.floor((bb.x1 + 2.0) / 16.0);
        int zc0 = Mth.floor((bb.z0 - 2.0) / 16.0);
        int zc1 = Mth.floor((bb.z1 + 2.0) / 16.0);

        for (int xc = xc0; xc <= xc1; xc++) {
            for (int zc = zc0; zc <= zc1; zc++) {
                if (this.hasChunk(xc, zc)) {
                    this.getChunk(xc, zc).getEntities(except, bb, this.es);
                }
            }
        }

        return this.es;
    }

    public List<Entity> getEntitiesOfClass(Class<? extends Entity> except, AABB bb) {
        int xc0 = Mth.floor((bb.x0 - 2.0) / 16.0);
        int xc1 = Mth.floor((bb.x1 + 2.0) / 16.0);
        int zc0 = Mth.floor((bb.z0 - 2.0) / 16.0);
        int zc1 = Mth.floor((bb.z1 + 2.0) / 16.0);
        ArrayList list = new ArrayList();

        for (int xc = xc0; xc <= xc1; xc++) {
            for (int zc = zc0; zc <= zc1; zc++) {
                if (this.hasChunk(xc, zc)) {
                    this.getChunk(xc, zc).getEntitiesOfClass(except, bb, list);
                }
            }
        }

        return list;
    }

    public List<Entity> getAllEntities() {
        return this.entities;
    }

    public void tileEntityChanged(int x, int y, int z, TileEntity te) {
        if (this.hasChunkAt(x, y, z)) {
            this.getChunkAt(x, z).markUnsaved();
        }

        for (int i = 0; i < this.listeners.size(); i++) {
            this.listeners.get(i).tileEntityChanged(x, y, z, te);
        }
    }

    public int countInstanceOf(Class<?> e) {
        int count = 0;

        for (int i = 0; i < this.entities.size(); i++) {
            Entity e2 = this.entities.get(i);
            if (e.isAssignableFrom(e2.getClass())) {
                count++;
            }
        }

        return count;
    }

    public void addEntities(List<Entity> entities) {
        this.entities.addAll(entities);

        for (int i = 0; i < entities.size(); i++) {
            this.entityAdded(entities.get(i));
        }
    }

    public void removeEntities(List<Entity> entities) {
        this.entitiesToRemove.addAll(entities);
    }

    public void prepare() {
        while (this.chunkSource.tick()) {
        }
    }

    public boolean mayPlace(int tileId, int x, int y, int z, boolean ignoreEntities, int face) {
        int targetType = this.getTile(x, y, z);
        Tile targetTile = Tile.tiles[targetType];
        Tile tile = Tile.tiles[tileId];
        AABB aabb = tile.getAABB(this, x, y, z);
        if (ignoreEntities) {
            aabb = null;
        }

        if (aabb != null && !this.isUnobstructed(aabb)) {
            return false;
        }

        if (targetTile == Tile.water
            || targetTile == Tile.calmWater
            || targetTile == Tile.lava
            || targetTile == Tile.calmLava
            || targetTile == Tile.fire
            || targetTile == Tile.topSnow) {
            targetTile = null;
        }

        return tileId > 0 && targetTile == null && tile.mayPlace(this, x, y, z, face);
    }

    public Path findPath(Entity from, Entity to, float maxDist) {
        int x = Mth.floor(from.x);
        int y = Mth.floor(from.y);
        int z = Mth.floor(from.z);
        int r = (int)(maxDist + 16.0F);
        int x1 = x - r;
        int y1 = y - r;
        int z1 = z - r;
        int x2 = x + r;
        int y2 = y + r;
        int z2 = z + r;
        Region region = new Region(this, x1, y1, z1, x2, y2, z2);
        return new PathFinder(region).findPath(from, to, maxDist);
    }

    public Path findPath(Entity from, int xBest, int yBest, int zBest, float maxDist) {
        int x = Mth.floor(from.x);
        int y = Mth.floor(from.y);
        int z = Mth.floor(from.z);
        int r = (int)(maxDist + 8.0F);
        int x1 = x - r;
        int y1 = y - r;
        int z1 = z - r;
        int x2 = x + r;
        int y2 = y + r;
        int z2 = z + r;
        Region region = new Region(this, x1, y1, z1, x2, y2, z2);
        return new PathFinder(region).findPath(from, xBest, yBest, zBest, maxDist);
    }

    public boolean getDirectSignal(int x, int y, int z, int dir) {
        int t = this.getTile(x, y, z);
        return t == 0 ? false : Tile.tiles[t].getDirectSignal(this, x, y, z, dir);
    }

    public boolean hasDirectSignal(int x, int y, int z) {
        if (this.getDirectSignal(x, y - 1, z, 0)) {
            return true;
        } else if (this.getDirectSignal(x, y + 1, z, 1)) {
            return true;
        } else if (this.getDirectSignal(x, y, z - 1, 2)) {
            return true;
        } else if (this.getDirectSignal(x, y, z + 1, 3)) {
            return true;
        } else {
            return this.getDirectSignal(x - 1, y, z, 4) ? true : this.getDirectSignal(x + 1, y, z, 5);
        }
    }

    public boolean getSignal(int x, int y, int z, int dir) {
        if (this.isSolidTile(x, y, z)) {
            return this.hasDirectSignal(x, y, z);
        }

        int t = this.getTile(x, y, z);
        return t == 0 ? false : Tile.tiles[t].getSignal(this, x, y, z, dir);
    }

    public boolean hasNeighborSignal(int x, int y, int z) {
        if (this.getSignal(x, y - 1, z, 0)) {
            return true;
        } else if (this.getSignal(x, y + 1, z, 1)) {
            return true;
        } else if (this.getSignal(x, y, z - 1, 2)) {
            return true;
        } else if (this.getSignal(x, y, z + 1, 3)) {
            return true;
        } else {
            return this.getSignal(x - 1, y, z, 4) ? true : this.getSignal(x + 1, y, z, 5);
        }
    }

    public Player getNearestPlayer(Entity source, double maxDist) {
        return this.getNearestPlayer(source.x, source.y, source.z, maxDist);
    }

    public Player getNearestPlayer(double x, double y, double z, double maxDist) {
        double best = -1.0;
        Player result = null;

        for (int i = 0; i < this.players.size(); i++) {
            Player p = this.players.get(i);
            double dist = p.distanceToSqr(x, y, z);
            if ((maxDist < 0.0 || dist < maxDist * maxDist) && (best == -1.0 || dist < best)) {
                best = dist;
                result = p;
            }
        }

        return result;
    }

    public Player getPlayer(String name) {
        for (int i = 0; i < this.players.size(); i++) {
            if (name.equals(this.players.get(i).name)) {
                return this.players.get(i);
            }
        }

        return null;
    }

    public void setBlocksAndData(int x, int y, int z, int xs, int ys, int zs, byte[] data) {
        int xc0 = x >> 4;
        int zc0 = z >> 4;
        int xc1 = x + xs - 1 >> 4;
        int zc1 = z + zs - 1 >> 4;
        int p = 0;
        int y0 = y;
        int y1 = y + ys;
        if (y0 < 0) {
            y0 = 0;
        }

        if (y1 > 128) {
            y1 = 128;
        }

        for (int i = xc0; i <= xc1; i++) {
            int x0 = x - i * 16;
            int x1 = x + xs - i * 16;
            if (x0 < 0) {
                x0 = 0;
            }

            if (x1 > 16) {
                x1 = 16;
            }

            for (int j = zc0; j <= zc1; j++) {
                int z0 = z - j * 16;
                int z1 = z + zs - j * 16;
                if (z0 < 0) {
                    z0 = 0;
                }

                if (z1 > 16) {
                    z1 = 16;
                }

                p = this.getChunk(i, j).setBlocksAndData(data, x0, y0, z0, x1, y1, z1, p);
                this.setTilesDirty(i * 16 + x0, y0, j * 16 + z0, i * 16 + x1, y1, j * 16 + z1);
            }
        }
    }

    public void disconnect() {
    }

    public void checkSession() {
        this.levelStorage.checkSession();
    }

    public void setTime(long time) {
        this.levelData.setTime(time);
    }

    public long getSeed() {
        return this.levelData.getSeed();
    }

    public long getTime() {
        return this.levelData.getTime();
    }

    /**
     * The clock less what fast time has put it on ({@link #dayTimeSpeed}): for what goes at the pace of the ticks
     * whatever the sky does, such as scheduled block ticks, a redstone torch burning out, when chunks are saved, and the
     * waves and the wind. Setting the time moves it as much as the clock.
     */
    public long getTickTime() {
        return this.levelData.getTime() - this.skippedTicks;
    }

    public Pos getSharedSpawnPos() {
        return new Pos(this.levelData.getXSpawn(), this.levelData.getYSpawn(), this.levelData.getZSpawn());
    }

    public void setSpawnPos(Pos spawnPos) {
        this.levelData.setSpawn(spawnPos.x, spawnPos.y, spawnPos.z);
    }

    public void ensureAdded(Entity e) {
        int xc = Mth.floor(e.x / 16.0);
        int zc = Mth.floor(e.z / 16.0);
        byte r = 2;

        for (int x = xc - r; x <= xc + r; x++) {
            for (int z = zc - r; z <= zc + r; z++) {
                this.getChunk(x, z);
            }
        }

        if (!this.entities.contains(e)) {
            this.entities.add(e);
        }
    }

    public boolean mayInteract(Player player, int xt, int yt, int zt) {
        return true;
    }

    public void broadcastEntityEvent(Entity e, byte eventId) {
    }

    public void removeAllPendingEntityRemovals() {
        this.entities.removeAll(this.entitiesToRemove);

        for (int i = 0; i < this.entitiesToRemove.size(); i++) {
            Entity e = this.entitiesToRemove.get(i);
            int xc = e.xChunk;
            int zc = e.zChunk;
            if (e.inChunk && this.hasChunk(xc, zc)) {
                this.getChunk(xc, zc).removeEntity(e);
            }
        }

        for (int i = 0; i < this.entitiesToRemove.size(); i++) {
            this.entityRemoved(this.entitiesToRemove.get(i));
        }

        this.entitiesToRemove.clear();

        for (int i = 0; i < this.entities.size(); i++) {
            Entity e = this.entities.get(i);
            if (e.riding != null) {
                if (!e.riding.removed && e.riding.rider == e) {
                    continue;
                }

                e.riding.rider = null;
                e.riding = null;
            }

            if (e.removed) {
                int x = e.xChunk;
                int z = e.zChunk;
                if (e.inChunk && this.hasChunk(x, z)) {
                    this.getChunk(x, z).removeEntity(e);
                }

                this.entities.remove(i--);
                this.entityRemoved(e);
            }
        }
    }

    public ChunkSource getChunkSource() {
        return this.chunkSource;
    }

    public void tileEvent(int x, int y, int z, int b0, int b1) {
        int t = this.getTile(x, y, z);
        if (t > 0) {
            Tile.tiles[t].triggerEvent(this, x, y, z, b0, b1);
        }
    }

    public LevelData getLevelData() {
        return this.levelData;
    }

    public void updateSleepingPlayerList() {
        this.allPlayersAreSleeping = !this.players.isEmpty();

        for (Player player : this.players) {
            if (!player.isSleeping()) {
                this.allPlayersAreSleeping = false;
                break;
            }
        }
    }

    protected void awakenAllPlayers() {
        this.allPlayersAreSleeping = false;

        for (Player player : this.players) {
            if (player.isSleeping()) {
                player.stopSleepInBed(false, false, true);
            }
        }

        this.endWeather();
    }

    public boolean allPlayersSleeping() {
        if (this.allPlayersAreSleeping && !this.isOnline) {
            for (Player player : this.players) {
                if (!player.isSleepingLongEnough()) {
                    return false;
                }
            }

            return true;
        } else {
            return false;
        }
    }

    public float getThunderLevel(float a) {
        return (this.oThunderLevel + (this.thunderLevel - this.oThunderLevel) * a) * this.getRainLevel(a);
    }

    public float getRainLevel(float a) {
        return this.oRainLevel + (this.rainLevel - this.oRainLevel) * a;
    }

    public void setRainLevel(float level) {
        this.oRainLevel = level;
        this.rainLevel = level;
    }

    public void setThunderLevel(float level) {
        this.oThunderLevel = level;
        this.thunderLevel = level;
    }

    public boolean isThundering() {
        return this.getThunderLevel(1.0F) > 0.9;
    }

    public boolean isRaining() {
        return this.getRainLevel(1.0F) > 0.2;
    }

    public boolean isRainingOn(int x, int y, int z) {
        if (!this.isRaining()) {
            return false;
        }

        if (!this.canSeeSky(x, y, z)) {
            return false;
        }

        if (this.getTopSolidBlock(x, z) > y) {
            return false;
        }

        Biome biome = this.getBiomeSource().getBiome(x, z);
        return biome.isSnowCovered() ? false : biome.canRain();
    }

    public void setSavedData(String id, SavedData savedData) {
        this.savedDataStorage.set(id, savedData);
    }

    public SavedData getSavedData(Class clazz, String id) {
        return this.savedDataStorage.get(clazz, id);
    }

    public int getNextSavedDataId(String id) {
        return this.savedDataStorage.getNextId(id);
    }

    public void levelEvent(int type, int x, int y, int z, int data) {
        this.levelEvent(null, type, x, y, z, data);
    }

    public void levelEvent(Player source, int type, int x, int y, int z, int data) {
        for (int i = 0; i < this.listeners.size(); i++) {
            this.listeners.get(i).levelEvent(source, type, x, y, z, data);
        }
    }
}
