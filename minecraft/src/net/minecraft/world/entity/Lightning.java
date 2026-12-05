package net.minecraft.world.entity;

import com.mojang.nbt.CompoundTag;
import java.util.List;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class Lightning extends LevelEntity {
    private int life;
    public long shapeSeed = 0L;
    private int flashesLeft;

    public Lightning(Level level, double x, double y, double z) {
        super(level);
        this.moveTo(x, y, z, 0.0F, 0.0F);
        this.life = 2;
        this.shapeSeed = this.random.nextLong();
        this.flashesLeft = this.random.nextInt(3) + 1;
        if (level.difficulty >= 2 && level.hasChunksAt(Mth.floor(x), Mth.floor(y), Mth.floor(z), 10)) {
            int xt = Mth.floor(x);
            int yt = Mth.floor(y);
            int zt = Mth.floor(z);
            if (level.getTile(xt, yt, zt) == 0 && Tile.fire.mayPlace(level, xt, yt, zt)) {
                level.setTile(xt, yt, zt, Tile.fire.id);
            }

            for (int i = 0; i < 4; i++) {
                yt = Mth.floor(x) + this.random.nextInt(3) - 1;
                zt = Mth.floor(y) + this.random.nextInt(3) - 1;
                int zz = Mth.floor(z) + this.random.nextInt(3) - 1;
                if (level.getTile(yt, zt, zz) == 0 && Tile.fire.mayPlace(level, yt, zt, zz)) {
                    level.setTile(yt, zt, zz, Tile.fire.id);
                }
            }
        }
    }

    /** Whether the bolt is striking now; between its flashes it is gone for a moment. */
    public boolean isFlashing() {
        return this.life >= 0;
    }

    public void tick() {
        super.tick();
        if (this.life == 2) {
            this.level.playSound(this.x, this.y, this.z, "ambient.weather.thunder", 10000.0F, 0.8F + this.random.nextFloat() * 0.2F);
            this.level.playSound(this.x, this.y, this.z, "random.explode", 2.0F, 0.5F + this.random.nextFloat() * 0.2F);
        }

        this.life--;
        if (this.life < 0) {
            if (this.flashesLeft == 0) {
                this.remove();
            } else if (this.life < -this.random.nextInt(10)) {
                this.flashesLeft--;
                this.life = 1;
                this.shapeSeed = this.random.nextLong();
                if (this.level.hasChunksAt(Mth.floor(this.x), Mth.floor(this.y), Mth.floor(this.z), 10)) {
                    int x = Mth.floor(this.x);
                    int y = Mth.floor(this.y);
                    int z = Mth.floor(this.z);
                    if (this.level.getTile(x, y, z) == 0 && Tile.fire.mayPlace(this.level, x, y, z)) {
                        this.level.setTile(x, y, z, Tile.fire.id);
                    }
                }
            }
        }

        if (this.life >= 0) {
            double r = 3.0;
            List list = this.level.getEntities(this, AABB.newTemp(this.x - r, this.y - r, this.z - r, this.x + r, this.y + 6.0 + r, this.z + r));

            for (int i = 0; i < list.size(); i++) {
                Entity e = (Entity)list.get(i);
                e.lightningHit(this);
            }

            this.level.lightningFlash = 2;
        }
    }

    protected void defineSynchedData() {
    }

    protected void readAdditionalSaveData(CompoundTag tag) {
    }

    protected void addAdditonalSaveData(CompoundTag entityTag) {
    }

    public boolean shouldRender(Vec3 c) {
        return this.life >= 0;
    }
}
