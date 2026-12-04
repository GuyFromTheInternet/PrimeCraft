package net.minecraft.world.entity.monster;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.projectile.Arrow;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import util.Mth;

public class Skeleton extends Monster {
    private static final ItemInstance bow = new ItemInstance(Item.bow, 1);

    public Skeleton(Level level) {
        super(level);
        this.textureName = "/mob/skeleton.png";
    }

    protected String getAmbientSound() {
        return "mob.skeleton";
    }

    protected String getHurtSound() {
        return "mob.skeletonhurt";
    }

    protected String getDeathSound() {
        return "mob.skeletonhurt";
    }

    public void aiStep() {
        if (this.level.isDay()) {
            float br = this.getBrightness(1.0F);
            if (br > 0.5F
                && this.level.canSeeSky(Mth.floor(this.x), Mth.floor(this.y), Mth.floor(this.z))
                && this.random.nextFloat() * 30.0F < (br - 0.4F) * 2.0F) {
                this.onFire = 300;
            }
        }

        super.aiStep();
    }

    protected void checkHurtTarget(Entity target, float d) {
        if (d < 10.0F) {
            double xd = target.x - this.x;
            double zd = target.z - this.z;
            if (this.attackTime == 0) {
                Arrow arrow = new Arrow(this.level, this);
                arrow.y += 1.4F;
                double yd = target.y + target.getHeadHeight() - 0.2F - arrow.y;
                float yo = Mth.sqrt(xd * xd + zd * zd) * 0.2F;
                this.level.playSound(this, "random.bow", 1.0F, 1.0F / (this.random.nextFloat() * 0.4F + 0.8F));
                this.level.addEntity(arrow);
                arrow.shoot(xd, yd + yo, zd, 0.6F, 12.0F);
                this.attackTime = 30;
            }

            this.yRot = (float)(Math.atan2(zd, xd) * 180.0 / (float) Math.PI) - 90.0F;
            this.holdGround = true;
        }
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
    }

    protected int getDeathLoot() {
        return Item.arrow.id;
    }

    protected void dropDeathLoot() {
        int count = this.random.nextInt(3);

        for (int i = 0; i < count; i++) {
            this.spawnAtLocation(Item.arrow.id, 1);
        }

        count = this.random.nextInt(3);

        for (int i = 0; i < count; i++) {
            this.spawnAtLocation(Item.bone.id, 1);
        }
    }

    public ItemInstance getCarriedItem() {
        return bow;
    }
}
