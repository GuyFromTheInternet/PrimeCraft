package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightColor;

public class FlameParticle extends Particle {
    private float oSize;

    public FlameParticle(Level level, double x, double y, double z, double xd, double yd, double zd) {
        super(level, x, y, z, xd, yd, zd);
        this.xd = this.xd * 0.01F + xd;
        this.yd = this.yd * 0.01F + yd;
        this.zd = this.zd * 0.01F + zd;
        x += (this.random.nextFloat() - this.random.nextFloat()) * 0.05F;
        y += (this.random.nextFloat() - this.random.nextFloat()) * 0.05F;
        z += (this.random.nextFloat() - this.random.nextFloat()) * 0.05F;
        this.oSize = this.size;
        this.rCol = this.gCol = this.bCol = 1.0F;
        this.lifetime = (int)(8.0 / (Math.random() * 0.8 + 0.2)) + 4;
        this.noPhysics = true;
        this.sprite = ParticleSprites.flame;
        // It stays on what burns, not a thing of its own in the air (see Particle#drift): the smoke from it goes with the wind.
    }

    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
        float s = Math.min((this.age + a) / this.lifetime, 1.0F);
        this.size = this.oSize * (1.0F - s * s * 0.5F);
        super.render(t, a, xa, ya, za, xa2, za2);
    }

    /** Shines with its own fire while young, and blooms, then fades into the light around it. */
    public int getLightColor(float a) {
        float l = (this.age + a) / this.lifetime;
        if (l < 0.0F) {
            l = 0.0F;
        }

        if (l > 1.0F) {
            l = 1.0F;
        }

        int light = super.getLightColor(a);
        int block = light & 0xFF;
        block += (int)((240 - block) * (1.0F - l));
        return LightColor.glowing(light & 0xFF0000 | block, Math.round(15.0F * (1.0F - l)));
    }

    public void tick() {
        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        if (this.age++ >= this.lifetime) {
            this.remove();
        }

        this.move(this.xd, this.yd, this.zd);
        this.xd *= 0.96F;
        this.yd *= 0.96F;
        this.zd *= 0.96F;
        if (this.onGround) {
            this.xd *= 0.7F;
            this.zd *= 0.7F;
        }
    }
}
