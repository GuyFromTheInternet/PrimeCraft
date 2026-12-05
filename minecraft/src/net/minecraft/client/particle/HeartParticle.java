package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.level.Level;

public class HeartParticle extends Particle {
    float oSize;

    public HeartParticle(Level level, double x, double y, double z, double xa, double ya, double za) {
        this(level, x, y, z, xa, ya, za, 2.0F);
    }

    public HeartParticle(Level level, double x, double y, double z, double xa, double ya, double za, float scale) {
        super(level, x, y, z, 0.0, 0.0, 0.0);
        this.xd *= 0.01F;
        this.yd *= 0.01F;
        this.zd *= 0.01F;
        this.yd += 0.1;
        this.size *= 0.75F;
        this.size *= scale;
        this.oSize = this.size;
        this.lifetime = 16;
        this.noPhysics = false;
        this.sprite = ParticleSprites.heart;
        // A sign drawn over the mob, not a thing in the air: the wind leaves it be (see Particle#drift).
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

        this.move(this.xd, this.yd, this.zd);
        if (this.y == this.yo) {
            this.xd *= 1.1;
            this.zd *= 1.1;
        }

        this.xd *= 0.86F;
        this.yd *= 0.86F;
        this.zd *= 0.86F;
        if (this.onGround) {
            this.xd *= 0.7F;
            this.zd *= 0.7F;
        }
    }
}
