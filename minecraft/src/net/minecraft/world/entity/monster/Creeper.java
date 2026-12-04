package net.minecraft.world.entity.monster;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Lightning;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;

public class Creeper extends Monster {
    int swell;
    int oldSwell;

    public Creeper(Level level) {
        super(level);
        this.textureName = "/mob/creeper.png";
    }

    protected void defineSynchedData() {
        super.defineSynchedData();
        this.entityData.define(16, (byte)-1);
        this.entityData.define(17, (byte)0);
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
        if (this.entityData.getByte(17) == 1) {
            entityTag.putBoolean("powered", true);
        }
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
        this.entityData.set(17, (byte)(tag.getBoolean("powered") ? 1 : 0));
    }

    protected void checkCantSeeTarget(Entity target, float d) {
        if (!this.level.isOnline) {
            if (this.swell > 0) {
                this.setSwellDir(-1);
                this.swell--;
                if (this.swell < 0) {
                    this.swell = 0;
                }
            }
        }
    }

    public void tick() {
        this.oldSwell = this.swell;
        if (this.level.isOnline) {
            int swellDir = this.getSwellDir();
            if (swellDir > 0 && this.swell == 0) {
                this.level.playSound(this, "random.fuse", 1.0F, 0.5F);
            }

            this.swell += swellDir;
            if (this.swell < 0) {
                this.swell = 0;
            }

            if (this.swell >= 30) {
                this.swell = 30;
            }
        }

        super.tick();
        if (this.attackTarget == null && this.swell > 0) {
            this.setSwellDir(-1);
            this.swell--;
            if (this.swell < 0) {
                this.swell = 0;
            }
        }
    }

    protected String getHurtSound() {
        return "mob.creeper";
    }

    protected String getDeathSound() {
        return "mob.creeperdeath";
    }

    public void die(Entity source) {
        super.die(source);
        if (source instanceof Skeleton) {
            this.spawnAtLocation(Item.record_01.id + this.random.nextInt(2), 1);
        }
    }

    protected void checkHurtTarget(Entity target, float d) {
        if (!this.level.isOnline) {
            int swellDir = this.getSwellDir();
            if (swellDir <= 0 && d < 3.0F || swellDir > 0 && d < 7.0F) {
                if (this.swell == 0) {
                    this.level.playSound(this, "random.fuse", 1.0F, 0.5F);
                }

                this.setSwellDir(1);
                this.swell++;
                if (this.swell >= 30) {
                    if (this.isPowered()) {
                        this.level.explode(this, this.x, this.y, this.z, 6.0F);
                    } else {
                        this.level.explode(this, this.x, this.y, this.z, 3.0F);
                    }

                    this.remove();
                }

                this.holdGround = true;
            } else {
                this.setSwellDir(-1);
                this.swell--;
                if (this.swell < 0) {
                    this.swell = 0;
                }
            }
        }
    }

    public boolean isPowered() {
        return this.entityData.getByte(17) == 1;
    }

    public float getSwelling(float a) {
        return (this.oldSwell + (this.swell - this.oldSwell) * a) / 28.0F;
    }

    protected int getDeathLoot() {
        return Item.sulphur.id;
    }

    private int getSwellDir() {
        return this.entityData.getByte(16);
    }

    private void setSwellDir(int dir) {
        this.entityData.set(16, (byte)dir);
    }

    public void lightningHit(Lightning lightning) {
        super.lightningHit(lightning);
        this.entityData.set(17, (byte)1);
    }
}
