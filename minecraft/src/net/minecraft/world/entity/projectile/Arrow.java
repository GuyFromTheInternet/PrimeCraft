package net.minecraft.world.entity.projectile;

import com.mojang.nbt.CompoundTag;
import java.util.List;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class Arrow extends Entity {
    private int xTile = -1;
    private int yTile = -1;
    private int zTile = -1;
    private int lastTile = 0;
    private int lastData = 0;
    private boolean inGround = false;
    public boolean playerArrow = false;
    public int shakeTime = 0;
    public Mob owner;
    private int life;
    private int flightTime = 0;

    public Arrow(Level level) {
        super(level);
        this.setSize(0.5F, 0.5F);
    }

    public Arrow(Level level, double x, double y, double z) {
        super(level);
        this.setSize(0.5F, 0.5F);
        this.setPos(x, y, z);
        this.heightOffset = 0.0F;
    }

    public Arrow(Level level, Mob mob) {
        super(level);
        this.owner = mob;
        this.playerArrow = mob instanceof Player;
        this.setSize(0.5F, 0.5F);
        this.moveTo(mob.x, mob.y + mob.getHeadHeight(), mob.z, mob.yRot, mob.xRot);
        this.x = this.x - Mth.cos(this.yRot / 180.0F * (float) Math.PI) * 0.16F;
        this.y -= 0.1F;
        this.z = this.z - Mth.sin(this.yRot / 180.0F * (float) Math.PI) * 0.16F;
        this.setPos(this.x, this.y, this.z);
        this.heightOffset = 0.0F;
        this.xd = -Mth.sin(this.yRot / 180.0F * (float) Math.PI) * Mth.cos(this.xRot / 180.0F * (float) Math.PI);
        this.zd = Mth.cos(this.yRot / 180.0F * (float) Math.PI) * Mth.cos(this.xRot / 180.0F * (float) Math.PI);
        this.yd = -Mth.sin(this.xRot / 180.0F * (float) Math.PI);
        this.shoot(this.xd, this.yd, this.zd, 1.5F, 1.0F);
    }

    protected void defineSynchedData() {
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
            this.xRotO = this.xRot;
            this.yRotO = this.yRot;
            this.moveTo(this.x, this.y, this.z, this.yRot, this.xRot);
            this.life = 0;
        }
    }

    public void tick() {
        super.tick();
        if (this.xRotO == 0.0F && this.yRotO == 0.0F) {
            float sd = Mth.sqrt(this.xd * this.xd + this.zd * this.zd);
            this.yRotO = this.yRot = (float)(Math.atan2(this.xd, this.zd) * 180.0 / (float) Math.PI);
            this.xRotO = this.xRot = (float)(Math.atan2(this.yd, sd) * 180.0 / (float) Math.PI);
        }

        int t = this.level.getTile(this.xTile, this.yTile, this.zTile);
        if (t > 0) {
            Tile.tiles[t].updateShape(this.level, this.xTile, this.yTile, this.zTile);
            AABB aabb = Tile.tiles[t].getAABB(this.level, this.xTile, this.yTile, this.zTile);
            if (aabb != null && aabb.contains(Vec3.newTemp(this.x, this.y, this.z))) {
                this.inGround = true;
            }
        }

        if (this.shakeTime > 0) {
            this.shakeTime--;
        }

        if (this.inGround) {
            t = this.level.getTile(this.xTile, this.yTile, this.zTile);
            int data = this.level.getData(this.xTile, this.yTile, this.zTile);
            if (t == this.lastTile && data == this.lastData) {
                this.life++;
                if (this.life == 1200) {
                    this.remove();
                }
            } else {
                this.inGround = false;
                this.xd = this.xd * (this.random.nextFloat() * 0.2F);
                this.yd = this.yd * (this.random.nextFloat() * 0.2F);
                this.zd = this.zd * (this.random.nextFloat() * 0.2F);
                this.life = 0;
                this.flightTime = 0;
            }
        } else {
            this.flightTime++;
            Vec3 from = Vec3.newTemp(this.x, this.y, this.z);
            Vec3 to = Vec3.newTemp(this.x + this.xd, this.y + this.yd, this.z + this.zd);
            HitResult res = this.level.clip(from, to, false, true);
            Vec3 l = Vec3.newTemp(this.x, this.y, this.z);
            to = Vec3.newTemp(this.x + this.xd, this.y + this.yd, this.z + this.zd);
            if (res != null) {
                to = Vec3.newTemp(res.pos.x, res.pos.y, res.pos.z);
            }

            Entity hitEntity = null;
            List objects = this.level.getEntities(this, this.bb.expand(this.xd, this.yd, this.zd).grow(1.0, 1.0, 1.0));
            double nearest = 0.0;

            for (int i = 0; i < objects.size(); i++) {
                Entity e = (Entity)objects.get(i);
                if (e.isPickable() && (e != this.owner || this.flightTime >= 5)) {
                    float rr = 0.3F;
                    AABB bb = e.bb.grow(rr, rr, rr);
                    HitResult p = bb.clip(l, to);
                    if (p != null) {
                        double dist = l.distanceTo(p.pos);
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
                if (res.entity != null) {
                    if (res.entity.hurt(this.owner, 4)) {
                        this.level.playSound(this, "random.drr", 1.0F, 1.2F / (this.random.nextFloat() * 0.2F + 0.9F));
                        this.remove();
                    } else {
                        this.xd *= -0.1F;
                        this.yd *= -0.1F;
                        this.zd *= -0.1F;
                        this.yRot += 180.0F;
                        this.yRotO += 180.0F;
                        this.flightTime = 0;
                    }
                } else {
                    this.xTile = res.x;
                    this.yTile = res.y;
                    this.zTile = res.z;
                    this.lastTile = this.level.getTile(this.xTile, this.yTile, this.zTile);
                    this.lastData = this.level.getData(this.xTile, this.yTile, this.zTile);
                    this.xd = (float)(res.pos.x - this.x);
                    this.yd = (float)(res.pos.y - this.y);
                    this.zd = (float)(res.pos.z - this.z);
                    float dd = Mth.sqrt(this.xd * this.xd + this.yd * this.yd + this.zd * this.zd);
                    this.x = this.x - this.xd / dd * 0.05F;
                    this.y = this.y - this.yd / dd * 0.05F;
                    this.z = this.z - this.zd / dd * 0.05F;
                    this.level.playSound(this, "random.drr", 1.0F, 1.2F / (this.random.nextFloat() * 0.2F + 0.9F));
                    this.inGround = true;
                    this.shakeTime = 7;
                }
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
    }

    public void addAdditonalSaveData(CompoundTag tag) {
        tag.putShort("xTile", (short)this.xTile);
        tag.putShort("yTile", (short)this.yTile);
        tag.putShort("zTile", (short)this.zTile);
        tag.putByte("inTile", (byte)this.lastTile);
        tag.putByte("inData", (byte)this.lastData);
        tag.putByte("shake", (byte)this.shakeTime);
        tag.putByte("inGround", (byte)(this.inGround ? 1 : 0));
        tag.putBoolean("player", this.playerArrow);
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        this.xTile = tag.getShort("xTile");
        this.yTile = tag.getShort("yTile");
        this.zTile = tag.getShort("zTile");
        this.lastTile = tag.getByte("inTile") & 255;
        this.lastData = tag.getByte("inData") & 255;
        this.shakeTime = tag.getByte("shake") & 255;
        this.inGround = tag.getByte("inGround") == 1;
        this.playerArrow = tag.getBoolean("player");
    }

    public void playerTouch(Player player) {
        if (!this.level.isOnline) {
            if (this.inGround && this.playerArrow && this.shakeTime <= 0 && player.inventory.add(new ItemInstance(Item.arrow, 1))) {
                this.level.playSound(this, "random.pop", 0.2F, ((this.random.nextFloat() - this.random.nextFloat()) * 0.7F + 1.0F) * 2.0F);
                player.take(this, 1);
                this.remove();
            }
        }
    }

    public float getShadowHeightOffs() {
        return 0.0F;
    }
}
