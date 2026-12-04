package net.minecraft.world.entity;

import com.mojang.nbt.CompoundTag;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import util.Mth;

public class Painting extends Entity {
    private int checkInterval = 0;
    public int dir = 0;
    public int xTile;
    public int yTile;
    public int zTile;
    public Painting.Motive motive;

    public Painting(Level level) {
        super(level);
        this.heightOffset = 0.0F;
        this.setSize(0.5F, 0.5F);
    }

    public Painting(Level level, int xTile, int yTile, int zTile, int dir) {
        this(level);
        this.xTile = xTile;
        this.yTile = yTile;
        this.zTile = zTile;
        ArrayList nearChunks = new ArrayList();

        for (Painting.Motive motiveName : Painting.Motive.values()) {
            this.motive = motiveName;
            this.setDir(dir);
            if (this.survives()) {
                nearChunks.add(motiveName);
            }
        }

        if (nearChunks.size() > 0) {
            this.motive = (Painting.Motive)nearChunks.get(this.random.nextInt(nearChunks.size()));
        }

        this.setDir(dir);
    }

    public Painting(Level level, int x, int y, int z, int dir, String motiveName) {
        this(level);
        this.xTile = x;
        this.yTile = y;
        this.zTile = z;

        for (Painting.Motive motive : Painting.Motive.values()) {
            if (motive.name.equals(motiveName)) {
                this.motive = motive;
                break;
            }
        }

        this.setDir(dir);
    }

    protected void defineSynchedData() {
    }

    public void setDir(int dir) {
        this.dir = dir;
        this.yRotO = this.yRot = dir * 90;
        float w = this.motive.w;
        float h = this.motive.h;
        float d = this.motive.w;
        if (dir != 0 && dir != 2) {
            w = 0.5F;
        } else {
            d = 0.5F;
        }

        w /= 32.0F;
        h /= 32.0F;
        d /= 32.0F;
        float x = this.xTile + 0.5F;
        float y = this.yTile + 0.5F;
        float z = this.zTile + 0.5F;
        float offset = 0.5625F;
        if (dir == 0) {
            z -= offset;
        }

        if (dir == 1) {
            x -= offset;
        }

        if (dir == 2) {
            z += offset;
        }

        if (dir == 3) {
            x += offset;
        }

        if (dir == 0) {
            x -= this.offs(this.motive.w);
        }

        if (dir == 1) {
            z += this.offs(this.motive.w);
        }

        if (dir == 2) {
            x += this.offs(this.motive.w);
        }

        if (dir == 3) {
            z -= this.offs(this.motive.w);
        }

        y += this.offs(this.motive.h);
        this.setPos(x, y, z);
        float ss = -0.00625F;
        this.bb.set(x - w - ss, y - h - ss, z - d - ss, x + w + ss, y + h + ss, z + d + ss);
    }

    private float offs(int size) {
        if (size == 32) {
            return 0.5F;
        } else {
            return size == 64 ? 0.5F : 0.0F;
        }
    }

    public void tick() {
        if (this.checkInterval++ == 100 && !this.level.isOnline) {
            this.checkInterval = 0;
            if (!this.survives()) {
                this.remove();
                this.level.addEntity(new ItemEntity(this.level, this.x, this.y, this.z, new ItemInstance(Item.painting)));
            }
        }
    }

    public boolean survives() {
        if (this.level.getCubes(this, this.bb).size() > 0) {
            return false;
        }

        int ws = this.motive.w / 16;
        int hs = this.motive.h / 16;
        int xt = this.xTile;
        int yt = this.yTile;
        int zt = this.zTile;
        if (this.dir == 0) {
            xt = Mth.floor(this.x - this.motive.w / 32.0F);
        }

        if (this.dir == 1) {
            zt = Mth.floor(this.z - this.motive.w / 32.0F);
        }

        if (this.dir == 2) {
            xt = Mth.floor(this.x - this.motive.w / 32.0F);
        }

        if (this.dir == 3) {
            zt = Mth.floor(this.z - this.motive.w / 32.0F);
        }

        yt = Mth.floor(this.y - this.motive.h / 32.0F);

        for (int i = 0; i < ws; i++) {
            for (int j = 0; j < hs; j++) {
                Material material;
                if (this.dir != 0 && this.dir != 2) {
                    material = this.level.getMaterial(this.xTile, yt + j, zt + i);
                } else {
                    material = this.level.getMaterial(xt + i, yt + j, this.zTile);
                }

                if (!material.isSolid()) {
                    return false;
                }
            }
        }

        List entities = this.level.getEntities(this, this.bb);

        for (int i = 0; i < entities.size(); i++) {
            if (entities.get(i) instanceof Painting) {
                return false;
            }
        }

        return true;
    }

