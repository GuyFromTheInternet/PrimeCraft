package net.minecraft.client.renderer.terrain;

import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.LightColor;
import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.chunk.EmptyLevelChunk;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.TileEntity;

/**
 * A copy of the world round one section (16 blocks cubed, and {@link #MARGIN} more on every side), taken on the game
 * thread, for building the section's meshes on another. It answers what the block renderer asks of the world (blocks,
 * their data and light, the colours of grass and leaves) exactly as the world does through a {@link
 * net.minecraft.world.level.Region}, but from data of its own, so the world may change meanwhile.
 *
 * <p>Three blocks of margin is as far as building a section looks. A face on the section's edge is lit by the places in
 * front of it and round its corners, a block out, and one of those may be a slab, stairs or farmland, which take the
 * light of the blocks beside them, a block further. A portal decides whether to draw a face by looking from the place in
 * front of it two blocks further on, for the edges of the portal: three out. Anything asked from beyond the copy is
 * counted ({@link #misses()}) and answered as air in the dark; the tests check that none ever is.
 *
 * <p>A snapshot is reused: {@link #capture} fills it afresh. It is used by one thread at a time.
 */
public final class SectionSnapshot implements LevelSource {
    public static final int MARGIN = 3;
    /** The copy's size along each side, in blocks. */
    public static final int SIZE = 16 + 2 * MARGIN;
    private static final int CELLS = SIZE * SIZE * SIZE;

    // Each cell's block, data, sky light and block light, by ((x * SIZE) + z) * SIZE + y from the copy's least corner.
    private final byte[] tiles = new byte[CELLS];
    private final byte[] data = new byte[CELLS];
    private final byte[] skyLight = new byte[CELLS];
    private final byte[] blockLight = new byte[CELLS];
    /** The copy's least corner in the world. */
    private int x0;
    private int y0;
    private int z0;
    private int skyDarken;
    private float[] brightnessRamp;
    private BiomeCache biomes;
    /** The last chunk of columns asked for its colours, kept for the next block, which is most likely in it too. */
    private BiomeCache.Column lastColumn;
    /** Whether anything read sky light above none, as the game's own light reads note in LevelChunk.touchedSky. */
    private boolean touchedSky;
    private int misses;
    /** Where the first read beyond the copy was, for tests to report. */
    private int missX;
    private int missY;
    private int missZ;

    /**
     * Copies the world round the section at section coordinates x, y, z (blocks x * 16 to x * 16 + 15 and so on).
     * Fetches the chunks it needs from the level, which may load or generate them, so only on the game thread.
     */
    public void capture(Level level, int sectionX, int sectionY, int sectionZ, BiomeCache biomes) {
        this.x0 = (sectionX << 4) - MARGIN;
        this.y0 = (sectionY << 4) - MARGIN;
        this.z0 = (sectionZ << 4) - MARGIN;
        this.skyDarken = level.skyDarken;
        this.brightnessRamp = level.dimension.brightnessRamp;
        this.biomes = biomes;
        this.lastColumn = null;
        this.touchedSky = false;
        this.misses = 0;
        int yLow = Math.max(this.y0, 0);
        int yHigh = Math.min(this.y0 + SIZE, 128);
        for (int cx = this.x0 >> 4; cx <= (this.x0 + SIZE - 1) >> 4; cx++) {
            for (int cz = this.z0 >> 4; cz <= (this.z0 + SIZE - 1) >> 4; cz++) {
                LevelChunk chunk = level.getChunk(cx, cz);
                int xa = Math.max(this.x0, cx << 4);
                int xb = Math.min(this.x0 + SIZE, (cx << 4) + 16);
                int za = Math.max(this.z0, cz << 4);
                int zb = Math.min(this.z0 + SIZE, (cz << 4) + 16);
                this.copy(chunk, xa, xb, za, zb, yLow, yHigh);
            }
        }
    }

