package net.minecraft.world.entity.item;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.SandTile;
import util.Mth;

public class FallingTile extends Entity {
    public int tile;
    public int time = 0;

    public FallingTile(Level level) {
        super(level);
    }

    public FallingTile(Level level, double x, double y, double z, int tile) {
        super(level);
        this.tile = tile;
        this.blocksBuilding = true;
        this.setSize(0.98F, 0.98F);
        this.heightOffset = this.bbHeight / 2.0F;
        this.setPos(x, y, z);
        this.xd = 0.0;
        this.yd = 0.0;
        this.zd = 0.0;
        this.xo = x;
        this.yo = y;
        this.zo = z;
    }

    protected boolean makeStepSound() {
        return false;
    }

    protected void defineSynchedData() {
    }

    public boolean isPickable() {
        return !this.removed;
    }

    public void tick() {
        if (this.tile == 0) {
            this.remove();
        } else {
            this.xo = this.x;
            this.yo = this.y;
            this.zo = this.z;
            this.time++;
            this.yd -= 0.04F;
            this.move(this.xd, this.yd, this.zd);
            this.xd *= 0.98F;
            this.yd *= 0.98F;
            this.zd *= 0.98F;
            int xt = Mth.floor(this.x);
            int yt = Mth.floor(this.y);
            int zt = Mth.floor(this.z);
            if (this.level.getTile(xt, yt, zt) == this.tile) {
                this.level.setTile(xt, yt, zt, 0);
            }

            if (this.onGround) {
                this.xd *= 0.7F;
                this.zd *= 0.7F;
                this.yd *= -0.5;
                this.remove();
                if ((
                        !this.level.mayPlace(this.tile, xt, yt, zt, true, 1)
                            || SandTile.isFree(this.level, xt, yt - 1, zt)
                            || !this.level.setTile(xt, yt, zt, this.tile)
                    )
                    && !this.level.isOnline) {
                    this.spawnAtLocation(this.tile, 1);
                }
            } else if (this.time > 100 && !this.level.isOnline) {
                this.spawnAtLocation(this.tile, 1);
                this.remove();
            }
        }
    }

    protected void addAdditonalSaveData(CompoundTag tag) {
        tag.putByte("Tile", (byte)this.tile);
    }

    protected void readAdditionalSaveData(CompoundTag tag) {
        this.tile = tag.getByte("Tile") & 255;
    }

    public float getShadowHeightOffs() {
        return 0.0F;
    }

    public Level getLevel() {
        return this.level;
    }
}
