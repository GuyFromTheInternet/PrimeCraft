package net.minecraft.world.entity.animal;

import com.mojang.nbt.CompoundTag;
import java.util.List;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.projectile.Arrow;
import net.minecraft.world.item.FoodItem;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.pathfinder.Path;
import net.minecraft.world.phys.AABB;
import util.Mth;

public class Wolf extends Animal {
    private boolean wantsItem = false;
    private float headTilt;
    private float headTiltO;
    private boolean furWet;
    private boolean shaking;
    private float shakeTime;
    private float shakeTimeO;

    public Wolf(Level level) {
        super(level);
        this.textureName = "/mob/wolf.png";
        this.setSize(0.8F, 0.8F);
        this.runSpeed = 1.1F;
        this.health = 8;
    }

    protected void defineSynchedData() {
        super.defineSynchedData();
        this.entityData.define(16, (byte)0);
        this.entityData.define(17, "");
        this.entityData.define(18, new Integer(this.health));
    }

    protected boolean makeStepSound() {
        return false;
    }

    public String getTexture() {
        if (this.isTame()) {
            return "/mob/wolf_tame.png";
        } else {
            return this.isAngry() ? "/mob/wolf_angry.png" : super.getTexture();
        }
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        super.addAdditonalSaveData(entityTag);
        entityTag.putBoolean("Angry", this.isAngry());
        entityTag.putBoolean("Sitting", this.isSitting());
        if (this.getOwner() == null) {
            entityTag.putString("Owner", "");
        } else {
            entityTag.putString("Owner", this.getOwner());
        }
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        super.readAdditionalSaveData(tag);
        this.setAngry(tag.getBoolean("Angry"));
        this.setSitting(tag.getBoolean("Sitting"));
        String owner = tag.getString("Owner");
        if (owner.length() > 0) {
            this.setOwner(owner);
            this.setTame(true);
        }
    }

    protected boolean isShootable() {
        return !this.isTame();
    }

    protected String getAmbientSound() {
        if (this.isAngry()) {
            return "mob.wolf.growl";
        } else if (this.random.nextInt(3) == 0) {
            return this.isTame() && this.entityData.getInteger(18) < 10 ? "mob.wolf.whine" : "mob.wolf.panting";
        } else {
            return "mob.wolf.bark";
        }
    }

    protected String getHurtSound() {
        return "mob.wolf.hurt";
    }

    protected String getDeathSound() {
        return "mob.wolf.death";
    }

    protected float getSoundVolume() {
        return 0.4F;
    }

    protected int getDeathLoot() {
        return -1;
    }

    protected void updateAi() {
        super.updateAi();
        if (!this.holdGround && !this.isPathFinding() && this.isTame() && this.riding == null) {
            Player player = this.level.getPlayer(this.getOwner());
            if (player != null) {
                float dist = player.distanceTo(this);
                if (dist > 5.0F) {
                    this.goToOwner(player, dist);
                }
            } else if (!this.isWasInWater()) {
                this.setSitting(true);
            }
        } else if (this.attackTarget == null && !this.isPathFinding() && !this.isTame() && this.level.random.nextInt(100) == 0) {
            List list = this.level
                .getEntitiesOfClass(Sheep.class, AABB.newTemp(this.x, this.y, this.z, this.x + 1.0, this.y + 1.0, this.z + 1.0).grow(16.0, 4.0, 16.0));
            if (!list.isEmpty()) {
                this.setAttackTarget((Entity)list.get(this.level.random.nextInt(list.size())));
            }
        }

        if (this.isWasInWater()) {
            this.setSitting(false);
        }

        if (!this.level.isOnline) {
            this.entityData.set(18, this.health);
        }
    }

    public void aiStep() {
        super.aiStep();
        this.wantsItem = false;
        if (this.isLookingAtAnEntity() && !this.isPathFinding() && !this.isAngry()) {
            Entity e = this.getLookingAt();
            if (e instanceof Player) {
                Player player = (Player)e;
                ItemInstance item = player.inventory.getSelected();
                if (item != null) {
                    if (!this.isTame() && item.id == Item.bone.id) {
                        this.wantsItem = true;
                    } else if (this.isTame() && Item.items[item.id] instanceof FoodItem) {
                        this.wantsItem = ((FoodItem)Item.items[item.id]).isMeat();
                    }
                }
            }
        }

        if (!this.interpolateOnly && this.furWet && !this.shaking && !this.isPathFinding() && this.onGround) {
            this.shaking = true;
            this.shakeTime = 0.0F;
            this.shakeTimeO = 0.0F;
            this.level.broadcastEntityEvent(this, (byte)8);
        }
    }

