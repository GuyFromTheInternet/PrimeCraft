package net.minecraft.world.entity.monster;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.PathfinderMob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightLayer;
import util.Mth;

public class Monster extends PathfinderMob implements Enemy {
    protected int attackDamage = 2;

    public Monster(Level level) {
        super(level);
        this.health = 20;
    }

    public void aiStep() {
        float br = this.getBrightness(1.0F);
        if (br > 0.5F) {
            this.noActionTime += 2;
        }

        super.aiStep();
    }

    public void tick() {
        super.tick();
        if (!this.level.isOnline && this.level.difficulty == 0) {
            this.remove();
        }
    }

    protected Entity findAttackTarget() {
        Player player = this.level.getNearestPlayer(this, 16.0);
        return player != null && this.canSee(player) ? player : null;
    }

    public boolean hurt(Entity sourceEntity, int dmg) {
        if (super.hurt(sourceEntity, dmg)) {
            if (this.rider != sourceEntity && this.riding != sourceEntity) {
                if (sourceEntity != this) {
                    this.attackTarget = sourceEntity;
                }

                return true;
            } else {
                return true;
            }
        } else {
            return false;
        }
    }

    protected void checkHurtTarget(Entity target, float distance) {
        if (this.attackTime <= 0 && distance < 2.0F && target.bb.y1 > this.bb.y0 && target.bb.y0 < this.bb.y1) {
            this.attackTime = 20;
            target.hurt(this, this.attackDamage);
        }
    }

    protected float getWalkTargetValue(int x, int y, int z) {
        return 0.5F - this.level.getBrightness(x, y, z);
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
    }

    public boolean canSpawn() {
        int xt = Mth.floor(this.x);
        int yt = Mth.floor(this.bb.y0);
        int zt = Mth.floor(this.z);
        if (this.level.getBrightness(LightLayer.Sky, xt, yt, zt) > this.random.nextInt(32)) {
            return false;
        }

        int br = this.level.getRawBrightness(xt, yt, zt);
        if (this.level.isThundering()) {
            int tmp = this.level.skyDarken;
            this.level.skyDarken = 10;
            br = this.level.getRawBrightness(xt, yt, zt);
            this.level.skyDarken = tmp;
        }

        return br <= this.random.nextInt(8) && super.canSpawn();
    }
}
