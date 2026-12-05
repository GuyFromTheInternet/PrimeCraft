package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.level.Level;

public class SnowShovelParticle extends Particle {
    float oSize;

    public SnowShovelParticle(Level level, double x, double y, double z, double xa, double ya, double za) {
        this(level, x, y, z, xa, ya, za, 1.0F);
    }

    public SnowShovelParticle(Level level, double x, double y, double z, double xa, double ya, double za, float scale) {
        super(level, x, y, z, xa, ya, za);
        this.xd *= 0.1F;
        this.yd *= 0.1F;
        this.zd *= 0.1F;
        this.xd += xa;
        this.yd += ya;
        this.zd += za;
        this.rCol = this.gCol = this.bCol = 1.0F - (float)(Math.random() * 0.3F);
        this.size *= 0.75F;
        this.size *= scale;
        this.oSize = this.size;
        this.lifetime = (int)(8.0 / (Math.random() * 0.8 + 0.2));
        this.lifetime = (int)(this.lifetime * scale);
        this.noPhysics = false;
        this.soft = true;
        // Powder snow, flakes of ice some 4 millimetres across, all surface: it hangs in the air and goes with the wind.
        this.flakeOf(0.06F, 0.004F);
        this.endTicks = 0;
    }

    /** Thins away over the last three fifths of its life, as the powder scatters. */
    protected float alpha(float a) {
        return super.alpha(a) * this.thinning(a, 0.4F);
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
        this.yd -= 0.03;
        // Lying, it lies flat; the wind lifts it off again in a gust (Particle#drift, Particle#moveTouching).
        this.moveTouching();
    }
}
