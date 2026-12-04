package net.minecraft.world.entity.monster;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import util.Mth;

public class Spider extends Monster {
    public Spider(Level level) {
        super(level);
        this.textureName = "/mob/spider.png";
        this.setSize(1.4F, 0.9F);
        this.runSpeed = 0.8F;
    }

    public double getRideHeight() {
        return this.bbHeight * 0.75 - 0.5;
    }

    protected boolean makeStepSound() {
        return false;
    }

    protected Entity findAttackTarget() {
        float br = this.getBrightness(1.0F);
        if (br < 0.5F) {
            double maxDist = 16.0;
            return this.level.getNearestPlayer(this, maxDist);
        } else {
            return null;
        }
    }

    protected String getAmbientSound() {
        return "mob.spider";
    }

    protected String getHurtSound() {
        return "mob.spider";
    }

    protected String getDeathSound() {
        return "mob.spiderdeath";
    }

    protected void checkHurtTarget(Entity target, float d) {
        float br = this.getBrightness(1.0F);
        if (br > 0.5F && this.random.nextInt(100) == 0) {
            this.attackTarget = null;
        } else {
            if (!(d > 2.0F) || !(d < 6.0F) || this.random.nextInt(10) != 0) {
                super.checkHurtTarget(target, d);
            } else if (this.onGround) {
                double xdd = target.x - this.x;
                double zdd = target.z - this.z;
                float dd = Mth.sqrt(xdd * xdd + zdd * zdd);
                this.xd = xdd / dd * 0.5 * 0.8F + this.xd * 0.2F;
                this.zd = zdd / dd * 0.5 * 0.8F + this.zd * 0.2F;
                this.yd = 0.4F;
            }
        }
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
    }

    protected int getDeathLoot() {
        return Item.string.id;
    }

    public boolean onLadder() {
        return this.horizontalCollision;
    }
}
