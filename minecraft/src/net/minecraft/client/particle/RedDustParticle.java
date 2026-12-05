package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.level.Level;

public class RedDustParticle extends Particle {
    float oSize;

    public RedDustParticle(Level level, double x, double y, double z, float r, float g, float b) {
        this(level, x, y, z, 1.0F, r, g, b);
    }

    public RedDustParticle(Level level, double x, double y, double z, float rCol, float gCol, float bCol, float scale) {
        super(level, x, y, z, 0.0, 0.0, 0.0);
        this.xd *= 0.1F;
        this.yd *= 0.1F;
        this.zd *= 0.1F;
        if (gCol == 0.0F) {
            gCol = 1.0F;
        }

        float brr = (float)Math.random() * 0.4F + 0.6F;
        this.rCol = ((float)(Math.random() * 0.2F) + 0.8F) * gCol * brr;
        this.gCol = ((float)(Math.random() * 0.2F) + 0.8F) * bCol * brr;
        this.bCol = ((float)(Math.random() * 0.2F) + 0.8F) * scale * brr;
        this.size *= 0.75F;
        this.size *= rCol;
        this.oSize = this.size;
        this.lifetime = (int)(8.0 / (Math.random() * 0.8 + 0.2));
        this.lifetime = (int)(this.lifetime * rCol);
        this.noPhysics = false;
        this.soft = true;
        // Dust too fine to settle: it hangs in the air and goes as the air goes.
        this.ofTheAir();
        this.endTicks = 0;
    }

    /** Thins away over the last half of its life, as the dust settles out of sight. */
    protected float alpha(float a) {
        return super.alpha(a) * this.thinning(a, 0.5F);
    }

    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
        float l = (this.age + a) / this.lifetime * 32.0F;
        if (l < 0.0F) {
            l = 0.0F;
        }

        if (l > 1.0F) {
            l = 1.0F;
        }

        this.size = this.oSize * l;
        super.render(t, a, xa, ya, za, xa2, za2);
    }

    public void tick() {
        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        if (this.age++ >= this.lifetime) {
            this.remove();
        }

        this.sprite = ParticleSprites.generic(7 - this.age * 8 / this.lifetime);
        this.move(this.xd, this.yd, this.zd);
        if (this.y == this.yo) {
            this.xd *= 1.1;
            this.zd *= 1.1;
        }

        this.slowInAir(0.96F);
        if (this.onGround) {
            this.xd *= 0.7F;
            this.zd *= 0.7F;
        }
    }
}