    /** Copies the columns x in [xa, xb), z in [za, zb) of a chunk, heights [ya, yb), into the copy. */
    private void copy(LevelChunk chunk, int xa, int xb, int za, int zb, int ya, int yb) {
        // An empty chunk (outside the loaded area) is nothing but air in the dark, as its getters answer; so is one
        // whose arrays are missing.
        boolean empty = chunk == null
            || chunk instanceof EmptyLevelChunk
            || chunk.blocks == null
            || chunk.data == null
            || chunk.skyLight == null
            || chunk.blockLight == null;
        byte[] blocks = empty ? null : chunk.blocks;
        byte[] dataLayer = empty ? null : chunk.data.data;
        byte[] sky = empty ? null : chunk.skyLight.data;
        byte[] block = empty ? null : chunk.blockLight.data;
        int length = yb - ya;
        if (length <= 0) {
            return;
        }

        for (int x = xa; x < xb; x++) {
            for (int z = za; z < zb; z++) {
                int at = ((x - this.x0) * SIZE + (z - this.z0)) * SIZE + (ya - this.y0);
                if (empty) {
                    for (int i = 0; i < length; i++) {
                        this.tiles[at + i] = 0;
                        this.data[at + i] = 0;
                        this.skyLight[at + i] = 0;
                        this.blockLight[at + i] = 0;
                    }

                    continue;
                }

                // The chunk keeps a column's blocks one after another up y: x << 11 | z << 7 | y, the nibbles of the
                // data and light two to a byte in the same order (the even one low).
                int pos = (x & 15) << 11 | (z & 15) << 7 | ya;
                System.arraycopy(blocks, pos, this.tiles, at, length);
                for (int i = 0; i < length; i++) {
                    int p = pos + i;
                    int shift = (p & 1) << 2;
                    int slot = p >> 1;
                    this.data[at + i] = (byte)(dataLayer[slot] >> shift & 15);
                    this.skyLight[at + i] = (byte)(sky[slot] >> shift & 15);
                    this.blockLight[at + i] = (byte)(block[slot] >> shift & 15);
                }
            }
        }
    }

    /** The copy's index of a block, or -1 (counted as a miss) if it is not in the copy. */
    private int index(int x, int y, int z) {
        int lx = x - this.x0;
        int ly = y - this.y0;
        int lz = z - this.z0;
        if (lx < 0 || ly < 0 || lz < 0 || lx >= SIZE || ly >= SIZE || lz >= SIZE) {
            if (this.misses++ == 0) {
                this.missX = x;
                this.missY = y;
                this.missZ = z;
            }

            return -1;
        }

        return (lx * SIZE + lz) * SIZE + ly;
    }

    /** How many times something beyond the copy was asked for since it was taken. */
    public int misses() {
        return this.misses;
    }

    /** Where the first read beyond the copy was, as "x y z", or null if there was none. */
    public String firstMiss() {
        return this.misses == 0 ? null : this.missX + " " + this.missY + " " + this.missZ;
    }

    /** Whether anything read sky light above none since the copy was taken. */
    public boolean touchedSky() {
        return this.touchedSky;
    }

    /** The block x of the copy's least corner, less the margin: the section's own least corner is this plus MARGIN. */
    public int originX() {
        return this.x0 + MARGIN;
    }

    public int originY() {
        return this.y0 + MARGIN;
    }

    public int originZ() {
        return this.z0 + MARGIN;
    }

    // ---------------------------------------------------------------- LevelSource, answering as Region does

    public int getTile(int x, int y, int z) {
        if (y < 0 || y >= 128) {
            return 0;
        }

        int i = this.index(x, y, z);
        return i < 0 ? 0 : this.tiles[i] & 0xFF;
    }

    public TileEntity getTileEntity(int x, int y, int z) {
        // Block entities are drawn by their own renderers, not built into meshes.
        return null;
    }

    public float getBrightness(int x, int y, int z, int min) {
        int br = this.getRawBrightness(x, y, z, true);
        if (br < min) {
            br = min;
        }

        return this.brightnessRamp[br];
    }

    public float getBrightness(int x, int y, int z) {
        return this.brightnessRamp[this.getRawBrightness(x, y, z, true)];
    }

