package net.minecraft.world.entity.item;

import com.mojang.nbt.CompoundTag;
import java.util.List;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import util.Mth;

public class Boat extends Entity {
    public int damage = 0;
    public int hurtTime = 0;
    public int hurtDir = 1;
    private int lSteps;
    private double lx;
    private double ly;
    private double lz;
    private double lyr;
    private double lxr;
    private double lxd;
    private double lyd;
    private double lzd;

    public Boat(Level level) {
        super(level);
        this.blocksBuilding = true;
        this.setSize(1.5F, 0.6F);
        this.heightOffset = this.bbHeight / 2.0F;
    }

    protected boolean makeStepSound() {
        return false;
    }

    protected void defineSynchedData() {
    }

    public AABB getCollideAgainstBox(Entity e) {
        return e.bb;
    }

    public AABB getCollideBox() {
        return this.bb;
    }

    public boolean isPushable() {
        return true;
    }

    public Boat(Level level, double xo, double yo, double zo) {
        this(level);
        this.setPos(xo, yo + this.heightOffset, zo);
        this.xd = 0.0;
        this.yd = 0.0;
        this.zd = 0.0;
        this.xo = xo;
        this.yo = yo;
        this.zo = zo;
    }

    public double getRideHeight() {
        return this.bbHeight * 0.0 - 0.3F;
    }

    public boolean hurt(Entity source, int dmg) {
        if (!this.level.isOnline && !this.removed) {
            this.hurtDir = -this.hurtDir;
            this.hurtTime = 10;
            this.damage += dmg * 10;
            this.markHurt();
            if (this.damage > 40) {
                if (this.rider != null) {
                    this.rider.ride(this);
                }

                for (int i = 0; i < 3; i++) {
                    this.spawnAtLocation(Tile.wood.id, 1, 0.0F);
                }

                for (int i = 0; i < 2; i++) {
                    this.spawnAtLocation(Item.stick.id, 1, 0.0F);
                }

                this.remove();
            }

            return true;
        } else {
            return true;
        }
    }

    public void animateHurt() {
        this.hurtDir = -this.hurtDir;
        this.hurtTime = 10;
        this.damage = this.damage + this.damage * 10;
    }

    public boolean isPickable() {
        return !this.removed;
    }

