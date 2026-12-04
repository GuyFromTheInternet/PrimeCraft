package net.minecraft.world.entity.item;

import com.mojang.nbt.CompoundTag;
import com.mojang.nbt.ListTag;
import java.util.List;
import net.minecraft.world.Container;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.RailTile;
import net.minecraft.world.level.tile.Tile;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class Minecart extends Entity implements Container {
    private ItemInstance[] items = new ItemInstance[36];
    public int damage = 0;
    public int hurtTime = 0;
    public int hurtDir = 1;
    private boolean flipped = false;
    public int type;
    public int fuel;
    public double xPush;
    public double zPush;
    private static final int[][][] EXITS = new int[][][]{
        {{0, 0, -1}, {0, 0, 1}},
        {{-1, 0, 0}, {1, 0, 0}},
        {{-1, -1, 0}, {1, 0, 0}},
        {{-1, 0, 0}, {1, -1, 0}},
        {{0, 0, -1}, {0, -1, 1}},
        {{0, -1, -1}, {0, 0, 1}},
        {{0, 0, 1}, {1, 0, 0}},
        {{0, 0, 1}, {-1, 0, 0}},
        {{0, 0, -1}, {-1, 0, 0}},
        {{0, 0, -1}, {1, 0, 0}}
    };
    private int lSteps;
    private double lx;
    private double ly;
    private double lz;
    private double lyr;
    private double lxr;
    private double lxd;
    private double lyd;
    private double lzd;

    public Minecart(Level level) {
        super(level);
        this.blocksBuilding = true;
        this.setSize(0.98F, 0.7F);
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
        return null;
    }

    public boolean isPushable() {
        return true;
    }

    public Minecart(Level level, double xo, double yo, double zo, int type) {
        this(level);
        this.setPos(xo, yo + this.heightOffset, zo);
        this.xd = 0.0;
        this.yd = 0.0;
        this.zd = 0.0;
        this.xo = xo;
        this.yo = yo;
        this.zo = zo;
        this.type = type;
    }

    public double getRideHeight() {
        return this.bbHeight * 0.0 - 0.3F;
    }

    public boolean hurt(Entity source, int dmg) {
        if (!this.level.isOnline && !this.removed) {
            this.hurtDir = -this.hurtDir;
            this.hurtTime = 10;
            this.markHurt();
            this.damage += dmg * 10;
            if (this.damage > 40) {
                if (this.rider != null) {
                    this.rider.ride(this);
                }

                this.remove();
                this.spawnAtLocation(Item.minecart.id, 1, 0.0F);
                if (this.type == 1) {
                    Minecart container = this;

                    for (int i = 0; i < container.getContainerSize(); i++) {
                        ItemInstance item = container.getItem(i);
                        if (item != null) {
                            float xo = this.random.nextFloat() * 0.8F + 0.1F;
                            float yo = this.random.nextFloat() * 0.8F + 0.1F;
                            float zo = this.random.nextFloat() * 0.8F + 0.1F;

                            while (item.count > 0) {
                                int count = this.random.nextInt(21) + 10;
                                if (count > item.count) {
                                    count = item.count;
                                }

                                item.count -= count;
                                ItemEntity itemEntity = new ItemEntity(
                                    this.level, this.x + xo, this.y + yo, this.z + zo, new ItemInstance(item.id, count, item.getAuxValue())
                                );
                                float pow = 0.05F;
                                itemEntity.xd = (float)this.random.nextGaussian() * pow;
                                itemEntity.yd = (float)this.random.nextGaussian() * pow + 0.2F;
                                itemEntity.zd = (float)this.random.nextGaussian() * pow;
                                this.level.addEntity(itemEntity);
                            }
                        }
                    }

                    this.spawnAtLocation(Tile.chest.id, 1, 0.0F);
                } else if (this.type == 2) {
                    this.spawnAtLocation(Tile.furnace.id, 1, 0.0F);
                }
            }

            return true;
        } else {
            return true;
        }
    }

    public void animateHurt() {
        System.out.println("Animating hurt");
        this.hurtDir = -this.hurtDir;
        this.hurtTime = 10;
        this.damage = this.damage + this.damage * 10;
    }

    public boolean isPickable() {
        return !this.removed;
    }

    public void remove() {
        for (int i = 0; i < this.getContainerSize(); i++) {
            ItemInstance item = this.getItem(i);
            if (item != null) {
                float xo = this.random.nextFloat() * 0.8F + 0.1F;
                float yo = this.random.nextFloat() * 0.8F + 0.1F;
                float zo = this.random.nextFloat() * 0.8F + 0.1F;

                while (item.count > 0) {
                    int count = this.random.nextInt(21) + 10;
                    if (count > item.count) {
                        count = item.count;
                    }

                    item.count -= count;
                    ItemEntity itemEntity = new ItemEntity(
                        this.level, this.x + xo, this.y + yo, this.z + zo, new ItemInstance(item.id, count, item.getAuxValue())
                    );
                    float pow = 0.05F;
                    itemEntity.xd = (float)this.random.nextGaussian() * pow;
                    itemEntity.yd = (float)this.random.nextGaussian() * pow + 0.2F;
                    itemEntity.zd = (float)this.random.nextGaussian() * pow;
                    this.level.addEntity(itemEntity);
                }
            }
        }

        super.remove();
    }

    public void tick() {
        if (this.hurtTime > 0) {
            this.hurtTime--;
        }

        if (this.damage > 0) {
            this.damage--;
        }

        if (this.level.isOnline && this.lSteps > 0) {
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
                this.setPos(this.x, this.y, this.z);
                this.setRot(this.yRot, this.xRot);
            }
        } else {
            this.xo = this.x;
            this.yo = this.y;
            this.zo = this.z;
            this.yd -= 0.04F;
            int xt = Mth.floor(this.x);
            int yt = Mth.floor(this.y);
            int zt = Mth.floor(this.z);
            if (RailTile.isRailTile(this.level, xt, yt - 1, zt)) {
                yt--;
            }

            double max = 0.4;
            boolean pushing = false;
            double slide = 0.0078125;
            int tile = this.level.getTile(xt, yt, zt);
            if (RailTile.isRailTile(tile)) {
                Vec3 pos = this.getPos(this.x, this.y, this.z);
                int data = this.level.getData(xt, yt, zt);
                this.y = yt;
                boolean powered = false;
                boolean braked = false;
                if (tile == Tile.goldenRail.id) {
                    powered = (data & 8) != 0;
                    braked = !powered;
                }

                if (((RailTile)Tile.tiles[tile]).isStraightOnly()) {
                    data &= 7;
                }

                if (data >= 2 && data <= 5) {
                    this.y = yt + 1;
                }

                if (data == 2) {
                    this.xd -= slide;
                }

                if (data == 3) {
                    this.xd += slide;
                }

                if (data == 4) {
                    this.zd += slide;
                }

                if (data == 5) {
                    this.zd -= slide;
                }

                int[][] exits = EXITS[data];
                double xD = exits[1][0] - exits[0][0];
                double zD = exits[1][2] - exits[0][2];
                double dd = Math.sqrt(xD * xD + zD * zD);
                double flip = this.xd * xD + this.zd * zD;
                if (flip < 0.0) {
                    xD = -xD;
                    zD = -zD;
                }

                double pow = Math.sqrt(this.xd * this.xd + this.zd * this.zd);
                this.xd = pow * xD / dd;
                this.zd = pow * zD / dd;
                if (braked) {
                    double speed = Math.sqrt(this.xd * this.xd + this.zd * this.zd);
                    if (speed < 0.03) {
                        this.xd *= 0.0;
                        this.yd *= 0.0;
                        this.zd *= 0.0;
                    } else {
                        this.xd *= 0.5;
                        this.yd *= 0.0;
                        this.zd *= 0.5;
                    }
                }

                double progress = 0.0;
                double x0 = xt + 0.5 + exits[0][0] * 0.5;
                double z0 = zt + 0.5 + exits[0][2] * 0.5;
                double x1 = xt + 0.5 + exits[1][0] * 0.5;
                double z1 = zt + 0.5 + exits[1][2] * 0.5;
                xD = x1 - x0;
                zD = z1 - z0;
                if (xD == 0.0) {
                    this.x = xt + 0.5;
                    progress = this.z - zt;
                } else if (zD == 0.0) {
                    this.z = zt + 0.5;
                    progress = this.x - xt;
                } else {
                    double xx = this.x - x0;
                    double zz = this.z - z0;
                    double p = (xx * xD + zz * zD) * 2.0;
                    progress = p;
                }

                this.x = x0 + xD * progress;
                this.z = z0 + zD * progress;
                this.setPos(this.x, this.y + this.heightOffset, this.z);
                double xa = this.xd;
                double za = this.zd;
                if (this.rider != null) {
                    xa *= 0.75;
                    za *= 0.75;
                }

                if (xa < -max) {
                    xa = -max;
                }

                if (xa > max) {
                    xa = max;
                }

                if (za < -max) {
                    za = -max;
                }

                if (za > max) {
                    za = max;
                }

                this.move(xa, 0.0, za);
                if (exits[0][1] != 0 && Mth.floor(this.x) - xt == exits[0][0] && Mth.floor(this.z) - zt == exits[0][2]) {
                    this.setPos(this.x, this.y + exits[0][1], this.z);
                } else if (exits[1][1] != 0 && Mth.floor(this.x) - xt == exits[1][0] && Mth.floor(this.z) - zt == exits[1][2]) {
                    this.setPos(this.x, this.y + exits[1][1], this.z);
                }

                if (this.rider != null) {
                    this.xd *= 0.997F;
                    this.yd *= 0.0;
                    this.zd *= 0.997F;
                } else {
                    if (this.type == 2) {
                        double sd = Mth.sqrt(this.xPush * this.xPush + this.zPush * this.zPush);
                        if (sd > 0.01) {
                            pushing = true;
                            this.xPush /= sd;
                            this.zPush /= sd;
                            double acc = 0.04;
                            this.xd *= 0.8F;
                            this.yd *= 0.0;
                            this.zd *= 0.8F;
                            this.xd = this.xd + this.xPush * acc;
                            this.zd = this.zd + this.zPush * acc;
                        } else {
                            this.xd *= 0.9F;
                            this.yd *= 0.0;
                            this.zd *= 0.9F;
                        }
                    }

                    this.xd *= 0.96F;
                    this.yd *= 0.0;
                    this.zd *= 0.96F;
                }

                Vec3 newPos = this.getPos(this.x, this.y, this.z);
                if (newPos != null && pos != null) {
                    double speed = (pos.y - newPos.y) * 0.05;
                    pow = Math.sqrt(this.xd * this.xd + this.zd * this.zd);
                    if (pow > 0.0) {
                        this.xd = this.xd / pow * (pow + speed);
                        this.zd = this.zd / pow * (pow + speed);
                    }

                    this.setPos(this.x, newPos.y, this.z);
                }

                int xn = Mth.floor(this.x);
                int zn = Mth.floor(this.z);
                if (xn != xt || zn != zt) {
                    pow = Math.sqrt(this.xd * this.xd + this.zd * this.zd);
                    this.xd = pow * (xn - xt);
                    this.zd = pow * (zn - zt);
                }

                if (this.type == 2) {
                    double sd = Mth.sqrt(this.xPush * this.xPush + this.zPush * this.zPush);
                    if (sd > 0.01 && this.xd * this.xd + this.zd * this.zd > 0.001) {
                        this.xPush /= sd;
                        this.zPush /= sd;
                        if (this.xPush * this.xd + this.zPush * this.zd < 0.0) {
                            this.xPush = 0.0;
                            this.zPush = 0.0;
                        } else {
                            this.xPush = this.xd;
                            this.zPush = this.zd;
                        }
                    }
                }

                if (powered) {
                    double speed = Math.sqrt(this.xd * this.xd + this.zd * this.zd);
                    if (speed > 0.01) {
                        double acc = 0.06;
                        this.xd = this.xd + this.xd / speed * acc;
                        this.zd = this.zd + this.zd / speed * acc;
                    } else if (data == 1) {
                        if (this.level.isSolidTile(xt - 1, yt, zt)) {
                            this.xd = 0.02;
                        } else if (this.level.isSolidTile(xt + 1, yt, zt)) {
                            this.xd = -0.02;
                        }
                    } else if (data == 0) {
                        if (this.level.isSolidTile(xt, yt, zt - 1)) {
                            this.zd = 0.02;
                        } else if (this.level.isSolidTile(xt, yt, zt + 1)) {
                            this.zd = -0.02;
                        }
                    }
                }
            } else {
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
                if (!this.onGround) {
                    this.xd *= 0.95F;
                    this.yd *= 0.95F;
                    this.zd *= 0.95F;
                }
            }

            this.xRot = 0.0F;
            double xDiff = this.xo - this.x;
            double zDiff = this.zo - this.z;
            if (xDiff * xDiff + zDiff * zDiff > 0.001) {
                this.yRot = (float)(Math.atan2(zDiff, xDiff) * 180.0 / Math.PI);
                if (this.flipped) {
                    this.yRot += 180.0F;
                }
            }

            double yRotDiff = this.yRot - this.yRotO;

            while (yRotDiff >= 180.0) {
                yRotDiff -= 360.0;
            }

            while (yRotDiff < -180.0) {
                yRotDiff += 360.0;
            }

            if (yRotDiff < -170.0 || yRotDiff >= 170.0) {
                this.yRot += 180.0F;
                this.flipped = !this.flipped;
            }

            this.setRot(this.yRot, this.xRot);
            List entities = this.level.getEntities(this, this.bb.grow(0.2F, 0.0, 0.2F));
            if (entities != null && entities.size() > 0) {
                for (int i = 0; i < entities.size(); i++) {
                    Entity e = (Entity)entities.get(i);
                    if (e != this.rider && e.isPushable() && e instanceof Minecart) {
                        e.push(this);
                    }
                }
            }

            if (this.rider != null && this.rider.removed) {
                this.rider = null;
            }

            if (pushing && this.random.nextInt(4) == 0) {
                this.fuel--;
                if (this.fuel < 0) {
                    this.xPush = this.zPush = 0.0;
                }

                this.level.addParticle("largesmoke", this.x, this.y + 0.8, this.z, 0.0, 0.0, 0.0);
            }
        }
    }

    public Vec3 getPosOffs(double x, double y, double z, double offs) {
        int xt = Mth.floor(x);
        int yt = Mth.floor(y);
        int zt = Mth.floor(z);
        if (RailTile.isRailTile(this.level, xt, yt - 1, zt)) {
            yt--;
        }

        int tile = this.level.getTile(xt, yt, zt);
        if (!RailTile.isRailTile(tile)) {
            return null;
        }

        int data = this.level.getData(xt, yt, zt);
        if (((RailTile)Tile.tiles[tile]).isStraightOnly()) {
            data &= 7;
        }

        y = yt;
        if (data >= 2 && data <= 5) {
            y = yt + 1;
        }

        int[][] exits = EXITS[data];
        double xD = exits[1][0] - exits[0][0];
        double zD = exits[1][2] - exits[0][2];
        double dd = Math.sqrt(xD * xD + zD * zD);
        xD /= dd;
        zD /= dd;
        x += xD * offs;
        z += zD * offs;
        if (exits[0][1] != 0 && Mth.floor(x) - xt == exits[0][0] && Mth.floor(z) - zt == exits[0][2]) {
            y += exits[0][1];
        } else if (exits[1][1] != 0 && Mth.floor(x) - xt == exits[1][0] && Mth.floor(z) - zt == exits[1][2]) {
            y += exits[1][1];
        }

        return this.getPos(x, y, z);
    }

    public Vec3 getPos(double x, double y, double z) {
        int xt = Mth.floor(x);
        int yt = Mth.floor(y);
        int zt = Mth.floor(z);
        if (RailTile.isRailTile(this.level, xt, yt - 1, zt)) {
            yt--;
        }

        int tile = this.level.getTile(xt, yt, zt);
        if (RailTile.isRailTile(tile)) {
            int data = this.level.getData(xt, yt, zt);
            y = yt;
            if (((RailTile)Tile.tiles[tile]).isStraightOnly()) {
                data &= 7;
            }

            if (data >= 2 && data <= 5) {
                y = yt + 1;
            }

            int[][] exits = EXITS[data];
            double progress = 0.0;
            double x0 = xt + 0.5 + exits[0][0] * 0.5;
            double y0 = yt + 0.5 + exits[0][1] * 0.5;
            double z0 = zt + 0.5 + exits[0][2] * 0.5;
            double x1 = xt + 0.5 + exits[1][0] * 0.5;
            double y1 = yt + 0.5 + exits[1][1] * 0.5;
            double z1 = zt + 0.5 + exits[1][2] * 0.5;
            double xD = x1 - x0;
            double yD = (y1 - y0) * 2.0;
            double zD = z1 - z0;
            if (xD == 0.0) {
                x = xt + 0.5;
                progress = z - zt;
            } else if (zD == 0.0) {
                z = zt + 0.5;
                progress = x - xt;
            } else {
                double xx = x - x0;
                double zz = z - z0;
                double p = (xx * xD + zz * zD) * 2.0;
                progress = p;
            }

            x = x0 + xD * progress;
            y = y0 + yD * progress;
            z = z0 + zD * progress;
            if (yD < 0.0) {
                y++;
            }

            if (yD > 0.0) {
                y += 0.5;
            }

            return Vec3.newTemp(x, y, z);
        } else {
            return null;
        }
    }

    protected void addAdditonalSaveData(CompoundTag entityTag) {
        entityTag.putInt("Type", this.type);
        if (this.type == 2) {
            entityTag.putDouble("PushX", this.xPush);
            entityTag.putDouble("PushZ", this.zPush);
            entityTag.putShort("Fuel", (short)this.fuel);
        } else if (this.type == 1) {
            ListTag listTag = new ListTag();

            for (int i = 0; i < this.items.length; i++) {
                if (this.items[i] != null) {
                    CompoundTag tag = new CompoundTag();
                    tag.putByte("Slot", (byte)i);
                    this.items[i].save(tag);
                    listTag.add(tag);
                }
            }

            entityTag.put("Items", listTag);
        }
    }

    protected void readAdditionalSaveData(CompoundTag tag) {
        this.type = tag.getInt("Type");
        if (this.type == 2) {
            this.xPush = tag.getDouble("PushX");
            this.zPush = tag.getDouble("PushZ");
            this.fuel = tag.getShort("Fuel");
        } else if (this.type == 1) {
            ListTag inventoryList = tag.getList("Items");
            this.items = new ItemInstance[this.getContainerSize()];

            for (int i = 0; i < inventoryList.size(); i++) {
                CompoundTag tag2 = (CompoundTag)inventoryList.get(i);
                int slot = tag2.getByte("Slot") & 255;
                if (slot >= 0 && slot < this.items.length) {
                    this.items[slot] = new ItemInstance(tag2);
                }
            }
        }
    }

    public float getShadowHeightOffs() {
        return 0.0F;
    }

    public void push(Entity e) {
        if (!this.level.isOnline) {
            if (e != this.rider) {
                if (e instanceof Mob
                    && !(e instanceof Player)
                    && this.type == 0
                    && this.xd * this.xd + this.zd * this.zd > 0.01
                    && this.rider == null
                    && e.riding == null) {
                    e.ride(this);
                }

                double xa = e.x - this.x;
                double za = e.z - this.z;
                double dd = xa * xa + za * za;
                if (dd >= 1.0E-4F) {
                    dd = Mth.sqrt(dd);
                    xa /= dd;
                    za /= dd;
                    double pow = 1.0 / dd;
                    if (pow > 1.0) {
                        pow = 1.0;
                    }

                    xa *= pow;
                    za *= pow;
                    xa *= 0.1F;
                    za *= 0.1F;
                    xa *= 1.0F - this.pushthrough;
                    za *= 1.0F - this.pushthrough;
                    xa *= 0.5;
                    za *= 0.5;
                    if (e instanceof Minecart) {
                        double xo = e.x - this.x;
                        double zo = e.z - this.z;
                        double dot = xo * e.zd + zo * e.xo;
                        dot *= dot;
                        if (dot > 5.0) {
                            return;
                        }

                        double xdd = e.xd + this.xd;
                        double zdd = e.zd + this.zd;
                        if (((Minecart)e).type == 2 && this.type != 2) {
                            this.xd *= 0.2F;
                            this.zd *= 0.2F;
                            this.push(e.xd - xa, 0.0, e.zd - za);
                            e.xd *= 0.7F;
                            e.zd *= 0.7F;
                        } else if (((Minecart)e).type != 2 && this.type == 2) {
                            e.xd *= 0.2F;
                            e.zd *= 0.2F;
                            e.push(this.xd + xa, 0.0, this.zd + za);
                            this.xd *= 0.7F;
                            this.zd *= 0.7F;
                        } else {
                            xdd /= 2.0;
                            zdd /= 2.0;
                            this.xd *= 0.2F;
                            this.zd *= 0.2F;
                            this.push(xdd - xa, 0.0, zdd - za);
                            e.xd *= 0.2F;
                            e.zd *= 0.2F;
                            e.push(xdd + xa, 0.0, zdd + za);
                        }
                    } else {
                        this.push(-xa, 0.0, -za);
                        e.push(xa / 4.0, 0.0, za / 4.0);
                    }
                }
            }
        }
    }

    public int getContainerSize() {
        return 27;
    }

    public ItemInstance getItem(int slot) {
        return this.items[slot];
    }

    public ItemInstance removeItem(int slot, int count) {
        if (this.items[slot] != null) {
            if (this.items[slot].count <= count) {
                ItemInstance item = this.items[slot];
                this.items[slot] = null;
                return item;
            }

            ItemInstance i = this.items[slot].remove(count);
            if (this.items[slot].count == 0) {
                this.items[slot] = null;
            }

            return i;
        } else {
            return null;
        }
    }

    public void setItem(int slot, ItemInstance item) {
        this.items[slot] = item;
        if (item != null && item.count > this.getMaxStackSize()) {
            item.count = this.getMaxStackSize();
        }
    }

    public String getName() {
        return "Minecart";
    }

    public int getMaxStackSize() {
        return 64;
    }

    public void setChanged() {
    }

    public boolean interact(Player player) {
        if (this.type == 0) {
            if (this.rider != null && this.rider instanceof Player && this.rider != player) {
                return true;
            }

            if (!this.level.isOnline) {
                player.ride(this);
            }
        } else if (this.type == 1) {
            if (!this.level.isOnline) {
                player.openContainer(this);
            }
        } else if (this.type == 2) {
            ItemInstance item = player.inventory.getSelected();
            if (item != null && item.id == Item.coal.id) {
                if (--item.count == 0) {
                    player.inventory.setItem(player.inventory.selected, null);
                }

                this.fuel += 1200;
            }

            this.xPush = this.x - player.x;
            this.zPush = this.z - player.z;
        }

        return true;
    }

    public void lerpTo(double x, double y, double z, float yRot, float xRot, int steps) {
        this.lx = x;
        this.ly = y;
        this.lz = z;
        this.lyr = yRot;
        this.lxr = xRot;
        this.lSteps = steps + 2;
        this.xd = this.lxd;
        this.yd = this.lyd;
        this.zd = this.lzd;
    }

    public void lerpMotion(double xd, double yd, double zd) {
        this.lxd = this.xd = xd;
        this.lyd = this.yd = yd;
        this.lzd = this.zd = zd;
    }

    public boolean stillValid(Player player) {
        return this.removed ? false : !(player.distanceToSqr(this) > 64.0);
    }
}
