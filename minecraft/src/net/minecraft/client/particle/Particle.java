package net.minecraft.client.particle;

import net.minecraft.client.renderer.texture.Icon;
import com.mojang.nbt.CompoundTag;
import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import util.Mth;

public class Particle extends Entity {
    /** The sprite drawn: from the particle atlas, or for {@link #getParticleTexture()} 1 and 2 a block or item icon. */
    protected Icon sprite;
    protected float uo;
    protected float vo;
    protected int age = 0;
    protected int lifetime = 0;
    protected float size;
    protected float gravity;
    protected float rCol;
    protected float gCol;
    protected float bCol;
    public static double xOff;
    public static double yOff;
    public static double zOff;

    public Particle(Level level, double x, double y, double z, double xa, double ya, double za) {
        super(level);
        this.setSize(0.2F, 0.2F);
        this.heightOffset = this.bbHeight / 2.0F;
        this.setPos(x, y, z);
        this.rCol = this.gCol = this.bCol = 1.0F;
        this.xd = xa + (float)(Math.random() * 2.0 - 1.0) * 0.4F;
        this.yd = ya + (float)(Math.random() * 2.0 - 1.0) * 0.4F;
        this.zd = za + (float)(Math.random() * 2.0 - 1.0) * 0.4F;
        float speed = (float)(Math.random() + Math.random() + 1.0) * 0.15F;
        float dd = Mth.sqrt(this.xd * this.xd + this.yd * this.yd + this.zd * this.zd);
        this.xd = this.xd / dd * speed * 0.4F;
        this.yd = this.yd / dd * speed * 0.4F + 0.1F;
        this.zd = this.zd / dd * speed * 0.4F;
        this.sprite = ParticleSprites.GENERIC[0];
        this.uo = this.random.nextFloat() * 3.0F;
        this.vo = this.random.nextFloat() * 3.0F;
        this.size = (this.random.nextFloat() * 0.5F + 0.5F) * 2.0F;
        this.lifetime = (int)(4.0F / (this.random.nextFloat() * 0.9F + 0.1F));
        this.age = 0;
    }

    public Particle setPower(float power) {
        this.xd *= power;
        this.yd = (this.yd - 0.1F) * power + 0.1F;
        this.zd *= power;
        return this;
    }

    public Particle scale(float scale) {
        this.setSize(0.2F * scale, 0.2F * scale);
        this.size *= scale;
        return this;
    }

    protected boolean makeStepSound() {
        return false;
    }

    protected void defineSynchedData() {
    }

    public void tick() {
        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        if (this.age++ >= this.lifetime) {
            this.remove();
        }

        this.yd = this.yd - 0.04 * this.gravity;
        this.move(this.xd, this.yd, this.zd);
        this.xd *= 0.98F;
        this.yd *= 0.98F;
        this.zd *= 0.98F;
        if (this.onGround) {
            this.xd *= 0.7F;
            this.zd *= 0.7F;
        }
    }

    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
        if (this.sprite == null) {
            return;
        }

        float u0 = this.sprite.getU0();
        float u1 = this.sprite.getU(15.984F);
        float v0 = this.sprite.getV0();
        float v1 = this.sprite.getV(15.984F);
        float r = 0.1F * this.size;
        float x = (float)(this.xo + (this.x - this.xo) * a - xOff);
        float y = (float)(this.yo + (this.y - this.yo) * a - yOff);
        float z = (float)(this.zo + (this.z - this.zo) * a - zOff);
        float br = this.getBrightness(a);
        t.color(this.rCol * br, this.gCol * br, this.bCol * br);
        t.vertexUV(x - xa * r - xa2 * r, y - ya * r, z - za * r - za2 * r, u1, v1);
        t.vertexUV(x - xa * r + xa2 * r, y + ya * r, z - za * r + za2 * r, u1, v0);
        t.vertexUV(x + xa * r + xa2 * r, y + ya * r, z + za * r + za2 * r, u0, v0);
        t.vertexUV(x + xa * r - xa2 * r, y - ya * r, z + za * r - za2 * r, u0, v1);
    }

    public int getParticleTexture() {
        return 0;
    }

    public void addAdditonalSaveData(CompoundTag entityTag) {
    }

    public void readAdditionalSaveData(CompoundTag tag) {
    }
}
