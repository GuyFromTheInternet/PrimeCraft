package net.minecraft.world.entity.animal;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import util.Mth;

public class Squid extends WaterAnimal {
    public float xBodyRot = 0.0F;
    public float xBodyRotO = 0.0F;
    public float zBodyRot = 0.0F;
    public float zBodyRotO = 0.0F;
    public float tentacleMovement = 0.0F;
    public float oldTentacleMovement = 0.0F;
    public float tentacleAngle = 0.0F;
    public float oldTentacleAngle = 0.0F;
    private float speed = 0.0F;
    private float tentacleSpeed = 0.0F;
    private float rotateSpeed = 0.0F;
    private float tx = 0.0F;
    private float ty = 0.0F;
    private float tz = 0.0F;

    public Squid(Level level) {
        super(level);
        this.textureName = "/mob/squid.png";
        this.setSize(0.95F, 0.95F);
        this.tentacleSpeed = 1.0F / (this.random.nextFloat() + 1.0F) * 0.2F;
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
    }

    protected String getAmbientSound() {
        return null;
    }

    protected String getHurtSound() {
        return null;
    }

    protected String getDeathSound() {
        return null;
    }

    protected float getSoundVolume() {
        return 0.4F;
    }

    protected int getDeathLoot() {
        return 0;
    }

    protected void dropDeathLoot() {
        int count = this.random.nextInt(3) + 1;

        for (int i = 0; i < count; i++) {
            this.spawnAtLocation(new ItemInstance(Item.dye_powder, 1, 0), 0.0F);
        }
    }

    public boolean interact(Player player) {
        return false;
    }

    public boolean isWasInWater() {
        return this.level.checkAndHandleWater(this.bb.grow(0.0, -0.6F, 0.0), Material.water, this);
    }

    public void aiStep() {
        super.aiStep();
        this.xBodyRotO = this.xBodyRot;
        this.zBodyRotO = this.zBodyRot;
        this.oldTentacleMovement = this.tentacleMovement;
        this.oldTentacleAngle = this.tentacleAngle;
        this.tentacleMovement = this.tentacleMovement + this.tentacleSpeed;
        if (this.tentacleMovement > (float) (Math.PI * 2)) {
            this.tentacleMovement -= (float) (Math.PI * 2);
            if (this.random.nextInt(10) == 0) {
                this.tentacleSpeed = 1.0F / (this.random.nextFloat() + 1.0F) * 0.2F;
            }
        }

        if (this.isWasInWater()) {
            if (this.tentacleMovement < (float) Math.PI) {
                float a = this.tentacleMovement / (float) Math.PI;
                this.tentacleAngle = Mth.sin(a * a * (float) Math.PI) * (float) Math.PI * 0.25F;
                if (a > 0.75) {
                    this.speed = 1.0F;
                    this.rotateSpeed = 1.0F;
                } else {
                    this.rotateSpeed *= 0.8F;
                }
            } else {
                this.tentacleAngle = 0.0F;
                this.speed *= 0.9F;
                this.rotateSpeed *= 0.99F;
            }

            if (!this.interpolateOnly) {
                this.xd = this.tx * this.speed;
                this.yd = this.ty * this.speed;
                this.zd = this.tz * this.speed;
            }

            float dd = Mth.sqrt(this.xd * this.xd + this.zd * this.zd);
            this.yBodyRot = this.yBodyRot + (-((float)Math.atan2(this.xd, this.zd)) * 180.0F / (float) Math.PI - this.yBodyRot) * 0.1F;
            this.yRot = this.yBodyRot;
            this.zBodyRot = this.zBodyRot + (float) Math.PI * this.rotateSpeed * 1.5F;
            this.xBodyRot = this.xBodyRot + (-((float)Math.atan2(dd, this.yd)) * 180.0F / (float) Math.PI - this.xBodyRot) * 0.1F;
        } else {
            this.tentacleAngle = Mth.abs(Mth.sin(this.tentacleMovement)) * (float) Math.PI * 0.25F;
            if (!this.interpolateOnly) {
                this.xd = 0.0;
                this.yd -= 0.08;
                this.yd *= 0.98F;
                this.zd = 0.0;
            }

            this.xBodyRot = (float)(this.xBodyRot + (-90.0F - this.xBodyRot) * 0.02);
        }
    }

    public void travel(float xa, float ya) {
        this.move(this.xd, this.yd, this.zd);
    }

    protected void updateAi() {
        if (this.random.nextInt(50) == 0 || !this.wasInWater || this.tx == 0.0F && this.ty == 0.0F && this.tz == 0.0F) {
            float angle = this.random.nextFloat() * (float) Math.PI * 2.0F;
            this.tx = Mth.cos(angle) * 0.2F;
            this.ty = -0.1F + this.random.nextFloat() * 0.2F;
            this.tz = Mth.sin(angle) * 0.2F;
        }

        this.checkDespawn();
    }
}
