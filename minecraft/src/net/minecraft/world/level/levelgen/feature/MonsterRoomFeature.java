package net.minecraft.world.level.levelgen.feature;

import java.util.Random;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.level.tile.entity.ChestTileEntity;
import net.minecraft.world.level.tile.entity.MobSpawnerTileEntity;

public class MonsterRoomFeature extends Feature {
    public boolean place(Level level, Random random, int x, int y, int z) {
        byte hr = 3;
        int xr = random.nextInt(2) + 2;
        int zr = random.nextInt(2) + 2;
        int holeCount = 0;

        for (int xx = x - xr - 1; xx <= x + xr + 1; xx++) {
            for (int yy = y - 1; yy <= y + hr + 1; yy++) {
                for (int zz = z - zr - 1; zz <= z + zr + 1; zz++) {
                    Material m = level.getMaterial(xx, yy, zz);
                    if (yy == y - 1 && !m.isSolid()) {
                        return false;
                    }

                    if (yy == y + hr + 1 && !m.isSolid()) {
                        return false;
                    }

                    if ((xx == x - xr - 1 || xx == x + xr + 1 || zz == z - zr - 1 || zz == z + zr + 1)
                        && yy == y
                        && level.isEmptyTile(xx, yy, zz)
                        && level.isEmptyTile(xx, yy + 1, zz)) {
                        holeCount++;
                    }
                }
            }
        }

        if (holeCount >= 1 && holeCount <= 5) {
            for (int xx = x - xr - 1; xx <= x + xr + 1; xx++) {
                for (int yy = y + hr; yy >= y - 1; yy--) {
                    for (int zz = z - zr - 1; zz <= z + zr + 1; zz++) {
                        if (xx != x - xr - 1 && yy != y - 1 && zz != z - zr - 1 && xx != x + xr + 1 && yy != y + hr + 1 && zz != z + zr + 1) {
                            level.setTile(xx, yy, zz, 0);
                        } else if (yy >= 0 && !level.getMaterial(xx, yy - 1, zz).isSolid()) {
                            level.setTile(xx, yy, zz, 0);
                        } else if (level.getMaterial(xx, yy, zz).isSolid()) {
                            if (yy == y - 1 && random.nextInt(4) != 0) {
                                level.setTile(xx, yy, zz, Tile.mossStone.id);
                            } else {
                                level.setTile(xx, yy, zz, Tile.stoneBrick.id);
                            }
                        }
                    }
                }
            }

            for (int i = 0; i < 2; i++) {
                for (int j = 0; j < 3; j++) {
                    int xc = x + random.nextInt(xr * 2 + 1) - xr;
                    int yc = y;
                    int zc = z + random.nextInt(zr * 2 + 1) - zr;
                    if (level.isEmptyTile(xc, yc, zc)) {
                        int count = 0;
                        if (level.getMaterial(xc - 1, yc, zc).isSolid()) {
                            count++;
                        }

                        if (level.getMaterial(xc + 1, yc, zc).isSolid()) {
                            count++;
                        }

                        if (level.getMaterial(xc, yc, zc - 1).isSolid()) {
                            count++;
                        }

                        if (level.getMaterial(xc, yc, zc + 1).isSolid()) {
                            count++;
                        }

                        if (count == 1) {
                            level.setTile(xc, yc, zc, Tile.chest.id);
                            ChestTileEntity chest = (ChestTileEntity)level.getTileEntity(xc, yc, zc);

                            for (int k = 0; k < 8; k++) {
                                ItemInstance item = this.randomItem(random);
                                if (item != null) {
                                    chest.setItem(random.nextInt(chest.getContainerSize()), item);
                                }
                            }
                            break;
                        }
                    }
                }
            }

            level.setTile(x, y, z, Tile.mobSpawner.id);
            MobSpawnerTileEntity spawner = (MobSpawnerTileEntity)level.getTileEntity(x, y, z);
            spawner.setEntityId(this.randomEntityId(random));
            return true;
        } else {
            return false;
        }
    }

    private ItemInstance randomItem(Random random) {
        int type = random.nextInt(11);
        if (type == 0) {
            return new ItemInstance(Item.saddle);
        } else if (type == 1) {
            return new ItemInstance(Item.ironIngot, random.nextInt(4) + 1);
        } else if (type == 2) {
            return new ItemInstance(Item.bread);
        } else if (type == 3) {
            return new ItemInstance(Item.wheat, random.nextInt(4) + 1);
        } else if (type == 4) {
            return new ItemInstance(Item.sulphur, random.nextInt(4) + 1);
        } else if (type == 5) {
            return new ItemInstance(Item.string, random.nextInt(4) + 1);
        } else if (type == 6) {
            return new ItemInstance(Item.bucket_empty);
        } else if (type == 7 && random.nextInt(100) == 0) {
            return new ItemInstance(Item.apple_gold);
        } else if (type == 8 && random.nextInt(2) == 0) {
            return new ItemInstance(Item.redStone, random.nextInt(4) + 1);
        } else if (type == 9 && random.nextInt(10) == 0) {
            return new ItemInstance(Item.items[Item.record_01.id + random.nextInt(2)]);
        } else {
            return type == 10 ? new ItemInstance(Item.dye_powder, 1, 3) : null;
        }
    }

    private String randomEntityId(Random random) {
        int id = random.nextInt(4);
        if (id == 0) {
            return "Skeleton";
        } else if (id == 1) {
            return "Zombie";
        } else if (id == 2) {
            return "Zombie";
        } else {
            return id == 3 ? "Spider" : "";
        }
    }
}