    public void tick() {
        super.tick();
        this.headTiltO = this.headTilt;
        if (this.wantsItem) {
            this.headTilt = this.headTilt + (1.0F - this.headTilt) * 0.4F;
        } else {
            this.headTilt = this.headTilt + (0.0F - this.headTilt) * 0.4F;
        }

        if (this.wantsItem) {
            this.lookTime = 10;
        }

        if (this.isInWaterOrRainedOn()) {
            this.furWet = true;
            this.shaking = false;
            this.shakeTime = 0.0F;
            this.shakeTimeO = 0.0F;
        } else if ((this.furWet || this.shaking) && this.shaking) {
            if (this.shakeTime == 0.0F) {
                this.level.playSound(this, "mob.wolf.shake", this.getSoundVolume(), (this.random.nextFloat() - this.random.nextFloat()) * 0.2F + 1.0F);
            }

            this.shakeTimeO = this.shakeTime;
            this.shakeTime += 0.05F;
            if (this.shakeTimeO >= 2.0F) {
                this.furWet = false;
                this.shaking = false;
                this.shakeTimeO = 0.0F;
                this.shakeTime = 0.0F;
            }

            if (this.shakeTime > 0.4F) {
                float y0 = (float)this.bb.y0;
                int count = (int)(Mth.sin((this.shakeTime - 0.4F) * (float) Math.PI) * 7.0F);

                for (int i = 0; i < count; i++) {
                    float xo = (this.random.nextFloat() * 2.0F - 1.0F) * this.bbWidth * 0.5F;
                    float zo = (this.random.nextFloat() * 2.0F - 1.0F) * this.bbWidth * 0.5F;
                    this.level.addParticle("splash", this.x + xo, y0 + 0.8F, this.z + zo, this.xd, this.yd, this.zd);
                }
            }
        }
    }

    public boolean isFurWet() {
        return this.furWet;
    }

    public float getWetBrightness(float a) {
        return 0.75F + (this.shakeTimeO + (this.shakeTime - this.shakeTimeO) * a) / 2.0F * 0.25F;
    }

    public float getShakeAngle(float a, float offs) {
        float progress = (this.shakeTimeO + (this.shakeTime - this.shakeTimeO) * a + offs) / 1.8F;
        if (progress < 0.0F) {
            progress = 0.0F;
        } else if (progress > 1.0F) {
            progress = 1.0F;
        }

        return Mth.sin(progress * (float) Math.PI) * Mth.sin(progress * (float) Math.PI * 11.0F) * 0.15F * (float) Math.PI;
    }

    public float getHeadTilt(float a) {
        return (this.headTiltO + (this.headTilt - this.headTiltO) * a) * 0.15F * (float) Math.PI;
    }

    public float getHeadHeight() {
        return this.bbHeight * 0.8F;
    }

    protected int getMaxHeadXRot() {
        return this.isSitting() ? 20 : super.getMaxHeadXRot();
    }

    private void goToOwner(Entity e, float dist) {
        Path path = this.level.findPath(this, e, 16.0F);
        if (path == null && dist > 12.0F) {
            int x0 = Mth.floor(e.x) - 2;
            int z0 = Mth.floor(e.z) - 2;
            int y = Mth.floor(e.bb.y0);

            for (int i = 0; i <= 4; i++) {
                for (int j = 0; j <= 4; j++) {
                    if ((i < 1 || j < 1 || i > 3 || j > 3)
                        && this.level.isSolidTile(x0 + i, y - 1, z0 + j)
                        && !this.level.isSolidTile(x0 + i, y, z0 + j)
                        && !this.level.isSolidTile(x0 + i, y + 1, z0 + j)) {
                        this.moveTo(x0 + i + 0.5F, y, z0 + j + 0.5F, this.yRot, this.xRot);
                        return;
                    }
                }
            }
        } else {
            this.setPath(path);
        }
    }

    protected boolean shouldHoldGround() {
        return this.isSitting() || this.shaking;
    }

    public boolean hurt(Entity source, int dmg) {
        this.setSitting(false);
        if (source != null && !(source instanceof Player) && !(source instanceof Arrow)) {
            dmg = (dmg + 1) / 2;
        }

        if (!super.hurt(source, dmg)) {
            return false;
        }

        if (!this.isTame() && !this.isAngry()) {
            if (source instanceof Player) {
                this.setAngry(true);
                this.attackTarget = source;
            }

            if (source instanceof Arrow && ((Arrow)source).owner != null) {
                source = ((Arrow)source).owner;
            }

            if (source instanceof Mob) {
                for (Entity e : this.level
                    .getEntitiesOfClass(Wolf.class, AABB.newTemp(this.x, this.y, this.z, this.x + 1.0, this.y + 1.0, this.z + 1.0).grow(16.0, 4.0, 16.0))) {
                    Wolf wolf = (Wolf)e;
                    if (!wolf.isTame() && wolf.attackTarget == null) {
                        wolf.attackTarget = source;
                        if (source instanceof Player) {
                            wolf.setAngry(true);
                        }
                    }
                }
            }
        } else if (source != this && source != null) {
            if (this.isTame() && source instanceof Player && ((Player)source).name.equalsIgnoreCase(this.getOwner())) {
                return true;
            }

            this.attackTarget = source;
        }

        return true;
    }

    protected Entity findAttackTarget() {
        return this.isAngry() ? this.level.getNearestPlayer(this, 16.0) : null;
    }

