package net.minecraft.world.level;

import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class PortalForcer {
    private Random random = new Random();

    public void force(Level level, Entity e) {
        if (!this.findPortal(level, e)) {
            this.createPortal(level, e);
            this.findPortal(level, e);
        }
    }

    public boolean findPortal(Level level, Entity e) {
        short r = 128;
        double closest = -1.0;
        int xTarget = 0;
        int yTarget = 0;
        int zTarget = 0;
        int xc = Mth.floor(e.x);
        int zc = Mth.floor(e.z);

        for (int x = xc - r; x <= xc + r; x++) {
            double xd = x + 0.5 - e.x;

            for (int z = zc - r; z <= zc + r; z++) {
                double zd = z + 0.5 - e.z;

                for (int y = 127; y >= 0; y--) {
                    if (level.getTile(x, y, z) == Tile.portalTile.id) {
                        while (level.getTile(x, y - 1, z) == Tile.portalTile.id) {
                            y--;
                        }

                        double yd = y + 0.5 - e.y;
                        double dist = xd * xd + yd * yd + zd * zd;
                        if (closest < 0.0 || dist < closest) {
                            closest = dist;
                            xTarget = x;
                            yTarget = y;
                            zTarget = z;
                        }
                    }
                }
            }
        }

        if (closest >= 0.0) {
            int x = xTarget;
            int y = yTarget;
            int z = zTarget;
            double xt = x + 0.5;
            double yt = y + 0.5;
            double zt = z + 0.5;
            if (level.getTile(x - 1, y, z) == Tile.portalTile.id) {
                xt -= 0.5;
            }

            if (level.getTile(x + 1, y, z) == Tile.portalTile.id) {
                xt += 0.5;
            }

            if (level.getTile(x, y, z - 1) == Tile.portalTile.id) {
                zt -= 0.5;
            }

            if (level.getTile(x, y, z + 1) == Tile.portalTile.id) {
                zt += 0.5;
            }

            e.moveTo(xt, yt, zt, e.yRot, 0.0F);
            e.xd = e.yd = e.zd = 0.0;
            return true;
        } else {
            return false;
        }
    }

    public boolean createPortal(Level level, Entity e) {
        byte r = 16;
        double closest = -1.0;
        int xc = Mth.floor(e.x);
        int yc = Mth.floor(e.y);
        int zc = Mth.floor(e.z);
        int xTarget = xc;
        int yTarget = yc;
        int zTarget = zc;
        int dirTarget = 0;
        int dirOffs = this.random.nextInt(4);

        for (int x = xc - r; x <= xc + r; x++) {
            double xd = x + 0.5 - e.x;

            for (int z = zc - r; z <= zc + r; z++) {
                double zd = z + 0.5 - e.z;

                label296:
                for (int y = 127; y >= 0; y--) {
                    if (level.isEmptyTile(x, y, z)) {
                        while (y > 0 && level.isEmptyTile(x, y - 1, z)) {
                            y--;
                        }

                        for (int i = dirOffs; i < dirOffs + 4; i++) {
                            int xa = i % 2;
                            int za = 1 - xa;
                            if (i % 4 >= 2) {
                                xa = -xa;
                                za = -za;
                            }

                            for (int j = 0; j < 3; j++) {
                                for (int k = 0; k < 4; k++) {
                                    for (int l = -1; l < 4; l++) {
                                        int xt = x + (k - 1) * xa + j * za;
                                        int yt = y + l;
                                        int zt = z + (k - 1) * za - j * xa;
                                        if (l < 0 && !level.getMaterial(xt, yt, zt).isSolid() || l >= 0 && !level.isEmptyTile(xt, yt, zt)) {
                                            continue label296;
                                        }
                                    }
                                }
                            }

                            double yd = y + 0.5 - e.y;
                            double dist = xd * xd + yd * yd + zd * zd;
                            if (closest < 0.0 || dist < closest) {
                                closest = dist;
                                xTarget = x;
                                yTarget = y;
                                zTarget = z;
                                dirTarget = i % 4;
                            }
                        }
                    }
                }
            }
        }

        if (closest < 0.0) {
            for (int x = xc - r; x <= xc + r; x++) {
                double xd = x + 0.5 - e.x;

                for (int z = zc - r; z <= zc + r; z++) {
                    double zd = z + 0.5 - e.z;

                    label233:
                    for (int y = 127; y >= 0; y--) {
                        if (level.isEmptyTile(x, y, z)) {
                            while (level.isEmptyTile(x, y - 1, z)) {
                                y--;
                            }

                            for (int i = dirOffs; i < dirOffs + 2; i++) {
                                int xa = i % 2;
                                int za = 1 - xa;

                                for (int j = 0; j < 4; j++) {
                                    for (int k = -1; k < 4; k++) {
                                        int xt = x + (j - 1) * xa;
                                        int yt = y + k;
                                        int zt = z + (j - 1) * za;
                                        if (k < 0 && !level.getMaterial(xt, yt, zt).isSolid() || k >= 0 && !level.isEmptyTile(xt, yt, zt)) {
                                            continue label233;
                                        }
                                    }
                                }

                                double yd = y + 0.5 - e.y;
                                double dist = xd * xd + yd * yd + zd * zd;
                                if (closest < 0.0 || dist < closest) {
                                    closest = dist;
                                    xTarget = x;
                                    yTarget = y;
                                    zTarget = z;
                                    dirTarget = i % 2;
                                }
                            }
                        }
                    }
                }
            }
        }

        int dir = dirTarget;
        int x0 = xTarget;
        int y0 = yTarget;
        int z0 = zTarget;
        int xa = dir % 2;
        int za = 1 - xa;
        if (dir % 4 >= 2) {
            xa = -xa;
            za = -za;
        }

        if (closest < 0.0) {
            if (yTarget < 70) {
                yTarget = 70;
            }

            if (yTarget > 118) {
                yTarget = 118;
            }

            y0 = yTarget;

            for (int i = -1; i <= 1; i++) {
                for (int j = 1; j < 3; j++) {
                    for (int k = -1; k < 3; k++) {
                        int x = x0 + (j - 1) * xa + i * za;
                        int y = y0 + k;
                        int z = z0 + (j - 1) * za - i * xa;
                        boolean border = k < 0;
                        level.setTile(x, y, z, border ? Tile.obsidian.id : 0);
                    }
                }
            }
        }

        for (int i = 0; i < 4; i++) {
            level.noNeighborUpdate = true;

            for (int j = 0; j < 4; j++) {
                for (int k = -1; k < 4; k++) {
                    int x = x0 + (j - 1) * xa;
                    int y = y0 + k;
                    int z = z0 + (j - 1) * za;
                    boolean border = j == 0 || j == 3 || k == -1 || k == 3;
                    level.setTile(x, y, z, border ? Tile.obsidian.id : Tile.portalTile.id);
                }
            }

            level.noNeighborUpdate = false;

            for (int j = 0; j < 4; j++) {
                for (int k = -1; k < 4; k++) {
                    int x = x0 + (j - 1) * xa;
                    int y = y0 + k;
                    int z = z0 + (j - 1) * za;
                    level.updateNeighborsAt(x, y, z, level.getTile(x, y, z));
                }
            }
        }

        return true;
    }
}
