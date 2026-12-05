package net.minecraft.client.particle;

import net.minecraft.client.renderer.Tesselator;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightColor;

public class PortalParticle extends Particle {
    private float oSize;
    private double xStart;
    private double yStart;
    private double zStart;

    public PortalParticle(Level level, double x, double y, double z, double xd, double yd, double zd) {
        super(level, x, y, z, xd, yd, zd);
        this.xd = xd;
        this.yd = yd;
        this.zd = zd;
        this.xStart = this.x = x;
        this.yStart = this.y = y;
        this.zStart = this.z = z;
        float br = this.random.nextFloat() * 0.6F + 0.4F;
        this.oSize = this.size = this.random.nextFloat() * 0.2F + 0.5F;
        this.rCol = this.gCol = this.bCol = 1.0F * br;
        this.gCol *= 0.3F;
        this.rCol *= 0.9F;
        this.lifetime = (int)(Math.random() * 10.0) + 40;
        this.noPhysics = true;
        this.sprite = ParticleSprites.GENERIC[(int)(Math.random() * 8.0)];
        // It keeps to its own path into the portal: the wind does not take it (see Particle#drift).
    }

    public void render(Tesselator t, float a, float xa, float ya, float za, float xa2, float za2) {
        float s = (this.age + a) / this.lifetime;
        s = 1.0F - s;
        s *= s;
        s = 1.0F - s;
        this.size = this.oSize * s;
        super.render(t, a, xa, ya, za, xa2, za2);
    }

    /** Glows faintly, and lights up as it nears the portal. */
    public int getLightColor(float a) {
        int light = super.getLightColor(a);
        float pos = Math.min((float)this.age / this.lifetime, 1.0F);
        pos *= pos;
        pos *= pos;
        int block = light & 0xFF;
        block += (int)((240 - block) * pos);
        return LightColor.glowing(light & 0xFF0000 | block, Math.round(15.0F * (0.35F + 0.65F * pos)));
    }

    public void tick() {
        this.xo = this.x;
        this.yo = this.y;
        this.zo = this.z;
        // At the portal once its life is over, where it shrinks away.
        float pos = Math.min((float)this.age / this.lifetime, 1.0F);
        float a = pos;
        pos = -pos + pos * pos * 2.0F;
        pos = 1.0F - pos;
        this.x = this.xStart + this.xd * pos;
        this.y = this.yStart + this.yd * pos + (1.0F - a);
        this.z = this.zStart + this.zd * pos;
        if (this.age++ >= this.lifetime) {
            this.remove();
        }
    }
}
