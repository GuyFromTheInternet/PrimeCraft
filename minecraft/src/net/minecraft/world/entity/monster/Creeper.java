package net.minecraft.world.entity.monster;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Lightning;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import util.Mth;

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

    /**
     * How white it flashes as it swells, 0 to 1: on for every other tenth of the swelling as in b1.7.3, but coming on and
     * going off in a moment (about a tick up and a tick down) rather than at once.
     */
    public float getFlash(float a) {
        float step = this.getSwelling(a) * 10.0F;
        // Within each two tenths of the swelling, the flash is on in the second.
        float within = step - 2.0F * Mth.floor(step / 2.0F);
        if (within < 0.5F) {
            within += 2.0F;
        }

        return smooth(0.85F, 1.15F, within) * (1.0F - smooth(1.8F, 2.2F, within));
    }

    private static float smooth(float from, float to, float x) {
        float t = Math.max(0.0F, Math.min(1.0F, (x - from) / (to - from)));
        return t * t * (3.0F - 2.0F * t);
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
