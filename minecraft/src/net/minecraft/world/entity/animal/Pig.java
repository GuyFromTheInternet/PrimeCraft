package net.minecraft.world.entity.animal;

import com.mojang.nbt.CompoundTag;
import net.minecraft.stats.Achievements;
import net.minecraft.world.entity.Lightning;
import net.minecraft.world.entity.monster.PigZombie;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;

public class Pig extends Animal {
    public Pig(Level level) {
        super(level);
        this.textureName = "/mob/pig.png";
        this.setSize(0.9F, 0.9F);
    }

    protected void defineSynchedData() {
        this.entityData.define(16, (byte)0);
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
        entityTag.putBoolean("Saddle", this.hasSaddle());
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
        this.setSaddle(tag.getBoolean("Saddle"));
    }

    protected String getAmbientSound() {
        return "mob.pig";
    }

    protected String getHurtSound() {
        return "mob.pig";
    }

    protected String getDeathSound() {
        return "mob.pigdeath";
    }

    public boolean interact(Player player) {
        if (!this.hasSaddle() || this.level.isOnline || this.rider != null && this.rider != player) {
            return false;
        }

        player.ride(this);
        return true;
    }

    protected int getDeathLoot() {
        return this.onFire > 0 ? Item.porkChop_cooked.id : Item.porkChop_raw.id;
    }

    public boolean hasSaddle() {
        return (this.entityData.getByte(16) & 1) != 0;
    }

    public void setSaddle(boolean value) {
        if (value) {
            this.entityData.set(16, (byte)1);
        } else {
            this.entityData.set(16, (byte)0);
        }
    }

    public void lightningHit(Lightning lightning) {
        if (!this.level.isOnline) {
            PigZombie e = new PigZombie(this.level);
            e.moveTo(this.x, this.y, this.z, this.yRot, this.xRot);
            this.level.addEntity(e);
            this.remove();
        }
    }

    protected void causeFallDamage(float distance) {
        super.causeFallDamage(distance);
        if (distance > 5.0F && this.rider instanceof Player) {
            ((Player)this.rider).awardStat(Achievements.flyPig);
        }
    }
}
