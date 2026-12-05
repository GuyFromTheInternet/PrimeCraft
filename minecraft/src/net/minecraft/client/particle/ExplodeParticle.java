package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.level.Level;

public class ExplodeParticle extends Particle {
    public ExplodeParticle(Level level, double x, double y, double z, double xa, double ya, double za) {
        super(level, x, y, z, xa, ya, za);
        this.xd = xa + (float)(Math.random() * 2.0 - 1.0) * 0.05F;
        this.yd = ya + (float)(Math.random() * 2.0 - 1.0) * 0.05F;
        this.zd = za + (float)(Math.random() * 2.0 - 1.0) * 0.05F;
        this.rCol = this.gCol = this.bCol = this.random.nextFloat() * 0.3F + 0.7F;
        this.size = this.random.nextFloat() * this.random.nextFloat() * 6.0F + 1.0F;
        this.lifetime = (int)(16.0 / (this.random.nextFloat() * 0.8 + 0.2)) + 2;
        this.soft = true;
        // A puff of smoke and dust: the air itself, going as the air goes.
        this.ofTheAir();
        this.endTicks = 0;
    }

    /** Thins away over the last three fifths of its life, as the puff clears. */
    protected float alpha(float a) {
        return super.alpha(a) * this.thinning(a, 0.4F);
    }

    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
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
        this.yd += 0.004;
        this.move(this.xd, this.yd, this.zd);
        this.slowInAir(0.9F);
        if (this.onGround) {
            this.xd *= 0.7F;
            this.zd *= 0.7F;
        }
    }
}
