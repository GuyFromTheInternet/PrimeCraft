package net.minecraft.world.item;

import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.material.MaterialTint;
import net.minecraft.world.level.storage.MapSavedData;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class MapItem extends DataItem {
    protected MapItem(int id) {
        super(id);
        this.setMaxStackSize(1);
    }

    public static MapSavedData getSavedData(short mapId, Level level) {
        String id = "map_" + mapId;
        MapSavedData data = (MapSavedData)level.getSavedData(MapSavedData.class, "map_" + mapId);
        if (data == null) {
            int nextId = level.getNextSavedDataId("map");
            id = "map_" + nextId;
            data = new MapSavedData(id);
            level.setSavedData(id, data);
        }

        return data;
    }

    public MapSavedData getSavedData(ItemInstance item, Level level) {
        String id = "map_" + item.getAuxValue();
        MapSavedData data = (MapSavedData)level.getSavedData(MapSavedData.class, "map_" + item.getAuxValue());
        if (data == null) {
            item.setAuxValue(level.getNextSavedDataId("map"));
            id = "map_" + item.getAuxValue();
            data = new MapSavedData(id);
            data.xCenter = level.getLevelData().getXSpawn();
            data.zCenter = level.getLevelData().getZSpawn();
            data.scale = 3;
            data.dimension = (byte)level.dimension.id;
            data.setDirty();
            level.setSavedData(id, data);
        }

        return data;
    }

    public void drawSurroundings(Level level, Entity e, MapSavedData data) {
        if (level.dimension.id == data.dimension) {
            short w = 128;
            short h = 128;
            int scale = 1 << data.scale;
            int xo = data.xCenter;
            int zo = data.zCenter;
            int xc = Mth.floor(e.x - xo) / scale + w / 2;
            int zc = Mth.floor(e.z - zo) / scale + h / 2;
            int r = 128 / scale;
            if (level.dimension.hasCeiling) {
                r /= 2;
            }

            data.tickCount++;

            for (int x = xc - r + 1; x < xc + r; x++) {
                if ((x & 15) == (data.tickCount & 15)) {
                    int yMin = 255;
                    int yMax = 0;
                    double ho = 0.0;

                    for (int i = zc - r - 1; i < zc + r; i++) {
                        if (x >= 0 && i >= -1 && x < w && i < h) {
                            int xd = x - xc;
                            int zd = i - zc;
                            boolean edge = xd * xd + zd * zd > (r - 2) * (r - 2);
                            int x2 = (xo / scale + x - w / 2) * scale;
                            int z = (zo / scale + i - h / 2) * scale;
                            int rSum = 0;
                            int gSum = 0;
                            int bSum = 0;
                            int[] count = new int[256];
                            LevelChunk chunk = level.getChunkAt(x2, z);
                            int xt = x2 & 15;
                            int zt = z & 15;
                            int waterDepth = 0;
                            double hh = 0.0;
                            if (level.dimension.hasCeiling) {
                                int ss = x2 + z * 231871;
                                ss = ss * ss * 31287121 + ss * 11;
                                if ((ss >> 20 & 1) == 0) {
                                    count[Tile.dirt.id] = count[Tile.dirt.id] + 10;
                                } else {
                                    count[Tile.rock.id] = count[Tile.rock.id] + 10;
                                }

                                hh = 100.0;
                            } else {
                                for (int j = 0; j < scale; j++) {
                                    for (int k = 0; k < scale; k++) {
                                        int height = chunk.getHeightmap(j + xt, k + zt) + 1;
                                        int tile = 0;
                                        if (height > 1) {
                                            boolean ok = false;

                                            do {
                                                ok = true;
                                                tile = chunk.getTile(j + xt, height - 1, k + zt);
                                                if (tile == 0) {
                                                    ok = false;
                                                } else if (height > 0 && tile > 0 && Tile.tiles[tile].material.tint == MaterialTint.air) {
                                                    ok = false;
                                                }

                                                if (!ok) {
                                                    height--;
                                                    tile = chunk.getTile(j + xt, height - 1, k + zt);
                                                }
                                            } while (!ok);

                                            if (tile != 0 && Tile.tiles[tile].material.isLiquid()) {
                                                int yt = height - 1;
                                                int t2 = 0;

                                                do {
                                                    t2 = chunk.getTile(j + xt, yt--, k + zt);
                                                    waterDepth++;
                                                } while (yt > 0 && t2 != 0 && Tile.tiles[t2].material.isLiquid());
                                            }
                                        }

                                        hh += (double)height / (scale * scale);
                                        count[tile]++;
                                    }
                                }
                            }

                            waterDepth /= scale * scale;
                            rSum /= scale * scale;
                            gSum /= scale * scale;
                            bSum /= scale * scale;
                            int best = 0;
                            int bestTile = 0;

                            for (int j = 0; j < 256; j++) {
                                if (count[j] > best) {
                                    bestTile = j;
                                    best = count[j];
                                }
                            }

                            double diff = (hh - ho) * 4.0 / (scale + 4) + ((x + i & 1) - 0.5) * 0.4;
                            byte br = 1;
                            if (diff > 0.6) {
                                br = 2;
                            }

                            if (diff < -0.6) {
                                br = 0;
                            }

                            int col = 0;
                            if (bestTile > 0) {
                                MaterialTint tint = Tile.tiles[bestTile].material.tint;
                                if (tint == MaterialTint.water) {
                                    diff = waterDepth * 0.1 + (x + i & 1) * 0.2;
                                    br = 1;
                                    if (diff < 0.5) {
                                        br = 2;
                                    }

                                    if (diff > 0.9) {
                                        br = 0;
                                    }
                                }

                                col = tint.id;
                            }

                            ho = hh;
                            if (i >= 0 && xd * xd + zd * zd < r * r && (!edge || (x + i & 1) != 0)) {
                                byte old = data.colors[x + i * w];
                                byte color = (byte)(col * 4 + br);
                                if (old != color) {
                                    if (yMin > i) {
                                        yMin = i;
                                    }

                                    if (yMax < i) {
                                        yMax = i;
                                    }

                                    data.colors[x + i * w] = color;
                                }
                            }
                        }
                    }

                    if (yMin <= yMax) {
                        data.setColumnDirty(x, yMin, yMax);
                    }
                }
            }
        }
    }

    public void tickInInventory(ItemInstance item, Level level, Entity e, int slot, boolean selected) {
        if (!level.isOnline) {
            MapSavedData data = this.getSavedData(item, level);
            if (e instanceof Player) {
                Player player = (Player)e;
                data.updateViewers(player, item);
            }

            if (selected) {
                this.drawSurroundings(level, e, data);
            }
        }
    }

    public void crafted(ItemInstance item, Level level, Player player) {
        item.setAuxValue(level.getNextSavedDataId("map"));
        String id = "map_" + item.getAuxValue();
        MapSavedData data = new MapSavedData(id);
        level.setSavedData(id, data);
        data.xCenter = Mth.floor(player.x);
        data.zCenter = Mth.floor(player.z);
        data.scale = 3;
        data.dimension = (byte)level.dimension.id;
        data.setDirty();
    }
}
