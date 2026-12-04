package net.minecraft.world.entity.item;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import util.Mth;

public class PrimedTnt extends Entity {
    public int life = 0;

    public PrimedTnt(Level level) {
        super(level);
        this.blocksBuilding = true;
        this.setSize(0.98F, 0.98F);
        this.heightOffset = this.bbHeight / 2.0F;
    }

    public PrimedTnt(Level level, double x, double y, double z) {
        this(level);
        this.setPos(x, y, z);
        float rot = (float)(Math.random() * (float) Math.PI * 2.0);
        this.xd = -Mth.sin(rot * (float) Math.PI / 180.0F) * 0.02F;
        this.yd = 0.2F;
        this.zd = -Mth.cos(rot * (float) Math.PI / 180.0F) * 0.02F;
        this.life = 80;
        this.xo = x;
        this.yo = y;
        this.zo = z;
    }

    protected void defineSynchedData() {
    }

    protected boolean makeStepSound() {
        return false;
    }

    public boolean isPickable() {
        return !this.removed;
    }

    public void tick() {
        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        this.yd -= 0.04F;
        this.move(this.xd, this.yd, this.zd);
        this.xd *= 0.98F;
        this.yd *= 0.98F;
        this.zd *= 0.98F;
        if (this.onGround) {
            this.xd *= 0.7F;
            this.zd *= 0.7F;
            this.yd *= -0.5;
        }

        if (this.life-- <= 0) {
            if (!this.level.isOnline) {
                this.remove();
                this.explode();
            } else {
                this.remove();
            }
        } else {
            this.level.addParticle("smoke", this.x, this.y + 0.5, this.z, 0.0, 0.0, 0.0);
        }
    }

    private void explode() {
        float r = 4.0F;
        this.level.explode(null, this.x, this.y, this.z, r);
    }

    protected void addAdditonalSaveData(CompoundTag entityTag) {
        entityTag.putByte("Fuse", (byte)this.life);
    }

    protected void readAdditionalSaveData(CompoundTag tag) {
        this.life = tag.getByte("Fuse");
    }

    public float getShadowHeightOffs() {
        return 0.0F;
    }
}
