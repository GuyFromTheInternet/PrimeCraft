package net.minecraft.world.level;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Random;
import java.util.Set;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class Explosion {
    public boolean fire = false;
    private Random random = new Random();
    private Level level;
    public double x;
    public double y;
    public double z;
    public Entity source;
    public float r;
    public Set<TilePos> toBlow = new HashSet<>();

    public Explosion(Level level, Entity source, double x, double y, double z, float r) {
        this.level = level;
        this.source = source;
        this.r = r;
        this.x = x;
        this.y = y;
        this.z = z;
    }

    public void explode() {
        float org = this.r;
        byte size = 16;

        for (int xx = 0; xx < size; xx++) {
            for (int yy = 0; yy < size; yy++) {
                for (int zz = 0; zz < size; zz++) {
                    if (xx == 0 || xx == size - 1 || yy == 0 || yy == size - 1 || zz == 0 || zz == size - 1) {
                        double xd = xx / (size - 1.0F) * 2.0F - 1.0F;
                        double yd = yy / (size - 1.0F) * 2.0F - 1.0F;
                        double zd = zz / (size - 1.0F) * 2.0F - 1.0F;
                        double d = Math.sqrt(xd * xd + yd * yd + zd * zd);
                        xd /= d;
                        yd /= d;
                        zd /= d;
                        float remainingPower = this.r * (0.7F + this.level.random.nextFloat() * 0.6F);
                        double xp = this.x;
                        double yp = this.y;
                        double zp = this.z;

                        for (float stepSize = 0.3F; remainingPower > 0.0F; remainingPower -= stepSize * 0.75F) {
                            int xt = Mth.floor(xp);
                            int yt = Mth.floor(yp);
                            int zt = Mth.floor(zp);
                            int t = this.level.getTile(xt, yt, zt);
                            if (t > 0) {
                                remainingPower -= (Tile.tiles[t].getExplosionResistance(this.source) + 0.3F) * stepSize;
                            }

                            if (remainingPower > 0.0F) {
                                this.toBlow.add(new TilePos(xt, yt, zt));
                            }

                            xp += xd * stepSize;
                            yp += yd * stepSize;
                            zp += zd * stepSize;
                        }
                    }
                }
            }
        }

        this.r *= 2.0F;
        int x0 = Mth.floor(this.x - this.r - 1.0);
        int x1 = Mth.floor(this.x + this.r + 1.0);
        int y0 = Mth.floor(this.y - this.r - 1.0);
        int y1 = Mth.floor(this.y + this.r + 1.0);
        int z0 = Mth.floor(this.z - this.r - 1.0);
        int z1 = Mth.floor(this.z + this.r + 1.0);
        List entities = this.level.getEntities(this.source, AABB.newTemp(x0, y0, z0, x1, y1, z1));
        Vec3 center = Vec3.newTemp(this.x, this.y, this.z);

        for (int i = 0; i < entities.size(); i++) {
            Entity e = (Entity)entities.get(i);
            double dist = e.distanceTo(this.x, this.y, this.z) / this.r;
            if (dist <= 1.0) {
                double xa = e.x - this.x;
                double ya = e.y - this.y;
                double za = e.z - this.z;
                double ida = Mth.sqrt(xa * xa + ya * ya + za * za);
                xa /= ida;
                ya /= ida;
                za /= ida;
                double sp = this.level.getSeenPercent(center, e.bb);
                double pow = (1.0 - dist) * sp;
                e.hurt(this.source, (int)((pow * pow + pow) / 2.0 * 8.0 * this.r + 1.0));
                double push = pow;
                e.xd += xa * push;
                e.yd += ya * push;
                e.zd += za * push;
            }
        }

        this.r = org;
        ArrayList toBlowArray = new ArrayList();
        toBlowArray.addAll(this.toBlow);
        if (this.fire) {
            for (int j = toBlowArray.size() - 1; j >= 0; j--) {
                TilePos tp = (TilePos)toBlowArray.get(j);
                int xt = tp.x;
                int yt = tp.y;
                int zt = tp.z;
                int tile = this.level.getTile(xt, yt, zt);
                int b = this.level.getTile(xt, yt - 1, zt);
                if (tile == 0 && Tile.solid[b] && this.random.nextInt(3) == 0) {
                    this.level.setTile(xt, yt, zt, Tile.fire.id);
                }
            }
        }
    }

    public void addParticles(boolean particles) {
        this.level
            .playSound(this.x, this.y, this.z, "random.explode", 4.0F, (1.0F + (this.level.random.nextFloat() - this.level.random.nextFloat()) * 0.2F) * 0.7F);
        ArrayList nearChunks = new ArrayList();
        nearChunks.addAll(this.toBlow);

        for (int i = nearChunks.size() - 1; i >= 0; i--) {
            TilePos tp = (TilePos)nearChunks.get(i);
            int xt = tp.x;
            int yt = tp.y;
            int zt = tp.z;
            int t = this.level.getTile(xt, yt, zt);
            if (particles) {
                double xa = xt + this.level.random.nextFloat();
                double ya = yt + this.level.random.nextFloat();
                double za = zt + this.level.random.nextFloat();
                double xd = xa - this.x;
                double yd = ya - this.y;
                double zd = za - this.z;
                double invdd = Mth.sqrt(xd * xd + yd * yd + zd * zd);
                xd /= invdd;
                yd /= invdd;
                zd /= invdd;
                double speed = 0.5 / (invdd / this.r + 0.1);
                speed *= this.level.random.nextFloat() * this.level.random.nextFloat() + 0.3F;
                xd *= speed;
                yd *= speed;
                zd *= speed;
                this.level.addParticle("explode", (xa + this.x * 1.0) / 2.0, (ya + this.y * 1.0) / 2.0, (za + this.z * 1.0) / 2.0, xd, yd, zd);
                this.level.addParticle("smoke", xa, ya, za, xd, yd, zd);
            }

            if (t > 0) {
                Tile.tiles[t].spawnResources(this.level, xt, yt, zt, this.level.getData(xt, yt, zt), 0.3F);
                this.level.setTile(xt, yt, zt, 0);
                Tile.tiles[t].wasExploded(this.level, xt, yt, zt);
            }
        }
    }
}