    private int getRawBrightness(int x, int y, int z, boolean propagate) {
        if (x < -32000000 || z < -32000000 || x >= 32000000 || z > 32000000) {
            return 15;
        }

        if (propagate) {
            int id = this.getTile(x, y, z);
            if (id == Tile.stoneSlabHalf.id || id == Tile.farmland.id || id == Tile.stairs_wood.id || id == Tile.stairs_stone.id) {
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
            int br = 15 - this.skyDarken;
            return br < 0 ? 0 : br;
        }

        int i = this.index(x, y, z);
        if (i < 0) {
            return 0;
        }

        // As LevelChunk.getRawBrightness: the sky's light less the darkening, or the block light if that is more.
        int light = this.skyLight[i];
        if (light > 0) {
            this.touchedSky = true;
        }

        light -= this.skyDarken;
        int block = this.blockLight[i];
        return block > light ? block : light;
    }

    public int getLightColor(int x, int y, int z, int minBlock) {
        int sky;
        int block;
        if (x < -32000000 || z < -32000000 || x >= 32000000 || z > 32000000) {
            sky = 15;
            block = 15;
        } else if (LightColor.takesNeighbourLight(this.getTile(x, y, z))) {
            sky = Math.max(this.renderSky(x, y + 1, z), this.renderSky(x + 1, y, z));
            sky = Math.max(sky, Math.max(this.renderSky(x - 1, y, z), this.renderSky(x, y, z + 1)));
            sky = Math.max(sky, this.renderSky(x, y, z - 1));
            block = Math.max(this.renderBlock(x, y + 1, z), this.renderBlock(x + 1, y, z));
            block = Math.max(block, Math.max(this.renderBlock(x - 1, y, z), this.renderBlock(x, y, z + 1)));
            block = Math.max(block, this.renderBlock(x, y, z - 1));
        } else {
            sky = this.renderSky(x, y, z);
            block = this.renderBlock(x, y, z);
        }

        return LightColor.pack(sky, Math.max(block, minBlock));
    }

    /** Sky light as it is drawn: none below the world, open sky above it. */
    private int renderSky(int x, int y, int z) {
        if (y < 0) {
            return 0;
        }

        if (y >= 128) {
            return 15;
        }

        int i = this.index(x, y, z);
        int light = i < 0 ? 0 : this.skyLight[i];
        if (light > 0) {
            this.touchedSky = true;
        }

        return light;
    }

    /** Block light as it is drawn: none below or above the world. */
    private int renderBlock(int x, int y, int z) {
        if (y < 0 || y >= 128) {
            return 0;
        }

        int i = this.index(x, y, z);
        return i < 0 ? 0 : this.blockLight[i];
    }

    public int getData(int x, int y, int z) {
        if (y < 0 || y >= 128) {
            return 0;
        }

        int i = this.index(x, y, z);
        return i < 0 ? 0 : this.data[i];
    }

    public Material getMaterial(int x, int y, int z) {
        int t = this.getTile(x, y, z);
        return t == 0 ? Material.air : Tile.tiles[t].material;
    }

    public boolean isSolidRenderTile(int x, int y, int z) {
        Tile tile = Tile.tiles[this.getTile(x, y, z)];
        return tile == null ? false : tile.isSolidRender();
    }

    public boolean isSolidTile(int x, int y, int z) {
        Tile tile = Tile.tiles[this.getTile(x, y, z)];
        return tile == null ? false : tile.material.blocksMotion() && tile.isCubeShaped();
    }

    /** A biome source of the calling thread's own: the level's must not be used off the game thread. */
    public BiomeSource getBiomeSource() {
        return this.biomes.threadSource();
    }

    public int getGrassColor(int x, int z) {
        BiomeCache.Column c = this.columnOf(x, z);
        int i = (x & 15) << 4 | (z & 15);
        return net.minecraft.world.level.GrassColor.get(c.temperature[i], c.downfall[i]);
    }

    public int getFoliageColor(int x, int z) {
        BiomeCache.Column c = this.columnOf(x, z);
        int i = (x & 15) << 4 | (z & 15);
        return net.minecraft.world.level.FoliageColor.get(c.temperature[i], c.downfall[i]);
    }

    private BiomeCache.Column columnOf(int x, int z) {
        BiomeCache.Column c = this.lastColumn;
        if (c == null || c.chunkX != x >> 4 || c.chunkZ != z >> 4) {
            c = this.biomes.column(x >> 4, z >> 4);
            this.lastColumn = c;
        }

        return c;
    }
}
