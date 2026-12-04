package net.minecraft.world.level.levelgen.feature;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;

public class BirchFeature extends Feature {
    public boolean place(Level level, Random random, int x, int y, int z) {
        int treeHeight = random.nextInt(3) + 5;
        boolean free = true;
        if (y >= 1 && y + treeHeight + 1 <= 128) {
            for (int yy = y; yy <= y + 1 + treeHeight; yy++) {
                byte r = 1;
                if (yy == y) {
                    r = 0;
                }

                if (yy >= y + 1 + treeHeight - 2) {
                    r = 2;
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

                for (int heightPos = y - 3 + treeHeight; heightPos <= y + treeHeight; heightPos++) {
                    int yo = heightPos - (y + treeHeight);
                    int offs = 1 - yo / 2;

                    for (int xx = x - offs; xx <= x + offs; xx++) {
                        int xo = xx - x;

                        for (int zz = z - offs; zz <= z + offs; zz++) {
                            int zo = zz - z;
                            if ((Math.abs(xo) != offs || Math.abs(zo) != offs || random.nextInt(2) != 0 && yo != 0)
                                && !Tile.solid[level.getTile(xx, heightPos, zz)]) {
                                level.setTileAndDataNoUpdate(xx, heightPos, zz, Tile.leaves.id, 2);
                            }
                        }
                    }
                }

                for (int hh = 0; hh < treeHeight; hh++) {
                    int t = level.getTile(x, y + hh, z);
                    if (t == 0 || t == Tile.leaves.id) {
                        level.setTileAndDataNoUpdate(x, y + hh, z, Tile.treeTrunk.id, 2);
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
