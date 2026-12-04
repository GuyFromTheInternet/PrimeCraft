package net.minecraft.world.entity.projectile;

import com.mojang.nbt.CompoundTag;
import java.util.List;
import net.minecraft.stats.Stats;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class FishingHook extends Entity {
    private int xTile = -1;
    private int yTile = -1;
    private int zTile = -1;
    private int lastTile = 0;
    private boolean inGround = false;
    public int shakeTime = 0;
    public Player owner;
    private int life;
    private int flightTime = 0;
    private int nibble = 0;
    public Entity hookedIn = null;
    private int lSteps;
    private double lx;
    private double ly;
    private double lz;
    private double lyr;
    private double lxr;
    private double lxd;
    private double lyd;
    private double lzd;

    public FishingHook(Level level) {
        super(level);
        this.setSize(0.25F, 0.25F);
        this.alwaysVisible = true;
    }

    public FishingHook(Level level, double x, double y, double z) {
        this(level);
        this.setPos(x, y, z);
        this.alwaysVisible = true;
    }

    public FishingHook(Level level, Player owner) {
        super(level);
        this.alwaysVisible = true;
        this.owner = owner;
        this.owner.fishing = this;
        this.setSize(0.25F, 0.25F);
        this.moveTo(owner.x, owner.y + 1.62 - owner.heightOffset, owner.z, owner.yRot, owner.xRot);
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

    protected void defineSynchedData() {
    }

    public boolean shouldRenderAtSqrDistance(double distance) {
        double size = this.bb.getSize() * 4.0;
        size *= 64.0;
        return distance < size * size;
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

    public void lerpTo(double x, double y, double z, float yRot, float xRot, int steps) {
        this.lx = x;
        this.ly = y;
        this.lz = z;
        this.lyr = yRot;
        this.lxr = xRot;
        this.lSteps = steps;
        this.xd = this.lxd;
        this.yd = this.lyd;
        this.zd = this.lzd;
    }

    public void lerpMotion(double xd, double yd, double zd) {
        this.lxd = this.xd = xd;
        this.lyd = this.yd = yd;
        this.lzd = this.zd = zd;
    }

    public void tick() {
        super.tick();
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
        } else {
            if (!this.level.isOnline) {
                ItemInstance item = this.owner.getSelectedItem();
                if (this.owner.removed || !this.owner.isAlive() || item == null || item.getItem() != Item.fishingRod || this.distanceToSqr(this.owner) > 1024.0
                    )
                 {
                    this.remove();
                    this.owner.fishing = null;
                    return;
                }

                if (this.hookedIn != null) {
                    if (!this.hookedIn.removed) {
                        this.x = this.hookedIn.x;
                        this.y = this.hookedIn.bb.y0 + this.hookedIn.bbHeight * 0.8;
                        this.z = this.hookedIn.z;
                        return;
                    }

                    this.hookedIn = null;
                }
            }

            if (this.shakeTime > 0) {
                this.shakeTime--;
            }

            if (this.inGround) {
                int tile = this.level.getTile(this.xTile, this.yTile, this.zTile);
                if (tile == this.lastTile) {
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
            Vec3 l = Vec3.newTemp(this.x + this.xd, this.y + this.yd, this.z + this.zd);
            HitResult h = this.level.clip(from, l);
            from = Vec3.newTemp(this.x, this.y, this.z);
            l = Vec3.newTemp(this.x + this.xd, this.y + this.yd, this.z + this.zd);
            if (h != null) {
                l = Vec3.newTemp(h.pos.x, h.pos.y, h.pos.z);
            }

            Entity e = null;
            List entities = this.level.getEntities(this, this.bb.expand(this.xd, this.yd, this.zd).grow(1.0, 1.0, 1.0));
            double nearest = 0.0;

            for (int i = 0; i < entities.size(); i++) {
                Entity e2 = (Entity)entities.get(i);
                if (e2.isPickable() && (e2 != this.owner || this.flightTime >= 5)) {
                    float rr = 0.3F;
                    AABB bb = e2.bb.grow(rr, rr, rr);
                    HitResult hit = bb.clip(from, l);
                    if (hit != null) {
                        double dist = from.distanceTo(hit.pos);
                        if (dist < nearest || nearest == 0.0) {
                            e = e2;
                            nearest = dist;
                        }
                    }
                }
            }

            if (e != null) {
                h = new HitResult(e);
            }

            if (h != null) {
                if (h.entity != null) {
                    if (h.entity.hurt(this.owner, 0)) {
                        this.hookedIn = h.entity;
                    }
                } else {
                    this.inGround = true;
                }
            }

            if (!this.inGround) {
                this.move(this.xd, this.yd, this.zd);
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
                float inertia = 0.92F;
                if (this.onGround || this.horizontalCollision) {
                    inertia = 0.5F;
                }

                byte steps = 5;
                double water = 0.0;

                for (int i = 0; i < steps; i++) {
                    double y0 = this.bb.y0 + (this.bb.y1 - this.bb.y0) * (i + 0) / steps - 0.125 + 0.125;
                    double y1 = this.bb.y0 + (this.bb.y1 - this.bb.y0) * (i + 1) / steps - 0.125 + 0.125;
                    AABB bb = AABB.newTemp(this.bb.x0, y0, this.bb.z0, this.bb.x1, y1, this.bb.z1);
                    if (this.level.containsLiquid(bb, Material.water)) {
                        water += 1.0 / steps;
                    }
                }

                if (water > 0.0) {
                    if (this.nibble > 0) {
                        this.nibble--;
                    } else {
                        short odds = 500;
                        if (this.level.isRainingOn(Mth.floor(this.x), Mth.floor(this.y) + 1, Mth.floor(this.z))) {
                            odds = 300;
                        }

                        if (this.random.nextInt(odds) == 0) {
                            this.nibble = this.random.nextInt(30) + 10;
                            this.yd -= 0.2F;
                            this.level.playSound(this, "random.splash", 0.25F, 1.0F + (this.random.nextFloat() - this.random.nextFloat()) * 0.4F);
                            float yt = Mth.floor(this.bb.y0);

                            for (int i = 0; i < 1.0F + this.bbWidth * 20.0F; i++) {
                                float xo = (this.random.nextFloat() * 2.0F - 1.0F) * this.bbWidth;
                                float zo = (this.random.nextFloat() * 2.0F - 1.0F) * this.bbWidth;
                                this.level
                                    .addParticle("bubble", this.x + xo, yt + 1.0F, this.z + zo, this.xd, this.yd - this.random.nextFloat() * 0.2F, this.zd);
                            }

                            for (int i = 0; i < 1.0F + this.bbWidth * 20.0F; i++) {
                                float xo = (this.random.nextFloat() * 2.0F - 1.0F) * this.bbWidth;
                                float zo = (this.random.nextFloat() * 2.0F - 1.0F) * this.bbWidth;
                                this.level.addParticle("splash", this.x + xo, yt + 1.0F, this.z + zo, this.xd, this.yd, this.zd);
                            }
                        }
                    }
                }

                if (this.nibble > 0) {
                    this.yd = this.yd - this.random.nextFloat() * this.random.nextFloat() * this.random.nextFloat() * 0.2;
                }

                double bob = water * 2.0 - 1.0;
                this.yd += 0.04F * bob;
                if (water > 0.0) {
                    inertia = (float)(inertia * 0.9);
                    this.yd *= 0.8;
                }

                this.xd *= inertia;
                this.yd *= inertia;
                this.zd *= inertia;
                this.setPos(this.x, this.y, this.z);
            }
        }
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

    public float getShadowHeightOffs() {
        return 0.0F;
    }

    public int retrieve() {
        byte dmg = 0;
        if (this.hookedIn != null) {
            double xa = this.owner.x - this.x;
            double ya = this.owner.y - this.y;
            double za = this.owner.z - this.z;
            double dist = Mth.sqrt(xa * xa + ya * ya + za * za);
            double speed = 0.1;
            this.hookedIn.xd += xa * speed;
            this.hookedIn.yd = this.hookedIn.yd + (ya * speed + Mth.sqrt(dist) * 0.08);
            this.hookedIn.zd += za * speed;
            dmg = 3;
        } else if (this.nibble > 0) {
            ItemEntity itemEntity = new ItemEntity(this.level, this.x, this.y, this.z, new ItemInstance(Item.fish_raw));
            double xa = this.owner.x - this.x;
            double ya = this.owner.y - this.y;
            double za = this.owner.z - this.z;
            double dist = Mth.sqrt(xa * xa + ya * ya + za * za);
            double speed = 0.1;
            itemEntity.xd = xa * speed;
            itemEntity.yd = ya * speed + Mth.sqrt(dist) * 0.08;
            itemEntity.zd = za * speed;
            this.level.addEntity(itemEntity);
            this.owner.awardStat(Stats.fishCaught, 1);
            dmg = 1;
        }

        if (this.inGround) {
            dmg = 2;
        }

        this.remove();
        this.owner.fishing = null;
        return dmg;
    }
}
