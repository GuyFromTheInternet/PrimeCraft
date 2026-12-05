package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightColor;

public class LavaParticle extends Particle {
    private float oSize;

    public LavaParticle(Level level, double x, double y, double z) {
        super(level, x, y, z, 0.0, 0.0, 0.0);
        this.xd *= 0.8F;
        this.yd *= 0.8F;
        this.zd *= 0.8F;
        this.yd = this.random.nextFloat() * 0.4F + 0.05F;
        this.rCol = this.gCol = this.bCol = 1.0F;
        this.size = this.size * (this.random.nextFloat() * 2.0F + 0.2F);
        this.oSize = this.size;
        this.lifetime = (int)(16.0 / (Math.random() * 0.8 + 0.2));
        this.noPhysics = false;
        this.sprite = ParticleSprites.lava;
        // A blob of molten rock as big as it is drawn, its dot half the width of its square: far too heavy for the wind.
        this.ballOf(2700.0F, 0.1F * this.oSize);
        // It has shrunk to nothing by the end of its life.
        this.endTicks = 0;
    }

    /** A drop of lava: it shines by itself, and blooms. */
    public int getLightColor(float a) {
        return LightColor.glowing(LightColor.max(super.getLightColor(a), LightColor.pack(0, 15)), 15);
    }

    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
        float s = Math.min((this.age + a) / this.lifetime, 1.0F);
        this.size = this.oSize * (1.0F - s * s);
        super.render(t, a, xa, ya, za, xa2, za2);
    }

    public void tick() {
        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        if (this.age++ >= this.lifetime) {
            this.remove();
        }

        float odds = (float)this.age / this.lifetime;
        if (this.random.nextFloat() > odds) {
            this.level.addParticle("smoke", this.x, this.y, this.z, this.xd, this.yd, this.zd);
        }

        this.yd -= 0.03;
        // Molten, it splats where it lands and sticks (Particle#moveTouching), rather than bouncing.
        this.moveTouching();
    }
}
