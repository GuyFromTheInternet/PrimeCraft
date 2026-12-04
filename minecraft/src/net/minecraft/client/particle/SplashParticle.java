package net.minecraft.client.particle;

import net.minecraft.world.level.Level;

public class SplashParticle extends WaterDropParticle {
    public SplashParticle(Level level, double x, double y, double z, double xa, double ya, double za) {
        super(level, x, y, z);
        this.gravity = 0.04F;
        this.sprite = ParticleSprites.SPLASH[++this.splashFrame];
        if (ya == 0.0 && (xa != 0.0 || za != 0.0)) {
            this.xd = xa;
            this.yd = ya + 0.1;
            this.zd = za;
        }
    }
}
