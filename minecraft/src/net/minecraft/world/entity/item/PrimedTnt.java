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
        // Where it was last tick, which it is drawn from until its first tick: where it is, as moveTo would set it.
        this.xOld = this.xo = x;
        this.yOld = this.yo = y;
        this.zOld = this.zo = z;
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

    /**
     * How white the block flashes, 0 to 1, a tick of the fuse in between (a): white for half of every ten ticks as in
     * b1.7.3, but coming on and going off in a moment (a tick and a half up, two and a half down) rather than at once.
     */
    public float getFlash(float a) {
        // Ticks since the fuse last stood at a whole ten; the flash is on from five to ten.
        float fuse = this.life + 1.0F - a;
        float since = -fuse - 10.0F * Mth.floor(-fuse / 10.0F);
        if (since < 2.5F) {
            since += 10.0F;
        }

        return smooth(4.25F, 5.75F, since) * (1.0F - smooth(8.75F, 11.25F, since));
    }

    private static float smooth(float from, float to, float x) {
        float t = Math.max(0.0F, Math.min(1.0F, (x - from) / (to - from)));
        return t * t * (3.0F - 2.0F * t);
    }
}
