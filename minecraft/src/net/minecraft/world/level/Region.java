package net.minecraft.world.level;

import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.TileEntity;

public class Region implements LevelSource {
    private int xc1;
    private int zc1;
    private LevelChunk[][] chunks;
    private Level level;

    public Region(Level level, int x1, int y1, int z1, int x2, int y2, int z2) {
        this.level = level;
        this.xc1 = x1 >> 4;
        this.zc1 = z1 >> 4;
        int xc2 = x2 >> 4;
        int zc2 = z2 >> 4;
        this.chunks = new LevelChunk[xc2 - this.xc1 + 1][zc2 - this.zc1 + 1];

        for (int xc = this.xc1; xc <= xc2; xc++) {
            for (int zc = this.zc1; zc <= zc2; zc++) {
                this.chunks[xc - this.xc1][zc - this.zc1] = level.getChunk(xc, zc);
            }
        }
    }

    public int getTile(int x, int y, int z) {
        if (y < 0) {
            return 0;
        } else if (y >= 128) {
            return 0;
        } else {
            int xc = (x >> 4) - this.xc1;
            int zc = (z >> 4) - this.zc1;
            if (xc >= 0 && xc < this.chunks.length && zc >= 0 && zc < this.chunks[xc].length) {
                LevelChunk lc = this.chunks[xc][zc];
                return lc == null ? 0 : lc.getTile(x & 15, y, z & 15);
            } else {
                return 0;
            }
        }
    }

    public TileEntity getTileEntity(int x, int y, int z) {
        int xc = (x >> 4) - this.xc1;
        int zc = (z >> 4) - this.zc1;
        return this.chunks[xc][zc].getTileEntity(x & 15, y, z & 15);
    }

    public float getBrightness(int x, int y, int z, int min) {
        int br = this.getRawBrightness(x, y, z);
        if (br < min) {
            br = min;
        }

        return this.level.dimension.brightnessRamp[br];
    }

    public float getBrightness(int x, int y, int z) {
        return this.level.dimension.brightnessRamp[this.getRawBrightness(x, y, z)];
    }

    public int getRawBrightness(int x, int y, int z) {
        return this.getRawBrightness(x, y, z, true);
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

    /** One layer of light at a block as it is drawn: none below the world, and open sky above it. */
    private int getRenderLight(LightLayer layer, int x, int y, int z) {
        if (y < 0) {
            return 0;
        }

        if (y >= 128) {
            return layer == LightLayer.Sky ? 15 : 0;
        }

        int xc = (x >> 4) - this.xc1;
        int zc = (z >> 4) - this.zc1;
        int light = this.chunks[xc][zc].getBrightness(layer, x & 15, y, z & 15);
        if (layer == LightLayer.Sky && light > 0) {
            // As getRawBrightness does: a chunk that reads sky light is built again when the sky darkens.
            LevelChunk.touchedSky = true;
        }

        return light;
    }

    public int getRawBrightness(int x, int y, int z, boolean propagate) {
        if (x >= -32000000 && z >= -32000000 && x < 32000000 && z <= 32000000) {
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
                int br = 15 - this.level.skyDarken;
                if (br < 0) {
                    br = 0;
                }

                return br;
            } else {
                int xc = (x >> 4) - this.xc1;
                int zc = (z >> 4) - this.zc1;
                return this.chunks[xc][zc].getRawBrightness(x & 15, y, z & 15, this.level.skyDarken);
            }
        } else {
            return 15;
        }
    }

    public int getData(int x, int y, int z) {
        if (y < 0) {
            return 0;
        }

        if (y >= 128) {
            return 0;
        }

        int xc = (x >> 4) - this.xc1;
        int zc = (z >> 4) - this.zc1;
        return this.chunks[xc][zc].getData(x & 15, y, z & 15);
    }

    public Material getMaterial(int x, int y, int z) {
        int t = this.getTile(x, y, z);
        return t == 0 ? Material.air : Tile.tiles[t].material;
    }

    public BiomeSource getBiomeSource() {
        return this.level.getBiomeSource();
    }

    public boolean isSolidRenderTile(int x, int y, int z) {
        Tile tile = Tile.tiles[this.getTile(x, y, z)];
        return tile == null ? false : tile.isSolidRender();
    }

    public boolean isSolidTile(int x, int y, int z) {
        Tile tile = Tile.tiles[this.getTile(x, y, z)];
        return tile == null ? false : tile.material.blocksMotion() && tile.isCubeShaped();
    }
}
