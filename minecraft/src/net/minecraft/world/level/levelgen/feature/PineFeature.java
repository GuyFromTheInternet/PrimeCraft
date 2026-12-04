package net.minecraft.world.level.levelgen.feature;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class PineFeature extends Feature {
    public boolean place(Level level, Random random, int x, int y, int z) {
        int treeHeight = random.nextInt(5) + 7;
        int trunkHeight = treeHeight - random.nextInt(2) - 3;
        int topHeight = treeHeight - trunkHeight;
        int topRadius = 1 + random.nextInt(topHeight + 1);
        boolean free = true;
        if (y >= 1 && y + treeHeight + 1 <= 128) {
            for (int yy = y; yy <= y + 1 + treeHeight && free; yy++) {
                int r = 1;
                if (yy - y < trunkHeight) {
                    r = 0;
                } else {
                    r = topRadius;
                }

                for (int xx = x - r; xx <= x + r && free; xx++) {
                    for (int zz = z - r; zz <= z + r && free; zz++) {
                        if (yy >= 0 && yy < 128) {
                            int tt = level.getTile(xx, yy, zz);
                            if (tt != 0 && tt != Tile.leaves.id) {
                                free = false;
                            }
                        } else {
                            free = false;
                        }
                    }
                }
            }

            if (!free) {
                return false;
            }

            int belowTile = level.getTile(x, y - 1, z);
            if ((belowTile == Tile.grass.id || belowTile == Tile.dirt.id) && y < 128 - treeHeight - 1) {
                level.setTileNoUpdate(x, y - 1, z, Tile.dirt.id);
                int currentRadius = 0;

                for (int yy = y + treeHeight; yy >= y + trunkHeight; yy--) {
                    for (int xx = x - currentRadius; xx <= x + currentRadius; xx++) {
                        int xo = xx - x;

                        for (int zz = z - currentRadius; zz <= z + currentRadius; zz++) {
                            int zo = zz - z;
                            if ((Math.abs(xo) != currentRadius || Math.abs(zo) != currentRadius || currentRadius <= 0)
                                && !Tile.solid[level.getTile(xx, yy, zz)]) {
                                level.setTileAndDataNoUpdate(xx, yy, zz, Tile.leaves.id, 1);
                            }
                        }
                    }

                    if (currentRadius >= 1 && yy == y + trunkHeight + 1) {
                        currentRadius--;
                    } else if (currentRadius < topRadius) {
                        currentRadius++;
                    }
                }

                for (int hh = 0; hh < treeHeight - 1; hh++) {
                    int t = level.getTile(x, y + hh, z);
                    if (t == 0 || t == Tile.leaves.id) {
                        level.setTileAndDataNoUpdate(x, y + hh, z, Tile.treeTrunk.id, 1);
                    }
                }

                return true;
            } else {
                return false;
            }
        } else {
            return false;
        }
    }
}
