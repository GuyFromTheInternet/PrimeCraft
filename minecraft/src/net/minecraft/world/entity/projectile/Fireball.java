package net.minecraft.world.entity.projectile;

import com.mojang.nbt.CompoundTag;
import java.util.List;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.Level;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class Fireball extends Entity {
    private int xTile = -1;
    private int yTile = -1;
    private int zTile = -1;
    private int lastTile = 0;
    private boolean inGround = false;
    public int shakeTime = 0;
    public Mob owner;
    private int life;
    private int flightTime = 0;
    public double xPower;
    public double yPower;
    public double zPower;

    public Fireball(Level level) {
        super(level);
        this.setSize(1.0F, 1.0F);
    }

    protected void defineSynchedData() {
    }

    public boolean shouldRenderAtSqrDistance(double distance) {
        double size = this.bb.getSize() * 4.0;
        size *= 64.0;
        return distance < size * size;
    }

    public Fireball(Level level, double x, double y, double z, double xa, double ya, double za) {
        super(level);
        this.setSize(1.0F, 1.0F);
        this.moveTo(x, y, z, this.yRot, this.xRot);
        this.setPos(x, y, z);
        double dd = Mth.sqrt(xa * xa + ya * ya + za * za);
        this.xPower = xa / dd * 0.1;
        this.yPower = ya / dd * 0.1;
        this.zPower = za / dd * 0.1;
    }

    public Fireball(Level level, Mob owner, double xa, double ya, double za) {
        super(level);
        this.owner = owner;
        this.setSize(1.0F, 1.0F);
        this.moveTo(owner.x, owner.y, owner.z, owner.yRot, owner.xRot);
        this.setPos(this.x, this.y, this.z);
        this.heightOffset = 0.0F;
        this.xd = this.yd = this.zd = 0.0;
        xa += this.random.nextGaussian() * 0.4;
        ya += this.random.nextGaussian() * 0.4;
        za += this.random.nextGaussian() * 0.4;
        double dd = Mth.sqrt(xa * xa + ya * ya + za * za);
        this.xPower = xa / dd * 0.1;
        this.yPower = ya / dd * 0.1;
        this.zPower = za / dd * 0.1;
    }

    public void tick() {
        super.tick();
        this.onFire = 10;
        if (this.shakeTime > 0) {
            this.shakeTime--;
        }

        if (this.inGround) {
            int t = this.level.getTile(this.xTile, this.yTile, this.zTile);
            if (t == this.lastTile) {
                this.life++;
                if (this.life == 1200) {
                    this.remove();
                }

                return;
            }

            this.inGround = false;
            this.xd = this.xd * (this.random.nextFloat() * 0.2F);
            this.yd = this.yd * (this.random.nextFloat() * 0.2F);
            this.zd = this.zd * (this.random.nextFloat() * 0.2F);
            this.life = 0;
            this.flightTime = 0;
        } else {
            this.flightTime++;
        }

        Vec3 from = Vec3.newTemp(this.x, this.y, this.z);
        Vec3 to = Vec3.newTemp(this.x + this.xd, this.y + this.yd, this.z + this.zd);
        HitResult res = this.level.clip(from, to);
        from = Vec3.newTemp(this.x, this.y, this.z);
        to = Vec3.newTemp(this.x + this.xd, this.y + this.yd, this.z + this.zd);
        if (res != null) {
            to = Vec3.newTemp(res.pos.x, res.pos.y, res.pos.z);
        }

        Entity hitEntity = null;
        List objects = this.level.getEntities(this, this.bb.expand(this.xd, this.yd, this.zd).grow(1.0, 1.0, 1.0));
        double nearest = 0.0;

        for (int i = 0; i < objects.size(); i++) {
            Entity e = (Entity)objects.get(i);
            if (e.isPickable() && (e != this.owner || this.flightTime >= 25)) {
                float rr = 0.3F;
                AABB bb = e.bb.grow(rr, rr, rr);
                HitResult p = bb.clip(from, to);
                if (p != null) {
                    double dist = from.distanceTo(p.pos);
                    if (dist < nearest || nearest == 0.0) {
                        hitEntity = e;
                        nearest = dist;
                    }
                }
            }
        }

        if (hitEntity != null) {
            res = new HitResult(hitEntity);
        }

        if (res != null) {
            if (!this.level.isOnline) {
                if (res.entity != null && res.entity.hurt(this.owner, 0)) {
                }

                this.level.explode(null, this.x, this.y, this.z, 1.0F, true);
            }

            this.remove();
        }

        this.x = this.x + this.xd;
        this.y = this.y + this.yd;
        this.z = this.z + this.zd;
        float sd = Mth.sqrt(this.xd * this.xd + this.zd * this.zd);
        this.yRot = (float)(Math.atan2(this.xd, this.zd) * 180.0 / (float) Math.PI);
        this.xRot = (float)(Math.atan2(this.yd, sd) * 180.0 / (float) Math.PI);

        while (this.xRot - this.xRotO < -180.0F) {
            this.xRotO -= 360.0F;
        }

        while (this.xRot - this.xRotO >= 180.0F) {
            this.xRotO += 360.0F;
        }

        while (this.yRot - this.yRotO < -180.0F) {
            this.yRotO -= 360.0F;
        }

        while (this.yRot - this.yRotO >= 180.0F) {
            this.yRotO += 360.0F;
        }

        this.xRot = this.xRotO + (this.xRot - this.xRotO) * 0.2F;
        this.yRot = this.yRotO + (this.yRot - this.yRotO) * 0.2F;
        float inertia = 0.95F;
        if (this.isWasInWater()) {
            for (int i = 0; i < 4; i++) {
                float s = 0.25F;
                this.level.addParticle("bubble", this.x - this.xd * s, this.y - this.yd * s, this.z - this.zd * s, this.xd, this.yd, this.zd);
            }

            inertia = 0.8F;
        }

        this.xd = this.xd + this.xPower;
        this.yd = this.yd + this.yPower;
        this.zd = this.zd + this.zPower;
        this.xd *= inertia;
        this.yd *= inertia;
        this.zd *= inertia;
        this.level.addParticle("smoke", this.x, this.y + 0.5, this.z, 0.0, 0.0, 0.0);
        this.setPos(this.x, this.y, this.z);
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
        entityTag.putShort("xTile", (short)this.xTile);
        entityTag.putShort("yTile", (short)this.yTile);
        entityTag.putShort("zTile", (short)this.zTile);
        entityTag.putByte("inTile", (byte)this.lastTile);
        entityTag.putByte("shake", (byte)this.shakeTime);
        entityTag.putByte("inGround", (byte)(this.inGround ? 1 : 0));
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        this.xTile = tag.getShort("xTile");
        this.yTile = tag.getShort("yTile");
        this.zTile = tag.getShort("zTile");
        this.lastTile = tag.getByte("inTile") & 255;
        this.shakeTime = tag.getByte("shake") & 255;
        this.inGround = tag.getByte("inGround") == 1;
    }

    public boolean isPickable() {
        return true;
    }

    public float getPickRadius() {
        return 1.0F;
    }

    public boolean hurt(Entity source, int dmg) {
        this.markHurt();
        if (source != null) {
            Vec3 p = source.getLookAngle();
            if (p != null) {
                this.xd = p.x;
                this.yd = p.y;
                this.zd = p.z;
                this.xPower = this.xd * 0.1;
                this.yPower = this.yd * 0.1;
                this.zPower = this.zd * 0.1;
            }

            return true;
        } else {
            return false;
        }
    }

    public float getShadowHeightOffs() {
        return 0.0F;
    }
}