    protected void checkHurtTarget(Entity target, float d) {
        if (!(d > 2.0F) || !(d < 6.0F) || this.random.nextInt(10) != 0) {
            if (d < 1.5 && target.bb.y1 > this.bb.y0 && target.bb.y0 < this.bb.y1) {
                this.attackTime = 20;
                byte damage = 2;
                if (this.isTame()) {
                    damage = 4;
                }

                target.hurt(this, damage);
            }
        } else if (this.onGround) {
            double xdd = target.x - this.x;
            double zdd = target.z - this.z;
            float dd = Mth.sqrt(xdd * xdd + zdd * zdd);
            this.xd = xdd / dd * 0.5 * 0.8F + this.xd * 0.2F;
            this.zd = zdd / dd * 0.5 * 0.8F + this.zd * 0.2F;
            this.yd = 0.4F;
        }
    }

    public boolean interact(Player player) {
        ItemInstance item = player.inventory.getSelected();
        if (!this.isTame()) {
            if (item != null && item.id == Item.bone.id && !this.isAngry()) {
                item.count--;
                if (item.count <= 0) {
                    player.inventory.setItem(player.inventory.selected, null);
                }

                if (!this.level.isOnline) {
                    if (this.random.nextInt(3) == 0) {
                        this.setTame(true);
                        this.setPath(null);
                        this.setSitting(true);
                        this.health = 20;
                        this.setOwner(player.name);
                        this.addTamingParticles(true);
                        this.level.broadcastEntityEvent(this, (byte)7);
                    } else {
                        this.addTamingParticles(false);
                        this.level.broadcastEntityEvent(this, (byte)6);
                    }
                }

                return true;
            }
        } else {
            if (item != null && Item.items[item.id] instanceof FoodItem) {
                FoodItem foodItem = (FoodItem)Item.items[item.id];
                if (foodItem.isMeat() && this.entityData.getInteger(18) < 20) {
                    item.count--;
                    if (item.count <= 0) {
                        player.inventory.setItem(player.inventory.selected, null);
                    }

                    this.heal(((FoodItem)Item.porkChop_raw).getNutrition());
                    return true;
                }
            }

            if (player.name.equalsIgnoreCase(this.getOwner())) {
                if (!this.level.isOnline) {
                    this.setSitting(!this.isSitting());
                    this.jumping = false;
                    this.setPath(null);
                }

                return true;
            }
        }

        return false;
    }

    void addTamingParticles(boolean tamed) {
        String id = "heart";
        if (!tamed) {
            id = "smoke";
        }

        for (int i = 0; i < 7; i++) {
            double xd = this.random.nextGaussian() * 0.02;
            double yd = this.random.nextGaussian() * 0.02;
            double zd = this.random.nextGaussian() * 0.02;
            this.level
                .addParticle(
                    id,
                    this.x + this.random.nextFloat() * this.bbWidth * 2.0F - this.bbWidth,
                    this.y + 0.5 + this.random.nextFloat() * this.bbHeight,
                    this.z + this.random.nextFloat() * this.bbWidth * 2.0F - this.bbWidth,
                    xd,
                    yd,
                    zd
                );
        }
    }

    public void handleEntityEvent(byte eventId) {
        if (eventId == 7) {
            this.addTamingParticles(true);
        } else if (eventId == 6) {
            this.addTamingParticles(false);
        } else if (eventId == 8) {
            this.shaking = true;
            this.shakeTime = 0.0F;
            this.shakeTimeO = 0.0F;
        } else {
            super.handleEntityEvent(eventId);
        }
    }

    public float getTailXRot() {
        if (this.isAngry()) {
            return 1.5393804F;
        } else {
            return this.isTame() ? (0.55F - (20 - this.entityData.getInteger(18)) * 0.02F) * (float) Math.PI : (float) (Math.PI / 5);
        }
    }

    public int getMaxSpawnClusterSize() {
        return 8;
    }

    public String getOwner() {
        return this.entityData.getString(17);
    }

    public void setOwner(String name) {
        this.entityData.set(17, name);
    }

    public boolean isSitting() {
        return (this.entityData.getByte(16) & 1) != 0;
    }

    public void setSitting(boolean value) {
        byte current = this.entityData.getByte(16);
        if (value) {
            this.entityData.set(16, (byte)(current | 1));
        } else {
            this.entityData.set(16, (byte)(current & -2));
        }
    }

    public boolean isAngry() {
        return (this.entityData.getByte(16) & 2) != 0;
    }

    public void setAngry(boolean value) {
        byte current = this.entityData.getByte(16);
        if (value) {
            this.entityData.set(16, (byte)(current | 2));
        } else {
            this.entityData.set(16, (byte)(current & -3));
        }
    }

    public boolean isTame() {
        return (this.entityData.getByte(16) & 4) != 0;
    }

    public void setTame(boolean value) {
        byte current = this.entityData.getByte(16);
        if (value) {
            this.entityData.set(16, (byte)(current | 4));
        } else {
            this.entityData.set(16, (byte)(current & -5));
        }
    }
}
