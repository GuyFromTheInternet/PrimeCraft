package net.minecraft.world.entity;

import net.minecraft.world.level.Level;
import net.minecraft.world.level.pathfinder.Path;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class PathfinderMob extends Mob {
    private Path path;
    protected Entity attackTarget;
    protected boolean holdGround = false;

    public PathfinderMob(Level level) {
        super(level);
    }

    protected boolean shouldHoldGround() {
        return false;
    }

    protected void updateAi() {
        this.holdGround = this.shouldHoldGround();
        float maxDist = 16.0F;
        if (this.attackTarget == null) {
            this.attackTarget = this.findAttackTarget();
            if (this.attackTarget != null) {
                this.path = this.level.findPath(this, this.attackTarget, maxDist);
            }
        } else if (!this.attackTarget.isAlive()) {
            this.attackTarget = null;
        } else {
            float d = this.attackTarget.distanceTo(this);
            if (this.canSee(this.attackTarget)) {
                this.checkHurtTarget(this.attackTarget, d);
            } else {
                this.checkCantSeeTarget(this.attackTarget, d);
            }
        }

        if (this.holdGround || this.attackTarget == null || this.path != null && this.random.nextInt(20) != 0) {
            if (!this.holdGround && (this.path == null && this.random.nextInt(80) == 0 || this.random.nextInt(80) == 0)) {
                this.findRandomStrollLocation();
            }
        } else {
            this.path = this.level.findPath(this, this.attackTarget, maxDist);
        }

        int yFloor = Mth.floor(this.bb.y0 + 0.5);
        boolean inWater = this.isWasInWater();
        boolean inLava = this.isInLava();
        this.xRot = 0.0F;
        if (this.path != null && this.random.nextInt(100) != 0) {
            Vec3 target = this.path.current(this);
            double r = this.bbWidth * 2.0F;

            while (target != null && target.distanceToSqr(this.x, target.y, this.z) < r * r) {
                this.path.next();
                if (this.path.isDone()) {
                    target = null;
                    this.path = null;
                } else {
                    target = this.path.current(this);
                }
            }

            this.jumping = false;
            if (target != null) {
                double xd = target.x - this.x;
                double zd = target.z - this.z;
                double yd = target.y - yFloor;
                float yRotD = (float)(Math.atan2(zd, xd) * 180.0 / (float) Math.PI) - 90.0F;
                float rotDiff = yRotD - this.yRot;
                this.yya = this.runSpeed;

                while (rotDiff < -180.0F) {
                    rotDiff += 360.0F;
                }

                while (rotDiff >= 180.0F) {
                    rotDiff -= 360.0F;
                }

                if (rotDiff > 30.0F) {
                    rotDiff = 30.0F;
                }

                if (rotDiff < -30.0F) {
                    rotDiff = -30.0F;
                }

                this.yRot += rotDiff;
                if (this.holdGround && this.attackTarget != null) {
                    double xd2 = this.attackTarget.x - this.x;
                    double zd2 = this.attackTarget.z - this.z;
                    float oldyRot = this.yRot;
                    this.yRot = (float)(Math.atan2(zd2, xd2) * 180.0 / (float) Math.PI) - 90.0F;
                    rotDiff = (oldyRot - this.yRot + 90.0F) * (float) Math.PI / 180.0F;
                    this.xxa = -Mth.sin(rotDiff) * this.yya * 1.0F;
                    this.yya = Mth.cos(rotDiff) * this.yya * 1.0F;
                }

                if (yd > 0.0) {
                    this.jumping = true;
                }
            }

            if (this.attackTarget != null) {
                this.lookAt(this.attackTarget, 30.0F, 30.0F);
            }

            if (this.horizontalCollision && !this.isPathFinding()) {
                this.jumping = true;
            }

            if (this.random.nextFloat() < 0.8F && (inWater || inLava)) {
                this.jumping = true;
            }
        } else {
            super.updateAi();
            this.path = null;
        }
    }

    protected void findRandomStrollLocation() {
        boolean hasBest = false;
        int xBest = -1;
        int yBest = -1;
        int zBest = -1;
        float best = -99999.0F;

        for (int i = 0; i < 10; i++) {
            int xt = Mth.floor(this.x + this.random.nextInt(13) - 6.0);
            int yt = Mth.floor(this.y + this.random.nextInt(7) - 3.0);
            int zt = Mth.floor(this.z + this.random.nextInt(13) - 6.0);
            float value = this.getWalkTargetValue(xt, yt, zt);
            if (value > best) {
                best = value;
                xBest = xt;
                yBest = yt;
                zBest = zt;
                hasBest = true;
            }
        }

        if (hasBest) {
            this.path = this.level.findPath(this, xBest, yBest, zBest, 10.0F);
        }
    }

    protected void checkHurtTarget(Entity target, float d) {
    }

    protected void checkCantSeeTarget(Entity target, float d) {
    }

    protected float getWalkTargetValue(int x, int y, int z) {
        return 0.0F;
    }

    protected Entity findAttackTarget() {
        return null;
    }

    public boolean canSpawn() {
        int xt = Mth.floor(this.x);
        int yt = Mth.floor(this.bb.y0);
        int zt = Mth.floor(this.z);
        return super.canSpawn() && this.getWalkTargetValue(xt, yt, zt) >= 0.0F;
    }

    public boolean isPathFinding() {
        return this.path != null;
    }

    public void setPath(Path path) {
        this.path = path;
    }

    public Entity getAttackTarget() {
        return this.attackTarget;
    }

    public void setAttackTarget(Entity attacker) {
        this.attackTarget = attacker;
    }
}
