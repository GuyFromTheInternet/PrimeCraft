package net.minecraft.world.level.levelgen.feature;

import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class OreFeature extends Feature {
    private int tile;
    private int count;

    public OreFeature(int tile, int count) {
        this.tile = tile;
        this.count = count;
    }

    public boolean place(Level level, Random random, int x, int y, int z) {
        float dir = random.nextFloat() * (float) Math.PI;
        double x0 = x + 8 + Mth.sin(dir) * this.count / 8.0F;
        double x1 = x + 8 - Mth.sin(dir) * this.count / 8.0F;
        double z0 = z + 8 + Mth.cos(dir) * this.count / 8.0F;
        double z1 = z + 8 - Mth.cos(dir) * this.count / 8.0F;
        double y0 = y + random.nextInt(3) + 2;
        double y1 = y + random.nextInt(3) + 2;

        for (int D = 0; D <= this.count; D++) {
            double xx = x0 + (x1 - x0) * D / this.count;
            double yy = y0 + (y1 - y0) * D / this.count;
            double zz = z0 + (z1 - z0) * D / this.count;
            double ss = random.nextDouble() * this.count / 16.0;
            double r = (Mth.sin(D * (float) Math.PI / this.count) + 1.0F) * ss + 1.0;
            double hr = (Mth.sin(D * (float) Math.PI / this.count) + 1.0F) * ss + 1.0;
            int xt0 = Mth.floor(xx - r / 2.0);
            int yt0 = Mth.floor(yy - hr / 2.0);
            int zt0 = Mth.floor(zz - r / 2.0);
            int xt1 = Mth.floor(xx + r / 2.0);
            int yt1 = Mth.floor(yy + hr / 2.0);
            int zt1 = Mth.floor(zz + r / 2.0);

            for (int x2 = xt0; x2 <= xt1; x2++) {
                double xd = (x2 + 0.5 - xx) / (r / 2.0);
                if (xd * xd < 1.0) {
                    for (int y2 = yt0; y2 <= yt1; y2++) {
                        double yd = (y2 + 0.5 - yy) / (hr / 2.0);
                        if (xd * xd + yd * yd < 1.0) {
                            for (int z2 = zt0; z2 <= zt1; z2++) {
                                double zd = (z2 + 0.5 - zz) / (r / 2.0);
                                if (xd * xd + yd * yd + zd * zd < 1.0 && level.getTile(x2, y2, z2) == Tile.rock.id) {
                                    level.setTileNoUpdate(x2, y2, z2, this.tile);
                                }
                            }
                        }
                    }
                }
            }
        }

        return true;
    }
}
