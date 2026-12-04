package net.minecraft.world.level.levelgen.feature;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;

public class LakeFeature extends Feature {
    private int tile;

    public LakeFeature(int tile) {
        this.tile = tile;
    }

    public boolean place(Level level, Random random, int x, int y, int z) {
        x -= 8;
        z -= 8;

        while (y > 0 && level.isEmptyTile(x, y, z)) {
            y--;
        }

        y -= 4;
        boolean[] grid = new boolean[2048];
        int spots = random.nextInt(4) + 4;

        for (int i = 0; i < spots; i++) {
            double xr = random.nextDouble() * 6.0 + 3.0;
            double yr = random.nextDouble() * 4.0 + 2.0;
            double zr = random.nextDouble() * 6.0 + 3.0;
            double xp = random.nextDouble() * (16.0 - xr - 2.0) + 1.0 + xr / 2.0;
            double yp = random.nextDouble() * (8.0 - yr - 4.0) + 2.0 + yr / 2.0;
            double zp = random.nextDouble() * (16.0 - zr - 2.0) + 1.0 + zr / 2.0;

            for (int j = 1; j < 15; j++) {
                for (int k = 1; k < 15; k++) {
                    for (int l = 1; l < 7; l++) {
                        double xd = (j - xp) / (xr / 2.0);
                        double yd = (l - yp) / (yr / 2.0);
                        double zd = (k - zp) / (zr / 2.0);
                        double d = xd * xd + yd * yd + zd * zd;
                        if (d < 1.0) {
                            grid[(j * 16 + k) * 8 + l] = true;
                        }
                    }
                }
            }
        }

        for (int xx = 0; xx < 16; xx++) {
            for (int zz = 0; zz < 16; zz++) {
                for (int yy = 0; yy < 8; yy++) {
                    boolean check = !grid[(xx * 16 + zz) * 8 + yy]
                        && (
                            xx < 15 && grid[((xx + 1) * 16 + zz) * 8 + yy]
                                || xx > 0 && grid[((xx - 1) * 16 + zz) * 8 + yy]
                                || zz < 15 && grid[(xx * 16 + zz + 1) * 8 + yy]
                                || zz > 0 && grid[(xx * 16 + (zz - 1)) * 8 + yy]
                                || yy < 7 && grid[(xx * 16 + zz) * 8 + yy + 1]
                                || yy > 0 && grid[(xx * 16 + zz) * 8 + (yy - 1)]
                        );
                    if (check) {
                        Material m = level.getMaterial(x + xx, y + yy, z + zz);
                        if (yy >= 4 && m.isLiquid()) {
                            return false;
                        }

                        if (yy < 4 && !m.isSolid() && level.getTile(x + xx, y + yy, z + zz) != this.tile) {
                            return false;
                        }
                    }
                }
            }
        }

        for (int i = 0; i < 16; i++) {
            for (int j = 0; j < 16; j++) {
                for (int k = 0; k < 8; k++) {
                    if (grid[(i * 16 + j) * 8 + k]) {
                        level.setTileNoUpdate(x + i, y + k, z + j, k >= 4 ? 0 : this.tile);
                    }
                }
            }
        }

        for (int i = 0; i < 16; i++) {
            for (int j = 0; j < 16; j++) {
                for (int k = 4; k < 8; k++) {
                    if (grid[(i * 16 + j) * 8 + k]
                        && level.getTile(x + i, y + k - 1, z + j) == Tile.dirt.id
                        && level.getBrightness(LightLayer.Sky, x + i, y + k, z + j) > 0) {
                        level.setTileNoUpdate(x + i, y + k - 1, z + j, Tile.grass.id);
                    }
                }
            }
        }

        if (Tile.tiles[this.tile].material == Material.lava) {
            for (int i = 0; i < 16; i++) {
                for (int j = 0; j < 16; j++) {
                    for (int k = 0; k < 8; k++) {
                        boolean check = !grid[(i * 16 + j) * 8 + k]
                            && (
                                i < 15 && grid[((i + 1) * 16 + j) * 8 + k]
                                    || i > 0 && grid[((i - 1) * 16 + j) * 8 + k]
                                    || j < 15 && grid[(i * 16 + j + 1) * 8 + k]
                                    || j > 0 && grid[(i * 16 + (j - 1)) * 8 + k]
                                    || k < 7 && grid[(i * 16 + j) * 8 + k + 1]
                                    || k > 0 && grid[(i * 16 + j) * 8 + (k - 1)]
                            );
                        if (check && (k < 4 || random.nextInt(2) != 0) && level.getMaterial(x + i, y + k, z + j).isSolid()) {
                            level.setTileNoUpdate(x + i, y + k, z + j, Tile.rock.id);
                        }
                    }
                }
            }
        }

        return true;
    }
}
