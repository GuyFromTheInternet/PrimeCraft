package net.minecraft.world.entity;

import net.minecraft.client.renderer.texture.Icon;
import com.mojang.nbt.CompoundTag;
import java.util.List;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public abstract class Mob extends Entity {
    public int invulnerableDuration = 20;
    public float timeOffs;
    public float rotA;
    public float yBodyRot = 0.0F;
    public float yBodyRotO = 0.0F;
    protected float oRun;
    protected float run;
    protected float animStep;
    protected float animStepO;
    protected boolean hasHair = true;
    protected String textureName = "/mob/char.png";
    protected boolean allowAlpha = true;
    protected float rotOffs = 0.0F;
    protected String modelName = null;
    protected float bobStrength = 1.0F;
    protected int deathScore = 0;
    protected float renderOffset = 0.0F;
    public boolean interpolateOnly = false;
    public float oAttackAnim;
    public float attackAnim;
    public int health;
    /** A persistent mob never despawns for being far from players. Not saved: only set for the current session. */
    public boolean persistent = false;
    public int lastHealth;
    private int ambientSoundTime;
    public int hurtTime;
    public int hurtDuration;
    public float hurtDir = 0.0F;
    public int deathTime = 0;
    public int attackTime = 0;
    public float oTilt;
    public float tilt;
    protected boolean dead = false;
    public int modelNum = -1;
    public float animSpeed = (float)(Math.random() * 0.9F + 0.1F);
    public float walkAnimSpeedO;
    public float walkAnimSpeed;
    public float walkAnimPos;
    protected int lSteps;
    protected double lx;
    protected double ly;
    protected double lz;
    protected double lyr;
    protected double lxr;
    float fallTime = 0.0F;
    protected int lastHurt = 0;
    protected int noActionTime = 0;
    protected float xxa;
    protected float yya;
    protected float yRotA;
    protected boolean jumping = false;
    protected float defaultLookAngle = 0.0F;
    protected float runSpeed = 0.7F;
    private Entity lookingAt;
    protected int lookTime = 0;

    public Mob(Level level) {
        super(level);
        this.health = 10;
        this.blocksBuilding = true;
        this.rotA = (float)(Math.random() + 1.0) * 0.01F;
        this.setPos(this.x, this.y, this.z);
        this.timeOffs = (float)Math.random() * 12398.0F;
        this.yRot = (float)(Math.random() * (float) Math.PI * 2.0);
        this.footSize = 0.5F;
    }

    protected void defineSynchedData() {
    }

    public boolean canSee(Entity target) {
        return this.level
                .clip(Vec3.newTemp(this.x, this.y + this.getHeadHeight(), this.z), Vec3.newTemp(target.x, target.y + target.getHeadHeight(), target.z))
            == null;
    }

    public String getTexture() {
        return this.textureName;
    }

    public boolean isPickable() {
        return !this.removed;
    }

    public boolean isPushable() {
        return !this.removed;
    }

    public float getHeadHeight() {
        return this.bbHeight * 0.85F;
    }

    public int getAmbientSoundInterval() {
        return 80;
    }

    public void playAmbientSound() {
        String name = this.getAmbientSound();
        if (name != null) {
            this.level.playSound(this, name, this.getSoundVolume(), (this.random.nextFloat() - this.random.nextFloat()) * 0.2F + 1.0F);
        }
    }

    public void baseTick() {
        this.oAttackAnim = this.attackAnim;
        super.baseTick();
        if (this.random.nextInt(1000) < this.ambientSoundTime++) {
            this.ambientSoundTime = -this.getAmbientSoundInterval();
            this.playAmbientSound();
        }

        if (this.isAlive() && this.isInWall()) {
            this.hurt(null, 1);
        }

        if (this.fireImmune || this.level.isOnline) {
            this.onFire = 0;
        }

        if (this.isAlive() && this.isUnderLiquid(Material.water) && !this.isWaterMob()) {
            this.airSupply--;
            if (this.airSupply == -20) {
                this.airSupply = 0;

                for (int i = 0; i < 8; i++) {
                    float xo = this.random.nextFloat() - this.random.nextFloat();
                    float yo = this.random.nextFloat() - this.random.nextFloat();
                    float zo = this.random.nextFloat() - this.random.nextFloat();
                    this.level.addParticle("bubble", this.x + xo, this.y + yo, this.z + zo, this.xd, this.yd, this.zd);
                }

                this.hurt(null, 2);
            }

            this.onFire = 0;
        } else {
            this.airSupply = this.airCapacity;
        }

        this.oTilt = this.tilt;
        if (this.attackTime > 0) {
            this.attackTime--;
        }

        if (this.hurtTime > 0) {
            this.hurtTime--;
        }

        if (this.invulnerableTime > 0) {
            this.invulnerableTime--;
        }

        if (this.health <= 0) {
            this.deathTime++;
            if (this.deathTime > 20) {
                this.beforeRemove();
                this.remove();

                for (int i = 0; i < 20; i++) {
                    double xa = this.random.nextGaussian() * 0.02;
                    double ya = this.random.nextGaussian() * 0.02;
                    double za = this.random.nextGaussian() * 0.02;
                    this.level
                        .addParticle(
                            "explode",
                            this.x + this.random.nextFloat() * this.bbWidth * 2.0F - this.bbWidth,
                            this.y + this.random.nextFloat() * this.bbHeight,
                            this.z + this.random.nextFloat() * this.bbWidth * 2.0F - this.bbWidth,
                            xa,
                            ya,
                            za
                        );
                }
            }
        }

        this.animStepO = this.animStep;
        this.yBodyRotO = this.yBodyRot;
        this.yRotO = this.yRot;
        this.xRotO = this.xRot;
    }

    public void spawnAnim() {
        for (int i = 0; i < 20; i++) {
            double xd = this.random.nextGaussian() * 0.02;
            double yd = this.random.nextGaussian() * 0.02;
            double zd = this.random.nextGaussian() * 0.02;
            double dd = 10.0;
            this.level
                .addParticle(
                    "explode",
                    this.x + this.random.nextFloat() * this.bbWidth * 2.0F - this.bbWidth - xd * dd,
                    this.y + this.random.nextFloat() * this.bbHeight - yd * dd,
                    this.z + this.random.nextFloat() * this.bbWidth * 2.0F - this.bbWidth - zd * dd,
                    xd,
                    yd,
                    zd
                );
        }
    }

    public void rideTick() {
        super.rideTick();
        this.oRun = this.run;
        this.run = 0.0F;
    }

    public void lerpTo(double x, double y, double z, float yRot, float xRot, int steps) {
        this.heightOffset = 0.0F;
        this.lx = x;
        this.ly = y;
        this.lz = z;
        this.lyr = yRot;
        this.lxr = xRot;
        this.lSteps = steps;
    }

    public void tick() {
        super.tick();
        this.aiStep();
        double xd = this.x - this.xo;
        double zd = this.z - this.zo;
        float sideDist = Mth.sqrt(xd * xd + zd * zd);
        float yBodyRotT = this.yBodyRot;
        float walkSpeed = 0.0F;
        this.oRun = this.run;
        float tRun = 0.0F;
        if (!(sideDist <= 0.05F)) {
            tRun = 1.0F;
            walkSpeed = sideDist * 3.0F;
            yBodyRotT = (float)Math.atan2(zd, xd) * 180.0F / (float) Math.PI - 90.0F;
        }

        if (this.attackAnim > 0.0F) {
            yBodyRotT = this.yRot;
        }

        if (!this.onGround) {
            tRun = 0.0F;
        }

        this.run = this.run + (tRun - this.run) * 0.3F;
        float yBodyRotD = yBodyRotT - this.yBodyRot;

        while (yBodyRotD < -180.0F) {
            yBodyRotD += 360.0F;
        }

        while (yBodyRotD >= 180.0F) {
            yBodyRotD -= 360.0F;
        }

        this.yBodyRot += yBodyRotD * 0.3F;
        float headDiff = this.yRot - this.yBodyRot;

        while (headDiff < -180.0F) {
            headDiff += 360.0F;
        }

        while (headDiff >= 180.0F) {
            headDiff -= 360.0F;
        }

        boolean behind = headDiff < -90.0F || headDiff >= 90.0F;
        if (headDiff < -75.0F) {
            headDiff = -75.0F;
        }

        if (headDiff >= 75.0F) {
            headDiff = 75.0F;
        }

        this.yBodyRot = this.yRot - headDiff;
        if (headDiff * headDiff > 2500.0F) {
            this.yBodyRot += headDiff * 0.2F;
        }

        if (behind) {
            walkSpeed *= -1.0F;
        }

        while (this.yRot - this.yRotO < -180.0F) {
            this.yRotO -= 360.0F;
        }

        while (this.yRot - this.yRotO >= 180.0F) {
            this.yRotO += 360.0F;
        }

        while (this.yBodyRot - this.yBodyRotO < -180.0F) {
            this.yBodyRotO -= 360.0F;
        }

        while (this.yBodyRot - this.yBodyRotO >= 180.0F) {
            this.yBodyRotO += 360.0F;
        }

        while (this.xRot - this.xRotO < -180.0F) {
            this.xRotO -= 360.0F;
        }

        while (this.xRot - this.xRotO >= 180.0F) {
            this.xRotO += 360.0F;
        }

        this.animStep += walkSpeed;
    }

    protected void setSize(float w, float h) {
        super.setSize(w, h);
    }

    public void heal(int heal) {
        if (this.health > 0) {
            this.health += heal;
            if (this.health > 20) {
                this.health = 20;
            }

            this.invulnerableTime = this.invulnerableDuration / 2;
        }
    }

    public boolean hurt(Entity source, int dmg) {
        if (this.level.isOnline) {
            return false;
        }

        this.noActionTime = 0;
        if (this.health <= 0) {
            return false;
        }

        this.walkAnimSpeed = 1.5F;
        boolean sound = true;
        if (this.invulnerableTime > this.invulnerableDuration / 2.0F) {
            if (dmg <= this.lastHurt) {
                return false;
            }

            this.actuallyHurt(dmg - this.lastHurt);
            this.lastHurt = dmg;
            sound = false;
        } else {
            this.lastHurt = dmg;
            this.lastHealth = this.health;
            this.invulnerableTime = this.invulnerableDuration;
            this.actuallyHurt(dmg);
            this.hurtTime = this.hurtDuration = 10;
        }

        this.hurtDir = 0.0F;
        if (sound) {
            this.level.broadcastEntityEvent(this, (byte)2);
            this.markHurt();
            if (source != null) {
                double xd = source.x - this.x;

                double zd;
                for (zd = source.z - this.z; xd * xd + zd * zd < 1.0E-4; zd = (Math.random() - Math.random()) * 0.01) {
                    xd = (Math.random() - Math.random()) * 0.01;
                }

                this.hurtDir = (float)(Math.atan2(zd, xd) * 180.0 / (float) Math.PI) - this.yRot;
                this.knockback(source, dmg, xd, zd);
            } else {
                this.hurtDir = (int)(Math.random() * 2.0) * 180;
            }
        }

        if (this.health <= 0) {
            if (sound) {
                this.level.playSound(this, this.getDeathSound(), this.getSoundVolume(), (this.random.nextFloat() - this.random.nextFloat()) * 0.2F + 1.0F);
            }

            this.die(source);
        } else if (sound) {
            this.level.playSound(this, this.getHurtSound(), this.getSoundVolume(), (this.random.nextFloat() - this.random.nextFloat()) * 0.2F + 1.0F);
        }

        return true;
    }

    public void animateHurt() {
        this.hurtTime = this.hurtDuration = 10;
        this.hurtDir = 0.0F;
    }

    protected void actuallyHurt(int dmg) {
        this.health -= dmg;
    }

    protected float getSoundVolume() {
        return 1.0F;
    }

    protected String getAmbientSound() {
        return null;
    }

    protected String getHurtSound() {
        return "random.hurt";
    }

    protected String getDeathSound() {
        return "random.hurt";
    }

    public void knockback(Entity source, int dmg, double xd, double zd) {
        float dd = Mth.sqrt(xd * xd + zd * zd);
        float pow = 0.4F;
        this.xd /= 2.0;
        this.yd /= 2.0;
        this.zd /= 2.0;
        this.xd -= xd / dd * pow;
        this.yd += 0.4F;
        this.zd -= zd / dd * pow;
        if (this.yd > 0.4F) {
            this.yd = 0.4F;
        }
    }

    public void die(Entity source) {
        if (this.deathScore >= 0 && source != null) {
            source.awardKillScore(this, this.deathScore);
        }

        if (source != null) {
            source.mobKilled(this);
        }

        this.dead = true;
        if (!this.level.isOnline) {
            this.dropDeathLoot();
        }

        this.level.broadcastEntityEvent(this, (byte)3);
    }

    protected void dropDeathLoot() {
        int loot = this.getDeathLoot();
        if (loot > 0) {
            int count = this.random.nextInt(3);

            for (int i = 0; i < count; i++) {
                this.spawnAtLocation(loot, 1);
            }
        }
    }

    protected int getDeathLoot() {
        return 0;
    }

    protected void causeFallDamage(float distance) {
        super.causeFallDamage(distance);
        int dmg = (int)Math.ceil(distance - 3.0F);
        if (dmg > 0) {
            this.hurt(null, dmg);
            int t = this.level.getTile(Mth.floor(this.x), Mth.floor(this.y - 0.2F - this.heightOffset), Mth.floor(this.z));
            if (t > 0) {
                Tile.SoundType soundType = Tile.tiles[t].soundType;
                this.level.playSound(this, soundType.getStepSound(), soundType.getVolume() * 0.5F, soundType.getPitch() * 0.75F);
            }
        }
    }

    public void travel(float xa, float ya) {
        if (this.isWasInWater()) {
            double yo = this.y;
            this.moveRelative(xa, ya, 0.02F);
            this.move(this.xd, this.yd, this.zd);
            this.xd *= 0.8F;
            this.yd *= 0.8F;
            this.zd *= 0.8F;
            this.yd -= 0.02;
            if (this.horizontalCollision && this.isFree(this.xd, this.yd + 0.6F - this.y + yo, this.zd)) {
                this.yd = 0.3F;
            }
        } else if (this.isInLava()) {
            double yo = this.y;
            this.moveRelative(xa, ya, 0.02F);
            this.move(this.xd, this.yd, this.zd);
            this.xd *= 0.5;
            this.yd *= 0.5;
            this.zd *= 0.5;
            this.yd -= 0.02;
            if (this.horizontalCollision && this.isFree(this.xd, this.yd + 0.6F - this.y + yo, this.zd)) {
                this.yd = 0.3F;
            }
        } else {
            float friction = 0.91F;
            if (this.onGround) {
                friction = 0.54600006F;
                int t = this.level.getTile(Mth.floor(this.x), Mth.floor(this.bb.y0) - 1, Mth.floor(this.z));
                if (t > 0) {
                    friction = Tile.tiles[t].friction * 0.91F;
                }
            }

            float friction2 = 0.16277136F / (friction * friction * friction);
            this.moveRelative(xa, ya, this.onGround ? 0.1F * friction2 : 0.02F);
            friction = 0.91F;
            if (this.onGround) {
                friction = 0.54600006F;
                int tile = this.level.getTile(Mth.floor(this.x), Mth.floor(this.bb.y0) - 1, Mth.floor(this.z));
                if (tile > 0) {
                    friction = Tile.tiles[tile].friction * 0.91F;
                }
            }

            if (this.onLadder()) {
                float max = 0.15F;
                if (this.xd < -max) {
                    this.xd = -max;
                }

                if (this.xd > max) {
                    this.xd = max;
                }

                if (this.zd < -max) {
                    this.zd = -max;
                }

                if (this.zd > max) {
                    this.zd = max;
                }

                this.fallDistance = 0.0F;
                if (this.yd < -0.15) {
                    this.yd = -0.15;
                }

                if (this.isSneaking() && this.yd < 0.0) {
                    this.yd = 0.0;
                }
            }

            this.move(this.xd, this.yd, this.zd);
            if (this.horizontalCollision && this.onLadder()) {
                this.yd = 0.2;
            }

            this.yd -= 0.08;
            this.yd *= 0.98F;
            this.xd *= friction;
            this.zd *= friction;
        }

        this.walkAnimSpeedO = this.walkAnimSpeed;
        double xxd = this.x - this.xo;
        double zzd = this.z - this.zo;
        float wst = Mth.sqrt(xxd * xxd + zzd * zzd) * 4.0F;
        if (wst > 1.0F) {
            wst = 1.0F;
        }

        this.walkAnimSpeed = this.walkAnimSpeed + (wst - this.walkAnimSpeed) * 0.4F;
        this.walkAnimPos = this.walkAnimPos + this.walkAnimSpeed;
    }

    public boolean onLadder() {
        int xt = Mth.floor(this.x);
        int yt = Mth.floor(this.bb.y0);
        int zt = Mth.floor(this.z);
        return this.level.getTile(xt, yt, zt) == Tile.ladder.id;
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        entityTag.putShort("Health", (short)this.health);
        entityTag.putShort("HurtTime", (short)this.hurtTime);
        entityTag.putShort("DeathTime", (short)this.deathTime);
        entityTag.putShort("AttackTime", (short)this.attackTime);
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        this.health = tag.getShort("Health");
        if (!tag.contains("Health")) {
            this.health = 10;
        }

        this.hurtTime = tag.getShort("HurtTime");
        this.deathTime = tag.getShort("DeathTime");
        this.attackTime = tag.getShort("AttackTime");
    }

    public boolean isAlive() {
        return !this.removed && this.health > 0;
    }

    public boolean isWaterMob() {
        return false;
    }

    public void aiStep() {
        if (this.lSteps > 0) {
            double x = this.x + (this.lx - this.x) / this.lSteps;
            double y = this.y + (this.ly - this.y) / this.lSteps;
            double z = this.z + (this.lz - this.z) / this.lSteps;
            double yrd = this.lyr - this.yRot;

            while (yrd < -180.0) {
                yrd += 360.0;
            }

            while (yrd >= 180.0) {
                yrd -= 360.0;
            }

            this.yRot = (float)(this.yRot + yrd / this.lSteps);
            this.xRot = (float)(this.xRot + (this.lxr - this.xRot) / this.lSteps);
            this.lSteps--;
            this.setPos(x, y, z);
            this.setRot(this.yRot, this.xRot);
            List aABBs = this.level.getCubes(this, this.bb.shrink(0.03125, 0.0, 0.03125));
            if (aABBs.size() > 0) {
                double y1 = 0.0;

                for (int i = 0; i < aABBs.size(); i++) {
                    AABB bb = (AABB)aABBs.get(i);
                    if (bb.y1 > y1) {
                        y1 = bb.y1;
                    }
                }

                y += y1 - this.bb.y0;
                this.setPos(x, y, z);
            }
        }

        if (this.isImmobile()) {
            this.jumping = false;
            this.xxa = 0.0F;
            this.yya = 0.0F;
            this.yRotA = 0.0F;
        } else if (!this.interpolateOnly) {
            this.updateAi();
        }

        boolean inWater = this.isWasInWater();
        boolean inLava = this.isInLava();
        if (this.jumping) {
            if (inWater) {
                this.yd += 0.04F;
            } else if (inLava) {
                this.yd += 0.04F;
            } else if (this.onGround) {
                this.jumpFromGround();
            }
        }

        this.xxa *= 0.98F;
        this.yya *= 0.98F;
        this.yRotA *= 0.9F;
        this.travel(this.xxa, this.yya);
        List entities = this.level.getEntities(this, this.bb.grow(0.2F, 0.0, 0.2F));
        if (entities != null && entities.size() > 0) {
            for (int i = 0; i < entities.size(); i++) {
                Entity e = (Entity)entities.get(i);
                if (e.isPushable()) {
                    e.push(this);
                }
            }
        }
    }

    protected boolean isImmobile() {
        return this.health <= 0;
    }

    protected void jumpFromGround() {
        this.yd = 0.42F;
    }

    protected boolean isShootable() {
        return true;
    }

    protected void checkDespawn() {
        Player nearestBlocking = this.level.getNearestPlayer(this, -1.0);
        if (this.isShootable() && !this.persistent && nearestBlocking != null) {
            double xd = nearestBlocking.x - this.x;
            double yd = nearestBlocking.y - this.y;
            double zd = nearestBlocking.z - this.z;
            double sd = xd * xd + yd * yd + zd * zd;
            if (sd > 16384.0) {
                this.remove();
            }

            if (this.noActionTime > 600 && this.random.nextInt(800) == 0) {
                if (sd < 1024.0) {
                    this.noActionTime = 0;
                } else {
                    this.remove();
                }
            }
        }
    }

    protected void updateAi() {
        this.noActionTime++;
        Player player = this.level.getNearestPlayer(this, -1.0);
        this.checkDespawn();
        this.xxa = 0.0F;
        this.yya = 0.0F;
        float lookDistance = 8.0F;
        if (this.random.nextFloat() < 0.02F) {
            player = this.level.getNearestPlayer(this, lookDistance);
            if (player != null) {
                this.lookingAt = player;
                this.lookTime = 10 + this.random.nextInt(20);
            } else {
                this.yRotA = (this.random.nextFloat() - 0.5F) * 20.0F;
            }
        }

        if (this.lookingAt != null) {
            this.lookAt(this.lookingAt, 10.0F, this.getMaxHeadXRot());
            if (this.lookTime-- <= 0 || this.lookingAt.removed || this.lookingAt.distanceToSqr(this) > lookDistance * lookDistance) {
                this.lookingAt = null;
            }
        } else {
            if (this.random.nextFloat() < 0.05F) {
                this.yRotA = (this.random.nextFloat() - 0.5F) * 20.0F;
            }

            this.yRot = this.yRot + this.yRotA;
            this.xRot = this.defaultLookAngle;
        }

        boolean inWater = this.isWasInWater();
        boolean inLava = this.isInLava();
        if (inWater || inLava) {
            this.jumping = this.random.nextFloat() < 0.8F;
        }
    }

    protected int getMaxHeadXRot() {
        return 40;
    }

    public void lookAt(Entity e, float yMax, float xMax) {
        double xd = e.x - this.x;
        double zd = e.z - this.z;
        double yd;
        if (e instanceof Mob) {
            Mob mob = (Mob)e;
            yd = this.y + this.getHeadHeight() - (mob.y + mob.getHeadHeight());
        } else {
            yd = (e.bb.y0 + e.bb.y1) / 2.0 - (this.y + this.getHeadHeight());
        }

        double sd = Mth.sqrt(xd * xd + zd * zd);
        float yRotD = (float)(Math.atan2(zd, xd) * 180.0 / (float) Math.PI) - 90.0F;
        float xRotD = (float)(-(Math.atan2(yd, sd) * 180.0 / (float) Math.PI));
        this.xRot = -this.rotlerp(this.xRot, xRotD, xMax);
        this.yRot = this.rotlerp(this.yRot, yRotD, yMax);
    }

    public boolean isLookingAtAnEntity() {
        return this.lookingAt != null;
    }

    public Entity getLookingAt() {
        return this.lookingAt;
    }

    private float rotlerp(float a, float b, float max) {
        float diff = b - a;

        while (diff < -180.0F) {
            diff += 360.0F;
        }

        while (diff >= 180.0F) {
            diff -= 360.0F;
        }

        if (diff > max) {
            diff = max;
        }

        if (diff < -max) {
            diff = -max;
        }

        return a + diff;
    }

    public void beforeRemove() {
    }

    public boolean canSpawn() {
        return this.level.isUnobstructed(this.bb) && this.level.getCubes(this, this.bb).size() == 0 && !this.level.containsAnyLiquid(this.bb);
    }

    protected void outOfWorld() {
        this.hurt(null, 4);
    }

    public float getAttackAnim(float a) {
        float diff = this.attackAnim - this.oAttackAnim;
        if (diff < 0.0F) {
            diff++;
        }

        return this.oAttackAnim + diff * a;
    }

    public Vec3 getPos(float a) {
        if (a == 1.0F) {
            return Vec3.newTemp(this.x, this.y, this.z);
        }

        double x = this.xo + (this.x - this.xo) * a;
        double y = this.yo + (this.y - this.yo) * a;
        double z = this.zo + (this.z - this.zo) * a;
        return Vec3.newTemp(x, y, z);
    }

    public Vec3 getLookAngle() {
        return this.getViewVector(1.0F);
    }

    public Vec3 getViewVector(float a) {
        if (a == 1.0F) {
            float yCos = Mth.cos(-this.yRot * (float) (Math.PI / 180.0) - (float) Math.PI);
            float ySin = Mth.sin(-this.yRot * (float) (Math.PI / 180.0) - (float) Math.PI);
            float xCos = -Mth.cos(-this.xRot * (float) (Math.PI / 180.0));
            float xSin = Mth.sin(-this.xRot * (float) (Math.PI / 180.0));
            return Vec3.newTemp(ySin * xCos, xSin, yCos * xCos);
        } else {
            float xRot = this.xRotO + (this.xRot - this.xRotO) * a;
            float yRot = this.yRotO + (this.yRot - this.yRotO) * a;
            float yCos = Mth.cos(-yRot * (float) (Math.PI / 180.0) - (float) Math.PI);
            float ySin = Mth.sin(-yRot * (float) (Math.PI / 180.0) - (float) Math.PI);
            float xCos = -Mth.cos(-xRot * (float) (Math.PI / 180.0));
            float xSin = Mth.sin(-xRot * (float) (Math.PI / 180.0));
            return Vec3.newTemp(ySin * xCos, xSin, yCos * xCos);
        }
    }

    public HitResult pick(double range, float a) {
        Vec3 from = this.getPos(a);
        Vec3 p = this.getViewVector(a);
        Vec3 add = from.add(p.x * range, p.y * range, p.z * range);
        return this.level.clip(from, add);
    }

    public int getMaxSpawnClusterSize() {
        return 4;
    }

    public ItemInstance getCarriedItem() {
        return null;
    }

    public void handleEntityEvent(byte id) {
        if (id == 2) {
            this.walkAnimSpeed = 1.5F;
            this.invulnerableTime = this.invulnerableDuration;
            this.hurtTime = this.hurtDuration = 10;
            this.hurtDir = 0.0F;
            this.level.playSound(this, this.getHurtSound(), this.getSoundVolume(), (this.random.nextFloat() - this.random.nextFloat()) * 0.2F + 1.0F);
            this.hurt(null, 0);
        } else if (id == 3) {
            this.level.playSound(this, this.getDeathSound(), this.getSoundVolume(), (this.random.nextFloat() - this.random.nextFloat()) * 0.2F + 1.0F);
            this.health = 0;
            this.die(null);
        } else {
            super.handleEntityEvent(id);
        }
    }

    public boolean isSleeping() {
        return false;
    }

    public Icon getItemInHandIcon(ItemInstance item) {
        return item.getIcon();
    }
}