    public boolean isPickable() {
        return true;
    }

    public boolean hurt(Entity source, int dmg) {
        if (!this.removed && !this.level.isOnline) {
            this.remove();
            this.markHurt();
            this.level.addEntity(new ItemEntity(this.level, this.x, this.y, this.z, new ItemInstance(Item.painting)));
        }

        return true;
    }

    public void addAdditonalSaveData(CompoundTag tag) {
        tag.putByte("Dir", (byte)this.dir);
        tag.putString("Motive", this.motive.name);
        tag.putInt("TileX", this.xTile);
        tag.putInt("TileY", this.yTile);
        tag.putInt("TileZ", this.zTile);
    }

    public void readAdditionalSaveData(CompoundTag tag) {
        this.dir = tag.getByte("Dir");
        this.xTile = tag.getInt("TileX");
        this.yTile = tag.getInt("TileY");
        this.zTile = tag.getInt("TileZ");
        String name = tag.getString("Motive");

        for (Painting.Motive motive : Painting.Motive.values()) {
            if (motive.name.equals(name)) {
                this.motive = motive;
            }
        }

        if (this.motive == null) {
            this.motive = Painting.Motive.Kebab;
        }

        this.setDir(this.dir);
    }

    public void move(double xa, double ya, double za) {
        if (!this.level.isOnline && xa * xa + ya * ya + za * za > 0.0) {
            this.remove();
            this.level.addEntity(new ItemEntity(this.level, this.x, this.y, this.z, new ItemInstance(Item.painting)));
        }
    }

    public void push(double xa, double ya, double za) {
        if (!this.level.isOnline && xa * xa + ya * ya + za * za > 0.0) {
            this.remove();
            this.level.addEntity(new ItemEntity(this.level, this.x, this.y, this.z, new ItemInstance(Item.painting)));
        }
    }

    public enum Motive {
        Kebab("Kebab", "kebab", 16, 16),
        Aztec("Aztec", "aztec", 16, 16),
        Alban("Alban", "alban", 16, 16),
        Aztec2("Aztec2", "aztec2", 16, 16),
        Bomb("Bomb", "bomb", 16, 16),
        Plant("Plant", "plant", 16, 16),
        Wasteland("Wasteland", "wasteland", 16, 16),
        Pool("Pool", "pool", 32, 16),
        Courbet("Courbet", "courbet", 32, 16),
        Sea("Sea", "sea", 32, 16),
        Sunset("Sunset", "sunset", 32, 16),
        Creebet("Creebet", "creebet", 32, 16),
        Wanderer("Wanderer", "wanderer", 16, 32),
        Graham("Graham", "graham", 16, 32),
        Match("Match", "match", 32, 32),
        Bust("Bust", "bust", 32, 32),
        Stage("Stage", "stage", 32, 32),
        Void("Void", "void", 32, 32),
        SkullAndRoses("SkullAndRoses", "skull_and_roses", 32, 32),
        Fighters("Fighters", "fighters", 64, 32),
        Pointer("Pointer", "pointer", 64, 64),
        Pigscene("Pigscene", "pigscene", 64, 64),
        BurningSkull("BurningSkull", "burning_skull", 64, 64),
        Skeleton("Skeleton", "skeleton", 64, 48),
        DonkeyKong("DonkeyKong", "donkey_kong", 64, 48);

        public static final int MAX_MOTIVE_NAME_LENGTH = "SkullAndRoses".length();
        public final String name;
        /** The image is /textures/painting/&lt;textureName&gt;.png. */
        private final String textureName;
        public final int w;
        public final int h;

        Motive(String name, String textureName, int w, int h) {
            this.name = name;
            this.textureName = textureName;
            this.w = w;
            this.h = h;
        }

        public String getTextureName() {
            return this.textureName;
        }
    }
}
