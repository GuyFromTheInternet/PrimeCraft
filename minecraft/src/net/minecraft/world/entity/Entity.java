package net.minecraft.world.entity;

import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.DoubleTag;
import com.mojang.nbt.FloatTag;
import com.mojang.nbt.ListTag;
import java.util.List;
import java.util.Random;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightColor;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.LiquidTile;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public abstract class Entity {
    private static int entityCounter = 0;
    public int entityId = entityCounter++;
    public double viewScale = 1.0;
    public boolean blocksBuilding = false;
    public Entity rider;
    public Entity riding;
    public Level level;
    public double xo;
    public double yo;
    public double zo;
    public double x;
    public double y;
    public double z;
    public double xd;
    public double yd;
    public double zd;
    public float yRot;
    public float xRot;
    public float yRotO;
    public float xRotO;
    public final AABB bb = AABB.newPermanent(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    public boolean onGround = false;
    public boolean horizontalCollision;
    public boolean verticalCollision;
    public boolean collision = false;
    public boolean hurtMarked = false;
    public boolean hovered;
    public boolean slide = true;
    public boolean removed = false;
    public float heightOffset = 0.0F;
    public float bbWidth = 0.6F;
    public float bbHeight = 1.8F;
    public float walkDistO = 0.0F;
    public float walkDist = 0.0F;
    protected float fallDistance = 0.0F;
    private int nextStep = 1;
    public double xOld;
    public double yOld;
    public double zOld;
    public float ySlideOffset = 0.0F;
    public float footSize = 0.0F;
    public boolean noPhysics = false;
    public float pushthrough = 0.0F;
    protected Random random = new Random();
    public int tickCount = 0;
    public int flameTime = 1;
    public int onFire = 0;
    protected int airCapacity = 300;
    protected boolean wasInWater = false;
    public int invulnerableTime = 0;
    public int airSupply = 300;
    private boolean firstTick = true;
    public String customTextureUrl;
    public String customTextureUrl2;
    protected boolean fireImmune = false;
    protected SynchedEntityData entityData = new SynchedEntityData();
    public float minBrightness = 0.0F;
    private double xRideRotA;
    private double yRideRotA;
    public boolean inChunk = false;
    public int xChunk;
    public int yChunk;
    public int zChunk;
    public int xp;
    public int yp;
    public int zp;
    public boolean alwaysVisible;

    public Entity(Level level) {
        this.level = level;
        this.setPos(0.0, 0.0, 0.0);
        this.entityData.define(0, (byte)0);
        this.defineSynchedData();
    }

    protected abstract void defineSynchedData();

    public SynchedEntityData getEntityData() {
        return this.entityData;
    }

    public boolean equals(Object that) {
        return that instanceof Entity ? ((Entity)that).entityId == this.entityId : false;
    }

    public int hashCode() {
        return this.entityId;
    }

    protected void resetPos() {
        if (this.level != null) {
            while (this.y > 0.0) {
                this.setPos(this.x, this.y, this.z);
                if (this.level.getCubes(this, this.bb).size() == 0) {
                    break;
                }

                this.y++;
            }

            this.xd = this.yd = this.zd = 0.0;
            this.xRot = 0.0F;
        }
    }

    public void remove() {
        this.removed = true;
    }

    public float getFallDistance() {
        return this.fallDistance;
    }

    public void resetFallDistance() {
        this.fallDistance = 0.0F;
    }

    protected void setSize(float w, float h) {
        this.bbWidth = w;
        this.bbHeight = h;
    }

    protected void setRot(float yRot, float xRot) {
        this.yRot = yRot % 360.0F;
        this.xRot = xRot % 360.0F;
    }

    public void setPos(double x, double y, double z) {
        this.x = x;
        this.y = y;
        this.z = z;
        float w = this.bbWidth / 2.0F;
        float h = this.bbHeight;
        this.bb.set(x - w, y - this.heightOffset + this.ySlideOffset, z - w, x + w, y - this.heightOffset + this.ySlideOffset + h, z + w);
    }

    public void turn(float xo, float yo) {
        float xRotOld = this.xRot;
        float yRotOld = this.yRot;
        this.yRot = (float)(this.yRot + xo * 0.15);
        this.xRot = (float)(this.xRot - yo * 0.15);
        if (this.xRot < -90.0F) {
            this.xRot = -90.0F;
        }

        if (this.xRot > 90.0F) {
            this.xRot = 90.0F;
        }

        this.xRotO = this.xRotO + (this.xRot - xRotOld);
        this.yRotO = this.yRotO + (this.yRot - yRotOld);
    }

    public void tick() {
        this.baseTick();
    }

    public void baseTick() {
        if (this.riding != null && this.riding.removed) {
            this.riding = null;
        }

        this.tickCount++;
        this.walkDistO = this.walkDist;
        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        this.xRotO = this.xRot;
        this.yRotO = this.yRot;
        if (this.isInWater()) {
            if (!this.wasInWater && !this.firstTick) {
                float speed = Mth.sqrt(this.xd * this.xd * 0.2F + this.yd * this.yd + this.zd * this.zd * 0.2F) * 0.2F;
                if (speed > 1.0F) {
                    speed = 1.0F;
                }

                this.level.playSound(this, "random.splash", speed, 1.0F + (this.random.nextFloat() - this.random.nextFloat()) * 0.4F);
                float yt = Mth.floor(this.bb.y0);

                for (int i = 0; i < 1.0F + this.bbWidth * 20.0F; i++) {
                    float xo = (this.random.nextFloat() * 2.0F - 1.0F) * this.bbWidth;
                    float zo = (this.random.nextFloat() * 2.0F - 1.0F) * this.bbWidth;
                    this.level.addParticle("bubble", this.x + xo, yt + 1.0F, this.z + zo, this.xd, this.yd - this.random.nextFloat() * 0.2F, this.zd);
                }

                for (int i = 0; i < 1.0F + this.bbWidth * 20.0F; i++) {
                    float xo = (this.random.nextFloat() * 2.0F - 1.0F) * this.bbWidth;
                    float zo = (this.random.nextFloat() * 2.0F - 1.0F) * this.bbWidth;
                    this.level.addParticle("splash", this.x + xo, yt + 1.0F, this.z + zo, this.xd, this.yd, this.zd);
                }
            }

            this.fallDistance = 0.0F;
            this.wasInWater = true;
            this.onFire = 0;
        } else {
            this.wasInWater = false;
        }

        if (this.level.isOnline) {
            this.onFire = 0;
        } else if (this.onFire > 0) {
            if (this.fireImmune) {
                this.onFire -= 4;
                if (this.onFire < 0) {
                    this.onFire = 0;
                }
            } else {
                if (this.onFire % 20 == 0) {
                    this.hurt(null, 1);
                }

                this.onFire--;
            }
        }

        if (this.isInLava()) {
            this.lavaHurt();
        }

        if (this.y < -64.0) {
            this.outOfWorld();
        }

        if (!this.level.isOnline) {
            this.setSharedFlag(0, this.onFire > 0);
            this.setSharedFlag(2, this.riding != null);
        }

        this.firstTick = false;
    }

    protected void lavaHurt() {
        if (!this.fireImmune) {
            this.hurt(null, 4);
            this.onFire = 600;
        }
    }

    protected void outOfWorld() {
        this.remove();
    }

    public boolean isFree(double xa, double ya, double za) {
        AABB box = this.bb.cloneMove(xa, ya, za);
        List aABBs = this.level.getCubes(this, box);
        return aABBs.size() > 0 ? false : !this.level.containsAnyLiquid(box);
    }

    public void move(double xa, double ya, double za) {
        if (this.noPhysics) {
            this.bb.move(xa, ya, za);
            this.x = (this.bb.x0 + this.bb.x1) / 2.0;
            this.y = this.bb.y0 + this.heightOffset - this.ySlideOffset;
            this.z = (this.bb.z0 + this.bb.z1) / 2.0;
        } else {
            this.ySlideOffset *= 0.4F;
            double xo = this.x;
            double zo = this.z;
            if (this.hovered) {
                this.hovered = false;
                xa *= 0.25;
                ya *= 0.05F;
                za *= 0.25;
                this.xd = 0.0;
                this.yd = 0.0;
                this.zd = 0.0;
            }

            double xaOrg = xa;
            double yaOrg = ya;
            double zaOrg = za;
            AABB bbOrg = this.bb.copy();
            boolean sneaking = this.onGround && this.isSneaking();
            if (sneaking) {
                double d = 0.05;

                while (xa != 0.0 && this.level.getCubes(this, this.bb.cloneMove(xa, -1.0, 0.0)).size() == 0) {
                    if (xa < d && xa >= -d) {
                        xa = 0.0;
                    } else if (xa > 0.0) {
                        xa -= d;
                    } else {
                        xa += d;
                    }

                    xaOrg = xa;
                }

                for (; za != 0.0 && this.level.getCubes(this, this.bb.cloneMove(0.0, -1.0, za)).size() == 0; zaOrg = za) {
                    if (za < d && za >= -d) {
                        za = 0.0;
                    } else if (za > 0.0) {
                        za -= d;
                    } else {
                        za += d;
                    }
                }
            }

            List aABBs = this.level.getCubes(this, this.bb.expand(xa, ya, za));

            for (int i = 0; i < aABBs.size(); i++) {
                ya = ((AABB)aABBs.get(i)).clipYCollide(this.bb, ya);
            }

            this.bb.move(0.0, ya, 0.0);
            if (!this.slide && yaOrg != ya) {
                za = 0.0;
                ya = 0.0;
                xa = 0.0;
            }

            boolean og = this.onGround || yaOrg != ya && yaOrg < 0.0;

            for (int i = 0; i < aABBs.size(); i++) {
                xa = ((AABB)aABBs.get(i)).clipXCollide(this.bb, xa);
            }

            this.bb.move(xa, 0.0, 0.0);
            if (!this.slide && xaOrg != xa) {
                za = 0.0;
                ya = 0.0;
                xa = 0.0;
            }

            for (int i = 0; i < aABBs.size(); i++) {
                za = ((AABB)aABBs.get(i)).clipZCollide(this.bb, za);
            }

            this.bb.move(0.0, 0.0, za);
            if (!this.slide && zaOrg != za) {
                za = 0.0;
                ya = 0.0;
                xa = 0.0;
            }

            if (this.footSize > 0.0F && og && (sneaking || this.ySlideOffset < 0.05F) && (xaOrg != xa || zaOrg != za)) {
                double xaN = xa;
                double yaN = ya;
                double zaN = za;
                xa = xaOrg;
                ya = this.footSize;
                za = zaOrg;
                AABB normal = this.bb.copy();
                this.bb.set(bbOrg);
                aABBs = this.level.getCubes(this, this.bb.expand(xa, ya, za));

                for (int i = 0; i < aABBs.size(); i++) {
                    ya = ((AABB)aABBs.get(i)).clipYCollide(this.bb, ya);
                }

                this.bb.move(0.0, ya, 0.0);
                if (!this.slide && yaOrg != ya) {
                    za = 0.0;
                    ya = 0.0;
                    xa = 0.0;
                }

                for (int i = 0; i < aABBs.size(); i++) {
                    xa = ((AABB)aABBs.get(i)).clipXCollide(this.bb, xa);
                }

                this.bb.move(xa, 0.0, 0.0);
                if (!this.slide && xaOrg != xa) {
                    za = 0.0;
                    ya = 0.0;
                    xa = 0.0;
                }

                for (int i = 0; i < aABBs.size(); i++) {
                    za = ((AABB)aABBs.get(i)).clipZCollide(this.bb, za);
                }

                this.bb.move(0.0, 0.0, za);
                if (!this.slide && zaOrg != za) {
                    za = 0.0;
                    ya = 0.0;
                    xa = 0.0;
                }

                if (!this.slide && yaOrg != ya) {
                    za = 0.0;
                    ya = 0.0;
                    xa = 0.0;
                } else {
                    ya = -this.footSize;

                    for (int i = 0; i < aABBs.size(); i++) {
                        ya = ((AABB)aABBs.get(i)).clipYCollide(this.bb, ya);
                    }

                    this.bb.move(0.0, ya, 0.0);
                }

                if (xaN * xaN + zaN * zaN >= xa * xa + za * za) {
                    xa = xaN;
                    ya = yaN;
                    za = zaN;
                    this.bb.set(normal);
                } else {
                    double offs = this.bb.y0 - (int)this.bb.y0;
                    if (offs > 0.0) {
                        this.ySlideOffset = (float)(this.ySlideOffset + (offs + 0.01));
                    }
                }
            }

            this.x = (this.bb.x0 + this.bb.x1) / 2.0;
            this.y = this.bb.y0 + this.heightOffset - this.ySlideOffset;
            this.z = (this.bb.z0 + this.bb.z1) / 2.0;
            this.horizontalCollision = xaOrg != xa || zaOrg != za;
            this.verticalCollision = yaOrg != ya;
            this.onGround = yaOrg != ya && yaOrg < 0.0;
            this.collision = this.horizontalCollision || this.verticalCollision;
            this.checkFallDamage(ya, this.onGround);
            if (xaOrg != xa) {
                this.xd = 0.0;
            }

            if (yaOrg != ya) {
                this.yd = 0.0;
            }

            if (zaOrg != za) {
                this.zd = 0.0;
            }

            double xm = this.x - xo;
            double zm = this.z - zo;
            if (this.makeStepSound() && !sneaking && this.riding == null) {
                this.walkDist = (float)(this.walkDist + Mth.sqrt(xm * xm + zm * zm) * 0.6);
                int xt = Mth.floor(this.x);
                int yt = Mth.floor(this.y - 0.2F - this.heightOffset);
                int zt = Mth.floor(this.z);
                int under = this.level.getTile(xt, yt, zt);
                if (this.level.getTile(xt, yt - 1, zt) == Tile.fence.id) {
                    under = this.level.getTile(xt, yt - 1, zt);
                }

                if (this.walkDist > this.nextStep && under > 0) {
                    this.nextStep++;
                    Tile.SoundType soundType = Tile.tiles[under].soundType;
                    if (this.level.getTile(xt, yt + 1, zt) == Tile.topSnow.id) {
                        soundType = Tile.topSnow.soundType;
                        this.level.playSound(this, soundType.getStepSound(), soundType.getVolume() * 0.15F, soundType.getPitch());
                    } else if (!Tile.tiles[under].material.isLiquid()) {
                        this.level.playSound(this, soundType.getStepSound(), soundType.getVolume() * 0.15F, soundType.getPitch());
                    }

                    Tile.tiles[under].stepOn(this.level, xt, yt, zt, this);
                }
            }

            int x0 = Mth.floor(this.bb.x0 + 0.001);
            int y0 = Mth.floor(this.bb.y0 + 0.001);
            int z0 = Mth.floor(this.bb.z0 + 0.001);
            int x1 = Mth.floor(this.bb.x1 - 0.001);
            int y1 = Mth.floor(this.bb.y1 - 0.001);
            int z1 = Mth.floor(this.bb.z1 - 0.001);
            if (this.level.hasChunksAt(x0, y0, z0, x1, y1, z1)) {
                for (int x = x0; x <= x1; x++) {
                    for (int y = y0; y <= y1; y++) {
                        for (int z = z0; z <= z1; z++) {
                            int t = this.level.getTile(x, y, z);
                            if (t > 0) {
                                Tile.tiles[t].entityInside(this.level, x, y, z, this);
                            }
                        }
                    }
                }
            }

            boolean water = this.isInWaterOrRainedOn();
            if (this.level.containsFireTile(this.bb.shrink(0.001, 0.001, 0.001))) {
                this.burn(1);
                if (!water) {
                    this.onFire++;
                    if (this.onFire == 0) {
                        this.onFire = 300;
                    }
                }
            } else if (this.onFire <= 0) {
                this.onFire = -this.flameTime;
            }

            if (water && this.onFire > 0) {
                this.level.playSound(this, "random.fizz", 0.7F, 1.6F + (this.random.nextFloat() - this.random.nextFloat()) * 0.4F);
                this.onFire = -this.flameTime;
            }
        }
    }

    protected boolean makeStepSound() {
        return true;
    }

    protected void checkFallDamage(double ya, boolean onGround) {
        if (onGround) {
            if (this.fallDistance > 0.0F) {
                this.causeFallDamage(this.fallDistance);
                this.fallDistance = 0.0F;
            }
        } else if (ya < 0.0) {
            this.fallDistance = (float)(this.fallDistance - ya);
        }
    }

    public AABB getCollideBox() {
        return null;
    }

    protected void burn(int dmg) {
        if (!this.fireImmune) {
            this.hurt(null, dmg);
        }
    }

    protected void causeFallDamage(float fallDamage2) {
        if (this.rider != null) {
            this.rider.causeFallDamage(fallDamage2);
        }
    }

    public boolean isInWaterOrRainedOn() {
        return this.wasInWater || this.level.isRainingOn(Mth.floor(this.x), Mth.floor(this.y), Mth.floor(this.z));
    }

    public boolean isWasInWater() {
        return this.wasInWater;
    }

    public boolean isInWater() {
        return this.level.checkAndHandleWater(this.bb.grow(0.0, -0.4F, 0.0).shrink(0.001, 0.001, 0.001), Material.water, this);
    }

    public boolean isUnderLiquid(Material material) {
        double yp = this.y + this.getHeadHeight();
        int xt = Mth.floor(this.x);
        int yt = Mth.floor(Mth.floor(yp));
        int zt = Mth.floor(this.z);
        int t = this.level.getTile(xt, yt, zt);
        if (t != 0 && Tile.tiles[t].material == material) {
            float hh = LiquidTile.getHeight(this.level.getData(xt, yt, zt)) - 0.11111111F;
            float h = yt + 1 - hh;
            return yp < h;
        } else {
            return false;
        }
    }

    public float getHeadHeight() {
        return 0.0F;
    }

    public boolean isInLava() {
        return this.level.containsMaterial(this.bb.grow(-0.1F, -0.4F, -0.1F), Material.lava);
    }

    public void moveRelative(float xa, float za, float speed) {
        float dist = Mth.sqrt(xa * xa + za * za);
        if (!(dist < 0.01F)) {
            if (dist < 1.0F) {
                dist = 1.0F;
            }

            dist = speed / dist;
            xa *= dist;
            za *= dist;
            float sin = Mth.sin(this.yRot * (float) Math.PI / 180.0F);
            float cos = Mth.cos(this.yRot * (float) Math.PI / 180.0F);
            this.xd += xa * cos - za * sin;
            this.zd += za * cos + xa * sin;
        }
    }

    public float getBrightness(float a) {
        int xTile = Mth.floor(this.x);
        double hh = (this.bb.y1 - this.bb.y0) * 0.66;
        int yTile = Mth.floor(this.y - this.heightOffset + hh);
        int zTile = Mth.floor(this.z);
        if (this.level
            .hasChunksAt(
                Mth.floor(this.bb.x0), Mth.floor(this.bb.y0), Mth.floor(this.bb.z0), Mth.floor(this.bb.x1), Mth.floor(this.bb.y1), Mth.floor(this.bb.z1)
            )) {
            float br = this.level.getBrightness(xTile, yTile, zTile);
            if (br < this.minBrightness) {
                br = this.minBrightness;
            }

            return br;
        } else {
            return this.minBrightness;
        }
    }

    /** The sky and block light the entity is drawn with, as a {@link LightColor}: taken where getBrightness takes it. */
    public int getLightColor(float a) {
        int xTile = Mth.floor(this.x);
        double hh = (this.bb.y1 - this.bb.y0) * 0.66;
        int yTile = Mth.floor(this.y - this.heightOffset + hh);
        int zTile = Mth.floor(this.z);
        if (this.minBrightness > 0.0F) {
            return LightColor.FULL_BRIGHT;
        } else {
            return this.level
                    .hasChunksAt(
                        Mth.floor(this.bb.x0), Mth.floor(this.bb.y0), Mth.floor(this.bb.z0), Mth.floor(this.bb.x1), Mth.floor(this.bb.y1), Mth.floor(this.bb.z1)
                    )
                ? this.level.getLightColor(xTile, yTile, zTile, 0)
                : 0;
        }
    }

    public void setLevel(Level level) {
        this.level = level;
    }

    public void absMoveTo(double x, double y, double z, float yRot, float xRot) {
        this.xo = this.x = x;
        this.yo = this.y = y;
        this.zo = this.z = z;
        this.yRotO = this.yRot = yRot;
        this.xRotO = this.xRot = xRot;
        this.ySlideOffset = 0.0F;
        double yRotDiff = this.yRotO - yRot;
        if (yRotDiff < -180.0) {
            this.yRotO += 360.0F;
        }

        if (yRotDiff >= 180.0) {
            this.yRotO -= 360.0F;
        }

        this.setPos(this.x, this.y, this.z);
        this.setRot(yRot, xRot);
    }

    public void moveTo(double x, double y, double z, float yRot, float xRot) {
        this.xOld = this.xo = this.x = x;
        this.yOld = this.yo = this.y = y + this.heightOffset;
        this.zOld = this.zo = this.z = z;
        this.yRot = yRot;
        this.xRot = xRot;
        this.setPos(this.x, this.y, this.z);
    }

    public float distanceTo(Entity e) {
        float xd = (float)(this.x - e.x);
        float yd = (float)(this.y - e.y);
        float zd = (float)(this.z - e.z);
        return Mth.sqrt(xd * xd + yd * yd + zd * zd);
    }

    public double distanceToSqr(double x2, double y2, double z2) {
        double xd = this.x - x2;
        double yd = this.y - y2;
        double zd = this.z - z2;
        return xd * xd + yd * yd + zd * zd;
    }

    public double distanceTo(double x2, double y2, double z2) {
        double xd = this.x - x2;
        double yd = this.y - y2;
        double zd = this.z - z2;
        return Mth.sqrt(xd * xd + yd * yd + zd * zd);
    }

    public double distanceToSqr(Entity e) {
        double xd = this.x - e.x;
        double yd = this.y - e.y;
        double zd = this.z - e.z;
        return xd * xd + yd * yd + zd * zd;
    }

    public void playerTouch(Player player) {
    }

    public void push(Entity e) {
        if (e.rider != this && e.riding != this) {
            double xa = e.x - this.x;
            double za = e.z - this.z;
            double dd = Mth.asbMax(xa, za);
            if (dd >= 0.01F) {
                dd = Mth.sqrt(dd);
                xa /= dd;
                za /= dd;
                double pow = 1.0 / dd;
                if (pow > 1.0) {
                    pow = 1.0;
                }

                xa *= pow;
                za *= pow;
                xa *= 0.05F;
                za *= 0.05F;
                xa *= 1.0F - this.pushthrough;
                za *= 1.0F - this.pushthrough;
                this.push(-xa, 0.0, -za);
                e.push(xa, 0.0, za);
            }
        }
    }

    public void push(double xa, double ya, double za) {
        this.xd += xa;
        this.yd += ya;
        this.zd += za;
    }

    protected void markHurt() {
        this.hurtMarked = true;
    }

    public boolean hurt(Entity source, int damage) {
        this.markHurt();
        return false;
    }

    public boolean isPickable() {
        return false;
    }

    public boolean isPushable() {
        return false;
    }

    public void awardKillScore(Entity victim, int score) {
    }

    public boolean shouldRender(Vec3 c) {
        double xd = this.x - c.x;
        double yd = this.y - c.y;
        double zd = this.z - c.z;
        double distance = xd * xd + yd * yd + zd * zd;
        return this.shouldRenderAtSqrDistance(distance);
    }

    public boolean shouldRenderAtSqrDistance(double distance) {
        double size = this.bb.getSize();
        size *= 64.0 * this.viewScale;
        return distance < size * size;
    }

    public String getTexture() {
        return null;
    }

    public boolean save(CompoundTag entityTag) {
        String value = this.getEncodeId();
        if (!this.removed && value != null) {
            entityTag.putString("id", value);
            this.saveWithoutId(entityTag);
            return true;
        } else {
            return false;
        }
    }

    public void saveWithoutId(CompoundTag entityTag) {
        entityTag.put("Pos", this.newDoubleList(this.x, this.y + this.ySlideOffset, this.z));
        entityTag.put("Motion", this.newDoubleList(this.xd, this.yd, this.zd));
        entityTag.put("Rotation", this.newFloatList(this.yRot, this.xRot));
        entityTag.putFloat("FallDistance", this.fallDistance);
        entityTag.putShort("Fire", (short)this.onFire);
        entityTag.putShort("Air", (short)this.airSupply);
        entityTag.putBoolean("OnGround", this.onGround);
        this.addAdditonalSaveData(entityTag);
    }

    public void load(CompoundTag entityTag) {
        ListTag pos = entityTag.getList("Pos");
        ListTag motion = entityTag.getList("Motion");
        ListTag rotation = entityTag.getList("Rotation");
        this.xd = ((DoubleTag)motion.get(0)).data;
        this.yd = ((DoubleTag)motion.get(1)).data;
        this.zd = ((DoubleTag)motion.get(2)).data;
        if (Math.abs(this.xd) > 10.0) {
            this.xd = 0.0;
        }

        if (Math.abs(this.yd) > 10.0) {
            this.yd = 0.0;
        }

        if (Math.abs(this.zd) > 10.0) {
            this.zd = 0.0;
        }

        this.xo = this.xOld = this.x = ((DoubleTag)pos.get(0)).data;
        this.yo = this.yOld = this.y = ((DoubleTag)pos.get(1)).data;
        this.zo = this.zOld = this.z = ((DoubleTag)pos.get(2)).data;
        this.yRotO = this.yRot = ((FloatTag)rotation.get(0)).data;
        this.xRotO = this.xRot = ((FloatTag)rotation.get(1)).data;
        this.fallDistance = entityTag.getFloat("FallDistance");
        this.onFire = entityTag.getShort("Fire");
        this.airSupply = entityTag.getShort("Air");
        this.onGround = entityTag.getBoolean("OnGround");
        this.setPos(this.x, this.y, this.z);
        this.setRot(this.yRot, this.xRot);
        this.readAdditionalSaveData(entityTag);
    }

    protected final String getEncodeId() {
        return EntityIO.getEncodeId(this);
    }

    protected abstract void readAdditionalSaveData(CompoundTag tag);

    protected abstract void addAdditonalSaveData(CompoundTag tag);

    protected ListTag<DoubleTag> newDoubleList(double... values) {
        ListTag listTag = new ListTag();

        for (double value : values) {
            listTag.add(new DoubleTag(value));
        }

        return listTag;
    }

    protected ListTag<FloatTag> newFloatList(float... values) {
        ListTag listTag = new ListTag();

        for (float value : values) {
            listTag.add(new FloatTag(value));
        }

        return listTag;
    }

    public ItemEntity spawnAtLocation(int resource, int count) {
        return this.spawnAtLocation(resource, count, 0.0F);
    }

    public ItemEntity spawnAtLocation(int resource, int count, float yOffs) {
        return this.spawnAtLocation(new ItemInstance(resource, count, 0), yOffs);
    }

    public ItemEntity spawnAtLocation(ItemInstance itemInstance, float yOffs) {
        ItemEntity ie = new ItemEntity(this.level, this.x, this.y + yOffs, this.z, itemInstance);
        ie.throwTime = 10;
        this.level.addEntity(ie);
        return ie;
    }

    public boolean isAlive() {
        return !this.removed;
    }

    public boolean isInWall() {
        for (int i = 0; i < 8; i++) {
            float xo = ((i >> 0) % 2 - 0.5F) * this.bbWidth * 0.9F;
            float yo = ((i >> 1) % 2 - 0.5F) * 0.1F;
            float zo = ((i >> 2) % 2 - 0.5F) * this.bbWidth * 0.9F;
            int xt = Mth.floor(this.x + xo);
            int yt = Mth.floor(this.y + this.getHeadHeight() + yo);
            int zt = Mth.floor(this.z + zo);
            if (this.level.isSolidTile(xt, yt, zt)) {
                return true;
            }
        }

        return false;
    }

    public boolean interact(Player player) {
        return false;
    }

    public AABB getCollideAgainstBox(Entity e) {
        return null;
    }

    public void rideTick() {
        if (this.riding.removed) {
            this.riding = null;
        } else {
            this.xd = 0.0;
            this.yd = 0.0;
            this.zd = 0.0;
            this.tick();
            if (this.riding != null) {
                this.riding.positionRider();
                this.yRideRotA = this.yRideRotA + (this.riding.yRot - this.riding.yRotO);
                this.xRideRotA = this.xRideRotA + (this.riding.xRot - this.riding.xRotO);

                while (this.yRideRotA >= 180.0) {
                    this.yRideRotA -= 360.0;
                }

                while (this.yRideRotA < -180.0) {
                    this.yRideRotA += 360.0;
                }

                while (this.xRideRotA >= 180.0) {
                    this.xRideRotA -= 360.0;
                }

                while (this.xRideRotA < -180.0) {
                    this.xRideRotA += 360.0;
                }

                double yra = this.yRideRotA * 0.5;
                double xra = this.xRideRotA * 0.5;
                float max = 10.0F;
                if (yra > max) {
                    yra = max;
                }

                if (yra < -max) {
                    yra = -max;
                }

                if (xra > max) {
                    xra = max;
                }

                if (xra < -max) {
                    xra = -max;
                }

                this.yRideRotA -= yra;
                this.xRideRotA -= xra;
                this.yRot = (float)(this.yRot + yra);
                this.xRot = (float)(this.xRot + xra);
            }
        }
    }

    public void positionRider() {
        this.rider.setPos(this.x, this.y + this.getRideHeight() + this.rider.getRidingHeight(), this.z);
    }

    public double getRidingHeight() {
        return this.heightOffset;
    }

    public double getRideHeight() {
        return this.bbHeight * 0.75;
    }

    public void ride(Entity riding) {
        this.xRideRotA = 0.0;
        this.yRideRotA = 0.0;
        if (riding == null) {
            if (this.riding != null) {
                this.moveTo(this.riding.x, this.riding.bb.y0 + this.riding.bbHeight, this.riding.z, this.yRot, this.xRot);
                this.riding.rider = null;
            }

            this.riding = null;
        } else if (this.riding == riding) {
            this.riding.rider = null;
            this.riding = null;
            this.moveTo(riding.x, riding.bb.y0 + riding.bbHeight, riding.z, this.yRot, this.xRot);
        } else {
            if (this.riding != null) {
                this.riding.rider = null;
            }

            if (riding.rider != null) {
                riding.rider.riding = null;
            }

            this.riding = riding;
            riding.rider = this;
        }
    }

    public void lerpTo(double x, double y, double z, float yRot, float xRot, int steps) {
        this.setPos(x, y, z);
        this.setRot(yRot, xRot);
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

    public float getPickRadius() {
        return 0.1F;
    }

    public Vec3 getLookAngle() {
        return null;
    }

    public void handleInsidePortal() {
    }

    public void lerpMotion(double xd, double yd, double zd) {
        this.xd = xd;
        this.yd = yd;
        this.zd = zd;
    }

    public void handleEntityEvent(byte eventId) {
    }

    public void animateHurt() {
    }

    public void prepareCustomTextures() {
    }

    public void setEquippedSlot(int slot, int item, int auxValue) {
    }

    public boolean isOnFire() {
        return this.onFire > 0 || this.getSharedFlag(0);
    }

    public boolean isRiding() {
        return this.riding != null || this.getSharedFlag(2);
    }

    public boolean isSneaking() {
        return this.getSharedFlag(1);
    }

    /** Crouches or stands, for entities whose crouching is not driven by their own controls. */
    public void setSneaking(boolean sneaking) {
        this.setSharedFlag(1, sneaking);
    }

    protected boolean getSharedFlag(int flag) {
        return (this.entityData.getByte(0) & 1 << flag) != 0;
    }

    protected void setSharedFlag(int flag, boolean value) {
        byte current = this.entityData.getByte(0);
        if (value) {
            this.entityData.set(0, (byte)(current | 1 << flag));
        } else {
            this.entityData.set(0, (byte)(current & ~(1 << flag)));
        }
    }

    public void lightningHit(Lightning lightning) {
        this.burn(5);
        this.onFire++;
        if (this.onFire == 0) {
            this.onFire = 300;
        }
    }

    public void mobKilled(Mob mob) {
    }

    protected boolean checkInTile(double x, double y, double z) {
        int xTile = Mth.floor(x);
        int yTile = Mth.floor(y);
        int zTile = Mth.floor(z);
        double xd = x - xTile;
        double yd = y - yTile;
        double zd = z - zTile;
        if (this.level.isSolidTile(xTile, yTile, zTile)) {
            boolean west = !this.level.isSolidTile(xTile - 1, yTile, zTile);
            boolean east = !this.level.isSolidTile(xTile + 1, yTile, zTile);
            boolean up = !this.level.isSolidTile(xTile, yTile - 1, zTile);
            boolean down = !this.level.isSolidTile(xTile, yTile + 1, zTile);
            boolean north = !this.level.isSolidTile(xTile, yTile, zTile - 1);
            boolean south = !this.level.isSolidTile(xTile, yTile, zTile + 1);
            byte dir = -1;
            double closest = 9999.0;
            if (west && xd < closest) {
                closest = xd;
                dir = 0;
            }

            if (east && 1.0 - xd < closest) {
                closest = 1.0 - xd;
                dir = 1;
            }

            if (up && yd < closest) {
                closest = yd;
                dir = 2;
            }

            if (down && 1.0 - yd < closest) {
                closest = 1.0 - yd;
                dir = 3;
            }

            if (north && zd < closest) {
                closest = zd;
                dir = 4;
            }

            if (south && 1.0 - zd < closest) {
                closest = 1.0 - zd;
                dir = 5;
            }

            float speed = this.random.nextFloat() * 0.2F + 0.1F;
            if (dir == 0) {
                this.xd = -speed;
            }

            if (dir == 1) {
                this.xd = speed;
            }

            if (dir == 2) {
                this.yd = -speed;
            }

            if (dir == 3) {
                this.yd = speed;
            }

            if (dir == 4) {
                this.zd = -speed;
            }

            if (dir == 5) {
                this.zd = speed;
            }
        }

        return false;
    }
}
