package net.minecraft.world.entity.monster;

import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.FlyingMob;
import net.minecraft.world.entity.projectile.Fireball;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class Ghast extends FlyingMob implements Enemy {
    public int floatDuration = 0;
    public double xTarget;
    public double yTarget;
    public double zTarget;
    private Entity target = null;
    private int retargetTime = 0;
    public int oCharge = 0;
    public int charge = 0;

    public Ghast(Level level) {
        super(level);
        this.textureName = "/mob/ghast.png";
        this.setSize(4.0F, 4.0F);
        this.fireImmune = true;
    }

    protected void defineSynchedData() {
        super.defineSynchedData();
        this.entityData.define(16, (byte)0);
    }

    public void tick() {
        super.tick();
        byte current = this.entityData.getByte(16);
        this.textureName = current == 1 ? "/mob/ghast_fire.png" : "/mob/ghast.png";
    }

    protected void updateAi() {
        if (!this.level.isOnline && this.level.difficulty == 0) {
            this.remove();
        }

        this.checkDespawn();
        this.oCharge = this.charge;
        double xd = this.xTarget - this.x;
        double yd = this.yTarget - this.y;
        double zd = this.zTarget - this.z;
        double dd = Mth.sqrt(xd * xd + yd * yd + zd * zd);
        if (dd < 1.0 || dd > 60.0) {
            this.xTarget = this.x + (this.random.nextFloat() * 2.0F - 1.0F) * 16.0F;
            this.yTarget = this.y + (this.random.nextFloat() * 2.0F - 1.0F) * 16.0F;
            this.zTarget = this.z + (this.random.nextFloat() * 2.0F - 1.0F) * 16.0F;
        }

        if (this.floatDuration-- <= 0) {
            this.floatDuration = this.floatDuration + this.random.nextInt(5) + 2;
            if (this.canReach(this.xTarget, this.yTarget, this.zTarget, dd)) {
                this.xd += xd / dd * 0.1;
                this.yd += yd / dd * 0.1;
                this.zd += zd / dd * 0.1;
            } else {
                this.xTarget = this.x;
                this.yTarget = this.y;
                this.zTarget = this.z;
            }
        }

        if (this.target != null && this.target.removed) {
            this.target = null;
        }

        if (this.target == null || this.retargetTime-- <= 0) {
            this.target = this.level.getNearestPlayer(this, 100.0);
            if (this.target != null) {
                this.retargetTime = 20;
            }
        }

        double maxDist = 64.0;
        if (this.target != null && this.target.distanceToSqr(this) < maxDist * maxDist) {
            double xdd = this.target.x - this.x;
            double ydd = this.target.bb.y0 + this.target.bbHeight / 2.0F - (this.y + this.bbHeight / 2.0F);
            double zdd = this.target.z - this.z;
            this.yBodyRot = this.yRot = -((float)Math.atan2(xdd, zdd)) * 180.0F / (float) Math.PI;
            if (this.canSee(this.target)) {
                if (this.charge == 10) {
                    this.level.playSound(this, "mob.ghast.charge", this.getSoundVolume(), (this.random.nextFloat() - this.random.nextFloat()) * 0.2F + 1.0F);
                }

                this.charge++;
                if (this.charge == 20) {
                    this.level.playSound(this, "mob.ghast.fireball", this.getSoundVolume(), (this.random.nextFloat() - this.random.nextFloat()) * 0.2F + 1.0F);
                    Fireball fireball = new Fireball(this.level, this, xdd, ydd, zdd);
                    double d = 4.0;
                    Vec3 p = this.getViewVector(1.0F);
                    fireball.x = this.x + p.x * d;
                    fireball.y = this.y + this.bbHeight / 2.0F + 0.5;
                    fireball.z = this.z + p.z * d;
                    this.level.addEntity(fireball);
                    this.charge = -40;
                }
            } else if (this.charge > 0) {
                this.charge--;
            }
        } else {
            this.yBodyRot = this.yRot = -((float)Math.atan2(this.xd, this.zd)) * 180.0F / (float) Math.PI;
            if (this.charge > 0) {
                this.charge--;
            }
        }

        if (!this.level.isOnline) {
            byte old = this.entityData.getByte(16);
            byte current = (byte)(this.charge > 10 ? 1 : 0);
            if (old != current) {
                this.entityData.set(16, current);
            }
        }
    }

    private boolean canReach(double x, double y, double z, double dist) {
        double xa = (this.xTarget - this.x) / dist;
        double ya = (this.yTarget - this.y) / dist;
        double za = (this.zTarget - this.z) / dist;
        AABB bb = this.bb.copy();

        for (int i = 1; i < dist; i++) {
            bb.move(xa, ya, za);
            if (this.level.getCubes(this, bb).size() > 0) {
                return false;
            }
        }

        return true;
    }

    protected String getAmbientSound() {
        return "mob.ghast.moan";
    }

    protected String getHurtSound() {
        return "mob.ghast.scream";
    }

    protected String getDeathSound() {
        return "mob.ghast.death";
    }

    protected int getDeathLoot() {
        return Item.sulphur.id;
    }

    protected float getSoundVolume() {
        return 10.0F;
    }

    public boolean canSpawn() {
        return this.random.nextInt(20) == 0 && super.canSpawn() && this.level.difficulty > 0;
    }

    public int getMaxSpawnClusterSize() {
        return 1;
    }
}