    public void lerpTo(double x, double y, double z, float yRot, float xRot, int steps) {
        this.lx = x;
        this.ly = y;
        this.lz = z;
        this.lyr = yRot;
        this.lxr = xRot;
        this.lSteps = steps + 4;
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
        if (this.hurtTime > 0) {
            this.hurtTime--;
        }

        if (this.damage > 0) {
            this.damage--;
        }

        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        byte steps = 5;
        double water = 0.0;

        for (int i = 0; i < steps; i++) {
            double y0 = this.bb.y0 + (this.bb.y1 - this.bb.y0) * (i + 0) / steps - 0.125;
            double y1 = this.bb.y0 + (this.bb.y1 - this.bb.y0) * (i + 1) / steps - 0.125;
            AABB slice = AABB.newTemp(this.bb.x0, y0, this.bb.z0, this.bb.x1, y1, this.bb.z1);
            if (this.level.containsLiquid(slice, Material.water)) {
                water += 1.0 / steps;
            }
        }

        if (this.level.isOnline) {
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
                double x = this.x + this.xd;
                double y = this.y + this.yd;
                double z = this.z + this.zd;
                this.setPos(x, y, z);
                if (this.onGround) {
                    this.xd *= 0.5;
                    this.yd *= 0.5;
                    this.zd *= 0.5;
                }

                this.xd *= 0.99F;
                this.yd *= 0.95F;
                this.zd *= 0.99F;
            }
        } else {
            if (water < 1.0) {
                double bob = water * 2.0 - 1.0;
                this.yd += 0.04F * bob;
            } else {
                if (this.yd < 0.0) {
                    this.yd /= 2.0;
                }

                this.yd += 0.007F;
            }

            if (this.rider != null) {
                this.xd = this.xd + this.rider.xd * 0.2;
                this.zd = this.zd + this.rider.zd * 0.2;
            }

            double max = 0.4;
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

            if (this.onGround) {
                this.xd *= 0.5;
                this.yd *= 0.5;
                this.zd *= 0.5;
            }

            this.move(this.xd, this.yd, this.zd);
            double speed = Math.sqrt(this.xd * this.xd + this.zd * this.zd);
            if (speed > 0.15) {
                double cos = Math.cos(this.yRot * Math.PI / 180.0);
                double sin = Math.sin(this.yRot * Math.PI / 180.0);

                for (int i = 0; i < 1.0 + speed * 60.0; i++) {
                    double side = this.random.nextFloat() * 2.0F - 1.0F;
                    double dir = (this.random.nextInt(2) * 2 - 1) * 0.7;
                    if (this.random.nextBoolean()) {
                        double x = this.x - cos * side * 0.8 + sin * dir;
                        double z = this.z - sin * side * 0.8 - cos * dir;
                        this.level.addParticle("splash", x, this.y - 0.125, z, this.xd, this.yd, this.zd);
                    } else {
                        double x = this.x + cos + sin * side * 0.7;
                        double z = this.z + sin - cos * side * 0.7;
                        this.level.addParticle("splash", x, this.y - 0.125, z, this.xd, this.yd, this.zd);
                    }
                }
            }

            if (!this.horizontalCollision || !(speed > 0.15)) {
                this.xd *= 0.99F;
                this.yd *= 0.95F;
                this.zd *= 0.99F;
            } else if (!this.level.isOnline) {
                this.remove();

                for (int i = 0; i < 3; i++) {
                    this.spawnAtLocation(Tile.wood.id, 1, 0.0F);
                }

                for (int i = 0; i < 2; i++) {
                    this.spawnAtLocation(Item.stick.id, 1, 0.0F);
                }
            }

            this.xRot = 0.0F;
            double yRot = this.yRot;
            double xDiff = this.xo - this.x;
            double zDiff = this.zo - this.z;
            if (xDiff * xDiff + zDiff * zDiff > 0.001) {
                yRot = (float)(Math.atan2(zDiff, xDiff) * 180.0 / Math.PI);
            }

            double yRotDiff = yRot - this.yRot;

            while (yRotDiff >= 180.0) {
                yRotDiff -= 360.0;
            }

            while (yRotDiff < -180.0) {
                yRotDiff += 360.0;
            }

            if (yRotDiff > 20.0) {
                yRotDiff = 20.0;
            }

            if (yRotDiff < -20.0) {
                yRotDiff = -20.0;
            }

            this.yRot = (float)(this.yRot + yRotDiff);
            this.setRot(this.yRot, this.xRot);
            List entities = this.level.getEntities(this, this.bb.grow(0.2F, 0.0, 0.2F));
            if (entities != null && entities.size() > 0) {
                for (int i = 0; i < entities.size(); i++) {
                    Entity e = (Entity)entities.get(i);
                    if (e != this.rider && e.isPushable() && e instanceof Boat) {
                        e.push(this);
                    }
                }
            }

            for (int i = 0; i < 4; i++) {
                int xt = Mth.floor(this.x + (i % 2 - 0.5) * 0.8);
                int y = Mth.floor(this.y);
                int zt = Mth.floor(this.z + (i / 2 - 0.5) * 0.8);
                if (this.level.getTile(xt, y, zt) == Tile.topSnow.id) {
                    this.level.setTile(xt, y, zt, 0);
                }
            }

            if (this.rider != null && this.rider.removed) {
                this.rider = null;
            }
        }
    }

    public void positionRider() {
        if (this.rider != null) {
            double xo = Math.cos(this.yRot * Math.PI / 180.0) * 0.4;
            double zo = Math.sin(this.yRot * Math.PI / 180.0) * 0.4;
            this.rider.setPos(this.x + xo, this.y + this.getRideHeight() + this.rider.getRidingHeight(), this.z + zo);
        }
    }

    protected void addAdditonalSaveData(CompoundTag entityTag) {
    }

    protected void readAdditionalSaveData(CompoundTag tag) {
    }

    public float getShadowHeightOffs() {
        return 0.0F;
    }

    public boolean interact(Player player) {
        if (this.rider != null && this.rider instanceof Player && this.rider != player) {
            return true;
        }

        if (!this.level.isOnline) {
            player.ride(this);
        }

        return true;
    }
}
