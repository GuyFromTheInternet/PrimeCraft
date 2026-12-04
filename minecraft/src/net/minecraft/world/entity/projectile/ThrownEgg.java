package net.minecraft.world.entity.projectile;

import com.mojang.nbt.CompoundTag;
import java.util.List;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.animal.Chicken;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class ThrownEgg extends Entity {
    private int xTile = -1;
    private int yTile = -1;
    private int zTile = -1;
    private int lastTile = 0;
    private boolean inGround = false;
    public int shakeTime = 0;
    private Mob owner;
    private int life;
    private int flightTime = 0;

    public ThrownEgg(Level level) {
        super(level);
        this.setSize(0.25F, 0.25F);
    }

    protected void defineSynchedData() {
    }

    public boolean shouldRenderAtSqrDistance(double distance) {
        double size = this.bb.getSize() * 4.0;
        size *= 64.0;
        return distance < size * size;
    }

    public ThrownEgg(Level level, Mob mob) {
        super(level);
        this.owner = mob;
        this.setSize(0.25F, 0.25F);
        this.moveTo(mob.x, mob.y + mob.getHeadHeight(), mob.z, mob.yRot, mob.xRot);
        this.x = this.x - Mth.cos(this.yRot / 180.0F * (float) Math.PI) * 0.16F;
        this.y -= 0.1F;
        this.z = this.z - Mth.sin(this.yRot / 180.0F * (float) Math.PI) * 0.16F;
        this.setPos(this.x, this.y, this.z);
        this.heightOffset = 0.0F;
        float pow = 0.4F;
        this.xd = -Mth.sin(this.yRot / 180.0F * (float) Math.PI) * Mth.cos(this.xRot / 180.0F * (float) Math.PI) * pow;
        this.zd = Mth.cos(this.yRot / 180.0F * (float) Math.PI) * Mth.cos(this.xRot / 180.0F * (float) Math.PI) * pow;
        this.yd = -Mth.sin(this.xRot / 180.0F * (float) Math.PI) * pow;
        this.shoot(this.xd, this.yd, this.zd, 1.5F, 1.0F);
    }

    public ThrownEgg(Level level, double x, double y, double z) {
        super(level);
        this.life = 0;
        this.setSize(0.25F, 0.25F);
        this.setPos(x, y, z);
        this.heightOffset = 0.0F;
    }

    public void shoot(double xd, double yd, double zd, float pow, float uncertainty) {
        float dist = Mth.sqrt(xd * xd + yd * yd + zd * zd);
        xd /= dist;
        yd /= dist;
        zd /= dist;
        xd += this.random.nextGaussian() * 0.0075F * uncertainty;
        yd += this.random.nextGaussian() * 0.0075F * uncertainty;
        zd += this.random.nextGaussian() * 0.0075F * uncertainty;
        xd *= pow;
        yd *= pow;
        zd *= pow;
        this.xd = xd;
        this.yd = yd;
        this.zd = zd;
        float sd = Mth.sqrt(xd * xd + zd * zd);
        this.yRotO = this.yRot = (float)(Math.atan2(xd, zd) * 180.0 / (float) Math.PI);
        this.xRotO = this.xRot = (float)(Math.atan2(yd, sd) * 180.0 / (float) Math.PI);
        this.life = 0;
    }

    public void lerpMotion(double xd, double yd, double zd) {
        this.xd = xd;
        this.yd = yd;
        this.zd = zd;
        if (this.xRotO == 0.0F && this.yRotO == 0.0F) {
            float sd = Mth.sqrt(xd * xd + zd * zd);
            this.yRotO = this.yRot = (float)(Math.atan2(xd, zd) * 180.0 / (float) Math.PI);
            this.xRotO = this.xRot = (float)(Math.atan2(yd, sd) * 180.0 / (float) Math.PI);
        }
    }

    public void tick() {
        this.xOld = this.x;
        this.yOld = this.y;
        this.zOld = this.z;
        super.tick();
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

        if (!this.level.isOnline) {
            Entity hitEntity = null;
            List objects = this.level.getEntities(this, this.bb.expand(this.xd, this.yd, this.zd).grow(1.0, 1.0, 1.0));
            double nearest = 0.0;

            for (int i = 0; i < objects.size(); i++) {
                Entity e = (Entity)objects.get(i);
                if (e.isPickable() && (e != this.owner || this.flightTime >= 5)) {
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
        }

        if (res != null) {
            if (res.entity != null && res.entity.hurt(this.owner, 0)) {
            }

            if (!this.level.isOnline && this.random.nextInt(8) == 0) {
                byte count = 1;
                if (this.random.nextInt(32) == 0) {
                    count = 4;
                }

                for (int i = 0; i < count; i++) {
                    Chicken mob = new Chicken(this.level);
                    mob.moveTo(this.x, this.y, this.z, this.yRot, 0.0F);
                    this.level.addEntity(mob);
                }
            }

            for (int i = 0; i < 8; i++) {
                this.level.addParticle("snowballpoof", this.x, this.y, this.z, 0.0, 0.0, 0.0);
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
        float inertia = 0.99F;
        float gravity = 0.03F;
        if (this.isWasInWater()) {
            for (int i = 0; i < 4; i++) {
                float s = 0.25F;
                this.level.addParticle("bubble", this.x - this.xd * s, this.y - this.yd * s, this.z - this.zd * s, this.xd, this.yd, this.zd);
            }

            inertia = 0.8F;
        }

        this.xd *= inertia;
        this.yd *= inertia;
        this.zd *= inertia;
        this.yd -= gravity;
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

    public void playerTouch(Player player) {
        if (this.inGround && this.owner == player && this.shakeTime <= 0 && player.inventory.add(new ItemInstance(Item.arrow, 1))) {
            this.level.playSound(this, "random.pop", 0.2F, ((this.random.nextFloat() - this.random.nextFloat()) * 0.7F + 1.0F) * 2.0F);
            player.take(this, 1);
            this.remove();
        }
    }

    public float getShadowHeightOffs() {
        return 0.0F;
    }
}
