package net.minecraft.world.level;

import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.tile.Tile;

public class LightUpdate {
    public final LightLayer layer;
    public int x0;
    public int y0;
    public int z0;
    public int x1;
    public int y1;
    public int z1;

    public LightUpdate(LightLayer layer, int x0, int y0, int z0, int x1, int y1, int z1) {
        this.layer = layer;
        this.x0 = x0;
        this.y0 = y0;
        this.z0 = z0;
        this.x1 = x1;
        this.y1 = y1;
        this.z1 = z1;
    }

    public void update(Level level) {
        int xd = this.x1 - this.x0 + 1;
        int yd = this.y1 - this.y0 + 1;
        int zd = this.z1 - this.z0 + 1;
        int size = xd * yd * zd;
        if (size > 32768) {
            System.out.println("Light too large, skipping!");
        } else {
            int lastxc = 0;
            int lastzc = 0;
            boolean hasLast = false;
            boolean lastOk = false;

            for (int x = this.x0; x <= this.x1; x++) {
                for (int z = this.z0; z <= this.z1; z++) {
                    int xc = x >> 4;
                    int zc = z >> 4;
                    boolean ok = false;
                    if (hasLast && xc == lastxc && zc == lastzc) {
                        ok = lastOk;
                    } else {
                        ok = level.hasChunksAt(x, 0, z, 1);
                        if (ok) {
                            LevelChunk lc = level.getChunk(x >> 4, z >> 4);
                            if (lc.isEmpty()) {
                                ok = false;
                            }
                        }

                        lastOk = ok;
                        lastxc = xc;
                        lastzc = zc;
                    }

                    if (ok) {
                        if (this.y0 < 0) {
                            this.y0 = 0;
                        }

                        if (this.y1 >= 128) {
                            this.y1 = 127;
                        }

                        for (int y = this.y0; y <= this.y1; y++) {
                            int old = level.getBrightness(this.layer, x, y, z);
                            int target = 0;
                            int tile = level.getTile(x, y, z);
                            int block = Tile.lightBlock[tile];
                            if (block == 0) {
                                block = 1;
                            }

                            int emit = 0;
                            if (this.layer == LightLayer.Sky) {
                                if (level.isSkyLit(x, y, z)) {
                                    emit = 15;
                                }
                            } else if (this.layer == LightLayer.Block) {
                                emit = Tile.ownEmission(tile);
                            }

                            if (block >= 15 && emit == 0) {
                                target = 0;
                            } else {
                                // Each neighbour by the face of it that looks this way: 5 is its east face, 4 its west,
                                // 1 its top, 0 its bottom, 3 its south and 2 its north.
                                int d0 = this.lightFrom(level, x - 1, y, z, 5);
                                int d1 = this.lightFrom(level, x + 1, y, z, 4);
                                int d2 = this.lightFrom(level, x, y - 1, z, 1);
                                int d3 = this.lightFrom(level, x, y + 1, z, 0);
                                int d4 = this.lightFrom(level, x, y, z - 1, 3);
                                int d5 = this.lightFrom(level, x, y, z + 1, 2);
                                target = d0;
                                if (d1 > target) {
                                    target = d1;
                                }

                                if (d2 > target) {
                                    target = d2;
                                }

                                if (d3 > target) {
                                    target = d3;
                                }

                                if (d4 > target) {
                                    target = d4;
                                }

                                if (d5 > target) {
                                    target = d5;
                                }

                                target -= block;
                                if (target < 0) {
                                    target = 0;
                                }

                                if (emit > target) {
                                    target = emit;
                                }
                            }

                            if (old != target) {
                                level.setBrightness(this.layer, x, y, z, target);
                                int t = target - 1;
                                if (t < 0) {
                                    t = 0;
                                }

                                level.updateLightIfOtherThan(this.layer, x - 1, y, z, t);
                                level.updateLightIfOtherThan(this.layer, x, y - 1, z, t);
                                level.updateLightIfOtherThan(this.layer, x, y, z - 1, t);
                                if (x + 1 >= this.x1) {
                                    level.updateLightIfOtherThan(this.layer, x + 1, y, z, t);
                                }

                                if (y + 1 >= this.y1) {
                                    level.updateLightIfOtherThan(this.layer, x, y + 1, z, t);
                                }

                                if (z + 1 >= this.z1) {
                                    level.updateLightIfOtherThan(this.layer, x, y, z + 1, t);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /**
     * The light that comes into a place from the one beside it at x, y, z, whose face towards it is face: the light
     * there, or for block light the light a block there gives off through that face, if its light comes out of its
     * glowing faces only (Tile.facedLight) and that face glows.
     */
    private int lightFrom(Level level, int x, int y, int z, int face) {
        int light = level.getBrightness(this.layer, x, y, z);
        if (this.layer == LightLayer.Block && light < 15) {
            int tile = level.getTile(x, y, z);
            if (Tile.facedLight[tile]) {
                light = Math.max(light, Tile.tiles[tile].getGlow(level, x, y, z, face));
            }
        }

        return light;
    }

    public boolean expandToContain(int x0, int y0, int z0, int x1, int y1, int z1) {
        if (x0 >= this.x0 && y0 >= this.y0 && z0 >= this.z0 && x1 <= this.x1 && y1 <= this.y1 && z1 <= this.z1) {
            return true;
        }

        byte r = 1;
        if (x0 >= this.x0 - r && y0 >= this.y0 - r && z0 >= this.z0 - r && x1 <= this.x1 + r && y1 <= this.y1 + r && z1 <= this.z1 + r) {
            int xs = this.x1 - this.x0;
            int ys = this.y1 - this.y0;
            int zs = this.z1 - this.z0;
            if (x0 > this.x0) {
                x0 = this.x0;
            }

            if (y0 > this.y0) {
                y0 = this.y0;
            }

            if (z0 > this.z0) {
                z0 = this.z0;
            }

            if (x1 < this.x1) {
                x1 = this.x1;
            }

            if (y1 < this.y1) {
                y1 = this.y1;
            }

            if (z1 < this.z1) {
                z1 = this.z1;
            }

            int xs2 = x1 - x0;
            int ys2 = y1 - y0;
            int zs2 = z1 - z0;
            int os = xs * ys * zs;
            int ns = xs2 * ys2 * zs2;
            if (ns - os <= 2) {
                this.x0 = x0;
                this.y0 = y0;
                this.z0 = z0;
                this.x1 = x1;
                this.y1 = y1;
                this.z1 = z1;
                return true;
            }
        }

        return false;
    }
}
